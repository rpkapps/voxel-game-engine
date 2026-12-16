# ADR 0029: Lead rulings, round 5: ADR 0025's open items

- **Status:** Accepted (lead rulings, 2026-12-16); revision 3 (errata, no ruling changed). The
  independent review of AGENTS.md rule 8 checks the items listed under "Verification".
- **Date:** 2026-12-16
- **Decides:** the lead's answers to open items 1, 3, 4 and 5, and to item 2 in part, of
  [ADR 0025](0025-vx-material-schema.md) (the `vx-material` schema, Proposed until M1 gate 5's
  independent verification; ruled on its revision 3, and its revisions 4 and 5 leave open items
  1–7 unchanged): M1 gate 5 with `PhysMaterial` reserved (L56); ADR 0025's amendments by addition
  of ADR 0017 and ADR 0018 (L57); how the fixtures reach the default material set v1 (L58); how
  the re-runs of B-REP-1 and B-REP-LIT are recorded (L59); the "Attribute planes" ADR and ADR 0024
  §24's missing row (L60). Rulings continue ADR 0028's numbering: L56–L60. Reserves no number
  (0027 stays reserved).

## Context

ADR 0025 decides the M1 contract of `vx-material`: ids, bands and roles, `phys_class` (freeze item
F1), the fracture pattern codes with `Masonry` reserved (F3), the versioned table container and
its hashes (F6), the four M1 tables, reserved table ids for the F7 and F8 fields with owners, and
how a table change reaches simulation state, presentation, audio, saves and replays. Revision 1
had two independent reviews ("contract" and "runtime"); revision 2 resolved them; an independent
check of revision 2 found six new findings (NEW-01 to NEW-06) and a merge note (MERGE-01), which
revision 3 resolves. ADR 0025 left seven open items for the lead or its owner:

1. whether M1 gate 5 is met with `PhysMaterial` reserved, not frozen (its Q5);
2. its amendments by addition of other ADRs: ADR 0016 §1 (rule 30), ADR 0017 §1 and §3 (rules
   48, 57, 58), ADR 0018 §3 and §6 (rules 45–47) and §5's reading (rule 51), and ADR 0024 §14
   (rules 27, 48);
3. the edge `vx-fixtures` → `vx-material` for rule 66, or local constants checked by a test;
4. whether B-REP-1's re-run with equal results closes ADR 0026's follow-up as recorded in B-0009,
   or needs a new record;
5. who writes the "Attribute planes" ADR (rule 64), which has no row in ADR 0024 §24;
6. material rule (R) tables fixed per session (its Q9, rule 27);
7. the edges `vx-sim`, `vx-rigid` and `vx-character` → `vx-material` in ARCHITECTURE §3.

This round rules on items 1 to 5. Within item 2 it rules on ADR 0017 and ADR 0018 only. Accepted
ADRs are not rewritten, so ADR 0017 and ADR 0018 get a pointer each (as ADR 0028 did for ADR 0005
and ADR 0026), and the Proposed ADR 0025 records the answers in its "Open items". ADR 0024 is
under independent verification, so its body is not edited. Tags follow the ADR README.

## Options considered

- **Item 1.** (a) Freeze 03 §6.2's `PhysMaterial` fields at M1 (ADR 0025 Q5 (a)): nothing reads
  them before M4, the scalar restitution conflicts with the per-pair e(v) table (ARCHITECTURE §11
  item 8), and ADR 0015's M4 amendment adds wetness and ignition behaviour (ADR 0024 §24), so a
  superseding ADR would be likely. (b) Reserve the table with what is known now and let ADR
  0015's M4 revision fix the fields (Q5 (b)). (c) Keep gate 5 open until the fields exist, which
  ties the M1 exit to M4 work. (b) is chosen (L56).
- **Item 2.** (a) Accept the additions as amendments by addition, with a pointer in each amended
  ADR. (b) Require superseding ADRs for ADR 0017 and ADR 0018: AGENTS.md rule 5 asks for one
  when a decision changes ("Changing a decision requires a new ADR that supersedes the old one"),
  and these rules add steps and fields without changing one. (c) Edit the rules into ADR 0017 and
  ADR 0018: accepted ADRs are not rewritten. (a) is chosen (L57).
- **Item 3.** (a) The edge `vx-fixtures` → `vx-material`: one source of the ids. (b) Local
  constants in `vx-fixtures`, checked against the default set by a test: two copies of every id,
  kept equal only by that test. (a) is chosen (L58).
- **Item 4.** (a) Record an equal re-run as a note in B-0009. (b) A new record. AGENTS.md rule 1
  ties every number to a command recorded next to it with the machine, commit and date, and a
  re-run at a later commit is another measurement. (b) is chosen (L59).
- **Item 5.** (a) The lead names the author before M1 gate 5 (ADR 0025 revision 2's rule 64).
  (b) ADR 0025's owner writes it by default. (c) The lead commissions it at the M3 exit, closer to
  its M4-entry deadline, when its inputs exist. (c) is chosen (L60). For ADR 0024 §24's missing
  row: edit ADR 0024's body now, or file an amendment request; ADR 0024 is under independent
  verification, so the request is filed (L60).

## Evidence

- **Gate 5's wording.** ACCEPTANCE.md holds no wording of M1 gate 5 (it names no M1 gate 5; its
  other "gate 5" entries are M2's, M3b's, M4's and M4b's). SYN §6's M1 row reads: "(5) Contracts
  frozen: ADR 0005 voxel format (D11); 0006 `BrickId`, copy-on-write and epochs (D10, D12); 0007
  `LodPolicy` and focus points (D20, D2)." [READ docs/research/SYNTHESIS.md §6]. SYN §4.3:
  "Freeze `vx-voxel`, `vx-epoch`, `vx-lod` and the `vx-material` schema at the end of M1 (§6)."
  ADR 0003 §2 rule 4 repeats it for the contract crates, the `vx-material` schema included. The
  plan in force, ADR 0024 §22, amends gate 5 (README, "Amendments to the SYN §6 roadmap": "M1
  gate 5 gains the freeze items F1–F8"); its M1 row reads: "(5) contracts frozen (ADRs
  0005–0007, 0020, 0021), with the freeze items frozen or listed as versioned extensions with
  their owners, and schema tests for `phys_class` and the `Masonry` value". The README's
  amendment requests say the same: "an item that cannot be frozen in time is listed at M1 gate 5
  as a versioned extension with its owner". So the words ADR 0025's open item 1 quotes are ADR
  0024 §22's, not ACCEPTANCE's or SYN §6's.
- **The freeze items.** ADR 0024 §22's table: F1 `phys_class` (frozen), F3 the `Masonry` value
  (frozen, reserved), F6 the versioned extension-table mechanism (frozen), F7 and F8 the
  extension fields (extensions); `PhysMaterial`'s fields are not a freeze item.
- **What ADR 0025 fixes for `PhysMaterial`.** Rule 38 reserves table id 0x0010, `phys`, class S,
  owner ADR 0015's M4 revision with the masonry ADR, deadline M4. Rule 39: `phys` is keyed by
  `phys_class` (key kind 1), stores `pattern` as rule 13's code, and has no scalar restitution;
  restitution is e(v) in `pairs` (0x0011) only. Rules 13 and 14 fix the pattern codes 0–5 with
  `Masonry` = 5, invalid in every row until the masonry ADR. Rules 15 and 16: a new layout is a
  new table version. Tests 1 and 2 are the schema tests for `phys_class` and `Masonry`.
- **The amendments of ADR 0017 and ADR 0018.** ADR 0017 §1 makes the world (seed, `gen_hash`,
  world plan) plus the journal and the latest checkpoint, and has a save record `SimProfile`, the
  engine version and `gen_hash`; §3 lists a checkpoint's contents and has load = latest
  checkpoint plus the journal tail. ADR 0025 rule 48 adds the S and R material set to checkpoints
  as a blob and `material_hash` to saves, session and replay headers; rules 57 and 58 add load
  steps (conversion or materialisation before the journal tail, a checkpoint at the load tick,
  both `material_hash` values in the session header). ADR 0018 §3 runs T1 (Commands sorted by
  source, seq), T8 (hash lanes) and T9; §5 makes VXP mutations Commands for tick + 1 and keeps
  presentation calls out of simulation state; §6 has one hash lane per subsystem. ADR 0025 rules
  45–47 stage material rows in T1, apply them atomically in force from the next tick and add a
  material lane at T8; rule 51 reads §5 so that a presentation-table change is a presentation
  call recorded in the presentation log. None of them changes a step, a lane rule or a record of
  ADR 0017 or ADR 0018. Precedent: ADR 0018's "Supersedes / Related" already carries "Amended by
  ADR 0026 (L49 ...)", and ADR 0028 gave ADR 0005 and ADR 0026 one pointer each.
- **Layers.** ADR 0003 §1 puts `vx-material` in L1; ADR 0026 L50 makes `vx-fixtures` L3 test
  support whose `[dependencies]` are L0 and L1 crates, used only by dev-dependencies, examples,
  benches and tools; ADR 0003 §2 rule 1: "Dependencies point down". `vx-material` depends on
  `vx-core`, `vx-reflect` and `vx-json` (ADR 0025 header), so the edge adds no cycle.
- **The fixtures' ids.** `crates/vx-fixtures/src/materials.rs` holds 17 provisional ids labelled
  `// STUB:` (ADR 0025 fact 12); STATUS.md lists them as provisional (STUB).
- **Re-runs.** AGENTS.md rule 1: "Every number in `docs/benchmarks/` must come from a command
  that is recorded next to it, with the machine description, git commit and date." B-0009 ("Does
  not decide"): "the materials are provisional (the `vx-material` schema, ADR 0025, is pending),
  so B-REP-1 should be re-run when it lands." ADR 0026 Follow-ups: "B-REP-1 is re-run when ADR
  0025's material schema lands". ADR 0025 rule 66 expects B-REP-1's bytes, histograms and
  raw-mode count to stay equal at LOD 0 (an argument, not a measurement), and W-LIT content to
  possibly change, because the voxeliser keeps the smallest id where shells meet.
- **The attribute planes.** ADR 0025 rule 64: the plane layout and the age sweep come from an ADR
  amending ADR 0025, due at M4 entry and verified by M4 gate (9). Its §16: "this ADR freezes at
  M1 gate 5 and the layout's inputs (ME-6's scenes, the wetness model) come later." ADR 0024 §24
  lists planned ADRs with deadlines and what they block; it has no row for this one (ADR 0025
  Follow-ups, last row).

## Decision

- **L56. M1 gate 5 is met for `PhysMaterial` with the table reserved, not frozen** (open item 1).
  - The wording ruled on is gate 5 as ADR 0024 §22 amends it (quoted under "Evidence"), with SYN
    §4.3's freeze of the `vx-material` schema at the end of M1. ACCEPTANCE has no wording of the
    gate, and SYN §6's own wording names only ADRs 0005–0007, so the phrase "listed as versioned
    extensions with their owners" is ADR 0024 §22's.
  - `PhysMaterial`'s table is reserved: its table id (0x0010), its key (`phys_class`, key kind 1)
    and the fracture pattern codes (0–5, `Masonry` = 5 reserved) are fixed, and there is no
    scalar restitution (e(v) per class pair only). Its fields belong to ADR 0015's M4 revision
    (ADR 0025 rules 13, 14, 38, 39).
  - This matches the gate: the freeze items that concern it, F1 (its key), F3 (the pattern codes)
    and F6 (the versioned tables), are frozen, and its fields are not a freeze item; the schema
    that SYN §4.3 freezes is ADR 0025's container, M1 tables and reserved ids (its §15), in which
    `phys` is a versioned extension with an owner and a deadline.
    Gate 5 still needs ADR 0025's independent verification and its contract tests (tests 1 and 2
    are the gate's schema tests).

- **L57. ADR 0025's amendments of ADR 0017 and ADR 0018 are amendments by addition** (open item
  2, in part).
  - Accepted as amendments by addition: ADR 0017 §1 and §3 (ADR 0025 rules 48, 57, 58) and ADR
    0018 §3 and §6 (rules 45–47), with ADR 0018 §5 read by rule 51.
  - ADR 0017's and ADR 0018's decisions stand. Each gets one pointer bullet in its "Supersedes /
    Related" section and no other change.

- **L58. The fixtures take the default set v1 through the edge `vx-fixtures` → `vx-material`**
  (open item 3).
  - The edge is L3 test support to L1, downward, as ADR 0003 and ADR 0026 L50 allow. It is added
    when `vx-material` is implemented; no constant is duplicated in `vx-fixtures`.
  - Until then `vx-fixtures`' material ids stay `// STUB:`, as STATUS.md says.

- **L59. Every re-run is its own record** (open item 4; AGENTS.md rule 1).
  - The B-REP-1 re-run after the fixtures move to the default set v1 is filed in the
    `vx-material` implementation's benchmark record, with a row-by-row comparison against B-0009.
  - Equal results close ADR 0026's follow-up ("B-REP-1 is re-run when ADR 0025's material schema
    lands"). B-0009 gets a pointer line only.
  - B-REP-LIT is re-measured in the same record, on B-0011's scenes and on any interior scene
    filed by then.

- **L60. The "Attribute planes" ADR is commissioned by the lead at the M3 exit** (open item 5).
  - It is ADR 0025 rule 64's ADR, due at M4 entry and verified by M4 gate (9); the lead
    commissions it at the M3 exit.
  - ADR 0024 §24's missing row is filed as amendment request AR-18 to ADR 0024 in the ADR README,
    section "Amendment requests to ADRs in preparation". ADR 0024 is under independent
    verification, so its body is not edited.
  - Amendment request numbering: ADR 0025 keeps AR-17 for its request to ADR 0027, and AR-18 is
    the next number.

## Consequences

- M1 gate 5's freeze needs ADR 0025's independent verification, `vx-material` implemented with
  its contract tests, and the fixtures on the default set v1 (L58); `PhysMaterial`'s fields do
  not block it (L56). Gates 2 and 4 stay met (ADR 0026); gate 3 stays open (ADR 0028 L53).
- B-0009 and B-0011 are unchanged. The `vx-material` implementation's record carries the B-REP-1
  re-run, its row-by-row comparison with B-0009 and the B-REP-LIT re-measurement (L59).
- Not ruled in this round: ADR 0025's amendment by addition of ADR 0016 §1 (rule 30) and of ADR
  0024 §14 (rules 27, 48), the rest of its open item 2; its open item 6 (R tables fixed per
  session) and open item 7 (the edges `vx-sim`, `vx-rigid` and `vx-character` → `vx-material`).
  They stay open in ADR 0025.
- Applied in place with this ADR (edits, not decisions of it): ADR 0025 revision 3 (header, rules
  64 and 66, Follow-ups, Open items); one pointer bullet in each of ADR 0017 and ADR 0018 (L57);
  the ADR README (index rows of 0017, 0018, 0024, 0025 and 0029, the section introduction of
  "Amendment requests to ADRs in preparation", ADR 0025's answers, AR-17 and AR-18);
  ARCHITECTURE's header, §3 (the planned edge `vx-fixtures` → `vx-material`) and §10; STATUS.md;
  `tools/progress/milestones.json`.

**Follow-ups**

- `vx-material`'s implementation: the edge `vx-fixtures` → `vx-material` and the fixtures on the
  default set v1 (L58); its benchmark record with B-REP-1's re-run and B-REP-LIT (L59); then one
  pointer line in B-0009.
- The lead, at the M3 exit: commission the "Attribute planes" ADR (L60).
- ADR 0024's next revision: AR-18 (L60).
- A later round: the parts of ADR 0025's open items that this round does not rule on
  (Consequences).

## Verification

The independent review checks:

1. L56's quotes against their sources: SYN §6's M1 row and §4.3, ADR 0003 §2 rule 4, ADR 0024
   §22's M1 row and freeze-item table, the README's roadmap amendments and amendment-request text;
   that ACCEPTANCE.md holds no wording of M1 gate 5; and that ADR 0025 rules 13, 14, 38 and 39 fix
   what L56 says and tests 1 and 2 are the gate's schema tests.
2. L57: that ADR 0025 rules 45–48, 51, 57 and 58 add to ADR 0017 §1 and §3 and ADR 0018 §3, §5 and
   §6 without changing a decision of them, and that ADR 0017 and ADR 0018 received only one
   pointer bullet each.
3. L58: the layers in ADR 0003 §1–§2 and ADR 0026 L50, and that ARCHITECTURE §3 lists the planned
   edge.
4. L59: AGENTS.md rule 1 and the B-0009 and ADR 0026 quotes; that B-0009 and B-0011 are
   unchanged.
5. L60: ADR 0025 rule 64 and §16, the README's AR-18 row, and that ADR 0024's body is unchanged.
6. That ADR 0025's open items 1–5 point to L56–L60 and that the parts not ruled here are listed as
   open there and under "Consequences".

## Revision history

- **Revision 1 (2026-12-16).** First text.
- **Revision 2 (2026-12-16).** Errata from the independent check of the integration (V-03 to
  V-06); no ruling changed. The record now holds only what the lead ruled: L56 no longer says
  that ADR 0015's M4 revision adds the fields "as version 1 of the reserved table" (ADR 0025 rule
  38 already gives each owner its version-1 layouts), L57 no longer has a third bullet on when its
  content is in force (ADR 0025's own status says so), and L60 no longer says that the lead
  "names its author". "Decides" names item 2 as ruled in part, as "Context" does; Options item 2
  (b) cites AGENTS.md rule 5 instead of the README; "Consequences" lists the README's 0024 index
  row, which names AR-18.
- **Revision 3 (2026-12-16).** Errata from the independent check of the integration's second
  round (CHK-03, CHK-04); no ruling changed. "Decides" and "Related" say that the rulings are on
  ADR 0025's revision 3 and that its revisions 4 and 5 leave open items 1–7 unchanged; they cited
  "revision 3" alone while ADR 0025 was at revision 4. L59 no longer adds "when that record is
  filed" to the lead's "B-0009 gets a pointer line only"; the Follow-ups keep the order (the
  record, then the pointer line).

## Supersedes / Related

Supersedes nothing. Accepts ADR 0025's amendments by addition of ADR 0017 and ADR 0018 (L57); a
pointer in each. Related: [ADR 0003](0003-workspace-layering-and-dependency-policy.md),
[ADR 0015](0015-physics-and-destruction-architecture.md),
[ADR 0017](0017-persistence-seed-journal-checkpoints.md),
[ADR 0018](0018-engine-runtime-jobs-tick-entities-vxp.md),
[ADR 0024](0024-flagship-demo-sandbox.md) (§22, §24; AR-18),
[ADR 0025](0025-vx-material-schema.md) (ruled on revision 3; open items unchanged in revisions 4
and 5),
[ADR 0026](0026-lead-rulings-round-3.md) (L50, Follow-ups),
[ADR 0028](0028-lead-rulings-round-4.md), 0027 (in preparation).
