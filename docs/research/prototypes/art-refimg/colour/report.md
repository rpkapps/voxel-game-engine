# R-OI colour and shading study of the owner's four reference images

- **Date:** 2026-12-16. **Analyst role:** colour and shading (step of the owner-reference workflow).
- **Revision:** revised the same day after an independent check
  (`/tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour/report.md`, findings CC-1 to
  CC-15). Every changed number was re-run from the commands in §12. The section "Independent check
  and corrections" at the end lists each finding, the old and new values, and what was not changed
  and why. The first version's files are kept under `prev/` (scratch).
- **Owner request (verbatim):** "here are reference images for art direction for flagship demo. Shaders
  and colors. And if possible the fidelity of trees and models". **Owner ruling relayed for this
  step (verbatim):** "eye-level blur is fine, keep it subtle".
- **Where things are:** everything lives under `/tmp/claude-0/s/285910156668/scratchpad/refimg/colour/`
  (scripts in `scripts/`, numeric outputs in `out/`, scratch views in `view/`). The combined numbers
  and provenance are in `results.json` next to this file. Nothing was written to the repository, and no
  image, crop, mask, overlay or other derived image belongs in the repository.
- **Tags:**
  - [MEAS R-OI]: a number produced by a script listed in "Commands" (§12).
  - [OBS R-OI]: a visual observation, with the image. Its region `x0,y0,x1,y1` (native pixels)
    was removed from this copy under ruling R-F12 (see the README).
  - [INF R-OI]: an inference.
  - [DERIVED R-OI]: arithmetic shown inline.
  - [ASSUMPTION R-OI]: an assumption, with how to check it.
  - Anything not measured says "not measured".
- **What an agent cannot judge:** taste. Nothing here says that any image, or anything of ours,
  "looks like Tiny Glade", "is cozy" or "matches the reference". The numbers are advisory statistics
  of four video frames. Only the owner can judge the look (§10).
- **Originality (ADR 0023 AD-7):**
  - The numbers are measurements of other people's images. No swatch, palette, model or
    building measured here is proposed as ours.
  - Bands and ranges are advisory statistics, not targets.
  - ref2's source is "source not stated". It is not attributed to any game here.

## 1. Inputs and their limits

| Image | Native size | SHA-256 | Masked share (UI) |
|---|---|---|---|
| ref1 | 2000 × 1114 | c88eb94b70df07078b3b421419d1c4e7922a922c36c3f7cc281a076e525de763 | 0.0931 |
| ref2 | 2000 × 1119 | aef9be868114c4769441d9c02f090e2c2f209e82dbe56c8be3939e00378ee3b6 | 0.0022 |
| ref3 | 2000 × 1119 | 0ac74572beb69d2bb0a3f5a11aa2b5e89abb405e701cae412bfec7579b650ae7 | 0.0874 |
| ref4 | 2000 × 1097 | 0b642bad11b312ddd514e00cb3bb1e4969202ad74adffe36c22166a20d944a03 | 0.1185 |

- **Checksums:** `sha256sum -c SHA256SUMS` returned OK for all four files [MEAS R-OI].
- **Colour profile:** all four files embed the same 456-byte ICC profile, a Google 2016 "sRGB"
  profile (SHA-256 prefix 12afb4d9953adee0). The values are therefore treated as sRGB [MEAS R-OI].
- **Encoding:** re-encoding with Pillow's WebP encoder at quality 90 gives sizes close to the files':
  - ref1: 241,720 B as found, 235,032 B at q90.
  - ref3: 178,622 B as found, 175,054 B at q90.

  So the captures were probably saved at about q90 [INF R-OI].
- **Limits that apply to every number below:**
  - The frames are YouTube-derived: re-encoded, chroma-subsampled (4:2:0 assumed: [ASSUMPTION
    R-OI], typical for YouTube; check with a stream probe of the source video, which is not
    available here), and display-referred with an unknown grade.
  - Chroma near edges is smeared, and small saturated features (petals, windows, flakes) lose
    chroma.
  - Luma and chroma are what the viewer saw, not scene values or albedos.
- **Frame height:** each image is 2000 px wide, but its height is 1097–1119 px rather than 16:9's
  1125. If the frames were cropped, every R/H value below is overstated by at most 2.6 % [DERIVED
  R-OI: 1125 / 1097 = 1.0255 for ref4; 1.0099 for ref1; 1.0054 for ref2 and ref3].
- **Scene and camera, per image:**
  - **ref1:** build mode with the colour picker open over the wall. A cottage with a round tower
    at low sun, autumn trees and a meadow. The camera is a few metres up at a shallow downward
    pitch: a low builder view.
  - **ref2:** no game UI, source not stated. A castle at night in a teal wash, seen from overhead
    and oblique, with strong tilt-shift.
  - **ref3:** build mode. A pond in a glade, with the camera near the ground (eye level).
  - **ref4:** build mode. A winter scene with falling snow and a tower on a cliff; the camera is low
    and looks across.

## 2. UI masks (`masks.json`, SHA-256 21d7f284…)

Shapes are rectangles `[x0, y0, x1, y1)`, circles `[cx, cy, r]` and ellipse bounding boxes. Overlays
were drawn (`maskov_refN.png`, scratch) and checked by eye: the masks cover the visible UI and
nothing large besides.

The shape coordinates below were removed from this copy under ruling R-F12, and `masks.json` is
left out of the repository (see the README). The shape list and the masked shares stay.

- **ref1:**
  - avatar [removed]
  - recording pill [removed]
  - icons [removed]
  - version label [removed]
  - toolbar [removed]
  - 15 radial-picker circles of r 32–34, centred on an arc (end points removed)
  - a picker dot
  - palette cursor [removed]
- **ref2:** a logo [removed].
- **ref3:**
  - avatar [removed]
  - pill [removed]
  - icons [removed]
  - version [removed]
  - toolbar [removed]
  - brush-ring ellipse [removed]
  - cursor [removed]
- **ref4:**
  - avatar [removed]
  - pill [removed]
  - icons [removed]
  - version [removed]
  - full-width bottom strip (toolbar plus the YouTube controls and chip) [removed]
  - hand cursor [removed]
- A possible YouTube bottom gradient above y [removed] in ref4 was checked with a row profile at x
  [removed]. It stays at about 238 through y [removed], so no gradient was found [MEAS R-OI].
  Elsewhere this remains an uncertainty.

## 3. Method and proof that the statistics are R-VA's

- **stats.py is used as is:** R-VA's `/tmp/claude-0/s/285910156668/scratchpad/art/stats.py`
  (SHA-256 c0b5f6a5c98259c29e8af93f98d22cee43c7bfb2dfcaf1e1619bd7d00e3d32fe; prefix c0b5f6a5c98259c2 as
  required) is imported unchanged by `scripts/refstats.py`. The wrapper asserts the hash prefix
  before importing.
- **Wrapper proof:** run on R-VA's own shots, the wrapper reproduces R-VA's `stats.json`
  (SHA-256 d1048088…) exactly [MEAS R-OI].
  - Shots S1–S6, S8 and S9: 19 fields each, 0 mismatches, and the files' SHA-256 match.
  - S7 is skipped, as R-VA did (thumbnail mode).
  - The mask rasteriser (`masklib.raster`) equals `stats.build_mask`.
  - Best-90° hue windows recomputed from `stats.json` equal ADR 0023's text: S1 0.600, S2 0.875,
    S3 0.959, S4 0.974, S5 0.995, S6 0.935, S8 0.797, S9 0.958.
  - A synthetic phase test passes. Its image is half masked; the other half is OKLab L 0.70,
    C 0.10, hue 270°, which is L 0.6992, C 0.1002 after 8-bit quantisation. The test returns
    L 0.6992, C 0.1002 and a 240–300° share of 1.0.
- **Definitions (ADR 0023 rev 3 §3.2):**
  - sRGB is decoded piecewise to OKLab (Ottosson 2020).
  - Luma Y′ uses Rec. 709 weights on the encoded values.
  - A pixel is chromatic if C ≥ 0.03, and hues are binned in 30° bins.
  - The best 90° hue window is the maximum over 12 rotations of three adjacent bins.
  - Lit and shadow terciles are L ≥ p70 and L ≤ p30.
  - Local contrast uses 3-pass box blurs of r 2 and r 16: lc_fine = RMS(L − G2.45),
    lc_mid = RMS(G2.45 − G16.5), global = std(L).
  - Sharpness by band uses 10 row bands normalised to the sharpest. Frame-edge sharpness is
    band 0 and band 9.
- **Resampling:** each image is resampled to 1920 wide (Lanczos; the mask is box-coverage
  resampled and dilated by 3 px) before band comparison, because ADR 0023 §3.4's bands apply to
  1920 × 1080 captures. Native values are listed beside them and differ little (T1).
- **Timelapse phase bands:**
  - L, C and the 60° hue shares are computed on a 320 × 180 bicubic downscale, with the mask taken
    as any coverage plus a 2 px dilation.
  - Warm points (L ≥ 0.55, C ≥ 0.05, hue 45–100°) are counted at full resolution, as ADR 0023
    §3.4 states.
- **Scene classes** are judgements made by viewing each image, and each is recorded with its
  reason in `out/refstats.json`:
  - **ref1:** clear day (low sun); hue class day, not winter; DoF class builder default; phase
    class builder day. ref1 is a low builder view in every analysis, the phase bands and the
    depth of field alike: build-mode UI with the colour picker open (an edit in progress) and a
    camera above eye height. The first version also counted it as eye level for the phase bands
    while excluding it from the eye-level DoF evidence (CC-4).
  - **ref2:** hue class dusk/night; DoF class builder diorama strength; phase class night. The
    source is not stated.
  - **ref3:** clear day; hue class day, not winter; phase class eye-level day.
  - **ref4:** a winter day with falling snow; hue class winter day; phase class eye-level day.
    ADR 0023 rev 3's AD-1 notes define clear-day scenes as sun above the horizon and simulated
    weather "clear", so ref4 is **out of class** for the clear-day bands. T2 lists those rows as
    "(clear day: out of class)", for information only, and no conflict below rests on them
    (CC-9).

## 4. Statistics, band comparison and generated tables T1–T10 [MEAS R-OI]

The tables in this section are printed by `scripts/tables.py` from the JSON outputs. No number in
them was typed by hand. T7–T10 (the DoF cap per variant, the eye-level regions, the thin-lens
consequences, and the threshold and box sensitivities) were added in the revision; §5 and §6 cite
them.

### T1 statistics at 1920 wide (native in brackets where it differs in the shown precision)

| Statistic | ref1 | ref2 | ref3 | ref4 |
|---|---|---|---|---|
| Luma p1 | 26.99 (27.07) | 19.33 | 47.54 (47.40) | 46.95 |
| Luma p50 | 131.01 | 66.19 (66.17) | 142.42 (142.51) | 166.43 (167.10) |
| Luma p99 | 206.40 | 125.56 (125.43) | 199.05 | 239.91 |
| Chroma p50 | 0.0763 (0.0764) | 0.0529 | 0.0456 | 0.0232 |
| Chroma p99 | 0.1150 (0.1151) | 0.0777 | 0.0755 (0.0756) | 0.0856 |
| Lit - shadow tercile b | 0.0338 (0.0334) | -0.0129 | 0.0177 (0.0176) | 0.0333 |
| Fine / global | 0.1472 (0.1435) | 0.1689 (0.1678) | 0.1279 (0.1231) | 0.1414 (0.1372) |
| Mid / fine | 1.7913 (1.8202) | 2.2873 (2.2493) | 2.2868 (2.3367) | 1.9207 (1.9514) |
| Best 90 deg hue window | 0.7495 (0.7502) | 0.9988 (0.9989) | 0.7877 (0.7850) | 0.5991 (0.5975) |
| Hue window start (deg) | 30 | 150 | 150 | 0 |
| Edge sharpness top | 0.051 (0.052) | 0.098 (0.100) | 0.435 | 0.524 (0.521) |
| Edge sharpness bottom | 0.720 (0.718) | 0.186 (0.184) | 0.137 (0.138) | n/a |
| Focal band index | 8 | 6 | 5 | 1 |
| Clipped white share | 0.000000 | 0.000000 | 0.000000 | 0.000010 |
| Clipped black share | 0.000000 | 0.000000 | 0.000010 | 0.000000 |
| Chromatic share (C >= 0.03) | 0.8869 (0.8878) | 0.9755 | 0.9015 (0.9010) | 0.2991 (0.2983) |
| Sharpness by band (top to bottom) | [0.05, 0.23, 0.44, 0.54, 0.44, 0.52, 0.81, 0.93, 1.00, 0.72] | [0.10, 0.16, 0.22, 0.32, 0.48, 0.80, 1.00, 0.44, 0.25, 0.19] | [0.43, 0.62, 0.83, 0.75, 0.81, 1.00, 0.65, 0.46, 0.28, 0.14] | [0.52, 1.00, 0.84, 1.00, 0.83, 0.48, 0.39, 0.28, 0.30, -] |

### T2 band verdicts (1920 values; outside_by > 0 above the band, < 0 below)

| Image | Statistic | Value | Band | Inside | Outside by |
|---|---|---|---|---|---|
| ref1 | luma_p1 | 26.9896 | [26, 43] | True | 0.0 |
| ref1 | luma_p50 | 131.0078 | [73, 126] | False | 5.0078 |
| ref1 | luma_p99 | 206.4046 | [203, 232] | True | 0.0 |
| ref1 | chroma_p50 | 0.0763 | [0.022, 0.049] | False | 0.0273 |
| ref1 | chroma_p99 | 0.115 | [0.088, 0.129] | True | 0.0 |
| ref1 | lit_minus_shadow_b | 0.0338 | [0.034, 0.065] | False | -0.0002 |
| ref1 | fine_over_global | 0.1472 | [0.12, 0.25] | True | 0.0 |
| ref1 | mid_over_fine | 1.7913 | [1.67, 2.53] | True | 0.0 |
| ref1 | hue_window_90 (day, not winter) | 0.7495 | [0.79, 0.96] | False | -0.0405 |
| ref1 | edge_sharpness_top (builder, default) | 0.051 | [0.56, 0.74] | False | -0.509 |
| ref1 | edge_sharpness_bottom (builder, default) | 0.72 | [0.56, 0.74] | True | 0.0 |
| ref1 | phase builder, day: L_p50 | 0.62 | [0.65, 0.7] | False | -0.03 |
| ref1 | phase builder, day: C_p50 | 0.0758 | [0.06, 0.07] | False | 0.0058 |
| ref2 | fine_over_global | 0.1689 | [0.12, 0.25] | True | 0.0 |
| ref2 | mid_over_fine | 2.2873 | [1.67, 2.53] | True | 0.0 |
| ref2 | hue_window_90 (dusk, night) | 0.9988 | [0.93, 1.0] | True | 0.0 |
| ref2 | edge_sharpness_top (builder, diorama strength) | 0.098 | [0.15, 0.3] | False | -0.052 |
| ref2 | edge_sharpness_bottom (builder, diorama strength) | 0.186 | [0.15, 0.3] | True | 0.0 |
| ref2 | phase night: L_p50 | 0.3886 | [0.3, 0.35] | False | 0.0386 |
| ref2 | phase night: C_p50 | 0.0529 | [0.14, 0.15] | False | -0.0871 |
| ref2 | phase night: share_240_300 | 0.0 | [0.95, 1.0] | False | -0.95 |
| ref2 | phase night: warm_share | 0.0 | [0.0003, 0.0008] | False | -0.0003 |
| ref3 | luma_p1 | 47.5394 | [26, 43] | False | 4.5394 |
| ref3 | luma_p50 | 142.4198 | [73, 126] | False | 16.4198 |
| ref3 | luma_p99 | 199.0536 | [203, 232] | False | -3.9464 |
| ref3 | chroma_p50 | 0.0456 | [0.022, 0.049] | True | 0.0 |
| ref3 | chroma_p99 | 0.0755 | [0.088, 0.129] | False | -0.0125 |
| ref3 | lit_minus_shadow_b | 0.0177 | [0.034, 0.065] | False | -0.0163 |
| ref3 | fine_over_global | 0.1279 | [0.12, 0.25] | True | 0.0 |
| ref3 | mid_over_fine | 2.2868 | [1.67, 2.53] | True | 0.0 |
| ref3 | hue_window_90 (day, not winter) | 0.7877 | [0.79, 0.96] | False | -0.0023 |
| ref3 | phase eye level, day: L_p50 | 0.6454 | [0.5, 0.6] | False | 0.0454 |
| ref3 | phase eye level, day: C_p50 | 0.0454 | [0.05, 0.06] | False | -0.0046 |
| ref4 | luma_p1 (clear day: out of class) | 46.9521 | [26, 43] | False | 3.9521 |
| ref4 | luma_p50 (clear day: out of class) | 166.4292 | [73, 126] | False | 40.4292 |
| ref4 | luma_p99 (clear day: out of class) | 239.9146 | [203, 232] | False | 7.9146 |
| ref4 | chroma_p50 (clear day: out of class) | 0.0232 | [0.022, 0.049] | True | 0.0 |
| ref4 | chroma_p99 (clear day: out of class) | 0.0856 | [0.088, 0.129] | False | -0.0024 |
| ref4 | lit_minus_shadow_b (clear day: out of class) | 0.0333 | [0.034, 0.065] | False | -0.0007 |
| ref4 | fine_over_global | 0.1414 | [0.12, 0.25] | True | 0.0 |
| ref4 | mid_over_fine | 1.9207 | [1.67, 2.53] | True | 0.0 |
| ref4 | hue_window_90 (winter day) | 0.5991 | [0.6, None] | False | -0.0009 |
| ref4 | phase eye level, day: L_p50 | 0.7176 | [0.5, 0.6] | False | 0.1176 |
| ref4 | phase eye level, day: C_p50 | 0.0232 | [0.05, 0.06] | False | -0.0268 |

### T3 phase statistics (320 x 180) and warm points (full resolution)

| Image | phase class | L_p50 | C_p50 | chromatic_share | share_0_60 | share_60_120 | share_120_180 | share_180_240 | share_240_300 | share_300_360 | warm_share |
|---|---|---|---|---|---|---|---|---|---|---|---|
| ref1 | builder, day | 0.6200 | 0.0758 | 0.8828 | 0.1832 | 0.5967 | 0.0168 | 0.0000 | 0.1834 | 0.0198 | 0.3915 |
| ref2 | night | 0.3886 | 0.0529 | 0.9755 | 0.0001 | 0.0000 | 0.0000 | 0.9993 | 0.0000 | 0.0006 | 0.0000 |
| ref3 | eye level, day | 0.6454 | 0.0454 | 0.9029 | 0.0000 | 0.0002 | 0.4556 | 0.4856 | 0.0586 | 0.0000 | 0.0000 |
| ref4 | eye level, day | 0.7176 | 0.0232 | 0.2983 | 0.2029 | 0.4053 | 0.0000 | 0.0001 | 0.3878 | 0.0038 | 0.0565 |

### T4 shading pairs

Boxes were in patches.json, left out of the repository (ruling R-F12; see the README). Where box
variants exist (added after the independent check), the last column gives the range over the main
pair and its variants: shade / lit Y; hue shift (deg). A hue shift is undefined (marked) when either
side has C < 0.01.

| Id | Image | Material | Lit L, C, hue | Shade L, C, hue | Shade / lit Y | da | db | C ratio | Hue shift | Range over box variants |
|---|---|---|---|---|---|---|---|---|---|---|
| P1 | ref1 | plaster, tower cylinder: sun-facing vs turned-away side (form shading, not a cast shadow) | 0.843, 0.0717, 72 | 0.499, 0.0220, 55 | 0.208 | -0.0097 | -0.0501 | 0.307 | -16.6 | 0.208-0.214; -21.2 to -0.7 (2 variants) |
| P2 | ref1 | roof tiles, outside vs inside the tower's cast shadow (mean of per-tile means; see tiles) | 0.668, 0.0627, 108 | 0.363, 0.0097, 207 | 0.164 | 0.0112 | -0.0639 | 0.155 | 99.0 (undefined: C < 0.01) | - |
| P3 | ref1 | meadow grass, right: sunlit band vs adjacent cast-shadow band (boxes from a 40-px grass-lightness grid) | 0.510, 0.0637, 76 | 0.326, 0.0259, 88 | 0.257 | -0.015 | -0.036 | 0.407 | 12.7 | - |
| P4 | ref1 | meadow grass, left: open sunlit grass vs shade beside the bush (boxes from a 40-px grass-lightness grid) | 0.598, 0.0853, 81 | 0.365, 0.0395, 78 | 0.244 | -0.0056 | -0.0456 | 0.463 | -2.7 | - |
| P5 | ref1 | green-yellow tree canopy (left): lit upper-left vs shaded lower-right | 0.628, 0.0677, 89 | 0.547, 0.0807, 84 | 0.658 | 0.0066 | 0.0126 | 1.192 | -4.5 | - |
| P6 | ref1 | peach-orange tree canopy: lit top vs shaded interior | 0.722, 0.0883, 62 | 0.507, 0.0742, 54 | 0.413 | 0.0028 | -0.0183 | 0.84 | -8.6 | - |
| P7 | ref3 | meadow grass behind the pond: sunlit vs shade under trees (similar distance) | 0.511, 0.0368, 201 | 0.409, 0.0325, 223 | 0.485 | 0.0106 | -0.009 | 0.883 | 22.0 | 0.439-0.485; 22.0 to 30.2 (2 variants) |
| P8 | ref3 | right tree canopy: lit leaf mass vs shaded interior leaf mass | 0.809, 0.0386, 178 | 0.592, 0.0547, 162 | 0.404 | -0.0135 | 0.015 | 1.417 | -15.3 | 0.39-0.454; -23.0 to -8.1 (3 variants) |
| P9 | ref4 | snow on the ground: sunlit band vs cast-shadow band (same slope) | 0.881, 0.0241, 75 | 0.622, 0.0074, 322 | 0.353 | -0.0003 | -0.0278 | 0.307 | -113.0 (undefined: C < 0.01) | 0.353-0.59; -113.0 to -20.6 (3 variants) |
| P10 | ref4 | orange foliage: lit side vs shaded side | 0.734, 0.0756, 47 | 0.451, 0.0382, 24 | 0.293 | -0.0166 | -0.0398 | 0.505 | -23.2 | - |
| P11 | ref4 | round bush: snow-capped lit top vs shaded underside (snow vs foliage, so not same albedo) | 0.906, 0.0218, 77 | 0.511, 0.0517, 62 | 0.192 | 0.0196 | 0.0242 | 2.372 | -15.2 | - |
| P12 | ref2 | tree clumps (left, near the focal band): lit clump top vs dark gap under clumps | 0.543, 0.0732, 208 | 0.222, 0.0360, 206 | 0.067 | 0.0323 | 0.0186 | 0.492 | -2.0 | 0.067-0.103; -2.5 to -1.9 (2 variants) |

### T5 DoF: accepted automatic E1 fits per named region (R = disc radius, px; R/H = R / native height)

#### dof_agg_f065.json (floors floors065.json; min step 0.06)

| Image | Region | Box | n | R p25 / median / p75 | R/H median | R/H p75 |
|---|---|---|---|---|---|---|
| ref1 | house_facade | [removed] | 19 | 0.1 / 0.77 / 1.23 | 0.00069 | 0.0011 |
| ref1 | background_trees_left | [removed] | 8 | 2.62 / 3.64 / 5.38 | 0.00326 | 0.00483 |
| ref1 | background_trees_right | [removed] | 6 | 3.66 / 4.27 / 4.37 | 0.00383 | 0.00392 |
| ref1 | foreground_meadow | [removed] | 2 | 1.23 / 1.55 / 1.87 | 0.00139 | 0.00168 |
| ref2 | castle | [removed] | 12 | 1.61 / 2.17 / 6.68 | 0.00194 | 0.00597 |
| ref2 | sky_top_band | [removed] | 6 | 10.53 / 13.99 / 15.84 | 0.0125 | 0.01416 |
| ref2 | trees_bottom | [removed] | 22 | 4.58 / 5.7 / 6.99 | 0.00509 | 0.00625 |
| ref2 | trees_mid_sides | [removed] | 10 | 1.52 / 2.57 / 3.23 | 0.0023 | 0.00289 |
| ref3 | canopy_top_left | [removed] | 6 | 8.44 / 8.68 / 8.92 | 0.00775 | 0.00797 |
| ref3 | arch_vista | [removed] | 7 | 0.86 / 1.6 / 2.64 | 0.00143 | 0.00236 |
| ref3 | pond_and_banks | [removed] | 23 | 1.98 / 2.68 / 4.45 | 0.00239 | 0.00398 |
| ref3 | foreground_bottom | [removed] | 10 | 3.8 / 4.4 / 7.64 | 0.00393 | 0.00683 |
| ref3 | foreground_left_reeds | [removed] | 9 | 2.93 / 3.88 / 8.25 | 0.00347 | 0.00737 |
| ref4 | castle | [removed] | 7 | 0.38 / 0.81 / 2.19 | 0.00074 | 0.002 |
| ref4 | bushes_left_upper | [removed] | 13 | 1.9 / 2.12 / 2.81 | 0.00194 | 0.00256 |
| ref4 | bushes_left_lower | [removed] | 5 | 2.0 / 11.27 / 14.78 | 0.01027 | 0.01347 |
| ref4 | midground_valley | [removed] | 12 | 1.67 / 2.39 / 3.14 | 0.00218 | 0.00287 |
| ref4 | foreground_right_bush | [removed] | 12 | 6.65 / 8.86 / 18.04 | 0.00808 | 0.01645 |

| Image | Row-band median R (px), top to bottom | n per band |
|---|---|---|
| ref1 | [None, 4.89, 1.81, 2.68, 0.2, 1.06, 1.18, 1.69, 0.9, 2.19] | [0, 9, 11, 7, 8, 1, 4, 1, 1, 1] |
| ref2 | [None, 13.99, None, 2.12, 1.97, 3.21, 1.94, 4.42, 6.48, 6.04] | [0, 6, 0, 1, 6, 10, 5, 9, 9, 5] |
| ref3 | [7.31, 9.31, 8.68, 1.54, 1.77, 3.69, 1.95, 3.12, 4.33, None] | [1, 1, 4, 7, 22, 7, 8, 18, 11, 0] |
| ref4 | [1.76, 3.34, 2.7, 2.35, 1.83, 6.93, 0.0, 1.77, 25.03, None] | [6, 5, 6, 6, 10, 12, 9, 7, 4, 0] |

#### dof_agg_f065_step015.json (floors floors065.json; min step 0.15)

| Image | Region | Box | n | R p25 / median / p75 | R/H median | R/H p75 |
|---|---|---|---|---|---|---|
| ref1 | house_facade | [removed] | 19 | 0.1 / 0.77 / 1.23 | 0.00069 | 0.0011 |
| ref1 | background_trees_left | [removed] | 6 | 2.5 / 3.11 / 3.68 | 0.00279 | 0.00331 |
| ref1 | background_trees_right | [removed] | 4 | 3.28 / 3.84 / 7.41 | 0.00345 | 0.00665 |
| ref1 | foreground_meadow | [removed] | 2 | 1.23 / 1.55 / 1.87 | 0.00139 | 0.00168 |
| ref2 | castle | [removed] | 9 | 1.6 / 1.72 / 5.74 | 0.00154 | 0.00513 |
| ref2 | sky_top_band | [removed] | 4 | 11.66 / 13.99 / 14.84 | 0.0125 | 0.01326 |
| ref2 | trees_bottom | [removed] | 21 | 4.65 / 6.04 / 7.17 | 0.0054 | 0.0064 |
| ref2 | trees_mid_sides | [removed] | 9 | 1.38 / 2.32 / 3.11 | 0.00208 | 0.00278 |
| ref3 | canopy_top_left | [removed] | 4 | 8.48 / 8.68 / 8.87 | 0.00775 | 0.00793 |
| ref3 | arch_vista | [removed] | 7 | 0.86 / 1.6 / 2.64 | 0.00143 | 0.00236 |
| ref3 | pond_and_banks | [removed] | 22 | 2.01 / 2.99 / 4.58 | 0.00267 | 0.00409 |
| ref3 | foreground_bottom | [removed] | 8 | 4.06 / 5.13 / 8.29 | 0.00459 | 0.00741 |
| ref3 | foreground_left_reeds | [removed] | 6 | 3.77 / 6.07 / 8.63 | 0.00542 | 0.00772 |
| ref4 | castle | [removed] | 7 | 0.38 / 0.81 / 2.19 | 0.00074 | 0.002 |
| ref4 | bushes_left_upper | [removed] | 13 | 1.9 / 2.12 / 2.81 | 0.00194 | 0.00256 |
| ref4 | bushes_left_lower | [removed] | 4 | 8.89 / 13.02 / 14.78 | 0.01187 | 0.01347 |
| ref4 | midground_valley | [removed] | 11 | 1.59 / 2.25 / 3.1 | 0.00206 | 0.00283 |
| ref4 | foreground_right_bush | [removed] | 8 | 6.48 / 7.46 / 8.64 | 0.0068 | 0.00788 |

| Image | Row-band median R (px), top to bottom | n per band |
|---|---|---|
| ref1 | [None, 5.69, 1.42, 2.56, 0.2, 1.06, 1.18, 1.69, 0.9, 2.19] | [0, 6, 9, 6, 8, 1, 4, 1, 1, 1] |
| ref2 | [None, 13.99, None, None, 1.67, 3.21, 1.94, 4.42, 6.48, 7.96] | [0, 4, 0, 0, 4, 10, 5, 9, 9, 4] |
| ref3 | [None, None, 8.68, 1.54, 1.99, 4.2, 2.84, 3.12, 4.47, None] | [0, 0, 4, 7, 18, 6, 6, 16, 9, 0] |
| ref4 | [1.76, 3.34, 2.7, 2.35, 1.83, 7.31, 0.0, 0.89, None, None] | [6, 5, 6, 6, 10, 11, 8, 6, 0, 0] |

#### dof_agg_finfocus.json (floors floors_infocus.json; min step 0.06)

| Image | Region | Box | n | R p25 / median / p75 | R/H median | R/H p75 |
|---|---|---|---|---|---|---|
| ref1 | house_facade | [removed] | 19 | 0.0 / 0.2 / 0.93 | 0.00018 | 0.00083 |
| ref1 | background_trees_left | [removed] | 8 | 2.51 / 3.56 / 5.35 | 0.0032 | 0.0048 |
| ref1 | background_trees_right | [removed] | 6 | 3.62 / 4.23 / 4.32 | 0.0038 | 0.00388 |
| ref1 | foreground_meadow | [removed] | 2 | 0.52 / 1.03 / 1.54 | 0.00092 | 0.00139 |
| ref2 | castle | [removed] | 12 | 0.2 / 0.4 / 6.32 | 0.00036 | 0.00565 |
| ref2 | sky_top_band | [removed] | 6 | 10.25 / 13.78 / 15.8 | 0.01232 | 0.01412 |
| ref2 | trees_bottom | [removed] | 22 | 4.06 / 5.26 / 6.69 | 0.0047 | 0.00598 |
| ref2 | trees_mid_sides | [removed] | 10 | 0.0 / 0.95 / 2.38 | 0.00085 | 0.00213 |
| ref3 | canopy_top_left | [removed] | 6 | 8.33 / 8.55 / 8.83 | 0.00764 | 0.00789 |
| ref3 | arch_vista | [removed] | 7 | 0.0 / 0.2 / 2.23 | 0.00018 | 0.00199 |
| ref3 | pond_and_banks | [removed] | 23 | 1.21 / 2.26 / 4.26 | 0.00202 | 0.0038 |
| ref3 | foreground_bottom | [removed] | 10 | 3.51 / 4.14 / 7.53 | 0.0037 | 0.00673 |
| ref3 | foreground_left_reeds | [removed] | 9 | 2.57 / 3.65 / 8.09 | 0.00327 | 0.00723 |
| ref4 | castle | [removed] | 7 | 0.0 / 0.19 / 2.04 | 0.00017 | 0.00186 |
| ref4 | bushes_left_upper | [removed] | 13 | 1.75 / 2.0 / 2.73 | 0.00182 | 0.00249 |
| ref4 | bushes_left_lower | [removed] | 5 | 1.86 / 11.27 / 14.78 | 0.01027 | 0.01347 |
| ref4 | midground_valley | [removed] | 12 | 1.48 / 2.27 / 3.08 | 0.00207 | 0.00281 |
| ref4 | foreground_right_bush | [removed] | 12 | 6.6 / 8.82 / 18.04 | 0.00804 | 0.01645 |

| Image | Row-band median R (px), top to bottom | n per band |
|---|---|---|
| ref1 | [None, 4.84, 1.67, 2.57, 0.2, 0.71, 0.87, 1.57, 0.0, 2.06] | [0, 9, 11, 7, 8, 1, 4, 1, 1, 1] |
| ref2 | [None, 13.78, None, 0.19, 0.4, 2.35, 0.2, 3.84, 6.1, 5.69] | [0, 6, 0, 1, 6, 10, 5, 9, 9, 5] |
| ref3 | [7.17, 9.21, 8.55, 0.0, 0.73, 3.44, 1.21, 2.79, 4.08, None] | [1, 1, 4, 7, 22, 7, 8, 18, 11, 0] |
| ref4 | [1.57, 3.31, 2.6, 2.23, 1.66, 6.89, 0.19, 1.6, 25.03, None] | [6, 5, 6, 6, 10, 12, 9, 7, 4, 0] |

#### dof_agg_finfocus_step015.json (floors floors_infocus.json; min step 0.15)

| Image | Region | Box | n | R p25 / median / p75 | R/H median | R/H p75 |
|---|---|---|---|---|---|---|
| ref1 | house_facade | [removed] | 19 | 0.0 / 0.2 / 0.93 | 0.00018 | 0.00083 |
| ref1 | background_trees_left | [removed] | 6 | 2.39 / 3.02 / 3.61 | 0.00271 | 0.00324 |
| ref1 | background_trees_right | [removed] | 4 | 3.24 / 3.8 / 7.38 | 0.00341 | 0.00662 |
| ref1 | foreground_meadow | [removed] | 2 | 0.52 / 1.03 / 1.54 | 0.00092 | 0.00139 |
| ref2 | castle | [removed] | 9 | 0.2 / 0.2 / 5.35 | 0.00018 | 0.00478 |
| ref2 | sky_top_band | [removed] | 4 | 11.36 / 13.78 / 14.73 | 0.01232 | 0.01317 |
| ref2 | trees_bottom | [removed] | 21 | 4.12 / 5.63 / 6.88 | 0.00503 | 0.00615 |
| ref2 | trees_mid_sides | [removed] | 9 | 0.0 / 0.19 / 2.19 | 0.00017 | 0.00196 |
| ref3 | canopy_top_left | [removed] | 4 | 8.33 / 8.55 / 8.78 | 0.00764 | 0.00785 |
| ref3 | arch_vista | [removed] | 7 | 0.0 / 0.2 / 2.23 | 0.00018 | 0.00199 |
| ref3 | pond_and_banks | [removed] | 22 | 1.31 / 2.64 / 4.38 | 0.00236 | 0.00392 |
| ref3 | foreground_bottom | [removed] | 8 | 3.84 / 4.92 / 8.21 | 0.00439 | 0.00733 |
| ref3 | foreground_left_reeds | [removed] | 6 | 3.55 / 5.87 / 8.46 | 0.00525 | 0.00756 |
| ref4 | castle | [removed] | 7 | 0.0 / 0.19 / 2.04 | 0.00017 | 0.00186 |
| ref4 | bushes_left_upper | [removed] | 13 | 1.75 / 2.0 / 2.73 | 0.00182 | 0.00249 |
| ref4 | bushes_left_lower | [removed] | 4 | 8.85 / 13.02 / 14.78 | 0.01187 | 0.01347 |
| ref4 | midground_valley | [removed] | 11 | 1.4 / 2.12 / 3.03 | 0.00194 | 0.00276 |
| ref4 | foreground_right_bush | [removed] | 8 | 6.47 / 7.39 / 8.58 | 0.00674 | 0.00782 |

| Image | Row-band median R (px), top to bottom | n per band |
|---|---|---|
| ref1 | [None, 5.63, 1.21, 2.45, 0.2, 0.71, 0.87, 1.57, 0.0, 2.06] | [0, 6, 9, 6, 8, 1, 4, 1, 1, 1] |
| ref2 | [None, 13.78, None, None, 0.1, 2.35, 0.2, 3.84, 6.1, 7.69] | [0, 4, 0, 0, 4, 10, 5, 9, 9, 4] |
| ref3 | [None, None, 8.55, 0.0, 1.31, 3.98, 2.4, 2.79, 4.21, None] | [0, 0, 4, 7, 18, 6, 6, 16, 9, 0] |
| ref4 | [1.57, 3.31, 2.6, 2.23, 1.66, 7.24, 0.09, 0.8, None, None] | [6, 5, 6, 6, 10, 11, 8, 6, 0, 0] |

### T6 hand-picked edges (E1, floor 0)

| Image | Edge | Kind | sigma_total | R disc | R/H | r2 | line rms | step | Accepted (r2 >= 0.97, line rms <= max(1, 0.35 sigma)) |
|---|---|---|---|---|---|---|---|---|---|
| ref1 | chimney left edge vs sky | infocus | 1.298 | 2.348 | 0.00211 | 0.9988 | 1.045 | -0.1297 | no |
| ref1 | tower right edge vs dark trees | infocus | 2.415 | 4.291 | 0.00385 | 0.9991 | 2.76 | 0.0631 | no |
| ref1 | eave line: roof above, plaster below | infocus | 0.887 | 1.651 | 0.00148 | 0.9778 | 0.717 | 0.2593 | yes |
| ref1 | toolbar camera button body left edge | ui_pipeline | 0.685 | 1.234 | 0.00111 | 0.9995 | 0.582 | 0.1403 | yes |
| ref2 | left tower body, left edge vs background | infocus | 1.111 | 1.901 | 0.0017 | 0.9911 | 0.689 | 0.1553 | yes |
| ref2 | left tower body, right edge vs background | infocus | 0.957 | 1.719 | 0.00154 | 0.9349 | 1.514 | -0.0771 | no |
| ref2 | far hill crest vs bokeh band (left) | defocus_far | 8.539 | 16.016 | 0.01431 | 0.9803 | 2.861 | 0.1039 | yes |
| ref2 | far hill crest vs bokeh band (right) | defocus_far | 4.429 | 8.852 | 0.00791 | 0.64 | 3.326 | 0.0266 | no |
| ref3 | toolbar camera body left edge | ui_pipeline | 0.571 | 1.061 | 0.00095 | 0.9944 | 0.319 | 0.1406 | yes |
| ref3 | toolbar camera body bottom edge | ui_pipeline | 0.622 | 1.15 | 0.00103 | 0.9993 | 0.301 | 0.1408 | yes |
| ref3 | lily pad lower edge vs dark water (focal region) | infocus | 1.006 | 2.211 | 0.00198 | 0.6769 | 3.274 | -0.0261 | no |
| ref3 | mid-ground trunk left edge vs hazy background | midground | 0.565 | 1.072 | 0.00096 | 0.9544 | 0.291 | 0.2672 | no |
| ref3 | near reed bundle left edge (foreground) | defocus_near | 1.946 | 3.581 | 0.0032 | 0.9977 | 0.808 | -0.3503 | yes |
| ref3 | near reed bundle right edge (foreground) | defocus_near | 5.024 | 9.121 | 0.00815 | 0.9956 | 3.188 | 0.3685 | no |
| ref4 | tower left edge vs bright background | infocus | 1.768 | 3.142 | 0.00286 | 0.9986 | 1.987 | 0.3869 | no |
| ref4 | cliff base vs snow ground | defocus_mid | 5.775 | 10.93 | 0.00996 | 0.9925 | 2.522 | 0.7685 | no |
| ref4 | toolbar camera button body left edge | ui_pipeline | 0.896 | 1.57 | 0.00143 | 0.9968 | 1.11 | 0.1168 | no |
| ref4 | foreground bush left boundary vs dark cliff | defocus_near | 5.605 | 9.985 | 0.0091 | 0.9981 | 1.761 | -0.5728 | yes |

### T7 DoF cap rule per edge-selection variant (dof_cap.json)

| Variant | Near-field region medians, min-max (R/H) | Frame cap by the rule | Far/mid max (R/H) | Far default by the rule | Far rule if ref1 background counted |
|---|---|---|---|---|---|
| in-focus floor, |step| >= 0.15 (main) | 0.00439-0.01187 | 0.004 | 0.00194 | 0.002 | 0.003 |
| pipeline floor 0.65 px, |step| >= 0.15 | 0.00459-0.01187 | 0.004 | 0.00206 | 0.002 | 0.003 |
| in-focus floor, |step| >= 0.06 | 0.00327-0.01027 | 0.003 | 0.00207 | 0.002 | 0.004 |
| pipeline floor 0.65 px, |step| >= 0.06 | 0.00347-0.01027 | 0.003 | 0.00218 | 0.002 | 0.004 |

Proposed frame cap (lowest over variants): 0.003 (range over variants [0.003, 0.004]); far-field default: 0.002 (range [0.002, 0.002]). Pooled near-field edges: n 30, median 0.00737; median of region medians 0.00674. Owner sweep points: [0.002, 0.003, 0.004, 0.007].

### T8 eye-level and builder regions, main variant (in-focus floor, |step| >= 0.15)

R sorted in px. Interval: distribution-free order-statistic interval for the median (order statistics k and n+1-k, coverage = 1 - 2 P(Bin(n, 1/2) <= k-1)). "Not resolved": median R < 2 px, below what E1 resolves. "Floor region": the image's in-focus floor was taken from this region, so its median is near 0 by construction.

| Group | Image | Region | Box | n | R sorted (px) | Median R/H | Interval R/H (order stats; coverage) | Flags | Median R/H in the other variants |
|---|---|---|---|---|---|---|---|---|---|
| eye_level_near_field | ref3 | canopy_top_left | [removed] | 4 | [8.33, 8.33, 8.76, 8.85] | 0.00764 | 0.00744-0.00791 (1st-4th; 0.875) | - | 0.00775 / 0.00764 / 0.00775 |
| eye_level_near_field | ref3 | foreground_left_reeds | [removed] | 6 | [2.57, 3.51, 3.65, 8.09, 8.59, 11.04] | 0.00525 | 0.0023-0.00987 (1st-6th; 0.9688) | - | 0.00542 / 0.00327 / 0.00347 |
| eye_level_near_field | ref3 | foreground_bottom | [removed] | 8 | [3.05, 3.24, 4.04, 4.21, 5.63, 8.17, 8.33, 20.8] | 0.00439 | 0.0029-0.00744 (2nd-7th; 0.9297) | - | 0.00459 / 0.0037 / 0.00393 |
| eye_level_near_field | ref4 | foreground_right_bush | [removed] | 8 | [0.0, 6.23, 6.54, 6.61, 8.17, 8.33, 9.31, 11.49] | 0.00674 | 0.00568-0.00849 (2nd-7th; 0.9297) | - | 0.0068 / 0.00804 / 0.00808 |
| eye_level_near_field | ref4 | bushes_left_lower | [removed] | 4 | [1.6, 11.27, 14.78, 14.78] | 0.01187 | 0.00146-0.01347 (1st-4th; 0.875) | - | 0.01187 / 0.01027 / 0.01027 |
| eye_level_far_mid_field | ref3 | arch_vista | [removed] | 7 | [0.0, 0.0, 0.0, 0.2, 2.08, 2.37, 3.84] | 0.00018 | - | not resolved, floor region | 0.00143 / 0.00018 / 0.00143 |
| eye_level_far_mid_field | ref4 | castle | [removed] | 7 | [0.0, 0.0, 0.0, 0.19, 1.21, 2.87, 3.31] | 0.00017 | - | not resolved, floor region | 0.00074 / 0.00017 / 0.00074 |
| eye_level_far_mid_field | ref4 | midground_valley | [removed] | 11 | [0.0, 0.2, 1.22, 1.57, 1.59, 2.12, 2.42, 2.79, 3.27, 5.92, 7.24] | 0.00194 | - | - | 0.00206 / 0.00207 / 0.00218 |
| eye_level_far_mid_field | ref4 | bushes_left_upper | [removed] | 13 | [0.0, 0.91, 1.55, 1.75, 1.84, 1.9, 2.0, 2.17, 2.47, 2.73, 3.08, 3.84, 5.46] | 0.00182 | - | - | 0.00194 / 0.00182 / 0.00194 |
| eye_level_focal_region | ref3 | pond_and_banks | [removed] | 22 | [0.0, 0.0, 1.06, 1.1, 1.13, 1.28, 1.38, 1.51, 1.54, 1.94, 2.26, 3.02, 3.21, 3.44, 3.65, 4.0, 4.51, 4.65, 4.89, 5.35, 7.17, 9.21] | 0.00236 | - | - | 0.00267 / 0.00202 / 0.00239 |
| ref1_low_builder_background | ref1 | background_trees_left | [removed] | 6 | [0.75, 2.32, 2.57, 3.48, 3.65, 9.88] | 0.00271 | - | - | 0.00279 / 0.0032 / 0.00326 |
| ref1_low_builder_background | ref1 | background_trees_right | [removed] | 4 | [2.62, 3.44, 4.16, 17.01] | 0.00341 | - | - | 0.00345 / 0.0038 / 0.00383 |
| ref1_low_builder_focal_region | ref1 | house_facade | [removed] | 19 | [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.2, 0.2, 0.2, 0.2, 0.59, 0.69, 0.71, 1.15, 1.22, 1.57, 1.67, 2.35] | 0.00018 | - | not resolved, floor region | 0.00069 / 0.00018 / 0.00069 |
| ref2_tilt_shift | ref2 | sky_top_band | [removed] | 4 | [5.35, 13.37, 14.2, 16.34] | 0.01232 | - | - | 0.0125 / 0.01232 / 0.0125 |
| ref2_tilt_shift | ref2 | trees_bottom | [removed] | 21 | [3.65, 3.8, 3.84, 3.84, 3.96, 4.12, 4.47, 4.65, 4.75, 4.89, 5.63, 5.69, 5.86, 6.1, 6.1, 6.88, 7.54, 8.0, 8.09, 9.69, 10.19] | 0.00503 | - | - | 0.0054 / 0.0047 / 0.00509 |
| ref2_tilt_shift | ref2 | castle | [removed] | 9 | [0.0, 0.0, 0.2, 0.2, 0.2, 0.6, 5.35, 14.2, 16.34] | 0.00018 | - | not resolved, floor region | 0.00154 / 0.00036 / 0.00194 |

Other variants in order: pipeline floor with |step| >= 0.15; in-focus floor with |step| >= 0.06; pipeline floor with |step| >= 0.06.

### T9 thin-lens consequences (dof_cap.json "thin_lens"; r(d)/H = a |1 - s/d|)

| a (far asymptote, R/H) | Cap C (R/H) | Near depth d/s where r reaches C |
|---|---|---|
| 0.001 | 0.002 | 0.333 |
| 0.001 | 0.003 | 0.25 |
| 0.001 | 0.004 | 0.2 |
| 0.002 | 0.003 | 0.4 |
| 0.002 | 0.004 | 0.333 |

| a | Height (px) | 0.5 px as R/H | Focus s / character depth keeping the character <= 0.5 px |
|---|---|---|---|
| 0.001 | 1080 | 0.000463 | 0.537-1.463 |
| 0.001 | 2160 | 0.000231 | 0.769-1.231 |
| 0.002 | 1080 | 0.000463 | 0.769-1.231 |
| 0.002 | 2160 | 0.000231 | 0.884-1.116 |

| a | Height (px) | Far asymptote (px) | Asymptote <= 0.5 px (needed by rev 3 AD-1 (iii) first-person and vista rule, <= 0.5 px at all depths >= 2 m)? | 0.5 px exceeded beyond d / s = |
|---|---|---|---|---|
| 0.001 | 1080 | 1.08 | no | 1.862 |
| 0.001 | 2160 | 2.16 | no | 1.301 |
| 0.002 | 1080 | 2.16 | no | 1.301 |
| 0.002 | 2160 | 4.32 | no | 1.131 |

With the focus on the character (s = character depth), the far field reaches these fractions of a: d = 1.5 s: 0.333; d = 2 s: 0.5; d = 4 s: 0.75; d = 10 s: 0.9.

### T10 threshold and box sensitivity: emitters (ref2), petals (ref1), flakes (ref4)

| Emitters: C min | L min | n | Frame share (%) | Hue of mean (deg) | Warm points (45-100 deg) |
|---|---|---|---|---|---|
| 0.02 | 0.25 | 4996 | 0.2237 | 347.8 | 0 |
| 0.02 | 0.3 | 4354 | 0.195 | 348.2 | 0 |
| 0.02 | 0.35 | 3530 | 0.1581 | 348.4 | 0 |
| 0.03 | 0.25 | 2179 | 0.0976 | 353.3 | 0 |
| 0.03 | 0.3 | 1970 | 0.0882 | 353.1 | 0 |
| 0.03 | 0.35 | 1655 | 0.0741 | 353.0 | 0 |
| 0.04 | 0.25 | 471 | 0.0211 | 355.9 | 0 |
| 0.04 | 0.3 | 440 | 0.0197 | 356.0 | 0 |
| 0.04 | 0.35 | 353 | 0.0158 | 355.7 | 0 |

| Petals: box | Hue lower bound | Lit L min | Shade L max | n lit / n shade | Hue shift (deg) | Shade / lit Y | db |
|---|---|---|---|---|---|---|---|
| [removed] | 330 | 0.62 | 0.52 | 3719 / 5148 | -17.5 | 0.249 | -0.0257 |
| [removed] | 330 | 0.62 | 0.52 | 1321 / 2579 | -30.2 | 0.272 | -0.0403 |
| [removed] | 340 | 0.62 | 0.52 | 3719 / 5025 | -16.5 | 0.249 | -0.0249 |
| [removed] | 345 | 0.62 | 0.52 | 3704 / 4837 | -15.4 | 0.25 | -0.024 |
| [removed] | 345 | 0.62 | 0.52 | 1321 / 2422 | -28.3 | 0.28 | -0.0388 |
| [removed] | 330 | 0.65 | 0.5 | 3055 / 4614 | -18.3 | 0.221 | -0.0273 |

| Flakes: case | Box | n | Per megapixel | d_eq p10 / p50 / p90 (px) | C median | Hue median |
|---|---|---|---|---|---|---|
| main (box from x [removed]) | [removed] | 30 | 125.0 | [3.91, 7.14, 9.15] | 0.0214 | 290.5 |
| original_box | [removed] | 48 | 187.5 | [3.06, 5.41, 8.88] | 0.0217 | 281.0 |
| original_box_ring_filter | [removed] | 39 | 152.3 | [3.19, 5.64, 8.85] | 0.0212 | 287.6 |
| main_box_ring_filter | [removed] | 29 | 120.8 | [3.91, 7.05, 9.27] | 0.0212 | 291.3 |

First-version box: 18 of its detections lie at x < [removed].

### 4.1 Reading the band comparison

"Method uncertainty" below is the spread between three estimates of the same statistic: this
study at 1920 px, the check's independent code at 1920 px (`check-colour/out/compare.txt`
[MEAS CC]) and the native-resolution value (T1, brackets). The two 1920-px pipelines differ by at
most 0.0011 on the hue window and 0.00013 on the tercile b; the native values differ more. A
result is "at the band edge" when the estimates straddle the band limit or miss it by no more
than their own spread.

- **Luminance (clear-day bands; ref1 and ref3 only):** both daylight references in class are
  brighter in the mid-tones than R-VA's store shots.
  - Luma p50: ref1 131.0 and ref3 142.4, against a band of 73–126.
  - Luma p1: ref3 47.5 is above 26–43; ref1 27.0 is inside.
  - Luma p99: ref1 206.4 is inside; ref3 199.1 is below the band's 203.
  - Clipping is essentially zero: clipped white is at most 0.00001 of pixels in any image.
  - ref4 is out of class (falling snow, §3): its p50 166.4, p1 47.0 and p99 239.9 are reported
    for information only.
- **Chroma (ref1 and ref3):**
  - The median sits above the band for the golden autumn ref1 (0.0763) and inside it for ref3
    (0.0456).
  - The p99 sits inside for ref1 (0.1150) and below the band for ref3 (0.0755).
  - Out of class: ref4's median 0.0232 and p99 0.0856.
- **Contrast structure:** fine ÷ global (0.128–0.169) and mid ÷ fine (1.79–2.29) are inside both
  "all" bands for all four images.
- **Hue windows:**
  - ref1 0.7495 against 0.79–0.96: a clear miss (−0.04).
  - ref3 0.7877: a narrow miss (−0.0023). All three estimates are below 0.79 (native 0.7850,
    check 0.7888).
  - ref4 0.5991 against ≥ 0.60 (winter-day band): at the band edge, within method uncertainty.
    The estimates straddle the limit (native 0.5975, check 0.6001).
  - ref2, the night image, is inside at 0.9988.
- **Lit − shadow tercile b:**
  - Positive in all three day images (ref1 0.0338, ref3 0.0177, ref4 0.0333), so P3's sign flag
    would not fire.
  - ref1 0.0338 against the band floor 0.034: at the band edge. All three estimates are below the
    floor (native 0.0334, check 0.0339), but only by 0.0001–0.0006, the same size as their own
    spread (0.0005). ref3 0.0177 is clearly below. ref4 is out of class.
- **Frame-edge sharpness (builder bands; added after CC-3):**
  - ref1 (builder default): top 0.051 against 0.56–0.74, bottom 0.720 inside. ref1's top row
    band (rows 0–111) is 97.3 % sky by the sky filter, and its 1-px gradient RMS is 0.0060
    against 0.0272 for the whole frame [MEAS R-OI, `scripts/topband.py`]. A nearly textureless
    sky reads as unsharp whatever the depth of field, so this miss is confounded by content and
    says nothing about the builder default [INF R-OI].
  - ref2 (diorama strength): top 0.098 against 0.15–0.30, bottom 0.186 inside. ref2's top band
    is defocused tree tops and bokeh, with 0 % sky (gradient RMS 0.0047 against 0.0233 for the
    frame). So ref2 blurs its top edge more strongly than the diorama band allows. This is
    evidence that the band's lower edge may be too high: an input to the M5 sweep (C33), not a
    target. ref2's source is not stated.
  - These are the only band data on builder-view tilt strength in this study (ref3 and ref4 are
    eye level and have no builder band).
- **Timelapse phase bands:**
  - The eye-level day images (ref3, ref4) are brighter (L p50 0.645 and 0.718, against
    0.50–0.60) and less chromatic (C p50 0.045 and 0.023, against 0.05–0.06) than the timelapse.
  - ref1, against the builder-day band: L p50 0.620 is below 0.65–0.70 and C p50 0.0758 is above
    0.06–0.07. (The first version also compared ref1 with the eye-level band; see §3.)
  - The night image ref2 is not the timelapse's night: its chromatic pixels lie 99.93 % at hue
    180–240° (teal), with 0 % at 240–300°. Its L p50 0.389 is above 0.30–0.35 and its C p50 0.053
    is below 0.14–0.15. It has no warm points: its emitters are pink-red, hue 348–356° depending
    on the threshold, outside §3.4's warm-point window of 45–100° (§5.5).


## 5. Shading measurements (a)–(f), (h) [MEAS R-OI]

**Patch coordinates.** Every box was in `patches.json`, which is left out of the repository
(ruling R-F12; see the README).

- Boxes were picked by eye on crops with tick marks and checked on overlays
  (`view/patches_refN.png`, scratch).
- Lit and shade boxes that first came out inverted (P3, P12) were re-chosen from a 40-px
  median-lightness grid.
- **Revision (CC-2, CC-6):** boxes that the independent check found on mixed material were
  re-picked on clean material and checked on new scratch views (`view/fix/`), with candidate
  boxes probed by `scripts/boxprobe.py`: P1, P7, P8, P9 and P12, the foliage boxes F1 and F7, and
  A2's near box. A1 was dropped (§5.4). Where a result depends on the box, `patches.json` lists
  alternative boxes ("variants") and T4 gives the range over them.
- Results are in `out/shading.json`. The pair table is T4 above.
- Y is linear Rec. 709 luminance of the decoded display values, a relative value, not scene
  luminance.

### 5.1 (a) Lit vs shade pairs

- **Shade ÷ lit Y for the same material in daylight (P1–P10):**
  - from 0.164 (P2, roof tiles inside the tower's cast shadow) to 0.658 (P5, canopy
    self-shadow);
  - 0.208 for the tower plaster's turned-away side (P1; 0.208–0.214 over its box variants);
  - 0.24–0.26 for meadow grass (P3, P4); 0.41 for the peach canopy interior (P6);
  - 0.485 for ref3's grass in tree shade (P7; 0.439–0.485 by box) and 0.404 for ref3's shaded
    canopy interior (P8; 0.39–0.45 by box);
  - ref4 (out of class for the clear-day band, §3): 0.353 for snow in the cast-shadow band core
    (P9; 0.353–0.427 over the band-core boxes) and 0.293 for orange foliage (P10).
- **Against ADR 0023's clear-day band of 0.21–0.76 (ref1 and ref3 pairs):** P2 (0.164) is below
  it, and P1 (0.208–0.214) sits at its lower edge. Every other pair is inside. The first version
  also reported P8 above the band (0.827); that was a mixed box (24.3 % dark background and
  75.7 % leaves as bright as the lit box [MEAS CC]; its L p5–p95 is 0.325–0.786 [MEAS R-OI,
  `boxprobe.py`]) and is retracted (CC-2).
- **Shade gets darker and less chromatic, and loses yellow:**
  - The chroma ratio is 0.155–0.883 in 8 of the 10 day pairs.
  - db is negative in the same 8 pairs (P1–P4, P6, P7, P9, P10: −0.009 to −0.064).
  - The two exceptions are canopy self-shadow (P5: C ratio 1.19, db +0.013; P8: 1.42, +0.015),
    where the shaded leaves are more chromatic than the lit ones.
- **No shadow turns visibly blue or purple:**
  - The roof-tile shadow is near neutral (C 0.0097, from 0.0627 lit). Its hue (207°) is
    undefined at that chroma.
  - The snow's cast shadow (P9, band core) is near neutral: C 0.0074, OKLab (a, b) = (+0.006,
    −0.0045). The lit snow is warm (b +0.023), and the shadow loses that yellow (db −0.028). Its
    chroma is well below the ΔE_OK 0.02 that ADR 0023's AD-7 (iv) uses as "near", so the
    shadow reads as neutral grey with at most a trace of cool [INF R-OI]. Its hue is undefined.
  - ref3's grass shade turns 22° bluer (201 → 223°; 22–30° over its box variants) at a chroma
    ratio of 0.88. This is the one clear cool drift, and it sits in a scene whose whole palette is
    blue-green.
- **Pink petals in ref1's meadow (`out/petals.json`, T10):** petals in shade are less yellow than
  petals in sun: −17.5° in the main box, **−15.4° to −30.2° over six box and threshold
  variants; the sign is robust**.
  - Main box [removed]; petal pixels have C ≥ 0.04 and hue 330–50°. Lavender spikes in
    the box's left part move the value (the box from x [removed] gives −30.2°).
  - Lit set (L ≥ 0.62, n 3,719): hue 35.2°; shade set (L ≤ 0.52, n 5,148): hue 17.7°. Shade ÷
    lit Y is 0.249 (0.221–0.280 over the variants) and db −0.026 (−0.024 to −0.040).
  - This is the mauve look of shaded petals [OBS R-OI, ref1, region removed].
  - [ASSUMPTION R-OI]: the lit and shaded petals share an albedo. Check by tracking single flowers
    across a sun edge in a frame where one petal spans it.

### 5.2 (b) Foliage ramps and rim light

Ramps are OKLCh by lightness decile, measured over foliage pixels in a box (`foliage_ramps` in
`out/shading.json`).

- **ref1's trees: chroma grows with lightness, and the lit side turns more yellow.**
  - The green tree (F1, [removed], now without the peach foliage at x ≥ [removed]) goes from
    C 0.031 at the darkest decile to 0.090 at the lightest, a ratio of 2.95. Its hue moves from
    73° to 89°.
  - The backlit-looking crown (F2, [removed]) goes from a dark, warm brown interior
    (hue 16°, C 0.020) to a golden lit side (hue 57°, C 0.095), a ratio of 4.7.
- **Highlights desaturate:**
  - The peach bush (F3) peaks at C 0.108 in decile 5 and falls to 0.093 at the top.
  - ref4's snow-dusted trees (F6) peak at 0.045 in decile 4 and fall to 0.014 where the snow is.
- **ref3's canopies are flat in chroma** (F4: C about 0.045, 0.038 at the top decile), with hue
  172–183° (F4) and 182–211° (F5, rising with lightness).
- **ref2's clumps rise 2.0–2.3× in chroma** at a nearly constant hue of 206–210° (F7, now on the
  clumps left of the castle, [removed], instead of a box that was two-thirds castle; F8).
- **Rim light: inconclusive [MEAS R-OI].** Silhouette pixels blend with the sky (edge hues
  278–337°), so this measure cannot separate a rim term from blending.

### 5.3 (c) Sky gradients

- **ref1 (K1):** flat over 100 px. L is 0.61–0.62, C 0.092–0.097 and hue 270°.
- **ref4 (K2):** the sky gets slightly brighter and paler toward the horizon over 42 px. L goes
  from 0.781 to 0.799, C from 0.084 to 0.074, and the hue stays at 255°.
- **ref3:**
  - The top sky (K3) has L about 0.80, C 0.075–0.081 and hue 245–248°.
  - The sky through the arch near the horizon (K4) has L 0.845–0.855, C 0.045–0.048 and hue
    241–243°.
  - So the horizon is brighter by about 0.045 L and paler by about 0.03 C.

### 5.4 (d) Aerial perspective

- **A1 (distant trunks) is dropped (CC-2).** Its far box was mostly haze and far ground
  (L p5–p95 0.40–0.71, against 0.34–0.36 for the near trunk [MEAS R-OI, `boxprobe.py`]), not
  trunk. No clean replacement exists: the distant trunks seen through
  the arch are 6–20 px wide and blend with the haze, or have a paler pink-beige bark than the
  near trunk [MEAS R-OI, `scripts/boxprobe.py`; OBS R-OI, ref3, region removed]. The first
  version's "lift of 0.207 L" is withdrawn.
- **ref3, distant canopy (A2):** the distant lit canopy through the arch is 41° bluer (219°
  against 178°) than a near lit leaf mass. Chroma is similar (0.045 against 0.039). The near box
  now sits on one clean lit leaf mass (the P8 lit box); the first version's near box straddled a
  lit and a shaded mass and gave 39°.
- **ref3's sky (K3, K4):** the horizon sky is brighter and paler than the top sky (§5.3), the
  direction aerial perspective takes.
- **What this implies:** the scene is a glade, so the depth range is short. A2 and K3/K4
  suggest aerial perspective used as a strong, short-range depth cue at eye level [INF R-OI].
  One canopy pair and one sky profile are thin evidence; the owner judges the strength.
- **ref2 (A4): mixed material, hue only.** The near box is a lit clump top, the mid box leafless
  trees beside the castle and the far box hill surface. All three share a hue of about 208°.
  This shows only that ref2's grade holds one hue at every depth; it is not a same-material test
  of aerial perspective.
- **ref4 (A5):** the far trees are darker (L 0.72 against 0.91) and lower in chroma (ratio 0.60).
  This is inconclusive, because snow cover differs between the two boxes.

### 5.5 (e) ref2's emissive windows and bokeh

- **Emitter definition:** pixels outside the teal hue field (150–260°) with C ≥ C_min and
  L ≥ L_min.
- **Emitter extent depends on the threshold (T10, CC-7):** 0.0158–0.224 % of the frame over
  C_min 0.02–0.04 and L_min 0.25–0.35. At the first version's thresholds (C ≥ 0.04, L ≥ 0.30) it
  is 440 px or 0.0197 %; at C ≥ 0.03 it is 0.088 %; at C ≥ 0.02 it is 0.195 %. The core at
  C ≥ 0.04, L ≥ 0.45 is 0.0117 %, and 97 % of the C ≥ 0.04 pixels lie inside the castle box.
- **Emitter colour (C ≥ 0.04, L ≥ 0.30):**
  - mean L 0.448 (p90 0.523), median C 0.043
  - hue of the mean 356° (p10–p90 −12.9° to +3.5°); 348–356° over all nine thresholds
  - sRGB mean about (106, 75, 86)
  - So the emitters are dim, low-chroma pink-red lights. Their hue lies outside §3.4's
    warm-point window (45–100°) at every threshold tested, so warm points are 0 at every
    threshold. Whether pink counts as "warm" in P3's plain-language sense is the owner's call.
- **The teal field:** C p99 is 0.0777.
- **Bokeh:** 25 round soft discs were found in the top band (rows [removed]).
  - Method: local maxima of a difference of Gaussians, with the radius taken at half-maximum of
    the radial profile.
  - Radius median 26.5 px (p5–p95 21.5–30.5, maximum 33.5), so the median R/H is 0.0237 and the
    maximum about 0.030 [DERIVED R-OI: 33.5 ÷ 1119 = 0.0299].

### 5.6 (f) Black and white points, clipping, highlight roll-off

| Image | Luma p0.1 | Luma max | Notes |
|---|---|---|---|
| ref1 | 20.9 | 221.8 | any channel at 255: 0.057 %; all channels ≥ 250: 0 |
| ref2 | 15.4 | 199.6 | any channel at 0: 3.94 % (the teal grade crushes red) |
| ref3 | 38.2 | 225.4 | |
| ref4 | 33.4 | 254.4 | all channels ≥ 250: 0.0005 %; any channel at 255: 0.12 % |

- **Day images roll highlights off into lower chroma:** the median chroma of the top 0.5 % of L
  is below that of the 70–80th percentile. ref1 0.0715 against 0.0868; ref3 0.037 against 0.046;
  ref4 0.011 against 0.023.
- **ref2 does the opposite** (0.078 against 0.061): its brightest pixels are emitters and teal
  highlights.
- **No black is crushed and no white is clipped beyond AD-1 (ii)'s 0.01 %**, apart from ref2's
  single-channel crush.

### 5.7 (h) Per-piece variation

**Roof tiles, ref1 (78 sunlit tiles).** Each tile's centre was picked by hand. A 9 × 5 px box was
then moved within ±3 px to the position with the least lightness spread.

- **Per-tile lightness:** L 0.659 ± 0.025 (p5–p95 0.618–0.697).
- **Per-tile chroma and hue:** C 0.062 ± 0.006, hue 107.3° ± 12.6° (p5–p95 89–129°).
- **Variation inside a tile is tiny:** L sd rms 0.0017. Between-tile variation is about 14× the
  within-tile variation (14.24 from per-tile values; the first version's 14.5 divided two
  already-rounded numbers, CC-11).
- **Both sides of that ratio are bounds, not albedo values.** The within-tile sd is a lower bound,
  because compression smooths texture. The between-tile sd includes shading from each tile's
  orientation and position on the roof, so it is an **upper bound on albedo variation**.
- **Tint looks continuous:** 5° hue bins from 85° to 135° are all populated, so the tile tint looks
  continuous rather than a few discrete variants [INF R-OI].
- **Shadow tiles (13):** L 0.363, C 0.012.

**Cottage wall: plaster, stones and quoins, ref1.** Every box is on the cottage's left wall and its
left corner (x [removed]), not on the round tower; the first version's heading said "tower" (CC-10).
All lie in one hue family, 65–74°.

- **Plaster:** L 0.849, C 0.075, hue 72.9°.
- **Quoins (7):** L 0.790 ± 0.039, C 0.101 ± 0.016, hue 69.6° ± 3.2°.
- **String course (6 segments):** L 0.788 ± 0.019, C 0.093 ± 0.009, hue 67.2° ± 2.2°.
- **Exposed stones under peeled plaster (4):** L 0.791 ± 0.009, C 0.098 ± 0.003, hue 65.4° ± 1.4°.
- **Separation is by value and chroma, not by hue:** stone is about 0.06 L darker and 0.02–0.03 C
  more chromatic than plaster [DERIVED R-OI: 0.849 − 0.790 = 0.059; 0.101 − 0.075 = 0.026].
- Two stone boxes touch a vine stem and one plaster box includes a faint peeled patch [OBS CC, `check-colour/view/b1_wall.png`];
  the values are kept as measured.

**Snow on foliage, ref4.**

- **Snow caps:** L 0.906, C 0.017, hue about 72°, a warm white.
- **Lit orange foliage:** L 0.744, C 0.085, hue 47°.
- **Shaded foliage:** L 0.518, C 0.044.
- **Sunlit ground snow:** L 0.881, C 0.024, hue 75°.

**Water, ref3.**

- **Deep centre:** L 0.378, C 0.063, hue 238°.
- **Sky reflection by the far bank:** L 0.598, C 0.044, hue 224°.
- **Near rim:** L 0.326, C 0.041.
- **Ripple highlights:** 0.51 % of water pixels, 0.097 L above their surround. They are blue
  (hue 240°, C 0.063), not white.

**Cast-shadow edge on ref1's roof** (`out/penumbra.json`). This is the tower cone's shadow,
sunward edge, at x [removed].

- Rows [removed] were measured in 5-row strips.
- The 10–90 % width has a median of 17 px (IQR 15–19, n 24), or 0.0153 H.
- That width is several times the in-focus edge spread (σ ≈ 0.8–1.3 px), so the shadow edge is
  genuinely soft. Occluder distances are unknown, so the sun's angular size cannot be derived.

**Falling snow, ref4** (`out/flakes.json`, T10). The search box is now [removed], where
the background is the dark castle and cliff.

- **Why the box moved (CC-5):** the first version's box started at x [removed]. Its left 35 px strip
  is bright snowy foliage at the castle edge, and 18 of its 48 detections lay there, most of them
  foliage highlights [MEAS CC; the 18 reproduced by `flakes.py`]. That inflated the density by about
  1.5× [DERIVED R-OI: 187.5 ÷ 125.0 = 1.50].
- **Count:** 30 flakes, 125.0 per megapixel of the box. A surround filter (reject a detection whose
  ring 9–14 px out has median L > 0.62) leaves 29, or 120.8 per megapixel. So **about 120–125
  per megapixel, n ≈ 30**, from one frame. (The same filter on the first version's box still
  leaves 39, 152.3 per megapixel, so the filter alone does not remove the strip's false
  detections.)
- **Size:** equivalent diameter p10/p50/p90 = 3.9 / 7.1 / 9.2 px, maximum 15.5 px. The median is
  0.0065 H [DERIVED R-OI: 7.14 ÷ 1097]; p10–p90 is 0.0036–0.0083 H. (The strip's detections were
  small, so the first version's median was 5.4 px.)
- **Colour:** near-neutral and slightly cool (C 0.021, hue 291°).
- **What the count misses:** flakes over bright snow are not counted.

## 6. (g) Depth of field: calibrating "subtle" [MEAS R-OI unless tagged]

### 6.1 Estimators and their validation

**E1 (edge-spread fit; `scripts/dof.py`, vectorised as `scripts/dof_fast.py`).**

- **Profile:** a straight edge segment is refined to the located edge line. Its perpendicular
  OKLab-L profile (0.25 px steps, averaged along the edge) is then fitted two ways:
  - with an erf, giving σ_total;
  - with a uniform-disc edge-spread function convolved with a Gaussian floor σ_f, giving the
    disc (CoC) radius R directly.
- **Proof of equivalence:** the vectorised path equals dof.py field-for-field on all 18
  hand-picked edges (`dof_fast.py check`: 0 differ).

**Synthetic validation.** A chart of 50 straight step edges (10 angles, ΔL 0.15–0.55) is blurred by
a disc of radius R, given a Gaussian floor, quantised to 8 bits and WebP-encoded at q80 or q50.

- The synthetic charts encode at 0.04–0.12 bpp; the references are at 0.59–0.87 bpp. So the
  synthetic compression is harsher than the references', which makes the test conservative
  [MEAS R-OI].
- **Hand-picked-edge mode** (`out/dof_validation.json`): R is recovered within −1.4 to +4.8 % at
  R = 3 px and within ±1.8 % (−1.2 to +1.8 %) at R = 5–20 px, at every floor and quality tested.
  R = 30 reads 9–11 % low because the profile is truncated.
- **Small-radius bias:** below 2 px the fit reads high (true R 0 → 0.85–1.01 px; 1 → 1.48–1.64
  px; 2 → 2.23–2.28 px), so E1 resolves R ≳ 2 px.
- **Automatic per-tile mode** (`out/dof_validation_auto.json`), at floors 0.65 and 1.3 with q80:
  - The median R is recovered within 1.3 % for R = 5, 8, 12 and 20 px.
  - R = 3 reads 3.11 px (+3.7 %) and R = 2 reads 2.23–2.26 px (+12 %).
  - True R 0 reads 0.71–0.82 px.
  - The rule: in each 64-px tile, take the strongest-gradient edge, a 24 px segment.
  - Accept it if r2 ≥ 0.97, line rms ≤ 1 px, |step| ≥ 0.06, and the profile avoids UI masks.

**E2 (gradient-ratio defocus map; Zhuo and Sim 2011).**

- It saturates near σ 5 px under WebP and under-reads strong blur.
- It is therefore used only to see where blur sits (`out/blurmap.json`), never for how much.

### 6.2 Capture floor and in-focus sharpness

- **Capture-pipeline floor:** game-UI edges were composited before encoding, so they measure the
  capture pipeline. They give σ 0.571 and 0.622 (ref3) and 0.685 (ref1); ref4's 0.896 fails the
  line-straightness rule. Pipeline floor ≈ 0.6–0.7 px.
- **Sharpest scene regions** (σ_total medians of the automatic fits):
  - ref1's house: 0.77 px
  - ref4's castle: 0.77 px
  - ref3's arch vista: 1.05 px
  - ref2's castle: 1.39 px
- **Render softness beyond the pipeline** is σ ≈ 0.41–1.23 px [DERIVED R-OI: √(0.77² − 0.65²) =
  0.41; √(1.05² − 0.65²) = 0.82; √(1.39² − 0.65²) = 1.23]. This is evidence for P1's "soft"
  image (§6 item 7).
- **Main runs:** these use each image's in-focus σ as the floor, so R measures blur in excess of
  the render's own in-focus softness. The pipeline floor of 0.65 px is a sensitivity run.
- **Consequence for the floor regions (CC-13):** the four regions above set their own image's
  floor, so their medians are near 0 by construction. They are reported below as "≤ about
  0.002 H (not resolved; floor set from these regions)", never as a value.

### 6.3 Results

T5 gives every region at both floors, with and without a silhouette filter (|ΔL| ≥ 0.15, meant to
drop soft shading gradients inside one object). T7 applies the cap rule to all four variants; T8
lists every eye-level and builder region of the main variant with n, the sorted radii and an
order-statistic interval for each near-field median. Two region boxes changed in the revision:
ref4's left bushes are split at y [removed], because the lower part is near-field foliage (R 11–15
px) and the upper part mid ground (CC-4), and ref3's top-left canopy now ends at y [removed],
because rows [removed] held three sharp trunk edges (R 0–0.6 px) that are not canopy.

| Group | Region (image) | n | CoC radius ÷ H, median (main) | Order-statistic interval (coverage) | Other variants |
|---|---|---|---|---|---|
| eye-level near field | canopy, top left (ref3) | 4 | 0.0076 | 0.0074–0.0079 (0.88) | 0.0076–0.0078 |
| eye-level near field | reeds, left foreground (ref3) | 6 | 0.0053 | 0.0023–0.0099 (0.97) | 0.0033–0.0054 |
| eye-level near field | bottom foreground (ref3) | 8 | 0.0044 | 0.0029–0.0074 (0.93) | 0.0037–0.0046 |
| eye-level near field | right foreground bush (ref4) | 8 | 0.0067 | 0.0057–0.0085 (0.93) | 0.0068–0.0081 |
| eye-level near field | left bushes, lower part (ref4) | 4 | 0.0119 | 0.0015–0.0135 (0.88) | 0.0103–0.0119 |
| eye-level mid ground, mildly soft | pond and banks (ref3) | 22 | 0.0024 | — | 0.0020–0.0027 |
| eye-level far or mid field | arch vista (ref3) | 7 | ≤ about 0.002 (not resolved; floor region) | — | ≤ 0.0014 |
| eye-level far or mid field | castle (ref4) | 7 | ≤ about 0.002 (not resolved; floor region) | — | ≤ 0.0007 |
| eye-level far or mid field | mid-ground valley (ref4) | 11 | 0.0019 (R 2.1 px, at the resolution limit) | — | 0.0021–0.0022 |
| eye-level far or mid field | left bushes, upper part (ref4) | 13 | 0.0018 (R 2.0 px, at the resolution limit) | — | 0.0018–0.0019 |
| low builder view: background | trees left / right (ref1) | 6 / 4 | 0.0027 / 0.0034 | — | 0.0028–0.0033 / 0.0035–0.0038 |
| low builder view: focal | house (ref1) | 19 | ≤ about 0.002 (not resolved; floor region) | — | ≤ 0.0007 |
| tilt-shift (ref2) | top band | 4 | 0.0123 | — | 0.0123–0.0125 |
| tilt-shift (ref2) | bottom trees | 21 | 0.0050 | — | 0.0047–0.0054 |
| tilt-shift (ref2) | castle (focal) | 9 | ≤ about 0.002 (not resolved; floor region) | — | ≤ 0.0019 |

(Values rounded from T8. "Other variants" spans the three non-main variants. The interval uses
order statistics k and n+1−k with the coverage shown; T8 gives the exact radii.)

**Hand-picked edges** that pass the acceptance rule (r2 ≥ 0.97, line rms ≤ max(1, 0.35 σ)):

- ref3 near reed bundle, left edge: R 3.58 px, 0.0032 H.
- ref4 foreground bush against the dark cliff: R 9.99 px, 0.0091 H.
- ref2 far hill crest: R 16.0 px, 0.0143 H.
- ref2 bokeh discs: median R 26.5 px, 0.0237 H (maximum 33.5 px, about 0.030 H).
- One edge is relabelled: ref4's "cliff base vs snow ground" was labelled in focus when it was
  picked, but measures σ 5.8 px (it fails the straightness rule).

**Where the in-focus band sits.** Row bands with median R ≤ 2 px and n ≥ 3, main run:

| Image | In-focus rows | Share of the height |
|---|---|---|
| ref1 | 222–334, 445–557 and 668–779 | about 20–70 % |
| ref2 | 447–559 and 671–783 | about 40–70 % |
| ref3 | 335–559 (arch vista, far bank, trunks) | about 30–50 % |
| ref4 | 0–109, 438–548, 658–877 | |

- ref4's castle is sharp. The mid ground is mildly soft (about 2 px). The clear blur is in the
  near foreground (bottom right) and in the lower left bushes (box [removed]; table above). The
  row band 548–658 is not in focus.

**What the references do at eye level (ref3, ref4) [INF R-OI].**

- They focus at mid or far distance and blur only what is nearer than the focus.
- **Far and mid field:** the two resolved far/mid regions have medians of 0.0018–0.0019 H
  (R ≈ 2 px, at E1's resolution limit), and the two floor regions are not resolved. So the far
  field is **≤ about 0.002 H**, i.e. no blur E1 can resolve beyond about 2 px. Over the four
  variants the far/mid medians stay ≤ 0.0022 H.
- **Near field:** region medians are 0.0044–0.0119 H in the main variant and 0.0033–0.0119 H over
  all four. Each rests on only 4–8 edges, so each median is uncertain: for example, ref3's bottom
  foreground lies in 0.0029–0.0074 H at about 93 % coverage, and ref3's reeds (n 6) fall in two
  clusters, 2.6–3.7 px and 8.1–11.0 px, with the median between them.
- **The silhouette filter is not conservative here.** It was meant to drop soft shading gradients
  that mimic defocus, which would bias R up. In ref3's near-field boxes it dropped edges with R 0,
  2.0, 3.34 and 4.08 px, sharper than the region medians, and so raised those medians [MEAS R-OI,
  T5]. The four variants are therefore treated as equals, and the cap rule takes the lowest.
- **ref1 is counter-evidence if it counts as eye level.** ref1 is a low builder view in this
  study (§3), but it blurs its background 0.0027–0.0034 H behind a sharp house (0.0032–0.0038 H
  without the filter). If the owner regards such low views as eye level, the far field is not
  always nearly sharp, and the far rule gives 0.003–0.004 instead of 0.002 (T7).
- This is the pattern of a thin lens with a small aperture focused well beyond the camera: the
  CoC behind the focus tends to a small asymptote, while the CoC in front grows as depth falls.
- In tilt-shift (ref2), by contrast:
  - The blur rises toward the frame edges, about 2.4× more at the top than at the bottom
    [DERIVED R-OI: 13.78 ÷ 5.63 = 2.45].
  - Defocused bright points become large discs (median radius 0.0237 H, maximum about 0.030 H).

### 6.4 Proposed "subtle" cap for revision 4 [DERIVED R-OI from `out/dof_cap.json`; the owner judges at AD-8]

- **Frame cap ("subtle"): CoC radius ÷ screen height ≤ 0.003** anywhere in an eye-level frame,
  advisory.
  - Rule, per variant (T7): the largest multiple of 0.001 at or below the smallest eye-level
    near-field region median. It gives 0.004 with the silhouette filter (either floor) and 0.003
    without it (either floor). **The cap is 0.003–0.004 H depending on edge selection**; the
    proposal takes 0.003, which is at or below every eye-level near-field region median in every
    variant.
  - In pixels: 2.16 at 720p, 3.24 at 1080p, 4.32 at 1440p, 6.48 at 2160p.
  - It is about a quarter of ref2's tilt-shift top band [DERIVED R-OI: 0.003 ÷ 0.01232 = 0.24],
    and about an eighth of its median bokeh radius [DERIVED R-OI: 0.003 ÷ 0.0237 = 0.13].
- **Owner sweep (AD-8):** 0.002, 0.003 and 0.004 H, plus one calibration point at 0.007 H. The
  calibration point is the references' own near-field level (pooled near-field edges: median
  0.0074 H, n 30; the median of the five region medians is 0.0067 H; the first version's four
  region medians gave 0.0060 H [DERIVED R-OI: mean of 0.00525 and 0.00674]). It is shown only so
  the owner can see the references' level; it is not a candidate default, since it sits above the
  near-field medians the cap must stay under.
- **Far-field default: CoC radius ÷ H at depths beyond the focus ≤ 0.002**, i.e. the thin lens's
  asymptote at infinity.
  - Rule: the largest eye-level far/mid-field region median, rounded to 0.001. It gives 0.002 in
    all four variants (T7). With ref1's background counted it would give 0.003–0.004.
  - In pixels: 2.16 at 1080p. At the references' native height this is about 2 px, E1's
    resolution limit, so the default means "no resolved blur beyond the focus".
- **Character:** the CoC on the character stays ≤ 0.5 px (AD-1 (iii)), i.e. 0.000463 H at 1080p.
  The cap is 6.5× that [DERIVED R-OI: 0.003 ÷ 0.000463 = 6.48].
- **The near-field CoC needs a clamp:** a thin lens's CoC is unbounded as depth falls toward
  zero. The frame cap acts as that clamp [INF R-OI].
- **Tilt and builder bands:** the tilt stays 0 outside the builder view (AD-1 (iv)). Builder
  tilt-shift bands stay with the M5 sweep (C33). ref2's values and its top-edge sharpness miss
  (§4.1) are data points for that sweep, not targets.

**Thin-lens consequences of keeping the character sharp (CC-14; T9) [DERIVED R-OI, `dof_cap.py`].**
Model: CoC radius ÷ H is r(d) = a·|1 − s/d|, where s is the focus distance and a the asymptote
at infinity.

- **Third person focuses on the character, unlike the references.** Keeping the character
  ≤ 0.5 px forces s to within ±23 % of the character's depth at 1080p with a = 0.002 (±12 % at
  2160p; ±46 % and ±23 % with a = 0.001). The far field then rises toward a: half of a at
  d = 2s, 0.75 a at 4s and 0.9 a at 10s. So everything beyond the character is softened by up to
  a. The references show the opposite pattern: they focus at mid or far distance and keep the
  far field unresolved.
- **The far field therefore needs a limit: a ≤ 0.002 H (the far default).** If a preset is
  specified by a rather than by an f-number, this holds by construction and no separate clamp is
  needed; a preset specified by a physical aperture needs an explicit far clamp. Without the
  limit, a lens strong enough to bring the near field to the cap already at d = s/2 has a equal to
  the cap [DERIVED R-OI: r(s/2) = a·|1 − 2| = a], so the far background tends to 0.003–0.004 H,
  above every far/mid region measured in the references.
- **Where the near field reaches the cap:** with a = 0.002, at d = 0.40 s for a cap of 0.003 and
  at d = 0.33 s for 0.004. With a = 0.001, at d = 0.25 s for 0.003. In third person, things that
  near the camera are mostly foliage or wall corners the camera passes close to, so the cap
  mainly limits those [INF R-OI].
- **Rev 3's first-person rule cannot coexist with eye-level DoF.** "≤ 0.5 px at depths ≥ 2 m"
  needs a ≤ 0.5 px, about 0.000463 H at 1080p. With a = 0.002 the CoC exceeds 0.5 px beyond
  1.30 s at 1080p (1.13 s at 2160p); with a = 0.001, beyond 1.86 s at 1080p. So the first-person
  clause must change if first person gets the eye-level DoF. Vista can keep it.

**Draft text for ADR 0023 revision 4 (proposal for the lead; values advisory until the owner's
AD-8 sweep).** The owner's ruling (2026-12-16, verbatim): "eye-level blur is fine, keep it
subtle".

- **§5, third person (eye level):** "an untilted thin lens focused on the character; the
  character's CoC ≤ 0.5 px (AD-1 (iii)); CoC radius ÷ screen height ≤
  `dof.eye.coc_max_over_h` anywhere in the frame (advisory 0.003; swept at 0.002, 0.003 and
  0.004) and ≤ `dof.eye.coc_far_over_h` beyond the focus (advisory 0.002); presets set a, not an
  f-number; never tilt-shift."
- **§5, first person (eye level):** "an untilted thin lens focused at the smoothed depth under the
  screen centre; CoC ≤ 0.5 px at the focus depth; ≤ `dof.eye.coc_max_over_h` anywhere and
  ≤ `dof.eye.coc_far_over_h` beyond the focus; never tilt-shift." A fixed far focus is an
  alternative the owner can compare in the same sweep.
- **§5, vista:** unchanged, deep focus (≤ 0.5 px at depths ≥ 2 m). The ruling covers eye-level
  third and first person; whether vista presets also get the subtle DoF is the owner's call (P10
  says deep focus in vistas).
- **§5, free camera and photo mode:** unchanged.
- **AD-1 (iii):** "circle of confusion from the preset's lens parameters: vista presets at depths
  ≥ 2 m, third-person presets on the character, first-person presets at the focus depth, builder
  presets on the pivot: ≤ 0.5 px; third- and first-person presets: CoC radius ÷ screen height
  ≤ `dof.eye.coc_max_over_h` anywhere in the frame and ≤ `dof.eye.coc_far_over_h` at depths
  beyond the focus [ALLOC rev 4 from R-OI: 0.003 and 0.002, advisory; set at the first full AD-8
  review from the 0.002–0.004 sweep]".
- **AD-12:** "Per-camera DoF (§5): CoC on the character in third person, at the focus depth in
  first person, at depths ≥ 2 m in vista, in the free camera's default and in photo poses below
  θ_min: ≤ 0.5 px (AD-1 (iii)); third- and first-person presets: ≤ `dof.eye.coc_max_over_h`
  everywhere and ≤ `dof.eye.coc_far_over_h` beyond the focus; builder CoC radius ÷ screen height
  inside the preset's band".
- **C15's resolution** gains: "a subtle untilted DoF at eye level (owner ruling 2026-12-16),
  capped by `dof.eye.coc_max_over_h`".
- **Open item 4** gains the two eye-level DoF values (set at the first full AD-8 review).

## 7. Qualitative observations [OBS R-OI]

| # | Image | Region (removed, R-F12) | Observation |
|---|---|---|---|
| O1 | ref1 | [removed] | Tower-cone shadow on the main roof: a soft sunward edge (17 px, §5.7); tiles inside it go near-neutral; each tile still reads as a separate piece in shadow |
| O2 | ref1 | [removed] and [removed] | Round tower: smooth cylindrical shading from cream to grey-brown with a gradual terminator and no hard line. The quoin column with rounded edges and slightly different tints (x ≈ [removed]) is the **cottage's** right corner beside the tower, not the tower's. The cottage's string course (y ≈ [removed]) continues around the tower as a darker band at y ≈ [removed] (x [removed]), and the tower plaster at y [removed] is plain [MEAS R-OI, `bandprof.py` row profiles] (revised after CC-10) |
| O3 | ref1 | [removed] | Plaster peeled at the tower base reveals stones; the base band is darker and more worn (a weathering plinth) |
| O4 | ref1 | [removed] | Roof: every tile is its own piece with a light upper lip and a dark line under each course (contact darkening between courses), small offset and rotation jitter, and hue varying tile to tile |
| O5 | ref1 | [removed] | Climbing roses on the tower: saturated pink flowers as small accents on a low-chroma wall |
| O6 | ref1 | [removed] | Background trees: foliage drawn as discrete leaf-shaped clusters of about 10–20 px [INF R-OI: size by eye, not measured], softly defocused; warm, translucent-looking crowns with dark warm-brown interiors (F2) |
| O7 | ref1 | [removed] | Meadow: individual grass blades and flat petals, sub-voxel at human scale [INF R-OI: blade widths a few px at this distance]; dappled sun bands; shaded petals look mauve (§5.1) |
| O8 | ref1, ref3, ref4 | ref1 [removed] and [removed]; ref3 [removed]; ref4 [removed] | No visible specular highlights on plaster, tiles, stone or leaves: a matte look; water highlights are low-contrast and blue (§5.7) |
| O9 | ref2 | [removed] | Castle silhouette sharp in the focal band; small pink-magenta windows against a teal wash; dark gaps under tree clumps are very dark (P12 shade ÷ lit Y 0.067; 0.067–0.103 by box) |
| O10 | ref2 | [removed] | Top band filled with round, soft-edged bokeh discs; bright out-of-focus points become discs, not Gaussian blobs |
| O11 | ref2 | [removed] | Bottom tree clumps blurred less than the top band (asymmetric tilt-shift, §6.3); round "cotton-ball" tree clumps |
| O12 | ref3 | [removed] | View through a tree arch: successive rows of trees fade toward the horizon sky colour (§5.4); the far trees are sharp while the near canopy ([removed]) is blurred |
| O13 | ref3 | [removed] | Pond: dark blue body, paler sky reflection near the far bank, horizontal ripple streaks, flat lily pads and cattails; just below the in-focus band and mildly soft (R/H 0.0024, §6.3) |
| O14 | ref3 | [removed] | Canopy leaves are large leaf-shaped cards with crisp outlines, **above** the focal band (ref3's in-focus rows are 335–559, §6.3; the row band 111–223 has no accepted fit in the main run, so their blur was not measured) (revised after CC-10) |
| O15 | ref4 | [removed] | Snow-capped bushes: warm-white snow caps over orange foliage with a saturated warm interior; leaf cards with crisp outlines in the mid ground |
| O16 | ref4 | [removed] | Falling snow: round soft flakes; larger (nearer) flakes look softer (not measured); near-neutral (§5.7) |
| O17 | ref4 | [removed] | Castle: dark grey-violet stone blocks in shade (box [removed]: L 0.39, C 0.029, hue 293° [MEAS R-OI, `probe.py`]; albedo unknown) with crisp courses, snow on the merlons and pale leafless vines |
| O18 | ref4 | [removed] | Cliff below the castle: flat, faceted rock planes with crisp facet edges and snow on the ledges |
| O19 | ref4 | [removed] | Near foreground bush strongly blurred: among the strongest eye-level blur in the set, with ref4's lower left bushes (§6.3) |
| O20 | all | 0,0,2000,H (full frame) | Bloom halos around bright areas: not identified (not measured) |

## 8. Mapping to ADR 0023 revision 3

Statuses:

- **covered:** the ADR already says it.
- **partial:** the ADR has the mechanism but lacks the value or a detail.
- **gap:** the ADR does not address it; a style parameter is proposed under §14.
- **conflict:** a reference contradicts ADR text or a band. Conflicts are reported, not resolved.
- **no evidence:** nothing measurable in these frames bears on it.

| ADR section | Status | Finding | Proposal |
|---|---|---|---|
| §5 third-person and first-person rows; AD-1 (iii); AD-12; Open item 4; C15 (owner ruling) | conflict (required change) | Eye-level references blur the near field by 0.0044–0.0119 H (region medians, main variant; 0.0033–0.0119 over variants; n 4–8 per region) and keep the far field ≤ about 0.002 H (not resolved). Rev 3's "third person: off by default" and "first person: deep focus" contradict the owner's ruling. Rev 3's first-person "≤ 0.5 px at depths ≥ 2 m" cannot hold with any eye-level DoF (T9) | Rev 4 text per camera in §6.4: an untilted thin lens; frame cap 0.003 H advisory (0.003–0.004 by edge selection; owner sweep 0.002 / 0.003 / 0.004 plus calibration 0.007); far asymptote ≤ 0.002 H, presets set a rather than an f-number; the character ≤ 0.5 px; first person focuses at the centre depth; vista keeps deep focus. AD-1 (iii), AD-12, C15 and Open item 4 change to match |
| §5 builder row; C33; LP-5 | partial | ref2 (tilt-shift): top band 0.0123 H, bottom 0.0050 H, hill crest 0.0143 H, bokeh median radius 0.0237 H (maximum 0.030); top ÷ bottom ≈ 2.4. ref1 (low builder view) background: 0.0027–0.0034 H. §3.4 edge sharpness: ref2's top 0.098 is below the diorama band 0.15–0.30 (stronger edge blur than the band allows); ref1's top 0.051 is below the default band 0.56–0.74, but its top band is 97 % sky, so that statistic is confounded | Record these as advisory data points for the M5 sweep. ref2's miss suggests the diorama band's lower edge may be too high: a sweep input, not a target. Keep separate top and bottom strengths (§5 already specifies both edges) |
| §5 "bright emitters give round bokeh" | covered | ref2's bright points are round discs, median radius 0.0237 H | none |
| §3.4 luma p1/p50/p99 (clear day) | conflict | ref1 and ref3 are brighter in the mid-tones than the bands: p50 131.0 / 142.4 against 73–126; ref3 p1 47.5 is above 26–43, while ref3 p99 199.1 is below 203–232. ref4 is out of class (snowing; p50 166.4 for information) | Do not widen (that needs an AD-8 record). Add an "owner references (R-OI)" column, advisory, for the owner's AD-8 decision. A brighter key lives in exposure and look-transform lift (§6 items 3, 5) |
| §3.4 chroma p50 / p99 | conflict | ref1 C p50 0.0763 is above 0.022–0.049; ref3 C p99 0.0755 is below 0.088–0.129. ref4 out of class | As above: advisory column; the owner decides |
| §3.4 best-90° hue window | conflict (ref1); marginal (ref3); at the band edge (ref4) | ref1 0.7495 is a clear miss of 0.79–0.96 (−0.04); ref3 0.7877 a narrow miss (all estimates below 0.79); ref4 0.5991 against ≥ 0.60 is within method uncertainty (estimates 0.5975–0.6001); night ref2 is inside at 0.9988 | Report only; no change proposed |
| §3.4 lit − shadow b; P3 sign flag (AD-6) | partial | The sign is positive in all day images (0.0338, 0.0177, 0.0333). ref1 is at the band floor of 0.034 (estimates 0.0334–0.0339); ref3 is clearly below; ref4 is out of class. Same-material db is negative in 8 of 10 day pairs | Sign flag covered; band advisory |
| §3.4 shade ÷ lit Y (0.21–0.76) | conflict (one pair) | P2 (cast shadow on roof tiles) 0.164 is below the band; P1 (0.208–0.214 by box) is at its lower edge; the other ref1 and ref3 pairs are 0.244–0.658. The first version's P8 "above band" was a mixed box and is retracted (now 0.39–0.45) | Advisory column; physical GI decides (AD-2) |
| §3.4 fine ÷ global, mid ÷ fine | covered | All four are inside (0.128–0.169; 1.79–2.29) | none |
| §3.4 timelapse phase bands (eye-level day; builder day) | conflict | Eye level: ref3 / ref4 L p50 0.645 / 0.718 above 0.50–0.60; C p50 0.045 / 0.023 below 0.05–0.06. Builder day: ref1 L p50 0.620 below 0.65–0.70, C p50 0.0758 above 0.06–0.07 | Phase bands stay tied to the timelapse; owner-reference values are recorded as a second advisory set (C35) |
| §3.4 night phase band; P3 "cool wash with warm lights"; §6 item 11; AD-6 warm points | conflict (night band); owner's call (warm lights) | ref2's night is teal (99.93 % of chromatic pixels at 180–240°, 0 % at 240–300°), with C p50 0.053 against 0.14–0.15. Its emitters are pink-red (hue 348–356°, L 0.45, C 0.043), 0.016–0.22 % of the frame depending on the threshold (0.0197 % at C ≥ 0.04). That hue is outside §3.4's warm-point window (45–100°), so warm points are 0 at every threshold; whether pink counts as "warm" in P3's sense is the owner's call | Not resolved: the owner decides which night look, or both as region presets. Proposed style parameter `art_stats.accent_hue_range` (per preset) so AD-6's warm-point statistic can follow a preset's emitter hue |
| LP-4 night readability (night mean luma about 65 against 133 by day, ratio 0.49) | covered (consistent) | ref2's mean luma is 62.5 (median 66.2); ref2 ÷ day means is 0.50 / 0.48 / 0.42 against ref1 / ref3 / ref4 [MEAS R-OI, `lp4_luma.py`] | none; an advisory data point for the night keyframe |
| P3 shadows "blue only in winter"; §6 item 5 split-tone | conflict | Winter snow shadow (band core) is near neutral: C 0.0074, b −0.0045, not visibly blue. Tile shadow C 0.0097. Petal shadows lose yellow (−15 to −30° by box, sign robust). ref3 grass shade is 22–30° bluer | Keep GI physical; default split-tone shadow tint small. Advisory: shadow on neutral albedo at C ≤ about 0.01 [DERIVED from P2 0.0097, P9 0.0074]. Owner judges |
| P1; §6 item 1 sun angular radius; AD-2 penumbra | covered | ref1 cast-shadow edge 10–90 % median 17 px (0.0153 H); geometry unknown | The 1×–8× sweep stands; no value derivable |
| P1; AD-1 (ii) clipping | covered | Clipped white ≤ 0.00001; all channels ≥ 250 is at most 0.0005 % (ref4); ref2 crushes red at night (3.94 % at 0) | none |
| P4 highlight desaturation; §6 items 4–5 | covered | Top 0.5 % L is less chromatic than the 70–80th percentile in all day images; foliage chroma peaks mid-high and falls at the top (F3, F6) | none |
| §6 item 7 softness (TAAU) | covered | In-focus edges σ 0.77–1.39 px against a pipeline floor of about 0.65; render softness σ ≈ 0.41–1.23 px | Data point for the TAAU-sharpness style default |
| §6 items 2 and 9 sky; §14 sky display | covered | K1–K4: ref1's sky is flat (L 0.61–0.62, hue 270°); ref4's and ref3's horizons are brighter and paler than the zenith (ref3: +0.045 L, −0.03 C toward the horizon) | none: a physical Hillaire sky gives this direction [INF R-OI]; advisory data for the sky display parameters |
| §6 item 9; §12 item 12; AD-9 aerial perspective | partial | ref3's distant lit canopy is 41° bluer than a near lit leaf mass, and its horizon sky is brighter and paler (K3/K4): short-range aerial perspective at eye level. A1 (distant trunks) is withdrawn (CC-2). §5 says "normal" at eye level | Keep it as a per-region style value (fog display density scale), with ref3 as advisory evidence that the eye-level look may use more than physical clear-air haze; the owner judges |
| §6 item 17 per-region grading; owner item 5; §14 region palettes | covered | The references hold very different hue families per scene: ref1's best 90° window starts at 30° (warm), ref3's at 150° (green-cyan, with its grass at hue about 200°), ref2's at 150° (teal), ref4's at 0° (T1). Per-scene grading or palettes must span such shifts | none: evidence for 5a and 5b; the AD-6 hue window is per scene, so it already allows this |
| §6 item 6 bloom | no evidence | Bloom not identified (not measured) | Default "subtle" stands |
| §6.1 micro-visibility; capability row 20 (P1 contact separation) | covered (planned) | O4: a dark line under every tile course, i.e. contact darkening between overlapping pieces | none: VSRC micro-visibility (B-L7) produces it from geometry; SC-ART-1's roof is a natural check |
| §7 per-piece variation; AD-13 (vi) magnitudes (TODO) | partial | Roof tiles: between-tile L sd 0.025 (an upper bound on albedo variation, since it includes shading), hue sd 12.6°, C sd 0.006; within-tile L sd 0.0017 (a lower bound); ratio about 14; hue spread continuous over 85–135°. Cottage quoins L sd 0.039, hue sd 3.2°; string course 0.019, 2.2°; stones 0.009, 1.4° | Advisory start for AD-13 (vi): between-piece L sd about 0.01–0.04 and hue sd about 1–13° (tiles at the top of the hue range, stone and quoins at the bottom); per-voxel `albedo_var` well below between-piece. New building-rule style parameters `build.tint.L_sd` and `build.tint.hue_sd_deg`. Enough tint variants per roof material to look continuous (≥ 8 [INF R-OI]) within C1's ≤ 4 materials per brick |
| §7 materials (plaster, stone, quoins) | covered | One hue family (65–74°) on the cottage wall; stone 0.06 L darker and 0.026 C more chromatic than plaster | none |
| §7.1 weathering (peeled plaster, plinth band) | covered | Peeled patches at the tower base; darker worn base band (O3) | none |
| §8 smoothness, faceted rock | covered | ref4's cliff is flat faceted planes (O18). "Faceted rock" is already a B-SMOOTH style scene | none |
| §9 vegetation O14 | partial | Discrete leaf cards with crisp silhouettes, single grass blades and flat petals (O6, O7, O14, O15); chroma ramps 2.0–4.7× from dark to lit deciles (F1, F2, F7, F8); warm translucent-looking interiors (F2) | B-VEG's A/B scenes include an eye-level leaf-silhouette close-up and a backlit crown. A foliage ramp style parameter `foliage.ramp_chroma_gain` |
| §9 vegetation, translucency | gap | Backlit crowns read warm and glowing inside (F2: interior hue 16° to lit 57°, C 0.020 to 0.095); ADR 0023 has no foliage transmission term | Propose a presentation-only `foliage.transmission` (tint, strength) in P4, decided with O14 at B-VEG; never read by simulation |
| §10 snow: static cover | covered | Warm-white snow caps (L 0.906, C 0.017) on foliage and merlons; not clipped | none |
| §10 falling snow (weather) | gap | About 120–125 flakes per megapixel over the castle (n ≈ 30, one frame; box from x [removed] after CC-5); diameter p50 7.1 px (0.0065 H), p10–p90 0.0036–0.0083 H; near-neutral; near flakes look softer (not measured) | Propose falling snow as cosmetic cubelets under §10's ambient rules (AD-11 cap, AD-13 presence), driven by `WeatherState` precipitation. Style parameters `snowfall.density`, `snowfall.size_range` and `snowfall.tint`; near flakes take the camera's DoF |
| §10 water (O12; Q2 default); C19 | conflict | ref3 centres a pond (§5.7: deep L 0.378, C 0.063, hue 238°; blue ripple highlights 0.51 %; paler far-bank reflection). ADR: no water in default presets or SC-ART until O12's render ADR (C19); Q2's default is shading-only puddles | Not resolved: the owner's reference is evidence for Q2, so flag it to the lead and owner. The numbers are advisory notes for the water render ADR |
| §10 ambient life (motes, pollen, birds) | no evidence | Not seen in these four frames (not measured) | none |
| §14 style as data | partial (additions) | §14 already lists DoF (CoC radius ÷ screen height, θ_min) and particle densities as presentation style; the specific parameters proposed here are not in its list | Add `dof.eye.coc_max_over_h`, `dof.eye.coc_far_over_h`, `art_stats.accent_hue_range`, `foliage.transmission`, `foliage.ramp_chroma_gain`, `snowfall.*` (presentation style) and `build.tint.L_sd`, `build.tint.hue_sd_deg` (building-rule style, in `build_rules_hash`) |
| AD-7 (iv) palette provenance lint (ΔE_OK 0.02) | partial | The owner references' `dominant_colours` (six k-means colours per image, already in `out/refstats.json`) are measured reference colours like R-VA's | Add them to AD-7 (iv)'s reference list, so `material_lint` also flags default-preset colours within ΔE_OK 0.02 of the owner references (an originality guard) |
| §16 C33 | partial | ref2 adds a tilt-shift data point in the ADR's own unit and an edge-sharpness miss of the diorama band | Add to C33's evidence |
| §3.5 / §17 owner review | covered | Taste questions remain the owner's (§10 below) | none |

## 9. Proposed style parameters (ADR 0023 §14), with advisory defaults

The defaults are advisory and come from the measurements above. None is a reference swatch.

| Parameter | Kind (§14 row) | Advisory default or range | Evidence |
|---|---|---|---|
| `dof.eye.coc_max_over_h` | presentation style | ≤ 0.003 (0.003–0.004 by edge selection); owner sweep 0.002 / 0.003 / 0.004 | §6.4, T7 |
| `dof.eye.coc_far_over_h` | presentation style (sets the thin lens's a) | ≤ 0.002 | §6.4, T7, T9 |
| `art_stats.accent_hue_range` | presentation style (AD-6 report input) | per preset; the timelapse's 45–100° by default | §5.5 |
| `foliage.transmission` (tint, strength) | presentation material table (§7.1) | strength not measured; tint warm | F2 |
| `foliage.ramp_chroma_gain` | presentation material table | 2–5× from darkest to lit decile | F1, F2, F7, F8 |
| `snowfall.density`, `snowfall.size_range`, `snowfall.tint` | presentation style plus `WeatherState` | flake diameter about 0.004–0.008 H (p10–p90 0.0036–0.0083); near-neutral; density data point about 120–125 per megapixel (one frame) | §5.7, T10 |
| `build.tint.L_sd`, `build.tint.hue_sd_deg` | building-rule style (`build_rules_hash`) | L sd about 0.01–0.04; hue sd about 1–13° | §5.7 |

## 10. What only the owner can judge

- Whether 0.002, 0.003 or 0.004 H reads as "subtle" at eye level on the RTX 4080. A sweep at
  those three values on HP paths, with one calibration point at 0.007 H (the references' own
  near-field level), would let the owner choose.
- Whether third person should focus on the character (softening the background up to the far
  default) or the owner prefers the references' "sharp far, soft near" pattern, which a sharp
  character rules out except with a very small aperture (§6.4).
- Whether vista presets should also get the subtle eye-level DoF.
- Whether the teal night of ref2 or the blue-violet night of the timelapse, or both, is wanted,
  and whether pink windows count as "warm lights".
- Whether the brighter key of the owner's day references should move the advisory bands.
- Whether water belongs in the flagship (Q2).
- How strong aerial perspective should be at eye level.
- Whether leaf-card foliage is wanted (O14).
- Whether anything here is cozy, soft in a pleasant way or original. An agent cannot judge these.

## 11. Uncertainties

- **Source images:** they are display-referred, re-encoded YouTube frames with an unknown grade.
  Chroma is subsampled (assumed 4:2:0) and the WebP quality was about 90 (inferred). All values
  are what a viewer saw, not albedo or radiance.
- **ref2:** its source is not stated. Its values serve only as a tilt-shift and night contrast.
- **Scene classes** are judgements (§3). ref1 is a low builder view throughout; ref4 is out of
  class for the clear-day bands.
- **DoF:**
  - The disc kernel is assumed. A Gaussian-like kernel would make R a disc-equivalent of about
    2σ; R_2σ reads about 9 % above R_disc on discs.
  - Below 2 px, R is not resolved; the far-field values and the far default sit at that limit.
  - Each near-field region median rests on 4–8 edges (T8), and the cap rule's answer depends on
    the edge selection (0.003 or 0.004, T7).
  - The silhouette filter raised ref3's near-field medians rather than lowering them (§6.3).
  - The per-tile strongest-edge rule picks one edge per tile; its effect on region values is not
    measured.
  - The region boxes were chosen by eye. Two of them overlap (ref3's reeds and bottom
    foreground, at x < [removed], y ≥ [removed]): one edge falls in both in the variants without the
    silhouette filter, none in the main variant.
  - The in-focus floor for ref3 (1.05 px) may include content softness.
  - A cropped frame would overstate R/H by up to 2.6 %.
- **Petal hue shift:** this assumes the lit and shaded petals share an albedo (§5.1); its size
  depends on the box (−15 to −30°).
- **Penumbra:** occluder distances are unknown, so no sun angular size can be derived.
- **Flake count:** one frame, n ≈ 30, only the dark-background box. Bright vine fragments could
  still be miscounted; the shape caps reduce this.
- **Rim light:** inconclusive.
- **Bloom:** not identified.
- **Masks:** a faint YouTube gradient above y [removed] in ref4 was not found but cannot be fully
  excluded elsewhere.
- **Time:** no wall-time measurement was taken for any result. One habitual `time` prefix on the
  statistics run was discarded and is not reported.

## 12. Commands

All commands were run from `/tmp/claude-0/s/285910156668/scratchpad/refimg/colour`, with
`PY=/tmp/claude-0/s/285910156668/scratchpad/art/venv/bin/python` (Python 3.13, numpy 2.5.5, Pillow 13.0.0).

```sh
cd /tmp/claude-0/s/285910156668/scratchpad/refimg/colour
PY=/tmp/claude-0/s/285910156668/scratchpad/art/venv/bin/python
# inputs and R-VA's script
(cd /tmp/claude-0/s/285910156668/scratchpad/refimg/src && sha256sum -c SHA256SUMS)
sha256sum /tmp/claude-0/s/285910156668/scratchpad/art/stats.py /tmp/claude-0/s/285910156668/scratchpad/art/stats.json
# masks: overlays checked by eye (scratch PNGs maskov_refN.png)
python3 -I scripts/overlay.py masks.json /tmp/claude-0/s/285910156668/scratchpad/refimg/src .
# statistics (imports stats.py unchanged; --validate reproduces R-VA's stats.json on S1-S6, S8, S9)
nice -n 10 $PY -I scripts/refstats.py masks.json /tmp/claude-0/s/285910156668/scratchpad/refimg/src out/refstats.json \
    --validate /tmp/claude-0/s/285910156668/scratchpad/dl-steam/shots
# shading (a)-(f), (h)
nice -n 10 $PY -I scripts/shading.py patches.json masks.json out/shading.json
python3 -I scripts/patch_overlay.py patches.json view
nice -n 10 $PY -I scripts/petals.py out/petals.json
nice -n 10 $PY -I scripts/penumbra.py out/penumbra.json
nice -n 10 $PY -I scripts/flakes.py masks.json out/flakes.json     # revised: box from x [removed], ring filter, sensitivity cases
nice -n 10 $PY -I scripts/probe.py ref4 "[removed];[removed];[removed];[removed]" 0.0
# depth of field (g)
nice -n 10 $PY -I scripts/dof.py validate out/dof_validation.json view
nice -n 10 $PY -I scripts/dof.py map out/blurmap.json view
nice -n 10 $PY -I scripts/dof.py edges edges.json out/edges_floor0.json
nice -n 10 $PY -I scripts/dof_fast.py check edges.json                      # 18 edges, 0 differ
nice -n 10 $PY -I scripts/dof_fast.py validate_auto out/dof_validation_auto.json
echo '{"ref1": 0.65, "ref2": 0.65, "ref3": 0.65, "ref4": 0.65}' > floors065.json
echo '{"ref1": 0.77, "ref2": 1.39, "ref3": 1.05, "ref4": 0.77}' > floors_infocus.json
nice -n 10 $PY -I scripts/dof_fast.py auto out/autoedges_f065.json view floors065.json
nice -n 10 $PY -I scripts/dof_sig.py out/autoedges_f065.json             # in-focus sigma per region
nice -n 10 $PY -I scripts/dof_fast.py auto out/autoedges_finfocus.json view/finfocus floors_infocus.json
nice -n 10 $PY -I scripts/dof_agg.py out/autoedges_f065.json out/dof_agg_f065.json
nice -n 10 $PY -I scripts/dof_agg.py out/autoedges_f065.json out/dof_agg_f065_step015.json 0.15
nice -n 10 $PY -I scripts/dof_agg.py out/autoedges_finfocus.json out/dof_agg_finfocus.json
nice -n 10 $PY -I scripts/dof_agg.py out/autoedges_finfocus.json out/dof_agg_finfocus_step015.json 0.15
nice -n 10 $PY -I scripts/dof_cap.py out out/dof_cap.json          # revised: rule per variant, intervals, thin lens
# added after the independent check (CC-3, CC-15, CC-2, CC-6)
nice -n 10 $PY -I scripts/topband.py masks.json patches.json out/topband.json   # sky share and gradient RMS of row bands 0 and 9
nice -n 10 $PY -I scripts/lp4_luma.py masks.json out/lp4_luma.json             # mean luma per image, ref2 / day ratios
nice -n 10 $PY -I scripts/boxprobe.py ref3 [removed] [removed] [removed] [removed] [removed] [removed]
nice -n 10 $PY -I scripts/boxprobe.py ref3 [removed] [removed] --cols   # old P8 shade and old A2 near boxes
nice -n 10 $PY -I scripts/boxprobe.py ref4 --rows [removed]                     # new P9 shade box, row means
nice -n 10 $PY -I scripts/bandprof.py ref1 [removed]   # O2: cottage string course and tower band rows
# report tables and combined results
nice -n 10 $PY -I scripts/tables.py out > out/tables.md
nice -n 10 $PY -I scripts/collect.py /tmp/claude-0/s/285910156668/scratchpad/refimg/colour results.json
cat report_head.md out/tables.md report_mid.md report_tail.md report_cmds.md report_corr.md > report.md
```

- `out/edges_floor.json` is an earlier sensitivity run of the hand edges with per-edge floors. It is
  not used in this report.
- `scripts/probe2.py` (a hue histogram) and `scripts/fit_overlay.py`, `scripts/grid.py` and
  `scripts/ticks.py` (scratch views) were exploratory. They produced no reported number except where
  cited.
- `scripts/fixview.py` (usage in its docstring) drew the scratch views in `view/fix/` used to
  re-pick boxes after the check; `scripts/boxprobe.py` probed candidate boxes. Only the boxprobe
  values cited in the text (A1, P8, P9, A2) are reported; they come from the three boxprobe lines
  above.
- Values tagged [MEAS CC] or [OBS CC] are the independent check's, from the commands in
  `check-colour/report.md` §10; where this study re-measured them, the text says so.
- The machine is a shared 4-core cloud VM. No timing was measured or reported.

## Independent check and corrections

The independent check is `/tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour/report.md`
(kept unchanged). Each of its findings was re-checked before it was applied; every new number below
comes from the commands in §12, and the first version's files are kept in `prev/` for comparison.
"Old" is the first version of this report; "new" is this revision.

- **CC-1 (high): the DoF cap's robustness claim.** Holds; fixed.
  - Changed: frame cap 0.004 H → **0.003 H** (0.003–0.004 depending on edge selection). The cap
    rule is now applied to all four edge-selection variants (T7: 0.004, 0.004, 0.003, 0.003),
    and the proposal takes the lowest.
  - Changed: "the cap sits below every region the eye-level references blur (0.0044–0.0075)" →
    removed. The new text says the cap is at or below every eye-level near-field region median in
    every variant only at 0.003.
  - Changed: T8 adds n (4–8 per near-field region), the sorted radii and order-statistic intervals
    for each near-field median (for example ref3's bottom foreground: 0.0029–0.0074 H at 0.93
    coverage). §6.3 states that the silhouette filter raised ref3's near-field medians (it dropped
    edges with R 0, 2.0, 3.34 and 4.08 px).
  - Changed: owner sweep 0.002 / 0.003 / 0.004 H plus one calibration point at 0.007 H (the
    references' own near-field level: pooled near-field median 0.0074 H, n 30; median of region
    medians 0.0067 H). The check suggested about 0.006 H, from the first version's four region
    medians; the revised regions give 0.0067–0.0074 H, so 0.007 is used.
  - Changed: cap in pixels 2.88 / 4.32 / 5.76 / 8.64 → 2.16 / 3.24 / 4.32 / 6.48 (720p to 2160p);
    ratio to ref2's top band 0.32 → 0.24; to the median bokeh radius 0.17 → 0.13; to the
    character's 0.5 px at 1080p 8.6× → 6.5×.
  - Not changed: the sentence "the less strict run changes the eye-level values by at most 0.0003"
    was in the first returned summary only, never in `report.md`, so there was nothing to change
    here; it is withdrawn and not repeated. What the variants actually do is in T7 and T8: the
    floor switch moves near-field medians by at most 0.0002, while dropping the silhouette filter
    moves ref3's reeds by 0.00198 (0.00525 → 0.00327).
- **CC-2 (medium): A1 far, P8 shade and P9 shade not on the claimed material or state.** Holds;
  fixed.
  - A1: "distant trunks lifted by 0.207 L" → **dropped**. Re-measured: the far box's L p5–p95 is
    0.40–0.71 against 0.34–0.36 for the near trunk, and no clean distant trunk of the same bark
    exists (`boxprobe.py`; `patches.json` "dropped"). Aerial perspective now rests on A2 and K3/K4.
  - P8: shade [removed] (L p5–p95 0.325–0.786, re-measured) → lit [removed],
    shade [removed] on one lit and one shaded leaf mass. Shade ÷ lit Y 0.827 ("above the
    band") → **0.404** (0.39–0.454 over three box variants), inside 0.21–0.76; hue shift −13.4° →
    −15.3°; C ratio 1.069 → 1.417; db +0.011 → +0.015. The "above band" claim is retracted.
  - P9: shade [removed] (half lit) → [removed] in the band core (row means
    0.612–0.636). Y 0.59 → **0.353** (0.353–0.427 over the band-core boxes); C 0.0073 → 0.0074;
    db −0.0173 → −0.0278. The direction "near-neutral, not blue" holds (the check's own clean value
    was C 0.0051).
  - §8: the shade ÷ lit conflict now rests on P2 alone (P1 at the band's lower edge).
- **CC-3 (medium): edge-sharpness band misses not interpreted.** Holds; fixed. §4.1 and the §8
  builder row now discuss them: ref1's top 0.051 is confounded (top band 97.3 % sky, gradient RMS
  0.0060 against 0.0272 for the frame; `topband.py`); ref2's top 0.098 is below the diorama band
  0.15–0.30 with 0 % sky, recorded as an M5 sweep input (C33), not a target.
- **CC-4 (medium): ref1's class; ref4's mixed bushes region.** Holds; fixed.
  - ref1: phase class "builder day and eye-level day" → "builder day" only; ref1 is a low builder
    view in every analysis. Its eye-level phase rows were removed from T2 and T3.
  - ref1 as counter-evidence: added. Its background is blurred 0.0027–0.0034 H; if the owner
    counts such views as eye level, the far rule gives 0.003–0.004 instead of 0.002 (T7).
  - ref4 bushes_left (far/mid, 0.00197) → split at y [removed]: upper part 0.00182 (far/mid, n 13),
    lower part 0.01187 (near field, n 4).
  - ref3 canopy_top_left: box [removed] → [removed], dropping three sharp trunk edges; median
    0.00745 → 0.00764.
- **CC-5 (medium): flake density inflated.** Holds; fixed. Box [removed] → [removed];
  48 flakes, 187.5 per MP → **30 flakes, 125.0 per MP** (29, 120.8 per MP with a surround filter);
  diameter p50 5.4 px (0.0049 H) → 7.1 px (0.0065 H). The 18 strip detections at x < [removed] were
  reproduced. §9: snowfall size "about 0.003–0.008 H" → "about 0.004–0.008 H", density "about
  120–125 per MP" added.
- **CC-6 (low): partial contamination and petal sensitivity.** Holds; fixed, with box variants
  reported as ranges (T4, T10).
  - P1 shade [removed] → [removed] (eave tiles removed): Y 0.214 → 0.208
    (0.208–0.214); hue shift −0.7° → −16.6° (−21.2° to −0.7°); db −0.048 → −0.050.
  - P7 shade [removed] → [removed] (trunk base removed): Y 0.439 → 0.485
    (0.439–0.485); hue shift +30.0° → +22.0° (+22.0° to +30.2°).
  - P12 lit [removed] → [removed]: Y 0.103 → 0.067 (0.067–0.103).
  - F1 [removed] → [removed] (peach foliage removed): C ratio 2.58 → 2.95.
  - F7 [removed] (two-thirds castle) → [removed]: C ratio 2.20 → 2.04.
  - A4: labelled MIXED MATERIAL, hue comparison only; near box → [removed].
  - A2 (found during the P8 re-pick, not in the check): near box [removed] straddled a
    lit and a shaded leaf mass (column means 0.755 → 0.62) → [removed]: 39.3° → 41.4°
    bluer, C ratio 1.00 → 1.17.
  - Petals: unchanged at −17.5° for the main box; the range over six box and threshold variants
    (−15.4° to −30.2°; the sign is robust) is now reported.
- **CC-7 (low): emitter threshold; "warm" wording.** Holds; fixed. T10 gives nine thresholds:
  0.0158–0.2237 % of the frame, hue 347.8–356.0°, warm points 0 at every threshold. Wording
  "pink emitters, so warm points are 0" → "pink-red, outside §3.4's warm-point window (45–100°);
  whether pink counts as warm in P3's sense is the owner's call".
- **CC-8 (low): band-edge misses within method uncertainty.** Holds; fixed. Hue window "conflict
  (marginal)" for ref1, ref3 and ref4 → ref1 a clear miss (−0.04), ref3 a narrow miss (all three
  estimates below 0.79), ref4 at the band edge (0.5975 / 0.5991 / 0.6001). ref1's tercile b is
  "at the band edge" (0.0334–0.0339 against 0.034).
- **CC-9 (low): ref4 classed clear day.** Holds; fixed. ref4 is out of class for the clear-day
  bands; its T2 rows carry "(clear day: out of class)", and no conflict rests on them (the luma
  conflict no longer counts its p50 166.4).
- **CC-10 (low): citations and labels.** Holds in part; fixed where it holds.
  - "Open items 11" → "Open item 4". §5.7 heading "Tower plaster, stones and quoins" → "Cottage
    wall: plaster, stones and quoins". O14 "in the focal band" → "above the focal band" (its row
    band has no accepted fit). The water row now cites C19. §14 "gap (additions)" → "partial
    (additions)".
  - O2: the quoin column is the cottage's right corner, not the tower's: changed.
  - Not changed as stated: the check places the tower's band at y ≈ [removed]. Row profiles show
    the band at y ≈ [removed] at x [removed], continuous with the cottage's string course at
    y ≈ [removed], while the tower plaster at y [removed] is plain (L 0.81–0.85) [MEAS R-OI,
    `bandprof.py`; OBS R-OI, ref1, region removed; consistent with the check's own
    `view/r1_tower.png`, where the band sits at about native y [removed]]. O2 now says so.
- **CC-11 (low): tile ratio and advisory ranges.** Holds; fixed. Ratio 14.5 (14.53, from rounded
  sd values) → **14.24** from the per-tile values (the check gives 14.18 and 14.22; a difference of
  ≤ 0.06 is consistent with the 4-decimal rounding of the per-tile values [INF R-OI]). The between-tile sd is now stated as an upper bound on
  albedo variation. AD-13 (vi) advisory ranges "L sd 0.02–0.04, hue sd 5–13°" → "L sd about
  0.01–0.04, hue sd about 1–13°", which span the cited tiles, quoins, string course and stones.
- **CC-12 (low): arithmetic and wording.** Holds; fixed. √(1.05² − 0.65²) 0.83 → 0.82;
  hand-edge validation "about ±4 % for R = 3–20" → "−1.4 to +4.8 % at R = 3 and ±1.8 % at
  R = 5–20"; small-radius bias given as measured ranges (R 1 reads 1.48–1.64 px); bokeh "0.0237 H"
  → "median radius 0.0237 H, maximum 33.5 px (about 0.030 H)".
- **CC-13 (low): far-field 0.0002 values zero by construction.** Holds; fixed. The four floor
  regions are reported as "≤ about 0.002 H (not resolved; floor set from these regions)" and
  flagged in T8; "far field 0.0002–0.0020 H" → "≤ about 0.002 H".
- **CC-14 (low): character focus and first-person and vista text.** Holds; fixed. §6.4 adds the
  thin-lens analysis (T9): focus within ±23 % of the character's depth at 1080p (a = 0.002), the
  far field rising to a, the far limit a ≤ 0.002 H, and rev 3's first-person "≤ 0.5 px at
  ≥ 2 m" rule failing for any eye-level DoF. Draft rev 4 text now covers third person, first
  person (focus at the smoothed centre-screen depth), vista (deep focus kept), free camera and
  photo mode, AD-1 (iii), AD-12, C15 and Open item 4.
- **CC-15 (low): missed mapping items.** Holds; fixed. Five §8 rows added: per-scene grade (§6
  item 17, owner item 5), sky K1–K4 (§6 items 2 and 9), LP-4 night luma (ref2 mean 62.5; ratio
  0.42–0.50 against 0.49: consistent), the AD-7 (iv) palette lint (add the references'
  `dominant_colours`), and contact darkening (§6.1 micro-visibility, capability row 20).
