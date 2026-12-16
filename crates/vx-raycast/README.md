# vx-raycast

The CPU twin of voxel traversal: **ADR 0020 revision 5, §11** (with ADR 0002 §5, ADR 0008 and
ADR 0011 §3). It is the specification the GPU kernel `vx_trace` (M3) must reproduce, the
reference for every accelerated traversal mode, and the harness that compares them.

* Layer L1 (ADR 0003 as amended by ADR 0026 L50). Dependencies: `vx-core` (L0), `vx-voxel` (the
  read-only `VoxelGridView`) and `vx-jobs` (parallel comparisons), intra-layer edges that ADR
  0019 L3 allows when acyclic and listed in `docs/ARCHITECTURE.md`. Dev-dependencies, for the
  benchmark, the stage C harness and the debug preview only: `vx-bench` and `vx-fixtures` (L3
  test support), `vx-lod`, and `vx-image` (L0, the preview's PNG output). No third-party crate of
  its own; no dependency on GPU crates.
* Class F kernel (ADR 0002 §5): normative f32 arithmetic, no `mul_add`, no reassociation, no
  epsilons, no step caps. Everything else is integer.
* `#![forbid(unsafe_code)]`; every public item has a doc comment. Deterministic: results never
  depend on worker count or schedule (tested).

## Contract summary (ADR 0020 §11)

| Item | Rule | Code |
|---|---|---|
| Ray | `Ray { cell: IVec3, frac: Vec3, dir: Vec3 }`, origin `cell + frac`, point `origin + t·dir` | `ray::Ray` (`Ray::from_point` splits an f64 point) |
| Query | `cast(ray, t_max)`, `t_max` a non-negative f32, may be +∞ | `modes::cast` (mode B), `Tracer::cast(mode, ..)` |
| Validation (by value, before any flush) | `frac` finite, in [0, 1) (−0.0 is 0, a negative subnormal is rejected, 1.0 is rejected); `dir` finite, \|d\| ≤ 1; `t_max` not NaN, not < 0 (−0.0 accepted); `cell[a]` in [lo − 2²³, hi + 2²³] | `PreparedRay::new` → `CastError::{FracNotFinite, FracNegative, FracNotBelowOne, DirNotFinite, DirTooLarge, TMaxNaN, TMaxNegative, CellOutOfRange}`, checked in this order: frac x, y, z; dir x, y, z; t_max; cell x, y, z |
| Flush | after validation, subnormal `frac` and `dir` components become +0.0 (so a negative subnormal direction guards to +1e-8) | `PreparedRay::new` |
| Arithmetic | `guard`, `inv = 1/guard(d)`, `step`, `cross(a, n) = ((n − cell[a]) as f32 − frac[a]) · inv[a]` (`n − cell` exact in i64), `bound`, `argmin` with ties X < Y < Z | `ray::{guard, argmin}`, `PreparedRay::{cross, bound, face}` |
| Hit | `VoxelHit { voxel, face, t }`, `face = 2a + (step[a] < 0)`, `FACE_NONE = 0xFF` in the start voxel, `t = canon(t_entry)` (−0.0 → +0.0). Equality compares the bits of `t` | `ray::VoxelHit`, `ray::canon` |
| Mode V | the canonical sequence: one voxel per step; hit if inside, `t_entry ≤ t_max` and non-empty; Miss as soon as `t_entry > t_max` or outside and stepping away | `canonical::trace_v` |
| Skips | exit boundaries of an empty box, `argmin`, the other axes moved by the **lexicographic** count of crossings before `(t*, a*)` (a floor estimate corrected with `cross`), counting stops at the first boundary leaving the extent (Miss) | `skip::{skip_box, advance_to, count_before, leave_limit}` |
| Entry | an origin outside (up to 2²³ voxels away) enters at the lexicographically last entering event; the other axes by the same count | `skip::enter` |
| Modes | T1, B, C, A must equal V exactly | `modes::{Mode, Tracer}` |
| Oracle | guarded f64 trace, ε = 2⁻²⁰·max(\|t\|, 1); a ray is tied if any decision up to the stopping one is tied | `oracle::{oracle, oracle_prepared, OracleOutcome}` |

### Modes

| Mode | What it skips | Side structure |
|---|---|---|
| V | nothing (the reference) | none |
| T1 | empty bricks as 8³ boxes (Empty chunks and empty bricks of Nodes); mixed bricks voxel by voxel | none |
| B (default) | Empty chunks by their entry's AADF box (ADR 0020 §5 nibbles +x, −x, +y, −y, +z, −z); in a Node an empty 32³ group (a zero word of `nonempty_brick_mask`), an empty brick, an empty 4³ block (a zero word of the payload's `occ`) | none (the AADF lives in the entry) |
| C | as B, with the chunk Chebyshev cube (radius ≤ 15, clipped to the extent) instead of the AADF box | `side::ChunkCubes` |
| A | an empty 32³ sector by its sector AADF (6 × 5 bits, cap 31); in an occupied sector an empty brick by its brick AADF (6 × 2 bits, cap 3, clamped to the sector); a mixed brick by 2³ cells (a 4³ cell mask per brick), then voxels | `side::SectorAccel` |

Uniform chunks, full bricks and inline-uniform bricks are hits at the current voxel. Every
skip box is clipped to the extent, and every box is known to be empty, so each skip lands on
exactly the voxel, `t_entry` and face of mode V at the same event.

C and A side structures are built deterministically from the view (`Tracer::new` /
`Tracer::with_modes`); the A and C builds port `aadf_vs_masks` (`aadf_build`, `ccheb`). **In M1
they are rebuilt, not maintained**: a `Tracer` borrows its view immutably, so it cannot outlive
an edit; build a new one after editing.

Chunk entries of kind 3 ("not resident", never produced in M1) are an **opaque stop**: the cast
returns `None` in every mode, and the side structures count such chunks as occupied.
`// STUB:` M2 (`vx-world`) defines the result such a stop returns (ADR 0020 §4).

## API

```rust
use vx_raycast::{cast, Mode, Ray, Tracer, VoxelHit};
let hit: Option<VoxelHit> = cast(&world, &ray, t_max)?;          // mode B, no side structure
let tracer = Tracer::new(&world);                                // every mode (builds C and A)
let traced = tracer.cast_counted(Mode::A, &ray, t_max)?;         // hit + step counters
let reference = vx_raycast::cast_reference(&world, &ray, t_max)?; // mode V
let oracle = vx_raycast::oracle(&world, &ray, t_max)?;           // guarded f64 oracle
let report = vx_raycast::compare_modes(&world, &rays, t_max);    // every mode vs V
let report = vx_raycast::compare_oracle(&world, &rays, t_max);   // V vs the oracle
let rays = vx_raycast::adversarial_rays(&extent, seed, count);   // ADR 0002 §5 set
let rays = vx_raycast::PinholeCamera { /* .. */ }.rays();        // one ray per pixel
```

| module | main items |
|---|---|
| `ray` | `Ray`, `VoxelHit`, `FACE_NONE`, `CastError`, `PreparedRay`, `Bounds`, `guard`, `argmin`, `canon`, `event_before`, `GUARD`, `MAX_CELL_OUTSIDE`, `FRAC_MAX` |
| `canonical` | `trace_v` (mode V), `Steps`, `Traced`, `Occupancy`, `occupancy` |
| `skip` | `advance_to`, `count_before`, `leave_limit`, `skip_box`, `step1`, `enter`, `Entry`, `Advance` |
| `modes` | `Mode`, `Tracer` (`new`, `with_modes`, `prepare`, `cast`, `cast_counted`, `trace`), `cast`, `cast_reference` |
| `side` | `ChunkCubes`, `SectorAccel`, `greedy_aadf`, `cell_mask_of`, `unpack`, caps |
| `oracle` | `oracle`, `oracle_prepared`, `OracleOutcome`, `ORACLE_EPS`, `tie_eps` |
| `rays` | `adversarial_ray(s)`, `ADVERSARIAL_T_MAX`, `ADVERSARIAL_CLASSES`, `PinholeCamera` |
| `compare` | `compare_modes(_with)`, `ModeReport`, `ModeStats`, `StepStats` (mean, p99, max), `Mismatch`; `compare_oracle(_with)`, `OracleReport`, `OracleMismatch` |

`compare_*` split the rays into blocks of 1024 on a `vx_jobs::JobSystem`, each block a pure
function of its rays, combined in block order: a report is the same for every worker count and
schedule.

### Ray generators

* **Adversarial** (`adversarial_ray(extent, seed, i)`, class `i % 10`): integer and
  half-integer origins with axis-aligned and 45° directions; `frac` ±0.0, a positive subnormal
  (valid, flushed to +0.0), 0.5, 0.25 and near 1;
  origins on chunk, brick and extent boundaries; random origins and directions with special
  components (±0.0, ±smallest subnormal, ±`f32::MIN_POSITIVE`, ±1e-30, ±1e-9, ±5e-9, the
  largest f32 below 1e-8 and 1e-8 itself); origins outside the extent on 1–3 axes up to 2²³
  voxels away (2²³ exactly included), aimed at the extent or away. Run each set with every
  value of `ADVERSARIAL_T_MAX`: 0, −0.0, the smallest subnormal, 0.5, 1, 7.5, 64, 1500,
  `f32::MAX`, +∞. Counter-based RNG (`vx_core::Rng`), so any ray can be regenerated alone.
* **Pinhole camera** (`PinholeCamera { eye_cell, eye_frac, yaw, pitch, vfov, width, height }`):
  right-handed, y up, yaw 0 looking along +z. Directions are normalised in f64 with
  `vx_core::dmath` transcendentals, rounded to f32 and shrunk by one ulp at a time until
  |dir|² ≤ 1, so every ray of a 1024 × 1024 view is valid.

## Step counting convention

`Steps { outer, inner }` per cast, as in the prototypes (`trace_bench`, `aadf_vs_masks`), whose
"steps" is `outer + inner` (`Steps::total`):

* **outer**: iterations of the top-level loop. Mode V: one per voxel visited, inside or outside
  the extent, including the voxel at which it sees that it leaves (an empty one-chunk world
  crossed along +x: 65). Other modes: one per look-up at chunk, sector, 32³-group or brick level
  that ends in a hit, in a skip of an empty box at that level, or in a descent into a brick.
* **inner**: iterations of the in-brick loops: one per 4³ block (B, C) or 2³ cell (A) visited,
  one per voxel tested, and one for the iteration that finds that the ray has left the current
  group (the prototypes increment before the range check). 0 in mode V.
* Entry from outside the extent is not counted (the prototypes clip the ray to the world box
  before their loop); a ray that never enters has 0 steps in T1, B, C and A.

`tests/hand_cases.rs` pins the counts on small cases, e.g. one solid voxel at (10, 5, 5) and a
ray along +x from (0.5, 5.5, 5.5): V (11, 0), T1 (2, 3), B (2, 4), C (2, 4), A (2, 3).

## Tests (what each proves)

| test | proves |
|---|---|
| unit tests (`src/`) | `guard` on literal cases (±0, ±subnormal, around 1e-8, NaN); `argmin` is the lexicographic minimum of (t, axis) on every combination of 5 values; `canon`; `FRAC_MAX`; `from_point`; `count_before` against a scan; one-voxel boxes equal `step1`; AADF pack/unpack; cell masks of single voxels; greedy growth on empty grids; `within_unit` |
| `tests/validation.rs` | every §11 rejection with its reason, for every mode, `cast`, `cast_reference` and the oracle; documented check order; accepted boundaries: `frac` 0, −0.0, subnormal, largest below 1; \|d\| = 1; `t_max` −0.0, subnormal, `f32::MAX`, +∞; `cell` at lo − 2²³ and hi + 2²³ on each axis (one beyond rejected); subnormals flushed only after validation (−subnormal `dir` → step +1); a subnormal `t_max` (not flushed) behaves exactly like 0 in every mode, while `f32::MIN_POSITIVE` can differ |
| `tests/hand_cases.rs` | hand-computed mode V results, each checked in every mode and against the oracle when untied: start-voxel hit (`FACE_NONE`, t = +0.0); each of the six faces with its t; ties X < Y < Z (three-way and two-way, both signs) and the diagonal passing an edge; `t_max` equal to the entry t hits, one ulp less misses; −0.0 entry t canonicalised; Miss on leaving; outside origins entering (one axis, three axes with a three-way tie, leaving on another axis first, entry t > `t_max`, 2²³ away with f32 rounding of the crossings and two voxels entered at the same t); pinned step counts per mode |
| `tests/skip.rs` | the shared skip function against the brute-force stepper (single `argmin` steps): `count_before` against a linear scan with starts up to 2²³ + 2¹⁵ boundaries from the origin (where consecutive crossings of one axis are equal) and t* on crossings ±1 ulp; `skip_box` in random boxes inside and reaching outside the bounds, with \|d\| < 1e-8 components; one-voxel boxes = single steps; `enter` for origins up to 2¹⁶ away and for exactly tied entering events; origins 2²³ − 3 … 2²³ away: entry plus 2,200 skips where \|n − cell\| > 2²³ and crossings tie |
| `tests/modes.rs` | every mode equals V bit for bit (voxel, face, t bits, Miss) on empty, full (Uniform), single-voxel, sparse, dense, checkerboard, mixed (every chunk and brick kind), terrain and edited worlds, on a one-chunk, a non-cubic and an elongated extent with negative corners, with random and adversarial rays and several `t_max`; long extents where skips reach their caps; not-resident chunks stop every mode (and do stop rays that would hit behind them). The ignored test runs ≥ 10⁶ rays per mode |
| `tests/oracle.rs` | mode V against the guarded f64 oracle: no untied mismatches on random small worlds (random rays, finite and infinite `t_max`) and on the adversarial set with every `ADVERSARIAL_T_MAX`; a guarded axis crosses a boundary in V and the oracle alike; the oracle flags equal crossings and `t_max` ties, and not `t_max = 0`. The ignored test runs 10⁶ random rays plus 2 × 20,000 adversarial rays × 10 `t_max` |
| `tests/side.rs` | `SectorAccel` equals a dense port of the prototype's `aadf_build` (brute-force emptiness, occupancy from `material_via_view` only) for sector occupancy, sector AADF (cap 31 reached) and brick AADF (cap 3); the reference boxes are empty; cell masks equal brute force; `ChunkCubes` radii equal brute force (cap 15 reached); vx-voxel's entry AADF boxes hold only Empty chunks; N2 words are aligned 4³ groups and blocks; builds are deterministic |
| `tests/determinism.rs` | `compare_modes_with` and `compare_oracle_with` give identical reports with 0, 1, 2 and 3 workers and with schedule fuzzing; adversarial and camera rays are pure functions of their parameters |
| `tests/camera.rs` | every ray of a 1024 × 1024 view has \|dir\|² ≤ 1 (and > 1 − 1e-6); orientation of yaw, pitch and image axes; modes equal V on camera rays over a terrain |
| `tests/review.rs` (independent review, AGENTS.md rule 8) | a second canonical stepper written from §11's text alone (own validation, flush, guard, stepping; materials through `VoxelQuery::material`) equals every mode, `cast` and `cast_reference` bit for bit, and agrees on every rejection, on random rays (with invalid fields at the validation boundaries) and adversarial rays over 8 world kinds and 3 extents; far rays 2²³ − k voxels out on 1–3 axes (equal consecutive crossings inside the extent, and exact cross-axis ties when the far axes share distance and magnitude) in every mode; −0.0 entries from inside and outside with `t_max` ±0.0 (t bits +0.0, faces); a second guarded f64 oracle equals the crate's oracle (hit, face and tied flag) and V differs from it only on rays tied even when `t_max` decisions count only inside the extent; C's radii, A's sector AADF, brick AADF and cell masks equal brute force over voxels with an independent greedy growth, where the caps 15 and 31 bind; `compare_modes(_with)` equals a plain sequential loop (mismatch counts, first examples in ray order across blocks, step statistics) for 0–4 workers and schedule fuzzing, with a view whose lying AADF makes B mismatch; hand-computed step counts (B's AADF vs C's cube, an empty 32³ group, a full two-material brick, A's sector clamp, a Uniform start, entry from outside); the adversarial set covers every item of ADR 0020's list |

Mutation checks (each change made by hand, tests run, change reverted):
lexicographic count replaced by `t ≤ t*`; estimate without correction; `argmin` with strict
comparisons; entry lexmax with `>`; no `canon` in the accelerated modes; B's AADF nibbles
swapped; flush before validation; sector AADF growing over an occupied sector; oracle without
argmin ties; no leave-extent stop in the count; no `t_max` check after a skip; A's brick AADF
box mirrored. Each one fails at least one test (listed with the failing tests in the
implementation report of the commit that added this crate).

Reviewer's mutation checks (`tests/review.rs`; each change applied, the review tests run, the
change reverted): `canon` removed in V; `argmin` strict on X; flush before the `frac` sign check;
guard sign `d > 0.0`; `t ≤ t*` count; entry lexmax with `>`; oracle ε without `max(|t|, 1)`;
oracle `t_max` decisions only inside the extent; oracle argmin-tie ε halved and strict; Chebyshev
radius up to 16; cell-mask bit order x, z, y; report blocks merged in reverse; p99 index `n·99/100`;
C's radius + 1; A's brick box not clamped to its sector; V not counting outside voxels; B without
the 32³-group skip; B entering full bricks; no leave-extent stop in the count; no `t_max` check
after a skip. Each fails at least one review test. Seven of them (report merge order, p99 index,
A's clamp, B's group skip, B's full bricks, the oracle's argmin-tie ε and its inside-only
`t_max` decisions) passed every test that existed before the review.

Long tests (`#[ignore]`, run in release):

```text
cargo test --release -p vx-raycast --test modes -- --ignored    # every_mode_equals_v_on_a_million_rays
cargo test --release -p vx-raycast --test oracle -- --ignored   # v_matches_the_oracle_on_a_million_rays
cargo test --release -p vx-raycast --test review -- --ignored   # reviewer stepper and oracle, 10^6 rays each; far rays
```

### Recorded results (deterministic counts)

Measured 2026-12-16 on the 4-core Xeon VM (x86-64-v3 build, Rust 1.97.0), on the tree of the
commit that added this crate. These are counts, which do not depend on machine load; no times
are given.

| command | result |
|---|---|
| `cargo test --release -p vx-raycast --test modes -- --ignored` | 2,760,000 valid rays per mode (27 worlds; random rays with `t_max` +∞ and 37.5, adversarial rays with all 10 `t_max`), 921,159 hits in mode V, **0 mismatches** in T1, B, C and A |
| `cargo test --release -p vx-raycast --test oracle -- --ignored` | random: 1,000,000 rays over 100 random worlds, 341,930 hits, 65,868 tied, 2,729 tied mismatches, **0 untied mismatches**; adversarial: 400,000 rays (2 worlds × 20,000 × 10 `t_max`), 63,311 hits, 165,506 tied, 1,283 tied mismatches, **0 untied mismatches** |

Re-run by the independent reviewer on 2026-12-16 on the same VM, on the review tree. That tree's
adversarial set has positive subnormal fractions in classes 0 and 2. The `modes` and `oracle`
counts are unchanged, because a subnormal `frac` flushes to +0.0 and the generator draws the
same random numbers. Counts only; the VM was shared with other jobs, so no times are given.

| command | result |
|---|---|
| `cargo test --release -p vx-raycast --test modes -- --ignored` | 2,760,000 valid rays per mode, 921,159 hits, **0 mismatches** |
| `cargo test --release -p vx-raycast --test oracle -- --ignored` | random: 1,000,000 rays, 341,930 hits, 65,868 tied, 2,729 tied mismatches; adversarial: 400,000 rays, 63,311 hits, 165,506 tied, 1,283 tied mismatches; **0 untied mismatches** |
| `cargo test --release -p vx-raycast --test review -- --ignored` | stepper: 1,000,800 rays in every mode and through `cast` and `cast_reference`, 189,369 hits, 23,865 rejected by both, **0 mismatches**; far rays: 512 rays, 326 hits, 8,643 equal consecutive crossings inside the extent, **0 mismatches**; oracle: 1,008,932 valid rays, the crate's oracle equal to the reviewer's on every ray, 224,116 hits, 244,822 tied (`t_max` decisions at every voxel) and 168,771 tied (only inside the extent), 690 V mismatches, all tied under the narrower reading, **0 untied mismatches** |

## Benchmark

`benches/raycast.rs` (vx-bench, `harness = false`): `raycast/v_vs_b`, mode V against mode B on
a synthetic 512 × 128 × 512 height field with towers, through a 128 × 96 pinhole camera. The
setup asserts that both modes return the same hits and records the deterministic step counts
(mean steps per ray of V and B, B's outer and inner) in the record's params.

```text
cargo bench -p vx-raycast --bench raycast -- --out <file.jsonl>              # wall time
cargo bench -p vx-raycast --bench raycast -- --mode icount --out <file.jsonl> # instructions
```

vx-bench has no default destination: pass `--out` (or set `VX_BENCH_OUT`). Without either, a
measuring run of the bench binary exits with status 2 ("no output destination"), so `cargo bench`
fails; `--list` and `--help` need no destination, and run without arguments, as `cargo test
--benches` runs it, the binary measures and writes nothing. cargo runs a bench binary in its
crate's directory, so a relative `--out` path resolves in `crates/vx-raycast/`.

Reviewer's run, 2026-12-16T04:44Z, 4-core Xeon VM (x86-64-v3, Rust 1.97.0, valgrind 3.22.0),
tree 69f4ff7 plus this review's uncommitted changes (the adversarial generator and tests, which
the benchmark does not use), command
`cargo bench -p vx-raycast --bench raycast -- --mode icount --icount-iters 1 --out <file>`:
12,288 rays, 8,317 hits; steps per ray V 306.85, B 30.74 (outer 19.24, inner 11.50); one pass
over the rays costs 695,383,936 instructions in V and 282,045,670 in B (`ir_exact` true).
Instruction counts are not CPU times.

## Limitations

* Single LOD (0) over the M1 extent; no clipmap rings (M2/M3), no clamp of gameplay rays to the
  simulation window (ARCHITECTURE §6.3 lists it; it needs the M2 world).
* Side structures of C and A are rebuilt, not maintained under edits (no upkeep cost model).
* No material filter: every non-empty voxel stops a ray (ADR 0020 §11).
* "Not resident" chunks: opaque stop returning `None` (stub until M2).
* The accelerated modes are written for clarity and exactness, not tuned; their step counts are
  the comparison metric, not their CPU time.
* `t_max` is not flushed: a subnormal `t_max` behaves exactly like 0, because no `t_entry` is
  subnormal (|`n − cell − frac`| is 0 or ≥ 2⁻¹²⁶ after the flush, and \|inv\| ≥ 1).

## Not measured

* CPU time per ray of any mode (the benchmark exists; no wall-time result is recorded here).
* Memory of the C and A side structures, and their build time.
* GPU behaviour of any kind (the GPU kernel is M3).
* Any timing of the stage C measurements. Their records are filed, with counters only (run 1 at
  `50225e6`, on a loaded VM): B-0007 (`docs/benchmarks/0007-m1-gate2-modes-vs-v.md`, ADR 0020
  gate 2 and B-ORACLE-1's CPU half on W-TG, W-RUB-M1, W-CITY and W-TG-L: both pass), B-0008
  (`docs/benchmarks/0008-b-aadf-1-cpu.md`, B-AADF-1 on the CPU: steps, eff lane-steps and DS5
  repair work) and B-0009 (`docs/benchmarks/0009-b-rep-1-b-fmt-1-b-id-1.md`, the M1 forms of
  B-REP-1, B-FMT-1 and B-ID-1). The core-ms of traversal per mode, of B's upkeep and of A's
  repair move to M3 with B-ISA, as a dedicated benchmark on an idle machine (ADR 0026 L45);
  B-ISA itself and the GPU halves of B-ORACLE-1 and B-ID-1 are M3.

## Stage C harness (example `m1_stage_c`)

`examples/m1_stage_c/` builds one world (a fixture, a fixture sub-box or a synthetic world) and
writes one JSON record per measurement: gate 2 and B-ORACLE-1, B-AADF-1 (steps, eff lane-steps,
DS5 repair counts), B-REP-1, B-FMT-1 (M1 form) and B-ID-1 (M1 form). `tools/m1/stage-c.sh`
drives it over the four fixtures; `tools/m1/README.md` defines every metric. vx-fixtures and
vx-lod are dev-dependencies for it (vx-fixtures also for the debug preview; ADR 0003). Its tests
(`test = true`) pin the metric definitions on hand-made worlds, check that every planted
one-field fault (`t` ulp, `t` sign, face, voxel, hit/miss) in every mode fails gate 2's verdict
and that reduced runs never pass, and include an independent review (`review.rs`) that
recomputes the B-REP-1, B-FMT-1 storage and B-AADF-1 step and eff numbers from their definitions
and compares them with the harness.

## Debug CPU preview (example `preview`)

**Not the renderer.** `examples/preview/` draws the fixture worlds on the CPU through this crate,
so that the owner can see the engine's own worlds before the GPU renderer exists (M3). It uses a
deliberately simple **debug look**: one flat colour per provisional material id (`// STUB:` the
ids are `vx_fixtures::materials`' until the vx-material schema, ADR 0025), the outward normal of
the hit's entry face, Lambert sun light times a hard shadow from one shadow ray, a hemispherical
ambient term (sky above, ground bounce below), a sky gradient for misses, mild distance haze, 2 × 2
supersampling averaged in linear RGB and 8-bit sRGB output. There is no tone curve: the sun's
strength is set so that, with the default sun, every palette colour but FLOWER's stays at or below
1 on every face (PLASTER's sunlit −x faces reach 0.98), and a hit brighter than 1 in some channel
is scaled down to a largest channel of 1, which keeps its hue (counted as `clipped_samples`:
sunlit FLOWER faces, and more with another `--sun`). There is no ambient occlusion, no global
illumination, no smooth (non-blocky) surface, no texture or per-voxel colour variation and no art
direction: those are the GPU renderer's and lighting's (M3 to M5, ADR 0023). The images show
geometry, materials and visibility; they say nothing about the engine's final look or speed.

```text
cargo build --release -p vx-raycast --example preview
target/release/examples/preview --world W-TG --out DIR                  # every view of W-TG
target/release/examples/preview --world W-CITY --out DIR --views street_1.7m,aerial_23m
VX_W_LIT_DIR=<assets> target/release/examples/preview --world W-LIT-FORT --out DIR
target/release/examples/preview --world synthetic:floor-box --out DIR   # no fixture needed
```

Options: `--views all | NAME,NAME,...`, `--size WxH` (1280x720), `--ss 1..4` (n × n samples per
pixel; 2), `--check-every N` (4), `--workers N` (vx-jobs workers besides the calling thread),
`--sun AZIMUTH,ELEVATION` in degrees (240,35; azimuth 0 = +z, 90 = +x). Worlds: W-TG, W-RUB-M1,
W-CITY (`Fixture::views`), W-LIT-FORT, W-LIT-CLIFF, W-LIT-FACADE (assets from `VX_W_LIT_DIR`,
`tools/m1/fetch-w-lit.sh`; their views are the stage C harness's four box views plus two
preview-only overviews from outside the extent, `overview_yaw45` and `overview_yaw225`) and
`synthetic:floor-box`. W-TG-L is refused (6.6 GB peak, 34 min to build: `fixture_stats`). Each
sidecar records the process's peak RSS so far (`memory.peak_rss_bytes`, VmHWM; null without
`/proc`).

* **Camera.** `PinholeCamera` from each view's eye, yaw, pitch and vertical field of view:
  right-handed, y up, yaw 0 looks along +z, so **+x is on the image's left** at yaw 0 (the image
  right is `fwd × up`). The fixture views were written for the prototypes, whose images are
  mirrored (vx-fixtures `views.rs`); the preview shows the right-handed view. The views keep their
  vertical field of view (the fixtures' 59.08°), so the horizontal one follows the aspect ratio:
  90.42° at the default 1280 × 720 (each sidecar records `hfov_deg`), 90° at B-AADF-1's
  960 × 544. With `--size 960x544 --ss 1` the primary rays of the fixture views and of the box
  views (a line-for-line port of the harness's `box_views`) are exactly B-AADF-1's: the stage C
  harness's `ViewSpec::aadf_camera` builds the same `PinholeCamera` (tested for the fixture
  views).
* **Rays.** Primary and shadow rays are cast in mode A with `t_max = +∞`. The shadow ray starts on
  the hit's entry face inside the empty neighbour voxel the primary ray came through (`frac` 0 or
  `1 − 2⁻²⁴` on the face axis) and is cast only when the sun is on the face's outward side, so it
  cannot hit its own voxel; no scene-dependent epsilon.
* **Cross-check (AGENTS.md rule 3).** Every sample of the pixels with `(px + py) % 4 == 0`
  (`--check-every 1`: all) is also cast in mode V, primary and shadow rays, and compared with
  `VoxelHit` equality (voxel, face, bits of `t`). Mismatches, shadow self-hits and rejected rays
  are counted in the sidecar; any of them makes the exit status 1 (the image is still written).
* **Output.** `DIR/<world>__<view>.png` and `DIR/<world>__<view>.json`: command, git commit and
  dirty flag, world, seed, view (eye, yaw, pitch, fields of view, source), sun, resolution, samples
  per pixel, hit, miss, shadow and clipped-sample counts, the cross-check counts with up to 8
  mismatch examples, the CPU from `/proc/cpuinfo`, the PNG's SHA-256, the peak RSS so far, and
  wall times labelled "context only, not a result". The rendered images are engine output for
  review; they are not committed.
* **Determinism.** Each row is a pure function of the view, the world and the settings, rows are
  joined in order, and shading uses `vx_core::dmath`, so the PNG is byte-identical for every
  worker count and schedule (tested).

Tests (`test = true`, run by `cargo test -p vx-raycast`; `examples/preview/tests.rs`): the palette
covers every fixture material once; the sRGB encoding (endpoints, 0.18 → 118, round trip of all
256 values); entry faces map to normals that face the ray on real casts; the shadow ray's origin
cell, `frac` and clamping; a render of the floor-and-box world, every ray cross-checked (0
mismatches), with sky pixels in the top row, misses only above the horizon or past the extent's
side, every hit's material equal to the world's, every floor sample's shadow equal to an f64
slab test against the box (rays within 10⁻³ voxel of its edges skipped), the box in the centre,
and a floor point behind the box opposite the sun shadowed and darker than a lit one at the same
distance on the sun side; the camera convention on a marker world (yaw 0: the +z marker in the
centre, the +x marker left, the +y marker above, as an independent f64 projection predicts; yaw
90 sees the +x marker; pitch −30 moves the scene up; the PNG decodes to the same rows); byte-
identical PNGs for 0 and 3 workers and with schedule fuzzing; an eye inside a solid voxel is
reported (`FACE_NONE`) and shaded without a normal; a mode A side structure built for another
world (a box added after the tracer was built) shows up as counted primary and shadow mismatches
with examples, so the cross-check is live, and with `check_every = 4` exactly the pixels with
`(px + py) % 4 == 0` are checked and the image does not change; argument parsing refuses
W-TG-L; the box and overview views stay in, respectively outside, the extent and look at the
world. The shading is checked against the debug look restated in the tests with std f64 maths
and the constants as literals: every sample of three floor-and-box views at 2 × 2 samples (lit,
shadowed and facing-away hits on five face orientations, misses above and below the horizon)
equals it within 10⁻¹², and every pixel's bytes equal its box filter and sRGB encoding exactly;
`shade_hit`, the fit to 1 and the sky equal it for every palette colour on every face, lit and
unlit, at 0 and 300 m, and over elevations from −90° to 90°; with the default sun only FLOWER
exceeds 1, and the fit keeps its hue; `clipped_samples` counts exactly the sunlit samples of a
FLOWER floor. The defect counters count: an eye more than 2²³ voxels outside the extent makes
every primary ray a counted rejected ray, and shadow rays deliberately started in their own hit
voxel (`render_with_faults`, a test-only fault) are all counted as self-hits; both make
`has_defects` true. At 960 × 544 the preview's camera equals the harness's B-AADF-1 camera for
every view of W-TG, W-RUB-M1 and W-CITY. Mutation check (2026-12-16): each of 14 one-line
mutations of `render.rs` fails at least one test (the lit sun term set to 1, the ambient
hemisphere flipped, either defect counter disabled, the fault hook ignored, the haze distance,
the fit removed or made per channel, `clipped_samples` not counted, the previous sun strength,
the sky's elevation curve, the below-horizon fade, sun on shadowed samples, one sky-ambient
constant).

Renders (2026-12-16, `--check-every 1`, 1280 × 720, 2 × 2 samples, 2 workers, VM `cpu_id`
6/207/2): 31 images (W-TG's 4 views, W-RUB-M1's `site_grazing_20m` and `site_aerial_25m`,
W-CITY's 4 views, the 6 views of each W-LIT scene and the floor-and-box world's 3), first at
commit 81077b7 and again at c36fa38 after the independent review's fixes. At c36fa38:
114,278,400 primary and 44,969,331 shadow rays cross-checked against mode V with 0 mismatches,
0 shadow self-hits, 0 rejected rays and 0 unknown materials, and every image's hit, miss,
shadowed and checked counts equal the 81077b7 renders' (the fixes changed shading only). 16,220
samples were fitted to 1, all FLOWER tips (no other material exceeds 1 under the default sun,
tested); the only pixels with a channel at 255 are on them (at most 0.028 % of an image). At
81077b7, sunlit PLASTER faces of W-LIT-FACADE clipped to a pale yellow; at c36fa38 they keep
PLASTER's hue. Peak RSS of the preview process (VmHWM; the largest value among each world's
sidecars): W-CITY 1,546,264,576 B, W-LIT-FORT 722,632,704 B, W-RUB-M1 643,391,488 B, W-TG
634,159,104 B, W-LIT-CLIFF 465,223,680 B, W-LIT-FACADE 115,662,848 B, floor-and-box 11,575,296 B.
What the images show besides the worlds: the W-LIT scenes have no ground, so the grey below the
horizon there is the miss colour; aerial views of W-RUB-M1 show the world's edge; distant brick
and paving joints alias into moiré (2 × 2 samples only). The images are not committed.

Not measured: the preview's speed (its wall times are context only; it is not optimised: rows
in parallel, one `PinholeCamera::ray` per sample).
