# ACCEPTANCE.md: measurable acceptance criteria

- **Status:** adopted with [ADR 0001](adr/0001-adopt-research-synthesis-and-adr-process.md) (2026-12-15).
  Changing a threshold needs an ADR (AGENTS.md rule 5).
- **Basis:** report 07 §2.2, amended by the critiques (c-eng, c-skep, c-gpu, c-dest, c-aud), by
  `docs/research/SYNTHESIS.md` (SYN) §2–§6, by lead rulings R1–R5 (ADR 0001), and by the lead's
  rulings L1–L30 on the open items ([ADR 0019](adr/0019-lead-rulings-on-open-items.md)) and
  L31–L41 ([ADR 0022](adr/0022-lead-rulings-round-2.md)), L42–L51
  ([ADR 0026](adr/0026-lead-rulings-round-3.md)), L52–L55
  ([ADR 0028](adr/0028-lead-rulings-round-4.md)) and L61–L64
  ([ADR 0030](adr/0030-lead-rulings-round-6.md)), and by the epoch contract
  ([ADR 0021](adr/0021-presentation-epoch-record-and-retention.md): DE-3, DE-6, DT-6, AU-6).
  The flagship demo's criteria (§4.12 to §4.14), goal G-M8 and workloads W-SB, BS1–BS3 and
  BS-TOY come from [ADR 0024](adr/0024-flagship-demo-sandbox.md).
  The architecture these criteria test is in [ARCHITECTURE.md](ARCHITECTURE.md).
- **Measured so far.** `docs/benchmarks/` holds records B-0001 to B-0009 and B-0011. A Status
  cell cites a record where one covers the row: ME-3 (B-0009; B-0011, ADR 0028), GX-1's CPU part
  and DT-9 (2026-12-16; ADR 0026). Every other Status cell reads **not yet measured**.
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
- The owner's machine (AGENTS.md §3: RTX 4080 16 GB, Intel UHD integrated GPU, i7-13700K,
  32 GB RAM, Windows 11) is not a reference machine of any tier: the RTX 4080 sits between the
  MID and HIGH reference cards. Owner runs (ADR 0024 §17) are recorded in `docs/benchmarks/`
  labelled "owner machine, not a tier reference" and never close a tier criterion; M8 does.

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
  Xeon with AVX-512; 260–504 MiB of L3 against 9–16 MB on a LOW CPU [RECALLED c-skep H1]) do not
  transfer directly.
- **The VM's host CPU can change between sessions.** B-0002 (2026-12-15) recorded
  family/model/stepping 6/173/1 at 2.30 GHz with 504 MiB of L3, B-0006 (2026-12-16) 6/207/2 at
  2.10 GHz with 260 MiB of L3. Every measurement must record its `cpu_id` (B-0001, B-0004 and the
  `vx-fixtures` `fixture_stats` records lack it), and a CAL-1 VM factor applies only to
  measurements on the `cpu_id` it was measured on (B-0006, "Conversion factor").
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
| W-CITY | 8 × 8 grid of report 03's test building on flat ground with streets; each building is 12,487,008 voxels in 27,648 bricks [MEAS r03] | 256 × 256 m; the 64 buildings hold 64 × 12,487,008 = 799,168,512 voxels; with the ground, the M1 fixture has 7,835,758,530 non-empty voxels [MEAS `fixture_stats W-CITY`, `crates/vx-fixtures/records/fixture_stats-w-city.json`] |
| W-RUB | W-TG plus a 10 m-radius, 3 m-tall pile, plus the debris after DS4 | as W-TG |
| W-LIT | Literature scenes for B-REP-LIT, openly licensed, voxelised at 2.5 cm: at M1 three CC0 exterior scenes (Poly Haven `modular_fort_01`, `coastal_cliff_04` and `modular_urban_apartments_facade`; B-0011); B-0013 adds an interior, W-LIT-BATH (the Contemporary Bathroom from `mmp/pbrt-v4-scenes`; licence as the repository states it), which meets the interior part of gate 3 (ADR 0030 L61), and a Bistro exterior region, W-LIT-BISTRO (read at 0.625 m per scene unit, L63); the comparison with published numbers is still missing (ADR 0028 L53; ADR 0030 L64; B-0013 "Literature") | per scene |
| SC1–SC5 | 07's camera paths: forest/grass, dense city, cave/interior, rubble field, water and fire | 60 s each |
| DS1–DS6 | 07's destruction scenarios: DS1 blast r = 2 m; DS2 20 m tree; DS3 50 × 50 m field cut; DS4 collapse of 03's building; DS5 10 blasts/s at r = 1 m for 60 s; DS6 artillery at 500 m | per 07 §2.1 |
| DS7 | Dam breach: a 100 × 100 m lake released, 10⁶ active columns (c-skep) | 60 s |
| DS8 | Forest fire front over 1 km² of fuel (c-skep) | 120 s |
| DS9 | Sand avalanche, 10⁴–10⁵ active 10 cm cells (c-skep) | 30 s |
| DS10 | Fire through a timber district plus a granular slope failure (c-dest's "DS7", renumbered) | 60 s |
| ST1–ST4 | 07's streaming runs: sprint at 10 m/s, vehicle at 40 m/s, cold fast travel, flight | per 07 |
| W-VISTA | A generated castle on a spur above a valley, with generated mountains to 10 km; camera paths on a wall walk and a tower top at the default look's noon and golden-hour keyframes (ADR 0023 §12 item 8) | world plan 20 × 20 km (400 km²); resident extent set by the tier's ring count (`LodPolicy`) |
| SC-ART-1 to SC-ART-13 | Art-direction reference scenes made by our own generators and building rules (ADR 0023, Verification): seed, journaled commands (time of day, weather), camera and preset ids; each captured from the first milestone at which its content exists | stills at 1920×1080 (capture preset, ADR 0023 §3.2) plus 10 s camera paths |
| W-SB | Sandbox fixture for M3b: W-TG's terrain generator on a taller extent, fully resident at LOD 0 in M1's `VoxelWorld` (ADR 0024 §19) | 4096 × 1024 × 4096 voxels = 102.4 × 25.6 × 102.4 m; chunk table 64 × 16 × 64 entries × 8 B = 512 KiB [DERIVED ADR 0024 from ADR 0019 L15] |
| BS1 | Building session on W-SB, a recorded session file replayed through vxe: strokes (walls, paths, steep paths, towers, a closed wall loop, paths crossing and ending on walls), carve-tool edits, edits during generation and slicing, undo and redo, builder and free camera with mode switches (ADR 0024 §19) | length set by its session file |
| BS2 | BS1's content on W-SB's terrain through vx-world and vx-io under physics, plus destruction tools, a support removed so that what it held collapses, rubble, building onto rubble, repair and rebuild, `SetFocus` switches, and the character walking through doors, up stairs and over rubble in third and first person (ADR 0024 §20) | length set by its scenario file |
| BS3 | A session in the M9 demo world: walking through the city, building near a castle, planned structures entering the simulation window, destruction and rebuilding (ADR 0024 §21) | length set by its scenario file; world extent set by the world-plan ADR |
| BS-TOY | Toy session for DE-1: the hammer, the catapult and explosive barrels against built structures on W-SB's terrain under physics (ADR 0024 §10.1) | length set by its scenario file |

Other fixtures named by gates:

- **03's building:** 12.49 M voxels, 27,648 bricks, ≈ 27.6 k BCG nodes [MEAS r03].
- **B-FRAME-1:** 03's scripted demolition of a 10-building block.
- **Masonry fixtures** (ADR 0023 §7; B-REP-MASONRY, AD-5), all with the default presets: at M3b,
  bare ashlar walls 20, 40 and 60 cm thick, a generated roof with its deck (with a GX-4 leak
  check) and the castle fixture as far as vx-build v0 realises it (ADR 0024 §19); a snow-capped
  wall top, a plastered wall with peeled patches, a wall with a window opening and a plank wall
  when vx-build realises them, by the M5 exit at the latest.
- **Castle fixture** (ADR 0023 §12): a castle design on a spur, realised by vx-build (ADR 0024),
  used by B-REP-MASONRY, the CI stand test and as an extra data point for DS4 and PH-7, and as a
  fixed design by AD-14 on W-VISTA from M2; the pre-registered fixtures and rules do not change.
- **Penumbra fixture** (ADR 0023, AD-2): a 35 cm post on paving under a clear-day sun.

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
| G-G1 | lighting and atmosphere technology (the look is G-G8) | G-A1 | no graphical editor required |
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
| G-M6 | multiple genres | G-G8 | art direction and world reference: a Tiny Glade-style look as style data, on an open world in the spirit of the Elden Ring reference (castles, landscapes), at human scale (AGENTS.md §1; ADR 0023) |
| G-M7 | procedural worlds | G-M8 | flagship demo: a cozy building-and-destruction sandbox (ADR 0024) |

---

## 4. Criteria

Columns:

- **Ev** is the evidence class and **Where** is where the criterion can be checked (§1.5).
- **Here** marks whether agents in this container can verify it: Y / P / N.
- **Gate** is the benchmark or milestone gate that checks it (SYN §3.2–§3.3, §6; ADR 0024 §19–§22
  for M3b, M4b and M9).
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
| PF-11 | G-P1, G-P6, G-G8 | Primary trace P3, p99, SC1–SC5 incl. W-TG-L and W-VISTA horizon views (W-VISTA: ADR 0023) | ≤ 3.0 ms at 720p | ≤ 2.0 ms at 1080p | — (P3 alloc 1.0 ms, PF-5) | c | g | N | B1 (M8). On failure, 02 §8 item 1 fallbacks in order: lower internal resolution, larger κ, checkerboard tracing (N6), then a raster LOD path | not yet measured |
| PF-12 | G-G1, G-G5, G-G8 | Total lighting + atmosphere + post per frame, including the default look's depth of field, look transform, region LUT blending and dithering (ADR 0023), at every time-of-day keyframe of the default look including golden hour and on W-VISTA, with ADR 0023 §6.1's per-tier allocation and pre-registered degradation order (HIGH-120 without depth of field until B-L6 measures it). The LOW and MID golden-hour pass is unproven until B-L8 | ≤ 3.6 ms | ≤ 5.1 ms | ≤ 5.4 ms; HIGH-120 ≤ 3.0 ms | c | g | N | B-L6 (M8) [ALLOC r07] | not yet measured |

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
| ME-3 | G-P2, G-P5 | Resident geometry + material, accounting R (chunk entries plus node blobs; ADR 0026 L42): bytes per surface voxel and bytes per 2.5 cm column; both must hold (W-LIT scenes: per surface voxel only, ADR 0028 L54) | ≤ 3.0 B; ≤ 16 B | same | same | a | c | Y | B-REP-1 / B-REP-LIT: within 1.5× of 01 Table A in either direction (accounting T per surface voxel; ADR 0028 L52), or the VRAM budgets are re-derived; the harness's `table_a_1_5x` checks only the upper side: from B-0013 on, `table_a_1_5x_two_sided` gives the verdict, and earlier records report both readings, the two-sided one being the verdict | **fails** on W-TG (4.187 B; 20.89 B), W-RUB-M1 (4.016 B; 21.22 B) and W-TG-L (5.495 B; 20.05 B), passes on W-CITY (2.593 B; 10.23 B) [MEAS B-0009]; the 1.5× rule fails on W-CITY and W-TG-L (above, under either reading), so the budgets are re-derived (ADR 0027, reserved); B-REP-LIT [MEAS B-0011], on three exterior scenes, judged per surface voxel only (ADR 0028 L54): R 1.548 / 1.425 / 1.223 B on W-LIT-FORT / W-LIT-CLIFF / W-LIT-FACADE, under 3.0 B but lower bounds that alone cannot show the budget sufficient (L55); per column context only (3.10 / 2.24 / 3.32 B per extent column, 11.81 / 3.81 / 48.05 B per occupied column); T is 1.214× / 0.418× / 0.960× Table A, the cliff outside the two-sided band, below (L52); B-REP-LIT [MEAS B-0013] on an interior and a Bistro region, judged per surface voxel only (L54; ADR 0030 L62): R 1.338 / 1.614 B on W-LIT-BATH / W-LIT-BISTRO, under 3.0 B, lower bounds (L55); T 1.048× / 1.280× Table A's buildings scene, inside the band (L52); the interior part of gate 3 is met (ADR 0030 L61), and the comparison with published numbers stays open (L53; ADR 0030 L64) |
| ME-4 | G-P5 | RSS slope after warm-up, 30 min of DS5 + ST1 | ≤ 1 MB/min | same | same | a | c | Y | B-MEM-1 | not yet measured |
| ME-5 | G-P1 | Heap allocations per steady-state frame on the main thread | 0 in hot loops; p99 ≤ 16 | same | same | a | c | Y | counting allocator | not yet measured |
| ME-6 | G-P5, G-G8 | Weathering and attribute planes (ADR 0023 §7.1): resident bytes per surface voxel on W-TG, W-CITY, DS4 after fire and an ADR 0024 BS2 session rained on and walked on | all: ≤ 0.5 B [ALLOC ADR 0023; dense packed layouts 0.375–0.500 B, DERIVED ADR 0023] | all | all | a | c | Y | M4 (age and soot planes); every field by M9 (M4b+ track) | not yet measured |

Notes:

- ME-1 to ME-5 are [ALLOC r07 §2.2]; ME-1 and ME-2 are restated in SYN §5.4.
- ME-3 rests on 01's 1.1–2.9 B per surface voxel and 7–16 B per 2.5 cm column [MEAS r01].
- ME-3's method (ADR 0026 L42, L44): accounting R, both rules on every filled-world fixture
  (W-LIT: ADR 0028 L54); the 1.5× gate uses accounting T per surface voxel against the matching
  Table A scene. B-REP-1's "VRAM at the LOD 0 window" is ring 0 of `ClipmapRings` per tier
  preset around the eye (ADR 0007), not the simulation window; B-0009 Table 3 measured it at
  19.82–23.54 B per column on the W-TG family and 9.97–10.43 B on W-CITY. ME-3's thresholds stand
  until ADR 0027.
- ME-3's method after B-0011 (ADR 0028 L52, L54, L55): the 1.5× rule is two-sided (a ratio to
  Table A between 1 / 1.5 and 1.5) on every fixture; the per-column rule is judged on the
  filled-world fixtures (W-TG, W-RUB-M1, W-CITY, W-TG-L), and on the W-LIT scenes (kits and scans
  without ground) ME-3 is judged per surface voxel only, with per-column values as context, never
  as a pass. W-LIT bytes per surface voxel are lower bounds for the same geometry: they may show
  that a budget is exceeded, never alone that it is sufficient. A W-LIT region with ground is not
  a filled-world fixture either: filled means every column of the extent is occupied (ADR 0030
  L62; W-LIT-BISTRO occupies 0.690 of its columns).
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
| ST-7 | G-P7 | No loading screen (ADR 0024 §14.2): (i) frames presented before the first world frame; (ii) coarse-before-fine residency order violations; (iii) full-screen fades during load, fast travel or mode changes; (iv) frames from the first world frame to player control | (i) 0; (ii) 0; (iii) each ≤ 500 ms [ALLOC ADR 0024, matching ST-3's 0.5 s first coarse frame]; (iv) reported, threshold set at M8 with ST-4 | same | same | a | c, l | Y: (i)–(iii) | M4b+ (first cut); M9 | not yet measured |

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
- **DE-2 during fades** (ADR 0024 §16): DE-2 applies from the first presented frame. A higher cap
  during fades or fast travel is allowed on a tier only where PF-1 and PF-2 hold during the fade
  (owner runs, HM-7, and M8); otherwise DE-2 holds and the coarse fill is slower: for 1,200 MB
  uncompressed, 2.50 / 1.25 / 0.625 s on LOW / MID / HIGH [DERIVED ADR 0024].
- **Paced construction** (ADR 0024 §8): for a `Place` op admitted with a declared slice schedule,
  the first visible change stays ≤ 2 frames and every slice applies within 2 ticks of its
  scheduled tick when the build quota does not bind [ALLOC ADR 0024]; the declared schedule
  replaces the 30-tick bulk bound for that op, and DE-3 counts from its first slice (waits
  before it are on the wait meter, ADR 0024 §11). Unpaced edits keep ≤ 30 ticks from admission.
  This amends ADR 0019 L13 in part. Proposed until B-ANIM-PLACE (M4b+) and PL-2 (ADR 0024
  header).

### 4.5 Graphics

| Id | Goal | Metric | LOW | MID | HIGH | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|---|---|
| GX-1 | G-G2, G-E2 | Integer render outputs vs the `vx-raycast` CPU twin, decoded to world voxel coordinates (VB voxel id, face, hit mask), at `LP_NUM_THREADS` 1 and 4 with pinned `GALLIUM_OVERRIDE_CPU_CAPS`. 2²⁰ rays per view on W-TG, W-CITY, W-RUB, incl. axis-aligned rays from integer and half-integer origins | all: Class I 0 mismatches; Class F 0 mismatches outside oracle ties; oracle false-accept rate 0 | all | all | a | l | Y | B-ORACLE-1 (M3 gate 1); M1 gate 2: every traversal mode vs mode V, 0 hit mismatches | not yet measured on lavapipe (M3); M1 gate 2 and B-ORACLE-1's CPU half pass on the four M1 fixtures [MEAS B-0007] |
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
| GX-12 | G-G1, G-G5, G-G8 | Response to sun motion (ADR 0023 §6 item 14): (i) frames between a `SunState` change in the epoch and the direct sun and sky changing; (ii) sun-map angular lag during a sweep; (iii) frames until bounce is within 10% after a sweep stops; (iv) FLIP at sweep keyframes against converged references | (i) 0; (ii) ≤ 1× the style sun angular radius [ALLOC ADR 0023]; (iii) ≤ 30 (GX-5's values); (iv) τ **TODO(threshold)**: B-ARCH-9 | (iii) ≤ 20; others as LOW | (iii) ≤ 15; others as LOW | a | l | Y ((iv) once τ is set) | M5 | not yet measured |
| GX-13 | G-G8, G-G2 | No visible LOD pop-in (ADR 0023 §12 item 8): on every hero path, a static-world pass with wind, animation and particles off counts the 32 × 32 px tiles whose reprojected residual exceeds τ_pop, whether or not a transition was logged; pool coarsening, VSRC tile LOD changes, the edge-wear window switch (ADR 0023 §8 item 7) and the sway fade (ADR 0023 §9) count | all: 0 pops above τ_pop per path; τ_pop **TODO(threshold)**: B-LOD-POP (M5) calibrates it (0 false positives on transition-free paths, ≥ 95% detection of injected switches at the visibility threshold) | all | all | a | l | Y (once τ_pop is set) | M5 (calibration); M8 (display resolution); ADR 0024's HM-3 | not yet measured |
| GX-14 | G-G1, G-G6, G-G8 | Cloud-shadow consistency (ADR 0023 §6 item 16): irradiance ratio across a cloud edge on surfaces, VSRC, froxels, particles and the path tracer against the map's transmittance ratio | all: within 5% on every consumer [ALLOC ADR 0023] | all | all | a | l | Y | M5 | not yet measured |
| GX-15 | G-G1, G-G5 | Media and particle leaks (ADR 0023 §6 item 15): froxel in-scattering and motes behind 1-, 2- and 3-voxel walls at every sub-cell offset | all: ≤ 10⁻³ of the beam (GX-4's value) | all | all | a | l | Y | M5 | not yet measured |
| GX-16 | G-G7, G-E2 | Photo mode (ADR 0023 §6 item 18): path-traced accumulation against `render.pathtrace_ref` for the same seed and spp; hash lanes after a photo session; resume; cosmetic effects while t is frozen (ADR 0023 §1.1) | all: hash-equal; 0 lane differences; resume bit-identical; 0 cosmetic changes | all | all | a | l, c | Y | M5 | not yet measured |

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
- GX-1's captures run with placement motion, settles and sway off; moving units are covered by
  PL-2 (ADR 0024 §8.1).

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
| DT-9 | G-E2 | Foundations: `dmath`, RNG and hash goldens across `x86-64-v3` and AVX-512 builds; `vx-jobs` ordered combine over 1,000 runs with 1–7 workers and schedule fuzzing, with work actually run in parallel (ADR 0026 L49) | exact; 1 bit pattern, equal to the sequential reference | a | c | Y | M0 gates 2 and 3 | met on this Linux VM: goldens exact across the five gate builds [MEAS B-0003]; 1 bit pattern over 1,000 processes, equal to the sequential reference, with worker chunks run [MEAS B-0004] |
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

AU-3 additions (ADR 0024 Appendix A; thresholds [ALLOC ADR 0024]; ADR 0016's M6 revision adopts
or replaces them):

| Gate | Applies to | Threshold |
|---|---|---|
| G-SPEED | scrapes, rolling | excitation band centroid against slip speed on a speed sweep: one octave ± 1/6 octave per doubling of speed |
| G-SCRAPE | scrapes | level against speed vs the white-box prediction from logged values: ±1.5 dB |
| G-CREAK | creak | crackle onset rate within ±10 % of the rate from the logged d(damage)/dt; first creak ≥ 0.3 s before the first fracture on the reference slow-failure scene; creak before fracture in 100 % of collapse scenes |
| G-PERIOD | scrapes over joints, fences, colonnades (amends R1) | after removing the geometry-implied period v ÷ s, D_shape ≥ 3 dB for ≥ 90 % of pairs |
| S2′ | creak and squeal (amends S2) | S2 does not apply; TODO(threshold): the recording programme sets the bound |
| G-AVSYNC | construction, toys, footsteps | the absolute difference between the visual seat time and t_seat ≤ 1 frame, offline and integer-exact; the audio side is X2 (≤ 48 samples, 1.00 ms [DERIVED ADR 0024]); end-to-end latency from owner runs reported for information only |
| G-REV | undo, slow-motion replay | normalised cross-correlation of the undo render against the time-reversed removal render ≤ 0.2 |
| G-CONSTRUCT | construction | one `construction` event per seated unit or the documented aggregation (≤ 6 individually rendered events per second per element); counts reconcile exactly |
| G-REPEAT | every class | no pair of events of one class within 60 s with a normalised cross-correlation ≥ 0.9 over 120 ms |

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

### 4.11 Art direction and world reference (G-G8; ADR 0023)

The look's verdict is the owner's (AD-8); AD-1 to AD-5 and AD-9 to AD-14 are necessary gates and
AD-6 is advisory (ADR 0023 §3). M3b, RV-1 and SB-19 are ADR 0024's. GX-12 to GX-16 are in §4.5
and ME-6 in §4.2.

| Id | Goal | Metric | LOW | MID | HIGH | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|---|---|
| AD-1 | G-G8 | Invariant image gates on every SC-ART capture of a default-look preset (ADR 0023 §3.2): (i) NaN or Inf pixels in the HDR target; (ii) clipped-white share (minimum sRGB channel ≥ 250/255) outside the sun-disc and emissive masks; (iii) circle of confusion (CoC) from the preset's lens parameters, read from the CoC AOV (ADR 0023 §3.2): (iii-a) on named subjects: vista presets at depths ≥ 2 m; third-person presets on the character; first-person presets at the depth under the screen centre; builder presets on the object being edited (the pivot); eye-level presets (third and first person, and photo poses entered from them) also on the active tool target, if any; (iii-b) eye-level presets over the whole frame: the CoC radius ÷ screen height and the lens's far asymptote a; (iv) DoF scope: every preset outside the builder view has a focal-plane tilt of 0 (preset data) | all: (i) 0; (ii) ≤ 0.01% [ALLOC ADR 0023; reference 0.0 in every shot, below R-VA's 0.0005% rounding limit, MEAS R-VA]; (iii-a) ≤ 0.5 px on each named subject [ALLOC ADR 0023]; (iii-b) CoC radius ÷ screen height ≤ `dof.eye.coc_max_over_h` everywhere in the frame (default 0.003, never above 0.003) and a ≤ `dof.eye.coc_far_over_h` (default 0.001, never above the frame cap) [ALLOC ADR 0023; the cap from MEAS R-OI §3.2]; (iv) 0 presets | all | all | a | c, l | Y | `art_stats` and preset lint on SC-ART (nightly; M5) | not yet measured |
| AD-2 | G-G1, G-G8 | Style never masks correctness: GX-2 to GX-8, GX-11 (B-SMOOTH, style scenes included), B-LOD-MAT and ADR 0024's sandbox goldens (SB-5, B-GOLD-SB) run with the neutral record (ADR 0023 §1); every style parameter that changes light transport (sun angular radius, sky, cloud, fog, emitter colour) is also passed to `render.pathtrace_ref`; on the penumbra fixture, the 10–90% penumbra width grows with occluder distance | all: 0 exemptions; 0 parameters missing from the reference; far ÷ near width > 1 | all | all | a | l | Y | B-L-correctness (M5 gate 1); penumbra fixture (M5) | not yet measured |
| AD-3 | G-G8, G-A5, G-E2 | Style as data: every style parameter (ADR 0023 §14) has a `vx-reflect` schema and hot-reloads; a presentation-only style change leaves the simulation state hashes of a DS1 replay unchanged; a building-rule style change changes `build_rules_hash` and a generator style change changes `gen_hash`; time of day, weather and season change only through journaled commands; every style record round-trips through VXP `config.get` / `config.set` | all: 100%; 0 hash changes; 100%; 0 unjournaled changes; 100% | all | all | a | c, l | Y | schema coverage, reload and replay-pair tests (M5); VXP round trip (M7, with `vx-ctl`) | not yet measured |
| AD-4 | G-G8, G-G4 | Realised element sizes on SC-ART-1 to SC-ART-7 and the masonry fixtures: every piece inside its preset's declared ranges (ADR 0023 §4); roof tiles and planks ≥ 2 voxels thick, on closed decks and backings; rotation jitter 0 until O7's method is adopted (ADR 0023 §7); `MaterialId` bands and every declared covers / separates pair (ADR 0023 §8); functional dimensions from ADR 0024's character data; the default builder preset's focal plane inside the tier's LOD0 ring (ADR 0023 §4); building proportions outside ADR 0023 §13's door-height band are reported, never failed | all: 0 violations | all | all | a | c | Y | vx-build rule lint (M3b); SC-ART (M5) | not yet measured |
| AD-5 | G-G8, G-P5 | ME-3 on the masonry wall and castle fixtures with the default presets, finish, opening and snow cases included (B-REP-MASONRY, ADR 0023 §7) | ME-3 unchanged: ≤ 3.0 B per surface voxel; ≤ 16 B per column | same | same | a | c | Y | B-REP-MASONRY (M3b; finish, opening, plank and snow cases when realised, by the M5 exit) | not yet measured |
| AD-6 | G-G8 | Advisory style report on every SC-ART capture: ADR 0023 §3.4 bands (screenshot, timelapse phase and canopy-silhouette bands) and ADR 0023 §3.4's owner-reference values (printed beside each statistic, never flagged); P3 sign flags: clear day, mean OKLab b of sun-visible minus sun-occluded pixels of the same `MaterialId` (AOVs), averaged over materials with ≥ 1,000 pixels in both sets, flagged if ≤ 0; night, best 90° hue-window share of chromatic pixels (C ≥ 0.03), flagged if < 0.80; drift against the owner-approved baseline. Flagged or drifted captures go to AD-8; nothing fails | 100% of captures reported; flag limits [ALLOC ADR 0023]; drift tolerance **TODO** (set at the first full AD-8 review (M5 exit)) | same | same | a | l | Y (report); the verdict is AD-8's | `art_stats` (nightly; M5) | not yet measured |
| AD-7 | G-G8 | Originality: (i) every image under `docs/art/` has provenance JSON and none is derived from reference material; (ii) a denylist lint for reference proper nouns over material, preset, building-rule, generator and player-facing text data; (iii) owner originality review of every SC-ART render at each AD-8 review, and per release of a region preset, the world castle rules and the building kit (vx-build's masonry, roof, timber and window rules): "Would a player who knows either game recognise a specific place, asset, building, kit piece or screen?"; (iv) palette provenance: every albedo, emission and grade colour of the default presets records its source (a cited measured real-material albedo, or an OKLCh rule); `material_lint` flags, without failing, any default-preset colour within ΔE_OK 0.02 of a reference `dominant_colours` entry (R-VA's store shots and R-OI's four owner reference frames) | (i) 100%, 0 derived; (ii) 0 hits; (iii) "no", recorded; (iv) 100% sourced, flags reviewed in (iii) [ALLOC ADR 0023: ΔE_OK 0.02] | same | same | a; c | c; h | P: (i), (ii), (iv) Y; (iii) N | provenance, denylist and palette lints (M3b); owner review (M5, M9) | not yet measured |
| AD-8 | G-G8 | Owner look review of SC-ART-1 to SC-ART-13 and the hero paths of ADR 0023 §17 item 1: committed PNG renders and a live run on the owner's RTX 4080, the final judge (AGENTS.md §1, feature-list item 20); the iGPU run is optional and informative (ADR 0023 §17); verdict per scene or path: accept, or revise with notes | all scenes and paths accepted by M9 | same | same | c | h | N | a review, not an exit gate before M9: M3b (form only); the first full review at the M5 exit (static SC-ART scenes, HP-1, HP-6); RV-1 (HP-2, HP-8, HP-9, SC-ART-11 to -13); M9 (final, within ADR 0024's owner playtest SB-19); a "revise" verdict creates work items closed before M9 | not yet measured |
| AD-9 | G-G8, G-G1 | (i) Aerial perspective layering (ADR 0023 §12 item 12): ridge-to-sky contrast of identical generated ridges at 0.5, 1, 2, 5 and 10 km (up to the tier's view distance), at the noon and golden-hour keyframes; (ii) view distance (ADR 0023 §12 item 8): on W-VISTA's static horizon views, the farthest ring resident and drawn, per tier | all: (i) monotone decrease, 0 inversions; (ii) equal to the tier's ring count recorded by the vista and residency ADR (**TODO(threshold)**: B-RES and B-FAR, M2 exit; the M8 tier-preset ADR sets the final counts), 0 rings short | all | all | a | l | Y | lavapipe runs: (i) M5; (ii) M5 with the M2 counts, M8 with the final counts | not yet measured |
| AD-10 | G-G8, G-D5 | Weathering fixtures (ADR 0023 §7.1): soot (SC-ART-12): soot > 0 only on cells whose air cell exceeded T_soot, 0 elsewhere, char count equal to the ledger's combustion booking; greening (SC-ART-13): freshness 1 at age 0, moss weight ≥ 0.9 × the material's moss at ≥ 5 τ_green on up-facing mossable rubble, weights monotone in age; wetness (SC-ART-11; one specification with ADR 0024's PL-22): 0 wet sheltered cells inside the simulation window after the stated refresh latency, and beyond it the GPU value equals the CPU D function within Class F tolerance; planes round-trip a checkpoint exactly, including the age sweep past the wrap | all: every assertion passes [ALLOC ADR 0023: 0.9] | all | all | a | l, c | Y | planes at M4 (exit 9); freshness and moss M5; soot, rubble and wetness RV-1 | not yet measured |
| AD-11 | G-G8, G-E2 | Living-world bounds (ADR 0023 §9, ADR 0023 §10): sway ≤ A_max and 0 beyond the fade ring k_sway, only on `foliage` voxels; every cosmetic work meter ≤ its cap; ambient life absent from hash lanes (DT-6); 0 cosmetic pieces inside solid voxels; every cosmetic effect a function of t and stable ids (ADR 0023 §1.1: two runs with one presentation schedule are hash-equal) | all: every bound holds; A_max 1 voxel (grass), 2 voxels (canopy) [ALLOC ADR 0023] | all | all | a | l, c | Y | M5 | not yet measured |
| AD-12 | G-G8 | Per-camera DoF (ADR 0023 §5): CoC on AD-1 (iii-a)'s subjects in third person (the character), first person (the depth under the screen centre), vista (depths ≥ 2 m) and the default photo poses below θ_min (the subjects of the view each is entered from), and on the active tool target in eye-level views; the free camera (DoF off: every depth); eye-level presets (third and first person, and photo poses entered from them): AD-1 (iii-b)'s CoC radius ÷ screen height over the frame and far asymptote a; builder CoC radius ÷ screen height inside the preset's band | all: subjects and the free camera ≤ 0.5 px (AD-1 (iii-a)); eye-level frame ≤ `dof.eye.coc_max_over_h` (default 0.003, never above 0.003) and a ≤ `dof.eye.coc_far_over_h` (default 0.001) (AD-1 (iii-b)) [ALLOC ADR 0023; the cap from MEAS R-OI §3.2]; builder band set at the first full AD-8 review (M5 exit) | all | all | a | l | Y | M5 | not yet measured |
| AD-13 | G-G8 | Living-world and material presence (ADR 0023 §6, ADR 0023 §7, ADR 0023 §8, ADR 0023 §9, ADR 0023 §10): (i) p50 foliage displacement with wind on in HP-1 and HP-6; (ii) lit motes in view in SC-ART-10; (iii) in-scattered luminance inside the shaft ÷ beside it in SC-ART-10; (iv) frames with a bird flock on screen in HP-1 and HP-3; (v) frames with pollen, in every region preset with a flowering material; (vi) per-voxel colour variation on SC-ART-1, in the base-albedo debug view at LOD0 (render record plus `albedo_var`; no light, no weathering): the standard deviation of OKLab L over the pixels of each tint variant (`MaterialId`), and that of the variants' mean L within one `phys_class` (classes with ≥ 2 variants); (vii) soft worn edges on SC-ART-1, in the edge-wear debug view (P4's wear weight): its mean over convex-edge pixels (quoin arrises and plaster peel reveals included) minus its mean over flat-face pixels of the same `MaterialId`; (viii) frames with chimney or fire smoke in view in HP-1 and on SC-ART-12's capture path | all: (i) ≥ 0.5 voxel; (ii) ≥ 100; (iii) ≥ 1.5×; (iv), (v), (viii) ≥ 50 % [ALLOC ADR 0023; confirmed or replaced at the first full AD-8 review]; (vi) within-variant > 0 and below between-variant; (vii) > 0 [ALLOC ADR 0023]; magnitudes of (vi) and (vii) **TODO(threshold)**: the first full AD-8 review (M5 exit), with R-OI's roof tiles as an input to (vi) (between-tile L sd 0.025, an upper bound on albedo variation, 14.24× the within-tile 0.0017, a lower bound) [MEAS R-OI §3.1] | all | all | a | l | Y | M5 ((i)–(iii), (v)–(vii)); RV-1 ((iv) on HP-3; (viii)) | not yet measured |
| AD-14 | G-G8 | Castle siting (ADR 0023 §12 item 6): every landmark castle on W-VISTA and in the M9 world plan has a terrain drop within a distance of its wall footprint and is sky-backed from its declared vista points | all: drop ≥ 20 m within 30 m [ALLOC ADR 0023]; 0 violations | all | all | a | c | Y | M2 (W-VISTA's fixture castle); M9 (world plan) | not yet measured |

Notes:

- **Eye-level depth of field** (the owner's ruling after ADR 0023 revision 3, 2026-12-16; AGENTS.md
  §1: "eye-level blur is fine, keep it subtle"; decided in ADR 0023 revision 4 §5): AD-1 (iii-b) and
  AD-12 cap the CoC radius ÷ screen height of eye-level frames at `dof.eye.coc_max_over_h` (default
  0.003, never above 0.003, from the owner's reference images, R-OI) and the far asymptote at
  `dof.eye.coc_far_over_h` (default 0.001, the lead's choice; R-OI's far rule gives 0.002, kept as a
  sweep point); the character and the active tool target stay ≤ 0.5 px (AD-1 (iii-a)); AD-1 (iv) is
  unchanged, so tilt-shift stays in the builder view only. The defaults are set at the first full
  AD-8 review from B-DOF-EYE's sweep.
- AD-1 (ii)'s 0.01% is an allocation twenty times R-VA's rounding limit [DERIVED ADR 0023:
  0.01 ÷ 0.0005]: specular glints on wet or metal voxels may clip legitimately. AD-1 (iii-a)'s
  0.5 px is an allocation, not a measured threshold, and the single no-DoF threshold: AD-12 and
  photo mode use it too. Until characters exist (ADR 0024: M4b), third-person presets focus on a
  static proxy body of character size. AD-1 (iv) enforces AGENTS.md §1 feature-list item 5
  (tilt-shift only in the overhead builder view); photo presets count as presets of the view
  they are entered from.
- AD-6's P3 flags encode a taste (P3's warm key and single-hue night, ADR 0023 §2), so they flag
  and never fail; the owner's AD-8 verdict decides. They say nothing about which hues. The
  advisory bands are ADR 0023 §3.4: the reference shots' measured extremes and the timelapse's
  phase bands, rounded outward [MEAS R-VA; MEAS R-TB; DERIVED ADR 0023]. AD-6's flag limits and
  AD-7 (iv)'s ΔE_OK 0.02 are [ALLOC ADR 0023].
- AD-2's penumbra fixture is in §2. "Clear-day" scenes have the sun above the horizon and the
  simulated weather "clear"; golden-hour keyframes count. "Night" scenes have the sun below the
  horizon.
- AD-4 checks rule self-consistency, not beauty. AD-5 is ME-3 itself on new fixtures; it adds no
  threshold.
- AD-8 at M3b reviews form and building rules only (M3b has direct sun and no post); at M9 it is
  part of ADR 0024's SB-19. Acceptance of every scene and path is required at M9, because M9's
  gate names every criterion (SYN §6). The objective checks are necessary gates; the owner's
  verdict is the final gate and may reject a scene or path whose metrics pass.
- AD-10 to AD-14's thresholds are [ALLOC ADR 0023]. AD-13's counts make "present" testable and
  are confirmed or replaced at the first full AD-8 review (M5 exit); AD-11 bounds the same
  effects from above. AD-13 (vi) and (vii) read `vx-render` debug views, so shading alone cannot
  pass them. AD-9 (ii)'s ring counts come from B-RES and B-FAR (M2 exit) and the M8 tier-preset
  ADR.

### 4.12 Flagship demo sandbox (G-M8; ADR 0024)

| Id | Goal | Metric | Threshold (all tiers) | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|
| SB-1 | G-M8, G-E2 | Sandbox determinism: per-tick hash lanes, the design lane included, on BS1 (M3b), BS2 (M4b) and BS3 (M9) at 1, 2, 3 and 7 workers with schedule fuzzing, debug and release, replayed from the journal | 100% equal | a | c | Y | B-BUILD-1 (M3b gate 1; M4b gate 6; M9 gate 1) | not yet measured |
| SB-2 | G-M8, G-A3 | Building generator over 10⁴ random clamped designs, full and coarse (ghost) modes: (i) realisation against a per-voxel reference evaluation of the same rules (AGENTS.md rule 3); (ii) a region realised alone against the same region cut from the whole realisation; (iii) totality: no panic, no invalid op, every `Place` op one element and ≤ 64 k bricks counted over every brick it writes (bricks(R) ∪ bricks(R′) for a merge, bricks(R) ∪ bricks(R″) for an undo), over 10⁴ random edits and undos | 0 mismatches; 0 panics; 0 invalid or oversized ops | a | c | Y | M3b gate 2 | not yet measured |
| SB-3 | G-M8, G-D8 | `EditOp::Place` in both modes against the dense reference over 10⁶ random ops, as M1 gate 1 does for `Carve` and `Fill`; `IfEquals` compares material and the loose flag | 0 mismatches; per-slice mass deltas exact | a | c | Y | M3b gate 3 | not yet measured |
| SB-4 | G-M8 | Rule tests over a rule corpus kept in the repository: doors where a path crosses a wall or ends on its footprint at ground level, with clear width and height from the character record; stairs where a path's slope exceeds the maximum walkable slope, with risers ≤ the style's maximum riser, a stage-0 value of the character record below 25 cm until the character ADR cites a cap (ADR 0024 §7 rule 12; PL-12); every raised walkable element (wall walk, tower top) reachable from the ground by stairs or a ramp (the access rule, ADR 0024 §7 rule 7); tower radial roofs; convex hip roofs equal to the lower envelope of edge planes; non-convex straight-skeleton roofs once implemented (flat-roof stub in M3b); footings reach the first non-loose voxel; pier spacing ≤ the style's maximum span; every bed joint in a voxel layer with y ≡ 7 (mod 8); perpends not contiguous across courses; static clearances from the recorded character values (B-WALK-1, static part) | 0 failures | a | c | Y | M3b gate 4 | not yet measured |
| SB-5 | G-M8, G-E2 | Sandbox goldens under GX-2's golden key and rule: BS1 views (builder and free camera, ghost overlay) at M3b; BS2 third- and first-person views with rubble at M4b | identical hash; hash change without an ADR fails; FLIP p99 > 0.05 fails | a | c, l | Y | B-GOLD-SB (M3b gate 5; M4b gate 8) | not yet measured |
| SB-6 | G-M8, G-A2 | Interactive path: (i) a recorded platform-event stream, each event stamped with the frame and tick at which the UI consumed it, replayed through the platform trait with every clock read replaced by the recorded stamps (B-INPUT-1); (ii) a windowed smoke test under Xvfb on lavapipe, the last frame presented at interpolation factor 1 against the headless capture of the same tick (B-WIN-1) | (i) byte-identical journal and equal hash lanes; (ii) ≥ 600 frames presented, 0 errors from wgpu's error scopes and, where the Khronos validation layer is installed, 0 layer errors; FLIP p99 ≤ 0.05 | a | c, l | Y | M3b gate 6 | not yet measured |
| SB-7 | G-M8, G-E2 | Camera independence: DT-6 (i) on BS1 and BS2 with each camera mode (builder and free; third and first person from M4b), the same journal (`SetFocus` commands included) and a mode switch every 60 ticks | hash lanes equal | a | c | Y | B-CAM-1 (M3b gate 7; M4b gate 6) | not yet measured |
| SB-8 | G-M8, G-D8 | Construction cost: instructions (Ev a) and relative time (Ev b) per engine brick to generate and place a wall, a tower and a roof, and the ghost job's cost and latency from input to ghost; sizes the build quota and the unit costs | records from M3b; threshold **TODO**, set with G-D8's throughput threshold in M4 (ADR 0019 L26) | a, b | c | P: records here; core-ms unvalidated (CAL-1) | B-BUILD-2 (M3b gate 9; M4b gate 9) | not yet measured |
| SB-9 | G-M8, G-D8 | Undo: `Add` then `Undo` with no other event in the op's region; `Redo` after it; an `Undo` issued while the op is still slicing; footings over loose rubble through `ReplaceLoose`, then `Undo`; two sources editing one element (undo only while the op is the latest on each element it touched) | `content_hash` and the live design hash restored exactly (the captured loose voxels included); `Redo` restores the post-`Add` hashes; cancelled slices compensated exactly; with another event in the region, the three-way merge result equals SB-10's reference | a | c | Y | B-BUILD-6 (M3b gate 8; M4b gate 6) | not yet measured |
| SB-10 | G-M8, G-D8, G-D5 | Editing a damaged design: three-way merge (`IfEquals { expected: R }`) against a plain-array reference over random damage: carve damage (M3b); physics damage and baked rubble (M4b). Cases: loose rubble where a pristine voxel was; footings written over loose rubble by `ReplaceLoose`; terrain under a footing carved after placement, then the element edited; a ladder-reinforced element edited and undone (M4b); an element edited after a `SetConfig`; an `Edit` during generation and during slicing; an active body in the way past W_wait (M4b) | 0 mismatches; booked ledger exact (PH-1 = 0) | a | c | Y | B-BUILD-5 (M3b gate 8; M4b gate 6) | not yet measured |
| SB-11 | G-M8, G-D3 | No failure states under physics: over a sweep of the clamped design domain and of the context cases (two elements glued to one structure in the same tick; a stroke onto a structure with a pending damage event; a merge into a wall whose damage grows during verification; footings on loose rubble; the character standing on the element; a stroke onto a structure that is burning or receiving granular write-back every tick, which places within R_max + 1 verifications after the counters settle without delaying other structures' ops), verify-then-place, then the full RBSM f64 reference at the load case (γ_cert and the live load) on every slice prefix and on the result; the share of designs that needed ≥ 1 reinforcement round and the number of re-verifications are reported | 0 failing bonds | a | c | Y | B-BUILD-3 (M4b gate 1) | not yet measured |
| SB-12 | G-M8, G-D3 | Construction order: every slice prefix of every generated `Place` op is connected to an anchor and has 0 L1 and 0 L1.5 failures; the full RBSM f64 reference on every prefix of SB-11's sweep; uses of the named fallback are counted | 0 detachments and 0 L1, L1.5 or reference failures during placement | a | c | Y | B-BUILD-4 (M4b gate 2) | not yet measured |
| SB-13 | G-M8, G-D4 | Joint-following fracture: share of fracture surface area on mortar voxels in masonry walls | ≥ X%, X **TODO** (set by the masonry ADR before B-BUILD-7 runs); PH-1 = 0 | a | c | Y once X is set | B-BUILD-7 (M4b gate 3) | not yet measured |
| SB-14 | G-M8, G-M2 | Character: controller positions per tick against a reference swept-capsule implementation, the T7 depenetration included, also in a column filled by rubble up to the bake limit (B-CHAR-1); traversal of the rule corpus: doors, paths, stairs, rubble up to the step height (B-WALK-1, dynamic part) | positions equal; 0 ticks ending inside solid voxels; every corpus route traversed | a | c | Y | B-CHAR-1, B-WALK-1 (M4b gate 4) | not yet measured |
| SB-15 | G-M8, G-M3 | Sandbox persistence: B-PERSIST-1 on BS2 with the design lane and `build_rules_hash` checked; loading a session recorded with a different `build_rules_hash` | as ST-5: edit loss ≤ 1 s, 100% ledger and state-hash equality over 100 kills at random ticks; the load fails with an error naming both hashes, every time | a | c | Y | B-PERSIST-1 (M4b gate 5) | not yet measured |
| SB-16 | G-M8 | Owner playtest of M3b on the owner's machine with `tools/owner/M3b/` (ADR 0024 §17): build from source, checklist, a recorded session replayed on the same machine; a silent feel review unless M6's A1 phase has delivered (ADR 0024 §15); includes ADR 0023's M3b review (AD-8 at M3b: form and building rules only, not light) | the owner accepts; verdict and notes recorded in STATUS.md; the replay's hash lanes equal; an AD-8 "revise" verdict creates work items and never fails M3b | c | h | N: needs the owner | M3b gate 12 | not yet measured |
| SB-17 | G-M8 | Owner playtest of M4b, as SB-16 with `tools/owner/M4b/` | as SB-16 | c | h | N: needs the owner | M4b gate 11 | not yet measured |
| SB-19 | G-M8 | Owner playtest of the M9 demo, as SB-16, including ADR 0023's final look review (AD-8) and originality review (AD-7 (iii)) | as SB-16; the AD-8 and AD-7 (iii) verdicts recorded | c | h | N: needs the owner | M9 gate 3 | not yet measured |
| SB-20 | G-M8, G-D3 | World structures stand: every planned structure (castle, ruin, city building), certified offline by the world-plan build at G3's load case, entering the simulation window on BS3 | 0 L0 detachments and 0 L1, L1.5 or L2 failures within N ticks of entering; N **TODO** (the world-plan ADR) | a | c | Y once N is set | M9 gate 4 | not yet measured |

| Id | Goal | Metric | LOW | MID | HIGH | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|---|---|
| SB-18 | G-M8, G-P1 | Frame time on BS3 in the demo world: p50 / p99 / p99.9 / max | ≤ 0.75T / T / 1.25T / 2T at 1080p60 | same at 1440p60; same on the 120 Hz preset | same at 4K60; same at 1440p→4K 120 Hz | c | g | N | M9 gate 2, on M8's reference PCs with PF-1's method | not yet measured |

Notes:

- SB-1 to SB-20 come from ADR 0024 (§19–§21 and its Verification table). Thresholds of 0,
  "equal", "exact" or "identical" use no new numbers. 10⁴ designs and edits (SB-2), ≥ 600 frames
  (SB-6) and the 60-tick camera switch (SB-7) are [ALLOC ADR 0024]; SB-2's 64 k-brick op
  envelope is DE-3's; 10⁶ ops (SB-3) is M1 gate 1's count; SB-5's and SB-6's FLIP bound is
  GX-2's; SB-15's thresholds are ST-5's; SB-18's are PF-1's.
- Sessions: BS1 at M3b, BS2 at M4b, BS3 at M9 (§2). M9 gate 1 re-runs every SB criterion on the
  demo build, with BS3 added where a criterion names sessions. M4b re-runs SB-1, SB-5, SB-7, SB-9
  and SB-10 under physics (ADR 0024 §20 gates 6 and 8).
- **Owner gates** (SB-16, SB-17, SB-19) follow ADR 0024 §17: agents prepare
  `tools/owner/<milestone>/` (a PowerShell run script, a checklist and a results template); the
  owner builds from source and returns the checklist answers, session files, a provenance record
  and frame statistics. The owner's machine is not a tier reference (§1.2): its numbers never close
  a tier criterion. A session recorded on Windows and replayed here is a DT-5 data point only.
- "Feel", "cozy" and the look cannot be verified in this container; they are owner verdicts
  (SB-16, SB-17, SB-19).
- **TODO:** SB-8's threshold (with G-D8's throughput threshold, M4, ADR 0019 L26); SB-13's X (the
  masonry ADR); SB-20's N (the world-plan ADR); the build and verification quotas, W_wait, γ_cert
  and the live load (B-BUILD-2, B-BUILD-3, the M4b ADR); R_max (B-BUILD-3, Proposed until
  SB-11); the stage-0 character values and
  clearance margins (before M3b gate 4; the character ADR before M4b); BS1–BS3 lengths (their
  session and scenario files).

### 4.13 Hero moments (G-M8; ADR 0024 §17.1)

| Id | Goal | Metric | Threshold (all tiers) | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|
| HM-1 | G-M8, G-E2 | Every hero path (`HeroPath` HP-1 to HP-10; the owner asked for 5–10) replays with equal hash lanes across two runs and with capture on or off | 100% equal | a | c | Y | M3 gate 6 (traversal-lite path); each path's first milestone; M9 gate 6 | not yet measured |
| HM-2 | G-M8, G-G8 | Image invariants on every captured frame of a hero path: NaN or Inf (AD-1 (i)); clipped-white share outside sun and emissive masks; camera-in-solid frames (the CPU twin checks the near-plane quad's voxels); repeated presented frames (presented index steps by 1, epoch index monotone); stale tiles (masked by a residual noise floor); cosmetic pieces inside solid voxels | clipped share ≤ AD-1 (ii); every other count 0 | a | l, c | Y | M3 gate 6; then every path | not yet measured |
| HM-3 | G-M8, G-G8 | Temporal quality on hero paths: GX-13's pops; GX-6 flicker on slow segments; character penetration into static voxels on walking paths | 0 pops above τ_pop; flicker ≤ τ_f; penetration ≤ SB-14's controller tolerance; TODO(threshold): B-LOD-POP sets τ_pop and M5 sets GX-6's τ_f; values reported until then | a | l | Y once τ_pop and τ_f are set | M5, M9 gate 6 | not yet measured |
| HM-4 | G-M8, G-P1 | Tier frame times per hero path on M8's reference PCs, ≥ 5 replays | PF-1, PF-2 and DE-1 | c | g | N | M8, M9 | not yet measured |
| HM-5 | G-M8, G-M5 | Audio per hero path: AU-3, AU-6 and AU-7 on each path's audio render; WAVs under `docs/audio/` for a human listening pass (agents report metrics only) | as AU-3, AU-6, AU-7 | a | c | Y (objective part) | M6, M9 gate 6 | not yet measured |
| HM-6 | G-M8 | Owner verdict per hero path | the owner accepts each path | c | h | N: needs the owner | SB-17, the M5 review, RV-1, M9 | not yet measured |
| HM-7 | G-M8 | Frame times on the owner's machine (owner machine, not a tier criterion): preset OP-1 (the MID preset at 2560 × 1440, 60 Hz) on the RTX 4080, ≥ 5 replays per path | PF-1: p50 ≤ 12.50 ms, p99 ≤ 16.67, p99.9 ≤ 20.83, max ≤ 33.33; PF-2: p99 of the absolute change of the present interval ≤ 2 ms; DE-1 on HP-4 and HP-5 (event window ± 2 s): p99 ≤ 16.67 ms, max ≤ 25.00, 0 frames above 33.33 [DERIVED ADR 0024 from PF-1's multiples of T at 60 Hz]; never closes a tier criterion | c | g (owner) | N | recorded at M4b (HP-4) and M5 (HP-1, HP-6); gates M9 | not yet measured |

### 4.14 Play and builder feel (G-M8; ADR 0024 §2.1, §23.2)

| Id | Goal | Metric | Threshold (all tiers) | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|
| PL-1 | G-M8 | (6a, 6b, 6d) Placement order and pace over a corpus with doors, arcades, bridges, lowered walls and roofs: (i) the topological wave order; (ii) slice pace when the quota does not bind, roof start after the last course below; (iii) commit-frame readability | (i) 0 violations (every unit's full support set applied before it); (ii) each slice within 2 ticks of its schedule, roof start ≤ 3 ticks, commit to first slice reported; (iii) 0 frames with a unit of the op drawn as neither solid nor ghost | a | c, l | Y | M3b gate 13 (order); M4b (under G3); M9 gate 6 | not yet measured |
| PL-2 | G-M8 | (6a–6d, 7a, 7b) Drawn world against the solid set: the integer visibility buffer decoded to voxels on BS1 and BS2 captures with motion on; the character capsule against solid voxels every tick | 0 mismatches outside listed in-flight units; an in-flight unit displaced ≤ 1 unit height for ≤ 133 ms (masonry, tiles, posts, props) or ≤ one shell (10 cm) for ≤ 700 ms (vegetation); a unit masked for reversed debris ≤ the debris life (≤ 1,000 ms); capsule and solid disjoint | a | l, c | Y | M4b+; M9 gate 6 | not yet measured |
| PL-3 | G-M8 | (6c, 6d, UI) Overshoot from the captured extent | within ±2 percentage points of the data; vegetation data in [5 %, 15 %] and displacement ≤ one shell; stone and timber 0 crossings of the final extent (2-point measurement tolerance); settled within 1 % by the class's declared settle time | a | l | Y | M4b+; M9 gate 6 | not yet measured |
| PL-4 | G-M8 | (7a) Debris on removal | 100 % of materials classified; ≤ 24 pieces per unit; life 0.3–1.0 s; ≤ 25 % of the result occluded at 100 ms and 0 % after the life; 0 pieces inside solid voxels; hash lanes equal with debris on or off; PH-1 = 0 | a | c, l | Y | M4b+; M9 gate 6 | not yet measured |
| PL-5 | G-M8, G-D8 | (7b) Undo plays removal in reverse: (i) SB-9; (ii) reverse slice order; (iii) reversed debris ends on its unit, also under DS destruction load; (iv) G-REV | (i) as SB-9; (ii) 0 violations; (iii) within 1 px; (iv) ≤ 0.2 | a | c, l | Y | M3b (i, ii; reported); M4b+ (iii); M6 (iv); M9 gate 6 | not yet measured |
| PL-6 | G-M8 | (8a) Ghost latency by input replay at 60 and 120 Hz outside DS destruction windows (inside them the lag is reported); (iii) input while ops slice | sample n shown in frame n in ≥ 2 of 3 frames, never more than 1 frame late; 0 frames with the generated end behind the pointer; PF-3 holds; ghost ≤ 1.0 LOW core-ms per frame; PF-9 span unchanged; (iii) 0 input samples dropped or delayed | a | c, l | Y | M3b (reported); M9 gate 6 | not yet measured |
| PL-7 | G-M8 | (8b, 8c) Stroke fitting, soft snapping and smart corners | idempotent; angle snap ±0.5°; exact capture inside r_snap ÷ 3; ≤ 1 voxel Hausdorff across 30–240 Hz resampling; identical commands on SB-6's replay; 10⁴ junction pairs with 0 gaps and 0 overlaps | a | c | Y | M3b gate 14 | not yet measured |
| PL-8 | G-M8 | (8d) UI audit | 0 modal dialogs; 0 menus needed to reach any design parameter; 0 radial menus; 100 % of design parameters reachable by a handle or gesture; fades within ±1 tick of data | a | c | Y | M4b+; M9 gate 6 | not yet measured |
| PL-9 | G-M8, G-D8 | (8e) Unlimited undo | 10⁵ ops then 10⁵ undos restore the empty-design hash; mean entry ≤ 256 B; undo icount at depth 10 and 10⁵ within ±10 % | a | c | Y | M3b (entry size, depth 10³; reported); M4b+ (10⁵); M9 gate 6 | not yet measured |
| PL-10 | G-M8, G-D3 | (8f) No failure states: random gesture sequences, with SB-2, SB-11 and SB-12 | 10⁵ sequences: 0 panics, 0 rejected commands, 0 error states | a | c | Y | M3b gate 15 (build mode); M4b | not yet measured |
| PL-11 | G-M8 | (9a) Doors where paths meet walls | an opening ≥ the clearance at 100 % of ground-level path-wall crossings; detail slices start ≤ 10 ticks after contact; 0 order violations | a | c, l | Y | M3b gate 16 | not yet measured |
| PL-12 | G-M8, G-M2 | (9b) Stairs on slopes: every path segment steeper than the maximum walkable slope becomes stairs | risers < 25 cm until a sourced cap; treads from the character data; 0 violations; 100 % traversed (SB-14); ghost equals the committed result | a | c | Y | M3b (rules, SB-4); M4b (traversal, SB-14); M9 gate 6 | not yet measured |
| PL-13 | G-M8 | (9c) Ivy | SB-1 equal; 0 host and keep-out (door clearance volume) violations; PH-1 = 0; ST-5 equal | a | c | Y | M4b+; M9 gate 6 | not yet measured |
| PL-14 | G-M8 | (9d) Lanterns | realised door-lantern share within ±0.05 of `p_lantern`; spacing within ±1 voxel of the data; emissive core ≥ 2 voxels; GX-4 and GX-8 at M5 | a | c, l | Y | M4b+; M5; M9 gate 6 | not yet measured |
| PL-15 | G-M8, G-M3 | (9e) Paths that wear in | equal across worker counts; monotone counters and exact thresholds; ST-5 equal; ≤ 0.05 LOW core-ms per tick; PH-1 = 0; mean albedo change ≥ ΔE after k walks, TODO(threshold): B-WEAR-1 sets ΔE and k | a | c, l | Y | M4b+; M9 gate 6 | not yet measured |
| PL-16 | G-M8 | (10a–10c) (i) camera nudges; (ii) particle puffs; (iii) synced sound | (i) 100 % within caps, 0 on ordinary placement, 0 in first-person aim, builder default as the owner chose; (ii) ≤ 8 cubelets, life ≤ the animation + 33 ms; (iii) G-AVSYNC | a | c, l | Y | M4b+ (i, ii); M6 and M9 (iii) | not yet measured |
| PL-17 | G-M8 | (11) The swoop from the builder view into third person | timing within ±1 tick of the data; skip within 1 tick; 0 frames with the camera inside solid voxels; ST-1 = 0 during the swoop; depth of field at its end per AD-12 | a | c, l | Y | M4b+; M5; M9 gate 6 | not yet measured |
| PL-18 | G-M8, G-M2 | (12a–12c) Grounded character: (i) foot contact; (ii) lean; (iii) hand contact | (i) ±1 voxel in ≥ 99 % of stance frames, 0 frames deeper than 1 voxel, slide ≤ 1 voxel; (ii) within ±1° of the formula; (iii) ±1 voxel in ≥ 90 % of reach frames, 0 frames deeper than 1 voxel; hash lanes equal with IK off | a | c, l | Y | M4b+ (i, ii); M9 (iii) | not yet measured |
| PL-19 | G-M8, G-P4 | (13a–13c) Destruction toys: hammer, catapult, explosive barrels | equal across worker counts; PH-1 = 0 with booked sources; the aim preview equals the simulated trajectory to first contact; blast law within ±1 %; PH-4's cap holds; DE-1 on BS-TOY (M8) and HM-7 on HP-4 | a | c, g | P: the DE-1 part needs hardware | M4b (hammer); M4b+; M9 gate 6 | not yet measured |
| PL-20 | G-M8, G-D3 | (13d) Collapse driven only by structural integrity: a static audit of removal paths; a progressive-collapse scenario | 0 removal paths outside L0–L2; the scenario collapses ≥ X % of its span, 100 % certified; TODO(threshold): B-TOY-1 sets X | a | c | Y once X is set | M4b+; gating at M9 gate 6 | not yet measured |
| PL-21 | G-M8, G-E2 | (14a–14c) Slow-motion replay of any collapse from any angle | hash lanes equal every tick at 1, 2, 3 and 7 workers; after exit `content_hash` equals the paused state's; equal across time scales, three camera paths and no camera; AU-7 bit-identical at 1×; 100 % of collapses in a saved history replayable from their bookmarks; seek p99 ≤ 1.0 s in LOW units for ring-cached ranges, in icount on DS4 (uncached seeks reported); memory TODO(threshold): B-REPLAY-1 | a | c | P: the seek in icount here | M4b+; M7 (VXP `replay.seek`); M9 (audio) | not yet measured |
| PL-22 | G-M8, G-G6 | (16a; one specification with AD-10's wetness fixture) Rain that wets surfaces | hash lane equal; 0 wet sheltered cells inside the window after the stated refresh latency (reported in ticks); rates exact; GX-2 goldens; fire coupling as the weather ADR specifies; ≤ 0.2 LOW core-ms per tick | a | c, l | Y | M4b+; M5; M9 gate 6 | not yet measured |
| PL-23 | G-M8, G-D6 | (16b) Fire that spreads | ignition deterministic; spread equal to the model; wet against dry delay as specified; a burnt lintel fails with a certificate in 100 % of runs; DE-1 on DS10 (M8); HM-7 on HP-5 | a | c, g | Y (the c part) | M4; M4b+; M9 gate 6 | not yet measured |
| PL-24 | G-M8 | (3a, 8d) `Restyle`: a material remap within one `phys_class` (ADR 0024 §6) | 0 verification jobs; no derived-feature or support rule evaluated beyond re-realising R; the solid mask and every `phys_class` unchanged; `Undo` restores R exactly; hover preview ≤ 1 frame | a | c, l | Y | M4b+; M9 gate 6 | not yet measured |

Notes:

- HM-1 to HM-7 and PL-1 to PL-24 come from ADR 0024 (§2.1, §17.1, §23.2 and its Verification
  table). Their numbers are [ALLOC ADR 0024] except HM-7's, which are [DERIVED ADR 0024] from
  PF-1's multiples of T, and the 133 ms and 33 ms bounds, which are ADR 0024's 60 Hz tick
  conversions (8 and 2 ticks) [DERIVED ADR 0024].
- **TODO(threshold)**, each set by a pre-registered experiment before it runs: HM-3's τ_pop
  (B-LOD-POP) and τ_f (M5); PL-15's ΔE and k (B-WEAR-1); PL-20's X (B-TOY-1); PL-21's memory
  bound (B-REPLAY-1).
- HM-7 is an owner run (ADR 0024 §17): recorded in `docs/benchmarks/` labelled "owner machine,
  not a tier reference"; it never closes a tier criterion.

---

## 5. Goal coverage

| Goal | Criteria | Gap |
|---|---|---|
| G-P1 | PF-1, PF-2, PF-3, PF-4, PF-5, PF-11, ME-5, SB-18 | — |
| G-P2 | PF-7, ME-3, DE-4 | — |
| G-P3 | PF-7, PF-8 | — |
| G-P4 | DE-1, DE-2, DE-3, DE-6, DE-7, PF-9, PH-4, GX-9, DT-7 | — |
| G-P5 | ME-1 to ME-4, PF-8, AU-8 | — |
| G-P6 | PF-1, PF-3, PF-4, PF-6, PF-9, PF-10, PF-11 | "Fully exploits high-end" has only PF-6's HIGH value; the 8 → 16 core run needs hardware |
| G-P7 | ST-1 to ST-4, ST-6 | — |
| G-P8 | Tier definitions (§1.2) | Reference PCs for M8 are supplied by the owner (ADR 0019 L29) |
| G-G1 | GX-3, GX-6, GX-8, GX-12, GX-14, GX-15, PF-12, AD-2 | Technology only; the look is G-G8 (ADR 0023). GX-3's τ values (B-ARCH-9) and GX-6's τ_f are **TODO**, assigned to M5 (ADR 0019 L26). A per-tier GI quality gap is allowed as presentation and measured per tier by the GX criteria (ADR 0019 L29). AD-2 keeps style from masking these tests |
| G-G2 | GX-1, PF-11 | — |
| G-G3 | GX-10 (verifier-added) | — (GX-10 confirmed, ADR 0019 L24) |
| G-G4 | GX-11 (verifier-added) | O7 (B-SMOOTH) decides the method; no absolute threshold in the sources (GX-11 confirmed, ADR 0019 L24) |
| G-G5 | GX-4, GX-5, GX-8, GX-9, PF-12 | — |
| G-G6 | GX-8 (sky, froxels), PF-12 | **TODO:** no quality criterion for weather or clouds; assigned to M5 (ADR 0019 L26) |
| G-G7 | GX-7 | — |
| G-G8 | AD-1 to AD-14; GX-12 to GX-16; ME-6; ME-3 through AD-5; PF-11 and PF-12 on W-VISTA and at every time-of-day keyframe | The look has no complete objective metric: AD-1 to AD-5 and AD-9 to AD-14 are necessary gates, AD-6 is advisory and AD-8 (the owner's review) is the verdict, as the human listening gates AU-10 and AU-11 are for audio. AD-6's drift tolerance and AD-13's counts are set at the first full AD-8 review (M5 exit); GX-13's τ_pop is **TODO** (B-LOD-POP, M5). The flagship's look is also reviewed at RV-1 and in SB-19 (M9; ADR 0024) |
| G-D1 | DE-4 (removal only) | **TODO:** fill, `ExtractFragment` and N3 insertion rates (c-dest F14) |
| G-D2 | PH-4, PH-5, PH-8, DE-6 | — |
| G-D3 | DE-5, DE-8, PH-3, PH-7, PH-9, SB-11, SB-12, SB-20 | N_L2 is **TODO** (ADR 0012) |
| G-D4 | PH-3, SB-13 | **TODO:** no criterion for material-specific fracture patterns or deformation; assigned to M4 (ADR 0019 L26). SB-13 covers masonry joints only; its X is **TODO** (the masonry ADR, ADR 0024) |
| G-D5 | PH-8, ST-5, SB-10 | — |
| G-D6 | PH-6 | Smoke has no simulation criterion; GPU cost only (PF-5 particles/water/smoke row) |
| G-D7 | PH-1, PH-2 | — (PH-2 tolerance settled, ADR 0019 L11) |
| G-D8 | DE-2, DE-7 (edits in general), SB-3, SB-8, SB-9, SB-10 | **TODO:** no fill or construction throughput threshold (c-dest F14); assigned to M4 (ADR 0019 L26). SB-8 records construction cost from M3b and is judged against it (ADR 0024) |
| G-A1 | AI-2, AI-7 | — |
| G-A2 | AI-2, AI-6, AI-7, AI-8, SB-6 | — |
| G-A3 | DT-10, GX-10 (verifier-added), SB-2 | GX-10 runs 04's `material_lint` (albedo 0.02–0.9 [RECALLED r04]); no other material-authoring criterion |
| G-A4 | AI-1, AI-7 | — |
| G-A5 | AI-3, AI-4 | — |
| G-A6 | AI-5 | — |
| G-M1 | ST-1, ST-2, PF-8 | — |
| G-M2 | GM-2, SB-14, PL-18 | SB-14 covers the character controller; PL-18 is the CPU-side animation criterion (foot, lean and hand contacts; ADR 0024) |
| G-M3 | ST-5, PH-1 (across reload), DT-1, SB-15 | — |
| G-M4 | GM-1 | Crowd scale (B-NAV-2, 10³–10⁴ agents [r06]) has no threshold |
| G-M5 | AU-1 to AU-11 | AU-10 and AU-11 need humans and recordings |
| G-M6 | GM-3 (verifier-added) | — (GM-3 confirmed, ADR 0019 L24) |
| G-M7 | DT-10 | — |
| G-M8 | SB-1 to SB-20, PL-1 to PL-24, HM-1 to HM-7, ST-7 | "Feel", "cozy" and the look have no metric here; they are owner verdicts (SB-16, SB-17, SB-19, HM-6). SB-8's threshold, SB-13's X and SB-20's N are **TODO** (M4; the masonry ADR; the world-plan ADR); HM-3's τ values, PL-15's ΔE and k, PL-20's X and PL-21's memory bound are TODO(threshold), each set by its experiment (ADR 0024 §23.2) |
| G-E1, G-E6 | EN-4a, EN-8 (verifier-added) | Policy goals (EN-8 confirmed, ADR 0019 L24) |
| G-E2 | DT-1 to DT-10, GX-1, GX-2, AU-7, SB-1, SB-5, SB-7 | — |
| G-E3 | EN-4a, EN-4b, EN-4c | EN-4a–c accepted (ADR 0019 L21); EN-4b budget **TODO** (B-COMP-2) |
| G-E4 | EN-6 | — (Miri on a pinned nightly, ADR 0019 L19) |
| G-E5 | EN-1, EN-2, EN-3, EN-5, EN-7 | EN-1, EN-2 and B-ARCH-3's ≤ 1 s provisional until B-COMP-2 (ADR 0019 L22) |

---

## 6. What agents in this container can verify

| Verdict here | Criteria |
|---|---|
| **Y**: full pass/fail here | PF-7, PF-8, PF-10; ME-2, ME-3, ME-4, ME-5; ST-1, ST-5; DE-2, DE-3, DE-5, DE-6, DE-7; PH-1, PH-2, PH-3, PH-4, PH-6, PH-8; GX-1, GX-2, GX-4, GX-5, GX-8, GX-9, GX-10 (and GX-3, GX-6 once τ is set); DT-1 to DT-4, DT-6 to DT-10; AI-1 to AI-8; GM-3; AU-3, AU-4, AU-6, AU-7, AU-8, AU-9; EN-1 to EN-8; AD-1 to AD-5, AD-6 (report; the verdict is AD-8's), AD-9 to AD-14; GX-12 to GX-16 (GX-12 (iv) and GX-13 once τ and τ_pop are set); ME-6; SB-1 to SB-7, SB-9 to SB-12, SB-14, SB-15 (and SB-13 once X is set, SB-20 once N is set); HM-1, HM-2, HM-5 (objective part); PL-1 to PL-18 and PL-20 to PL-24 (their c and l parts; PL-20 once X is set); ST-7 (i)–(iii); HM-3 once its τ values are set |
| **P**: proxy or VM half here; final verdict needs CAL-1 factors or hardware | PF-3, PF-4, PF-6, PF-9; ME-1; ST-2, ST-3, ST-6; DE-4, DE-8; PH-5, PH-7, PH-9; GX-7, GX-11; GM-1; AU-1, AU-2, AU-5; AD-7 ((i), (ii), (iv) here; (iii) is the owner's); SB-8; PL-19 (the DE-1 part on hardware), PL-21 (the seek in icount here) |
| **N**: real hardware or humans only | PF-1, PF-2, PF-5, PF-11, PF-12; ST-4; DE-1; DT-5; GM-2; AU-10, AU-11; AD-8; SB-16 to SB-19; HM-4, HM-6, HM-7 |

Order of first runs here: SYN §3.2 priority 1 (CAL-1 VM half, B-ISA, B-DET-2, B-ORACLE-1,
B-GOLD-1+), then priority 2.

---

## 7. Open items for the lead (contradictions and gaps in the sources)

[ADR 0019](adr/0019-lead-rulings-on-open-items.md) settles or defers items 1–16. Its ruling (Lx)
is noted under each item, and the criteria above are updated. Items 17–18 were found while
applying it. [ADR 0022](adr/0022-lead-rulings-round-2.md) settles them (L32, L31) and defers
item 4's N_L2 (L35). Items 20–22 come from
[ADR 0023](adr/0023-art-direction.md) and are open.
Item 23 was found while writing [ADR 0024](adr/0024-flagship-demo-sandbox.md) and is open.
Item 24 was found by M1 stage C; [ADR 0026](adr/0026-lead-rulings-round-3.md) settles it (L42).
Item 25 was found by B-0011; [ADR 0028](adr/0028-lead-rulings-round-4.md) settles it (L52, L54,
L55).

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
20. **Art direction values (ADR 0023).** AD-6's drift tolerance, the default sun angular radius,
    the builder DoF band, AD-13's presence counts and the magnitudes of its (vi) and (vii) are
    set at the first full AD-8 review (M5 exit); AD-9 (ii)'s ring counts by B-RES and B-FAR (M2
    exit) and the M8 tier-preset ADR; GX-13's τ_pop by B-LOD-POP (M5); GX-12 (iv)'s τ by
    B-ARCH-9; θ_min for photo-mode tilt-shift in M5; the emitter-luminance tolerance of
    `material_lint` is **TODO** (M5).
21. **Vegetation (O14; ADR 0023 §9).** No vegetation criterion until B-VEG decides O14 (M5 counts,
    M8 milliseconds). A layer, if adopted, gets an allocation that the M5 ADR sets from the frame
    reserve; HIGH-120 has no reserve.
22. **G-G1 split (ADR 0023).** G-G1 covers the lighting and atmosphere technology only; the art
    direction and world reference are G-G8 (§3, §5), whose wording awaits the owner's
    confirmation (ADR 0023, Open items 2).
23. **Flagship demo values** (found writing ADR 0024). ADR 0024 leaves these open:
    - SB-13's X, set by the masonry ADR before B-BUILD-7 runs;
    - the build quota and the generation unit costs (B-BUILD-2), and SB-8's threshold, set with
      G-D8's throughput threshold in M4 (ADR 0019 L26);
    - the verification quota (B-BUILD-3), W_wait, γ_cert, the live load and the footing cure time
      (the M4b ADR);
    - the character values beyond the 1.8 m height [EST r06 §4.3] and r06 P5's radius and
      step height, 0.3 m and 0.4 m [READ r06 §4.1], and the clearance margins: stage-0 values
      before M3b gate 4, then the character ADR before M4b;
    - the stage-0 brick cap (M3b);
    - SB-20's N (the world-plan ADR);
    - BS1–BS3 and BS-TOY lengths, set by their session and scenario files;
    - R_max (B-BUILD-3; Proposed until SB-11);
    - the TODO(threshold) values of the feature list (ADR 0024 §23.2): HM-3's τ_pop
      (B-LOD-POP) and τ_f (M5); PL-15's ΔE and k (B-WEAR-1); PL-20's X (B-TOY-1); PL-21's
      memory bound (B-REPLAY-1) and the checkpoint interval that bounds uncached seeks;
      S2′'s bound (the recording programme); the wetness test's per-tick column budget (B-WX-1);
    - the source of the stair riser cap (the character ADR; < 25 cm until then).
24. **ME-3's accounting and unit** (found by M1 stage C, B-0009). ME-3 named no byte accounting
    (B-0009 reports a Table A style accounting T and the resident accounting R), and its 1.5×
    gate gives different verdicts per surface voxel and per column (W-TG-L, accounting T: 1.622×
    and 1.110×).
    *Settled: ADR 0026 L42.* Accounting R; both rules must hold; Table A's 1.5× rule uses
    accounting T per surface voxel. The FAILs stand, and the budgets are re-derived in ADR 0027
    (reserved).
25. **The 1.5× rule's direction, and ME-3 on scenes without ground** (found by B-0011). The
    harness's `table_a_1_5x` passes any ratio below 1.5, while c-skep M2 pre-registered "differ by
    more than 1.5×"; W-LIT-CLIFF is 0.418× Table A's terrain scene. ME-3's per-column rule, on
    the columns of the extent, is not representative for kits and scans without ground (11.81 /
    3.81 / 48.05 B per occupied column on W-LIT-FORT / W-LIT-CLIFF / W-LIT-FACADE [MEAS B-0011]).
    *Settled: ADR 0028 L52, L54, L55.* The rule is two-sided (B-0009's verdicts are unchanged);
    the per-column rule is judged on filled-world fixtures only; W-LIT bytes are lower bounds.
