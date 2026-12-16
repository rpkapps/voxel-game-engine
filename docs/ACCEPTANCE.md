# ACCEPTANCE.md: measurable acceptance criteria

- **Status:** adopted with [ADR 0001](adr/0001-adopt-research-synthesis-and-adr-process.md) (2026-12-15).
  Changing a threshold needs an ADR (AGENTS.md rule 5).
- **Basis:** report 07 §2.2, amended by the critiques (c-eng, c-skep, c-gpu, c-dest, c-aud), by
  `docs/research/SYNTHESIS.md` (SYN) §2–§6, by lead rulings R1–R5 (ADR 0001), and by the lead's
  rulings L1–L30 on the open items ([ADR 0019](adr/0019-lead-rulings-on-open-items.md)) and
  L31–L41 ([ADR 0022](adr/0022-lead-rulings-round-2.md)), and by the epoch contract
  ([ADR 0021](adr/0021-presentation-epoch-record-and-retention.md): DE-3, DE-6, DT-6, AU-6).
  The architecture these criteria test is in [ARCHITECTURE.md](ARCHITECTURE.md).
- **Nothing here has been measured on the engine.** `docs/benchmarks/` holds one record, B-0001
  (clean build times of four candidate crates built in isolation). It is not a workspace measurement.
  Every Status cell therefore reads **not yet measured**.
- **Numbers.** Every number comes from the corpus, with its evidence tag and source. A threshold with
  no tag is [ALLOC], a pre-registered target and not a prediction, from the cited source (SYN §3.2).
  Tags follow SYN "How to read the evidence tags":

  | Tag | Meaning |
  |---|---|
  | [MEAS rNN] / [MEAS c-xxx] | measured by report NN or critique xxx |
  | [EST rNN] / [EST c-xxx] | estimate made in that report or critique |
  | [ESTIMATE] | estimate derived in SYN, shown inline there |
  | [ALLOC] | budget allocation: the number a benchmark is judged against |
  | [READ] / [RECALLED] | read from an external source / from memory, not checked |
  | [ASSUMPTION] | assumption stated by the source, to be calibrated |
  | [DERIVED ADR NNNN] | arithmetic done in that ADR from tagged inputs |

- **TODO** marks a value that no source fixes yet. Each one names the ADR or benchmark that must
  fix it.

---

## 1. Definitions

### 1.1 Display period and frame metrics (07 §2.1)

| Term | Definition |
|---|---|
| **T** | Display period: 16.67 ms at 60 Hz, 8.33 ms at 120 Hz. |
| Frame time | Present-to-present (PresentMon `MsBetweenPresents`, vsync off for budget runs), plus the GPU frame (first-to-last timestamp), plus the main-thread CPU frame. |
| Hitch | A frame > 1.5 T. |
| Visible stall | A frame > 3 T. |
| Tail statistics | p99.9 needs ≥ 18,000 frames, so frames from ≥ 5 replays are pooled. Short destruction windows report max and hitch counts per run over R ≥ 5 runs. Rare events use the rule of three: 0 hitches in n frames gives a 95% upper bound of 3/n (07 §3.3). |

### 1.2 Tiers

| Tier | Hardware (SYN header; 07 §2.1) | Output (07 §2.1) | Reference card for M8 runs (SYN §3.3) |
|---|---|---|---|
| **LOW** | GTX 1060 6 GB / RX 580 8 GB / a recent iGPU; 4–6 GB VRAM; 8–16 GB RAM; 4–6 cores | 1080p60 from 720p internal + TAAU | GTX 1060 or RX 580 |
| **MID** | RTX 3060 12 GB / RTX 4060 8 GB; 8–12 GB VRAM; 6–8 cores; 16 GB | 1440p60 from 1080p internal, plus a 120 Hz performance preset | RTX 3060 |
| **HIGH** | RTX 4090/5090; 24–32 GB VRAM; ≥ 16 cores; 32 GB | 4K60 at full quality; 1440p→4K at 120 Hz performance preset (HIGH-120) | RTX 4090 |

- 07 calls MID "the realistic primary target".
- c-skep M6 proposed splitting LOW into LOW-dGPU and LOW-iGPU. SYN did not adopt the split.
  Deferred to M8 by ADR 0019 L27: no integrated-GPU data can be measured here (§7 item 11).
- Refresh rates are as in this table: 60 Hz everywhere, 120 Hz presets on MID and HIGH (lead
  default, ADR 0019 L29; the owner may override it).

### 1.3 Tier independence of simulation (ruling R1, D2, c-eng E1)

- Simulation outcome never depends on tier, machine load, camera or wall clock. Tiers change
  presentation parameters only.
- Every budget that changes simulation results lives in the `SimProfile`, which is fixed per game or
  world and recorded in saves and replays. The default is one profile for all tiers, sized for LOW
  (c-eng E1). Its values are set by ADR 0019 L5: window a 96 m square (±48 m, ADR 0020 §12),
  active-body cap 450, L2 quota 1.6 LOW core-ms per tick, fire 15 Hz; the edit budget is **TODO**
  (B-EDIT-SLICE). Quotas are work units, never time. A game may record a larger profile; the
  machine never selects it.
- Simulation criteria (DE-5, PH-*, DT-*) therefore have **one threshold for all tiers**, written
  as "all".
- Per-tier figures for simulation quantities in the reports (L2 quotas, body budgets, simulation
  windows) are read as tier *capacity*, not as simulation parameters (ADR 0001).

### 1.4 Voxel counts (07 §2.1)

| Symbol | Meaning |
|---|---|
| (L) | Logically addressable cells |
| (G) | Non-empty full-resolution voxels in the persistent world |
| (R) | Full-resolution voxels resident in VRAM |
| (V) | Full-resolution voxels visible per frame |

The voxel size is 2.5 cm (D11).

### 1.5 Evidence classes and where a criterion is verifiable

| Code | Meaning (07, D8) |
|---|---|
| Ev **a** | Deterministic counters: instruction counts (single worker, inline, LL pinned), work meters, bytes, steps, hashes |
| Ev **b** | Relative CPU wall time on an idle VM; valid for ALU-bound work only (memory-bound medians varied 1.70× between processes [MEAS r07 §4.1]) |
| Ev **c** | Real GPU or real PC timing |
| Where **c** | CPU in this container |
| Where **l** | lavapipe in this container: correctness and quality only, never time |
| Where **g** | Real GPU or PC (milestone M8) |
| Where **h** | Humans or the owner (listening panel, recordings, legal review) |
| Here **Y** | Agents in this container can run the gate and decide pass or fail |
| Here **P** | Agents here can run a proxy or part of it: counters or the VM half. The final verdict needs CAL-1 factors, real hardware, or both |
| Here **N** | Needs real hardware or humans |

### 1.6 LOW units and CAL-1 (D8, c-skep H1)

- **"Core-ms" is a time on one core of the tier's reference CPU.** Measurements on this VM (4 vCPU
  Xeon 2.30 GHz with AVX-512 [B-0001 machine record]; 504 MiB of L3 against 9–16 MB on a LOW CPU
  [RECALLED c-skep H1]) do not transfer directly.
- **CAL-1:** a 5–8 kernel suite (popcount-heavy, pointer-chasing, streaming, branchy scalar, f32 SIMD).
  It runs on this VM and on one LOW and one MID PC, and publishes a per-tier conversion factor
  with a range. A time multiplied by the LOW factor is in **LOW units**.
- **Rule (SYN §3.2 CAL-1; c-skep H1):** until the factors are published, every core-ms threshold
  below is **unvalidated** and cannot pass or fail. Such rows are marked "unvalidated (CAL-1)". The
  VM half of CAL-1 is an M0 exit gate; the hardware half is in M8.
- **Units (ADR 0019 L7):** `SimProfile` quotas are work units, sized in LOW core-ms. A per-tier
  budget column (PF-4, the frame budgets) is in that tier's reference-CPU core-ms and is converted
  with that tier's CAL-1 factor. SYN §5.3's "in LOW units" is read this way.
- **Cachegrind:** memory-bound kernels run with LL pinned (D8, SYN M0 gate 4). The pins and their
  geometries (ADR 0019 L18):

  | Pin | Option |
  |---|---|
  | LOW, 9 MiB | `--LL=9437184,9,64` |
  | 16 MiB | `--LL=16777216,16,64` |
  | 32 MiB (CI default) | `--LL=33554432,16,64` |

  Cachegrind 3.22 rejects 9 MiB at 16-way and 12-way (ADR 0004). The 9-way pin keeps a 9 MiB
  part's capacity at lower associativity, so it may over-count conflict misses slightly.

### 1.7 Build target (ruling R2)

- Benchmark and CI baseline: `x86-64-v3` (AVX2 + BMI2 + FMA available to the compiler).
- Simulation code must not rely on FMA contraction.
- AVX-512 builds are an equivalence-tested variant (DT-1).
- Valgrind gates run on `x86-64-v3` builds: valgrind 3.22 cannot decode AVX-512 [MEAS r07].
- `.cargo/config.toml` sets `-C target-cpu=x86-64-v3` for `x86_64-unknown-linux-gnu`
  (ADR 0019 L20).

### 1.8 Simulation tick and capacity

- The simulation tick is a fixed 60 Hz, i.e. 16.67 ms (D2). Rendering may run at 120 Hz by
  interpolating epochs.
- CPU capacity (ADR 0019 L6; §7 item 1):
  - The thread plan is 06 §6.3: one main/sim thread, W = cores − 2 workers, one low-priority
    background queue and one real-time audio thread. B-TICK's W = 2 on LOW is this formula on
    4 cores.
  - The main/sim thread executes tick jobs alongside the workers (`vx-jobs`: the submitting
    thread helps execute its batch until it completes).
  - Tick capacity is C = (W + 1) × 16.67 ms × u = (cores − 1) × 16.67 ms × u: 37.5 / 87.5 /
    187.5 core-ms with 4 / 8 / 16 cores and u = 0.75 [ESTIMATE SYN §5.3]. u stays 0.75 until
    B-PAR-1 measures it.
  - The audio real-time thread is outside C (ADR 0019 L10). Audio's worker jobs are inside C
    (ADR 0022 L32).

---

## 2. Canonical workloads (SYN §3.1)

All workloads are deterministic: a seed plus an input stream, in 06's replay format. Sizes are SYN
definitions except where a report is cited.

| Id | Content | Size |
|---|---|---|
| W-TG | Terrain, grass and scattered rubble (the c-dest world) | 4096 × 512 × 4096 voxels = 102.4 × 12.8 × 102.4 m |
| W-TG-L | The same generator at horizon scale (c-skep L3) | 16384 × 1024 × 16384 voxels = 409.6 × 25.6 × 409.6 m |
| W-CITY | 8 × 8 grid of report 03's test building on terrain; each building is 12.49 M voxels in 27,648 bricks | 256 × 256 m; ≈ 0.80 G (G) voxels [ESTIMATE: 64 × 12.49 M] |
| W-RUB | W-TG plus a 10 m-radius, 3 m-tall pile, plus the debris after DS4 | as W-TG |
| W-LIT | Literature scenes for B-REP-LIT: Sponza-class interiors voxelised at 2.5 cm | per scene |
| SC1–SC5 | 07's camera paths: forest/grass, dense city, cave/interior, rubble field, water and fire | 60 s each |
| DS1–DS6 | 07's destruction scenarios: DS1 blast r = 2 m; DS2 20 m tree; DS3 50 × 50 m field cut; DS4 collapse of 03's building; DS5 10 blasts/s at r = 1 m for 60 s; DS6 artillery at 500 m | per 07 §2.1 |
| DS7 | Dam breach: a 100 × 100 m lake released, 10⁶ active columns (c-skep) | 60 s |
| DS8 | Forest fire front over 1 km² of fuel (c-skep) | 120 s |
| DS9 | Sand avalanche, 10⁴–10⁵ active 10 cm cells (c-skep) | 30 s |
| DS10 | Fire through a timber district plus a granular slope failure (c-dest's "DS7", renumbered) | 60 s |
| ST1–ST4 | 07's streaming runs: sprint at 10 m/s, vehicle at 40 m/s, cold fast travel, flight | per 07 |

Other fixtures named by gates:

- **03's building:** 12.49 M voxels, 27,648 bricks, ≈ 27.6 k BCG nodes [MEAS r03].
- **B-FRAME-1:** 03's scripted demolition of a 10-building block.

---

## 3. Goals (AGENTS.md §1)

Goal ids used in the criteria tables. Priority where goals conflict: Performance > Destruction > everything else.

| Id | Goal | Id | Goal |
|---|---|---|---|
| G-P1 | industry-leading runtime performance | G-D1 | everything destructible |
| G-P2 | efficient microscopic (cm-scale) voxels | G-D2 | physics-driven, not scripted, destruction |
| G-P3 | massive worlds, billions of logical voxels | G-D3 | structural integrity and progressive collapse |
| G-P4 | consistent frame rates during extreme destruction | G-D4 | material-specific fracture and deformation |
| G-P5 | minimal RAM/VRAM | G-D5 | persistent rubble |
| G-P6 | good on low-end, fully exploits high-end | G-D6 | water, fire, smoke, granular materials |
| G-P7 | near-instant loading, seamless streaming | G-D7 | mass/energy conservation within stated tolerances |
| G-P8 | primary target: modern gaming PCs | G-D8 | additive construction and rebuilding |
| G-G1 | Elden-Ring-class lighting and atmosphere | G-A1 | no graphical editor required |
| G-G2 | voxel-native geometry | G-A2 | autonomous testing and performance optimization |
| G-G3 | no required authored textures or UVs | G-A3 | procedural models and materials |
| G-G4 | smooth (non-blocky) surfaces | G-A4 | complete machine-readable inspection |
| G-G5 | fully dynamic GI | G-A5 | live modification and hot reloading |
| G-G6 | realistic weather, clouds, volumetrics | G-A6 | no AI dependency at runtime |
| G-G7 | optional cinematic path tracing | G-E1 | Rust first |
| G-M1 | seamless open worlds | G-E2 | deterministic, reproducible simulation |
| G-M2 | animated voxel characters | G-E3 | minimal third-party dependencies |
| G-M3 | persistent evolving worlds | G-E4 | memory safety |
| G-M4 | NPC navigation through destroyed environments | G-E5 | fast compilation and iteration |
| G-M5 | physically simulated environmental audio (with rule 9) | G-E6 | major subsystems built from scratch |
| G-M6 | multiple genres | | |
| G-M7 | procedural worlds | | |

---

## 4. Criteria

Columns:

- **Ev** is the evidence class and **Where** is where the criterion can be checked (§1.5).
- **Here** marks whether agents in this container can verify it: Y / P / N.
- **Gate** is the benchmark or milestone gate that checks it (SYN §3.2–§3.3, §6).
- **Status** is "not yet measured" unless a record in `docs/benchmarks/` covers it.

"all" means one threshold for every tier.

### 4.1 Performance: frame time and CPU

| Id | Goal | Metric | LOW | MID | HIGH | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|---|---|
| PF-1 | G-P1, G-P6 | Steady frame time on SC1–SC5: p50 / p99 / p99.9 / max | ≤ 0.75T / T / 1.25T / 2T at 1080p60 | same at 1440p60; same on the 120 Hz preset | same at 4K60; same at 1440p→4K 120 Hz | c | g | N | PF-1..5 (M8): PresentMon + timestamps, ≥ 5 replays, ≥ 18k pooled frames | not yet measured |
| PF-2 | G-P1 | Frame pacing: p99 of \|Δ consecutive present interval\| | ≤ 2 ms | ≤ 2 ms (≤ 1 ms at 120 Hz) | ≤ 1 ms | c | g | N | PF-1..5 (M8) | not yet measured |
| PF-3 | G-P1, G-P6 | Main-thread CPU per frame, p99 (input, tick orchestration, interpolation, `EpochProducer::flush` (with any image it builds) and the render consumer's pulls, freezes and switches (ADR 0021 §6 rule 2, §7.4), submission only; SYN §5.3) | ≤ 4 ms | ≤ 4 ms (≤ 3 ms at 120 Hz) | ≤ 3 ms | a (Ir budget), c | c (Ir), g | P: Ir proxy here; ms unvalidated (CAL-1) | Ir budget in CI; PF-1..5 (M8) | not yet measured |
| PF-4 | G-P1, G-P6 | Worker core-ms per 16.67 ms tick, p99, per subsystem; supersedes 07's ≈ 24 / 50 / 107 totals. Rows: physics, structure, fields; audio worker jobs only (ADR 0022 L32); nav, anim, gameplay, inspection; streaming target. Audio row and sums [DERIVED ADR 0022] | 8; 4.0; 3.0; 8 (sum 23.0 of 37.5) | 16; 9.6; 5.5; 16 (sum 47.1 of 87.5) | 40; 27.8; 10.5; 32 (sum 110.3 of 187.5) | a, b | c | P: unvalidated (CAL-1) | B-TICK, B-DEST-1+, B-AUD-CPU | not yet measured |
| PF-5 | G-P1 | GPU time per pass against the [ALLOC] of ARCHITECTURE §8.1 (SYN §5.2) | ≤ alloc + 10% | same | same, incl. HIGH-120 | c | g | N | PF-1..5 (M8), timestamp queries | not yet measured |
| PF-6 | G-P6 | Parallel efficiency with one core stolen by a spinner | ≥ 0.7 of 3-worker ideal | — (none set) | ≥ 0.7× linear, 8→16 cores | b | c (LOW); g (HIGH) | P: LOW only (4 vCPU) | B-PAR-1 (07), 4-thread affinity mask, 1 core stolen (c-eng E9) | not yet measured |
| PF-7 | G-P2, G-P3 | Scale: (L) addressable; (R) resident at LOD0 window | (L) ≥ 10¹³; (R) ≥ 1·10⁹ | ≥ 10¹³; ≥ 2·10⁹ | ≥ 10¹³; ≥ 8·10⁹ | a | c | Y | `FrameStats` counters | not yet measured |
| PF-8 | G-P3, G-P5 | No O(world) memory: RSS(64 km² world) ÷ RSS(1 km² world), two seeds, same replay | ≤ 1.05 | ≤ 1.05 | ≤ 1.05 | a | c | Y | PF-8 replay pair | not yet measured |
| PF-9 | G-P4, G-P6 | LOW tick critical path (work/span) with W = 2: p99 span; `sim_stall_ms`; every sub-rate solver's per-tick peak ÷ average; DS1–DS10, SC1 | span ≤ 12 ms (LOW units); stall = 0; peak ≤ 1.25× | — | — | a, b | c | P: span from Ir here; unvalidated (CAL-1) | B-TICK (M4 gate 6); `sim_stall_ms` = 0 on DS1–DS9 (c-skep M3) | not yet measured |
| PF-10 | G-P6 | `vx_trace` ISA gate (RADV null device, polaris10 / navi10 / navi33) | no spills; ≥ 5 waves/SIMD on Polaris (≤ 48 VGPRs) | same compile | same compile | a | c | Y | B-ISA (CI from M3) | not yet measured (prototype kernel: 36 VGPRs, 7 waves [MEAS c-skep §2.1]) |
| PF-11 | G-P1, G-P6 | Primary trace P3, p99, SC1–SC5 incl. W-TG-L horizon views | ≤ 3.0 ms at 720p | ≤ 2.0 ms at 1080p | — (P3 alloc 1.0 ms, PF-5) | c | g | N | B1 (M8). On failure, 02 §8 item 1 fallbacks in order: lower internal resolution, larger κ, checkerboard tracing (N6), then a raster LOD path | not yet measured |
| PF-12 | G-G1, G-G5 | Total lighting + atmosphere + post per frame | ≤ 3.6 ms | ≤ 5.1 ms | ≤ 5.4 ms; HIGH-120 ≤ 3.0 ms | c | g | N | B-L6 (M8) [ALLOC r07] | not yet measured |

Notes:

- PF-1 and PF-2 are [ALLOC r07 §2.2].
- PF-3's values are [ALLOC r07], restated in SYN §5.3.
- PF-4's values are [ESTIMATE SYN §5.3], except the audio row and the sums (ADR 0022 L32):
  - audio is the worker share of c-aud §8.6 (excitation + propagation + async FEM): 23.9% /
    57.6% / 167% of a core × 16.67 ms = 4.0 / 9.6 / 27.8 [DERIVED ADR 0022 from EST c-aud §8.6].
    SYN §5.3 had c-aud's whole estimate, 0.65 / 1.35 / 3.1 cores = 10.8 / 22.5 / 51.7;
  - nav/anim/gameplay is 06 §4.4 rows summed;
  - streaming 8 / 16 / 32 is [ALLOC r06].
- PF-4 counts only audio's worker jobs inside C (ADR 0022 L32; ADR 0019 L6). Async FEM runs at
  idle priority, so counting it inside C is conservative. The real-time share (resonators +
  ensemble + render: 6.9 / 12.8 / 23.4 core-ms [DERIVED ADR 0022]) is outside C and is bounded
  by AU-2 on every tier, at most half of one core. ADR 0019 L10's "on LOW, audio fits on its
  real-time thread" is withdrawn. The sums are 23.0 / 47.1 / 110.3 against 37.5 / 87.5 / 187.5
  [DERIVED ADR 0022]. SYN §5.3 had 29.8 / 60.0 / 134.2. LOW's headroom of 14.5 core-ms is where
  the edit budget goes (ADR 0022 L39).
- **With the measured generator, LOW does not close.** Streaming demand is 35–39 core-ms on LOW
  (c-skep H2) and 72–77 on MID (r05: 4.3–4.6 cores). With PF-4's other rows the sums are then
  ≈ 50–54 against 37.5 (LOW) and ≈ 103–108 against 87.5 (MID) [DERIVED ADR 0022 L32]. SYN §5.3
  had ≈ 57–61 and ≈ 116–121 [ESTIMATE SYN §5.3], with all of audio inside C. O3 must close this
  (ARCHITECTURE §9).
- PF-9 is [ALLOC c-skep H2] and PF-10 is [ALLOC c-skep H4, D22]. PF-11 is [ALLOC c-skep H4, SYN §3.3].

### 4.2 Performance: memory

| Id | Goal | Metric | LOW | MID | HIGH | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|---|---|
| ME-1 | G-P5 | Total application VRAM; also ≤ 90% of `VK_EXT_memory_budget` | ≤ 2.0 GB | ≤ 4.0 GB | ≤ 14 GB | a (pool counters), c | c, g | P: pool counters here; driver overhead on hardware | B-MEM-1 (07); ME-1/ME-2 30 min soak (M8) | not yet measured |
| ME-2 | G-P5 | Peak RSS (VmHWM) | ≤ 3 GB | ≤ 6 GB | ≤ 12 GB | a | c | Y | B-MEM-1; ME-1/ME-2 soak | not yet measured |
| ME-3 | G-P2, G-P5 | Resident geometry + material: bytes per surface voxel; bytes per 2.5 cm column | ≤ 3.0 B; ≤ 16 B | same | same | a | c | Y | B-REP-1 / B-REP-LIT: within 1.5× of 01 Table A, or the VRAM budgets are re-derived | not yet measured |
| ME-4 | G-P5 | RSS slope after warm-up, 30 min of DS5 + ST1 | ≤ 1 MB/min | same | same | a | c | Y | B-MEM-1 | not yet measured |
| ME-5 | G-P1 | Heap allocations per steady-state frame on the main thread | 0 in hot loops; p99 ≤ 16 | same | same | a | c | Y | counting allocator | not yet measured |

Notes:

- ME-1 to ME-5 are [ALLOC r07 §2.2]; ME-1 and ME-2 are restated in SYN §5.4.
- ME-3 rests on 01's 1.1–2.9 B per surface voxel and 7–16 B per 2.5 cm column [MEAS r01].
- Per-pool allocations are in ARCHITECTURE §8.3. They are allocations, not criteria.

### 4.3 Performance: streaming and loading

| Id | Goal | Metric | LOW | MID | HIGH | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|---|---|
| ST-1 | G-P7, G-M1 | Frames with missing required coverage at ≤ 40 m/s | 0 | 0 | 0 | a | c | Y | coverage counter, ST1–ST4 | not yet measured |
| ST-2 | G-P7 | LOD0 radius maintained at ≤ 10 m/s | ≥ 90% of target | same | same | a | c | P: needs generator speed in LOW units (O3, CAL-1) | radius counter; B-STR-2 | not yet measured |
| ST-3 | G-P7 | Fast travel: first coarse frame; full LOD0 cached / uncached | ≤ 0.5 s; ≤ 1 s / ≤ 3 s | same | same | a, c | c, g | P | event timestamps; B-COLD-1 | not yet measured |
| ST-4 | G-P7 | Cold boot to first interactive frame, SATA SSD | ≤ 3 s | ≤ 3 s | ≤ 2 s | c | g | N | M8 | not yet measured |
| ST-5 | G-M3, G-D5 | Edit loss window after `kill -9`; then reload equality | ≤ 1 s; 100% ledger and state-hash equality over 100 kills at random ticks on DS4 and DS10 | same | same | a | c | Y | B-PERSIST-1 (M2 gate 3) | not yet measured |
| ST-6 | G-P7, G-E2 | Residency scan cost; reads of PENDING bricks by physics | O(Δ) scan ≤ 0.2 ms p99; 0 PENDING reads | same | same | a, b | c | P: 0 reads Y; ms unvalidated (CAL-1) | B-RES / B-STR-5+ (M2 gate 4) | not yet measured |

Notes:

- ST-1 to ST-5 are [ALLOC r07 §2.2]. ST-3 and ST-5 are 05's S3 and S6.
- ST-5's reload equality is [ALLOC SYN §3.2, c-dest F7]. It requires the snapshot to hold full
  simulation state: bodies, field planes, bond damage, pending fixed-latency jobs.
- ST-6 is [ALLOC SYN §3.2].
- ST-1 applies on every tier; a tier-specific speed cap is excluded by R1 (ADR 0019 L8). LOW may
  meet ST-1 only by degrading presentation (coarser LOD at the streaming frontier, slower lighting
  refresh). If O3 cannot meet ST-1 on LOW, a new ADR either changes the generator or sets a
  world-wide speed limit in the `SimProfile` for all tiers.

### 4.4 Physics and destruction

| Id | Goal | Metric | LOW | MID | HIGH | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|---|---|
| DE-1 | G-P4 | Frame time during DS1–DS10 (07 had DS1–DS6), event window ± 2 s: p99 / max / frames > 2T | T / 1.5T / 0 | same | same | c | g | N (CPU-side proxy: DE-7) | PF-1..5 (M8), max and hitch counts over R ≥ 5 runs | not yet measured |
| DE-2 | G-P4 | Per-frame GPU upload bytes; synchronous main-thread edit cost | ≤ 8 MB; ≤ 0.5 ms, independent of edit size N | ≤ 16 MB; same | ≤ 32 MB; same | a | c | Y | B-COW-1, B-DEST-1+ (M2 gate 5) | not yet measured |
| DE-3 | G-P4 | Edit → first visible change; bulk convergence of ≤ 64 k bricks, counted from admission over every slice | ≤ 2 frames; ≤ 30 simulation ticks (0.5 s at 60 Hz) | same | same | a | c (counts), l | Y | frame index of first VB change; queue drain | not yet measured |
| DE-4 | G-D1, G-P2 | CPU sphere-carve apply rate per core | ≥ 50 M vox/s at r = 0.2 m; ≥ 500 M vox/s at r = 2 m | same | same | a, b | c | P: unvalidated (CAL-1) | wall + icount | not yet measured |
| DE-5 | G-D3 | Structural response in ticks under the recorded `SimProfile` (R1): (i) detach (L0) after the admitting slice; (ii) collapse decision (L2) at a stated event rate; (iii) DS5 storm on one building | all: (i) ≤ 1 tick; (ii) ≤ N_L2 ticks at ≤ 1 event/s per structure, N_L2 = **TODO** (ADR 0012, B-ST-5); (iii) bounded backlog, converge ≤ 2 s after the last event (= 120 ticks at 60 Hz) | all | all | a | c | Y | tick counters; B-ST-5, B-ST-6 (M4 gate 2) | not yet measured |
| DE-6 | G-P4, G-D2 | Torn frames: ghost and hole voxels per frame, CPU oracle, on DS4 and B-FRAME-1 with the per-tier upload caps | 0 | 0 | 0 | a | c, l | Y | B-ATOM-1 | not yet measured |
| DE-7 | G-P4 | Work meters under admission and slicing, DS1–DS10 plus adversarial cases: max of Σ meter ÷ cap per tick; main-thread edit µs; ledger diff; DS3 completion | every meter ≤ cap every tick; ≤ 0.5 ms; PH-1 = 0; DS3 fully applied within K ticks, K = **TODO** (B-EDIT-SLICE; ADR 0010, ADR 0019 L13) | same | same | a | c | Y | B-DEST-1+ / B-EDIT-SLICE | not yet measured |
| DE-8 | G-D3 | Incremental BCG L0 per edit on 03's building; component labels vs full rebuild | ≤ 1 ms p99; identical | same | same | a, b | c | P: labels Y; ms unvalidated (CAL-1) | B-CONN-1 (M4 gate 1) | not yet measured |
| PH-1 | G-D7 | Mass ledger drift (voxels, water, granular, fuel → products, heat), DS1–DS10 and 10⁵ ticks, including across save and reload | all: 0 units | all | all | a | c | Y | integer ledger diff (M4 gate 5); B-PERSIST-1 | not yet measured |
| PH-2 | G-D7 | Spurious energy gain in closed systems (rubble pile, sloshing tank) | all: ≤ 0.1%/s, never sustained | all | all | a | c | Y | ledger; B-RB-2 | not yet measured |
| PH-3 | G-D3, G-D4 | Cantilever critical length vs analytic L = √(f_t·h / 3ρg), under the default `SimProfile` | all: ±15% | all | all (07's tier-dependent HIGH ±10% is excluded by R1, ADR 0019 L12; a game's higher-fidelity profile may state its own tolerance, verified under that profile) | a | c | Y | 03's test scenes; B-ST-5 | not yet measured (RBSM prototype: −7.5% to +6% [MEAS r03]) |
| PH-4 | G-D2, G-P4 | Active bodies within the `SimProfile` cap. Overload, triggered only by work meters, follows 03's order: raise the fragment-size floor; coarsen fluid columns; stretch structural latency; shrink cosmetic counts; never drop a tick | all: ≤ cap (default profile: 450, ADR 0019 L5); 0 dropped ticks | all | all | a | c | Y | counters; B-DET-2 config (ii) | not yet measured |
| PH-5 | G-D2 | Rigid bodies: µs per body per tick; tunnelling at 40 m/s | all: ≤ 7 µs (LOW units); 0 | all | all | a, b | c | P: tunnelling Y; µs unvalidated (CAL-1) | B-RB-1..3, B-CCD-1 (M4 gate 3) | not yet measured |
| PH-6 | G-D6 | Integer fields (water, granular, fire) on DS7, DS8, DS9 | all: per-tick meter ≤ cap; PH-1 = 0 | all | all | a | c | Y | B-FL-1 / B-GR-1 / B-FIRE-1 | not yet measured |
| PH-7 | G-D3 | L2 structural solver: fractures missed vs full RBSM on DS4; certificate on every committed fracture; core-ms to a 10⁻² residual on 03's building, LL = 9 MiB | all: 0 missed; 100% certified; ≤ 48 core-ms (LOW units) | all | all | a, b | c | P: missed fractures Y; core-ms unvalidated (CAL-1) | B-ST-1 / B-ST-5 / B-ST-6 → ADR 0012 | not yet measured |
| PH-8 | G-D5, G-D2 | Debris: share of visible debris mass held as bodies 10 ticks after fracture; ledger | all: ≥ 95%; PH-1 = 0 | all | all | a | c | Y | B-BAKE+ (O10, M4 gate 7) | not yet measured |
| PH-9 | G-D3 | L1 BCG analysis cost on a 10⁵-node BCG | all: p99 ≤ 1 ms (LOW units) | all | all | a, b | c | P: unvalidated (CAL-1) | B-ST-4 | not yet measured |

Notes:

- DE-1 to DE-4, PH-1 to PH-4 are [ALLOC r07 §2.2]. DE-1 is extended to DS7–DS10 per SYN §3.1.
- DE-2's byte caps are now a second guard behind a µs copy budget (D21). The µs value is **TODO**
  (ADR 0011).
- DE-3's ≤ 2 frames matches the SYN §5.1 latency contract [ALLOC]: an edit is in epoch N+1 and on
  screen at the next frame. 07's "bulk convergence ≤ 0.5 s" is restated in ticks by ADR 0019 L13:
  ≤ 30 ticks from admission, counting every slice of a sliced edit (a unit conversion at the 60 Hz
  tick). ADR 0022 L39: this needs an edit budget of about 2.1–3.8 LOW core-ms per tick
  [DERIVED ADR 0022 from ESTIMATE c-eng E3], within PF-4's LOW headroom of 14.5. B-EDIT-SLICE
  sizes the default `SimProfile` edit budget to meet DE-3; if it cannot, DE-3 is revised by ADR.
  **DE-3 during a backlog** (ADR 0021 §12 item 6; §7 item 19): an edit made during an
  upload backlog appears only after it (6–16 frames on LOW for B-FRAME-1 [EST c-dest F3]), so
  DE-3's ≤ 2 frames cannot hold for it. Proposed there: DE-3 measured with no concurrent backlog,
  plus a reported, not gated, latency under B-FRAME-1.
- DE-4 rests on 63–760 Mvox/s per core [MEAS r01]. It covers sphere removal on terrain only. Fill
  with palette growth, `ExtractFragment` and N3 insertion are unmeasured and not covered
  (c-dest F14). Their criteria are **TODO** (ADR 0010).
- **DE-5 restated** (D28, c-eng E2, R1). 07's per-tier "≤ 2 s / ≤ 2 s / ≤ 1 s" is superseded: one
  event on 03's building is estimated at 2.7 s on LOW [EST c-eng E2]. The DS5 storm shortfall is
  25× / 13× / 5× on LOW / MID / HIGH [EST c-eng E2]. "≤ 2 s after the last event" is
  [ALLOC c-skep H3]; "120 ticks" is that value × the 60 Hz tick (D2), a unit conversion only.
- DE-6 is [ALLOC c-dest F3]. Its CPU oracle checks ADR 0021 §9's atomicity invariants: I1, I2
  and, from M4, I6 in every frame; a ghost or a hole is a violation of I1, I2, I6 or I7. DE-7 is
  [ALLOC SYN §3.2, c-eng E3]: DS3 touches ≈ 312 k bricks and needs ≥ 0.31–0.56 core-s if applied
  in one tick [EST c-eng E3].
- DE-8 and PH-5 to PH-8 are [ALLOC SYN §3.2 and §2]. PH-9 is [ALLOC c-skep L2].
- PH-7's "LL = 9 MiB" is `--LL=9437184,9,64` (ADR 0019 L18; §1.6).
- PH-1 tolerances in 03 §6.6:
  - voxel mass 0;
  - water and granular 1/4096 of a 10 cm cell, exactly 0 drift;
  - fuel → products 0;
  - heat 0 drift.
- **PH-2** (ADR 0019 L11): the gate is 07's ≤ 0.1% of system KE per simulated second, never
  sustained. 03 §6.6's "no gain > 1% of system KE per simulated second" is not used as the gate.
  If TGS-Soft cannot meet it on B-RB-2, a new ADR records the measured figure and the choice.
- PH-4 capacity: 450 / 900 / 2,300 bodies at ≈ 7 µs each [EST r03, D29]. Under R1 these are tier
  capacities. The `SimProfile` cap is one value per game or world; the default profile's cap is
  450, the LOW figure (ADR 0019 L5).

### 4.5 Graphics

| Id | Goal | Metric | LOW | MID | HIGH | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|---|---|
| GX-1 | G-G2, G-E2 | Integer render outputs vs the `vx-raycast` CPU twin, decoded to world voxel coordinates (VB voxel id, face, hit mask), at `LP_NUM_THREADS` 1 and 4 with pinned `GALLIUM_OVERRIDE_CPU_CAPS`. 2²⁰ rays per view on W-TG, W-CITY, W-RUB, incl. axis-aligned rays from integer and half-integer origins | all: Class I 0 mismatches; Class F 0 mismatches outside oracle ties; oracle false-accept rate 0 | all | all | a | l | Y | B-ORACLE-1 (M3 gate 1); M1 gate 2: every traversal mode vs T1, 0 hit mismatches | not yet measured |
| GX-2 | G-E2 | Float images vs stored golden. Golden key = (Mesa version, LLVM version, llvmpipe ISA caps, OS arch) | identical hash; hash change without an ADR fails; FLIP p99 > 0.05 fails | same | same | a | c, l | Y | B-GOLD-1+, SC1–SC5 frames 0, 60, 600 (M3 gate 3) | not yet measured |
| GX-3 | G-G1 | Image vs path-traced reference (static scenes): FLIP mean ≤ τ₁, p99 ≤ τ₂ | τ₁, τ₂ = **TODO** (B-ARCH-9) | tighter τ, **TODO** | tighter τ, **TODO** | a | l | Y (once τ is set) | B-ARCH-9 sets τ: 0 false positives and ≥ 95% defect detection on injected defects | not yet measured |
| GX-4 | G-G1, G-G5 | Light leaks: interior/exterior irradiance ratio. Walls of 1, 2 and 3 voxels at every sub-cell offset, with floor and ceiling junctions (07 tested only a closed 1-voxel box) | ≤ 10⁻³ (07); < 10⁻³ (c-dest F10) | same | same | a | c, l | Y | B-L4+ | not yet measured |
| GX-5 | G-G5 | GI after an edit: frames to within 10% of converged radiance, DS1 on SC2 | ≤ 30 | ≤ 20 | ≤ 15 | a | l (frames, not ms) | Y | B-L-correctness (M5 gate 2) | not yet measured |
| GX-6 | G-G1 | Luminance flicker on a slow pan vs a 64-spp temporal reference | ≤ τ_f, **TODO** | same | same | a | l | Y (once τ_f is set) | 02's B8 flicker metric | not yet measured |
| GX-7 | G-G7 | Path-trace mode: time to converge (FLIP against 4096 spp) | best effort | ≤ 10 s | ≤ 2 s | a, c | l (quality), g (time) | P | M8 | not yet measured |
| GX-8 | G-G1, G-G5, G-G6 | Lighting correctness: VSRC, sky, froxels against a path-traced reference after convergence (furnace and energy tests; Cornell-like voxel box; SC1) | all: ≤ 5% mean error | all | all | a | l | Y | B-L-correctness (M5 gate 1) | not yet measured |
| GX-9 | G-G5, G-P4 | VSRC update caps: destruction tile updates per frame; new-tile cap vs B-L14 p99 demand at the tier's maximum traversal speed | 4k tiles; ≥ 1.3× (**at risk** at 40 m/s, ADR 0022 L37) | 12k; ≥ 1.3× | 40k; ≥ 1.3× | a | c, l | Y | B-L5 / B-L8 / B-L14 | not yet measured |
| GX-10 | G-G3, G-A3 | No authored textures or UVs: the material schema (04 §6.2) has no texture or UV field; texture/UV assets loaded per reference scene; `material_lint` (plausible albedo, metal F0, energy conservation; 04 §6.2) on every material table | all: 0 fields; 0 assets; 0 lint failures | all | all | a | c, l | Y | schema test; asset-load counter; `material_lint` | not yet measured |
| GX-11 | G-G4 | Smooth surfaces: B-SMOOTH FLIP against a 4× supersampled reference and steps per ray, W-TG and W-RUB (SYN §3.2) | O7 rule decides the method (SYN §2.7); absolute threshold **TODO** | same | same | a | l | P: method choice Y; no absolute threshold | B-SMOOTH (M5 gate 4) | not yet measured |

Notes:

- GX-1 to GX-7 are [ALLOC r07 §2.2].
- GX-1 is amended by D4, D19 and c-eng E4. Brick slots are not stable test outputs; compare after
  decoding to world coordinates. The golden key in GX-2 is from c-eng E11.
- Path-traced references cost 380–790 s per scene [EST c-eng E15]. They are nightly artifacts;
  PR tests use 64–256 spp (c-eng E15).
- GX-4 and GX-9: 04's caps are [ALLOC r04]; the 1.3× rule is [ALLOC D25]. On LOW at 20 m/s,
  first-time-seen tiles alone use 85–103% of 04's combined 4k cap for new or dirty tiles
  [MEAS c-gpu E4]. Sizing D25's separate new-tile cap stays with B-L14 in M5 (ADR 0019 L8). L8
  also excludes a tier-specific traversal speed cap, so GX-9's "tier's maximum traversal speed" is
  the same on every tier (ST-1's 40 m/s unless the `SimProfile` sets a world-wide limit).
- **GX-9 on LOW is at risk** (ADR 0022 L37): c-gpu E4 measured 3,411 (mean) to 4,122 (max)
  first-time-seen tiles per frame at 20 m/s, 85–103% of that 4k cap [MEAS c-gpu E4], and GX-9 is
  judged at 40 m/s. It is not relaxed. B-L14 (M5) measures the demand and sizes the new-tile cap;
  a failure goes to an ADR with that evidence.
- GX-8 is [ALLOC SYN §3.2].
- **GX-10, GX-11 are verifier-added** (no criterion in the sources; confirmed by ADR 0019 L24).
  GX-10's 0 thresholds restate AGENTS.md §1 and 04 L8 ("no authored textures"); 04's albedo range
  is 0.02–0.9 [RECALLED r04]. GX-11's method rule is [ALLOC SYN §2.7]: adopt 02 N4 only if FLIP
  improves by ≥ 15% at ≤ 10% more steps per ray.

### 4.6 Determinism (G-E2)

| Id | Goal | Metric | Threshold (all tiers) | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|
| DT-1 | G-E2 | State-hash equality per lane per tick: 1, 2, 3, 7 workers (07: 1/2/4/8) × 10 runs × debug/release × `x86-64-v3`/AVX-512 builds; DS1–DS10, 10⁴ ticks | 100% equal; any mismatch fails CI | a | c | Y | B-DET-2 / B-SIMD-DET (M4 gate 4) | not yet measured |
| DT-2 | G-E2 | Rewind and re-step every tick | no divergence | a | c | Y | CI mode | not yet measured |
| DT-3 | G-E2 | Schedule fuzzing: randomised job order and steal seeds | no divergence | a | c | Y | 07 N4; B-DET-2 | not yet measured |
| DT-4 | G-E2 | No GPU → simulation data path; audio never feeds simulation | none (static check plus test) | a | c | Y | lint and readback audit | not yet measured |
| DT-5 | G-E2 | Cross-OS / cross-CPU same-binary determinism | stretch goal, not required (lead default, ADR 0019 L29; AGENTS.md rule 4 requires the same build and platform) | a | g | N | Windows vs Linux replay; B-STR-8 for generators | not yet measured |
| DT-6 | G-E2 | Independence from presentation and load, DS4 and DS5 headless: (i) no camera, another camera path, 20 interleaved `render.capture` calls; (ii) 1 and 2 cores stolen; (iii) 1, 2, 4 workers; (iv) LOW vs HIGH `SimProfile` | hash lanes, per-tick epoch digests and the epoch producer's per-tick work meters equal across (i)–(iii) (ADR 0021 §10); in (iv) they differ only when the profile differs | a | c | Y | B-DET-2 (c-eng E1) | not yet measured |
| DT-7 | G-E2, G-P4 | Far edits and fixed-latency jobs with injected random I/O and generation latency, DS6 and cascading collapse, 1/2/4 threads | hash equality; due-tick misses counted; `sim_stall_ms` = 0 | a | c | Y | B-FAR-DET-1 (c-dest F4); c-skep M3 | not yet measured |
| DT-8 | G-E2 | Static enforcement: `Instant::now` and `SystemTime::now` banned in simulation crates (clippy `disallowed-methods`); crate-graph test that simulation crates do not depend on render or camera types | 0 violations | a | c | Y | CI lint + crate-graph test (ADR 0002, 0003) | not yet measured |
| DT-9 | G-E2 | Foundations: `dmath`, RNG and hash goldens across `x86-64-v3` and AVX-512 builds; `vx-jobs` ordered combine over 1,000 runs, 1–7 workers, schedule fuzzing | exact; 1 bit pattern | a | c | Y | M0 gates 2 and 3 | not yet measured |
| DT-10 | G-M7, G-E2 | Generator determinism: serial vs parallel; between the two build targets | 0 mismatches | a | c | Y | M2 gate 1 (05's prototype: 0 mismatches over 9.4 M voxels [MEAS r05]) | not yet measured |

DT-1 to DT-5 are [ALLOC r07 §2.2]. DT-1's worker counts and build variants are amended by SYN §3.2
and R2. DT-6 to DT-10 are from c-eng E1, c-dest F4, c-skep M3 and SYN §6. ADR 0021 §10: DT-6 and
B-DET-2 compare per-tick epoch digests, recorded by an offline consumer, and the epoch producer's
per-tick work meters next to the hash lanes.

### 4.7 AI-native development and tooling

| Id | Goal | Metric | Threshold (all tiers) | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|
| AI-1 | G-A4 | Runtime state reachable through VXP with a JSON Schema | 100% of registered types | a | c | Y | schema coverage test | not yet measured |
| AI-2 | G-A1, G-A2 | Headless run and `render.capture` → PNG | works on lavapipe | a | l | Y | CI (M3: `vxe --headless`) | not yet measured |
| AI-3 | G-A5 | Shader hot reload, edit → new pixels | ≤ 0.5 s | b | c, l | Y | timestamped | not yet measured |
| AI-4 | G-A5 | Rust hot restart, edit → running, at 100 edited chunks | ≤ 3 s | b | c | Y | B-ARCH-7 (06) | not yet measured |
| AI-5 | G-A6 | Runtime with network disabled and no AI calls | runs | a | c | Y | network-namespace test | not yet measured |
| AI-6 | G-A2 | Benchmark provenance: every number in `docs/benchmarks/` has provenance JSON (command, machine, commit, date; AGENTS.md rule 1), plus `exit_status`, `stderr_tail`, `artifact_exists`; pipelines use `pipefail`; non-zero exit or missing artifact means no result | 100% | a | c | Y | lint (c-eng E6) | not yet measured |
| AI-7 | G-A2, G-A4 | A VXP JSONL session replays DS4; hash-lane bisection of an injected divergence | identical state hashes; located to the exact tick and subsystem | a | c | Y | M7 gates 1, 2 | not yet measured |
| AI-8 | G-A2 | Every criterion with Where = c runs in CI with work meters asserted | 100% | a | c | Y | M7 gate 3 | not yet measured |

AI-1 to AI-6 are [ALLOC r07 §2.2]; AI-6 is extended by c-eng E6. AI-7 and AI-8 are SYN §6 M7 gates.

### 4.8 Game development

| Id | Goal | Metric | LOW | MID | HIGH | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|---|---|
| GM-1 | G-M4 | Navigation query (HPA*): mean and p99; repair after a 2.5 m blast: mean and p99 (core-ms) | query mean ≤ 0.5 ms (SYN), p99 ≤ 1 ms (07); repair mean ≤ 2.5 ms (SYN), p99 ≤ 5 ms (07) | same | same | a, b | c | P: unvalidated (CAL-1) | B-NAV-1/2 on DS1 in W-CITY | not yet measured (06 prototype: HPA* query 0.39–0.48 ms; repair after a 1.5–2.5 m blast 2.4 ms mean, 4.4 ms max [MEAS r06]) |
| GM-2 | G-M2 | 100 animated voxel characters, GPU ms | — | ≤ 1.5 ms | — | c | g (correctness on l) | N | B-ANIM-1 | not yet measured |
| GM-3 | G-M6 | Genre templates of 06 §6.11 (FPS, RPG, RTS/colony, survival/building, vehicles), each a game crate plus data: engine-crate changes needed; headless replay per template | 0 changes; each replay runs with equal hash lanes on repeat | same | same | a | c | Y | crate-graph test; headless replay | not yet measured |

Notes:

- GM-1 and GM-2 are [ALLOC r07 §2.2]. The SYN gate values are [ALLOC SYN §3.2].
- GM-1 (ADR 0019 L25): SYN's bounds are means and 07's are p99. 06's prototype measured a repair
  mean of 2.4 ms and a max of 4.4 ms [MEAS r06], within both bounds.
- **GM-3 is verifier-added** (confirmed by ADR 0019 L24); 06 §6.11 states the genre list but no
  criterion.
- Other game goals map to criteria in other groups (§5).

### 4.9 Audio (G-M5, AGENTS.md rule 9; ruling R4: c-aud §8 governs)

| Id | Goal | Metric | LOW | MID | HIGH | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|---|---|
| AU-1 | G-M5 | Audio underruns over 30 min of DS5 at 48 kHz, 128-frame render quantum | 0 | 0 | 0 | a (Ir), c | c (Ir), g | P | B-AUD-OBJ (M6 gate 1); soak on hardware | not yet measured |
| AU-2 | G-M5 | Audio callback time, p99.9, at the tier's voice counts | ≤ 50% of the 128-frame quantum, i.e. ≤ 1.33 ms [DERIVED ADR 0019], on the reference low-tier CPU | same; **at risk** (ADR 0022 L32) | same; **at risk** (ADR 0022 L32) | b, c | c (rel.), g | P | G-BUDGET (c-aud §8.9) | not yet measured |
| AU-3 | G-M5 | Objective QA: report 10 §4.2 gates as amended by c-aud §8.9 (table below) | all gates pass on every reference scene | same | same | a | c | Y | `vx-audio-qa`; B-AUD-OBJ | not yet measured |
| AU-4 | G-M5 | Physical accuracy: modes vs FEM; BEM radiation; clicks; underruns. 08's object set + DS5 (14k events/s ensemble) | modes within 2%; BEM within 1 dB; 0 clicks; 0 underruns over 30 min | same | same | a | c | Y | B-AUD-OBJ (M6 gate 1) | not yet measured |
| AU-5 | G-M5, G-P6 | Audio CPU (synthesis + propagation + render), core-ms per 16.67 ms, DS5 and SC5 | ≤ 10.8 (LOW units) | ≤ 22.5 | ≤ 51.7 | a, b | c | P: unvalidated (CAL-1) | B-AUD-CPU (M6 gate 2) | not yet measured |
| AU-6 | G-M5 | Constant-latency scheduling: onset sample − (t_event·fs + L_sched), L_sched = 1 tick + 1 render quantum (≈ 19.3 ms at 60 Hz and 128 frames); event reaches the output a constant ≤ 2 audio buffers after its epoch | 0 samples, or ≤ 1 when sub-sample interpolated | same | same | a | c | Y | G-SCHED | not yet measured |
| AU-7 | G-M5, G-E2 | Determinism: the render is a pure function of event stream, listener path and tier config; real-time tier decisions vs offline render | identical | same | same | a | c | Y | G-LOD-DET | not yet measured |
| AU-8 | G-M5, G-P5 | Audio memory: fixed pools, no allocation in the callback | ≤ 64 MB [EST c-aud §8.8] (ADR 0019 L10; LOW, ADR 0022 L36) | **TODO** (M6, B-AUD-CPU; ADR 0022 L36) | **TODO** (M6, B-AUD-CPU; ADR 0022 L36) | a | c | Y | pool counters | not yet measured (c-aud estimate ≈ 50 MB) |
| AU-9 | G-M5 | Rule 9 artefacts: rendered WAVs, stems and objective reports under `docs/audio/`; no AI-generated assets; every reference scene passes every gate with zero loaded clips | 100% | same | same | a | c | Y | G-ZERO; M6 gate 3 | not yet measured |
| AU-10 | G-M5 | Owner gate, blind real-vs-synthetic 2AFC per category. Pass: one-sided 95% Clopper–Pearson upper bound on pooled accuracy ≤ 0.65. A category also fails if any expert scores ≥ 12/16. Panel ≥ 8 listeners incl. ≥ 3 audio professionals; sessions ≤ 30 min | ≤ 118 / 200 correct (also ≤ 93 / 160; ≤ 193 / 320) | same | same | c | h | N: needs listeners and the recording programme (owner dependencies, R4) | B-2AFC (M9) | not yet measured |
| AU-11 | G-M5 | Supporting listening tests: MUSHRA-lite; material identification; scene plausibility (MOS) | no significant regression; ≥ 80% material ID; MOS not lower than recorded foils by > 0.5 [ASSUMPTION] | same | same | c | h | N | c-aud §8.10.2 | not yet measured |

Notes:

- AU-1 and AU-2 are [ALLOC r07 §2.2], restated by c-aud §8.9 G-BUDGET.
- The render quantum is 128 frames (09, c-aud §8.5; ADR 0019 L10). 07's 256-frame buffers and
  "2.67 ms" are superseded; AU-2's bound is 50% of 128 / 48,000 s ≈ 1.33 ms [DERIVED ADR 0019].
- **AU-2 on MID and HIGH is at risk** (ADR 0022 L32). AU-2 bounds the audio real-time thread on
  every tier to at most half of one core. c-aud §8.6's real-time share (resonators + ensemble +
  render) is 41.1% / 76.8% / 140.6% of a core [DERIVED ADR 0022]: LOW fits; MID and HIGH do not,
  and HIGH's estimate does not fit on one thread at all. M6 moves render stages (spatialisation,
  FDNs, tier-A banks beyond the bound) to worker jobs that render one quantum ahead, or cuts the
  MID and HIGH caps; B-AUD-CPU (M6 gate 2) decides. Those worker jobs then count inside C (PF-4).
- AU-4 and AU-5 are [ALLOC SYN §3.2]; AU-5 derives from c-aud §8.6 [ESTIMATE/ASSUMPTION].
- AU-6 is c-aud §8.5 with the SYN §5.1 latency contract [ALLOC]. If M6 renders stages one quantum
  ahead (ADR 0022 L32), L_sched becomes 1 tick + 2 quanta (≈ 22.0 ms [DERIVED ADR 0022]) and the
  output bound ≤ 3 audio buffers; the M6 ADR restates AU-6. AU-7 is c-aud §8.1 and §8.5.
  ADR 0021 §7.5: an epoch stashed at T9 (a consumer held the log's lock) reaches the log at the
  first `flush` or `publish` after the lock is free, normally in the same platform-loop
  iteration; G-SCHED reports the count and the delay.
- AU-8's budget is c-aud §8.8's 64 MB (ADR 0019 L10). c-aud §8.8 sizes the low tier only
  (≈ 50 MB), so ADR 0022 L36 reads 64 MB as LOW's budget. MID and HIGH are **TODO**, set in M6
  from B-AUD-CPU's measurements with the same ≥ 25% headroom over the measured sum. SYN §5.4's
  0.15 / 0.25 / 0.5 GB are not allocated to audio and return to the general RAM budget.
- AU-5's values are c-aud's estimate, which governs (ADR 0019 L10); 06's 5.0 / 12.6 / 24.1 is
  superseded. On MID and HIGH the audio work exceeds one core. ADR 0022 L32 splits it by thread:
  worker jobs count inside C (PF-4), and the real-time thread is bounded by AU-2 (note above).
- AU-10 is c-aud §8.10.1 [DERIVED with scipy, c-aud] and D33. AU-11 is c-aud §8.10.2.
- Report 10's QA layers: L1 white-box invariants, L2 black-box metrics, L3 human listening (not
  the loudness gates L1′ / L2 / L3 in the table below). The AU-3 table mixes L1 checks (e.g. T1, O1,
  E4) and L2 checks; AU-10 and AU-11 are L3. Report 10 §1: "A commit needs L1+L2; a milestone
  needs L3."

**AU-3 gate table** (10 §4.2, amended by c-aud §8.9; thresholds as the sources state them, several
[ASSUMPTION] until ABX-calibrated per c-aud §8.10.2):

| Gate | Pass | Gate | Pass |
|---|---|---|---|
| P1 | ≤ −1.0 dBTP | T1 / T2 / T3 | ±1% / ±5% (η ≤ 0.05), ±10% otherwise / ±5% |
| P2 | 0 clipped samples | S1 / S2 | ≤ 0.9 / ≤ 0.5 |
| P3 | 0 NaN / Inf / subnormal | S3′ (replaces S3) | recorded corpus 5–95% range ± 20% [ASSUMPTION] |
| D1 / D2 | ≤ −80 dB / ≤ −80 dBFS | O1 / O2 | ±10% / ±3 dB |
| N1 | 0, or ≤ −120 dBFS | R1 / R2 | ≥ 3 dB for ≥ 90% of pairs / bit-identical |
| C1 / C2 / C3 | 0 / 0 / ≤ −90 dB or fade ≥ 5 ms | V1 / V2 | ±10% / ±1.5 dB |
| Z1 / Z2 | ≤ −80 dB / ≤ −55 dB | E1 / E2 / E3 / E4 | 1 ± 1e-6 / ≤ 1 / ≤ 0.5 dB / residual < 2% |
| A1 / A2 / A3 | ≤ −60 dB / 0 / ≤ −50 dB | X1 / X2 | identical / ≤ 48 samples |
| L1′ (replaces L1) | ±1.5 dB per event; slope within ±1 dB/doubling of white-box | L2 / L3 | ≤ 6 LU / ± 2 LU |
| G-CONTACT | 0 violations | G-EV | identical f32 value (audio e(v) = physics e(v)) |
| G-INSITU | ±20% [ASSUMPTION] | G-PROXY | median f₁ ratio 1.00 ± 0.03; mode-count ratio ≥ 0.95 |
| G-ENS | rate ±10%; band energy ±1.5 dB | G-BOUNCE | ±2% |
| G-IMPORT | 0 failures | G-ZERO, G-SCHED, G-LOD-DET, G-BUDGET | see AU-9, AU-6, AU-7, AU-2 |

The metric definitions are in 10 §4.2 and c-aud §8.9.

### 4.10 Engineering

| Id | Goal | Metric | Threshold (all tiers) | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|
| EN-1 | G-E5 | Clean `cargo build --workspace`, dev profile (opt 1, deps opt 3), this 4-vCPU VM | ≤ 120 s, **provisional** until B-COMP-2 (c-eng E5; ADR 0019 L22) | b | c | Y | B-COMP-1 (07): `--timings`, 3 samples on an idle VM | not yet measured (B-0001 covers candidate crates only, see note) |
| EN-2 | G-E5 | Incremental: leaf-body edit → test binary; `vx-core` signature edit | ≤ 3 s; ≤ 30 s, **provisional** until B-COMP-2 (ADR 0019 L22) | b | c | Y | B-COMP-1; B-ARCH-3 | not yet measured |
| EN-3 | G-E5 | `cargo test --workspace`; `cargo clippy --workspace -D warnings` | ≤ 5 min; ≤ 2 min | b | c | Y | CI timer (M0 gate 1 requires both to pass) | not yet measured |
| EN-4a | G-E3, G-E1, G-E6 | Direct third-party dependencies, each justified in `docs/DEPENDENCIES.md` | ≤ 8 [ALLOC c-eng E5], accepted (ADR 0019 L21) | a | c | Y | `cargo tree` lint | not yet measured (DEPENDENCIES.md accepts 1 crate, glam, and lists 4 as Planned) |
| EN-4b | G-E3, G-E5 | Clean-build CPU-seconds of the third-party closure (`cargo build --timings`) | ≤ budget, **TODO** (B-COMP-2) | a, b | c | Y | B-COMP-2 | not yet measured |
| EN-4c | G-E3 | Transitive crate count per target (Linux, Windows, macOS) | reported; growth flagged in CI | a | c | Y | `cargo tree --target` | not yet measured |
| EN-5 | G-E5 | Layering: `cargo test -p <any simulation crate>` builds neither wgpu nor winit; presentation crates never depend on `vx-sim`; edges only as in ARCHITECTURE §3 | 0 violations; leaf edit ≤ 1 s (SYN B-ARCH-3; metric defined by ADR 0019 L22, see notes), **provisional** until B-COMP-2 | a | c | Y | B-ARCH-3 (M3 gate 4); crate-graph test | not yet measured |
| EN-6 | G-E4 | `unsafe` only in `*_unsafe.rs` modules (named crates: vx-gpu, vx-audio-out, vx-platform, vx-jobs); `// SAFETY:` on every block; tests per module; Miri where possible | 0 violations | a | c | Y (Miri on the pinned `nightly-2026-12-01`, ADR 0019 L19) | `clippy::undocumented_unsafe_blocks` = deny (Cargo.toml); module lint | not yet measured |
| EN-7 | G-E5 | No proc-macro crates in L0–L2 | 0 | a | c | Y | crate-graph test | not yet measured |
| EN-8 | G-E1, G-E6 | Workspace source is Rust (shaders WGSL); no third-party crate replaces an item on ADR 0003 §3's built-in-house list (06 §1 item 9) without an ADR | 0 violations | a | c | Y | crate-graph test; `docs/DEPENDENCIES.md` review | not yet measured |

Notes:

- EN-1 to EN-3 are [ALLOC r07 §2.2].
- **EN-1 is at risk:** the wgpu closure alone used 240–268 CPU-s for a clean dev build and 135 for
  release [MEAS c-eng E5].
- B-0001 measured candidate crates in isolation on this VM (2026-12-15, rustc 1.97.0, one noisy
  sample, upper bounds): wgpu 31 at 86 crates, 29.7 s clean debug and 60.3 s clean release; winit
  0.30 at 83 crates, 26.0 s / 41.4 s [MEAS B-0001]. Neither is a workspace measurement.
- **EN-4 (≤ 60 unique crates, 07) is replaced** by EN-4a–c (c-eng E5), accepted by ADR 0019 L21.
  EN-4b's CPU-seconds budget is **TODO** until B-COMP-2 (M0). wgpu + glam alone is 83
  crates on Linux and 95 on Windows; adding winit makes 150 on Linux and 270 across all targets
  [MEAS c-eng E5].
- 06 A1 states other compile budgets: leaf rebuild + relink ≤ 2 s, core ≤ 10 s, clean ≤ 3 min,
  `cargo check` of one crate ≤ 1 s [ALLOC r06]. ADR 0019 L22 keeps EN-1, EN-2 and B-ARCH-3's
  ≤ 1 s provisional until B-COMP-2 reports (§7 item 10).
- B-ARCH-3's "leaf edit" (EN-5) is the wall time of `cargo build -p <leaf crate>` after a one-line
  change to a function body in that crate, warm cache, dev profile, on this VM, median of 3 runs
  (ADR 0019 L22).
- EN-6: c-eng E8 found Miri not installed for the stable toolchain. ADR 0019 L19 installs a
  pinned nightly only for `cargo +nightly-2026-12-01 miri test -p <crate>`; builds stay on stable
  1.97.0. A crate with `unsafe` must pass Miri on its unsafe-covering tests before its status is
  "done".
- **EN-8 is verifier-added** (confirmed by ADR 0019 L24): G-E1 and G-E6 are policy goals with no
  metric in the sources.

---

## 5. Goal coverage

| Goal | Criteria | Gap |
|---|---|---|
| G-P1 | PF-1, PF-2, PF-3, PF-4, PF-5, PF-11, ME-5 | — |
| G-P2 | PF-7, ME-3, DE-4 | — |
| G-P3 | PF-7, PF-8 | — |
| G-P4 | DE-1, DE-2, DE-3, DE-6, DE-7, PF-9, PH-4, GX-9, DT-7 | — |
| G-P5 | ME-1 to ME-4, PF-8, AU-8 | — |
| G-P6 | PF-1, PF-3, PF-4, PF-6, PF-9, PF-10, PF-11 | "Fully exploits high-end" has only PF-6's HIGH value; the 8 → 16 core run needs hardware |
| G-P7 | ST-1 to ST-4, ST-6 | — |
| G-P8 | Tier definitions (§1.2) | Reference PCs for M8 are supplied by the owner (ADR 0019 L29) |
| G-G1 | GX-3, GX-6, GX-8, PF-12 | "Elden-Ring-class" has no direct metric; GX-3's τ values (B-ARCH-9) and GX-6's τ_f are **TODO**, assigned to M5 (ADR 0019 L26). A per-tier GI quality gap is allowed as presentation and measured per tier by the GX criteria (ADR 0019 L29) |
| G-G2 | GX-1, PF-11 | — |
| G-G3 | GX-10 (verifier-added) | — (GX-10 confirmed, ADR 0019 L24) |
| G-G4 | GX-11 (verifier-added) | O7 (B-SMOOTH) decides the method; no absolute threshold in the sources (GX-11 confirmed, ADR 0019 L24) |
| G-G5 | GX-4, GX-5, GX-8, GX-9, PF-12 | — |
| G-G6 | GX-8 (sky, froxels), PF-12 | **TODO:** no quality criterion for weather or clouds; assigned to M5 (ADR 0019 L26) |
| G-G7 | GX-7 | — |
| G-D1 | DE-4 (removal only) | **TODO:** fill, `ExtractFragment` and N3 insertion rates (c-dest F14) |
| G-D2 | PH-4, PH-5, PH-8, DE-6 | — |
| G-D3 | DE-5, DE-8, PH-3, PH-7, PH-9 | N_L2 is **TODO** (ADR 0012) |
| G-D4 | PH-3 | **TODO:** no criterion for material-specific fracture patterns or deformation; assigned to M4 (ADR 0019 L26) |
| G-D5 | PH-8, ST-5 | — |
| G-D6 | PH-6 | Smoke has no simulation criterion; GPU cost only (PF-5 particles/water/smoke row) |
| G-D7 | PH-1, PH-2 | — (PH-2 tolerance settled, ADR 0019 L11) |
| G-D8 | DE-2, DE-7 (edits in general) | **TODO:** no fill or construction throughput criterion (c-dest F14); assigned to M4 (ADR 0019 L26) |
| G-A1 | AI-2, AI-7 | — |
| G-A2 | AI-2, AI-6, AI-7, AI-8 | — |
| G-A3 | DT-10, GX-10 (verifier-added) | GX-10 runs 04's `material_lint` (albedo 0.02–0.9 [RECALLED r04]); no other material-authoring criterion |
| G-A4 | AI-1, AI-7 | — |
| G-A5 | AI-3, AI-4 | — |
| G-A6 | AI-5 | — |
| G-M1 | ST-1, ST-2, PF-8 | — |
| G-M2 | GM-2 | No CPU-side animation criterion |
| G-M3 | ST-5, PH-1 (across reload), DT-1 | — |
| G-M4 | GM-1 | Crowd scale (B-NAV-2, 10³–10⁴ agents [r06]) has no threshold |
| G-M5 | AU-1 to AU-11 | AU-10 and AU-11 need humans and recordings |
| G-M6 | GM-3 (verifier-added) | — (GM-3 confirmed, ADR 0019 L24) |
| G-M7 | DT-10 | — |
| G-E1, G-E6 | EN-4a, EN-8 (verifier-added) | Policy goals (EN-8 confirmed, ADR 0019 L24) |
| G-E2 | DT-1 to DT-10, GX-1, GX-2, AU-7 | — |
| G-E3 | EN-4a, EN-4b, EN-4c | EN-4a–c accepted (ADR 0019 L21); EN-4b budget **TODO** (B-COMP-2) |
| G-E4 | EN-6 | — (Miri on a pinned nightly, ADR 0019 L19) |
| G-E5 | EN-1, EN-2, EN-3, EN-5, EN-7 | EN-1, EN-2 and B-ARCH-3's ≤ 1 s provisional until B-COMP-2 (ADR 0019 L22) |

---

## 6. What agents in this container can verify

| Verdict here | Criteria |
|---|---|
| **Y**: full pass/fail here | PF-7, PF-8, PF-10; ME-2, ME-3, ME-4, ME-5; ST-1, ST-5; DE-2, DE-3, DE-5, DE-6, DE-7; PH-1, PH-2, PH-3, PH-4, PH-6, PH-8; GX-1, GX-2, GX-4, GX-5, GX-8, GX-9, GX-10 (and GX-3, GX-6 once τ is set); DT-1 to DT-4, DT-6 to DT-10; AI-1 to AI-8; GM-3; AU-3, AU-4, AU-6, AU-7, AU-8, AU-9; EN-1 to EN-8 |
| **P**: proxy or VM half here; final verdict needs CAL-1 factors or hardware | PF-3, PF-4, PF-6, PF-9; ME-1; ST-2, ST-3, ST-6; DE-4, DE-8; PH-5, PH-7, PH-9; GX-7, GX-11; GM-1; AU-1, AU-2, AU-5 |
| **N**: real hardware or humans only | PF-1, PF-2, PF-5, PF-11, PF-12; ST-4; DE-1; DT-5; GM-2; AU-10, AU-11 |

Order of first runs here: SYN §3.2 priority 1 (CAL-1 VM half, B-ISA, B-DET-2, B-ORACLE-1,
B-GOLD-1+), then priority 2.

---

## 7. Open items for the lead (contradictions and gaps in the sources)

[ADR 0019](adr/0019-lead-rulings-on-open-items.md) settles or defers items 1–16. Its ruling (Lx)
is noted under each item, and the criteria above are updated. Items 17–18 were found while
applying it. [ADR 0022](adr/0022-lead-rulings-round-2.md) settles them (L32, L31) and defers
item 4's N_L2 (L35).

1. **Capacity formula.** SYN §5.3 uses (cores − 1); SYN §5.1 and 06 use W = cores − 2; B-TICK
   uses W = 2 on LOW. c-eng E9 recommends one formula W × T × u, with W from 06's thread plan and
   u from B-PAR-1.
   *Settled: ADR 0019 L6.* C = (W + 1) × 16.67 ms × u = (cores − 1) × 16.67 ms × u; the main/sim
   thread executes tick jobs; u = 0.75 until B-PAR-1; the audio real-time thread is outside C
   (§1.8).
2. **CAL-1 units.** SYN §5.3 states every column "in LOW units", but CAL-1 produces a factor per
   tier. Should MID and HIGH budgets be in MID and HIGH units?
   *Settled: ADR 0019 L7.* Yes: per-tier columns are in that tier's reference-CPU core-ms;
   `SimProfile` quotas are work units sized in LOW core-ms (§1.6).
3. **ST-1 vs the LOW speed cap.** ST-1 requires 0 holes at ≤ 40 m/s on every tier. SYN §5.3 adds a
   LOW traversal speed cap, unvalued, and c-gpu E4 found the VSRC new-tile cap saturated at 20 m/s
   on LOW.
   *Settled: ADR 0019 L8.* No tier-specific speed cap (R1); ST-1 holds on every tier; LOW may
   degrade presentation only; the fallback is a world-wide `SimProfile` speed limit through a new
   ADR. Re-sizing the new-tile cap stays with B-L14 (M5). ADR 0022 L34: LOW gets no speed cap of
   its own; L37: GX-9 on LOW is at risk.
4. **DE-5 N_L2** and **DE-7 K** need values (ADRs 0012 and 0010).
   *Deferred:* ADR 0019 keeps K **TODO** until B-EDIT-SLICE (L5, L13).
   *Deferred: ADR 0022 L35,* N_L2 to B-ST-5 (M4); it stays **TODO** in ADR 0012. ADR 0019
   decides item 4 only for K.
5. **PH-2:** ≤ 0.1%/s (07) vs ≤ 1% of system KE per simulated second (03 §6.6). 07 §8 item 7
   also lists PH-2's tolerance as an owner question.
   *Settled: ADR 0019 L11.* ≤ 0.1% of system KE per simulated second, never sustained.
6. **PH-3:** 07's HIGH ±10% is tier-dependent and conflicts with R1. This file keeps ±15% for the
   default `SimProfile`.
   *Settled: ADR 0019 L12.* ±15% for the default profile; a game's higher-fidelity profile may
   state its own tolerance.
7. **PH-4:** 03's tier body budgets (450 / 900 / 2,300) are read as capacities under R1. The
   default `SimProfile` body cap has no value yet.
   *Settled: ADR 0019 L5.* The default cap is 450.
8. **GM-1:** 07 (query ≤ 1 ms; repair ≤ 5 ms) and SYN B-NAV (query ≤ 0.5 ms; repair ≤ 2.5 ms)
   disagree. 06 measured repair at 2.4 ms mean and 4.4 ms max, so SYN's bound fails on the max
   unless it is meant as a mean.
   *Settled: ADR 0019 L25.* SYN's bounds are means, 07's are p99; both apply. ADR 0022 L41
   confirms the reading.
9. **Audio quantum:** 256-frame buffers (07 AU-1) vs a 128-frame quantum (09, c-aud §8.5). It
   changes the ms value of AU-2.
   *Settled: ADR 0019 L10.* 128 frames; AU-2 ≤ 1.33 ms at p99.9.
10. **Compile budgets:** EN-1 / EN-2 (07), B-ARCH-3 "leaf edit ≤ 1 s" (SYN, metric not defined) and
    06 A1 disagree. B-COMP-2 should run before EN-1 and EN-4b are fixed (c-eng E5).
    *Settled: ADR 0019 L22.* EN-1, EN-2 and B-ARCH-3's ≤ 1 s stay provisional until B-COMP-2;
    the leaf-edit metric is defined (§4.10 notes).
11. **LOW-iGPU:** c-skep M6's split of LOW into LOW-dGPU and LOW-iGPU is not adopted by SYN.
    *Deferred: ADR 0019 L27,* to M8; no integrated-GPU data can be measured here.
12. **Goals without criteria:** G-G6 (weather and cloud quality), G-D4 (fracture patterns), G-D8
    (fill and construction throughput), and GX-3 / GX-6 τ values (§5). G-G3, G-G4, G-A3, G-M6,
    G-E1 and G-E6 now rest only on verifier-added criteria (item 16).
    *Settled: ADR 0019 L26* (assigned to milestones, values stay **TODO**): G-D4 and G-D8 in M4;
    G-G6 and the GX-3 / GX-6 τ values in M5. The verifier-added criteria are item 16.
13. **Owner questions from 07 §8 item 7:** refresh rates, whether DT-5 is required, the per-tier
    GI quality gap, the 1 cm voxel target, PH-2's tolerance, and who supplies the M8 hardware.
    *Settled as lead defaults: ADR 0019 L29* (the owner may override them): refresh rates as in
    §1.2; DT-5 a stretch goal, not required; a per-tier GI gap allowed as presentation; 1 cm
    voxels not a target (2.5 cm stays, D11); PH-2 per L11; M8 hardware supplied by the owner
    (source: ADR 0022 L40). The 2AFC panel and the recording programme stay owner dependencies
    (R4).
14. **EN-4a–c** carry c-eng E5's proposal, which SYN does not adopt (ADR 0003 Follow-ups). They
    are provisional until the lead accepts or replaces them.
    *Settled: ADR 0019 L21.* Accepted; EN-4b's budget is **TODO** until B-COMP-2.
15. **9 MiB LL geometry** (§1.6, PH-7): cachegrind accepts 9 MiB at 9-way and rejects 16-way and
    12-way (ADR 0004). M0 gate 4 and B-ST-1 must state the geometry.
    *Settled: ADR 0019 L18.* `--LL=9437184,9,64` (§1.6).
16. **Verifier-added criteria** GX-10, GX-11, GM-3 and EN-8 fill goals that had none. They use no
    new numbers (0 thresholds, SYN §2.7's O7 rule, or **TODO**). The lead confirms or removes
    them.
    *Settled: ADR 0019 L24.* Confirmed.
17. **PF-4 and the audio thread** (found applying ADR 0019). L6 puts the audio real-time thread
    outside C, and L10 fits LOW's 10.8 core-ms of audio on that thread. PF-4's sums
    (29.8 / 60.0 / 134.2 against 37.5 / 87.5 / 187.5) and the measured-demand sums follow SYN §5.3,
    which counts audio inside C. c-aud §8.5 also runs excitation, proxy assignment, FEM and
    propagation on workers, not on the real-time thread (3% + 10.9% + 10% of a core on LOW
    [EST c-aud §8.6]). The lead restates the sums or confirms SYN's accounting.
    *Settled: ADR 0022 L32.* Audio's worker jobs (excitation, propagation, async FEM) count inside
    C: 4.0 / 9.6 / 27.8 core-ms; PF-4's sums are 23.0 / 47.1 / 110.3 [DERIVED ADR 0022]. The
    real-time thread stays outside C and is bounded by AU-2; MID and HIGH are at risk (§4.9).
18. **Default window shape** (found applying ADR 0019). L5 gives the default simulation window as
    a 96 m radius, citing 05. 05 §4.6 uses 96 m as the side of a square window (96² m² × 1,600
    columns/m² × 9.5–16.9 B = 140–250 MB [EST r05 §4.6]), i.e. ±48 m. *Settled: ADR 0020 §12;
    ADR 0022 L31,* a square of side 96 m.
19. **DE-3 during an upload backlog** (found by ADR 0021 §12 item 6). An edit made while the
    renderer works through a B-FRAME-1 backlog appears only after it: 6–16 frames on LOW
    [EST c-dest F3], so DE-3's ≤ 2 frames cannot hold for it. ADR 0021 proposes DE-3 measured
    with no concurrent backlog, plus a reported, not gated, latency under B-FRAME-1 (B-ATOM-1,
    M3). The lead rules.
