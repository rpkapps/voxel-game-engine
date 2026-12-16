# tools/m1: M1 stage C harness

Stage C produces the remaining M1 exit-gate evidence: gate 2, B-ORACLE-1, B-AADF-1 (CPU),
B-REP-1, B-FMT-1 (M1 form) and B-ID-1 (M1 form). B-REP-LIT is out of scope: its fixture W-LIT
does not exist.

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
  arguments after `--` go to the harness.
* **Small worlds:** `--world synthetic:tiny|hills` or a fixture sub-box
  `--world W-TG@x,y,z+sx,sy,sz` (chunks). These use four generic "box views" instead of the
  fixture views. `--only gate2,aadf,rep,fmt,id,ds5` runs a subset; a subset run never marks
  the world complete.
* **No benchmark records here:** results go to `OUT_DIR`. The Run stage files
  `docs/benchmarks/0007-*.md` (gate 2), `0008-*` (B-AADF-1) and `0009-*` (B-REP-1, B-FMT-1,
  B-ID-1) after review.

## Record fields (ADR 0004)

Every record has `schema` (`vx-raycast/m1_stage_c/1`), `measurement`, `gate`, `world` (name,
seed, extent, content hash, views), `git` (commit, dirty flag that ignores
`docs/benchmarks/results`), `date_start`, `date_end`, `command`, `machine`, `toolchain`,
`env` (1-minute load at start and end, steal, scheduling), `timing`, `params`, `counters`,
`verdicts` and `exit_status`.

`timing` holds wall and process CPU milliseconds. It is a **result only if the 1-minute load is
≤ 1.5 at both ends** (ADR 0004); otherwise its `status` says "not measured" and the numbers are
context. All other counters are deterministic and do not depend on load or worker count.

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
  and bits of `t` (`VoxelHit`'s equality). Verdict: 0 mismatches over all rays.
* **Oracle:** `compare_oracle_with` (guarded f64 oracle, tie ε = 2⁻²⁰·max(|t|, 1)) on the view
  rays and on the adversarial set at every `t_max`. Verdict: 0 untied mismatches.
* The comparison loop is generic over a `Caster`; a unit test plants a wrong hit through a
  test-only wrapper and checks that the report names its mode and ray index.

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
  extent's centre. Carve-only: only the "became empty" rules run.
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
* **Verdicts:** T bytes per surface voxel ≤ 1.5 × Table A's "B8P palette, rank-compacted
  indices" (W-TG, W-RUB-M1, W-TG-L: terrain_grass 2.94; W-CITY: buildings 1.11); ME-3 on R:
  ≤ 3.0 B per surface voxel and ≤ 16 B per column.
* **LOD 0 window:** R bytes of the chunks inside ADR 0020 §12's default `SimWindow` (square,
  half-width 1,920 voxels = 96.025 m side, all heights; `chunk_intersects`) around the extent's
  centre column and each view's eye column.

### B-FMT-1, M1 form (`b_fmt_1.json`)

Source: ADR 0005 §5, c-gpu F1 and E5. Instructions per step are M3 (B-ISA).

* **Walks:** mode B re-implemented with a memory-read recorder (checked equal to
  `Tracer::trace(Mode::B)` in hits and steps on every ray); the cell-mask aid as an extra level
  inside 4³ blocks, and as a replacement for the block level (mode A's in-brick loop).
* **Layouts:** base (ADR 0020), + 8 B cell mask after the payload header, + 4 B brick summary
  after the header, exposed-only compaction (64 B exposed mask + 16 B rank prefixes + indices of
  exposed voxels, chosen per brick only at index widths ≥ 4 bits and when smaller). The coverage
  byte fits the header's reserved bits 13–31: 0 B and an unchanged walk at LOD 0.
* **Bytes per ray** (E5): distinct 32-byte sectors per 8 × 4 wave over a flat pool (entry table,
  then blobs in chunk order on 16-byte boundaries), × 32 / rays; hit shading excluded. Reads:
  entry; `nonempty` word; lower `nonempty` words (rank); `full` word; `brick_ref`; payload
  header; cell mask (aid); one `occ` word per 4³ block visited. The base layout is checked
  against the real blobs.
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
  allocator operations per frame.

### Instruction counts (`icount.json`, `--icount`)

`valgrind --tool=cachegrind --cache-sim=no` on `--icount-mode M --icount-rays 20000` minus the
same with 0 rays, on synthetic:hills: instructions per ray and per step, per mode. Context only.
