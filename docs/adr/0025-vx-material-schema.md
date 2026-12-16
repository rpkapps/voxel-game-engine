# ADR 0025: `vx-material` schema: the M1 contract of the material tables

- **Status:** Proposed. In force for the M1 implementation of `vx-material`; revisable in place
  until M1 gate 5's independent verification, when it becomes Accepted with the M1 freeze (ADR
  0024 §22, gate 5). Later changes need a new ADR that records the rebuild cascade (ADR 0003 §2
  rule 4; README, "How to add an ADR", rule 5). Every revision is listed under "Revision
  history".
- **Date:** 2026-12-16 (revision 1)
- **Decides:**
  - the M1 contract of the L1 crate `vx-material` (ADR 0003 §1; ARCHITECTURE §3 and §5.4): ids,
    bands and roles (§2); `phys_class` (§3); the fracture pattern codes (§4); the versioned table
    container, its canonical bytes and its hashes (§5, §6); the four M1 tables (§7); reserved
    table ids with owners and deadlines (§8); bytes (§9); how a table change reaches simulation
    state, saves and replays (§10); JSON authoring, the JSON schema file and `material_lint`'s M1
    checks (§11); the migration rule (§12); content rules on ids (§13); who decides the
    attribute-plane layout (§14); what is frozen, the default set v1 and the fixtures' ids (§15);
  - the answers to amendment requests AR-06 to AR-15 (README, "Amendment requests to ADRs in
    preparation"), each accepted, accepted with a stated change, or declined (§16);
  - ARCHITECTURE §5.4's TODOs on the scalar restitution, the JSON schema file and the migration
    rule; its `vx-material` row; `vx-material`'s share of goal rows G-G3, G-D4, G-A3 and G-A5
    (Consequences).
- **Does not decide:** `PhysMaterial`'s fields and values (ADR 0015's M4 revision with the masonry
  ADR); the acoustic records and the construction-class ids (ADR 0016's M6 revision); the
  attribute-plane block layout and the age sweep (an ADR amending this one by M4, §14); the
  layouts of freeze items F7 and F8 (their owners, §8); the meaning of render-record fields beyond
  M1 (noise kinds, `emission_temp_k`, `albedo_var`'s mapping and its amplitude at LOD k: the M5
  render ADR); the GPU addressing of the render table (M3) and its VRAM (ADR 0027); material
  values (data, not contract); the LOD rule (ADR 0020 §9, unchanged).
- **Contract crate:** `vx-material` (L1). Its dependencies stay `vx-core`, `vx-reflect` and
  `vx-json` (ARCHITECTURE §3); no third-party crate. It counts as a simulation crate for ADR 0002
  §6.
- **Depends on (in preparation in parallel; this ADR edits neither):** ADR 0021 revision 7, for
  freeze item F5's part id (AR-03) and for keeping §3's "Material-table reloads reach
  presentation through `vx-material`" (rule 50), due at M1 gate 5; ADR 0027, which
  takes §9's byte figures as inputs, due at the M1 exit.

## Context

Tags follow the ADR README. `[DERIVED ADR 0025]` marks arithmetic done here from tagged inputs.
`[READ path]` marks a fact read in this repository at commit `8eeb0e0`.

**Requests.** ADRs 0023 and 0024 filed AR-06 to AR-15 to this ADR (README table). Of ADR 0024
§22's freeze items, F1, F3 and F6 are frozen here; F5's layout part, F7 and F8 are extensions.
M1 gate 5 asks for "schema tests for `phys_class` and the `Masonry` value" (ADR 0024 §22).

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
   crates (ADR 0002 §4, §6); bit-identical lanes are required for one build and platform, not
   across builds (ADR 0002 §7). The world is (seed, `gen_hash`, world plan) plus the Command
   journal plus the latest checkpoint; a save records `SimProfile`, the engine version and
   `gen_hash` (ADR 0017 §1). T1 applies Commands sorted by (source, seq), T8 updates the hash
   lanes (one 64-bit lane per subsystem), T9 publishes the epoch (ADR 0018 §3, §6). VXP mutations
   become Commands for tick + 1 (ADR 0018 §5). Binary encodings use declaration order,
   little-endian integers and floats as raw bits (ADR 0018 §4). `Command::SetConfig { path,
   value }` is the reload path for simulation-relevant fields (ARCHITECTURE §5.4, §6.5).
7. ADR 0024 §5, §7 and §14: `build_rules_hash` covers the rules version, the
   simulation-relevant style data and the character record; it is recorded in saves and replay
   headers and folded into `gen_hash` where vx-gen realises structures; a style change applies to
   elements created or changed after its `SetConfig`. Restyle is a material remap within one
   `phys_class` (ADR 0024 §6, ADR 0023 §7). ADR 0023 §14 lists `PhysMaterial`, the acoustic
   records and `phys_class` as simulation-read (journaled `SetConfig`) and the render table as
   hot-reloadable. ACCEPTANCE AD-3 requires that a presentation-only change leave a DS1 replay's
   simulation hashes unchanged.
8. ADR 0021 §3 (revision 6): "Material-table reloads reach presentation through `vx-material`",
   not through an epoch part.
9. `content_hash` is vx-core's XXH64 with seed 0 over a stated byte stream (ADR 0020 §8);
   `vx_core::hash::xxh64(data, seed)` exists [READ crates/vx-core/src/hash.rs].
10. vx-reflect reads every decimal of at most 15 significant digits as the correctly rounded f32,
    except that the integer token `-0` reads as +0.0; `to_json` writes the shortest decimal that
    reads back exactly [READ crates/vx-reflect/README.md, "`f32` accuracy"].
11. B8P's payload length is `payload_len(full, palette_len, code, count)` with
    `code = canonical_width_code(palette_len)` [READ crates/vx-voxel/src/brick.rs]: it depends on
    occupancy, fullness and the number of distinct materials, never on id values. Width codes 0,
    1 and 2 cover 1, 2 and 3–4 materials.
12. The fixtures use 17 provisional ids between 1 and 21, labelled `// STUB:` until this schema
    [READ crates/vx-fixtures/src/materials.rs]. All lie in the finish band; only plaster is a
    finish in ADR 0023 §8's list, so mortar (a joint filler) and the 15 piece materials violate
    the bands. The generators pick materials from constant tables and never feed an id into a
    random stream [READ same file]. B-0009 records 0 raw-mode bricks and the materials-per-brick
    histograms [MEAS B-0009 Tables 1 and 2].
13. Cascade: `vx-material` does not exist and no crate depends on it yet (ARCHITECTURE §3), so
    this ADR rebuilds nothing now. After the freeze a change rebuilds its planned dependents
    (vx-gen, vx-build, vx-world, vx-struct, vx-fields, vx-light, vx-render, vx-fx, vx-audio-synth,
    vx-audio-prop) and theirs. A 12-crate cascade took ≈ 1 s on synthetic code [MEAS r06, as ADR
    0003 cites it]; the cost in this workspace is not measured.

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
- (b) Everything into `build_rules_hash`: vx-build reads neither physics nor audio tables.
- (c) **By class:** simulation tables into `material_hash`; tables that vx-build or vx-gen read
  also into `build_rules_hash` (and `gen_hash`); presentation tables into a separate
  `material_view_hash`. Chosen.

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

## Decision

Rules are numbered 1 to 66 across this section; "rule n" refers to them. Each is tested as
"Verifying this ADR" states.

### 1. Crate scope at M1

1. At M1, `vx-material` provides the types of §2–§4, the container and hashes of §5–§6, the tables
    of §7, the reserved ids of §8, the dense lookup of §9, a pure, atomic `apply` of row changes to
    a set (§10), JSON authoring with a committed JSON schema file and `material_lint`'s M1 checks
    (§11), and the default material set v1 (§15). The per-tick use of `apply` is `vx-sim`'s (M3b
    stage 0); persistence is `vx-io`'s (M2; sandbox sessions from M4b).
2. `vx-material` declares `pub type MaterialId = u16;`, the alias `vx-voxel` declares (fact 1), so
    both names are one type and no dependency edge is needed. Changing either alias is a contract
    change of both crates.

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
    published id is never renumbered and never reused (rule 56).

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
12. Only registered ids enter the world: from M2, `vx-world`'s admission rejects an `EditOp` that
    would write a material not registered in the set in force for its tick; `vx-gen` and `vx-build`
    emit only ids registered in the set they are given, and their tests check it.

### 4. Fracture pattern codes (freeze item F3, AR-07)

13. `FracturePattern` is a `u8` enum: 0 `Voronoi`, 1 `GlassRadial`, 2 `Splinter`, 3 `Ductile`, 4
    `Crumble` (03 §6.2), 5 `Masonry` (reserved). Codes 6–255 are decode errors. These codes are the
    only encoding of a fracture pattern in any table.
14. `Masonry`'s semantics (joint-aligned fracture and the mixed-face bond rule) are the masonry
    ADR's, before M4's fracture work (ADR 0024 §10, §24), with ADR 0023 §11 item 1 (a)–(c) as
    inputs. Until that ADR is accepted, `vx-struct` rejects a set whose `phys` table uses code 5,
    with an error naming the class; it never falls back to another pattern.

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
    ‖ t u32 ‖ t entries, 0)`, over 2 + 1 + 4 + 12t = 7 + 12t bytes [DERIVED ADR 0025]. Domain 0 is
    `material_hash` (S and R tables), domain 1 `material_view_hash` (P tables), domain 2 the rules
    fold (R tables only, rule 27). For M1's tables t = 2 in domains 0 and 1, so each hash reads 31
    bytes; domain 2 has t = 0 and reads 7.
24. A set blob, the form a checkpoint stores (rule 48), is `format u16 = 1`, `domain u8`, `t u32`,
    then the t tables' canonical bytes in ascending `table_id`: 7 + Σᵢ (16 + payload_lenᵢ) bytes
    [DERIVED ADR 0025].
25. The container stores canonical rows. A table's typed row codec lives in `vx-material` for engine
    tables and in the game's crate for game tables (rule 32). Hashes and decoding never depend on
    JSON text, float formatting, file order, JSON key order or any hash-map order.

### 6. Table classes and where each hash goes

26. **S, simulation tables:** read by simulation code, or by consumers that must reproduce from a
    replay (audio, rule 30). Folded into `material_hash`; changed only by journaled Commands (§10);
    checkpointed.
27. **R, rule tables:** read by `vx-build` or `vx-gen` when they realise or generate. Everything of
    S applies; in addition their domain-2 fold enters `build_rules_hash` (ADR 0024 §7, §14), and
    `gen_hash` when `vx-gen` reads them. An R change follows ADR 0024 §5's style versions: it
    applies to elements created or changed after it, and the earlier contents of R tables that
    elements reference (named by their manifest entries) stay loaded and are checkpointed with them.
    A table `vx-gen` reads never changes inside a running world (ADR 0017 §1).
28. **P, presentation tables:** read only by presentation (render, light, effects) and by lints
    (`material_lint`, vx-build's rule lint). Folded into `material_view_hash` only; hot-reloaded at
    a frame boundary; never journaled, never checkpointed, never read by S or R code paths (ADR 0002
    §6 review). A P change leaves every simulation hash unchanged (AD-3).
29. A value that both simulation and presentation need lives in an S table, and presentation reads
    it there (rule 50). Cases named now: emitter intensity if `gameplay_light_level` reads it (ADR
    0023 §14), foliage passability (the character ADR) and the simulation's porosity (F7). The
    render record's `porosity` byte stays presentation-only.
30. Tables read by audio synthesis or propagation are S (Q7). ADR 0016 §1 makes the audio render a
    pure function of the event stream, the listener path and the tier configuration; with S tables
    that function also takes the set in force at each event's tick.
31. S and R validation reads only S and R tables and the Commands. P tables and `material_lint`'s
    cross-class checks never decide whether a simulation change is accepted, so a replay accepts
    exactly what the live run accepted.

### 7. The M1 tables

32. Table ids 0x0001–0x7FFF are engine tables, assigned only by ADRs; 0x8000–0xFFFF are game tables,
    never used by the engine and bound by every rule here. A table id is never reused. The M1
    tables:

| Id | Name | Version | Class | Key kind | Row bytes |
|---|---|---|---|---|---|
| 0x0001 | `registry` | 1 | S | 0 `MaterialId` | 6 + n |
| 0x0002 | `classes` | 1 | S | 1 `PhysClassId` | 3 + n |
| 0x0003 | `render` | 1 | P | 0 `MaterialId` | 34 |
| 0x0004 | `relations` | 1 | P | 3 relation | 5 |

33. A `registry` row is `id` u16, `phys_class` u16, `role` u8, `name_len` u8 and `name` [u8; n]: 2 +
    2 + 1 + 1 + n = 6 + n B, so 7–69 B for n = 1–63 [DERIVED ADR 0025]. It is valid iff rules 3, 4,
    7 and 21 hold and its class is in `classes`. Rows are only added (rule 10).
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
    and b share a `phys_class` and a band, and a < b (AR-15). Kinds 0 and 4–255 are invalid; both
    ids must be registered (a lint check, rule 31). The table is lint input only: no simulation or
    render code reads it, and the LOD rule keeps reading ids (ADR 0020 §9).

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

39. Fixed now for `phys` and `pairs`: `phys` is keyed by `phys_class` (key kind 1) and stores
    `pattern` as rule 13's code; it has **no scalar restitution**. Restitution is e(v) in `pairs`
    only (key kind 2), read identically by physics and audio (G-EV); this closes ARCHITECTURE §5.4's
    restitution TODO and §11 item 8. `pairs` grows with classes, never with tint variants. `phys`'s
    owner also states how changing a class's density in a running world meets the mass ledger (ADR
    0015 §4, PH-1, PH-2).
40. F7 (AR-09), simulation fields:
    - porosity, wetting and drying rates and the fuel moisture response: S; the weather, time of day
      and wetness ADR with ADR 0015's amendment (wetness raises ignition thresholds); at M4b entry;
    - the char conversion table (combustible id to char id, ADR 0023 §7.1): S; ADR 0015's M4
      revision; M4, when the soot plane and char conversion start;
    - `ivy_host`: R (vx-build reads it, ADR 0024 §7); the living-world processes ADR; before 9c's
      growth.
41. F8 (AR-10, AR-14), presentation and audio fields:
    - `debris_class` and its effect parameters: P; the cosmetic effects ADR; at the start of the
      M4b+ track;
    - wetness darkening and gloss, soot and greening response: P; the weather ADR (M4b entry), gloss
      with the M5 render ADR (M5);
    - sway stiffness and amplitude, the flowering flag: P; the vegetation ADR; M5 (B-VEG);
    - acoustic roughness and friction: S (rule 30); ADR 0016's M6 revision; M6;
    - AR-14's foliage transmission (tint, strength) and its candidate chroma ramp, the dynamic snow
      channel's cover response by facing, and a switchable-emitter flag for window glass and
      lanterns: P; the M5 render ADR with the vegetation ADR; M5. The flag is not `flags` bit 7,
      which stays reserved (rule 36); the lit state stays ADR 0023 §6 item 11's D function.

### 9. Bytes and memory

42. The CPU `phys_class` lookup is a dense array indexed by `MaterialId`: 65,536 × 2 B = 131,072 B
    (128 KiB) per set snapshot, built by `apply` [DERIVED ADR 0025]. Snapshots share unchanged
    tables by reference count, so a snapshot costs the tables it changes, plus a new lookup if
    `registry` changed. Not measured.
43. The GPU render table (addressing decided at M3, bytes budgeted by ADR 0027): dense, 65,536 × 32
    B = 2,097,152 B (2 MiB); or a u16 index per id plus packed records, 65,536 × 2 + 32n = 131,072 +
    32n B for n materials, smaller than dense for every n < (2,097,152 − 131,072) ÷ 32 = 61,440
    [DERIVED ADR 0025]. Not measured.

### 10. How a table change reaches simulation state (AGENTS.md rule 4)

44. **Command.** An S or R change is `Command::SetConfig { path, value }` (ARCHITECTURE §6.5) with
    `path` = `material.<table name>.<key>`, key fields joined by `.` (for example
    `material.registry.4096`), and `value` the row as JSON under its table version's vx-reflect
    record. A VXP call, a tool or a file reload creates it, stamped for tick + 1 (ADR 0018 §5); a
    file reload emits one Command per changed row in ascending (table id, key) order. The journal
    records it before effect (ADR 0017 §2) and must keep the JSON value exactly as received.
45. **Staging and validation, T1 of tick N.** In (source, seq) order, T1 decodes each material
    Command's row into canonical bytes and stages it. At the end of T1 the staged rows are applied
    to the set in force by one atomic, pure `apply`. If any row is invalid (decode, rules 4, 7, 10,
    21, 33, 34 or an owner ADR's rule), every material row of tick N is rejected, the set does not
    change, and each of those Commands gets the same deterministic error (`SCHEMA_VIOLATION` with
    `data.path`). Re-sending a row identical to the one in force is a no-op.
46. **Tick boundary.** A set applied in tick N is in force from the start of tick N + 1; every step
    of tick N, T1 included, uses the set in force at its start (Q4). A Command that needs a new id
    (an edit that places it) is stamped for a later tick than the row that registers it; otherwise
    admission rejects it (rule 12).
47. **Hash lane.** T8 of tick N writes the `material_hash` of the set in force for tick N + 1 into a
    material lane (ADR 0018 §6: one lane per subsystem), so a divergence in material data is located
    to its tick.
48. **Checkpoints and saves.** A checkpoint holds the S and R tables in force for the tick that
    follows it, as a domain-0 set blob (rule 24), plus the earlier R table contents that elements
    still reference (rule 27). A save, a session header (ADR 0024 §14) and a replay header record
    `material_hash`; the first checkpoint of a session, or its header if it has none, holds the
    initial set blob. On load the hash is recomputed from the stored tables, and a mismatch is an
    error naming both hashes. M3b's session file (ADR 0024 §14) carries the same data in its `//
    STUB:` encoding. This amends ADR 0017 §1 and §3 by addition.
49. **Replay.** A replay needs the S and R tables of its start (from the start checkpoint or the
    header, rule 48) and the journal; it never reads the game's current material files for S or R
    tables. On the same build and platform its lanes are bit-identical (ADR 0002 §7); across builds
    nothing is promised.
50. **Presentation.** Presentation of epoch E(N) reads the S and R tables in force during tick N, so
    rendering, effects and audio use the e(v), acoustic and physics values that physics used (G-EV).
    `vx-sim` publishes each new set snapshot into `vx-material`'s snapshot history at T9, keyed by
    its first tick, and drops a snapshot once no retained epoch can present a tick it covers (ADR
    0021 §6's retention). This is ADR 0021 §3's path "through `vx-material`".
51. **P changes** come from a file reload or VXP `config.set` on a P table, apply at the next frame
    boundary and change no simulation state. They are presentation calls in ADR 0018 §5's sense, not
    Commands. Every capture and golden image records the `material_view_hash` it was rendered with.
52. **What never influences ids or hashes:** hash-map or hash-set iteration (lookups by name use
    sorted vectors), file and directory order, JSON key order, float text or formatting (hashes
    cover raw bits), locale, wall-clock time and thread count. Ids come only from the data (rule 6).

### 11. Authoring, the JSON schema file and `material_lint`

53. Material data is authored as JSON files, each a list of tables with their rows as vx-reflect
    records; rows of one table may come from several files. The loader collects the rows, rejects
    duplicate keys (identical duplicates included), sorts by key and encodes (rules 17–21), so file
    order and key order never matter. An f32 is written as a decimal of at most 15 significant
    digits and reads as the correctly rounded f32 (fact 10); u8 fields are integers.
54. The JSON schema file is generated by vx-reflect from the records of the table versions in force,
    committed in `crates/vx-material/` (path in its README), and a test compares the generated
    schema with the committed file byte for byte. This closes ARCHITECTURE §5.4's TODO on the schema
    file.
55. At M1, `material_lint` checks: role against band (rule 4); every relation (rule 37); that every
    registered id has a render row and every render row a registered id; `flags` bit 7 and the
    emission rules (rule 36); unique names; and that the default set v1 passes. 04 §6.2's
    plausibility checks (albedo 0.02–0.9 [RECALLED r04], metal F0, energy conservation) and ADR 0023
    §6 item 11's emitter-luminance check take their formulas, exemptions and tolerance from the M5
    render ADR and run from M5, together with ADR 0023 §6 item 11's helper that computes `emission`
    from colour and luminance (authoring code; no layout change). The lint runs on every load and
    reload and in CI and names the rule and the ids of each finding. It never rejects S or R data
    (rule 31); a P reload that fails it is rejected as a whole, and the P tables in use stay. The
    lint uses `vx_core::dmath` for any transcendental (ADR 0002 §6).

### 12. Migration rule (ARCHITECTURE §5.4 TODO; ADR 0023 §8)

56. Ids are append-only: a `MaterialId`, a `PhysClassId` or a table id is never renumbered or
    reused, in place or across versions. Renumbering content means registering a new id and changing
    the world's content, never editing a table.
57. A table's (id, version) layout never changes. A new version comes with an ADR that gives a total
    conversion from the previous version or states that old data is rejected. Conversion runs at
    load, before the first tick; the converted set is written as a checkpoint at the load tick, and
    the session header records both `material_hash` values.
58. Loading a set with an unknown table id or version is an error naming them. A table that an older
    save lacks takes the neutral defaults its owning ADR declares (rule 38); a table that the build
    lacks is an error.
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
    brick: B8P's `palette_len`, and 1 for a uniform brick. Tint variants are distinct ids and count.
    k ≤ 4 is equivalent to index width code ≤ 2 (fact 11). It is a content rule of the default
    presets, never a codec limit: B8P stores any k, up to raw mode (ADR 0020 §3), and ADR 0023 §7's
    content rule 1 allows exceptions. vx-build's rule tests (M3b) and B-REP-MASONRY check it; the
    schema has no field for it.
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
    that gives ADR 0021's attribute-plane delta part (freeze item F5) its layout. F5's part id is
    ADR 0021's (revision 7, in preparation, due at M1 gate 5). No table of this ADR depends on the
    plane layout.

### 15. Frozen at M1, extensions, and the default set v1

| Item | At M1 gate 5 | Rules | Owner of what is open |
|---|---|---|---|
| `MaterialId` alias, 0 = empty | frozen | 2, 3 | — |
| Bands and role codes | frozen | 3–6 | — |
| `PhysClassId`, `registry` and `classes` v1 (F1) | frozen | 7–12, 33, 34 | — |
| `FracturePattern` codes, `Masonry` = 5 (F3) | frozen (reserved) | 13, 14 | masonry ADR (M4) |
| Container, hashes, classes (F6) | frozen | 15–31 | — |
| `render` v1 layout | frozen | 35, 36 | M5 render ADR (meanings) |
| `relations` v1 | frozen | 37 | — |
| Change, tick, lane, checkpoint rules | frozen | 44–52 | vx-sim (M3b), vx-io (M2) |
| Reserved table ids | reserved | 38–41 | §8's owners |
| Attribute-plane layout (F5 part) | extension | 64 | "Attribute planes" ADR, M4 |

65. **Default material set v1.** `vx-material` ships a default set whose registry holds the 17
    fixture materials of fact 12 with band-correct ids: plaster in the finish band, mortar in the
    joint band, the other 15 in the piece band, with tint variants (grass A and B; stone strata A to
    C) sharing one class per group. The exact ids are data, chosen by the implementer under rules
    3–6 and listed in the crate's README.
66. **Fixtures.** `vx-fixtures` takes its ids from the default set v1 by M1 gate 5 (the deadline its
    `// STUB:` names), which changes every fixture `content_hash` golden. Because payload lengths do
    not depend on id values (fact 11) and the generators never feed ids into random streams (fact
    12), an injective remap leaves B-REP-1's bytes, its materials-per-brick histograms, its raw-mode
    count and B-ID-1's counts unchanged at LOD 0 [DERIVED ADR 0025]; B-REP-1's re-run (ADR 0026
    Follow-ups) checks this equality. W-LIT's voxeliser keeps the smallest id where shells meet
    (fact 2), so W-LIT content can change, and B-REP-LIT (B-0011) is re-measured, not only compared.

### 16. Answers to the amendment requests

| Request | Answer | Where |
|---|---|---|
| AR-06 (F1) | accepted | rules 7–12, 33, 42 |
| AR-07 (F3) | accepted | rules 13, 14 |
| AR-08 (F6) | accepted with a stated change: P tables fold into a third hash | §5, §6 |
| AR-09 (F7) | accepted with a stated change: owners' ADRs give the layouts | rules 38, 40 |
| AR-10 (F8) | accepted with a stated change: owners' ADRs; audio fields are S | rules 38, 41 |
| AR-11 | accepted with a stated change: an amending ADR by M4 | rule 64 |
| AR-12 | accepted | rules 3–6, 9, 62 |
| AR-13 | accepted | rule 63 |
| AR-14 | accepted | rule 41 |
| AR-15 | accepted | rules 37, 61 |

The stated changes: AR-08 asked for a hash folded into `build_rules_hash` or the material hash;
P tables fold into neither but into `material_view_hash`, so a look change never changes a
simulation hash (Q3, AD-3), and R tables fold into both. AR-09 and AR-10 are met by reserved ids
and owners named per field: the layouts come from those owners' ADRs, which amend this one
(the weather ADR, ADR 0015, the living-world processes ADR, the cosmetic effects ADR, the
vegetation ADR, the M5 render ADR, ADR 0016), not from this ADR alone (rules
38–41). AR-10's acoustic roughness and friction are S, not presentation (rule
30). AR-11's layout comes from an ADR amending this one by M4, because this ADR freezes
at M1 gate 5 and the layout's inputs (ME-6's scenes, the wetness model) come later. AR-14 is met
as asked: its fields go to the F8 range, and `flags` bit 7 stays reserved. No request is
declined.

## Consequences

**Positive**

- Tint variants cost one registry row and one 32 B render row each, with no physics, pair or
  acoustic row and no pair-table growth (F1).
- The id order that ADR 0020 §9's tie rule needs is met without renumbering; cross-band pairs hold
  by construction.
- Extensions add tables without touching frozen layouts or the hashes of sets that lack them.
- Look changes never touch simulation hashes (AD-3); simulation changes are journaled, applied at
  one tick boundary and located by the material lane; presentation and audio read the values physics
  used (G-EV).
- ARCHITECTURE §5.4's TODOs on restitution, the schema file and the migration rule are closed.

**Negative**

- Two crates declare the `MaterialId` alias; a change must change both (rule 2).
- 128 KiB per set snapshot for the dense lookup, plus retained snapshots while epochs need them
  (rules 42, 50); not measured.
- `PhysMaterial` is not frozen at M1: M4 adds tables to a contract crate, and ADR 0015's M4 revision
  records that cascade.
- One bad row rejects every material row of its tick (rule 45); an edit that places a new id waits
  one tick after its registration (rule 46).
- The fixture ids change, so every fixture `content_hash` golden changes, and B-REP-LIT is
  re-measured (rule 66).

**Goal rows (ARCHITECTURE §1)**

- G-G3 (no textures or UVs): the render record and the schema have no texture, UV or asset field
  (rule 36); GX-10's schema test can run at M1.
- G-D4 (material-specific fracture): the pattern codes are frozen with `Masonry` reserved (rules 13,
  14); grain and the other fields come with `phys` at M4 (rule 39). G-D4 still has no criterion
  (ACCEPTANCE §5, assigned to M4); this ADR adds none.
- G-A3 (procedural materials): JSON tables with a committed generated schema and `material_lint`
  (§11).
- G-A5 (hot reload): P tables reload at a frame boundary, S and R tables through journaled
  `SetConfig` at a tick boundary (§10). No criterion measures material reload latency (AI-3 and AI-4
  cover shaders and Rust); not measured, none added.

**Cascade (README rule 5).** Now: none; `vx-material` is new and nothing depends on it (fact 13).
After the freeze: the planned dependents of fact 13 and theirs; the cost of each cascade is not
measured in this workspace.

**Follow-ups**

| What | Owner | Deadline |
|---|---|---|
| Implement §1–§13 with the tests of "Verifying this ADR"; README | `vx-material` | M1 gate 5 |
| Default set v1, fixtures on it, goldens (rules 65, 66) | `vx-fixtures` | M1 gate 5 |
| B-REP-1 re-run (equality expected), B-REP-LIT re-run (rule 66) | stage C owner | M1 exit |
| F5's part id; keep ADR 0021 §3's sentence (rule 50) | ADR 0021 revision 7 | M1 gate 5 |
| Render-table GPU bytes and the 128 KiB lookup in the budgets (§9) | ADR 0027 | M1 exit |
| Rules 45–50 in the tick: staging, lane, history | `vx-sim` stage 0 | M3b |
| Rule 48 in journals, checkpoints and headers | `vx-io` | M2; sandbox M4b |
| Admission rejects unregistered ids (rule 12) | `vx-world` | M2 |
| `phys` and `pairs` (rule 39) | ADR 0015's M4 revision, masonry ADR | M4 |
| Acoustic tables, construction classes, roughness and friction | ADR 0016's M6 revision | M6 |
| F7 tables (rule 40) | owners in rule 40 | M4 to 9c |
| F8 tables and AR-14 (rule 41) | owners in rule 41 | M4b+ start to M6 |
| Attribute planes (rule 64) | author named by the lead | M4 entry |
| `albedo_var` mapping and LOD k; 04's checks; emitter tolerance | M5 render ADR | M5 |
| `before` pairs if B-LOD-MAT adopts a leaf-tint order (rule 61) | M3 owner of B-LOD-MAT | M3 |
| k ≤ 4 in vx-build's rule tests (rule 62) | `vx-build` | M3b |

## Verifying this ADR

**Contract tests for M1 gate 5** (each fails if its rule is broken):

1. `phys_class`: every id of the default set returns its class; id 0 returns 0; a registry row whose
   class is not in `classes` is rejected; changing a registered id's role, class or name is rejected
   and an identical re-send is a no-op (rules 7–11).
2. `FracturePattern`: codes 0–5 round-trip, `Masonry` is 5, codes 6–255 are rejected, and an
   exhaustive `match` pins exactly six variants (rule 13).
3. Bands: `band()` against rule 3's table for all 65,536 values; a role that differs from its band
   is a decode error (rule 4).
4. Render record: size 32, alignment 2, every offset of rule 35 by a golden byte vector of a record
   with distinct field values; `flags` bit 7 and invalid emission halves rejected; the
   f32-to-binary16 conversion against a simple reference over all 2³² f32 bit patterns, as an
   ignored test like vx-reflect's exhaustive tests (rule 36).
5. Container: golden bytes of each M1 table's header and of one row per table; mutations of valid
   bytes (unsorted rows, a duplicate key, a non-zero reserved byte, a trailing byte, wrong counts,
   an S f32 that is NaN, −0.0 or subnormal in a test table) are rejected; encoding a decoded table
   gives its bytes back (rules 17–21).
6. Hashes: golden `material_hash` and `material_view_hash` of the default set v1, and both
   recomputed by a reference that concatenates the bytes of rules 22 and 23 by hand.
7. Order independence: the default set's JSON with files, rows and object keys shuffled, and f32
   values rewritten as other decimals of the same f32, gives identical bytes and hashes (rules 52,
   53).
8. `apply`: one invalid row in a batch rejects the whole batch and leaves the set unchanged; the
   same batch applied twice gives the same set and hashes (rule 45).
9. Schema file: generated equals committed; a test walks the schema and finds no texture, UV or
   asset field (rule 54, GX-10).
10. `material_lint`: every check of rule 55 has a failing and a passing case; the default set
    passes.
11. ADR 0002 §6: no hash-map iteration and no libm transcendental in the crate (clippy configuration
    and review).

**Later milestones:** at M3b, stage 0 shows that a row sent for tick N is in force at N + 1 and
changes the material lane at T8 of N, that a replay at 1, 2 and 4 workers gives identical lanes, and
that a P change leaves every lane unchanged (AD-3). At M2 and M4b, S and R tables survive a
checkpoint round trip exactly, and loading with a mismatched `material_hash` fails with both hashes
named (B-PERSIST-1).

**Checks run for revision 1** (2026-12-16): the arithmetic of rules 3, 17, 23, 24, 33, 34, 35, 37,
42 and 43 recomputed; the facts tagged READ re-read at `8eeb0e0`; line lengths, relative links, `git
diff --check` and `cargo fmt --all -- --check` (Revision history). No benchmark was run for this
ADR. M1 gate 5 needs an independent verification of this text against its sources and of the
implementation against the tests above (AGENTS.md rule 8).

## Open items (for the lead or the owner)

1. Gate 5 with `PhysMaterial` reserved, not frozen (Q5): the lead confirms that this meets "the
   freeze items frozen or listed as versioned extensions with their owners".
2. Amendments by addition of accepted ADRs: ADR 0017 §1 and §3 (rule 48) and ADR 0018 §3 and §6
   (rules 45–47); and the reading of ADR 0018 §5 that a P change is a presentation call, not a
   Command (rule 51). The lead accepts them or rules otherwise; pointer lines are proposed with this
   revision.
3. The edge `vx-fixtures → vx-material` (L3 test support to L1) for rule 66, or local constants
   checked against the default set by a test.
4. Whether B-REP-1's re-run with equal results closes ADR 0026's follow-up as recorded in B-0009, or
   needs a new record.
5. The "Attribute planes" ADR (rule 64) has no row in ADR 0024 §24; the lead names its author.

## Supersedes / Related

- Supersedes nothing. Amends by addition (Open items 2): ADR 0017 §1 and §3 (material tables and
  `material_hash` in saves, session and replay headers and checkpoints, rule 48); ADR 0018 §3 and §6
  (T1 staging and the material lane, rules 45–47). Closes ARCHITECTURE §5.4's TODOs on restitution,
  the schema file and the migration rule, and §11 item 8.
- Related: [ADR 0002](0002-determinism-contract.md),
  [ADR 0003](0003-workspace-layering-and-dependency-policy.md),
  [ADR 0005](0005-voxel-format-b8p.md),
  [ADR 0015](0015-physics-and-destruction-architecture.md),
  [ADR 0016](0016-audio-architecture.md),
  [ADR 0017](0017-persistence-seed-journal-checkpoints.md),
  [ADR 0018](0018-engine-runtime-jobs-tick-entities-vxp.md),
  [ADR 0020](0020-m1-voxel-contract-details.md) (§3, §8, §9),
  [ADR 0021](0021-presentation-epoch-record-and-retention.md) (§3, §6),
  [ADR 0023](0023-art-direction.md) (§7, §7.1, §8, §14),
  [ADR 0024](0024-flagship-demo-sandbox.md) (§5–§7, §10, §22, §24),
  [ADR 0026](0026-lead-rulings-round-3.md) (Follow-ups), ADR 0027 (in preparation);
  [ARCHITECTURE §5.4](../ARCHITECTURE.md), [ACCEPTANCE](../ACCEPTANCE.md) (AD-3, AD-4, GX-10,
  ME-6), [the README's amendment requests](README.md).

## Revision history

- **Revision 1 (2026-12-16):** first text. Answers AR-06 to AR-15; freezes F1, F3 and F6;
  reserves the F7 and F8 tables with owners; closes ARCHITECTURE §5.4's TODOs on restitution,
  the schema file and the migration rule. Checks run: the arithmetic of "Verifying this ADR"
  recomputed; prose lines at most 100 characters; relative links resolve; `git diff --check
  8eeb0e0` and `cargo fmt --all -- --check` pass. Written while ADR 0021 revision 7 and ADR
  0027 are in preparation; it edits neither.
