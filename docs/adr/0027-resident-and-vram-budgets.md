# ADR 0027: Resident and VRAM budgets re-derived from B-0009

- **Status:** Proposed (revision 4). Decisions 1–9 and 12 are in force for M1 and the M1 freeze,
  except the parts below that wait for the lead; parts of them stay interim until their gates
  (Decision 15). Two parts change the meaning of pre-registered text and wait for the lead's
  explicit ruling: Decision 12's 1.5× clause, which must be accepted before the runs it names, and
  Decision 13's reading of PF-7 (R). Two parts are new in revision 4 and wait for the lead's
  ruling too: Decision 4 (b)'s growth rule and LOW's b0 resting on E13's estimate (Follow-ups,
  "The lead"). The world pool split (Decision 10), ME-3a (ii)'s per-column values and the
  closure order (Decision 14) are interim until B-FAR and B-RES (M2 exit) and the M8 tier-preset
  ADR; how the VRAM reserve is divided among Decision 14, ADR 0023's vista rings and the lighting
  pool's `light_page` growth is the vista and residency ADR's (M2 exit) with the M5 lighting ADR.
  Marker B, the chunk-level entry, the layout candidates, pool dedup and a sparse chunk-entry
  table wait for B-ISA and B-RES (M3). The RAM split (Decision 11) is interim until B-STR-4 and
  `vx-gen` content (M2). Upload times wait for B-COW-1 and B-STR-5 on real hardware (M3).
- **Date:** 2026-12-16 (revision 4)
- **Decides:** ADR 0026 L43's questions: hidden-brick deferral (report 05 N1; predicate, placement
  and marker), exact payload dedup, the layout candidates `occ_aligned_8` and
  `cell_mask_replacing_blocks` (L46), the exposed-only `BrickId` policy (L47), the exposure budget
  under destruction, the per-tier VRAM world pool and RAM near-field splits with the pools that
  pay for the per-id arrays (generation, `light_page`), ME-3 restated as ME-3a (VRAM) and ME-3b
  (RAM), and PF-7 (R) under deferral (proposed to the lead). Requests freeze items F9 (to ADR
  0020: markers A and B and a chunk-level entry, with the id a deferred brick's hit writes) and
  F10 (to ADR 0021).
- **Evidence:** B-0010 (counters on W-TG, W-RUB-M1, W-CITY and W-TG-L at `c679d56`), B-0009,
  B-0011 (W-LIT); every [DERIVED ADR 0027] number is printed by
  `python3 -I tools/m1/adr0027-derive.py` (Verification 1).

## Context

**The rule fired.** ADR 0005's Follow-ups pre-registered "within 1.5× of 01 Table A, or the VRAM
budgets are re-derived" (SYN §3.2, B-REP-1); ADR 0028 L52 reads the band two-sided. B-0009
measured the M1 store: the 1.5× rule fails on W-CITY and W-TG-L, above the band, and B-0011's
W-LIT-CLIFF lies below it (0.418×) [MEAS B-0011 Table 2]. ME-3 (≤ 3.0 B per surface voxel and
≤ 16 B per column, accounting R) fails on W-TG (4.187 B; 20.89 B), W-RUB-M1 (4.016 B; 21.22 B)
and W-TG-L (5.495 B; 20.05 B) and passes on W-CITY (2.593 B; 10.23 B) [MEAS B-0009]. ADR 0026
L42 keeps those FAILs and L43 reserves this ADR to re-derive the budgets. ADR 0028 L54 judges
ME-3's per-column rule on the filled-world fixtures only, and L55 makes W-LIT's bytes per surface
voxel lower bounds that cannot show a budget sufficient on their own. B-0010 then measured the
counters this ADR needs (N1 deferral under
two predicates and two markers, exact dedup, ids, layouts after deferral, rays, losslessness and
the DS5 storm under deferral); its verdict "budget consistency" passes on all four fixtures with
every check at 0 [MEAS B-0010 Table 12].

**Units.** MB = 10⁶ B, GB = 10⁹ B (report 05 §4.6's convention). A column is a 2.5 cm × 2.5 cm
column of LOD-0 voxels. σ is surface voxels per column (Table A's surface rule: an occupied voxel
with an empty 6-neighbour; outside the extent counts as empty).

**Accountings** (B-0010 "Accountings"; ADR 0020 §4's blob layout):

- R: 8 B per chunk entry plus, per Node, 144 + pad16(8·P) + Σ pad16(len) over its payloads
  (B-0009's resident accounting; ME-3's today, ADR 0026 L42).
- R^A (marker A): R without the payloads of deferred bricks; their `brick_ref` and `brick_id`
  stay.
- R^B (marker B): R^A plus a 64 B deferred mask per Node that has a deferred brick, with every
  deferred brick (inline ones too) removed from `brick_ref` and `brick_id`.
- Subscripts N1a and N1b name the predicate (Decision 1).

**Constraints** the answer must meet:

- ME-1 caps total VRAM at 2.0 / 4.0 / 14 GB; ARCHITECTURE §8.3 allocates the world geometry and
  materials pool 0.60 / 1.60 / 5.0 GB and a VRAM reserve of 0.68 / 1.0 / 5.45 GB [ALLOC SYN
  §5.4]. ADR 0006 §4 reserves 10% of the GPU pool for destruction growth; when the pool is full,
  far rings coarsen and no edit is dropped.
- ME-2 caps peak RSS at 3 / 6 / 12 GB; the world near field and journal row is 0.6 / 1.5 / 4.0 GB
  and the RAM reserve 1.016 / 2.116 / 3.066 GB [ALLOC].
- PF-7 (R) ≥ 1·10⁹ / 2·10⁹ / 8·10⁹ voxels at the LOD 0 window; report 07 defines (R) as
  "full-resolution voxels resident in VRAM" (r07 §2.1). ME-6 budgets attribute planes at ≤ 0.5 B
  per surface voxel in the world pool and RAM [ALLOC ADR 0023].
- Ring k is the cube `[c_k − R, c_k + R]³` of LOD-k chunks with a toroidal slot per axis (ADR
  0020 §12), so its chunk-entry table is dense: 2R + 1 entries of 8 B per chunk column, whatever
  the content. B-0010's ring rows hold only the fixtures' 8 or 16 chunk layers inside the
  extent, "a lower bound for a world that fills the ring" (B-0010 Table 4).
- ADR 0006 §1 keeps generation (2 B) and, from M5, `light_page` (4 B) in dense arrays indexed by
  `BrickId`; ADR 0020 §6 gives every non-empty brick an id (512 per Uniform chunk) and keeps the
  generations in the CPU store too, where `vx-voxel`'s `IdAllocator` holds one per id ever
  allocated, world-wide (`crates/vx-voxel/src/id.rs`). R counts neither array.
- DE-2 caps upload at 8 / 16 / 32 MB per frame; DE-3 sets the admitted rate (2,133 changed bricks
  per tick [DERIVED ADR 0021]); DE-7 requires every meter ≤ its cap every tick; PF-9 requires
  stall 0 and sub-rate peaks ≤ 1.25× average.
- LOW has 14.5 core-ms of tick headroom at the streaming target and none at the measured
  generation demand (≈ 50–54 against 37.5 core-ms [DERIVED ADR 0022]; ARCHITECTURE §8.2).
- Physics never reads a PENDING brick, and touching one forces synchronous, metered generation
  (ADR 0010 §5; ST-6: 0 PENDING reads). Simulation state never depends on tier, timing or
  scheduling (AGENTS.md rule 4; ADR 0002 R1).
- The epoch record's `kept` EXPOSURE entry carries no content (ADR 0021 §2), and data flows
  simulation → epoch → presentation only (ADR 0006 §6).
- `vx-voxel`'s format freezes at M1 gate 5 (ADR 0020 Status; ADR 0024 §22's freeze items F1–F8).
- The tier presets are PROVISIONAL until the M8 ADR (ADR 0020 §12; `crates/vx-lod/src/presets.rs`:
  R = 24 / 45 / 88 chunks, 7 / 6 / 5 levels). M1 stores LOD 0 only (ADR 0020 §4), so no LOD ≥ 1
  byte is measured.
- The VM was loaded: no timing in B-0010 is a result (B-0010 "Read first").

**Two corrections to report 05 §4.6**, on which its 0.37 / 1.31 / 4.5 GB rest:

1. *LOD 0 bytes.* 05 sized LOD 0 at 9.47 B per column with N1 (16.91 B without) [MEAS r05]; ring
   0 measured 19.82–23.54 B per column with R on the W-TG family [MEAS B-0009 Table 3] (README,
   "Known corrections to research reports").
2. *Ring shape.* 05 sized each level as a disc of 5.94·10⁶ / 2.38·10⁷ / 9.51·10⁷ columns [EST
   r05]. The frozen `Full` window (ADR 0020 §12) holds (2R + 1)² · 4,096 columns at every level:
   N0 = 9,834,496 / 33,918,976 / 128,323,584, i.e. 1.656 / 1.425 / 1.349× the disc [DERIVED ADR
   0027]. At the rings, 05's own figures give 619.2 / 1,874.5 / 6,103.6 MB (×1.1, N1 on), so its
   base is already over the MID and HIGH pools before any LOD 0 correction [DERIVED ADR 0027].

## Options considered

| Question | Options | Evidence (Evidence section) | Verdict |
|---|---|---|---|
| Q1 What is deferred | N1a (no surface voxel); N1b (full, six full face neighbours); none | E1, E5 | **N1a** (Decision 1) |
| Q2 Where | W1 GPU pool only; W2 GPU and RAM, regenerated on demand; W3 hybrid (RAM deferred outside the simulation window) | E1, E3, E5, E8 | **W1 from M3** (Decision 2) |
| Q3 Marker | A inline `brick_ref` bit 30; A′ marker A, and deferred bricks leave `brick_id`; B 64 B deferred mask per Node, deferred bricks leave both arrays; C a reserved `MaterialId`; a chunk-entry flag; a chunk-level deferred entry | E1, E2, E9 | **A at M3; A, B and the chunk-level entry reserved at M1 (F9)** (Decision 3) |
| Q4 Dedup | serialised blobs; GPU pool (allocator); CPU store; none | E6 | **rejected for blobs and disk; deferred for the pool (M3) and the CPU store (M2)** (Decision 7) |
| Q5 Layouts | adopt before the freeze; payload variant bits in the CPU format; GPU pool layout variants at upload | E6 | **GPU pool variants, B-ISA at M3** (Decision 8) |
| Q6 Ids | unchanged; I1 sentinel; I2 compacted | E6 | **unchanged at M1; M2 input** (Decision 9) |
| Q7 ME-3 | T0 keep 3.0 B / 16 B on R; T1 re-derive per column from the pool; T2 both | E2, E3, E8 | **T2, split into ME-3a (VRAM) and ME-3b (RAM)** (Decision 12) |
| Q8 Pool split | LOD 0 gets the residual; LOD 0 gets its measured need and the coarser levels the residual; enlarge the world pool now from the reserve; `Annular` LOD ≥ 1 rings; a sparse GPU chunk-entry table | E2, E8, E12 | **measured need to LOD 0 (ring 0's dense entry table counted), residual to LOD ≥ 1, closure order pre-registered with the sparse table and `Annular` as steps** (Decisions 10, 14) |
| Q9 Per-id arrays (generation; `light_page` from M5) | inside ME-3a and ME-3b; own rows in the world pool and the near field; `light_page` in the lighting pool | E11 | **own generation rows, indexed by the resident set; `light_page` in the lighting pool, an M5 input** (Decisions 9–11) |
| Q10 PF-7 (R) under deferral | (a) occupancy resident; (b) occupancy and materials resident; (c) r07's full-detail voxel slots | E2; Decision 13 (section `pf7`) | **(a) proposed; the lead rules** (Decision 13) |

Notes on the rejected options:

- **N1b** is a subset of N1a: a full neighbour implies an occupied face layer inside the extent
  (B-0010 check `n1b_not_in_n1a_bricks` = 0). Its one advantage, deciding from `full_brick_mask`
  bits alone, is kept by Decision 4 (a): the uploader may defer any subset of N1a.
- **W2** pays generation inside the tick under destruction (E5) and gains nothing on built or
  edited content, which is never regenerable (05 N1; ADR 0024's content is built). **W3** gains
  only compressed-cache bytes over W1, because 05 §4.6 keeps no uncompressed CPU copy outside the
  window, and pays regeneration on window entry from a streaming budget that is already over
  capacity at the measured demand (ARCHITECTURE §8.2).
- **Marker C** needs a schema value (ADR 0025), carries no material for a ray that reaches the brick
  and risks a consumer reading it as a material (c-gpu L4). **A chunk-entry flag** that keeps the
  Node saves no byte. A **chunk-level deferred entry** that replaces the Node of a chunk whose
  bricks are all full and deferred costs 8 B instead of 4,248 B (marker A) or 216 B (marker B), the
  cheapest form for deep solid (E9), and is reserved as F9 (c) (revision 3; revisions 1 and 2
  dismissed it together with the flag).
- **Marker A′** keeps every `brick_ref`, so an exposed deferred inline brick keeps its material
  (marker B's gap, Decision 3), but it saves at most 4 B per deferred brick, about 51% of marker
  B's saving on every terrain ring row [DERIVED ADR 0027, section `levers`], and needs the same
  rank change for `brick_id`. Marker B's remedies for the gap cost RAM or epoch bytes, not VRAM,
  so A′ is dominated in VRAM and is not reserved.
- **LOD 0 gets the residual** fails by construction: with 05's coarser-level estimate the residual
  is 0.32 B per column on LOW and negative on MID and HIGH (E8), below any LOD 0 format.
  **Enlarging the pool now** would spend the reserve on an estimate: the coarser levels, which
  decide the shortfall, are not measured until M2. **`Annular` LOD ≥ 1 rings** save 20.2–24.7%
  of the coarser levels' bytes (E12) but give up the coarser copy under finer rings, so
  pool-pressure coarsening (ADR 0006 §4) must stream the coarser level into the hole, and ADR 0020
  §12 rejects `Annular` until an ADR defines it; it is a step of Decision 14, behind the levers
  that cost only work.
- **Generation inside ME-3a and ME-3b** would change ME-3's accounting R (ADR 0026 L42) and mix
  a per-id array, whose index policy is still open (Decision 9), into a format rule; own rows keep
  both visible.

## Evidence

Tags as the ADR README. B-0010's tables are its "Results"; [DERIVED ADR 0027] numbers come from
`tools/m1/adr0027-derive.py` over B-0010's raw records (its section named in brackets).

**E1. Deferral, whole world** [MEAS B-0010 Tables 1, 2]:

- N1a with marker A takes R from 4.187 / 4.016 / 2.593 / 5.495 B per surface voxel to 2.119 /
  2.062 / 1.195 / 2.605 (W-TG / W-RUB-M1 / W-CITY / W-TG-L) and from 20.892 / 21.216 / 10.231 /
  20.053 B per column to 10.573 / 10.895 / 4.715 / 9.507. R^A_N1a is 46.1–51.4% of R; R^B_N1a is
  34.9–40.1% of R.
- N1b defers 4.5–4.7% fewer bricks than N1a and saves 89.0–93.3% of N1a's bytes.
- Every N1a brick is full (check `n1a_not_full_bricks` = 0 on every fixture), as the brief's proof
  says: a non-empty brick without a surface voxel has no empty voxel.
- N1a defers 5,129,903 / 5,130,142 / 10,756,494 / 85,617,223 bricks, of which 1,948,946 /
  1,949,166 / 6,038,499 / 32,005,377 have a payload; the rest are inline uniform.

**E2. Ring 0 per tier** [MEAS B-0010 Table 4; extremes from section `tiers`, DERIVED ADR 0027]:

| Tier | Terrain family: max R^A_N1a per column (row) | max R^B_N1a | σ over every fixture's rows | W-CITY max R^A_N1a | R^A_N1a per surface voxel, terrain max |
|---|---|---|---|---|---|
| LOW | 12.798 (W-TG-L aerial) | 10.162 | 3.353–7.229 | 4.838 | 2.238 |
| MID | 11.317 (W-RUB-M1 far from site) | 9.065 | 3.556–5.840 | 4.810 | 2.191 |
| HIGH | 10.895 (W-RUB-M1, whole fixture) | 8.500 | 3.893–5.283 | 4.747 | 2.458 |

- Rows hold only the ring's chunks inside the fixture's extent, so per-column values are over
  in-extent columns (B-0010 Table 4). W-TG and W-RUB-M1 are 8 chunk layers (12.8 m) tall and W-TG-L
  16 (25.6 m); they hold 176.4 / 176.9 / 180.2 occupied voxels per whole-world column, i.e. 4.41 /
  4.42 / 4.50 m of solid [DERIVED ADR 0027, section `levers`].
- **Modelled ring rows** (revision 4) [DERIVED ADR 0027, section `ring`]. Ring 0's chunk-entry
  table is dense (Context): 2R + 1 = 49 / 91 / 177 entries of 8 B per chunk column, 0.096 / 0.178
  / 0.346 B per LOD 0 column, 0.9 / 6.0 / 44.4 MB live per ring. The table above counts only the
  in-extent layers, so a world that fills the ring adds 0.080 / 0.162 / 0.330 B per column to the
  8-layer rows and 0.064 / 0.146 / 0.314 B to the 16-layer rows: air above and Uniform or F9 (c)
  solid below are entries only, with no payload. Adding E13's ring-edge estimate (0.109 / 0.054 /
  0.029 B on the rows below), the worst modelled terrain row is 12.972 B (W-TG and W-TG-L
  eye_aerial_25m, an exact tie) / 11.533 B (W-RUB-M1 eye_far_from_site) / 11.254 B (W-RUB-M1,
  all four views, an exact tie: the ring holds the whole fixture); without the edge estimate
  12.863 / 11.479 / 11.225 B. W-CITY's worst is 4.959 / 4.987 / 5.077 B. Per surface voxel the
  modelled rows span 1.185–2.544 B (terrain worst 2.278 / 2.234 / 2.544).
- **Ids in the modelled rows** (second and third checks of revision 4, C4-2, N1) [DERIVED ADR
  0027, section `ids`]. The generation row (Decision 10) and the `light_page` counts (E11) come
  from the in-extent rows, so for a world that fills the ring they hold only if the solid below
  the extent holds no ids in the GPU form. Below the extent the modelled rows hold 9–21 / 30–42 /
  73–85 ring layers on the terrain family (9–22 / 30–43 / 73–86 on W-CITY). If those chunks keep
  ADR 0020 §6's 512 ids each, they add 0.25 B of generation and 0.50 B of `light_page` per
  column per layer: 2.25–5.25 / 7.50–10.50 / 18.25–21.25 B of generation per column on the
  terrain rows, and Decision 10's rule would give a generation row of 6.5 / 11.5 / 22.5 B (63.9 /
  390.1 / 2,887.3 MB live) instead of 1.0 B. Two policies meet the condition:
  - an exposed-only id policy for the GPU form's arrays (Decision 9), however Decision 4 (a) is
    evaluated: b0 stays 13.5 / 12.0 / 11.5 B and the generation row 1.0 B;
  - F9 (c) entries (Decision 3) for every chunk of that solid, which needs Decision 4 (a)
    evaluated on world content. E13's ring-edge estimate then does not apply either, and the rule
    on the filled rows would give b0 = 13.0 / 12.0 / 11.5 B, with the generation row at 1.0 B
    (Decision 10 keeps 13.5 B on LOW while `vx-gpu`'s evaluation is open).
- **(c) in the ring's interior alone does not meet it** (third check of revision 4, N1; the
  second check's text said it did) [DERIVED ADR 0027, section `ids`]. The solid below the extent
  meets ring 0's own boundary: its bottom face (one chunk layer per column) and the lateral faces
  of the layers below the extent, 1.720–2.679 / 2.304–2.826 / 2.640–2.910 boundary chunk layers
  per column on the terrain rows. With Decision 4 (a) on resident data those chunks cannot see
  their outer face neighbour and keep their face bricks undeferred, so they cannot be (c):
  - kept as Uniform entries with 512 ids each (the bottom face alone adds 0.25 B of generation per
    column, above the generation row's headroom of 0.159 / 0.230 / 0.242 B), they take the largest
    generation row to 1.467 / 1.466 / 1.485 B, and the rule gives 2.0 B on every tier;
  - re-encoded as marker B Nodes whose 64 single-material face bricks keep ids (720 B per chunk
    beyond its entry), they take the worst modelled rows to 13.387 B (W-TG eye_aerial_25m) /
    12.030 B (W-RUB-M1 eye_far_from_site) / 11.766 B (W-RUB-M1 eye_site_grazing_20m, tied with
    two other views), so the rule gives b0 = 13.5 / 12.5 / 12.0 B, above MID's and HIGH's, and
    the generation row 1.5 / 1.0 / 1.0 B (largest 0.914 / 0.857 / 0.849 B).
- Marker B saves 2.052–2.636 / 2.252–2.495 / 2.395–2.497 B per column over marker A on the
  terrain family's rows; exact dedup after N1a saves 0.310–1.000 / 0.500–0.777 / 0.336–0.644 B
  per column [DERIVED ADR 0027, section `levers`].

**E3. Simulation windows** [MEAS B-0010 Table 5; per column DERIVED ADR 0027, section `ram`]: the
default window covers 61 × 61 chunk columns = 15,241,216 columns (ADR 0020 §12). R per window
column is 19.822–21.331 on the terrain family's full windows and 20.257–23.483 on windows clipped
by the extent; 10.190–10.470 on W-CITY. The largest whole window is 325,111,456 B (W-RUB-M1,
extent centre).

**E4. Rays, losslessness, checks** [MEAS B-0010 Tables 9, 10, 12]: 0 of 2,088,960 primary and
1,425,531–1,744,914 sun walks per fixture read a deferred brick's `brick_ref` or payload, under
either predicate. Regenerating 84,413–1,396,490 sampled N1a bricks and 125,586–229,857 storm
bricks gives 0 mismatches. Every storm check is 0, including "visible pending" (no deferred brick
holds a surface voxel after any blast).

**E5. DS5 under deferral** (600 carves, r = 40 voxels, as B-0008) [MEAS B-0010 Table 11; section
`storm`]:

- P1 (N1a, invalidated by `EditReport`'s `changed` and `exposure_changed`): at most 43 / 43 / 29 /
  43 exposed deferred bricks per blast; W1's extra upload (their payloads) at most 2,144 / 2,144 /
  1,840 / 2,464 B per blast and 11,104 / 11,104 / 11,632 / 11,696 B over 10 consecutive blasts.
  For comparison, copy-on-write uploads at most 34,528–37,728 B per blast (base layout).
- `exposure_changed` holds at most 51–67 bricks per blast; it is 5.64–6.68% of `changed` over the
  storm (sums).
- A brick of `changed` that was deferred (touched) numbers at most 473 / 473 / 429 / 475 per
  blast; un-deferred bricks at most 502 / 502 / 446 / 505, in at most 12 / 12 / 10 / 12 chunks.
- P3 (N1b with the neighbour invariant) un-defers 1.040–1.092× P1's bricks with 6.157–6.359× its
  W1 upload and exceeds the AABB admission bound A in 27–83 blasts per fixture; P1 exceeds A once,
  by one brick, on W-TG and W-RUB-M1.
- R^A falls over the storm on every fixture (W-TG 177,009,360 → 171,280,688 B; W-TG-L
  2,551,627,808 → 2,550,464,336 B): un-deferral never outgrew what the blasts removed.

**E6. Dedup, ids, layouts** [MEAS B-0010 Tables 6–8; section `levers`]:

- Exact dedup of every payload saves 35.5 / 35.3 / 28.8 / 38.4% of R; after N1a it saves 5.4 /
  5.9 / 14.8 / 3.1% of R^A_N1a. 0 hash-equal byte-different groups. DS5 un-shares up to 142–271
  payloads and loses up to 11,664–28,304 B of dedup per blast.
- I2 (ids only for exposed bricks) changes R by −5.58 / −5.49 / −3.64 / −6.07% (−1.165 / −1.165 /
  −0.372 / −1.218 B per whole-world column). I1 saves 2 B of generation per unexposed brick
  outside R (10,259,806 / 10,260,284 / 21,512,988 / 171,234,446 B), and 4 B more per brick for the
  M5 `light_page` projection. Exposed-only ids allocate at most 265–318 ids per blast and
  2,032–2,530 per 10 blasts.
- On partial bricks only, after N1a: `occ_aligned_8` adds 1.57 / 1.57 / 0.35 / 1.52% and
  `cell_mask_replacing_blocks` 4.32 / 4.35 / 2.09 / 3.95% of R^A_N1a, i.e. +0.145–0.171 and
  +0.376–0.474 B per whole-world column on the terrain family [DERIVED ADR 0027, section
  `levers`]. Exposed-only compaction after N1a saves 5.9 / 5.9 / 4.9 / 6.6% of R^A_N1a.

**E7. W-LIT** [MEAS B-0011]: the three CC0 scenes (fort, cliff, facade; no interior) cost R =
1.223–1.548 B per surface voxel without deferral; their hidden-brick share is 0.000–0.194. Per
column of their extent the figure is not representative (per occupied column 11.81 / 3.81 /
48.05 B). N1a and dedup were not measured on W-LIT.

**E8. Pool arithmetic** [DERIVED ADR 0027, section `pool`; inputs tagged where used]:

- Live bytes the pool can hold after the destruction reserve and allocator overhead:
  U = V · (1 − 0.10) / (1 + α) with α = 0.062 (best-fit allocator, worst moment of the LOW trace
  [MEAS r05 §4.5, simulated]; an O(1) OffsetAllocator adds up to 12.5% bin rounding [READ r05]):
  508.5 / 1,355.9 / 4,237.3 MB, i.e. 51.70 / 39.98 / 33.02 B per LOD 0 column, shared by all
  levels and the planes.
- Coarser levels at N_k = N0 for k = 1 … L − 1: with 05's bytes per LOD-k column (10.66, 8.69,
  7.42, then 7 [EST r05]) 469.8 / 1,382.9 / 4,333.5 MB; with 01's shell-only terrain figures
  (5.8, 6.2, 6.5 [MEAS r01 Table B, synthetic], then 7 [EST r01]) 388.5 / 1,102.4 / 3,272.3 MB.
- Planes at ME-6's cap: 0.5 B × the largest σ of the tier's rows × N0 = 35.5 / 99.0 / 339.0 MB.
- LOD 0's residual, before generation: (U − planes − coarser) / N0 = 0.32 / −3.71 / −3.39 B per
  column with 05's coarser levels and 8.59 / 4.56 / 4.88 B with 01's. The terrain family's
  modelled ring rows need 12.972 / 11.533 / 11.254 B (E2), so on either estimate terrain does not
  fit at the provisional presets.
- Pool needed with the modelled LOD 0 (E2), its generation array (E11) and the planes, each at its
  maximum over the tier's rows: **at least** 756.6 / 2,241.1 / 7,332.4 MB (05's coarser levels)
  or 660.6 / 1,910.1 / 6,080.2 MB (01's), against pools of 600 / 1,600 / 5,000 MB and VRAM
  reserves of 680 / 1,000 / 5,450 MB. (Revision 3, on in-extent rows: 754.6 / 2,232.4 / 7,278.0
  and 658.6 / 1,901.4 / 6,025.8 MB; revision 2 also left generation out: 744.8 / 2,201.6 /
  7,163.3 and 648.9 / 1,870.6 / 5,911.0 MB.)
- **These needs, and every shortfall derived from them, are lower bounds** (revision 4): 01's and
  05's figures predate `BrickId` and count no generation, which every resident brick carries at
  every LOD (ADR 0006 §1), and do not state the coarser rings' dense entry tables. Each 0.01 B of
  generation per LOD-k column adds 0.70 / 2.00 / 6.06 MB of pool; at LOD 0's measured maximum
  (0.841 / 0.770 / 0.758 B) it adds 58.5 / 154.0 / 459.1 MB. The coarser rings' entry tables, at
  ring 0's 0.096 / 0.178 / 0.346 B per column, add 6.7 / 35.6 / 209.4 MB [DERIVED ADR 0027,
  section `pool`].

**E9. Deep solid** [DERIVED ADR 0027 from ADR 0020 §4's layout, section `deep`]: a Node chunk whose
512 bricks are all deferred costs 4,248 B with marker A (1.037 B per column per chunk layer, 0.648
B per column per metre of depth) and 216 B with marker B (0.053 and 0.033 B); a Uniform chunk costs
8 B. The fixtures hold ≈ 4.5 m of solid per column (E2), so their ring rows do not show this.
Ring 0 is a cube (ADR 0020 §12) that reaches R = 24 / 45 / 88 chunk layers below the eye's chunk.
If those layers are Node chunks whose bricks are all full and deferred (deep solid with more than
one material per chunk, or a Uniform chunk that an edit made a Node), they cost 24.89 / 46.67 /
91.27 B per column under marker A, 1.27 / 2.37 / 4.64 B under marker B and 0.05 / 0.09 / 0.17 B as
chunk-level entries (F9 (c)), entries included. Revision 3 compared these with its b0 headroom of
0.202 / 0.183 / 0.105 B and so claimed (c) fits HIGH, which 0.17 B does not.

Revision 4 (C01, R12) [DERIVED ADR 0027, sections `deep`, `ids`]: b0 now counts ring 0's whole
entry table (E2), so a (c) entry or a Uniform entry below the content is already in b0 and costs 0
B beyond it; it is not counted again. A Node layer costs its blob beyond the entry: 1.035 B per
column per layer under marker A, 0.0508 B under marker B. Against the headroom the worst modelled
row leaves (0.528 / 0.467 / 0.246 B):

| Deep multi-material solid, ring 0's R layers | LOW | MID | HIGH |
|---|---|---|---|
| Marker A: bytes over R layers; layers that fit | 24.84; 0 | 46.58; 0 | 91.09; 0 |
| Marker B: bytes over R layers; layers that fit | 1.22; 10 | 2.29; 9 | 4.47; 4 |
| F9 (c) inside the ring: bytes beyond b0 | 0 (fits) | 0 (fits) | 0 (fits) |
| (c) with the ring's boundary, single-material face bricks | 0.513, fits by 0.015 | 0.520, exceeds by 0.053 | 0.523, exceeds by 0.278 |
| (c) with the ring's boundary, two or more materials | ≥ 4.16, exceeds by at least 3.634 | ≥ 4.22, exceeds by at least 3.748 | ≥ 4.25, exceeds by at least 4.000 |

- The boundary rows: (c) needs every brick of the chunk deferred, so with Decision 4 (a) on
  resident data a chunk on ring 0's lateral faces (8.00 / 4.35 / 2.25% of chunk columns) or bottom
  face keeps its face brick layer as a marker B Node of 208 + 512 + 64 × p B, p = 0 for
  single-material bricks (inline) or 80–1,040 B (pad16 payloads of two or more materials). With
  (a) on world content the boundary chunks are (c) too and these rows do not arise (E2).
- "Fits" in this table means within b0, i.e. within the headroom, not within Decision 10's margin
  of at least 0.1 B (third check of revision 4, N7) [DERIVED ADR 0027, section `deep`]. With that
  margin marker B fits 8 / 7 / 2 layers, and the boundary with single-material face bricks would
  take the rule to 14.0 / 12.5 / 12.0 B (LOW's fit by 0.015 B is within b0 only).
- Ids: a (c) entry holds no ids (Decision 3), so it adds no generation. A layer whose bricks keep
  ids in the GPU form (Uniform entries, i.e. Uniform chunks not made (c), and marker A Nodes) adds
  0.25 B of generation per column; the LOD 0 generation row's headroom is 0.159 / 0.230 / 0.242 B,
  so 0 such layers fit on any tier. Their `light_page` comes on top (E11). On resident data (c)
  covers only the ring's interior: over ring 0's R layers, its boundary chunks (2.919 / 2.956 /
  2.977 chunk layers per column, lateral faces and bottom face) hold 0.730 / 0.739 / 0.744 B of
  generation per column as Uniform entries, above that headroom on every tier, and 0.091 / 0.092 /
  0.093 B as marker B Nodes whose 64 face bricks keep ids (second check of revision 4, C4-2)
  [DERIVED ADR 0027, section `ids`]. The marker B Nodes' ids are within the headroom but not
  within Decision 10's margin of at least 0.1 B, which leaves room for 0.059 / 0.130 / 0.142 B: a
  re-derivation by the rule would give LOW a generation row of 1.5 B (0.932 B plus the margin) and
  keep MID and HIGH at 1.0 B (third check of revision 4, N7).
- So over ring 0's whole depth of deep multi-material solid only (c) fits on every tier: in the
  whole ring with Decision 4 (a) on world content, in the ring's interior only on resident data;
  marker B fits 10 / 9 / 4 layers and marker A none. On resident data, with the ring's boundary,
  (c) fits only on LOW and only with single-material face bricks. The fixtures do not exercise this
  (≈ 4.5 m of solid per column); `vx-gen` content with deep terrain measures it (M2, Decision 15).

**E10. Generation cost** (for W2): 80 k regenerated bricks per second per core [EST r05 N1]; LOD 0
chunk generation 1.9–2.2 ms per chunk on one thread [MEAS r05 §4.2, on 05's generator].

**E11. Per-id arrays** (revisions 3 and 4) [MEAS B-0010 `ids`; DERIVED ADR 0027, section `ids`]:

- Generation, 2 B per id: 0.661–0.841 / 0.721–0.770 / 0.746–0.758 B per ring column on the
  terrain family and 0.295–0.317 B on W-CITY, above b0's headroom (0.528 / 0.467 / 0.246 B).
  Decision 10's rule gives 1.0 B per column on every tier: 9.8 / 33.9 / 128.3 MB live at N0.
- `light_page`, 4 B per id from M5: report 04 §4.5 counts the "brick → page indirection" in the
  lighting pool at 8 / 8 / 16 MB for about 2 M bricks [EST r04]; c-gpu F2
  (`docs/research/critiques/gpu-performance.md`, quoted in ADR 0006's Context) corrected it to 10
  / 37 / 128 MB for a dense count of 2.6 / 9.4 / 32 M bricks [EST c-gpu F2]. Ring 0 alone holds
  4.13 / 13.05 / 48.63 M ids on the terrain rows, 1.59 / 1.39 / 1.52× c-gpu F2's counts: one entry
  per id needs 16.5 / 52.2 / 194.5 MB live, 1.65 / 1.41 / 1.52× c-gpu F2's line (2.1 / 6.5 /
  12.2× r04's); one entry per exposed brick 3.3 / 9.9 / 35.8 MB. The coarser levels come on top.
  These are the in-extent rows' ids; for a world that fills the ring they hold only under E2's
  id condition (the solid below holds no ids in the GPU form).
- **A claim on the VRAM reserve** (revision 4, C03). ARCHITECTURE §8.3's lighting row (0.10 / 0.20 /
  0.65 GB) leaves 5 / 0 / 10 MB over r04 §4.5's total of ≈ 95 / 200 / 640 MB. Re-sizing it within
  ME-1 for ring 0's `light_page` takes max(0, need − r04's line − slack) from the VRAM reserve: 3.5
  / 44.2 / 168.5 MB at one entry per id, 0.0 / 1.9 / 9.8 MB for exposed bricks only. The reserve is
  claimed past r04's line plus the slack, 13 / 8 / 26 MB. c-gpu F2's line alone is 2.0 / 29.0 /
  112.0 MB above r04's, against that slack, so it would claim 0 / 29 / 102 MB of the reserve by
  itself (second check of revision 4, C4-1). So keying by exposed bricks does not close MID or HIGH,
  and the lighting pool's growth is a third claimant on the reserve, beside Decision 14's transfer
  and the vista rings (Decision 10).
- The CPU store holds generation too (ADR 0020 §6): 0.309–0.811 B per window column (the W-TG
  family 0.685–0.811, W-CITY 0.309–0.313). R plus generation reaches 24.294 B per window column
  (W-TG-L, eye_aerial_25m), above ME-3b's 24 B on R alone.
- **Index** (revision 4, C04). Both generation rows (Decisions 10, 11) assume arrays indexed by
  the resident set (ring or window). M1's `vx-voxel` `IdAllocator` keeps one `u16` per id ever
  allocated, world-wide (`gens`, of length `next`; `crates/vx-voxel/src/id.rs`), and ADR 0020 §6's
  builder allocates ids as a running counter over the world. On B-0010's whole rows that is 12.5 /
  12.6 / 32.5 MB (W-TG / W-RUB-M1 / W-CITY) and 202.4 MB on W-TG-L (101,220,178 ids, 0.754 B per
  whole-world column), against the near-field row's 15.2 MB: an array that grows with the world,
  which PF-8 ("no O(world) memory") rules out.
- Deep solid: a Uniform chunk takes 512 ids (ADR 0020 §6). If every deep brick keeps an id,
  generation adds 0.25 B and `light_page` 0.50 B per column per chunk layer: 6.00 / 11.25 / 22.00 B
  and 12.00 / 22.50 / 44.00 B per column over ring 0's 24 / 45 / 88 layers below the eye's chunk.

**E12. `Annular` rings and extra vista rings** (revisions 3 and 4) [DERIVED ADR 0027, sections
`annular`, `vista`]:

- `Annular` (05 §4.1's LOW option; ADR 0020 §12 rejects it until an ADR defines it): ring k drops
  the LOD-k chunk columns that ring k − 1 covers, R² of (2R + 1)², a share of 0.2399 / 0.2445 /
  0.2472 of every coarser level, or 0.2016 / 0.2233 / 0.2361 if one LOD-k chunk is kept on each
  side for the transition band and hysteresis [ASSUMPTION ADR 0027]. It saves 92.4–110.0 /
  290.4–318.1 / 911.5–954.4 MB of pool at 01's figures, against Decision 10's shortfall of at
  least 68.6 / 338.0 / 1,154.0 MB, and 111.7–133.0 / 364.4–399.0 / 1,207.2–1,264.0 MB at 05's,
  against at least 164.6 / 669.0 / 2,406.3 MB.
- At 01's figures it leaves LOW at most 41.4 MB (R²) or 23.8 MB (with the overlap) and leaves MID
  short by at least 19.9 / 47.5 MB and HIGH by at least 199.6 / 242.5 MB; at 05's it closes no
  tier (LOW short by at least 31.6 / 52.8 MB). The shortfalls are lower bounds (E8), so LOW stays
  closed only while the coarser levels' generation per LOD-k column stays below 0.686 B (R²) or
  0.332 B (with the overlap), with the coarser rings' dense entry tables (0.096 B per LOD-k
  column) counted (0.782 / 0.428 B without them; second check of revision 4, C4-8), against LOD
  0's measured 0.841 B. (Revision 3's "closes MID without the overlap, 0.1 MB left" is withdrawn:
  any coarser-level generation removes that margin.)
- The share is a share of columns, but rings are cubes (ADR 0020 §12): a LOD-k column is dropped
  only where its content lies inside ring k − 1's vertical span, ±R chunks of LOD k − 1 (for k =
  1, ±38.4 / ±72.0 / ±140.8 m). With more relief, such as ADR 0023's cliffs, less is saved: the
  savings above assume content within that span.
- One extra vista ring at the frozen ring size costs 81.2 / 280.2 / 1,060.0 MB of pool at 7 B per
  column [EST r01] (64.9 / 217.6 / 809.7 MB under `Annular` with the overlap), i.e. 68.8 / 237.4 /
  898.3 MB live. ADR 0023 §12 item 8 gives 40.7 / 162.7 / 650.8 MB live under 05's full windows
  and 30.5 / 122.0 / 488.1 MB under 01's annular estimate, computed before the ring-shape
  correction (Context): the live ring is 1.69 / 1.46 / 1.38× its first figures and 2.26 / 1.95 /
  1.84× its second, and the pool factor (1 + α)/(1 − ρ) = 1.180 accounts for the rest of the gap
  to the pool bytes.
- The world pool holds no extra ring on either estimate (E8), so extra rings come from the VRAM
  reserve or not at all. After Decision 14 transfers the shortfall, the reserve has room for at
  most 7 / 2 / 4 whole extra rings at 01's figures and 6 / 1 / 2 at 05's (upper bounds, since the
  shortfalls are lower bounds); on MID, 05's shortfall plus three rings is at least 1,509.5 MB
  against a reserve of 1,000 MB.
- **Third claimant** (revision 4, C03): re-sizing the lighting row for `light_page` (E11). With
  one entry per id, the reserve left after the shortfall and that claim is at most 607.9 / 511.9
  MB on LOW (at most 7 / 6 rings), 617.8 / 286.8 MB on MID (2 / 1) and 4,127.4 / 2,875.2 MB on
  HIGH (3 / 2), at 01's / 05's figures; with exposed bricks only, HIGH keeps at most 4 / 2 rings.
  These are upper bounds, since the shortfalls are lower bounds (third check of revision 4, N3).

**E13. Ring edges** (revisions 3 and 4) [EST ADR 0027, sections `edges`, `ring`; DERIVED, section
`deep`]:

- Decision 4 (a) leaves a brick undeferred when it cannot see a face neighbour. On ring 0's
  lateral faces, with (a) on resident data, such bricks lie in 1.02 / 0.55 / 0.28% of ring columns:
  ≈ 0.111 / 0.059 / 0.030 B per column at the tier's largest deferred payload bytes if edge
  columns hold their row's average, and 0.109 / 0.054 / 0.029 B on the worst modelled rows. B-0010
  evaluated N1a on whole-world content, so its rows do not hold this cost; revision 4 adds it to
  the modelled rows that set b0 (E2, Decision 10), since Decision 12's protocol measures it
  whenever (a) is evaluated on resident data.
- Ring 0 follows the view and the simulation window follows a `FocusPoint` (ADR 0020 §12). LOW's
  ring 0 (49 chunks wide) lies inside the window (61), whose CPU store holds the neighbours, only
  while the ring's centre chunk c_0 is within 6 chunks (9.6 m) of the focus point's chunk on each
  horizontal axis; c_0 lags the view's chunk by up to h = 1 chunk (it moves when their Chebyshev
  distance exceeds h, ADR 0020 §12), so the condition is on c_0, not on the view's chunk (third
  check of revision 4, N4). The builder view can break it. MID's (91) and HIGH's (177) rings are
  wider than the window.
- The ring's bottom face in deep solid is the same case: one undeferred brick layer, 1.25–16.25 B
  per column if its bricks hold two or more materials (pad16 payloads of 80–1,040 B per 64
  columns); E9 sizes both faces under (c). The fixtures' rows hold the analogue at the extent
  floor, whose bricks are never deferred because outside the extent counts as empty.
- **Upload order** (revision 4). On resident data a chunk uploaded before a face neighbour cannot
  see that face. If the deferred set never grew after upload, Morton order would leave the bricks
  on up to three faces of a chunk undeferred: 169 of 512 bricks (33.0%), far above the edge
  estimate. Decision 4 (b) therefore re-evaluates a chunk's face when its neighbour becomes
  resident, so with every ring-0 chunk resident only the ring's boundary stays undeferred.

## Decision

### 1. Predicate: N1a

A non-empty LOD 0 brick may be deferred iff it holds no surface voxel (Table A's rule; outside the
extent counts as empty). Such a brick is full (E1). N1a's set is exactly the bricks that ADR 0020
§8's lists can expose, so invalidation is exact under P1 (E4, E5). N1b and the neighbour invariant
are rejected as the definition (Options); any subset of N1a may be deferred (Decision 4 (a)).

### 2. Placement: W1, GPU pool only, from M3

- The GPU pool form (`vx-gpu`, M3) drops the payloads of deferred bricks. The CPU store
  (`vx-voxel`, `vx-world`), disk and streaming keep every payload; the CPU store never holds a
  PENDING brick, so physics, `EditReport` counts, `content_hash` and ST-6 are unchanged by
  construction, and simulation state cannot depend on deferral.
- W1 applies to all content (generated, built, edited, authored): it needs no regenerability.
- **W2 and W3 are rejected for M2–M4.** Under DS5, W2 must regenerate up to 475 touched deferred
  bricks before the apply (ADR 0010 §5) and up to 505 un-deferred bricks in up to 12 chunks per
  blast (E5): 5.94–6.31 core-ms at 80 k bricks/s per core [DERIVED ADR 0027 from EST r05], or
  22.8–26.4 core-ms with chunk-granular generation at 1.9–2.2 ms per chunk [DERIVED ADR 0027 from
  MEAS r05], all in the blast's tick, against LOW's 14.5 core-ms of headroom at the streaming
  target (none at the measured demand; DE-3 already needs 2.1–3.8 of it, ADR 0022 L39). W2 also
  needs a pure per-brick generator, a pristine flag and a `content_hash` rule, and saves nothing on
  built content. **Reopening rule:** a new ADR may adopt W2 or W3 only if ME-3b (Decision 12)
  fails on M2 content and B-STR-11 (05 §8, "N1 exposure cost") measures on `vx-gen` a regeneration
  cost whose per-blast worst case (DS5 here: 505 bricks, 12 chunks) fits the edit headroom left
  after DE-3 at the measured streaming demand.

### 3. Marker: A in the GPU form; A, B and a chunk-level entry reserved at M1 (freeze item F9)

- **From M3 (GPU pool form):** a deferred payload brick's `brick_ref` is `0x8000_0000 |
  0x4000_0000 | m`: bit 31 inline, **bit 30 PENDING**, bits 0–15 the brick's majority material
  (ties to the smallest `MaterialId`, ADR 0020 §9's rule). Its `full_brick_mask` bit stays set,
  its `brick_id` stays, and its payload is not in the pool. A deferred inline uniform brick is
  unchanged (it has no payload; PENDING is not set). Occupancy stays exact.
- **Freeze item F9 (requested of ADR 0020's owner, AR-18), "frozen (reserved)":** before the M1
  freeze ADR 0020 §4 reserves, for the GPU pool form only,
  - (a) inline `brick_ref` bit 30 = PENDING, with the meaning above (marker A);
  - (b) header `word0` bit 4 = "deferred mask present": a 64 B `deferred_brick_mask` (N2 order)
    follows `full_brick_mask`; deferred bricks are absent from `brick_ref` and `brick_id`, whose
    rank becomes popcount(nonempty ∧ ¬deferred); header word 3 bits 0–15 hold a fallback material
    for PENDING reads (marker B);
  - (c) (revision 3) a chunk-level deferred entry: a chunk entry of kind 1 (Uniform) with one
    reserved bit set, for a chunk whose 512 bricks are all full and deferred, whether the CPU store
    holds it as a Node (deep multi-material solid) or as a Uniform chunk (deep single-material
    solid; second check of revision 4, C4-3); bits 16–31 hold the fallback material (a Uniform
    chunk's own material), and the GPU form holds no ids for the chunk (as under marker B): **bits
    32–63 hold `u32::MAX`, the value of `BrickId::INVALID`, never 0** (revision 4; id 0 is a valid
    id, ADR 0020 §6). It costs 8 B where marker A costs 4,248 B and marker B 216 B (E9), and that
    entry is one of ring 0's dense entry table, which b0 already counts (E2; it is not counted
    again). For a Uniform chunk it costs no byte more than its Uniform entry and drops its 512 ids
    from the GPU form's per-id arrays (E2, E9). On exposure the uploader replaces it by the chunk's
    own form: a marker B Node (`word0` bit 4) for a chunk that is a Node in the CPU store, so for
    such chunks (c) is used only with marker B; the Uniform entry (its material and base B) for a
    chunk that is Uniform in the CPU store, whose bricks are inline, so none is PENDING. The
    exposing epoch need not carry that entry: ADR 0021 §2's `entries` lists only chunks whose
    logical entry was written in the transition, and a chunk that stays Uniform while a neighbour's
    edit exposes it is not among them. The uploader takes B as the `kept` EXPOSURE entry's id minus
    that brick's N2 index (the brick at N2 index i of a Uniform chunk has id B + i, ADR 0020 §4,
    §6), or keeps B from the entry it replaced, which it needs anyway if it restores the entry
    without an epoch (on resident data, Decision 4 (b)'s gap: a face neighbour's eviction) (third
    check of revision 4, N2). ADR 0020's owner picks the bit; ADR 0020 §4 keeps entry kind 3 for
    "not resident" (M2) and lets reserved entry bits change only by revising or superseding ADR
    0020, so (c) after the freeze needs a superseding ADR.
  - (d) (revision 4) **the id a deferred brick's hit writes:** a ray hit on a PENDING brick, on a
    brick of an F9 (c) entry, or on a marker B deferred brick (which has no `brick_id`) writes
    `BrickId::INVALID` to the visibility buffer, and history keyed by (`BrickId`, generation) (ADR
    0006 §1) treats `INVALID` as "no history", i.e. a disocclusion. A marker A PENDING brick keeps
    its id but is shaded with the marker's fallback, so its history must not carry over when its
    payload arrives under the same id (Decision 5). A reader never forms B + i from a (c) entry
    (`u32::MAX` + i would wrap to id i − 1). No valid id aliases the sentinel: `vx-voxel` bounds a
    Uniform base at `MAX_UNIFORM_BASE` = `u32::MAX` − 512, so B + 511 ≤ `u32::MAX` − 1
    (`crates/vx-voxel/src/entry.rs`, whose decoder rejects a larger base), and `IdAllocator` never
    allocates `u32::MAX` (`crates/vx-voxel/src/id.rs`). ADR 0020 §4's text does not state that
    bound, which ADR 0021's VR7 cites as §4's, so AR-18 asks ADR 0020's owner to add it with the
    sentinel rule.
  - Serialised blobs and entries (standalone, disk) and the CPU store never set them, and their
    decoders keep rejecting them (ADR 0020 §4's rules for serialised blobs are unchanged). The CPU
    twin (`vx-raycast`) accepts them in the GPU form from M3, for parity (ADR 0020 §11).
- **Marker B is decided at M3** with B-ISA (its rank change against ADR 0005 §5's rule) and B-RES
  on M2 content. It saves 2.05–2.64 B per LOD 0 column over A on the terrain family (E2) and its
  cost grows about 20× slower with solid depth (E9). **Rule:** if ME-3a (ii) fails on `vx-gen`
  content with deep terrain (cliffs, castle mounds: ADR 0023's world reference) under marker A,
  marker B is adopted at M3 ahead of Decision 14's order, with (c) for chunks whose bricks are all
  deferred, provided B-ISA does not reject it. Over ring 0's depth of deep multi-material solid,
  against the headroom the worst modelled row leaves (0.528 / 0.467 / 0.246 B), marker A fits no
  layer (24.84 / 46.58 / 91.09 B per column beyond the entries) and marker B fits 10 / 9 / 4 of
  24 / 45 / 88 layers (1.22 / 2.29 / 4.47 B over all of them). (c) costs 0 B beyond b0, whose
  dense entry table already holds its entries, so it fits on every tier wherever it applies: the
  whole ring with Decision 4 (a) on world content, the ring's interior on resident data. On
  resident data, with the ring's boundary (E9, E13), it fits only on LOW with single-material face
  bricks (0.513 B, by 0.015 B: within b0, not within Decision 10's 0.1 B margin, E9) and exceeds
  MID by 0.053 B and HIGH by 0.278 B, and with two or more materials every tier by at least 3.634
  / 3.748 / 4.000 B (revision 4; revision 3 claimed (c) fits HIGH, which it did not: 0.17 B
  against 0.105 B).
  **Gap (revision 2):** marker B also removes deferred inline bricks from `brick_ref`, and F10
  (Decision 5) carries content only for payload bricks, so the renderer has no material for an
  exposed deferred inline brick. Adopting marker B therefore also needs either F10 extended to
  `Uniform(m)` content for full bricks of Node chunks (an amendment of ADR 0021, after the freeze
  through a superseding ADR) or a renderer-side copy of those bricks' `brick_ref` entries (4 B
  each); the M3 decision names which. (c) has the same gap for a chunk that is a Node in the CPU
  store, and there the copy would hold 2,048 B of refs per chunk, so with (c) the F10 extension is
  the remedy (revision 3); a Uniform chunk's (c) entry holds its material, so it has no gap.
- Marker A′ and marker C are not reserved (Options).

### 4. GPU-form rules (`vx-gpu`, M3)

- (a) **Which bricks.** The uploader may defer any subset of the N1a set, evaluated on the world
  content it uploads from. A face-layer voxel it cannot see counts as empty, so a brick next to
  missing data is not deferred. Subsets that need only `full_brick_mask` bits (N1b) are allowed.
  On data that is resident only, (a) leaves ring 0's lateral edge bricks undeferred (≈ 0.111 /
  0.059 / 0.030 B per column; 0.109 / 0.054 / 0.029 B on the worst modelled rows, which b0 counts
  since revision 4) and, in deep solid, the brick layer at the ring's bottom face (1.25–16.25 B
  per column if multi-material), which (c) cannot hold (E9, E13; revision 3). For the same reason
  the chunks of the solid below the content on ring 0's boundary cannot be (c), so on resident
  data the generation row's no-ids condition needs exposed-only ids (E2, Decision 10; third check
  of revision 4, N1). Evaluating (a) on world content at ring 0's boundary reads the face layers of
  the chunks just outside the ring, which on MID and HIGH lie outside the simulation window (E13);
  that read is part of (e)'s cost.
- (b) **When.** The deferred set of a chunk is computed when its blob is uploaded whole (image,
  stream-in, re-upload) and shrinks under epoch transitions: a deferred brick leaves it when it
  appears in `changed` (its new content arrives by copy-on-write), in `retired`, or in `kept` with
  EXPOSURE (its content arrives with the epoch, Decision 5). **It may also grow** (revision 4):
  with (a) on resident data, `vx-gpu` re-evaluates a resident chunk's face when the face-neighbour
  chunk becomes resident, and may then drop the payloads of bricks that (a) now defers. That
  needs no epoch content (the pool drops bytes it holds). Without it, upload order alone would
  leave up to 169 of a chunk's 512 bricks undeferred (E13), and ME-3a's two upload orders
  (Decision 12) would differ by far more than the ring-edge estimate.
  **Gap (revision 2):** (a) counts a face layer the uploader cannot see as empty, but (b) shrinks
  the set only under epoch transitions. When a face-neighbour chunk leaves LOD 0 residency (ring
  motion, pool-pressure coarsening), a deferred brick on that face is no longer covered by (a)'s
  rule, and a ray reaching it from the coarser level reads PENDING. `vx-gpu` (M3) either
  un-defers such bricks on the eviction or evaluates (a) on world content rather than on resident
  data, with a test that moves the ring. E4's 0 PENDING reads cover whole-world LOD 0 walks only,
  with no ring boundary and no LOD transition.
- (c) **PENDING reads.** A ray that reads a PENDING brick shades it as uniform solid of the marker's
  material (ADR 0007 §1; c-gpu L4), writes `BrickId::INVALID` to the visibility buffer (Decision 3
  (d); likewise for a brick of an F9 (c) entry and a marker B deferred brick) and increments
  `pending_reads`. Expected 0 on every view (E4); a non-zero count on a fixture view is a defect
  explained ray by ray.
- (d) Deferral is presentation only, so it may differ per tier (R1); no simulation-facing code
  reads the GPU form.
- (e) **Cost** (revision 3). Evaluating N1a at upload reads each candidate brick's six face
  layers, neighbour bricks included, on the streaming path, where LOW is already over capacity at
  the measured demand (ARCHITECTURE §8.2). It is not measured; `vx-gpu` measures it with B-STR-5
  (M3; Decision 15). If it does not fit, the uploader defers the N1b subset, which needs only
  `full_brick_mask` bits and saves 89.0–93.3% of N1a's bytes (E1).

### 5. Epoch content for exposure: ADR 0021 amendment request (freeze item F10)

- **AR-17 (to ADR 0021's owner):** a `kept` entry with EXPOSURE whose brick is full and
  multi-material at `to` (a payload brick with `full = 1`) carries its canonical payload in
  `payloads`, as `changed` does. The owner states its composition under coalescing (the content is
  unchanged while the brick stays in `kept`), its bytes and its tests (ADR 0021 §3 rule 2), and
  raises the format number.
- **Why.** Under W1 the renderer must upload an exposed deferred payload in the epoch that shows
  the edit (DE-3, DE-6). It cannot read the simulation store (ADR 0006 §6) or regenerate; a
  renderer-side RAM copy of the ring's deferred payloads would cost R − R^A_N1a of the ring (e.g.
  74,241,968 B on W-TG's LOW grazing ring [DERIVED ADR 0027 from MEAS B-0010 Table 4]).
- **Cost.** The exactly needed part is ≤ 2,464 B per blast (E5). The rule over-approximates it (it
  also carries bricks the renderer held resident): ≤ |`exposure_changed`| × 1,040 B, the largest
  pad16 payload of a full brick (ADR 0020 §3, section `inputs`), i.e. ≤ 69,680 B per DS5 blast
  [DERIVED ADR 0027]. The content is a function of simulation state, so it is deterministic.
- **Deadline.** Before the M1 freeze (a revision of ADR 0021) or, after it, by M3 through a
  superseding ADR (ADR 0021 §3 rule 2). Without it W1 cannot ship and the pool holds R.
- **ADR 0021's earlier rejection.** ADR 0021 chose "EXPOSURE carries no content" because content
  on `kept` entries broke P5 for an exposure-kept brick inside a still-Uniform chunk merged onto
  an image (its Q1 options table). AR-17 carries content only for multi-material bricks, which a
  Uniform chunk cannot hold, so that case does not arise; ADR 0021's owner confirms P5 with the
  model of its Verification.
- **If marker B or F9 (c) is adopted at M3** (Decision 3), F10 also needs `Uniform(m)` content
  for an exposed full single-material brick of a Node chunk. That brick is not inside a
  still-Uniform chunk either, so the P5 case still does not arise. ADR 0021's owner may take it
  into F10 before the freeze; after the freeze it needs a superseding ADR (revision 3).

### 6. Exposure budget under destruction

- **CPU:** 0 regenerated bricks and 0 generator core-ms per tick (W1). The epoch producer copies
  the payloads of Decision 5: ≤ |`exposure_changed`| bricks per tick.
- **Upload:** exposure content and the 4 B `brick_ref` patch per un-deferred brick count inside
  DE-2's per-frame cap, with an allocation of **2% of DE-2: 160 / 320 / 640 KB per frame** [ALLOC
  ADR 0027]. Derivation: at DE-3's 2,133 changed bricks per tick and DS5's largest exposure ratio
  (6.68%), 142.6 exposure-changed bricks per tick [EST ADR 0027] at ≤ 1,040 B each is ≤ 148,279 B,
  92.7% of LOW's allocation; DS5's bound (69,680 B per blast) is 43.5% of it; DS5's measured W1
  part is ≤ 2,464 B per blast and ≤ 11,696 B per 10 blasts (E5) [DERIVED ADR 0027, section
  `storm`]. Patches: ≤ 172 B per DS5 blast.
- **Pool:** un-deferred payloads draw on the 10% destruction reserve (ADR 0006 §4); under DS5,
  R^A falls over the storm on every fixture (E5).
- **Measured and estimated.** Bricks and bytes per blast are measured on DS5 (class a); the rate at
  DE-3's admission limit is an estimate; upload time is not measured (no GPU): B-COW-1 and B-STR-5
  at M3 on the owner's RTX 4080, tier hardware at M8, with DE-2's meters.
- **The bar for any W2 or W3 proposal** (per DS5 blast, E5): ≤ 475 touched bricks regenerated
  before the apply, ≤ 43 exposed bricks before the epoch, ≤ 12 chunks, ≤ 258,560 voxels and ≤
  31,568 payload bytes.

### 7. Dedup

- **Serialised blobs and disk: rejected.** ADR 0020 §4 requires contiguous N2-ordered payloads;
  zstd already takes repetition on disk (05 §4.3).
- **GPU pool: deferred to M3** as an allocator policy (absolute granule offsets in a pool, ADR 0020
  §4; refcounts on the CPU side). Adopted only if B-RES on M2 content shows Decision 10's LOD 0 row
  exceeded with the chosen marker and dedup's saving after N1a, net of the storm's un-sharing,
  closes the excess. Evidence now: 3.1–5.9% of R^A_N1a on the terrain family and 14.8% on W-CITY
  (E6), 3.6 / 20.0 / 50.8 MB of pool at the smallest ring-row saving [DERIVED ADR 0027].
- **CPU store (RAM): deferred to the M2 `vx-world` ADR** as a lever for ME-3b: 28.8–38.4% of R on
  every payload (E6), but on fixtures whose generator repeats payloads; `vx-gen` content decides.
- Exactness: byte equality, never hash-only (E6).

### 8. Layout candidates: versioned GPU pool options, decided by B-ISA at M3

`occ_aligned_8` and `cell_mask_replacing_blocks` are **not adopted before the freeze and are not
freeze items.** They become GPU pool layout variants applied at upload to partial payload bricks
only (a full brick has no `occ` and an all-ones cell mask), versioned by the pool layout of
`vx-gpu`; ADR 0020 §3's CPU format is unchanged. B-ISA (M3) keeps or drops each by ADR 0005 §5's
rule, with the bytes after N1a (E6). Against Decision 10's b0 on the terrain family's ring rows
[DERIVED ADR 0027, section `levers`]: the cell mask adds 0.423–0.604 / 0.445–0.517 / 0.398–0.474 B
per ring column (LOW / MID / HIGH) and takes each tier's worst modelled row over b0 (by 0.0762 /
0.0505 / 0.2281 B); `occ_aligned_8` adds 0.156–0.202 / 0.163–0.183 / 0.150–0.171 B and fits (by
0.3260 / 0.2841 / 0.0745 B). Adopting the cell mask therefore needs a re-split by Decision 10's
rule (14.0 / 12.5 / 12.0 B), paid by marker B's or dedup's saving or by Decision 14's order;
`occ_aligned_8` uses most of HIGH's headroom, and there it fits by less than the rule's 0.1 B
margin, so re-applying the rule with it would give 12.0 B (third check of revision 4, N7).
(Revision 4: b0 rose with the modelled ring rows, E2. Against revision 3's b0 and
in-extent rows, `occ_aligned_8` exceeded b0 on LOW by 0.0002 B and on HIGH by 0.0663 B, fitting
MID by 0.0004 B, and the cell mask exceeded it by 0.4024 / 0.3342 / 0.3689 B. Revision 1 compared
E6's whole-world deltas with the ring-row headroom.)
Exposed-only compaction (−4.9 to −6.6% of R^A_N1a, E6) waits for its per-edit cost (ADR 0026 L46),
also at M3.

### 9. Exposed-only ids: not adopted at M1; an M2 input

- ADR 0006 §1 and ADR 0020 §6 stand at the freeze: every non-empty brick has an id.
- In the GPU form, marker B (if adopted) drops deferred bricks' ids from the pool without the
  policy: 0 walks read them (E4).
- For the CPU store, the M2 `vx-world` ADR decides it as a RAM lever with: −0.372 to −1.218 B per
  column and −3.64 to −6.07% of R (I2); 2 B of generation per unexposed brick outside R and 4 B of
  the M5 `light_page` (I1); EXPOSURE turning from "carries the unchanged id" (ADR 0021) into an
  allocation, up to 318 per blast and 2,530 per 10 blasts (E6); and a re-run of B-ID-1 (ADR 0026
  L47).
- **Per-id arrays on deep content** (revision 3, E11). Each id carries 2 B of generation, and from
  M5 4 B of `light_page` if that array is indexed by id. With deep solid every Uniform chunk's 512
  ids cost 0.25 + 0.50 B per column per chunk layer: 6.00 + 12.00 B per column over LOW's ring 0
  depth, six times Decision 10's generation row on its own. The M2 `vx-world` ADR and `vx-gpu`
  (M3) therefore decide, on `vx-gen` content with deep terrain, whether these arrays are indexed by
  exposed-only ids (I1, I2) or paged by the ids the GPU form holds; one entry per id over every id
  does not fit deep content. In the GPU form an F9 (c) entry holds no ids (Decision 3), so deep
  solid as (c) adds no generation wherever (c) applies: the whole ring with Decision 4 (a) on
  world content, the ring's interior only on resident data, where the boundary chunks keep ids
  (E2, E9); the LOD 0 generation row has room for no chunk layer whose bricks keep ids (0.159 /
  0.230 / 0.242 B against 0.25 B per layer, E9). So with (a) on resident data the generation row
  holds for a world that fills the ring only with exposed-only ids in the GPU form's arrays
  (third check of revision 4, N1).
- **Index scope: a condition on the M2 `vx-world` ADR and on `vx-gpu`** (revision 4, C04). The
  generation rows of Decisions 10 and 11 hold only if each array is indexed by the resident set
  (ring 0 in the GPU, the simulation window in the CPU store), not by every id ever allocated.
  M1's `IdAllocator` keeps one `u16` per id ever allocated, world-wide: 202.4 MB of generation on
  W-TG-L's whole world (E11), which grows with the world against PF-8. The M2 `vx-world` ADR
  states how the CPU store's array is bounded by the window (compact ids assigned at residency,
  as ADR 0006 §1 reads, a remap, or paging), and `vx-gpu` does the same for the pool's array; if
  either cannot, its generation row is re-derived by Decision 10's rule on what it does hold and
  PF-8's risk is recorded (STATUS).

### 10. VRAM world pool split per tier

ME-1's caps and the world pool rows (0.60 / 1.60 / 5.0 GB) do not change. Inside the pool, the
measured component gets its measured worst case and the unmeasured component the residual:

- **Rule.** LOD 0's allocation b0 is the terrain family's worst modelled ring row per ring-0
  column (E2: R^A_N1a in the extent, plus ring 0's dense entry table outside it, plus E13's
  ring-edge estimate, which Decision 12's protocol measures whenever Decision 4 (a) is evaluated
  on resident data) plus at least 0.1 B, rounded up to a multiple of 0.5 B: **13.5 / 12.0 / 11.5 B
  per column** (revision 4; revision 3 took the in-extent rows only: 13.0 / 11.5 / 11.0 B). The
  entry table alone gives 13.0 / 12.0 / 11.5 B (worst filled rows 12.863 / 11.479 / 11.225 B);
  LOW's further 0.5 B comes from E13's ring-edge estimate (12.972 B), an [EST]. LOD 0's generation
  array gets its largest measured value by the same rule: **1.0 B per ring column** on every tier
  (E11; revision 3). That value comes from the in-extent rows, so it holds for a world that fills
  the ring only if the solid below the content holds no ids in the GPU form (E2; second and third
  checks of revision 4, C4-2, N1). Two policies meet that: exposed-only ids for the GPU form's
  arrays (Decision 9), however Decision 4 (a) is evaluated; or F9 (c) entries for every chunk of
  that solid, which needs Decision 4 (a) evaluated on world content, since on resident data the
  chunks on ring 0's own boundary (its bottom face, the lateral faces of the layers below the
  content) cannot be (c). On world content E13's estimate does not apply and the rule would give
  b0 = 13.0 / 12.0 / 11.5 B, so the b0 above covers either evaluation. (c) in the ring's interior
  alone meets neither row: with the boundary chunks as Uniform entries with ids the rule gives a
  generation row of 2.0 B on every tier, and as marker B Nodes b0 = 13.5 / 12.5 / 12.0 B (above
  MID's and HIGH's) with a generation row of 1.5 / 1.0 / 1.0 B (E2). If every chunk of that solid
  keeps ADR 0020 §6's 512 ids, the rule gives 6.5 / 11.5 / 22.5 B. Planes take ME-6's cap at the
  tier's largest σ. The allocator takes α = 6.2% of live bytes and ADR 0006 §4 10% of the pool.
  The coarser levels take the rest.
- **What "fits" means** (third check of revision 4, N7). Content fits an allocation (b0, or the
  generation row) when its bytes stay within it; for b0, ME-3a (ii) then passes. Decision 10's rule
  sets an allocation at least 0.1 B above the rows it is derived from, so content that fits by
  less than 0.1 B would raise the allocation when the rule is re-applied with it; where that
  happens this ADR names the value the rule would then give (E9, Decision 8).
- **Why LOD 0 gets its measured need:** it is the only level measured; destruction happens there
  and its bytes are set by Decisions 1–3; the coarser levels' bytes depend on choices still open
  (shell-only encoding, ADR 0005 §4; B-FAR's O2; visibility-driven residency, B-RES; levels and q,
  the M8 ADR), and the residual rule fails by construction (Options).
- **Where the per-id arrays live, and which row pays** (revision 3; ADR 0006 §1):
  - generation in the GPU: a dense array in the world pool, indexed by the ids the GPU form holds
    within the resident set (Decision 9's condition), with no ids for the solid below the content
    (E2's condition); LOD 0's share is the generation row below; the coarser levels' share is inside
    "the rest", so B-FAR's and B-RES's per LOD-k target includes it, while 01's and 05's figures
    predate `BrickId` and count none [READ r01, r05], so the shortfalls below are lower bounds;
  - `light_page` in the GPU (M5): the lighting pool, where report 04 §4.5 counts it (8 / 8 / 16 MB
    for about 2 M bricks), corrected by c-gpu F2 to 10 / 37 / 128 MB for 2.6 / 9.4 / 32 M bricks.
    One entry per id needs 16.5 / 52.2 / 194.5 MB live at ring 0 alone (under E2's condition),
    one per exposed brick 3.3 / 9.9 / 35.8 MB (E11): an input to the M5 lighting ADR (ADR 0014;
    O9, B-L14), which keys `light_page` by exposed bricks or re-sizes the lighting pool within
    ME-1. The lighting row has 5 / 0 / 10 MB of slack, so the reserve is claimed past r04's line
    plus that slack (13 / 8 / 26 MB), and either way MID and HIGH take from the VRAM reserve: 44.2
    / 168.5 MB per id, 1.9 / 9.8 MB for exposed bricks (LOW 3.5 / 0.0 MB), ring 0 alone;
  - generation in the CPU store: the near-field row (Decision 11), under Decision 9's condition
    (the window's deep Uniform chunks: Decision 11).
  ME-3a and ME-3b stay on R's bytes; the arrays are rows of the splits, not part of ME-3.

| MB (live unless stated) | LOW | MID | HIGH | Evidence |
|---|---|---|---|---|
| World pool (ME-1 row) | 600.0 | 1,600.0 | 5,000.0 | [ALLOC SYN §5.4] |
| Destruction reserve, 10% | 60.0 | 160.0 | 500.0 | [ALLOC] ADR 0006 §4 |
| Allocator overhead, 6.2% of live | 31.5 | 84.1 | 262.7 | [MEAS r05 §4.5, simulated] |
| LOD 0 ring 0, GPU form: b0 × N0 (entry table included) | 132.8 | 407.0 | 1,475.7 | [DERIVED ADR 0027 from MEAS B-0010; EST E13 on LOW] |
| LOD 0 generation: 1.0 B × N0 (no ids below the content, E2) | 9.8 | 33.9 | 128.3 | [DERIVED ADR 0027 from MEAS B-0010] |
| Attribute planes: 0.5 B × σ_max × N0 | 35.5 | 99.0 | 339.0 | [ALLOC ADR 0023] × [MEAS B-0010] |
| LOD ≥ 1 rings: the rest | 330.3 | 815.9 | 2,294.3 | [DERIVED ADR 0027] |
| … per LOD-k column (target for B-FAR and B-RES, generation and entry tables included) | 5.60 B | 4.81 B | 4.47 B | [DERIVED ADR 0027] |
| … mean of 05's figures over the tier's levels | 7.96 B | 8.15 B | 8.44 B | [EST r05] |
| … mean of 01's shell figures over the tier's levels | 6.58 B | 6.50 B | 6.38 B | [MEAS r01 Table B, synthetic; 7 B for k ≥ 4, EST r01] |
| Shortfall in pool bytes at 01's / 05's figures, **a lower bound** (no coarser-level generation or entry tables) | ≥ 68.6 / 164.6 | ≥ 338.0 / 669.0 | ≥ 1,154.0 / 2,406.3 | [DERIVED ADR 0027] |
| … added per 0.01 B of generation per LOD-k column | 0.70 | 2.00 | 6.06 | [DERIVED ADR 0027] |
| … at LOD 0's measured generation (0.841 / 0.770 / 0.758 B) | 127.1 / 223.1 | 492.0 / 823.0 | 1,613.1 / 2,865.4 | [DERIVED ADR 0027; ASSUMPTION ADR 0027: LOD 0's generation per column at every level] |
| VRAM reserve (ME-1, ARCHITECTURE §8.3) | 680 | 1,000 | 5,450 | [ALLOC] |

On either estimate the coarser levels exceed their share. The shortfall's lower bound fits
inside the VRAM reserve on every tier, and so does its value at LOD 0's generation density, so
ME-1 holds if Decision 14 reaches its reserve-transfer step (step 6), unless the coarser levels'
generation is far denser than LOD 0's or the reserve's other claimants (below) take what the
transfer needs. (Revision 3's split, on in-extent rows: LOD 0 127.8 /
390.1 / 1,411.6 MB, the rest 335.2 / 832.9 / 2,358.4 MB, 5.68 / 4.91 / 4.59 B per LOD-k column
and a shortfall of 62.8–158.8 / 318.0–649.0 / 1,078.3–2,330.6 MB. Revision 2's had no generation
row: the rest was 345.1 / 866.8 / 2,486.8 MB and the shortfall 51.2–147.2 / 278.0–609.0 /
926.9–2,179.1 MB.)

**The reserve is claimed three times** (revisions 3 and 4):

- by Decision 14's transfer of the shortfall (at least 68.6–164.6 / 338.0–669.0 /
  1,154.0–2,406.3 MB);
- by ADR 0023 §12 item 8's extra vista rings, which its plan of record adds "as fit the world and
  lighting pools": on current estimates the world pool holds none on any tier (E12), so they too
  could come only from the reserve, against ME-1's unchanged pools. On MID, 05's shortfall leaves
  room for at most one extra ring, and three rings with that shortfall need at least 1,509.5 MB of
  a 1,000 MB reserve (E12);
- by the lighting pool's `light_page` growth (C03, E11): 3.5 / 44.2 / 168.5 MB at one entry per
  id, 0.0 / 1.9 / 9.8 MB for exposed bricks only, ring 0 alone. With the per-id claim, MID's
  reserve after 05's shortfall is at most 286.8 MB (at most one ring) and HIGH keeps at most 3 / 2
  rings instead of 4 / 2 (E12): upper bounds, since the shortfalls are lower bounds (third check
  of revision 4, N3).

The owner sees this through ADR 0024 Q1. The split is Proposed and interim until B-FAR and B-RES
(M2 exit) measure the coarser levels; the vista and residency ADR of ADR 0023 §12 item 8 records
the split with the ring counts and divides the reserve among the three claimants with the M5
lighting ADR, and the M8 tier-preset ADR fixes it.

### 11. RAM near-field split per tier

ME-2's caps and the near-field rows (0.6 / 1.5 / 4.0 GB) do not change. The simulation window is a
`SimProfile` value, the same on every tier (ADR 0007 §4), and W1 keeps every payload in RAM, so the
window costs R:

| MB | LOW | MID | HIGH | Evidence |
|---|---|---|---|---|
| Near field and journal (ME-2 row) | 600.0 | 1,500.0 | 4,000.0 | [ALLOC] |
| Simulation window, 24 B × 15,241,216 columns, one focus point | 365.8 | 365.8 | 365.8 | [DERIVED ADR 0027 from MEAS B-0010 Table 5] |
| Generation in the CPU store, 1.0 B × 15,241,216 columns, indexed by the window (Decision 9) | 15.2 | 15.2 | 15.2 | [DERIVED ADR 0027 from MEAS B-0010] |
| Residency tables | 29.0 | 29.0 | 29.0 | [EST r05 §4.6] |
| Compressed chunk cache and journal: the rest | 190.0 | 1,090.0 | 3,590.0 | [DERIVED ADR 0027] |
| … against 05's cache estimate | −66.0 | +578.0 | +1,590.0 | [EST r05 §4.6: 256 / 512 / 2,000] |

- The window's allocation follows Decision 10's rule: the largest R per window column (23.483,
  E3) plus at least 0.1 B, rounded up to 0.5 B: 24 B. The CPU store's generation array (ADR 0020
  §6) gets 1.0 B per window column by the same rule (largest 0.811 B, E11; revision 3). The row
  assumes an array indexed by the window, not by every id ever allocated (Decision 9's condition,
  revision 4): M1's `IdAllocator` holds 202.4 MB of generation on W-TG-L's whole world (E11).
  Revision 2 had no generation row: the rest was 205.2 / 1,105.2 / 3,605.2 MB.
- On LOW the cache gets 66.0 MB less than 05 estimated. B-STR-4 (M2) measures what the turnaround
  case needs. If it needs more, the M2 `vx-world` ADR takes, in order: exposed-only ids (≈ 1.2 B
  per column on terrain, E6), CPU-store dedup (Decision 7), then the RAM reserve (1,016 MB on LOW).
- One focus point is assumed [ASSUMPTION ADR 0027]; each further focus point whose window does not
  overlap adds up to 381.0 MB (R and generation).
- The window spans the world's whole vertical extent (ADR 0020 §12), so on deep content its Uniform
  chunks cost 8 B of entry and, at one generation entry per id, 1,024 B of generation each (0.25 B
  per window column per chunk layer, E11): the M2 `vx-world` ADR's id policy (Decision 9) decides
  whether this row holds there.

### 12. ME-3 restated: ME-3a (VRAM) and ME-3b (RAM)

- **ME-3a, VRAM, LOD 0 in the GPU pool form.** Accounting R^A_N1a over ring 0 of each tier preset
  around each fixture view, counting ring 0's whole chunk-entry table (2R + 1 entries per chunk
  column, E2; revision 4), and over the whole fixture. Both rules must hold:
  - (i) **≤ 3.0 B per surface voxel**, every tier (kept);
  - (ii) **≤ 13.5 / 12.0 / 11.5 B per column** (LOW / MID / HIGH), Decision 10's b0, on ring
    rows; **≤ 11.0 B per column** on the whole fixture, which is not a ring (its rows hold every
    chunk of the extent): its own value by Decision 10's rule (largest whole-fixture row 10.895 B,
    W-RUB-M1), unchanged from revision 3.
- **ME-3b, RAM, the CPU store.** Accounting R over the simulation window (the `SimProfile` default)
  around each fixture view and the extent centre: **≤ 24 B per window column**, every tier.
- Neither counts the per-id arrays: generation has its own rows in both splits (Decisions 10, 11)
  and `light_page` is the lighting pool's (revision 3).
- **Measurement protocol for ME-3a at M3** (revision 3). Under Decision 4 (a) on resident data the
  deferred set depends on upload order. ME-3a is measured with every chunk of ring 0 resident and
  no upload pending. If `vx-gpu` evaluates (a) on resident data, the record measures two upload
  orders (Morton and reverse Morton), after Decision 4 (b)'s re-evaluation of faces whose
  neighbours became resident, and ME-3a must hold on both; if it evaluates (a) on world content,
  one order suffices and the record says so. B-0010's rows are the whole-world evaluation over the
  in-extent layers; the modelled ring rows add the entry table and E13's ring-edge estimate (E2).
  The record also states which of E2's two policies keeps the solid below the content free of ids
  (exposed-only ids, or F9 (c) throughout with (a) on world content) and measures the GPU form's
  generation array against Decision 10's row (third check of revision 4, N1).
- **Why these thresholds.**
  - (ii) and ME-3b are the pool rules: Decisions 10 and 11 derive them from ME-1 and ME-2's rows
    and the measured counters. They are present values of a formula: when the presets change (M8)
    or B-FAR and B-RES re-split the pool (M2 exit), the values are re-computed by the same rule.
  - (i) is not re-derived from the pool: σ ranges 3.353–7.229 on the fixtures' ring rows (E2), so
    b0 / σ spans 1.867–4.026 B per surface voxel (section `pool`) and no single per-surface-voxel
    value maps onto the pool. It stays the content-normalised format rule anchored on Table A
    (1.1–2.9 B [MEAS r01]) and binds where per column is not representative: vertical content such
    as W-LIT (E7) and B-REP-MASONRY's walls.
  - ME-3b has no per-surface-voxel rule: W1 keeps hidden payloads in RAM by design, so bytes per
    surface voxel grow with solid depth, which the simulation must hold; the window is defined in
    columns (ADR 0020 §12).
- **Results now** [MEAS B-0010; modelled ring rows DERIVED ADR 0027, section `ring`]: ME-3a
  passes on every modelled ring row (≤ 12.972 / 11.533 / 11.254 B per column on the terrain
  family, ≤ 4.959 / 4.987 / 5.077 on W-CITY; 1.185–2.544 B per surface voxel) and on every whole
  fixture (≤ 10.895 B per column; 1.195–2.605 B per surface voxel). On the in-extent rows alone
  R^A_N1a is ≤ 12.798 / 11.317 / 10.895 B per column (1.156–2.458 B per surface voxel). ME-3b
  passes (≤ 23.483 B per window column). ME-3a is judged on B-0010's modelled R^A_N1a
  (identity-checked against serialised blobs: 0 mismatching nodes) plus the entry table and E13's
  estimate until `vx-gpu` produces real GPU-form bytes (M3).
- **What the passes show.** (ii) and ME-3b pass by construction: their values are these rows'
  maxima plus at least 0.1 B (Decisions 10, 11), so their passes are not evidence of headroom;
  they become tests on content they were not derived from (M2 `vx-gen`, M3b B-REP-MASONRY). Rule
  (i) is not derived from these rows, so its pass is evidence. No fixture holds vegetation, so
  the per-column values are for content without trees (ADR 0023 AR-16; Decision 15).
- **The FAILs stand.** B-0009's ME-3 FAILs on R are the M1 store's record under ME-3 as written
  then (ADR 0026 L42); they are not re-judged. From this ADR on, the CPU store answers to ME-3b
  and the GPU form to ME-3a.
- **The 1.5× rule** (ADR 0005 Follow-ups; two-sided, ADR 0028 L52) has fired and is answered
  here. This ADR proposes a rule change: on content measured after the change, the ratio is
  reported as context, and a failure of ME-3a triggers the next re-derivation by Decision 10's
  rule. ADR 0028 L52 has just reaffirmed the rule, and the ADR README forbids changing a
  pre-registered rule after its run, so the lead accepts this change explicitly, and before the
  runs it affects: the B-REP-1 re-run after ADR 0025 (B-0009), B-REP-LIT's interior scene (ADR
  0028 L53 path (a), in progress), B-REP-MASONRY (M3b) and B-REP on `vx-gen` content (M2). A run
  filed before the acceptance is judged by ADR 0005's rule as L52 reads it; if that rule fires,
  the record is an input to the next re-split by Decision 10's rule (revision 3).
- **Fixtures.** W-TG, W-RUB-M1, W-CITY and W-TG-L (every ring-0 row of B-0010 Table 4, the whole
  fixture and the simulation-window rows); the W-LIT scenes (rule (i) only, ADR 0028 L54; their
  bytes are lower bounds and can show (i) exceeded, never sufficient, L55); B-REP-MASONRY (M3b;
  ACCEPTANCE AD-5); from M2, `vx-gen` content including deep terrain, and W-VISTA. B-REP-1 is
  re-run when ADR 0025's materials land (B-0009).

### 13. PF-7 (R) under deferral (proposed; the lead rules)

ACCEPTANCE PF-7 counts (R) "at LOD0 window"; report 07 defines (R) as "full-resolution voxels
resident in VRAM" (r07 §2.1), and its survey counted a brick pool as "full-detail voxel slots"
(r07 §3.1).
Deferral separates these readings. This ADR proposes reading (a) and asks the lead for an
explicit ruling before ACCEPTANCE's PF-7 changes: an ADR restatement alone does not change what
a pre-registered criterion means (revision 3).

- (a) **Proposed:** full-resolution voxels whose **occupancy** is resident in ring 0, deferred
  bricks included. Marker A keeps their occupancy exact, and every ray and occupancy query sees
  them as they are.
- (b) Occupancy and materials resident: occupied voxels minus 512 per brick whose materials are
  not resident (marker A: the PENDING bricks, i.e. the deferred payload bricks; marker B: every
  deferred brick).
- (c) r07's slots: 512 per non-empty brick whose content is fully resident (the empty voxels of
  partial bricks count).

`FrameStats` reports all three. PF-7 needs 101.7 / 59.0 / 62.3 voxels per ring column at the
provisional presets [DERIVED ADR 0027, section `pf7`]. Per ring column over every tier's rows:

| Reading | Terrain family | W-CITY | PF-7, projected |
|---|---|---|---|
| (a) | 154.0–196.4 | 71.8–76.0 | met, except W-CITY at LOW (7.07·10⁸ at 71.8) |
| (b), marker A | 100.6–133.5 | 42.8–46.1 | missed by one W-RUB-M1 LOW row (100.6, near the site looking away) and by W-CITY at every tier |
| (b), marker B | 17.4–24.2 | 20.1–23.0 | missed everywhere |
| (c), no deferral | 169.3–215.2 | 75.6–81.1 | met, except W-CITY at LOW |
| (c), marker A | 115.9–152.3 | 46.5–51.2 | met on terrain; missed by W-CITY at every tier |

So under N1a, readings (b) and (c) fail PF-7 on city content at every tier, and (b) fails on
terrain at every tier under marker B. (Revision 1 gave only the marker B count of (b), as if it
held for marker A.) Under (a), W-CITY's LOW rows (71.8–76.0) are a PF-7 risk on city content at
LOW's ring, which would need N0 ≥ 13,919,885 columns (R ≥ 29 chunks) and so more LOD 0 bytes.
PF-7's verdict is M8's; the M8 preset ADR weighs this against Decision 10.

### 14. Closure order for the pool shortfall (pre-registered)

If B-FAR and B-RES (M2) measure the coarser levels above Decision 10's target, the shortfall is
closed in this order, each step only if its gate passes, until the pool holds. Every shortfall
figure here is a lower bound that leaves out the coarser levels' generation and their rings'
dense entry tables (Decision 10, E8):

1. **Marker B** in the GPU form at every level, with F9 (c) for chunks whose bricks are all
   deferred (LOD 0: −23.8 / −90.1 / −362.7 MB of pool at the smallest ring-row saving, E2
   [DERIVED ADR 0027]; LOD ≥ 1 not measured), if B-ISA accepts its rank change (M3).
2. **Visibility-driven residency** for LOD ≥ 1 (B-RES, B-STR-9; 05 cites 2–12% resident in
   Aokana [READ via r05]).
3. **Pool dedup** after N1a (Decision 7).
4. **A sparse or column-ranged GPU chunk-entry table** (revision 4, C01): `vx-gpu` (M3) stores only
   the entries of each ring's chunk columns that hold content, or a per-column range, instead of the
   dense 2R + 1 per chunk column (ADR 0020 §12). Its bound is B-0010's in-extent rows, since it
   cannot drop a layer the content occupies: at LOD 0 it saves at most 0.064–0.080 / 0.146–0.162 /
   0.314–0.330 B per column on the terrain rows, 0.7–0.9 / 5.9–6.5 / 47.6–50.0 MB of pool (in a
   world that fills the ring the solid below is content, whose entries a content-sparse table keeps;
   second check of revision 4, C4-6), and at most the coarser rings' entry tables (6.7 / 35.6 /
   209.4 MB, which the shortfall's lower bound does not include) [DERIVED ADR 0027, sections `ring`,
   `pool`]. It does not change b0 now: even at that bound, the rule on the in-extent rows with E13's
   estimate gives 13.5 / 11.5 / 11.5 B (12.908 / 11.371 / 10.924 B), so at most MID's allocation
   would fall, by 0.5 B. Gate: B-ISA prices the extra lookup per entry fetch on the traversal's hot
   path, and CPU-twin parity (ADR 0020 §11) holds on the sparse form. It comes after steps 1–3
   because it adds that lookup to every ray's chunk step, and its LOD 0 saving is the smallest of
   the measured work-only levers on every tier (below dedup's 3.6 / 20.0 / 50.8 MB).
5. **`Annular` LOD ≥ 1 rings** (revision 3): 92.4–110.0 / 290.4–318.1 / 911.5–954.4 MB of pool at
   01's figures and 111.7–133.0 / 364.4–399.0 / 1,207.2–1,264.0 MB at 05's (E12), for content
   within ring k − 1's vertical span. Gates: an ADR that defines `Annular` (ADR 0020 §12), keeping
   the transition band and hysteresis; a DS5 run with pool-pressure coarsening, which must then
   stream the coarser level into the hole, at stall 0 (PF-9) and with 0 GX-13 pops above τ_pop;
   and the M5 lighting ADR's statement that no lighting pass reads LOD k inside ring k − 1.
6. **Transfer from the VRAM reserve** within ME-1's caps, up to the measured shortfall (on
   today's estimates at least 68.6–164.6 / 338.0–669.0 / 1,154.0–2,406.3 MB, and 127.1–223.1 /
   492.0–823.0 / 1,613.1–2,865.4 MB at LOD 0's generation density, against reserves of 680 /
   1,000 / 5,450 MB), recorded by the vista and residency ADR at the M2 exit. That ADR divides
   the reserve among its three claimants (Decision 10): this transfer, ADR 0023 §12 item 8's
   extra vista rings, which on current estimates have no room in the world pool (E12), and the
   lighting pool's `light_page` growth (E11; with the M5 lighting ADR). The owner is told through
   ADR 0024 Q1.
7. **Tier presets** (levels, q) in the M8 ADR, with ring 0 bounded below by PF-7 (Decision 13).

Steps 1–4 cost work, not quality (step 4 also a lookup per entry fetch, which its gate prices);
step 5 costs work and the free coarser fallback under pool pressure, so its gates test that; step
6 spends the reserve kept for unknowns (driver internals are an estimate [EST r07]), for the vista
rings and for `light_page`; step 7 costs view distance and LOD quality (AD-9, GX), so it is last.
On MID and HIGH the largest measured lever (step 1, 90.1 and 362.7 MB) is smaller than the
shortfall's lower bound at 01's figures (338.0 and 1,154.0 MB), so steps 2, 5 or 6 are expected
to be needed there. (Revision 2 had no `Annular` step and a smaller shortfall, without the
generation row; revision 3 had no sparse-table step, and its steps 4–6 are steps 5–7 here.)

### 15. What stays an estimate, and the gate that settles it

| Quantity | Now | Gate (milestone) |
|---|---|---|
| Coarser levels' bytes per LOD-k column | [EST r05] / [MEAS r01, synthetic], with no generation or entry table; target 5.60 / 4.81 / 4.47 B, generation and entry table included; shortfall a lower bound, +0.70 / 2.00 / 6.06 MB per 0.01 B of coarser generation | B-FAR, B-RES (M2 exit); vista and residency ADR |
| Allocator overhead α | 6.2% [MEAS r05, simulated] | B-STR-3 (M2/M3) |
| Compressed cache size | 256 / 512 / 2,000 MB [EST r05]; 190.0 MB left on LOW | B-STR-4 (M2) |
| Deep-terrain content; marker A vs B and F9 (c) | not in any fixture; over ring 0's depth only (c) fits: in the whole ring with Decision 4 (a) on world content, in the ring's interior on resident data, where the ring's boundary fits b0 only on LOW, single-material (E9) | `vx-gen` B-REP (M2); B-ISA, B-RES (M3) |
| Ring 0's entry table: dense or sparse | dense, counted in b0 (0.096 / 0.178 / 0.346 B per column); the ring-edge share an [EST] (E2, E13) | `vx-gpu` and B-ISA (M3; Decision 14 step 4); ME-3a by Decision 12's protocol |
| Per-id arrays: index policy; `light_page`'s pool | generation 1.0 B per column in both splits, if indexed by the resident set (M1's `IdAllocator` is not: 202.4 MB on W-TG-L's whole world) and, in the GPU, if the solid below the content holds no ids: exposed-only ids, or F9 (c) throughout with Decision 4 (a) on world content ((c) in the ring's interior alone gives 2.0 B, or b0 13.5 / 12.5 / 12.0 B with marker B boundary Nodes; with ADR 0020 §6's ids the rule gives 6.5 / 11.5 / 22.5 B, E2); `light_page` 16.5 / 52.2 / 194.5 MB live at one entry per id against c-gpu F2's corrected 10 / 37 / 128 MB (r04: 8 / 8 / 16 MB), a claim of 3.5 / 44.2 / 168.5 MB on the VRAM reserve (E11) | M2 `vx-world` ADR and `vx-gpu` (M3) on deep `vx-gen` content; M5 lighting ADR (B-L14) |
| N1a evaluation cost at upload (Decision 4 (e)) | not measured | `vx-gpu` with B-STR-5 (M3) |
| `Annular` LOD ≥ 1 rings | 20.2–24.7% of the coarser levels [DERIVED, ASSUMPTION for the overlap], less with relief beyond ring k − 1's vertical span (E12) | an ADR that defines `Annular`; B-RES, DS5 under pool pressure (M2–M3) |
| The VRAM reserve's division (shortfall, vista rings, `light_page`) | three claimants (Decision 10) | vista and residency ADR (M2 exit) with the M5 lighting ADR; the owner (ADR 0024 Q1) |
| PF-7 (R)'s reading; the 1.5× rule on new content | proposed (Decisions 12, 13) | the lead's ruling, before the runs Decision 12 names |
| Exposure upload time | bytes only (E5) | B-COW-1, B-STR-5 on the RTX 4080 (M3); M8 |
| Exposure rate at DE-3's limit | 142.6 bricks per tick [EST ADR 0027] | B-DEST-1+ and DE-2 meters (M4) |
| Regeneration cost (W2 bar) | [EST r05], [MEAS r05] on 05's generator | B-STR-11, B-STR-2 (M2) |
| Interior content (W-LIT gap) | not measured (B-0011) | W-LIT interior (ADR 0020 Follow-ups) |
| Tier presets, N0, levels | PROVISIONAL | M8 tier-preset ADR |
| Real ME-1 total incl. driver | pool counters only | B-MEM-1 soak (M8) |
| Vegetation bytes (ADR 0023 AR-16) | not in any fixture; ME-3a and Decision 10 hold no tree share; 200 trees per hectare add 5.6 B per column as solid crowns, 11.0–12.7 B as leaf cards [DERIVED R-OI §3.4], ADR 0023 Open items 13 | forested case beside B-REP-LIT (ADR 0023 Open items 13), before B-VEG (M5) |

## Consequences

**Positive**

- LOD 0's GPU bytes fall to 46.1–51.4% of R with no change to simulation, persistence, hashes or
  physics (Decisions 1–2), and the M1 freeze needs only reserved fields and one rule (F9: two
  markers, a chunk-level entry and the id a deferred brick's hit writes) and one epoch change
  (F10).
- Destruction costs no generation: exposure is upload only, ≤ 2,464 B per DS5 blast measured
  (Decision 6).
- Every budget row has a formula, an evidence tag and a gate; the shortfall is stated, sized and
  covered by a pre-registered order instead of an unmeasured assumption (Decisions 10, 14, 15).
- ME-3a, ME-3b and the three readings of PF-7 (R) are stated for the deferred form, with a
  measurement protocol, so M3 can measure them once the lead rules: on PF-7's reading (Decision
  13) and on accepting this ADR and Decision 12's 1.5× clause (revision 4; revision 3 said "as
  written", which overstated it).

**Negative**

- **The world pool does not close on terrain at the provisional presets on current estimates**
  (E8): at least 68.6–2,406.3 MB short depending on tier and estimate, LOD 0's generation
  included; a lower bound, since the coarser levels' generation is not (0.70 / 2.00 / 6.06 MB per
  0.01 B per LOD-k column), nor are the coarser rings' dense entry tables (6.7 / 35.6 / 209.4 MB).
  ME-1 holds only through Decision 14 (steps 5–7 on MID and HIGH unless B-RES's residency gain is
  large).
- **The modelled ring rows raise b0** by 0.5 B on every tier (13.5 / 12.0 / 11.5 B; +4.9 / +17.0
  / +64.2 MB live): MID's and HIGH's through ring 0's dense entry table, LOW's through E13's
  ring-edge estimate, an [EST] (E2, Decision 10).
- **No extra vista ring fits the world pool on any tier on current estimates** (E12): ADR 0023
  §12 item 8's extra rings, Decision 14's step 6 and the lighting pool's `light_page` growth all
  draw on the VRAM reserve, and the owner's view distance (ADR 0024 Q1) depends on how the vista
  and residency ADR divides it. The rings that fit (at most 7 / 2 / 4 at 01's figures, 6 / 1 / 2
  at 05's) are upper bounds.
- The per-id arrays cost 1.0 B per column in both splits today, if indexed by the resident set
  (M1's `IdAllocator` is world-wide: 202.4 MB on W-TG-L, a PF-8 risk) and, in the GPU, if the
  solid below the content holds no ids: exposed-only ids, or F9 (c) throughout with Decision 4 (a)
  on world content. (c) in the ring's interior alone does not suffice: the rule then gives 2.0 B
  of generation, or b0 = 13.5 / 12.5 / 12.0 B with the ring's boundary as marker B Nodes; with
  ADR 0020 §6's ids it gives 6.5 / 11.5 / 22.5 B per column (E2). At one entry per id they also
  grow with deep content by 0.25 B (generation) and 0.50 B (`light_page`) per column per chunk
  layer (E11). The id policy (Decision 9) and the evaluation of Decision 4 (a) become memory
  decisions. At ring 0 alone, one
  `light_page` entry per id is 1.65 / 1.41 / 1.52× c-gpu F2's corrected line (10 / 37 / 128 MB;
  2.1 / 6.5 / 12.2× r04's 8 / 8 / 16 MB) and takes 3.5 / 44.2 / 168.5 MB from the VRAM reserve;
  keyed by exposed bricks, 0.0 / 1.9 / 9.8 MB.
- GPU bytes differ from CPU bytes (a weakening of ADR 0005's "one record, no transcode" for the
  pool only): the uploader re-encodes markers, and the CPU twin needs a GPU-form path at M3.
- ME-3a's per-column values sit 0.528 / 0.467 / 0.246 B above the worst modelled ring rows: a
  heavier material set (ADR 0025) or the cell-mask layout (Decision 8, exceeding by 0.0762 /
  0.0505 / 0.2281 B) exceeds them and forces a re-split.
- Marker A's bytes grow with solid depth (0.648 B per column per metre of multi-material solid,
  E9), which the fixtures do not exercise. Over ring 0's depth of deep multi-material solid only
  F9 (c) fits: in the whole ring with Decision 4 (a) on world content, in the ring's interior only
  on resident data; marker B fits 10 / 9 / 4 layers and marker A none. On resident data the
  ring's boundary fits b0 only on LOW with single-material face bricks (by 0.015 B, less than the
  rule's 0.1 B margin) and exceeds MID and HIGH by 0.053 / 0.278 B, or every tier by at least
  3.634 / 3.748 / 4.000 B with two or more materials (E9). So the Elden Ring-style world (cliffs,
  castle mounds) may force marker B with (c), F10's `Uniform(m)` extension (Decisions 3, 5), and
  either (a) on world content or a re-split for the boundary.
- ME-3b and the generation row leave LOW's cache 66.0 MB below 05's estimate; RAM levers are M2
  decisions.
- The epoch carries exposure content (F10): up to 69,680 B more per DS5 blast in the worst case.

**Follow-ups**

- ADR 0020's owner: freeze item F9 (AR-18), (a) to (d), before the M1 freeze, with §4's Uniform
  base bound (`MAX_UNIFORM_BASE`) stated so that no valid id aliases `BrickId::INVALID`, and (c)
  for a chunk that is a Node or a Uniform chunk in the CPU store (second check of revision 4).
- ADR 0021's owner: freeze item F10 (AR-17) before the M1 freeze, or by M3 through a superseding
  ADR; optionally with the `Uniform(m)` extension of Decision 5.
- The lead: PF-7 (R)'s reading (Decision 13) and the 1.5× rule on new content, before the runs
  Decision 12 names (proposed as ACCEPTANCE §7 items 26 and 27, beside items 24 and 25 on ME-3);
  how the VRAM reserve is divided among Decision 14's step 6, the vista rings and `light_page`,
  with the owner's Q1 (proposed as the README's open question 32); Decision 4 (b)'s growth rule
  and LOW's b0 resting on E13's estimate (revision 4: with Decision 4 (a) on world content the rule
  gives 13.0 B on LOW and F9 (c) meets E2's id condition; on resident data only exposed-only ids
  meet it, third check of revision 4); and F9 (c) for Uniform chunks, which E2's id condition
  relies on when Decision 4 (a) is evaluated on world content.
- ADR 0014's owner and the M5 lighting ADR: `light_page`'s key (exposed bricks or every id) and
  the lighting pool's indirection line against c-gpu F2's corrected 10 / 37 / 128 MB (E11).
- ADR 0024 §22 and the README: add F9 and F10 to the freeze list; README index row and reserved
  numbers; three rows in "Known corrections to research reports" (05 §4.6's ring shape and RAM
  window; 04 §4.5's brick → page indirection, E11, after c-gpu F2's correction).
- ACCEPTANCE: ME-3 split into ME-3a and ME-3b; PF-7 (R)'s definition after the lead's ruling;
  AD-5's threshold text; §7 item 24's settlement and items 26 and 27. ARCHITECTURE §8.3: the two
  split tables and the lighting row's note. STATUS: the ME-3 lines and the risk rows, including
  the `IdAllocator`'s PF-8 risk (C04). (Proposed texts are with the lead; this ADR does not edit
  those files.)
- ADR 0023 §12 item 8's figures "on 05's base (0.37 / 1.31 / 4.5 GB)" assume disc windows; at the
  frozen rings 05's base is 0.62 / 1.87 / 6.10 GB (Context), one extra ring costs 68.8 / 237.4 /
  898.3 MB live and 81.2 / 280.2 / 1,060.0 MB of pool, and the world pool holds no extra ring on
  current estimates (E12): for ADR 0023's owner.
- M2: B-FAR, B-RES (bytes per LOD-k column with generation and entry tables), B-STR-4, B-STR-3,
  `vx-gen` B-REP with deep terrain; the `vx-world` ADR decides CPU-store dedup and exposed-only ids
  for ME-3b and the per-id arrays' index, bounded by the window (Decision 9's condition).
- M3: `vx-gpu` implements Decisions 3–4 (marker A, `BrickId::INVALID` for deferred hits,
  `pending_reads`, the CPU twin's GPU-form path, the ring-motion test and the face re-evaluation of
  Decision 4 (b), the cost of Decision 4 (e)), bounds its generation array by the resident set with
  no ids for the solid below the content (E2's condition: exposed-only ids, or F9 (c) throughout
  with Decision 4 (a) on world content), and answers whether ring entry tables are dense or sparse
  (Decision 14 step 4); it measures ME-3a by Decision 12's protocol; B-ISA decides marker B, F9 (c),
  the sparse table and the layout variants; B-COW-1 and B-STR-5 time the exposure upload.
- ADR 0023's AR-16 (with ACCEPTANCE ME-3): ME-3a's per-column values and Decision 10's split hold
  no vegetation (Decision 12); a forested case is reported beside B-REP-LIT before B-VEG (M5), and
  the tree share of the pool is set with the vista and residency ADR (ADR 0023 §12 item 8).

## Verification

1. **Derived numbers.** From the repository root, `python3 -I tools/m1/adr0027-derive.py`
   prints every [DERIVED ADR 0027] number in this ADR from `docs/benchmarks/results/0010-budget/`
   (sections `inputs`, `rings`, `ring-deferred`, `tiers`, `ring`, `ids`, `pool`, `pf7`, `ram`,
   `storm`, `levers`, `deep`, `annular`, `vista`, `edges`); the script asserts that each ring
   row's radius matches the presets, its layer count is whole and equals the extent's height, and
   its layers below and above the extent sum with it to 2R + 1, that each window row lies within
   61 × 61 chunk columns, that b0 (revisions 3 and 4), the whole-fixture limit and the window
   allocation follow Decision 10's rule, that the named worst row is the first of the rows tied
   with it exactly (rational arithmetic), and that the pool split sums to the pool. A
   reviewer re-runs it and checks every number of E2, E3, E5, E6, E8, E9, E11–E13 and Decisions
   3–15 against its output and B-0010's tables. `review` names the sections that hold the
   independent reviews' figures (`ring`, `ids`, `deep`, `annular`, `vista`, `edges`), which
   revisions 3 and 4 adopt.
2. **Independent review** (AGENTS.md rule 8): every [MEAS] number against B-0009, B-0010 and
   B-0011; every rule against ADR 0005, 0006, 0007, 0010, 0020 and 0021 as cited; that no ME-3 FAIL
   of B-0009 is re-judged.
3. **M3 (`vx-gpu`):** a test that the GPU form with marker A decodes to the same occupancy as the
   CPU store; CPU-twin parity on the GPU form with PENDING bricks (0 hit mismatches against mode V,
   as gate 2); `pending_reads` = 0 on every fixture view; a PENDING hit, a hit on an F9 (c) entry
   and a hit on a marker B deferred brick write `BrickId::INVALID`, and history treats it as a
   disocclusion; ME-3a measured on real GPU-form bytes, with the ring's whole entry table, and
   compared with the modelled ring rows (E2); the GPU form's generation array measured against
   Decision 10's row, with Decision 4 (a)'s evaluation and E2's id policy stated; serialised blobs
   with bit 30 or `word0` bit 4 set rejected.
4. **M2:** B-FAR and B-RES report bytes per LOD-k column, generation and entry tables included,
   against Decision 10's target; ME-3a and ME-3b on `vx-gen` content with deep terrain;
   B-STR-4's cache size against Decision 11; the generation arrays' size against the resident set
   (PF-8).
5. **Storm budgets:** DE-2's meters with the exposure allocation under DS1–DS6 (M2 gate 5, M4).

## Supersedes / Related

Supersedes nothing. Answers ADR 0005's Follow-up "or the VRAM budgets are re-derived" and ADR 0026
L43; settles L46's two layout candidates and L47's id question for M1. Requests amendments to ADR
0020 (F9, AR-18) and ADR 0021 (F10, AR-17); proposes restatements of ACCEPTANCE ME-3 and PF-7 and of
ARCHITECTURE §8.3's world rows. Related: 0006 (ids, pool, reserve), 0007 (rings, windows), 0009
(O3), 0010 (PENDING, admission), 0023 (§7.1 planes, §12 item 8 vistas, AR-16 vegetation), 0024
(§22 freeze items), 0025 (materials), 0028 (L52 two-sided 1.5× rule, L54 filled-world per-column
rule, L55 W-LIT lower bounds), 0014 (`light_page`, O9), B-0009, B-0010, B-0011; c-gpu F2
(`docs/research/critiques/gpu-performance.md`, `light_page`'s corrected line).

## Revision history

- **Revision 1 (2026-12-16).** First text, from B-0010 at `c679d56` and the derivation script.
- **Revision 2 (2026-12-16).** Independent review (AGENTS.md rule 8) after merging ADR 0028 and
  ADR 0023 revision 4: the amendment requests renumbered AR-17 (ADR 0021, F10) and AR-18 (ADR
  0020, F9), since ADR 0023 revision 4 filed AR-13 to AR-16; ADR 0028 L52, L54 and L55 in the
  Context and Decision 12; Decision 13's materials-resident counts per marker (marker A
  100.6–133.5 on terrain and 42.8–46.1 on W-CITY; revision 1 gave the marker B count only);
  Decision 8 compared on the ring rows (`occ_aligned_8` also exceeds b0 on LOW, by 0.0002 B);
  Decision 12 states which passes hold by construction, the whole fixture's threshold and that
  no fixture holds vegetation (AR-16, Decision 15); Decision 3 states marker B's gap for exposed
  deferred inline bricks, Decision 4 the gap at a neighbour's eviction and Decision 5 why AR-17
  avoids ADR 0021's P5 case; E3's per-column values tagged as derived. The script prints the new
  figures (sections `rings`, `pf7`, `levers`) and the review's own figures (section `review`). No
  decision changes.
- **Revision 3 (2026-12-16).** The independent review's open findings (R11–R21):
  - R11: the per-id arrays (generation, `light_page`) are placed: generation gets 1.0 B per column
    rows in the world pool and the near field (Decisions 10, 11), `light_page` stays in the
    lighting pool as an M5 input (E11); the shortfall becomes 62.8–158.8 / 318.0–649.0 /
    1,078.3–2,330.6 MB and the LOD ≥ 1 target 5.68 / 4.91 / 4.59 B per column; ME-3a and ME-3b
    stay on R.
  - R12: freeze item F9 gains (c), a chunk-level deferred entry, and E9 the ring-0 depth figures;
    the Options remark on a chunk-entry flag is corrected (Decision 3).
  - R13: `Annular` LOD ≥ 1 rings are an option and Decision 14's step 4 (E12; step 5 since
    revision 4).
  - R14: the VRAM reserve is claimed by Decision 14 and by ADR 0023's vista rings; no extra ring
    fits the world pool on current estimates (Decisions 10, 14; E12).
  - R15: Decision 13 proposes reading (a) of PF-7 (R) and asks the lead to rule; readings (b) and
    (c) are reported.
  - R16: Decision 12's 1.5× clause is a rule change that the lead accepts before the runs it names.
  - R17: Decision 12 gives ME-3a's measurement protocol at M3.
  - R18: E13 sizes the ring-edge bricks and the ring's bottom face in deep solid; Decision 4 (a).
  - R19: Decision 4 (e) and a Decision 15 row for the cost of evaluating N1a at upload.
  - R20: marker A′ is considered and not reserved (Options).
  - R21: the proposed texts for other files are re-anchored (with the lead).
  - The script gains sections `ids`, `annular`, `vista` and `edges`; `review` names the sections
    that hold the review's figures. Decisions 1, 2 and 6–8 are unchanged; Decisions 3, 4, 5 and 9
    only add parts (F9 (c); 4 (a)'s edge bricks and 4 (e); 5's `Uniform(m)` note; 9's deep
    content); Decisions 10, 11 and 14 change their numbers and Decision 13 becomes a proposal.
- **Revision 4 (2026-12-16).** The independent check of revision 3 (C01–C08, R12), with the
  lead's decisions:
  - C01: ring 0's chunk-entry table is dense (2R + 1 entries per chunk column, ADR 0020 §12). E2
    adds modelled ring rows (entries outside the extent, no payload; E13's ring-edge estimate);
    b0 becomes 13.5 / 12.0 / 11.5 B (LOW's step from E13's [EST]); the whole-fixture limit stays
    11.0 B by its own rule. Everything that depends on b0 is re-derived: LOD 0 132.8 / 407.0 /
    1,475.7 MB, the rest 330.3 / 815.9 / 2,294.3 MB, 5.60 / 4.81 / 4.47 B per LOD-k column,
    shortfalls of at least 68.6–164.6 / 338.0–669.0 / 1,154.0–2,406.3 MB, E8, E12, Decisions 8, 12
    and 14 and the Consequences. A sparse or column-ranged GPU entry table is Decision 14's step 4
    and an M3 `vx-gpu` question; it does not change b0.
  - R12: F9 (c)'s entries are entries of the dense table and are not counted twice; E9's table,
    Decision 3 and the Consequences state per tier what fits (revision 3's claim that (c) fits
    HIGH is withdrawn).
  - C02: the shortfalls, E8's need, E12's reserve and ring counts and Decision 14's transfer bound
    are labelled as bounds that leave out the coarser levels' generation, with the sensitivity
    (0.70 / 2.00 / 6.06 MB per 0.01 B); "`Annular` closes MID" is withdrawn and LOW's closure is
    stated with its condition.
  - C03: `light_page` growth is the reserve's third claimant (Decisions 10, 14; E11, E12) and
    c-gpu F2's corrected 10 / 37 / 128 MB is cited.
  - C04: the generation rows assume arrays indexed by the resident set, a condition on the M2
    `vx-world` ADR and `vx-gpu` (Decision 9); M1's `IdAllocator` (202.4 MB on W-TG-L) is a PF-8
    risk.
  - C05: Decision 3 (d): an F9 (c) entry's bits 32–63 hold `u32::MAX`; deferred hits write
    `BrickId::INVALID`, which history treats as a disocclusion; AR-18 asks for §4's Uniform base
    bound.
  - C06: (R)'s definition is r07 §2.1 (§3.1 holds the survey's slots). C07: the proposed texts are
    corrected (with the lead). C08: E12 compares live with live and names ADR 0023's annular
    figure and the cube's vertical span; E13 states when LOW's ring lies inside the window; the
    Positive consequence on PF-7 and ME-3 is restated.
  - Found while re-deriving: on resident data, upload order alone would leave up to 169 of a
    chunk's 512 bricks undeferred, so Decision 4 (b) lets the deferred set grow when a face
    neighbour becomes resident (E13).
  - The script gains section `ring` and figures in `ids`, `pool`, `levers`, `deep`, `annular`,
    `vista` and `edges`; the other sections' output is unchanged. Decisions 1, 2, 5–7 and 11's
    rule are unchanged; Decision 3 gains (d), Decision 4 (b) its growth rule, Decision 9 its index
    condition and Decision 14 its step 4; Decisions 8, 10, 12 and 14 change their numbers.
  - Second check of revision 4 (C4-1 to C4-12), no decision's numbers change:
    - C4-2: the generation row and the `light_page` counts come from the in-extent rows, so for a
      world that fills the ring they hold only if the solid below the content holds no ids in the
      GPU form (F9 (c) in the ring's interior, or exposed-only ids; the third check corrects the
      first, N1); with ADR 0020 §6's ids, Decision 10's rule would give 6.5 / 11.5 / 22.5 B of
      generation per column (E2, E9, Decisions 9, 10 and 15, the Consequences).
    - C4-3: F9 (c) applies to a chunk whose bricks are all full and deferred, whether the CPU store
      holds it as a Node or as a Uniform chunk; on exposure the uploader restores the chunk's own
      form (Decision 3, E9).
    - C4-1: `light_page` claims the reserve past r04's line plus the lighting row's slack (13 / 8
      / 26 MB), which E11 and Decision 10 state (the proposed ADR 0006 pointer is corrected).
    - C4-6 to C4-8: Decision 14 step 4's saving is an upper bound; the boundary excess with two or
      more materials is a lower bound; LOW's `Annular` closure holds only while the coarser
      generation stays below 0.686 / 0.332 B with the coarser rings' entry tables counted (E12).
    - C4-10: LOW's worst modelled row is an exact tie (W-TG and W-TG-L eye_aerial_25m), as is
      HIGH's (W-RUB-M1's four views). C4-12: the Status names Decision 4 (b)'s growth rule and
      LOW's b0 as waiting for the lead. C4-4, C4-5, C4-9 concern the proposed texts and
      `tools/m1/README.md`; C4-11 the merge.
    - The script asserts each ring row's layers below and above the extent and names exact ties;
      sections `ring`, `ids`, `deep` and `annular` gain figures; the other sections' output is
      unchanged.
  - Third check of revision 4 (N1 to N7), no adopted value changes (b0 13.5 / 12.0 / 11.5 B,
    generation 1.0 B, the split and everything derived from them stay):
    - N1: (c) in the ring's interior does not meet the generation row's no-ids condition. With
      Decision 4 (a) on resident data the chunks of the solid below the content on ring 0's own
      boundary (its bottom face, the lateral faces of the layers below) cannot be (c): as Uniform
      entries with ids the rule gives a generation row of 2.0 B, as marker B Nodes b0 = 13.5 /
      12.5 / 12.0 B and a generation row of 1.5 / 1.0 / 1.0 B. Only exposed-only ids in the GPU
      form's arrays, or (c) throughout with (a) on world content (where the rule would give LOW
      13.0 B), meet it (E2, E9; Decisions 3, 4 (a), 9, 10, 12, 15; the Consequences, Follow-ups
      and Verification 3).
    - N2: a Uniform chunk's base B on exposure comes from the `kept` EXPOSURE entry's id minus its
      N2 index, or is kept by the uploader; it is not in the exposing epoch's `entries` (Decision
      3 (c)).
    - N3: the reserve left and the rings that fit after the `light_page` claim are labelled upper
      bounds (E12, Decision 10). N4: E13's window condition is on the ring's centre c_0, which
      lags the view by up to h = 1 chunk. N6: the shortfall's lower bound also leaves out the
      coarser rings' entry tables (Decisions 10, 14, the Consequences). N7: "fits" means within
      the allocation, not within Decision 10's 0.1 B margin; where the margin is not kept the ADR
      names the value the rule would then give (Decision 10; E9; Decision 8). N5 concerned the
      report of the proposed texts.
    - The script prints the boundary of the solid below the extent (section `ids`), the rule's
      margin (sections `ids`, `deep`, `levers`) and c_0's lag (section `edges`); the other output
      is unchanged.
