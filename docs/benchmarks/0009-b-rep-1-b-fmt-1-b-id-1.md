# B-0009: B-REP-1, B-FMT-1 and B-ID-1 (M1 forms) on the four M1 fixtures

**Question:** M1 exit gate (3) of SYNTHESIS §6 (records for B-REP-1, B-REP-LIT and B-FMT-1) and the
CPU part of B-ID-1 (ADR 0006, ADR 0020 Follow-ups):

- **B-REP-1** (SYNTHESIS §3.2 row "B-REP-1 / B-REP-LIT"): B8P bytes per surface voxel, per brick and
  per column, raw-mode brick count, distinct materials per brick, and the bytes of the LOD 0 window,
  against report 01 Table A with the 1.5× criterion of ME-3 / ADR 0005 ("within 1.5× of 01 Table A,
  or the VRAM budgets are re-derived"), and ME-3's targets (≤ 3.0 B per surface voxel, ≤ 16 B per
  2.5 cm column).
- **B-FMT-1** (M1 form; ADR 0005 §5, ADR 0020 Follow-ups "bytes and steps in M1; B-ISA completes it
  in M3"): each optional header aid on against off: storage bytes, steps per ray and bytes per ray.
- **B-ID-1** (M1 form): id and generation memory per fixture, the ids held by interior bricks of
  Uniform chunks (ADR 0020 Consequences), and the CPU half of the history-rejection criterion (c-gpu
  F2: rejected pixels within the changed bricks' screen area plus one brick).

**B-REP-LIT is out of scope:** its W-LIT scenes (ADR 0020 Follow-ups: an openly licensed interior
voxelised at 2.5 cm, with its licence recorded) do not exist, so B-REP-LIT is not measured and M1
gate 3 stays open on it.

**Evidence class:** (a) counters (ADR 0004 §1): bytes, voxels, bricks, ids, steps, distinct 32-byte
sectors, pixels. No timing.

**Verdict:** **B-REP-1:** Table A's 1.5× criterion (on bytes per surface voxel, accounting T) passes
on W-TG and W-RUB-M1 and **fails on W-CITY and W-TG-L** (W-CITY: 2.290 B against 1.11 B for Table
A's buildings scene, 2.063×; W-TG-L: 4.769 B against 2.94 B for Table A's terrain_grass scene,
1.622×), so by ADR 0005's rule **the VRAM budgets are to be re-derived**. ME-3's targets on the
resident accounting R (≤ 3.0 B per surface voxel, ≤ 16 B per column) **fail on W-TG, W-RUB-M1 and
W-TG-L** and pass on W-CITY. No brick is in raw mode and no chunk is Uniform on any fixture.
**B-FMT-1 (M1 form):** every aid's storage, steps and bytes per ray are recorded with all walk and
layout checks passing (pass); the keep-or-drop rule needs B-ISA's instructions per step (M3), so no
aid is enabled or dropped here. **B-ID-1 (M1 form):** id and generation memory recorded; 0 ids in
Uniform chunks (there are none); history rejection under a static camera stays within the changed
bricks plus one brick (pass), but with carve-only edits that count is 0 by construction, so the
allowed-area rule itself is **not tested** here (it needs insert traces, M4/M5); the discriminating
results are 0 unstable ids of unchanged bricks and the whole-chunk comparison ("B-ID-1 (CPU part)"
below). **B-REP-LIT: not measured** (W-LIT does not exist).

**Date:** 2026-12-16. Record run (run 1): 08:17:09 to 09:29:28 UTC.

**Machine, toolchain, commit:** as B-0007 (the cloud dev container, 4 vCPUs, rustc 1.97.0, release,
x86-64-v3; commit `50225e67717c7e0165684d5bb46de7cdc99051fd`, `dirty: false` in every record).

## Read first: the VM was loaded

The 1-minute load average was 1.64–5.84 at the start and end of the run 1 records (B-0007's "Run
environment" table), above ADR 0004 §5's idle limit of 1.5. Nothing in this record is a timing; all
results are counters, which do not depend on load.

## Method

Program and run: as B-0007 (one process per fixture, the fixture built once with seed 0; every
number below comes from that pass, in the order gate 2, B-AADF-1 steps, B-REP-1, B-FMT-1, B-ID-1,
DS5; B-REP-1 and B-FMT-1 measure the world as built, before any edit). Definitions:
`crates/vx-raycast/examples/m1_stage_c/{surface,rep,fmt,ids}.rs` and `tools/m1/README.md`.

### Surface voxel (exactly as report 01 Table A)

A **surface voxel** is an occupied (non-zero material) voxel with at least one empty 6-neighbour,
where a neighbour **outside the grid counts as empty**. This is report 01 §4.1's metric as
`proto-voxrep`'s `analyze` computes it (`Grid::get` returns 0 outside the grid,
`docs/research/prototypes/proto-voxrep/src/main.rs` lines 92–97; surface loop lines 593–605), and
the same definition as `VoxelWorld::stats().surface_voxels`. The harness's per-chunk count (64 × 64
rows of `u64` with one boundary plane of each neighbour chunk) is tested against
`VoxelWorld::stats()`. A variant that treats outside neighbours as solid (it drops the extent's
bottom and side walls) is printed as context only.

### Byte accountings

- **T (Table A style):** the accounting of `proto-voxrep`'s `analyze` for Table A's "B8P palette,
  rank-compacted indices" row (`proto-voxrep` lines 611 and 652): payload bytes (ADR 0020 §3
  lengths, 4-byte aligned, no granule padding) + 4 B per chunk of the whole extent + per Node chunk
  8 + 64 + 64 + 4 B per non-empty brick. Table A's 1.5× rule is judged on T, per surface voxel
  (Table A's primary unit; ADR 0005 and ACCEPTANCE ME-3 say "within 1.5× of 01 Table A" without
  naming the unit): W-TG, W-RUB-M1 and W-TG-L against Table A's terrain scene (2.94 B), W-CITY
  against its buildings scene (1.11 B). Per column (Table A's KiB per m²) T is within 1.5× on every
  fixture (Table 1), so the two failures depend on this choice of unit. W-RUB-M1 is mostly W-TG's
  terrain with one 10 m pile, so terrain is its scene; Table A's rubble row (1.74 B) is printed as
  context. The verdicts on ME-3's targets are the same under T and R (Table 1: T is also above
  3.0 B per surface voxel and 16 B per column on the W-TG family and below both on W-CITY).
- **R (resident M1 store):** 8 B per chunk entry of the extent + the serialised node blobs (ADR 0020
  §4: 16 B header, 128 B masks, 4 B `brick_ref` and 4 B `brick_id` per non-empty brick, 16-byte
  granule padding, payloads). ME-3 ("resident geometry + material") is checked on R.
- **Per column:** bytes / (x · z voxel columns of the extent); one column is 2.5 × 2.5 cm, so 1,600
  columns per m². **Table A's units:** Table A prints "B per surface voxel (and KB per m²)"; the KB
  are KiB: 2.94 B × 5.33 surface voxels per column (report 01 §4.2) × 1,600 / 1,024 = 24.5. Table
  A's bytes per column are therefore KiB × 1,024 / 1,600 (terrain 15.68, buildings 7.23, rubble
  9.47, foliage 12.99 B).
- **Per brick:** bytes / non-empty bricks (all bricks of Uniform chunks included), and mean payload
  bytes per payload (mixed) brick.
- **Raw-mode bricks:** payload bricks stored in raw mode (16 bits per voxel; ADR 0020 §3).
- **Distinct materials per brick:** histogram over payload (mixed) bricks, the population of Table
  A's palette-size histogram, and over all non-empty bricks.

### LOD 0 window ("VRAM at the LOD 0 window")

The render LOD 0 window is a `LodPolicy` value (ADR 0007, ADR 0020 §12): ring 0 of
`vx_lod::ClipmapRings` for each PROVISIONAL tier preset, the cube [c0 − R, c0 + R]³ chunks around
the chunk of each view's eye (R = 24, 45 and 88 chunks for LOW, MID and HIGH). Bytes are accounting
R of the ring's chunks inside the extent; when the ring is not inside the extent (every fixture is
shallower than the ring in y, and the smaller ones narrower too) the bytes are a lower bound for a
world that fills the ring, so the comparison uses bytes per column. Report 05 §4.6 sized its LOD 0
VRAM (56 / 225 / 901 MB for LOW / MID / HIGH, full clipmap windows, terrain-like content) with 9.47
B per LOD 0 column, its measured terrain value **with N1** (lossless hidden-brick deferral: a full
brick with full neighbours stored as a regenerable uniform reference); without N1 it measured 16.9 B
per column (05 §4.6 table; 05 §1 item 5: N1 removes 53% of mixed bricks and 44% of chunk bytes on
terrain). M1's store has no N1, so both references are printed. LOD 0 VRAM in 05's model is linear
in bytes per column. The ADR 0020 §12 simulation window (RAM residency) is printed as context.

### B-FMT-1 walk and address model

A re-implementation of mode B from `vx-raycast`'s public skip primitives with a recorder of every
memory read (`fmt.rs`); the harness checks its hits **and** step counts against
`Tracer::trace(Mode::B)` on every ray (`base walk == mode B`). Configurations (`fmt.rs` `CONFIGS`;
ADR 0005 §5's four aids plus two layout candidates):

- `off`: ADR 0020 as shipped (mode B: brick → 4³ blocks by `occ` → voxels; `occ` at payload + 4).
- `cell_mask_in_blocks`: the per-brick 4³-cell mask (02 T4: one `u64` per payload brick, bit `cx +
  4cy + 16cz` set iff the 2³ cell holds a voxel) after the header (+8 B per payload brick, `occ` at
  + 12), as an extra level inside each non-empty 4³ block.
- `cell_mask_replacing_blocks`: the same mask and layout, with the 2³ cells replacing the 4³-block
  level (mode A's in-brick loop).
- `exposed_only_compaction`: exposed-only payloads (encoder variant chosen per brick only where the
  index width is ≥ 4 bits and the result is smaller: 64 B exposed mask + 16 B rank prefixes +
  indices of exposed voxels only; c-gpu F1); LOD 0 walk unchanged.
- `brick_summary_n5`: 02 N5's 4 B brick summary after the header; used at far LOD only, so at LOD 0
  its deltas are the 4 B and the 8-byte `occ` alignment they cause, not a summary effect.
- `occ_aligned_8` (ADR 0020 §3 candidate, not an ADR 0005 aid): a 4 B pad so that `occ` starts at
  payload + 8 and no `occ` word straddles a 32-byte sector; the same bytes and walk as
  `brick_summary_n5` at LOD 0.
- `node_masks_interleaved` (c-gpu L3 candidate, not an ADR 0005 aid): the node's `nonempty` and
  `full` words interleaved; same bytes as `off`.
- The coverage byte is `off` at LOD 0: it fits the payload header's reserved bits 13–31 (0 B) and is
  not read at LOD 0, so it is not a separate configuration.

Both cell-mask walks must return mode B's hits (checked on every ray; "hit mismatches vs off").
Rays: the same 960 × 544 primary and sun rays as B-0008. **Bytes per ray** follow c-gpu E5's method:
distinct 32-byte sectors touched per SIMD32 wave (the 8 × 4 pixel tile, no reuse between waves), ×
32 B, over the wave's cast rays; hit shading excluded. The pool is the resident M1 store laid out
flat (entry table at address 0, then every node blob in chunk-index order on 16-byte boundaries); an
aid's bytes go right after the payload header and every later payload and blob moves. The modelled
base layout is checked against the real blobs. **Reads counted:** chunk entry; the node's `nonempty`
word of the current brick; for a non-empty brick the lower `nonempty` words (rank popcount), its
`full` word and `brick_ref[rank]`; for a payload brick its 4-byte header, then the `occ` word of
each 4³ block visited; with the cell mask its 8-byte mask, and in the walk without a block level,
the `occ` word of each non-empty 2³ cell's block (the voxel tests read it). Steps per ray: outer +
inner, where a cell step counts as an inner step.

### B-ID-1 (CPU part)

- **Memory:** one 32-bit `BrickId` per non-empty brick (Node bricks: the node's side array; Uniform
  chunks: 512 ids from their base) and one 16-bit generation per id up to the id high-water mark
  (ADR 0020 §4; `generation bytes = 2 × high-water mark`). "Ids in Uniform chunks (interior)" counts
  the 512 ids of every Uniform chunk and, in brackets, those of its bricks that hold no surface
  voxel (ADR 0020 Consequences: "interior bricks of uniform chunks consume ids and generation
  entries"). "Unexposed bricks holding ids" counts the non-empty bricks of any chunk kind with no
  surface voxel: the ids an "ids only for exposed bricks" policy would drop, at 4 + 2 = 6 B each
  ("exposed-only saving").
- **History rejection (static camera):** per view up to four 1 m blasts (sphere carves r = 40
  voxels) at the voxels seen by pixels (W/2, H/2), (W/4, H/2), (3W/4, H/2) and (W/2, 3H/4) of the
  960 × 544 image; every pixel cast in mode B before and after each blast; a pixel's history key is
  (brick id, generation) of the brick it sees. A pixel is rejected unless it misses both times or
  sees equal keys; a rejected pixel is allowed if the brick it sees before or after lies within
  Chebyshev distance 1 (bricks) of a changed brick. Verdict: 0 rejected pixels outside the allowed
  area and 0 unstable ids of unchanged bricks. The whole-chunk scheme (every brick of a touched
  chunk gets a new id) is printed as context.
- **Check strength (the harness's `params.check_strength` in `b_id_1.json`; `tools/m1/README.md`):**
  carves only remove voxels, so a pixel whose brick is unchanged sees the same voxel afterwards. A
  rejected pixel's before-brick is therefore a changed brick unless an id is unstable, and "0
  rejected outside the allowed area" then holds **by construction**: under carve-only edits it
  cannot fail. The discriminating check here is "0 unstable ids of unchanged bricks"; the allowed
  area itself needs insert traces (bake-back, granular write-back, construction), which need M4/M5
  simulation (`params.deferred_edit_traces`).

### Commands

As B-0007 (`tools/m1/stage-c.sh docs/benchmarks/results/0007-0009-m1-stage-c --icount` under the
big-fixture lock, `CARGO_BUILD_JOBS=2`). Tables: `python3 tools/m1/stage-c-tables.py
docs/benchmarks/results/0007-0009-m1-stage-c <section>` with sections `rep`, `rep-materials`,
`window`, `fmt`, `fmt-delta`, `fmt-storage`, `id`.

## Results: B-REP-1

### Table 1: counts and bytes, Table A comparison, verdicts

| fixture | surface voxels (outside empty) / (outside solid) | chunks empty / uniform / node | non-empty bricks | node uniform / full mixed / partial bricks | raw-mode bricks | payload bytes | node blob bytes |
|---|---|---|---|---|---|---|---|
| W-TG | 83,707,437 / 63,835,631 | 17,871 / 0 / 14,897 | 6,270,476 | 3,475,892 / 1,997,119 / 797,465 | 0 | 278,900,300 | 350,244,128 |
| W-RUB-M1 | 88,636,140 / 68,764,334 | 17,824 / 0 / 14,944 | 6,301,269 | 3,475,892 / 1,997,649 / 827,728 | 0 | 283,928,720 | 355,687,312 |
| W-CITY | 413,745,163 / 306,348,291 | 347,264 / 0 / 62,336 | 16,236,831 | 7,518,614 / 7,194,459 / 1,523,758 | 0 | 872,496,784 | 1,069,499,392 |
| W-TG-L | 979,601,969 / 699,581,264 | 809,273 / 0 / 239,303 | 101,220,178 | 57,987,574 / 32,562,626 / 10,669,978 | 0 | 4,230,565,976 | 5,374,524,432 |

| fixture | accounting | bytes | B / surface voxel | B / column | KiB / m² | B / non-empty brick | mean payload B / payload brick |
|---|---|---|---|---|---|---|---|
| W-TG | T (Table A style) | 306,139,268 | 3.657 | 18.25 | 28.51 | 48.82 | 99.80 |
| W-TG | R (resident) | 350,506,272 | 4.187 | 20.89 | 32.64 | 55.90 | - |
| W-RUB-M1 | T (Table A style) | 311,297,252 | 3.512 | 18.55 | 28.99 | 49.40 | 100.49 |
| W-RUB-M1 | R (resident) | 355,949,456 | 4.016 | 21.22 | 33.15 | 56.49 | - |
| W-CITY | T (Table A style) | 947,560,204 | 2.290 | 9.04 | 14.12 | 58.36 | 100.08 |
| W-CITY | R (resident) | 1,072,776,192 | 2.593 | 10.23 | 15.99 | 66.07 | - |
| W-TG-L | T (Table A style) | 4,672,186,200 | 4.769 | 17.41 | 27.20 | 46.16 | 97.86 |
| W-TG-L | R (resident) | 5,382,913,040 | 5.495 | 20.05 | 31.33 | 53.18 | - |

| fixture | Table A scene | Table A B/surf | T B/surf | ratio | Table A KiB/m² (printed "KB") | Table A B/col (KiB x 1024 / 1600) | T B/col | ratio |
|---|---|---|---|---|---|---|---|---|
| W-TG | terrain_grass | 2.94 | 3.657 | 1.244 | 24.5 | 15.68 | 18.25 | 1.164 |
| W-TG | buildings | 1.11 | 3.657 | 3.295 | 11.3 | 7.23 | 18.25 | 2.523 |
| W-TG | rubble | 1.74 | 3.657 | 2.102 | 14.8 | 9.47 | 18.25 | 1.926 |
| W-TG | foliage | 1.72 | 3.657 | 2.126 | 20.3 | 12.99 | 18.25 | 1.405 |
| W-RUB-M1 | terrain_grass | 2.94 | 3.512 | 1.195 | 24.5 | 15.68 | 18.55 | 1.183 |
| W-RUB-M1 | buildings | 1.11 | 3.512 | 3.164 | 11.3 | 7.23 | 18.55 | 2.566 |
| W-RUB-M1 | rubble | 1.74 | 3.512 | 2.018 | 14.8 | 9.47 | 18.55 | 1.959 |
| W-RUB-M1 | foliage | 1.72 | 3.512 | 2.042 | 20.3 | 12.99 | 18.55 | 1.428 |
| W-CITY | terrain_grass | 2.94 | 2.290 | 0.779 | 24.5 | 15.68 | 9.04 | 0.576 |
| W-CITY | buildings | 1.11 | 2.290 | 2.063 | 11.3 | 7.23 | 9.04 | 1.250 |
| W-CITY | rubble | 1.74 | 2.290 | 1.316 | 14.8 | 9.47 | 9.04 | 0.954 |
| W-CITY | foliage | 1.72 | 2.290 | 1.332 | 20.3 | 12.99 | 9.04 | 0.696 |
| W-TG-L | terrain_grass | 2.94 | 4.769 | 1.622 | 24.5 | 15.68 | 17.41 | 1.110 |
| W-TG-L | buildings | 1.11 | 4.769 | 4.297 | 11.3 | 7.23 | 17.41 | 2.407 |
| W-TG-L | rubble | 1.74 | 4.769 | 2.741 | 14.8 | 9.47 | 17.41 | 1.838 |
| W-TG-L | foliage | 1.72 | 4.769 | 2.773 | 20.3 | 12.99 | 17.41 | 1.340 |

| fixture | criterion | verdict | value | rule |
|---|---|---|---|---|
| W-TG | table_a_1_5x | pass | measured_t_b_per_surf 3.657, ratio 1.244, scene terrain_grass, table_a_b_per_surf 2.940 | B-REP-1: T bytes per surface voxel within 1.5x of report 01 Table A (B8P palette, rank-compacted indices) |
| W-TG | me3_bytes_per_surface_voxel | fail | 4.187 | ACCEPTANCE ME-3: <= 3.0 B per surface voxel (resident accounting R) |
| W-TG | me3_bytes_per_column | fail | 20.892 | ACCEPTANCE ME-3: <= 16 B per 2.5 cm column (resident accounting R) |
| W-RUB-M1 | table_a_1_5x | pass | measured_t_b_per_surf 3.512, ratio 1.195, scene terrain_grass, table_a_b_per_surf 2.940 | B-REP-1: T bytes per surface voxel within 1.5x of report 01 Table A (B8P palette, rank-compacted indices) |
| W-RUB-M1 | me3_bytes_per_surface_voxel | fail | 4.016 | ACCEPTANCE ME-3: <= 3.0 B per surface voxel (resident accounting R) |
| W-RUB-M1 | me3_bytes_per_column | fail | 21.216 | ACCEPTANCE ME-3: <= 16 B per 2.5 cm column (resident accounting R) |
| W-CITY | table_a_1_5x | fail | measured_t_b_per_surf 2.290, ratio 2.063, scene buildings, table_a_b_per_surf 1.110 | B-REP-1: T bytes per surface voxel within 1.5x of report 01 Table A (B8P palette, rank-compacted indices) |
| W-CITY | me3_bytes_per_surface_voxel | pass | 2.593 | ACCEPTANCE ME-3: <= 3.0 B per surface voxel (resident accounting R) |
| W-CITY | me3_bytes_per_column | pass | 10.231 | ACCEPTANCE ME-3: <= 16 B per 2.5 cm column (resident accounting R) |
| W-TG-L | table_a_1_5x | fail | measured_t_b_per_surf 4.769, ratio 1.622, scene terrain_grass, table_a_b_per_surf 2.940 | B-REP-1: T bytes per surface voxel within 1.5x of report 01 Table A (B8P palette, rank-compacted indices) |
| W-TG-L | me3_bytes_per_surface_voxel | fail | 5.495 | ACCEPTANCE ME-3: <= 3.0 B per surface voxel (resident accounting R) |
| W-TG-L | me3_bytes_per_column | fail | 20.053 | ACCEPTANCE ME-3: <= 16 B per 2.5 cm column (resident accounting R) |

### Table 2: distinct non-empty materials per brick

| fixture | histogram | 1 | 2 | 3-4 | 5-8 | 9-16 | 17-255 | 256+ |
|---|---|---|---|---|---|---|---|---|
| W-TG | payload (mixed) bricks | 72,479 | 1,949,811 | 570,996 | 201,297 | 1 | 0 | 0 |
| W-TG | all non-empty bricks | 3,548,371 | 1,949,811 | 570,996 | 201,297 | 1 | 0 | 0 |
| W-RUB-M1 | payload (mixed) bricks | 75,856 | 1,953,829 | 585,887 | 209,268 | 537 | 0 | 0 |
| W-RUB-M1 | all non-empty bricks | 3,551,748 | 1,953,829 | 585,887 | 209,268 | 537 | 0 | 0 |
| W-CITY | payload (mixed) bricks | 328,725 | 5,494,027 | 2,698,778 | 196,687 | 0 | 0 | 0 |
| W-CITY | all non-empty bricks | 7,847,339 | 5,494,027 | 2,698,778 | 196,687 | 0 | 0 | 0 |
| W-TG-L | payload (mixed) bricks | 889,452 | 31,329,896 | 7,829,221 | 3,184,034 | 1 | 0 | 0 |
| W-TG-L | all non-empty bricks | 58,877,026 | 31,329,896 | 7,829,221 | 3,184,034 | 1 | 0 | 0 |

### Table 3: LOD 0 window (render ring 0 per tier preset) and the simulation window (context)

| fixture | tier preset | R (chunks) | eye | ring chunks in extent / ring chunks | ring inside extent | node chunks | R bytes (MiB) | R B / column | ÷ 9.47 (05, N1 on) | ÷ 16.9 (05, N1 off) | report 05 VRAM LOD 0 (MB) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| W-TG | LOW | 24 | grazing_1.7m | 13,328 / 117,649 | false | 6,515 | 157,936,656 (150.62) | 23.14 | 2.444 | 1.369 | 56.0 |
| W-TG | LOW | 24 | down45_3m | 18,432 / 117,649 | false | 8,565 | 205,551,920 (196.03) | 21.78 | 2.300 | 1.289 | 56.0 |
| W-TG | LOW | 24 | aerial_25m | 7,688 / 117,649 | false | 3,873 | 92,600,704 (88.31) | 23.53 | 2.484 | 1.392 | 56.0 |
| W-TG | LOW | 24 | rubble_1.7m | 15,288 / 117,649 | false | 7,292 | 175,301,616 (167.18) | 22.40 | 2.365 | 1.325 | 56.0 |
| W-TG | MID | 45 | grazing_1.7m | 28,160 / 753,571 | false | 13,099 | 307,689,136 (293.44) | 21.34 | 2.254 | 1.263 | 225.0 |
| W-TG | MID | 45 | down45_3m | 32,768 / 753,571 | false | 14,897 | 350,506,272 (334.27) | 20.89 | 2.206 | 1.236 | 225.0 |
| W-TG | MID | 45 | aerial_25m | 21,632 / 753,571 | false | 10,104 | 239,198,720 (228.12) | 21.60 | 2.281 | 1.278 | 225.0 |
| W-TG | MID | 45 | rubble_1.7m | 30,720 / 753,571 | false | 14,097 | 331,543,648 (316.18) | 21.08 | 2.226 | 1.247 | 225.0 |
| W-TG | HIGH | 88 | grazing_1.7m | 32,768 / 5,545,233 | false | 14,897 | 350,506,272 (334.27) | 20.89 | 2.206 | 1.236 | 901.0 |
| W-TG | HIGH | 88 | down45_3m | 32,768 / 5,545,233 | false | 14,897 | 350,506,272 (334.27) | 20.89 | 2.206 | 1.236 | 901.0 |
| W-TG | HIGH | 88 | aerial_25m | 32,768 / 5,545,233 | false | 14,897 | 350,506,272 (334.27) | 20.89 | 2.206 | 1.236 | 901.0 |
| W-TG | HIGH | 88 | rubble_1.7m | 32,768 / 5,545,233 | false | 14,897 | 350,506,272 (334.27) | 20.89 | 2.206 | 1.236 | 901.0 |
| W-RUB-M1 | LOW | 24 | site_grazing_20m | 16,856 / 117,649 | false | 7,593 | 188,405,792 (179.68) | 21.83 | 2.305 | 1.292 | 56.0 |
| W-RUB-M1 | LOW | 24 | site_aerial_25m | 19,208 / 117,649 | false | 8,506 | 213,572,560 (203.68) | 21.72 | 2.293 | 1.285 | 56.0 |
| W-RUB-M1 | LOW | 24 | near_site_look_away | 12,040 / 117,649 | false | 4,956 | 123,954,176 (118.21) | 20.11 | 2.123 | 1.190 | 56.0 |
| W-RUB-M1 | LOW | 24 | far_from_site | 8,704 / 117,649 | false | 3,768 | 88,348,016 (84.26) | 19.82 | 2.093 | 1.173 | 56.0 |
| W-RUB-M1 | MID | 45 | site_grazing_20m | 32,768 / 753,571 | false | 14,944 | 355,949,456 (339.46) | 21.22 | 2.240 | 1.255 | 225.0 |
| W-RUB-M1 | MID | 45 | site_aerial_25m | 32,768 / 753,571 | false | 14,944 | 355,949,456 (339.46) | 21.22 | 2.240 | 1.255 | 225.0 |
| W-RUB-M1 | MID | 45 | near_site_look_away | 28,672 / 753,571 | false | 12,701 | 308,418,752 (294.13) | 21.01 | 2.219 | 1.243 | 225.0 |
| W-RUB-M1 | MID | 45 | far_from_site | 23,320 / 753,571 | false | 10,279 | 253,037,920 (241.32) | 21.19 | 2.238 | 1.254 | 225.0 |
| W-RUB-M1 | HIGH | 88 | site_grazing_20m | 32,768 / 5,545,233 | false | 14,944 | 355,949,456 (339.46) | 21.22 | 2.240 | 1.255 | 901.0 |
| W-RUB-M1 | HIGH | 88 | site_aerial_25m | 32,768 / 5,545,233 | false | 14,944 | 355,949,456 (339.46) | 21.22 | 2.240 | 1.255 | 901.0 |
| W-RUB-M1 | HIGH | 88 | near_site_look_away | 32,768 / 5,545,233 | false | 14,944 | 355,949,456 (339.46) | 21.22 | 2.240 | 1.255 | 901.0 |
| W-RUB-M1 | HIGH | 88 | far_from_site | 32,768 / 5,545,233 | false | 14,944 | 355,949,456 (339.46) | 21.22 | 2.240 | 1.255 | 901.0 |
| W-CITY | LOW | 24 | street_1.7m | 38,416 / 117,649 | false | 5,462 | 99,251,712 (94.65) | 10.09 | 1.066 | 0.597 | 56.0 |
| W-CITY | LOW | 24 | aerial_23m | 32,400 / 117,649 | false | 4,522 | 82,702,608 (78.87) | 9.97 | 1.053 | 0.590 | 56.0 |
| W-CITY | LOW | 24 | long_street_1.7m | 19,600 / 117,649 | false | 2,564 | 50,562,496 (48.22) | 10.08 | 1.064 | 0.596 | 56.0 |
| W-CITY | LOW | 24 | window_1.7m | 38,416 / 117,649 | false | 6,231 | 102,525,376 (97.78) | 10.43 | 1.101 | 0.617 | 56.0 |
| W-CITY | MID | 45 | street_1.7m | 132,496 / 753,571 | false | 19,403 | 345,809,008 (329.79) | 10.20 | 1.077 | 0.603 | 225.0 |
| W-CITY | MID | 45 | aerial_23m | 69,696 / 753,571 | false | 9,922 | 179,952,688 (171.62) | 10.09 | 1.065 | 0.597 | 225.0 |
| W-CITY | MID | 45 | long_street_1.7m | 66,976 / 753,571 | false | 9,286 | 174,554,176 (166.47) | 10.18 | 1.075 | 0.602 | 225.0 |
| W-CITY | MID | 45 | window_1.7m | 132,496 / 753,571 | false | 20,884 | 351,632,128 (335.34) | 10.37 | 1.095 | 0.613 | 225.0 |
| W-CITY | HIGH | 88 | street_1.7m | 369,664 / 5,545,233 | false | 57,065 | 970,733,312 (925.76) | 10.26 | 1.083 | 0.607 | 901.0 |
| W-CITY | HIGH | 88 | aerial_23m | 190,096 / 5,545,233 | false | 28,630 | 498,053,888 (474.98) | 10.23 | 1.081 | 0.606 | 901.0 |
| W-CITY | HIGH | 88 | long_street_1.7m | 227,840 / 5,545,233 | false | 34,416 | 593,893,360 (566.38) | 10.18 | 1.075 | 0.602 | 901.0 |
| W-CITY | HIGH | 88 | window_1.7m | 384,384 / 5,545,233 | false | 60,000 | 1,011,886,000 (965.01) | 10.28 | 1.086 | 0.608 | 901.0 |
| W-TG-L | LOW | 24 | grazing_1.7m | 26,656 / 117,649 | false | 6,515 | 158,043,280 (150.72) | 23.16 | 2.446 | 1.370 | 56.0 |
| W-TG-L | LOW | 24 | down45_3m | 36,864 / 117,649 | false | 8,565 | 205,699,376 (196.17) | 21.80 | 2.302 | 1.290 | 56.0 |
| W-TG-L | LOW | 24 | aerial_25m | 15,376 / 117,649 | false | 3,873 | 92,662,208 (88.37) | 23.54 | 2.486 | 1.393 | 56.0 |
| W-TG-L | LOW | 24 | rubble_1.7m | 30,576 / 117,649 | false | 7,292 | 175,423,920 (167.30) | 22.41 | 2.367 | 1.326 | 56.0 |
| W-TG-L | MID | 45 | grazing_1.7m | 68,640 / 753,571 | false | 16,009 | 373,484,112 (356.18) | 21.25 | 2.244 | 1.258 | 225.0 |
| W-TG-L | MID | 45 | down45_3m | 76,176 / 753,571 | false | 17,184 | 402,573,936 (383.92) | 20.64 | 2.180 | 1.222 | 225.0 |
| W-TG-L | MID | 45 | aerial_25m | 43,264 / 753,571 | false | 10,104 | 239,371,776 (228.28) | 21.61 | 2.282 | 1.279 | 225.0 |
| W-TG-L | MID | 45 | rubble_1.7m | 68,160 / 753,571 | false | 15,710 | 367,272,640 (350.26) | 21.05 | 2.223 | 1.245 | 225.0 |
| W-TG-L | HIGH | 88 | grazing_1.7m | 189,728 / 5,545,233 | false | 43,029 | 990,897,456 (944.99) | 20.40 | 2.154 | 1.207 | 901.0 |
| W-TG-L | HIGH | 88 | down45_3m | 200,704 / 5,545,233 | false | 45,613 | 1,050,697,712 (1002.02) | 20.45 | 2.159 | 1.210 | 901.0 |
| W-TG-L | HIGH | 88 | aerial_25m | 144,400 / 5,545,233 | false | 32,521 | 754,217,040 (719.28) | 20.40 | 2.154 | 1.207 | 901.0 |
| W-TG-L | HIGH | 88 | rubble_1.7m | 187,872 / 5,545,233 | false | 42,819 | 985,026,768 (939.39) | 20.48 | 2.163 | 1.212 | 901.0 |

| fixture | focus | focus x, z | chunks | node chunks | R bytes (MiB) |
|---|---|---|---|---|---|
| W-TG | extent_centre | 2047, 2047 | 29,768 | 13,523 | 319,668,272 (304.86) |
| W-TG | grazing_1.7m | 2048, 600 | 19,520 | 9,274 | 221,329,792 (211.08) |
| W-TG | down45_3m | 1500, 1500 | 23,328 | 10,894 | 257,092,624 (245.18) |
| W-TG | aerial_25m | 400, 400 | 10,952 | 5,354 | 131,590,144 (125.49) |
| W-TG | rubble_1.7m | 1624, 900 | 20,160 | 9,332 | 224,328,384 (213.94) |
| W-RUB-M1 | extent_centre | 2047, 2047 | 29,768 | 13,570 | 325,111,456 (310.05) |
| W-RUB-M1 | site_grazing_20m | 2900, 2100 | 23,912 | 10,881 | 265,230,032 (252.94) |
| W-RUB-M1 | site_aerial_25m | 2200, 2200 | 28,800 | 12,913 | 312,154,336 (297.69) |
| W-RUB-M1 | near_site_look_away | 2900, 3400 | 16,072 | 6,807 | 171,126,384 (163.20) |
| W-RUB-M1 | far_from_site | 600, 3600 | 12,160 | 5,216 | 126,117,872 (120.28) |
| W-CITY | extent_centre | 5119, 5119 | 59,536 | 9,242 | 157,403,024 (150.11) |
| W-CITY | street_1.7m | 4040, 4040 | 59,536 | 9,278 | 157,904,512 (150.59) |
| W-CITY | aerial_23m | 1280, 1280 | 41,616 | 6,502 | 108,565,904 (103.54) |
| W-CITY | long_street_1.7m | 32, 5120 | 30,256 | 4,766 | 81,097,232 (77.34) |
| W-CITY | window_1.7m | 4320, 4176 | 59,536 | 8,984 | 157,149,088 (149.87) |
| W-TG-L | extent_centre | 8191, 8191 | 59,536 | 13,339 | 302,117,232 (288.12) |
| W-TG-L | grazing_1.7m | 2048, 600 | 39,040 | 9,274 | 221,485,952 (211.23) |
| W-TG-L | down45_3m | 1500, 1500 | 46,656 | 10,894 | 257,279,248 (245.36) |
| W-TG-L | aerial_25m | 400, 400 | 21,904 | 5,354 | 131,677,760 (125.58) |
| W-TG-L | rubble_1.7m | 1624, 900 | 40,320 | 9,332 | 224,489,664 (214.09) |

## Results: B-FMT-1

### Table 4: each aid against off (960 × 544, four views pooled)

| fixture | config | pool bytes Δ vs off | primary steps mean (Δ) | primary eff (util) | primary B / ray | primary loads / ray | sun eff | sun B / cast ray | hit mismatches vs off |
|---|---|---|---|---|---|---|---|---|---|
| W-TG | off | 0 | 28.749 (+0.000) | 43.60 (0.659) | 40.661 | 48.18 | 19.78 | 34.945 | 0 |
| W-TG | cell_mask_in_blocks | 12,426,960 | 28.592 (-0.157) | 44.09 (0.649) | 41.851 | 50.79 | 20.57 | 36.037 | 0 |
| W-TG | cell_mask_replacing_blocks | 12,426,960 | 28.036 (-0.713) | 41.60 (0.674) | 34.254 | 47.39 | 18.97 | 31.222 | 0 |
| W-TG | exposed_only_compaction | -10,406,320 | 28.749 (+0.000) | 43.60 (0.659) | 40.606 | 48.18 | 19.78 | 34.949 | 0 |
| W-TG | brick_summary_n5 | 2,788,752 | 28.749 (+0.000) | 43.60 (0.659) | 39.997 | 48.18 | 19.78 | 34.339 | 0 |
| W-TG | occ_aligned_8 | 2,788,752 | 28.749 (+0.000) | 43.60 (0.659) | 39.997 | 48.18 | 19.78 | 34.339 | 0 |
| W-TG | node_masks_interleaved | 0 | 28.749 (+0.000) | 43.60 (0.659) | 41.604 | 48.18 | 19.78 | 35.332 | 0 |
| W-RUB-M1 | off | 0 | 32.246 (+0.000) | 47.67 (0.676) | 33.678 | 48.63 | 19.43 | 31.524 | 0 |
| W-RUB-M1 | cell_mask_in_blocks | 12,715,856 | 31.586 (-0.660) | 47.95 (0.659) | 34.962 | 51.39 | 20.30 | 32.710 | 0 |
| W-RUB-M1 | cell_mask_replacing_blocks | 12,715,856 | 30.025 (-2.221) | 43.11 (0.697) | 29.062 | 47.78 | 17.49 | 28.500 | 0 |
| W-RUB-M1 | exposed_only_compaction | -10,696,976 | 32.246 (+0.000) | 47.67 (0.676) | 34.040 | 48.63 | 19.43 | 31.637 | 0 |
| W-RUB-M1 | brick_summary_n5 | 2,886,640 | 32.246 (+0.000) | 47.67 (0.676) | 33.481 | 48.63 | 19.43 | 31.111 | 0 |
| W-RUB-M1 | occ_aligned_8 | 2,886,640 | 32.246 (+0.000) | 47.67 (0.676) | 33.481 | 48.63 | 19.43 | 31.111 | 0 |
| W-RUB-M1 | node_masks_interleaved | 0 | 32.246 (+0.000) | 47.67 (0.676) | 34.658 | 48.63 | 19.43 | 31.778 | 0 |
| W-CITY | off | 0 | 13.948 (+0.000) | 19.82 (0.704) | 29.170 | 26.17 | 6.65 | 17.472 | 0 |
| W-CITY | cell_mask_in_blocks | 48,196,384 | 13.478 (-0.470) | 19.10 (0.706) | 29.575 | 26.78 | 6.64 | 17.673 | 0 |
| W-CITY | cell_mask_replacing_blocks | 48,196,384 | 13.104 (-0.844) | 18.17 (0.721) | 25.520 | 25.91 | 6.12 | 15.706 | 0 |
| W-CITY | exposed_only_compaction | -24,104,064 | 13.948 (+0.000) | 19.82 (0.704) | 29.217 | 26.17 | 6.65 | 17.513 | 0 |
| W-CITY | brick_summary_n5 | 1,721,248 | 13.948 (+0.000) | 19.82 (0.704) | 28.776 | 26.17 | 6.65 | 17.136 | 0 |
| W-CITY | occ_aligned_8 | 1,721,248 | 13.948 (+0.000) | 19.82 (0.704) | 28.776 | 26.17 | 6.65 | 17.136 | 0 |
| W-CITY | node_masks_interleaved | 0 | 13.948 (+0.000) | 19.82 (0.704) | 30.560 | 26.17 | 6.65 | 17.977 | 0 |
| W-TG-L | off | 0 | 30.941 (+0.000) | 48.80 (0.634) | 71.018 | 50.99 | 19.57 | 46.385 | 0 |
| W-TG-L | cell_mask_in_blocks | 175,632,032 | 30.714 (-0.226) | 48.85 (0.629) | 73.334 | 53.73 | 20.35 | 47.944 | 0 |
| W-TG-L | cell_mask_replacing_blocks | 175,632,032 | 30.191 (-0.749) | 46.45 (0.650) | 57.621 | 50.11 | 18.83 | 42.265 | 0 |
| W-TG-L | exposed_only_compaction | -167,504,368 | 30.941 (+0.000) | 48.80 (0.634) | 70.898 | 50.99 | 19.57 | 46.325 | 0 |
| W-TG-L | brick_summary_n5 | 38,885,120 | 30.941 (+0.000) | 48.80 (0.634) | 69.594 | 50.99 | 19.57 | 45.411 | 0 |
| W-TG-L | occ_aligned_8 | 38,885,120 | 30.941 (+0.000) | 48.80 (0.634) | 69.594 | 50.99 | 19.57 | 45.411 | 0 |
| W-TG-L | node_masks_interleaved | 0 | 30.941 (+0.000) | 48.80 (0.634) | 72.641 | 50.99 | 19.57 | 46.776 | 0 |

### Table 5: differences against off

| fixture | config | pool bytes Δ (%) | primary B / ray Δ | primary eff Δ (%) | primary mean steps Δ | sun B / cast ray Δ | sun eff Δ (%) |
|---|---|---|---|---|---|---|---|
| W-TG | cell_mask_in_blocks | +12,426,960 (+3.55) | +1.191 | +0.488 (+1.12) | -0.157 | +1.092 | +0.787 (+3.98) |
| W-TG | cell_mask_replacing_blocks | +12,426,960 (+3.55) | -6.406 | -1.995 (-4.58) | -0.713 | -3.723 | -0.815 (-4.12) |
| W-TG | exposed_only_compaction | -10,406,320 (-2.97) | -0.055 | +0.000 (+0.00) | +0.000 | +0.004 | +0.000 (+0.00) |
| W-TG | brick_summary_n5 | +2,788,752 (+0.80) | -0.664 | +0.000 (+0.00) | +0.000 | -0.606 | +0.000 (+0.00) |
| W-TG | occ_aligned_8 | +2,788,752 (+0.80) | -0.664 | +0.000 (+0.00) | +0.000 | -0.606 | +0.000 (+0.00) |
| W-TG | node_masks_interleaved | +0 (+0.00) | +0.943 | +0.000 (+0.00) | +0.000 | +0.387 | +0.000 (+0.00) |
| W-RUB-M1 | cell_mask_in_blocks | +12,715,856 (+3.57) | +1.284 | +0.281 (+0.59) | -0.660 | +1.186 | +0.867 (+4.46) |
| W-RUB-M1 | cell_mask_replacing_blocks | +12,715,856 (+3.57) | -4.616 | -4.560 (-9.57) | -2.221 | -3.024 | -1.947 (-10.02) |
| W-RUB-M1 | exposed_only_compaction | -10,696,976 (-3.01) | +0.363 | +0.000 (+0.00) | +0.000 | +0.113 | +0.000 (+0.00) |
| W-RUB-M1 | brick_summary_n5 | +2,886,640 (+0.81) | -0.196 | +0.000 (+0.00) | +0.000 | -0.412 | +0.000 (+0.00) |
| W-RUB-M1 | occ_aligned_8 | +2,886,640 (+0.81) | -0.196 | +0.000 (+0.00) | +0.000 | -0.412 | +0.000 (+0.00) |
| W-RUB-M1 | node_masks_interleaved | +0 (+0.00) | +0.981 | +0.000 (+0.00) | +0.000 | +0.255 | +0.000 (+0.00) |
| W-CITY | cell_mask_in_blocks | +48,196,384 (+4.49) | +0.405 | -0.719 (-3.63) | -0.470 | +0.201 | -0.011 (-0.17) |
| W-CITY | cell_mask_replacing_blocks | +48,196,384 (+4.49) | -3.650 | -1.649 (-8.32) | -0.844 | -1.765 | -0.537 (-8.07) |
| W-CITY | exposed_only_compaction | -24,104,064 (-2.25) | +0.047 | +0.000 (+0.00) | +0.000 | +0.041 | +0.000 (+0.00) |
| W-CITY | brick_summary_n5 | +1,721,248 (+0.16) | -0.394 | +0.000 (+0.00) | +0.000 | -0.336 | +0.000 (+0.00) |
| W-CITY | occ_aligned_8 | +1,721,248 (+0.16) | -0.394 | +0.000 (+0.00) | +0.000 | -0.336 | +0.000 (+0.00) |
| W-CITY | node_masks_interleaved | +0 (+0.00) | +1.390 | +0.000 (+0.00) | +0.000 | +0.505 | +0.000 (+0.00) |
| W-TG-L | cell_mask_in_blocks | +175,632,032 (+3.26) | +2.315 | +0.055 (+0.11) | -0.226 | +1.560 | +0.779 (+3.98) |
| W-TG-L | cell_mask_replacing_blocks | +175,632,032 (+3.26) | -13.397 | -2.345 (-4.81) | -0.749 | -4.120 | -0.737 (-3.77) |
| W-TG-L | exposed_only_compaction | -167,504,368 (-3.11) | -0.120 | +0.000 (+0.00) | +0.000 | -0.059 | +0.000 (+0.00) |
| W-TG-L | brick_summary_n5 | +38,885,120 (+0.72) | -1.424 | +0.000 (+0.00) | +0.000 | -0.974 | +0.000 (+0.00) |
| W-TG-L | occ_aligned_8 | +38,885,120 (+0.72) | -1.424 | +0.000 (+0.00) | +0.000 | -0.974 | +0.000 (+0.00) |
| W-TG-L | node_masks_interleaved | +0 (+0.00) | +1.623 | +0.000 (+0.00) | +0.000 | +0.391 | +0.000 (+0.00) |

### Table 6: storage and checks

| fixture | primary rays | sun rays cast | base walk == mode B (rays checked; mismatches) | modelled base layout == blobs (mismatching nodes) | payload bricks | payload bytes | cell mask raw B | brick summary raw B | exposed-only bricks chosen | exposed-only raw Δ B | verdict |
|---|---|---|---|---|---|---|---|---|---|---|---|
| W-TG | 2,088,960 | 1,588,185 | 3,677,145; 0 | 0 | 2,794,584 | 278,900,300 | 22,356,672 | 11,178,336 | 133,224 | -10,443,916 | pass |
| W-RUB-M1 | 2,088,960 | 1,425,531 | 3,514,491; 0 | 0 | 2,825,377 | 283,928,720 | 22,603,016 | 11,301,508 | 137,216 | -10,739,012 | pass |
| W-CITY | 2,088,960 | 1,744,914 | 3,833,874; 0 | 0 | 8,718,217 | 872,496,784 | 69,745,736 | 34,872,868 | 196,687 | -23,257,716 | pass |
| W-TG-L | 2,088,960 | 1,611,108 | 3,700,068; 0 | 0 | 43,232,604 | 4,230,565,976 | 345,860,832 | 172,930,416 | 2,102,738 | -167,819,980 | pass |

| fixture | pool bytes: base | pool bytes: cell_mask | pool bytes: brick_summary | pool bytes: exposed_only |
|---|---|---|---|---|
| W-TG | 350,506,272 | 362,933,232 | 353,295,024 | 340,099,952 |
| W-RUB-M1 | 355,949,456 | 368,665,312 | 358,836,096 | 345,252,480 |
| W-CITY | 1,072,776,192 | 1,120,972,576 | 1,074,497,440 | 1,048,672,128 |
| W-TG-L | 5,382,913,040 | 5,558,545,072 | 5,421,798,160 | 5,215,408,672 |

## Results: B-ID-1

### Table 7: id and generation memory; history rejection under a static camera

| fixture | ids | id bytes | of which node side arrays | ids in Uniform chunks (interior) | id high-water mark | generation bytes | id + generation B / surface voxel | unexposed bricks holding ids | exposed-only saving (B) |
|---|---|---|---|---|---|---|---|---|---|
| W-TG | 6,270,476 | 25,081,904 | 25,081,904 | 0 (0) | 6,270,476 | 12,540,952 | 0.4495 | 5,129,903 | 30,779,418 |
| W-RUB-M1 | 6,301,269 | 25,205,076 | 25,205,076 | 0 (0) | 6,301,269 | 12,602,538 | 0.4265 | 5,130,142 | 30,780,852 |
| W-CITY | 16,236,831 | 64,947,324 | 64,947,324 | 0 (0) | 16,236,831 | 32,473,662 | 0.2355 | 10,756,494 | 64,538,964 |
| W-TG-L | 101,220,178 | 404,880,712 | 404,880,712 | 0 (0) | 101,220,178 | 202,440,356 | 0.6200 | 85,617,223 | 513,703,338 |

| fixture | blasts (skipped) | pixels compared | changed bricks | rejected pixels | allowed-area pixels | rejected outside allowed area | unstable ids of unchanged bricks | whole-chunk scheme rejected (context) | verdict |
|---|---|---|---|---|---|---|---|---|---|
| W-TG | 16 (0) | 8,355,840 | 6,427 | 255,101 | 379,917 | 0 | 0 | 657,633 | pass |
| W-RUB-M1 | 15 (1) | 7,833,600 | 6,675 | 456,318 | 587,513 | 0 | 0 | 943,937 | pass |
| W-CITY | 15 (1) | 7,833,600 | 2,910 | 359,248 | 445,595 | 0 | 0 | 588,832 | pass |
| W-TG-L | 16 (0) | 8,355,840 | 6,474 | 248,454 | 369,621 | 0 | 0 | 636,842 | pass |

## Verdicts per criterion

| Criterion (source) | Fixture | Verdict | Evidence |
|---|---|---|---|
| B-REP-1: within 1.5× of report 01 Table A (ADR 0005 Follow-ups; ME-3 gate) | W-TG | pass | T 3.657 B per surface voxel vs terrain_grass 2.94 B: 1.244× (Table 1) |
| B-REP-1: within 1.5× of report 01 Table A (ADR 0005 Follow-ups; ME-3 gate) | W-RUB-M1 | pass | T 3.512 B per surface voxel vs terrain_grass 2.94 B: 1.195× (Table 1) |
| B-REP-1: within 1.5× of report 01 Table A (ADR 0005 Follow-ups; ME-3 gate) | W-CITY | fail | T 2.290 B per surface voxel vs buildings 1.11 B: 2.063× (Table 1) |
| B-REP-1: within 1.5× of report 01 Table A (ADR 0005 Follow-ups; ME-3 gate) | W-TG-L | fail | T 4.769 B per surface voxel vs terrain_grass 2.94 B: 1.622× (Table 1) |
| ME-3: ≤ 3.0 B per surface voxel; ≤ 16 B per 2.5 cm column (resident, R) | W-TG | fail; fail | 4.187 B; 20.89 B (Table 1) |
| ME-3: ≤ 3.0 B per surface voxel; ≤ 16 B per 2.5 cm column (resident, R) | W-RUB-M1 | fail; fail | 4.016 B; 21.22 B (Table 1) |
| ME-3: ≤ 3.0 B per surface voxel; ≤ 16 B per 2.5 cm column (resident, R) | W-CITY | pass; pass | 2.593 B; 10.23 B (Table 1) |
| ME-3: ≤ 3.0 B per surface voxel; ≤ 16 B per 2.5 cm column (resident, R) | W-TG-L | fail; fail | 5.495 B; 20.05 B (Table 1) |
| B-REP-1: raw-mode brick count (ADR 0020 Consequences) | all | recorded | W-TG 0, W-RUB-M1 0, W-CITY 0, W-TG-L 0 (Table 1) |
| B-REP-1: distinct materials per brick | all | recorded | Table 2 |
| B-REP-1: bytes at the LOD 0 window | all | recorded | Table 3 (bytes per column of ring 0 per tier) |
| B-FMT-1 (M1 form): bytes, steps per ray and bytes per ray per aid; checks: base walk == mode B, cell walks return B's hits, modelled layout == blobs | all | pass (checks); keep/drop **not decided** (needs B-ISA, M3) | Tables 4–6 |
| B-ID-1 (M1 form): id and generation memory; ids of Uniform-chunk interior bricks | all | recorded | W-TG 6,270,476 ids, 0 in Uniform chunks, W-RUB-M1 6,301,269 ids, 0 in Uniform chunks, W-CITY 16,236,831 ids, 0 in Uniform chunks, W-TG-L 101,220,178 ids, 0 in Uniform chunks (Table 7) |
| B-ID-1 (c-gpu F2, CPU half): history-rejected pixels within the changed bricks' area plus one brick (static camera) | all | pass, but **not discriminating**: with carve-only edits the count is 0 by construction ("Check strength"); the area rule needs insert traces (M4/M5) | W-TG 0, W-RUB-M1 0, W-CITY 0, W-TG-L 0 rejected pixels outside the allowed area (Table 7) |
| B-ID-1 (CPU half): ids of unchanged bricks stay stable across edits (the discriminating check under carve-only edits) | all | pass | W-TG 0, W-RUB-M1 0, W-CITY 0, W-TG-L 0 unstable ids of unchanged bricks (Table 7) |
| B-REP-LIT (SYNTHESIS §6 M1 (3)) | - | **not measured** | W-LIT does not exist |

## Not measured

- **B-REP-LIT** (W-LIT does not exist); M1 gate (3) stays open on it.
- **GPU VRAM**: the LOD 0 window bytes are the resident CPU store's accounting R, not a GPU pool (no
  GPU in M1; pool slack, upload staging and the coarser LOD levels are not included).
- **N1 (hidden-brick deferral)** and **brick dedup**: not implemented in M1, so their effect on
  these fixtures is not measured.
- **Bytes of bricks without a surface voxel**: counted as bricks (Table 7's "unexposed bricks"), not
  as bytes; how much of the ME-3 gap they explain is not measured.
- **B-FMT-1's instructions per step** (B-ISA, M3), so no aid's keep-or-drop rule can be evaluated;
  the coverage byte and the brick summary are far-LOD aids whose benefit is not measurable at LOD 0.
- **B-ID-1's GPU half** (M3): reprojection under camera motion, VSRC tile resets, upload bytes and
  allocator operations per frame; sustained edit traces (M4/M5); generation wrap-around.
- **B-ID-1's allowed-area rule under inserts:** only carves run here, under which the rule cannot
  fail ("Check strength"); inserts (bake-back, granular write-back, construction) need M4/M5.
- **SYNTHESIS §3.2's "vs 02's format" column of B-REP-1:** 02's sector/brick record was not built;
  ADR 0005 rejected it as the base record (≈ 230 B per brick [EST r02]), so it is not compared.
- Other seeds, and W-RUB's DS4 debris (M4).

## What this decides and what it does not

- **Decides (B-REP-1, by its pre-registered rule):** Table A's 1.5× criterion on bytes per surface
  voxel fails on W-CITY (2.063× Table A's buildings scene) and W-TG-L (1.622× its terrain scene), so
  ADR 0005's follow-up applies: **the VRAM budgets are to be re-derived** (by a new ADR; this record
  changes no ADR and no budget). The counters show where the gap comes from:
  - Per column, accounting T is within 1.5× of Table A on every fixture (1.110–1.250× the same
    scenes' bytes per column; even the resident accounting R is 1.279–1.415×). The per-surface-voxel
    ratio is higher because the fixtures have fewer surface voxels per column (W-TG 4.99, W-RUB-M1
    5.28, W-CITY 3.95, W-TG-L 3.65) than Table A's scenes (terrain 5.33, buildings 6.51; report 01
    §4.2) and are deeper (12.8 m for W-TG and W-RUB-M1, 25.6 m for W-CITY and W-TG-L, against Table
    A's 6.4 m), so the bytes of interior bricks are shared by fewer surface voxels.
  - The interior is not free: 71.5% of W-TG's payload bricks are full bricks with several materials
    (W-TG-L 75.3%, W-CITY 82.5%; the provisional strata and pebbles of `vx-fixtures`), and 81.8% of
    W-TG's non-empty bricks hold no surface voxel (W-TG-L 84.6%, W-CITY 66.2%). Report 05 §1 item 5
    measured that N1 (lossless hidden-brick deferral) removes 53% of mixed bricks and 44% of chunk
    bytes on its terrain; M1 has no N1, and how much of the gap it would close here is not measured.
- **ME-3** (resident accounting R, ≤ 3.0 B per surface voxel and ≤ 16 B per column): missed on the
  W-TG family (W-TG 4.187 B and 20.89 B, W-RUB-M1 4.016 B and 21.22 B, W-TG-L 5.495 B and 20.05 B)
  and met on W-CITY (2.593 B, 10.23 B). ME-3's gate is the 1.5× rule above, so the re-derivation
  should also restate ME-3's targets, with or without N1.
- **Bytes at the LOD 0 window:** ring 0's resident bytes per column are 19.82–23.54 B on the W-TG
  family and 9.97–10.43 B on W-CITY: 2.09–2.49× (W-CITY 1.05–1.10×) the 9.47 B per column with which
  report 05 §4.6 sized its LOD 0 VRAM (56 / 225 / 901 MB, N1 on), and 1.17–1.39× (W-CITY 0.59–0.62×)
  its 16.9 B without N1. In 05's model LOD 0 VRAM is linear in bytes per column, so with M1's store
  and this terrain content LOD 0 would need that factor times 05's figures (arithmetic on 05's model
  and these counters, not a VRAM measurement); coarser levels, pool slack and GPU-side overheads are
  not measured. These are the inputs for the re-derivation.
- **Raw mode:** 0 raw-mode bricks on every fixture (highest distinct-material bucket per payload
  brick: W-TG 9–16, W-RUB-M1 9–16, W-CITY 5–8, W-TG-L 9–16), so raw mode's 16 bits per voxel do not
  occur in M1 content.
- **B-FMT-1, inputs for ADR 0005 §5 (decided in M3 with B-ISA's instructions per step):**
  - `cell_mask_replacing_blocks` wins on both measured axes on every fixture: mean primary steps
    -2.22–-0.71, primary eff -9.6%–-4.6% (sun -10.0%–-3.8%), bytes per primary ray -13.40–-3.65 B
    (sun -4.12–-1.77 B), for +3.3%–+4.5% pool bytes. Only its instructions per step can reject it.
  - `cell_mask_in_blocks` costs the same bytes (+3.3%–+4.5%) and more bytes per ray (+0.41–+2.32 B)
    with eff -3.6%–+1.1%: on these measured axes it is dominated by `cell_mask_replacing_blocks` on
    every fixture.
  - `exposed_only_compaction`: -3.1%–-2.2% pool bytes with the LOD 0 walk unchanged (bytes per
    primary ray -0.12–+0.36 B). Its gain is storage, which ADR 0005's rule (bytes per ray against
    step savings) does not weigh; its costs (encoder work, edits that change up to 6 neighbour
    payloads, c-gpu F1 item 3) are not measured here.
  - Coverage byte: 0 B and not read at LOD 0, so B-FMT-1 at LOD 0 has nothing to measure (far-LOD
    aid, B-FAR). Brick summary (02 N5): far-LOD aid; at LOD 0 its only effect is the 8-byte `occ`
    alignment it causes, which `occ_aligned_8` measures alone: +0.2%–+0.8% bytes, -1.42–-0.20 B per
    primary ray.
  - `node_masks_interleaved` (c-gpu L3): +0.94–+1.62 B per primary ray at equal bytes, worse on
    every fixture.
- **B-ID-1:** no fixture has a Uniform chunk (the stone strata of `vx-fixtures` are bands 24 voxels
  thick, so every 64-voxel chunk below the dirt layer crosses a band boundary, and the dirt layer
  holds 3% pebble voxels), so the ids of interior bricks of Uniform chunks that ADR 0020's
  Consequences worried about are 0 here; the ids go instead to the inline uniform and payload bricks
  of Node chunks, and an "ids only for exposed bricks" policy would save 30.8 MB on W-TG and 513.7
  MB on W-TG-L (input for M2, per ADR 0020). Per-brick ids keep the ids of unchanged bricks stable
  (0 unstable ids on every fixture), and the whole-chunk scheme rejects 1.64–2.58× as many pixels:
  the CPU half of B-ID-1 supports ADR 0006's per-brick identity. Its allowed-area count (0 outside
  the changed bricks plus one brick) cannot fail under carve-only edits ("Check strength"), so the
  allowed-area rule itself is still untested; it needs insert traces (M4/M5).
- **Does not decide:** GPU VRAM (no GPU in M1), B-REP-LIT, N1 or dedup, the adoption of any aid
  (M3), `BrickId` placement beyond M1 (B-COW-1), or final content: the materials are provisional
  (the `vx-material` schema, ADR 0025, is pending), so B-REP-1 should be re-run when it lands.

## Filing

How the raw results of B-0007, B-0008 and B-0009 were filed (the results are run 1's):

- The driver wrote every record of run 1 into
  `docs/benchmarks/results/0007-0009-m1-stage-c/<fixture>/` and the instruction counts into
  `icount.json`; its log (stderr of the driver, cargo and every harness process, plus the verdict
  lines) is `run1.log` there, and `verdicts.tsv` holds the verdict lines. The driver: started at
  08:16:53 UTC (1-minute load 1.43) and ended at 09:30:52 UTC (load 5.52) after printing every
  fixture's verdict lines, the instruction counts and its verdict summary; it exited with status 1
  because `verdicts.tsv` contains `FAIL` lines (B-REP-1's Table A and ME-3 criteria), which is how
  `stage-c.sh` reports a failed criterion, not a failed process (start and end times and `uptime`
  from the launch wrapper, which logged "driver exit 1"; the wrapper is `run1-launch.sh` and its
  `date -u` and `uptime` output is `run1-start-end.txt`, both copied verbatim into the results
  directory by the auditor, as `run1.log` was by the Run stage).
- The ADR 0004 §9 fields that the harness writes as `null` were filled with
  `tools/m1/stage-c-fill.py <fixture dir> run1.log 0 "<note>"`, one call per fixture: `exit_status`
  0 (the driver runs under `set -euo pipefail`, so a non-zero exit of a fixture's pipeline would
  have stopped it; it went on after every fixture), `stderr_tail` (the process's `m1_stage_c:
  <fixture>:` lines of `run1.log`, which are all of its stderr) and `artifact_exists` true;
  `provenance_note` says so. No other byte of a record was changed. `summary.json` has no such
  fields.
- Run 0's files (commit `139ab9f`, W-TG and W-RUB-M1 only, superseded; see B-0007's "Run history")
  are kept in `run0-139ab9f/` with its log; their `exit_status` is 0 for W-TG (the driver went on to
  W-RUB-M1) and `null` for W-RUB-M1 (the driver had been stopped, so its exit was not observed).
- The auditor's re-run (run 2, commit `50225e6`, W-TG, W-RUB-M1 and W-CITY; B-0007's "Run
  history") is kept in `run2-audit-50225e6/` with its wrapper, log, verdict lines, both
  comparisons (`compare.txt`) and the Valgrind check of mode B (`icount-B-check.txt`). Its §9
  fields were filled the same way with `run2.log`: `exit_status` 0 for each fixture (the driver
  went on after W-TG and W-RUB-M1 and printed its verdict summary after W-CITY). No result is
  taken from run 2; it only confirms run 1's counters.
- Every committed result file is text and under 5 MB (the largest:
  `run0-139ab9f/W-RUB-M1/b_aadf_1_steps.json`, 45,284 bytes); the harness writes per-view and
  per-blast statistics (sums, means, percentiles, histograms), not per-ray data.
- The tables in these records are the output of `tools/m1/stage-c-tables.py` on those files, pasted
  verbatim.

## Raw data

`results/0007-0009-m1-stage-c/<fixture>/`: `b_rep_1.json` (counts, both accountings, Table A
context, histograms, windows, verdicts), `surface_pass.json` (surface voxel counts per definition),
`b_fmt_1.json` (per aid: storage, steps, wave costs, bytes and loads per ray, hit checks),
`b_id_1.json` (memory and history rejection).
