# Third-party dependencies

AGENTS.md rule 6: every third-party crate needs a justification here. Prefer small focused code
over large crates. Build-time costs are measured in `docs/benchmarks/0001-dependency-compile-time.md`
and in research reports 02, 06 and 07.

| Crate | Version | Used by | Why it is worth it | Measured cost |
|---|---|---|---|---|
| glam | 0.34 (`std` only) | vx-core (re-exported) | SIMD vector/matrix/quaternion types used across the engine. Writing our own costs effort and gains nothing measurable. Its transcendental functions are **not** used on simulation paths: `vx_core::dmath` provides deterministic versions. | 2 crates, ~5 s clean build (B-0001, v0.30) |

## Rejected (with evidence)

| Crate | Reason |
|---|---|
| bevy_ecs | 80 crates, 36.9 s clean debug build; the voxel world is not an ECS problem (report 06 §1) |
| criterion | 49 crates, 12–20 s clean; adds no capability the in-house `vx-bench` lacks (report 07 §1) |
| rayon (simulation paths) | non-deterministic float reductions: 21 distinct bit patterns over 40 runs (report 06 §1) |
| cpal | 8–21 crates; build failed in the dev container (needs ALSA headers); kept only as a possible optional backend (report 09 §1) |
