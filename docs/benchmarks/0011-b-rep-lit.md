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
  Table A's "B8P palette, rank-compacted indices" row): **W-LIT-FORT** 1.310 B, 1.180× Table A's
  buildings scene (1.11 B); **W-LIT-FACADE** 1.068 B, 0.962× buildings: both within 1.5× in either
  direction. **W-LIT-CLIFF** 1.230 B, **0.418×** Table A's terrain scene (2.94 B): the harness's
  one-sided criterion (`table_a_1_5x`: at most 1.5× above Table A) passes, but c-skep M2's
  pre-registered wording ("differ by more than 1.5×") is two-sided, and the cliff differs by 2.39×
  (below). Under that wording the cliff triggers the re-derivation of the VRAM rows, which B-0009
  already triggered on W-CITY and W-TG-L; it adds a data point below Table A, not a new action.
  Against the buildings scene the cliff is 1.108×.
- **ME-3** (resident accounting R): ≤ 3.0 B per surface voxel passes on all three (1.226–1.508 B);
  ≤ 16 B per column passes on the harness's definition (columns of the whole extent: 2.24–3.32 B),
  but that check is **not representative** here: the scenes are kits and scans without ground that
  do not cover their extent (per occupied column, R is 11.60 B on the fort, 3.81 B on the cliff and
  **48.05 B** on the facade, a 17 m wall seen from above).
- No raw-mode brick and no Uniform chunk on any scene. **B-FMT-1 (M1 form):** every walk and layout
  check passes (0 hit mismatches); keep-or-drop is not decided (needs B-ISA, M3).
- **Not decided:** which of the four VRAM estimates holds (these scenes give bytes per surface
  voxel, not bytes per column of a world), and anything about interiors (**the interior gap stays
  open**).

**Date:** 2026-12-16. Record run: 11:41:32 to 11:46:09 UTC (fetch, goldens, `fixture_stats`, then
stage C from 11:42:54).

**Machine, toolchain, commit:** the cloud dev container (Intel Xeon Processor @ 2.10 GHz, 4 logical
CPUs, 16,868,511,744 B RAM (`free -b`), Linux 6.18.44-fc-v2641 x86_64); rustc 1.97.0 (2d8144b78
2026-07-07), release, `target-cpu = x86-64-v3`; commit `c7afd52dfb885e2d8c6502af4039e81ff949ef98`
(0 changed files at the start; `dirty: false` in every record). The tables below come from
`tools/m1/stage-c-tables.py` of the commit that files this record (its `lit` section gained the
judged-ratio table after `c7afd52`); the records themselves are `c7afd52`'s.

## Read first: the VM was loaded, and the interior gap is open

- The 1-minute load average was 6.15 at the start of the run, 4.84 at the start of stage C and 8.95
  at its end (`run-start-end.txt`; per record in Table 7), above ADR 0004 §5's idle limit of 1.5.
  Every result below is a counter, which does not depend on load.
- None of the three scenes is an interior. ADR 0020's W-LIT follow-up (an interior scene) is **not
  met** by this record; the per-surface-voxel numbers below are for a masonry kit, a building facade
  kit and a scanned rock face.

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
and an arched gate, laid out side by side (not one assembled building); its pieces are closed
meshes. The facade is a kit of apartment-facade modules, mostly single planes. The cliff is a
scanned rock face with an open surface (no rock behind it).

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
  9 edge cross products), computed once per triangle in f64 in a fixed order in absolute voxel
  coordinates, without fused multiply-add. Touching counts, so a triangle lying in a voxel face
  plane marks the voxels on both sides. A shell voxel's material is the **smallest** fixture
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
S=/tmp/claude-0/s/285910156668/scratchpad; R=$S/run0011   # scratch directories of the run
tools/m1/fetch-w-lit.sh $R/assets
VX_W_LIT_DIR=$R/assets CARGO_BUILD_JOBS=2 cargo test --release -p vx-fixtures --test w_lit \
    -- --ignored --nocapture --test-threads 1
CARGO_BUILD_JOBS=2 cargo build --release -p vx-fixtures --example fixture_stats
VX_W_LIT_DIR=$R/assets target/release/examples/fixture_stats <scene> --workers 2 \
    > fixture_stats-<scene>.json                          # one call per scene
VX_W_LIT_DIR=$R/assets CARGO_BUILD_JOBS=2 tools/m1/stage-c.sh $R/stage-c \
    --fixtures "W-LIT-FORT W-LIT-CLIFF W-LIT-FACADE" -- --only rep,fmt
(cd $S && python3 -I <worktree>/tools/m1/w-lit-planes.py $R/assets) > w-lit-planes.json
tools/m1/stage-c-fill.py <scene dir> stage-c.log 0 "<note>"   # one call per scene ("Filing")
python3 tools/m1/stage-c-tables.py docs/benchmarks/results/0011-b-rep-lit <section>
```

Sections: `lit`, `rep`, `rep-materials`, `window`, `fmt`, `fmt-delta`, `fmt-storage`, `env`. The
big-fixture lock was not needed: no process exceeded 1 GB (peak VmHWM 742,068,224 B, the goldens
test process; Table 7 has the harness's).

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
| W-LIT-FORT | 28,218 | 42.67 x 13.67 x 71.38 | 398, -9, -1362 | 1,710 x 551 x 2,859 | 10,426,480 | 20,515,442 | 30,941,922 |
| W-LIT-CLIFF | 1,537,926 | 86.77 x 11.00 x 24.25 | -1900, -28, -364 | 3,475 x 444 x 974 | 5,813,640 | 30 | 5,813,670 |
| W-LIT-FACADE | 270,045 | 51.53 x 17.00 x 6.67 | -984, -82, -252 | 2,066 x 684 x 271 | 1,902,500 | 88,395 | 1,990,895 |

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
| W-LIT-FORT | 10,060,269 | 183,447 | 28,559 (0.156) | 155,531 | 1.310 | 1.508 | 4,976,640 / 4,888,890 / 1,308,178 | 2.65 / 2.69 / 10.07 | 3.05 / 3.10 / 11.60 |
| W-LIT-CLIFF | 5,657,182 | 88,888 | 0 (0.000) | 88,888 | 1.230 | 1.425 | 3,604,480 / 3,384,650 / 2,116,304 | 1.93 / 2.06 / 3.29 | 2.24 / 2.38 / 3.81 |
| W-LIT-FACADE | 1,832,464 | 23,478 | 17 (0.001) | 23,467 | 1.068 | 1.226 | 675,840 / 559,886 / 46,757 | 2.90 / 3.50 / 41.86 | 3.32 / 4.01 / 48.05 |

| scene | Table A scene (B/surf) | T B/surf | ratio | within 1.5x both ways | ratio to buildings (1.11) | surface voxels / non-empty brick | surface voxels / occupied column | mean payload B / payload brick |
|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | buildings (1.11) | 1.310 | 1.180 | true | 1.180 | 54.84 | 7.69 | 77.78 |
| W-LIT-CLIFF | terrain_grass (2.94) | 1.230 | 0.418 | false | 1.108 | 63.64 | 2.67 | 72.00 |
| W-LIT-FACADE | buildings (1.11) | 1.068 | 0.962 | true | 0.962 | 78.05 | 39.19 | 75.89 |

| fixture | surface voxels (outside empty) / (outside solid) | chunks empty / uniform / node | non-empty bricks | node uniform / full mixed / partial bricks | raw-mode bricks | payload bytes | node blob bytes |
|---|---|---|---|---|---|---|---|
| W-LIT-FORT | 10,060,269 / 10,060,269 | 8,735 / 0 / 2,200 | 183,447 | 27,916 / 2,446 / 153,085 | 0 | 12,097,484 | 15,086,896 |
| W-LIT-CLIFF | 5,657,182 / 5,657,182 | 4,856 / 0 / 1,304 | 88,888 | 0 / 0 / 88,888 | 0 | 6,399,936 | 8,014,944 |
| W-LIT-FACADE | 1,832,464 / 1,832,464 | 1,262 / 0 / 553 | 23,478 | 11 / 17 / 23,450 | 0 | 1,780,984 | 2,231,968 |

| fixture | accounting | bytes | B / surface voxel | B / column | KiB / m² | B / non-empty brick | mean payload B / payload brick |
|---|---|---|---|---|---|---|---|
| W-LIT-FORT | T (Table A style) | 13,174,212 | 1.310 | 2.65 | 4.14 | 71.81 | 77.78 |
| W-LIT-FORT | R (resident) | 15,174,376 | 1.508 | 3.05 | 4.76 | 82.72 | - |
| W-LIT-CLIFF | T (Table A style) | 6,957,472 | 1.230 | 1.93 | 3.02 | 78.27 | 72.00 |
| W-LIT-CLIFF | R (resident) | 8,064,224 | 1.425 | 2.24 | 3.50 | 90.72 | - |
| W-LIT-FACADE | T (Table A style) | 1,957,364 | 1.068 | 2.90 | 4.53 | 83.37 | 75.89 |
| W-LIT-FACADE | R (resident) | 2,246,488 | 1.226 | 3.32 | 5.19 | 95.68 | - |

| fixture | Table A scene | Table A B/surf | T B/surf | ratio | Table A KiB/m² (printed "KB") | Table A B/col (KiB x 1024 / 1600) | T B/col | ratio |
|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | terrain_grass | 2.94 | 1.310 | 0.445 | 24.5 | 15.68 | 2.65 | 0.169 |
| W-LIT-FORT | buildings | 1.11 | 1.310 | 1.180 | 11.3 | 7.23 | 2.65 | 0.366 |
| W-LIT-FORT | rubble | 1.74 | 1.310 | 0.753 | 14.8 | 9.47 | 2.65 | 0.279 |
| W-LIT-FORT | foliage | 1.72 | 1.310 | 0.761 | 20.3 | 12.99 | 2.65 | 0.204 |
| W-LIT-CLIFF | terrain_grass | 2.94 | 1.230 | 0.418 | 24.5 | 15.68 | 1.93 | 0.123 |
| W-LIT-CLIFF | buildings | 1.11 | 1.230 | 1.108 | 11.3 | 7.23 | 1.93 | 0.267 |
| W-LIT-CLIFF | rubble | 1.74 | 1.230 | 0.707 | 14.8 | 9.47 | 1.93 | 0.204 |
| W-LIT-CLIFF | foliage | 1.72 | 1.230 | 0.715 | 20.3 | 12.99 | 1.93 | 0.149 |
| W-LIT-FACADE | terrain_grass | 2.94 | 1.068 | 0.363 | 24.5 | 15.68 | 2.90 | 0.185 |
| W-LIT-FACADE | buildings | 1.11 | 1.068 | 0.962 | 11.3 | 7.23 | 2.90 | 0.400 |
| W-LIT-FACADE | rubble | 1.74 | 1.068 | 0.614 | 14.8 | 9.47 | 2.90 | 0.306 |
| W-LIT-FACADE | foliage | 1.72 | 1.068 | 0.621 | 20.3 | 12.99 | 2.90 | 0.223 |

| fixture | criterion | verdict | value | rule |
|---|---|---|---|---|
| W-LIT-FORT | table_a_1_5x | pass | measured_t_b_per_surf 1.310, ratio 1.180, scene buildings, table_a_b_per_surf 1.110 | B-REP-1: T bytes per surface voxel within 1.5x of report 01 Table A (B8P palette, rank-compacted indices) |
| W-LIT-FORT | me3_bytes_per_surface_voxel | pass | 1.508 | ACCEPTANCE ME-3: <= 3.0 B per surface voxel (resident accounting R) |
| W-LIT-FORT | me3_bytes_per_column | pass | 3.049 | ACCEPTANCE ME-3: <= 16 B per 2.5 cm column (resident accounting R) |
| W-LIT-CLIFF | table_a_1_5x | pass | measured_t_b_per_surf 1.230, ratio 0.418, scene terrain_grass, table_a_b_per_surf 2.940 | B-REP-1: T bytes per surface voxel within 1.5x of report 01 Table A (B8P palette, rank-compacted indices) |
| W-LIT-CLIFF | me3_bytes_per_surface_voxel | pass | 1.425 | ACCEPTANCE ME-3: <= 3.0 B per surface voxel (resident accounting R) |
| W-LIT-CLIFF | me3_bytes_per_column | pass | 2.237 | ACCEPTANCE ME-3: <= 16 B per 2.5 cm column (resident accounting R) |
| W-LIT-FACADE | table_a_1_5x | pass | measured_t_b_per_surf 1.068, ratio 0.962, scene buildings, table_a_b_per_surf 1.110 | B-REP-1: T bytes per surface voxel within 1.5x of report 01 Table A (B8P palette, rank-compacted indices) |
| W-LIT-FACADE | me3_bytes_per_surface_voxel | pass | 1.226 | ACCEPTANCE ME-3: <= 3.0 B per surface voxel (resident accounting R) |
| W-LIT-FACADE | me3_bytes_per_column | pass | 3.324 | ACCEPTANCE ME-3: <= 16 B per 2.5 cm column (resident accounting R) |

The harness's `table_a_1_5x` is one-sided (a pass below Table A); the "within 1.5x both ways" column
reads c-skep M2's rule. The ME-3 column verdicts use extent columns (see "Verdict").

### Table 3: palette histogram (distinct non-empty materials per brick)

| scene | payload bricks by distinct materials | 1 | 2 | 3 | 4 |
|---|---|---|---|---|---|
| W-LIT-FORT | 155,531 | 125,980 (0.810) | 29,551 (0.190) | 0 (0.000) | 0 (0.000) |
| W-LIT-CLIFF | 88,888 | 88,888 (1.000) | 0 (0.000) | 0 (0.000) | 0 (0.000) |
| W-LIT-FACADE | 23,467 | 19,061 (0.812) | 4,189 (0.179) | 171 (0.007) | 46 (0.002) |

| fixture | histogram | 1 | 2 | 3-4 | 5-8 | 9-16 | 17-255 | 256+ |
|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | payload (mixed) bricks | 125,980 | 29,551 | 0 | 0 | 0 | 0 | 0 |
| W-LIT-FORT | all non-empty bricks | 153,896 | 29,551 | 0 | 0 | 0 | 0 | 0 |
| W-LIT-CLIFF | payload (mixed) bricks | 88,888 | 0 | 0 | 0 | 0 | 0 | 0 |
| W-LIT-CLIFF | all non-empty bricks | 88,888 | 0 | 0 | 0 | 0 | 0 | 0 |
| W-LIT-FACADE | payload (mixed) bricks | 19,061 | 4,189 | 217 | 0 | 0 | 0 | 0 |
| W-LIT-FACADE | all non-empty bricks | 19,072 | 4,189 | 217 | 0 | 0 | 0 | 0 |

### Table 4: LOD 0 window (render ring 0 per tier preset) and the simulation window (context)

No ring lies inside its scene's extent (every extent is at most 11 chunks tall, ring 0 at least 49),
so the window bytes are those of the scene's chunks inside the ring, not of a filled window.

| fixture | tier preset | R (chunks) | eye | ring chunks in extent / ring chunks | ring inside extent | node chunks | R bytes (MiB) | R B / column | ÷ 9.47 (05, N1 on) | ÷ 16.9 (05, N1 off) | report 05 VRAM LOD 0 (MB) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | LOW | 24 | box_grazing_1.7m | 10,530 / 117,649 | false | 2,156 | 14,883,376 (14.19) | 3.11 | 0.328 | 0.184 | 56.0 |
| W-LIT-FORT | LOW | 24 | box_down45 | 10,935 / 117,649 | false | 2,200 | 15,174,376 (14.47) | 3.05 | 0.322 | 0.180 | 56.0 |
| W-LIT-FORT | LOW | 24 | box_aerial | 7,047 / 117,649 | false | 1,512 | 10,585,368 (10.09) | 3.30 | 0.349 | 0.195 | 56.0 |
| W-LIT-FORT | LOW | 24 | box_level | 10,935 / 117,649 | false | 2,200 | 15,174,376 (14.47) | 3.05 | 0.322 | 0.180 | 56.0 |
| W-LIT-FORT | MID | 45 | box_grazing_1.7m | 10,935 / 753,571 | false | 2,200 | 15,174,376 (14.47) | 3.05 | 0.322 | 0.180 | 225.0 |
| W-LIT-FORT | MID | 45 | box_down45 | 10,935 / 753,571 | false | 2,200 | 15,174,376 (14.47) | 3.05 | 0.322 | 0.180 | 225.0 |
| W-LIT-FORT | MID | 45 | box_aerial | 10,935 / 753,571 | false | 2,200 | 15,174,376 (14.47) | 3.05 | 0.322 | 0.180 | 225.0 |
| W-LIT-FORT | MID | 45 | box_level | 10,935 / 753,571 | false | 2,200 | 15,174,376 (14.47) | 3.05 | 0.322 | 0.180 | 225.0 |
| W-LIT-FORT | HIGH | 88 | box_grazing_1.7m | 10,935 / 5,545,233 | false | 2,200 | 15,174,376 (14.47) | 3.05 | 0.322 | 0.180 | 901.0 |
| W-LIT-FORT | HIGH | 88 | box_down45 | 10,935 / 5,545,233 | false | 2,200 | 15,174,376 (14.47) | 3.05 | 0.322 | 0.180 | 901.0 |
| W-LIT-FORT | HIGH | 88 | box_aerial | 10,935 / 5,545,233 | false | 2,200 | 15,174,376 (14.47) | 3.05 | 0.322 | 0.180 | 901.0 |
| W-LIT-FORT | HIGH | 88 | box_level | 10,935 / 5,545,233 | false | 2,200 | 15,174,376 (14.47) | 3.05 | 0.322 | 0.180 | 901.0 |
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
| W-LIT-FACADE | LOW | 24 | box_grazing_1.7m | 1,485 / 117,649 | false | 356 | 1,458,088 (1.39) | 2.64 | 0.278 | 0.156 | 56.0 |
| W-LIT-FACADE | LOW | 24 | box_down45 | 1,815 / 117,649 | false | 553 | 2,246,488 (2.14) | 3.32 | 0.351 | 0.197 | 56.0 |
| W-LIT-FACADE | LOW | 24 | box_aerial | 1,540 / 117,649 | false | 387 | 1,516,720 (1.45) | 2.64 | 0.279 | 0.157 | 56.0 |
| W-LIT-FACADE | LOW | 24 | box_level | 1,815 / 117,649 | false | 553 | 2,246,488 (2.14) | 3.32 | 0.351 | 0.197 | 56.0 |
| W-LIT-FACADE | MID | 45 | box_grazing_1.7m | 1,815 / 753,571 | false | 553 | 2,246,488 (2.14) | 3.32 | 0.351 | 0.197 | 225.0 |
| W-LIT-FACADE | MID | 45 | box_down45 | 1,815 / 753,571 | false | 553 | 2,246,488 (2.14) | 3.32 | 0.351 | 0.197 | 225.0 |
| W-LIT-FACADE | MID | 45 | box_aerial | 1,815 / 753,571 | false | 553 | 2,246,488 (2.14) | 3.32 | 0.351 | 0.197 | 225.0 |
| W-LIT-FACADE | MID | 45 | box_level | 1,815 / 753,571 | false | 553 | 2,246,488 (2.14) | 3.32 | 0.351 | 0.197 | 225.0 |
| W-LIT-FACADE | HIGH | 88 | box_grazing_1.7m | 1,815 / 5,545,233 | false | 553 | 2,246,488 (2.14) | 3.32 | 0.351 | 0.197 | 901.0 |
| W-LIT-FACADE | HIGH | 88 | box_down45 | 1,815 / 5,545,233 | false | 553 | 2,246,488 (2.14) | 3.32 | 0.351 | 0.197 | 901.0 |
| W-LIT-FACADE | HIGH | 88 | box_aerial | 1,815 / 5,545,233 | false | 553 | 2,246,488 (2.14) | 3.32 | 0.351 | 0.197 | 901.0 |
| W-LIT-FACADE | HIGH | 88 | box_level | 1,815 / 5,545,233 | false | 553 | 2,246,488 (2.14) | 3.32 | 0.351 | 0.197 | 901.0 |

| fixture | focus | focus x, z | chunks | node chunks | R bytes (MiB) |
|---|---|---|---|---|---|
| W-LIT-FORT | extent_centre | 863, 1439 | 10,935 | 2,200 | 15,174,376 (14.47) |
| W-LIT-FORT | box_grazing_1.7m | 107, 1439 | 10,935 | 2,200 | 15,174,376 (14.47) |
| W-LIT-FORT | box_down45 | 863, 1439 | 10,935 | 2,200 | 15,174,376 (14.47) |
| W-LIT-FORT | box_aerial | 172, 287 | 8,505 | 1,751 | 12,102,632 (11.54) |
| W-LIT-FORT | box_level | 863, 1439 | 10,935 | 2,200 | 15,174,376 (14.47) |
| W-LIT-CLIFF | extent_centre | 1759, 511 | 6,160 | 1,304 | 8,064,224 (7.69) |
| W-LIT-CLIFF | box_grazing_1.7m | 219, 511 | 3,808 | 790 | 4,774,384 (4.55) |
| W-LIT-CLIFF | box_down45 | 1759, 511 | 6,160 | 1,304 | 8,064,224 (7.69) |
| W-LIT-CLIFF | box_aerial | 351, 102 | 4,032 | 842 | 5,098,352 (4.86) |
| W-LIT-CLIFF | box_level | 1759, 511 | 6,160 | 1,304 | 8,064,224 (7.69) |
| W-LIT-FACADE | extent_centre | 1055, 159 | 1,815 | 553 | 2,246,488 (2.14) |
| W-LIT-FACADE | box_grazing_1.7m | 131, 159 | 1,815 | 553 | 2,246,488 (2.14) |
| W-LIT-FACADE | box_down45 | 1055, 159 | 1,815 | 553 | 2,246,488 (2.14) |
| W-LIT-FACADE | box_aerial | 211, 31 | 1,815 | 553 | 2,246,488 (2.14) |
| W-LIT-FACADE | box_level | 1055, 159 | 1,815 | 553 | 2,246,488 (2.14) |

### Table 5: comparison with B-0009's fixtures (arithmetic on the two records' counters)

| world | T B / surface voxel | surface voxels / non-empty brick | hidden-brick share | mean payload B / payload brick |
|---|---|---|---|---|
| W-LIT-FORT | 1.310 | 54.84 | 0.156 | 77.78 |
| W-LIT-CLIFF | 1.230 | 63.64 | 0.000 | 72.00 |
| W-LIT-FACADE | 1.068 | 78.05 | 0.001 | 75.89 |
| W-TG (B-0009) | 3.657 | 13.35 | 0.818 | 99.80 |
| W-RUB-M1 (B-0009) | 3.512 | 14.07 | 0.814 | 100.49 |
| W-CITY (B-0009) | 2.290 | 25.48 | 0.662 | 100.08 |
| W-TG-L (B-0009) | 4.769 | 9.68 | 0.846 | 97.86 |

B-0009's hidden-brick shares are its `unexposed_bricks_holding_ids` over its non-empty bricks
(`b_id_1.json`, `b_rep_1.json` in `results/0007-0009-m1-stage-c/`). Ratios: fort / W-CITY 0.572,
facade / W-CITY 0.466, cliff / W-TG 0.336 (T per surface voxel). For scale, Table A's supporting
counts give about 66 surface voxels per non-empty brick for its buildings scene (6.83 M surface
voxels over 72k mixed + 32k uniform bricks) and about 19.5 for terrain_grass (5.59 M over 148k +
139k); these are derived from rounded counts.

## Results: B-FMT-1 (M1 form)

### Table 6: each aid against off (960 × 544, four box views pooled), and storage checks

| fixture | config | pool bytes Δ vs off | primary steps mean (Δ) | primary eff (util) | primary B / ray | primary loads / ray | sun eff | sun B / cast ray | hit mismatches vs off |
|---|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | off | 0 | 13.485 (+0.000) | 18.22 (0.740) | 16.467 | 21.76 | 5.68 | 22.192 | 0 |
| W-LIT-FORT | cell_mask_in_blocks | 156,768 | 13.713 (+0.228) | 18.88 (0.726) | 16.871 | 22.70 | 6.77 | 22.754 | 0 |
| W-LIT-FORT | cell_mask_replacing_blocks | 156,768 | 13.152 (-0.333) | 17.42 (0.755) | 15.527 | 21.82 | 5.66 | 21.150 | 0 |
| W-LIT-FORT | exposed_only_compaction | 0 | 13.485 (+0.000) | 18.22 (0.740) | 16.467 | 21.76 | 5.68 | 22.192 | 0 |
| W-LIT-FORT | brick_summary_n5 | 93,280 | 13.485 (+0.000) | 18.22 (0.740) | 16.405 | 21.76 | 5.68 | 21.916 | 0 |
| W-LIT-FORT | occ_aligned_8 | 93,280 | 13.485 (+0.000) | 18.22 (0.740) | 16.405 | 21.76 | 5.68 | 21.916 | 0 |
| W-LIT-FORT | node_masks_interleaved | 0 | 13.485 (+0.000) | 18.22 (0.740) | 17.015 | 21.76 | 5.68 | 22.409 | 0 |
| W-LIT-CLIFF | off | 0 | 19.436 (+0.000) | 24.59 (0.790) | 18.138 | 32.97 | 14.16 | 24.503 | 0 |
| W-LIT-CLIFF | cell_mask_in_blocks | 0 | 19.487 (+0.050) | 25.10 (0.776) | 18.387 | 34.32 | 15.09 | 25.130 | 0 |
| W-LIT-CLIFF | cell_mask_replacing_blocks | 0 | 19.022 (-0.415) | 23.71 (0.802) | 16.360 | 32.74 | 13.24 | 21.630 | 0 |
| W-LIT-CLIFF | exposed_only_compaction | 0 | 19.436 (+0.000) | 24.59 (0.790) | 18.138 | 32.97 | 14.16 | 24.503 | 0 |
| W-LIT-CLIFF | brick_summary_n5 | 0 | 19.436 (+0.000) | 24.59 (0.790) | 17.931 | 32.97 | 14.16 | 24.201 | 0 |
| W-LIT-CLIFF | occ_aligned_8 | 0 | 19.436 (+0.000) | 24.59 (0.790) | 17.931 | 32.97 | 14.16 | 24.201 | 0 |
| W-LIT-CLIFF | node_masks_interleaved | 0 | 19.436 (+0.000) | 24.59 (0.790) | 19.073 | 32.97 | 14.16 | 24.830 | 0 |
| W-LIT-FACADE | off | 0 | 13.466 (+0.000) | 16.90 (0.797) | 11.012 | 24.23 | 3.28 | 19.953 | 0 |
| W-LIT-FACADE | cell_mask_in_blocks | 30,928 | 13.427 (-0.039) | 16.90 (0.794) | 11.466 | 24.86 | 3.75 | 20.669 | 0 |
| W-LIT-FACADE | cell_mask_replacing_blocks | 30,928 | 13.214 (-0.251) | 16.17 (0.817) | 10.562 | 24.06 | 3.14 | 19.396 | 0 |
| W-LIT-FACADE | exposed_only_compaction | 0 | 13.466 (+0.000) | 16.90 (0.797) | 11.012 | 24.23 | 3.28 | 19.953 | 0 |
| W-LIT-FACADE | brick_summary_n5 | 16,048 | 13.466 (+0.000) | 16.90 (0.797) | 10.788 | 24.23 | 3.28 | 19.589 | 0 |
| W-LIT-FACADE | occ_aligned_8 | 16,048 | 13.466 (+0.000) | 16.90 (0.797) | 10.788 | 24.23 | 3.28 | 19.589 | 0 |
| W-LIT-FACADE | node_masks_interleaved | 0 | 13.466 (+0.000) | 16.90 (0.797) | 12.025 | 24.23 | 3.28 | 20.450 | 0 |

| fixture | config | pool bytes Δ (%) | primary B / ray Δ | primary eff Δ (%) | primary mean steps Δ | sun B / cast ray Δ | sun eff Δ (%) |
|---|---|---|---|---|---|---|---|
| W-LIT-FORT | cell_mask_in_blocks | +156,768 (+1.03) | +0.403 | +0.658 (+3.61) | +0.228 | +0.562 | +1.083 (+19.05) |
| W-LIT-FORT | cell_mask_replacing_blocks | +156,768 (+1.03) | -0.941 | -0.806 (-4.42) | -0.333 | -1.042 | -0.028 (-0.50) |
| W-LIT-FORT | exposed_only_compaction | +0 (+0.00) | +0.000 | +0.000 (+0.00) | +0.000 | +0.000 | +0.000 (+0.00) |
| W-LIT-FORT | brick_summary_n5 | +93,280 (+0.61) | -0.063 | +0.000 (+0.00) | +0.000 | -0.276 | +0.000 (+0.00) |
| W-LIT-FORT | occ_aligned_8 | +93,280 (+0.61) | -0.063 | +0.000 (+0.00) | +0.000 | -0.276 | +0.000 (+0.00) |
| W-LIT-FORT | node_masks_interleaved | +0 (+0.00) | +0.547 | +0.000 (+0.00) | +0.000 | +0.218 | +0.000 (+0.00) |
| W-LIT-CLIFF | cell_mask_in_blocks | +0 (+0.00) | +0.250 | +0.507 (+2.06) | +0.050 | +0.627 | +0.931 (+6.57) |
| W-LIT-CLIFF | cell_mask_replacing_blocks | +0 (+0.00) | -1.778 | -0.880 (-3.58) | -0.415 | -2.873 | -0.920 (-6.50) |
| W-LIT-CLIFF | exposed_only_compaction | +0 (+0.00) | +0.000 | +0.000 (+0.00) | +0.000 | +0.000 | +0.000 (+0.00) |
| W-LIT-CLIFF | brick_summary_n5 | +0 (+0.00) | -0.207 | +0.000 (+0.00) | +0.000 | -0.302 | +0.000 (+0.00) |
| W-LIT-CLIFF | occ_aligned_8 | +0 (+0.00) | -0.207 | +0.000 (+0.00) | +0.000 | -0.302 | +0.000 (+0.00) |
| W-LIT-CLIFF | node_masks_interleaved | +0 (+0.00) | +0.935 | +0.000 (+0.00) | +0.000 | +0.327 | +0.000 (+0.00) |
| W-LIT-FACADE | cell_mask_in_blocks | +30,928 (+1.38) | +0.454 | +0.002 (+0.01) | -0.039 | +0.715 | +0.463 (+14.09) |
| W-LIT-FACADE | cell_mask_replacing_blocks | +30,928 (+1.38) | -0.450 | -0.727 (-4.30) | -0.251 | -0.557 | -0.149 (-4.53) |
| W-LIT-FACADE | exposed_only_compaction | +0 (+0.00) | +0.000 | +0.000 (+0.00) | +0.000 | +0.000 | +0.000 (+0.00) |
| W-LIT-FACADE | brick_summary_n5 | +16,048 (+0.71) | -0.223 | +0.000 (+0.00) | +0.000 | -0.364 | +0.000 (+0.00) |
| W-LIT-FACADE | occ_aligned_8 | +16,048 (+0.71) | -0.223 | +0.000 (+0.00) | +0.000 | -0.364 | +0.000 (+0.00) |
| W-LIT-FACADE | node_masks_interleaved | +0 (+0.00) | +1.013 | +0.000 (+0.00) | +0.000 | +0.497 | +0.000 (+0.00) |

| fixture | primary rays | sun rays cast | base walk == mode B (rays checked; mismatches) | modelled base layout == blobs (mismatching nodes) | payload bricks | payload bytes | cell mask raw B | brick summary raw B | exposed-only bricks chosen | exposed-only raw Δ B | verdict |
|---|---|---|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | 2,088,960 | 921,254 | 3,010,214; 0 | 0 | 155,531 | 12,097,484 | 1,244,248 | 622,124 | 0 | 0 | pass |
| W-LIT-CLIFF | 2,088,960 | 1,020,353 | 3,109,313; 0 | 0 | 88,888 | 6,399,936 | 711,104 | 355,552 | 0 | 0 | pass |
| W-LIT-FACADE | 2,088,960 | 415,810 | 2,504,770; 0 | 0 | 23,467 | 1,780,984 | 187,736 | 93,868 | 0 | 0 | pass |

| fixture | pool bytes: base | pool bytes: cell_mask | pool bytes: brick_summary | pool bytes: exposed_only |
|---|---|---|---|---|
| W-LIT-FORT | 15,174,384 | 15,331,152 | 15,267,664 | 15,174,384 |
| W-LIT-CLIFF | 8,064,224 | 8,064,224 | 8,064,224 | 8,064,224 |
| W-LIT-FACADE | 2,246,496 | 2,277,424 | 2,262,544 | 2,246,496 |

The cell mask costs 0 pool bytes on the cliff: every cliff payload is 72 B, which the blob pads to
80 B (16-byte granules per payload, `fmt.rs` `node_layout`), and 72 + 8 = 80 (raw bytes 711,104;
pool unchanged).

## Run environment

### Table 7: records (wall and CPU seconds are context, not results)

| fixture | record | start (UTC) | end (UTC) | 1-min load start / end | steal ticks | timing status | wall s | CPU s | git commit | dirty |
|---|---|---|---|---|---|---|---|---|---|---|
| W-LIT-FORT | world | 2026-12-16T11:43:11Z | 2026-12-16T11:43:22Z | 4.76 / 4.8 | 46 | not measured | 11.0 | 10.8 | c7afd52dfb88 | false |
| W-LIT-FORT | surface_pass | 2026-12-16T11:43:22Z | 2026-12-16T11:43:23Z | 4.8 / 4.8 | 0 | not measured | 0.1 | 0.1 | c7afd52dfb88 | false |
| W-LIT-FORT | b_rep_1 | 2026-12-16T11:43:23Z | 2026-12-16T11:43:23Z | 4.8 / 4.8 | 1 | not measured | 0.0 | 0.0 | c7afd52dfb88 | false |
| W-LIT-FORT | b_fmt_1 | 2026-12-16T11:43:23Z | 2026-12-16T11:44:07Z | 4.8 / 7.08 | 169 | not measured | 44.0 | 46.4 | c7afd52dfb88 | false |
| W-LIT-CLIFF | world | 2026-12-16T11:44:07Z | 2026-12-16T11:44:18Z | 7.08 / 6.92 | 55 | not measured | 11.1 | 10.6 | c7afd52dfb88 | false |
| W-LIT-CLIFF | surface_pass | 2026-12-16T11:44:18Z | 2026-12-16T11:44:18Z | 6.92 / 6.92 | 0 | not measured | 0.1 | 0.1 | c7afd52dfb88 | false |
| W-LIT-CLIFF | b_rep_1 | 2026-12-16T11:44:18Z | 2026-12-16T11:44:18Z | 6.92 / 6.92 | 1 | not measured | 0.0 | 0.0 | c7afd52dfb88 | false |
| W-LIT-CLIFF | b_fmt_1 | 2026-12-16T11:44:18Z | 2026-12-16T11:45:27Z | 6.92 / 8.84 | 282 | not measured | 68.8 | 68.9 | c7afd52dfb88 | false |
| W-LIT-FACADE | world | 2026-12-16T11:45:27Z | 2026-12-16T11:45:29Z | 8.84 / 8.84 | 11 | not measured | 2.5 | 2.3 | c7afd52dfb88 | false |
| W-LIT-FACADE | surface_pass | 2026-12-16T11:45:29Z | 2026-12-16T11:45:29Z | 8.84 / 8.84 | 0 | not measured | 0.0 | 0.0 | c7afd52dfb88 | false |
| W-LIT-FACADE | b_rep_1 | 2026-12-16T11:45:29Z | 2026-12-16T11:45:29Z | 8.84 / 8.84 | 0 | not measured | 0.0 | 0.0 | c7afd52dfb88 | false |
| W-LIT-FACADE | b_fmt_1 | 2026-12-16T11:45:29Z | 2026-12-16T11:46:09Z | 8.84 / 8.95 | 164 | not measured | 39.4 | 44.9 | c7afd52dfb88 | false |

| fixture | complete | reduced parameters | peak RSS (VmHWM, B) | content hash | extent (chunks) | workers | argv |
|---|---|---|---|---|---|---|---|
| W-LIT-FORT | false | 0 | 722,903,040 | `4ba9fa20ae691c0a` | 27 x 9 x 45 | 2 | `--world W-LIT-FORT --out /tmp/claude-0/s/285910156668/scratchpad/run0011/stage-c --only rep,fmt` |
| W-LIT-CLIFF | false | 0 | 465,465,344 | `a2a5d495ac263976` | 55 x 7 x 16 | 2 | `--world W-LIT-CLIFF --out /tmp/claude-0/s/285910156668/scratchpad/run0011/stage-c --only rep,fmt` |
| W-LIT-FACADE | false | 0 | 263,766,016 | `ea3906e6c4948265` | 33 x 11 x 5 | 2 | `--world W-LIT-FACADE --out /tmp/claude-0/s/285910156668/scratchpad/run0011/stage-c --only rep,fmt` |

`complete` is false because `--only rep,fmt` runs B-REP-1 and B-FMT-1 only (no gate 2, B-AADF-1 or
B-ID-1 on these scenes). The content hashes equal the ignored goldens' (`goldens.log`) and
`fixture_stats`' (`fixture_stats-<scene>.json`, which also record `git_commit` `c7afd52`).

## Verdicts per criterion

| Criterion (source) | Scene | Verdict | Evidence |
|---|---|---|---|
| B-REP-LIT: within 1.5× of report 01 Table A, T per surface voxel, as B-0009 (harness, one-sided) | W-LIT-FORT | pass | 1.310 B vs buildings 1.11 B: 1.180× (Table 2) |
| same | W-LIT-CLIFF | pass | 1.230 B vs terrain_grass 2.94 B: 0.418× (Table 2) |
| same | W-LIT-FACADE | pass | 1.068 B vs buildings 1.11 B: 0.962× (Table 2) |
| c-skep M2's rule read two-sided ("differ by more than 1.5×") | W-LIT-FORT | within | 1.180× |
| same | W-LIT-CLIFF | **outside (below)** | 0.418× (1 / 0.418 = 2.39×); 1.108× against buildings |
| same | W-LIT-FACADE | within | 0.962× |
| ME-3: ≤ 3.0 B per surface voxel (resident, R) | all | pass | 1.508 / 1.425 / 1.226 B (fort / cliff / facade) |
| ME-3: ≤ 16 B per 2.5 cm column (resident, R; extent columns) | all | pass, **not representative** | 3.05 / 2.24 / 3.32 B per extent column; per occupied column 11.60 / 3.81 / 48.05 B |
| B-REP-LIT: raw-mode bricks | all | recorded | 0 / 0 / 0 |
| B-REP-LIT: palette histogram over payload bricks; hidden-brick share | all | recorded | Table 3; 0.156 / 0.000 / 0.001 |
| B-REP-LIT: bytes at the LOD 0 window | all | recorded (lower bounds: no ring inside its extent) | Table 4 |
| B-FMT-1 (M1 form): walk and layout checks | all | pass; keep/drop **not decided** (B-ISA, M3) | Table 6 |
| ADR 0020 W-LIT follow-up: an openly licensed **interior** scene | - | **not met** | no interior scene; Sponza not used (licence) |

## Not measured

- **Any timing.** Wall and CPU seconds in the records are context on a loaded VM (load 4.76–8.95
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
- **The size of the face-plane doubling's effect:** 24.5% of the facade's triangle area (3.0% of the
  fort's) lies on voxel faces and becomes 2 voxels thick; its effect on bytes per surface voxel is
  not measured (direction: see below).
- Other placements (sub-voxel offsets, rotations) and other voxel sizes.

## What this decides and what it does not

- **Decides (B-REP-LIT as B-0009 judges B-REP-1):** on the two built-structure scenes, B8P costs
  1.068–1.310 B per surface voxel in accounting T, within 1.5× of Table A's buildings scene either
  way (0.962–1.180×); resident R is 1.226–1.508 B, under ME-3's 3.0 B. The cliff costs 1.230 B (T),
  0.418× Table A's terrain scene: outside c-skep M2's band **below**, so by that rule's wording the
  VRAM rows are re-derived, which B-0009 already requires (ADR 0027 in preparation); this record
  only adds that published geometry of this kind costs less per surface voxel than Table A's
  terrain.
- **Why the scenes are cheaper per surface voxel than B-0009's fixtures** (Table 5): they carry many
  more surface voxels per non-empty brick (54.84–78.05, against 9.68–25.48 on B-0009's fixtures and
  about 66 on Table A's buildings), few hidden bricks (0.000–0.156, against 0.662–0.846), and small
  palettes (81–100% of payload bricks hold one material, none more than four), so a payload brick
  averages 72.00–77.78 B against 97.86–100.49 B. A one-material partial brick is 72 B (header, `occ`
  and one padded palette entry, 0 index bits; every cliff payload brick is one, mean exactly 72.00).
  The fort's interior is one material (stone_a), so most of its 28,559 hidden bricks are inline
  uniform bricks (27,916) that carry no payload.
- **Biases of these numbers (all towards fewer bytes per surface voxel):**
  - Geometry only: a finer material partition (texture-derived materials) can only add palette
    entries and index bits per brick and turn uniform bricks into payload bricks, so these bytes are
    a lower bound for the same geometry with richer materials (B8P has no raw mode below 256
    materials per brick, and no brick here exceeds 4).
  - The cliff is an open shell 1–2 voxels thick with no rock behind it (30 interior voxels) and one
    material; a cliff in a world has a solid interior with strata, as Table A's terrain and W-TG do.
  - Planes on voxel faces become 2 voxels thick: in such a brick the surface voxels double while the
    payload of a one-material brick does not change, which lowers bytes per surface voxel (24.5% of
    the facade's area, 3.0% of the fort's; size not measured).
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
    primary ray on all three (+0.547 to +1.013 B).
  - Licences beyond what is stated: Poly Haven's CC0 1.0 is recorded as stated, not as fetched.

## Filing

- The run wrote into scratch directories (`/tmp/claude-0/s/285910156668/scratchpad/run0011/`):
  assets in `assets/`, harness records in `stage-c/<scene>/`, logs in `logs/`. The results directory
  holds copies: each scene's `world.json`, `surface_pass.json`, `b_rep_1.json`, `b_fmt_1.json` and
  `summary.json`; `verdicts.tsv`; `stage-c.log` (the driver's stdout and stderr, including cargo and
  every harness process, plus its exit line); `fetch.log` and `goldens.log` (each with its exit
  line); `fixture_stats-<scene>.json`; `w-lit-planes.json`; `run-start-end.txt` (commit, `git
  status` count, `date -u`, `uname`, CPU model, `nproc`, `free -b`, `/proc/loadavg` and `rustc
  --version` at the start, and `date -u` and `/proc/loadavg` at stage C's start and end).
- The ADR 0004 §9 fields that the harness writes as `null` were filled with
  `tools/m1/stage-c-fill.py <scene dir> stage-c.log 0 "<note>"`, one call per scene, as B-0009 did:
  `exit_status` 0 (the driver runs under `set -euo pipefail`, went on after every scene and exited
  0), `stderr_tail` (the process's `m1_stage_c: <scene>:` lines of `stage-c.log`) and
  `artifact_exists` true; `provenance_note` says so and that the files were copied unchanged apart
  from these four fields. The records' `command` and `argv` name the scratch output directory.
- The assets are not committed; `fetch.log` has their URLs, sizes and SHA-256, which equal the pins.
- Every committed result file is text and under 20 kB.

## Raw data

`results/0011-b-rep-lit/<scene>/`: `b_rep_1.json` (counts, both accountings, Table A context, hidden
bricks, palette histogram, occupied columns, windows, verdicts), `surface_pass.json`,
`b_fmt_1.json`, `world.json` (with the `w_lit` object: asset, files, material table, placement,
shell and interior voxels) and `summary.json`; the run-level files listed under "Filing".
