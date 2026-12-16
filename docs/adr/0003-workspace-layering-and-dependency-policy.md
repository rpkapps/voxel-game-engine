# ADR 0003: Workspace layering and dependency policy

- **Status:** Accepted. §1's layer table is extended by ADR 0024 §4: vx-build (L1), vx-character
  (L2 simulation), game crates such as game-sandbox (L4).
- **Date:** 2026-12-15
- **Decides:** D7; SYN §4 (crate layout, rules, parallel tracks); gate B-ARCH-3.

## Context

- Goals: fast compilation and iteration, minimal third-party dependencies (AGENTS.md §1, rule 6).
  Agents work in separate git worktrees, and each worktree pays a clean build (c-eng E5).
- Crate splitting, on synthetic code (17.9 k lines, 11 modules vs 12 crates) [MEAS r06 §3.1]:

  | Layout | Clean | Leaf body edit |
  |---|---|---|
  | 1 crate | 7.8 s | 1.72–2.00 s |
  | 12 crates | 4.4 s | 0.46–0.56 s |

  A 12-crate cascade after an L0 edit took ≈ 1 s, against ≈ 0.5 s for a leaf edit [MEAS r06 §6.1].
- `opt-level = 0` ran 4–17× slower than `opt-level = 1` on voxel-scale code [MEAS r06], hence the
  existing dev profile (opt 1, dependencies opt 3, line tables).
- Heavy dependencies:
  - wgpu 31 (trimmed: `std, vulkan, wgsl`) + glam: 83 crates on Linux, 95 on Windows; adding
    winit 0.30: 150 on Linux, 270 across all targets [MEAS c-eng X4].
  - Default-feature wgpu 31: 86 crates, 29.7 s clean debug, 60.3 s clean release; winit 0.30:
    83 crates, 26.0 s / 41.4 s; glam 0.30: 2 crates, 5.0 s / 5.4 s [MEAS B-0001, upper bounds,
    7 agents sharing the cores].
  - The wgpu closure at the workspace dev profile used 240–268 CPU-s, against 135 for release
    [MEAS c-eng X6, §1.1].
  - Incremental rebuild of a binary linking wgpu: 0.76–1.00 s (default linker) [MEAS c-eng X5].
    02's 0.15 s figure was measured on a failed build (c-eng E6).
  - bevy_ecs 0.20: 80 crates, 36.9 s; `image`: 105 crates, 40.5 s; wasmtime: 167 crates, 99.6 s;
    serde + serde_json derive: 14 crates, 7.2 s; zstd 0.14.5: 4 (10 with build deps) crates,
    5.3 s [MEAS r06 P1, clean debug].
- 07 EN-4 (≤ 60 unique crates) fails with wgpu alone; EN-1 (≤ 120 s clean dev build) is at risk
  (c-eng E5).

## Options considered

| Option | Evidence | Verdict |
|---|---|---|
| Monolithic engine crate | Leaf edit 1.72–2.00 s vs 0.46–0.56 s split [MEAS r06] | Rejected |
| 06 §6.1 layout (~25 crates, `vx_phys` as one crate) | Same split benefit; physics as one crate couples structure, rigid bodies and fields | Refined by SYN §4 |
| **SYN §4.2 layout** (contracts in L1, simulation split into `vx-struct`, `vx-rigid`, `vx-fields`, presentation depending on contracts only) | Lets five tracks work with no shared files (SYN §4.3) | **Chosen** |
| Dependencies anywhere they are useful | wgpu/winit closures would rebuild with simulation crates | Rejected |
| **Heavy dependencies at leaves, one crate each** | `cargo test -p <simulation crate>` never compiles wgpu or winit | **Chosen** |

## Decision

### 1. Layers (SYN §4.2)

| Layer | Crates |
|---|---|
| L0 foundation | `vx-core`, `vx-json`, `vx-reflect`, `vx-trace`, `vx-image`, `vx-wav` (all exist) |
| L1 data and contracts | `vx-jobs` (exists); **contracts** `vx-voxel`, `vx-lod`, `vx-epoch`; `vx-material` (schema is a contract); `vx-raycast`, `vx-space`, `vx-io`, `vx-gen` |
| L2 simulation | `vx-world`, `vx-struct`, `vx-rigid`, `vx-fields`, `vx-nav`, `vx-anim`, `vx-entity`, `vx-sim` |
| L2 presentation | `vx-gpu`, `vx-light`, `vx-render`, `vx-audio-synth`, `vx-audio-prop`, `vx-audio-out`, `vx-audio` |
| L3 tooling | `vx-platform`, `vx-ctl`, `vx-test`, `vx-audio-qa`, `vx-bench` (exists) |
| L4 apps | `vxe`, `vxctl`, `vx-mcp` |

The per-crate responsibilities and workspace dependencies are those of the SYN §4.2 table.

### 2. Rules (SYN §4.1)

1. Dependencies point down. Simulation crates never depend on presentation crates.
   Edges *within* a layer are allowed only as listed in SYN §4.2 and must stay acyclic (the
   table has such edges, e.g. `vx-epoch → vx-voxel`, `vx-light → vx-gpu`; see Follow-ups).
2. Presentation depends on the contract crates (`vx-epoch`, `vx-voxel`, `vx-lod`), never on
   `vx-sim`.
3. Heavy external dependencies sit at the leaves, one crate each: `wgpu` only in `vx-gpu`, `winit`
   only in `vx-platform`, `zstd` only in `vx-io`. `vx-gpu` is the only crate that imports wgpu
   (c-eng E13).
4. Contract crates (`vx-voxel`, `vx-epoch`, `vx-lod`, `vx-material` schema) change only through an
   ADR, which records the rebuild cascade cost. They freeze at the end of M1 (SYN §4.3).
5. No proc-macro crates in L0–L2. Reflection uses `macro_rules!` (`vx-reflect`; 06 §6.4).
6. `unsafe` only in named `*_unsafe.rs` modules with `// SAFETY:` comments (AGENTS.md rule 7),
   concentrated in `vx-gpu`, `vx-audio-out`, `vx-platform` and `vx-jobs`.
7. Each crate owns its oracle tests (optimised vs reference, rule 3); benches use `vx-bench`.
8. Profiles stay as in `Cargo.toml` (06 §6.1 rule 4).

### 3. Dependency policy

- Every third-party crate is justified in `docs/DEPENDENCIES.md` with a measured cost (rule 6).
  ADR 0019 L23: wgpu, winit, zstd and `windows-sys` are listed there as Planned; each becomes
  Accepted only in the commit that adds it to a `Cargo.toml`, with its measured clean-build cost.
- Accepted at their leaves by Accepted ADRs: glam (`vx-core`), wgpu + naga (`vx-gpu`, ADR 0011),
  winit behind a platform trait (`vx-platform`), zstd (`vx-io`, ADR 0017), `windows-sys` for
  WASAPI (2 crates [MEAS r09]) in `vx-audio-out` (ADR 0016). `cpal` only as an optional,
  feature-gated bring-up backend (its Linux build failed here without ALSA headers [MEAS r09]).
- Built in-house (06 §1 item 9): JSON, reflection and schemas, job system, entity store, protocol
  server, PNG, profiler, hashing, RNG, FLIP metric, WAV I/O, benchmark harness (07), audio QA (10).
- Rejected (DEPENDENCIES.md, 06): bevy_ecs, criterion, rayon on simulation paths, `image`,
  wasmtime, serde derive, async runtimes, HTTP stacks, `math-dsp` (its true-peak table over-reads
  by up to +6.08 dB [MEAS r10]).

## Consequences

**Positive**

- Simulation crates build and test without the wgpu and winit closures.
- Five tracks (world/streaming, destruction, render, audio, tooling) can proceed with no shared
  files once contracts freeze (SYN §4.3).

**Negative**

- More manifests and more boilerplate at crate boundaries.
- A contract change rebuilds every dependent (≈ 1 s on synthetic code [MEAS r06]); real cost is
  re-measured by B-ARCH-3.
- EN-4 as written (≤ 60 crates) cannot pass with wgpu and winit (83 / 150 crates [MEAS c-eng X4]).

**Follow-ups**

- EN-4 must be replaced. c-eng E5 proposes: direct third-party dependencies ≤ 8, a budget on
  third-party clean-build CPU-seconds, and the transitive count reported per target.
  SYNTHESIS does not decide this. ACCEPTANCE.md carries c-eng E5's three gates as EN-4a–c,
  marked provisional until the lead decides (open, README). Settled by ADR 0019 L21: EN-4a–c are
  accepted (EN-4a ≤ 8 direct third-party dependencies); EN-4b's budget is TODO until B-COMP-2.
- B-COMP-2 (c-eng E5): dependency `codegen-units` and debuginfo settings, shared target dir or
  sccache for worktrees.
- Decide whether SYN §4.1 rule 1 ("depends only on layers below") is amended to allow the
  intra-layer edges of the §4.2 table, or the table is re-layered (open, README). Settled by
  ADR 0019 L3: this ADR's wording governs; intra-layer edges are allowed if the crate graph stays
  acyclic and each edge is listed in ARCHITECTURE.md.
- Trim winit to the needed backends or keep it behind the platform trait so a hand-written layer
  can replace it (c-eng E5).
- Give `vx-gpu` compiled doc-tests for every wgpu call pattern the engine uses (buffer, pipeline,
  dispatch, readback, timestamps), so agents copy verified code across wgpu API changes
  (c-eng E13).

## Verification

- **B-ARCH-3** (SYN §3.2): leaf edit ≤ 1 s; `cargo test -p vx-struct` never builds wgpu
  [ALLOC SYN §3.2]. M3 exit gate (4): simulation crates build and test without wgpu. ADR 0019 L22
  defines the leaf-edit metric (wall time of `cargo build -p <leaf crate>` after a one-line change
  to a function body, warm cache, dev profile, this VM, median of 3 runs); ≤ 1 s stays provisional
  until B-COMP-2.
- Crate-graph test in CI: no simulation crate depends (transitively) on `vx-gpu`, `vx-render`,
  `vx-light`, `vx-platform` or camera types (c-eng E1).
- `cargo tree` per target recorded in `docs/benchmarks/` when a dependency is added.
- M0 exit gate (1): `cargo test --workspace` and `cargo clippy --workspace -D warnings` pass.

## Supersedes / Related

- Refines report 06 §6.1 (layout). Corrects report 02's 0.15 s incremental figure (c-eng E6).
- Related: 0002 (crate-graph test), 0004 (compile-time benchmarks), 0011 (`vx-gpu`), 0016
  (audio backends), 0017 (`vx-io`).
- Amended by ADR 0026 (L50: `vx-fixtures` is L3 test support; the `vx-raycast` edges).
