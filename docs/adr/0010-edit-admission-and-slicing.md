# ADR 0010: Edit admission and slicing

- **Status:** Accepted. §2's slice order and §3's budget order are amended in part by ADR 0024 §8
  for `EditOp::Place` (slices apply in the order the op lists them and are never split;
  destruction edits take the edit budget first and apply first in every chunk; K also counts
  waits), Proposed until B-BUILD-4 (M4b).
- **Date:** 2026-12-15
- **Decides:** D13; the far-edit and PENDING rules; the fixed-latency due-tick rule for edits.
- **Contract crate:** `vx-voxel` (`EditOp`, `EditReport`); implementation in `vx-world`.

## Context

- 01 §6.6 and 03 §6.1 apply all queued `EditOp`s at tick start, then BCG relabel and L0 in the
  same tick. 07 DE-2 requires synchronous main-thread edit cost ≤ 0.5 ms independent of N, and
  DE-5 detach (L0) ≤ 1 tick. These contradict each other for bulk edits (c-eng E3).
- DS3 (50 × 50 m crop field, 1 m tall) spans ≈ 312 k bricks (upper bound); carving at
  0.42–1.2 µs per brick and relabelling at 0.56–0.61 µs per brick give ≥ 0.31–0.56 core-s in one
  tick: a 160–280 ms frame on LOW's two workers against DE-1's 25 ms max; sliced into 03's LOW row
  (1.2 core-ms per frame) it takes 4–8 s [EST c-eng E3 from MEAS r01, r03].
- The reference engine shows the failure: a 700 k-voxel detach gave a 25–28 ms frame on an M4;
  a field cut ran at ~2 fps on an RTX 4070 [READ r07].
- **Far edits** (c-dest F4). 05's "apply at the first tick when the footprint is resident, and
  the tick waits" depends on I/O and generation latency, i.e. wall-clock time (AGENTS.md rule 4).
  The footprint is also the wrong unit: L2 needs the whole connected structure (frozen-boundary
  local solves under-predict peak tension by 8–56% [MEAS r03]). For DS6 on 03's building:
  ≥ 343 chunks × 1.9–2.0 ms ≈ 0.65–0.69 core-s of LOD0 generation, plus a 57–74 ms BCG build,
  plus ≈ 0.26 core-s per L2 solve, so k ≥ ≈ 1 core-s, i.e. 0.3–0.5 s on 2–3 workers [EST c-dest F4].
- Blocking on late jobs turns overload into hitches: nav repair after DS4 ≈ 30 core-ms against a
  6 core-ms job window; DS6's connected building ≈ 0.6–0.9 core-s [EST c-skep M3].
- Materialising PENDING bricks for physics costs ≈ 6 ms of one core per 1 m blast [EST r05 via
  c-dest F4].

## Options considered

| Question | Options | Verdict |
|---|---|---|
| Bulk edits | apply whole op in one tick (01, 03); **admission + Morton-ordered slicing under a `SimProfile` quota** (c-eng E3) | **Slicing** |
| Far edit timing | tick waits for residency (05); due tick from wall-clock completion; **fixed-latency job with due tick from a deterministic work estimate** (c-skep M3 (a)); record completion ticks as replay inputs (c-skep M3 (b)) | **(a)**. (b) is excluded by R1: completion timing depends on machine load |
| Far edit footprint | op AABB (05); **connected structure** (c-dest F4) | **Connected structure** |
| PENDING bricks | readable as placeholders; **never read by physics; forced generation** | **Forced generation** |

## Decision

### 1. `EditOp` and `EditReport`

- `EditOp` variants: `Carve { shape, filter }`, `Fill { shape, mat, replace }`,
  `ExtractFragment { voxels }`, `BakeFragment { id, pose }` (01 §6.12). Each op carries a
  sequence number and the tick of the command that produced it.
- `EditReport`: changed bricks (Morton-sorted, with generations), the exact per-material mass
  delta, and the dirtied BCG nodes (SYN D13; ADR 0006 §3).

### 2. Admission

- When a command produces an op, its work units (bricks touched, computed from the op's AABB
  before execution) are estimated deterministically.
- Ops at or below the `SimProfile` single-tick threshold apply whole in the current tick.
- Larger ops are admitted as a sequence of Morton-ordered chunk slices.

### 3. Slicing (c-eng E3)

- Each tick applies slices up to the `SimProfile` edit budget, in work units.
- Within a chunk, ops apply in sequence order; chunks apply in parallel; the result is independent
  of thread count (01 §6.6).
- The mass ledger is exact per slice, and each slice's dirty set drives BCG L0 for that slice.
- The number of ticks K to completion is deterministic (a function of the op and the profile) and
  recorded. Gameplay sees a progressive cut over K ticks.
- Presentation publishes at slice-group epochs (ADR 0006 §6).
- The main thread only enqueues: its synchronous edit cost is ≤ 0.5 ms whatever the edit size
  (DE-2).
- Derived work (LOD parents, lighting invalidation, upload staging, and the SDF residual if that
  reserved plane is ever enabled, ADR 0005 §4; list from 01 B-EDIT-2) runs as jobs off the dirty
  list, each with a work meter (ADR 0004 §3).
- Amended by ADR 0021 §3, §4 item 6, §11, C7: a slice-group epoch is the tick epoch; fragment
  ops are not split from their bodies (I7); the derived work here is LOD parents and, if
  enabled, the SDF residual; upload staging is the renderer's, and lighting invalidation is
  `vx-light`'s, from the transition `vx-render` switches to.

### 4. Far edits (c-dest F4; c-skep M3 (a); R1)

- An edit outside the simulation window becomes a fixed-latency job whose result lands at due
  tick t + k.
- Its scope is the connected structure, found by a BCG flood that treats non-resident chunks as
  "generate first", never as anchored.
- k is computed deterministically from the job's work estimate (chunks × unit cost ÷ the
  `SimProfile` quota), so large jobs get later due ticks. k never depends on measured time.
- If the job is not complete at its due tick, the tick blocks, the `sim_stall_ms` meter records it
  and the frame counts as a hitch; the outcome is unchanged (c-eng E1).
- Amended by ADR 0021 §11: the result appears in E(due), the epoch of the tick that applies it.

### 5. PENDING (SYN D13)

- Physics never reads a PENDING (not yet generated or N1-deferred) brick.
- An edit or query that touches PENDING bricks forces their generation first through a
  synchronous, deterministic materialising accessor. This work is metered.

## Consequences

**Positive**

- Bulk destruction becomes latency, not frame time, by construction.
- Far edits are deterministic across machines and loads.

**Negative**

- A DS3-class cut is visibly progressive (≈ 4–8 s on LOW at 03's 1.2 core-ms row [EST c-eng E3]).
- 07 DE-3's "bulk convergence ≤ 0.5 s (≤ 64 k bricks)" must be restated as K ticks per profile.
  Settled by ADR 0019 L13: ≤ 30 simulation ticks from admission (0.5 s at 60 Hz), counting every
  slice; DE-7's K and the `SimProfile` edit budget stay TODO until B-EDIT-SLICE (L5, L13).
  ADR 0022 L39: meeting DE-3 needs about 2.1–3.8 LOW core-ms per tick [DERIVED ADR 0022];
  B-EDIT-SLICE sizes the budget.
- A far event on a large structure has a due tick of ≈ 1 core-s of work or more (c-dest F4).

**Follow-ups**

- ACCEPTANCE.md: restate DE-2 and DE-5 per slice; DS3 becomes "fully applied within K ticks"
  (c-eng E3).
- Measure fill, palette growth, `ExtractFragment` and N3 insertion rates (c-dest F14).

## Verification

- **B-DEST-1+ / B-EDIT-SLICE** (SYN §3.2): every meter ≤ cap every tick; main-thread edit
  ≤ 0.5 ms; PH-1 = 0; hash equality at 1, 2 and 4 workers; ticks to completion per profile.
- **B-FAR-DET-1** (c-dest F4): DS6 and a cascading collapse with injected random I/O and
  generation latency at 1/2/4 threads give identical per-tick hashes; due-tick misses reported.
- M1 exit gate (1) (10⁶ random `EditOp`s vs reference); M2 exit gate (5) (this ADR plus DE-2
  meters under DS1–DS6 for geometry-only edits).

## Supersedes / Related

- Supersedes 01 §6.6 / 03 §6.1 step 1 atomic per-tick apply for large ops; 05 §6.3 far-edit
  waiting; 05 S7 as worded.
- Related: 0002 (R1), 0006 (epochs, dirty sets), 0007 (windows), 0012 (BCG and L0), 0018 (fixed-latency jobs).
