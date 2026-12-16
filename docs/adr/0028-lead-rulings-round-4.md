# ADR 0028: Lead rulings, round 4: W-LIT and M1 gate 3

- **Status:** Accepted (lead rulings, 2026-12-16); revision 2 (a fact update, no ruling
  changed). The independent review of AGENTS.md rule 8 checks the items listed under
  "Verification".
- **Date:** 2026-12-16
- **Decides:** how record B-0011 (B-REP-LIT on the W-LIT scenes W-LIT-FORT, W-LIT-CLIFF and
  W-LIT-FACADE) is read against the 1.5× rule of SYN §3.2 (c-skep M2, ADR 0005, ADR 0026 L42),
  against M1 exit gate 3 (SYN §6) and against ACCEPTANCE ME-3: the findings F1 to F5 that the
  W-LIT workflow left to the lead. Rulings continue ADR 0026's numbering: L52–L55. Reserves no
  number (0025 and 0027 stay reserved).

## Context

The W-LIT workflow added the W-LIT fixture to `vx-fixtures`: three CC0 exterior scenes from Poly
Haven (a masonry kit, a scanned cliff and a facade kit), voxelised at 2.5 cm, geometry only; the
assets are fetched and checked by `tools/m1/fetch-w-lit.sh` and are not committed. It filed
B-0011 (B-REP-LIT, plus B-FMT-1's M1 form, with B-0009's stage C harness). An independent review
found a defect in the voxel rule, fixed it and re-ran the record (`584cfa3`, `4bedf19`); a
follow-up round fixed two more findings in code and measured the face-plane doubling (`b574a98`,
`fda7163`, B-0011 Table 8); an independent check re-ran the tests, the goldens and the review
checks and confirmed the fixes and the numbers. The work is merged in `ec489c1`. The workflow
left five findings to the lead:

- F1: the harness's `table_a_1_5x` verdict is one-sided, while c-skep M2's rule is two-sided.
- F2: none of the three scenes is an interior, so ADR 0020's W-LIT follow-up is not met.
- F3: ME-3's per-column check, on the columns of the extent, is not representative for kits and
  scans without ground.
- F4 and F5: the W-LIT numbers are biased towards fewer bytes per surface voxel.

F6 (the records name scratch paths) and F8 (Poly Haven's API `polycount` differs from the glTF
triangle counts) are notes. Accepted ADRs are not rewritten, so this ADR records the rulings, ADR
0005 and ADR 0026 get a pointer, and the Proposed ADR 0020 is revised in place (revision 7). Tags
follow the ADR README.

## Options considered

For each finding: (a) leave it to the records, which already report every reading; (b) rule on
the reading of the pre-registered text; (c) change a rule after its experiment has run; (d) wait
for evidence that a later run can give.

- (a) is rejected for F1 and F3: a gate needs one verdict per scene. (c) is rejected throughout:
  the ADR README forbids changing a pre-registered rule after its run, so L52 reads c-skep M2's
  wording as it was registered.
- F1: two-sided (c-skep M2's "differ by more than 1.5×") or one-sided (the harness's
  `table_a_1_5x`, which passes any ratio below 1.5). Two-sided is chosen (L52).
- F2: close gate 3's B-REP-LIT on exterior scenes now, or keep it open with named paths to an
  interior scene. It stays open (L53), with (d) for a later ruling.
- F3: judge ME-3 per column on the W-LIT scenes' extent, domain or occupied columns, or judge the
  per-column rule on filled worlds only. Filled worlds only (L54).
- F4 and F5: read the W-LIT bytes as estimates of world content, or as lower bounds for the same
  geometry. Lower bounds (L55).

## Evidence

- **The registered rule.** c-skep M2, "Settle" item 4 (`critiques/skeptic-benchmarks.md`):
  "Pre-registered rule: if bytes per surface voxel on these differ by more than 1.5× from 01
  Table A, every VRAM row is re-derived before the ADR." SYN §3.2 row 2 (B-REP-1 / B-REP-LIT):
  "Within 1.5× of 01 Table A, or re-derive the VRAM budgets". ADR 0005 Follow-ups: "if bytes are
  not within 1.5× of 01 Table A, re-derive the VRAM budgets". ADR 0026 L42 judges the rule on
  accounting T per surface voxel against the matching Table A scene.
- **The harness.** `crates/vx-raycast/examples/m1_stage_c/rep.rs` sets `table_a_1_5x` to pass
  iff `b_per_surf_t <= TABLE_A_FACTOR * refv`: one-sided, a pass at any ratio below 1.5.
- **B-0011** [MEAS B-0011 Table 2]: T per surface voxel is 1.347 B on W-LIT-FORT (1.214× Table
  A's buildings scene, 1.11 B), 1.230 B on W-LIT-CLIFF (0.418× terrain_grass, 2.94 B; 1 / 0.418
  = 2.39× below [DERIVED ADR 0028]; 1.108× buildings) and 1.066 B on W-LIT-FACADE (0.960×
  buildings). The harness passes all three; Table 2's "within 1.5x both ways" column gives
  true / false / true.
- **B-0009 under the two-sided reading** [MEAS ADR 0028, from B-0009's raw JSON]: the judged
  ratios (T per surface voxel, `verdicts.table_a_1_5x`) are 1.244 (W-TG), 1.195 (W-RUB-M1), 2.063
  (W-CITY) and 1.622 (W-TG-L); none is below 1 / 1.5 ≈ 0.667. Per surface voxel against all four
  Table A scenes (context) the smallest ratio is 0.779 (W-CITY against terrain_grass). Per column
  (context, ADR 0026 L42) the judged scenes give 1.110–1.250; the only ratio below 1 / 1.5 in the
  four files is W-CITY's T per column against terrain_grass, 0.576, which is neither the judged
  scene nor the judged unit. Command (from the repository root):

  ```text
  python3 -I - <<'EOF'
  import json
  d = "docs/benchmarks/results/0007-0009-m1-stage-c/"
  for w in ["W-TG", "W-RUB-M1", "W-CITY", "W-TG-L"]:
      r = json.load(open(d + w + "/b_rep_1.json"))
      v = r["verdicts"]["table_a_1_5x"]["detail"]
      s = min(t["t_b_per_surf_ratio"] for t in r["counters"]["table_a_context"])
      low = [(t["scene"], k, round(t[k], 4)) for t in r["counters"]["table_a_context"]
             for k in ("t_b_per_surf_ratio", "t_b_per_column_ratio") if t[k] < 1 / 1.5]
      print(w, v["scene"], round(v["ratio"], 4), round(s, 4), low)
  EOF
  ```

  Output: `W-TG terrain_grass 1.244 1.244 []`, `W-RUB-M1 terrain_grass 1.1946 1.1946 []`,
  `W-CITY buildings 2.0632 0.779 [('terrain_grass', 't_b_per_column_ratio', 0.5763)]`,
  `W-TG-L terrain_grass 1.6223 1.6223 []` (2026-12-16, at `ec489c1`).
- **ME-3 on W-LIT** [MEAS B-0011 Table 2]: R per surface voxel 1.548 / 1.425 / 1.223 B (fort /
  cliff / facade). R per column: 3.10 / 2.24 / 3.32 B per extent column (the harness's
  `me3_bytes_per_column`, "pass"), 3.16 / 2.38 / 4.01 B per domain column and 11.81 / 3.81 /
  48.05 B per occupied column. The scenes occupy 0.263 / 0.587 / 0.069 of their extent's columns
  (B-0011, "What this decides").
- **Biases** (B-0011, "Biases of these numbers"): geometry only (one fixture material per glTF
  material); one interior material per scene; the cliff is an open shell 1–2 voxels thick (30
  interior voxels [MEAS B-0011 Table 1]); planes on voxel faces become 2 voxels thick (0.2448 of
  the facade's triangle area and 0.0296 of the fort's [MEAS B-0011 Table 1]). At a ½-voxel
  placement offset, without that doubling, T per surface voxel is 17.6% higher on the facade
  (1.066 to 1.253 B) and 1.8% on the fort (1.347 to 1.371 B); the cliff, the control, changes by
  −0.02% [MEAS B-0011 Table 8].
- **Interior and published numbers.** ADR 0020's Follow-ups ask for "at least one openly licensed
  interior scene, voxelised at 2.5 cm, with its licence recorded". c-skep M2 items 1 and 2 ask
  for a standard scene and for "the B8P bytes and the 02-format bytes next to the published
  numbers". B-0011: none of the three scenes is an interior ("Read first"), and the published
  comparison is not measured ("Not measured").
- **Sponza.** `Models/Sponza/metadata.json` of `KhronosGroup/glTF-Sample-Assets` at commit
  `6927e3f720516e33929f0361d564a2c075f4b3d2` (the head of `main`, fetched 2026-12-16 for this
  ADR; SHA-256 `ecc4d0b34d7a3dfeca3712e531dd34e4b1b0915a21b05e52fec849d0ce6f8d12`) lists
  `"license": "LicenseRef-CRYENGINE-Agreement"` and `"text": "Cryengine Limited License
  Agreement"` [READ]. The licence text was not read. Other copies are described as CC BY 3.0
  (unverified).
- **Bistro.** Its licence and reachability are as L53 (a) states them, from the lead's search;
  this ADR did not check them, and the licence text in the download has not been read.

## Decision

- **L52. The 1.5× rule against 01 Table A is two-sided** (finding F1).
  - c-skep M2 pre-registered "differ by more than 1.5×" (`critiques/skeptic-benchmarks.md`, M2
    "Settle" item 4), and ADR 0026 L42's "within 1.5×" means both directions: a scene whose ratio
    r to its Table A scene (accounting T per surface voxel, L42) lies outside 1 / 1.5 ≤ r ≤ 1.5
    is outside the band.
  - B-0011's W-LIT-CLIFF (0.418× terrain_grass, 2.39× below) is outside the band; W-LIT-FORT
    (1.214×) and W-LIT-FACADE (0.960×) are inside [MEAS B-0011 Table 2].
  - The consequence, every VRAM row re-derived, is already under way: ADR 0027 (in preparation)
    takes B-0011 as an input next to B-0009.
  - B-0009's verdicts are the same under either reading (checked from its raw JSON, "Evidence"):
    its judged ratios are 1.195–2.063, none below 1 / 1.5, so W-TG (1.244×) and W-RUB-M1
    (1.195×) are inside and W-CITY (2.063×) and W-TG-L (1.622×) outside, above.
  - The harness field `table_a_1_5x` is one-sided. Follow-up: add a two-sided verdict field at
    the harness's next change. Until then records report both readings, and the two-sided one is
    the verdict (B-0011 does: Table 2, "Verdicts per criterion").

- **L53. Gate 3's B-REP-LIT is recorded and judged, but not met as specified** (finding F2).
  - B-REP-LIT is recorded on three exterior scenes (B-0011) and judged (L52, L54).
  - It is **not** met as specified: ADR 0020's W-LIT follow-up asks for at least one openly
    licensed interior scene, and c-skep M2 asks for a comparison with published numbers on
    standard scenes. Both stay open; exterior scenes alone do not close this part of gate 3.
  - Paths:
    - (a) Amazon Lumberyard Bistro (interior and exterior; CC BY 4.0 according to NVIDIA's ORCA
      page and the Academy Software Foundation's open-asset list, not yet checked against the
      licence text in the download itself). Its reachable copies need the owner's approval: the
      ORCA host is not in the session's network allowlist, and attaching the GitHub repository
      `mmp/pbrt-v4-scenes`, which carries a pbrt-format copy, was refused by the session's
      permission check.
      - *Revision 2 (2026-12-16):* after revision 1 the owner approved attaching
        `mmp/pbrt-v4-scenes` (read access), so path (a) is reachable. At commit
        `30cf4a0346ae5a80a2d7a530a3ef7d0fa4f70572` its `bistro/LICENSE.txt` is the Creative
        Commons Attribution 4.0 International text (SHA-256
        `9a9ef3c33320eebe6126b0c7dc327885806bde242283bbe6e4ae77641ad703e4`) [READ]. The same
        copy also holds an interior, Contemporary Bathroom: its `README.md` (SHA-256
        `570b84a7b0e13b7d69aaf8417c63f6fa48ed15ca58ea585f4c38974a34f33b08`) calls it "CC Zero
        (Public Domain)" and links the Public Domain Mark 1.0 [READ]. Neither scene has been
        measured; the interior work is in progress, and this part of gate 3 stays open until a
        record files it. No asset of either scene is committed.
    - (b) Sponza, if the owner rules on its licence (the KhronosGroup copy lists
      `LicenseRef-CRYENGINE-Agreement`; other copies are described as CC BY 3.0, unverified).
    - (c) Any other openly licensed interior found on reachable hosts.
  - If every other M1 exit gate is met first, the lead rules again on this part of gate 3, with
    the evidence at that time.

- **L54. ME-3's per-column rule is judged on filled-world fixtures** (finding F3).
  - ACCEPTANCE ME-3's per-column rule (≤ 16 B per 2.5 cm column, accounting R) is judged on the
    filled-world fixtures, B-0009's W-TG, W-RUB-M1, W-CITY and W-TG-L, where columns have ground.
  - For the W-LIT scenes (kits and scans without ground) ME-3 is judged per surface voxel only.
    Their per-column values (per extent, domain and occupied column) are reported as context,
    never as a pass. B-0011's harness verdict `me3_bytes_per_column` "pass" stays in the filed
    record and is context under this ruling.
  - This clarifies ADR 0026 L42's "Both of its rules must hold": both rules are judged on the
    filled-world fixtures; on the W-LIT scenes only the per-surface-voxel rule is judged.

- **L55. W-LIT bytes per surface voxel are lower bounds** (findings F4 and F5).
  - They are lower bounds for the same geometry: the materials come from geometry only, each
    scene has one interior material, the cliff is an open shell, and planes on voxel faces are
    doubled (the doubling is measured in B-0011 Table 8).
  - They may not be used alone to show that a budget is sufficient; budget sufficiency is judged
    on filled-world fixtures. They may show that a budget is exceeded.

**Notes, no ruling needed:** F6 (the records name scratch paths; filed as written) and F8 (the
Poly Haven API's `polycount` is not used) stay as B-0011 states them.

## Consequences

- M1 gate 3 stays open: B-REP-1 and B-FMT-1 are recorded (B-0009), B-REP-LIT is recorded and
  judged on exterior scenes (B-0011) but not met as specified (L53), and ADR 0027 is in
  preparation (ADR 0026 L43; with B-0011 as an input, L52). Gates 2 and 4 stay met (ADR 0026),
  and gate 5's freeze is unchanged by this ADR.
- No verdict of B-0009 changes (L52), and no ME-3 threshold changes. B-0011's W-LIT values of
  ME-3 per surface voxel (1.223–1.548 B, under 3.0 B) do not by themselves show ME-3's budget
  sufficient (L55); on the filled-world fixtures ME-3 fails on W-TG, W-RUB-M1 and W-TG-L (ADR
  0026 L42).
- No number in B-0011 changes. The independent check's wording findings are applied: C1 (the
  "Second review" section attributes the findings to the first review and the author, and names
  the follow-up round and the check), C2 (the follow-up round's finding F10 is renamed F12, since
  the author's F10 is another finding) and C3 (cross-references to "Second review" in
  `crates/vx-fixtures/README.md` and in a comment in `crates/vx-fixtures/src/voxelize.rs`).
- Applied in place with this ADR (edits, not decisions of it): ADR 0020 revision 7 (the W-LIT
  follow-up's status and the Records bullet); ACCEPTANCE's header, W-LIT row, ME-3 row and notes
  and §7 item 25; ARCHITECTURE's header, §3 (`vx-fixtures`), §8.3 (the world-geometry pool's
  evidence) and §10; STATUS.md; AGENTS.md §4; `tools/m1/README.md` (the Verdicts bullet); the
  ADR README (index, reserved numbers, correction rows for SYN §5.4's "B-REP-LIT reconciles the
  four estimates" and for c-skep M2's Sponza suggestion); `tools/progress/milestones.json`; one
  pointer in ADR 0005 and one in ADR 0026.

**Follow-ups**

- The stage C harness: a two-sided verdict field beside `table_a_1_5x`, at its next change
  (L52).
- ADR 0027 takes B-0011 as an input next to B-0009 (L52); L55 limits what the W-LIT bytes can
  show.
- Gate 3's open part (L53): an openly licensed interior scene and a comparison with published
  numbers on standard scenes. Path (a) needed the owner's approval of a host or of the repository
  attachment; the owner approved the attachment (revision 2), and the interior work from
  `mmp/pbrt-v4-scenes` is in progress. Path (b) needs the owner's ruling on Sponza's licence,
  path (c) a search of reachable hosts. If every other M1 exit gate is met first, the lead rules
  again.

## Verification

The independent review checks:

1. Every number in "Evidence" and L52–L55 against its source: B-0011 Tables 1, 2 and 8, its
   "Biases" and "What this decides" sections and its raw JSON
   (`docs/benchmarks/results/0011-b-rep-lit/<scene>/b_rep_1.json`, `second-review/`); B-0009
   Table 1 and its raw JSON.
2. L52's B-0009 check, by re-running the command under "Evidence", and that the harness's
   `table_a_1_5x` is one-sided (`rep.rs`).
3. The Sponza metadata at the pinned commit, and that the quotes from c-skep M2, SYN §3.2, ADR
   0005 and ADR 0020 match their sources.
4. That no number in B-0011 changed (its diff is wording only: C1 and C2), and that no verdict of
   B-0009 and no ME-3 threshold changed.
5. That each in-place edit listed under "Consequences" says what this ADR says, that ADR 0020
   revision 7 changes no rule, and that the accepted ADRs 0005 and 0026 received only a pointer.

## Revision history

- **Revision 1 (2026-12-16).** First text.
- **Revision 2 (2026-12-16).** Fact update, no ruling changed: the owner approved attaching
  `mmp/pbrt-v4-scenes`, so L53 path (a) is reachable; the licence files read there are named
  under L53 (a); the Follow-ups say the interior work is in progress.

## Supersedes / Related

Supersedes nothing. Clarifies ADR 0026 L42 (L52 and L54) and ADR 0005's Follow-ups rule (L52);
a pointer in each. Related: 0020 (revision 7), 0026 (L42, L43), 0027 (in preparation).
