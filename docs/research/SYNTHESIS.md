# SYNTHESIS: decisions, open questions, benchmark plan, crate layout, architecture and roadmap

Status: research-phase synthesis, 2026-12-15. This file is the single input for the ADRs, `docs/ACCEPTANCE.md`,
`docs/ARCHITECTURE.md` and the first implementation milestones. It is built on reports 01–10 and the five critiques
in `docs/research/critiques/`, plus one new measurement made for this synthesis (§2.1, O1).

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
