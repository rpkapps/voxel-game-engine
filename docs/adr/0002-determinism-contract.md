# ADR 0002: Determinism contract

- **Status:** Accepted
- **Date:** 2026-12-15
- **Decides:** D1, D2, D3 (determinism parts), D4; ruling R1; R2 as it applies to simulation code.

## Context

- AGENTS.md rule 4: simulation is bit-reproducible for a given seed and input stream on the same
  build/platform. No `HashMap` iteration order, wall-clock time, thread-scheduling order or
  uninitialised data may influence simulation state.
- The reports leak non-determinism at their seams (c-eng E1): 03 prioritises structural work by
  distance to camera and has an overload policy with no stated trigger; 06's late fixed-latency
  job blocks the tick; 07 writes tier-specific structural latencies into acceptance. The reference
  engine uses wall-clock budgets, `std::async` jobs and `unordered_map` iteration while drawing
  random numbers [READ r03 §1].
- GPU float results are not reproducible. Over 2²⁰ rays [MEAS c-eng X1]: plain f32 CPU vs
  lavapipe 0 hit mismatches; FMA contraction 182; reciprocal 1 ULP off 376; f64 reference 429.
  WGSL allows reassociation, fusion, 2.5-ULP division, and may assume no infinities or NaNs
  [READ c-eng X10].
- lavapipe output depends on host ISA caps: one float shader gave three distinct hashes across
  `nosse` / `sse2`–`sse4.1` / `avx`+; an integer DDA had 1,423 mismatches under `nosse`
  [MEAS c-eng X2].
- Parallel reductions: an ordered combine gave 1 bit pattern over 1–4 threads × 10 runs; rayon's
  adaptive `sum` gave 21 over the same 40 runs, at equal speed (6.6 vs 6.9 ms) [MEAS r06].
- Lane-width-dependent float reductions differ between AVX2 and AVX-512 (c-eng E8); `std::simd` is
  unstable on Rust 1.97 [MEAS c-eng X7].
- Cost reference: Jolt reports ≈ 8% for cross-platform determinism [READ r03, confirmed c-skep §1].

## Options considered

| Question | Options | Evidence | Chosen |
|---|---|---|---|
| Authority | (a) GPU-assisted simulation (02 N2 GPU edit operators, GPU fields); (b) CPU-authoritative, GPU cosmetic only | (a): cross-vendor float non-reproducibility (above); readback adds 1–3 frames (03 §1). (b): only design that satisfies rule 4 and is testable without a GPU (c-eng §2) | **(b)** |
| Simulation budgets | (a) per-tier core-ms quotas (03 §6.4/§6.7, 07 DE-5); (b) one recorded `SimProfile` in work units (c-eng E1) | (a) makes outcomes a function of tier and load: replays from one machine diverge on another (c-eng E1) | **(b)**, R1 |
| Priority and activity | (a) camera-relative (03 §6.4, P9); (b) simulation-owned focus points | (a): headless replays, debug cameras and VXP `render.capture` would change the simulation (c-eng E1) | **(b)**, R1 |
| CPU↔GPU comparison | (a) op-for-op float mirrors (02 N2, 04 B-L3, 05 N4); (b) kernel classes with a tie-aware oracle (c-eng E4) | (a) holds on lavapipe only; of the mismatches above, 182/182, 376/376 and 428/429 were adversarial rays [MEAS c-eng X1] | **(b)** |
| Reductions | (a) rayon / native-width SIMD; (b) ordered combine, fixed virtual width | 21 vs 1 bit patterns [MEAS r06]; AVX2 vs AVX-512 lane counts (c-eng E8) | **(b)** |

## Decision

### 1. Authority (D1)

- Simulation state is CPU-only and authoritative. The GPU never feeds back into simulation state.
- GPU cosmetic simulation (sparks, dust, smoke detail) may never write simulation state.
- Gameplay queries read simulation data only; `gameplay_light_level` is computed on the CPU
  (D26). Simulation-visible ray queries are clamped to the simulation window (c-eng E10; ADR 0007).

### 2. Time, tick and `SimProfile` (D2, R1)

- Fixed 60 Hz tick. Wall-clock time never enters simulation state.
- `SimProfile` holds every budget that changes simulation results, in work units: L2 iteration
  caps, field sub-steps, admission slices and the edit budget (D2, D13), fragment and active-cell
  quotas (c-eng E1), simulation-window radii (`vx-lod`, SYN §4.2).
- **`SimProfile` values are fixed per game/world (R1)** and recorded in every save, replay and VXP
  session header (c-eng R2). Hardware tiers change presentation parameters only.
- Overload responses read deterministic work meters computed from simulation state, never
  measured time (c-eng R1). Time-driven adaptation is allowed only in presentation (render
  resolution, VSRC caps, upload budgets) (c-eng E1).
- Simulation priority, activity windows and fragment LOD use focus points, never the camera
  (ADR 0007).
- Rendering interpolates between epochs and may run at 120 Hz (D2, ADR 0006).

### 3. Parallel execution (D3; mechanics in ADR 0018)

- Static decomposition in key order, dynamic scheduling, results combined in item order.
- No rayon on simulation paths.
- Float reductions use a fixed virtual width combined in a fixed tree, identical for scalar, AVX2
  and AVX-512 code (c-eng E8 suggests 16 partial sums). No `std::simd` in Class I code until it is
  stable (D3).
- Fixed-latency jobs apply at a due tick set by `SimProfile` and the job's work, never "when
  ready" (06 N2, c-eng E1).

### 4. Arithmetic and ordering

- Integer or fixed-point arithmetic for every grid simulation (granular, water, fire, ledgers)
  (03 §1 item 10).
- f32 only with a fixed evaluation order (rigid bodies, RBSM). No FMA: Rust does not contract
  `a*b+c` implicitly [RECALLED r06 §3.3]; explicit `mul_add` and fused intrinsics are banned in
  simulation crates (03 §1 item 10, R2).
- Transcendentals only from `vx_core::dmath`; IEEE basic operations and `sqrt` are allowed
  (05 §6.8 rule 3; DEPENDENCIES.md). glam's transcendentals are not used on simulation paths, and
  glam's `fast-math` feature is never enabled (glam is bit-identical across platforms unless it
  is [SNIPPET r06 §3.3]).
- Large coordinates: lattice index in `i64`, only the in-cell fraction in `f32` (05 §6.8 rule 4).
- RNG is counter-based: `rng(seed, tick, stream, index) = hash64(...)`, no sequential state
  (06 §6.3). Generator randomness is `hash(seed, coords, purpose)` (05 §6.8 rule 1).
- Every simulation-visible loop iterates in Morton order of keys (01 §6.1); ties by
  `(BrickKey Morton, comp)` (03 §6.2). Pool slot ids are never simulation-visible (01 §6.1).

### 5. Kernel classes and the tie-aware oracle (D4, D19)

| Class | Examples | Rule | Comparison |
|---|---|---|---|
| **I — integer-exact** | mask maintenance, visibility-buffer ids, compaction with sorted keys (c-eng E4) | CPU and GPU results bit-identical | Exact hashes. On pinned lavapipe: 0 mismatches vs the CPU twin. |
| **F — float, traversal** | `vx_trace` and its CPU twin in `vx-raycast` (D19) | No FMA contraction; guarded reciprocals; no infinities or NaNs by construction; comparison order is part of the specification (D4, c-eng R6) | 0 hit mismatches vs the CPU twin on lavapipe (D19). Against the f64 oracle, differences only on rays it flags as ties (argmin tie or entry within an ulp-scaled ε of a voxel boundary) (D4, c-eng E4). |
| **F — float, shading** | lighting, sky, VSRC | Same hygiene | Against a simple, independent CPU reference by FLIP; never op for op (c-eng R5). |

- Golden key = (Mesa version, LLVM version, llvmpipe ISA caps, OS arch). CI pins
  `GALLIUM_OVERRIDE_CPU_CAPS` and `LP_NUM_THREADS` (D4, c-eng E11/R7).
- Every lavapipe test runs at ≥ 2 threads, twice, to expose order dependence (07 §1 item 5); an
  atomic-append order changed in every run with ≥ 2 threads [MEAS r07].
- Adversarial ray sets include axis-aligned and 45° rays from integer and half-integer origins
  (c-eng E4).
- CPU twins assert finiteness under `debug_assertions` (c-eng E4).

### 6. Banned in simulation crates

| Banned | Reason | Enforcement |
|---|---|---|
| `std::time::Instant::now`, `SystemTime::now` | D2, R1 | clippy `disallowed-methods` in `clippy.toml` (D2; lint name RECALLED in c-eng E1) |
| Iterating `std::collections::HashMap`/`HashSet` | rule 4 | use `BTreeMap` or sorted `Vec`; review + lint (configuration to be verified) |
| libm transcendentals on `f32`/`f64` (`sin`, `cos`, `exp`, `ln`, `powf`, `atan2`, …) | platform libm differs in the last ulp (05 §6.8, [SNIPPET RFC 3514]) | `disallowed-methods`; use `vx_core::dmath` |
| `mul_add`, FMA intrinsics | D4, R2 | `disallowed-methods` |
| rayon, work-stealing reductions | D3 | dependency check: no rayon in simulation crates |
| `std::simd`, native-width float reductions | D3, c-eng E8 | review; B-SIMD-DET |
| Thread ids, completion order, atomic-append order as data | rule 4; 07 §4.1(d) | review; schedule fuzzing (07 N4) |
| Sequential/shared RNG streams | 06 §6.3 | only `vx_core` counter-based RNG |
| GPU readback into simulation state | D1, 07 DT-4 | crate-graph test: simulation crates never depend on `vx-gpu`, render or camera types (c-eng E1); B-ARCH-3 |
| Reading `PENDING` (not-yet-generated) bricks | D13 | materialising accessor (ADR 0010); B-RES counts PENDING reads |

### 7. Scope

- Required: bit-identical per-tick hash lanes for one build/platform at any worker count and
  schedule (rule 4).
- Required: `x86-64-v3` and AVX-512 builds give identical hashes (D8, R2).
- Stretch: cross-OS and cross-CPU same-binary determinism (07 DT-5).

## Consequences

**Positive**

- Replays, saves, bug reports and agent sessions reproduce on any machine running the same build,
  including this VM (c-eng E1).
- Desyncs are located to one tick and one subsystem by hash lanes (D9, ADR 0018).

**Negative**

- HIGH-tier machines cannot buy simulation fidelity at run time; a richer simulation is a
  different `SimProfile`, chosen per game/world (R1).
- Discipline cost: own transcendentals, fixed-width reductions, ordered combines (Jolt ≈ 8%
  [READ r03]).
- Fixed-latency jobs that are late block the tick; that is a hitch, counted as a stall
  (c-skep M3; ADR 0018).

**Follow-ups**

- Write `clippy.toml` for simulation crates and the crate-graph test (M0).
- FTZ/DAZ is mandatory on the audio thread (D31). Add a test that simulation workers run with
  default floating-point control state, since the audio setting must not leak into simulation.
- Which `SimProfile` a game ships with is a per-game decision; c-eng E1 recommends a default sized
  for LOW (open, README). Settled by ADR 0019 L5: one default profile sized for LOW capacity, with
  quotas in work units; a game may record a larger profile, never chosen by the machine.

## Verification

- **B-DET-2 / B-SIMD-DET** (SYN §3.2, pri 1): the same replay with 1, 2, 3 and 7 workers, schedule
  fuzzing, `x86-64-v3` vs AVX-512 builds, DS1–DS10 for 10⁴ ticks; any mismatch fails CI. Include
  c-eng E1's configurations: no camera, a different camera path and 20 interleaved
  `render.capture` calls; 1 and 2 cores stolen; hashes differ only when the `SimProfile` differs.
- **B-ORACLE-1** (pri 1): Class I 0 mismatches; Class F 0 outside oracle ties; oracle false-accept
  rate 0 (c-eng E4).
- **B-GOLD-1+** (pri 1): hash change without an ADR fails; FLIP p99 > 0.05 fails [ALLOC SYN §3.2].
- M0 exit gates (2) `dmath`, RNG and hash goldens exact across `x86-64-v3` and AVX-512; (3)
  ordered-combine test gives 1 bit pattern over 1,000 runs with 1–7 workers and schedule fuzzing
  (SYN §6). M4 exit gate (4): B-DET-2 over DS1–DS10.
- 07 DT-2 (rewind-and-restep every tick), DT-4 (no GPU → simulation path).

## Supersedes / Related

- Supersedes, for simulation: camera-relative priority and per-tier quotas in 03 §6.4/§6.7 and
  P9; time-triggered overload (03 §6.7); 07 DE-5's per-tier latencies (restated in ticks, ADR 0012);
  op-for-op float mirrors (02 N2, 04 B-L3).
- Related: 0004 (build targets, icount), 0006 (epochs), 0007 (focus points, windows), 0010
  (PENDING), 0011 (WGSL hygiene), 0017 (saves), 0018 (job system, hash lanes).
- Amended by ADR 0026 (L49: M0 gate 3's wording in Verification).
