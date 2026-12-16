//! ADR 0021 §7: the consumer helpers (C1–C6 for atomic consumers, the stream consumer's cursor,
//! the lossy reader) on a logged simulation, single-threaded. Threaded runs are in
//! `tests/stress.rs` (V14, V18), the simulated renderer in `tests/renderer.rs` (V15).

mod common;

use std::sync::Arc;

use common::{Sim, mirror_state_digest, small_world, world_state_digest};
use vx_epoch::consumer::{AtomicPoll, RangeError, StreamPoll, upload_skip_allowed};
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::epoch_reference::Mirror;
use vx_epoch::{
    AtomicConsumer, BinaryCounterFold, Epoch, EpochLog, LossyReader, StreamConsumer, StreamItem, fold,
};

fn logged(seed: u64) -> Sim {
    Sim::logged(small_world(), EpochLog::new(), seed).keeping_epochs()
}

/// C2: the binary-counter fold of n epochs equals the left fold byte for byte (digest and
/// canonical stream), holds at most ⌈log₂(n + 1)⌉ runs, and merges n − popcount(n) times while
/// pushing.
#[test]
fn binary_counter_fold_equals_the_left_fold() {
    let mut sim = Sim::unlogged(small_world(), 41).keeping_epochs();
    for _ in 0..80 {
        sim.step();
    }
    for (a, n) in [(0usize, 1usize), (0, 2), (3, 7), (10, 16), (0, 33), (17, 63), (0, 80)] {
        let es = &sim.epochs[a..a + n];
        let mut f = BinaryCounterFold::new();
        for (i, e) in es.iter().enumerate() {
            f.push(e.clone()).unwrap();
            let pushed = i as u64 + 1;
            assert_eq!(f.epochs(), pushed);
            assert_eq!(f.runs(), pushed.count_ones() as usize, "one run per set bit");
            assert_eq!(f.merges(), pushed - pushed.count_ones() as u64);
        }
        let left = fold(es).unwrap();
        let got = f.take().unwrap().unwrap();
        assert!(f.is_empty());
        assert_eq!((got.from(), got.to()), (left.from(), left.to()));
        assert_eq!(got.digest(), left.digest(), "{a}+{n}");
        assert_eq!(common::Stream::of(&got).bytes(), common::Stream::of(&left).bytes());
    }
    assert_eq!(BinaryCounterFold::new().take().unwrap(), None);
}

/// C1 + C2: an image followed by tick epochs folds into an image of the same state as the
/// world's I(n) (applied by a `Mirror`).
#[test]
fn binary_counter_fold_of_an_image_and_epochs_is_an_image() {
    let mut sim = Sim::unlogged(small_world(), 42).keeping_epochs();
    let i0 = sim.image();
    for _ in 0..21 {
        sim.step();
    }
    let mut f = BinaryCounterFold::new();
    f.push(i0).unwrap();
    for e in &sim.epochs {
        f.push(e.clone()).unwrap();
    }
    let img = f.take().unwrap().unwrap();
    assert_eq!((img.from(), img.to()), (None, 21));
    let (mut a, mut b) = (Mirror::new(sim.world.extent()), Mirror::new(sim.world.extent()));
    a.apply(&img).unwrap();
    b.apply(&sim.image()).unwrap();
    assert!(a.same_state(&b));
    assert_eq!(mirror_state_digest(&a), world_state_digest(&sim.world));
}

/// A merge error (epochs not contiguous) is reported, not hidden.
#[test]
fn binary_counter_fold_reports_a_merge_error() {
    let mut sim = Sim::unlogged(small_world(), 43).keeping_epochs();
    for _ in 0..3 {
        sim.step();
    }
    let mut f = BinaryCounterFold::new();
    f.push(sim.epochs[0].clone()).unwrap();
    assert!(f.push(sim.epochs[2].clone()).is_err(), "E(1) then E(3) do not merge");
}

/// The renderer's cycle: poll, freeze, switch. `shown` applies each switched transition and
/// must present S(shown_to) of the reference run.
struct Shown {
    mirror: Mirror,
}

impl Shown {
    fn show(&mut self, c: &mut AtomicConsumer) {
        if let Some(f) = c.switch() {
            if f.restart {
                assert_eq!(f.transition.from(), None);
                self.mirror = Mirror::new(self.mirror.extent());
            }
            self.mirror.apply(&f.transition).unwrap();
        }
    }
}

/// C1–C4: a consumer that starts before the first tick takes I(0) from the slot, then folds what
/// it pulls; a transition frozen while later epochs arrive does not grow (C3); each switch shows
/// exactly S(shown_to).
#[test]
fn atomic_consumer_c1_to_c4() {
    let mut sim = logged(44).recording_states();
    let log = sim.log().clone();
    let mut c = AtomicConsumer::new(log.clone());
    let mut shown = Shown { mirror: Mirror::new(sim.world.extent()) };
    assert_eq!(c.poll(), AtomicPoll::Pulled(0));
    let f = c.frozen().expect("I(0) frozen as a restart").clone();
    assert!(f.restart && f.transition.to() == 0);
    shown.show(&mut c);
    assert_eq!(c.shown_to(), Some(0));
    assert_eq!(mirror_state_digest(&shown.mirror), sim.states[0]);
    let mut checked = 0;
    for round in 0..40u64 {
        // 1–3 ticks per frame; the frozen transition is shown every third frame (slow uploads).
        for _ in 0..(1 + round % 3) {
            sim.step();
        }
        sim.flush();
        assert!(matches!(c.poll(), AtomicPoll::Pulled(_)));
        let before = c.frozen().map(|f| (f.transition.to(), f.epochs));
        let now = c.freeze().map(|f| (f.transition.to(), f.epochs));
        if before.is_some() {
            assert_eq!(before, now, "nothing is added to a frozen transition (C3)");
        }
        if round % 3 == 2 {
            shown.show(&mut c);
            let t = c.shown_to().unwrap();
            assert_eq!(mirror_state_digest(&shown.mirror), sim.states[t as usize], "S({t})");
            checked += 1;
        }
    }
    assert!(checked >= 13);
    // Drain: everything pulled reaches the shown state.
    c.poll();
    c.freeze();
    shown.show(&mut c);
    c.freeze();
    shown.show(&mut c);
    assert!(c.is_idle());
    assert_eq!(c.shown_to(), Some(sim.tick));
    assert_eq!(mirror_state_digest(&shown.mirror), world_state_digest(&sim.world));
    let s = c.stats();
    assert_eq!((s.resyncs, s.images_taken, s.image_waits), (0, 1, 0));
    assert_eq!(s.pulled_epochs, sim.tick);
}

/// C6: a consumer stalled beyond retention meets `Lagged`, drops its frozen and pending
/// transitions, requests an image (the slot is not continued) and waits; the next tick serves
/// the request; the consumer restarts from I(t) and shows S(t) after the switch, while the
/// old state is shown until then.
#[test]
fn atomic_consumer_c6_restart_after_lagged() {
    let mut sim = logged(45).recording_states();
    let log = sim.log().clone();
    let mut c = AtomicConsumer::new(log.clone());
    let mut shown = Shown { mirror: Mirror::new(sim.world.extent()) };
    c.poll();
    shown.show(&mut c);
    for _ in 0..5 {
        sim.step();
    }
    c.poll();
    c.freeze().expect("E(1..5) frozen");
    for _ in 0..3 {
        sim.step();
    }
    c.poll(); // E(6..8) pending
    assert_eq!(c.pending_epochs(), 3);
    // Stall: 100 ticks without a poll.
    for _ in 0..100 {
        sim.step();
    }
    assert_eq!(c.poll(), AtomicPoll::WaitingForImage);
    assert!(c.is_waiting() && c.frozen().is_none() && c.pending_epochs() == 0);
    assert!(log.image_requested());
    let s = c.stats();
    assert_eq!((s.resyncs, s.dropped_on_resync, s.image_waits), (1, 2, 1));
    assert_eq!(c.shown_to(), Some(0), "the old state is still shown");
    assert_eq!(mirror_state_digest(&shown.mirror), sim.states[0]);
    sim.step(); // T9 of tick 109 serves the request
    assert_eq!(c.poll(), AtomicPoll::Pulled(0));
    let f = c.frozen().unwrap();
    assert!(f.restart && f.transition.to() == 109);
    sim.step();
    c.poll(); // E(110) pending while the image is prepared
    shown.show(&mut c);
    assert_eq!(c.shown_to(), Some(109));
    assert_eq!(mirror_state_digest(&shown.mirror), sim.states[109]);
    c.freeze();
    shown.show(&mut c);
    assert_eq!(mirror_state_digest(&shown.mirror), sim.states[110]);
    assert_eq!(c.stats().images_taken, 2);
}

/// C6 with a continued slot: a consumer that meets `Lagged` while the slot still holds an image
/// the queue continues restarts at once, without a request.
#[test]
fn atomic_consumer_c6_restarts_from_a_continued_slot() {
    let mut sim = logged(46);
    let log = sim.log().clone();
    let mut c = AtomicConsumer::new(log.clone());
    c.poll();
    c.switch();
    // A gap at publication: 100 epochs under a held lock (36 dropped), then a flush.
    {
        let _hold = log.hold_lock();
        for _ in 0..100 {
            sim.step();
        }
    }
    sim.flush();
    // The gap dropped the slot's I(0); another consumer's request makes the next flush build
    // I(100), which the queue continues.
    assert!(log.image().is_none());
    log.request_image();
    sim.flush();
    assert_eq!(log.image().unwrap().to(), 100);
    // Our consumer now polls: Lagged, then the continued slot at once.
    assert_eq!(c.poll(), AtomicPoll::Pulled(0));
    let s = c.stats();
    assert_eq!((s.resyncs, s.image_waits, s.images_taken), (1, 0, 2));
    assert_eq!(c.frozen().unwrap().transition.to(), 100);
}

/// The stream consumer delivers every epoch once, in order; a stall beyond retention gives one
/// restart image whose lost range is exactly the ticks never delivered, including the ones it
/// had pulled but not handed on.
#[test]
fn stream_consumer_delivers_in_order_and_reports_lost_ranges() {
    let mut sim = logged(47);
    let log = sim.log().clone();
    let mut c = StreamConsumer::new(log.clone());
    let mut delivered: Vec<u64> = Vec::new();
    let mut lost: Vec<(u64, u64)> = Vec::new();
    let mut images = Vec::new();
    let mut drain =
        |c: &mut StreamConsumer, n: usize, delivered: &mut Vec<u64>, lost: &mut Vec<(u64, u64)>| {
            for _ in 0..n {
                match c.next_item() {
                    Some(StreamItem::Epoch(e)) => {
                        assert_eq!(e.from(), Some(e.to() - 1));
                        if let Some(&last) = delivered.last() {
                            assert_eq!(e.to(), last + 1, "in order, once");
                        }
                        delivered.push(e.to());
                    }
                    Some(StreamItem::Image { image, lost: l }) => {
                        images.push(image.to());
                        if let Some(r) = l {
                            lost.push(r);
                        }
                        delivered.push(image.to()); // the next epoch is E(image.to + 1)
                    }
                    None => break,
                }
            }
        };
    assert_eq!(c.poll(), StreamPoll::Pulled(0));
    drain(&mut c, usize::MAX, &mut delivered, &mut lost);
    for _ in 0..30 {
        sim.step();
        c.poll();
        drain(&mut c, usize::MAX, &mut delivered, &mut lost);
    }
    // Pull 5 more but hand on only 2, then stall 100 ticks.
    for _ in 0..5 {
        sim.step();
    }
    c.poll();
    drain(&mut c, 2, &mut delivered, &mut lost);
    assert_eq!(c.held_items(), 3);
    for _ in 0..100 {
        sim.step();
    }
    assert_eq!(c.poll(), StreamPoll::WaitingForImage);
    assert_eq!(c.held_items(), 0, "undelivered items are dropped at Lagged");
    sim.step(); // serves the request: I(136)
    c.poll();
    for _ in 0..10 {
        sim.step();
        c.poll();
        drain(&mut c, usize::MAX, &mut delivered, &mut lost);
    }
    assert_eq!(images, vec![0, 136]);
    assert_eq!(lost, vec![(33, 136)], "E(33..35) pulled but not handed on, then E(36..136)");
    let s = c.stats();
    assert_eq!((s.gaps, s.lost_ticks, s.dropped_on_lag, s.images_taken), (1, 104, 3, 2));
    // Every tick 1..=146 is delivered once or lost once.
    let mut seen = vec![0u32; 147];
    for &t in &delivered {
        seen[t as usize] += 1;
    }
    for &(a, b) in &lost {
        for t in a..=b {
            seen[t as usize] += 1;
        }
    }
    // Ticks 0 and 136 are images; 136 is both lost (its epoch) and the image's tick.
    seen[0] -= 1;
    seen[136] -= 1;
    assert!(seen[1..].iter().all(|&n| n == 1), "{seen:?}");
}

/// The lossy reader folds retained ranges and reports the others.
#[test]
fn lossy_reader_ranges() {
    let mut sim = logged(48);
    let log = sim.log().clone();
    let mut r = LossyReader::new(log.clone());
    assert_eq!(r.read_range(0, 1).unwrap_err(), RangeError::NotPublished { newest_to: None });
    for _ in 0..70 {
        sim.step();
    }
    assert_eq!(r.read_range(5, 5).unwrap_err(), RangeError::Empty);
    assert_eq!(r.read_range(0, 10).unwrap_err(), RangeError::NotRetained { oldest_from: 6 });
    assert_eq!(r.read_range(60, 71).unwrap_err(), RangeError::NotPublished { newest_to: Some(70) });
    for (a, b) in [(6u64, 7u64), (6, 70), (30, 41), (69, 70)] {
        let got = r.read_range(a, b).unwrap();
        let want: Epoch = fold(&sim.epochs[a as usize..b as usize]).unwrap();
        assert_eq!((got.from(), got.to()), (Some(a), b));
        assert_eq!(got.digest(), want.digest());
    }
    assert!(Arc::ptr_eq(&r.get(70).unwrap(), &sim.epochs[69]));
    assert!(r.get(3).is_none());
    // It pins nothing: after a read, the log's epochs are held only by the log and the test.
    let e = r.read_range(40, 50).unwrap();
    drop(e);
    assert_eq!(Arc::strong_count(&sim.epochs[45]), 2);
}

/// C6's upload-skip bound: (image tick − shown tick) × A_max < 65,536; unset A_max never skips.
#[test]
fn upload_skip_bound() {
    assert!(upload_skip_allowed(0, 21_845, Some(3))); // 65,535 applies
    assert!(!upload_skip_allowed(0, 21_846, Some(3))); // 65,538
    assert!(upload_skip_allowed(100, 65_635, Some(1))); // 65,535
    assert!(!upload_skip_allowed(100, 65_636, Some(1))); // 65,536: not fewer
    assert!(upload_skip_allowed(7, 7, Some(3)));
    assert!(!upload_skip_allowed(0, 1, None));
    assert!(!upload_skip_allowed(10, 9, Some(3)), "an image older than the shown state");
    assert!(!upload_skip_allowed(0, u64::MAX, Some(2)), "overflow");
}

/// Consumers never change the producer: a run with consumers publishes the same epochs and
/// work meters as an unlogged run (the single-threaded form of V18).
#[test]
fn consumers_change_no_epoch_or_meter() {
    let mut a = Sim::unlogged(small_world(), 49);
    let mut b = logged(49);
    let log = b.log().clone();
    let mut c = AtomicConsumer::new(log.clone());
    let mut s = StreamConsumer::new(log.clone());
    for t in 0..150u64 {
        a.step();
        b.step();
        if t % 7 != 0 {
            c.poll();
            c.freeze();
            c.switch();
        }
        if t % 50 < 40 {
            s.poll();
            while s.next_item().is_some() {}
        }
        if t.is_multiple_of(11) {
            log.request_image();
        }
        b.flush();
    }
    assert_eq!(a.digests, b.digests);
    assert_eq!(a.meters, b.meters);
    assert_eq!(world_state_digest(&a.world), world_state_digest(&b.world));
    assert!(b.producer.stats().images_built > 0, "requests were served");
}
