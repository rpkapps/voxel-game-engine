//! ADR 0021 §6 rule 5 (the image slot and the waiting image), ported from the model's
//! `check_image_rules` (docs/research/prototypes/proto-adr0021/epoch_model.py), cases (a)–(d).
//! An image put that meets a consumer's lock needs the lock taken between a publish and the
//! put; the crate-internal hook `EpochProducer::fail_next_puts` makes the next put behave so
//! (the model's `hold_at_put`). A consumer that holds the lock across a call is
//! `EpochLog::hold_lock`.

use std::sync::Arc;

use vx_core::{IVec3, Rng};
use vx_voxel::{EditOp, Extent, MatFilter, MaterialId, Shape, VoxelWorld};

use crate::epoch_read::EpochRead;
use crate::{Epoch, EpochLog, EpochProducer};

/// A 2 × 2 × 2-chunk world: layered ground below y = 40, empty above.
fn world() -> VoxelWorld {
    let e = Extent::from_chunks(IVec3::ZERO, [2, 2, 2]).unwrap();
    VoxelWorld::build(e, &|p: IVec3| -> MaterialId { if p.y < 40 { 1 + (p.y / 8) as MaterialId } else { 0 } })
        .unwrap()
}

struct Sim {
    world: VoxelWorld,
    producer: EpochProducer,
    tick: u64,
    rng: Rng,
}

impl Sim {
    fn new() -> (Sim, Arc<EpochLog>) {
        let world = world();
        let log = EpochLog::new();
        let producer = EpochProducer::new(&world, 0, log.clone());
        (Sim { world, producer, tick: 0, rng: Rng::new(7, 0, 0) }, log)
    }

    /// One tick: a small fill near the surface, then T9.
    fn step(&mut self) -> Arc<Epoch> {
        let t = self.tick + 1;
        let lo =
            IVec3::new(self.rng.range_i32(0, 120), self.rng.range_i32(30, 50), self.rng.range_i32(0, 120));
        let m = self.rng.range_i32(1, 6) as MaterialId;
        let op =
            EditOp::fill(Shape::voxel_box(lo, lo + IVec3::splat(3)).unwrap(), m, MatFilter::Any).unwrap();
        let r = self.world.apply(t, &[op]);
        self.producer.add_apply(&r.delta, &self.world);
        let e = self.producer.finish_tick(t, &self.world);
        self.tick = t;
        e
    }

    fn flush(&mut self) -> bool {
        self.producer.flush(&self.world)
    }

    /// I(current tick) built by a fresh unlogged producer.
    fn image_now(&self) -> Arc<Epoch> {
        EpochProducer::unlogged(&self.world, self.tick).image(&self.world)
    }

    fn waiting_image(&self) -> Option<&Arc<Epoch>> {
        self.producer.waiting_image()
    }

    fn stash_len(&self) -> usize {
        self.producer.stash_len()
    }
}

/// Cases (a)–(c): a request at a stashed tick builds nothing, nor does a flush under the held
/// lock; the next flush builds I(101), which waits in the stash alone (its put met the lock); a
/// request meanwhile builds nothing; the flush that moves I(101) to the slot serves it with the
/// continued slot.
#[test]
fn image_rules_a_to_c() {
    let (mut sim, log) = Sim::new();
    for _ in 0..100 {
        sim.step();
    }
    assert!(log.image().is_none(), "the queue no longer continues I(0)");
    // (a)
    let hold = log.hold_lock();
    log.request_image();
    sim.step(); // E(101) stashed
    let s = sim.producer.stats();
    assert_eq!((s.images_built, s.image_requests_deferred), (0, 1));
    assert!(log.image_requested());
    assert!(!sim.flush());
    assert_eq!(sim.producer.stats().images_built, 0);
    assert!(log.image_requested());
    // (b)
    drop(hold);
    sim.producer.fail_next_puts(1);
    assert!(sim.flush());
    assert_eq!(sim.producer.stats().images_built, 1);
    assert_eq!(sim.producer.stats().images_waited, 1);
    let waiting = sim.waiting_image().expect("I(101) waits in the stash").clone();
    assert_eq!((waiting.from(), waiting.to()), (None, 101));
    assert_eq!(waiting.digest(), sim.image_now().digest(), "the waiting image is I(101) of the world");
    assert_eq!(sim.stash_len(), 0, "alone in the stash");
    assert!(!log.image_requested());
    assert!(log.image().is_none(), "consumers do not see a waiting image");
    log.request_image();
    let hold = log.hold_lock();
    sim.step(); // E(102) stashed beside the waiting image
    let s = sim.producer.stats();
    assert_eq!((s.images_built, s.image_requests_deferred), (1, 2));
    assert!(log.image_requested());
    // (c)
    drop(hold);
    assert!(sim.flush());
    let img = log.image().expect("I(101) in the slot");
    assert!(Arc::ptr_eq(&img, &waiting));
    assert!(log.inner.lock().unwrap().slot_continued());
    assert!(!log.image_requested());
    let s = sim.producer.stats();
    assert_eq!((s.image_requests_served_by_slot, s.images_built), (1, 1));
    // A consumer that applies I(101) follows E(102) from the queue.
    let mut v = Vec::new();
    log.pull_since(101, &mut v).unwrap();
    assert_eq!(v.iter().map(|e| e.to()).collect::<Vec<_>>(), vec![102]);
}

/// Case (d): a waiting image whose continuation the stash drops is dropped and the flag set
/// again; nothing is built while the stash holds epochs; the flush that empties the stash (a
/// gap: the queue restarts at the stash) builds I(t) and puts it.
#[test]
fn image_rules_d() {
    let (mut sim, log) = Sim::new();
    for _ in 0..100 {
        sim.step();
    }
    assert!(log.image().is_none());
    log.request_image();
    sim.producer.fail_next_puts(1);
    sim.step();
    let waiting_to = sim.waiting_image().expect("the put met the lock").to();
    assert_eq!(waiting_to, 101);
    let hold = log.hold_lock();
    for _ in 0..70 {
        sim.step();
    }
    let s = sim.producer.stats();
    assert_eq!(s.waiting_images_dropped, 1);
    assert!(sim.waiting_image().is_none());
    assert!(log.image_requested(), "the request is pending again");
    assert!(s.stash_drops > 0 && sim.stash_len() >= 8);
    assert_eq!(s.images_built, 1, "nothing built while the stash holds epochs");
    drop(hold);
    assert!(sim.flush());
    let s = sim.producer.stats();
    assert_eq!((s.gap_clears, s.images_built), (1, 2));
    let img = log.image().expect("the flush that emptied the stash built and put an image");
    assert_eq!((img.to(), img.digest()), (sim.tick, sim.image_now().digest()));
    assert!(!log.image_requested());
    assert!(log.inner.lock().unwrap().slot_continued());
}

/// A waiting image whose continuation is kept reaches the slot at the next publish (here
/// `finish_tick`, not `flush`).
#[test]
fn a_waiting_image_reaches_the_slot_at_the_next_publish() {
    let (mut sim, log) = Sim::new();
    for _ in 0..100 {
        sim.step();
    }
    log.request_image();
    sim.producer.fail_next_puts(1);
    sim.step();
    let w = sim.waiting_image().unwrap().clone();
    sim.step();
    assert!(sim.waiting_image().is_none());
    assert!(Arc::ptr_eq(&log.image().unwrap(), &w));
    assert_eq!(log.stats().slot_puts, 2, "I(0) and I(101)");
}

/// `settle` puts a built image with a blocking lock: it never waits in the stash.
#[test]
fn settle_puts_with_a_blocking_lock() {
    let (mut sim, log) = Sim::new();
    for _ in 0..100 {
        sim.step();
    }
    log.request_image();
    let hold = log.hold_lock();
    sim.step(); // stashed, the request deferred
    drop(hold);
    sim.producer.settle(&sim.world);
    assert!(sim.waiting_image().is_none());
    assert_eq!(log.image().unwrap().to(), 101);
    assert_eq!(sim.producer.stats().images_waited, 0);
}
