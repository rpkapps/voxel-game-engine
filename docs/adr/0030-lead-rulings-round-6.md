# ADR 0030: Lead rulings, round 6: B-0013 (W-LIT interior and Bistro)

- **Status:** Accepted (lead rulings, 2026-12-16). The independent review of AGENTS.md rule 8
  checks the items listed under "Verification".
- **Date:** 2026-12-16
- **Decides:** how record B-0013 (B-REP-LIT on W-LIT-BATH, the Contemporary Bathroom, an
  interior, and on W-LIT-BISTRO, a region of the Amazon Lumberyard Bistro exterior, both from
  `mmp/pbrt-v4-scenes`) is read against the interior part of M1 exit gate 3 (ADR 0020's W-LIT
  follow-up; ADR 0028 L53), against ADR 0028 L54's filled-world rule, for the Bistro's unit, and
  against c-skep M2's comparison with published numbers: the findings F1, F2, F3 and RV1 that
  B-0013 left to the lead. Rulings continue the numbering after ADR 0029's L56–L60: L61–L64.
  Reserves no number (0027 stays reserved).

## Context

B-0013 (`docs/benchmarks/0013-b-rep-lit-interior.md`; code `bd161eb` and `54e535b`, filed in
`001587d`) adds two fixtures to `vx-fixtures`, read from `mmp/pbrt-v4-scenes` at commit
`30cf4a0346ae5a80a2d7a530a3ef7d0fa4f70572` (ADR 0028 L53 path (a), reachable since ADR 0028
revision 2) by std-only PLY, pbrt-v4-subset and Loop-subdivision readers:

- **W-LIT-BATH:** the whole Contemporary Bathroom, an interior viewed from inside.
- **W-LIT-BISTRO:** a square region of 32 × 32 chunks (51.2 m) of the Bistro exterior, centred on
  the `bistro_cafe.pbrt` camera, chosen by a rule written down before any voxelisation (the
  whole scene at 2.5 cm is over the 4 GiB build budget).

The assets are fetched and checked against pins (`tools/m1/fetch-w-lit-pbrt.sh`,
`tools/m1/w-lit-pbrt.pins`: 1,731 files, 338,262,222 bytes) and are never committed. A review of
the first filing found the Bistro's unit not established (RV1); the fix stage reads the Bistro at
0.625 m per scene unit and re-ran stage C, the goldens and the independent checks (`54e535b`),
keeping the first filing (1 m per scene unit) as context. An independent check of the fix stage
confirmed the fixes of RV1 and RV6 and found seven nits (C1–C7), which were fixed when B-0013 was
merged into the integration branch with this ADR (B-0013, "Integration fixes"; no number of its
Tables 1–9 and no verdict changed). The record left four findings to the lead:

- F1: the bathroom's licence is recorded as its repository states it. Does that close the
  interior part of gate 3?
- F2: no comparable published number was found; c-skep M2's comparison stays open.
- F3: is a W-LIT region with ground (W-LIT-BISTRO, 0.690 of its columns occupied) a filled world
  under L54?
- RV1: the Bistro at 0.625 m per scene unit (inferred) or at 1 m (the first filing).

F4 (pbrt's `Include` paths), F5 (the harness change) and F6 (the records name scratch paths) are
notes. Accepted ADRs are not rewritten, so this ADR records the rulings, and the Proposed ADR
0020 is revised in place (revision 8, a fact update). Tags follow the ADR README.

## Options considered

The ADR README forbids changing a pre-registered rule after its run; no option below changes a
rule or a threshold.

- F1: gate 3's interior part met by W-LIT-BATH with its licence as the repository states it, or
  not met until Blend Swap's original page is read. Met (L61): both readings of the stated
  licence allow our use, the page's host is not reachable here, and nothing of the asset is
  committed or redistributed.
- F3: count a region with ground as a filled world (its per-column values judged), or keep
  "filled" for fixtures whose every extent column is occupied. The latter (L62): a region's
  per-column values depend on where it is cut and on its empty columns.
- RV1: read the Bistro at 0.625 m per scene unit (its centimetre meshes under 0.016 transforms)
  or at 1 m (the metre its file metadata declares). 0.625 m (L63); both pass L52.
- F2: treat the published numbers found as the comparison, or keep the comparison open. Open
  (L64): none is like with like; L53's later ruling stays the route.

## Evidence

- **The bathroom's licence (F1)** [READ B-0013 "Scenes and licences"]: `README.md` of
  `mmp/pbrt-v4-scenes` at `30cf4a0` (pinned, SHA-256
  `570b84a7b0e13b7d69aaf8417c63f6fa48ed15ca58ea585f4c38974a34f33b08`), line 77: "A model of a
  contemporary bathroom, courtesy of Mareck via [Blend
  Swap](https://www.blendswap.com/blend/13303). [CC
  Zero](http://creativecommons.org/publicdomain/mark/1.0/) (Public Domain) license." The link text
  says CC Zero; the link is the Public Domain Mark 1.0. No licence file in the folder [MEAS ADR
  0030]: of the 899 paths under `contemporary-bathroom/` at that commit (`git ls-tree -r
  --name-only 30cf4a0 contemporary-bathroom/` on the clone's object store, run with
  `GIT_NO_LAZY_FETCH=1`), none has "licen", "copying" or "readme" in its name or ends in `.txt`
  or `.md`. The original page: `curl https://www.blendswap.com/blend/13303` was refused by the
  session's proxy (HTTP 403 at CONNECT, 2026-12-16 19:25 UTC).
- **Columns (F3)** [MEAS B-0013 Table 2]: W-LIT-BISTRO occupies 2,895,869 of its 4,194,304
  extent columns (0.690; 0.914 in the first filing, Table 9) over a paved street; R is 12.44 /
  12.41 / 18.01 B per extent / domain / occupied column and 1.614 B per surface voxel. W-LIT-BATH
  occupies 148,455 of 294,912 (0.503). The filled-world fixtures of L54 are generated with ground
  under every column: the W-TG family is a heightfield terrain, W-CITY buildings on flat ground
  with streets (`crates/vx-fixtures/README.md`).
- **The Bistro's unit (RV1)** [MEAS B-0013 "Units and scale"]: 1,545 of its 1,591 shapes (all 741
  `trianglemesh` and 804 of 850 `plymesh`) sit under a uniform `Transform` scale of 0.016000, 22
  under uniform scales from 0.014240 to 0.016811 and 24 under non-uniform ones
  (`unitsurvey.json`). Read as centimetres, a terrace table mesh is 84.34 units tall, a chair
  102.59 and the Vespa 128.74 (`localext.txt`, reproduced at integration); at 0.625 m per scene
  unit they are 0.84 m, 1.03 m and 1.29 m tall, and the cafe camera's eye is 1.38 m above the
  cobblestones. The file's FBX metadata (`UnitScaleFactor 100`, `OriginalUnitScaleFactor 1`)
  declares the metre; where the factor 1.6 between 0.01 and 0.016 entered is not known, so the
  scale is inferred, not proven. Both readings pass L52 [MEAS B-0013 Table 9]: T per surface
  voxel 1.421 B (1.280× Table A's buildings scene) at 0.625 m and 1.316 B (1.186×) at 1 m.
- **Published numbers (F2)** [READ B-0013 "Literature"]: Aokana's Table 1 (San Miguel, Sponza,
  Greenfield) and Hybrid Voxel Formats have no Bistro; CGF 42(2) Table 1 gives Bistro Exterior
  colour-array sizes (649 MB at 8K, 2,643 MB at 16K: attributes, not geometry); the 64-tree post
  gives 0.62 B per voxel for an unspecified Bistro voxelisation with materials disabled; NAADF,
  the HashDAG editing paper (CGF 39(2)) and Editing Compact Voxel Representations on the GPU (PG
  2024) have no Bistro or bathroom. None is for this region or the bathroom, at this resolution,
  with a comparable voxel rule, or in bytes per surface voxel.
- **B-REP-LIT verdicts** [MEAS B-0013 Table 2]: W-LIT-BATH T 1.164 B per surface voxel (1.048×
  buildings), R 1.338 B; W-LIT-BISTRO T 1.421 B (1.280×), R 1.614 B. Both are inside L52's band,
  and ME-3 per surface voxel (≤ 3.0 B) passes on both; under L55 they are lower bounds.
- **Independent checks** [MEAS B-0013 Table 7, "Independent review", "Independent check of the
  fix stage"]: the voxel-space triangle hashes are equal in Rust and in two independent Python
  readers; exact sub-box checks (rational clipping and integer separating axes) and the
  whole-domain BFS give 0 mismatches; the goldens pass.

## Decision

- **L61. The interior part of M1 gate 3 is met by W-LIT-BATH** (finding F1).
  - W-LIT-BATH (B-0013) is an openly licensed interior scene voxelised at 2.5 cm with its licence
    recorded, as ADR 0020's W-LIT follow-up asks; it meets the interior part of gate 3 that ADR
    0028 L53 kept open.
  - Its licence is recorded as the repository states it: `README.md` says "CC Zero (Public
    Domain)" and links the Public Domain Mark 1.0; there is no licence file; the original Blend
    Swap page was not fetched because its host is not reachable here.
  - Both readings place no restriction on our use, and the asset is fetched at run time and never
    committed or redistributed.
  - Follow-up: check the original page if its host becomes reachable, and before any
    redistribution (none is planned).

- **L62. W-LIT-BISTRO's region is not a filled-world fixture under L54** (finding F3).
  - Filled means every column of the extent is occupied, as on the W-TG family and W-CITY.
    W-LIT-BISTRO's region occupies 0.690 of its columns.
  - Its per-column values (R 12.44 / 12.41 / 18.01 B per extent / domain / occupied column) stay
    context; ME-3 per surface voxel is judged (R 1.614 B: pass).

- **L63. W-LIT-BISTRO is read at 0.625 m per scene unit** (finding RV1).
  - 0.625 m per scene unit is its declared scale (the value the fixture declares,
    `PbrtLitScene::metres_per_unit`), inferred from the uniform 0.016 transform on 1,545 of
    1,591 shapes and the centimetre reading of its meshes (B-0013 "Units and scale").
  - The first filing at 1 m per scene unit stays as context (B-0013 Table 9). Both pass L52
    (1.280× and 1.186× buildings).

- **L64. c-skep M2's comparison with published numbers stays open** (finding F2).
  - None comparable was found (B-0013 "Literature").
  - Per L53, the lead rules again on that part of gate 3 when every other M1 exit gate is met,
    with the evidence at that time.

**Notes, no ruling needed:** F4 and F6 stay as B-0013 states them. F5 does ADR 0028 L52's
follow-up: the harness has a two-sided verdict field, `table_a_1_5x_two_sided`, judged from
B-0013 on (`bd161eb`); B-0009's and B-0011's filed records keep the one-sided field and are read
two-sided under L52.

## Consequences

- M1 gate 3 stays open: B-REP-1 and B-FMT-1 are recorded (B-0009); B-REP-LIT is recorded and
  judged on three exterior scenes (B-0011) and on an interior and a Bistro region (B-0013); its
  interior part is met (L61); the comparison with published numbers stays open (L64); ADR 0027
  is in preparation (ADR 0026 L43, ADR 0028 L52).
- No verdict of B-0009, B-0011 or B-0013 changes, and no ME-3 threshold changes. B-0013's values
  are lower bounds (L55); its per-column values are context (L54, L62).
- No number in B-0013's Tables 1–9 changes. Its integration fixes (C1–C7: a page number, the
  literature list, a section reference, the bathtub's length with its command, the provenance of
  `localext.txt` and a field's meaning, two raw files rewrapped to 100 characters with every word
  kept, the lock-wait note) and a raw file renamed `.jsonl` (two JSON objects, bytes unchanged)
  are wording and provenance.
- Applied in place with this ADR (edits, not decisions of it): ADR 0020 revision 8 (the W-LIT
  follow-up's status; a fact update); B-0013 (pointers to these rulings; "Independent check of
  the fix stage"; "Integration fixes"); ACCEPTANCE's header, W-LIT row and ME-3 row;
  ARCHITECTURE's header, §3 (`vx-fixtures`), §8.3 (the world-geometry pool's evidence) and §10;
  STATUS.md; AGENTS.md §4; `tools/m1/README.md` (the Verdicts bullet, merged with B-0013's); the
  ADR README index; `tools/progress/milestones.json`.

**Follow-ups**

- L61: check Blend Swap's original page if its host becomes reachable, and before any
  redistribution (none is planned).
- L64 (L53): the lead rules again on the published comparison when every other M1 exit gate is
  met.

## Verification

The independent review checks:

1. Every number in "Evidence" and L61–L64 against its source: B-0013 Tables 2 and 9, its "Units
   and scale", "Scenes and licences" and "Literature" sections and its raw JSON
   (`docs/benchmarks/results/0013-b-rep-lit-interior/<scene>/b_rep_1.json`).
2. The bathroom's licence line in the pinned `README.md` and the absence of a licence file
   under `contemporary-bathroom/` at `30cf4a0`, with the commands under "Evidence".
3. That ADR 0020 revision 8 changes only the W-LIT follow-up's status and adds its revision line
   (and the revision number in its Date line).
4. That B-0013's integration fixes change no number of its Tables 1–9 and no verdict, and that
   the two rewrapped raw files keep every word (B-0013, "Integration fixes" C6).
5. That each in-place edit listed under "Consequences" says what this ADR says.

## Revision history

- **Revision 1 (2026-12-16).** First text.

## Supersedes / Related

Supersedes nothing. Rules on the open part of gate 3 that ADR 0028 L53 kept open (L61, L64) and
applies L54 to a W-LIT region (L62). Related: 0020 (revision 8), 0026 (L42, L43), 0027 (in
preparation), 0028 (L52–L55), 0029 (the numbering, L56–L60).
