# vx-fixtures

The M1 test-fixture worlds of ADR 0020's Follow-ups and SYNTHESIS §3.1, generated
deterministically and built through `vx-voxel`'s world builder (`VoxelWorld::build`, canonical
at build: Empty / Uniform / Node chunks, ADR 0020 §4), **LOD 0 only**:

| Fixture | `FixtureId` | Extent (voxels) | Chunks | Content |
|---|---|---|---|---|
| W-TG | `WTg` | 4,096 × 512 × 4,096 (102.4 × 12.8 × 102.4 m) | 64 × 8 × 64 | terrain, grass blades, rock outcrops, a scattered rubble field (SYNTHESIS §2.1's W0) |
| W-RUB-M1 | `WRubM1` | 4,096 × 512 × 4,096 | 64 × 8 × 64 | W-TG plus the 10 m rubble pile (SYNTHESIS §2.1's W1); no DS4 debris |
| W-CITY | `WCity` | 10,240 × 1,024 × 10,240 (256 × 25.6 × 256 m) | 160 × 16 × 160 | 8 × 8 copies of report 03's building on flat ground with streets |
| W-TG-L | `WTgL` | 16,384 × 1,024 × 16,384 (409.6 × 25.6 × 409.6 m) | 256 × 16 × 256 | W-TG's generator on the large extent |

Every extent starts at voxel (0, 0, 0), is chunk-aligned and has at most 2¹⁵ voxels per axis.

The **W-LIT scenes** (ADR 0020 Follow-ups "W-LIT", for B-REP-LIT) are published glTF models
voxelised at 2.5 cm, not generated; their assets are downloaded separately and checked against
pinned SHA-256 (section [W-LIT](#w-lit-w-lit-fort-w-lit-cliff-w-lit-facade)):

| Fixture | `LitScene` | Domain (voxels) | Chunks | Content |
|---|---|---|---|---|
| W-LIT-FORT | `Fort` | 1,710 × 551 × 2,859 | 27 × 9 × 45 | Poly Haven `modular_fort_01`: a stone fort kit (walls, towers, gate), CC0 |
| W-LIT-CLIFF | `Cliff` | 3,475 × 444 × 974 | 55 × 7 × 16 | Poly Haven `coastal_cliff_04`: a scanned rock cliff (open shell), CC0 |
| W-LIT-FACADE | `Facade` | 2,066 × 684 × 271 | 33 × 11 × 5 | Poly Haven `modular_urban_apartments_facade`: an apartment facade kit, CC0 |

Two more W-LIT scenes come from the pbrt-v4 scene repository `mmp/pbrt-v4-scenes` (record 0013;
section [W-LIT pbrt](#w-lit-pbrt-w-lit-bath-w-lit-bistro)), read by a pbrt-v4 subset reader:

| Fixture | `PbrtLitScene` | Domain (voxels) | Chunks | Content |
|---|---|---|---|---|
| W-LIT-BATH | `Bath` | 455 × 306 × 552 | 8 × 5 × 9 | `contemporary-bathroom`: a bathroom **interior** by Mareck via Blend Swap; "CC Zero (Public Domain)" as the repository states it (stated, not independently verified) |
| W-LIT-BISTRO | `Bistro` | 2,050 × 1,099 × 2,050 | 32 × 18 × 32 | `bistro/bistro_cafe.pbrt`: a square column region, 51.2 m wide (81.92 scene units at the inferred 0.625 m per unit: record 0013, RV1), of Amazon Lumberyard's Bistro **exterior** (ORCA), CC BY 4.0 |

## Who may depend on it

Test and benchmark support, layer L3 (tooling), beside `vx-bench` (ADR 0026 L50, which amends
ADR 0003 §1–§2): it depends on `vx-core` and `vx-json` (L0; `vx-json` for the JSON reports and
the glTF reader) and on `vx-voxel` and `vx-jobs` (L1) only, and on no third-party crate (its
SHA-256, glTF, PLY and pbrt readers are written here, standard library only). **Only
`[dev-dependencies]`, examples, benches and tools may depend on `vx-fixtures`**; an engine crate
must never list it under `[dependencies]`. Its material ids are provisional and its generators
exist for measurements and tests; they are not the engine's procedural generation (vx-gen).
`#![forbid(unsafe_code)]`; every public item is documented.

## API

| item | what |
|---|---|
| `FixtureId::{WTg, WRubM1, WCity, WTgL}` | `ALL`, `name()` (`"W-TG"`, ...), `from_name` (ASCII case-insensitive), `size_chunks`, `extent` |
| `Fixture { id, seed }` | `canonical(id)` (seed `CANONICAL_SEED` = 0), `build(&JobSystem)`, `build_region(Extent, &JobSystem)` (a sub-box, `FixtureError::RegionOutside` if not inside), `chunk(key)` (one chunk alone; empty outside the extent; panics for `lod > 0`), `chunks(&keys, &JobSystem)` (same rules), `material(p)` (the point function), `views()`, `tg_gen()`, `city_gen()` |
| `generate` | `ColumnGen` (column data + voxel rule), `gen_chunk` (the per-chunk pure function), `gen_chunks` (parallel), `WindowSource` (the `WorldSource` for the builder), `build_world` |
| `tg`, `city`, `building` | the generators (`TgGen`, `CityGen`) and report 03's building (`building::part`, `material`) |
| `materials` | provisional ids and the per-voxel material rules (`// STUB`) |
| `noise` | the prototype noise family (bit-identical port) and the engine family (`rng64`, Q16 value noise) |
| `views` | `View` (eye, yaw, pitch, vfov, hfov, image size) and the per-fixture views |
| `stats` | `WorldCounts` (chunks and bricks by kind, payload bytes, distinct materials per brick, voxels per material; JSON), `peak_rss_bytes` (VmHWM) |
| `lit` | `LitScene::{Fort, Cliff, Facade}` (`ALL`, `name`, `from_name`, `spec`: pinned files, URLs, SHA-256, triangle count, material table, interior material), `LitFixture` (`load(scene, dir)` checks size and SHA-256 before parsing, `load_from_env` reads `VX_W_LIT_DIR`, `from_mesh`, `extent`, `build(&JobSystem)`, `material(p)`, `voxels()`), `verify`, `read_mesh`, `LitError` |
| `gltf` | minimal glTF 2.0 reader: `Document::parse` / `load`, `triangles(&bin)` → `TriangleMesh` (world-space positions in f64, triangles with their primitive's material); typed `GltfError` |
| `voxelize` | conservative triangle voxeliser and solidification: `place`, `TriSat`, `voxelize` (and `voxelize_brute_force`), `fill_outside` (and `fill_outside_brute_force`), `VoxelScene` |
| `sha256` | FIPS 180-4 SHA-256 (`sha256`, `Sha256`, `hex`), tested on the NIST vectors |
| `lit_pbrt` | `PbrtLitScene::{Bath, Bistro}` (`name`, `from_name`, `top_file`, `triangles`, `is_interior`, `is_region`, `metres_per_unit`, `licence`, `attribution`), `pins` / `parse_pins` (`tools/m1/w-lit-pbrt.pins`, compiled in), `read_scene` / `read_scene_pinned` / `read_pinned` (every file checked against the pins before parsing; the first two convert to metres with `scale_to_metres`), `choose_region`, `load` / `load_from_env` → `LitFixture`, `PbrtInfo`, `triangle_hash` |
| `pbrt` | pbrt-v4 scene subset reader: `parse_scene` → `PbrtScene` (shapes in world space, named materials, camera); typed `PbrtError` with file and line |
| `ply` | binary little-endian triangle PLY reader (the pinned files' layout): `read_ply` → `PlyMesh`; typed `PlyError`; `write_ply` for tests and tools |
| `loop_subdiv` | pbrt-v4's `LoopSubdivide` (`loop_subdivide`, `MAX_FACES`), typed `SubdivError` |
| example `fixture_stats` | builds one fixture (or W-LIT scene) and prints its statistics as JSON |
| example `w_lit_review` | independent checks of a W-LIT scene: voxel-space triangle hash, sub-box dumps for `tools/m1/w-lit-oracle.py`, a face-plane census, a breadth-first solidification check |
| example `w_lit_pbrt_review` | the same for W-LIT-BATH and W-LIT-BISTRO: triangle hashes, region candidates, interior votes, sub-box dumps for `tools/m1/w-lit-pbrt-oracle.py`, a breadth-first check of every domain voxel |

## Contract

* **Chunk locality.** The content of a chunk is a pure function of (fixture, seed, chunk key):
  `generate::gen_chunk` reads only the chunk's own 64 × 64 columns (each a pure function of the
  column) and per-voxel hashes. A world built over a sub-box equals that sub-box of the full
  world (`tests/fixtures.rs::chunk_locality`).
* **Worker-count independence.** Chunks are generated on `vx-jobs` (`for_each_ordered_with`,
  results in item order); the builder reads them sequentially in Morton order. 0, 1 and 3 workers
  give the same `content_hash` (`worker_count_independence`; the window size never matters,
  `generate::tests::window_source_matches_direct_sampling_for_any_window`).
* **Bit-reproducible arithmetic.** Integer hashing and integer Q16 noise everywhere except the
  prototype noise that defines the W-TG family's shape, which is f32 restricted to IEEE basic
  operations (add, sub, mul, div, sqrt, compare, conversions) in the prototype's evaluation
  order: no transcendental function, no `mul_add` (ADR 0002 §4). The views use
  `vx_core::dmath::atan` for the vertical field of view. Debug and release builds give the same
  sub-box goldens (the default tests run in both, see the run records).
* **Built canonically.** Every world is built by `VoxelWorld::build` through
  `generate::WindowSource`; the source's `chunk_hint` reports all-empty and single-material chunks
  (Empty / Uniform entries), every other chunk is sampled voxel by voxel in N2 order.
* **Seed.** Seed 0 (canonical) reproduces the prototypes' occupancy bit for bit. Another seed
  changes the whole fixture (shape and materials, `determinism_and_seed`).

### How generation runs

`VoxelWorld::build` visits the chunks in Morton order and asks `chunk_hint`, then `material(p)`.
`WindowSource` generates 4,096 consecutive Morton chunks at a time (`DEFAULT_WINDOW`: one
16³-chunk Morton cube in W-CITY and W-TG-L, two 16 × 8 × 16 blocks in W-TG and W-RUB-M1, so a
window always holds whole chunk columns): first the column data of every chunk column of the
window, then every chunk (its non-empty bricks as canonical B8P encodings), both on the job
system. `material(p)` then decodes the current brick. The builder's per-voxel sampling is
sequential, so the measured generation is mostly single-threaded (see the run records).

## The W-TG family (W-TG, W-RUB-M1, W-TG-L)

### Source and choice

SYNTHESIS §2.1 measured two worlds built by
`docs/research/prototypes/proto-synthesis/aadf_vs_masks/src/main.rs`: `build_grid(false)` (its
**W0**) and `build_grid(true)` (its **W1**, with the pile). The fixture shape is a bit-identical
port of `build_grid(pile)`: W-TG = W0, W-RUB-M1 = W1.

`docs/research/prototypes/proto-rendering/trace_bench/src/main.rs`'s `build()` generates the same
W0: compared line by line, the column loop (terrain, outcrops, blades), the rubble field and the
debris rule are identical (`hash`, `rnd`, `vnoise2`, `fbm` too); only comments and line breaks
differ. The differences between the two prototypes are:

| | `aadf_vs_masks::build_grid` | `trace_bench::build` |
|---|---|---|
| pile | optional (`pile: bool`), `SITE`, `PILE_R`, `PILE_H` | none |
| output | grid + bricks (`Vec<[u64; 8]>`) | `World` with grid, bricks and AADF |
| views | 4 views around the pile site, rendered on W1, eye in f64 | 4 views on W0, eye in f32 |
| measured in | SYNTHESIS §2.1 (`err_synth.txt`: `W0 ... mixed 797465`, `W1 ... mixed 827728`) | report 02's trace benchmarks |

The port follows `build_grid` because it is the one SYNTHESIS §2.1 measured and the only one with
the pile; for W-TG both give the same voxels. The independent check is the prototype's recorded
output: the full W-TG has exactly **797,465** non-empty non-full bricks and the full W-RUB-M1
**827,728** (`full_w_tg`, `full_w_rub_m1`; `node_partial` in `fixture_stats`).

### Hash and noise

The prototype's local `hash` (a SplitMix64 finalizer after a golden-ratio add) is kept in
`noise::proto_hash` because the fixture must be bit-identical to the measured worlds: `vx-core`
has no SplitMix64 finalizer, and its `rng64` (Philox) or `xxh64` would change every voxel. A seed
enters as `k = seed · 0x9E37_79B9_7F4A_7C15` (wrapping) XORed into every hash input; seed 0
gives `k = 0`, the prototype's streams. `floor` is an exact integer conversion
(`noise::floor_i64`, tested against `f32::floor`). Unit tests compare `rnd`, `vnoise2` and `fbm`
bit for bit against verbatim copies of the prototype functions, the column values `(h, g, rt)`
of 8 regions of 64 × 64 columns (both pile settings, WY 512 and 1024) and every voxel of two
64 × 512 × 64 regions (rubble-field edge, pile) against a verbatim copy of `build_grid`'s loops,
and an ignored test compares all 16.7 M columns of the 4096² area for both pile settings.

### Parameters and their provenance

All from `build_grid` (voxels; `WY` = extent height):

| parameter | value | source |
|---|---|---|
| terrain | `y = 160 + 200 fbm(x/2048, z/2048, 1, 4) + 14 fbm(x/24, z/24, 2, 3) + 2 (rnd(x, z, 3) − 0.5)` | `build_grid` column loop |
| rock outcrops | `r = vnoise2(x/300, z/300, 9)`; `r > 0.72` → `y += 900 (r − 0.72)` | same |
| terrain top | `h = clamp(y, 1, WY − 20) as u16` | same |
| grass blades | `rnd(x, z, 5) < 0.25` → blade top `g = h + 2 + hash(7919 x + z) % 9` | same |
| rubble field | x, z in 1024..2224: `rt = min(h + max(60 + 120 fbm(x/160, z/160, 21, 3) + 40 fbm(x/20, z/20, 22, 2), 0), WY − 2)`, no blades | same (`in_rubble`) |
| pile (W-RUB-M1) | site (2900, 2900), radius 400 (10 m), height 120 (3 m): `d = dist / 400 < 1` → `rt = max(rt, min(h + 120 (1 − d)(0.75 + 0.5 vnoise2(x/30, z/30, 77)), WY − 2))` | `SITE`, `PILE_R`, `PILE_H`; `powi(2)` is written `dx * dx` (one rounding, identical) |
| debris | voxel non-empty if `y ≤ rt` and `hash((x>>2)·0x9E37 ^ (y>>2)·0x85EB_CA6B ^ (z>>2)·0xC2B2_AE35) % 100 < 45` | `debris` closure |
| occupancy | `y ≤ h ∨ y ≤ g ∨ (y ≤ rt ∧ debris)` | brick loop |
| WY | 512 (W-TG, W-RUB-M1), 1024 (W-TG-L) | `WY`; W-TG-L: the literal reading of "the same generator at 16384 × 1024 × 16384" (the clamps follow the extent height) |

Inside the 4096² area, W-TG-L's voxels below y = 512 equal W-TG's and the voxels above are
empty: the column rule depends on `WY` only through the clamps, and no clamp binds anywhere in
W-TG (h ≤ 461 and every column top ≤ 471 over all 16.7 M columns, ignored
`all_columns_equal_the_prototype`; `w_tg_l_extends_w_tg` compares a sub-box voxel by voxel).

### Materials

The prototypes have occupancy only. Materials follow report 01's terrain and rubble scenes
(`materials`, table there): a column with `r > 0.72` (rock outcrop) is bare strata; a rubble-field
column has bare dirt (with pebbles) up to its top; every other column has a turf top voxel; the
dirt layer is `dirt_depth` = 12–23 voxels including the top, with 3 % pebble voxels; below it
three strata in bands of 24 voxels with a warp of 0–19 voxels; blades are grass A or B per blade
with a 1 % flower tip; each 4³ debris cell takes one material from report 01's rubble list
(brick 2, mortar 1, concrete 3, wood 1, glass 1, steel 1, dirt 1 out of 10).

### Views

`trace_bench`'s four views on W-TG and W-TG-L, `aadf_vs_masks`' four views on W-RUB-M1 (it
renders them on W1). Eye: `(x + 0.5, min(ground + above, WY − 1), z + 0.5)` with `ground` the
topmost non-empty voxel of the column (blades and debris count), as both prototypes do. Image
960 × 544, horizontal field of view 90°, vertical `2 atan(544/960) = 59.0776°`. Basis and pixel
convention: `views` module documentation (the prototypes', including their mirrored `right`).

| fixture | view | column (x, z) | above (voxels) | yaw ° | pitch ° | eye (canonical seed) |
|---|---|---|---|---|---|---|
| W-TG | grazing_1.7m | (2048, 600) | 68 | 0 | −4 | (2048.5, 267, 600.5) |
| W-TG | down45_3m | (1500, 1500) | 120 | 40 | −45 | (1500.5, 508, 1500.5) |
| W-TG | aerial_25m | (400, 400) | 1000 | 45 | −20 | (400.5, 511, 400.5): clamped to WY − 1 |
| W-TG | rubble_1.7m | (1624, 900) | 68 | 0 | −8 | (1624.5, 238, 900.5) |
| W-RUB-M1 | site_grazing_20m | (2900, 2100) | 68 | 0 | −4 | (2900.5, 214, 2100.5) |
| W-RUB-M1 | site_aerial_25m | (2200, 2200) | 1000 | 45 | −30 | (2200.5, 511, 2200.5): clamped to WY − 1 |
| W-RUB-M1 | near_site_look_away | (2900, 3400) | 68 | 0 | −4 | (2900.5, 246, 3400.5) |
| W-RUB-M1 | far_from_site | (600, 3600) | 68 | 90 | −4 | (600.5, 255, 3600.5) |
| W-TG-L | as W-TG | | | | | as W-TG, except aerial_25m at y = 1023 (clamped to WY − 1) |

The prototypes' "25 m" aerial views are clamped to y = 511: the ground below is at y = 178
(W-TG, at (400, 400)) and y = 211 (W-RUB-M1, at (2200, 2200)), so the eye is 8.3 m and 7.5 m above
it; in W-TG-L (WY = 1024) the clamp is y = 1023, 21.1 m above the ground.

## W-CITY

The prototypes define no city; every parameter is chosen here (`city` module documentation):

| parameter | value | why |
|---|---|---|
| extent | 10,240 × 1,024 × 10,240 | 256 m square as SYNTHESIS §3.1 sizes W-CITY; 25.6 m tall (as W-TG-L) so the aerial eye is inside |
| grid | 8 × 8 cells of 1,280 voxels (32 m = 20 chunks) | 8 × 8 buildings over 256 m |
| building | report 03's building, unrotated, foundation corner at `(1280 i + 384, 64, 1280 j + 384)` | chunk-aligned, so its bricks hold nothing else and its counts are exactly 03's; not rotated because its windows are asymmetric |
| walls | masonry (report 01's brick and mortar pattern) with probability 1/2 per building (`rng64` stream `0xC1_0001`), else concrete; slabs, columns, foundation concrete | material variety per building; voxel counts unchanged |
| streets | along every cell boundary; `d = min(u, 1279 − u, v, 1279 − v)` with `u = x mod 1280`, `v = z mod 1280` | symmetric about the cell centre |
| road | `d < 160`: 8 m wide, top y = 63, 4 voxels of paving setts 9 × 9 with mortar joints | two lanes at human scale |
| curb | `160 ≤ d < 168`: 20 cm of stone A, top y = 69 (15 cm above the road) | a typical curb |
| sidewalk | `168 ≤ d < 240`: 1.8 m, top y = 69, 4 voxels of concrete slabs 39 × 39 with mortar joints | |
| yard | `d ≥ 240` outside the footprint: turf, top y = 69 + (4 fbm_q16(cell 128, 2 octaves) >> 16) (0–3 voxels), blades on 1/4 of the columns, 2–10 voxels tall, report 01's blade materials | W-TG's grass, shorter |
| under the building | bare dirt, top y = 63, under the 20 cm foundation slab at y 64..72 | |
| ground below the surface | report 01's dirt layer and strata (`materials::ground_material`) | as W-TG |

Between two buildings lie 768 voxels (19.2 m): yard, sidewalk, road, sidewalk, yard. Doors: the
building's only door is report 03's interior door (0.9 m × 2.1 m); its windows (1.2 m, open, no
glass) are the openings to the street.

### Report 03's building

`building` evaluates `build_scene`'s `fill_box` sequence of
`docs/research/prototypes/proto-physics/src/main.rs` per voxel (foundation 512 × 8 × 512; box
448 × 448 with 8-voxel walls; 48 × 48 windows at 72, 168, 264, 360, sill 36 above each storey
floor; slabs at 136, 264, 392; 4 columns 16 × 16 at {160, 288}²; interior wall x 254..260 with a
36 × 84 door). A unit test compares it voxel by voxel with a literal port of the `fill_box`
sequence and checks report 03's **12,487,008 voxels in 27,648 bricks**; the default test
`city_buildings_have_report_03s_counts` checks both counts inside W-CITY for a masonry and a
concrete building, and `full_w_city` for all 64.

### Views (chosen here)

Eye height 1.7 m above the walking surface (`surface + 68` voxels, `CityGen::surface`).

| view | eye | yaw ° | pitch ° | what it shows |
|---|---|---|---|---|
| street_1.7m | (4,040.5, 138, 4,040.5) | 225 | 0 | on the sidewalk at the north-east corner of the crossing at (3840, 3840), looking across it |
| aerial_23m | (1,280.5, 1,000, 1,280.5) | 45 | −30 | 23.4 m above the road over the crossing at (1280, 1280), looking over the grid |
| long_street_1.7m | (32.5, 132, 5,120.5) | 90 | −2 | on the centre line of street z = 5120 at the west edge, looking east along the whole 256 m street |
| window_1.7m | (4,320.5, 139, 4,176.5) | 0 | 0 | in the yard 2 m in front of building (3, 3), looking north through the middle of a ground-floor window (line of sight through it tested) |

## W-LIT (W-LIT-FORT, W-LIT-CLIFF, W-LIT-FACADE)

ADR 0020's Follow-ups ask for "at least one openly licensed interior scene, voxelised at 2.5
cm, with its licence recorded" for B-REP-LIT (M1 gate 3; SYNTHESIS §3.2 row 2). No openly
licensed interior scene was found on the hosts this machine can reach, and Khronos's Sponza is
under the "CRYENGINE Limited License Agreement", which is not an open licence, so it is not
used. The lead's ruling: W-LIT uses three CC0 scenes from Poly Haven, and **the interior gap
stays open** (record 0011).

**Licence:** Poly Haven publishes its assets under CC0 1.0. This is recorded as stated to the
project: the licence page (polyhaven.com/license) was not reachable from the build machine, so
its text was not fetched. Authors as Poly Haven's API lists them: Rico Cilliers (fort), Rob
Tuytel and Rico Cilliers (cliff), James Ray Cock (facade).

**Assets** (geometry only: the 1k glTF file and the `.bin` buffer it names, which the Poly Haven
API, `api.polyhaven.com/files/<asset>`, lists under `gltf.1k`; no textures). They are **not**
in the repository: `tools/m1/fetch-w-lit.sh DIR` downloads them into `DIR/<asset>/` and checks
the pins; set `VX_W_LIT_DIR=DIR`. URLs are under
`https://dl.polyhaven.org/file/ph-assets/Models/gltf/`:

| scene | file (URL path) | bytes | SHA-256 |
|---|---|---|---|
| W-LIT-FORT | `1k/modular_fort_01/modular_fort_01_1k.gltf` | 71,433 | `829ac97d4c5c5672d3055d772e0ef4b545ad93cb4b639296f34e3ddf04cf9faf` |
| W-LIT-FORT | `8k/modular_fort_01/modular_fort_01.bin` | 1,288,144 | `de86e71af4cd5b37006914a8e7ae7de59b245b73364317f1886285a6aa797f57` |
| W-LIT-CLIFF | `1k/coastal_cliff_04/coastal_cliff_04_1k.gltf` | 2,828 | `645cadf494f60e247434451af6a88291d3be3019aa0973d635596810b0fe2d11` |
| W-LIT-CLIFF | `8k/coastal_cliff_04/coastal_cliff_04.bin` | 43,704,136 | `f7c3a18acc848552b91b0de931ba8439d5f2a8849bd0d4ac718878aa4a90abcf` |
| W-LIT-FACADE | `1k/modular_urban_apartments_facade/modular_urban_apartments_facade_1k.gltf` | 270,799 | `1a5a17dffd27fb9e1236dea7e51c4e0393a9d88ed0885a0621e67a37f80b27eb` |
| W-LIT-FACADE | `8k/modular_urban_apartments_facade/modular_urban_apartments_facade.bin` | 8,168,772 | `f041e71b6bd31864f20dd64d3a82519454a603c300686161e0349ff44f838bf2` |

(The `.bin` the API lists under `gltf.1k` lives under `8k/`: the buffer is the same for every
texture resolution.) `LitFixture::load` reads both files, checks size and SHA-256, then parses
those same bytes, checks that the glTF names the pinned `.bin` and the pinned material names,
and that the scene has the pinned triangle count.

**glTF reader** (`gltf`): glTF 2.0 JSON (`asset.version` "2.0", `minVersion` at most 2.0, no
`extensionsRequired`) with exactly one buffer, an external file whose `uri` is a plain relative
path (no data URI, no absolute path, no `..` or empty segment, no `\ : % ? #` or control
character); the default scene (`scene`, else scene 0); nodes with `matrix` (affine: bottom row 0
0 0 1) or TRS (`T · R · S`), composed parent to child (each node reached once, else
`NodeGraph`); mesh primitives of mode 4 (triangles; other modes are errors); `POSITION` as float32
VEC3 (byteStride honoured, 4–252 and a multiple of 4); indices u8, u16 or u32 (tightly packed),
or none; every offset aligned and every read bounds-checked with overflow checks; non-finite
positions refused. Each primitive's `material` index is kept. Every failure is a typed
`GltfError`; mutation tests check it never panics.

**Placement:** Y up as in glTF, no rotation or mirroring; per axis
`q_k = 40 · p_k − (F_k − 2)`, `F_k = ⌊min of 40 · p_k over the scene's vertices⌋`, so the
scene's minimum corner lies in voxel 2 of every axis. The domain is `D_k = ⌊max q_k⌋ + 2`
voxels; voxel layers 0 and `D_k − 1` touch no triangle (the scene's bounding box padded by at
least one empty voxel). The extent is chunks `0 .. ⌈D_k / 64⌉`; voxels outside the domain are
empty. `place_offset` (`BuildOptions::offset`, `LitFixture::load_with`) moves the scene by 0 or
½ voxel per axis before rounding (`q_k = 40 · p_k − (F_k − 2 − o_k)`), so that planes on voxel
faces at offset 0 lie in voxel middles instead; it exists to measure the placement's effect
(record 0011, "Second review"), and the fixtures use offset 0.

**Voxel rule (conservative):** a voxel is a shell voxel of a triangle iff the closed triangle
and the closed voxel cube intersect: the separating-axis test with the three box axes, the
triangle normal and the nine edge cross products, in f64 in a fixed order, with the triangle's
vertices taken relative to the box centre (no fused multiply-add; `voxelize` module
documentation has the exact order). Touching counts: a triangle in a voxel face plane marks the
voxels on both sides, exactly (tests check it on 3,000 random face-plane triangles and on cubes
whose faces lie in face planes); other contacts within about 2⁻³⁰ voxel of touching may go
either way. A shell voxel's material is the smallest fixture material among the triangles that
touch it. `voxelize` bisects each triangle's voxel box and prunes boxes the same test (half-size
+ 1/64 voxel) separates; tests compare it with every voxel against every triangle.

The review of record 0011 found that the first version, which projected absolute voxel
coordinates, dropped some voxels beside face-plane triangles (rounding of `a · v` against
`a · c ± r`): on W-LIT-FORT one face-plane triangle marked neither side at its centroid, and the
fill leaked through the gaps (interior 20,515,442 voxels then, 27,850,890 now). Fixed; record
0011 has the evidence (exact reference, before and after).

**Solidification:** empty voxels 6-connected to the domain's boundary are outside (the boundary
layers are empty, so this is "reachable from outside the padded box"); every other empty voxel
is an enclosed cavity and gets the scene's interior material. Open shells (holes) are not
filled. Row-wise bit-parallel flood fill (`fill_outside`), tested against a breadth-first fill.

**Memory budget:** `place` caps the domain at 2¹⁵ voxels per axis (the extent limit), which
still admits domains of 2⁴⁵ voxels whose bit grids would be terabytes. `VoxelScene::build` keeps
a budget, `MAX_BUILD_BYTES` = 4 GiB: `build_bytes(domain, triangles)` bounds the bytes that
depend on the domain and the triangle count (the placed triangles, the brick slots, the two bit
grids, the fill's row flags and stack, the column tops; summed, with vector growth at its
worst), and each touched 8³ brick costs at most `BYTES_PER_TOUCHED_BRICK` = 1,064 B. A scene over
the budget gets `VoxError::OverBudget`: before anything that depends on the domain is allocated,
or as soon as the touched bricks would take the total over it (review of record 0011, R4; before
the budget such a domain aborted the process). The bound counts requested bytes, not the
allocator's overhead, the input mesh or the world built afterwards. By this bound the pinned
scenes need 915,840,077 B (fort, 21.3% of the budget), 630,964,336 B (cliff) and 152,878,084 B
(facade) (unit test `the_w_lit_scenes_fit_the_budget`).

**Material tables** (glTF material index → fixture material; names are stand-ins for the
provisional ids, what matters is the partition: one fixture material per glTF material):

| scene | glTF materials → fixture materials | interior |
|---|---|---|
| W-LIT-FORT | 0 `modular_fort_01_wall_1` → 1 stone_a; 1 `modular_fort_01_trim_1` → 2 stone_b; 2 `modular_fort_01_plaster_1` → 21 plaster | 1 stone_a |
| W-LIT-CLIFF | 0 `coastal_cliff_04` → 1 stone_a | 1 stone_a |
| W-LIT-FACADE | 0 `…_objects` → 20 steel; 1 `…_glass` → 14 glass; 2 `…_trim_01` → 12 concrete; 3 `…_trim_02` → 3 stone_c; 4 `…_plaster` → 21 plaster (prefix `modular_urban_apartments_facade`) | 21 plaster |

`materials::PLASTER` (21) is new for W-LIT; no generated fixture uses it, so their goldens are
unchanged.

**Counts** (`fixture_stats`, release, 2 workers; record 0011's re-run from the clean commit
`584cfa3` (the review's fix), `docs/benchmarks/results/0011-b-rep-lit/fixture_stats-<scene>.json`;
peak RSS varies between runs):

| | W-LIT-FORT | W-LIT-CLIFF | W-LIT-FACADE |
|---|---|---|---|
| triangles | 28,218 | 1,537,926 | 270,045 |
| scene size (m, x × y × z) | 42.67 × 13.67 × 71.38 | 86.77 × 11.00 × 24.25 | 51.53 × 17.00 × 6.67 |
| shell / interior voxels | 10,442,238 / 27,850,890 | 5,813,640 / 30 | 1,907,949 / 88,246 |
| chunks: empty / uniform / node | 8,735 / 0 / 2,200 | 4,856 / 0 / 1,304 | 1,262 / 0 / 553 |
| non-empty bricks (node uniform / full mixed / partial) | 191,851 (36,317 / 2,799 / 152,735) | 88,888 (0 / 0 / 88,888) | 23,478 (11 / 17 / 23,450) |
| payload / node blob bytes | 12,328,428 / 15,357,856 | 6,399,936 / 8,014,944 | 1,781,136 / 2,232,240 |
| `content_hash` | `24c9c5697c1cab3f` | `a2a5d495ac263976` | `bbd002e55269afe9` |
| peak RSS (VmHWM) | 722,575,360 B | 465,059,840 B | 115,720,192 B |

**What the scenes are, and their artefacts:**

* The fort and the facade are **kits**: their pieces are laid out side by side, not assembled
  into one building. Welded by position, 1 of the fort's 22 pieces is a closed mesh (1,242 of
  its 42,937 edges are boundary edges), yet its voxel shell encloses most of its volume
  (27,850,890 of 38,293,128 occupied voxels are interior); 4 of the facade's 147 pieces are
  closed (27,551 boundary edges of 418,810), and its wall modules are mostly single planes
  (`tools/m1/w-lit-oracle.py DIR <scene> closed`).
* The cliff is a scan with an **open** surface: solidification fills only 30 voxels, so the
  cliff is a shell about 1–2 voxels thick, with no rock behind it, and one material.
* Planes lying exactly on a voxel face become **2 voxels thick** (touching counts): 24.5 % of
  the facade's triangle area and 3.0 % of the fort's (`tools/m1/w-lit-planes.py`; record 0011);
  `w_lit_review --face-planes` checks both layers at every such triangle's centroid. At a
  ½-voxel placement offset (no face-plane doubling) bytes per surface voxel (accounting T) are
  17.6 % higher on the facade and 1.8 % on the fort, and the cliff (no face planes) changes by
  −0.02 % (record 0011, "Second review", Table 8).
* Geometry only: per-voxel colour variation from the textures is not represented; the palette
  per brick comes from the material partition alone.

**Goldens:** `tests/w_lit.rs` pins, per scene, the domain, shell and interior voxels, the
`content_hash`, node chunks, non-empty and partial bricks, and checks sampled voxels against
the scene. These tests are `#[ignore]`d because they need the assets; run them with
`VX_W_LIT_DIR=DIR cargo test --release -p vx-fixtures --test w_lit -- --ignored --nocapture`
(without `VX_W_LIT_DIR` they fail). The default tests in `tests/w_lit.rs` run the whole
pipeline on the hand-made `tests/data/gltf/cube.gltf` and compare every voxel of the built
world with a brute-force reference (every voxel against every triangle, breadth-first fill),
check worker-count independence, and check that an open shell is not filled. The ignored
`w_lit_damaged_files_are_typed_errors` reads damaged copies of the real files (truncated
buffers; out-of-range counts, offsets and references; bad strides; an index past the vertices;
a non-triangle mode; a non-finite position; then 300 random damages per scene) and checks for a
typed `GltfError` and no panic.

**Independent review checks** (record 0011, "Review"): `tools/m1/w-lit-oracle.py` (a second
glTF reader in Python, and an exact rational voxel rule on sub-boxes against
`w_lit_review --boxes` dumps) and `w_lit_review --bfs` (every domain voxel against a plain
breadth-first fill). Added in the follow-up round (record 0011, "Second review", R5):
`tests/gltf_crosscheck.rs` runs the second reader on the hand-made test files, which use the
rotation, scale, matrix and stride paths that the W-LIT files do not, and requires the same
world-space vertices bit for bit (it passes with a notice without `python3`);
`transforms_gltf_matches_its_transforms_written_out` checks `transforms.gltf` against its
transforms written out by hand (within 10⁻¹²).

## W-LIT pbrt (W-LIT-BATH, W-LIT-BISTRO)

Record 0013 (`docs/benchmarks/0013-b-rep-lit-interior.md`) adds two scenes of the public
repository `mmp/pbrt-v4-scenes` (commit `30cf4a0346ae5a80a2d7a530a3ef7d0fa4f70572`), read access
approved by the project owner: W-LIT-BATH, a closed bathroom **interior**, and W-LIT-BISTRO, a
region of the Bistro **exterior** (the pbrt copy of the Bistro is the exterior; it is not an
interior). `lit_pbrt.rs`'s module documentation is the full contract.

**Licences** (as the repository states them; record 0013 quotes them in full):

* W-LIT-BATH: `README.md` states "CC Zero (Public Domain) license" for "A model of a contemporary
  bathroom, courtesy of Mareck via Blend Swap" (blend 13303); its link is the Public Domain Mark
  1.0 page and the folder has no licence file. **Stated, not independently verified.**
* W-LIT-BISTRO: CC BY 4.0, https://creativecommons.org/licenses/by/4.0/ (text:
  `bistro/LICENSE.txt`, whose Section 5 disclaims warranties; no copyright notice supplied).
  Attribution: "Amazon Lumberyard Bistro, Open Research Content Archive (ORCA)", Amazon
  Lumberyard, 2017, http://developer.nvidia.com/orca/amazon-lumberyard-bistro; converted to
  pbrt-v4 in mmp/pbrt-v4-scenes; voxelised (changed) here. `PbrtLitScene::licence` and
  `attribution` carry these (record 0013, RV6).

**Assets.** Nothing from the repository is committed (no mesh, scene or texture file).
`tools/m1/fetch-w-lit-pbrt.sh DIR [--from CLONE]` puts the 1,731 pinned files (338,262,222
bytes: scene, geometry and the three licence and readme documents; no texture) under
`DIR/pbrt-v4-scenes/`, either by a partial sparse clone at the pinned commit or by copying from
an existing checkout, and fails closed: each file is checked against `tools/m1/w-lit-pbrt.pins`
(size and SHA-256) before it is renamed into place; a mismatch, a missing file or a symbolic
link exits 1. `DIR` is `VX_W_LIT_DIR`, shared with the glTF scenes. The fixture checks every
file it opens against the same pins (compiled in) before parsing it; an unpinned file is an
error.

**Reader** (`pbrt`, `ply`, `loop_subdiv`; standard library only; their module documentation
is the contract): only the pbrt-v4 subset the pinned files use, with pbrt-v4's semantics.
Handled: `WorldBegin` (resets the transform), `AttributeBegin`/`End`, `Transform` (read
column-major, as pbrt), `Rotate`, `Scale`, `ReverseOrientation`, `MakeNamedMaterial` and
`NamedMaterial` (forward references allowed), `Include` (paths relative to the top file's
directory, pbrt-v4's search directory; at most 16 deep), `AreaLightSource` and the shapes
`plymesh` (binary little-endian triangle PLY), `trianglemesh` and `loopsubdiv` (a port of
pbrt-v4's `LoopSubdivide`). `Camera`, `LookAt` (the eye), `Film`, `Sampler`, `Integrator`,
`Texture` and `LightSource` are parsed and skipped. Every other directive, shape, parameter or
PLY layout is a typed error with file and line (`PbrtError`), never a panic. Area lights are
voxelised with their material; alpha textures are ignored (whole triangles); both are counted
(`PbrtInfo`).

**Units.** `read_scene` multiplies positions and the camera eye by
`PbrtLitScene::metres_per_unit`: 1 for the bathroom (metres: its ceiling is at 2.79 m), 0.625 for
the Bistro (record 0013, "Units and scale", RV1: its meshes are centimetres, as the FBX's
`OriginalUnitScaleFactor : 1` says and a terrace table's 84.34-unit mesh height suggests, under
0.016-scale transforms; inferred, not proven: the file's declared unit, `UnitScaleFactor : 100`,
is the metre, under which the table would be 1.35 m tall). The first filing of record 0013 read
the Bistro at 1 m per scene unit; its results are kept as context.

**Voxelisation.** 40 voxels per metre (2.5 cm) as the other W-LIT scenes (25 per Bistro scene unit),
the same conservative voxeliser, with two additions (`voxelize.rs`, "Air seeds and the interior
rule"): the camera eye's voxel seeds the outside as well as the domain boundary (the bathroom is
closed), and the interior material is the fixture material with the most shell voxels next to a
cavity (ties: the smaller id). One fixture material per `MakeNamedMaterial`, id `MATERIAL_BASE` (64)
plus the index (provisional).

**Bistro region.** The whole Bistro at 2.5 cm (a 4,348 × 1,282 × 4,615-voxel domain) exceeds the
4 GiB build budget, so W-LIT-BISTRO is a square column region centred on the
`bistro_cafe.pbrt` eye column, side the largest of 128, 64, 32, … chunks whose static build
bytes fit half the budget (`choose_region`; the rule was written down before any voxelisation
and applied unchanged at the corrected unit): 32 chunks (51.2 m), 1,782,243 of 2,832,120
triangles kept, clipped at the region's sides.
Buildings cut by the region's sides are open there, so their insides are not filled.

| | W-LIT-BATH | W-LIT-BISTRO |
|---|---|---|
| triangles (whole scene) | 601,642 | 2,832,120 |
| shell / interior voxels | 389,736 / 33,335 | 40,958,987 / 112,840,265 |
| interior material | 64 + 37 `wood` (11,399 of 19,754 votes) | 64 + 75 `MASTER_Concrete` (2,103,761 of 8,370,818) |
| `content_hash` | `0xbc22_7f53_ba73_3f4e` | `0x3644_c6a3_36c0_413b` |
| node chunks / non-empty bricks / partial bricks | 84 / 5,302 / 5,258 | 5,060 / 677,614 / 492,848 |

**Goldens:** `tests/w_lit_pbrt.rs` (`#[ignore]`d: they need the files) pins, per scene, what was
read (files and bytes, shapes, named materials, the camera eye, area-light and alpha counts),
the placement and region, the voxel counts and interior votes, the `content_hash`, the chunk and
brick counts, and 4,096 sampled voxels against the fixture:
`VX_W_LIT_DIR=DIR cargo test --release -p vx-fixtures --test w_lit_pbrt -- --ignored --nocapture`.
W-LIT-BISTRO peaks above 2 GB of RSS (record 0013 lists the peak): on a shared machine run it
under the big-fixture lock.

**Independent review checks** (record 0013, "Independent checks"): `tools/m1/w-lit-pbrt-oracle.py`
is a second pbrt, PLY and Loop-subdivision reader in Python (run with `python3 -I`; it executes
nothing from the files) that recomputes the triangle hashes, the placement and the region rule,
and checks `w_lit_pbrt_review --boxes` dumps voxel by voxel with an exact rational rule; it exits
1 on any difference. `w_lit_pbrt_review --bfs` compares every domain voxel with a plain
breadth-first fill and recounts the interior votes.

## Goldens

`content_hash` (ADR 0020 §9: over the logical content, ids excluded) with the canonical seed. The
provisional material ids are part of the hashed content: changing `materials` changes every
golden on purpose.

**Default tests** (`tests/fixtures.rs::sub_box_goldens`), one sub-box per fixture:

| fixture | sub-box (chunks) | content | golden |
|---|---|---|---|
| W-TG | min (16, 0, 16), size 2 × 8 × 2 | rubble-field corner, turf, blades | `0x7578_f01a_5585_43f3` |
| W-RUB-M1 | min (45, 0, 45), size 2 × 8 × 2 | pile centre | `0x8615_9440_ebd8_413e` |
| W-CITY | min (2, 0, 6), size 5 × 8 × 1 | road, curb, sidewalk, yard, building (0, 0)'s corner | `0xfb14_ef2d_b68d_5fd9` |
| W-TG-L | min (200, 0, 200), size 2 × 16 × 2 | terrain outside W-TG's area | `0x3a27_ffdb_c69a_d121` |

**Full worlds** (`#[ignore]`d, release; each builds one whole fixture):

Run records (machine: the shared 4-core cloud container, Intel Xeon @ 2.10 GHz with AVX-512,
15 GB RAM, Linux; load average 4–18 from other jobs during the runs, so the durations are
context, not benchmarks; peak RSS is the test process's `VmHWM`; date 2026-12-16; code: this
commit's tree, see the note below the table):

| test | command | outcome | duration | peak RSS (VmHWM) | golden |
|---|---|---|---|---|---|
| `full_w_tg` | `cargo test --release -p vx-fixtures --test fixtures -- --ignored --exact full_w_tg --nocapture` | ok | 189.2 s (build 161.8 s) | 586,248,192 B | `0x71ea_c971_54cf_844e`; 14,897 node chunks, 6,270,476 bricks, 797,465 partial, 2,960,004,860 voxels |
| `full_w_rub_m1` | same with `full_w_rub_m1` | ok | 166.0 s (build 138.6 s) | 592,142,336 B | `0x7876_7b6d_92cb_efd8`; 14,944 node chunks, 6,301,269 bricks, 827,728 partial, 2,968,576,426 voxels |
| `full_w_city` | same with `full_w_city` | ok (all 64 buildings: 12,487,008 voxels, 27,648 bricks) | 715.8 s (build 649.0 s) | 1,328,463,872 B | `0x200e_492d_85ba_8b6d`; 62,336 node chunks, 16,236,831 bricks, 1,523,758 partial, 7,835,758,530 voxels |
| `full_w_tg_l` | same with `full_w_tg_l` | ok | 1,452.1 s (build 1,117.0 s) | 6,602,153,984 B | `0x5abe_9104_b92b_20cf`; 239,303 node chunks, 101,220,178 bricks, 10,669,978 partial, 48,365,239,774 voxels |
| default tests in release | `cargo test --release -p vx-fixtures` | ok: 32 unit + 8 integration passed (the sub-box goldens equal the debug build's) | 18.1 s | not recorded | — |
| `tg::tests::all_columns_equal_the_prototype` | `cargo test --release -p vx-fixtures --lib -- --ignored --exact tg::tests::all_columns_equal_the_prototype --nocapture` | ok; W-TG: h ≤ 461, every column's top ≤ 471, no clamp binds (with and without the pile) | 16.0 s | not recorded | — |

The 797,465 and 827,728 partial bricks equal the counts `aadf_vs_masks` printed for W0 and W1
(`err_synth.txt`). Since no clamp binds in W-TG, W-TG-L's 4096² corner below y = 512 is W-TG.
The goldens were first produced by `fixture_stats` runs (next section) from the working tree
before the commit (`git_commit` ends in `-dirty`); the ignored tests above re-checked them on
the code as committed except for comment, documentation and unit-test edits (`ignore` reasons,
the RSS unit test's read order).

## `fixture_stats`

```text
cargo run --release -p vx-fixtures --example fixture_stats -- <W-TG|W-RUB-M1|W-CITY|W-TG-L> \
    [--seed N] [--workers N] [--surface] [--compact]
cargo run --release -p vx-fixtures --example fixture_stats -- \
    <W-LIT-FORT|W-LIT-CLIFF|W-LIT-FACADE> [--assets DIR] [--offset X,Y,Z] [--workers N] \
    [--surface] [--compact]
```

For the W-LIT scenes, `--assets DIR` defaults to `$VX_W_LIT_DIR`, the output adds a `w_lit`
object (provenance, placement, voxel counts), and `--offset X,Y,Z` (each 0 or 0.5) voxelises
with a placement offset (`voxelize::place_offset`; the fixtures use 0) to measure the
placement's effect (record 0011, "Second review").

Prints JSON: `extent`; `chunks` by kind (empty, uniform, node); `bricks` by kind (in uniform
chunks, node uniform, node full mixed, node partial); `payload_bytes` (B8P, ADR 0020 §3, without
granule padding) and `node_blob_bytes`; `raw_mode_bricks`; `distinct_materials_per_brick` (a
histogram `[k, bricks]`, and report 01's buckets 1, 2, 3–4, 5–8 plus 9–16, 17–255, 256+);
`nonempty_voxels` and `voxels_per_material`; `content_hash`; `timing` (generation, counting and
hashing seconds, threads); `memory` (VmHWM peak RSS of the process, and RSS after the build);
the four `views`; `build` (profile, target features and the x86-64 level they imply, ADR 0004's
`target_cpu`; added in review); `git_commit` (`-dirty` with uncommitted changes); `date_utc`;
`machine` (CPU, logical CPUs, load average at the end). `--surface` adds `VoxelWorld::stats()`'s
surface-voxel count (slow). These are inputs to B-REP-1 and B-ID-1 (counts of the
representation), **not benchmark results**; the timings are context for the run, measured on a
shared machine.

Recorded outputs (one process per fixture, `--workers` default 3, i.e. 4 threads; full JSON in
`records/fixture_stats-<fixture>.json`; command
`target/release/examples/fixture_stats <fixture>` after
`cargo build --release -p vx-fixtures --example fixture_stats`, wall time from bash `time`):

| | W-TG | W-RUB-M1 | W-CITY | W-TG-L |
|---|---|---|---|---|
| chunks: empty / uniform / node | 17,871 / 0 / 14,897 | 17,824 / 0 / 14,944 | 347,264 / 0 / 62,336 | 809,273 / 0 / 239,303 |
| non-empty bricks | 6,270,476 | 6,301,269 | 16,236,831 | 101,220,178 |
| bricks: node uniform / full mixed / partial | 3,475,892 / 1,997,119 / 797,465 | 3,475,892 / 1,997,649 / 827,728 | 7,518,614 / 7,194,459 / 1,523,758 | 57,987,574 / 32,562,626 / 10,669,978 |
| payload bytes (B8P) | 278,900,300 | 283,928,720 | 872,496,784 | 4,230,565,976 |
| node blob bytes | 350,244,128 | 355,687,312 | 1,069,499,392 | 5,374,524,432 |
| raw-mode bricks | 0 | 0 | 0 | 0 |
| bricks with 1 / 2 / 3–4 / 5–8 / 9–16 materials | 3,548,371 / 1,949,811 / 570,996 / 201,297 / 1 | 3,551,748 / 1,953,829 / 585,887 / 209,268 / 537 | 7,847,339 / 5,494,027 / 2,698,778 / 196,687 / 0 | 58,877,026 / 31,329,896 / 7,829,221 / 3,184,034 / 1 |
| most materials in one brick | 9 | 12 | 6 | 9 |
| non-empty voxels | 2,960,004,860 | 2,968,576,426 | 7,835,758,530 | 48,365,239,774 |
| `content_hash` | `71eac97154cf844e` | `78767b6d92cbefd8` | `200e492d85ba8b6d` | `5abe9104b92b20cf` |
| generation (build) s | 106.5 | 152.7 | 637.3 | 2,478.7 |
| wall time of the process | 2 m 13 s | 2 m 58 s | 12 m 38 s | 46 m 23 s |
| peak RSS (VmHWM) | 585,129,984 B | 591,294,464 B | 1,328,476,160 B | 6,591,967,232 B |
| date (UTC) | 2026-12-16T03:15:52Z | 2026-12-16T03:22:51Z | 2026-12-16T03:35:32Z | 2026-12-16T04:02:33Z |

No chunk is Uniform: every chunk below the surface crosses a stratum boundary (bands of 24
voxels), so deep chunks are Nodes of mostly uniform bricks. The runs overlapped with each other
and with other jobs on the machine.

**W-TG-L's memory:** ADR 0020's Follow-ups estimate "about 1.3 GB [EST review]"; with these
provisional materials the built world holds 5.37 GB of node blobs (4.23 GB of B8P payloads) and
the process peaked at 6.59 GB (VmHWM). 32.6 M of its 43.2 M payload bricks are full bricks with
several materials (stratum boundaries, dirt with pebbles below the surface), which a world with
one material would store as uniform bricks or Uniform chunks without payload; how much of the
gap that explains is not measured.

## Tests

* unit tests (`cargo test -p vx-fixtures --lib`): noise (prototype bit identity, floor, Q16
  noise range and continuity, fbm weights, chance frequencies, `pack3` injectivity), materials
  (every rule, ids, masonry pattern, strata bands, ground columns), building (voxel-exact against
  the `fill_box` port, 03's counts), city (zones along a line, surfaces, blades, building
  materials), W-TG family (columns and voxels against the verbatim prototype copy, every column
  kind reached, column materials), generation (chunk classes, point lookup, window source equal
  to direct sampling for windows 1, 2, 5, 18, 1000), stats (counts of a small world agree with
  `VoxelWorld::stats`), views (vfov, city views where the docs say), API (names, extents,
  regions outside refused, chunks outside the extent empty).
* W-LIT unit tests: `sha256` (NIST vectors, incremental), `gltf` (hand-made files in
  `tests/data/gltf/`: translation, matrix and TRS hierarchy, interleaved stride, u8/u16/u32 and
  no indices; typed rejections; 1,200 random mutations never panic), `voxelize` (face, edge and
  corner contact; 300 random triangles, degenerate and on-face ones included, against brute
  force; 3,000 random face-plane triangles mark both layers; 200 cubes with faces in face
  planes are watertight; the bit-parallel fill against a breadth-first fill on random grids and
  on closed and open shells; a closed cube's interior; the memory budget: domains over it are
  refused before allocating, the brick budget is exact to the byte, the bound covers the
  retained allocations, the pinned scenes fit), `lit` (names, pins, the fetch script's pin list,
  size-then-hash check, material-name and buffer checks).
* `tests/w_lit.rs`: see [W-LIT](#w-lit-w-lit-fort-w-lit-cliff-w-lit-facade).
* W-LIT pbrt unit tests: `ply` (round trip with skipped properties, other scalar types and
  property orders, typed refusals, body checks, random damage never panics), `pbrt` (a sample
  scene, transforms composed and `Rotate` as pbrt, bad syntax, unknown and unsupported
  directives and shapes, shape parameters, placement, nesting and materials, paths and the
  `Include` depth limit, random damage never panics), `loop_subdiv` (one level by hand on a
  tetrahedron and a single triangle, zero levels, agreement with a reference implementation,
  refused control meshes), `lit_pbrt` (pins parsed, malformed pins refused, the fetch script
  reads the same pins file, every read checked against the pins, names, the region rule against
  build bytes computed by hand, the triangle hash).
* `tests/w_lit_pbrt.rs`: see [W-LIT pbrt](#w-lit-pbrt-w-lit-bath-w-lit-bistro).
* `tests/gltf_crosscheck.rs`: the glTF reader against `tools/m1/w-lit-oracle.py file` on the four
  hand-made files, bit for bit (needs `python3`, else passes with a notice), and
  `transforms.gltf` against its transforms written out.
* integration tests (`tests/fixtures.rs`): `sub_box_goldens`, `determinism_and_seed`,
  `worker_count_independence`, `chunk_locality`, `w_tg_l_extends_w_tg`, `extents_of_built_worlds`,
  `city_buildings_have_report_03s_counts`, `view_goldens`.
* ignored (release, minutes each): `full_w_tg`, `full_w_rub_m1`, `full_w_city`, `full_w_tg_l`,
  `tg::tests::all_columns_equal_the_prototype`. Each `full_*` test also compares 64 chunks
  generated alone (48 of them non-empty) and two 2 × 2-column regions built with `build_region`
  against the full world (`check_sub_boxes_of_the_full_world`, added in review).
* review tests (`tests/review.rs`, independent reviewer): random sub-boxes and the far corner
  of every fixture against direct per-voxel sampling of the generator (no `top` bound, chunk
  classes or window source) and against chunks generated alone; 2, 4 and 7 workers; the seed
  rule on every prototype hash input against a second verbatim copy of the prototype; the seed
  changes the shape; `chunks` with repeated and unsorted keys; LOD > 0 keys panic; `WorldCounts`
  against `VoxelWorld::stats` and a brute-force count; chunk classes one voxel away from
  Uniform; the window source's brick cache across chunks; whole windows per build; W-CITY's
  wall styles (pinned and re-derived from `rng64`); `gen_chunk`'s block check in release; a
  source scan of `src/` (non-test code) for banned operations (ADR 0002 §4, §6). Unit test
  `views::tests::tg_eyes_follow_the_prototype_rule_on_the_verbatim_prototype` re-derives the
  W-TG-family eyes from the verbatim prototype copy.

## Independent review record (2026-12-16)

Reviewer: a second agent (AGENTS.md rule 8), on the implementation commit `441cfc1` merged as
`7a72e22`; fixes and tests in the commit after it.

**Checked against the sources** (every source file, this README and the records were read):

* ADR 0020 rev 5 clause by clause (§1 axes, units, keys, Morton order; §2 N2; §3 canonical
  encoding; §4 canonical representation at build, extent limit, LOD 0 only; §5 AADF by the
  builder; §8 `content_hash`; §11 views for B-AADF-1; Follow-ups' fixture list; Verification),
  ADR 0002 §4–§6, ADR 0003 (layers), ADR 0004 (records). Results are listed in the review
  report to the lead; deviations are under "Limitations" below.
* **Report 03's building, re-derived independently:** a numpy dense grid written from
  `build_scene`'s `fill_box` sequence, and a closed form, both give **12,487,008 voxels in
  27,648 bricks** (scratch script, not in the repository). Closed form: voxels =
  512·8·512 (foundation) + 3·448·8·448 (slabs) + (448² − 432² + 4·16² + 6·432)·368 (walls,
  columns, interior wall over the storeys' 368 voxel rows) − 3·16·48·48·8 (windows) −
  3·6·36·84 (doors); bricks = 64² + 3·56² + (220 + 16 + 108)·46 − 3·16·6·5 − 3·2·4·10.
* **Provenance:** every parameter in the W-TG table against `build_grid` and `trace_bench::build`
  (identical), the views against both prototypes' view tables and `ground_at`, the building
  against `build_scene`, the material rules against `proto-voxrep` (`scene_terrain`,
  `grass_blade`, `scene_rubble`, `scene_buildings`): as documented. Compared with report 01's
  terrain_grass scene (Table A supporting counts: 148 k mixed bricks, palette sizes 1 / 2 / 3–4
  / 5–8 = 1.7 / 71.6 / 17.4 / 9.4 %, mean B8P payload about 102 B), W-TG's 2,794,584 payload
  bricks have 2.6 / 69.8 / 20.4 / 7.2 % (one brick has 9) and a mean payload of 99.8 B
  (computed from the `fixture_stats` JSON: k = 1 excludes inline uniform bricks).
* **Arithmetic:** generation code uses no f32/f64 transcendental, `mul_add`, `floor`, hash map or
  clock (grep, and the source-scan test `generation_code_uses_no_banned_operation`); `sqrt` and
  basic operations only; views use `vx_core::dmath::atan`.
* **Debug and release** give the same sub-box goldens (the default tests pass in both profiles;
  the dev profile is opt-level 1 with debug assertions).

**Mutation testing.** 24 mutations of `src/`, one at a time, each against the default suite
(`cargo test -p vx-fixtures`): 18 were caught by the implementer's tests. 6 survived: the
documented seed rule not applied to the large-scale terrain fBm; the window source keeping its
decoded brick across chunks; a chunk classified Uniform from its first 511 bricks; W-CITY's
masonry probability 1/3 instead of 1/2; a window source that generates one chunk per window
(same content, no parallelism); and W-CITY's building `top` bound lowered by one. The first
five are now caught by `tests/review.rs`; the last is equivalent (the bound is loose: the roof's
top voxel is local y 399, the bound local y 407).

**Fixes** (each with a test that failed before it):

* `Fixture::chunk` and `Fixture::chunks` returned an empty chunk for a key above LOD 0; they now
  panic (ADR 0020 §4; `chunk_panics_above_lod_0`, `chunks_panics_above_lod_0`).
* `generate::gen_chunk` checked that its block belongs to the key's chunk column with a
  `debug_assert` only; in release a wrong block silently gave another column's content. Now an
  `assert` (`gen_chunk_checks_its_block_in_every_profile` failed in release before).
* `fixture_stats` records lacked ADR 0004's `target_cpu`; they now carry a `build` object
  (`stats::build_info`, test `build_info_reports_the_x86_64_v3_baseline`).

**Re-measured by the reviewer** on 2026-12-16 (this shared 4-core Xeon VM, release builds with
the x86-64-v3 baseline; the 1-minute load average was 3.7–12.5 at the runs' starts and ends,
from other jobs; durations are context, not benchmarks):

`fixture_stats` (example built with `cargo build --release -p vx-fixtures --example
fixture_stats`, run as `time fixture_stats <ID>` from a clean checkout so that `git_commit` is
clean). Every content field (all fields except `timing`, `memory`, `machine`, `date_utc`,
`git_commit` and the new `build`) equals the committed record in `records/`:

| Fixture | Code | `content_hash` | generation_s | counts_s | Wall (`time`) | `VmHWM` (bytes) | Ended (UTC, 2026-12-16) |
|---|---|---|---|---|---|---|---|
| W-TG | `7a72e22` | `71eac97154cf844e` | 94.5 | 19.0 | 1 m 54 s | 589,393,920 | 04:37:20 |
| W-RUB-M1 | `7a72e22` | `78767b6d92cbefd8` | 102.2 | 19.8 | 2 m 2 s | 596,459,520 | 04:39:23 |
| W-CITY | `7a72e22` | `200e492d85ba8b6d` | 461.7 | 69.9 | 8 m 53 s | 1,332,580,352 | 04:48:15 |
| W-TG-L | `7a72e22` | `5abe9104b92b20cf` | 1753.5 | 302.7 | 34 m 21 s | 6,603,501,568 | 05:22:36 |
| W-TG | `2398125` (review fixes) | `71eac97154cf844e` | 125.2 | 26.0 | 2 m 32 s | 584,835,072 | 05:32:03 |

The last run also shows the new `build` object: `"profile": "release"`, `"target_cpu":
"x86-64-v3"`, features sse4.2, popcnt, avx, avx2, bmi2 and fma. User time was 0.73–0.97 of wall
time in these runs (W-TG-L: 29 m 29 s user for 34 m 21 s wall; the rest went to other jobs), so
generation ran on about one core.

The `#[ignore]`d tests, each run once at the review commit `2398125` in its own process (`cargo
test --release -p vx-fixtures --test fixtures -- --ignored --exact <name> --nocapture`; the
first row with `--lib` and the test's path):

| Test | Result | Wall (`time` of the `cargo test` command) | Reported by the test | Started (UTC, 2026-12-16) |
|---|---|---|---|---|
| `tg::tests::all_columns_equal_the_prototype` | pass | 15.0 s | `h` max 461, `top` max 471, no column clamped (both pile settings) | 05:03:03 |
| `full_w_tg` | pass | 2 m 35 s | build 128.6 s; `VmHWM` 585,277,440 B; hash `0x71eac97154cf844e`; 64 chunks alone and 2 regions equal the full world | 05:03:18 |
| `full_w_rub_m1` | pass | 2 m 18 s | build 118.8 s; `VmHWM` 591,089,664 B; hash `0x78767b6d92cbefd8`; sub-box check as above | 05:05:53 |
| `full_w_city` | pass | 6 m 49 s | build 321.0 s; `VmHWM` 1,343,094,784 B; hash `0x200e492d85ba8b6d`; sub-box check as above | 05:08:11 |
| `full_w_tg_l` | pass | 29 m 37 s | build 1484.7 s; `VmHWM` 6,597,259,264 B; hash `0x5abe9104b92b20cf`; sub-box check as above | 05:22:40 |

**W-TG-L's memory, explained from the types** (computed, not measured): the 6.6 GB peak is
the 5.37 GB of node blobs plus `ChunkNode`'s in-memory copies of `brick_ref` and `brick_id`
(8 B per brick of a Node: 101,220,178 × 8 = 0.81 GB) plus the id allocator's `u16` generation
per id (0.20 GB, up to 0.40 GB of capacity), plus about 0.1 GB of per-chunk tables. The node
blobs themselves are large because, with report 01's strata and pebbles, 32.6 M of the 43.2 M
payload bricks are full bricks with several materials and the 58.0 M uniform bricks all sit in
Nodes (no chunk is Uniform), each with an id and a 4-byte `brick_ref`. ADR 0020's "about 1.3
GB" gives no derivation, so the gap cannot be attributed further here.

## Limitations

* **W-LIT has no interior scene** (no openly licensed one found; Sponza's licence is not open);
  its three CC0 scenes are kits and a scan, not assembled buildings or terrain, and are geometry
  only. Their assets are not in the repository (`tools/m1/fetch-w-lit.sh`).
* **LOD 0 only**; no coarser LODs.
* **Material ids are provisional** (`// STUB: provisional ids until the vx-material schema (M1
  gate 5)`): numbered as report 01's prototype; ids 15–18 unused and undefined.
* **No DS4 debris** in W-RUB-M1 (the pile is SYNTHESIS §2.1's static pile).
* **Generation is mostly single-threaded**: chunks are generated in parallel, but
  `VoxelWorld::build` samples every voxel of a mixed chunk sequentially through `WorldSource`.
* **Peak RSS** is `VmHWM` of `/proc/self/status` (Linux); on Windows `peak_rss_bytes` returns
  `None` and reports print "not measured" (no OS binding crate, AGENTS.md rule 6).
* W-CITY's buildings are identical apart from wall material, unrotated, with open windows and no
  exterior door (report 03's building has only its interior door).
* The views are data; no renderer here uses them yet. They carry no sun direction:
  `aadf_vs_masks` traces its sun-shadow rays toward `normalize(0.35, 0.8, 0.25)`, which
  B-AADF-1 needs as well (review finding, not changed here).
* **Memory:** W-TG-L peaks at about 6.6 GB; on this 15 GB VM run one W-TG-L build at a time.
* **Layer:** the brief placed this crate at L1, but ADR 0003 §2 rule 1 allows edges inside a
  layer only as SYN §4.2 lists them, and that table does not list `vx-fixtures` (it depends on
  the L1 crates `vx-voxel` and `vx-jobs`); the review left the choice to the lead. Resolved
  2026-12-16: ADR 0026 L50 makes it L3 (tooling) test support, beside `vx-bench`, for dev, test
  and bench use only ("Who may depend on it").
