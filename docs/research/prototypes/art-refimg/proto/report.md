# R-OI fidelity prototype: trees and models at 2.5 cm voxels

Date 2026-12-16. Cloud container of AGENTS.md §3 (4-core Xeon, no GPU). Throwaway research code,
not engine code: `/tmp/claude-0/s/285910156668/scratchpad/refimg/proto/` (outside the
repository; nothing was written to `/home/user/voxel-game-engine` or to the snapshot).

Question (owner): "if possible, the fidelity of trees and models". This prototype answers it with
counts from the engine's real storage code, renders from the engine's exact traversal, and
silhouette measurements made with the form study's unchanged tool. It reports **no timings of
any kind**. It does not judge taste: whether any variant reads as hand-crafted, cozy, or close to
the references is for the owner (§13).

**Revised after an independent check (2026-12-16).** The checker's findings
(`/tmp/claude-0/s/285910156668/scratchpad/refimg/check-form/report.md`, kept unchanged) that
concern this prototype (CF-2, CF-7, CF-9, CF-12 items 1 and 2, and the form-study corrections it
quotes: CF-1, CF-3, CF-5, CF-10, CF-11) were applied; §15 lists each with old and new values. The pre-check
report, sources and scripts are kept in `pre_check_v1/`. Silhouette numbers now carry px per
voxel and frame rows; new renders at 1080 and 1440 rows are in `out/fix/`.

Evidence tags: [MEAS R-OI] computed by a script (command in §11); [OBS R-OI] seen in an image,
with region x0,y0,x1,y1 in that image's pixels; [INF R-OI] inference; [DERIVED R-OI] arithmetic,
shown; [ASSUMPTION R-OI] assumption, with how to check it.

**Shading disclaimer.** Every render uses Lambert sun + constant ambient + one hard shadow ray +
per-voxel colour with raw face normals, box-filtered 3×3 supersampling, sRGB encode. This is a
geometry check only. It is **not** the planned renderer's shading (no GI, no translucency, no soft
shadows, no AO, no smoothing of normals, no grade, no TAAU, no DoF). All colours are generic
placeholders chosen for legibility, **not palette proposals**.

## 1. Inputs

| Input | SHA-256 (prefix) | Use |
|---|---|---|
| Snapshot of the repository at commit e02129e, `/tmp/claude-0/s/285910156668/scratchpad/refimg/snap` (read-only) | ADR 0020 `85b94018…`, ACCEPTANCE `3553d621…`, ARCHITECTURE `337eca68…` | crates vx-core, vx-voxel, vx-raycast, vx-image (path dependencies); contracts |
| ADR 0023 rev 3 `/tmp/claude-0/s/285910156668/scratchpad/rev3/0023-art-direction.md` | `e66fe6d4…` | §4, §5, §7, §8, §9 |
| ADR 0024 rev 3 `/tmp/claude-0/s/285910156668/scratchpad/rev3/0024-flagship-demo-sandbox.md` | `d80d5a66…` | §7 rules 4, 5, 10 |
| Form study report `/tmp/claude-0/s/285910156668/scratchpad/refimg/form/report.md` | `4c0002b7…` (pre-check `bb3ec4be…`) | advisory bands, reference silhouette numbers, blur sensitivity, stair-step calibration |
| `silhouette.py` 2.0 (unchanged) | `6a658152a5db260ecbf90aa69d3d5caae245f08c044486633704cacf5a63860b` | silhouette measurement; asserted by `sil_ours.py` before every run |
| `form/results.json`, `form/scripts/blur_sensitivity.py` | `f53fe776…` (pre-check `efeb8bb4…`), `55d20e79…` (pre-check `b785f5cc…`; output unchanged) | reference numbers; blur method (sRGB Gaussian stand-in) |
| Colour study `/tmp/claude-0/s/285910156668/scratchpad/refimg/colour/out/dof_cap.json` (mtime 09:38 UTC; the file does not say whether it is final) | `c00d644e…` (pre-check reading: `e3c28399…`, mtime 08:32) | proposed eye-level blur caps: near field (frame) R/H **0.003** (0.003–0.004 over its four variants; the pre-check reading had 0.004) and far field 0.002 (unchanged) |

- The input hashes were verified against the task's list before use (all OK). The corrected
  form report, results.json and the current colour file were read after the independent check;
  their hashes above are the versions this revision quotes.
- The reference captures behind the form and colour studies are YouTube-derived: re-encoded,
  chroma-subsampled, display-referred, with unknown grading and possibly rescaled. Every
  reference number quoted here inherits that limit: blur and edge roughness in the captures
  include the delivery pipeline's own blur (the colour study puts edges accepted as in focus at
  R/H 0.0011–0.0017).
- No reference image, crop, mask or overlay was copied, derived or written by this prototype.
  Every image under `proto/out/` is a render of our own generated geometry.

## 2. Method

- **Generators** (`src/tree.rs`, `src/models.rs`): deterministic, seeded with vx-core's `Rng`;
  geometry in integer voxel coordinates on a dense `u16` grid (`src/grid.rs`), then built into
  `vx_voxel::VoxelWorld::build(extent, &source)`, the M1 storage path.
- **Counts** (`src/counts.rs`): `VoxelWorld::stats()` plus a walk of the node chunks: voxels,
  surface voxels, occupied 8³ bricks split into full (inline uniform, mixed) and partial,
  B8P payload bytes and serialised chunk-blob bytes exactly as ADR 0020 §3–§4 encode them
  (16-B header, 128-B masks, `brick_ref` and `brick_id` per brick, payloads in 16-B granules),
  plus 8 B per chunk entry. Each object was counted at three placements (p0 chunk-aligned,
  p1 = +(3,5,6), p2 = +(6,2,3) voxels) because brick alignment changes the count.
- **LOD1/LOD2 (labelled fallback).** M1's `VoxelWorld` stores LOD 0 only (`brick()` panics on
  `lod > 0`, ADR 0020 §10). The prototype builds each coarser level on the dense grid with
  `vx_voxel::lod_parent` (ADR 0020 §9: occupied iff ≥ 2 of 8 children, majority material, ties to
  the smallest id) and stores it as a separate `VoxelWorld` whose cell is the LOD-k voxel, so
  LOD-k chunks are 64³ LOD-k cells as in ADR 0020 §12. Bytes are the same encoder's.
- **Renders** (`src/render.rs`): `vx_raycast::PinholeCamera` rays and `vx_raycast::cast`
  (mode B, equal to mode V) against the `VoxelWorld`; shadow ray with `Ray::from_point` from the
  exact hit point; PNG with `vx_image::png::encode8`. Each render also writes an AOV mask
  (255 foliage, 128 other: bark, ground, buildings; 0 sky) by majority over the 3×3 samples.
- **Silhouettes** (`scripts/sil_ours.py`): `silhouette.py` unchanged with `--mask`, radii D/64,
  D/32, D/16, D = **nominal** lobe diameter at the canopy centre (3.17 m / (7.601 m × θ)): 195 px
  on 540 rows (references: 190–200 px). The five lobes' apparent diameters span 154–260 px, the
  three nearer than the canopy centre 208–260 px [MEAS R-OI `scripts/lobe_apparent.py` →
  `out/fix/lobe_apparent.json`, nominal spheres; the ±7 % surface noise moves each outline by up
  to about that much] (CF-9). So the match to the references is approximate: the radii in px are
  slightly small against the nearer lobes.
- **Frame rows** (added after the independent check, CF-2): `--sil-rows N` renders the same
  silhouette views with the same camera at N rows (16:9), so D = 195 × N / 540 px and px per voxel
  at the canopy centre = 1.54 × N / 540: 3.08 at 1080 rows (MID's internal height), 4.10 at 1440
  (HIGH). The 540-row renders are reproduced byte for byte by the patched binary (§12).
- **Blur sensitivity** (`scripts/blur_ours.py`): the form study's stand-in (blur on 8-bit sRGB)
  with Gaussians and discs, two classifications (sky-hue colour rule like the form study's, and
  the blurred AOV indicator), then `silhouette.py` again. `--rows N` scales every kernel to the
  frame (Gaussians 0.54k / 0.92k / 1.84k px and discs R/H 0.002 / 0.003 / 0.004 × N px, k =
  N / 540) for the 1080- and 1440-row renders.
- **Memory** (`scripts/memory.py`): arithmetic on `counts.json` only.
- **No timings**: nothing was timed; no number here is a duration or a rate.

## 3. Variants

### Trees (one seed, 0x5EED7EE0; all three share the trunk, branches and lobe layout)

| | T0 (ADR 0023 §9 interim default) | T1 (small leaf cards) | T2 (large leaf cards) |
|---|---|---|---|
| Foliage | solid lobe volume, 3 tints | leaf cards 6 × 3 voxels (0.15 × 0.075 m), 1 voxel thick, 3 tints, on a solid core shrunk by a 9-voxel shell | leaf cards 12 × 5 voxels (0.30 × 0.125 m), 1 voxel thick, 3 tints, core shrunk by an 18-voxel shell |
| Leaves placed / targeted (buried skipped) | – | 37,741 / 52,778 (15,037) | 12,489 / 15,833 (3,344) |
| Voxels per placed leaf (mean) | – | 8.7 | 30.3 |
| Leaf / lobe length [DERIVED] | – | 0.15 / 3.17 = 0.047 | 0.30 / 3.17 = 0.095 |

- Leaf sizes are the low and high ends of the form report's advisory band (leaf length
  ≥ 0.15–0.30 m, ≥ 6–12 voxels, §7; measured lower bounds 0.15–0.26 m, §3.1; leaf/lobe 0.03–0.11;
  aspect 1.5–3); aspect here 2.0 (T1) and 2.4 (T2).
- Common structure [MEAS R-OI, `out/generators.json`]: 5 clumped lobes (one top, four ring),
  lobe diameter 3.17 ± 0.18 m, lobe / canopy width 0.49–0.52 (form band 0.4–0.7); trunk 3.5 m
  with flare: width 0.70 m at the ground over 0.50 m at 0.5 m height, flare 1.40 (band 1.3–1.5),
  7 shallow grooves (after the independent check, CF-10, the form report labels that band n = 1
  and defines it over the lowest 0.36 base widths, followed by a continuous taper of 3.5× over 1.09
  base widths on its one trunk; ours is measured over 0.71 base widths, and by `trunk_radius` in
  `src/tree.rs` it is an exponential flare with a 0.15 m e-folding height on a column that tapers
  only 1.46× over 3.5 m [DERIVED R-OI 9.5 / 6.5 voxels], so the two profiles differ and the 1.40 vs
  1.3–1.5 match is not like-for-like); quadratic-Bezier branches to each lobe, diameter 0.30 → 0.15 m, so every
  trunk and branch voxel part is ≥ 10 cm (ADR 0023 §9 principle); per-voxel colour variation by
  hash (±8 % albedo, `albedo_var`-like, computed at shading, not stored).
- **Size next to a human-scale house** [MEAS R-OI generators.json; DERIVED; ASSUMPTION]:
  height 9.05 m (T0), 9.13 m (T1), 9.18 m (T2); canopy 5.8–6.5 m wide, from 4.05–4.15 m to the
  top; trunk 0.50 m thick above the flare. That is about 5× a 1.8 m person and 4.3× a 2.1 m door
  (the form study's door anchor) [DERIVED]; the crown base (4.1 m) clears a ground-floor door and
  sits below the eaves of a two-storey house (about 5.5–6.5 m) [ASSUMPTION R-OI: typical storey
  height 2.7–3.2 m; check against ADR 0024's character and building data]; the tree top is about
  1.75× the top of the single-storey test building's roof in `roof_10m_lod0.png` (5.2 m)
  [DERIVED: 2.4 m wall + 2.76 m roof rise; 9.13 / 5.16 = 1.77]. A 9 m deciduous tree is a
  young-to-medium tree [ASSUMPTION R-OI: mature deciduous trees about 10–25 m; check against a
  forestry reference]. The lobes
  (3.17 m) fall in the form study's lower-bound range for ref1's lobes (≥ 2.9–3.3 m) [DERIVED].

### Models

| | Roof patch (ADR 0023 §4, ADR 0024 §7 rule 5) | Plaster wall corner (ADR 0024 §7 rule 4) |
|---|---|---|
| Geometry | 45° pitch, 13 courses × 12 voxels (0.30 m exposure), slope 3.9 m, width 4.5 m; tiles 2 voxels thick on a continuous 2-voxel deck; tile top a sawtooth with a 2-voxel step at each butt; 1-voxel head gaps; running bond | L corner: main wall 4.0 m, return 1.6 m, 3.6 m high, 0.60 m thick: plaster 2 + face stones 8 + rubble core + inner plaster 2 voxels; ashlar courses 16 voxels, bed joints at y ≡ 7 (mod 8), 1-voxel mortar; quoins alternate 0.80 / 0.60 m tall with faces 0.80 / 0.60 m |
| Variation | per-tile tint (3 ids), width jitter, butt offset jitter, 1-voxel protrusion on 37.8 % of tiles | per-stone tint (3 ids), block pitch 16–32 voxels, whole-stone plaster peel by value noise weighted to the base |
| Measured [MEAS R-OI generators.json] | 119 tiles; tile pitch 18.18 voxels (0.45 m), SD 1.14, CV 0.063; butt offset SD 0.095 course | 63 + 36 stones; block pitch 23.4 ± 5.5 voxels; exposed stone 0.118 of the visible wall (lower half 0.199) |
| Advisory band (form report §7) | tile width 0.40–0.55 m; CV 0.05–0.10; offset SD about 0.1 course; 12–14 courses | exposed stone 0.10–0.15, clustered at the base; quoins 0.45–1.0 m tall, faces 0.55–0.80 m |

- The peel threshold was **tuned once** to land in the band: 0.35 gave 0.252; a sweep of 0.5 /
  0.6 / 0.7 / 0.8 gave 0.118 / 0.083 / 0.081 / 0.049, and 0.5 was kept [MEAS R-OI, dry runs
  `--skip-trees --no-render --peel-thr X`; those outputs were deleted before the final run].
  Nothing else was tuned toward a reference number.
- Material ids follow ADR 0023 §8 item 3's bands: plaster 100 (finish band, below what it
  covers); leaves 4100–4102 below the canopy core 4110 and bark 4120; tiles 4200–4202 below the
  deck 4210; stones 4300–4302, quoins 4310–4311, rubble 4320; mortar 61440 (joint-filler band).

## 4. Counts (LOD0; vx-voxel B8P and ADR 0020 chunk blobs) [MEAS R-OI out/counts.json]

Bytes = serialised chunk blobs + 8-B chunk entries. Ranges are over placements p0, p1, p2.

| Variant | Voxels | Surface voxels | Occupied bricks (p0: full inline-uniform + full mixed / partial) | Bytes | B per surface voxel | Payload bricks by palette size 1 / 2 / 3 / 4 / 5–16 (p0) |
|---|---|---|---|---|---|---|
| T0 tree | 4,699,541 | 152,179 | 11,120–11,168 (6,886 + 540 / 3,706) | 443,936–449,944 | 2.92–2.96 | 3,526 / 704 / 16 / 0 / 0 |
| T1 tree | 3,626,551 | 455,849 | 11,586–11,601 (4,886 + 13 / 6,699) | 876,384–878,128 | 1.92–1.93 | 1,025 / 767 / 2,726 / 2,176 / 18 |
| T2 tree | 2,432,013 | 493,384 | 11,792–11,809 (2,709 + 5 / 9,095) | 1,016,448–1,019,576 | 2.06–2.07 | 1,892 / 2,278 / 3,846 / 1,074 / 10 |
| Roof 4.5 × 3.9 m | 155,871 | 55,866 | 759–1,010 (0 + 0 / 759) | 102,400–123,376 | 1.83–2.21 | 76 / 266 / 315 / 102 / 0 |
| Wall 4.0 + 1.6 m × 3.6 m | 767,616 | 80,474 | 1,512–2,199 (78 + 1,380 / 54) | 165,200–225,824 | 2.05–2.81 | 17 / 872 / 427 / 118 / 0 (p1: 49, p2: 93 bricks at 5–16) |

| Variant at LOD1 / LOD2 (p0) | Voxels | Bricks | Bytes | B per surface voxel | Bytes ÷ LOD0 p0 |
|---|---|---|---|---|---|
| T0 | 600,066 / 78,183 | 1,674 / 297 | 103,448 / 26,336 | 2.72 / 2.79 | 0.231 / 0.059 |
| T1 | 510,745 / 75,077 | 1,722 / 301 | 183,880 / 41,200 | 1.69 / 2.53 | 0.209 / 0.047 |
| T2 | 370,140 / 61,214 | 1,772 / 308 | 200,472 / 42,896 | 1.58 / 1.56 | 0.197 / 0.042 |
| Roof | 24,030 / 3,977 | 180 / 42 | 22,832 / 4,984 | 1.95 / 1.78 | 0.223 / 0.049 |
| Wall | 95,952 / 12,096 | 252 / 80 | 41,344 / 11,112 | 2.11 / 2.36 | 0.250 / 0.067 |

Readings:
- **Leaf cards cost about 2× a coarse foliage volume**: T1 +96 %, T2 +128 % bytes per tree over
  T0 (means 877,125 and 1,017,827 vs 447,133 B) [DERIVED]. The solid interior is almost free
  (full single-material bricks are inline, no payload); bytes follow the surface.
- **All variants are under ME-3's 3.0 B per surface voxel**; T0 is closest (2.92–2.96), because
  a smooth volume has few surface voxels per brick [MEAS]. r01's foliage scene measured 1.72
  bytes per surface voxel (ADR 0005's table, tagged [MEAS r01] there).
- **Palettes stay small**: 99.7 % (T1) and 99.9 % (T2) of payload bricks hold ≤ 4 materials
  (ADR 0023 §7's aim) [DERIVED from the histogram: 18 of 6,712 and 10 of 9,100 need 5–16].
- **Alignment matters for flat masonry**: the wall costs 165,200 B chunk-aligned and
  209,760 / 225,824 B at the two offsets (+27 % / +37 %) [MEAS]; trees vary by under 1.5 %.
- **LOD thickens leaf cards** (ADR 0023 §8 item 6's prediction, measured on foliage) [DERIVED
  from `material_voxels` in counts.json]: leaf volume, counted in LOD0-voxel equivalents
  (LOD1 × 8, LOD2 × 64), grows ×2.16 / ×3.97 (T1) and ×2.20 / ×4.40 (T2), while the core stays
  ×1.02–1.08.
- **Tint shares drift toward the smallest id at coarse LOD** (the ADR 0020 §9 tie rule): T1 leaf
  tints 4100 / 4101 / 4102 are 0.333 / 0.335 / 0.332 at LOD0, 0.371 / 0.334 / 0.295 at LOD1 and
  0.462 / 0.322 / 0.216 at LOD2; T2 at LOD2 0.391 / 0.334 / 0.275 [DERIVED].

### Per tree, per 100 trees, per hectare [DERIVED R-OI scripts/memory.py → out/memory.json]

| | T0 | T1 | T2 |
|---|---|---|---|
| Per tree, LOD0 (mean of p0–p2) | 0.447 MB | 0.877 MB | 1.018 MB |
| Per 100 trees, LOD0 | 44.7 MB | 87.7 MB | 101.8 MB |
| Per hectare at 200 trees/ha | 89.4 MB | 175.4 MB | 203.6 MB |
| Per hectare at 50 trees/ha | 22.4 MB | 43.9 MB | 50.9 MB |
| Added bytes per 2.5 cm column at 200 trees/ha (16,000,000 columns/ha) | 5.6 B | 11.0 B | 12.7 B |

- Density 200 trees/ha [ASSUMPTION R-OI: a closed-canopy woodland; with 6 m crowns (about
  30 m² each) it gives about 60 % canopy cover; check against a forestry stand-density table];
  50 /ha (parkland) is given for scale. Everything is linear in density.
- Each tree was counted alone in its own chunks (64–66 node chunks); neighbours sharing chunks
  would save only the per-chunk header and masks (152 B per chunk, under 1.2 % of a T1 tree)
  [DERIVED].
- ME-3 also caps resident geometry at ≤ 16 B per 2.5 cm column. Trees alone at 200 /ha add
  5.6 / 11.0 / 12.7 B per column, on top of terrain (r01: 7–16 B per column) [DERIVED; INF].

## 5. Memory shares (tier budgets, ARCHITECTURE §8.3 and ACCEPTANCE ME-1 to ME-3)

Pools: VRAM "World geometry and materials" 0.60 / 1.60 / 5.0 GB; RAM "World near field and
journal" 0.6 / 1.5 / 4.0 GB (LOW / MID / HIGH). GB = 10⁹ B (§8.3 does not say; 2³⁰ would lower
every share by 6.9 %).

**Residency model.** ADR 0020 §12 and vx-lod (snapshot) freeze `Full` rings: ring k is the cube
of LOD-k chunks `[c_k − R, c_k + R]³`, chunk side 1.6 m · 2ᵏ, and every ring holds its whole cube
(parents stay resident under finer rings). vx-lod's PROVISIONAL presets (vfov 60°, 1440 rows,
q = 2 / 1 / 0.5, h = 1) give R = 24 / 45 / 88, so ring 0 is a 78.4 / 145.6 / 283.2 m square and
each further ring is 4× its area. Trees in ring k = density × footprint [DERIVED].

| 200 trees/ha, all of each ring's footprint forested | LOW | MID | HIGH |
|---|---|---|---|
| Trees in ring 0 / 1 / 2 | 123 / 492 / 1,967 | 424 / 1,696 / 6,784 | 1,604 / 6,416 / 25,665 |
| T0: ring 0 (share of VRAM geometry pool; of RAM near-field pool) | 55.0 MB (9.2 %; 9.2 %) | 189.6 MB (11.8 %; 12.6 %) | 717.2 MB (14.3 %; 17.9 %) |
| T0: rings 0–2 (share of VRAM geometry pool) | 157.6 MB (26.3 %) | 543.7 MB (34.0 %) | 2,056.9 MB (41.1 %) |
| T1: ring 0 | 107.8 MB (18.0 %; 18.0 %) | 371.9 MB (23.2 %; 24.8 %) | 1,406.9 MB (28.1 %; 35.2 %) |
| T1: rings 0–2 | 279.3 MB (46.5 %) | 963.2 MB (60.2 %) | 3,644.1 MB (72.9 %) |
| T2: ring 0 | 125.1 MB (20.9 %; 20.9 %) | 431.5 MB (27.0 %; 28.8 %) | 1,632.6 MB (32.7 %; 40.8 %) |
| T2: rings 0–2 | 308.1 MB (51.3 %) | 1,062.5 MB (66.4 %) | 4,019.8 MB (80.4 %) |

- Rings 3 and beyond (LOW has 7 levels, MID 6, HIGH 5) were **not measured**. Rings 1 and 2 each
  add 0.67–0.94× of ring 0's bytes, because LOD-k bytes per tree fall 3.9–5.1× per level while
  the area grows 4× [DERIVED]. Whether that continues as LOD voxels approach tree size is
  not measured.
- At 50 trees/ha every figure is ÷ 4. A world where forest covers a fraction f of the ring
  scales by f [DERIVED].
- For comparison only, a disc of radius d₀ (17.2 / 34.4 / 68.8 m, ADR 0007's "LOD0 hand-off")
  would hold 18.6 / 74 / 297 trees and T1 would take 2.7 / 4.1 / 5.2 % of the VRAM geometry pool
  for LOD0. The ring cube holds 6.6 / 5.7 / 5.4× more LOD0 area than that disc, so memory
  statements must use the ring cubes (gap G8) [DERIVED].
- Roof and wall bytes are per patch (0.10–0.12 MB per 17.6 m² of roof, 0.17–0.23 MB per 20 m² of
  wall face); a per-hectare figure for a city needs a building-density assumption and is not
  given.
- **Brick sharing.** ADR 0020 does not provide it: serialised blobs must hold their payloads as
  one contiguous N2-ordered sequence and reject repeated `brick_id`s (§4); in a GPU pool,
  `brick_ref` indirection exists for per-brick copy-on-write, but no sharing rule (ownership,
  reference counts, write-through) is defined. ADR 0005 measured "B8P + brick dedup" but did not
  adopt it; ADR 0007 O2 keeps clipmap bricks. So sharing appears here **only as a labelled
  hypothetical**: identical payloads within one object (xxh64 + length) would cut payload bytes by
  4.2 % (T0), 1.2 % (T1), 1.0 % (T2), 23–36 % (roof) and 72–90 % (wall) [MEAS R-OI
  `HYPOTHETICAL_unique_payload_bytes`]. Within one tree, sharing is not a lever; across trees it
  would need instancing, which the world format does not have.

## 6. Renders (all under `/tmp/claude-0/s/285910156668/scratchpad/refimg/proto/out/`)

Camera: vx-raycast `PinholeCamera`, vertical FOV 60°, 3×3 supersampling (box filter), 2 render
threads. Eye positions are metres relative to the anchor: trees, the trunk base on the ground;
roof, the patch centre; wall, the outside corner at the ground. Yaw 0 looks along +z; pitch > 0
looks up. "px/voxel" is at the focus distance for the LOD shown. Each PNG has a `_mask.png`.

| File | Size | LOD | Eye (m) | Yaw, pitch | Focus (m) | m/px at focus | px/voxel |
|---|---|---|---|---|---|---|---|
| tree_T0_sil_lod0.png, tree_T1_sil_lod0.png, tree_T2_sil_lod0.png | 960×540 | 0 | (0, 6.60–6.61, −7.60), tree-only world | 0°, 0° | 7.60 | 0.01625 | 1.54 |
| fix/r1080/tree_T{0,1,2}_sil_lod0_r1080.png (added after the check, CF-2) | 1920×1080 | 0 | same as the 540-row view | 0°, 0° | 7.60 | 0.00813 | 3.08 |
| fix/r1440/tree_T{0,1,2}_sil_lod0_r1440.png (added after the check, CF-2) | 2560×1440 | 0 | same as the 540-row view | 0°, 0° | 7.60 | 0.00610 | 4.10 |
| tree_T0_eye6_lod0.png, tree_T1_eye6_lod0.png, tree_T2_eye6_lod0.png | 960×540 | 0 | (0, 1.7, −6) | 0°, +25° | 6 | 0.01283 | 1.95 |
| tree_T0_eye20_lod0.png, tree_T1_eye20_lod0.png, tree_T2_eye20_lod0.png | 960×540 | 0 | (0, 1.7, −20) | 0°, +8° | 20 | 0.04277 | 0.58 |
| tree_T1_eye20_lod1.png, tree_T2_eye20_lod1.png | 960×540 | 1 (5 cm) | (0, 1.7, −20) | 0°, +8° | 20 | 0.04277 | 1.17 |
| tree_T1_eye20_lod2.png, tree_T2_eye20_lod2.png | 960×540 | 2 (10 cm) | (0, 1.7, −20) | 0°, +8° | 20 | 0.04277 | 2.34 |
| tree_T0_builder_lod0.png, tree_T1_builder_lod0.png, tree_T2_builder_lod0.png | 1280×720 | 0 | (0, 9.89–9.91, −7.06) | 0°, −25° | 7.79 (canopy centre) | 0.0125 | 2.0 |
| roof_3m_lod0.png | 960×540 | 0 | (0, 1.03, −2.82) from the patch centre | 0°, −20° | 3 | 0.00642 | 3.90 |
| roof_10m_lod0.png | 960×540 | 0 | (0, 3.42, −9.40) | 0°, −20° | 10 | 0.02138 | 1.17 |
| wall_3m_lod0.png | 960×540 | 0 | (−0.93, 1.7, −2.30) | 40°, +5° | 3 | 0.00642 | 3.90 |
| wall_10m_lod0.png | 960×540 | 0 | (−5.43, 1.7, −7.66) | 40°, +3° | 10 | 0.02138 | 1.17 |

- The builder view is 1.25 cm per pixel at the focus on 720 lines: ADR 0023 §4's default builder
  preset (7.79 m at 60°, LOW's internal height). Here the 720 output lines stand for the internal
  resolution; the 3×3 supersampling is only this prototype's anti-aliasing.
- Equivalent distances [DERIVED: px scale ∝ H / d]: the 540-line renders at distance d show what
  a 1080-line frame shows at 2d (eye20 = 40 m on MID's 1080 lines, 53 m on 1440 lines).
- At the ring starts of vx-lod's presets a LOD-k voxel spans q = 2 / 1 / 0.5 px on 1440 lines
  (LOW / MID / HIGH). The LOD1 render (1.17 px per voxel) is inside that range; the LOD2 render
  (2.34 px) is a little coarser on screen than any preset's ring start (LOW: 2 px), so it shows
  slightly more than a ring's near edge would [DERIVED].
- The test ground ends at ±51.2 m; its far edge is the straight horizon in the builder and
  10 m views [OBS R-OI tree_T1_builder_lod0.png 0,185,1280,210].
- The eye6 views cannot frame the whole canopy from 6 m at eye height: the frame top is 55°
  above the horizontal [DERIVED: pitch 25° + half of the 60° FOV] and the nearest lobes reach
  above it, so the canopy is cut at the top edge [OBS R-OI tree_T1_eye6_lod0.png 230,0,700,20].
- Zoom crops of our own renders (nearest neighbour) are in `out/zoom/` and `out/fix/zoom/`;
  silhouette overlays in `out/sil/` and `out/fix/r{1080,1440}/sil/`; blur variants in
  `out/blur/` and `out/fix/r{1080,1440}/blur/`.
- The 1080- and 1440-row silhouette renders reuse the 540-row camera (eye, yaw, pitch, FOV,
  3×3 supersampling); only the frame size changes [MEAS R-OI out/fix/r{1080,1440}/renders.json].
  A control run of the patched binary at 540 rows (`out/fix/r540`) reproduces the original
  silhouette PNGs and masks byte for byte (§12).

### What the renders show [OBS R-OI, every PNG viewed with the Read tool]

Trees:
- T0 at 1440 rows (4.1 px per voxel): the outline is a visible staircase of about 1-voxel (4 px)
  steps [OBS R-OI fix/r1440/tree_T0_sil_lod0_r1440.png 1700,560,1840,700, zoom
  `out/fix/zoom/T0_r1440_edge.png`]; the overlay's contour follows the whole canopy and the trunk
  is excluded [OBS R-OI out/fix/r1440/sil/tree_T0_sil_lod0_r1440_overlay.png 650,300,1850,1200].
- T0: smooth lobes with no leaf-scale breakup; under face normals every 1-voxel terrace shows
  as a dark contour line, in concentric rings on the lobe tops [tree_T0_eye6_lod0.png
  250,20,450,140, zoom `T0_eye6_terrace.png`; tree_T0_builder_lod0.png 380,340,600,600;
  tree_T0_sil_lod0.png 255,230,460,440]. At 20 m (0.58 px per voxel) the rings are still
  visible on both front lobes [tree_T0_eye20_lod0.png 400,160,560,285, zoom
  `T0_eye20_lobes.png`].
- T1: the outline breaks up into small clusters of a few pixels; per-leaf tint patches and
  stair-stepped edges are visible in the zoom at 1.54 px per voxel [tree_T1_sil_lod0.png
  240,220,340,320, zoom `T1_sil_edge.png`]. At 20 m the canopy reads as a fine uniform texture
  with a nearly smooth outline [tree_T1_eye20_lod0.png 405,165,550,285].
- T2: individual leaf cards are distinguishable; edge-on cards show as 1-voxel strokes that
  stick out of the outline [OBS R-OI tree_T2_sil_lod0.png 240,220,340,320, zoom
  `T2_sil_edge.png`; tree_T2_builder_lod0.png 470,140,760,330]. Single sky pixels enclosed by
  foliage occur in both card variants: 4 in that T2 crop, 4 in T1's and 1 in T2's builder crop
  470,140,760,330 [MEAS R-OI mask count, 4-neighbour enclosed].
- LOD: at LOD2 the canopy and trunk show 10 cm blocks of per-voxel tint and a blocky trunk
  outline [tree_T1_eye20_lod2.png 405,165,550,300; tree_T2_eye20_lod2.png 405,165,550,300]; the
  branch arms widen with LOD and the sky-coloured gaps between them move (pixels near 474,274
  and 483,274 in T2's LOD0 and LOD1 renders) [tree_T2_eye20_lod1.png 450,250,510,300, zoom
  `T2_eye20_lod1_fork.png`].
- Shading, not geometry: the trunk top, branches and canopy underside lie in the canopy's hard
  shadow and render dark brown, sRGB about (59, 50, 44) against (126–130, 102–106, 81–83) on the
  sunlit lower trunk [OBS R-OI tree_T1_eye6_lod0.png 430,220,520,380; pixel samples at 450,270,
  470,300, 480,340, 478,420, 478,480]; the canopy interior has no translucency or soft
  occlusion. These belong to the planned lighting (§9 (c) shading), not to the voxel content.

Models:
- Roof at 3 m: tiles read as separate rectangles with per-tile tint; inside each tile the 45°
  plane shows faint horizontal 1-voxel striping; head gaps read as black slots under the hard
  shadow; the patch's side edge is a sawtooth [roof_3m_lod0.png 380,300,560,420, zoom
  `roof3_tiles.png`; side edge 100,280,200,420].
- Roof at 10 m: the tile grid and tints read; the striping is not distinguishable by eye; head
  gaps are 1-px dark lines; the tile ends cast a stepped grey shadow on the plaster below the
  eave [roof_10m_lod0.png 400,220,520,300, zoom `roof10_tiles.png`; eave 360,330,610,380, zoom
  `roof10_eave.png`].
- Wall at 3 m: alternating quoins with light mortar lines; the peel at the base shows recessed
  stones behind a 2-voxel plaster reveal with a dark rim; the per-voxel ±8 % albedo variation
  reads as a fine speckle on plaster at 3.9 px per voxel; all edges are sharp right angles
  [wall_3m_lod0.png 505,0,690,540; 300,400,560,540, zoom `wall3_peel.png`; 270,60,500,400].
  One isolated exposed stone on the shaded return face reads as a dark rectangle
  [wall_3m_lod0.png 695,168,718,222].
- Wall at 10 m: quoins, the base peel and the stone courses read; speckle is a fine grain
  [wall_10m_lod0.png 390,200,575,380].

## 7. Silhouette comparison (silhouette.py 2.0, unchanged) [MEAS R-OI out/sil/summary.json, out/fix/r{1080,1440}/sil/summary.json]

E_oc at D/64, D/32, D/16 with the pixel radius. **Every number on our canopies depends on the
frame rows and px per voxel** (added after the independent check, CF-2): the same view gives
different values at 540, 1080 and 1440 rows. Reference rows are from the corrected form report
§3.2 (YouTube-derived captures, so their values already include the delivery pipeline's blur;
UI overlays now excluded as other, CF-11). D on our renders is the nominal lobe diameter at the
canopy centre; the visible lobes span 0.79–1.33 × D (154–260 px at 540 rows) (CF-9).

| Canopy | Frame rows | D (px) | px/voxel | r (px) | E_oc D/64 / D/32 / D/16 | E_open / E_close at D/32 | Box dim. |
|---|---|---|---|---|---|---|---|
| Reference r1_green (near; treeline of two or more crowns) | capture | 190 | – | 3.0 / 5.9 / 11.9 | 0.063 / 0.224 / 0.377 | 0.106 / 0.171 | 1.045 |
| Reference r1_green single crown (inter-crown slot as other, CF-5) | capture | 190 | – | 3.0 / 5.9 / 11.9 | 0.058 / 0.205 / 0.273 | 0.149 / 0.131 | 0.975 |
| Reference r1_autumn (near; crowns meet in a wide V) | capture | 200 | – | 3.1 / 6.3 / 12.5 | 0.094 / 0.223 / 0.363 (pre-check 0.103 / 0.222 / 0.384) | 0.192 / 0.094 | 1.068 |
| Form report §7 advisory band, near canopies (leaves ≥ about 8 px) | – | – | – | – | 0.05–0.12 / 0.18–0.27 / 0.25–0.45 (pre-check D/16: 0.30–0.45) | – | – |
| **T0 sil** | 540 | 195 | 1.54 | 3.0 / 6.1 / 12.2 | 0.001 / 0.004 / 0.008 | 0.001 / 0.004 | 0.988 |
| **T1 sil** | 540 | 195 | 1.54 | same | 0.092 / 0.115 / 0.138 | 0.089 / 0.097 | 1.027 |
| **T2 sil** | 540 | 195 | 1.54 | same | 0.310 / 0.402 / 0.459 | 0.333 / 0.368 | 1.098 |
| **T0 sil** | 1080 | 390 | 3.08 | 6.1 / 12.2 / 24.4 | 0.011 / 0.013 / 0.019 | 0.009 / 0.010 | 0.990 |
| **T1 sil** | 1080 | 390 | 3.08 | same | 0.218 / 0.263 / 0.290 | 0.223 / 0.226 | 1.050 |
| **T2 sil** | 1080 | 390 | 3.08 | same | 0.550 / 0.710 / 0.817 | 0.497 / 0.664 | 1.127 |
| **T0 sil** | 1440 | 520 | 4.10 | 8.1 / 16.2 / 32.5 | 0.020 / 0.025 / 0.030 | 0.021 / 0.021 | 0.985 |
| **T1 sil** | 1440 | 520 | 4.10 | same | 0.275 / 0.325 / 0.356 | 0.275 / 0.282 | 1.047 |
| **T2 sil** | 1440 | 520 | 4.10 | same | 0.714 / 0.888 / 1.019 | 0.638 / 0.859 | 1.127 |
| T0 / T1 / T2 sil, checker's render (2×2 supersampling) [MEAS check-form `silxout/scale_summary.json`] | 1620 | 585 | 4.61 | 9.1 / 18.3 / 36.6 | 0.025 / 0.030 / 0.036; 0.292 / 0.349 / 0.380; 0.703 / 0.878 / 1.009 | – | – |
| T0 / T1 / T2 eye6 (canopy cut at the top) | 540 | 191 | 1.51 | 3.0 / 6.0 / 12.0 | 0.001 / 0.002 / 0.004; 0.084 / 0.105 / 0.104; 0.208 / 0.320 / 0.362 | – | – |
| Reference r4_far (distant, D/64 and D/32 pixel-limited) | capture | 60 | – | 0.9 / 1.9 / 3.8 | 0.000 / 0.017 / 0.059 (pre-check 0.055) | – | 0.988 |
| T0 / T1 / T2 eye20 LOD0 (D/64 pixel-limited) | 540 | 72 | 0.57 | 1.1 / 2.2 / 4.5 | 0.001 / 0.002 / 0.002; 0.008 / 0.010 / 0.012; 0.028 / 0.054 / 0.082 | – | – |
| T1 eye20 LOD1 / LOD2 | 540 | 72 | 1.14 / 2.27 (LOD-k voxel) | same | 0.005 / 0.011 / 0.017; 0.007 / 0.013 / 0.020 | – | – |
| T2 eye20 LOD1 / LOD2 | 540 | 72 | same | same | 0.033 / 0.051 / 0.064; 0.029 / 0.043 / 0.066 | – | – |

- The 540-row rows are the pre-check measurements, unchanged; a control run of the patched binary
  reproduces their PNGs and masks byte for byte (§12). The checker's 1620-row render used 2×2
  supersampling, which biases low, not high (its 540-row ss 2 control gives T2 0.243 / 0.301 /
  0.341 against 0.310 / 0.402 / 0.459 at ss 3) [MEAS check-form].
- The 1080- and 1440-row overlays were checked: the contour follows the whole canopy and the
  trunk is excluded [OBS R-OI out/fix/r1440/sil/tree_T0_sil_lod0_r1440_overlay.png
  650,300,1850,1200].

Builder-view rows are **unreliable** and not used: the canopy outline lies mostly against the
ground ("other"), so the measured contour is 82–331 px long (form note: under about 300 px is
unreliable) [MEAS; OBS R-OI out/sil/tree_T1_builder_lod0_overlay.png 520,140,740,190]. The
sil-view overlays were checked: the contour follows the whole canopy and the trunk is excluded
[OBS R-OI out/sil/tree_T2_sil_lod0_overlay.png 230,100,710,460].

### Blur matched to the captures, and the "subtle" cap [MEAS R-OI out/blur/blur_summary.json, out/fix/r{1080,1440}/blur/blur_summary.json; tables by `scripts/fix_tables.py` → `out/fix/fix_tables.txt`]

Same tool on the three silhouette views after a blur (sRGB stand-in, as the form study did).
Gaussian σ = R/2 for a disc of radius R (equal second moment). Classification "colour" (sky hue
rule, like-for-like with the references) / "indicator" (blurred AOV, geometric). Kept fraction =
blurred E_oc ÷ unblurred E_oc, range over D/64, D/32, D/16. At 1080 and 1440 rows every kernel
scales with the frame (k = rows ÷ 540: Gaussians 0.54k, 0.92k, 1.84k px; discs R/H × rows), so
each row of the tier table is the same R/H or the same leaf fraction at every frame size (CF-2).

**540 rows (1.54 px per voxel, D = 195 px)**:

| Blur | T1 E_oc D/64 / D/32 / D/16 (colour) | T2 (colour) | Kept fraction vs unblurred, T1 colour / indicator | T2 colour / indicator |
|---|---|---|---|---|
| none | 0.099 / 0.124 / 0.147 | 0.302 / 0.398 / 0.460 | 1 | 1 |
| Gaussian σ 0.54 | 0.070 / 0.093 / 0.115 | 0.233 / 0.297 / 0.346 | 0.71–0.78 / 0.98–1.00 | 0.74–0.77 / 1.00 |
| Gaussian σ 0.92 (0.1 × T1 leaf) | 0.047 / 0.067 / 0.089 | 0.156 / 0.202 / 0.242 | 0.47–0.60 / 0.71–0.81 | 0.51–0.53 / 0.79–0.82 |
| disc R 1.08 px = R/H 0.002 (colour study's far-field default) | 0.067 / 0.085 / 0.105 | 0.204 / 0.253 / 0.296 | 0.68–0.71 / 0.88–0.92 | 0.64–0.67 / 0.90–0.91 |
| disc R 2.16 px = R/H 0.004 (top of the colour study's near-cap range; the pre-check frame cap) | 0.034 / 0.054 / 0.072 | 0.121 / 0.170 / 0.215 | 0.35–0.49 / 0.38–0.55 | 0.40–0.47 / 0.56–0.66 |
| Gaussian σ 1.84 (0.1 × T2 leaf) | 0.015 / 0.026 / 0.041 | 0.038 / 0.074 / 0.117 | 0.15–0.28 / 0.15–0.31 | 0.13–0.25 / 0.29–0.44 |

**Tier resolution** (added after the independent check, CF-2). Kept fraction pooled over T1 and
T2, colour / indicator; the last two rows give the colour kept fraction at D/32:

| Blur | 540 rows (1.54 px/voxel) | 1080 rows (3.08) | 1440 rows (4.10) |
|---|---|---|---|
| R/H 0.002 (far-field default) | 0.64–0.71 / 0.88–0.92 | 0.58–0.63 / 0.67–0.81 | 0.51–0.58 / 0.48–0.75 |
| R/H 0.003 (colour study's proposed near cap) | not run | 0.37–0.46 / 0.34–0.66 | 0.31–0.43 / 0.28–0.62 |
| R/H 0.004 (top of its near-cap range) | 0.35–0.49 / 0.38–0.66 | 0.21–0.35 / 0.17–0.50 | 0.19–0.30 / 0.14–0.47 |
| Gaussian σ = 0.1 × T1 leaf (0.92k px), T1 at D/32 | 0.54 | 0.38 | 0.32 |
| Gaussian σ = 0.1 × T2 leaf (1.84k px), T2 at D/32 | 0.19 | 0.13 | 0.11 |

Unblurred colour-rule E_oc at 1080 / 1440 rows: T1 0.228 / 0.276 / 0.304 and 0.287 / 0.338 /
0.373; T2 0.592 / 0.761 / 0.873 and 0.717 / 0.903 / 1.037 [MEAS].

Readings:
- **Stair-steps on the outline depend on px per voxel** (rewritten after the independent check,
  CF-2, CF-3). The smooth T0 canopy measures E_oc ≤ 0.008 at 540 rows (1.54 px per voxel) and
  0.011–0.019 / 0.020–0.030 at 1080 / 1440 rows (3.08 / 4.10 px per voxel); the checker measured
  0.025–0.036 at 1620 rows (4.61) [MEAS]. At 1440 rows the staircase is visible on the outline
  (§6). That is 3.9–4.8× below an axis-aligned voxelised 2-D disc at the same px per voxel (form
  report §3.2, `stairstep_calib.py`) and an order of magnitude below T1's and T2's outline at the
  same rows, so the outline roughness of T1 and T2 is still mostly leaf content. **At 1.5–2 px
  per voxel** stair-stepping shows mainly in the shading (terrace lines, §6); at the tiers'
  3–4.6 px per voxel it shows on the outline as well [INF].
- **Leaf-scale breakup exists in both card variants and is absent in T0** at every measured
  density [MEAS].
- **Against the near-reference numbers, at 540 rows only** (with σ 0.54–0.92 px bracketing the
  captures' own in-focus pipeline floor in D units [DERIVED: colour study R/H 0.0011–0.0017 on
  ref1's 1114 rows → σ 0.6–0.95 px at D = 190]): T1 is at or a little below the references at
  D/64 (0.047–0.070 vs 0.058–0.094) and well below them at D/32 and D/16 (0.067–0.093 vs
  0.205–0.224; 0.089–0.115 vs 0.273–0.377); T2 is above at D/64 (0.156–0.233), near at D/32
  (0.202–0.297 vs 0.205–0.224) and within or a little below the references' spread at D/16
  (0.242–0.346 vs 0.273–0.377) [MEAS; DERIVED]. Against the corrected advisory band (0.05–0.12 /
  0.18–0.27 / 0.25–0.45), unblurred T1 is inside at D/64 only and T2 is above it at all three
  radii (0.310 / 0.402 / 0.459); with σ 0.54–0.92 T1 stays below at D/32 and D/16, and T2 enters
  the band at D/32 (0.202 at σ 0.92) and at D/16 (0.346 at σ 0.54; 0.242 at σ 0.92 is just
  below) while staying above at D/64 [DERIVED]. **These verdicts are specific to 540 rows**; at
  1080 and 1440 rows the verdicts against the band change (§8), and no reference was measured at
  D = 390–520 px. The band is advisory, not a target.
- **The profile shape differs at every density.** The references' excess rises 3.9–6.0× from
  D/64 to D/16 (4.7× on a single crown); ours rises 1.3–1.9× (T1 and T2 at 540, 1080 and 1440
  rows, unblurred and at the pipeline-floor Gaussians 0.54k–0.92k; T0 1.5–1.7× at 1080 and 1440
  rows; T0 at 540 rows rises 5.6× from a near-zero base) [DERIVED fix_tables.py]. The references
  carry more structure at D/16–D/8 (about 0.2–0.4 m on a 3.2 m lobe: leaf clusters), and our
  generator has no structure between the single leaf and the lobe (gap G4) [INF].
- **Distant canopies**: at D = 72 px (540 rows) our T0 / T1 stay below the distant reference and
  its band (0.059 measured, ≤ 0.06 advisory, at D/16; ours 0.002 / 0.012); T2 is above (0.082)
  [MEAS]. LOD1 and LOD2 change T1's outline by ≤ 0.008 and T2's by ≤ 0.018 at D/16 [DERIVED].
  The distant views were not re-measured at tier resolution.
- **Blur hits our leaf outline harder than the reference's.** The form study found σ ≈ 0.1 leaf
  keeps about 0.89 of ref1's excess at D/32; on our cards σ = 0.1 leaf keeps 0.54 (T1) and 0.19
  (T2) at D/32 at 540 rows by the like-for-like colour rule, and less at tier resolution: 0.38 /
  0.13 at 1080 rows and 0.32 / 0.11 at 1440 [MEAS]. Much of our outline lives at the 1-voxel
  scale (edge-on cards, single protruding voxels), which a blur of about one voxel removes [INF].
- **For the subtle eye-level cap** (relayed request: "eye-level blur is fine, keep it subtle"):
  on a canopy whose centre is 7.6 m away (lobe 0.36 of the frame height), the colour study's
  current file (near-field cap R/H 0.003, range 0.003–0.004; far-field default 0.002) gives these
  kept fractions of the leaf-scale outline, pooled over T1 and T2 (colour / indicator): R/H 0.002
  keeps 0.64–0.71 / 0.88–0.92 at 540 rows, 0.58–0.63 / 0.67–0.81 at 1080 and 0.51–0.58 /
  0.48–0.75 at 1440; R/H 0.003 keeps 0.37–0.46 / 0.34–0.66 at 1080 and 0.31–0.43 / 0.28–0.62 at
  1440; R/H 0.004 keeps 0.35–0.49 / 0.38–0.66, 0.21–0.35 / 0.17–0.50 and 0.19–0.30 / 0.14–0.47
  [MEAS]. The same R/H removes more of our outline at higher frame rows [MEAS]; [INF] the extra
  outline that higher rows resolve is 1-voxel detail, which is what blur removes first. Leaf size
  on screen scales as 7.6 m ÷ distance, so the same R/H removes more on farther trees [DERIVED];
  with focus on a near subject, trees behind the focal plane get a blur that approaches a fixed
  limit with distance while their leaves shrink on screen, so the far-field figure governs most
  canopies [INF]. The cap is the smaller of the references' measured eye-level blur (colour
  study) and a leaf-detail bound; where it lands is the owner's call.

## 8. Verdict: trees

- **Possible as voxels at 2.5 cm, and measurable.** Leaf-scale geometry at the form study's leaf
  sizes (0.15–0.30 m) is representable as voxel leaf cards: the outline breaks up at the leaf
  scale (T1 0.092–0.138, T2 0.310–0.459 at 540 rows and 1.54 px per voxel, vs T0 ≤ 0.008; at
  1080 / 1440 rows T1 0.218–0.290 / 0.275–0.356, T2 0.550–0.817 / 0.714–1.019, T0 0.011–0.019 /
  0.020–0.030), palettes stay ≤ 4
  materials in ≥ 99.7 % of payload bricks, and bytes per surface voxel stay under ME-3 (1.92–2.07)
  [MEAS].
- **Cost.** Cards double the bytes of a tree (0.88–1.02 MB vs 0.45 MB) [MEAS]. At 200 trees/ha
  under vx-lod's provisional Full rings, rings 0–2 of T1 / T2 trees alone would take 47–51 %
  (LOW), 60–66 % (MID) and 73–80 % (HIGH) of the world-geometry VRAM pool, against 26 / 34 / 41 %
  for T0; at 50 /ha, a quarter of that [DERIVED]. Rings 3+ are not measured. At forest density,
  leaf-card trees are not a fit for the current pools; sparse or near-only use is [INF].
- **Fidelity profile.** At every measured density neither card size reproduces the references'
  rising roughness profile (ours rises 1.3–1.9× from D/64 to D/16, the references 3.9–6.0×), and
  both lack a cluster level (G4) [MEAS; DERIVED; INF]. **Against the advisory band the verdict
  depends on the frame rows** (CF-2): at 540 rows (1.54 px per voxel) T1 is below the band at
  D/32–D/16 and T2 above it, so the band sits between them; at 1080 rows T1 is inside the band at
  D/32 and D/16 (0.263, 0.290) and above it at D/64 (0.218); at 1440 rows T1 is above at D/64 and
  D/32 (0.275, 0.325) and inside at D/16 (0.356); T2 is above at every radius at 1080 and 1440
  rows [DERIVED from §7]. The references were measured at D = 190–200 px only, so the 1080- and
  1440-row comparisons are not like-for-like; matched-D captures at tier resolution are B-VEG's.
- **LOD.** Cards thicken ×2.2 at LOD1 and ×4.0–4.4 at LOD2 and the leaf tint drifts toward the
  smallest id (0.46 / 0.32 / 0.22 at LOD2 for T1) [DERIVED]; the outline itself changes little at
  20 m (≤ 0.018 at D/16) [MEAS].
- **T0 (rev 3's interim default)** has no leaf-scale breakup and shows terrace banding under face
  normals. Its outline is smooth at 1.5–2 px per voxel (E_oc ≤ 0.008) but shows 1-voxel
  stair-steps at 3–4.6 px per voxel (E_oc 0.011–0.036 over 1080–1620 rows; a visible staircase at
  1440 rows), still an order of magnitude below the references' 0.2 at D/32 [MEAS; OBS]. So its
  gap is shading and normals (O7) and, at the tiers' resolutions, the outline as well (CF-2).
- The decision between T0 + a presentation layer (O14 (a)/(b)) and voxel cards (a (c) content
  variant) stays B-VEG's; this prototype supplies its byte and silhouette inputs. Which variant
  reads better is for the owner.

## 9. Verdict: models

- **Roof tiles and plaster-over-stone walls are representable at 2.5 cm within ADR 0023 §4's
  sizes**: tiles 18.2 voxels (0.45 m) wide, CV 0.063, 2 voxels thick on a continuous 2-voxel deck
  (closed by construction; not separately tested for GX-4); masonry on ADR 0024 §7's lattice with
  quoins and an exposed-stone share of 0.118 [MEAS].
- **Cost**: 1.83–2.21 B per surface voxel (roof) and 2.05–2.81 (wall), under ME-3's 3.0; wall
  bytes depend on brick alignment by up to +37 % [MEAS].
- **Read**: individual tiles, per-tile tints, quoins, courses and the base peel are visible at
  3 m and 10 m (3.9 and 1.17 px per voxel) [OBS].
- **Open geometry and shading items**: stair-step striping on 45° tiles at 3 m and sharp
  right-angle edges everywhere (O7 smoothing and P4 edge wear, not in this prototype); head gaps
  and the isolated upper stone read dark under hard light without AO or soft shadows [OBS; INF].
- At LOD1/LOD2 the models cost 0.22–0.25 / 0.05–0.07 of LOD0 [MEAS]; their LOD renders were not
  made (only trees were rendered at LOD1/LOD2).

## 10. Gaps mapped to ADR 0023 (proposals for rev 4)

| # | ADR 0023 section / option | Finding | Proposal |
|---|---|---|---|
| G1 | §9 O14, principle and interim (c) | Rev 3 says "leaf mass is a coarse `foliage` material". Voxel leaf cards (T1/T2: 6–12 × 3–5 voxels, 1 voxel thick, on a solid core) are a third content option inside (c): world-state voxels, no presentation layer, leaf-scale outline 0.09–0.46 vs ≤ 0.008 for T0 at 540 rows (1.54 px per voxel), 0.22–1.02 vs 0.011–0.030 at 1080–1440 rows, at 2× T0's bytes [MEAS]. | List "(c) with voxel leaf cards" as an explicit B-VEG candidate next to (a) and (b), with this prototype's counts and silhouettes as inputs; keep B-VEG as the decider and the owner's blind A/B. |
| G2 | §9 O14 (B-VEG criterion 2); ME-3; ARCHITECTURE §8.3 pools | At 200 trees/ha, rings 0–2 of trees take 26–41 % (T0) and 47–80 % (T1/T2) of the VRAM geometry pool; trees add 5.6 / 11.0 / 12.7 B per 2.5 cm column against ME-3's 16 B cap [DERIVED]. | Give B-VEG a memory leg next to its frame-cost leg: tree bytes per hectare at a stated density, per tier, under the ring model. Add vegetation scenes (T0/T1/T2 at 50 and 200 /ha) to B-REP-LIT and say whether ME-3's column figure includes vegetation. |
| G3 | §8 item 6 and item 3; §9 | 1-voxel leaf cards thicken ×2.2 (LOD1) and ×4.0–4.4 (LOD2); leaf tints drift to the smallest id (T1 LOD2: 0.46 / 0.32 / 0.22) [DERIVED]. | If cards are adopted, state them as a foliage-only exception to item 6 with this LOD behaviour. Add a canopy fixture and the tint-share drift to B-LOD-MAT (FLIP vs LOD0); candidate remedies (e.g. giving the mid tint the smallest id) are judged there, with no change to the ADR 0020 §9 contract. |
| G4 | §9 content (tree rule: ADR 0024 §7 rule 10) | Our roughness profile is flat (D/16 ÷ D/64 = 1.3–1.9 for T1 and T2 at 540–1440 rows, unblurred and at σ 0.54–0.92 px at 540 rows) where the references rise 3.9–6.0× (4.7× on a single crown, CF-5): no structure between leaf and lobe [DERIVED; INF]. | Add a leaf-cluster level (about 0.2–0.4 m, D/16–D/8 of a lobe) to the tree-generator spec. B-VEG reports E_oc at D/64, D/32, D/16 at matched D next to the form study's advisory band (advisory, not a target). |
| G5 | §8 item 1 (O7 smoothing, B-SMOOTH) and item 2 | The outline stair-step is negligible at 1.5–2 px per voxel (T0 E_oc ≤ 0.008) but measurable at the tiers' resolutions (0.011–0.019 at 1080 rows, 0.020–0.030 at 1440, 0.025–0.036 at the checker's 1620; a visible 1-voxel staircase at 1440 rows) (CF-2); face normals show every terrace as a dark line on smooth foliage volumes and as striping on 45° tiles at 3.9 px per voxel [MEAS; OBS]. | Add a smooth foliage volume (T0's lobes) and a 45° tile roof at 3 m to B-SMOOTH's style scenes; judge O7 on terrace banding in shading **and on the outline**, at 1080 and 1440 rows as well as at the builder view's 720. |
| G6 | §5 (third-person and first-person rows); AD-1 (iii) and AD-12 (AD-1 (iv) unchanged, CF-7) with §9 (leaf readability) | Owner ruling: subtle untilted eye-level DoF allowed. On our canopies at 7.6 m (kept fraction of the leaf-scale outline, pooled over T1 and T2, colour / indicator): R/H 0.002 keeps 0.64–0.71 / 0.88–0.92 at 540 rows, 0.58–0.63 / 0.67–0.81 at 1080 and 0.51–0.58 / 0.48–0.75 at 1440; R/H 0.003 keeps 0.37–0.46 / 0.34–0.66 at 1080 and 0.31–0.43 / 0.28–0.62 at 1440; R/H 0.004 keeps 0.35–0.49 / 0.38–0.66 at 540, 0.21–0.35 / 0.17–0.50 at 1080 and 0.19–0.30 / 0.14–0.47 at 1440; the same R/H removes more at higher frame rows, and cards lose detail to blur faster than the reference's leaves [MEAS] (CF-2). | Rev 4: third person and first person get a subtle untilted DoF, off the character, with CoC R/H ≤ the smaller of the colour study's final eye-level figure (file read after the check, `c00d644e…`: near field 0.003, range 0.003–0.004; far field 0.002; the pre-check reading was 0.004 / 0.002) and a leaf-detail bound; update the first-person clauses of AD-1 (iii) and AD-12 to that cap (the repository's interim note already overrides both until rev 4); AD-1 (iv) (focal-plane tilt 0 outside the builder view) stays unchanged, because the ruling keeps the eye-level focal plane untilted. AD-8 reports the canopy fixture's kept fraction at that cap at the tier's frame rows. The owner sets the final number. |
| G7 | §7 (`albedo_var`) and §8 item 3 | Per-voxel variation at LOD k is not defined. Hashed per LOD-k voxel (this prototype), it becomes 10 cm tint blocks at LOD2 [OBS tree_T1_eye20_lod2.png 405,165,550,300], a frequency change at each ring boundary [INF]. | Define `albedo_var` at LOD k (for example amplitude ÷ √8ᵏ, or band-limited from LOD0) and add it to B-LOD-POP / GX-13's transition checks. |
| G8 | §4 (readability and LOD), ADR 0007 vs ADR 0020 §12 (the form study now carries the same gap as its gap 15, CF-1) | Rev 3 §4 says "on LOW under 01/05, LOD1 starts at 17.2 m"; ADR 0020 §12 and vx-lod say LOD k is used from d_k to d_{k+1} and LOD 0 also covers [0, d_0], so LOD1 starts at d_1 = 34.4 m on LOW; resident ring 0 is a cube 78.4 m on a side (R = 24) [DERIVED from the ADR text and vx-lod's presets]. | Restate §4's LOD ranges as ADR 0020 §12 does, recompute its "px at hand-off" figures, and base memory statements on ring cubes, not d₀ discs (6.6× less area on LOW). |
| G9 | §7 (cost table); ADR 0020 §4; ADR 0007 O2 | ADR 0020 defines no brick sharing (serialised blobs reject it; in a GPU pool it is undefined, not forbidden) (CF-12). Hypothetical within-object dedup: trees −1.0 to −4.2 % of payload, roof −23 to −36 %, wall −72 to −90 % [MEAS]. | No change for trees: sharing is not their lever. Record walls and roofs as the content that would benefit if B-FAR ever revisits the DAG (O2); keep it a hypothetical until an ADR defines sharing. |
| G10 | §8 item 7 (soft worn edges); §7 masonry | All edges are sharp right angles; an isolated exposed stone high on a shaded face reads as a dark rectangle under hard light [OBS]. | Include quoin arrises and peel reveals in AD-13 (vii)'s edge-wear regions. Offer "exposed stone clustered at the base, no isolated upper stones by default" as an advisory content rule; the owner judges. |
| G11 | §9 O14 (c) "shading only" | The prototype has no translucency, soft shadows, AO or sky occlusion: canopy undersides and the upper trunk render dark brown (sRGB about 59, 50, 44) in the canopy's hard shadow [OBS tree_T1_eye6_lod0.png 430,220,520,380]. | B-VEG's SC-ART captures render T0/T1/T2 with the planned P3/P4 shading, and report geometry verdicts (silhouette, bytes) separately from shading verdicts. |

## 11. Commands (2026-12-16, cloud container; Rust 1.97.0, Python 3.13.18, numpy 2.5.3, Pillow 13.0.0)

All from `/tmp/claude-0/s/285910156668/scratchpad/refimg/proto` unless stated. Source hashes
(SHA-256 prefix): `src/tree.rs` 40c770dd, `src/models.rs` dea9d082, `src/main.rs` 97653d03
(pre-check b088f4e6; adds `--sil-rows` and `--lobes-json` only), `src/counts.rs` 04e19d73,
`src/render.rs` da922cf3, `src/grid.rs` 45ae7683, `src/util.rs` 91e9c213, `scripts/sil_ours.py`
6d312951, `scripts/blur_ours.py` 367609ba (pre-check 33d31fc4; adds `--rows`), `scripts/memory.py`
befee317, `scripts/crop.py` 7b0b6fc9, new `scripts/lobe_apparent.py` ccc4bf23 and
`scripts/fix_tables.py` ff40ee28. Pre-check copies: `pre_check_v1/src/`, `pre_check_v1/scripts/`.

```
export CARGO_TARGET_DIR=$PWD/target CARGO_BUILD_JOBS=2
nice -n 10 cargo +1.97.0 build --release --offline
nice -n 10 ./target/release/vxproto-fidelity out > out/run.log 2>&1        # defaults: --threads 2 --ss 3
nice -n 10 ./target/release/vxproto-fidelity out/rerun > out/rerun/run.log 2>&1
nice -n 10 ./target/release/vxproto-fidelity out/rerun_t1 --skip-trees --threads 1 --only wall_10m
nice -n 10 python3 -I scripts/sil_ours.py out        # runs silhouette.py per render; out/sil/summary.json
nice -n 10 python3 -I scripts/blur_ours.py out       # out/blur/blur_summary.json
python3 -I scripts/memory.py out                     # out/memory.json
cmp out/manifest.json out/rerun/manifest.json
for f in counts.json generators.json renders.json; do cmp out/$f out/rerun/$f; done
(cd out && sha256sum *.png) > out/determinism/png_sha256_run1.txt
(cd out/rerun && sha256sum *.png) > out/determinism/png_sha256_run2.txt
cmp out/determinism/png_sha256_run1.txt out/determinism/png_sha256_run2.txt
python3 -I scripts/crop.py out/tree_T0_eye6_lod0.png out/zoom/T0_eye6_terrace.png 250 20 450 140 4
python3 -I scripts/crop.py out/tree_T1_sil_lod0.png out/zoom/T1_sil_edge.png 240 220 340 320 6
python3 -I scripts/crop.py out/tree_T2_sil_lod0.png out/zoom/T2_sil_edge.png 240 220 340 320 6
python3 -I scripts/crop.py out/tree_T2_eye20_lod1.png out/zoom/T2_eye20_lod1_fork.png 450 250 510 300 8
python3 -I scripts/crop.py out/roof_3m_lod0.png out/zoom/roof3_tiles.png 380 300 560 420 4
python3 -I scripts/crop.py out/roof_10m_lod0.png out/zoom/roof10_tiles.png 400 220 520 300 6
python3 -I scripts/crop.py out/wall_3m_lod0.png out/zoom/wall3_peel.png 300 400 560 540 3
python3 -I scripts/crop.py out/tree_T0_eye20_lod0.png out/zoom/T0_eye20_lobes.png 400 160 560 285 5
python3 -I scripts/crop.py out/roof_10m_lod0.png out/zoom/roof10_eave.png 360 330 610 380 4
# peel tuning (once; outputs deleted): ./target/release/vxproto-fidelity <dir> --skip-trees --no-render --peel-thr X
# --- after the independent check (CF-2, CF-9), rebuilt binary:
nice -n 10 cargo +1.97.0 build --release --offline --locked
bash out/fix/run_fix.sh        # --only sil at 540 (control, --lobes-json), 1080 and 1440 rows -> out/fix/r540, r1080, r1440
for f in tree_T{0,1,2}_sil_lod0.png tree_T{0,1,2}_sil_lod0_mask.png counts.json generators.json; do cmp out/$f out/fix/r540/$f; done
nice -n 10 python3 -I scripts/sil_ours.py out/fix/r1080 > out/fix/sil_r1080.log 2>&1
nice -n 10 python3 -I scripts/sil_ours.py out/fix/r1440 > out/fix/sil_r1440.log 2>&1
nice -n 10 python3 -I scripts/blur_ours.py out/fix/r1080 --rows 1080 > out/fix/blur_r1080.log 2>&1
nice -n 10 python3 -I scripts/blur_ours.py out/fix/r1440 --rows 1440 > out/fix/blur_r1440.log 2>&1
python3 -I scripts/lobe_apparent.py out/fix/r540/lobes.json out/fix/r540/renders.json out/fix/lobe_apparent.json
python3 -I scripts/fix_tables.py out out/fix/r1080 out/fix/r1440 > out/fix/fix_tables.txt
python3 -I scripts/crop.py out/fix/r1440/tree_T0_sil_lod0_r1440.png out/fix/zoom/T0_r1440_edge.png 1700 560 1840 700 5
```

Each `silhouette.py` command line is recorded per render in `out/sil/summary.json` and per blur
variant in `out/blur/blur_summary.json`; for example
`python3 -I /tmp/claude-0/s/285910156668/scratchpad/refimg/form/silhouette.py out/tree_T1_sil_lod0.png --roi 0 0 960 540 --mask out/tree_T1_sil_lod0_mask.png --ref-length 195.000 --radii 0.015625,0.03125,0.0625 --label tree_T1_sil_lod0 --json out/sil/tree_T1_sil_lod0.json --overlay out/sil/tree_T1_sil_lod0_overlay.png`.

## 12. Determinism [MEAS R-OI]

- Two full runs into `out/` and `out/rerun/`: `manifest.json`, `counts.json`, `generators.json`
  and `renders.json` are byte-identical (`cmp`), and all 40 PNGs (20 renders + 20 masks) have
  identical SHA-256 (`out/determinism/png_sha256_run{1,2}.txt`).
- `manifest.json` holds xxh64 of each dense generator grid and the world's `content_hash` for 21
  counted worlds (T0/T1/T2 at p0/p1/p2 and LOD1/LOD2 of p0; roof and wall at p0/p1/p2), and
  xxh64 of every PNG; e.g. T1_p0 grid `2b7925c631db8063`, content `ac2c37eeca3f545d`. The roof
  and wall LOD1/LOD2 worlds are covered by `counts.json` (each row carries its `content_hash`),
  which is also byte-identical between the runs.
- A rerun with one render thread (`--threads 1 --only wall_10m`) gives the same wall_10m PNG and
  mask xxh64 and the same roof and wall world hashes as the two-thread run, so the row split
  across threads does not change output.
- After the independent check, the rebuilt binary (with `--sil-rows` and `--lobes-json`) was run
  at 540 rows as a control (`out/fix/r540`): the three silhouette PNGs and masks, `counts.json`
  and `generators.json` are byte-identical to `out/`, and its `renders.json` equals the
  silhouette entries of `out/renders.json`. The 1080- and 1440-row runs also give byte-identical
  `counts.json` and `generators.json` [MEAS R-OI `cmp`].
- Generators use vx-core's seeded `Rng` and `dmath`; no `HashMap`, no clock (checked by grep).
- The snapshot has no file newer than the prototype's `Cargo.toml` (nothing written there), and
  `git status` of `/home/user/voxel-game-engine` is clean.

## 13. What only the owner can judge

- Which tree variant (T0 with a future presentation layer, T1, T2, or something between) reads
  as the hand-made look the owner wants, at eye level, from the builder view and in vistas.
- Whether leaf-scale breakup is worth about 2× the tree bytes, given §5's pool shares.
- The final "subtle" eye-level blur number (§7: how much leaf outline each candidate cap keeps).
- Whether per-voxel speckle on plaster, the tile striping at 3 m and the crisp edges are
  acceptable before smoothing and edge wear exist (they are not this renderer's job to fix).
- The colours here are placeholders; no palette judgement can be made from these renders.

## 14. Limitations

- **Not the planned renderer**: shading is a geometry check (see the disclaimer); hard shadows,
  no GI, no translucency, no AO, raw face normals, 3×3 box-filter AA, no TAAU, no DoF, no grade.
  Shading-dependent observations (banding, black slots, dark undersides) would change under the
  planned lighting and smoothing.
- **One seed, one tree shape, one roof pitch (45°), one wall**; no wind sway, growth animation,
  ivy, moss, snow or destruction. Results for other pitches, species or crown shapes are not
  measured.
- **LOD1/LOD2 are a fallback** built on the dense grid with `vx_voxel::lod_parent`, stored as
  separate LOD-0-only worlds; M1 has no LOD storage. LOD3+ not computed; models were not
  rendered at LOD1/LOD2.
- **Memory shares** are arithmetic on measured per-tree bytes with an assumed density, a
  fully forested ring footprint, standalone trees, vx-lod's PROVISIONAL presets (the M8 ADR
  decides them) and rings 0–2 only. VRAM residency was not measured on a GPU; pool overheads,
  GPU-side copy-on-write payloads and the material table are not included.
- **Silhouette comparison**: reference numbers come from YouTube-derived captures with unknown
  blur and grading; our renders are synthetic, sharp, and classified from an AOV mask; the
  colour-rule blur rows use our constant sky. Builder rows are unreliable (short contours). The
  blur is an sRGB stand-in, not a thin lens on linear HDR.
- **The colour study's DoF caps** were re-read after the independent check (`dof_cap.json`
  `c00d644e…`, mtime 09:38 UTC: near field 0.003, range 0.003–0.004 over its variants; far field
  0.002). The file does not say whether it is final; if it changes, the kept fractions in §7
  must be re-read. Kept fractions are given at R/H 0.002, 0.003 and 0.004 at 1080 and 1440 rows,
  and at 0.002 and 0.004 at 540 rows (0.003 was not run at 540 rows).
- **Silhouette densities**: the silhouette view was measured at 540, 1080 and 1440 rows (and by
  the checker at 1620). Other views, the eye6 and eye20 views at tier resolution, and matched-D
  references at those densities were not measured.
- **Not measured**: any timing or frame cost; GPU memory; cross-object brick sharing; physical
  semantics of the solid canopy core (mass, collision, fire fuel, which belong to the material
  schema, ADR 0025); tree height and density realism against a forestry reference; ME-3's column
  figure for a full scene.

## 15. Independent check and corrections

The independent check (`/tmp/claude-0/s/285910156668/scratchpad/refimg/check-form/report.md`,
kept unchanged) raised CF-1 to CF-12 against the form study and this prototype. Each finding was
re-checked before it was applied. The pre-check report, `src/` and `scripts/` are kept in
`pre_check_v1/`; the pre-check outputs in `out/` are unchanged, and the new outputs are in
`out/fix/`. Every new number comes from a command in §11.

| ID | Applied here? | What changed (old → new) |
|---|---|---|
| CF-1 | form study | The form study now carries G8's point as its gap 15; G8 cross-references it. No number here changed. |
| CF-2 | yes | Every silhouette number now states frame rows and px per voxel. New renders of the silhouette view at 1080 and 1440 rows (`--sil-rows`, same camera; 540-row control byte-identical) and their silhouettes: T0 0.011 / 0.013 / 0.019 and 0.020 / 0.025 / 0.030; T1 0.218 / 0.263 / 0.290 and 0.275 / 0.325 / 0.356; T2 0.550 / 0.710 / 0.817 and 0.714 / 0.888 / 1.019 (the 1080-row values equal the checker's x2 run). §7 also quotes the checker's 1620-row run. §7 stair-step reading: "Stair-steps on the outline are small … stair-stepping shows up in the shading instead" → true at 1.5–2 px per voxel; at 3–4.6 px per voxel T0's outline excess is 0.011–0.036 and the staircase is visible. §8 T0 verdict: "its silhouette is already smooth, so its gap is shading and normals (O7), not stair-stepped outlines" → shading and normals, and at tier resolution the outline as well. G5: "judge O7 on terrace banding in shading, since the outline is already smooth" → judge shading and the outline, at 1080 and 1440 rows too. §8 fidelity verdict "the advisory band sits between T1 and T2 at D/32–D/16" → stated as 540-row specific, with the 1080- and 1440-row verdicts added. G6's kept fractions re-measured at tier resolution with `blur_ours.py --rows` (R/H 0.002 / 0.003 / 0.004 at 1080 rows: pooled colour 0.58–0.63 / 0.37–0.46 / 0.21–0.35; at 1440: 0.51–0.58 / 0.31–0.43 / 0.19–0.30). Not changed: the like-for-like comparison at D ≈ 195 px and "the profile shape differs", which hold at every density (ours 1.3–1.9×). |
| CF-3 | form study (quoted) | §7 now compares T0 with the form study's new stair-step calibration (rendered canopy 3.9–4.8× below an axis-aligned 2-D disc at the same px per voxel) instead of the self-test's 0.013–0.024 at 2 px per voxel. |
| CF-4 | form study | No change here; our numbers were already reported with their pixel radii. |
| CF-5 | form study (quoted) | §7 reference rows: added the single crown (0.058 / 0.205 / 0.273); band at D/16 0.30–0.45 → 0.25–0.45; references' rise "3.7–6.0×" → 3.9–6.0× (4.7× on a single crown) in §7, §8 and G4. |
| CF-6 | form study | No change here (the door is only quoted as the form study's anchor in §3). |
| CF-7 | yes | G6: section column "AD-1 (iii)" → "AD-1 (iii) and AD-12 (AD-1 (iv) unchanged)"; proposal adds the AD-1 (iii) and AD-12 first-person update, keeps AD-1 (iv), and notes the repository's interim note. |
| CF-8 | form study | No change here. |
| CF-9 | yes | §2 and §7: "D = projected lobe diameter … matches the reference near-canopy size, D = 195 px" → nominal D at the canopy centre; the five lobes' apparent diameters are 154–260 px (the three nearer lobes 208–260 px) [MEAS `scripts/lobe_apparent.py`, nominal spheres]; the match is approximate. The checker's "apparent 205–260 px" covers the nearer lobes; the two farther lobes are 154–172 px. |
| CF-10 | form study (quoted) | §3 trunk bullet now notes that the form band is labelled n = 1 and measured over 0.36 base widths, that ours is measured over 0.71 base widths, and that our profile (short exponential flare on a column tapering 1.46× over 3.5 m) differs from the reference's continuous 3.5× taper; the 1.40 vs 1.3–1.5 match is not like-for-like. |
| CF-11 | form study (quoted) | §7 reference rows: r1_autumn 0.103 / 0.222 / 0.384 → 0.094 / 0.223 / 0.363; r4_far 0.055 → 0.059 at D/16 (box 0.996 → 0.988); the distant-canopy reading uses 0.059. |
| CF-12 | yes (items 1 and 2) | §5: "0.68–0.94×" → "0.67–0.94×" (ring growth 0.674–0.942 [DERIVED out/memory.json]). G9: "ADR 0020 does not allow brick sharing" → "ADR 0020 defines no brick sharing (serialised blobs reject it; in a GPU pool it is undefined, not forbidden)". Item 3 is the form study's. |

Other changes made while applying the findings:
- §1: input hashes updated (corrected form report and results.json; the colour study's
  `dof_cap.json` re-read at `c00d644e…`, mtime 09:38 UTC: near-field cap 0.004 → 0.003, range
  0.003–0.004; far field 0.002 unchanged). The pre-check text called the 0.004 the "frame cap";
  §7 and G6 now give kept fractions at 0.002, 0.003 and 0.004.
- §7, 540-row blur table: kept-fraction ranges are now printed by `scripts/fix_tables.py` from
  the unchanged `out/blur/blur_summary.json`; four half-way values round down by 0.01 (T1 σ 0.54
  indicator 0.99 → 0.98, T2 σ 0.54 colour 0.75 → 0.74, T1 σ 0.92 indicator 0.82 → 0.81, T1 R/H
  0.002 colour 0.72 → 0.71). The data did not change.
- `blur_ours.py` without `--rows` was re-run on the 540-row control renders: `blur_summary.json`
  is byte-identical to the pre-check run, and every per-variant JSON differs only in its file
  paths [MEAS R-OI `cmp`; JSON comparison with paths removed].
