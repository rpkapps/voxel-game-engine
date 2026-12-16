# ARCHITECTURE.md: engine architecture and subsystem contracts

- **Status:** adopted with [ADR 0001](adr/0001-adopt-research-synthesis-and-adr-process.md)
  (2026-12-15). The basis is `docs/research/SYNTHESIS.md` (SYN): consensus decisions D1–D33 are
  accepted, O1–O13 keep their defaults until their experiments decide, and the crate layout (SYN §4)
  and roadmap M0–M9 (SYN §6) are adopted. [ADR 0024](adr/0024-flagship-demo-sandbox.md) adds three
  crates and track 6 (§3) and amends the roadmap: M3b and M4b are inserted and M9 is redefined as
  the flagship demo (ADR 0024 §22).
- **Changes** need an ADR (AGENTS.md rule 5). The contract crates (§5) freeze at the end of M1;
  the cross-subsystem interfaces are in §6.
- **Acceptance criteria** are in [ACCEPTANCE.md](ACCEPTANCE.md). Criterion ids (PF-1, DE-5, …) refer to it.
- **Evidence tags** are as in ACCEPTANCE.md. All budgets in §8 are allocations [ALLOC] or estimates
  [EST]/[ESTIMATE]. Measurements are the records in `docs/benchmarks/` (B-0001 to B-0009, B-0011
  and B-0012), cited by ACCEPTANCE's Status cells. B-0001 is not a workspace measurement, and
  B-0002 calibrates the VM's noise; the engine's own measurements start with B-0003.
- **TODO** marks anything the sources do not yet specify. Each TODO names the ADR or benchmark
  that must close it.
- **Lead rulings on the open items** (L1–L30) are in
  [ADR 0019](adr/0019-lead-rulings-on-open-items.md), L31–L41 in
  [ADR 0022](adr/0022-lead-rulings-round-2.md), L42–L51 in
  [ADR 0026](adr/0026-lead-rulings-round-3.md), L52–L55 in
  [ADR 0028](adr/0028-lead-rulings-round-4.md) and L56–L60 in
  [ADR 0029](adr/0029-lead-rulings-round-5.md); the statements below follow them.

**Lead-architect rulings** (ADR 0001), binding on everything below:

| Id | Ruling |
|---|---|
| R1 | Simulation outcome never depends on tier, machine load, camera or wall clock (D2, c-eng E1). Tiers change presentation parameters only. `SimProfile` values are fixed per game or world and recorded in saves. |
| R2 | The benchmark/CI baseline is `x86-64-v3` (AVX2 + BMI2 + FMA available to the compiler). Simulation code must not rely on FMA contraction; Rust never contracts implicitly. AVX-512 builds are an equivalence-tested variant. Valgrind gates run on `x86-64-v3` builds. |
| R3 | GPU workgroups are 64 invocations; screen-space kernels use 8×8 (D22). |
| R4 | Audio follows c-aud §8 (`critiques/audio-realism.md`), which supersedes conflicting parts of reports 08–10. The human 2AFC gate and the recording programme are owner dependencies. |
| R5 | ADR 0001 is "Adopt the research synthesis and the ADR process". |

---

## 1. Goals → design

| Goal (AGENTS.md §1; ids from ACCEPTANCE §3) | Design decisions | Main crates | Criteria |
|---|---|---|---|
| G-P1 runtime performance | Trace-first compute rendering, no near-field meshing (D15); P0–P7 frame (D17); wgpu on one queue (D16); 64-invocation workgroups with the B-ISA register gate (D22, R3); main thread limited to orchestration (SYN §5.3) | vx-render, vx-gpu, vx-raycast | PF-1–PF-5, PF-10, PF-11 |
| G-P2 cm-scale voxels | 2.5 cm voxels, B8P 8³ bricks, 512-bit N2 occupancy, u16 palette, rank-compacted indices (D11): 1.1–2.9 B per surface voxel [MEAS r01] | vx-voxel | ME-3, PF-7, DE-4 |
| G-P3 billions of voxels | 64³ chunks; clipmap LOD bricks (O2 default); seed + journal (D5); no memory proportional to world size | vx-world, vx-lod, vx-gen, vx-io | PF-7, PF-8 |
| G-P4 frame rate under destruction | Edit admission and slicing (D13); one immutable epoch per tick (D10); per-brick copy-on-write (D12); work meters (D8); staged structural analysis with a latency class (D28); VSRC caps sized for destruction (D25); fixed-latency jobs | vx-world, vx-struct, vx-epoch, vx-jobs | DE-1–DE-3, DE-6, DE-7, PF-9 |
| G-P5 minimal RAM/VRAM | B8P; TLSF / OffsetAllocator segments, overhead 1.5–3.4% vs buddy 44–46% [MEAS r05]; zstd-3 per 256³ region, 2.9–5.2× [MEAS r05]; O(Δ) residency (D14) | vx-world, vx-io, vx-render (GPU pool, ADR 0021 §7.4) | ME-1–ME-4 |
| G-P6 low end to high end | One algorithm per feature, scaled by parameters (D18); tier presets through `LodPolicy` (D20); one `SimProfile` for all tiers (R1) | vx-lod, vx-render, vx-light | PF-1, PF-6, PF-9 |
| G-P7 loading and streaming | Chunk-local deterministic generator (D5); LOD0 production (O3); O(Δ) residency; staging ring with a µs budget (D21) | vx-gen, vx-io, vx-world, vx-gpu | ST-1–ST-6 |
| G-G1 lighting and atmosphere technology | VSRC (D24); GPU sun depth map plus near shadow rays (O8); Hillaire sky, Nubis-style clouds, froxel fog, AgX (D26); P7 look transform, depth of field and dithering; one cloud transmittance map for every consumer (ADR 0023) | vx-light, vx-render | GX-3, GX-5, GX-8, GX-12, GX-14, GX-15, PF-12, AD-2 |
| G-G2 voxel-native geometry | Trace-first (D15); bodies as OBB proxies that march their brick sets (D17) | vx-render, vx-raycast | GX-1 |
| G-G3 no textures or UVs | 32 B procedural material record with no texture, UV or asset field (ADR 0025 rules 35, 36); per-voxel `pcg3d` variation; procedural noise and weathering (04 §6.2) | vx-material | GX-10 (verifier-added; its lint on 04's checks from M5, ADR 0025 rule 55) |
| G-G4 smooth surfaces | O7: normals from the occupancy gradient by default; 02 N4 dual-grid trilinear surface only if B-SMOOTH passes (ADR 0005) | vx-render | GX-11 (verifier-added) |
| G-G5 dynamic GI | VSRC with budgeted tile updates, light-change regions first (D24, D25) | vx-light | GX-4, GX-5, GX-9 |
| G-G6 weather and volumetrics | Clouds and froxels (D26); weather state as deterministic simulation output (04 §6.7) | vx-light, vx-sim | GX-8, PF-12; weather/cloud quality TODO |
| G-G7 path tracing | Path-trace mode, also the source of golden references (`render.pathtrace_ref`) | vx-render, vx-light | GX-7 |
| G-G8 art direction and world reference | Style as data on the G-G1 technology (ADR 0023): reflected presentation presets and region LUT blending; per-piece tint variants that share physics through `phys_class`; `MaterialId` bands and order; time of day and weather as simulation state; weathering planes (soot, age, wetness, wear); vx-build's masonry, roof and timber rules (ADR 0024) with ADR 0023's look requirements; castle typology and landforms in vx-gen; depth of field per camera, tilt-shift in the builder view only; O14 for vegetation; per-tier vista distance | vx-render, vx-light, vx-material, vx-gen, vx-lod, vx-sim, vx-test | AD-1 to AD-14, GX-12 to GX-16, ME-6 |
| G-D1 everything destructible | CPU-authoritative edits on B8P (D1, D13); no GPU edit operators (D23) | vx-world | DE-4 |
| G-D2 physics-driven destruction | TGS-Soft rigid bodies with voxel point shells (D29); fracture from structural failure; N3 bake (D30) | vx-rigid, vx-struct | PH-4, PH-5, PH-8 |
| G-D3 structural integrity | Brick-component graph (D27); L0 → L1 → L1.5 → L2 with certificates (D28) | vx-struct | DE-5, DE-8, PH-3, PH-7, PH-9 |
| G-D4 material-specific fracture | `PhysMaterial` with fracture pattern and grain (03 §6.2); pattern codes frozen with `Masonry` reserved (ADR 0025 §4), the `phys` table by ADR 0015's M4 revision | vx-struct, vx-material | PH-3; TODO |
| G-D5 persistent rubble | N3 bake into the world; snapshots hold full simulation state (c-dest F7) | vx-struct, vx-io, vx-sim | PH-8, ST-5 |
| G-D6 water, fire, smoke, granular | Integer granular CA on 10 cm cells; integer virtual-pipe water; fire on a 40 cm grid (D29); moving-matter rendering is O12 | vx-fields | PH-6 |
| G-D7 conservation | Exact integer mass ledger; energy ledger (D29, 03 §6.6) | vx-fields, vx-struct, vx-world | PH-1, PH-2 |
| G-D8 construction | `EditOp::Fill` through the same admission path (01 §6.12, ADR 0010); designed construction as `EditOp::Place` ops realised by vx-build's procedural rules from journaled `Design` commands, verified before placement from M4b (ADR 0024 §5–§9) | vx-voxel, vx-world, vx-build | DE-2, DE-7 (edits in general); SB-2, SB-3, SB-8, SB-9, SB-10, SB-11, SB-12; throughput TODO |
| G-A1 no editor | VXP is the only control surface (D9); headless `vxe` | vx-ctl, vxe | AI-2, AI-7 |
| G-A2 autonomous testing | Sessions are replays; per-subsystem hash lanes (D9); work meters in CI (D8); scenario runner; benchmark records | vx-test, vx-bench | AI-6–AI-8 |
| G-A3 procedural models and materials | Generator programs (SDF, grammar, L-system); JSON material tables with a committed generated schema and `material_lint` (ADR 0025 §11) | vx-gen, vx-material | DT-10, GX-10 |
| G-A4 machine-readable inspection | `vx-reflect` schemas for every type; one stats registry with dotted names (c-eng E14) | vx-reflect, vx-trace, vx-ctl | AI-1 |
| G-A5 hot reload | WGSL preprocessor hot reload; JSON config and material reload (presentation tables at a frame boundary, simulation tables through `SetConfig` at a tick boundary, rule tables only between sessions; ADR 0025 §10, rule 27); snapshot-based hot restart (06) | vx-gpu, vx-material, vx-sim | AI-3, AI-4 |
| G-A6 no AI at runtime | VXP compiled out of release builds unless opted in; MCP shim optional (D9, 06) | vx-ctl, vx-mcp | AI-5 |
| G-M1 seamless open worlds | Clipmap streaming with toroidal tables | vx-world, vx-lod | ST-1, ST-2 |
| G-M2 animated characters | Characters as bone fragments (06), after a rigid-parts baseline (ADR 0024 §13); OBB proxies (D17); a kinematic character controller in fixed point (ADR 0024 §13) | vx-anim, vx-render, vx-character | GM-2, SB-14 |
| G-M3 persistent worlds | Seed + command journal + checkpoints (D5, ADR 0017); sandbox sessions add `build_rules_hash` (ADR 0024 §14) | vx-io, vx-sim | ST-5, SB-15 |
| G-M4 navigation through destruction | Column walk masks, HPA*, flow fields, blast repair (SYN §4.2) | vx-nav, vx-space | GM-1 |
| G-M5 environmental audio | c-aud §8 (D31–D33, R4) | vx-audio* | AU-1–AU-11 |
| G-M6 multiple genres | Typed entity tables and scripts (06) | vx-entity, vx-sim | GM-3 (verifier-added) |
| G-M7 procedural worlds | Chunk-local generator (D5) | vx-gen | DT-10 |
| G-M8 flagship demo | A cozy building-and-destruction sandbox (AGENTS.md §1): a design-intent layer realised by procedural rules into ordinary destructible voxels; journaled `Design` commands; verify-then-place; four presentation-only camera modes; a world built at human scale by the same rules and certified offline; the owner's 20-item feature list mapped to homes, milestones and checks (ADR 0024 §23.2) | vx-build, vx-character, vx-sim, game-sandbox; vx-fx (planned) | SB-1–SB-20, PL-1–PL-24, HM-1–HM-7, ST-7 |
| G-E1, G-E6 Rust first, from scratch | std-first crates; own JSON, PNG, WAV, job system and audio backends (SYN §4.2) | all | EN-4a, EN-8 (verifier-added) |
| G-E2 determinism | D1–D5, R1, R2 | vx-core, vx-jobs, vx-sim | DT-1–DT-10 |
| G-E3 minimal dependencies | wgpu, winit and zstd confined to one crate each (D7) | vx-gpu, vx-platform, vx-io | EN-4a–c |
| G-E4 memory safety | `unsafe` only in `*_unsafe.rs` in four named crates (SYN §4.1) | vx-gpu, vx-audio-out, vx-platform, vx-jobs | EN-6 |
| G-E5 fast compilation | Small crates in strict layers (D7): leaf rebuild 0.46–0.56 s vs 1.7–2.0 s monolith [MEAS r06] | all | EN-1–EN-3, EN-5 |

---

## 2. Layers

```
L4 apps         vxe (runner: headless, VXP, replay)      vxctl (VXP CLI)      vx-mcp (optional shim)
                game-sandbox (flagship demo game; uses vxe's interactive loop library)
                 |
L3 edges/tools  vx-platform (winit)  vx-ctl (VXP server)  vx-test  vx-audio-qa  vx-bench
                vx-fixtures (test support: dev-dependencies only)
                 |
L2 simulation   vx-world  vx-struct  vx-rigid  vx-fields  vx-nav  vx-anim  vx-entity  vx-character
                     \______________________________________________________________________/
                                              vx-sim  (tick, SimProfile, replay, hash lanes)
                                                 | publishes epochs (one way)
                                                 v
L2 presentation vx-gpu (wgpu) -> vx-light -> vx-render
                vx-audio-synth   vx-audio-prop   vx-audio-out  -> vx-audio
                 |  (presentation depends on contracts only, never on vx-sim)
L1 contracts    [vx-voxel]  [vx-lod]  [vx-epoch]  [vx-material schema]
L1 shared       vx-raycast (CPU twin)  vx-space  vx-io (zstd)  vx-gen  vx-jobs  vx-build
L0 foundations  vx-core (glam)  vx-json  vx-reflect  vx-trace  vx-image  vx-wav
```

Legend:

- `[ ]` marks a contract crate: frozen at the end of M1, changed only by an ADR.
- In the presentation rows, `A -> B` means B depends on A: `vx-render` depends on `vx-light`, which
  depends on `vx-gpu`.
- The vertical arrow under `vx-sim` is data flow (epochs through `vx-epoch`), not a crate
  dependency.
- Full edges are in §3.

**Rules** (SYN §4.1; [ADR 0003](adr/0003-workspace-layering-and-dependency-policy.md)):

1. Dependencies point downward. Edges inside one layer are allowed only as listed in §3, and the
   graph must be acyclic (ADR 0003). Simulation crates never depend on presentation crates.
2. Presentation crates depend on the contracts `vx-epoch`, `vx-voxel` and `vx-lod`, never on `vx-sim`.
3. Heavy external dependencies sit at the leaves, one crate each:
   - wgpu in `vx-gpu` only;
   - winit in `vx-platform` only;
   - zstd in `vx-io` only.

   `cargo test -p <any simulation crate>` never compiles wgpu or winit (B-ARCH-3, EN-5).
4. A contract change rebuilds every dependent; the ADR records the cost. A 12-crate cascade took
   ≈ 1 s on synthetic code [MEAS r06].
5. No proc-macro crates in L0–L2. `unsafe` only in `*_unsafe.rs` modules with `// SAFETY:` comments,
   concentrated in `vx-gpu`, `vx-audio-out`, `vx-platform` and `vx-jobs` (AGENTS.md rule 7).
6. Each crate owns its oracle tests: optimised path against a reference (AGENTS.md rule 3).
   Benchmarks use `vx-bench`.
7. Determinism lints apply to simulation crates: `Instant::now` / `SystemTime::now` are banned
   through clippy `disallowed-methods`, and a crate-graph test keeps render and camera types out
   (c-eng E1; [ADR 0002](adr/0002-determinism-contract.md)).

---

## 3. Crates

**Tracks** (SYN §4.3; track 6 added by ADR 0024 §22), used as owner tracks below:

| Track | Scope |
|---|---|
| F | foundations (M0) |
| C | contracts and CPU twin (M1) |
| 1 | world and streaming |
| 2 | destruction |
| 3 | render |
| 4 | audio |
| 5 | tooling |
| 6 | flagship demo (ADR 0024) |

**Status** (docs/STATUS.md; checked 2026-12-16):

- The 8 foundation crates are done; M0 met its exit gates on this Linux VM.
- M1: `vx-voxel` (partial), `vx-lod`, `vx-raycast`, `vx-fixtures` (partial) and `vx-epoch`
  (partial) are merged; the `vx-material` schema is decided by ADR 0025 (revision 5, Proposed until
  M1 gate 5's independent verification; the lead's rulings on its open items 1, 3, 4 and 5, and
  item 2 in part, in ADR 0029); the crate is not started.
- Every other crate is **not started**.
- Workspace deps: for merged crates, the edges in their `Cargo.toml` (checked 2026-12-16;
  dev-dependencies marked "dev"), with SYN §4.2's planned edges in brackets where they differ; for
  the other crates, the planned edges. Every edge in use is listed here (ADR 0019 L3).

| Layer | Crate | Responsibility (SYN §4.2) | Workspace deps | External | Track | Milestone | Status |
|---|---|---|---|---|---|---|---|
| L0 | vx-core | glam re-exports, fixed point, `dmath`, counter RNG, hashing, generational handles and pools, bitsets, Morton | — (dev: vx-bench) | glam 0.34 | F | M0 | done |
| L0 | vx-json | JSON value, lenient parser, canonical writer | — (dev: vx-bench) | — | F | M0 | done |
| L0 | vx-reflect | `macro_rules!` records: defaults, JSON I/O, JSON Schema, field paths | vx-json | glam 0.34 | F | M0 | done |
| L0 | vx-trace | spans, counters, histograms, work meters, Chrome trace | vx-json (SYN §4.2: vx-core, vx-json) | — | F | M0 | done |
| L0 | vx-image | PNG with own DEFLATE, PPM, PFM, FLIP-ready float images | — (dev: vx-bench; SYN §4.2: vx-core) | — | F | M0 | done |
| L0 | vx-wav | WAV I/O | — (SYN §4.2: vx-core) | — | F | M0 | done |
| L1 | vx-jobs | deterministic pool, tick graph, ordered combine, fixed-latency jobs, work/span accounting; the submitting thread helps execute its batch (ADR 0019 L6) | — (SYN §4.2: vx-core, vx-trace) | — | F | M0 | done |
| L1 | **vx-voxel** | **Contract.** B8P brick, palette, chunk, `BrickId`/generation, `EditOp`/`EditReport`/`VoxelQuery`, mask and distance builders, ledger counts; Class I | vx-core | — | C | M1 | partial |
| L1 | **vx-lod** | **Contract.** `LodPolicy`, clipmap math, focus points, `SimProfile` window radii | vx-core | — | C | M1 | done |
| L1 | **vx-epoch** | **Contract.** Epoch record (voxel part; later parts by ADR 0021 §3, whose tags are reserved), `EpochLog`, `EpochProducer`, merge, `Mirror`, event records (`BuildFx` from M3b, audio events from M4) | vx-core, vx-voxel (dev: vx-bench, vx-fixtures, vx-jobs) | — | C | M1 | partial (merged 321686a; ADR 0021 revision 7 in 3b6f844) |
| L1 | vx-material | Material tables (render, physics, acoustic), **schema (contract, ADR 0025)**: `MaterialId` bands and roles, `phys_class` (ADR 0023), versioned tables with canonical bytes, `material_hash` and `material_view_hash`; simulation tables changed through journaled `SetConfig` at a tick boundary, rule tables fixed per session, presentation tables hot-reloaded at a frame boundary; the snapshot history that presentation and audio read; `material_lint` (id order and bands at M1; albedo, F0 and emitter luminance from M5) | vx-core, vx-reflect, vx-json | — | C (schema) | M1 (schema) | not started |
| L1 | vx-raycast | CPU twin of every GPU traversal kernel; layout constants, tie-aware oracle, step counters; gameplay rays clamped to the simulation window (M2; not in M1) | vx-core, vx-voxel, vx-jobs (dev: vx-bench, vx-fixtures, vx-lod; SYN §4.2: vx-core, vx-voxel; ADR 0026 L50) | — | C | M1 | done for M1 (gate 2 passes, B-0007) |
| L1 | vx-space | Free-space labelling for navigation, flight and the audio air graph | vx-core, vx-voxel, vx-jobs | — | 4 | M6 (audio air graph); M9 (navigation) | not started |
| L1 | vx-io | Region files (zstd-3), journal, checkpoints, crash consistency | vx-core, vx-voxel, vx-json | zstd | 1 | M2 | not started |
| L1 | vx-gen | Chunk-local deterministic generator programs (SDF, grammar, L-system); integer core; macro landforms, vegetation seeding and static terrain snow; the castle typology design generator (ADR 0023 §12), realised through vx-build (ADR 0024); castles, ruins and the city certified offline by the world-plan build (ADR 0024 §3, §21) | vx-core, vx-voxel, vx-material, vx-reflect; vx-build (from M9, ADR 0024 §22 point 1) | — | 1 | M2; M9 (vx-build edge) | not started |
| L1 | vx-build | Design-element records and style schema; the character record; G1 clamping; derived features (doors, stairs, roofs, supports, junctions, dependent details, lanterns, ivy hosts); masonry layout; realisation into `Place` payloads (`IfEquals`, `Overwrite`, `ReplaceLoose`) and the `Restyle` remap; LOD-direct realisation beyond the LOD 0 window, the per-stone tint rule, at most 4 materials per brick, `MaterialId` bands, decks at least 2 voxels thick and static snow on built matter (ADR 0023's requirements, ADR 0024 §22 point 7); work estimates; `build_rules_hash`. Class I; counts as a simulation crate for ADR 0002 §6 and DT-8 (ADR 0024 §4) | vx-core, vx-voxel, vx-material, vx-reflect | — | 6 | M3b | not started |
| L2 sim | vx-world | Chunk storage, brick copy-on-write in its CPU store (ADR 0021 §7.4), admission and slicing, O(Δ) residency, PENDING, distance-field upkeep | vx-voxel, vx-lod, vx-io, vx-gen, vx-jobs, vx-material, vx-epoch, vx-trace | — | 1 | M2 | not started |
| L2 sim | vx-struct | BCG, L0/L1/L1.5/L2, certificates, N3 bake | vx-voxel, vx-material, vx-jobs, vx-trace | — | 2 | M4 | not started |
| L2 sim | vx-rigid | TGS-Soft, point shells, CCD, sleeping | vx-core, vx-voxel, vx-material, vx-jobs, vx-trace | — | 2 | M4 | not started |
| L2 sim | vx-fields | Granular CA, virtual-pipe water, fire grid, ledger | vx-voxel, vx-material, vx-jobs, vx-trace | — | 2 | M4 | not started |
| L2 sim | vx-nav | Column walk masks, HPA*, flow fields, steering, blast repair | vx-space, vx-jobs | — | 6 | M9 (GM-1) | not started |
| L2 sim | vx-anim | Skeletons, clips, IK, bone-fragment poses; a rigid-parts character baseline first (ADR 0024 §13) | vx-core, vx-reflect | — | 6 | M4b (rigid parts); M9 (bone fragments) | not started |
| L2 sim | vx-entity | Typed entity tables; the demo's design-element, build-anchor, focus and character tables (ADR 0024 §4) | vx-core, vx-reflect | — | 6 | M3b | not started |
| L2 sim | vx-character | Kinematic character controller: fixed-point capsule against voxel occupancy, step-up, ground probe, depenetration after every voxel writer (T7); footstep events; reads vx-build's character record (ADR 0024 §11, §13) | vx-core, vx-voxel, vx-build, vx-reflect, vx-material (foliage passability, if the character ADR keeps it in a material table; ADR 0025 rule 29) | — | 6 | M4b | not started |
| L2 sim | vx-sim | Tick function, commands (`Design` included), `SimProfile`, replay, snapshots, hash lanes, epoch publication; the `weather` module (`SunState`, `WeatherState` and their journaled Commands; ADR 0023 §6); the build and verification queues (ADR 0024 §6, §9). Stage 0 (M3b, ADR 0024 §19) runs T1, a stub T2, T3 on M1's `VoxelWorld`, T8 and T9, with only the edges whose crates exist by then | vx-world, vx-struct, vx-rigid, vx-fields, vx-nav, vx-anim, vx-entity, vx-character, vx-build, vx-voxel, vx-epoch, vx-material, vx-raycast, vx-jobs | — | 2 / 6 | M3b (stage 0); M4 (full pipeline); M4b (character, verify-then-place) | not started |
| L2 pres | vx-gpu | wgpu device, WGSL preprocessor and hot reload, staging ring (µs budget), segmented buffers (the adapter's `max_storage_buffer_binding_size`; 128 MiB on default-limits adapters, ADR 0022 L33), timestamps; surface and swapchain presentation: format, present mode, resize, lost or outdated surface (ADR 0024 §4) | vx-core, vx-trace | wgpu 31 (`ash` only via `as_hal`) | 3 | M3; M3b (surface) | not started |
| L2 pres | vx-light | VSRC, sun map + near shadow rays, sky, clouds, froxels (with local lights in fog, light shafts and one cloud transmittance map for every consumer, ADR 0023) | vx-gpu, vx-raycast, vx-voxel, vx-epoch, vx-lod, vx-material | — | 3 | M5 | not started |
| L2 pres | vx-render | Frame graph P0–P7, visibility buffer, OBB proxies (the demo's ghost overlay included), resolve, TAAU, post (AgX, look transform with region LUT blending, depth of field, bloom, dithering; ADR 0023), debug views (with the sculpture view); photo mode's path-tracer accumulation (ADR 0024 §13.5); GPU pool: the TLSF allocator in `vx-gpu`'s segments (ADR 0006 §4, D14), copy-on-write into the pool, deferred frees and repack (ADR 0006 §2 as amended by ADR 0021) | vx-gpu, vx-light, vx-raycast, vx-voxel, vx-epoch, vx-lod, vx-material, vx-image | — | 3 | M3 (P0–P4); M3b (P7 UI, minimal display transform); M4b (P6); M5 (P5 TAAU, P7 post) | not started |
| L2 pres | vx-fx | Planned (the planned ADR: Cosmetic effects and ambient life): build and removal debris, puffs, motes, pollen, birds, chimney smoke and settle motion; reads the epoch's `BuildFx` and event records; never read by the simulation; until it exists these effects live in vx-render P6 (ADR 0024 §4, §8.1) | vx-gpu, vx-epoch, vx-material, vx-core | — | 6 | the M4b+ track | not started |
| L2 pres | vx-audio-synth | Modal/FEM/BEM tables, contact, statistical surfaces, ensemble | vx-core, vx-material, vx-epoch, vx-wav | — | 4 | M6 | not started |
| L2 pres | vx-audio-prop | Air graph, Eyring, FDN, HRTF | vx-core, vx-space, vx-epoch, vx-material | — | 4 | M6 | not started |
| L2 pres | vx-audio-out | ALSA (dlopen), WASAPI, CoreAudio; constant-latency scheduler | vx-core | `windows-sys` (WASAPI), Planned in DEPENDENCIES.md (ADR 0016, ADR 0019 L23); `cpal` stays rejected except as a possible optional, feature-gated backend (c-aud §8.7) | 4 | M6 | not started |
| L2 pres | vx-audio | Mixer and LOD | vx-audio-synth, vx-audio-prop, vx-audio-out, vx-epoch, vx-jobs | — | 4 | M6 | not started |
| L3 | vx-platform | winit adapter: window and input behind the platform trait (ADR 0003 §3; ADR 0024 §4) | vx-core | winit 0.30 | 6 | M3b | not started |
| L3 | vx-ctl | VXP server | vx-json, vx-reflect, vx-trace | — | 5 | M7 | not started |
| L3 | vx-test | Golden images (FLIP port), hash goldens, scenario runner, replay verification, `art_stats`, SC-ART captures and the unflagged pop detector (ADR 0023); the `HeroPath` record, the HM-2 runner and the hero suite (ADR 0024 §17.1) | vx-core, vx-json, vx-image, vx-wav, vx-trace | — | 5 | M2 (source scans, ADR 0020 §8); M3 (FLIP port, goldens, `HeroPath`, HM-2 runner); M3b (session files replayed through vxe, replay verification); M4 (offline digest recorder, ADR 0021 §10.3); M7 (scenario runner, VXP sessions, the hero suite) (ADR 0024 §4) | not started |
| L3 | vx-audio-qa | AR(32) click detector, loudness, mode fit (std only) | vx-core, vx-wav | — | 4 | M6 | not started |
| L3 | vx-bench | Records to `docs/benchmarks`, icount mode, CAL-1 suite | — (SYN §4.2: vx-core, vx-json, vx-trace) | — | F / 5 | M0 | done |
| L3 | vx-fixtures | M1 fixture worlds (W-TG, W-RUB-M1, W-CITY, W-TG-L) and their views; the W-LIT scenes (W-LIT-FORT, W-LIT-CLIFF, W-LIT-FACADE: CC0 glTF models voxelised at 2.5 cm; assets fetched by `tools/m1/fetch-w-lit.sh`, not committed; B-0011); test support: only dev-dependencies, examples, benches and tools may use it (ADR 0026 L50) | vx-core, vx-voxel, vx-jobs, vx-json (planned: vx-material, added when it is implemented; ADR 0029 L58) | — | C | M1 | partial |
| L4 | vxe | Engine runner: headless, VXP, replay; the interactive loop (platform thread, fixed 60 Hz ticks, interpolation, main thread ≤ 4 ms per PF-3) as a library target for game crates (ADR 0024 §4) | vx-sim, vx-render, vx-audio, vx-ctl, vx-platform, vx-test, vx-bench | — | 3 / 6 | M3 (`--headless`); M3b (interactive loop) | not started |
| L4 | vxctl | VXP CLI client | vx-json, vx-ctl | — | 5 | M7 | not started |
| L4 | vx-mcp | Optional MCP shim | vx-json, vx-ctl | — | 5 | M7 | not started |
| L4 | game-sandbox | The flagship demo game (working name until the owner names it): sketch UI, cameras, input mapping, style and world-plan data, owner-run entry points; no simulation code (ADR 0024 §4) | vxe, vx-sim, vx-build, vx-platform, vx-render, vx-raycast, vx-reflect, vx-json, vx-core | — | 6 | M3b; M4b; M9 | not started |

Planned edges to `vx-epoch` (ADR 0021 §10.4): `vx-test → vx-epoch` (the offline digest recorder,
by M4), `vxe → vx-epoch` (M3) and `vx-ctl → vx-epoch` (M7). Each enters the table above when the
crate first uses it (ADR 0019 L3).

External dependency evidence:

- glam is the only Accepted crate in `docs/DEPENDENCIES.md`. wgpu (ADR 0011), winit (ADR 0003),
  zstd (ADR 0017) and `windows-sys` (ADR 0016) are listed there as Planned (ADR 0019 L23); each
  becomes Accepted only in the commit that adds it to a `Cargo.toml`, with its measured clean-build
  cost.
- wgpu + glam pulls 83 crates on Linux; adding winit makes 150 [MEAS c-eng E5].
- The wgpu closure takes 240–268 CPU-s for a clean dev build [MEAS c-eng E5].
- zstd 0.14.5: 4 crates (10 with build dependencies), 5.3 s clean debug [MEAS r06].

---

## 4. Per-tick data flow and latency (SYN §5.1)

```
[platform thread]  input events --> Command(tick = N+1) --> command queue (journaled by vx-io before effect)
                   game UI (ADR 0024 §6): stroke released --> Command::Design; ghost preview: one background job
                                                        |
[sim, fixed 60 Hz; vx-sim on vx-jobs, W = cores - 2]    v
  T1 commands, gameplay, scripts, AI decisions (focus points update vx-lod windows)
     Design: G1 clamp, design tables, vx-build regeneration in the build queue (fixed-latency, quota Q_b) and,
     from M4b, the verification queue (quota Q_v) (ADR 0024 §6, §9); character controller from Player input (M4b)
  T2 edit admission: EditOp -> slices (SimProfile edit budget, work units); far edits -> fixed-latency jobs
     destruction edits first; due vx-build jobs -> Place ops, one per element;
     Place slices in the op's order, never split (ADR 0024 §8)
  T3 vx-world apply: brick copy-on-write in the CPU store, masks, chunk distance field,
        mass ledger, EditReport
  T4 vx-struct: incremental BCG L0 -> L1 max-flow -> L1.5 section statics -> L2 jobs (fixed latency, certificate)
        -> fractures -> N3 bake (O10 policy) -> new bodies
  T5 vx-rigid: TGS-Soft, point shells, CCD, contact events
  T6 vx-fields: granular, water, fire (integer), ledger check
  T7 vx-nav repairs, vx-anim poses; character depenetration after every voxel writer (M4b, ADR 0024 §11)
  T8 state-hash lanes, replay ring, work meters
  T9 publish epoch E(N) (ADR 0021): voxel part; from M3b BuildFx records;
     from M4 bodies, field slices, audio events
                                                        |
                 +--------------------------------------+-----------------------------+
                 v                                                                    v
[render, per display frame; interpolates E(N-1) .. E(N)]                [audio worker jobs → SPSC ring →
                                                                         real-time audio thread
                                                                         (ADR 0021 §7.5, C8);
                                                                         constant latency]
  P0 staging ring: brick payloads, masks, headers (µs budget)            events -> contact / modal / ensemble
  P1 scatter into pools; distance-field segments                          air graph update from dirty regions
  P2 OBB proxies (bodies, characters, ghosts) -> visibility buffer        Eyring + FDN, HRTF, mixer
  P3 primary trace (vx_trace) -> visibility buffer                        -> vx-audio-out backend
  P4 resolve + materials
  L  VSRC tile updates (budgeted; light-change regions first), sun map + near shadow rays, sky, froxels
  P5 TAAU   P6 particles / water surface / smoke   P7 post (AgX, look transform; DoF here or before P5), UI
     milestones: P5 and P7 post from M5, P6 from M4b, the UI pass from M3b (ADR 0024 §22)
[background, below tick priority]  residency (O(delta)), generation (O3), decompression, pack I/O
                                   ghost previews run ahead of all of these (ADR 0024 §6)
```

- The journal records input `Command`s, not derived `EditOp`s (c-dest F7;
  [ADR 0017](adr/0017-persistence-seed-journal-checkpoints.md); confirmed by ADR 0019 L16).
  Replay time on load and the checkpoint interval are TODO until B-PERSIST-1 measures them (M2).
- Threads (06 §6.3): one main/sim thread; W = available cores − 2 workers; one low-priority
  background queue; one real-time audio thread. The main/sim thread executes tick jobs alongside
  the workers: `vx-jobs` lets the submitting thread help execute its batch until it completes
  (ADR 0019 L6).

**Latency contracts** [ALLOC SYN §5.1]:

| Path | Contract | Criterion |
|---|---|---|
| Input → command | ≤ 1 tick | — |
| Local edit → visible | in epoch N+1, on screen at the next frame: ≤ 2 frames at 60 Hz | DE-3 |
| Detach after damage | ≤ 1 tick after the admitting slice (L0) | DE-5 (i) |
| Structural collapse after damage | a latency class in ticks per `SimProfile`, N_L2 = TODO (ADR 0012) | DE-5 (ii) |
| Bulk edit | fully applied within K ticks, deterministic and recorded; K = TODO (B-EDIT-SLICE; ADR 0010). ≤ 64 k bricks converge within ≤ 30 ticks of admission, counting every slice (ADR 0019 L13); paced `Place` ops follow DE-3's paced-construction note (ADR 0024 §8) | DE-3, DE-7 |
| Design command → placement visible | command at tick + 1; generation due at d_i = max(t, d_(i−1)) + max(1, ⌈w_i ÷ Q_b⌉) in the build queue (Q_b TODO, B-BUILD-2); then as a bulk edit, after destruction edits: first slice on screen ≤ 2 frames after it applies; every slice within 2 ticks of the op's declared schedule when Q_b does not bind (DE-3's paced-construction note); waits before the first slice on the wait meter (ADR 0024 §6, §8, §11) | DE-3, SB-8 |
| Verify-then-place (M4b) | L0–L1.5 in the tick, L2 as a fixed-latency job in the verification queue on its own quota Q_v (ADR 0024 §9); if L2 cost scales linearly with nodes (an assumption), at Q_v = 1.6 LOW core-ms per tick ≈ 19 ticks for a 10 m wall, ≈ 94 for a tower and ≈ 452 for a castle glued into one structure [DERIVED in ADR 0024 §9 from EST c-dest F4 and ADR 0019 L5], before c-skep H3's 2.0–2.9× | SB-11 |
| Far edit | lands at due tick t + k; k from a deterministic work estimate (ADR 0010 §4) | DT-7 |
| Audio | constant ≤ 2 audio buffers after its epoch; onset = t_event·fs + L_sched, L_sched = 1 tick + 1 quantum ≈ 19.3 ms (c-aud §8.5); the quantum is 128 frames (ADR 0019 L10); render-ahead in M6 would make it 1 tick + 2 quanta and ≤ 3 buffers (ADR 0022 L32) | AU-6 |
| Audio propagation parameters | one tick plus smoothing, ≈ 60–130 ms (09 §4.2) | — |

---

## 5. Subsystem contracts: contract crates

### 5.1 `vx-voxel`: format, keys, queries, edits

Decided by [ADR 0005](adr/0005-voxel-format-b8p.md),
[ADR 0006](adr/0006-brickid-copy-on-write-repack-and-presentation-epochs.md) and
[ADR 0010](adr/0010-edit-admission-and-slicing.md). Sources: 01 §6, D11–D13, c-gpu F2/L3/L4, c-dest §6.

**Units and keys (01 §6, 05 §6.10)**

| Item | Definition |
|---|---|
| Voxel size | `VOXEL = 0.025 m`, a build constant (also the only resolution on every tier: D18, ADR 0011 §4) |
| World coordinate | `IVec3` (i32) voxel coordinates |
| Brick | 8³ voxels; `BrickKey = IVec3 >> 3` |
| Chunk | 64³ voxels (8³ bricks); 01: `ChunkKey = IVec3 >> 6`. 05 uses `ChunkKey { lod: u8, x, y, z: i32 }`. TODO: one definition (ADR 0005/0007) |
| Region | 256³ voxels, the zstd-3 disk unit; 05: `RegionKey = ChunkKey >> 2` |
| `MaterialId` | `u16`, 0 = empty / air |
| `BrickId` | stable 32-bit id, assigned at residency and retired at eviction, never changed by edits (D12) |
| Generation | per `BrickId`, bumped only when that brick's occupancy or materials change; `u16` (02, c-gpu) |

**Brick payload (B8P, 01 §6)**

```
u32 header : palette_len:8 | idx_bits_log2:3 (0,1,2,4,8,16 -> 0..5, 7 = none) | full:1 | has_sdf:1 | rsv:19
[u64; 8] occ   (omitted if full; bit i = block(2x2x2)*64 + x4 + 4*z4 + 16*y4, "N2 layout": one u64 per 4^3 block)
[u16; k] palette (padded to 4 B)
[u32; ...] indices in rank order at idx_bits
```

- Lookup takes at most 7 popcounts (01 §6.2). Payloads are 87–133 B per mixed brick [MEAS r01].
  Storage is in 16 B granules within 64 KiB pages, allocated deterministically (LIFO per class).
- Optional header aids, all off until B-FMT-1 shows a win (D11):
  - the T4 4³-cell mask;
  - a coverage byte;
  - exposed-only compaction when the index width is ≥ 4 bits.
- TODO (ADR 0005): c-gpu L3 asks to align `occ` to 8 B. With a u32 header, 2 of 8 words straddle
  32 B sectors. c-gpu L3 also asks to interleave masks and split hot data from cold.

**Chunk node (01 §6)**

```
u32 flags | lod:4 | uniform_mat:16;  u32 brick_ref_base;  u32 edit_version;  u32 rsv;
[u64; 8] nonempty_brick_mask;  [u64; 8] full_brick_mask;
[u32; popcount] brick_ref: bit31 = uniform -> material in low 16 bits; else payload offset (16 B units)
```

- A chunk entry is one of: empty with distance data; uniform; or a pointer. 01's empty form holds
  one Chebyshev distance d of 0–15 chunks. ADR 0019 L15: the entry stays **8 bytes**, and its
  empty form holds six per-direction chunk distances (+x, −x, +y, −y, +z, −z) of 4 bits each,
  capped at 15 (24 bits), beside the kind tag.
- Top level: a GPU toroidal table of 8-byte chunk entries per LOD, and a CPU
  `BTreeMap<ChunkKey (Morton), ChunkSlot>`.
- O1 default B adds a chunk-level AADF. The sector AADF sits behind a format flag
  ([ADR 0008](adr/0008-traversal-acceleration.md)). **TODO (M1, `vx-voxel`; ADR 0019 L15):** the
  exact bit layout, documented here, with round-trip tests for every kind and the CPU traversal
  twin tested against a brute-force reference.
- `BrickId` placement is **Proposed** (ADR 0006 §1): a per-chunk side array parallel to `brick_ref`,
  confirmed for the M1 implementation by ADR 0019 L14 (B-ID-1 and B-COW-1 can still overturn it
  through a new ADR).
  Generation and `light_page` live in dense arrays indexed by `BrickId`, and none of them moves on
  repack.
  - c-gpu F2 proposed the payload header instead (+4 B). ADR 0006 rejects it because uniform
    bricks have no payload.
  - c-dest F2 proposed (LOD, toroidal coordinate) identity.
  - The dirty-set definition is c-dest's: edited bricks plus exposure neighbours, with a
    per-4³-block mask (ADR 0019 L14).

**Interfaces (01 §6.12)**

```rust
pub type MaterialId = u16; // 0 = empty
pub struct BrickOcc(pub [u64; 8]);
pub trait VoxelQuery {
    fn material(&self, p: IVec3) -> MaterialId;
    fn brick_occupancy(&self, b: BrickKey) -> BrickView<'_>;   // Empty | Uniform(m) | Mixed(&payload)
    fn overlap(&self, aabb: IAabb, filter: MatFilter) -> OverlapSummary;
    // No `raycast` here (ADR 0020 §10, §11): rays are vx_raycast::cast / Tracer::cast.
}
pub enum EditOp {
    Carve { shape: SdfShape, filter: MatFilter },
    Fill  { shape: SdfShape, mat: MaterialId, replace: MatFilter },
    ExtractFragment { voxels: FragmentSelection },
    BakeFragment    { id: FragmentId, pose: Pose },
    Place           { slices: Vec<PlaceSlice>, mode: PlaceMode },   // ADR 0024 §8
}
pub struct EditReport { pub removed: MatCounts, pub added: MatCounts, pub dirty: Vec<BrickKey> /* Morton-sorted */ }
pub trait VoxelStore: VoxelQuery {
    fn apply(&mut self, tick: u64, ops: &[EditOp]) -> EditReport;
    fn stats_json(&self) -> Json;
}
```

**Invariants**

- Simulation never sees pool slots, offsets or `BrickId` allocation order. Simulation identity is a
  spatial key or a fragment id (01 §6.1, ADR 0006).
- Iteration order is Morton. Edits apply per tick in sequence-number order; chunks may apply in
  parallel, and the result is independent of thread count (01 §6.6).
- **`EditOp::Place`** (ADR 0024 §8): Morton-sorted slices of (`BrickKey`, B8P payload) pairs,
  applied in the order the op lists them and never split across ticks; modes
  `IfEquals { expected }` (per voxel, on material and the loose flag), `Overwrite(MatFilter)` and
  `ReplaceLoose` (writes where the voxel is air or loose; the loose voxels it replaces are kept
  in the design-op history so that `Undo` restores them; ADR 0024 §7, §12); exact mass
  deltas per slice. Destruction edits take the edit budget before `Place` slices and apply
  before them in every chunk. Its
  byte format, validation limits and work estimate are specified by ADR 0020's revision or a
  follow-up ADR (ADR 0024 §8); the oracle is SB-3.
- Per-material voxel counts are exact (PH-1).
- `vx-voxel` code is Class I (integer-exact) (D4).
- **LOD rule (01):** a parent voxel is occupied iff ≥ 2 of its 8 children are, with the majority
  material. Coarse LODs are render-only, and shell-only outside the simulation window. Interiors of
  shell-only LODs read as uniform solid, never empty (c-gpu L4, ADR 0007).
- **Attribute planes** keyed by `BrickKey` (01):
  - damage and temperature, u8 per voxel (512 B per active brick);
  - fluid and granular state;
  - SDF residual;
  - an acoustic plane of about 4 B per 8³ brick: class 8 bits, porosity 4 bits, mass per area
    3 × 6-bit log (09 §4.1).
- **TODO:** 09's acoustic reduction rule for the 10 cm LOD conflicts with 01's majority rule. In
  09's rule, a 10 cm voxel is acoustically solid if its 4³ children block one axis completely, with
  a test that a 1-voxel wall stays sound-tight. To be settled in ADR 0005 / ADR 0016.
- **TODO:** concrete types for `SdfShape`, `MatFilter`, `FragmentSelection` and `VoxelHit`.
- There is no `gpu_delta` and no `GpuDelta`: the renderer derives its GPU work from the
  transition it froze (ADR 0021 §7.4).

**`EditReport` as amended** (D13, ADR 0006 §3, ADR 0010): changed bricks (Morton-sorted, with new
generations), the exact per-material mass delta, and the dirtied BCG nodes. 01's struct above
lacks the generations and BCG nodes. TODO: final struct (ADR 0010).

### 5.2 `vx-lod`: `LodPolicy`, focus points, simulation windows

Decided by [ADR 0007](adr/0007-lodpolicy-focus-points-and-simprofile-windows.md). Sources: D20,
c-gpu M5, c-eng E1/E10.

```rust
pub struct LodPolicy { internal_res, vfov, px_per_voxel_at_handoff, window_shape /* full | annular */, hysteresis }
```

- **Clipmap ring math:** ring k has voxel size 2.5·2ᵏ cm, with toroidal addressing.
- **`LodPolicy` is a presentation parameter.** Tier presets choose its values (R1 allows this).
  Every consumer reads it: renderer, streaming, lighting, audio and the budget tables. No subsystem
  computes its own hand-off distance.
- **Focus points are simulation state:** player entities, gameplay anchors, AI agents and active
  events, ordered by id. Every simulation decision that used distance to the camera uses distance
  to the nearest focus point. The render camera is never an input to `vx-sim`.
- **Simulation windows:** shape and radius around each focus point, plus field-activity radii.
  These are `SimProfile` values (§6.1). The render LOD0 window is a `LodPolicy` value and may
  differ from them.
- **Gameplay queries** (light level, line of sight) clamp rays to the simulation window and use a
  deterministic far term beyond it. They are rate-limited, cached per cell and metered.
  100 NPCs querying every tick would cost 2.2–4.4 core-ms per frame [EST c-eng E10].
- **TODO (ADR 0007 values):**
  - The hand-off conventions disagree: 01/05 put LOD0 hand-off at 17.2 / 34.4 / 68.8 m, 02 at
    7.8 / 23.4 / 31.2 m. World-VRAM budgets differ by 3.8× / 1.85× / 3.5× [EST c-gpu M5].
  - 02's presets use LOD0 ±24 / ±32 / ±48 m. 05's simulation windows of 96 / 128 / 192 m are
    capacities only.
  - The default `SimProfile` window is 05's LOW figure, 96 m (ADR 0019 L5): a square of side
    96 m, ±48 m around each focus point (ADR 0020 §12, after 05 §4.6; L5 had called it a radius).

### 5.3 `vx-epoch`: the presentation epoch

Decided by [ADR 0006 §3, §6](adr/0006-brickid-copy-on-write-repack-and-presentation-epochs.md)
and [ADR 0021](adr/0021-presentation-epoch-record-and-retention.md) (Proposed: in force for M1,
revisable until the M1 freeze). Sources: D10, c-dest F3/§6, c-gpu M10, 02 §6.4, 04 §6.7, c-aud §8.1.

**Contents** (ADR 0021 §1–§3). Every `Epoch` is an immutable transition from the state at `from`
to the state at `to`: the tick epoch E(N), published once per tick (N − 1 → N); an image I(N)
(the empty world → N); or a fold of consecutive epochs. Each epoch owns its bytes (ADR 0021 §4).

| Part | Content | Milestone |
|---|---|---|
| voxel (tag `0x56`) | `retired` (key, id); `changed` (key, id, generation, 4³-block change mask, `born`, content: a material or the canonical B8P payload); `kept` (key, id, generation, `EXPOSURE` and/or `REPRESENTATION`, with the brick's material for `REPRESENTATION`); `entries` (chunk key, logical entry). Each list is Morton-sorted. An image lists every chunk's entry and every non-empty brick of every Node chunk; a Uniform chunk's bricks are implied by its entry | M1 |
| events (tag `0x41`) | audio events (the typed records of §6.4) and `BuildFx` records (`EventKind` 0x0100, ADR 0024 §8.1): a stream in tick order that a merge concatenates; images carry none | `BuildFx` M3b; audio events: M4 produces, M6 consumes |
| bodies (tag `0x42`) | keyed by `BodyId`: per body alive at `to`, its pose at `to` − 1 and at `to`; the geometry of bodies born in the transition; the ids of bodies that died | M4 |
| environment (tag `0x45`) | `SunState` and `WeatherState` (ADR 0023 §1.1, §6), later-wins; an image carries the state at `to`. Weather rides it only if the simulation computes it from simulation state or reads it; otherwise presentation computes it from `to` | layout by M4b |
| field slices (tag `0x46`) | keyed per (field, tile), later-wins, dirty ranges ORed | M4, layout with O12 |
| attribute planes (tag `0x50`) | deltas of soot, age, wetness, wear and the reserved growth plane (ADR 0023 §7.1), keyed per (plane, brick key), later-wins | layout by M4 |
| light-change regions | never stored: `vx-light` derives them from the transition `vx-render` switches to | M5 |

The camera, `LodPolicy`, residency, frame numbers, any wall-clock or presentation time (α) and
bulk-edit progress are never parts; simulation state that measures time, such as `SunState`'s time
of day, rides the environment part. A part exists in code only from the milestone that produces
it. Its tag, and `BuildFx`'s `EventKind` 0x0100, are reserved from M1; each later part follows the
voxel part in ascending tag order, with its own layout version, and is written only if it carries
something; no part raises the format number, and a decoder rejects a part whose layout it lacks,
never skipping it (ADR 0021 §3, §10.2, §10.3, revision 7).

**Publication and consumers** (ADR 0021 §5–§8):

- `EpochProducer` builds E(N) at T9 from the tick's `PresentationDelta`s, reads content once
  through `vx-voxel`'s `PresentationView`, and never waits on a consumer during a tick.
- `EpochLog`'s queue keeps at most 64 epochs and 24 MiB, and the producer's private stash at most
  64 epochs and 8 MiB; the newest W = 8 epochs of each are never evicted or dropped for bytes
  [ALLOC ADR 0021]. A consumer that falls past retention gets `Lagged` and restarts from an image.
- Consumers pull every cycle and fold what they pulled with `merge`, which is associative and
  equals applying the epochs in order. The renderer freezes a transition and switches to it only
  when its uploads are resident; `vx-light` uses the same transition. The audio worker keeps
  acoustic geometry and events in lockstep; the real-time audio thread never holds an epoch.

**Invariants**

- Render, lighting and audio consume whole epochs only.
- The renderer switches to an epoch only when all of its uploads are resident. A budget overflow
  delays the whole epoch.
- Extraction and bake deltas outrank streaming uploads.
- Ghost and hole voxels per frame: 0 (B-ATOM-1, DE-6; atomicity invariants in ADR 0021 §9).
- Rendering interpolates E(N−1)..E(N) and may run at 120 Hz: bodies between the shown
  transition's pose pair, while voxels change at the switch. α is the presentation clock,
  t = (N − 1 + α) / 60 s with N the shown transition's `to`; it never reaches the simulation, an
  epoch or a digest (ADR 0021 §7.3).
- Data flows simulation → epoch → presentation only.
- A slice-group epoch is the tick epoch (ADR 0021 §11).
- Every simulation → GPU stream has a work meter and a share of the upload µs budget (c-gpu M10,
  ADR 0011 §5). Sizing [EST c-gpu M10]:
  - fire temperature: 512 B per burning brick at 15 Hz, about 1.25 MB per frame at 10 k burning
    bricks;
  - fluid heights: about 0.8 MB per 30 Hz tick.
  c-gpu M10 recommends emitter aggregates plus 4-bit temperature for exposed voxels only.

**TODO**

- The byte layout of field slices and the moving-matter representation (O12,
  [ADR 0013](adr/0013-moving-matter.md)). No water rendering until O12 is decided.
- ADR 0021 §12 lists what it leaves open, each with a milestone and a deciding benchmark.

Closed by ADR 0021: epoch memory ownership and retention (§4, §6; 06 §6.3's triple buffer is not
used for epochs, which are deltas) and whether the weather state rides the epoch (§3).

### 5.4 `vx-material` schema

Sources: 04 §6.2, 03 §6.2, 08 §4.3, 09 §4.1, c-aud §8.1. Decided by
[ADR 0025](adr/0025-vx-material-schema.md) (revision 5, Proposed until M1 gate 5's independent
verification): the schema is a contract frozen at M1 gate 5 (its §15), and later data comes as new
versioned tables with the owners its §8 names. Tables have three classes (its §6). Simulation (S)
tables change only through journaled `Command::SetConfig` at a tick boundary and fold into
`material_hash`. Rule (R) tables, the inputs of realisation or generation, also fold into
`build_rules_hash` and are fixed for a session. Presentation (P) tables hot-reload from JSON at a
frame boundary, are recorded in the session's presentation log and fold into `material_view_hash`
only.

| Part | Fields | Source |
|---|---|---|
| Id space | `MaterialId = u16` (0 = air), ≤ 65,535 entries, in bands: finishes 1–4,095; pieces and bulk materials 4,096–61,439; joint fillers 61,440–65,535 [ALLOC ADR 0023]. A CPU-side `phys_class: u16` per `MaterialId` indexes `PhysMaterial`, the acoustic records and the pair table, so tint variants share them (ADR 0023 §7, §8). Each registered id declares its band's role; registry rows are immutable and ids append-only (ADR 0025 §2, §3, §12) | 04 §6.2; ADR 0023; ADR 0025 |
| Tables | `(TableId u16, version u16)`, a 16 B header and canonical rows; `table_hash` = XXH64 seed 0; M1 tables `registry` (S), `classes` (S), `render` (P), `relations` (P); reserved ids for `phys`, `pairs`, the acoustic tables, the construction classes and the F7 and F8 tables, each with an owner | ADR 0025 §5–§8 |
| Render record, 32 B, one GPU storage buffer | `albedo_srgb [u8;3]`, `albedo_var u8`, `roughness u8`, `metallic u8`, `f0_or_ior u8`, `flags u8` (smooth, foliage, water, glass, emissive, mossable, rustable), `emission [f16;3]`, `emission_temp_k u16`, `translucency u8`, `porosity u8`, `noise { kind, scale_log2, octaves, amp_albedo, amp_normal, amp_rough }`, `weathering { moss, dirt, edge_wear, rust, fresh_tint [u8;3], fresh_tau_log2 }` | 04 §6.2; byte layout and the `render` table: ADR 0025 rules 35, 36 |
| Physics (`PhysMaterial`) | `density`, `e_mod`, `g_mod`, `f_t`, `f_c`, `cohesion`, `mu`, `fy`, `eps_u`, `anisotropy: Option<Grain>`, `pattern` (Voronoi, GlassRadial, Splinter, Ductile, Crumble, Masonry: reserved, joint-aligned, implemented in M4, ADR 0023 §11), `friction` (contact μ, one value read by physics and audio, in `phys` or `pairs`), `burn: Option<Combustion>`, `granular: Option<Granular>`; no scalar `restitution` (e(v) per class pair only); keyed by `phys_class` in table 0x0010, `pattern` as ADR 0025 §4's u8 code; the fields are fixed by ADR 0015's M4 revision (ADR 0025 rules 13, 38, 39) | 03 §6.2; Masonry: ADR 0023 §11 and ADR 0024 §10 (value before the M1 freeze; semantics and the bond rule by the masonry ADR before M4's fracture work; tested on built structures in M4b) |
| Acoustic, structure-borne | η(f) at 8 octave points (no Rayleigh damping); p_y_eff; crackle energy fraction; h_nom; in-situ η_tot(f) per construction class | 08 §4.3, c-aud §8.1 |
| Acoustic, propagation | density; α(f) in 8 octave bands; scattering coefficient; optional TL override; values from published tables with citations | 09 §4.1 |
| Material pairs | e(v) per `phys_class` pair (ADR 0023 §7), shared by physics and audio (gate G-EV: identical f32); table 0x0011 `pairs`, keyed by the unordered class pair, the only restitution (ADR 0025 rules 38, 39) | c-aud §8.1; ADR 0023; ADR 0025 |

**Invariants**

- Per-voxel variation is `pcg3d(world_voxel_xyz ^ material_seed)`. A fragment stores its world
  offset at fracture time so it keeps its look (04 §6.2).
- `material_lint` checks plausible albedo (0.02–0.9 [RECALLED r04]), metal F0 ranges and energy
  conservation (04 §6.2), from M5 with the M5 render ADR's formulas; its M1 checks are ADR 0025
  rule 55's.
- A reload that changes simulation-relevant fields enters the simulation only as a
  `Command::SetConfig { path, value }` (06 §6.3), so it is journaled and replays stay deterministic:
  path `material.<table>.v<version>.<key>`, the value a complete row; staged in T1 of tick N and
  applied atomically (one invalid row rejects every material row of the tick), in force from tick
  N + 1; `material_hash` in a T8 lane; S and R tables in checkpoints. R tables are fixed for a
  session, and P tables never use `SetConfig` (ADR 0025 §10, rule 27).
- Style parameters that are not per-material physical properties live in presentation records
  (`vx-render`, `vx-light`) or in vx-build's style data, never in the 32 B record (ADR 0023 §14).
- LOD priority follows `MaterialId` order under ADR 0020 §9's tie rule: a finish has a smaller id
  than what it covers and a joint filler a larger id than the pieces it separates, each inside
  its band. `material_lint` checks the bands and every declared pair. A published id is never
  renumbered or reused (ADR 0025 rule 56): content moves to new ids by registering them, and
  anything else needs an ADR that supersedes that rule (ADR 0023 §8; ADR 0025 §12, rule 59).
- Emitters of one palette share luminance within a tolerance (**TODO**, M5); a `vx-material`
  helper computes `emission` from colour and luminance, and `material_lint` checks it
  (ADR 0023 §6).

**TODO**

- Construction-class ids for in-situ damping: ADR 0016's M6 revision, table id 0x0014 reserved
  (ADR 0025 rule 38).

Closed by ADR 0025 (Proposed until M1 gate 5): the scalar `PhysMaterial.restitution` (none; e(v)
per class pair only, rule 39), the JSON schema file (rule 54) and the migration rule for schema
changes, on which ADR 0023 §8's `MaterialId` bands rely (§12).

---

## 6. Subsystem contracts: cross-subsystem interfaces

### 6.1 `SimProfile` (owned by `vx-sim`; window radii in `vx-lod`)

- Holds every budget that changes simulation results, in **work units**.
- Stored in the save and replay header and in `TickInput` metadata.
- Default: one profile for all tiers, sized for LOW capacity (D2, R1, c-eng E1; values in
  ADR 0019 L5). Until CAL-1 converts LOW core-ms into work units, the LOW-capacity figures are the
  sizing target. A different profile is an explicit, recorded game setting; the machine never
  selects it.
- Overload decisions come only from deterministic work meters, never from time (c-eng E1).

| Field (known) | Source | Value |
|---|---|---|
| Edit budget per tick; single-tick admission threshold | D13, ADR 0010 | TODO (B-EDIT-SLICE sizes it to meet DE-3; ADR 0019 L5, ADR 0022 L39) |
| L2 iteration caps; collapse latency class N_L2; coalescing rule | D28, ADR 0012 | L2 quota sized at 1.6 LOW core-ms per tick (03 §6.7; ADR 0019 L5); caps in work units, N_L2 and coalescing TODO (B-ST-5, M4; ADR 0022 L35) |
| Field sub-steps and active-cell caps (03: fluids 30 Hz on even ticks, granular 30 Hz on odd ticks, fire 15 Hz) | D2, 03 §6.1 | Fire 15 Hz, one step every 4th tick (ADR 0019 L9); active-cell caps TODO (ADR 0015 / 0013) |
| Body cap; fragment-size floor (overload step 1) | PH-4, 03 §6.7 | Body cap 450 (the LOW capacity, ADR 0019 L5; capacities 450 / 900 / 2,300 [EST r03]); fragment-size floor TODO |
| Simulation window shape and radius per focus point; field-activity radii | ADR 0007 §4 | Window a 96 m square (±48 m), 05's LOW figure (ADR 0019 L5, shape per ADR 0020 §12); field-activity radii TODO |
| Fixed-latency quotas and unit costs (due tick = f(work estimate)) | ADR 0010 §4, c-skep M3 | TODO |
| Build quota Q_b and generation unit costs (the build queue: d_i = max(t, d_(i−1)) + max(1, ⌈w_i ÷ Q_b⌉)) | ADR 0024 §6 | TODO (B-BUILD-2; sized inside LOW's PF-4 headroom at the streaming target); stage-0 values in M3b |
| Verification quota Q_v (verify-then-place L2 in its own queue, amending ADR 0012 §2's single queue; never the L2 quota of damage events) | ADR 0024 §9 | TODO (B-BUILD-3) |
| R_max: re-verifications of one op before it waits for its structures' change counters to be unchanged for one verification latency, then verifies once more (never dropped) | ADR 0024 §9 | TODO (B-BUILD-3; Proposed until SB-11) |
| W_wait: ticks a `Place` slice waits for an active body before the op's remaining slices are cancelled and the element is repaired | ADR 0024 §11 | TODO (the M4b ADR) |
| Stage-0 brick cap per tick (M3b only, `// STUB:` until vx-world's admission and slicing) | ADR 0024 §19 | TODO (a stage-0 value recorded in sessions; not a DE-3 claim) |
| Bake budget (voxel writes per tick) | 03 §6.1 step 8, O10 | TODO (B-BAKE+) |

### 6.2 Edits: `EditOp` → admission → `EditReport` ([ADR 0010](adr/0010-edit-admission-and-slicing.md))

| Stage | Rule |
|---|---|
| Producer | `Command::Edit(EditOp)` at tick + 1; `Place` ops derived from a `Command::Design` at the due tick of its generation job (from M4b, after its verification), one op per element (ADR 0024 §6, §9; derived ops are not journaled). Each op carries a sequence number and the tick of its command |
| Admission | Estimate work units (bricks touched, from the op's AABB) deterministically before execution. Ops at or below the single-tick threshold apply whole; larger ops become Morton-ordered chunk slices, except `Place`, whose slices are the op's own, each no larger than the single-tick threshold (ADR 0024 §8) |
| Slicing | Each tick applies slices up to the `SimProfile` edit budget. The ledger is exact per slice. Each slice's dirty set drives BCG L0. K ticks to completion is deterministic and recorded. Destruction edits take the budget before `Place` slices and apply before them in every chunk; `Place` slices apply in the order the op lists them, each Morton-sorted inside and never split across ticks, and a `Place` op's K also counts its waits (ADR 0010 §2 and §3 amended in part by ADR 0024 §8, Proposed until B-BUILD-4) |
| Main thread | Only enqueues: ≤ 0.5 ms synchronous whatever the edit size (DE-2) |
| Far edits | Outside the simulation window: a fixed-latency job over the connected structure; a BCG flood treats non-resident chunks as "generate first", never as anchored. If late, the tick blocks and `sim_stall_ms` records it; the outcome is unchanged |
| PENDING | Physics never reads a PENDING brick. Touching one forces deterministic generation first, which is metered |
| Derived work | LOD parents and SDF residual run as metered jobs off the dirty list; upload staging is the renderer's, from the transition it freezes, and lighting invalidation is `vx-light`'s, from the transition the renderer switches to (ADR 0021 §3, §4 item 6, C3, C7) |
| Output | `EditReport` (§5.1); the apply's `PresentationDelta` (ADR 0020 §8), from which `EpochProducer` builds E(N) at T9 (§5.3; ADR 0021 §5) |

TODO:

- Costs of `Fill` with palette growth, `ExtractFragment` and N3 insertion, which are unmeasured
  (c-dest F14).
- 06 fixes nav repair at due = t + 6 (100 ms). ADR 0010 derives k from a work estimate. One rule is
  needed.
- `EditOp::Place`'s byte format, validation limits and work estimate: ADR 0020's revision or a
  follow-up ADR (ADR 0024 §8).

### 6.3 Traversal: `vx_trace`, `VxHit` and the CPU twin

Decided by [ADR 0011 §3](adr/0011-gpu-api-kernel-and-upload-rules.md),
[ADR 0002](adr/0002-determinism-contract.md) and ADR 0008. Sources: 02 §6.2/§6.4, D4, D19, c-eng E4.

| Item | Definition |
|---|---|
| Kernel | WGSL `vx_trace`, shared by every GPU ray user. Its CPU twin in `vx-raycast` is the specification; the kernel and its twin change in the same commit |
| Output | 02: `VxHit { t, brick_slot, level, voxel_idx, face, gen }`. Amended: `brick_slot` → `BrickId` (ADR 0006: the VB stores `BrickId`). Test comparisons decode to world voxel coordinates, because slots are not stable outputs (c-eng E4) |
| Visibility buffer | `RGBA32Uint`: depth f32, brick id, voxel/face/level/gen (02 §6.3). TODO: exact bit packing (ADR 0011) |
| Parameters | `t_hand(ℓ) = s_ℓ / (θ·κ)`, κ = 2 on LOW and 1 on HIGH (02); a `cone` argument lets GI and shadow callers stop early. M1's CPU twin has no step caps (ADR 0020 §11): every mode equals mode V, which has none. 02's caps (128 sector/brick + 64 voxel) are not in M1. TODO: caps or early stops in the M3 kernel, changed together with the twin (ADR 0011) |
| Class I | Integer-exact (mask maintenance, VB ids, compaction): bit-identical CPU vs GPU; exact hash goldens |
| Class F | Float (ADR 0020 §11): mode V is compared against a guarded f64 oracle; on a tie (ε = 2⁻²⁰·max(\|t\|, 1)) either answer is accepted. No `mul_add` or reassociation; guarded reciprocals (±1e-8, as c-eng E4); comparison order is part of the specification. Inputs are validated by value: non-finite `frac` and `dir` are rejected, `t_max` may be +∞ but not NaN; subnormal `frac` and `dir` are flushed to +0.0 after validation, `t_max` is not flushed. Crossing values are asserted finite in the CPU twin under `debug_assertions` |
| Gates | B-ORACLE-1 (GX-1); B-ISA (PF-10); M1: every traversal mode equals mode V with 0 hit mismatches on 2²⁰ rays per view (passes, B-0007) |
| Gameplay rays | Planned: `vx-raycast` clamps them to the simulation window (§5.2); not in M1, which has no M2 world. `gameplay_light_level` is CPU-side: 1 sun + 16 fixed sky + 1 ray per light, about 20 rays per query (04 §6.7) |

### 6.4 Audio event records ([ADR 0016](adr/0016-audio-architecture.md); c-aud §7.3, §8.1)

Physics emits typed events into a lock-free per-tick buffer, published with the epoch (§5.3).
`EventKind` and the event records live in `vx-epoch` (ADR 0021 §3). `EventKind` is a `u16`: 0 is
never a kind, 0x0001–0x00FF are simulation events (assigned at M4 with the audio events' layout)
and 0x0100–0x01FF construction and presentation records (`BuildFx` = 0x0100, reserved at M1, its
payload by M3b). Every event record carries its kind and a payload version (ADR 0021 §3).

```rust
pub struct AudioEvent {                 // impact; produced from physics, deterministic, timestamped
    pub id: EventId, pub kind: EventKind, pub t: SimTime /* tick + TOI fraction */,
    pub pos: Vec3, pub normal: Vec3, pub v_n: f32, pub v_t: f32, pub impulse: f32,
    pub mass: [f32; 2], pub mat: [MaterialId; 2], pub feature: ContactFeature,
    pub body: [Option<BodyId>; 2], pub crush_energy: f32, pub local_thickness: f32,
}
```

| Kind | Fields (c-aud §8.1) |
|---|---|
| impact | TOI fraction, v_n, v_t, J, masses, materials, contact feature, local surface thickness from a DDA under the contact, crush energy |
| contact-persist | slip speed, normal force (sliding, rolling) |
| fracture | bond-damage energy released, crack length, spawned fragments, dust mass |
| granular flux | per active 10 cm cell: mass moved, drop height |
| fluid entrainment | height-field curvature and velocity events, pour volume flux |
| combustion | heat-release rate per burning cluster, moisture state |

**Rules**

- One impact event per body pair per manifold per TOI. Corners that touch at different TOIs
  produce separate events. Resting contacts need a hysteresis threshold before they emit
  micro-impacts.
- The audio render is a pure function of (event stream, listener path, tier configuration). Audio
  never feeds simulation. NPC hearing runs its own deterministic query on the simulation side
  (09 §4.2).
- Tier assignment, voice stealing and mode truncation depend only on events, listener state and
  tier configuration, never on measured CPU time. A deadline miss fades to silence and is logged
  as a defect (c-aud §8.5).
- The render quantum is 128 frames at 48 kHz (09, c-aud §8.5); 07's 256-frame buffers are
  superseded (ADR 0019 L10).
- Acoustic geometry is the 10 cm LOD-2 occupancy, kept by the audio worker as an epoch consumer,
  in lockstep with the events (ADR 0021 §7.5).
  Propagation runs at 10 / 20 / 30 Hz per tier and publishes a `PropagationFrame` through a triple
  buffer (09 §4.2).
- Developer recordings bind through `LayerSource`, `Layer`, `BindMode` and `ClipMeta`
  (c-aud §7.3).
  - Every reference scene must pass every gate with zero clips loaded (G-ZERO).
  - Imports pass P1–P3, C1–C3, D1, A1 and a metadata check (G-IMPORT).
  - AI-generated clips are banned by policy (rule 9).

**TODO** (ADR 0016):

- Structs for the five non-impact kinds.
- `EventId` assignment order.
- The `SimTime` type.
- Patent US 9,937,422 review before the affected propagation code (D32).

### 6.5 Commands and VXP ([ADR 0018](adr/0018-engine-runtime-jobs-tick-entities-vxp.md); 06 §6.3, §6.5)

```rust
pub struct TickInput { pub tick: u64, pub cmds: Vec<Command> }   // cmds sorted by (source, seq)
pub enum Command {
    Player { slot: u8, input: PlayerInput },          // buttons u32, axes i16x4, look i16x2
    Edit(EditOp),
    Design(DesignCmd),                                // sketch building, ADR 0024 §6
    Spawn { kind: KindId, init: Json }, Despawn(EntityId),
    SetConfig { path: String, value: Json },          // data hot reload, agent tweaks
    ScriptMsg { target: EntityId, bytes: Vec<u8> },
    Agent { method: String, params: Json },           // VXP mutations
}
```

**Framing and semantics**

- One JSON-RPC 2.0 object per line on stdin/stdout, with logs on stderr. A socket transport uses
  the same framing.
- Requests are served between ticks, against the last completed tick.
- Mutations become `Command`s at tick + 1, so agent sessions are replays (D9).
- Engine error codes are −32000…−32099 (for example `TICK_IN_PAST`, `SCHEMA_VIOLATION`,
  `BUDGET_EXCEEDED`), with `data.path`.
- VXP is compiled out of release builds unless opted in. MCP is an optional thin shim (`vx-mcp`).

| Namespace | Methods (06 §6.5 selection) |
|---|---|
| `rpc` | `discover`, `schema(type?)` |
| `engine` | `info` (build id, git hash, features, tier, GPU adapter), `caps`, `quit` |
| `sim` | `pause`, `resume`, `step{ticks}`, `run_until{predicate, max_ticks}`, `hash{lanes?}`, `tick` |
| `world` | `summary{aabb}`, `voxels{aabb, lod, format}` → file, `raycast`, `edit{op}`, `ledger`, `stats` |
| `entity` | `list{kind, filter}`, `get{id, fields}`, `patch{id, json}`, `spawn`, `despawn`, `watch{id, fields}` |
| `render` | `capture{camera, size, view}` → PNG path, `pathtrace_ref{spp}` |
| `perf` | `frame_stats`, `budgets`, `trace{ticks}` → Chrome trace JSON, `counters` |
| `replay` | `record{start\|stop}`, `load`, `seek{tick}`, `verify` |
| `snapshot` | `save`, `load`, `diff{a, b}` |
| `config` | `get{path}`, `set{path, value}`, `reload`, `diff` |
| `gen` | `validate{program}`, `preview{program, view}` → PNG + stats, `place{program, at}` |
| `nav` | `path{from, to, class}`, `stats`, `debug_capture` |
| `audio` | `render_wav{replay, from, to}`, `metrics{wav}` |
| `test` | `golden{scene, ref}` → FLIP stats + diff PNG |

- `render.capture` with any camera must not change simulation state (DT-6).

**TODO** (ADR 0018):

- The replay file format.
- The `run_until` predicate language.
- How `world.edit` reports admission and slicing of large ops.
- The method list beyond 06's "selection".
- `DesignCmd`'s exact fields. ADR 0024 §6 names `Add`, `Edit`, `Remove`, `Undo`, `Redo` (undo
  only while the op is the latest on each element it touched) and `MoveAnchor`, from M4b
  `Repair`, `SetFocus` and `Rewind`, and on the M4b+ track `Restyle` (a material remap within
  one `phys_class`); the destruction toys and weather enter as their own journaled commands
  (ADR 0024 §10.1, §10.2); the names are illustrative.

### 6.6 Cross-cutting runtime contracts

| Item | Contract | Source |
|---|---|---|
| Job system | `Jobs::for_each_ordered(items, f) -> Vec<R>`: static decomposition, dynamic scheduling, results in item order. `launch_fixed(due, f)`: the result becomes visible exactly at `due`. No rayon on simulation paths; ordered combine gave 1 bit pattern vs rayon's 21 [MEAS r06] | 06 §6.3, D3 |
| Reductions | Same bits for any SIMD width: fixed-width lanes; no `std::simd` in Class I code | D3, c-eng E8 |
| RNG | `rng(seed, tick, stream, index) = hash64(...)`, with no sequential state | 06 §6.3 |
| Entity ids | `EntityId { index: u32, generation: u32 }`, allocated lowest index first | 06 §6.2 |
| Tick phases | `Phase { name, deps, run, hash(&mut HashLanes), stats }`, a static graph built once | 06 §6.3 |
| Hash lanes | Per-subsystem state hashes per tick; bisection locates a divergence to one tick and subsystem | D9, AI-7 |
| Work meters | `WorkMeter { unit, used, cap }` per frame or tick for every capped quantity; CI asserts used ≤ cap (07 N1); `sim_stall_ms` = 0 | D8, c-skep M3 |
| Stats | One registry in `vx-reflect` with dotted names (`render.p3.ms`, `phys.l2.iters`, `light.vsrc.tiles_new`), units in `x-unit`, a WorkMeter flag on capped counters; `FrameRecord` stores its dense vector; VXP serves the schema | c-eng E14 |
| Ledger | `Ledger { per_material: BTreeMap<MaterialId, [i64; Bucket::COUNT]> /* world, fragments, fluid, particles, products */, energy_j }`. BCG ordering uses `(BrickKey Morton, comp)` | 03 §6.2 |
| Persistence | World = (seed, `gen_hash`, world plan) + command journal + latest checkpoint. A sandbox session also records `build_rules_hash` (rules version, simulation-relevant style versions, character record), folded into `gen_hash` where vx-gen realises structures through vx-build (ADR 0024 §14). A journal record is written before its effects; checkpoints go through temp file, fsync, rename, directory fsync. Snapshots hold full simulation state: bodies, field planes, bond damage, pending fixed-latency jobs | D5, 05 §6.7, c-dest F7, ADR 0017 |
| Generator | `ChunkGenerator::generate(key, scratch) -> ChunkBlob` is a pure function of (seed, `gen_hash`, world plan, key); occupancy and material decisions are integer-only | 05 §6.10, ADR 0009 |
| Lighting input | `LightingFrameInput { camera, sun, atmosphere, weather, analytic_lights, transition: &Epoch, media, frame }`: `transition` is the one `vx-render` switches to in that frame, from which `vx-light` derives its light-change regions (`EditRegion`s; grouping is M5's) | 04 §6.7; ADR 0021 §3, C7 |
| Uploads | Mapped staging ring (3 × the per-frame cap); one copy per contiguous block; payloads before table patches in the same submission; budget in µs of measured copy time; byte caps 8 / 16 / 32 MB as a second guard | D21, ADR 0011 §5 |

---

## 7. Determinism summary ([ADR 0002](adr/0002-determinism-contract.md))

- The simulation is CPU-authoritative; the GPU is cosmetic only (D1).
- Over 2²⁰ rays, plain f32 CPU vs lavapipe gave 0 hit mismatches. FMA contraction gave 182,
  `rcp` 376 and an f64 reference 429 [MEAS c-eng E4].
- Fixed 60 Hz tick. No wall clock. Focus points replace the camera. `SimProfile` is recorded (D2, R1).
- Builds: `x86-64-v3` baseline plus an AVX-512 equivalence variant (R2).
- Golden key = (Mesa version, LLVM version, llvmpipe ISA caps, OS arch). CI exports a fixed
  `GALLIUM_OVERRIDE_CPU_CAPS` level and records `driverInfo` in every result (c-eng E11). GX-1 runs
  at `LP_NUM_THREADS` 1 and 4 (07).
- Icount gates run inline with a single worker and LL pinned (`--LL=33554432,16,64`), with
  9 / 16 / 32 MiB variants (D8, c-eng E12): `--LL=9437184,9,64`, `--LL=16777216,16,64` and
  `--LL=33554432,16,64` (ADR 0019 L18).
- Builds for `x86_64-unknown-linux-gnu` use `-C target-cpu=x86-64-v3`, set in
  `.cargo/config.toml` (ADR 0019 L20).
- Crates with `unsafe` pass Miri on their unsafe-covering tests before they are "done", using the
  pinned `nightly-2026-12-01` (`cargo +nightly-2026-12-01 miri test -p <crate>`); builds stay on
  stable 1.97.0 (ADR 0019 L19).

---

## 8. Budgets (allocations and estimates, not measurements)

### 8.1 GPU frame budget: ms p50 [ALLOC SYN §5.2, from 07 §4.3]

Every value is an estimate until B1 and B-L6 run on real GPUs. SYN §7 quotes 07 §4.3: GPU numbers
are uncalibrated FP32-scaled estimates, "probably ±2×".

| Pass | LOW 720p→1080p @60 | MID 1080p→1440p @60 | HIGH 1440p→4K @60 | HIGH-120 | Note |
|---|---|---|---|---|---|
| P0/P1 upload + scatter | 0.5 | 0.5 | 0.4 | 0.3 | GPU edit operators dropped (D23); µs budget (D21) |
| P2 bodies and characters | 1.0 | 1.0 | 0.8 | 0.5 | O5 |
| P3 primary trace | 3.0 | 2.0 | 1.0 | 0.8 | B1 rule (PF-11); O1 may lower it |
| P4 resolve + materials | 0.4 | 0.5 | 0.5 | 0.3 | — |
| Lighting, atmosphere, post | 3.6 | 5.1 | 5.4 | 3.0 | HIGH-120 uses MID-class VSRC parameters (D18); includes ADR 0023's depth of field, look transform, region LUT blending and dithering, allocated per ADR 0023 §6.1 (depth of field is never charged to the reserve, and none on HIGH-120 until measured); B-L6 (PF-12) |
| TAAU | 0.5 | 0.6 | 0.8 | 0.5 | — |
| Particles, water surface, smoke | 1.0 | 1.2 | 1.0 | 0.5 | O12 |
| GPU cosmetic simulation | 0.5 | 0.8 | 1.5 | 0.3 | never feeds simulation (D1) |
| UI and debug | 0.2 | 0.2 | 0.2 | 0.1 | — |
| **Sum / reserve** (against 12.5 or 6.25 ms) | 10.7 / 1.8 | 11.9 / 0.6 | 11.6 / 0.9 | 6.3 / −0.05 | MID: dynamic-resolution floor at 900p internal. HIGH-120: cut particles to 0.45 ms |

Under PF-5, each pass must stay ≤ its allocation + 10% [ALLOC r07].

ADR 0023's presentation work is charged to existing rows and none of it is measured. Depth of field,
the look transform, region LUT blending, dithering, local lights in fog, the rain display map and,
if adopted, a far height-fog term go to "Lighting, atmosphere, post": with r04's estimates that row
sums to 3.71–3.95 / 5.16–5.60 / 5.31–5.60 ms against 3.6 / 5.1 / 5.4 ms at noon, and more at golden
hour [DERIVED ADR 0023]. ADR 0023 §6.1's pre-registered degradation order pays the excess, starting
with the low-sun fallbacks and depth of field; the cap is never raised and depth of field is never
charged to the frame reserve. Motes, pollen, birds, puffs and debris go to "Particles, water
surface, smoke" and "GPU cosmetic simulation". A vegetation layer (O14) has no allocation until
B-VEG; the M5 ADR may allocate it from the reserve, and HIGH-120 has none.

### 8.2 CPU tick budget: core-ms per 16.67 ms tick [SYN §5.3]

**Unvalidated until CAL-1** publishes the tier conversion factors (c-skep H1).

- Capacity is (cores − 1) × 16.67 × 0.75 with 4 / 8 / 16 cores: 37.5 / 87.5 / 187.5 [ESTIMATE].
- ADR 0019 L6 settles the formula: C = (W + 1) × 16.67 ms × u = (cores − 1) × 16.67 ms × u, with
  W = cores − 2 workers plus the main/sim thread executing tick jobs; u = 0.75 until B-PAR-1
  measures it. The audio real-time thread is outside C; audio's worker jobs are inside C
  (ADR 0022 L32).
- Units (ADR 0019 L7): each tier column is in that tier's reference-CPU core-ms, converted with its
  CAL-1 factor; `SimProfile` quotas are work units sized in LOW core-ms.

| Subsystem | LOW | MID | HIGH | Source |
|---|---|---|---|---|
| Physics, structure, fields (L2 within it: 1.6 / 3.2 / 8) | 8 | 16 | 40 | 03 / 06 [EST] |
| Audio worker jobs (excitation + propagation + async FEM) | 4.0 | 9.6 | 27.8 | c-aud §8.6's worker rows, 23.9% / 57.6% / 167% of a core × 16.67 ms [DERIVED ADR 0022 from EST c-aud §8.6] (ADR 0022 L32). The real-time share is outside C (below). SYN §5.3 had c-aud's whole estimate, 10.8 / 22.5 / 51.7; 06's 5.0 / 12.6 / 24.1 is superseded |
| Navigation, animation, gameplay, inspection | 3.0 | 5.5 | 10.5 | 06 §4.4 rows summed |
| Streaming and generation: target | 8 | 16 | 32 | [ALLOC r06] |
| **Sum at target** | **23.0** | **47.1** | **110.3** | fits 37.5 / 87.5 / 187.5 [DERIVED ADR 0022]; SYN §5.3 had 29.8 / 60.0 / 134.2. LOW's 14.5 core-ms of headroom is where the edit budget goes (ADR 0022 L39) |
| Streaming and generation: demand with the measured generator | 35–39 (c-skep H2) | 72–77 (r05: 4.3–4.6 cores) | not measured | |
| **Sum at measured demand** | **≈ 50–54** | **≈ 103–108** | — | [DERIVED ADR 0022 L32]; does not fit on LOW or MID; O3 must close it. SYN §5.3 had ≈ 57–61 / ≈ 116–121, with all of audio inside C |

- **Audio real-time thread** (outside C; ADR 0022 L32): resonators + ensemble + render are
  6.9 / 12.8 / 23.4 core-ms [DERIVED ADR 0022 from EST c-aud §8.6], i.e. 41.1% / 76.8% / 140.6%
  of one core. AU-2 bounds it to half of one core: LOW fits; MID and HIGH do not (known risk).
  M6 moves render stages (spatialisation, FDNs, tier-A banks beyond the bound) to worker jobs
  that render one quantum ahead, or cuts the MID and HIGH caps; B-AUD-CPU (M6 gate 2) decides.
  Those worker jobs then count inside C.
- **Main thread:** ≤ 4 ms (≤ 3 ms at 120 Hz), PF-3. It does only input, tick orchestration,
  interpolation and submission.
- **Flagship demo** (ADR 0024 §16): no allocation of its own. Design commands and the character
  controller count in the navigation, animation, gameplay and inspection row (3.0 / 5.5 /
  10.5); the ghost job runs on the background queue, one in flight, and counts in the
  streaming-target row. Building placement (with the edit budget), the build quota Q_b and the
  verification quota Q_v go into LOW's 14.5 core-ms of headroom at the streaming target, of which
  DE-3 needs 2.1–3.8 (ADR 0022 L39); MID's 40.4 and HIGH's 77.2 [DERIVED ADR 0024] are capacity.
  At the measured streaming demand there is no headroom (the rows above), so building's tick work
  takes worker time from streaming, which runs below tick priority (the rule below). Q_b and Q_v
  are TODO (B-BUILD-2, B-BUILD-3). Construction over quota takes more ticks, never frame time;
  destruction edits take the edit budget first, and verification never uses the L2 quota of
  damage events.
- **Rule:** if O3 cannot bring generation to its target, generation runs below tick priority and
  render quality drops. c-gpu E4 found the VSRC new-tile cap saturated at 20 m/s on LOW. SYN's
  LOW-only traversal speed cap is excluded by R1 (ADR 0019 L8): ST-1 holds on every tier, LOW may
  degrade only presentation, and the fallback is a world-wide `SimProfile` speed limit through a
  new ADR. Re-sizing the new-tile cap stays with B-L14 (M5). GX-9 at 40 m/s on LOW is at risk
  and is not relaxed (ADR 0022 L37).
- **LOW tick critical path (B-TICK, PF-9):** span ≤ 12 ms in LOW units with W = 2; stall = 0; each
  sub-rate solver's per-tick peak ≤ 1.25× its average [ALLOC c-skep H2].
- **03's per-tier physics split** (core-ms per frame) [EST r03 §6.7]. Under R1 these are capacity
  figures.

  | Work | LOW | MID | HIGH |
  |---|---|---|---|
  | BCG, L0/L1, bake | 1.2 | 2.4 | 6 |
  | L2/L3 | 1.6 | 3.2 | 8 |
  | Rigid bodies | 3.2 | 6.4 | 16 |
  | Fluids, granular, fire | 2.0 | 4.0 | 10 |

- **Audio voices per tier** (presentation) [ESTIMATE/ASSUMPTION c-aud §8.6]:

  | Item | LOW | MID | HIGH |
  |---|---|---|---|
  | Tier A voices | 32 | 64 | 128 |
  | Active mode cap | 4096 | 10 k | 24 k |
  | Tier B voices | 128 | 256 | 512 |
  | Tier C clusters | 8 | 16 | 32 |

### 8.3 Memory [ALLOC SYN §5.4, from 07 §4.4]

| | LOW | MID | HIGH |
|---|---|---|---|
| VRAM cap (ME-1) | 2.0 GB | 4.0 GB | 14.0 GB |
| RAM cap (ME-2) | 3.0 GB | 6.0 GB | 12.0 GB |

| VRAM pool | LOW | MID | HIGH | Evidence |
|---|---|---|---|---|
| World geometry and materials | 0.60 | 1.60 | 5.0 GB | vs 0.37 / 1.31 / 4.5 [EST r05] and 0.235 / 0.82 / 2.8 [EST r01]; B-REP-LIT (B-0011, exterior scenes only) gives bytes per surface voxel (T 1.066–1.347 B), not bytes per column of a filled window, and as lower bounds they cannot alone show these pools sufficient (ADR 0028 L55), so it does not reconcile them; ADR 0027 re-derives them from B-0009, with B-0011 as an input (ADR 0028 L52) |
| Lighting | 0.10 | 0.20 | 0.65 GB | [EST r04: 95 / 200 / 640 MB] |
| Render targets | 0.15 | 0.35 | 0.90 GB | [ALLOC] |
| Dynamic bodies | 0.15 | 0.30 | 0.80 GB | [ALLOC] |
| Fluids and particles | 0.10 | 0.25 | 0.80 GB | [ALLOC] |
| Upload staging (3 × per-frame cap) | 0.025 | 0.05 | 0.10 GB | 07 §4.4 from 02's 8 / 16 / 32 MB; D21 |
| Pipelines, descriptors, driver internal | 0.20 | 0.25 | 0.30 GB | [ESTIMATE r07]; in 07 §4.4, not listed in SYN §5.4 |
| Reserve | 0.68 | 1.0 | 5.45 GB | [ALLOC] |

| RAM pool | LOW | MID | HIGH | Evidence |
|---|---|---|---|---|
| World near field and journal | 0.6 | 1.5 | 4.0 GB | [ALLOC] |
| Simulation planes and BCG | 0.4 | 0.8 | 2.0 GB | [ALLOC] |
| Bodies | 0.1 | 0.3 | 0.8 GB | [ALLOC] |
| Audio | 0.15 | 0.25 | 0.5 GB | SYN §5.4's [ALLOC], not allocated to audio (ADR 0019 L10): audio's budget is 64 MB on LOW [EST c-aud §8.8: ≈ 50 MB], MID and HIGH TODO (M6; ADR 0022 L36), and the rest of this row returns to the general RAM budget |
| Navigation | 0.05 | 0.1 | 0.2 GB | [ALLOC r07]; not listed in SYN §5.4 |
| Streaming I/O and decompression | 0.10 | 0.2 | 0.4 GB | [ALLOC r07]; not listed in SYN §5.4 |
| Replay ring and inspection | 0.05 | 0.1 | 0.2 GB | [ALLOC r07]; not listed in SYN §5.4 |
| Code, runtime, driver user mode, pipeline caches | 0.50 | 0.6 | 0.8 GB | [ESTIMATE r07]; not listed in SYN §5.4 |
| Epoch log (ADR 0021 §6): 24 MiB queue + 8 MiB stash | 0.034 | 0.034 | 0.034 GB | [ALLOC ADR 0021]; TODO (ADR 0021 §12 items 1, 4, 5 and 8): the newest 8 epochs of the queue and the newest 8 of the stash, which stay beyond 24 and 8 MiB (8 B-FRAME-1 ticks hold 272–376 MB [DERIVED ADR 0021]; ADR 0021 §6 rule 4), the image slot and the waiting image, and the epochs and transitions consumers hold (the renderer's and the audio worker's) |
| Reserve | 1.016 | 2.116 | 3.066 GB | [ALLOC]; SYN §5.4's 1.05 / 2.15 / 3.1 less the epoch log's 32 MiB (0.034 GB, ADR 0021) |

- The rows marked "not listed in SYN §5.4" are taken from 07 §4.4. SYN's reserve values are 07's,
  which already account for these rows, so the rows sum to the caps within rounding. ADR 0022 L41
  confirms this restoration.
- For comparison, the reference engine measured 8.0 GB of RAM [READ by r07].
- **No memory scales with world size:** PF-8. Disk: the journal grows with edits; checkpoints
  compact it; region files hold zstd-3 chunk blobs.
- The GPU pool reserves 10% for destruction growth. When the pool is full, far rings coarsen and
  no edit is dropped (ADR 0006 §4, 05 §6.4).

---

## 9. Open questions O1–O14 (SYN §2; O14 from ADR 0023)

- Thresholds in the rules are [ALLOC SYN §2] unless a source is named.
- SYN states explicit defaults only for O1, O2 and O13 (ADR 0001). For the others, the owning ADR
  records an **interim position**; ADR 0019 L1 confirms them as interim defaults, Proposed until
  their experiments decide.

| # | Question | SYN default | Interim position (ADR) | Deciding experiment | Pre-registered rule | When |
|---|---|---|---|---|---|---|
| O1 | Traversal acceleration | **B:** masks + chunk AADF; sector AADF behind a format flag | — ([0008](adr/0008-traversal-acceleration.md)) | B-AADF-1 (CPU), B2-INS (GPU) | A only if p50 primary GPU ≤ 0.85× B on LOW and MID **and** DS5 exact repair ≤ 2 ticks with the meter under cap. Proxy until GPU data: steps × VALU per step ≤ 0.85× B (B-ISA, Polaris) | M1 (CPU counters, B-0008); M3 (B-ISA, B-AADF-1's timed run; ADR 0026 L45); M8 |
| O2 | Far field | **Clipmap bricks** | — ([0007](adr/0007-lodpolicy-focus-points-and-simprofile-windows.md)) | B-FAR | DAG only if ≥ 2× smaller at equal ray cost on W-TG-L and W-CITY at LOD ≥ 3 (01's rule) | M1+; GPU confirms |
| O3 | LOD0 production on LOW | none stated | Build the integer chunk-local generator; generation below tick priority; LOW speed cap as last resort ([0009](adr/0009-lod0-production.md)), which ADR 0019 L8 excludes: a world-wide `SimProfile` speed limit through a new ADR instead | B-STR-2, B-GEN-X, B-COLD-1 | (a) CPU generation if ≥ 550 m²/s per LOW core; else (c) dual generator if bit-exact and touched ≤ 25% of the LOD0 intake; else (b) baked LOD0 for authored regions + LOW speed cap (excluded by ADR 0019 L8, see above; ADR 0022 L34 records this as an amendment of rule (b)). Saves stay seed + journal | M2 |
| O4 | L2 structural solver | none stated | L0/L1/L1.5 first; L2 behind a `StructuralSolver` interface; full-RBSM f64 reference ([0012](adr/0012-structural-solver-staging.md)) | B-ST-1, B-ST-5, B-ST-6 | Cheapest that meets: ≤ 48 LOW core-ms to a 10⁻² residual on the 27.6 k-node building (LL 9 MiB); bounded DS5 backlog, converge ≤ 2 s after the last event; 0 missed fractures vs full RBSM on DS4 | M4 |
| O5 | Bodies in secondary rays | none stated (rule fallback: overlay + baked contact shadows) | Overlay ([0015](adr/0015-physics-and-destruction-architecture.md)) | B-BODY-1 (counts here; GPU ms) | BVH if p99 ≤ 0.3 ms at the tier body budget on MID; else overlay with baked contact shadows | M4; M8 |
| O6 | History validation granularity | none stated | Per-`BrickId` generation ([0014](adr/0014-lighting-architecture.md)) | B-HIST-1 (lavapipe) on DS10, DS5 | Coarsest with FLIP ≤ 1.1× voxel validation and rejected history ≤ 2× the voxel level | M5 |
| O7 | Smoothing at 2.5 cm | none stated | Normals from the occupancy gradient; 02 N4 trilinear surface only if B-SMOOTH passes; 01 N4 SDF plane reserved ([0005](adr/0005-voxel-format-b8p.md)) | B-SMOOTH | 02 N4 only if FLIP improves ≥ 15% at ≤ 10% more steps per ray (SYN §2.7 names it "01 N4"; see ADR README) | M5 |
| O8 | Low-sun shadows | none stated | Sun depth map + traced near shadow rays ([0014](adr/0014-lighting-architecture.md)) | B-L5, B-L8 | Traced near shadows within the radius where p99 shadow-ray cost ≤ 0.6 ms on LOW at a 3° sun; map beyond. 3° costs 1.6–4.8× of 35° [MEAS c-gpu E2] | M5 (counts); M8 (ms) |
| O9 | VSRC page granularity | none stated | 04's page per brick with size classes ([0014](adr/0014-lighting-architecture.md)) | B-L14 (4³ / 8³ / 16³) | Smallest page with allocator ops ≤ 2,000 p99 and the lowest p99 allocated ÷ visible tiles. Allocation is 1.2–6.6× visible [MEAS c-gpu E6] | M5 |
| O10 | Debris bake policy | none stated | 03's: bake sleeping bodies under a per-tick voxel-write budget ([0015](adr/0015-physics-and-destruction-architecture.md)) | B-BAKE+ on DS1–DS4, DS10 | Lowest p99 bake core-ms per tick with PH-1 = 0 and ≥ 95% of visible debris mass as bodies within 10 ticks | M4 |
| O11 | HIGH-tier GI add-on | D18 prefers a VSRC parameter | None, VSRC only ([0014](adr/0014-lighting-architecture.md)) | B-L15+ (HIGH GPU) | Add-on only if FLIP improves ≥ 20% at equal time | M8 |
| O12 | Moving matter (water, granular) | none stated | No render representation; no water rendering before the ADR ([0013](adr/0013-moving-matter.md)) | B-MM-1, B-FL-1 on DS7, DS9 | Lowest per-tick upload bytes holding field meters under cap and PH-1 = 0 | M4 |
| O13 | Binding model | **Segmented buffers** sized by `max_storage_buffer_binding_size` | — ([0011](adr/0011-gpu-api-kernel-and-upload-rules.md)); ADR 0022 L33: the pool requests the adapter's limit; 128 MiB is the segment size only on adapters that report wgpu's default (lavapipe, WebGPU conformance), a path CI tests (§11 item 21) | B-BIND | Binding arrays only if they save ≥ 10% of P3 on all three vendors | M8 |
| O14 | Vegetation below 2.5 cm (grass blades, leaves) | none stated (added by ADR 0023) | Voxel ground cover and foliage materials with shading only ([0023](adr/0023-art-direction.md)) | B-VEG on SC-ART-1, -2 and -6 | A shell layer (a) or instanced procedural geometry (b) only if the owner prefers it in a blind A/B, its cost fits an allocation the M5 ADR sets from the frame reserve, and the LOW and HIGH-120 presets can set its density to 0. Any layer is presentation-only and never read by simulation | M5 (counts); M8 (ms) |

---

## 10. ADR index

Directory: [`docs/adr/`](adr/), with its own index in [README.md](adr/README.md). Statuses are
in each file.

| ADR | Topic | Decides | File |
|---|---|---|---|
| 0001 | Adoption of SYNTHESIS and the ADR process | adoption; R1–R5 | [0001](adr/0001-adopt-research-synthesis-and-adr-process.md) |
| 0002 | Determinism contract | D1–D4; R1; R2 for simulation | [0002](adr/0002-determinism-contract.md) |
| 0003 | Workspace layering and dependency policy | D7; SYN §4; B-ARCH-3 | [0003](adr/0003-workspace-layering-and-dependency-policy.md) |
| 0004 | Benchmark discipline | D8; R2; CAL-1; B-ISA; B-TICK | [0004](adr/0004-benchmark-discipline.md) |
| 0005 | Voxel format B8P | D11; format side of O2 and O7 | [0005](adr/0005-voxel-format-b8p.md) |
| 0006 | `BrickId`, copy-on-write, repack, presentation epochs | D10, D12, D14 (GPU pool) | [0006](adr/0006-brickid-copy-on-write-repack-and-presentation-epochs.md) |
| 0007 | `LodPolicy`, focus points, `SimProfile` windows | D20, D2 (windows); O2 | [0007](adr/0007-lodpolicy-focus-points-and-simprofile-windows.md) |
| 0008 | Traversal acceleration | O1; D15 | [0008](adr/0008-traversal-acceleration.md) |
| 0009 | LOD0 production | O3 | [0009](adr/0009-lod0-production.md) |
| 0010 | Edit admission and slicing | D13 | [0010](adr/0010-edit-admission-and-slicing.md) |
| 0011 | GPU API, kernel and upload rules | D16–D19, D21–D23; R3; O13 | [0011](adr/0011-gpu-api-kernel-and-upload-rules.md) |
| 0012 | Structural solver staging | D27, D28; O4 | [0012](adr/0012-structural-solver-staging.md) |
| 0013 | Moving matter | O12 | [0013](adr/0013-moving-matter.md) |
| 0014 | Lighting architecture | D24–D26; O6, O8, O9, O11 | [0014](adr/0014-lighting-architecture.md) |
| 0015 | Physics and destruction | D29, D30; O5, O10 | [0015](adr/0015-physics-and-destruction-architecture.md) |
| 0016 | Audio architecture | D31–D33; R4 | [0016](adr/0016-audio-architecture.md) |
| 0017 | Persistence: seed, journal, checkpoints | D5; D14 (disk) | [0017](adr/0017-persistence-seed-journal-checkpoints.md) |
| 0018 | Engine runtime: job system, tick pipeline, entity store, VXP | D3 (mechanics), D6, D9; tick pipeline; thread plan | [0018](adr/0018-engine-runtime-jobs-tick-entities-vxp.md) |
| 0019 | Lead rulings on the open items | L1–L30: ADR README open questions 1–21, ACCEPTANCE §7 items 1–16 (L27, L28 deferred; L10, L17 and L1's "LOW speed cap last" superseded in part by ADR 0022) | [0019](adr/0019-lead-rulings-on-open-items.md) |
| 0020 | M1 voxel contract details (Proposed, in force for M1) | Keys, N2, B8P bytes, chunk entry and blob, chunk AADF, `BrickId`s, edits, reports, hash, traversal rule, `vx-lod` types | [0020](adr/0020-m1-voxel-contract-details.md) |
| 0021 | Presentation epochs: record, byte ownership, retention and coalescing (Proposed, in force for M1) | D10 details: epoch record, ownership, retention, coalescing, consumers; §5.3 and §6.4 TODOs | [0021](adr/0021-presentation-epoch-record-and-retention.md) |
| 0022 | Lead rulings, round 2 | L31–L41: ADR README open questions 22–24, ACCEPTANCE §7 items 4, 17, 18, §11 items 1, 13, 21 (L35 deferred); supersedes in part ADR 0019 L10, L17, L1's "LOW speed cap last" and ADR 0014's "B-L6 / B-L7" | [0022](adr/0022-lead-rulings-round-2.md) |
| 0023 | Art direction and world reference (owner scope Accepted as owner instruction; engineering decisions Proposed until their gates; O14 Proposed) | AGENTS.md §1 look and world, and the owner's feature list as it bears on the look; G-G1 split, G-G8, AD-1 to AD-14, GX-12 to GX-16, ME-6; style as data; state classes and presentation time; PF-12 allocation per tier; weathering planes; `phys_class` and `MaterialId` bands; O14; ADR 0014 §8 and ADR 0016 §1 superseded in part, by addition | [0023](adr/0023-art-direction.md) |
| 0024 | Flagship demo: a cozy building-and-destruction sandbox (scope Accepted as an owner instruction; statuses by part in its header) | The demo's scope and pillars; vx-build, vx-character, game-sandbox; `Command::Design`; `EditOp::Place`; the verification queue (amends ADR 0012 §2 in part); milestones M3b and M4b, M9 redefined, the M4b+ track and RV-1, track 6; the feature-list traceability (§23.2); milestones for vx-space, vx-nav, vx-anim, vx-entity, vx-platform and P5–P7 | [0024](adr/0024-flagship-demo-sandbox.md) |
| 0025 | `vx-material` schema: the M1 contract of the material tables (Proposed, revision 5, until M1 gate 5's independent verification) | `MaterialId` bands and roles, `phys_class` (F1), `FracturePattern` codes with `Masonry` reserved (F3), versioned tables and their hashes (F6); S, R and P table classes, R fixed per session; the M1 tables; reserved F7 and F8 table ids with owners; table changes at a tick boundary, the snapshot history and the presentation log; the JSON schema file, `material_lint`'s M1 checks, the migration rule and the load policy; the default set v1; answers AR-06 to AR-15, files AR-17; amends by addition ADR 0016 §1, ADR 0017 §1 and §3, ADR 0018 §3 and §6 (and §5's reading), ADR 0024 §14 (those of ADR 0017 and ADR 0018 accepted by ADR 0029 L57) | [0025](adr/0025-vx-material-schema.md) |
| 0026 | Lead rulings, round 3: M1 stage C and the M0/M1 errata | L42–L51: ME-3's accounting (FAILs stand; budgets re-derived in ADR 0027, reserved), B-REP-1's LOD 0 window, ADR 0008's M1 evidence, ADR 0005's aids at M1, B-ID-1's CPU half, `BenchResult` scope, M0 gate 3's wording, `vx-fixtures` and `vx-raycast` layering, gate 2's reference (mode V) | [0026](adr/0026-lead-rulings-round-3.md) |
| 0028 | Lead rulings, round 4: W-LIT and M1 gate 3 | L52–L55: the 1.5× rule against 01 Table A is two-sided (B-0009's verdicts unchanged); gate 3's B-REP-LIT is recorded on three exterior scenes and judged but not met as specified (interior scene and published comparison open); ME-3's per-column rule on filled-world fixtures only; W-LIT bytes per surface voxel are lower bounds | [0028](adr/0028-lead-rulings-round-4.md) |
| 0029 | Lead rulings, round 5: ADR 0025's open items | L56–L60: M1 gate 5 is met for `PhysMaterial` with its table reserved (fields by ADR 0015's M4 revision); ADR 0025's amendments of ADR 0017 and ADR 0018 accepted by addition; the fixtures take the default set v1 through the edge `vx-fixtures` → `vx-material`; the re-runs of B-REP-1 and B-REP-LIT filed in the `vx-material` record; the "Attribute planes" ADR commissioned at the M3 exit, AR-18 to ADR 0024 | [0029](adr/0029-lead-rulings-round-5.md) |

---

## 11. Known gaps and inconsistencies

Items settled, deferred or amended by [ADR 0019](adr/0019-lead-rulings-on-open-items.md),
[ADR 0022](adr/0022-lead-rulings-round-2.md), [ADR 0024](adr/0024-flagship-demo-sandbox.md) or
[ADR 0025](adr/0025-vx-material-schema.md) say so; the others are still open.

1. **Worker count and capacity.** W = cores − 2 (SYN §5.1, 06 §6.3) vs capacity (cores − 1) ×
   16.67 × 0.75 (SYN §5.3, 07) vs W = 2 on LOW (B-TICK). c-eng E9 recommends one formula, W × T × u.
   *Settled: ADR 0019 L6* (§4, §8.2). *Settled: ADR 0022 L32* (§8.2): only audio's worker jobs
   count inside C, and the sums are restated; the audio real-time thread stays outside C, bounded
   by AU-2 (ACCEPTANCE §7 item 17).
2. **CAL-1 units.** SYN §5.3 calls every column "LOW units", but CAL-1 produces per-tier factors.
   *Settled: ADR 0019 L7* (§8.2).
3. **`BrickId` placement.** The payload header (c-gpu F2), (LOD, toroidal coordinate) identity
   (c-dest F2) and a per-chunk side array (ADR 0006, Proposed) compete.
   *Settled for M1: ADR 0019 L14* (side array; B-ID-1 and B-COW-1 can still overturn it).
4. **`ChunkKey`.** 01 uses `IVec3 >> 6`; 05 uses `{ lod: u8, x, y, z: i32 }`. They are not unified.
5. **`VxHit.brick_slot`** (02) vs `BrickId` in the visibility buffer (ADR 0006). The VB bit packing
   is not specified.
6. **Chunk-AADF bit layout** under O1 default B, and the step caps for B, are not specified.
   ADR 0019 L15 fixes the entry at 8 bytes with six 4-bit distances; `vx-voxel` fixes the exact
   bit layout in M1. The step caps for B are still open: M1's CPU twin has none (ADR 0020 §11),
   so caps or early stops in the M3 kernel change the twin with them (§6.3).
7. **LOD hand-off convention.** 01/05 vs 02 differ by 1.85–3.8× in world VRAM [EST c-gpu M5]. No
   values are chosen. The default simulation window is a square of side 96 m (±48 m): ADR 0020
   §12 settles the shape that ADR 0019 L5 had called a radius (ACCEPTANCE §7 item 18).
   *Settled (window shape only): ADR 0020 §12; ADR 0022 L31.* The hand-off convention is open.
8. **Restitution.** The scalar in `PhysMaterial` (03) vs the per-pair e(v) table shared with audio
   (c-aud, G-EV). *Settled: ADR 0025 rule 39* (Proposed until M1 gate 5): `PhysMaterial` has no
   scalar restitution; e(v) per `phys_class` pair is the only one, read by physics and audio.
9. **Acoustic LOD rule** (09: solid if one axis fully blocked) vs 01's majority rule (≥ 2 of 8
   children).
10. **Fire rate.** 03 §4.6 says 10 Hz, 03 §6.1 and §6.5 say 15 Hz (c-skep L2).
    *Settled: ADR 0019 L9* (15 Hz, one step every 4th tick).
11. **Far-job due ticks.** 06 uses nav repair at t + 6; ADR 0010 derives k from a work estimate.
12. **Upload µs budget.** D21 gives no value. The P0/P1 allocation is 0.5 / 0.5 / 0.4 / 0.3 ms,
    and B6's threshold is 0.5 ms p99.
13. **Memory rows.** SYN §5.4 omits 07 §4.4's pipelines/driver, navigation, streaming I/O, replay
    and code rows, although its reserves assume them. §8.3 restores them from 07; the lead should
    confirm.
    *Settled: ADR 0022 L41.* The restoration is confirmed, because SYN §5.4's reserves assume them.
14. **Crates without a track or milestone in SYN:** vx-space, vx-nav, vx-anim, vx-entity,
    vx-platform. vx-sim and vxe appear only through M4 and M3 scope.
    *Settled: ADR 0024 §22* (§3). Track 6 (flagship demo) is added. vx-platform and vx-entity:
    track 6, M3b. vx-anim: track 6, M4b (rigid parts) and M9 (bone fragments). vx-nav: track 6,
    M9. vx-space: track 4, M6 (audio air graph). vx-sim: tracks 2 and 6, M3b (stage 0), M4 and
    M4b. vxe: tracks 3 and 6, M3 (`--headless`) and M3b (interactive loop). vx-test: track 5, M3,
    M3b and M7. Frame passes: P7 UI in M3b, P6 in M4b, P5 and P7 post in M5.
15. **Dependencies not yet approved in `docs/DEPENDENCIES.md`:** wgpu, winit, zstd and c-aud
    §8.7's `windows-sys` are absent; `cpal` (feature-gated in c-aud §8.7) is listed only under
    Rejected, "kept only as a possible optional backend".
    *Settled: ADR 0019 L23.* The four are listed as Planned and become Accepted only in the commit
    that adds them, with measured clean-build cost; `cpal` stays rejected except as a possible
    optional backend.
16. **Layer rule wording.** SYN §4.1 rule 1 says "only layers below", while §4.2 lists edges inside
    a layer: vx-reflect → vx-json; vx-trace → vx-json; vx-epoch, vx-raycast and vx-io → vx-voxel;
    vx-space → vx-jobs; vx-gen → vx-material; vx-sim → the other L2 simulation crates. ADR 0003
    allows the listed edges if acyclic.
    *Settled: ADR 0019 L3* (ADR 0003's wording governs; edges listed in §3).
17. **Miri.** AGENTS.md §3 said it is available; c-eng E8 found it is not installed.
    *Settled: ADR 0019 L19* (pinned `nightly-2026-12-01` for Miri only; §7).
18. **Audio layers.** SYN D33's one-line description of L1 / L2 / L3 lists tools (AR(32) click
    detector, M_max loudness check, `vx-audio-qa`). Report 10 defines them as white-box invariants,
    black-box metrics and human listening; this document follows report 10 and c-aud.
19. **LOW-iGPU.** c-skep M6's split of LOW into LOW-dGPU and LOW-iGPU is not adopted.
    *Deferred: ADR 0019 L27,* to M8.
20. **Cachegrind LL geometry.** The ADR README (open question 6) reports that cachegrind rejects a
    9 MiB LL at 16-way and 12-way and accepts it at 9-way. M0 gate 4 and B-ST-1 need a stated
    geometry.
    *Settled: ADR 0019 L18* (§7).
21. **Default segment size vs O13.** ADR 0019 L17 makes 128 MiB the default GPU pool segment and
    keeps larger segments with O13, while ADR 0011's status line and §7 state O13's in-force default
    as segments that request the adapter's `max_storage_buffer_binding_size` (ADR README open
    question 24).
    *Settled: ADR 0022 L33.* ADR 0011's O13 default stands: the pool requests the adapter's limit.
    128 MiB is the segment size only on adapters that report wgpu's default (lavapipe, WebGPU
    conformance), a path CI tests; B-BIND (M8) can revise this through O13.
22. **The look is verified on lavapipe until M8.** AD-1 to AD-6, AD-9 to AD-14 and GX-12 to
    GX-16 run here (ADR 0023 §3); AD-7 (iii) and AD-8 need the owner, and PF-12 with ADR 0023
    §6.1's rows needs real GPUs (M8).
23. **Per-piece variation vs ME-3.** A full brick with 3–4 materials carries 140 B of payload,
    2.2 B per surface voxel on one exposed face, before brick-table and chunk overhead, against
    ME-3's 3.0 B [DERIVED ADR 0023 §7]. B-REP-MASONRY (M3b; complete by the M5 exit) measures;
    the content adapts.
24. **Vista memory.** W-VISTA's 10 km needs three extra rings on every tier; on 05's base that
    puts MID and HIGH over their world pools (about 1.80 of 1.60 GB and 6.45 of 5.0 GB
    [DERIVED ADR 0023]). The view distance is per tier (ADR 0023 §12 item 8; the owner's Q1
    default); the M8 tier-preset ADR sets the ring count per tier.
25. **Tiny Glade's GPC talk is unread.** No method in ADR 0023 comes from it; a human should
    watch it before M5 names a depth-of-field or GI method (ADR 0023, Open items).
26. **Morton slicing vs construction order** (found writing ADR 0024). ADR 0010 §2 admits large
    ops as Morton-ordered chunk slices, and ADR 0012 runs L0 per slice. Morton order does not
    follow support paths, so a half-built structure can be detached during construction
    [DERIVED in ADR 0024 from DR §3e.3].
    *Amended in part: ADR 0024 §8* (Proposed until B-BUILD-4, M4b). `Place` slices apply in the
    order the op lists them and are never split: the topological wave order, each prefix
    passing L1 and L1.5 under G3's load case, temporary supports, and a named, counted
    fallback that only destruction cancels. Destruction edits take the edit budget first
    and apply before `Place` slices in every chunk.
27. **Bond strength across a material boundary** (found writing ADR 0024). ADRs 0012 and 0015 do
    not say which material's strength a BCG face takes when its two sides differ (mortar and
    stone; a built element on terrain).
    *Proposed: ADR 0024 §10* (until B-BUILD-7, M4b). Each face sample takes the weaker material's
    cohesion, friction, f_t and f_c; the masonry ADR writes the rule into ADRs 0012 and 0015
    before M4's fracture work.
