# ADR 0004: Benchmark discipline

- **Status:** Accepted
- **Date:** 2026-12-15
- **Decides:** D8; ruling R2 (build target); evidence classes; work meters; the `vx-bench`
  harness; CAL-1; B-ISA; work/span tick accounting.

## Context

The engine must hold 60 Hz with no hitches under destruction on three tiers (AGENTS.md §1), but
this VM has no GPU and is noisy. The measured facts:

- **Wall-time noise on this VM** [MEAS r07 §4.1(a)], 300 samples × 3 processes:

  | Kernel | Within-process CV | Between-process spread of medians |
  |---|---|---|
  | ALU (xorshift + popcount) | 1.4–10.2% | 1.4% |
  | Pointer chase, 256 MiB | 21–26% | **1.70×** |
  | Streaming RMW, 256 MiB | 7.9–13.4% | 5% |

  A constant 4.2 ms ALU workload in a 60 Hz loop showed p99/p50 = 1.42–1.59 [MEAS r07 §4.1(c)]:
  frame-time tails cannot be judged here. Rankings in 01 Table C flipped between runs and point
  queries swung 2.6× [MEAS c-skep §2.4, M1].
- **Cache hierarchy:** this VM has 504 MiB of L3 [c-skep H1]; a LOW CPU has 9–16 MB
  [RECALLED c-skep H1]. Cachegrind's default LL model is the host L3 (536,870,912 B, 32-way);
  pinning `--LL=33554432,16,64` turned 1,052,860 LL misses into 5,000,435 on the same run
  [MEAS r07 §4.1(b)].
- **Instruction counts:** single-threaded `I refs` were identical in 3/3 runs [MEAS r07]. With 3
  workers and fine jobs, Ir varied by 0.07% (parking) and 0.7% (spinning), and spinning added
  3.5–4.2% [MEAS c-eng X3].
- **Valgrind and AVX-512:** valgrind 3.22 cannot decode AVX-512; a `target-cpu=native` binary
  dies with SIGILL, and runtime detection silently takes the non-AVX-512 path [MEAS r07]. Slowdown
  ≈ 16–17× (ALU) and ≈ 9× (memory-bound), start-up ≈ 0.25 s [MEAS r07].
- **Build target changes conclusions:** report 03's bit-plane moments speed-up is 1.57× with
  `native` (AVX-512) and 4.89× with `x86-64-v3`; absolute cost +44% (208 vs 144 ns/brick)
  [MEAS c-skep §2.3]. Reports 01 and 05 built for baseline x86-64 without POPCNT [c-skep H1].
  The workspace `.cargo/config.toml` set no `target-cpu` when this ADR was written (ADR 0019 L20
  adds it).
- **"Core-ms" is undefined:** measured on a 2.3 GHz server core whose ratio to a LOW desktop core
  is unknown; the error could be ±2× either way [c-skep H1].
- **Averages hide spikes:** sub-rate solvers give per-tick peaks of 2–4× the average unless sliced,
  and with 2 workers the critical path, not the sum, sets the tick time [EST c-skep H2].
- **GPU:** nothing was timed on a real GPU; lavapipe is correctness-only (SYN). The RADV null
  device compiles WGSL to AMD ISA offline: a `vx_trace` prototype used 36 VGPRs → 7 waves/SIMD on
  polaris10, with a 58-instruction inner voxel step (33 VALU) [MEAS c-skep §2.1].
- **Provenance:** one of 02's compile-time figures (0.15 s) was taken from a failed build
  [MEAS c-eng E6].
- **Harness cost:** criterion 0.8.2 is 49 crates and 12.0 s / 19.6 s clean (debug/release) and
  adds no needed capability [MEAS r07].

## Options considered

| Question | Options | Evidence | Chosen |
|---|---|---|---|
| CI gate | wall time; instruction counts (Ir) and simulated misses; work meters | Memory-bound wall spread 1.70× [MEAS r07]; Ir identical single-threaded [MEAS r07] | **Ir + simulated misses as a regression tripwire; work meters as the stability gate** |
| Build target for benchmarks | `native`; baseline `x86-64`; `x86-64-v3` | 1.57× vs 4.89× vs 4.03× speed-up [MEAS c-skep §2.3]; valgrind SIGILL on AVX-512 [MEAS r07] | **`x86-64-v3`** (R2), AVX-512 as an equivalence-tested variant |
| CPU unit | VM core-ms; calibrated LOW units | ±2× unknown error [c-skep H1] | **LOW units via CAL-1** |
| Tick budget form | average core-ms; work and span per tick | Peaks 2–4× average [EST c-skep H2] | **Work/span (B-TICK)** |
| icount under threads | multi-worker; inline W = 0 | 0.07–0.7% Ir variation multi-worker [MEAS c-eng X3] | **Inline single worker** |
| Harness | criterion; divan/tango; in-house | criterion 49 crates [MEAS r07] | **In-house `vx-bench`** (estimated 600–900 lines [EST r07]) |

## Decision

### 1. Three evidence classes (07 §1 item 2)

Every acceptance criterion and every benchmark record names its class:

| Class | What | Where it runs |
|---|---|---|
| (a) counters | Ir, simulated cache misses at a pinned LL, work units, bytes, hashes, steps per ray, B-ISA statistics | here, CI |
| (b) relative CPU wall time | ALU-bound kernels only, effects ≥ 2%, ≥ 5 invocations [MEAS r07 reading 1] | here, idle VM |
| (c) real-GPU / real-PC timing | frame-time tails, GPU pass ms, PresentMon | tier hardware (M8, 07 §6.5) |

No frame-time tail criterion is judged on this VM. Memory-bound wall time never gates.

### 2. Build target (R2)

- The benchmark and CI baseline is `-C target-cpu=x86-64-v3` (AVX2, BMI2, FMA available to the
  compiler). Simulation code must not rely on FMA contraction; Rust never contracts implicitly
  (ADR 0002 §4).
- An AVX-512 build is a variant, equivalence-tested by B-SIMD-DET (state hashes equal).
- Valgrind gates run only on `x86-64-v3` builds.
- Every record carries `target_cpu`. No number from a `native` or baseline-`x86-64` build is
  cited as a tier cost without a re-run on `x86-64-v3`.

### 3. Work meters (07 N1)

- Every subsystem exposes `WorkMeter { unit, used, cap }` per tick or frame: upload bytes, voxels
  edited, bricks relabelled, BCG nodes visited, solver iterations, rays dispatched, fragments
  simulated, and so on.
- Simulation caps are `SimProfile` values (ADR 0002 §2, R1); presentation caps are tier preset
  values.
- CI replays DS1–DS10 and adversarial cases (07 N7) and asserts every meter ≤ cap every tick and
  that queues drain within K ticks.
- A `sim_stall_ms` meter is asserted 0 on DS1–DS9 (c-skep M3).
- Real hardware only re-measures cost per unit (CAL-1, 07 N2).

### 4. Instruction-count mode (`vx-bench icount`)

- `valgrind --tool=cachegrind --cache-sim=yes` with LL pinned; variants 9, 16 and 32 MiB
  (c-skep H1; M0 gate (4)).
- The job system runs **inline** (W = 0, items on the caller in item order, no spinning); spin
  limits are counted in iterations, not microseconds (c-eng E12).
- Significance: change > Q3 + 1.5·IQR of the benchmark's A/A history, with floors of 0.5% for Ir
  and 3% for ALU wall time (07 N6). 06's ±1% gate is removed (c-eng E12).
- Ir is a regression tripwire, never the sole basis of a decision between candidates: Ir does not
  see memory-level parallelism, prefetchers or SIMD width (c-skep L1).

### 5. Wall mode and statistics (07 §6.1, §6.3, §6.4)

- Warm-up ≥ 1 s and ≥ 10 iterations; samples batched to ≥ 1 ms; N ≥ 30 samples per invocation;
  P ≥ 5 invocations; A/B interleaved ABAB. A/B results that decide anything use ≥ 10 interleaved
  processes (c-skep M1).
- Point estimate: median of per-invocation medians; hierarchical percentile bootstrap, B = 2000,
  fixed-seed RNG. Report a ranking only when the CI of the ratio excludes 1 and the change
  exceeds the §4 fence. Always print min and max.
- Record load and steal before and after; discard runs starting at 1-minute load > 1.5; pin
  single-thread runs with `taskset`; `chrt` only for runs under 1 s.

### 6. CAL-1 and LOW units (SYN §3.2)

- A 5–8 kernel suite (popcount-heavy, pointer-chasing, streaming, branchy scalar, f32 SIMD) runs
  on this VM and on one LOW and one MID reference PC, giving per-tier conversion factors with
  ranges.
- CPU budgets are stated in LOW units. Until the factors are published, every core-ms budget is
  labelled "unvalidated".
- Units clarified by ADR 0019 L7: `SimProfile` quotas are work units sized in LOW core-ms; a
  per-tier budget column (PF-4, frame budgets) is in that tier's reference-CPU core-ms, converted
  with that tier's CAL-1 factor.

### 7. B-ISA (SYN §3.2)

- `vx_trace` and other hot WGSL kernels are compiled offline through the RADV null device for
  polaris10, navi10 and navi33; VGPRs, waves/SIMD, spills and VALU instructions per step are
  recorded.
- Rule: no spills and ≥ 5 waves per SIMD on Polaris, or restructure before any B1 run.
- (steps × VALU instructions per step) is the pre-registered GPU cost proxy until real GPUs
  exist (ADR 0008, B-FMT-1).

### 8. Work/span tick accounting (c-skep H2, B-TICK)

- Per-job work (Ir in inline mode) and dependencies are recorded during replays. Reported: T₁
  (work), T∞ (span), Brent's bound T₁/p + T∞ for p = 2 and 3, stall ms, per-tick peak / average.
- LOW passes if span ≤ 12 ms in LOW units with W = 2, stall = 0, and every sub-rate solver's peak
  ≤ 1.25× its average [ALLOC SYN §3.2].

### 9. Provenance (AGENTS.md rule 1, c-eng E6)

- One JSONL record per result in `docs/benchmarks/results/`, schema per 07 §6.2 (`BenchResult`:
  git, command, machine, toolchain incl. `target_cpu`, env incl. load, steal and
  `lp_num_threads`, params, summary, counters), plus `exit_status`, `stderr_tail` and
  `artifact_exists`.
- `vx-bench` refuses to record a sample whose command failed. Every script sets
  `set -o pipefail`.
- Each record or record set gets a `docs/benchmarks/NNNN-*.md` note with question, method,
  machine and the raw file, as B-0001 does.

### 10. Harness

`vx-bench` is in-house with zero third-party dependencies and four modes: `wall`, `icount`,
`frames` (tail statistics with order-statistic CIs; "insufficient n" below the minimum), `alloc`
(tagged counting allocator) (07 §6.1). The hitch flight recorder (07 N5) lives on the engine
side.

## Consequences

**Positive**

- Frame stability under destruction becomes testable here, deterministically, through meters.
- Benchmarks reflect the target ISA; AVX-512-only wins cannot leak into tier budgets.
- Failed builds and noisy runs cannot become evidence.

**Negative**

- Valgrind is ≈ 9–17× slower than native [MEAS r07]; 50 scenarios of ~100 ms cost ≈ 1.6 min
  [EST r07].
- AVX-512 code paths are not covered by the icount gate (c-skep L1); they rely on B-SIMD-DET.
- Until CAL-1's hardware half (M8), every CPU budget remains "unvalidated".

**Follow-ups**

- Set `target-cpu=x86-64-v3` for benchmark and CI builds (the workspace config set none when this
  ADR was written).
  Settled by ADR 0019 L20: `.cargo/config.toml` adds `-C target-cpu=x86-64-v3` for
  `x86_64-unknown-linux-gnu`.
- **LL geometry for the 9 MiB pin.** Cachegrind needs a power-of-two set count. Checked while
  writing this ADR (`valgrind --tool=cachegrind --cache-sim=yes --LL=<size,assoc,64> /bin/true`,
  valgrind on this VM, 2026-12-15): 9 MiB is rejected at 16-way and 12-way ("Cache set count is
  not a power of two") and accepted at 9-way; 16 MiB and 32 MiB are accepted at 16-way. 96 MiB at
  16-way is rejected [MEAS c-eng X8]. M0 gate (4) and B-ST-1's "LL = 9 MiB" must state the
  associativity (open, README). Settled by ADR 0019 L18: `--LL=9437184,9,64` (LOW, 9 MiB),
  `--LL=16777216,16,64` (16 MiB), `--LL=33554432,16,64` (32 MiB, CI default).
- Miri is not available for the installed stable toolchain [MEAS c-eng X7; re-checked with
  `cargo miri --version` while writing this ADR]. AGENTS.md rule 7 ("run under Miri where
  possible") needs either a nightly toolchain with Miri or a recorded exception (open). Settled by
  ADR 0019 L19: a pinned `nightly-2026-12-01` is installed only for `cargo +nightly-2026-12-01 miri
  test -p <crate>`; builds stay on stable 1.97.0.
- Run the A/A history nightly to populate the §4 fences.
- B-STAT-2 (07 N3, paired-replay A/B variance reduction) is unmeasured.

## Verification

- M0 exit gates (4) icount record with LL pinned, (5) VM half of CAL-1, (6) this ADR.
- **CAL-1**, **B-ISA**, **B-TICK** (SYN §3.2), **B-DET-2 / B-SIMD-DET** (`x86-64-v3` vs AVX-512).
- M3 exit gate (2): B-ISA in CI, no spills and ≥ 5 waves per SIMD on Polaris for `vx_trace`.
- M7 exit gate (3): every acceptance criterion with Here = c runs in CI with work meters asserted.
- M8: hardware half of CAL-1; B1 first.

## Supersedes / Related

- Supersedes: 02's "p99 ≤ 1.25 × median" (07 §1 item 1); 06's ±1% Ir gate; 02's 0.15 s
  incremental figure (c-eng E6).
- Related: 0002 (determinism, golden keys), 0003 (compile-time gates), 0008 (O1 rule uses B-ISA),
  0018 (job system inline mode).
- Amended by ADR 0026 (L48: which records emit `BenchResult` JSONL; `--gate-misses` baselines).
