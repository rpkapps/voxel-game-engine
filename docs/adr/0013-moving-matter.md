# ADR 0013: Moving matter (water and granular)

- **Status:** Proposed — **no render representation is chosen; O12 is decided by B-MM-1 and
  B-FL-1 on DS7 and DS9 (M4 exit gate 8)**. SYNTHESIS gives no default and requires an ADR
  before any water rendering. The simulation-side contract in §2 is in force now.
- **Date:** 2026-12-15
- **Decides:** O12 rule; the simulation-side contract for moving matter; the ban on water
  rendering until O12 is decided.
- **Crates:** `vx-fields` (simulation), `vx-epoch` (field slices), `vx-render` (render path, later).

## Context

- **Simulation methods are decided** (D29, ADR 0015): integer granular cellular automaton on 10 cm
  cells (counts 0–64 voxels per material); integer virtual-pipe water on 10 cm columns, measured
  at 8.3–10.7 ns per column-step, exactly volume-conserving over 400 steps, with identical state
  hashes [MEAS r03 §4.4]; a 3D integer water CA for falling and enclosed water (≈ 15–30 ns per
  active cell [EST r03]).
- **No representation contract with rendering and lighting** (c-dest F12, c-gpu M8):
  - flowing sand has no render path and no GI tiles; written through to the world at 30 Hz it
    triggers inserts (ADR 0008), chunk rewrites and history loss (ADR 0006) continuously;
  - 01 plans a per-voxel `u8` fluid plane while 03 simulates water on 10 cm columns: a 64×
    resolution mismatch;
  - `vx_trace` does not see a separate plane; water needs either a second structure in the inner
    loop (+1 fetch per brick where fluid exists) or a raster/heightfield pass with its own depth;
    neither is budgeted. 04 assumes water reflection and refraction rays.
- **Upload pressure.** Fluid heights for 64 × 64 m at 10 cm × 2 B ≈ 0.8 MB per 30 Hz tick
  [EST c-gpu M10].
- **CPU cost.** Water on 64 × 64 m at 10 cm every second tick: 3.4–4.4 core-ms per even tick;
  a 100 × 100 m flood: 8.3–10.7 per even tick [EST c-skep H2 from MEAS r03 rates].
- **Workloads.** DS7: dam breach, a 100 × 100 m lake, 10⁶ active columns, 60 s; DS9: sand
  avalanche with 10⁴–10⁵ active 10 cm cells, 30 s (SYN §3.1, c-skep).
- **GPU budget.** "Particles, water surface, smoke" has 1.0 / 1.2 / 1.0 / 0.5 ms [ALLOC SYN §5.2],
  with no derivation (c-gpu M8).

## Options considered

| Option | Source | Expected strengths | Expected risks |
|---|---|---|---|
| (a) Surface heightfield (clipmap) traced or rastered as a separate primitive, merged by depth; brick edits for settled matter | c-gpu M8 ("likely cheapest") | small upload (heights only); no world inserts while flowing | refraction/GI integration; overhangs and caves need multi-layer columns |
| (b) Separate moving-matter layer with its own sparse bricks, written back to the world only at settle | c-dest F12 | one voxel look for sand; history of the world untouched while flowing | a second structure for rays; layer upload volume |
| (c) Particles for flow, voxels at rest | SYN §2.12 | cheap visual flow | particle–voxel hand-off; GI for particles |

## Decision

### 1. O12 rule (pre-registered, SYN §2.12)

Choose the option with the lowest per-tick upload bytes that holds the per-tick field meters under
cap and PH-1 = 0, measured by B-MM-1 and B-FL-1 on DS7 and DS9 (with render-delta accounting:
bricks dirtied per second and bytes per second, c-dest F12).

### 2. Simulation-side contract (in force now)

- Moving water and granular matter live in `vx-fields` planes owned by the simulation, not in the
  B8P geometry stream (01 §6.9).
- Granular cells write voxels back to the world only when settled (03 §6.5), through `EditOp`s
  (ADR 0010), so the mass ledger stays exact.
- Field state reaches presentation only as epoch field slices with dirty ranges (ADR 0006 §6);
  each simulation→GPU field stream has a work meter and an upload share (c-gpu M10).
  Amended by ADR 0021 §3: field slices are a keyed part, later-wins per (field, tile) with dirty
  ranges ORed; the layout comes with O12.
- Field activity is bounded by `SimProfile` windows around focus points (ADR 0007), never the
  camera (R1).
- Field sub-stepping is sliced evenly over its period so the per-tick peak stays ≤ 1.25× the
  average (c-skep H2; B-TICK rule).

### 3. Until O12 is decided

- No water surface or flowing-granular render path is implemented.
- Debug views may visualise field planes (e.g. column heights as colour) for tests.

## Consequences

**Positive**

- The render path is chosen on measured upload and meter data, not by default.
- Simulation work (`vx-fields`) proceeds independently.

**Negative**

- Water and flowing sand are invisible in the game until M4's decision and the following render
  work.
- The 1.0–1.2 ms GPU allocation for particles/water/smoke stays unvalidated.

**Follow-ups**

- After the decision: the chosen path's interaction with VSRC (ADR 0014), audio (splash events,
  ADR 0016) and persistence of field planes (ADR 0017).
- c-gpu M8 suggests a dam-break and a river in B6 for upload bytes and step counts.

## Verification

- **B-MM-1 / B-FL-1 / B-GR-1** (SYN §3.2) on DS7 and DS9: upload bytes per tick, field meters
  ≤ cap every tick, PH-1 = 0 (M4 exit gate 8).
- Real-GPU ms for the chosen path in M8 (PF-1..5 with SC5 "water and fire").

## Supersedes / Related

- Supersedes 01 §6.9's per-voxel fluid fill plane as the water representation.
- Related: 0006 (epochs), 0010 (write-back edits), 0014 (lighting of water), 0015 (fields),
  0017 (persistence of planes).
