//! Independent review of stage B (AGENTS.md rule 8): directed attacks on the §7 consumer
//! helpers, single-threaded and deterministic.

mod common;

use common::{Sim, small_world};
use vx_epoch::consumer::{AtomicPoll, StreamPoll};
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::{AtomicConsumer, EpochLog, StreamConsumer, StreamItem};

/// Review finding R-2: a stream consumer that meets `Lagged` again while its restart image is
/// still held (taken, not yet handed on) passes the image's lost range on to the next image
/// (correct), but counted the first range's ticks in `lost_ticks` when it took the first image,
/// and counted them again with the second: `lost_ticks` exceeded the ticks actually lost.
/// `lost_ticks` must equal the total length of the lost ranges its images carry.
#[test]
fn review_r2_stream_lost_ticks_counted_once_when_a_held_restart_image_is_dropped() {
    let mut sim = Sim::logged(small_world(), EpochLog::new(), 47);
    let log = sim.log().clone();
    let mut c = StreamConsumer::new(log.clone());
    let mut items = Vec::new();
    let drain = |c: &mut StreamConsumer, items: &mut Vec<StreamItem>| {
        while let Some(i) = c.next_item() {
            items.push(i);
        }
    };
    assert_eq!(c.poll(), StreamPoll::Pulled(0));
    for _ in 0..10 {
        sim.step();
        c.poll();
        drain(&mut c, &mut items);
    }
    assert_eq!(c.cursor(), Some(10));
    // Stall beyond retention: Lagged; the next T9 serves the request with I(111).
    for _ in 0..100 {
        sim.step();
    }
    assert_eq!(c.poll(), StreamPoll::WaitingForImage);
    sim.step();
    assert_eq!(c.poll(), StreamPoll::Pulled(0), "takes I(111)");
    assert_eq!(c.cursor(), Some(111));
    assert_eq!(c.held_items(), 1, "I(111) held, not handed on");
    // Stall again before handing it on: Lagged again; I(212).
    for _ in 0..100 {
        sim.step();
    }
    assert_eq!(c.poll(), StreamPoll::WaitingForImage);
    sim.step();
    c.poll();
    drain(&mut c, &mut items);
    let lost: Vec<(u64, u64)> = items
        .iter()
        .filter_map(|i| match i {
            StreamItem::Image { lost, .. } => *lost,
            StreamItem::Epoch(_) => None,
        })
        .collect();
    assert_eq!(lost, vec![(11, 212)], "one lost range: E(11..) never handed on, through I(212)");
    let s = c.stats();
    assert_eq!(s.gaps, 2, "Lagged met twice");
    assert_eq!(s.lost_ticks, 212 - 11 + 1, "lost ticks counted once: {s:?}");
    assert_eq!(s.images_taken, 3);
}

/// C6 for the atomic consumer under the same race: a restart image frozen but not yet switched
/// to is dropped at a second `Lagged`; the consumer restarts again and ends at the producer's
/// state, and the shown state stays the old one until a switch (I1).
#[test]
fn review_atomic_restart_image_dropped_by_a_second_lagged() {
    let mut sim = Sim::logged(small_world(), EpochLog::new(), 48);
    let log = sim.log().clone();
    let mut c = AtomicConsumer::new(log.clone());
    assert_eq!(c.poll(), AtomicPoll::Pulled(0));
    c.switch().expect("I(0)");
    for _ in 0..5 {
        sim.step();
        c.poll();
        c.freeze();
        c.switch();
    }
    assert_eq!(c.shown_to(), Some(5));
    for _ in 0..100 {
        sim.step();
    }
    assert_eq!(c.poll(), AtomicPoll::WaitingForImage);
    sim.step();
    c.poll();
    let f = c.frozen().expect("the restart image is frozen");
    assert!(f.restart && f.transition.to() == 106);
    for _ in 0..100 {
        sim.step();
    }
    assert_eq!(c.poll(), AtomicPoll::WaitingForImage, "Lagged again: the frozen image is dropped");
    assert!(c.frozen().is_none());
    assert_eq!(c.shown_to(), Some(5), "the old state is still shown");
    sim.step();
    c.poll();
    let f = c.switch().expect("I(207)");
    assert!(f.restart && f.transition.to() == 207);
    assert_eq!(c.stats().resyncs, 2);
    assert_eq!(c.shown_to(), Some(207));
}

/// A start image (C1) dropped by `Lagged` before it was handed on (the case
/// `tests/review_concurrency.rs` met under load): nothing reaches the receiver before the next
/// image, which names the lost range from the start image's successor on, as §7.5 counts
/// ticks taken but not handed on. The receiver's first item is then a restart image.
#[test]
fn review_stream_start_image_dropped_before_it_was_handed_on() {
    let mut sim = Sim::logged(small_world(), EpochLog::new(), 49);
    let log = sim.log().clone();
    let mut c = StreamConsumer::new(log.clone());
    assert_eq!(c.poll(), StreamPoll::Pulled(0), "takes I(0)");
    assert_eq!(c.held_items(), 1, "I(0) held, not handed on");
    for _ in 0..100 {
        sim.step();
    }
    assert_eq!(c.poll(), StreamPoll::WaitingForImage, "Lagged: I(0) and its epochs dropped");
    assert_eq!(c.held_items(), 0);
    sim.step();
    c.poll();
    let mut items = Vec::new();
    while let Some(i) = c.next_item() {
        items.push(i);
    }
    match items.first() {
        Some(StreamItem::Image { image, lost }) => {
            assert_eq!(image.to(), 101);
            assert_eq!(*lost, Some((1, 101)));
        }
        _ => panic!("the first item is the restart image"),
    }
    let s = c.stats();
    assert_eq!((s.gaps, s.lost_ticks, s.images_taken), (1, 101, 2), "{s:?}");
}
