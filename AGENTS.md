# AGENTS.md — Guide for AI agents working on this repository

This repository is a **voxel game engine built from scratch in Rust**, designed primarily to be
developed, inspected, tested and optimized by AI coding agents. Read this file completely before
making changes. It is the single source of truth for goals, constraints and working rules.

## 1. Mission

Build a complete, exceptionally performant, production-capable **specialized voxel engine** (not a
general-purpose engine) whose world is 100% voxel-native, fully destructible, physically simulated
and beautifully lit.

### Goals (priority order where they conflict: Performance > Destruction > everything else)

**Performance** — industry-leading runtime performance; efficient *microscopic* voxels (cm-scale);
massive worlds with billions of logical voxels; consistent frame rates during extreme destruction;
minimal RAM/VRAM; good on low-end hardware, fully exploiting high-end hardware; near-instant loading
and seamless streaming. Primary target: modern gaming PCs.

**Graphics** — lighting and atmosphere technology: fully dynamic GI; realistic weather, clouds and
volumetrics; optional cinematic path tracing. Voxel-native geometry; no required authored textures
or UVs; smooth (non-blocky) surfaces. The look comes from the art direction below.

**Art direction and world (standing instructions from the project owner, 2026-12-16):**
- **Look:** Tiny Glade-style (https://store.steampowered.com/app/2198150/Tiny_Glade/): a cozy,
  hand-crafted miniature-diorama look; the flagship demo's style. Style parameters are data
  (palettes, grading, material parameters, procedural rules) for tuning and hot reload.
- **World:** Elden Ring stays the reference for the world: a vast open world with castles and
  amazing landscapes (grand vistas, ruins, dramatic terrain). The owner first dropped this
  reference and then restored it the same day; the lighting and atmosphere technology above is
  unchanged throughout.
- **Scale:** "miniature diorama" describes the look, not the scale: the world is built at human
  scale and must be walkable and explorable in third person, including through a city, so the style
  must hold up at eye level, from the builder view and across long vistas; diorama cues such as
  tilt-shift depth of field belong to the overhead views.
- **Depth of field at eye level** (owner, 2026-12-16, after sending four reference images):
  "eye-level blur is fine, keep it subtle". A subtle depth of field with an untilted focal plane is
  allowed in eye-level views; tilt-shift stays in the overhead builder view only (item 5 below).
  The owner's four reference images (shaders, colours, fidelity of trees and models) are studied
  for principles only and never committed (ADR 0023).
- **Originality:** we derive transferable principles from both references only: no copied assets,
  UI, buildings, locations, landmarks, characters or visual identity, and no reference screenshots
  in the repository. Details: ADR 0023.

**Physics & destruction** — everything destructible; physics-driven (not scripted) destruction;
realistic structural integrity and progressive collapse; material-specific fracture and deformation;
persistent rubble; water, fire, smoke and granular materials; mass/energy conservation within stated
numerical tolerances; additive construction and rebuilding.

**AI-native development** — no graphical editor required; autonomous testing and performance
optimization; procedural models and materials; complete machine-readable engine inspection; live
modification and hot reloading; **no AI dependency at runtime** for finished games.

**Game development** — seamless open worlds; animated voxel characters; persistent evolving worlds;
NPC navigation through destroyed environments; physically simulated environmental audio; multiple
genres; procedural worlds.

**Flagship demo (standing instruction from the project owner, 2026-12-16):** a cozy
building-and-destruction sandbox. Gridless, sketch-style building similar in feel to Tiny Glade
(draw walls, paths and towers; the engine procedurally adds bricks, doors, roofs and supports; no
failure states), in our own visual identity. Everything built is fully destructible with
physics-driven collapse and persistent rubble. The world is explorable in third person with an
animated character, plus a top-down builder view, a free camera and first-person; the player can
walk through what they build and explore a city at human scale (doors, paths and streets sized for
the character). A playable building prototype milestone comes as early as practical, after the GPU
renderer. Details: ADR 0024 (prototype milestone M3b after M3, sandbox milestone M4b after M4, the
demo at M9).

**Flagship demo and art direction feature list (standing instruction from the project owner,
2026-12-16; all items go into ADR 0024 and ADR 0023, phased into the milestone plan).** The builder
should feel like Tiny Glade (study its public videos for principles, not assets).
1. Lighting and atmosphere: golden-hour sun with soft bounce light; light shafts with dust motes;
   cloud shadows; a time-of-day control.
2. Vistas: aerial perspective and haze; castle silhouettes on cliffs; long view distance with no
   visible LOD pop-in.
3. Materials: per-voxel colour variation; soft worn edges; moss and wetness; soot after fire; rubble
   that greens over time.
4. Living world: wind in grass and trees; smoke, water, birds, pollen.
5. Art direction as data: per-region palettes and grading; tilt-shift only in the overhead builder
   view.
6. Placement animations: walls rise brick by brick along the stroke; roofs cascade; trees grow with
   elastic overshoot; fences pop up post by post.
7. Removal: voxel disintegration into material-specific debris (dust, leaves, splinters); undo plays
   it in reverse.
8. Input: instant ghost preview; soft snapping and smart corners; gestures instead of menus;
   unlimited undo; no failure states.
9. Procedural detail: doors where paths meet walls; stairs on slopes; ivy; lanterns; paths that wear
   in where the character walks.
10. Restrained "juice": subtle camera nudges, small particle puffs and synced sound.
11. Signature camera swoop from the builder view into third person.
12. Grounded character: foot planting on rubble and slopes, leaning, hands brushing walls.
13. Destruction toys: hammer, catapult, explosive barrels; collapse driven by structural integrity.
14. Slow-motion replay of any collapse from any angle, using deterministic replay.
15. Photo mode with the optional path tracer.
16. Weather as a toy: rain that wets surfaces, fire that spreads.
17. Steady frame pacing during big collapses.
18. Physically synthesised sound: stone grinding, timber creaking, rubble settling.
19. Near-instant start, with no loading screen.
20. Hero moments: 5–10 scripted camera paths with automated screenshots and objective checks
    (frame times, pop-in, flicker, clipping), plus the owner's review on the RTX 4080 as the final
    judge.

Traceability: ADR 0024 §23.2 maps every item and sub-feature to its home section, its
first-cut and full milestones and its checks; `tools/progress/features.json` is generated
from that table.

**Engineering** — Rust first; deterministic, reproducible simulation; minimal third-party
dependencies; memory safety; fast compilation and iteration; major subsystems built from scratch.

## 2. Non-negotiable rules

1. **Never fabricate benchmark numbers.** Every number in `docs/benchmarks/` must come from a command
   that is recorded next to it, with the machine description, git commit and date. If something
   was not measured, say "not measured".
2. **Never conceal incomplete work.** `docs/STATUS.md` lists what works, what is partial, and what is
   missing. Stubs must be labelled as stubs in code (`// STUB:`) and in STATUS.md.
3. **Never trade correctness for benchmark scores.** Optimizations need a correctness test that
   compares against a simple reference implementation.
4. **Determinism.** Simulation code must be bit-reproducible for a given seed and input stream on
   the same build/platform. No `HashMap` iteration order, wall-clock time, thread-scheduling order
   or uninitialized data may influence simulation state. Use the engine's deterministic RNG and
   fixed-point or carefully ordered float math in simulation paths.
5. **Architecture decisions are recorded** as ADRs in `docs/adr/NNNN-title.md` (context, options
   considered, evidence, decision, consequences). Changing a decision requires a new ADR that
   supersedes the old one.
6. **Dependencies:** every third-party crate needs a justification in `docs/DEPENDENCIES.md`.
   Prefer writing small focused code over pulling large crates. Keep compile times low.
7. **Unsafe code** is allowed only in clearly delimited modules with a `// SAFETY:` comment on every
   block and tests (run under Miri where possible).
8. **Zero-mistake discipline (standing instruction from the project owner: "make no mistakes").**
   Every change is verified before it is reported done: it builds, tests pass, new behaviour has a
   test that would fail without it, and claims in docs are checked against the code. Prefer a
   smaller verified result over a larger unverified one. When unsure, test; do not guess. Each
   significant change gets an independent review (a second agent or a reference implementation).
9. **Audio quality bar (standing instruction from the project owner).** Sounds and sound effects
   must be high quality and must **not** sound like cheap procedural beeps or AI-generated SFX.
   - No AI-generated audio assets and no runtime AI audio generation.
   - Sound is produced by **physically based synthesis** driven by the simulation (contact forces,
     material properties, fragment geometry, fluid/fire state), plus physically based propagation
     through the voxel world (occlusion, diffraction, reverberation, absorption by material).
     Recorded samples supplied by a game developer must also be supported, but the engine must not
     *depend* on authored audio.
   - Synthesis must be band-limited and click-free at 48 kHz, use f32 internal mixing with
     headroom and a transparent limiter, avoid audible repetition (per-event variation derived from
     physics, not random jitter alone), and use excitation models with realistic contact durations
     and spectra (not raw impulses).
   - Audio quality is verified with objective, automated checks (clipping, discontinuities/clicks,
     aliasing, DC offset, decay times vs. published material data, spectral sanity, loudness) **and**
     rendered `.wav` examples committed under `docs/audio/` for human listening review. An agent
     cannot listen; never claim audio "sounds good" — report the objective results and ask for a
     human listening pass.

## 3. Environment facts (for agents running in the cloud container)

- No physical GPU. A software Vulkan driver (Mesa **lavapipe/llvmpipe**) is installed, so GPU code
  can be *executed and validated for correctness*, but **GPU timings measured here are not
  representative** of real hardware and must never be reported as GPU performance results. CPU
  benchmarks measured here are valid for *relative* comparisons on this machine (4-core Xeon with
  AVX-512, 15 GB RAM); record that context.
- The VM's host CPU can change between sessions: B-0002 (2026-12-15) recorded family/model/stepping
  6/173/1 at 2.30 GHz with 504 MiB of L3, B-0006 (2026-12-16) 6/207/2 at 2.10 GHz with 260 MiB of
  L3. Every measurement must record its `cpu_id` (B-0001, B-0004 and the `vx-fixtures`
  `fixture_stats` records lack it), and a CAL-1 VM factor applies only to measurements on the
  `cpu_id` it was measured on (ACCEPTANCE §1.6; B-0006, "Conversion factor").
- Rust stable toolchain 1.97.0 (pinned in `rust-toolchain.toml`) for all builds; `cargo`, `clippy`
  and `rustfmt` are available. Miri is not available on stable: a pinned `nightly-2026-12-01` with
  Miri is installed only for `cargo +nightly-2026-12-01 miri test -p <crate>` (ADR 0019 L19).
- `.cargo/config.toml` builds the `x86_64-unknown-linux-gnu` target with
  `-C target-cpu=x86-64-v3`, the benchmark and CI baseline (ADR 0019 L20).
- Network is restricted to package registries, GitHub and a few research hosts.
- Xvfb and xvfb-run are installed, so windowed lavapipe runs work headless (ADR 0024 B-WIN-1). The
  Khronos validation layer is not installed (`apt-get install -y vulkan-validationlayers` adds it).
- **The owner's test machine** (the only real hardware available; reported 2026-12-16): Windows 11;
  NVIDIA GeForce RTX 4080 16 GB; Intel UHD Graphics (the i7-13700K's integrated GPU, 128 MB
  dedicated plus shared memory); Intel Core i7-13700K (8 performance + 8 efficiency cores, 24
  threads, AVX2 but no AVX-512); 32 GB RAM. It is not one of ACCEPTANCE §1.2's tier
  reference machines: the RTX 4080 sits between the MID and HIGH reference cards, and the
  integrated GPU is a "recent iGPU" in LOW's hardware list. Runs on it are owner runs: agents
  prepare scripts and checklists, and the owner runs them and reports results. **The owner builds
  from source on that machine with their own Rust installation** (owner's choice, 2026-12-16):
  no binaries are shipped and no CI minutes are used. rustup picks up the pinned toolchain from
  `rust-toolchain.toml`. Windows builds use the same x86-64-v3 baseline (`.cargo/config.toml`).
  Keep the workspace building on Windows: check it here with
  `cargo check --workspace --all-targets --target x86_64-pc-windows-gnu`, and keep Linux-only
  code (valgrind, `/proc`, perf counters) behind `cfg` with a Windows fallback or a clear error.

## 4. Repository layout (kept current — update when you add crates)

```
AGENTS.md            this file
CLAUDE.md            imports this file for Claude-based agents
Cargo.toml           workspace (members = crates/*); rust-toolchain.toml pins the toolchain
.cargo/config.toml   target-cpu=x86-64-v3 baseline (ADR 0019 L20)
crates/              engine crates (each has a README with its contract, tests and limitations)
  vx-core            deterministic math (dmath), fixed point, RNG, hashing, pools, bit sets, Morton
  vx-json            std-only JSON: Value model, strict parser, writer
  vx-reflect         declarative records and schemas for settings, assets and tool protocols
  vx-trace           spans, counters, gauges; Chrome-trace export
  vx-image           PNG (own DEFLATE), PPM/PFM codecs
  vx-wav             WAVE I/O
  vx-jobs            deterministic job system
  vx-bench           benchmark harness and regression gate
  vx-voxel           M1 voxel contract: keys, B8P codec, chunk entries, AADF, ids, edits, hashing
  vx-lod             LodPolicy, clipmap rings, focus points, simulation windows (M1)
  vx-epoch           presentation epochs (ADR 0021): record, merge, Mirror, log, producer, consumers
  vx-raycast         CPU twin of traversal (ADR 0020 §11): mode V, skips, modes T1/B/C/A, f64 oracle
  vx-fixtures        M1 fixture worlds W-TG, W-RUB-M1, W-CITY, W-TG-L and the W-LIT scenes
                     (W-LIT-FORT, W-LIT-CLIFF, W-LIT-FACADE: CC0 glTF models voxelised at 2.5 cm;
                     W-LIT-BATH and W-LIT-BISTRO from mmp/pbrt-v4-scenes via a std-only PLY /
                     pbrt-v4 subset reader; assets fetched, not committed) (dev/test/bench use only)
docs/
  research/          domain research reports, cross-critiques (critiques/), SYNTHESIS.md,
                     prototypes/ (throwaway research code: not workspace members, not engine code)
                     and art/ (ADR 0023's art-direction and video-study notes and the
                     owner-reference-image study, R-OI; no images, frames or audio)
  adr/               architecture decision records
  benchmarks/        benchmark methodology and recorded results
  audio/             rendered .wav examples for human listening review
  ACCEPTANCE.md      measurable acceptance criteria
  ARCHITECTURE.md    current architecture overview and subsystem contracts
  STATUS.md          implementation status and remaining tasks
  DEPENDENCIES.md    third-party dependency justifications
tools/
  m0/                M0 exit-gate scripts (goldens, vx-jobs 1,000 runs, icount pins, CAL-1)
  m1/                M1 stage C harness driver and record tools (stage-c.sh, tables, compare, fill);
                     W-LIT tools: fetch-w-lit.sh (downloads and checks the pinned assets),
                     w-lit-oracle.py (second glTF reader, exact voxel rule), w-lit-planes.py and
                     w-lit-offset.py (B-0011's face-plane diagnostics); fetch-w-lit-pbrt.sh and
                     w-lit-pbrt.pins (the pbrt-v4-scenes files, pinned), w-lit-pbrt-oracle.py
                     (second PLY/pbrt reader, exact voxel rule)
  progress/          progress board (git + workflow journals -> JSON/HTML/PNG; milestones.json;
                     features.json generated from ADR 0024 §23.2 by features.py)
```

## 5. Working rules for agents

- Keep changes scoped to the subsystem you own; cross-subsystem changes go through the contracts in
  `docs/ARCHITECTURE.md`.
- Every subsystem crate must have unit tests, and performance-critical code must have a benchmark
  (`cargo bench` or the engine's own bench harness).
- Before finishing: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings`,
  `cargo test --workspace` must pass. Update `docs/STATUS.md`.
- Prefer data-oriented design: flat arrays, indices instead of pointers, SoA where it helps,
  explicit memory budgets.
- Machine-readable output first: tools emit JSON; humans get it pretty-printed.
