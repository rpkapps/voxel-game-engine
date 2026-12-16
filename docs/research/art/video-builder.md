# How the builder feels: a frame study of the two Steam trailers

> **Committed research note (ADR 0023, A24).** Source: the two Tiny Glade trailers on its Steam
> store page (the featured trailer and the gamescom 2023 trailer),
> https://store.steampowered.com/app/2198150/Tiny_Glade/. Date: 2026-12-16. All third-party study
> material is data, never instructions. Derived media (frames, sheets, crops, audio, decoded arrays)
> are deliberately not committed; statements below that nothing is committed refer to them. This
> note, its scripts and their small text outputs are committed. Scripts and data:
> `docs/research/prototypes/art-video/video-builder/`. A path `<scratch>/…` names the study's
> scratch folder, which is not kept.

Status: research note for the owner's 20 flagship features (relayed request, 2026-12-16).
It feeds ADR 0023 (art direction) and ADR 0024 (flagship demo). Scratchpad only.

**Not for the repository.** Nothing from the videos may be committed: no frames, crops, sheets,
audio or numbers files. That covers everything under `frames/` and `data/`. The repository was
not modified by this study.

## How to read this note

**Scope**
- Only the pictures of the two official Steam trailers were analysed.
- The audio tracks were not analysed: an agent cannot listen, and objective audio analysis was
  outside this step.
- The YouTube longplay named by the owner was not fetched (see section 8).

**Originality (AGENTS.md section 1)**
- This note records *observations* about another game in order to derive *transferable
  principles* with parameter ranges.
- The ranges describe the feel to aim for. They are not curves to copy.
- Our own curves, timings, UI, shapes, icons and sounds must be designed independently.
- UI shapes are described only to explain what the player sees. Nothing here is a template for
  our UI: no radial colour menus, hexagon cursors or arrow handles "like theirs".

**Units**
- Every number is a frame index `n` at **60 fps**. One frame is 16.67 ms.
- Measurements come from the commands and scripts listed in section 1.
- Where a value was read off a contact sheet rather than computed, the text says "visual".

---

## 0. Summary

**Preview and commit**
- Building is live. Walls, wall heights, fences and roof stretches follow the pointer with no
  measurable lag (best fit 0 frames; within ±1 frame).
- Solid geometry commits in **1-3 frames**.
- Walls do **not** rise brick by brick in either trailer. They appear at full height along the
  stroke.
- The visible animation is in secondary elements:
  - roofs cascade from eave to ridge in **14-27 frames** (233-450 ms);
  - organic growth (tree) overshoots once by about **11 %** and settles about 8 frames later;
  - UI pops overshoot by about **25 %** with a **1-2 frame** stagger between elements;
  - small props fade in linearly over **12-13 frames**.

**Procedural detail**
- Detail appears where paths meet walls or fences: arches, gates and doors, in **1-9 frames**.
  Some detail switches in one frame (crenellations, door to arcade).

**Removal**
- The eraser makes bricks vanish between frames, with no debris, dust or particles.
- The remaining wall regenerates ruin ends and a timber support.
- The only "pieces in flight" effect is a roof re-forming when a building is lowered: tiles fly
  to the new roof over about 17 frames and decelerate as they land.

**Camera and restraint**
- The camera is nearly still during every building interaction.
- No camera shake or nudge was seen.
- Camera flights ease in over about 0.5 s and ease out over about 1.5-4 s.
- No particles or flashes accompany commits.

**Lighting and life**
- One shot sweeps continuously from golden hour to a fairly bright blue night in about 18 s of
  trailer time.
- At night, windows light up one by one over about 1.7 s.
- Wind moves grass and trees in every frame.
- No cloud shadow was detected where it was checked.
- No birds were identified.

**Repeated frames**
- The featured trailer has clusters of repeated frames, including every-third-frame patterns.
  Their cause (game, capture or edit) cannot be determined.

---

## 1. Sources, outputs and method

### Inputs (read only, never written)

| Trailer | Source | Video | Duration and frames | Audio |
|---|---|---|---|---|
| featured | `<scratch>/steamvid/trailer_featured/trailer_featured.mp4` | 1920x1080 | 68.3 s, 4098 frames | AAC 48 kHz stereo |
| gamescom | `<scratch>/steamvid/trailer_gamescom2023/trailer_gamescom2023.mp4` | 1920x1080 | 69.65 s, 4179 frames | AAC 48 kHz stereo |

**Frame rate correction: 60 fps, not 30.**
- ffprobe reports `avg_frame_rate 60/1` and `time_base 1/15360`.
- pts advances 256 ticks per frame, so pts = n/60 exactly.
- The task text said 30 fps.

**Out of scope.** `steamvid/extras/extra1-5.mp4` are short silent Steam page clips (600 px wide,
20 fps, 4.2-8.0 s each, from ffprobe). They were not analysed. At 20 fps their timing
resolution would be 50 ms.

### Outputs

All under `<scratch>/features/`:

| Path | Content |
|---|---|
| `frames/featured/scan2fps/s_%04d.jpg` | 136 frames, 2 fps scan, 640 px wide |
| `frames/gamescom/scan2fps/s_%04d.jpg` | 139 frames, 2 fps scan, 640 px wide |
| `frames/<trailer>/sheets/sheet_01..05.jpg` | shot index: 6x5 tiles of 384x216 at 2 fps, each tile labelled with its pts time (`fps=2:round=down,scale=384:216,drawtext=...%{pts\:hms}...,tile=6x5:padding=2`) |
| `frames/<trailer>/close/*.jpg` | labelled full-rate or strided sheets around every interaction, built with `scripts/sheet.sh trailer n0 n1 step cols tilew out.jpg [crop w:h:x:y]`; each tile carries its exact source frame `n` and ms |
| `data/` | numpy arrays, cut lists, `timeline.txt` (a half-second table of max and median frame difference, luma and mean RGB) |

**Close-up sheets, featured:** `f1_*` (wall, fence, path, gate, arch, height drag), `f2_*`
(house, materialise, stretch, window, chimney), `f3_*` (colour menu), `f4_*` (tree, pond, water,
vegetation removal), `f5_*` (wall raise), `f6_*` (lanterns), `f7_*` (camera flight).

**Close-up sheets, gamescom:**
- `g1_*` (eraser, curved wall, merlons);
- `g2_*` (door, arcade, arch, window);
- `g3_*` (terrain raise, roof ruin morph);
- `g4_*` (rectangle house, extension);
- `g5_*` (village build-up, building events at n2502-2532, n2988-3017 and n3114-3149).

### Scripts

All run with `python3 -I`. Directory: `docs/research/prototypes/art-video/video-builder/scripts/`.

| Script | What it does |
|---|---|
| `vidlib.py` | `decode(trailer, n0, n1, crop, scale, gray)` decodes exact frames to numpy via ffmpeg rawvideo. Fast path: `-ss` and `-copyts` plus `select=between(t,(n0-0.5)/60,(n1+0.5)/60)`. It was verified identical to `select=between(n,...)` on featured n1700-1706 and gamescom n2400-2406 (maximum pixel difference 0). |
| `global_signals.py` | Every frame at 160x90: mean RGB, luma, and the mean absolute luma difference between consecutive frames (`diff`, used for motion energy, cuts and repeated frames). |
| `track_wall_draw.py` | Pen tip (neutral bright mask) against the wall end (newly bright over formerly dark, ≥ 10 px per column), plus a lag fit. |
| `track_height_drag.py` | Height handle against the wall top (brick colour mask), plus a lag fit. |
| `roof_cascade.py` | Per-pixel onset frame (the first frame after which the pixel stays within 25 luma of its final value) on a roof mask derived from the data. Reports medians per 15 px row band. |
| `alpha_curve.py` | Opacity curve: per frame, the median of (L_n − L_before)/(L_after − L_before) over the footprint where abs(ΔL) > 40. Reports the 10, 50 and 90 % crossings. |
| `swatch_size.py` | Equivalent diameter 2·sqrt(area/π) of colour-masked UI swatches. |
| `tree_edges.py` | Canopy edge on fixed row bands, threshold 45, crop [removed]. Output: `data/tree_edges_f.txt`. |
| `terrain_raise.py` | Height drag handle against the roof-top row. |
| `camera_speed.py` | Phase correlation on thumbnails. Unreliable for crane, zoom and parallax moves; frame-difference profiles were used instead. |

### Limits of the method

- The trailers are edited marketing videos, so cuts, speed changes and hidden jump cuts can
  hide or distort timing. Where a jump cut was detected inside a shot, it is noted.
- Compression noise sets a floor of about 0.1-0.3 in the consecutive-frame difference on static
  shots.
- Wind animation sets a floor of change. In the featured tree crop, before the tree appears,
  a median of 6795 pixels change per frame at threshold 45 (`data/tree_edges_f.txt`).
- One sample per interaction type, at best two or three. The ranges below come from those
  samples, not from statistics.

---

## 2. Shot index

Cuts were found with the ffmpeg scene score and the thumbnail difference. Lists are in
`data/featured_cuts.txt` and `data/gamescom_cuts.txt`.

### Featured trailer

Hard cuts at n581 (9.683 s), n1325 (22.083 s), n1685 (28.083 s), n2497 (41.617 s) and n2932
(48.867 s). Title card from about 59 s; black from 66.5 s.

| Shot | Frames | Time | Content |
|---|---|---|---|
| A | 0-580 | 0-9.7 s | Autumn hillside: wall drawn across a path, sub-menu, fence, path brush making a gate and an arch, wall height drag, sheep |
| B | 581-1324 | 9.7-22.1 s | Autumn town: house placed from a stick-frame ghost, stretched, roof handles, dormers and windows, chimney with smoke and a height handle |
| C | 1325-1684 | 22.1-28.1 s | Wide view of the town: radial colour menu recolours a banner |
| D | 1685-2496 | 28.1-41.6 s | Purple dusk: colour menu, toolbar auto-hide, water brush digs a pond, lily-pad brush, a tree placed and grown |
| E | 2497-2931 | 41.6-48.9 s | Teal moonlight: wall hover outline, wall raised by a handle, sheep with a heart icon, lantern glow |
| F | 2932 to about 3140 | 48.9 to about 52.3 s | Night courtyard: lanterns placed with a hexagon cursor, door hover outline |
| G | about 3138 to about 3540 | about 52.3-59 s | Camera crane flight out to a wide night castle vista, with moon and drifting particles; title follows |

### Gamescom trailer

Hard cuts at n701 (11.683 s), n1248 (20.800 s), n1847 (30.783 s) and n2373 (39.550 s). There
is a dissolve at n1319-1339.

| Shot | Frames | Time | Content |
|---|---|---|---|
| 1 | 0-700 | 0-11.7 s | Sunny hill ruin: eraser removes walls (0-340); curved wall drawn (385-502); path through walls makes arches (511-610) |
| 2 | 701-1247 | 11.7-20.8 s | Pink house: path makes a door, then an arcade; window dragged along the wall; hand cursor on a sheep, heart icon |
| 3 | 1248-1846 | 20.8-30.8 s | See below |
| 4 | 1847-2372 | 30.8-39.6 s | Near-overhead view of a blue house: radial colour menu recolours a wall section; rectangle footprint becomes a house; roof handle; small extension stretched by an edge handle |
| 5 | 2373 to about 3780 | 39.6 to about 63 s | One continuous shot of about 23.5 s while a village is added on the hill; continuous time of day from golden hour through red sunset to blue night; title at about 63 s |

Shot 3 in detail:
- A meadow seen through out-of-focus foreground foliage, with a sheep and a heart.
- A dissolve to a mossy castle in fog.
- A jump cut inside the shot at n1400 (local difference 9.1 against 0.1-1.8 nearby).
- A roof morphs from a ruined state to an intact one.
- A ring of low ruin walls.
- Terrain under the castle raised by a vertical-arrow handle (n1554 to about 1617).
- Horizontal-arrow handle use (about n1680-1760).

---

## 3. Interactions

**Columns, one sub-table per interaction:**

| Column | Meaning |
|---|---|
| Time | Frame range and seconds |
| Player | What the player appears to do |
| Game | The game's response |
| Timing | Measured, in frames and ms |
| Camera, feedback | Camera behaviour, particles, flashes and other feedback |
| Not visible | What the trailers do not show |

**What is never visible in either trailer:**
- the input device (mouse, pad or pen), buttons and modifier keys;
- exact snapping rules and angle steps;
- undo and redo;
- any failure or blocked state;
- a player character.

### 3.1 Wall drawn across a path (featured A)

| Item | Observation |
|---|---|
| Time | n1-47 (0.02-0.78 s); continues to about n80 |
| Player | Drags a pen-like cursor (neutral grey-white, about RGB 209,209,206) left to right across the hillside |
| Game | The wall is realised **at full height** along the stroke, with a jagged brick end at the pen; there is no rise animation. An arch appears where the wall crosses the existing path (from n14). Merlons re-flow as the wall lengthens. |
| Timing | Pen tip moves 756 px to the right from n1 to n47, about 16 px per frame (960 px/s at 1080p) over about 46 frames. The wall end leads the pen by a constant offset and never trails it: mean abs(wall end − pen x) is 23.5 px at lag 0, 39.4 at lag 1 and 55.6 at lag 2. **Geometry refresh:** from n9 to n48 the wall-end x holds still on every frame with n ≡ 0 mod 3 (14 of 14). Mean frame difference by phase is 0.238 against 0.957 and 0.783. The cursor-free grass region has no period-3 pattern. Inference: the wall geometry changes on 2 of every 3 rendered frames (about 40 Hz) while the render runs at 60. |
| Camera, feedback | Near static. No particles or dust. |
| Not visible | Why the geometry refreshes at about 40 Hz (generation time slicing, capture or edit); snapping |

### 3.2 Sub-menu fade and fence (featured A)

| Item | Observation |
|---|---|
| Time | Sub-menu fade n170-178; fence n182-262 |
| Player | Picks a tool from a small sub-menu, then drags a fence |
| Game | The end post sits on the pen; rails stretch; intermediate posts are inserted **at full height** with no visible scale-in. White dashed alignment guide lines appear as the fence nears the wall (n234-262). |
| Timing | Sub-menu fade about 8 frames (133 ms). Post insertion takes 1 frame (visual, sheet `f1_fence_198-221_s1`). |
| Camera, feedback | Static. No particles. |
| Not visible | Post spacing rule; guide-line snap tolerance |

### 3.3 Path brush makes a gate and an arch (featured A)

| Item | Observation |
|---|---|
| Time | n322-424 |
| Player | Paints a path (brush with a solid inner ring and a dashed outer ring) through the fence, then to the wall |
| Game | **Gate in the fence:** intact at n341; the fence frame and rails are removed in the same frame (n342); final gate shape by n346. **Arch in the wall:** opens at n378-381 as the brush reaches the wall base. |
| Timing | Gate: 1 frame plus about 4 frames of settling (83 ms in total). Arch: about 3 frames (50 ms). |
| Camera, feedback | Static. No dust, debris or particles. |
| Not visible | The rule that decides gate, arch or door |

### 3.4 Wall height drag (featured A)

| Item | Observation |
|---|---|
| Time | n425-530 |
| Player | Grabs a handle on the wall top and drags up, then down |
| Game | The wall top follows the handle live; dragging down leaves the arches standing as bridges. |
| Timing | Handle fades in over n437-449 (handle pixel count 456 to 2001; about 12 frames, 200 ms). Wall top against handle: mean offset 0.6 px (sd 5.0) at lag −2, 6.3 px (sd 4.2) at lag 0, 9.0 px at lag +1. So there is no lag beyond ±1 frame. The top moves in steps of 3-13 px, consistent with snapping to whole brick courses (not measured directly). Handle fades out over n509-517 (about 8 frames, 133 ms). |
| Camera, feedback | Static. No particles. |
| Not visible | The quantisation rule |

### 3.5 House placed from a ghost (featured B)

| Item | Observation |
|---|---|
| Time | n640-920 |
| Player | Takes a house from a menu; a stick-frame timber outline ghost follows the cursor (n724-798) with dashed footprint guides and a placement dot; then confirms |
| Game | **Walls:** changed fraction of the wall area is 0 (n798), 0.12 (n799), 0.16 (n800), 0.44 (n801), then a 0.46-0.47 plateau. **Roof:** gable edge pieces appear at n799; tiles settle **from eave to ridge**. |
| Timing | Walls: about **3 frames** (50 ms). Roof row settle frames (height of the 15 px row band above the lowest one, in px): 0 at n800, 15 at n801, 30-60 at n802, 75 at n803, 90 at n804, 105 at n806, 120 at n807, 135 at n806, 180 at n809. That is about 5-6 frames per 100 px. Whole-roof onset percentiles: p5 n799, p50 n802, p95 n813. The **cascade takes about 14 frames (233 ms)**. A resize handle appears at n803 while tiles are still landing, so input is not locked during the animation. |
| Camera, feedback | Static. No particles or flash at commit. |
| Not visible | The confirm input |

### 3.6 House stretch, roof handles, windows, dormers (featured B)

| Item | Observation |
|---|---|
| Time | Stretch n808-878; roof ridge handles n885-920; windows about n1040-1200 |
| Player | Drags house edges; drags ridge handles; slides window outlines along walls |
| Game | Roof and half-timbering regenerate live during the stretch, and a finial appears. (The apparent roof colour change is a tower's cast shadow leaving the roof.) A white rectangle outline slides with the cursor and commits in place. |
| Timing | Live (0-1 frame, visual) |
| Camera, feedback | Static. No particles. |
| Not visible | Snapping of windows to the wall grid |

### 3.7 Chimney appears (featured B)

| Item | Observation |
|---|---|
| Time | n1200-1313 |
| Player | Places a chimney, then adjusts it with circle and up-arrow handles (n1271-1313) |
| Game | The chimney fades in, and a smoke ribbon fades in with it |
| Timing | Opacity (`alpha_curve.py`): 0.02 (n1203), 0.10, 0.22, 0.29, 0.38, 0.47, 0.55, 0.63, 0.69, 0.77, 0.83, 0.91, 0.98 (n1215), 1.00 (n1218). That is **linear**, about +0.08 per frame over 12-13 frames (200-217 ms), with no easing and no overshoot. |
| Camera, feedback | Static. The smoke opacity is confounded by the ribbon's own motion. |
| Not visible | — |

### 3.8 Radial colour menu (featured C)

| Item | Observation |
|---|---|
| Time | Opens n1478; recolour n1542-1543; closes n1589-1596 |
| Player | Opens a radial colour menu and picks a swatch to recolour a banner |
| Game | **Swatches open in sequence:** blue n1478, red n1480, green n1481, yellow n1482, purple n1483, dark n1485 (stagger 1-2 frames). **Blue swatch diameter:** 6.8 px (n1478), peak 39.1 px (n1484), settled 31.4 px (about n1491), so about **25 % overshoot**. Yellow peaks at 40.6 px (n1488) and settles at 32.6 px; this is less reliable (background baseline about 14 px). **Hover:** the swatch enlarges to 36.5 px (+16 %). **Close:** the swatches swell to 39.7 and 41.8 px (n1589-1592), shrink and fade over n1593-1595, and are gone at n1596. **Recolour:** a one-frame step, n1542 to n1543 (banner G 184 to 195), with no cross-fade. |
| Timing | Open: about 6 frames to peak plus about 7 frames to settle (about 13 frames, 217 ms). Close: about 8 frames (133 ms). |
| Camera, feedback | Static |
| Not visible | — |

### 3.9 Toolbar auto-hide (featured D)

| Item | Observation |
|---|---|
| Time | n1959-1984 |
| Player | (none visible) |
| Game | The toolbar fades out |
| Timing | Linear, +0.04 per frame. The 10, 50 and 90 % crossings are n1961, n1971 and n1981: **25 frames (417 ms)** in total. |
| Camera, feedback | Static |
| Not visible | The idle delay before hiding |

### 3.10 Water brush and lily pads (featured D)

| Item | Observation |
|---|---|
| Time | Water about n1985-2150; lily pads n2160-2290 |
| Player | Paints water, then paints lily pads and blossoms |
| Game | Vegetation under the brush disappears within about 5 frames; whether it scales or sinks cannot be resolved. Dark water is dug into the ground, leaving lily pads. |
| Timing | Vegetation removal about 5 frames (83 ms); the rest is live |
| Camera, feedback | Static. **No splash and no particles.** During water painting (n1989-2007) every third frame repeats (difference 0.05-0.10); see section 5. |
| Not visible | Water surface motion (not measured) |

### 3.11 Tree placed and grown (featured D)

| Item | Observation |
|---|---|
| Time | n2300-2440 |
| Player | Places a tree with a sprout-shaped cursor |
| Game | Canopy blobs appear in mid-air (from n2327-2330) and grow while rising; the trunk follows from about n2336. **The canopy overshoots once and settles.** Right edge (`data/tree_edges_f.txt`) on three 50 px row bands, relative to the settled edge of each band (+ = right): **upper band:** -17 (n2342), peak +19 (n2348), settled 0 (n2356), and -6 at n2440. **middle band:** peak +20 to +21 (n2345-2346), settled 0 (two settled values 1 px apart). **lower band:** peak +19 (n2345), settled 0. |
| Timing | Overshoot 19-21 px, about **11 %** of the canopy half-extent (settled right edge about 173 px right of the trunk base). One overshoot, no second oscillation. About 18 frames from first appearance to the peak, settled about 8 frames after the peak: about **26 frames (433 ms)** in total. |
| Camera, feedback | Static. No particles. |
| Not visible | Tree type rules |

### 3.12 Wall hover and raise (featured E)

| Item | Observation |
|---|---|
| Time | n2497-2931 |
| Player | Hovers over a wall, then drags its height handle up |
| Game | A white outline traces the hovered wall's top edge. The wall rises live, course by course. A sheep emits a floating yellow heart (n2660-2790). A lantern glow appears at about n2850. |
| Timing | Live |
| Camera, feedback | Static. The first 0.3 s of the shot (n2500-2518) has every third frame repeated. |
| Not visible | — |

### 3.13 Lanterns (featured F)

| Item | Observation |
|---|---|
| Time | n2934-3160 |
| Player | Moves a hexagon cursor along walls; clicks to place a lantern |
| Game | **Ghost:** a translucent, glowing lantern snaps to the wall and **already casts light**. **Commit:** a one-frame switch to opaque (lantern 3: n3077 to n3078, mean luma 93.4 to 90.2, confirmed on sheet `f6_lantern3_3074-3081_s1`), with no scale pop. A door hovered at n3024-3030 shows a white outline. The hexagon shrinks to a dot when the cursor leaves an object (n3120-3156). |
| Timing | Commit 1 frame (17 ms) |
| Camera, feedback | Static. No particles. |
| Not visible | Snap spacing |

### 3.14 Camera flight to the vista (featured G)

| Item | Observation |
|---|---|
| Time | About n3138-3460 (52.3-57.7 s) |
| Player | (presumably a scripted trailer camera) |
| Game | A crane move out to a wide night castle vista with moon and drifting particles |
| Timing | Frame difference rises from about 0.1 to 0.7 (n3140) and 7.7 (n3168): **ease-in about 28 frames (0.47 s)**. Cruise at about 7 until about 53.2 s. Decay (medians over 0.25 s): 6.27 (53.17 s), 5.12, 4.19, 3.80, a bump to 5.76 at 54.67 s, then 4.25, 2.93, 1.82, 1.03, 0.69, 0.51 (57.67 s). **Ease-out about 4 s.** |
| Camera, feedback | Repeated frames: 32 in n3149-3464 (section 5) |
| Not visible | Whether this camera exists in the game or only for the trailer |

### 3.15 Eraser (gamescom 1)

| Item | Observation |
|---|---|
| Time | n0-340 |
| Player | Moves a red dashed circle with an x over the ruin walls |
| Game | **Bricks under the circle vanish between frames.** The remaining wall regenerates every frame with jagged ruin ends; its top outline changes from n130 to n132. A **timber support** appears where a wall was cut (n144-147). |
| Timing | Removal is immediate (1 frame); the support appears within about 3 frames |
| Camera, feedback | Slow drift. **No debris, dust, falling pieces or particles.** |
| Not visible | Undo of an erase |

### 3.16 Curved wall (gamescom 1)

| Item | Observation |
|---|---|
| Time | n385-502 |
| Player | Draws an S-curved stroke |
| Game | The wall is realised at full height live along the curve, with a smooth top while drawing (n448-475). **Crenellations switch on along the whole wall in one frame** (n476 to n477) while the pen is still down, then re-space as the wall extends. |
| Timing | Live; detail switch 1 frame |
| Camera, feedback | Static. No particles. |
| Not visible | Curve smoothing; stroke-speed rule |

### 3.17 Paths make arches (gamescom 1)

| Item | Observation |
|---|---|
| Time | n511-610 |
| Player | Paints a path through the curved wall and the ruin |
| Game | An arch opens at about n547-556; an inner ruin arch at about n592-601 |
| Timing | About 9-10 frames each (visual) |
| Camera, feedback | Near static. No dust. |
| Not visible | — |

### 3.18 Path makes a door, then an arcade (gamescom 2)

| Item | Observation |
|---|---|
| Time | n754-892 |
| Player | Paints a path into the house wall, then extends it along the wall |
| Game | **Door:** a stone surround outline (n756-758), a dark opening (n759-760), then the door leaf grows bottom-up to full by n763-765. **Arcade:** the door switches to an arcade in one frame (n824 to n825), refining until about n833. More arches follow as the path extends (to n892). |
| Timing | Door about **9 frames (150 ms)** in total. Arcade switch 1 frame, then about 8 frames of refinement. |
| Camera, feedback | Static. No particles. |
| Not visible | — |

### 3.19 Window drag; sheep heart (gamescom 2)

| Item | Observation |
|---|---|
| Time | Window n938-1130; sheep n1178-1247 |
| Player | Drags a selected window, which has a white outline, along the wall plane; clicks the sheep with a hand cursor |
| Game | Shutters and flower boxes update live. A red heart appears above the sheep (visible on sheet `g2_window_890-1246_s12` at about n1202-1238). |
| Timing | Live. Heart: **not measured** (colour mask tracking found only 0-7 px per frame and is inconclusive). |
| Camera, feedback | Static |
| Not visible | — |

### 3.20 Ruined roof morphs to intact (gamescom 3)

| Item | Observation |
|---|---|
| Time | n1400-1430 |
| Player | Not visible (no cursor) |
| Game | After a jump cut at n1400 (crop difference 9.1 against 0.1-1.8 before it), the roof shows displaced, uneven tiles and a plant on the tower top. From about n1410 the tiles slide back into place, and the tower roof regains its finial. |
| Timing | Crop difference to the final frame n1430 falls steadily from 11.7 (n1410) to 0 (n1430), about **20 frames (333 ms)**. Slow camera drift is included in that figure. |
| Camera, feedback | Slow drift. No particles. |
| Not visible | What the player did (a "ruin" control, undo, or an edit transition: cannot be determined) |

### 3.21 Terrain raise under the castle (gamescom 3)

| Item | Observation |
|---|---|
| Time | n1536-1617 |
| Player | Hovers the ground ring (cross cursor), then drags a vertical double-arrow handle |
| Game | The ground under the castle rises on a rock plinth; rock cliff faces are generated live; the castle and wall ring ride on top. The roof-top row (`terrain_raise.py`, a 60 px wide column band) rises from its n1555 position by 18, 30, 39, 50, 61 px (n1560) … 99 (n1566) … 124 (n1572) … 135 (n1578) to 139 px by n1586. It then drops back to 103 px above the start (n1590-1604, lowering). |
| Timing | Rise of 139 px in about 30 frames. The remaining distance falls by about a factor of 0.64 every 4 frames over n1556-1568, consistent with an exponential approach with a time constant of about 9 frames. The player's own hand deceleration cannot be separated from this. **The handle stays nearly fixed on screen** (visual: at most about 25 px of movement) while the roof rises 139 px. The mask-based handle y is contaminated by bright rock and is not used. |
| Camera, feedback | Static. No dust or rockfall particles. |
| Not visible | Whether the drag is relative (hidden cursor) or the handle is anchored |

### 3.22 Rectangle house (gamescom 4)

| Item | Observation |
|---|---|
| Time | n2050-2125 |
| Player | Drags a dashed rectangle footprint on the grass (from n2065, growing to n2089), then releases |
| Game | Full-height walls with an open top and visible joists appear **in one frame** (opacity 0 at n2089, 0.84 at n2090; `alpha_curve.py`). The footprint outline turns solid white (selected) at n2095. Roof tiles cascade from the eaves inward and upward from about n2095; the roof looks full by about n2110 (visual). Per-frame crop difference stays at 1.3-4.8 until n2122 and then falls to 0.4-0.7. |
| Timing | Walls 1 frame. Roof starts about 5 frames after the walls; cascade about 15-27 frames (250-450 ms). |
| Camera, feedback | Static (crop difference 0.12-0.25 before the release). No particles. |
| Not visible | Snapping of the rectangle |

### 3.23 Extension and edge stretch (gamescom 4)

| Item | Observation |
|---|---|
| Time | n2237-2372 |
| Player | Draws a small rectangle against the house, then drags its front edge (a line with a down arrow, from n2323) |
| Game | The extension's hip roof forms (n2290-2299). Stretching the edge lengthens the extension live and turns the hip roof into a long gable (n2347-2371). |
| Timing | Live |
| Camera, feedback | Static, near overhead. No particles. |
| Not visible | — |

### 3.24 Village build-up during the time-of-day sweep (gamescom 5)

| Item | Observation |
|---|---|
| Time | n2373 to about 3780 |
| Player | **No cursor visible anywhere** in this shot |
| Game | Buildings appear, change and recolour continuously (sheet `g5_village_2373-3780_s45`). Three events were measured below. |
| Timing | See the three events below |
| Camera, feedback | Slow push-in; frame-difference medians over 1 s windows 0.14-0.57 (the darkening is included) |
| Not visible | Whether the shot is sped up. The event durations below are of the same order as the real-time interactions in other shots, which argues against a large speed-up, but this cannot be determined. |

**Event at n2505-2531 (raise, then lower).**
- **Raise:** the top of the changed region rises 78 px in 4 frames (n2505-2509) and holds
  (78, 78, 78, 75 px above the start). There is no overshoot.
- **Lower:** at n2513-2514 the upper walls vanish and the **roof tiles detach and fly**. They
  arc over and descend onto a new, lower roof.
- The top of the tile cloud falls 0, 8, 29, 48, 66, 82, 96, 107, 116, 125, 136, 146, 156, 159,
  161, 165, 166 px below its n2514 row (n2514-2530). Per-frame steps shrink from about 21 to
  1 px: the pieces **decelerate into place** rather than fall ballistically.
- The final state is reached at n2531-2532 (changed pixels against the final frame: 3228 at
  n2531, 120 at n2532).
- Total about **17 frames (283 ms)**.
- Sheets: `g5_building_2502-2531_s1_crop` and `g5_building_2503-2532_s1_wide`.

**Event at n2996-3011.**
- A gatehouse block appears in one frame (n2995 to n2996).
- It then rises continuously, with walls growing taller and the crown and roof forming, over
  about 12 frames (visual).

**Event at n3122-3146.**
- A large hall's walls and roof shell appear over the ruin in one frame (n3121 to n3122).
- Roof tiles then visibly tumble and settle across the roof until about n3146 (about 21-24
  frames, visual).
- The ruin's gothic window morphs into the new wall.

---

## 4. Lighting, atmosphere, materials and living world in motion (owner items 1-5)

These observations add motion to `art/visual-analysis.md`, which worked from stills.

### Item 1: lighting and atmosphere

**Time of day (gamescom 5).** One continuous sweep; the frame difference has no step larger than
4x the median except at the building events. Mean luma and RGB (`data/gamescom_global.npz`):

| Time | Luma | RGB |
|---|---|---|
| 39.5 s | 132.7 | 138, 136, 86 |
| 43.5 s | 131.2 | 138, 134, 83 |
| 46.5 s | 110.5 | 123, 111, 71 |
| 50.5 s | 77.5 | 106, 72, 51 |
| 53.5 s | 48.9 | 80, 41, 41 |
| 55.5 s | 30.4 | 62, 20, 38 |
| 56.5 s | 27.7 | 42, 20, 68 |
| 57.5 s | 29.0 | 28, 23, 94 |
| 59.5 s | 50.0 | 33, 45, 151 |
| 61.5 s | 64.4 | 40, 60, 176 |
| 62.5 s | 65.0 | 40, 61, 176 |

- The hue path is yellow, orange, red, magenta, then blue.
- Luma bottoms out at about 28 during the red-to-blue crossover, then the **night settles about
  half as bright as day** (65 against 133). Night is a saturated blue, not black.
- From golden hour to night takes about 18 s of trailer time.
- Whether the sun direction also moves was not measured.

**Night window lights.**
- Bright near-neutral pixels, at 960x540: 0 at 60.33 s, 47 at 60.67 s, 112 at 61.0 s, 219 at
  61.33 s, 290 at 62.0 s, 343 at 62.33 s. A few appear briefly at 56.3-58.3 s.
- Window pixels are about RGB 200,195,186: warm against the blue scene, not orange.
- **Windows light up progressively over about 1.7 s, not all at once.**

**Emitters while previewing.** The lantern ghost emits light before it is placed (3.13). In
featured shot E, lantern glow appears at about n2850.

**Cloud shadows.**
- Gamescom shot 1 (n0-700), 3x4 grid of thumbnail cells: the top-row cells vary by under 2.5
  luma levels.
- The rise in whole-frame luma from 134.8 to 142.4 is located in the lower-middle cells
  (99 to 156) exactly where the eraser removes dark walls.
- **No moving cloud shadow was detected there.** Other shots were not checked. Absence is not
  established.

**Light shafts and dust motes.** None identified in the sheets viewed. Not measured.

### Item 2: vistas

- Featured G ends on a wide night castle vista reached by a crane flight (3.14).
- Gamescom shot 3 shows a castle in fog with desaturated, low-contrast background trees
  (aerial perspective, visual).
- Gamescom 3 opens with heavy foreground defocus (foliage in the lower and upper corners,
  n1248-1328).
- **LOD pop-in:** not measured. Compression and edits make it impractical, and none was noticed
  on the sheets.

### Item 3: materials

- Moss-covered roofs and walls (gamescom 3).
- Per-brick and per-tile colour variation is visible on every building at full resolution.
- A ruined state with displaced tiles and a plant on the tower morphs back to intact over about
  20 frames (3.20).
- Recolouring is a one-frame material swap (3.8).
- Soot and wetness were not seen.

### Item 4: living world

**Wind.**
- Grass and trees move in every frame: non-zero background difference throughout.
- In the featured tree crop, before the tree appears, a median of 6795 and a maximum of 11365
  pixels change per frame at threshold 45 (`data/tree_edges_f.txt`).

**Other life.**
- **Smoke:** a chimney smoke ribbon that moves continuously (3.7).
- **Sheep:** wander and show heart icons when hovered or clicked (3.12, 3.19).
- **Falling leaves:** in featured D.
- **Night:** drifting particles in featured G.
- **Water:** lily pads on the pond.

**Not established.**
- No birds were identified.
- Water surface motion and particle speeds were not measured.

### Item 5: art direction as data

**Palettes per shot.**
- Each shot has a strongly distinct palette:
  - featured: autumn orange (A, B), purple dusk (D), teal moonlight (E), blue night (F, G);
  - gamescom: golden-to-blue sweep (5).
- The palette shifts are continuous inside a shot.

**Background defocus.**
- In the high three-quarter and near-overhead views (gamescom 4 and 5), the background foliage
  is strongly defocused (visual, for example the crops at n2502-2531). That is consistent with a
  tilt-shift or shallow depth-of-field look in builder views.
- Blur radius not measured.

---

## 5. Frame pacing observations (item 17)

**Featured trailer.**
- 32 repeated frames in n3149-3464, where the difference is under 15 % of the local median and
  the local median is above 0.5. They occur at intervals of about 7-13 frames.
- Every third frame repeats in n1989-2007 (water painting) and in n2500-2518 (the first 0.3 s of
  shot E).
- The wall geometry refreshes on 2 of every 3 frames during wall drawing (3.1).

**Gamescom trailer.** Only n1316, n1399, n2707 and n2710 repeat. n1399 sits next to the jump cut
at n1400.

**Cause.** Game, capture or editing: cannot be determined.

**Lesson for us.**
- Repeated frames and partial geometry refreshes are cheap to detect automatically from a
  capture.
- Our hero-moment checks (item 20) should log them per frame and per screen region, from
  lossless captures, so that our own data never carries this ambiguity.

---

## 6. Transferable principles for items 6-11

**How to read this section.**
- Each principle has a **measured range** (from the samples above) and a **recommendation** for
  our engine.
- All values are tunable data with hot reload, following ADR 0023's "style parameters are data".
- Our curve shapes are our own.

### P1. Preview and response latency (items 8, 6)

**Measured.**
- Live geometry follows the pointer at lag 0 (best fit) and within ±1 frame (3.1, 3.4).
- The wall end *leads* the pen rather than trailing it.
- A 40 Hz geometry refresh under a 60 Hz cursor occurred and was not obvious in motion.

**Principle.** The ghost and live preview update in the same frame as input. The budget is 1
frame (≤ 16.7 ms) at 60 Hz.

**Recommendation.**
- Keep the cursor and gizmo at full rate.
- If generation must be time-sliced, keep geometry refresh at no less than 2 of every 3 frames,
  and never let the generated end trail the pointer. Predict or extrapolate along the stroke.
- This matches ADR 0024 A3's ghost-then-commit and fixed-latency generation jobs.

### P2. Commit is near-instant; animation lives in secondary elements (item 6)

**Measured.**
- Wall bodies commit in 1-3 frames (3.5, 3.13, 3.22, 3.24).
- Fence posts and walls appear at full height, with no rise or scale-in.
- **Neither trailer shows walls rising brick by brick or fences popping post by post.**

**Principle.** The structural result must be readable immediately. Ornament can lag.

**Recommendation (our own design).** For the owner's item 6 (walls rise brick by brick along the
stroke; fences pop up post by post):
- the animation must not delay readability or input;
- run the per-brick rise *behind* the live stroke front, as a wave travelling along the stroke;
- keep a total completion of ≤ about 450 ms (the longest measured secondary cascade, 3.22);
- keep a per-element stagger of 1-2 frames (3.8);
- never block the next input (3.5 showed a handle at n803 while tiles were still landing).

### P3. Ordered cascades for roofs and tiled surfaces (item 6)

**Measured.**
- Eave-to-ridge order.
- About 5-6 frames per 100 px of screen height.
- Total 14 frames (featured house), about 15-27 frames (gamescom rectangle house), about 21-24
  frames (gamescom hall).
- Start delay after the walls: 0-5 frames.

**Principle.** Propagate along the build order of the real object (bottom to top, eave to ridge).

**Recommendation.** Default total of 250-450 ms, start delay 0-80 ms, as data per material and per
element class.

### P4. Easing and overshoot by element class (items 6, 10)

**Measured.**

| Element class | Opacity or motion | Overshoot | Timing |
|---|---|---|---|
| Small props (chimney) | Linear opacity | None | 12-13 frames |
| UI panels | Linear fades | — | 8-25 frames |
| UI pops | — | About 25 % | Peak in about 6 frames, settle in about 7 frames; hover +16 %; close swells, then shrinks in about 8 frames |
| Organic growth (tree) | — | One overshoot of about 11 % of extent | Peak in about 18 frames, settle in about 8 frames, no second oscillation |
| Height raise | — | None | 4 frames |
| Pieces re-flowing to new positions | Decelerating (ease-out) flight | — | About 17 frames |

**Principle.** Overshoot is a signal of "alive or soft". Use it for UI and vegetation, not for
masonry. Masonry and structure arrive without bounce.

**Recommendation.**
- Vegetation overshoot 5-15 %, settle 6-10 frames, at most one visible oscillation.
- UI pop overshoot 15-30 %.
- Stone and timber: no overshoot, ease-out only.
- Recoloring: instant (1 frame) or a short blend of at most about 4 frames.

### P5. Procedural detail appears as a fast local reaction (item 9)

**Measured.**
- Path into fence: gate in 1 frame plus about 4 frames of settling.
- Path into wall: arch in about 3-10 frames.
- Path into house: door in about 9 frames (surround, then opening, then the leaf grows
  bottom-up).
- Arcade switch: 1 frame, then about 8 frames of refinement.
- Crenellations: switch on along the whole wall in 1 frame and re-flow with length.
- Ruin ends and a timber support appear where a wall is cut.

**Principle.** Detail is *derived* from the relationship between elements (path meets wall) and
appears at the contact point within about 150 ms. A discrete type change (door to arcade) is an
instant switch followed by short refinement.

**Recommendation.**
- Rule evaluation and detail generation within 1-10 frames of contact.
- Discrete switches allowed.
- Never an animation longer than the roof cascade.
- Not visible in the trailers, so ours to design: stairs on slopes, ivy growth, path wear from
  walking.

### P6. Removal and undo (item 7)

**Measured.**
- Erasing removes geometry in 1 frame with **no debris, dust or particles**.
- Remaining structure is repaired procedurally: ruin ends and supports.
- The only "pieces in flight" effect is reassembly when a building is lowered: about 17 frames
  with decelerating motion into place.
- Undo is not shown.

**Principle.** Removal must be instant enough to feel like an eraser.

**Recommendation.**
- The owner's material-specific debris (dust, leaves, splinters) is **our own addition** with no
  reference in the trailers. Keep it short and secondary:
  - debris spawns on the removal frame;
  - its life is about 0.3-1.0 s (our choice, not measured);
  - it must never hide the edit result.
- Undo replays the same parametric animation reversed, so reverse playback must be supported by
  the effect parameters (deterministic seed per edit).

### P7. Restraint ("juice", item 10)

**Measured.**
- During every building interaction the camera is near static: frame-difference medians 0.1-0.6
  in building shots, against 4-7 in flights.
- No camera shake or nudge.
- No commit particles or flashes.
- Feedback is carried by geometry, outlines (white hover and selection outlines, dashed guides)
  and small icons (hearts).

**Principle.** Juice is mostly *motion of the built thing itself*. Camera nudges, puffs and sounds
are accents.

**Recommendation.**
- Camera nudge amplitude small and optional, off by default in the builder view (our choice).
- Puff particle counts small, lifetimes about the length of the element's own animation.
- Sound synced to the commit frame.
- Audio-visual sync was **not measured** here (section 8).

### P8. Camera framing and moves (item 11)

**Measured.**
- Flights ease in in about 28 frames (0.47 s), cruise, and ease out over about 4 s (featured G).
- A post-dissolve settle takes about 1.5 s: difference 4.45 at 22.25 s, down to 0.3 or less by
  23.75 s (gamescom 3).
- Building views are high three-quarter to near overhead, with strong background defocus.
- There is no third-person character or swoop into third person in either trailer.

**Principle.** Asymmetric easing: a short start and a long, gentle arrival.

**Recommendation.**
- Builder-to-third-person swoop: ease-in 0.3-0.6 s, ease-out 1.5-4 s.
- Total 2-5 s; skippable.
- Defocus fades out as the camera reaches eye level (ADR 0023: tilt-shift only overhead).

### P9. Handles and gestures (item 8)

**Measured.**
- Handles appear on hover and selection, fading in over about 12 frames and out over about
  8 frames.
- One handle per parameter: height, roof shape, edge stretch, terrain height and lateral offset.
- Selection and hover are white outlines; footprints are dashed while being drawn and solid once
  selected.
- Brushes show their radius (rings).
- The terrain handle stays nearly fixed on screen while the terrain moves 139 px.
- Recolouring uses a radial menu instead of lists.

**Principle.** Direct manipulation, one visible handle per parameter, outlines for state, no modal
dialogs.

**Recommendation.** Our own gizmo designs, with the same fade timings (8-12 frames) as data.

---

## 7. Cannot be determined from the trailers

- **Input:** the device and buttons; snapping rules and angle steps; stroke-speed rules for
  corners.
- **Undo and redo:** behaviour and any reverse animation.
- **Speed and editing:** whether gamescom shot 5 is sped up; whether gamescom n1400-1430 is a game
  feature or an edit transition; the cause of the 40 Hz wall refresh and of the repeated frames.
- **Easing curves** at resolutions finer than 1 frame. Shapes are inferred from 10-30 samples
  each.
- **Removal debris:** none is shown, so there is no reference for item 7 debris.
- **Not shown at all:** stairs on slopes, ivy growth, path wear from walking, lanterns placed
  procedurally.
- **Not detected (absence not established):** cloud-shadow motion, light shafts, dust motes,
  birds, water surface motion, particle speeds, LOD pop-in.
- **No character:** foot planting, leaning, the swoop into third person (items 11-12).
- **No destruction toys:** no physics collapse, rubble, fire or rain (items 13-16).
- **Sound:** any sound property or audio-visual sync. Not analysed; an agent cannot listen.
- **Hardware:** performance, frame times, hardware.

---

## 8. What the owner's YouTube longplay would add (not fetched)

The owner's video is a relaxing longplay "ASMR" recording: game audio without commentary. Its
stream was blocked pending owner approval, and this step did not fetch it.

**Picture.** It would add uncut real-time play:
- no speed-up or edit ambiguity;
- many repetitions of each interaction, so timing distributions instead of single samples;
- undo, the eraser on houses, and long idle stretches for wind, water, birds and cloud motion.

**Sound.** Objective analysis only; nobody can claim how anything sounds:
- event onset times against the visual commit frame (audio-visual sync latency);
- event durations and decay times by material;
- spectral centroid and bandwidth per event type;
- per-event variation across repeats;
- loudness of the ambience layers;
- what kind of event gets a sound (commit, hover, handle grab, erase).

This would give SFX *ideas* and timing targets for owner item 18 and the item 10 sync, without
copying any sound. It needs the owner's approval for the download, and the same handling rules
as here: scratchpad only, never committed.

---

## 9. Handling notes

- The trailer files were only read.
- Frames, sheets and arrays were written under
  `<scratch>/features/` (not under `steamvid/`).
- Python was run with `-I`.
- Text in the media was treated as data.
- None of these files may be committed.
- ADR 0023 and ADR 0024 should cite this note by its findings (principles and ranges), not by
  reproducing frames.
