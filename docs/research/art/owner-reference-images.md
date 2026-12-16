# R-OI: the owner's four reference images: colour, shading, depth of field, form and voxel fidelity

Date: 2026-12-16. Scope: four images the owner sent as art-direction references for the flagship
demo, studied in three analyses (colour and shading, form and fidelity, a voxel prototype) and two
independent checks, and synthesised here. Purpose: derive transferable principles and advisory
numbers for ADR 0023 revision 4 and the ADRs it touches. This is not a specification for copying
anything shown in the images.

Repository path: `docs/research/art/owner-reference-images.md` (tag **R-OI**), committed with ADR
0023 revision 4. The study ran in the scratch space
`/tmp/claude-0/s/285910156668/scratchpad/refimg/`. A path written `refimg/X`, or `X` relative to
that space, refers to `docs/research/prototypes/art-refimg/X` where that directory's
[README](../prototypes/art-refimg/README.md) says the file was kept; files it does not list stayed
in scratch. The proposal this note mentions (`synth/proposal.md`) was applied as ADR 0023 revision 4
and the alignment of ADR 0024 revision 3, and is not kept.

**Originality guardrail.** Everything below is principles, proportions, ratios and statistics.
The images' buildings, trees, layouts, compositions, UI and visual identity are not to be
reproduced. No measured colour is proposed as a palette entry of ours, no measured model is
proposed as an asset of ours, and every band is an advisory statistic, never a target to match.
No reference image, crop, mask, overlay, contact sheet or any image derived from one is committed
to the repository, linked from this note, or embedded in it. The only images this note mentions
by path are renders of our own generated geometry (section 9).

**What an agent cannot judge.** Taste. Nothing here says that any image, or anything of ours, is
cozy, is beautiful, looks like Tiny Glade or matches a reference. The numbers describe four video
frames; the owner judges the look (ADR 0023 §3.5, §17).

**Evidence labels**

| Label | Meaning |
|---|---|
| [MEAS R-OI] | computed by a script; the script is named next to the number and its command is in the study's command list (section 8) |
| [OBS R-OI] | a visual observation, with the image; on our own renders also the region `x0,y0,x1,y1` in native pixels (a reference frame's region was removed under ruling R-F12; see the art-refimg README) |
| [INF R-OI] | an inference, not established by a measurement |
| [DERIVED R-OI] | arithmetic, shown inline or in `synth/scripts/derived.py` (section 8) |
| [ASSUMPTION R-OI] | an assumption, with how to check it |
| not measured | what it says |

Where an independent check corrected a value, the corrected value is used (sections 7 and 10). The
study reports are cited as **colour** (`refimg/colour/report.md`), **form**
(`refimg/form/report.md`), **proto** (`refimg/proto/report.md`), **CC**
(`refimg/check-colour/report.md`) and **CF** (`refimg/check-form/report.md`), with their section or
table.

## 0. Purpose

- The owner's request (verbatim): "here are reference images for art direction for flagship
  demo. Shaders and colors. And if possible the fidelity of trees and models".
- The owner's ruling relayed for this work (verbatim): "eye-level blur is fine, keep it subtle".
  AGENTS.md §1 records it as a standing instruction: a subtle depth of field with an untilted
  focal plane is allowed at eye level, and tilt-shift stays in the overhead builder view only.
- Questions answered here:
  1. Which colour, shading and depth-of-field properties of the four frames transfer as
     principles, and how do they compare with ADR 0023 revision 3's advisory bands (section 3.1,
     3.2)?
  2. How large are the stylised elements (tiles, stones, leaves, flowers, snow) in our units, and
     how rough are the tree silhouettes (section 3.3)?
  3. What can 2.5 cm voxels reach for trees, roofs and walls, at what byte cost, and how much leaf
     detail does a "subtle" blur leave (section 3.4)?
  4. What is "subtle" in ADR 0023 §5's unit (circle-of-confusion radius ÷ screen height, R/H)
     (section 3.2)?

## 1. Inputs

**The four images** (verified with `sha256sum -c SHA256SUMS`: all OK [MEAS R-OI]; all four embed
the same 456-byte Google "sRGB" ICC profile, so values are read as sRGB [MEAS R-OI colour §1]):

| Image | Native size | SHA-256 | UI masked (share) | Scene class used (a judgement) |
|---|---|---|---|---|
| ref1 | 2000 × 1114 | c88eb94b70df07078b3b421419d1c4e7922a922c36c3f7cc281a076e525de763 | 0.0931 | low builder view, day: a plastered cottage with a round tower, tiled roofs, meadow and trees at low sun; build mode with a colour picker open |
| ref2 | 2000 × 1119 | aef9be868114c4769441d9c02f090e2c2f209e82dbe56c8be3939e00378ee3b6 | 0.0022 | night, overhead oblique view with tilt-shift: a large castle on a hill with lit windows; no game UI |
| ref3 | 2000 × 1119 | 0ac74572beb69d2bb0a3f5a11aa2b5e89abb405e701cae412bfec7579b650ae7 | 0.0874 | eye level, day: a pond in a glade under an arch, large trees, rounded rocks; build mode |
| ref4 | 2000 × 1097 | 0b642bad11b312ddd514e00cb3bb1e4969202ad74adffe36c22166a20d944a03 | 0.1185 | winter, low camera looking across: a crenellated tower with ivy on a faceted cliff, snow on merlons and foliage, falling snow; build mode; out of class for the clear-day bands |

**Provenance.** The owner sent the four files on 2026-12-16 with the message quoted in section 0.
The captures are video frames (re-encoded, chroma-subsampled, display-referred, unknown grading,
possibly rescaled). ref4's masked UI includes YouTube player controls [OBS R-OI colour §2], and the
study's brief described all four as YouTube-derived [ASSUMPTION R-OI for ref1 to ref3; only the
owner can confirm it]. No image's game, video or time stamp was stated; the owner's message names
none, and this note guesses none.

**Limits that apply to every number** [colour §1, form §0, §13]:

- The frames are re-encoded video frames. Chroma subsampling is assumed 4:2:0 [ASSUMPTION R-OI;
  check with a stream probe of the source video, which is not available here]; the WebP files
  were probably saved at about quality 90 [INF R-OI: re-encoding ref1 and ref3 at q90 gives sizes
  within 3 % of the files].
- Values are what a viewer saw, not albedo or radiance; the grade is unknown.
- Widths under about 6 px are blur-limited upper bounds; counts of small features are lower bounds.
- Heights are 1097–1119 px, not 16:9's 1125. If the frames were cropped, every R/H value is
  overstated by at most 2.6 % [DERIVED R-OI: 1125 ÷ 1097 = 1.0255].

**Study files read for this synthesis** [MEAS R-OI `sha256sum`, section 8]:

| File | SHA-256 |
|---|---|
| colour/report.md | 23d625a39db332113753c6120958526effcc9df69e3b03a815a6726cb0c08368 |
| colour/results.json | ac8da63c560cca310e7b0a8b5ab4d1456bfa404525a21297f5e3b0dd3f0a2596 |
| colour/out/dof_cap.json | c00d644e9b686042d60819672385da7160e63163c1958418aa1e899041b6c46a |
| form/report.md | 4c0002b7f4a716a037e9fe4d09175ef6213f7a385ca9d6bd37bbcd44e52f4abe |
| form/results.json | f53fe77612651b073a4d4d440cf7cfd9ff4301c35a1a2fdd09e104f97bc90a01 |
| proto/report.md | 18f9aef5425f55d48c5d43014edda77f5bf9be8ecb4d7369104b4d553c277c47 |
| check-colour/report.md | 3728ac7634414ae3388525e7770d7d332bb4cc90fd897b7d9fd5485029b59a96 |
| check-form/report.md | 9b9fffe55a0260be8cecbcb25b70f6fe10173144b2923d71a6e92953f3a91ea2 |

R-VA's `stats.py` (SHA-256 `c0b5f6a5…3d32fe`) and `stats.json` (`d1048088…`) were re-verified and
imported unchanged. ADR 0023 is read at `worktree-wf_87fcec9b-6ae-8:docs/adr/0023-art-direction.md`
(SHA-256 `6793e0f5dfb2e98d91b562c3de373eb5f11156348c4429c7fa52a2cdb7834482`); the prototype also
read the snapshot of commit `e02129e` (read-only) for the engine crates it builds on.

**What is and is not committed.** This note, the study reports' text, the scripts and the numeric
outputs (JSON and text, no images; each file under 200 KiB) are committed under
`docs/research/prototypes/art-refimg/`, whose README lists what was left out. Under the lead's
ruling R-F12 (2026-12-16) the repository holds only aggregate numbers derived from the reference
frames (counts, shares, medians, quantiles, histograms, fitted parameters, ratios), never data
from which any part of a frame's layout, shapes, outlines or silhouettes could be redrawn. So the
masks, the hand-picked patch and edge files, the lobe circles and the trunk edge trace are left
out; the region and position keys of the other outputs were removed; the one measured trunk keeps
only its ratios, without its widths, heights, taper rates and edge slope; the reports' and scripts'
reference-frame coordinates read `[removed]`; and the scripts load those coordinates from a file
outside the repository. The SHA-256 values in the table above identify the files as this note
read them (the scratch originals). Six of the eight were changed in this way (all but
`colour/results.json` and `proto/report.md`), and the README gives each one's original and
committed SHA-256. One is left out, `colour/results.json` (333,407 B); each section it copies
equals the study's output file of the same name, as the README's "Left out" records. No number
this note quotes was changed, and each keeps a committed source. The four images, the decoded
PNGs, masks, crops, overlays and scratch views are never committed. Twelve of our own prototype
renders are committed there with provenance (section 9).

## 2. Methods

**Colour and shading** [colour §3–§6, §12]:

- R-VA's statistics, so that the numbers are comparable with ADR 0023 §3.4: `refstats.py` imports
  `stats.py` unchanged and reproduces R-VA's `stats.json` on its store shots (`--validate`).
  UI regions are masked (`masks.json`, not committed under ruling R-F12). Statistics at 1920 px
  wide (native in brackets in colour T1), phase statistics on 320 × 180 copies and warm points at
  full resolution, as ADR 0023 §3.4's timelapse bands were measured.
- Shading pairs (same material, lit and shade) in hand-picked boxes (`patches.json`, with box
  variants after the check; not committed under ruling R-F12), foliage ramps by lightness decile,
  sky profiles, aerial-perspective pairs, emitters and bokeh, clipping and roll-off, per-piece
  variation on 78 hand-picked roof tiles and the cottage wall's plaster, quoins, string course and
  exposed stones (`shading.py`, `petals.py`, `penumbra.py`, `flakes.py`).
- Depth of field: an edge-spread fit (E1) with a disc kernel gives the blur radius R at an edge;
  automatic edges per image tile, with two floor choices (a pipeline floor of 0.65 px and each
  image's in-focus floor) and two edge-step thresholds (0.06, 0.15): four edge-selection variants
  (`dof_fast.py`, `dof_agg.py`). Region medians are grouped as eye-level near field, eye-level
  far/mid field, focal regions, ref1's background and ref2's tilt-shift bands. `dof_cap.py`
  applies the cap rule per variant and the thin-lens arithmetic r(d)/H = a·|1 − s/d| (s focus
  distance, a the asymptote at infinity). E1 does not resolve R below about 2 px.

**Form and fidelity** [form §1–§10, §14]:

- Scale: ref1's door is the only metric anchor; 1 DH = 128.5 ± 3 px, and with ADR 0023 §13's
  2.1 m default door, 0.016342 m per px at the facade plane [DERIVED R-OI]. Every metre value
  scales with that default. ref4's scale rests on an assumed merlon of 0.756 m [ASSUMPTION R-OI;
  check against a second anchor in a later frame]; ref2 and ref3 have no scale.
- Profiles and 1-D joint detection (`profile.py`, `joints1d.py`), tile detection (`roof_tiles.py`,
  `tile_joints.py`, `tile_jitter.py`), wall share (`wall_share.py`), leaf blobs and lobes
  (`leaf_blobs.py`, `lobes.py`), trunk width (`trunk_width.py`), snow by facing (`snow_lobe.py`).
- Silhouette roughness: `silhouette.py` (SHA-256 `6a658152…`) gives the outline excess E_oc of a
  morphological opening and closing at radii D/64, D/32 and D/16, where D is the canopy or lobe
  diameter in px. It is scale-free only for features of several px (form §10).
- Blur sensitivity: a Gaussian σ on 8-bit sRGB values of one treeline, then the silhouette again
  (`blur_sensitivity.py`); a stand-in for defocus, not a thin lens in linear light.

**Prototype** [proto §1–§3, §11]:

- A throwaway Rust crate (`vxproto-fidelity`, outside the repository) builds three trees and two
  model patches with vx-core's seeded `Rng`, stores them through vx-voxel's M1 `VoxelWorld`
  (B8P, ADR 0020 §3–§4 chunk blobs) and counts bytes exactly as ADR 0020 encodes them, at three
  placements per object.
- LOD1 and LOD2 are a labelled fallback: M1 stores LOD0 only, so each level is built with
  `vx_voxel::lod_parent` (ADR 0020 §9) on the dense grid and stored as its own world.
- Renders use vx-raycast's exact traversal with one hard shadow ray, Lambert sun, constant
  ambient and raw face normals: a geometry check, not the planned renderer. Colours are
  placeholders, not palette proposals.
- Silhouettes with the form study's `silhouette.py` unchanged at 540, 1080 and 1440 rows; blur
  kept fractions with the same sRGB stand-in; memory shares by arithmetic on the counts.
- Nothing was timed.

## 3. Results

### 3.1 Colour and shading [MEAS R-OI colour T1–T4, §4.1, §5]

**Against ADR 0023 §3.4's advisory bands** (1920 wide; ref1 and ref3 are the clear-day images;
ref4 is out of class; ref2 is night):

| Statistic | ref1 | ref3 | ref4 | ref2 | Reading against the band |
|---|---|---|---|---|---|
| Luma p1 / p50 / p99 | 26.99 / 131.01 / 206.40 | 47.54 / 142.42 / 199.05 | 46.95 / 166.43 / 239.91 | 19.33 / 66.19 / 125.56 | ref1 and ref3 mid-tones above 73–126; ref3 p1 above 26–43 and p99 below 203–232 |
| Median OKLCh C | 0.0763 | 0.0456 | 0.0232 | 0.0529 | ref1 above 0.022–0.049 |
| p99 C | 0.1150 | 0.0755 | 0.0856 | 0.0777 | ref3 below 0.088–0.129 |
| Lit − shadow tercile b | 0.0338 | 0.0177 | 0.0333 | −0.0129 | positive in every day image; ref1 at the floor 0.034 (0.0334–0.0339 over estimates); ref3 below |
| Fine ÷ global | 0.1472 | 0.1279 | 0.1414 | 0.1689 | all inside 0.12–0.25 |
| Mid ÷ fine | 1.7913 | 2.2868 | 1.9207 | 2.2873 | all inside 1.67–2.53 |
| Best 90° hue window | 0.7495 | 0.7877 | 0.5991 | 0.9988 | ref1 a clear miss of 0.79–0.96 (−0.04); ref3 a narrow miss; ref4 at the winter limit 0.60 (0.5975–0.6001); ref2 inside the night band |
| Frame-edge sharpness ÷ focal band, top | 0.051 | 0.435 | 0.524 | 0.098 | ref1's top band is 97.3 % sky (confounded); ref2 below the diorama band 0.15–0.30 with 0 % sky |

- **Phase statistics** (colour T3): ref1 L p50 0.620, C p50 0.0758 against the timelapse's builder
  day 0.65–0.70 and 0.06–0.07; ref3 and ref4 L 0.645 and 0.718, C 0.045 and 0.023 against eye-level
  day 0.50–0.60 and 0.05–0.06; ref2 L 0.389, C 0.053, with 99.93 % of chromatic pixels at hue
  180–240° and 0 % at 240–300°, against the night band (0.30–0.35, 0.14–0.15, 0.95–1.00 at
  240–300°). So the owner's frames sit outside the timelapse's phase bands in both directions.
- **Night** (colour §5.5, T10): ref2 is one teal wash. Its emitters are dim pink-red lights, hue
  348–356°, mean L 0.448, median C 0.043, covering 0.0158–0.224 % of the frame depending on the
  threshold (0.0197 % at C ≥ 0.04, L ≥ 0.30), 97 % of them inside the castle box. That hue is
  outside §3.4's warm-point window (45–100°), so warm points are 0 at every threshold. ref2's mean
  luma is 62.5, 0.42–0.50 of the day images' means, against LP-4's 0.49, the trailers' night ÷
  day mean luma [MEAS R-VB] (consistent) [MEAS R-OI `lp4_luma.py`].
- **Shade is darker and less chromatic, and loses yellow.** Same-material shade ÷ lit Y in day
  pairs runs from 0.164 (P2, roof tiles in the tower's cast shadow) to 0.658 (P5, canopy
  self-shadow); P2 is below §3.4's 0.21–0.76 and P1 (0.208; 0.208–0.214 over boxes) at its lower
  edge; the rest are inside. The chroma ratio is 0.155–0.883 and db is negative in 8 of the 10
  day pairs; the exceptions are canopy self-shadow, P5 (C ratio 1.19) and P8 (1.42).
- **No shadow turns visibly blue.** The roof-tile shadow is near neutral (C 0.0097, from 0.0627
  lit); the winter snow's cast shadow is near neutral (C 0.0074, db −0.028; shade ÷ lit 0.353,
  0.353–0.427 over the band-core boxes). Only ref3's grass shade drifts cooler, 22–30° (P7), in a
  scene whose whole palette is blue-green. Shaded petals are less yellow than lit ones by −17.5°
  (−15.4 to −30.2° over six variants; the sign is robust), at shade ÷ lit Y 0.249
  [ASSUMPTION R-OI: lit and shaded petals share an albedo; check by tracking single flowers
  across a sun edge].
- **Foliage ramps** (colour §5.2): chroma grows with lightness on ref1's trees (F1: C 0.031 to
  0.090, ratio 2.95, hue 73° to 89°). A crown that reads backlit goes from a dark warm interior
  (hue 16°, C 0.020) to a golden lit side (hue 57°, C 0.095), a ratio of 4.7 (F2) [OBS R-OI ref1].
  ref2's clumps rise 2.0–2.3×. Highlights desaturate (F3 peaks at C 0.108 and
  falls to 0.093 at the top decile; ref4's snow-dusted trees fall from 0.045 to 0.014 where the
  snow is). ref3's canopies are flat in chroma at about 0.045. Rim light: inconclusive.
- **Sky and aerial perspective:** ref1's sky is flat over 100 px (L 0.61–0.62, hue 270°); ref3's
  and ref4's horizons are brighter and paler than higher up (ref3: about +0.045 L and −0.03 C).
  ref3's distant lit canopy is 41° bluer than a near lit leaf mass (219° against 178°, C 0.045
  against 0.039). A1 was dropped and A4 is mixed material; A5 is inconclusive. One canopy pair and
  one sky profile are thin evidence of a strong, short-range depth cue at eye level [INF R-OI].
- **Clipping and roll-off:** clipped white ≤ 0.00001 of any frame; ref2 crushes red at night
  (3.94 % of pixels have a channel at 0). Day images roll highlights off into lower chroma (top
  0.5 % of L less chromatic than the 70–80th percentile: ref1 0.0715 against 0.0868).
- **Cast-shadow edge:** the tower cone's shadow on ref1's roof has a 10–90 % width of 17 px
  (median, IQR 15–19, n 24), 0.0153 H; occluder distances are unknown, so no sun size follows.
- **Softness:** edges accepted as in focus have σ 0.77–1.39 px against a pipeline floor of about
  0.65 px; render softness beyond the floor is about σ 0.41–1.23 px.
- **Per-piece variation** (colour §5.7):
  - 78 sunlit roof tiles: per-tile L 0.659 ± 0.025, C 0.062 ± 0.006, hue 107.3° ± 12.6°; inside
    a tile L sd 0.0017; between ÷ within 14.24. The between-tile sd includes shading, so it is an
    upper bound on albedo variation; the within-tile sd is a lower bound (compression). 5° hue bins
    from 85° to 135° are all populated: the tint reads continuous [INF R-OI].
  - The cottage wall: plaster L 0.849, C 0.075, hue 72.9°; quoins L 0.790 ± 0.039, C 0.101 ±
    0.016, hue 69.6° ± 3.2°; string course L 0.788 ± 0.019, hue sd 2.2°; exposed stones L 0.791 ±
    0.009, hue sd 1.4°. One hue family (65–74°): stone separates from plaster by value and chroma,
    not by hue (quoins 0.059 L darker and 0.026 C more chromatic; exposed stones 0.058 L darker and
    0.023 C more chromatic [DERIVED R-OI `derived.py`]).
  - Contact darkening: a dark line under every tile course, with a light upper lip on each tile
    [OBS R-OI ref1].
- **Matte surfaces:** no visible specular highlights on plaster, tiles, stone or leaves; water
  highlights are low-contrast and blue [OBS R-OI ref1, ref3 and ref4]. The round tower shades
  smoothly from cream to grey-brown with a gradual terminator [OBS R-OI ref1].
- **Leaf shapes:** canopy leaves read as large leaf-shaped cards with crisp outlines [OBS R-OI ref3
  and ref4]; meadows show single grass blades and flat petals [OBS R-OI ref1].
- **Snow and water** (values for later ADRs, never swatches of ours): snow caps L 0.906, C 0.017
  (a warm white, unclipped); sunlit ground snow L 0.881, C 0.024. ref3's pond: deep centre L
  0.378, C 0.063, hue 238°; the far-bank reflection L 0.598; ripple highlights 0.51 % of water
  pixels, 0.097 L above their surround, blue (hue 240°), not white.
- **Falling snow** (ref4, one frame): about 120–125 flakes per megapixel of the dark-background
  box (n ≈ 30); equivalent diameter median 7.1 px (0.0065 H), p10–p90 0.0036–0.0083 H;
  near-neutral and slightly cool (C 0.021, hue 291°). Flakes over bright snow are not counted.
- **Per-scene hue families differ widely:** the best 90° window starts at 30° (ref1), 150° (ref2,
  ref3) and 0° (ref4).

### 3.2 Depth of field [MEAS R-OI colour §6, T5–T9; DERIVED R-OI `dof_cap.py`]

- **Eye-level frames blur the near field and leave the far field unresolved.** Near-field region
  medians are 0.0044–0.0119 H in the main edge selection (0.0033–0.0119 over the four
  selections), on 4–8 edges per region; ref3's bottom foreground is 0.0044 H with an
  order-statistic interval of 0.0029–0.0074 H at 0.93 coverage. Far and mid fields are at or below
  about 0.002 H (region medians up to 0.0019–0.0022 H over the four selections), which at the
  references' native height of about 1114 rows is about 2 px, E1's resolution limit (0.002 × 1114
  = 2.23 px [DERIVED R-OI]): their blur is not resolved, so it lies somewhere between 0 and about
  0.002 H. ref3's pond, the focal region, is 0.0024 H.
- **ref1, the low builder view, blurs its background trees by 0.0027–0.0034 H.** If the owner
  counts such views as eye level, the far rule below gives 0.003–0.004 H instead of 0.002 H.
- **ref2 (tilt-shift; source not stated):** top band 0.0123 H, bottom band 0.0050 H, hill crest
  0.0143 H, so top ÷ bottom ≈ 2.45 [DERIVED R-OI]; round bokeh discs with a median radius of
  0.0237 H (maximum about 0.030 H).
- **The cap.** Rule: the largest multiple of 0.001 at or below the smallest eye-level near-field
  region median, per edge-selection variant. The four variants' smallest near-field medians are
  0.00439, 0.00459, 0.00327 and 0.00347 H, so the rule gives 0.004, 0.004, 0.003 and 0.003. Only
  **0.003 H** is at or below every near-field median in every variant; 0.004 is above the smallest
  median under the two variants with the lower edge-step threshold (by 0.00073 and 0.00053 H
  [DERIVED R-OI `derived.py`]). The proposal therefore takes 0.003 H as both the default and the
  ceiling, and shows 0.004 only as a calibration point. In pixels: 2.16 / 3.24 / 4.32 / 6.48 at
  720 / 1080 / 1440 / 2160 rows [DERIVED R-OI].
- **The far default.** Rule: the largest eye-level far/mid region median, rounded to 0.001: 0.002 H
  in every variant. At the references' native height this means no resolved blur beyond the focus;
  it is the upper end of an unresolved estimate, not a measured blur. At other heights the same R/H
  is 1.44 / 2.16 / 2.88 / 4.32 px at 720 / 1080 / 1440 / 2160 rows [DERIVED R-OI], which is
  resolvable at 1440 and 2160 rows, so a default of 0.002 may blur the background more than the
  references do. The sweep therefore also offers a = 0.001 (1.08 px at 1080 rows). ADR 0023 revision
  4 sets the default far asymptote to 0.001 H: that is the lead's choice, not this rule's value, and
  0.002 H stays a sweep point.
- **A sweep for the owner:** frame caps of 0.001, 0.002 and 0.003 H, each with a far asymptote a
  of 0.001 or 0.002 H where a ≤ the cap (five pairs), and none (a = 0: with a thin lens,
  r/H = a·|1 − s/d| is then 0 at every depth, so the near field is sharp too [DERIVED R-OI]).
  Calibration points, never candidates: 0.004 H (what the cap rule gives under two of four
  selections) and 0.007 H, the references' own near-field level (pooled near-field edges: median
  0.0074 H, n 30; median of the region medians 0.0067 H).
- **A leaf-detail bound** (form §9): blurring ref1's green treeline by σ up to about 0.1 of the
  median leaf length (11.2 px) keeps about 90 % of the leaf-scale outline; 0.2–0.3 leaf lengths
  remove 40–75 % [MEAS R-OI `blur_sensitivity.py`]. Where leaves span ≥ 8 px, σ ≤ about 0.1 leaf is
  R/H ≤ about 0.0018 for a disc of the same second moment [DERIVED R-OI: R = 2σ = 2 px; 2 ÷ 1114].
  Both source studies recommended a cap at the smaller of the references' blur and this bound (form
  §9 and §11 item 9; proto G6). **This synthesis departs from that:** the cap follows the
  references' blur, and the leaf bound is reported, not enforced, because it trades leaf detail
  against blur strength and only the owner can judge that trade. Every cap of 0.002 H or more is
  above the bound, and on our own leaf cards 0.002 H keeps only 0.58–0.63 of the leaf-scale outline
  at 1080 rows (colour rule; table below), not the bound's about 0.9. The sweep adds 0.001 H, the
  one point at or below the bound, so the owner can see the trade.
- **Thin-lens consequences of a sharp character** (colour T9):
  - With the focus on the character and a = 0.002 H, the character stays ≤ 0.5 px (0.000463 H at
    1080 rows) only while the focus is within ±23 % of the character's depth (±12 % at 2160 rows;
    ±46 % and ±23 % with a = 0.001).
  - Beyond the focus the CoC rises toward a: 0.5a at 2s, 0.75a at 4s, 0.9a at 10s. A character
    in focus therefore softens the background slightly, the opposite of the references' pattern
    (a blurred near field and no resolved far-field blur), unless a is very small [INF R-OI].
  - The near field reaches the cap 0.003 at d = 0.40 s (a = 0.002); a thin lens's CoC is
    unbounded as d falls, so the frame cap is also the near-field clamp.
  - Revision 3's first-person rule ("≤ 0.5 px at depths ≥ 2 m") cannot hold with any eye-level
    blur: with a = 0.002 the CoC exceeds 0.5 px beyond 1.30 s at 1080 rows.
  - With a = 0.001 the near field reaches the cap 0.003 at d = 0.25 s, and the CoC exceeds 0.5 px
    beyond 1.86 s at 1080 rows [DERIVED R-OI `dof_cap.py`, `derived.py`].
  - A preset specified by a (not by an f-number) meets the far default by construction.
- **Our canopies under these caps** (proto §7, pooled over the two leaf-card trees, kept
  fraction of the leaf-scale outline, colour rule / AOV indicator):

  | R/H | 540 rows | 1080 rows | 1440 rows |
  |---|---|---|---|
  | 0.001 (added after the check; `blur_low.py`) | about 1.0 (0.992–1.005 / 0.991–1.004; R = 0.54 px) | 0.74–0.79 / 0.96–0.99 | 0.74–0.82 / 0.85–0.91 |
  | 0.002 | 0.64–0.71 / 0.88–0.92 | 0.58–0.63 / 0.67–0.81 | 0.51–0.58 / 0.48–0.75 |
  | 0.003 | not run | 0.37–0.46 / 0.34–0.66 | 0.31–0.43 / 0.28–0.62 |
  | 0.004 | 0.35–0.49 / 0.38–0.66 | 0.21–0.35 / 0.17–0.50 | 0.19–0.30 / 0.14–0.47 |

  From 0.002 up, the same R/H removes more at more frame rows; at 0.001 the colour-rule fraction
  is about the same at 1080 and 1440 rows (0.74–0.79 against 0.74–0.82) and the indicator falls
  (0.96–0.99 to 0.85–0.91). Our 1-voxel cards lose detail to blur faster than the references'
  leaves: even 0.001, below the leaf-detail bound, keeps 0.74–0.79 of our
  outline at 1080 rows by the colour rule, where a blur at the bound keeps about 0.9 of the
  reference treeline's.

### 3.3 Form and fidelity [MEAS and OBS R-OI form §2–§7; DERIVED by `derive.py`]

**Built models** (ref1 unless stated; metres at the 2.1 m door):

- **Roof:** 13 ± 1 courses on the cottage slope; eave tile pitch 0.46–0.51 m (0.44–0.53 m over a
  door of 2.0–2.2 m), 18–20 voxels; size CV 0.084 (true variation at most about 0.07–0.08, since
  the CV includes estimator noise); image-plane tilt SD 5.4° (p95 about 9°); vertical offset SD
  0.096 course; running bond; thickness ≤ 0.033–0.065 m (blur-limited). Turret cone tiles are
  0.64–0.67 m, 1.26–1.46× the main tile, in 6–7 courses at a slope of about 55°.
- **Walls:** eave at 2.57–2.65 DH; a string course 0.21–0.25 m tall with its top at about 1.96 DH;
  quoins 8 per corner on the left and 8–9 on the right, 0.47–0.96 m tall, faces 0.56–0.78 m;
  voussoirs 0.41–0.57 m; exposed stones under peeled plaster 0.20–0.49 m, covering 0.115 of the
  visible wall (0.125 with a broader mask), clustered at the base and next to the door; door width
  0.67–0.78 DH.
- **Chimney:** 2 stones per course, courses 0.30–0.44 m.
- **ref4's tower** (assumed scale): merlon pitch ÷ width 1.42–1.72, crenel ÷ merlon 0.42–0.62,
  courses 0.25–0.31 m, ivy stems ≤ 0.044–0.067 m; snow caps on merlons 0.10–0.17 m (4–6.7 voxels).
- **ref2's castle** (no scale): 8–10 spires; 40–60 lit openings, 0.10–0.15 per (lancet height)²;
  lancets 8–10 px wide; low-confidence counts by eye.

**Trees and plants:**

- **Three scales in a canopy:** 3–6 lobes per canopy, each 0.45–0.69 of the canopy width; leaves
  0.03–0.11 of a lobe (9–37 leaves across), aspect 1.5–3.0 (medians 1.9–2.5).
- **Oversized leaves and flowers:** green-tree leaves ≥ 0.15–0.26 m (≥ 6–11 voxels), 1.5–5× a
  real 5–10 cm leaf; lobes ≥ 2.9–3.3 m. Climbing roses on the cottage wall 0.18–0.31 m (7–12
  voxels, 1.8–6.2× real) [OBS R-OI ref1]; stems ≤ 0.05–0.065 m; a lupin-like
  spike 0.33–0.39 m wide; ground flowers ≤ 0.25–0.41 m; grass blades ≤ 0.05–0.10 m wide. Tiles
  are oversized about 1.5–3.4×; plants more than tiles.
- **Silhouette roughness** E_oc at D/64 / D/32 / D/16: ref1's green treeline 0.063 / 0.224 / 0.377
  (two crowns meet in a slot), its single crown 0.058 / 0.205 / 0.273, the autumn treeline 0.094 /
  0.223 / 0.363; ref4's distant snowy canopies 0.000 / 0.017 / 0.059. The rise from D/64 to D/16 is
  3.9–6.0×; box dimension 1.04–1.08. **Advisory band:** 0.05–0.12 / 0.18–0.27 / 0.25–0.45 where
  leaves span ≥ about 8 px, and ≤ 0.06 at D/16 for distant canopies.
- **Trunks:** one measured trunk (n = 1) is 1.38× wider at the base than 0.36 base widths up and
  tapers continuously by 3.5× over 1.09 base widths, with vertical grooves rather than rough bark:
  a hint, not a band.
- **Rocks:** small rocks are rounded (ref3); ref4's cliff is planar facets of 80–130 px (1.8–2.9 m
  at the assumed scale).
- **Snow by facing** (ref4's snow-capped lobe, a spherical-lobe proxy): coverage 0.85 within 15° of
  up, below 0.5 from 30–45°, 0.14–0.23 sideways (75–120° from up; 0.17 and 0.23 in the 90–105° and
  105–120° bins), 0.05–0.09 facing down (beyond 120°), 0.459 over the upper half and 0.11 over the
  lower half (form §3's 15° table; `derived.py` item 13).

**Readability against ADR 0020's LOD ranges.** A piece is readable while it spans ≥ 8 px (ADR 0023
§4). Tiles of 0.46–0.51 m are readable to 36–40 / 54–59 / 71–79 m (LOW / MID / HIGH); tree leaves
of ≥ 0.15–0.26 m to ≥ 12–21 / 18–31 / 23–41 m. Under 01/05 (ADR 0020 §12: "LOD k is used from d_k
out to d_{k+1}, and LOD 0 also covers [0, d_0]"), LOD0 spans [0, d₁] = 34.4 / 68.8 / 137.5 m, so
tiles outlast LOD0 on LOW only and leaves stay inside LOD0 on every tier [DERIVED R-OI]. ADR 0023
revision 3 §4 instead says that LOD1 starts at 17.2 m on LOW (d₀); at LOW's d₁ a 40 cm course
spans about 7.3 px and a 20 cm course about 3.6 px [DERIVED R-OI `derived.py`]. Under 02, LOD0
ends at 7.8 / 23.4 / 31.2 m (ARCHITECTURE §5.2's figures; not re-derived here).

**Fidelity bands in our units** (advisory; form §7): main tile 0.40–0.55 m (16–22 voxels); cone
tiles 1.2–1.5×; 12–14 courses; offset SD about 0.1 course (±1 voxel); size CV 0.05–0.10; rotation
SD 4–7° only once O7 shows tilt as rotation; ashlar courses 0.25–0.45 m; quoins 0.45–1.0 m (18–40
voxels), faces 0.55–0.80 m (22–32); string course 0.20–0.25 m (8–10); voussoirs 0.40–0.60 m
(16–24); exposed stone 0.10–0.15 of the wall; chimney courses 0.30–0.45 m with 2 stones; merlon
pitch ÷ width 1.4–1.75; snow cap 0.10–0.20 m (4–8 voxels); snow coverage ≥ 0.8 facing up, about
0.5 at 30–45°, ≤ about 0.25 sideways and ≤ 0.1 facing down (form §7 gives "≤ 0.15 sideways and
down", which the measured 0.17 and 0.23 at 90–120° exceed, so this synthesis uses a sideways
band that spans the data); leaves ≥ 0.15–0.30 m (≥ 6–12 voxels); flower heads
0.15–0.40 m (6–16 voxels, so they survive LOD1 as 3–8 voxels); ivy stems 2–3 voxels if built;
cliff facets 1.5–3 m; at vista distance the smallest repeated element ≥ 8 px.

### 3.4 Prototype: trees and models at 2.5 cm voxels [MEAS R-OI proto §3–§7, §12]

**Variants** (one seed, `0x5EED7EE0`; trees about 9.05–9.18 m tall with five 3.17 m lobes):

- **T0:** a solid lobe volume, 3 tints (ADR 0023 §9's interim default (c)).
- **T1:** voxel leaf cards 6 × 3 voxels (0.15 × 0.075 m), 1 voxel thick, 3 tints, on a solid core.
- **T2:** voxel leaf cards 12 × 5 voxels (0.30 × 0.125 m), the same construction.
- **Roof patch:** 45°, 13 courses, tiles 2 voxels thick on a 2-voxel deck, tile pitch 18.18 voxels
  (0.45 m), CV 0.063, butt offset SD 0.095 course, 3 tint ids.
- **Plastered wall corner:** stones with 3 tint ids, block pitch 23.4 ± 5.5 voxels, exposed stone
  0.118 of the visible wall (the peel threshold was tuned once to land in the band; nothing else
  was tuned toward a reference number).

**Bytes** (serialised chunk blobs + 8 B entries, over three placements):

| Variant | Bytes | B per surface voxel | Note |
|---|---|---|---|
| T0 | 443,936–449,944 | 2.92–2.96 | closest to ME-3's 3.0 |
| T1 | 876,384–878,128 | 1.92–1.93 | +96 % over T0 [DERIVED] |
| T2 | 1,016,448–1,019,576 | 2.06–2.07 | +128 % over T0 [DERIVED] |
| Roof | 102,400–123,376 | 1.83–2.21 | |
| Wall | 165,200–225,824 | 2.05–2.81 | +27 % / +37 % off chunk alignment |

- All variants are under ME-3's 3.0 B per surface voxel; 99.7 % (T1) and 99.9 % (T2) of payload
  bricks hold ≤ 4 materials (ADR 0023 §7's aim).
- LOD1 and LOD2 bytes are about 0.20–0.25 and 0.04–0.07 of LOD0. Leaf cards thicken: leaf volume
  grows ×2.16–2.20 at LOD1 and ×3.97–4.40 at LOD2 in LOD0-voxel equivalents, as ADR 0023 §8 item 6
  predicts. Leaf tints drift toward the smallest id (ADR 0020 §9's tie rule): T1's three leaf tints
  go from 0.333 / 0.335 / 0.332 at LOD0 to 0.462 / 0.322 / 0.216 at LOD2. Hashed per LOD-k voxel,
  as the prototype does, per-voxel tint offsets become 10 cm blocks at LOD2 [OBS R-OI proto G7:
  our own render `tree_T1_eye20_lod2.png`, 405,165,550,300].
- **Models** (proto §9): tiles, per-tile tints, quoins, courses and the base peel are visible at
  3 m and 10 m (3.9 and 1.17 px per voxel); every edge is a sharp right angle (the prototype has
  no smoothing or edge wear), and an isolated exposed stone high on a shaded face reads as a dark
  rectangle under hard light [OBS R-OI proto §9: our own renders `wall_3m_lod0.png` and
  `zoom/wall3_peel.png`, whole images].

**Memory at forest density** [DERIVED R-OI `memory.py`; ASSUMPTION R-OI: 200 trees/ha, a closed
woodland, every ring footprint forested; check against a forestry stand-density table]:

| | T0 | T1 | T2 |
|---|---|---|---|
| Per tree, LOD0 | 0.447 MB | 0.877 MB | 1.018 MB |
| Per hectare at 200 trees/ha | 89.4 MB | 175.4 MB | 203.6 MB |
| Added bytes per 2.5 cm column at 200 trees/ha | 5.6 B | 11.0 B | 12.7 B |
| Rings 0–2, share of the VRAM geometry pool (LOW / MID / HIGH) | 26.3 / 34.0 / 41.1 % | 46.5 / 60.2 / 72.9 % | 51.3 / 66.4 / 80.4 % |
| Ring 0 alone (LOW / MID / HIGH) | 9.2 / 11.8 / 14.3 % | 18.0 / 23.2 / 28.1 % | 20.9 / 27.0 / 32.7 % |

- Pools 0.60 / 1.60 / 5.0 GB; vx-lod's provisional ring cubes (R = 24 / 45 / 88 chunks). Rings 3 and
  beyond were not measured. Everything is linear in density (÷ 4 at 50 trees/ha).
- ME-3 also caps resident geometry at 16 B per column; terrain alone is 7–16 B per column in r01,
  so leaf-card forests at 200 trees/ha could exceed the column cap [INF R-OI]. Whether ME-3's
  column figure includes vegetation is not stated in ACCEPTANCE.
- A disc of radius d₀ would hold 6.6 / 5.7 / 5.4× less LOD0 area than the ring cube, so memory
  statements must use the ring cubes [DERIVED R-OI].
- **Brick sharing** (hypothetical; ADR 0020 defines none): identical payloads within one object
  would save 1.0–4.2 % for trees, 23–36 % for the roof and 72–90 % for the wall. Sharing is not a
  lever for trees.

**Silhouettes** (E_oc at D/64 / D/32 / D/16; D = 195 px nominal at 540 rows):

| Frame rows (px per voxel) | T0 | T1 | T2 |
|---|---|---|---|
| 540 (1.54) | 0.001 / 0.004 / 0.008 | 0.092 / 0.115 / 0.138 | 0.310 / 0.402 / 0.459 |
| 1080 (3.08) | 0.011 / 0.013 / 0.019 | 0.218 / 0.263 / 0.290 | 0.550 / 0.710 / 0.817 |
| 1440 (4.10) | 0.020 / 0.025 / 0.030 | 0.275 / 0.325 / 0.356 | 0.714 / 0.888 / 1.019 |
| 1620 (4.61; the checker's run) | 0.025 / 0.030 / 0.036 | 0.292 / 0.349 / 0.380 | 0.703 / 0.878 / 1.009 |

- **Only 540 rows is a like-for-like comparison:** there our lobe spans D ≈ 195 px, as the
  references' canopies do (D ≈ 190–200 px at their native height); no reference was measured at
  D = 390–520 px, so the 1080- and 1440-row comparisons below set our renders against a band
  measured at about half their D, and E_oc is scale-free only for features of several pixels
  (proto §7: "These verdicts are specific to 540 rows").
- Against the advisory band 0.05–0.12 / 0.18–0.27 / 0.25–0.45: at 540 rows (matched D) T1 is
  inside at D/64 only and well below at D/32 and D/16, and T2 is above at every radius, so the
  band lies between T1 and T2. At 1080 and 1440 rows (unmatched D, for orientation only) T1 is
  inside at D/32 and D/16 and above at D/64 (1080), or above at D/64 and D/32 and inside at D/16
  (1440); T2 is above at every radius. T0 is below the band everywhere.
- **Our profile is flat:** D/16 ÷ D/64 is 1.3–1.9× for T1 and T2 against 3.9–6.0× for the
  references. Ours has no structure between leaf and lobe (no leaf-cluster level).
- **Stair-steps:** T0's outline excess is negligible at 1.5–2 px per voxel (≤ 0.008) but measurable
  at tier resolutions (0.011–0.036 at 3–4.6 px per voxel), with a visible 1-voxel staircase at
  1440 rows [OBS R-OI proto `out/fix/zoom/T0_r1440_edge.png`, whole crop, our own render]. Raw
  face normals show every terrace as a dark line on the smooth volume and as striping on 45° tiles
  at 3.9 px per voxel [OBS R-OI proto `out/zoom/T0_eye6_terrace.png` and `out/zoom/roof3_tiles.png`,
  whole crops].
- **Determinism:** two full runs are byte-identical (manifests, counts, all 40 PNGs); a one-thread
  rerun of one view gives the same image and world hashes as the two-thread run; generators use
  vx-core's `Rng` and `dmath` only.

## 4. What transfers: principles in our own words

1. **Three scales in foliage.** A canopy is a few big rounded clumps, each roughened by leaves of
   about a tenth to a thirtieth of its width; below the leaf scale the outline is clean. A middle
   level of leaf clusters probably carries most of the roughness at coarse radii [INF R-OI: from
   the references' rising outline profile against our flat one; no cluster was segmented].
2. **Oversize what is counted, never what is used.** Leaves, flowers and roof tiles are shown well
   above real size (tiles about 1.5–3×, plants 2–6× or more) so they stay countable at play
   distance; doors and storeys stay at human scale.
3. **Few, large, slightly irregular pieces.** About 8–9 quoins up a house corner, about 13 courses
   on a roof; irregularity about a tenth of a course in position and under a tenth in size.
4. **Plaster first, stone where wear would expose it**, about an eighth of the wall, gathered at the
   base and beside openings.
5. **Accent elements get bigger units:** turret tiles about a third larger than the main roof's.
6. **Snow follows facing:** full on top, about half at 30–45° from up, sparse on sides and
   undersides; on masonry a cap a fraction of the element's width thick.
7. **Distance simplifies silhouettes:** leaf-scale roughness appears only where a leaf spans
   several pixels; far canopies become smooth puffs; far buildings read through silhouettes and
   lit openings.
8. **Smooth trunks that widen continuously toward the base**, grooved rather than rough (one
   trunk measured).
9. **Two rock grammars:** small rocks rounded, cliffs as large planar facets.
10. **Shade loses chroma and yellow; it does not turn blue.** Shadow on near-neutral surfaces stays
    near neutral (C about 0.01 or less); the cool drift that exists comes with a blue-green scene.
11. **Lit foliage gains chroma toward the light** (2–5× from the darkest to the lit decile), and
    backlit crowns read warm inside; highlights roll off into lower chroma.
12. **Pieces vary more between each other than inside themselves** (about 14× for tiles); within
    one wall, materials separate by value and chroma within one hue family.
13. **Each scene keeps its own hue family**, and night may be one cool wash with sparse accents
    whose hue is a choice, not a law.
14. **Eye-level blur, where present, is near-field and small; the far field shows no resolved
    blur** (at most about 0.002 of the frame height, the measurement's limit at the frames' native
    height). Strong blur belongs to the tilt-shift view.

## 5. What is not adopted, and why

- **Any measured colour as a palette entry, and any measured model as an asset.** Originality
  guardrail; AD-7 (iv)'s lint flags default colours within ΔE_OK 0.02 of a reference dominant
  colour, and this note proposes adding R-OI's dominant colours to that lint.
- **Widening ADR 0023 §3.4's bands to these frames.** A band widens only with an AD-8 record; the
  frames are recorded as advisory comparison data instead.
- **Eye-level blur at the references' own near-field level (about 0.007 H).** The owner asked for
  subtle; the cap sits at or below every measured near-field region median.
- **A ceiling of 0.004 H.** It is what the cap rule gives under two of four edge selections, but it
  exceeds the smallest near-field median (0.0033 and 0.0035 H) under the other two; it stays a
  calibration point unless the owner chooses otherwise (owner Q1).
- **The leaf-detail bound as a hard cap.** Both source studies recommended it; it is reported in
  B-DOF-EYE and offered as the sweep's 0.001 point instead (section 3.2).
- **Tilt-shift outside the builder view**, including any tilt at eye level (owner item 5; the
  ruling keeps the eye-level focal plane untilted).
- **The references' pattern (soft near field, no resolved far-field blur) with the focus behind
  the character.** The character stays in focus (ADR 0023 AD-1 (iii)); the owner can say
  otherwise (section 3.2).
- **A rim-light term for foliage.** The measurement was inconclusive.
- **A blue split-tone shadow tint by default.** The frames' shadows are near neutral.
- **Tile rotation jitter now.** Below about atan(1/L) it voxelises to a stair-step; it waits for O7
  (ADR 0023 §7). Whole-voxel offset and size jitter carry the irregularity until then.
- **Brick sharing as a memory lever for trees.** It saves 1.0–4.2 % (hypothetical).
- **Water in default presets now.** O12 still blocks water rendering; ref3's pond is evidence for
  the owner's Q2, not a decision.
- **Bloom values.** Bloom was not identified (not measured).

## 6. Limitations

- Four frames from video, one per scene class; display-referred, re-encoded, unknown grade,
  possibly rescaled and cropped. No number is an albedo or a radiance.
- Scene classes are judgements; ref1 is treated as a low builder view, ref4 as out of class for
  clear-day bands. ref2's source is not stated.
- DoF: a disc kernel is assumed (a Gaussian-like kernel reads about 9 % higher); each near-field
  median rests on 4–8 edges; the cap rule gives 0.003 or 0.004 depending on edge selection, and only
  0.003 holds under all four; region boxes were chosen by eye; E1 does not resolve R below about
  2 px, so the far rule's 0.002 is the upper end of an unresolved estimate (ADR 0023 revision 4's
  default is 0.001, the lead's choice).
- Scale rests on a 2.1 m door (an allocation) and, for ref4, an assumed merlon; tree heights
  behind the facade are facade-plane equivalents (camera height not measured); widths under about
  6 px are upper bounds.
- The blur sensitivity uses a Gaussian on sRGB values, not a thin lens in linear HDR.
- The prototype is one seed, one tree shape, one roof pitch and one wall; LOD1 and LOD2 are a
  fallback outside M1's storage; memory shares assume a density and a fully forested ring; rings 3+
  are not measured; GPU memory and any frame cost are not measured.
- **Not measured:** any timing; DoF cost; traversal step counts through card canopies; the
  references' bloom; ambient life (motes, pollen, birds; none seen); mortar joint width; ridge
  tiles; in-plane tile tilt; branch structure; bark groove spacing; leaf tip shape; ivy leaf size;
  cliff-top snow thickness; metric sizes in ref2 and ref3; how the references render or LOD.

## 7. Independent checks and their corrections

Both checks were run by separate agents; every finding was re-checked before it was applied, and
the pre-check versions are kept in the scratch space. Every value in this note is the corrected one.

**Colour check, CC-1 to CC-15** (138 claims confirmed; all fifteen findings applied):

- CC-1 (high): the frame cap 0.004 → **0.003 H** (0.003–0.004 by edge selection), applied to all
  four variants; the robustness claim was removed; the owner sweep gained the 0.007 H calibration
  point (the check suggested about 0.006; the revised regions give 0.0067–0.0074).
- CC-2: A1 dropped; P8 re-picked (0.827 "above band" → 0.404, retracted); P9 moved into the band
  core (0.59 → 0.353).
- CC-3: the edge-sharpness misses interpreted (ref1's top band 97.3 % sky; ref2's miss recorded as
  a sweep input).
- CC-4: ref1 classed builder only, with its background as counter-evidence; ref4's bushes split.
- CC-5: flake density 187.5 → 125.0 per MP (box moved off a bright strip).
- CC-6 to CC-13: box variants and ranges (P1, P7, P12, F1, F7, A2, petals), emitter thresholds,
  band-edge misses within method uncertainty, ref4 out of class, labels and citations (the
  check's tower-band location was not adopted, with profile evidence), the tile ratio 14.5 →
  14.24, arithmetic and wording, far-field values that are zero by construction.
- CC-14: the thin-lens analysis and per-camera draft text added; CC-15: five mapping rows added.

**Form and prototype check, CF-1 to CF-12** (62 claims confirmed, 34 form and 28 prototype; a
mode comparison of the prototype's traversal gave 0 mismatches over 11 views × 518,400 rays; all
twelve findings applied):

- CF-1: ADR 0023 §4's LOD statement corrected to ADR 0020 §12 (LOD0 spans [0, d₁]); tiles outlast
  LOD0 on LOW only.
- CF-2: every silhouette number labelled with frame rows and px per voxel; renders at 1080 and
  1440 rows added; blur kept fractions re-measured at tier resolution.
- CF-3, CF-4: the stair-step baseline replaced by a measured one; the metric's corner bias and its
  scale-free limit documented (the mechanism was not confirmed and is stated as such).
- CF-5: a single-crown reading added; the D/16 band 0.30–0.45 → 0.25–0.45.
- CF-6: the door default attributed to ADR 0023 §13 alone.
- CF-7: the DoF proposals name AD-12 as well as AD-1 (iii), and keep AD-1 (iv) unchanged.
- CF-8: tree heights behind the facade stated with their condition.
- CF-9: the prototype's lobe diameter labelled nominal (apparent 154–260 px).
- CF-10: the trunk band labelled n = 1, a hint; the prototype's 1.40 vs 1.3–1.5 declared not
  like-for-like.
- CF-11: UI regions excluded rather than set to background (r1_autumn 0.103 / 0.222 / 0.384 →
  0.094 / 0.223 / 0.363; r4_far 0.055 → 0.059 at D/16).
- CF-12: leaf lower bound ≥ 5–11 voxels for the orange bush; "ADR 0020 does not allow sharing" →
  "defines no sharing".

## 8. Commands

The commands that produced every [MEAS R-OI] number are listed in the study reports: colour §12,
form §14, proto §11 (with the prototype's source and script hashes), CC §10 and CF's command
section. They ran in the cloud container of AGENTS.md §3 under `nice -n 10`, with Python run as
`python3 -I` from outside the input directory. No wall-time measurement was taken.

Commands run for this synthesis (2026-12-16; Python 3.13.18):

```sh
cd /tmp/claude-0/s/285910156668/scratchpad/refimg
(cd src && sha256sum -c SHA256SUMS)                       # all four OK
sha256sum colour/out/dof_cap.json colour/results.json form/results.json colour/report.md \
  form/report.md proto/report.md check-colour/report.md check-form/report.md
git -C /home/user/voxel-game-engine branch -a | grep wf_87fcec9b       # target-branch rule
git -C /home/user/voxel-game-engine show worktree-wf_87fcec9b-6ae-8:docs/adr/0023-art-direction.md \
  > synth/work/0023-branch.md                       # likewise 0024; HEAD copies for rebase notes
sha256sum synth/work/0023-branch.md synth/work/0024-branch.md
diff synth/work/0023-branch.md synth/work/0023-head.md     # rebase notes in proposal.md
python3 -I synth/scripts/derived.py > synth/derived.txt    # arithmetic of this note and proposal.md
# after the independent check of this synthesis (section 10): kept fractions at R/H 0.001
nice -n 10 python3 -I synth/scripts/blur_low.py proto/out 540 synth/work/blur_low/r540
nice -n 10 python3 -I synth/scripts/blur_low.py proto/out/fix/r1080 1080 synth/work/blur_low/r1080 \
  > synth/work/blur_low/r1080.log
nice -n 10 python3 -I synth/scripts/blur_low.py proto/out/fix/r1440 1440 synth/work/blur_low/r1440 \
  > synth/work/blur_low/r1440.log
python3 -I synth/scripts/check_proposal.py synth/proposal.md synth/work > synth/check_proposal.txt
```

`synth/scripts/derived.py` (SHA-256
`6d06ae4a731c7b54ea6a86ca356d243155d44c60fd6d08698638e43910943f30`; before the check of this
synthesis `c5fac581…`; output `synth/derived.txt`, `eee5f1e5…`) reads no image and no input file: it
recomputes d₀ and d₁ under 01/05 (17.19 / 34.38 / 68.75 m and 34.38 / 68.75 / 137.51 m), the px
spanned by 40 cm and 20 cm courses at LOW's d₁ (7.25 and 3.63) and at 17.2 m (14.5), the cap in px
(2.16 / 3.24 / 4.32 / 6.48), 0.5 px as R/H at 1080 rows (0.000463) and the cap's ratio to it (6.48),
the cone-tile voxels (16.8–30.0), the quoin heights on the 8-voxel course lattice within 0.40–1.0 m
(16, 24, 32, 40 voxels), the leaf-card byte increases (+0.962 and +1.276), ref2's top ÷ bottom
(2.45), the leaf-detail bound (0.0018), quoins vs plaster (0.059 L, 0.026 C) and exposed stones vs
plaster (0.058 L, 0.023 C), the near depth where a = 0.002 reaches 0.003 (0.40 s), and, added after
the check: 0.004 minus the two near-field minima it exceeds (0.00073, 0.00053), R/H 0.001 in px
(0.54 / 0.72 / 1.08 / 1.44 / 2.16 at 540 to 2160 rows), 0.002 at 1114 rows (2.23 px), the near depth
d/s at which a reaches a cap C (a/(a + C): 0.5, 0.333 and 0.25 for a = 0.001 and C = 0.001, 0.002,
0.003; 0.5 for a = C = 0.002), r/H = 0 at every depth when a = 0, and the snow shares' minimum and
maximum over 75–120° (0.14, 0.23) and 120–180° (0.05, 0.09) from form §3's table.

`synth/scripts/blur_low.py` (SHA-256
`c95ad143cc70f53ab1a29dbf45f756491d724119a2cdb18d37104c9833b52c3a`) imports the prototype's
`blur_ours.py` (`367609ba…`) by path and runs its blur, classification and `silhouette.py` call
unchanged for three kernels: unblurred, a disc of R/H 0.001 (new) and a disc of R/H 0.002 as a
control. The control reproduces proto §7's published kept fractions at every frame height run (540
rows: 0.64–0.71 / 0.88–0.92; 1080 rows: 0.58–0.63 / 0.67–0.81; 1440 rows: 0.51–0.58 / 0.48–0.75), so
the 0.001 values come from the same method. It reads only our own renders and writes only
`synth/work/blur_low/`.

## 9. Our own prototype renders

Renders of our own generated geometry only; colours are placeholders and the shading is a geometry
check, so no look judgement can be made from them. Twelve are committed in
`docs/research/prototypes/art-refimg/renders/`, each with a provenance JSON (generator seed,
command, camera, binary and source hashes), regenerated from the committed source and byte-identical
to the study's renders: `roof_3m_lod0`, `roof_10m_lod0`, `wall_3m_lod0`, `wall_10m_lod0`,
`tree_T1_eye6_lod0`, `tree_T1_eye20_lod{0,1,2}`, `tree_T{0,1,2}_sil_lod0_r1080` and the zoom
`T0_r1440_edge`. The others stay in the scratch location
`/tmp/claude-0/s/285910156668/scratchpad/refimg/proto/out/` and are not committed; the committed
source regenerates them.

| File (under `proto/out/`) | What it shows |
|---|---|
| `fix/r1080/tree_T{0,1,2}_sil_lod0_r1080.png` | the three trees against the sky at 1080 rows (3.08 px per voxel): the outline comparison |
| `fix/r1440/tree_T{0,1,2}_sil_lod0_r1440.png` | the same at 1440 rows (4.10 px per voxel) |
| `tree_T{0,1,2}_eye6_lod0.png` | eye height at 6 m, looking up into the canopy |
| `tree_T{0,1,2}_eye20_lod0.png`; `tree_T{1,2}_eye20_lod{1,2}.png` | eye height at 20 m, at LOD0 and at the LOD1 and LOD2 fallbacks |
| `tree_T{0,1,2}_builder_lod0.png` | the default builder preset's scale (1.25 cm per px at the focus, 720 lines) |
| `roof_3m_lod0.png`, `roof_10m_lod0.png` | the tile roof patch at 3 m and 10 m |
| `wall_3m_lod0.png`, `wall_10m_lod0.png` | the plastered wall corner with exposed stones at 3 m and 10 m |
| `fix/zoom/T0_r1440_edge.png`, `zoom/T0_eye6_terrace.png`, `zoom/roof3_tiles.png`, `zoom/wall3_peel.png`, `zoom/T2_eye20_lod1_fork.png` | nearest-neighbour zooms: the 1-voxel staircase, terrace lines, tile striping, peel edges, a card fork at LOD1 |

## 10. Independent check and corrections

An independent agent checked this synthesis (`refimg/check-synth/report.md`, kept unchanged in
scratch, not committed; "pass with findings": 4 medium, 9 low; it re-ran seven commands
byte-identically and found no fabricated number). Each finding was re-checked against its source
before it was applied; all thirteen hold and all were applied. The pre-check note is kept in scratch
as `synth/pre_cs/note.md` (`8b62c53e…`; not committed). Changes to this note (the proposal's section
H and `owner.md` list theirs):

- **CS-1 (medium), the ceiling 0.004.** Re-checked in `colour/out/dof_cap.json` (`c00d644e…`): the
  per-variant near-field minima are 0.00439 / 0.00459 / 0.00327 / 0.00347 H, so 0.004 is above
  two of them. §3.2 "The cap": "the proposal takes 0.003 H, which is at or below every near-field
  median in every variant" → the four minima, "only 0.003 H is at or below every near-field
  median … 0.004 is above the smallest median under the two variants with the lower edge-step
  threshold (by 0.00073 and 0.00053 H)", and 0.003 as default and ceiling with 0.004 a
  calibration point. §5 gains "A ceiling of 0.004 H" as not adopted; §6's DoF limitation says
  only 0.003 holds under all four selections.
- **CS-2 (medium), the leaf-detail bound.** §3.2: "The sweep's lowest point, 0.002 H, is close to
  that bound" → the departure from form §9, form §11 item 9 and proto G6 stated, with the reason (a
  trade only the owner can judge), "every cap of 0.002 H or more is above the bound", 0.002 keeping
  0.58–0.63 of our outline rather than about 0.9, and 0.001 added to the sweep. New measured row in
  §3.2's kept-fraction table at R/H 0.001: about 1.0 at 540 rows, 0.74–0.79 / 0.96–0.99 at 1080 rows
  and 0.74–0.82 / 0.85–0.91 at 1440 rows (`synth/scripts/blur_low.py`, whose R/H 0.002 control
  reproduces proto §7's values). §5 gains "The leaf-detail bound as a hard cap" as not adopted. Not
  changed: the bound's value (0.0018).
- **CS-3 (medium), the far default.** §3.2's first bullet: "Far and mid fields are at or below about
  0.002 H, which is E1's resolution limit (not resolved)" → adds the region medians
  (0.0019–0.0022 H), "at the references' native height of about 1114 rows … 2.23 px" and "lies
  somewhere between 0 and about 0.002 H". "The far default": "i.e. no resolved blur beyond the
  focus" → "at the references' native height … the upper end of an unresolved estimate", with 1.44 /
  2.16 / 2.88 / 4.32 px at 720–2160 rows and a = 0.001 offered. The sweep: "0.002, 0.003 and
  0.004 H, plus 0.007 H" → caps 0.001 / 0.002 / 0.003 with a = 0.001 / 0.002 (a ≤ cap), none (a = 0,
  no blur at any depth), and 0.004 and 0.007 as calibration points. Thin-lens bullets gain a = 0.001
  (the near field reaches 0.003 at 0.25 s; 0.5 px exceeded beyond 1.86 s at 1080 rows,
  `dof_cap.json`); its "sharp far, soft near" → "a blurred near field and no resolved far-field
  blur", as in §5's not-adopted item. §4 principle 14 "the far field stays sharp" → "shows no
  resolved blur (at most about 0.002 …)"; §6 "the far default sits at that limit" → "is the upper
  end of an unresolved estimate". Not changed: the default 0.002 (the owner chooses at M5). ADR 0023
  revision 4 later set the default to 0.001, the lead's choice (§3.2).
- **CS-4 (medium), outline roughness against the references.** §3.4 gains proto §7's caveat
  ("only 540 rows is a like-for-like comparison"; no reference at D = 390–520 px) and states the
  540-row verdict per variant (T1 inside the band at D/64 only, T2 above at every radius); the
  1080- and 1440-row comparisons are labelled "unmatched D, for orientation only".
- **CS-5 (low)** concerns the proposal's A-46 only; this note never assigned static snow's curve.
- **CS-6 (low), the snow band.** §3.3's measured line gains 0.14–0.23 sideways and 0.05–0.09
  facing down; the band "≤ 0.15 sideways and down" → "≤ about 0.25 sideways and ≤ 0.1 facing
  down", with the reason. Not changed: form/report.md §7 (outside this step's files).
- **CS-7 (low), the leaf-cluster level.** §4 principle 1's last sentence "A middle level of leaf
  clusters carries most of the roughness at coarse radii." → "… probably carries … [INF R-OI: from
  the references' rising outline profile against our flat one; no cluster was segmented]".
- **CS-8, CS-10, CS-11, CS-12 (low)** concern the proposal's text only (AD-1, AD-12, the accent hue
  range, A-03's evidence, design choices); no change here.
- **CS-9 (low), stone against plaster.** §3.1 "(0.059 L darker, 0.026 C more chromatic)" → "quoins
  0.059 L darker and 0.026 C more chromatic; exposed stones 0.058 L darker and 0.023 C more
  chromatic"; `derived.py` key renamed and the exposed-stone keys added (`c5fac581…` →
  `6d06ae4a…`; §8).
- **CS-13 (low)** concerns owner.md and the proposal's A-15; this note's §3.1 already states both
  bounds of the 14.24 ratio, and its §3.3 lists lobes as a measured value.

**After the verification of ADR 0023 revision 4** (2026-12-16; applied with ADR 0023 revision 5).
Section 1's "Provenance, as stated" said the captures were YouTube-derived and singled out ref2's
source as not stated, but the owner stated no source for any image. It now reads "Provenance",
names YouTube only where it is seen (ref4's masked player controls, colour §2) and marks the
study brief's description of ref1 to ref3 as an assumption. No number changed.
