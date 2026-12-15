# vx-bench

The engine's benchmark harness (research report 07 §3.2–3.7 and §6, ADR 0004). It has no
dependencies outside `std`. It measures code in four modes, writes one `vx-bench/1` JSON line
per result, and includes a regression gate (`vx-bench-gate`) and a frame-time analyser
(`vx-bench-frames`).

## Usage

```rust
use vx_bench::{Params, black_box};

fn main() {
    vx_bench::main(|r| {
        let data: Vec<u64> = (0..4096).collect();
        r.bench("example/sum", Params::new().uint("len", 4096), |b| {
            b.iter(|| black_box(&data).iter().sum::<u64>())
        });
        // Same id, two closures: an interleaved A/B pair (arm B is compared against arm A).
        r.bench_ab("example/ab", Params::new(), |b| b.iter(|| 1 + 1), |b| b.iter(|| 2 + 2));
        // Setup excluded from the measurement.
        r.bench("example/sort", Params::new(), |b| b.iter_with_setup(|| vec![3u32, 1, 2], |mut v| { v.sort(); v }));
    });
}
```

Put this in an example or a `harness = false` bench target. Then run:

```text
<binary> [--mode wall|icount|alloc] [--list] [--exact] [--out PATH|-|none] [FILTER...]
```

`--help` lists every option. Results are appended to `<git toplevel>/docs/benchmarks/results/<id>.jsonl`
by default. `--out` or the `VX_BENCH_OUT` environment variable changes this: `-` means stdout,
`none` discards the output, a path ending in `*.jsonl` is a single file, and any other path is a
directory. A human-readable summary is printed on stderr unless `--quiet` is given.

### Modes

| mode | what it measures | how |
|---|---|---|
| `wall` | median wall time per iteration | Each arm runs in P fresh processes (default 5). These re-execute the current binary with the marker variable `VX_BENCH_CHILD` and a small env protocol (`VX_BENCH_PROTO=1`). Each process warms up for at least 1 s **and** at least 10 iterations, then takes N samples (default 30), each batched to at least 1 ms (k iterations; k is fixed per arm after the first invocation). A/B pairs run ABAB-interleaved. Results go through `std::hint::black_box`. Settings below these minimums are allowed, but the record is marked `"protocol": "reduced"`. |
| `icount` | instructions (`Ir`) and simulated cache events per iteration | Runs the benchmarked loop N, 2N and 3N times in three `valgrind --tool=cachegrind --cache-sim=yes` runs of the current binary: `per_iter = (C(2N) − C(N)) / N`, and `(C(3N) − C(2N)) / N` checks linearity (`ir_exact`). Process start-up, setup outside `iter` and harness code cancel exactly, so no client requests are needed. `iter_with_setup` adds three setup-only runs and subtracts them. I1/D1 are pinned to `32768,8,64`. LL presets: `32m` = `33554432,16,64` (default), `8m`, `9m`, `16m`, `96m` = `100663296,12,64`, or `size:assoc:line`. Several presets can be given with `--ll 32m,8m,96m`. N is calibrated natively to about 20 ms and rounded up to a multiple of 16. `--icount-iters N` fixes it. |
| `alloc` | allocations per iteration | Runs in-process. Requires the opt-in counting allocator (below). Gives exact global and per-tag counters for allocs, deallocs, reallocs and bytes, plus the peak of live bytes above the start. |
| `frames` | frame-time tails | `vx-bench-frames --id ID [--refresh-hz 60] FILE.jsonl...` reads `FrameRecord` JSONL streams (report 07 §6.2). It computes nearest-rank quantiles p50/p90/p99/p99.9 with exact distribution-free order-statistic CIs, and reports `"insufficient n"` below the minimum n (6 / 36 / 368 / 3688 at 95%). Hitch (> 1.5 T) and stall (> 3 T) rates get Clopper–Pearson two-sided and one-sided upper bounds. |

**AVX-512 builds are refused in icount mode** because Valgrind 3.22 cannot decode EVEX
instructions, so such a build would die with SIGILL. The refusal message explains how to build
an x86-64-v3 binary. In this repository that target CPU is set by `.cargo/config.toml`. Note that
`RUSTFLAGS` replaces config rustflags, so repeat the linker flag:

```text
RUSTFLAGS="-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=lld" \
    cargo build --release -p <crate> --example <bench> --target-dir target/x86-64-v3
```

### Allocation counting

```rust
#[global_allocator]
static ALLOC: vx_bench::alloc::CountingAlloc = vx_bench::alloc::CountingAlloc::new();

let tag = vx_bench::alloc::register_tag("mesher");
let _scope = vx_bench::alloc::scope(tag); // allocations on this thread are attributed to `mesher`
```

Counting is disabled until `alloc::set_enabled(true)`; alloc mode enables it during measurement.
There are at most 64 tags, and tag 0 is "untagged". The scope guard is thread-local and `!Send`.

### Gate

```text
vx-bench-gate --baseline base.jsonl --candidate cand.jsonl [--history aa.jsonl] [--pretty]
```

The gate prints one `vx-bench-gate/1` JSON object. Exit status: 0 pass, 1 fail, 2 usage or input
error. It matches records by (id, kind, arm, params, LL geometry) and uses the last record per
key. Rules:

- **icount Ir** regresses when `|cand/base − 1| > max(0.5 %, history fence)`.
- **icount L1/LL misses** use a 2 % floor and are informational unless `--gate-misses` is given.
  They are *incomparable* when the two records used different N: per-iteration misses of a
  kernel whose state evolves between iterations depend on N (the A/A calibration measured 2.1 %
  for the pointer chase between N = 16 and N = 32). Pin `--icount-iters` for miss baselines.
- **wall** regresses when the ratio-of-medians bootstrap CI excludes 1 **and** the change is
  greater than `max(3 %, fence)`. A comparison is *inconclusive* when a run started at
  1-minute load > 1.5, *invalid* for reduced-protocol records (unless `--allow-reduced`), and
  *incomparable* across CPU model, target_cpu or opt-level.
- **alloc** counters are exact, so any change counts.
- **frames** records are not compared.

The history fence is Q3 + 1.5·IQR of the historical relative changes. A/A records (`ab.ratio`)
count as history.

## Statistics

All of this is in `src/stats.rs` and needs no special-function libraries:

- Type-7 quantiles, nearest-rank quantiles (frames), and unscaled median absolute deviation.
- The point estimate is the **median of per-invocation medians**. Every record reports n,
  invocations, min, max, MAD and the per-invocation medians.
- **Hierarchical percentile bootstrap**: resample invocations, then samples within each one.
  Defaults: B = 2000, 95 %, and the fixed-seed SplitMix64 `0x7678_2d62_656e_6368` with Lemire's
  unbiased bounded draw.
- **A/B ratio of medians** (B/A) with an unpaired hierarchical bootstrap CI.
- Exact binomial CDF: Lanczos `ln Γ` (g = 7) plus a continued-fraction regularized incomplete
  beta, with closed forms at k = 0 and k = n − 1.
- **Order-statistic CI**: l is the largest rank with P(B ≤ l−1) ≤ α/2, u is the smallest rank
  with P(B ≤ u−1) ≥ 1 − α/2, and B ~ Bin(n, q). The result is `None` when the bounds fall
  outside 1..n.
- **Clopper–Pearson** two-sided and one-sided upper bounds, found by bisection on the
  regularized incomplete beta function.

## Guarantees

- **Determinism.** Statistics and bootstrap CIs depend only on the samples and the seed: the same
  inputs give bit-identical outputs. Iteration order is fixed (`Vec`/`BTreeMap`, no `HashMap`).
  For icount, `per_iter.Ir` is a deterministic function of the binary when `ir_exact` is true.
  The e2e test checks this across two complete runs. The raw `N.Ir` totals also depend on N,
  which is calibrated from wall time unless `--icount-iters` is given.
- **Accuracy.**
  - Order-statistic ranks match an exact integer-arithmetic reference.
  - Clopper–Pearson bounds match a 50-digit reference to a relative 1e-9.
  - The binomial CDF matches log-space direct summation to 1e-12 absolute.
  - `ln Γ` is accurate to about 1e-13 relative, checked against factorials, Γ(1/2) and Stirling.
- **Complexity.**
  - Bootstrap: O(B · n).
  - Order-statistic CI: O(log n) binomial-CDF evaluations (binary search over ranks).
  - Clopper–Pearson: bisection until the bracket is two adjacent f64 values (at most 2000
    steps; about 60–70 for typical bounds).
  - Frames: O(m log m) in the number of intervals.
  - Gate: O(records · log records) plus one bootstrap per wall comparison.
- **Measurement scope.**
  - wall: inputs for `iter_with_setup` are built before the timer and outputs are dropped after
    it. For `iter`, the return value is dropped inside the timed region.
  - icount with setup: the count is routine + drop(output) − drop(input).
  - Loop overhead (a few instructions) is included in all modes.
- **Provenance.** Every record carries:
  - machine: CPU, cpu_id, cores, flags subset, cache, RAM, kernel, virtualization, clocksource;
  - toolchain: rustc, profile, opt-level, target, target_cpu, target features;
  - git commit and dirty flag (paths under `docs/benchmarks/results/` are excluded);
  - load averages before and after, steal ticks, CPU affinity and scheduler;
  - the exact command, and the raw samples or counter totals.

  For `--b-exe`, arm B's toolchain is the one that executable reports, and its git commit is
  `null`.

## Tests

`cargo test -p vx-bench` runs the following:

- **Unit tests** cover each module:
  - JSON: round trips, strict rejection of invalid input, depth limit;
  - SplitMix64 reference values;
  - statistics: hand-computed values, bootstrap reproducibility, a hand-derived two-group
    bootstrap CI, binomial CDF against direct summation, order-statistic coverage and
    minimality for n ≤ 120, and hard-coded references from `tests/ref/stats_ref.py`;
  - cachegrind output parsing and geometry validation;
  - config parsing;
  - frames parsing and analysis;
  - gate rules;
  - `/proc` parsers and the civil-date conversion;
  - the runner's warm-up, iteration sizing and setup variants.
- `tests/stats_reference.rs` runs the independent Python reference (standard library only:
  exact integers and 50-digit `decimal`; no scipy) and compares 35 values. It is skipped when
  `python3` is absent.
- `tests/alloc_counting.rs` installs the counting allocator and checks exact per-tag counts
  (alloc, zeroed alloc, realloc, nested tags, cross-thread tags, peak, disabled state).
- `tests/e2e.rs` is an end-to-end self-test in which the test binary is the benchmark binary:
  - wall: reduced protocol; checks fields, raw samples, and the recomputed median of medians;
  - A/B: ABAB interleaving and the ratio record;
  - alloc: exact counts, and setup excluded;
  - icount, when valgrind is present: two complete runs give **identical** instruction counts,
    the N/2N/3N runs are exactly linear, a 2× workload gives 2.00 ± 0.05× Ir, the A/A ratio is
    exactly 1, and the 9 MiB / 96 MiB presets are accepted. On an AVX-512 build it checks the
    refusal instead;
  - `vx-bench-gate`: pass on identical runs, fail with exit 1 on a doctored +10 % Ir record,
    and exit 2 on a usage error;
  - `vx-bench-frames`: an injected hitch count is recovered exactly, and `insufficient n` is
    reported for a short stream.
- `examples/aa_calibration.rs` contains a unit test (`test = true`) checking that the
  pointer-chase table is one full cycle.

`examples/selftest.rs` is a small demonstration binary. `examples/aa_calibration.rs` is the A/A
noise-calibration benchmark. Its results and exact commands are in
`docs/benchmarks/0002-vm-noise-calibration.md`.

## Known limitations / not implemented

- **Not implemented:**
  - PresentMon CSV ingestion: frames mode reads only `FrameRecord` JSONL.
  - Gating of frames records.
  - A paired (per-invocation-pair) A/B bootstrap: the ratio CI is unpaired.
  - LTO detection: `toolchain.lto` is always `null`.
  - GPU description: `machine.gpu` is always `null`.
  - Hardware performance counters (perf events).
- **Frames records** describe the machine that ran the analysis, not the capture machine:
  `FrameRecord` streams do not carry machine information, and `machine_role` says so.
- **icount:**
  - Valgrind serialises threads, so multi-threaded kernels are measured with one thread
    running at a time.
  - Code that selects AVX-512 at run time (`is_x86_feature_detected!`) silently takes its
    non-AVX-512 path under valgrind.
  - Simulated misses are a model of a generic cache hierarchy, not of this CPU.
- **Alloc tags:** a free is attributed to the tag that is current on the *freeing* thread, not
  the tag of the allocation. The counters are per-process atomics, so concurrent allocation
  from other threads during a measurement is counted too.
- **Unsafe code:** the only `unsafe` is `src/alloc_unsafe.rs` (the `GlobalAlloc` forwarding
  impl), with `// SAFETY:` comments. Its test passes under Miri
  (`cargo +nightly-2026-12-01 miri test -p vx-bench --test alloc_counting`, and the `alloc::`
  unit tests with `--lib -- alloc::`). The rest of the crate (process spawning, valgrind, file
  I/O) is not run under Miri.
- **Wall times on this VM** are only comparable within one run, between ABAB-interleaved arms.
  The calibration report quantifies the noise. A 1-minute load above 1.5 at the start makes the
  gate's wall comparisons inconclusive.
