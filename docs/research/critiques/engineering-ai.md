# Critique: engineering practicality, determinism and GPU-less testability

Phase-1 cross-critique of reports **02** (rendering), **03** (physics and destruction), **04**
(lighting and materials) and **07** (benchmarking and acceptance). Reports 01, 05 and 06 were read
for the cross-subsystem contracts. The two existing critiques (`gpu-performance.md`,
`destruction-physics.md`) were read to avoid duplicating them. Where they already own a point
(the 01/02 format split, brick identity under copy-on-write, AADF repair, the upload premise of
02's GPU edit operators, far-edit timing), this critique only adds the engineering and
determinism angle and points to them.

Date: 2026-12-15. Repo commit: `c4f1070`. Critic's lens: the engine architect. The questions are
Rust compile times, dependency minimalism, determinism, AI-agent operability, and testability on
a machine without a GPU.

**Evidence legend** (the team's tags):

- **[READ]**: I read the source in this session.
- **[SNIPPET]**: I saw only a search snippet, an abstract or metadata.
- **[RECALLED]**: from memory, not verified here.
- **[MEASURED]**: produced by my throwaway prototypes on this machine (§1). Commands are listed.
- **[ESTIMATE]**: derived arithmetic, with the derivation shown.
- **[TEAM-0x]**: a number taken from team report 0x, with that report's own tag.

**Machine and conditions.** 4 vCPU Xeon @ 2.30 GHz (AVX-512), 15 GB RAM, rustc 1.97.0, Mesa
lavapipe 25.2.8 (LLVM 20.1.2), valgrind 3.22. Other agents shared the cores: load average 3.7–12.7
during my runs. All counts, hashes and mismatch numbers are deterministic. All wall times are
noisy upper bounds.

---

## 0. Verdict

The four reports are strong on their own terms. They measure what can be measured here, label
estimates, and give runnable benchmark tables. Report 07's work-meter idea is the most important
single contribution to a GPU-less, agent-driven project. My objections are about the **seams
between subsystems**: the determinism contract, the edit and solver throughput contracts, and the
acceptance criteria that the reports' own numbers already break.

1. **The simulation outcome depends on hardware tier, machine load and the render camera (E1).**
   - 03 sizes its structural quota, fragment LOD and fluid activity per tier and per camera.
   - 03's overload policy does not say what triggers it.
   - 06's fixed-latency jobs block the tick when late.
   - 07 writes tier-specific structural latencies into acceptance.

   Each is a determinism leak of the kind 03 rightly criticises in the reference engine. Replays,
   saves and agent sessions recorded on one machine would diverge on another. An agent's
   `render.capture{camera}` call could change the simulation.
2. **The structural solver cannot keep up with the destruction rates the team itself specifies
   (E2).** From 03's own estimates:
   - LOW needs ≈ 2.7 s per building per damage event, against 07's DE-5 of ≤ 2 s.
   - Under DS5 (10 blasts/s) the residual gate that commits failures is never met on any tier,
     so no structural failure would commit during the storm.
3. **Bulk edits have no deterministic slicing contract (E3).** 01 and 03 apply all `EditOp`s
   atomically at tick start. 07 demands ≤ 0.5 ms synchronous edit cost independent of N. For DS3
   (a whole-field cut), 01's and 03's measured unit costs give ≈ 0.3–0.6 core-seconds in one tick
   [ESTIMATE].
4. **CPU↔WGSL "bit-identical" twins are proposed in five places (E4).** My probe shows the twin
   property holds **on lavapipe only**:
   - 0 of 1,048,576 hit mismatches between lavapipe and an op-for-op Rust f32 DDA [MEASURED];
   - but 182–429 mismatches (0.017–0.041%) under variations the WGSL spec permits (fused
     multiply-add, 2.5-ULP division) or against 02's f64 reference [MEASURED];
   - every one of the variation mismatches was on degenerate rays: axis-aligned rays from
     grid-aligned origins, the shape of a typical test camera.

   Real GPUs are not bound to agree. The test oracle must be tie-aware, and op-for-op float
   mirrors (02 N2, 04 B-L3, 05 N4) should be dropped.
5. **Acceptance criteria that fail on day one (E5).**
   - EN-4 (≤ 60 unique crates) cannot hold with wgpu alone: 83 crates on Linux, 95 on Windows.
     With winit it is 150 on Linux and 270 across all targets [MEASURED].
   - EN-1 (≤ 120 s clean build) is at risk: the wgpu closure alone took 240–268 CPU-seconds at
     the workspace's dev profile, about 1.8× its release build [MEASURED].

Smaller findings concern toolchain facts:

- portable SIMD is still unstable on Rust 1.97, and Miri is not installed [MEASURED];
- valgrind Ir is not bit-identical for multi-threaded runs [MEASURED];
- lavapipe goldens depend on the host ISA level [MEASURED];
- WGSL lets implementations assume that no infinities occur [READ];
- one of 02's compile-time numbers was measured on a failed build [READ, MEASURED].

---

## 1. Measurements made for this critique

All prototypes are throwaway code in `/tmp/claude-0/s/285910156668/scratchpad/proto-engcritic/`.
They are not in the repository and must be ported to `vx-bench` before any figure is cited in
`docs/benchmarks/`.

| ID | Question | Command (in `proto-engcritic/`) | Result |
|---|---|---|---|
| X1 | Does a two-level (8³ brick → voxel) f32 DDA in WGSL on lavapipe return the same hit voxel and face as the identical Rust f32 code? What do spec-permitted variations do? | `cd gpudet && cargo build && LP_NUM_THREADS={1,4} LP_NATIVE_VECTOR_WIDTH={,128,256,512} ./target/debug/gpudet dda` | 2²⁰ rays, 30% of them adversarial (axis-aligned or diagonal directions from half-integer origins); 64³ grid, 55% of bricks occupied at 10–60% fill. **lavapipe vs CPU f32: 0 mismatches**, output hash `e52579e6…` at every thread count and vector width. CPU variants against plain f32: FMA in `o + d·t`: **182**; reciprocal 1 ULP off on odd mantissas: **376**; f64 (02's `trace_bench` precision): **429**. 182/182, 376/376 and 428/429 of these are adversarial rays. |
| X2 | Do lavapipe outputs depend on the host CPU's ISA level? | `GALLIUM_OVERRIDE_CPU_CAPS={nosse,sse2,sse4.1,avx,avx2,avx512} ./target/debug/gpudet {sdf,dda}` | Float-heavy SDF image (07's shader): **three distinct hashes**. `31286304…` (nosse), `ba8b4c54…` (sse2, sse4.1), `4cd11787…` (avx, avx2, avx512; matches 07's golden). Integer DDA ids: identical from sse2 up; **1,423 mismatches** with nosse. LP_NATIVE_VECTOR_WIDTH 128/256/512 changed nothing. |
| X3 | Is cachegrind's instruction count (Ir) deterministic for a multi-threaded ordered-combine job pool? | `cd irdet && cargo build --release && valgrind --tool=cachegrind --cache-sim=no ./target/release/irdet {seq,park,spin} 3 {20000,200}`, 3 runs each | Coarse jobs (20 k iterations per item): seq 3/3 identical; park ±0.0003%; spin ±0.006%. **Fine jobs (200 iterations per item): seq identical; park 26.577–26.595 M (0.07% range, +1.3% over seq); spin 27.17–27.37 M (0.7% range, +3.5–4.2%).** |
| X4 | How many crates do the chosen dependencies pull? | `cd depunion && cargo tree --offline -e normal --prefix none \| sort -u \| wc -l`, with `--target` variants (counts include the probe crate, as in B-0001) | wgpu 31 (`std, vulkan, wgsl`) + glam: **83** (Linux), **95** (Windows). Adding winit 0.30 (default features): **150** (Linux), 106 (Windows), **270** (`--target all`). With winit `x11` only: 111; `wayland` only: 133. |
| X5 | Incremental rebuild of a binary that links wgpu, at the workspace's dev profile (opt 1, deps opt 3, line tables) | `touch src/main.rs && cargo build` ×3; `cargo rustc --bin gpudet -- -C link-arg=-fuse-ld=lld` ×3 | Default linker **0.76–1.00 s**; lld 0.86–1.16 s (first lld run 4.4 s, a flag-change rebuild). Load average 8–12. |
| X6 | Clean build cost of the wgpu closure at the workspace's dev profile | `cargo build` from empty `target/` | **228 s wall, 268 s user, 9.6 s sys** at load 3.7–11.7. A repeat gave 240 s user; release gave 135 s user (§1.1). |
| X7 | Toolchain facts | `rustc --edition 2024 simdtest.rs` (uses `std::simd::f32x8`); `cargo miri --version`; `rustup toolchain list` | `std::simd`: **E0658, unstable `portable_simd`** (issue 86656). Miri: **"the 'miri' component … is not available"**. Only the stable 1.97.0 toolchain is installed. |
| X8 | Does cachegrind accept 07's "96 MiB" LL variant? | `valgrind --tool=cachegrind --cache-sim=yes --LL=100663296,16,64 /bin/true` | **Rejected: "Cache set count is not a power of two."** 12-way 96 MiB and 16-way 8 MiB are accepted; the `desc: LL` line confirms the override. |
| X9 | Is lavapipe fast enough for routine golden tests? | `TIMING_ONLY=1 LP_NUM_THREADS={1,4} ./target/debug/gpudet dda` | 2²⁰-ray DDA dispatch including device and pipeline creation: 0.17–0.25 s. The same rays on one CPU thread (opt-level 1): 0.13 s. |
| X10 | What exactly does WGSL allow? | read `wgsl/index.bs` | During execution "implementations may assume that overflows, infinities and NaNs will not be present", with a dynamic error otherwise; `min`/`max` may misbehave; subnormals may be flushed; reassociation and fusion are allowed [READ]. |
| X11 | Do the cited arXiv IDs exist? | arXiv API query | 2607.20384 (Split Radiance Cascades, 2026-07-22), 2505.02041, 2410.14128 and 2505.02017: all exist with the cited titles [READ metadata]. |

### 1.1 Clean-build CPU time of the wgpu closure by profile (X6, continued)

`proto-engcritic/buildcmp.sh` builds the same closure (wgpu 31 trimmed + pollster + the probe)
from an empty target directory three times in sequence. One sample each; load average 5.3–11.6.

| Profile | Wall | User CPU | Sys | Exit |
|---|---|---|---|---|
| `--release` (probe crate defaults: opt 3, 16 codegen units) | 142.5 s | **135.4 s** | 7.3 s | 0 |
| workspace `dev` (opt 1; dependencies opt 3; `debug = "line-tables-only"`; default 256 codegen units) | 131.8 s | **239.8 s** | 9.8 s | 0 |
| workspace `dev` + `[profile.dev.package."*"] debug = false` | 79.5 s | **226.9 s** | 9.5 s | 0 |

Readings:

- **The workspace's dev profile spends about 1.7–1.8× the CPU of a release build** on the
  same third-party code: 240 against 135 user-seconds.
- Dropping dependency debuginfo saves only about 5%.
- The likely cause is opt-level 3 at dev's 256 codegen units. That is not measured; B-COMP-2
  should test `codegen-units = 16` for dependencies.
- Wall times are confounded by other agents' load and are only upper bounds.
- The earlier X6 run (268 user-seconds) was under heavier load.

---

## 2. What is well-founded (keep)

- **02, trace-first with one representation.** It rests on measured greedy-mesh numbers:
  1.25–2.6× merge and mesh bytes about equal to brick bytes. The measured step counts are
  deterministic. The CPU reference tracer is also the right instrument for a GPU-less team.
  X1 shows that exact GPU≡CPU agreement on lavapipe is achievable for integer outputs: 0 of 2²⁰,
  with lavapipe as fast as a one-thread CPU reference (X9). B2, B3, B7 and B11 run here and
  should run first.
- **02, wgpu pinned behind a thin `gpu` module, with WGSL through naga and `ash` only through
  `as_hal`.** For agents, safe API errors and lavapipe validation are worth more than the ash
  build saving. The incremental cost of linking wgpu is ≈ 1 s (X5), within EN-2.
- **03, CPU-authoritative integer simulation with GPU cosmetic only.** This is the only design
  that satisfies rule 4 and is testable here.
  - The BCG connectivity result is measured and exact against the voxel BFS.
  - The integer water is exactly conservative, with identical hashes across runs.
  - The determinism discipline is right: no FMA, own transcendentals, fixed reduction trees,
    data-defined partitioning, and ordering by `(BrickKey Morton, comp)`.
- **03, honesty about structural latency.** Measuring that coarse and local solves are
  unconservative (−8% to −77%) is exactly the kind of negative result that prevents a wrong ADR.
- **04, budgeted cache updates.** The per-frame cap of new or dirty tiles turns destruction into
  latency rather than frame time. It is a presentation-only quantity, so it may legitimately
  adapt per tier. Factorised entries make sun and sky changes instant. `irradiance_at()`, the
  debug views and the leak suite (B-L4, CPU) are agent-operable.
- **04, deterministic gameplay light on the CPU (L12).** The principle is right; the scope
  rules in E12 are missing.
- **07, as a whole.** Its main pieces:
  - the three evidence classes;
  - frame criteria against T instead of against the median;
  - Ir and simulated-miss gating, with the AVX-512 and LL-size traps found and measured;
  - exact integer goldens against CPU references;
  - repeated multi-thread lavapipe runs, which caught atomic-append order;
  - schedule fuzzing (N4);
  - paired replays (N3);
  - **work meters (N1)**.

  N1 is the right foundation for GPU-less, agent-run frame-stability testing, and several fixes
  below lean on it.

---

## 3. Findings (most severe first)

### E1 (high): The simulation outcome depends on tier, load and the render camera (03, 06, 07)

**Claims.**

- 03 §6.4: "Per-tick quota: LOW ≈ 1.6 core-ms total, round-robin by priority (recent damage,
  **distance to camera**)."
- 03 §6.7: per-tier CPU columns (L2/L3: 1.6 / 3.2 / 8). Its overload policy is "raise the
  fragment-size floor; coarsen fluid columns; stretch structural latency", with no trigger
  stated.
- 03 P9: "Water, granular and fire are only active **near the camera** and near events."
- 03 §4.7: "mean fragment ≥ 30–60 cm **beyond ~20 m**".
- 06 §6.3: `launch_fixed(due, …)`: "the tick blocks if not done".
- 07 DE-5: structural collapse decision ≤ 2 s on LOW and MID, ≤ 1 s on HIGH. PH-4: "overload
  follows 03's order".

**Problem.**

1. **Rule 4 forbids time-dependence.** If the overload policy is triggered by measured time,
   simulation state depends on wall-clock timing even on one machine. That is exactly the
   reference engine's flaw: its 2.5 ms `std::chrono` budget, which 03 itself lists [READ, 03
   §3.1].
2. **Per-tier quotas make the simulation a function of the tier.** If quotas or fragment floors
   are per tier, which bonds fail, at which tick, and how large fragments are all depend on the
   hardware tier. Several things break:
   - a replay, save or bug report from a HIGH machine does not reproduce on this VM or on LOW;
   - agent sessions, which 06 makes into replays, are not portable;
   - lockstep multiplayer between tiers is impossible;
   - 07's DE-5 encodes the tier dependence in acceptance.
3. **The camera leaks into the simulation.** Camera-relative priority, activity and fragment LOD
   bring the camera into simulation state. Headless replays (07 N7, at 10–100× real time),
   spectator views, a free debug camera and VXP's `render.capture{camera, …}` all move or remove
   the camera. A screenshot by an agent could change which bonds fail.
4. **A blocking fixed-latency job turns slow hardware into hitches.** If the due tick is chosen
   per machine to avoid that, determinism breaks across machines instead.

**Recommendation (inputs to an ADR on the simulation contract).**

- **Simulation fidelity profile.** `SimProfile` (quotas in *work units*: iterations, fragments,
  active cells) is part of the save and replay header and of `TickInput` metadata.
  - Default: one profile for all tiers, sized for LOW. HIGH spends its extra cores on
    presentation and on more *simultaneous* structures, not on different outcomes.
  - A different profile is an explicit, recorded game setting.
- **Overload decisions come only from deterministic work meters** (07 N1) computed from
  simulation state, never from time. Time-driven adaptation is allowed only in presentation:
  render resolution, VSRC caps, upload budgets.
- **Replace "camera" with simulation-owned focus points** (player entities and active events) in
  03's priority, activity windows and fragment LOD.
- **Static enforcement:**
  - `clippy.toml` `disallowed-methods` for `std::time::Instant::now` and `SystemTime::now` in
    simulation crates [RECALLED lint];
  - a crate-graph test that simulation crates do not depend on render or camera types.
- **Fixed-latency jobs** get a due tick set by `SimProfile` and the *work* of the job.
  - The worst-case work must be bounded so that LOW finishes in time.
  - When late, the job blocks and the frame counts as a hitch in DE-1, so it is never hidden.

**Settling experiment B-DET-2** (CPU, runs here). Replay DS4 and DS5 headless with identical
inputs in four configurations:

- (i) with no camera, with a different camera path, and with 20 interleaved `render.capture`
  calls;
- (ii) with 1 and 2 cores stolen by a spinner (07 PF-6 rig);
- (iii) at 1, 2 and 4 workers;
- (iv) under the LOW and HIGH `SimProfile`.

Hash lanes must be equal across (i)–(iii), and differ in (iv) only when the profile differs. The
same corpus runs under 07 N4 schedule fuzzing.

### E2 (high): The structural solver cannot keep up with the specified destruction rates; DE-5 contradicts 03's numbers (03, 07)

**Claims.**

- 03 §4.3: about 200 two-level iterations to 10⁻², at ≈ 1.3 ms per iteration [TEAM-03
  ESTIMATE].
- Warm start saves only 6.6–7.6% [TEAM-03 MEASURED].
- Failures commit only when the residual is below 10⁻² (N3).
- Per-tick quota 1.6 / 3.2 / 8 core-ms (§6.7).
- 07 DE-5: collapse decision ≤ 2 s (LOW, MID), ≤ 1 s (HIGH). 07 DS5: 10 blasts/s for 60 s.

**Problem** [ESTIMATE; inputs TEAM-03].

| | LOW | MID | HIGH |
|---|---|---|---|
| Iterations per second available (quota ÷ 1.3 ms × 60) | 1.6 ÷ 1.3 × 60 ≈ **74** | **148** | **369** |
| One event, one building: 200 iterations | **2.7 s** (fails DE-5's 2 s) | 1.35 s | 0.54 s |
| DS5 on one building: iterations between events (one event every 6 ticks) | 7.4 | 14.8 | 36.9 |
| Iterations needed after each event (warm start) | ≈ 188 | ≈ 188 | ≈ 188 |
| Shortfall factor | **25×** | **13×** | **5×** |

With the residual gate, **no L2/L3 failure commits during a sustained storm on any tier.**
Only L0 (connectivity) and L1 (max-flow) responses happen until the storm stops. Two buildings
halve the throughput per building. This is the headline scenario of the project.

This is not 03's "creaking latency" risk. It is a throughput gap, and the destruction critique's
F13 budget table does not cover it.

**Recommendation.**

- Promote **sparse direct factorisation with low-rank updates** from one option among four in
  B-ST-1 to the primary candidate:
  - factor once per structure in the background (fixed-latency job);
  - apply bond removals as rank-6 updates or downdates, or as a Woodbury correction on the
    stored factor (CHOLMOD-style update/downdate, Davis & Hager [RECALLED]);
  - each event then costs a few triangular solves rather than about 188 PCG iterations.
- Decouple **commit** from global convergence. Commit on L1 min-cut certificates and on bonds
  whose stress exceeds the fatal limit by a margin larger than the residual-implied error bound.
  This needs B-ST-3's f32-vs-f64 error data.
- Express DE-5 in **ticks under a stated event rate**, identical across tiers (E1). For example:
  "L2 decision within N ticks at ≤ 1 event/s per structure, LOW profile."

**Settling experiment B-ST-5** (CPU, runs here). Take 03's prototype building under
DS5-rate perturbations. Compare BJ-PCG, two-level PCG, AMG and a sparse LDLᵀ with rank-k updates.
Metrics:

- commit-latency distribution in ticks;
- events processed per core-second;
- peak-stress error against f64 direct;
- memory of the factor.

Accept the solver only if LOW-profile commit latency at 10 events/s is bounded.

### E3 (high): Bulk edits have no deterministic slicing contract; 07 DE-2 and DE-5 contradict 01/03's atomic per-tick apply (01, 03, 07, 02)

**Claims.**

- 01 §6.6 and 03 §6.1 step 1: all queued `EditOp`s apply at tick start, then BCG relabel and L0
  in the same tick.
- 07 DE-2: "synchronous edit cost on the main thread ≤ 0.5 ms, independent of N". DE-5: detach
  (L0) ≤ 1 tick.
- 02 N2 addresses only the GPU side of bulk edits.

**Problem** [ESTIMATE; inputs TEAM-01, TEAM-03, TEAM-07].

- DS3 (a 50 × 50 m crop field, 1 m tall) spans 2,500 m² ÷ 0.04 m² × 5 bricks ≈ **312 k bricks**
  (upper bound).
- 01 measured carving at 0.42–0.51 µs per brick at r = 2 m and 1.2 µs per brick at r = 0.2 m
  [TEAM-01 MEASURED]. That gives 0.13–0.37 core-s.
- 03 measured relabelling at 0.56–0.61 µs per brick [TEAM-03 MEASURED]: about 0.18 core-s more.
- Before bond patches, L0 and the ledger: **≥ 0.31–0.56 core-s in one tick**. On LOW's two
  workers that is a 160–280 ms frame, against DE-1's max of 1.5 T (25 ms).
- If the work is instead sliced into 03's LOW row (1.2 core-ms per frame for BCG, L0, L1 and
  bake), it takes 4–8 s.

Neither 01, 03 nor 07 says how a bulk edit is split across ticks while staying deterministic and
mass-exact. The destruction critique's F3 (atomic publish epochs) covers the render half of the
same contract.

**Recommendation.** Add an **edit admission and slicing contract** to the `EditOp` ADR.

- Ops above a work-unit threshold (bricks touched, computed from the op's AABB before
  execution) are split into Morton-ordered chunk slices. Each tick applies slices up to a quota
  in the `SimProfile`.
- The ledger is exact per slice, and each slice's dirty set drives L0 for that slice.
- Gameplay sees a "progressive cut" over K ticks. K is deterministic and recorded.
- Rendering publishes at slice-group epochs, which closes destruction F3.
- DE-2 and DE-5 are restated per slice. DS3 becomes a *latency* criterion: "fully applied
  within K ticks".

**Settling experiment B-EDIT-SLICE** (CPU, runs here).

- DS3 and DS4 through the sliced path.
- Per-tick main-thread and worker core-ms come from work meters.
- Ledger diff = 0 after every slice.
- Hash equality at 1, 2 and 4 workers.
- Ticks to completion per profile.

### E4 (high): CPU↔WGSL twins are bit-identical only on lavapipe; the test oracle must be tie-aware, and op-for-op float mirrors should be dropped (02, 04, 05, 07)

**Claims.**

- 02 §6.4: `vx_trace_cpu` and WGSL "must agree bit-for-bit on hit voxel; tests on lavapipe
  enforce it". 02's equality evidence is CPU f64 variants against each other [TEAM-02].
- 02 N2: one integer `EditOp` implementation "compiled for the CPU … and in WGSL".
- 04 B-L3: "GPU VSRC ≡ CPU VSRC … within 1e-3 relative after N frames".
- 04 L11 and B-L2: a CPU reference path tracer plus a CPU Hillaire port.
- 05 N4: a WGSL port of the generator for render-only rings.
- 07 GX-1: integer render outputs exact against `vx_trace_cpu`.

**Evidence** [MEASURED, X1 and X2; READ, X10].

1. **On lavapipe, exactness is achievable.** For a DDA built from add, mul, div, floor and
   min/max, lavapipe matched the op-for-op Rust f32 code on all 2²⁰ rays. That held at every
   thread count, at every vector width, and at every ISA level from SSE2 up.
2. **The WGSL spec does not promise it.**
   - The spec permits reassociation, fusion, 2.5-ULP division and an assumption of no
     infinities [READ].
   - Emulating only two of those freedoms changed 182 (FMA) and 376 (reciprocal) hit voxels out
     of 2²⁰.
   - f32 against 02's f64 changed 429.
   - All but one of these were adversarial rays: axis-aligned or 45° rays from grid-aligned
     origins. That is what agents' test cameras look like: top-down, axis-aligned and at integer
     positions.
3. **The divide-by-zero idiom is non-portable.** WGSL implementations "may assume that …
   infinities … will not be present". The usual `invd = 1/d` with `d = 0` is therefore a
   dynamic error on some vendors. lavapipe follows IEEE, so no test here can catch it. My kernel
   needed an explicit ±1e-8 guard.
4. **Brick slots are not stable test outputs.** 02's VB stores a *brick slot*, and 05 assigns
   slots by upload timing. An exact comparison must decode to world voxel coordinates first.

**Problem.** Report-by-report, the team plans **five** CPU↔GPU twin pairs. Each needs every op
kept in the same order in two languages forever. Of these:

- the edit operators and the generator port would have to be **bit-exact on real GPUs** to be
  useful (N2's divergence check, N4's "visual pop");
- the VSRC mirror implies a second, CPU-side GI cache, with LRU eviction and a priority queue.

**Recommendation.** Classify every GPU kernel into one of two classes.

- **Class I, integer-exact:** mask maintenance, VB ids, compaction (with sorted keys).
  - Compared exactly against the CPU on pinned lavapipe.
  - On real GPUs, compared through a tie-aware oracle: the CPU reference returns a
    *degeneracy flag* when an f64 re-trace finds an argmin tie or an entry point within ε of a
    voxel boundary, and only flagged rays may differ.
- **Class F, float:** lighting, sky, VSRC.
  - Compared against a *simple, independent* CPU reference (path tracer, brute-force sky) by
    FLIP, never op for op.

Consequences:

- Drop 02 N2, as the GPU critique (M9) and the destruction critique (F9) already argue on cost
  and coverage grounds.
- Drop 04 B-L3, replacing it with B-L5 convergence against B-L2 on lavapipe.
- Keep 05 N4 only as render-only *with* a visual-pop test.
- Write `vx_trace` with no infinities and no NaNs (guarded reciprocals), and assert finiteness in
  `vx_trace_cpu` under `debug_assertions`.
- The adversarial ray set must include axis-aligned rays from integer and half-integer origins.

**Settling experiment B-ORACLE-1** (runs here; lavapipe and CPU).

- Port X1 to `vx-bench` with 02's real kernel (T4 + sector level + LOD hand-off).
- Inject the WGSL-permitted variations on the CPU side: FMA contraction, reciprocal ±1 ULP,
  reassociated sums, and flush-to-zero.
- Measure the mismatch rate, and the oracle's false-accept rate (unflagged mismatches; must be
  0) and false-flag rate.
- Real-GPU confirmation later.

### E5 (medium): EN-4 is infeasible with the chosen dependencies, and EN-1 is at risk (07 vs 02, 06)

**Claims.**

- 07 EN-4: "Unique crates in the release dependency tree ≤ 60". EN-1: clean `cargo build
  --workspace` at the dev profile ≤ 120 s on this VM.
- 02 adopts wgpu. 06 adds winit, glam and optional wasmi.

**Evidence** [MEASURED, X4 and X6].

- **Crate counts:**
  - wgpu (trimmed) + glam: **83** crates on Linux and 95 on Windows;
  - plus winit: **150** on Linux;
  - across all targets: **270**.
- **Clean dev-profile build:** the wgpu closure alone used **240–268 CPU-seconds**, against
  135 for release (§1.1).
  - The lower bound on 4 vCPUs is about 60 s even with perfect parallelism, and naga and
    wgpu-core are long serial crates.
  - winit, the engine's own ~100 k lines and the test binaries come on top of that, against
    EN-1's 120 s.
- **Per-worktree rebuilds:** agents work in separate git worktrees (`.claude/worktrees` is in
  `.gitignore`), and each worktree pays this clean build.

**Problem.**

- EN-4 fails before a line of engine code exists.
- "Unique crates" is also a poor proxy: 30 tiny crates (`bitflags`, `cfg-if` and the like) cost
  less than one wasmtime.
- EN-1 will be decided by the third-party closure, not by engine code.

**Recommendation.**

- Replace EN-4 with three gates:
  1. direct third-party dependencies ≤ 8, each in DEPENDENCIES.md;
  2. clean-build CPU-seconds of the third-party closure ≤ a budget, measured by
     `cargo build --timings`;
  3. total transitive crates reported per target, with growth flagged.
- Trim winit to the needed backends, or keep 06's `platform` trait so that a hand-written
  X11/Win32 layer can replace it later.
- For agents:
  - one shared, pre-warmed `CARGO_TARGET_DIR` for third-party artifacts, or sccache (to be
    installed and measured);
  - test `[profile.dev.package."*"] codegen-units = 16`. The dev profile currently spends about
    1.8× release CPU on dependencies; dropping their debuginfo saves only about 5% (§1.1).

**Settling experiment B-COMP-2** (CPU, here, on an idle VM).

- Clean dev builds of the real dependency closure at dependency opt-level {1, 2, 3} ×
  codegen-units {16, 256} × debug {0, line-tables}, plus release.
- Measure CPU-seconds and wall time.
- Also measure worktree warm-up with a shared target dir against sccache.

### E6 (medium): One of 02's compile-time figures was measured on a failed build; the harness must record exit status (02, 07)

**Claims.**

- 02 §1: "Incremental rebuilds of the leaf crate take 0.15–0.27 s for both [X]."
- 02 §4.5: "wgpu 31.0.1: incremental leaf rebuild [X] 0.15 s"; "clean release 41.0–42.3 s".

**Evidence** [READ, MEASURED].

- 02's own `proto-rendering/ct_results.txt` records the wgpu runs with
  `error[E0277] … could not compile ct_wgpu` and `debug_incr_touch_main_s .152`. The 0.15 s is
  therefore the time to type-check `main.rs` up to an error: no codegen, no link.
- The clean figures are of a build whose last crate failed, so they are slight underestimates.
- Measured correctly at the workspace profile (X5): **0.76–1.00 s** incremental with the default
  linker and 0.86–1.16 s with lld.
- The conclusion, fast enough for EN-2's ≤ 3 s, survives; the evidence does not.

**Recommendation.**

- Correct 02's table.
- Add `exit_status`, `stderr_tail` and `artifact_exists` to 07's `BenchResult`. `vx-bench`
  must refuse to record a sample whose command failed.
- The script pattern `cargo build -q 2>&1 | tail -3` under `set -e` hides failures, because a
  pipeline's status is the status of `tail`. Use `set -o pipefail`.
- This is a direct instance of AGENTS.md rule 1.

### E7 (medium): Tier-specific algorithm forks multiply the test matrix; 02 N8 forks the world format (02, 04)

**Claims.**

- 04 §6.6 uses different algorithms per tier:
  - direct light: clustered (LOW), RIS-temporal (MID), ReSTIR DI (HIGH);
  - micro-visibility: corner AO against short rays;
  - GI: VSRC-only, half-res final gather, full ReSTIR GI, or optional Split RC;
  - shadows: half-res checkerboard against full res;
  - a cinematic path tracer;
  - an iGPU sub-preset.
- 02 §6.5: N4 smoothing on MID/HIGH only, **N8 1.25 cm fine occupancy on HIGH only**, HW RT
  optionally on HIGH, and binding arrays or 8 fixed bindings.

**Problem.**

- **Test matrix.** Each tier-exclusive algorithm is a separate shader path. Each needs:
  - a lavapipe correctness test;
  - a FLIP calibration against B-L2 (B-L7);
  - a GPU-time budget row;
  - its own regression history.

  With about 6 forked features × 3–4 presets, the matrix is 18–24 validated paths before
  quality settings. LOW paths are also the ones no developer machine exercises as "real".
- **N8 forks the authoritative data** [ESTIMATE]. 1.25 cm occupancy cannot be render-only. Edits
  must update it, so the CPU-authoritative store, `EditOp`, B8P, disk, streaming and COW all
  need a HIGH-only variant. Physics would collide with 2.5 cm geometry while the player sees
  1.25 cm.

**Recommendation.**

- Rule: **one algorithm per feature on all tiers, scaled by parameters** (rays per tile, pool
  size, resolution, reservoir count). This holds unless a benchmark shows the scaled algorithm
  cannot meet the LOW budget. For example, RIS with M = 2…32 spans clustered-like and ReSTIR-lite
  cost with one code path.
- Reject N8 as a tier option. If 1.25 cm is wanted, it is 01's build-time voxel-size constant,
  applied everywhere.
- Count shader permutations in 07's EN gates (e.g. ≤ 2 algorithm variants per pass).

**Settling.** A permutation inventory: shader-path count per preset, auto-generated from the
pipeline registry. Run B-L7 per preset on lavapipe for quality, and B-L6 on real GPUs only for
the variants that survive.

### E8 (medium): Toolchain facts constrain 01/03's SIMD plans and AGENTS.md rule 7 (01, 03, 07)

**Evidence** [MEASURED, X7].

- `std::simd` is unstable on Rust 1.97 (E0658, issue 86656).
- Miri is not installed and the session has no nightly toolchain. AGENTS.md §3 says Miri is
  available; here it is not.
- Valgrind cannot run AVX-512 [TEAM-07 MEASURED].

**Problem.**

- 01 N1 (AVX-512 `vpcompressb`, AVX2+BMI2 and scalar paths) and 03's "f32 SoA SIMD matvec ≈
  6 ns/edge" both need `core::arch` intrinsics. That means:
  - `unsafe` per ISA, which rule 7 says should be Miri-tested;
  - 3–4 code paths, each needing rule-3 reference tests;
  - an AVX-512 path that the Ir gate never sees.
- **Float SIMD breaks dispatch determinism.** A float reduction with 8 lanes (AVX2) sums in a
  different order from one with 16 lanes (AVX-512). 07 DT-1 requires hash equality across
  AVX2/AVX-512 dispatch, so any lane-width-dependent float reduction in 03's RBSM would fail it.
  Integer SIMD (01's masks) is safe.

**Recommendation.**

- Define a **width-independent reduction contract**: float reductions use a fixed virtual width,
  e.g. 16 partial sums combined in a fixed tree. AVX2 emulates 16 with two 8-lane registers;
  scalar code runs the same tree.
- Allow float SIMD in simulation only behind that contract. Prefer integer or fixed-point where
  03 already can.
- Either install a pinned nightly *only* for Miri in CI, or amend rule 7 to "Miri where
  available; otherwise sanitizer-free reference tests plus `cargo careful` [RECALLED]".
- Correct AGENTS.md §3.

**Settling experiment B-SIMD-DET** (CPU, here).

- The RBSM matvec and dot products in scalar, AVX2 and AVX-512 (`target-feature` builds).
- Run 10⁴ solves: state-hash equality, and ns per edge.
- Report the cost of the fixed virtual-width tree against the native-width reduction.

### E9 (medium): The CPU budget's "available cores" differ across 03, 06 and 07; LOW has little headroom (03, 06, 07)

**Evidence** [READ].

- 03 P6: LOW = 2 workers × 4 ms = 8 core-ms for physics.
- 06 §4.4: LOW sum ≈ 24 "of ~50 available" (4 cores × 16.7 ms × 0.75).
- 06 §6.3: `W = available_cores − 2`, i.e. **2 workers** on a 4-core LOW machine, at most
  33.3 core-ms per frame.
- 07 §4.3: (cores − 1) × 16.67 × 0.75 = 37.5.
- 07 also measured a 2.2–2.4× straggler effect when one core is shared [TEAM-07].

**Problem** [ESTIMATE].

- Planned LOW worker load: 24 core-ms on 2 workers, i.e. 72% average utilisation before
  stragglers.
- The plan excludes E2's solver gap, E3's bulk edits, E12's gameplay rays and 05's 72–77
  core-ms sprint generation.
- Three reports use three different denominators, so no one can tell whether LOW closes.

**Recommendation.**

- One formula in ACCEPTANCE.md: frame-critical capacity = W × T × u, with W taken from 06's
  thread plan for each tier's reference CPU, and u from B-PAR-1.
- Background work (streaming, L3, GI cache) gets a separate row that may starve, explicitly.
- Every simulation row is expressed in work units (E1) with calibrated ns per unit.

**Settling.** 07's B-PAR-1 and B-DEST-1 on a 4-thread affinity mask with 1 core stolen.

### E10 (medium): Gameplay queries must not read data whose residency depends on the camera, and their cost is unbudgeted (04, 05, 06)

**Claim.** 04 §6.7: `gameplay_light_level(world, p, lights, sun)` makes about 20 rays per query
through `vx_trace_cpu`, deterministically.

**Problem.**

- **Determinism.** A sun or sky ray from inside the simulation window can leave it. The CPU data
  outside it (far rings, `PENDING` bricks, budget-coarsened rings) is resident depending on the
  camera, GPU feedback and pool pressure (05 N3, N7). The answer is then camera-dependent (E1).
- **Cost** [ESTIMATE; 04 measured 1.8–3.7 Mrays/s on 4 threads, i.e. 0.45–0.93 per core]:
  - 100 NPCs querying every tick is 120 k rays/s, i.e. **2.2–4.4 core-ms per frame**, against
    06's LOW gameplay row of 1 core-ms;
  - at 10 Hz per NPC it is 0.4–0.7 core-ms.

**Recommendation.**

- Simulation-visible queries clamp rays to the simulation window. Beyond it, they use a
  deterministic far term (sky visibility from the world plan's height field).
- Queries are rate-limited and cached per cell, and metered.

**Settling.** B-L15, extended with a camera-swap replay, which must give an identical answer, and
a query-rate meter.

### E11 (medium): lavapipe goldens depend on the host ISA level; 07's golden key is incomplete (07)

**Claim.** 07 GX-2 and N8: float images are compared "exactly against goldens from the same
pinned Mesa version".

**Evidence** [MEASURED, X2].

- The same Mesa 25.2.8 produced three different hashes for 07's own shader:
  - `nosse`;
  - `sse2`/`sse4.1`;
  - `avx`/`avx2`/`avx512`.
- Even an integer-output DDA differed under `nosse`, in 1,423 rays.
- Thread count and `LP_NATIVE_VECTOR_WIDTH` had no effect.

The override emulates lower ISA levels on this CPU. Real runners differ in the same way:
aarch64 CI, older or virtualised x86 hosts with AVX masked, and LLVM upgrades.

**Recommendation.**

- Golden key = (Mesa version, LLVM version, llvmpipe ISA caps, OS arch).
- CI exports a fixed `GALLIUM_OVERRIDE_CPU_CAPS` level (e.g. `avx2`, present on all current x86
  runners) and records `driverInfo` in every result.
- Integer goldens (Class I in E4) are the portable tier. Float goldens are per key and are
  re-blessed with a FLIP report.

**Settling.** B-GOLD-1 plus a caps matrix ({sse4.1, avx2, avx512}, and aarch64 when a runner
exists).

### E12 (low–medium): Multi-threaded Ir is not bit-identical; run the icount gate in a single-worker inline mode (06, 07)

**Claims.**

- 07: "Ir is bit-identical across runs [MEASURED]" and an Ir fence floor of 0.5%.
- 06 §6.6: "callgrind … with a ±1% gate". 06 §6.3: workers "spin up to ~30 µs … then park".

**Evidence** [MEASURED, X3].

- A single-threaded run is identical.
- With 3 workers and fine-grained jobs, Ir varies by **0.07%** (parking) and **0.7%** (spinning),
  and spinning adds 3.5–4.2%.
- Valgrind also serialises threads, so the spin depends on valgrind's scheduler. 07's
  measurement was single-threaded.

**Recommendation.**

- The job system gets a deterministic **inline mode**: W = 0, items run on the caller in item
  order, with no spinning.
- The icount gate always uses it. Parallel efficiency is measured separately (PF-6, wall time).
- Spin limits are counted in iterations, not microseconds, so that behaviour under valgrind does
  not depend on its slowdown.
- Pick one gate threshold (07's IQR fences) and remove 06's ±1%.

### E13 (low–medium): wgpu API churn costs agents more than the reports weigh (02, 06)

**Evidence.**

- 02 notes wgpu went from v28 to v31 in 12 months [TEAM-02 READ].
- 02's own first wgpu probe failed to compile with E0277 (E6).
- Writing X1 against wgpu 31 needed `InstanceDescriptor::new_without_display_handle()` and
  `PollType::wait_indefinitely()`, both recent API forms. Models trained on older wgpu write the
  older forms [RECALLED general observation].

**Recommendation.** Keep wgpu (§2), but:

- Make 02's thin `gpu` module the *only* crate that imports wgpu.
- Give it compiled doc-tests for every call pattern the engine uses (buffer, pipeline, dispatch,
  readback, timestamps), so that agents copy local, verified code.
- Treat a wgpu major upgrade as one dedicated, reviewed change with the lavapipe golden suite
  as its gate.
- 02's in-house WGSL preprocessor must emit a line map, so that naga's error spans point at
  source files and not at the concatenated text.

### E14 (low): Stats schemas proliferate (02, 03, 04, 05, 07)

**Problem.** These all overlap in fields such as per-pass ms, counters and budgets:

- `FrameStats` (02);
- solver JSON (03);
- `LightingStats` (04);
- `StreamStats` (05);
- `FrameRecord` and `BenchResult` (07);
- `perf.frame_stats` (06).

Agents will query the wrong one, or join them by hand.

**Recommendation.**

- One registry in `vx_reflect` with dotted counter names (`render.p3.ms`, `phys.l2.iters`,
  `light.vsrc.tiles_new`), units in `x-unit`, and a WorkMeter flag on capped counters.
- `FrameRecord` stores the registry's dense vector. VXP serves the schema.

### E15 (low): The cost of path-traced golden references is unbudgeted (04, 07)

**Problem** [ESTIMATE].

- 04 B-L2: 320 × 180 at up to 4,096 spp. With about 6 rays per path (3 bounces × continuation +
  NEE), that is 57,600 × 4,096 × 6 ≈ 1.4·10⁹ rays.
- At 04's measured 1.8–3.7 Mrays/s on 4 threads, that is **380–790 s per scene**.
- 07 B-GOLD-1's 20 scenes take 2.1–4.4 h. Each worldgen or material-table change invalidates
  them.

**Recommendation.**

- References are nightly artifacts keyed by (scene, generator hash, material-table hash, tracer
  version).
- PR tests use 64–256-spp references with FLIP thresholds calibrated for that noise.

### E16 (low): Small factual fixes (07, AGENTS.md)

- 07 §6.1's "8 and 96 MiB variants" of the LL model:
  - kept 16-way like the main model, a 96 MiB LL is rejected by cachegrind ("Cache set count is
    not a power of two") [MEASURED, X8];
  - use 12-way 96 MiB (accepted) or 128 MiB.
- AGENTS.md §3 lists Miri as available. It is not (E8).
- 02 §1 says "tests on lavapipe enforce" bit-identical hits.
  - True only for an f32, op-for-op CPU twin (E4).
  - 02's own evidence is f64, and f32 differs from it on 429 of 2²⁰ rays.

---

## 4. Cross-subsystem conflict matrix (engineering and determinism lens)

| Conflict | Reports | Finding | Resolution |
|---|---|---|---|
| Tier-, load- and camera-dependent simulation vs replayable, portable sessions | 03, 06, 07 vs AGENTS rule 4, 06 replays | E1 | `SimProfile` in the replay header; meters, not time; focus points, not camera; B-DET-2 |
| L2 throughput vs DS5 and DE-5 | 03 vs 07 | E2 | Factorisation with low-rank updates; commit certificates; DE-5 in ticks; B-ST-5 |
| Atomic per-tick edits vs bounded synchronous edit cost | 01, 03 vs 07 (and 02 N2) | E3 | Edit slicing contract; B-EDIT-SLICE |
| CPU↔WGSL twins vs WGSL float semantics | 02, 04, 05 vs 07 | E4 | Class I/F kernels; tie-aware oracle; drop N2 and B-L3 mirrors; B-ORACLE-1 |
| Dependency choices vs EN-4/EN-1 | 02, 06 vs 07 | E5 | Redefine EN-4; B-COMP-2 |
| Per-tier algorithms and N8 vs a testable matrix and one data format | 02, 04 vs 01, 05, 07 | E7 | One algorithm scaled by parameters; reject N8 as a tier option |
| SIMD plans vs stable Rust, Miri, valgrind and DT-1 | 01, 03 vs 07, AGENTS rule 7 | E8 | Width-independent reductions; B-SIMD-DET |
| CPU capacity definitions | 03 vs 06 vs 07 | E9 | One formula from the thread plan |
| Gameplay light vs camera-driven residency | 04 vs 05 | E10 | Clamp to the simulation window; deterministic far term |
| Golden keys vs host ISA | 07 | E11 | Key includes caps; pin `GALLIUM_OVERRIDE_CPU_CAPS` |
| Ir gate vs spinning job pool | 06 vs 07 | E12 | Inline mode for icount |

---

## 5. Proposed engineering rules (inputs to ADRs)

1. **R1, no time in simulation.** Simulation crates are linted with `disallowed-methods`
   (`Instant::now`, `SystemTime::now`). Overload responses read work meters only.
2. **R2, `SimProfile`.** It is recorded in every save, replay and VXP session. Quotas are in
   work units. One default profile is used across tiers.
3. **R3, focus points, not the camera,** for any simulation priority, activity or LOD. The camera
   and `render.capture` are presentation-only.
4. **R4, edit admission and slicing.** Deterministic Morton-ordered slices, an exact ledger per
   slice, and publish epochs.
5. **R5, kernel classes.**
   - Class I is integer-exact against a CPU twin on pinned lavapipe, with a tie-aware oracle
     elsewhere.
   - Class F is compared against independent CPU references by FLIP.
   - No op-for-op float mirrors.
6. **R6, WGSL hygiene.** No infinities or NaNs by construction. Finiteness asserts in CPU
   twins. Adversarial axis-aligned ray sets.
7. **R7, golden keys** include Mesa, LLVM and llvmpipe caps. CI pins
   `GALLIUM_OVERRIDE_CPU_CAPS` and `LP_NUM_THREADS`.
8. **R8, icount in inline single-worker mode.** One significance rule (IQR fences).
9. **R9, dependency gates.** Gate on direct dependencies plus third-party CPU-seconds; report
   the transitive count. A shared warm target dir or sccache for agent worktrees.
10. **R10, bench provenance.** A non-zero exit means no result. `pipefail` in every script.
    `BenchResult.exit_status` is required.
11. **R11, one algorithm per feature across tiers** unless a benchmark proves otherwise. No
    tier-specific world formats.
12. **R12, width-independent float reductions** in any SIMD simulation code.

---

## 6. Consolidated experiments

| ID | Settles | Method | Runs here? |
|---|---|---|---|
| B-DET-2 | E1 | DS4/DS5 replays: no or different camera plus `render.capture` calls; stolen cores; 1/2/4 workers; LOW vs HIGH `SimProfile`; compare hash lanes | **yes** (CPU) |
| B-ST-5 | E2 | DS5-rate perturbations on 03's building: PCG variants vs AMG vs sparse LDLᵀ with rank-k updates; commit latency in ticks, events per core-s, stress error vs f64 | **yes** (CPU) |
| B-EDIT-SLICE | E3 | DS3/DS4 through sliced edits: per-tick meters, ledger after each slice, hashes at 1/2/4 workers | **yes** (CPU) |
| B-ORACLE-1 | E4, E16 | X1 ported to 02's real kernel; CPU-injected WGSL-permitted variations; oracle false-accept = 0 | **yes** (lavapipe + CPU); real GPU later |
| B-COMP-2 | E5 | Clean and incremental builds by profile; shared target dir vs sccache for worktrees | **yes** (idle VM) |
| B-SIMD-DET | E8 | Scalar, AVX2 and AVX-512 RBSM kernels; hash equality; cost of the fixed-width tree | **yes** (CPU) |
| B-PAR-1 / B-DEST-1 (07) | E9 | One-core-stolen rig with the 06 thread plan | **yes** (CPU) |
| B-L15+ | E10 | Gameplay light with a camera-swap replay; query-rate meter | **yes** (CPU) |
| B-GOLD-1+ | E11 | 07's golden suite × llvmpipe caps matrix | **yes** (lavapipe); aarch64 needs a runner |
| B-ICOUNT-MT | E12 | X3 on the real job system, inline vs parallel under cachegrind | **yes** (CPU) |
| B1, B-L6 (02, 04) | LOW-tier feasibility | Unchanged; real tier GPUs | **no**, needs a real GPU |

**Order.** B-DET-2, B-EDIT-SLICE and B-ST-5 first: they gate the simulation ADR, and they all
run here. B-ORACLE-1 must precede any golden test infrastructure. B-COMP-2 should run before
ACCEPTANCE.md fixes EN-1 and EN-4.

---

## 7. References

**Team documents** (READ): `docs/research/01-…07-*.md`;
`docs/research/critiques/gpu-performance.md`; `docs/research/critiques/destruction-physics.md`;
`docs/benchmarks/0001-dependency-compile-time.md`; `docs/DEPENDENCIES.md`; `Cargo.toml`;
`AGENTS.md`. Also the rendering agent's raw compile log,
`/tmp/claude-0/s/285910156668/scratchpad/proto-rendering/ct_results.txt` and `ct_run.sh`.

**Specifications and tools:**

- WGSL specification, floating-point evaluation, accuracy, and reassociation and fusion:
  https://github.com/gpuweb/gpuweb/blob/main/wgsl/index.bs (READ, raw file, §"Floating Point
  Evaluation" and §"Reassociation and Fusion").
- Rust portable SIMD tracking issue 86656: https://github.com/rust-lang/rust/issues/86656 (status
  MEASURED via the rustc 1.97 error; issue page not read).
- Clippy `disallowed_methods` lint:
  https://rust-lang.github.io/rust-clippy/master/index.html#disallowed_methods (RECALLED).
- Valgrind Cachegrind manual: https://valgrind.org/docs/manual/cg-manual.html (RECALLED;
  power-of-two behaviour MEASURED).
- Mesa environment variables (`LP_NUM_THREADS`, `LP_NATIVE_VECTOR_WIDTH`,
  `GALLIUM_OVERRIDE_CPU_CAPS`): https://docs.mesa3d.org/envvars.html (RECALLED; the variable
  names were confirmed in `libgallium-25.2.8` and their effect was MEASURED).
- `cargo careful`: https://github.com/RalfJung/cargo-careful (RECALLED).

**Papers and algorithms:**

- Davis & Hager, "Modifying a sparse Cholesky factorization", SIAM J. Matrix Anal. Appl. 20(3),
  1999, https://doi.org/10.1137/S0895479897321076 (RECALLED); CHOLMOD update/downdate,
  https://github.com/DrTimothyAldenDavis/SuiteSparse (RECALLED).
- Woodbury matrix identity: https://en.wikipedia.org/wiki/Woodbury_matrix_identity (RECALLED).

**arXiv metadata verified** (READ via https://export.arxiv.org/api/query):

- 2607.20384, Split Radiance Cascades;
- 2505.02041, Holographic Radiance Cascades for 2D GI;
- 2410.14128, Hybrid Voxel Formats;
- 2505.02017, Aokana.
