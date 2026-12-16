//! ADR 0021 Verification V14 (M1 form: tick epochs, no audio events) and V18.
//!
//! One producer thread and three consumer threads (atomic, stream, lossy) on one log, with
//! seeded random delays (`yield_now` counts, never sleeps) and, per variant, stalls beyond
//! retention, a stall through the last tick, a consumer lock held across producer ticks and image
//! requests. Every assertion is on counts and digests, never on timing:
//!
//! - **Pacing (the test driver's).** The producer does not start a tick while an active (not
//!   stalled) consumer's cursor is more than `PACE` ticks behind, nor while its stash holds
//!   `STASH_PACE` epochs (a consumer preempted inside the lock); it calls `flush` and yields
//!   meanwhile, so requests are served. A lock hold suspends both rules for exactly
//!   `HOLD_TICKS` ticks. An active consumer thus lags at most `PACE + HOLD_TICKS + 1 < W` ticks,
//!   so it never meets `Lagged`, whatever the scheduler does, and the stash never overflows. A
//!   stall marks the consumer stalled. A stall beyond retention ends when `Lagged` is certain
//!   (the oldest retained epoch starts after its cursor); from that moment the producer paces
//!   on the consumer again, whether or not its thread has seen it yet (it may be descheduled),
//!   so the producer cannot run on into the consumer's next stall. A stall through the last
//!   tick ends after `settle`. Resync counts are therefore exact.
//! - **Ground truth.** An unlogged reference run of the same seed gives per-tick digests, work
//!   meters and state digests S(t) (`common::world_state_digest`).
//! - **V18.** The logged producer's digests and meters equal the reference's in every variant.
//! - **V14.** After the producer stops: `settle`, then `flush` once per round until every
//!   consumer has drained; the atomic consumer's mirror equals S(n) and the state of I(n); the
//!   stream consumer received every tick epoch exactly once, in order, except its lost ranges
//!   (exactly one per stall); every lossy read equals the reference fold.
//!
//! Each consumer thread loops with a failure bound of 600 s wall time (a hang is reported, never
//! a timing result).

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use common::{Sim, image_of, mirror_state_digest, small_world};
use vx_core::Rng;
use vx_epoch::consumer::{AtomicPoll, RangeError, StreamPoll};
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::epoch_reference::Mirror;
use vx_epoch::{
    AtomicConsumer, Epoch, EpochLog, LossyReader, ProducerStats, StreamConsumer, StreamItem, TickMeter, fold,
};
use vx_voxel::VoxelWorld;

/// Ticks the producer may run ahead of an active consumer's cursor.
const PACE: u64 = 3;
/// Stashed epochs at which the producer waits for the lock (outside holds).
const STASH_PACE: u64 = 6;
/// Failure bound for any wait (a hang is a failure, not a measurement).
const BOUND: Duration = Duration::from_secs(600);
/// Hold points: the lossy thread holds the lock across 3 producer ticks at these ticks.
const HOLD_EVERY: u64 = 100;
const HOLD_OFFSET: u64 = 50;
const HOLD_TICKS: u64 = 3;
/// Stall states of a consumer: active; stalled until `Lagged` is certain; stalled until the
/// producer has settled.
const ACTIVE: u8 = 0;
const BEYOND: u8 = 1;
const LAST: u8 = 2;
// An active consumer's lag stays below W = 8, and the stash below its 64 epochs.
const _: () = assert!(PACE + HOLD_TICKS + 1 < 8 && STASH_PACE + HOLD_TICKS + 1 < 64);

#[derive(Clone, Copy, Debug)]
struct Variant {
    seed: u64,
    sched: u64,
    ticks: u64,
    consumers: bool,
    stalls: bool,
    holds: bool,
    requests: bool,
}

struct Reference {
    digests: Vec<u64>,
    meters: Vec<TickMeter>,
    states: Vec<u64>,
    epochs: Vec<Arc<Epoch>>,
    world: VoxelWorld,
}

fn reference(seed: u64, ticks: u64) -> Reference {
    let mut sim = Sim::unlogged(small_world(), seed).recording_states().keeping_epochs();
    for _ in 0..ticks {
        sim.step();
    }
    Reference {
        digests: sim.digests,
        meters: sim.meters,
        states: sim.states,
        epochs: sim.epochs,
        world: sim.world,
    }
}

/// Shared between the threads.
struct Shared {
    /// The producer's last finished tick.
    tick: AtomicU64,
    /// Set after `settle`.
    done: AtomicBool,
    /// Pull cursors (`u64::MAX`: none yet) and stall states (`ACTIVE`, `BEYOND`, `LAST`) of the
    /// atomic and stream consumers.
    cursor: [AtomicU64; 2],
    stall: [AtomicU8; 2],
    drained: [AtomicBool; 3],
    /// The hold point the producer asks for (0: none) and whether the lossy thread holds it.
    hold_req: AtomicU64,
    hold_active: AtomicBool,
}

fn check_bound(start: Instant, what: &str) {
    assert!(start.elapsed() < BOUND, "{what}: no progress within the failure bound");
}

fn yields(rng: &mut Rng, max: i32) {
    for _ in 0..rng.range_i32(0, max) {
        std::thread::yield_now();
    }
}

/// The producer thread: n ticks, `flush` after each, pacing, hold rendezvous; then `settle` and
/// `flush` per round until every consumer has drained. Returns digests, meters and stats.
fn produce(v: Variant, log: Arc<EpochLog>, sh: &Shared) -> (Vec<u64>, Vec<TickMeter>, ProducerStats, u64) {
    let mut sim = Sim::logged(small_world(), log, v.seed);
    let start = Instant::now();
    let mut holds = 0;
    while sim.tick < v.ticks {
        // Pacing (the test driver's, not the engine's): during a hold, run at most HOLD_TICKS
        // ticks past the hold point; otherwise wait while the stash holds STASH_PACE epochs (a
        // consumer preempted inside the lock) or an active consumer lags by more than PACE.
        loop {
            let hold = sh.hold_active.load(Ordering::SeqCst);
            let wait_hold = hold && sim.tick >= sh.hold_req.load(Ordering::SeqCst) + HOLD_TICKS;
            let stash_full = !hold && sim.producer.stats().stash_epochs >= STASH_PACE;
            let lags = v.consumers
                && !hold
                && (0..2).any(|i| {
                    let c = sh.cursor[i].load(Ordering::SeqCst);
                    let paces = match sh.stall[i].load(Ordering::SeqCst) {
                        ACTIVE => true,
                        // Once `Lagged` is certain the stall is over for the producer, even
                        // before the consumer's thread sees it.
                        BEYOND => sim.log().retained().is_some_and(|(oldest_from, _)| oldest_from > c),
                        _ => false,
                    };
                    paces && (c == u64::MAX || c + PACE < sim.tick)
                });
            if !(wait_hold || stash_full || lags) {
                break;
            }
            sim.flush();
            std::thread::yield_now();
            check_bound(start, "producer pacing");
        }
        sim.step();
        sh.tick.store(sim.tick, Ordering::SeqCst);
        if v.holds && sim.tick % HOLD_EVERY == HOLD_OFFSET {
            // Rendezvous: the lossy thread takes the lock and holds it for HOLD_TICKS ticks.
            sh.hold_req.store(sim.tick, Ordering::SeqCst);
            while !sh.hold_active.load(Ordering::SeqCst) {
                std::thread::yield_now();
                check_bound(start, "producer waiting for a hold");
            }
            holds += 1;
        }
        sim.flush();
    }
    sim.settle();
    sh.done.store(true, Ordering::SeqCst);
    while v.consumers && !sh.drained.iter().all(|d| d.load(Ordering::SeqCst)) {
        sim.flush();
        std::thread::yield_now();
        check_bound(start, "producer waiting for the consumers to drain");
    }
    (sim.digests, sim.meters, sim.producer.stats(), holds)
}

struct AtomicResult {
    resyncs: u64,
    stalls: u64,
    switches: u64,
    mirror: Mirror,
}

/// The atomic consumer thread: poll, freeze, switch after a random number of polls; checks S(t)
/// at every switch; stalls per variant.
fn atomic(v: Variant, log: Arc<EpochLog>, sh: &Shared, r: &Reference) -> AtomicResult {
    let mut rng = Rng::new(v.sched, 1, 0);
    let mut c = AtomicConsumer::new(log.clone());
    let mut mirror = Mirror::new(r.world.extent());
    let (mut stall_beyond_done, mut stall_last_done, mut stalls) = (false, false, 0);
    let mut upload_polls = 0;
    let start = Instant::now();
    loop {
        check_bound(start, "atomic consumer");
        let cur = c.cursor();
        if v.stalls && !c.is_waiting() {
            let cur = cur.expect("an image was taken");
            if !stall_beyond_done && cur >= 150 {
                stall_beyond_done = true;
                stalls += 1;
                sh.stall[0].store(BEYOND, Ordering::SeqCst);
                while !log.retained().is_some_and(|(oldest_from, _)| oldest_from > cur) {
                    std::thread::yield_now();
                    check_bound(start, "atomic stall beyond retention");
                }
                sh.stall[0].store(ACTIVE, Ordering::SeqCst);
            } else if !stall_last_done && cur + 100 >= v.ticks {
                stall_last_done = true;
                stalls += 1;
                sh.stall[0].store(LAST, Ordering::SeqCst);
                while !sh.done.load(Ordering::SeqCst) {
                    std::thread::yield_now();
                    check_bound(start, "atomic stall through the last tick");
                }
                sh.stall[0].store(ACTIVE, Ordering::SeqCst);
            }
        }
        let p = c.poll();
        if let Some(t) = c.cursor() {
            sh.cursor[0].store(t, Ordering::SeqCst);
        }
        if p != AtomicPoll::WaitingForImage {
            if c.frozen().is_none() {
                c.freeze();
                upload_polls = rng.range_i32(0, 4);
            }
            if c.frozen().is_some() {
                if upload_polls == 0 {
                    let f = c.switch().unwrap();
                    if f.restart {
                        mirror = Mirror::new(mirror.extent());
                    }
                    mirror.apply(&f.transition).unwrap();
                    let t = f.transition.to();
                    assert_eq!(
                        mirror_state_digest(&mirror),
                        r.states[t as usize],
                        "atomic: S({t}) at a switch"
                    );
                } else {
                    upload_polls -= 1;
                }
            }
        }
        if sh.done.load(Ordering::SeqCst) && c.is_idle() && c.shown_to() == Some(v.ticks) {
            break;
        }
        yields(&mut rng, 20);
    }
    sh.drained[0].store(true, Ordering::SeqCst);
    let s = c.stats();
    AtomicResult { resyncs: s.resyncs, stalls, switches: s.switches, mirror }
}

struct StreamResult {
    delivered: Vec<u64>,
    lost: Vec<(u64, u64)>,
    images: u64,
    gaps: u64,
    stalls: u64,
}

/// The stream consumer thread: hands on a random number of held items per poll; checks every
/// epoch's digest and the state after every item.
fn stream(v: Variant, log: Arc<EpochLog>, sh: &Shared, r: &Reference) -> StreamResult {
    let mut rng = Rng::new(v.sched, 2, 0);
    let mut c = StreamConsumer::new(log.clone());
    let mut mirror = Mirror::new(r.world.extent());
    let (mut delivered, mut lost, mut images) = (Vec::new(), Vec::new(), 0);
    let (mut stall_beyond_done, mut stall_last_done, mut stalls) = (false, false, 0);
    let start = Instant::now();
    loop {
        check_bound(start, "stream consumer");
        if v.stalls && !c.is_waiting() {
            let cur = c.cursor().expect("an image was taken");
            if !stall_beyond_done && cur >= 220 {
                stall_beyond_done = true;
                stalls += 1;
                sh.stall[1].store(BEYOND, Ordering::SeqCst);
                while !log.retained().is_some_and(|(oldest_from, _)| oldest_from > cur) {
                    std::thread::yield_now();
                    check_bound(start, "stream stall beyond retention");
                }
                sh.stall[1].store(ACTIVE, Ordering::SeqCst);
            } else if !stall_last_done && cur + 80 >= v.ticks {
                stall_last_done = true;
                stalls += 1;
                sh.stall[1].store(LAST, Ordering::SeqCst);
                while !sh.done.load(Ordering::SeqCst) {
                    std::thread::yield_now();
                    check_bound(start, "stream stall through the last tick");
                }
                sh.stall[1].store(ACTIVE, Ordering::SeqCst);
            }
        }
        let p = c.poll();
        if let Some(t) = c.cursor() {
            sh.cursor[1].store(t, Ordering::SeqCst);
        }
        let hand_on = if p == StreamPoll::WaitingForImage { 0 } else { rng.range_i32(0, 6) };
        let all = sh.done.load(Ordering::SeqCst);
        let mut n = 0;
        while all || n < hand_on {
            let Some(item) = c.next_item() else { break };
            n += 1;
            match item {
                StreamItem::Epoch(e) => {
                    let t = e.to();
                    assert_eq!(e.from(), Some(t - 1));
                    assert_eq!(e.digest(), r.digests[t as usize - 1], "stream: E({t}) is the reference's");
                    mirror.apply(&e).unwrap();
                    delivered.push(t);
                }
                StreamItem::Image { image, lost: l } => {
                    images += 1;
                    mirror = Mirror::new(mirror.extent());
                    mirror.apply(&image).unwrap();
                    if let Some(range) = l {
                        lost.push(range);
                    }
                }
            }
            let t = mirror.to().unwrap();
            assert_eq!(mirror_state_digest(&mirror), r.states[t as usize], "stream: S({t})");
        }
        if all && !c.is_waiting() && c.cursor() == Some(v.ticks) && c.held_items() == 0 {
            break;
        }
        yields(&mut rng, 20);
    }
    sh.drained[1].store(true, Ordering::SeqCst);
    StreamResult { delivered, lost, images, gaps: c.stats().gaps, stalls }
}

/// The lossy thread: reads random retained ranges and checks them against the reference folds;
/// takes the lock at the producer's hold points and holds it across HOLD_TICKS ticks; requests
/// an image after each hold (variant `requests`).
fn lossy(v: Variant, log: Arc<EpochLog>, sh: &Shared, r: &Reference) -> (u64, u64) {
    let mut rng = Rng::new(v.sched, 3, 0);
    let mut reader = LossyReader::new(log.clone());
    let (mut reads, mut holds, mut last_hold) = (0u64, 0u64, 0u64);
    let start = Instant::now();
    let read_one = |reader: &mut LossyReader, rng: &mut Rng| -> bool {
        let Some((oldest_from, newest_to)) = log.retained() else { return false };
        let a = oldest_from + rng.below_u64(newest_to - oldest_from);
        let b = a + 1 + rng.below_u64((newest_to - a).min(12));
        match reader.read_range(a, b) {
            Ok(e) => {
                assert_eq!((e.from(), e.to()), (Some(a), b));
                let want = fold(&r.epochs[a as usize..b as usize]).unwrap();
                assert_eq!(e.digest(), want.digest(), "lossy: F({}..{b})", a + 1);
                true
            }
            // The producer may evict the range between `retained` and the read.
            Err(RangeError::NotRetained { oldest_from }) => {
                assert!(oldest_from > a);
                false
            }
            Err(e) => panic!("lossy: {e}"),
        }
    };
    loop {
        check_bound(start, "lossy reader");
        let req = sh.hold_req.load(Ordering::SeqCst);
        if v.holds && req > last_hold {
            last_hold = req;
            let hold = log.hold_lock();
            sh.hold_active.store(true, Ordering::SeqCst);
            while sh.tick.load(Ordering::SeqCst) < req + HOLD_TICKS && !sh.done.load(Ordering::SeqCst) {
                std::thread::yield_now();
                check_bound(start, "lossy hold");
            }
            sh.hold_active.store(false, Ordering::SeqCst);
            drop(hold);
            holds += 1;
            if v.requests {
                log.request_image();
            }
        }
        if read_one(&mut reader, &mut rng) {
            reads += 1;
        }
        if sh.done.load(Ordering::SeqCst) {
            // One last read after `settle`: the log no longer changes except by images.
            assert!(read_one(&mut reader, &mut rng) || log.retained().is_none());
            reads += 1;
            break;
        }
        yields(&mut rng, 200);
    }
    sh.drained[2].store(true, Ordering::SeqCst);
    (reads, holds)
}

fn run(v: Variant, r: &Reference) {
    let log = EpochLog::new();
    let sh = Shared {
        tick: AtomicU64::new(0),
        done: AtomicBool::new(false),
        cursor: [AtomicU64::new(u64::MAX), AtomicU64::new(u64::MAX)],
        stall: [AtomicU8::new(ACTIVE), AtomicU8::new(ACTIVE)],
        drained: [AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false)],
        hold_req: AtomicU64::new(0),
        hold_active: AtomicBool::new(false),
    };
    let ((digests, meters, ps, holds_asked), consumers) = std::thread::scope(|s| {
        let p = s.spawn(|| produce(v, log.clone(), &sh));
        let consumers = v.consumers.then(|| {
            let a = s.spawn(|| atomic(v, log.clone(), &sh, r));
            let st = s.spawn(|| stream(v, log.clone(), &sh, r));
            let l = s.spawn(|| lossy(v, log.clone(), &sh, r));
            (a.join().unwrap(), st.join().unwrap(), l.join().unwrap())
        });
        (p.join().unwrap(), consumers)
    });
    // V18: equal digests and work meters.
    assert_eq!(digests, r.digests, "{v:?}: per-tick digests");
    assert_eq!(meters, r.meters, "{v:?}: per-tick work meters");
    assert_eq!((ps.stash_drops, ps.gap_clears), (0, 0), "{v:?}: pacing keeps the stash small");
    let Some((a, st, (reads, holds))) = consumers else { return };
    // V14: the atomic consumer is at S(n) and equals I(n).
    assert_eq!(mirror_state_digest(&a.mirror), r.states[v.ticks as usize]);
    let mut want = Mirror::new(r.world.extent());
    want.apply(&image_of(&r.world, v.ticks)).unwrap();
    assert!(a.mirror.same_state(&want), "{v:?}: the atomic mirror equals I(n)");
    assert!(a.switches > 0);
    // The stream consumer: every tick once, delivered or in exactly one lost range.
    let mut seen = vec![0u32; v.ticks as usize + 1];
    for &t in &st.delivered {
        seen[t as usize] += 1;
    }
    assert!(st.delivered.windows(2).all(|w| w[0] < w[1]), "{v:?}: in order of `to`");
    for &(x, y) in &st.lost {
        assert!(x <= y && y <= v.ticks);
        for t in x..=y {
            seen[t as usize] += 1;
        }
    }
    assert!(seen[1..].iter().all(|&n| n == 1), "{v:?}: each tick once: {seen:?}");
    // Resyncs only with stalls beyond retention, exactly one per stall.
    if v.stalls {
        assert_eq!((a.stalls, st.stalls), (2, 2), "{v:?}");
        assert_eq!((a.resyncs, st.gaps, st.lost.len() as u64), (2, 2, 2), "{v:?}");
        assert_eq!(st.images, 3);
    } else {
        assert_eq!((a.resyncs, st.gaps, st.images), (0, 0, 1), "{v:?}");
        assert!(st.lost.is_empty());
    }
    assert!(reads >= 1);
    if v.holds {
        let points = (v.ticks + HOLD_EVERY - HOLD_OFFSET) / HOLD_EVERY;
        assert_eq!((holds, holds_asked), (points, points), "{v:?}");
        assert!(ps.stash_publishes >= HOLD_TICKS * holds, "{v:?}: each hold stashes {HOLD_TICKS} epochs");
    }
    if v.requests {
        assert!(ps.images_built + ps.image_requests_served_by_slot >= 1, "{v:?}: requests were served");
    }
}

fn variants(seed: u64, sched: u64, ticks: u64) -> [Variant; 5] {
    let base = Variant { seed, sched, ticks, consumers: false, stalls: false, holds: false, requests: false };
    [
        base,
        Variant { consumers: true, ..base },
        Variant { consumers: true, stalls: true, ..base },
        Variant { consumers: true, holds: true, requests: true, ..base },
        Variant { consumers: true, stalls: true, holds: true, requests: true, sched: sched + 1, ..base },
    ]
}

/// V14 and V18 on one seed, 400 ticks, every variant.
#[test]
fn v14_v18_stress_seed_1() {
    let r = reference(1, 400);
    for v in variants(1, 100, 400) {
        run(v, &r);
    }
}

/// V14 and V18 on a second seed and other schedules.
#[test]
fn v14_v18_stress_seed_2() {
    let r = reference(2, 400);
    for v in variants(2, 200, 400) {
        run(v, &r);
    }
}

/// V14 and V18, many schedules: the same checks as the tests above on 8 seeds × 5 variants ×
/// 600 ticks. Not ignored: on the 4-core container (2026-12-16, 1-minute load 3.9–5.3) it took
/// 26 s alone in the test profile and 14 s with the two tests above in release.
#[test]
fn v14_v18_stress_many_schedules() {
    for seed in 3..11u64 {
        let r = reference(seed, 600);
        for v in variants(seed, seed * 1000, 600) {
            run(v, &r);
        }
    }
}
