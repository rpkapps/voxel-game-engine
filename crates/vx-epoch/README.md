# vx-epoch

Presentation epochs: the record a tick of voxel edits hands to the renderer, the light and the
audio. This crate implements **ADR 0021 revision 6, stage A**: the epoch record (§2), its
validation (VR1–VR10), production at T9 without the log (§5), the fragment algebra, `merge`,
`fold` and image normalization (§8.2–§8.4, §8.6), the reference consumer `Mirror` (§8.5), the
canonical stream, digest and decoder (§10.2, §10.3) and the access control (§10.4). Stage B (the
log of §6, `flush`/`settle`, consumers) is not implemented; see "Not implemented" below.

* Layer L1. Dependencies: `vx-core` (XXH64 `StableHasher`) and `vx-voxel` only; no
  dev-dependencies, no third-party crates. `#![forbid(unsafe_code)]`; every public item has a doc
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
| V1 image coherence (P5) | `tests/coherence.rs`: `v1_image_coherence_on_random_streams` (4 seeds × 24 ticks of random edits on a 3 × 2 × 3-chunk world with Uniform, layered Node and empty chunks; `merge(I(N−1), E(N))` and `fold(I(0), …, E(N))` equal I(N) byte for byte; coverage asserted: same-apply reuse, empty applies, Uniform → Node, Uniform → Empty, Node → Empty → Node in one tick, EXPOSURE inside Uniform chunks), `v1_v2_on_a_world_built_empty`; `tests/errors.rs`: `v1_directed_uniform_to_empty_and_node_empty_node_in_one_tick`. **STUB:** `v1_on_fixture_sub_extents` (`#[ignore]`, needs `vx-fixtures`) |
| V2 mirror = world (I5) | `v2_mirror_content_hash_equals_world`, `v1_v2_on_a_world_built_empty` |
| V3 sequential equivalence (P3) | `v3_sequential_equivalence_on_real_epochs` (windows of 2 and 3 epochs: state and `effect()`), `v3_directed_changed_or_kept_then_retired` |
| V4 per key | `tests/exhaustive.rs`: `v4_exhaustive_per_key_matches_the_model` |
| V4 two keys | `src/tests/two_key.rs`: `v4_two_key_extension_matches_the_model` |
| V4/V9/V10 P1 counterexample | `tests/errors.rs`: `v9_v10_p1_counterexample_is_an_id_error` |
| V5 associativity | `v5_associativity_on_real_epochs` (left, right, random bracketings, binary counter) |
| V6 same-pass reuse | `v6_same_pass_reuse` |
| V7 multi-apply ticks (P6) | `v7_multi_apply_ticks_equal_the_fold_of_per_apply_transitions` |
| V8 producer guards | `tests/errors.rs`: `v8_*` (skipped, reordered, late and duplicate reports; `finish_tick` with an unreported apply; a tick gap; a repeated tick; an image inside an open tick; the correct sequence passes) |
| V9 validation | `src/tests/validation.rs`: `v9_vr1_*` … `v9_vr10_*` (each rule with and without the extent; extent-only cases checked to pass without it), `v9_rule_order` |
| V10 merge errors | `tests/errors.rs`: `v10_not_contiguous_and_image_on_the_right`, `v10_each_lifetime_violation` (15 cases), `v10_normalization_errors` (`UniformMismatch` by id, generation, material and changed content; `MissingContent`) |
| V11 digest | `tests/golden.rs`: `v11_golden_image_stream_and_digest`, `v11_golden_transition_stream_and_digest`; `tests/coherence.rs`: `v11_per_tick_digests_do_not_depend_on_chunk_order` |
| V12 round trip and rejections | `v12_round_trip_of_every_epoch_image_and_fold`; `tests/errors.rs`: `v12_malformed_streams_are_rejected`, `v12_streams_breaking_each_rule_are_rejected` |
| V16 access | `tests/access_scan.rs` (5 tests), the compile-fail doctests of `src/lib.rs` |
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

**Test record (2026-12-16, this machine: 4-core Xeon, AVX-512).** `CARGO_BUILD_JOBS=2 cargo test
-p vx-epoch` (debug and `--release`): 54 tests pass (13 unit, 5 `access_scan`, 11 `coherence`,
17 `errors`, 1 `exhaustive`, 2 `golden`, 3 compiling doctests and 2 compile-fail doctests), 1
ignored (the STUB above; `cargo test --release -p vx-epoch --test errors -- --ignored` fails by
design). `cargo +nightly-2026-12-01 test -p vx-epoch --doc`: 5 pass, with the compile-fail error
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
* **STUB:** V1 on the fixture sub-extents of W-TG, W-CITY and W-RUB-M1 needs `vx-fixtures`, which
  is not on this branch's base: `tests/errors.rs::v1_on_fixture_sub_extents` is `#[ignore]`d
  and fails by design. V1 runs on the small worlds of `tests/coherence.rs` meanwhile.
* M4 parts (bodies, despawns, audio events) are absent: the record has the voxel part only.
* The JSON form (`vx-ctl`, M7) is not written here.
* Stable rustdoc does not check `compile_fail` error codes; `tests/access_scan.rs` pairs each
  compile-fail doctest with a compiling twin, and `cargo +nightly-2026-12-01 test -p vx-epoch
  --doc` checks the code E0599.

**Not measured:** any timing of the producer, `merge`, `fold`, the decoder or the `Mirror`
(B-EPOCH-1, V19); allocations per tick (V17); epoch sizes against ME-5. Test durations are
recorded only as test-run facts, not as performance results.
