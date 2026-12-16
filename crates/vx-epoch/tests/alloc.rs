//! ADR 0021 Verification V17 (allocation), with `vx-bench`'s counting allocator installed as
//! this test binary's global allocator. Counts are per tag (a `vx_bench::alloc` tag scoped
//! around each call on the test's thread; each test has its own tag), so the other test of this
//! binary does not disturb them.
//!
//! In steady state (a cyclic edit workload whose reused buffers have grown to size):
//! - `add_apply` allocates nothing;
//! - `finish_tick`, which also publishes (§6 rule 2), allocates exactly the new epoch's blocks:
//!   the `Arc` and each non-empty list (`retired`, `changed`, `kept`, `entries`, `payloads`), at
//!   most six, with no reallocation and no free. In debug builds `finish_tick` also validates
//!   the epoch, which allocates, grows and frees temporaries before it returns; there the test
//!   checks the net count (allocations − frees) instead, with every epoch kept alive by the test
//!   so that no eviction frees one inside the call. The gross count is checked by
//!   `cargo test -p vx-epoch --release --test alloc`;
//! - `publish` under a held lock (the stash) allocates nothing beyond the epoch's blocks;
//! - `flush` allocates nothing: with the lock free or held, with a stash or without;
//! - consumer calls (§6 rule 1): `pull_since` allocates only its buffer's first reservation;
//!   `get`, `image`, `retained` and `stats` allocate nothing.
//!
//! ME-5's main-thread allocation budget is not fixed until M3; the counts are reported for it.

use std::sync::Arc;

use vx_bench::alloc::{CountingAlloc, Counts, register_tag, scope, set_enabled, snapshot};
use vx_core::IVec3;
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::{Epoch, EpochLog, EpochProducer};
use vx_voxel::{EditOp, Extent, MatFilter, MaterialId, Shape, VoxelWorld};

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc::new();

fn world() -> VoxelWorld {
    // 3 × 2 × 2 chunks: layered ground (Node chunks) at x = 0, 1 and a Uniform chunk at x = 2.
    let e = Extent::from_chunks(IVec3::ZERO, [3, 2, 2]).unwrap();
    VoxelWorld::build(e, &|p: IVec3| -> MaterialId {
        if p.x >= 128 && p.y < 64 {
            1
        } else if p.y < 40 {
            1 + (p.y / 10) as MaterialId
        } else {
            0
        }
    })
    .unwrap()
}

fn bx(lo: [i32; 3], hi: [i32; 3]) -> Shape {
    Shape::voxel_box(IVec3::new(lo[0], lo[1], lo[2]), IVec3::new(hi[0], hi[1], hi[2])).unwrap()
}

/// The cycle's applies for tick `t`: fill a box with material 2, then 3, then carve it, at the
/// Node/Node and Node/Uniform chunk boundaries (exposure, a conversion, `REPRESENTATION`); a
/// second apply on every other tick.
fn ops(t: u64) -> Vec<Vec<EditOp>> {
    let a = bx([60, 30, 10], [70, 45, 20]);
    let b = bx([124, 20, 70], [134, 50, 74]);
    let step = |m: u64| -> Vec<EditOp> {
        match m {
            0 => {
                vec![EditOp::fill(a, 2, MatFilter::Any).unwrap(), EditOp::fill(b, 2, MatFilter::Any).unwrap()]
            }
            1 => {
                vec![EditOp::fill(a, 3, MatFilter::Any).unwrap(), EditOp::fill(b, 3, MatFilter::Any).unwrap()]
            }
            _ => vec![EditOp::carve(a, MatFilter::Any), EditOp::carve(b, MatFilter::Any)],
        }
    };
    let mut v = vec![step(t % 3)];
    if t.is_multiple_of(2) {
        v.push(vec![
            EditOp::fill(bx([10, 40, 90], [14, 44, 94]), (1 + t % 4) as MaterialId, MatFilter::Any).unwrap(),
        ]);
    }
    v
}

fn blocks(e: &Epoch) -> u64 {
    let v = e.voxel();
    1 + [
        !v.retired().is_empty(),
        !v.changed().is_empty(),
        !v.kept().is_empty(),
        !v.entries().is_empty(),
        !v.payloads().is_empty(),
    ]
    .iter()
    .filter(|&&b| b)
    .count() as u64
}

struct Counted<T> {
    value: T,
    counts: Counts,
}

/// Counts `f`'s allocations on this thread under `tag` (one tag per test: tag counters are
/// shared by every thread that uses the tag).
fn counted<T>(tag: &'static str, f: impl FnOnce() -> T) -> Counted<T> {
    let tag = register_tag(tag);
    let before = snapshot().tags[tag.index()];
    let value = {
        let _s = scope(tag);
        f()
    };
    let counts = snapshot().tags[tag.index()].since(&before);
    Counted { value, counts }
}

/// Checks `finish_tick`'s counts against the epoch's blocks (gross in release builds, net in
/// debug builds, see the module documentation).
fn check_finish_tick(c: &Counts, e: &Epoch, what: &str) {
    let b = blocks(e);
    assert!(b <= 6);
    if cfg!(debug_assertions) {
        // Validation's temporaries are allocated, grown and freed inside the call.
        assert_eq!(c.allocs - c.deallocs, b, "{what}: net allocations (debug build) {c:?}");
    } else {
        assert_eq!((c.allocs, c.deallocs, c.reallocs), (b, 0, 0), "{what}: allocations {c:?}");
    }
}

#[test]
fn v17_publish_and_flush_allocate_nothing_finish_tick_only_the_epoch() {
    const P: &str = "vx-epoch.v17.producer";
    set_enabled(true);
    let mut w = world();
    let log = EpochLog::new();
    let mut p = EpochProducer::new(&w, 0, log.clone());
    let mut keep: Vec<Arc<Epoch>> = Vec::with_capacity(400);
    let mut tick = 0u64;
    let mut step = |w: &mut VoxelWorld, p: &mut EpochProducer, keep: &mut Vec<Arc<Epoch>>, measure: bool| {
        tick += 1;
        let mut apply_counts = Counts::default();
        for o in ops(tick) {
            let r = w.apply(tick, &o);
            let c = counted(P, || p.add_apply(&r.delta, &*w));
            apply_counts.allocs += c.counts.allocs;
            apply_counts.reallocs += c.counts.reallocs;
        }
        let c = counted(P, || p.finish_tick(tick, &*w));
        if measure {
            assert_eq!((apply_counts.allocs, apply_counts.reallocs), (0, 0), "add_apply at tick {tick}");
            check_finish_tick(&c.counts, &c.value, &format!("finish_tick {tick}"));
        }
        keep.push(c.value);
    };
    // Warm-up: 12 cycles of the 6-tick period, with flushes.
    for _ in 0..72 {
        step(&mut w, &mut p, &mut keep, false);
        p.flush(&w);
    }
    let (mut finish_ticks, mut flushes, mut stashed) = (0, 0, 0);
    // Steady state, lock free: finish_tick publishes into the queue (evicting by count).
    for _ in 0..60 {
        step(&mut w, &mut p, &mut keep, true);
        finish_ticks += 1;
        let c = counted(P, || p.flush(&w));
        assert!(c.counts.is_zero(), "flush (lock free, nothing stashed): {:?}", c.counts);
        flushes += 1;
    }
    // Under a held lock: publish stashes; flush misses; then a flush publishes the stash.
    for round in 0..5 {
        {
            let _hold = log.hold_lock();
            for _ in 0..(3 + round) {
                step(&mut w, &mut p, &mut keep, true);
                finish_ticks += 1;
                stashed += 1;
                let c = counted(P, || p.flush(&w));
                assert!(!c.value && c.counts.is_zero(), "flush under a held lock: {:?}", c.counts);
                flushes += 1;
            }
        }
        let c = counted(P, || p.flush(&w));
        assert!(c.value, "the flush publishes the stash");
        assert!(c.counts.is_zero(), "flush publishing the stash: {:?}", c.counts);
        flushes += 1;
    }
    let s = p.stats();
    assert_eq!(s.stash_publishes, stashed);
    assert!(log.stats().evicted_by_count > 0, "steady state includes evictions");
    assert_eq!((finish_ticks, flushes, stashed), (85, 90, 25));
    // Counting stays on: another test of this binary may still be measuring.
}

/// V17, consumer side (§6 rule 1): `pull_since` reserves room for `max_epochs` `Arc`s, so a
/// consumer that clears its buffer between pulls allocates once, on its first pull (that the
/// reservation comes before the lock is read from the code: a count cannot see where it ran);
/// `get`, `image`, `image_requested`, `retained`, `slot_tick` and `stats` allocate nothing. Pulls are measured with the producer running
/// between them (its allocations are outside the measured calls).
#[test]
fn v17_consumer_calls_allocate_only_the_first_pull_buffer() {
    const Q: &str = "vx-epoch.v17.consumer";
    set_enabled(true);
    let mut w = world();
    let log = EpochLog::new();
    let mut p = EpochProducer::new(&w, 0, log.clone());
    let mut tick = 0u64;
    let mut run = |w: &mut VoxelWorld, p: &mut EpochProducer, n: u64| {
        for _ in 0..n {
            tick += 1;
            for o in ops(tick) {
                let r = w.apply(tick, &o);
                p.add_apply(&r.delta, &*w);
            }
            p.finish_tick(tick, &*w);
        }
    };
    run(&mut w, &mut p, 80);
    let mut buf: Vec<Arc<Epoch>> = Vec::new();
    let c = counted(Q, || log.pull_since(16, &mut buf));
    assert!(c.value.is_ok() && buf.len() == 64, "{} epochs", buf.len());
    assert_eq!(
        (c.counts.allocs, c.counts.reallocs, c.counts.deallocs),
        (1, 0, 0),
        "first pull: {:?}",
        c.counts
    );
    let (mut pulls, mut pulled) = (1u64, 64u64);
    for round in 0..20u64 {
        let last = buf.last().map(|e| e.to()).expect("pulled");
        buf.clear();
        run(&mut w, &mut p, 1 + round % 5);
        let c = counted(Q, || log.pull_since(last, &mut buf));
        assert!(c.value.is_ok());
        assert!(c.counts.is_zero(), "pull {round}: {:?}", c.counts);
        assert_eq!(buf.first().map(|e| e.to()), Some(last + 1));
        pulls += 1;
        pulled += buf.len() as u64;
        let c = counted(Q, || {
            let g = log.get(last);
            let i = log.image();
            let s = (log.image_requested(), log.retained(), log.slot_tick(), log.stats());
            (g.is_some(), i.is_some(), s.1)
        });
        assert!(c.counts.is_zero(), "get/image/retained/stats {round}: {:?}", c.counts);
        assert!(c.value.0 && !c.value.1, "E(last) retained, the slot's I(0) dropped: {:?}", c.value);
    }
    // A full window again: the buffer's first reservation still suffices.
    buf.clear();
    let oldest = log.retained().expect("retained").0;
    let c = counted(Q, || log.pull_since(oldest, &mut buf));
    assert!(c.value.is_ok() && buf.len() == 64 && c.counts.is_zero(), "{:?}", c.counts);
    pulls += 1;
    pulled += 64;
    let s = log.stats();
    assert_eq!((s.pulls, s.pulled_epochs), (pulls, pulled));
}
