# ADR 0007: `LodPolicy`, focus points and `SimProfile` windows

- **Status:** Accepted (D20, D2 window rules). Far-field representation (O2) is **Proposed —
  default clipmap LOD bricks in force until B-FAR**.
- **Date:** 2026-12-15
- **Decides:** D20; the focus-point and window part of D2 and ruling R1; O2 default.
- **Contract crate:** `vx-lod` (frozen at end of M1).

## Context

- **LOD conventions disagree** (c-gpu M5). 01 and 05 use θ = 60°/1440 = 0.727 mrad on every tier
  and r₀ = s₀/(qθ), q = 2 / 1 / 0.5, giving LOD0 hand-off at 17.2 / 34.4 / 68.8 m. 02 uses its
  internal resolution and gets 7.8 / 23.4 / 31.2 m. Resident bytes scale with levels × r₀², so
  the world-VRAM budgets differ by 3.8× (LOW), 1.85× (MID) and 3.5× (HIGH) [EST c-gpu M5].
  04's VSRC bound uses 02's convention, so GI and geometry budgets assume different worlds.
- **Camera in the simulation** (c-eng E1). 03 prioritised structural work by "distance to camera"
  and activated water, granular and fire "near the camera"; 03 §4.7 set fragment size by distance
  "beyond ~20 m". Headless replays, spectator and debug cameras, and VXP `render.capture{camera}`
  move or remove the camera, so a screenshot could change which bonds fail.
- **Per-tier simulation windows.** 05 sizes the LOD0 simulation window at 96 / 128 / 192 m square
  per tier (140–250 / 250–440 / 560–1,000 MB uncompressed) [EST r05 §4.6]. It is as large as the
  render LOD0 disc (MID 16,384 m² against 14,870 m²) and both drive LOD0 generation; how much LOD0
  physics touches is unmeasured [c-skep H5].
- **Gameplay queries.** A gameplay light ray can leave the simulation window into data whose
  residency depends on the camera, GPU feedback and pool pressure (c-eng E10).
- **Far field (O2).** 01 proposes a deduplicated DAG beyond LOD0; 02, 05 and c-gpu prefer one brick
  format at every clipmap level (one kernel, trivial edit propagation). Materials take 32–97% of
  SVDAG+material bytes [MEAS r01]. Coarse LODs are generated directly at 5.5–8.7× lower cost per
  m² per level [MEAS r05].

## Options considered

| Question | Options | Evidence | Chosen |
|---|---|---|---|
| LOD ownership | per-subsystem conventions; **one `LodPolicy`** | 1.85–3.8× budget disagreement [EST c-gpu M5] | **One policy in `vx-lod`** |
| Simulation range driver | camera; **simulation-owned focus points** | camera leaks into state (c-eng E1) | **Focus points** |
| Window size | per tier (05); **per game/world in `SimProfile`** | R1; per-tier windows change outcomes | **`SimProfile`** |
| Far field | two-tier DAG (01 N5); **clipmap bricks** | SYN §2.2 | **Clipmap (Proposed)** |

## Decision

### 1. `LodPolicy` (D20; c-gpu M5)

- One `LodPolicy { internal_res, vfov, px_per_voxel_at_handoff, window_shape (full | annular),
  hysteresis }` plus the clipmap ring math (ring k at voxel size 2.5·2ᵏ cm, toroidal addressing).
- The renderer, streaming, lighting, audio and the budget tables all read it; no subsystem
  computes its own hand-off distance.
- `LodPolicy` is a presentation parameter: tier presets choose its values (R1 allows this).
- Rendering rules owned here: a ray starts at the finest LOD whose ring contains the sample point
  and continues into coarser rings with dithered transition bands (01 §6.5). Interior bricks of
  shell-only LODs read as uniform solid, never empty (c-gpu L4).

### 2. Far field (O2, Proposed)

Default: clipmap LOD bricks in the B8P format (ADR 0005) at every level. B-FAR rule (01,
pre-registered): adopt the DAG only if it is ≥ 2× smaller at equal ray cost on W-TG-L and W-CITY
at LOD ≥ 3 (GPU confirms).

### 3. Focus points (D2; c-eng E1)

- A focus point is simulation state: player entities, gameplay anchors, AI agents and active
  events. The list is ordered deterministically (by id).
- Every simulation decision that used "distance to camera" uses distance to the nearest focus
  point: structural priority, field activity, fragment LOD, bake priority.
- The render camera is not an input to `vx-sim` (crate-graph test, ADR 0003).

### 4. `SimProfile` windows (R1)

- The simulation window (shape and radius around each focus point), the field-activity radii and
  any simulation LOD distances are `SimProfile` values: fixed per game and world, recorded in saves
  and replays, never derived from the tier, the camera, load or wall-clock time.
- The window is a residency requirement with top priority (ADR 0006 §5). Simulation never reads a
  brick outside its window or a PENDING brick; touching one forces its generation first (D13).
- Simulation-visible queries (gameplay light level, line of sight) clamp rays to the simulation
  window and use a deterministic far term beyond it (sky visibility from the world plan's height
  field), are rate-limited, cached per cell and metered (c-eng E10).
- 05's per-tier window sizes (96 / 128 / 192 m) become capacity figures only. The default
  `SimProfile` window for the flagship game is not yet chosen (c-eng E1 recommends one profile
  sized for LOW; open, README). Settled by ADR 0019 L5: the default profile is sized for LOW
  capacity, and its window is 05's LOW figure, 96 m. L5 calls it a radius; 05 §4.6 uses 96 m as
  the side of a square window (96² m² × 1,600 columns/m² gives its 140–250 MB). ADR 0020 §12
  settles the shape: a square of side 96 m, ±48 m around each focus point.
- The render LOD0 window is a `LodPolicy` value and may differ from the simulation window.

## Consequences

**Positive**

- One set of LOD numbers for VRAM, intake and GI budgets.
- Replays, agent sessions and saves are portable across tiers and camera paths.

**Negative**

- HIGH cannot simulate a larger window than the profile allows; its extra cores shorten wall time
  and fund presentation (c-eng E1).
- Simulation and render LOD0 windows can both require LOD0 generation (c-skep H5); O3
  (ADR 0009) must account for both.

**Follow-ups**

- Re-derive 05/07 world-VRAM and 04 VSRC budgets from one `LodPolicy` per tier (B7 / B-RES sweep).
- Choose the default `SimProfile` window (owner decision with B-TICK and B-STR-2 data). Settled
  by ADR 0019 L5 (96 m, the LOW figure); a game may record a larger profile.

## Verification

- **B-DET-2** configuration (i) (c-eng E1): no camera, a different camera path, and 20
  interleaved `render.capture` calls give identical hash lanes.
- **B-L15** camera-swap replay (c-eng E10): identical gameplay light answers.
- **B-RES / B7** (c-gpu M5): resident bytes against FLIP error to a supersampled reference per
  `LodPolicy` sweep.
- **B-FAR** (SYN §3.2) for O2.
- M1 exit gate (5): `vx-lod` frozen.

## Supersedes / Related

- Supersedes 01/05 and 02 hand-off conventions; 03's camera-relative priority and activity; 05's
  per-tier simulation window as a simulation input.
- Related: 0002 (R1), 0005, 0006 (residency), 0009 (O3), 0010 (far edits), 0014 (VSRC budgets).
