# B-0013: B-REP-LIT on an interior and a Bistro region (W-LIT-BATH, W-LIT-BISTRO)

**Question:** ADR 0028 (lead rulings L52–L55, revision 2) keeps the interior part of M1 gate 3
open until a record files an openly licensed interior scene voxelised at 2.5 cm (L53; ADR 0020's
W-LIT follow-up), and c-skep M2 asks for B8P bytes on standard scenes next to published numbers.
The owner approved read access to `github.com/mmp/pbrt-v4-scenes` (L53 path (a), revision 2).
What do its Contemporary Bathroom (an interior) and its Amazon Lumberyard Bistro (the exterior
street) cost in the M1 store, measured and judged as B-0011 measures and judges B-REP-LIT, with
L52's two-sided reading, L54's per-column rule and L55's lower bounds applied?

**Scope:** two fixtures added to `vx-fixtures` (`lit_pbrt.rs`): **W-LIT-BATH**, the whole
bathroom, and **W-LIT-BISTRO**, a square region of the Bistro chosen by a rule written down before
any voxelisation ran ("Region rule"), read at 0.625 m per scene unit since the fix stage (finding
RV1, "Units and scale"). The repository's Bistro is the **exterior** (2,832,120
triangles, the count `bistro/README.txt` gives for "Exterior"); it is not called an interior here.
No asset, mesh or texture is committed: the files are fetched and checked by
`tools/m1/fetch-w-lit-pbrt.sh` against `tools/m1/w-lit-pbrt.pins`.

**Evidence class:** (a) counters (ADR 0004 §1): bytes, voxels, bricks, columns, steps. No timing
is a result: the 1-minute load was 3.23–4.02 during the fix stage's stage C run (2.89–3.54 during
the first filing's; above 1.5), so every wall time below is context.

**Verdict:**

- **B-REP-LIT, judged as L52 rules** (accounting T per surface voxel against report 01 Table A's
  buildings scene, 1.11 B; two-sided band 1 / 1.5 ≤ ratio ≤ 1.5): **W-LIT-BATH** 1.164 B,
  **1.048×**; **W-LIT-BISTRO** 1.421 B, **1.280×** (the first filing, which read the Bistro at
  1 m per scene unit: 1.316 B, 1.186×; Table 9). Both lie inside the band under both readings
  (the harness's one-sided `table_a_1_5x` and its new two-sided `table_a_1_5x_two_sided`, which
  ADR 0028's follow-up asked for). Neither scene triggers the re-derivation of the VRAM rows (which
  B-0009 and B-0011 already triggered).
- **ME-3, as L54 rules:** ≤ 3.0 B per surface voxel (accounting R) passes on both (1.338 B and
  1.614 B). The per-column rule is **context**, not a verdict, on W-LIT scenes: R per extent /
  domain / occupied column is 1.68 / 1.97 / 3.33 B on the bathroom and 12.44 / 12.41 / **18.01** B
  on the Bistro region, 0.690 of whose columns are occupied (0.914 in the first filing): above
  the 16 B limit per occupied column; finding F3 asked the lead whether such a region counts as a
  filled world under L54 (ruled: it does not, ADR 0030 L62).
- **L55:** both values are **lower bounds** for the same geometry (one fixture material per pbrt
  named material, one interior material per scene, alpha-textured triangles voxelised whole, the
  region's cut buildings left hollow, the Bistro's unit inferred; "Biases"). They may not be used
  alone to show that a budget is sufficient.
- **L53, interior:** W-LIT-BATH is an interior scene, voxelised at 2.5 cm, with its licence
  recorded **as the repository states it**: "CC Zero (Public Domain)", linking the Public Domain
  Mark 1.0, with no licence file in the folder and no check against Blend Swap's page (not
  fetched). Whether this closes the interior part of gate 3 with that caveat was left to the lead
  (finding F1; ruled: it does, ADR 0030 L61). **Published numbers:** no published SVDAG, SSVDAG,
  HashDAG, NAADF or Aokana size for either scene was fetched in the author's run; the review
  fetched one paper with Bistro Exterior numbers (CGF 42(2), Table 1), but they are colour-array
  sizes of another voxelisation; the independent check of the fix stage found NAADF and two DAG
  editing papers with no Bistro or bathroom; none of the fetched numbers can be compared like
  with like ("Literature"): c-skep M2's comparison stays open (ADR 0030 L64).
- **Independent checks** (AGENTS.md rule 8; fix stage, from `54e535b`): the voxel-space
  triangle lists hash bit for bit the same in Rust and in the independent Python reader on both
  scenes (the reader converts to metres on its own); 21 sub-boxes decided by exact rational
  clipping agree voxel for voxel (0 mismatches in 47,616 shell voxels); a voxel BFS agrees with
  the solidified fixtures on every voxel of both domains (76,854,960 and 4,618,547,500 voxels;
  0 mismatches); every new rule's mutation is caught by a test (25 of 25 in the first filing,
  after two tests added then; 5 of 5 for the fix stage's unit and licence rules). A second
  agent's review of the first filing ("Independent review") repeated the hash match with its
  own reader and the exact rule on 15 new boxes (0 mismatches), and found the Bistro's unit not
  established (RV1, fixed in the fix stage) and two published Bistro numbers (RV3). A third
  agent's check of the fix stage ("Independent check of the fix stage") repeated the pins, the
  hashes with three readers, 11 boxes with two exact checkers and the goldens (0 mismatches);
  its seven nits are fixed at integration ("Integration fixes").
- **B-FMT-1 (M1 form):** every walk and layout check passes (0 hit mismatches); keep-or-drop is
  not decided (needs B-ISA, M3).

**Date:** 2026-12-16. First filing: decisions written 14:38:18 UTC (before any voxelisation of
either scene); fetch 15:06–15:10; review and oracle runs 15:19–15:35; stage C 15:41:15 to
15:43:22; goldens, mutations and re-runs of the checks 15:44–16:08. Fix stage: the unit decision
written 17:29:38 (`decisions-unit-correction.txt`, before any voxelisation at the new unit); a
dry run of the Bistro reader and review from the uncommitted tree 17:32:38–17:34:27, used only
to write the goldens' values (not filed); stage C 17:42:38 to 17:52:20; independent checks
17:52:58–18:03:37; oracle self-test 18:03:34–18:07:06; goldens 18:04:07–18:07:56.

**Machine, toolchain, commit:** the cloud dev container (Intel Xeon Processor @ 2.10 GHz, cpu_id
family 6 / model 207 / stepping 2, cache 266,240 KB, 4 logical CPUs, 16,868,511,744 B RAM
(`free -b`), Linux 6.18.44-fc-v2641 x86_64); rustc 1.97.0 (2d8144b78 2026-07-07), release,
`target-cpu = x86-64-v3`. The fix stage's stage C ran from commit
`54e535bb3c5e85beef8f32fe898e43afba5111ea` with 0 changed files (`run-start-end.txt`; `dirty:
false` in every record); the first filing's from `bd161ebed19aeb36a348efd3d4a31f1843710b19`
(`first-filing-40-per-unit/run-start-end.txt`). The commit filing the fix stage changes no code;
it adds the results and this record's edits ("Filing"). The tables come from
`tools/m1/stage-c-tables.py` of `54e535b` (sections `lit-pbrt`, `rep`, `rep-materials`, `window`,
`fmt`, `fmt-delta`, `fmt-storage`, `env`).

## Read first

- **Fix stage (findings RV1 and RV6).** The review found the Bistro's unit not established
  (RV1). The fix stage reads it as **0.625 m per scene unit** (its meshes are centimetres under
  0.016-scale transforms; inferred, not proven: "Units and scale"), voxelises it at 2.5 cm
  relative to its objects (25 voxels per scene unit) and re-runs stage C, the goldens and the
  independent checks from commit `54e535b`. Every Bistro number below is of that run unless it
  is marked "first filing". The first filing (1 m per scene unit, 40 voxels per scene unit) is
  kept as context: Table 9 and `first-filing-40-per-unit/`. The bathroom is unchanged (same
  content hash, `bc227f53ba733f4e`, in both runs). RV6: the Bistro's licence field now gives the
  CC BY 4.0 URI.
- **The VM was loaded** (1-minute load 3.23–4.02 during the fix stage's stage C, 2.78 at its
  start; 2.89–3.54 during the first filing's; other agents' jobs held the big-fixture lock for a
  while each time). Counters do not depend on load; timings are context only.
- **What this record closes and what it does not.** It files an interior (the bathroom) and a
  second exterior street scene (the Bistro region) with B-REP-LIT verdicts. It does not show that
  any VRAM budget is sufficient (L55), does not compare with published numbers (none comparable
  was fetched), and does not settle the bathroom's licence beyond what its repository states.
- **ADR 0028** (`docs/adr/0028-lead-rulings-round-4.md`) is on the integration branch
  (`8eeb0e0`), not in this record's base `ec489c1`; its text was read from that commit.
- **Rulings on this record:** ADR 0030 (`docs/adr/0030-lead-rulings-round-6.md`, written at
  integration) rules on the findings left to the lead: W-LIT-BATH meets the interior part of
  gate 3 (L61, F1); W-LIT-BISTRO's region is not a filled-world fixture under L54 (L62, F3); the
  Bistro is read at 0.625 m per scene unit, its declared scale, with the first filing as context
  (L63, RV1); c-skep M2's comparison with published numbers stays open (L64, F2). The findings
  below are kept as filed.

## Scenes and licences

| fixture | scene file | what it is | licence as stated | attribution |
|---|---|---|---|---|
| W-LIT-BATH | `contemporary-bathroom/contemporary-bathroom.pbrt` | a bathroom interior (walls, floor, ceiling, bathtub, basin, mirror, shelves, towels), viewed from inside | `README.md`: "A model of a contemporary bathroom, courtesy of Mareck via [Blend Swap](https://www.blendswap.com/blend/13303). [CC Zero](http://creativecommons.org/publicdomain/mark/1.0/) (Public Domain) license." | Mareck via Blend Swap (blend 13303); pbrt-v4 conversion: mmp/pbrt-v4-scenes |
| W-LIT-BISTRO | `bistro/bistro_cafe.pbrt` | Amazon Lumberyard's Bistro exterior: a Paris street with shop fronts, a cafe terrace and facades | `bistro/LICENSE.txt`: the Creative Commons Attribution 4.0 International text; `README.md`: "licensed under a CC-BY license" | Amazon Lumberyard Bistro, Open Research Content Archive (ORCA), Amazon Lumberyard, 2017, http://developer.nvidia.com/orca/amazon-lumberyard-bistro; pbrt-v4 conversion: mmp/pbrt-v4-scenes; voxelised (modified) by vx-fixtures |

- **Source:** `github.com/mmp/pbrt-v4-scenes` at commit
  `30cf4a0346ae5a80a2d7a530a3ef7d0fa4f70572`, a partial sparse clone attached with the owner's
  approval. `tools/m1/w-lit-pbrt.pins` pins 1,731 files (338,262,222 bytes): the files the reader
  opens for the two scenes (6 `.pbrt` and 1,722 `.ply` files) plus `README.md`,
  `bistro/LICENSE.txt` and `bistro/README.txt`, each by size and SHA-256. It does not pin every
  scene file of the two folders (corrected in review, RV2): `bistro_vespa.pbrt`,
  `bistro_boulangerie.pbrt` and 13 bathroom PLY files named only on commented-out lines of
  `contemporary-bathroom/geometry.pbrt` (`mesh_00008`, `_00009`, `_00010`, `_00027`, `_00029`,
  `_00035`, `_00038`, `_00067`, `_00868`, `_00869`, `_00878`, `_00879`, `_00880`) are not
  pinned. No texture or image is pinned or fetched.
- **The bathroom's licence** is recorded exactly as `README.md` states it (SHA-256
  `570b84a7b0e13b7d69aaf8417c63f6fa48ed15ca58ea585f4c38974a34f33b08`). The link text says "CC
  Zero" while the URL is the Public Domain Mark 1.0, which is a mark, not the CC0 dedication; the
  folder holds no licence file; Blend Swap's page was not fetched. **Stated, not independently
  verified** (finding F1).
- **The Bistro's licence:** `bistro/LICENSE.txt` (SHA-256
  `9a9ef3c33320eebe6126b0c7dc327885806bde242283bbe6e4ae77641ad703e4`) is the CC BY 4.0 text;
  `bistro/README.txt` (SHA-256 `392c16e2b12c5000a5f012f43fa4b39da8b8c0c12c63b7aad827865c06ba949d`)
  gives the citation used above and "Exterior: 2,799,704 unique, 2,832,120 total" triangles. CC BY
  4.0 §3(a)(1) asks, of whoever shares the material, for the creator, a copyright notice, notices
  that refer to the licence and to its disclaimer of warranties, a URI of the material, an
  indication of changes, and the licence's text, URI or hyperlink (corrected in review, RV6: this
  sentence first said a link and an indication of changes were all). The `attribution` string
  (`PbrtLitScene::attribution`, in every `world.json`) carries the creator, the material's URI and
  the change (the voxelisation). Since the fix stage (RV6) the `licence` field reads "CC BY 4.0,
  https://creativecommons.org/licenses/by/4.0/ (text: bistro/LICENSE.txt; its Section 5
  disclaims warranties); no copyright notice supplied": the licence's URI (the one `README.md`
  links), its text and the disclaimer of warranties (Section 5 of `bistro/LICENSE.txt`). Neither
  `bistro/README.txt` nor the Bistro section of `README.md` supplies a copyright notice. Test
  `the_bistro_licence_and_attribution_carry_cc_by_4_0_s_notices`. Nothing of the scene is
  redistributed by this repository.

## Method

### Reading (`ply.rs`, `pbrt.rs`, `loop_subdiv.rs`, `lit_pbrt.rs`)

- **Pinned reads:** every file the reader opens is checked against the pins (size, then SHA-256)
  before it is parsed; an unpinned path, a size or hash mismatch, or a missing file is a typed
  error (`LitError::Unpinned`, `PinnedSize`, `PinnedHash`, `Io`). W-LIT-BATH reads 875 files
  (16,871,502 bytes), W-LIT-BISTRO 853 (321,357,313 bytes): every pinned scene file of each
  folder (the golden tests check this).
- **PLY:** binary little-endian 1.0 only; exactly a `vertex` element with float `x y z` (other
  scalar properties skipped) and a `face` element with a `uchar`/`uint8` count and `int`/`uint`
  indices; triangles only (pbrt-v4 would turn quads into bilinear patches, refused here);
  trailing bytes, out-of-range indices and non-finite positions are refused.
- **pbrt-v4 subset:** the directives the two scenes use, with pbrt's semantics: `Transform` is
  column-major and replaces the CTM, `Scale` and `Rotate` post-multiply (`Translate`,
  `ConcatTransform`, `Material` and object instancing are refused: the pinned files do not use
  them), `WorldBegin` resets the CTM, `AttributeBegin`/`End` save and restore it, `Include`
  is inlined (paths resolve against the top file's directory; an `Include` inside a file of
  another directory is refused, so pbrt's two possible readings cannot differ), `NamedMaterial`
  forward references resolve at the end. Shapes `plymesh`, `trianglemesh` and `loopsubdiv`
  with strict parameters (pbrt reports unused parameters as errors; so does this reader).
  Anything else is a typed error: no unknown directive, shape, parameter or path is silently
  accepted.
- **Loop subdivision:** a port of pbrt-v4's `LoopSubdivide` (f64): pbrt's vertex rings, its
  `beta`, its boundary rules and the final push to the limit surface. Tests: one level of a
  tetrahedron and of a single triangle against hand-derived positions, and a separate
  implementation from adjacency sets on a tetrahedron (0–3 levels) and on an octahedron, an open
  pyramid and a grid with a boundary (0–2 levels). The bathroom's two `loopsubdiv`
  shapes (2,048 and 2,336 control triangles, 2 levels) give 32,768 and 37,376 triangles.
- **Camera:** the eye of the scene's `LookAt` (refused unless the transform before it fixes the
  origin and is invertible, and unless `Camera` follows it directly, so that the eye is the camera
  position in world space).

### Units and scale

Scale: 40 voxels per metre (2.5 cm), as W-LIT (B-0011). Positions and the camera eye are
multiplied by the scene's metres per scene unit after reading (`PbrtLitScene::metres_per_unit`,
`lit_pbrt::scale_to_metres`; the oracle does the same): 1 for the bathroom, **0.625 for the
Bistro** (25 voxels per scene unit). The Bistro's factor was fixed in
`decisions-unit-correction.txt` (17:29:38 UTC) before any voxelisation at it ran.

- **The bathroom** reads as metres: its floor lies at y −0.011 to −0.001, its walls reach
  2.792 m and its bathtub (materials `bathtube`, `bathtube.001` and `bathtube.002`) spans
  1.634 m along x (measured at integration, "Integration fixes" C4; the first decision log's
  "1.65 m" has no recorded command); from the camera eye the floor is 1.251 m below, the ceiling
  1.542 m above and the walls along ±x 2.5 m away each (review, `units-rays.jsonl`, line 2).
- **The Bistro is read at 0.625 m per scene unit** (fix stage, finding RV1; the first filing read
  it as metres and said "the Bistro's camera eyes are 2.5 to 3.9 m above the street"). Evidence:
  - **Transforms.** 1,545 of its 1,591 shapes (all 741 `trianglemesh` and 804 of 850 `plymesh`
    shapes) sit under a uniform `Transform` scale of 0.016000 (six decimals), 22 under uniform
    scales from 0.014240 to 0.016811 and 24 under non-uniform ones (`unit-correction/`
    `unitsurvey.json`; the review counted 3,864 of 3,888 column norms at 0.016,
    `units-xf.json`).
  - **Mesh sizes.** Read as centimetres, the meshes have everyday sizes: a `Paris_Table_Terrace`
    mesh is 84.34 units tall, a `Paris_Chair_01` mesh 102.59 and the `Vespa` mesh 128.74
    (`unit-correction/localext.txt`: each mesh's local z extent, which the transforms map to
    world height, `world_dy` = z × 0.016; the file counts identical output lines of
    `localext.py`, "Commands"). In scene units (× 0.016) the same objects are 1.349, 1.641
    and 2.06 tall (`units-sizes.txt`): as metres, the table would stand far above the most
    common table heights, "18–30 inches (46–76 cm)" (Wikipedia, "Table (furniture)", fetched in
    review). `unitsurvey.json`'s `local_dy_*` fields are the meshes' local y extent, which is
    horizontal for these meshes (the tables' 116.37–124.96 beside their height 84.34); they
    are not used.
  - **Metadata.** The header of `bistro_cafe.pbrt` carries the FBX metadata that assimp's pbrt
    exporter writes (its `WriteMetaData` prints the same "# Scene metadata:" lines and
    "Vector3D (unable to print)"): `UnitScaleFactor : 100` and `OriginalUnitScaleFactor : 1`.
    assimp's FBX importer reads that factor as the "size relative to cm"
    (`unit-correction/assimp-sources.txt`): the file declares the metre, and its original was
    authored in centimetres.
  - **Reading.** Centimetre meshes under a 0.016 scale make a scene unit 1 / 0.016 = 62.5 cm.
    Then the table is 0.84 m tall, the chair 1.03 m, the Vespa 1.29 m, and the `bistro_cafe`
    camera eye (y = 2.5 units) is 2.203 units = 1.38 m above the cobblestones below it, which
    lie at y ≈ 0.297 units (`units-rays.jsonl`, line 1). The table and the chair are somewhat
    taller than the common sizes above; that is not resolved here.
  - **Not proven.** The file's declared unit is the metre; where the factor 1.6 between 0.01 and
    0.016 entered (the FBX node hierarchy or its conversion) is not known, and ORCA's FBX was not
    fetched. The first filing's numbers (Table 9) are those of the declared unit. The lead
    ruled 0.625 m per scene unit, with the first filing as context (ADR 0030 L63, RV1).
- Elsewhere in this record, metres given for the Bistro are scene units × 0.625 (the first
  filing's tables in `first-filing-40-per-unit/` label scene units as metres).

### Materials (provisional)

One fixture material per pbrt `NamedMaterial`, in order of definition: id 64 + index (41 in the
bathroom, 132 in the Bistro). They are stand-ins for geometry only: B8P bytes depend on how many
distinct materials meet in a brick, not on what they are; a material schema maps them later (ADR
0025). The pbrt types (`coateddiffuse`, `conductor`, `dielectric`, `diffuse`, `measured`,
`coatedconductor`) are recorded in `world.json`. Glass, water and emissive shapes are voxelised
as solid like any other shape.

### Region rule (written before any voxelisation; `decisions-before-voxelisation.txt`)

The whole Bistro at 2.5 cm is a 4,348 × 1,282 × 4,615-voxel domain at the corrected unit
(6,955 × 2,048 × 7,381 at the first filing's; the decision estimated about 26 GB of static build
bytes for that one): over the 4 GiB budget either way. The rule, logged at 14:38:18 UTC before
either scene was voxelised and applied unchanged at the corrected unit
(`decisions-unit-correction.txt` item 3): a square of 2·half columns centred on the column of
the `bistro_cafe.pbrt` camera eye (x = −11.7, z = 6.5 scene units; −7.3125 m, 4.0625 m), all
heights (y trimmed to the layers the kept triangles touch), side the largest of 128, 64, 32, …
chunks whose static build bytes (`voxelize::build_bytes`) fit **half** of the 4 GiB budget; no
fallback. Kept: every triangle whose x and z extents touch the square; their parts outside it are
clipped at the region's sides (the pad layers stay empty). The fix stage's run measured
23,015,000,758 B for 128, 5,988,275,270 B for 64 and 1,423,719,646 B for 32 chunks (≤ 2^31):
**32 chunks** (51.2 m, 81.92 scene units), 1,782,243 of the 2,832,120 triangles kept. (First
filing: the decision predicted 32 chunks, 64 chunks "~7.6 GB"; it measured 36,467,331,262 B,
8,068,593,784 B and 2,133,283,288 B: 32 chunks, 51.2 scene units, 1,205,572 triangles kept.)

### Solidification (`voxelize.rs`, "Air seeds and the interior rule")

As W-LIT (B-0011), with two additions fixed in the same decision log: (1) the outside is the empty
voxels 6-connected to the domain boundary **or to the camera eye's voxel** (the bathroom is a
closed room; its air is reached from the camera); (2) the one interior material per scene is the
fixture material with the most shell voxels next to a cavity (ties to the smaller id): `wood`
(id 101; 11,399 of 19,754 votes) in the bathroom and `MASTER_Concrete` (id 139; 2,103,761 of
8,370,818) in the Bistro region (first filing: `MASTER_Concrete_Smooth`, id 143; 1,587,319 of
7,082,008).

### Deviations from pbrt's scene (all counted; none changes a pinned file)

| deviation | W-LIT-BATH | W-LIT-BISTRO |
|---|---|---|
| alpha-textured shapes voxelised whole (pbrt cuts them by the texture's alpha) | 0 | 243 shapes, 300,828 triangles (0.106 of the scene) |
| emissive (`AreaLightSource`) shapes voxelised like any shape | 5 shapes, 1,538 triangles | 102 shapes, 20,638 triangles |
| `ReverseOrientation` (no effect on voxels) | 8 shapes | 0 |
| shapes under a `Rotate` (would round differently elsewhere) | 0 | 0 |
| positions parsed as f64 from the decimal text (pbrt reads binary32) | all `trianglemesh`/`loopsubdiv` values | all `trianglemesh` values |
| region sides: cut buildings are open to the outside, so left hollow | – | yes (not measured how many voxels) |

### Measurement (as B-0009 and B-0011) and the judged Table A scene

The harness is B-0009's (`crates/vx-raycast/examples/m1_stage_c`, `--only rep,fmt`), one process
per scene, with three changes in this record's code commit: the pbrt worlds; a two-sided verdict
field `table_a_1_5x_two_sided` beside `table_a_1_5x` (ADR 0028 L52's follow-up); and
`me3_bytes_per_column` as `context` on the W-LIT worlds (L54; the value stays in `detail`).
Surface voxel, accountings T and R, hidden bricks and columns are B-0009's definitions (B-0011,
"Measurement").

**Judged scene: buildings (1.11 B) for both.** Report 01's buildings scene is houses with walls,
windows, slabs, partitions, furniture boxes and roofs (01 §4.1). The bathroom is a building's
interior (walls, floor, ceiling, fittings, furniture); the Bistro region is a street of buildings
(facades, roofs, shop fronts, cafe furniture) over a paved street. The other three Table A scenes
are context (Table 3). The choice is fixed in `worlds.rs` (`table_a_scene`), before the run.

### Commands

Fix stage (from commit `54e535b`; `$C` is the clone at `30cf4a0`, `R` this record's results
directory, `$L` the big-fixture lock, `$O` the oracle, `$A` `$W/assets/pbrt-v4-scenes`):

```text
S=/tmp/claude-0/s/285910156668/scratchpad; W=$S/wlitpbrt; L=$S/locks/big-fixture.lock
python3 -I R/unit-correction/bin/unitsurvey.py $C/bistro unitsurvey.json
python3 -I R/unit-correction/bin/localext.py $C/bistro Vespa,Paris_Table_Terrace,Paris_Chair_01 \
    | python3 -I R/unit-correction/bin/localext-count.py > localext.txt   # count: integration
VX_W_LIT_DIR=$W/assets STAGE_C_LOCK=$L CARGO_BUILD_JOBS=2 tools/m1/stage-c.sh \
    $W/run0013b/stage-c --fixtures "W-LIT-BATH W-LIT-BISTRO" -- --only rep,fmt   # run0013b.sh
tools/m1/stage-c-fill.py <scene dir> stage-c.log 0 "<note>"   # one call per scene
# review0013b.sh, per scene (the Bistro's Rust runs under flock $L):
python3 -I $O $A <scene> reader > review/reader-<scene>.json
python3 -I $O $A <scene> boxes review/<scene>.boxes > review/boxes-<scene>.json
target/release/examples/w_lit_pbrt_review <scene> --assets $W/assets \
    --boxes review/<scene>.boxes --out DUMPS > review/review-<scene>-boxes.json
python3 -I $O $A <scene> check review/<scene>.boxes DUMPS review/review-<scene>-boxes.json \
    > review/oracle-<scene>.json
target/release/examples/w_lit_pbrt_review <scene> --assets $W/assets --bfs \
    > review/review-<scene>-bfs.json
$S/wlitpbrt-bin/selftest_rv.sh                              # review/oracle-selftest.txt
# goldens_rv.sh (goldens.log), both under flock $L:
VX_W_LIT_DIR=$S/w-lit-assets cargo test --release -p vx-fixtures --test w_lit -- --ignored \
    --nocapture --test-threads 1                            # the glTF scenes
VX_W_LIT_DIR=$W/assets cargo test --release -p vx-fixtures --test w_lit_pbrt -- --ignored \
    --nocapture --test-threads 1                            # these scenes
python3 -I $S/wlitpbrt-bin/mutate_rv.py <worktree> mutations-rv.json
python3 tools/m1/stage-c-tables.py docs/benchmarks/results/0013-b-rep-lit-interior <section>
```

First filing (from commit `bd161eb`; its outputs are in `first-filing-40-per-unit/`, apart from
`fetch/` and `mutations*.json`, which still apply: the fix stage changes no rule they test):

```text
S=/tmp/claude-0/s/285910156668/scratchpad; W=$S/wlitpbrt   # scratch directories of the run
tools/m1/fetch-w-lit-pbrt.sh $W/assets --from /home/user/mmp/pbrt-v4-scenes   # fetch/fetch-from.log
tools/m1/fetch-w-lit-pbrt.sh $W/clone-test                  # fresh sparse clone; fetch-clone.log
$S/wlitpbrt-bin/tamper.sh                                   # fetch/fail-closed-checks.log
CARGO_BUILD_JOBS=2 cargo build --release -p vx-fixtures --example w_lit_pbrt_review
target/release/examples/w_lit_pbrt_review W-LIT-BATH --assets $W/assets --bfs
flock $S/locks/big-fixture.lock target/release/examples/w_lit_pbrt_review W-LIT-BISTRO \
    --assets $W/assets [--bfs]                              # review/review-*.json
O=tools/m1/w-lit-pbrt-oracle.py; A=$W/assets/pbrt-v4-scenes   # python3 -I, std-only
python3 -I $O $A <scene> reader > review/reader-<scene>.json
python3 -I $O $A <scene> boxes review/<scene>.boxes > review/boxes-<scene>.json
target/release/examples/w_lit_pbrt_review <scene> --assets $W/assets \
    --boxes review/<scene>.boxes --out $W/oracle/<dump> > review/review-<scene>-boxes.json
python3 -I $O $A <scene> check review/<scene>.boxes $W/oracle/<dump> \
    review/review-<scene>-boxes.json > review/oracle-<scene>.json
VX_W_LIT_DIR=$W/assets STAGE_C_LOCK=$S/locks/big-fixture.lock CARGO_BUILD_JOBS=2 \
    tools/m1/stage-c.sh $W/run0013/stage-c --fixtures "W-LIT-BATH W-LIT-BISTRO" -- --only rep,fmt
tools/m1/stage-c-fill.py <scene dir> stage-c.log 0 "<note>"   # one call per scene ("Filing")
VX_W_LIT_DIR=$S/w-lit-assets cargo test --release -p vx-fixtures --test w_lit -- --ignored \
    --nocapture --test-threads 1                            # goldens.log, the glTF scenes
VX_W_LIT_DIR=$W/assets flock $S/locks/big-fixture.lock cargo test --release -p vx-fixtures \
    --test w_lit_pbrt -- --ignored --nocapture --test-threads 1   # goldens.log, these scenes
python3 -I $S/wlitpbrt-bin/mutate.py <worktree> mutations.json   # mutations.json, -rerun.json
python3 tools/m1/stage-c-tables.py docs/benchmarks/results/0013-b-rep-lit-interior <section>
```

The driver scripts (`$S/wlitpbrt-bin/run0013.sh` and `run0013b.sh` for stage C, `tamper.sh`,
`mutate.py`, `mutate_rv.py`, `review0013b.sh`, `selftest_rv.sh`, `goldens_rv.sh`, `rss.py` for peak
RSS of child processes) are scratch files, not committed; what they ran is listed above and in the
result files. Each process expected above 2 GB peak RSS (the Bistro review, BFS, goldens and stage
C) ran under the big-fixture lock.

## Results

### Table 1: the scenes (reading, placement, voxelisation)

| scene | triangles | shapes | named materials | m per scene unit | camera eye (m) | region: chunks per side (tried: chunks, static build bytes) | kept / whole triangles | bounds (m, whole scene) | shift (voxels) | domain (voxels) | extent (chunks) | shell voxels | interior voxels | occupied voxels |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| W-LIT-BATH | 601,642 | loopsubdiv 2, plymesh 872 | 41 | 1 | 0.0, 1.25, -0.5 | whole scene | - | 11.27 x 7.56 x 13.71 | -311, -178, -452 | 455 x 306 x 552 | 8 x 5 x 9 | 389,736 | 33,335 | 423,071 |
| W-LIT-BISTRO | 2,832,120 | plymesh 850, trianglemesh 741 | 132 | 0.625 | -7.3125, 1.5625, 4.0625 | 32 (128: 23,015,000,758; 64: 5,988,275,270; 32: 1,423,719,646) | 1,782,243 / 2,832,120 | 108.60 x 31.93 x 115.26 | -1318, -9, -863 | 2,050 x 1,099 x 2,050 | 32 x 18 x 32 | 40,958,987 | 112,840,265 | 153,799,252 |

The bathroom's bounds include geometry outside the room (the scene is a set built around the
camera); its outside is reached from the boundary, the room's air from the camera eye. The
Bistro region's world voxel (x, y, z) is domain voxel (x + 1, y, z + 1) (`LitFixture::origin`).

### Table 2: B-REP-LIT per scene (surface voxels, T and R, verdicts)

| scene | surface voxels | non-empty bricks | hidden bricks (share) | payload bricks | T B / surface voxel | R B / surface voxel | columns: extent / domain / occupied | T B / column: extent / domain / occupied | R B / column: extent / domain / occupied |
|---|---|---|---|---|---|---|---|---|---|
| W-LIT-BATH | 369,613 | 5,302 | 44 (0.008) | 5,280 | 1.164 | 1.338 | 294,912 / 251,160 / 148,455 | 1.46 / 1.71 / 2.90 | 1.68 / 1.97 / 3.33 |
| W-LIT-BISTRO | 32,319,782 | 677,614 | 178,113 (0.263) | 505,884 | 1.421 | 1.614 | 4,194,304 / 4,202,500 / 2,895,869 | 10.95 / 10.93 / 15.86 | 12.44 / 12.41 / 18.01 |

| scene | criterion | verdict | value | rule |
|---|---|---|---|---|
| W-LIT-BATH | `table_a_1_5x` (one-sided) | pass | T 1.164 B, ratio 1.048 to buildings (1.110) | at most 1.5× Table A |
| W-LIT-BATH | `table_a_1_5x_two_sided` (**the verdict**, L52) | **pass** | ratio 1.048 | 1 / 1.5 ≤ ratio ≤ 1.5 |
| W-LIT-BATH | `me3_bytes_per_surface_voxel` | **pass** | R 1.338 B | ≤ 3.0 B (ACCEPTANCE ME-3) |
| W-LIT-BATH | `me3_bytes_per_column` | context (L54) | R 1.677 B per extent column | judged on filled-world fixtures only |
| W-LIT-BISTRO | `table_a_1_5x` (one-sided) | pass | T 1.421 B, ratio 1.280 to buildings (1.110) | at most 1.5× Table A |
| W-LIT-BISTRO | `table_a_1_5x_two_sided` (**the verdict**, L52) | **pass** | ratio 1.280 | 1 / 1.5 ≤ ratio ≤ 1.5 |
| W-LIT-BISTRO | `me3_bytes_per_surface_voxel` | **pass** | R 1.614 B | ≤ 3.0 B (ACCEPTANCE ME-3) |
| W-LIT-BISTRO | `me3_bytes_per_column` | context (L54) | R 12.438 B per extent column | judged on filled-world fixtures only |

Bytes: T 430,148 / R 494,672 on the bathroom; T 45,935,680 / R 52,168,272 on the Bistro region.
Surface voxels by B-0009's definition (neighbours outside the extent count as empty); with them
counted as solid the Bistro has 32,317,904 (the bathroom the same 369,613). 20,123 of the
bathroom's shell voxels have no empty 6-neighbour. Raw-mode bricks: 0 on both. Uniform chunks:
0 (bathroom), 153 (Bistro).

### Table 3: Table A context (T against every Table A scene)

| scene | Table A scene | Table A B/surf | T B/surf | ratio | Table A KiB/m² (printed "KB") | Table A B/col (KiB x 1024 / 1600) | T B/col | ratio |
|---|---|---|---|---|---|---|---|---|
| W-LIT-BATH | terrain_grass | 2.94 | 1.164 | 0.396 | 24.5 | 15.68 | 1.46 | 0.093 |
| W-LIT-BATH | buildings | 1.11 | 1.164 | 1.048 | 11.3 | 7.23 | 1.46 | 0.202 |
| W-LIT-BATH | rubble | 1.74 | 1.164 | 0.669 | 14.8 | 9.47 | 1.46 | 0.154 |
| W-LIT-BATH | foliage | 1.72 | 1.164 | 0.677 | 20.3 | 12.99 | 1.46 | 0.112 |
| W-LIT-BISTRO | terrain_grass | 2.94 | 1.421 | 0.483 | 24.5 | 15.68 | 10.95 | 0.698 |
| W-LIT-BISTRO | buildings | 1.11 | 1.421 | 1.280 | 11.3 | 7.23 | 10.95 | 1.514 |
| W-LIT-BISTRO | rubble | 1.74 | 1.421 | 0.817 | 14.8 | 9.47 | 10.95 | 1.156 |
| W-LIT-BISTRO | foliage | 1.72 | 1.421 | 0.826 | 20.3 | 12.99 | 10.95 | 0.843 |

Shape counters that set the judged value: 69.71 (bathroom) and 47.70 (Bistro) surface voxels per
non-empty brick; 2.49 and 11.16 surface voxels per occupied column; 75.01 and 84.56 mean payload
bytes per payload brick (`lit-pbrt` section).

### Table 4: palette histogram (payload bricks by distinct non-empty materials)

| scene | payload bricks | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 |
|---|---|---|---|---|---|---|---|---|---|
| W-LIT-BATH | 5,280 | 4,648 (0.880) | 418 (0.079) | 159 (0.030) | 39 (0.007) | 10 (0.002) | 5 (0.001) | 1 (0.000) | 0 (0.000) |
| W-LIT-BISTRO | 505,884 | 325,870 (0.644) | 142,184 (0.281) | 29,526 (0.058) | 6,681 (0.013) | 1,297 (0.003) | 279 (0.001) | 45 (0.000) | 2 (0.000) |

### Table 5: LOD 0 window (context; render ring 0 per tier preset, box view `box_level`)

| scene | tier (R chunks) | ring chunks in extent / ring chunks | node chunks | R bytes (MiB) | R B / column |
|---|---|---|---|---|---|
| W-LIT-BATH | LOW (24), MID (45), HIGH (88) | 360 / 117,649; 360 / 753,571; 360 / 5,545,233 | 84 | 494,672 (0.47) | 1.68 |
| W-LIT-BISTRO | LOW (24), MID (45), HIGH (88) | 18,432 / 117,649; 18,432 / 753,571; 18,432 / 5,545,233 | 5,060 | 52,168,272 (49.75) | 12.44 |

No ring lies inside either extent: the window bytes are those of the scene's chunks inside the
ring, not of a filled window (as B-0011's Table 4). All four views per tier are in the `window`
section (on the Bistro, LOW's rings of the views `box_grazing_1.7m` and `box_aerial` hold 14,976
and 14,112 of the extent's 18,432 chunks).

## Results: B-FMT-1 (M1 form)

### Table 6: each aid against off (960 × 544, four box views pooled), and storage checks

| scene | config | pool bytes Δ vs off | primary steps mean (Δ) | primary eff (util) | primary B / ray | primary loads / ray | sun eff | sun B / cast ray | hit mismatches vs off |
|---|---|---|---|---|---|---|---|---|---|
| W-LIT-BATH | off | 0 | 16.071 (+0.000) | 17.73 (0.906) | 11.336 | 26.97 | 8.02 | 16.126 | 0 |
| W-LIT-BATH | cell_mask_in_blocks | 4,720 | 16.449 (+0.378) | 18.47 (0.891) | 11.522 | 28.14 | 9.07 | 16.615 | 0 |
| W-LIT-BATH | cell_mask_replacing_blocks | 4,720 | 16.563 (+0.492) | 18.13 (0.913) | 10.272 | 26.68 | 8.12 | 14.744 | 0 |
| W-LIT-BATH | exposed_only_compaction | 0 | 16.071 (+0.000) | 17.73 (0.906) | 11.336 | 26.97 | 8.02 | 16.126 | 0 |
| W-LIT-BATH | brick_summary_n5 | 2,272 | 16.071 (+0.000) | 17.73 (0.906) | 11.261 | 26.97 | 8.02 | 16.030 | 0 |
| W-LIT-BATH | occ_aligned_8 | 2,272 | 16.071 (+0.000) | 17.73 (0.906) | 11.261 | 26.97 | 8.02 | 16.030 | 0 |
| W-LIT-BATH | node_masks_interleaved | 0 | 16.071 (+0.000) | 17.73 (0.906) | 11.533 | 26.97 | 8.02 | 15.954 | 0 |
| W-LIT-BISTRO | off | 0 | 18.744 (+0.000) | 25.26 (0.742) | 24.500 | 30.69 | 20.78 | 35.493 | 0 |
| W-LIT-BISTRO | cell_mask_in_blocks | 1,293,440 | 19.226 (+0.482) | 26.18 (0.734) | 25.086 | 32.21 | 22.16 | 36.483 | 0 |
| W-LIT-BISTRO | cell_mask_replacing_blocks | 1,293,440 | 18.766 (+0.021) | 24.65 (0.761) | 22.294 | 30.59 | 19.88 | 31.847 | 0 |
| W-LIT-BISTRO | exposed_only_compaction | -40,992 | 18.744 (+0.000) | 25.26 (0.742) | 24.511 | 30.69 | 20.78 | 35.519 | 0 |
| W-LIT-BISTRO | brick_summary_n5 | 720,128 | 18.744 (+0.000) | 25.26 (0.742) | 24.267 | 30.69 | 20.78 | 35.119 | 0 |
| W-LIT-BISTRO | occ_aligned_8 | 720,128 | 18.744 (+0.000) | 25.26 (0.742) | 24.267 | 30.69 | 20.78 | 35.119 | 0 |
| W-LIT-BISTRO | node_masks_interleaved | 0 | 18.744 (+0.000) | 25.26 (0.742) | 25.076 | 30.69 | 20.78 | 35.863 | 0 |

| scene | primary rays | sun rays cast | base walk == mode B (rays checked; mismatches) | modelled base layout == blobs (mismatching nodes) | payload bricks | payload bytes | verdict |
|---|---|---|---|---|---|---|---|
| W-LIT-BATH | 2,088,960 | 912,526 | 3,001,486; 0 | 0 | 5,280 | 396,076 | pass |
| W-LIT-BISTRO | 2,088,960 | 1,374,521 | 3,463,481; 0 | 0 | 505,884 | 42,776,680 | pass |

## Independent checks (AGENTS.md rule 8)

### Table 7: what was checked, how, and the result

Fix stage, from `54e535b` (`review/`; the first filing's checks, from `bd161eb`, are in
`first-filing-40-per-unit/review/` and gave the same result on the bathroom):

| check | method | W-LIT-BATH | W-LIT-BISTRO |
|---|---|---|---|
| voxel-space triangles, whole placement | SHA-256 over every triangle's f64 vertices and material, Rust (`w_lit_pbrt_review`) vs Python (`w-lit-pbrt-oracle.py reader`: own PLY reader, pbrt tokenizer, Loop subdivision and conversion to metres) | equal: `35ae32a3…975e` (601,642) | equal: `064a7559…8900` (2,832,120) |
| the fixture's triangles (region: kept, region coordinates) | same, plus shift, domain and the region rule's candidates | equal (whole scene) | equal: `01db047b…a33a` (1,782,243); candidates and 32 chunks equal |
| shell voxels in sub-boxes | 24³ boxes (random triangles, materials meeting, thinnest triangle, a face-plane triangle; for the region one box per side where a kept triangle crosses the clip plane) decided by exact rational clipping (`w-lit-oracle.py`), pad layers dropped | 9 boxes, 897,825 exact tests, 16,507 shell voxels, 3,233 voxels where materials meet: 0 mismatches | 12 boxes, 681,617 exact tests, 31,109 shell voxels, 4,620 where materials meet: 0 mismatches |
| solidified voxels in the boxes | shell keeps its material; empty voxels are 0 or the interior material; 6-adjacent empty voxels agree | 0 / 0 | 0 / 0 |
| every voxel of the domain | breadth-first search from the boundary and the eye voxel (`--bfs`), compared with the fixture; interior votes recounted | 76,854,960 voxels: 0 mismatches; votes equal | 4,618,547,500 voxels: 0 mismatches; votes equal |
| goldens (`tests/w_lit_pbrt.rs`, ignored) | files, bytes, shapes, eye, region, placement, counts, content hash, chunks, bricks, 4,096 sampled voxels world vs fixture | pass (`bc227f53ba733f4e`) | pass (`3644c6a336c0413b`; VmHWM 1,937,858,560 B) |
| W-LIT glTF goldens (no code they use changed) | `tests/w_lit.rs`, ignored | fort, cliff, facade pass with B-0011's hashes | |
| oracle self-test | the oracle with the Bistro at 1 m per scene unit; a zeroed shell voxel in a dump; the unchanged inputs (`review/oracle-selftest.txt`) | | exit 1 (whole and fixture hashes, shift, domain, triangles, region candidates, 36,398 voxels differ), exit 1, exit 0 |
| fetch fails closed | first filing (`fetch/`); the fetch script and pins are unchanged | exit 1 (file not kept), 1 (file kept), 1, 2, 0 | |
| mutations | first filing: 25 one-line breaks of new rules (`mutations.json`, `mutations-rerun.json`); fix stage: 5 (no conversion, the Bistro at 1 m, positions kept, eye kept, the first filing's licence string; `mutations-rv.json`) | 25 of 25 (23 at first; two tests added then); 5 of 5, each by `the_scenes_are_read_in_metres` or the licence test | |

Peak RSS (`ru_maxrss` of the child process, context), fix stage: review with BFS 187,584 KiB
(bathroom) and 3,018,008 KiB (Bistro, wall 261.1 s); Bistro review with boxes 2,137,472 KiB;
oracle reader 407,792 / 1,440,112 KiB; oracle check 409,840 / 1,445,284 KiB; stage C (VmHWM)
250,302,464 B / 1,937,285,120 B (first filing: Bistro BFS 4,157,688 KiB, stage C 2,638,835,712
B; `first-filing-40-per-unit/`).

## Run environment

### Table 8: records (wall and CPU seconds are context, not results)

Fix stage (the first filing's rows, from `bd161eb`, are in `first-filing-40-per-unit/`):

| scene | record | start (UTC) | end (UTC) | 1-min load start / end | steal ticks | timing status | wall s | CPU s | git commit | dirty |
|---|---|---|---|---|---|---|---|---|---|---|
| W-LIT-BATH | world | 2026-12-16T17:42:59Z | 2026-12-16T17:43:00Z | 3.23 / 3.23 | 1 | not measured | 0.7 | 0.7 | 54e535bb3c5e | false |
| W-LIT-BATH | surface_pass | 2026-12-16T17:43:00Z | 2026-12-16T17:43:00Z | 3.23 / 3.23 | 0 | not measured | 0.0 | 0.0 | 54e535bb3c5e | false |
| W-LIT-BATH | b_rep_1 | 2026-12-16T17:43:00Z | 2026-12-16T17:43:00Z | 3.23 / 3.23 | 0 | not measured | 0.0 | 0.0 | 54e535bb3c5e | false |
| W-LIT-BATH | b_fmt_1 | 2026-12-16T17:43:00Z | 2026-12-16T17:43:23Z | 3.23 / 3.82 | 92 | not measured | 23.5 | 59.5 | 54e535bb3c5e | false |
| W-LIT-BISTRO | world | 2026-12-16T17:51:02Z | 2026-12-16T17:51:52Z | 4.02 / 3.26 | 104 | not measured | 49.5 | 55.7 | 54e535bb3c5e | false |
| W-LIT-BISTRO | surface_pass | 2026-12-16T17:51:52Z | 2026-12-16T17:51:52Z | 3.26 / 3.26 | 1 | not measured | 0.2 | 0.5 | 54e535bb3c5e | false |
| W-LIT-BISTRO | b_rep_1 | 2026-12-16T17:51:52Z | 2026-12-16T17:51:52Z | 3.26 / 3.26 | 0 | not measured | 0.0 | 0.1 | 54e535bb3c5e | false |
| W-LIT-BISTRO | b_fmt_1 | 2026-12-16T17:51:52Z | 2026-12-16T17:52:20Z | 3.26 / 3.62 | 111 | not measured | 28.4 | 78.7 | 54e535bb3c5e | false |

| scene | complete | reduced parameters | peak RSS (VmHWM, B) | content hash | extent (chunks) | workers |
|---|---|---|---|---|---|---|
| W-LIT-BATH | false | 0 | 250,302,464 | `bc227f53ba733f4e` | 8 x 5 x 9 | 2 |
| W-LIT-BISTRO | false | 0 | 1,937,285,120 | `3644c6a336c0413b` | 32 x 18 x 32 | 2 |

The Bistro waited for the big-fixture lock (another process held it): `stage-c.log` line 14
shows the wait, without times. The times that bound it, 17:43:23 and 17:51:02, are Table 8's end
of the bathroom's `b_fmt_1` record and start of the Bistro's `world` record.

`complete` is false because `--only rep,fmt` runs B-REP-1 and B-FMT-1 only, as B-0011.

## Verdicts per criterion

| criterion | scene | verdict | where |
|---|---|---|---|
| B-REP-LIT: T per surface voxel within 1.5× of Table A buildings, both ways (L52) | W-LIT-BATH | pass (1.048×) | Table 2 |
| same | W-LIT-BISTRO | pass (1.280×; first filing 1.186×) | Table 2; Table 9 |
| ME-3 per surface voxel (≤ 3.0 B, R) | both | pass (1.338 B, 1.614 B) | Table 2 |
| ME-3 per column (≤ 16 B, R) | both | context, not judged (L54) | Table 2; F3 |
| B-REP-LIT: bytes at the LOD 0 window | both | recorded (lower bounds: no ring inside its extent) | Table 5 |
| B-FMT-1 (M1 form) consistency | both | pass | Table 6 |
| interior scene, openly licensed, at 2.5 cm (ADR 0020 follow-up; L53) | W-LIT-BATH | filed; licence as stated, not verified | "Scenes and licences"; F1 |
| the Bistro at 2.5 cm relative to its objects | W-LIT-BISTRO | filed at the inferred 0.625 m per scene unit; not proven | "Units and scale"; RV1 |
| B8P bytes next to published numbers (c-skep M2) | both | not met: no comparable published number fetched | "Literature" |

## Literature (published numbers, fetched in this run)

- **Aokana** (Fang, Wang, Wang, "Aokana: A GPU-Driven Voxel Rendering Framework for Open World
  Games", Proc. ACM Comput. Graph. Interact. Tech. 8(1), Article 10, May 2025; arXiv 2505.02017v1),
  Table 1, page 10:13: storage of San Miguel (16K–64K) and Sponza (16K–32K) for Aokana, HashDAG
  and SVDAG, and of Greenfield (8K) for Aokana and SVDAG only (Aokana 58.85 MB geometry and
  779.54 MB colour, SVDAG 46.14 MB; added at integration, C1), e.g. San Miguel at 64K: SVDAG
  2,483.90 MB geometry; HashDAG 639.86 MB geometry and 2,835.19 MB colour. **No Bistro.** The
  table gives megabytes per scene and resolution, not surface-voxel counts, so bytes per surface
  voxel cannot be derived from it.
- **Hybrid Voxel Formats for Efficient Ray Tracing** (Arbore, Liu, Wefel, Gao, Shaffer; arXiv
  2410.14128v1, 18 Oct 2024): evaluates San Miguel, Hairball, Buddha and Sponza; **no Bistro**.
- **Editing Compressed High-resolution Voxel Scenes with Attributes** (Molenaar, Eisemann;
  Computer Graphics Forum 42(2), Eurographics 2023, pp. 235–243, DOI 10.1111/cgf.14757; fetched
  in review from `diglib.eg.org`, HTTP 200, PDF SHA-256
  `d6329f15c45fd4307622fe7fe01048a080f9799790668538152e5b30e110f543`; the author's run got HTTP
  503). Table 1, page 243, gives "the size of the uncompressed colour array (24 bit per colour)"
  of "voxelized versions of the ... Lumberyard Bistro Exterior ... scenes using diffuse textures
  as voxel colours" (page 239; first filed as 240, C1): "Bistro Exterior (8K) 649MB" and
  "Bistro Exterior (16K) 2643MB", with compression ratios, e.g. at 8K / 16K: HashDAG (lossless)
  249.21% / 245.24%, Dado (lossless) 74.95% / 69.91%, their lossy method 18.44% / 17.31%. These
  are **attribute** (colour) sizes, not geometry; the paper gives no DAG size and no voxel count
  for the Bistro in the text read, and the text read does not define the grid that "8K" and
  "16K" name; so no bytes per surface voxel follow from it.
- **A guide to fast voxel ray tracing using sparse 64-trees** (dubiousconst282, 2024-10-03;
  report 01 §3.4 and reference 3 already cite it; fetched in review as the post's markdown source,
  `raw.githubusercontent.com/dubiousconst282/dubiousconst282.github.io/master/_posts/`
  `2024-10-03-voxel-ray-tracing.md`, SHA-256
  `f3e6623c02246138bc96bacde5adf804cb6151e9166a30f0d8dbb425acebd173`; the author's run did not
  list it): "Scene is Bistro voxelized at 8k-ish resolution with materials disabled. Tree has a
  total of 358.33M voxels and takes 224.1MB, contains 1042.85k inner nodes, and 18545.01k leaf
  nodes, for ~0.62 bytes per voxel. In comparison, the same ESVO tree takes 368.0MB and ~1.02
  bytes per voxel." A geometry-only size of a Bistro voxelisation, but the post does not say
  which Bistro (exterior, interior or both), the extent its "8k-ish" spans, or whether its voxels
  are surface or solid voxels; B8P's T here includes materials. **Not compared** (RV3).
- **Checked, no Bistro or bathroom** (found by the independent check of the fix stage through
  `diglib.eg.org`'s REST API, `/server/api/discover/search/objects?query=...`, whose search page
  answered HTTP 403; re-fetched at integration, C2, with the same SHA-256 of each paper's
  extracted-text bitstream, `/server/api/core/bitstreams/<uuid>/content`):
  - **NAADF** (Ulschmid et al., "NAADF: Globally Illuminated Voxel Worlds Accelerated with Nested
    Axis-Aligned Distance Fields", CGF 45(2), Eurographics 2026, DOI 10.1111/cgf.70413; text
    SHA-256 `04a62994dc9fc904bf11c87c7a60ba72a2ddf177b7b29d7f31956611c6ae5594`): its scenes are
    San Miguel, Oasis and OasisX240; no "bistro" in any of the item's five text bitstreams.
  - **Interactively Modifying Compressed Sparse Voxel Representations** (Careil, Billeter,
    Eisemann; CGF 39(2), 2020, DOI 10.1111/cgf.13916, the HashDAG paper; text SHA-256
    `ea7f08b31637695fa5fd1038448a330fb511ee9f25a2cf02305c42c5316e0a1d`): Epic Citadel and San
    Miguel; no "bistro" (nor in its supplementary text).
  - **Editing Compact Voxel Representations on the GPU** (Molenaar, Eisemann; Pacific Graphics
    2024, DOI 10.2312/pg.20241310; text SHA-256
    `8850b5c9648d5ffcb253e4c3942c71eddb3a50d4adfd888ffd7357e6ece62768`): San Miguel and Citadel;
    no "bistro" (nor in its supplementary text).
- **Not fetched:** the ACM digital library (HTTP 403 earlier in the author's run), the TU Delft
  and Chalmers repositories (not in the session's allowed hosts). Transform-Aware Sparse Voxel
  DAGs (Molenaar, Eisemann, 2025): not among the first five results of `diglib.eg.org`'s search
  for its title, `repository.tudelft.nl` was refused by the session's proxy (HTTP 403 at
  CONNECT, at integration), and the independent check found no arXiv copy. A search snippet that
  quotes Bistro sizes was not used: its source was not fetched.
- **Like with like:** none of the fetched numbers is for this region of the Bistro or for the
  bathroom, this resolution (2.5 cm over a 51.2 m region or an 11 m room; the Bistro's metre
  inferred, RV1), a voxel rule comparable to the conservative one here, or bytes per surface
  voxel. **No comparison is made**; c-skep M2's items 1–2 stay open (ADR 0030 L64).

## Biases of these numbers (L55: lower bounds)

- **Geometry only:** one fixture material per pbrt named material; textures (colour variation
  within a material) are not voxelised, so palettes are smaller than a coloured scene's.
- **One interior material per scene:** every cavity is filled with it.
- **Alpha-textured triangles voxelised whole** (Bistro: 300,828 triangles, 0.106 of the scene;
  how many lie in the region is not measured): leaf and fabric cards become solid sheets.
- **The region's cut buildings are hollow:** solids cut by the region's sides open to the
  outside, so they are not filled (more surface, fewer interior voxels than the same buildings
  whole; not measured).
- **Planes on voxel faces** become 2 voxels thick (B-0011 measured this on its scenes, Table 8);
  not measured on these scenes.
- **Glass, water and emissive shapes are solid voxels.**
- **The Bistro's unit** (RV1) is inferred, 0.625 m per scene unit. Were the file's declared metre
  right, these voxels would be 4 cm relative to the objects. Table 9 gives the first filing's
  numbers at 1 m per scene unit for comparison (a different region in scene units, so not a pure
  resolution effect).

## Not measured

- Any timing as a result (load above 1.5); GPU anything (no GPU in M1).
- The face-plane doubling on these scenes (B-0011's ½-voxel offset run); how many interior
  voxels the region's cut buildings lose; how many alpha-textured triangles the region keeps.
- B-ID-1, gate 2 and B-AADF-1 on these scenes (`--only rep,fmt`).
- The whole Bistro (refused by the 4 GiB budget) and the Bistro interior (not in this repository's
  pbrt copy).
- The bathroom licence beyond `README.md` (Blend Swap's page not fetched).
- Published sizes for these scenes (the one fetched in review, CGF 42(2) Table 1, is a
  colour-array size of the whole Bistro Exterior: not comparable).
- The Bistro's unit beyond the inference ("Units and scale": ORCA's FBX not fetched; where the
  factor 1.6 entered is not known); the same Bistro region at both units (the two filings'
  regions differ in scene units).
- Not repeated by the independent check of the fix stage (its section below): the fix stage's
  whole-domain BFS (its totals were checked for consistency only), mutation runs, fetch
  fail-closed runs, oracle self-test and stage C (its counters were re-derived from the committed
  raw JSON, not re-measured).

## What this decides and what it does not

- **Decides:** on an interior and on a street region of a standard scene, at 2.5 cm, B8P's T per
  surface voxel lies inside L52's band around Table A's buildings scene (1.048× and 1.280×; the
  Bistro's first filing, at 1 m per scene unit, 1.186×), and R per surface voxel is under ME-3's
  3.0 B. These add two data points to B-0011's three; under L55 they are lower bounds.
- **Does not decide:** any VRAM budget (L55; ADR 0027 is in preparation), the per-column rule on
  W-LIT scenes (L54, finding F3), whether the bathroom's stated licence suffices (F1), the
  Bistro's unit beyond the inference (RV1), or the comparison with published numbers (none
  fetched). The lead has since ruled on F1, F3, RV1 and F2 (ADR 0030 L61–L64; "Read first").

## Findings for the lead

As filed; ADR 0030 rules on F1 (L61), F3 (L62), RV1 (L63) and F2 (L64).

- **F1 (L53, licence):** the interior is filed with the licence its repository states ("CC
  Zero" text, Public Domain Mark 1.0 link, no licence file, Blend Swap not fetched). Does this
  close the interior part of gate 3, or is a check of the original Blend Swap page needed?
- **F2 (c-skep M2):** no comparable published number for these scenes was fetched; the
  comparison stays open. `diglib.eg.org` served CGF 42(2) in review (colour arrays only,
  "Literature"); `dl.acm.org`, `repository.tudelft.nl` and `research.chalmers.se` failed or are
  not allowed in this session.
- **F3 (L54):** the Bistro region is 69.0% occupied columns over a paved street (91.4% in the
  first filing); R per occupied column is 18.01 B (above ME-3's 16 B; first filing 16.20 B), per
  extent column 12.44 B (14.82 B). L54 makes both context. Should a W-LIT region with ground
  count as filled?
- **F4 (pbrt `Include` paths):** pbrt-v4 resolves `Include` against the search directory (the top
  file's); the task text said "relative to the including file". The reader refuses an `Include`
  inside a file of another directory, so both readings give the same result on every accepted
  scene (both pinned scenes include only from their top directory).
- **F5 (harness change):** `table_a_1_5x_two_sided` is added beside `table_a_1_5x`, and
  `me3_bytes_per_column` is `context` on W-LIT worlds (L52's follow-up, L54). B-0009's and
  B-0011's filed records are unchanged; `stage-c-tables.py` prints the same tables for them
  (checked byte for byte on sections `rep`, `env`, `fmt`, `id`, `rep-materials`, `window`, `lit`).
- **F6:** the records name scratch paths (as B-0011, its F6).

Findings of the independent review (next section):

- **RV1 (the Bistro's unit; medium; fixed in the fix stage):** "Both scenes are in metres" does
  not hold for the Bistro as shown: its `Transform` matrices scale by 0.016, not 0.01, and its
  furniture is too large for metres ("Units and scale"). Fix: the Bistro is read at 0.625 m per
  scene unit (centimetre meshes under 0.016-scale transforms; inferred, not proven), voxelised at
  25 voxels per scene unit (2.5 cm relative to its objects) and re-measured from commit
  `54e535b` (Tables 1–8; "Fix stage"); test `the_scenes_are_read_in_metres`, goldens updated.
  The first filing (1 m per scene unit) is kept as context (Table 9). Both pass L52's band
  (1.280× and 1.186×); the lead may still rule the declared metre instead.
- **RV2 (pins; low):** the record said the pins cover every `.pbrt` and `.ply` file of the two
  folders; they cover the files the reader opens (corrected above). The pins file itself said so.
- **RV3 (literature; low):** two published Bistro numbers exist that the author's run did not
  report: CGF 42(2) Table 1 (colour arrays; `diglib.eg.org` answered in review) and the 64-tree
  post that report 01 already cites (geometry, 0.62 B per voxel, materials disabled). Neither is
  like with like ("Literature"); c-skep M2 stays open.
- **RV4 (test gap; low, fixed):** no test told pbrt's `Transform` transpose apart from a
  misreading of its linear part (every test matrix had a diagonal linear part), and none
  covered state carried across `Include`. Added `transform_transposes_and_state_crosses_includes`
  with answers derived by hand from pbrt-v4's source; three mutations (linear part read
  row-major, `Scale` pre-multiplied, graphics state restored after an `Include`) each fail it.
- **RV5 (nit, fixed):** the region `rule` string in W-LIT-BISTRO's `world.json` held a run of 22
  spaces (a source-line continuation); `worlds.rs` now builds it with `concat!`. The first
  filing's `world.json` is left as run; the fix stage's has the string without the run.
- **RV6 (licence text; nit; fixed in the fix stage):** CC BY 4.0's conditions were summarised
  incompletely (corrected above), and the `licence` field gave no licence URI. Nothing of the
  scene is shared, so no condition applied yet; since the records were re-run anyway (RV1), the
  fix stage applied the review's proposal: `PbrtLitScene::Bistro.licence()` now gives
  `https://creativecommons.org/licenses/by/4.0/` (the URL the repository's `README.md` links),
  the licence text's place and its Section 5 (disclaimer of warranties), and states that no
  copyright notice is supplied; the fix stage's `world.json` carries it. Test
  `the_bistro_licence_and_attribution_carry_cc_by_4_0_s_notices`.

## Independent review (AGENTS.md rule 8)

A second agent reviewed commit `dc26614` (this record as first filed, the Bistro at 1 m per scene
unit; its numbers and the `review/` paths below are of that filing, now under
`first-filing-40-per-unit/`) on 2026-12-16, 16:21–16:50 UTC, on the same container (cpu_id 6 / 207 /
2, 4 logical CPUs; 1-minute load 0.12–2.40: context only). Its scripts and outputs are in
`independent-review/` (`bin/*.py`, Python 3 standard library; `rays.py` also needs numpy). Triangle
dumps and voxel boxes derived from the assets are not committed. `$C` is the clone at `30cf4a0`,
`$D` its parent directory, `$L` the big-fixture lock.

- **Pins:** every one of the 1,731 pinned files recomputed against the clone, size and SHA-256:
  0 mismatches (`pins-recomputed.json`). Fail closed, on a scratch source of 4 files: a file with
  one byte appended was not kept, a source symbolic link was refused, a mismatched file already
  in the destination was left untouched; both runs exited 1 (`fail-closed-run*.log`).
- **PLY headers** (`plyhdr.py $C`): all 1,735 PLY files of the two folders have one of 3 headers
  (850 Bistro: x y z nx ny nz u v; 92 and 793 bathroom: without and with u v), binary little
  endian 1.0, `list uint8 int vertex_indices`; 3,330,423 faces, all triangles; 0 trailing bytes;
  0 faces with a repeated index (`plyhdr.out`). The reader accepts all three.
- **pbrt semantics** checked against pbrt-v4's source (`scene.cpp`, `parser.cpp`,
  `loopsubdiv.cpp`, fetched from GitHub): `Transform` sets `Transpose(SquareMatrix<4>(tr))`;
  `Rotate`, `Scale` post-multiply; `WorldBegin` resets the CTM; `Include` pushes a tokenizer only
  and resolves against the search directory (F4 is right); `loopsubdiv` levels default to 3. RV4
  adds the missing test.
- **A second reader** (`myreader.py`, written from pbrt-v4's C++ source, not from this record's
  code or oracle): the voxel-space triangle lists hash the same as the Rust reader's: bathroom
  whole `35ae32a3…5975e` (601,642 triangles; 4.5 s), Bistro whole `a928bf48…72d4209` (2,832,120)
  and region `2b344621…117e9c` (1,205,572 kept; anchor [2033, 3780], lo [1009, 293, 2756],
  domain 2,050 × 1,756 × 2,050) (`my-*.json`; Bistro under `$L`, wall 50.0 s, peak RSS
  2,090,364 KiB). This checks the PLY reader, `Transform` and `Include` handling, material order,
  Loop subdivision and the region rule bit for bit.
- **Voxel rule on new boxes:** 15 boxes of 16³ (14 distinct: both `loopsubdiv` picks fall in one
  box) that overlap none of the author's 21 (`*.boxes`; rule in `exactbox.py`: 5 at random
  triangles per scene, plus the bathroom's two `loopsubdiv` shapes and its first area light, and
  the Bistro's x = 0 and z = 0 region sides), dumped by
  `w_lit_pbrt_review <scene> --assets $D --boxes FILE --out DIR` (Bistro under `$L`: 70.5 s,
  2,709,836 KiB) and compared with an exact integer separating-axis test that applies the
  fixture's pad-1 clip: shell voxels agree on every voxel of every box (bathroom 4,510 counting
  the repeated box twice, Bistro 9,612; 0 mismatches; 238 voxels within 2^-30 voxel of a tie,
  0 of them differing) (`exact-*.json`). A first run without the
  clip differed only on the pad layer, which the fixture leaves empty by design. In the solid
  boxes no interior voxel touches an empty one and every interior voxel has the scene's interior
  material, 101 or 143 (`solidlocal-*.json`).
- **Numbers:** Tables 1–6 re-derived from the raw JSON by `stage-c-tables.py` and by hand
  (ratios, shares, vote sums, material ids): no difference. Table A's buildings row (report 01
  §4.2: 1.11 B per surface voxel) and L52's band (ADR 0028 at `8eeb0e0`) are applied as stated.
- **Units:** RV1. Commands: `python3 -I bin/xfscale.py $C/bistro`, `python3 -I
  bin/xffurniture.py $C/bistro`, `SEL=chair,table,vespa,bollard,door,lantern,bench python3 -I
  bin/sizes.py $C bistro/bistro_cafe.pbrt`, and `rays.py` on the reader's triangle dumps
  (`DUMP=FILE python3 -I bin/myreader.py $C <top> [region 32]`) with each dump's shift and the
  camera eye. **Literature:** the Aokana and Hybrid
  Voxel Formats numbers were found where cited (PDF SHA-256 `ba4bef5f…f04631` and
  `cb21c7ce…8d99`); RV3 adds two sources.
- **Goldens and gates on the review's code** (commit `3a19446`, clean tree; the commits after it
  change only this record, its raw data and a string's source layout; 17:00–17:20 UTC, 1-minute
  load 1.94–3.82: context; the workspace gates were run again on the last review commit):
  `VX_W_LIT_DIR=$D cargo test --release -p vx-fixtures --test w_lit_pbrt -- --ignored
  --test-threads 1` under `$L`: 2 passed (W-LIT-BISTRO VmHWM
  2,639,769,600 B; `goldens-pbrt.log`); the glTF W-LIT goldens (`--test w_lit`, same voxeliser):
  4 passed (`goldens-gltf.log`); `cargo test --workspace`: 1,026 passed, 0 failed, 29 ignored;
  fmt, clippy `-D warnings` and the `x86_64-pc-windows-gnu` check pass.
- **Not reviewed:** Tables 7 and 8 against a re-run of the author's checks; the solidification
  beyond the boxes (the author's BFS covers whole domains); Blend Swap's page.

## Fix stage (RV1, RV6)

The review of the first filing found the Bistro's unit not established (RV1) and the CC BY
licence field without its URI (RV6). The fix stage (commit `54e535b`, "vx-fixtures: read the
Bistro at 0.625 m per scene unit (RV1); CC BY URI (RV6)"):

- **Unit.** `PbrtLitScene::metres_per_unit` (bathroom 1, Bistro 0.625) and `scale_to_metres`,
  which `read_scene` and `read_scene_pinned` apply to every position and the camera eye after
  reading; the voxeliser, the region rule and the solidification are unchanged. The oracle
  (`w-lit-pbrt-oracle.py`) converts on its own (`to_metres`). Test
  `the_scenes_are_read_in_metres` (hand-made files under both top-file names; fails without the
  conversion, with the Bistro at 1 m, with positions or the eye unscaled: `mutations-rv.json`).
  The goldens (`tests/w_lit_pbrt.rs`) hold the new Bistro values; the bathroom's are unchanged.
  The stage C records carry `metres_per_scene_unit` (Table 1).
- **Licence.** RV6's proposal (above).
- **Order.** The decision (`decisions-unit-correction.txt`, items 1–4) was written at 17:29:38,
  before any voxelisation at 0.625 m. A dry run of the Bistro from the uncommitted tree
  (17:32–17:34) gave the goldens' values and is not filed. Stage C, the independent checks, the
  oracle self-test and the goldens then ran from `54e535b` (Date; Table 7; Table 8).
- **Gates** on commit `5ea0a71` (clean tree; the commit after it adds only this bullet),
  18:10:13–18:17:13 UTC (1-minute load 1.20 at the start, 5.93 at the end: context): `cargo fmt
  --all -- --check`, `cargo clippy --workspace --all-targets -- -D warnings` and `cargo check
  --workspace --all-targets --target x86_64-pc-windows-gnu` pass; `cargo test --workspace`:
  1,028 passed, 0 failed, 29 ignored (`CARGO_BUILD_JOBS=2`).
- **Kept as context:** the first filing's records, logs and checks, moved unchanged to
  `first-filing-40-per-unit/` (its `README.txt`); `fetch/`, `mutations.json`,
  `mutations-rerun.json`, `decisions-before-voxelisation.txt` and `independent-review/` stay at
  the top: the fix stage changes no rule they test.

### Table 9: the Bistro region, first filing and fix stage

The two regions differ: the rule keeps 32 chunks (51.2 m) per side in both runs, which is 51.2
scene units in the first filing and 81.92 in the fix stage, so the fix stage's region holds more
of the street at coarser voxels relative to its triangles. Resolution and content are not
separated (not measured).

| quantity | first filing (`bd161eb`) | fix stage (`54e535b`) |
|---|---|---|
| metres per scene unit | 1 (the file's declared metre) | 0.625 (inferred) |
| voxels per scene unit; voxel edge under the inferred unit | 40; 1.5625 cm | 25; 2.5 cm |
| camera eye (m) | -11.7, 2.5, 6.5 | -7.3125, 1.5625, 4.0625 |
| region: tried (static build bytes) | 128: 36,467,331,262; 64: 8,068,593,784; 32: 2,133,283,288 | 128: 23,015,000,758; 64: 5,988,275,270; 32: 1,423,719,646 |
| region side (scene units) | 51.2 | 81.92 |
| kept / whole triangles | 1,205,572 / 2,832,120 | 1,782,243 / 2,832,120 |
| domain (voxels); extent (chunks) | 2,050 × 1,756 × 2,050; 32 × 28 × 32 | 2,050 × 1,099 × 2,050; 32 × 18 × 32 |
| shell / interior voxels | 49,064,329 / 68,049,426 | 40,958,987 / 112,840,265 |
| interior material (votes) | 143 `MASTER_Concrete_Smooth` (1,587,319 of 7,082,008) | 139 `MASTER_Concrete` (2,103,761 of 8,370,818) |
| surface voxels | 41,337,036 | 32,319,782 |
| non-empty bricks (hidden share) | 724,775 (0.139) | 677,614 (0.263) |
| surface voxels per non-empty brick | 57.03 | 47.70 |
| T: bytes; B / surface voxel; ratio to buildings (1.11 B) | 54,396,832; 1.316; 1.186 | 45,935,680; 1.421; 1.280 |
| R: bytes; B / surface voxel | 62,151,056; 1.504 | 52,168,272; 1.614 |
| R B / column: extent / occupied | 14.82 / 16.20 | 12.44 / 18.01 |
| occupied / extent columns | 3,835,614 / 4,194,304 (0.914) | 2,895,869 / 4,194,304 (0.690) |
| content hash | `f726fa2d30e2abe1` | `3644c6a336c0413b` |
| stage C peak RSS (VmHWM, B) | 2,638,835,712 | 1,937,285,120 |

Both runs pass L52's band (1.186× and 1.280×) and ME-3 per surface voxel; neither reading of
the unit changes a verdict. Sources: `stage-c-tables.py` sections `lit-pbrt` and `rep` on
`first-filing-40-per-unit/` and on this directory.

## Independent check of the fix stage

A third agent checked commit `001587d` (the fix stage as filed) on 2026-12-16, 18:19–19:05 UTC,
on the same container (cpu_id 6 / 207 / 2, 4 logical CPUs, 16,868,511,744 B RAM; 1-minute load
1.9–5.7: times are context only). It changed and committed nothing; its scripts and outputs are
scratch files, not committed. Its results:

- **Pins:** the 1,731 pinned files (338,262,222 B) match their pins in the clone and in the
  assets directory: 0 mismatches in each.
- **Three readers:** the voxel-space triangle hashes are equal in Rust (`w_lit_pbrt_review`,
  rebuilt), in the committed oracle and in the first review's reader (`myreader.py`, with only
  the conversion to metres added): bathroom `35ae32a3…975e` (601,642 triangles), Bistro whole
  `064a7559…8900` (2,832,120) and region `01db047b…a33a` (1,782,243 kept; anchor [1271, 2363],
  shift [−1318, −9, −863], domain 2,050 × 1,099 × 2,050).
- **Unit evidence:** `unitsurvey.py` reproduces `unitsurvey.json` byte for byte (1,545 of 1,591
  shapes at 0.016000); `localext.py` gives `localext.txt`'s numbers (84.34, 102.59, 128.74);
  the header of `bistro_cafe.pbrt` carries `UnitScaleFactor 100` and `OriginalUnitScaleFactor 1`.
- **Sub-boxes,** chosen by a rule written down before any run (each scene's first and last box of
  this record, three new boxes from a seeded RNG, and for the Bistro one box under the camera
  eye), each checked with the committed oracle's rational clipping and with the first review's
  integer separating-axis test: bathroom 5 boxes, 7,550 shell voxels, 99,004 exact tests; Bistro
  6 boxes, 10,402 shell voxels, 92,645 exact tests; 0 mismatches with both checkers, 0
  differences in the tie zone, no solid or closure violation.
- **Goldens** with the assets, under the big-fixture lock: pbrt 2 passed (`bc227f53ba733f4e`,
  `3644c6a336c0413b`; Bistro VmHWM 1,938,333,696 B); glTF 4 passed, with B-0011's hashes.
- **Numbers:** `stage-c-tables.py` regenerates every row of Tables 3, 4, 6 (first part) and 8
  verbatim; the other tables and the prose numbers (Table 9, peak RSS, loads, hashes, votes,
  BFS totals, mutation counts) match by hand. The table tool's changes leave B-0009's and
  B-0011's tables byte-identical.
- **Licence and literature:** the RV6 string is in `lit_pbrt.rs`, `world.json` and the README,
  and the summary of CC BY 4.0 §3(a)(1) matches the licence text; the four sources of
  "Literature" were re-fetched with the SHA-256 values given there, and the quotes and numbers
  match.
- **Gates** on `001587d`: `cargo fmt --all -- --check`, `cargo clippy --workspace --all-targets
  -- -D warnings`, the `x86_64-pc-windows-gnu` check, `cargo test --workspace` (1,028 passed,
  0 failed, 29 ignored) and `git diff --check` pass.
- **Findings:** RV1 and RV6 are resolved. Seven new findings, low and nit, none changing a number
  or a verdict: C1–C7, fixed at integration (next section). Not repeated: "Not measured".

## Integration fixes (C1–C7)

Applied when this record was merged into the integration branch (2026-12-16, 19:13–19:25 UTC,
same container, cpu_id 6 / 207 / 2; the commit that adds this section). No number of Tables 1–9
and no verdict changes. `A` is `$VX_W_LIT_DIR/pbrt-v4-scenes`, `R` this record's results
directory. The pinned files were checked again, in the clone and in the assets copy, by

```text
python3 -I - tools/m1/w-lit-pbrt.pins A <<'EOF'
import hashlib, os, sys
pins = [w for w in map(str.split, open(sys.argv[1])) if w[:1] == ["file"]]
bad = [w[1] for w in pins if hashlib.sha256(open(os.path.join(sys.argv[2], w[1]), "rb").read())
       .hexdigest() != w[3] or os.path.getsize(os.path.join(sys.argv[2], w[1])) != int(w[2])]
print(len(pins), sum(int(w[2]) for w in pins), len(bad))
EOF
```

which prints `1731 338262222 0` for each (files, bytes, mismatches).

- **C1 (low):** CGF 42(2)'s sentence on the Bistro's voxelisation is on the page headed 239
  (first filed as 240), and Aokana's Table 1 also has Greenfield 8K rows; both are corrected in
  "Literature". With the PDFs of "Literature" (SHA-256 `d6329f15…0f543` and `ba4bef5f…f04631`):
  `pdftotext -layout -f 5 -l 5 cgf42.pdf - | head -1` ends in "239", and `pdftotext -f 5 -l 5
  cgf42.pdf - | grep -n "voxelized versions"` prints the sentence; `pdftotext -layout -f 13 -l
  13 aokana.pdf - | grep Greenfield` prints "Greenfield Ours 8K 58.85 779.54 838.38 140.8 17%"
  and "Greenfield SVDAG 8K 46.14 / 46.14 46.14 100%" (runs of spaces shown as one).
- **C2 (low):** NAADF and two DAG editing papers were reachable and hold no Bistro or bathroom
  number; added to "Literature". Commands (`D=https://diglib.eg.org/server/api`):

  ```text
  curl -sS "$D/discover/search/objects?query=NAADF"           # the item's uuid (below)
  curl -sS "$D/core/items/<item>/bundles"                     # the bundle named TEXT
  curl -sS "$D/core/bundles/<TEXT bundle>/bitstreams"         # its text bitstreams
  curl -sS -o t.txt "$D/core/bitstreams/<bitstream>/content"; sha256sum t.txt; grep -ci bistro t.txt
  ```

  Items and main-text bitstreams: NAADF `967893f8-7626-4242-b6d3-32b6b313e91e`,
  `7a7ab19e-5d5d-451f-8955-9aa54e1cbe4b`; Careil et al. `d34c8b98-8291-4b7b-84cc-2bad7e162587`,
  `90bf8b42-f9ff-4709-95fc-cf3a1dc7c13e`; PG 2024 `ffd7acf6-01f7-4e53-87f8-4cded382c944`,
  `d02520b0-c0c5-4d02-8e0f-6eedbe9d1a73`. Output: the SHA-256 values in "Literature" (equal to
  the independent check's) and a `bistro` count of 0 in every text bitstream of the three items
  (5, 2 and 2 files).
- **C3 (nit):** report 01's buildings scene is described in §4.1 ("Method", its Scenes list), not
  §4.2 (Table A): `grep -n "^### 4" docs/research/01-voxel-representation.md` gives `312:### 4.1
  Method` and `358:### 4.2 Table A: ...`, and the Scenes list ("16 houses with 20 cm walls")
  lies between them. Corrected under "Measurement".
- **C4 (nit):** the bathtub's "1.65 m" had no recorded command. Measured with the committed
  oracle's reader (from the repository root):

  ```text
  python3 -I - "$VX_W_LIT_DIR/pbrt-v4-scenes" <<'EOF'
  import importlib.util, sys
  spec = importlib.util.spec_from_file_location("o", "tools/m1/w-lit-pbrt-oracle.py")
  o = importlib.util.module_from_spec(spec); spec.loader.exec_module(o)
  top, _, _, mpu = o.SCENES["W-LIT-BATH"]
  sc = o.Scene(o.Files(sys.argv[1]), top); o.to_metres(sc, mpu); P = (sc.px, sc.py, sc.pz)
  for names in [("bathtube", "bathtube.001", "bathtube.002"), ("floor",), ("wall_grey",)]:
      v = [i for t, m in enumerate(sc.tri_mat_name) if m in names for i in sc.tri[3 * t:3 * t + 3]]
      lo, hi = ([f(P[k][i] for i in v) for k in range(3)] for f in (min, max))
      print(names[0], [round(x, 4) for x in lo], [round(x, 4) for x in hi],
            [round(b - a, 4) for a, b in zip(lo, hi)])
  EOF
  ```

  Output: `bathtube [-2.4153, 0.127, -0.9521] [-0.7812, 0.5997, -0.187] [1.634, 0.4727,
  0.7651]`, `floor [-2.5, -0.0106, -2.5] [2.5, -0.0006, -0.0496] [5.0, 0.01, 2.4504]`,
  `wall_grey [-2.5, 0.0, -2.5] [2.4994, 2.7918, -0.1865] [4.9994, 2.7918, 2.3135]`: the bathtub
  spans 1.634 m along x (the independent check measured 1.634 m with its own reader); the floor
  and wall numbers of "Units and scale" hold. `decisions-before-voxelisation.txt` keeps its
  words ("1.65 m" included).
- **C5 (nit):** `unit-correction/localext.txt` counts identical output lines of `localext.py`;
  the fix stage did not record that step. `unit-correction/bin/localext-count.py` (added at
  integration) does it: `python3 -I R/unit-correction/bin/localext.py A/bistro
  Vespa,Paris_Table_Terrace,Paris_Chair_01 | python3 -I R/unit-correction/bin/localext-count.py
  | cmp - R/unit-correction/localext.txt` exits 0 (34 lines of `localext.py` output), on the
  clone and on the assets copy. `unitsurvey.json`'s `local_dy_*` fields are the y extent of the
  meshes' local coordinates (`unitsurvey.py` line 96, `e[0][1]`), horizontal for these meshes;
  the record now says so ("Units and scale") and leaves the JSON as run.
- **C6 (nit):** 16 prose lines of two raw files were over 100 characters. Rewrapped to at most
  100 characters with every word kept: `decisions-before-voxelisation.txt` (as filed: git blob
  `e0742990383a51d8b79b4b232d10a4bb1793ee88` at `001587d`; its time stamp and words are
  unchanged) and `first-filing-40-per-unit/review/oracle-selftest.txt` (blob
  `2335bd35606cb0c8f8201d7668ea3d7696bff4ee`). Check: for each file, Python's `str.split()` of
  `git show 001587d:<path>` equals that of the rewrapped file (True for both; longest lines 117
  and 143 before, 100 and 92 after).
- **C7 (nit):** `stage-c.log` shows the Bistro's wait for the big-fixture lock (line 14) but no
  times; the note under Table 8 now names the records whose times bound it.
- **Also (JSON check):** `independent-review/units-rays.json` held two JSON objects, one per
  line (the outputs of two `rays.py` runs: the Bistro, then the bathroom), so it did not load as
  one JSON document. It is renamed `units-rays.jsonl`, bytes unchanged (git blob
  `f357fff68f5f33fb2fb63537bee856b299535c1c`); the record cites its lines.

## Filing

Fix stage: the stage C records were written under `$W/run0013b/stage-c` and copied here
unchanged apart from the four ADR 0004 §9 provenance fields, filled by `stage-c-fill.py` (one
call per scene; each record differs from the run's in exactly those four lines, `summary.json`
and `verdicts.tsv` not at all). The review
outputs (`review/`) are the files `review0013b.sh` wrote (its log: `review/driver-log.txt`;
"status 5" there counts the five untracked result paths of this directory, no code). The
first filing's records and checks are in `first-filing-40-per-unit/`; its filing note follows.

First filing (its files and the paths below are now under `first-filing-40-per-unit/`): the stage C
records were written under `$W/run0013/stage-c` and copied here unchanged apart from the four ADR
0004 §9 provenance fields, which `tools/m1/stage-c-fill.py <scene dir> stage-c.log 0 "<note>"`
filled, one call per scene. The oracle outputs were re-run by the committed oracle (`oracle-*.json`,
exit 0). The `--bfs` review of both scenes was re-run at 16:00–16:08 on the working tree of the
filing commit (its non-test code equals `bd161eb` apart from comments) and both JSON files compared
equal to `review-*-bfs.json` (`cmp`); the Bistro re-run ran under the big-fixture lock (wall 436.8
s, VmHWM 4,157,448 KiB, load 1.13 before and 3.03 after: context, not results;
`review/rerun-*-bfs.rss.json`, written by the scratch `rss.py` wrapper around `w_lit_pbrt_review
<scene> --assets DIR --bfs`). The other review JSON files were not re-run.

## Raw data

`docs/benchmarks/results/0013-b-rep-lit-interior/` (fix stage at the top): `W-LIT-BATH/` and
`W-LIT-BISTRO/` (`world.json`, `surface_pass.json`, `b_rep_1.json`, `b_fmt_1.json`,
`summary.json`); `verdicts.tsv`; `stage-c.log`; `run-start-end.txt` (commit, `git status` count,
`date -u`, `uname`, CPU, `free -b`, load averages, rustc); `decisions-before-voxelisation.txt`;
`decisions-unit-correction.txt`; `unit-correction/` (`bin/unitsurvey.py`, `bin/localext.py`,
`bin/localext-count.py` (added at integration, C5), `unitsurvey.json`, `localext.txt`,
`assimp-sources.txt`); `fetch/` (`fetch-from.log`, `fetch-clone.log`,
`fail-closed-checks.log`); `goldens.log`; `mutations.json`, `mutations-rerun.json`,
`mutations-rv.json`; `review/` (`reader-*`, `boxes-*`, `*.boxes`, `review-*` with boxes and with
BFS, `oracle-*`, `*.rss.json` peak RSS and wall seconds as context, `oracle-selftest.txt`,
`driver-log.txt`); `first-filing-40-per-unit/` (the first filing's records, logs, goldens and
`review/`, with a `README.txt`); `independent-review/` (the review of the first filing;
`units-rays.jsonl` renamed at integration). The independent check of the fix stage committed no
files.
