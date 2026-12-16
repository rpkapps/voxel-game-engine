# ADR 0014: Lighting architecture

- **Status:** Accepted (D24, D25, D26). Open questions run on defaults, each **Proposed — default in
  force until its experiment decides**:
  - O6 history validation: per-`BrickId` generation, until B-HIST-1 (M5);
  - O8 low-sun shadows: sun depth map plus traced shadow rays near the camera, until B-L5 / B-L8
    (counts M5, ms M8);
  - O9 VSRC pages: 04's page per brick with size classes, until B-L14 (M5);
  - O11 HIGH GI add-on: none (VSRC only), until B-L15+ (M8).

  SYNTHESIS states explicit defaults for none of these four; the defaults above are read from SYN
  §0 item 4 (O8), D24 and the O11 rule (O11), and the reports' current designs (O6, O9). They need
  the lead's confirmation. Confirmed as interim defaults by ADR 0019 L1. §8 is superseded in
  part, by addition, by ADR 0023 (§5, §6, §6.1): a look transform after AgX with region LUT
  blending, depth of field with per-camera presets and dithering, all presentation-only; one
  cloud transmittance map for every consumer, the path tracer included (GX-14); local lights
  in-scatter in the froxels.
- **Date:** 2026-12-15
- **Decides:** D24–D26; D18 for lighting; O6, O8, O9, O11 defaults and rules.
- **Crate:** `vx-light`.

## Context

- 80–92% of cosine-weighted rays from a surface hit geometry within 25 cm in natural 2.5 cm scenes
  (8–24 cm mean hit distance) [MEAS r04]: a surface-attached cache fits; probes are blind at that
  scale.
- Distinct VSRC tiles hit by primary rays: 0.008–0.07 per hit pixel; 04's visible-tile bound holds
  with a 4–30× margin at MID and HIGH [MEAS c-gpu E1].
- **New-tile demand from motion** [MEAS c-gpu E4]: LOW riding at 20 m/s uses 85–103% of 04's 4k
  per-frame cap before off-screen tiles and destruction; a camera cut needs 35 k (LOW) or 72 k
  (MID) tiles at once.
- **Low sun** [MEAS c-gpu E2]: sun rays at 3° cost 1.77× (terrain), 1.58× (forest) and 4.8× (city)
  the SIMD32 lane-steps of 35°; city at 3° costs 1.77× the whole primary pass.
- **Page granularity** [MEAS c-gpu E6]: page-per-brick allocation is 1.2–6.6× the visible tiles;
  MID terrain needs ≈ 0.9 M entries with 04's ×2 for off-screen hits, ≈ 84% of a 2²⁰ pool [EST
  c-gpu L2].
- **History under continuous edits** (c-dest F6): one changed voxel bumps a 20 cm brick's
  generation (≈ 8.8 k pixels face-on at 2 m, 1080p [EST]); fire and granular write-back keep
  bricks changing every few ticks.
- **Thin shells** (c-dest F10): a (4³ cell, face) tile mixes both sides of a wall 1 voxel thick at
  2 of 4 offsets, and 2 voxels thick at 1 of 3 offsets [EST c-dest F10, geometric]; destruction
  produces such shells.
- **Cost.** Lighting + atmosphere + post ≈ 3.5–3.7 / 4.9–5.3 / 5.1–5.4 ms (LOW / MID / HIGH)
  [EST r04]; passes missing from that total add ≈ 0.2–1.2 ms [EST c-gpu M6]. HIGH lighting does
  not fit HIGH-120's ≤ 3.0 ms [EST r04, ALLOC r07]. Lighting VRAM ≈ 95 / 200 / 640 MB [EST r04].
- **Tier forks.** 04 §6.6 uses different algorithms per tier (clustered / RIS-temporal / ReSTIR DI;
  corner AO / short rays; VSRC-only / half-res final gather / full ReSTIR GI). D18 requires one
  algorithm per feature scaled by parameters (c-eng E7).

## Options considered

| Question | Options | Evidence | Chosen |
|---|---|---|---|
| Diffuse GI backbone | voxel cone tracing; LPV; DDGI; ReSTIR GI alone; **VSRC** (04) | VCT leaks through 20 cm walls and needs ≈ 1 GB [r04]; probes blind at 8–24 cm hit distances [MEAS r04] | **VSRC on every tier** (D24) |
| Update caps | fixed 4k / 12k / 40k for everything; **destruction caps kept, new-tile cap sized by speed** | 85–103% at 20 m/s on LOW [MEAS c-gpu E4] | **D25** |
| Low-sun shadows (O8) | depth map only; **traced rays inside a near radius + map beyond**; horizon-angle map | 1.6–4.8× cost at 3° [MEAS c-gpu E2] | **Near rays + map (Proposed)** |
| History validation (O6) | **per-brick generation**; per-4³-block generation (8 B per brick); per-voxel re-test | c-dest F6 | **Per brick (Proposed)** |
| Page granularity (O9) | **page per brick** (04); 4³ / 8³ / 16³-tile pages; visible-direction pages (c-gpu L2) | 1.2–6.6× over-allocation [MEAS c-gpu E6] | **Page per brick (Proposed)** |
| HIGH add-on (O11) | **VSRC only, more rays**; ReSTIR GI into VSRC; Split Radiance Cascades | SRC 8.6–11.5 ms on an RTX 3080 Laptop [READ r04] | **VSRC only (Proposed)** |

## Decision

### 1. VSRC (D24; 04 §6.3)

- One entry per (exposed 4³-voxel cell, face direction) per LOD: a 10 cm tile at LOD0,
  10 cm·2ˡ at LOD l.
- Entries are factorised: bounce irradiance (RGB9E5), sky visibility (L1), time-filtered sun
  visibility, near-field visibility, sample count, flags, last use. Sun, sky and weather changes
  apply in the same frame; only the bounce term lags.
- Tiles are refreshed by short cosine-ray gathers that read the cache at their hits (infinite
  bounces). Secondary-ray hit shading:
  `L_o = emission + albedo/π · [E_sun · cosθ · sun_vis_tile + sky_irradiance(sky_vis, skySH) + e_bounce]`.
- Pages are keyed by `BrickId` and validated by generation (ADR 0006), not by pool slot.
- Air probes (a small clipmap) light media, particles and moving bodies.
- Deterministic ordering in GPU-side lists: sort by (priority, Morton key) (04 §6.1).

### 2. Update caps (D25)

- Edit-dirty tile caps stay at 04's 4k / 12k / 40k per frame (LOW / MID / HIGH).
- Streaming-new tiles get a separate cap of ≥ 1.3× the B-L14 p99 demand at the tier's maximum
  traversal speed. That speed is ST-1's 40 m/s on every tier (ADR 0019 L8); on LOW the cap is at
  risk and is not relaxed (ADR 0022 L37).
- New tiles are seeded from the parent-LOD tile (c-gpu M3) or neighbouring tiles of the same
  direction (04).
- Light-change regions from the epoch (ADR 0006) are processed first. Excess waits; frame time
  does not grow. Amended by ADR 0021 §3, C7: `vx-light` derives them from the transition
  `vx-render` switches to.

### 3. One algorithm per feature (D18)

- Every lighting feature has one algorithm on all tiers; tier presets change parameters only
  (rays per tile, pool size, resolution, reservoir or candidate count). HIGH-120 uses MID-class
  VSRC parameters.
- 04 §6.6's per-tier forks are not adopted as written. The single algorithm for direct many-light
  sampling, micro-visibility and the final gather is chosen by B-L6 / B-L7 per D18; c-eng E7's
  example is RIS with M = 2…32 for direct light. This choice is open (README). Deferred by
  ADR 0019 L28 to the start of M5: the B-L suite picks one algorithm per lighting feature.
  ADR 0022 L38 restates it: at the start of M5 the choice uses B-L7 (quality against the
  path-traced reference, on lavapipe), per-pass work counters (counts, not timings) and B-L4+ as a
  leak gate; B-L6's real-GPU timings (M8) can revise it by ADR.

### 4. Shadows (D26, O8 default)

- A GPU sun depth map (dirty-rect partial re-trace) serves distant surfaces, froxels and particles.
- Traced sun shadow rays through `vx_trace` are used within a near radius.
- O8 rule (SYN §2.8): the traced radius is the one at which p99 shadow-ray cost stays ≤ 0.6 ms on
  LOW at a 3° sun; everything beyond comes from the map. c-gpu M2's variant (map first, rays only
  at penumbra or disagreement texels below ≈ 15°) is a B-L8 candidate.

### 5. History validation (O6 default)

- Per-`BrickId` generation. Rule (SYN §2.6): choose the coarsest granularity whose FLIP error is
  ≤ 1.1× that of voxel validation and whose rejected history is ≤ 2× the voxel level, on DS10 and
  DS5 (B-HIST-1, lavapipe, quality only).

### 6. Page granularity (O9 default)

- 04's page per brick, size classes 4 / 8 / 16 / 32 / 48 entries, LRU eviction. Rule (SYN §2.9):
  the smallest page whose allocator operations per frame stay ≤ 2,000 p99 [ALLOC] with the lowest
  p99 of allocated ÷ visible tiles, on SC1–SC5 plus a ride at 20 m/s (B-L14).

### 7. HIGH GI add-on (O11 default)

- VSRC only with more rays per tile. Rule (SYN §2.11): an add-on is adopted only if it improves
  FLIP by ≥ 20% at equal GPU time on HIGH (B-L15+).

### 8. Atmosphere, post, materials (D26; 04 §1)

- Hillaire LUT sky and aerial perspective; Nubis-style cloud layer; froxel fog fed by height-fog
  layers, local volumes and simulation dust and smoke from the epoch; AgX tone mapping with
  histogram exposure and energy-conserving bloom.
- Materials: a 16-bit material table of PBR parameters, no textures; per-voxel variation from a
  position hash.

### 9. Gameplay light (D26)

`gameplay_light_level` is computed on the CPU from simulation data, with rays clamped to the
simulation window and a deterministic far term (ADR 0007 §4). Gameplay never reads GPU lighting.

## Consequences

**Positive**

- One GI cache for all tiers; destruction raises latency, not frame time.
- Direct light (sun, emitters) reacts in the same frame as an edit.

**Negative**

- Budgets: 3.6 / 5.1 / 5.4 / 3.0 ms [ALLOC SYN §5.2] exclude ≈ 0.2–1.2 ms of passes [EST c-gpu
  M6]; MID's 0.6 ms reserve may be consumed.
- Four open questions keep code paths provisional until M5/M8.

**Follow-ups**

- **Thin shells** (c-dest F10, not addressed by SYNTHESIS): B-L4+ leak suite (1–3-voxel walls at
  every sub-cell offset) with target interior/exterior irradiance ratio < 10⁻³. If it fails, key
  tiles by (cell, direction, air-side component) (c-dest F10). Open (README). Deferred by
  ADR 0019 L28 to the start of M5; B-L4+ first runs in M5 (ADR 0019 L4).
- Name the single algorithm per lighting feature (§3).
- Path-traced golden references (the cinematic path tracer, 04 §6.6) have unbudgeted cost
  (c-eng E15).
- Water lighting waits for ADR 0013.

## Verification

- **B-L-correctness**: furnace and energy tests ≤ 5% mean error against a path-traced reference
  after convergence; GX-5 frame counts on lavapipe (M5 gates 1–2).
- **B-L5 / B-L8 / B-L14** decide O8 and O9 provisionally (M5 gate 3); **B-HIST-1** and
  **B-SMOOTH** decide O6 and O7 (M5 gate 4).
- **B-L6** (≤ 3.6 / 5.1 / 5.4 ms; HIGH-120 ≤ 3.0 ms) and **B-L15+** on real GPUs (M8).
- **B-L15** camera-swap replay for gameplay light (ADR 0007).
- **B-L7** quality of each candidate against the path-traced reference, on lavapipe (M5; ADR 0022
  L38), with B-L4+ as a leak gate.

## Supersedes / Related

- Supersedes 04 §6.3's slot-keyed `light_page`, 04 §6.5's fixed dirty radius as the only cap
  rule, and 04 §6.6's per-tier algorithm forks (pending §3).
- Related: 0006 (identity, epochs), 0007 (LodPolicy), 0008 (traversal), 0011 (kernel rules),
  0013 (water), 0015 (dynamic bodies in secondary rays, O5).
