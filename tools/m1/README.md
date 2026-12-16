# tools/m1: M1 stage C harness

Stage C produces the remaining M1 exit-gate evidence: gate 2, B-ORACLE-1, B-AADF-1 (CPU),
B-REP-1, B-FMT-1 (M1 form) and B-ID-1 (M1 form). B-REP-LIT runs B-REP-1 on the W-LIT scenes
(published models voxelised at 2.5 cm, `vx_fixtures::lit`; record 0011).

* **Program:** `crates/vx-raycast/examples/m1_stage_c/` (example `m1_stage_c`). It is an
  example of vx-raycast because ADR 0003 allows vx-fixtures only as a dev-dependency, examples,
  benches or tools, and an example adds no workspace crate. `test = true`, so its tests run
  with `cargo test -p vx-raycast`.
* **One process per world:** it builds the world once, runs every measurement in one pass and
  writes one JSON record per measurement to `OUT/<world>/`, then `summary.json`.
* **Driver:** `tools/m1/stage-c.sh OUT_DIR` builds once in release, runs W-TG, W-RUB-M1,
  W-CITY and W-TG-L in sequence (W-CITY and W-TG-L under `flock "$STAGE_C_LOCK"`), prints a
  verdict per gate, and skips a fixture whose `summary.json` says `"complete": true`.
  `--fixtures "W-TG"` selects fixtures; `--icount` adds Valgrind instruction counts per mode;
  arguments after `--` go to the harness. **Set `STAGE_C_LOCK` to the big-fixture lock every
  other job on the machine uses** (the default, `${TMPDIR:-/tmp}/vx-big-fixture.lock`, only
  serialises this script's own runs); without `flock` the driver refuses to run W-CITY and
  W-TG-L (exit 2).
* **W-LIT worlds:** `--world W-LIT-FORT|W-LIT-CLIFF|W-LIT-FACADE` loads the scene from
  `$VX_W_LIT_DIR` (filled by `tools/m1/fetch-w-lit.sh DIR`, which downloads the six asset
  files and checks their pinned SHA-256; the harness checks size and SHA-256 again before it
  parses them) and uses the generic box views. `world.json` gains `w_lit` (files and SHA-256,
  material table, placement, shell and interior voxels). The driver runs them only when named
  in `--fixtures`, and exits 2 if `VX_W_LIT_DIR` is unset; their peak RSS is below 1 GB
  (record 0011), so they take no lock. No sub-boxes.
* **Small worlds:** `--world synthetic:tiny|hills` or a fixture sub-box
  `--world W-TG@x,y,z+sx,sy,sz` (chunks). These use four generic "box views" instead of the
  fixture views. `--only gate2,aadf,rep,fmt,id,ds5` runs a subset; a subset run never marks
  the world complete.
* **ADR 0027 budget counters:** `--only budget` (alone, and only when named: it replays
  B-ID-1's blasts and runs its own DS5 storm) writes `budget.json`; its `summary.json` says
  `"budget_complete": true` when no parameter is reduced. See "ADR 0027 budget counters" below.
* **Reduced parameters:** `--gate2-side` below 1024, `--adversarial` below 10,000,
  `--no-view-oracle`, an `--aadf-size` other than 960x544, `--ds5-blasts` below 600,
  `--budget-check-every` above 100 or `--budget-regen-stride` above 61 make a reduced run:
  every record lists them in `reduced_parameters`, `summary.json` is never `"complete": true`,
  and every pass prints as "pass (reduced parameters: not a gate result)".
  Seeds and `--workers` are not reductions.
* **No benchmark records here:** results go to `OUT_DIR`. The Run stage filed
  `docs/benchmarks/0007-*.md` (gate 2), `0008-*` (B-AADF-1) and `0009-*` (B-REP-1, B-FMT-1,
  B-ID-1) from `docs/benchmarks/results/0007-0009-m1-stage-c/`, and `0010-*` (ADR 0027 budget
  counters) from `docs/benchmarks/results/0010-budget/` (see "Filing" below).

## Record fields (ADR 0004)

Every record has `schema` (`vx-raycast/m1_stage_c/1`), `measurement`, `gate`,
`evidence_class` (ADR 0004 §1: class (a), counters), `world` (name, seed, extent, content hash,
views), `git` (commit, dirty flag that ignores `docs/benchmarks/results`), `date_start`,
`date_end`, `command`, `machine`, `toolchain`, `env` (1-minute load at start and end, steal,
scheduling), `timing`, `reduced_parameters`, `params`, `counters` and `verdicts`.
`exit_status`, `stderr_tail` and `artifact_exists` (ADR 0004 §9) are `null`: the record is
written before its process exits, and the Run stage fills them when it files the record.

`timing` holds wall and process CPU milliseconds of **one sample of one invocation**, so it is
never an ADR 0004 §5 wall-mode result (N ≥ 30 samples, P ≥ 5 invocations): its `status` says
"context" when the 1-minute load is ≤ 1.5 at both ends and "not measured" otherwise. All other
counters are deterministic and do not depend on load or worker count.

Shared passes have their own records, so no record's timing hides work done for another:
`world` (generation), `tracer_build` (C and A side structures) and `surface_pass` (surface
voxels and storage counts, used by B-REP-1, B-FMT-1 and B-ID-1; their records' timing excludes
it). `gate2_modes` and `b_oracle_1` time the same interleaved pass.

## Metric definitions and sources

### Gate 2 (`gate2_modes.json`) and B-ORACLE-1 (`b_oracle_1.json`)

* **View rays:** per view, a `PinholeCamera` of 1024 × 1024 = 2^20 pixels with a 90° × 90°
  field of view (the 960 × 544 images have a 90° horizontal field of view, so this frustum
  contains theirs), at the view's eye, yaw and pitch; `t_max = +∞`. The eye is split by
  `Ray::from_point`.
* **Adversarial rays:** `vx_raycast::adversarial_rays(extent, seed, N)` (default N = 10,000,
  seed 0x5EED0007), each with every value of `ADVERSARIAL_T_MAX` (10 values).
* **Equality:** per ray, modes T1, B, C and A against mode V: same Miss, or same hit voxel, face
  and bits of `t` (`VoxelHit`'s equality). **Verdict** (`gate2::gate2_verdict`): pass only with
  0 mismatches over all rays, at least one view, ≥ 2²⁰ rays per view, the adversarial set at
  all 10 `t_max` values with ≥ 10 rays (one per class), every mode compared and **no ray
  rejected by validation** (a rejected ray is compared in no mode). Views below 2²⁰ rays with
  nothing else wrong give "not a gate result (reduced parameters)", never "pass".
* **Oracle:** `compare_oracle_with` (guarded f64 oracle, tie ε = 2⁻²⁰·max(|t|, 1)) on the view
  rays and on the adversarial set at every `t_max`. Verdict: 0 untied mismatches.
* The comparison loop is generic over a `Caster`; unit tests plant faults through test-only
  wrappers: a wrong hit (the report names its mode and ray index), and every one-field fault
  (`t` one ulp off, `t`'s sign bit, face, voxel, hit → miss, miss → hit) in each of V, T1, B,
  C and A at rays in the first, a middle and the last (partial) block; each fails the verdict.

### B-AADF-1 steps (`b_aadf_1_steps.json`)

Source: SYNTHESIS §3.2, ADR 0020 Verification, `aadf_vs_masks` (`stats()`, sun rays).

* **Steps per ray** = `outer + inner` (`Steps::total`). Mean, p99 (index ⌊(n−1)·99/100⌋ of the
  sorted values) and max, per mode (V, T1, B, C, A).
* **Primary rays:** 960 × 544 per view at the view's vertical field of view.
* **Sun rays:** for each pixel whose mode V primary ray hits at `t`, origin
  `eye + dir·(t − 0.05)` (f64), direction `normalize(0.35, 0.8, 0.25)` rounded to f32 with
  `|d| ≤ 1` (recorded in `params.sun_dir_f32`), `t_max = +∞`. Pixels without a hit are idle
  lanes with 0 steps. Statistics over all lanes (the prototype's convention) and over cast rays.
* **eff lane-steps:** a SIMD32 wave is one 8 × 4 pixel tile (8 columns, 4 rows; 120 × 136
  tiles at 960 × 544), as in `aadf_vs_masks`. A wave costs 32 × its largest step count.
  `eff = Σ_waves 32·max / N` with N all lanes (idle ones included);
  `utilisation = Σ steps / Σ_waves 32·max`; `eff = mean / utilisation`.
* **Adversarial set:** `t_max = +∞`, waves of 32 consecutive rays in generator order; invalid
  rays are idle lanes; a last partial wave costs 32 × its max.
* The camera's right vector is `PinholeCamera`'s (−x at yaw 0); the prototypes' is mirrored. A
  mirror maps 8 × 4 tiles of a 960-wide image onto tiles, so the statistics are unchanged.

### B-AADF-1 DS5 repair (`b_aadf_1_ds5_repair.json`)

Source: report 07 §2.1 (DS5), ADR 0020 §5 and Verification.

* **Workload:** 600 sphere carves of radius 40 voxels (1 m), one apply each, at the topmost
  voxel of columns drawn with `Rng::new(seed, i, 0)` from the 1024 × 1024 square at the
  extent's centre. Carve-only: only the "became empty" rules run. The storm is the last
  measurement of a process, so it starts from the world as B-ID-1's blasts left it (up to 16
  carves), not from the fixture as built.
* **Mode B:** the `WorkMeter` of each apply (chunk AADF upkeep: SAT cells, entries recomputed,
  slab tests; edit counters). Sum, mean, p99 and max per blast.
* **Mode A:** the exact repair of `SectorAccel`, counted per blast: sector SAT cells updated,
  sector entries regrown (cap 31) and their slab tests; brick window SAT cells, brick entries
  regrown (cap 3) and their slab tests; cell masks recomputed; cell-mask rank array entries
  rewritten. The repaired structures must equal `SectorAccel::build` after the storm.
* Core-ms of the repair alone are not separated (the record's timing covers the whole storm and
  is a result only on an idle machine).

### B-REP-1 (`b_rep_1.json`)

Source: report 01 §4.1–4.2 (Table A), ACCEPTANCE ME-3, ADR 0005, ADR 0020 §3–§4 and §12.

* **Surface voxel**, exactly as Table A: an occupied voxel with at least one empty 6-neighbour;
  a neighbour outside the extent counts as empty (`proto-voxrep`'s `Grid::get` returns 0
  outside). The same as `VoxelWorld::stats().surface_voxels`. The variant with outside = solid
  is context.
* **Accounting T (Table A style):** Σ payload lengths (ADR 0020 §3) + 4 B per chunk of the
  extent + per Node chunk 8 + 64 + 64 + 4 B per non-empty brick (`proto-voxrep`'s B8P chunk
  overhead). **Accounting R (resident):** 8 B per chunk entry + Σ serialised node blobs.
* **B/surf** = bytes / surface voxels; **B/col** = bytes / (extent x · z voxel columns);
  bytes per m² = B/col × 1600; **B per brick**: mean payload per payload brick, and T and R per
  non-empty brick. Raw-mode bricks; distinct materials per brick in Table A's buckets.
* **Distinct materials per brick:** `distinct_materials_per_payload_brick` counts payload
  (mixed) bricks only, as Table A's palette-size row (`proto-voxrep` `palette_hist`);
  `distinct_materials_per_brick` adds inline uniform and Uniform-chunk bricks to bucket "1".
* **Hidden bricks** (`hidden_bricks`, `hidden_brick_share`): non-empty bricks (inline uniform
  and Uniform-chunk bricks included) without a surface voxel, over non-empty bricks (B-0009's
  hidden-brick share). **`palette_histogram_payload_bricks`**: payload bricks by their exact
  number of distinct materials (not bucketed).
* **Occupied columns** (W-LIT worlds only; `"not computed"` otherwise): `occupied_columns`
  gives the extent's voxel columns holding a non-empty voxel and T and R bytes per occupied
  column. The W-LIT scenes have no ground and do not cover their extent.
* **Verdicts:** T bytes per surface voxel ≤ 1.5 × Table A's "B8P palette, rank-compacted
  indices" (W-TG, W-RUB-M1, W-TG-L: terrain_grass 2.94; W-CITY: buildings 1.11; W-LIT-FORT and
  W-LIT-FACADE: buildings 1.11; W-LIT-CLIFF: terrain_grass 2.94, record 0011 says why); ME-3 on R:
  ≤ 3.0 B per surface voxel and ≤ 16 B per column. `table_a_1_5x` checks only the upper side;
  under ADR 0028 L52 the verdict is the two-sided reading (a ratio from 1 / 1.5 to 1.5: the `lit`
  table's "within 1.5x both ways") until the harness gets a two-sided field, and on the W-LIT
  scenes `me3_bytes_per_column` is context, not a pass (L54). `table_a_context` gives T's ratios
  to all four Table A scenes, per surface voxel and per column (context). Table A prints KiB per
  m² in parentheses (its heading says "KB per m²"; terrain 2.94 B × 5.33 surface voxels per
  column × 1,600 / 1,024 = 24.5), so its bytes per column are `table_a_kib_per_m2` × 1,024 /
  1,600 (`table_a_b_per_column`: 15.68, 7.23, 9.47, 12.99). The harness at commit `139ab9f` put
  the KiB value in `table_a_b_per_column` and divided by it (per-column ratios 1.5625× too low).
* **LOD 0 window** (SYNTHESIS §3.2 "VRAM at the LOD0 window"): the render LOD 0 window is a
  `LodPolicy` value (ADR 0007), so `lod0_window.render_lod0_ring` gives, per PROVISIONAL tier
  preset (LOW, MID, HIGH: R = 24, 45, 88 chunks) and per view eye, the R bytes of ring 0 of
  `ClipmapRings` (the cube [c0 − R, c0 + R]³ chunks around the eye's chunk) inside the extent,
  with `ring_inside_extent` (false: a lower bound), bytes per column and report 05 §4.6's VRAM
  LOD 0 estimate (56 / 225 / 901 MB, a different window geometry; compare bytes per column with
  its 9.47). `lod0_window.simulation_window` is context: ADR 0020 §12's default `SimWindow`
  (RAM residency; square, half-width 1,920 voxels = 96.025 m side, all heights;
  `chunk_intersects`) around the extent's centre column and each view's eye column.

### B-FMT-1, M1 form (`b_fmt_1.json`)

Source: ADR 0005 §5, c-gpu F1 and E5. Instructions per step are M3 (B-ISA).

* **Walks:** mode B re-implemented with a memory-read recorder (checked equal to
  `Tracer::trace(Mode::B)` in hits and steps on every primary and sun ray); the cell-mask aid
  as an extra level inside 4³ blocks, and as a replacement for the block level (mode A's
  in-brick loop). Every configuration's hit is checked against the base walk's, primary and sun.
* **Layouts:** base (ADR 0020), + 8 B cell mask after the payload header, + 4 B brick summary
  after the header, exposed-only compaction (64 B exposed mask + 16 B rank prefixes + indices of
  exposed voxels, chosen per brick only at index widths ≥ 4 bits and when smaller). The coverage
  byte fits the header's reserved bits 13–31: 0 B and an unchanged walk at LOD 0.
* **Format candidates** (ADR 0020 §3, c-gpu L3): `occ_aligned_8` (4 B pad after the header so
  `occ` starts at payload + 8: at payload + 4, 2 of the 8 `occ` words straddle a 32-byte sector)
  and `node_masks_interleaved` (`nonempty[w]`, `full[w]` adjacent). At LOD 0 `brick_summary_n5`
  has exactly `occ_aligned_8`'s layout and walk, so its LOD 0 bytes-per-ray delta is the
  alignment's, not the summary's (the summary acts only at far LOD, 02 N5).
* **Bytes per ray** (E5): distinct 32-byte sectors per 8 × 4 wave over a flat pool (entry table,
  then blobs in chunk order on 16-byte boundaries), × 32 / rays; hit shading excluded. Reads:
  entry; `nonempty` word; lower `nonempty` words (rank); `full` word; `brick_ref`; payload
  header; cell mask (aid); one `occ` word per 4³ block visited (in the walk where 2³ cells
  replace the block level: the `occ` word of each non-empty 2³ cell's block, which its voxel
  tests read). The base layout is checked against the real blobs.
* Storage deltas: pool bytes per layout (padding included), raw bytes per aid.

### B-ID-1, M1 form (`b_id_1.json`)

Source: ADR 0006 (B-ID-1), ADR 0020 Consequences, c-gpu F2.

* **Memory:** ids = non-empty bricks × 4 B (Node side arrays; a Uniform chunk's 512 ids from
  its entry's base); generations = 2 B × the observed id high-water mark (largest id + 1); ids in
  Uniform chunks and in their interior bricks (no surface voxel); ids held by unexposed bricks
  (an "ids only for exposed bricks" policy would save 6 B each).
* **History rejection, static camera:** per view up to four 1 m carves at the voxels seen by
  fixed pixels; mode B renders before and after; a pixel is rejected unless it misses both times
  or sees equal (id, generation). Generations are counted from `EditReport::changed` (the
  store's accessor is reserved for vx-epoch). Verdict: every rejected pixel sees, before or
  after, a brick within Chebyshev distance 1 of a changed brick; ids of unchanged bricks are
  stable. The whole-chunk scheme is context.
* **Deferred (GPU, M3):** reprojection under camera motion, VSRC tiles reset, upload bytes and
  allocator operations per frame. **Deferred (simulation, M4/M5):** c-gpu F2's sustained edit
  traces (fire at 15 Hz on 2,000 bricks, granular write-back at 30 Hz, fragment bake-back).
* **Check strength:** carves only remove voxels, so a pixel whose brick is unchanged sees the
  same voxel afterwards; with carve-only edits a rejected pixel's before-brick is a changed
  brick unless an id is unstable, and the allowed-area count holds by construction. The
  discriminating check here is `unstable_ids`; insert traces are needed to test the area rule.

### ADR 0027 budget counters (`budget.json`, `--only budget`)

Source: the ADR 0027 brief §3 (counters for the measure stage). Counters only (evidence class
(a)); module documentation in `budget.rs`, `budget_dedup.rs` and `budget_storm.rs`.

* **Predicates** per non-empty LOD-0 brick: N1a (no Table A surface voxel; outside the extent
  reads empty), N1b (full, and the six face-neighbour bricks inside the extent and full), and
  N1a with outside = solid (context: it defers the extent's walls, which the views see).
* **Accountings:** R (B-REP-1's: 8 B per entry + blob, checked against every serialised blob),
  marker A (deferred payloads dropped, `brick_ref` and id kept), marker B (a 64 B deferred mask;
  deferred bricks leave both arrays), exposed-only ids I2, and the layout candidates
  (`occ_aligned_8` +4 B, cell mask +8 B on every payload or partial bricks only,
  exposed-only compaction), each also after N1a with marker A. B-FMT-1's pool bytes equal
  these sums plus `round16(8 n) − 8 n` for n chunks.
* **Rows:** whole world; ring 0 of `ClipmapRings` per PROVISIONAL preset and view eye (B-0009's
  12 window rows); the default `SimWindow` around the extent centre and each eye (context).
* **Dedup (exact):** payload byte strings; XXH64 only shards and sorts, groups are runs of equal
  bytes; per row (pool scope) and per chunk (context); every payload, after N1a, after N1b.
* **Rays:** B-FMT-1's primary and sun walks (`fmt::walk_b`); walks that read a deferred brick's
  `brick_ref` or payload, per predicate (expected 0 for N1a and N1b).
* **Regeneration:** every 61st chunk (extent order) with an N1a brick is regenerated with
  `Fixture::chunk` and its N1a bricks compared byte for byte with the store.
* **Storm:** B-ID-1's blasts are replayed (same carves and ticks, no renders), then B-0008's
  DS5 storm; per blast and policy (P1 N1a with exposure lists, P2 N1b with the same lists,
  P3 N1b with the neighbour invariant): admission bound, touched, exposed or invariant,
  un-deferred bricks, their payload bytes, regenerated voxels and chunks; per blast: changed and
  exposure bricks, ids the exposed-only policy allocates, copy-on-write upload bytes,
  payloads un-shared and dedup bytes lost. Statistics: sum, mean, p99, max, the largest sum over
  10 consecutive blast indices, the worst blast, per-blast arrays. Every un-deferred brick is
  regenerated and compared; every 100 blasts and at the end the region's predicates are
  recomputed and compared with the deferred sets. The `WorkMeter` per blast is recorded for
  the identity with B-0008.
* **Verdict** ("budget consistency"): modelled blobs equal the serialised ones, N1a bricks are
  full, N1b ⊆ N1a, no walk reads an N1a or N1b deferred brick, regenerated bricks equal the
  stored ones, the storm's sets equal the recomputed predicates, the whole-world counts equal
  B-REP-1's (`rep::Counts`).

## Independent review

`review.rs` (tests only) recomputes, from the definitions and without the harness's code, the
surface voxels (both variants), chunk and brick kinds, payload lengths, T, R, B/surf, B/col,
both material histograms, unexposed bricks, ids, the aid pools and exposed-only deltas (on a
synthetic world with every brick kind, tiny, hills and W-TG sub-boxes: one in debug, three in
release), and the per-pixel primary and sun steps of every mode (its own f32 mode V stepper),
mean, p99, max, util and eff for whole views (synthetic and a W-TG sub-box), and compares them
with the harness.

`budget_ref.rs` (tests only) does the same for the budget counters: from a dense copy of the
content it recomputes the surface voxels, N1a, N1b, every byte accounting (bricks re-encoded
with `vx_voxel::encode_brick`), rows by membership, dedup with a `BTreeMap` over byte strings
(the harness is also run with a constant and a length hash), the ray reads (zero, and non-zero
with every brick marked deferred), and a reduced storm on the dense array with each carve
applied by shape membership (every per-blast counter, the sets and bytes after the storm).
Hand-made worlds check sets and bytes by hand (one hole in a full checkerboard; full bricks
under a partial brick and at the walls; a one-brick carve exposing six neighbours), and planted
faults (four classification faults, a storm that ignores the exposure lists) must be detected.

`budget_review.rs` (tests only; the second agent's review of B-0010, AGENTS.md rule 8) shares
no code with `budget.rs`, `budget_dedup.rs`, `budget_storm.rs` or `budget_ref.rs`: plain loops
over a dense copy of the grid recompute every counter from its definition and compare it with
the `budget.json` that `budget::run` writes (not with the harness's structs). It covers the N2
order (against ADR 0020 §2's formula), ADR 0020 §3's payload length per brick (checked against
`encode_brick`), chunk kinds, R, R^A, R^B, R^I, the ten layouts, every row's membership (rings
from `ClipmapRings`, windows from `SimWindow::DEFAULT`), exact dedup per configuration with a
`BTreeSet` of byte strings, the walk counts (its own `Tracer` walks), the regeneration sample,
and the whole storm replayed on the dense grid: its own blast columns and carves, the AABB
bound, exposure per ADR 0020 §8, T, X, I, M and every per-policy and shared counter blast by
blast, its statistics, and the content after the storm. Worlds: `synthetic:tiny` (8 blasts in
debug, 150 in release, and 8 more with a length-only hash), `synthetic:hills`, three W-TG
sub-boxes (one at the extent corner) and one sub-box of each other fixture (release). Each test
fails if its worlds left a counter class unexercised (no N1a payload, no duplicate, no M or
X/I under some policy). `tools/m1/budget-mutants.py` plants nine faults in the harness, one at
a time (a wrong N1a or N1b rule, R^B or marker B bytes, compaction, the P3 invariant, the
admission bound, hash-only dedup, the id count), runs the budget tests in release and prints
which tests failed; it exits 1 if a fault is not caught.

### Instruction counts (`icount.json`, `--icount`)

`valgrind --tool=cachegrind --cache-sim=no` on `--icount-mode M --icount-rays 20000` minus the
same with 0 rays, on synthetic:hills: instructions per ray and per step, per mode. Context only.

## Filing (Run stage)

The records B-0007 (gate 2, B-ORACLE-1), B-0008 (B-AADF-1) and B-0009 (B-REP-1, B-FMT-1,
B-ID-1) were filed from one run of the driver into
`docs/benchmarks/results/0007-0009-m1-stage-c/`. Standard-library Python scripts do the filing
and review work, so that it can be repeated:

* **`tools/m1/stage-c-fill.py FIXTURE_DIR LOG EXIT_STATUS NOTE`** fills the ADR 0004 §9 fields
  the harness leaves `null`: `exit_status` (the process's exit status, or `null` if it was not
  observed), `stderr_tail` (the process's `m1_stage_c: <world>:` lines from the driver's log;
  apart from a usage error or a panic, which stop the driver, the harness writes nothing else
  to stderr) and `artifact_exists` (`true`), and replaces `provenance_note`. It changes only
  those four lines of each record and checks that the result still parses. The driver runs
  under `set -euo pipefail`, so a non-zero exit of a fixture's `| tee` pipeline stops it: a
  fixture after which the driver went on (to the next fixture, the instruction counts or its
  final "stage-c: verdicts" summary) exited with status 0.
* **`tools/m1/stage-c-tables.py RESULTS_DIR SECTION`** prints the records' Markdown tables
  from the raw JSON (sections: `env`, `gate2`, `adversarial`, `oracle`, `aadf-primary`,
  `aadf-sun`, `aadf-pooled`, `aadf-adversarial`, `aadf-reference`, `ds5`, `icount`, `rep`,
  `rep-materials`, `window`, `fmt`, `fmt-delta`, `fmt-storage`, `id`, and `lit` for the W-LIT
  scenes: provenance, material tables, voxelisation, hidden bricks, occupied columns, the judged
  Table A ratio read both ways (c-skep M2's "differ by more than 1.5×"), palette histogram). `env`
  skips records a `--only` run did not write. Every number it prints
  is a recorded counter or arithmetic on recorded counters (ratios, differences, sums), and the
  two prototype reference tables it prints beside them (SYNTHESIS §2.1's O1 table and report
  02 §4.2's T1 column) are copied from those documents.
* **`tools/m1/stage-c-compare.py RUN_A_DIR RUN_B_DIR FIXTURE`** compares two runs' records leaf
  by leaf (`world`, `params`, `counters`, `verdicts`, `reduced_parameters`; provenance, timing
  and environment fields are skipped) and prints every leaf that differs: the reproducibility
  check between runs.
* **`tools/m1/budget-tables.py RESULTS_DIR SECTION [B0009_DIR]`** prints the ADR 0027 budget
  record's tables (B-0010) from `budget.json`, `world.json` and `summary.json`, with the
  identities against B-0008's and B-0009's raw records in `B0009_DIR` (default
  `docs/benchmarks/results/0007-0009-m1-stage-c`); the sections are listed in its header. Every
  number it prints is a recorded counter or arithmetic on recorded counters.
* **`tools/m1/budget-mutants.py [M1 ...] [--logs DIR]`** plants the budget harness's nine
  review faults one at a time and reports which tests catch each (see "Independent review").
* **`python3 -I tools/m1/adr0027-derive.py [RESULTS_DIR] [SECTION ...]`** prints every
  [DERIVED ADR 0027] number of ADR 0027 from B-0010's `budget.json` records (default
  `docs/benchmarks/results/0010-budget`); the sections are listed in its header. Standard library
  only; each constant names its source, and the script asserts ring radii, window sizes, each
  ring row's chunk layers (whole, equal to the extent's height, and with the ring's layers below
  and above the extent summing to 2R + 1), that b0 (`B0_ALLOC`, and revision 3's
  `B0_ALLOC_REV3`), ME-3a (ii)'s whole-fixture limit (`WHOLE_ALLOC`) and the window allocation
  follow ADR 0027 Decision 10's rule (largest value plus at least 0.1 B, rounded up to 0.5 B),
  that the worst row it names is the first of the rows tied with it exactly (rational
  arithmetic), and that the pool split sums to the pool. Section `review` prints the sections that
  hold the independent reviews' figures (`ring`, `ids`, `deep`, `annular`, `vista`, `edges`).
* **Two invocations into one `OUT_DIR`:** `stage-c.sh` truncates `OUT_DIR/verdicts.tsv` when it
  starts, so a second `--fixtures` invocation drops the first one's verdict lines; keep them
  from the driver's log (B-0010 did: `verdicts-run-1a.tsv`). Each `summary.json` holds its
  fixture's verdicts either way.

## W-LIT (B-REP-LIT, record 0011)

* **`tools/m1/fetch-w-lit.sh DIR`** downloads the W-LIT assets (three Poly Haven glTF 1k files
  and their `.bin` buffers; geometry only, no textures) into `DIR/<asset>/` with
  `curl -A 'vx-research-client'` (HTTPS only) and checks each file's pinned size and SHA-256
  (the same pins as `crates/vx-fixtures/src/lit.rs`; a unit test there compares the two lists).
  Fail closed: a download that does not match is deleted and the script exits 1; a present file
  that does not match is reported and left alone. The assets are not in the repository.
* **`python3 -I tools/m1/w-lit-planes.py DIR`** (diagnostic for record 0011): per scene, the
  triangle area in an axis-aligned plane exactly on a voxel face after placement, where the
  closed-box voxel rule makes a zero-thickness plane 2 voxels thick.
* **`python3 -I tools/m1/w-lit-oracle.py DIR SCENE MODE ...`** (review of record 0011; standard
  library only): `reader` is a second glTF reader (counts, bounds, placement and the SHA-256 of
  the voxel-space triangles, which `vx-fixtures`'s example `w_lit_review` prints for the Rust
  reader); `closed` counts closed pieces and boundary edges; `boxes FILE` picks 24-voxel
  sub-boxes; `check FILE DUMPDIR SUMMARY` decides the voxel rule exactly (rational clipping of
  each triangle against each closed cube) and compares it with the dumps
  `w_lit_review SCENE --boxes FILE --out DUMPDIR` wrote (SUMMARY is that run's JSON).
  `w-lit-oracle.py file GLTF` prints any one-buffer glTF file's world-space triangles (f64 bits)
  for `crates/vx-fixtures/tests/gltf_crosscheck.rs`, which compares them bit for bit with the
  Rust reader on the hand-made test files (rotation, scale, matrix and stride paths, which the
  W-LIT files do not use). Its matrix product sums left to right as the Rust reader documents;
  an earlier version used Python's `sum()`, which since Python 3.12 compensates (Neumaier) and
  rounds differently once three or more terms are non-zero (not the case in the W-LIT files,
  whose `reader` outputs are unchanged).
* **`python3 -I tools/m1/w-lit-offset.py DIR`** (review of record 0011, finding F5; standard
  library only) prints the placement-offset table from `fixture_stats <scene> --offset O,O,O
  --surface` outputs named `fixture_stats-<scene>-offset<O>.json` (O = 0 and 0.5): counts,
  surface voxels, and accountings T and R per surface voxel as the Stage C harness computes
  them. `tools/m1/w-lit-planes.py DIR 0.5` gives the face-plane area at offset ½.
* Run: `VX_W_LIT_DIR=DIR tools/m1/stage-c.sh OUT --fixtures "W-LIT-FORT W-LIT-CLIFF
  W-LIT-FACADE" -- --only rep,fmt`, then `tools/m1/stage-c-tables.py OUT lit` (and `rep`,
  `rep-materials`, `fmt`, `env`).
