# Implementation status

Honest status of every subsystem (AGENTS.md rule 2). Updated by every agent that changes code.

Legend: **done** = implemented, tested, reviewed · **partial** = works with listed gaps ·
**skeleton** = empty crate, no functionality · **missing** = not started.

## Phase

Research (phase 1) is mostly complete. Reports and critiques are in `docs/research/`. Architecture
decisions are pending the cross-critique and synthesis.

## Crates

| Crate | Status | Notes |
|---|---|---|
| vx-core | skeleton | foundation batch 1 in progress |
| vx-json | skeleton | foundation batch 1 in progress |
| vx-reflect | skeleton | foundation batch 1 in progress |
| vx-trace | skeleton | foundation batch 1 in progress |
| vx-image | skeleton | foundation batch 1 in progress |
| vx-wav | skeleton | foundation batch 1 in progress |
| vx-jobs | skeleton | foundation batch 1 in progress |
| vx-bench | skeleton | foundation batch 1 in progress |

## Not started

World storage, world generation, renderer, lighting, physics/destruction, streaming, audio,
navigation, animation, control protocol (VXP), engine runner, flagship demo.

## Known risks

Risks recorded by ADRs. Each names the benchmark that decides it.

| Risk | Source | Decided by |
|---|---|---|
| AU-2 on MID and HIGH: the estimated audio real-time share (76.8% / 140.6% of a core [DERIVED ADR 0022]) exceeds AU-2's bound of half a core | ADR 0022 L32 | B-AUD-CPU (M6 gate 2) |
| GX-9 on LOW: at 20 m/s, first-time-seen VSRC tiles already use 85–103% of 04's combined 4k cap for new or dirty tiles [MEAS c-gpu E4]; GX-9 is judged at 40 m/s | ADR 0022 L37 | B-L14 (M5) |
