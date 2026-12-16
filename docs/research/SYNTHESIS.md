# SYNTHESIS: decisions, open questions, benchmark plan, crate layout, architecture and roadmap

Status: research-phase synthesis, 2026-12-15. This file is the single input for the ADRs, `docs/ACCEPTANCE.md`,
`docs/ARCHITECTURE.md` and the first implementation milestones. It is built on reports 01–10 and the five critiques
in `docs/research/critiques/`, plus one new measurement made for this synthesis (§2.1, O1).

**Errata.** The body below is kept as synthesised and is not rewritten. Corrections to its wording are
listed in `docs/adr/README.md`, "Known corrections to SYNTHESIS". The lead's rulings on the open items
it left (for example capacity, audio budgets, fire rate, LOW speed cap) are in
`docs/adr/0019-lead-rulings-on-open-items.md` (L1–L30) and `docs/adr/0022-lead-rulings-round-2.md`
(L31–L41). The §6 roadmap is amended by `docs/adr/0024-flagship-demo-sandbox.md`: milestones M3b
and M4b are inserted, M9 is redefined as the flagship demo, and ADR 0024 §22 is the plan in force
(listed in `docs/adr/README.md`, "Amendments to the SYN §6 roadmap"). Where they differ from this
file, the ADRs govern.

## How to read the evidence tags

| Tag | Meaning |
|---|---|
| **[MEAS here]** | Measured for this synthesis. Command, machine and date are given. |
| **[MEAS rNN]** / **[MEAS c-xxx]** | Measured by report NN or by critique xxx. The synthesis READ the report and quotes its number; it did not re-run it. |
| **[EST rNN]** | Estimate made in report NN. The derivation is in that report. |
| **[ESTIMATE]** | Estimate made here. The derivation is shown inline. |
| **[ALLOC]** | A budget allocation, not a prediction: a number that benchmarks are judged against. |
| **[RECALLED]** | From memory, not checked in this synthesis. |

Critique abbreviations:

- **c-gpu**: `critiques/gpu-performance.md`
- **c-dest**: `critiques/destruction-physics.md`
- **c-eng**: `critiques/engineering-ai.md`
- **c-skep**: `critiques/skeptic-benchmarks.md`
- **c-aud**: `critiques/audio-realism.md`

External sources are listed in §8. Every one is cited as the reports cite it, and none was re-fetched for this
synthesis.

The tiers are those of the task:

- **LOW**: GTX 1060 / RX 580 / iGPU, 4–6 GB VRAM, 8–16 GB RAM, 4–6 cores.
- **MID**: RTX 3060/4060, 8–12 GB VRAM.
- **HIGH**: RTX 4090/5090, 24–32 GB VRAM, 16+ cores.

All GPU timings in this corpus are estimates. Nothing was timed on a real GPU, and lavapipe is used only for
correctness.

---

## 0. Executive summary

**Decided** (details in §1):

1. **Simulation authority.** The simulation is authoritative, deterministic and CPU-only. The GPU never feeds back
   into simulation state.
   - It runs at 60 Hz and is parameterised by a recorded `SimProfile` expressed in work units.
   - Simulation range is driven by focus points, not by the camera.
   - Wall-clock time never enters simulation state.
2. **One voxel format on CPU and GPU.** 2.5 cm voxels, 8³ bricks, 64³ chunks, using report 01's B8P bit layout and
   palette-rank payload.
   - Bricks have stable 32-bit `BrickId`s with generations.
   - Copy-on-write happens per brick; a background repack keeps the ids stable.
   - Edit results reach render, lighting and audio as one atomic presentation epoch.
3. **Rendering is trace-first in compute**, using wgpu and WGSL.
   - Every GPU traversal kernel has a CPU twin and must agree with it bit for bit on lavapipe.
   - The pipeline is: visibility buffer, resolve, TAAU. Dynamic bodies are drawn as OBB proxies.
   - Each feature has one algorithm on all tiers; tiers differ only in its parameters.
   - LOD is owned by a single `LodPolicy`.
4. **Lighting** uses report 04's voxel surface radiance cache (VSRC) as the one diffuse-GI cache on every tier.
   - Shadows come from a sun depth map, with traced shadow rays near the camera.
   - Sky: Hillaire. Tone mapping: AgX.
   - Per-frame tile-update caps are sized by measured riding speeds.
5. **Destruction** works on report 03's brick-component graph (BCG), using:
   - staged structural analysis, with the new L1.5 section-statics stage in front of the expensive L2 solve;
   - TGS-Soft rigid bodies with voxel point-shell collision;
   - integer granular, water and fire fields;
   - an exact integer mass ledger.
6. **Engine code** is a workspace of small std-first crates.
   - There is no ECS, and rayon is not used on simulation paths.
   - Jobs combine results in a fixed order, and some jobs have a fixed latency.
   - Agents drive the engine through the VXP JSON-RPC protocol, and every agent session is a replayable recording.
7. **Benchmarking** uses three evidence classes, work meters, exact integer goldens, and instruction-count gates on an
   `x86-64-v3` build.
   - Calibration run CAL-1 converts measurements here into tier units.
   - An offline AMD ISA gate (B-ISA) runs before any GPU timing.
8. **Audio** uses report 08's modal, FEM and BEM synthesis.
   - Contact is elastic-plastic; surfaces use a statistical model; dense events go to an ensemble renderer.
   - Propagation uses an air graph and Eyring reverb, with an FDN and SADIE HRTFs.
   - Quality is gated by both objective checks and a 2AFC listening test.

**Genuinely open** (details in §2), each with a pre-registered deciding experiment:

- **O1.** Traversal acceleration: 02's two-level AADF, or 01's masks plus a chunk-level distance field. New data in
  §2.1.
- **O2.** Far field: DAG or clipmap.
- **O3.** How LOD0 is produced on LOW: seed + journal, baked LOD0, or an integer dual generator. This is the largest
  CPU risk.
- **O4.** L2 structural solver.
- **O5.** Dynamic bodies in secondary rays.
- **O6.** Granularity of history validation.
- **O7.** Smoothing.
- **O8.** Low-sun shadows.
- **O9.** VSRC page granularity.
- **O10.** Debris bake policy.
- **O11.** HIGH-tier GI add-on.
- **O12.** Representation of moving matter (water and granular).
- **O13.** Binding model.

**Budgets do not yet close on LOW CPU** (§5.3):

- Required: ≈ 59 core-ms per tick. Available: 37.5 [ESTIMATE, derived in §5.3].
- The gap is LOD0 generation; audio adds to it.
- O3 decides whether the gap closes.

**First milestone (M1, §6):** the voxel format, edits and the CPU twin of the traversal kernels, with:

- integer goldens;
- the AADF-vs-masks harness;
- the B-ISA gate.

All of it is runnable in this container.

---

## 1. Consensus decisions

A decision is listed here when the reports and critics agree, or when one side has measured evidence and the other
has none. Each decision should become an ADR in `docs/adr/` (mapping in §6). "Supersedes" names what a decision
overrides.

### 1.1 Global contracts

**D1. The simulation is CPU-authoritative and deterministic; the GPU is cosmetic only** (03, 06, 07, c-eng, c-dest).

Rationale:

- AGENTS.md rule 4 requires determinism.
- GPU float results are not reproducible across vendors and compilers. Even on one device, operation choice changes
  results [MEAS c-eng E4]: over 2²⁰ rays,
  - plain f32, CPU vs lavapipe: 0 hit mismatches;
  - FMA contraction: 182 mismatches;
  - `rcp`: 376;
  - f64 reference: 429.
- Cosmetic GPU simulation (sparks, dust, smoke render) may never write simulation state.

**D2. Fixed 60 Hz tick, a recorded `SimProfile` in work units, focus points instead of the camera, no wall clock in
simulation** (c-eng E1, c-skep H1/H2).

- The `SimProfile` holds every budget that changes simulation results: L2 iteration caps, field sub-steps, admission
  slices, and so on. It is stored in saves and replays.
- The simulation window is driven by focus points: player, gameplay anchors and AI agents.
- `Instant::now` is banned in simulation crates by a clippy `disallowed_methods` lint.
- Rendering may run at 120 Hz by interpolating between epochs (D10).

**D3. A home-grown deterministic job system with ordered combines and fixed-latency jobs; no rayon on simulation
paths** (06).

- Evidence: an ordered reduction produced 1 bit pattern over repeated runs, rayon produced 21 [MEAS r06].
- Reductions must give the same bits for any SIMD width (c-eng E8): no `std::simd` in Class I code until it is
  stable, and fixed-width lanes in reductions.

**D4. Two kernel classes and a tie-aware oracle** (c-eng E4, 07).

- **Class I** kernels are integer-exact. Their CPU and GPU results must be bit-identical, and their goldens are exact
  hashes.
- **Class F** kernels are float. They are compared against an f64 oracle that treats ties within 1 ulp-scaled ε as
  "either answer".
- Rules for Class F:
  - no FMA contraction;
  - guarded reciprocals;
  - for traversal, comparison order is part of the specification.
- The golden key includes the llvmpipe version and its capabilities (c-eng E11).

**D5. Persistence: seed + command journal + checkpoints, with a chunk-local deterministic generator** (05).

- Evidence: 0 mismatches over 9.4 M voxels in 05's generator determinism test [MEAS r05].
- What remains open is how LOD0 is produced fast enough on LOW (O3). Persistence semantics are decided.
- Saves are crash-consistent: a journal record is written before its effects, and checkpoints are atomic
  (c-dest B-PERSIST-1).

**D6. No ECS: a small typed entity store** (06).

- Compile cost [MEAS r06]: bevy_ecs 36.9 s, hecs 2.2 s.
- 06's requirement analysis found no system that needs archetype queries.

**D7. A workspace of small std-first crates in strict layers** (06, c-eng E5).

- Evidence [MEAS r06]: a leaf rebuild took 0.46–0.56 s, against 1.7–2.0 s for the monolith.
- Heavy dependencies are confined to one crate each:
  - wgpu (83 crates with glam; a clean dev build takes 240–268 CPU-s [MEAS c-eng E5]) only in `vx-gpu`;
  - winit (150 crates [MEAS c-eng E5]) only in `vx-platform`;
  - zstd only in `vx-io`.
- Layout in §4.

**D8. Benchmark discipline** (07, c-skep, c-eng).

- Three evidence classes: counters, relative CPU, real GPU. Work meters (07 N1) are asserted in CI.
- Instruction-count gates run on a single worker, inline, with the last-level cache (LL) size pinned (c-eng E12,
  07).
- `x86-64-v3` is the benchmark baseline, with an AVX-512 variant that is equivalence-tested (c-skep H1). Build target
  matters: report 03's bit-plane speed-up is 1.57× when built with `native` and 4.89× with `x86-64-v3`, and the
  absolute cost differs by 44% [MEAS c-skep §2.3].
- CAL-1 converts measurements on this VM into "LOW units".
- Work/span tick accounting (c-skep §6) replaces average core-ms.

**D9. Machine-readable control and testing** (06).

- The VXP JSON-RPC protocol is the only control surface. MCP is an optional thin shim.
- Agent sessions are input recordings, and so they are replays.
- State-hash lanes (per subsystem) locate a divergence to one tick and one subsystem.

### 1.2 Voxel data and edits

**D10. Presentation epochs.** Each tick publishes one immutable epoch: dirty brick ids with generations, body poses,
field slices, light-change regions and audio events. Render, lighting and audio consume whole epochs only (c-dest
contract decision; B-ATOM-1). This removes torn frames where geometry, lighting and debris disagree.

**D11. Format: report 01's B8P on both CPU and GPU.**

- 2.5 cm voxels and 8³ bricks.
- 512-bit occupancy in 01's "N2 layout": 2³ blocks of 4³ voxels, one u64 per block, so a single word answers a 4³
  block test.
- A u16 palette, with payload indices rank-compacted by popcount.
- 64³ chunks, each with a non-empty brick mask, a full brick mask and u32 brick refs.

Evidence:

- 01 measured 1.1–2.9 B per surface voxel, 3.9–5.9× smaller than the reference layout [MEAS r01]. 02's alternative
  costs ≈ 230 B per brick, against B8P's 87–133 B [EST r02 vs MEAS r01].
- 01 measured carving at 63–760 Mvox/s per core and point queries at 19–25 ns [MEAS r01]. c-skep §2.4 notes that the
  ranking in 01's edit table is unstable at small margins, so only order-of-magnitude claims are used.

Optional header aids, each enabled only by a measured win (B-FMT-1):

- a per-brick 4³-cell mask (02's T4 cell mask);
- a coverage byte;
- an exposed-only payload compaction when the index width is ≥ 4 bits.

**D12. Stable 32-bit `BrickId` with a generation; copy-on-write per brick; background chunk repack that keeps ids**
(c-gpu E3, c-dest F2).

- Evidence: chunk-level copy-on-write uploads 1.15–10.9× the bytes of brick-level copy-on-write [MEAS c-gpu E3].
- Supersedes 05's chunk-blob copy-on-write for edits. Chunk blobs remain the on-disk and streaming unit.

**D13. Edit admission and slicing** (c-eng E3, 07 DE-2).

- `EditOp` → admission → slices. Each tick applies slices up to the `SimProfile` edit budget, in work units.
- `EditReport` lists the changed bricks, the mass delta and the dirtied BCG nodes.
- The synchronous main-thread cost is ≤ 0.5 ms whatever the edit size (DE-2).
- Far edits outside the simulation window become fixed-latency jobs, landing N ticks later.
- Physics never reads PENDING (not-yet-generated) bricks. Any edit that touches PENDING bricks forces their
  generation first.

**D14. Memory management: TLSF / OffsetAllocator in 128 MiB segments; zstd level 3 per 256³ region on disk** (05).

- TLSF overhead was 1.5–3.4%, against 44–46% for a buddy allocator [MEAS r05].
- zstd-3 compressed 2.9–5.2× [MEAS r05].
- Residency is driven by an O(Δ) scan, not a per-frame full scan (c-gpu L5). The large-BAR (ReBAR) write path is
  used only through explicit staging (c-gpu L-findings).

### 1.3 Rendering

**D15. Trace-first rendering with compute traversal.** The near field is not meshed.

- Evidence: greedy meshing merges only 1.25–2.6× at centimetre scale. Brick-level AADF traversal (T4) takes 18–28
  steps per ray, against 122–203 for a plain brick DDA (T1), with bit-exact hits [MEAS r02].
- This synthesis reproduced the step gap on a destruction world (§2.1): T1 needs 151–216 mean primary steps, T4
  needs 24–28.

**D16. GPU API: wgpu 31 with naga and WGSL on a single queue; `ash` only through `as_hal` for specific extensions**
(02, c-eng E5).

- The compile cost is accepted because it is confined to `vx-gpu` (D7).
- Binding arrays are Vulkan-only (c-gpu M4). The base path therefore uses a few large storage-buffer segments; see
  O13.

**D17. Frame structure.**

- P0 upload, then P1 structure maintenance.
- P2 dynamic bodies as OBB proxies rasterised into the visibility buffer (02 N7).
- P3 primary trace into the visibility buffer.
- P4 resolve and materials.
- Lighting, then TAAU, then post.

**D18. One algorithm per feature on every tier, scaled by parameters** (c-eng E7).

- This rejects 02's tier-specific N8 path.
- HIGH-120 Hz uses MID-class lighting parameters. 07 found that HIGH lighting (5.1–5.4 ms) cannot fit the ≤ 3.0 ms
  budget at 120 Hz [EST r04, ALLOC r07].

**D19. Every GPU traversal kernel has a CPU twin.**

- The twin of the WGSL `vx_trace` lives in the `vx-raycast` crate.
- Class F rules (D4) apply to both.
- Gate: 0 hit mismatches between lavapipe and the CPU twin on every golden view.

**D20. One `LodPolicy`, owned by one crate (`vx-lod`).**

- The renderer, streaming, lighting, audio and simulation all read it.
- Evidence: c-gpu M5 found that the reports' LOD distances disagree by 1.85–3.8×.

**D21. Uploads are budgeted in µs of copy time, not bytes, and go through a mapped staging ring rather than
`queue.write_buffer`** (c-gpu L-findings).

- The byte caps of 8 / 16 / 32 MB per frame (02, 07 DE-2) stay as a second guard.
- A dedicated transfer queue through `as_hal` comes later, behind a measured need (B6).

**D22. Workgroup size and register gates.**

- Workgroups of 64 threads (8×8). 02's 8×4 groups leave half of every GCN wave64 idle (c-skep M5).
- The offline ISA gate B-ISA runs in CI. Pass rule: no spills and ≥ 5 waves per SIMD on Polaris.
- Measured on the current prototype kernel [MEAS c-skep §2.1]: 36 VGPRs, 7 waves, and an inner loop of 54–61
  instructions.

**D23. 02's GPU edit operators (02 N2) are dropped.** Edits are applied on the CPU (authoritative) and uploaded.

- c-gpu M9 found the GPU path's traffic was overstated about 20× (33 MB, not 720 MB), so it buys little.
- It would also duplicate the authoritative edit path.

### 1.4 Lighting

**D24. The VSRC voxel surface radiance cache is the one diffuse-GI cache on every tier** (04).

- Its tiles are 4³ cells × faces. Bounce, sky (L1) and sun visibility are factorised, and tile updates are budgeted.
- Evidence: 80–92% of cosine-weighted rays hit within 25 cm in natural scenes [MEAS r04]. That makes a
  surface-attached cache efficient.
- c-gpu measured 0.008–0.07 tiles per hit pixel [MEAS c-gpu E1].

**D25. VSRC update caps are sized by speed and destruction.**

- 04's destruction caps of 4k / 12k / 40k tiles per frame stay.
- The cap on new tiles must be re-sized: LOW riding at 20 m/s uses 85–103% of it [MEAS c-gpu E4].
- Rule: the new-tile cap is ≥ 1.3× the B-L14 p99 demand at the tier's maximum traversal speed.

**D26. Sun, sky and post.**

- A GPU sun depth map. Low-sun quality is still open (O8).
- Hillaire sky, Nubis-style clouds, a froxel fog volume, AgX tone mapping.
- `gameplay_light_level` is computed on the CPU from simulation data (04). Gameplay never reads GPU lighting (D1).

### 1.5 Physics and destruction

**D27. The brick-component graph (BCG) is the connectivity unit.**

- BCG connectivity took 2.3–4.0 ms, against 215–382 ms for a voxel BFS, on 03's 12.49 M-voxel, 27,648-brick
  building [MEAS r03].
- Incremental L0 connectivity runs on every edit.

**D28. Structural analysis is staged: L0 connectivity, L1 max-flow, L1.5 section statics, then L2 RBSM.**

- RBSM accuracy on a cantilever was −7.5% to +6% [MEAS r03].
- L2 throughput is insufficient as designed. Under the DS5 storm the shortfall is 25× / 13× / 5× on LOW / MID / HIGH
  [EST c-eng E2]. c-skep H3 derives that one event takes 2.7 s on LOW, against a claimed 0.3–2 s.
- Agreed changes:
  - L1.5 section statics (c-skep §6) filter out cases that are statically determinate;
  - L2 commits carry a certificate (residual bound) before they produce a fracture;
  - DE-5 latency is stated in ticks per `SimProfile`, not seconds;
  - events are coalesced per structure.
- The L2 solver itself is open (O4).

**D29. Rigid bodies and fields.**

- Rigid bodies use TGS-Soft with voxel point-shell collision. Body budgets are 450 / 900 / 2,300 at ≈ 7 µs each
  [EST r03].
- Granular material is an integer cellular automaton on 10 cm cells.
- Water uses integer virtual pipes: 8–11 ns per column-step, exactly mass-conserving [MEAS r03].
- Fire runs on a 40 cm air grid.
- An exact integer mass ledger gives PH-1: 0 units of drift.

**D30. Debris baking uses 03's N3 mass-conserving bake.** It is expensive: 0.55–0.75 µs per voxel at S = 4, about
7–9 core-s per DS4 building [MEAS c-dest]. The bake policy is open (O10).

### 1.6 Audio

**D31. Synthesis.**

- Modal synthesis with modes from hex8 FEM. Incompatible modes are within 1.6% [MEAS r08].
- Radiation from BEM: the naive model is wrong by 2.5–27 dB [MEAS r08].
- Coupled contact cut the energy residual from 110% to 1.1% [MEAS r08].
- Contact is elastic-plastic, not Hertzian, with crackle (c-aud).
- Damping is the in-situ value, which is 11× shorter than free-free (c-aud).
- Above 4 modes per ERB, a statistical surface model is used (c-aud). Its proxy bias is +17%, which a calibration
  must remove.
- An ensemble renderer handles 0.3–14k events/s (c-aud).
- Resonators cost 0.08–0.27 ns per mode-sample [MEAS r08]. FTZ/DAZ is mandatory.

**D32. Propagation.**

- An air graph built from the shared free-space labels (`vx-space`). Dijkstra takes 6.3 ms [MEAS r09].
- Eyring reverb from 1024 rays: 1.2 ms [MEAS r09].
- A 16-line FDN, within ±4.3% [MEAS r09].
- SADIE KU100 HRTFs.
- Own audio backends, with ALSA loaded through dlopen and native WASAPI and CoreAudio.
- Scheduling has constant latency, and LOD is deterministic.
- Flagged for legal review before implementation: patent US 9,937,422 (09).

**D33. Audio quality assurance.**

- Layers L1 / L2 / L3 (10): an AR(32) click detector, an M_max loudness check, and the `vx-audio-qa` crate, std only.
- Human gate: a 2AFC listening test. Pass means ≤ 118 / 200 correct (c-aud).
- The recording programme is a hard dependency of the human gate (c-aud).

---
## 2. Open disagreements

Each item gives the competing positions, the evidence on each side, the deciding experiment and a pre-registered
decision rule. Experiment ids refer to §3.

Numeric thresholds in the rules (for example 0.85×, 15% or 0.3 ms) are pre-registered here [ALLOC] unless a source is
named. They are choices to decide by, not measurements.

### 2.1 O1. Traversal acceleration: 02's two-level AADF vs 01's masks with a chunk distance field

The two positions:

- **02** uses AADFs at two levels:
  - per 32³ sector: 6 × 5 bits, capped at 31;
  - per brick: 6 × 2 bits, bounded by the sector, capped at 3;
  - plus a cell mask of 2³-voxel cells.
- **01** uses a chunk-level Chebyshev distance, a 32³ group mask, the brick mask, a mask over 4³ blocks, and then
  voxels.

c-dest showed that the AADF is fragile under destruction [MEAS c-dest]:

- A rubble pile resets 40.7% of the empty sectors under NAADF's repair policy (19.5% under an exact repair).
- Until repaired, primary rays cost 2.3–2.8× more steps and shadow rays 1.5–1.6× more.
- An exact SAT repair takes 22.6 ms on one core and matches a full rebuild.

01's mask path had never been measured.

**New measurement [MEAS here].**

- **Setup.** The c-dest prototype was copied and extended with two traversal modes, each with exact, always-current
  masks:
  - mode 5: 01's chunk Chebyshev cube, capped at 15 chunks;
  - mode 6: a chunk-level AADF, capped at 15.
- **Prototype:**
  - code: `/tmp/claude-0/s/285910156668/scratchpad/proto-synthesis/aadf_vs_masks/src/main.rs`;
  - output: `/tmp/claude-0/s/285910156668/scratchpad/proto-synthesis/aadf_vs_masks/out_synth.txt`.
- **Command:** `cargo build --release && ./target/release/aadf_vs_masks`.
- **Machine:** 4 vCPU Intel Xeon @ 2.30 GHz, rustc 1.97.0, 2026-12-15. Wall time 27.4 s.
- **World W1:** 4096 × 512 × 4096 voxels (102.4 × 12.8 × 102.4 m) of terrain, grass and rubble, plus a 10 m-radius,
  3 m-tall rubble pile.
- **Rays:** 960 × 544 primary rays with a 90° horizontal field of view, plus one sun-shadow ray per hit.
- **Metric:** "eff" is the mean number of traversal iterations divided by SIMD32 utilisation over 8 × 4 tiles, i.e.
  lane-steps.
- **Correctness:** all 56 configurations have 0 hit mismatches against T1.

| View | S_rebuilt (02, steady) | M01 chunk-AADF + masks | M01 chunk-Cheb + masks | S_naadf_reset (02, before repair) | S_exact_reset |
|---|---|---|---|---|---|
| site grazing 20 m, primary eff | 40.1 | 52.7 (1.31×) | 60.7 (1.51×) | 74.5 (1.86×) | 68.5 (1.71×) |
| site aerial 25 m, primary eff | 43.5 | 53.8 (1.24×) | 57.4 (1.32×) | 87.8 (2.02×) | 83.1 (1.91×) |
| near site, looking away, primary eff | 30.9 | 37.7 (1.22×) | 39.2 (1.27×) | 37.3 (1.21×) | 32.5 (1.05×) |
| far from site, primary eff | 33.9 | 46.5 (1.37×) | 52.8 (1.56×) | 36.7 (1.08×) | 34.4 (1.01×) |
| site grazing, sun shadow eff | 11.9 | 14.4 (1.21×) | 15.8 (1.33×) | 20.8 (1.75×) | 20.4 (1.71×) |
| site aerial, sun shadow eff | 19.9 | 24.6 (1.24×) | 26.7 (1.34×) | 33.2 (1.67×) | 32.1 (1.61×) |

What the table shows:

- In steady state, 02's AADF needs 18–27% fewer lane-steps than 01's masks with a chunk AADF. Converting the
  1.22–1.37× ratios: 1 − 1/1.22 = 0.18 and 1 − 1/1.37 = 0.27.
- The chunk AADF beats 01's Chebyshev cube on every view, by 4–13%.
- Until repaired, 02's sectors are 1.7–2.0× worse than masks over the edited site.

What the table cannot show:

- Steps are a CPU proxy. GPU cost per step differs: an AADF step reads 4 B of distance data and has a longer exit
  computation, while a mask step is a bit test.
- The world is synthetic.

Positions and decision:

- **Position A (02 / c-gpu):** AADF with exact incremental SAT repair, spread over at most 2 ticks.
- **Position B (01 / c-dest):** masks plus a chunk AADF. They never degrade and are trivially cheap to repair: this
  world has 64 × 8 × 64 = 32,768 chunks.

**Deciding experiment.** B-AADF-1 (here: steps, plus instructions per step from B-ISA), then B2-INS (real GPU).

**Rule.**

- Adopt A only if both hold:
  1. its steady-state p50 primary GPU time on SC1–SC5 is ≤ 0.85× B's on LOW and on MID;
  2. under DS5, the exact repair completes within ≤ 2 ticks while the work meter stays under its cap.
- Otherwise adopt B.
- Until real GPU data exists, use this proxy from B-ISA instruction counts on Polaris: (steps × VALU instructions per
  step) for A must be ≤ 0.85× that of B.

**Default for implementation now: B.** It is simpler, it has no transient degradation, and its data is a subset of
A's. Keep the sector AADF behind a format flag so that A can be layered on later.

### 2.2 O2. Far field: two-tier DAG (01 N5) vs clipmap LOD bricks

- **DAG side:** 01 proposes a deduplicated DAG beyond the LOD0 window, expecting large memory savings in repetitive
  far geometry.
- **Clipmap side:** 02, 05 and c-gpu prefer one brick format at every LOD in the clipmap. It is simpler, has one
  traversal kernel (D18), and edits propagate trivially.
- **Decide with:** B-FAR, rule already pre-registered by 01. Adopt the DAG only if it is ≥ 2× smaller at equal ray
  cost on W-TG-L and W-CITY at LOD ≥ 3.
- **Default:** clipmap bricks.

### 2.3 O3. Producing LOD0 on LOW: seed + journal with CPU generation, baked LOD0, or an integer dual generator

This is the largest CPU risk.

The CPU generator is too slow for LOW:

- 05's generator produces LOD0 at 318–347 m²/s per core [MEAS r05]. A MID sprint needs 4.3–4.6 cores [EST r05].
- c-skep H2 computes that a LOW sprint needs about 35–39 core-ms per tick, against an 8 core-ms target.
- Only terrain was measured; real content costs more per m², by an unknown factor (c-skep H5).
- Cold start at an unvisited destination takes 27–61 s, which fails S3 [MEAS r05].

The three positions:

- **(a) Keep CPU generation.** Rely on caching, velocity prefetch, an adaptive LOD0 radius and SIMD (05).
- **(b) Ship baked LOD0 chunks for authored areas** and accept the disk cost.
- **(c) Integer-exact dual generator (c-skep §6).**
  - The GPU generates render-only LOD0, bit-identical to the CPU's.
  - The CPU materialises only the chunks that simulation or edits touch.

**Deciding experiments.**

- B-STR-2: LOD0 m²/s per LOW core with a content mix of terrain, forest and city, in LOW units through CAL-1.
- B-GEN-X: GPU/CPU bit-exactness, and the area that simulation actually touches.
- B-COLD-1: time to first playable frame at an unvisited destination.

**Rule.**

- If B-STR-2 ≥ 550 m²/s per LOW core: choose (a).
- Else, if B-GEN-X is bit-exact and the area touched is ≤ 25% of the render LOD0 intake: choose (c).
- Else choose (b) for authored regions, plus a speed cap on LOW.
- In every case the save format stays seed + journal (D5).

### 2.4 O4. L2 structural solver

The candidates:

- 03's two-level PCG. 03 measured 196–377 iterations, against 798 for block-Jacobi; a warm start saves 6.6–7.6%
  [MEAS r03].
- A sparse LDLᵀ factorisation with rank updates. One factorisation per structure is amortised over its damage
  events, which suits DS5 storms.
- L1.5 statics only, with L2 reserved for residuals that are statically indeterminate (c-skep).

03 measured that coarse and local solves underpredict stress by 8–77%, so they cannot replace a global solve.

**Decide with:** B-ST-1 and B-ST-5.

**Rule.** Choose the cheapest method that meets all three:

1. ≤ 48 core-ms in LOW units to reach a 10⁻² residual on the 27.6 k-node building with LL pinned at 9 MiB;
2. a bounded backlog under DS5, converging ≤ 2 s after the last event (B-ST-6);
3. no missed fracture against the full RBSM reference on the DS4 suite.

### 2.5 O5. Dynamic bodies in secondary rays: renderer overlay or body BVH

- **Overlay:** OBB proxies only in primary rays, plus a screen-space or VSRC approximation for shadows and GI.
- **BVH:** a per-frame body BVH traced by shadow and GI rays.
- c-dest wants one owner: body LOD and bake priority decide which bodies matter.
- **Decide with:** B-BODY-1, which counts bytes and steps per ray against body count (450 / 900 / 2,300) here, and
  times them on GPU later.
- **Rule:** BVH if its p99 cost is ≤ 0.3 ms at the tier's body budget on MID. Otherwise overlay, with baked contact
  shadows.

### 2.6 O6. Granularity of temporal history validation

- The candidates are per-brick generation, per-4³-block generation, or per-voxel validation (c-dest F6).
- **Decide with:** B-HIST-1 on lavapipe. This is a quality test only; timings there are meaningless.
- **Workloads:** DS10 (fire with granular collapse) and DS5.
- **Rule:** choose the coarsest granularity whose FLIP error is ≤ 1.1× that of voxel validation and whose rejected
  history is ≤ 2× the voxel level.

### 2.7 O7. Smoothing at 2.5 cm

- 01 N4 proposes a dual-grid trilinear surface.
- The alternatives are normal-only smoothing, or none.
- **Decide with:** B-SMOOTH. Measure FLIP error against a supersampled reference, and the extra steps per ray.
- **Rule:** adopt N4 only if FLIP improves by ≥ 15% at ≤ 10% more steps per ray.

### 2.8 O8. Low-sun shadows

- At a 3° sun the shadow cost is 1.6–4.8× that at 35° [MEAS c-gpu E2].
- The choices: sun depth map only, traced shadow rays inside a near radius, or a horizon-angle map.
- **Decide with:** B-L5 and B-L8. Count steps here, judge quality on lavapipe, time on GPU later.
- **Rule:** traced near shadows within the radius at which p99 shadow-ray cost stays ≤ 0.6 ms on LOW at a 3° sun.
  Everything beyond comes from the map.

### 2.9 O9. VSRC page granularity

- Page allocation is 1.2–6.6× the visible tiles [MEAS c-gpu E6].
- **Decide with:** B-L14, with pages of 4³, 8³ and 16³ tiles on SC1–SC5 plus a ride at 20 m/s.
- **Rule:** choose the smallest page whose allocator operations per frame stay ≤ 2,000 p99 [ALLOC], and which has
  the lowest p99 of allocated tiles divided by visible tiles.

### 2.10 O10. Debris bake policy

- The candidates:
  - bake every detached component;
  - bake by size and visibility class, with the rest becoming granular or deleted with mass booked in the ledger;
  - bake lazily on first contact.
- **Decide with:** B-BAKE+ on DS1–DS4 and DS10.
- **Rule:** choose the policy with the lowest p99 bake core-ms per tick that keeps PH-1 = 0 and keeps ≥ 95% of
  visible debris mass as bodies within 10 ticks.

### 2.11 O11. HIGH-tier GI add-on

- The candidates:
  - VSRC only, with more rays per tile;
  - ReSTIR GI terminating into VSRC (04);
  - Split Radiance Cascades.
- D18 prefers a parameter of VSRC.
- **Decide with:** B-L15+, comparing FLIP and frames-to-converge (GX-5) at equal GPU ms on HIGH (real GPU).
- **Rule:** an add-on is adopted only if it improves FLIP by ≥ 20% at equal time.

### 2.12 O12. Moving matter: water and granular

- The candidates:
  - surface heightfield plus brick edits;
  - a separate moving-matter layer with its own sparse bricks (c-dest);
  - particles for flow plus voxels at rest.
- **Decide with:** B-MM-1 and B-FL-1 on DS7 (dam breach) and DS9 (avalanche).
- **Rule:** choose the option with the lowest per-tick upload bytes that holds the per-tick field meters under cap and
  PH-1 = 0. An ADR is required before any water rendering.

### 2.13 O13. Binding model

- The candidates:
  - binding arrays, which are Vulkan-only and need waterfall loops on AMD;
  - a few large segmented storage buffers (c-gpu M4).
- **Decide with:** B-BIND, the adapter limits on all three APIs plus B-ISA instructions per access.
- **Default:** segmented buffers, sized by `max_storage_buffer_binding_size`.

---
## 3. Prioritised benchmark plan

### 3.1 Canonical workloads

All workloads are deterministic: a seed plus an input stream, using 06's replay format. The sizes below are
definitions made here, except where a report is cited.

| Id | Content | Size |
|---|---|---|
| W-TG | Terrain, grass and scattered rubble (the c-dest world) | 4096 × 512 × 4096 voxels = 102.4 × 12.8 × 102.4 m |
| W-TG-L | The same generator at horizon scale (c-skep L3: 02's world was too small for horizon views) | 16384 × 1024 × 16384 voxels = 409.6 × 25.6 × 409.6 m |
| W-CITY | An 8 × 8 grid of report 03's test building on terrain. Each building is 12.49 M voxels in 27,648 bricks. | 256 × 256 m; ≈ 0.80 G (G) voxels [ESTIMATE: 64 × 12.49 M] |
| W-RUB | Rubble field: W-TG plus a 10 m-radius, 3 m-tall pile, plus the debris after DS4 | as W-TG |
| W-LIT | Literature scenes for B-REP-LIT: Sponza-class interiors voxelised at 2.5 cm | per scene |
| SC1–SC5 | 07's camera paths: forest/grass, dense city, cave/interior, rubble field, water and fire | 60 s each |
| DS1–DS6 | 07's destruction scenarios: DS1 blast r = 2 m; DS2 20 m tree; DS3 50 × 50 m field cut; DS4 collapse of 03's building; DS5 10 blasts/s at r = 1 m for 60 s; DS6 artillery at 500 m | per 07 §2.1 |
| DS7 | Dam breach: a 100 × 100 m lake released, 10⁶ active columns (c-skep) | 60 s |
| DS8 | Forest fire front over 1 km² of fuel (c-skep) | 120 s |
| DS9 | Sand avalanche with 10⁴–10⁵ active 10 cm cells (c-skep) | 30 s |
| DS10 | Fire through a timber district plus a granular slope failure, 60 s (c-dest's "DS7", renumbered here) | 60 s |
| ST1–ST4 | 07's streaming runs: sprint at 10 m/s, vehicle at 40 m/s, cold fast travel, flight | per 07 |

### 3.2 Runnable in this container: CPU and lavapipe

The "Here" column means:

- **c**: deterministic counters, or relative CPU timing on an idle VM;
- **l**: lavapipe, correctness and quality only.

All CPU timings carry the `x86-64-v3` build, the date and the machine, and are converted to LOW units only through
CAL-1.

Thresholds without a cited source are [ALLOC] (pre-registered here).

| Pri | Id | Compares | Workload | Metrics | Decision rule | Here |
|---|---|---|---|---|---|---|
| 1 | CAL-1 | Calibration suite on this VM vs one LOW PC and one MID PC. The suite has 5–8 kernels: popcount-heavy, pointer-chasing, streaming, branchy scalar, f32 SIMD. | suite | ns per kernel; per-tier conversion factor with range | Until the factors are published, every core-ms budget is labelled "unvalidated" | c (VM half) |
| 1 | B-ISA | `vx_trace` variants (O1 A/B, workgroup 8×8 vs 8×4, T4 cell mask) compiled offline through the RADV null device | WGSL kernels | VGPRs, waves per SIMD, spills, VALU instructions per step, for polaris10, navi10 and navi33 | No spills and ≥ 5 waves per SIMD on Polaris, or restructure before any B1 run | c |
| 1 | B-DET-2 / B-SIMD-DET | Same replay with 1, 2, 3 and 7 workers; schedule fuzzing; `x86-64-v3` vs AVX-512 builds | DS1–DS10, 10⁴ ticks | per-lane state hashes per tick | Any mismatch fails CI | c |
| 1 | B-ORACLE-1 | CPU twin vs lavapipe vs f64 tie-aware oracle | 2²⁰ rays per view on W-TG, W-CITY, W-RUB | hit mismatches; ties | Class I: 0 mismatches. Class F: 0 outside oracle ties. | l |
| 1 | B-GOLD-1+ | Exact integer goldens; FLIP image goldens keyed by llvmpipe version | SC1–SC5 frames 0, 60, 600 | hash equality; FLIP mean and p99 | Hash change without an ADR fails; FLIP p99 > 0.05 fails | c, l |
| 2 | B-AADF-1 | O1: A (02 sectors + bricks, steady and reset) vs B (masks + chunk AADF) vs Chebyshev | W-TG, W-RUB, W-CITY, W-TG-L; 4 views; primary and sun rays at 960 × 544 | mean, p99, eff lane-steps; B-ISA instructions per step; repair core-ms after DS5 events | A only if steps × instructions ≤ 0.85× B and repair ≤ 2 ticks; else B | c |
| 2 | B-REP-1 / B-REP-LIT | B8P bytes (with optional aids) vs 02's format | W-TG, W-CITY, W-RUB, W-LIT | B per surface voxel; B per brick; VRAM at the LOD0 window | Within 1.5× of 01 Table A, or re-derive the VRAM budgets | c |
| 2 | B-FMT-1 | Each optional header aid on vs off | as B-REP-1, plus 2²⁰ rays | bytes; steps per ray; bytes per ray | Keep an aid only if (Δ bytes per ray × rays) < (Δ steps × instructions per step) saving, by B-ISA | c |
| 2 | B-COW-1 | Brick-level vs chunk-level copy-on-write | DS1–DS10 | upload B per frame, p99 and max; collateral ratio; allocator operations | Already decided by c-gpu E3 (brick); kept as a regression test with cap ≤ 8 / 16 / 32 MB per frame | c |
| 2 | B-DEST-1+ / B-EDIT-SLICE | Work meters per subsystem under admission and slicing | DS1–DS10 plus adversarial cases (07 N7) | max of Σ meter / cap per tick; main-thread edit µs; ledger diff | Every meter ≤ cap every tick; main thread ≤ 0.5 ms; PH-1 = 0 | c |
| 2 | B-TICK | Work/span tick accounting with W = 2 workers (LOW) | DS1–DS10, SC1 | T₁, T∞, Brent bound, stall ms, per-tick peak / average | Span ≤ 12 ms in LOW units; stall = 0; peak ≤ 1.25× average | c |
| 2 | B-ST-1 / B-ST-5 / B-ST-6 | O4: PCG two-level vs sparse LDLᵀ with rank updates vs L1.5-first | 03's building (27.6 k nodes); DS4; DS5 | core-ms to a 10⁻² residual with LL = 9 MiB; backlog; time to converge; missed fractures | ≤ 48 LOW core-ms; converge ≤ 2 s after the last event; 0 missed fractures | c |
| 2 | B-STR-2 / B-GEN-X / B-COLD-1 | O3: CPU generator (content mix) vs integer dual generator vs baked LOD0 | 1 km² mixed terrain, forest and city; ST1–ST4 | m²/s per LOW core; CPU/GPU bit-exactness; area touched by simulation as % of LOD0 intake; seconds to first frame | See O3 | c, l (GPU bits) |
| 3 | B-CONN-1 | Incremental BCG L0 vs full rebuild | DS1, DS4, DS5 | ms per edit; equality of component labels | ≤ 1 ms p99 per edit on 03's building, labels identical | c |
| 3 | B-RB-1..3, B-CCD-1 | TGS-Soft stacks, piles, tunnelling | 450 / 900 / 2,300 bodies | µs per body per tick; penetration depth; missed CCD | ≤ 7 µs per body (LOW units); 0 tunnelling at 40 m/s | c |
| 3 | B-FL-1 / B-GR-1 / B-FIRE-1 | Integer fields | DS7, DS8, DS9 | ns per column-step; active-cell counts; ledger | Per-tick meter ≤ cap; PH-1 = 0 | c |
| 3 | B-BAKE+ | O10 policies | DS1–DS4, DS10 | bake core-ms per tick, p99; % of visible debris mass as bodies at 10 ticks | See O10 | c |
| 3 | B-PERSIST-1 | kill -9 at random ticks, then reload | DS4, DS10 | ledger and state-hash equality after reload | 100% equality over 100 kills | c |
| 3 | B-RES / B-STR-5+ | Residency: O(Δ) scan vs full scan; budget-driven q | ST1–ST4 | µs per frame; bytes in flight; PENDING reads by physics | O(Δ) ≤ 0.2 ms p99; 0 PENDING reads | c |
| 3 | B-BODY-1 | O5: overlay vs BVH, counter part | W-RUB with 450 / 900 / 2,300 bodies | steps and bytes per secondary ray | Feeds the GPU rule in O5 | c |
| 3 | B-FAR | O2: DAG vs clipmap at LOD ≥ 3 | W-TG-L, W-CITY | MB; steps per ray | DAG only if ≥ 2× smaller at equal steps (GPU confirms) | c |
| 3 | B-HIST-1 | O6 | DS10, DS5 on SC4 | FLIP; % of history rejected | See O6 | l |
| 3 | B-SMOOTH | O7 | W-TG, W-RUB | FLIP against a 4× supersampled reference; steps | See O7 | l |
| 3 | B-L5 / B-L8 / B-L14 | O8 and O9, counter part | SC1–SC5 at sun 3° and 35°; ride at 20 m/s | shadow steps per pixel; tiles allocated / visible; new tiles per frame | See O8 and O9; new-tile cap ≥ 1.3× p99 demand | c, l |
| 3 | B-L-correctness | VSRC, sky, froxels: furnace tests and energy conservation | Cornell-like voxel box; SC1 | radiance error against a path-traced reference | ≤ 5% mean error after convergence; GX-5 frame counts | l |
| 4 | B-AUD-OBJ | Audio L1 / L2 gates: modes against FEM, BEM radiation, click detector, loudness, underruns | 08's object set; DS5 (14k events/s ensemble) | mode error; dB error; clicks; M_max; underruns over 30 min | modes within 2%; BEM within 1 dB; 0 clicks; 0 underruns (AU-1) | c |
| 4 | B-AUD-CPU | Audio tiers A/B/C against budget | DS5, SC5 | core-ms per 16.67 ms in LOW units | ≤ 10.8 / 22.5 / 51.7 core-ms (c-aud budgets; derivation in §5.3) | c |
| 4 | B-ARCH-3 | Compile-time gates | workspace | `cargo check` wall time; leaf rebuild; whether wgpu builds when only simulation crates are built | Leaf edit ≤ 1 s; `cargo test -p vx-struct` never builds wgpu | c |
| 4 | B-NAV-1/2, B-ANIM-1 | 06's navigation and animation | DS1 on W-CITY | HPA* ms; repair ms per blast | HPA* ≤ 0.5 ms; repair ≤ 2.5 ms (06 measured 0.39–0.48 and 2.4) | c |

### 3.3 Deferred to real GPUs

These run on one reference card per tier, at least the GTX 1060 or RX 580, the RTX 3060 and the RTX 4090. Each uses
≥ 5 runs and PresentMon plus timestamp queries (07 §3.4).

| Pri | Id | Compares | Workload | Metrics | Decision rule |
|---|---|---|---|---|---|
| 1 | B1 | Primary trace | SC1–SC5 including W-TG-L horizon views | p50 / p99 ms of P3 | LOW ≤ 3.0 ms at 720p; MID ≤ 2.0 ms at 1080p. On failure, apply 02 §8.1's fallbacks in order. |
| 1 | B2-INS | O1 on GPU | as B-AADF-1 plus DS5 | P3 ms, steady and post-edit; repair ms | See O1 |
| 1 | B-ROOF | Roofline: bytes per ray vs ALU per ray | incoherent rays (142–542 B per ray [MEAS c-gpu]) vs primary (23–41 B) | achieved GB/s; instructions per second | Bandwidth-bound kernels get the format-compaction priority |
| 2 | B-L6 | Total lighting | SC1–SC5 | ms per pass | ≤ 3.6 / 5.1 / 5.4 ms [ALLOC r07]; HIGH-120 ≤ 3.0 ms |
| 2 | B-BODY-1 (GPU) | O5 | W-RUB with the tier's body budget | ms | BVH if p99 ≤ 0.3 ms on MID |
| 2 | B-BIND | O13 | all APIs | instructions per access; limits | Segmented buffers unless binding arrays save ≥ 10% of P3 on all three vendors |
| 2 | B6 | Upload path: mapped ring vs write_buffer vs transfer queue | DS5, ST2 | µs of copy; frame p99 | Transfer queue only if copy time is > 0.5 ms p99 on the graphics queue |
| 2 | PF-1..5 | Full frame | SC1–SC5, DS1–DS10 | p50 / p99 / p99.9 / max; hitch counts | 07 §2.2 acceptance |
| 3 | ME-1 / ME-2 | Memory | 30 min soak | VRAM and RSS peaks | ≤ 2 / 4 / 14 GB VRAM; ≤ 3 / 6 / 12 GB RAM |
| 3 | B-L15+ | O11 | HIGH | FLIP at equal ms; GX-5 | See O11 |
| 3 | B-2AFC | Synthesised vs recorded sounds, human listeners | c-aud's object set | correct out of 200 | ≤ 118 / 200 correct. This needs the recording programme. |

---
## 4. Provisional Rust workspace layout

### 4.1 Principles

The layout refines 06 §6.1 against the skeleton that already exists: `vx-core`, `vx-json`, `vx-reflect`, `vx-trace`,
`vx-image`, `vx-wav`, `vx-jobs`, `vx-bench`. Crate names are hyphenated.

1. **Dependencies point one way.** A crate in layer Ln depends only on layers below it. Simulation crates never
   depend on presentation crates.
2. **Presentation depends on contracts, not on simulation.** Presentation crates depend on the contract crates
   `vx-epoch`, `vx-voxel` and `vx-lod`, never on `vx-sim`. Edits inside the simulation therefore do not rebuild the
   renderer or the audio stack, and the reverse also holds.
3. **Heavy external dependencies sit at the leaves**, one crate each:
   - `wgpu`: `vx-gpu` only;
   - `winit`: `vx-platform`;
   - `zstd`: `vx-io`.
   - `cargo test -p <any simulation crate>` must never compile wgpu or winit. Gate B-ARCH-3.
4. **Contract crates are small and change only through an ADR**: `vx-voxel`, `vx-epoch`, `vx-lod`, plus the schema
   in `vx-material`. Agents working in parallel code against them. When a contract changes, every dependent rebuilds
   (06: a 12-crate cascade took ≈ 1 s on synthetic code [MEAS r06]), and the ADR records the cost.
5. **Rules for every crate:**
   - no proc-macro crates in L0–L2;
   - `unsafe` only in named modules (`*_unsafe.rs`) with SAFETY comments, as AGENTS.md rule 7 requires. They are
     concentrated in `vx-gpu`, `vx-audio-out`, `vx-platform` and `vx-jobs`.
6. **Testing.** Each crate owns its oracle tests: optimised path against reference path (AGENTS.md rule 3). Benches
   use `vx-bench`.

### 4.2 Crates

| Layer | Crate | Responsibility | Depends on (workspace) |
|---|---|---|---|
| L0 | `vx-core` (exists) | Math re-exports (glam); fixed point; deterministic transcendentals (`dmath`); counter-based RNG; hashing; generational handles and pools; bitsets; Morton codes | — |
| L0 | `vx-json` (exists) | JSON value type; lenient parser; canonical writer | — |
| L0 | `vx-reflect` (exists) | `macro_rules!` records: defaults, JSON I/O, JSON Schema, field paths | vx-json |
| L0 | `vx-trace` (exists) | Profiling spans, counters, histograms, work meters; Chrome-trace export | vx-core, vx-json |
| L0 | `vx-image` (exists) | PNG with its own DEFLATE; PPM; PFM; FLIP-ready float images | vx-core |
| L0 | `vx-wav` (exists) | WAV read and write | vx-core |
| L1 | `vx-jobs` (exists) | Deterministic pool, tick task graph, ordered combine, fixed-latency jobs, work/span accounting | vx-core, vx-trace |
| L1 | `vx-voxel` | **Contract.** B8P brick, palette, chunk, `BrickId` and generation, `EditOp` / `EditReport` / `VoxelQuery`; mask and distance builders; mass-ledger counts. Class I. | vx-core |
| L1 | `vx-lod` | **Contract.** `LodPolicy`, clipmap math, focus points, `SimProfile` window radii | vx-core |
| L1 | `vx-epoch` | **Contract.** Presentation epoch: dirty brick lists, body poses, field slices, light-change regions, audio event records | vx-core, vx-voxel |
| L1 | `vx-material` | Material table (render, physics and acoustic properties), schema, hot reload | vx-core, vx-reflect, vx-json |
| L1 | `vx-raycast` | CPU twin of every GPU traversal kernel. Shared layout constants, tie-aware oracle, step counters. Gameplay ray queries, clamped to the simulation window. | vx-core, vx-voxel |
| L1 | `vx-space` | Free-space labelling shared by navigation, flight and the audio air graph | vx-core, vx-voxel, vx-jobs |
| L1 | `vx-io` | Region files (zstd-3), command journal, checkpoints, crash consistency | vx-core, vx-voxel, vx-json |
| L1 | `vx-gen` | Chunk-local deterministic generator programs (SDF, grammar, L-system); integer core | vx-core, vx-voxel, vx-material, vx-reflect |
| L2 sim | `vx-world` | Chunk storage, TLSF segments, brick copy-on-write and repack, edit admission and slicing, residency (O(Δ)), PENDING handling, distance-field upkeep | vx-voxel, vx-lod, vx-io, vx-gen, vx-jobs, vx-material, vx-epoch, vx-trace |
| L2 sim | `vx-struct` | BCG; structural stages L0, L1, L1.5 and L2; fracture certificates; N3 bake | vx-voxel, vx-material, vx-jobs, vx-trace |
| L2 sim | `vx-rigid` | TGS-Soft solver, voxel point shells, CCD, sleeping | vx-core, vx-voxel, vx-jobs, vx-trace |
| L2 sim | `vx-fields` | Integer granular cellular automaton, virtual-pipe water, fire grid, mass ledger | vx-voxel, vx-material, vx-jobs, vx-trace |
| L2 sim | `vx-nav` | Bit-parallel column walk masks, HPA*, flow fields, steering, blast repair | vx-space, vx-jobs |
| L2 sim | `vx-anim` | Skeletons, clips, IK, bone-fragment poses | vx-core, vx-reflect |
| L2 sim | `vx-entity` | Typed entity tables | vx-core, vx-reflect |
| L2 sim | `vx-sim` | Tick function, commands, `SimProfile`, replay, snapshots, state-hash lanes, epoch publication | vx-world, vx-struct, vx-rigid, vx-fields, vx-nav, vx-anim, vx-entity, vx-epoch, vx-raycast, vx-jobs |
| L2 pres | `vx-gpu` | wgpu device, WGSL preprocessor and hot reload, staging ring (µs budget), segmented buffers, timestamp queries | vx-core, vx-trace |
| L2 pres | `vx-light` | VSRC, sun map and near shadow rays, sky, clouds, froxels | vx-gpu, vx-raycast, vx-voxel, vx-epoch, vx-lod, vx-material |
| L2 pres | `vx-render` | Frame graph P0–P7, visibility buffer, OBB proxies, resolve, TAAU, post, debug views | vx-gpu, vx-light, vx-raycast, vx-voxel, vx-epoch, vx-lod, vx-material, vx-image |
| L2 pres | `vx-audio-synth` | Modal, FEM and BEM tables; contact; statistical surfaces; ensemble renderer | vx-core, vx-material, vx-epoch, vx-wav |
| L2 pres | `vx-audio-prop` | Air graph, Eyring reverb, FDN, HRTF | vx-core, vx-space, vx-epoch, vx-material |
| L2 pres | `vx-audio-out` | Output backends (ALSA through dlopen, WASAPI, CoreAudio); constant-latency scheduler | vx-core |
| L2 pres | `vx-audio` | Mixer and LOD; glues synthesis, propagation and output | vx-audio-synth, vx-audio-prop, vx-audio-out, vx-epoch, vx-jobs |
| L3 | `vx-platform` | Window and input (winit adapter) | vx-core |
| L3 | `vx-ctl` | VXP server: method registry, schema, stdio and TCP transports | vx-json, vx-reflect, vx-trace |
| L3 | `vx-test` | Golden images (FLIP port), exact hash goldens, scenario runner traits, replay verification | vx-core, vx-json, vx-image, vx-wav, vx-trace |
| L3 | `vx-audio-qa` | 10's objective audio checks (AR(32) clicks, loudness, mode fit) | vx-core, vx-wav |
| L3 | `vx-bench` (exists) | Benchmark harness: records to `docs/benchmarks`, icount mode, CAL-1 suite | vx-core, vx-json, vx-trace |
| L4 | `vxe` | Engine runner: headless, VXP, replay | vx-sim, vx-render, vx-audio, vx-ctl, vx-platform, vx-test, vx-bench |
| L4 | `vxctl` | CLI client for VXP | vx-json, vx-ctl |
| L4 | `vx-mcp` | Optional MCP shim over VXP | vx-json, vx-ctl |

### 4.3 Parallel development by isolated agents

- **Contracts first.** Freeze `vx-voxel`, `vx-epoch`, `vx-lod` and the `vx-material` schema at the end of M1 (§6).
- **Independent tracks.** After that, five tracks can proceed with no shared files:
  1. world and streaming: `vx-world`, `vx-io`, `vx-gen`;
  2. destruction: `vx-struct`, `vx-rigid`, `vx-fields`;
  3. render: `vx-gpu`, `vx-render`, `vx-light`;
  4. audio: the `vx-audio*` crates;
  5. tooling: `vx-ctl`, `vx-test`, `vx-bench`.
- **CPU twin before GPU code.** `vx-raycast` is the specification of GPU traversal. A render agent changes a kernel and
  its CPU twin in the same change, and B-ORACLE-1 gates it.
- **Fakes for the integration surface.** Each track tests against recorded epochs or replays from `vx-test`. No track
  needs another track's implementation to run its tests.

---

## 5. End-to-end architecture

### 5.1 Data flow

```
[platform thread]  input events --> Command(tick = N+1) --> command queue (journaled by vx-io before effect)
                                                        |
[sim, fixed 60 Hz; vx-sim on vx-jobs, W = cores - 2]    v
  T1 commands, gameplay, scripts, AI decisions (focus points update vx-lod windows)
  T2 edit admission: EditOp -> slices (SimProfile edit budget, work units); far edits -> fixed-latency jobs
  T3 vx-world apply: brick COW into edit arena, masks, chunk distance field, mass ledger, EditReport
  T4 vx-struct: incremental BCG L0 -> L1 max-flow -> L1.5 section statics -> L2 jobs (fixed latency, certificate)
        -> fractures -> N3 bake (O10 policy) -> new bodies
  T5 vx-rigid: TGS-Soft, point shells, CCD, contact events
  T6 vx-fields: granular, water, fire (integer), ledger check
  T7 vx-nav repairs, vx-anim poses
  T8 state-hash lanes, replay ring, work meters
  T9 publish epoch E(N): dirty BrickIds + gens, body poses, field slices, light-change regions, audio events
                                                        |
                 +--------------------------------------+-----------------------------+
                 v                                                                    v
[render, per display frame; interpolates E(N-1) .. E(N)]                [audio thread; constant latency]
  P0 staging ring: brick payloads, masks, headers (µs budget)            events -> contact / modal / ensemble
  P1 scatter into pools; distance-field segments                          air graph update from dirty regions
  P2 OBB proxies (bodies, characters) -> visibility buffer                Eyring + FDN, HRTF, mixer
  P3 primary trace (vx_trace) -> visibility buffer                        -> vx-audio-out backend
  P4 resolve + materials
  L  VSRC tile updates (budgeted; light-change regions first), sun map + near shadow rays, sky, froxels
  P5 TAAU   P6 particles / water surface / smoke   P7 post (AgX), UI
[background, below tick priority]  residency (O(delta)), generation (O3), decompression, pack I/O
```

Latency contracts [ALLOC]:

- **Input to command:** ≤ 1 tick.
- **Local edit to visible:** the edit is in epoch N+1 and on screen at the next frame, so ≤ 2 frames at 60 Hz.
- **Structural collapse after damage:** a latency class in ticks per `SimProfile` (DE-5 restated).
- **Far edits:** land a fixed number of ticks later.
- **Audio:** an event reaches the output within a constant ≤ 2 audio buffers after its epoch.

### 5.2 GPU frame budgets per tier

The ms of p50 are [ALLOC], adopted from 07 §4.3 with this synthesis's changes. Every value is an estimate until
B1 and B-L6 run.

| Pass | LOW 720p→1080p @60 | MID 1080p→1440p @60 | HIGH 1440p→4K @60 | HIGH-120 | Change from 07 |
|---|---|---|---|---|---|
| P0/P1 upload + scatter | 0.5 | 0.5 | 0.4 | 0.3 | GPU edit operators dropped (D23); budget in µs (D21) |
| P2 bodies and characters | 1.0 | 1.0 | 0.8 | 0.5 | O5 decides secondary-ray cost |
| P3 primary trace | 3.0 | 2.0 | 1.0 | 0.8 | B1 rule; O1 may lower it |
| P4 resolve + materials | 0.4 | 0.5 | 0.5 | 0.3 | — |
| Lighting, atmosphere, post | 3.6 | 5.1 | 5.4 | 3.0 | HIGH-120 uses MID-class VSRC parameters (D18) |
| TAAU | 0.5 | 0.6 | 0.8 | 0.5 | — |
| Particles, water surface, smoke | 1.0 | 1.2 | 1.0 | 0.5 | O12 |
| GPU cosmetic simulation | 0.5 | 0.8 | 1.5 | 0.3 | never feeds simulation state (D1) |
| UI and debug | 0.2 | 0.2 | 0.2 | 0.1 | — |
| **Sum / reserve against 12.5 or 6.25 ms** | 10.7 / 1.8 | 11.9 / 0.6 | 11.6 / 0.9 | 6.3 / −0.05 | MID: dynamic resolution floor at 900p internal. HIGH-120: cut particles to 0.45 ms. |

### 5.3 CPU tick budgets per tier

Units are core-ms per 16.67 ms tick, in LOW units after CAL-1. Available capacity is (cores − 1) × 16.67 × 0.75
(07's correction), with 4 / 8 / 16 cores [ESTIMATE]:

- LOW: 3 × 16.67 × 0.75 = **37.5**
- MID: 7 × 16.67 × 0.75 = **87.5**
- HIGH: 15 × 16.67 × 0.75 = **187.5**

| Subsystem | LOW | MID | HIGH | Source |
|---|---|---|---|---|
| Physics, structure, fields | 8 | 16 | 40 | 03 / 06 [EST]. Within it, L2 has 1.6 / 3.2 / 8; storms use the latency class (D28), not more budget. |
| Audio (synthesis + propagation + render) | 10.8 | 22.5 | 51.7 | c-aud: 0.65 / 1.35 / 3.1 cores × 16.67 ms [ESTIMATE from EST c-aud]. 06 had allowed 5.0 / 12.6 / 24.1. |
| Navigation, animation, gameplay, inspection | 3.0 | 5.5 | 10.5 | 06 §4.4 rows summed |
| Streaming and generation: **target** | 8 | 16 | 32 | 06 [ALLOC] |
| **Sum at target** | **29.8** | **60.0** | **134.2** | fits in 37.5 / 87.5 / 187.5 |
| Streaming and generation: **demand with the measured generator** | 35–39 (c-skep H2) | 72–77 (r05: 4.3–4.6 cores) | not measured | |
| **Sum at measured demand** | **≈ 57–61** | **≈ 116–121** | — | does not fit on LOW or MID. O3 must close it. |

The main thread stays ≤ 4 ms (≤ 3 ms at 120 Hz), PF-3. Its only jobs are input, tick orchestration, interpolation and
submission.

**Rule.** If O3 cannot bring generation to its target, generation runs below tick priority and its quality drops
(07). LOW also gets a traversal speed cap: c-gpu E4 already found the VSRC new-tile cap saturated at 20 m/s.

### 5.4 Memory budgets per tier

The caps are adopted from 07 §4.4 [ALLOC]:

| | LOW | MID | HIGH |
|---|---|---|---|
| VRAM cap | 2.0 GB | 4.0 GB | 14.0 GB |
| RAM cap | 3.0 GB | 6.0 GB | 12.0 GB |

VRAM:

- **World geometry and materials:** 0.60 / 1.60 / 5.0 GB, against estimates of 0.37 / 1.31 / 4.5 GB [EST r05] and
  0.235 / 0.82 / 2.8 GB [EST r01]. B-REP-LIT reconciles the four estimates (c-skep M2).
- **Lighting:** 0.10 / 0.20 / 0.65 GB [EST r04: 95 / 200 / 640 MB].
- **Render targets:** 0.15 / 0.35 / 0.90 GB.
- **Dynamic bodies:** 0.15 / 0.30 / 0.80 GB.
- **Fluids and particles:** 0.10 / 0.25 / 0.80 GB.
- **Upload staging:** 3 × the per-frame cap.
- **Reserve:** 0.68 / 1.0 / 5.45 GB.

RAM:

- **World near field and journal:** 0.6 / 1.5 / 4.0 GB.
- **Simulation planes and BCG:** 0.4 / 0.8 / 2.0 GB.
- **Bodies:** 0.1 / 0.3 / 0.8 GB.
- **Audio:** 0.15 / 0.25 / 0.5 GB allocated, against c-aud's ≈ 50 MB estimate.
- **Reserve:** 1.05 / 2.15 / 3.1 GB.
- For comparison, the reference engine measured 8.0 GB of RAM [READ by r07].

Two more rules:

- **No memory scales with world size.** PF-8: RSS for a 64 km² world ≤ 1.05× RSS for a 1 km² world.
- **Disk:** the journal grows with edits. Checkpoints compact it, and region files hold zstd-3 chunk blobs.

---
## 6. Phased roadmap with verifiable milestones

ADR numbering continues after the existing `docs/adr/0001-dependency-compile-time.md`.

Every milestone ends with three updates:

- `docs/STATUS.md`, listing every `// STUB:`;
- benchmark records in `docs/benchmarks/`;
- `docs/DEPENDENCIES.md` entries for any new dependency.

"Gate" means a command or record that a reviewer can re-run.

| Milestone | Scope | Exit gates (all must hold) | Unblocks |
|---|---|---|---|
| **M0 Foundations** (in progress) | `vx-core`, `vx-json`, `vx-reflect`, `vx-trace`, `vx-image`, `vx-wav`, `vx-jobs`, `vx-bench` | (1) `cargo test --workspace` and `cargo clippy --workspace -D warnings` pass. (2) The `dmath`, RNG and hash goldens are exact across the `x86-64-v3` and AVX-512 builds. (3) The `vx-jobs` ordered-combine test gives 1 bit pattern over 1,000 runs with 1–7 workers and schedule fuzzing. (4) The `vx-bench` icount mode, with LL pinned to 9 / 16 / 32 MiB, has a record in `docs/benchmarks`. (5) The VM half of CAL-1 is recorded. (6) ADRs written: 0002 determinism contract (D1–D4); 0003 workspace layering (D7, §4); 0004 benchmark discipline (D8). | M1 |
| **M1 Voxel contract and CPU twin** | `vx-voxel`, `vx-lod`, `vx-epoch`, `vx-raycast`; the W-TG, W-CITY and W-RUB generators as test fixtures | (1) Optimised edits match the reference voxel-array implementation with 0 mismatches over 10⁶ random `EditOp`s (AGENTS.md rule 3). (2) Every traversal mode matches T1 with 0 hit mismatches on 2²⁰ rays per view, on all workloads. (3) Records for B-REP-1, B-REP-LIT and B-FMT-1. (4) B-AADF-1 on CPU plus ADR 0008, traversal acceleration (O1, provisional until B2-INS). (5) Contracts frozen: ADR 0005 voxel format (D11); 0006 `BrickId`, copy-on-write and epochs (D10, D12); 0007 `LodPolicy` and focus points (D20, D2). | M2, M3, M4, M6 |
| **M2 World, persistence, generation** | `vx-io`, `vx-gen`, `vx-world` | (1) Generator determinism: 0 mismatches between serial and parallel runs, and between the two build targets. (2) B-STR-2 with a content mix and B-GEN-X (CPU part), plus ADR 0009, LOD0 production (O3). (3) B-PERSIST-1: 100 of 100 kill-and-reload runs give equal hashes. (4) B-COW-1 and B-RES: upload ≤ cap, O(Δ) scan ≤ 0.2 ms, 0 PENDING reads. (5) ADR 0010 on edit admission, plus DE-2 meters under DS1–DS6 for geometry-only edits. | M4, M7 |
| **M3 GPU path on lavapipe** | `vx-gpu`, `vx-render` (P0–P4, direct sun, debug views), `vxe --headless` | (1) B-ORACLE-1: 0 Class I mismatches; Class F mismatches only at oracle ties. (2) B-ISA in CI: no spills and ≥ 5 waves per SIMD on Polaris for `vx_trace`. (3) B-GOLD-1+ goldens for SC1–SC5 frames. (4) Simulation crates build and test without wgpu (B-ARCH-3). (5) ADR 0011 on GPU API and kernel rules (D16, D19, D21–D23, O13 default). | M5, M8 |
| **M4 Destruction** | `vx-struct`, `vx-rigid`, `vx-fields`, `vx-sim` | (1) B-CONN-1: labels identical to a full rebuild. (2) B-ST-1, B-ST-5 and B-ST-6 decide O4; ADR 0012. (3) B-RB-1..3 and B-CCD-1 pass. (4) B-DET-2 over DS1–DS10 with 1, 2, 3 and 7 workers: hashes equal. (5) PH-1 = 0 over 10⁵ ticks. (6) B-TICK: span ≤ 12 ms in LOW units and stall = 0, or a documented `SimProfile` change. (7) B-BAKE+ decides O10. (8) B-MM-1 and B-FL-1 decide O12; ADR 0013. | M7, M9 |
| **M5 Lighting** | `vx-light` | (1) Furnace and energy tests within ≤ 5% of the path-traced reference. (2) GX-5 frame counts on lavapipe. (3) B-L5, B-L8 and B-L14 counters decide O8 and O9 provisionally. (4) B-HIST-1 and B-SMOOTH decide O6 and O7. | M8, M9 |
| **M6 Audio** (parallel from M1; c-aud phases A0–A6) | the `vx-audio*` crates and `vx-audio-qa` | (1) B-AUD-OBJ gates pass: modes within 2% of FEM, BEM within 1 dB, 0 clicks, 0 underruns over 30 min of DS5. (2) B-AUD-CPU within the §5.3 budgets. (3) WAVs and objective reports committed under `docs/audio/`. (4) Patent US 9,937,422 reviewed before the affected propagation code is written. (5) The recording programme has started. B-2AFC is deferred until the recordings exist. | M9 |
| **M7 Tooling and agents** | `vx-ctl`, `vxctl`, `vx-mcp`, the `vx-test` scenario runner | (1) A VXP JSONL session replays DS4 with identical state hashes. (2) Hash-lane bisection locates an injected divergence to the exact tick and subsystem. (3) Every acceptance criterion with Here = c runs in CI with work meters asserted. | M9 |
| **M8 Real-GPU campaign** (deferred; needs hardware) | one PC per tier | (1) The hardware half of CAL-1. (2) B1, B2-INS (finalises O1), B-ROOF, B-L6, B-BODY-1 (O5), B-BIND (O13), B6, B-L15+ (O11). (3) PF-1..5 and ME-1/2 per tier. (4) An ADR fixes the tier presets. | M9 |
| **M9 Integration and flagship demo** | the game crate and demo world | Every criterion in `docs/ACCEPTANCE.md` is met on all three tiers, with records. `STATUS.md` is complete. The 2AFC listening gate passes. | — |

Critical path: M0 → M1 → M2 → M4 → M9, with M3 → M5 → M8 alongside.

O3 is the item most likely to move the schedule. It needs B-STR-2 with real content early in M2.

---

## 7. Main risks

1. **LOW and MID CPU budgets do not close at measured generator speed** (§5.3). Mitigation: O3, ordered by its
   decision rule, with a speed cap as the last resort.
2. **All GPU numbers are uncalibrated FP32-scaled estimates, probably ±2×** (07 §4.3). Mitigation:
   - B-ISA and bytes-per-ray counters here;
   - B1 first in M8;
   - the B1 fallbacks in 02 §8.1 are pre-registered.
3. **wgpu feature gaps**: binding arrays, subgroup operations, a transfer queue. Mitigation: segmented buffers as the
   default, and `as_hal` only behind a measured need.
4. **Synthetic content bias** (c-skep M2). Mitigation: B-REP-LIT and the W-LIT scenes; content-mix requirements on
   B-STR-2.
5. **The audio human gate depends on a recording programme.** Mitigation: start it in M6, and keep the objective
   gates independent of it.
6. **The structural L2 solver under storms** (O4). Mitigation: the latency class plus L1.5 filtering, so that a slow
   L2 degrades latency, not frame time.

---

## 8. Sources

### 8.1 Corpus READ for this synthesis (repository files)

- `/home/user/voxel-game-engine/AGENTS.md`
- `/home/user/voxel-game-engine/docs/research/01-voxel-representation.md` … `10-audio-quality-assurance.md` (all ten)
- `/home/user/voxel-game-engine/docs/research/critiques/gpu-performance.md`
- `/home/user/voxel-game-engine/docs/research/critiques/destruction-physics.md`
- `/home/user/voxel-game-engine/docs/research/critiques/engineering-ai.md`
- `/home/user/voxel-game-engine/docs/research/critiques/skeptic-benchmarks.md`
- `/home/user/voxel-game-engine/docs/research/critiques/audio-realism.md`
- `/home/user/voxel-game-engine/docs/DEPENDENCIES.md`, `docs/STATUS.md`, `Cargo.toml` and `crates/*`

### 8.2 Measurement made here

- `/tmp/claude-0/s/285910156668/scratchpad/proto-synthesis/aadf_vs_masks/`. A copy of c-dest's `aadf_storm`
  prototype with modes 5 and 6 added. The output is in `out_synth.txt` in the same folder.

### 8.3 External sources

Every external source below is cited as the reports and critiques cite it. Whether each was READ or RECALLED is
marked in the citing report. None was re-fetched for this synthesis.

**Reference engine and voxel formats**

- Reference engine: https://github.com/yoshie3000/voxel-engine. Video: https://www.youtube.com/watch?v=UZ0Gs95shx0
  (01, 02, 07).
- NAADF: https://diglib.eg.org/handle/10.1111/cgf70413 (01, 02, c-dest).
- Aokana: https://arxiv.org/abs/2505.02017 (01, 02).
- Hybrid voxel formats: https://arxiv.org/abs/2410.14128 (01).
- ESVO: https://research.nvidia.com/publication/2010-02_efficient-sparse-voxel-octrees (01, 02).
- SVDAG: https://www.cse.chalmers.se/~uffe/HighResolutionSparseVoxelDAGs.pdf (01).
- HashDAG: https://github.com/Phyronnaz/HashDAG (01).
- Voxel ray tracing notes: https://dubiousconst282.github.io/2024/10/03/voxel-ray-tracing (02).
- NanoVDB: https://research.nvidia.com/labs/prl/nanovdb/nanovdb2021.pdf (01).

**Rendering and lighting**

- Teardown frame analysis: https://acko.net/blog/teardown-frame-teardown/ (02, 04).
- Nanite: https://advances.realtimerendering.com/s2021/Karis_Nanite_SIGGRAPH_Advances_2021_final.pdf (02).
- Lumen: https://advances.realtimerendering.com/s2022/SIGGRAPH2022-Advances-Lumen-Wright%20et%20al.pdf (04).
- DDGI: https://research.nvidia.com/publication/2019-05_dynamic-diffuse-global-illumination-ray-traced-irradiance-fields
  (04).
- ReSTIR: https://research.nvidia.com/sites/default/files/pubs/2020-07_Spatiotemporal-reservoir-resampling/ReSTIR.pdf.
  ReSTIR GI: https://research.nvidia.com/publication/2021-06_restir-gi-path-resampling-real-time-path-tracing (04).
- SHaRC: https://github.com/NVIDIA-RTX/SHARC/blob/main/docs/Integration.md (04).
- Split radiance cascades: https://arxiv.org/abs/2607.20384 (04).
- Hillaire sky: https://github.com/sebh/UnrealEngineSkyAtmosphere.
  Nubis: https://www.guerrilla-games.com/read/nubis-cubed.
  AgX: https://github.com/EaryChow/AgX.
  kajiya GI: https://github.com/EmbarkStudios/kajiya/blob/main/docs/gi-overview.md (04).
- WGSL specification: https://github.com/gpuweb/gpuweb/blob/main/wgsl/index.bs (02, c-eng).
- FLIP: https://research.nvidia.com/publication/2020-07_FLIP (07).
- Radeon GPU Analyzer: https://github.com/GPUOpen-Tools/radeon_gpu_analyzer (c-skep; its capability is RECALLED).

**Physics**

- Box2D v3: https://box2d.org/posts/2024/08/releasing-box2d-3.0.
  Soft constraints: https://box2d.org/files/ErinCatto_SoftConstraints_GDC2011.pdf (03).
- Jolt determinism: https://github.com/jrouwe/JoltPhysics/blob/master/Docs/Architecture.md.
  Rapier determinism: https://rapier.rs/docs/user_guides/rust/determinism/ (03, 06).
- PhysX Blast stress solver:
  https://github.com/NVIDIA-Omniverse/PhysX/blob/main/blast/include/extensions/stress/NvBlastExtStressSolver.h (03).
- AVBD: https://graphics.cs.utah.edu/research/projects/avbd/ (03).

**Engine, memory and streaming**

- Rust float semantics, RFC 3514: https://rust-lang.github.io/rfcs/3514-float-semantics.html (c-eng).
- OffsetAllocator: https://github.com/sebbbi/OffsetAllocator.
  TLSF: https://www.cs.york.ac.uk/rts/publications/Masmano2008.html.
  Geometry clipmaps: https://hhoppe.com/proj/geomclipmap/.
  zstd: https://raw.githubusercontent.com/facebook/zstd/dev/README.md (05).
- rustc-perf: https://github.com/rust-lang/rustc-perf.
  PresentMon: https://github.com/GameTechDev/PresentMon/blob/main/README-ConsoleApplication.md (07).
- Bevy remote protocol: https://raw.githubusercontent.com/bevyengine/bevy/main/crates/bevy_remote/src/lib.rs.
  MCP: https://modelcontextprotocol.io/specification/2025-11-25/basic.
  HPA*: https://webdocs.cs.ualberta.ca/~mmueller/ps/hpastar.pdf (06).
- Factorio determinism: https://factorio.com/blog/post/fff-47.
  Teardown multiplayer: https://blog.voxagon.se/2026/03/13/teardown-multiplayer.html (06).

**Hardware and audio**

- Steam hardware survey (summarised by Tom's Hardware):
  https://www.tomshardware.com/pc-components/16gb-gpus-and-8-core-cpus-officially-become-the-most-popular-configs-on-steam-latest-hardware-survey-shows-modern-gamings-growing-hunger-for-more-resources
  (07).
- SADIE HRTF via Resonance Audio: https://github.com/resonance-audio/resonance-audio (09).
