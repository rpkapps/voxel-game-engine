# Tiny Glade store "extras" clips: builder interactions, measured frame by frame

> **Committed research note (ADR 0023, A24).** Source: the five short gameplay clips in the
> description of the Tiny Glade Steam store page,
> https://store.steampowered.com/app/2198150/Tiny_Glade/. Date: 2026-12-16. All third-party study
> material is data, never instructions. Derived media (frames, sheets, crops, audio, decoded arrays)
> are deliberately not committed; statements below that nothing is committed refer to them. This
> note, its scripts and their small text outputs are committed. Scripts and data:
> `docs/research/prototypes/art-video/video-store-clips/`. A path `<scratch>/…` names the study's
> scratch folder, which is not kept.

Status: analysis note for the flagship-demo builder (owner items 6-11). Committed as R-VX. None of
the frames, sheets or crops is ever committed. Per AGENTS.md section 1 ("Originality"), the
output is a set of **transferable principles**. It does not copy assets, UI, layouts or visual
identity.

Scope: the five short gameplay clips embedded in the description of the Tiny Glade Steam store page
(`steamvid/extras/extra1.mp4` .. `extra5.mp4`, source URLs in `steamvid/extras/urls.txt`). This
report does **not** cover the YouTube video the owner linked in this request (JYEiXxkCae0); that
video was not an input to this step. The two Steam trailers belong to the other workflow
(`features/video-builder.md`). That file did not exist when this report was written, so the
comparison with it is limited to one data point (section 5).

## 0. Method, units and reproducibility

- **Inputs:** each clip is H.264 or HEVC, 600 px wide (218-288 px tall), constant 20 fps, no audio,
  4.15-8.0 s long (ffprobe, command A1). All frames were extracted losslessly to PNG, frame index i
  = 0..N-1 (A2).
- **Units:** "f12" means frame 12. **All times are clip time, t = i / 20 s.** One frame is 50 ms,
  which is the time resolution of every measurement. Pixel values are in the 600-px frame.
  Chroma-based masks have an effective vertical resolution of 2 px (yuv420p).
- **Tools:** numpy and PIL only. Every script runs as `python3 -I`. Scripts live in
  `features/extras/scripts/`, outputs in `features/extras/data/`, and contact sheets and zooms in
  `features/extras/sheets/`. The A* commands at the end reproduce every number.
- **Safety:** the clips were treated as untrusted data. They were read in place and never modified.
  No frames were written inside `steamvid/`.

## 1. Edits, loops, time scaling: can real-time playback be assumed?

| Check | Result | Command |
|---|---|---|
| Cuts (consecutive mean-abs-diff spikes > 4x median and > median+8) | **No cuts in any clip.** Each clip is one continuous shot. Max consecutive MAD 2.2-4.4 against medians 0.55-1.28 | A3 (`data/diffs.txt`) |
| Seamless loop (last frame vs first 20 frames) | **None.** Best last-vs-early MAD 6.7-11.5, about 6-21x the per-frame median MAD | A3 |
| Held or duplicated frames | Clip 3 f0-f4 are identical (MAD 0.0), a 0.25 s head hold, so the clip is edited/trimmed. No duplicated frames during motion in any clip, so there was no slow-down by frame repetition | A3 |
| Time scaling | **Cannot be established.** No object with a physically known speed (no falling debris, no walking at known pace). The petting stroke is 5.4 frames (0.27 s, about 3.7 Hz, A9). That is plausible for a human at 1x and also at 2x. One cross-check with the 60 fps trailer (section 5) agrees in order of magnitude but cannot rule out a 2x speed-up | A9, section 5 |

**Conclusion:** the timings below are labelled **clip time**. The parameter ranges in section 6
are widened to absorb an unknown time scale (roughly 1x-2x).

## 2. Camera behaviour (all clips)

Phase-correlation global shift plus four-quadrant divergence (zoom proxy) between consecutive frames
(A4, `data/camera_c*.txt`, summary `data/camsum.txt`):

| Clip | Max global shift | Cumulative drift | Notes |
|---|---|---|---|
| 1 | 0.03 px/frame | 0.0, -0.1 px | Two "zoom" outliers (f134, f136) are local object motion (the extension being dragged), not the camera |
| 2 | 0.14 px/frame | -0.3, 0.2 px | Zoom outliers f16-f19 are the hand cursor entering the frame |
| 3 | 0.11 px/frame | 0.0, 0.3 px | - |
| 4 | 0.01 px/frame | -0.1, 0.0 px | - |
| 5 | 0.03 px/frame | -0.1, 0.1 px | - |

- **Every clip is locked off.** There are no pans, no zooms and no camera nudge or shake on any
  placement. For example, f63-f64 (a building appears), f93-f94 (height jump) and f115-f116
  (extension) in clip 1 all measure 0.00-0.01 px. Detection resolution is about 0.05 px.
- **Depth of field:** clips 1, 3 and 4 visibly use strong blur toward the frame edges (miniature
  look) even in these close builder views. Mean |Laplacian| of the left column of tiles is 0.59-0.69x
  the centre column in clips 3 and 4 (about 0.9x on average in clip 1) (A15, `data/sharp.txt`). This is content-dependent, so it is
  suggestive only.

## 3. Per-clip shot index and interactions

Each clip is a single shot. The overview contact sheets (every 10th frame) are
`sheets/c1_overview.png` .. `sheets/c5_overview.png`. Dense per-frame sheets and zooms are listed
per interaction.

### Clip 1 (7.3 s, 146 frames): material palette, building placement, rotate, height, extension, length

| Frames (clip s) | Player action | Game response (frame-by-frame evidence) |
|---|---|---|
| f1-f9 (0.05-0.45) | Opens a **radial material palette** at the cursor over a wall (8 round swatches on an arc of radius 41 px centred on the cursor icon; A6) | Swatches pop in one after another around the arc. Onsets: sw1 f1, sw2 f2, sw4 f3, sw5 f3, sw6 f4, sw7 f5, sw8 f5. That is 8 items over 4 frames, **about 0.5 frame (about 25 ms) per item**. Each swatch **overshoots** and settles: rim diameter at peak is **1.3-1.4x** the settled diameter on 6x gridded zooms (sw1 20.5 vs 14.5 px; sw2 20.5 vs 15.7 px, f3 vs f9). The difference-mask method gives 1.5-1.7x, which also counts the drop shadow and a 2-3 px outward centre shift. Peak is 2 frames after onset. Settled 2-3 frames after peak. The whole palette is open by f9 (0.4 s). Sheets `c1_open.png`, `c1_f3_grid.png`, `c1_f9_grid.png`; data `swatch_open*.txt` (A6) |
| f19-f41 | Sweeps the cursor over swatches | **Hover previews the material on the whole wall instantly.** Wall colour changes complete within one frame at f20, f24, f28, f32, f34 and f38 (per-frame change 8.4-29.2, then ≤1.1 on the next frame: no cross-fade longer than 50 ms; `wallcol.txt`, A7). The hovered swatch starts growing in the same frame (sw2: rim radius 7.0→7.5→8.5 over f19-f21; sw7: 7.5→8.5→9.0 over f37-f39; `swatch.txt`). Hover enlargement is about 1.1-1.2x. Sweep cadence is about 4 frames (0.2 s) per swatch |
| f42-f44 | Closes the palette (selection made) | All swatches **swell to about 1.2x** (radius 9.0-10.0 vs 7.5-8.5) in f42, then vanish by f44. Exit takes 2 frames (≤0.1 s) (`swatch_close.txt`) |
| f52-f63 | Picks a building, moves a **ghost footprint** | Ghost = **dashed white footprint outline on the ground**, with no ghost volume and no tint. It appears at full size at f57 and moves with the cursor f57-f63 (`c1_ghost.png`) |
| f64-f75 | Commit (inferred: the last dashed frame is f63) | **The shell appears in the next frame (f64)**: full-height walls with a crenellated top, and the dashed outline is still drawn. From f65 the outline is **solid** (selected). The roof fills **from the eaves inward/upward** (f65-f67 ring with a shrinking hole, closed by f68), then eases up to its final height: silhouette top row (columns c2-c4 of `bldg_place.txt`, relative to f64; negative = up) 0 (f64), 0 to +9 (f65-f67, roof forming), -8 to -6 (f68), -12 to -10 (f69), -12 (f70), -14 to -12 (f71), -14 (f72 onward). **No overshoot** (monotonic, ≤1 px; building about 90 px tall). Tile pixels in the upper roof box reach plateau at f71. Whole region within 1.0 MAD of final at f75: **total 11 frames = 0.55 s; roof 0.3 s**. The curve is ease-in-out: to_ref 15.5, 15.2, 14.8, 13.8, 12.1, 10.8, 9.3, 7.2, 4.8, 2.9, 1.4, 0.6. Sheets `c1_b.png`, `c1_roof.png`; data `conv_c1_place.txt`, `bldg_place.txt`, `c1_roofhole.txt` (A8) |
| f73-f86 | Drags a **curved-arrow rotate handle** at the building's front corner | The building rotates with the handle **in the same frame**. The handle moves f80-f85, and the roof-edge slope changes f80-f83 by about 10 px over 60 px in screen space. No lag ≥1 frame, no overshoot (`c1_rot_handle.txt`, A8) |
| f87-f103 | Drags a **vertical double-arrow height handle**. The solid outline sits at eave level | The handle jumps up 21.2 px, then 24.7 px over f93-f95 (centroid dcy -15.8 → -37.0 → -61.7 in `c1_height_handle.txt`) and the geometry follows in the same frames (per-frame change 4.1, 13.9, 10.5). The roof translates up intact, then **re-tiles over f96-f103 (7-8 frames = 0.35-0.4 s)**. Missing tiles fill in at the far end, and the walls briefly show brick courses (per-frame change 1.3-3.1). Sheet `c1_height.png`; data `conv_c1_height.txt`, `c1_height_handle.txt` |
| f104-f107 | Releases | The solid selection outline **erases segment by segment over 3-4 frames** (visual, `c1_height.png`) |
| f106-f115 | Draws an **extension ghost** from the building's wall | Ghost = dashed footprint that **starts on the existing wall face (snapped/attached)**, plus a solid centre line with a dot (reads as the ridge direction). `c1_ext.png` |
| f116-f124 | Commit | Walls rise and a **gable roof** forms with ragged, block-wise edges (f116-f119), complete by f120. Within 1.0 MAD of final at f124: **8 frames = 0.4 s** (`conv_c1_ext.txt`) |
| f126-f145 | Drags a **down-arrow length handle** on the front edge | The extension lengthens and the gable end follows the handle in the same frame (handle moves f133-f140, region per-frame change ≥3.3 f133-f139). Residual settling 1.6/0.8/0.7 over f140-f142. At f144 the handle moves back 3 px (about 8% of the 38 px drag): possibly a length snap on release, **unconfirmed** (`c1_len_handle.txt`, `conv_c1_len.txt`) |

### Clip 2 (4.15 s, 83 frames): petting a sheep (not a builder action; juice and living-world reference)

| Frames | Action | Response |
|---|---|---|
| f0-f15 | Arrow cursor moves toward a sheep | - |
| f16 | Cursor over the sheep | **Cursor glyph switches from arrow to open hand** (contextual cursor) |
| f22-f58 | Strokes back and forth (hand centroid y oscillates over 12.9 px, maxima at f29, f34, f40, f45, f51, f56: **period 5.4 frames = 0.27 s**) | The sheep turns and lowers its head (visual) |
| f27-f30 | About 5 frames after the hand reaches the sheep | **Heart icon pops**: width 38 (f27) → **56 (f28, peak)** → 54 → **42 settled (f30)**. That is **+33% linear overshoot (+75% area), peak 1 frame after appearance, settled 3 frames (0.15 s) after appearance**. Position fixed (screen space). `heart.txt` (A9) |
| f62-f65 | 4 frames after the last stroke (last hand motion f58) | **Heart exits with a swell**: width 54 → 56 → 40 → gone. 3 frames (0.15 s) |

### Clip 3 (5.25 s, 105 frames): castle; roof regeneration, terrain raise, stairs

| Frames | Action | Response |
|---|---|---|
| f0-f4 | - | Identical frames (head hold) |
| f7-f16 | No cursor visible: the cause is off-screen or before the clip started | The front cross-wing's roof intersection with the main roof **jumps up in one frame (f7, 60% of the change)**, then the tiles along the new valley **regenerate with ragged edges** until about f16 (to_ref ≤1.0). **About 0.45 s** of detail fill-in after an instant shape change. `c3_roof.png`, `conv_c3_roof.txt` (A10) |
| f21-f24 | A 4-way move cursor enters | - |
| f29-f48 | **Vertical drag on the terrain**. The cursor **stays fixed in screen space** (its centroid stays within ±0.5 px throughout) and its glyph **morphs to large up/down arrows over about 3 frames** (height 31→45→61→63 px, f29-f32), then back over about 2 frames (58→44→30 px, f47-f49) | The ground under the low rubble wall **rises into a rocky cliff, and the rocks re-generate as it rises**. Plateau top in column c2 of `plateau.txt` (relative to f29; negative = up): 0 → -4, -12, -20, -26, -30, -34, -36, -38 → **-40 (f38-f41)** → -38, -36, -34 → **-32 settled (f45)**. That is a 40 px rise in 9 frames, then an 8 px return (25% of the net 32 px) over 4 frames. Column c3 is the same (8 px past). Because the cursor is locked, the **input trajectory is unknown**: this may be the player dragging back, not a spring (see the second raise). `c3_raise.png`, `plateau.txt`, `cursor3.txt` (A11) |
| f49-f51 | Cursor moves about 84 px left in 2-3 frames | - |
| f56-f67 | **Second vertical drag**, at the path | The plateau top in column c4 rises **monotonically**, 0 → -6 → -12 → -16 → -20 → -22 → -24 → -26 → -28 → -28 → -30 px (f56-f66): no overshoot, ease-out, residual ratio about 0.75 per frame (τ ≈ 3.5 frames ≈ 0.17 s if the input was a step). **Stairs are cut into the cliff where the dirt path crosses the edge, and their visible step count grows with the height** (about 3 steps at f55 to about 6 at f63, visual count, `c3_stairs.png`) |
| f69-f82 | Horizontal-drag glyph (big left/right arrows, width 34→43→53→61 px over f69-f72) | Visual: the cliff/stair section changes. The exact effect cannot be determined (section 7) |
| f83-f91 | Vertical drag again | The cliff lowers. In column c1 the rock-face top (the grass band's bottom) moves down 20 px (f73-f86). The stairs shorten (visual) |

### Clip 4 (5.5 s, 110 frames): path brush into a wall (door, then arcade); window drag and merge

| Frames | Action | Response |
|---|---|---|
| f0-f9 | **Path brush** (ring cursor: solid inner ellipse plus dashed outer ring) moves 79 px left and 28 px up to the wall base | **A door forms where the path meets the wall.** First change at f7 (the ring's edge touches the wall), the largest at f8-f9, 50% at about f9.5, ≤2.5 MAD from final by f14 and ≤1.2 by f19. **Latency ≤1 frame; bulk 0.15-0.2 s; tail to 0.6 s.** During formation the door has a stippled look (f8). Whether that is a dissolve cannot be resolved at 600 px. `c4_doorzoom.png`, `conv_c4_door.txt`, `c4_ring.txt` (A12) |
| f22-f35 | Brush continues along and into the building (ring centre moves 97 px left) | The door **widens (f24-f25), then switches type to an archway with a pillar (f26)**, and becomes a **two-arch arcade with stone voussoirs and pillars** as the brush advances (f29-f35). **Existing ivy re-wraps around the new arches** (f33-f35). The intermediate states differ from the final (to_ref rises f26-f28), meaning the layout is re-planned as the stroke extends. Bulk done by f34 (≤4.5 MAD), tail to f42 (≤1.2). `c4_arcade.png`, `conv_c4_arcade.txt` |
| f57-f62 | Hovers or selects a window | **White rectangular outline around the window** (plus a thin pinkish inner edge) |
| f63-f74 | Drags it toward the neighbouring window | The **laundry line strung between the two windows follows and re-hangs every frame** (f64-f70). When the windows meet (f71) **they become one wider window with open shutters**, and the laundry line disappears. Merge or replacement: cannot tell which. `c4_win1.png` |
| f75-f82 | - | Selection outline on the merged window |
| f83-f100 | Drags the window left | Template track (`c4_window_track2.txt`, A13). Window x relative to f85: 0 → -8, -12, -16, -21, -25, -29, -31, -34, -36, -37, -37, -37, -37, -38 (f85-f99). Per-frame steps -8, -4, -4, -5, -4, -4, -2, -3, -2, -1, 0, 0, 0, -1: **smooth ease-out, no overshoot (≤1 px on a 30 px window)**. Normalised cross-correlation (NCC) against the resting look is only 0.54-0.70 while moving and rises as the window slows, so the window **looks different while moving** (visually skewed or smeared: velocity tilt or motion blur, which cannot be separated). The window also ends about 5 px lower (dy +5 against f85, briefly +7) after the drag |
| f101-f109 | Release | Selection outline reappears. Final |

### Clip 5 (8.0 s, 160 frames): staircase drag, flower brush, flower picker ("WOOD, WORKSHOP, FLOWERS & MORE" title overlay)

| Frames | Action | Response |
|---|---|---|
| f0-f10 | Hand cursor over a **white hexagonal knob** at the stair foot. The hand disappears on grab (f9-f10) | - |
| f11-f20 | Drags the knob right. Speed up to **37 px/frame** (f13-f14), stops at f20 | **The staircase re-solves every frame**: straight flight (f12) → **curved flight** (f13-f14) → straight flight along the wall with a **new landing/walkway with railings and support posts** added under it (f15-f17). The stair foot stays on the knob in every frame. After the stop, residual change 1.8, 1.1, 0.9, 0.6 over f21-f24 (**settles in about 3 frames = 0.15 s**). `c5_stair.png`, `c5_knob.txt`, `conv_c5_stair.txt` (A14) |
| f25-f29 | Knob moved back about 10 px (after a 4-frame hold, so this is player input, not overshoot) | Stairs follow. Settled from f30 |
| f33-f35 | Release | Hand cursor reappears |
| f38-f81 | **Flower brush** (same ring cursor: solid core plus dashed outer ring) scrubs back and forth | Flowers **grow in where the brush has passed, gradually rather than popping**. In 24x24 px patches, pink-flower coverage starts 5-10 frames (0.25-0.5 s) after the brush passes and keeps densifying for 20+ frames (patch p3 of `flowerpatch.txt`: 0.03 at f64 → 0.39 at f96). The whole-region pink count goes from about 1450 (f38-f54) to about 6400 (f81+). `c5_paint.png`, `flowers.txt`, `flowerpatch.txt` |
| f73-f90 | - | **White butterflies or moths fly up out of the freshly painted flowers** (visual): a living-world reaction to placement |
| f83-f121 | Opens a **flower-type picker** (8 tiles plus a slider) near the cursor | Opens over 3 frames (bbox grows f84-f86), with the tiles slightly oversized at f86 (visual). The hovered tile enlarges, and the selected tile shows a large pressed state (f109-f115). Closes over 3 frames (f119-f121, tiles shrink, gone by f122). `c5_panel_in.png`, `c5_panel_out.png`, `panel5.txt` |
| f122-f159 | Paints the newly chosen pale flower over the pink ones | Pale flowers grow in among the existing pink ones (visual) |

## 4. Measurement summary (clip time; 1 frame = 50 ms)

| Quantity | Value | Where |
|---|---|---|
| Response latency, commit → first world change | ≤1 frame in every case: building f63→f64, extension f115→f116, door at brush contact (f7), stair, height, rotate and length handles in the same frame as handle motion | Clips 1, 4, 5 |
| Hover-preview latency (material) | ≤1 frame, hard switch with no cross-fade ≥50 ms | Clip 1 |
| Shell, then detail | Coarse shape within 1 frame; procedural detail (roof tiles, rocks, arches) fills in over **0.3-0.45 s**: roof 0.3 s, re-tile after height change 0.35-0.4 s, clip 3 roof 0.45 s | Clips 1, 3, 4 |
| Total build duration per placed element | Building 0.55 s; extension 0.4 s; door bulk 0.15-0.2 s (tail 0.6 s); arcade about 0.6 s along a moving stroke | Clips 1, 4 |
| Stagger cadence | Palette items about 25 ms apart (8 items in 0.2 s). Brick, tile and post cadence **not resolvable** at 600 px / 20 fps | Clip 1 |
| Overshoot, UI/feedback icons | Swatches 1.3-1.4x diameter (peak 0.1 s after onset, settle 0.1-0.15 s); heart +33% width (peak 50 ms after onset, settled 0.15 s); palette close swell 1.2x; heart exit swell 1.33x then gone in 0.15 s | Clips 1, 2 |
| Overshoot, world geometry | **None measurable**: building silhouette ≤1 px of 90 px; window drag ≤1 px; rotate none; terrain raise #2 none. Terrain raise #1 went 25% past, but its cause is ambiguous (locked cursor) | Clips 1, 3, 4 |
| Follow smoothing | Dragged objects decelerate smoothly to rest: window ease-out over about 6 frames; terrain residual ratio about 0.75 per frame (τ ≈ 0.17 s); stair residual settle 0.15 s | Clips 3, 4, 5 |
| UI panel open/close | 3 frames (0.15 s) each | Clip 5 |
| Camera | Locked off in all clips; no shake or nudge on placement (≤0.05 px resolution) | All |

## 5. Comparison with the trailers

`features/video-builder.md` did not exist at the time of writing, so there is no full comparison.
One data point: the other workflow's close-up sheet
`features/frames/featured/close/f1_arch_370-393_s1.jpg` (featured trailer, 60 fps, per its frame
labels) shows the same "path brush into a wall makes an arch" behaviour. The opening appears and
reaches full size over about 4 trailer frames (6300→6366 ms, about 67 ms), with the same ring cursor
(solid core plus dashed outer ring). That is consistent with clip 4, where the door→arch type switch
is a single 50 ms frame. A 2x speed-up of the extras cannot be ruled out, because both durations fit
inside one 20 fps frame. **Real-time playback is not established.** When the trailer report exists,
re-check: (a) building roof fill-in about 0.3 s, (b) heart or icon pop about 0.15 s, and (c) whether
the trailers show any camera nudge on placement (the extras show none).

## 6. Transferable principles for our builder (owner items 6-11)

All values are starting ranges for tuning, derived from clip time and widened for the unknown time
scale (about 1x-2x). The owner's review is the final judge. These are behaviours, not assets. Our
own visual identity, cursor shapes and UI layout must differ.

### Item 6: placement animations
1. **Commit → visible change within one rendered frame (≤16-50 ms).** Never wait for meshing or
   generation before showing the coarse result. Evidence: every commit and handle drag in clips 1,
   4 and 5.
2. **Two-stage build: coarse shell instantly, procedural detail animated in over 0.3-0.6 s** (roof
   0.3 s, re-tile 0.35-0.45 s, whole building 0.55 s, extension 0.4 s). For a voxel engine this is
   also the **latency budget for regenerating detail**: amortise brick, tile and voxel generation
   and remeshing over about 20-35 frames at 60 fps, and present the progress as the "build"
   animation rather than as pop-in.
3. **Roofs fill from the eaves toward the ridge** (a ring that closes inward and upward over about
   0.15-0.3 s), then ease to final height over about 0.2 s. Use ease-in-out for the whole build
   (slow start, fast middle, soft landing). Walls rising "brick by brick along the stroke" is the
   owner's requirement. These clips only show that the shell appears at once and detail follows,
   because per-brick cadence is not resolvable. Recommended stagger: 15-50 ms per element, so a
   10 m wall finishes in ≤0.6 s.
4. **Overshoot is for small, light or organic things and UI. Structural geometry lands without
   visible overshoot** (≤2% of size). Pop scale 1.2-1.4x peak, reached in 50-100 ms, settled by
   100-200 ms after peak. Apply this to trees, flowers, decorations and fence posts (the owner's
   "elastic overshoot" for trees fits here). Do not use it on walls, roofs or terrain.
5. **Stagger groups of similar items** at about 20-40 ms per item, with each item running its own
   overshoot curve (palette evidence: 8 items over 0.2 s, each 0.2-0.25 s long).

### Item 7: removal
The clips show **no destructive removal**, only dismissals. Transferable: a **brief swell
(1.2-1.35x) and then vanish within 0.1-0.15 s** for small items and UI (palette close, heart exit),
and **dependent decorations disappear when their anchor relationship ends** (the laundry line
vanished when its window pair merged). Debris types, disintegration timing and reverse-playback
undo cannot be derived from these clips (section 7).

### Item 8: input, ghost, snapping, gestures
1. **Ghost = a light outline, not a translucent volume:** dashed white footprint on the ground while
   placing. It turns solid on commit or selection. Attached ghosts show their attachment (starting
   on the host wall) and orientation (ridge line). Keep it thin and neutral so it reads on any
   palette.
2. **Hover previews are live and instant (≤1 frame)**: hovering a material option re-skins the
   target immediately, with no confirm step. The hovered option grows about 1.1-1.2x.
3. **Direct-manipulation handles on the object instead of menus**: a rotate arc at a corner, a height
   arrow at the eave, a length arrow on the end face, a knob at a stair foot. The geometry follows
   the handle in the same frame and settles in ≤0.15 s after the handle stops.
4. **Locked cursor for value drags** (terrain height): the pointer stays put while the drag maps to
   height, and the cursor glyph morphs to show the active axis (2-3 frame morph). This avoids the
   pointer running off the object during large vertical edits.
5. **Context menus appear at the cursor and are small**: a radial palette of 8 options on a radius of
   about 7% of frame width, opening in ≤0.4 s with staggered pops. The picker panel opens and
   closes in about 0.15 s.
6. **Smart combination instead of failure**: placing a window next to another merges or replaces it
   with a larger variant; an extension drawn from a wall attaches to it. Never reject a placement.
7. **Soft follow, not rigid follow, for dragged objects**: ease-out to rest over about 0.1-0.3 s with
   no overshoot. A velocity-dependent look while moving (tilt or smear) is optional. Snapping
   evidence is weak (one possible 3 px length snap-back at release). Use soft, short snaps (≤0.1 s),
   never a visible jump.
8. **Brush tools show a solid core plus a dashed falloff ring**; one cursor language for path and
   flowers.

### Item 9: procedural detail driven by relationships
1. **Path meets wall → door**, within one frame of contact. **Wider or longer path through a
   building → archway, then an arcade with pillars.** The element type is chosen by opening width,
   and the layout is re-planned while the stroke is still extending.
2. **Path crosses a height step → stairs cut into the step, with the step count tracking the height
   live.**
3. **Staircases re-solve live** (straight, curved, plus a landing with railings and support posts)
   so that the foot always stays on the handle.
4. **Decorations attach to pairs and anchors** (a laundry line between two windows, ivy that
   re-wraps new arches, shutters and planters on windows) and are regenerated or removed when the
   anchors change.
5. **Terrain edits regenerate their facade** (rock faces re-form as the ground rises) instead of
   stretching textures. In a voxel world this means regenerating surface voxels procedurally per
   edit.

### Item 10: restrained juice
1. **No camera shake or nudge at all** during building in these clips (≤0.05 px). If the owner's
   "subtle camera nudges" are kept, make them opt-in or ≤0.1% of frame height and only on large
   events (for example collapse), never on ordinary placement.
2. Feedback icons pop with about 33% overshoot and leave with a small swell. Reactions are delayed
   slightly, by about 0.25 s of sustained input (the heart after petting starts).
3. **The living world answers placement**: butterflies rise from freshly painted flowers about
   0.5-1.5 s after painting. Flowers grow in over about 0.25-1.5 s rather than popping.
4. No dust or particle puffs were visible on building placement at this resolution. Keep puffs
   small and short if used.

### Item 11: camera swoop
**Not shown**: every extras clip uses a locked-off camera. The only transferable point is negative:
the builder view itself stays still while building, so a swoop should happen only on explicit
view-mode change, never as a side effect of placement.

## 7. What cannot be determined from these clips

- Whether playback is real time (no physical-speed reference; see section 1). All timings are clip
  time.
- Per-brick, per-tile and per-post cadence (below 600 px / 50 ms resolution); whether walls rise
  brick by brick along a drawn stroke (no wall-drawing stroke appears in the extras; that is in the
  trailers).
- Overshoot below about 1-2 px (about 1-2% of object size); any easing detail inside a single 50 ms
  frame.
- Whether the first terrain raise's 25% excursion is animation or player input (the cursor is
  locked during the drag).
- Snapping rules: the grid or angle increments for rotation, height quantisation (storeys?), the
  length snap (one possible 3 px snap-back).
- Whether the window "merge" is a merge or a replacement; what the horizontal terrain drag does.
- The cause of clip 3's roof change at f7 (no cursor visible).
- Removal and destruction behaviour, undo, debris and reverse playback (none shown).
- Camera swoop and camera behaviour outside the builder close-ups (none shown).
- Audio and sound timing (the clips have no audio).
- How these clips relate to the owner's YouTube link (JYEiXxkCae0): not analysed in this step.

## 8. Commands (run from any directory; S = `docs/research/prototypes/art-video/video-store-clips/scripts`)

- A1 `for i in 1 2 3 4 5; do ffprobe -v error -show_entries stream=codec_name,width,height,r_frame_rate,nb_frames,duration -of compact steamvid/extras/extra$i.mp4; done`
- A2 `ffmpeg -v error -i steamvid/extras/extra$i.mp4 -vsync 0 -start_number 0 features/extras/frames/c$i/f%03d.png`
- A3 `python3 -I $S/diffs.py` → `data/diffs.txt`
- A4 `python3 -I $S/camera.py N > data/camera_cN.txt` (N=1..5); `python3 -I $S/camsum.py` → `data/camsum.txt`
- A5 Sheets: `python3 -I $S/sheets.py 10` (overviews); `python3 -I $S/dense.py CLIP F0 F1 STEP COLS SCALE OUT [crop]`; `python3 -I $S/zoomgrid.py CLIP F x0 y0 x1 y1 SCALE OUT`
- A6 `python3 -I $S/swatch2.py 0 0 14` → `swatch_open.txt`; `python3 -I $S/swatch2b.py 0 0 12 22` → `swatch_open_r22.txt`; `python3 -I $S/swatch2.py 46 36 46` → `swatch_close.txt`; `python3 -I $S/swatch.py 0 47` → `swatch.txt` (rim method, hover); visual diameters from `sheets/c1_f3_grid.png` and `c1_f9_grid.png` (6x, 10 px grid)
- A7 `python3 -I $S/wallcol.py` → `wallcol.txt`
- A8 `python3 -I $S/converge.py 1 78 60 80 [removed]` → `conv_c1_place.txt`;
  `python3 -I $S/bldg.py 56 86 [removed]` → `bldg_place.txt`; roof tile count (inline python,
  `c1_roofhole.txt`: box [removed], red = R-G>25 & R>110);
  `python3 -I $S/whitebox.py 1 72 90 [removed] 190` → `c1_rot_handle.txt`;
  `whitebox.py 1 86 108 [removed] 190` → `c1_height_handle.txt`;
  `converge.py 1 103 90 106 [removed]` → `conv_c1_height.txt`; `converge.py 1 125 113 128 [removed]`
  → `conv_c1_ext.txt`; `whitebox.py 1 124 145 [removed] 200` → `c1_len_handle.txt`;
  `converge.py 1 145 126 145 [removed]` → `conv_c1_len.txt`
- A9 `python3 -I $S/heart.py` → `heart.txt`; stroke period from the hand-centroid maxima in `heart.txt` (inline python)
- A10 `python3 -I $S/converge.py 3 22 3 24 [removed]` → `conv_c3_roof.txt`
- A11 `python3 -I $S/cursor3.py` → `cursor3.txt`; `python3 -I $S/plateau.py 26 104 [removed]` (five
  columns: c1-c5) → `plateau.txt` (`terrain.txt` was a superseded diff-based attempt and is not
  used)
- A12 `python3 -I $S/whitebox.py 4 0 48 [removed] 205` → `c4_ring.txt`;
  `converge.py 4 20 2 22 [removed]` → `conv_c4_door.txt`; `converge.py 4 45 20 46 [removed]` →
  `conv_c4_arcade.txt`
- A13 `python3 -I $S/tmatch.py 4 100 [removed] 82 109 [removed]` → `c4_window_track2.txt` (an
  earlier template including the outline, `c4_window_track.txt`, had NCC 0.4 during the drag and is
  not used)
- A14 `python3 -I $S/whitebox.py 5 0 40 [removed] 225` → `c5_knob.txt`;
  `converge.py 5 30 5 36 [removed]` → `conv_c5_stair.txt`; `python3 -I $S/flowers.py` →
  `flowers.txt`; `python3 -I $S/flowerpatch.py 46 100 [removed] 12` (four patches: p1-p4) →
  `flowerpatch.txt`; `python3 -I $S/panel5.py 80 125` → `panel5.txt`
- A15 `python3 -I $S/sharp.py` → `sharp.txt`

Machine and software: cloud container (4-core Xeon); ffmpeg/ffprobe, Python 3 with numpy and PIL.
Date 2026-12-16. Inputs were downloaded from the Steam CDN by an earlier step (URLs in
`steamvid/extras/urls.txt`).

## 9. Independent check (second agent, 2026-12-16)

Scope: an independent re-measurement of the numbers above that matter most for owner items 6-8
(staggers, durations, overshoot, latency), plus the cut/loop/hold and time-scale claims. I did not
reuse this report's frames, scripts or data. I extracted my own frames with a different path (raw
`rgb24` and luma `gray` planes piped from ffmpeg, not PNG) and wrote my own measurement methods.
Everything is in `features/extras/check/` (scripts `check/scripts/`, outputs `check/data/`, sheets
`check/sheets/`). All Python ran as `python3 -I`. Nothing from the clips leaves the scratchpad.
`features/video-builder.md` still did not exist when I finished, so I could not compare with it.
For the time-scale question I took one direct measurement from the featured trailer (row T below).

**Tolerances used for "agree":** timings ±1 frame (±50 ms clip time); size ratios ±0.1; pixel
positions ±2 px; fractions ±10 percentage points.

### 9.1 Edits, holds, camera and time scale

| # | Claim in this report | My value (own method) | Verdict |
|---|---|---|---|
| E1 | No cuts. Max consecutive MAD 2.2-4.4 against medians 0.55-1.28 | Luma (Y) plane: no cuts. Max 2.18-4.36 against medians 0.53-1.27 (max/median 2.3-6.2x). Every maximum is an in-shot event, for example c1 f63→f64 (the building appears). Frame timestamps are exactly 512/10240 s apart in every clip (constant 20 fps, no dropped or variable-rate frames). C1, C0 | **Agree** |
| E2 | No seamless loop (last vs early MAD 6.7-11.5) | Last frame vs the first 25% of frames, and first frame vs the last 25%: minimum 6.3-11.4 | **Agree** |
| E3 | "Clip 3 f0-f4 are identical (MAD 0.0), a 0.25 s head hold, so the clip is edited/trimmed" | **Not identical.** Each pair f0→f1 .. f3→f4 has 58-106 pixels changing by more than 8 levels (max 34-67). The MAD of 0.03-0.04 rounds to 0.0. Amplified difference maps (`check/sheets/c3_head_diff.png`) show small moving creatures in three places ([removed]). The mid-clip still stretch f24-f29 has the same activity level (66-95 px per pair). No consecutive pair in any clip has max \|dY\| ≤ 2. C1 | **Disagree.** f0-f4 is live gameplay with no player input, not a frame hold. "Edited" cannot be inferred from it (the clips are excerpts, but that is trivial). "No duplicated frames during motion": agree |
| E4 | Camera locked off: ≤0.14 px/frame, drift ≤0.3 px | Robust global-translation Lucas-Kanade on luma. A synthetic 0.25 px shift is recovered as 0.248 px. Max consecutive shift 0.04 px; max shift vs f0 0.10 px in any clip. C2 | **Agree** |
| T | "Real-time playback cannot be established", so ranges were widened to 1x-2x | The featured trailer (60 fps) shows the same radial palette animation at n1474-n1600 (I found the location in the trailer workflow's `swatch_size.py` docstring, then extracted and measured it myself). Trailer, visual onsets n1477, 1479, 1481, 1482, 1483-84, 1484-85: **about 27 ms per item**. Colour-mask equivalent diameter: blue onset n1479, peak n1484-85 (83-100 ms), settled n1490-91 (**183-200 ms**); red onset n1479, peak n1487 (133 ms), settled n1492 (**217 ms**). Close: swell n1588-n1591 (red 1.34x), gone n1596 (**133 ms**). Clip 1: 25-29 ms per item; onset to settled 150-250 ms (mostly 200 ms); close 100-150 ms. Clip time / trailer time is **0.7-1.4**. C16 | **Upgrade for clip 1.** If the trailer is real time and the animation curve is the same, clip 1 plays at about 1x and a 2x speed-up is excluded. Caveat: the trailer palette has 6 swatches and the clip has 8, so it is a different build or palette, and "same curve" is an assumption. Clips 2-5 were not tested. Their UI timings (heart pop and picker panel, each 150 ms) are consistent with 1x but do not prove it |

### 9.2 Re-measured interactions (clip time; 1 frame = 50 ms)

| # | Event (clip, frames) | This report | My value (own method) | Verdict and reason |
|---|---|---|---|---|
| M1 | Palette open stagger (c1 f1-f5) | 8 swatches start f1..f5, about 25 ms apart | Onsets from pixels changed by more than 40 from f0 within 6 px of each settled centre: sw1 f1, sw2 f2, sw3 f2, sw4 f3, sw5 f3, sw6 f4, sw7 f4, sw8 f5. That is 7 intervals in 4 frames = **29 ms** (quantisation range 21-36 ms). C3 | **Agree.** The report omits sw3 from its onset list and puts sw7 at f5, where I measure f4 (25 px changed). This does not change the cadence |
| M2 | Palette open overshoot and settle (c1 f1-f9) | Peak rim diameter 1.3-1.4x settled; peak 2 frames after onset; settled 2-3 frames later; open by f9 | Exhaustive circle search for the outer edge of the white rim (0.25 px radius steps). Settled radius 7.0 px (sw1 6.5). Peak 9.0-9.75 px = **1.36-1.39x** (sw1 f3, sw2 f3, sw3 f4, sw4 f4, sw5 f5, sw7 f6, sw8 f6). Peak **1-2 frames** after onset; within 0.25 px of settled 2-3 frames after peak; all settled by f9. sw6 not measurable (low rim contrast). C3 | **Agree** |
| M3 | Hover material preview (c1 f19-f41) | Wall re-skins within 1 frame; next-frame change ≤1.1; no cross-fade | Median RGB of 3 wall patches. Switches at f20, f24, f28, f32, f34 and f38. Each switch completes ≥80% of its colour change in one frame (f24, f32 and f38: 100%). In 2 of 6 a 15-20% residual follows over the next 1-2 frames (patch 2: 14.4, then 4.6 at f22; 22.5, then 2.7 and 3.1 at f35-f36). C4 | **Agree** on ≤1 frame and no cross-fade. "≤1.1 on the next frame" is slightly too strong: a small secondary detail change can follow within 2 frames |
| M4 | Hovered swatch growth | 1.1-1.2x, starting the same frame | Radius 6.75-7.0 → 8.25-8.5 px = **1.18-1.26x**. Growth starts in the same frame as the wall switch in all 6 cases and reaches full size in 1-2 frames. C4 | **Agree** |
| M5 | Palette close (c1 f42-f44) | About 1.2x swell at f42, gone by f44 (≤0.1 s) | f42 radii 8.25-9.0 vs 6.5-7.25 at f41 = **1.21-1.27x** (the already-hovered sw7 grows 1.03x). f43 is back to 1.0-1.07x and fading. f44 is empty. C5 | **Agree** |
| M6 | Building commit latency (c1 f63/f64) | Shell 1 frame after the last ghost frame | Silhouette top against the empty background (f60). f63 shows only the dashed outline; f64 shows the shell (its top edge appears). C6 | **Agree** |
| M7 | Building overshoot (c1 f64-f79) | Top rises 14 px, monotonic, ≤1 px | Median top row over the sampled columns (`c1_place_top.txt`, whose median column is relative to f61 and reads -36 at f64), relative to f64 (negative = up): 0, +7, +7, +6, -8, -11, -12, -13, **-14** (f72), then -14 through f79. **No overshoot (0 px).** Roof height eases out: residual 6, 3, 2, 1, 0 px over f68-f72. C6 | **Agree** |
| M8 | Building total duration and easing (c1) | Within 1.0 MAD of final at f75: **0.55 s**; ease-in-out | I reproduce 0.51 at f75 in the report's box ([removed]). But the difference maps (`check/sheets/c1_place_tail_diff.png`) show that **all f73-f75 change is UI**: the selection outline is erased at f73, and the rotate handle pops in and animates over f73-f75. Measured without the UI (roof box [removed]), luma MAD to f78 is ≤1.0 at **f73** (0.61), with 99.3% of pixels within 12 levels at f72. The wall surface inside the outline reaches 1.06 at f73. The building is done **8-9 frames (0.40-0.45 s) after the first change**. In the roof box, per-frame decrements of MAD to the final frame are 2.6 (f64, shell), then 0.6, -0.2, 1.1, 2.5, 0.9, 2.4, 3.5, 3.6, 0.8, then the noise floor: they grow toward the end. C6 | **Disagree** (2 frames, beyond tolerance). 0.55 s includes UI. "Ease-in-out" comes from the UI tail. The tile fill accelerates to an abrupt finish, while the roof height eases out |
| M9 | Height-handle re-tile (c1 f96-f103) | 7-8 frames = 0.35-0.4 s | Far roof corner (box [removed]): large steps f94-f102, 97.7% within tolerance at f102, 99.6% at f103. That is **0.3-0.4 s** after the jump ends at f95. C7 | **Agree** |
| M10 | Extension commit (c1 f116-f124) | Complete within 1.0 MAD in 8 frames (0.4 s) | I reproduce 0.64 to f125 at f124. But the per-frame step is still 0.91 at f124 and 0.64 at f125, against a static floor of 0.11-0.12 (f114-f115). The roof is **still changing when the length handle appears at f126**, so the end is censored (≥0.45 s). Bulk: 90% of pixels within tolerance at f120 (**0.2 s**). The ridge (column c4 of `c1_ext_top.txt`) is final within ±1 px from f120, with no overshoot. C8 | **Partly disagree.** "Complete in 0.4 s" should read: bulk 0.2-0.25 s, tail still running at 0.45 s (end not observable) |
| M11 | Heart pop (c2 f27-f30, f62-f65) | Width 38→56→54→42: +33%, peak 1 frame after onset, settled 3 frames. Exit swell to 56, gone in 3 frames | Largest pink blob: width 40→56→56→42 (f27-f30); area 763→1550→1490→868 (+77% over the settled 876). Exit: f62 54, f63 56, f64 42, f65 gone. **New:** the bottom edge stays on the same row in every frame while the top moves 0 → -16 → -14 → -2 px (`c2_heart_bbox.txt`, relative to f27), so **the pop scales about the heart's bottom tip (its anchor), not its centre**. C9 | **Agree** (plus the pivot finding) |
| M12 | Door at path/wall contact (c4 f7-f19) | First change f7, 50% at about f9.5, ≤2.5 MAD by f14, ≤1.2 by f19: tail to **0.6 s** | Doorway box ([removed]), clear of the ring cursor and the butterfly. First change f7 (step 4.5 vs a floor of 1.1-1.5); 50% at about f8.8; 91-93% at f10 (bulk **0.15 s**). The report's reference frame f22 is contaminated: the ring cursor starts the next stroke at f21-f22 (`check/sheets/c4_door_taildiff.png`). With reference f17, MAD is ≤1.0 from f15-f16, which is the noise floor (steps 0.74-0.99). Tail ends at about **0.4 s**. C10 | **Agree** on latency and bulk. **Disagree** on the 0.6 s tail (a reference-frame artefact) |
| M13 | Window drag follow (c4 f85-f100) | x -38 px in all, steps -8, -4, -4, -5, -4, -4, -2, -3, -2, -1, 0, 0, 0, -1: ease-out, no overshoot; NCC 0.54-0.70 while moving | Own NCC tracker (template from f99, sub-pixel parabola): x moves -30.4 px from f86 to f100 (`c4_win_ncc_t99.txt`). Steps -3.8, -4.5, -5.2, -3.9, -4.5, -2.1, -2.4, -2.0, -0.8, -0.5, -0.2, -0.2, -0.2, -0.1. **Never reverses** (overshoot <0.1 px). NCC 0.81-0.87 while moving, 0.94-1.00 at rest. A dark-mask width of 34→63→54 px shows the leading edge ahead of a lagging trailing edge (stretch) while moving. C11 | **Agree** on the shape: about 4.4 px/frame cruise, then deceleration over about 5 frames, no overshoot. **Caveat:** no cursor is visible during the drag (`check/sheets/c4_win_full.png`), so the ease-out may be the player's hand slowing down. It is not evidence of follow smoothing |
| M14 | Staircase knob drag (c5 f11-f30) | Knob up to 37 px/frame; residual 1.8/1.1/0.9/0.6 over 3-4 frames (about 0.15 s) | Knob centroid peaks at **37.4 px/frame** (f14) and stops at f20. Stair-region step, with a 16 px disk around the knob masked: 1.54, 0.98, 0.76, 0.60 (f21-f24), against a pre-action floor of 0.62-1.41 (f2-f8). Only f21 is above the floor: the residual lasts **≤1 frame (≤50 ms)**. C12 | **Agree** on speed. **Partly disagree** on the settle: 0.15 s is an upper bound; the geometry follows essentially rigidly |
| M15 | Flower picker panel (c5 f83-f86, f119-f122) | Opens in 3 frames, tiles slightly oversized at f86; closes in 3 frames, gone by f122 | Extent from the difference to panel-free frames (f82 / f123). Open: first change f83 (296 px); width 48 (f84), 135 (f85), **143** (f86), 142-143 (f87-f89). Close: height 57 (f119), 53 (f120), 33 (f121), gone f122. C13 | **Agree** on 3 frames each way. **Disagree** on "slightly oversized": there is no overshoot ≥1 px (1%) at f85 or f86 |
| M16 | Clip 3 roof regeneration (f7-f16) | **60%** of the change in 1 frame (f7); fill-in to f16 (about 0.45 s) | Box [removed], ref f22: luma MAD 7.00 → 4.01 at f7 = **43%**; the within-tolerance fraction closes 44%. The MAD rises again at f8-f9 (4.35, 4.74) and is ≤1.0 at f16. This report's own `data/conv_c3_roof.txt` (7.0 → 4.2) also gives 40%. C14 | **Duration agrees. The 60% is wrong: 40-44% happens instantly and about 60% is the animated fill-in**. That strengthens the "shell first, then detail" principle |
| M17 | Terrain raise (c3 f29-f47, f56-f66) | Raise 1: up 40 px, back 8 px (25% of the 32 px net). Raise 2: up 30 px, monotonic, residual ratio about 0.75 per frame | First grass-green row (`c3_grasstop.txt`, relative to f26; negative = up). Column c2: 0 → **-42** (f39-f41, held 3 frames) → **-32** settled at f47: net 32 px, excursion 10 px (**31%**). Column c4: 0 → -29 monotonic, residual ratios 0.70-0.80 per frame (0.5 over the last 2 px, at the pixel quantisation). C15 | **Agree** within the 2 px edge-definition tolerance. Note: the 3-frame hold at the peak before the return does not fit a damped spring, which turns smoothly. Input reversal or a release snap is more likely, but this is still ambiguous |

Not re-measured: rotate handle and length drag (c1 f80-f86, f133-f145), petting stroke period,
flower growth, depth-of-field proxy, window merge.

### 9.3 Verdict

The report is **largely reproducible**. Its frame indices, onsets, latencies and overshoot ratios
for UI elements (M1-M7, M9, M11, M13, M17, E1, E2, E4) came out the same with independent
extraction and different methods. The corrections that matter for owner items 6-8 are:

1. **Time scale (T):** for clip 1, real-time playback is supported (0.7-1.4x) by the identical
   palette animation in the 60 fps trailer. The 1x-2x widening in sections 1 and 6 is not needed for
   clip-1 values (palette, building, height, extension). It remains appropriate for clips 2-5.
2. **Clip 3 "head hold" (E3)** is not a hold. Remove the "edited/trimmed" inference.
3. **Building placement (M8)** takes 0.40-0.45 s, not 0.55 s. Principle 6.3's "use ease-in-out for
   the whole build" is not supported: the soft tail was UI. The data show roof height easing out
   while the tile detail finishes abruptly.
4. **Extension (M10)** and **door (M12)** tails were limited by the reference frame. Extension: bulk
   0.2-0.25 s, end not observable. Door: tail about 0.4 s, not 0.6 s.
5. **Clip 3 roof (M16):** about 40% instant, not 60%.
6. **Handle follow (M14):** the stair follows the knob rigidly (residual ≤50 ms), and the window
   ease-out (M13) cannot be separated from the player's input. Principle 8.7 ("soft follow, not
   rigid follow") therefore lacks direct evidence. Treat soft follow as an optional tuning choice,
   not an observed rule.
7. **Picker panel (M15):** no measurable overshoot; drop "slightly oversized".
8. **Addition (M11):** UI pops scale about their anchor point (the heart's bottom tip stays fixed).
   This is a transferable rule for item 6's pop animations.

The section 6 principles that survive unchanged: commit → change in ≤1 frame; coarse shell first
and detail over about 0.3-0.45 s; no overshoot on structural geometry; UI pops at 1.2-1.4x with a
peak 50-100 ms after onset and settled by about 200 ms; stagger about 25-30 ms per item; dismissal by
a 1.2-1.3x swell, then gone within 0.1-0.15 s; picker open and close in 0.15 s.

### 9.4 Commands (C = `<scratch>/features/extras/check`, S = `$C/scripts`; run from `$C`)

Centres used for clip-1 swatches (`$P`): the eight settled swatch centres, [removed] under ruling
R-F12 (`docs/research/prototypes/art-video/README.md`).

- C0 `for i in 1 2 3 4 5; do ffmpeg -v error -i steamvid/extras/extra$i.mp4 -map 0:v:0 -fps_mode passthrough -f rawvideo -pix_fmt rgb24 $C/frames/c$i.rgb; ffmpeg ... -pix_fmt gray $C/frames/c$i.y; ffprobe -v error -select_streams v:0 -show_entries frame=pts,pkt_duration,pict_type -of csv=p=0 steamvid/extras/extra$i.mp4 > data/pts_c$i.csv; done`; `python3 -I $S/ptscheck.py`
- C1 `python3 -I $S/cuts.py` → `data/cuts_c*.txt`, `data/cuts_summary.txt`; `python3 -I $S/holdloc.py 3 0 8 8`; `python3 -I $S/holdloc.py 3 22 30 8`; `python3 -I $S/diffmap.py 3 0 4 sheets/c3_head_diff.png 6`
- C2 `python3 -I $S/camlk.py` → `data/camlk.txt`
- C3 `python3 -I $S/rimfit.py 1 0 14 $P 5` → `data/c1_open_rimfit.txt`; `python3 -I $S/onset.py 1 0 10 6 $P` → `data/c1_onset.txt`; sheet `sheets/c1_open.png`
- C4 `python3 -I $S/rimfit.py 1 16 41 $P 3` → `data/c1_hover_rimfit.txt`;
  `python3 -I $S/patchcol.py 1 16 46 [removed]` → `data/c1_wallpatch.txt`
- C5 `python3 -I $S/rimfit.py 1 36 46 $P 5` → `data/c1_close_rimfit.txt`; sheet `sheets/c1_close.png`
- C6 `python3 -I $S/topedge.py 1 60 60 80 [removed] 35 [removed]` → `data/c1_place_top.txt` (nine
  columns: c1-c9); `python3 -I $S/conv2.py 1 78 60 80 [removed] 12` → `data/c1_place_conv.txt`;
  `conv2.py 1 78 63 79 [removed] 12` → `data/c1_place_conv_agentregion.txt`;
  `conv2.py 1 78 63 78 [removed] 12` (wall surface);
  `python3 -I $S/diffmap.py 1 71 76 sheets/c1_place_tail_diff.png 4`
- C7 `python3 -I $S/conv2.py 1 104 90 107 [removed] 12` → `data/c1_height_retile.txt`
- C8 `python3 -I $S/conv2.py 1 125 113 126 [removed] 12` → `data/c1_ext_conv_roof.txt`;
  `conv2.py 1 125 113 126 [removed] 12` → `data/c1_ext_conv_all.txt`;
  `python3 -I $S/topedge.py 1 113 113 126 [removed] 35 [removed]` → `data/c1_ext_top.txt` (seven
  columns: c1-c7)
- C9 `python3 -I $S/heart2.py` → `data/c2_heart2.txt`; `python3 -I $S/heartbb.py` → `data/c2_heart_bbox.txt`
- C10 `python3 -I $S/conv2.py 4 22 3 24 [removed] 12` → `data/c4_door_conv.txt`;
  `conv2.py 4 17 5 22 [removed] 12` → `data/c4_door_conv_ref17.txt`;
  `python3 -I $S/diffmap.py 4 13 22 sheets/c4_door_taildiff.png 5`
- C11 `python3 -I $S/ncctrack.py 4 99 [removed] 82 104 -12 50 -10 8` → `data/c4_win_ncc_t99.txt`;
  `python3 -I $S/wintrack.py 4 80 105 [removed] 115` → `data/c4_win_track.txt`; sheet
  `sheets/c4_win_full.png`
- C12 `python3 -I $S/knob.py` → `data/c5_knob_step.txt`
- C13 `python3 -I $S/panel2.py 82 82 92` → `data/c5_panel_in2.txt`; `python3 -I $S/panel2.py 123 113 123` → `data/c5_panel_out2.txt`
- C14 `python3 -I $S/conv2.py 3 22 3 23 [removed] 12` → `data/c3_roof_conv.txt`
- C15 `python3 -I $S/grasstop.py 26 70 [removed]` (five columns: c1-c5) → `data/c3_grasstop.txt`
- C16 `ffmpeg -v error -i steamvid/trailer_featured/trailer_featured.mp4 -an -vf "select='between(n\,1440\,1620)'" -fps_mode passthrough -f rawvideo -pix_fmt rgb24 $C/frames/tr/feat_1440_1620.rgb` (1.1 GB, deleted after use; re-run to reproduce); `python3 -I $S/trswatch.py frames/tr/feat_1440_1620.rgb 1440 1472 1510` → `data/tr_swatch.txt`; `trswatch.py ... 1440 1575 1610` → `data/tr_swatch_close.txt`; sheets `sheets/tr_open.png`, `sheets/tr_close.png` (`trsheet.py`)

Machine: the same cloud container (4-core Xeon), ffmpeg/ffprobe, Python 3 with numpy and PIL. Date
2026-12-16.
