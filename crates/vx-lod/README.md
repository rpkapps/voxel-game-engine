# vx-lod

Contract crate (ADR 0003 §2 rule 4; frozen at the end of M1) for level-of-detail policy and
simulation windows. It implements **ADR 0007** and **ADR 0020 §12 (revision 5)**, with keys and
Morton order from ADR 0020 §1:

* `LodPolicy`: the one hand-off policy every presentation consumer reads, its validation and the
  hand-off distances `d_k`.
* Clipmap rings: extents, the centre update with hysteresis, toroidal slots, O(Δ) entering and
  leaving slabs, parent-before-child request order, and the finest LOD whose ring contains a point.
* Focus points: simulation state, sorted by id, with exact `i128` squared distances.
* Simulation windows: column windows (Square or Circle) around focus points, chunk membership, and
  the union's chunks in Morton order.

Dependencies: `vx-core` only (ARCHITECTURE §3). No dev-dependencies, no `unsafe`
(`#![forbid(unsafe_code)]`), every public item documented (`#![warn(missing_docs)]`).

## Presentation and simulation are separate

| Side | Modules | Rule |
|---|---|---|
| Presentation | `policy`, `presets`, `rings` | Tier presets choose the values; floats are allowed. Rings follow the **view** passed to `ClipmapRings::update`, never the focus points. Simulation code must not read them. |
| Simulation | `focus`, `window` | Class I: integer-only and deterministic. No function takes a view, camera, ring or `LodPolicy`; a source-scan test (a small lexer that skips comments and literals) checks that the production code of these modules and of `morton` names nothing from the presentation modules and uses no floating point and no hash containers. |
| Both | `morton` | `ChunkCoord`, a local chunk key ordered by ADR 0020 §1's Morton order. |

Crate-graph note: `vx-lod` depends on `vx-core` only, so it cannot reach a render, GPU, platform or
camera type (ADR 0002 §6, ADR 0003). `tests::crate_graph_depends_on_vx_core_only` parses this
crate's `Cargo.toml` and fails on any other dependency table or entry. The workspace-wide
crate-graph test of ADR 0003 (no simulation crate depends on `vx-gpu`, `vx-render`, `vx-light`,
`vx-platform` or camera types) belongs to the workspace, not to this crate.

## API overview

| Item | Purpose |
|---|---|
| `LodPolicy { internal_res: (u32, u32), vfov: f32, q: f32, window_shape, hysteresis_chunks: u32 }` | The policy (ADR 0020 §12 field list, exactly) |
| `WindowShape { Full, Annular }` | Ring window shape; `Annular` is rejected in M1 |
| `LodPolicy::validate() -> Result<RingGeometry, LodPolicyError>` | All checks, including `Annular` rejection and nesting `h ≤ D + 1` |
| `LodPolicy::theta()`, `handoff_distance_m(k)` | `θ = vfov / res_y`; `d_k = s_k / (q·θ)` in metres (`f64`) |
| `RingGeometry` | `reach_chunks()` = D, `hysteresis_chunks()` = h, `radius_chunks()` = R = D + h + 1, `side_chunks()` = 2R + 1, `max_nesting_hysteresis()` = D + 1, `nests()` |
| `policy::exact_reach_chunks(res_y, q, vfov)` | D computed exactly from the `f32` inputs |
| `TierPreset`, `PROVISIONAL_LOW/MID/HIGH`, `PROVISIONAL_TIER_PRESETS` | **PROVISIONAL** presets (the M8 ADR decides) |
| `ClipmapRings::new(&policy, levels, view_voxel)` | Validated rings for LOD `0..levels` (1..=16) |
| `ClipmapRings::{centre, ring, contains, slot, finest_lod_containing, rings_nest, ring_nests_in_parent}` | Ring queries |
| `ClipmapRings::update(view_voxel) -> RingUpdate` | Centre update (coarse to fine) and O(Δ) deltas |
| `ClipmapRings::full_load() -> RingUpdate` | Every ring as entering, coarse to fine (cold start) |
| `RingUpdate::{levels, requests, releases}`, `LevelDelta::{entering, leaving, ...}` | Per-level slabs; requests coarse to fine, releases fine to coarse |
| `ChunkBox` | Inclusive chunk box: `count`, `contains`, `iter` (x fastest) |
| `view_chunk(view_voxel, lod)` | `view_voxel >> (6 + lod)` |
| `FocusPoint { id: u64, pos: IVec3 }`, `FocusSet` | Sorted by id: `from_points`, `upsert`, `remove`, `get`, `iter`, `nearest` |
| `dist2(a, b) -> i128` | Exact squared Euclidean distance |
| `SimWindow { shape: SimWindowShape, half_width_vox: u32 }` | `contains_column`, `chunk_intersects`, `union_contains`, `union_contains_chunk`, `union_chunks` |
| `DEFAULT_SIM_WINDOW_HALF_WIDTH_VOX` (1,920), `DEFAULT_SIM_WINDOW_SIDE_VOX` (3,841), `window::DEFAULT_SIM_WINDOW_SIDE_MM` (96,025), `SimWindow::DEFAULT` | The default window |
| `ChunkCoord { lod, x, y, z }`, `morton_interleave` | Local key with ADR 0020 §1 Morton `Ord` |

The view is passed as the LOD-0 voxel that contains the camera (an `IVec3`, like a ray's `cell` in
ADR 0020 §11). Its LOD-k chunk is `view >> (6 + k)`, an arithmetic shift (floor division, ADR 0020
§1).

## Contract mapping

| ADR 0020 §12 / ADR 0007 item | Implementation |
|---|---|
| `LodPolicy` fields; presentation, floats allowed | `policy::LodPolicy` |
| `θ = vfov / res_y`, `d_k = s_k / (q·θ)`, `s_k = 0.025·2^k m`; LOD k on `[d_k, d_{k+1}]`, LOD 0 also `[0, d_0]` | `LodPolicy::theta`, `LodPolicy::handoff_distance_m` |
| vfov 60°, res_y 1440, q = 2 / 1 / 0.5 give d₀ = 17.2 / 34.4 / 68.8 m | test `handoff_distances_match_adr` |
| M1 freezes `Full`; validation rejects `Annular` | `LodPolicy::validate` → `LodPolicyError::AnnularNotSupported` |
| Tier presets provisional until the M8 ADR | `presets` (every value sourced or marked placeholder) |
| Ring k = `[c_k − R, c_k + R]^3`, `R = ceil(d_{k+1} / (1.6 m·2^k)) + h + 1` | `RingGeometry`, `ClipmapRings::ring` |
| `c_k` follows the view; moves to the view's LOD-k chunk when the Chebyshev distance exceeds h; coarse to fine | `ClipmapRings::update` |
| Every point within `d_{k+1}` of the view lies in ring k | test `coverage_within_next_handoff_distance` |
| Rings nest iff `R ≥ 2h`; validation checks `h ≤ D + 1` | `RingGeometry::nests`, `LodPolicy::validate` → `HysteresisBreaksNesting` |
| No chunk is requested before its parent | `RingUpdate::requests` (coarse to fine), `RingUpdate::releases` (fine to coarse) |
| Toroidal slot = `rem_euclid(chunk, 2R + 1)` per axis | `ClipmapRings::slot` |
| Entering and leaving sets as O(Δ) slabs | `LevelDelta::entering`, `LevelDelta::leaving` (at most 3 disjoint boxes each) |
| ADR 0007 §1: a ray starts at the finest LOD whose ring contains the sample point | `ClipmapRings::finest_lod_containing` |
| `FocusPoint { id: u64, pos: IVec3 }`, sorted by id, `i128` squared distances | `focus::FocusPoint`, `FocusSet`, `dist2` |
| `SimWindow { shape: Square \| Circle, half_width_vox: u32 }`, column window, inclusive integer membership | `window::SimWindow::contains_column` |
| Default Square, half-width 1,920 voxels, side 3,841 voxels = 96.025 m | `DEFAULT_SIM_WINDOW_*`, `SimWindow::DEFAULT` |
| Chunk membership: clamp `f.x` into `[64·c.x, 64·c.x + 63]` and `f.z` likewise (inclusive) | `SimWindow::chunk_intersects` |
| The union listed once per chunk in `ChunkKey` Morton order (§1) | `SimWindow::union_chunks`, `ChunkCoord`'s `Ord` |
| §1 Morton order: `lod`, then the interleave of `(v as u32) ^ 0x8000_0000` as `u128`; not `encode3_i32` | `morton::ChunkCoord`, `morton_interleave` (tested against the `u128` definition) |

## Computed values

All values below are computed by this crate's code or by exact rational arithmetic (Python
`fractions`), and the ones the code produces are asserted by the named tests. With vfov = 60°
(`FRAC_PI_3` as `f32` = 1.0471975803…), res_y = 1440:

| q | d₀ (m) | `d_{k+1} / (1.6 m·2^k)` | D | R for h = 0, 1, 2, 3, 4 | largest accepted h (D + 1) |
|---|---|---|---|---|---|
| 2 | 17.1887 | 21.4859 | 22 | 23, 24, 25, 26, 27 | 23 |
| 1 | 34.3775 | 42.9718 | 43 | 44, 45, 46, 47, 48 | 44 |
| 0.5 | 68.7549 | 85.9437 | 86 | 87, 88, 89, 90, 91 | 87 |

Tests: `handoff_distances_match_adr`, `radius_table_matches_readme`, `nesting_condition_boundary`.

**D is computed exactly.** `d_{k+1} / (1.6 m·2^k) = res_y / (32·q·vfov)` for every k, so D and R
are equal at every LOD. `exact_reach_chunks` evaluates the ceiling of that rational exactly from
the `f32` inputs' mantissas and exponents (`u128` arithmetic), so the result has no rounding error.
A plain `f64` evaluation is wrong for some inputs: `exact_reach_beats_naive_f64` pins three inputs,
found with exact rationals, where the `f64` ceiling is one short. The presets' quotients
(21.49 / 42.97 / 85.94) are far from integers, so both methods agree there.

**Centre-of-screen alternative (stated, not used).** The pixel angle at the screen centre is
`θ_c = 2·tan(vfov/2) / res_y`. At vfov = 60°, `θ_c / θ = 2·tan(30°) / (π/3) = 1.102658`. Under it,
every `d_k` would be 9.310% shorter: d₀ = 15.5885 / 31.1769 / 62.3538 m (−1.600 / −3.201 /
−6.401 m) for q = 2 / 1 / 0.5, and D would be 20 / 39 / 78 instead of 22 / 43 / 86. The crate uses
ADR 0020 §12's `θ = vfov / res_y` (01/05's convention). Test: `centre_of_screen_alternative_figures`
(using `vx_core::dmath::f64::tan`).

## PROVISIONAL tier presets

**Provisional until the M8 ADR (ADR 0020 §12). Nothing in M1 depends on these values.**

| Field | LOW | MID | HIGH | Source |
|---|---|---|---|---|
| `internal_res` | 2560 × 1440 | 2560 × 1440 | 2560 × 1440 | height: 01/05's convention θ = 60°/1440 on every tier (05 §4.1, ADR 0007 Context); width: placeholder (it enters no formula) |
| `vfov` | 60° | 60° | 60° | 05 §4.1; ADR 0020 §12's test values |
| `q` | 2 | 1 | 0.5 | ADR 0007 Context; 05 §4.6 |
| `window_shape` | Full | Full | Full | ADR 0020 §12 (M1 freezes `Full`) |
| `hysteresis_chunks` | 1 | 1 | 1 | **placeholder** |
| `levels` (not a policy field) | 7 (LOD 0–6) | 6 (LOD 0–5) | 5 (LOD 0–4) | 05 §4.6, full clipmap windows to 2,200 m |
| resulting d₀ | 17.19 m | 34.38 m | 68.75 m | computed |
| resulting R | 24 | 45 | 88 | computed |

Open point for the M8 ADR: ACCEPTANCE's tier table renders from 720p (LOW), 1080p (MID) and 2160p
(HIGH) internal resolution. With `θ = vfov / res_y` those heights would give d₀ = 8.594 / 25.783 /
103.132 m (test `acceptance_internal_heights_would_change_d0`) instead of the 17.19 / 34.38 /
68.75 m on which ADR 0007 and 05 §4.6's VRAM budgets are built. The presets keep 1440 rows on
every tier to match those budgets.

## Guarantees

* **Determinism.** Ring updates, slots, deltas, focus distances, window membership and enumeration
  are integer-only and depend only on their inputs; no hash-map iteration anywhere. Hand-off
  distances in metres are `f64` computed from the `f32` inputs with IEEE basic operations in a
  fixed order (presentation values only).
* **Exactness.** D, R and the nesting check are exact for any `f32` input. Focus distances are
  exact in `i128` for every pair of `i32` positions (maximum 3·(2³² − 1)² < 2⁶⁶). Window
  membership is exact in `i64`/`i128` for every `i32` position and `u32` half-width.
* **Nesting.** For a validated policy (`h ≤ D + 1`), after every `update`, every ring-k chunk's
  parent lies in ring k + 1 (proof in ADR 0020 §12: `c_k − 2c_{k+1}` stays in `[−2h, 2h + 1]`;
  tested on the ADR walk, on random paths and by brute force).
* **Coverage.** Every point within `d_{k+1}` of the view lies in ring k, with one chunk of margin.
* **Ordering.** Applying `releases()` then `requests()` keeps every resident LOD-k chunk's parent
  resident at every step. `union_chunks` is strictly increasing in ADR 0020 §1 Morton order.
* **No overflow.** Validation bounds D and R by `MAX_RING_RADIUS = 2^20` (an overflow guard, not a
  budget), so ring bounds stay in `i32` for any `i32` view.

## Test coverage

`cargo test -p vx-lod` runs 66 unit tests and 1 doctest (debug and release; no `#[ignore]`d
tests): the implementer's 47 (one of them, the source scan, rewritten in review) and 19 added by
the independent review (marked "review" below; `src/review_tests.rs`,
`src/rings/review_tests.rs`). Randomized tests use `vx_core::Rng` with fixed seeds; six of them
run 5–10× more iterations in release builds (`cfg!(debug_assertions)` selects the count).

| Test | What it proves |
|---|---|
| `policy::handoff_distances_match_adr` | ADR values d₀ = 17.2 / 34.4 / 68.8 m (to 0.1 m) for q = 2 / 1 / 0.5; `d_{k+1} = 2·d_k` |
| `policy::radius_table_matches_readme` | The D and R table above; D equals the `f64` `ceil(d_{k+1} / (1.6 m·2^k))` at every k |
| `policy::nesting_condition_boundary` | Validation accepts h = D + 1 (R = 2h) and rejects h = D + 2 (R = 2h − 1) with the exact error |
| `policy::annular_rejected` | `Annular` is rejected by both validation paths |
| `policy::invalid_inputs_rejected` | Zero resolution, non-finite/non-positive/≥ π vfov, non-finite/non-positive q, oversized rings; huge and subnormal q |
| `policy::exact_reach_against_python_fraction_goldens` | `exact_reach_chunks` equals Python `Fraction` ceilings on 12 random `f32` inputs |
| `policy::exact_reach_beats_naive_f64` | Three inputs where the `f64` ceiling is wrong and the exact one is right, both directly and through `LodPolicy::validate` (R, and the nesting bound h = D + 1) |
| `policy::exact_reach_brackets_quotient` | `(D − 1)·den < num ≤ D·den` on 20,000 random inputs (including huge q, the non-negative-exponent branch); exact integer quotients |
| `policy::centre_of_screen_alternative_figures` | The README's centre-of-screen figures |
| `policy::decompose_is_exact` | The `f32` mantissa/exponent split, normals, subnormals, extremes |
| `policy::error_display_is_informative` | Error messages name the values |
| `presets::presets_validate_and_reach_2200_m` | Presets validate, give 17.19 / 34.38 / 68.75 m, and their level counts are the smallest reaching 2,200 m |
| `presets::acceptance_internal_heights_would_change_d0` | The open point's computed d₀ values |
| `rings::chunk_box_basics` | Box iteration order, counts, containment, extremes without overflow |
| `rings::view_chunk_is_floor_division` | `>> (6 + k)` floors negative coordinates; parent = child `>> 1` |
| `rings::ring_extents_and_initial_centres` | Ring k = `[c_k − R, c_k + R]^3` around the view's chunks; rings nest |
| `rings::invalid_levels_and_annular_rejected` | Level count 1..=16; `Annular` rejected by `ClipmapRings::new` |
| `rings::hysteresis_rule` | A centre moves iff the Chebyshev (not Manhattan) distance exceeds h, to the view's chunk |
| `rings::centres_update_coarse_to_fine` | Deltas are listed coarse to fine |
| `rings::adr_walk_nests_only_with_accepted_hysteresis` | ADR 0020 Verification's walk, for each preset's q and k = 0, 1, 2: with h = D + 1 the rings nest; with h = D + 2 (run without validation) `c_k − 2c_{k+1}` reaches −2h or 2h + 1 and a concrete ring-k chunk has no parent in ring k + 1 |
| `rings::nesting_predicate_against_brute_force` | `ring_nests_in_parent` equals brute-force enumeration; every h ≤ D + 1 nests on random paths; failures for h > D + 1 are detected |
| `rings::random_paths_nest_with_accepted_hysteresis` | On random view paths (jitter, steps, jumps, teleports, i32 extremes) with h ∈ {0, 1, D/2, D, D + 1}: rings nest after every update, centres stay within h, `c_k − 2c_{k+1}` ∈ [−2h, 2h + 1] |
| `rings::coverage_within_next_handoff_distance` | Every chunk within Chebyshev D of the view's chunk, and every sampled point within `d_{k+1}` of a real view position (sphere boundary and axis extremes included), lies in ring k |
| `rings::deltas_equal_naive_set_difference` | Entering/leaving slabs equal the naive set differences, are disjoint and at most 3; a level is listed iff its centre moved |
| `rings::deltas_equal_naive_set_difference_preset_size` | The same at the LOW preset's R = 24, including a disjoint jump |
| `rings::requests_never_precede_parents` | Releases then requests keep every resident chunk's parent resident; resident sets always end equal to the rings |
| `rings::full_load_lists_each_ring_once_coarse_to_fine` | Cold-start load |
| `rings::toroidal_slots_unique_and_reused_by_entering_chunks` | Slots are a bijection onto `[0, 2R + 1)^3`; each changed slot is vacated by a leaving chunk and taken by an entering one; negative coordinates and wraparound |
| `rings::no_thrash_when_oscillating_around_a_boundary` | With h ≥ 1, oscillating across a boundary moves nothing after the first update and each centre at most once; h = 0 moves on every crossing |
| `rings::finest_lod_containing_matches_naive` | Against a naive loop; view → LOD 0; beyond the coarsest ring → `None` |
| `rings::extreme_coordinates` | Views at and across the i32 extremes with 16 levels |
| `focus::dist2_exact_at_extreme_coordinates` | `dist2` at i32 extremes (values above `u64::MAX`) and against a `u128` reference |
| `focus::kept_sorted_by_id_with_unique_ids` | Sorted, unique ids; duplicate rejection; 20,000 random upserts/removals against a `BTreeMap` model |
| `focus::nearest_is_exact_with_smallest_id_ties` | Nearest point and distance against brute force; ties go to the smallest id; extreme coordinates |
| `window::default_constants` | 1,920 / 3,841 / 96,025 mm; inclusive side; the default window touches exactly 61 × 61 chunk columns at every alignment |
| `window::column_window_ignores_y` | Column window over the whole vertical extent |
| `window::membership_rules_square_and_circle` | Both rules, inclusive boundaries, exhaustively on a small grid |
| `window::extreme_coordinates_and_half_widths` | `u32::MAX` half-widths, `i128` circle (hw² > `i64::MAX`), enumeration clamped to chunks of i32 voxels |
| `window::chunk_test_uses_inclusive_bounds` | A chunk's last column counts (a half-open max would fail these cases) |
| `window::chunk_membership_against_brute_force` | Clamp test equals "some column of the chunk is inside", both shapes, negative and extreme coordinates |
| `window::union_enumeration_against_brute_force` | `union_chunks` equals brute force, once per chunk, in Morton order |
| `window::union_contains_point` | Union membership |
| `morton::interleave_matches_bitwise_reference` | The interleave equals a bit-by-bit `u128` reference (edge values and 200,000 random keys) |
| `morton::ord_matches_u128_definition` | `ChunkCoord`'s `Ord` equals the `(lod, u128)` definition on random, edge and extreme keys |
| `morton::order_examples` | lod first; the sign bias; x least and z most significant |
| `tests::crate_graph_depends_on_vx_core_only` | The manifest declares `vx-core` only |
| `tests::simulation_modules_do_not_import_presentation_modules` | The production code of `focus`, `window` and `morton` names nothing from `policy`, `rings` or `presets` (types included), no camera, no `f32`/`f64` or float literal, no hash container; grouped and `super::` imports are caught (rewritten in review: the line scan missed them) |
| `tests::source_scanner_catches_evasions_and_ignores_non_code` (review) | The scan's lexer flags grouped/relative imports, float literals (`1.5`, `2e3`, `7f32`) and `HashMap`, and ignores comments, strings, char literals, lifetimes, ranges, tuple indices and hex literals |
| `review_tests::exact_reach_matches_independent_f64_reference` (review) | `exact_reach_chunks` equals an independent reference (the exact `f64` product `32·q·vfov`, split from its own bits) on 200,000 draws: all positive finite `f32` incl. subnormals, realistic values, near-integer quotients (±3 ulps), and the `s` = 96..=127 shift zone; `None` results included |
| `review_tests::reach_and_radius_guards_at_their_exact_edges` (review) | D = 2^20 accepted and 2^20 + 1 → `None`; R = 2^20 accepted and 2^20 + 1 → `RingTooLarge`; an exact quotient (D = 100, not 101; h = 101 accepted, 102 rejected); power-of-two q up to 2^127 (the `e > 79` guard) |
| `review_tests::handoff_distance_panics_above_16` (review) | The documented panic |
| `review_tests::chunk_corner_boundaries_are_inclusive` (review) | Chunk membership exactly at hw² = Δx² + Δz² (3-4-5, 5-12-13) and hw = max leg, at chunk corners in all four quadrants: in at hw, out at hw − 1; brute force agrees |
| `review_tests::default_size_windows_against_brute_force` (review) | At hw = 1,920 (Square and Circle), two overlapping focus points at negative x: `union_chunks` equals the `chunk_intersects` set in Morton order; `chunk_intersects` equals brute force on every chunk within 128 voxels of the boundary |
| `review_tests::nearest_ties_at_extreme_distances` (review) | Ties at (2^31 − 1)² go to the smallest id in every insertion order |
| `review_tests::morton_hand_goldens` (review) | 11 interleave values written out by hand from §1 (e.g. 0 → `0xe` + 23 zero nibbles) and a hand-sorted key list |
| `rings::review_tests::box_difference_matches_naive_on_arbitrary_boxes` (review) | The slab difference on boxes of unequal size, empty and nested boxes: exact, disjoint, non-empty slabs, ≤ 6 (≤ 3 for equal extents) |
| `rings::review_tests::contains_box_and_intersects_match_brute_force` (review) | `ChunkBox::contains_box`, `intersects`, `count`, `contains` against sets |
| `rings::review_tests::hysteresis_boundaries_are_exact_floor_boundaries` (review) | On every axis and both directions, at LOD 0 and 1: voxel 64(h + 1) − 1 does not move the centre, 64(h + 1) does; −64h does not, −64h − 1 does |
| `rings::review_tests::delta_sizes_follow_the_overlap_formula_and_updates_are_idempotent` (review) | Each moved level enters and leaves exactly n³ − Π max(0, n − \|Δ_a\|) chunks (n = 2R + 1) on every preset and random paths; repeating a view moves nothing |
| `rings::review_tests::parent_before_child_at_preset_scale_with_largest_accepted_hysteresis` (review) | LOW with h = D + 1 (R = 46), 7 levels, whole-ring replacements: requests coarse to fine, each with its parent in the new ring k + 1; releases fine to coarse, none with a child in the new ring k − 1; per-level counts match (over 10⁶ requests checked) |
| `rings::review_tests::adr_walk_at_every_lod_of_sixteen_levels` (review) | ADR 0020's nesting walk (on the y axis) at every k = 0..14 of a 16-level set, h = D + 1 and D + 2, every preset |
| `rings::review_tests::ring_radius_guard_edge_has_no_overflow` (review) | R = 2^20 with 16 levels and views at the `i32` extremes: exact counts ((2^21 + 1)³), exact delta sizes, nesting |
| `rings::review_tests::containment_is_monotone_in_lod` (review) | A point in ring j is in every coarser ring; `finest_lod_containing` is the first ring containing it |
| `rings::review_tests::slot_matches_naive_modulo` (review) | Slots equal `((c mod n) + n) mod n` in `i64` for n = 3 up to 2^21 + 1 over the whole `i32` range |
| `rings::review_tests::view_chunk_panics_above_lod_15`, `ring_panics_for_a_missing_level` (review) | The documented panics |
| doctest (`lib.rs`) | The README-level usage compiles and its values hold |

Commands:

```sh
cargo test -p vx-lod
cargo test -p vx-lod --release -- --include-ignored
```

**Negative controls.** A throwaway script (not committed) applied 18 single mutations to the
sources, ran `cargo test -p vx-lod --release --lib` on each, and restored the files. Every mutation
was caught by at least one test: a half-open chunk clamp; `<` instead of `≤` in the circle rule;
`≥ h` instead of `> h` in the centre update; no nesting check in validation; `R = D + h`; a dropped
slab in the set difference; requests fine to coarse; releases coarse to fine; y and z swapped in
the interleave; no sign bias in the interleave; `dist2` wrapping in `i64`; ties going to the
largest id; a naive `f64` D in validation; floor instead of ceiling in `exact_reach_chunks`;
`%` instead of `rem_euclid` for slots; `Annular` accepted; the view's chunk shifted by one LOD
too many; and no de-duplication in `union_chunks`. One further mutation (floor + 1 in the
non-negative-exponent branch of `exact_reach_chunks`) is equivalent: for `f32` inputs that branch's
quotient is always below 1, so both forms give 1.

## Performance notes

No timings are claimed. Costs by construction (counted, not measured):

* `update`: O(levels) centre checks, plus at most 3 entering and 3 leaving boxes per moved level.
  Box construction is O(1); iterating them is O(Δ).
* Chunks per ring, (2R + 1)³, at the presets' h = 1: 117,649 (LOW, R = 24), 753,571 (MID, R = 45),
  5,545,233 (HIGH, R = 88). A centre moves only when the view's chunk is more than h away, so at
  h = 1 the smallest move is 2 chunks along one axis and enters 2·(2R + 1)² chunks per moved
  level: 4,802 / 16,562 / 62,658 (with h = 0, a one-chunk move enters (2R + 1)²: 2,401 / 8,281 /
  31,329). Travelling along an axis, a ring enters (2R + 1)² chunks per chunk travelled on
  average for any h.
* `union_chunks`: O(F·(2·hw/64 + 2)² + N log N) for F focus points and N listed chunks. The
  default window touches 61 × 61 = 3,721 chunk columns per focus point.
* `FocusSet`: `upsert`, `remove` and `get` are binary searches plus a `Vec` shift; `nearest` is a
  linear scan.

## Independent review (AGENTS.md rule 8)

The implementation (commit 81f9568) was reviewed line by line against ADR 0020 revision 5 (§1,
§12, Verification) and ADR 0007; every figure in "Computed values", the preset table and the
performance notes was recomputed independently (exact rationals in Python). No correctness bug
was found in the crate's behaviour. The review found and fixed:

* **Test gaps, shown by surviving mutations.** Each of these mutations passed all 47 original
  tests and is now caught by a review test:
  - `exact_reach_chunks`'s `s > 95` shift guard weakened to `s > 127`: `res_y << s` then
    silently overflows `u128` and returns `Some(0)` where the answer is `None` (seen:
    `res_y = 1372459800`, `q = 0x2de9e7ce`, `vfov ≈ 6.39e-15`). The original bracket test
    skipped `None` results, and no original test reached `s` in 96..=127;
  - the `e > 79` guard weakened to `e > 87` (`p << e` wraps to 0 for power-of-two inputs and
    divides by zero). `e > 80` and `e > 81` are equivalent mutations: for `f32` inputs `p << e`
    is then exact or wraps to at least 2^81 > `res_y`, so D = 1 either way;
  - `d > MAX_RING_RADIUS` → `≥` in `exact_reach_chunks`, and `R > MAX_RING_RADIUS` → `≥` in
    validation;
  - `ChunkBox::contains_box` checking one corner only; `ChunkBox::intersects` without its
    emptiness checks; the slab difference emitting empty slabs (`≤` for `<`);
  - the documented panics of `view_chunk` (lod 16) and `handoff_distance_m` (k = 17) removed.
* **A weak source scan.** The line-based scan for presentation imports in `focus.rs` and
  `window.rs` accepted `use crate::{policy::CHUNK_SHIFT};` and `use super::rings::view_chunk;`
  (checked by inserting both). It is replaced by a lexer-based scan that also covers `morton.rs`
  and bans floats and hash containers from Class I production code.
* **Doc inaccuracies.** `RingUpdate::levels`/`is_empty` said unmoved rings are absent, but
  `full_load` lists every ring; the performance note implied one-chunk moves at h = 1.

Open contract point (not a deviation, not fixed here): the dense toroidal table implied by
§12's per-axis slot rule exceeds 05 §4.6's residency-table budget at MID and HIGH (see "Known
limitations").

Not applicable to this crate (they belong to `vx-voxel`): raw-mode bricks, generation wrap,
exposure rules, AADF caps and extent clipping.

## Interpretations and additions (not deviations)

* **View input.** The view is the LOD-0 voxel containing the camera (`IVec3`); its chunk at LOD k is
  `view >> (6 + k)`.
* **Level count.** `LodPolicy` has exactly ADR 0020 §12's five fields, so the number of rings is an
  argument of `ClipmapRings::new` (1..=16, keys' `lod` 0..=15); `TierPreset` carries it.
* **Extra validation.** Besides ADR 0020's two checks (`Annular`, nesting), validation rejects
  zero resolutions, a vfov that is not finite or not in (0, π), a q that is not finite or not
  positive, and D or R above `MAX_RING_RADIUS` (overflow guard). These make the formulas well
  defined.
* **Exact D.** ADR 0020's real-number formula is evaluated exactly (see above), not in floating
  point.
* **Release order.** ADR 0020 requires "no chunk requested before its parent"; this crate also
  orders releases fine to coarse so that no parent is released while a child is resident.
* **Local chunk key.** `ChunkCoord` mirrors `vx-voxel`'s `ChunkKey` (not on this branch) and must
  order identically; a cross-crate equality test belongs to a crate that depends on both
  (`vx-world`, M2).
* **Enumeration bounds.** `union_chunks` takes the world's vertical extent in chunks (the window is
  a column window) and lists only chunks that contain an `i32` voxel.
* **Field names.** ADR 0020 §12's names are used (`q`, `hysteresis_chunks`); ARCHITECTURE §5.2 and
  ADR 0007 §1 still say `px_per_voxel_at_handoff` and `hysteresis`. ADR 0020 says ARCHITECTURE is
  updated at the M1 freeze.

## Deviations from ADR 0020

None. Open points found while implementing are listed under "Known limitations".

## Known limitations and NOT IMPLEMENTED

* **Tier presets are PROVISIONAL** (M8 ADR). The hysteresis value is a placeholder, and the
  internal-resolution question above is open.
* **Rings are cubes in chunk space, including y** (ADR 0020 §12's slot rule is per axis, so a dense
  toroidal table has 2R + 1 slots in y too). At 8 bytes per entry and the presets' h = 1 a dense
  table set would take 0.90 MiB × 7 = 6.3 MiB (LOW), 5.75 MiB × 6 = 34.5 MiB (MID) and
  42.3 MiB × 5 = 211.5 MiB (HIGH), against 05 §4.6's 29 MB for all tiers (128 × 32 × 128 × 8 B ×
  7 levels); computed, not measured. Clipping rings to the world's vertical extent is not
  specified by ADR 0020 and is not done here; `vx-world` (M2) and `vx-gpu` (M3) must decide it,
  or a revision of ADR 0020 must (open point raised by the independent review).
* **NOT IMPLEMENTED (absent): distance → LOD selection.** The crate gives `d_k`, but no function
  that maps a distance to its LOD ("LOD k from `d_k` out to `d_{k+1}`, LOD 0 also on [0, `d_0`]");
  ADR 0020 §12 does not say which LOD owns a distance of exactly `d_k`, so such a function would
  fix a convention the ADR has not. Consumers compare against `handoff_distance_m` themselves
  until an ADR revision decides the boundary.
* **NOT IMPLEMENTED (absent, not stubbed): `Annular` windows.** Rejected until an ADR defines them
  (05 §4.1's LOW option).
* **NOT IMPLEMENTED (absent): ADR 0007 §1's other rendering rules.** Continuing a ray into coarser
  rings with dithered transition bands (01 §6.5) and reading interior bricks of shell-only LODs as
  uniform solid (c-gpu L4) belong to clipmap traversal and the world store (`vx-raycast`,
  `vx-world`, `vx-render`; M2/M3). This crate provides only `finest_lod_containing` and the ring
  geometry (including the one-chunk transition margin in R).
* **NOT IMPLEMENTED (absent): field-activity radii** (ARCHITECTURE §5.2, §6.1). Their values are
  TODO in ARCHITECTURE §6.1 and no ADR defines their type; only the simulation window exists.
* **NOT IMPLEMENTED (absent): clamping gameplay rays to the simulation window** (ADR 0007 §4). That
  is `vx-raycast`'s job; it can use `SimWindow::union_contains`.
* **Workspace crate-graph test** (ADR 0003 Verification) is not part of this crate; only this
  crate's own manifest is checked.
* `union_chunks` cost grows with `hw²` and the vertical range; the caller bounds them (a
  `u32::MAX` half-width would enumerate about 2⁵² columns).
