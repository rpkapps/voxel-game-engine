# Third-party dependencies

AGENTS.md rule 6: every third-party crate needs a justification here. Prefer small focused code
over large crates. Build-time costs are measured in `docs/benchmarks/0001-dependency-compile-time.md`
and in research reports 02, 06 and 07.

## Accepted (in the workspace)

| Crate | Version | Used by | Why it is worth it | Measured cost |
|---|---|---|---|---|
| glam | 0.34 (workspace entry: `std` only, default features off) | vx-core (re-exported; adds features `i32`, `u32`, `i64` for the integer vector types), vx-reflect (`Reflect` for glam types; adds `i32`, `u32` for `IVec3`/`UVec3`) | SIMD vector/matrix/quaternion types used across the engine. Writing our own costs effort and gains nothing measurable. Its transcendental functions are **not** used on simulation paths: `vx_core::dmath` provides deterministic versions. The integer features only compile more of glam's own code; they add no crates (`cargo tree --workspace` lists glam 0.34.3 as the only third-party crate, 2026-12-16). | 2 crates, ~5 s clean build (B-0001, v0.30, `std` only; not re-measured with the integer features) |

## Planned (approved by ADR, not yet in any workspace Cargo.toml)

Approved at their leaf crates by Accepted ADRs (ADR 0003 §3), but no workspace `Cargo.toml` uses
them yet (research prototypes under `docs/research/prototypes/` use wgpu, zstd and `windows-sys`;
none uses winit). An entry moves to the Accepted table only in the commit that adds the crate to
a workspace `Cargo.toml`, with its clean-build cost measured in that commit (ADR 0019 L23).

B-0001 built each crate alone at default features, one sample per configuration, on this VM with
7 agents sharing the cores, so its times are upper bounds
(`docs/benchmarks/0001-dependency-compile-time.md`).

| Crate | Approved by | Leaf crate | Why | B-0001 (crates; clean debug / release) | Other measurements |
|---|---|---|---|---|---|
| wgpu | ADR 0011 (D16) | vx-gpu only | GPU API over Vulkan, DX12 and Metal with naga/WGSL, one queue; raw `ash` only through `as_hal` | wgpu 31: 86 crates; 29.7 s / 60.3 s | wgpu 31 (`std, vulkan, wgsl`) + glam: 83 crates on Linux, 95 on Windows [MEAS c-eng X4]; the same trimmed wgpu with `pollster` (no glam) at the workspace dev profile: 240–268 CPU-s, release 135 [MEAS c-eng X6, §1.1] |
| winit | ADR 0003 (§2 rule 3, §3) | vx-platform only, behind a platform trait | Windowing and input; behind the trait so a hand-written layer can replace it (c-eng E5) | winit 0.30: 83 crates; 26.0 s / 41.4 s | Adding winit 0.30 to the trimmed wgpu + glam: 150 crates on Linux, 270 across all targets [MEAS c-eng X4] |
| zstd | ADR 0017 (D14, disk part) | vx-io only | zstd-3 region codec: ratio 2.9–5.2 on natural content, decode 0.8–1.2 GB/s per core; `ruzstd` decodes 3.9–5.5× slower [MEAS r05] | not measured | zstd 0.14.5: 4 crates (10 with build dependencies), 5.3 s clean debug [MEAS r06 P1] |
| windows-sys | ADR 0016 (§5, output backends) | vx-audio-out only | Thin WASAPI backend without `cpal` | not measured | windows-sys 0.61.2 with the audio, COM and threading features: 2 crates, no proc-macros [MEAS r09]; build time not measured |

## Rejected (with evidence)

| Crate | Reason |
|---|---|
| bevy_ecs | 80 crates, 36.9 s clean debug build; the voxel world is not an ECS problem (report 06 §1) |
| criterion | 49 crates, 12–20 s clean; adds no capability the in-house `vx-bench` lacks (report 07 §1) |
| rayon (simulation paths) | non-deterministic float reductions: 21 distinct bit patterns over 40 runs (report 06 §1) |
| cpal | 8 / 17 / 15 crates on Linux / Windows / macOS (0.18.2, cpal included); build failed in the dev container (needs ALSA headers); kept only as a possible optional backend (report 09 §1) |
