# ADR 0027: Resident and VRAM budgets re-derived from B-0009

- **Status:** Proposed (revision 3). Decisions 1–9 and 12 are in force for M1 and the M1 freeze;
  parts of them stay interim until their gates (Decision 15). Two parts change the meaning of
  pre-registered text and wait for the lead's explicit ruling: Decision 12's 1.5× clause, which
  must be accepted before the runs it names, and Decision 13's reading of PF-7 (R) (Follow-ups,
  "The lead"). The world pool split (Decision 10), ME-3a (ii)'s per-column values and the
  closure order (Decision 14) are interim until B-FAR and B-RES (M2 exit) and the M8 tier-preset
  ADR; how the VRAM reserve is divided between Decision 14 and ADR 0023's vista rings is the
  vista and residency ADR's (M2 exit). Marker B, the chunk-level entry, the layout candidates
  and pool dedup wait for B-ISA and B-RES (M3). The RAM split (Decision 11) is interim until
  B-STR-4 and `vx-gen` content (M2). Upload times wait for B-COW-1 and B-STR-5 on real hardware
  (M3).
- **Date:** 2026-12-16 (revision 3)
- **Decides:** ADR 0026 L43's questions: hidden-brick deferral (report 05 N1; predicate, placement
  and marker), exact payload dedup, the layout candidates `occ_aligned_8` and
  `cell_mask_replacing_blocks` (L46), the exposed-only `BrickId` policy (L47), the exposure budget
  under destruction, the per-tier VRAM world pool and RAM near-field splits with the pools that
  pay for the per-id arrays (generation, `light_page`), ME-3 restated as ME-3a (VRAM) and ME-3b
  (RAM), and PF-7 (R) under deferral (proposed to the lead). Requests freeze items F9 (to ADR
  0020: markers A and B and a chunk-level entry) and F10 (to ADR 0021).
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
  "full-resolution voxels resident in VRAM" (r07 §3.1). ME-6 budgets attribute planes at ≤ 0.5 B
  per surface voxel in the world pool and RAM [ALLOC ADR 0023].
- ADR 0006 §1 keeps generation (2 B) and, from M5, `light_page` (4 B) in dense arrays indexed by
  `BrickId`; ADR 0020 §6 gives every non-empty brick an id (512 per Uniform chunk) and keeps the
  generations in the CPU store too. R counts neither array.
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
| Q8 Pool split | LOD 0 gets the residual; LOD 0 gets its measured need and the coarser levels the residual; enlarge the world pool now from the reserve; `Annular` LOD ≥ 1 rings | E2, E8, E12 | **measured need to LOD 0, residual to LOD ≥ 1, closure order pre-registered with `Annular` as a step** (Decisions 10, 14) |
| Q9 Per-id arrays (generation; `light_page` from M5) | inside ME-3a and ME-3b; own rows in the world pool and the near field; `light_page` in the lighting pool | E11 | **own generation rows; `light_page` in the lighting pool, an M5 input** (Decisions 9–11) |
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
  column with 05's coarser levels and 8.59 / 4.56 / 4.88 B with 01's. The terrain family needs
  12.798 / 11.317 / 10.895 B (E2), so on either estimate terrain does not fit at the provisional
  presets.
- Pool needed with the measured LOD 0, its generation array (E11) and the planes, each at its
  maximum over the tier's rows: 754.6 / 2,232.4 / 7,278.0 MB (05's coarser levels) or 658.6 /
  1,901.4 / 6,025.8 MB (01's), against pools of 600 / 1,600 / 5,000 MB and VRAM reserves of 680 /
  1,000 / 5,450 MB. (Revision 2 left generation out: 744.8 / 2,201.6 / 7,163.3 and 648.9 /
  1,870.6 / 5,911.0 MB.)

**E9. Deep solid** [DERIVED ADR 0027 from ADR 0020 §4's layout, section `deep`]: a Node chunk whose
512 bricks are all deferred costs 4,248 B with marker A (1.037 B per column per chunk layer, 0.648
B per column per metre of depth) and 216 B with marker B (0.053 and 0.033 B); a Uniform chunk costs
8 B. The fixtures hold ≈ 4.5 m of solid per column (E2), so their ring rows do not show this.
Ring 0 is a cube (ADR 0020 §12) that reaches R = 24 / 45 / 88 chunk layers below the eye's chunk.
If those layers are Node chunks whose bricks are all full and deferred (deep solid with more than
one material per chunk, or a Uniform chunk that an edit made a Node), they cost 24.89 / 46.67 /
91.27 B per column under marker A, 1.27 / 2.37 / 4.64 B under marker B and 0.05 / 0.09 / 0.17 B as
chunk-level entries (F9 (c)), against b0's headroom of 0.202 / 0.183 / 0.105 B (revision 3). Their
per-id arrays come on top (E11).

**E10. Generation cost** (for W2): 80 k regenerated bricks per second per core [EST r05 N1]; LOD 0
chunk generation 1.9–2.2 ms per chunk on one thread [MEAS r05 §4.2, on 05's generator].

**E11. Per-id arrays** (revision 3) [MEAS B-0010 `ids`; DERIVED ADR 0027, section `ids`]:

- Generation, 2 B per id: 0.661–0.841 / 0.721–0.770 / 0.746–0.758 B per ring column on the
  terrain family and 0.295–0.317 B on W-CITY, above b0's headroom of 0.105–0.202 B. Decision 10's
  rule gives 1.0 B per column on every tier: 9.8 / 33.9 / 128.3 MB live at N0.
- `light_page`, 4 B per id from M5: report 04 §4.5 counts the "brick → page indirection" in the
  lighting pool at 8 / 8 / 16 MB for about 2 M bricks [EST r04]. One entry per id needs 16.5 /
  52.2 / 194.5 MB live at ring 0 alone; one entry per exposed brick 3.3 / 9.9 / 35.8 MB.
- The CPU store holds generation too (ADR 0020 §6; `vx-voxel`'s `IdAllocator`): 0.309–0.811 B per
  window column. R plus generation reaches 24.294 B per window column (W-TG-L, eye_aerial_25m),
  above ME-3b's 24 B on R alone.
- Deep solid: a Uniform chunk takes 512 ids (ADR 0020 §6). If every deep brick keeps an id,
  generation adds 0.25 B and `light_page` 0.50 B per column per chunk layer: 6.00 / 11.25 / 22.00 B
  and 12.00 / 22.50 / 44.00 B per column over ring 0's 24 / 45 / 88 layers below the eye's chunk.

**E12. `Annular` rings and extra vista rings** (revision 3) [DERIVED ADR 0027, sections `annular`,
`vista`]:

- `Annular` (05 §4.1's LOW option; ADR 0020 §12 rejects it until an ADR defines it): ring k drops
  the LOD-k chunk columns that ring k − 1 covers, R² of (2R + 1)², a share of 0.2399 / 0.2445 /
  0.2472 of every coarser level, or 0.2016 / 0.2233 / 0.2361 if one LOD-k chunk is kept on each
  side for the transition band and hysteresis [ASSUMPTION ADR 0027]. It saves 92.4–110.0 /
  290.4–318.1 / 911.5–954.4 MB of pool at 01's figures, against Decision 10's shortfall of 62.8 /
  318.0 / 1,078.3 MB, and 111.7–133.0 / 364.4–399.0 / 1,207.2–1,264.0 MB at 05's, against 158.8 /
  649.0 / 2,330.6 MB. It closes LOW at 01's figures and MID only without the overlap (0.1 MB
  left); it closes no tier at 05's figures.
- One extra vista ring at the frozen ring size costs 81.2 / 280.2 / 1,060.0 MB of pool at 7 B per
  column [EST r01] (64.9 / 217.6 / 809.7 MB under `Annular` with the overlap); ADR 0023 §12 item
  8's 40.7 / 162.7 / 650.8 MB were computed before the ring-shape correction (Context). The world
  pool holds no extra ring on either estimate (E8), so extra rings come from the VRAM reserve or
  not at all. After Decision 14 transfers the shortfall, the reserve has room for 7 / 2 / 4 whole
  extra rings at 01's figures and 6 / 1 / 2 at 05's; on MID, 05's shortfall plus three rings is
  1,489.5 MB against a reserve of 1,000 MB.

**E13. Ring edges** (revision 3) [EST ADR 0027, section `edges`; DERIVED, section `deep`]:

- Decision 4 (a) leaves a brick undeferred when it cannot see a face neighbour. On ring 0's
  lateral faces, with (a) on resident data, such bricks lie in 1.02 / 0.55 / 0.28% of ring columns:
  ≈ 0.111 / 0.059 / 0.030 B per column if edge columns hold their row's average deferred payload
  bytes, within b0's headroom. B-0010 evaluated N1a on whole-world content, so its rows do not hold
  this cost. On LOW, ring 0 (49 chunks wide) lies inside the simulation window (61), whose CPU store
  holds the neighbours; on MID (91) and HIGH (177) it extends past it.
- The ring's bottom face in deep solid is the same case: one undeferred brick layer, 1.25–16.25 B
  per column if its bricks hold two or more materials (pad16 payloads of 80–1,040 B per 64
  columns). The fixtures' rows hold the analogue at the extent floor, whose bricks are never
  deferred because outside the extent counts as empty.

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
    reserved bit set, for a chunk whose 512 bricks are all full and deferred; bits 16–31 hold the
    fallback material, and the GPU form holds no ids for the chunk (as under marker B). It costs
    8 B where marker A costs 4,248 B and marker B 216 B (E9). On exposure the chunk becomes a
    marker B Node (`word0` bit 4), so (c) is used only with marker B. ADR 0020's owner picks the
    bit; ADR 0020 §4 keeps entry kind 3 for "not resident" (M2) and lets reserved entry bits change
    only by revising or superseding ADR 0020, so (c) after the freeze needs a superseding ADR.
  - Serialised blobs and entries (standalone, disk) and the CPU store never set them, and their
    decoders keep rejecting them (ADR 0020 §4's rules for serialised blobs are unchanged). The CPU
    twin (`vx-raycast`) accepts them in the GPU form from M3, for parity (ADR 0020 §11).
- **Marker B is decided at M3** with B-ISA (its rank change against ADR 0005 §5's rule) and B-RES
  on M2 content. It saves 2.05–2.64 B per LOD 0 column over A on the terrain family (E2) and its
  cost grows about 20× slower with solid depth (E9). **Rule:** if ME-3a (ii) fails on `vx-gen`
  content with deep terrain (cliffs, castle mounds: ADR 0023's world reference) under marker A,
  marker B is adopted at M3 ahead of Decision 14's order, with (c) for chunks whose bricks are all
  deferred, provided B-ISA does not reject it. At ring 0's depth neither marker alone fits b0's
  headroom on deep multi-material solid (24.89 / 46.67 / 91.27 B per column under A, 1.27 / 2.37
  / 4.64 B under B); (c) does (0.05 / 0.09 / 0.17 B; E9).
  **Gap (revision 2):** marker B also removes deferred inline bricks from `brick_ref`, and F10
  (Decision 5) carries content only for payload bricks, so the renderer has no material for an
  exposed deferred inline brick. Adopting marker B therefore also needs either F10 extended to
  `Uniform(m)` content for full bricks of Node chunks (an amendment of ADR 0021, after the freeze
  through a superseding ADR) or a renderer-side copy of those bricks' `brick_ref` entries (4 B
  each); the M3 decision names which. (c) has the same gap, and there the copy would hold 2,048 B
  of refs per chunk, so with (c) the F10 extension is the remedy (revision 3).
- Marker A′ and marker C are not reserved (Options).

### 4. GPU-form rules (`vx-gpu`, M3)

- (a) **Which bricks.** The uploader may defer any subset of the N1a set, evaluated on the world
  content it uploads from. A face-layer voxel it cannot see counts as empty, so a brick next to
  missing data is not deferred. Subsets that need only `full_brick_mask` bits (N1b) are allowed.
  On data that is resident only, (a) leaves ring 0's lateral edge bricks undeferred (≈ 0.111 /
  0.059 / 0.030 B per column, within b0's headroom) and, in deep solid, the brick layer at the
  ring's bottom face (1.25–16.25 B per column if multi-material) (E13, revision 3).
- (b) **When.** The deferred set of a chunk is computed when its blob is uploaded whole (image,
  stream-in, re-upload) and only shrinks under epoch transitions: a deferred brick leaves it when
  it appears in `changed` (its new content arrives by copy-on-write), in `retired`, or in `kept`
  with EXPOSURE (its content arrives with the epoch, Decision 5).
  **Gap (revision 2):** (a) counts a face layer the uploader cannot see as empty, but (b) shrinks
  the set only under epoch transitions. When a face-neighbour chunk leaves LOD 0 residency (ring
  motion, pool-pressure coarsening), a deferred brick on that face is no longer covered by (a)'s
  rule, and a ray reaching it from the coarser level reads PENDING. `vx-gpu` (M3) either
  un-defers such bricks on the eviction or evaluates (a) on world content rather than on resident
  data, with a test that moves the ring. E4's 0 PENDING reads cover whole-world LOD 0 walks only,
  with no ring boundary and no LOD transition.
- (c) **PENDING reads.** A ray that reads a PENDING brick shades it as uniform solid of the marker's
  material (ADR 0007 §1; c-gpu L4) and increments `pending_reads`. Expected 0 on every view (E4); a
  non-zero count on a fixture view is a defect explained ray by ray.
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
per ring column (LOW / MID / HIGH) and takes each tier's largest row over b0 (by 0.402 / 0.334 /
0.369 B); `occ_aligned_8` adds 0.156–0.202 / 0.163–0.183 / 0.150–0.171 B and takes it over b0 on
LOW (by 0.0002 B) and HIGH (by 0.066 B), with 0.0004 B left on MID. Adopting either therefore
needs a re-split by Decision 10's rule, paid by marker B's or dedup's saving or by Decision 14's
order. (Revision 1 compared E6's whole-world deltas with the ring-row headroom.)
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
  does not fit deep content.

### 10. VRAM world pool split per tier

ME-1's caps and the world pool rows (0.60 / 1.60 / 5.0 GB) do not change. Inside the pool, the
measured component gets its measured worst case and the unmeasured component the residual:

- **Rule.** LOD 0's allocation b0 is the terrain family's largest R^A_N1a per ring-0 column (E2)
  plus at least 0.1 B, rounded up to a multiple of 0.5 B: **13.0 / 11.5 / 11.0 B per column**.
  LOD 0's generation array gets its largest measured value by the same rule: **1.0 B per ring
  column** on every tier (E11; revision 3). Planes take ME-6's cap at the tier's largest σ. The
  allocator takes α = 6.2% of live bytes and ADR 0006 §4 10% of the pool. The coarser levels take
  the rest.
- **Why LOD 0 gets its measured need:** it is the only level measured; destruction happens there
  and its bytes are set by Decisions 1–3; the coarser levels' bytes depend on choices still open
  (shell-only encoding, ADR 0005 §4; B-FAR's O2; visibility-driven residency, B-RES; levels and q,
  the M8 ADR), and the residual rule fails by construction (Options).
- **Where the per-id arrays live, and which row pays** (revision 3; ADR 0006 §1):
  - generation in the GPU: a dense array in the world pool, indexed by the ids the GPU form holds;
    LOD 0's share is the generation row below; the coarser levels' share is inside "the rest", so
    B-FAR's and B-RES's per LOD-k target includes it, while 01's and 05's figures predate
    `BrickId` and count none [READ r01, r05];
  - `light_page` in the GPU (M5): the lighting pool, where report 04 §4.5 counts it (8 / 8 / 16 MB
    for about 2 M bricks). One entry per id needs 16.5 / 52.2 / 194.5 MB live at ring 0 alone, one
    per exposed brick 3.3 / 9.9 / 35.8 MB (E11): an input to the M5 lighting ADR (ADR 0014; O9,
    B-L14), which keys `light_page` by exposed bricks or re-sizes the lighting pool within ME-1;
  - generation in the CPU store: the near-field row (Decision 11).
  ME-3a and ME-3b stay on R's bytes; the arrays are rows of the splits, not part of ME-3.

| MB (live unless stated) | LOW | MID | HIGH | Evidence |
|---|---|---|---|---|
| World pool (ME-1 row) | 600.0 | 1,600.0 | 5,000.0 | [ALLOC SYN §5.4] |
| Destruction reserve, 10% | 60.0 | 160.0 | 500.0 | [ALLOC] ADR 0006 §4 |
| Allocator overhead, 6.2% of live | 31.5 | 84.1 | 262.7 | [MEAS r05 §4.5, simulated] |
| LOD 0 ring 0, GPU form: b0 × N0 | 127.8 | 390.1 | 1,411.6 | [DERIVED ADR 0027 from MEAS B-0010] |
| LOD 0 generation: 1.0 B × N0 | 9.8 | 33.9 | 128.3 | [DERIVED ADR 0027 from MEAS B-0010] |
| Attribute planes: 0.5 B × σ_max × N0 | 35.5 | 99.0 | 339.0 | [ALLOC ADR 0023] × [MEAS B-0010] |
| LOD ≥ 1 rings: the rest | 335.2 | 832.9 | 2,358.4 | [DERIVED ADR 0027] |
| … per LOD-k column (target for B-FAR and B-RES, generation included) | 5.68 B | 4.91 B | 4.59 B | [DERIVED ADR 0027] |
| … mean of 05's figures over the tier's levels | 7.96 B | 8.15 B | 8.44 B | [EST r05] |
| … mean of 01's shell figures over the tier's levels | 6.58 B | 6.50 B | 6.38 B | [MEAS r01 Table B, synthetic; 7 B for k ≥ 4, EST r01] |
| Shortfall in pool bytes at 01's / 05's figures | 62.8 / 158.8 | 318.0 / 649.0 | 1,078.3 / 2,330.6 | [DERIVED ADR 0027] |
| VRAM reserve (ME-1, ARCHITECTURE §8.3) | 680 | 1,000 | 5,450 | [ALLOC] |

On either estimate the coarser levels exceed their share; the shortfall fits inside the VRAM
reserve on every tier, so ME-1 holds if Decision 14 reaches its step 5. (Revision 2's split had no
generation row: the rest was 345.1 / 866.8 / 2,486.8 MB and the shortfall 51.2–147.2 /
278.0–609.0 / 926.9–2,179.1 MB.) **The reserve is claimed twice** (revision 3): ADR 0023 §12 item
8's plan of record adds extra vista rings "as fit the world and lighting pools", and on current
estimates the world pool holds none on any tier (E12), so extra rings, too, could come only from
the reserve, against ME-1's unchanged pools. On MID, 05's shortfall leaves room for one extra ring
in the reserve, and three rings with that shortfall need 1,489.5 MB of a 1,000 MB reserve (E12).
The owner sees this through ADR 0024 Q1. The split is Proposed and interim until B-FAR and B-RES
(M2 exit) measure the coarser levels; the vista and residency ADR of ADR 0023 §12 item 8 records
the split with the ring counts and divides the reserve, and the M8 tier-preset ADR fixes it.

### 11. RAM near-field split per tier

ME-2's caps and the near-field rows (0.6 / 1.5 / 4.0 GB) do not change. The simulation window is a
`SimProfile` value, the same on every tier (ADR 0007 §4), and W1 keeps every payload in RAM, so the
window costs R:

| MB | LOW | MID | HIGH | Evidence |
|---|---|---|---|---|
| Near field and journal (ME-2 row) | 600.0 | 1,500.0 | 4,000.0 | [ALLOC] |
| Simulation window, 24 B × 15,241,216 columns, one focus point | 365.8 | 365.8 | 365.8 | [DERIVED ADR 0027 from MEAS B-0010 Table 5] |
| Generation in the CPU store, 1.0 B × 15,241,216 columns | 15.2 | 15.2 | 15.2 | [DERIVED ADR 0027 from MEAS B-0010] |
| Residency tables | 29.0 | 29.0 | 29.0 | [EST r05 §4.6] |
| Compressed chunk cache and journal: the rest | 190.0 | 1,090.0 | 3,590.0 | [DERIVED ADR 0027] |
| … against 05's cache estimate | −66.0 | +578.0 | +1,590.0 | [EST r05 §4.6: 256 / 512 / 2,000] |

- The window's allocation follows Decision 10's rule: the largest R per window column (23.483,
  E3) plus at least 0.1 B, rounded up to 0.5 B: 24 B. The CPU store's generation array (ADR 0020
  §6) gets 1.0 B per window column by the same rule (largest 0.811 B, E11; revision 3). Revision 2
  had no generation row: the rest was 205.2 / 1,105.2 / 3,605.2 MB.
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
  around each fixture view, and over the whole fixture (judged against every tier's value, i.e.
  11.0 B in (ii)). Both rules must hold:
  - (i) **≤ 3.0 B per surface voxel**, every tier (kept);
  - (ii) **≤ 13.0 / 11.5 / 11.0 B per column** (LOW / MID / HIGH), Decision 10's b0.
- **ME-3b, RAM, the CPU store.** Accounting R over the simulation window (the `SimProfile` default)
  around each fixture view and the extent centre: **≤ 24 B per window column**, every tier.
- Neither counts the per-id arrays: generation has its own rows in both splits (Decisions 10, 11)
  and `light_page` is the lighting pool's (revision 3).
- **Measurement protocol for ME-3a at M3** (revision 3). Under Decision 4 (a) on resident data the
  deferred set depends on upload order. ME-3a is measured with every chunk of ring 0 resident and
  no upload pending. If `vx-gpu` evaluates (a) on resident data, the record measures two upload
  orders (Morton and reverse Morton) and ME-3a must hold on both; if it evaluates (a) on world
  content, one order suffices and the record says so. B-0010's modelled bytes are the
  whole-world evaluation, without ring-edge bricks (E13).
- **Why these thresholds.**
  - (ii) and ME-3b are the pool rules: Decisions 10 and 11 derive them from ME-1 and ME-2's rows
    and the measured counters. They are present values of a formula: when the presets change (M8)
    or B-FAR and B-RES re-split the pool (M2 exit), the values are re-computed by the same rule.
  - (i) is not re-derived from the pool: σ ranges 3.353–7.229 on the fixtures' ring rows (E2), so
    b0 / σ spans 1.80–3.88 B per surface voxel (section `pool`) and no single per-surface-voxel
    value maps onto the pool. It stays the content-normalised format rule anchored on Table A
    (1.1–2.9 B [MEAS r01]) and binds where per column is not representative: vertical content such
    as W-LIT (E7) and B-REP-MASONRY's walls.
  - ME-3b has no per-surface-voxel rule: W1 keeps hidden payloads in RAM by design, so bytes per
    surface voxel grow with solid depth, which the simulation must hold; the window is defined in
    columns (ADR 0020 §12).
- **Results now** [MEAS B-0010]: ME-3a passes on every fixture row (R^A_N1a ≤ 12.798 / 11.317 /
  10.895 B per column on the terrain family, ≤ 4.838 on W-CITY; 1.156–2.458 B per surface voxel on
  ring rows and 1.195–2.605 on whole fixtures). ME-3b passes (≤ 23.483 B per window column).
  ME-3a is judged on B-0010's modelled R^A_N1a (identity-checked against serialised blobs: 0
  mismatching nodes) until `vx-gpu` produces real GPU-form bytes (M3).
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
resident in VRAM" (r07 §3.1), and its survey counted a brick pool as "full-detail voxel slots".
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
closed in this order, each step only if its gate passes, until the pool holds:

1. **Marker B** in the GPU form at every level, with F9 (c) for chunks whose bricks are all
   deferred (LOD 0: −23.8 / −90.1 / −362.7 MB of pool at the smallest ring-row saving, E2
   [DERIVED ADR 0027]; LOD ≥ 1 not measured), if B-ISA accepts its rank change (M3).
2. **Visibility-driven residency** for LOD ≥ 1 (B-RES, B-STR-9; 05 cites 2–12% resident in
   Aokana [READ via r05]).
3. **Pool dedup** after N1a (Decision 7).
4. **`Annular` LOD ≥ 1 rings** (revision 3): 92.4–110.0 / 290.4–318.1 / 911.5–954.4 MB of pool at
   01's figures and 111.7–133.0 / 364.4–399.0 / 1,207.2–1,264.0 MB at 05's (E12). Gates: an ADR
   that defines `Annular` (ADR 0020 §12), keeping the transition band and hysteresis; a DS5 run
   with pool-pressure coarsening, which must then stream the coarser level into the hole, at stall
   0 (PF-9) and with 0 GX-13 pops above τ_pop; and the M5 lighting ADR's statement that no
   lighting pass reads LOD k inside ring k − 1.
5. **Transfer from the VRAM reserve** within ME-1's caps, up to the measured shortfall (on
   today's estimates ≤ 158.8 / 649.0 / 2,330.6 MB against reserves of 680 / 1,000 / 5,450 MB),
   recorded by the vista and residency ADR at the M2 exit. That ADR also divides the reserve with
   ADR 0023 §12 item 8's extra vista rings, which on current estimates have no room in the world
   pool (Decision 10; E12), and the owner is told through ADR 0024 Q1.
6. **Tier presets** (levels, q) in the M8 ADR, with ring 0 bounded below by PF-7 (Decision 13).

Steps 1–3 cost work, not quality; step 4 costs work and the free coarser fallback under pool
pressure, so its gates test that; step 5 spends the reserve kept for unknowns (driver internals
are an estimate [EST r07]) and for the vista rings; step 6 costs view distance and LOD quality
(AD-9, GX), so it is last. On MID and HIGH the largest measured lever (step 1, 90.1 and 362.7 MB)
is smaller than the shortfall at 01's figures (318.0 and 1,078.3 MB), so steps 2, 4 or 5 are
expected to be needed there. (Revision 2 had no step 4 and a smaller shortfall, without the
generation row.)

### 15. What stays an estimate, and the gate that settles it

| Quantity | Now | Gate (milestone) |
|---|---|---|
| Coarser levels' bytes per LOD-k column | [EST r05] / [MEAS r01, synthetic]; target 5.68 / 4.91 / 4.59 B, generation included | B-FAR, B-RES (M2 exit); vista and residency ADR |
| Allocator overhead α | 6.2% [MEAS r05, simulated] | B-STR-3 (M2/M3) |
| Compressed cache size | 256 / 512 / 2,000 MB [EST r05]; 190.0 MB left on LOW | B-STR-4 (M2) |
| Deep-terrain content; marker A vs B and F9 (c) | not in any fixture (E9) | `vx-gen` B-REP (M2); B-ISA, B-RES (M3) |
| Per-id arrays: index policy; `light_page`'s pool | generation 1.0 B per column in both splits; `light_page` 16.5 / 52.2 / 194.5 MB live at one entry per id against r04's 8 / 8 / 16 MB (E11) | M2 `vx-world` ADR and `vx-gpu` (M3) on deep `vx-gen` content; M5 lighting ADR (B-L14) |
| N1a evaluation cost at upload (Decision 4 (e)) | not measured | `vx-gpu` with B-STR-5 (M3) |
| `Annular` LOD ≥ 1 rings | 20.2–24.7% of the coarser levels [DERIVED, ASSUMPTION for the overlap] (E12) | an ADR that defines `Annular`; B-RES, DS5 under pool pressure (M2–M3) |
| The VRAM reserve's division (shortfall vs vista rings) | both claim it (Decision 10) | vista and residency ADR (M2 exit); the owner (ADR 0024 Q1) |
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
  physics (Decisions 1–2), and the M1 freeze needs only reserved fields (F9: two markers and a
  chunk-level entry) and one epoch change (F10).
- Destruction costs no generation: exposure is upload only, ≤ 2,464 B per DS5 blast measured
  (Decision 6).
- Every budget row has a formula, an evidence tag and a gate; the shortfall is stated, sized and
  covered by a pre-registered order instead of an unmeasured assumption (Decisions 10, 14, 15).
- PF-7 and ME-3 are defined for the deferred form, so M3 can measure them as written.

**Negative**

- **The world pool does not close on terrain at the provisional presets on current estimates**
  (E8): 62.8–2,330.6 MB short depending on tier and estimate, generation included. ME-1 holds
  only through Decision 14 (steps 4–6 on MID and HIGH unless B-RES's residency gain is large).
- **No extra vista ring fits the world pool on any tier on current estimates** (E12): ADR 0023
  §12 item 8's extra rings and Decision 14's step 5 both draw on the VRAM reserve, and the owner's
  view distance (ADR 0024 Q1) depends on how the vista and residency ADR divides it.
- The per-id arrays cost 1.0 B per column in both splits today and, at one entry per id, grow with
  deep content by 0.25 B (generation) and 0.50 B (`light_page`) per column per chunk layer (E11);
  the id policy (Decision 9) becomes a memory decision, and r04's lighting pool line for
  `light_page` is short by a factor of 2–12 at ring 0 alone.
- GPU bytes differ from CPU bytes (a weakening of ADR 0005's "one record, no transcode" for the
  pool only): the uploader re-encodes markers, and the CPU twin needs a GPU-form path at M3.
- ME-3a's per-column values sit 0.105–0.202 B above the measured maxima: a heavier material set
  (ADR 0025) or a layout candidate (Decision 8) exceeds them and forces a re-split.
- Marker A's bytes grow with solid depth (0.648 B per column per metre of multi-material solid,
  E9), which the fixtures do not exercise; at ring 0's depth only F9 (c) fits deep multi-material
  solid, so the Elden Ring-style world (cliffs, castle mounds) may force marker B with (c), and with
  them F10's `Uniform(m)` extension (Decisions 3, 5).
- ME-3b and the generation row leave LOW's cache 66.0 MB below 05's estimate; RAM levers are M2
  decisions.
- The epoch carries exposure content (F10): up to 69,680 B more per DS5 blast in the worst case.

**Follow-ups**

- ADR 0020's owner: freeze item F9 (AR-18), (a) to (c), before the M1 freeze.
- ADR 0021's owner: freeze item F10 (AR-17) before the M1 freeze, or by M3 through a superseding
  ADR; optionally with the `Uniform(m)` extension of Decision 5.
- The lead: PF-7 (R)'s reading (Decision 13) and the 1.5× rule on new content, before the runs
  Decision 12 names (proposed as ACCEPTANCE §7 items 26 and 27, beside items 24 and 25 on ME-3);
  and how the VRAM reserve is divided between Decision 14's step 5 and the vista rings, with the
  owner's Q1 (proposed as the README's open question 32).
- ADR 0014's owner and the M5 lighting ADR: `light_page`'s key (exposed bricks or every id) and
  the lighting pool's indirection line (E11).
- ADR 0024 §22 and the README: add F9 and F10 to the freeze list; README index row and reserved
  numbers; three rows in "Known corrections to research reports" (05 §4.6's ring shape and RAM
  window; 04 §4.5's brick → page indirection, E11).
- ACCEPTANCE: ME-3 split into ME-3a and ME-3b; PF-7 (R)'s definition after the lead's ruling;
  AD-5's threshold text; §7 item 24's settlement and items 26 and 27. ARCHITECTURE §8.3: the two
  split tables and the lighting row's note. STATUS: the ME-3 lines and the risk rows. (Proposed
  texts are with the lead; this ADR does not edit those files.)
- ADR 0023 §12 item 8's figures "on 05's base (0.37 / 1.31 / 4.5 GB)" assume disc windows; at the
  frozen rings 05's base is 0.62 / 1.87 / 6.10 GB (Context), one extra ring costs 81.2 / 280.2 /
  1,060.0 MB of pool, and the world pool holds no extra ring on current estimates (E12): for ADR
  0023's owner.
- M2: B-FAR, B-RES, B-STR-4, B-STR-3, `vx-gen` B-REP with deep terrain; the `vx-world` ADR
  decides CPU-store dedup and exposed-only ids for ME-3b and the per-id arrays' index (Decision 9).
- M3: `vx-gpu` implements Decisions 3–4 (marker A, `pending_reads`, the CPU twin's GPU-form path,
  the ring-motion test of Decision 4 (b), the cost of Decision 4 (e)) and measures ME-3a by
  Decision 12's protocol; B-ISA decides marker B, F9 (c) and the layout variants; B-COW-1 and
  B-STR-5 time the exposure upload.
- ADR 0023's AR-16 (with ACCEPTANCE ME-3): ME-3a's per-column values and Decision 10's split hold
  no vegetation (Decision 12); a forested case is reported beside B-REP-LIT before B-VEG (M5), and
  the tree share of the pool is set with the vista and residency ADR (ADR 0023 §12 item 8).

## Verification

1. **Derived numbers.** From the repository root, `python3 -I tools/m1/adr0027-derive.py`
   prints every [DERIVED ADR 0027] number in this ADR from `docs/benchmarks/results/0010-budget/`
   (sections `inputs`, `rings`, `tiers`, `ids`, `pool`, `pf7`, `ram`, `storm`, `levers`, `deep`,
   `annular`, `vista`, `edges`); the script asserts that each ring row's radius matches the
   presets, that each window row lies within 61 × 61 chunk columns, that b0 and the window
   allocation follow Decision 10's rule and that the pool split sums to the pool. A reviewer
   re-runs it and checks every number of E2, E3, E5, E6, E8, E9, E11–E13 and Decisions 3–14
   against its output and B-0010's tables. `review` names the sections that hold the
   independent review's figures (`ids`, `deep`, `annular`, `vista`, `edges`), which revision 3
   adopts.
2. **Independent review** (AGENTS.md rule 8): every [MEAS] number against B-0009, B-0010 and
   B-0011; every rule against ADR 0005, 0006, 0007, 0010, 0020 and 0021 as cited; that no ME-3 FAIL
   of B-0009 is re-judged.
3. **M3 (`vx-gpu`):** a test that the GPU form with marker A decodes to the same occupancy as the
   CPU store; CPU-twin parity on the GPU form with PENDING bricks (0 hit mismatches against mode V,
   as gate 2); `pending_reads` = 0 on every fixture view; ME-3a measured on real GPU-form bytes and
   compared with B-0010's model; serialised blobs with bit 30 or `word0` bit 4 set rejected.
4. **M2:** B-FAR and B-RES report bytes per LOD-k column against Decision 10's target; ME-3a and
   ME-3b on `vx-gen` content with deep terrain; B-STR-4's cache size against Decision 11.
5. **Storm budgets:** DE-2's meters with the exposure allocation under DS1–DS6 (M2 gate 5, M4).

## Supersedes / Related

Supersedes nothing. Answers ADR 0005's Follow-up "or the VRAM budgets are re-derived" and ADR 0026
L43; settles L46's two layout candidates and L47's id question for M1. Requests amendments to ADR
0020 (F9, AR-18) and ADR 0021 (F10, AR-17); proposes restatements of ACCEPTANCE ME-3 and PF-7 and of
ARCHITECTURE §8.3's world rows. Related: 0006 (ids, pool, reserve), 0007 (rings, windows), 0009
(O3), 0010 (PENDING, admission), 0023 (§7.1 planes, §12 item 8 vistas, AR-16 vegetation), 0024
(§22 freeze items), 0025 (materials), 0028 (L52 two-sided 1.5× rule, L54 filled-world per-column
rule, L55 W-LIT lower bounds), 0014 (`light_page`, O9), B-0009, B-0010, B-0011.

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
  - R13: `Annular` LOD ≥ 1 rings are an option and Decision 14's step 4 (E12).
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
