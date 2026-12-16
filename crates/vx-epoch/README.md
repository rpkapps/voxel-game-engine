# vx-epoch

Presentation epochs: the record a tick of voxel edits hands to the renderer, the light and the
audio. This crate implements **ADR 0021 revision 6, stage A**: the epoch record (§2), its
validation (VR1–VR10), production at T9 without the log (§5), the fragment algebra, `merge`,
`fold` and image normalization (§8.2–§8.4, §8.6), the reference consumer `Mirror` (§8.5), the
canonical stream, digest and decoder (§10.2, §10.3) and the access control (§10.4). Stage B (the
log of §6, `flush`/`settle`, consumers) is not implemented; see "Not implemented" below.

* Layer L1. Dependencies: `vx-core` (XXH64 `StableHasher`) and `vx-voxel` only; the tests also
  use the workspace's `vx-fixtures` and `vx-jobs` (`[dev-dependencies]`, added by the review for
  V1 on the fixtures); no third-party crates. `#![forbid(unsafe_code)]`; every public item has a doc
  comment.
* Deterministic: every list is key-sorted (`Ord` of the key types = ADR 0020 §1's Morton order);
  the `Mirror` uses `BTreeMap`; no `HashMap`, clock, thread id or consumer state reaches an epoch,
  a digest or a work meter (V11, V18).
* Ids stay out of reach: epoch fields are private; contents are read through the trait
  `vx_epoch::epoch_read::EpochRead`, which is re-exported nowhere, and only allow-listed crates
  may name it (V16).

## API overview

| module | main items |
|---|---|
| `record` | `Epoch` (`from: Option<u64>`, `to`, a `VoxelPart`; fields private), `VoxelPart` (`retired`, `changed`, `kept`, `entries`, `payloads`, `payload(&Changed)`), `Changed` (`key`, `id`, `generation`, `mask`, `born`, `content`), `Kept` (`key`, `id`, `generation`, `flags`, `uniform`), `BrickContent {Uniform(m), Payload {offset, len}}`, `EXPOSURE = 1`, `REPRESENTATION = 2`. `Debug` of `Epoch`/`VoxelPart` prints `from`, `to` and list lengths only. |
| `validate` | `Epoch::validate(&Extent)` (VR1–VR10), `Epoch::validate_without_extent()` (the rules that need no extent), `Rule::{Vr1..Vr10}`, `ValidationError {rule, detail}` (no key, id or generation) |
| `canonical` | `Epoch::from_canonical_bytes(&[u8], &Extent) -> Result<Epoch, DecodeError>` (parses §10.2, then `validate`, in every build), `DecodeError` |
| `epoch_read` | `trait EpochRead { from, to, voxel, canonical_bytes, digest }` (implemented by `Epoch`; **not re-exported**) |
| `merge` | `merge(&x, &y) -> Result<Epoch, MergeError>`, `fold(&[Arc<Epoch>])` (left fold), `MergeError {NotContiguous, ImageOnRight, Lifetime {key}, Id, UniformMismatch {key}, MissingContent {key}}` |
| `epoch_reference` | `Mirror::{new, extent, to, entries, bricks, brick, same_state, apply, effect, ack, content_hash_stream, content_hash}`, `MirrorBrick`, `MirrorContent`, `Effect`, `MirrorError` (**not re-exported**) |
| `producer` | `EpochProducer::{unlogged, extent, tick, add_apply, finish_tick, image, work_meter, stats}`, `TickMeter {records, payload_bytes, applies}`, `ProducerStats {images_built}` (`#[non_exhaustive]`) |

The crate root re-exports `DecodeError`, `MergeError`, `fold`, `merge`, `EpochProducer`,
`ProducerStats`, `TickMeter`, the record types, `Rule`, `ValidationError` and
`vx_voxel::LogicalEntry`.

`vx-voxel` gained ADR 0021 §5's additions for this crate: `PresentationDelta::apply_seq()`,
`LogicalEntry` (`from_value`), the module `vx_voxel::epoch_view` with the trait
`PresentationView` (`apply_seq`, `extent`, `entry`, `brick`, `for_each_chunk`,
`for_each_brick`; implemented by `VoxelWorld`; not re-exported) and `N2_IN_MORTON_ORDER`.
`VoxelWorld` also has `VoxelQuery::brick` and `VoxelGridView::{entry, extent}`: with those traits
in scope, call `PresentationView::brick(&world, key)` (UFCS).

Usage (abridged; the full example is a doctest in `src/lib.rs`):

```rust,ignore
let mut producer = EpochProducer::unlogged(&world, 0);
let i0 = producer.image(&world);                 // I(0)
let r = world.apply(1, &ops);
producer.add_apply(&r.delta, &world);           // every apply, in order
let e1 = producer.finish_tick(1, &world);       // E(1), at T9
assert_eq!(merge(&i0, &e1)?.canonical_bytes(), producer.image(&world).canonical_bytes());
```

## Contract mapping (ADR 0021 → code)

| ADR 0021 | code |
|---|---|
| §2 record, lists, flags | `record` |
| §2 VR1–VR10, with and without the extent | `validate` (checks in rule order; the first failure is reported) |
| §5 production: per-apply fragments (§8.4), T9 read of ids, generations, content and entries, `REPRESENTATION`, guards on `apply_seq` and `tick` | `producer::EpochProducer::{add_apply, finish_tick}` |
| §5 work meter and presentation counters | `TickMeter` (E(tick) only), `ProducerStats` |
| §8.2 fragment, composition table, encoding | crate-internal `merge::Frag::{compose, retired, in_changed, in_kept}`, `merge::encode` |
| §8.3 normalization of an image result | crate-internal `merge::normalize` |
| §8.5 reference consumer (steps 1–7, `effect`, `ack`) | `epoch_reference::Mirror` |
| §8.6 P1–P6 | tests (below); `merge` checks VR6 in every build (`MergeError::Id`) and the extent-free rules in debug builds (panic) |
| §10.2 canonical stream, §10.3 digest and decoder | `canonical` (`EpochRead::{canonical_bytes, digest}`, `Epoch::from_canonical_bytes`) |
| §10.4 access | `epoch_read` and `epoch_reference` re-exported nowhere; `tests/access_scan.rs`; compile-fail doctests in `src/lib.rs` |
| §5 `vx-voxel` additions | `vx_voxel::{PresentationDelta::apply_seq, LogicalEntry, epoch_view}` |

## Tests (Verification item → test)

Every test names its Verification item in its doc comment.

| V item | test |
|---|---|
| V1 image coherence (P5) | `tests/coherence.rs`: `v1_image_coherence_on_random_streams` (4 seeds × 24 ticks of random edits on a 3 × 2 × 3-chunk world with Uniform, layered Node and empty chunks; `merge(I(N−1), E(N))` and `fold(I(0), …, E(N))` equal I(N) byte for byte; coverage asserted: same-apply reuse, empty applies, Uniform → Node, Uniform → Empty, Node → Empty → Node in one tick, EXPOSURE inside Uniform chunks), `v1_v2_on_a_world_built_empty`; `tests/errors.rs`: `v1_directed_uniform_to_empty_and_node_empty_node_in_one_tick`; `tests/fixture_coherence.rs`: `v1_v2_on_fixture_sub_extents` (W-TG, W-RUB-M1, W-CITY sub-extents, added by the review; replaces the implementer's STUB) |
| V2 mirror = world (I5) | `v2_mirror_content_hash_equals_world`, `v1_v2_on_a_world_built_empty`, `v1_v2_on_fixture_sub_extents` |
| V3 sequential equivalence (P3) | `v3_sequential_equivalence_on_real_epochs` (windows of 2 and 3 epochs: state and `effect()`), `v3_directed_changed_or_kept_then_retired` |
| V4 per key | `tests/exhaustive.rs`: `v4_exhaustive_per_key_matches_the_model` |
| V4 two keys | `src/tests/two_key.rs`: `v4_two_key_extension_matches_the_model` |
| V4/V9/V10 P1 counterexample | `tests/errors.rs`: `v9_v10_p1_counterexample_is_an_id_error` |
| V5 associativity | `v5_associativity_on_real_epochs` (left, right, random bracketings, binary counter) |
| V6 same-pass reuse | `v6_same_pass_reuse` |
| V7 multi-apply ticks (P6) | `v7_multi_apply_ticks_equal_the_fold_of_per_apply_transitions` |
| V8 producer guards | `tests/errors.rs`: `v8_*` (skipped, reordered, late and duplicate reports; `finish_tick` with an unreported apply; a tick gap; a repeated tick; an image inside an open tick; the correct sequence passes) |
| V9 validation | `src/tests/validation.rs`: `v9_vr1_*` … `v9_vr10_*` (each rule with and without the extent; extent-only cases checked to pass without it), `v9_rule_order`, `v9_vr9_image_node_without_a_brick` (review finding F1) |
| V10 merge errors | `tests/errors.rs`: `v10_not_contiguous_and_image_on_the_right`, `v10_each_lifetime_violation` (15 cases), `v10_normalization_errors` (`UniformMismatch` by id, generation, material and changed content; `MissingContent`) |
| V11 digest | `tests/golden.rs`: `v11_golden_image_stream_and_digest`, `v11_golden_transition_stream_and_digest`; `tests/coherence.rs`: `v11_per_tick_digests_do_not_depend_on_chunk_order` |
| V12 round trip and rejections | `v12_round_trip_of_every_epoch_image_and_fold`; `tests/errors.rs`: `v12_malformed_streams_are_rejected`, `v12_streams_breaking_each_rule_are_rejected`; `tests/review_directed.rs`: `decoder_fuzz_*` (review) |
| V16 access | `tests/access_scan.rs` (6 tests; `v16_scans_see_through_include_path_and_symlinks` added by the review, finding F2), the compile-fail doctests of `src/lib.rs` |
| V18 determinism (stage A: no consumers) | `v18_digests_and_meters_do_not_depend_on_images_or_consumers` |
| §8.3 literal reading (deviation 2) | `tests/errors.rs`: `literal_normalization_keeps_a_brick_of_a_chunk_set_to_empty` |

**Independent references.** `tests/common/mod.rs` has a §10.2 stream writer written from the ADR
text (it shares no code with the crate) and an ADR 0020 §4 entry encoder; the golden streams of
`tests/golden.rs` are written byte by byte, and their pinned digests
(`0x46DD_63C9_3139_08E1` for I(0), `0x60E4_7C8D_BC08_F343` for E(1)) were cross-checked with
the model's own pure-Python XXH64 (`epoch_model.xxh64` after its `check_xxh64()` self-test) over
the same bytes. The per-key check composes fragments with a table written in the test from
§8.2.

**Model counts.** Both V4 checks reproduce the model's counts exactly
(`python3 -I docs/research/prototypes/proto-adr0021/epoch_model.py`):

* per key: 87 net records, 7,569 pairs (4,264 merge errors, all sound), 13,781 homomorphism
  checks, 658,503 triples (656,607 equal; the rest error on one side with no valid state);
* two keys, generations mod 2 and mod 4 (identical): 204,800 apply sequences (36,450 distinct),
  109,350 windows, 36,450 P6 ticks, same-apply id reuse in 17,146 applies, 14,068 windows that
  retire an id at one key that is born at the other, 4,420 REPRESENTATION and 3,722 EXPOSURE
  records. The model's chunk has 2³ bricks, the engine's 512: the test store reproduces the
  model's chunk as the sub-block {0,1}³ (exposure stays inside it), and the 504 other bricks of
  the Uniform start add 504 REPRESENTATION records to each of the 728 distinct converting ticks
  (366,912, checked); the 4,420 above count the sub-block only.

**Mutation proofs** (2026-12-16; each mutation applied alone, then reverted):

| # | mutation | failing tests |
|---|---|---|
| M1 | §8.2 compose: mask replaced instead of ORed | V4 per key, V4 two keys, V1, V2, V3 (both), V5, V7, V10 lifetime, V12, V18 |
| M2 | compose: `born` not ORed | V4 per key, V4 two keys, V2, V3, V5, V12 |
| M3 | compose: flags replaced instead of ORed | V4 per key, V4 two keys, V3, V5, V7 |
| M4 | compose: the older content kept over the newer | V4 per key, V4 two keys, V1 (three tests), V3, V5, V7 |
| M5 | compose: no lifetime check | V4 per key, V10 lifetime |
| M6 | `merge`: VR6 check removed | `v9_v10_p1_counterexample_is_an_id_error` |
| M7 | `Mirror`: a retirement not recorded in `dirty` (revision 1's mirror) | V4 per key, V4 two keys, V3 (both) |
| M8 | `Mirror`: change mask replaced instead of ORed | V4 per key, V3 |
| M9 | `Mirror`: dirty records of keys born and retired in a window kept | V4 per key, V4 two keys, V3, V6 |
| M10 | producer: REPRESENTATION records of unlisted bricks omitted | V4 two keys, V1, V5, V7, V11 golden E(1) |
| M11 | digest with seed 1 instead of 0 | V11 golden (both), V5 |
| M12 | `pub use epoch_read::*;` in `lib.rs` | the compile-fail doctest, V16 `pub use` scan |
| M13 | `vx-voxel`: `for_each_brick` in N2 order instead of Morton order | V1 (three tests), V2, V3, V5, V7, V11 golden E(1), V12, V18, the example doctest |
| M14 | encoding drops `retired (K1, x)` when x is born at K2 (the model's cross-key control) | V4 two keys, V1 (three tests), V2, V3, V5, V6, V12 |

The mutations are applied by a throwaway script (not in the repository) that replaces one exact
source string, runs `CARGO_BUILD_JOBS=2 cargo test -p vx-epoch --no-fail-fast` and restores the
file with `git checkout`; every mutation made the run fail (exit 101), none failed to compile.

**Test record of the implementation (2026-12-16, before the review; this machine: 4-core Xeon,
AVX-512; the review's record is in "Independent review" below).** `CARGO_BUILD_JOBS=2 cargo test
-p vx-epoch` (debug and `--release`): 54 tests pass (13 unit, 5 `access_scan`, 11 `coherence`,
17 `errors`, 1 `exhaustive`, 2 `golden`, 3 compiling doctests and 2 compile-fail doctests), 1
ignored (the V1 fixture STUB, since replaced by the review's `tests/fixture_coherence.rs`). `cargo +nightly-2026-12-01 test -p vx-epoch --doc`: 5 pass, with the compile-fail error
codes checked. No test is slow enough to be `#[ignore]`d (all run in every `cargo test`).

## Deviations and interpretations

1. **`gen` → `generation`.** ADR 0021 names the field `gen`; `gen` is a reserved keyword in
   Rust 2024, so the field and accessor are `generation`.
2. **§8.3, literal reading (pinned).** If an image x holds a live brick in a chunk that a valid
   transition y sets to Empty without retiring the brick, the `Mirror` applies x then y (it does
   not compare entries with bricks), so P1 promises a valid `merge(x, y)`; literal normalization
   keeps the brick as a born `changed` record in a non-Node chunk, which breaks VR9. `merge`
   returns that invalid image in release builds and its debug self-check panics. The producer
   never emits such a y (`vx-voxel` retires every brick of a chunk it empties). Pinned by
   `literal_normalization_keeps_a_brick_of_a_chunk_set_to_empty`.
3. **VR7 and Uniform entries.** A Uniform entry whose id block `base..base + 512` contains
   `u32::MAX` (base > `MAX_UNIFORM_BASE`) fails VR7 ("no id is `u32::MAX`"). A stream cannot
   carry one (ADR 0020 §4's `from_bits` rejects it: `DecodeError::InvalidEntry`).
4. **Stage-A producer API.** `EpochProducer::unlogged(&view, tick0)` and
   `EpochProducer::image(&view)` (builds I(tick) directly; panics inside an open tick) stand in
   for stage B's `new(&view, tick0, log)` and the log's image slot and requests.
5. **`Mirror::apply`** validates its input against its extent in every build
   (`MirrorError::Invalid`); after any error the mirror's state is unspecified (apply a clone to
   keep it).
6. **`DecodeError`** names `Truncated`, `TrailingBytes`, `UnknownFormat`, `UnknownTag {what,
   value}`, `BadBool` (a `born` byte other than 0 or 1), `InvalidEntry` (an entry `u64` that ADR
   0020 §4's `from_bits` rejects, kind 3, or a Node with a non-zero reference) and
   `Invalid(ValidationError)`.
7. **`fold`** of an empty slice panics; `fold` of one epoch returns a copy.
8. **VR9** requires `from < to` as the ADR says; the model checks `from <= to`.
9. **`EpochRead`** also carries `from()` and `to()` (the ADR lists the lists, `canonical_bytes`
   and `digest`).

## Not implemented (stage B and later)

* **STUB / NOT IMPLEMENTED:** the log of §6 (publication, stash, retention, `Lagged`, image
  slot and requests), `flush` and `settle`, consumers. Hence V8's `flush`/`settle` cases, V13,
  V14, V15, V17 (allocation counting), V18 with consumers and held locks, and V19 (B-EPOCH-1)
  are not implemented. `EpochProducer` has no log field yet; stage B adds it without changing a
  stage-A signature (see `src/producer.rs`).
* M4 parts (bodies, despawns, audio events) are absent: the record has the voxel part only.
* The JSON form (`vx-ctl`, M7) is not written here.
* Stable rustdoc does not check `compile_fail` error codes; `tests/access_scan.rs` pairs each
  compile-fail doctest with a compiling twin, and `cargo +nightly-2026-12-01 test -p vx-epoch
  --doc` checks the code E0599.

**Not measured:** any timing of the producer, `merge`, `fold`, the decoder or the `Mirror`
(B-EPOCH-1, V19); allocations per tick (V17); epoch sizes against ME-5. Test durations are
recorded only as test-run facts, not as performance results.

## Independent review (AGENTS.md rule 8, 2026-12-16)

A second agent reviewed the implementation (commit `ba10b64`) merged into the base `e02129e`
(merge commit `f3e5305`, no conflict). It read ADR 0021 revision 6 and the code, wrote its own
reference from the ADR alone **before** reading the implementer's tests, compared the two on
random and adversarial inputs, and then attacked the items below.

**The reference** (`tests/review/reference.rs`, no code shared with `src/`): plain records
(`RefEpoch`); §10.2's stream written from the ADR's table (`encode`, `decode`); VR1–VR10 in rule
order (`ref_validate`); §8.5's consumer as a per-key state and `dirty` (`ref_apply`); §8.2's
encoding of the effect (`effect_epoch`), so a window's expected fold is "apply one by one, then
encode the effect" (P3); §2's image of a state (`image_of`); world snapshots read through
`vx-voxel`'s ordinary public API (not `PresentationView`) with generations tracked by ADR 0020
§6's rules (`snapshot`, `track_generations`); and per-apply transitions built from snapshots and
the apply's `EditReport` (`apply_transition`).

**Tests added by the review**

| file | tests | what |
|---|---|---|
| `tests/review_independent.rs` | `producer_epochs_and_images_equal_the_reference` | 6 seeds × 30 ticks on a 2 × 2 × 2-chunk world (Uniform, mixed, sparse and empty chunks) and on a world built empty: every E(N) equals the reference's fold of its per-apply transitions (P6), every I(N) the reference image, digests are XXH64 (seed 0) of the reference stream, and the reference's content hash equals the world's. Coverage asserted (counts of the run): lists 5,548 retired, 6,448 born, 4,404 changed, 1,834 EXPOSURE, 5,560 REPRESENTATION, 112 entries; same-pass reuse 15, Uniform → Node 11, Uniform → Empty 1, Node → Empty → Node in a tick 1, net-zero applies 92, changed-and-restored 10, EXPOSURE inside Uniform chunks 68, empty ticks 37, ticks with 3+ applies 45 |
| | `folds_and_mirror_effects_equal_the_reference` | 160 random windows in random bracketings: `merge`/`fold` equal the reference over the engine's epochs and over the per-apply chain; onto I(a − 1) they equal I(b) (P5); the engine's `Mirror` holds the reference's bricks and content hash and reports its effect, one by one and folded |
| | `perturbed_windows_obey_p1_p3_p4_and_validation` | 1,200 windows with one record perturbed in 14 ways: the decoder's verdict equals `ref_validate`'s (rules hit: VR1 4, VR2 17, VR3 4, VR6 76, VR10 21); whenever the reference consumer admits the pair, `merge` succeeds and equals it (588 cases); whenever `merge` fails, the consumer refuses (213); 25 cases are F3 below |
| | `huge_epochs_equal_the_reference` | a 4 × 1 × 4-chunk Uniform world carved whole (8,192 retired), refilled (8,192 born), half carved and half recoloured in two applies, an empty tick, refilled again; every tick and all 15 windows equal the reference |
| | `generation_wrap_keeps_the_change` | one brick's content toggles in 65,536 applies over two ticks, so id, generation and content return to their values at I(1); E(2), E(3) and their fold still list it as changed, and the `Mirror`'s effect is `chg` |
| `tests/review_directed.rs` | `f3_control_*`, `f3a_*` … `f3d_*` | F3 below (pinned behaviour) |
| | `vr6_does_not_cover_the_implied_ids_of_an_image` | note N1 below (pinned) |
| | `empty_epochs_and_folds` | empty ticks merge as the identity on both sides; an empty world's image; `fold` of one epoch is a copy, of none panics (deviation 7) |
| | `decoder_fuzz_truncations` | every strict prefix of 7 real streams (44,433 prefixes) is `Truncated`; a trailing byte is `TrailingBytes` |
| | `decoder_fuzz_byte_flips` | 147,299 mutated streams (every byte XOR 0x01, 0x80 and 0xFF, and 14,000 random changes of 1–3 bytes): no panic; the 51,149 accepted ones re-encode to themselves and pass the reference's VR1–VR10; the 88,505 rejected for a rule break the same first rule in the reference; for the 25,468 that decode against a larger extent, `validate(x)` and `validate_without_extent()` agree with the reference (VR9's and VR10's extent-only parts reached: 1,126 and 1,364) |
| | `decoder_fuzz_huge_counts` | u32::MAX and true + 1 in every list count and payload length: rejected, without an allocation sized by the count (the decoder caps capacity by the bytes left) |
| `tests/fixture_coherence.rs` | `v1_v2_on_fixture_sub_extents` | V1 and V2 on W-TG, W-RUB-M1 and W-CITY sub-extents (the fixture crate's default sub-boxes), 14 ticks each; replaces the implementer's STUB. Reached: same-pass reuse 16, Node → Empty → Node 3, net-zero applies 6. The fixtures have no Uniform chunk (vx-fixtures README), so the Uniform cases are reached only on the small worlds above |
| `tests/access_scan.rs` | `v16_scans_see_through_include_path_and_symlinks` | F2 below |
| `src/tests/validation.rs` | `v9_vr9_image_node_without_a_brick` | F1 below |

`vx-voxel`'s `tests/source_scan.rs` gained `scans_see_through_include_path_and_symlinks` (F2).

**Findings**

| # | severity | finding | status |
|---|---|---|---|
| F1 | low | VR9: an image with a Node entry that lists no brick passed `validate`, `validate_without_extent` and the decoder. No state has such an image (ADR 0020 §5: a Node left without a non-empty brick becomes Empty), so it is outside VR9's image shape. The implementer's V12 test used such an image as its valid base | **Fixed** (`validate.rs`); `v9_vr9_image_node_without_a_brick` fails without the fix (checked by reverting it once: `(None, None)` instead of `Vr9`); V12's base image now holds a brick |
| F2 | medium | §10.4's source scans (`tests/access_scan.rs` here, `tests/source_scan.rs` in `vx-voxel`) read only `.rs` files by text, so code brought in by `include!` (a `.txt` file, another crate's file, `concat!(env!("OUT_DIR"), ..)`), by `#[path = ".."]` (also inside `cfg_attr`) or through a symlink escaped both the name scan and the `pub use` scan | **Fixed** in both scans: such an `include!` or `path` is an offender unless it is one string literal naming a regular `.rs` file of the same crate, and every symlink under `crates/` is one (not followed). The new tests plant six evasions (and a clean crate using the same forms legitimately); run against the scanners before the fix, both flag none of the six |
| F3 | ADR gap (contract deviation, not changed in code) | §8.5's consumer admits, after an image, transitions that disagree with the image's representation, and for those `merge(image, y)` cannot equal the state the consumer reaches, so P1/P3 do not hold: (a) a Uniform → Node conversion that omits bricks merges into a smaller valid image; (b) one that lists them as `EXPOSURE`-only is refused with `MissingContent`; (c) a Uniform chunk set Empty without retirements merges into an image without the bricks the consumer keeps; (d) Empty → Node without a born brick gives a brick-less Node image (invalid since F1: debug panic, release invalid image, like deviation 2). The producer never emits these (§5) | Pinned by `review_directed.rs` (`f3*`); erratum proposed: §8.5 step 2 / I4 should also require that every brick of a chunk leaving Uniform is listed as retired, changed or `REPRESENTATION`, that no brick remains in a chunk set Empty, and that a chunk set Node holds a brick (deviation 2 is the Node case of the second clause) |
| N1 | note (ADR gap) | VR6 does not make listed ids distinct from the ids an image implies for its Uniform chunks: such an image validates and decodes; the `Mirror` refuses it (`IdTwice`) | Pinned (`vr6_does_not_cover_the_implied_ids_of_an_image`); erratum proposed for VR6 |

**Checked without a finding:** the producer's epochs and images (above); the merge algebra
against the reference (above) and the V4 counts (re-run in release: per key 87 nets, 7,569
pairs, 4,264 errors, 13,781 homomorphism checks, 658,503 triples, 656,607 equal; two keys,
generations mod 2 and mod 4: 204,800 sequences, 36,450 distinct, 109,350 windows, 36,450 P6
ticks, 17,146 same-apply reuses, 14,068 cross-key windows, 4,420 REPRESENTATION and 3,722
EXPOSURE records, 366,912 REPRESENTATION records outside the sub-block, 728 conversions:
identical to `docs/research/prototypes/proto-adr0021/full_run.txt`); every lifetime violation
(the implementer's 15 cases, V4, and the perturbations); generation wrap; empty and huge epochs;
the decoder (fuzz above); no `unsafe`, float, `HashMap` or clock in `src/`.

**Remaining limits of the access scan** (not fixed; a text scan cannot see them): a
`#[macro_export]` macro or a blanket supertrait defined in an allowed crate that hands out
`EpochRead`'s methods, a workspace proc-macro that assembles the names, and an alias plus a glob
`pub use` in a future allowed crate. The compile-fail doctests catch a re-export from `vx-epoch`
itself.

**Review test record (2026-12-16, this machine: 4-core Xeon, AVX-512; all on the final tree,
commands with `CARGO_BUILD_JOBS=2`).** The 1-minute load average was 2.9–5.9 during these runs
(other work on the machine), so the durations below are load-affected and are not results.

* `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings`: pass.
* `cargo test --workspace` (debug): 862 passed, 0 failed, 23 ignored (210 s).
* `cargo test -p vx-epoch --release -- --include-ignored --nocapture`: 68 tests (14 unit, 6
  `access_scan`, 11 `coherence`, 17 `errors`, 1 `exhaustive`, 1 `fixture_coherence`, 2
  `golden`, 11 `review_directed`, 5 `review_independent`) and 5 doctests pass, none ignored;
  every counter quoted above is identical in debug and release.
* `cargo test -p vx-voxel --release -- --include-ignored`: 126 passed, including gate 1's
  10⁶-op run (466 s under that load).
* `cargo check --workspace --all-targets --target x86_64-pc-windows-gnu`: pass.
* `cargo +nightly-2026-12-01 test -p vx-epoch --doc`: 5 pass (2 compile-fail, E0599 checked).
* No `vx-epoch` test is `#[ignore]`d; the slowest is `decoder_fuzz_byte_flips` (about 26 s in
  debug and about 14 s for all of `review_directed.rs` in release, both load-affected).
