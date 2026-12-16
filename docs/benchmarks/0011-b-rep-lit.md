# B-0011: B-REP-LIT on the W-LIT scenes (W-LIT-FORT, W-LIT-CLIFF, W-LIT-FACADE)

**Question:** M1 exit gate (3) of SYNTHESIS §6 asks for a B-REP-LIT record (SYNTHESIS §3.2 row 2,
"B-REP-1 / B-REP-LIT": B8P bytes per surface voxel, per brick and at the LOD 0 window, "within 1.5×
of 01 Table A, or re-derive the VRAM budgets"). B-REP-LIT answers the synthetic-content-bias concern
of c-skep M2 (`docs/research/critiques/skeptic-benchmarks.md`: every Table A scene is synthetic, so
"voxelise at least one standard scene at 2.5 cm"; pre-registered rule: "if bytes per surface voxel
on these differ by more than 1.5× from 01 Table A, every VRAM row is re-derived"). SYNTHESIS (VRAM
budget, "B-REP-LIT reconciles the four estimates") ties it to the four world-geometry VRAM estimates
(LOW / MID / HIGH: 01 0.235 / 0.82 / 2.8 GB, 05 0.37 / 1.31 / 4.5 GB, 02 0.6–3.2 GB, 07 0.6 / 1.6 /
5.0 GB). ADR 0020's Follow-ups ask for W-LIT: "at least one openly licensed interior scene,
voxelised at 2.5 cm, with its licence recorded". What do published, human-authored scenes cost in
the M1 store (ADR 0020), measured as B-0009 measures B-REP-1?

**Scope set by the lead's ruling:** Khronos's Sponza (glTF-Sample-Assets) is under the "CRYENGINE
Limited License Agreement", which is not an open licence, so it is **not used**; no openly licensed
interior scene was found on the hosts this machine can reach (the lead's search; not repeated
here). W-LIT therefore uses three CC0 scenes from Poly Haven, none of them an interior, and **the
interior gap stays open**.

**Evidence class:** (a) counters (ADR 0004 §1): bytes, voxels, bricks, columns, steps, distinct
32-byte sectors. No timing is a result: every wall time on this loaded VM is **not measured** as a
result and is printed as context only.

**Verdict:**

- **B-REP-LIT, judged as B-0009 judges B-REP-1** (accounting T per surface voxel against report 01
  Table A's "B8P palette, rank-compacted indices" row): **W-LIT-FORT** 1.347 B, 1.214× Table A's
  buildings scene (1.11 B); **W-LIT-FACADE** 1.066 B, 0.960× buildings: both within 1.5× in either
  direction. **W-LIT-CLIFF** 1.230 B, **0.418×** Table A's terrain scene (2.94 B): the harness's
  one-sided criterion (`table_a_1_5x`: at most 1.5× above Table A) passes, but c-skep M2's
  pre-registered wording ("differ by more than 1.5×") is two-sided, and the cliff differs by 2.39×
  (below). Under that wording the cliff triggers the re-derivation of the VRAM rows, which B-0009
  already triggered on W-CITY and W-TG-L; it adds a data point below Table A, not a new action.
  Against the buildings scene the cliff is 1.108×. Without the face-plane doubling (a ½-voxel
  placement offset; "Second review", Table 8) the facade costs 1.253 B (1.129×) and the fort
  1.371 B (1.235×): the verdicts do not change.
- **ME-3** (resident accounting R): ≤ 3.0 B per surface voxel passes on all three (1.223–1.548 B);
  ≤ 16 B per column passes on the harness's definition (columns of the whole extent: 2.24–3.32 B),
  but that check is **not representative** here: the scenes are kits and scans without ground that
  do not cover their extent (per occupied column, R is 11.81 B on the fort, 3.81 B on the cliff and
  **48.05 B** on the facade, a 17 m wall seen from above).
- No raw-mode brick and no Uniform chunk on any scene. **B-FMT-1 (M1 form):** every walk and layout
  check passes (0 hit mismatches); keep-or-drop is not decided (needs B-ISA, M3).
- **Not decided:** which of the four VRAM estimates holds (these scenes give bytes per surface
  voxel, not bytes per column of a world), and anything about interiors (**the interior gap stays
  open**).

**Date:** 2026-12-16. Record run (the re-run after the review's fix, "Review"): 12:41:30 to
12:57:15 UTC (fetch, goldens, `fixture_stats`, stage C from 12:45:51 to 12:50:28, then the review
checks). It supersedes the first run (11:41:32 to 11:46:09 UTC, commit `c7afd52`). The second
review's follow-up run ("Second review"): 13:40:18 to 13:43:03 UTC, commit `b574a98`; it changes
none of the numbers above and adds Table 8.

**Machine, toolchain, commit:** the cloud dev container (Intel Xeon Processor @ 2.10 GHz, 4 logical
CPUs, 16,868,511,744 B RAM (`free -b`), Linux 6.18.44-fc-v2641 x86_64); rustc 1.97.0 (2d8144b78
2026-07-07), release, `target-cpu = x86-64-v3`; commit `584cfa3fa013f39a78e3e331c5240cfc39179c05`
(the review's fix; 0 changed files at the start; `dirty: false` in every record). The tables below
come from `tools/m1/stage-c-tables.py` of the commit that files this record.

## Read first: the VM was loaded, and the interior gap is open

- The 1-minute load average was 13.20 at the start of the run, 15.79 at the start of stage C and
  10.86 at its end (`run-start-end.txt`; per record in Table 7), far above ADR 0004 §5's idle limit
  of 1.5. Every result below is a counter, which does not depend on load.
- **This is the re-run after an independent review** that found and fixed a defect in the voxel
  rule (voxels beside face-plane triangles were dropped; the fort's interior was 26% short). The
  fort's and the facade's numbers changed, the cliff's did not, and no verdict changed ("Review").
- None of the three scenes is an interior. ADR 0020's W-LIT follow-up (an interior scene) is **not
  met** by this record; the per-surface-voxel numbers below are for a masonry kit, a building facade
  kit and a scanned rock face.
- A **second review** (commit `b574a98`) added a memory budget to the voxeliser, cross-checked the
  glTF reader's matrix, rotation, scale and stride paths against the second reader, and measured
  the face-plane doubling's effect (Table 8); no number above and no verdict changed ("Second
  review", which also lists the findings left to the lead).

## Scenes and licences

**Licence:** Poly Haven publishes all its assets under **CC0 1.0**. This is recorded **as stated**
to the project (the lead's ruling), **not as fetched**: the licence page (polyhaven.com/license) is
not reachable from this machine. Authors as Poly Haven's API (`api.polyhaven.com/info/<asset>`)
lists them. The assets are **not** in the repository; `tools/m1/fetch-w-lit.sh DIR` downloads them
and checks the pins below (fail closed), and `LitFixture::load` checks size and SHA-256 again
before parsing. Geometry only: the 1k glTF file and the `.bin` buffer it names, which the API
(`api.polyhaven.com/files/<asset>`) lists under `gltf.1k`; no textures.

| scene | asset (authors) | URL | bytes | SHA-256 |
|---|---|---|---|---|
| W-LIT-FORT | `modular_fort_01` (Rico Cilliers) | `https://dl.polyhaven.org/file/ph-assets/Models/gltf/1k/modular_fort_01/modular_fort_01_1k.gltf` | 71,433 | `829ac97d4c5c5672d3055d772e0ef4b545ad93cb4b639296f34e3ddf04cf9faf` |
| W-LIT-FORT | | `https://dl.polyhaven.org/file/ph-assets/Models/gltf/8k/modular_fort_01/modular_fort_01.bin` | 1,288,144 | `de86e71af4cd5b37006914a8e7ae7de59b245b73364317f1886285a6aa797f57` |
| W-LIT-CLIFF | `coastal_cliff_04` (Rob Tuytel: photography, processing; Rico Cilliers: cleanup) | `https://dl.polyhaven.org/file/ph-assets/Models/gltf/1k/coastal_cliff_04/coastal_cliff_04_1k.gltf` | 2,828 | `645cadf494f60e247434451af6a88291d3be3019aa0973d635596810b0fe2d11` |
| W-LIT-CLIFF | | `https://dl.polyhaven.org/file/ph-assets/Models/gltf/8k/coastal_cliff_04/coastal_cliff_04.bin` | 43,704,136 | `f7c3a18acc848552b91b0de931ba8439d5f2a8849bd0d4ac718878aa4a90abcf` |
| W-LIT-FACADE | `modular_urban_apartments_facade` (James Ray Cock) | `https://dl.polyhaven.org/file/ph-assets/Models/gltf/1k/modular_urban_apartments_facade/modular_urban_apartments_facade_1k.gltf` | 270,799 | `1a5a17dffd27fb9e1236dea7e51c4e0393a9d88ed0885a0621e67a37f80b27eb` |
| W-LIT-FACADE | | `https://dl.polyhaven.org/file/ph-assets/Models/gltf/8k/modular_urban_apartments_facade/modular_urban_apartments_facade.bin` | 8,168,772 | `f041e71b6bd31864f20dd64d3a82519454a603c300686161e0349ff44f838bf2` |

The `.bin` the API lists under `gltf.1k` lives under `8k/`: one buffer serves every texture
resolution. Triangle counts are those of the glTF files (Table 1). The API's `polycount` field
agrees for the fort (28,218) and differs for the cliff (2,883,111) and the facade (118,215); it is
not used.

**What the scenes are:** the fort is a kit of weathered stone blocks, battlements, towers, ramparts
and an arched gate, laid out side by side (not one assembled building). Welded by position, only 1
of its 22 pieces is a closed mesh (1,242 of 42,937 edges are boundary edges), yet its voxel shell
encloses most of its volume (73% of its occupied voxels are interior, Table 1). The facade is a kit
of apartment-facade modules, mostly single planes (4 of 147 pieces closed; 27,551 boundary edges of
418,810). The cliff is a scanned rock face with an open surface (no rock behind it; 4,578 boundary
edges of 2,309,178). Counts: `tools/m1/w-lit-oracle.py DIR <scene> closed`
(`review/closed-<scene>.json`).

**Sponza:** not used. The lead's ruling: Khronos's glTF-Sample-Assets Sponza is under the
"CRYENGINE Limited License Agreement", not an open licence (the lead asks the owner separately).
This record did not fetch that licence.

## Method

### Voxelisation rule (`crates/vx-fixtures/src/voxelize.rs`, `lit.rs`; README "W-LIT")

- **Reader:** glTF 2.0 with one external `.bin`; the default scene; node transforms (matrix or TRS)
  composed parent to child; triangles (mode 4) only; `POSITION` float32 VEC3; u8/u16/u32 or no
  indices; each primitive's material index. Every failure is a typed error (tests include mutation
  tests).
- **Placement:** Y up as in glTF, no rotation; per axis `q_k = 40 · p_k − (F_k − 2)` with `F_k =
  ⌊min over the scene's vertices of 40 · p_k⌋` (2.5 cm voxels; the scene's minimum corner lies in
  voxel 2). The domain is `D_k = ⌊max q_k⌋ + 2` voxels, so the outer voxel layers touch no
  triangle; the extent is `⌈D_k / 64⌉` chunks per axis. Coordinates above 2^50 are refused.
- **Shell (conservative, closed):** a voxel is a shell voxel of a triangle iff the closed triangle
  and the closed voxel cube intersect, by the separating-axis test (3 box axes, the triangle normal,
  9 edge cross products), in f64 in a fixed order with the vertices taken relative to the box
  centre, without fused multiply-add. Touching counts, so a triangle lying in a voxel face plane
  marks the voxels on both sides (exactly: the vertices' offset from the centre on the face axis is
  exact); other contacts within about 2⁻³⁰ voxel of touching may go either way. The first run of
  this record used absolute coordinates, which dropped some face-plane voxels; the review fixed it
  and this record was re-run ("Review"). A shell voxel's material is the **smallest** fixture
  material among the triangles that touch it. The implementation bisects each triangle's voxel box
  and prunes boxes the same test separates (with a 1/64-voxel margin); tests compare it with every
  voxel against every triangle.
- **Solidification:** empty voxels 6-connected to the domain's boundary are outside; every other
  empty voxel is an enclosed cavity and gets the scene's interior material. Open shells are not
  filled (tested on closed and open shells; the fill is compared with a breadth-first fill).
- **Build:** `VoxelWorld::build` through `ColumnGen`, as the other fixtures; the whole pipeline is
  tested voxel by voxel against a brute-force reference on a hand-made glTF and is independent of
  the worker count (`crates/vx-fixtures/tests/w_lit.rs`).

**Material tables** (one fixture material per glTF material; the names are stand-ins for the
provisional ids, what matters is the partition; `materials::PLASTER` = 21 is new for W-LIT):

| scene | glTF material | fixture material | interior material |
|---|---|---|---|
| W-LIT-FORT | 0 `modular_fort_01_wall_1` | 1 stone_a | 1 |
| W-LIT-FORT | 1 `modular_fort_01_trim_1` | 2 stone_b | 1 |
| W-LIT-FORT | 2 `modular_fort_01_plaster_1` | 21 plaster | 1 |
| W-LIT-CLIFF | 0 `coastal_cliff_04` | 1 stone_a | 1 |
| W-LIT-FACADE | 0 `modular_urban_apartments_facade_objects` | 20 steel | 21 |
| W-LIT-FACADE | 1 `modular_urban_apartments_facade_glass` | 14 glass | 21 |
| W-LIT-FACADE | 2 `modular_urban_apartments_facade_trim_01` | 12 concrete | 21 |
| W-LIT-FACADE | 3 `modular_urban_apartments_facade_trim_02` | 3 stone_c | 21 |
| W-LIT-FACADE | 4 `modular_urban_apartments_facade_plaster` | 21 plaster | 21 |

### Measurement (as B-0009)

The harness is B-0009's (`crates/vx-raycast/examples/m1_stage_c`, `--only rep,fmt`): one process
per scene; B-REP-1 and B-FMT-1 measure the world as built. Definitions are B-0009's "Method":

- **Surface voxel:** report 01 Table A's: an occupied voxel with at least one empty 6-neighbour,
  where a neighbour outside the grid counts as empty.
- **T (Table A style):** payload bytes + 4 B per chunk of the extent + per Node chunk 8 + 64 + 64 +
  4 B per non-empty brick. **R (resident):** 8 B per chunk entry + the serialised node blobs.
- **Per column:** bytes / (x · z columns of the **extent**), the harness's (and ME-3's) definition;
  added for W-LIT: per **domain** column (`D_x · D_z`) and per **occupied** column (a column with
  at least one occupied voxel, counted by `surface::occupied_columns`, tested against brute force).
- **Hidden bricks:** non-empty bricks (inline uniform and Uniform-chunk bricks included) without a
  surface voxel, the population of B-0009's "unexposed bricks holding ids".
- **Palette histogram:** distinct materials per payload (mixed) brick, as Table A's palette-size
  row.
- **LOD 0 window:** ring 0 of each PROVISIONAL tier preset around each view's eye, accounting R of
  the ring's chunks inside the extent (Table 4). The views are the harness's box views (`box_*`)
  for worlds without authored views.

### Judged Table A scene, and why

Table A has four scenes (terrain_grass, buildings, rubble, foliage). The verdict uses one per scene
(`worlds.rs` `table_a_scene`); every scene's ratio to all four is printed (Table 2).

- **W-LIT-FORT and W-LIT-FACADE against buildings (1.11 B):** both are built structures (masonry
  blocks and walls; an apartment facade with trim, glass and fittings), the content of Table A's
  buildings scene (houses with 20 cm walls, masonry with a mortar pattern, windows, slabs).
- **W-LIT-CLIFF against terrain_grass (2.94 B):** a cliff is natural ground, and terrain_grass is
  Table A's only natural-ground scene, the row with which 01 and ME-3 size the world's terrain.
  Table A has no rock-face scene, and the cliff lacks what dominates terrain_grass's bytes (solid
  ground with strata, a pebbled dirt layer, grass), so the comparison is between unlike content;
  the ratio to buildings is printed beside it.

### Commands

```text
S=/tmp/claude-0/s/285910156668/scratchpad; R=$S/run0011r  # scratch directories of the run
tools/m1/fetch-w-lit.sh $R/assets
VX_W_LIT_DIR=$R/assets CARGO_BUILD_JOBS=2 cargo test --release -p vx-fixtures --test w_lit \
    -- --ignored --nocapture --test-threads 1
CARGO_BUILD_JOBS=2 cargo build --release -p vx-fixtures --example fixture_stats \
    --example w_lit_review
VX_W_LIT_DIR=$R/assets target/release/examples/fixture_stats <scene> --workers 2 \
    > fixture_stats-<scene>.json                          # one call per scene
VX_W_LIT_DIR=$R/assets target/release/examples/fixture_stats <scene> --workers 0 \
    > fixture_stats-<scene>-workers0.json                 # determinism (sequential)
VX_W_LIT_DIR=$R/assets CARGO_BUILD_JOBS=2 tools/m1/stage-c.sh $R/stage-c \
    --fixtures "W-LIT-FORT W-LIT-CLIFF W-LIT-FACADE" -- --only rep,fmt
(cd $S && python3 -I <worktree>/tools/m1/w-lit-planes.py $R/assets) > w-lit-planes.json
tools/m1/stage-c-fill.py <scene dir> stage-c.log 0 "<note>"   # one call per scene ("Filing")
python3 tools/m1/stage-c-tables.py docs/benchmarks/results/0011-b-rep-lit <section>
# Review checks, per scene (outputs in review/; "Review"):
O=<worktree>/tools/m1/w-lit-oracle.py                     # run from $S, python3 -I
python3 -I $O $R/assets <scene> reader > review/reader-<scene>.json
python3 -I $O $R/assets <scene> closed > review/closed-<scene>.json
python3 -I $O $R/assets <scene> boxes review/<scene>.boxes > review/boxes-<scene>.json
target/release/examples/w_lit_review <scene> --assets $R/assets --boxes review/<scene>.boxes \
    --out $R/dumps/<scene> --face-planes --bfs > review/review-<scene>.json
python3 -I $O $R/assets <scene> check review/<scene>.boxes $R/dumps/<scene> \
    review/review-<scene>.json > review/oracle-<scene>.json
# Before the fix: cbb9d16's tree with this commit's w_lit_review copied in (same public API)
git archive cbb9d16 | tar -x -C $S/review309/old-cbb9d16     # then cp the example, build it there
$S/review309/old-cbb9d16/target/release/examples/w_lit_review <scene> --assets $R/assets \
    --boxes review/<scene>.boxes --out $R/dumps-before/<scene> --face-planes \
    > review/before/review-<scene>.json
python3 -I $O $R/assets <scene> check review/<scene>.boxes $R/dumps-before/<scene> \
    review/before/review-<scene>.json > review/before/oracle-<scene>.json
# Second review (outputs in second-review/; A=$S/w-lit-assets, Q=$S/run0011s; commit b574a98):
tools/m1/fetch-w-lit.sh $A
VX_W_LIT_DIR=$A CARGO_BUILD_JOBS=2 cargo test --release -p vx-fixtures --test w_lit \
    -- --ignored --nocapture --test-threads 1
CARGO_BUILD_JOBS=2 cargo build --release -p vx-fixtures --example fixture_stats
target/release/examples/fixture_stats <scene> --assets $A --offset <o>,<o>,<o> --workers 2 \
    --surface > fixture_stats-<scene>-offset<o>.json      # o = 0 and 0.5, per scene
(cd $S && python3 -I <worktree>/tools/m1/w-lit-planes.py $A 0.5) > w-lit-planes-offset0.5.json
(cd $S && python3 -I $O $A <scene> reader) > $Q/reader-<scene>.json   # then cmp with review/
python3 -I tools/m1/w-lit-offset.py $Q > offset-table.md                # Table 8
CARGO_BUILD_JOBS=2 cargo test -p vx-fixtures --test gltf_crosscheck  # in cargo test --workspace
```

The driver script of this run (`$S/review309/scripts/run0011r.sh`, not committed) ran these in
order and recorded each review process's peak RSS (`review-rss.txt`: per scene, first this
commit's `w_lit_review`, then the before-fix one). The second review's driver
(`$S/scripts0011s/run0011s.sh`, not committed) ran its block in order and recorded the reader
processes' peak RSS (`second-review/reader-rss.txt`: fort, cliff, facade).

Sections: `lit`, `rep`, `rep-materials`, `window`, `fmt`, `fmt-delta`, `fmt-storage`, `env`. The
big-fixture lock was not needed: no process exceeded 2 GB (the largest, the review's breadth-first
check on the fort, peaked at 1,299,788 kB; the goldens test process at 746,287,104 B; Table 7 has
the harness's).

## Results

### Table 1: the scenes (assets, voxelisation, counts)

| scene | asset (authors) | file | bytes | SHA-256 (checked at load) |
|---|---|---|---|---|
| W-LIT-FORT | `modular_fort_01` (Rico Cilliers) | `modular_fort_01_1k.gltf` | 71,433 | `829ac97d4c5c5672d3055d772e0ef4b545ad93cb4b639296f34e3ddf04cf9faf` |
| W-LIT-FORT | `modular_fort_01` (Rico Cilliers) | `modular_fort_01.bin` | 1,288,144 | `de86e71af4cd5b37006914a8e7ae7de59b245b73364317f1886285a6aa797f57` |
| W-LIT-CLIFF | `coastal_cliff_04` (Rob Tuytel (photography, processing), Rico Cilliers (cleanup)) | `coastal_cliff_04_1k.gltf` | 2,828 | `645cadf494f60e247434451af6a88291d3be3019aa0973d635596810b0fe2d11` |
| W-LIT-CLIFF | `coastal_cliff_04` (Rob Tuytel (photography, processing), Rico Cilliers (cleanup)) | `coastal_cliff_04.bin` | 43,704,136 | `f7c3a18acc848552b91b0de931ba8439d5f2a8849bd0d4ac718878aa4a90abcf` |
| W-LIT-FACADE | `modular_urban_apartments_facade` (James Ray Cock) | `modular_urban_apartments_facade_1k.gltf` | 270,799 | `1a5a17dffd27fb9e1236dea7e51c4e0393a9d88ed0885a0621e67a37f80b27eb` |
| W-LIT-FACADE | `modular_urban_apartments_facade` (James Ray Cock) | `modular_urban_apartments_facade.bin` | 8,168,772 | `f041e71b6bd31864f20dd64d3a82519454a603c300686161e0349ff44f838bf2` |

| scene | triangles | bounds (m) | shift (voxels) | domain (voxels) | shell voxels | interior voxels | occupied voxels |
|---|---|---|---|---|---|---|---|
| W-LIT-FORT | 28,218 | 42.67 x 13.67 x 71.38 | 398, -9, -1362 | 1,710 x 551 x 2,859 | 10,442,238 | 27,850,890 | 38,293,128 |
| W-LIT-CLIFF | 1,537,926 | 86.77 x 11.00 x 24.25 | -1900, -28, -364 | 3,475 x 444 x 974 | 5,813,640 | 30 | 5,813,670 |
| W-LIT-FACADE | 270,045 | 51.53 x 17.00 x 6.67 | -984, -82, -252 | 2,066 x 684 x 271 | 1,907,949 | 88,246 | 1,996,195 |

Triangle area in axis-aligned planes that lie exactly on a voxel face after placement, where the
closed-box rule makes a zero-thickness plane 2 voxels thick (`w-lit-planes.json`, the diagnostic
`tools/m1/w-lit-planes.py`; values as written there):

| scene | triangles | triangle area (m²) | in an axis-aligned plane (m²) | on a voxel face (m²) | share on a voxel face |
|---|---|---|---|---|---|
| W-LIT-FORT | 28,218 | 6,138.052 | 1,839.104 | 181.607 | 0.0296 |
| W-LIT-CLIFF | 1,537,926 | 2,598.931 | 0.0 | 0.0 | 0.0 |
| W-LIT-FACADE | 270,045 | 928.844 | 550.12 | 227.35 | 0.2448 |

### Table 2: B-REP-LIT per scene: surface voxels, T and R, ratios to Table A, verdicts

| scene | surface voxels | non-empty bricks | hidden bricks (share) | payload bricks | T B / surface voxel | R B / surface voxel | columns: extent / domain / occupied | T B / column: extent / domain / occupied | R B / column: extent / domain / occupied |
|---|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | 9,976,662 | 191,851 | 37,177 (0.194) | 155,534 | 1.347 | 1.548 | 4,976,640 / 4,888,890 / 1,308,178 | 2.70 / 2.75 / 10.27 | 3.10 / 3.16 / 11.81 |
| W-LIT-CLIFF | 5,657,182 | 88,888 | 0 (0.000) | 88,888 | 1.230 | 1.425 | 3,604,480 / 3,384,650 / 2,116,304 | 1.93 / 2.06 / 3.29 | 2.24 / 2.38 / 3.81 |
| W-LIT-FACADE | 1,836,763 | 23,478 | 17 (0.001) | 23,467 | 1.066 | 1.223 | 675,840 / 559,886 / 46,757 | 2.90 / 3.50 / 41.87 | 3.32 / 4.01 / 48.05 |

| scene | Table A scene (B/surf) | T B/surf | ratio | within 1.5x both ways | ratio to buildings (1.11) | surface voxels / non-empty brick | surface voxels / occupied column | mean payload B / payload brick |
|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | buildings (1.11) | 1.347 | 1.214 | true | 1.214 | 52.00 | 7.63 | 79.27 |
| W-LIT-CLIFF | terrain_grass (2.94) | 1.230 | 0.418 | false | 1.108 | 63.64 | 2.67 | 72.00 |
| W-LIT-FACADE | buildings (1.11) | 1.066 | 0.960 | true | 0.960 | 78.23 | 39.28 | 75.90 |

| fixture | surface voxels (outside empty) / (outside solid) | chunks empty / uniform / node | non-empty bricks | node uniform / full mixed / partial bricks | raw-mode bricks | payload bytes | node blob bytes |
|---|---|---|---|---|---|---|---|
| W-LIT-FORT | 9,976,662 / 9,976,662 | 8,735 / 0 / 2,200 | 191,851 | 36,317 / 2,799 / 152,735 | 0 | 12,328,428 | 15,357,856 |
| W-LIT-CLIFF | 5,657,182 / 5,657,182 | 4,856 / 0 / 1,304 | 88,888 | 0 / 0 / 88,888 | 0 | 6,399,936 | 8,014,944 |
| W-LIT-FACADE | 1,836,763 / 1,836,763 | 1,262 / 0 / 553 | 23,478 | 11 / 17 / 23,450 | 0 | 1,781,136 | 2,232,240 |

| fixture | accounting | bytes | B / surface voxel | B / column | KiB / m² | B / non-empty brick | mean payload B / payload brick |
|---|---|---|---|---|---|---|---|
| W-LIT-FORT | T (Table A style) | 13,438,772 | 1.347 | 2.70 | 4.22 | 70.05 | 79.27 |
| W-LIT-FORT | R (resident) | 15,445,336 | 1.548 | 3.10 | 4.85 | 80.51 | - |
| W-LIT-CLIFF | T (Table A style) | 6,957,472 | 1.230 | 1.93 | 3.02 | 78.27 | 72.00 |
| W-LIT-CLIFF | R (resident) | 8,064,224 | 1.425 | 2.24 | 3.50 | 90.72 | - |
| W-LIT-FACADE | T (Table A style) | 1,957,516 | 1.066 | 2.90 | 4.53 | 83.38 | 75.90 |
| W-LIT-FACADE | R (resident) | 2,246,760 | 1.223 | 3.32 | 5.19 | 95.70 | - |

| fixture | Table A scene | Table A B/surf | T B/surf | ratio | Table A KiB/m² (printed "KB") | Table A B/col (KiB x 1024 / 1600) | T B/col | ratio |
|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | terrain_grass | 2.94 | 1.347 | 0.458 | 24.5 | 15.68 | 2.70 | 0.172 |
| W-LIT-FORT | buildings | 1.11 | 1.347 | 1.214 | 11.3 | 7.23 | 2.70 | 0.373 |
| W-LIT-FORT | rubble | 1.74 | 1.347 | 0.774 | 14.8 | 9.47 | 2.70 | 0.285 |
| W-LIT-FORT | foliage | 1.72 | 1.347 | 0.783 | 20.3 | 12.99 | 2.70 | 0.208 |
| W-LIT-CLIFF | terrain_grass | 2.94 | 1.230 | 0.418 | 24.5 | 15.68 | 1.93 | 0.123 |
| W-LIT-CLIFF | buildings | 1.11 | 1.230 | 1.108 | 11.3 | 7.23 | 1.93 | 0.267 |
| W-LIT-CLIFF | rubble | 1.74 | 1.230 | 0.707 | 14.8 | 9.47 | 1.93 | 0.204 |
| W-LIT-CLIFF | foliage | 1.72 | 1.230 | 0.715 | 20.3 | 12.99 | 1.93 | 0.149 |
| W-LIT-FACADE | terrain_grass | 2.94 | 1.066 | 0.362 | 24.5 | 15.68 | 2.90 | 0.185 |
| W-LIT-FACADE | buildings | 1.11 | 1.066 | 0.960 | 11.3 | 7.23 | 2.90 | 0.401 |
| W-LIT-FACADE | rubble | 1.74 | 1.066 | 0.612 | 14.8 | 9.47 | 2.90 | 0.306 |
| W-LIT-FACADE | foliage | 1.72 | 1.066 | 0.620 | 20.3 | 12.99 | 2.90 | 0.223 |

| fixture | criterion | verdict | value | rule |
|---|---|---|---|---|
| W-LIT-FORT | table_a_1_5x | pass | measured_t_b_per_surf 1.347, ratio 1.214, scene buildings, table_a_b_per_surf 1.110 | B-REP-1: T bytes per surface voxel within 1.5x of report 01 Table A (B8P palette, rank-compacted indices) |
| W-LIT-FORT | me3_bytes_per_surface_voxel | pass | 1.548 | ACCEPTANCE ME-3: <= 3.0 B per surface voxel (resident accounting R) |
| W-LIT-FORT | me3_bytes_per_column | pass | 3.104 | ACCEPTANCE ME-3: <= 16 B per 2.5 cm column (resident accounting R) |
| W-LIT-CLIFF | table_a_1_5x | pass | measured_t_b_per_surf 1.230, ratio 0.418, scene terrain_grass, table_a_b_per_surf 2.940 | B-REP-1: T bytes per surface voxel within 1.5x of report 01 Table A (B8P palette, rank-compacted indices) |
| W-LIT-CLIFF | me3_bytes_per_surface_voxel | pass | 1.425 | ACCEPTANCE ME-3: <= 3.0 B per surface voxel (resident accounting R) |
| W-LIT-CLIFF | me3_bytes_per_column | pass | 2.237 | ACCEPTANCE ME-3: <= 16 B per 2.5 cm column (resident accounting R) |
| W-LIT-FACADE | table_a_1_5x | pass | measured_t_b_per_surf 1.066, ratio 0.960, scene buildings, table_a_b_per_surf 1.110 | B-REP-1: T bytes per surface voxel within 1.5x of report 01 Table A (B8P palette, rank-compacted indices) |
| W-LIT-FACADE | me3_bytes_per_surface_voxel | pass | 1.223 | ACCEPTANCE ME-3: <= 3.0 B per surface voxel (resident accounting R) |
| W-LIT-FACADE | me3_bytes_per_column | pass | 3.324 | ACCEPTANCE ME-3: <= 16 B per 2.5 cm column (resident accounting R) |

The harness's `table_a_1_5x` is one-sided (a pass below Table A); the "within 1.5x both ways" column
reads c-skep M2's rule. The ME-3 column verdicts use extent columns (see "Verdict").

### Table 3: palette histogram (distinct non-empty materials per brick)

| scene | payload bricks by distinct materials | 1 | 2 | 3 | 4 |
|---|---|---|---|---|---|
| W-LIT-FORT | 155,534 | 119,963 (0.771) | 35,413 (0.228) | 158 (0.001) | 0 (0.000) |
| W-LIT-CLIFF | 88,888 | 88,888 (1.000) | 0 (0.000) | 0 (0.000) | 0 (0.000) |
| W-LIT-FACADE | 23,467 | 19,061 (0.812) | 4,189 (0.179) | 171 (0.007) | 46 (0.002) |

| fixture | histogram | 1 | 2 | 3-4 | 5-8 | 9-16 | 17-255 | 256+ |
|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | payload (mixed) bricks | 119,963 | 35,413 | 158 | 0 | 0 | 0 | 0 |
| W-LIT-FORT | all non-empty bricks | 156,280 | 35,413 | 158 | 0 | 0 | 0 | 0 |
| W-LIT-CLIFF | payload (mixed) bricks | 88,888 | 0 | 0 | 0 | 0 | 0 | 0 |
| W-LIT-CLIFF | all non-empty bricks | 88,888 | 0 | 0 | 0 | 0 | 0 | 0 |
| W-LIT-FACADE | payload (mixed) bricks | 19,061 | 4,189 | 217 | 0 | 0 | 0 | 0 |
| W-LIT-FACADE | all non-empty bricks | 19,072 | 4,189 | 217 | 0 | 0 | 0 | 0 |

### Table 4: LOD 0 window (render ring 0 per tier preset) and the simulation window (context)

No ring lies inside its scene's extent (every extent is at most 11 chunks tall, ring 0 at least 49),
so the window bytes are those of the scene's chunks inside the ring, not of a filled window.

| fixture | tier preset | R (chunks) | eye | ring chunks in extent / ring chunks | ring inside extent | node chunks | R bytes (MiB) | R B / column | ÷ 9.47 (05, N1 on) | ÷ 16.9 (05, N1 off) | report 05 VRAM LOD 0 (MB) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | LOW | 24 | box_grazing_1.7m | 10,530 / 117,649 | false | 2,156 | 15,154,336 (14.45) | 3.16 | 0.334 | 0.187 | 56.0 |
| W-LIT-FORT | LOW | 24 | box_down45 | 10,935 / 117,649 | false | 2,200 | 15,445,336 (14.73) | 3.10 | 0.328 | 0.184 | 56.0 |
| W-LIT-FORT | LOW | 24 | box_aerial | 7,047 / 117,649 | false | 1,512 | 10,856,328 (10.35) | 3.39 | 0.357 | 0.200 | 56.0 |
| W-LIT-FORT | LOW | 24 | box_level | 10,935 / 117,649 | false | 2,200 | 15,445,336 (14.73) | 3.10 | 0.328 | 0.184 | 56.0 |
| W-LIT-FORT | MID | 45 | box_grazing_1.7m | 10,935 / 753,571 | false | 2,200 | 15,445,336 (14.73) | 3.10 | 0.328 | 0.184 | 225.0 |
| W-LIT-FORT | MID | 45 | box_down45 | 10,935 / 753,571 | false | 2,200 | 15,445,336 (14.73) | 3.10 | 0.328 | 0.184 | 225.0 |
| W-LIT-FORT | MID | 45 | box_aerial | 10,935 / 753,571 | false | 2,200 | 15,445,336 (14.73) | 3.10 | 0.328 | 0.184 | 225.0 |
| W-LIT-FORT | MID | 45 | box_level | 10,935 / 753,571 | false | 2,200 | 15,445,336 (14.73) | 3.10 | 0.328 | 0.184 | 225.0 |
| W-LIT-FORT | HIGH | 88 | box_grazing_1.7m | 10,935 / 5,545,233 | false | 2,200 | 15,445,336 (14.73) | 3.10 | 0.328 | 0.184 | 901.0 |
| W-LIT-FORT | HIGH | 88 | box_down45 | 10,935 / 5,545,233 | false | 2,200 | 15,445,336 (14.73) | 3.10 | 0.328 | 0.184 | 901.0 |
| W-LIT-FORT | HIGH | 88 | box_aerial | 10,935 / 5,545,233 | false | 2,200 | 15,445,336 (14.73) | 3.10 | 0.328 | 0.184 | 901.0 |
| W-LIT-FORT | HIGH | 88 | box_level | 10,935 / 5,545,233 | false | 2,200 | 15,445,336 (14.73) | 3.10 | 0.328 | 0.184 | 901.0 |
| W-LIT-CLIFF | LOW | 24 | box_grazing_1.7m | 3,136 / 117,649 | false | 599 | 3,697,024 (3.53) | 2.01 | 0.213 | 0.119 | 56.0 |
| W-LIT-CLIFF | LOW | 24 | box_down45 | 5,488 / 117,649 | false | 1,212 | 7,593,344 (7.24) | 2.36 | 0.250 | 0.140 | 56.0 |
| W-LIT-CLIFF | LOW | 24 | box_aerial | 3,360 / 117,649 | false | 666 | 4,050,272 (3.86) | 2.06 | 0.218 | 0.122 | 56.0 |
| W-LIT-CLIFF | LOW | 24 | box_level | 5,488 / 117,649 | false | 1,212 | 7,593,344 (7.24) | 2.36 | 0.250 | 0.140 | 56.0 |
| W-LIT-CLIFF | MID | 45 | box_grazing_1.7m | 5,488 / 753,571 | false | 1,193 | 7,416,912 (7.07) | 2.31 | 0.244 | 0.137 | 225.0 |
| W-LIT-CLIFF | MID | 45 | box_down45 | 6,160 / 753,571 | false | 1,304 | 8,064,224 (7.69) | 2.24 | 0.236 | 0.132 | 225.0 |
| W-LIT-CLIFF | MID | 45 | box_aerial | 5,712 / 753,571 | false | 1,243 | 7,742,816 (7.38) | 2.32 | 0.245 | 0.137 | 225.0 |
| W-LIT-CLIFF | MID | 45 | box_level | 6,160 / 753,571 | false | 1,304 | 8,064,224 (7.69) | 2.24 | 0.236 | 0.132 | 225.0 |
| W-LIT-CLIFF | HIGH | 88 | box_grazing_1.7m | 6,160 / 5,545,233 | false | 1,304 | 8,064,224 (7.69) | 2.24 | 0.236 | 0.132 | 901.0 |
| W-LIT-CLIFF | HIGH | 88 | box_down45 | 6,160 / 5,545,233 | false | 1,304 | 8,064,224 (7.69) | 2.24 | 0.236 | 0.132 | 901.0 |
| W-LIT-CLIFF | HIGH | 88 | box_aerial | 6,160 / 5,545,233 | false | 1,304 | 8,064,224 (7.69) | 2.24 | 0.236 | 0.132 | 901.0 |
| W-LIT-CLIFF | HIGH | 88 | box_level | 6,160 / 5,545,233 | false | 1,304 | 8,064,224 (7.69) | 2.24 | 0.236 | 0.132 | 901.0 |
| W-LIT-FACADE | LOW | 24 | box_grazing_1.7m | 1,485 / 117,649 | false | 356 | 1,458,360 (1.39) | 2.64 | 0.278 | 0.156 | 56.0 |
| W-LIT-FACADE | LOW | 24 | box_down45 | 1,815 / 117,649 | false | 553 | 2,246,760 (2.14) | 3.32 | 0.351 | 0.197 | 56.0 |
| W-LIT-FACADE | LOW | 24 | box_aerial | 1,540 / 117,649 | false | 387 | 1,516,992 (1.45) | 2.65 | 0.279 | 0.157 | 56.0 |
| W-LIT-FACADE | LOW | 24 | box_level | 1,815 / 117,649 | false | 553 | 2,246,760 (2.14) | 3.32 | 0.351 | 0.197 | 56.0 |
| W-LIT-FACADE | MID | 45 | box_grazing_1.7m | 1,815 / 753,571 | false | 553 | 2,246,760 (2.14) | 3.32 | 0.351 | 0.197 | 225.0 |
| W-LIT-FACADE | MID | 45 | box_down45 | 1,815 / 753,571 | false | 553 | 2,246,760 (2.14) | 3.32 | 0.351 | 0.197 | 225.0 |
| W-LIT-FACADE | MID | 45 | box_aerial | 1,815 / 753,571 | false | 553 | 2,246,760 (2.14) | 3.32 | 0.351 | 0.197 | 225.0 |
| W-LIT-FACADE | MID | 45 | box_level | 1,815 / 753,571 | false | 553 | 2,246,760 (2.14) | 3.32 | 0.351 | 0.197 | 225.0 |
| W-LIT-FACADE | HIGH | 88 | box_grazing_1.7m | 1,815 / 5,545,233 | false | 553 | 2,246,760 (2.14) | 3.32 | 0.351 | 0.197 | 901.0 |
| W-LIT-FACADE | HIGH | 88 | box_down45 | 1,815 / 5,545,233 | false | 553 | 2,246,760 (2.14) | 3.32 | 0.351 | 0.197 | 901.0 |
| W-LIT-FACADE | HIGH | 88 | box_aerial | 1,815 / 5,545,233 | false | 553 | 2,246,760 (2.14) | 3.32 | 0.351 | 0.197 | 901.0 |
| W-LIT-FACADE | HIGH | 88 | box_level | 1,815 / 5,545,233 | false | 553 | 2,246,760 (2.14) | 3.32 | 0.351 | 0.197 | 901.0 |

| fixture | focus | focus x, z | chunks | node chunks | R bytes (MiB) |
|---|---|---|---|---|---|
| W-LIT-FORT | extent_centre | 863, 1439 | 10,935 | 2,200 | 15,445,336 (14.73) |
| W-LIT-FORT | box_grazing_1.7m | 107, 1439 | 10,935 | 2,200 | 15,445,336 (14.73) |
| W-LIT-FORT | box_down45 | 863, 1439 | 10,935 | 2,200 | 15,445,336 (14.73) |
| W-LIT-FORT | box_aerial | 172, 287 | 8,505 | 1,751 | 12,373,592 (11.80) |
| W-LIT-FORT | box_level | 863, 1439 | 10,935 | 2,200 | 15,445,336 (14.73) |
| W-LIT-CLIFF | extent_centre | 1759, 511 | 6,160 | 1,304 | 8,064,224 (7.69) |
| W-LIT-CLIFF | box_grazing_1.7m | 219, 511 | 3,808 | 790 | 4,774,384 (4.55) |
| W-LIT-CLIFF | box_down45 | 1759, 511 | 6,160 | 1,304 | 8,064,224 (7.69) |
| W-LIT-CLIFF | box_aerial | 351, 102 | 4,032 | 842 | 5,098,352 (4.86) |
| W-LIT-CLIFF | box_level | 1759, 511 | 6,160 | 1,304 | 8,064,224 (7.69) |
| W-LIT-FACADE | extent_centre | 1055, 159 | 1,815 | 553 | 2,246,760 (2.14) |
| W-LIT-FACADE | box_grazing_1.7m | 131, 159 | 1,815 | 553 | 2,246,760 (2.14) |
| W-LIT-FACADE | box_down45 | 1055, 159 | 1,815 | 553 | 2,246,760 (2.14) |
| W-LIT-FACADE | box_aerial | 211, 31 | 1,815 | 553 | 2,246,760 (2.14) |
| W-LIT-FACADE | box_level | 1055, 159 | 1,815 | 553 | 2,246,760 (2.14) |

### Table 5: comparison with B-0009's fixtures (arithmetic on the two records' counters)

| world | T B / surface voxel | surface voxels / non-empty brick | hidden-brick share | mean payload B / payload brick |
|---|---|---|---|---|
| W-LIT-FORT | 1.347 | 52.00 | 0.194 | 79.27 |
| W-LIT-CLIFF | 1.230 | 63.64 | 0.000 | 72.00 |
| W-LIT-FACADE | 1.066 | 78.23 | 0.001 | 75.90 |
| W-TG (B-0009) | 3.657 | 13.35 | 0.818 | 99.80 |
| W-RUB-M1 (B-0009) | 3.512 | 14.07 | 0.814 | 100.49 |
| W-CITY (B-0009) | 2.290 | 25.48 | 0.662 | 100.08 |
| W-TG-L (B-0009) | 4.769 | 9.68 | 0.846 | 97.86 |

B-0009's hidden-brick shares are its `unexposed_bricks_holding_ids` over its non-empty bricks
(`b_id_1.json`, `b_rep_1.json` in `results/0007-0009-m1-stage-c/`). Ratios: fort / W-CITY 0.588,
facade / W-CITY 0.465, cliff / W-TG 0.336 (T per surface voxel). For scale, Table A's supporting
counts give about 66 surface voxels per non-empty brick for its buildings scene (6.83 M surface
voxels over 72k mixed + 32k uniform bricks) and about 19.5 for terrain_grass (5.59 M over 148k +
139k); these are derived from rounded counts.

## Results: B-FMT-1 (M1 form)

### Table 6: each aid against off (960 × 544, four box views pooled), and storage checks

| fixture | config | pool bytes Δ vs off | primary steps mean (Δ) | primary eff (util) | primary B / ray | primary loads / ray | sun eff | sun B / cast ray | hit mismatches vs off |
|---|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | off | 0 | 13.485 (+0.000) | 18.22 (0.740) | 16.532 | 21.76 | 5.68 | 22.199 | 0 |
| W-LIT-FORT | cell_mask_in_blocks | 209,728 | 13.713 (+0.228) | 18.88 (0.726) | 16.866 | 22.70 | 6.77 | 22.759 | 0 |
| W-LIT-FORT | cell_mask_replacing_blocks | 209,728 | 13.152 (-0.333) | 17.42 (0.755) | 15.525 | 21.82 | 5.66 | 21.169 | 0 |
| W-LIT-FORT | exposed_only_compaction | 0 | 13.485 (+0.000) | 18.22 (0.740) | 16.532 | 21.76 | 5.68 | 22.199 | 0 |
| W-LIT-FORT | brick_summary_n5 | 147,952 | 13.485 (+0.000) | 18.22 (0.740) | 16.413 | 21.76 | 5.68 | 21.936 | 0 |
| W-LIT-FORT | occ_aligned_8 | 147,952 | 13.485 (+0.000) | 18.22 (0.740) | 16.413 | 21.76 | 5.68 | 21.936 | 0 |
| W-LIT-FORT | node_masks_interleaved | 0 | 13.485 (+0.000) | 18.22 (0.740) | 17.050 | 21.76 | 5.68 | 22.394 | 0 |
| W-LIT-CLIFF | off | 0 | 19.436 (+0.000) | 24.59 (0.790) | 18.138 | 32.97 | 14.16 | 24.503 | 0 |
| W-LIT-CLIFF | cell_mask_in_blocks | 0 | 19.487 (+0.050) | 25.10 (0.776) | 18.387 | 34.32 | 15.09 | 25.130 | 0 |
| W-LIT-CLIFF | cell_mask_replacing_blocks | 0 | 19.022 (-0.415) | 23.71 (0.802) | 16.360 | 32.74 | 13.24 | 21.630 | 0 |
| W-LIT-CLIFF | exposed_only_compaction | 0 | 19.436 (+0.000) | 24.59 (0.790) | 18.138 | 32.97 | 14.16 | 24.503 | 0 |
| W-LIT-CLIFF | brick_summary_n5 | 0 | 19.436 (+0.000) | 24.59 (0.790) | 17.931 | 32.97 | 14.16 | 24.201 | 0 |
| W-LIT-CLIFF | occ_aligned_8 | 0 | 19.436 (+0.000) | 24.59 (0.790) | 17.931 | 32.97 | 14.16 | 24.201 | 0 |
| W-LIT-CLIFF | node_masks_interleaved | 0 | 19.436 (+0.000) | 24.59 (0.790) | 19.073 | 32.97 | 14.16 | 24.830 | 0 |
| W-LIT-FACADE | off | 0 | 13.465 (+0.000) | 16.90 (0.797) | 10.875 | 24.23 | 3.28 | 19.888 | 0 |
| W-LIT-FACADE | cell_mask_in_blocks | 30,816 | 13.426 (-0.039) | 16.90 (0.794) | 11.326 | 24.86 | 3.75 | 20.597 | 0 |
| W-LIT-FACADE | cell_mask_replacing_blocks | 30,816 | 13.214 (-0.251) | 16.17 (0.817) | 10.425 | 24.06 | 3.14 | 19.335 | 0 |
| W-LIT-FACADE | exposed_only_compaction | 0 | 13.465 (+0.000) | 16.90 (0.797) | 10.875 | 24.23 | 3.28 | 19.888 | 0 |
| W-LIT-FACADE | brick_summary_n5 | 15,888 | 13.465 (+0.000) | 16.90 (0.797) | 10.944 | 24.23 | 3.28 | 19.689 | 0 |
| W-LIT-FACADE | occ_aligned_8 | 15,888 | 13.465 (+0.000) | 16.90 (0.797) | 10.944 | 24.23 | 3.28 | 19.689 | 0 |
| W-LIT-FACADE | node_masks_interleaved | 0 | 13.465 (+0.000) | 16.90 (0.797) | 12.018 | 24.23 | 3.28 | 20.413 | 0 |

| fixture | config | pool bytes Δ (%) | primary B / ray Δ | primary eff Δ (%) | primary mean steps Δ | sun B / cast ray Δ | sun eff Δ (%) |
|---|---|---|---|---|---|---|---|
| W-LIT-FORT | cell_mask_in_blocks | +209,728 (+1.36) | +0.334 | +0.659 (+3.62) | +0.228 | +0.560 | +1.083 (+19.05) |
| W-LIT-FORT | cell_mask_replacing_blocks | +209,728 (+1.36) | -1.007 | -0.806 (-4.42) | -0.333 | -1.030 | -0.028 (-0.50) |
| W-LIT-FORT | exposed_only_compaction | +0 (+0.00) | +0.000 | +0.000 (+0.00) | +0.000 | +0.000 | +0.000 (+0.00) |
| W-LIT-FORT | brick_summary_n5 | +147,952 (+0.96) | -0.119 | +0.000 (+0.00) | +0.000 | -0.263 | +0.000 (+0.00) |
| W-LIT-FORT | occ_aligned_8 | +147,952 (+0.96) | -0.119 | +0.000 (+0.00) | +0.000 | -0.263 | +0.000 (+0.00) |
| W-LIT-FORT | node_masks_interleaved | +0 (+0.00) | +0.517 | +0.000 (+0.00) | +0.000 | +0.195 | +0.000 (+0.00) |
| W-LIT-CLIFF | cell_mask_in_blocks | +0 (+0.00) | +0.250 | +0.507 (+2.06) | +0.050 | +0.627 | +0.931 (+6.57) |
| W-LIT-CLIFF | cell_mask_replacing_blocks | +0 (+0.00) | -1.778 | -0.880 (-3.58) | -0.415 | -2.873 | -0.920 (-6.50) |
| W-LIT-CLIFF | exposed_only_compaction | +0 (+0.00) | +0.000 | +0.000 (+0.00) | +0.000 | +0.000 | +0.000 (+0.00) |
| W-LIT-CLIFF | brick_summary_n5 | +0 (+0.00) | -0.207 | +0.000 (+0.00) | +0.000 | -0.302 | +0.000 (+0.00) |
| W-LIT-CLIFF | occ_aligned_8 | +0 (+0.00) | -0.207 | +0.000 (+0.00) | +0.000 | -0.302 | +0.000 (+0.00) |
| W-LIT-CLIFF | node_masks_interleaved | +0 (+0.00) | +0.935 | +0.000 (+0.00) | +0.000 | +0.327 | +0.000 (+0.00) |
| W-LIT-FACADE | cell_mask_in_blocks | +30,816 (+1.37) | +0.450 | +0.003 (+0.02) | -0.039 | +0.709 | +0.463 (+14.09) |
| W-LIT-FACADE | cell_mask_replacing_blocks | +30,816 (+1.37) | -0.450 | -0.725 (-4.29) | -0.251 | -0.553 | -0.149 (-4.53) |
| W-LIT-FACADE | exposed_only_compaction | +0 (+0.00) | +0.000 | +0.000 (+0.00) | +0.000 | +0.000 | +0.000 (+0.00) |
| W-LIT-FACADE | brick_summary_n5 | +15,888 (+0.71) | +0.069 | +0.000 (+0.00) | +0.000 | -0.199 | +0.000 (+0.00) |
| W-LIT-FACADE | occ_aligned_8 | +15,888 (+0.71) | +0.069 | +0.000 (+0.00) | +0.000 | -0.199 | +0.000 (+0.00) |
| W-LIT-FACADE | node_masks_interleaved | +0 (+0.00) | +1.142 | +0.000 (+0.00) | +0.000 | +0.524 | +0.000 (+0.00) |

| fixture | primary rays | sun rays cast | base walk == mode B (rays checked; mismatches) | modelled base layout == blobs (mismatching nodes) | payload bricks | payload bytes | cell mask raw B | brick summary raw B | exposed-only bricks chosen | exposed-only raw Δ B | verdict |
|---|---|---|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | 2,088,960 | 921,254 | 3,010,214; 0 | 0 | 155,534 | 12,328,428 | 1,244,272 | 622,136 | 0 | 0 | pass |
| W-LIT-CLIFF | 2,088,960 | 1,020,353 | 3,109,313; 0 | 0 | 88,888 | 6,399,936 | 711,104 | 355,552 | 0 | 0 | pass |
| W-LIT-FACADE | 2,088,960 | 415,813 | 2,504,773; 0 | 0 | 23,467 | 1,781,136 | 187,736 | 93,868 | 0 | 0 | pass |

| fixture | pool bytes: base | pool bytes: cell_mask | pool bytes: brick_summary | pool bytes: exposed_only |
|---|---|---|---|---|
| W-LIT-FORT | 15,445,344 | 15,655,072 | 15,593,296 | 15,445,344 |
| W-LIT-CLIFF | 8,064,224 | 8,064,224 | 8,064,224 | 8,064,224 |
| W-LIT-FACADE | 2,246,768 | 2,277,584 | 2,262,656 | 2,246,768 |

The cell mask costs 0 pool bytes on the cliff: every cliff payload is 72 B, which the blob pads to
80 B (16-byte granules per payload, `fmt.rs` `node_layout`), and 72 + 8 = 80 (raw bytes 711,104;
pool unchanged).

## Run environment

### Table 7: records (wall and CPU seconds are context, not results)

| fixture | record | start (UTC) | end (UTC) | 1-min load start / end | steal ticks | timing status | wall s | CPU s | git commit | dirty |
|---|---|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | world | 2026-12-16T12:46:44Z | 2026-12-16T12:47:10Z | 14.39 / 13.9 | 54 | not measured | 26.4 | 17.1 | 584cfa3fa013 | false |
| W-LIT-FORT | surface_pass | 2026-12-16T12:47:10Z | 2026-12-16T12:47:10Z | 13.9 / 13.9 | 1 | not measured | 0.3 | 0.2 | 584cfa3fa013 | false |
| W-LIT-FORT | b_rep_1 | 2026-12-16T12:47:10Z | 2026-12-16T12:47:10Z | 13.9 / 13.9 | 0 | not measured | 0.1 | 0.1 | 584cfa3fa013 | false |
| W-LIT-FORT | b_fmt_1 | 2026-12-16T12:47:10Z | 2026-12-16T12:48:20Z | 13.9 / 11.06 | 137 | not measured | 69.8 | 56.4 | 584cfa3fa013 | false |
| W-LIT-CLIFF | world | 2026-12-16T12:48:20Z | 2026-12-16T12:48:36Z | 11.06 / 10.34 | 57 | not measured | 16.0 | 14.5 | 584cfa3fa013 | false |
| W-LIT-CLIFF | surface_pass | 2026-12-16T12:48:36Z | 2026-12-16T12:48:36Z | 10.34 / 10.34 | 0 | not measured | 0.1 | 0.1 | 584cfa3fa013 | false |
| W-LIT-CLIFF | b_rep_1 | 2026-12-16T12:48:36Z | 2026-12-16T12:48:36Z | 10.34 / 10.34 | 0 | not measured | 0.0 | 0.0 | 584cfa3fa013 | false |
| W-LIT-CLIFF | b_fmt_1 | 2026-12-16T12:48:36Z | 2026-12-16T12:49:40Z | 10.34 / 10.91 | 250 | not measured | 63.5 | 73.9 | 584cfa3fa013 | false |
| W-LIT-FACADE | world | 2026-12-16T12:49:40Z | 2026-12-16T12:49:44Z | 10.91 / 10.84 | 23 | not measured | 4.4 | 2.8 | 584cfa3fa013 | false |
| W-LIT-FACADE | surface_pass | 2026-12-16T12:49:44Z | 2026-12-16T12:49:44Z | 10.84 / 10.84 | 0 | not measured | 0.0 | 0.0 | 584cfa3fa013 | false |
| W-LIT-FACADE | b_rep_1 | 2026-12-16T12:49:44Z | 2026-12-16T12:49:44Z | 10.84 / 10.84 | 0 | not measured | 0.0 | 0.0 | 584cfa3fa013 | false |
| W-LIT-FACADE | b_fmt_1 | 2026-12-16T12:49:44Z | 2026-12-16T12:50:28Z | 10.84 / 10.86 | 206 | not measured | 43.2 | 45.4 | 584cfa3fa013 | false |

| fixture | complete | reduced parameters | peak RSS (VmHWM, B) | content hash | extent (chunks) | workers | argv |
|---|---|---|---|---|---|---|---|
| W-LIT-FORT | false | 0 | 723,054,592 | `24c9c5697c1cab3f` | 27 x 9 x 45 | 2 | `--world W-LIT-FORT --out /tmp/claude-0/s/285910156668/scratchpad/run0011r/stage-c --only rep,fmt` |
| W-LIT-CLIFF | false | 0 | 465,346,560 | `a2a5d495ac263976` | 55 x 7 x 16 | 2 | `--world W-LIT-CLIFF --out /tmp/claude-0/s/285910156668/scratchpad/run0011r/stage-c --only rep,fmt` |
| W-LIT-FACADE | false | 0 | 252,764,160 | `bbd002e55269afe9` | 33 x 11 x 5 | 2 | `--world W-LIT-FACADE --out /tmp/claude-0/s/285910156668/scratchpad/run0011r/stage-c --only rep,fmt` |

`complete` is false because `--only rep,fmt` runs B-REP-1 and B-FMT-1 only (no gate 2, B-AADF-1 or
B-ID-1 on these scenes). The content hashes equal the ignored goldens' (`goldens.log`) and
`fixture_stats`' (`fixture_stats-<scene>.json`, which also record `git_commit` `584cfa3`), with 3,
2 and 0 workers (`fixture_stats-<scene>-workers0.json`).

## Verdicts per criterion

| Criterion (source) | Scene | Verdict | Evidence |
|---|---|---|---|
| B-REP-LIT: within 1.5× of report 01 Table A, T per surface voxel, as B-0009 (harness, one-sided) | W-LIT-FORT | pass | 1.347 B vs buildings 1.11 B: 1.214× (Table 2) |
| same | W-LIT-CLIFF | pass | 1.230 B vs terrain_grass 2.94 B: 0.418× (Table 2) |
| same | W-LIT-FACADE | pass | 1.066 B vs buildings 1.11 B: 0.960× (Table 2) |
| c-skep M2's rule read two-sided ("differ by more than 1.5×") | W-LIT-FORT | within | 1.214× |
| same | W-LIT-CLIFF | **outside (below)** | 0.418× (1 / 0.418 = 2.39×); 1.108× against buildings |
| same | W-LIT-FACADE | within | 0.960× |
| ME-3: ≤ 3.0 B per surface voxel (resident, R) | all | pass | 1.548 / 1.425 / 1.223 B (fort / cliff / facade) |
| ME-3: ≤ 16 B per 2.5 cm column (resident, R; extent columns) | all | pass, **not representative** | 3.10 / 2.24 / 3.32 B per extent column; per occupied column 11.81 / 3.81 / 48.05 B |
| B-REP-LIT: raw-mode bricks | all | recorded | 0 / 0 / 0 |
| B-REP-LIT: palette histogram over payload bricks; hidden-brick share | all | recorded | Table 3; 0.194 / 0.000 / 0.001 |
| B-REP-LIT: bytes at the LOD 0 window | all | recorded (lower bounds: no ring inside its extent) | Table 4 |
| B-FMT-1 (M1 form): walk and layout checks | all | pass; keep/drop **not decided** (B-ISA, M3) | Table 6 |
| ADR 0020 W-LIT follow-up: an openly licensed **interior** scene | - | **not met** | no interior scene; Sponza not used (licence) |

## Not measured

- **Any timing.** Wall and CPU seconds in the records are context on a loaded VM (load 10.34–15.79
  during stage C), not results.
- **An interior scene** (ADR 0020's W-LIT follow-up; c-skep M2's "64 m-tall city block with
  interiors"): none was available under an open licence; the gap stays open.
- **Texture-derived materials:** geometry only, so each scene has one fixture material per glTF
  material and no per-voxel colour or material variation from the textures.
- **Published comparisons** (c-skep M2 item 2: SVDAG, NAADF or Aokana sizes for the same scenes) and
  **02's format bytes** (not built; ADR 0005 rejected it as the base record, as in B-0009).
- **GPU VRAM:** the window bytes are the CPU store's accounting R (no GPU in M1).
- **N1** (hidden-brick deferral) and **brick dedup:** not implemented in M1. The fort's and the
  facade's kits repeat pieces, so dedup would likely save bytes there; how much is not measured.
- Other placements and voxel sizes: rotations, offsets other than 0 and ½ voxel on every axis
  (per-axis offsets are implemented but were not run) and voxel sizes other than 2.5 cm. The
  face-plane doubling's effect was measured by the second review (Table 8).

## What this decides and what it does not

- **Decides (B-REP-LIT as B-0009 judges B-REP-1):** on the two built-structure scenes, B8P costs
  1.066–1.347 B per surface voxel in accounting T, within 1.5× of Table A's buildings scene either
  way (0.960–1.214×); resident R is 1.223–1.548 B, under ME-3's 3.0 B. The cliff costs 1.230 B (T),
  0.418× Table A's terrain scene: outside c-skep M2's band **below**, so by that rule's wording the
  VRAM rows are re-derived, which B-0009 already requires (ADR 0027 in preparation); this record
  only adds that published geometry of this kind costs less per surface voxel than Table A's
  terrain.
- **Why the scenes are cheaper per surface voxel than B-0009's fixtures** (Table 5): they carry many
  more surface voxels per non-empty brick (52.00–78.23, against 9.68–25.48 on B-0009's fixtures and
  about 66 on Table A's buildings), few hidden bricks (0.000–0.194, against 0.662–0.846), and small
  palettes (77–100% of payload bricks hold one material, none more than four), so a payload brick
  averages 72.00–79.27 B against 97.86–100.49 B. A one-material partial brick is 72 B (header, `occ`
  and one padded palette entry, 0 index bits; every cliff payload brick is one, mean exactly 72.00).
  The fort's interior is one material (stone_a), so most of its 37,177 hidden bricks are inline
  uniform bricks (36,317) that carry no payload.
- **Biases of these numbers (all towards fewer bytes per surface voxel):**
  - Geometry only: a finer material partition (texture-derived materials) can only add palette
    entries and index bits per brick and turn uniform bricks into payload bricks, so these bytes are
    a lower bound for the same geometry with richer materials (B8P has no raw mode below 256
    materials per brick, and no brick here exceeds 4).
  - The cliff is an open shell 1–2 voxels thick with no rock behind it (30 interior voxels) and one
    material; a cliff in a world has a solid interior with strata, as Table A's terrain and W-TG do.
  - Planes on voxel faces become 2 voxels thick: in such a brick the surface voxels double while the
    payload of a one-material brick does not change, which lowers bytes per surface voxel (24.5% of
    the facade's area, 3.0% of the fort's). Measured by the second review (Table 8): at a ½-voxel
    offset, T per surface voxel is 17.6% higher on the facade and 1.8% on the fort.
  - Each scene's enclosed cavities get one interior material, so solid interiors add no material
    boundaries (W-TG's strata and pebbles do).
- **Per column:** the scenes are kits and scans without ground and cover 6.9–58.7% of their extent's
  columns (occupied / extent: fort 0.263, cliff 0.587, facade 0.069), so bytes per column are not
  comparable to Table A's or ME-3's per-column values, and the LOD 0 window rows are lower bounds of
  a scene, not of a filled window. They do not size VRAM.
- **Does not decide:**
  - Which of the four VRAM estimates holds: the VRAM rows scale with bytes per column of a filled
    window, which these scenes cannot give; ADR 0027 re-derives them from B-0009.
  - Anything about interiors: **the interior gap stays open**; ADR 0020's W-LIT follow-up (an
    openly licensed interior scene) is not met. Sponza was not used because its licence (the
    CRYENGINE Limited License Agreement, per the lead's ruling) is not open.
  - Whether M1 gate 3 can close on exterior scenes alone (the lead's decision; ADR 0020's text asks
    for an interior).
  - Any B-FMT-1 aid's adoption (B-ISA, M3). On these scenes, as on B-0009's fixtures,
    `cell_mask_replacing_blocks` lowers mean primary steps (-0.415 to -0.251) and bytes per primary
    ray (-1.778 to -0.450 B) for +0.0–1.4% pool bytes; `node_masks_interleaved` raises bytes per
    primary ray on all three (+0.517 to +1.142 B).
  - Licences beyond what is stated: Poly Haven's CC0 1.0 is recorded as stated, not as fetched.

## Review (independent; AGENTS.md rule 8)

An independent review re-derived the inputs and the voxelisation, found one defect in the voxel
rule, fixed it with tests in commit `584cfa3`, and re-ran this record from that commit; every
number above is the re-run's. The first run (commit `c7afd52`) is superseded; its values appear
below only to size the defect. Outputs are in `review/` (the sub-box dumps are binary and not
kept; the commands under "Commands" rebuild them).

- **Fetch script** (`tools/m1/fetch-w-lit.sh`): the re-run's fresh download matches every pin
  (`fetch.log`). By hand, not filed: the six files' MD5s equal the `md5` fields of Poly Haven's
  API (`api.polyhaven.com/files/<asset>`); a present file that does not match (truncated, or the
  same size with other bytes) is reported and left in place (exit 1); a copy of the script with a
  wrong SHA-256 or size pin deletes its download (exit 1); usage errors exit 2.
- **Reader** (`w-lit-oracle.py ... reader`: a second glTF reader in Python, from the
  specification, with node matrices, T · R · S, strides and every index type): the same triangle
  counts, triangles per glTF material (fort 4,749 / 21,489 / 1,980; facade 48,941 / 650 / 3,514 /
  12,388 / 204,552), bounds, shifts and domains as Table 1, and the same SHA-256 over every
  triangle's voxel-space vertices (f64, bit for bit) as `w_lit_review` prints for the Rust reader
  (fort `8548ddd2…`, cliff `37e75fbe…`, facade `04a3c846…`). The three files use only translations
  and no byte strides; the readers' matrix, rotation, scale and stride paths are cross-checked on
  a hand-made file since the second review ("Second review", R5).
- **Voxel rule, exact** (`w-lit-oracle.py ... check`): 24 sub-boxes of 24³ voxels (9 fort, 7
  cliff, 8 facade; around random triangles, a face-plane triangle, a vertex where materials meet
  and the thinnest triangle), every candidate voxel decided with rational arithmetic by clipping
  the triangle against the closed cube (a different algorithm from the separating-axis test):
  112,644 exact tests, 25,631 reference shell voxels (385 marked by two or more materials), **0
  mismatches** in shell material; the solidified voxels agree with the shell and with each other
  inside every box (0 inconsistent, 0 closure violations).
- **The defect** (before the fix: commit `cbb9d16`'s tree with this commit's `w_lit_review`;
  `review/before/`). The test compared `a · v_i` with `a · c ± r` in absolute coordinates, where
  the two sides round independently, so the closed-box rule's touching voxels beside a face-plane
  triangle could be dropped. The exact check found 576 missing voxels in the fort box at
  (46, 234, 790) (the layer z = 801 below the face plane z = 802) and 9 in the facade box at
  (1411, 279, 240); the face-plane census (`w_lit_review --face-planes`: at each face-plane
  triangle's centroid cell, the voxels on both sides) gave fort 91 both / 3 below only / 5 above
  only / **1 neither**, facade 105,428 / 294 / 312 / 0. After the fix (vertices relative to the
  box centre): 0 mismatches, census fort 100 / 0 / 0 / 0 and facade 106,034 / 0 / 0 / 0 (the
  cliff has no face-plane triangle); two new unit tests fail on the old formula. Effect: the
  fort's shell grew by 15,758 voxels and its interior from 20,515,442 to 27,850,890 (+35.8%: the
  fill had leaked through the gaps); the facade's shell grew by 5,449 and its interior shrank by
  149; the cliff is unchanged (same content hash). T per surface voxel moved from 1.310 to 1.347 B
  (fort; 1.180× to 1.214× buildings) and from 1.068 to 1.066 B (facade); no verdict changed.
- **Solidification, second algorithm** (`w_lit_review --bfs`: a breadth-first search over voxels
  from the domain boundary, compared with the fixture at every domain voxel): **0 mismatches** on
  all three; fort 2,655,485,262 outside / 10,442,238 shell / 27,850,890 interior, cliff
  1,496,970,930 / 5,813,640 / 30, facade 380,965,829 / 1,907,949 / 88,246.
- **Determinism:** each scene's content hash is the same from the goldens (3 workers),
  `fixture_stats` with 2 and with 0 workers (whose outputs are equal apart from timing, memory and
  date) and the harness (Table 7).
- **Reader robustness** (the ignored `w_lit_damaged_files_are_typed_errors`, `goldens.log`):
  damaged copies of the real files give their typed `GltfError` (truncated `.bin`; POSITION count
  + 1 or u64::MAX, an offset of 2⁴⁰, an index count of u64::MAX / 2, a view length past the buffer;
  bad accessor, view, material and scene references; POSITION strides 0, 6, 8, 13, 16 and 256; a
  stride on the index view; an index past the vertices; mode 5; an infinite position), and 300
  random damages per scene (JSON numbers and buffer bytes) gave 145 / 91 / 111 results and
  155 / 209 / 189 typed errors (fort / cliff / facade), no panic.
- **Claims:** every row of the first run's tables was regenerated from its raw JSON and matched;
  the hand-written rows (Table 5, the verdicts, the ratios) were recomputed from the counters; the
  quotes from ADR 0020, SYNTHESIS, c-skep M2, ACCEPTANCE ME-3 and report 01 Table A match their
  sources. Corrected: "the fort's pieces are closed meshes" (1 of 22 is); the cliff's depth in
  `lit.rs`'s table (24.2 m, was 24.3).
- **Open after this review:** the domain was capped per axis (2¹⁵ voxels) but not in total, so a
  mesh passed to `LitFixture::from_mesh` could ask `VoxelScene::build` for bit grids larger than
  memory (the pinned files cannot: the fort's domain is 2.69 G voxels); the second review fixed
  it (R4). The harness's `table_a_1_5x` stays one-sided (the two-sided reading is in Table 2; F1).

## Second review (a follow-up round, then an independent check)

The first review left ten findings open: R4 and R5, which it raised, and F1–F6, F8 and F9, which
the author raised. A follow-up round (commit `b574a98`) resolves four of them (R4 and R5 in code
with tests, F5 with tools and a measurement, F9 in text) and found one more in the oracle (F12,
fixed; the round's own report numbered it F10, an id the author's findings already use); one
follow-up run measured what the findings asked for. An independent check of that round
(AGENTS.md rule 8; its outputs are not filed) re-ran `vx-fixtures`' tests, the goldens with the
assets, the review checks and five mutations, and confirmed the fixes and the numbers. The
follow-up run: 13:40:18 to 13:43:03 UTC on 2026-12-16, commit
`b574a98cbee6f2a99040046df43020215b9012fb` (0 changed files at the start), the same machine and
toolchain as above; 1-minute load 7.08 at the start, 5.33–5.47 during `fixture_stats` and 5.38 at
the end (`second-review/run-start.txt`, `run-log.txt`, `run-end.txt`). Every step exited 0
(`fetch.log`, `goldens.log`, `run-log.txt`, `reader-rss.txt`; the two Python table scripts were
re-run from the same commit: exit 0, byte-identical outputs). Of the processes whose peak RSS was
recorded none exceeded 2 GB (the largest, the cliff's reader, 782,072 kB; the goldens test
process 772,460,544 B), so the big-fixture lock was not needed. Outputs are in
`second-review/`; the commands are under "Commands". The numbers in the sections above are
unchanged: the fetch matches every pin, the ignored goldens pass with the same content hashes
(`goldens.log`), the offset-0 runs of `fixture_stats` give the same counters as
`fixture_stats-<scene>.json` (they differ in date, commit, load, memory and timing, and add the
surface-voxel count and the offset), and the oracle's reader outputs are byte-identical to
`review/reader-<scene>.json` (`reader-cmp.txt`).

**Fixed:**

- **R4 (low): the domain's total size.** `VoxelScene::build` now keeps a build budget of 4 GiB
  (`voxelize::MAX_BUILD_BYTES`). `build_bytes(domain, triangles)` bounds every allocation that
  depends on the domain (bit grids, brick slots, column tops, the fill's row flags and stack, the
  placed triangles; vector growth at its worst), and each touched brick costs at most
  `BYTES_PER_TOUCHED_BRICK` = 1,064 B. `VoxError::OverBudget` comes before anything that depends
  on the domain is allocated, or as soon as the touched bricks would pass the budget. Tests: a
  triangle spanning 800 m on every axis (domain 32,004³ voxels; needs more than 8 × 10¹² B) and a
  flat one (32,004 × 4 × 32,004; more than 5 × 10⁹ B) are refused, the latter through
  `LitFixture::from_mesh`; the brick budget is exact to the byte (20 random meshes: the exact
  budget builds the same voxels, one byte less is refused with the exact need); the bound covers
  the retained allocations at their actual capacities; the pinned scenes need 915,840,077 B
  (fort, 21.3% of the budget), 630,964,336 B (cliff) and 152,878,084 B (facade). Disabling the
  static check or the brick limit fails the tests. Not tried as a mutation: removing the budget
  entirely (the tests would then allocate terabytes).
- **R5 (low): the reader's matrix, rotation, scale and stride paths.** `tests/gltf_crosscheck.rs`
  runs the oracle's new mode `w-lit-oracle.py file <gltf>` on the hand-made glTF files and
  compares every triangle's vertices bit for bit (f64) and its material with the Rust reader. A
  new `tests/data/gltf/transforms.gltf` has a general affine node matrix (no zero in its upper
  3 × 4), a TRS node with a rotation about an oblique axis and a non-uniform scale, a mirroring
  scale (−1, 1, 1), a POSITION stride of 16 B with an accessor offset of 4 B, u16 indices, a
  primitive without indices and default scene 1; a second test compares it with the transforms
  written out by hand (within 10⁻¹²). Reassociating the Rust matrix product or applying the
  translation before the linear part fails the cross-check. The test passes with a notice where
  `python3` is missing.
- **F12 (new; found by R5's check): the oracle's matrix product.** It used Python's `sum()`,
  which compensates rounding (Neumaier) since Python 3.12 (3.13 here), so on `transforms.gltf` it
  differed from the Rust reader's left-to-right sums in the last bits; it now sums left to right,
  and returning to `sum()` fails the cross-check. Its outputs on the W-LIT files did not change
  (their nodes are translations only; `reader-cmp.txt`).
- **F5 (low): the face-plane doubling's effect, measured.** A placement offset
  (`BuildOptions::offset`, `LitFixture::load_with`, `fixture_stats --offset X,Y,Z`; 0 or ½ voxel
  per axis; the fixtures keep 0) moves the scene by ½ voxel before rounding, so planes that lay
  on voxel faces lie in voxel middles. The triangle area on voxel faces drops to 0 m² (fort),
  0 m² (cliff) and 0.471 m² (facade, 0.05% of its area; `w-lit-planes-offset0.5.json`). Tests: a
  0.25 m cube on face planes is 12³ − 8³ shell voxels at offset 0 and 11³ − 9³ at ½; offsets
  other than 0 and 0.5 panic; the option reaches the voxeliser through `LitFixture`. Table 8.
- **F9 (low): two prose lines over 100 characters** (`crates/vx-fixtures/README.md`,
  `tools/m1/README.md`) are rewrapped.

### Table 8: the scenes at placement offset 0 and ½ voxel (`second-review/offset-table.md`)

T and R as Table 2 (`tools/m1/w-lit-offset.py`, from `fixture_stats-<scene>-offset<o>.json`).

| scene | offset (voxels) | content hash | domain | shell / interior voxels | surface voxels | Node bricks | payload bytes | T bytes | T B / surface voxel | R B / surface voxel | T / surface voxel vs offset 0 |
|---|---|---|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | 0, 0, 0 | `24c9c5697c1cab3f` | 1,710 x 551 x 2,859 | 10,442,238 / 27,850,890 | 9,976,662 | 191,851 | 12,328,428 | 13,438,772 | 1.347 | 1.548 | 1.000 |
| W-LIT-FORT | 0.5, 0.5, 0.5 | `d176ff949bbf3dd7` | 1,711 x 551 x 2,859 | 10,158,760 / 27,986,918 | 9,743,038 | 193,061 | 12,242,768 | 13,357,816 | 1.371 | 1.575 | 1.018 |
| W-LIT-CLIFF | 0, 0, 0 | `a2a5d495ac263976` | 3,475 x 444 x 974 | 5,813,640 / 30 | 5,657,182 | 88,888 | 6,399,936 | 6,957,472 | 1.230 | 1.425 | 1.000 |
| W-LIT-CLIFF | 0.5, 0.5, 0.5 | `08ee1dc4dae0743a` | 3,476 x 444 x 974 | 5,816,401 / 24 | 5,660,088 | 88,919 | 6,402,168 | 6,959,556 | 1.230 | 1.425 | 1.000 |
| W-LIT-FACADE | 0, 0, 0 | `bbd002e55269afe9` | 2,066 x 684 x 271 | 1,907,949 / 88,246 | 1,836,763 | 23,478 | 1,781,136 | 1,957,516 | 1.066 | 1.223 | 1.000 |
| W-LIT-FACADE | 0.5, 0.5, 0.5 | `8b2ddaea256d62f7` | 2,066 x 684 x 271 | 1,552,956 / 86,909 | 1,511,159 | 22,708 | 1,722,488 | 1,893,748 | 1.253 | 1.439 | 1.176 |

- The offset-0 rows equal Tables 1 and 2 (content hashes, voxels, T and R).
- Without the doubling, T per surface voxel rises by 17.6% on the facade (1.066 to 1.253 B:
  1.129× Table A's buildings) and by 1.8% on the fort (1.347 to 1.371 B: 1.235×): the facade
  loses 17.7% of its surface voxels but only 3.3% of its payload bytes. The cliff, which has no
  face-plane triangle, is the control: −0.02% (1.230 B both). R per surface voxel is 1.575 /
  1.425 / 1.439 B (fort / cliff / facade), under ME-3's 3.0 B. No verdict changes.
- The offset moves every surface, not only the face planes, so the change also contains a
  sampling-phase part; on the cliff it is 0.05% of the surface voxels. Other offsets, per-axis
  offsets and rotations were not run.

**Not fixed (for the lead or the owner):**

- **F2 (high): the interior gap.** Open, as above: no openly licensed interior scene was found
  on the hosts this machine reaches, and Sponza is not used (licence). ADR 0020's W-LIT
  follow-up is not met; whether gate 3 closes without it is the lead's decision.
- **F1 (medium): one-sided criterion.** The harness's `table_a_1_5x` stays one-sided, as in
  B-0009, whose filed verdicts use the same field; the record reports both readings (Table 2,
  "Verdicts per criterion"), and under the two-sided one the cliff is outside (0.418×, below).
  Which reading gate 3 uses is the lead's ruling, not a code fix.
- **F3 (medium): ME-3's per-column check is not representative.** Per occupied column the
  scenes cost 11.81 / 3.81 / 48.05 B (fort / cliff / facade; Table 2); a representative check
  needs a filled world (B-0009's fixtures). These scenes cannot give it.
- **F4 (medium): geometry only.** Textures are outside this record (geometry only, as set for
  W-LIT); the bias is towards fewer bytes ("Biases"), and its size is not measured.
- **F6 (low): scratch paths in the records.** The records' `command` and `argv` name the scratch
  directories that the run used; they are filed as written, since rewriting them would misstate
  what ran ("Filing"); "Commands" gives the same commands with `$R`.
- **F8 (low): the API's `polycount`.** No change: the record uses the glTF files' triangle
  counts, on which two independent readers agree triangle by triangle ("Review", "Reader"); what
  the API field counts is not documented in this record's sources, and it is not used.

## Filing

- The run wrote into scratch directories (`/tmp/claude-0/s/285910156668/scratchpad/run0011r/`):
  assets in `assets/`, harness records in `stage-c/<scene>/`, logs in `logs/`. The results directory
  holds copies: each scene's `world.json`, `surface_pass.json`, `b_rep_1.json`, `b_fmt_1.json` and
  `summary.json`; `verdicts.tsv`; `stage-c.log` (the driver's stdout and stderr, including cargo and
  every harness process, plus its exit line); `fetch.log` and `goldens.log` (each with its exit
  line); `fixture_stats-<scene>.json` and `fixture_stats-<scene>-workers0.json`;
  `w-lit-planes.json`; `run-start-end.txt` (commit, `git status` count, `date -u`, `uname`, CPU
  model, `nproc`, `free -b`, `/proc/loadavg` and `rustc --version` at the start, and `date -u` and
  `/proc/loadavg` at stage C's start and end and at the run's end); `review/` and
  `review-rss.txt` (the review checks, "Review").
- The ADR 0004 §9 fields that the harness writes as `null` were filled with
  `tools/m1/stage-c-fill.py <scene dir> stage-c.log 0 "<note>"`, one call per scene, as B-0009 did:
  `exit_status` 0 (the driver runs under `set -euo pipefail`, went on after every scene and exited
  0), `stderr_tail` (the process's `m1_stage_c: <scene>:` lines of `stage-c.log`) and
  `artifact_exists` true; `provenance_note` says so and that the files were copied unchanged apart
  from these four fields. The records' `command` and `argv` name the scratch output directory.
- The second review's run wrote into `/tmp/claude-0/s/285910156668/scratchpad/run0011s/` with the
  assets in `.../scratchpad/w-lit-assets/`; `second-review/` holds copies, unchanged:
  `run-start.txt` (commit, `git status` count, `date -u`, `uname`, CPU model, `nproc`, `free -b`,
  `/proc/loadavg`, `rustc --version`), `run-log.txt` (each `fixture_stats` call's start, end,
  load and exit status), `run-end.txt`, `fetch.log`, `goldens.log`,
  `fixture_stats-<scene>-offset0.json` and `-offset0.5.json`, `w-lit-planes-offset0.5.json`,
  `reader-rss.txt` (exit status and peak RSS of the oracle's reader: fort, cliff, facade),
  `reader-cmp.txt` (`cmp` of its outputs with `review/reader-<scene>.json`; the outputs are not
  filed twice) and `offset-table.md` (Table 8).
- The assets are not committed; `fetch.log` has their URLs, sizes and SHA-256, which equal the pins.
- Every committed result file is text and under 20 kB.

## Raw data

`results/0011-b-rep-lit/<scene>/`: `b_rep_1.json` (counts, both accountings, Table A context, hidden
bricks, palette histogram, occupied columns, windows, verdicts), `surface_pass.json`,
`b_fmt_1.json`, `world.json` (with the `w_lit` object: asset, files, material table, placement,
shell and interior voxels) and `summary.json`; the run-level files listed under "Filing".
`results/0011-b-rep-lit/review/`: per scene `reader-`, `closed-`, `boxes-` (and `<scene>.boxes`),
`review-` (the `w_lit_review` summary: triangle hash, counts, face-plane census, breadth-first
check) and `oracle-<scene>.json` (per box: exact tests, reference and Rust shell voxels,
mismatches, solidification checks); `review/before/` the same two kinds for the before-fix build.
`results/0011-b-rep-lit/second-review/`: the second review's run (Table 8; files under "Filing").
