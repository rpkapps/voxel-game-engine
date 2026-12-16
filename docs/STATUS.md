# Implementation status

Honest status of every subsystem (AGENTS.md rule 2). Updated by every agent that changes code.

Legend: **done** = implemented, tested, reviewed · **partial** = works with listed gaps ·
**skeleton** = empty crate, no functionality · **missing** = not started.

## Phase

Research and architecture are complete: research reports and critiques are in `docs/research/`,
and ADRs 0001–0022 are in `docs/adr/`. ADR 0020 (the M1 voxel contract, revision 5) is in force
for M1 and may be revised in place until the M1 freeze. M0 (foundations) is in progress: four of
eight foundation crates are reviewed and merged. M0's exit gates 2–5 have not been run yet
(goldens across x86-64-v3 and AVX-512 builds, the vx-jobs 1,000-run gate, vx-bench instruction
counts with the ADR 0019 L18 cache pins, the CAL-1 VM half, and B-COMP-2). M1 stage A (vx-voxel,
vx-lod) is being implemented.

## Crates

| Crate | Status | Notes |
|---|---|---|
| vx-core | done | Reviewed (impl cf043da, review fca6866; 3 medium bugs fixed). No performance numbers are claimed; dmath lacks sinh/cosh/tanh, expm1/log1p, log10, cbrt, hypot; determinism tested on x86-64 Linux only, cross-build goldens (M0 gate 2) not yet run. See its README. |
| vx-json | done | Reviewed (impl 581d990, review c05579b). Drop/Clone/writer are recursive (very deep values can overflow the stack); `sort_keys` is not RFC 8785; no arbitrary-precision numbers. A second, re-run review is in progress. |
| vx-reflect | done | Reviewed (impl 581d990, review c05579b). `record!` has no generics, rename, skip or flatten; open records drop unknown fields. A second, re-run review is in progress. |
| vx-trace | done | Reviewed (impl 581d990, review c05579b). Static names only; counters not exported to the timeline; per-thread buffer cap 2^20 events; wall-clock timestamps (never simulation inputs). A second, re-run review is in progress. |
| vx-image | skeleton | implemented on its branch (4a167fe); independent review running |
| vx-wav | skeleton | implemented on its branch (4a167fe); independent review running |
| vx-jobs | skeleton | implemented on its branch (b9b75e0); independent review queued |
| vx-bench | skeleton | implemented on its branch (18dccb1); independent review queued |
| vx-voxel | missing | M1 stage A: being implemented per ADR 0020 |
| vx-lod | missing | M1 stage A: being implemented per ADR 0020 §12 |

## Not started

World storage beyond the M1 contract (vx-world, M2), world generation, renderer, lighting,
physics/destruction, streaming, audio, navigation, animation, control protocol (VXP), engine
runner, flagship demo.

## Known risks

Risks recorded by ADRs. Each names the benchmark that decides it.

| Risk | Source | Decided by |
|---|---|---|
| AU-2 on MID and HIGH: the estimated audio real-time share (76.8% / 140.6% of a core [DERIVED ADR 0022]) exceeds AU-2's bound of half a core | ADR 0022 L32 | B-AUD-CPU (M6 gate 2) |
| GX-9 on LOW: at 20 m/s, first-time-seen VSRC tiles already use 85–103% of 04's combined 4k cap for new or dirty tiles [MEAS c-gpu E4]; GX-9 is judged at 40 m/s | ADR 0022 L37 | B-L14 (M5) |
