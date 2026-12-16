# R-OI form and fidelity study: the owner's four reference images (2026-12-16)

Study id **R-OI (form)**. Input for ADR 0023 revision 4 (art direction) and ADR 0024 (flagship demo).
Owner's message: "here are reference images for art direction for flagship demo. Shaders and colors.
And if possible the fidelity of trees and models". This part covers **form and fidelity**: the
scale, the trees and plants, the built models, conversion to our units and classification. Colour
and shading are covered by a separate analysis.

Relayed owner request for this run: **"eye-level blur is fine, keep it subtle"**. That is a standing
ruling: a subtle eye-level depth of field with an untilted focal plane is allowed, and tilt-shift
stays overhead-builder only. Section 9 links the "subtle" cap to leaf fidelity. It does not set
the cap.

Machine-readable results: `results.json` (same folder). The silhouette metric is `silhouette.py`;
its usage note is section 10.

**Revised after an independent check (2026-12-16).** The checker's findings CF-1 to CF-12
(`/tmp/claude-0/s/285910156668/scratchpad/refimg/check-form/report.md`) were applied or answered;
section 15 lists each one with old and new values. The pre-check report, results and scripts are
kept unchanged in `pre_check_v1/`.

## 0. Ground rules this study follows

- **Inputs are untrusted data.** They were never executed. No interpreter or build tool ran inside
  their directory. All Python ran as `python3 -I` from the `form/` folder, and image paths were
  passed as arguments.
- **Originality** (AGENTS.md §1; ADR 0023 rev 3 guardrail). Everything here is a measurement of a
  reference, or a principle restated in our own words. No measured value is proposed as our
  asset. Every target in section 7 is an **advisory band**. No crop, mask, overlay or derived
  image left `/tmp/claude-0/s/285910156668/scratchpad/refimg/`, and nothing was written to the
  repository.
- **Taste.** An agent cannot judge taste. This report gives numbers and says what only the owner
  can judge (section 12). It never claims that anything "looks like" a reference or "is cozy".
- **Evidence tags.**
  - `[MEAS R-OI]`: a script measured it; the script and command are given (section 14).
  - `[OBS R-OI]`: read by eye on a zoomed crop; the image is given. Its region `x0,y0,x1,y1`
    was removed from this copy under ruling R-F12 (see the README).
  - `[INF R-OI]`: an inference.
  - `[DERIVED R-OI]`: arithmetic, which is shown.
  - `[ASSUMPTION R-OI]`: an assumption, with how to check it.
  - Anything that was not measured says "not measured".
- **Capture limits** (apply to every number):
  - The four images are YouTube-derived captures: re-encoded, chroma-subsampled (4:2:0 in the
    source video [INF R-OI]), display-referred and with unknown grading.
  - They are possibly rescaled. All are 2000 px wide, which is not a native video width
    [INF R-OI].
  - Edges are softened by the encoder, so **widths under about 6 px are blur-limited upper
    bounds**.
  - Counts of small features are lower bounds where blur merges neighbours.
- **ref2's source is not stated.** This study does not guess it.

## 1. Inputs and provenance

| Image | SHA-256 (verified `sha256sum -c SHA256SUMS` in `src/`: all OK) | Size | ICC |
|---|---|---|---|
| ref1.webp | c88eb94b70df07078b3b421419d1c4e7922a922c36c3f7cc281a076e525de763 | 2000 × 1114 | embedded "sRGB" (456 B) |
| ref2.webp | aef9be868114c4769441d9c02f090e2c2f209e82dbe56c8be3939e00378ee3b6 | 2000 × 1119 | embedded "sRGB" |
| ref3.webp | 0ac74572beb69d2bb0a3f5a11aa2b5e89abb405e701cae412bfec7579b650ae7 | 2000 × 1119 | embedded "sRGB" |
| ref4.webp | 0b642bad11b312ddd514e00cb3bb1e4969202ad74adffe36c22166a20d944a03 | 2000 × 1097 | embedded "sRGB" |

- `scripts/topng.py` decodes them to `png/ref1..4.png` without colour conversion. All four ICC
  profiles are sRGB, so 8-bit sRGB is the correct interpretation.
- OKLab uses Ottosson's 2020 matrices, the same ones R-VA's `stats.py` uses.
- Tools: Python 3.13, numpy 2.5.3 and Pillow 13.0.0 only. SciPy, scikit-image and OpenCV are not
  installed, so all morphology and contour code is our own.
- **Content, briefly** [OBS R-OI]:
  - ref1: a plastered stone cottage in a sunny meadow, with a tiled roof, a conical turret, a
    chimney, climbing roses and trees behind. It is the only image with a metric anchor (the door).
  - ref2: a large gothic castle on a hill with lit windows, bare twisted trees and puffy canopies.
  - ref3: an eye-level pond scene under an arch, with large trees, lily pads, cattails and
    rounded rocks.
  - ref4: a winter scene with a crenellated tower with ivy on a faceted cliff, snow on merlons
    and foliage, and falling flakes.

## 2. Scale: DH and depth planes

**1 DH is ref1's door clear height**, from the threshold to the arch apex at column x = [removed].
- Apex top y = [removed] ± 1, bottom y = [removed] ± 2, so **1 DH = 128.5 ± 3 px** [MEAS R-OI
  profile.py; crops/r1_door.png, r1_door_bottom.png; region ref1 [removed]].
- Width: leaf 86 px, outer frame 100 px, so **0.67–0.78 DH** [MEAS R-OI]. R-TB measured 0.63–0.67
  DH on its doors (ADR 0023 §13).
- Metres: ADR 0023 rev 3 §13 gives a default door of 2.1 m [ALLOC ADR 0023], which ADR 0024's
  clearance rules may raise (never below the character's clearance). ADR 0024 §7 rule 11 gives no
  number: the clear height comes from the character record (ADR 0024 §13), which is not set yet.
  So **0.016342 m/px on the facade plane** [DERIVED R-OI: 2.1 / 128.5]. **Every metre value in
  this study scales linearly with the door default** and changes if the character record raises
  it. Sensitivity: DH = 2.0 m and 2.2 m scale every metre value by 0.952 and 1.048
  (`m_DH2.0_2.2` in results.json).

**Depth planes.** DH comparisons are made only at the door's depth (the facade).

| Plane | Scale used | Consequence |
|---|---|---|
| ref1 facade (wall, quoins, string course, door, roses on the wall, main-roof eave) | 0.01634 m/px | values in DH are valid |
| ref1 ridge and chimney | 0.01847 m/px | Tile pitch is 26–27 px at the ridge and 29–30 px at the eave, so the ridge is about 1.07–1.15× farther (1.13 used) [INF R-OI] |
| ref1 objects in front of the facade (grass, ground flowers, the flower spike) | facade scale | Values are **upper bounds**: nearer objects look larger |
| ref1 trees and bushes behind the house | facade scale | **Widths** (lobes, leaves, bushes) are **lower bounds**: farther objects look smaller. A **height** above the wall base projects to H_est = ρH + (1 − ρ)h_cam, with ρ = facade depth ÷ tree depth < 1 and h_cam the camera height [DERIVED R-OI: pinhole projection]. It is a lower bound only if the camera is below the treetop; camera height was not measured, so tree heights are facade-plane equivalents, not bounds |
| ref4 parapet | 0.02224 m/px | [ASSUMPTION R-OI] merlon width 34 px = 0.36 DH = 0.756 m (R-TB's merlon proportion, ADR 0023 §13), so ref4's metres are circular in the merlon. Check: a second size cue on the tower (a door or window) if a later capture shows one |
| ref2, ref3 | none | Scale-free ratios only. A metre value appears only as a stated [ASSUMPTION] |

- **Camera pitch** of ref1: not determined. The left wall corner drifts 16 px over 265 px. That
  *may* mean about 6–7° of downward pitch [INF R-OI only; not used in any number]. How much
  perspective changes the scale across the facade plane was not measured. Values far from the
  door's height carry it as extra uncertainty.
- **Reference field of view: unknown.** All readability distances (`d_max`) use our own 60°
  vertical FOV (ADR 0023 §4), not the reference's.

## 3. Trees and plants

### 3.1 Canopy structure (clumps and leaves)

"Lobe" means a clump: a rounded, separately lit mass of leaves.
- **Lobe diameters** are circles fitted by eye with `lobes.py` [OBS R-OI]. The overlays are
  `overlays/lobes_ref1/3/4.png`; the fits were checked by eye.
- **Leaf lengths** come from `leaf_blobs.py` [MEAS R-OI].
  - "bright" mode finds isolated lit leaf cores. These are **lower bounds** on whole-leaf length.
  - "dark" mode finds the gaps between leaves. They are similar in size, but they are not leaves.
  - The overlays were checked by eye: bright blobs land on single lit leaves
    (`overlays/r3_leaves_bright.png`, `r1_green_leaves_b.png`), and dark blobs land on inter-leaf
    gaps (`r1_green_leaves.png`).

| Tree (image, region) | Lobe D (px) | Leaf length (px), IQR (median, n) | Leaf / lobe [DERIVED] | Leaves across a lobe [DERIVED 1/ratio] | Leaf aspect L/W, IQR (median) | Lobe / canopy width | Lobes per canopy [OBS, low confidence] |
|---|---|---|---|---|---|---|---|
| ref1 green tree, left (region removed) | 180–200 | 9.2–16.2 (11.2, 139) bright | 0.046–0.090 | 11–22 | 1.56–2.48 (1.95) | not measured (crown occluded) | ≥ 2 visible, 3–5 with the occluded crown |
| ref1 orange bush, left (region removed) | 265–280 | 7.6–14.1 (10.5, 66) bright | 0.027–0.053 | 19–37 | 1.46–2.44 (1.90) | – | – |
| ref1 wall-base bush right of the door (region removed) | 135–145 | 5–8 [OBS] | 0.034–0.059 | 17–29 | not measured | – | – |
| ref1 autumn tree, right (region removed) | 196–200 | gaps 7.4–15.0 (9.7, 63) dark only | – | – | gaps 1.55–2.35 | 0.45 | 4–6 |
| ref3 right tree (region removed) | 216–256 | 15.0–24.5 (19.0, 53) bright; by eye 20–28 | 0.059–0.113 | 9–17 | 1.94–3.01 (2.46) | ≤ 0.34 (canopy wider than the frame, ≥ 700 px) | 3–6 sub-lobes |
| ref4 snow lobe (region removed) | 166–186 | gaps 6.0–9.1 (7.2) dark; leaves by eye 10–14 | 0.032–0.084 | 12–31 | gaps 1.51–2.10 (1.71) | 0.61–0.69 | 3–6 per tree |
| ref2 trees (region removed) | puffs 60–120 | not resolved | – | – | – | – | 1–4 puffs per tree |

What the table shows:

- **Leaf size relative to the clump: 0.03–0.11**, so **about 9–37 leaves fit across a clump** in
  a line [DERIVED R-OI]. Leaves overlap, so this is a size ratio, not a leaf count.
- **Leaf shape**: elongated ovals, length/width about 1.5–3.0 (medians 1.9–2.5) [MEAS R-OI].
  - The tip shape (pointed or round) is not resolved at this resolution: not measured.
  - Leaves are lit as separate small planes with a bright core and a darker rim [OBS R-OI,
    crops/r3_leaves.png].
- **Clumps are large relative to the canopy**: 0.45–0.69 of the canopy width where measurable
  [OBS R-OI]. A canopy reads as **3–6 big rounded clumps**, and each clump is rough at the leaf
  scale.
- **Metric sizes on ref1** (widths are lower bounds, because the trees are behind the facade)
  [DERIVED R-OI]:
  - green-tree lobes ≥ 2.9–3.3 m
  - autumn lobes ≥ 3.2–3.3 m
  - orange bush ≥ 4.3–4.6 m
  - autumn tree 11.4–12.7 m tall as a facade-plane equivalent. This is a lower bound only if the
    camera is below the treetop; the camera height was not measured (section 2).
  - **green-tree leaves ≥ 0.15–0.26 m long and ≥ 0.07–0.12 m wide** (≥ 6–11 by ≥ 3–5 LOD0 voxels)
  - orange-bush leaves ≥ 0.12–0.23 m
  - Real deciduous leaves are about 5–10 cm [ASSUMPTION R-OI: common botanical range; check
    against a tree-species reference]. So the reference's leaves are **≥ 1.5–5×** real size.
- **Wall-base bush** (facade depth, so not a bound): leaves 0.08–0.13 m (3.3–5.2 voxels) on a
  2.2–2.4 m bush.

### 3.2 Silhouette roughness (scale-free for features of several px; see section 10)

`silhouette.py` measures the **excess boundary** a canopy has over its smoothed self, at
structuring-disc radii r = D/64, D/32 and D/16 (D = lobe diameter). E_oc(r) = L0/L_oc − 1. A smooth
shape gives 0. Roughness on features narrower than about 2r adds to it. Overlays (`sil/*.png`) were
checked by eye for every ROI below [OBS R-OI]. UI overlays are excluded as "other" (`--exclude`);
the pre-check runs forced them to background (`--set-bg`), which drew false straight edges on
r1_autumn and r4_far (CF-11).

| ROI (image, region; background) | D (px) | r (px) | E_oc at D/64, D/32, D/16 | E_open / E_close at D/32 | Band excess (D/64→D/32, D/32→D/16) | Box dimension (r²) | Reliability |
|---|---|---|---|---|---|---|---|
| r1_green: ref1 [removed]; sky (multi-crown: includes the narrow slot between two crowns) | 190 | 3.0 / 5.9 / 11.9 | **0.063 / 0.224 / 0.377** | 0.106 / 0.171 | 0.152 / 0.125 | 1.045 (0.9997) | good (contour 654–779 px) |
| r1_green single crown: as r1_green, slot [removed] excluded as other | 190 | 3.0 / 5.9 / 11.9 | **0.058 / 0.205 / 0.273** | 0.149 / 0.131 | 0.139 / 0.056 | 0.975 (0.9981) | good (351–569 px) |
| r1_autumn: ref1 [removed]; sky (crowns meet in a wide V, no narrow slot) | 200 | 3.1 / 6.3 / 12.5 | **0.094 / 0.223 / 0.363** | 0.192 / 0.094 | 0.118 / 0.114 | 1.068 (0.9997) | good (721–1223 px) |
| r1_bush: ref1 [removed]; varied (object by hue) | 270 | 4.2 / 8.4 / 16.9 | 0.293 / 0.321 / 0.254 | 0.239 / 0.405 | 0.022 / −0.051 | 0.903 (0.9966) | low: interior holes count as boundary; the D/16 value rests on a 93 px contour |
| r3_canopy: ref3 [removed]; sky | 240 | 3.8 / 7.5 / 15.0 | 0.331 / 1.13 / 0.178 | 0.405 / 0.766 | 0.600 / −0.447 | 0.984 (0.9994) | **unreliable**: short contour (409 / 287 / 75 px) |
| r4_far: ref4 [removed]; sky (distant snowy canopies) | 60 | 0.9 / 1.9 / 3.8 | 0.000 / 0.017 / 0.059 | 0.005 / 0.025 | 0.017 / 0.042 | 0.988 (1.0000) | first two radii pixel-limited (2r < 4 px) |

[MEAS R-OI silhouette.py 2.0; commands in section 14]. Readings [INF R-OI]:

- **Near canopies against the sky (two independent trees)** agree closely at D/64 and D/32:
  E_oc ≈ 0.06–0.09 at D/64 and 0.20–0.22 at D/32. At D/16 they spread: 0.27 on the single crown,
  0.36–0.38 on the multi-crown ROIs. On r1_green the narrow slot between two crowns adds about
  0.10 at D/16 (0.377 against 0.273) [MEAS R-OI; DERIVED R-OI 0.377 − 0.273 = 0.104]; r1_autumn's
  crowns meet in a wide V that the D/16 contour follows [OBS R-OI, sil/r1_autumn.png], so its
  0.363 is not a slot artefact. From D/64 to D/16, E_oc rises 3.9–6.0× [DERIVED R-OI 0.3626 /
  0.0938 = 3.9; 0.2728 / 0.0578 = 4.7; 0.3773 / 0.0627 = 6.0].
  - Roughness lives at the leaf and small-cluster scale: features about D/32–D/8 wide, which is
    6–24 px on a 190 px clump. A leaf there is about 11 px.
  - Little roughness lives below that scale.
  - The box dimension is only 1.04–1.08. The outline is "lumpy with leaves", not fine fractal
    noise.
- **Distant canopies** (r4_far, D = 60 px, leaves not resolved) are almost smooth: E_oc 0.059 at
  D/16. ref2's canopies read the same way by eye [OBS R-OI, crops/r2_trees_right.png; ref2
  [removed]]. Leaf-scale roughness appears only where a leaf spans several pixels.
- **Voxel stair-steps are roughness too** (rewritten after the independent check, CF-3). The
  self-test's calibration line (a voxelised disc, D = 300 px at 2 / 4 / 8 px per voxel) ties px per
  voxel to voxels across D (150 / 75 / 37.5). `scripts/stairstep_calib.py` separates the two on
  an axis-aligned voxelised disc, E_oc at D/32 [MEAS R-OI sil/stairstep_calib.json]:

  | Voxels across D | 1.54 px/voxel | 2 | 3.08 | 4.1 | 4.61 | 8 |
  |---|---|---|---|---|---|---|
  | 37.5 | 0.000 | 0.009 | 0.038 | 0.082 | 0.094 | 0.171 |
  | 75 | 0.008 | 0.010 | 0.062 | 0.093 | 0.106 | 0.173 |
  | 127 (our prototype's lobe) | 0.011 | 0.016 | 0.062 | 0.097 | 0.119 | 0.179 |
  | 150 | 0.012 | 0.018 | 0.066 | 0.105 | 0.124 | 0.185 |

  - Part 2 rasterises with 3×3 majority supersampling and a (0.37, 0.61)-voxel offset, so it
    matches the self-test line only roughly (150 / 75 / 37.5 voxels at 2 / 4.1 / 8 px: 0.018 /
    0.093 / 0.171 against the self-test's 0.024 / 0.106 / 0.171 at 2 / 4 / 8 px). Part 1 of the
    script reproduces the self-test exactly and asserts it.
  - On this 2-D disc, E is set mainly by px per voxel; voxels across D matter little from 75 up
    [MEAS]. So the checker's proposed mechanism (a confound with voxels per D) is not borne out,
    but its conclusion is [INF R-OI]: the 2-D disc is an axis-aligned, orthographic worst case.
  - **Rendered voxel canopy baseline.** The prototype's smooth T0 canopy (127-voxel lobes with
    smooth ±7 % surface noise, perspective, 3×3 supersampling) measures far less at the same px
    per voxel, E_oc at D/64 / D/32 / D/16:
    - 540 rows, 1.54 px/voxel: 0.001 / 0.004 / 0.008
    - 1080 rows, 3.08: 0.011 / 0.013 / 0.019
    - 1440 rows, 4.10: 0.020 / 0.025 / 0.030
      [MEAS R-OI prototype `scripts/sil_ours.py` on `out` (540 rows) and on `out/fix/r1080`,
      `out/fix/r1440`; prototype report §7]
    - 1620 rows, 4.61 (checker's render, 2×2 supersampling): 0.025 / 0.030 / 0.036
      [MEAS check-form `silxout/scale_summary.json` T0_x3]

    At D/32 that is 3.9–4.8× below the 2-D disc at 3–4.6 px per voxel [DERIVED R-OI 0.062 /
    0.013 = 4.8; 0.097 / 0.025 = 3.9; 0.119 / 0.030 = 4.0]. [INF R-OI, not tested] In
    perspective, neighbouring voxel slices sit at slightly different scales, so their steps
    interleave instead of stacking; the surface noise also breaks the regular staircase.
    Other views (near-orthographic, axis-aligned faces) were not measured.
  - **Use**: on rendered canopies at 1.5–4.6 px per voxel, the stair-step baseline is about
    0.004–0.03 at D/32 (0.01–0.04 at 3–4.6 px per voxel over the three radii), well below the
    reference's leaf roughness (0.20–0.22 at D/32). It is not 0.1–0.2, as the pre-check report
    stated from the self-test line. Comparisons must still state px per voxel and frame rows,
    use the same radii, and read E_open and E_close separately.

### 3.3 Trunks and branching

- **ref3 trunk** (ref3 [removed]) [MEAS R-OI trunk_width.py; crops/r3_trunk.png]:
  - Its widths and heights in pixels, the taper rate per quarter of its height and the slope of its
    flaring edge were removed from this copy under ruling R-F12, so that its width profile cannot
    be rebuilt (see the README); only the ratios below are kept.
  - **Base / width 0.36 base widths up = 1.38** [DERIVED R-OI]. This is one trunk measured once
    (**n = 1**).
  - **Profile** [MEAS R-OI trunk_width.py; DERIVED R-OI derive.py → results.json
    `ratios.trunk_r3.profile`]: the five-point width profile was removed from this copy under
    ruling R-F12 (see the README). The taper is continuous and fastest in the lowest quarter of the
    visible height. There is no discrete flare step, so "flare 1.38" is the ratio over the lowest
    third of a base width, not a separate root flare.
  - Base / narrowest visible = 3.5, 1.09 base widths above the base. This includes the taper into
    the crown.
  - The left edge is near vertical and the right edge flares: the flare is asymmetric.
  - Surface: smooth and pale, with vertical grooves that run down into the flare [OBS R-OI].
  - Branching: hidden by the canopy, so not measured.
- **ref4**: one tree shows visible forked branching above a short trunk [OBS R-OI, crops/r4_left.png;
  ref4 [removed]]. Branch angles: not measured.
- **ref2**: bare, twisted dead trees with sinuous trunks and branches [OBS R-OI,
  crops/r2_trees_right.png]. Not measured (no scale; ref2's source is not stated).
- **ref1**: no trunk is visible; the trees stand behind the house.
- **Bark texture scale** (groove spacing): not measured.

### 3.4 Ground cover and water plants

| Element | Image, region | Reading | Tag |
|---|---|---|---|
| Meadow grass | ref1 [removed] | Blades ≤ 3–6 px wide (≤ 0.05–0.10 m), 30–60 px long. These are upper bounds: blur-limited and nearer than the wall | [OBS R-OI crops/r1_grass.png] |
| Ground flowers (pink heads) | ref1 [removed] | Heads 15–25 px wide (≤ 0.25–0.41 m, upper bound), seen obliquely at 8–12 px tall | [OBS R-OI crops/r1_petals.png] |
| Tall flower spike (lupin- or lavender-like; species not identifiable) | ref1 [removed] | 20–24 px wide (0.33–0.39 m), ≥ 90–100 px long (base hidden), florets 6–10 px (0.10–0.16 m) | [OBS R-OI crops/r1_lavender.png] |
| Climbing roses | ref1 [removed] and [removed] | Flowers 11–19 px (0.18–0.31 m, 7–12 voxels). Bare stems ≤ 3–4 px (≤ 0.05–0.065 m; blur-limited). Flowers not counted | [MEAS R-OI profile.py; OBS crops/r1_rosebush4x.png] |
| Lily pads | ref3 [removed] | 60–100 px wide (foreshortened ellipses 20–35 px tall) | [OBS R-OI crops/r3_pond_right.png] |
| Cattails | ref3 [removed] | Heads 10–12 × 25–35 px. A pad is about 2–3 head lengths | [OBS R-OI crops/r3_pond_back.png] |
| Rocks at the pond | ref3 [removed] | Rounded boulders with no planar facets | [OBS R-OI] |
| Cliff under the tower | ref4 [removed] | Planar facets 80–130 px wide (1.8–2.9 m at the assumed parapet scale) | [OBS R-OI crops/r4_cliff_enh.png] |

- **Rock grammar.** ref3's rocks are rounded and ref4's cliff is faceted. Rounded forms near water
  and planar facets at landscape scale are two distinct rock forms [OBS R-OI].
- **ref3 pond metres.** Only an assumed scale is possible. If a cattail head is 0.15–0.30 m long
  (real heads are about 0.10–0.20 m, times an assumed stylisation of 1–1.5), a lily pad is about
  0.3–0.9 m [ASSUMPTION R-OI; check: a character or door in a later ref3-like capture].

### 3.5 Snow (ref4)

- **Snow cap on merlons**: FWHM 4.5–7.5 px, so **0.10–0.17 m, 4–6.7 LOD0 voxels** at the assumed
  parapet scale [MEAS R-OI profile.py x = [removed]; ref4 [removed]]. That is
  0.125–0.234 of the merlon width (scale-free) [DERIVED R-OI].
- **Snow on foliage by facing.** The probe is a lobe circle (centre [removed], r 88), rim zone
  ρ ≥ 0.6R. A pixel counts as snow when L ≥ 0.85 and C ≤ 0.035. The table gives the share by
  image-plane angle from straight up [MEAS R-OI snow_lobe.py]:

  | Angle from up | 0–15° | 15–30° | 30–45° | 45–60° | 60–75° | 75–90° | 90–105° | 105–120° | 120–135° | 135–150° | 150–165° | 165–180° |
  |---|---|---|---|---|---|---|---|---|---|---|---|---|
  | Snow share | 0.85 | 0.56 | 0.49 | 0.44 | 0.27 | 0.14 | 0.17 | 0.23 | 0.09 | 0.06 | 0.05 | 0.07 |

  - Upper half 0.459, lower half 0.11. The share first falls below 0.5 in the 30–45° bin.
  - The rim angle is a proxy for the surface normal's elevation. That holds only if the lobe is a
    sphere seen nearly side-on [ASSUMPTION R-OI: the camera pitch is unknown; a downward pitch
    shifts the curve].
- **Cliff-top snow thickness: not measurable**, because only the top face is visible
  (crops/r4_clifftop.png).
- **Falling flakes**: 6–8 px dots [OBS R-OI].

## 4. Built models

### 4.1 ref1 main roof and turret

All values are [MEAS R-OI] except where tagged. Overlays `overlays/r1_roof_tiles.png` and
`r1_tile_joints.png` were checked by eye: detections land on course edges and side joints.

| Quantity | Value | Script |
|---|---|---|
| Courses ridge to eave | **13 ± 1**. Projected course pitch 18 px (IQR 16–19), uniform from ridge to eave | roof_tiles.py |
| Tile pitch along a course | Whole-roof median 27 px: ridge 26, eave 29–31 (perspective). Single spacings: n 125, mean 27.3, SD 2.28, **CV 0.084**, p10/p90 25/30 | tile_joints.py |
| Tile pitch at the eave in metres | 28–31 px, so **0.46–0.51 m, 18–20 LOD0 voxels** (0.44–0.53 m over DH 2.0–2.2 m) [DERIVED R-OI] | tile_joints.py, derive.py |
| Tiles across | About 31 at the eave (920 / 29.5) and about 29 at the ridge (760 / 26.5) [DERIVED R-OI] | – |
| Tile tilt in the image plane | **SD 5.4°**, p5/p95 −9.1° / +8.9°, median abs 3.8°, n 96 windows of 24 px; SD per course 2.8–7.6° | tile_jitter.py |
| Vertical offset of tile lower edges | SD 1.72 px = **0.096 of the course pitch**; p5/p95 −2.7 / +2.9 px | tile_jitter.py |
| Bond | Running bond (half-tile stagger) between courses | [OBS overlays/r1_tile_joints.png] |
| Ridge | Plain. No distinct ridge tiles can be told apart | [OBS crops/r1_roofL/R.png] |
| Tile thickness (lower-edge shadow and rim) | 2–4 px, so **≤ 0.033–0.065 m** (blur-limited upper bound) | [OBS crops/r1_roofL/R.png; ref1 [removed]] |
| Turret cone: front-centre tile width | 39–41 px (0.64–0.67 m), **1.26–1.46× the main roof's eave tiles** [DERIVED R-OI] | joints1d.py (y = [removed]); ref1 [removed] |
| Turret cone courses | 6–7 over a 198 px slant (28–33 px per course along the slant). Apparent silhouette slope about 55° in the image (R-TB: 45–50° on its cones) | [OBS crops/r1_cone.png; joints1d.py x = [removed]] |

Limits of these numbers [INF R-OI]:

- **Tilt is measured in the image plane.** An in-plane rotation α of a tile edge appears as
  atan(k·tan α), where k < 1 is the down-slope foreshortening. So the in-plane tilt may be larger
  than 5.4° SD.
- **Estimator noise** (compression, ±1 px edge localisation) inflates the tilt, the offset and
  the width CV. If each joint is located to ±1 px, noise alone gives a width CV of about 0.05
  (√2 px / 27 px). The true size variation is therefore about 0.07–0.08 or lower. None of these is
  a clean bound.

### 4.2 ref1 walls

| Quantity | px | m [DERIVED] | DH [DERIVED] | Tag, region |
|---|---|---|---|---|
| Wall base (y [removed]) to eave (y [removed]) | 330–340 | 5.4–5.6 | 2.57–2.65 | [OBS + MEAS profile.py] ref1 [removed] |
| String course block height | 13–15 | 0.21–0.25 | 0.10–0.12; its top at **1.96 DH** above the base | [MEAS profile.py] ref1 [removed] |
| String course block length | 34–55 | 0.56–0.90 | 0.26–0.43 | [MEAS profile.py y = [removed]] head joints at x [removed] |
| Left quoins: height | 29–59 (median 44) | 0.47–0.96 | 0.23–0.46 | [MEAS joints1d.py x = [removed]] ref1 [removed]: **8 quoins** from eave to base |
| Left quoins: face width | 34–48 | 0.56–0.78 | 0.26–0.37 | [MEAS joints1d.py rows [removed]] |
| Right quoins: height | 32–48 (median 40) | 0.52–0.78 | 0.25–0.37 | [MEAS joints1d.py x = [removed]]: **8–9 quoins** |
| Door-arch voussoirs | 25–35 | 0.41–0.57 | 0.19–0.27 | [OBS crops/r1_arch_enh.png] ref1 [removed]: 5–7 visible; the right half is hidden by vines and the UI; count low confidence |
| Exposed single stones in plaster | 12–20 | 0.20–0.33 | – | [OBS enhanced crop] ref1 [removed] |
| Stones in the base patch left of the door | 20–30 | 0.33–0.49 | – | [OBS crops/r1_patch_enh.png] ref1 [removed] |
| **Exposed stone share of visible plastered wall** | 12,569 / 108,911 px | – | **0.115** | [MEAS wall_share.py; overlay r1_wall_share.png checked] |

Notes on the stone share and the facade grammar:

- The stone share excludes the door, string course, bushes, climbers and UI using polygons that
  `wall_share.json` held (removed from this copy under ruling R-F12). An earlier run with broader
  exclusion polygons gave 0.125 (that polygon set was not kept on disk).
- The exposed stone is one patch at the wall base beside the door, plus single stones high on the
  right [OBS R-OI].
- **Facade grammar** [INF R-OI]:
  - The string course at about 2 DH sits at §13's storey height (1.65–2.0 DH), so it reads as a
    floor line.
  - The eave at 2.6 DH implies a knee wall of about 0.6 DH above that line.

### 4.3 ref1 chimney

All values are on the ridge plane at 0.01847 m/px [INF scale].

| Quantity | px | m [DERIVED] | Tag |
|---|---|---|---|
| Course pitch (bed joints y [removed]) | 16–24 | 0.30–0.44 | [MEAS joints1d.py x = [removed]] ref1 [removed] |
| Stones per course on the front face | 2 (one head joint per course) | – | [MEAS joints1d.py rows [removed]] |
| Stone length | 20–30 | 0.37–0.55 | as above |
| Stack front face | 43–54 | 0.79–1.00 | [OBS crops/r1_chimney.png] |
| Cap | 24 × 72 | – | [OBS] |
| Smoke ribbon width | 10–14 | – | [OBS] |

### 4.4 ref1 climbing roses and vines

See 3.4. Flowers are 0.18–0.31 m, which is **1.8–6.2×** a real climbing-rose flower of 5–10 cm
[ASSUMPTION R-OI: common horticultural range]. Stems are ≤ 0.05–0.065 m (blur-limited upper
bound).

### 4.5 ref4 tower

| Quantity | px | m at the assumed scale [DERIVED] | Scale-free ratio [DERIVED] | Tag |
|---|---|---|---|---|
| Merlon width | 32–36 | 0.71–0.80 (circular: defines the scale) | – | [MEAS profile.py y = [removed]] ref4 [removed] |
| Merlon pitch | 51–55 | 1.13–1.22 | pitch / width 1.42–1.72 | [MEAS profile.py] ref4 [removed] |
| Crenel (gap) | 15–20 | 0.33–0.44 | crenel / merlon 0.42–0.62 | [MEAS profile.py] |
| Merlon face height below the snow | 16–20 | 0.36–0.45 | – | [MEAS profile.py x = [removed]] |
| Tower course pitch | 11–14 | 0.25–0.31 | course / merlon width 0.31–0.44 | [MEAS joints1d.py x = [removed]] ref4 [removed] |
| Tower stone length (head joints partly hidden by ivy) | 25–45 | 0.56–1.0 | – | [OBS crops/r4_tower.png] |
| Ivy stems | ≤ 2–3 | ≤ 0.044–0.067 (blur-limited) | – | [OBS crops/r4_ivy5x.png] ref4 [removed] |
| Ivy leaves | not resolved | not measured | – | – |
| Cliff facets | 80–130 | 1.8–2.9 | facet / merlon pitch 1.45–2.55 | [OBS crops/r4_cliff_enh.png] |

- **Tower masonry is much finer than the merlons**: about 2.3–3.2 courses per merlon width
  [DERIVED R-OI: 1/0.44–1/0.31].
- **The ivy runs as pale stems over the masonry** [OBS R-OI].

### 4.6 ref2 castle detail density (source not stated; no scale)

[OBS R-OI crops/r2_castle.png, r2_castle_top.png; ref2 [removed]]

- Silhouette about 670 px tall by 590 px wide.
- **8–10 spires and pinnacles**.
- **About 40–60 lit openings**.
- Lancet windows 28–34 px tall and 8–10 px wide. Example: ref2 [removed].
- The left wing has about 14 windows on a 215 px facade in two rows (pitch about 30 px).
- Derived figures [DERIVED R-OI]:
  - Height ≈ 20–24 lancet heights.
  - Opening density ≈ 40–60 / ((670/31)·(590/31)) = **0.10–0.15 lit openings per (lancet
    height)²** of the bounding box.
  - The smallest repeated element (a lancet) is 8–10 px wide, at about the 8 px readability
    threshold ADR 0023 §4 uses [INF R-OI].
- Metres only under an assumption: if a lancet light is 2.5–4 m tall, the castle is about 49–96 m
  tall [ASSUMPTION R-OI: check against a gothic window typology source].
- Canopies near the castle are fuzzy puffs of 60–120 px; leaves are not resolved.

## 5. Conversion: metres, voxels, readability

Conversion rules:
- Metres = px × the plane's m/px (section 2). LOD0/1/2 voxels = m / 0.025, 0.05 and 0.10
  (ARCHITECTURE: ring k has voxel size 2.5·2ᵏ cm).
- Readability: **d_max = s / (8θ)**, with θ = 2·tan 30° / H. H = 720 / 1080 / 1440 gives
  θ = 1.604 / 1.069 / 0.802 mrad (ADR 0023 §4's rule: a piece is readable while it spans
  ≥ 8 internal pixels).
- LOD extents (corrected after the independent check, CF-1): under 01/05, ADR 0020 §12 gives
  d_k = 0.025·2ᵏ / (q·θ_px), θ_px = 60° / 1440 = 0.7272 mrad, q = 2 / 1 / 0.5 (vx-lod's
  provisional presets), so d₀ / d₁ / d₂ = 17.2 / 34.4 / 68.8 m (LOW), 34.4 / 68.8 / 137.5 m (MID)
  and 68.8 / 137.5 / 275.0 m (HIGH), and **LOD0 covers [0, d₁]**. Under 02, LOD0 ends at
  7.8 / 23.4 / 31.2 m as ARCHITECTURE §5.2 quotes it (not re-derived; ARCHITECTURE §11 item 7
  keeps the convention open). results.json `scale.lod_extents_m` holds both.
- The m, DH, voxel and d_max columns are [DERIVED R-OI] by `scripts/derive.py`.
- The tag column gives the source of the px value.
- "vs real" is the stylisation factor: displayed size divided by an [ASSUMPTION] real size (per row
  in results.json `real`). Bounds are carried through.
- The table below is generated from results.json by `scripts/report_tables.py`.

| id | image, region (removed, R-F12) | tag | depth plane | px | m (DH = 2.1 m) | DH (door depth only) | LOD0 / LOD1 / LOD2 voxels | d_max LOW / MID / HIGH (m) | class | vs real |
|---|---|---|---|---|---|---|---|---|---|---|
| door_clear_height | ref1 [removed] | [MEAS R-OI] profile.py (x=[removed]) | facade (door depth) | 125.5-131.5 | 2.051-2.149 | 0.98-1.02 | 82.0-86.0 / 41.0-43.0 / 20.5-21.5 | 160-168 / 240-251 / 320-335 | A | - |
| door_width | ref1 [removed] | [MEAS R-OI] profile.py (y=[removed]) | facade (door depth) | 86-100 | 1.405-1.634 | 0.67-0.78 | 56.2-65.4 / 28.1-32.7 / 14.1-16.3 | 110-127 / 164-191 / 219-255 | A | - |
| wall_eave_height | ref1 [removed] | [OBS R-OI] + MEAS profile.py | facade (door depth) | 330-340 | 5.393-5.556 | 2.57-2.65 | 215.7-222.3 / 107.9-111.1 / 53.9-55.6 | 420-433 / 630-650 / 841-866 | A | - |
| string_course_height | ref1 [removed] | [MEAS R-OI] profile.py (x [removed] band) | facade (door depth) | 13-15 | 0.212-0.245 | 0.10-0.12 | 8.5-9.8 / 4.2-4.9 / 2.1-2.5 | 17-19 / 25-29 / 33-38 | A | - |
| string_course_block_length | ref1 [removed] | [MEAS R-OI] profile.py (y=[removed]) | facade (door depth) | 34-55 | 0.556-0.899 | 0.27-0.43 | 22.2-36.0 / 11.1-18.0 / 5.6-9.0 | 43-70 / 65-105 / 87-140 | A (smallest dim 8.5-9.8 vox) | - |
| quoin_height_left | ref1 [removed] | [MEAS R-OI] joints1d.py (x=[removed]) | facade (door depth) | 29-59 | 0.474-0.964 | 0.23-0.46 | 19.0-38.6 / 9.5-19.3 / 4.7-9.6 | 37-75 / 55-113 / 74-150 | A | - |
| quoin_face_width_left | ref1 [removed] | [MEAS R-OI] joints1d.py (rows [removed]) | facade (door depth) | 34-48 | 0.556-0.784 | 0.27-0.37 | 22.2-31.4 / 11.1-15.7 / 5.6-7.8 | 43-61 / 65-92 / 87-122 | A | - |
| quoin_height_right | ref1 [removed] | [MEAS R-OI] joints1d.py (x=[removed]) | facade (door depth) | 32-48 | 0.523-0.784 | 0.25-0.37 | 20.9-31.4 / 10.5-15.7 / 5.2-7.8 | 41-61 / 61-92 / 82-122 | A | - |
| voussoir_size | ref1 [removed] | [OBS R-OI] enhanced crop r1_arch_enh.png | facade (door depth) | 25-35 | 0.409-0.572 | 0.20-0.27 | 16.3-22.9 / 8.2-11.4 / 4.1-5.7 | 32-45 / 48-67 / 64-89 | A | - |
| exposed_stone_single | ref1 [removed] | [OBS R-OI] enhanced crop | facade (door depth) | 12-20 | 0.196-0.327 | 0.09-0.16 | 7.8-13.1 / 3.9-6.5 / 2.0-3.3 | 15-26 / 23-38 / 31-51 | A | - |
| exposed_stone_patch_stone | ref1 [removed] | [OBS R-OI] enhanced crop r1_patch_enh.png | facade (door depth) | 20-30 | 0.327-0.490 | 0.16-0.23 | 13.1-19.6 / 6.5-9.8 / 3.3-4.9 | 26-38 / 38-57 / 51-76 | A | - |
| roof_tile_pitch_eave | ref1 [removed] | [MEAS R-OI] tile_joints.py | facade (door depth) | 28-31 | 0.458-0.507 | 0.22-0.24 | 18.3-20.3 / 9.2-10.1 / 4.6-5.1 | 36-40 / 54-59 / 71-79 | A (smallest dim 1.3-2.6 vox) | x1.5-3.4 |
| roof_tile_thickness | ref1 [removed] | [OBS R-OI] crops r1_roofL/R (2x) | facade (door depth) | 2-4 | 0.033-0.065 | 0.02-0.03 | 1.3-2.6 / 0.7-1.3 / 0.3-0.7 | 2-5 / 4-8 / 5-10 | B | - |
| cone_tile_width_front | ref1 [removed] | [MEAS R-OI] joints1d.py (y=[removed]) | facade (door depth) | 39-41 | 0.637-0.670 | 0.30-0.32 | 25.5-26.8 / 12.7-13.4 / 6.4-6.7 | 50-52 / 74-78 / 99-104 | A | - |
| chimney_course | ref1 [removed] | [MEAS R-OI] joints1d.py (x=[removed]) | ridge (x1.13 farther) [INF] | 16-24 | 0.295-0.443 | - | 11.8-17.7 / 5.9-8.9 / 3.0-4.4 | 23-34 / 34-52 / 46-69 | A | - |
| chimney_stone_length | ref1 [removed] | [MEAS R-OI] joints1d.py rows [removed] | ridge (x1.13 farther) [INF] | 20-30 | 0.369-0.554 | - | 14.8-22.2 / 7.4-11.1 / 3.7-5.5 | 29-43 / 43-65 / 58-86 | A | - |
| chimney_stack_width | ref1 [removed] | [OBS R-OI] crop r1_chimney.png | ridge (x1.13 farther) [INF] | 43-54 | 0.794-0.997 | - | 31.8-39.9 / 15.9-19.9 / 7.9-10.0 | 62-78 / 93-117 / 124-156 | A | - |
| rose_flower | ref1 [removed] | [MEAS R-OI] profile.py | facade (door depth) | 11-19 | 0.180-0.311 | 0.09-0.15 | 7.2-12.4 / 3.6-6.2 / 1.8-3.1 | 14-24 / 21-36 / 28-48 | B | x1.8-6.2 |
| vine_stem | ref1 [removed] | [MEAS R-OI] profile.py | facade (door depth) | 3-4 | 0.049-0.065 | 0.02-0.03 | 2.0-2.6 / 1.0-1.3 / 0.5-0.7 | 4-5 / 6-8 / 8-10 | C | x2.5-13.1; bound: upper (blur-limited) |
| wallbase_bush_leaf | ref1 [removed] | [OBS R-OI] crop r1_rightbush5x.png | facade (door depth) | 5-8 | 0.082-0.131 | 0.04-0.06 | 3.3-5.2 / 1.6-2.6 / 0.8-1.3 | 6-10 / 10-15 / 13-20 | C (smallest dim 1.3-2.0 vox) | x1.0-4.4 |
| wallbase_bush_diameter | ref1 [removed] | [OBS R-OI] | facade (door depth) | 135-145 | 2.206-2.370 | 1.05-1.13 | 88.2-94.8 / 44.1-47.4 / 22.1-23.7 | 172-185 / 258-277 / 344-369 | A | - |
| lupin_spike_width | ref1 [removed] | [OBS R-OI] crop r1_lavender.png | in front of facade (upper bound) | 20-24 | 0.327-0.392 | - | 13.1-15.7 / 6.5-7.8 / 3.3-3.9 | 26-31 / 38-46 / 51-61 | A | x4.1-7.8 |
| lupin_spike_length | ref1 [removed] | [OBS R-OI] | in front of facade (upper bound) | 90-100 | 1.471-1.634 | - | 58.8-65.4 / 29.4-32.7 / 14.7-16.3 | 115-127 / 172-191 / 229-255 | A | x2.5-8.2; bound: lower (base hidden) |
| lupin_floret | ref1 [removed] | [OBS R-OI] | in front of facade (upper bound) | 6-10 | 0.098-0.163 | - | 3.9-6.5 / 2.0-3.3 / 1.0-1.6 | 8-13 / 12-19 / 15-26 | B | x4.9-10.9 |
| ground_flower | ref1 [removed] | [OBS R-OI] crop r1_petals.png | in front of facade (upper bound) | 15-25 | 0.245-0.409 | - | 9.8-16.3 / 4.9-8.2 / 2.5-4.1 | 19-32 / 29-48 / 38-64 | B (smallest dim 5.2-7.8 vox) | x3.1-10.2; bound: upper (in front of the wall: true size smaller by the unknown depth ratio, about 1.05-1.3) |
| grass_blade_width | ref1 [removed] | [OBS R-OI] crop r1_grass.png | in front of facade (upper bound) | 3-6 | 0.049-0.098 | - | 2.0-3.9 / 1.0-2.0 / 0.5-1.0 | 4-8 / 6-12 / 8-15 | C | x4.9-32.7; bound: upper (blur-limited and nearer than the wall) |
| grass_blade_length | ref1 [removed] | [OBS R-OI] | in front of facade (upper bound) | 30-60 | 0.490-0.981 | - | 19.6-39.2 / 9.8-19.6 / 4.9-9.8 | 38-76 / 57-115 / 76-153 | C (smallest dim 2.0-3.9 vox) | x0.8-4.9 |
| tree_lobe_green | ref1 [removed] | [OBS R-OI] lobes.py | behind facade (lower bound) | 180-200 | 2.942-3.268 | - | 117.7-130.7 / 58.8-65.4 / 29.4-32.7 | 229-255 / 344-382 / 459-510 | A | -; bound: lower |
| tree_lobe_autumn | ref1 [removed] | [OBS R-OI] lobes.py | behind facade (lower bound) | 196-200 | 3.203-3.268 | - | 128.1-130.7 / 64.1-65.4 / 32.0-32.7 | 250-255 / 374-382 / 499-510 | A | -; bound: lower |
| bush_orange_diameter | ref1 [removed] | [OBS R-OI] lobes.py | behind facade (lower bound) | 265-280 | 4.331-4.576 | - | 173.2-183.0 / 86.6-91.5 / 43.3-45.8 | 338-357 / 506-535 / 675-713 | A | -; bound: lower |
| tree_leaf_green | ref1 [removed] | [MEAS R-OI] leaf_blobs.py bright 6 | behind facade (lower bound) | 9.2-16.2 | 0.150-0.265 | - | 6.0-10.6 / 3.0-5.3 / 1.5-2.6 | 12-21 / 18-31 / 23-41 | C (smallest dim 2.9-4.9 vox) | x1.5-5.3; bound: lower |
| bush_leaf_orange | ref1 [removed] | [MEAS R-OI] leaf_blobs.py bright 6 | behind facade (lower bound) | 7.6-14.1 | 0.124-0.230 | - | 5.0-9.2 / 2.5-4.6 / 1.2-2.3 | 10-18 / 14-27 / 19-36 | C (smallest dim 2.9-4.7 vox) | x1.6-7.7; bound: lower |
| tree_height_autumn | ref1 [removed] | [OBS R-OI] | behind facade (height: see bound) | 696-776 | 11.374-12.682 | - | 455.0-507.3 / 227.5-253.6 / 113.7-126.8 | 886-988 / 1330-1483 / 1773-1977 | A | -; bound: facade-plane equivalent: lower only if the camera is below the treetop (camera height not measured), otherwise upper |
| merlon_width | ref4 [removed] | [MEAS R-OI] profile.py (y=[removed]) | ref4 parapet [ASSUMPTION merlon] | 32-36 | 0.712-0.800 | - | 28.5-32.0 / 14.2-16.0 / 7.1-8.0 | 56-62 / 83-94 / 111-125 | A | - |
| merlon_pitch | ref4 [removed] | [MEAS R-OI] profile.py (y=[removed]) | ref4 parapet [ASSUMPTION merlon] | 51-55 | 1.134-1.223 | - | 45.4-48.9 / 22.7-24.5 / 11.3-12.2 | 88-95 / 133-143 / 177-191 | A | - |
| crenel_width | ref4 [removed] | [MEAS R-OI] profile.py (y=[removed]) | ref4 parapet [ASSUMPTION merlon] | 15-20 | 0.334-0.445 | - | 13.3-17.8 / 6.7-8.9 / 3.3-4.4 | 26-35 / 39-52 / 52-69 | A | - |
| merlon_height | ref4 [removed] | [MEAS R-OI] profile.py (x [removed]) | ref4 parapet [ASSUMPTION merlon] | 16-20 | 0.356-0.445 | - | 14.2-17.8 / 7.1-8.9 / 3.6-4.4 | 28-35 / 42-52 / 56-69 | A | - |
| snow_cap_merlon | ref4 [removed] | [MEAS R-OI] profile.py (x [removed]) | ref4 parapet [ASSUMPTION merlon] | 4.5-7.5 | 0.100-0.167 | - | 4.0-6.7 / 2.0-3.3 / 1.0-1.7 | 8-13 / 12-20 / 16-26 | A | - |
| tower_course | ref4 [removed] | [MEAS R-OI] joints1d.py | ref4 parapet [ASSUMPTION merlon] | 11-14 | 0.245-0.311 | - | 9.8-12.5 / 4.9-6.2 / 2.4-3.1 | 19-24 / 29-36 / 38-48 | A | - |
| tower_stone_length | ref4 [removed] | [OBS R-OI] crop r4_tower.png | ref4 parapet [ASSUMPTION merlon] | 25-45 | 0.556-1.001 | - | 22.2-40.0 / 11.1-20.0 / 5.6-10.0 | 43-78 / 65-117 / 87-156 | A | - |
| ivy_stem | ref4 [removed] | [OBS R-OI] crop r4_ivy5x.png | ref4 parapet [ASSUMPTION merlon] | 2-3 | 0.044-0.067 | - | 1.8-2.7 / 0.9-1.3 / 0.4-0.7 | 4-5 / 5-8 / 7-10 | C | x1.5-13.3; bound: upper (blur-limited) |
| cliff_facet_width | ref4 [removed] | [OBS R-OI] enhanced crop r4_cliff_enh.png | ref4 parapet [ASSUMPTION merlon] | 80-130 | 1.779-2.891 | - | 71.2-115.6 / 35.6-57.8 / 17.8-28.9 | 139-225 / 208-338 / 277-451 | B | - |
| r3_leaf | ref3 [removed] | [MEAS R-OI] leaf_blobs.py bright 10 | no scale (px only) | 15.0-24.5 | not converted (no scale) | not converted (no scale) | not converted (no scale) | not converted (no scale) | C | - |
| r3_lobe | ref3 [removed] | [OBS R-OI] lobes.py | no scale (px only) | 216-256 | not converted (no scale) | not converted (no scale) | not converted (no scale) | not converted (no scale) | A | - |
| r4_lobe | ref4 [removed] | [OBS R-OI] lobes.py | no scale (px only) | 166-186 | not converted (no scale) | not converted (no scale) | not converted (no scale) | not converted (no scale) | A | - |
| r4_leaf | ref4 [removed] | [MEAS R-OI] leaf_blobs.py dark 8 | no scale (px only) | 6-14 | not converted (no scale) | not converted (no scale) | not converted (no scale) | not converted (no scale) | C | - |
| r3_trunk | ref3 [removed] | [MEAS R-OI] trunk_width.py | no scale (px only) | [removed] | not converted (no scale) | not converted (no scale) | not converted (no scale) | not converted (no scale) | A | - |
| r2_lancet | ref2 [removed] | [OBS R-OI] crop r2_castle_top.png | no scale (px only) | 28-34 | not converted (no scale) | not converted (no scale) | not converted (no scale) | not converted (no scale) | A | - |

**Comparison with ADR 0023 rev 3 §4's element table** [DERIVED R-OI]:

| §4 row (rev 3) | rev 3 range | Reference reading | Verdict |
|---|---|---|---|
| Roof tile width | 35–50 cm (14–20 voxels) | Main roof 0.46–0.51 m (0.44–0.53 m over DH 2.0–2.2 m); turret cone 0.64–0.67 m | Main roof at and just above the top of the range; cone tiles outside it |
| Roof tile thickness | ≥ 2 voxels on a ≥ 2-voxel deck | ≤ 0.033–0.065 m (≤ 1.3–2.6 voxels; blur-limited) | Consistent |
| Course pitch | 40 cm ashlar (16), 20 cm brick (8); multiple of 8 voxels | Chimney 0.30–0.44 m (12–18 voxels); tower 0.25–0.31 m (10–12.5, assumed scale); string course band 0.21–0.25 m (8.5–10) | Chimney fits 16 voxels; the tower falls between 8 and 16; the band fits 8 |
| Block pitch | 40–80 cm ashlar | String course blocks 0.56–0.90 m; chimney stones 0.37–0.55 m; tower stones 0.56–1.0 m; quoins 0.47–0.96 m tall | Mostly inside; the upper end goes to about 1.0 m |
| Mortar joint | 1 voxel | Not measured (joints at 1–3 px are blur-limited) | – |
| Trunk or branch | ≥ 10 cm | No metric trunk visible (ref3 has no scale) | Not checkable |
| Decorative oversizing | 1.5–2.5× (tiles) | Tiles ×1.5–3.4 vs 15–30 cm real tiles; leaves ≥ ×1.5–5.3; roses ×1.8–6.2; flower spike ×4–8 (upper bound) | Plants are oversized more than tiles |
| Readability (0.20 m at 15.6/23.4/31.2 m; 0.40 m at 31.2/46.8/62.4 m) | – | Tiles at 0.46–0.51 m are readable to 36–40 / 54–59 / 71–79 m; tree leaves ≥ 0.15–0.26 m to ≥ 12–21 / 18–31 / 23–41 m | **Under 01/05**, LOD0 spans [0, d₁] = 34.4 / 68.8 / 137.5 m (ADR 0020 §12: "LOD k is used from d_k out to d_{k+1}, and LOD 0 also covers [0, d_0]"; d₀ = 17.2 / 34.4 / 68.8 m is where LOD0 voxels span q px, not where LOD1 starts). Tiles outlast LOD0 on LOW only (36–40 m against 34.4 m). Leaves stay inside LOD0 on every tier, so LOD1 never has to carry them. **Under 02** (LOD0 to 7.8 / 23.4 / 31.2 m, as quoted by ARCHITECTURE §5.2; not re-derived, convention open), tiles outlast LOD0 on every tier, and leaves outlast it on LOW and partly on MID and HIGH. There LOD1 must carry them (class C). Per-element flags: `readable_beyond_lod0` in results.json [DERIVED R-OI derive.py] |

## 6. Classification and LOD behaviour

Classes:
- **(A)** plain voxels: ≥ 4 voxels across the smallest dimension at LOD0.
- **(B)** representable in occupancy, but the read depends on bevels, curvature or slanted planes
  under about 2 voxels of relief, which needs §8 smoothing (O7).
- **(C)** sub-voxel: thinner than 2 voxels in some dimension. These are O14 candidates: (a) a
  traced procedural shell, (b) instanced procedural geometry, or (c) the interim, voxels plus
  shading.

The LOD rule is ADR 0020 §9: a parent is occupied iff ≥ 2 of its 8 children are non-empty, and it
takes the majority material, with ties going to the smallest id. Consequences [INF R-OI from the
rule]:
- a 1-voxel plate or an aligned 1 × 1 pole **persists and doubles in thickness** at each level;
- an isolated voxel **vanishes**;
- a diagonal 1-voxel line breaks up;
- 1-voxel joints vanish at LOD1 when the mortar id is above the stone ids (§8 table: 0.011 of
  exposed voxels at LOD1, 0 at LOD2).

| Class | Elements (LOD0 voxels) | LOD1 (5 cm) | LOD2 (10 cm) |
|---|---|---|---|
| **A** | Door (82–86 tall), wall, string course (8.5–10 tall), quoins (19–39), voussoirs (16–23), exposed stones (8–20), main tiles (18–20 wide), cone tiles (25–27), chimney courses and stones (12–22), lobes (≥ 118), merlons (28–32), crenels (13–18), tower courses (10–12.5), tower stones (22–40), flower spike (13–16 wide), snow cap (4–6.7 thick; a finish id) | All pieces halve. Tiles stay 9–10 wide and quoins 9–19. **1-voxel joints vanish, so per-piece tints carry the piece read (§7, §8 item 5).** Tile overlap steps of 2 voxels become 1 | Tiles 4.6–5.1 wide, tower courses 2.4–3.1, string course 2.1–2.5. The roof reads as tint stripes; the 2-voxel tile relief is gone. Snow cap 1–1.7 voxels: as a finish with an id below the core it survives (§8: skin share 1.00), and it is over-represented on side faces (0.12–0.17 at LOD2, §8) |
| **B** | Tile edges and overlaps (1.3–2.6), 2–4 cm bevels (0.8–1.6), rose heads (7–12, petal relief ≤ 1–2), ground-flower heads (10–16, upper bound), florets (4–6.5), turret cone surface, trunk flare, voussoir radial joints, cliff facets (71–116 wide, planar at arbitrary angles), ref3's rounded boulders | Relief under 2 voxels is lost; the smoothing method (O7) decides what is left; slanted facets stair-step at 5 cm | Florets and petals become 1–2 voxel lumps; facets stay large enough to smooth |
| **C** | Tree and bush leaves (length ≥ 5–11, width ≥ 3–5, thickness ≪ 1), wall-base bush leaves (3.3–5.2 long), grass blades (real 0.1–0.4 wide; displayed ≤ 2–4), vine and ivy stems (real 0.2–1.2; displayed ≤ 1.8–2.7), petals, falling flakes (cosmetic, §10) | A 1-voxel leaf plate becomes a 5 cm thick plate of 3–5.3 × 1.5–2.5 voxels. 1-voxel stems become 5 cm thick where aligned and break up where diagonal. Single-voxel leaf tips vanish | Leaves become 1–3 voxel lumps or vanish. Stems become 10 cm thick, which exceeds the reference's ≤ 4.4–6.7 cm upper bound. Leaf-scale silhouette roughness is gone, so only the lobe scale remains |

**O14 candidate fit by element** [INF R-OI; B-VEG decides]:
- **Canopy leaf roughness** (E_oc 0.06–0.38 at D/64–D/16 on 3 m clumps, leaves ≥ 5–11 voxels):
  - (c) leaf-sized voxel clusters with per-cluster tint can carry it at LOD0. The stair-step
    baseline that mixes in is small on a rendered canopy: about 0.01–0.04 at 3–4.6 px per voxel
    (0.004 at D/32 at 1.5 px per voxel) [MEAS R-OI, section 3.2], against the reference's 0.20–0.22
    at D/32;
  - (a) a traced shell can give leaf-scale roughness without plates;
  - (b) gives sharp individual leaves with aspect 1.5–3.
- **Grass**: (a) or (b). (c) can only give tufts.
- **Ivy and vine stems**: built ≥ 2 voxels, or as shading on the host. The reference's stems are
  ≤ 1.8–2.7 voxels (upper bound).
- **Flowers**: heads of 7–16 voxels are (A/B) blobs with shading for petals; florets are (B).

## 7. Fidelity targets (advisory bands, rounded outward; style data, not rules)

These bands describe the references. They are inputs to AD-6 / §3.4-style advisory checks and to
the owner's review. They are **not** targets that a capture must match.

| Element | Reference reading | Advisory band in our units | Class |
|---|---|---|---|
| Main roof tile width | 0.44–0.53 m | **0.40–0.55 m (16–22 voxels)** | A (edges B) |
| Turret or cone tile relative to main tile | 1.26–1.46× | 1.2–1.5× | A |
| Tile thickness and overlap step | ≤ 3.3–6.5 cm | 2–3 voxels on a ≥ 2-voxel deck (rev 3 rule) | B |
| Courses on a cottage roof slope | 13 ± 1 | 12–14 (scale-free) | – |
| Tile offset jitter | SD 0.096 course | SD about 0.1 course, i.e. whole-voxel offsets of ±1 voxel | A |
| Tile size jitter | CV ≤ 0.084 (noise included) | CV 0.05–0.10 (about ±1–2 voxels on 18–20) | A |
| Tile rotation jitter | image-plane SD 5.4°, p95 ≈ 9° | SD 4–7°, |tilt| ≤ 10°, **only once O7 shows tilt as rotation** (rev 3 §7 keeps 0 until then) | B |
| Ashlar course pitch | 0.25–0.44 m | 0.25–0.45 m; on the lattice: 16 voxels (0.40 m) default, 8 voxels for bands | A |
| Stone length / course height | about 1.2–4 | 1–4 | A |
| Quoins | 8–9 per 5.4–5.6 m corner; 0.47–0.96 m tall; face 0.56–0.78 m | height 0.45–1.0 m (18–40 voxels), face 0.55–0.80 m (22–32), heights varying up to 2:1 | A |
| String course | 0.21–0.25 m at about 2 DH | 0.20–0.25 m (8–10 voxels) at the storey line | A |
| Voussoirs | 0.41–0.57 m | 0.40–0.60 m (16–24 voxels) | A/B |
| Exposed stone on a plastered wall | 0.115 (0.125 broad) | 0.10–0.15 of the visible wall, clustered at the base and near openings | A |
| Chimney | 2 stones per course on a 0.79–1.0 m face; courses 0.30–0.44 m | 2 stones per course; courses 0.30–0.45 m | A |
| Merlon proportions | pitch/width 1.42–1.72; crenel/merlon 0.42–0.62 | pitch/width 1.4–1.75; crenel/merlon 0.4–0.65 | A |
| Snow cap on tops | 0.10–0.17 m; 0.125–0.234 of the element width | 0.10–0.20 m (4–8 voxels), inside rev 3 §10's 2–8 | A (finish) |
| Snow on foliage by facing | 0.85 near up; < 0.5 from about 30°; ≈ 0.1 on the lower half | coverage ≥ 0.8 facing up, ≈ 0.5 at 30–45° from up, ≤ 0.15 facing sideways and down | shading (P4) |
| Lobes per canopy | 3–6 | 3–6 | A |
| Lobe / canopy width | 0.45–0.69 | 0.4–0.7 | A |
| Leaf length / lobe diameter | 0.027–0.113 | **0.03–0.11** (about 9–37 leaves across) | C |
| Leaf aspect (length/width) | IQR 1.46–3.01 | 1.5–3 | C |
| Leaf length at a ≥ 3 m lobe | ≥ 0.15–0.26 m | ≥ 0.15–0.30 m (≥ 6–12 voxels), well above the real 5–10 cm | C |
| Near-canopy silhouette roughness (leaves ≥ about 8 px; D = 190–200 px) | E_oc 0.058–0.094 / 0.205–0.224 / 0.273–0.377 at D/64 / D/32 / D/16 (2 treelines and 1 single crown) | E_oc 0.05–0.12 / 0.18–0.27 / **0.25–0.45**¹ (advisory, measured with silhouette.py at matched px per D) | C |
| Distant canopies (leaves unresolved) | E_oc ≤ 0.059 at D/16 | ≤ 0.06 at D/16 | A |
| Trunk taper at the base (base ÷ width 0.36 base widths up) | 1.38 (**n = 1**: one trunk, measured once; continuous taper, 3.5× over 1.09 base widths, fastest in the lowest quarter; no discrete flare step) | 1.3–1.5 over the lowest third of a base width, then a continuous taper (n = 1; a hint, not a band, until more trunks are measured) | B |
| Grass blades (displayed) | ≤ 0.05–0.10 m wide, 0.5–1.0 m long (upper bounds) | not a voxel target; O14 | C |
| Flower heads | 0.18–0.31 m roses; ≤ 0.25–0.41 m ground flowers | 0.15–0.40 m (6–16 voxels), so they survive LOD1 as 3–8 voxels | A/B |
| Ivy and vine stems | ≤ 0.044–0.067 m (upper bound) | 2–3 voxels (5–7.5 cm) if built; otherwise shading | C |
| Cliff facets (planar) | 1.8–2.9 m (assumed scale) | 1.5–3 m | B |
| Vista castle detail | 8–10 spires; 0.10–0.15 lit openings per (opening height)²; smallest repeat 8–10 px | Smallest repeated element ≥ 8 px at the vista camera; vertical accents and lit openings carry identity | A |

¹ D/16 band (changed after the independent check, CF-5; was 0.30–0.45). The 0.36–0.38 readings
come from treeline ROIs. In ref1's green treeline a narrow slot between two crowns (region
[removed]) adds boundary at D/16: with the slot set to "other" the single crown reads
0.058 / 0.205 / 0.273 [MEAS R-OI silhouette.py; sil/r1_green_nogap.json]. The autumn treeline's
crowns meet in a wide V that the D/16 closing follows [OBS R-OI sil/r1_autumn.png]. So values
above about 0.30 at D/16 describe multi-crown outlines, and a single crown sits near 0.27.

## 8. Transferable principles (our own words)

1. **Three scales in foliage.** A canopy is a few big rounded clumps (about half the canopy
   across), and each clump is roughened by leaves of about 1/10 to 1/30 of its width. Below the
   leaf scale the outline is clean.
2. **Oversize what should be counted, never what is used.**
   - Leaves, flowers and roof tiles are shown well above real size (tiles about 1.5–3×, plants
     2–6× or more), so they stay countable at play distance.
   - Doors and storey heights stay at human scale.
3. **Few, large, slightly irregular pieces.** About 8–9 quoins up a house corner and about 13 tile
   courses on a roof. The irregularity is small: about a tenth of a course in position and under
   a tenth in size.
4. **Plaster first, stone where wear would expose it.** About an eighth of the wall shows stone,
   gathered at the base and next to the door.
5. **Accent elements get bigger units.** The turret's tiles are about a third larger than the main
   roof's.
6. **Snow follows the facing direction.** It is full on top, about half at 30–45° from up, and
   sparse on sides and undersides. On masonry it is a cap a fraction of the element's width thick.
7. **Distance simplifies silhouettes.** Leaf-scale roughness appears only where a leaf spans
   several pixels. Far canopies become smooth puffs, and far buildings are read through
   silhouettes and lit openings sized to stay above the readability threshold.
8. **Trees stand on smooth trunks that widen continuously toward the base**, with vertical grooves
   rather than rough bark. The one measured trunk (n = 1) is 1.38× wider at the base than a third
   of a base width up and 3.5× wider than at 1.1 base widths up.
9. **Two rock grammars by scale.** Small rocks are rounded; cliffs are broken into large planar
   facets.

## 9. Eye-level blur and leaf fidelity (input for the "subtle" cap)

- **Ruling (relayed, standing)**: "eye-level blur is fine, keep it subtle". A subtle eye-level DoF
  with an untilted focal plane is allowed, and tilt-shift stays overhead-builder only. Rev 3 §5's
  third-person row ("off by default") and first-person row ("deep focus"), and the first-person
  limits in AD-1 (iii) and AD-12, must change in rev 4. AD-1 (iv) (focal-plane tilt 0 outside the
  builder view) stays as it is, because the ruling keeps the eye-level focal plane untilted. The
  repository's ADR 0023 already carries an interim note to the same effect (§5 owner-ruling note;
  AD-1 notes).
- **This study did not measure the references' eye-level blur amplitude.** That measurement
  belongs to the colour and shading analysis. The cap must be at or below that measured amplitude.
- **This study measured how much blur removes leaf-scale silhouette detail.** ref1's green
  treeline (ROI [removed]) was blurred with a Gaussian σ on the 8-bit sRGB values. That is a
  stand-in for defocus, not a thin-lens model, and real DoF acts on linear HDR. The silhouette was
  then re-measured with identical settings [MEAS R-OI blur_sensitivity.py]:

| σ (px) | σ / median leaf length (11.2 px) [DERIVED] | E_oc at D/64 / D/32 / D/16 | Leaf-scale excess kept at D/32 [DERIVED] | at D/16 [DERIVED] |
|---|---|---|---|---|
| 0 | 0 | 0.063 / 0.224 / 0.377 | 1.00 | 1.00 |
| 1 | 0.09 | 0.063 / 0.199 / 0.355 | 0.89 | 0.94 |
| 2 | 0.18 | 0.060 / 0.133 / 0.267 | 0.59 | 0.71 |
| 3 | 0.27 | 0.018 / 0.054 / 0.150 | 0.24 | 0.40 |
| 4 | 0.36 | 0.007 / 0.027 / 0.097 | 0.12 | 0.26 |

- **Reading** [INF R-OI]: blur up to about 0.1 leaf length keeps about 90% of the leaf-scale
  outline. Blur of 0.2–0.3 leaf lengths removes 40–75% of it.
- **Suggested "subtle" bound**, offered to the owner, who judges. Where leaves are readable
  (≥ 8 px), keep the blur at **σ ≤ about 0.1 of the projected leaf length** (about 1 px in this
  frame). On frame height that is σ ≤ about 0.0009 of screen height [DERIVED R-OI: 1 / 1114]. For
  a disc-shaped circle of confusion with the same second moment (R = 2σ), the radius is ≤ about
  0.0018 of screen height.
- The final cap is the **smaller** of this bound and the references' measured eye-level blur.
- Rev 3's "never on the character" is kept as a proposal; the ruling does not mention it.

## 10. silhouette.py: usage note

**Path**: `/tmp/claude-0/s/285910156668/scratchpad/refimg/form/silhouette.py`. Version string
"silhouette.py 2.0 (R-OI form study, 2026-12-16)", SHA-256
`6a658152a5db260ecbf90aa69d3d5caae245f08c044486633704cacf5a63860b`. It needs numpy and Pillow only.

```
python3 -I silhouette.py IMAGE --roi X0 Y0 X1 Y1 --ref-length D
    ( --mask MASK.png | --bg-box Lmin,Lmax,amin,amax,bmin,bmax | --bg-hue H0,H1,CMIN,LMIN
      | --obj-hue H0,H1,CMIN,LMIN ) [--obj-box BOX]
    [--exclude X0 Y0 X1 Y1]... [--set-bg X0 Y0 X1 Y1]... [--min-component N (64)]
    [--radii f1,f2,... (default 1/32,1/16,1/8; this study used 1/64,1/32,1/16)]
    [--sigma0 S (1.0)] [--box-min B (2)] [--label NAME]
    [--json OUT.json] [--overlay OUT.png] [--save-mask OUT.png]
python3 -I silhouette.py --selftest [--json OUT.json]
```

- **What it measures.** Excess boundary E_oc(r) = L0/L_oc − 1 after an opening-then-closing with
  an exact Euclidean disc of radius r = fraction × D. It also reports E_open (protrusions) and
  E_close (notches), the band excess between radii and a box-counting dimension.
  - Lengths come from marching squares on a Gaussian(σ0 = 1 px) of each indicator.
  - They are counted only inside a per-radius window farther than 4r + 3σ0 + 2 px from the ROI
    border and from "other" pixels, so every ratio compares the same boundary.
- **Classes.** Object 1, background 0, other 2. Colour rules use OKLab/OKLCh. **On our renders,
  use `--mask`** from an AOV (MaterialId or foliage flag), not colour rules.
- **Self-test** (`--selftest`, all PASS on this run):
  - exact capped EDT vs brute force;
  - disc E_oc ≤ 0.0003;
  - disc perimeter ratio 1.0047;
  - sine λ48 A6: E_oc 0.124 vs analytic 0.140 (within 2% in 1 + E);
  - straight line box dimension 0.993 and E_oc 0;
  - Koch curve box dimension 1.308 vs 1.262 (tolerance ± 0.06).
- **Calibration (voxel stair-steps)**: see 3.2 and `scripts/stairstep_calib.py`
  (`sil/stairstep_calib.json`), which separates px per voxel from voxels per D. The self-test's
  calibration line ties the two (D = 300 px at 2 / 4 / 8 px per voxel = 150 / 75 / 37.5 voxels
  across D). Read stair-step roughness and leaf roughness at the radii where each lives.
- **Known biases** (the second and third were added after the independent check, CF-4).
  - σ0 = 1 px under-counts features with curvature radius below about 3 px (a λ32 A8 sine reads
    3% low in 1 + E).
  - **Right-angle corners**: the σ0 smoothing rounds each 90° corner of the unfiltered contour, so
    L0 loses about 1 px per corner. An axis-aligned 300 px square measures E_oc 0.0032 / 0.0115 /
    0.0228 against an exact 0.0068 / 0.0136 / 0.0276 (L0 1196.6 px against 1200). Comb edges of
    right-angled teeth read 12–14% low in 1 + E once 2r exceeds the tooth width (6 × 12 px teeth:
    1 + E = 2.57–2.65 against 3.0; 10 × 5 px teeth: 1.29–1.31 against 1.5) [MEAS R-OI
    stairstep_calib.py part 3; the checker's black-box test gave the same values]. Voxel
    stair-steps and edge-on leaf cards are right-angle features, so on our renders E reads low by up
    to this amount.
  - **"Scale-free" only for features of several px or more.** Radii are fractions of D, so the
    metric is scale-free while every feature spans several pixels. Once features approach the pixel
    scale it is not: the same voxelised disc (127 voxels across) gives E_oc 0.011 / 0.016 / 0.062 /
    0.097 / 0.119 / 0.179 at D/32 at 1.54 / 2 / 3.08 / 4.1 / 4.61 / 8 px per voxel [MEAS R-OI
    stairstep_calib.py part 2], and our tree renders change with frame rows (prototype report §7).
    Compare captures at matched px per D, and for voxel content state px per voxel and frame rows.
  - σ0 = 0.5 would add a 3.7% jaggy error, so σ0 = 1 was kept.
  - `pixel_limited` is set when 2r < 4 px. Input blur lowers E (section 9), so report the pixel
    radius with every number and compare captures at similar px per D.
- **Always check the overlay**: object orange, background blue, other grey, red unfiltered
  contour, green OC contour at the largest radius, yellow smallest window. Short contours (under
  about 300 px) are unreliable; see r3_canopy.
- **Use `--exclude` (other), not `--set-bg`, for UI overlays.** Forcing an overlay to background
  draws an artificial straight edge where it touches the object (independent-check finding CF-11).
  `--set-bg` remains for scene regions that truly are background.
- **Proposed use**: B-VEG and AD-8 captures of our canopies at the same fractions of D (1/64,
  1/32, 1/16) and similar px per lobe, reported next to the advisory band in section 7. It is
  research code, not engine code. If it is adopted, it moves into the repository's tooling with
  its own tests under AGENTS.md rules.

## 11. Gaps against ADR 0023 rev 3 and ADR 0024 (proposals for rev 4)

The full text of each gap (finding and proposal) is in results.json under `gaps`, in this order. In brief:

1. **§4 roof tiles (partial).** Widen the advisory range to 35–55 cm. Add a per-roof-type tile
   factor (1.2–1.5× for turrets and cones).
2. **§4 / ADR 0024 §7 course lattice (partial).** The chimney fits 16 voxels. The tower's
   0.25–0.31 m courses (assumed scale) fall between 8 and 16. Keep the lattice (ADR 0024 owns it)
   and let the owner review choose between 0.40 m and 0.20 m courses for towers.
3. **§7 rotation jitter (partial).** Keep 0 until O7. Record the reference band (SD 4–7°) as
   B-SMOOTH's roof style-scene input. Use whole-voxel offset jitter of ±1 voxel now.
4. **§9 O14 (gap).** Add style data:
   - leaf/clump 0.03–0.11
   - clump/canopy 0.4–0.7
   - 3–6 clumps per canopy
   - leaf aspect 1.5–3
   - leaf length ≥ 6–12 voxels

   B-VEG should report silhouette.py E_oc at D/64–D/16 against the band.
5. **§3.4 (gap).** Add silhouette roughness as an advisory band (AD-6): E_oc 0.05–0.12 /
   0.18–0.27 / 0.25–0.45 at D/64 / D/32 / D/16 where leaves span ≥ 8 px, ≤ 0.06 at D/16 for
   distant canopies; captures state px per voxel and frame rows (CF-3, CF-4, CF-5).
6. **§4 / §9 trunks (gap).** Add a base widening of 1.3–1.5 over the lowest third of a base
   width, then a continuous taper, plus grooves, as tree-rule style data. It rests on one trunk
   (n = 1) and is a hint until more trunks are measured (CF-10).
7. **§10 snow (covered).** Record the facing-coverage curve as an advisory band.
8. **§8 item 6 and §9 ivy (partial).** Build stems ≥ 2 voxels or use shading. 1-voxel stems
   thicken to 10 cm at LOD2.
9. **§5 eye-level DoF, AD-1 (iii) and AD-12 (conflict with the ruling).** Rewrite the
   third-person and first-person rows, and update the first-person clauses of AD-1 (iii) and
   AD-12 to the cap; AD-1 (iv) (focal-plane tilt 0 outside the builder view) is unchanged (CF-7).
   The cap is the smaller of the references' measured blur and about 0.1 leaf length.
10. **§12 vista castles (partial).** Add a framing rule (smallest repeated element ≥ 8 px) and an
    opening-density band.
11. **§4 masonry details (gap).** Add rows for quoins, string courses, voussoirs and the
    exposed-stone share.
12. **§4 decorative oversizing (partial).** State oversizing per element family as advisory
    style data: built pieces about 1.5–3×, plants about 2–6×. It never applies to functional
    dimensions.
13. **§13 DH grammar (covered).** Door 0.67–0.78 DH; string course at about 2 DH.
14. **§8 item 1 B-SMOOTH style scenes (partial).** Add a rounded-boulder scene and a conical
    turret roof next to the faceted rock.
15. **§4 readability and LOD vs ADR 0020 §12 (conflict; added after the independent check,
    CF-1).** Rev 3 §4 says LOD1 starts at 17.2 m on LOW. Under 01/05, ADR 0020 §12 makes LOD0
    span [0, d_1] = 34.4 / 68.8 / 137.5 m (LOW / MID / HIGH). Restate §4's ranges that way and
    recompute its pixel figures at d_1 (on LOW a 40 cm course spans about 7.3 px there). Under
    01/05 every leaf statement stays inside LOD0; only the main roof tiles outlast LOD0, on LOW
    only (section 5).

## 12. What only the owner can judge

- Whether leaves at ≥ 1.5–5× real size and flowers at 2–6× read right at eye level and from the
  builder view.
- How strong "subtle" eye-level blur should be within the bound in section 9, and whether it may
  touch the character.
- Whether tile jitter of about 0.1 course and up to about 10° of tilt (once O7 allows) is wanted,
  or should be calmer or stronger.
- Whether 0.40 m courses (×1.3–1.6 over ref4's reading) or 0.20 m courses suit towers.
- Every look question on our own captures. This study gives numbers only and never says that a
  capture matches a reference.

## 13. Uncertainties and items not measured

**Uncertainties**
- **Scale assumptions.**
  - DH = 2.1 m is an allocation, not a measurement of the reference.
  - ref4's scale rests on an assumed merlon size.
  - ref2 and ref3 have no scale.
  - Tree widths on ref1 are lower bounds; front-of-facade sizes are upper bounds. Tree
    heights behind the facade are facade-plane equivalents: lower bounds only if the camera
    is below the treetop, which was not measured (CF-8).
  - Metre values scale with the 2.1 m door default (ADR 0023 rev 3 §13, an allocation that
    ADR 0024's clearance rules may raise) (CF-6).
  - Silhouette numbers depend on px per feature once features near the pixel scale
    (section 10); the prototype's tree renders were measured at 540, 1080 and 1440 rows (and
    by the checker at 1620 rows) only.
  - The ridge scale factor (1.13) is inferred.
- **Capture effects.**
  - YouTube compression, chroma subsampling, possible rescaling and unknown grading.
  - Widths under about 6 px are blur-limited.
  - Leaf blobs are lit cores, so they give lower bounds.
- **Geometry of the measurements.**
  - Tile tilt is image-plane, not in-plane.
  - Jitter statistics include estimator noise.
  - The snow-by-facing proxy assumes a spherical lobe and an unknown camera pitch.
- **By-eye counts** (lobes per canopy, voussoirs, castle openings) are low confidence.
- **The blur sensitivity** used a Gaussian on sRGB values on one tree, not thin-lens defocus in
  linear light.
- **The reference FOV is unknown.** d_max uses our 60° FOV.

**Not measured**
- the camera height relative to ref1's treetops (decides whether tree heights are lower or upper
  bounds)
- silhouette roughness of more than one isolated single crown; trunk profiles beyond one trunk
- the references' eye-level blur amplitude (colour and shading analysis)
- mortar joint width
- ridge tile form
- in-plane tile tilt
- branch structure and angles
- bark groove spacing
- leaf tip shape
- ivy leaf size
- cliff-top snow thickness
- rose count
- ref2 and ref3 metric sizes
- the reference's LOD or rendering method (not inferable from stills)

## 14. Commands (all run from `/tmp/claude-0/s/285910156668/scratchpad/refimg/form`, 2026-12-16)

Environment: cloud container (AGENTS.md §3), Python 3.13, numpy 2.5.3, Pillow 13.0.0, run under
`nice -n 10`. No wall-time measurement was taken.

```
# provenance
(cd ../src && sha256sum -c SHA256SUMS)                     # all OK
nice -n 10 python3 -I scripts/topng.py /tmp/claude-0/s/285910156668/scratchpad/refimg/src png
# scale and profiles (examples; the rows and columns results.json named were removed under R-F12)
python3 -I scripts/profile.py png/ref1.png y [removed]          # door height
python3 -I scripts/profile.py png/ref1.png x [removed]         # door width
python3 -I scripts/profile.py png/ref1.png x [removed]          # string course blocks
python3 -I scripts/profile.py png/ref4.png x [removed]        # merlons
for x in [removed]; do python3 -I scripts/profile.py png/ref4.png y [removed]; done   # snow cap
# joints
python3 -I scripts/joints1d.py png/ref1.png y [removed]   # left quoins
python3 -I scripts/joints1d.py png/ref1.png y [removed]
python3 -I scripts/joints1d.py png/ref1.png y [removed]  # right quoins
for y in [removed]; do python3 -I scripts/joints1d.py png/ref1.png x [removed]; done
python3 -I scripts/joints1d.py png/ref1.png y [removed]     # chimney
python3 -I scripts/joints1d.py png/ref1.png y [removed]
for y in [removed]; do python3 -I scripts/joints1d.py png/ref1.png x [removed]; done
for y in [removed]; do python3 -I scripts/joints1d.py png/ref1.png x [removed]; done   # cone tiles
python3 -I scripts/joints1d.py png/ref1.png y [removed]   # cone courses
python3 -I scripts/joints1d.py png/ref1.png y [removed]
for x in [removed]; do python3 -I scripts/joints1d.py png/ref4.png y [removed]; done   # tower courses
# roof
nice -n 10 python3 -I scripts/roof_tiles.py png/ref1.png roof_tiles.json overlays/r1_roof_tiles.png
nice -n 10 python3 -I scripts/tile_joints.py png/ref1.png tile_joints.json overlays/r1_tile_joints.png
nice -n 10 python3 -I scripts/tile_jitter.py png/ref1.png tile_jitter.json
# wall share
python3 -I scripts/wall_share.py png/ref1.png wall_share.json overlays/r1_wall_share.png
# leaves, lobes, trunk, snow
nice -n 10 python3 -I scripts/leaf_blobs.py png/ref1.png [removed] bright 6 leaves/r1_green_bright.json overlays/r1_green_leaves_b.png 12 800
nice -n 10 python3 -I scripts/leaf_blobs.py png/ref1.png [removed] dark 8 leaves/r1_green_dark.json overlays/r1_green_leaves.png 12 600
nice -n 10 python3 -I scripts/leaf_blobs.py png/ref1.png [removed] bright 6 leaves/r1_bush_bright.json overlays/r1_bush_leaves_b.png 12 800
nice -n 10 python3 -I scripts/leaf_blobs.py png/ref1.png [removed] dark 8 leaves/r1_bush_dark.json overlays/r1_bush_leaves.png 12 600
nice -n 10 python3 -I scripts/leaf_blobs.py png/ref1.png [removed] dark 8 leaves/r1_autumn_dark.json overlays/r1_autumn_leaves.png 12 600
nice -n 10 python3 -I scripts/leaf_blobs.py png/ref3.png [removed] bright 10 leaves/r3_right_bright.json overlays/r3_leaves_bright.png 40 1500
nice -n 10 python3 -I scripts/leaf_blobs.py png/ref4.png [removed] dark 8 leaves/r4_snowlobe_dark.json overlays/r4_snowlobe_leaves.png 8 600
nice -n 10 python3 -I scripts/leaf_blobs.py png/ref4.png [removed] dark 10 leaves/r4_leftlobe_dark.json overlays/r4_leftlobe_leaves.png 12 1200
python3 -I scripts/lobes.py lobes.json overlays
python3 -I scripts/trunk_width.py png/ref3.png [removed] 0.62 0.03 trunk_r3.json
python3 -I scripts/snow_lobe.py png/ref4.png [removed] snow_lobe_r4.json
# silhouettes (R=0.015625,0.03125,0.0625)
nice -n 10 python3 -I silhouette.py --selftest --json sil/selftest.json
# UI overlays as --exclude (other) since the independent check (CF-11); pre-check runs used --set-bg
nice -n 10 python3 -I silhouette.py png/ref1.png --roi [removed] --bg-hue 240,310,0.035,0.50 --exclude [removed] --exclude [removed] --ref-length 190 --radii $R --label r1_green_treeline --json sil/r1_green.json --overlay sil/r1_green.png
nice -n 10 python3 -I silhouette.py png/ref1.png --roi [removed] --bg-hue 240,310,0.035,0.50 --exclude [removed] --exclude [removed] --exclude [removed] --ref-length 190 --radii $R --label r1_green_single_crown --json sil/r1_green_nogap.json --overlay sil/r1_green_nogap.png   # CF-5
nice -n 10 python3 -I silhouette.py png/ref1.png --roi [removed] --bg-hue 240,310,0.035,0.50 --exclude [removed] --exclude [removed] --exclude [removed] --ref-length 200 --radii $R --label r1_autumn_treeline --json sil/r1_autumn.json --overlay sil/r1_autumn.png
nice -n 10 python3 -I silhouette.py png/ref1.png --roi [removed] --obj-hue 30,90,0.06,0.62 --set-bg [removed] --min-component 200 --ref-length 270 --radii $R --label r1_orange_bush --json sil/r1_bush.json --overlay sil/r1_bush.png
nice -n 10 python3 -I silhouette.py png/ref3.png --roi [removed] --bg-hue 190,260,0.035,0.60 --exclude [removed] --ref-length 240 --radii $R --label r3_canopy_sky --json sil/r3_canopy.json --overlay sil/r3_canopy.png
nice -n 10 python3 -I silhouette.py png/ref4.png --roi [removed] --bg-hue 240,270,0.06,0.72 --min-component 120 --exclude [removed] --ref-length 60 --radii $R --label r4_far_snowy_canopies --json sil/r4_far.json --overlay sil/r4_far.png
nice -n 10 python3 -I scripts/blur_sensitivity.py sil/blur_sensitivity.json   # now --exclude; output byte-identical to the pre-check run
nice -n 10 python3 -I scripts/stairstep_calib.py sil/stairstep_calib.json > sil/stairstep_calib.log 2>&1; echo "exit $?" >> sil/stairstep_calib.log   # CF-3, CF-4; asserts part 1 = sil/selftest.json
# re-check (after the corrections): the four silhouette commands above re-run into sil/cf_try/verify/ gave byte-identical JSON and overlays
# collect and tabulate
nice -n 10 python3 -I scripts/derive.py results.json
nice -n 10 python3 -I scripts/report_tables.py results.json
# crops read by eye ([OBS] rows name them), e.g.
python3 -I scripts/crop.py png/ref1.png [removed] 4 crops/r1_door.png 10
python3 -I scripts/enhance.py png/ref1.png [removed] 4 3 crops/r1_arch_enh.png 10
python3 -I scripts/crop.py png/ref4.png [removed] 6 crops/r4_merlons6x.png 5
```

**Script hashes** (SHA-256, all self-written for this study; `derive_extra.py` holds section 7's targets, section 8's principles and section 11's gaps as data for results.json; changed or added after the independent check: blur_sensitivity.py, derive.py, derive_extra.py, report_tables.py, stairstep_calib.py; pre-check copies in `pre_check_v1/scripts/`):

- `silhouette.py` `6a658152a5db260ecbf90aa69d3d5caae245f08c044486633704cacf5a63860b`
- `scripts/blur_sensitivity.py` `55d20e79dab7e3038abb6b92222274ac5f3de313921897c81ec5f7684bd8db4b`
- `scripts/crop.py` `04aa1113f46108f6924851b0c21651c82556e05f35232675ed72570b3f08c945`
- `scripts/derive.py` `e1dbd5c133411f3b34973788c90d4141eb066a7393ece17123ed3d7e21e7b574`
- `scripts/derive_extra.py` `d0ace7e26702b3442a75d5ae3c0ca13c92d8c85e81e8550f5d72454df8b24d1f`
- `scripts/enhance.py` `9b588c66dfd5e7b1757ce58f0eda2e342c99863c880f9f95ce8c2e94118c6520`
- `scripts/joints1d.py` `b9acb15429a5f998b11f669dbdcd381ee337684783127eb50ea97f64feb9b8e6`
- `scripts/leaf_blobs.py` `e94054608290cdba073e80c6ccca69504d922fb6a6cd047c3d0e44fd51da00c9`
- `scripts/lobes.py` `a642db5100849d3adeb0ddd4528d673a4a5a10cba6ce9386ed303cfb4767a393`
- `scripts/profile.py` `bb5a508d08a18d1ebca52f829b3b8c0dfee1d9f2e806552c866a9790cbbc2b1f`
- `scripts/report_tables.py` `e6b8d75abffdac6a5dfcc059a64cfafb4ad1aba2eebe16fae748c21091b73c57`
- `scripts/roof_tiles.py` `296a034384cbc889f9996b96bd5a3395a17b550a74f5b5a51f87e44d6283ea4d`
- `scripts/sample.py` `922ec957d31c39ec30b006f78d43f0a90e37738ddac2db139cfac6f77dc06db4`
- `scripts/snow_lobe.py` `73a1ffdb0184ab8b42e97c8fec71aa30f0d6d03edb9836989f7819be9a42f237`
- `scripts/stairstep_calib.py` `9e29083d8114abea39d25b2821a4a0d728892ba58167415c36d11c3edc762667`
- `scripts/tile_jitter.py` `e945fc232fbbc5a73ca51fd64d8db4b4f358fcad3145973eb2594c4ff5ca62ba`
- `scripts/tile_joints.py` `f3d591bb84a727bbeae458370e3b61d151a04f776bd5d5c3dd182e01df85de7b`
- `scripts/topng.py` `a1e32e82e9b9397d086a9c2336d05e377333c9f3dd77a1d54baf0e4652a54b45`
- `scripts/trunk_width.py` `b3f78d973e43f4e05d4bbef8d72715ecccb89c82f1c79db33f8463a1a6911afc`
- `scripts/wall_share.py` `d600e243aa0546900a74194349784ff5caf269c63b9dc5fb8ac30556e1ba6a7c`

## 15. Independent check and corrections

The independent check (`/tmp/claude-0/s/285910156668/scratchpad/refimg/check-form/report.md`,
kept unchanged) raised CF-1 to CF-12 against this study and the fidelity prototype. Each finding
was re-checked before it was applied. The pre-check report, results.json, scripts, silhouette
JSON files and overlays are kept in `pre_check_v1/`. Every new number below comes from a command
in section 14 or from the prototype's commands (prototype report §11).

| ID | Applied here? | What changed (old → new) |
|---|---|---|
| CF-1 | yes | §5 comparison row: "Tiles stay readable past the LOD0 hand-off on every tier (17.2 / 34.4 / 68.8 m under 01/05) … leaves … partly on LOW under 01/05 (17.2 m)" → under 01/05 LOD0 = [0, d₁] = 34.4 / 68.8 / 137.5 m (ADR 0020 §12); tiles (36–40 m) outlast LOD0 on LOW only; leaves stay inside LOD0 on every tier. The 02 statements are unchanged (not re-derived). New §5 conversion bullet on LOD extents; results.json `scale.lod0_handoff_m` → `scale.lod_extents_m` (01/05 d_k and LOD0 end; 02 LOD0 end) and a per-element `readable_beyond_lod0` flag; new §11 gap 15 (rev 3 §4's "LOD1 starts at 17.2 m" against ADR 0020 §12). The checker's 137.6 m is 137.51 m, written 137.5 [DERIVED R-OI 0.1 / (0.5 × 0.7272 mrad)]. |
| CF-2 | prototype only | The prototype's silhouettes now carry px per voxel and frame rows, with new rows at 1080 and 1440 rows (prototype report §7 and its own correction section). This report quotes those rows in §3.2 as the rendered stair-step baseline. |
| CF-3 | yes (mechanism not confirmed) | §3.2 stair-step bullet: "a plain voxel canopy at 4–8 px per voxel already shows a stair-step E of 0.1–0.2 at D/32" → measured baseline on a rendered canopy about 0.004 at D/32 at 1.5 px per voxel and 0.01–0.04 over the three radii at 3–4.6 px per voxel. §6 O14 (c) bullet: "0.1–0.2 at 4–8 px per voxel" → the same baseline. New `scripts/stairstep_calib.py` separates px per voxel from voxels per D. It shows that on a 2-D disc E is set by px per voxel (127 voxels across still gives 0.062–0.179 at D/32 at 3.08–8 px per voxel), so the checker's stated mechanism (the confound with voxels per D) is **not** borne out; its conclusion is, because the rendered canopy is 3.9–4.8× lower than the 2-D disc at the same px per voxel. Not changed: why the render is lower is an inference (perspective interleaving, surface noise), not tested. Gap 5 (results.json `gaps[4]`) restated the same way. |
| CF-4 | yes | §3.2 heading "Silhouette roughness (scale-free)" → "(scale-free for features of several px; see section 10)". §10 known biases: added the right-angle corner bias (about 1 px lost per 90° corner; square E_oc 0.0032 / 0.0115 / 0.0228 against 0.0068 / 0.0136 / 0.0276; combs 12–14 % low in 1 + E) and the "scale-free only for features of several px" rule, both measured by `stairstep_calib.py` part 3 and matching the checker's values. |
| CF-5 | yes | §3.2: r1_green marked multi-crown; new single-crown row (slot [removed] as other): 0.058 / 0.205 / 0.273. §7 near-canopy row: reference "0.06–0.10 / 0.22 / 0.38 (2 trees)" → "0.058–0.094 / 0.205–0.224 / 0.273–0.377 (2 treelines and 1 single crown)"; band at D/16 0.30–0.45 → 0.25–0.45 with footnote ¹. Rise D/64 → D/16: "3.7–6.0×" → 3.9–6.0× (3.9 r1_autumn after CF-11, 4.7 single crown, 6.0 r1_green). Not changed: r1_autumn has no narrow slot (its crowns meet in a wide V, overlay checked), so no single-crown variant was made for it. |
| CF-6 | yes | §2: "ADR 0023 §13 / ADR 0024 §7 rule 11 give a default door of 2.1 m" → ADR 0023 rev 3 §13 alone (a default that ADR 0024's clearance rules may raise); ADR 0024 §7 rule 11 gives no number. Every metre value is stated to scale with the door default. derive.py docstring and `scale.DH_m_source` match. |
| CF-7 | yes | §9 ruling bullet and gap 9: "AD-1 (iii)/(iv) … must change" → update the first-person clauses of AD-1 (iii) and AD-12; AD-1 (iv) (focal-plane tilt 0 outside the builder view) unchanged; the repository's interim note already does this until rev 4. |
| CF-8 | yes | §2 depth-plane table, §3.1 and §13: tree heights behind the facade "lower bounds" → facade-plane equivalents, lower bounds only if the camera is below the treetop (camera height not measured); widths stay lower bounds. §5 table row `tree_height_autumn`: plane "behind facade (lower bound)" → "behind facade (height: see bound)", bound text states the condition (regenerated by report_tables.py). |
| CF-9 | prototype only | No change here. |
| CF-10 | yes | §3.3, §7 and gap 6: "Trunk flare (base / one diameter up) 1.38 (n = 1) → band 1.3–1.5" → "trunk taper at the base", n = 1 stated in every place, profile added (a five-point width profile and taper rates per quarter, removed from this copy under ruling R-F12; continuous taper, fastest in the lowest quarter, no discrete flare step), band labelled a hint until more trunks are measured. results.json `ratios.trunk_r3` gains `n_trunks` and `profile`. |
| CF-11 | yes | UI overlays now excluded as other (`--exclude`), not forced to background (`--set-bg`), in every silhouette command and in blur_sensitivity.py. r1_autumn: 0.103 / 0.222 / 0.384 → 0.094 / 0.223 / 0.363 (E_open / E_close at D/32 0.190 / 0.096 → 0.192 / 0.094; box 1.076 → 1.068). r4_far: 0.000 / 0.017 / 0.055 → 0.000 / 0.017 / 0.059 (box 0.996 → 0.988); §7 distant reference "≤ 0.06" → 0.059 (band ≤ 0.06 unchanged). r1_green and the blur-sensitivity table: unchanged (byte-identical output). §10 gains a usage rule. |
| CF-12 | yes (item 3); items 1 and 2 prototype only | §6 class C row and the O14 canopy bullet: leaves "length ≥ 6–11" → "≥ 5–11" (the orange-bush leaf is 5.0–9.2 voxels). §3.1's "≥ 6–11" stays, because it describes the green-tree leaves only (6.0–10.6 voxels). |

Checks run after the corrections [MEAS R-OI]: `derive.py` and `report_tables.py` re-run (the
§5 table differs from the pre-check table only in the `tree_height_autumn` row); the four
re-run silhouette commands reproduce `sil/*.json` and overlays byte for byte;
`stairstep_calib.py` reproduces its JSON byte for byte and asserts its part 1 against
`sil/selftest.json`; `silhouette.py` is unchanged (SHA-256 `6a658152…`).
