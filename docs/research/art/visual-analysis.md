# Tiny Glade: visual analysis of the art style (reference for the engine's default look)

> **Committed research note (ADR 0023, A24; revision 2 file).** Statements below that this note or
> its siblings are not committed, or that ADR 0023 is pending, predate the commit of 2026-12-16. A
> path `<scratch>/...` names the study scratch folder, which is not kept.

Date: 2026-12-16. Scope: the 9 screenshots on the Steam store page, plus developer posts and press
coverage for technique claims. Purpose: derive general, transferable style principles for the
engine's default look (ADR 0023, pending). This is not a spec for copying Tiny Glade.

**Originality guardrail.** Everything below describes principles: proportions, light ratios, colour
statistics, how forms are built. Tiny Glade's assets, UI, specific buildings, sheep design, logo and
exact visual identity are not to be reproduced. No screenshot, crop or overlay derived from them may
be committed to the repository. The crops and overlays made for this analysis stay in the scratchpad
(`<scratch>/art/crops/`, `.../overlays/`).

**Evidence labels used throughout**

| label | meaning |
|---|---|
| **[MEAS]** | measured by `stats.py` (section 3.0) or by the profile/crop procedure stated next to the number |
| **[OBS]** | visual observation from the screenshots (studied at full resolution and zoomed crops) |
| **[SRC-x]** | stated by a source in the source list (section 9); quotes are verbatim, except that double quotes inside a quotation are rendered as single quotes and omissions are marked "…" |
| **[INF]** | my inference. Not established by a source or a measurement. |

## 0. Reference set

Steam store page for app 2198150, downloaded 2026-12-16 (`dl-steam/page.html`). The screenshots are
1920x1080 JPEGs from `shared.fastly.steamstatic.com/store_item_assets/steam/apps/2198150/`, numbered
here in store-page order:

| id | file (prefix `ss_`) | SHA-256 (first 16) | content | UI masked |
|---|---|---|---|---|
| S1 | 83248b45… | 30c43828074ebd87 | winter: castle on a snowy rock, frozen lake, photo mode | yes (10.3 %) |
| S2 | 1a98b0d5… | 1fb611bd13792db1 | daylight forest glade, ruined chapel on a rock outcrop, sheep | yes (4.4 %) |
| S3 | 6a8c7a51… | b27fa685be1099c1 | autumn, half-timbered houses on a stone platform, build gizmo | yes (21.2 %) |
| S4 | c9086858… | 4fc6d3568c97deba | night cottage, lantern, fireflies, colour picker | yes (3.9 %) |
| S5 | ed5a338f… | 53400c3b96b2cdb5 | night town on a canal, strong tilt-shift | none |
| S6 | 533b0699… | 1d8a971814d32770 | dusk, castle on rock pillars over a lake, pink-violet sky | none |
| S7 | 6dd1a3c5… | c5cb019334fe2020 | photo-mode filter gallery: 8 graded thumbnails of one scene | analysed per thumbnail |
| S8 | ed8d49e1… | 68864e9c8d9ec4f1 | daylight town seen from above, tilt-shift, chimney smoke, photo mode | yes (5.5 %) |
| S9 | 2ec8d6fd… | 84d4c9dad73fd270 | night street at eye level, moonlit blue, lanterns | none |

Caveats that limit every number below:

- **Curated JPEGs.** These are marketing captures with unknown JPEG quality and possible 4:2:0
  chroma subsampling. Fine-scale chroma is softened.
- **Grading unknown.** S1 and S8 are in photo mode, and a photo filter or brightness, contrast or
  saturation setting may be applied. Store screenshots may also be graded outside the game. [INF]
- **2024 build.** S3 and S4 show "v1.7.9". The developers posted Demo Patch 1.7.10 on 2024-09-11
  [SRC-N1710], so at least those two were captured around September 2024. That predates several
  rendering changes the developers describe later: more than 32 lights (Dec 2024), bloom (Jul 2025),
  froxel fog and new shadow maps (Sep 2026) [SRC-N111, SRC-N114, SRC-N116]. The reference look is
  therefore the 2024 look. [INF from the version string and post dates]

## 1. Composition and camera

**Diorama framing [OBS].**

- Every build shot (S1, S2, S3, S5, S8) looks down at the subject from a high oblique angle,
  roughly 30–55° below the horizon [INF, estimated by eye].
- The subject sits on a raised natural plinth (a rock outcrop in S1, S2 and S6, a stone platform
  in S3) inside a bounded plot (the "glade") framed by tree canopies.
- The store text calls the game "a small diorama builder" in which you "turn forgotten meadows into
  lovable dioramas" [SRC-STEAM].
- The plinth plus surrounding frame reads as a model on a table. The trees at the frame edges act
  as dark or blurred vignette shapes (S1, S2, S3). [INF]

**Tilt-shift depth of field [MEAS + OBS].** `stats.py` measures a sharpness profile: mean
high-pass energy in 10 horizontal bands, normalised to the sharpest band.

| shot | top → bottom (1.00 = sharpest band) | reading |
|---|---|---|
| S5 | 0.30 0.52 0.81 **1.00** 0.99 0.67 0.39 0.24 0.19 0.16 | strong miniature blur: sharp band in the upper middle, falloff to 16–30 % |
| S1 | 0.18 0.35 0.52 0.70 0.73 **1.00** 0.81 0.58 0.26 0.29 | sharp middle, blurred foreground and background trees (bokeh) |
| S8 | 0.27 0.46 0.77 0.90 0.99 0.95 **1.00** 0.76 0.46 0.24 | sharp middle third. The focus is the viewfinder target (the cathedral). |
| S6 | 0.11 0.13 0.32 0.54 0.90 **1.00** 0.80 0.53 0.45 0.40 | the top is smooth sky, so it is not DOF evidence. Foreground trees are soft. |
| S2, S3 | 0.5–1.0 throughout | build-mode shots: mild DOF only |

- The blur grows with distance from a focal plane through the subject, which is the classic
  "miniature faking" cue.
- Wikipedia summarises it: blur "simulates the shallow depth of field normally encountered in
  close-up photography, making the scene seem much smaller than it actually is" [SRC-WIKI-MF].
- Held et al. (2010) show experimentally that blur changes perceived distance and size
  [SRC-HELD2010, cited via SRC-WIKI-MF].
- The game has an adjustable DOF focus. The photo mode shows a focus viewfinder (S8), and patch
  notes mention "Fix camera viewfinder/focus rectangle glitches" and "Fix blackness from Depth of
  Field on olde GeForce RTX drivers" [SRC-N1710, SRC-N116BETA].

**Scale of view [INF, door-based estimate].**

- In S8 the cathedral door is about 65 px tall at the focus plane. Assuming a door of about 2.2 m
  gives about 3.3 cm per pixel, so the frame spans roughly 60 m at the focus plane.
- A real camera framing about 60 m would have almost everything in focus. The strong blur is
  therefore a deliberate miniature cue, not optics.

**Field of view [INF].**

- In S8, vertical building edges at the far left and far right lean by only a few degrees (checked
  on edge crops against vertical guides). Verticals converge weakly toward the nadir, so the lens
  is moderately long and the FOV fairly narrow.
- No numeric FOV is claimed because no horizon is visible to solve for focal length.
- The narrow FOV flattens perspective, like an architectural model photo.

**Camera height variety.** Most shots are top-down-oblique. S4 and S9 are eye-level shots near the
ground. The game has a first-person mode reached via photo settings [SRC-80LV-FPV, SRC-NFPV]. S9 is
consistent with it [INF]. Eye-level shots also use strong foreground DOF (the right-hand building
in S9, the fence in S4) [OBS].

**Composition rules visible [OBS]:**

- one hero structure, centred or on a third
- foreground framing elements (trees, bushes, a fence), out of focus
- the background is either dark (night) or high-key haze (S2) or sky (S6)
- no horizon in most build shots, so the world is a bounded tabletop

## 2. Light

### 2.1 Sun softness (penumbra) [MEAS]

`stats.py` (`SHADOW_EDGES`) measures 10–90 % transition widths of linear luminance across
hand-picked cast-shadow edges:

| shot | caster | edge width (px) | lit:shadow luminance at the edge |
|---|---|---|---|
| S3 | timber post, about 38 px wide on screen, shadow band about 20 px wide on paving | 5, 5, 5, 5, 6, **10** (widest at the point farthest from the post base) | 2.6–3.1 : 1 |
| S8 | building shadow on the town square (occluder out of frame) | 14, 19, 20, 23 | 2.2–2.7 : 1 |

What this shows:

- **Penumbra relative to the caster.** For the post, the penumbra is about 13–26 % of the caster's
  on-screen width, and it widens with distance from the contact point.
- **Contact-hardening shadows.** The widening with distance means shadows are sharp where an object
  meets the ground and softer farther away, as an area light produces.
- **Several-times softer than a physical sun [INF].** A physical sun (0.53° wide) gives a penumbra
  of about 0.9 cm per metre of occluder distance. For S3, with the post estimated at 30–40 cm,
  5–10 px is roughly 6–13 cm at 0.5–1.5 m from the post. That is several times the physical value.
  Large uncertainty: DOF, temporal anti-aliasing and JPEG all add blur.
- **Shadow maps, in the developers' words.** They say their "shadow maps now adapt rather precisely
  to what the camera is seeing … we've switched to Sample Distribution Shadow Maps + receiver-mask-
  based culling" [SRC-N116]. That post postdates the screenshots.

### 2.2 Shadow depth and fill (sky light, bounce, colour bleeding) [MEAS]

Same-material patch pairs (`PATCHES` in `stats.py`; sRGB-decoded linear luminance Y):

| shot | pair | Y lit / Y shade | hue lit → shade (OKLCh °) | chroma lit → shade |
|---|---|---|---|---|
| S2 | stone wall | 0.509 / 0.111 = **4.6** | 96 → 110 | 0.062 → 0.031 |
| S2 | meadow grass | 0.119 / 0.047 = **2.6** | 135 → 166 | 0.063 → 0.035 |
| S8 | paving | 0.596 / 0.193 = **3.1** | 90 → 105 | 0.065 → 0.015 |
| S3 | paving under the house overhang | 0.173 / 0.131 = **1.3** | 62 → 51 | 0.060 → 0.051 |
| S1 | ochre plaster | 0.195 / 0.135 = **1.4** | 63 → 95 | 0.075 → 0.041 |

How to read these:

- **Shadows are never crushed.** On screen (display-referred), shade keeps about 22–76 % of the
  sunlit luminance.
- **Day shadows are not stylised blue.** They lose about half their chroma and drift toward the
  local ambient colour. In the green glade (S2) that is green-teal; in the town (S8) it is a faint
  green-neutral. Under the warm autumn house (S3) the shade stays warm (hue 51, b = +0.040). This is
  bounce light carrying the colour of nearby surfaces (colour bleeding). [MEAS + INF]
- **The only cool day shadows are in winter.** S1's darkest tercile averages hue 241° (blue) against
  lit hue 64°. That shadow colour comes from the ice and snow, which reflect the sky. [MEAS + INF]
- **The developers confirm ray-traced indirect light.** "We use ray tracing for indirect light, but
  it's not the fancy RTX-like ray tracing … ours is very potato so that it can run on old machines.
  It uses heavily-simplified geometry … roofs are now welcome in our Bounding Volume Hierarchy"
  [SRC-N116]. The 1.14 notes fix GI colour: "Make 'white wall' albedo actually white in global
  illumination (it was greenish)" and "Fix colors of trees & terrain in global illumination"
  [SRC-N114].
- **Ambient occlusion is visible but moderate [OBS].** Mortar joints, paving grooves and
  undersides of overhangs and eaves are darker, giving pieces a crisp "inked" separation (S3
  paving, S2 bricks). Open shade under the S3 house still reads clearly.

### 2.3 Time-of-day variety [OBS + MEAS]

**Midday or high sun (S2, S8).**

- Neutral-to-warm key light. Lit tercile b = +0.052 to +0.054 (yellowish).
- Shadows near neutral.

**Low autumn sun or golden hour (S3).**

- Warm everywhere: 89 % of chromatic pixels sit at hue 30–90°.
- Lit b = +0.077. The shade stays warm.

**Winter (S1).**

- Warm lit castle against cool ice, snow and shade.
- The hue histogram is bimodal: 37 % at 30–120° and 60 % at 210–300°.

**Dusk (S6).**

- The whole frame is pushed into magenta-violet: 83 % of chromatic pixels sit at 300–360°.
- The sky grades from violet at the top (hue 303°) to pink at the horizon (hue 340°), with pink
  cumulus.
- Warm light remains only on sun-facing roofs and tree tops. A few stars are already visible.

**Night (S4, S5, S9). This is "day-for-night", not physically dark.**

- Median luma 36–47 of 255.
- The ambient is a saturated single hue: blue-violet in S5/S9 (95–99 % of chromatic pixels at
  240–300°, median chroma 0.12–0.15) and teal in S4 (hue 180–270°).
- Small warm accents from lanterns, windows and fireflies take only a few percent of pixels:
  hue 90–120° is 4 % in S9.
- Lamp-lit versus moonlit patches: S9 stone, hue 36° (C 0.024) vs 264° (C 0.134), Y ratio 2.9.
  S4 plaster, hue 100° vs 216°, Y ratio 10.4.
- Stars appear in S9 and S6, and fireflies and floating light motes in S4 and S5. [OBS]
- The Steam text promises "fireflies light up the night" [SRC-STEAM].

**Controls in the game.**

- Time of day has circular sliders for "sun angles" [SRC-N1611]. S1 shows sun and compass dials.
- Window light colour is user-selectable [SRC-N183].
- Since v1.11, up to 32,768 lights (was 32), and "Lantern light colors now have equal luminous
  power" [SRC-N111].

### 2.4 Fog and aerial perspective [MEAS + OBS]

- In S6 the distant hill (L 0.616, C 0.096, hue 355°) has almost the chroma and hue of the sky near
  the horizon (L 0.740, C 0.120, hue 340°). The OKLab distance in the a/b plane is only 0.037.
  Distance takes on the sky colour and keeps a lower lightness. [MEAS]
- S2's background trees dissolve into a bright, warm haze, and the upper right is washed toward
  cream. S5's distant buildings go hazy blue. [OBS]
- The developers' current fog uses froxels: "the 'time of day' menu now has controls for fog. You
  can change its density, height, and how much it clings to the ground … we've now switched to the
  'froxels' method, which also allowed us to cheaply integrate local lights, so lanterns illuminate
  the fog now" [SRC-N116]. This postdates the screenshots.

### 2.5 Bloom, exposure, tone mapping, highlight roll-off [MEAS + OBS]

| shot | luma p1 | p50 | p95 | p99 | pixels with min(R,G,B) ≥ 250 |
|---|---|---|---|---|---|
| S1 (snow) | 26 | 125 | 226 | 232 | 0.00 % |
| S2 | 35 | 87 | 199 | 218 | 0.00 % |
| S3 | 43 | 74 | 188 | 203 | 0.00 % |
| S8 | 32 | 104 | 191 | 208 | 0.00 % |
| S6 | 38 | 90 | 174 | 188 | 0.00 % |
| S4 / S5 / S9 (night) | 17 / 22 / 3 | 39 / 47 / 36 | 99 / 106 / 98 | 154 / 140 / 130 | 0.00 % |

**No clipped whites anywhere [MEAS].**

- Not even snow (S1) or sun-hit leaves (S2) clip. The 99th percentile stays at 188–232.
- Bright foliage desaturates toward cream instead of clipping. The sunlit canopy in S2 goes
  pale yellow-white with round leaf shapes. [OBS]
- Highlights roll off on a soft shoulder [INF]. We cannot separate the tone curve from grading
  or JPEG.

**Lifted blacks.**

- Day shots: luma p1 = 26–43 and OKLab L p5 ≥ 0.27. Nothing reaches black. [MEAS]
- Only the eye-level night shot S9 has true darks (p1 = 3).

**Bloom.**

- Halos around lanterns, fireflies and windows are visible in S4, S5 and S9. [OBS]
- S5's blurred foreground lanterns become round bokeh discs. [OBS]
- The 1.14 notes add "subtle glare ('bloom') around bright objects" (July 2025) [SRC-N114].
- The 2024 halos may come from fog in-scattering or DOF instead. [INF]

**Exposure and softness.**

- Auto-exposure exists: 1.14 "Speed up brightness adaptation, and fix flicker therein"
  [SRC-N114].
- The developers state: "Tiny Glade's visual presentation is intentionally soft". Sharpening
  (contrast-adaptive) is optional and off by default [SRC-N1717].
- Local contrast is low relative to global contrast (section 3.5). [MEAS]

### 2.6 Grading [MEAS + SRC]

S7 shows eight photo-mode filters applied to one scene (thumbnails measured separately):

| thumb (row-major) | L p50 | C p50 | C p90 | mean a | mean b |
|---|---|---|---|---|---|
| 0 | 0.583 | 0.041 | 0.109 | −0.018 | −0.009 |
| 1 | 0.631 | 0.039 | 0.068 | −0.021 | −0.005 |
| 2 (warm, lifted) | 0.689 | 0.044 | 0.083 | +0.008 | **+0.042** |
| 3 (teal) | 0.513 | 0.052 | 0.116 | **−0.051** | −0.003 |
| 4 | 0.619 | 0.044 | 0.074 | −0.021 | +0.002 |
| 5 | 0.553 | 0.039 | 0.124 | −0.032 | −0.008 |
| 6 (cold) | 0.580 | 0.039 | 0.086 | −0.036 | **−0.025** |
| 7 (framed) | 0.571 | 0.040 | 0.099 | −0.009 | −0.013 |

- The filters shift the colour cast by about ±0.04 in OKLab a/b and median lightness by ±0.09,
  while median chroma stays at 0.039–0.052. The grades are mood washes, not saturation boosts.
  [MEAS]
- Which thumbnail is the ungraded default cannot be told from the image. The 2025 notes say the
  first filter "with a bookmark icon" resets to default [SRC-N114]. In S7 the framed one is
  thumbnail 7. [INF]
- The developers on these filters [SRC-N10D]:
  - Camera filters "can drastically alter the tone, and turn a cutesy house into a sinister manor".
  - Two "artistic effects": "painterly", which "overlays brush strokes", and "sculpture", which
    "turns everything white, leaving only the interplay of geometric details and light".
- Filters plus brightness, contrast and saturation sliders apply in build mode since 1.14
  [SRC-N114]. The S1 photo-mode panel has three sliders whose icons are consistent with
  saturation, contrast and brightness [OBS].
- **Transferable:** grading is per-scene data (a LUT or curves plus three sliders), separate from
  lighting. This is exactly what the owner's "style must be data" rule needs.

## 3. Colour statistics

### 3.0 Method and reproduction

Script: `docs/research/prototypes/art-stats/stats.py`.

- SHA-256 `c0b5f6a5c98259c29e8af93f98d22cee43c7bfb2dfcaf1e1619bd7d00e3d32fe`.
- Output `stats.json` SHA-256 `d1048088444e46baac04733a16502d77eeb842a128a5801243ddc415be1a1225`.
- Tables: `stats_tables.md`.
- Two runs from different working directories produced byte-identical JSON and tables.
- Environment: Python 3.13.18, Pillow 13.0.0, numpy 2.5.5 in a venv created 2026-12-16. Machine:
  the cloud container described in AGENTS.md §3.

```
<scratch>/art/venv/bin/python -I \
  docs/research/prototypes/art-stats/stats.py \
  <scratch>/dl-steam/shots \
  docs/research/prototypes/art-stats/stats.json [--overlay OUTDIR]
```

- **Colour space:** OKLab/OKLCh (Ottosson 2020) [SRC-OKLAB].
- **Built-in self-tests:**
  - sRGB red must map to oklab(0.62796, 0.22486, 0.12585) and white to (1, 0, 0).
  - Checked separately: the box-blur σ matches theory (2.449 / 16.492 px).
  - Checked separately: synthetic uniform patches reproduce their known L, C, hue, luma and HSV S.
  - Checked separately: k-means centroids convert back to the exact input sRGB hex.
- **Luma Y′** uses Rec.709 weights on encoded 8-bit values, which is what an image editor's
  histogram shows.
- **Lit/shadow terciles:** "lit" is L ≥ the image's p70 and "shadow" is L ≤ p30. This split is a
  proxy that confounds dark albedo with shadow, so the patch pairs in section 2.2 complement it.

**UI masks** (pixel boxes [x0, y0, x1, y1), padded a few px; verified on overlays):

| shot | masked boxes |
|---|---|
| S1 | sliders [860,745,1150,953]; toolbar [492,955,1352,1040]; dials [1530,330,1716,746]; lock icon [1462,402,1514,460] |
| S2 | toolbar [552,985,1368,1066]; rotate arrows [895,5,1020,55]; gear [1808,8,1886,86]; heart and hand cursor [1008,445,1126,556] |
| S3 | toolbar, rotate arrows; top-right icons and version text [1750,10,1888,125]; build gizmo [900,0,1472,612]; gizmo guide line [1122,600,1152,845] |
| S4 | top-right icons and version text; colour wheel and selection frame [578,388,842,632] |
| S8 | toolbar [492,955,1352,1062]; sub-toolbar [500,893,742,956]; 4 viewfinder corners (44x44 px each) |
| S5, S6, S9 | none |
| S7 | everything except the 8 thumbnails (each inset 8 px) |

Effect of the masks: S3's mask removes most of the gizmo-covered house, so S3's statistics describe
the surroundings and platform more than that building.

### 3.1 Luminance (Y′ 0–255; OKLab L 0–1) [MEAS]

| shot | p1 | p5 | p25 | p50 | p75 | p95 | p99 | L p5 | L p50 | L p95 |
|---|---|---|---|---|---|---|---|---|---|---|
| S1 | 26 | 38 | 85 | 125 | 185 | 226 | 232 | 0.273 | 0.594 | 0.913 |
| S2 | 35 | 46 | 66 | 87 | 131 | 199 | 218 | 0.301 | 0.458 | 0.828 |
| S3 | 43 | 46 | 59 | 74 | 101 | 188 | 203 | 0.308 | 0.418 | 0.806 |
| S4 | 17 | 21 | 30 | 39 | 53 | 99 | 154 | 0.204 | 0.287 | 0.510 |
| S5 | 22 | 24 | 32 | 47 | 67 | 106 | 140 | 0.263 | 0.351 | 0.552 |
| S6 | 38 | 43 | 56 | 90 | 136 | 174 | 188 | 0.321 | 0.498 | 0.773 |
| S8 | 32 | 47 | 74 | 104 | 148 | 191 | 208 | 0.305 | 0.520 | 0.805 |
| S9 | 3 | 4 | 16 | 36 | 53 | 98 | 130 | 0.145 | 0.295 | 0.516 |

Reading:

- Day scenes are mid-key (median luma 74–125).
- Blacks are lifted (p1 ≥ 26).
- No pixel is clipped white or black. Black clipping is 0.02 % in S9 and 0 elsewhere.

### 3.2 Saturation [MEAS]

| shot | HSV S p10 | p50 | p90 | p99 | OKLCh C p10 | p50 | p90 | p99 | chromatic share (C ≥ 0.03) |
|---|---|---|---|---|---|---|---|---|---|
| S1 | 0.04 | 0.16 | 0.55 | 0.88 | 0.007 | 0.022 | 0.060 | 0.096 | 38 % |
| S2 | 0.16 | 0.32 | 0.47 | 0.60 | 0.021 | 0.049 | 0.084 | 0.129 | 78 % |
| S3 | 0.21 | 0.43 | 0.62 | 0.73 | 0.018 | 0.049 | 0.099 | 0.127 | 70 % |
| S4 | 0.71 | 0.98 | 1.00 | 1.00 | 0.041 | 0.054 | 0.075 | 0.109 | 100 % |
| S5 | 0.64 | 0.83 | 0.98 | 1.00 | 0.134 | 0.151 | 0.175 | 0.198 | 100 % |
| S6 | 0.34 | 0.46 | 0.60 | 0.66 | 0.080 | 0.094 | 0.132 | 0.138 | 100 % |
| S8 | 0.08 | 0.25 | 0.42 | 0.57 | 0.009 | 0.033 | 0.067 | 0.089 | 55 % |
| S9 | 0.52 | 0.93 | 1.00 | 1.00 | 0.066 | 0.116 | 0.191 | 0.198 | 97 % |

Reading:

- For scale, the sRGB primaries reach chroma 0.258 (red), 0.295 (green) and 0.313 (blue) (computed
  with the same code).
- **Day scenes are muted.** Median chroma is 0.022–0.049, and even p99 (≤ 0.13) is under half the
  sRGB gamut's reach.
- **Night is the exception.** It is a saturated single-hue wash (S5 median chroma 0.151).
- **HSV S misleads in dark scenes.** S4's median HSV S of 0.98 comes from near-black teal pixels
  with R ≈ 0; its OKLCh chroma is only 0.054. Use OKLCh for engine targets.

### 3.3 Hue distribution (share of chromatic pixels per 30° OKLCh bin, %) [MEAS]

For orientation, sRGB primaries in OKLCh hue: red 29°, yellow 110°, green 142°, cyan 195°,
blue 264°, magenta 328°.

| shot | 0 | 30 | 60 | 90 | 120 | 150 | 180 | 210 | 240 | 270 | 300 | 330 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| S1 | 1 | 7 | 22 | 8 | 0 | 0 | 1 | 14 | 34 | 12 | 1 | 0 |
| S2 | 0 | 1 | 3 | 22 | 43 | 22 | 3 | 2 | 1 | 2 | 1 | 0 |
| S3 | 7 | 51 | 38 | 3 | 1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| S4 | 0 | 0 | 0 | 1 | 1 | 1 | 27 | 57 | 13 | 0 | 0 | 0 |
| S5 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 80 | 19 | 1 | 0 |
| S6 | 10 | 4 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 2 | 33 | 50 |
| S8 | 0 | 3 | 43 | 25 | 12 | 1 | 3 | 5 | 6 | 1 | 0 | 0 |
| S9 | 0 | 0 | 0 | 4 | 0 | 0 | 0 | 0 | 88 | 7 | 1 | 0 |

**Each frame has one dominant hue family covering 80–99 % of chromatic pixels.** Small saturated
accents carry the rest [OBS]:

- lupin purples and red or blue petals (S2)
- teal and blue roofs and banners (S8, S1)
- warm windows at night

The exception is winter, which is a deliberate warm/cool pair.

### 3.4 Warm/cool balance, lit vs shadow (terciles, mean OKLab) [MEAS]

| shot | lit L | lit a | lit b | lit hue | shadow L | shadow a | shadow b | shadow hue | b(lit) − b(shadow) |
|---|---|---|---|---|---|---|---|---|---|
| S1 | 0.853 | +0.007 | +0.014 | 64 | 0.368 | −0.011 | −0.021 | 241 | +0.035 |
| S2 | 0.721 | −0.028 | +0.054 | 118 | 0.341 | −0.027 | +0.011 | 158 | +0.043 |
| S3 | 0.652 | +0.030 | +0.077 | 69 | 0.335 | +0.022 | +0.013 | 30 | +0.065 |
| S8 | 0.734 | −0.007 | +0.052 | 98 | 0.360 | −0.002 | +0.003 | 122 | +0.049 |
| S6 | 0.714 | +0.088 | −0.042 | 334 | 0.344 | +0.079 | −0.031 | 338 | −0.011 |
| S4 | 0.428 | −0.050 | −0.037 | 216 | 0.226 | −0.029 | −0.032 | 228 | −0.005 |
| S5 | 0.487 | −0.001 | −0.153 | 270 | 0.279 | −0.011 | −0.142 | 266 | −0.012 |
| S9 | 0.443 | −0.011 | −0.115 | 264 | 0.176 | −0.010 | −0.097 | 264 | −0.018 |

**Daytime rule.** The lit areas are 0.035–0.065 more yellow (OKLab b) than the shadows. The warm key
light is consistent. The shadow cast follows the scene's ambient colour:

- green in the glade
- neutral in the town
- warm in autumn
- blue only in winter

**Dusk and night rule.** Lit and shadow areas share one hue, so the grade dominates. Warmth comes
only from small emissive accents.

### 3.5 Local contrast (×100 OKLab L) [MEAS]

| shot | fine (σ ≈ 2.4 px) | mid (σ 2.4 → 16.5 px) | global std | fine / global |
|---|---|---|---|---|
| S1 | 2.47 | 6.16 | 20.08 | 0.12 |
| S2 | 2.97 | 5.77 | 16.38 | 0.18 |
| S3 | 2.83 | 5.04 | 14.61 | 0.19 |
| S8 | 3.81 | 7.34 | 15.65 | 0.24 |
| S6 | 1.94 | 3.26 | 15.73 | 0.12 |
| S4 | 1.83 | 3.93 | 9.90 | 0.18 |
| S5 | 1.96 | 4.07 | 9.33 | 0.21 |
| S9 | 1.63 | 4.11 | 11.60 | 0.14 |

- Fine-scale contrast is small, and mid-scale (form-level) contrast is 1.7–2.5× larger.
- Most contrast lives at the scale of whole pieces (stones, tiles, canopies), not in surface
  texture. That is the "intentionally soft" presentation [SRC-N1717].
- These numbers are only meaningful relative to each other. The intended use is to run the same
  script on engine renders and compare.

### 3.6 Dominant colours (deterministic k-means, k = 6, OKLab) [MEAS]

Listed as hex, share, and L/C/hue.

**S1:** #686a6f 22 % (0.52/0.008/265), #e1d8d2 20 %, #3b4b57 17 %, #938b8d 17 %, #bcb2a7 15 %,
#1e2931 10 %. Near-neutral greys and creams with a blue-grey shade family. The saturated ochre
castle is under 10 % of the frame, so no cluster of its own.

**S2:** #364a3c 25 %, #4c5f4d 23 %, #24342d 15 %, #6a7c5e 14 %, #98a474 12 %,
#c8ca9b 11 % (0.82/0.062/109). Greens from shade teal to sunlit olive to cream highlight.

**S3:** #523c34, #674937, #3e2f2e, #825f41, #e1b676, #b9824e. A single brown-amber ramp.

**S8:** #474946, #60625a, #a59d7a, #807c6c, #c7c095, #2e2f2e. Warm stone beige to neutral grey.

**S5:** five blues (hue 266–269°, chroma 0.14–0.17) plus a lavender highlight.

**S6:** plum, mauve, lavender sky, pink sky, coral, rose.

**S9:** deep blues (hue 265°) plus a 3 % olive-amber lamp-light cluster.

Takeaway [INF]: the palette works as a **lightness ramp inside one hue family** per scene, with
creamy desaturated highlights and coloured (never black) darks.

## 4. Form language

### 4.1 Element scale

Estimates are labelled [INF]. Each one gives how it was estimated, measured from full-resolution
crops in pixels. Typical real-world sizes are assumptions: door height 2.0–2.2 m and a stylised
sheep about 1.0–1.2 m long. Tiny Glade's proportions are stylised, so treat these as ratios first
and centimetres second.

| element | measurement | ratio | estimated size |
|---|---|---|---|
| wall stone course | S9 (eye level): arched double door about 190 px tall, about 105 px wide; wall courses beside it 25–35 px apart | about 6–7 courses per door height | **≈ 25–40 cm** course height |
| wall stone course (cross-check) | S3: door arch to sill about 135 px vs courses about 25 px | about 5.4 courses per door | ≈ 37–41 cm |
| stone block length | S9 40–70 px; S2 about 33 px next to a sheep 75 px long and 68 px tall | sheep ≈ 2.3 blocks long, ≈ 3 courses tall | **≈ 40–80 cm** long |
| stair riser | S9 at the door, 25–30 px | — | **≈ 25–35 cm** (real stairs 15–20 cm: chunky) |
| door plank | S9: about 10 planks across the double door | — | ≈ 12 cm wide |
| roof tile | S3 cottage, about 15–20 px along the eave vs the house door width of about 40 px | ≈ 0.4–0.5 door widths | **≈ 35–50 cm** wide (assumed real widths: plain clay tiles about 17 cm, slates about 20–30 cm, so about 1.5–2.5× oversized) |
| half-timber beam | S3, 8–12 px vs the 40 px door | — | ≈ 20–30 cm |
| paving stone | S3, irregular polygons 30–60 px | — | ≈ 40–80 cm |
| lantern | S9, about 35 px vs the 190 px door | — | ≈ 35–40 cm tall |

Edge rounding (bevel): highlight bands about 1–2 px on about 33 px blocks (S2), and 3–5 px on
40–60 px blocks (S9). The bevel radius is about 5–8 % of block size, **≈ 2–4 cm** [INF].

On-screen granularity [MEAS from crops]:

- At the default build camera (S2, S3), a stone block is about 20–40 px wide at 1080p and a roof
  tile about 15–20 px.
- In the far aerial view (S8) bricks are still about 8–15 px.
- Joints and grooves are 1–3 px dark lines.

Principle [INF]: every construction element stays individually readable (at least about 8 px) at
the intended camera distance, and the element count per building stays in the tens per dimension:

- about 6–7 stone courses per storey
- about 15–20 tiles along a cottage eave
- about 10 planks per door

### 4.2 Irregularity [OBS]

- **Within an element.** Block lengths vary by roughly 2:1 within a course, and course heights vary
  slightly. Blocks are jittered by a few degrees and protrude or recede by a few centimetres
  [INF size].
- **Per-block colour.** Each block gets its own colour offset (section 5).
- **Joints.** Corner quoins and arch voussoirs are larger, distinct pieces.
- **Wall tops.** Ruins (S2) have ragged, stepped tops. Merlons are individual chunky cubes with
  rounded edges (S1, S3).
- **Large-scale lines stay calm.** Eaves, ridges, wall bases and tower cylinders are straight or
  smoothly curved. The irregularity is local, so the whole still reads as orderly and cared-for.
  This is not "wonky cartoon". [INF]
- **Gridless, curved walls.** Walls follow freehand curves (S2's curved ruin walls) and the stones
  follow the curvature. The Steam text: "gridless building chemistry … watch the game carefully
  assemble every brick, pebble and plank" [SRC-STEAM].
- **Wear is generated.** Windows "add some irregular damage to the plaster", using "a single float
  vertex attribute to encode signed distance to windows" [SRC-80LV-WIN]. Later patches add "subtle
  edge damage" to roof tiles and a "plaster peel" intensity parameter [SRC-N114].

### 4.3 Silhouettes [OBS]

The vocabulary is chunky and rounded:

- conical tower roofs with flared tile edges
- crenellations
- steep gables and dormers
- chimneys with a smoke ribbon
- round "cloud" tree canopies
- rocks as large faceted masses

Thin spiky silhouettes are rare: bare night trees in S4, flag poles and spires.

Detail is exaggerated in scale (steps, tiles, merlons), which makes the forms toy-like.

### 4.4 How surfaces avoid looking flat or blocky [OBS + SRC]

**Construction is real geometry, not texture.** The wooden-walls dev diary [SRC-NWOOD]:

> Our initial prototype was simply a texture, but we weren't happy with how it looked. A big part of
> Tiny Glade's charm is how touchable everything looks. Thus, in the end, each wooden plank is its
> own little piece, arranged individually by the game just like the bricks.

**Rounded edges give every piece a specular or sky-lit rim.** This separates pieces even without
outlines.

**Contact darkening in joints** works as soft "inking".

**Faceted rocks.** Rocks are low-polygon faceted forms with smooth shading gradients per facet, so
large surfaces still show planes of light (S1, S2, S6).

**Cobblestone and floor relief uses parallax mapping.** The 2025 dev diary: "I started toying with
parallax mapping … why shouldn't we make cobblestone with it" [SRC-NCOBBLE]. The 1.14 notes:
"Add parallax mapping to floors" [SRC-N114]. The flagstone pattern in the 2024 screenshots (S3) has
visible stone relief and grooves [OBS].

**Distant brick level of detail is an SDF.** "the distant brick LoD is now an SDF because we always
need more raymarching in the game" [SRC-N116].

## 5. Materials [OBS unless marked]

**Per-element colour variation.**

- Every stone, tile and plank has its own small hue and lightness offset around the material's base
  colour.
- S8 roof tiles mix teal, moss-green and blue-grey within one roof.
- S2 stones vary across grey-beige, yellow-beige and greenish beige.
- S3 tiles mix red-brown and moss-green.
- In S2 the offsets look like about ±0.03–0.06 in OKLab L and ±10–20° in hue [INF from zoomed
  crops; not measured per element].
- The variation is at the element scale, not noise inside elements, so surfaces read as clean.

**Roughness.**

- Nearly everything is matte or diffuse: stone, plaster, wood, tiles and foliage.
- Specular shows only as soft sheen on edge bevels and on water and ice.
- No glossy plastic look.
- The developers mention "indirect lighting's rough specular reflections" [SRC-N114], so rough
  specular exists but is subtle.

**Layering.**

- Moss-green tints on roofs (S3, S8).
- Ivy and climbing roses on walls (S2, S4). Ivy is advertised: "Ivy envelops your buildings"
  [SRC-STEAM].
- Plaster peeling to reveal stone (S1 gable, S4 cottage wall).
- Snow caps on every upward-facing surface: roofs, merlons, rock tops and tree crowns (S1).
- Fallen autumn leaves scattered on water and ground (S3).
- The developers' wear features are parametric: plaster peel intensity, roof-tile edge damage, and
  window damage driven by a signed distance [SRC-N114, SRC-80LV-WIN].

**No photographic textures [OBS].**

- Surfaces show flat-to-gradient colour with painterly per-element variation. No photo-sourced
  micro-detail, dirt maps or high-frequency noise.
- The game does use some textures: patch notes mention "wood textures", "floor textures" and BC7
  compression [SRC-N114, SRC-N116]. So "no photo textures" describes the look, not a claim that
  the game uses no textures at all.

**Emissive materials.**

- Window glass glows warm amber at night (colour user-selectable [SRC-N183]).
- Lantern cores are bright and soft. Fireflies are emissive points with halos.

## 6. Vegetation, water, snow, ice, rocks, smoke, particles [OBS unless marked]

**Trees.**

- Rounded "cloud" canopies built from many leaf-shaped cards.
- Two-tone shading: the sun side washes to cream-yellow with soft round leaf blobs; the shade side
  is darker green-teal with crisp leaf silhouettes.
- Trunks are smooth and twisted. Night and winter trees are bare and pale (S4) or snow-frosted (S1).
- Autumn canopies (S3) are orange with feathery leaves.

**Grass and flowers.**

- Dense, fairly long blades with soft tips.
- Flowers:
  - lupin-like spikes made of small chunky petals, almost voxel-looking (S2)
  - white rose clusters
  - flat polygonal petals scattered on the ground like confetti (S2)
- Since 1.16 there is a new grass and plant system, "loosely inspired by 'Nanite Foliage'", that
  "looks fluffier in the distance" [SRC-N116].

**Water.**

- Dark, calm and slightly glossy, with soft blurred reflections of the sky and lit buildings
  (S6, S5).
- Lily pads (S4, S5), floating leaves (S3), and ducks with small ripple rings (S6, S3).
- "it slightly changes its appearance based on the glade you choose - and even turns into ice in
  Winter" [SRC-N10D].

**Ice (S1).**

- Translucent dark teal sheet with bright, soft-edged, branching white cracks like a lightning
  network.
- Snow drifts at the shore.

**Snow (S1).**

- A thick, soft white layer on all upward-facing surfaces, with rounded edges.
- Frost-white tree crowns.
- Snow amount is a user control in winter glades [SRC-N116].

**Rocks and cliffs.**

- Large faceted, crystalline-looking masses: flat planes with soft per-facet gradients.
- Mossy greenish grey (S2), dark grey-green with snow tops (S1), tall violet-lit pillars (S6).

**Smoke.**

- Each chimney emits a single thin, wavy, opaque white ribbon or tube that rises vertically
  (S8, S6, S3).
- A stylised "noodle" smoke, not a volumetric plume.

**Particles and life.**

- fireflies and glowing motes (S4, S5)
- birds: flocks in S6, doves in S3
- ducks
- stars in the sky
- floating petals or leaves

The Steam page: "sheep waddle through your paths, and fireflies light up the night" [SRC-STEAM].

**Clouds (S6, S7).**

- Big rounded cumulus with sphere-cluster silhouettes and soft shading.
- Pink and lavender at dusk, white with soft grey bases in day (S7).

## 7. What makes it read "cozy": 10 transferable principles, ranked

Ranking is my judgement [INF], based on the measurements and observations above. "Cozy" is the
developers' stated intent. They cite Townscaper, Unpacking and A Little to the Left and "the fuzzy
warmth after watching a Ghibli movie" [SRC-80LV-INT].

1. **Miniature framing.**
   - A bounded plot on a natural plinth, seen from above at an oblique angle.
   - Shallow depth of field that falls off above and below a focal band (sharpness to 16–30 % at
     the frame edges in S5/S8).
   - The world reads as a model you could hold.
2. **Hand-sized, countable pieces.**
   - Bricks, tiles and planks are separate, rounded pieces, each readable on screen (≥ ~8 px).
   - Tens per dimension: ~6–7 courses per door height.
   - "touchable" [SRC-NWOOD].
3. **Soft, forgiving light.**
   - Shade keeps ~20–75 % of sunlit luminance. No crushed blacks (day p1 ≥ 26) and no clipped
     whites (p99 ≤ 232).
   - Penumbrae several times softer than a physical sun, with contact hardening.
   - An intentionally soft image [SRC-N1717].
4. **Warm key, ambient-coloured fill; warm pools at night.**
   - Lit areas are consistently more yellow than shade (Δb +0.035…+0.065).
   - Night is a readable single-hue blue or teal wash with small warm lamps and windows: shelter
     and habitation cues.
5. **One hue family per scene, low chroma, creamy highlights.**
   - Median OKLCh chroma 0.02–0.05 in daylight, under half the sRGB reach even at p99.
   - Accents are small and few.
   - Highlights desaturate toward cream rather than clip.
6. **Imperfection at the element scale, order at the building scale.**
   - Jittered sizes, angles and colours per piece; generated wear such as plaster peel and edge
     chips.
   - Straight or smoothly curved overall lines.
7. **Nature wraps the architecture.**
   - Ivy, roses, flowers at wall bases, moss on roofs, trees enclosing the plot, snow on every
     ledge.
   - No hard seams between built and natural.
8. **Life without threat.**
   - Sheep, ducks, birds, fireflies and chimney smoke signal that people live here, with gentle
     motion and nothing hostile [SRC-STEAM].
9. **Rounded, chunky, slightly oversized forms.**
   - Fluffy canopies, cone roofs, fat merlons, chunky steps and tiles about 1.5–2× real size.
   - Few thin or sharp silhouettes.
10. **Mood presets as data.**
    - Time of day and season (golden hour, pastel dusk, blue night, winter) plus fog that pulls
      distance toward the sky colour.
    - Per-scene grade presets (filters plus brightness, contrast and saturation).
    - The developers expose all of these to players [SRC-N1611, SRC-N10D, SRC-N114, SRC-N116].

Parameters this suggests making data for our default look [INF, input to ADR 0023]:

- per-material base colour plus per-element jitter ranges (ΔL, Δhue, Δchroma)
- bevel radius and irregularity amplitudes (size, rotation, offset)
- sun angular radius (penumbra), sky and bounce strength, shadow-colour source
- tone curve shoulder and black lift
- grade LUT plus brightness, contrast and saturation
- fog density, height falloff and colour coupling to the sky
- DOF focus distance, blur scale and tilt
- time-of-day and season keyframes
- emissive window and lantern colours

Each can then be checked against `stats.py` on engine renders. Targets should be relative checks,
such as "no clipped white", "lit − shadow Δb > 0 in day presets" and "median chroma in a stated
band", not pixel matching.

## 8. Mapping to a 2.5 cm voxel engine (ADR 0005: LOD k voxel = 2.5·2^k cm)

Everything in this section is inference [INF] from the size estimates in section 4 and the ADR 0005
rules.

### 8.1 Two ADR 0005 consequences that matter for this style

**Smoothing is mandatory, not optional.**

- Bevels of about 2–4 cm are 1–1.5 LOD0 voxels. Binary occupancy cannot represent a rounded edge;
  it can only show a one-voxel step.
- At build-camera distance (about 1.1–1.5 cm per px in S2, S3 and S9 by the door-based estimate),
  an LOD0 voxel covers about 1.7–2.3 px. Stair-stepping would be visible on every rounded stone.
- In first person (S9) it covers many pixels.
- So ADR 0005's "Smoothing (O7, Proposed … B-SMOOTH)" with interim gradient normals is on the
  critical path for this look. An SDF residual plane, or smooth normals derived from a filtered
  density, would serve rounded bevels and faceted rocks.

**The LOD rule bloats thin features.**

- ADR 0005 §4 sets "Parent voxel occupied iff ≥ 2 of 8 children are".
- A 1-voxel plate occupies 4 of 8 children and a 1×1-voxel pole occupies 2 of 8. Both stay occupied
  at LOD1 and double in thickness at each level.
- Thin elements (planks, tile edges, railings, poles) therefore bloat rather than vanish at
  distance.
- Keep sub-5 cm elements out of the voxel geometry, or give them a separate far representation.
  Tiny Glade itself switches distant bricks to an SDF LOD [SRC-N116].

### 8.2 Element by element

| element (estimated size) | LOD0 voxels | verdict |
|---|---|---|
| wall stones 25–40 × 40–80 cm | 10–16 × 16–32 | **natural fit.** At LOD1 (5 cm) still 5–8 voxels tall. Mortar joints of 1–3 cm are at most one voxel: model as one-voxel gaps at LOD0, then as shading (material-edge darkening or AO) from LOD1 so the "built from stones" read survives. |
| bevels and rounded edges 2–4 cm | 1–1.5 | **not representable by occupancy.** Needs smooth normals or a surface (8.1). |
| roof tiles ≈ 35–50 cm wide, ≈ 3–5 cm thick | 14–20 wide × 1–2 thick | **marginal at LOD0; flattens at LOD1.** The style's oversized chunky tiles help: specify a thickness of 2 voxels or more. |
| planks 10–15 × 3–5 cm | 4–6 × 1–2 | **fits at LOD0, bloats or merges at LOD1.** |
| beams and posts 20–40 cm, balusters 8–15 cm | 8–16 / 3–6 | fit through LOD1–2 |
| stair risers 25–35 cm, doors | 10–14 | fit |
| paving and cobbles 30–80 cm with 2–3 cm grooves | 12–32 | fit at LOD0 (real relief, where Tiny Glade uses parallax mapping [SRC-NCOBBLE]). Far away, shading only. |
| window lattice cames ≈ 1–2 cm, glass | < 1 | **not voxels.** Procedural shader pattern on an emissive or glass material. |
| rocks and cliffs, facets 0.5–5 m | 20–200 | **ideal for voxels** at LOD0–4. Flat facets need planar smooth normals, not gradient-of-occupancy staircase. |
| terrain | — | voxel with LOD, as ADR 0005/0007 plan |
| snow layer 5–20 cm | 2–8 | **natural fit.** Snow as a voxel material layer accumulating on up-facing surfaces matches both the look and the physics goals. Frost under 2.5 cm is a shader layer. |
| ice sheet | ≥ 2 | voxel layer when it is a physical sheet. Crack network is a shader or decal, or real fracture geometry after damage. |
| water | — | rendered surface over fluid state in simulation planes (ADR 0005 §4; ADR 0013), not occupancy geometry |
| grass blades 0.5–1 cm wide, 10–40 cm tall | < 1 wide | **not voxels.** Instanced procedural blades driven by a ground-cover material or density stored per voxel or brick, removed by destruction. Tiny Glade also uses a dedicated foliage system [SRC-N116]. |
| flowers and petals 2–6 cm | 1–2 | instanced meshes |
| tree canopies: leaves 5–10 cm, thin | < 1 thick | **not voxels.** Instanced leaf cards. A coarse voxel "leaf density" volume (LOD2–3) can serve lighting, occlusion and destruction. Trunks and branches ≥ 10 cm are voxels; twigs under 2.5 cm are instanced. |
| ivy and vines: stems 1–2 cm, leaves 5–10 cm | < 1 | instanced or decal, attached to voxel surfaces |
| sheep ≈ 1 m, ducks ≈ 0.4–0.5 m | ≈ 40 / 16–20 | feasible as voxel characters, but the soft wool silhouette needs the same smoothing as stones |
| flags, bunting, cloth | ≪ 1 | **not voxels.** Cloth meshes. |
| ropes, chains, lantern frames 1–3 cm | ≤ 1 | **not voxels.** Meshes. |
| chimney smoke ribbons 10–30 cm wide | — | **not voxels** (not solid). Stylised ribbon renderer in the P6 particles / water surface / smoke pass (ADR 0011), or froxel fog fed by simulation smoke (ADR 0014 §8), with "ribbon" as a style parameter. |
| fireflies, motes, birds, petals, stars | — | particles and sky |
| clouds | — | sky or volumetric layer, far field |

### 8.3 Camera-scale check

- **Aerial view (S8).** At about 3.3 cm per px at the focus plane, an LOD0 voxel is about 0.75 px.
  Geometry at LOD1 (5 cm, about 1.5 px) is enough near focus, and DOF blur hides more beyond it.
  The tilt-shift look therefore also cuts geometric detail cost away from the focal band.
- **Build view (S2, S3).** About 1.1–1.5 cm per px means LOD0 near focus.
- **Eye level (S9).** LOD0 plus smoothing is needed, and the blocky-voxel failure mode is most
  visible there.

## 9. Sources

All accessed 2026-12-16. Pages were saved under `<scratch>/art/web-*`.

**Steam**

- **[SRC-STEAM]** Tiny Glade store page (description, system requirements, screenshots).
  https://store.steampowered.com/app/2198150/Tiny_Glade/ . Release Sep 23, 2024; developer and
  publisher Pounce Light.

**Developer posts on Steam (primary sources)**

Retrieved through `store.steampowered.com/feeds/news/app/2198150/` and
`store.steampowered.com/events/ajaxgetadjacentpartnerevents/?appid=2198150`.

| id | date | post | URL | used for |
|---|---|---|---|---|
| SRC-N1611 | 2024-08-27 | "Demo patch 1.6.11 - Time of Day UI" | https://store.steampowered.com/news/app/2198150/view/4270062171537805463 | circular sun-angle sliders |
| SRC-N1710 | 2024-09-11 | "Demo Patch 1.7.10" | https://store.steampowered.com/news/app/2198150/view/4612337645064844941 | build-number dating of S3/S4; "Fix camera viewfinder/focus rectangle glitches" |
| SRC-N10D | 2024-09-13 | "Dev Diary: 10 days until launch" | https://store.steampowered.com/news/app/2198150/view/6903544142289577746 | water per glade, ice in winter; camera filters; "painterly" and "sculpture" effects |
| SRC-N1717 | 2024-09-18 | "Demo Patch 1.7.17" | https://store.steampowered.com/news/app/2198150/view/4708039771669986602 | "Tiny Glade's visual presentation is intentionally soft"; optional sharpening |
| SRC-N183 | 2024-09-27 | "Patch 1.8.3 - window lights and arrowslits can now be colored" | https://store.steampowered.com/news/app/2198150/view/4705788605356030874 | window light colour |
| SRC-N111 | 2024-12-16 | "v1.11.0 Update - Movable Clutter & Many Lights" | https://store.steampowered.com/news/app/2198150/view/527581130405184887 | light limit 32 → 32,768; equal luminous power across lantern colours |
| SRC-NCOBBLE | 2025-05-18 | "Dev Diary: Cobblestone & Stairs" | https://store.steampowered.com/news/app/2198150/view/507328875549688874 | parallax-mapped cobblestone |
| SRC-N114 | 2025-07-29 | "The stairs update is finally here!" (1.14 notes) | https://store.steampowered.com/news/app/2198150/view/561377319446381083 | bloom, brightness adaptation, GI colour fixes, rough specular, roof-tile edge damage, plaster peel, parallax floors, filters in build mode, sky dithering |
| SRC-NWOOD | 2026-07-11 | "Dev Diary: Wooden Walls (and...?)" | https://store.steampowered.com/news/app/2198150/view/684131849711125776 | "touchable"; each plank its own piece |
| SRC-N116BETA | 2026-09-08 | "[BETA 1.16.0] Patch Notes" | https://store.steampowered.com/news/app/2198150/view/715663387750566054 | "Fix blackness from Depth of Field" |
| SRC-N116 | 2026-09-23 | "Wood, Flowers, Workshop & more" | https://store.steampowered.com/news/app/2198150/view/692021394394841187 | ray-traced indirect light on simplified geometry (BVH); froxel fog with local lights and fog controls; snow control; SDSM shadows; SDF distant-brick LOD; grass system inspired by "Nanite Foliage"; TGSR 2.0 |
| SRC-NFPV | 2024-06-10 | "Demo update: first person mode" | https://store.steampowered.com/news/app/2198150/view/4172101902802126989 | "we've decided to add a new feature to the demo - a first person mode" |

**Press and reference**

| id | source | URL | used for |
|---|---|---|---|
| SRC-80LV-INT | 80 Level, "Exclusive: Tiny Glade Developers Discuss Bevy, Proceduralism, Publishers & Cozy Games", 2024-05-30 (interview with A. Opara and T. Stachowiak) | https://80.lv/articles/exclusive-tiny-glade-developers-discuss-bevy-proceduralism-publishers-cozy-games | cozy intent and influences; GPU procedural generation; modified Bevy ECS with own Vulkan renderer |
| SRC-80LV-WIN | 80 Level, "Procedural Windows in Pounce Light's Tiny Glade Get an Upgrade", 2023-09-14 | https://80.lv/articles/procedural-windows-in-pounce-light-s-tiny-glade-get-an-upgrade/ | irregular plaster damage via signed distance in a vertex attribute |
| SRC-80LV-FPV | 80 Level, "Cozy Castle-Builder Tiny Glade Now Has a First-Person View Mode", 2024-06-11 | https://80.lv/articles/cozy-castle-builder-tiny-glade-now-has-a-first-person-view-mode/ | first-person mode via photo settings |
| SRC-WIKI-TG | Wikipedia, "Tiny Glade" | https://en.wikipedia.org/wiki/Tiny_Glade | two-person Swedish studio; custom Bevy |
| SRC-WIKI-MF | Wikipedia, "Miniature faking" | https://en.wikipedia.org/wiki/Miniature_faking | DOF blur as a miniature cue |
| SRC-HELD2010 | R. T. Held, E. A. Cooper, J. F. O'Brien, M. S. Banks, "Using blur to affect perceived distance and size", ACM TOG 29(2), 2010, doi:10.1145/1731047.1731057 | https://doi.org/10.1145/1731047.1731057 | cited via SRC-WIKI-MF. dl.acm.org answered with a 403 bot challenge, so not read directly. |
| SRC-OKLAB | B. Ottosson, "A perceptual color space for image processing", 2020 | https://bottosson.github.io/posts/oklab/ | matrices in `stats.py`. Not fetched; the matrices are verified by the script's self-tests (section 3.0). |
| SRC-GPC-TALK | "Rendering Tiny Glades With Entirely Too Much Ray Marching", Graphics Programming Conference YouTube channel (length 59:20 and "2y ago" per the YouTube search result; exact date not confirmed) | https://www.youtube.com/watch?v=jusWW2pPnA0 | title and channel confirmed via YouTube oEmbed and search snippet ("Learn how Tiny Glade's custom engine draws lush meadows, fluffy trees, and player-created castles and towns…"). **Content not accessed:** the watch page redirected to `www.google.com/sorry`, which the proxy refused. Nothing in this document is taken from the talk. Watching it is the obvious next step for rendering-technique detail. |

## 10. Open items and what was not measured

- **Field of view and camera height in metres:** not measured (no horizon or known camera
  parameters).
- **Per-element colour jitter amplitudes:** estimated by eye. A per-brick segmentation would be
  needed to measure them.
- **Physical light ratios (scene-referred):** not measurable from tone-mapped JPEGs. All ratios here
  are display-referred.
- **The Graphics Programming Conference talk (SRC-GPC-TALK):** not reviewed (blocked, see above).
- **Human review:** an artist on the team should check the ranking in section 7. It is a judgement,
  not a measurement.
