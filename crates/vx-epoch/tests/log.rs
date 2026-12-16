//! ADR 0021 §6 (the log), Verification V13 and V8's `flush`/`settle` guards, Q13 (images while
//! no tick runs). Single-threaded unless stated: a consumer that holds the lock is simulated with
//! `EpochLog::hold_lock`, which `publish` and `flush` meet as a held lock (`try_lock` fails).
//! The image rules that need the lock taken between a publish and an image's put are unit tests
//! (`src/tests/log_rules.rs`).

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use common::{Sim, image_of, small_world};
use vx_core::IVec3;
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::{Epoch, EpochLog, EpochProducer, Lagged, Retention};
use vx_voxel::{ChunkKey, EditOp, Extent, MatFilter, MaterialId, Shape, VoxelWorld, WorldSource};

fn logged(seed: u64) -> Sim {
    Sim::logged(small_world(), EpochLog::new(), seed).keeping_epochs()
}

fn pull(log: &EpochLog, last: u64) -> Result<Vec<Arc<Epoch>>, Lagged> {
    let mut v = Vec::new();
    log.pull_since(last, &mut v).map(|()| v)
}

fn tos(v: &[Arc<Epoch>]) -> Vec<u64> {
    v.iter().map(|e| e.to()).collect()
}

/// Every epoch in `v` is the producer's E(to) (same bytes), contiguous.
fn assert_are_the_producers(sim: &Sim, v: &[Arc<Epoch>]) {
    for (i, e) in v.iter().enumerate() {
        assert_eq!(e.from(), Some(e.to() - 1));
        if i > 0 {
            assert_eq!(e.to(), v[i - 1].to() + 1, "contiguous");
        }
        assert_eq!(e.digest(), sim.digests[e.to() as usize - 1], "E({}) is the producer's", e.to());
        assert!(Arc::ptr_eq(e, &sim.epochs[e.to() as usize - 1]), "the log holds the producer's Arc");
    }
}

/// V13: while a test thread (here: the test itself) holds the lock, the producer publishes 100
/// epochs and every publish returns; after release and one `flush` the stash overflowed: the
/// newest 64 appear in order, 36 were dropped (counted), and a consumer at tick 0 gets `Lagged`
/// with the exact `oldest_from` = 36.
#[test]
fn v13_100_publishes_under_a_held_lock_then_one_flush() {
    let mut sim = logged(11);
    let log = sim.log().clone();
    {
        let _hold = log.hold_lock();
        for _ in 0..100 {
            sim.step(); // returns although the lock is held
        }
    }
    let s = sim.producer.stats();
    assert_eq!(s.stash_publishes, 100);
    assert_eq!(s.stash_drops, 36);
    assert_eq!(s.stash_drops_by_bytes, 0, "the count binds for small epochs");
    assert_eq!(s.stash_epochs, 64);
    assert_eq!(log.retained(), None, "nothing reached the queue under the held lock");
    assert!(sim.flush(), "the flush after release publishes the stash");
    let s = sim.producer.stats();
    assert_eq!((s.flush_publishes, s.stash_epochs, s.gap_clears), (1, 0, 0));
    assert_eq!(log.retained(), Some((36, 100)));
    assert_eq!(pull(&log, 0).unwrap_err(), Lagged { oldest_from: 36 });
    let got = pull(&log, 36).unwrap();
    assert_eq!(tos(&got), (37..=100).collect::<Vec<_>>());
    assert_are_the_producers(&sim, &got);
    assert_eq!(log.image(), None, "the queue no longer continues I(0): the slot is dropped");
    assert_eq!(log.stats().slot_drops, 1);
}

/// V13 without overflow: 50 epochs stashed under a held lock appear, in order and after the
/// epochs already published, at the first flush; no drop, no gap.
#[test]
fn v13_held_lock_without_overflow_publishes_everything_in_order() {
    let mut sim = logged(12);
    let log = sim.log().clone();
    for _ in 0..10 {
        sim.step();
    }
    {
        let _hold = log.hold_lock();
        for _ in 0..50 {
            sim.step();
        }
        assert!(!sim.flush(), "a flush under the held lock does nothing");
    }
    assert_eq!(log.retained(), Some((0, 10)));
    assert!(sim.flush());
    let got = pull(&log, 0).unwrap();
    assert_eq!(tos(&got), (1..=60).collect::<Vec<_>>());
    assert_are_the_producers(&sim, &got);
    let s = sim.producer.stats();
    assert_eq!((s.stash_publishes, s.stash_drops, s.gap_clears, s.flush_lock_misses), (50, 0, 0, 1));
    assert_eq!(log.image().map(|i| i.to()), Some(0), "the queue still starts at tick 0: I(0) is continued");
}

/// V13: a stash drop leaves a gap; the next successful publish clears the queue (counted) and a
/// consumer behind the gap gets `Lagged` with the exact `oldest_from`.
#[test]
fn v13_stash_overflow_after_published_epochs_clears_the_queue() {
    let mut sim = logged(13);
    let log = sim.log().clone();
    for _ in 0..10 {
        sim.step();
    }
    {
        let _hold = log.hold_lock();
        for _ in 0..100 {
            sim.step();
        }
    }
    assert_eq!(sim.producer.stats().stash_drops, 36);
    // The next publish (here at T9, not a flush) gets the lock and finds the gap.
    sim.step();
    assert_eq!(sim.producer.stats().gap_clears, 1);
    assert_eq!(log.stats().cleared_by_gap, 10);
    assert_eq!(log.retained(), Some((47, 111)), "the stash's newest 64 and E(111); 64 by count");
    assert_eq!(pull(&log, 10).unwrap_err(), Lagged { oldest_from: 47 });
    let got = pull(&log, 47).unwrap();
    assert_eq!(tos(&got), (48..=111).collect::<Vec<_>>());
    assert_are_the_producers(&sim, &got);
}

/// V13: `settle` publishes while another thread holds the lock briefly (it blocks until the
/// holder releases).
#[test]
fn v13_settle_publishes_under_contention() {
    let mut sim = logged(14);
    let log = sim.log().clone();
    for _ in 0..5 {
        sim.step();
    }
    let held = Arc::new(AtomicBool::new(false));
    let settling = Arc::new(AtomicBool::new(false));
    let holder = {
        let (log, held, settling) = (log.clone(), held.clone(), settling.clone());
        std::thread::spawn(move || {
            let hold = log.hold_lock();
            held.store(true, Ordering::SeqCst);
            while !settling.load(Ordering::SeqCst) {
                std::thread::yield_now();
            }
            for _ in 0..1000 {
                std::thread::yield_now(); // the main thread is (most likely) blocked in settle
            }
            drop(hold);
        })
    };
    while !held.load(Ordering::SeqCst) {
        std::thread::yield_now();
    }
    sim.step(); // E(6) finds the lock held: stashed
    assert_eq!(sim.producer.stats().stash_publishes, 1);
    assert!(!sim.flush(), "flush never waits");
    settling.store(true, Ordering::SeqCst);
    assert!(sim.settle(), "settle waits for the holder, then publishes");
    holder.join().unwrap();
    assert_eq!(log.retained(), Some((0, 6)));
    assert_eq!(sim.producer.stats().settle_publishes, 1);
}

/// V13, stop: E(50), stashed at the last tick of a run, is published by the next flush.
#[test]
fn v13_stash_left_at_the_last_tick_is_published_by_the_next_flush() {
    let mut sim = logged(15);
    let log = sim.log().clone();
    for _ in 0..49 {
        sim.step();
    }
    {
        let _hold = log.hold_lock();
        sim.step();
    }
    assert_eq!(log.retained(), Some((0, 49)));
    assert!(sim.flush());
    assert_eq!(log.retained(), Some((0, 50)));
    assert_are_the_producers(&sim, &pull(&log, 0).unwrap());
}

/// V13, pause: ticks stop at 20 with the lock held at T9 and during three more frames; E(20) is
/// visible at frame 4, the first frame with the lock free.
#[test]
fn v13_pause_with_the_lock_held_for_three_frames() {
    let mut sim = logged(16);
    let log = sim.log().clone();
    for _ in 0..19 {
        sim.step();
    }
    let hold = log.hold_lock();
    sim.step();
    let mut hold = Some(hold);
    let mut visible_at = None;
    for frame in 1..=9 {
        if frame == 4 {
            hold = None; // the consumer releases the lock
        }
        sim.flush();
        if hold.is_none() && log.retained().map(|r| r.1) == Some(20) {
            visible_at = Some(frame);
            break;
        }
    }
    assert_eq!(visible_at, Some(4));
    assert_eq!(sim.producer.stats().flush_lock_misses, 3);
}

/// V13: retention by count: after 70 small epochs the queue holds the newest 64; 6 were evicted
/// by count, none by bytes.
#[test]
fn v13_retention_by_count() {
    let mut sim = logged(17);
    let log = sim.log().clone();
    for _ in 0..70 {
        sim.step();
    }
    let s = log.stats();
    assert_eq!((s.queue_epochs, s.evicted_by_count, s.evicted_by_bytes), (64, 6, 0));
    assert_eq!(log.retained(), Some((6, 70)));
    assert!(s.queue_bytes <= Retention::M1.queue_bytes);
    assert_eq!(s.queue_bytes, sim.epochs[6..].iter().map(|e| e.byte_size()).sum::<u64>());
}

/// V13: retention by bytes with scaled budgets: the queue never holds more than its budget
/// unless it holds only its newest W; the stash likewise; the newest W are never evicted.
#[test]
fn v13_retention_by_bytes_scaled() {
    let r = Retention { max_epochs: 64, queue_bytes: 6 * 1024, stash_bytes: 2 * 1024, min_window: 8 };
    let mut sim = Sim::logged(small_world(), EpochLog::with_retention(r), 18).keeping_epochs();
    let log = sim.log().clone();
    for round in 0..4 {
        for _ in 0..30 {
            sim.step();
            let s = log.stats();
            let (_, newest) = log.retained().unwrap();
            assert_eq!(newest, sim.tick, "every epoch reached the queue");
            assert!(s.queue_epochs >= 8.min(sim.tick), "the newest W are never evicted");
            assert!(
                s.queue_bytes <= r.queue_bytes || s.queue_epochs <= 8,
                "tick {}: {} epochs, {} B",
                sim.tick,
                s.queue_epochs,
                s.queue_bytes
            );
        }
        // A held lock across 20 ticks: the stash keeps its budget or its newest W.
        let _hold = log.hold_lock();
        for _ in 0..20 {
            sim.step();
            let p = sim.producer.stats();
            assert!(p.stash_bytes <= r.stash_bytes || p.stash_epochs <= 8, "round {round}");
            assert!(p.stash_epochs >= 1);
        }
    }
    sim.flush();
    let s = log.stats();
    let p = sim.producer.stats();
    assert!(s.evicted_by_bytes > 0, "the bytes bind");
    assert!(p.stash_drops_by_bytes > 0, "the stash's bytes bind");
    assert_eq!(p.stash_drops, p.stash_drops_by_bytes);
    // The log's peak stays within §6 rule 4's bound: each part holds its budget or W epochs.
    let w8 = 8 * p.largest_epoch_bytes;
    assert!(p.log_peak_bytes <= r.queue_bytes.max(w8) + r.stash_bytes.max(w8));
    assert_eq!(p.largest_epoch_bytes, sim.epochs.iter().map(|e| e.byte_size()).max().unwrap());
}

// ------------------------------------------------------------------------------------------------
// Large epochs at the ADR's budgets (24 MiB queue, 8 MiB stash).

/// A world of `n` chunks, all Uniform material 1, so a one-voxel carve in a chunk converts it to
/// Node and lists its 511 other bricks as `kept` `REPRESENTATION` (≈ 14.4 KB per chunk).
fn uniform_world(n: [u32; 3]) -> VoxelWorld {
    struct U;
    impl WorldSource for U {
        fn material(&self, _p: IVec3) -> MaterialId {
            1
        }
        fn chunk_hint(&self, _c: ChunkKey) -> Option<MaterialId> {
            Some(1)
        }
    }
    VoxelWorld::build(Extent::from_chunks(IVec3::ZERO, n).unwrap(), &U).unwrap()
}

/// One apply carving voxel (35, 35, 35) + `d` of each of the first `k` chunks in Morton order
/// (inside brick (4, 4, 4): no exposure outside it).
fn carve_one_voxel_per_chunk(w: &VoxelWorld, k: usize, d: i32) -> Vec<EditOp> {
    w.extent()
        .chunks_morton()
        .into_iter()
        .take(k)
        .map(|c| {
            let p = c.min_voxel() + IVec3::splat(35 + d);
            EditOp::carve(Shape::voxel_box(p, p + IVec3::ONE).unwrap(), MatFilter::Any)
        })
        .collect()
}

/// V13: one epoch above 24 MiB between small ones leaves a consumer up to W − 1 ticks behind
/// without `Lagged`. While the large epoch is among the newest W, the bytes bind and the queue
/// keeps exactly its newest W, so a consumer W + 1 ticks behind does get `Lagged` (the boundary
/// is exact); once it is evicted the queue grows again.
#[test]
fn v13_one_epoch_above_24_mib_keeps_the_minimum_window() {
    let mut sim = Sim::logged(uniform_world([16, 8, 16]), EpochLog::new(), 0).keeping_epochs();
    let log = sim.log().clone();
    let w = Retention::M1.min_window as u64;
    let small = |sim: &Sim, i: i32| vec![carve_one_voxel_per_chunk(&sim.world, 1, 1 + i % 3)];
    for i in 0..5 {
        let ops = small(&sim, i);
        sim.step_ops(&ops);
    }
    let big = vec![carve_one_voxel_per_chunk(&sim.world, 2048, 0)];
    let e = sim.step_ops(&big);
    assert_eq!(e.to(), 6);
    assert!(e.byte_size() > Retention::M1.queue_bytes, "E(6) holds {} B", e.byte_size());
    assert!(e.voxel().kept().len() >= 2047 * 511, "REPRESENTATION records of the converted chunks");
    let mut lagged_at_w_plus_1 = 0;
    for i in 0..30 {
        let m = sim.tick;
        for lag in 0..w.min(m + 1) {
            let got =
                pull(&log, m - lag).unwrap_or_else(|l| panic!("a consumer {lag} ticks behind at {m}: {l}"));
            assert_eq!(tos(&got), ((m - lag + 1)..=m).collect::<Vec<_>>());
        }
        let s = log.stats();
        if s.queue_bytes > Retention::M1.queue_bytes {
            assert_eq!(s.queue_epochs, w.min(m), "the bytes bind: exactly the newest W are kept");
            if m > w {
                assert_eq!(pull(&log, m - w - 1).unwrap_err(), Lagged { oldest_from: m - w });
                lagged_at_w_plus_1 += 1;
            }
        }
        let ops = small(&sim, i);
        sim.step_ops(&ops);
    }
    assert_eq!(lagged_at_w_plus_1, 5, "ticks 9–13 keep exactly W epochs");
    let s = log.stats();
    // E(1)–E(6) left by bytes (E(6) at tick 14, the first tick it is not among the newest W);
    // since then the queue holds every epoch (the count does not bind before 64).
    assert_eq!((s.evicted_by_bytes, s.evicted_by_count), (6, 0));
    assert_eq!(log.retained(), Some((6, 36)));
    assert!(s.queue_peak_bytes > Retention::M1.queue_bytes);
    assert!(sim.producer.stats().largest_epoch_bytes == e.byte_size());
}

/// V13: a stashed epoch above 8 MiB followed by one more stashed epoch is not dropped (the
/// stash never drops its newest W for bytes); both reach the queue at the next flush.
#[test]
fn v13_stashed_epoch_above_8_mib_and_one_more_are_kept() {
    let mut sim = Sim::logged(uniform_world([8, 8, 12]), EpochLog::new(), 0).keeping_epochs();
    let log = sim.log().clone();
    sim.step_ops(&[]);
    {
        let _hold = log.hold_lock();
        let big = vec![carve_one_voxel_per_chunk(&sim.world, 700, 0)];
        let e = sim.step_ops(&big);
        assert!(e.byte_size() > Retention::M1.stash_bytes, "E(2) holds {} B", e.byte_size());
        let small = vec![carve_one_voxel_per_chunk(&sim.world, 1, 2)];
        sim.step_ops(&small);
        let p = sim.producer.stats();
        assert_eq!((p.stash_epochs, p.stash_drops), (2, 0));
        assert!(p.stash_bytes > Retention::M1.stash_bytes);
    }
    assert!(sim.flush());
    let got = pull(&log, 0).unwrap();
    assert_eq!(tos(&got), vec![1, 2, 3]);
    assert_are_the_producers(&sim, &got);
}

// ------------------------------------------------------------------------------------------------
// Images (§6 rule 5) and Q13: requests while no tick runs.

/// V13: a consumer that starts before the first tick, while no tick runs, takes I(0) from the
/// slot (an empty queue continues it), and no image is built; it then follows ticks 1–3.
#[test]
fn v13_consumer_before_the_first_tick_takes_i0_from_the_slot() {
    let mut sim = logged(21);
    let log = sim.log().clone();
    let mut taken = None;
    for _ in 0..100 {
        // paused before tick 1: one flush per iteration
        if let Some(img) = log.image() {
            taken = Some(img);
            break;
        }
        log.request_image();
        sim.flush();
    }
    let img = taken.expect("I(0) from the slot at the first paused iteration");
    assert_eq!((img.from(), img.to()), (None, 0));
    assert_eq!(img.digest(), image_of(&sim.world, 0).digest());
    assert_eq!(sim.producer.stats().images_built, 0);
    let mut mirror = vx_epoch::epoch_reference::Mirror::new(sim.world.extent());
    mirror.apply(&img).unwrap();
    for _ in 0..3 {
        sim.step();
        sim.flush();
        for e in pull(&log, mirror.to().unwrap()).unwrap() {
            mirror.apply(&e).unwrap();
        }
        assert_eq!(mirror.to(), Some(sim.tick));
        assert_eq!(common::mirror_state_digest(&mirror), common::world_state_digest(&sim.world));
    }
}

/// V13: a request is served by the slot while the queue still continues it (nothing built), and
/// otherwise by an image of the last finished tick, built at `finish_tick` (lock free).
#[test]
fn v13_request_served_by_a_continued_slot_or_a_build_at_t9() {
    let mut sim = logged(22);
    let log = sim.log().clone();
    for _ in 0..30 {
        sim.step();
    }
    log.request_image();
    sim.step();
    let s = sim.producer.stats();
    assert_eq!((s.image_requests_served_by_slot, s.images_built), (1, 0));
    assert!(!log.image_requested());
    assert_eq!(log.image().unwrap().to(), 0);
    for _ in 0..70 {
        sim.step();
    }
    assert_eq!(log.image(), None, "I(0) is no longer continued");
    log.request_image();
    sim.step();
    let s = sim.producer.stats();
    assert_eq!((s.image_requests_served_by_slot, s.images_built), (1, 1));
    let img = log.image().unwrap();
    assert_eq!(img.to(), 102, "built at T9 of tick 102, the request's next tick");
    assert_eq!(img.digest(), sim.image().digest(), "the image is I(102) of the world");
}

/// Q13 case 1 (V14's end of a run): a consumer that applied I(0) and stalled through a 300-tick
/// run meets `Lagged` after `settle`; its request is served by the first tick-free `flush`, with
/// one image equal to the world's I(300).
#[test]
fn q13_lagged_after_the_last_tick_is_served_by_the_next_flush() {
    let mut sim = logged(23);
    let log = sim.log().clone();
    let i0 = log.image().unwrap();
    for _ in 0..300 {
        sim.step();
    }
    sim.settle();
    assert_eq!(pull(&log, i0.to()).unwrap_err(), Lagged { oldest_from: 236 });
    assert_eq!(log.image(), None);
    log.request_image();
    let mut served = None;
    for it in 1..=1000 {
        sim.flush(); // the driver: settle, then flush per iteration
        if log.image().is_some() {
            served = Some(it);
            break;
        }
    }
    assert_eq!(served, Some(1));
    let img = log.image().unwrap();
    assert_eq!((img.to(), img.digest()), (300, sim.image().digest()));
    assert_eq!(sim.producer.stats().images_built, 1);
    assert!(pull(&log, 300).unwrap().is_empty());
}

/// Q13 case 2: a request deferred at the last tick before a pause (E(101) stashed) is served by
/// the first paused `flush`, with I(101).
#[test]
fn q13_request_deferred_at_the_last_tick_before_a_pause() {
    let mut sim = logged(24);
    let log = sim.log().clone();
    for _ in 0..100 {
        sim.step();
    }
    log.request_image();
    {
        let _hold = log.hold_lock();
        sim.step();
    }
    let s = sim.producer.stats();
    assert_eq!((s.image_requests_deferred, s.images_built), (1, 0));
    assert!(log.image_requested());
    sim.flush();
    let img = log.image().expect("served by the first paused flush");
    assert_eq!((img.to(), img.digest()), (101, sim.image().digest()));
    assert!(!log.image_requested());
    assert_eq!(sim.producer.stats().images_built, 1);
}

/// Q13 case 3: a request made during a pause whose first `flush` meets a held lock is served by
/// the second.
#[test]
fn q13_request_during_a_pause_first_flush_meets_a_held_lock() {
    let mut sim = logged(25);
    let log = sim.log().clone();
    for _ in 0..100 {
        sim.step();
        sim.flush();
    }
    assert_eq!(log.image(), None);
    log.request_image();
    {
        let _hold = log.hold_lock();
        assert!(!sim.flush());
        assert_eq!(sim.producer.stats().images_built, 0, "a flush under a held lock builds nothing");
    }
    sim.flush();
    let img = log.image().expect("served by the second paused flush");
    assert_eq!((img.to(), img.digest()), (100, sim.image().digest()));
}

/// §6 rule 5: `settle` serves a pending request too (with a blocking put).
#[test]
fn settle_serves_a_pending_request() {
    let mut sim = logged(26);
    let log = sim.log().clone();
    for _ in 0..80 {
        sim.step();
    }
    log.request_image();
    {
        let _hold = log.hold_lock();
        sim.step(); // stashed: the request is deferred
    }
    assert!(sim.settle());
    let img = log.image().unwrap();
    assert_eq!((img.to(), img.digest()), (81, sim.image().digest()));
}

// ------------------------------------------------------------------------------------------------
// V8: guards of flush and settle; one producer per log.

fn sim_with_unreported_apply() -> Sim {
    let mut sim = logged(31);
    sim.step();
    let t = sim.tick + 1;
    let op = common::fill(IVec3::new(0, 70, 0), IVec3::new(3, 73, 3), 2);
    sim.world.apply(t, &[op]);
    sim
}

/// V8: `flush` with an unreported apply panics.
#[test]
#[should_panic(expected = "flush: an apply since the last finish_tick")]
fn v8_flush_with_an_unreported_apply_panics() {
    sim_with_unreported_apply().flush();
}

/// V8: `settle` with an unreported apply panics.
#[test]
#[should_panic(expected = "settle: an apply since the last finish_tick")]
fn v8_settle_with_an_unreported_apply_panics() {
    sim_with_unreported_apply().settle();
}

/// V8: `flush` inside an open tick (an apply reported, the tick not finished) panics.
#[test]
#[should_panic(expected = "flush: an apply since the last finish_tick")]
fn v8_flush_inside_an_open_tick_panics() {
    let mut sim = logged(32);
    let op = common::fill(IVec3::new(0, 70, 0), IVec3::new(3, 73, 3), 2);
    let r = sim.world.apply(1, &[op]);
    sim.producer.add_apply(&r.delta, &sim.world);
    sim.flush();
}

/// V8: `flush` on another world panics.
#[test]
#[should_panic(expected = "flush: the view is not the producer's world")]
fn v8_flush_on_another_world_panics() {
    let mut sim = logged(33);
    let other = VoxelWorld::new(Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap());
    sim.producer.flush(&other);
}

/// The producer is the log's only writer: a second producer on one log panics.
#[test]
#[should_panic(expected = "the log already has a producer")]
fn a_second_producer_on_one_log_panics() {
    let w = small_world();
    let log = EpochLog::new();
    let _a = EpochProducer::new(&w, 0, log.clone());
    let _b = EpochProducer::new(&w, 0, log);
}

/// An unlogged producer's `flush` and `settle` only check their guard.
#[test]
fn unlogged_flush_and_settle_do_nothing() {
    let mut sim = Sim::unlogged(small_world(), 34);
    sim.step();
    assert!(!sim.flush());
    assert!(!sim.settle());
    assert!(sim.producer.log().is_none());
}

/// The record sizes §6 rule 3 counts equal ADR 0021 Context's measured sizes.
#[test]
fn record_sizes_equal_the_adrs() {
    use vx_epoch::log::*;
    assert_eq!(
        (RETIRED_RECORD_BYTES, CHANGED_RECORD_BYTES, KEPT_RECORD_BYTES, ENTRY_RECORD_BYTES),
        (20, 36, 28, 24)
    );
}

/// `get` returns retained epochs by `to`, and none outside the queue.
#[test]
fn get_returns_retained_epochs() {
    let mut sim = logged(35);
    let log = sim.log().clone();
    for _ in 0..70 {
        sim.step();
    }
    for t in 0..=72u64 {
        let got = log.get(t);
        if (7..=70).contains(&t) {
            assert!(Arc::ptr_eq(&got.unwrap(), &sim.epochs[t as usize - 1]));
        } else {
            assert!(got.is_none(), "{t}");
        }
    }
}

/// A consumer that panics while it holds the lock poisons it; the log is used as is (its state
/// is consistent: holders only clone `Arc`s), so the producer and other consumers go on.
#[test]
fn a_poisoned_lock_is_used_as_is() {
    let mut sim = logged(36);
    let log = sim.log().clone();
    for _ in 0..3 {
        sim.step();
    }
    let l2 = log.clone();
    let r = std::thread::spawn(move || {
        let _hold = l2.hold_lock();
        panic!("a consumer panics while it holds the log's lock (expected by this test)");
    })
    .join();
    assert!(r.is_err());
    sim.step();
    assert_eq!(log.retained(), Some((0, 4)));
    assert_eq!(tos(&pull(&log, 0).unwrap()), vec![1, 2, 3, 4]);
    assert_eq!(sim.producer.stats().stash_publishes, 0);
    assert!(!sim.settle(), "nothing stashed; settle takes the poisoned lock too");
}
