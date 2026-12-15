# 07: Performance benchmarking, acceptance criteria and technical review

Phase-1 research report, performance-methodology domain. Date: 2026-12-15. Repo commit when
written: `bb9c76a`. Scope: measurable acceptance criteria for every goal in AGENTS.md; the benchmark
harness and its statistics; GPU timing and golden-image methodology; frame and memory budgets per
hardware tier; a sceptical feasibility review of the goals, of reports 01–06 and of the reference
engine/video; and the order in which experiments should run.

**Evidence legend** (same as reports 01, 03, 05, 06):

- **[READ]**: I read the source in this session (full text or the cited part).
- **[SNIPPET]**: I saw only a search snippet, abstract or metadata.
- **[RECALLED]**: from memory, not verified here. Check it before it drives a decision.
- **[MEASURED]**: produced by a throwaway prototype on this machine (§4.1; commands in §7.1).
- **[ESTIMATE]**: derived arithmetic, derivation shown.
- **[TEAM-n]**: a number taken from team report n, with that report's own tag.

**Machine.** Firecracker/KVM VM, 4 vCPU Intel Xeon @ 2.30 GHz (family 6 model 173, AVX-512), 15 GB
RAM, no GPU, Mesa lavapipe 25.2.8 (LLVM 20.1.2, Vulkan 1.4.318), rustc 1.97.0. During my runs
another agent's CPU-bound Python process occupied one core; load average 0.3–2.9. That noise is
part of what is being characterised.

---

## 1. Summary and recommendation

1. **Acceptance is defined against the display period T, not against the median.** Steady-state:
   p50 ≤ 0.75 T, p99 ≤ T, p99.9 ≤ 1.25 T, max ≤ 2 T. During the six standard destruction scenarios:
   p99 ≤ T, max ≤ 1.5 T, no frame > 2 T. Tails are only reported with enough frames: p99.9 needs
   ≥ 18,000 frames, so frames from ≥ 5 replays are pooled (§3.3). Report 02's "p99 ≤ 1.25 × median"
   is replaced. It penalises an engine for being fast. It also cannot be checked on this VM: a
   perfectly constant 4.2 ms CPU workload already shows p99/p50 = 1.42–1.59 here [MEASURED].
2. **Three classes of evidence, and each criterion names its class** (§2.2):
   - **(a) deterministic counters**, verifiable here: instruction counts, simulated cache misses,
     work units per frame, bytes, hashes;
   - **(b) relative CPU wall time**, usable here only for ALU-bound code;
   - **(c) real-GPU and real-PC timings**, which need dedicated tier hardware.

   Frame-rate stability under destruction is made testable here by **work-meter budgets** (N1).
   Every subsystem meters its work per frame. Tests assert the caps under adversarial replays.
   Real hardware then only has to confirm the cost per work unit.
3. **Harness: an in-house, zero-dependency `vx-bench`** of an estimated 600–900 lines, with
   four modes:
   - `wall`: hierarchical bootstrap over process invocations;
   - `icount`: cachegrind with a fixed consumer cache model;
   - `frames`: tail statistics and a hitch flight recorder;
   - `alloc`: a tagged counting allocator.

   Results go to JSONL with machine, toolchain, commit, load and steal recorded. Criterion 0.8.2
   costs 49 crates and 12.0 s / 19.6 s clean (debug/release) and adds no capability we need
   [MEASURED].
4. **CI gate: instruction counts and simulated misses, not wall time.**
   - Ir is bit-identical across runs [MEASURED]. Wall time on this VM varies 21–26% (CV) for
     memory-bound kernels, and between-process medians differ up to 1.70× [MEASURED].
   - Two traps, both measured:
     - Valgrind 3.22 cannot decode AVX-512: a `target-cpu=native` binary dies with SIGILL, and
       runtime detection silently takes the non-AVX-512 path. The gate therefore runs on an
       x86-64-v3 build.
     - Cachegrind's default LL model is the host's 512 MiB L3. It must be pinned to a consumer
       size (`--LL=33554432,16,64`), which turned 1.05 M into 5.0 M LL misses on the same run.
5. **Golden images on lavapipe: exact hashes for per-pixel passes, tolerance only across
   implementations.** A float-heavy compute shader gave bit-identical output in 8/8 runs at
   LP_NUM_THREADS ∈ {1, 2, 4}. An atomic-append order changed in every run with ≥ 2 threads. Against
   a CPU f32 reference, 18.0% of pixels differed bitwise (max abs 2.2·10⁻³) [MEASURED]. The WGSL
   spec allows reassociation, fusion and 2.5-ULP division [READ]. Consequences:
   - integer outputs are compared exactly against CPU references;
   - float images are compared exactly against goldens from the same pinned Mesa version;
   - FLIP tolerances apply only across implementations;
   - every GPU test runs at ≥ 2 lavapipe threads, twice, to expose order dependence.
6. **Budgets (§4.3–4.4).**
   - **Steady-state GPU p50 allocation:** 12.5 ms at 60 Hz and 6.25 ms at 120 Hz.
   - **Two team plans do not fit:**
     - HIGH 4K at 120 Hz (02) is incompatible with 04's 5.1–5.4 ms HIGH lighting. Lighting
       must drop to ≤ 3.0 ms there.
     - MID at 1440p/60 has only ~0.6 ms of reserve.
   - **VRAM caps:** 2.0 / 4.0 / 14 GB. **RAM caps:** 3 / 6 / 12 GB.
   - **The largest CPU risk is streaming generation.** Report 05's prototype needs 72–77 core-ms
     per frame for a MID sprint against an 8–16 core-ms budget [TEAM-05, TEAM-06].
7. **Reference engine: real measurements but thin margins.**
   - Its wiki records Mac mini M4 benchmarks: 102–121 fps average, 1% lows of 56–61.5 fps at
     2560×1440, and a 25–28 ms frame when a 700 k-voxel tree detaches [READ].
   - The "≥ 60 fps" claim for the video's RTX 4070 has no recorded run.
   - Its benchmark skips the frames after each route jump, so it hides streaming hitches. It
     contains no destruction.
   - Its own lesson is ours: "a change that gave 26% [on the cloud software rasterizer] gave
     nothing on the Mac" [READ].

**Highest-value first experiments** (§7.2):
- build `vx-bench` and calibrate this VM's noise (A/A runs);
- the B1 traversal throughput on real LOW/MID/HIGH GPUs, the largest unknown;
- the destruction-storm work-meter replay on CPU;
- the lavapipe golden and determinism matrix;
- the generator-throughput gap.

---

## 2. Requirements derived from the goals

### 2.1 Definitions used by every criterion

- **Tiers** (from the task brief; reference cards for runs):
  - **LOW:** GTX 1060 6 GB, RX 580 8 GB, a recent iGPU; 4–6 cores; 8–16 GB RAM;
    output 1080p60 from 720p internal plus TAAU.
  - **MID:** RTX 3060 12 GB / RTX 4060 8 GB; 6–8 cores; 16 GB; output 1440p60 from 1080p
    internal, plus a 120 Hz "performance" preset.
  - **HIGH:** RTX 4090/5090; ≥ 16 cores; 32 GB; 4K60 at full quality, and 1440p→4K at 120 Hz with
    a performance preset.

  Steam's 2026 survey puts the 8 GB and 16 GB VRAM tiers at ~25–35% each and 8-core CPUs as the
  modal configuration [SNIPPET Tom's Hardware, Wccftech]. The RTX 3060 remains the most common
  card [SNIPPET]. MID is therefore the realistic primary target.
- **T** is the display period (16.67 ms at 60 Hz, 8.33 ms at 120 Hz). The frame time used is:
  - present-to-present (PresentMon `MsBetweenPresents` [READ]) with vsync off for budget runs;
  - plus GPU frame time (first-to-last timestamp);
  - plus the main-thread CPU frame.
- **Hitch:** a frame > 1.5 T. **Visible stall:** a frame > 3 T.
- **Voxel counts.** "Billions of voxels" is ambiguous. The reference video counts something
  unspecified (§3.1). Every report must state which of these it means:
  - **(L)** logically addressable cells;
  - **(G)** non-empty full-resolution voxels in the persistent world;
  - **(R)** full-resolution voxels resident in VRAM;
  - **(V)** full-resolution voxels visible per frame.
- **Standard replays.** All are deterministic seed + input-stream replays (report 06):
  - **SC1–SC5 camera paths:** forest/grass, dense city, cave/interior, rubble field, water and
    fire.
  - **DS1–DS6 destruction:**
    - DS1: one blast of r = 2 m (4/3·π·80³ ≈ 2.14 M voxel cells);
    - DS2: felling a 20 m tree (≈ 0.7 M voxels, the reference's case);
    - DS3: cutting a whole field at once, 50 × 50 m of 1 m crop at 10% fill
      (2000·2000·40·0.1 ≈ 16 M voxels);
    - DS4: collapse of report 03's 12.5 M-voxel building;
    - DS5: a storm of 10 blasts/s at r = 1 m for 60 s;
    - DS6: artillery 500 m from the camera.
  - **ST1–ST4 streaming:** sprint at 10 m/s, vehicle at 40 m/s, cold fast travel, flight.

### 2.2 Acceptance criteria (proposal for `docs/ACCEPTANCE.md`)

"Here" codes: **c** = CPU-verifiable on this VM (deterministic counters, or relative ALU-bound
wall time); **l** = lavapipe, correctness only; **g** = needs real GPU / real PC.

**Performance (frame time and scale)**

| ID | Metric | LOW | MID | HIGH | Method | Here |
|---|---|---|---|---|---|---|
| PF-1 | Steady frame time on SC1–5: p50 / p99 / p99.9 / max | ≤ .75T / T / 1.25T / 2T at 1080p60 | same at 1440p60; perf preset at 120 Hz | same at 4K60; 1440p→4K at 120 Hz | PresentMon + engine timestamps, ≥ 5 replays, ≥ 18k pooled frames | g |
| PF-2 | Frame pacing: p99 of \|Δ consecutive present interval\| | ≤ 2 ms | ≤ 2 ms (1 ms @120) | ≤ 1 ms | same capture | g |
| PF-3 | Main-thread CPU per frame, p99 | ≤ 4 ms | ≤ 4 ms (3 @120) | ≤ 3 ms | engine timer; Ir budget in CI | c (Ir), g |
| PF-4 | Worker core-ms per subsystem, p99 | 03/06 table (≈ 24 total) | ≈ 50 | ≈ 107 | job profiler; Ir × calibrated ns/Ir | c (rel.), g |
| PF-5 | GPU pass time vs allocation of §4.3 | ≤ alloc + 10% | same | same | timestamp queries per pass | g |
| PF-6 | Parallel efficiency with one core stolen | ≥ 0.7 of 3-worker ideal | — | ≥ 0.7× linear 8→16 cores | job benchmark with a competing spinner | c |
| PF-7 | Scale: (L) addressable; (R) LOD0 window | ≥ 10¹³; ≥ 1·10⁹ | ≥ 10¹³; ≥ 2·10⁹ | ≥ 10¹³; ≥ 8·10⁹ | counters in `FrameStats` | c |
| PF-8 | No O(world) memory: RSS(64 km² world) / RSS(1 km²) | ≤ 1.05 | ≤ 1.05 | ≤ 1.05 | two seeds, same replay | c |

**Destruction**

| ID | Metric | LOW | MID | HIGH | Method | Here |
|---|---|---|---|---|---|---|
| DE-1 | Frame time during DS1–DS6: p99 / max / frames > 2T | T / 1.5T / 0 | same | same | as PF-1; event window ± 2 s | g |
| DE-2 | Per-frame work caps hold: GPU upload bytes; synchronous edit cost on the main thread | 8 MB; ≤ 0.5 ms, independent of N | 16 MB; same | 32 MB; same | work meters (N1) under DS1–6 and adversarial search (N7) | c |
| DE-3 | Edit → first visible change; bulk convergence (≤ 64 k bricks) | ≤ 2 frames; ≤ 0.5 s | same | same | frame index of the first VB change; queue drain | c (counts), l |
| DE-4 | CPU edit apply, sphere carve | ≥ 50 M vox/s/core at r = 0.2 m; ≥ 500 M at r = 2 m | same | same | `wall` + `icount` | c |
| DE-5 | Structural response: detach (L0); collapse decision (L2/L3) | ≤ 1 tick; ≤ 2 s | same | ≤ 1 s | tick counters | c |

DE-4 rests on report 01's measured 63–760 M voxels/s per core [TEAM-01]. DE-5 rests on report 03's
0.3–2 s solve latency [TEAM-03].

**Memory**

| ID | Metric | LOW | MID | HIGH | Method | Here |
|---|---|---|---|---|---|---|
| ME-1 | Total app VRAM (and ≤ 90% of `VK_EXT_memory_budget`) | ≤ 2.0 GB | ≤ 4.0 GB | ≤ 14 GB | memory-budget extension; per-pool counters | c (pool counters), g |
| ME-2 | Peak RSS (VmHWM) | ≤ 3 GB | ≤ 6 GB | ≤ 12 GB | `/proc/self/status`, tagged allocator | c |
| ME-3 | Resident geometry + material per surface voxel; per 2.5 cm column | ≤ 3.0 B; ≤ 16 B | same | same | pool bytes ÷ counted surface voxels | c |
| ME-4 | Leak/soak: RSS slope after warm-up over 30 min of DS5 + ST1 | ≤ 1 MB/min | same | same | sampled VmRSS | c |
| ME-5 | Heap allocations per steady-state frame on the main thread | 0 in hot loops; p99 ≤ 16 | same | same | counting allocator | c |

ME-3 rests on report 01's measured 1.1–2.9 B per surface voxel and 7–16 B per 2.5 cm column
[TEAM-01].

**Streaming and loading**

| ID | Metric | LOW | MID | HIGH | Method | Here |
|---|---|---|---|---|---|---|
| ST-1 | Holes: frames with missing required coverage at ≤ 40 m/s | 0 | 0 | 0 | coverage counter per frame | c |
| ST-2 | LOD0 radius maintained at ≤ 10 m/s | ≥ 90% of target | same | same | radius counter | c (needs generator speed) |
| ST-3 | Fast travel: first frame (coarse); full LOD0 cached / uncached | ≤ 0.5 s; ≤ 1 s / ≤ 3 s | same | same | event timestamps | c, g |
| ST-4 | Cold boot to first interactive frame (SATA SSD) | ≤ 3 s | ≤ 3 s | ≤ 2 s | wall clock from `exec` | g |
| ST-5 | Edit persistence loss window after a crash | ≤ 1 s | same | same | kill −9 test, journal replay | c |

ST-3 and ST-5 are report 05's S3 and S6 [TEAM-05].

**Graphics**

| ID | Metric | LOW | MID | HIGH | Method | Here |
|---|---|---|---|---|---|---|
| GX-1 | Integer render outputs (VB voxel id, face, hit mask) vs CPU `vx_trace_cpu` | exact | exact | exact | golden tests at LP_NUM_THREADS 1 and 4 | l |
| GX-2 | Float images vs stored golden (same Mesa build) | identical hash | same | same | FNV/BLAKE hash | l |
| GX-3 | Image vs path-traced reference (static scenes) | FLIP mean ≤ τ₁, p99 ≤ τ₂ (τ from B-ARCH-9) | tighter τ | tighter τ | offline PT reference | l |
| GX-4 | Light leaks: interior/exterior luminance of a closed 1-voxel-thick box in sun | ≤ 10⁻³ | same | same | probe pixels | l |
| GX-5 | GI convergence after an edit: frames to within 10% of converged radiance | ≤ 30 | ≤ 20 | ≤ 15 | DS1 on SC2, per-tile error | l (frames, not ms) |
| GX-6 | Temporal stability: luminance flicker on a slow pan vs 64-spp temporal reference | ≤ τ_f | same | same | flicker metric of report 02's B8 | l |
| GX-7 | Path-trace mode converges (FLIP to 4096-spp) within N s | best effort | 10 s | 2 s | — | l (quality), g (time) |

**Physics and simulation**

| ID | Metric | LOW | MID | HIGH | Method | Here |
|---|---|---|---|---|---|---|
| PH-1 | Mass ledger drift over DS1–DS6 and 10⁵ ticks (voxels, water, granular) | 0 units | 0 | 0 | integer ledger diff | c |
| PH-2 | Spurious energy gain in closed systems (rubble pile, sloshing tank) | ≤ 0.1%/s, never sustained | same | same | ledger | c |
| PH-3 | Cantilever critical length vs analytic L = √(f_t·h/3ρg) | ±15% | ±15% | ±10% | 03's test scenes | c |
| PH-4 | Active fragments within budget; overload follows 03's order (never drop a tick) | budget | budget | budget | counters | c |

**Determinism**

| ID | Metric | LOW | MID | HIGH | Method | Here |
|---|---|---|---|---|---|---|
| DT-1 | State hash equality: 1/2/4/8 workers × 10 runs × debug/release × AVX2/AVX-512 dispatch | 100% | 100% | 100% | replay hash lanes | c |
| DT-2 | Rewind-and-restep every tick (Jolt-style "check determinism" [READ]) | no divergence | same | same | CI mode | c |
| DT-3 | Schedule fuzzing: randomized job order and steal seeds | no divergence | same | same | N4 | c |
| DT-4 | No GPU → simulation data path (static check plus test) | none | none | none | lint and readback audit | c |
| DT-5 | Cross-OS / cross-CPU same-binary determinism | stretch | stretch | stretch | Windows vs Linux replay | g |

**AI-native tooling, game and engineering**

| ID | Metric | Threshold (all tiers unless noted) | Method | Here |
|---|---|---|---|---|
| AI-1 | Runtime state reachable through VXP with a JSON Schema | 100% of registered types | schema coverage test | c |
| AI-2 | Headless run and `render_to_png` | works on lavapipe | CI | l |
| AI-3 | Shader hot reload, edit → new pixels | ≤ 0.5 s | timestamped | c, l |
| AI-4 | Rust hot restart, edit → running, at 100 edited chunks | ≤ 3 s (06's B-ARCH-7) | timestamped | c |
| AI-5 | Runtime with network disabled and no AI calls | runs | network-namespace test | c |
| AI-6 | Every number in `docs/benchmarks/` has provenance JSON | 100% | lint | c |
| GM-1 | Navigation: query p99; repair after a 2.5 m blast | ≤ 1 ms; ≤ 5 ms core (06 measured 0.39–0.48 ms and 4.4 ms max) | replay | c |
| GM-2 | 100 animated voxel characters, GPU | ≤ 1.5 ms MID | B-ANIM-1 | g |
| AU-1 | Audio underruns over 30 min of DS5 at 48 kHz with 256-frame buffers | 0 | soak test | c (Ir), g |
| AU-2 | Audio callback p99.9 | ≤ 50% of period (2.67 ms) | callback timer | c (rel.), g |
| AU-3 | Objective audio QA (rule 9) | per report 10 | report 10 | c |
| EN-1 | Clean `cargo build --workspace` on this 4-vCPU VM, dev profile (opt 1, deps opt 3) | ≤ 120 s | `cargo build --timings`, 3 samples on an idle VM | c |
| EN-2 | Incremental: leaf-body edit → test binary; `vx-core` signature edit | ≤ 3 s; ≤ 30 s | scripted touch-edit | c |
| EN-3 | `cargo test --workspace`; clippy | ≤ 5 min; ≤ 2 min | CI timer | c |
| EN-4 | Unique crates in the release dependency tree | ≤ 60, each in DEPENDENCIES.md | `cargo tree` | c |

EN-1 derivation [ESTIMATE]:
- wgpu alone is 41–60 s clean release (B-0001, report 02) [TEAM-02];
- report 06 measured 4.4 s clean for 18 k lines in 12 crates [TEAM-06], which scales to
  ≈ 25–35 s for ~100 k lines.

---

## 3. Survey of approaches (with sources)

### 3.1 The reference engine and video: measured vs claimed

| Claim | Evidence found | Assessment |
|---|---|---|
| "almost 9 billion cubes, each one 2.5 cm" (video description [READ via page HTML]) | Repo world grid 94208 × 5760 × 94208 = 5.1·10¹³ logical cells (L) [READ README]. Brick pool default 400 k bricks ≈ 2·10⁸ full-detail voxel slots (R) [TEAM-02]. Full-island bake: 470.9 M bricks, 36.6 GB, 4437 s [READ docs/GOTHIC.md]. | The count's definition is not stated. "9 B" fits neither (L) nor (R) of the current repo; it probably counts (G) in the earlier field demo. Unverifiable. |
| "at least 60 frames per second on my screen" (RTX 4070 12 GB, i5-12600KF, 3440 × 1440 [READ]) | No RTX 4070 benchmark output is in the repo. README: "not been measured on real hardware yet" [READ]. The wiki says that README text is stale and records Mac mini M4 runs: average 102.6–121 fps, 1% low 56.3–61.5 fps, world tracing 8.07 ms, at 2560 × 1440 internal [READ wiki, GOTHIC.md]. | Met on average with ~1.7–2× margin. The 1% low hovers at the line; the wiki itself says "the margin is thin". |
| Tractor drives into the field: 20 fps. Whole-field cut: 2 fps. Then "the AI found out why, and fixed it" [READ video description]. | No before/after numbers for these scenarios in the repo. Tree felling on the M4: one 25–28 ms frame "when the tree breaks loose (game update 17–20 ms: taking 700k voxels out of the world)" [READ docs/PAINTED.md]. | Destruction spikes are the architecture's weak point. 700 k voxels in ~18 ms ≈ 26 ns/voxel, synchronous on the main thread. |
| Memory | "Memory footprint 8.0 GB" for the 435 m land [READ wiki]; 3.1–5.5 GB peak in renderer experiments [READ PAINTED.md]; O(world) coarse table ≈ 780 MB RAM plus the same on the GPU [TEAM-05]. | Far from "minimal RAM". |

**Benchmark methodology** [READ `src/app/Benchmark.h`, `Renderer.cpp`, `main.cpp`]:

- A 100–125 s scripted camera flight with a 1 s warm-up.
- It reports average fps, "1% low" (the mean of the slowest 1% of frames), the worst frame, and
  per-section numbers.
- GPU time comes from `GL_TIME_ELAPSED` queries read 4 frames late, without blocking. This is
  good practice.
- It **skips 4 frames after each route switch**, which excludes exactly the streaming hitches.
- There is no destruction in the benchmark.
- Results are single runs without variance. One A/B used "three alternated runs each" [READ
  GOTHIC.md], which is good practice.
- A "slowest moments" list with a per-phase split, plus `VX_HITCH`, gives cheap spike attribution.
  Keep this idea (N5).
- The streaming budget shrinks after slow frames: "after a frame slower than easyMs" [READ
  WorldStream.h]. Measured frame time therefore feeds back into the workload. Any benchmark of
  such a system must log the budget state.

"1% low" has two incompatible industry definitions: the mean of the slowest 1%, or the 99th
percentile [SNIPPET ASUS, Android developer docs]. We report percentiles and say which.

### 3.2 CPU benchmarking methodology

- **Repetition at several levels.** Kalibera & Jones (ISMM 2013) [READ abstract]: variation
  arises between builds, between executions and between iterations. Repetition is "most needed
  where most uncertainty arises". They give a cost model for repetitions per level and
  effect-size confidence intervals. Their 2020 follow-up extends this to arbitrary levels
  [SNIPPET].
- **Measurement bias.** Mytkowicz et al. (ASPLOS 2009) [SNIPPET]: the size of the UNIX
  environment and the link order alone biased results enough to flip conclusions (a secondary
  source quotes −O3 vs −O2 between +8% and −7%). STABILIZER (Curtsinger & Berger, ASPLOS 2013)
  [SNIPPET, title only] randomises layout at runtime to turn that bias into variance.
- **Choice of estimator.** Chen & Revels (2016, arXiv 1608.04295) [RECALLED; the arXiv fetch was
  rate-limited] argue that timing noise is mostly positive and additive, which favours the
  minimum (as used in BenchmarkTools.jl). The minimum hides real variance that a player feels,
  for example cache-contention effects. We use the median for decisions and report the minimum.
- **Microbenchmark frameworks:**
  - criterion.rs: bootstrap CIs, linear-regression sampling, HTML reports [RECALLED];
  - divan [RECALLED];
  - tango-bench: *paired* A/B in one process [RECALLED];
  - brunch [RECALLED].

  Measured costs are in §4.2.
- **Instruction-count benchmarking.**
  - gungraun (formerly iai-callgrind): "Valgrind's profiling tools like Callgrind, Cachegrind
    and DHAT … extremely accurate and consistent … even in virtualized CI environments …
    completely negating the noise", one run per benchmark [READ README].
  - rustc-perf uses instruction counts as its main metric. A change counts as significant when
    it falls outside an IQR fence (Q3 + 1.5·IQR) of historical relative changes [READ
    docs/comparison-analysis.md]. Thresholds therefore adapt per benchmark.
- **Hardware counters** (`perf stat` cycles and instructions) are the gold standard on real
  machines. They are not available here (§3.7).

### 3.3 Frame-time capture and tail statistics

- **What to capture.** PresentMon's metric set [READ] separates the CPU, GPU and display
  timelines:
  - `MsBetweenPresents`, `MsBetweenDisplayChange` and `MsUntilDisplayed`;
  - `MsCPUBusy`, `MsGPUBusy` and `MsGPUTime`;
  - `MsAnimationError` (CPU delta vs display delta, i.e. pacing);
  - click-to-photon latency.

  Our in-engine `FrameRecord` mirrors these fields so that Windows PresentMon captures and engine
  logs join on frame id.
- **Tail statistics need sample size** [ESTIMATE].
  - A distribution-free 95% CI for the q-quantile spans order statistics
    n·q ± 1.96·√(n·q(1−q)).
  - The p99.9 interval as a function of the number of frames n:

    | Run | n (frames) | p99.9 CI spans the … slowest frame |
    |---|---|---|
    | 60 s at 60 fps | 3,600 | 1st–9th |
    | 300 s | 18,000 | 9th–28th |
    | 300 s at 120 fps | 36,000 | 24th–49th |

  - Below ~18 k frames, "p99.9" is just the max with extra steps. Short destruction windows
    (DS1, 2–5 s) therefore report **max and hitch counts per run over R ≥ 5 runs**, not
    percentiles.
  - For rare-event claims, use the rule of three: 0 hitches in n frames gives a 95% upper bound
    of 3/n. "≤ 1 hitch per 10 min at 60 Hz" (rate 2.8·10⁻⁵) needs ≥ 108 k clean frames, i.e.
    30 min of replay.

### 3.4 GPU timing (future real-hardware runs)

- **Timestamps.**
  - Per-pass `vkCmdWriteTimestamp2` or pass `timestamp_writes` in wgpu (`TIMESTAMP_QUERY`,
    `…_INSIDE_PASSES`) [RECALLED API; lavapipe advertises `timestampComputeAndGraphics`,
    `timestampPeriod = 1`, 64 valid bits — MEASURED via vulkaninfo].
  - Resolve into a ring and read back 3–4 frames later. The reference does this with 4 query
    slots [READ].
  - Under async compute, pass durations overlap and do not sum. The frame GPU time is the last
    timestamp minus the first. Busy time comes from PresentMon `MsGPUBusy`.
  - `VK_EXT_calibrated_timestamps` puts CPU and GPU on one timeline. Lavapipe has it, so the
    plumbing can be tested here.
- **Clocks.**
  - For A/B microbenchmarks, lock clocks: `nvidia-smi --lock-gpu-clocks` and
    `--lock-memory-clocks`. `SetStablePowerState` alone does not lock the memory clock [SNIPPET,
    NVIDIA developer blog]. Nsight locks to base clocks [SNIPPET].
  - For **acceptance**, use default boost clocks after a ≥ 120 s heat soak, since that is what
    players get.
  - Record the clocks in both cases.
- **Deterministic GPU work counters.**
  - Pipeline statistics queries (invocation counts; lavapipe supports them [MEASURED]).
  - Shader-side atomic counters: traversal steps, bricks fetched, rays.
  - `VK_KHR_shader_clock` for in-shader cycle sampling on real hardware (also on lavapipe,
    where it is meaningless for timing).
- **Lavapipe timings are not GPU performance.** The reference wiki is direct evidence: "a change
  that gave 26% there gave nothing on the Mac" [READ].

### 3.5 Image correctness and golden tests

- **FLIP** (Andersson, Nilsson, Akenine-Möller et al., HPG 2020; HDR-FLIP 2021) [READ README;
  paper RECALLED]. It is a perceptual difference metric for alternating ("flipped") comparison,
  with LDR and HDR variants. The reference implementations are C++/CUDA/Python. Porting the LDR
  core to Rust is an estimated few hundred lines, so it does not need a dependency.
- **Exact hashes** are viable only when the implementation is fixed. The WGSL accuracy table
  [READ, gpuweb/gpuweb `wgsl/index.bs`] specifies:
  - `x/y`: 2.5 ULP;
  - `sin`/`cos`: absolute error ≤ 2⁻¹¹ on [−π, π];
  - `exp`: 3 + 2·|x| ULP;
  - `sqrt`: inherited from `1/inverseSqrt`;
  - "an implementation may reassociate" and "may fuse operations".

  Cross-vendor float bit equality is therefore not a property the spec gives. My lavapipe test
  (§4.1) confirms it on the CPU side.

### 3.6 Determinism verification

- **State hashing and replay** (report 06): per-tick hash lanes per subsystem.
- **Jolt.** Rewinds and re-steps every tick in its "Check Determinism" mode. It documents which
  APIs are *not* deterministic (broad-phase queries, listener callback order, the active-body
  list). Cross-platform determinism costs ≈ 8% [READ Docs/Architecture.md].
- **Report 06's ordered-combine job system:** 1 bit pattern over 40 runs, against 21 for rayon's
  adaptive `sum` [TEAM-06].
- **GPU order dependence is real on lavapipe** (§4.1). Lavapipe can therefore be used to *find*
  order-dependent GPU code, provided tests run multi-threaded and repeated.

### 3.7 Tools in this container (inventory) [MEASURED]

| Tool | Status | Implication |
|---|---|---|
| `perf` | **missing**. `/sys/bus/event_source/devices` has only breakpoint, msr, software, tracepoint, uprobe: **no `cpu` PMU**. `perf_event_paranoid = 2`. | No hardware counters even if perf is installed. Software events (task-clock, context switches) would still work. |
| valgrind 3.22.0 | present: memcheck, cachegrind, callgrind, dhat, massif, helgrind, drd; `cg_annotate`, `cg_diff`, `callgrind_annotate`, `ms_print` | Instruction-count and simulated-cache gating. **No AVX-512** (§4.1). |
| heaptrack, hyperfine, samply, bpftrace, uftrace, rr, mold, sccache, cargo-nextest/flamegraph/bloat/llvm-lines | missing | samply, hyperfine and cargo-* could be `cargo install`ed from crates.io if needed (not done). |
| strace, gdb, lldb, llvm-mca(-18), clang, lld, taskset, chrt, nice, jq, python3, cargo-miri | present | llvm-mca gives static throughput estimates for hot loops. chrt helps against in-VM noise but triggers RT throttling (§4.1). |
| vulkaninfo / lavapipe | Mesa 25.2.8, LLVM 20.1.2, Vulkan 1.4.318, subgroup size **8 only**. Has timestamps, pipeline statistics, shader clock, calibrated timestamps, `VK_EXT_memory_budget`, ray query, int64/f64. | Full GPU code paths can be exercised for correctness. Code that depends on subgroup size is tested only at 8 (real: 32/64). |
| clocksource | `tsc` (constant, nonstop), `Instant::now()` + `elapsed` ≈ 24–29 ns per call | Cheap enough for per-pass CPU timing. |
| CPU frequency control | none (no cpufreq in the VM) | Turbo/frequency cannot be pinned here. |

---

## 4. Quantitative comparison

### 4.1 Measurements made for this report [MEASURED]

Prototypes are in `/tmp/claude-0/s/285910156668/scratchpad/proto-bench/` (throwaway; commands in
§7.1).

**(a) Wall-time noise by kernel type.** 300 samples per process, 3 processes unpinned, plus pinned
and SCHED_FIFO variants:

| Kernel | p50 (µs), range over processes | Within-process CV | Within MAD | 95% CI of median (bootstrap) | Between-process spread of medians |
|---|---|---|---|---|---|
| ALU (xorshift + popcount, 0.5 M iters) | 1165.9–1182.4 | 1.4–10.2% | 0.8–1.3% | ±0.16–0.34% | 1.4% |
| pointer chase, 256 MiB, 20 k dependent loads | 1105.6–1875.5 | 21–26% | 6.6–19% | ±1.4–4.8% | **1.70×** |
| streaming read-modify-write, 256 MiB | 31,514–33,154 | 7.9–13.4% | 4.5–8.3% | ±1.3–5.8% | 5% |
| 4 threads × ALU (4 vCPU, 1 core busy elsewhere) | 2550–2781 | 11–12% | 1.5–7.8% | ±0.3–1.9% | 9% |
| same with SCHED_FIFO | 1368.5 | 5.2% | 3.9% | ±0.96% | — |
| 3 threads × ALU | 1317–1566 (1318 FIFO) | 12–17% | 2.7–7.2% | ±0.6–1.9% | 19% |

Readings:

1. **ALU-bound wall time is usable here for ≥ 2% effects** with ≥ 5 invocations.
2. **Memory-bound wall time is not usable on this VM.** The medians of one fixed binary span
   1.70× across processes, so differences below ~2× are inconclusive.
3. **Straggler effect.** A 4-way parallel phase on 4 vCPUs took 2.2–2.4× the single-thread time
   because one core was shared with another process. That is the LOW-tier reality too: 4–6 cores
   with OS and launcher load. Frame-critical jobs must use ≤ cores − 1 workers or fine-grained
   work stealing (PF-6).
4. **SCHED_FIFO removes in-VM interference but trips RT throttling.** The max outlier was 43.1 ms.
   The kernel default `sched_rt_runtime_us = 950000` per 1 s leaves 50 ms for normal tasks
   [READ kernel doc sched-rt-group.rst; values MEASURED in /proc]. Use it only for short,
   deliberately bounded runs.

**(b) Valgrind as a gate.**

- **Determinism.** `I refs` were identical in 3/3 runs (60,438,912). Cache-simulation outputs
  were identical in 2/2.
- **Default LL model.** Cachegrind auto-configures LL from the host L3: 536,870,912 B, 32-way.
  With `--LL=33554432,16,64` (32 MiB, typical desktop) the same run's LL misses went from
  1,052,860 to 5,000,435.
- **AVX-512.**
  - `is_x86_feature_detected!("avx512f")` returns **false under valgrind** and true natively.
  - A `-C target-cpu=native` build dies with "unhandled instruction bytes 0x62 …" (the EVEX
    prefix), i.e. SIGILL.
  - Valgrind's AVX-512 tracking bug 383010 is still open [SNIPPET].
- **Slowdown.**
  - ALU loop: 0.50 s → 8.2–8.3 s, ≈ 16–17×.
  - Memory-bound loop: 0.51 s → 4.57 s, ≈ 9×.
  - Fixed start-up cost ≈ 0.25 s.

  A gate of 50 scenarios of ~100 ms native each costs ≈ 50 × (1.7 + 0.25) s ≈ 1.6 min
  [ESTIMATE].

**(c) A constant workload in a 60 Hz loop on this VM.** 4.2 ms of ALU work per frame, 2000
frames:

| Run | p50 | p99 | p99.9 | max | p99/p50 | frames > 1.25× | > 1.5× | > 2× |
|---|---|---|---|---|---|---|---|---|
| unpinned | 4.21 ms | 6.00 | 10.73 | 11.08 | 1.42 | 69 | 15 | 6 |
| taskset cpu 2 | 4.15 ms | 6.61 | 8.81 | 10.15 | 1.59 | 182 | 31 | 5 |

The VM alone creates p99/p50 ≈ 1.4–1.6 and max ≈ 2.5× on zero-variance work. **No frame-time
tail criterion can be judged here.** Only deterministic work counts can be judged here (N1).

**(d) Lavapipe golden-image determinism.** wgpu 31 compute shader, 512 × 512 SDF ray-march with
sin/cos/exp/pow/normalize, plus an atomic-append list:

| Output | LP_NUM_THREADS = 1 | = 2 | = 4 |
|---|---|---|---|
| image hash | `4cd11787…` (2/2 runs) | same (2/2) | same (4/4) |
| append order hash | identical in 2/2 runs | different in each of 2 runs | different in each of 4 runs |
| append contents, sorted | identical | identical | identical |

Against a Rust f32 reference of the same shader:

- 47,300 of 262,144 pixels (**18.0%**) differ bitwise;
- max abs error 2.18·10⁻³; max 36,500 ULP (on tiny values);
- hit/miss mask identical.

### 4.2 Harness options [MEASURED clean builds, one sample each, default linker, load 1.4→2.9]

| Option | Unique crates | Clean debug | Clean release | Statistics | Runs here | Notes |
|---|---|---|---|---|---|---|
| criterion 0.8.2 | 49 | 12.0 s | 19.6 s | bootstrap, regression | yes (noisy) | plots and serde stack |
| divan 0.1.21 | 19 | 4.2 s | 5.9 s | sample stats, alloc counting | yes | proc-macro |
| tango-bench 0.9.0 | 48 | 8.1 s | 12.4 s | **paired** A/B | yes | needs dylib build of both versions |
| gungraun 0.20.1 | 31 (+ runner binary, not measured) | 8.5 s | 7.7 s | one-shot Ir/cache | yes | wraps valgrind/perf |
| brunch 0.12.1 | 4 | 0.7 s | 0.9 s | simple | yes | minimal |
| hdrhistogram 7.6.0 | 15 | 3.0 s | 4.3 s | histograms | — | for frame logs |
| **in-house `vx-bench`** | **0** | ≈ 1 s [ESTIMATE] | ≈ 1 s | hierarchical bootstrap, icount, frames, alloc, JSON | yes | ~600–900 lines [ESTIMATE]. The core stats (median, MAD, bootstrap CI) took ~60 lines in the prototype. |

Metric quality on this VM:

| Metric | Run-to-run noise | Captures memory-layout regressions? | Matches the production code path? | Here |
|---|---|---|---|---|
| wall time, ALU-bound | 0.2–1.4% | partly | yes | yes |
| wall time, memory-bound | 21–26% CV; 1.7× between processes | yes, but drowned by noise | yes | no |
| Ir (cachegrind or callgrind) | 0% | no | **no AVX-512** | yes |
| simulated D1/LL misses (fixed 32 MiB LL) | 0% | yes (a model: no prefetchers) | no AVX-512 | yes |
| hardware counters | low | yes | yes | **no PMU** |
| GPU timestamps | low with locked clocks | yes | yes | no (lavapipe meaningless) |
| GPU work counters (steps, fetches, invocations) | 0% | proxy only | yes | yes (lavapipe) |

### 4.3 Frame budgets per tier

**Derivation of the steady-state allocation** [ESTIMATE]:

- PF-1 requires p99 ≤ T.
- Allow content-driven GPU p99/p50 of 1.25 (view changes, streaming, effects), plus ~5% for
  driver, present and compositor overhead.
- Then p50 ≤ T/1.25/1.05: **12.7 ms at 60 Hz** and **6.35 ms at 120 Hz**, rounded down to
  12.5 and 6.25 ms.

GPU allocation, ms of p50. The "source" column gives the derivation or the team estimate.

| Pass | LOW 720p→1080p @60 | MID 1080p→1440p @60 | HIGH 1440p→4K @60 | HIGH perf @120 | Source |
|---|---|---|---|---|---|
| P0/P1 edit apply + structure maintenance | 0.5 | 0.5 | 0.4 | 0.3 | 02. Per-frame upload ≤ 8/16/32 MB; 8 MB over PCIe 3 ×16 at ~12 GB/s ≈ 0.65 ms on the copy queue (overlapped) [ESTIMATE] |
| P2 dynamic bodies and characters | 1.0 | 1.0 | 0.8 | 0.5 | allocation; B9/B-ANIM-1 decide |
| P3 primary trace | 3.0 | 2.0 | 1.0 | 0.8 | 02: 1.2–3.1 ms at 720p on a GTX 1060; 1.4–3.5 at 1440p on a 4060 (× 0.56 for 1080p) [TEAM-02 est.] |
| P4 resolve and material | 0.4 | 0.5 | 0.5 | 0.3 | allocation |
| Lighting, atmosphere, post (04) | 3.6 | 5.1 | 5.4 | **≤ 3.0** | 04: 3.5–3.7 / 4.9–5.3 / 5.1–5.4 [TEAM-04 est.] |
| TAAU | 0.5 | 0.6 | 0.8 | 0.5 | ≈ 40 B/px of traffic × output px ÷ bandwidth: 83 MB ÷ 192 GB/s = 0.43 ms on LOW [ESTIMATE] |
| particles, water surface, smoke render | 1.0 | 1.2 | 1.0 | 0.5 | allocation |
| GPU cosmetic simulation (03) | 0.5 | 0.8 | 1.5 | 0.3 | allocation |
| UI and debug | 0.2 | 0.2 | 0.2 | 0.1 | allocation |
| **sum / reserve** | 10.7 / **1.8** | 11.9 / **0.6** | 11.6 / 0.9 | 6.3 / **−0.05** | |

Findings:

- **(i) MID at 1440p/60 has a 0.6 ms reserve.** It is the most common hardware class and the
  primary target. Either internal resolution drops to ~900p, or lighting is cut by ~1 ms.
- **(ii) HIGH at 120 Hz cannot carry 04's HIGH lighting** (5.1–5.4 ms against ≤ 3.0 ms).
  Report 02 lists "HIGH: 4K at 120 Hz"; reports 02 and 04 must reconcile. The cheapest option is
  a HIGH-120 preset with MID-class lighting.
- **(iii) MID at 120 Hz** needs lighting ≤ ~2.5 ms and primary ≤ 1.2 ms, i.e. close to LOW
  lighting at 1080p.

These are allocations against which B1, B-L6 etc. report, not predictions. All GPU numbers above
are unmeasured estimates by reports 02 and 04, scaled from NAADF by FP32 lane throughput [TEAM-02].
FP32 scaling ignores the cache and bandwidth differences that dominate traversal. The GTX 1060 has
192 GB/s and a 1.5 MB L2 against the 3090 Ti's 1008 GB/s and 6 MB [RECALLED specs]. The error bars
are therefore probably ±2×.

**CPU (core-ms per 60 Hz tick; the simulation ticks at 60 Hz even when rendering at 120 Hz).**
Adopted from report 06 §4.4: LOW ≈ 24 of ~50 available, MID ≈ 50 of ~100, HIGH ≈ 107 of ~200.
Two corrections:

1. On LOW, count only (cores − 1) workers as available for frame-critical jobs, because of the
   straggler measurement above: 3 × 16.67 × 0.75 = 37.5 core-ms, which 24 still fits.
2. The render/main thread at 120 Hz must stay ≤ 3 ms per render frame. It only interpolates and
   submits.

The streaming row (8/16/32 core-ms) is **the largest open CPU risk**. Report 05 measured 4.3–4.6
cores of generation for a MID sprint, ≈ 72–77 core-ms per frame [TEAM-05]. The cache, prefetch and
adaptive-radius mitigations must buy ~5–9×, and ST-2 tests that.

### 4.4 Memory budgets per tier

**VRAM**, GB (cap ME-1). On an 8 GB card, MID leaves ≥ 4 GB to the OS, the compositor, the
browser, and the growth of the world pool where `VK_EXT_memory_budget` reports room.

| Item | LOW | MID | HIGH | Derivation |
|---|---|---|---|---|
| World geometry + materials (clipmap) | 0.60 | 1.60 | 5.0 | 05: 0.37 / 1.3 / 4.5 GB including 10% slack [TEAM-05 est.], rounded up for content variance |
| Lighting (VSRC, probes, shadow and history) | 0.10 | 0.20 | 0.65 | 04: 95 MB / 200 MB / 0.64 GB [TEAM-04 est.] |
| Render targets | 0.15 | 0.35 | 0.90 | see the derivation below |
| Dynamic bodies, fragments, characters | 0.15 | 0.30 | 0.80 | allocation |
| Fluids, smoke and fire volumes, particles | 0.10 | 0.25 | 0.80 | allocation |
| Upload staging (3 × per-frame cap) | 0.025 | 0.05 | 0.10 | 02: 8 / 16 / 32 MB per frame |
| Pipelines, descriptors, driver internal | 0.20 | 0.25 | 0.30 | [ESTIMATE] |
| Reserve (fragmentation, spikes) | 0.68 | 1.0 | 5.45 | 05 measured TLSF overhead ≤ 6.2% at the worst moment [TEAM-05] |
| **Cap** | **2.0** | **4.0** | **14.0** | |

Render targets on LOW [ESTIMATE]:

| Buffer | Size |
|---|---|
| Internal 0.92 Mpx: VB 16 B/px | 14.7 MB |
| Internal: resolve outputs ~20 B/px | 18.4 MB |
| Internal: HDR lighting buffers ~32 B/px | ~30 MB |
| Output 2.07 Mpx: 2 × RGBA16F TAA history | 33 MB |
| Post | ~10 MB |
| 3 swapchain images | 25 MB |
| **Total** | **≈ 0.13 GB** |

On HIGH, NAADF's 32-frame TAA used 973 MB at 1440p [TEAM-02], which explains the 0.9 GB.

**RAM**, GB (cap ME-2):

| Item | LOW | MID | HIGH | Derivation |
|---|---|---|---|---|
| World chunk images (CPU-authoritative near field), journal, cache buffers | 0.60 | 1.5 | 4.0 | 05: S4 "streaming RAM ≤ ~0.6 GB" on LOW [TEAM-05] |
| Simulation planes and brick-component graph (fluids, fire, structure) | 0.40 | 0.8 | 2.0 | allocation; 03 measured BCG at 27.6 k nodes per building |
| Rigid bodies and fragments | 0.10 | 0.3 | 0.8 | allocation |
| Navigation | 0.05 | 0.1 | 0.2 | allocation |
| Audio (synthesis state, propagation graph, buffers) | 0.15 | 0.25 | 0.5 | allocation |
| Streaming I/O and decompression | 0.10 | 0.2 | 0.4 | allocation |
| Replay ring and inspection | 0.05 | 0.1 | 0.2 | allocation |
| Code, runtime, driver user-mode, pipeline caches | 0.50 | 0.6 | 0.8 | [ESTIMATE] |
| Reserve | 1.05 | 2.15 | 3.1 | |
| **Cap** | **3.0** | **6.0** | **12.0** | the reference measured 8.0 GB [READ] |

### 4.5 Feasibility review: goal combinations in tension

| Tension | Numbers | Standard compromise | Verdict and criterion |
|---|---|---|---|
| **cm voxels vs low VRAM** | A flat surface has 1600 surface voxels/m² at 2.5 cm, ×1.5–3 for roughness. At ≤ 3 B each that is 7–14 KB/m², i.e. 7–14 GB per km² at full resolution [ESTIMATE]. LOW's world budget of 0.6 GB holds ~43–86 k m², a ~120–165 m radius of full resolution if nothing else were resident. 1 cm voxels: ×6.25 per m². | Clipmap LOD keeps constant bytes per ring (05). "Billions" is (L) and (G), not (R). | Feasible at 2.5 cm on LOW only with LOD0 ≈ ±24 m (02's preset). 1 cm only on HIGH or for near-field detail. PF-7 pins (R) per tier. |
| **Fully dynamic GI vs low-end** | Lumen budgets 4 ms at 1080p/60 on consoles (8 ms at 30) [SNIPPET Epic docs]. Fortnite: "only four milliseconds for dynamic GI and reflections combined" [SNIPPET]. LOW (GTX 1060, ~4.4 TFLOPs [RECALLED]) at 720p ≈ 0.44 × 1080p px vs a ~10 TFLOPs console [RECALLED]: 4 ms × 2.3 × 0.44 ≈ 4.1 ms for console-equivalent quality [ESTIMATE]. | Lower internal resolution, temporal reuse, half-rate GI. Shipping AAA titles with a GTX 1060 minimum use largely precomputed lighting (Elden Ring's minimum spec is a GTX 1060 3 GB [RECALLED]). | 04's 3.6 ms LOW estimate is consistent with Lumen-High scaling, but "Elden-Ring-class *and* fully dynamic on a GTX 1060" exceeds what shipping AAA does. Accept a lower-quality GI on LOW, defined by GX-3/5 thresholds per tier, not one bar. |
| **Conservation vs frame stability** | Integer ledgers are O(1) per edit (03). The structural solve takes **seconds** of single-core time per building [TEAM-03]. | Asynchronous, time-sliced, fixed-latency results ("creaking"); impulse solvers dissipate energy. | Separate *latency* criteria (DE-5) from *frame-time* criteria (DE-1). Energy: "no spurious gain" (PH-2), not exact conservation. |
| **Determinism vs multithreaded / GPU physics** | WGSL permits reassociation, fusion, 2.5-ULP division [READ]. Lavapipe vs CPU: 18% of pixels differ bitwise; atomic-append order changes per run [MEASURED]. Jolt cross-platform determinism costs ≈ 8% [READ]. | CPU-authoritative integer/strict-f32 simulation, ordered combine; GPU cosmetic only (03, 06). | Sound. Costs CPU budget. DT-1…4 enforce it; DT-4 forbids any GPU→simulation path. |
| **Extreme destruction vs consistent frame rate** | Reference: 700 k voxels detached synchronously → 25–28 ms frame on M4; field cut → ~2 fps (≈ 500 ms frames) on an RTX 4070 [READ]. | Budgeted queues: work per frame is capped and excess becomes latency (02 N2, 03 overload order). | Achievable *by construction* only if every path is metered (N1, DE-2). The risk is an unmetered path such as connectivity BFS on huge islands or allocator growth. |
| **Low-end support vs microscopic detail and 120 Hz** | §4.3: MID@120 and HIGH@120 do not fit the current lighting plans. | Presets per refresh rate. | Make 120 Hz a preset with explicit quality cuts. |
| **Near-instant loading vs procedural generation** | LOW LOD0 ±24 m ≈ 1810 m² ÷ 318–347 m²/s/core ≈ 5.2–5.7 core-s ≈ 1.3–1.4 s on 4 cores without cache [ESTIMATE from TEAM-05]. | Cache, coarse-first, deferred hidden bricks (05 N1). | ST-3 "≤ 3 s uncached" is feasible. "≤ 1 s" needs the cache or a ~1.5× faster generator. |
| **Fast compiles vs from-scratch subsystems** | wgpu alone: 41–60 s clean release (B-0001) [TEAM-02]; 25 small crates: leaf rebuild 0.46–0.56 s [TEAM-06]. | Crate splitting, opt-level 1, lld. | Feasible. EN-1/2 gate it. |
| **Fast iteration vs perf validation** | Valgrind ≈ 9–17× slowdown [MEASURED]. | Gate on short kernels; nightly long replays. | ~2 min icount gate per PR [ESTIMATE]; full replays nightly. |

---

## 5. Novel combinations and original ideas

- **N1. Work-meter budgets ("frame stability by construction").** *Novel as a test methodology;
  risk medium.*
  - Every subsystem exposes `WorkMeter { unit, used, cap }` per frame or tick. Examples: upload
    bytes, voxels edited, bricks relabelled, BCG nodes visited, solver iterations, rays
    dispatched, fragments simulated.
  - Caps come from §4.3 via calibrated unit costs.
  - CI replays DS1–DS6 and N7's adversarial cases on CPU, and asserts that no meter exceeds its
    cap and that queues drain within K frames. This is deterministic and runs here.
  - Real hardware then only re-measures ns per unit.
  - Risk: unit cost is not constant (cache effects, divergence). This is mitigated by B-CAL-1,
    which fits unit costs per tier and checks linearity.
- **N2. Counter-calibrated GPU cost model for GPU-less CI.** *Novel combination; risk medium–high.*
  - Lavapipe records deterministic per-pass counters: invocations, traversal steps, bricks
    fetched, and the number of distinct 128-byte lines per 32-lane tile, computed by the CPU
    reference so that it reflects real warp width rather than lavapipe's 8.
  - Real-hardware runs fit t_pass ≈ Σᵢ aᵢ·counterᵢ + b per GPU (NNLS).
  - Every commit then gets *predicted* tier milliseconds, used to flag regressions. Acceptance
    never relies on it.
  - Risk: a prediction error above 20% makes it useless. B-CAL-2 measures the error.
- **N3. Paired-replay A/B.** *Combination of tango-style pairing and deterministic replay; risk
  low.*
  - Two builds replay identical tick streams, so frame k shows the same content in both. The
    test statistic is the per-frame paired difference, which removes content variance.
  - Runs are interleaved ABAB (the reference's "three alternated runs" [READ], made systematic).
  - Expected variance reduction: large, because content dominates frame-time variance. This is
    unmeasured; B-STAT-2 quantifies it.
- **N4. Schedule fuzzing for determinism.** *Combination; risk low.*
  - In test builds, the job system randomises steal order, worker count and item-claim order from
    a fuzz seed. Replays must still hash identically.
  - On the GPU side, every lavapipe test runs at LP_NUM_THREADS = 4, twice. This catches
    order-dependent compaction, which I measured changes per run.
- **N5. Hitch flight recorder with counter attribution.** *Combination; risk low.*
  - A ring of 600 `FrameRecord`s: pass timings plus all work meters.
  - On a hitch, dump JSON and rank the meters by z-score against their rolling median, so the
    culprit is named automatically. This extends the reference's "slowest moments" and
    `VX_HITCH` [READ].
- **N6. Noise-calibrated gates.** *Adopted from rustc-perf; risk low.*
  - Nightly A/A runs of an unchanged commit build a per-benchmark history of relative changes.
  - A change is significant above the fence Q3 + 1.5·IQR [READ rustc-perf], with a floor of
    0.5% for Ir and 3% for ALU wall time.
- **N7. Adversarial destruction search.** *Novel; risk medium.*
  - A seeded search (random restarts plus greedy mutation) over blast position, radius, material
    and timing, on CPU, maximising max_frame(Σ meter/cap).
  - It finds the worst case before players do. The best cases found become permanent DS
    replays.
  - Cost: each evaluation is a short replay at about 10–100× real time headless [ESTIMATE].
- **N8. Two-tier golden policy.** *Combination; risk low.*
  - Integer buffers are exact against the CPU reference.
  - Float images get an exact hash against a golden from the pinned Mesa version. On Mesa or
    driver change, or cross-vendor, FLIP thresholds apply, then the golden is re-blessed with the
    diff report attached.

  The exact-hash tier is justified by §4.1(d).

---

## 6. Recommended design

### 6.1 Crates and responsibilities

- **`vx-bench`** (zero dependencies), with four modes:
  - **`wall`:** warm-up ≥ 1 s and ≥ 10 iterations. Samples are batched to ≥ 1 ms. N ≥ 30 samples
    per invocation, P ≥ 5 process invocations, interleaved ABAB for A/B.
  - **`icount`:** re-executes itself under `valgrind --tool=cachegrind --cache-sim=yes
    --LL=33554432,16,64` (also 8 and 96 MiB variants) on an `x86-64-v3` build, and parses
    `cachegrind.out` (a trivial text format).
  - **`frames`:** consumes `FrameRecord` streams from the engine or from PresentMon CSV.
  - **`alloc`:** a `#[global_allocator]` wrapper with per-tag atomic counters (tags come from a
    thread-local scope guard).
- **`vx-perf`** (engine side, in `vx-core`'s orbit): the `WorkMeter` registry, the `FrameRecord`
  ring, the hitch dumper and GPU timestamp plumbing. It feeds report 02's `FrameStats` JSON.
- **`tools/perf-gate`:** compares JSONL histories and prints a machine-readable verdict.

### 6.2 Data formats

```rust
// One line of docs/benchmarks/results/<id>.jsonl
struct BenchResult {
    schema: &'static str,          // "vx-bench/1"
    id: String, kind: Kind,        // wall | icount | frames | alloc | gpu
    git: Git { commit: String, dirty: bool },
    date_utc: String, command: String,
    machine: Machine { cpu: String, cores: u32, flags: Vec<String>, ram_gb: f32, kernel: String,
                       virt: String, clocksource: String, gpu: Option<GpuInfo> /* name, driver, api, clocks */ },
    toolchain: Toolchain { rustc: String, profile: String, target_cpu: String, lto: bool },
    env: Env { load_start: [f32; 3], load_end: [f32; 3], steal_ticks: u64, pinned_cpu: Option<u32>,
               sched: String, lp_num_threads: Option<u32> },
    params: Json, summary: Summary /* n, median, ci95, mad, min, max, per-invocation medians */,
    counters: BTreeMap<String, u64>,  // Ir, D1mr, LLmr, bytes, meters…
}
struct FrameRecord { frame: u64, tick: u64, t_present_ns: u64, cpu_main_ns: u32,
    cpu_jobs_ns: [u32; N_SUBSYS], gpu_pass_ns: [u32; N_PASS], gpu_frame_ns: u32,
    meters: [u32; N_METERS], queue_len: [u32; N_QUEUES], vram_bytes: [u64; N_POOLS], ram_tagged: [u64; N_TAGS] }
```

`BTreeMap` is used so that the JSON field order is deterministic. Each result file sits next to
its command, as AGENTS.md rule 1 requires.

### 6.3 Statistics

- **Point estimate:** median of per-invocation medians.
- **Interval:** hierarchical percentile bootstrap. Resample invocations, then samples within each
  invocation, B = 2000, with a fixed-seed splitmix RNG so that reports are reproducible.
- **A/B:** the CI of the ratio of medians. Flag the change if the CI excludes 1 *and* the change
  exceeds the N6 fence.
- **Frames:** distribution-free order-statistic CIs (§3.3). If n is below the minimum for a
  quantile, print "insufficient n" instead of a value. Hitch rates carry a Clopper–Pearson upper
  bound.
- **Always print min and max.** Never print a mean without a dispersion.

### 6.4 Protocol on this VM

1. Record load and `/proc/stat` steal before and after each run. Discard runs that start with a
   1-minute load average > 1.5.
2. Pin single-thread runs with `taskset`. Use `chrt` only for runs under 1 s.
3. Gate on `icount`. Use `wall` only for ALU-bound kernels with effects ≥ 2%. Never gate on
   memory-bound wall time.
4. Use lavapipe for correctness, counters and hashes only. Record `driverInfo` and the Mesa
   version, and pin the CI image.

### 6.5 Protocol on real hardware (future)

1. **Machines.** Per-tier machines at minimum: GTX 1060 6 GB, RX 580 8 GB, a recent AMD or Intel
   iGPU, RTX 3060 12 GB, RTX 4060 8 GB, and RTX 4090 or 5090. Windows 11 and Linux. Drivers
   pinned and recorded.
2. **Runs.** 120 s heat soak, then SC/DS/ST replays R = 5 times, with builds interleaved.
3. **Capture.** PresentMon CSV plus engine `FrameRecord`s plus per-pass timestamps.
   `VK_EXT_memory_budget` is sampled every second.
4. **Clocks.** Acceptance runs at default clocks. Kernel A/B runs with locked clocks
   (`nvidia-smi -lgc/-lmc`, or the AMD and Intel equivalents).
5. **Calibration.** Every run also fits N2's cost model and N1's unit costs.

---

## 7. Proposed benchmark experiments

### 7.1 Already run (throwaway; in `/tmp/claude-0/s/285910156668/scratchpad/proto-bench/`)

Machine as in the header; 2026-12-15.

- **Noise study:**
  - `cd noise && cargo build --release`, then `./target/release/noise all 300` ×3;
  - `taskset -c {1,3} ./target/release/noise {alu,mem} 300`;
  - `chrt -f 10 [taskset -c 3] ./target/release/noise {alu,mem,par} 300`.
- **Valgrind:**
  - `valgrind --tool=cachegrind --cache-sim=no ./target/release/noise alu_once`;
  - `… --cache-sim=yes [--LL=33554432,16,64] … mem_once`;
  - `cd ../avx512 && cargo build --release && valgrind ./target/release/avx512`;
  - `RUSTFLAGS="-C target-cpu=native" cargo build --release --target-dir target-native && valgrind ./target-native/release/avx512`;
  - slowdown: `./target/release/noise alu_once 200000000` native vs under cachegrind.
- **Frame loop:** `cd frameloop && ./target/release/frameloop 2000` and `taskset -c 2 …`.
- **Lavapipe:** `cd lvpdet && cargo build --release`, then `LP_NUM_THREADS=$t ./target/release/lvpdet`
  for t in 1 2 4 1 2 4 4 4.
- **Dependency cost:** `cd depcost && ./run.sh` (results in `results.txt`).
- **Tools inventory:** `command -v …`, `valgrind --version`, `ls /sys/bus/event_source/devices`,
  `vulkaninfo [--summary]`.

These must be ported into `benches/` before any figure is cited in `docs/benchmarks/`.

### 7.2 Proposed (priority order)

| # | ID | Question | Method | Runnable here |
|---|---|---|---|---|
| 1 | B-STAT-1 | What are this VM's noise floors, and therefore the gate thresholds? | `vx-bench` A/A: 20 nightly runs of 30 kernels (ALU, memory, parallel, alloc). Per-kernel IQR fences for Ir, misses and wall. Includes report 06's B-ARCH-11. | cpu |
| 2 | B1 (02) + B-CAL-1/2 | Do traversal and lighting fit §4.3 on each tier, and does N2's cost model predict within 20%? | Tier machines (§6.5). SC1–5 at the tier resolutions. Per-pass timestamps plus lavapipe counters. NNLS fit; leave-one-scene-out error. | needs-real-gpu |
| 3 | B-DEST-1 (extends 02's B6 and 03's B-FRAME-1) | Do work caps hold under DS1–DS6 and N7-found worst cases? | Headless replays with meters asserted. Max of Σ meter/cap per frame. Queue-drain frames. Ledger diff. | cpu |
| 4 | B-GOLD-1 (extends 06's B-ARCH-9) | Golden stability and defect sensitivity on lavapipe | 20 scenes × LP_NUM_THREADS {1, 4} × 3 runs. Hash identity per pass. Inject defects (1-voxel hole, missing shadow, tone shift) to calibrate FLIP τ: 0 false positives, ≥ 95% detection. | lavapipe-correctness-only |
| 5 | B-DET-1 | Is simulation bit-identical under DT-1…DT-3? | Replay corpus × {1, 2, 4, 8} workers × debug/release × AVX2/AVX-512 dispatch × 10 runs; rewind-restep; N4 fuzz seeds. | cpu |
| 6 | B-STR-1 | Does generation close 05's 5–9× gap? | ST1/ST2 replays; LOD0 radius vs target; core-ms per frame. Cache cold and warm. | cpu |
| 7 | B-MEM-1 | Do RAM/VRAM pools meet §4.4 along replays, with no leaks? | Tagged allocator plus pool counters; 30-min soak (ME-4); DHAT for allocation sites. | cpu (VRAM pool accounting); needs-real-gpu (driver overhead via memory budget) |
| 8 | B-STAT-2 | How much does N3 paired replay shrink CIs versus unpaired runs? | The same two builds measured paired and unpaired; frames needed to detect a 2% GPU change. | needs-real-gpu (CPU-side proxy here) |
| 9 | B-COMP-1 | Do EN-1…3 hold as the workspace grows? | Weekly: clean dev/release with `--timings`, scripted leaf and core edits, 3 samples on an idle VM. | cpu |
| 10 | B-HITCH-1 | Does N5 name the right culprit? | Inject known stalls (synchronous I/O, a big upload, a BFS) into replays. Check the top-ranked meter. | cpu |
| 11 | B-PAR-1 | Parallel efficiency with stolen cores (PF-6) | The job benchmark with 0/1/2 competing spinner processes at 3/4 workers. | cpu |
| 12 | B-TAIL-1 | Real frame-time tails and pacing (PF-1/2, DE-1) | ≥ 18 k pooled frames per scene per tier; PresentMon. | needs-real-gpu |

---

## 8. Risks and open questions

1. **No GPU (largest risk).** Every GPU number in reports 02 and 04 is a scaled estimate, plausibly
   off by ±2×. The design rests on LOW feasibility. Real tier hardware, or trusted community runs
   with the §6.5 protocol, is needed before the traversal and lighting ADRs are accepted.
2. **Wall-time noise here.**
   - Memory-bound kernels cannot be judged on this VM: 1.70× between processes.
   - Parallel kernels are hostage to other tenants: 2.2–2.4× straggler.
   - Agents must not "optimise" against wall-time noise. Rule 3 plus Ir gates are the defence.
3. **Valgrind blind spots.**
   - No AVX-512, so the AVX-512 paths run only on wall time.
   - Cachegrind models no prefetchers and no MLP, so it can reward layouts that are not faster.
     Confirm on real hardware before accepting a memory-layout change.
4. **Lavapipe limits.**
   - Subgroup size is fixed at 8.
   - Timings are meaningless.
   - Exact-hash goldens break on every Mesa upgrade, which needs a deliberate re-bless step.
5. **Mis-specified criteria.** Ratio-to-median criteria (02) and "1% low" definitions differ
   across sources. Adopt §2.1 as the single definition.
6. **Budget conflicts to resolve:**
   - MID 1440p/60 reserve 0.6 ms;
   - HIGH @120 lighting;
   - streaming CPU gap 5–9×;
   - 03's L2/L3 solve latency of seconds.
7. **Open questions for the project owner:**
   - Which refresh rates are first-class per tier?
   - Is cross-platform determinism (multiplayer lockstep) required (DT-5)?
   - What GI quality gap between LOW and HIGH is acceptable (GX-3 per-tier τ)?
   - Is 1 cm a shipping target or HIGH-only?
   - Which energy tolerance (PH-2) satisfies "within stated numerical tolerances"?
   - Who supplies the real-hardware runs?

---

## 9. References

Team reports (this repo; READ): `docs/research/01-voxel-representation.md`,
`02-rendering-gpu.md`, `03-physics-destruction.md`, `04-lighting-materials.md`,
`05-streaming-memory.md`, `06-engine-architecture-tooling.md`,
`docs/benchmarks/0001-dependency-compile-time.md`.

Reference engine and video:

- https://github.com/yoshie3000/voxel-engine (READ, local read-only clone): `README.md`,
  `src/app/Benchmark.h`, `src/render/Renderer.cpp` (timer queries), `src/main.cpp` (frame loop
  timing), `src/world/WorldStream.h`, `docs/GOTHIC.md`, `docs/PAINTED.md`,
  `wiki/index.html` ("Performance on the Mac").
- https://www.youtube.com/watch?v=UZ0Gs95shx0 — description, chapters and PC specification (READ
  from the page HTML; the video itself was not watched).

Methodology:

- Kalibera & Jones, "Rigorous benchmarking in reasonable time", ISMM 2013,
  https://doi.org/10.1145/2464157.2464160 (abstract READ via api.semanticscholar.org).
- Kalibera & Jones, "Quantifying Performance Changes with Effect Size Confidence Intervals",
  https://arxiv.org/abs/2007.10899 (SNIPPET).
- Mytkowicz, Diwan, Hauswirth, Sweeney, "Producing wrong data without doing anything obviously
  wrong!", ASPLOS 2009, https://doi.org/10.1145/1508244.1508275 (metadata READ; content SNIPPET
  via https://cs.cornell.edu/courses/cs6120/2019fa/blog/measurement).
- Curtsinger & Berger, "STABILIZER", ASPLOS 2013, https://doi.org/10.1145/2451116.2451141
  (metadata only).
- Chen & Revels, "Robust benchmarking in noisy environments", https://arxiv.org/abs/1608.04295
  (RECALLED; the fetch was rate-limited).
- rustc-perf, https://github.com/rust-lang/rustc-perf — `docs/comparison-analysis.md` and
  `docs/glossary.md` (READ).
- gungraun (ex iai-callgrind), https://github.com/gungraun/gungraun (README READ).
- criterion.rs https://github.com/bheisler/criterion.rs, divan https://github.com/nvzqz/divan,
  tango https://github.com/bazhenov/tango, brunch https://crates.io/crates/brunch (RECALLED;
  versions and dependency costs MEASURED).
- Valgrind AVX-512 tracking bug, https://bugs.kde.org/show_bug.cgi?id=383010 (SNIPPET; behaviour
  MEASURED).
- Linux `Documentation/scheduler/sched-rt-group.rst`,
  https://github.com/torvalds/linux/blob/master/Documentation/scheduler/sched-rt-group.rst
  (READ).
- PresentMon console metrics,
  https://github.com/GameTechDev/PresentMon/blob/main/README-ConsoleApplication.md (READ).
- "1% low" definitions:
  https://rog.asus.com/articles/guides/what-are-1-lows-how-to-monitor-and-fix-stutters-in-your-pc-games/
  and https://developer.android.com/games/optimize/framerate (SNIPPET).

Graphics:

- NVIDIA FLIP, https://github.com/NVlabs/flip (README READ) and
  https://research.nvidia.com/publication/2020-07_FLIP (RECALLED).
- WGSL spec, floating-point accuracy, reassociation and fusion,
  https://github.com/gpuweb/gpuweb/blob/main/wgsl/index.bs (READ).
- NVIDIA, "Advanced API Performance: SetStablePowerState",
  https://developer.nvidia.com/blog/advanced-api-performance-setstablepowerstate (SNIPPET).
- Nsight clock locking, https://forums.developer.nvidia.com/t/nsight-compute-clock-speed-during-profiling/208646
  (SNIPPET).
- Epic, Lumen performance guide,
  https://dev.epicgames.com/documentation/en-us/unreal-engine/lumen-performance-guide-for-unreal-engine
  (SNIPPET: 4 ms / 8 ms budgets at 1080p).
- Epic, Lumen in Fortnite Chapter 4,
  https://www.unrealengine.com/en-US/tech-blog/lumen-brings-real-time-global-illumination-to-fortnite-battle-royale-chapter-4
  (SNIPPET).
- Vulkan timestamp queries, `VK_EXT_calibrated_timestamps`, `VK_EXT_memory_budget`,
  `VK_KHR_shader_clock` (API RECALLED; lavapipe support MEASURED with vulkaninfo).

Physics and determinism:

- Jolt Physics, `Docs/Architecture.md` (deterministic simulation, cross-platform ≈ 8%),
  https://github.com/jrouwe/JoltPhysics/blob/master/Docs/Architecture.md (READ).

Hardware context:

- Steam Hardware Survey coverage,
  https://www.tomshardware.com/pc-components/16gb-gpus-and-8-core-cpus-officially-become-the-most-popular-configs-on-steam-latest-hardware-survey-shows-modern-gamings-growing-hunger-for-more-resources
  and https://wccftech.com/steam-records-a-big-jump-in-8-gb-and-12-gb-gpu-share/ (SNIPPET).
- GPU specifications (GTX 1060: 1280 lanes, 192 GB/s, ~4.4 TFLOPs, 1.5 MB L2; RTX 3090 Ti:
  1008 GB/s, 6 MB L2; RTX 4090: 72 MB L2) and Elden Ring minimum requirements: RECALLED.

Statistics (RECALLED): Efron's bootstrap; order-statistic quantile confidence intervals;
Clopper–Pearson intervals and the rule of three
(https://en.wikipedia.org/wiki/Rule_of_three_(statistics)).
