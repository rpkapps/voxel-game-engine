//! Independent review of stage B (AGENTS.md rule 8): the log under real, unpaced contention.
//!
//! `tests/stress.rs` (V14) paces its producer so that consumers never lag past W and the stash
//! never overflows (README deviation 25). This test removes the pacing: the producer runs its
//! ticks as fast as it can, skips some flushes, and pauses at random; a holder thread takes the
//! log's lock for random spans (also across several T9s, so the stash overflows and gap clears
//! happen under contention) and requests images; an atomic consumer, a stream consumer and a
//! lossy reader run with random delays and stalls. The retention is small (scaled, as the
//! model's runs), so eviction by count and by bytes, `Lagged`, stash drops, gap clears, waiting
//! images and image builds all happen while other threads pull. Resync counts are not exact
//! here; every assertion is about correctness:
//!
//! - V18: the logged producer's per-tick digests and work meters equal an unlogged run's;
//! - every switch of the atomic consumer shows S(t); after the producer stops (`settle`, then
//!   `flush` per round, Q13) it shows S(n) and equals I(n);
//! - the stream consumer receives every tick epoch at most once, in order, each equal to the
//!   reference's, and every tick is covered by its start image, delivered or in exactly one
//!   lost range;
//! - every lossy read equals the reference fold;
//! - the log's accounting closes: every E(N) reached the queue or was dropped from the stash,
//!   and every appended epoch was evicted, cleared by a gap or is still retained.
//!
//! Delays are seeded `yield_now` counts; no sleeps, no timing assertion. Each wait has a 600-s
//! failure bound (a hang is a failure, never a measurement).

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use common::{Sim, image_of, mirror_state_digest, small_world};
use vx_core::Rng;
use vx_epoch::consumer::{AtomicPoll, RangeError, StreamPoll};
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::epoch_reference::Mirror;
use vx_epoch::{AtomicConsumer, EpochLog, LossyReader, Retention, StreamConsumer, StreamItem, fold};

const BOUND: Duration = Duration::from_secs(600);

fn check_bound(start: Instant, what: &str) {
    assert!(start.elapsed() < BOUND, "{what}: no progress within the failure bound");
}

fn yields(rng: &mut Rng, max: u32) {
    for _ in 0..rng.below_u32(max + 1) {
        std::thread::yield_now();
    }
}

struct Shared {
    done: AtomicBool,
    drained: [AtomicBool; 3],
    holder_done: AtomicBool,
}

#[derive(Default, Debug)]
struct Totals {
    resyncs: u64,
    gaps: u64,
    stash_drops: u64,
    gap_clears: u64,
    images_built: u64,
    images_waited: u64,
    evicted_by_bytes: u64,
    lagged: u64,
}

fn run(seed: u64, ticks: u64, retention: Retention, totals: &mut Totals) {
    // Ground truth: an unlogged run of the same seed.
    let mut reference = Sim::unlogged(small_world(), seed).recording_states().keeping_epochs();
    for _ in 0..ticks {
        reference.step();
    }
    let log = EpochLog::with_retention(retention);
    let sh = Shared {
        done: AtomicBool::new(false),
        drained: [AtomicBool::new(false), AtomicBool::new(false), AtomicBool::new(false)],
        holder_done: AtomicBool::new(false),
    };
    let r = &reference;
    let ((digests, meters, ps), atomic_res, stream_res, reads) = std::thread::scope(|s| {
        let producer = s.spawn(|| {
            let mut rng = Rng::new(seed, 0, 10);
            let mut sim = Sim::logged(small_world(), log.clone(), seed);
            let start = Instant::now();
            while sim.tick < ticks {
                sim.step();
                // Skip some flushes (several ticks per platform-loop iteration), pause at random
                // (flushes without ticks).
                if rng.chance(0.7) {
                    sim.flush();
                }
                if rng.chance(0.05) {
                    for _ in 0..rng.below_u32(10) {
                        sim.flush();
                        yields(&mut rng, 30);
                    }
                }
                yields(&mut rng, 6);
                check_bound(start, "producer");
            }
            sim.settle();
            sh.done.store(true, Ordering::SeqCst);
            while !sh.drained.iter().all(|d| d.load(Ordering::SeqCst)) {
                sim.flush();
                std::thread::yield_now();
                check_bound(start, "producer waiting for the consumers to drain");
            }
            // A request the holder made after the last flush is served by one more `settle`
            // (or `flush`) while no tick runs (Q13).
            while !sh.holder_done.load(Ordering::SeqCst) {
                std::thread::yield_now();
                check_bound(start, "producer waiting for the holder");
            }
            sim.settle();
            assert!(!log.image_requested(), "seed {seed}: a request is left unserved after settle");
            (sim.digests, sim.meters, sim.producer.stats())
        });
        // The holder: takes the lock for random spans (sometimes across several T9s) and
        // requests images.
        let holder = s.spawn(|| {
            let mut rng = Rng::new(seed, 0, 11);
            while !sh.done.load(Ordering::SeqCst) {
                if rng.chance(0.3) {
                    let _h = log.hold_lock();
                    let span = if rng.chance(0.1) { 3000 } else { 40 };
                    yields(&mut rng, span);
                }
                if rng.chance(0.1) {
                    log.request_image();
                }
                yields(&mut rng, 60);
            }
            sh.holder_done.store(true, Ordering::SeqCst);
        });
        let atomic = s.spawn(|| {
            let mut rng = Rng::new(seed, 0, 12);
            let mut c = AtomicConsumer::new(log.clone());
            let mut mirror = Mirror::new(r.world.extent());
            let mut upload = 0u32;
            let start = Instant::now();
            loop {
                check_bound(start, "atomic consumer");
                if rng.chance(0.01) {
                    yields(&mut rng, 4000); // a stall, often beyond the small retention
                }
                if c.poll() != AtomicPoll::WaitingForImage {
                    if c.frozen().is_none() {
                        c.freeze();
                        upload = rng.below_u32(4);
                    }
                    if c.frozen().is_some() {
                        if upload == 0 {
                            let f = c.switch().unwrap();
                            if f.restart {
                                mirror = Mirror::new(mirror.extent());
                            }
                            mirror.apply(&f.transition).unwrap();
                            let t = f.transition.to();
                            assert_eq!(mirror_state_digest(&mirror), r.states[t as usize], "atomic: S({t})");
                        } else {
                            upload -= 1;
                        }
                    }
                }
                if sh.done.load(Ordering::SeqCst) && c.is_idle() && c.shown_to() == Some(ticks) {
                    break;
                }
                yields(&mut rng, 20);
            }
            sh.drained[0].store(true, Ordering::SeqCst);
            (c.stats().resyncs, mirror)
        });
        let stream = s.spawn(|| {
            let mut rng = Rng::new(seed, 0, 13);
            let mut c = StreamConsumer::new(log.clone());
            let mut mirror = Mirror::new(r.world.extent());
            let (mut delivered, mut lost) = (Vec::new(), Vec::new());
            // `to` of the start image taken (C1): ticks 1..=it are neither delivered nor lost.
            // A start image dropped by a `Lagged` before it was handed on is never delivered:
            // the first delivered image then names the lost range from its successor on.
            let mut start_to = None;
            let start = Instant::now();
            loop {
                check_bound(start, "stream consumer");
                if rng.chance(0.01) {
                    yields(&mut rng, 4000);
                }
                let p = c.poll();
                let all = sh.done.load(Ordering::SeqCst);
                let n = if p == StreamPoll::WaitingForImage { 0 } else { rng.below_u32(6) };
                let mut k = 0;
                while all || k < n {
                    let Some(item) = c.next_item() else { break };
                    k += 1;
                    match item {
                        StreamItem::Epoch(e) => {
                            assert!(start_to.is_some(), "stream: an epoch before the start image");
                            let t = e.to();
                            assert_eq!(e.digest(), r.digests[t as usize - 1], "stream: E({t})");
                            mirror.apply(&e).unwrap();
                            delivered.push(t);
                        }
                        StreamItem::Image { image, lost: l } => {
                            // Only the start image comes without a lost range (C1); every
                            // later image follows a `Lagged` and names its range.
                            match (start_to, l) {
                                (None, None) => start_to = Some(image.to()),
                                (None, Some((a, _))) => start_to = Some(a - 1),
                                (Some(_), None) => panic!("stream: a second start image"),
                                (Some(_), Some(_)) => {}
                            }
                            mirror = Mirror::new(mirror.extent());
                            mirror.apply(&image).unwrap();
                            lost.extend(l);
                        }
                    }
                    let t = mirror.to().unwrap();
                    assert_eq!(mirror_state_digest(&mirror), r.states[t as usize], "stream: S({t})");
                }
                if all && !c.is_waiting() && c.cursor() == Some(ticks) && c.held_items() == 0 {
                    break;
                }
                yields(&mut rng, 20);
            }
            sh.drained[1].store(true, Ordering::SeqCst);
            (start_to.expect("a start image"), delivered, lost, c.stats().gaps, c.stats().lost_ticks)
        });
        let lossy = s.spawn(|| {
            let mut rng = Rng::new(seed, 0, 14);
            let mut reader = LossyReader::new(log.clone());
            let mut reads = 0u64;
            let start = Instant::now();
            while !sh.done.load(Ordering::SeqCst) {
                check_bound(start, "lossy reader");
                if let Some((oldest_from, newest_to)) = log.retained() {
                    let a = oldest_from + rng.below_u64(newest_to - oldest_from);
                    let b = a + 1 + rng.below_u64(newest_to - a);
                    match reader.read_range(a, b) {
                        Ok(e) => {
                            assert_eq!((e.from(), e.to()), (Some(a), b));
                            let want = fold(&r.epochs[a as usize..b as usize]).unwrap();
                            assert_eq!(e.digest(), want.digest(), "lossy: F({}..{b})", a + 1);
                            reads += 1;
                        }
                        Err(RangeError::NotRetained { oldest_from: o }) => assert!(o > a),
                        Err(e) => panic!("lossy: {e}"),
                    }
                }
                yields(&mut rng, 100);
            }
            sh.drained[2].store(true, Ordering::SeqCst);
            reads
        });
        let res = producer.join().unwrap();
        holder.join().unwrap();
        (res, atomic.join().unwrap(), stream.join().unwrap(), lossy.join().unwrap())
    });
    let what = format!("seed {seed}, {retention:?}");
    // V18.
    assert_eq!(digests, r.digests, "{what}: digests");
    assert_eq!(meters, r.meters, "{what}: work meters");
    // The atomic consumer ends at S(n) = I(n).
    let (resyncs, mirror) = atomic_res;
    assert_eq!(mirror_state_digest(&mirror), r.states[ticks as usize], "{what}");
    let mut want = Mirror::new(r.world.extent());
    want.apply(&image_of(&r.world, ticks)).unwrap();
    assert!(mirror.same_state(&want), "{what}: the atomic mirror equals I(n)");
    // The stream consumer: each tick once, covered by the start image, delivered or lost. (The
    // start image's `to` depends on when the thread first polls: under load it can be I(n).)
    let (start_to, delivered, lost, gaps, lost_ticks) = stream_res;
    assert!(delivered.windows(2).all(|w| w[0] < w[1]), "{what}: in order");
    let mut seen = vec![0u32; ticks as usize + 1];
    for t in 1..=start_to {
        seen[t as usize] += 1;
    }
    for &t in &delivered {
        seen[t as usize] += 1;
    }
    for &(x, y) in &lost {
        assert!(1 <= x && x <= y && y <= ticks, "{what}: lost range ({x}, {y})");
        for t in x..=y {
            seen[t as usize] += 1;
        }
    }
    assert!(seen[1..].iter().all(|&n| n == 1), "{what}: each tick once: {seen:?}");
    // A gap met again while its restart image is still held extends the same range (R-2).
    assert!(gaps >= lost.len() as u64, "{what}: at most one lost range per gap");
    assert_eq!(lost_ticks, lost.iter().map(|&(x, y)| y - x + 1).sum::<u64>(), "{what}: lost ticks (R-2)");
    // The log's accounting closes.
    let ls = log.stats();
    assert_eq!(ls.epochs_appended + ps.stash_drops, ticks, "{what}: every E(N) appended or dropped");
    assert_eq!(
        ls.evicted_by_count + ls.evicted_by_bytes + ls.cleared_by_gap + ls.queue_epochs,
        ls.epochs_appended,
        "{what}: every appended epoch evicted, cleared or retained"
    );
    assert_eq!((ps.stash_epochs, ps.stash_bytes), (0, 0), "{what}: settle published the stash");
    let _ = reads;
    totals.resyncs += resyncs;
    totals.gaps += gaps;
    totals.stash_drops += ps.stash_drops;
    totals.gap_clears += ps.gap_clears;
    totals.images_built += ps.images_built;
    totals.images_waited += ps.images_waited;
    totals.evicted_by_bytes += ls.evicted_by_bytes;
    totals.lagged += ls.lagged;
}

/// Unpaced contention on a scaled retention (6 epochs, 12 KiB + 4 KiB, W = 2) and on ADR 0021's
/// own (64 epochs, 24 + 8 MiB, W = 8), several seeds. The coverage assertions at the end check
/// that the runs reached stash drops, gap clears, `Lagged` and image builds under contention.
#[test]
fn review_unpaced_contention() {
    let mut totals = Totals::default();
    let scaled = Retention { max_epochs: 6, queue_bytes: 12 << 10, stash_bytes: 4 << 10, min_window: 2 };
    for seed in 1..=4 {
        run(seed, 300, scaled, &mut totals);
    }
    run(5, 300, Retention::M1, &mut totals);
    println!("{totals:?}");
    assert!(totals.lagged > 0 && totals.resyncs + totals.gaps > 0, "{totals:?}");
    assert!(totals.stash_drops > 0 && totals.gap_clears > 0, "{totals:?}");
    assert!(totals.images_built > 0 && totals.evicted_by_bytes > 0, "{totals:?}");
}
