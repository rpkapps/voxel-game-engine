# Check of the R-OI colour-and-shading study (owner reference images, 2026-12-16)

- **Checked:** `/tmp/claude-0/s/285910156668/scratchpad/refimg/colour/report.md` (894 lines) and
  `results.json`, plus every script and output under that directory. Nothing in the study directory
  was edited. All of this check's files are under
  `/tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour/` (scripts in `scripts/`, numbers
  in `out/` and `rerun/`, scratch views in `view/`).
- **Owner ruling in force:** "eye-level blur is fine, keep it subtle".
- **Overall verdict: pass with findings.**
  - Every number I recomputed agrees within the stated tolerances. I recomputed them with my own
    code (no study module was imported).
  - Every study command I re-ran gives output identical field by field, apart from path strings.
    The automatic-mode validation was re-run for 10 of its 14 cases (§4.1).
  - Claims checked: 138, counting the rows of the tables in §1–§7 and the items in §8–§9.
  - However, the DoF cap's robustness claim is wrong (CC-1, high).
  - Three patches are not on the state or material they claim (CC-2).
  - Some band verdicts are missing (CC-3), and the snowflake count is inflated (CC-5).
  - Fifteen findings in total: CC-1 to CC-15, listed at the end.
- **What an agent cannot judge:** whether any of this is cozy, subtle enough or original. This check
  makes no taste claim (§9).

Tags:

- [MEAS CC]: computed by a script named in §10.
- [OBS CC]: seen in a scratch view of the named image region. Its `x0,y0,x1,y1` (native pixels)
  was removed from this copy under ruling R-F12 (see the README).
- [DERIVED CC]: arithmetic shown.

## 1. Inputs and R-VA's script [MEAS CC]

| Item | Expected | Found | Verdict |
|---|---|---|---|
| ref1–ref4 SHA-256 | `src/SHA256SUMS` | `sha256sum -c`: 4 × OK | pass |
| `art/stats.py` | prefix c0b5f6a5c98259c2 | c0b5f6a5c98259c29e8af93f98d22cee43c7bfb2dfcaf1e1619bd7d00e3d32fe | pass |
| `art/stats.json` | report: d1048088… | d1048088444e46ba… | pass |
| `masks.json`, `patches.json` | report: 21d7f284…, f2206557… | 21d7f2849b67faa0…, f2206557b5f15f5b… | pass |
| Embedded ICC, bpp | sRGB profile; 0.59–0.87 bpp | bpp 0.868 / 0.594 / 0.639 / 0.811 | pass |

## 2. Masks [MEAS CC, OBS CC]

- **Method:** I wrote my own rasteriser (`scripts/mymask.py`) from the note in `masks.json`. It
  gives masked shares of 0.0931 / 0.0022 / 0.0874 / 0.1185, the same as the report's §1 table.
- **Overlays:** I rendered overlays (`view/mask_ref*.png` and zooms) and looked at them:
  - ref1: the avatar, overlay pill, icons, version label, toolbar, all 15 picker circles, the
    picker dot and the palette cursor with the mouse arrow are covered (`mask_ref1_picker.png`,
    `mask_ref1_tr.png`).
  - ref2: the logo is covered.
  - ref3: the dashed brush ring and inner ring are inside the ellipse, and the cursor is covered
    (`mask_ref3_ring.png`).
  - ref4: the toolbar, progress bar, player controls, chapter chip, hand cursor and the
    partly-visible version label are covered (`mask_ref4_bl.png`, `mask_ref4_tr.png`).
- **Leakage:** I saw no UI pixel outside a mask.
- **Large scene exclusions:** the only one is ref4's full-width strip [removed], whose
  outer parts are scene. This is justified by the player chrome and the possible gradient.
- **Verdict:** pass.

## 3. Independent recomputation [MEAS CC]

`scripts/indep_stats.py` implements ADR 0023 rev 3 §3.2 from its text. It does not import
stats.py, refstats.py, common.py, masklib.py or shading.py. Its parts:

- **Colour maths:** piecewise sRGB decode; Ottosson's matrices typed in. The oracle gives red
  (0.62796, 0.22486, 0.12585) and white (1, 0, 0).
- **Luma and chroma:** Rec. 709 luma on encoded values; chroma C = √(a² + b²).
- **Hue:** 12 bins of 30° over pixels with C ≥ 0.03; best 90° window.
- **Terciles:** L ≥ p70 and L ≤ p30, mean b difference.
- **Local contrast:** 3-pass cumulative-sum box blur with r = 2 and r = 16, and my own UI
  dilation of 6 and 48 px.
- **Resampling to 1920:** Pillow Lanczos, with my own any-coverage mask plus 3 px.
- **Phase statistics:** 320 × 180 bicubic for L, C and hue shares; warm points at full
  resolution.
- **Lit and shade pairs:** box means of OKLab and linear Y.
- **Tiles:** my own ±3 px least-spread search.

Tolerances were set before comparing:

- **Native resolution:** luma ±0.01; C ±0.0002; shares ±0.0005; contrast ratios ±0.002.
- **1920:** luma ±0.5 (my mask is slightly larger: ref4 0.125 against 0.1224); shares ±0.002;
  ratios ±0.002.
- **Pairs:** Y ratio ±0.002; da and db ±0.0002; hue ±0.5°.

| # | Statistic | Study | Mine | Δ | Verdict |
|---|---|---|---|---|---|
| 1 | Luma p1 / p50 / p99, all four, native | e.g. ref3 47.4042 / 142.5052 / 199.0536 | identical to 4 decimals | 0 | pass |
| 2 | Luma p50 at 1920 (bands) | 131.01 / 66.19 / 142.42 / 166.43 | 131.01 / 66.22 / 142.40 / 166.04 | ≤ 0.39 | pass |
| 3 | Chroma p50 and p99 (native and 1920) | ref1 0.0764 / 0.1151 | 0.0764 / 0.1151 | ≤ 6e-5 | pass |
| 4 | Chromatic share | 0.8878 / 0.9755 / 0.9010 / 0.2983 | same | ≤ 5e-4 | pass |
| 5 | Best 90° hue window (1920) | 0.7495 / 0.9988 / 0.7877 / 0.5991 | 0.7491 / 0.9989 / 0.7888 / 0.6001 | ≤ 0.0011 | pass (but see CC-8) |
| 6 | Lit − shadow tercile b (1920) | 0.0338 / −0.0129 / 0.0177 / 0.0333 | 0.0339 / −0.0129 / 0.0177 / 0.0334 | ≤ 1.3e-4 | pass |
| 7 | Fine ÷ global; mid ÷ fine (1920) | 0.1472, 1.7913 (ref1) … | 0.1470, 1.7926 … | ≤ 0.0013 | pass |
| 8 | Phase: ref2 share at 180–240° | 0.9993 | 0.9993 | 2e-5 | pass |
| 9 | Phase: L p50, C p50, warm share (all four) | e.g. ref4 0.7176, 0.0232, 0.0565 | 0.7176, 0.0232, 0.0565 | ≤ 3e-4 | pass |
| 10 | All 12 shading pairs P1–P12: Y ratio, da, db, C ratio, hue shift | T4 | identical to the shown precision (P7 hue 30.1 against 30.0, rounding) | — | pass |
| 11 | Roof tiles, 78 lit | L 0.659 ± 0.025, C 0.062 ± 0.006, hue 107.3 ± 12.6°, within-tile L sd 0.0017, ratio 14.5 | 0.6587 ± 0.0247, 0.0619 ± 0.0057, 107.3 ± 12.6°, 0.00174, ratio **14.18** | ratio −0.32 | pass on the values. The ratio is a double-rounding artefact: the study's own unrounded values give 14.22 (CC-11) |
| 12 | Shadow tiles (13) | L 0.363, C 0.012 | 0.3630, 0.0116 | — | pass |
| 13 | DoF E1 on two accepted hand edges, by an independent 10–90 % width with disc ESF lookup (`edgewidth.py`) | ref4 bush R 9.99 px; ref3 reed R 3.58 px | 10.55 px; 3.64 px | +5.7 %, +1.6 % | pass (independent method, ±10 % tolerance) |

The full table (all images, native and 1920) is in `out/compare.txt`. ref2's hue-window start is
150° in the study and 180° in mine. The two windows differ by less than 1e-4, so this is a tie,
not a defect.

## 4. Re-run of the study's commands [MEAS CC]

`scripts/rerun.sh` runs the report's §12 commands with outputs redirected to `rerun/`.

| Command | Output compared with the study's | Result |
|---|---|---|
| `refstats.py … --validate shots` | `out/refstats.json` | 0 differing fields. Validation: S1–S6, S8, S9 have 19 fields each, 0 mismatches and the SHA-256 match; S7 skipped; hue windows equal ADR text; synthetic phase test passes |
| `shading.py` | `out/shading.json` | 0 differences |
| `petals.py`, `penumbra.py`, `flakes.py` | their JSON | 0 differences |
| `probe.py ref4 …` | O17 (L 0.39, C 0.029, hue 293°) | median L 0.389, C 0.029, hue 292.95: matches |
| `dof.py edges` | `edges_floor0.json` | 0 differences |
| `dof_fast.py check edges.json` | "18 edges, 0 differ" | "checked 18 edges; 0 differ" |
| `dof_fast.py auto` (both floors) | `autoedges_*.json` | identical apart from the floors path string; accepted counts 43 / 51 / 79 / 65 |
| `dof_agg.py` × 4, `dof_cap.py` | `dof_agg_*.json`, `dof_cap.json` | identical (`dof_cap.json` 0 differences) |
| `tables.py out`, `collect.py` | `out/tables.md`, `results.json` | byte-identical; results.json 0 differences |
| report assembly | `cat report_head … report_cmds` | equals `report.md` byte for byte |
| `dof_fast.py validate_auto` | `out/dof_validation_auto.json` | 10 of 14 cases re-run, all identical; see §4.1 |
| `dof.py validate`, `dof.py map` | not re-run (synthetic chart; E2 map used only for location) | the saved `dof_validation.json` was read instead: hand-edge errors are −1.4 to +4.8 % at R = 3 (medians 2.959–3.143) and within ±1.8 % at R = 5–20 |

### 4.1 Synthetic automatic-mode validation re-run

- **Result: 10 of the 14 synthetic cases were re-run, and all 10 are identical to the study's
  `out/dof_validation_auto.json`** in every field (n_tried, n_accepted, R_median, R_p10_p90).
  - Floor 0.65 px: R = 0, 2, 3, 5, 8, 12 and 20.
  - Floor 1.3 px: R = 0, 2 and 3.
- **Not re-run: the remaining four cases** (floor 1.3 px, R = 5, 8, 12 and 20). I stopped my own
  re-run at that point to free the shared VM.
- **Those four were checked from the study's saved file and log instead.** They read within 1.3 %
  of the true R, as the report says.

## 5. Claims checked against the images [OBS CC]

### 5.1 Qualitative observations (18 of 20 checked)

| Claim | Verdict | Evidence |
|---|---|---|
| O1 tower shadow on main roof, soft sunward edge, tiles read separately, near-neutral | pass | `view/b1_tiles_sh.png` |
| O2 round tower: gradual cylindrical shading | pass | L across the tower at y [removed] rises 0.47 → 0.85 from x [removed] [MEAS CC, `p1check.py`] |
| O2 "corner quoins … each a slightly different tint"; "string course at y ≈ [removed]" | **fail (attribution)** | The quoin column at x ≈ [removed] is the cottage's right corner beside the tower, and a cylinder has no corners. The string course at y ≈ [removed] is the cottage's; the tower's band is at y ≈ [removed] (`view/r1_tower.png`) (CC-10) |
| O3 peeled plaster at the tower base reveals stones | pass | `r1_tower.png` |
| O4 tiles as pieces, dark seam under each course, tint jitter | pass | `b1_tiles.png` |
| O5 roses on the tower as small saturated accents | pass | `r1_tower.png` |
| O6 leaf-shaped clusters, defocused, dark warm interiors | pass | `b1_left.png`; size tagged INF |
| O7 blades, petals, dappled bands, mauve shaded petals | pass | `b1_right.png` |
| O8 no visible specular; low-contrast blue water highlights | pass | no specular seen in the views listed |
| O9 castle sharp; pink-mauve windows; very dark gaps | pass | `r2_windows.png` |
| O10 round soft bokeh discs in the top band | pass | `b2_all.png` |
| O11 bottom clumps less blurred than top; round clumps | pass | `b2_all.png` |
| O12 rows of trees fade toward the sky; near canopy blurred | pass | `b3_mid.png` |
| O13 pond: dark body, paler far-bank reflection, ripples, pads, cattails | pass | `b3_water.png` |
| O14 leaf cards with crisp outlines "in the focal band" (region removed) | **partial** | Leaf cards: yes (`r3_o14.png`). But rows [removed] are outside ref3's in-focus rows 335–559 in the study's own §6.3 (CC-10) |
| O15 snow caps over orange foliage, leaf cards | pass | `b4_trees.png` |
| O17 castle stone L 0.39, C 0.029, hue 293° | pass | probe re-run |
| O18 faceted cliff; O19 strongly blurred near bush | pass | `b4_all.png` |

Not checked: O16's "nearer flakes look softer" (not measured), and O20 (it makes no positive
claim).

### 5.2 Every patch location (`patches.json`)

| Patch | Claimed | Verdict | Evidence |
|---|---|---|---|
| P1 lit [removed] | sunlit tower plaster | pass | `b1_P1.png` |
| P1 shade [removed] | turned-away plaster | **partial** | **Contamination:** its bottom rows, from about y [removed] (about 10–12 of 65 rows), are the main roof's green eave tiles. Row hue is 111° at y [removed] and 130° at y [removed], against 47–67° above. **Restricted to y [removed]:** the hue shift is −16.6° (study −0.7°), the Y ratio 0.208 (study 0.214) and db −0.050. **Restricted to y [removed]:** the hue shift is −21.1° [MEAS CC, `p1check.py`] (CC-6) |
| P2 tiles (78 lit, 13 shadow, 8 lit-near-shadow) | lit and cast-shadow tiles | pass | all 13 shadow boxes are inside the soft shadow; the 8 comparison tiles are lit (`b1_tiles_sh.png`) |
| P3 lit and shade | sunlit and cast-shadow grass bands | pass | `b1_right.png` |
| P4 lit and shade | open sunlit grass and shade beside the bush | pass | `b1_left.png` |
| P5, P6 | canopy lit and shaded | pass | `b1_left.png`; P6 shade lies at the peach and green crowns' boundary |
| P7 lit | sunlit grass behind the pond | pass | `b3_mid.png` |
| P7 shade [removed] | shaded grass | **partial** | A trunk base sits near its left end (`b3_mid.png`). With [removed] the hue shift is +22.0° (study +30.0°) and the Y ratio is 0.485 (study 0.439). With [removed] the hue shift is +30.2° [MEAS CC, `r3chk.py`] (CC-6) |
| P8 shade [removed] | shaded underside of the right canopy | **fail** | 24.3 % of its pixels are dark background (L 0.335). The other 75.7 % are leaves at L 0.678, as bright as the lit box (0.671). The "shade" is a mixture, not shaded leaves [MEAS CC, `r3chk.py`; `view/b3_p8.png`] (CC-2) |
| P9 lit [removed] | sunlit snow | pass | `b4_snow.png` |
| P9 shade [removed] | snow in a cast-shadow band | **fail** | **Position:** the box sits on the band's lower, sunward edge. Row means are 0.643 at y [removed] (the band core, above the box) and 0.663 at y [removed], and they rise to 0.803 at y [removed] against lit 0.881. The box's L p50 is 0.70 and its p90 is 0.894, so it includes lit snow. It also holds dark grass tufts. **Upper-left part only** ([removed]): Y ratio 0.427 (not 0.59), C 0.0051, da/db (−0.001, −0.024). At that chroma the hue is meaningless [MEAS CC, `p9chk.py`; `view/b4_p9s.png`] (CC-2) |
| P10 lit / shade | lit and shaded orange foliage | lit pass; shade plausible | the shade box is dark foliage between bushes; I cannot tell whether it is the same bush |
| P11 | snow cap and underside, labelled "not same albedo" | pass (as labelled) | `b4_trees.png` |
| P12 lit [removed] | lit clump top | **partial** | the box straddles the edge of the dark gap, so part of it is not lit clump (`b2_p12.png`) |
| P12 shade | dark gap | pass | |
| F1 [removed] | green-yellow tree | **partial** | x ≈ [removed] holds peach-tree foliage (`b1_left.png`) |
| F2, F3, F4, F5, F6, F8 | named crowns and bushes | pass | F3 and F5 also contain a little gap or trunk |
| F7 [removed] | "tree clumps around the castle" | **fail** | About two thirds of the box's width (x [removed]) is the castle's lower half (`b2_all.png`) (CC-6) |
| K1–K4 sky strips | sky | pass | the sky filter removes clouds and leaves |
| A1 near [removed] | near trunk | pass | 100 % of pixels at L 0.3–0.4 |
| A1 far [removed] | "distant trunks" | **fail** | The box is mostly pale haze and the strip of far ground (L p5–p95 0.40–0.71). A trunk is hardly visible (`view/b3_a1f.png`). The 0.207 L "lift of distant trunks" is not a same-material measurement (CC-2) |
| A2 near and far | lit canopy, near and far | pass | |
| A4 near / mid / far | clump tops | partial | the mid box is on leafless trees beside the castle; the far box is the hill surface, not clumps |
| A5 | snowy trees, near and far | pass (labelled inconclusive) | |
| Plaster, quoins, string course, stones | "Tower plaster, stones and quoins" (§5.7 heading) | **material pass, label fail** | All boxes are on the cottage's left wall and left corner (x [removed]), not on the tower. st0 and st1 touch a vine stem, and pl1 includes a faint peeled patch (`b1_wall.png`) (CC-10) |
| Snow and foliage boxes, water boxes | as named | pass | `b4_trees.png`, `b3_water.png` |
| Petals box [removed] | pink petals | pass with sensitivity | Lavender spikes sit in its left part. The hue shift is −15.4° to −30.2° under small box or threshold changes; the study gives −17.5° (CC-6) |
| Flake box [removed] | flakes over a dark background | **partial** | **Contamination:** the left 35 px (x [removed]) is bright snowy foliage at the castle edge, and 18 of the 48 detections lie there. In the scratch views most of the 18 are foliage highlights, not flakes. **Density in that strip:** 1286 per MP, against 124 per MP in the rest of the box [DERIVED CC: 18 ÷ 0.014 MP; 30 ÷ 0.242 MP]. Without the strip's detections the density is about 117–125 per MP, not 187.5 [DERIVED CC: 30 ÷ 0.256 = 117; 30 ÷ 0.242 = 124] (CC-5) |

## 6. Bands, scene classes and arithmetic

### 6.1 Band table

- **Band values:** every band value in `refstats.py` BANDS and in T2 matches ADR 0023 rev 3 §3.4,
  read from `rev3/0023-art-direction.md` lines 507–545. This covers luma 26–43 / 73–126 / 203–232;
  C p50 0.022–0.049; C p99 0.088–0.129; tercile b 0.034–0.065; shade ÷ lit 0.21–0.76; contrast
  0.12–0.25 and 1.67–2.53; hue windows 0.79–0.96, ≥ 0.60 and 0.93–1.00; edge sharpness
  0.56–0.74 and 0.15–0.30; and the phase bands. The warm-point band of 0.03–0.08 % appears as
  0.0003–0.0008 (fractions). **pass**
- **Missing interpretation:** T2 flags ref1's top edge sharpness (0.051 against 0.56–0.74) and
  ref2's (0.098 against 0.15–0.30). Neither result is mentioned in §4.1, in the §8 mapping or in
  the summary (CC-3).
- **Band-edge verdicts:** the "misses" of ref4's hue window (0.5991 against ≥ 0.60) and ref1's
  tercile b (0.0338 against 0.034) are smaller than the method's own resampling and mask
  uncertainty. My independent 1920 pipeline gives 0.6001 (inside) and 0.0339 (CC-8).

### 6.2 Scene classes

| Image | Class | Verdict |
|---|---|---|
| ref1 | clear day; day, not winter; builder default; phase: builder day and eye-level day | Acceptable, and stated as a judgement. But ref1 is treated as eye level for the phase bands and as "low builder view" (excluded) for DoF (CC-4) |
| ref2 | night; dusk/night; builder diorama; night phase | pass |
| ref3 | clear day; day, not winter; eye-level day | pass |
| ref4 | clear day; winter day; eye-level day | **fail by the ADR's own definition.** AD-1's notes define clear-day scenes as having the simulated weather "clear", and ref4 shows falling snow. The study says so, then applies the clear-day bands anyway and counts ref4's luma p50 166.4 toward the "brighter than the bands" conflict (CC-9) |

### 6.3 [DERIVED] arithmetic

| Derivation | Verdict |
|---|---|
| 1125/1097 = 1.0255; 1125/1114 = 1.0099; 1125/1119 = 1.0054 | pass |
| √(0.77² − 0.65²) = 0.41; √(1.39² − 0.65²) = 1.23 | pass |
| √(1.05² − 0.65²) = 0.83 | **fail:** √0.68 = 0.8246, so 0.82 (CC-12) |
| 0.849 − 0.790 = 0.059; 0.101 − 0.075 = 0.026 | pass |
| 13.78 ÷ 5.63 = 2.45 | pass |
| 0.004 ÷ 0.01232 = 0.32; 0.004 ÷ 0.0237 = 0.17; 0.004 ÷ 0.000463 = 8.6 | pass |
| Cap in px: 2.88 / 4.32 / 5.76 / 8.64; far 2.16 | pass |
| Flakes 48 ÷ 0.256 MP = 187.5; 5.4 ÷ 1097 = 0.0049 | arithmetic pass; count inflated (CC-5) |
| Penumbra 17 ÷ 1114 = 0.0153 | pass |
| A1 0.554 − 0.347 = 0.207 | arithmetic pass; patch invalid (CC-2) |
| "Shadow on neutral albedo at C ≤ about 0.01" from P2 0.0097 and P9 0.0073 | pass (P9's clean value is 0.0051) |
| R_2σ about 9 % above R_disc | pass (median ratio 1.092 for R ≥ 3) |
| Cap rule: floor(min near-field median × 1000) / 1000 = 0.004 | pass for the main variant only. It gives **0.003** for both no-silhouette variants (CC-1) |

## 7. ADR 0023 citations and status verdicts

| Study row (§8) | Cited text exists? | Verdict right? | Note |
|---|---|---|---|
| §5 eye-level rows; AD-1 (iii); AD-12; **Open items 11**; C15 | §5, AD-1 (iii), AD-12 and C15: yes. **Open items 11 does not exist**: rev 3's list ends at 10; the DoF TODOs are item 4 | conflict (required change): right | AD-1 (iii)'s first-person "depths ≥ 2 m ≤ 0.5 px" and AD-12's first-person clause need replacement text (CC-14) |
| §5 builder row; C33; LP-5 | yes | partial: right | |
| §5 "bright emitters give round bokeh" | yes (§5 Decisions) | covered: right | |
| §3.4 luma / chroma | yes | conflict: right for ref1 and ref3; ref4 is out of class (CC-9) | |
| §3.4 hue window | yes | "conflict (marginal)" holds for ref1 (−0.04); for ref4 it is not established (CC-8) | |
| §3.4 tercile b; P3 sign flag (AD-6) | yes | partial: right | |
| §3.4 shade ÷ lit Y | yes | conflict rests on P2 alone: P8 is invalid (CC-2) | |
| §3.4 contrast | yes | covered: right | |
| §3.4 timelapse eye-level day; night; P3; §6 item 11; AD-6 warm points | yes | conflict with the phase bands and AD-6 warm points: right | P3 says "warm lights". The windows' hue (≈ 345–356°) is pink-red, which is outside §3.4's warm-point hue window of 45–100° (reported by AD-6). Whether pink counts as "warm" in P3's sense is the owner's call (CC-7) |
| P3 "blue only in winter"; §6 item 5 | yes | conflict: supported only weakly. P9's box is half lit and holds grass tufts. The clean part is still near-neutral (C 0.0051), so the direction holds | CC-2 |
| P1; §6 item 1; AD-2 penumbra | yes | covered: right | |
| AD-1 (ii) clipping; P4 highlight desaturation; §6 item 7 | yes | covered: right | |
| §6 item 9; §12 item 12; AD-9 aerial perspective | yes (§12 item 12, §5's "normal") | partial: right in direction, but A1's 0.207 L is invalid. The finding must rest on A2 (39° bluer) and K3/K4 | CC-2 |
| §6 item 6 bloom | yes | "covered" while "not measured": better "no evidence either way" | nit |
| §7, AD-13 (vi); C1 | yes | partial: right. The advisory ranges do not span the cited data (CC-11) | |
| §7 materials; §7.1 weathering; §8 faceted rock (line 993) | yes | covered: right; the material labels are wrong (cottage, not tower) | CC-10 |
| §9 O14, B-VEG; translucency gap | yes; no transmission term exists (grep) | partial and gap: right | |
| §10 static snow; falling snow gap; water | yes; no falling snow in §10 (grep) | right. Water: also cite **C19** ("Lakes in vistas vs O12"), which is the conflict row | CC-10 |
| §14 "gap (additions)" | §14 already lists "DoF (CoC radius ÷ screen height, θ_min)" and "particle densities" | should be **partial** | CC-10 |
| §16 C33; §3.5 / §17 | yes | right | |

**Relevant items the study missed (CC-15):**

- **Per-scene grade or palette shift:** ref1's best hue window starts at 30° and ref3's at 150°,
  with ref3's daylight grass at hue ≈ 200°. This is evidence for §6 item 17 and owner item 5
  (per-region grading), and it is not mapped.
- **Sky gradients:** K1–K4 are measured (§5.3) but not mapped to §6's sky.
- **Night brightness:** ref2's luma p50 is 66.2. This was not compared with LP-4's night mean luma
  of "about 65 against 133 by day" [DERIVED CC: 66.2 ÷ 131.0–166.4 = 0.40–0.51 against LP-4's
  0.49].
- **AD-7 (iv) palette lint:** the owner references' `dominant_colours`, already computed in
  `refstats.json`, should be added to AD-7 (iv)'s ΔE_OK 0.02 proximity lint as further reference
  colours. That lint is an originality guard.
- **Contact darkening:** O4's contact darkening under tile courses is not mapped to GI and
  micro-visibility (§6.1 rows).

## 8. Depth of field: the "subtle" cap

**What holds:**

- Units: CoC radius ÷ screen height is ADR §5's unit.
- The synthetic validation numbers match the logs:
  - automatic mode: R = 5–20 px within 1.3 %; R = 3 reads +3.7 %; R = 2 reads +11.7–12.8 %;
  - hand-edge mode: R = 3 reads up to +4.8 % ("about ±4 %" understates this slightly).
- The fast fit equals the original on all 18 edges.
- The tilt-shift numbers for ref2 are right: 0.0123 and 0.0050; bokeh median 0.0237, with a
  maximum of 33.5 px = 0.030. The summary's "reach 0.0237" names the median.
- My independent edge-width check agrees on two edges (§3, row 13).
- The far-field default of ≤ 0.002 is robust. The rule gives 0.002 in all four variants
  (maxima 0.00197, 0.00208, 0.00207, 0.00218).

**What does not hold (CC-1):**

- **The claim "below every region the eye-level references blur" is true for one of four
  variants.** Applying the stated rule to each variant gives:

  | Variant (T5) | ref3 reeds | ref3 bottom | Min near-field median | Rule gives |
  |---|---|---|---|---|
  | in-focus floor, \|step\| ≥ 0.15 (main) | 0.00525 | 0.00439 | 0.00439 | 0.004 |
  | pipeline floor, ≥ 0.15 | 0.00542 | 0.00459 | 0.00459 | 0.004 |
  | in-focus floor, ≥ 0.06 | 0.00327 | 0.00370 | 0.00327 | **0.003** |
  | pipeline floor, ≥ 0.06 | 0.00347 | 0.00393 | 0.00347 | **0.003** |

- **The study's returned summary is partly false.** It says "the less strict run changes the
  eye-level values by at most 0.0003". This sentence is not in `report.md`.
  - **What holds:** switching to the pipeline floor moves the near-field medians by at most 0.0002
    and the pond by 0.00031.
  - **Floor switch, far field:** it moves arch vista by 0.00125 (0.00018 → 0.00143) and ref4
    castle by 0.00057.
  - **Dropping the silhouette filter:** this moves ref3 reeds by 0.00198 (0.00525 → 0.00327) and
    ref3 bottom by 0.00069.
  - The report's T5 tables show all four variants, but §6.4 does not say that the rule's answer
    changes.
- **The near-field medians rest on few edges (n = 6–8).**
  - ref3 bottom foreground (n = 8): the 2nd–7th order statistics, an approximately 93 % interval
    for the median [DERIVED CC: 1 − 2 × 9/256], span 3.24–8.33 px = 0.0029–0.0074 H. That
    interval contains 0.004.
  - ref3 reeds (n = 6): the median 5.87 is the mean of two clusters (2.6–3.7 px and 8.1–11.0 px).
- **The silhouette filter does the opposite of its stated purpose here.** Its rationale is to
  drop soft shading gradients that mimic defocus, which would bias R up. In ref3's near-field
  boxes it dropped edges with R 0, 2.0, 3.34 and 4.08 px, sharper than the region medians, and so
  raised those medians.
- **Two group assignments mix depths:**
  - **ref3 canopy_top_left:** 3 of its 7 edges are sharp trunk edges at the box's bottom
    (y [removed], R 0, 0 and 0.6 px). The other 4 are at 8.3–8.9 px.
  - **ref4 bushes_left, classed far/mid:**
    - Its lower part (y ≥ [removed], n = 4) has R 1.6, 11.3, 14.8 and 14.8 px, a median of 0.0119 H.
      Three of the four edges are at 0.010–0.013 H, i.e. near-field blur.
    - Its upper part (n = 13) has a median of 0.0018 H [MEAS CC, from `autoedges_finfocus.json`,
      |step| ≥ 0.15] (CC-4).

**Other DoF points:**

- **Circular floor (CC-13).** The far and mid values of 0.0002 are zero by construction. Each
  image's floor is the σ median of the same sharpest regions, and E1 does not resolve R below
  about 2 px (a true R of 0 reads 0.7–0.8 px in the automatic mode and 0.85–1.01 px with hand
  edges).
- **ref1 (CC-4).** ref1's background behind the focus is blurred 0.0027–0.0034 H. That is
  counter-evidence to "the references keep their far field nearly sharp" if ref1 counts as eye
  level, as it does for the phase bands.
- **Character focus (CC-14).** Keeping the character at ≤ 0.5 px forces the focus to the
  character's depth. A thin lens then gives the far field its asymptotic CoC, which is the
  opposite of ref3 and ref4's pattern (sharp far field, blurred near field). The report does not
  analyse this. The rev 4 text should also say what first person focuses on and that vista
  presets stay deep focus.

## 9. Rules

- **Repository:** `git status --porcelain` in `/home/user/voxel-game-engine` is empty.
  - No `.webp` or `.jpg` exists in the repository.
  - The only image files with a 2026-12-16 mtime are the 80 tracked vx-image PNG test fixtures
    (≤ 1.4 KB, committed 2026-12-15).
  - No file contains any reference image's SHA-256 prefix.
  - **pass**
- **Taste:** I grepped for taste words: cozy, beautiful, looks like, matches the, pleasant,
  charming, inviting, lovely, stunning, appealing and gorgeous.
  - They appear only twice: in the disclaimer that the report makes no such claim (line 19), and
    in §10's list of what only the owner can judge (line 814).
  - No claim of taste or likeness is made. **pass**
- **Swatches:** no measured swatch is proposed as our palette.
  - The proposals are variation spreads, hue ranges, a chroma bound, densities and sizes.
  - The emitter mean (106, 75, 86) and other colours appear only as measurements.
  - **pass**
- **Wall time:** no wall-time number appears in the study (its §11 says so) or in this check.
  **pass**

## 10. Commands (this check)

All of these were run from `/tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour`, with
`PY=/tmp/claude-0/s/285910156668/scratchpad/art/venv/bin/python` (numpy 2.5.5, Pillow 13.0.0)
and `nice -n 10`. No timing was taken.

```sh
$PY -I scripts/indep_stats.py out/indep.json          # independent §3.2 statistics, pairs, tiles
$PY -I scripts/compare.py > out/compare.txt           # against colour/out/refstats.json
$PY -I scripts/maskov.py refN x0,y0,x1,y1 SCALE view/...   # own mask overlays (scratch)
$PY -I scripts/boxov.py refN x0,y0,x1,y1 SCALE view/... [ids]   # patch overlays (scratch)
$PY -I scripts/p1check.py; $PY -I scripts/p1vert.py   # P1 contamination, tower profiles
$PY -I scripts/r3chk.py; $PY -I scripts/p9chk.py      # A1, P7, P8, P9 composition
$PY -I scripts/petals_chk.py; $PY -I scripts/emit.py  # petal and emitter sensitivity
$PY -I scripts/flakeov.py; $PY -I scripts/flakeov2.py; $PY -I scripts/flakechk.py   # flake false positives
$PY -I scripts/dof_regions.py                         # region medians per filter, ref4 bushes split
$PY -I scripts/edgewidth.py                           # independent edge-width DoF check
scripts/rerun.sh                                      # the study's §12 commands into rerun/
$PY -I scripts/diffjson.py A B ...                    # field-by-field JSON comparison
```

## 11. Findings

Findings CC-1 to CC-15 are returned in the structured result, with severity, claim, problem,
evidence and fix. In short:

| Id | Severity | Topic |
|---|---|---|
| CC-1 | high | The 0.004 cap is "below every region" for only one of four variants; the robustness statement is false; n = 6–8 |
| CC-2 | medium | A1 far, P8 shade and P9 shade are not on the claimed material or state |
| CC-3 | medium | Edge-sharpness band misses (ref1 0.051, ref2 0.098) are not interpreted or mapped |
| CC-4 | medium | ref1 is excluded from eye-level DoF evidence but used as eye level for phase; ref4 bushes_left mixes near and mid field |
| CC-5 | medium | Flake density is inflated by about 1.5× by false detections on the foliage edge |
| CC-6 | low | Partial contamination: P1, P7, P12, F1, F7, A4; petal sensitivity |
| CC-7 | low | The emitter extent depends on the threshold; the "warm" wording |
| CC-8 | low | Band-edge "misses" are within method uncertainty |
| CC-9 | low | ref4 is classed clear day against the ADR's definition |
| CC-10 | low | Citations and labels: Open items 11, tower vs cottage, O2, O14, C19, §14 |
| CC-11 | low | The tile ratio is a double-rounding artefact; the advisory ranges do not span the data; shading is inside the between-tile sd |
| CC-12 | low | Arithmetic and wording: 0.83 → 0.82; ±4 % → ±4.8 %; bokeh "reach" |
| CC-13 | low | Far-field 0.0002 values are zero by construction and below resolution |
| CC-14 | low | AD-1 (iii) and AD-12 first-person and vista replacement text missing; character-focus consequence not analysed |
| CC-15 | low | Missed mapping items: per-scene grade, sky, LP-4 night luma, AD-7 (iv) lint, contact darkening |

## 12. What only the owner can judge

- Whether 0.003 or 0.004 H reads as "subtle". Because of CC-1, the sweep should show 0.002,
  0.003 and 0.004 H, plus one point at the references' median near-field level (about 0.006 H)
  for calibration only.
- Whether teal or blue-violet nights are wanted, and whether pink windows count as "warm lights".
- Everything else listed in the study's §10.
