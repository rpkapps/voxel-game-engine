# B-0010: ADR 0027 budget counters on the four M1 fixtures

**Question:** the evidence ADR 0027 needs to re-derive the per-tier world budgets after B-0009
(ADR 0005's 1.5× rule fired; ME-3 failed on R for W-TG, W-RUB-M1 and W-TG-L). The counters are
those of the ADR 0027 brief §3 (the lead's working brief of 2026-12-16; it is not in the
repository, so every definition used is restated under "Method", in `tools/m1/README.md`
section "ADR 0027 budget counters" and in the module documentation of the harness):

- **Hidden-brick deferral** (report 05 N1) under two predicates, N1a (no surface voxel) and N1b
  (full brick with six full face neighbours): the bricks and bytes it removes under two markers
  (A: payload dropped; B: a 64 B deferred mask per Node, deferred bricks leave both arrays), for
  the whole world, B-0009's 12 ring-0 windows per fixture and its simulation windows.
- **Exact payload dedup** (byte equality, never hash-only): every payload, after N1a, after N1b.
- **Exposed-only `BrickId`s** (I1 sentinel, I2 compacted) and the **layout candidates**
  `occ_aligned_8` and the cell mask on every payload, on partial bricks only, and after N1a.
- **Rays** that would read a deferred brick, and **losslessness** by regeneration.
- **The DS5 storm under deferral:** which deferred bricks each of B-0008's 600 blasts forces back
  (touched, exposed, or by a neighbour invariant), their bytes, voxels and chunks, the extra
  upload of the GPU-only option (W1), and the copy-on-write, id and dedup context per blast.

**Evidence class:** (a) counters (ADR 0004 §1): bricks, bytes, voxels, chunks, walks, mismatches.
No timing.

**Verdict:** "budget consistency" **passes on all four fixtures**: every check is 0 (Table 12),
the same builds reproduce B-0009's counts, bytes, ring rows and B-FMT-1 pools and B-0008's DS5
storm to the byte ("Identity"), and the brief's §3.8 bounds hold ("Sanity bounds"). All four
records are complete (`"budget_complete": true`, no reduced parameter). Results, as context for
ADR 0027 (this record decides nothing):

- **Deferral, whole world (Tables 1, 2).** N1a with marker A brings R from 4.187 / 4.016 / 2.593 /
  5.495 B per surface voxel to 2.119 / 2.062 / 1.195 / 2.605 (W-TG / W-RUB-M1 / W-CITY / W-TG-L)
  and from 20.892 / 21.216 / 10.231 / 20.053 B per column to 10.573 / 10.895 / 4.715 / 9.507:
  R^A_N1a is 46.1–51.4% of R and under both ME-3 thresholds on every fixture (ME-3 itself is
  judged on R; B-0009's FAILs stand). N1b defers 4.5–4.7% fewer bricks than N1a and saves
  89.0–93.3% of N1a's bytes; R^A_N1b is also under both thresholds (W-TG-L: 2.914 B per surface
  voxel). Marker B (deferred bricks leave both arrays) takes R^B_N1a to 34.9–40.1% of R.
- **Ring-0 windows (Table 4).** R^A_N1a per column is 10.573–12.783 (W-TG), 9.950–11.704
  (W-RUB-M1), 4.492–4.838 (W-CITY) and 9.805–12.798 (W-TG-L) on the 12 rows per fixture, against
  report 05's 9.47 B with N1 (B-0009); R^B_N1a is 7.316–10.162 on the W-TG family.
- **Exact dedup (Table 6).** On every payload it saves 28.8–38.4% of R, but after N1a only
  3.1–5.9% of R^A_N1a on the W-TG family and 14.8% on W-CITY: most of the duplicate payload bytes
  are in the hidden full bricks N1a defers. 0 hash-equal byte-different groups on every fixture.
- **Ids (Table 7).** I2 (ids only for exposed bricks) saves 19,552,352 / 19,550,240 / 39,032,976 /
  326,921,872 B of R; I1 saves 2 B of generation per unexposed brick outside R.
- **Layouts (Table 8).** The cell mask on partial bricks only costs +7,666,304 / +7,949,488 /
  +10,335,216 / +100,932,128 B against +12,426,960 / +12,715,856 / +48,196,384 / +175,632,032 B on
  every payload; N1a removes only full bricks, so the partial-only deltas are the same after N1a.
- **Rays (Table 9):** 0 of B-FMT-1's walks read an N1a or N1b deferred brick's `brick_ref` or
  payload, on every fixture. **Losslessness (Table 10):** 0 mismatches over 84,413 / 84,413 /
  179,027 / 1,396,490 sampled N1a bricks and 176,687 / 175,050 / 125,586 / 229,857 bricks
  un-deferred in the storm.
- **DS5 under deferral (Table 11).** Under P1 (N1a, exposure lists) a blast un-defers
  191.76–282.14 bricks on average and at most 446–505, with at most 26,416–31,568 payload bytes;
  W1's extra upload (exposed deferred payloads) is at most 1,840–2,464 B per blast and
  11,104–11,696 B over 10 consecutive blasts. P3 (N1b, neighbour invariant) un-defers
  1.040–1.092× P1's bricks with a 6.157–6.359× larger W1 upload, and its un-deferred bricks exceed
  the AABB admission bound A in 27–83 blasts per fixture (P1: one blast, by one brick, on W-TG and
  W-RUB-M1; P2: none).

**Date:** 2026-12-16. Run 1a (W-TG, W-RUB-M1): 12:00:56 to 12:05:09 UTC; run 1b (W-CITY,
W-TG-L): 12:08:32 to 12:54:48 UTC; both from commit `c679d56` with a clean tree.

**Machine, toolchain, commit:** the cloud dev container as B-0007 (record field `machine`: Intel
Xeon @ 2.10 GHz, 4 vCPUs, AVX-512, 15.71 GB RAM, Linux 6.18.44; rustc 1.97.0, release,
x86-64-v3, no debug assertions); commit `c679d56d3d373111e90312a5ba7c0745051be4dc`,
`dirty: false` in every record. The harness ran with 2 workers (`params.workers`); counters do
not depend on the worker count.

## Read first: the VM was loaded

The 1-minute load average was 2.10 and 7.27 when the two driver invocations started and 6.89 and
9.70 when they ended (`run-1a.log`, `run-1b.log`), and 2.26–11.18 at the starts and ends of the
records ("Run environment"), above ADR 0004 §5's idle limit of 1.5: other agents built and ran on
the machine. `free -b` showed 15,944,298,496 B and 15,657,869,312 B available at the two starts;
the largest process (W-TG-L) peaked at 6,770,462,720 B (VmHWM, `W-TG-L/summary.json`).
Nothing in this record is a timing: every result is a counter, and counters do not depend on
load. The wall and CPU seconds in the "Run environment" table are one invocation each on a shared
VM, labelled "not measured" by the harness, and are not results.

## Method

Program: example `m1_stage_c` of `vx-raycast`, measurement `budget` (`--only budget`; it runs
alone because it replays B-ID-1's blasts and runs its own DS5 storm). Code:
`crates/vx-raycast/examples/m1_stage_c/{budget,budget_dedup,budget_storm}.rs`; brute-force
references and tests: `budget_ref.rs`. One process per fixture builds the fixture once with seed 0
and then, in order: the static pass over every chunk, exact dedup, the ray walks, the regeneration
sample, the replay of B-ID-1's blasts, and the DS5 storm. Every structure is per chunk (512-bit
masks per Node and predicate, per-row sums); dedup holds one hash shard of 16 B entries at a
time (⌈payload bricks / 4,000,000⌉ shards).

### Predicates (per non-empty LOD-0 brick)

- **N1a:** the brick holds no surface voxel by report 01 Table A's rule (an occupied voxel with
  an empty 6-neighbour; a neighbour outside the extent counts as empty), so it is B-0009's
  "unexposed" brick. Every N1a brick is full (the brief's §2.1 argument: a non-empty brick with an
  empty voxel has a surface voxel on any path from an occupied voxel to it); the harness counts
  violations (`n1a_not_full_bricks`).
- **N1b:** the brick is full and its six face-neighbour bricks are inside the extent and full
  (a brick of a Uniform chunk is full, of an Empty chunk not; a Node brick by `full_brick_mask`
  or an inline uniform `brick_ref`). N1b ⊆ N1a; violations are counted
  (`n1b_not_in_n1a_bricks`).
- **N1a, outside solid** (context): N1a with outside-the-extent neighbours counted as occupied.
  It defers the extent's walls, which the views can see, so rays may read it (not a defect).

### Accountings

pad16(x) = 16·⌈x/16⌉; P = non-empty bricks of a Node; Pay = its payload bricks; D = its deferred
bricks.


- **R** (B-0009's resident store): 8 B per chunk entry + per Node `144 + pad16(8P) + Σ_Pay
  pad16(len)`. The modelled blob length is checked against the serialised blob of every Node
  (`modelled_blob_vs_serialised_mismatching_nodes`).
- **R^A** (marker A, e.g. a PENDING bit in the inline `brick_ref`): deferred payloads dropped;
  `brick_ref` and `brick_id` stay.
- **R^B** (marker B, a 64 B deferred mask per Node that has a deferred brick): `144 + 64·[D ≠ ∅]
  + pad16(8(P − |D|)) + Σ_{Pay \ D} pad16(len)`; deferred inline bricks leave the arrays too.
- **R^I** (I2, ids only for exposed bricks E, no N1): `144 + 64 + pad16(4P + 4|E|) + Σ_Pay
  pad16(len)` per Node. I1 (sentinel ids) saves the dense per-id arrays only: 2 B generation per
  unexposed brick, and 4 B `light_page` as a labelled M5 projection.
- **Layouts:** `occ_aligned_8` (+4 B per payload) and the cell mask (+8 B per payload) on every
  payload brick (B-0009 Table 4's rule) and on partial bricks only; exposed-only compaction
  (`fmt.rs`); each also after N1a with marker A. B-FMT-1's pool bytes equal these sums plus
  `round16(8n) − 8n` for n chunks (0 on every fixture: n is even).
- **Per surface voxel** divides by the Table A surface voxels of the row's chunks, **per column**
  by the row's columns inside the extent (B-0009's units).

### Rows

The whole world; ring 0 of `ClipmapRings` for each PROVISIONAL tier preset around each view's eye
(B-0009's 12 window rows: R = 24 / 45 / 88 chunks; chunks of the ring inside the extent); the
default `SimWindow` around the extent centre and each eye (B-0009's simulation-window rows,
context for RAM). Predicates are properties of the world and never clipped to a row.

### Dedup (exact)

Payload byte strings (ADR 0020 §3 encoding, unpadded) grouped by byte equality: XXH64 only
assigns shards and orders entries; a group is a run of byte-equal strings after sorting by
(hash, bytes, chunk, rank). Saved bytes = Σ pad16(len) over every payload − Σ pad16(len) over
one payload per group. Scope: each row (pool-level sharing) and each chunk (context). The
number of hash-equal but byte-different groups met is recorded.

### Rays

B-FMT-1's walks (`fmt::walk_b`, mode B with a recorder of every read; 960 × 544 primary rays per
view, a sun ray from every hit): walks that read a deferred brick's `brick_ref` or payload, per
predicate. Expected 0 for N1a and N1b (a walk from empty space enters a brick through a voxel
with an empty face neighbour; brief §2.6).

### Losslessness

Chunks 0, 61, 122, … in extent order that hold an N1a brick are regenerated with
`Fixture::chunk`, and each of their N1a bricks is compared byte for byte with the store. In the
storm, every un-deferred brick of every policy is regenerated and compared before its blast
applies.

### DS5 storm under deferral

B-ID-1's blasts are replayed first (its carves and ticks from 1,000,000, no renders), then
B-0008's storm: 600 carves of radius 40 voxels, seed 0x5EED0D55, blast i at tick 2,000,000 + 6i,
`repair::run`'s columns. The deferred sets are computed by the exact predicates at storm start.
Policies: **P1** N1a with the `EditReport` lists; **P2** N1b with the same lists; **P3** N1b with
the neighbour invariant. Per blast, with `changed` and `exposure_changed` (ADR 0020 §8):

- touched `T = D ∩ changed`; P1, P2: exposed `X = (D ∩ exposure_changed) \ T`; P3: invariant
  `I = {b ∈ D \ T : a face neighbour of b ∈ changed}`; un-deferred `M = T ∪ X` (or `T ∪ I`);
  `D ← D \ M` (edited content is never re-deferred);
- admission bound `A` = bricks of D overlapping the op's AABB (before the apply);
- bytes: Σ pad16(len) of M's payloads before the apply; regenerated voxels 512·|M|; chunks
  holding M; W1's extra upload Σ pad16(len) over X (T is uploaded by copy-on-write anyway);
- per blast, policy-independent context: changed and exposure-changed bricks, voxels removed,
  ids the exposed-only policy allocates (|X_P1| + |T_P1 non-empty after the apply|),
  copy-on-write upload of changed payloads after the apply (base, +4 B, +8 B layouts), 4 B per
  `brick_ref` patch, payloads leaving a shared exact-dedup group and the pool bytes lost.

Statistics: sum, mean, p99 (index ⌊(n − 1)·99/100⌋ of the sorted values) and max over applied
blasts; the largest sum over 10 consecutive blast indices (one second at DS5's rate; skipped
blasts count 0); the worst blast by bytes and by bricks; per-blast arrays in the record. Every
100 blasts and at the end, over the chunks of `repair::region` (every changed brick lies inside
it; counted), the predicates are recomputed from scratch: P1's D must equal N1a, P3's D must
equal N1b, P2's D must equal N1b(start) ∩ P1's D, and no deferred brick may hold a surface voxel.
The mode B `WorkMeter` per blast is recorded for the identity with B-0008.

### Verdict "budget consistency"

Pass only if all of these are 0: modelled blob ≠ serialised blob, N1a bricks not full, N1b bricks
outside N1a, walks reading an N1a or N1b deferred brick, regeneration mismatches (sample and
storm), storm sets ≠ recomputed predicates, and whole-world counts ≠ B-REP-1's (`rep::Counts`).

### Reference implementations and tests

`budget_ref.rs` (test-only) recomputes the counters from content alone: a dense array filled
through `material_via_view`, surface voxels by six-neighbour tests on the array, N1a and N1b by
occupancy, payload lengths by re-encoding every brick with `vx_voxel::encode_brick`, bytes by the
formulas above, rows by chunk membership, dedup with a `BTreeMap` over byte strings (no hashing),
and the storm on the array with each carve applied by shape membership. Its ten tests:

- `select_pad_and_bit_helpers`: the bit and padding helpers.
- `hand_made_world_with_one_hole_counts_by_hand`: a 2 × 1 × 1-chunk world, every voxel occupied
  by two alternating materials, with and without one empty voxel at the chunk border: N1a (500),
  N1b (497), R, R^A and dedup (2 unique payloads) counted by hand, including N1b's neighbour rule
  across the chunk border and at the extent walls; without the hole every hidden brick is full
  (N1a = N1b = 504).
- `hand_made_ground_world_full_under_partial_and_walls`: full bricks under partial ones (N1a only)
  and at the extent wall (neither).
- `planted_classification_faults_are_detected`: four planted classification faults (outside read
  as solid; a cross-chunk neighbour read as full; outside read as full; a brick's own fullness
  ignored) differ from the reference, and the inclusion check fires for the three N1b faults.
- `static_counters_equal_the_brute_force_reference_on_synthetic_worlds`: every static counter,
  row, layout, dedup (XXH64 at 1 and 3 shards, a constant hash and a length hash, so that unequal
  payloads collide by construction) and the ray counts on a mixed world (every brick kind, a
  Uniform chunk, a raw-mode brick) and on `synthetic:tiny`, `synthetic:hills` in release; a
  planted all-deferred mask makes the ray counters non-zero.
- `static_counters_and_regeneration_on_w_tg_sub_boxes`: the same on W-TG sub-boxes, plus the
  regeneration comparison.
- `storm_equals_the_brute_force_reference`: a storm on `synthetic:tiny` (10 blasts in debug, 40 in
  release) checked after every blast: every per-blast counter of every policy, the deferred sets
  and bytes at start and end, the content, and the `WorkMeter`s against `repair::run`.
- `hand_made_carve_exposes_six_neighbours`: a one-brick carve inside solid: T = 1, X = I = 6,
  A = 1 and every shared counter by hand; a planted fault (exposure ignored) is caught by the
  region check.
- `region_groups_count_by_bytes`: the storm's dedup groups are the same under XXH64 and a
  constant hash, and each group's size equals a byte-string count over the world.
- `the_budget_measurement_passes_on_a_w_tg_sub_box`: the whole measurement end to end.

They pass in debug and release (`cargo test -p vx-raycast --example m1_stage_c budget`, with and
without `--release`). The whole-fixture identities below compare the same run against B-0008 and
B-0009's raw records.

### Independent review (AGENTS.md rule 8)

A second agent reviewed the harness and this record; it found no defect in a counter, a table or
a number. Its checks:

- **An independent reference, `budget_review.rs`** (test-only; written from this "Method",
  `tools/m1/README.md` and ADR 0020 §2–§4 and §8; no code shared with `budget*.rs` or
  `budget_ref.rs`). It runs `budget::run` and compares the `budget.json` it writes (not the
  harness's structs) with plain loops over a dense copy of the grid: N2 order from §2's formula,
  payload lengths from §3's layout (checked against `encode_brick`), every row's membership,
  counters, ratios, predicates, ids, ten layouts and exact dedup per configuration (sets of byte
  strings), chunk-scope dedup, the walk counts, the regeneration sample, and the storm replayed on
  the grid (its own columns, carves, AABB bound, ADR 0020 §8 exposure and policies; every
  per-blast array, statistic, worst blast, deferred set and byte total; the content at the end).
  Worlds: `synthetic:tiny` (150 blasts; 8 more with a length-only hash), `synthetic:hills` (120)
  and the sub-boxes W-TG@30,0,30+4,8,4 (120), W-TG@0,0,0+3,8,3 (60, the extent corner),
  W-TG@52,0,12+4,8,4 (60), W-RUB-M1@43,0,43+4,8,4 (120), W-CITY@4,0,4+6,8,6 (120) and
  W-TG-L@126,0,126+3,16,3 (80), as `Fixture::build_region` boxes with the storm starting from the
  built world (no B-ID-1 replay). Every value agrees: `cargo test -p vx-raycast --example
  m1_stage_c --release budget_review` passes (2 tests; in debug, `synthetic:tiny` with 8 blasts
  only). Each test fails if its worlds leave N1a payloads, duplicate payloads, or M and X (I for
  P3) under any policy at zero.
- **Planted faults.** `CARGO_BUILD_JOBS=2 python3 tools/m1/budget-mutants.py` plants nine wrong
  classifications or accountings in the harness one at a time and runs the budget tests in
  release; every fault fails tests of both sets (the table it prints last, from the reviewer's
  run at the commit that adds it, on this VM under load; test outcomes do not depend on load):

| mutant | planted fault | file | `budget_ref` tests failing (of 10) | `budget_review` tests failing (of 2) |
|---|---|---|---|---|
| M1 | N1b reads the opposite face neighbour chunk across a chunk border | `budget.rs` | 7 | 2 |
| M2 | R^B keeps 8 B per deferred brick in the brick_ref table | `budget.rs` | 4 | 2 |
| M3 | N1a admits a brick with one surface voxel | `budget.rs` | 6 | 2 |
| M4 | exposed-only compaction not applied | `budget.rs` | 2 | 2 |
| M5 | P3's neighbour invariant ignores the y neighbours | `budget_storm.rs` | 3 | 2 |
| M6 | admission bound skips the lowest brick layer when lo.y = 7 mod 8 | `budget_storm.rs` | 1 | 2 |
| M7 | dedup groups by hash only | `budget_dedup.rs` | 5 | 1 |
| M8 | ids counted for touched bricks that became empty | `budget_storm.rs` | 2 | 2 |
| M9 | marker B charges its 64 B mask to Nodes without a deferred brick | `budget.rs` | 2 | 2 |

  M7 is caught only with colliding hashes (the length-hash run; XXH64 separates every payload on
  the fixtures, Table 6).
- **The record against the raw data.** The reviewer re-ran `budget-tables.py` for every section
  at this record's commit: each of the 25 tables below is its verbatim output. Every number in the
  verdict and the observations was checked against those tables, the run logs and
  `summary.json`. Observation 2 is not vacuous: W-CITY's N1a ∖ N1b bricks hold 471,173 payloads
  (6,038,499 − 5,567,326, `predicates` of the whole row), and after N1b exactly 471,173 more
  unique payloads remain than after N1a (2,343,475 − 1,872,302, `dedup_exact`).
- **Context, not a defect.** P1's admission bound A is 0 on 84 / 86 / 23 / 0 of the 593 / 593 /
  497 / 596 applied blasts (W-TG / W-RUB-M1 / W-CITY / W-TG-L), and P1 un-defers a brick (M > 0)
  on 1 / 1 / 0 / 0 of those (the one of Observation 1); command below, which prints applied
  blasts, A = 0 blasts and A = 0 blasts with M > 0. The reviewer inspected six of the W-TG ones
  (blasts 2, 3, 4, 7, 8 and 11) with a throwaway test that built a 3 × 8 × 3-chunk box around
  each column: the top voxel is building material (brick, mortar or wood: `vx-fixtures`
  materials 10, 11 and 13) and the op's AABB holds no N1a brick at build.

```sh
python3 -c 'import json,sys
for f in sys.argv[1:]:
  b=json.load(open(f))["counters"]["ds5_storm"]["policies"]["p1_n1a_exposure_lists"]["per_blast"]
  a=b["admission_bound_bricks"]["per_blast"]; m=b["un_deferred_bricks"]["per_blast"]
  print(f.split("/")[-2], len(a), sum(x == 0 for x in a), sum(x == 0 < y for x, y in zip(a, m)))' \
  docs/benchmarks/results/0010-budget/{W-TG,W-RUB-M1,W-CITY,W-TG-L}/budget.json
```

### Commands (exact, from the worktree root)

```sh
# commit c679d56 (the harness), tree clean
mkdir -p /tmp/claude-0/s/285910156668/scratchpad/locks
STAGE_C_LOCK=/tmp/claude-0/s/285910156668/scratchpad/locks/big-fixture.lock CARGO_BUILD_JOBS=2 \
  tools/m1/stage-c.sh docs/benchmarks/results/0010-budget --fixtures "W-TG W-RUB-M1" \
  -- --only budget
free -g    # before the big fixtures
STAGE_C_LOCK=/tmp/claude-0/s/285910156668/scratchpad/locks/big-fixture.lock CARGO_BUILD_JOBS=2 \
  tools/m1/stage-c.sh docs/benchmarks/results/0010-budget --fixtures "W-CITY W-TG-L" \
  -- --only budget
# each record's "command" holds the harness line:
#   target/release/examples/m1_stage_c --world <fixture> --out <absolute OUT> --only budget
# ADR 0004 §9 fields (per fixture; LOG = run-1a.log or run-1b.log):
python3 tools/m1/stage-c-fill.py docs/benchmarks/results/0010-budget/<fixture> \
  docs/benchmarks/results/0010-budget/<LOG> 0 "<note>"
# tables (every table below is this script's verbatim output):
python3 tools/m1/budget-tables.py docs/benchmarks/results/0010-budget <section>
```

Each table names its section. The identities read B-0007..B-0009's raw records in
`docs/benchmarks/results/0007-0009-m1-stage-c` (the script's default third argument).

## Run environment (section `env`)

| fixture | record | start (UTC) | end (UTC) | 1-min load start / end | steal ticks | timing status | wall s | CPU s | git commit | dirty |
|---|---|---|---|---|---|---|---|---|---|---|
| W-TG | world | 2026-12-16T12:01:13Z | 2026-12-16T12:02:18Z | 2.26 / 2.41 | 263 | not measured | 65.6 | 95.6 | c679d56d3d37 | false |
| W-TG | budget | 2026-12-16T12:02:18Z | 2026-12-16T12:02:48Z | 2.41 / 3.25 | 160 | not measured | 29.7 | 41.4 | c679d56d3d37 | false |
| W-RUB-M1 | world | 2026-12-16T12:02:48Z | 2026-12-16T12:04:18Z | 3.25 / 5.38 | 415 | not measured | 90.1 | 107.6 | c679d56d3d37 | false |
| W-RUB-M1 | budget | 2026-12-16T12:04:18Z | 2026-12-16T12:05:09Z | 5.38 / 6.89 | 169 | not measured | 50.9 | 48.6 | c679d56d3d37 | false |
| W-CITY | world | 2026-12-16T12:08:32Z | 2026-12-16T12:14:27Z | 7.27 / 2.9 | 1280 | not measured | 354.7 | 451.5 | c679d56d3d37 | false |
| W-CITY | budget | 2026-12-16T12:14:27Z | 2026-12-16T12:15:01Z | 2.9 / 2.54 | 109 | not measured | 34.5 | 56.2 | c679d56d3d37 | false |
| W-TG-L | world | 2026-12-16T12:15:02Z | 2026-12-16T12:49:12Z | 2.54 / 11.18 | 5485 | not measured | 2050.6 | 1905.0 | c679d56d3d37 | false |
| W-TG-L | budget | 2026-12-16T12:49:12Z | 2026-12-16T12:54:47Z | 11.18 / 9.7 | 1094 | not measured | 335.2 | 261.8 | c679d56d3d37 | false |

| fixture | budget_complete | reduced parameters | peak RSS (VmHWM, B) | content hash at build | extent (chunks) | workers | argv |
|---|---|---|---|---|---|---|---|
| W-TG | true | 0 | 627,073,024 | `71eac97154cf844e` | 64 x 8 x 64 | 2 | `--world W-TG --out docs/benchmarks/results/0010-budget --only budget` |
| W-RUB-M1 | true | 0 | 632,573,952 | `78767b6d92cbefd8` | 64 x 8 x 64 | 2 | `--world W-RUB-M1 --out docs/benchmarks/results/0010-budget --only budget` |
| W-CITY | true | 0 | 1,400,213,504 | `200e492d85ba8b6d` | 160 x 16 x 160 | 2 | `--world W-CITY --out docs/benchmarks/results/0010-budget --only budget` |
| W-TG-L | true | 0 | 6,770,462,720 | `5abe9104b92b20cf` | 256 x 16 x 256 | 2 | `--world W-TG-L --out docs/benchmarks/results/0010-budget --only budget` |

## Identity with B-0008 and B-0009 (section `identity`)

The same build of each fixture must reproduce B-0009's counts, bytes, ring rows and B-FMT-1 pools
to the byte, and B-0008's DS5 storm (blasts, voxels removed, the 32 `WorkMeter` statistics) and
B-ID-1's blasts exactly. "generation bytes" is 2 B per non-empty brick here (a fresh builder) and
2 B per id high-water mark in B-0009; they are equal because no id has been freed at build.

| fixture | quantity | B-0010 (this record) | B-0009 / B-0008 raw | equal |
|---|---|---|---|---|
| W-TG | content hash at build | 71eac97154cf844e | 71eac97154cf844e | yes |
| W-TG | chunks | 32,768 | 32,768 | yes |
| W-TG | Node chunks | 14,897 | 14,897 | yes |
| W-TG | non-empty bricks | 6,270,476 | 6,270,476 | yes |
| W-TG | inline uniform bricks | 3,475,892 | 3,475,892 | yes |
| W-TG | payload bricks, full | 1,997,119 | 1,997,119 | yes |
| W-TG | payload bricks, partial | 797,465 | 797,465 | yes |
| W-TG | surface voxels | 83,707,437 | 83,707,437 | yes |
| W-TG | surface voxels, outside solid | 63,835,631 | 63,835,631 | yes |
| W-TG | R (B) | 350,506,272 | 350,506,272 | yes |
| W-TG | columns | 16,777,216 | 16,777,216 | yes |
| W-TG | unexposed bricks U (Table 7) | 5,129,903 | 5,129,903 | yes |
| W-TG | 6 U (Table 7 saving) | 30,779,418 | 30,779,418 | yes |
| W-TG | id bytes 4 x non-empty | 25,081,904 | 25,081,904 | yes |
| W-TG | generation bytes 2 x non-empty (B-0009: 2 x high-water) | 12,540,952 | 12,540,952 | yes |
| W-TG | pool off (Table 4) | 350,506,272 | 350,506,272 | yes |
| W-TG | pool occ_aligned_8 (Table 4) | 353,295,024 | 353,295,024 | yes |
| W-TG | pool cell mask (Table 4) | 362,933,232 | 362,933,232 | yes |
| W-TG | pool exposed-only (Table 4) | 340,099,952 | 340,099,952 | yes |
| W-TG | ring-0 rows with equal R, columns and Node chunks | 12 of 12 | 12 rows | yes |
| W-TG | simulation-window rows with equal R, chunks and Node chunks | 5 of 5 | 5 rows | yes |
| W-TG | DS5 blasts applied | 593 | 593 | yes |
| W-TG | DS5 blasts skipped | 7 | 7 | yes |
| W-TG | DS5 voxels removed | 67,642,807 | 67,642,807 | yes |
| W-TG | DS5 WorkMeter statistics (8 fields: sum, mean, p99, max) equal | 32 of 32 | 32 leaves | yes |
| W-TG | B-ID-1 blasts (applied, skipped) | 16, 0 | 16, 0 | yes |
| W-RUB-M1 | content hash at build | 78767b6d92cbefd8 | 78767b6d92cbefd8 | yes |
| W-RUB-M1 | chunks | 32,768 | 32,768 | yes |
| W-RUB-M1 | Node chunks | 14,944 | 14,944 | yes |
| W-RUB-M1 | non-empty bricks | 6,301,269 | 6,301,269 | yes |
| W-RUB-M1 | inline uniform bricks | 3,475,892 | 3,475,892 | yes |
| W-RUB-M1 | payload bricks, full | 1,997,649 | 1,997,649 | yes |
| W-RUB-M1 | payload bricks, partial | 827,728 | 827,728 | yes |
| W-RUB-M1 | surface voxels | 88,636,140 | 88,636,140 | yes |
| W-RUB-M1 | surface voxels, outside solid | 68,764,334 | 68,764,334 | yes |
| W-RUB-M1 | R (B) | 355,949,456 | 355,949,456 | yes |
| W-RUB-M1 | columns | 16,777,216 | 16,777,216 | yes |
| W-RUB-M1 | unexposed bricks U (Table 7) | 5,130,142 | 5,130,142 | yes |
| W-RUB-M1 | 6 U (Table 7 saving) | 30,780,852 | 30,780,852 | yes |
| W-RUB-M1 | id bytes 4 x non-empty | 25,205,076 | 25,205,076 | yes |
| W-RUB-M1 | generation bytes 2 x non-empty (B-0009: 2 x high-water) | 12,602,538 | 12,602,538 | yes |
| W-RUB-M1 | pool off (Table 4) | 355,949,456 | 355,949,456 | yes |
| W-RUB-M1 | pool occ_aligned_8 (Table 4) | 358,836,096 | 358,836,096 | yes |
| W-RUB-M1 | pool cell mask (Table 4) | 368,665,312 | 368,665,312 | yes |
| W-RUB-M1 | pool exposed-only (Table 4) | 345,252,480 | 345,252,480 | yes |
| W-RUB-M1 | ring-0 rows with equal R, columns and Node chunks | 12 of 12 | 12 rows | yes |
| W-RUB-M1 | simulation-window rows with equal R, chunks and Node chunks | 5 of 5 | 5 rows | yes |
| W-RUB-M1 | DS5 blasts applied | 593 | 593 | yes |
| W-RUB-M1 | DS5 blasts skipped | 7 | 7 | yes |
| W-RUB-M1 | DS5 voxels removed | 67,421,236 | 67,421,236 | yes |
| W-RUB-M1 | DS5 WorkMeter statistics (8 fields: sum, mean, p99, max) equal | 32 of 32 | 32 leaves | yes |
| W-RUB-M1 | B-ID-1 blasts (applied, skipped) | 15, 1 | 15, 1 | yes |
| W-CITY | content hash at build | 200e492d85ba8b6d | 200e492d85ba8b6d | yes |
| W-CITY | chunks | 409,600 | 409,600 | yes |
| W-CITY | Node chunks | 62,336 | 62,336 | yes |
| W-CITY | non-empty bricks | 16,236,831 | 16,236,831 | yes |
| W-CITY | inline uniform bricks | 7,518,614 | 7,518,614 | yes |
| W-CITY | payload bricks, full | 7,194,459 | 7,194,459 | yes |
| W-CITY | payload bricks, partial | 1,523,758 | 1,523,758 | yes |
| W-CITY | surface voxels | 413,745,163 | 413,745,163 | yes |
| W-CITY | surface voxels, outside solid | 306,348,291 | 306,348,291 | yes |
| W-CITY | R (B) | 1,072,776,192 | 1,072,776,192 | yes |
| W-CITY | columns | 104,857,600 | 104,857,600 | yes |
| W-CITY | unexposed bricks U (Table 7) | 10,756,494 | 10,756,494 | yes |
| W-CITY | 6 U (Table 7 saving) | 64,538,964 | 64,538,964 | yes |
| W-CITY | id bytes 4 x non-empty | 64,947,324 | 64,947,324 | yes |
| W-CITY | generation bytes 2 x non-empty (B-0009: 2 x high-water) | 32,473,662 | 32,473,662 | yes |
| W-CITY | pool off (Table 4) | 1,072,776,192 | 1,072,776,192 | yes |
| W-CITY | pool occ_aligned_8 (Table 4) | 1,074,497,440 | 1,074,497,440 | yes |
| W-CITY | pool cell mask (Table 4) | 1,120,972,576 | 1,120,972,576 | yes |
| W-CITY | pool exposed-only (Table 4) | 1,048,672,128 | 1,048,672,128 | yes |
| W-CITY | ring-0 rows with equal R, columns and Node chunks | 12 of 12 | 12 rows | yes |
| W-CITY | simulation-window rows with equal R, chunks and Node chunks | 5 of 5 | 5 rows | yes |
| W-CITY | DS5 blasts applied | 497 | 497 | yes |
| W-CITY | DS5 blasts skipped | 103 | 103 | yes |
| W-CITY | DS5 voxels removed | 53,939,061 | 53,939,061 | yes |
| W-CITY | DS5 WorkMeter statistics (8 fields: sum, mean, p99, max) equal | 32 of 32 | 32 leaves | yes |
| W-CITY | B-ID-1 blasts (applied, skipped) | 15, 1 | 15, 1 | yes |
| W-TG-L | content hash at build | 5abe9104b92b20cf | 5abe9104b92b20cf | yes |
| W-TG-L | chunks | 1,048,576 | 1,048,576 | yes |
| W-TG-L | Node chunks | 239,303 | 239,303 | yes |
| W-TG-L | non-empty bricks | 101,220,178 | 101,220,178 | yes |
| W-TG-L | inline uniform bricks | 57,987,574 | 57,987,574 | yes |
| W-TG-L | payload bricks, full | 32,562,626 | 32,562,626 | yes |
| W-TG-L | payload bricks, partial | 10,669,978 | 10,669,978 | yes |
| W-TG-L | surface voxels | 979,601,969 | 979,601,969 | yes |
| W-TG-L | surface voxels, outside solid | 699,581,264 | 699,581,264 | yes |
| W-TG-L | R (B) | 5,382,913,040 | 5,382,913,040 | yes |
| W-TG-L | columns | 268,435,456 | 268,435,456 | yes |
| W-TG-L | unexposed bricks U (Table 7) | 85,617,223 | 85,617,223 | yes |
| W-TG-L | 6 U (Table 7 saving) | 513,703,338 | 513,703,338 | yes |
| W-TG-L | id bytes 4 x non-empty | 404,880,712 | 404,880,712 | yes |
| W-TG-L | generation bytes 2 x non-empty (B-0009: 2 x high-water) | 202,440,356 | 202,440,356 | yes |
| W-TG-L | pool off (Table 4) | 5,382,913,040 | 5,382,913,040 | yes |
| W-TG-L | pool occ_aligned_8 (Table 4) | 5,421,798,160 | 5,421,798,160 | yes |
| W-TG-L | pool cell mask (Table 4) | 5,558,545,072 | 5,558,545,072 | yes |
| W-TG-L | pool exposed-only (Table 4) | 5,215,408,672 | 5,215,408,672 | yes |
| W-TG-L | ring-0 rows with equal R, columns and Node chunks | 12 of 12 | 12 rows | yes |
| W-TG-L | simulation-window rows with equal R, chunks and Node chunks | 5 of 5 | 5 rows | yes |
| W-TG-L | DS5 blasts applied | 596 | 596 | yes |
| W-TG-L | DS5 blasts skipped | 4 | 4 | yes |
| W-TG-L | DS5 voxels removed | 77,536,981 | 77,536,981 | yes |
| W-TG-L | DS5 WorkMeter statistics (8 fields: sum, mean, p99, max) equal | 32 of 32 | 32 leaves | yes |
| W-TG-L | B-ID-1 blasts (applied, skipped) | 16, 0 | 16, 0 | yes |

## Sanity bounds (section `bounds`)

The brief's §3.8 bounds: every N1a brick is full and no fixture has a Uniform chunk, so N1a's
payload bricks lie in [unexposed − inline uniform, full payload bricks] (B-0009), and each saves
at least 80 B (the smallest full two-material payload, 72 B, padded), so R^A_N1a ≤ R − 80 × the
lower end. N1b's saving must not exceed N1a's.

| fixture | N1a payload bricks | interval [U - inline uniform, full payload] (B-0009) | inside | R^A N1a (B) | bound R - 80 x lower (B) | under bound | N1b saving <= N1a saving |
|---|---|---|---|---|---|---|---|
| W-TG | 1,948,946 | [1,654,011, 1,997,119] | yes | 177,377,600 | 218,185,392 | yes | yes |
| W-RUB-M1 | 1,949,166 | [1,654,250, 1,997,649] | yes | 182,789,488 | 223,609,456 | yes | yes |
| W-CITY | 6,038,499 | [3,237,880, 7,194,459] | yes | 494,404,176 | 813,745,792 | yes | yes |
| W-TG-L | 32,005,377 | [27,629,649, 32,562,626] | yes | 2,552,039,232 | 3,172,541,120 | yes | yes |

## Results

### Table 1: ME-3 on candidate accountings (section `me3`)

ME-3 (ACCEPTANCE §4.3) is judged on R (≤ 3.0 B per surface voxel and ≤ 16 B per column); B-0009's
verdicts on R stand. The other rows are candidate accountings for ADR 0027, not ME-3 verdicts.
"3.0 S − bytes" and "16 C − bytes" are the headroom (negative: over the threshold).

| fixture | accounting (whole world) | bytes | B/surf | <= 3.0 | B/col | <= 16 | 3.0 S - bytes | 16 C - bytes | saving vs R |
|---|---|---|---|---|---|---|---|---|---|
| W-TG | R (as built) | 350,506,272 | 4.187 | no | 20.892 | no | -99,383,961 | -82,070,816 | 0 |
| W-TG | R^A N1a | 177,377,600 | 2.119 | yes | 10.573 | yes | 73,744,711 | 91,057,856 | 173,128,672 |
| W-TG | R^B N1a | 137,189,840 | 1.639 | yes | 8.177 | yes | 113,932,471 | 131,245,616 | 213,316,432 |
| W-TG | R^A N1b | 196,393,376 | 2.346 | yes | 11.706 | yes | 54,728,935 | 72,042,080 | 154,112,896 |
| W-TG | R^B N1b | 158,076,160 | 1.888 | yes | 9.422 | yes | 93,046,151 | 110,359,296 | 192,430,112 |
| W-TG | R^A N1a - exact dedup after N1a (pool scope) | 167,853,936 | 2.005 | yes | 10.005 | yes | 83,268,375 | 100,581,520 | 182,652,336 |
| W-TG | R^A N1a with exposed-only compaction | 166,973,040 | 1.995 | yes | 9.952 | yes | 84,149,271 | 101,462,416 | 183,533,232 |
| W-TG | R - exact dedup of every payload (no N1) | 226,150,128 | 2.702 | yes | 13.480 | yes | 24,972,183 | 42,285,328 | 124,356,144 |
| W-RUB-M1 | R (as built) | 355,949,456 | 4.016 | no | 21.216 | no | -90,041,036 | -87,514,000 | 0 |
| W-RUB-M1 | R^A N1a | 182,789,488 | 2.062 | yes | 10.895 | yes | 83,118,932 | 85,645,968 | 173,159,968 |
| W-RUB-M1 | R^B N1a | 142,599,952 | 1.609 | yes | 8.500 | yes | 123,308,468 | 125,835,504 | 213,349,504 |
| W-RUB-M1 | R^A N1b | 201,792,896 | 2.277 | yes | 12.028 | yes | 64,115,524 | 66,642,560 | 154,156,560 |
| W-RUB-M1 | R^B N1b | 163,472,128 | 1.844 | yes | 9.744 | yes | 102,436,292 | 104,963,328 | 192,477,328 |
| W-RUB-M1 | R^A N1a - exact dedup after N1a (pool scope) | 171,986,032 | 1.940 | yes | 10.251 | yes | 93,922,388 | 96,449,424 | 183,963,424 |
| W-RUB-M1 | R^A N1a with exposed-only compaction | 172,094,800 | 1.942 | yes | 10.258 | yes | 93,813,620 | 96,340,656 | 183,854,656 |
| W-RUB-M1 | R - exact dedup of every payload (no N1) | 230,312,976 | 2.598 | yes | 13.728 | yes | 35,595,444 | 38,122,480 | 125,636,480 |
| W-CITY | R (as built) | 1,072,776,192 | 2.593 | yes | 10.231 | yes | 168,459,297 | 604,945,408 | 0 |
| W-CITY | R^A N1a | 494,404,176 | 1.195 | yes | 4.715 | yes | 746,831,313 | 1,183,317,424 | 578,372,016 |
| W-CITY | R^B N1a | 410,253,888 | 0.992 | yes | 3.912 | yes | 830,981,601 | 1,267,467,712 | 662,522,304 |
| W-CITY | R^A N1b | 533,099,424 | 1.288 | yes | 5.084 | yes | 708,136,065 | 1,144,622,176 | 539,676,768 |
| W-CITY | R^B N1b | 452,875,408 | 1.095 | yes | 4.319 | yes | 788,360,081 | 1,224,846,192 | 619,900,784 |
| W-CITY | R^A N1a - exact dedup after N1a (pool scope) | 421,065,392 | 1.018 | yes | 4.016 | yes | 820,170,097 | 1,256,656,208 | 651,710,800 |
| W-CITY | R^A N1a with exposed-only compaction | 470,300,112 | 1.137 | yes | 4.485 | yes | 770,935,377 | 1,207,421,488 | 602,476,080 |
| W-CITY | R - exact dedup of every payload (no N1) | 763,639,216 | 1.846 | yes | 7.283 | yes | 477,596,273 | 914,082,384 | 309,136,976 |
| W-TG-L | R (as built) | 5,382,913,040 | 5.495 | no | 20.053 | no | -2,444,107,133 | -1,087,945,744 | 0 |
| W-TG-L | R^A N1a | 2,552,039,232 | 2.605 | yes | 9.507 | yes | 386,766,675 | 1,742,928,064 | 2,830,873,808 |
| W-TG-L | R^B N1a | 1,880,949,280 | 1.920 | yes | 7.007 | yes | 1,057,856,627 | 2,414,018,016 | 3,501,963,760 |
| W-TG-L | R^A N1b | 2,854,373,632 | 2.914 | yes | 10.633 | yes | 84,432,275 | 1,440,593,664 | 2,528,539,408 |
| W-TG-L | R^B N1b | 2,213,803,088 | 2.260 | yes | 8.247 | yes | 725,002,819 | 2,081,164,208 | 3,169,109,952 |
| W-TG-L | R^A N1a - exact dedup after N1a (pool scope) | 2,472,338,608 | 2.524 | yes | 9.210 | yes | 466,467,299 | 1,822,628,688 | 2,910,574,432 |
| W-TG-L | R^A N1a with exposed-only compaction | 2,384,561,088 | 2.434 | yes | 8.883 | yes | 554,244,819 | 1,910,406,208 | 2,998,351,952 |
| W-TG-L | R - exact dedup of every payload (no N1) | 3,315,459,632 | 3.384 | no | 12.351 | yes | -376,653,725 | 979,507,664 | 2,067,453,408 |

Ratios quoted in the verdict (section `ratios`):

| fixture | (N1a - N1b) / N1a bricks | N1b saving / N1a saving (marker A) | R^A N1a / R | R^B N1a / R | dedup saved (every payload) / R | dedup saved after N1a / R^A N1a | P3 / P1 un-deferred bricks (sum) | P3 / P1 W1 extra upload (sum) |
|---|---|---|---|---|---|---|---|---|
| W-TG | 4.7 % | 89.0 % | 50.6 % | 39.1 % | 35.5 % | 5.4 % | 1.092 | 6.157 |
| W-RUB-M1 | 4.7 % | 89.0 % | 51.4 % | 40.1 % | 35.3 % | 5.9 % | 1.091 | 6.158 |
| W-CITY | 4.7 % | 93.3 % | 46.1 % | 38.2 % | 28.8 % | 14.8 % | 1.040 | 6.359 |
| W-TG-L | 4.5 % | 89.3 % | 47.4 % | 34.9 % | 38.4 % | 3.1 % | 1.079 | 6.262 |

### Table 2: deferral, whole world (section `static`)

| fixture | predicate | deferred bricks | inline | payload | payload B (pad16) | payload B (len) | R^A (B) | R^A B/surf | R^A B/col | R^B (B) | R^B B/surf | R^B B/col |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| W-TG | none (R) | - | - | - | - | - | 350,506,272 | 4.187 | 20.892 | - | - | - |
| W-TG | n1a | 5,129,903 | 3,180,957 | 1,948,946 | 173,128,672 | 158,612,876 | 177,377,600 | 2.119 | 10.573 | 137,189,840 | 1.639 | 8.177 |
| W-TG | n1b | 4,891,124 | 3,148,692 | 1,742,432 | 154,112,896 | 141,093,336 | 196,393,376 | 2.346 | 11.706 | 158,076,160 | 1.888 | 9.422 |
| W-TG | n1a_outside_solid | 5,437,012 | 3,471,292 | 1,965,720 | 174,598,784 | 159,956,804 | 175,907,488 | 2.101 | 10.485 | 133,262,864 | 1.592 | 7.943 |
| W-RUB-M1 | none (R) | - | - | - | - | - | 355,949,456 | 4.016 | 21.216 | - | - | - |
| W-RUB-M1 | n1a | 5,130,142 | 3,180,976 | 1,949,166 | 173,159,968 | 158,643,256 | 182,789,488 | 2.062 | 10.895 | 142,599,952 | 1.609 | 8.500 |
| W-RUB-M1 | n1b | 4,891,586 | 3,148,757 | 1,742,829 | 154,156,560 | 141,134,568 | 201,792,896 | 2.277 | 12.028 | 163,472,128 | 1.844 | 9.744 |
| W-RUB-M1 | n1a_outside_solid | 5,437,251 | 3,471,311 | 1,965,940 | 174,630,080 | 159,987,184 | 181,319,376 | 2.046 | 10.807 | 138,672,976 | 1.565 | 8.266 |
| W-CITY | none (R) | - | - | - | - | - | 1,072,776,192 | 2.593 | 10.231 | - | - | - |
| W-CITY | n1a | 10,756,494 | 4,717,995 | 6,038,499 | 578,372,016 | 536,019,780 | 494,404,176 | 1.195 | 4.715 | 410,253,888 | 0.992 | 3.912 |
| W-CITY | n1b | 10,254,857 | 4,687,531 | 5,567,326 | 539,676,768 | 501,031,328 | 533,099,424 | 1.288 | 5.084 | 452,875,408 | 1.095 | 4.319 |
| W-CITY | n1a_outside_solid | 12,425,590 | 6,365,078 | 6,060,512 | 580,426,880 | 537,916,904 | 492,349,312 | 1.190 | 4.695 | 394,846,256 | 0.954 | 3.766 |
| W-TG-L | none (R) | - | - | - | - | - | 5,382,913,040 | 5.495 | 20.053 | - | - | - |
| W-TG-L | n1a | 85,617,223 | 53,611,846 | 32,005,377 | 2,830,873,808 | 2,591,732,924 | 2,552,039,232 | 2.605 | 9.507 | 1,880,949,280 | 1.920 | 7.007 |
| W-TG-L | n1b | 81,741,927 | 53,015,970 | 28,725,957 | 2,528,539,408 | 2,313,135,680 | 2,854,373,632 | 2.914 | 10.633 | 2,213,803,088 | 2.260 | 8.247 |
| W-TG-L | n1a_outside_solid | 89,979,176 | 57,901,324 | 32,077,852 | 2,837,176,704 | 2,597,487,576 | 2,545,736,336 | 2.599 | 9.484 | 1,839,751,472 | 1.878 | 6.854 |

| fixture | non-empty bricks | N1a - N1b | N1a not full (must be 0) | N1b not in N1a (must be 0) | occupied voxels O | 512 x N1a | 512 x N1b | cells of non-empty chunks | R per non-empty brick | R^A N1a per non-empty brick | R^A N1b per non-empty brick |
|---|---|---|---|---|---|---|---|---|---|---|---|
| W-TG | 6,270,476 | 238,779 | 0 | 0 | 2,960,004,860 | 2,626,510,336 | 2,504,255,488 | 3,905,159,168 | 55.90 | 28.29 | 31.32 |
| W-RUB-M1 | 6,301,269 | 238,556 | 0 | 0 | 2,968,576,426 | 2,626,632,704 | 2,504,492,032 | 3,917,479,936 | 56.49 | 29.01 | 32.02 |
| W-CITY | 16,236,831 | 501,637 | 0 | 0 | 7,835,758,530 | 5,507,324,928 | 5,250,486,784 | 16,341,008,384 | 66.07 | 30.45 | 32.83 |
| W-TG-L | 101,220,178 | 3,875,296 | 0 | 0 | 48,365,239,774 | 43,836,018,176 | 41,851,866,624 | 62,731,845,632 | 53.18 | 25.21 | 28.20 |

### Table 3: distinct materials of deferred payload and inline bricks (section `hist`)

Table A's buckets; inline uniform bricks count as 1.

| fixture | predicate | 1 | 2 | 3-4 | 5-8 | 9-16 | 17-255 | 256+ |
|---|---|---|---|---|---|---|---|---|
| W-TG | n1a | 3,180,957 | 1,680,013 | 268,923 | 10 | 0 | 0 | 0 |
| W-TG | n1b | 3,148,692 | 1,512,458 | 229,974 | 0 | 0 | 0 | 0 |
| W-TG | n1a_outside_solid | 3,471,292 | 1,694,786 | 270,923 | 11 | 0 | 0 | 0 |
| W-RUB-M1 | n1a | 3,180,976 | 1,680,025 | 269,128 | 13 | 0 | 0 | 0 |
| W-RUB-M1 | n1b | 3,148,757 | 1,512,669 | 230,160 | 0 | 0 | 0 | 0 |
| W-RUB-M1 | n1a_outside_solid | 3,471,311 | 1,694,798 | 271,128 | 14 | 0 | 0 | 0 |
| W-CITY | n1a | 4,717,995 | 4,549,560 | 1,488,939 | 0 | 0 | 0 | 0 |
| W-CITY | n1b | 4,687,531 | 4,094,034 | 1,473,292 | 0 | 0 | 0 | 0 |
| W-CITY | n1a_outside_solid | 6,365,078 | 4,566,982 | 1,493,530 | 0 | 0 | 0 | 0 |
| W-TG-L | n1a | 53,611,846 | 27,779,993 | 4,225,235 | 149 | 0 | 0 | 0 |
| W-TG-L | n1b | 53,015,970 | 25,124,975 | 3,600,982 | 0 | 0 | 0 | 0 |
| W-TG-L | n1a_outside_solid | 57,901,324 | 27,844,579 | 4,233,124 | 149 | 0 | 0 | 0 |

### Table 4: ring-0 windows (section `windows`)

Chunks of ring 0 inside the extent (a lower bound for a world that fills the ring; compare per
column, as B-0009 does).

| fixture | tier | eye | chunks | columns | surface voxels | R (B) | R B/col | R^A N1a (B) | R^A N1a B/surf | R^A N1a B/col | R^A N1b B/col | R^B N1a B/col |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| W-TG | LOW | grazing_1.7m | 13,328 | 6,823,936 | 45,335,759 | 157,936,656 | 23.145 | 83,694,688 | 1.846 | 12.265 | 13.388 | 9.677 |
| W-TG | LOW | down45_3m | 18,432 | 9,437,184 | 56,173,774 | 205,551,920 | 21.781 | 108,000,576 | 1.923 | 11.444 | 12.558 | 9.029 |
| W-TG | LOW | aerial_25m | 7,688 | 3,936,256 | 28,456,438 | 92,600,704 | 23.525 | 50,315,504 | 1.768 | 12.783 | 13.840 | 10.147 |
| W-TG | LOW | rubble_1.7m | 15,288 | 7,827,456 | 49,888,492 | 175,301,616 | 22.396 | 93,195,968 | 1.868 | 11.906 | 13.016 | 9.419 |
| W-TG | MID | grazing_1.7m | 28,160 | 14,417,920 | 74,699,477 | 307,689,136 | 21.341 | 156,006,400 | 2.088 | 10.820 | 11.952 | 8.363 |
| W-TG | MID | down45_3m | 32,768 | 16,777,216 | 83,707,437 | 350,506,272 | 20.892 | 177,377,600 | 2.119 | 10.573 | 11.706 | 8.177 |
| W-TG | MID | aerial_25m | 21,632 | 11,075,584 | 62,120,147 | 239,198,720 | 21.597 | 123,809,408 | 1.993 | 11.179 | 12.289 | 8.733 |
| W-TG | MID | rubble_1.7m | 30,720 | 15,728,640 | 79,376,950 | 331,543,648 | 21.079 | 167,743,408 | 2.113 | 10.665 | 11.797 | 8.238 |
| W-TG | HIGH | grazing_1.7m | 32,768 | 16,777,216 | 83,707,437 | 350,506,272 | 20.892 | 177,377,600 | 2.119 | 10.573 | 11.706 | 8.177 |
| W-TG | HIGH | down45_3m | 32,768 | 16,777,216 | 83,707,437 | 350,506,272 | 20.892 | 177,377,600 | 2.119 | 10.573 | 11.706 | 8.177 |
| W-TG | HIGH | aerial_25m | 32,768 | 16,777,216 | 83,707,437 | 350,506,272 | 20.892 | 177,377,600 | 2.119 | 10.573 | 11.706 | 8.177 |
| W-TG | HIGH | rubble_1.7m | 32,768 | 16,777,216 | 83,707,437 | 350,506,272 | 20.892 | 177,377,600 | 2.119 | 10.573 | 11.706 | 8.177 |
| W-RUB-M1 | LOW | site_grazing_20m | 16,856 | 8,630,272 | 52,208,349 | 188,405,792 | 21.831 | 100,422,208 | 1.923 | 11.636 | 12.798 | 9.318 |
| W-RUB-M1 | LOW | site_aerial_25m | 19,208 | 9,834,496 | 61,044,774 | 213,572,560 | 21.717 | 115,098,688 | 1.885 | 11.704 | 12.856 | 9.434 |
| W-RUB-M1 | LOW | near_site_look_away | 12,040 | 6,164,480 | 32,446,256 | 123,954,176 | 20.108 | 65,795,632 | 2.028 | 10.673 | 11.848 | 8.621 |
| W-RUB-M1 | LOW | far_from_site | 8,704 | 4,456,448 | 19,815,783 | 88,348,016 | 19.825 | 44,339,808 | 2.238 | 9.950 | 11.061 | 7.687 |
| W-RUB-M1 | MID | site_grazing_20m | 32,768 | 16,777,216 | 88,636,140 | 355,949,456 | 21.216 | 182,789,488 | 2.062 | 10.895 | 12.028 | 8.500 |
| W-RUB-M1 | MID | site_aerial_25m | 32,768 | 16,777,216 | 88,636,140 | 355,949,456 | 21.216 | 182,789,488 | 2.062 | 10.895 | 12.028 | 8.500 |
| W-RUB-M1 | MID | near_site_look_away | 28,672 | 14,680,064 | 80,015,081 | 308,418,752 | 21.009 | 161,178,640 | 2.014 | 10.979 | 12.119 | 8.683 |
| W-RUB-M1 | MID | far_from_site | 23,320 | 11,939,840 | 69,732,398 | 253,037,920 | 21.193 | 135,123,056 | 1.938 | 11.317 | 12.449 | 9.065 |
| W-RUB-M1 | HIGH | site_grazing_20m | 32,768 | 16,777,216 | 88,636,140 | 355,949,456 | 21.216 | 182,789,488 | 2.062 | 10.895 | 12.028 | 8.500 |
| W-RUB-M1 | HIGH | site_aerial_25m | 32,768 | 16,777,216 | 88,636,140 | 355,949,456 | 21.216 | 182,789,488 | 2.062 | 10.895 | 12.028 | 8.500 |
| W-RUB-M1 | HIGH | near_site_look_away | 32,768 | 16,777,216 | 88,636,140 | 355,949,456 | 21.216 | 182,789,488 | 2.062 | 10.895 | 12.028 | 8.500 |
| W-RUB-M1 | HIGH | far_from_site | 32,768 | 16,777,216 | 88,636,140 | 355,949,456 | 21.216 | 182,789,488 | 2.062 | 10.895 | 12.028 | 8.500 |
| W-CITY | LOW | street_1.7m | 38,416 | 9,834,496 | 35,977,671 | 99,251,712 | 10.092 | 44,915,536 | 1.248 | 4.567 | 4.932 | 3.767 |
| W-CITY | LOW | aerial_23m | 32,400 | 8,294,400 | 29,894,354 | 82,702,608 | 9.971 | 37,257,536 | 1.246 | 4.492 | 4.853 | 3.696 |
| W-CITY | LOW | long_street_1.7m | 19,600 | 5,017,600 | 16,824,077 | 50,562,496 | 10.077 | 23,246,832 | 1.382 | 4.633 | 4.999 | 3.841 |
| W-CITY | LOW | window_1.7m | 38,416 | 9,834,496 | 41,148,745 | 102,525,376 | 10.425 | 47,580,480 | 1.156 | 4.838 | 5.231 | 4.028 |
| W-CITY | MID | street_1.7m | 132,496 | 33,918,976 | 128,340,199 | 345,809,008 | 10.195 | 158,525,184 | 1.235 | 4.674 | 5.034 | 3.873 |
| W-CITY | MID | aerial_23m | 69,696 | 17,842,176 | 65,489,756 | 179,952,688 | 10.086 | 81,577,440 | 1.246 | 4.572 | 4.951 | 3.773 |
| W-CITY | MID | long_street_1.7m | 66,976 | 17,145,856 | 60,973,310 | 174,554,176 | 10.181 | 80,256,960 | 1.316 | 4.681 | 5.056 | 3.882 |
| W-CITY | MID | window_1.7m | 132,496 | 33,918,976 | 137,759,629 | 351,632,128 | 10.367 | 163,141,120 | 1.184 | 4.810 | 5.190 | 4.002 |
| W-CITY | HIGH | street_1.7m | 369,664 | 94,633,984 | 378,161,020 | 970,733,312 | 10.258 | 447,345,856 | 1.183 | 4.727 | 5.095 | 3.923 |
| W-CITY | HIGH | aerial_23m | 190,096 | 48,664,576 | 189,452,098 | 498,053,888 | 10.234 | 228,875,168 | 1.208 | 4.703 | 5.077 | 3.900 |
| W-CITY | HIGH | long_street_1.7m | 227,840 | 58,327,040 | 227,986,096 | 593,893,360 | 10.182 | 271,534,016 | 1.191 | 4.655 | 5.028 | 3.853 |
| W-CITY | HIGH | window_1.7m | 384,384 | 98,402,304 | 398,135,610 | 1,011,886,000 | 10.283 | 467,072,208 | 1.173 | 4.747 | 5.116 | 3.941 |
| W-TG-L | LOW | grazing_1.7m | 26,656 | 6,823,936 | 45,335,759 | 158,043,280 | 23.160 | 83,801,312 | 1.848 | 12.280 | 13.403 | 9.693 |
| W-TG-L | LOW | down45_3m | 36,864 | 9,437,184 | 56,173,774 | 205,699,376 | 21.797 | 108,148,032 | 1.925 | 11.460 | 12.574 | 9.044 |
| W-TG-L | LOW | aerial_25m | 15,376 | 3,936,256 | 28,456,438 | 92,662,208 | 23.541 | 50,377,008 | 1.770 | 12.798 | 13.856 | 10.162 |
| W-TG-L | LOW | rubble_1.7m | 30,576 | 7,827,456 | 49,888,492 | 175,423,920 | 22.411 | 93,318,272 | 1.871 | 11.922 | 13.031 | 9.434 |
| W-TG-L | MID | grazing_1.7m | 68,640 | 17,571,840 | 85,262,733 | 373,484,112 | 21.255 | 186,062,576 | 2.182 | 10.589 | 11.724 | 8.094 |
| W-TG-L | MID | down45_3m | 76,176 | 19,501,056 | 92,067,009 | 402,573,936 | 20.644 | 201,757,888 | 2.191 | 10.346 | 11.482 | 7.961 |
| W-TG-L | MID | aerial_25m | 43,264 | 11,075,584 | 62,120,147 | 239,371,776 | 21.613 | 123,982,464 | 1.996 | 11.194 | 12.305 | 8.748 |
| W-TG-L | MID | rubble_1.7m | 68,160 | 17,448,960 | 84,792,454 | 367,272,640 | 21.048 | 183,997,600 | 2.170 | 10.545 | 11.676 | 8.091 |
| W-TG-L | HIGH | grazing_1.7m | 189,728 | 48,570,368 | 194,995,307 | 990,897,456 | 20.401 | 476,209,648 | 2.442 | 9.805 | 10.953 | 7.330 |
| W-TG-L | HIGH | down45_3m | 200,704 | 51,380,224 | 205,113,683 | 1,050,697,712 | 20.449 | 504,082,704 | 2.458 | 9.811 | 10.956 | 7.316 |
| W-TG-L | HIGH | aerial_25m | 144,400 | 36,966,400 | 153,929,747 | 754,217,040 | 20.403 | 365,872,704 | 2.377 | 9.897 | 11.040 | 7.456 |
| W-TG-L | HIGH | rubble_1.7m | 187,872 | 48,095,232 | 193,465,458 | 985,026,768 | 20.481 | 473,025,984 | 2.445 | 9.835 | 10.979 | 7.338 |

### Table 5: simulation windows (section `sim`), context for RAM

| fixture | focus | chunks | Node chunks | R (B) | R^A N1a (B) | R^A N1b (B) | R^B N1a (B) | R^A N1a / R |
|---|---|---|---|---|---|---|---|---|
| W-TG | extent_centre | 29,768 | 13,523 | 319,668,272 | 161,551,216 | 178,930,720 | 124,851,408 | 0.505 |
| W-TG | eye_grazing_1.7m | 19,520 | 9,274 | 221,329,792 | 114,012,160 | 125,403,632 | 88,803,664 | 0.515 |
| W-TG | eye_down45_3m | 23,328 | 10,894 | 257,092,624 | 132,274,624 | 145,604,000 | 103,017,376 | 0.515 |
| W-TG | eye_aerial_25m | 10,952 | 5,354 | 131,590,144 | 72,785,248 | 78,841,984 | 58,730,736 | 0.553 |
| W-TG | eye_rubble_1.7m | 20,160 | 9,332 | 224,328,384 | 116,345,472 | 128,071,120 | 91,249,376 | 0.519 |
| W-RUB-M1 | extent_centre | 29,768 | 13,570 | 325,111,456 | 166,963,104 | 184,330,240 | 130,261,520 | 0.514 |
| W-RUB-M1 | eye_site_grazing_20m | 23,912 | 10,881 | 265,230,032 | 138,873,920 | 152,922,336 | 109,817,232 | 0.524 |
| W-RUB-M1 | eye_site_aerial_25m | 28,800 | 12,913 | 312,154,336 | 161,889,664 | 178,706,064 | 127,378,176 | 0.519 |
| W-RUB-M1 | eye_near_site_look_away | 16,072 | 6,807 | 171,126,384 | 92,273,488 | 101,797,424 | 74,861,952 | 0.539 |
| W-RUB-M1 | eye_far_from_site | 12,160 | 5,216 | 126,117,872 | 66,023,920 | 73,013,120 | 52,445,184 | 0.524 |
| W-CITY | extent_centre | 59,536 | 9,242 | 157,403,024 | 73,361,584 | 79,006,624 | 61,084,560 | 0.466 |
| W-CITY | eye_street_1.7m | 59,536 | 9,278 | 157,904,512 | 72,895,728 | 78,582,160 | 60,619,776 | 0.462 |
| W-CITY | eye_aerial_23m | 41,616 | 6,502 | 108,565,904 | 49,493,920 | 53,380,160 | 40,949,456 | 0.456 |
| W-CITY | eye_long_street_1.7m | 30,256 | 4,766 | 81,097,232 | 38,135,584 | 41,011,728 | 31,917,392 | 0.470 |
| W-CITY | eye_window_1.7m | 59,536 | 8,984 | 157,149,088 | 72,562,544 | 78,441,824 | 60,297,120 | 0.462 |
| W-TG-L | extent_centre | 59,536 | 13,339 | 302,117,232 | 143,119,328 | 160,430,784 | 105,765,856 | 0.474 |
| W-TG-L | eye_grazing_1.7m | 39,040 | 9,274 | 221,485,952 | 114,168,320 | 125,559,792 | 88,959,824 | 0.515 |
| W-TG-L | eye_down45_3m | 46,656 | 10,894 | 257,279,248 | 132,461,248 | 145,790,624 | 103,204,000 | 0.515 |
| W-TG-L | eye_aerial_25m | 21,904 | 5,354 | 131,677,760 | 72,872,864 | 78,929,600 | 58,818,352 | 0.553 |
| W-TG-L | eye_rubble_1.7m | 40,320 | 9,332 | 224,489,664 | 116,506,752 | 128,232,400 | 91,410,656 | 0.519 |

### Table 6: exact dedup, whole world (section `dedup`)

"chunk scope saved" shares payloads only inside a chunk (context).

| fixture | configuration | payload bricks | unique payloads | duplicate bricks | bricks per unique | bytes saved | base (B) | base - saved (B) | base - saved B/surf | base - saved B/col | chunk scope saved (B) |
|---|---|---|---|---|---|---|---|---|---|---|---|
| W-TG | all_payloads | 2,794,584 | 1,256,921 | 1,537,663 | 2.22 | 124,356,144 | 350,506,272 | 226,150,128 | 2.702 | 13.480 | 74,812,048 |
| W-TG | after_n1a | 845,638 | 742,945 | 102,693 | 1.14 | 9,523,664 | 177,377,600 | 167,853,936 | 2.005 | 10.005 | 748,528 |
| W-TG | after_n1b | 1,052,152 | 938,726 | 113,426 | 1.12 | 10,382,688 | 196,393,376 | 186,010,688 | 2.222 | 11.087 | 1,315,168 |
| W-RUB-M1 | all_payloads | 2,825,377 | 1,275,894 | 1,549,483 | 2.21 | 125,636,480 | 355,949,456 | 230,312,976 | 2.598 | 13.728 | 74,840,304 |
| W-RUB-M1 | after_n1a | 876,211 | 761,704 | 114,507 | 1.15 | 10,803,456 | 182,789,488 | 171,986,032 | 1.940 | 10.251 | 776,784 |
| W-RUB-M1 | after_n1b | 1,082,548 | 957,311 | 125,237 | 1.13 | 11,662,240 | 201,792,896 | 190,130,656 | 2.145 | 11.333 | 1,343,024 |
| W-CITY | all_payloads | 8,718,217 | 5,025,294 | 3,692,923 | 1.73 | 309,136,976 | 1,072,776,192 | 763,639,216 | 1.846 | 7.283 | 184,884,608 |
| W-CITY | after_n1a | 2,679,718 | 1,872,302 | 807,416 | 1.43 | 73,338,784 | 494,404,176 | 421,065,392 | 1.018 | 4.016 | 48,151,264 |
| W-CITY | after_n1b | 3,150,891 | 2,343,475 | 807,416 | 1.34 | 73,338,784 | 533,099,424 | 459,760,640 | 1.111 | 4.385 | 48,151,264 |
| W-TG-L | all_payloads | 43,232,604 | 17,441,366 | 25,791,238 | 2.48 | 2,067,453,408 | 5,382,913,040 | 3,315,459,632 | 3.384 | 12.351 | 1,217,995,984 |
| W-TG-L | after_n1a | 11,227,227 | 10,263,758 | 963,469 | 1.09 | 79,700,624 | 2,552,039,232 | 2,472,338,608 | 2.524 | 9.210 | 3,871,792 |
| W-TG-L | after_n1b | 14,506,647 | 13,306,144 | 1,200,503 | 1.09 | 98,715,504 | 2,854,373,632 | 2,755,658,128 | 2.813 | 10.266 | 13,714,720 |

| fixture | shards | hash-equal byte-different groups | largest group (every payload) |
|---|---|---|---|
| W-TG | 1 | 0 | 57,119 |
| W-RUB-M1 | 1 | 0 | 57,119 |
| W-CITY | 3 | 0 | 142,445 |
| W-TG-L | 11 | 0 | 913,637 |

Exact dedup after N1a on the ring-0 windows (section `dedup-windows`):

| fixture | tier | eye | R^A N1a (B) | saved after N1a (B) | R^A N1a - saved B/col | R^A N1a - saved B/surf |
|---|---|---|---|---|---|---|
| W-TG | LOW | grazing_1.7m | 83,694,688 | 6,536,368 | 11.307 | 1.702 |
| W-TG | LOW | down45_3m | 108,000,576 | 7,556,272 | 10.643 | 1.788 |
| W-TG | LOW | aerial_25m | 50,315,504 | 3,937,584 | 11.782 | 1.630 |
| W-TG | LOW | rubble_1.7m | 93,195,968 | 7,051,312 | 11.005 | 1.727 |
| W-TG | MID | grazing_1.7m | 156,006,400 | 8,853,472 | 10.206 | 1.970 |
| W-TG | MID | down45_3m | 177,377,600 | 9,523,664 | 10.005 | 2.005 |
| W-TG | MID | aerial_25m | 123,809,408 | 7,957,072 | 10.460 | 1.865 |
| W-TG | MID | rubble_1.7m | 167,743,408 | 9,139,264 | 10.084 | 1.998 |
| W-TG | HIGH | grazing_1.7m | 177,377,600 | 9,523,664 | 10.005 | 2.005 |
| W-TG | HIGH | down45_3m | 177,377,600 | 9,523,664 | 10.005 | 2.005 |
| W-TG | HIGH | aerial_25m | 177,377,600 | 9,523,664 | 10.005 | 2.005 |
| W-TG | HIGH | rubble_1.7m | 177,377,600 | 9,523,664 | 10.005 | 2.005 |
| W-RUB-M1 | LOW | site_grazing_20m | 100,422,208 | 6,616,528 | 10.869 | 1.797 |
| W-RUB-M1 | LOW | site_aerial_25m | 115,098,688 | 8,471,360 | 10.842 | 1.747 |
| W-RUB-M1 | LOW | near_site_look_away | 65,795,632 | 2,779,344 | 10.222 | 1.942 |
| W-RUB-M1 | LOW | far_from_site | 44,339,808 | 1,381,248 | 9.640 | 2.168 |
| W-RUB-M1 | MID | site_grazing_20m | 182,789,488 | 10,803,456 | 10.251 | 1.940 |
| W-RUB-M1 | MID | site_aerial_25m | 182,789,488 | 10,803,456 | 10.251 | 1.940 |
| W-RUB-M1 | MID | near_site_look_away | 161,178,640 | 9,991,600 | 10.299 | 1.889 |
| W-RUB-M1 | MID | far_from_site | 135,123,056 | 9,279,184 | 10.540 | 1.805 |
| W-RUB-M1 | HIGH | site_grazing_20m | 182,789,488 | 10,803,456 | 10.251 | 1.940 |
| W-RUB-M1 | HIGH | site_aerial_25m | 182,789,488 | 10,803,456 | 10.251 | 1.940 |
| W-RUB-M1 | HIGH | near_site_look_away | 182,789,488 | 10,803,456 | 10.251 | 1.940 |
| W-RUB-M1 | HIGH | far_from_site | 182,789,488 | 10,803,456 | 10.251 | 1.940 |
| W-CITY | LOW | street_1.7m | 44,915,536 | 4,749,824 | 4.084 | 1.116 |
| W-CITY | LOW | aerial_23m | 37,257,536 | 3,519,392 | 4.068 | 1.129 |
| W-CITY | LOW | long_street_1.7m | 23,246,832 | 2,978,208 | 4.040 | 1.205 |
| W-CITY | LOW | window_1.7m | 47,580,480 | 6,830,256 | 4.144 | 0.990 |
| W-CITY | MID | street_1.7m | 158,525,184 | 21,600,544 | 4.037 | 1.067 |
| W-CITY | MID | aerial_23m | 81,577,440 | 8,052,544 | 4.121 | 1.123 |
| W-CITY | MID | long_street_1.7m | 80,256,960 | 9,803,760 | 4.109 | 1.155 |
| W-CITY | MID | window_1.7m | 163,141,120 | 25,452,784 | 4.059 | 0.999 |
| W-CITY | HIGH | street_1.7m | 447,345,856 | 68,208,624 | 4.006 | 1.003 |
| W-CITY | HIGH | aerial_23m | 228,875,168 | 31,610,224 | 4.054 | 1.041 |
| W-CITY | HIGH | long_street_1.7m | 271,534,016 | 35,721,712 | 4.043 | 1.034 |
| W-CITY | HIGH | window_1.7m | 467,072,208 | 71,559,472 | 4.019 | 0.993 |
| W-TG-L | LOW | grazing_1.7m | 83,801,312 | 6,536,368 | 11.323 | 1.704 |
| W-TG-L | LOW | down45_3m | 108,148,032 | 7,556,272 | 10.659 | 1.791 |
| W-TG-L | LOW | aerial_25m | 50,377,008 | 3,937,584 | 11.798 | 1.632 |
| W-TG-L | LOW | rubble_1.7m | 93,318,272 | 7,051,312 | 11.021 | 1.729 |
| W-TG-L | MID | grazing_1.7m | 186,062,576 | 9,344,960 | 10.057 | 2.073 |
| W-TG-L | MID | down45_3m | 201,757,888 | 9,755,392 | 9.846 | 2.085 |
| W-TG-L | MID | aerial_25m | 123,982,464 | 7,957,072 | 10.476 | 1.868 |
| W-TG-L | MID | rubble_1.7m | 183,997,600 | 9,310,016 | 10.011 | 2.060 |
| W-TG-L | HIGH | grazing_1.7m | 476,209,648 | 16,421,712 | 9.466 | 2.358 |
| W-TG-L | HIGH | down45_3m | 504,082,704 | 17,247,856 | 9.475 | 2.373 |
| W-TG-L | HIGH | aerial_25m | 365,872,704 | 13,662,912 | 9.528 | 2.288 |
| W-TG-L | HIGH | rubble_1.7m | 473,025,984 | 16,392,272 | 9.494 | 2.360 |

### Table 7: exposed-only ids (section `ids`)

| fixture | exposed bricks E | unexposed U | id bytes 4 x non-empty | id bytes 4 x E | generation bytes 2 x non-empty | generation bytes 2 x E | R^I (I2) (B) | R^I - R (B) | I1 sentinel saving 2 U | I1 light_page (M5 projection) 4 U |
|---|---|---|---|---|---|---|---|---|---|---|
| W-TG | 1,140,573 | 5,129,903 | 25,081,904 | 4,562,292 | 12,540,952 | 2,281,146 | 330,953,920 | -19,552,352 | 10,259,806 | 20,519,612 |
| W-RUB-M1 | 1,171,127 | 5,130,142 | 25,205,076 | 4,684,508 | 12,602,538 | 2,342,254 | 336,399,216 | -19,550,240 | 10,260,284 | 20,520,568 |
| W-CITY | 5,480,337 | 10,756,494 | 64,947,324 | 21,921,348 | 32,473,662 | 10,960,674 | 1,033,743,216 | -39,032,976 | 21,512,988 | 43,025,976 |
| W-TG-L | 15,602,955 | 85,617,223 | 404,880,712 | 62,411,820 | 202,440,356 | 31,205,910 | 5,055,991,168 | -326,921,872 | 171,234,446 | 342,468,892 |

### Table 8: layout candidates (section `layout`)

Pool bytes in R's accounting. "after_n1a_marker_a" rows apply the layout to the payloads that
remain after N1a.

| fixture | layout | pool bytes (R style) | delta vs R (B) | delta vs R^A N1a (B) | B/surf | B/col |
|---|---|---|---|---|---|---|
| W-TG | occ_aligned_8_all_payloads | 353,295,024 | 2,788,752 | 175,917,424 | 4.221 | 21.058 |
| W-TG | cell_mask_all_payloads | 362,933,232 | 12,426,960 | 185,555,632 | 4.336 | 21.633 |
| W-TG | occ_aligned_8_partial_only | 353,283,920 | 2,777,648 | 175,906,320 | 4.220 | 21.057 |
| W-TG | cell_mask_partial_only | 358,172,576 | 7,666,304 | 180,794,976 | 4.279 | 21.349 |
| W-TG | exposed_only_compaction | 340,099,952 | -10,406,320 | 162,722,352 | 4.063 | 20.272 |
| W-TG | occ_aligned_8_all_payloads_after_n1a_marker_a | 180,166,192 | -170,340,080 | 2,788,592 | 2.152 | 10.739 |
| W-TG | cell_mask_all_payloads_after_n1a_marker_a | 185,501,632 | -165,004,640 | 8,124,032 | 2.216 | 11.057 |
| W-TG | occ_aligned_8_partial_only_after_n1a_marker_a | 180,155,248 | -170,351,024 | 2,777,648 | 2.152 | 10.738 |
| W-TG | cell_mask_partial_only_after_n1a_marker_a | 185,043,904 | -165,462,368 | 7,666,304 | 2.211 | 11.029 |
| W-TG | exposed_only_compaction_after_n1a_marker_a | 166,973,040 | -183,533,232 | -10,404,560 | 1.995 | 9.952 |
| W-RUB-M1 | occ_aligned_8_all_payloads | 358,836,096 | 2,886,640 | 176,046,608 | 4.048 | 21.388 |
| W-RUB-M1 | cell_mask_all_payloads | 368,665,312 | 12,715,856 | 185,875,824 | 4.159 | 21.974 |
| W-RUB-M1 | occ_aligned_8_partial_only | 358,821,888 | 2,872,432 | 176,032,400 | 4.048 | 21.387 |
| W-RUB-M1 | cell_mask_partial_only | 363,898,944 | 7,949,488 | 181,109,456 | 4.106 | 21.690 |
| W-RUB-M1 | exposed_only_compaction | 345,252,480 | -10,696,976 | 162,462,992 | 3.895 | 20.579 |
| W-RUB-M1 | occ_aligned_8_all_payloads_after_n1a_marker_a | 185,675,920 | -170,273,536 | 2,886,432 | 2.095 | 11.067 |
| W-RUB-M1 | cell_mask_all_payloads_after_n1a_marker_a | 191,199,088 | -164,750,368 | 8,409,600 | 2.157 | 11.396 |
| W-RUB-M1 | occ_aligned_8_partial_only_after_n1a_marker_a | 185,661,920 | -170,287,536 | 2,872,432 | 2.095 | 11.066 |
| W-RUB-M1 | cell_mask_partial_only_after_n1a_marker_a | 190,738,976 | -165,210,480 | 7,949,488 | 2.152 | 11.369 |
| W-RUB-M1 | exposed_only_compaction_after_n1a_marker_a | 172,094,800 | -183,854,656 | -10,694,688 | 1.942 | 10.258 |
| W-CITY | occ_aligned_8_all_payloads | 1,074,497,440 | 1,721,248 | 580,093,264 | 2.597 | 10.247 |
| W-CITY | cell_mask_all_payloads | 1,120,972,576 | 48,196,384 | 626,568,400 | 2.709 | 10.690 |
| W-CITY | occ_aligned_8_partial_only | 1,074,496,992 | 1,720,800 | 580,092,816 | 2.597 | 10.247 |
| W-CITY | cell_mask_partial_only | 1,083,111,408 | 10,335,216 | 588,707,232 | 2.618 | 10.329 |
| W-CITY | exposed_only_compaction | 1,048,672,128 | -24,104,064 | 554,267,952 | 2.535 | 10.001 |
| W-CITY | occ_aligned_8_all_payloads_after_n1a_marker_a | 496,125,424 | -576,650,768 | 1,721,248 | 1.199 | 4.731 |
| W-CITY | cell_mask_all_payloads_after_n1a_marker_a | 518,777,536 | -553,998,656 | 24,373,360 | 1.254 | 4.947 |
| W-CITY | occ_aligned_8_partial_only_after_n1a_marker_a | 496,124,976 | -576,651,216 | 1,720,800 | 1.199 | 4.731 |
| W-CITY | cell_mask_partial_only_after_n1a_marker_a | 504,739,392 | -568,036,800 | 10,335,216 | 1.220 | 4.814 |
| W-CITY | exposed_only_compaction_after_n1a_marker_a | 470,300,112 | -602,476,080 | -24,104,064 | 1.137 | 4.485 |
| W-TG-L | occ_aligned_8_all_payloads | 5,421,798,160 | 38,885,120 | 2,869,758,928 | 5.535 | 20.198 |
| W-TG-L | cell_mask_all_payloads | 5,558,545,072 | 175,632,032 | 3,006,505,840 | 5.674 | 20.707 |
| W-TG-L | occ_aligned_8_partial_only | 5,421,707,904 | 38,794,864 | 2,869,668,672 | 5.535 | 20.197 |
| W-TG-L | cell_mask_partial_only | 5,483,845,168 | 100,932,128 | 2,931,805,936 | 5.598 | 20.429 |
| W-TG-L | exposed_only_compaction | 5,215,408,672 | -167,504,368 | 2,663,369,440 | 5.324 | 19.429 |
| W-TG-L | occ_aligned_8_all_payloads_after_n1a_marker_a | 2,590,921,968 | -2,791,991,072 | 38,882,736 | 2.645 | 9.652 |
| W-TG-L | cell_mask_all_payloads_after_n1a_marker_a | 2,660,065,120 | -2,722,847,920 | 108,025,888 | 2.715 | 9.910 |
| W-TG-L | occ_aligned_8_partial_only_after_n1a_marker_a | 2,590,834,096 | -2,792,078,944 | 38,794,864 | 2.645 | 9.652 |
| W-TG-L | cell_mask_partial_only_after_n1a_marker_a | 2,652,971,360 | -2,729,941,680 | 100,932,128 | 2.708 | 9.883 |
| W-TG-L | exposed_only_compaction_after_n1a_marker_a | 2,384,561,088 | -2,998,351,952 | -167,478,144 | 2.434 | 8.883 |

### Table 9: walks that read a deferred brick (section `rays`)

| fixture | primary walks | sun walks | walks reading a deferred brick_ref (n1a / n1b / outside solid) | walks reading a deferred payload (n1a / n1b / outside solid) | examples |
|---|---|---|---|---|---|
| W-TG | 2,088,960 | 1,588,185 | 0 / 0 / 0 | 0 / 0 / 0 | 0 |
| W-RUB-M1 | 2,088,960 | 1,425,531 | 0 / 0 / 0 | 0 / 0 / 0 | 0 |
| W-CITY | 2,088,960 | 1,744,914 | 0 / 0 / 0 | 0 / 0 / 0 | 0 |
| W-TG-L | 2,088,960 | 1,611,108 | 0 / 0 / 0 | 0 / 0 / 0 | 0 |

### Table 10: losslessness by regeneration (section `regen`)

| fixture | sample stride (chunks) | chunks regenerated | N1a bricks compared | mismatches | storm: chunks regenerated | storm: bricks compared | storm: mismatches |
|---|---|---|---|---|---|---|---|
| W-TG | 61 | 223 | 84,413 | 0 | 3,538 | 176,687 | 0 |
| W-RUB-M1 | 61 | 223 | 84,413 | 0 | 3,505 | 175,050 | 0 |
| W-CITY | 61 | 516 | 179,027 | 0 | 2,140 | 125,586 | 0 |
| W-TG-L | 61 | 3,510 | 1,396,490 | 0 | 4,586 | 229,857 | 0 |

### Table 11: DS5 storm under deferral (sections `storm`, `storm-shared`, `worst`)

Deferred sets and bytes at storm start (after B-ID-1's blasts) and end:

| fixture | policy | deferred at start | deferred at end | R^A at start (B) | R^A at end (B) | R at start (B) | R at end (B) |
|---|---|---|---|---|---|---|---|
| W-TG | P1 | 5,128,399 | 5,000,250 | 177,009,360 | 171,280,688 | 350,021,488 | 338,683,616 |
| W-TG | P2 | 4,889,507 | 4,774,615 | 196,015,136 | 189,199,680 | 350,021,488 | 338,683,616 |
| W-TG | P3 | 4,889,507 | 4,749,579 | 196,015,136 | 190,012,336 | 350,021,488 | 338,683,616 |
| W-RUB-M1 | P1 | 5,126,708 | 4,999,756 | 182,639,744 | 176,772,192 | 355,608,080 | 344,188,368 |
| W-RUB-M1 | P2 | 4,887,806 | 4,774,096 | 201,635,856 | 194,687,568 | 355,608,080 | 344,188,368 |
| W-RUB-M1 | P3 | 4,887,806 | 4,749,263 | 201,635,856 | 195,493,248 | 355,608,080 | 344,188,368 |
| W-CITY | P1 | 10,755,034 | 10,659,729 | 494,461,616 | 494,077,008 | 1,072,719,472 | 1,066,976,384 |
| W-CITY | P2 | 10,252,784 | 10,163,194 | 533,193,040 | 532,369,744 | 1,072,719,472 | 1,066,976,384 |
| W-CITY | P3 | 10,252,784 | 10,153,692 | 533,193,040 | 532,782,608 | 1,072,719,472 | 1,066,976,384 |
| W-TG-L | P1 | 85,616,047 | 85,447,889 | 2,551,627,808 | 2,550,464,336 | 5,382,418,000 | 5,374,204,128 |
| W-TG-L | P2 | 81,740,658 | 81,588,185 | 2,853,951,456 | 2,851,485,088 | 5,382,418,000 | 5,374,204,128 |
| W-TG-L | P3 | 81,740,658 | 81,559,136 | 2,853,951,456 | 2,852,312,048 | 5,382,418,000 | 5,374,204,128 |

| fixture | policy | counter | sum | mean | p99 | max | max over 10 consecutive blasts |
|---|---|---|---|---|---|---|---|
| W-TG | P1 | admission_bound_bricks | 227,840 | 384.22 | 898 | 932 | 6,495 |
| W-TG | P1 | touched_bricks | 120,347 | 202.95 | 462 | 473 | 3,410 |
| W-TG | P1 | exposed_or_invariant_bricks | 7,802 | 13.16 | 38 | 43 | 232 |
| W-TG | P1 | un_deferred_bricks | 128,149 | 216.10 | 493 | 502 | 3,642 |
| W-TG | P1 | un_deferred_payload_bytes_pad16 | 5,609,200 | 9459.02 | 27,664 | 30,160 | 187,520 |
| W-TG | P1 | w1_extra_upload_bytes_pad16 | 313,264 | 528.27 | 1,728 | 2,144 | 11,104 |
| W-TG | P1 | regenerated_voxels | 65,612,288 | 110644.67 | 252,416 | 257,024 | 1,864,704 |
| W-TG | P1 | chunks_to_regenerate | 3,126 | 5.27 | 11 | 12 | 80 |
| W-TG | P2 | admission_bound_bricks | 208,284 | 351.24 | 892 | 932 | 6,355 |
| W-TG | P2 | touched_bricks | 107,760 | 181.72 | 462 | 473 | 3,302 |
| W-TG | P2 | exposed_or_invariant_bricks | 7,132 | 12.03 | 37 | 43 | 227 |
| W-TG | P2 | un_deferred_bricks | 114,892 | 193.75 | 493 | 502 | 3,529 |
| W-TG | P2 | un_deferred_payload_bytes_pad16 | 4,522,416 | 7626.33 | 20,560 | 24,208 | 144,208 |
| W-TG | P2 | w1_extra_upload_bytes_pad16 | 261,088 | 440.28 | 1,536 | 1,808 | 9,744 |
| W-TG | P2 | regenerated_voxels | 58,824,704 | 99198.49 | 252,416 | 257,024 | 1,806,848 |
| W-TG | P2 | chunks_to_regenerate | 2,717 | 4.58 | 11 | 12 | 74 |
| W-TG | P3 | admission_bound_bricks | 172,973 | 291.69 | 767 | 809 | 5,311 |
| W-TG | P3 | touched_bricks | 85,273 | 143.80 | 379 | 394 | 2,660 |
| W-TG | P3 | exposed_or_invariant_bricks | 54,655 | 92.17 | 245 | 264 | 1,719 |
| W-TG | P3 | un_deferred_bricks | 139,928 | 235.97 | 622 | 654 | 4,379 |
| W-TG | P3 | un_deferred_payload_bytes_pad16 | 5,335,072 | 8996.75 | 26,608 | 32,448 | 179,472 |
| W-TG | P3 | w1_extra_upload_bytes_pad16 | 1,928,624 | 3252.32 | 9,120 | 10,704 | 59,008 |
| W-TG | P3 | regenerated_voxels | 71,643,136 | 120814.73 | 318,464 | 334,848 | 2,242,048 |
| W-TG | P3 | chunks_to_regenerate | 3,110 | 5.24 | 12 | 14 | 87 |
| W-RUB-M1 | P1 | admission_bound_bricks | 225,449 | 380.18 | 898 | 932 | 6,461 |
| W-RUB-M1 | P1 | touched_bricks | 119,228 | 201.06 | 462 | 473 | 3,401 |
| W-RUB-M1 | P1 | exposed_or_invariant_bricks | 7,724 | 13.03 | 38 | 43 | 228 |
| W-RUB-M1 | P1 | un_deferred_bricks | 126,952 | 214.08 | 494 | 502 | 3,629 |
| W-RUB-M1 | P1 | un_deferred_payload_bytes_pad16 | 5,552,160 | 9362.83 | 27,664 | 30,160 | 185,840 |
| W-RUB-M1 | P1 | w1_extra_upload_bytes_pad16 | 310,768 | 524.06 | 1,728 | 2,144 | 11,104 |
| W-RUB-M1 | P1 | regenerated_voxels | 64,999,424 | 109611.17 | 252,928 | 257,024 | 1,858,048 |
| W-RUB-M1 | P1 | chunks_to_regenerate | 3,107 | 5.24 | 11 | 12 | 80 |
| W-RUB-M1 | P2 | admission_bound_bricks | 205,974 | 347.34 | 892 | 932 | 6,321 |
| W-RUB-M1 | P2 | touched_bricks | 106,638 | 179.83 | 462 | 473 | 3,293 |
| W-RUB-M1 | P2 | exposed_or_invariant_bricks | 7,072 | 11.93 | 37 | 43 | 223 |
| W-RUB-M1 | P2 | un_deferred_bricks | 113,710 | 191.75 | 494 | 502 | 3,516 |
| W-RUB-M1 | P2 | un_deferred_payload_bytes_pad16 | 4,471,424 | 7540.34 | 20,560 | 24,208 | 144,208 |
| W-RUB-M1 | P2 | w1_extra_upload_bytes_pad16 | 260,272 | 438.91 | 1,536 | 1,808 | 9,744 |
| W-RUB-M1 | P2 | regenerated_voxels | 58,219,520 | 98177.94 | 252,928 | 257,024 | 1,800,192 |
| W-RUB-M1 | P2 | chunks_to_regenerate | 2,701 | 4.55 | 11 | 12 | 74 |
| W-RUB-M1 | P3 | admission_bound_bricks | 170,960 | 288.30 | 774 | 809 | 5,258 |
| W-RUB-M1 | P3 | touched_bricks | 84,387 | 142.31 | 380 | 394 | 2,645 |
| W-RUB-M1 | P3 | exposed_or_invariant_bricks | 54,156 | 91.33 | 245 | 264 | 1,697 |
| W-RUB-M1 | P3 | un_deferred_bricks | 138,543 | 233.63 | 630 | 654 | 4,342 |
| W-RUB-M1 | P3 | un_deferred_payload_bytes_pad16 | 5,277,104 | 8898.99 | 26,608 | 32,448 | 179,472 |
| W-RUB-M1 | P3 | w1_extra_upload_bytes_pad16 | 1,913,840 | 3227.39 | 9,120 | 10,704 | 59,008 |
| W-RUB-M1 | P3 | regenerated_voxels | 70,934,016 | 119618.91 | 322,560 | 334,848 | 2,223,104 |
| W-RUB-M1 | P3 | chunks_to_regenerate | 3,080 | 5.19 | 12 | 14 | 85 |
| W-CITY | P1 | admission_bound_bricks | 161,424 | 324.80 | 642 | 677 | 6,061 |
| W-CITY | P1 | touched_bricks | 89,737 | 180.56 | 391 | 429 | 3,233 |
| W-CITY | P1 | exposed_or_invariant_bricks | 5,568 | 11.20 | 26 | 29 | 218 |
| W-CITY | P1 | un_deferred_bricks | 95,305 | 191.76 | 410 | 446 | 3,451 |
| W-CITY | P1 | un_deferred_payload_bytes_pad16 | 5,358,480 | 10781.65 | 25,504 | 26,416 | 230,528 |
| W-CITY | P1 | w1_extra_upload_bytes_pad16 | 247,360 | 497.71 | 1,488 | 1,840 | 11,632 |
| W-CITY | P1 | regenerated_voxels | 48,796,160 | 98181.41 | 209,920 | 228,352 | 1,766,912 |
| W-CITY | P1 | chunks_to_regenerate | 1,931 | 3.89 | 8 | 10 | 54 |
| W-CITY | P2 | admission_bound_bricks | 154,202 | 310.27 | 605 | 636 | 5,964 |
| W-CITY | P2 | touched_bricks | 84,253 | 169.52 | 370 | 400 | 2,961 |
| W-CITY | P2 | exposed_or_invariant_bricks | 5,337 | 10.74 | 25 | 28 | 212 |
| W-CITY | P2 | un_deferred_bricks | 89,590 | 180.26 | 389 | 416 | 3,169 |
| W-CITY | P2 | un_deferred_payload_bytes_pad16 | 4,919,792 | 9898.98 | 25,232 | 26,112 | 223,264 |
| W-CITY | P2 | w1_extra_upload_bytes_pad16 | 229,648 | 462.07 | 1,360 | 1,680 | 10,832 |
| W-CITY | P2 | regenerated_voxels | 45,870,080 | 92293.92 | 199,168 | 212,992 | 1,622,528 |
| W-CITY | P2 | chunks_to_regenerate | 1,887 | 3.80 | 6 | 7 | 52 |
| W-CITY | P3 | admission_bound_bricks | 122,854 | 247.19 | 605 | 605 | 5,928 |
| W-CITY | P3 | touched_bricks | 64,390 | 129.56 | 307 | 339 | 2,777 |
| W-CITY | P3 | exposed_or_invariant_bricks | 34,702 | 69.82 | 161 | 165 | 1,550 |
| W-CITY | P3 | un_deferred_bricks | 99,092 | 199.38 | 455 | 500 | 4,320 |
| W-CITY | P3 | un_deferred_payload_bytes_pad16 | 5,332,656 | 10729.69 | 32,960 | 34,432 | 298,112 |
| W-CITY | P3 | w1_extra_upload_bytes_pad16 | 1,572,960 | 3164.91 | 9,344 | 9,856 | 85,792 |
| W-CITY | P3 | regenerated_voxels | 50,735,104 | 102082.70 | 232,960 | 256,000 | 2,211,840 |
| W-CITY | P3 | chunks_to_regenerate | 2,016 | 4.06 | 7 | 9 | 60 |
| W-TG-L | P1 | admission_bound_bricks | 292,742 | 491.18 | 901 | 928 | 7,193 |
| W-TG-L | P1 | touched_bricks | 158,471 | 265.89 | 459 | 475 | 3,886 |
| W-TG-L | P1 | exposed_or_invariant_bricks | 9,687 | 16.25 | 37 | 43 | 243 |
| W-TG-L | P1 | un_deferred_bricks | 168,158 | 282.14 | 489 | 505 | 4,124 |
| W-TG-L | P1 | un_deferred_payload_bytes_pad16 | 7,050,400 | 11829.53 | 27,792 | 31,568 | 239,232 |
| W-TG-L | P1 | w1_extra_upload_bytes_pad16 | 361,504 | 606.55 | 1,648 | 2,464 | 11,696 |
| W-TG-L | P1 | regenerated_voxels | 86,096,896 | 144457.88 | 250,368 | 258,560 | 2,111,488 |
| W-TG-L | P1 | chunks_to_regenerate | 4,058 | 6.81 | 12 | 12 | 88 |
| W-TG-L | P2 | admission_bound_bricks | 272,109 | 456.56 | 901 | 928 | 7,059 |
| W-TG-L | P2 | touched_bricks | 143,410 | 240.62 | 459 | 475 | 3,812 |
| W-TG-L | P2 | exposed_or_invariant_bricks | 9,063 | 15.21 | 37 | 43 | 241 |
| W-TG-L | P2 | un_deferred_bricks | 152,473 | 255.83 | 487 | 505 | 4,049 |
| W-TG-L | P2 | un_deferred_payload_bytes_pad16 | 5,747,504 | 9643.46 | 20,336 | 24,304 | 171,696 |
| W-TG-L | P2 | w1_extra_upload_bytes_pad16 | 310,912 | 521.66 | 1,376 | 2,144 | 10,224 |
| W-TG-L | P2 | regenerated_voxels | 78,066,176 | 130983.52 | 249,344 | 258,560 | 2,073,088 |
| W-TG-L | P2 | chunks_to_regenerate | 3,722 | 6.24 | 12 | 12 | 84 |
| W-TG-L | P3 | admission_bound_bricks | 222,597 | 373.48 | 781 | 806 | 6,004 |
| W-TG-L | P3 | touched_bricks | 112,154 | 188.18 | 377 | 397 | 3,040 |
| W-TG-L | P3 | exposed_or_invariant_bricks | 69,368 | 116.39 | 249 | 255 | 1,891 |
| W-TG-L | P3 | un_deferred_bricks | 181,522 | 304.57 | 623 | 648 | 4,889 |
| W-TG-L | P3 | un_deferred_payload_bytes_pad16 | 6,574,464 | 11030.98 | 26,864 | 31,120 | 224,464 |
| W-TG-L | P3 | w1_extra_upload_bytes_pad16 | 2,263,616 | 3798.01 | 8,528 | 8,912 | 72,960 |
| W-TG-L | P3 | regenerated_voxels | 92,939,264 | 155938.36 | 318,976 | 331,776 | 2,503,168 |
| W-TG-L | P3 | chunks_to_regenerate | 4,099 | 6.88 | 12 | 14 | 97 |

The admission bound A against T and M, blast by blast (section `admission`; the per-blast
arrays hold the applied blasts):

| fixture | policy | blasts in arrays | blasts with T > A (must be 0) | blasts with M > A | max M - A | max M / A |
|---|---|---|---|---|---|---|
| W-TG | P1 | 593 | 0 | 1 | 1 | - |
| W-TG | P2 | 593 | 0 | 0 | 0 | - |
| W-TG | P3 | 593 | 0 | 33 | 30 | 31.000 |
| W-RUB-M1 | P1 | 593 | 0 | 1 | 1 | - |
| W-RUB-M1 | P2 | 593 | 0 | 0 | 0 | - |
| W-RUB-M1 | P3 | 593 | 0 | 33 | 30 | 31.000 |
| W-CITY | P1 | 497 | 0 | 0 | 0 | - |
| W-CITY | P2 | 497 | 0 | 0 | 0 | - |
| W-CITY | P3 | 497 | 0 | 83 | 41 | 2.333 |
| W-TG-L | P1 | 596 | 0 | 0 | 0 | - |
| W-TG-L | P2 | 596 | 0 | 0 | 0 | - |
| W-TG-L | P3 | 596 | 0 | 27 | 33 | 1.515 |

Per-blast counters that do not depend on the policy:

| fixture | counter | sum | mean | p99 | max | max over 10 consecutive blasts |
|---|---|---|---|---|---|---|
| W-TG | changed_bricks | 266,839 | 449.98 | 606 | 672 | 5,415 |
| W-TG | exposure_changed_bricks | 17,792 | 30.00 | 55 | 67 | 428 |
| W-TG | voxels_removed | 67,642,807 | 114068.81 | 186,370 | 187,321 | 1,562,060 |
| W-TG | ids_allocated_exposed_only | 78,698 | 132.71 | 311 | 318 | 2,223 |
| W-TG | cow_payload_bricks | 126,943 | 214.07 | 328 | 336 | 2,775 |
| W-TG | cow_upload_bytes_base | 13,022,736 | 21960.77 | 35,440 | 37,728 | 292,320 |
| W-TG | cow_upload_bytes_occ_aligned_8 | 13,244,064 | 22334.00 | 35,968 | 38,480 | 297,936 |
| W-TG | cow_upload_bytes_cell_mask | 13,515,200 | 22791.23 | 36,640 | 39,488 | 304,752 |
| W-TG | cow_brick_ref_patch_bytes | 507,772 | 856.28 | 1,312 | 1,344 | 11,100 |
| W-TG | shared_payloads_unshared | 50,020 | 84.35 | 206 | 262 | 1,403 |
| W-TG | dedup_bytes_lost | 4,494,656 | 7579.52 | 21,744 | 27,248 | 144,912 |
| W-RUB-M1 | changed_bricks | 266,744 | 449.82 | 606 | 672 | 5,440 |
| W-RUB-M1 | exposure_changed_bricks | 17,830 | 30.07 | 55 | 67 | 435 |
| W-RUB-M1 | voxels_removed | 67,421,236 | 113695.17 | 186,407 | 187,321 | 1,561,780 |
| W-RUB-M1 | ids_allocated_exposed_only | 77,961 | 131.47 | 311 | 318 | 2,210 |
| W-RUB-M1 | cow_payload_bricks | 126,765 | 213.77 | 327 | 332 | 2,777 |
| W-RUB-M1 | cow_upload_bytes_base | 13,002,336 | 21926.37 | 34,816 | 37,728 | 291,440 |
| W-RUB-M1 | cow_upload_bytes_occ_aligned_8 | 13,224,000 | 22300.17 | 35,504 | 38,480 | 297,040 |
| W-RUB-M1 | cow_upload_bytes_cell_mask | 13,495,504 | 22758.02 | 36,400 | 39,488 | 303,696 |
| W-RUB-M1 | cow_brick_ref_patch_bytes | 507,060 | 855.08 | 1,308 | 1,328 | 11,108 |
| W-RUB-M1 | shared_payloads_unshared | 51,252 | 86.43 | 215 | 271 | 1,484 |
| W-RUB-M1 | dedup_bytes_lost | 4,654,848 | 7849.66 | 22,848 | 28,304 | 155,680 |
| W-CITY | changed_bricks | 176,989 | 356.11 | 574 | 585 | 4,890 |
| W-CITY | exposure_changed_bricks | 9,981 | 20.08 | 38 | 51 | 300 |
| W-CITY | voxels_removed | 53,939,061 | 108529.30 | 183,054 | 185,759 | 1,585,497 |
| W-CITY | ids_allocated_exposed_only | 55,358 | 111.38 | 235 | 265 | 2,032 |
| W-CITY | cow_payload_bricks | 84,362 | 169.74 | 307 | 317 | 2,544 |
| W-CITY | cow_upload_bytes_base | 8,657,232 | 17418.98 | 31,120 | 34,528 | 267,456 |
| W-CITY | cow_upload_bytes_occ_aligned_8 | 8,790,224 | 17686.57 | 31,616 | 34,912 | 271,840 |
| W-CITY | cow_upload_bytes_cell_mask | 8,955,008 | 18018.12 | 32,016 | 35,632 | 277,232 |
| W-CITY | cow_brick_ref_patch_bytes | 337,448 | 678.97 | 1,228 | 1,268 | 10,176 |
| W-CITY | shared_payloads_unshared | 29,042 | 58.43 | 133 | 142 | 991 |
| W-CITY | dedup_bytes_lost | 2,452,432 | 4934.47 | 11,104 | 11,664 | 87,008 |
| W-TG-L | changed_bricks | 275,179 | 461.71 | 598 | 601 | 5,709 |
| W-TG-L | exposure_changed_bricks | 15,593 | 26.16 | 49 | 53 | 341 |
| W-TG-L | voxels_removed | 77,536,981 | 130095.61 | 186,604 | 187,321 | 1,682,064 |
| W-TG-L | ids_allocated_exposed_only | 101,876 | 170.93 | 308 | 315 | 2,530 |
| W-TG-L | cow_payload_bricks | 134,068 | 224.95 | 329 | 337 | 2,926 |
| W-TG-L | cow_upload_bytes_base | 13,364,704 | 22424.00 | 33,296 | 34,736 | 311,216 |
| W-TG-L | cow_upload_bytes_occ_aligned_8 | 13,550,048 | 22734.98 | 33,824 | 35,280 | 316,080 |
| W-TG-L | cow_upload_bytes_cell_mask | 13,789,408 | 23136.59 | 34,368 | 35,808 | 322,736 |
| W-TG-L | cow_brick_ref_patch_bytes | 536,272 | 899.79 | 1,316 | 1,348 | 11,704 |
| W-TG-L | shared_payloads_unshared | 44,048 | 73.91 | 162 | 175 | 1,156 |
| W-TG-L | dedup_bytes_lost | 3,535,488 | 5932.03 | 12,960 | 14,000 | 92,608 |

Worst blasts:

| fixture | policy | worst by | blast | tick | centre voxel | un-deferred bricks | un-deferred payload B (pad16) | touched | exposed or invariant | admission bound | chunks |
|---|---|---|---|---|---|---|---|---|---|---|---|
| W-TG | P1 | bytes | 21 | 2,000,126 | [1782, 128, 2457] | 370 | 30,160 | 348 | 22 | 585 | 6 |
| W-TG | P1 | bricks | 176 | 2,001,056 | [2487, 74, 2052] | 502 | 13,280 | 473 | 29 | 872 | 8 |
| W-TG | P2 | bytes | 597 | 2,003,582 | [1782, 124, 1875] | 329 | 24,208 | 315 | 14 | 581 | 4 |
| W-TG | P2 | bricks | 176 | 2,001,056 | [2487, 74, 2052] | 502 | 13,280 | 473 | 29 | 872 | 8 |
| W-TG | P3 | bytes | 21 | 2,000,126 | [1782, 128, 2457] | 415 | 32,448 | 262 | 153 | 479 | 6 |
| W-TG | P3 | bricks | 176 | 2,001,056 | [2487, 74, 2052] | 654 | 18,480 | 394 | 260 | 737 | 8 |
| W-RUB-M1 | P1 | bytes | 21 | 2,000,126 | [1782, 128, 2457] | 370 | 30,160 | 348 | 22 | 585 | 6 |
| W-RUB-M1 | P1 | bricks | 176 | 2,001,056 | [2487, 74, 2052] | 502 | 13,280 | 473 | 29 | 872 | 8 |
| W-RUB-M1 | P2 | bytes | 597 | 2,003,582 | [1782, 124, 1875] | 329 | 24,208 | 315 | 14 | 581 | 4 |
| W-RUB-M1 | P2 | bricks | 176 | 2,001,056 | [2487, 74, 2052] | 502 | 13,280 | 473 | 29 | 872 | 8 |
| W-RUB-M1 | P3 | bytes | 21 | 2,000,126 | [1782, 128, 2457] | 415 | 32,448 | 262 | 153 | 479 | 6 |
| W-RUB-M1 | P3 | bricks | 176 | 2,001,056 | [2487, 74, 2052] | 654 | 18,480 | 394 | 260 | 737 | 8 |
| W-CITY | P1 | bytes | 38 | 2,000,228 | [5436, 70, 5550] | 320 | 26,416 | 298 | 22 | 596 | 4 |
| W-CITY | P1 | bricks | 181 | 2,001,086 | [4871, 47, 4637] | 446 | 19,168 | 429 | 17 | 677 | 10 |
| W-CITY | P2 | bytes | 32 | 2,000,192 | [5108, 63, 5012] | 310 | 26,112 | 289 | 21 | 605 | 4 |
| W-CITY | P2 | bricks | 181 | 2,001,086 | [4871, 47, 4637] | 416 | 16,768 | 400 | 16 | 636 | 6 |
| W-CITY | P3 | bytes | 32 | 2,000,192 | [5108, 63, 5012] | 450 | 34,432 | 289 | 161 | 602 | 6 |
| W-CITY | P3 | bricks | 181 | 2,001,086 | [4871, 47, 4637] | 500 | 19,056 | 339 | 161 | 564 | 6 |
| W-TG-L | P1 | bytes | 78 | 2,000,468 | [8059, 161, 7879] | 359 | 31,568 | 346 | 13 | 587 | 8 |
| W-TG-L | P1 | bricks | 401 | 2,002,406 | [8506, 64, 8139] | 505 | 14,400 | 475 | 30 | 847 | 8 |
| W-TG-L | P2 | bytes | 78 | 2,000,468 | [8059, 161, 7879] | 269 | 24,304 | 262 | 7 | 478 | 8 |
| W-TG-L | P2 | bricks | 401 | 2,002,406 | [8506, 64, 8139] | 505 | 14,400 | 475 | 30 | 847 | 8 |
| W-TG-L | P3 | bytes | 78 | 2,000,468 | [8059, 161, 7879] | 409 | 31,120 | 262 | 147 | 477 | 8 |
| W-TG-L | P3 | bricks | 401 | 2,002,406 | [8506, 64, 8139] | 648 | 16,080 | 397 | 251 | 697 | 8 |

### Table 12: checks (section `checks`)

| fixture | region chunks | region checks | P1 vs N1a | P3 vs N1b | P2 not in N1a | P2 vs N1b(start) and P1 | visible pending (P1 / P2 / P3) | changed outside region | touched without content | verdict |
|---|---|---|---|---|---|---|---|---|---|---|
| W-TG | 3,872 | 6 | 0 | 0 | 0 | 0 | 0 / 0 / 0 | 0 | 0 | pass |
| W-RUB-M1 | 3,872 | 6 | 0 | 0 | 0 | 0 | 0 / 0 / 0 | 0 | 0 | pass |
| W-CITY | 7,744 | 6 | 0 | 0 | 0 | 0 | 0 / 0 / 0 | 0 | 0 | pass |
| W-TG-L | 7,744 | 6 | 0 | 0 | 0 | 0 | 0 / 0 / 0 | 0 | 0 | pass |

| fixture | modelled_blob_vs_serialised_mismatching_nodes | n1a_not_full_bricks | n1b_not_in_n1a_bricks | walks_reading_a_deferred_brick_ref_n1a | walks_reading_a_deferred_brick_ref_n1b | walks_reading_a_deferred_payload_n1a | walks_reading_a_deferred_payload_n1b | regeneration_sample_mismatches | storm_check_mismatches | whole_world_vs_rep_counts_mismatches |
|---|---|---|---|---|---|---|---|---|---|---|
| W-TG | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| W-RUB-M1 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| W-CITY | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |
| W-TG-L | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 |

## Observations for ADR 0027 (not decisions)

1. **The AABB admission bound does not cover the invariant policy.** A counts the deferred bricks
   overlapping the op's AABB; T ⊆ A on every blast (section `admission`), but P3's un-deferred set
   exceeds A in 27–83 blasts per fixture, by up to 41 bricks, and P1's once (W-TG and W-RUB-M1,
   one brick with A = 0). Exposure-changed bricks and the invariant's neighbours are face
   neighbours of changed bricks, which overlap the AABB, so a bound over the AABB dilated by one
   brick covers M by definition; that dilated count is not measured here.
2. **N1b keeps few duplicates.** On W-CITY the duplicate bricks and bytes saved are the same after
   N1a and after N1b (Table 6): every payload that N1b keeps and N1a defers is byte-unique there.
3. **Report 05's estimate of about 500 bricks per 1 m blast** [EST r05 N1] is near the measured
   per-blast maximum under P1 (446–505 bricks, radius 40 voxels = 1 m), not the mean
   (191.76–282.14); Table 11 has both for each policy.
4. **Exposed-only compaction after N1a** differs from its delta on R because N1a bricks with 5–8
   materials (4-bit indices, Table 3) have no exposed voxel, so the variant shortens them; the
   partial-only layout deltas are unchanged by N1a (it defers full bricks only).
5. **Memory.** The budget measurement holds per-chunk masks and sums, one dedup shard and the
   storm's region state; W-TG-L's process peaked at 6,770,462,720 B (`W-TG-L/summary.json`),
   against 7,975,792,640 B for the full stage C run (B-0007).
6. **Driver.** `tools/m1/stage-c.sh` truncates `OUT_DIR/verdicts.tsv` when it starts, so a second
   `--fixtures` invocation into the same directory drops the first one's verdict lines; they are
   kept here in `verdicts-run-1a.tsv` (copied from `run-1a.log`), and every `summary.json` holds
   its fixture's verdict.

## Not measured

- **Every timing.** The VM was loaded (above); generation, dedup, classification and upload times
  are not measured. Regeneration cost per brick stays [EST r05: 80 k bricks/s per core].
- **LOD 1–3 bytes** (brief §3.2 item 7, shell-only coarser levels): not measured; M1 stores LOD 0
  only. The coarser levels' bytes per column decide much of the tier budgets (brief §1.3 item 2).
- **GPU upload time, PCIe bandwidth and VRAM on real hardware:** this VM has no GPU (lavapipe
  only); only bytes are counted here.
- **Allocator overhead** of a real GPU pool allocator, and the cost of deciding the predicates at
  stream-in (needs `vx-world`, M2).
- **W-LIT and real content** (engine world generation, authored and built structures): W-LIT does
  not exist and fixture materials are provisional (ADR 0025 pending). Built content is not
  regenerable, so W2's RAM gain on it is 0 by construction.
- **Physics reads of deferred materials** (no structural solver until M4).

## Does not decide

This record decides nothing: ADR 0027 chooses the predicate, where it applies (W1 / W2 / W3), the
marker, dedup, the id policy, the layout candidates' bytes side and the ME-3 thresholds. B-0009's
ME-3 verdicts on R are unchanged.

## Raw data and filing

`results/0010-budget/<fixture>/`: `budget.json` (every counter, per-blast arrays, checks and the
verdict), `world.json` (generation) and `summary.json` (`"budget_complete": true` when no
parameter is reduced; peak RSS). `run-1a.log` (W-TG, W-RUB-M1) and `run-1b.log` (W-CITY, W-TG-L)
are the driver logs with the UTC time, the load average and `free -b` at start and end.
`verdicts.tsv` holds the second invocation's verdict lines (the driver truncates it when it
starts); `verdicts-run-1a.tsv` holds the first invocation's, copied from `run-1a.log`.
The ADR 0004 §9 fields `exit_status`, `stderr_tail` and `artifact_exists` were filled with
`tools/m1/stage-c-fill.py` from those logs: the driver runs under `set -euo pipefail` and went on
after every fixture (to the next one or to its final verdict summary), so each process exited with
status 0. No other byte of a record was changed.
