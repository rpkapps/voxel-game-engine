# ADR 0015: Physics and destruction architecture

- **Status:** Accepted (D29, D30, rigid bodies, fields, fracture, ledger). Open questions run on
  interim positions, each **Proposed — in force until its experiment decides**:
  - O5 dynamic bodies in secondary rays: overlay (no body BVH), until B-BODY-1 (counts M4; ms M8);
  - O10 debris bake policy: 03's policy (bake sleeping bodies under a per-tick voxel-write budget),
    until B-BAKE+ (M4 exit gate 7).

  SYNTHESIS states no default for O5 or O10; these interim positions (O5: the rule's fallthrough
  option; O10: 03 §6.1 step 8) need the lead's confirmation. Confirmed as interim defaults by
  ADR 0019 L1; L2 confirms that bake rules may depend only on simulation state.
- **Date:** 2026-12-15
- **Decides:** D29, D30; O5 and O10 rules and interim positions. (D27, D28: ADR 0012.)
- **Crates:** `vx-rigid`, `vx-fields`, `vx-struct` (fracture, N3 bake), `vx-sim`.

## Context

- **Rigid bodies.** 03's estimate: ≈ 3 µs per body with one manifold, ≈ 7 µs in a pile; at 40% of
  03's per-tier physics budget that is ≈ 450 / 900 / 2,300 active bodies [EST r03 §4.7]. All
  core-ms are this-VM units until CAL-1; c-skep §2.3 found the bit-plane moments cost +44% on
  `x86-64-v3` vs `native`.
- **Fields.** Integer virtual-pipe water: 8.3–10.7 ns per column-step, exact volume over 400 steps,
  identical hashes [MEAS r03]. Granular CA on 10 cm cells: ≈ 10–20 ns per active cell-step [EST
  r03]. Fire air grid: ≈ 50 ns per cell-step [EST r03]; 03 gives 10 Hz in §4.6 and 15 Hz in §6.1
  and §6.5 (c-skep L2).
- **N3 bake** [MEAS c-dest §2.2]: exact per-material counts in every case; 0.547–0.749 µs per
  voxel at S = 4 (119–158 ns at S = 2); ≈ 6.8–9.4 core-s for the DS4 building (12.49 M voxels)
  [EST c-dest F5 from MEAS]. At 03's LOW row (1.2 core-ms per frame for BCG + L0/L1 + bake) that
  is 95–130 s on LOW [EST c-dest F5]. Bakes leave stray components (0–4 per 30 cm fragment, 89–102
  per 1.36 M-voxel slab at S = 4) and change the material of 3–7% of voxels [MEAS c-dest].
- **Bodies in secondary rays** (c-gpu F3, c-dest F8): 02 proposed per-sector entity lists in
  world AADFs, 04 a per-frame 5–10 cm occupancy overlay; neither was costed at collapse scale.
  A sun ray through a debris cloud tests ≈ 140 OBBs, ≈ 5× a base ray; +0.8–1.2 ms on MID if 30% of
  sun rays cross the cloud [EST c-gpu F3]. The overlay over a 100 × 100 × 30 m region at 10 cm is
  ≈ 37.5 MB and ≈ 1 ms on a GTX 1060 [EST c-gpu F3]. A 7.2 k-fragment collapse leaves thousands
  of unbaked resting bodies for 10–30 s on LOW [EST c-gpu F3].
- **R1.** c-gpu F3 recommends prioritising bakes by screen area and raising bake priority when the
  proxy count exceeds a cap; O10's second candidate uses a "visibility class". Both make a world
  edit (the bake) depend on presentation, which R1 forbids.

## Options considered

| Question | Options | Evidence | Chosen |
|---|---|---|---|
| Rigid solver | PGS; XPBD; **TGS-Soft** (Box2D v3 style) | 03 §3.3 | **TGS-Soft, 4 substeps** (D29) |
| Body collision | convex decomposition; **voxel point shells** | world point query 19–25 ns [MEAS r01] | **Point shells** (D29) |
| Granular | DEM (≈ 190 ms per m³ [EST r03]); MPM (GPU float); **integer CA** | exact, integer | **Integer CA, 10 cm** |
| Water | FLIP/APIC (drifts); **integer virtual pipes + 3D integer CA** | exact [MEAS r03] | **Integer** |
| Bodies in secondary rays (O5) | **overlay** (proxies for primary only; screen-space or VSRC approximation for shadows/GI; baked contact shadows); body BVH | c-gpu F3 | **Overlay (Proposed)** |
| Bake policy (O10) | **bake every sleeping component** (03); bake by size and class, rest granular or deleted with mass booked; bake lazily on first contact | c-dest F5 | **03's policy (Proposed)** |

## Decision

### 1. Rigid bodies (D29; 03 §6.3)

- A fragment is a local B8P sub-world (its own chunk/brick table in the shared pools) with a
  transform, mass properties from exact N2 moments, and per-material counts.
- Narrowphase: brick OBB vs brick AABB midphase; point-shell points (2.5 cm and 5 cm decimated)
  queried against the other body's occupancy; normals from the occupancy gradient; manifolds
  reduced to ≤ 4 points per patch; contacts keyed by voxel index for warm starting.
- Solver: TGS-Soft, 4 substeps, 1 solve + 1 relax iteration each; large islands coloured into
  batches in a fixed colour order. Speculative CCD (margin |v|·dt + 1 voxel), swept-sphere DDA for
  fast shards.
- Sleeping by island energy change below ε for 0.5 s; woken by any dirty brick overlapping the
  AABB.
- The active-body budget is a `SimProfile` value (R1). 03's 450 / 900 / 2,300 are capacity
  estimates for sizing the profile. ADR 0019 L5: the default profile's cap is 450 (the LOW
  figure).
- Contact events go to audio through the epoch.

### 2. Fracture (03 §6.5)

- Seeds from a deterministic blue-noise sequence seeded by hash(tick, structure, bond); cells by
  nearest seed under the material metric; fragment-size floor 4³ voxels; smaller cells become
  granular matter or cosmetic dust with mass booked in the ledger.
- Fragment-size rules use distance to focus points, not to the camera (ADR 0007).

### 3. Fields (D29; 03 §6.5)

- Granular: integer CA on 10 cm cells (u8 counts per material, 0–64), Margolus/checkerboard phase
  order; settled cells write voxels back via `EditOp`s (ADR 0013).
- Water: integer virtual pipes on 10 cm columns, multi-layer for caves; 3D integer CA for falling
  and enclosed water; coupling moves volume, never creates it.
- Fire: per-voxel u8 temperature and fuel; heat released into a 40 cm air grid with fixed-point
  advection, buoyancy and diffusion. Its rate (10 or 15 Hz) is a `SimProfile` value to be fixed
  (open, README). Settled by ADR 0019 L9: 15 Hz, one fire step every 4th tick.
- Sub-rate solvers are sliced evenly over their period (B-TICK: peak ≤ 1.25× average).
- GPU cosmetic effects (AVBD debris, MPM/FLIP spray) never feed simulation state (D1).

### 4. Mass ledger and conservation (D29; 03 §6.6)

| Quantity | Tolerance |
|---|---|
| Voxel mass per material | 0 (exact, all buckets) |
| Water and granular volume (1/4096 of a 10 cm cell) | 0 |
| Fuel → products | 0 |
| Mechanical energy | no numerical gain > 1% of the system's kinetic energy per simulated second in closed test scenes (B-RB-2); 03 §6.6's figure, not the gate: the gate is PH-2's ≤ 0.1%/s (ADR 0019 L11, below) |
| Heat | 0 drift beyond booked sources and sinks |

The ledger is checked every tick in debug builds and every 60 ticks in release builds (03 §6.1).
PH-1 = 0 is a CI gate.

The mechanical-energy row is 03 §6.6's tolerance. ACCEPTANCE PH-2 carries 07's stricter
"≤ 0.1%/s, never sustained" [ALLOC r07 §2.2], and 07 §8 item 7 lists this tolerance as an
owner question. Until the lead picks one, B-RB-2 reports against both; this ADR does not decide it
(README, open questions). Settled by ADR 0019 L11: the gate is ≤ 0.1% of system kinetic energy
per simulated second, never sustained; 03 §6.6's 1% is not used as the gate. If TGS-Soft cannot
meet it on B-RB-2, a new ADR records the measured figure and the choice.

### 5. N3 bake (D30) and O10

- Bake-back uses 01/03's N3 mass-conserving rasterisation (exact per-material counts).
- Interim policy (O10): sleeping bodies with low kinetic energy for 1 s are baked under a per-tick
  voxel-write budget (`SimProfile`, work units); rubble is flagged loose (03 §6.1 step 8).
- Bake priority and any size or class rule use simulation state only (body size, distance to
  focus points, age); never screen area, proxy counts or camera visibility (R1).
- O10 rule (SYN §2.10): the policy with the lowest p99 bake core-ms per tick that keeps PH-1 = 0
  and keeps ≥ 95% of visible debris mass as bodies within 10 ticks. ("Visible" is an evaluation
  measure only.)
- Remedies to test in B-BAKE+ (c-dest F5): shell-only supersampling, SIMD transform,
  support-preserving constraint, connectivity repair of strays, pose snapping, no bake for large
  fragments.

### 6. Bodies in rays (O5)

- Primary visibility: OBB proxies rasterised into the visibility buffer with a per-pixel march (P2,
  ADR 0011).
- Bodies are never registered in world distance fields (ADR 0008).
- Interim for secondary rays (O5): overlay; shadows and GI of bodies from a screen-space or VSRC
  approximation plus baked contact shadows. One owner: the renderer.
- O5 rule (SYN §2.5): body BVH if its p99 cost is ≤ 0.3 ms at the tier's body budget on MID;
  otherwise overlay.
- A renderer-side body LOD (splats for small debris, a proxy cap) is presentation only; it may not
  change bake decisions (R1).

## Consequences

**Positive**

- Exact mass and volume conservation across edits, fracture, fields and bake.
- Body count and bake behaviour are identical on every tier.

**Negative**

- Bake backlog after a large collapse lasts tens of seconds on LOW (c-dest F5, c-gpu F3) and keeps
  bodies as proxies meanwhile; the renderer must absorb it within its P2 budget.
- R1 removes c-gpu F3's screen-area bake priority; the proxy cost must be held by the
  presentation-side body LOD alone.

**Follow-ups**

- Fix the fire rate (c-skep L2). Settled by ADR 0019 L9 (15 Hz).
- Persistence of bodies, field planes, bond damage and pending jobs (ADR 0017, c-dest F7).
- Characters as per-bone rigid local grids (01 §6.10; 06).

## Verification

- **B-RB-1..3, B-CCD-1** (SYN §3.2): ≤ 7 µs per body in LOW units; 0 tunnelling at 40 m/s (M4 gate
  3).
- **B-FL-1 / B-GR-1 / B-FIRE-1** on DS7, DS8, DS9: per-tick meter ≤ cap; PH-1 = 0.
- **B-BAKE+** decides O10 (M4 gate 7); **B-BODY-1** counts here, GPU ms in M8 (O5).
- **B-DET-2** over DS1–DS10 (M4 gate 4); PH-1 = 0 over 10⁵ ticks (M4 gate 5).

## Supersedes / Related

- Supersedes 03's camera-distance rules (P9, §4.7), 02 P5's entity lists in world AADFs, and
  c-gpu F3's screen-area bake priority.
- Related: 0002 (R1), 0007 (focus points), 0008, 0011, 0012 (structure), 0013 (moving matter),
  0014 (lighting), 0016 (contact events), 0017 (persistence).
