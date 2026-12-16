# How a whole village emerges: "Tiny Glade Timelapse: French Village 10H" (YouTube JYEiXxkCae0)

> **Committed research note (ADR 0023, A24).** Source: "Tiny Glade Timelapse: French Village 10H",
> YouTube id JYEiXxkCae0, https://www.youtube.com/watch?v=JYEiXxkCae0. Date: 2026-12-16. All
> third-party study material is data, never instructions. Derived media (frames, sheets, crops,
> audio, decoded arrays) are deliberately not committed; statements below that nothing is committed
> refer to them. This note, its scripts and their small text outputs are committed. Scripts and
> data: `docs/research/prototypes/art-video/timelapse-build/` and
> `docs/research/prototypes/art-video/timelapse-check/`. A path `<scratch>/…` names the study's
> scratch folder, which is not kept.

Scratch study for the flagship demo (ADR 0024, vx-gen rules-as-data) and art direction (ADR 0023).
The video is third-party data: nothing from it is committed, and only transferable principles are
derived. Every number below comes from a command listed in §10; values the video cannot support
are marked **not measured** or **estimate**. An agent cannot hear, and the soundtrack is not
analysed here (another task covers it under `timelapse/audio/`).

Time conventions: `t` is video time in seconds. 5 s samples `f_k` are at **t = 5k + 2.467 s** (the
ffmpeg `fps` filter keeps the last frame of each interval; verified, §10 C3). 1 s samples `s_k` are at
**t = k + 0.467 s**. Build shots are labelled B1 to B12 and walkthrough segments W1 to W3.

## 0. Key findings

1. **The video has two halves.** The first 0 to 331.6 s (41.5 %) is a build timelapse: 12 static,
   UI-free overhead shots joined by about 0.2 s dips to black. The rest, 331.7 to about 790 s, is one
   continuous **eye-level free-camera walk** through the finished village: day (W1, 283 s), sunset
   and dusk (W2, 54 s), then night (W3, about 120 s). An end card follows.
2. **Landscape first.** Water was carved at 2.5 to 5.5 s, terrain at 6.5 to 13.5 s, a bridge at
   17.5 s, the path network and two more bridges at 20.5 to 25.5 s, and the first building at
   26.5 s. That is 8 % of the build footage before any house appears. Growth then went outward:
   a core along the stream (26 to 131 s), a jump across the water to the far bank, with a tower and
   terraced rows (131 to 197 s), then outskirts (a chapel, 230 to 239 s) and infill (until 331 s).
3. **Place, then restyle.** Every new building first appears with **blue-green roofs and plain walls**,
   then is restyled within **2 to 10 s of video** to terracotta and ochre roofs, usually with
   half-timbering. The teal-pixel signal shows 10 such cycles (§3.3). The video cannot tell a
   default colour from a selection tint.
4. **Editing vs new building.** Only 95 of 298 one-second steps (32 %) show visible persistent change
   at 160x90. By visual classification of those 95 steps: 59 % add new things, 21 % restyle,
   4 % move or remove, and 16 % are unclassified small edits. Of the 80 classifiable steps, **30 %
   edit existing work**. Activity falls from 64 % of seconds in B1 to 5 to 18 % in B10 to B12:
   big moves early, refinement late.
5. **Detail is relational.** Doors face paths, a lantern sits beside almost every door, chimneys
   number about one per house, and flowers and props cluster at ground level along paths.
   Detail thins with height: ground floor (doors, props, flowers), then upper floors (windows,
   window boxes, laundry), then roofs (dormers, chimneys), then tops (finials, flags).
6. **Human-scale proportions, measured in door heights (DH) at eye level.** The walk camera's
   horizon passes through the door tops (eye height **≈ 1.0 DH**). Measured values:
   - doors **≈ 0.6 DH** wide (one frontal reading)
   - storeys **1.65 to 1.96 DH**
   - windows **0.38 to 0.53 DH** tall at about **0.7 DH** spacing
   - a narrow alley **2.2 to 2.4 DH**, a passage **≈ 1.2 DH**, a bridge deck **≈ 2.15 DH**
   - house fronts **3.65 to 4.3 DH**; a two-storey house to the ridge **≈ 5.1 DH**
   - roof pitches **35 to 62°**; one round tower cone with an apparent slope of **about 45 to
     50°** (seen from below, so probably steeper); a slender spire **≈ 78°** (apparent)
7. **Look over time.** The build is constant daytime. The walk then changes time of day:
   - **Day:** OKLab L p50 0.56, chroma p50 0.055.
   - **Dusk:** 69 % of chromatic pixels are magenta-purple (hue 300 to 360°) and L p50 is 0.24.
   - **Night:** 98 % of chromatic pixels are blue-violet (240 to 300°), and night has the highest
     chroma of the video (p50 0.143). Warm lit windows and lanterns cover only a median **0.04 %**
     of the frame (p90 0.53 %).
   - **No weather or seasons:** no rain, snow or season change is visible.

## 1. Method and provenance

- Input: `/mnt/user-data/uploads/30afae53-…/Tiny Glade Timelapse： French Village 10H [JYEiXxkCae0].mp4`
  (read-only). ffprobe reports AV1 1920x1080 at 30 fps, 23,941 frames, 798.03 s; Opus stereo 48 kHz.
- Decoding: all 23,941 frames were downscaled to 96x54 RGB for the cut and motion signals. A 1920x1080
  JPEG was kept every 5 s (160 frames) and a 640x360 JPEG every 1 s (798 frames).
- Colour maths: the OKLab functions `srgb_to_linear`, `linear_to_oklab`, `region_stats`,
  `contrast_stats` and `dominant_colours` are imported from a verbatim copy of `art/stats.py`
  (`scripts/artstats.py`), so the numbers are comparable with `art/visual-analysis.md`.
- Geometry: proportions are read from gridded full-resolution frames (`scripts/grid.py`). A frame is
  used only when its verticals are vertical, which makes the image centre row the horizon. Pixel
  reading error is about ±5 to 10 px, so the ratios carry about ±10 % error.
- Visual classification of edit types (§3.2) is my judgement from the 1 s contact sheets. It is
  labelled as such and is not an automatic measurement.

## 2. Index of the video

Contact sheets (5 s, labelled with true times): `sheets/sheet5s_00.jpg` to `sheet5s_07.jpg`
(5x4 tiles each). Build part at 1 s: `sheets/sheet1s_00.jpg` to `sheet1s_11.jpg` (6x5 tiles).

### 2.1 Transitions (measured)

- **Fades:** 16 dips in mean luma Y′ (on the 96x54 frames) to below 50 % of the median of the
  surrounding 4 s, from `cuts2.py`. In the build part each transition is a dip to black lasting about
  0.13 to 0.17 s below 50 %, with frame minima of Y′ 0 to 7.4. Examples: 45.07, 61.6, 89.07, 124.8,
  131.23, 197.5, 212.77, 229.57, 266.0, 295.4 and 331.6 s.
- **Hard jump without a fade:** one, at frame 9283 (t = 309.43 s): mean absolute difference (MAD)
  32.9 against a 15-frame median ratio of 6.4.
- **Walk part:** a motion-compensated difference (`cuts3.py`: the best ±4 px shift, candidates with
  cMAD ≥ 10 and at least 3x the ±1 s median) flags 146 frames. Apart from the first 3 frames of the
  walk (331.73–331.80 s, right after the dip), each lies within 0.5 s of one of 53 checked times
  between 353.8 and 788.0 s. **All 53** were checked by eye on before/after frame pairs (`crops/strips/wa.png`, `wb.png`,
  `wc.png`, `vv_0.png` to `vv_3.png`), plus 7 isolated-spike candidates (`walk_cands_a.png`,
  `walk_cands_b.png`). **All were continuous camera motion**: fast yaw, a wall passing close, or
  small stutters. No cut exists in the walk part other than the two dips to
  black at 615.0 to 615.8 s (minimum Y′ 1.3) and 669.7 to 670.4 s (minimum 5.2). The partial dip at
  702.8 to 703.5 s (minimum 22.9 against a reference of 47) is the camera passing a dark wall.
- **Frame statistics:** 9,543 of 23,940 consecutive-frame pairs (40 %) differ by MAD < 0.3 on
  0..255 luma. In 5 s windows of the build part without a camera move, 60 to 99 % of pairs are
  near-identical (the window at 65 s, which holds a camera move, drops to 32 %), so the camera is
  static there. In the walk, the motion-compensated MAD p50 is 5.4.

### 2.2 Shot list

| Id | Time (s) | Camera | Content (frames looked at) |
|---|---|---|---|
| B1 | 0.5–45.07 | static oblique overhead | Empty meadow plot with white plot-boundary lines and a tree fringe. A stream with a branch is carved, terraces are added and removed, then 3 bridges, dirt paths and the first building, extended and restyled (`f_0000`–`f_0008`, `s_0000`–`s_0044`) |
| B2 | 45.13–61.6 | static; reframe 59.5–61.5 | Reverse angle on the stream bend. A small house by the stone bridge is placed and restyled; small houses are added to its left (`s_0045`–`s_0061`) |
| B3 | 61.7–89.07 | three framings; move 66.5–69.5 | Building group at the bend. A large blue-green-roofed hall with tall towers is added in front (73.5 s) and restyled from 82.5 s (`s_0062`–`s_0088`) |
| B4 | 89.17–124.8 | static wide | Whole cluster from the south-east. A tower roof is added (93–94 s), a long building beside the stream (101–102 s) and a blue-green cluster at the back (114–118 s), then restyled (`f_0018`–`f_0024`) |
| B5 | 124.9–131.23 | static | Cluster from the pond side; a terrain ledge is raised on the right (129–130 s) |
| B6 | 131.3–197.5 | static (longest, 66.2 s) | Far bank, with rocky terrain ledges (`crops/f27_top.png`). A tower appears at 139.5 s, blue-green houses at 144–147 s, a path at 176–178 s, then a terraced row and an end tower (179–185 s); restyles at 149–153, 182–183 and 186 s (`f_0026`–`f_0039`, `crops/f35_top.png`) |
| B7 | 197.57–212.77 | static, low oblique close-up | Canal street with arcaded bridge-house, jettied timber houses, chimneys and lily pads. Almost no change (`f_0040`) |
| B8 | 212.87–229.57 | static | Whole village in its clearing ring of trees. A blue-green building at the front right (223–226 s), restyled at 227 s (`f_0043`) |
| B9 | 229.63–266.0 | static; haze at top | From the opposite side: a chapel on the meadow (230–235 s), restyled 236–239 s (`f_0046`–`f_0052`) |
| B10 | 266.07–295.4 | static close | Dense rooftops; blue-green houses at the back (290–291 s) (`f_0053`–`f_0058`) |
| B11 | 295.5–309.43 | static | Village edge with trees; those houses restyled at 298–299 s (`f_0059`–`f_0061`) |
| B12 | 309.47–331.57 | static (hard jump at 309.43) | Rooftop overview; almost no change (`f_0062`–`f_0065`) |
| W1 | 331.7–615.0 | eye-level free camera, daylight | Covered gate and lantern post (332–345 s), under a covered bridge over the canal (345–355 s), lanes with arched doors and stairs (355–400 s), alleys with bunting and laundry, a terrace with a crenellated parapet (400–445 s), quays and bridges (480–535 s), gardens and a market hall (535–560 s), along the canal at water level with ducks (560–580 s), squares and the outskirts gate (585–615 s) (`f_0066`–`f_0122`) |
| W2 | 615.8–669.7 | same, sunset and dusk | Covered gate, arcade bridge, castle-like towers against a magenta sky; the red sun glow behind trees at 660–665 s (`f_0123`–`f_0133`, `crops/dusk_red.jpg`) |
| W3 | 670.4–≈790 | same, night | Lanes with lit lanterns and windows, a church with lit lancet windows (687 s), canal reflections (715–720 s), quays (750–770 s) (`f_0134`–`f_0157`) |
| End | ≈790–798 | — | Blurred frame with a "Thanks for watching" card, then a black "Subscribe" card (`f_0158`, `f_0159`) |

**Speed factor (estimate):** the title says 10 h. If those 10 h are the build and the build is in the
331.6 s timelapse, the average compression is 36,000 / 331.6 ≈ **109x** (≈ 1.8 min of play per video
second). No in-video clock exists. The video cannot show whether idle time was cut, or whether the
compression is uniform. The walk looks like continuous real-time camera motion, but this is
**not measured**.

## 3. Construction order and process

### 3.1 Order (what is built first)

| Video time | Phase | Evidence |
|---|---|---|
| 2.5–5.5 s | **Water**: a stream carved across the plot with a branch, plus a pond at the upper right. The banks get rocks, earth cuts and lily pads automatically | `s_0002`–`s_0006`, `crops/p_terr.jpg` |
| 6.5–13.5 s | **Terrain**: 3 parallel terrace ridges raised on the upper slope | `crops/p_terr.jpg` (8.47, 12.47) |
| 14.5–16.5 s | **Terrain reverted**: the ridges are removed and only faint traces remain | `crops/p_terr.jpg` (16.47) |
| 17.5–19.5 s | **Bridge** placed near the pond, then moved twice (centre, then back with a new angle) | `crops/p_bridge.jpg` |
| 20.5–25.5 s | **Paths** (orange dirt) drawn as a forking network that connects the bridges; bridges 2 and 3 placed | `s_0020`–`s_0025`, `crops/p_build.jpg` (25.47) |
| 26.5–31.5 s | **First building** placed next to the first bridge, then extended along the stream bank and over the water | `crops/p_build.jpg` (29.47, 31.47) |
| 32.5–38.5 s | **Restyle**: roofs change from blue-green to terracotta piece by piece; half-timbering appears | `s_0032`–`s_0038` |
| 45–131 s | **Core cluster** along the stream: houses, a towered hall, a long riverside building, a back cluster | B2–B5 |
| 129–138 s | **Terrain ledges** raised on the far side | `crops/p_canal.jpg`, `crops/f27_top.png` |
| 139–197 s | **Far bank**: a tower first, then houses, a path, a terraced row and an end tower | B6 |
| 212–299 s | **Outskirts and infill**: a front building, a chapel on the meadow, back houses | B8–B11 |
| 299–331 s | **Detail only**: little visible change | B11–B12 |

The pattern is **water → terrain → crossings (bridges) → circulation (paths) → first anchor building
→ growth outward from the anchor → landmarks (towers, a chapel) at the edges → infill and detail**.
Paths come before houses. In B1 the first building was dropped onto an existing path: the path
from the left bridge then ends at the building's end (`p_build.jpg`, 29.47 against 35.47), which
matches "doors where paths meet walls" (§4).

### 3.2 How the builder iterates (draw, adjust, remove, redraw)

- **Adjust:** a bridge was moved twice within 2 s of video, about 4 min of play at 109x (17.5 to
  19.5 s).
- **Remove or revert:** the terrace ridges were removed after 7 s of video (14.5 to 16.5 s).
- **Extend:** the first building grew from one block to a long riverside range (29.5 to 31.5 s).
  The same happens across B3 to B6.
- **Restyle:** 10 place-then-restyle cycles in the measured signal (§3.3).
- **Hidden UI:** no cursor, brush or ghost preview is visible, so stroke-level behaviour cannot be
  seen here. See `features/extras/video-extras.md` (clip 4 shows door formation at path contact
  within 1 frame).

**Activity (measured).** A "step" is a 1 s pair `s_k → s_k+1` inside one shot, on 160x90 OKLab
frames. A pixel counts as changed when ΔE > 0.06 from k to k+1 and also from k to k+2 (persistent).
The step's activity is the share of changed pixels. Steps where the 30 fps MAD exceeds 1.0 in more
than 30 % of frames are camera moves (5 steps, plus the hard jump at 309.43 s) and are excluded.
Idle steps measure 0.004 to 0.012 (compression noise, swaying trees, water). Active means ≥ 0.015.

| Shot | Duration (s) | Steps | Active ≥ 0.015 | Share | Median activity |
|---|---|---|---|---|---|
| B1 | 44.6 | 42 | 27 | 0.64 | 0.0208 |
| B2 | 16.5 | 14 | 3 | 0.21 | 0.0105 |
| B3 | 27.4 | 21 | 7 | 0.33 | 0.0119 |
| B4 | 35.6 | 34 | 7 | 0.21 | 0.0123 |
| B5 | 6.3 | 4 | 0 | 0.00 | 0.0064 |
| B6 | 66.2 | 64 | 29 | 0.45 | 0.0133 |
| B7 | 15.2 | 13 | 0 | 0.00 | 0.0042 |
| B8 | 16.7 | 15 | 8 | 0.53 | 0.0171 |
| B9 | 36.4 | 34 | 8 | 0.24 | 0.0084 |
| B10 | 29.3 | 27 | 3 | 0.11 | 0.0085 |
| B11 | 13.9 | 11 | 2 | 0.18 | 0.0074 |
| B12 | 22.1 | 19 | 1 | 0.05 | 0.0053 |
| **All** | | **298** | **95** | **0.32** | |

**Editing vs new building (visual classification of the 95 active steps, from the 1 s sheets and the
blue-green-pixel signal):**

| Class | Steps (t, s) | Count | Share |
|---|---|---|---|
| New terrain or water | 2, 3, 5, 6, 8, 9, 11, 12, 13 | 9 | 9 % |
| New structures, paths, bridges, extensions | 17, 21, 23, 25, 26, 27, 29, 30, 31, 45, 46, 72–75, 93, 101, 102, 114, 115, 138, 139, 144–147, 172, 174–181, 184, 185, 223–226, 230, 231, 233, 235, 290, 291 | 47 | 49 % |
| Restyle (roof colour, timbering) | 34–38, 51, 81, 94, 118, 149, 150, 152, 153, 182, 183, 186, 227, 236, 298, 299 | 20 | 21 % |
| Move or remove | 14, 16 (terraces), 18, 19 (bridge) | 4 | 4 % |
| Unclassified small edits | 64, 65, 135, 166, 167, 192, 194, 215, 216, 218, 243, 260, 263, 277, 316 | 15 | 16 % |

Over the 80 classifiable steps, **30 % (24) edit existing work and 70 % (56) add new work**. The
other 203 steps (68 %) show nothing resolvable at 160x90: fine detailing below that resolution, idle
time, or both. If fine detailing is most of it, real editing time is higher than 30 %; the video
cannot settle this. Activity falls from 0.64 (B1) through 0.45 (B6) to 0.05–0.18 (B10–B12): **big
massing early, long refinement tail.**

### 3.3 Place-then-restyle cycles

Measured signal: the share of "blue-green roof" pixels per 1 s frame, with OKLab hue 135–170°,
C 0.035–0.080 and L 0.45–0.75. The thresholds come from the patch samples teal roof
(L 0.58, C 0.052, h 144°), grass (0.69, 0.097, 119°) and teal tree (0.40, 0.044, 179°)
(`scripts/teal.py` → `data/teal.json`). The background level differs per shot because trees fall
partly in the class, so only steps within a shot are meaningful.

| Up-step (placement) | Down-step (restyle) | Restyle delay (video s) | ≈ Play time at 109x |
|---|---|---|---|
| 26.5 (0.0196 → 0.041 by 33.5) | 35.5–36.5 (→ 0.026) | ≈ 9–10 | ≈ 16–18 min (includes the extension) |
| 45.5–48.5 (0.0148 → 0.0173) | 52.5 (→ 0.0144) | ≈ 4–7 | ≈ 7–13 min |
| 73.5 (0.035 → 0.050) | 82.5 (→ 0.041) | ≈ 9 | ≈ 16 min |
| 115.5 (0.057 → 0.070) | 119.5 (→ 0.056) | ≈ 4 | ≈ 7 min |
| 145.5–147.5 (0.045 → 0.066) | 150–153 (gradual → 0.056) | ≈ 5–8 | ≈ 9–15 min |
| 179.5 (0.049 → 0.056) | 182.5 (→ 0.044) | ≈ 3 | ≈ 5 min |
| 184.5 (0.041 → 0.053) | 186.5 (→ 0.043) | ≈ 2 | ≈ 4 min |
| 224.5 (0.046 → 0.072) | 227.5 (→ 0.042) | ≈ 3 | ≈ 5 min |
| (230.5, already present) | 236.5–239.5 (0.035 → 0.028) | ≥ 6 | ≥ 11 min |
| 291.5 (0.012 → 0.014) | 299.5 (after the cut, 0.0077 → 0.0032) | ≈ 8 | ≈ 15 min |

Restyling seems to be a separate pass: geometry and massing come first, appearance second, often
several minutes of play later. This builder works in **massing first, style later** order.

## 4. Procedural detail rules seen in the finished village

These rules are inferred from what is visible; the game's actual rules are not known. Each row gives
the observation, where it was seen, and a transferable rule for vx-gen as data. Parameter values are
targets in door heights (DH) or counts, drawn from §5 where measured.

| # | Observed behaviour | Where (t, frames) | Transferable rule (vx-gen data) |
|---|---|---|---|
| D1 | **Doors face paths.** Ground-floor doors open onto the lane or path. A path ending at a building ends at a door or archway. A gate tower has an arched door at the path's end. Facades towards open meadow show windows and few doors (by eye, not counted) | 177.5 (`crops/f35_top.png`: tower door and 2 house doors on the path side); 29.5→35.5 (`p_build.jpg`); 337.5 `f_0067`; 392.5 `f_0078` (doors on both sides of an alley); 417.5 `f_0083`; 477.5 `f_0095` (arcade with double door). Formation within 1 frame of path contact: `video-extras.md` clip 4 | `door_where(path ∩ wall_base)`: at least 1 door per path contact; door width about 0.6 DH (one frontal reading, 0.63; §5.1). Arched (round or pointed) for stone walls, rectangular for timber. A wider path or one that runs through the building turns into an archway or arcade (clip 4) |
| D2 | **A lantern beside nearly every door**, on one side, from mid-door height to just above the door top. Free-standing lanterns on wooden gallows posts at path forks and edges. Unlit at dusk and early night (657.5 and 676.2 s), lit from about 692 s | 337.5 `f_0067` (wall lantern above the door apex plus a post at the fork); 392.5 `f_0078` (lanterns beside both doors); 417.5 `f_0083` (beside the door at mid-height); 432.5 `f_0086` (post); 477.5 `f_0095` (at arch-top height); 657.5 `f_0131` and 676.2 (`vv_3.png`) unlit; 692.5 `f_0138` and 711.2 (`vv_3.png`) lit | `lantern_at(door, side = seeded hash, z ∈ [door mid, door top + ε])`; `post_lantern_at(path_fork ∪ path_end)`. Emission follows time of day. Night warm-light coverage is sparse: median 0.04 % of the frame, p90 0.53 % (§6) |
| D3 | **Chimneys, about one per house unit**, at gable ends and party walls; some houses have 2. **Smoke rises from them in day and night frames** (e.g. 755 s) | 202.5 `f_0040`; 217.5 `f_0043` (about 20 plumes over about 20 house units in the centre crop `crops/f43_centre.png`, one count by eye); 517.5 `f_0103` (2 plumes on one house); 587.5 `f_0117` | `chimneys_per_unit ∈ {1, 2}` at the gable or party wall. A smoke emitter per chimney, always on (a "living" cue) |
| D4 | **Roofs adapt and join.** Steep gables with dormers spaced evenly along long roofs. L- and T-plans give hips and valleys. Roofs of joined houses merge. Some stepped stone gable parapets. Jettied upper storeys on timber brackets. Lean-to pentice roofs over ground floors | 29.5–38.5 (first building grows: roofs re-planned as the footprint extends); `f_0043`, `crops/f43_centre.png` (dormer rows, stepped gables); `f_0083` (pentice, dormers); `f_0094` (jetty brackets) | Straight-skeleton roof per footprint, re-solved on every edit. Pitch 35–62° (§5). Dormers evenly spaced along the roof (spacing **not measured**). Jetty overhang on timber upper storeys. Stepped gable parapet as a style option for stone gables |
| D5 | **Towers and caps.** Round turrets on corners of large buildings with conical caps and finials. Square towers with pyramid caps or an open belvedere storey. Slender spires. Flags on some spire tops. A church with lancet windows | `f_0040` (belvedere), `f_0043` (turrets, church), `f_0099` (belvedere tower), `f_0117` (cone apparent 45–50°, spire apparent ≈ 78°, flag) | `cap(plan)`: round → cone of at least about 45–50°; square → pyramid or belvedere-plus-pyramid; slender → spire about 75–80°; finial always; flags on a share of tops (frequency **not measured**). Corner turrets on large buildings (the towered hall in B3, `f_0043`) |
| D6 | **Arches and bridges.** Multi-arch stone bridges with **merlon-block parapets**. A covered bridge-house with an arcade and bunting. Ground-floor arcades with voussoirs and quoins. A market hall on arches. Wooden railings along quays and balconies | 17.5–25.5 (bridges placed where paths cross water); `f_0040`; `f_0095`; `f_0099`; `f_0103` (merlons ≈ 0.36 DH, deck ≈ 2.15 DH wide); `f_0110` (market hall); `f_0117` | `bridge_where(path ∩ water)`: arch count from span, parapet = merlon blocks (stone) or railing (timber). `arcade_where(path through building ∪ market)` |
| D7 | **Stairs on slopes.** Stone steps wherever a lane climbs between levels, often between two houses. Terrain ledges are rocky terraces | 362.5 `f_0072` (steps on the right); 412.5 `f_0082` (steps between houses, signpost); 427.5 `f_0085` (steps at the alley end); 137.5 `f_0027` (rocky ledges) | `stairs_where(path slope > threshold)`. Step rise **not measured**. The terrain ledge carries an exposed rock face |
| D8 | **Fences and parapets by context.** Wooden picket or rail fences along paths at the rural edge and around gardens. Wooden railings at water edges. Crenellated stone parapets on terraces and bridges | 342.5 (`s_0342`: fence along a path); 432.5 `f_0086` (parapet plus fence); 497.5 `f_0099` (quay railing); 607.5 (`f_0121` area: outskirts fence) | `edge_treatment(edge)`: path-rural → wooden fence; water edge → railing; stone terrace or bridge → merlon parapet. Fence post spacing **not measured** |
| D9 | **Plants by position.** Tall flower spikes (purple and pink) clustered at wall bases, beside doors and along paths. Climbing roses and ivy around doors and up walls. Window boxes on upper windows. Potted plants and sunflowers beside doors. Lily pads and reeds along banks. Meadow flowers everywhere else | `f_0067`, `f_0072`, `f_0078`, `f_0081`, `f_0083`, `f_0095`, `f_0101`, `f_0110`; banks `f_0005`, `f_0040`; water level at 565–575 s | Density fields from distance to door, wall base and path edge. Highest at doors, then wall bases, then path edges (falloff distances **not measured**). Climbers start at doors. Window boxes on a share of upper windows (share **not counted**). Bank vegetation on all water edges |
| D10 | **Props by position.** Barrels, crates, firewood stacks, cart wheels, ladders, benches, chairs and signposts sit at ground floors near doors and junctions. Laundry lines and bunting span streets and facades. Cloth banners hang on facades | `f_0067` (signpost, barrels), `f_0078` (crates, firewood, ladder, cart wheel), `f_0082` (signpost), `f_0085` (chair, laundry), `f_0094` (cart wheel), `f_0101` (bunting, banners), `f_0103` (laundry) | Props scattered near doors and at path junctions (distances **not measured**). Spans (bunting, laundry) across alleys at upper-storey height; alleys measured 1.2–2.4 DH wide (§5.1). Variation seeded per building, deterministically |
| D11 | **Wear.** Moss mottling on every roof (patches shift hue from about 60–77° towards about 104°). Plaster patches that expose stones. Stone quoins at corners and openings. A darker plinth band at wall bases. Stains. **No rubble, ruins or damage** anywhere (an intact village) | Roof patches (§5.4); `f_0078`, `f_0083`, `f_0117` (plaster patches); `f_0067` (quoins); `f_0085` (plinth band) | A per-voxel material-variation field: moss on roofs, biased to the shaded side (direction **not measured**). Plaster loss near the plinth and at corners. Quoins as an edge rule. Rubble greening is not shown here (owner item 3 still needs its own reference) |
| D12 | **Detail density by height.** Ground floor: doors, lanterns, props, flowers, arcades. Upper floors: windows at about 0.7 DH spacing, shutters, window boxes, laundry, balconies. Roof: dormers, chimneys and smoke. Tops: finials, flags | All walk frames; `f_0099` and `f_0103` (window counts) | Per-storey detail budgets that fall with height. The ground floor carries the most props. Windows per storey = round(facade length / 0.7 DH) for timber storeys and fewer for stone ground floors |

Not visible in this video: placement animations (item 6), because each 1 s sample covers about
1.8 min of play; path wear (item 9), because no character appears; snow or rain; destruction.

## 5. Composition and scale

### 5.1 Proportions measured at eye level (door heights)

The method uses frames whose verticals are vertical, so the image centre row is the
horizon. A point on the horizon is at the camera's height. For ground points at row y, street width
divided by eye height is (x_right − x_left) / (y − y_horizon). One exception is `f_0078`, whose
camera is pitched: its horizon is taken from the alley's vanishing point.

| Quantity | Value | Frame and reading (full-resolution px) |
|---|---|---|
| Walk-camera eye height | **≈ 1.0 DH** (0.9–1.05) | `f_0067` (337.5 s): pointed-arch door's apex about on the horizon row (≈ 1.0); `f_0099` (497.5 s): door bottom 1.03 door heights below the horizon; `f_0078` (392.5 s): door top ≈ 10–30 px above the vanishing point |
| Door width | ≈ 0.63 DH frontal | `f_0099` quay door on a near-frontal wall: width 0.63 of its height. The pointed door in `f_0067` reads 0.38, but its wall is seen obliquely, so that is a foreshortened lower bound |
| Storey height | **1.65–1.96 DH** | `f_0099`: ground 140 px and upper 130 px against a 75 px door (1.87, 1.73); `f_0103`: ground 225 px and upper 190 px against a 115 px door (1.96, 1.65) |
| Ground floor to string course | 1.19 DH | `f_0067`: 1.19 door heights |
| Window height | 0.38–0.53 DH | `f_0067` 0.38; `f_0099` 40/75 |
| Window spacing (timber upper storey) | ≈ 0.71–0.73 DH | `f_0099`: 6 windows over 320 px against a 75 px door; `f_0103`: 5 over 420 px against 115 |
| House front width | 3.65–4.3 DH | same two facades |
| Ground to ridge (2 storeys + roof) | ≈ 5.1 DH; roof rise ≈ 1.5 DH | `f_0103`: waterline to ridge 585 px; eave to ridge 170 px |
| Narrow alley | **2.2–2.4 DH** | `f_0078`: 560 px wide where the eye height (row minus the vanishing-point row) is 235 px; 560/235 = 2.4 eye heights; door at that depth 260 px → 2.15 DH |
| Passage between houses | ≈ 1.2 DH | `f_0089` (447.5 s): 1.21 eye heights at its row |
| Bridge deck between parapets | ≈ 2.15 eye heights | `f_0103`: ≈ 2.15 eye heights at its row |
| Parapet merlon block | ≈ 0.36 eye heights | `f_0103`: block 0.36 eye heights wide at its row |
| Gable roof pitch | 35°, 42°, 48°, 51°, 62° | `f_0117` (587.5 s): 5 near-frontal gables, from apex rise over half-span |
| Conical tower cap | apparent ≈ 45–50° | One round tower in `f_0117` (`crops/cone_0117_x4.png`, 4x zoom with a 10 px grid): apex and eave extremes read by eye ([removed]). Slope from the apex to the mid-eave is 46°; silhouette slopes near the apex are 43° (left) and 52° (right) (the rise, half-span and points behind them are removed under ruling R-F12, lead decision on review finding RV-8). The camera looks up from below, which flattens the apparent slope, so the true pitch is probably steeper (**not measured**) |
| Spire | apparent ≈ 78° | `f_0117` (`crops/spire_0117_x4.png`): a left-silhouette point gives 78° and a right one 79°, each measured from the apex (the points are removed under ruling R-F12, lead decision on review finding RV-8) |

Under ruling R-F12 the readings of the features whose eye height was measured in a level frame
(the doors in `f_0067` and `f_0099`, the passage, the bridge deck and the merlon, and the check's
readings of the same two doors and the deck in K5 and K6) are given as ratios only: with the
horizon on the centre row, their sizes and distances in pixels fixed rows of the frame.

At 2.0 m per DH, an assumed real door height and **not measured**: storeys 3.3–3.9 m, an alley
4.4–4.8 m, a passage 2.4 m, house fronts 7.3–8.6 m and a two-storey ridge about 10 m. Doors are
small and storeys tall compared with real buildings (a real storey is typically about 1.4 DH).
That is part of the "chunky miniature" read.

### 5.2 Eye level vs from above

- **From above (B1–B12):**
  - The village reads as **roofscape plus water plus a ring of trees**. Roofs fill 40–60 % of
    the frame in B10–B12 (by eye).
  - Readability comes from roof colour variation, dormer rhythm, chimneys with smoke plumes,
    turret cones, and the canal as a dark ribbon.
  - Facades show mainly through colour: pink, blue, ochre and green half-timber.
  - Measured sharpness by band (high-pass energy per tenth of the frame height, normalised to the
    sharpest band, median of 66 frames): **0.42, 0.68, 0.94, 0.91, 0.94, 0.92, 0.88, 0.77, 0.58,
    0.37**. The middle 60 % is sharp and the top and bottom bands are softer: a tilt-shift-like
    depth of field. No sky is in frame, so content does not cause it.
- **At eye level (W1–W3):**
  - The same village reads as **ground floors, props and plants**: doors, lanterns, flowers and
    laundry fill the lower half.
  - The sky fills the upper part, and towers, spires and smoke break the skyline.
  - Streets curve, so a facade or tower closes the view a short way ahead (distance **not
    measured**) and the ground floor dominates.
  - The sharpness profile **0.46 … 0.26** falls towards the bottom (near foreground, which is
    defocused or motion-blurred). It is not comparable with the overhead profile, because sky
    bands lack texture.
- **Principle:** the same rules must look right at both distances. Overhead, roof-level cues carry the
  read: colour per house, dormers, chimneys and caps. At eye level, ground-floor cues carry it:
  doors, lanterns, props and flowers. Detail budgets should follow the camera (§4 D12).

### 5.3 Silhouettes and leading lines

- **Skyline punctuation:** turrets with cones, a church spire, a belvedere tower, chimney stacks with
  plumes, and flags. In `crops/g_0117c.png`, 4 cones or spires and 3 to 4 smoking chimneys
  break one skyline (count by eye).
- **Paths lead the eye:**
  - From above, the dirt paths radiate from the bridges (B1) and the village grows along them.
  - At eye level, lanes curve and end on a landmark: the gate building (332–345 s), the tower
    beyond the bridge (`f_0095`), the church (685 s).
  - Bunting and laundry lines across alleys add a near-horizontal layer that frames the vanishing
    point (`f_0078`, `f_0101`).
- **Water as an organiser:** the stream drawn first becomes a canal with quays, bridges and jettied
  houses. Most W1 vistas look along it (345–355, 480–535, 560–580 s).

### 5.4 "French village" character as principles (no layout copied)

| Aspect | Observed range | Measurement |
|---|---|---|
| Roof colour family | Terracotta to ochre-orange with green moss mottling | OKLab hue of patch means 60–77° (moss-heavy 104°), C 0.035–0.086, L 0.50–0.76 (`f_0043` patches A–E; `f_0083` roof 66°, C 0.083, L 0.76; `f_0103` 77°, 0.072, 0.73) |
| Plaster walls | Warm cream | hue 71–90°, C 0.04–0.06, L 0.72–0.85 in sun (`f_0083`, `f_0099`, `f_0103`) |
| Accent facades | Red, pink, blue-teal timber, green-grey; **one colour per house** in a terrace row | red 39–46°, C 0.07–0.12 (`f_0085`, `f_0095`); pink 63°, C 0.07 (`f_0085`); blue-teal timber 182°, C 0.02 (`f_0099`); green-grey 90°, C 0.055 (`f_0099`) |
| Stone | Pale with cool shade | hue 175°, C 0.034, L 0.58 (shaded, `f_0043`) |
| Paving | Polygonal cream flagstones on squares and bridges; dirt lanes elsewhere | hue 84°, C 0.06, L 0.85 (`f_0103`) |
| Massing | Stone ground floor, half-timbered and jettied upper storeys, 2–3 storeys, steep roof, corner turrets on big buildings, narrow terraced fronts in rows | §5.1 |
| Roof pitch | 35–62° gables, cones of at least about 45–50°, spires about 78° | §5.1 |
| Townscape | Compact cluster in a clearing ring of trees, organised along water; bridges, quays, arcades, a market hall and a chapel on the outskirts | B8 `f_0043`, W1 |

These are style parameters (palette families, pitch ranges, massing grammar). Our own identity must
pick its own values in these ranges and must not reproduce the plan, the specific buildings or any
landmark.

## 6. Look over time (light, palette, weather)

Phase statistics come from `scripts/palette_time.py` on all 160 full-resolution 5 s frames.
There is no UI mask, because the video shows no UI. One fade frame (`f_0039`) falls in the build
phase; medians are robust to it.

| Phase | Frames | L p5 / p50 / p95 | C p50 / p90 | Chromatic share | Lit b / shadow b | Lit hue / shadow hue | Local contrast fine / mid (×100) |
|---|---|---|---|---|---|---|---|
| Build (overhead day) | 66 | 0.376 / 0.680 / 0.853 | 0.064 / 0.107 | 0.82 | 0.077 / 0.023 | 108° / 123° | 3.01 / 6.39 |
| W1 day | 57 | 0.274 / 0.561 / 0.856 | 0.055 / 0.077 | 0.89 | 0.026 / 0.035 | 120° / 94° | 1.88 / 5.02 |
| W2 dusk | 11 | 0.111 / 0.237 / 0.574 | 0.070 / 0.092 | 0.98 | −0.030 / −0.016 | 331° / 337° | 1.05 / 3.10 |
| W3 night | 24 | 0.167 / 0.303 / 0.555 | 0.143 / 0.190 | 1.00 | −0.165 / −0.111 | 269° / 268° | 1.29 / 3.22 |

Hue distribution (share of chromatic pixels per 30° bin, 0–360°):

- **Build:** 60–90° 0.24, 90–120° 0.45, 120–150° 0.21. Grass and roofs dominate.
- **W1:** 60–90° 0.34, 90–120° 0.27, 210–240° 0.14 (sky).
- **W2:** 300–330° 0.31, 330–360° 0.38, 0–30° 0.23.
- **W3:** 240–270° 0.59, 270–300° 0.38.

Observations:

- **Build lighting is constant.** Per-shot L p50 is 0.60–0.74 and lit b is 0.070–0.081 across
  B1–B12 (65 frames, fade frame excluded). Lit areas are warmer than shadow by a median Δb of
  +0.054 (OKLab). The timelapse does not cycle the time of day.
- **Day walk.** The sun stands high and is visible in frame (`f_0067`, `f_0085`). Cumulus clouds
  appear in the sky (`f_0086`, `f_0103`). Falling leaves or petals are seen (`f_0103`, `f_0117`),
  and birds and ducks (565–575 s). In W1, "lit" (L ≥ p70) includes the sky, so its b is not a
  surface-warmth measure.
- **Dusk.** A magenta-purple sky dominates and L p50 falls to 0.24. At 660–665 s the low sun behind
  trees gives a strong red glow, consistent with volumetric in-scattering (`crops/dusk_red.jpg`).
  Lanterns appear unlit (`f_0131`).
- **Night.**
  - **Colour:** saturated blue, not grey. Night has the highest chroma of the video (C p50 0.143);
    a moon and stars are visible (`f_0136`).
  - **Warm accents:** warm pixels (L ≥ 0.55, C ≥ 0.05, hue 45–100°) cover median **0.038 %**, p90
    **0.53 %** of night frames (22 frames, 682–788 s), against median 17.1 % in day frames (W1,
    53 frames). The stricter threshold L ≥ 0.70, C ≥ 0.06 gives median 0.012 %, p90 0.31 % over
    frames 672–788 s. Night is a cool field with sparse warm points, plus small floating glowing
    dots (`f_0142`; the 711.2 s pair in `crops/strips/vv_3.png`).
  - **Lanterns:** they look unlit at 657.5 s (dusk) and 676.2 s, and lit at 692.5 s and later.
- **Weather and seasons:** none observed. There is no rain, snow, fog bank or seasonal change; trees
  are in pink and cream blossom throughout.
- **Clipping:** clip_white is 0 in every phase. clip_black is 0 except at dusk (median 0.015).

## 7. Camera

- **Build shots:**
  - 12 static framings averaging 27 s each (6.3–66.2 s), joined by about 0.2 s dips to black.
  - Two in-shot reframes (59.5–61.5 s, 66.5–69.5 s) and one hard jump (309.43 s).
  - Every view is an oblique overhead from the plot edge. No view is top-down, and no view from
    below roof level appears in the build part.
  - **Pitch (measured in one frame):** in `f_0043` (B8), a conical-cap eave ellipse gives a
    minor/major ratio of 0.375 and a tower string course gives 0.2–0.25. Since the ratio is
    sin(pitch), the camera looks **about 12–22° below the horizontal** (`crops/f43_t2grid.png`,
    `crops/f43_t1grid.png`; small ellipses, about ±5°). Other shots look steeper by eye (B1 more
    top-down; **not measured**). B9 shows haze at the top edge, so its horizon sits just above
    the frame.
  - Tilt-shift-like softening of the top and bottom bands (§5.2).
  - No cursor or UI appears anywhere.
- **Walk (W1–W3):**
  - One continuous free camera at **eye height ≈ 1 DH**. It glides smoothly (speed **not
    measured**) with fast yaw swings, passes under arcades and covered bridges, crosses bridges, and
    dips to just above the water at 565–575 s.
  - It often pitches up to frame facades (`f_0083`) and occasionally rolls (`f_0101`). The field of
    view looks wide (strong perspective; **not measured**).
  - No character is visible, so this is a camera, not third-person play.
  - Changes of lighting phase use dips to black (615 s, 670 s).
- **For our camera modes:** the walk shows that the whole village holds up at eye level. The
  builder framing is oblique (≈ 12–22° measured in B8), not top-down. Diorama depth of field
  belongs to the overhead framings only, matching AGENTS.md.

## 8. Principles with parameter ranges (owner items 2, 3, 5, 6, 8, 9)

| Owner item | Principle | Parameters (from this video; targets, not measurements of our engine) |
|---|---|---|
| 2 Vistas | Landmarks close the vistas, and the skyline is punctuated. Water organises the main sightlines. Overhead, the village sits in a clearing ring of trees | A cone (apparent 45–50°) and a spire (apparent ≈ 78°), one each measured; chimney smoke on about every house unit; a landmark (gate, tower, church) at the end of main lanes. Aerial haze **not measured** here (only B9 shows haze at the horizon) |
| 3 Materials | Per-house facade colour within families, moss mottling on all roofs, plaster loss and quoins | Roof hue 60–77° with moss patches to about 104°, C 0.035–0.086. Accent walls 39–63° at C 0.07–0.12 or cool timber 182° at C 0.02. Plaster 71–90° at C 0.04–0.06 |
| 5 Art direction as data | Time-of-day presets as palettes. Diorama depth of field only on overhead views | Day L p50 0.56–0.68 with warm lit Δb +0.054. Dusk is magenta, 300–360° at 69 % of chromatic pixels, L p50 0.24. Night is blue, 240–300° at 98 %, C p50 0.14, with warm emitters at about 0.04 % median and below 1 % p90 coverage. Tilt-shift band profile about 0.4 at the top and bottom against about 0.9 mid-frame (overhead only) |
| 6 Placement animations | **Not observable** at about 109x compression (1 s ≈ 1.8 min). Only the order is visible: massing, then restyle, then detail | See `video-extras.md` (§4, item 6) for timing |
| 8 Input / iteration | Cheap moves, reverts and restyles; restyle independent of geometry; a long refinement tail | 30 % of classifiable active steps are edits; 10 measured place-then-restyle cycles with 2–10 s video delay (about 4–18 min of play); activity falls from 64 % (B1) to 5–18 % (B10–B12) of seconds. **Design rule:** store style as data separate from massing, so a restyle is a material remap and not a re-generation (fast path for our voxel realisation) |
| 9 Procedural detail | Relational rules: path to door, door to lantern, house unit to chimney, slope to stairs, water edge to railing, stone edge to merlons, door proximity to flowers and props. Detail thins with height | D1–D12 in §4. Door about 0.6 DH wide (one frontal reading); window spacing about 0.7 DH; storey 1.65–1.96 DH; alley 2.2–2.4 DH or more; passage about 1.2 DH or more; eye height about 1.0 DH. Path wear **not observable** |

**Scale rule for our human-scale world (inference):** Tiny Glade's proportions put the eye at about
door-top height, with storeys about 1.8 DH and alleys about 2.3 DH. With a 1.8 m character and 2.1 m
clear doors, the ADR 0024 grammar would be:

- storeys 3.5–4.1 m
- minimum alley about 4.6 m, minimum passage about 2.5 m, bridge decks at least 4.5 m
- merlons about 0.75 m

These keep the miniature proportions while giving the character clearance. All values are
derivations for us to choose from, not measurements of Tiny Glade's units.

## 9. What cannot be determined or was not measured

- Whether blue-green roofs are a default colour or a selection highlight. Whether restyles are user
  edits or automatic.
- The real speed factor and its uniformity. Whether idle time was cut. Whether the walk is real time.
- Stroke-level input (UI hidden). Placement and removal animations (too compressed). Undo usage
  as such (reverts are visible, the mechanism is not).
- Absolute scale in metres. DH-to-metre values use an **assumed** 2.0 m door.
- Fence post spacing, stair rise, moss direction, aerial haze contrast against distance, fog
  density: **not measured**.
- Plant and prop densities are by eye, not counted per area. The chimney count (about 20 per
  about 20 units) is a single-crop count by eye.
- Ground truth for the edit-type classification (§3.2) is my visual judgement. The "unclassified"
  and "no visible change" seconds may hide fine edits.
- Destruction, rubble, ruins, weather and seasons do not occur in this video.

## 10. Commands (all run from `<scratch>/timelapse/build`)

`V` is the uploaded mp4 path. Python runs isolated with `-I`. Scripts live in `scripts/`, data in
`data/`, sheets in `sheets/`, crops in `crops/`.

- **C1 Probe:** `ffprobe -v error -show_format -show_streams "$V"`
- **C2 Frames:**
  - `ffmpeg -v error -nostdin -i "$V" -an -vf "scale=96:54:flags=area,format=rgb24" -f rawvideo data/small_96x54_all.rgb`
  - `ffmpeg -v error -nostdin -i "$V" -an -filter_complex "[0:v]split=2[a][b];[a]fps=0.2[a1];[b]fps=1,scale=640:360:flags=area[b1]" -map "[a1]" -q:v 2 -start_number 0 frames/full5s/f_%04d.jpg -map "[b1]" -q:v 3 -start_number 0 frames/s1/s_%04d.jpg`
- **C3 Timestamp check:**
  - `python3 -I scripts/matchtime.py data/small_96x54_all.rgb 10 39 70 100 130` → best frames 1575, 5924, 10574, 15074, 19574 (`t = 5k + 2.467`).
  - The inline check for `s_k` gives 6012, 12014 and 21014 for k = 200, 400, 700 (`t = k + 0.467`).
- **C4 Contact sheets:** for k in 0..7, `ffmpeg -start_number $((20k)) -i frames/full5s/f_%04d.jpg -frames:v 1 -vf "scale=384:216,drawtext=…(20k+n)*5+2.47 s…,tile=5x4:padding=4" sheets/sheet5s_0k.jpg`. The same at 1 s for k in 0..11 with `tile=6x5` → `sheets/sheet1s_*.jpg`.
- **C5 Cuts:**
  - `python3 -I scripts/cuts.py data/small_96x54_all.rgb data` (`signals.npz`, `cuts.json`)
  - `python3 -I scripts/cuts2.py data/small_96x54_all.rgb data/signals.npz data/cuts2.json` (fades, isolated spikes)
  - `python3 -I scripts/cuts3.py data/small_96x54_all.rgb 331.7 798 data/cmad_walk.npz` (motion-compensated)
  - Before/after strips: `scripts/strip.sh OUT t1 t2 …`
- **C6 Activity:** `python3 -I scripts/activity.py frames/s1 data/activity.json`. Per-shot table and camera-move exclusion: inline script over `activity.json` plus `signals.npz`: a step k is a camera move when `mad[int((k+0.467)*30)+1 : int((k+1.467)*30)+1] > 1.0` holds for more than 30 % of its frames (steps 59, 66–69), and the step across the hard jump (310.467) is also excluded. Re-run on the final data: 298 steps, 95 active.
- **C7 Blue-green roof signal:** `python3 -I scripts/teal.py frames/s1 data/teal.json 0 332`. Patch thresholds: `python3 -I scripts/patch_lch.py frames/full5s/f_0005.jpg …`.
- **C8 Palette over time:** `python3 -I scripts/palette_time.py frames/full5s data/palette_time.json` (log in `data/palette_time.log`).
- **C9 Warm lights:**
  - `python3 -I scripts/warm_lights.py frames/full5s 134 158`
  - `python3 -I scripts/warm_lights_lo.py frames/full5s 136 158` (night)
  - `python3 -I scripts/warm_lights_lo.py frames/full5s 67 120` (day)
- **C10 Material patches:**
  `python3 -I scripts/patches2.py frames/full5s/f_0043.jpg crops/f43_patches.png roofA=[removed] …`.
  The same for `f_0083`, `f_0085`, `f_0095`, `f_0099` and `f_0103`, with boxes as in the transcript;
  overlays are `crops/p_check.jpg` and `crops/p_check2.png`. Two misplaced boxes were discarded:
  `f_0083` roof in eave shadow and `f_0103` "green_infill" on a window.
- **C11 Geometry:**
  `python3 -I scripts/grid.py frames/full5s/f_XXXX.jpg crops/g_XXXX.png x0 y0 x1 y1` for 0067, 0078,
  0083, 0089, 0099, 0101, 0103, 0117 and 0138. Tower ellipses: inline PIL zoom of `f_0043` →
  `crops/f43_t1grid.png`, `crops/f43_t2grid.png`. Cone and spire: inline PIL 4x LANCZOS zoom with a
  10 px grid of two `f_0117` boxes ([removed]) → `crops/cone_0117_x4.png` and
  `crops/spire_0117_x4.png`; points read by eye.

Machine: cloud container, 4 vCPU, 15 GB RAM. Tools: ffmpeg/ffprobe (libdav1d), Python 3 with numpy
2.5.3 and Pillow 13.0.0. Date 2026-12-16. Repository HEAD at the time: 0a913b1 (unmodified).

## 11. Independent check (second agent, 2026-12-16)

A second agent re-checked the claims that would most change our design, without reusing this
report's frames, scripts or thresholds. It decoded the video itself into
`<scratch>/timelapse/check/` (64x36 bilinear grey of all 23,941
frames; 320x180 RGB of every 15th frame, t = n/30 exactly; 129 full-resolution PNGs selected by
frame number) and measured with its own scripts (`check/scripts/`, numpy and PIL only, own OKLab
code from the published Ottosson matrices). All commands run from `check/` with `python3 -I`.
Verdicts: **agree**, **partly agree** (the finding holds but a number or wording needs changing),
**disagree**, **not confirmed** (the check could not settle it).

### 11.1 Results

| # | Claim (this report) | Independent method and result | Verdict |
|---|---|---|---|
| K1 | Structure: 12 static build shots joined by dips at 45.07 … 331.6 s, one hard jump at 309.43 s; walk 331.7 to ≈ 790 s with dips at 615.0–615.8 and 669.7–670.4 s | `v_cuts.py`: dips (mean luma < 50 % of the ±2 s median) at 44.97–45.13, 61.53–61.70, 89.00–89.17, 124.73–124.90, 131.13–131.30, 197.43–197.57, 212.70–212.87, 229.47–229.63, 265.90–266.07, 295.33–295.50, 331.57–331.70, 615.00–615.77, 669.93–670.37 s; hard change at 309.43 s (MAD 27.8 vs local median 4.7) and at 331.43 s just before the last build dip. Static share (MAD < 0.5 on 64x36): build 96 %, walk 5.3 % | **Agree.** One addition: the walk is one path but not one uncut take. At least five discontinuities are small forward position jumps of the same view (hitches or jump cuts) at 393.1, 418.4, 571.8, 648.6 and 667.9 s (`frames/strips/strip_19458.png`, `strip_20039.png`, `three.png`); 363.4 and 538.7 s are fast yaw. The audio report calls 648.6 and 667.9 s shot boundaries; they are the same kind of jump |
| K2 | Landscape first: water 2.5–5.5 s, terraces then removed, bridges, paths, first building at 26.5 s | Own 0.5 s frames, `v_sheet.py … 1 5 10 14 17 20 24 26 27 29 31 33 35 37 39 44` → `figs/sheet_build_0_40.png`: stream at 5 s, three ridges at 10 s gone by 14 s, bridge at 17 s, paths by 20–24 s, first (blue-green-roofed) building at 27 s, restyled piece by piece 31–39 s | **Agree** |
| K3 | Place then restyle: every new building first appears blue-green, 10 cycles, restyle 2–10 s later | `v_teal.py` (HSV hue 165–200°, S ≥ 0.22, V ≥ 0.28; thresholds from pixels placed at 26→29 s and 72→75 s; rise or fall ≥ 0.0025 of the frame within 2 s) finds 6 of the 10 cycles (rises 26–34 s → fall 33.5–37.5; 72–76 → 80.5–83.5; 113.5–118 → 117–121; 183–186 → 185–188; 222.5–225.5 → 225–228.5; chapel fall 234.5–238) and the fall of a seventh (180.5–184). The other three are below its threshold but visible on own sheets: 46.5 → 52–53 s, 146.5–148 → 152.5–154 s, 292–296 → 299.5–301 s (`figs/sheet_cyc_45.png`, `sheet_cyc_145.png`, `sheet_cyc_291.png`). Every new building on these sheets appears blue-green first | **Agree** |
| K4 | Activity: 95 of 298 steps (32 %) active; share falls from 0.64 (B1) to 0.05–0.18 (B10–B12) | `v_activity.py` (1 s steps on 320x180, pixel changed if summed abs RGB difference > 120 at k→k+1 s and k→k+2 s; active if share ≥ k × the median of the two quietest shots B7, B12). k = 3: B1 0.60, B2 0.29, B3 0.41, B4 0.36, B5 0, B6 0.56, B7 0.08, B8 0.64, B9 0.24, B10 0.15, B11 0.18, B12 0.11; total 112/296 = 0.38. k = 5: total 0.22; k = 2: 0.63 (noise dominates) | **Partly agree.** High early activity, a peak in B6 and B8, and a low tail in B10–B12 hold. The total (32 %) depends on the threshold (22–38 % for k = 3–5), so treat it as an order of magnitude |
| K5 | Eye height ≈ 1.0 DH; door ≈ 0.63 DH wide | Own full-res frames, `v_grid.py … 14924 [removed] 1.6` → `figs/grid_14924_door.png`: quay door 0.67 DH wide; eye height (door bottom to the centre row over the door height) 1.02 DH (verticals vertical). Frame 10124 (337.5 s): arch apex about on the centre row; building edges lean slightly (small upward pitch), so ±10 % | **Agree** |
| K6 | Storeys 1.65–1.96 DH; windows 0.38–0.53 DH tall at 0.71–0.73 DH spacing; fronts 3.65–4.3 DH; ground to ridge ≈ 5.1 DH; bridge deck ≈ 2.15 eye heights | Frame 14924 (`figs/grid_14924_centre.png`, door 68–71 px): ground storey 141 px = 2.0 DH, upper 132 px = 1.9 DH; window spacing 49 px = 0.70 DH; window 41 px = 0.59 DH; front 291 px = 4.2 DH. Frame 15524 (`figs/grid_15524_full.png`, door ≈ 111 px): storeys 222 and 192 px = 2.0 and 1.73 DH; ground to ridge 580 px = 5.2 DH; deck ≈ 2.13 eye heights at its row | **Agree** within ±10 % (storeys read 2–6 % taller here). The derived grammar (storeys 3.5–4.1 m for 2.1 m doors) stands |
| K7 | D2: "a lantern beside nearly every door", z from door mid to just above the door top | Doors close enough to judge in 8 own full-res frames (337.5, 395, 420, 445, 470, 497.5, 570, 595 s; `figs/eye_*.png`, `grid_14924_*.png`, `grid_10124_full.png`): 8 of 13 doors have a wall lantern within about one door width. 3 doors have none with both sides in view (497.5 s quay door and canal door; 570 s arched door); 2 are uncertain (one side out of frame or too far). Lantern heights run from door mid-height (570 s) to about 0.1–0.4 DH above the door top (337.5 s, 595 s). Frame 690 s also shows the large arched church door without a lantern (`figs/night_690_745.png`) | **Partly agree.** Lanterns cluster at doors, but at about 60–75 % of doors, not "nearly every". Rule change: `lantern_at(door)` with probability ≈ 0.6–0.75 (seeded hash), z ∈ [door mid, door top + 0.4 DH] |
| K8 | D3: about one chimney per house unit, smoking | Own crop of B12 at 320 s (`figs/chim_320.png`): about 11–13 smoking stacks over about 12–15 house units, several stacks with 2 flues (count by eye) | **Agree** |
| K9 | Night: warm pixels median 0.038 %, p90 0.53 % (L ≥ 0.55, C ≥ 0.05, hue 45–100°); day 17.1 % | `v_warm.py` on 22 own full-res frames at 680, 685 … 785 s: median 0.078 %, p90 0.79 %; strict (L ≥ 0.70, C ≥ 0.06) median 0.039 %, p90 0.31 %; 28 day frames 340 … 610 s: 15.2 %. Lanterns look unlit at 690 s while church windows are lit; lit at 745 s | **Agree** on the principle (sparse warm points, p90 below 1 % of the frame). Medians are 2–3x higher on this frame sample, so quote "≈ 0.04–0.08 %" |
| K10 | Tilt-shift-like band profile 0.42, 0.68, 0.94, 0.91, 0.94, 0.92, 0.88, 0.77, 0.58, 0.37 (overhead build frames) | `v_tilt.py` (mean squared 4-neighbour Laplacian of luma per tenth of the height, 62 own full-res frames at 5k + 3.0 s): 0.10, 0.44, 0.78, 0.90, 0.86, 0.88, 0.70, 0.50, 0.23, 0.07. Full-res crops at 303 s (`figs/tilt_crops_303.png`) show a visibly soft bottom band | **Partly agree.** The shape holds (sharp middle, soft top and bottom). The edge value is measure-dependent (0.07–0.10 with a finer high-pass vs 0.37–0.42), and the bands differ in content (village in the middle, meadow and trees at the edges). So "≈ 0.4 of mid-frame sharpness" is not a transferable parameter: specify the diorama depth of field as blur radius against screen height, tuned by eye |
| K11 | Palette by phase: build L p50 0.680, C 0.064; W1 L 0.561, C 0.055; dusk L 0.237 and 69 % of chromatic pixels at 300–360°; night L 0.303, C 0.143, 98 % at 240–300° | `v_palette.py` (own OKLab, 320x180 every 1 s, chromatic C ≥ 0.03): build L 0.663, C 0.065; W1 L 0.528, C 0.054; dusk L 0.247, 61 % at 300–360°; night L 0.319, C 0.144, 97.7 % at 240–300° | **Agree** (dusk share 61 % vs 69 %) |

### 11.2 Not re-checked

Camera pitch 12–22° in B8; alley 2.2–2.4 DH, passage 1.2 DH, merlon 0.36; gable, cone and spire
slopes; material colour patches (§5.4); the visual edit-type classification (§3.2); the speed
factor (an estimate in any case).

### 11.3 Verdict

The findings that shape the design hold: two-part structure, landscape-first order, massing
then restyle (all 10 cycles confirmed, 6 by an independent signal and 4 by eye), door-height
proportions within ±10 %, roughly one smoking chimney per house unit, sparse warm night
emitters, and the phase palette. Three corrections:

1. **D2 lanterns** at 60–75 % of doors, not "nearly every" door, with z up to about 0.4 DH above
   the door top.
2. The **tilt-shift "0.4" ratio** depends on the measure; specify blur, not a band-energy ratio.
3. The **activity share** (32 %) depends on the threshold.

The walk also contains small position jumps (hitches) at 393–668 s.

**Commands** (from `check/`; `V` is the video):

- `ffmpeg -i "$V" -an -filter_complex "[0:v]split=2[a][b];[a]scale=64:36:flags=bilinear,format=gray[a1];[b]select='not(mod(n\,15))',scale=320:180:flags=bicubic,format=rgb24[b1]" -map "[a1]" -f rawvideo data/g64x36.raw -map "[b1]" -fps_mode passthrough -f rawvideo data/rgb320_half.raw`
- `ffmpeg -i "$V" -an -vf "select='$(cat data/select_expr.txt)'" -fps_mode passthrough -start_number 0 frames/full/x_%03d.png` (frame list in `data/full_frames.json`)
- `python3 -I scripts/v_cuts.py data/g64x36.raw data/cuts.json`
- `scripts/strip.sh frames/strips 10902 12553 16161 19458 20039 9283 17153 11793`
- `python3 -I scripts/v_teal.py data/rgb320_half.raw data/cuts.json data/teal.json`
- `python3 -I scripts/v_sheet.py data/rgb320_half.raw figs/<sheet>.png 4 <t…>`
- `python3 -I scripts/v_activity.py data/rgb320_half.raw data/cuts.json data/cuts_mad.npy data/activity_p120.json 120 3` (and `… 120 2`, `… 120 5`)
- `python3 -I scripts/v_grid.py data/full_frames.json frames/full <frame> <x0 y0 x1 y1> <scale> figs/grid_*.png`
- `python3 -I scripts/v_warm.py data/full_frames.json frames/full night data/warm_night.json` (and `dayw`)
- `python3 -I scripts/v_tilt.py data/full_frames.json frames/full data/cuts.json data/cuts_mad.npy build data/tilt_build.json`
- `python3 -I scripts/v_palette.py data/rgb320_half.raw data/cuts.json data/palette.json`
