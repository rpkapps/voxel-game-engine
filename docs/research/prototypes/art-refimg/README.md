# art-refimg: the owner-reference-image study (R-OI)

Evidence archive for research note R-OI
([owner-reference-images.md](../../art/owner-reference-images.md), in `docs/research/art/`) and ADR
0023 revision 4. Kept on 2026-12-16 from the scratch directory
`/tmp/claude-0/s/285910156668/scratchpad/refimg/`. A path written `refimg/X` in R-OI, or `X`
relative to that directory in the reports below, is `X` here when this README says it was kept;
every other scratch file stayed in scratch.

**The inputs are not in the repository.** The study measured four images that the owner sent on
2026-12-16 (ref1 to ref4, WebP; their SHA-256 values are in R-OI §1). They are studied for
principles only and are never committed (AGENTS.md §1; ADR 0023), and neither is any decoded copy,
crop, mask, overlay, contact sheet or other image derived from them, nor any data from which a
part of a reference frame's layout, shapes, outlines or silhouettes could be redrawn (ruling R-F12,
below). The scripts that read the images cannot be re-run from the repository; their numeric
outputs are kept so that every number R-OI quotes can be traced to the script and the output that
produced it.

## Contents

| Directory | What it holds | Re-run from the repository |
|---|---|---|
| `colour/` | colour, shading and depth-of-field study: `report.md` (R-OI's **colour**), `scripts/`, numeric outputs (`out/`, `floors*.json`) | no: needs the four images (and see "Ruling R-F12") |
| `form/` | form and element-size study: `report.md` (**form**), `scripts/`, `silhouette.py`, JSON outputs (`leaves/`, `sil/`, `results.json` and the per-measure files) | `silhouette.py` only, on our own renders |
| `proto/` | the voxel fidelity prototype `vxproto-fidelity`: Rust source (`src/`, `Cargo.toml`, `Cargo.lock`), `scripts/`, `report.md` (**proto**) and numeric outputs (`out/`: counts, generators, manifest, renders, memory, silhouette and blur summaries, determinism hashes, `fix/` runs at 540, 1080 and 1440 rows) | yes (below) |
| `check-colour/` | the independent check of the colour study (CC-1 to CC-15): `report.md` (**CC**), `scripts/`, `out/`, its re-run outputs (`rerun/`) | no: needs the four images |
| `check-form/` | the independent check of the form study and the prototype (CF-1 to CF-12): `report.md` (**CF**), `scripts/`, the prototype copies it built (`protocopy/`, `protodump/`) and their run outputs | the prototype copies only, after their `Cargo.toml` paths are edited |
| `synth/` | the synthesis' arithmetic `scripts/derived.py` and its output `derived.txt`, `scripts/blur_low.py` with its summaries (`work/blur_low/`), and the review's `scripts/results_contained.py` ("Left out") | `derived.py` (reads no input) and `blur_low.py` (reads only our renders); `results_contained.py` only in scratch since ruling R-F12 |
| `renders/` | twelve renders of our own generated geometry, each with `<name>.provenance.json`, and `SHA256SUMS` | yes (below) |

Every file except the renders is text (Markdown, Python, shell, Rust, TOML, JSON, text, logs and
`.sha` hash lists). The JSON files about the reference frames hold aggregate numbers only: counts,
shares, means, medians, quantiles, histograms, fit parameters and ratios, per named region, per
element or per horizontal row band. For example, `colour/out/blurmap.json` keeps the edge-blur
widths per row band (a tenth of the frame height) and no tile grid; `form/leaves/*.json` keep 43 to
139 fitted leaf blobs per region with area, length, width, aspect and fit, and no centre or angle;
the records of `colour/out/shading.json`, `penumbra.json` and `flakes.json` keep region statistics
per patch, row or flake (each patch colour is a mean over at least 45 pixels) and no box or
position. No file holds a pixel array or an image of a reference frame, and no region statistic is
a palette entry of ours (AGENTS.md §1).

Apart from the changes of ruling R-F12 (below), the reports, scripts and outputs are kept byte for
byte, so the SHA-256 values that R-OI and the reports cite still hold; for a file that the ruling
changed or removed, the cited value is the original's, which the tables under "Left out" list.
Several scripts hold the absolute scratch paths they ran with (`proto/scripts/blur_ours.py`,
`proto/scripts/sil_ours.py`, `synth/scripts/blur_low.py` and most check scripts); those paths must
be edited to re-run them here. The one file changed on copying is `proto/Cargo.toml` (below).

## Ruling R-F12: aggregates only

The lead's ruling R-F12 (2026-12-16), applied after commit `f2c741f`: the repository may hold only
aggregate numbers derived from the owner's reference frames (counts, shares, medians, quantiles,
histograms over colour, size or blur values, fitted parameters, ratios), never data from which any
part of a reference frame's layout, shapes, outlines or silhouettes could be redrawn. For ref1 to
ref4 and any crop or re-run of them, that covers masks of any kind, polygons and outlines, per-row
or per-column edge positions (traces), per-element boxes or centroids in image coordinates,
per-tile maps laid out in image order, run-length or pixel lists, and hand-picked sample-box
coordinates. It was applied to this directory as follows. The tables under "Left out" list every
file and key, each with its original size and SHA-256: those of the blob at `f2c741f`, which equals
the study's file in scratch.

- **Files removed (7):** the UI masks, the hand-picked sample boxes and edges, the lobe
  circles, ref3's trunk trace and one truncated log of positions.
- **Keys removed (59 JSON files and 3 logs):** boxes, regions, ROIs, polygons, centroids, edge
  positions, segmentation hints and leaf-blob angles; the tile grids of `colour/out/blurmap.json`
  and the 3 × 3 grids of the `dof_agg_*.json` files; the ordered positions and spacings of roof-tile
  courses and joints; ref3's trunk profile and, after review finding F1, the trunk's widths and
  heights in pixels (see "Kept as aggregates" below). Each file keeps its formatting otherwise.
  Coordinates inside strings read `[removed]`, and so do the trunk's widths, heights, taper rates
  and edge slope; the ordered list of the cliff's facet widths in `form/results.json` is reduced to
  its range. In `form/roof_tiles.json` and `form/results.json` the keys of `spacing_by_band`, which
  were named after row positions, are now `ridge`, `mid` and `eave`; `form/scripts/roof_tiles.py`
  takes its band names from the `$R_OI_COORDS` file (below), whose copy uses these names.
- **Text redacted (4 reports, 2 tables and 1 log):** reference-frame regions, positions, row and
  column ranges and command-line coordinates read `[removed]` or "(region removed)"; so do the
  trunk's widths, heights, taper rates and edge slope in `form/report.md` and the check's
  re-measured trunk widths in `check-form/report.md` (finding F1).
- **Scripts (28):** coordinates in comments, docstrings and strings read `[removed]`. The
  hard-coded reference-frame coordinates of 24 scripts (29 constants) were moved out, and so were
  the trunk's sizes in `form/scripts/derive.py` (one more constant, `TRUNK_PX`, after finding F1):
  each such Python script calls `_rf12(key)`, which reads the constant from a JSON file outside the
  repository named by `$R_OI_COORDS` and stops with an error naming the constant when the variable
  is unset; `check-colour/scripts/rerun.sh` does the same for its probe boxes. That file is never
  committed; the study's copy is in its scratch directory (`refimg/r-f12-coords.json`).

No number that R-OI, ADR 0023 or the reports still quote was changed, and each keeps a committed
source (checked on 2026-12-16, and again after findings F1 and F2). R-OI's and ADR 0023's
observation tags on the reference frames name the frame without a region.

**Kept as aggregates (a judgement, open for review):** statistics per horizontal row band, where
the bands are fixed tenths of the frame height (`row_bands` in `colour/out/blurmap.json`, the
`sharpness_by_band` of `colour/out/refstats.json`, `colour/out/topband.json`, and in-focus rows
quoted as band edges, such as ref3's rows 335–559). A band's rows are set by the frame height, not
by what the frame shows, and a profile over ten bands cannot redraw a shape. Sizes measured on
elements (lengths, widths, diameters and heights in pixels), fitted rates and ratios are kept;
their positions are not. One exception follows review finding F1: ref3's trunk, the one trunk
measured (n = 1), keeps only the two ratios that R-OI and ADR 0023 cite (1.38 between the base and
0.36 base widths up; 3.5 between the base and the narrowest visible width, 1.09 base widths up)
and its qualitative reading (a continuous taper, fastest in the lowest quarter; an asymmetric
flare). Its widths and heights in pixels, its taper rate per quarter of its height and the slope
of its flaring edge are removed from the JSON files, the reports and the scripts: for a single
element, widths at stated heights, rates between them and an edge slope are points of its outline,
and together they gave back the five-point width profile that the ruling removed.

### Re-running after the ruling

Every measurement script still needs the four images, and the 24 scripts above also need
`$R_OI_COORDS`. Beyond that:

- Four scripts that read only committed files ran from the repository at `f2c741f` and no longer
  do. `colour/scripts/tables.py` and `colour/scripts/dof_cap.py`, run in `colour/out`, reproduced
  `tables.md` and `dof_cap.json` byte for byte at `f2c741f`; now they stop at the removed `box`
  keys. `form/scripts/report_tables.py` stops at the removed `region` keys.
  `synth/scripts/results_contained.py` needs the removed `masks.json` and `patches.json`, and the
  trimmed files no longer equal the sections of `colour/results.json` ("Left out").
- Removed files that scripts read: `colour/masks.json` (through `colour/scripts/masklib.py`:
  `refstats.py`, `shading.py`, `flakes.py`, `topband.py`, `lp4_luma.py`, `overlay.py`,
  `overlay_crop.py`, `dof.py` and `dof_fast.py`; also `collect.py` and the check's
  `indep_stats.py`, `maskov.py`, `mymask.py` and `rerun.sh`), `colour/patches.json` (`shading.py`,
  `topband.py`, `patch_overlay.py`, `collect.py` and the check's `boxov.py`, `indep_stats.py` and
  `rerun.sh`), `colour/edges.json` (`collect.py`, and the `dof.py edges` and `dof_fast.py check`
  runs of the colour report and `rerun.sh`), and `form/lobes.json` and `form/trunk_r3.json`
  (`form/scripts/derive.py`).
- Removed keys that scripts read: `form/scripts/tile_joints.py` reads the course positions of
  `roof_tiles.json`, `tile_jitter.py` the edge rows of `tile_joints.json`, `derive.py` the `roi`
  of `sil/*.json` and `leaves/*.json`, and the check's `flakechk.py`, `flakeov.py` and
  `flakeov2.py` the flake centres of `colour/out/flakes.json` (at its scratch path). `derive.py`
  also needs the scratch `src/SHA256SUMS`, as it did at `f2c741f`.
- These scripts therefore run only in the study's scratch directory, on its original files. A
  re-run writes the removed keys again, so its outputs must not be committed.
- Outputs that record a script's SHA-256 (for example `script_sha256` in `colour/out/shading.json`)
  record the original script's, which the scripts table under "Left out" gives.

## Re-running the prototype and its renders

`proto/Cargo.toml` is the study's file (SHA-256 `ee2e93e3…`) with its four path dependencies
changed from the scratch snapshot of commit `e02129e` to this repository's `crates/` and its
header comment updated. The library sources of the four crates (`vx-core`, `vx-voxel`,
`vx-raycast`, `vx-image`) are identical at `e02129e` and at `bf65e80`, the parent of the commit
that added this directory (the same git tree ids for each `crates/<name>/src`). The root
`Cargo.toml` excludes `docs/`, so the prototype builds standalone.

**Correction (review finding R-F4):** the header comment of `proto/Cargo.toml` says that the
repository's crates have library sources "unchanged from e02129e". That was true when it was
written, on top of `bf65e80`, but not once commit `ba10b64` was merged: its vx-voxel §5 additions
change `crates/vx-voxel/src` (tree `59407866…` at `321686a`, at `f2c741f` and at this commit; the
other three trees are unchanged). Read the comment as "unchanged from e02129e at bf65e80". The file
is left as it is because each render's provenance JSON pins its SHA-256 (`74d2c8f5…`). Builds
against both crate versions regenerate every render byte for byte (below).

From `docs/research/prototypes/art-refimg/proto`:

```sh
export CARGO_TARGET_DIR=<target> CARGO_BUILD_JOBS=2
nice -n 10 cargo +1.97.0 build --release --offline --locked
B=$CARGO_TARGET_DIR/release/vxproto-fidelity
nice -n 10 $B <out>          # 20 renders and masks; defaults --threads 2 --ss 3
nice -n 10 $B <out1080> --only sil --sil-rows 1080
nice -n 10 $B <out1440> --only sil --sil-rows 1440
python3 -I scripts/crop.py <out1440>/tree_T0_sil_lod0_r1440.png <zoom>/T0_r1440_edge.png \
  1700 560 1840 700 5
# in each of <out>, <out1080> and <zoom>:
sha256sum -c --ignore-missing <repo>/docs/research/prototypes/art-refimg/renders/SHA256SUMS
```

This was done on 2026-12-16 in the cloud container of AGENTS.md §3 (Rust 1.97.0 with the
repository's `.cargo/config.toml`, x86-64-v3; Python 3.13.18, Pillow 13.0.0). Every committed render
is byte-identical to the study's render, and so are all 44 files of the full run (20 renders, 20
masks, `counts.json`, `generators.json`, `manifest.json` and `renders.json`) and all 10 files of
each of the 1080- and 1440-row runs (`cmp` against the study's outputs). The rebuilt binary differs
as a file from the study's (SHA-256 `a41b5c6a…` against `578e33bd…`: build paths and flags); both
are recorded in each provenance JSON. The three runs and the crop together took 7 min 34 s of
wall time under `nice -n 10` (one run on the VM, not a benchmark).

The independent review of revision 4 (2026-12-16) repeated this from the committed source with two
builds: against the four crates at `bf65e80`, and against the crates at `321686a`, where
`crates/vx-voxel/src` already differs (the vx-voxel §5 additions of `ba10b64`; tree `59407866…`).
Both regenerated all 44 files of the full run, all 10 files of each silhouette run and the zoom
byte-identically, so the twelve renders match `renders/SHA256SUMS` either way. If a later change to
these crates alters a render, build against the crates at `bf65e80`, whose `src` tree ids each
provenance JSON records.

`synth/scripts/derived.py` reads no input; `python3 -I scripts/derived.py` from `synth/` reproduces
`synth/derived.txt` byte for byte (checked on 2026-12-16, and again after ruling R-F12).

## Renders

Renders of our own generated geometry only, with placeholder colours; the shading is a geometry
check, so no look judgement can be made from them (R-OI §9). Each `<name>.provenance.json` records
the file's SHA-256 and size, the generator and seed (`0x5eed7ee0` for the trees, derived seeds for
the roof and the wall), the command, the camera (from the run's `renders.json`), the SHA-256 of
every source file, the build (toolchain, flags, both binary hashes, the crates' git tree ids) and
the study path it reproduces. No render reads or contains any part of a reference image.

| File | What it shows (R-OI §9; proto §6) |
|---|---|
| `roof_3m_lod0.png`, `roof_10m_lod0.png` | the tile roof patch at 3 m and 10 m |
| `wall_3m_lod0.png`, `wall_10m_lod0.png` | the plastered wall corner with exposed stones at 3 m and 10 m |
| `tree_T1_eye6_lod0.png` | the leaf-card tree T1 from eye height at 6 m, looking up into the canopy |
| `tree_T1_eye20_lod0.png`, `tree_T1_eye20_lod1.png`, `tree_T1_eye20_lod2.png` | T1 from eye height at 20 m at LOD0 and at the LOD1 and LOD2 fallbacks |
| `tree_T0_sil_lod0_r1080.png`, `tree_T1_sil_lod0_r1080.png`, `tree_T2_sil_lod0_r1080.png` | the three trees against the sky at 1080 rows (3.08 px per voxel): the outline comparison |
| `T0_r1440_edge.png` | a 5× nearest-neighbour zoom of T0's outline at 1440 rows: the 1-voxel staircase |

The study's plan listed more renders (R-OI §9's table). At most twelve are committed: the T0 and
T2 views at 20 m (LOD0) are left out, T1's LOD0 view staying as the baseline for its LOD1 and LOD2
views; the others in R-OI §9's table stay in scratch and the commands above regenerate them. The
twelve PNGs total 3,375,418 bytes. Eleven of them are also byte-identical to PNGs of the
independent check's own re-runs of this prototype in scratch (`check-form/run1`, `run2_t1` and
`silx2`), which confirms the renders; the committed files come from `proto/out`, and no image of
`check-form/` is committed.

## Left out

- **Every image other than the twelve renders:** the four reference images, their decoded PNG
  copies (`form/png/`, `check-form/png/`), crops (`check-form/crops/`), masks, overlays
  (`form/overlays/`, `colour/` and `check-colour/` overlay and view PNGs) and contact sheets, and
  all other PNGs of the study, our own renders and masks included.
- **Files of 200 KiB or more** (the rule `art-video` follows, see `../README.md`):
  `colour/results.json` (333,407 B; SHA-256 `ac8da63c…`, cited in R-OI §1),
  `colour/out/autoedges_f065.json` (910,938 B), `colour/out/autoedges_finfocus.json` (909,946 B),
  `check-colour/rerun/autoedges_f065.json` (910,992 B), `check-colour/rerun/autoedges_finfocus.json`
  (910,000 B) and `check-colour/rerun/tables/results.json` (289,485 B). The colour study's tables
  (`colour/out/tables.md`) and aggregates (`colour/out/dof_agg_*.json`, `colour/out/dof_cap.json`)
  carry the numbers R-OI quotes from them. `colour/results.json` is what `colour/scripts/collect.py`
  assembles from the study's files. `synth/scripts/results_contained.py` (added in the review of
  2026-12-16), run on the scratch file `ac8da63c…`, compares its copied sections and recorded hashes
  with the files they came from: against the study's scratch `colour/` directory, 68 equal and 0
  different; against this directory at `f2c741f`, 66 equal and 0 different, the other two being the
  hashes of the `autoedges_*.json` files left out (both re-run on 2026-12-16 after ruling R-F12). It
  cannot run against this directory since the ruling: `masks.json` and `patches.json` are removed,
  and the trimmed files differ from the sections it copied (their original SHA-256 values are in the
  tables below). `colour/results.json` adds only provenance text with scratch paths, the four
  images' and R-VA `stats.py`'s SHA-256 values (both in R-OI §1) and those of the two
  `colour/out/autoedges_*.json` files left out (`d5dcfff0…`, `1a39c9c3…`). Its SHA-256 in R-OI §1
  identifies the scratch file and cannot be checked from the repository.
- **Duplicates and drafts:** `colour/report_head.md`, `report_mid.md`, `report_tail.md`,
  `report_corr.md` and `report_cmds.md` (each is contained in `colour/report.md`); the pre-check
  copies (`colour/prev/`, `form/pre_check_v1/`, `proto/pre_check_v1/`).
- **Binary voxel dumps** (`check-form/dump/*.u16`), build outputs (`target/`) and Python caches.
- **The synthesis' working files:** `synth/proposal.md` (applied as ADR 0023 revision 4 and the
  alignment of ADR 0024 revision 3), `synth/owner.md` (its questions are ADR 0023 Open items 12),
  `synth/pre_cs/`, `synth/check_proposal.txt` with `synth/scripts/check_proposal.py`, the ADR
  copies in `synth/work/`, and the check of the synthesis (`check-synth/report.md`, CS-1 to CS-13;
  R-OI §10 lists every change it caused).
- **Ruling R-F12's removals** (section "Ruling R-F12"): the four tables below. The reason for each
  entry is that ruling. Every original stays in the study's scratch directory; its size and
  SHA-256 are those of the blob at `f2c741f`.

### Files removed under ruling R-F12

| File | Bytes | SHA-256 | What it held |
|---|---|---|---|
| `check-colour/rerun/penumbra.log` | 3,001 | `0e4abce7410da97587e7c177970c4a38471d1db01ef1b6ae3b4543848e3fc278` | the re-run's printed rows with positions (truncated JSON, so not trimmable) |
| `colour/edges.json` | 3,850 | `b473b2f2af6eb81b4310c73650b86d0f53f64f49f4901a71188677d8575ae9c8` | the hand-picked defocus edges (end points) |
| `colour/edges_floor.json` | 655 | `6472188592bc60876016240f46e314faab24eb1322df90746e4400a0036cd479` | the hand-picked in-focus floor edges (end points) |
| `colour/masks.json` | 3,088 | `21d7f2849b67faa03d57bd2abd9791479955d33407c00209463d5f1368efb102` | the UI masks of the four frames (rectangles and circles) |
| `colour/patches.json` | 16,004 | `c12c90b5ee5b6675e3b323e41623821536d698b3171091393536f362951b9cb1` | the hand-picked sample boxes, tile points, sky columns and rows, and water regions |
| `form/lobes.json` | 747 | `92a2fdcf262875e8d340b7e33e062104df6e4279e1664a57395161d1a5676901` | the lobe circles (centre, radius) and canopy boxes |
| `form/trunk_r3.json` | 2,371 | `6b4eeb4b4833723d1a7e3eb1c2efdf618f56471e8321d9426007fd494fd8ac7b` | ref3's trunk edges and widths, row by row (a trace) |

### Keys removed under ruling R-F12

Paths are JSON paths: `<ref>`, `<set>`, `<id>` and similar stand for every key at that level, `[]`
for every array element, and `<a, b>` for the keys `a` and `b`. The committed SHA-256 is that of the
file as committed here (review finding F2); for `form/results.json` and its copy it includes the
changes of finding F1.

| File | Original bytes | Original SHA-256 | Committed SHA-256 | Removed |
|---|---|---|---|---|
| `check-colour/rerun/dof_agg_f065.json` | 20,131 | `e8dc326cc05a63c4a161df437dca587124958b2ad27d5ea7e44680cc3398728c` | `491bfc884da8b7eb2a2a334b2105ee46267b2d978c20c064671f6c15555e98c7` | `$.images.<ref>.grid3x3`, `$.images.<ref>.named.<region>.box` |
| `check-colour/rerun/dof_agg_f065_step015.json` | 19,208 | `192d678c8c52ab6484b42109feb9ab6681e40e8c06d48cf70d34a4f8b88cca0a` | `ad90d06d1e9f385b0f289ebeb1ea3058b692fcc4d144d426e30768c2178e29b3` | `$.images.<ref>.grid3x3`, `$.images.<ref>.named.<region>.box` |
| `check-colour/rerun/dof_agg_finfocus.json` | 20,094 | `5c943281a6abb5ef299f71cfea221db686a5cdc3874348046f97c5da5533d0c4` | `d861af0afb0ec257570815a0d9dc2be84b1ce34184dcd16d0554233f9b00e0db` | `$.images.<ref>.grid3x3`, `$.images.<ref>.named.<region>.box` |
| `check-colour/rerun/dof_agg_finfocus_step015.json` | 19,177 | `92ed7a4f40d02fac88b15743182caee7dd9f45b5416ed63caf965bd4c9d2fa85` | `b2f26a5048d4d4b6446d4052598b3a380b028ab6a59bbe9e2ff7cbcdd8b5887e` | `$.images.<ref>.grid3x3`, `$.images.<ref>.named.<region>.box` |
| `check-colour/rerun/dof_cap.json` | 8,184 | `e3c28399128a261cfcc303ddc662e892fd65a26560a8b08f08172fa5223f472f` | `c7629e4ce2211d971200378b844a58e2bb9602e44a8843030f9dde822ce33a23` | `$.groups.<group>[].box` |
| `check-colour/rerun/edges_floor0.json` | 9,176 | `6e318f409ffdfdaf6d884b8180ef43c0cf632846d1f4890d9ff9d193758e4688` | `d6ddf29aed5897c342a9d33bce2534a8e8c3d898a7dc458057dd5ed879b35810` | `$.edges.<ref>[].<p0, p1>` |
| `check-colour/rerun/flakes.json` | 6,138 | `d20725ecd9ad54a0d2c1655fc35ce4e8d83508742eae3dd762d4bb93b53a42ec` | `5673c380b5199547eb0fc72377cbde1c6e486061bbd11b4cfe9d3f7054ea1cee` | `$.box`, `$.flakes[].<cx, cy>` |
| `check-colour/rerun/flakes.log` | 311 | `d8d4ff301385dc15259a7cb6e08d53ae5ef1b926482c34c8b5828e529644bd42` | `0096009e0296bfbaa2a983fc88e99d07683b855bdc91a30e1748755e420d06ad` | `$.box` |
| `check-colour/rerun/penumbra.json` | 4,134 | `0c59c29813c7e396401cbd194022422fd13cf7517da7569e2bb0fa842c04cb9d` | `61efce2fe93c90cd8d9e588158ffbe1e0f3fcec797e5203daf4ea8975c7bc3ea` | `$.edge_x_window`, `$.rows[].<y, x_edge>`; coordinates inside 2 strings read `[removed]` |
| `check-colour/rerun/petals.json` | 535 | `e6087379efd078acd526b9d9d80a73a86fb3bf402eb0cbe590baa7fedb93a858` | `7fcec1468577b82e8e5492e3c2bac9d17160487a455df988ade0eefb1f95ad50` | `$.box` |
| `check-colour/rerun/petals.log` | 536 | `cbfe4faa159db1216b7da76073c9d8d64ebaa448f597a5c96428fc67773d5250` | `6241f791bbe7708253c9229c2584b0294f33d910bd58702ca1b36841cfec3303` | `$.box` |
| `check-colour/rerun/shading.json` | 91,258 | `43277845a76a021d3c0b767362df610e9ab198d4d5b61f04cd679a2786d45db8` | `70e035bd0809c64521c69acfa585872a65344bca893491a577de584e408106a0` | `$.pairs[].<lit, shade>.box`, `$.tiles.<set>.items[].box`, `$.plaster_stones.<set>.items[].box`, `$.foliage_ramps[].box`, `$.sky[].cols`, `$.sky[].rows[].y`, `$.aerial[].<near, mid, far>.box`, `$.bokeh_ref2.discs[].<x, y>`, `$.snow_foliage.<set>.items[].box`, `$.water_ref3.<patch>.box`, `$.water_ref3.ripple_highlights.region`; coordinates inside 1 string read `[removed]` |
| `check-form/silref/r1_autumn.json` | 1,704 | `1fcfdf06e878e4a52fa2450c621c9bfb4458d0cd22b19a89a4c4b5c928786019` | `c661814af30e537856c56bf33004aeeb97c7113c29b6c24e9394e0ea402c284e` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `check-form/silref/r1_autumn_labelother.json` | 1,701 | `500f3035f3936f7160188921715f8bbe43379053b28eb9105294cb10c6e63545` | `c90ad2d3f5bbf2151e486fb3d8d0e21f65368a5475a2fc3d68b0133f12954c2b` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `check-form/silref/r1_green.json` | 1,647 | `b2765bbab1aa7f77bab2535795e82d6924ce6d7ca511c4aa14e5c26e17a5b95e` | `60b00a8a6960dd3beae736edb38189870f0fb4cdb767f656e45c68999c1e9169` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `check-form/silref/r1_green_nogap.json` | 1,696 | `9c16b6dd964bb21b2fd650a84fe7f93b28eae558071135724e2e74f51a47554d` | `8f5bb060314d6cf4f508522951f0ced2bc2ffc28fca10ec177a8f353182a12fb` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `colour/out/blurmap.json` | 46,437 | `a82c50884ef649a60eae7c480a6d05a39ca41237840f658a25220b58596815e4` | `1364dc46e0f5cffc3caf0d11fbb34d4e8a12a487de7fdde9ea7e1ad3d7684123` | `$.<ref>.tile_<count, median_sigma>` |
| `colour/out/dof_agg_f065.json` | 23,000 | `d60b5ad82d02700edc0e30cbbda5f82bf86ba48c3cd15192358c3050cc9e17c8` | `0a329c3a5efbd86c971b6b863f39119292b5de3e47170a6f004aedf1137eacbc` | `$.images.<ref>.grid3x3`, `$.images.<ref>.named.<region>.box` |
| `colour/out/dof_agg_f065_step015.json` | 21,773 | `50429cc2d5ac31119724e8381dc34e8068f4cdd8d4669379a9416dcefd5114be` | `8f81fa4f26da376822ddad545f7e89cc8628690df8e6237c039cf406e8388b56` | `$.images.<ref>.grid3x3`, `$.images.<ref>.named.<region>.box` |
| `colour/out/dof_agg_finfocus.json` | 22,948 | `092717ddb00adc8362baf3acb92491039e558b7e053b1f7f051ed39759416d34` | `b8d4e422d1fcd4715fa46f709c5f7f4eb3e24308f6a6d1e8a098cd4af322281a` | `$.images.<ref>.grid3x3`, `$.images.<ref>.named.<region>.box` |
| `colour/out/dof_agg_finfocus_step015.json` | 21,727 | `4e384cf53a699ce91095e4ceab4322da7980a84182d76d841131447827af5051` | `7bfb6045700d00e7a3f27188b949835d580f9eba888eb37362ac60313e835f94` | `$.images.<ref>.grid3x3`, `$.images.<ref>.named.<region>.box` |
| `colour/out/dof_cap.json` | 23,179 | `c00d644e9b686042d60819672385da7160e63163c1958418aa1e899041b6c46a` | `cb7344a0b3af2a230e2e6b8c6482b268aae2f5a6dc375e9d3228c4c5db442aec` | `$.groups.<group>[].box` |
| `colour/out/edges_floor.json` | 2,599 | `72c6d01936e956670506809a9cd42abad16dbbd8fc004cc563c53ea523efdeef` | `339ad48c4af9610f44367c27683e4e6abd42a2f7482988ec5f1fc6cf512a5d9a` | `$.edges.<ref>[].<p0, p1>` |
| `colour/out/edges_floor0.json` | 9,176 | `6e318f409ffdfdaf6d884b8180ef43c0cf632846d1f4890d9ff9d193758e4688` | `d6ddf29aed5897c342a9d33bce2534a8e8c3d898a7dc458057dd5ed879b35810` | `$.edges.<ref>[].<p0, p1>` |
| `colour/out/flakes.json` | 6,143 | `5b8098cfb7e57e9ac0becb372bbe4a0d28c2c0d38aa08469d9161ecfa117ad2a` | `29242819331a2527f7432591a826a87564ffc9a5af85cea0f812480f9e34d546` | `$.box`, `$.flakes[].<cx, cy>`, `$.sensitivity.<variant>.box`; coordinates inside 1 string read `[removed]` |
| `colour/out/penumbra.json` | 4,134 | `0c59c29813c7e396401cbd194022422fd13cf7517da7569e2bb0fa842c04cb9d` | `61efce2fe93c90cd8d9e588158ffbe1e0f3fcec797e5203daf4ea8975c7bc3ea` | `$.edge_x_window`, `$.rows[].<y, x_edge>`; coordinates inside 2 strings read `[removed]` |
| `colour/out/petals.json` | 2,124 | `ffbbfc8de24d41215d123cdd2cf3b52a5ddbddd3ea26ca4bc2c5f1e569074f33` | `cdf669807f8ab8eca60905f31b54be28772795c9daee0835d1abaeeb9778af39` | `$.box`, `$.variants[].box` |
| `colour/out/petals.log` | 2,125 | `ccdab85cbb9b5c113ae49f82c5cbb37153ea7dedd77f8159fc89a6caf4eb90c3` | `2d28ea2de08f32c5f93bbb7b50062c84811f10a581ddcbe8effb423645b5bd54` | `$.box`, `$.variants[].box` |
| `colour/out/shading.json` | 97,603 | `01dd269e72062feae64b194cd378cd2169d6209672f01fc2853e7b6034d6efde` | `a8fc0fe516a0dd02ac9aab86c8a88561f1fe6d2113c02259ea1273938e1fe216` | `$.pairs[].<lit, shade>.box`, `$.pairs[].variants[].<lit, shade>_box`, `$.tiles.<set>.items[].box`, `$.plaster_stones.<set>.items[].box`, `$.foliage_ramps[].box`, `$.sky[].cols`, `$.sky[].rows[].y`, `$.aerial[].<near, mid, far>.box`, `$.bokeh_ref2.discs[].<x, y>`, `$.snow_foliage.<set>.items[].box`, `$.water_ref3.<patch>.box`, `$.water_ref3.ripple_highlights.region`; coordinates inside 1 string read `[removed]` |
| `form/leaves/r1_autumn_dark.json` | 10,094 | `057342eeee664ac54a85b5d21162e2b0125fdfcef449e349edbefbff88e122fa` | `f6bdda7d32bb5613f7c5bc2d018ec2168e790abc44cbd933769c98bbf546a764` | `$.roi`, `$.accepted[].<cx, cy, angle_deg>` |
| `form/leaves/r1_bush_bright.json` | 10,443 | `c9ae229892c49fbcfced3f49d6682d4bdb1d6e41b6d817864dea28117f2a8b4a` | `cb0f504a6aafb97965222047fb88c7124a2ddb45edd0cb0751b0dab5ae6e20b5` | `$.roi`, `$.accepted[].<cx, cy, angle_deg>` |
| `form/leaves/r1_bush_dark.json` | 11,937 | `05778b3fa53265d4efa27cf70a100d40cfcfd507abcc45c09a88cc457dc132f3` | `6d314981436cdcf4d5777ba899598474250260b0842a7716a73635772b40e2a0` | `$.roi`, `$.accepted[].<cx, cy, angle_deg>` |
| `form/leaves/r1_green_bright.json` | 21,523 | `e21c26f5c4275797fd25fba95a712b86b841ea3b00758b692af48da0718717ed` | `0b3584b2f209903ba42365df88b77e8de0c68d71e5f7131a89ba9328dfb06862` | `$.roi`, `$.accepted[].<cx, cy, angle_deg>` |
| `form/leaves/r1_green_dark.json` | 20,091 | `4054ed80866036ebb3dbb190e496d68f2b807437c7f2fde71f0321d778b66f33` | `a0629953835ecd3ed46b816e97f0e15bea0962db13089aab2ce7190f0eb3132d` | `$.roi`, `$.accepted[].<cx, cy, angle_deg>` |
| `form/leaves/r3_right_bright.json` | 8,629 | `c1b448c3e48ce0a8d8cf8524f13ea9dd561023a8f87d107b0f288b2823dfca89` | `5688be395076c7558e98e7138733ef00789585735b4e069f8665f1e81a4259c2` | `$.roi`, `$.accepted[].<cx, cy, angle_deg>` |
| `form/leaves/r4_leftlobe_dark.json` | 9,562 | `a2cdbf8e5792efbe48a3693ab13db6902f7f9e5aa683c2a67d9b43c80146d9e7` | `769f81777d33ae107491516ae93ba60d1bc454c6b969663c1045698f0cae3d66` | `$.roi`, `$.accepted[].<cx, cy, angle_deg>` |
| `form/leaves/r4_snowlobe_dark.json` | 6,949 | `7bbf3a90586ef8cc0209473f867c6c43f65a6e81f5b80b7d89fea6d4fa46c1de` | `03cd4b424a73d24c9c500c1f93638ae11b7085df629bb8818e41403a91818d50` | `$.roi`, `$.accepted[].<cx, cy, angle_deg>` |
| `form/results.json` | 115,471 | `f53fe77612651b073a4d4d440cf7cfd9ff4301c35a1a2fdd09e104f97bc90a01` | `a0b36665136c07ae57210d669a8da7429c0b60d635f9e94d93a45151aa9b2340` | `$.elements[].region`, `$.elements[46].px` (the `r3_trunk` element), `$.ratios.trunk_r3.<base_width_px, width_one_upper_diameter_up_px, min_visible_width_px, visible_height_px>`, `$.ratios.trunk_r3.profile.<rows_y, height_above_base_px, height_over_base_width, width_px, base_over_width, taper_px_per_px_by_quarter_bottom_to_top>`, `$.silhouette.<id>.roi`, `$.silhouette.<id>.segmentation.<exclude, set_bg>`, `$.snow_on_foliage_r4.lobe`, `$.roof_tiles.courses.courses[].<x, edges_y, spacing_px>`, `$.roof_tiles.courses.acf.<band>.<band_y, x>`, the keys of `$.roof_tiles.courses.spacing_by_band` (named after row positions) renamed `ridge`, `mid`, `eave`, `$.wall_share.polygons_<stone, excluded>`, `$.leaf_blobs.<id>.roi`; coordinates inside 43 strings read `[removed]`, and so do the trunk's widths, heights, taper rates and edge slope inside 4 strings (2 of them among the 43); the ordered list of facet widths in `$.elements[41].what` is reduced to its range |
| `form/roof_tiles.json` | 4,808 | `7372df1263e50f45ff3d66aab352fb8eac51d70713eb69e265c53334980cd1a6` | `1c0aba4a8906b92fba1ee472b8f239b94f2fd281ca79ec16deb01bbd46721326` | `$.courses[].<x, edges_y, spacing_px>`, `$.acf.<band>.<band_y, x>`, the keys of `$.spacing_by_band` (named after row positions) renamed `ridge`, `mid`, `eave` |
| `form/sil/blur_s0.json` | 1,692 | `0e7250a6a9941f8372bc2360b6d360f5bdb09e999ecefef6a198133edfa187aa` | `709883d0eadb38001efbf14bb2ab69a25bedccd2935a7c22944173f515a44072` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/blur_s1.json` | 1,690 | `7beb85b58c6690b48d2e19a23afb3cff77773a8b47ffcba1f36a633def9c8922` | `c4f8635ff20efb8cd6b560e6dce94b449299644040eb6e59f2478171473bf06c` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/blur_s2.json` | 1,688 | `10bcd60825499d1776a84dce9698d6427c3ebaf382a79af2e98f167c1b7617e4` | `2b93dfeb0290c0a17a758fd2c3118efe34bdc4a539272b9dba69d479cd33eac2` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/blur_s3.json` | 1,689 | `a0a86d47eb01d650698b39f9f4e14460f86563539d0e55224c54b65b1772a301` | `abf416a0b7b63e7fc4c215f2ac211ae8937ec2cd5b6209f6dd1361a65528c17d` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/blur_s4.json` | 1,688 | `8c1ec555445cd9c8f1133137f29d6d98be081d63cfab9fb51814e9296c894422` | `faaab8f26ffeaf35fa091647851a9fa50d691d92a461eac5432144aa6a9a05eb` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/cf_try/r1_autumn.json` | 1,717 | `8dfd19c8ea604aca7e02ea2706c82441b873c5ebca5316a173219e91ec4be9d6` | `9b9cb709fba5caf8451f817638a950a2f6db3e6f7aba18cb1b38e2a53a1e1b2a` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/cf_try/r1_green.json` | 1,654 | `830b14d991e3190972adee7808058382885f972587b357efee60f0b5be2aa612` | `a9ea5f191a74dc5ee532f90dbd78f924471c9c497a0077e0dd904b512aac87ca` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/cf_try/r4_far.json` | 1,557 | `176aa650a193336508100f8e5ab606f2a675f6a59789771d1e7be7f32c8c6d35` | `f5c9427b22911ef1ab9244add885a3b4875b597d1e225c05d7c366c803cd3051` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/cf_try/verify/r1_autumn.json` | 1,717 | `8dfd19c8ea604aca7e02ea2706c82441b873c5ebca5316a173219e91ec4be9d6` | `9b9cb709fba5caf8451f817638a950a2f6db3e6f7aba18cb1b38e2a53a1e1b2a` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/cf_try/verify/r1_green.json` | 1,654 | `830b14d991e3190972adee7808058382885f972587b357efee60f0b5be2aa612` | `a9ea5f191a74dc5ee532f90dbd78f924471c9c497a0077e0dd904b512aac87ca` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/cf_try/verify/r1_green_nogap.json` | 1,701 | `c959f0e800f2110e4d425a108736012b0f25609ef132358a4a4761fbc96fa4bc` | `ab9bce7892a856b8aa9a4a586a950f89ec7ce0ff6b10e31cab0d8946c7fa669b` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/cf_try/verify/r4_far.json` | 1,557 | `176aa650a193336508100f8e5ab606f2a675f6a59789771d1e7be7f32c8c6d35` | `f5c9427b22911ef1ab9244add885a3b4875b597d1e225c05d7c366c803cd3051` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/cf_try/verify/results_check.json` | 115,471 | `f53fe77612651b073a4d4d440cf7cfd9ff4301c35a1a2fdd09e104f97bc90a01` | `a0b36665136c07ae57210d669a8da7429c0b60d635f9e94d93a45151aa9b2340` | `$.elements[].region`, `$.elements[46].px` (the `r3_trunk` element), `$.ratios.trunk_r3.<base_width_px, width_one_upper_diameter_up_px, min_visible_width_px, visible_height_px>`, `$.ratios.trunk_r3.profile.<rows_y, height_above_base_px, height_over_base_width, width_px, base_over_width, taper_px_per_px_by_quarter_bottom_to_top>`, `$.silhouette.<id>.roi`, `$.silhouette.<id>.segmentation.<exclude, set_bg>`, `$.snow_on_foliage_r4.lobe`, `$.roof_tiles.courses.courses[].<x, edges_y, spacing_px>`, `$.roof_tiles.courses.acf.<band>.<band_y, x>`, the keys of `$.roof_tiles.courses.spacing_by_band` (named after row positions) renamed `ridge`, `mid`, `eave`, `$.wall_share.polygons_<stone, excluded>`, `$.leaf_blobs.<id>.roi`; coordinates inside 43 strings read `[removed]`, and so do the trunk's widths, heights, taper rates and edge slope inside 4 strings (2 of them among the 43); the ordered list of facet widths in `$.elements[41].what` is reduced to its range |
| `form/sil/r1_autumn.json` | 1,717 | `8dfd19c8ea604aca7e02ea2706c82441b873c5ebca5316a173219e91ec4be9d6` | `9b9cb709fba5caf8451f817638a950a2f6db3e6f7aba18cb1b38e2a53a1e1b2a` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/r1_bush.json` | 1,613 | `6d5262763d921a4e6dc55b1c13e0c7569cbd20260e93b7507c945346773063dc` | `4e8e6889448f4e42373ff9a9941679547912b96756a78bdee6d22d35acfb117e` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/r1_green.json` | 1,654 | `830b14d991e3190972adee7808058382885f972587b357efee60f0b5be2aa612` | `a9ea5f191a74dc5ee532f90dbd78f924471c9c497a0077e0dd904b512aac87ca` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/r1_green_nogap.json` | 1,701 | `c959f0e800f2110e4d425a108736012b0f25609ef132358a4a4761fbc96fa4bc` | `ab9bce7892a856b8aa9a4a586a950f89ec7ce0ff6b10e31cab0d8946c7fa669b` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/r3_canopy.json` | 1,597 | `4d91b5524ef8e35faf66f7f899ea035c98e95258c9a9e15c571fa73faf03015b` | `3c7d42896b399e494094cbf7e4b6fff23dc7c0ef419924ff60f36c0e666fb0ae` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/sil/r4_far.json` | 1,557 | `176aa650a193336508100f8e5ab606f2a675f6a59789771d1e7be7f32c8c6d35` | `f5c9427b22911ef1ab9244add885a3b4875b597d1e225c05d7c366c803cd3051` | `$.roi`, `$.segmentation.<exclude, set_bg>` |
| `form/snow_lobe_r4.json` | 1,135 | `1e4da62aae14296ad9899564b7a4f23a30a08c4bb5ca422b0f7a367a7466223e` | `edfdc243d5e89a8802de17d44da32290a70f5e42b55a2364763f14a93657fb30` | `$.lobe` |
| `form/tile_jitter.json` | 1,214 | `1438050a9e4e00630a94cf3bc53b782193892e667934a6e3136d4a29585fb5ca` | `7af7c7c970cec428f09661f5d472cdfa83b4573c5ef5b8ed1381d30bfbafeb51` | `$.per_course[].edge_y` |
| `form/tile_joints.json` | 4,645 | `3dca9644c60756be37ab4c7bdd546544c25893f4c5f5b8646206c331ebda6671` | `da3e1f56df6660ea2775ec336409e467c1415454b974a56276feababe1e586c5` | `$.edges_y`, `$.rows[].<band_y, joints_x, spacing>` |
| `form/wall_share.json` | 2,354 | `63f1ed50bc1f45c6ce807816495437caa187a0772e3f04db965c88b674402217` | `c092532d70070bb282b1cb90cccbcf08d0517938ce054589ae1d3510eea0e25a` | `$.polygons_<stone, excluded>` |

### Reports, tables and logs redacted under ruling R-F12

| File | Original bytes | Original SHA-256 | Committed SHA-256 | What was removed |
|---|---|---|---|---|
| `check-colour/report.md` | 31,841 | `3728ac7634414ae3388525e7770d7d332bb4cc90fd897b7d9fd5485029b59a96` | `2094945c8ed458fea3640c539f3c870df580779f434cd90fc1c8f9633cf3846f` | R-OI's **CC**: reference-frame regions, positions, row and column ranges and command-line coordinates |
| `check-colour/rerun/probe.log` | 410 | `6bc46d1fe1f352345b61a94ebb4b04a81bb8b1470cd049e9be95b8a81aba37fa` | `a59fca17545101895888a30505729de68a2b755248e6740ee02a94ce7bbeadc2` | the four probe boxes |
| `check-colour/rerun/tables/tables.md` | 19,574 | `bb497f9fd85465cb6707fe297e4a4ebe2ade19f8de25e650ac570b648a4cad85` | `05af30dd8b415245969bd1d9597dd5ee08bbdde635d819ef3745269c25fae4e7` | Box column and box text |
| `check-form/report.md` | 26,533 | `9b9fffe55a0260be8cecbcb25b70f6fe10173144b2923d71a6e92953f3a91ea2` | `c427045610e56f8db7f2b09319d91cdb8126120eae2030366f18f27efda9690b` | R-OI's **CF**: reference-frame regions, positions, row and column ranges and command-line coordinates; the re-measured trunk widths (finding F1) |
| `colour/out/tables.md` | 28,334 | `20fbac6050edc8fb2666be3faba2ba4d916ac4740a90ea5617e05320f6ca2fa8` | `7b82e48985d8264ff3ef34bdb25aba320a68b7b9ac9a473338b1a0e647146278` | Box column and box text |
| `colour/report.md` | 108,932 | `23d625a39db332113753c6120958526effcc9df69e3b03a815a6726cb0c08368` | `7f030d4a9ba1b458fbf1ecb37955397d40dea39f7c33afea52f8bcdb8256df26` | R-OI's **colour**: reference-frame regions, positions, row and column ranges and command-line coordinates |
| `form/report.md` | 83,727 | `4c0002b7f4a716a037e9fe4d09175ef6213f7a385ca9d6bd37bbcd44e52f4abe` | `fd576ea9581d7ae9c4f0d236d1d1946deb15c0d44719c7ed377c2863852d3d49` | R-OI's **form**: reference-frame regions, positions, row and column ranges and command-line coordinates; ref3's trunk widths, heights, taper rates and edge slope (finding F1) |

### Scripts changed under ruling R-F12

The committed scripts differ from the originals below only by `[removed]` in comments, docstrings
and strings and, where a constant is named, by the `_rf12` helper, its calls and the expressions
rewritten to use the loaded values (in `rerun.sh`, a shell equivalent). Each Python script parses.
Each Python script with named constants was re-run in scratch with `$R_OI_COORDS` set (on
2026-12-16, on the study's files), and its outputs equal the original script's apart from source
paths and hashes, redacted strings and labels, and the renamed `spacing_by_band` keys; without the
variable, each stops with the error. For `rerun.sh` only the loader was run, with and without the
variable; the whole script was not re-run. After finding F1, `form/scripts/derive.py` with
`derive_extra.py` was re-run the same way (2026-12-16, with `TRUNK_PX` added to the scratch file):
its output differs from the original `form/results.json` only in the 45 redacted strings, the
cliff's facet list and the two scripts' SHA-256 values; every number and key is equal.

| Script | Original bytes | Original SHA-256 | Moved to `$R_OI_COORDS` |
|---|---|---|---|
| `check-colour/scripts/boxov.py` | 2,602 | `bdde2279a42cf090fe430820bbfa507e948390e5f428161f387d9ee5633b77b5` | `EXTRA` |
| `check-colour/scripts/dof_regions.py` | 1,734 | `4731e565ff1719a0fa2e26216fd26eb41fbff3b936bf0c55d68f3211cf6da5d6` | `REGIONS` |
| `check-colour/scripts/edgewidth.py` | 2,087 | `888db027150450bdaebace48682a26f4bad9ad9f732a19a2c9c3ad28bd8e6d20` | `EDGES` |
| `check-colour/scripts/emit.py` | 1,447 | `9a700b93780b4dbb0903c537977e7345b5aeb92936b0ea297ef52e61d3f20a88` | `CASTLE_BOX`, `UI_CORNER` |
| `check-colour/scripts/flakechk.py` | 1,013 | `7a4614814a4da6660beeef057e7d3c04cb868e2c8e355b681b6aea59386b1b23` | `LEFT_STRIP_X_MAX` |
| `check-colour/scripts/flakeov2.py` | 814 | `8a982e055612db8fc18c62646a2ab4fe96a40676fc7a60f0893c36a71f667ca4` | `CROP`, `STRIP_X0` |
| `check-colour/scripts/p1check.py` | 1,251 | `d856b78722e7341cf6a927935c0081c0a21eec75260fded725b39ba080fd3946` | `C` |
| `check-colour/scripts/p1vert.py` | 482 | `46991a7aad1115e2e57580cb34686a1de61cbe5111513d44ad046213f7420ad9` | `C` |
| `check-colour/scripts/p9chk.py` | 772 | `be6e6f245cbe758249444e029a141871038b77b6d734376d092cd3c479c56ce2` | `C` |
| `check-colour/scripts/petals_chk.py` | 1,237 | `9d4682c0f7baf2341b04c59cc07fe9289c686a193a9d1d75cdb0a125d45a271d` | `RUNS` |
| `check-colour/scripts/r3chk.py` | 1,691 | `67a67e628185cbbb381b6061047354b7cdac94ad5dad5f6a32be57ec81def820` | `C` |
| `check-colour/scripts/rerun.sh` | 2,877 | `2a5158b3bb8e8bf6d4bd90a455ac0016473d9b4adbfe7b4fdd2532700936ac37` | `PROBE_BOXES` |
| `colour/scripts/collect.py` | 5,533 | `901364ed36e89d148c1f9d02413cd02bce783561917de87edc42857eab611535` | none (coordinates in comments, docstrings or strings only) |
| `colour/scripts/dof_agg.py` | 3,913 | `0f2fbfd387f73fa557c1ce92cea35e400e7440004759f839704e7db78eb77edf` | `REGIONS` |
| `colour/scripts/dof_cap.py` | 10,538 | `6199ab9c1bdf4ddb0d883f43789a574c1cc2d71bc7f9ec1ccf14c190eac9e8d0` | none (coordinates in comments, docstrings or strings only) |
| `colour/scripts/flakes.py` | 4,000 | `63ce9bf31ac6926e14299c85603ed86a2a19c5436c76e55253199e77c53dbb10` | `BOXES` |
| `colour/scripts/penumbra.py` | 2,152 | `c9e788851ad43065cafa6273ac6a326b6bcfeff58365edb210df58d351e7f752` | `P` |
| `colour/scripts/petals.py` | 3,250 | `f137826c895364f3dd42d46c9a5b76934b4f3c3734dca218e78e5d7bae38b98c` | `BOXES` |
| `colour/scripts/shading.py` | 19,739 | `e7299a8963f7199b6351e502afa8c9e24bf9d0297eeda898afe13aa8dc010647` | `BOKEH_ROWS`, `CASTLE_BOX` |
| `colour/scripts/tables.py` | 11,263 | `2f713af343bddd6eb6e9ae60f0f4f646570973373a9b9fdb6bc7088fa73e56a6` | none (coordinates in comments, docstrings or strings only) |
| `form/scripts/blur_sensitivity.py` | 1,822 | `55d20e79dab7e3038abb6b92222274ac5f3de313921897c81ec5f7684bd8db4b` | `B` |
| `form/scripts/derive.py` | 26,468 | `e1dbd5c133411f3b34973788c90d4141eb066a7393ece17123ed3d7e21e7b574` | `REGIONS`, `TRUNK_ROWS`, `TRUNK_PX` (finding F1) |
| `form/scripts/derive_extra.py` | 21,965 | `d0ace7e26702b3442a75d5ae3c0ca13c92d8c85e81e8550f5d72454df8b24d1f` | none (coordinates, and the trunk's widths, heights and taper rates (finding F1), in strings only) |
| `form/scripts/lobes.py` | 1,660 | `a642db5100849d3adeb0ddd4528d673a4a5a10cba6ce9386ed303cfb4767a393` | `CANOPY`, `LOBES` |
| `form/scripts/roof_tiles.py` | 4,444 | `296a034384cbc889f9996b96bd5a3395a17b550a74f5b5a51f87e44d6283ea4d` | `R` |
| `form/scripts/tile_jitter.py` | 2,591 | `e945fc232fbbc5a73ca51fd64d8db4b4f358fcad3145973eb2594c4ff5ca62ba` | `J` |
| `form/scripts/tile_joints.py` | 2,660 | `f3d591bb84a727bbeae458370e3b61d151a04f776bd5d5c3dd182e01df85de7b` | `T` |
| `form/scripts/wall_share.py` | 2,612 | `d600e243aa0546900a74194349784ff5caf269c63b9dc5fb8ac30556e1ba6a7c` | `POLYGONS` |
