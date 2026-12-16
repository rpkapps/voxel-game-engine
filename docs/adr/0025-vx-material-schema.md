# ADR 0025: `vx-material` schema: the M1 contract of the material tables

- **Status:** Proposed. In force for the M1 implementation of `vx-material`; revisable in place
  until M1 gate 5's independent verification, when it becomes Accepted with the M1 freeze (ADR
  0024 §22, gate 5). Later changes need a new ADR that records the rebuild cascade (ADR 0003 §2
  rule 4; README, "How to add an ADR", rule 5). Every revision is listed under "Revision
  history". The lead's rulings on open items 1, 3, 4 and 5, and on item 2 in part, are
  [ADR 0029](0029-lead-rulings-round-5.md) (L56–L60).
- **Date:** 2026-12-16 (revision 5)
- **Decides:**
  - the M1 contract of the L1 crate `vx-material` (ADR 0003 §1; ARCHITECTURE §3 and §5.4): ids,
    bands and roles (§2); `phys_class` (§3); the fracture pattern codes (§4); the versioned table
    container, its canonical bytes and its hashes (§5, §6); the four M1 tables (§7); reserved
    table ids with owners and deadlines (§8); bytes (§9); how a table change reaches simulation
    state, presentation, audio, saves and replays, with the snapshot history and the
    presentation log (§10); JSON authoring, the JSON schema file and `material_lint`'s M1 checks
    (§11); the migration rule and the load policy (§12); content rules on ids (§13); who decides
    the attribute-plane layout (§14); what is frozen, the default set v1 and the fixtures' ids
    (§15);
  - the answers to amendment requests AR-06 to AR-15 (README, "Amendment requests to ADRs in
    preparation"), each accepted, accepted with a stated change, or declined, and a new request,
    AR-17, to ADR 0027 (§16);
  - ARCHITECTURE §5.4's TODOs on the scalar restitution, the JSON schema file and the migration
    rule; its `vx-material` row; `vx-material`'s share of goal rows G-G3, G-D4, G-A3 and G-A5
    (Consequences).
- **Does not decide:** `PhysMaterial`'s fields and values (ADR 0015's M4 revision with the masonry
  ADR); the acoustic records and the construction-class ids (ADR 0016's M6 revision); the
  attribute-plane block layout and the age sweep (an ADR amending this one by M4, §14); the
  layouts of freeze items F7 and F8 (their owners, §8); the meaning of render-record fields beyond
  M1 (noise kinds, `emission_temp_k`, `albedo_var`'s mapping and its amplitude at LOD k: the M5
  render ADR); the GPU addressing of the render table (M3) and its VRAM (ADR 0027); changing rule
  (R) tables inside a running session (a later ADR, rule 27); the cap of the material work meter
  (B-TICK, rule 45); material values (data, not contract); the LOD rule (ADR 0020 §9, unchanged).
- **Contract crate:** `vx-material` (L1). Its dependencies stay `vx-core`, `vx-reflect` and
  `vx-json` (ARCHITECTURE §3); no third-party crate. It counts as a simulation crate for ADR 0002
  §6. The crates that its rules make depend on it are listed under Consequences, "Cascade".
- **Depends on (written in parallel; this ADR edits neither):**
  - ADR 0021 revision 7. It is on the branch at `9788357`, after this ADR's base `8eeb0e0`, and
    stays Proposed until M1 gate 5. It reserves the attribute-plane part's tag `0x50` for freeze
    item F5 (AR-03, accepted) and keeps §3's "Material-table reloads reach presentation through
    `vx-material`", on which rule 50 rests [READ
    docs/adr/0021-presentation-epoch-record-and-retention.md at `9788357`, §3]. Both are verified
    with it at M1 gate 5. Rule 50's retention reads only the producer's `tick()` and
    `stats().stash_epochs`, which take no lock [READ crates/vx-epoch/src/producer.rs at
    `b0ec6f5`], so no request to it is needed.
  - ADR 0027 (in preparation; ADR 0026 L43), which re-derives the budgets. AR-17 (§16) asks it to
    include §9's figures, due at the M1 exit. If it declines, they stay unbudgeted and STATUS
    lists them; the M3 render-table decision then budgets the render table, and `vx-sim`'s stage
    0 (M3b) the lookups and the history, against ARCHITECTURE §8.3's reserves.

## Context

Tags follow the ADR README. `[DERIVED ADR 0025]` marks arithmetic done here from tagged inputs.
`[READ path]` marks a fact read in this repository at commit `8eeb0e0`, unless another commit is
named.

**Requests.** ADRs 0023 and 0024 filed AR-06 to AR-15 to this ADR (README table). Of ADR 0024
§22's freeze items, F1, F3 and F6 are frozen here at M1 gate 5; F5's layout part, F7 and F8 are
extensions. M1 gate 5 asks for "schema tests for `phys_class` and the `Masonry` value" (ADR 0024
§22).

**Facts this ADR builds on.**

1. `MaterialId = u16`, 0 = empty (ADR 0005 §1); `vx-voxel` declares `pub type MaterialId = u16`
   [READ crates/vx-voxel/src/key.rs]. Ids are persisted in B8P palettes, chunk blobs, ledger keys
   and journaled `EditOp`s, so a published id is never renumbered in place (ADR 0023 §8).
2. Id order carries meaning. ADR 0020 §9 gives a LOD parent the majority material, ties to the
   smallest id. ADR 0023 §8 item 3 measured the effect (a 1-voxel skin with an id above the
   core's shows on 0.00–0.65 of exposed LOD2 voxels, with an id below it on 1.00 [MEAS ADR 0023])
   and allocated bands: finishes 1–4,095, pieces and bulk materials 4,096–61,439, joint fillers
   61,440–65,535 [ALLOC ADR 0023]. The W-LIT voxeliser also keeps the smallest id where two shells
   meet one voxel [READ crates/vx-fixtures/src/voxelize.rs, `try_mark`].
3. The 32 B render record is 04 §6.2's. ADR 0023 §7 keeps it unchanged and notes that it has no
   free byte. Its `flags` byte names seven flags (04 §6.2), so bit 7 is unassigned.
4. `PhysMaterial` is 03 §6.2's (ARCHITECTURE §5.4). Its scalar `restitution` conflicts with the
   per-pair e(v) table (ARCHITECTURE §5.4 TODO, §11 item 8). ADR 0023 §7 indexes `PhysMaterial`,
   the acoustic records and e(v) by `phys_class`, shared by physics and audio under gate G-EV
   (identical f32), superseding ADR 0016 §1 in part, by addition.
5. The acoustic fields are η(f) at 8 octave points, p_y_eff, the crackle energy fraction, h_nom
   and in-situ η_tot(f) per construction class (08 §4.3, c-aud §8.1), and density, α(f) in 8
   bands, a scattering coefficient and an optional TL override (09 §4.1).
6. Determinism: no `HashMap` iteration, no libm transcendentals and no wall clock in simulation
   crates (ADR 0002 §4, §6). Per-tick hash lanes are bit-identical at any worker count on one
   build and platform, and the `x86-64-v3` and AVX-512 builds give identical hashes (ADR 0002 §7,
   R2); cross-OS and cross-CPU same-binary determinism is a stretch goal (DT-5), and ADR 0002 §7
   promises nothing more. The world is (seed, `gen_hash`, world plan) plus the Command journal
   plus the latest checkpoint; a save records `SimProfile`, the engine version and `gen_hash`
   (ADR 0017 §1). T1 applies Commands sorted by (source, seq), T8 updates the hash lanes (one
   64-bit lane per subsystem), T9 publishes the epoch (ADR 0018 §3, §6). VXP mutations become
   Commands for tick + 1 and are recorded, so every agent session is a replay, and presentation
   calls never change simulation state (ADR 0018 §5). Binary encodings use declaration order,
   little-endian integers and floats as raw bits (ADR 0018 §4). `Command::SetConfig { path,
   value }` is the reload path for simulation-relevant fields (ARCHITECTURE §5.4, §6.5).
7. ADR 0024 §5, §7 and §14: realisation is a pure function of (element records, style version,
   rules version, seed, region), and the inputs that depend on the world or on verification are
   captured into the element record; `build_rules_hash` covers the rules version, the
   simulation-relevant style data and the character record, is recorded in saves and replay
   headers and is folded into `gen_hash` where vx-gen realises structures through vx-build; a
   game freezes its building rules per save version; a style change applies to elements created
   or changed after its `SetConfig`. Restyle is a material remap within one `phys_class` (ADR 0024
   §6, ADR 0023 §7). ADR 0023 §14 lists `PhysMaterial`, the acoustic records and `phys_class` as
   simulation-read (journaled `SetConfig`) and the render table as hot-reloadable. ACCEPTANCE
   AD-3 requires that a presentation-only change leave a DS1 replay's simulation hashes unchanged
   and that a building-rule style change change `build_rules_hash`. A capture at a given
   presentation time is reproducible in a replay when the presentation schedule is identical
   (ADR 0023 §1.1).
8. ADR 0021 §3 (revision 6, kept by revision 7): "Material-table reloads reach presentation
   through `vx-material`", not through an epoch part. Consumers hold the epochs they pulled beyond
   the log's retention, and a snapshot load or a replay rewind starts a new line (ADR 0021 §6
   rules 4 and 8).
9. `content_hash` is vx-core's XXH64 with seed 0 over a stated byte stream (ADR 0020 §8);
   `vx_core::hash::xxh64(data, seed)` exists [READ crates/vx-core/src/hash.rs].
10. vx-reflect reads every decimal of at most 15 significant digits as the correctly rounded f32,
    except that the integer token `-0` reads as +0.0; `to_json` writes the shortest decimal that
    reads back exactly [READ crates/vx-reflect/README.md, "`f32` accuracy"]. A record field
    missing from the JSON takes the record's declared default [READ same file, API overview].
11. B8P's payload length is `payload_len(full, palette_len, code, count)` with
    `code = canonical_width_code(palette_len)` [READ crates/vx-voxel/src/brick.rs]: it depends on
    occupancy, fullness and the number of distinct materials, never on id values. Width codes 0,
    1 and 2 cover 1, 2 and 3–4 materials; more than 255 materials is raw mode, with
    `palette_len` = 0 [READ same file].
12. The fixtures use 17 provisional ids between 1 and 21, labelled `// STUB:` until this schema
    [READ crates/vx-fixtures/src/materials.rs]. All lie in the finish band; under rule 65 only
    plaster and turf are finishes, so mortar (a joint filler) and the other 14 materials violate
    the bands, and turf (5) has an id above the dirt (4) it covers. The generators pick materials
    from constant tables and never feed an id into a random stream [READ same file]. B-0009
    records 0 raw-mode bricks and the materials-per-brick histograms [MEAS B-0009 Tables 1 and 2].
13. Cascade: `vx-material` does not exist and no crate depends on it yet (ARCHITECTURE §3), so
    this ADR rebuilds nothing now. After the freeze a change rebuilds its planned dependents
    (vx-gen, vx-build, vx-world, vx-struct, vx-fields, vx-light, vx-render, vx-fx, vx-audio-synth
    and vx-audio-prop as ARCHITECTURE §3 lists them, and vx-sim, vx-rigid and vx-character with
    the edges this ADR's rules need, Consequences) and theirs. A 12-crate cascade took ≈ 1 s on
    synthetic code [MEAS r06, as ADR 0003 cites it]; the cost in this workspace is not measured.

## Options considered

**Q1. Where `phys_class` lives (AR-06).**

- (a) In the 32 B render record: it has no free byte (fact 3), and the GPU would carry a field
  only the CPU reads.
- (b) Derived from id sub-ranges: physics would depend on numbering, and a new tint variant would
  need a free id inside its class's sub-range on top of fact 2's bands.
- (c) **A CPU registry row per `MaterialId`**, with a dense 128 KiB lookup (§9). Chosen.

**Q2. The extension mechanism (F6, AR-08).**

- (a) One struct per release: every added field changes a contract layout and every hash.
- (b) A JSON key-value bag: no typed layout, float text inside hashes, key order to define.
- (c) **Typed tables identified by (id, version)**, with canonical bytes and a hash per table.
  Chosen.

**Q3. Where a table's hash is folded (AR-08 offers `build_rules_hash` or the material hash).**

- (a) Everything into one material hash: a colour tweak would change the simulation hashes,
  against AD-3 (fact 7).
- (b) Everything into `build_rules_hash`: physics, audio and colour changes would all change the
  hash that AD-3 uses to show a building-rule change, and a colour change would change a
  simulation hash, against AD-3.
- (c) **By class:** simulation and rule tables into `material_hash`; rule tables, the inputs of
  realisation or generation (rule 27), also into `build_rules_hash` and through it into
  `gen_hash`; presentation tables into a separate `material_view_hash`. Chosen.

**Q4. When a simulation-table change takes effect.**

- (a) At its Command inside T1: later Commands of the same tick see a partly changed set, and a
  bad row leaves a partial set.
- (b) After T1 of the same tick: T1 and T2–T8 of one tick would see two sets.
- (c) **From the start of the next tick, validated as one whole:** one set per tick. Chosen.

**Q5. Freeze `PhysMaterial`'s fields at M1?**

- (a) Freeze 03 §6.2 now: nothing reads it before M4 (vx-struct, vx-rigid and vx-fields start
  there), the restitution conflict is open (fact 4), and ADR 0015's M4 amendment adds wetness and
  ignition behaviour (ADR 0024 §24), so a superseding ADR would be likely.
- (b) **Reserve the table** with what is known now (its key, the pattern codes, no scalar
  restitution) and let ADR 0015's M4 revision fix the fields. Chosen: gate 5 accepts "versioned
  extensions with their owners" (ADR 0024 §22).

**Q6. Meeting the id order (AR-12).**

- (a) Renumber ids at load to satisfy the order: forbidden for persisted ids (fact 1).
- (b) **Bands with gaps plus declared pairs, checked by `material_lint`** (ADR 0023 §8). Chosen.

**Q7. The class of the acoustic tables.**

- (a) Presentation, hot-reloaded freely: audio rendered from a replay (`audio.render_wav`,
  ARCHITECTURE §6.5) would depend on reloads that no journal records, and G-EV's shared e(v)
  could exist in two versions at once.
- (b) **Simulation tables, journaled**, as ADR 0023 §14 lists them. Chosen.

**Q8. Who assigns ids.**

- (a) The loader, in file or row order: ids would depend on file order.
- (b) **The author, explicitly, in the data**; the loader never assigns one. Chosen.

**Q9. Rule tables inside a running session.**

- (a) Changed by `SetConfig`, with ADR 0024 §5's style versions: earlier contents stay loaded while
  elements reference them. That needs a store for the earlier contents, their blob, their place
  in `build_rules_hash` ("every style version a session references", ADR 0024 §14), a release
  rule, and a rule for `gen_hash`, which never changes in a running world (ADR 0017 §1, ADR 0023
  §14). No M1 table is a rule table (domain 2 has t = 0, rule 23), so none of it could be tested
  before the first one.
- (b) **Fixed for a session**, as ADR 0024 §14 freezes building rules per save version and ADR
  0017 §1 freezes the generator: a rule table changes only between sessions. Chosen; (a) stays
  open to a later ADR (rule 27).

**Q10. Recording presentation-table changes (ADR 0018 §5, ADR 0023 §1.1).**

- (a) Only `material_view_hash` on each capture: it detects a mismatch but cannot restore the
  tables, so an agent session that edits a render row cannot be replayed for its captures.
- (b) Journal them as `SetConfig` Commands: they would apply at a tick, not at a frame boundary,
  and the journal, which is simulation input, would carry data that no simulation step reads.
- (c) **A presentation log** in the session file, outside the journal, the checkpoints and the
  hash lanes, re-applied by replay tools. Chosen.

## Decision

Rules are numbered 1 to 66 across this section; "rule n" refers to them. Each is tested as
"Verifying this ADR" states.

### 1. Crate scope at M1

1. At M1, `vx-material` provides the types of §2–§4, the container and hashes of §5–§6, the tables
    of §7, the reserved ids of §8, the dense lookup of §9, a pure, atomic `apply` of row changes to
    a set (§10), the file-reload buffer that turns file changes into rows (rule 44), the snapshot
    history's types and its retention (rule 50), JSON authoring with a committed JSON schema file
    and `material_lint`'s M1 checks (§11), and the default material set v1 (§15). The per-tick use
    of `apply`, the history's publication with its stash and the presentation log are `vx-sim`'s
    (M3b stage 0); persistence is `vx-io`'s (M2; sandbox sessions from M4b).
2. `vx-material` declares `pub type MaterialId = u16;`, the alias `vx-voxel` declares (fact 1), so
    both names are one type and no dependency edge is needed. Each crate asserts at compile time
    that its alias is `u16` (`const _: fn(MaterialId) -> u16 = |m| m;`), so neither can change
    without a build failure; changing either is a contract change of both crates.

### 2. Ids, bands and roles

3. `MaterialId` 0 is empty (air) and is never a table key. Ids 1–65,535 fall into three bands, a
    function of `id >> 12` [ALLOC ADR 0023]:

| Band (role code) | Ids | Hex | Count | `id >> 12` |
|---|---|---|---|---|
| Finish (1) | 1–4,095 | 0x0001–0x0FFF | 4,095 | 0 |
| Piece and bulk material (2) | 4,096–61,439 | 0x1000–0xEFFF | 57,344 | 1–14 |
| Joint filler (3) | 61,440–65,535 | 0xF000–0xFFFF | 4,096 | 15 |

Counts: 61,439 − 4,096 + 1 = 57,344, and 4,095 + 57,344 + 4,096 = 65,535, every non-zero u16
[DERIVED ADR 0025].

4. Every registered id declares a role; a role that differs from the id's band is a decode error,
    not only a lint finding. Role codes 0 and 4–255 are invalid.
5. The bands are ordered, so every finish id is below every piece id and every piece id below every
    joint id: ADR 0023 §8's rule (finishes below what they cover, joint fillers above the pieces
    they separate) holds across bands by construction. Only pairs inside one band need a declared
    relation (rule 37).
6. Ids are assigned by the author in the data, never by load order, file order or a counter (Q8). A
    published id is never renumbered and never reused (rule 56). An id is **published** once a
    released default set, or a save version that a shipped game supports (ADR 0017 §1), holds it.
    Ids used only in development sessions, tests and scratch saves are not published and may
    change before a release; such a save still loads, because it carries its own registry (rule
    48).

### 3. `phys_class` (freeze item F1, AR-06)

7. `PhysClassId(u16)`: 0 means "none" and belongs to `MaterialId` 0 only; valid classes are 1–65,535
    and are declared in the `classes` table (rule 34).
8. Every registered `MaterialId` has exactly one `phys_class`, stored in its registry row (an S
    table, rule 26). Tables of physics, pair and acoustic data are keyed by `phys_class`, never by
    `MaterialId` (fact 4), so N tint variants of one family add N registry rows and N render rows
    and no physics, pair or acoustic row.
9. A **family** is the set of ids that share one `phys_class`; tint variants belong to one family by
    definition. Restyle (ADR 0024 §6) maps ids within one family only, and vx-build checks this
    against the registry.
10. A registry row is immutable once in force: its role, `phys_class` and name never change, and it
    is never removed. A material that needs another class is a new id. So voxels already in the
    world never change class while their id stays.
11. `phys_class(m)` is O(1) through the dense array of rule 42; it returns class 0 for id 0 and for
    an unregistered id. Writers never produce an unregistered id (rule 12), so simulation code
    treats class 0 on a non-empty voxel as a fault (debug assertion).
12. Only registered ids enter the world. From M2, `vx-world`'s admission rejects an `EditOp` that
    would write a material not registered in the set in force for its tick. `vx-gen` checks, when
    a world is created, that every id its programs can emit is registered in the world's set;
    registry rows are never removed (rule 10), so this holds for the world's life, and no chunk
    depends on the registry's content. `vx-build` rejects, when a design Command is applied, a
    style that names an id not registered in the set in force, and its rule tests check that it
    emits only such ids.

### 4. Fracture pattern codes (freeze item F3, AR-07)

13. `FracturePattern` is a `u8` enum: 0 `Voronoi`, 1 `GlassRadial`, 2 `Splinter`, 3 `Ductile`, 4
    `Crumble` (03 §6.2), 5 `Masonry` (reserved). Codes 6–255 are decode errors. These codes are the
    only encoding of a fracture pattern in any table.
14. `Masonry`'s semantics (joint-aligned fracture and the mixed-face bond rule) are the masonry
    ADR's, before M4's fracture work (ADR 0024 §10, §24), with ADR 0023 §11 item 1 (a)–(c) as
    inputs. Until that ADR is accepted, code 5 is invalid in every table row: `apply` rejects a
    batch that holds such a row in T1 (rule 45; `SCHEMA_VIOLATION` naming the class), and loading
    a set with one is an error. So `vx-struct` never meets code 5 before its semantics exist and
    never falls back to another pattern. The masonry ADR lifts this rule (rule 59).

### 5. Table container (freeze item F6, AR-08)

15. A material set is a list of tables, each identified by a `TableId(u16)` and a `version: u16`. A
    set holds at most one version of each table id. Table id 0 is invalid.
16. A table's layout is fixed by its (id, version) forever. A new layout is a new version,
    introduced by an ADR that gives the conversion from the previous version or states that old data
    is rejected (rule 57).
17. The canonical bytes of a table are a 16 B header followed by `payload_len` bytes of rows.
    Integers are little-endian.

| Offset | Size | Field |
|---|---|---|
| 0 | 2 | `table_id` u16 |
| 2 | 2 | `version` u16 |
| 4 | 1 | `class` u8: 0 S, 1 R, 2 P (§6); other values invalid |
| 5 | 1 | `key_kind` u8 (rule 18) |
| 6 | 2 | reserved, 0 |
| 8 | 4 | `row_count` u32 |
| 12 | 4 | `payload_len` u32 |

Sizes: 2 + 2 + 1 + 1 + 2 + 4 + 4 = 16 B [DERIVED ADR 0025]. A table's class and key kind are
fixed by its (id, version).

18. Key kinds: 0 a `MaterialId` (u16, 1–65,535); 1 a `PhysClassId` (u16, 1–65,535); 2 an unordered
    class pair (u16 a, u16 b, stored with a ≤ b); 3 a relation (u8 kind, u16 a, u16 b). Rows are
    sorted by key, ascending, comparing key fields in that order; a duplicate key is an error. A new
    key kind needs an ADR amending this one.
19. A row is its key's bytes, then its value fields in declaration order: integers little-endian,
    f32 as raw IEEE 754 bits, binary16 as raw bits in a u16, a name as a u8 length n followed by n
    bytes. Reserved bytes and bits are 0.
20. A decoder accepts bytes iff they are canonical: valid header fields, rows sorted and unique,
    every value valid, `row_count` and `payload_len` exact, no trailing byte. So equal tables have
    equal bytes, and encoding a decoded table returns the bytes it came from.
21. In S and R tables every f32 is finite, not −0.0 and not subnormal. A name matches
    `[a-z][a-z0-9_.]{0,62}` (1–63 ASCII bytes) and is unique within its table.
22. `table_hash = xxh64(header ‖ payload, 0)`, with vx-core's XXH64 (fact 9).
23. A manifest entry is `table_id` u16, `version` u16 and `table_hash` u64: 2 + 2 + 8 = 12 B. The
    hash of a domain over its t tables in ascending `table_id` is `xxh64(format u16 = 1 ‖ domain u8
    ‖ t u32 ‖ t entries, 0)`, over 2 + 1 + 4 + 12t = 7 + 12t bytes [DERIVED ADR 0025]; every
    integer in it is little-endian. Domain 0 is `material_hash` (S and R tables), domain 1
    `material_view_hash` (P tables), domain 2 the rules fold (R tables only, rule 27). For M1's
    tables t = 2 in domains 0 and 1, so each hash reads 31 bytes; domain 2 has t = 0 and reads 7.
24. A set blob is `format u16 = 1`, `domain u8` and `t u32`, little-endian, then the t tables'
    canonical bytes in ascending `table_id`: 7 + Σᵢ (16 + payload_lenᵢ) bytes [DERIVED ADR 0025].
    Domain 0 blobs hold S and R tables (checkpoints, rule 48) and domain 1 blobs P tables (the
    presentation log, rule 51); there is no domain-2 blob. A decoder accepts a blob iff it is
    canonical: format 1, domain 0 or 1, table ids strictly ascending, every table canonical (rule
    20) and of a class its domain admits, exactly t tables, no trailing byte.
25. The container stores canonical rows. A table's typed row codec lives in `vx-material` for engine
    tables and in the game's crate for game tables (rule 32). Hashes and decoding never depend on
    JSON text, float formatting, file order, JSON key order or any hash-map order.

### 6. Table classes and where each hash goes

26. **S, simulation tables:** read by simulation code, or by consumers that must reproduce from a
    replay (audio, rule 30). Folded into `material_hash`; changed only by journaled Commands (§10);
    checkpointed.
    - `registry` and `classes` are S although `vx-build` and `vx-gen` read them: they read them
      only to validate ids and classes (rules 9, 12), and their rows are append-only and immutable
      (rule 10), so a change never changes what an existing element realises or a chunk holds.
    - Beyond such validation, realisation and generation read an S value only through the
      element record, which captures it when the element is created or changed (ADR 0024 §5's
      captured inputs). A material value that realisation itself uses, such as f_t and ρ if ADR
      0024 §7 rule 6's support spacing takes them from `phys` rather than from vx-build's style
      data, is captured into the record or lives in an R table. So a later S change never changes
      what an existing element realises (ADR 0024 §5's provenance).
27. **R, rule tables:** tables whose content is an input of realisation or generation: of ADR 0024
    §5's pure realisation function, or of a `vx-gen` program. Everything of S applies, and:
    - their domain-2 fold (rule 23) enters `build_rules_hash` (ADR 0024 §7, §14) and, through it,
      `gen_hash` wherever `vx-gen` realises structures through `vx-build` (ADR 0024 §14). An R
      table that a `vx-gen` program reads directly also enters `gen_hash` (ADR 0017 §1), through
      the same domain-2 fold, not as a `table_hash` of its own: one 64-bit value carries every R
      table into either hash. Where that value sits among `gen_hash`'s other inputs is for
      `vx-gen`'s M2 implementation to state, with ADR 0017's owner;
    - an R table is fixed for a session (Q9): a new world takes it from the game's files, a load
      from the save (rule 48). A `SetConfig` on an R table is rejected (rule 45), a file reload
      that changes one is reported and not applied, and no conversion applies to one (rule 57).
      So the material tables' contribution to `build_rules_hash` and `gen_hash` never changes
      inside a running world, and a session references one content per R table, the one its
      header records (ADR 0024 §14's "every style version a session references").
      `build_rules_hash`'s other inputs are ADR 0024's: its §5 and §14 let `vx-build`'s
      simulation-relevant style data change within a session through `SetConfig`; that data is
      not material data, and this ADR does not govern it;
    - changing R content inside a session, with ADR 0024 §5's style versions, needs a new ADR
      (rule 59) that specifies the earlier contents' store, blob, hash coverage and release; the
      first R table's owner (rule 40) writes it if that table needs it.
28. **P, presentation tables:** read only by presentation (render, light, effects) and by lints
    (`material_lint`, vx-build's rule lint). Folded into `material_view_hash` only; hot-reloaded at
    a frame boundary; recorded in the presentation log (rule 51), never in the Command journal or
    a checkpoint; never read by S or R code paths. `vx-material` hands S and R tables out as a
    `SimTables` snapshot, which has no accessor for a P table, and P tables as `ViewTables`. The
    library code of every simulation crate other than `vx-material` takes only `SimTables` (ADR
    0002 §6 review; test 15); only its lint and test targets (tests, examples, tools) may take
    `ViewTables`. So `vx-build`'s rule lint, which checks AD-4's covers and separates pairs in the
    P `relations` table (rule 37), runs in such a target, never in the library code that realises
    elements. A P change leaves every simulation hash unchanged (AD-3).
29. A value that both simulation and presentation need lives in an S table, and presentation reads
    it there (rule 50). Cases named now: emitter intensity if `gameplay_light_level` reads it (ADR
    0023 §14), foliage passability (the character ADR) and the simulation's porosity (F7). The
    render record's `porosity` byte stays presentation-only.
30. Tables read by audio synthesis or propagation are S (Q7). ADR 0016 §1 makes the audio render a
    pure function of the event stream, the listener path and the tier configuration; with S tables
    that function also takes the set in force at each event's tick (rule 50). This amends ADR 0016
    §1 by addition.
31. S and R validation reads only S and R tables and the Commands. P tables and `material_lint`'s
    cross-class findings never decide whether a simulation change is accepted, so a replay accepts
    exactly what the live run accepted.

### 7. The M1 tables

32. Table ids 0x0001–0x7FFF are engine tables, assigned only by ADRs; 0x8000–0xFFFF are game tables,
    never used by the engine and bound by every rule here. A game crate registers codecs only for
    ids 0x8000–0xFFFF; registering another id is an error. A table id is never reused. Every table
    has a name that matches `[a-z][a-z0-9_]{0,62}` (1–63 ASCII bytes, no `.`, so a Command path
    splits unambiguously, rule 44), unique among the engine's and the game's tables and fixed with
    its id; registering a name that is already registered is an error. The M1 tables:

| Id | Name | Version | Class | Key kind | Row bytes |
|---|---|---|---|---|---|
| 0x0001 | `registry` | 1 | S | 0 `MaterialId` | 6 + n |
| 0x0002 | `classes` | 1 | S | 1 `PhysClassId` | 3 + n |
| 0x0003 | `render` | 1 | P | 0 `MaterialId` | 34 |
| 0x0004 | `relations` | 1 | P | 3 relation | 5 |

33. A `registry` row is `id` u16, `phys_class` u16, `role` u8, `name_len` u8 and `name` [u8; n]: 2 +
    2 + 1 + 1 + n = 6 + n B, so 7–69 B for n = 1–63 [DERIVED ADR 0025]. It is valid iff rules 3, 4,
    7 and 21 hold and its class is in `classes` of the set that results from the batch (rule 45).
    Rows are only added (rule 10).
34. A `classes` row is `id` u16, `name_len` u8 and `name`: 2 + 1 + n = 3 + n B, so 4–66 B. Rows are
    only added, and a name never changes.
35. A `render` row is `id` u16 and the 32 B record of 04 §6.2 = 34 B, laid out with no padding:

| Offset | Size | Field |
|---|---|---|
| 0 | 3 | `albedo_srgb` [u8; 3] |
| 3 | 1 | `albedo_var` u8 (rule 63) |
| 4 | 1 | `roughness` u8 |
| 5 | 1 | `metallic` u8 |
| 6 | 1 | `f0_or_ior` u8 |
| 7 | 1 | `flags` u8 |
| 8 | 6 | `emission`: 3 × binary16 bits, u16 each |
| 14 | 2 | `emission_temp_k` u16 |
| 16 | 1 | `translucency` u8 |
| 17 | 1 | `porosity` u8 |
| 18 | 1 | `noise.kind` u8 |
| 19 | 1 | `noise.scale_log2` i8 |
| 20 | 1 | `noise.octaves` u8 |
| 21 | 1 | `noise.amp_albedo` u8 |
| 22 | 1 | `noise.amp_normal` u8 |
| 23 | 1 | `noise.amp_rough` u8 |
| 24 | 1 | `weathering.moss` u8 |
| 25 | 1 | `weathering.dirt` u8 |
| 26 | 1 | `weathering.edge_wear` u8 |
| 27 | 1 | `weathering.rust` u8 |
| 28 | 3 | `weathering.fresh_tint` [u8; 3] |
| 31 | 1 | `weathering.fresh_tau_log2` u8 |

Sizes: 3 + 1 + 1 + 1 + 1 + 1 = 8; + 6 + 2 = 16; + 1 + 1 = 18; + 6 × 1 = 24; + 4 × 1 + 3 + 1 =
32 B [DERIVED ADR 0025]. In memory the record is `#[repr(C)]` with size 32 and alignment 2.

36. `flags` bits: 0 smooth, 1 foliage, 2 water, 3 glass, 4 emissive, 5 mossable, 6 rustable (04
    §6.2's order); bit 7 is reserved and 0. Each `emission` half is finite, non-negative and not −0;
    authoring converts f32 to binary16 by round to nearest, ties to even, in integer code, and a
    value above 65,504 (the largest finite binary16) is an error. The other bytes take any value at
    M1; what they mean beyond 04 §6.2 is the M5 render ADR's. The record has no texture, UV or
    asset-reference field (GX-10).
37. A `relations` row is `kind` u8, `a` u16 and `b` u16: 1 + 2 + 2 = 5 B. Kinds: 1 `covers(a, b)`: a
    is a finish and a < b; 2 `separates(a, b)`: a is a joint filler and a > b; 3 `before(a, b)`: a
    and b share a `phys_class` and a band, and a < b (AR-15). Kinds 0 and 4–255 are invalid. The
    kind, the order and the bands are checked on the table alone (rule 55; a band is `id >> 12`);
    that both ids are registered and that a `before` pair shares a class are cross-class findings
    (rules 31, 55). The table is lint input only: no simulation or render code reads it, and the
    LOD rule keeps reading ids (ADR 0020 §9).

### 8. Reserved tables, owners and deadlines

38. These engine table ids are reserved. Each owner defines its tables' version-1 layouts, keys and
    neutral defaults (rule 58) in its ADR, which amends this one, before the deadline. The fields
    listed are the ones the requests and sources name, not a design. An owner may use fewer or more
    ids inside its range; unused ids stay reserved.

| Ids | Content | Class | Owner | Deadline |
|---|---|---|---|---|
| 0x0010 | `phys`: `PhysMaterial` per class | S | ADR 0015's M4 revision, masonry ADR | M4 |
| 0x0011 | `pairs`: e(v) per class pair | S | ADR 0015's M4 revision with ADR 0016 | M4 |
| 0x0012–0x0013 | acoustic records (fact 5) | S | ADR 0016's M6 revision | M6 |
| 0x0014 | construction classes, η_tot(f) | S | ADR 0016's M6 revision | M6 |
| 0x0020–0x002F | F7 (AR-09), rule 40 | S, R | rule 40 | rule 40 |
| 0x0030–0x003F | F8 (AR-10, AR-14), rule 41 | P, S | rule 41 | rule 41 |

39. Fixed now for `phys` and `pairs`:
    - `phys` is keyed by `phys_class` (key kind 1) and stores `pattern` as rule 13's code; it has
      **no scalar restitution**. Restitution is e(v) in `pairs` only (key kind 2), read
      identically by physics and audio (G-EV); this closes ARCHITECTURE §5.4's restitution TODO
      and §11 item 8. `pairs` grows with classes, never with tint variants.
    - Contact friction is one value too: its coefficient μ (03 §6.2's `friction`, not the
      Mohr–Coulomb `mu` beside `cohesion`) lives in `phys` or in `pairs` (ADR 0015's M4 revision
      decides which), and physics and audio read the same f32 (G-EV); no acoustic table holds a
      second friction (rule 41).
    - Lookups by class and by class pair are O(1) on hot paths: `apply` builds a dense index for
      each class-keyed or pair-keyed table, with the layout and bytes its owner states (rule 42).
    - `phys`'s owner also states how changing a class's density in a running world meets the mass
      ledger (ADR 0015 §4, PH-1, PH-2).
40. F7 (AR-09), simulation fields, each due by the M4b+ track as AR-09 asks:
    - porosity and the wetting and drying rates: S; the weather, time of day and wetness ADR (its
      one wetness model, ADR 0024 §24); at M4b entry;
    - the fuel moisture response: S; ADR 0015's amendment (wetness raises ignition thresholds and
      cools, ADR 0024 §24); at M4 for the field model, before the fire toy (16b);
    - the char conversion table (combustible id to char id, ADR 0023 §7.1): S; ADR 0015's M4
      revision; M4, when the soot plane and char conversion start;
    - `ivy_host`: R (vx-build's ivy rule reads it to place static ivy, ADR 0024 §7 rule 13); ADR
      0024's owner, in the revision of ADR 0024 or the vx-build rule ADR that specifies rule 13;
      before 9c's first cut (static ivy) on the M4b+ track. Fields that ivy growth needs, if any,
      are the living-world processes ADR's, before 9c's growth (M9).
41. F8 (AR-10, AR-14), presentation and audio fields:
    - `debris_class` and its effect parameters: P; the cosmetic effects ADR; at the start of the
      M4b+ track;
    - the wetness darkening response: P; the weather, time of day and wetness ADR; at M4b entry;
      the wetness gloss response: P; the M5 render ADR; M5;
    - the soot response: P; ADR 0015's M4 revision (its fire writes the soot plane, ADR 0023
      §7.1) with the M5 render ADR for the look; at M4, when P4 first darkens soot (3e; reviewed
      at RV-1);
    - the greening response: P; the M5 render ADR; M5 (3f is full at M5);
    - sway stiffness and amplitude, the flowering flag: P; the vegetation ADR; M5 (B-VEG);
    - acoustic roughness: S (rule 30); ADR 0016's M6 revision; M6. Friction is not a field of its
      own here: it is rule 39's one μ;
    - AR-14's fields, all P and due at M5: foliage transmission (tint, strength) and its candidate
      chroma ramp (the M5 render ADR with the vegetation ADR); the dynamic snow channel's cover
      response by facing (the M5 render ADR with the weather ADR, ADR 0023 §10); a
      switchable-emitter flag for window glass and lanterns (the M5 render ADR). The flag is not
      `flags` bit 7, which stays reserved (rule 36); the lit state stays ADR 0023 §6 item 11's D
      function.

### 9. Bytes and memory

42. The CPU `phys_class` lookup is a dense array indexed by `MaterialId`: 65,536 × 2 B = 131,072 B
    (128 KiB) per set snapshot, built by `apply` [DERIVED ADR 0025]. Snapshots share unchanged
    tables by reference count, so a snapshot costs the tables it changes, plus a new lookup if
    `registry` changed.
    - **History bound** (rule 50). After a publication the history's entries hold at most 131
      snapshots: the newest, plus at most one per tick that retention keeps, which are the 65 ticks
      from L − 64 to L and the 65 ticks from N − 64 to N: 1 + 65 + 65 = 131. The first window holds
      the `to`s of the at most 64 queued epochs and the image slot's tick; the second holds the `to`
      of every epoch the epoch stash can hold and the tick of any waiting image a consumer can still
      be handed (a waiting image older than N − 64 is dropped in the same T9, rule 50; ADR 0021 §6
      rules 3 and 5); it can also hold ticks of a gap between the queue and the epoch stash,
      counted among its 65. Between publications the entries do not change, and the stash holds at
      most 64 snapshots, so the history holds at most 131 + 64 = 195 snapshots at any time. If each
      one changed `registry`, their lookups take 195 × 131,072 = 25,559,040 B (24.375 MiB)
      [DERIVED ADR 0025], plus the tables each one changed and what consumers hold (rule 50).
    - **Class indices** (rule 39): a dense index of a class-keyed table costs 2 B × (largest class
      id + 1), at most 65,536 × 2 = 131,072 B; a pair index over C densely numbered classes holds
      C(C + 1) ÷ 2 entries, so 256 classes give 32,896 entries, 65,792 B at 2 B each [DERIVED ADR
      0025]. Their layouts are their owners'.
    - Not measured. AR-17 asks ADR 0027 to budget these figures (§16).
43. The GPU render table (addressing decided at M3, bytes budgeted by ADR 0027): dense, 65,536 × 32
    B = 2,097,152 B (2 MiB); or a u16 index per id plus packed records, 65,536 × 2 + 32n = 131,072 +
    32n B for n materials, smaller than dense for every n < (2,097,152 − 131,072) ÷ 32 = 61,440
    [DERIVED ADR 0025]. Not measured.

### 10. How a table change reaches simulation state (AGENTS.md rule 4)

44. **Command.** An S change is `Command::SetConfig { path, value }` (ARCHITECTURE §6.5):
    - `path` is `material.<table name>.v<version>.<key>`, the table name as rule 32 constrains
      it, the key's fields joined by `.`, each in decimal with no sign and no leading zero, a pair
      key as `a.b` with a ≤ b (for example `material.registry.v1.4096`). Any other form is a
      decode error, and so is a path whose key differs from the key in the value;
    - `value` is the complete row as JSON under the named version's vx-reflect record: it names
      every field of the record (`FIELD_NAMES`), and vx-reflect's declared defaults are never used
      for a row (fact 10, rule 53);
    - a path that names a P or an R table is rejected (rules 27, 51). No Command deletes a row:
      `registry` and `classes` rows are never removed (rule 10), and a later table whose owner
      needs deletion defines it in its version;
    - a live Command, one that a VXP call, a tool or a file reload creates in the running
      session, names the version of its table in the set in force. Its creator refuses
      any other version before a Command exists (VXP's `config.set` answers `SCHEMA_VIOLATION`, a
      file reload reports it), so no journal holds one; the versions in force change only when a
      session starts (a new world or a load, rules 57, 58), so this check is exact. T1 meets an
      older version only in a journal written by an earlier build (a journal tail or a replay)
      and converts it (rules 45, 57); any other version that differs from the one in force is a
      decode error;
    - a VXP call, a tool or a file reload creates it, stamped for tick + 1 (ADR 0018 §5). A file
      reload diffs the new file content against the set in force and buffers each changed S row,
      the last reload winning per key. At the next tick boundary the buffer becomes one Command
      per key, in ascending (table id, key) order, stamped for the tick that starts there, and is
      emptied. A second reload before that boundary replaces a buffered row, or removes it if the
      row now equals the one in force, so one source never stages two rows for one key and the
      newest file content reaches the simulation; a reload after the boundary is emitted at the
      next one. A rejected batch (rule 45) is reported and not re-sent; only the file's next
      reload emits again;
    - the journal records it before effect (ADR 0017 §2) and keeps the JSON value exactly as
      received.
45. **Staging and validation, T1 of tick N.**
    - In (source, seq) order, T1 decodes each material Command's row into canonical bytes (rules
      17–21, 44) and stages it. A Command written for an older version of an S table (a journal
      tail or a replay, rule 57) is decoded with that version's record and converted by its
      declared conversion; a build without that codec or conversion fails the load, naming both
      versions.
    - At the end of T1, one atomic, pure `apply` computes the next set from the set in force and
      the staged rows, and validates the result as a whole: decode errors; two staged rows for one
      key, identical or not (rule 53's rule for files); a Command on a P or an R table; rules 4, 7,
      14, 21, 33 and 34, checked against the set after the batch (so a registry row and its new
      class may come in one tick); rule 10 and rule 34's fixed names, checked against the set in
      force (a staged `registry` or `classes` row that differs from the row in force for its key
      is rejected); and each owner ADR's rules.
    - If any check fails, every material row of tick N, from every source, is rejected, and the
      next set equals the set in force: atomicity is per tick. Each of those Commands gets the
      same deterministic error, `SCHEMA_VIOLATION` with `data.path` naming the offending rows.
      `vx-sim` records the rejection (tick, paths, rule) in the tick's diagnostics; VXP reports it
      to each requester after the tick (requests are served between ticks, ADR 0018 §5), and a
      file reload reports it in its log. VXP's `config.set` also checks a row against the set in
      force when the request arrives; that check is advisory, and T1 decides.
    - Re-sending a row identical to the one in force is a no-op.
    - A work meter counts the material rows staged and the lookups rebuilt per tick (ARCHITECTURE
      §6.6). Its cap, a `SimProfile` value, is TODO(threshold): B-TICK (M4) measures T1's material
      cost and sets it, and a batch over the cap is then rejected whole like an invalid one. Until
      then the meter records `used` with no cap. Not measured.
46. **Tick boundary.** The next set computed in T1 of tick N replaces the set in force at the start
    of tick N + 1; every step of tick N, T1 included, uses the set in force at its start (Q4). A
    Command that needs a new id (an edit that places it) is stamped for a later tick than the row
    that registers it; otherwise admission rejects it (rule 12).
47. **Hash lane.** T8 of tick N writes the `material_hash` of the set in force for tick N + 1 into a
    material lane (ADR 0018 §6: one lane per subsystem), so a divergence in material data is located
    to its tick.
48. **Checkpoints and saves.** A checkpoint holds the S and R tables in force for the tick that
    follows it, as a domain-0 set blob (rule 24). A save, a session header (ADR 0024 §14) and a
    replay header record `material_hash`; the first checkpoint of a session, or its header if it
    has none, holds the initial set blob. `vx-io` stores blobs as opaque bytes with their length
    and needs no `vx-material` edge; on load, `vx-sim` decodes the blob, recomputes the hash and
    fails on a mismatch with an error naming both hashes. M3b's session file (ADR 0024 §14)
    carries the same data in its `// STUB:` encoding. This amends ADR 0017 §1 and §3 and ADR 0024
    §14's session header by addition.
49. **Replay and start-up.** A replay needs the S and R tables of its start (from the start
    checkpoint or the header, rule 48) and the journal; it never reads the game's current material
    files for S or R tables. Its lanes are bit-identical at any worker count on one build and
    platform, and between the `x86-64-v3` and AVX-512 builds (ADR 0002 §7, R2); a replay on
    another OS is a DT-5 data point only (ADR 0019 L29). Start-up takes the S and R set first
    (from the save or the header for a load or a replay, from the game's files for a new world),
    then the P tables from the presentation log (a replay that reproduces captures, rule 51) or
    from the game's files. Whether P rows load never depends on the S set (rule 55).
50. **What presentation and audio read.** Presentation of epoch E(N) (render, light, effects) and
    the audio worker's conversion of tick N's events read the S tables in force during tick N, so
    they use the e(v), acoustic and physics values that physics used (G-EV). This is ADR 0021 §3's
    path "through `vx-material`" (fact 8).
    - **History.** `vx-material` keeps entries (line, first tick, last tick, `Arc` of an immutable
      `SimTables` snapshot), sorted by (line, first tick), behind a mutex that readers hold only to
      clone an `Arc`, and an atomic `known_through`: the last tick of the current line whose set
      the history holds. An entry's last tick is the tick before the next snapshot's first tick,
      whether or not that snapshot is still held (`known_through` for the newest entry), so every
      range stays exact when an entry is dropped. The line is ADR 0021 §6 rule 8's; until the
      first reset path adds it (M2's snapshot load), there is one line.
    - **Publication.** At T9 of tick N, before E(N) is published, `vx-sim` appends the snapshot in
      force from N + 1 to a producer-private stash if `apply` changed the set. If the stash is not
      empty, it takes the lock with `try_lock`, as it never waits during a tick (ADR 0021 §6 rule
      2's rule), and publishes the stash, in order; if the lock is held, the stash waits, and the
      next T9, `flush` or `settle` that gets the lock publishes it before that call publishes
      epochs. Once the stash is empty, `vx-sim` stores `known_through` = N + 1, N being the tick
      whose T9 runs (for `flush` and `settle`, the last finished tick); until then `known_through`
      stays below the first tick of the oldest snapshot stashed since the last publication.
    - **Stash cap.** The stash holds at most 64 snapshots, ADR 0021 §6 rule 3's stash count: a
      65th drops the stash's oldest snapshot, counted, and the ticks that snapshot covered then
      resolve to no entry. The producer drops published entries only in a publication, as a
      reader may hold the lock at any other time.
    - **Consumers.** A consumer that presents tick t, or converts its events, takes the `Arc` of
      the entry whose range holds t if t ≤ `known_through`; otherwise it keeps what it showed and
      tries again later, counted, as under consumer overload (ADR 0021 §6 rule 7). If t ≤
      `known_through` and no held entry holds t (its snapshot was dropped), the lookup returns
      `Dropped`, which the consumer handles as `Lagged`: it restarts from an image (ADR 0021 §6
      rule 7, C6), counted. It keeps the `Arc` it took as long as it keeps the epoch, transition,
      image or events that need it.
    - **Retention.** In each publication, after the stash is published, the history drops its own
      `Arc` of every snapshot that is not the newest and whose range holds no tick from L − 64 to L
      and none from N − 64 to N (N as under Publication). L is the newest `to` in the log's queue;
      while the queue is empty it is the tick of the slot's image: tick0 at the start (ADR 0021 §5
      item 1), or the tick of a line reset's image (Lines, below). `vx-sim` tracks L without the
      log's lock: after each `finish_tick`, `flush` or `settle` that leaves the producer's epoch
      stash empty (`stats().stash_epochs` = 0), L is the producer's `tick()`; after any other call
      it keeps its value. Consumers only clone `Arc`s (ADR 0021 §6 rule 1), so the queue and the
      slot change only in a call that leaves the epoch stash empty; the queue holds at most 64
      epochs, contiguous in ticks (ADR 0021 §6 rules 1 and 3), and the slot's image, while the queue
      continues it, has a tick from L − 64 to L (ADR 0021 §6 rule 5). So the first window holds the
      `to` of every queued epoch and the slot's tick. The second holds the `to` of every epoch the
      producer's epoch stash can hold and the tick of any waiting image a consumer can still be
      handed: a waiting image older than N − 64 is dropped in the same T9 (ADR 0021 §6
      rules 3 and 5).
    - **Gaps.** Retention is by covered tick, not by range. After an epoch stash drop (ADR 0021 §6
      rule 3), the gap between the queue and the epoch stash lies above L; its ticks that lie in
      N − 64 to N keep their snapshots, and rule 42's bound counts them there: a drop for bytes
      can leave the epoch stash with only its newest W = 8 epochs, so the gap can lie inside the
      window. Gap ticks below N − 64 do not by themselves keep a snapshot. Consumers' `Arc`s keep
      a dropped snapshot alive beyond that, as ADR 0021 §6 rule 4 counts what consumers hold. The
      bound is rule 42's.
    - **Lines.** A line reset (ADR 0021 §6 rule 8: a snapshot load, a replay rewind, a fork)
      clears the history and its stash, seeds the history with the loaded set at the new line's
      first tick and sets L to the tick of the image the reset publishes; a consumer never resolves
      a tick of one line against another line's entry.
51. **P changes** come from a file reload or VXP `config.set` on a P table and apply at the next
    frame boundary; they change no simulation state. They are presentation calls in ADR 0018 §5's
    sense, not Commands, and are recorded so that a session replays its look too (Q10):
    - **Presentation log.** The session file keeps, outside the Command journal, the checkpoints
      and every hash lane, the initial P set as a domain-1 blob (rule 24) and one record per
      applied P change: the presentation clock of the frame at which it applied (the shown
      transition's `to` and α as raw bits, ADR 0021 §7.3) and the changed tables' canonical bytes.
      `vx-io` (M2) stores it as opaque bytes; M3b's session file carries it in its `// STUB:`
      encoding.
    - **Replay.** A tool that reproduces captures re-applies each record at the first frame whose
      presentation clock is not earlier than the record's, so a capture at a given presentation
      time uses the live run's P tables when the presentation schedule is identical (ADR 0023
      §1.1).
    - **Captures.** Every capture and golden image records the `material_view_hash` it was
      rendered with; the golden and hero runners (M3) fail a capture whose `material_view_hash`
      differs from its golden's, naming both.
52. **What never influences ids or hashes:** hash-map or hash-set iteration (lookups by name use
    sorted vectors), file and directory order, JSON key order, float text or formatting (hashes
    cover raw bits), locale, wall-clock time and thread count. Ids come only from the data (rule 6).

### 11. Authoring, the JSON schema file and `material_lint`

53. Material data is authored as JSON files, each a list of tables with their rows as vx-reflect
    records; rows of one table may come from several files. A row names every field of its record;
    vx-reflect's declared defaults are never used for a table row (fact 10). The loader collects
    the rows, rejects duplicate keys (identical duplicates included), sorts by key and encodes
    (rules 17–21), so file order and key order never matter. An f32 is written as a decimal of at
    most 15 significant digits and reads as the correctly rounded f32 (fact 10); u8 fields are
    integers.
54. The JSON schema file is generated by vx-reflect from the records of the table versions in force,
    committed in `crates/vx-material/` (path in its README), and a test compares the generated
    schema with the committed file byte for byte. This closes ARCHITECTURE §5.4's TODO on the schema
    file.
55. `material_lint` names the rule and the ids of each finding, runs on every load and reload and
    in CI, and uses `vx_core::dmath` for any transcendental (ADR 0002 §6). Its M1 checks:
    - **P checks**, which reject a P load or reload as a whole (the P tables in use stay; at
      start-up the error names the rule and the start fails): decode and canonical-form errors
      (rule 20), duplicate keys (rule 53), `flags` bit 7 and the emission rules (rule 36), unique
      names, and each relation's kind, order and bands (rule 37).
    - **Cross-class findings**, which never reject anything: a registered id without a render row
      (drawn with the fallback record below, and counted); a render or relation row whose id is
      not registered (kept and inert: no voxel holds such an id, rule 12); a `before` pair whose
      ids do not share a `phys_class`. They read the registry of the newest snapshot in the
      history (rule 50) and run again after an S change. So one file that adds a material's
      registry and render rows works: the render row loads at the next frame boundary and is
      inert until the registry row is in force (rule 46).
    - **S checks**: role against band and names (rules 4, 21), as `apply` checks them, and that
      the default set v1 passes. The lint never rejects S or R data on its own (rule 31); `apply`
      decides (rule 45).
    - **The fallback render record** is 32 B with `albedo_srgb` = [255, 0, 255], `roughness` = 255
      and every other byte 0.
    - 04 §6.2's plausibility checks (albedo 0.02–0.9 [RECALLED r04], metal F0, energy
      conservation) and ADR 0023 §6 item 11's emitter-luminance check take their formulas,
      exemptions and tolerance from the M5 render ADR and run from M5, together with ADR 0023 §6
      item 11's helper that computes `emission` from colour and luminance (authoring code; no
      layout change).

### 12. Migration rule and load policy (ARCHITECTURE §5.4 TODO; ADR 0023 §8)

56. Ids are append-only: a `MaterialId`, a `PhysClassId` or a table id, once published (rule 6), is
    never renumbered or reused, in place or across versions. Renumbering content means registering
    a new id and changing the world's content, never editing a table.
57. **Versions.** A table's (id, version) layout never changes. A new version comes with an ADR
    that gives a total conversion from the previous version, row by row where the key kind is
    unchanged, or states that old data is rejected. A conversion keeps every value that the
    earlier version's readers used (new fields take the neutral values of rule 58), so a journal
    tail means what it meant; a change that cannot is "old data is rejected". Only S tables are
    converted: an R table is loaded at the version its save recorded, so `build_rules_hash` stays
    the recorded one; a build without that version's codec does not carry the recorded rules
    version and fails the load (rule 58; ADR 0024 §14). Conversion runs at load on the checkpoint's
    set, before the journal tail replays, and journaled Commands of the older version are converted
    as T1 decodes them (rule 45). After the tail a checkpoint is written at the load tick, and the
    session header records both `material_hash` values and the tick from which the conversion
    applied.
58. **Loading.**
    - A set with a table id or version that the build does not know is an error naming them.
    - A table that an older save lacks (one that a later ADR added) is materialised at load with
      the neutral rows its owning ADR declares (rule 38), before the journal tail replays; then, as
      for a conversion (rule 57), a checkpoint is written at the load tick and the session header
      records both `material_hash` values.
    - Otherwise the save's S and R set is authoritative: a load never reads the game's current S
      or R files, so a data change shipped at the same table versions does not reach an existing
      save by itself. A game may opt in to an update at load: after the tail, the loader diffs its
      current S files against the set in force and emits `SetConfig` Commands for the next tick
      (journaled, rule 44); rows that would change an immutable row (rule 10) are reported and
      skipped, never emitted, so they cannot fail the batch. R tables never update (rule 27).
    - Rules 57 and 58's load steps (conversion or materialisation before the journal tail, the
      checkpoint at the load tick, both `material_hash` values in the session header) amend ADR
      0017 §3 by addition, with rule 48.
59. A change to a frozen contract item of §15 needs a new ADR that records the rebuild cascade (ADR
    0003 §2 rule 4).

### 13. Content rules on ids (AR-12, AR-13, AR-15)

60. **Order.** ADR 0023 §8's order rule is met by the bands (rule 5) and, inside a band, by declared
    `covers` and `separates` pairs (rule 37), checked by `material_lint` (AD-4). Inside the finish
    band the same rule orders finishes over finishes (snow below plaster).
61. **Order among tint variants (AR-15).** A family may declare `before(a, b)` pairs. If B-LOD-MAT
    (M3) adopts a leaf-tint order (ADR 0023 §8 item 4), the default set registers new ids in that
    order and declares the pairs; no id is renumbered.
62. **At most 4 materials per brick (AR-12).** k is the number of distinct non-zero ids in an 8³
    brick: B8P's `palette_len` outside raw mode, 1 for a uniform brick, and more than 255 in raw
    mode, where `palette_len` is 0 (fact 11). Tint variants are distinct ids and count. k ≤ 4 is
    equivalent to index width code ≤ 2 (fact 11). It is a content rule of the default presets,
    never a codec limit: B8P stores any k, up to raw mode (ADR 0020 §3), and ADR 0023 §7's content
    rule 1 allows exceptions. vx-build's rule tests (M3b) and B-REP-MASONRY check it; the schema
    has no field for it.
63. **`albedo_var` (AR-13).** Byte 3 of the render record is the amplitude of the seed-derived
    per-voxel albedo offset of a LOD0 voxel, applied inside its piece's tint (ADR 0023 §7); 0 means
    no offset, and the amplitude never decreases as the byte grows. Its colour space, its
    byte-to-amplitude mapping, `material_seed`'s derivation and its amplitude at LOD k are the M5
    render ADR's, judged with B-LOD-POP. No byte changes.

### 14. Attribute planes (AR-11)

64. The attribute-plane block layout and the age saturation sweep are not material-table data: the
    planes are per-brick world state keyed by `BrickKey` (ADR 0005 §4, ARCHITECTURE §5.1). They are
    decided by an ADR that amends this one ("Attribute planes"), due at M4 entry, before the first
    plane is written, and verified by M4 gate (9): the planes persist exactly across a checkpoint
    round trip, with the sweep run at a tick beyond the wrap (ADR 0024 §22). Its inputs are ADR 0023
    §7.1 (fields and bits, one block per 8³ brick with eight 4³ cells, the age sweep) and ME-6 (at
    most 0.5 B per surface voxel [ALLOC ADR 0023]). It is written together with the superseding ADR
    that gives ADR 0021's attribute-plane delta part (freeze item F5) its layout; that part's tag,
    `0x50`, is ADR 0021 revision 7's (header). The lead commissions it at the M3 exit (ADR 0029
    L60). No table of this ADR depends on the plane layout.

### 15. Frozen at M1, extensions, and the default set v1

| Item | At M1 gate 5 | Rules | Owner of what is open |
|---|---|---|---|
| `MaterialId` alias, 0 = empty | frozen | 2, 3 | — |
| Bands, role codes, published ids | frozen | 3–6 | — |
| `PhysClassId`, `registry` and `classes` v1 (F1) | frozen | 7–12, 33, 34 | — |
| `FracturePattern` codes, `Masonry` = 5 (F3) | frozen (reserved) | 13, 14 | masonry ADR (M4) |
| Container, hashes, classes (F6) | frozen | 15–31 | a later ADR (in-session R) |
| `render` v1 layout | frozen | 35, 36 | M5 render ADR (meanings) |
| `relations` v1 | frozen | 37 | — |
| Change, tick, lane, checkpoint, history, log | frozen | 44–52 | vx-sim (M3b), vx-io (M2) |
| Authoring, lint, migration and load rules | frozen | 53–59 | M5 render ADR (checks from M5) |
| Content rules on ids | frozen | 60–63 | M5 render ADR, B-LOD-MAT (M3) |
| Reserved table ids | reserved | 38–41 | §8's owners |
| Attribute-plane layout (F5 part) | extension | 64 | "Attribute planes" ADR, M4 |

65. **Default material set v1.** `vx-material` ships a default set whose registry holds the 17
    fixture materials of fact 12 with band-correct ids: plaster and turf in the finish band, mortar
    in the joint band, the other 14 in the piece band, with tint variants (grass A and B; stone
    strata A to C) sharing one class per group.
    - Turf joins ADR 0023 §8's finishes (plaster, render, moss, snow): it is a 1-voxel skin over
      dirt, the case ADR 0023 §8 item 3 measured, and a natural cover like moss and snow, so its
      id is below dirt's.
    - ADR 0023 §8's rule does not order pebble against dirt or the flower against the grass
      blades, because none of them is a finish or a joint filler; the crate's README records the
      order chosen, and B-LOD-MAT (M3) may add a rule.
    - The exact ids are data, chosen by the implementer under rules 3–6 and listed in the README.
66. **Fixtures.** `vx-fixtures` takes its ids from the default set v1 by M1 gate 5 (the deadline its
    `// STUB:` names), through the dependency edge `vx-fixtures` → `vx-material`, with no
    duplicated constants (ADR 0029 L58). This changes every fixture `content_hash` golden. The
    remap is injective, and the reasoning (not a measurement; B-REP-1's re-run checks it) is:
    - the generators pick materials from constant tables and never feed an id into a random stream
      (fact 12), so every voxel's material changes by the same injective map and no occupancy
      changes;
    - payload length depends on occupancy, fullness and the number of distinct materials, never on
      id values (fact 11), and an injective map keeps the number of distinct ids per brick, so each
      brick's payload length, its materials-per-brick count and whether it is raw, uniform or
      empty stay;
    - B-ID-1's harness edits with material-independent carves (`MatFilter::Any`) and reads no
      material id [READ crates/vx-raycast/examples/m1_stage_c/ids.rs].

    So B-REP-1's bytes, its materials-per-brick histograms, its raw-mode count and B-ID-1's counts
    stay unchanged at LOD 0, the window B-0009 measures (ADR 0026 L44). B-REP-1's re-run (ADR 0026
    Follow-ups) checks this equality; it is filed in the `vx-material` implementation's benchmark
    record, compared with B-0009 row by row (ADR 0029 L59). W-LIT's voxeliser keeps the smallest
    id where shells meet (fact 2), and the remap changes the order of some id pairs, so W-LIT
    content can change, and B-REP-LIT (B-0011's scenes and any interior scene filed by then) is
    re-measured in the same record, not only compared.

### 16. Answers to the amendment requests

| Request | Answer | Where |
|---|---|---|
| AR-06 (F1) | accepted | rules 7–12, 33, 42 |
| AR-07 (F3) | accepted | rules 13, 14 |
| AR-08 (F6) | accepted with a stated change: P tables fold into a third hash | §5, §6 |
| AR-09 (F7) | accepted with a stated change: owners' ADRs give the layouts | rules 38, 40 |
| AR-10 (F8) | accepted with a stated change: owners' ADRs; audio is S; one μ | rules 38, 39, 41 |
| AR-11 | accepted with a stated change: an amending ADR by M4 | rule 64 |
| AR-12 | accepted | rules 3–6, 9, 37, 60, 62 |
| AR-13 | accepted | rule 63 |
| AR-14 | accepted | rule 41 |
| AR-15 | accepted | rules 37, 61 |

The stated changes:

- AR-08 asked for a hash folded into `build_rules_hash` or the material hash. P tables fold into
  neither but into `material_view_hash`, so a look change never changes a simulation hash (Q3,
  AD-3). S tables fold into `material_hash`; R tables, the inputs of realisation or generation,
  fold into both and are fixed per session (rule 27, Q9).
- AR-09 and AR-10 are met by reserved ids and an owner and a deadline per field (rules 40, 41):
  the layouts come from those owners' ADRs (the weather ADR, ADR 0015, ADR 0024's owner, the
  living-world processes ADR, the cosmetic effects ADR, the vegetation ADR, the M5 render ADR, ADR
  0016), which amend this one, not from this ADR alone. Every F7 field is due by the M4b+ track
  as AR-09 asks, `ivy_host` before static ivy (9c's first cut). AR-10's acoustic roughness is S,
  not presentation (rule 30), and its friction is not a field of its own: physics and audio share
  one μ, as they share e(v) (rule 39).
- AR-11's layout comes from an ADR amending this one by M4, because this ADR freezes at M1 gate 5
  and the layout's inputs (ME-6's scenes, the wetness model) come later.
- AR-14 is met as asked: its fields go to the F8 range, and `flags` bit 7 stays reserved.

No request is declined.

**New request AR-17, to ADR 0027** (in preparation; deadline the M1 exit; not a freeze item):
include §9's figures in the budgets: the 128 KiB `phys_class` lookup per set snapshot, the
history's bound (at most 195 snapshots, 131 in its entries after a publication and 64 in its
stash: 25,559,040 B of lookups; revision 3), the class indices (rule 42) and the GPU render
table's two candidates (2 MiB dense, or 131,072 + 32n B); the dense-or-indexed choice stays M3's.
If ADR 0027 declines, the header's fallback applies.

## Consequences

**Positive**

- Tint variants cost one registry row and one 32 B render row each, with no physics, pair or
  acoustic row and no pair-table growth (F1).
- The id order that ADR 0020 §9's tie rule needs is met without renumbering; cross-band pairs hold
  by construction.
- Extensions add tables without touching frozen layouts or the hashes of sets that lack them.
- Look changes never touch simulation hashes (AD-3); simulation changes are journaled, applied at
  one tick boundary and located by the material lane; presentation and audio read the values physics
  used (G-EV), also for epochs held beyond the log's retention.
- A session replays its look as well as its simulation (rule 51).
- ARCHITECTURE §5.4's TODOs on restitution, the schema file and the migration rule are closed.

**Negative**

- Two crates declare the `MaterialId` alias; a change must change both (rule 2).
- 128 KiB per set snapshot for the dense lookup; the history can hold 24.375 MiB of lookups (195
  snapshots) if the registry changes every tick, plus the tables each snapshot changed and what
  consumers hold (rules 42, 50); not measured.
- `PhysMaterial` is not frozen at M1: M4 adds tables to a contract crate, and ADR 0015's M4 revision
  records that cascade.
- R tables are fixed per session (rule 27): a material change that realisation reads needs a new
  session, and changing one inside a session needs a new ADR.
- One bad row rejects every material row of its tick, from every source (rule 45); an edit that
  places a new id waits one tick after its registration (rule 46).
- A save keeps its S set unless the game opts in to an update at load (rule 58).
- The fixture ids change, so every fixture `content_hash` golden changes, and B-REP-LIT is
  re-measured (rule 66).
- `vx-sim`, `vx-rigid` and `vx-character` gain an edge to a contract crate (Cascade).

**Goal rows (ARCHITECTURE §1)**

- G-G3 (no textures or UVs): the render record and the schema have no texture, UV or asset field
  (rule 36); GX-10's schema test can run at M1. GX-10's "0 lint failures" on 04's checks can be
  judged only from M5, when rule 55's deferred checks start.
- G-D4 (material-specific fracture): the pattern codes are frozen with `Masonry` reserved (rules 13,
  14); grain and the other fields come with `phys` at M4 (rule 39). G-D4 still has no criterion
  (ACCEPTANCE §5, assigned to M4); this ADR adds none.
- G-A3 (procedural materials): JSON tables with a committed generated schema and `material_lint`
  (§11).
- G-A5 (hot reload): P tables reload at a frame boundary, S tables through journaled `SetConfig` at
  a tick boundary, R tables only between sessions (§10, rule 27). No criterion measures material
  reload latency (AI-3 and AI-4 cover shaders and Rust); not measured, none added.

**Cascade (README rule 5).** Now: none; `vx-material` is new and nothing depends on it (fact 13).
After the freeze: its planned dependents and theirs. They are fact 13's, with the edges this ADR's
rules need, which ARCHITECTURE §3 must list (ADR 0019 L3): `vx-sim` (rules 45–51), `vx-rigid`
(friction and e(v), rule 39) and `vx-character` (foliage passability, rule 29, if the character ADR
keeps it in a material table). `vx-io` stores opaque blobs and needs no edge (rule 48). The cost of
each cascade is not measured in this workspace.

**Follow-ups**

| What | Owner | Deadline |
|---|---|---|
| Implement §1–§13 with the tests of "Verifying this ADR"; README | `vx-material` | M1 gate 5 |
| The compile-time `u16` check of the alias (rule 2) | `vx-voxel` | M1 gate 5 |
| Default set v1; fixtures on it through the edge to `vx-material` (L58); goldens (rules 65, 66) | `vx-fixtures` | M1 gate 5 |
| B-REP-1 re-run (equality expected) and B-REP-LIT re-measured, in the `vx-material` record (rule 66; L59) | `vx-material` implementer, with the stage C harness | M1 exit |
| F5's tag `0x50`; ADR 0021 §3's sentence (rule 50): both in it | ADR 0021 revision 7 | M1 gate 5 |
| §9's figures in the budgets (AR-17) | ADR 0027 | M1 exit |
| Rules 45–51 in the tick: staging, meter, lane, history, log | `vx-sim` stage 0 | M3b |
| Rules 48 and 51 in journals, checkpoints, headers, session files | `vx-io` | M2; sandbox M4b |
| Golden and hero runners refuse a `material_view_hash` mismatch (rule 51) | `vx-test` | M3 |
| Admission rejects unregistered ids; `vx-gen`'s id check (rule 12) | `vx-world`, `vx-gen` | M2 |
| `phys` and `pairs`, μ and the class indices (rule 39) | ADR 0015's M4 revision | M4 |
| The material work meter's cap (rule 45) | B-TICK | M4 |
| Acoustic tables, construction classes, acoustic roughness | ADR 0016's M6 revision | M6 |
| F7 tables (rule 40) | owners in rule 40 | M4 to the M4b+ track |
| F8 tables and AR-14 (rule 41) | owners in rule 41 | M4 to M6 |
| Attribute planes (rule 64) | commissioned by the lead at the M3 exit (ADR 0029 L60) | M4 entry |
| `albedo_var` mapping and LOD k; 04's checks; emitter tolerance | M5 render ADR | M5 |
| `before` pairs if B-LOD-MAT adopts a leaf-tint order (rule 61) | M3 owner of B-LOD-MAT | M3 |
| k ≤ 4 in vx-build's rule tests (rule 62) | `vx-build` | M3b |
| Pointers to this ADR in ADR 0023 (§7.1, §8) and ADR 0024 (§22); ADR 0024 §24's row (AR-18, L60) | their owners | next revisions |

The last row's pointers are: ADR 0023 §7.1's "layout in ADR 0025" becomes the "Attribute planes"
ADR (rule 64), and §8 item 3's "ARCHITECTURE §5.4's migration rule (TODO there)" becomes this
ADR's §12; ADR 0024 §22's gate (5) names this ADR among the frozen contracts, and its §24 gains a
row for the "Attribute planes" ADR (deadline M4 entry, verified by M4 gate (9)), blocking 3c, 3d,
3e, 3f, 9e, 16a and 16b, the sub-features of §23.2 that use the planes. ADR 0029 L60 files that
row as amendment request AR-18 to ADR 0024 in the ADR README.

## Verifying this ADR

**Contract tests for M1 gate 5** (each fails if its rule is broken):

1. `phys_class`: every id of the default set returns its class; id 0 returns 0; a registry row whose
   class is not in `classes` is rejected, and one whose class arrives in the same batch is
   accepted; changing a registered id's role, class or name is rejected and an identical re-send is
   a no-op; the alias is `u16` at compile time (rules 2, 7–11, 33).
2. `FracturePattern`: codes 0–5 round-trip, `Masonry` is 5, codes 6–255 are rejected, and an
   exhaustive `match` pins exactly six variants; a row of a test table whose pattern field holds 5
   is rejected by `apply` and by load (rules 13, 14).
3. Bands: `band()` against rule 3's table for all 65,536 values; a role that differs from its band
   is a decode error (rule 4).
4. Render record: size 32, alignment 2, every offset of rule 35 by a golden byte vector of a record
   with distinct field values; `flags` bit 7 and invalid emission halves rejected; the
   f32-to-binary16 conversion against a simple reference over all 2³² f32 bit patterns, as an
   ignored test like vx-reflect's exhaustive tests; the fallback record's bytes (rules 35, 36, 55).
5. Container: golden bytes of each M1 table's header and of one row per table; mutations of valid
   bytes (unsorted rows, a duplicate key, a non-zero reserved byte, a trailing byte, wrong counts,
   an S f32 that is NaN, −0.0 or subnormal in a test table) are rejected; encoding a decoded table
   gives its bytes back; a set with table id 0, with two versions of one id, or with a table id or
   version the build does not know is rejected; a game codec for an id below 0x8000 is refused
   (rules 15–21, 32, 58).
6. Hashes: golden `material_hash`, `material_view_hash` and domain-2 fold (t = 0, 7 bytes) of the
   default set v1, equal on the `x86-64-v3` and AVX-512 builds, and recomputed by a reference that
   concatenates the bytes of rules 22 and 23 by hand (rules 22, 23; ADR 0002 §7).
7. Set blobs: golden domain-0 and domain-1 blobs of the default set v1; mutations (unsorted or
   repeated table ids, a table of the wrong class for its domain, domain 2, a wrong t, a trailing
   byte) are rejected; encoding a decoded blob gives its bytes back (rule 24).
8. Order independence: the default set's JSON with files, rows and object keys shuffled, and f32
   values rewritten as other decimals of the same f32, gives identical bytes and hashes; duplicate
   keys across files, identical ones included, and a row that omits a field are rejected (rules
   52, 53).
9. `apply`: one invalid row in a batch rejects the whole batch and leaves the set unchanged; the
   same batch applied twice gives the same set and hashes; two rows for one key in one batch, from
   one source or two, reject the batch; a Command on a P or an R table is rejected; a staged
   `registry` row that differs from the row in force is rejected, also when its new class comes in
   the same batch; the meter counts rows and lookups. The file-reload buffer: two reloads before
   one tick boundary that change one key give one row, the later one; a reload that restores the
   row in force removes the buffered row; rows come out in ascending (table id, key) order (rules
   10, 27, 44, 45).
10. Paths: canonical paths decode; a leading zero, a sign, hex, a > b in a pair key, an unknown
    table or version, a P table, and a path key that differs from the value's are rejected;
    registering a table name that contains `.`, or one already registered, is refused (rules 32,
    44).
11. Schema file: generated equals committed; a test walks the schema and finds no texture, UV or
    asset field (rule 54, GX-10).
12. `material_lint`: every check of rule 55 has a failing and a passing case; a P load with a
    render row for an unregistered id loads, with a finding; a registered id without a render row
    is drawn with the fallback record, with a finding; a P load with a P-check error is rejected as
    a whole and the P tables in use stay; the default set passes.
13. Append-only: the crate commits the registry of every released default set (v1 now); a test
    checks that the current default set holds every committed row unchanged (rules 10, 56).
14. Snapshot history in isolation: an entry is found for every tick of its range; a tick above
    `known_through` is not resolved; a dropped entry stays alive while a consumer holds its `Arc`;
    a tick whose snapshot was dropped returns `Dropped`, also between two held entries; retention
    keeps the newest snapshot and exactly those whose ranges hold a tick it is given (L − 64 to L,
    N − 64 to N), so the ticks of a queue and epoch-stash gap keep their snapshots while they lie
    in N − 64 to N and below it do not by themselves keep one, and at most 131 remain; a reset
    clears the history and seeds it (rules 42, 50; the tick use and the stash are M3b's).
15. ADR 0002 §6 and rule 28: review only at M1, because no `clippy.toml` exists at `8eeb0e0`
    (ADR 0002's follow-up is open; when it lands it covers `vx-material`); a `compile_fail` doc
    test shows that `SimTables` has no accessor for a P table.

**Later milestones**, each with the milestone that runs it:

- M2: `vx-world`'s admission rejects an `EditOp` that writes an unregistered id, and `vx-gen`'s
  world-creation check rejects a program that can emit one (rule 12); S and R tables survive a
  checkpoint round trip exactly, and loading with a mismatched `material_hash` fails with both
  hashes named (rule 48, B-PERSIST-1); a save that lacks a table loads with its neutral rows, a
  checkpoint and both hashes recorded, and a save loads unchanged after the game's S files change,
  and with the opt-in update emits only the allowed rows (rule 58).
- M3: the golden and hero runners record `material_view_hash` and fail a mismatch (rule 51); the
  fallback record is drawn and counted (rule 55).
- M3b (`vx-sim` stage 0): a row sent for tick N is in force at N + 1 and changes the material lane
  at T8 of N (rules 46, 47); an edit that places an id in the tick of its registration is rejected
  (rule 46); a replay at 1, 2 and 4 workers, and on the AVX-512 build, gives identical lanes (rule
  49); a P change leaves every lane unchanged (AD-3), and the presentation log reproduces a
  capture in a replay (rule 51); one file reload that adds a material's registry and render rows
  shows it, without the fallback record, from the first presented tick at which it is registered
  (rule 55); a consumer that holds an epoch beyond the log's retention still reads its tick's set,
  and a stashed snapshot holds back the epochs that need it (rule 50); the snapshot stash holds at
  most 64 snapshots, and a tick whose snapshot it dropped resolves to `Dropped` (rule 50); `vx-sim`
  sets L from the producer's `tick()` and `stats().stash_epochs` alone, and on random schedules of
  lock holds every queued epoch's `to` and the slot's tick lie in L − 64 to L (rule 50); a live
  path that names a version other than the one in force is refused by its creator (rule 44); the
  work meter reports (rule 45).
- M4: `vx-struct`'s integration meets no code 5 until the masonry ADR (rule 14); B-TICK sets the
  meter's cap (rule 45).
- The first version 2 of any table: a journal tail of version 1 replays through the declared
  conversion, or fails naming both versions (rules 45, 57).

**Checks run for revision 2** (2026-12-16): the arithmetic of rules 3, 17, 23, 24, 33, 34, 35, 37,
42, 43 and 65 recomputed by a Python script that asserts each sum and product written here
(`python3 -I check_0025_arith.py` in the author's scratch folder, not committed; all assertions
pass); the facts tagged READ re-read at `8eeb0e0`, and ADR 0021 revision 7's at `9788357`; prose
and table lines at most 100 characters; relative links resolve; `git diff --check` and `cargo fmt
--all -- --check` pass. No benchmark was run for this ADR. M1 gate 5 needs an independent
verification of this text against its sources and of the implementation against the tests above
(AGENTS.md rule 8).

**Checks run for revision 3** (2026-12-16): rule 42's new figures recomputed by a Python script
that asserts 1 + 64 + 1 + 65 = 131, 131 + 64 = 195, 195 × 131,072 = 25,559,040 and 25,559,040 ÷
1,048,576 = 24.375 (`python3 -I check_0025_r3_arith.py` in the integrator's scratch folder, not
committed; all pass); ADR 0021 §6 rules 2, 3, 5, 7 and 8 and ADR 0024 §5 and §14 re-read on the
integration branch at `300424a`; rules keep their numbers (1–66, no gap); prose lines at most 100
characters; relative links resolve; `git diff --check` and `cargo fmt --all -- --check` pass. No
benchmark was run.

**Checks run for revision 4** (2026-12-16): rules 42 and 50 checked against ADR 0021 §6 rules 2, 3
and 5 by a Python model of the epoch queue, the epoch stash (drops for count and for bytes, W = 8),
the image slot and the waiting image (R-1 included), and the snapshot history with its stash,
publication and retention (`python3 -I check_0025_r4_history.py` in the integrator's scratch folder,
not committed). In 400 seeded runs of 1,500 ticks each: at most 131 entries after a publication (131
reached) and at most 195 snapshots at any time; gap ticks inside N − 64 to N keep their snapshots,
and a snapshot that covers gap ticks below N − 64 and no tick retention is given is dropped (both
occur); every waiting image older than N − 64 at a T9's retention is dropped in that T9 (20 cases);
every tick a consumer can still be handed resolves to a held entry unless the snapshot stash dropped
its snapshot. Rules keep their numbers (1–66, no gap); prose lines at most 100 characters; relative
links resolve; `git diff --check` and `cargo fmt --all -- --check` pass. No benchmark was run.

**Checks run for revision 5** (2026-12-16): rule 50's L checked against `vx-epoch` itself, by a
temporary in-crate test at `b0ec6f5` (not committed): `review_log_reference.rs`'s random schedules
(ticks, lock holds at T9 and at `flush`, failed image puts, pauses, settles, image requests and
pulls by three consumers; random retention limits, and M1's with probability 0.15 per run), with L
set as rule 50 says after every step. In 400 runs of 1,500 steps each, at every check `retained()`'s
newest `to` equals L and its oldest `from` is at least L − `max_epochs`, the queue is empty only
while L = tick0, and `slot_tick()` lies in L − `max_epochs` to L; both lower bounds are reached
(314,981 and 39,320 checks), and, with the queue not empty, L trails the producer's tick in 184,282
checks, by more than `max_epochs` in 12,103. Rules 42 and 50 re-checked with revision 4's Python
model, changed to retain L − 64 to L in place of the queue's `to`s and the slot's tick
(`python3 -I check_0025_r5_history.py` in the integrator's scratch folder, not committed). In 400
seeded runs of 1,500 ticks each: at every retention the queue's `to`s and the slot's tick lie in
L − 64 to L; at most 131 entries after a publication (131 reached, with the two windows disjoint at
23,542 retentions) and at most 140 snapshots at any time (the bound is 195); gap ticks inside N − 64
to N keep their snapshots, and a snapshot that covers gap ticks below N − 64 and no tick retention
is given is dropped (both occur); every waiting image older than N − 64 at a T9's retention is
dropped in that T9 (20 cases); every tick a consumer can still be handed resolves to a held entry
unless the snapshot stash dropped its snapshot. Rules keep their numbers (1–66, no gap); prose lines
at most 100 characters; relative links resolve; `git diff --check` and `cargo fmt --all -- --check`
pass. No benchmark was run.

## Open items (for the lead or the owner)

Items 1, 3, 4 and 5, and item 2 in part, are ruled by [ADR 0029](0029-lead-rulings-round-5.md)
(L56–L60); the rest stay open.

1. Gate 5 with `PhysMaterial` reserved, not frozen (Q5): the lead confirms that this meets "the
   freeze items frozen or listed as versioned extensions with their owners".
   *Ruled: ADR 0029 L56.* Gate 5 is met for `PhysMaterial` with the table reserved, not frozen:
   its table id, key and fracture pattern codes are fixed and there is no scalar restitution
   (rules 13, 38, 39); its fields belong to ADR 0015's M4 revision. The quoted words are ADR 0024
   §22's form of gate 5, not ACCEPTANCE's or SYN §6's; L56 rules on that wording.
2. Amendments by addition of other ADRs: ADR 0016 §1 (rule 30: the audio render also takes the S
   set at each event's tick); ADR 0017 §1 and §3 (rules 48, 57 and 58); ADR 0018 §3 and §6 (rules
   45–47); ADR 0018 §5, read so that a P change is a presentation call recorded in the
   presentation log, not a Command (rule 51); ADR 0024 §14 (rules 27, 48: the material set and
   `material_hash` in the session header, R tables fixed per session). The lead accepts them or
   rules otherwise; the README index rows record them.
   *Ruled in part: ADR 0029 L57.* The amendments of ADR 0017 (§1, §3: rules 48, 57, 58) and ADR
   0018 (§3, §6: rules 45–47; §5 read by rule 51) are accepted as amendments by addition; ADR
   0017's and ADR 0018's decisions stand, and each has one pointer bullet in its "Supersedes /
   Related". ADR 0016 §1 (rule 30) and ADR 0024 §14 (rules 27, 48) are not ruled in round 5 and
   stay open.
3. The edge `vx-fixtures → vx-material` (L3 test support to L1) for rule 66, or local constants
   checked against the default set by a test.
   *Ruled: ADR 0029 L58.* The edge (downward, allowed by ADR 0003 and ADR 0026 L50), added when
   `vx-material` is implemented; no duplicated constants. Until then `vx-fixtures`' material ids
   stay `// STUB:`.
4. Whether B-REP-1's re-run with equal results closes ADR 0026's follow-up as recorded in B-0009, or
   needs a new record.
   *Ruled: ADR 0029 L59.* A new record: the re-run is filed in the `vx-material` implementation's
   benchmark record with a row-by-row comparison against B-0009; equal results close ADR 0026's
   follow-up, and B-0009 gets a pointer line only. B-REP-LIT is re-measured in the same record.
5. The "Attribute planes" ADR (rule 64) has no row in ADR 0024 §24 yet (Follow-ups, last row); the
   lead names its author, or this ADR's owner writes it.
   *Ruled: ADR 0029 L60.* The lead commissions it at the M3 exit (rule 64); the missing row is
   amendment request AR-18 to ADR 0024 in the ADR README.
6. Material R tables fixed per session (Q9, rule 27) narrow ADR 0024 §5's style versions for
   material data: the lead confirms, or asks for the in-session mechanism before the first R
   table (`ivy_host`, rule 40). Open: not ruled in round 5.
7. The edges `vx-sim`, `vx-rigid` and `vx-character` → `vx-material` in ARCHITECTURE §3 (ADR 0019
   L3), proposed with revision 2. Open: not ruled in round 5; ARCHITECTURE §3 lists them as
   planned edges since this ADR's integration.

## Supersedes / Related

- Supersedes nothing. Amends by addition (Open items 2): ADR 0016 §1 (rule 30); ADR 0017 §1 and §3
  (material tables and `material_hash` in saves, session and replay headers and checkpoints, and
  the load steps of conversion and materialisation, rules 48, 57, 58); ADR 0018 §3 and §6 (T1
  staging and the material lane, rules 45–47) and §5's reading (rule 51); ADR 0024 §14 (the
  session header and R tables fixed per session, rules 27, 48). ADR 0029 L57 accepts those of
  ADR 0017 and ADR 0018 as amendments by addition, with a pointer in each. Closes ARCHITECTURE
  §5.4's TODOs on restitution, the schema file and the migration rule, and §11 item 8.
- Related: [ADR 0002](0002-determinism-contract.md),
  [ADR 0003](0003-workspace-layering-and-dependency-policy.md),
  [ADR 0005](0005-voxel-format-b8p.md),
  [ADR 0015](0015-physics-and-destruction-architecture.md),
  [ADR 0016](0016-audio-architecture.md),
  [ADR 0017](0017-persistence-seed-journal-checkpoints.md),
  [ADR 0018](0018-engine-runtime-jobs-tick-entities-vxp.md),
  [ADR 0019](0019-lead-rulings-on-open-items.md) (L3, L29),
  [ADR 0020](0020-m1-voxel-contract-details.md) (§3, §8, §9),
  [ADR 0021](0021-presentation-epoch-record-and-retention.md) (§3, §6, §7.3),
  [ADR 0023](0023-art-direction.md) (§1.1, §7, §7.1, §8, §10, §14),
  [ADR 0024](0024-flagship-demo-sandbox.md) (§5–§7, §10, §14, §22–§24),
  [ADR 0026](0026-lead-rulings-round-3.md) (L43, L44, Follow-ups), ADR 0027 (in preparation),
  [ADR 0029](0029-lead-rulings-round-5.md) (L56–L60, the rulings on Open items 1, 3, 4 and 5
  and part of item 2);
  [ARCHITECTURE §5.4](../ARCHITECTURE.md), [ACCEPTANCE](../ACCEPTANCE.md) (AD-3, AD-4, GX-10,
  ME-6), [the README's amendment requests](README.md).

## Revision history

- **Revision 1 (2026-12-16):** first text. Answers AR-06 to AR-15; F1, F3 and F6 frozen at M1
  gate 5; the F7 and F8 tables reserved with owners; closes ARCHITECTURE §5.4's TODOs on
  restitution, the schema file and the migration rule. Checks run: the arithmetic of rules 3–43
  recomputed by hand (this line said "of 'Verifying this ADR'", which disagreed with that
  revision's "Checks run"; corrected in revision 2); prose lines at most 100 characters; relative
  links resolve; `git diff --check 8eeb0e0` and `cargo fmt --all -- --check` pass. Not
  independently verified.
- **Revision 2 (2026-12-16):** resolves two independent reviews of revision 1, "contract"
  (CONTRACT-01 to CONTRACT-17) and "runtime" (RUNTIME-01 to RUNTIME-15). Every finding holds and is
  applied, except two parts, rejected with evidence: CONTRACT-14's request to ADR 0021 revision 7
  (it exists at `9788357` and already does what the request would ask, header), and CONTRACT-16's
  optional `before` pairs in ACCEPTANCE AD-4 (they exist only if B-LOD-MAT adopts a leaf-tint
  order, rule 61; AD-4 gains them with that M3 decision). Changes:
  - determinism scope includes the AVX-512 build (fact 6, rule 49, test 6; CONTRACT-02);
  - R tables defined as inputs of realisation or generation, fixed per session, never converted;
    S reads by realisation only to validate or through captured inputs; no retained R contents
    (Q3, Q9, rules 26, 27, 48, 57; CONTRACT-03, CONTRACT-04, CONTRACT-05, RUNTIME-02);
  - the presentation log, and runners that refuse a `material_view_hash` mismatch (Q10, rule 51;
    CONTRACT-06, RUNTIME-08);
  - the snapshot history with consumer-held `Arc`s, `known_through`, a stash, lines and a bound
    (rules 42, 50; CONTRACT-09, RUNTIME-05);
  - `material_lint` split into rejecting P checks and cross-class findings, with a fallback render
    record and the start-up order (rules 37, 49, 55; CONTRACT-08, RUNTIME-01);
  - versioned Command paths, complete rows, no deletion, P and R paths rejected, one row per key
    per tick, validation after the batch, error delivery, per-tick atomicity, a work meter (rules
    44–46; CONTRACT-10, RUNTIME-03, RUNTIME-04, RUNTIME-09, RUNTIME-10);
  - code 5 rejected by `apply` (rule 14; CONTRACT-10);
  - the load policy, materialised neutral rows, the opt-in update, and conversion rules (rules
    57, 58; CONTRACT-15, RUNTIME-03, RUNTIME-06);
  - owners and deadlines of `ivy_host`, the soot, greening, fuel moisture and snow responses, and
    one μ shared by physics and audio (rules 39–41, §16, Follow-ups; CONTRACT-01, CONTRACT-13,
    RUNTIME-11);
  - crate edges and the cascade list (fact 13, rule 48, Consequences; CONTRACT-07);
  - amendments of ADR 0016 §1 and ADR 0024 §14 listed (rules 30, 48, Open items 2, Supersedes;
    CONTRACT-12);
  - AR-17 filed to ADR 0027 with a fallback; ADR 0021 revision 7 cited; a default author for the
    "Attribute planes" ADR (header, rule 64, §16; CONTRACT-14, RUNTIME-14);
  - turf in the finish band (fact 12, rule 65; CONTRACT-11);
  - "published" defined (rule 6; RUNTIME-12); O(1) class indices and their bytes (rules 39, 42;
    RUNTIME-13); k in raw mode, little-endian domain hashes and blobs, the domain-2 golden, AR-12's
    rules and GX-10's M5 start (rules 23, 24, 62, test 6, §16, Consequences; CONTRACT-17);
  - fifteen M1 contract tests and named later checks (Verifying; RUNTIME-07); rule 66's reasoning
    spelled out and the arithmetic check's command named (RUNTIME-15);
  - the proposed living-doc edits corrected (CONTRACT-16): both renumbering texts agree, "frozen
    at M1 gate 5", the planes' blocked features, ARCHITECTURE §11's introduction; pointer edits of
    ADR 0023 and ADR 0024 go to their owners' next revisions (Follow-ups).

  Checks run: see "Checks run for revision 2". Not independently verified.
- **Revision 3 (2026-12-16):** resolves the independent check of revision 2 (NEW-01 to NEW-06,
  MERGE-01) and records the lead's rulings (ADR 0029, L56–L60); rules keep their numbers.
  Changes:
  - rule 27: the material tables' contribution to `build_rules_hash` and `gen_hash` is what
    never changes in a running world (ADR 0024 lets style data change), and a directly read R
    table enters `gen_hash` through the domain-2 fold (NEW-01);
  - rules 42 and 50: the history's entries carry explicit ranges, retention is by covered tick
    (so a gap between the epoch queue and the epoch stash cannot break the bound), the snapshot
    stash is capped at 64 like ADR 0021's epoch stash, a dropped tick resolves to `Dropped`
    (handled as `Lagged`), and the bound is 195 snapshots, 25,559,040 B of lookups, also in
    AR-17 and Consequences (rule 1, §16, tests 14 and M3b; NEW-02);
  - rule 28: `vx-build`'s rule lint runs in a lint or test target that may take `ViewTables`;
    library code of a simulation crate takes only `SimTables` (NEW-03);
  - rules 48, 57 and 58 cited for ADR 0017 §3 (rule 58, Open items 2, Supersedes; NEW-04);
  - a table-name grammar without `.` (rule 32), live Commands name the version in force and
    their creators refuse others (rule 44), and rule 45 checks rule 10 against the set in force
    (tests 9, 10; NEW-05);
  - the file-reload buffer: last wins per key until the tick boundary (rules 1, 44, test 9;
    NEW-06);
  - rule 64: the lead commissions the "Attribute planes" ADR at the M3 exit (L60); rule 66: the
    fixtures move through the edge `vx-fixtures` → `vx-material` (L58), and the re-runs are
    filed in the `vx-material` record (L59); Open items 1–5 point to L56–L60, items 6, 7 and
    part of item 2 stay open; Follow-ups updated (AR-18 for ADR 0024 §24's row);
  - MERGE-01 is a note on the living-doc edits, applied at this revision's integration.

  Checks run: see "Checks run for revision 3". Not independently verified.
- **Revision 4 (2026-12-16):** resolves the independent check of revision 3's integration (V-01
  to V-03); rules keep their numbers. Changes:
  - rules 42 and 50 and test 14: the ticks of a gap between the epoch queue and the epoch stash
    keep their snapshots while they lie in N − 64 to N, counted in the bound, and keep none below
    it; revision 3 said a gap keeps none, which a drop for bytes down to W = 8 epochs contradicts
    (V-01);
  - rules 42 and 50: the window holds the tick of any waiting image a consumer can still be
    handed; a waiting image older than N − 64 is dropped in the same T9 (ADR 0021 §6 rule 5;
    V-02);
  - header, Open items and Related: ADR 0029 rules on open items 1, 3, 4 and 5 and on item 2 in
    part (V-03).

  Checks run: see "Checks run for revision 4". Not independently verified.
- **Revision 5 (2026-12-16):** resolves the independent check of revision 4's integration
  (CHK-01, CHK-02); rules keep their numbers. Changes:
  - header, rules 42 and 50, test 14 and the M3b tests: retention keeps every tick from L − 64 to
    L, where L is the newest `to` in the epoch queue, in place of the queue's `to`s and the slot's
    tick, which that window holds; `vx-sim` tracks L from the producer's `tick()` and
    `stats().stash_epochs`, which take no lock. Revision 4 said that the producer knows the
    queue's `to`s, but `vx-epoch` gives them, and the slot's tick, only through
    `EpochLog::retained()` and `slot_tick()`, which take the log's lock, and rule 50 never waits
    during a tick (CHK-01). The bound stays 131: 1 + 65 + 65;
  - rule 50 and test 14: gap ticks below N − 64 do not by themselves keep a snapshot; revision 4's
    "keep no snapshot" could be read as "resolve to `Dropped`", but a snapshot whose range also
    holds a tick that retention is given, or that is the newest, is kept (CHK-02);
  - rule 50's Lines: a line reset sets L to the tick of the image it publishes.

  Checks run: see "Checks run for revision 5". Not independently verified.
