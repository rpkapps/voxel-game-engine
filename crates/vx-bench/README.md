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
<binary> --out PATH|-|none [--mode wall|icount|alloc] [--exact] [FILTER...]
<binary> --list | --help
```

`--help` lists every option. Records are appended where `--out` (or, without it, the
`VX_BENCH_OUT` environment variable) says: `-` means stdout, `none` discards them, a path ending
in `.jsonl` is a single file, and any other path is a directory with one `<id>.jsonl` per
benchmark (in the file name, characters outside `[A-Za-z0-9._-]` of the id become `_`, so
`aa/alu` is written to `aa_alu.jsonl`). A human-readable summary is printed on stderr unless
`--quiet` is given.

There is no default destination. A run with neither `--out` nor `VX_BENCH_OUT` measures
nothing: with no arguments at all, which is how `cargo test --benches` and
`cargo test --all-targets` run `harness = false` bench targets, it prints a note on stderr and
exits 0; with any other arguments (`cargo bench` passes `--bench`) it is an error, exit 2.
`--list` and `--help` need no destination. Until 2026-12-16 records went to
`<git toplevel>/docs/benchmarks/results/` by default, so a test run appended to the repository
(B-0005, review finding R6; the guard added then in the bench files covers debug builds only,
this rule covers release builds too). To write there now, name it:
`cargo bench -p <crate> -- --out "$(git rev-parse --show-toplevel)/docs/benchmarks/results"`.

### Modes

| mode | what it measures | how |
|---|---|---|
| `wall` | median wall time per iteration | Each arm runs in P fresh processes (default 5). These re-execute the current binary with the marker variable `VX_BENCH_CHILD` and a small env protocol (`VX_BENCH_PROTO=1`). Each process warms up for at least 1 s **and** at least 10 iterations, then takes N samples (default 30), each batched to at least 1 ms (k iterations; k is fixed per arm after the first invocation). A/B pairs run ABAB-interleaved. Results go through `std::hint::black_box`. Settings below these minimums are allowed, but the record is marked `"protocol": "reduced"`. |
| `icount` | instructions (`Ir`) and simulated cache events per iteration | Runs the benchmarked loop N, 2N and 3N times in three `valgrind --tool=cachegrind --cache-sim=yes` runs of the current binary: `per_iter = (C(2N) − C(N)) / N`, and `(C(3N) − C(2N)) / N` checks linearity (`ir_exact`). Process start-up, setup outside `iter` and harness code cancel exactly, so no client requests are needed. `iter_with_setup` adds three setup-only runs and subtracts them. I1/D1 are pinned to `32768,8,64`. LL presets: `32m` = `33554432,16,64` (default), `8m`, `9m`, `16m`, `96m` = `100663296,12,64`, or `size:assoc:line`. Several presets can be given with `--ll 32m,8m,96m`. N is calibrated natively so that N iterations of the measured loop (setup + routine for `iter_with_setup`) take about 20 ms, and rounded up to a multiple of 16. `--icount-iters N` fixes it. |
| `alloc` | allocations per iteration | Runs in-process. Requires the opt-in counting allocator (below). Gives exact global and per-tag counters for allocs, deallocs, reallocs and bytes, plus the peak of live bytes above the start. |
| `frames` | frame-time tails | `vx-bench-frames --id ID --out PATH [--refresh-hz 60] FILE.jsonl...` (`--out` required, no default) reads `FrameRecord` JSONL streams (report 07 §6.2). It computes nearest-rank quantiles p50/p90/p99/p99.9 with exact distribution-free order-statistic CIs, and reports `"insufficient n"` below the minimum n (6 / 36 / 368 / 3688 at 95%). Hitch (> 1.5 T) and stall (> 3 T) rates get Clopper–Pearson two-sided and one-sided upper bounds. |

**AVX-512 builds are refused in icount mode** because Valgrind 3.22 cannot decode EVEX
instructions, so such a build would die with SIGILL. This binary is checked with `cfg!`; an
external arm B (`--b-exe`) is first run natively for about 15 iterations so that it reports its
own target features, and is refused the same way. The refusal message explains how to build
an x86-64-v3 binary. In this repository that target CPU is set by `.cargo/config.toml`. Note that
`RUSTFLAGS` replaces config rustflags, so repeat the linker flag:

```text
RUSTFLAGS="-C target-cpu=x86-64-v3 -C link-arg=-fuse-ld=lld" \
    cargo build --release -p <crate> --example <bench> --target-dir target/x86-64-v3
```

**Valgrind runs with `--vgdb=no`,** the first option on its command line, which takes
precedence over `VALGRIND_OPTS` and `.valgrindrc` files (checked with valgrind 3.22). With
valgrind's default (`--vgdb=yes`) the client's `/proc/self/maps` lists a vgdb file whose name
holds the PID, and glibc's `pthread_getattr_np` parses that file at start-up, so the start-up
instruction count can depend on the number of digits of the PID (B-0005,
`tools/m0/gate4-icount.sh pid-check`). Start-up cancels in `per_iter`, but not in the raw
`N.Ir` totals of runs whose PIDs differ in length. Before 2026-12-16 vx-bench left vgdb at the
default and the M0 scripts set `VALGRIND_OPTS=--vgdb=no` instead.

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
vx-bench-gate --baseline base.jsonl --candidate cand.jsonl [--history aa.jsonl] [--allow-missing]
              [--allow-unjudged] [--pretty]
```

The gate prints one `vx-bench-gate/1` JSON object. Exit status: 0 pass, 1 fail, 2 usage or input
error. Input errors include a threshold that is not a finite number ≥ 0, a record in which one
object repeats a member name (the gate would read the first value, jq the last), and a record
key that occurs twice in the baseline files or twice in the candidate files: the message names
both places as `FILE:LINE`. The key is (id, kind, arm, params, LL geometry), and the gate
compares one baseline record with one candidate record per key. Until 2026-12-16 it silently
used the last record of a repeated key, so a file holding two runs, or a record relabelled to
another LL pin, went unnoticed; split runs into one file each. `--history` files may repeat
keys (a history is a series per key). The verdict is **fail** when:

- a gating comparison is a regression;
- no candidate record matches any baseline record (nothing was compared, e.g. an empty file);
- a baseline key has no candidate record, unless `--allow-missing` is given. A benchmark that
  crashed or was dropped writes no record, so passing on missing records would hide it;
- a gating comparison is *invalid* (a reduced-protocol wall record without `--allow-reduced`, or
  a record with missing data);
- a gating comparison is *inconclusive* or *incomparable*, unless `--allow-unjudged` is given;
- no gating comparison was judged (*regression*, *improvement* or *unchanged*) at all, even with
  `--allow-unjudged`. For example, a candidate whose wall records all started above the load
  limit proves nothing about a regression.

`failure_reasons` in the output says which, and `counts` counts every status. Comparisons that
are not gating (icount misses without `--gate-misses`, frames records) never cause a failure by
themselves, but a run in which only non-gating comparisons matched still fails, because nothing
was judged. An earlier version passed with inconclusive, invalid or incomparable gating
comparisons, so an all-inconclusive candidate passed (review finding, fixed). Rules per kind:

- **icount Ir** regresses when `|cand/base − 1| > max(0.5 %, history fence)`. For a record with
  `ir_exact: false` (baseline or candidate) the gate raises this threshold, and the misses' T
  below, to at least the spread of the record's two windows, `summary.max / summary.min − 1`.
- **icount L1/LL misses** are informational unless `--gate-misses` is given. A change counts when
  `|cand − base| > max(T · |base|, K / N)` per iteration: T = `max(2 %, history fence)` is the
  relative threshold (`--floor-misses`), K = 1 miss per measured window the absolute floor
  (`--floor-misses-abs`), and N = `harness.iters`. A per-iteration miss value is the count over
  the window of N iterations from N to 2N divided by N, so one stray miss in the window moves it
  by 1/N. B-0005 (interpretation 4) found such one-miss steps (LL misses 0.125 vs 0 per iteration
  between the two windows of `png/encode/level6`, N = 8) and noted that the purely relative rule
  reports `0 → 0.125` as a regression from a zero baseline. With K = 1 that step is *unchanged*,
  and `0 → 0.25` (two misses) is a regression. The floor is one miss per window, not one per
  iteration: the first version of this rule (commit `7b3e351`) used 1 miss per iteration, which
  hid up to N misses per window and, for bases below 50 misses per iteration, raised the
  effective threshold above 2 % (review finding). Where T · |base| is the larger bound, a
  positive base is judged on its ratio, as before the floor existed. Where the floor is the
  larger, `threshold` records `K / (N · base)`, with a note, and the change is judged in misses
  per window: each value times N, rounded to the integer it is within 1e-9 of. Without the
  rounding a one-miss step at N = 7 would be a regression, since `29 / 7 · 7 − 28 / 7 · 7 > 1`
  in f64. A base ≤ 0 (zero, or negative, which the setup subtraction can give) has no ratio: the
  difference alone is judged, with the note "baseline value is zero" (or "negative") when the
  value changed; an unchanged value, such as the common 0 → 0, gets no note. A record without
  `harness.iters` gives *invalid* miss comparisons. Ir keeps its purely relative rule.
  `--floor-misses-abs 0` restores the purely relative rule used before 2026-12-16 for positive
  bases; from a zero base any rise then counts, as it did before. Miss comparisons are
  *incomparable* when the two records used different N: per-iteration misses of a kernel whose
  state evolves between iterations depend on N (the A/A calibration measured 2.1 % for the
  pointer chase between N = 16 and N = 32). Pin `--icount-iters` for miss baselines.
- **wall** regresses (or improves) when the ratio-of-medians bootstrap CI excludes 1 **and** the
  change is greater than the threshold `max(3 %, fence)`. It is *unchanged* only when the whole
  CI lies within 1 ± threshold. A CI that includes 1 but reaches past the threshold shows
  neither a change nor its absence: the comparison is *inconclusive* with an "underpowered"
  note (review finding: such comparisons used to count as *unchanged*). A comparison is also
  *inconclusive* when a run started at 1-minute load > 1.5, *invalid* for reduced-protocol
  records (unless `--allow-reduced`), and *incomparable* across CPU model, target_cpu or
  opt-level. A record without a load reading (load_start null, as on Windows, which has no
  `/proc/loadavg`) gets the note "load unknown; load rule not applied", and the load rule is not
  applied to it.
- **wall comparisons always gate.** ADR 0004 §1 says memory-bound wall time never gates, but
  records carry no evidence class, so the gate cannot tell a memory-bound kernel from an ALU one.
  Until records carry one (an open follow-up), keep memory-bound kernels out of wall baselines
  that are used as gates, or pass `--allow-unjudged` and read the notes.
- **alloc** counters are exact, so any change counts.
- **frames** records are not compared.

The history fence is Q3 + 1.5·IQR of the historical relative changes. A/A records (`ab.ratio`)
count as history.

The missing-record, unjudged-comparison and underpowered rules are newer than
`docs/benchmarks/0002-vm-noise-calibration.md`, whose appendix ran the gate built from commit
`18dccb1`. That document's "Later gate changes" notes give the current verdicts on its data: the
wall pairs fail with default settings and with `--max-load 100` (pass with `--history`), and its
"fixed N (run 1) vs auto N (run 3)" command (`--gate-misses`) fails on 24 missing keys and 8
incomparable gating miss comparisons (pass with `--allow-missing --allow-unjudged`).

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
- **Accuracy.** The unit tests cover the ranges named below. Values outside them were measured
  once during the independent review (2026-12-16) with the functions of `tests/ref/stats_ref.py`
  (exact integers, 50-digit `decimal`) or exact Python fractions; they are not re-checked by a
  test.
  - Order-statistic ranks match an exact integer-arithmetic reference (tested n ≤ 36 000;
    n = 108 000 at q = 0.999 also matched when checked once).
  - Clopper–Pearson bounds match a 50-digit reference to a relative 1e-9 (tested n ≤ 108 000).
    Accuracy degrades with n because `ln Γ(n)` loses absolute precision: measured relative
    errors were ≤ 3e-10 at n = 2.6e5 and 1e6, and 1.5e-8 at n = 1e7 (x = 1).
  - The binomial CDF matches log-space direct summation to 1e-12 absolute for n ≤ 100. Against
    exact rational arithmetic, measured absolute errors were up to 8e-12 at n = 1e4 and 6e-11
    at n = 1e5.
  - `ln Γ` is accurate to about 1e-13 relative, checked against factorials, Γ(1/2) and Stirling.
    Against Python's `math.lgamma` at 2 409 points in [1e-3, 1e10), the relative difference was
    ≤ 1.4e-14 where |ln Γ| > 0.1 and the absolute difference ≤ 2.5e-15 elsewhere.
- **Complexity.**
  - Bootstrap: O(B · n log n) (each resampled invocation is sorted for its median).
  - Order-statistic CI: O(log n) binomial-CDF evaluations (binary search over ranks).
  - Clopper–Pearson: bisection until the bracket is two adjacent f64 values (at most 2000
    steps; about 60–70 for typical bounds).
  - Frames: O(m log m) in the number of intervals.
  - Gate: O(records · log records) plus one bootstrap per wall comparison.
- **Measurement scope.**
  - wall: inputs for `iter_with_setup` are built before the timer and outputs are dropped after
    it, so all k inputs of a sample are alive at the same time. For `iter`, the return value is
    dropped inside the timed region. The ≥ 1 s warm-up is wall time and includes setup time.
  - icount with setup: the count is routine + drop(output) − drop(input).
  - Loop overhead (a few instructions) is included in all modes.
- **Provenance.** Every record carries:
  - machine: CPU, cpu_id, cores, flags subset, cache, RAM, kernel, virtualization, clocksource;
  - toolchain: rustc, profile, opt-level, target, target_cpu, target features;
  - git commit and dirty flag (paths under `docs/benchmarks/results/` are excluded);
  - load averages before and after, steal ticks, CPU affinity and scheduler;
  - the environment variables that change a measurement without changing the binary:
    `env.valgrind_opts` (`VALGRIND_OPTS`) and `env.glibc_tunables` (`GLIBC_TUNABLES`), each a
    string or `null` when unset, and `env.malloc_vars`, an object with every `MALLOC_*`
    variable (glibc's allocator settings) by name. A name that occurs twice in the environment
    block is recorded once, with its first value (the one `getenv` returns). Records made
    before 2026-12-16 lack them;
  - the exact command, and the raw samples or counter totals.

  For `--b-exe`, arm B's toolchain is the one that executable reports, and its git commit is
  `null`. The `--b-exe` path is canonicalised (a bare name is never looked up on `PATH`).

## Tests

`cargo test -p vx-bench` runs the following:

- **Unit tests** cover each module:
  - JSON: round trips, strict rejection of invalid input, depth limit;
  - SplitMix64 reference values;
  - statistics: hand-computed values, bootstrap reproducibility, hand-derived replicate
    distributions for group-level (two constant groups) and within-group (one group) resampling,
    binomial CDF against direct summation, order-statistic coverage and minimality for n ≤ 120,
    and hard-coded references from `tests/ref/stats_ref.py`;
  - cachegrind output parsing and geometry validation (including overflowing geometries), and
    the valgrind argument list (`--vgdb=no` first);
  - config parsing (including non-UTF-8 arguments, and no default output);
  - frames parsing and analysis (including backwards timestamps), and `--out` being required;
  - gate rules, the verdict on missing or unmatched candidate records, on invalid, inconclusive
    and incomparable gating comparisons (with and without `--allow-unjudged`) and on candidates
    with no judged gating comparison; underpowered wall comparisons (a wide CI is *inconclusive*,
    a CI inside the threshold *unchanged*); the note on records without a load reading;
    threshold validation; the absolute miss floor of one miss per window (at N = 8, 0 → 0.125
    and 0.125 → 0.25 *unchanged*, 0 → 0.25 and 0 → 0.875 regressions; 100 → 107 and 10 → 10.9
    still regressions; the floor scaling with N; one-miss steps at N = 7 and N = 49 *unchanged*
    through the rounding; *invalid* without `harness.iters`; Ir unaffected; the old verdicts
    with `--floor-misses-abs 0`); repeated member names and repeated record keys (both places
    named; history exempt);
  - `/proc` parsers, the recorded environment variables (a name repeated in the environment
    block keeps its first value, as with `getenv`) and the civil-date conversion;
  - the runner's warm-up, iteration sizing, setup variants, icount calibration of
    `iter_with_setup` (setup cost included), per-runner scratch directories, `--b-exe`
    resolution, a repeated params key, and runs without an output destination (no arguments:
    nothing registered or written; `--bench` or `--mode alloc`: an error; `--list`: allowed).
- `tests/stats_reference.rs` runs the independent Python reference (standard library only:
  exact integers and 50-digit `decimal`; no scipy) and compares 35 values. It is skipped when
  `python3` is absent.
- `tests/alloc_counting.rs` installs the counting allocator and checks exact per-tag counts
  (alloc, zeroed alloc, realloc, nested tags, cross-thread tags, peak, disabled state).
- `tests/e2e.rs` is an end-to-end self-test in which the test binary is the benchmark binary:
  - wall: reduced protocol; checks fields, raw samples, and the recomputed median of medians;
    an expensive setup is excluded (setup-alu < 2× the plain routine);
  - A/B: ABAB interleaving and the ratio record, in-binary and with `--b-exe`;
  - alloc: exact counts, and setup excluded;
  - every record carries `env.valgrind_opts`, `env.glibc_tunables` and `env.malloc_vars`, and a
    run of the test binary as an ordinary benchmark binary (alloc mode) with `VALGRIND_OPTS`,
    `GLIBC_TUNABLES` and `MALLOC_ARENA_MAX` set records those values;
  - icount, when valgrind is present: two complete runs give **identical** instruction counts,
    the N/2N/3N runs are exactly linear, a 2× workload gives 2.00 ± 0.05× Ir, the A/A ratio is
    exactly 1, the 9 MiB / 96 MiB presets are accepted, a 5× setup is subtracted to within 16
    Ir/iter of the plain routine (measured: identical), `--b-exe` with the same binary gives a
    ratio of exactly 1, an external executable reporting AVX-512 features is refused before
    valgrind runs, and the recorded child command starts `valgrind --vgdb=no`. On an AVX-512
    build it checks the refusal instead;
  - `vx-bench-gate`: pass on identical runs, fail with exit 1 on a doctored +10 % Ir record, on
    an empty candidate, on an incomplete candidate (pass with `--allow-missing`), on invalid
    (reduced-protocol) comparisons and on all-inconclusive comparisons (a copy of the records
    with `load_start` set to 99; also with `--allow-unjudged`), exit 2 on usage errors
    (unknown flag, NaN threshold) and on a candidate or a baseline given twice (repeated keys,
    with no verdict printed; a history given twice is accepted). The checks about other rules
    pass `--max-load 1000 --floor-wall 10`, so that neither the machine's load nor the wide CIs
    of the reduced test protocol make them inconclusive;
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
- **Confidence labels:** JSON keys are named `ci95`, `ci95_clopper_pearson` and
  `upper95_one_sided` (schema names) even when `--confidence` sets another level, and the frames
  text summary always prints `CP95`/`upper95`. The level actually used is recorded in
  `summary.confidence` (wall) and `harness.confidence` (frames).
- **Wall A/B:** each arm sizes its own k in its first invocation, so arms A and B may use
  different batch sizes (the ratio is per iteration).
- **Frames records** describe the machine that ran the analysis, not the capture machine:
  `FrameRecord` streams do not carry machine information, and `machine_role` says so.
- **icount:**
  - Valgrind serialises threads, so multi-threaded kernels are measured with one thread
    running at a time.
  - Code that selects AVX-512 at run time (`is_x86_feature_detected!`) silently takes its
    non-AVX-512 path under valgrind.
  - Simulated misses are a model of a generic cache hierarchy, not of this CPU.
  - Valgrind also reads options from `~/.valgrindrc` and `./.valgrindrc`. The records carry
    `VALGRIND_OPTS` but not the contents of those files; vx-bench's own options (`--vgdb=no`,
    the tool, the cache geometries, the output file) take precedence over them.
  - Records carry only the environment variables named under Provenance, not the whole
    environment. Other details of the process change the simulated misses too: B-0005 (R3) saw
    one more 500-byte environment variable, or a longer `--out` path, move one kernel's L1
    misses from 98 to 106 or 107 per iteration with Ir unchanged. A record cannot show that two
    runs had the same environment.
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
