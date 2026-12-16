# vx-epoch

Presentation epochs: the record a tick of voxel edits hands to the renderer, the light and the
audio. This crate implements **ADR 0021 revision 7** for M1, in two stages, plus revision 7's
changes ("Revision 7" below):

* **Stage A:** the epoch record (§2), its validation (VR1–VR10), production at T9 (§5), the
  fragment algebra, `merge`, `fold` and image normalization (§8.2–§8.4, §8.6), the reference
  consumer `Mirror` (§8.5), the canonical stream, digest and decoder (§10.2, §10.3) and the
  access control (§10.4).
* **Stage B:** the log without resets (§6): publication with `try_lock`, the producer's stash,
  `flush` and `settle`, retention (64 epochs; 24 + 8 MiB; W = 8), `Lagged`, the image slot and
  the waiting image (rule 5), overload, and the presentation counters of §5 item 4 and §10.1;
  the M1 consumer helpers of §7 (atomic, stream and lossy; no audio-event part); V13–V15 and
  V17–V18 as tests; and V19, B-EPOCH-1's M1 stage, as a `vx-bench` benchmark and an example
  that prints §12's counters as JSON.
* **Revision 7:** the ids reserved at the M1 freeze for the later parts (§3, module
  `reserved`) and the decoder's rule for them (`DecodeError::ReservedPart`, §10.3); the
  reference consumer's representation preconditions (§8.5 steps 2 and 6) and the merge's
  `MergeError::Representation` (§8.3); VR6 over an image's implied ids.

* Layer L1. Dependencies: `vx-core` (XXH64 `StableHasher`) and `vx-voxel` only. Dev-dependencies
  (tests, the benchmark and the example only): `vx-fixtures` and `vx-jobs` (fixture worlds and
  the job system their builder takes) and `vx-bench` (the harness, its counting allocator for
  V17, and its JSON and machine-description helpers for the example). All are workspace crates;
  no third-party crate. `#![forbid(unsafe_code)]`; every public item has a doc comment.
* Deterministic: every list is key-sorted (`Ord` of the key types = ADR 0020 §1's Morton order);
  the `Mirror` uses `BTreeMap`; no `HashMap`, clock, thread id or consumer state reaches an epoch,
  a digest or a work meter (V11, V18). The log uses `std::sync::Mutex` and atomics only; its
  counters and the producer's publication counters are presentation counters, never part of a
  work meter or a digest (§10.1).
* Ids stay out of reach: epoch fields are private; contents are read through the trait
  `vx_epoch::epoch_read::EpochRead`, which is re-exported nowhere, and only allow-listed crates
  may name it (V16).

## API overview

| module | main items |
|---|---|
| `record` | `Epoch` (`from: Option<u64>`, `to`, a `VoxelPart`; fields private), `VoxelPart` (`retired`, `changed`, `kept`, `entries`, `payloads`, `payload(&Changed)`), `Changed` (`key`, `id`, `generation`, `mask`, `born`, `content`), `Kept` (`key`, `id`, `generation`, `flags`, `uniform`), `BrickContent {Uniform(m), Payload {offset, len}}`, `EXPOSURE = 1`, `REPRESENTATION = 2`. `Debug` of `Epoch`/`VoxelPart` prints `from`, `to` and list lengths only. |
| `validate` | `Epoch::validate(&Extent)` (VR1–VR10), `Epoch::validate_without_extent()` (the rules that need no extent), `Rule::{Vr1..Vr10}`, `ValidationError {rule, detail}` (no key, id or generation) |
| `canonical` | `Epoch::from_canonical_bytes(&[u8], &Extent) -> Result<Epoch, DecodeError>` (parses §10.2, then `validate`, in every build), `DecodeError {Truncated, TrailingBytes, ReservedPart {tag}, UnknownFormat, UnknownTag {what, value}, BadBool, InvalidEntry, Invalid}`, `FORMAT` (1), `VOXEL_PART_TAG` (0x56) |
| `reserved` | revision 7's frozen ids (§3): `EVENT_PART_TAG` (0x41), `BODY_PART_TAG` (0x42), `ENVIRONMENT_PART_TAG` (0x45), `FIELD_PART_TAG` (0x46), `PLANE_PART_TAG` (0x50), `RESERVED_PART_TAGS`, `EVENT_KIND_BUILD_FX` (0x0100). Constants only: no part type, field or placeholder (§3 rule 1) |
| `epoch_read` | `trait EpochRead { from, to, voxel, canonical_bytes, digest }` (implemented by `Epoch`; **not re-exported**) |
| `merge` | `merge(&x, &y) -> Result<Epoch, MergeError>`, `fold(&[Arc<Epoch>])` (left fold), `MergeError {NotContiguous, ImageOnRight, Lifetime {key}, Id, UniformMismatch {key}, MissingContent {key}, Representation {chunk}}` |
| `epoch_reference` | `Mirror::{new, extent, to, entries, bricks, brick, same_state, apply, effect, ack, content_hash_stream, content_hash}`, `MirrorBrick`, `MirrorContent`, `Effect`, `MirrorError` (with `Representation {chunk}`, revision 7; **not re-exported**) |
| `producer` | `EpochProducer::{new, unlogged, log, extent, tick, add_apply, finish_tick, flush, settle, image, work_meter, stats}`, `TickMeter {records, payload_bytes, applies}`, `ProducerStats` (`#[non_exhaustive]`: images built, requests served by the slot or deferred, images waited and dropped, stash publishes, drops and drops by bytes, flush and settle publishes, flush lock misses, gap clears, stash epochs and bytes now and at peak, log peak bytes, largest epoch) |
| `log` | `EpochLog::{new, with_retention, retention, pull_since, get, image, request_image, image_requested, retained, slot_tick, stats, hold_lock}` (`new` returns `Arc<EpochLog>`), `Retention {max_epochs, queue_bytes, stash_bytes, min_window}` (`M1` = 64, 24 MiB, 8 MiB, 8; `check`), `Lagged {oldest_from}`, `LogStats` (`#[non_exhaustive]`), `LogLockHold`, `Epoch::byte_size()`, the record sizes `RETIRED_RECORD_BYTES` (20), `CHANGED_RECORD_BYTES` (36), `KEPT_RECORD_BYTES` (28), `ENTRY_RECORD_BYTES` (24) |
| `consumer` | `AtomicConsumer::{new, poll, freeze, frozen, switch, cursor, shown_to, is_waiting, is_idle, held_bytes, pending_epochs, stats}` with `AtomicPoll`, `Frozen {transition, restart, epochs}`, `AtomicStats`; `StreamConsumer::{new, poll, next_item, cursor, is_waiting, held_items, held_bytes, stats}` with `StreamItem {Image {image, lost}, Epoch}`, `StreamPoll`, `StreamStats`; `LossyReader::{new, get, read_range}` with `RangeError {Empty, NotRetained, NotPublished}`; `BinaryCounterFold::{new, push, take, is_empty, epochs, runs, byte_size, merges, clear}`; `upload_skip_allowed(shown_to, image_to, a_max)` |

The crate root re-exports `DecodeError`, `MergeError`, `fold`, `merge`, `EpochProducer`,
`ProducerStats`, `TickMeter`, `EpochLog`, `Lagged`, `LogLockHold`, `LogStats`, `Retention`,
`AtomicConsumer`, `BinaryCounterFold`, `LossyReader`, `StreamConsumer`, `StreamItem`, the record
types, `Rule`, `ValidationError` and `vx_voxel::LogicalEntry`.

`vx-voxel` gained ADR 0021 §5's additions for this crate: `PresentationDelta::apply_seq()`,
`LogicalEntry` (`from_value`), the module `vx_voxel::epoch_view` with the trait
`PresentationView` (`apply_seq`, `extent`, `entry`, `brick`, `for_each_chunk`,
`for_each_brick`; implemented by `VoxelWorld`; not re-exported) and `N2_IN_MORTON_ORDER`.
`VoxelWorld` also has `VoxelQuery::brick` and `VoxelGridView::{entry, extent}`: with those traits
in scope, call `PresentationView::brick(&world, key)` (UFCS).

Usage (abridged; the full stage-A example is a doctest in `src/lib.rs`):

```rust,ignore
// Stage A: one tick, without a log.
let mut producer = EpochProducer::unlogged(&world, 0);
let i0 = producer.image(&world);                 // I(0)
let r = world.apply(1, &ops);
producer.add_apply(&r.delta, &world);           // every apply, in order
let e1 = producer.finish_tick(1, &world);       // E(1), at T9
assert_eq!(merge(&i0, &e1)?.canonical_bytes(), producer.image(&world).canonical_bytes());

// Stage B: the log, a renderer-like consumer, the driver's flush.
let log = EpochLog::new();
let mut producer = EpochProducer::new(&world, 0, log.clone()); // puts I(0) in the slot
let mut renderer = AtomicConsumer::new(log.clone());
loop {
    for tick in due_ticks() {                    // 0, 1 or more ticks per iteration
        for ops in applies(tick) {
            let r = world.apply(tick, &ops);
            producer.add_apply(&r.delta, &world);
        }
        producer.finish_tick(tick, &world);      // publishes with try_lock, else stashes
    }
    producer.flush(&world);                      // once per iteration, also when no tick ran
    renderer.poll();                             // C2 (C1/C6: takes or requests an image)
    if let Some(f) = renderer.freeze() { upload(&f.transition); }       // C3
    if uploads_resident() { if let Some(f) = renderer.switch() { show(&f) } } // C4
}
producer.settle(&world);                         // after the last tick
```

## Contract mapping (ADR 0021 → code)

| ADR 0021 | code |
|---|---|
| §2 record, lists, flags | `record` |
| §2 VR1–VR10, with and without the extent | `validate` (checks in rule order; the first failure is reported) |
| §3 the ids reserved at the M1 freeze (revision 7) | `reserved` (constants only) |
| §5 production: per-apply fragments (§8.4), T9 read of ids, generations, content and entries, `REPRESENTATION`, guards on `apply_seq` and `tick` | `producer::EpochProducer::{add_apply, finish_tick}` |
| §5 item 1: the producer of a log, I(tick0) in the slot | `EpochProducer::new` (one producer per log; a second panics) |
| §5 work meter and presentation counters (item 4) | `TickMeter` (E(tick) only), `ProducerStats`, `LogStats`, the consumers' `*Stats` |
| §6 rule 1: one `Mutex`, the request flag an `AtomicBool` outside it, pulls reserve before they lock | `log::EpochLog` (`inner`, `image_requested`, `pull_since`) |
| §6 rule 2: `publish` with `try_lock`, the stash, evicted epochs dropped after unlock, `flush` (`try_lock`), `settle` (`lock`), a poisoned lock used as is | `producer::Publisher::{publish, drain}` (crate-internal; `finish_tick` publishes), `EpochProducer::{flush, settle}`, `log::{lock, try_lock}` |
| §6 rule 3: retention by count and bytes with W, stash drops, gap clears | `Publisher::{drain, trim_stash}`, `Retention`, `Epoch::byte_size` |
| §6 rule 4: the memory bound | checked by V13's tests and B-EPOCH-1 (`ProducerStats::log_peak_bytes`) |
| §6 rule 5: the slot, continuation, serving a request only with an empty stash and no waiting image, the waiting image, its drop with its continuation | `EpochProducer::serve_image_request` (crate-internal), `LogInner::slot_continued`, `Publisher::drain` |
| §6 rule 6: `pull_since`, `get`, `image`, `request_image`, `stats` | `EpochLog` |
| §6 rule 7: overload | stash and `Lagged` paths above; counted in `ProducerStats` and `LogStats` |
| §6 rule 8: resets | not in M1 (no reset path, no line field) |
| §7.2 C1–C6 for atomic consumers; C2's binary-counter fold; C6's upload skip | `consumer::{AtomicConsumer, BinaryCounterFold, upload_skip_allowed}` |
| §7.2 C7 (lighting uses the renderer's switch) and C8 (no epoch on the real-time audio thread) | not code here: `vx-light` and `vx-audio` rules; no helper pulls for lighting or runs on a real-time thread |
| §7.5 the audio worker's cursor (stream class), without events | `consumer::StreamConsumer` |
| §7.6 VXP (lossy reader) | `consumer::LossyReader` |
| §7.1 offline consumers | no helper: `finish_tick`'s return value, or the log after `settle` |
| §8.2 fragment, composition table, encoding | crate-internal `merge::Frag::{compose, retired, in_changed, in_kept}`, `merge::encode` |
| §8.3 normalization of an image result (`Representation`, revision 7) | crate-internal `merge::normalize` |
| §8.5 reference consumer (steps 1–7, `effect`, `ack`; revision 7's preconditions in steps 2 and 6) | `epoch_reference::Mirror` (`MirrorError::Representation`) |
| §8.6 P1–P6 | tests (below); `merge` checks VR6 in every build (`MergeError::Id`) and the extent-free rules in debug builds (panic) |
| §10.2 canonical stream, §10.3 digest and decoder (a reserved later part: `ReservedPart`, never skipped) | `canonical` (`EpochRead::{canonical_bytes, digest}`, `Epoch::from_canonical_bytes`) |
| §10.4 access | `epoch_read` and `epoch_reference` re-exported nowhere; `tests/access_scan.rs`; compile-fail doctests in `src/lib.rs` |
| §5 `vx-voxel` additions | `vx_voxel::{PresentationDelta::apply_seq, LogicalEntry, epoch_view}` |
| §12 B-EPOCH-1, M1 stage (V19) | `benches/b_epoch_1.rs`, `examples/b_epoch_1.rs` |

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
| V9 validation | `src/tests/validation.rs`: `v9_vr1_*` … `v9_vr10_*` (each rule with and without the extent; extent-only cases checked to pass without it), `v9_rule_order`, `v9_vr9_image_node_without_a_brick` (review finding F1), `v9_vr6_implied_ids_of_an_image` (revision 7: disjoint blocks pass; blocks overlapping by one id, in both orders, and a `changed` id inside a block fail VR6; `tests/review_directed.rs`: `vr6_covers_the_implied_ids_of_an_image`, decoder and the review's reference) |
| V10 merge errors | `tests/errors.rs`: `v10_not_contiguous_and_image_on_the_right`, `v10_each_lifetime_violation` (15 cases), `v10_normalization_errors` (`UniformMismatch` by id, generation, material and changed content; `MissingContent`) |
| V10 representation (revision 7: §8.3, §8.5 steps 2 and 6, F3) | `tests/revision7.rs`: `a_node_chunk_keeps_a_brick`, `an_empty_chunk_holds_no_brick`, `a_uniform_chunk_rewrites_no_brick`, `a_chunk_leaving_uniform_lists_every_brick`, `an_implied_id_reused_by_a_transition` (each refused case with its admitted control; admitted cases checked for P1 and P3); `tests/errors.rs`: `a_chunk_set_to_empty_with_a_live_brick_is_refused` (deviation 2's case: `Mirror` and `merge` give `Representation`; with the brick retired both admit); `tests/review_directed.rs`: `f3_control_*`, `f3a_*` … `f3d_*` (each refused by the `Mirror`; the merge gives a valid image or an error, never an invalid image or a panic); `tests/review_independent.rs`: `perturbed_windows_obey_p1_p3_p4_and_validation` (the crate's `Mirror` admits exactly when the review's reference does; 0 panics) |
| V11 digest | `tests/golden.rs`: `v11_golden_image_stream_and_digest`, `v11_golden_transition_stream_and_digest`; `tests/coherence.rs`: `v11_per_tick_digests_do_not_depend_on_chunk_order` |
| V12 round trip and rejections | `v12_round_trip_of_every_epoch_image_and_fold`; `tests/errors.rs`: `v12_malformed_streams_are_rejected`, `v12_streams_breaking_each_rule_are_rejected`; `tests/review_directed.rs`: `decoder_fuzz_*` (review); `tests/revision7.rs`: `a_reserved_part_is_rejected_never_skipped` (4 frames per reserved tag after a real image and a real transition: `ReservedPart`; every other byte value: `TrailingBytes`; the stream without it round-trips unchanged) |
| §3 reserved ids (revision 7) | `tests/revision7.rs`: `reserved_ids_are_pinned` |
| V16 access | `tests/access_scan.rs` (6 tests; `v16_scans_see_through_include_path_and_symlinks` added by the review, finding F2), the compile-fail doctests of `src/lib.rs` |
| V18 determinism (stage A: no consumers) | `v18_digests_and_meters_do_not_depend_on_images_or_consumers` |
| V8 `flush`/`settle` guards (stage B) | `tests/log.rs`: `v8_flush_with_an_unreported_apply_panics`, `v8_settle_with_an_unreported_apply_panics`, `v8_flush_inside_an_open_tick_panics`, `v8_flush_on_another_world_panics`; also `a_second_producer_on_one_log_panics`, `unlogged_flush_and_settle_do_nothing` |
| V13 log | `tests/log.rs`: `v13_100_publishes_under_a_held_lock_then_one_flush` (every publish returns under the held lock; 64 stashed, 36 dropped and counted; after one `flush` E(37)–E(100) in order and `Lagged {oldest_from: 36}` at tick 0), `v13_held_lock_without_overflow_publishes_everything_in_order`, `v13_stash_overflow_after_published_epochs_clears_the_queue` (gap clear of 10 epochs, `Lagged {oldest_from: 47}`), `v13_settle_publishes_under_contention` (a second thread holds the lock; `flush` returns at once, `settle` waits; no sleeps), `v13_stash_left_at_the_last_tick_is_published_by_the_next_flush`, `v13_pause_with_the_lock_held_for_three_frames` (E(20) visible at frame 4; 3 lock misses), `v13_retention_by_count` (70 ticks: 6 evicted by count), `v13_retention_by_bytes_scaled` (scaled budgets 6 KiB + 2 KiB, W = 8: after every tick the queue holds at most its budget or only its newest W, and so does the stash under a held lock; both byte limits bind; the peak stays within rule 4's bound), `v13_one_epoch_above_24_mib_keeps_the_minimum_window` (E(6) above 24 MiB: one voxel carved in each of 2,048 Uniform chunks, at least 2,047 × 511 `REPRESENTATION` records; a consumer 0–7 ticks behind never gets `Lagged`; while E(6) is among the newest W the queue keeps exactly W and a consumer W + 1 behind gets `Lagged` at 5 ticks; then the queue grows again), `v13_stashed_epoch_above_8_mib_and_one_more_are_kept`, `v13_consumer_before_the_first_tick_takes_i0_from_the_slot` (no image built), `v13_request_served_by_a_continued_slot_or_a_build_at_t9`, `settle_serves_a_pending_request`, `get_returns_retained_epochs`, `a_poisoned_lock_is_used_as_is`, `record_sizes_equal_the_adrs` (20, 36, 28, 24 B) |
| V13 image rules (§6 rule 5; the model's `check_image_rules` (a)–(d)) | `src/tests/log_rules.rs`: `image_rules_a_to_c` (no build at a stashed tick or by a `flush` under a held lock; a built image that meets the lock waits alone; a request meanwhile builds nothing; the slot then serves it), `image_rules_d` (a waiting image dropped with its continuation, the flag set again, nothing built while the stash holds epochs, the next image built by the `flush` that empties it), `a_waiting_image_reaches_the_slot_at_the_next_publish`, `settle_puts_with_a_blocking_lock` |
| V13 / Q13 requests while no tick runs | `tests/log.rs`: `q13_lagged_after_the_last_tick_is_served_by_the_next_flush` (a consumer stalled through a 300-tick run; `settle`; the first `flush` serves I(300)), `q13_request_deferred_at_the_last_tick_before_a_pause` (E(101) stashed; the first paused `flush` serves I(101)), `q13_request_during_a_pause_first_flush_meets_a_held_lock` (the second `flush` serves I(100)) |
| §7 consumer helpers | `tests/consumers.rs`: `binary_counter_fold_equals_the_left_fold` (byte-identical to `fold`; runs = popcount, merges = n − popcount), `binary_counter_fold_of_an_image_and_epochs_is_an_image`, `binary_counter_fold_reports_a_merge_error`, `atomic_consumer_c1_to_c4` (C3: nothing added to a frozen transition; each switch shows S(t)), `atomic_consumer_c6_restart_after_lagged`, `atomic_consumer_c6_restarts_from_a_continued_slot`, `stream_consumer_delivers_in_order_and_reports_lost_ranges`, `lossy_reader_ranges`, `upload_skip_bound` (C6's bound at 65,535 and 65,536 applies with A_max 1 and 3; unset A_max, an image older than the shown state and an overflowing product never skip), `consumers_change_no_epoch_or_meter` |
| V14 stress (M1 form: no audio events) | `tests/stress.rs`: `v14_v18_stress_seed_1`, `v14_v18_stress_seed_2` (400 ticks, 5 variants each), `v14_v18_stress_many_schedules` (8 seeds × 5 variants × 600 ticks; not ignored: 26 s in the test profile). One producer thread and three consumer threads (atomic, stream, lossy), seeded `yield_now` delays (no sleeps), stalls beyond retention and through the last tick, a lock held across 3 ticks, image requests. After the producer stops: `settle`, then a `flush` per round until every consumer drained. Asserted: the atomic mirror equals S(n) and the state of I(n); the stream consumer saw every tick once, in order, delivered or in a reported lost range; every lossy read equals the reference fold; with stalls exactly 2 resyncs and 2 lost ranges, without stalls none; no stash drop and no gap clear (the test driver's pacing, see the file); holds as scheduled; requests served |
| V15 simulated renderer (M1's B-ATOM-1) | `tests/renderer.rs`: `v15_simulated_renderer_a_max_unset_and_3`. W-TG sub-extent, DS1-like blasts (radius 8–80 voxels), at most 3 applies per tick, 48 KiB of uploads per frame, two stalls of 70 ticks. In every frame from the first switch on, the shown mirror equals S(t) for its own t (I1); 2 resyncs and 2 restarts per run; A_max unset: every resync uploads the whole image (0 bricks skipped); A_max = 3: the resyncs skip bricks (163 in the run), each checked to hold the image's content, and upload less |
| V17 allocation | `tests/alloc.rs` (`vx-bench`'s counting allocator as the global allocator): `v17_publish_and_flush_allocate_nothing_finish_tick_only_the_epoch` (steady state: `add_apply` 0 allocations; `finish_tick` with its publish exactly the epoch's blocks, at most 6, no reallocation and no free in release builds (net count in debug builds, deviation 22); `flush` 0 with the lock free or held, with or without a stash; 25 stashed publishes); `v17_consumer_calls_allocate_only_the_first_pull_buffer` (`pull_since` allocates once, on its first pull; `get`, `image`, `retained`, `stats` 0) |
| V18 determinism (stage B) | `tests/stress.rs` (each variant's per-tick digests and work meters equal an unlogged reference run of the same seed: no consumers, V14's consumers, a lock held across ticks, image requests); `tests/consumers.rs`: `consumers_change_no_epoch_or_meter` |
| V19 B-EPOCH-1 (M1 stage) | `benches/b_epoch_1.rs` (vx-bench), `examples/b_epoch_1.rs` (scenario runner, JSON); see "B-EPOCH-1" below. Not a test: run by hand |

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

**Stage A: test record of the implementation (2026-12-16, before the review; this machine: 4-core
Xeon, AVX-512; the review's record is in "Independent review" below).** `CARGO_BUILD_JOBS=2 cargo
test -p vx-epoch` (debug and `--release`): 54 tests pass (13 unit, 5 `access_scan`, 11 `coherence`,
17 `errors`, 1 `exhaustive`, 2 `golden`, 3 compiling doctests and 2 compile-fail doctests), 1
ignored (the V1 fixture STUB, since replaced by the review's `tests/fixture_coherence.rs`). `cargo
+nightly-2026-12-01 test -p vx-epoch --doc`: 5 pass, with the compile-fail error codes checked. No
test is slow enough to be `#[ignore]`d (all run in every `cargo test`).

**Stage B: test record (2026-12-16, this machine: 4-core Xeon, AVX-512; all on the final tree,
commands with `CARGO_BUILD_JOBS=2`).** The 1-minute load average was 2.0–7.6 during these runs
(other sessions on the machine), so the durations below are load-affected and are not results.

* `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings`: pass
  (clippy run again after touching every `vx-epoch` source: all 17 targets linted).
* `cargo test --workspace` (debug): 907 passed, 0 failed, 23 ignored (260 s). `vx-epoch`'s
  share: 113 tests (18 unit, 6 `access_scan`, 2 `alloc`, 11 `coherence`, 10 `consumers`, 17
  `errors`, 1 `exhaustive`, 1 `fixture_coherence`, 2 `golden`, 25 `log`, 1 `renderer`, 11
  `review_directed`, 5 `review_independent`, 3 `stress`) and 5 doctests (3 compiling, 2
  compile-fail), none ignored.
* `cargo test -p vx-epoch --release -- --include-ignored`: the same 113 tests and 5 doctests
  pass (211 s with the build).
* `cargo +nightly-2026-12-01 test -p vx-epoch --doc`: 5 pass (2 compile-fail, E0599 checked).
* `cargo check --workspace --all-targets --target x86_64-pc-windows-gnu`: pass.
* No Miri run: the crate is `#![forbid(unsafe_code)]` and has no `unsafe`.
* No `vx-epoch` test is `#[ignore]`d. The slowest binaries: in debug `review_directed` (34 s),
  `coherence` (24 s), `stress` (19 s), `renderer` (19 s); in release `review_directed` (21 s),
  `stress` (15 s), `renderer` (10 s).
* V17's `tests/alloc.rs` passes in both profiles (its debug-build reading is deviation 22).

**A race in V14's test driver, found and fixed.** An earlier `tests/stress.rs` failed in 1 of 10
runs of its release binary, and in 1 of 45 runs in 3 parallel loops of that binary (1-minute load up
to about 14); 10 further runs passed. In the failure whose output was kept, variant {seed 1, sched
101, 400 ticks, consumers, stalls, holds, requests} counted 2 stalls but 1 gap and 1 lost range for
the stream consumer instead of 2. The cause, read from the code and confirmed by forcing it (below):
the stream consumer's thread was not scheduled between the end of its stall beyond retention and
marking itself active. The driver paced only on consumers marked active, so the producer ran on
while the atomic consumer sat in its last-tick stall, the stream consumer resynced to a late image,
and its second stall no longer outlasted retention. The engine was right (one gap: one `Lagged` and
one reported lost range); the driver let the schedule change an asserted count. The fix is the stall
states of deviation 25. The evidence:

* **Forced descheduling** (throwaway copies of `tests/stress.rs`, deleted after the run: the
  stream consumer's thread waits, after its stall beyond retention ends, until the producer has
  run all its ticks or 5 s pass). With the old pacing, `v14_v18_stress_seed_1` and
  `v14_v18_stress_seed_2` failed in 5 of 5 runs each (the stream consumer counted 1 stall, not 2:
  the producer had finished first). With the fixed pacing they passed in 5 of 5 runs each; the
  producer waited for the descheduled consumer, so each such stall took the full 5 s.
* **Random schedules.** The fixed release binary passed 60 of 60 runs in 3 parallel loops
  (1-minute load up to about 35). At the old failure rate (2 in 65) 60 clean runs alone would not
  be strong evidence; the forced runs above are.

The many-schedules test, `#[ignore]`d while this was open, took 26 s in debug and is no longer
ignored (the task's 60-s rule).

**Stage-B mutation proofs** (2026-12-16; each mutation applied alone to the final source, then the
file's original text restored; a throwaway script, not in the repository, ran `cargo test -p
vx-epoch --lib --test log --test consumers --test stress --test alloc --test renderer
--no-fail-fast`; none failed to compile; a stress run that a mutation stops ends at the test's
600-s failure bound):

| # | mutation (file) | failing tests |
|---|---|---|
| S1 | queue eviction for bytes keeps only the newest epoch, W = 1 (`producer.rs`) | `v13_one_epoch_above_24_mib_keeps_the_minimum_window`, `v13_retention_by_bytes_scaled` |
| S2 | stash drops for bytes keep only the newest epoch, W = 1 (`producer.rs`) | `v13_retention_by_bytes_scaled`, `v13_stashed_epoch_above_8_mib_and_one_more_are_kept` |
| S3 | no gap clear after a stash drop (`producer.rs`) | `image_rules_d`, `v13_stash_overflow_after_published_epochs_clears_the_queue` |
| S4 | a request served while the stash holds epochs or an image waits (`producer.rs`) | `image_rules_a_to_c`, `image_rules_d`, `settle_puts_with_a_blocking_lock`, `q13_request_deferred_at_the_last_tick_before_a_pause` |
| S5 | a dropped waiting image does not set the request flag again (`producer.rs`) | `image_rules_d` |
| S6 | `flush` does not serve requests (`producer.rs`) | `image_rules_a_to_c`, `image_rules_d`, the three `q13_*`, `atomic_consumer_c6_restarts_from_a_continued_slot`, the three V14 tests |
| S7 | an empty queue does not continue the slot (`log.rs`) | `v13_consumer_before_the_first_tick_takes_i0_from_the_slot`, `q13_lagged_after_the_last_tick_is_served_by_the_next_flush`, `atomic_consumer_c1_to_c4`, both `atomic_consumer_c6_*`, `stream_consumer_delivers_in_order_and_reports_lost_ranges`, the three V14 tests |
| S8 | `pull_since` reports `Lagged` one tick late (`log.rs`) | `v13_one_epoch_above_24_mib_keeps_the_minimum_window`, the three V14 tests |
| S9 | the binary-counter fold merges runs of unequal length (`consumer.rs`) | `binary_counter_fold_equals_the_left_fold` |
| S10 | C6's upload skip allowed at 65,536 applies (`consumer.rs`) | `upload_skip_bound` |
| S11 | the stream consumer's lost range starts one tick late (`consumer.rs`) | `stream_consumer_delivers_in_order_and_reports_lost_ranges`, the three V14 tests |
| S12 | the stream consumer keeps its held epochs at `Lagged` (deviation 16's literal §7.5 undone) (`consumer.rs`) | `stream_consumer_delivers_in_order_and_reports_lost_ranges`, the three V14 tests |
| S13 | evicted epochs dropped before the lock is released (`producer.rs`) | **none** at the time: no test observed when a free happens relative to the lock. Closed by the review: every drop site now goes through `Publisher::release_drops`, which in the crate's unit tests asserts that the lock is free; with the mutation at T9 8 unit tests fail, at `flush` 3 ("Independent review of stage B") |

Stage B was reviewed independently afterwards: see "Independent review of stage B" at the end.

## B-EPOCH-1, M1 stage (V19)

ADR 0021 §12 defines B-EPOCH-1. Its M1 stage is two programs in this crate. Neither is a test:
both are run by hand. Every record carries its command, date, git commit, machine description
and load averages.

* **`benches/b_epoch_1.rs`** is a `vx-bench` harness (`harness = false`). Run it with
  `cargo bench -p vx-epoch --bench b_epoch_1 -- --out <file>`; add `--mode icount` for
  instruction counts or `--mode alloc` for allocation counts. Pass `--out` (or set
  `VX_BENCH_OUT`): vx-bench has no default destination, and without either a measuring run of
  the bench binary exits with status 2 ("no output destination"), so `cargo bench` fails;
  `--list` and `--help` need no destination, and run without arguments, as `cargo test
  --benches` runs it, the binary measures and writes nothing. cargo runs a bench binary in its
  crate's directory, so a relative `--out` path resolves in `crates/vx-epoch/`.
  The benchmarks run on a synthetic 4 × 4 × 4-chunk world (Uniform ground, a layered surface,
  towers) with a cyclic 3-tick edit workload:
  * `cycle_apply_vs_apply_add_apply_finish_tick`: an A/B pair over one cycle of 3 ticks. A runs
    the applies alone; B runs the applies with `add_apply` and `finish_tick`, including
    publication into a log.
  * `merge_pair`: a merge of two consecutive epochs.
  * `binary_counter_fold_16`: a binary-counter fold of 16 epochs.
  * `image_build`: an image build of the world.
  * `pull_since_16_of_64`: `pull_since` of 16 of 64 retained epochs.
  * `flush_idle`: an idle `flush`.

  Each record's params carry the deterministic work: records, payload bytes, epoch and image
  bytes, and merges.
* **`examples/b_epoch_1.rs`** is the scenario runner. It prints one JSON document; the run is
  single-threaded in simulated time, with 60 Hz ticks and 120 Hz platform-loop iterations. Run
  it with:

  ```text
  cargo run --release -p vx-epoch --example b_epoch_1 -- [--world synthetic|w-tg|w-rub-m1|w-city]
      [--region X,Y,Z,SX,SY,SZ] [--ticks N] [--seed S]
      [--script all|keepup|backlog|stall|random|large2t|slowtick]
      [--budget BYTES] [--hold-permille P] [--no-check] [--pretty]
  ```

  * **Consumer scripts** (§12): keeping up; a 6–16-frame upload backlog; a stall of 10 s
    (600 ticks) or half the run if that is shorter (450 ticks in a 900-tick run); random poll
    and upload schedules; a large epoch followed by a 2T frame; a large epoch whose tick takes
    3T, followed by catch-up ticks.
  * **Workload.** DS1-like blasts and small edits, carved or filled. Every 60 ticks a scripted
    bulk edit: a tunnel through Uniform ground, a box in open air, then refilling the tunnel and
    removing the box. Slab epochs across the region for the large-epoch scripts.
  * **Lock holds.** A seeded 3% of ticks hold the log's lock at T9, sometimes through the
    iteration's `flush`.
  * **Consumers.** A renderer (`AtomicConsumer` with a per-frame upload byte budget), a stream
    consumer and a lossy read every 30 iterations.
  * **Output.** §12's counters per script: per-list records and bytes (total, mean and largest
    per tick); the largest epoch and its tick; image bytes and builds; queue and log peaks;
    evictions by count and by bytes and which limit binds; stash publishes, drops and lock
    misses; gap clears; renderer switches, merges, resyncs, held bytes and shown lag; stream
    gaps and lost ticks. Wall times go in a separate `wall` object, which says whether they are
    a result (ADR 0004).
  * **Checks.** I1 at every renderer switch: the shown `Mirror` equals a truth `Mirror` fed
    every E(t) one by one. Per-tick entries against the world. The final content hash. No
    consumer fewer than W ticks behind gets `Lagged`. The log within §6 rule 4's bound. The
    stream receives every tick once, in order, apart from its reported lost ranges. A failed
    check gives exit status 1.
  * **Worlds.** `--world` takes the synthetic world (default region 8 × 4 × 8 chunks) or a
    fixture world. A fixture world defaults to `vx-fixtures`' default-test sub-box; set the
    region in chunks with `--region`. W-TG-L is not offered.
  * **Hook for later stages.** `WorldKind` and `build_world` in the example take a world;
    M2's stage (through `vx-world` on DS1, DS3, DS5 and DS6) adds a variant there. Not
    implemented: M2–M4 stages, LOW-cap upload emulation, DS4 and B-FRAME-1.

### Recorded counters

Run on 2026-12-16 on this machine (4-core Xeon @ 2.10 GHz, AVX-512, 15.7 GB; Docker; rustc
1.97.0, release profile, x86-64-v3): first on the stage-B tree before its commit (base commit
`cf79b4f`, `git.dirty: true`), then again at the stage-B commit `04afaf0` (`git.dirty: false`,
10:42–10:48 UTC) with the same arguments. In all five JSON documents every field except the date,
git, machine, toolchain, loads and wall times is identical between the two runs. The JSON files
were written to the session scratchpad; the first run's five documents were later committed as
B-0012's comparison baseline (`docs/benchmarks/results/0012-b-epoch-1/stage-b-cf79b4f/`), and
the re-run's are not in the repository. Each run used
`./target/release/examples/b_epoch_1 --pretty` plus the arguments listed, with 900 ticks, seed 1,
an 8 MiB budget and a 30‰ hold rate unless stated.

Every counter below is deterministic: it depends only on the arguments. The wall times in the
same files are **load-affected, not a result**: the 1-minute load was 3.6–7.4 (first runs) and
1.0–2.8 (re-run) at the starts and ends of the runs, above ADR 0004's 1.5 at one end of each run
or both. They are not quoted here.

**Every script on every world.** All checks passed and the `failures` arrays are empty:
* I1 failures 0, with 901 switches checked in `keepup`;
* entry mismatches 0;
* `lagged_within_w` 0;
* the log stayed within its bound;
* the stream was once and in order.

The count limit bound in every 900-tick run, with 836 evicted by count and 0 by bytes. The `epochs`
objects of keepup, backlog, stall and random are identical, and so are those of large2t and
slowtick: the producer's workload does not depend on the consumer script.

**Workload and log counters** (the keepup script, except where marked):

| world (args) | E(t) bytes: mean per tick / largest (tick) | per-list mean bytes per tick: retired / changed / kept / entries / payloads | I(0) / I(900) bytes | queue peak | stash |
|---|---|---|---|---|---|
| synthetic (none) | 32,131 / 393,568 (775) | 2,534 / 13,282 / 1,130 / 31 / 15,154 | 1,295,020 / 4,756,664 | 64 epochs, 3,227,620 B | 27 publishes, 0 drops, 18 flush lock misses, 0 gap clears |
| synthetic, large2t and slowtick | 36,255 / 671,644 (825) | 2,814 / 14,784 / 1,579 / 31 / 17,048 | 1,295,020 / 5,000,500 | 64, 3,878,188 B | same |
| W-TG (`--world w-tg`; [16,0,16] 2×8×2) | 21,443 / 249,960 (314) | 2,046 / 9,080 / 187 / 9 / 10,121 | 683,532 / 700,996 | 64, 2,095,196 B | same |
| W-RUB-M1 (`--world w-rub-m1`; [45,0,45] 2×8×2) | 20,957 / 251,516 (314) | 1,963 / 8,892 / 189 / 9 / 9,904 | 894,992 / 720,428 | 64, 2,091,344 B | same |
| W-CITY (`--world w-city`; [2,0,6] 5×8×1) | 18,706 / 172,520 (314) | 1,775 / 8,114 / 158 / 13 / 8,646 | 292,912 / 560,016 | 64, 1,747,524 B | same |
| synthetic 24×4×24 (`--region -12,0,-12,24,4,24 --ticks 300 --script large2t --no-check`) | 89,404 / 9,289,964 (75) | 6,121 / 28,131 / 25,306 / 238 / 29,609 | 11,714,648 / 23,068,088 | 64, 13,074,412 B (count binds: 236 by count, 0 by bytes) | 9 publishes, 0 drops, 4 misses |

`--no-check` skips the checks, so the last row's checks were not run.

**Consumer counters.** These are the same on every world, because the schedules depend only on
the seed and the script:

| script | renderer switches | merges | resyncs | max shown lag (ticks) | stream gaps / lost ticks | images built for requests |
|---|---|---|---|---|---|---|
| keepup | 901 | 0 | 0 | 1 | 0 / 0 | 0 |
| backlog | 868 | 33 | 0 | 8 | 0 / 0 | 0 |
| stall | 451 | 0 | 1 | 451 | 1 / 451 | 1 |
| random | 637 | 264 | 0 | 7 | 0 / 0 | 0 |
| large2t | 895 | 6 | 0 | 1 | 0 / 0 | 0 |
| slowtick | 889 | 12 | 0 | 1 | 0 / 0 | 0 |

The image peak, with I(0) included, was 4,093,780 B on the synthetic world and 693,884 B on
W-CITY. Both are the stall script's built image. On W-TG and W-RUB-M1 the peak stayed at I(0),
so the built image was not larger than I(0); its own size is not reported.

The renderer's peak held bytes, frozen and pending together, were 1,297,892 B (synthetic),
685,144 B (W-TG), 896,956 B (W-RUB-M1) and 295,040 B (W-CITY): I(0)'s size plus a few KB. The
stream consumer's peaks were the same. The 24 × 4 × 24 run peaked at 11,717,580 B.

**Instruction counts** (`cargo bench -p vx-epoch --bench b_epoch_1 -- --mode icount --out
<file>`, valgrind 3.22.0 cachegrind, at the stage-B commit `04afaf0`, 2026-12-16 10:46–10:52 UTC;
deterministic for a given binary, so not affected by load). vx-bench computes per-iteration
counts as (C(2N) − C(N)) / N and checks them against (C(3N) − C(2N)) / N. The counts are exact
(equal) for every benchmark except the cycle pair, whose two estimates differ by less than
0.004%: the world's own state is not exactly periodic. B − A, the producer's share of a cycle, is
about 1.23 M instructions, 1.6% of the applies'. A run before the commit, from a different build
of the benchmark binary, gave the same counts for `image_build`, `pull_since_16_of_64` and
`flush_idle`, and counts within 0.1% for the others:

| benchmark | Ir per iteration | work per iteration (params) |
|---|---|---|
| `merge_pair` | 313,610 | 661 records and 31,948 payload bytes in; 349 records and 11,088 payload bytes out |
| `binary_counter_fold_16` | 5,198,065 | 16 epochs, 15 merges, 5,362 records in, 526 records and 20,860 payload bytes out |
| `image_build` | 4,950,814 | 415,136 B: 5,260 `changed` records, 64 entries, 224,240 payload bytes |
| `pull_since_16_of_64` | 383 | 16 `Arc`s cloned under the lock |
| `flush_idle` | 124 | nothing stashed, no request |
| `cycle_apply_vs_apply_add_apply_finish_tick`, A (applies only) | 75,201,393 (check: 75,200,490) | one 3-tick cycle: 9 applies |
| same, B (applies, `add_apply`, `finish_tick` with publication) | 76,431,391 (check: 76,433,758) | the same applies; 1,010 records, 51,704 payload bytes, 84,472 epoch bytes |

Two wall-time runs (`cargo bench -p vx-epoch --bench b_epoch_1 -- --out <file>`, the same day).
The first, before the commit, started at a 1-minute load of 3.1–3.4, and vx-bench flagged every
record (ADR 0004 discards wall-time runs that start above 1.5). The second, at `04afaf0`
(10:53 UTC), started six of its seven records at a load of 0.80–1.46 (`load_ok`) and the last,
`flush_idle`, at 1.66. Even those six spread widely: the per-invocation medians span 5.96–7.12 ms
for the cycle's arm A, 34.5–47.4 µs for `merge_pair` and 583–823 µs for
`binary_counter_fold_16`, and the B/A ratio's 95% interval, [0.885, 1.093], includes 1. This
README records deterministic counters only, so no wall time is quoted here.

## Deviations and interpretations

Revision 7 of ADR 0021 absorbed most of the deviations below into the ADR's text; they keep their
numbers, because other documents cite them. "Absorbed" means the ADR now says what the crate does;
"Resolved" (deviation 8) means the ADR's model now does what the ADR and the crate do.

**Stage A:**

1. **`gen` → `generation`.** Absorbed by revision 7 (§2): `gen` is a reserved keyword in Rust
   2024, so the field and accessor are `generation`, as the ADR now names them.
2. **§8.3, literal reading.** Absorbed and replaced by revision 7 (§8.3, §8.5 steps 2 and 6,
   §8.6 P1; review finding F3). Before, an image's live brick in a chunk that a valid
   transition set to Empty without retiring it was admitted by the `Mirror` and kept by
   normalization as a born `changed` record outside a Node chunk, an invalid image (a debug
   panic in `merge`'s self-check). Now the `Mirror` refuses such a transition
   (`MirrorError::Representation`), and `merge` returns `MergeError::Representation`. Pinned by
   `a_chunk_set_to_empty_with_a_live_brick_is_refused` (was
   `literal_normalization_keeps_a_brick_of_a_chunk_set_to_empty`).
3. **VR7 and Uniform entries.** Absorbed by revision 7 (§2 VR7): a Uniform entry's base is at
   most `MAX_UNIFORM_BASE`, else VR7. A stream cannot carry one (ADR 0020 §4's `from_bits`
   rejects it: `DecodeError::InvalidEntry`).
4. **Stage-A producer API.** Absorbed by revision 7 (§5 item 7): `EpochProducer::unlogged(&view,
   tick0)` and `EpochProducer::image(&view)` (builds I(t) of the last finished tick; panics
   inside an open tick) stay beside stage B's `new(&view, tick0, log)`.
5. **`Mirror::apply`** validates its input against its extent in every build
   (`MirrorError::Invalid`), and after any error the mirror's state is unspecified (apply a clone
   to keep it). Absorbed by revision 7 (§8.5).
6. **`DecodeError`'s categories.** Absorbed by revision 7 (§10.3), which lists them, with
   revision 7's `ReservedPart`.
7. **`fold`** of an empty slice panics; `fold` of one epoch returns a copy. Absorbed by revision
   7 (§8.1).
8. **VR9** requires `from < to`, as the ADR says. Resolved by revision 7: the model checked
   `from <= to` until its revision 5 (revision 7's), which checks `from < to` too.
9. **`EpochRead`** also carries `from()` and `to()`. Absorbed by revision 7 (§10.3).

**Stage B** (deviation 4's stage-A API stays: `unlogged` and `image` serve tests and offline
consumers; `new(&view, tick0, log)` now exists):

10. **`publish` is crate-internal.** Absorbed by revision 7 (§10.4): `finish_tick` publishes the
    epoch it returns (crate-internal `Publisher::publish`) and then serves a pending image
    request, so no caller can publish an epoch twice, out of order or from another producer.
11. **`EpochProducer::new`** builds I(tick0) and puts it in the slot, where an empty queue
    continues it (rule 5). I(tick0) is not counted in `ProducerStats::images_built`, which
    counts images built for requests and by `image`; it is counted in `image_peak_bytes` and
    `LogStats::slot_puts`. A log takes one producer: `new` panics on a log that already has
    one or that holds epochs or an image.
12. **`flush` and `settle` return `bool`** (whether they published stashed epochs or a waiting
    image) and panic, like `image`, if an apply ran since the last `finish_tick` (reported or
    not) or if the view's extent is not the producer's (V8's stage-B cases). On an unlogged
    producer they only check that guard. Revision 7 (§5 item 7) absorbs all of this but the
    extent check, which stays a deviation.
13. **`Retention` is configurable** through `EpochLog::with_retention`, for tests and scaled
    runs; `EpochLog::new` uses `Retention::M1`, the ADR's values. `Retention::check` requires
    `1 ≤ min_window ≤ max_epochs` and `stash_bytes ≤ queue_bytes` (the ADR's split). These do
    **not** keep a waiting image's continuation in the queue (the review's finding R-1, below):
    at T9 the stash is appended together with the new epoch, one more than the stash's bound,
    and the queue's count or byte rule can evict the continuation. The image is then dropped and
    the request flag set again (deviation 26, now §6 rule 5).
14. **`EpochLog::hold_lock`** is a public hook for tests, benchmarks and stall scripts. It takes
    the lock and holds it until the returned guard drops; the guard exposes nothing. Absorbed by
    revision 7 (§6 rule 6), with `retained`, `slot_tick`, `image_requested` and `retention`. Still
    a deviation: the crate-internal, `cfg(test)`-only `fail_next_puts` makes the next image put
    behave as if a consumer had taken the lock between the publish and the put (the model's
    `hold_at_put`).
15. **Counters.** §5 item 4's counters are split three ways: the log's are in `LogStats`, the
    producer's in `ProducerStats` and each helper's in its own `*Stats`. `LogStats::lagged`
    counts `Lagged` returns over all consumers, while the helpers count their own resyncs and
    gaps. No counter is recorded under `epoch.*` here: that is the owner's job (M4).
16. **The stream consumer at `Lagged`** (absorbed by revision 7, §7.2 C1 and §7.5, which now
    state this reading) follows the literal reading of §7.5: "the events of
    ticks up to t that it had not handed on are lost". It therefore drops the epochs it pulled
    but has not delivered (`StreamStats::dropped_on_lag`), although it still holds them. Its
    restart image carries the lost range, from the first tick not handed on through the image's
    tick. Another reading would hand the held epochs on before restarting and lose fewer ticks;
    it is not implemented. Pinned by `stream_consumer_delivers_in_order_and_reports_lost_ranges`
    (range (33, 136); 3 epochs dropped). The same reading covers a start image (C1) that a
    `Lagged` drops before it was handed on: the receiver's first item is then a restart image
    whose lost range starts at the start image's successor (pinned by the review's
    `review_stream_start_image_dropped_before_it_was_handed_on`: I(0) held, range (1, 101)).
    A held restart image dropped by a second `Lagged` passes its range on to the next image,
    and `lost_ticks` counts it once (review finding R-2).
17. **`AtomicConsumer`** keeps its start or restart image as a `Frozen` transition with
    `restart: true`. The caller uploads it, switches with `switch` and replaces its shown state.
    C6's upload skip is a separate function, `upload_skip_allowed`, which the caller applies
    brick by brick: the helper keeps no shown state to compare. On `Lagged` it drops a frozen
    transition even when its uploads are partly done (C6).
18. **Consumers take images only from the slot** (`EpochLog::image`, which returns the slot's
    image only while the queue continues it) and never build one. A waiting consumer calls
    `request_image` on every poll; the flag is idempotent.
19. **`LossyReader::read_range(from, to)`** returns the fold of E(from + 1), …, E(to), the
    transition from S(from) to S(to). It returns `RangeError::Empty` if `to ≤ from`,
    `NotRetained` if E(from + 1) is evicted and `NotPublished` if E(to) is not published yet.
    §7.6 names no signature.
20. **`Epoch::byte_size` is public.** It is rule 3's count and reveals list lengths only, as
    `Debug` does. The `*_RECORD_BYTES` constants are the `size_of` of the record types (20, 36,
    28 and 24 B, equal to the ADR's Context; pinned by `record_sizes_equal_the_adrs`).
21. **`pull_since` reserves `max_epochs` more slots** in the caller's vector before it locks
    (rule 1). A caller that never clears the vector therefore grows it by up to 64 slots per
    pull. The helpers clear their vectors.
22. **V17 in debug builds** (absorbed by revision 7, V17). `finish_tick` validates its epoch when
    `debug_assertions` are on, and validation allocates, grows and frees temporaries. The debug run
    of V17 checks the net count (allocations − frees = the epoch's blocks); the release run checks
    the gross count (exactly the blocks, no reallocation, no free). In V17 the test keeps every
    epoch alive, so eviction frees nothing inside a call. In a real run the last `Arc` of an evicted
    epoch is dropped by `finish_tick` or `flush` after the lock is released (rule 2). That is a
    free, which V17 does not forbid.
23. **The bound of rule 4 is asserted in every build.** After every locked publish the queue
    must hold at most `max_epochs` and at most `queue_bytes` or only its newest W, and after
    every stash trim the stash likewise. A violation panics.
24. **V15's "in every frame"** (absorbed by revision 7, V15) is checked from the renderer's
    first switch on. Before it, I(0)'s
    uploads are in flight (9 frames at 48 KiB per frame in the test), the renderer shows
    nothing, and nothing is compared. V15's "GPU" is a `Mirror`, and its upload bytes are a
    model, not a GPU measurement: payload bytes plus 8 per `changed` record and per entry, plus
    4 per `retired` and `kept` record.
25. **V14's pacing.** The threaded test's producer waits, calling `flush` and yielding, while
    an active consumer lags by more than 3 ticks or its stash holds 6 epochs, outside a
    scheduled lock hold. A consumer stalled beyond retention counts as active again as soon as
    `Lagged` is certain for it (the oldest retained epoch starts after its cursor), before its
    thread has seen that, so a descheduled consumer thread cannot let the producer run into the
    consumer's next stall (the race found and fixed in "Stage B: test record" above). Resync
    counts, stash drops (0) and gap clears (0) are therefore exact on every schedule. Stash
    overflow under contention, stash drops and gap clears are tested single-threaded (V13). The
    ADR asks for "random delays and stalls"; the delays are seeded `yield_now` counts. No test
    sleeps.
26. **A waiting image whose continuation the queue evicts is dropped** (review finding R-1;
    absorbed by revision 7, §6 rule 5, and the model's revision 5).
    §6 rule 5 drops a waiting image "with its continuation" when the stash drops that
    continuation, and the ADR's text and the model's `_drain` (an assertion) take a stash that
    reaches the queue to keep it. It need not: at T9 the stash reaches the queue together with
    the new epoch, so up to `max_epochs` + 1 epochs arrive at once (64 stashed ones with the
    ADR's values), and the stash's newest W are kept whatever their bytes; the queue's count or
    byte rule then evicts the stash's oldest epoch, the image's continuation. The implementation
    asserted it could not happen (a `debug_assert`): debug builds panicked, and release builds
    put the image in the slot, dropped it in the same drain as not continued and left the
    request flag cleared, so the request was lost until the consumer requested again. Here the
    drain drops such an image, sets the flag again and counts it in
    `ProducerStats::waiting_images_dropped`, as rule 5 does for a stash drop; the serving step
    of the same `finish_tick`, `flush` or `settle` then finds the stash empty and builds the
    next image. Pinned by `review_r1_waiting_image_whose_continuation_the_queue_evicts_by_count`
    (`Retention::M1`, the lock held for 64 ticks) and `..._by_bytes`.

## Not implemented (later milestones)

* §6 rule 8, **resets** (M2's snapshot load, M7's replay rewind): there is no line field and no
  `Reset` (M1 has no reset path).
* The later parts (`BuildFx` records at M3b; bodies, despawns, audio events and field slices at
  M4; attribute planes by M4; the environment part by M4b) are absent: the record has the voxel
  part only. Only their ids exist (`reserved`, revision 7), and the decoder rejects a stream
  that carries one (`ReservedPart`). The stream consumer therefore has no event part: no ring,
  no horizon H and no `audio_events_lost` (§7.5, M6).
* §7.2 C7 (`vx-light` uses `vx-render`'s switch) and C8 (the real-time audio thread holds no
  epoch) are rules for crates that do not exist yet. No helper here pulls for lighting or runs
  on a real-time thread.
* B-EPOCH-1's M2–M4 stages: `vx-world` on DS1, DS3, DS5 and DS6; LOW-cap upload emulation;
  DS4 and B-FRAME-1. The example's world hook (`WorldKind`, `build_world`) is where M2 adds its
  worlds. The M1 stage's record is `docs/benchmarks/0012-b-epoch-1-m1.md` (revision 7), with
  its raw JSON under `docs/benchmarks/results/0012-b-epoch-1/`.
* The JSON form (`vx-ctl`, M7) is not written here.
* Stable rustdoc does not check `compile_fail` error codes (now stated in ADR 0021 §10.4,
  revision 7). `tests/access_scan.rs` pairs each compile-fail doctest with a compiling twin, and
  `cargo +nightly-2026-12-01 test -p vx-epoch --doc` checks the code E0599.

## Limitations

* **Allocation in debug builds.** The producer allocates validation temporaries in debug builds
  (deviation 22).
* **Byte limits in B-EPOCH-1.** No B-EPOCH-1 run here made the queue's or the stash's byte
  limit bind, so the count bound in every run. Even a 9.3 MB slab epoch on a 24 × 4 × 24-chunk
  region left the queue at 13.1 MB. Both byte limits bind only in tests, at the ADR's sizes for
  one epoch (`v13_one_epoch_above_24_mib_keeps_the_minimum_window`,
  `v13_stashed_epoch_above_8_mib_and_one_more_are_kept`) and with scaled budgets
  (`v13_retention_by_bytes_scaled`).
* **B-EPOCH-1 is single-threaded in simulated time.** Lock contention there is simulated with
  `hold_lock`. Real contention runs in V13's `settle` test, in V14 (paced: no stash drop, no
  gap clear) and in the review's unpaced `tests/review_concurrency.rs` (stash drops, gap clears,
  waiting images and `Lagged` under contention). None of them measures lock hold times.
* **The fixture worlds have no Uniform chunks** (vx-fixtures README), so tunnels through Uniform
  ground and `REPRESENTATION`-heavy epochs come from the synthetic world.
* **Memory is not bounded per consumer.** A consumer's held bytes are bounded only by its own
  transitions (§6 rule 4). The helpers report their peaks; a budget is the renderer's (M3).
* **Image building is O(world)** on the thread that serves the request (§6 rule 5): 4.95 M
  instructions for a 4 × 4 × 4-chunk world. No region images (§12 item 1, M2).

**Not measured:**
* any wall time of the producer, `merge`, `fold`, image building, `pull_since` or `flush`. One
  wall-time run was load-affected (ADR 0004) and the other too scattered to quote ("Instruction
  counts" above); the instruction counts are not times;
* lock hold times under contention (§6 rule 1's figures come from the ADR's Context, not from
  this crate);
* PF-3 (main-thread time of `finish_tick` and `flush`) and ME-5 (main-thread allocations). V17
  reports the counts, but their budgets are not fixed until M3;
* any GPU upload;
* B-EPOCH-1 on the owner's machine.

Test durations below are test-run facts, not performance results.

## Independent review of stage A (AGENTS.md rule 8, 2026-12-16)

A second agent reviewed the stage-A implementation (commit `ba10b64`) merged into the base `e02129e`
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
| `tests/review_directed.rs` | `f3_control_*`, `f3a_*` … `f3d_*` | F3 below (pinned behaviour; revision 7 changed them to the refusals) |
| | `vr6_does_not_cover_the_implied_ids_of_an_image` | note N1 below (pinned; revision 7 renamed it `vr6_covers_the_implied_ids_of_an_image`, now a VR6 rejection) |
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
| F3 | ADR gap (contract deviation, not changed in code) | §8.5's consumer admits, after an image, transitions that disagree with the image's representation, and for those `merge(image, y)` cannot equal the state the consumer reaches, so P1/P3 do not hold: (a) a Uniform → Node conversion that omits bricks merges into a smaller valid image; (b) one that lists them as `EXPOSURE`-only is refused with `MissingContent`; (c) a Uniform chunk set Empty without retirements merges into an image without the bricks the consumer keeps; (d) Empty → Node without a born brick gives a brick-less Node image (invalid since F1: debug panic, release invalid image, like deviation 2). The producer never emits these (§5) | Pinned by `review_directed.rs` (`f3*`); erratum proposed: §8.5 step 2 / I4 should also require that every brick of a chunk leaving Uniform is listed as retired, changed or `REPRESENTATION`, that no brick remains in a chunk set Empty, and that a chunk set Node holds a brick (deviation 2 is the Node case of the second clause). **Resolved by revision 7** (§8.3, §8.5 steps 2 and 6, §9 I4; "Revision 7" below) |
| N1 | note (ADR gap) | VR6 does not make listed ids distinct from the ids an image implies for its Uniform chunks: such an image validates and decodes; the `Mirror` refuses it (`IdTwice`) | Pinned (`vr6_does_not_cover_the_implied_ids_of_an_image`); erratum proposed for VR6. **Resolved by revision 7** (§2 VR6; "Revision 7" below) |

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

## Independent review of stage B (AGENTS.md rule 8, 2026-12-16)

A second agent reviewed the stage-B implementation (commit `da9d0c2`, which holds the reviewed
stage A), merged into the review branch (merge commit `7a01833`, no conflict). It read ADR 0021
§6, §7 and Verification V13–V19 and the model's `EpochLog` and `Producer`
(`docs/research/prototypes/proto-adr0021/epoch_model.py`), wrote its own reference of §6 from
the ADR alone **before** reading the implementer's stage-B tests, compared the two on random
schedules, and then attacked the concurrency cases below.

**The reference** (`src/tests/review_log_reference.rs`; unit tests, because the schedules use
the crate-internal `fail_next_puts`; no code shared with `log.rs` or `producer.rs`): ticks and
byte counts only, with the queue, the stash, the slot, the waiting image, the request flag and
every counter of rules 2, 3, 5 and 6. Its byte count is rule 3's with the ADR Context's record
sizes (20 / 36 / 28 / 24 B), computed through `EpochRead`, and every epoch's `byte_size` must
equal it. After every step the implementation must equal the reference: every counter, the
stash's length and bytes, the queue's length and bytes, the waiting image (and its bytes, against
an image built by an unlogged producer from the world at its tick), the flag, `retained`,
`slot_tick`, `get` (the same `Arc` for every retained tick), rule 4's bound and the queue's
contiguity; three consumer cursors compare `image` (content included) and `pull_since` (the
ticks, the `Arc`s and `Lagged`'s `oldest_from`). Read side by side with the model's `EpochLog`
and `Producer._serve_image_request`, the reference makes the same decisions except at R-1 below,
where the model asserts.

**Tests added by the review**

| file | tests | what |
|---|---|---|
| `src/tests/review_log_reference.rs` | `review_log_equals_the_adr_reference_on_random_schedules` | 60 seeds × 350 steps on a 2 × 1 × 2-chunk world: ticks of 0–3 random edits, flushes, pauses (flushes without ticks), storms (the lock held at up to 3 × `max_epochs` + 4 consecutive steps), the lock held at T9 or at a `flush` (`hold_lock`) and between a publish and an image's put (`fail_next_puts`), settles, requests and three consumers. Retention random (1–10 epochs, W from 1 to that count, a queue budget below 40,000 B, a stash budget at most the queue's) or `Retention::M1` (11 of the 60 seeds). Totals reached (asserted non-zero): 2,774 stash publishes, 343 stash drops (244 for bytes), 139 gap clears (441 epochs cleared), 2,488 evictions by count and 2,201 by bytes, 321 `flush` and 232 `settle` publishes, 2,768 `flush` lock misses, 701 images built, 685 requests served by the slot, 1,238 deferred, 122 images waited, 6 waiting images dropped, 702 slot images dropped |
| | `review_lagged_exactly_at_w_and_w_plus_1` | W ∈ {1, 2, 8}, every epoch above the queue's budget: after every tick the queue keeps exactly its newest W (fewer at the start); a consumer W ticks behind pulls all W, one W + 1 behind gets `Lagged { oldest_from: t − W }` and nothing appended |
| | `review_r1_waiting_image_whose_continuation_the_queue_evicts_by_count`, `..._by_bytes` | R-1 below |
| `tests/review_consumers.rs` | `review_r2_stream_lost_ticks_counted_once_when_a_held_restart_image_is_dropped` | R-2 below |
| | `review_atomic_restart_image_dropped_by_a_second_lagged` | C6 under the same race for the atomic consumer: a frozen restart image is dropped by a second `Lagged`, the old state stays shown (I1), the next restart switches to I(207) |
| | `review_stream_start_image_dropped_before_it_was_handed_on` | a start image (C1) dropped by `Lagged` before it was handed on (met by the contention test under load; deviation 16) |
| `tests/review_concurrency.rs` | `review_unpaced_contention` | V14 without its pacing (deviation 25): an unpaced producer thread (skipped flushes, random pauses), a holder thread (the lock held for up to 40 or 3,000 yields, across several T9s; requests), an atomic consumer, a stream consumer and a lossy reader, with random delays and stalls; 4 seeds on a scaled retention (6 epochs, 12 KiB + 4 KiB, W = 2) and 1 on `Retention::M1`, 300 ticks each. Asserted: V18 (digests and work meters equal an unlogged run's); every atomic switch shows S(t), the end state is S(n) and equals I(n); every stream tick is covered by the start image, delivered once in order (each epoch equal to the reference's) or in exactly one lost range, and `lost_ticks` is the ranges' total; every lossy read equals the reference fold; the log's accounting closes (appended + stash drops = ticks; evicted + cleared + retained = appended); after the final `settle` no request is left. Coverage asserted: stash drops, gap clears, `Lagged`, resyncs, image builds and evictions by bytes (one run: 575 stash drops, 28 gap clears, 50 `Lagged`, 54 images built; the counts vary with the schedule). About 3 s in release (load-affected) |

**Findings**

| # | severity | finding | status |
|---|---|---|---|
| R-1 | medium | A waiting image (rule 5: an image whose put met the lock) arrives at the drain without its continuation when the queue evicts it: at T9 the stash reaches the queue together with the new epoch, so 64 stashed epochs plus E(t + 1) exceed `max_epochs` with the ADR's own values, and the stash's newest W are kept whatever their bytes, so the byte rule can evict too. The implementation asserted it could not happen (`debug_assert`, and `Retention::check`'s doc claimed `stash_bytes ≤ queue_bytes` prevents it): a debug build panicked; a release build put the image in the slot, dropped it in the same drain and left the flag cleared, so the request was not served until the consumer requested again (a consumer that requests once would wait forever). Found by the reference test (seed 7, retention {2 epochs, 26,037 B, 1,455 B, W = 1}). The model has the same gap: its `_drain` asserts "an image arrived without continuation", and a throwaway script driving the model's `EpochLog` (100-B epochs, the ADR's 64 epochs, 32 MiB split 24 + 8, W = 8; I(71) waits and the lock is then held for 64 ticks; and 4-MiB epochs with the lock held for 8 ticks, about 133 ms at 60 Hz) trips that assertion in both cases | **Fixed** (`producer.rs`, deviation 26): the drain drops such an image, sets the flag again and counts it in `waiting_images_dropped`; the same call then builds the next image. Both R-1 tests fail without the fix (checked by reverting it once on the final source: in debug builds both, and the random-schedule test, panic at the implementation's assertion; in release builds both fail `waiting_images_dropped == 1`, and the random-schedule test differs from the reference at seed 7, step 41) and pass with it. Erratum proposed for §6 rule 5 and the model; **applied by revision 7** (§6 rule 5; the model's revision 5) |
| R-2 | low | `StreamStats::lost_ticks` counted a lost range twice when a restart image still held (taken, not handed on) was dropped by a second `Lagged`: the range goes on to the next image (correct), which counted it again (303 instead of 202 in the test) | **Fixed** (`consumer.rs`): the range is uncounted when its image is dropped. `review_r2_*` fails without the fix (reverted once: 303) |
| T-1 | low (test gap) | The stage-B mutation S13 (evicted epochs dropped before the lock is released, §6 rule 2) was caught by no test | **Closed**: every drop site goes through `Publisher::release_drops`, which in the crate's unit tests (where no other thread holds the lock) asserts that the lock is free. Mutation re-run on the final source: dropping before the unlock at T9 fails 8 unit tests, at `flush` 3. The same mutation at the image put is equivalent: a put happens only when the slot does not serve the request, and the last drain already dropped a slot image the queue no longer continues, so a put finds the slot empty and drops nothing |
| N-1 | note | V14 is paced (deviation 25), so no threaded test reached stash drops, gap clears or waiting images under contention | Covered by `review_unpaced_contention` |

The review's own contention test first assumed that the stream consumer's first image is I(0)
and that every gap yields its own lost range. Under load the first poll comes later (a start
image I(t₀) covers ticks 1 to t₀), the start image itself can be dropped before it is handed on,
and a second `Lagged` while a restart image is held extends the same range. Those were test
errors, not engine defects. Before the assertions were corrected, 15 of 25 release runs failed
in the first loop (12 with the missing ticks a prefix, the start image's; 3 with one range for
two gaps), then 23 of 25 release and 15 of 25 debug runs (all prefixes), then 2 of 30 release
and 2 of 30 debug runs (a start image dropped before it was handed on). Every failure was one of
these three. The assertions now follow C1 and deviation 16, and the loops below pass.

**Checked without a finding:** `Lagged` exactly at W and W + 1 (above); pull during flush and
settle with a stalled consumer (the contention test and the reference's held flushes); stop and
pause (`settle`, then `flush` per round; Q13: the last request is served by the next flush or
settle); the last tick (stash, waiting image and request left at the last tick, in the
reference's final `settle` and in the contention test); the image slot's continuation rule
against the reference at every step; the binary-counter fold, C6's upload skip bound and the
lossy reader, read against §7 (the lossy reader's folds also in the contention test); rule 4's
bound after every step; no `unsafe`, no float, no `HashMap` and no clock in `src/` (searched).

**Repeated runs of the threaded tests** (2026-12-16; each test binary run alone in a shell loop,
outcome recorded per run; the 1-minute load was 5–12 from other sessions, so the durations are
load-affected and not results):

| binary (library source of the final tree) | runs | outcome | loop time |
|---|---|---|---|
| `review_concurrency`, release | 30 | 30 pass | 77 s |
| `review_concurrency`, debug (the test profile) | 30 | 30 pass | 169 s |
| `stress` (V14, V18), release | 25 | 25 pass | 345 s |
| `log` (V13, Q13; `settle` under contention), release | 25 | 25 pass | 18 s |
| `consumers`, release | 25 | 25 pass | 9 s |
| `review_consumers` (its first two tests), release | 25 | 25 pass | 2 s |
| `renderer` (V15), release | 25 | 25 pass | 241 s |

No flake: every failure met in these loops was one of the review's own test errors described
above, each reproduced in its failure output and fixed in the test before the final loops.

**B-EPOCH-1 re-run** (V19; `cargo run --release -p vx-epoch --example b_epoch_1 -- --world W`
for the four worlds, built from the final library source, 2026-12-16 11:55–11:59 UTC): every
run exits 0 with an empty `failures` list, and every counter of the four documents equals the
implementer's run, field by field (only the date, git, machine, toolchain, load and wall fields
differ). The wall times (74, 34, 32 and 28 s, 1-minute load 2.8–5.0) are load-affected and not
results.

**Review test record (2026-12-16, this machine: 4-core Xeon, AVX-512; all on the final tree,
commands with `CARGO_BUILD_JOBS=2`).** The 1-minute load average was 3.7–7.6 during these runs
(other sessions on the machine), so the durations below are load-affected and are not results.

* `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings`: pass.
* `cargo test --workspace` (debug): 953 passed, 0 failed, 23 ignored (418 s). `vx-epoch`'s
  share: 121 tests (22 unit, 6 `access_scan`, 2 `alloc`, 11 `coherence`, 10 `consumers`, 17
  `errors`, 1 `exhaustive`, 1 `fixture_coherence`, 2 `golden`, 25 `log`, 1 `renderer`, 1
  `review_concurrency`, 3 `review_consumers`, 11 `review_directed`, 5 `review_independent`, 3
  `stress`) and 5 doctests (3 compiling, 2 compile-fail), none ignored.
* `cargo test -p vx-epoch --release -- --include-ignored`: the same 121 tests and 5 doctests
  pass (197 s with the build).
* `cargo check --workspace --all-targets --target x86_64-pc-windows-gnu`: pass.
* `cargo +nightly-2026-12-01 test -p vx-epoch --doc`: 5 pass (2 compile-fail, E0599 checked).
* No Miri run: the review added no `unsafe` (the crate is `#![forbid(unsafe_code)]`).
* No `vx-epoch` test is `#[ignore]`d. The review's slowest test is
  `review_log_equals_the_adr_reference_on_random_schedules` (all 22 unit tests: 31 s in debug,
  8 s in release).

## Revision 7 (ADR 0021 revision 7, 2026-12-16)

ADR 0021 revision 7 answers ADR 0024's amendment requests AR-01 to AR-05 and applies the errata of
this crate's implementation and of its two reviews. Most deviations above are now the ADR's text
("Deviations and interpretations"). The crate changed in four places; each change has a test that
fails without it (the mutation proofs below):

* **Reserved ids** (§3). The module `reserved` holds the tags of the later parts (`0x41` events,
  `0x42` bodies, `0x45` environment, `0x46` field slices, `0x50` attribute planes) and
  `EVENT_KIND_BUILD_FX` = 0x0100, as constants; `canonical::FORMAT` (1) and
  `canonical::VOXEL_PART_TAG` (0x56) are public. No part type, field or placeholder exists (§3
  rule 1).
* **The decoder's rule for a reserved part** (§10.3). A byte after the voxel part that is a
  reserved tag gives `DecodeError::ReservedPart { tag }`; the part is rejected, never skipped. Any
  other trailing byte is still `TrailingBytes`. Format-1 voxel-only streams are unchanged: the
  golden streams and digests of V11 pass as before.
* **Representation preconditions** (§8.5 steps 2 and 6, §9 I4; review finding F3, deviation 2).
  `Mirror::apply` refuses, with `MirrorError::Representation { chunk }`, a transition in which a
  chunk leaves Uniform without each of its bricks listed as retired, changed or kept with
  `REPRESENTATION` (step 2), or after which a touched chunk disagrees with its entry: an Empty
  chunk holds a brick, a Uniform chunk had a brick retired or changed, or a Node chunk holds none
  (step 6). `merge`'s normalization (§8.3) returns `MergeError::Representation { chunk }` for a
  live brick of a chunk whose entry at `to` is Empty or absent and for a Node entry without a live
  brick, instead of an image that breaks VR9 (a debug panic and an invalid release image before).
  The chunk's bricks are found by a Morton key range (`BrickKey`'s order is (lod, Morton), so a
  chunk's 512 bricks are contiguous).
* **VR6 over an image's implied ids** (§2; review note N1). `validate` (and so the decoder and
  `merge`'s VR6 check on image results) rejects an image whose Uniform entries imply overlapping
  id blocks or a block that holds an id of `changed`.

**Tests changed by revision 7.** Tests that pinned revision 6's behaviour now pin revision 7's:
`literal_normalization_keeps_a_brick_of_a_chunk_set_to_empty` became
`a_chunk_set_to_empty_with_a_live_brick_is_refused`; `review_directed.rs`'s `f3a`–`f3d` assert the
refusals (and that the merge gives a valid image or an error, never an invalid image or a panic);
`vr6_does_not_cover_the_implied_ids_of_an_image` became `vr6_covers_the_implied_ids_of_an_image`;
the review's reference (`tests/review/reference.rs`) gained VR6's implied ids and §8.5's steps 2
and 6, written again from the ADR's text, and `perturbed_windows_obey_p1_p3_p4_and_validation`
now requires the crate's `Mirror` to admit exactly when the reference does (its tally: 1,078
decoded, 122 rejected, 520 admitted with `merge` equal to the reference, 236 refused with a merge
error, 322 refused with a valid merge result, 0 panics; rules hit: VR1 4, VR2 17, VR3 4, VR6 76,
VR10 21). Synthetic states that broke the new preconditions were repaired without changing what
they test: the exhaustive per-key states sit next to an anchor brick, so their chunk stays Node
(the counts still equal the model's), `v9_v10_p1_counterexample_is_an_id_error` starts from a
Node image with an anchor brick, and `v9_vr9_shapes`'s Uniform case uses base 512, which no
`changed` id falls into. New: `tests/revision7.rs` (7 tests) and
`src/tests/validation.rs::v9_vr6_implied_ids_of_an_image`. No test on the producer's epochs
changed.

**Revision 7 mutation proofs** (2026-12-16; each mutation applied alone to the final source, then
the file's saved text restored and checked byte for byte; a throwaway script, not in the
repository, ran `CARGO_BUILD_JOBS=2 cargo test -p vx-epoch --no-fail-fast`; every run exited 101
and none failed to compile):

| # | mutation (file) | failing tests |
|---|---|---|
| R1 | `Mirror` step 2 off: a chunk may leave Uniform with unlisted bricks (`epoch_reference.rs`) | `f3a_a_conversion_that_omits_bricks_is_refused`, `f3b_a_conversion_with_exposure_only_records_is_refused`, `perturbed_windows_obey_p1_p3_p4_and_validation`, `a_chunk_leaving_uniform_lists_every_brick` |
| R2 | step 6: an Empty chunk may hold a brick (`epoch_reference.rs`) | `a_chunk_set_to_empty_with_a_live_brick_is_refused`, `perturbed_windows_obey_p1_p3_p4_and_validation`, `an_empty_chunk_holds_no_brick` |
| R3 | step 6: a Uniform chunk's brick may be retired or changed (`epoch_reference.rs`) | `perturbed_windows_obey_p1_p3_p4_and_validation`, `a_uniform_chunk_rewrites_no_brick` |
| R4 | step 6: a Node chunk may hold no brick (`epoch_reference.rs`) | `f3d_a_node_without_bricks_is_refused`, `perturbed_windows_obey_p1_p3_p4_and_validation`, `a_node_chunk_keeps_a_brick` |
| R5 | the chunk's Morton key range ends 8 past its last brick, reaching into other chunks (`epoch_reference.rs`) | 16 tests: `coherence` (`v1_v2_on_a_world_built_empty`, `v2_mirror_content_hash_equals_world`, `v3_sequential_equivalence_on_real_epochs`), `atomic_consumer_c1_to_c4`, `v1_directed_uniform_to_empty_and_node_empty_node_in_one_tick`, `v1_v2_on_fixture_sub_extents`, `v11_golden_transition_stream_and_digest`, `v15_simulated_renderer_a_max_unset_and_3`, `review_unpaced_contention`, three `review_independent` tests, `a_node_chunk_keeps_a_brick` and the three V14 tests |
| R6 | normalization keeps a live brick of an Empty chunk instead of `Representation` (`merge.rs`) | `a_chunk_set_to_empty_with_a_live_brick_is_refused`, `an_empty_chunk_holds_no_brick` |
| R7 | normalization's check for a Node entry without a live brick off (`merge.rs`) | `f3d_a_node_without_bricks_is_refused`, `perturbed_windows_obey_p1_p3_p4_and_validation`, `a_node_chunk_keeps_a_brick` |
| R8 | VR6's implied-id check off (`validate.rs`) | `v9_vr6_implied_ids_of_an_image`, `vr6_covers_the_implied_ids_of_an_image`, `decoder_fuzz_byte_flips`, `an_implied_id_reused_by_a_transition` |
| R9 | the decoder reports a reserved tag as `TrailingBytes` (`canonical.rs`) | `a_reserved_part_is_rejected_never_skipped` |

`reserved_ids_are_pinned` pins the constants themselves: changing any of them fails it.

**Model.** The ADR's model is at revision 5 (`docs/research/prototypes/proto-adr0021/`): the part
frame, the decoder's rejection, the representation preconditions, VR6's implied ids, VR9's
`from < to` (deviation 8) and R-1's rule (deviation 26), each with a control; its full run passes,
and every line of revision 4's run is unchanged.

**Revision 7 test record (2026-12-16, this machine: 4-core Xeon, AVX-512; all on the final tree,
commands with `CARGO_BUILD_JOBS=2`).** The 1-minute load average was 3.5–7.1 at the start and
end of the test runs (other sessions on the machine), so the durations below are not results.

* `cargo fmt --all -- --check` and `cargo clippy --workspace --all-targets -- -D warnings`: pass.
* `cargo test --workspace` (debug): 961 passed, 0 failed, 23 ignored (8 min 7 s). `vx-epoch`'s
  share: 129 tests (23 unit, 6 `access_scan`, 2 `alloc`, 11 `coherence`, 10 `consumers`, 17
  `errors`, 1 `exhaustive`, 1 `fixture_coherence`, 2 `golden`, 25 `log`, 1 `renderer`, 1
  `review_concurrency`, 3 `review_consumers`, 11 `review_directed`, 5 `review_independent`, 7
  `revision7`, 3 `stress`) and 5 doctests (3 compiling, 2 compile-fail), none ignored.
* `cargo test -p vx-epoch --release -- --include-ignored`: the same 129 tests and 5 doctests
  pass (4 min 36 s with the build).
* `cargo check --workspace --all-targets --target x86_64-pc-windows-gnu`: pass.
* `cargo +nightly-2026-12-01 test -p vx-epoch --doc`: 5 pass (2 compile-fail, E0599 checked).
* The model's full run (`python3 -I epoch_model.py`, revision 5): `ALL CHECKS PASSED`.
* No Miri run: the crate is `#![forbid(unsafe_code)]` and has no `unsafe`.

**B-EPOCH-1.** The M1 stage's record is `docs/benchmarks/0012-b-epoch-1-m1.md`, run at this
revision's commit `3b6f844` (`git.dirty: false`). All checks pass on the four worlds under the six
scripts, and every counter of the five example documents equals stage B's run field by field
(562 fields per world, 107 in the 24 × 4 × 24 run; 0 differences). Instruction counts per
iteration: `merge_pair` 313,470, `binary_counter_fold_16` 5,194,167, `image_build` 4,950,819,
`pull_since_16_of_64` 348 (383 before the review's fixes; 348 already at `321686a`),
`flush_idle` 124; the cycle's arms 75,197,060 (A) and 76,431,391 (B). A second run of the same
binary gave equal counts. The record gives the comparison with `321686a` and `04afaf0`, and
quotes no wall time (the 1-minute load was 2.4–8.1).
