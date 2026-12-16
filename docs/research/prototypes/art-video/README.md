# art-video: the video and sound studies (R-VB, R-VX, R-VS, R-TB, R-TA)

The scripts and small text outputs of ADR 0023's and ADR 0024's studies of third-party videos.
Their notes are in `docs/research/art/`: R-VB `video-builder.md` (the builder in the two Steam
trailers), R-VX `video-store-clips.md` (the five Steam store clips), R-VS `video-audio.md` (the
trailers' sound), R-TB `timelapse-build.md` and R-TA `timelapse-audio.md` (the building and the
sound of the timelapse video). The table in [`../README.md`](../README.md) maps each group below
to the scratch directory it came from. No frame, image, audio or decoded array is committed, so
the scripts that read the videos, their frames or their decoded audio cannot be re-run from the
repository; their inputs are the videos named in the header of each note.

| Group | Files | Contents |
|---|---|---|
| `video-builder/` | 12 | R-VB's scripts |
| `video-store-clips/` | 128 | R-VX's scripts and outputs, and its independent check's (`check-scripts/`, `check-data/`) |
| `video-audio/` | 24 | R-VS's scripts and outputs |
| `timelapse-build/` | 21 | R-TB's scripts and outputs |
| `timelapse-audio/` | 59 | R-TA's scripts and outputs |
| `timelapse-check/` | 49 | the independent checks of R-TB (`v_*` scripts) and R-TA (`a_*` scripts) |

Apart from the changes of ruling R-F12 (below), the files are kept byte for byte as the studies
wrote them, and many scripts still name the scratch paths they ran with.

## Ruling R-F12 for third-party frames

The lead's ruling R-F12 (2026-12-16) was first applied to the owner's reference images
([`../art-refimg/README.md`](../art-refimg/README.md), "Ruling R-F12: aggregates only"). Its
extension to third-party frames was applied here and in [`../art-stats/`](../art-stats/README.md)
after commit `8eeb0e0`. The repository may hold only aggregate or relative numbers derived from
third-party frames (the trailers, the store clips, the store screenshots and the timelapse video),
never data from which any part of a frame's layout, shapes, outlines or silhouettes could be
redrawn.

- **Kept:** timings; frame numbers and durations; counts; rates; ratios; the size of a single
  element; relative displacements; colour statistics and histograms; fitted parameters;
  aggregates per named region or per horizontal row band when they cannot be laid out into a
  shape.
- **Removed:** masks; polygons and outlines; per-row or per-column edge positions (traces); boxes
  or centroids in image coordinates; crop and sample-box coordinates; absolute positions of
  points; per-tile maps laid out in image order; run-length or pixel lists; size profiles that
  together give back an outline.
- **Time series:** a series of one point's absolute positions becomes the differences from its
  first value, with the sign convention stated.
- **Audio:** no waveform samples, no full spectrogram or STFT arrays, and no data dense enough to
  resynthesise a recording. Aggregate features stay.
- **Numbers kept:** every number that a conclusion of the notes, ADR 0023, ADR 0024,
  `docs/ACCEPTANCE.md` or reports 11 and 12 relies on stays, exactly or derivable from the
  committed files; only locations went. Neither ADR, `docs/ACCEPTANCE.md` nor reports 11 and 12
  quote an absolute frame position (checked on 2026-12-16), so no rule or number in them changed;
  ADR 0023's R-VA row only says that its two SHA-256 values are the original files' (review
  finding RV-3).

The original files remain in this branch's pushed history from commit `f734640` (which added
them) on; the lead decided not to rewrite pushed history. The tables below give each changed
file's original size and SHA-256 (the blob at `8eeb0e0`; for the files under `art-video/` and
`art-stats/` it equals the file at `f734640`) and the SHA-256 of the file as committed here.

### Conventions in the trimmed files

- `dcx`, `dcy`: a centroid minus its value in the reference frame that the file names (px; +x
  right, +y down). `dx0`, `dy0`, `dleft0`, `dright0`, `dcent0` and `dknob` are the same for a
  match position, an edge or a knob.
- `w`, `h`: the width and height of a box (px, both ends included).
- Sample columns are renamed `c1`, `c2`, … in the order the original listed them, which is left
  to right except in `data/plateau.txt` and `check-data/c3_grasstop.txt`, and patches `p1`,
  `p2`, … in the order of the command line. `dtop` (and `dbot`) is a top (bottom) row minus its
  first detected value in that column or patch (px; + = down; `none` = not found).
- Each trimmed text file starts with a line `# ruling R-F12: …` that names its columns and
  reference frames, except `data/swatch.txt` and the eight `check-data` files whose header line
  named a region (`*_conv*.txt` and `c1_height_retile.txt`): there only the coordinates read
  `[removed]`.
- In the notes, removed coordinates read `[removed]`; relative values say what they are relative
  to, and a negative number written with "-" means up or left, as the note states.

### What changed

- **Files removed:** none. Every file with frame geometry also held counts, sizes, timings or
  displacements that the notes cite, so each was trimmed instead.
- **Keys removed (1 JSON file here):** `timelapse-build/data/activity.json` (table below). The
  keys removed from `art-stats/stats.json` are listed in
  [`../art-stats/README.md`](../art-stats/README.md).
- **Text outputs trimmed (44):** 21 files in `video-store-clips/data/` and 23 in
  `video-store-clips/check-data/` (table below).
- **Notes redacted (3 here):** `video-builder.md`, `video-store-clips.md` and
  `timelapse-build.md` in `docs/research/art/` (table below); `visual-analysis.md` is listed in
  `../art-stats/README.md`.
- **Scripts (25 here):** coordinates in comments, docstrings and strings read `[removed]`, and the
  hard-coded frame coordinates are loaded from a file outside the repository ("Re-running after
  the ruling").
- **Checked and unchanged:** the other 223 files here, and the notes `timelapse-audio.md`,
  `video-audio.md`, `techniques.md` and `world-reference.md`. They hold timings, counts, rates,
  colour and audio statistics, frame sizes and time windows, but no frame position.

### Kept as aggregates (judgements, reviewed; RV-8 decided by the lead)

- **Relative series per sample column or patch** (`dtop`, `dbot` in `bldg_place.txt`,
  `c1_height_bldg.txt`, `terrain.txt`, `plateau.txt`, `flowerpatch.txt`, `c1_ext_top.txt`,
  `c1_place_top.txt` and `c3_grasstop.txt`): each column is referred to its own first value and
  the column positions are gone, so the columns cannot be placed against each other or in the
  frame. They carry the rise and settle timings that the notes cite.
- **Edge displacements of one box** (`check-data/c2_heart_bbox.txt`: `dleft`, `dright`, `dtop`,
  `dbottom` from f27, with `w` and `h`): the motion of one icon's box, not its place in the frame.
- **Offsets from a template** (`data/c4_window_track*.txt`, "dx, dy from template"): the template
  position itself was removed.
- **`data/sharp.txt`:** the 3 × 3 sharpness grid per clip (a per-tile map in image order) is
  reduced to left/centre and right/centre ratios per row band (minimum, maximum and mean over
  the three bands). These keep the ratios that R-VX's depth-of-field reading cites (0.59–0.69 in
  clips 3 and 4, about 0.9 on average in clip 1).
- **Eye heights in R-TB §5.1 and K5, K6 (ratios only):** in a level frame the horizon is the
  centre row, so a feature's distance to it in pixels, or its size in pixels together with its
  eye-height ratio, fixed one row of the frame (review finding RV-1). The features whose eye
  height was measured in a level frame (two doors, the passage, the bridge deck and the merlon,
  and the check's readings of the same doors and deck) therefore keep only their ratios, as
  ref3's trunk did after finding F1 in [`../art-refimg/README.md`](../art-refimg/README.md);
  the other features keep their sizes in pixels. What remains is the conclusion itself: an eye
  height of about 1.0 DH says that a door top lies near the horizon. `f_0078`'s distances (its
  alley and its door top) stay in pixels: its camera is pitched and its vanishing-point row is
  not committed, so they fix no row.
- **Cone and spire in R-TB §5.1 (angles only; lead decision on review finding RV-8):** the cone's
  apex-to-eave rise and half-span and the spire's two silhouette points, as offsets from its apex,
  gave three-point outlines relative to the apex. As with ref3's trunk (finding F1 in
  [`../art-refimg/README.md`](../art-refimg/README.md)), they are removed; only the angles stay
  (cone 46°, 43° and 52°; spire 78° and 79°).
- **Paths of UI input (kept; lead decision on review findings RV-8 and RV-8a):** relative series
  of things the player drags or that follow the cursor: the cursor in `data/cursor3.txt` and
  `data/terrain.txt`, the brush ring in `data/flowers.txt` and `data/c4_ring.txt`, the stair knob
  in `data/c5_knob.txt` and `check-data/c5_knob_step.txt`, the ghost footprint in
  `data/c1_ghost1.txt`, the hand series in `data/heart.txt`, the handles in
  `data/c1_height_handle.txt`, `data/c1_len_handle.txt` and `data/c1_rot_handle.txt`, the
  extension ghost's dot and then the length handle in `data/c1_ext_outline.txt`, and the window
  the player drags in clip 4 in `data/window4.txt` (the window and its outline),
  `check-data/c4_win_ncc_t84.txt`, `check-data/c4_win_ncc_t99.txt` and
  `check-data/c4_win_track.txt` (x only). Each is relative to its own first value. Over a stroke
  such a path traces the player's gesture, not the layout, shape, outline or silhouette of
  anything in the frame, so the time-series rule keeps it. The dragged window slides along its
  wall, so its path also gives the wall's direction on screen: an angle, as the cone and spire
  keep, which fixes no point of the frame (lead decision on the post-merge verification's finding
  F1).

### Audio outputs (kept; RV-8 decided by the lead)

No committed file holds waveform samples or a spectrogram or STFT array. A scan for dense
numeric data (JSON arrays of 30 or more rows of 8 or more numbers, or of 2,000 or more numbers,
and text files with 30 or more lines of 20 or more fields) found only a per-class summary
(`video-audio/data/featured_classes.txt`). The longest per-event lists are kept as aggregate
features and are listed here: `timelapse-check/data/chirps_list.json` (200,497 bytes;
2,332 chirps, each with time, duration, lowest and highest frequency and rate),
`video-audio/data/featured.json` and `gamescom.json` (209 and 215 onsets, each with level,
spectral, decay and stereo features), `video-audio/data/featured_hf.json` and `gamescom_hf.json`
(711 and 727 rows per 0.1 s, each with two band levels, a flatness and a stereo correlation),
`timelapse-audio/data/repeatmap_A_A1s.json` and `repeatmap_B_H.json` (1,347 and 467 rows of query
time, best-match time and correlation) and `timelapse-check/data/tonal.json` (318 windows of
three tonal statistics). None of them can resynthesise a recording. The lead's decision (review
finding RV-8): all of them are kept, the 0.1 s rows included; two band levels, a flatness and a
stereo correlation per 0.1 s are an envelope, not a signal.

### Re-running after the ruling

- **`$ART_VIDEO_COORDS`:** the 25 scripts in the table below, and `art-stats/stats.py`, read their
  frame coordinates through `_coords("KEY")` from the JSON file that this variable names. The file
  has one object per script, keyed by the script's path under `docs/research/prototypes/` (for
  example `art-video/video-store-clips/scripts/cursor3.py`), that maps each constant to its
  original value. `timelapse-build/scripts/artstats.py` is a byte-identical copy of
  `art-stats/stats.py` and reads the section `art-stats/stats.py`. Without the variable a script
  stops with `ruling R-F12: ART_VIDEO_COORDS is not set; <section> needs <KEY> from it`, and a
  missing key stops it with an error that names the key.
- **Not committed:** the file is never committed. The study's copy is in its scratch directory
  (`art-video-coords.json`); its `commands` section also keeps the notes' original command lines
  whose coordinates now read `[removed]`.
- **Importers:** `activity.py`, `palette_time.py`, `patch_lch.py`, `patches2.py`, `teal.py`,
  `warm_lights.py` and `warm_lights_lo.py` in `timelapse-build/scripts/` import functions from
  `artstats.py` and need no file.
- **Outputs:** a re-run prints or writes positions again (for example `activity.py` writes the
  removed `bbox` per step, and the clip scripts print boxes, centroids and rows), so its outputs
  must not be committed.
- **Equivalence (2026-12-16):** each of the 23 changed scripts that has its inputs in scratch
  (all but `trswatch.py` and `artstats.py`) was run, original and changed, with the same arguments
  on the study's frames and with `$ART_VIDEO_COORDS` set: the outputs are byte-identical.
  `check-scripts/trswatch.py` gave identical output on a synthetic input of the same format.
  `artstats.py` equals `art-stats/stats.py`, whose run is recorded in its README. Without the
  variable each script stops with the error above. Each changed script parses.
- **Cited hashes:** where ADR 0023, the notes or R-OI's reports cite a SHA-256 of a file changed
  here, the cited value is the original's, which the tables give.

### Keys removed under ruling R-F12

Paths are JSON paths: `[]` stands for every array element. The file keeps its formatting.

| File | Original bytes | Original SHA-256 | Committed SHA-256 | Removed |
|---|---|---|---|---|
| `timelapse-build/data/activity.json` | 25,015 | `1462d020a08c72c2963f2f71b026ae1bcb58c7aeeb8aa7b8952179db2da4aaeb` | `70143c618b8b1821505abbc86406e46524c15d5c81439cae168a749ce84f855a` | `$.steps[].bbox` (the changed region's box per 1 s step, on the 160 × 90 analysis frame; 304 steps) |

### Text outputs trimmed under ruling R-F12

| File | Original bytes | Original SHA-256 | Committed SHA-256 | Removed |
|---|---|---|---|---|
| `video-store-clips/check-data/c1_close_rimfit.txt` | 2,303 | `9eea9f20a209d5d5f50c88027d53c5acc5100ba749c63023f35edebcedc1e5fa` | `3aa5e0607932cc9e662ba606a06c082d96d62dd84d1bfe6db2425b3142740e39` | fitted swatch centres; kept as dcx, dcy, with radius and score |
| `video-store-clips/check-data/c1_ext_conv_all.txt` | 714 | `022a8c68f9a74d3d71d877ed48fe6e48cca0ffe14332ce8e02a7810a66657b94` | `6aa50b5309434ffcb65bb8f7a8038ef77474e422216fd68cefe854c95f511c42` | the region's coordinates in the header line |
| `video-store-clips/check-data/c1_ext_conv_roof.txt` | 714 | `e0dcbd9dc9134386af17228ad5602af1df62777625e9c6b1c49d3de8c9688629` | `ef785bf3a679df06a163ce27bb40aa25425898e429b2bc59f48698f38cddfeed` | the region's coordinates in the header line |
| `video-store-clips/check-data/c1_ext_top.txt` | 697 | `7999498de11b0053f717e82466953462fd23587df6d14d94a0cad9732a9c875e` | `f8bfddd5f43e6e86f5b8a98002b9ac55bc35bd0df96119dae526ce24a35f48b8` | sample-column positions and absolute top rows; columns renamed c1..cN, each value kept as dtop (and the median as a difference) |
| `video-store-clips/check-data/c1_height_retile.txt` | 904 | `117be0bd7b7a145a7a60c83a39de9a160b262e3e0ec10209ed2327dfc149c7e7` | `3b2776542ad1faeeba624702b09d0ff3f69f60f9b7c7067c39aebbc5a3eaace4` | the region's coordinates in the header line |
| `video-store-clips/check-data/c1_hover_rimfit.txt` | 4,188 | `42f002878abc9253df1c4d149bbf6aa5b8a659f2c20d39ae0fea999b7e44ff7d` | `85038f8ae5e1cb365c34e012cff0db8438fa5b2a576bc2fe83570ddf7a717450` | fitted swatch centres; kept as dcx, dcy, with radius and score |
| `video-store-clips/check-data/c1_open_rimfit.txt` | 3,088 | `358a1f7234025ba9156a8fb9837ef449d1d70de8e1e04664fbecebec17a56add` | `0f820cfc091a89205be26b72c318bc30bf32adb44507fc59764fb4b0f3d69c29` | fitted swatch centres; kept as dcx, dcy, with radius and score |
| `video-store-clips/check-data/c1_place_conv.txt` | 1,049 | `bb8c498e8214f5f809a417344e44c92675382f06cc62ec87f471fcc65dd5293c` | `5953bc55dada5a1c52970a0f549a733ed33bf5b0f36206cbe749220faec8f779` | the region's coordinates in the header line |
| `video-store-clips/check-data/c1_place_conv_agentregion.txt` | 857 | `9328992cf4430bda0ce109ae25d938d54b6e6bd5e286a9d0341759170764e35d` | `fb84b2002641fc51914bd4e89ab5ef48c1762c506901889982e694b242cf2ab4` | the region's coordinates in the header line |
| `video-store-clips/check-data/c1_place_top.txt` | 1,238 | `f99d129dbc7fcf32ab9ee7fa3dea34916351d3d35ea8bb9129dbeee3bfb3b48f` | `149f2a07086e38fd205a0c3efdbf77cfc7a2cedb3f4f544bfa1ede2835c2061a` | sample-column positions and absolute top rows; columns renamed c1..cN, each value kept as dtop (and the median as a difference) |
| `video-store-clips/check-data/c2_heart2.txt` | 1,926 | `e36d24d3b0b13a7595ae4fd42cabed18493064049a0c65710436a5bc8094ac0a` | `6a9d15fbce5d5f061f3585d3a556262d9c706c1b0728b6e2dd26b1e18aff1c3d` | blob centroids; kept as dcx, dcy (w, h kept) |
| `video-store-clips/check-data/c2_heart_bbox.txt` | 441 | `a9a1b2340e9466e02f71713a5efcad7931df4df6234c1db47d3436e54b52e64b` | `f7090f7e5d7ddb09e2564b38ba8a7d9b86fc5ff2253fe8e07d3bdec44b1d7cfb` | box edges; kept as w, h and each edge's difference from f27 |
| `video-store-clips/check-data/c3_grasstop.txt` | 1,611 | `006c20b5f51d07d0109d82bc23e8b66c09a764135f6e86a2150b49f55f7ac05c` | `8cb750c1148f8ee2f672aeeaac7ab2789bfa2f0881727f11449c0b2f7968dd7f` | sample-column positions and absolute top rows; columns renamed c1..cN, each value kept as dtop (first grass-green row) |
| `video-store-clips/check-data/c3_roof_conv.txt` | 1,047 | `0eb40525e56558be792b11d9cda5a068b968627e244329b1d996978137dd8688` | `204a86fccc24044b3a089eb4a9ec57391fd5414b24b5ad4f89a0d84ec3159f9e` | the region's coordinates in the header line |
| `video-store-clips/check-data/c4_door_conv.txt` | 1,097 | `66e915e8bb39ac8754a4340265d61b1f75b0fbdd5b08dbac1f5ecf5bfd7e7239` | `d8975b3cccde04b30f3cc685a34a5c4740f34e2a6eaffd233d6bb6cd9b3f7452` | the region's coordinates in the header line |
| `video-store-clips/check-data/c4_door_conv_ref17.txt` | 905 | `ad5337c6d21e6681024f1d40582ac4a52c4ce9efb1c19c22819c128543bf1297` | `2a7d0f260ed3d30b7a425496cc6c91caf6f1ddfa2c2bec314998f09d4e513838` | the region's coordinates in the header line |
| `video-store-clips/check-data/c4_win_ncc_t84.txt` | 911 | `fa92c685b815ec57b6cc820c93fb865827bfbd534e02a0a0a78d18bfd22af722` | `29ab762865be70fb9d26f41a746a9d10574933405f52715debc2a2adfddc66e6` | match positions; kept as dx0, dy0 (steps kept) |
| `video-store-clips/check-data/c4_win_ncc_t99.txt` | 911 | `31dd8ce8b493fb388747c3b9291a306916643a88f559e8ec5ed816cb3c86bfeb` | `3d27796c6890bb9809ae55ab0d62ab3ec1ba170b99d489cf79bd9190cd80b2be` | match positions; kept as dx0, dy0 (steps kept) |
| `video-store-clips/check-data/c4_win_track.txt` | 2,443 | `26dc607ec182d68fad0b0729f401ca9f4807085f8f4f57fba074cee4cce16ed0` | `9dda61a37babb3fefc9e0a36aea49eb76fefe350a0c978b2368636a367b8f3db` | edge and centroid positions; kept as dleft0, dright0, dcent0 (width and steps kept) |
| `video-store-clips/check-data/c5_knob_step.txt` | 2,537 | `9de15e63fa3e6d6ac45ee5740d8b503a90a166102788f5ea535896b68bb9b599` | `03fe92387dbb2df380925982bb5873a65fc71069b4a5e80d61abb55ee90c73a9` | knob centroids; kept as dknob |
| `video-store-clips/check-data/c5_panel.txt` | 1,202 | `98b8abf12ba12a34dc3d52d480470c1dc5fcbeb57a4e296f164a42a558579bbe` | `b79948aebdab889ba837da0b57111b50cccf0ecf4e94d84be39d97358284699c` | extent positions (x=, y=); width and height kept |
| `video-store-clips/check-data/c5_panel_in2.txt` | 590 | `e313ba04be1a41145545286c50b29556daa1fe6650e3a18118f0376223f88a3d` | `be568662bb6f819143799297cd1b745bd97d2c34f1e017905242ed3873533680` | extent positions (x=, y=); w, h kept |
| `video-store-clips/check-data/c5_panel_out2.txt` | 590 | `cc914bd9a31ecf28fa70dca65962ba056695ca92ec307a681fcfee65ac3ceeef` | `beeb868ebf4e6b35a572e5aa319d1408d72d42fbf6c8064e99fdc0725841e5a4` | extent positions (x=, y=); w, h kept |
| `video-store-clips/data/bldg_place.txt` | 1,509 | `3f8715b743d400f0e77f8fe0612963ed2ce27bf75e33ab942d5d4840318b9f63` | `b88bc2ed57576e24cd3ba887261f5b71f187813023b21649c931fe26fb8de58d` | sample-column positions and absolute top rows; columns renamed c1..cN, each value kept as dtop |
| `video-store-clips/data/c1_ext_outline.txt` | 720 | `f613615b415e3deba91e582aa91deb9f3f1da821630b5095487028d43905b0b5` | `58b90604727a95399634fccf777cb21a5daf707944901d5acc12fa5a71627864` | box positions; each box is kept as its size (w, h) and its centroid as dcx, dcy |
| `video-store-clips/data/c1_ghost1.txt` | 900 | `ffb89425e422d79cf78e94006e5b1c4d206dc560512b85ed98bcf988f6e9ee7b` | `59a9fc38d717f6ab588ec3ff4c1f3d36a794cf9bad3e50082110da3290fcac48` | box positions; each box is kept as its size (w, h) and its centroid as dcx, dcy |
| `video-store-clips/data/c1_height_bldg.txt` | 1,124 | `655f81dcb1461274f4b9b00defa9d4b8d0d30c702bb4fac55a5b15673e6ac55c` | `ddd25e835b023f6b60885bdfc6231a1d054cd0781fcdf7d342a54f409d5f277d` | sample-column positions and absolute top rows; columns renamed c1..cN, each value kept as dtop |
| `video-store-clips/data/c1_height_handle.txt` | 984 | `9631a527bbf92c35c35859bf96c614cbaaff79e27a5452541679acc7a561d823` | `5777e1beb8b94c187c530ee250f4af97999c89f99828a3187b0b635412703e2a` | box positions; each box is kept as its size (w, h) and its centroid as dcx, dcy |
| `video-store-clips/data/c1_len_handle.txt` | 984 | `3258812a1291269be79a278d5f1beca7b40731c7429734b5573dd4ba99d8e3ce` | `368acd130f4abdd7bda54165a3bc8a50f51595383846ce5b2f929ac398b3d960` | box positions; each box is kept as its size (w, h) and its centroid as dcx, dcy |
| `video-store-clips/data/c1_rot_handle.txt` | 876 | `ae088440b0e91724bf23c20c675bf63a78238648d1e50386c3a87c49149539f7` | `c2a7bbe598408147b6a86f1234ee05be18d50fa11bcfb2492858edb08b10f244` | box positions; each box is kept as its size (w, h) and its centroid as dcx, dcy |
| `video-store-clips/data/c4_ring.txt` | 2,280 | `e5fb199d6668f4584663867c194a7468479972ff58a5760e077fe95063b4cdaf` | `12c89e5bd82da08d309ad3fcf81cf6854c7fd29310585e436afc0387bd0b7f34` | box positions; each box is kept as its size (w, h) and its centroid as dcx, dcy |
| `video-store-clips/data/c4_window_track.txt` | 1,701 | `afb3bbbb63976c9ec0c98d3597edbf96799770ec61f7a16b9db321d0f5d20963` | `aa8ad33ecf7b0a7191d0276785abeb39b02a9e824ede17ddbe79c8829c48eaa6` | match positions (x=, y=); the offsets from the template are kept |
| `video-store-clips/data/c4_window_track2.txt` | 1,577 | `951846f5d1d24b3803aaac6f1b819c93e65a97875a88ea5ca18bb4f9881cbb34` | `67288f930b6f3abef15fd890b97acc03248c497f4fa1b60fa5ff7b97dcca6dcd` | match positions (x=, y=); the offsets from the template are kept |
| `video-store-clips/data/c5_knob.txt` | 1,968 | `7bd6f4336b8a8260ebb3f997dabdf268f2aa111b6aeedbdeb21643b04c971442` | `87fa1300d92058b1abaf508b3764e2648fdcd48709ee66419daff4690b676aee` | box positions; each box is kept as its size (w, h) and its centroid as dcx, dcy |
| `video-store-clips/data/cursor3.txt` | 3,507 | `304250eac38887744bfee7fa0e990d40594c4bea37c20a19c8d05b756c2fb0f7` | `912d7468e2d64caf4d7da6d243542ef2afd07aca49ea5a3ff6937f4baaed04cb` | cursor box and centroid positions; kept as w, h and dcx, dcy |
| `video-store-clips/data/flowerpatch.txt` | 2,996 | `3d9a995988c70b296097eb998a05d99ffcaa83171e00d3fdf629dbf7cd8f0c17` | `c082c98a44bc9cb1f5ca8ba5262885d8e37be0a02caa2b005f1d4a6e3e825160` | patch centres and absolute top rows; patches renamed p1..p4, each value kept as dtop |
| `video-store-clips/data/flowers.txt` | 11,440 | `7a0a2e873d1c50a15ab4bc9adfe0b843841c83fe052b2ce37f8734348ff3913b` | `52b184bb7ddff993e51566314d5a5a20526f3f59753ea02073ecf03fb0671482` | brush-ring centroid positions (cx, cy); kept as ring dcx, dcy (the panel count is kept) |
| `video-store-clips/data/heart.txt` | 6,592 | `0dc6aa447a6eba4df0d9bcd4b29d311a7fb5f9387b661a4ff70a6f0c95296926` | `412b08a5dbb6e4237d5d53f8f304d30a56e90b64645e3cd587ae9d9379509e13` | heart box and centroid positions and the hand segment's positions; kept as w, h and dcx, dcy of each |
| `video-store-clips/data/panel5.txt` | 1,466 | `0b6d5c1d9963b95f9a60226a1541ace29ec236c620196373f067e23ed6200129` | `e20055259512294924fee5e9951d5dd8486afacc14099377fd1e3ed9ab68d477` | panel box positions; kept as w, h |
| `video-store-clips/data/plateau.txt` | 5,606 | `8683cd23feba4ec5455d079f2c37052bd4fc08892c30964fedabfc845f1abe39` | `f38ecd65c43f9f9ea80a4def1cc9b6456ddd2e289bb3ee258d3ddc4a06be0c20` | sample-column positions and absolute band rows; kept as (dtop, dbot) per column c1..c5 |
| `video-store-clips/data/sharp.txt` | 540 | `76dd49630f97885fe5b29aa8f6f09a7f9bf636168496abe43e5c86b894dd9de4` | `9dcb3b7c271d901afd588b2f6d93d92e3deb817c28154782bec2015acc17ab72` | the 3 x 3 tile grid of mean absolute Laplacian per clip (in image order); kept as left/centre and right/centre ratios (min, max, mean over three row bands) |
| `video-store-clips/data/swatch.txt` | 2,350 | `e03ba458f71cb1aab932fe9571cc5dca1e92848a7efe60b09b0fabb583c48f7c` | `61aa11c2b58f13985f6909ff85fe6322ba74a52cc62dfd563d4348fbac96951d` | the palette arc's centre (radius and per-swatch distances kept) |
| `video-store-clips/data/terrain.txt` | 6,167 | `49c5d1ce2223983fedf08e19032a728186fb9a7d8818d0cb07405338ae7187c1` | `975392ebd9c213575608e8e13c9c73e6416d6844a29dbeb10de7da7d29aacfa7` | cursor centroids and extents, sample-column positions and absolute top rows; kept as dcx, dcy, w, h and dtop per column c1..c5 |
| `video-store-clips/data/window4.txt` | 6,014 | `9501de1a5b3729f8ec437fa7281ca3f49ad3cd37c1b15b354570fe08e94bd797` | `81ec7a7451126ea182bef9edfa623f6e97e194f3a018ce6a5cbf6e2246d97d71` | outline and window box and centroid positions; kept as w, h and dcx, dcy of each |

### Notes redacted under ruling R-F12

| File (under `docs/research/`) | Original bytes | Original SHA-256 | Committed SHA-256 | What was removed |
|---|---|---|---|---|
| `art/timelapse-build.md` | 56,624 | `e4870f4b91854218dcd1722529775228551dd016f52ab10962c0d6f2704c0b7f` | `93d4efd1c09c111151d61f74225a7d70ab06d94146cfa620d516e33515ca24e3` | R-TB: in §5.1 the horizon row, the door, sill, waterline, eave and ridge rows and the door's columns; the features whose eye height was measured in a level frame (two doors, the passage, the bridge deck and the merlon) now give ratios only, the others sizes; the cone's and the spire's points and sizes (angles only, RV-8); in §10 (C10, C11) command-line boxes and crops read `[removed]`; in §11.1 K5's box reads `[removed]`, and K5's and K6's readings of the same doors and deck are ratios only |
| `art/video-builder.md` | 46,154 | `41b79185d35dbf8d2895be528945e0e920fd0595dccdcc862084f63380fbf6c2` | `acbfc7e34026d15de9f2cae8aa0947e122b91c906e1e8d67662f884f7e8dbe60` | R-VB: one crop in "Scripts" reads `[removed]`; the pen tip's path (§3.1), the roof's row bands (§3.5), the tree's canopy edges (§3.11), the castle roof top and handle (§3.21) and the falling tile cloud (§3.24), now displacements from a stated reference |
| `art/video-store-clips.md` | 50,090 | `7767bd61099e930f0d1d23951ae88893b4d644e58f44c953ddac864a607172c8` | `7b2a3578430cf563f4461e2e0f548af5f1f4e32b9410850dee9b5e9db5e144af` | R-VX: in the clip tables, building tops, handle, hand, cursor, plateau, ring, window and patch positions, now displacements from their first value; in §8 and §9.4 command-line boxes, crops, rows and the `$P` centres read `[removed]`; in §9.1 and §9.2 the same positions, made relative |

### Scripts changed under ruling R-F12

The committed scripts differ from the originals only by `[removed]` in comments, docstrings and
strings, by the `_coords` helper and its calls, and by the expressions rewritten to use the loaded
values; `artstats.py` changed as `art-stats/stats.py` did (see its README).

| Script | Original bytes | Original SHA-256 | Committed SHA-256 | Moved to `$ART_VIDEO_COORDS` |
|---|---|---|---|---|
| `timelapse-build/scripts/artstats.py` | 23,926 | `c0b5f6a5c98259c29e8af93f98d22cee43c7bfb2dfcaf1e1619bd7d00e3d32fe` | `8cc9127727a4fe8f5a9379f92e2cbd7af7a9d89e256b76eb1f6afedcd94838a8` | `TOOLBAR_BUILD`, `ROTATE_ARROWS`, `TOPRIGHT_ICONS`, `SHOT_MASKS`, `THUMB_X`, `THUMB_Y`, `PATCHES`, `SHADOW_EDGES` (it reads the section `art-stats/stats.py`) |
| `video-builder/scripts/roof_cascade.py` | 2,277 | `ed170ed3f2344efbbdb138906e03bc899660b06e33205c5c33d2b118488c373a` | `ee93436349ccbea5825b4c62391b09c68dea42e3dc05af42d5749153f41f0bc5` | `CROP`, `WALL_BOX` |
| `video-builder/scripts/swatch_size.py` | 1,370 | `2d6f8a687f6b295d602a32379c4e1ea95067ef9f8c36c3582f7ff85c288953f1` | `95fbfad9bf8eb78e82262b5d8b6a6d65355c5c479f6ee518c1c5a50fb173cb4e` | `CROP` |
| `video-builder/scripts/terrain_raise.py` | 1,604 | `015a64773437dad0b289073f4fe5a8c2c998e9db15d70a1a30013106d8daca74` | `349574e4e9c105786e49ee9a1477f72d67e92439deef4227e5f1e7df7d0bb43f` | `HANDLE_BOX`, `ROOF_BOX` |
| `video-builder/scripts/track_height_drag.py` | 1,890 | `46a1ef49a2d106363bdff5cd8e07c6791aae64a8086b25bdcad9680d4d3027f5` | `131d4ae9b864a21d8012cae1ceda6f8e78dcb334a6a96b307e762c21433d5ac0` | `CROP` |
| `video-builder/scripts/track_wall_draw.py` | 2,064 | `29423c8b304184878afae0d2f336d548a9fc0a02449d3263ee503f669b2e8f69` | `211c1c5642ffd7d4caba16516da311105029d0f8c29d9009b407afab188e7321` | `CROP`, `BAND_ROWS` |
| `video-builder/scripts/tree_edges.py` | 2,211 | `4b0f57008862645da4fca492308d13b546b6d5a5ae0d90910be134c8764b3be3` | `0bc738d8dbeb86051b6186a4cfa697a1cfe2055d2a9735381563c86165611d86` | `CROP`, `BANDS` |
| `video-store-clips/check-scripts/grasstop.py` | 715 | `17bd7c5165a7170de2cbc6c125f71067557c984a8b44cf0f69eec0a0f3553ef1` | `861ce1dc41873c60429bb9c0b30e3568a439057c71122031872fb4df3af47983` | `ROWS` |
| `video-store-clips/check-scripts/heart2.py` | 1,319 | `73b14193525ed14d6ade10ba2b16b9a2c80f43c0a2243043700c2cf4715a4b24` | `7086c41a1dd16766e24fc96e4e58d7142676d81c7441aec033357140f46ef300` | `BOX` |
| `video-store-clips/check-scripts/heartbb.py` | 416 | `8820d2e7766532cad96f0334e59bcc0409d3cc2d0283b71de3b1e5839bf555b3` | `9652f0b52d80cc7baeea66184c1a7cb22d23cf352bc176aa52cf0e39b1f2f12d` | `BOX` |
| `video-store-clips/check-scripts/knob.py` | 1,157 | `ed7dd102d2f0971b81cd92b4a75dd37b4e45ce1938e0b481b1b9bf2194edf9fb` | `0c81a31cc34de430713e31b9dbb0a4ec68511e8bb5b00012c5df2d666fc6ef18` | `STAIR_BOX`, `KNOB_BOX` |
| `video-store-clips/check-scripts/panel.py` | 758 | `d2d6f7cee3566d94c8739b9412f47d65629da2b5282cc1780f621ee771a583c1` | `0d4eae692b963954a4c7dd60e54c61617a8d5792ba76c769030147da58db93fe` | `BOX` |
| `video-store-clips/check-scripts/panel2.py` | 802 | `68179e45a10663963b715e7481c5cbf754b86549446106b212620aef4fe7c819` | `83a1e3a31fdd9bfb7c0e1ff476ea2c891368af8f6bb3d9b60d78a00cd1b7c563` | `BOX` |
| `video-store-clips/check-scripts/trswatch.py` | 907 | `2a4e17cf7723666404aa94a6cb2fb707faefa1092c83dddcee6e732a4d3f3adc` | `8737d34c98887a896fb80d3ec110976411cdaaad26afbb353e2eb6dadc535a0d` | `CROP` |
| `video-store-clips/scripts/cursor3.py` | 681 | `5812395f87053fefaf81c3dfed4d59e13016da1af9281d1b37cade4f13dd2558` | `fb762d5f2d37610bdc6aa2b527d68a74642a27d251ad8b1de24edaa66152208a` | `BOX` |
| `video-store-clips/scripts/flowers.py` | 1,193 | `3a563a29a0af8f3db9c0f4d8f061b26d5320542703a6d45b9609d6ca13833e12` | `418eec1b2a1cb3310ad447bdaa1b43ed5f3e262fa1f5809d8a21e4c38896198b` | `BOX`, `PANEL` (the flower panel's box, which the output never printed) |
| `video-store-clips/scripts/heart.py` | 1,020 | `870937e873d37ea667196c8371b0612051725dc32466169c3edc09678d1830b9` | `ba73229acf40190c6c888967a47dd7d3ed66c75cbe113c47380161a541486c4c` | `HEART_Y1`, `HAND_Y0` |
| `video-store-clips/scripts/panel5.py` | 724 | `69b75fc75bb99b392a8c0d038099e22b031a9d191d95d0e510d3a50c47bf7894` | `840559203a5d7213041cb1c86190f1e7ccf8c1c19e3eb40d7703c26d3170547b` | `BOX` |
| `video-store-clips/scripts/plateau.py` | 1,341 | `c5d639636d922e79aca9830a45b098502ace73b03a98d0f99c0ec31c5ff082fc` | `4b63cb585356457a316f7492c798dbe1df249a75904c38853a50873f17f500b4` | `ROWS` |
| `video-store-clips/scripts/swatch.py` | 1,781 | `3c45be00bbb054eee88b00c12db06672239dea99ee30e3d46c7d3e3175af9b7e` | `3f4a9cadc85e9aa716908c6b5014112908dcce900be49f616953c779ebf9a85e` | `C` |
| `video-store-clips/scripts/swatch2.py` | 1,544 | `dc5561619193dfaf2dc8173bc2b4b02ad3d89a8033e2fef4315fb94318f10b1f` | `a5737437505f5be075875e3a11040cb824b2ca93d0e95b0486a8bf0e787ea366` | `C`, `ARC_CENTRE` |
| `video-store-clips/scripts/swatch2b.py` | 1,640 | `8b587c3aa078e9290525cf7f10c0079a0e6f7e161cdf686b6e082083aaffd09b` | `44926dc78b2aebb2bf3ae3c97809221d4f2c4f8093991bca181ad123dfb64978` | `C`, `ARC_CENTRE` |
| `video-store-clips/scripts/terrain.py` | 1,463 | `263a8b0c08f530b048b3da5de2b54dc9b2e0f5cc95a138da4971c0b441513449` | `17e574cc9821f761fb9602782579328b24baea6f0fb86ce170b967ac5de9c02f` | `ROWS` |
| `video-store-clips/scripts/wallcol.py` | 765 | `73551bee9001b0351a93c7b9a05f310feefd2496bf42d5023b0865ea1c701965` | `256e656cc2b963bf4e0de2446f5609dda1c9db45b2228720519fa1d987c3d779` | `P` |
| `video-store-clips/scripts/window4.py` | 1,016 | `e1c4f279d3dab18322c9c5b2d080dafdfe05107f2bcbb4d0c84e3bef7d949f49` | `24f1bd85ff69c303a6ea0655a4cb4c24d1945f31d72923349f34c13253d3278a` | `BOX` |
