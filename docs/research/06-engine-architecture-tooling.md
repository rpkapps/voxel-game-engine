# 06: Engine architecture and AI-native tooling

Phase-1 research report, engine architecture and tooling domain. Date: 2026-12-15.

Scope:

- workspace and crate layout for fast compilation;
- the entity model (ECS or bespoke);
- the deterministic job system, tick structure, replay and input recording;
- hot reloading of shaders, data, Rust code and scripts;
- the machine-readable control and inspection protocol, headless mode and autonomous tests;
- procedural content written as data;
- the dependency (build vs buy) policy;
- the subsystems no other report owns: animated voxel characters, NPC navigation through destroyed
  terrain, the engine-level audio pipeline, and genre flexibility.

This report builds on the interfaces in reports 01 (SBT storage, `EditOp`/`EditReport`, 8³ bricks
with one `u64` per 4³ block), 02 (wgpu/WGSL, `FrameStats`, `render_to_png`), 03 (60 Hz
CPU-authoritative tick, budgets in core-ms) and 09 (air graph, `PropagationFrame`). It does not
re-derive them.

**Evidence legend** (same as reports 01, 03 and 09):

- **[READ]**: I read the source in this session (full text, the cited part, or the code).
- **[SNIPPET]**: I saw only a search snippet or an abstract.
- **[RECALLED]**: from memory and not verified here. Check it before it drives a decision.
- **[MEASURED]**: produced by a throwaway prototype on this machine (§4.1). All measurements were
  taken while other research agents shared the 4 vCPUs (load average 1.2–6.2), so they are noisy
  single samples or best-of-N. Use them for relative comparisons only.
- **[ESTIMATE]**: derived arithmetic, with the derivation shown.

---

## 1. Summary and recommendation

**Recommendation: a layered workspace of about 25 small std-first crates around three ideas.**

1. **The simulation is a pure function.** `S(t+1) = F(S(t), I(t))`, executed by a
   deterministic data-parallel job system.
2. **Every outside influence is a tick-stamped input.** This covers players, AI agents, hot
   reloads and network peers. Everything is therefore replayable.
3. **A JSON-RPC control protocol exposes all state and schemas.** AI agents drive the engine with
   it and no GUI.

Key decisions, each with its main evidence:

1. **No general ECS. The voxel world and the simulation fields are bespoke data-oriented systems
   keyed by `BrickKey`.**
   - A small in-house entity store holds the few "things": characters, projectiles, lights,
     emitters, fragment links. It uses typed SoA tables, generational ids and deterministic
     iteration order.
   - Entities number 10²–10⁴. Voxels number 10⁹–10¹⁰.
   - Cost of the alternatives: `bevy_ecs` 0.20 has a dependency tree of 80 crates and takes
     36.9 s clean (debug); `hecs` has 5 crates and takes 2.2 s [MEASURED]. Tree sizes here and
     below include the probe crate, as in B-0001.
2. **Determinism uses static decomposition, dynamic scheduling and an ordered combine.**
   - Work items are chunks, structures or islands, listed in key order. Any thread may run any
     item. Each result goes to the item's slot, and slots are combined in index order.
   - Measured on a 16 M-element f32 sum: **1 distinct bit pattern** over 1–4 threads × 10 runs.
     rayon's adaptive `par_iter().sum()` gave **21 distinct bit patterns** over the same 40 runs,
     at equal speed (6.6 vs 6.9 ms on 4 threads) [MEASURED].
   - Long jobs (structural L2/L3, nav rebuild, audio propagation) become **fixed-latency async
     jobs**. Their results apply at a predetermined tick, never "when ready" (N2).
3. **Hot reload in four tiers, from safest to riskiest:**
   - **data:** JSON, schema-validated, applied at a tick boundary as a recorded input;
   - **shaders:** WGSL → naga → pipeline swap (report 02);
   - **gameplay scripts:** wasmi, fuel-metered, optional feature;
   - **Rust code:** *hot restart*. Rebuild, restart, restore the snapshot, then optionally replay
     the last N seconds of recorded inputs under the new code (N4). Dylib or Subsecond-style
     in-process patching is an optional dev convenience only. Subsecond patches only the "tip"
     crate and does not support struct layout changes [READ].
4. **The control protocol is VXP: JSON-RPC 2.0, newline-delimited, over stdio or a TCP or Unix
   socket.** It has method discovery and JSON Schema for every type.
   - Commands that mutate state become inputs at an explicit tick, so an agent session is itself
     a replay (N3).
   - Images and voxel dumps go to files: PNG from an own encoder, about 100 lines, 0.8 MB and
     21 ms for a 1280×720 frame, verified pixel-exact by an independent zlib decoder [MEASURED].
   - Precedent: the Bevy Remote Protocol, which is JSON-RPC 2.0 with `world.query`,
     `registry.schema`, `+watch` methods and `rpc.discover` [READ]. An MCP adapter is a thin shim,
     since MCP is also JSON-RPC 2.0 over stdio [SNIPPET].
5. **Workspace: a flat `crates/` layout, stable toolchain, lld, `opt-level = 1` for workspace crates
   and 3 for dependencies, `debug = "line-tables-only"`, and no syn-based derives in engine crates.**
   - On a synthetic 18 k-line codebase, splitting into 12 crates cut a leaf-body rebuild from
     **1.7–2.0 s to 0.46–0.56 s** and the clean build from 7.8 to 4.4 s [MEASURED].
   - `opt-level = 0` code ran **4–17× slower** than `opt-level = 1` on the nav prototype
     [MEASURED]. That makes O0 unusable for running voxel-scale tests.
6. **Navigation: bit-parallel column walkability on the 10 cm occupancy level, plus HPA\* over
   6.4 m chunks with incremental rebuild (N1).** Measured [MEASURED]:
   - walk masks **20× faster** than the scalar reference, bit-identical: 27 vs 546 ns per column;
   - an HPA\* query costs **0.39–0.48 ms**, against 21–26 ms for full A\*. Mean path cost is 1.05×
     optimal and reachability agrees in 400/400 queries;
   - one 1.5–2.5 m blast costs **2.4 ms mean, 4.4 ms max** of single-core update. The result is
     identical to a rebuild from scratch.
7. **Characters are articulated "bone fragments".**
   - Each bone is a small local SBT with a transform, rendered, collided and carved through the
     same paths as physics fragments (reports 02 and 03). Dismemberment is an ordinary `EditOp`.
   - Joint seams are filled by forward-splatting the few voxels near each joint every frame (N7).
   - Tet-cage inverse deformation (Luton & Tricard, HPG 2025) is the HIGH-tier option for
     soft-skinned creatures [SNIPPET].
8. **Audio at engine level** wires typed simulation events (contact, fracture, splash, combustion)
   to report 08's synthesis, then to report 09's propagation, then to the mixer.
   - The fracture event carries report 03's exact integer moments. These give report 08's
     shape-class key directly (N10).
   - Audio never feeds the simulation.
9. **Dependencies.** Buy, each justified in DEPENDENCIES.md:
   - wgpu + naga (report 02);
   - winit, behind a `platform` trait, for now;
   - glam;
   - wasmi (optional);
   - a platform audio backend.

   Build: JSON, reflection, schemas, the job system, entity store, protocol server, PNG, profiler,
   hashing, RNG, file watching, FLIP-style image metric and WAV writer.

   Avoid in the engine graph: `image` (105 crates, 40.5 s), `wasmtime` (167 crates, 99.6 s),
   `bevy_ecs`, serde derive, async runtimes and HTTP stacks [MEASURED].

**What this beats in the reference engine** [READ, yoshie/voxel-engine `Options.h`, `README.md`,
`docs/ARCHITECTURE.md`]:

- Its agent tooling is a set of ad-hoc CLI flags: `--screenshot`, `--frame`, `--cam`, `--bot`,
  `--quit-after`, `--benchmark`, and the test hooks `--ignite` and `--smash`. It has no
  query protocol, no determinism, no replays and no schema.
- Its performance claim was never measured on a GPU.
- It has no skeletal animation, navigation, audio or saving: its characters are 7 rigid meshed
  parts with a cylinder controller.

---

## 2. Requirements derived from the goals

| # | Requirement | Source |
|---|---|---|
| A1 | Incremental rebuild of the crate being edited plus relink is ≤ 2 s for leaf crates and ≤ 10 s for core crates on a 4-core dev box. Clean dev build ≤ 3 min. `cargo check` of one crate ≤ 1 s. | "fast compiles", AI iteration loops |
| A2 | Simulation is bit-reproducible for (build, platform, seed, input stream), independent of thread count and run. HashMap iteration, wall-clock time and scheduling order never influence state. | AGENTS rule 4 |
| A3 | Every state change from outside the tick function is an input with a tick stamp: player, network, AI agent, data reload or script reload. | A2 plus replay and debugging |
| A4 | All engine state can be queried, and its schema discovered, as JSON with no GUI. Agents can step, pause, capture frames and read perf counters. | "complete machine-readable inspection", "no editor" |
| A5 | Headless mode with no window: sim-only, or render offscreen on lavapipe or a real GPU. | Environment (no GPU), CI |
| A6 | Every optimised path has a reference implementation and an equality test. Golden images use perceptual tolerance. Perf is gated against regressions. | AGENTS rules 3 and 8 |
| A7 | Hot reload of shaders, data and gameplay, with a defined state-migration story and no undefined behaviour. | "live modification and hot reloading" |
| A8 | No AI or network dependency at runtime. The protocol is a dev and test feature that ships compiled out, or disabled by default. | AGENTS §1 |
| A9 | Every per-tick cost is budgeted per tier in core-ms. Overload degrades quality or latency, never the tick rate. | "consistent frame rate during extreme destruction", report 03 P6 |
| A10 | Entities are few (10²–10⁴), voxels many (10⁹–10¹⁰). Entity code must not impose its costs on voxel code (archetype moves, change detection). | world scale |
| A11 | Characters are voxel-native and animated. They can be destroyed with the same edit ops, and they use no textures or UVs. | "animated voxel characters", graphics goals |
| A12 | Navigation repairs itself within ≈ 100–200 ms of a collapse, within a bounded per-tick budget. | "NPC navigation through destroyed environments" |
| A13 | Audio comes from simulation events with physically based synthesis and propagation, and is testable offline. | AGENTS rule 9 |
| A14 | Procedural models, materials and worlds are data that agents can write, validate and preview. | "procedural models and materials" |
| A15 | Minimal dependencies, each justified. No proc-macro-heavy crates in hot rebuild paths. | AGENTS rule 6 |

---

## 3. Survey of approaches

### 3.1 Compile speed and workspace layout

- **Linker.** Since Rust 1.90 (September 2025), `x86_64-unknown-linux-gnu` links with rust-lld by
  default; opting out is `-Clinker-features=-lld` [SNIPPET]. The repo already pins clang + lld in
  `.cargo/config.toml` [READ]. That stays as the explicit setting for older toolchains and CI.
- **Cranelift backend** (`rustc_codegen_cranelift`).
  - It is nightly only, as the `rustc-codegen-cranelift-preview` component.
  - The 2026 project goal reports 5–12% faster on Zed and 10–15% on average, up to ~30% for single
    crates [SNIPPET].
  - Unwinding is unsupported, and `std::arch` is only partly supported [SNIPPET].
  - Reports 01 and 03 rely on AVX2, BMI2 and AVX-512 intrinsics. **Not adopted.** It stays a CI
    experiment only if the project ever moves to nightly.
- **Parallel front end** (`-Zthreads`, nightly). Claimed up to 50% on real code with 8 threads.
  The 2025 goal says 20–30%. An independent test found at best 5%, and a 14% slowdown in one
  configuration [SNIPPET]. **Not adopted** (stable toolchain).
- **Dynamic linking for dev** (Bevy's `dynamic_linking` feature, `bevy_dylib`). Bevy's setup guide
  calls it the biggest incremental win for Bevy [SNIPPET]. It mainly cuts link time of a huge
  dependency.
  - Our engine crates are small, and lld already links fast. The synthetic benchmark's whole leaf
    rebuild, link included, took 0.46 s [MEASURED].
  - **Not needed initially.** Benchmark B-ARCH-3 re-measures link time as the real engine grows.
- **Flat workspace.** matklad recommends a flat `crates/` directory under a virtual manifest for
  projects of 10 k to 1 M lines [SNIPPET]. Crate boundaries are the unit of parallel and
  incremental compilation.
- **Measured here** (§4.1, P4; synthetic code, 17.9 k lines, 11 modules vs 12 crates):

  | Layout | Clean | Leaf body edit | Core body edit | Core add-fn |
  |---|---|---|---|---|
  | 1 crate | 7.8 s | 1.72–2.00 s | 1.51–1.83 s | 1.45–2.20 s |
  | 12 crates | 4.4 s | 0.46–0.56 s | 0.97–1.11 s | 0.96–1.05 s |

  Both rows used O0 and line tables. With `opt-level = 1`, the 1-crate layout took 14.2 s clean
  and 1.65–2.36 s per leaf edit, and the 12-crate layout took 12.4 s clean and 0.95–1.20 s per
  leaf edit.
- **Dev opt level.** The same nav code ran at 214 / 57 / 40 ns per column at O0 / O1 / O2. The
  scalar reference ran at 13 499 / 799 / 423 ns. BFS took 4.25 / 0.98 / 0.62 ms per chunk
  [MEASURED]. Voxel-scale tests at O0 are 4–17× slower than at O1. O1 roughly doubles the
  12-crate leaf rebuild (0.5 → 1.1 s). **Use O1 for workspace crates and O3 for dependencies.** A `check` loop covers pure type
  iteration.
- **Proc macros.** syn-based derives cost compile time on every rebuild of the deriving crate.
  serde + serde_json with `derive` measured 14 crates and 7.2 s clean; nanoserde 3 crates and
  1.8 s; miniserde 11 crates and 4.0 s [MEASURED]. Reflection here uses `macro_rules!` (§6.4).

### 3.2 Entity model: ECS or bespoke

| Option | Deps / clean debug | Fit |
|---|---|---|
| `bevy_ecs` 0.20 | 80 crates, 36.9 s [MEASURED] | Archetype storage, parallel scheduler and change detection, plus a reflection and remote ecosystem (BRP). System order is ambiguous unless constrained, so determinism must be imposed [RECALLED]. Heavy proc macros. |
| `hecs` 0.11 | 5 crates, 2.2 s [MEASURED] | Minimal archetype ECS with no scheduler. Iteration order follows archetype and insertion order, which is deterministic for a deterministic op sequence [RECALLED]. |
| flecs (C, Rust bindings) | C build | Relationships and queries; a C dependency [RECALLED]. |
| Overwatch-style ECS for netcode | n/a | Determinism-centred ECS used for prediction and rollback (GDC 2017) [SNIPPET]. |
| **Bespoke typed tables** (recommended) | 0 | One SoA table per entity *kind*, generational ids, optional sparse side tables, no archetype moves. Iteration in dense order, which is deterministic. |

**Why bespoke.**

- The heavy state is not entity-shaped:
  - the SBT world (report 01);
  - the BCG nodes and bonds (report 03);
  - fluid, fire and smoke planes;
  - VSRC GI pages (report 04);
  - nav chunks (§6.7).

  All of these are keyed by `BrickKey` or chunk, sorted by Morton order, and owned by their
  subsystem.
- *Entities:*
  - characters, 10²–10³;
  - projectiles, 10²–10³;
  - lights and emitters, 10³;
  - fragment bodies, up to 10⁴ (report 03 B-RB-1).
- [ESTIMATE] A pass over 10⁴ entities at ~10 ns each costs ~0.1 ms. At 256 B each they occupy
  2.5 MB. An archetype ECS's flexibility buys little at this scale.
- Its costs would be compile time, a scheduler that must be overridden for determinism, and an
  inspection model that differs from the voxel systems. The typed-table design reuses the same
  reflection (§6.4) for the protocol, saves and replays.

### 3.3 Determinism, fixed timestep, jobs and replays

- **Fixed timestep with interpolation.** Gaffer's accumulator loop [SNIPPET]. Report 03 fixes the
  simulation at 60 Hz, with fields at 30 or 15 Hz, and the renderer interpolates.
- **Lockstep and desync detection.**
  - Factorio sends inputs only, checks a CRC every tick against a replay, and writes desync reports
    with both states. Its full-state CRC is too slow to run routinely ("heavy mode") [SNIPPET].
  - Frontier's GDC 2024 talk (*Realms of Ruin*) shipped cross-platform determinism on PC, Xbox and
    PS5, used for networking, replays and anti-cheat, and stresses desync tooling [SNIPPET].
  - Teardown moved destruction to fixed-point integer math for multiplayer. Destruction travels as
    deterministic commands, everything else as state sync, because voxel deltas are "simply too
    much data" [SNIPPET].
- **Float determinism.**
  - Box2D v3.1 is cross-platform deterministic in floats. It disables FMA contraction, avoids
    fast-math, and uses its own sin/cos/atan2 approximations, at no noticeable cost [SNIPPET].
  - Rust does not contract `a*b+c` into an FMA without an explicit `mul_add`, and x86-64 uses SSE2,
    not x87 [RECALLED]. `f32::sin` and the other transcendentals call the platform libm
    [RECALLED]. Simulation code must therefore use its own `dmath`.
  - glam "attempts to provide bit-for-bit identical results on all platforms" unless `fast-math`
    is enabled [SNIPPET].
- **Parallel reductions.**
  - rayon's work-stealing splits adaptively, so float reductions vary between runs. The usual fix
    is fixed-size blocks reduced in order [SNIPPET]. Measured here: 21 distinct results out of 40
    runs, against 1 out of 40 with fixed chunks [MEASURED].
  - CUB has the same split between its deterministic and atomic reduce modes [SNIPPET].
- **Job systems.**
  - Naughty Dog's GDC 2015 fiber job system: jobs yield on counters, fibers have minimal overhead,
    and the engine is frame-centric [SNIPPET].
  - FiberTaskingLib reproduces it [SNIPPET].
  - Fibers make waiting cheap but complicate Rust borrow and TLS rules, and they make stacks
    opaque to tooling. Fork-join phases inside a static per-tick graph are simpler and enough
    here, because the tick graph is known ahead of time.
- **Dispatch cost** [MEASURED, VM shared with other agents]:
  - condvar-parking pool: 58–63 µs per 64-task fork-join on 4 threads;
  - rayon `install`: 46–54 µs;
  - pure spinning pool: 1.8 µs on 2 threads but **5.4 ms on 4 threads**, because spinning workers
    were descheduled on the oversubscribed vCPUs.

  The design consequences:
  1. Bound the number of fork-join phases per tick, to 50 or fewer.
  2. Spin briefly (≤ 20–50 µs) during the tick burst, then park.
  3. Size the pool to the cores actually available. Never assume that spinning is free.

### 3.4 Hot reload

| Tier | Mechanism | State story | Risk |
|---|---|---|---|
| Data (materials, configs, generators, animation params) | File watch → parse → schema-validate → `Command::SetConfig` at next tick | Pure data; recorded in the replay | Low |
| Shaders | WGSL watch → in-house preprocessor → naga validate → pipeline swap (report 02) | GPU caches flagged dirty by version | Low |
| Scripts (wasm, optional) | Swap the module; call the old module's `save()` and the new module's `load(bytes)` | Explicit serialisation | Medium |
| Rust, hot restart (recommended) | Rebuild, then `snapshot` → exec new binary → `restore` → optional replay of the last N s of inputs | Snapshot = world delta journal + entity tables + sim state (versioned) | Low; costs rebuild time + restore |
| Rust, dylib reload (`hot-lib-reloader`, libloading) | Game code in a dylib; reload on change | No signature changes. Type changes "require care" [SNIPPET]. A layout hash check is needed. | High (UB on layout change) |
| Rust, Subsecond (Dioxus) | Jump-table indirection via `subsecond::call`; the `dx` CLI thin-links patches | Tip crate only. Struct layout changes are unsupported and can crash. Thread-locals in the tip crate reset [READ]. | High, experimental |

**Hot restart is the default.** A deterministic engine makes it nearly as good as in-process
patching:

- the snapshot restores the exact state;
- replaying the recent inputs under new code shows the *counterfactual* effect of the change on
  identical inputs (N4).

That is something in-process patching cannot offer. Cost: rebuild (≈ 0.5–1.2 s for a leaf crate
in the synthetic benchmark [MEASURED]) plus exec plus restore (B-ARCH-7).

### 3.5 Machine-readable inspection and control

- **Bevy Remote Protocol (BRP)** [READ, `bevy_remote/src/lib.rs`]:
  - JSON-RPC 2.0 over HTTP;
  - methods include `world.get_components`, `world.query`, `world.spawn_entity`,
    `world.mutate_components`, `world.get_resources`, `registry.schema` (JSON Schema per reflected
    type), `world.get_components+watch` (streaming), `input.key`, `input.click`, `diagnostics.get`
    and `rpc.discover` (OpenRPC discovery);
  - third-party MCP bridges exist (`bevy_brp_mcp`) [SNIPPET].

  BRP shows the pattern works. It is ECS-only, though: it has no voxel regions, no deterministic
  stepping and no frame capture.
- **Model Context Protocol** [SNIPPET]:
  - JSON-RPC 2.0 messages over stdio or streamable HTTP;
  - tools take JSON Schema 2020-12 inputs;
  - resources are addressed by URI.

  A VXP→MCP shim is therefore a mapping table, not a second implementation.
- **Reference engine** [READ]: command-line flags plus F-key debug views. They are not composable
  and cannot be queried.
- **Design choices for VXP** (§6.5):
  - NDJSON framing over stdio, so a headless engine is just a child process.
  - The same handler is optionally served on a localhost TCP or Unix socket, to attach to a
    windowed run.
  - No HTTP stack: `tiny_http` costs 6 crates and 1.0 s [MEASURED], and is not needed.
  - Binary blobs go to files, and the response returns path + size + hash.

### 3.6 Autonomous testing

- **Golden images.**
  - ꟻLIP (NVIDIA, 2020) produces per-pixel perceived-difference maps that model an observer
    flipping between two images. HDR-FLIP extends it. Code exists in C++, Python and PyTorch
    [SNIPPET].
  - An own port is a few hundred lines [ESTIMATE].
  - Thresholds: mean FLIP plus the 99th-percentile pixel error, with masks for intentionally
    stochastic passes.
- **Perf gating.** Instruction counts (cachegrind or callgrind) have noise orders of magnitude
  below wall time on noisy CI, and rustc-perf defaults to `instructions:u` [SNIPPET]. valgrind is
  installed here [MEASURED: `/usr/bin/valgrind`].
  - Gate CPU code on instruction counts per scenario, on this VM.
  - Gate wall time and GPU ms only on dedicated real-GPU runners.
- **Determinism tests.** The same replay must give the same per-tick state hashes across 1/2/4
  threads and debug/release (cf. report 03 B-DET-1). Factorio-style "heavy mode" recomputes full
  hashes every tick in CI.

### 3.7 Procedural content as data

- **SDF CSG programs.** CSGNet [READ abstract] and ShapeAssembly [READ abstract] show that shape
  programs (boolean trees, or part-assembly code with free parameters) are compact and editable,
  and that a model can write them.
- **Engines and agents.**
  - Infinigen generates whole natural scenes from randomized procedural rules with no external
    assets [READ abstract].
  - SceneCraft (an LLM writes Blender scripts, refined with vision feedback) [READ abstract] and
    3D-GPT (LLM agents that set procedural-generator parameters) [READ abstract] show that agents
    are good at writing *programs and parameters* for procedural generators. That is exactly the
    authoring mode we want.
- **Other generators:**
  - WFC is constraint solving (Karth & Smith 2017) [SNIPPET];
  - CGA split grammars for buildings (Müller et al. 2006) [RECALLED];
  - L-systems (Prusinkiewicz & Lindenmayer) [RECALLED].
- **Reference engine** [READ]:
  - Structures are lists of primitives plus a small builder (`Kit.inl`), all in C++ code.
  - It speeds generation by skipping bricks wholly inside air or rock (`insideAir`, `insideSolid`,
    `reaches`).

  We keep the brick-skipping idea, generalized as interval-arithmetic bounds of the SDF over a
  brick. Programs become data.

### 3.8 Characters

- **Rigid parts.** The reference engine meshes 7 rigid voxel parts per character, posed
  procedurally [READ].
- **Animated SVOs.** Espe et al. keep SVO traversal while applying per-node rotation, translation
  and anisotropic scale, at near-static rendering cost [READ abstract, arXiv 1911.06001].
- **Cage-based inverse deformation.**
  - Luton & Tricard (HPG 2025) enclose meshless or voxel models in a rigged tetrahedral cage and
    render it with interval shading on the raster pipeline [SNIPPET].
  - AMD's tetrahedral-cage ray tracing animates 585 M triangles [SNIPPET].
  - Seyb et al. sphere-trace deformed SDFs via the inverse deformation [SNIPPET].
  - VolTeMorph is a tet-based real-time volume deformation [READ abstract].
- **Voxel skinning.** Willcocks' thesis (2013) deforms sparse voxel octrees with an auto-generated
  skeleton. CGI 2015 does dual-quaternion skinning of voxels [SNIPPET].
- **Teardown** uses dense per-shape volumes with free transforms. Gustafsson's newer engine uses
  8³ sparse chunks [SNIPPET].

### 3.9 Navigation

- **HPA\*** (Botea, Müller & Schaeffer 2004) clusters a grid and precomputes entrances and
  intra-cluster distances. It is up to 10× faster than A\* within ~1% of optimal. On terrain change
  it recomputes the affected clusters [SNIPPET]. DHPA\* and HPA\*+D\* Lite hybrids target dynamic
  maps [SNIPPET].
- **Recast/Detour.** The tile cache suits simple add/remove obstacles. Arbitrary geometry changes
  need a tile rebuild. Tiles are about 32–64² cells [SNIPPET]. Recast voxelizes triangle meshes.
  We already *have* voxels, so its pipeline collapses into bit operations (§6.7).
- **Flight.** Warframe uses SVO navigation with a 64-bit leaf (4³) and a modified A\*
  (Brewer, Game AI Pro 3) [SNIPPET]. That is exactly report 01's 4³-per-`u64` layout.
- **Crowds.** Flow-field tiles (Emerson, Supreme Commander 2), with sector-level pathfinding above
  per-tile flow fields [SNIPPET].

### 3.10 Audio (engine level only)

- Propagation is report 09's.
- Synthesis is report 08's ("modal-plus": voxel-FEM modal banks per shape class and material).
- **Synthesis precedents:**
  - modal synthesis driven by audio-rate contact forces (FoleyAutomatic, SIGGRAPH 2001)
    [SNIPPET];
  - fracture sound from precomputed *ellipsoidal* modal proxies, ~500× faster than per-fragment
    modal analysis (Zheng & James 2010) [SNIPPET].
- Our fragments already carry exact integer mass moments (report 03 N2). The inertia ellipsoid is
  therefore free, and it feeds report 08's shape-class selection (N10).

---

## 4. Quantitative comparison

### 4.1 Measurements made for this report

Machine: 4 vCPU Intel Xeon @ 2.30 GHz (AVX-512), 15 GB RAM, rustc 1.97.0, clang + lld. Other
agents were running, at load average 1.2–6.2. The prototypes are throwaway code in the session
scratchpad (`proto-arch/`) and must be ported to the repo's bench harness before any number
enters `docs/benchmarks/`.

- **P1, dependency compile cost.**
  - Method: one probe binary per candidate at default features, then `cargo fetch`, `rm -rf
    target`, `cargo build -j4` (debug, lld), one sample.
  - Crate counts are `cargo tree -e normal --prefix none | sort -u | wc -l` and *include the probe
    crate*, the same convention as B-0001.

| Candidate (version resolved) | Crates (with build deps) | Clean debug |
|---|---:|---:|
| lz4_flex 0.14.2 | 3 | 0.6 s |
| libloading 0.9.1 | 3 | 0.5 s |
| crossbeam-deque 0.8.8 | 4 | 0.9 s |
| tiny_http 0.12.0 | 6 | 1.0 s |
| ruzstd 0.9.1 | 3 | 1.2 s |
| nanoserde 0.2.1 | 3 | 1.8 s |
| hecs 0.11.4 | 5 | 2.2 s |
| png 0.18.1 | 12 | 2.6 s |
| notify 9.0.0 | 12 | 2.8 s |
| rayon 1.12.0 | 7 | 2.9 s |
| miniserde 0.1.46 | 11 | 4.0 s |
| subsecond 0.7.10 | 20 | 4.9 s |
| toml 1.2.3 + serde derive | 16 | 5.0 s |
| zstd 0.14.5 (C via cc) | 4 (10) | 5.3 s |
| ron 0.12.3 + serde derive | 15 | 6.2 s |
| serde + serde_json (derive) | 14 | 7.2 s |
| wasmi 2.0.6 | 17 | 15.2 s |
| rhai 1.27.0 | 28 (30) | 16.9 s |
| bevy_ecs 0.20.1 | 80 (83) | 36.9 s |
| image 0.25.10 | 105 (108) | 40.5 s |
| wasmtime 51.0.1 | 167 (181) | 99.6 s |

  For context, B-0001 measured glam 5.0 s, ash 10.9 s, winit 26.0 s and wgpu 29.7 s.

- **P2, deterministic reduction and dispatch** (`detjobs`, 188 lines).
  - Workload: a 2²⁴-element f32 sum, with magnitudes 10⁻³…10³.
  - Sequential naive sum: −5.992393e5 in 20.0 ms.
  - Own pool with fixed 16 K-element chunks and an ordered pairwise tree: −5.992721e5 for every
    one of 1–4 threads × 10 runs (**1 bit pattern**). Times were 17.7 / 9.4 / 6.6 / 6.6 ms for
    1–4 threads.
  - rayon `par_iter().sum()`: **21 bit patterns** in 40 runs, 6.9 ms on 4 threads.
  - rayon `par_chunks` with the ordered tree: 1 pattern, identical to the own pool, 6.7 ms.
  - Dispatch of 64 empty tasks: own condvar pool 0.5 µs (1 thread) and 58–63 µs (4 threads);
    rayon 21–25 µs (1) and 46–54 µs (4); spinning pool 0.4 µs (1), 1.8 µs (2) and 5 361 µs (4,
    oversubscribed host).
- **P3, PNG encoder** (`minipng`, 108 lines, std only).
  - 1280×720 RGB with the Sub filter.
  - Stored deflate: 2.77 MB in 17 ms.
  - Fixed-Huffman greedy LZ77: 0.82 MB (0.295 of raw) in 20.6 ms on a render-like image; on white
    noise 1.055 of raw in 56 ms.
  - Verified by Python's zlib plus an independent unfilter: pixel-identical, and every chunk CRC
    checks.
- **P4, workspace layout.** See the table in §3.1 (`genws.py` + `wsbench.sh`; 3 repetitions;
  synthetic structs and closures, not engine code).
- **P5, navigation** (`bitnav`, std only).
  - World: 102.4 m × 102.4 m × 6.4 m of 10 cm cells, as one `u64` per column. It contains noise
    terrain, 6 000 rubble boxes and 30 two-storey buildings with doors, stairs and stair holes.
  - Agent: H = 1.8 m, step 0.4 m, radius 0.3 m (box erosion).

| Quantity | Result |
|---|---|
| Walk mask, bit-parallel vs scalar reference (256² columns) | 26.9–34.2 vs 546–760 ns/column; **0 mismatching columns** |
| Full build, 256 chunks of 64² columns | walk 14.6–21.5 ms, label 7.8–9.4 ms, borders 1.9–2.4 ms, intra-chunk BFS 122–141 ms (0.48–0.55 ms per chunk); 1.14 M nodes (1.09 per column); 2 542 HPA endpoints (≤ 21 per chunk) |
| Query, 200 random pairs | full A\* 21–26 ms (168 k pops); HPA\* 0.39–0.48 ms (365 pops, incl. two chunk BFS); reachability agreement 200/200; HPA/optimal cost mean 1.05, max 1.59 (no smoothing) |
| 50 blasts, r = 1.5–2.5 m | update mean 2.37 ms, median 2.38, max 4.39 (3.0 dirty chunks; neighbours rebuilt only if their endpoint list changed). Without that check: mean 7.9 ms. |
| Incremental vs from scratch | walk masks and abstract graph **identical** |

### 4.2 Scripting options

| Option | Crates / clean | Determinism | Sandbox | Speed | Agent authoring |
|---|---|---|---|---|---|
| Native Rust in a `game` crate | 0 | Same as engine | None | 1× | Excellent |
| wasmi 2.0 (interpreter) | 17 / 15.2 s [MEASURED] | "Deterministic execution" and fuel metering are listed features [SNIPPET]. NaN bit patterns follow host float ops: check them. | Full; no WASI unless granted | Interpreter. A register-machine engine replaced the v0.31 stack machine; the benchmarks README [READ] and changelog [SNIPPET] report large speedups but give no absolute figures. Absolute vs native **not measured** (B-ARCH-6). | Agents write Rust and compile to wasm32 |
| wasmtime (Cranelift JIT) | 167 / 99.6 s [MEASURED] | `cranelift_nan_canonicalization`, `relaxed_simd_deterministic`, fuel instead of epochs [SNIPPET] | Full | Near-native JIT [RECALLED] | Same |
| Rhai | 28 / 16.9 s [MEASURED] | Dynamic typing; f64 | Good | Tree-walking, slow [RECALLED] | A new language |
| Custom bytecode VM | 0 | Designable (NaN canonicalization, fixed point) | Full | Unknown; equal effort could beat wasmi on domain ops | Needs a compiler and a spec agents have never seen |

**Choice.**

- Gameplay that ships with a game is Rust.
- Sandboxed mods and agent-authored behaviours run on wasmi, behind a `ScriptHost` trait and the
  cargo feature `scripting`.
- Data-level rules (abilities, AI utility curves, generator parameters) are JSON evaluated by
  small interpreters.

### 4.3 Character animation options (per character: 1.8 m human at 2.5 cm)

[ESTIMATE] Basis:

- Volume ≈ 0.07 m³ ÷ (0.025 m)³ ≈ **4 480 solid voxels**.
- Surface ≈ 1.9 m² ÷ (0.025 m)² ≈ **3 040 surface voxels**.
- At 1080p and a 60° vertical FOV, one pixel spans 2·d·tan 30°/1080. That is 2.5 cm at
  d ≈ 23 m, so beyond ~23 m a character voxel is sub-pixel.

| Option | Per-frame CPU/GPU work | Memory | Quality | Destruction | Verdict |
|---|---|---|---|---|---|
| Rigid parts (reference) | 1 transform/part | ~4.5 KB (1 B/voxel) | Cracks and interpenetration at joints | Re-mesh | Baseline |
| **Bone fragments + joint seam splat** | ~20 bone instances; ~10–15% of surface voxels (300–450) re-splatted near joints | Local SBTs, ≈ report 01 sizes | Seams closed; rigid within bones | Same `EditOp`s as fragments | **Default** |
| Full forward revoxelization (LBS of every rest voxel) | ~4.5 k voxel transforms + splats/char; 100 chars ≈ 0.45 M/frame | Posed grid per char | Holes under stretch, unless supersampled ×2–4 | Rest model editable | Fallback for creatures |
| Tet-cage inverse mapping (Luton & Tricard style) | Rasterize the tets; interval-shade by marching the rest volume | Cage ~10² tets | Smooth skinning | Rest model editable | HIGH-tier option (B-ANIM-1) |
| Per-ray inverse LBS | Iterative inverse per sample | — | Exact | Yes | Too expensive; non-unique inverse [RECALLED] |

### 4.4 CPU budget allocation (core-ms per 60 Hz frame)

[ESTIMATE] Physics figures are report 03's. Audio is report 09's percentage of one core × 16.7 ms
(render budget + propagation); synthesis is budgeted separately. The rest are proposals here.

| Subsystem | LOW (4–6 cores) | MID (6–8) | HIGH (16+) |
|---|---|---|---|
| Main thread: input, tick orchestration, render submission | ≤ 4 (wall) | ≤ 4 | ≤ 4 |
| Physics, structural, fields (03) | 8 | 16 | 40 |
| Audio render + propagation (09) | 3.2 + 1.8 | 8.0 + 4.6 | 14.2 + 9.9 |
| Navigation (repairs + queries) | 1 | 2 | 4 |
| Animation (poses, seam splat on CPU if no GPU path) | 0.5 | 1 | 2 |
| Gameplay + scripts | 1 | 2 | 4 |
| Streaming, decompression, worldgen (report 05): target | 8 | 16 | 32 |
| Inspection/protocol (dev only) | ≤ 0.5 | ≤ 0.5 | ≤ 0.5 |
| **Sum (excl. main)** | **≈ 24** of ~50 available | **≈ 50** of ~100 | **≈ 107** of ~200 |

"Available" means cores × 16.7 ms × 0.75, with 4 / 8 / 16 cores for LOW / MID / HIGH. The
remaining 25% is held back for OS and driver threads.

**The streaming row is the largest unresolved budget.** Report 05 measured that a MID-quality
sprint at 8 m/s needs ≈ 4.3–4.6 cores of generation with its unoptimised prototype generator. That
is ≈ 72–77 core-ms per frame [READ, report 05 §1]. The targets above assume report 05's cache,
velocity prefetch, speed-adaptive LOD0 radius and idle-core pre-generation close that gap. If they
do not, generation must run below tick priority and lower its quality before any tick is
dropped.

---

## 5. Novel combinations and original ideas

- **N1. Bit-parallel column navigation on the engine's own LOD-2 occupancy.** [novel combination;
  MEASURED]
  - Report 01 stores one `u64` per 4³ block, so a 10 cm occupancy bit is just `word != 0`. Nav
    needs no voxelization step.
  - The clearance test (H cells free above a solid cell) is `runs(!col, H)` with ⌈log₂H⌉ shift-ANDs
    on a `u128`. Radius erosion is a separable AND over neighbour columns. Step connectivity is an
    AND with a ±S bit window.
  - Result: 20× faster than the scalar reference and bit-identical, with incremental HPA\* repair
    at 2.4 ms per blast.
  - Risks:
    - multi-word columns (> 6.4 m) need a carry between words;
    - box erosion is conservative at corners;
    - jump, climb and drop links are not yet designed.
- **N2. Fixed-latency async jobs.** [design idea; risk: stalls]
  - A long job is launched at tick *t* with a due tick *t + k*, where *k* is set per job class: nav
    6 ticks, structural L2 per report 03, audio n/a.
  - The tick function applies the result exactly at *t + k*. If the job has not finished, the tick
    *waits*. Determinism is preserved, and the budget system must make waits rare.
  - Lockstep games schedule commands at *t + N* [RECALLED]. Applying that to internal compute jobs
    is the new step.
- **N3. Agent sessions are replays.** [novel for AI tooling]
  - Every mutating VXP call is converted into a `Command` stamped with the tick it applies at, and
    is recorded.
  - An agent's exploratory session can be replayed bit-exactly, attached to a bug report, bisected
    across commits, or turned into a regression test with no extra work.
- **N4. Counterfactual hot restart.** [novel combination]
  - Snapshot at tick *t−N*. Rebuild. Restore. Replay the recorded inputs of the last N seconds
    under the new code. Diff per-subsystem state hashes and chosen trajectories against the old
    run.
  - The agent sees *what its code change did* to identical inputs. This is Braid-style rewind
    [RECALLED] used for engineering.
  - Risk: snapshot format versioning when the code change alters state layout. Fall back to
    re-running from the start of the replay.
- **N5. Hash lanes for desync bisection.** [design idea]
  - The state hash is a vector: one 64-bit lane per subsystem and one per 64³ chunk group. Lanes
    are updated incrementally from `EditReport` dirty lists (report 01).
  - A divergence is located in O(log chunks) protocol queries. Factorio's full-state CRC is too
    slow to run routinely [SNIPPET]. Incremental lanes are not.
- **N6. One free-space component graph for nav, flight, audio and AI hearing.** [novel
  combination]
  - Report 09's air graph labels the 6-connected air components per 0.8 m cell. N1 labels the
    walkable components per 6.4 m chunk.
  - Both are connected-component labelling over the same LOD-2 masks, invalidated by the same
    dirty-brick events. They share one `vx_space` crate.
  - Flight nav uses the SBT's own hierarchy as the SVO (Brewer's 64-bit leaves = our 4³ words).
  - Deterministic NPC hearing (report 09's determinism boundary) runs a Dijkstra on the same
    graph, on the sim thread.
- **N7. Characters as bone fragments with a joint-seam splat.** [original; medium risk]
  - Characters reuse the fragment pipeline end to end: render, collide, carve, bake to rubble on
    death.
  - Only seam voxels are forward-skinned each frame. Cost scales with joint surface, not with body
    volume.
- **N8. Generator programs with interval culling and structural validation in the loop.**
  [novel combination]
  - Agents write JSON SDF/grammar programs. The evaluator bounds each brick with interval
    arithmetic: full, empty or mixed. That is the reference's `insideAir`/`insideSolid`,
    generalized.
  - Generated buildings are checked by report 03's L1 max-flow test *before* placement.
    Unsupported designs are rejected with a machine-readable reason. Agents iterate on that
    feedback.
- **N9. Audio regression from replays.** Report 10 already specifies a deterministic offline
  harness that writes WAV stems and checks them with objective metrics. This report only adds the
  coupling:
  - any recorded replay, including an agent session (N3), can be fed to that harness through
    `audio.render_wav`;
  - every demolition bug report therefore doubles as an audio regression case.

  A human listening pass is still required (rule 9).
- **N10. Sound proxies from exact fragment moments** (an interface note, not new here). Report 08
  already selects modal banks per (shape class, material), matching principal inertias "in the
  spirit of Zheng & James' ellipsoid proxies" [READ, report 08 §4].
  - The architecture contribution is the data path: report 03's exact integer moments go into the
    `FractureEvent`, so the key needs no voxel scan.
  - The cost per event is one 3×3 symmetric eigensolve [ESTIMATE: < 1 µs].
- **N11. Perf contracts.** Every subsystem declares per-tier budgets in its manifest (§4.4).
  Scenario runs report p50, p99 and max against them via VXP. CI gates CPU instruction counts on
  this VM and wall time only on real-GPU runners. Budget misses are counted as failures even
  when the averages look fine.

---

## 6. Recommended design

### 6.1 Workspace layout (flat `crates/`, virtual manifest)

```
L0 foundation (no deps except glam):
  vx_core      math re-exports, fixed-point, dmath (deterministic sin/cos/atan2/exp/log),
               counter-based RNG, hashing, generational handles, pools/arenas, bitsets, Morton
  vx_json      JSON value, lenient parser (comments, trailing commas), canonical writer
  vx_reflect   macro_rules! record/enum definitions -> defaults, JSON io, JSON Schema, field paths
  vx_trace     spans, counters, histograms -> Chrome-trace JSON and VXP
  vx_png       PNG encoder (P3), WAV writer, PPM/EXR-lite dumps
L1 data:
  vx_jobs      deterministic pool + tick task graph + fixed-latency jobs (§6.3)
  vx_world     SBT storage, EditOp/EditReport, ledgers (report 01)
  vx_io        region files, delta journal, snapshot container, compression
  vx_gen       SDF/grammar/L-system/WFC program evaluator (§6.8)
  vx_material  material table (render + physics + acoustic properties), hot-reloadable
L2 simulation (no render/audio deps):
  vx_space     free-space labelling shared by nav, flight and the audio air graph (N6)
  vx_phys      BCG, structural, rigid bodies, fields (report 03)
  vx_nav       walk masks, HPA*, flow fields, steering (§6.7)
  vx_anim      skeletons, clips, IK, bone-fragment poses (§6.9)
  vx_entity    typed entity tables (§6.2)
  vx_script    ScriptHost trait; wasmi backend behind feature "scripting"
  vx_sim       tick function, Command/Input, replay, snapshots, state-hash lanes
L2 presentation (reads sim snapshots only):
  vx_gpu       wgpu device, WGSL preprocessor, shader hot reload
  vx_render    reports 02/04
  vx_audio     synthesis + propagation (09) + mixer + output backend
L3 tooling:
  vx_ctl       VXP server: method registry, schema, stdio/TCP transports (§6.5)
  vx_test      golden images (FLIP port), replay verification, scenario runner, perf contracts
  vx_bench     benchmark harness writing docs/benchmarks records
  vx_platform  window/input (winit adapter now; native backends later)
L4 apps:
  vxe          the engine runner: --headless, --vxp stdio|tcp:PORT, --replay FILE
  vxctl        CLI client: one-shot VXP calls, scripts of calls (JSONL), pretty output
  vx_mcp       optional MCP shim mapping tools/resources to VXP methods
  game_*       game crates (Rust gameplay + data)
```

Rules:

1. **Dependency direction.** L(n) may depend only on L(<n). Simulation crates never depend on
   presentation crates.
2. **Keep L0 small and stable.** An edit in L0 rebuilds every dependent crate. On synthetic code
   the whole 12-crate cascade took ≈ 1 s, against ≈ 0.5 s for a leaf edit [MEASURED].
3. **No proc-macro crates** in L0–L2.
4. **Profiles:**
   - `[profile.dev] opt-level = 1, debug = "line-tables-only", incremental = true`;
   - `[profile.dev.package."*"] opt-level = 3`;
   - `[profile.release] lto = "thin", codegen-units = 1, panic = "abort"`;
   - plus a `profiling` profile, which is release with debug line tables.
5. **Gates.** `cargo check --workspace` must stay under the A1 budget, measured in CI by
   B-ARCH-3.

### 6.2 Entity store

```rust
#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct EntityId { index: u32, generation: u32 }        // never reused within a session's replay

pub struct Table<T> {                    // one per entity kind; SoA via T = struct of arrays where hot
    ids: Vec<EntityId>,                  // dense, deterministic order (spawn order; swap-remove)
    rows: Vec<T>,
    slot: Vec<u32>,                      // EntityId.index -> dense row (u32::MAX = none)
}
pub struct SideTable<C> { /* sparse set keyed by EntityId; iterated in dense order */ }

vx_reflect::record! {
    /// A walking agent. Units: SI.
    pub struct Character {
        pub pose: Iso3 = Iso3::IDENTITY,
        pub vel: Vec3 = Vec3::ZERO,
        pub skeleton: SkeletonId = SkeletonId::NONE,
        pub nav_class: NavClass = NavClass::Human,
        pub brain: ScriptRef = ScriptRef::NONE,
    }
}
```

**Lifecycle.** Spawns and despawns are commands applied at fixed points of the tick. IDs are
allocated from a deterministic free list (lowest index first). Every table exposes
`hash_into(&mut Lane)`, `to_json`, `apply_json_patch` and `schema()` through `vx_reflect`.

### 6.3 Tick pipeline and job system

```rust
pub struct TickInput { pub tick: u64, pub cmds: Vec<Command> }   // cmds sorted by (source, seq)
pub enum Command {
    Player { slot: u8, input: PlayerInput },          // buttons u32, axes i16x4, look i16x2
    Edit(EditOp),                                     // report 01
    Spawn { kind: KindId, init: Json }, Despawn(EntityId),
    SetConfig { path: String, value: Json },          // data hot reload, agent tweaks
    ScriptMsg { target: EntityId, bytes: Vec<u8> },
    Agent { method: String, params: Json },           // VXP mutations (N3)
}
pub trait Phase {                                     // static graph, built once
    fn name(&self) -> &'static str;
    fn deps(&self, d: &mut Deps);                     // reads/writes resource ids -> topo order
    fn run(&mut self, cx: &mut TickCx);               // uses jobs.for_each_ordered(...)
    fn hash(&self, lanes: &mut HashLanes);            // N5
    fn stats(&self, w: &mut JsonWriter);
}
impl Jobs {
    /// Static decomposition: items are in key order; dynamic scheduling; results in item order.
    pub fn for_each_ordered<I: Sync, R: Send>(&self, items: &[I], f: impl Fn(&I) -> R + Sync) -> Vec<R>;
    /// N2: result becomes visible exactly at `due`; the tick blocks if not done.
    pub fn launch_fixed<R: Send + 'static>(&self, due: u64, f: impl FnOnce() -> R + Send + 'static) -> Due<R>;
}
```

**Tick order** (60 Hz):

1. Inputs.
2. Scripts and gameplay.
3. Edits, via report 01.
4. Physics steps 2–8 of report 03.
5. Nav repairs: launched with `due = t + 6` (100 ms).
6. Animation poses and the seam splat list.
7. Audio events emitted.
8. Hash lanes updated.
9. Snapshot published to the presentation side (triple buffer).

**Threads:**

- one main/sim thread;
- `W = available_cores − 2` workers, which spin up to ~30 µs in a tick burst and then park;
- one background low-priority queue for streaming, L3 and GI cache work;
- one audio real-time thread, owned by `vx_audio`.

**RNG.** `rng(seed, tick, stream, index) = hash64(...)`. It has no sequential state, so any thread
computing item *i* gets the same numbers.

### 6.4 Data, reflection and schemas

- `vx_reflect::record!` and `enum!` generate the following from one declaration:
  - the struct, with defaults;
  - JSON read/write, strict on unknown fields unless `#[open]`;
  - a JSON Schema 2020-12 fragment, with doc comments as `description` and units in a
    `x-unit` field;
  - field-path access (`"character/17.vel.x"`).
- Binary snapshot encoding is explicit and versioned: field order is declaration order, integers
  are little-endian, and floats are stored as raw bits.
- Config files are JSON. Agents emit JSON most reliably. JSON Schema validation is standard, and
  JSON is already the tool-output format (AGENTS §5). The lenient reader accepts `//` comments and
  trailing commas, and the canonical writer keeps diffs stable.

### 6.5 VXP control protocol

**Framing.** One JSON-RPC 2.0 object per line on stdin/stdout. Logs go to stderr. A socket
transport with the same framing is available. Requests are served between ticks, against the last
completed tick's state. Notifications cover subscribed streams.

| Namespace | Methods (selection) | Notes |
|---|---|---|
| `rpc` | `discover`, `schema(type?)` | OpenRPC-style listing; JSON Schema per type |
| `engine` | `info` (build id, git hash, features, tier, GPU adapter), `caps`, `quit` | — |
| `sim` | `pause`, `resume`, `step{ticks}`, `run_until{predicate, max_ticks}`, `hash{lanes?}`, `tick` | Predicates are a tiny JSON expression language over field paths |
| `world` | `summary{aabb}`, `voxels{aabb, lod, format:"dense_u16"\|"sbt"}` → file, `raycast`, `edit{op}`, `ledger`, `stats` | Edits become `Command::Edit` at `tick+1` |
| `entity` | `list{kind, filter}`, `get{id, fields}`, `patch{id, json}`, `spawn`, `despawn`, `watch{id, fields}` | Patches become commands |
| `render` | `capture{camera, size, view: "final"\|"normals"\|"steps"\|"gi"\|"albedo"}` → PNG path, `pathtrace_ref{spp}` | Offscreen; works on lavapipe |
| `perf` | `frame_stats`, `budgets`, `trace{ticks}` → Chrome-trace JSON, `counters` | Report 02 `FrameStats`; perf contracts (N11) |
| `replay` | `record{start\|stop}`, `load`, `seek{tick}`, `verify` (re-run and compare lanes) | N3/N5 |
| `snapshot` | `save`, `load`, `diff{a,b}` | Basis of hot restart (N4) |
| `config` | `get{path}`, `set{path,value}`, `reload`, `diff` | Schema-validated |
| `gen` | `validate{program}`, `preview{program, view}` → PNG + stats, `place{program, at}` | N8 |
| `nav` | `path{from,to,class}`, `stats`, `debug_capture` | — |
| `audio` | `render_wav{replay, from, to}`, `metrics{wav}` | N9; offline, deterministic |
| `test` | `golden{scene, ref}` → FLIP stats + diff PNG | — |

**Error codes.** JSON-RPC standard codes, plus engine codes in −32000…−32099 (for example
`TICK_IN_PAST`, `SCHEMA_VIOLATION`, `BUDGET_EXCEEDED`). Every error carries a `data.path`.

**Release builds.** VXP is compiled out unless the game opts in, for modding or dedicated-server
admin (A8).

**Latency estimates** [ESTIMATE]:

- A `world.voxels` call for a 1.6 m chunk is 512 bricks × 64 B of masks = 32 KB of geometry,
  plus payload: under a millisecond to write.
- `render.capture` at 1280×720 costs readback + 21 ms encode [MEASURED encode].

### 6.6 Testing and CI

- **Unit tests and reference-equality tests** (rule 3).
- **Replay corpus.** Each replay stores input streams with per-tick lanes and is verified at 1, 2
  and 4 threads, in debug and release. Agents add a replay for every fixed bug.
- **Golden scenes on lavapipe, correctness only:**
  - FLIP mean ≤ τ₁ and p99 ≤ τ₂, calibrated by B-ARCH-9 with injected defects;
  - plus exact-match tests for integer outputs such as voxel IDs from the visibility buffer.
- **Perf contracts** (N11):
  - instruction counts via callgrind for CPU scenarios on this VM, with a ±1% gate;
  - real-GPU wall-time runs on dedicated hardware, recorded with machine, commit and date.
- **Audio objective tests** (N9).

### 6.7 Navigation

```rust
pub struct NavClass { pub height: u8, pub step: u8, pub radius: u8, pub cell_lod: u8 } // cells at LOD cell_lod
pub struct NavChunk {                      // 64x64 columns x 64 cells (6.4 m at 10 cm), a *cache*
    walk: [u64; 4096],                     // recomputed from world occupancy on demand (~0.06-0.1 ms)
    off: [u16; 4096], nodes: Vec<u32>,     // rank-indexed nodes: id = off[col] + popcnt(walk & below(z))
    endpoints: Vec<EndpointRef>, dist: Vec<u32>, // HPA* intra-chunk matrix
}
```

**Memory.**

- A 6.4 m-tall layer of walk masks costs 8 B per 10 cm column. A 256 m × 256 m active window is
  6.55 M columns, ≈ 52 MB per layer [ESTIMATE].
- Walk masks are therefore an evictable cache, rebuilt at ~30–60 ns per column [MEASURED]. Only
  the abstract graph persists, at ≈ 400 B per chunk, ≈ 10 MB/km² [ESTIMATE from 2 542 endpoints
  per 1.05·10⁴ m²].

**Queries.**

1. HPA\* on the abstract graph.
2. A corridor-restricted fine A\* (not yet measured).
3. String-pulling.
4. Crowds use flow-field tiles per (goal, chunk), computed lazily. Local avoidance is ORCA-style
   [RECALLED].

**Repair.**

- `EditReport.dirty` plus report 03's settle events feed the repair. Repairs run as fixed-latency
  jobs (N2) with `due = t + 6`.
- Per-tick quota: LOW 1 core-ms. Measured cost is 2.4 ms per blast single-threaded, so the
  parallelisable part spreads over ≤ 3 dirty chunks.

**Agent classes.** Each class costs one extra walk-mask pass, ≈ 30 ns per column.

**Flying agents.** A\* over the SBT's empty-space hierarchy.

### 6.8 Procedural programs

```json
{ "gen": "sdf/1", "seed": 7, "units": "m",
  "nodes": [
    { "id": "shell", "op": "box", "size": [8, 6, 8], "mat": "brick" },
    { "id": "void",  "op": "box", "size": [7.6, 5.8, 7.6], "at": [0, 0.1, 0] },
    { "id": "room",  "op": "sub", "a": "shell", "b": "void" },
    { "id": "door",  "op": "box", "size": [1.0, 2.1, 0.6], "at": [0, -1.9, -4] },
    { "id": "house", "op": "sub", "a": "room", "b": "door" },
    { "id": "rough", "op": "displace", "a": "house", "noise": { "type": "fbm", "amp": 0.01, "freq": 8 } } ],
  "root": "rough", "checks": ["structural_l1", "max_voxels:5e6"] }
```

**Op families:**

- primitives and smooth booleans;
- domain operations: repeat, mirror, twist;
- material rules: by depth, by normal, by noise;
- `grammar` (CGA-like split rules emitting SDF nodes);
- `lsystem` (turtle → capsule chains);
- `wfc` (tile adjacency over voxel modules).

**Evaluation.**

- Programs compile to a linear SSA bytecode.
- Each 8³ brick is first evaluated in interval arithmetic: Empty, Full(mat) or Mixed. Only Mixed
  bricks are evaluated per voxel.
- Output is SBT bricks via `EditOp::Fill` batches (report 01).
- Seeds use the counter RNG. Programs are content-hashed and cached.

### 6.9 Characters

1. **Rest model.** A voxel model, either a `gen` program or a `.vxm` file. Bones get voxels by
   nearest-bone-segment assignment, plus painted overrides in data.
2. **Bone fragments.**
   - Each bone's voxels form a local SBT, rendered as dynamic bodies (report 02: rasterized
     oriented box, then ray-march inside).
   - They double as hit volumes.
   - Damage applies `EditOp::Carve` to bone SBTs.
3. **Seams.** Voxels within *d* = 2 voxels of a joint plane are LBS-skinned and splatted into a
   small per-joint "seam SBT" each frame, on the GPU where available.
4. **Pose sources:**
   - procedural gait and IK;
   - data clips (JSON keyframes, or compact binary);
   - ragdoll, with bones as rigid bodies joined by report 03's constraints.

   On death the bones become ordinary fragments.

### 6.10 Audio pipeline (engine side)

1. `vx_phys` emits `ContactEvent`, `FractureEvent`, `SplashEvent` and `CombustionEvent`, each with
   an impulse, materials and the fragment inertia ellipsoid.
2. `vx_audio::synth` (report 08) turns these into voices, choosing banks by shape class and
   material (N10).
3. Report 09's propagation spatializes them.
4. The mixer applies f32 headroom and a limiter (rule 9).
5. Output: an OS backend, or offline WAV for VXP.

The audio code holds no simulation state. Sound sources are not part of the simulation state
hashed into the lanes (N5).

### 6.11 Genre flexibility

The engine fixes world, simulation, render, audio and nav. A genre is a game crate plus data:

- **FPS:** controller + hitscan (`world.raycast`);
- **RPG:** like the reference;
- **RTS or colony:** flow fields, many agents, top-down camera;
- **survival or building:** additive `EditOp::Fill` with structural checks;
- **vehicles:** fragment rigid bodies with constraints.

Networking:

- **Lockstep** for ≤ 8 players in RTS or co-op. It needs cross-platform determinism, so `dmath`
  is used everywhere and there is no `f32::sin`.
- **Server authority** with deterministic destruction commands plus state sync for bodies
  (Teardown's hybrid [SNIPPET]) for action games.

---

## 7. Proposed benchmark experiments

| ID | Question | Method | Runnable here |
|---|---|---|---|
| B-ARCH-1 | True compile cost of each candidate dependency | Rerun P1 on an idle machine, 5 samples, debug + release, feature-trimmed variants (wgpu vulkan-only, winit x11-only) | cpu |
| B-ARCH-2 | Crate granularity vs incremental time on *real* engine code | Port P4: 1 vs 6 vs 25 crates of the real tree; leaf, core-body and core-signature edits; record median of 5 | cpu |
| B-ARCH-3 | Best dev profile | Matrix of opt-level {0, 1, 2} × debug {full, line-tables, none} × dylib {on, off}: rebuild time and test-suite runtime | cpu |
| B-ARCH-4 | Job-system dispatch and determinism | P2 on an idle machine: spin budget 0/10/30/100 µs; phases per tick vs overhead; determinism matrix 1–4 threads, debug/release, AVX2 vs AVX-512 builds | cpu (relative) |
| B-ARCH-5 | Entity store vs hecs vs bevy_ecs | 10³–10⁵ entities: spawn/despawn churn, 3-component iteration, deterministic order, hash cost, compile cost | cpu |
| B-ARCH-6 | Scripting cost | wasmi vs native vs a 300-line register VM on AI-tick, ability-eval and pathing-callback kernels; host-call overhead; NaN-payload determinism | cpu |
| B-ARCH-7 | Hot-restart latency | Snapshot size and time at 10/100/1000 edited chunks; exec + restore; total edit→running time for a leaf change; target ≤ 3 s | cpu |
| B-ARCH-8 | VXP throughput | Queries/s, p99 latency between ticks, MB/s of voxel dumps, capture latency at 720p/1080p | cpu; capture on lavapipe (correctness) |
| B-ARCH-9 | Golden-image stability and thresholds | Render 20 scenes on lavapipe 10× and with 1/4 threads; inject defects (missing shadow, 1-voxel hole, tone shift); choose FLIP thresholds with 0 false positives and ≥ 95% defect detection | lavapipe-correctness-only |
| B-ARCH-10 | Replay and hash cost | Bytes/s of recorded input; lane-update cost per tick under B-FRAME-1 demolition; full-hash "heavy mode" cost | cpu |
| B-ARCH-11 | Perf-gate noise | Same scenario ×20: instruction counts vs wall time variance on this VM | cpu |
| B-NAV-1 | N1 at engine scale | P5 on engine worldgen output from SBT LOD-2; multi-word columns; 3 agent classes; corridor refinement and smoothing; p99 repair during B-FRAME-1 | cpu |
| B-NAV-2 | Crowds | Flow-field tiles for 10³–10⁴ agents across a destroyed district; ms per goal per tile | cpu |
| B-ANIM-1 | Character render cost | 100 characters: bone fragments + seams vs full revoxelization vs tet-cage interval shading; GPU ms at 1080p/1440p | needs-real-gpu (correctness on lavapipe) |
| B-ANIM-2 | Seam and revoxelization CPU/GPU cost | Voxels splatted per character per frame; hole rate under extreme poses against a supersampled reference | cpu + lavapipe-correctness-only |
| B-GEN-1 | Generator throughput | Bricks/s with and without interval culling on 10 programs (house, castle, tree, cave); equality against brute force | cpu |
| B-AUD-ARCH-1 | Offline audio determinism | Render a demolition replay to WAV twice and at 1/4 threads; byte-identical; rule-9 metrics | cpu |

---

## 8. Risks and open questions

**R1. Hot restart may be too slow.** If engine-wide rebuilds plus restore exceed ~5 s, agents
lose iteration speed. Mitigations:

1. keep gameplay in leaf crates;
2. memory-map snapshots;
3. ship the optional dylib tier for the `game` crate only, guarded by a layout hash.

B-ARCH-7 decides.

**R2. Fixed-latency jobs can stall the tick** if a budget is underestimated. Mitigations:

1. per-class latency tuned by B-FRAME-1;
2. stalls counted as budget misses;
3. jobs designed to be preemptible in iteration quotas (report 03 already uses quotas).

**R3. Determinism scope.**

- Same-binary, same-platform determinism is achievable.
- Cross-platform (x86 against ARM) needs `dmath` everywhere and NaN canonicalization in scripts.
  Is wasmi's NaN behaviour host-dependent? Open; B-ARCH-6 tests it.
- The GPU is never authoritative (report 03).

**R4. wasmi performance is unmeasured** against native for our kernels. If it is more than 20×
slower, scripts stay limited to low-frequency behaviour, or a custom VM is justified.

**R5. Navigation coverage is incomplete.**

- Box erosion is conservative.
- Jump, climb and drop links, ladders, doors and moving platforms (fragments!) are undesigned.
- HPA\* paths before smoothing were up to 1.59× optimal in the prototype.
- Paths over *moving* rubble need dynamic obstacle layers.

**R6. Bone-fragment characters may look rigid** for organic creatures. The tet-cage path exists
as a fallback. Whether seam splatting leaves visible holes under extreme poses is open
(B-ANIM-2).

**R7. lavapipe golden images** may not be bit-stable across Mesa versions, so Mesa must be pinned
in CI. Real GPUs differ by vendor. FLIP tolerances must be calibrated per pass (B-ARCH-9).

**R8. A JSON-only data layer** can be verbose for large voxel assets. Those use binary `.vxm` and
SBT files with JSON manifests. Agents edit generators, not voxels.

**R9. The winit dependency** (83 crates) clashes with the minimal-deps goal. It is acceptable
behind `vx_platform`, since headless runs never link it. A native Win32/X11 backend is small.
Wayland (xdg-shell, xkbcommon) is the expensive part [RECALLED]. Revisit after phase 2.

**R10. Measurement validity.** Every number in §4.1 came from a shared, loaded VM. The relative
conclusions (split > mono, bit-parallel > scalar, ordered > adaptive reduce) are large-margin.
Absolute values must be re-measured before ADRs cite them.

**Open questions for other domains:**

- report 05: whether generation fits the streaming row of §4.4 (see the note there);
- reports 08 and 10: the `FractureEvent` and `ContactEvent` field list, and how the offline audio
  harness takes a replay and a time window;

- report 01: an API for LOD-2 masks per chunk (N1 needs `word != 0` per 4³ block, without
  decoding payloads);
- report 03: the settle-event schema and the format of fragment inertia data;
- report 09: sharing `vx_space` labelling;
- report 02: whether the bone-fragment instance count (≈ 2 000 for 100 characters) fits its
  dynamic-body path.

---

## 9. References

Read = full text or the cited code or section was read in this session. Snippet = only a search
snippet or abstract. Recalled = memory.

1. AGENTS.md and reports 01, 02, 03, 04, 09 of this repository (interfaces, budgets) — READ. Reports 05, 08 and 10 — READ (summaries and the cited sections only).
2. Reference engine, github.com/yoshie3000/voxel-engine (`README.md`, `docs/ARCHITECTURE.md`, `src/app/Options.h`) — READ (local read-only clone).
3. Rust 1.90 LLD default: https://blog.rust-lang.org/2025/09/01/rust-lld-on-1.90.0-stable — SNIPPET.
4. Rust project goal, cg_clif performance 2026: https://rust-lang.github.io/rust-project-goals/2026/improve-cg_clif-performance.html — SNIPPET.
5. Parallel front end: https://blog.rust-lang.org/2023/11/09/parallel-rustc/ ; https://neosmart.net/blog/benchmarking-rust-compilation-speedups-and-slowdowns-from-sccache-and-zthreads/ — SNIPPET.
6. Bevy setup (dynamic linking, cranelift): https://bevy.org/learn/quick-start/getting-started/setup/ — SNIPPET.
7. matklad, Large Rust Workspaces: https://matklad.github.io/2021/08/22/large-rust-workspaces.html — SNIPPET.
8. Subsecond source and docs: https://raw.githubusercontent.com/DioxusLabs/dioxus/main/packages/subsecond/subsecond/src/lib.rs — READ.
9. hot-lib-reloader: https://docs.rs/crate/hot-lib-reloader/latest — SNIPPET.
10. Bevy Remote Protocol: https://raw.githubusercontent.com/bevyengine/bevy/main/crates/bevy_remote/src/lib.rs — READ.
11. Model Context Protocol spec: https://modelcontextprotocol.io/specification/2025-11-25/basic — SNIPPET.
12. Box2D determinism: https://box2d.org/posts/2024/08/determinism/ — SNIPPET (host blocked).
13. Factorio desyncs: https://wiki.factorio.com/Desynchronization ; https://factorio.com/blog/post/fff-47 — SNIPPET.
14. Pollard, Cross-Platform Determinism in *Realms of Ruin*, GDC 2024: https://media.gdcvault.com/gdc2024/Slides/GDC+slide+presentations/Pollard_Bradley_CrossPlatformDeterminism+2024-03-26+09.34.19.pdf — SNIPPET.
15. Ford, Overwatch Gameplay Architecture and Netcode, GDC 2017: https://gdcvault.com/play/1024001 — SNIPPET.
16. Teardown multiplayer: https://80.lv/articles/teardown-developer-breaks-down-multiplayer-and-voxel-destruction-tech ; https://blog.voxagon.se/2026/03/13/teardown-multiplayer.html — SNIPPET.
17. Gyrling, Parallelizing the Naughty Dog Engine Using Fibers, GDC 2015: https://gdcvault.com/play/1022187/Parallelizing-the-Naughty-Dog-Engine ; FiberTaskingLib https://github.com/RichieSams/FiberTaskingLib — SNIPPET.
18. Fiedler, Fix Your Timestep: https://gafferongames.com/post/fix_your_timestep/ — SNIPPET.
19. rayon reduction non-determinism and fixed-block fix: https://docs.rs/crate/rustyml/0.14.0/source/guide/en/src/Chapter-06/6.3._Parallel_Reductions.md ; NVIDIA CCCL determinism https://developer.nvidia.com/blog/controlling-floating-point-determinism-in-nvidia-cccl/ — SNIPPET.
20. glam determinism (fast-math note): https://docs.rs/crate/glam/latest — SNIPPET.
21. Wasmtime deterministic execution: https://docs.wasmtime.dev/examples-deterministic-wasm-execution.html — SNIPPET.
22. wasmi README/changelog: https://docs.rs/crate/wasmi/latest/source/README.md ; benchmarks suite https://github.com/wasmi-labs/wasmi-benchmarks — README READ (no numbers), others SNIPPET.
23. Andersson et al., ꟻLIP: https://research.nvidia.com/publication/flip — SNIPPET.
24. Instruction-count benchmarking: https://internals.rust-lang.org/t/what-is-perf-rust-lang-org-measuring-and-why-is-instructions-u-the-default/9815 ; https://github.com/asayers/cbdr/blob/bbf74fb482c3ea36adcbe51c39f3681522cc3624/instruction_count.md — SNIPPET.
25. CSGNet, arXiv 1712.08290: https://arxiv.org/abs/1712.08290 — READ (abstract).
26. ShapeAssembly, arXiv 2009.08026: https://arxiv.org/abs/2009.08026 — READ (abstract).
27. Infinigen, arXiv 2306.09310: https://arxiv.org/abs/2306.09310 — READ (abstract).
28. SceneCraft, arXiv 2403.01248: https://arxiv.org/abs/2403.01248 — READ (abstract).
29. 3D-GPT, arXiv 2310.12945: https://arxiv.org/abs/2310.12945 — READ (abstract).
30. Karth & Smith, WaveFunctionCollapse is Constraint Solving in the Wild, FDG 2017: https://escholarship.org/uc/item/1f29235t ; https://github.com/mxgmn/WaveFunctionCollapse — SNIPPET.
31. Müller et al., Procedural Modeling of Buildings, SIGGRAPH 2006: https://doi.org/10.1145/1141911.1141931 — RECALLED.
32. Prusinkiewicz & Lindenmayer, The Algorithmic Beauty of Plants: http://algorithmicbotany.org/papers/#abop — RECALLED.
33. Espe et al., Efficient Animation of Sparse Voxel Octrees for Real-Time Ray Tracing, arXiv 1911.06001: https://arxiv.org/abs/1911.06001 — READ (abstract).
34. Luton & Tricard, Real-time Rendering of Animated Meshless Representation, HPG 2025: https://diglib.eg.org/handle/10.2312/hpg20251172 — SNIPPET.
35. AMD, Ray tracing massive amounts of animated geometry using tetrahedral cages: https://gpuopen.com/learn/ray-tracing-massive-amounts-animated-geometry/ — SNIPPET.
36. VolTeMorph, arXiv 2208.00949: https://arxiv.org/abs/2208.00949 — READ (abstract).
37. Willcocks, Sparse Volumetric Deformation (PhD thesis, Durham 2013): https://etheses.dur.ac.uk/8471/ ; Volumetric Surface Deformation with Auxiliary Voxel Grids (CGI 2015): https://webspace.science.uu.nl/~veltk101/publications/art/CGI2015.pdf — SNIPPET.
38. Teardown rendering and storage: https://acko.net/blog/teardown-frame-teardown/ ; https://blog.voxagon.se/2024/12/29/year-summary.html — SNIPPET.
39. Botea, Müller, Schaeffer, Near Optimal Hierarchical Path-Finding (HPA*), 2004: https://webdocs.cs.ualberta.ca/~mmueller/ps/hpastar.pdf — SNIPPET.
40. Recast/Detour tile cache discussion: https://groups.google.com/g/recastnavigation/c/F9mRO_eimEI — SNIPPET.
41. Brewer, 3D Flight Navigation Using Sparse Voxel Octrees, Game AI Pro 3: https://www.gameaipro.com/GameAIPro3/GameAIPro3_Chapter21_3D_Flight_Navigation_Using_Sparse_Voxel_Octrees.pdf — SNIPPET.
42. Emerson, Crowd Pathfinding and Steering Using Flow Field Tiles (Game AI Pro): https://www.redblobgames.com/blog/2024-04-27-flow-field-pathfinding/ (overview) — SNIPPET.
43. van den Doel, Kry, Pai, FoleyAutomatic, SIGGRAPH 2001: https://www.cs.mcgill.ca/~kry/pubs/foleyautomatic/foleyautomatic.pdf — SNIPPET.
44. Zheng & James, Rigid-Body Fracture Sound with Precomputed Soundbanks, SIGGRAPH 2010: https://research.cs.cornell.edu/FractureSound/ — SNIPPET.
45. van den Berg et al., Reciprocal n-body collision avoidance (ORCA), 2011: https://gamma.cs.unc.edu/ORCA/ — RECALLED.
46. miniquad / lokinit (minimal windowing): https://github.com/loki-chat/lokinit — SNIPPET.
47. B-0001 dependency compile-time record: docs/benchmarks/0001-dependency-compile-time.md — READ.
