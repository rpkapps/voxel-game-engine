# art-stats: ADR 0023's art research and calculation scripts

The scripts behind ADR 0023's art research (`docs/research/art/`) and the output `stats.json` of
R-VA's `stats.py`, which measured the nine Steam store screenshots S1 to S9 for
`visual-analysis.md`. The screenshots are not committed; `stats.json` keeps their URLs and
SHA-256 values. The table in [`../README.md`](../README.md) lists the scratch directories these
files came from.

| File | What |
|---|---|
| `stats.py` | R-VA's palette and tone statistics of the store screenshots; writes `stats.json` and prints the tables |
| `stats.json` | its output (trimmed under ruling R-F12, below) |
| `numbers.py` | ADR 0023 revision 2's arithmetic on `stats.json` (`python3 -I numbers.py stats.json`) |
| `numbers2.py`, `numbers3.py` | ADR 0023 revisions 2 and 3: further arithmetic (no frame data) |
| `look_calc.py`, `critic_calc.py`, `package_calc.py` | derived numbers from cited constants for the art research's notes |
| `joint_lod3d.py`, `joint_lod_bedgrid.py`, `skin_lod.py`, `skin_lod3d.py`, `onesided_finish.py` | checks of ADR 0020 §9's LOD rule on masonry joints, skins and one-sided finishes |

Apart from the changes of ruling R-F12 (below), the files are kept byte for byte as the research
wrote them, and `stats.py` still names the scratch paths it ran with.

## Ruling R-F12 for third-party frames

The lead's ruling R-F12 (2026-12-16), extended to third-party frames, was applied here and in
[`../art-video/`](../art-video/README.md) after commit `8eeb0e0`; the art-video README gives its
full text, the conventions and the judgements. In short: the repository may hold only aggregate
or relative numbers derived from third-party frames, never data from which any part of a frame's
layout, shapes, outlines or silhouettes could be redrawn. Timings, counts, rates, ratios, sizes of
single elements, relative displacements, colour statistics and histograms, fitted parameters and
aggregates per named region or row band are kept; masks, polygons, outlines, edge traces, boxes
and centroids in image coordinates, crop and sample-box coordinates, absolute point positions,
per-tile maps in image order, run-length or pixel lists and outline-giving size profiles are
removed.

The original files remain in this branch's pushed history from commit `f734640` (which added
them) on; the lead decided not to rewrite pushed history. The tables give each changed file's
original size and SHA-256 (the blob at `8eeb0e0`; for the two files here it equals the file at
`f734640`) and the SHA-256 of the file as committed here.

- **Files removed:** none.
- **Keys removed (1 JSON file):** the UI masks, the S7 thumbnail boxes, the sample-patch boxes
  and the shadow-edge positions of `stats.json` (table below). Every colour, tone, sharpness and
  shadow-width statistic is unchanged; the patch names, the masked items' names in
  `visual-analysis.md` and each shadow edge's measured width stay.
- **Note redacted:** `docs/research/art/visual-analysis.md` (R-VA), table below. It keeps 869
  lines, the count that ADR 0023 cites.
- **Script changed:** `stats.py`. Its UI masks (`SHOT_MASKS`, whose entries may name
  `TOOLBAR_BUILD`, `ROTATE_ARROWS` or `TOPRIGHT_ICONS`), the thumbnail grid (`THUMB_X`,
  `THUMB_Y`), the sample patches (`PATCHES`) and the shadow-edge segments (`SHADOW_EDGES`) are
  read by `_load_coords()`, which `main()` calls after the self-test, through `_coords("KEY")`
  from the JSON file that `$ART_VIDEO_COORDS` names (section `art-stats/stats.py`; the art-video
  README describes the file). Without the variable `main()` stops with an error that names the
  missing constant. Importing the module for its functions needs no file:
  `art-video/timelapse-build/scripts/artstats.py`, a byte-identical copy, is imported that way
  by seven timelapse scripts. A module that imports `stats.py` and reads `SHOTS`, `THUMBS`,
  `PATCHES` or `SHADOW_EDGES` must call `_load_coords()` first; R-OI's `refstats.py`
  (`../art-refimg/colour/scripts/`) loads the study's scratch copy, so it is not affected.

### Re-running after the ruling

- `stats.py` still needs the nine screenshots and now also `$ART_VIDEO_COORDS`. On 2026-12-16 the
  original and the changed script were run on the screenshots in scratch (Python 3.13.18, Pillow
  13.0.0, numpy 2.5.5, the venv that `visual-analysis.md` §3.0 names), the changed one with
  `$ART_VIDEO_COORDS` set: the JSON outputs are byte-identical (SHA-256 `d1048088…`, the original
  `stats.json`), and so are the printed tables.
- A re-run writes the removed keys again, so its output must not be committed.
- `numbers.py` prints the same on the trimmed `stats.json` as on the original (checked on
  2026-12-16). `numbers2.py` and `numbers3.py` do not read `stats.json`.
- ADR 0023 (R-VA's row in its research table), `visual-analysis.md`, R-OI and its reports cite
  the original SHA-256 values of `stats.py` (`c0b5f6a5…`) and `stats.json` (`d1048088…`). They
  stay valid as the hashes of the files that produced the cited numbers; the committed hashes are
  in the tables below. ADR 0023's row says so and points here (review finding RV-3).

### Keys removed under ruling R-F12

Paths are JSON paths: `[]` stands for every array element, `<name>` for every key at that level and
`<a, b>` for the keys `a` and `b`. The file keeps its formatting (one-space indent, no newline at
the end).

| File | Original bytes | Original SHA-256 | Committed SHA-256 | Removed |
|---|---|---|---|---|
| `stats.json` | 38,021 | `d1048088444e46baac04733a16502d77eeb842a128a5801243ddc415be1a1225` | `dc5e797ff81d8a4ac69486b74c09f84d16571dfb7ddcd930d51b54ea23ec0166` | `$.shots[].mask` of S1, S2, S3, S4 and S8 (the UI masks; S5, S6 and S9 keep `[]` and S7 its text), `$.shots[].thumbs[].box` (S7's eight thumbnails), `$.shots[].patches.<name>.box` (17 sample boxes in S1, S2, S3, S4, S6, S8 and S9), `$.shots[].shadow_edges[].<x, y>` (the 10 shadow-edge segments of S3 and S8) |

### Note redacted under ruling R-F12

| File (under `docs/research/`) | Original bytes | Original SHA-256 | Committed SHA-256 | What was removed |
|---|---|---|---|---|
| `art/visual-analysis.md` | 51,020 | `a2c3a4256cbeaa9213f2812cf1b956b0586abf0c4dd3bf7d843f0433b03d1700` | `e94440bb3f1fe5b55c7d2b163c34b3bc8b71d2cee348fc48f4d68a88f75491a6` | R-VA: the UI-mask boxes in §3.0 (the masked items are still named); the two SHA-256 lines are marked as the original files' and the script line points to this README |

### Script changed under ruling R-F12

The committed script differs from the original only by a paragraph of its docstring, by comments
that name the removed boxes instead of giving them, by the `_coords` helper, `_load_coords()` and
its call in `main()`, and by `mask=None`, `THUMBS = None`, `PATCHES = None` and
`SHADOW_EDGES = None` in place of the constants.

| Script | Original bytes | Original SHA-256 | Committed SHA-256 | Moved to `$ART_VIDEO_COORDS` |
|---|---|---|---|---|
| `stats.py` | 23,926 | `c0b5f6a5c98259c29e8af93f98d22cee43c7bfb2dfcaf1e1619bd7d00e3d32fe` | `8cc9127727a4fe8f5a9379f92e2cbd7af7a9d89e256b76eb1f6afedcd94838a8` | `TOOLBAR_BUILD`, `ROTATE_ARROWS`, `TOPRIGHT_ICONS`, `SHOT_MASKS`, `THUMB_X`, `THUMB_Y`, `PATCHES`, `SHADOW_EDGES` |
