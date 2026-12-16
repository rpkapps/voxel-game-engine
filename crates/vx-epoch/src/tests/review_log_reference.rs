//! Independent review of stage B (AGENTS.md rule 8): a plain reference of ADR 0021 §6 (rules 2,
//! 3, 5 and 6: publish, stash, flush, settle, retention, gap clears, `Lagged`, the image slot and
//! the waiting image), written from the ADR's text alone, compared step by step with
//! `EpochLog` + `EpochProducer` on random publish / pull / flush / settle / pause schedules over
//! a real world, with random retention limits.
//!
//! The reference keeps ticks and byte counts only. Its byte count is §6 rule 3's, with the record
//! sizes of ADR 0021's Context (20 / 36 / 28 / 24 B), computed through `EpochRead`, not through
//! `Epoch::byte_size`. A consumer taking the lock between a publish and an image's put is the
//! crate's `fail_next_puts` hook; a lock held at T9 or at a `flush` is `EpochLog::hold_lock` on
//! the driving thread (the producer's `try_lock` then fails).

use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use vx_core::{IVec3, Rng};
use vx_voxel::{EditOp, Extent, MatFilter, Shape, VoxelWorld};

use crate::epoch_read::EpochRead;
use crate::log::{EpochLog, Lagged, Retention};
use crate::producer::EpochProducer;
use crate::record::Epoch;

/// §6 rule 3's byte count with ADR 0021 Context's record sizes.
fn adr_bytes(e: &Epoch) -> u64 {
    let v = e.voxel();
    v.retired().len() as u64 * 20
        + v.changed().len() as u64 * 36
        + v.kept().len() as u64 * 28
        + v.entries().len() as u64 * 24
        + v.payloads().len() as u64
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RefE {
    from: u64,
    to: u64,
    bytes: u64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RefCounters {
    stash_publishes: u64,
    stash_drops: u64,
    stash_drops_by_bytes: u64,
    gap_clears: u64,
    flush_publishes: u64,
    flush_lock_misses: u64,
    settle_publishes: u64,
    images_built: u64,
    served_by_slot: u64,
    deferred: u64,
    waited: u64,
    waiting_dropped: u64,
    appended: u64,
    evicted_by_count: u64,
    evicted_by_bytes: u64,
    cleared_by_gap: u64,
    slot_puts: u64,
    slot_drops: u64,
}

/// ADR 0021 §6, from its text.
struct RefLog {
    r: Retention,
    /// The last finished tick.
    tick: u64,
    queue: VecDeque<RefE>,
    /// The slot's image tick.
    slot: Option<u64>,
    stash: VecDeque<RefE>,
    /// The waiting image's tick.
    waiting: Option<u64>,
    flag: bool,
    c: RefCounters,
}

impl RefLog {
    /// §5 item 1: `new` builds I(tick0) into the slot.
    fn new(r: Retention) -> RefLog {
        let c = RefCounters { slot_puts: 1, ..RefCounters::default() };
        RefLog {
            r,
            tick: 0,
            queue: VecDeque::new(),
            slot: Some(0),
            stash: VecDeque::new(),
            waiting: None,
            flag: false,
            c,
        }
    }

    fn queue_bytes(&self) -> u64 {
        self.queue.iter().map(|e| e.bytes).sum()
    }

    fn stash_bytes(&self) -> u64 {
        self.stash.iter().map(|e| e.bytes).sum()
    }

    /// Rule 5: the queue continues the slot's image iff it is empty or its oldest `from` is at
    /// most the image's `to`.
    fn continued(&self) -> bool {
        match self.slot {
            None => false,
            Some(s) => self.queue.front().is_none_or(|f| f.from <= s),
        }
    }

    /// Rule 2 with the lock: the stash reaches the queue (a gap clears it first), eviction
    /// (rule 3), the waiting image to the slot, a slot no longer continued is dropped (rule 5).
    fn drain(&mut self) {
        if let Some(first) = self.stash.front().map(|e| e.from) {
            if let Some(back) = self.queue.back()
                && back.to != first
            {
                self.c.cleared_by_gap += self.queue.len() as u64;
                self.queue.clear();
                self.c.gap_clears += 1;
            }
            while let Some(e) = self.stash.pop_front() {
                self.queue.push_back(e);
                self.c.appended += 1;
            }
            loop {
                if self.queue.len() > self.r.max_epochs {
                    self.queue.pop_front();
                    self.c.evicted_by_count += 1;
                } else if self.queue.len() > self.r.min_window && self.queue_bytes() > self.r.queue_bytes {
                    self.queue.pop_front();
                    self.c.evicted_by_bytes += 1;
                } else {
                    break;
                }
            }
        }
        if let Some(w) = self.waiting.take() {
            if self.queue.front().is_none_or(|f| f.from <= w) {
                self.slot = Some(w);
                self.c.slot_puts += 1;
            } else {
                // Not in the ADR's text (review finding R-1): eviction took the continuation.
                // The literal reading (put it in the slot, then drop it as no longer continued,
                // flag cleared) loses the request, against rule 5's "a request is served by the
                // first finish_tick, flush or settle that gets the lock and empties the stash";
                // so the image is dropped as when the stash drops its continuation.
                self.flag = true;
                self.c.waiting_dropped += 1;
            }
        }
        if self.slot.is_some() && !self.continued() {
            self.slot = None;
            self.c.slot_drops += 1;
        }
    }

    /// Rule 3 for the stash (the lock is held): at most `max_epochs`; beyond its newest W, at
    /// most `stash_bytes`; a waiting image whose continuation is dropped goes too and the flag is
    /// set again (rule 5).
    fn trim(&mut self) {
        loop {
            if self.stash.len() > self.r.max_epochs {
                self.stash.pop_front();
                self.c.stash_drops += 1;
            } else if self.stash.len() > self.r.min_window && self.stash_bytes() > self.r.stash_bytes {
                self.stash.pop_front();
                self.c.stash_drops += 1;
                self.c.stash_drops_by_bytes += 1;
            } else {
                break;
            }
        }
        if let (Some(w), Some(f)) = (self.waiting, self.stash.front())
            && f.from > w
        {
            self.waiting = None;
            self.flag = true;
            self.c.waiting_dropped += 1;
        }
    }

    /// Rule 5 after a publish; returns the tick of an image built.
    fn serve(&mut self, put_ok: bool) -> Option<u64> {
        if !self.flag {
            return None;
        }
        if !self.stash.is_empty() || self.waiting.is_some() {
            self.c.deferred += 1;
            return None;
        }
        if self.continued() {
            self.flag = false;
            self.c.served_by_slot += 1;
            return None;
        }
        self.flag = false;
        self.c.images_built += 1;
        if put_ok {
            self.slot = Some(self.tick);
            self.c.slot_puts += 1;
        } else {
            self.waiting = Some(self.tick);
            self.c.waited += 1;
        }
        Some(self.tick)
    }

    fn finish_tick(&mut self, bytes: u64, lock_free: bool, put_ok: bool) -> Option<u64> {
        self.tick += 1;
        self.stash.push_back(RefE { from: self.tick - 1, to: self.tick, bytes });
        if lock_free {
            self.drain();
        } else {
            self.c.stash_publishes += 1;
            self.trim();
        }
        self.serve(put_ok)
    }

    fn flush(&mut self, lock_free: bool, put_ok: bool) -> (bool, Option<u64>) {
        if !lock_free {
            self.c.flush_lock_misses += 1;
            return (false, None);
        }
        let published = !self.stash.is_empty() || self.waiting.is_some();
        if published {
            self.drain();
            self.c.flush_publishes += 1;
        }
        (published, self.serve(put_ok))
    }

    fn settle(&mut self) -> (bool, Option<u64>) {
        let published = !self.stash.is_empty() || self.waiting.is_some();
        if published {
            self.drain();
            self.c.settle_publishes += 1;
        }
        (published, self.serve(true))
    }

    /// Rule 6.
    fn pull_since(&self, last_to: u64) -> Result<Vec<u64>, u64> {
        let (Some(f), Some(b)) = (self.queue.front(), self.queue.back()) else { return Ok(Vec::new()) };
        if b.to <= last_to {
            return Ok(Vec::new());
        }
        if f.from > last_to {
            return Err(f.from);
        }
        Ok(self.queue.iter().filter(|e| e.to > last_to).map(|e| e.to).collect())
    }

    fn image(&self) -> Option<u64> {
        if self.continued() { self.slot } else { None }
    }
}

/// A random edit: small or large boxes, fills or carves, inside a 2 × 1 × 2-chunk extent.
fn random_op(rng: &mut Rng) -> EditOp {
    let big = rng.chance(0.25);
    let span = if big { rng.range_i32(16, 96) } else { rng.range_i32(1, 9) };
    let lo = IVec3::new(
        rng.range_i32(0, 128 - span),
        rng.range_i32(0, 64 - span.min(63)),
        rng.range_i32(0, 128 - span),
    );
    let hi = lo + IVec3::new(span, span.min(63), span);
    let shape = Shape::voxel_box(lo, hi).unwrap();
    if rng.chance(0.35) {
        EditOp::carve(shape, MatFilter::Any)
    } else {
        EditOp::fill(shape, 1 + rng.below_u32(4) as u16, MatFilter::Any).unwrap()
    }
}

struct Run {
    world: VoxelWorld,
    log: Arc<EpochLog>,
    prod: EpochProducer,
    r: RefLog,
    published: BTreeMap<u64, Arc<Epoch>>,
    /// Canonical bytes of the true I(t), built by an unlogged producer at tick t.
    true_images: BTreeMap<u64, Vec<u8>>,
}

impl Run {
    fn true_image(world: &VoxelWorld, t: u64) -> Vec<u8> {
        EpochProducer::unlogged(world, t).image(world).canonical_bytes()
    }

    fn check(&mut self, what: &str) {
        let ps = self.prod.stats();
        let ls = self.log.stats();
        let r = &self.r;
        let c = &r.c;
        let got = RefCounters {
            stash_publishes: ps.stash_publishes,
            stash_drops: ps.stash_drops,
            stash_drops_by_bytes: ps.stash_drops_by_bytes,
            gap_clears: ps.gap_clears,
            flush_publishes: ps.flush_publishes,
            flush_lock_misses: ps.flush_lock_misses,
            settle_publishes: ps.settle_publishes,
            images_built: ps.images_built,
            served_by_slot: ps.image_requests_served_by_slot,
            deferred: ps.image_requests_deferred,
            waited: ps.images_waited,
            waiting_dropped: ps.waiting_images_dropped,
            appended: ls.epochs_appended,
            evicted_by_count: ls.evicted_by_count,
            evicted_by_bytes: ls.evicted_by_bytes,
            cleared_by_gap: ls.cleared_by_gap,
            slot_puts: ls.slot_puts,
            slot_drops: ls.slot_drops,
        };
        assert_eq!(&got, c, "{what}: counters");
        assert_eq!(self.prod.stash_len(), r.stash.len(), "{what}: stash length");
        assert_eq!(ps.stash_bytes, r.stash_bytes(), "{what}: stash bytes");
        assert_eq!(ls.queue_bytes, r.queue_bytes(), "{what}: queue bytes");
        assert_eq!(ls.queue_epochs, r.queue.len() as u64, "{what}: queue length");
        assert_eq!(self.prod.waiting_image().map(|i| i.to()), r.waiting, "{what}: waiting image");
        if let Some(w) = self.prod.waiting_image() {
            assert_eq!(w.canonical_bytes(), self.true_images[&w.to()], "{what}: waiting image content");
        }
        assert_eq!(self.log.image_requested(), r.flag, "{what}: request flag");
        let retained = match (r.queue.front(), r.queue.back()) {
            (Some(f), Some(b)) => Some((f.from, b.to)),
            _ => None,
        };
        assert_eq!(self.log.retained(), retained, "{what}: retained range");
        assert_eq!(self.log.slot_tick(), r.image(), "{what}: slot");
        for e in &r.queue {
            let got = self.log.get(e.to).expect("retained");
            assert!(
                Arc::ptr_eq(&got, &self.published[&e.to]),
                "{what}: queue holds the published E({})",
                e.to
            );
        }
        // §6 rule 4: the queue's and the stash's bound.
        assert!(
            r.queue.len() <= r.r.max_epochs
                && (r.queue_bytes() <= r.r.queue_bytes || r.queue.len() <= r.r.min_window)
        );
        assert!(
            r.stash.len() <= r.r.max_epochs
                && (r.stash_bytes() <= r.r.stash_bytes || r.stash.len() <= r.r.min_window)
        );
        // The queue is contiguous.
        for w in r.queue.iter().collect::<Vec<_>>().windows(2) {
            assert_eq!(w[0].to, w[1].from);
        }
    }
}

fn random_retention(rng: &mut Rng) -> Retention {
    let max_epochs = 1 + rng.below_u32(10) as usize;
    let min_window = 1 + rng.below_u32(max_epochs as u32) as usize;
    let queue_bytes = rng.below_u64(40_000);
    let stash_bytes = rng.below_u64(queue_bytes + 1);
    Retention { max_epochs, queue_bytes, stash_bytes, min_window }
}

fn run_schedule(seed: u64, steps: usize) -> RefCounters {
    let mut rng = Rng::new(seed, 0, 0x5EB1);
    // Shown only when the test fails.
    println!("schedule seed {seed}");
    let retention = if rng.chance(0.15) { Retention::M1 } else { random_retention(&mut rng) };
    println!("retention {retention:?}");
    let extent = Extent::from_chunks(IVec3::ZERO, [2, 1, 2]).unwrap();
    let world = VoxelWorld::new(extent);
    let log = EpochLog::with_retention(retention);
    let prod = EpochProducer::new(&world, 0, Arc::clone(&log));
    let mut true_images = BTreeMap::new();
    true_images.insert(0, Run::true_image(&world, 0));
    let mut run =
        Run { world, log, prod, r: RefLog::new(retention), published: BTreeMap::new(), true_images };
    let mut cursors: [Option<u64>; 3] = [None; 3];
    // Phases: a "paused" phase runs no tick; a "storm" holds the lock at most T9s and flushes.
    let mut paused = 0u32;
    let mut storm = 0u32;
    run.check("start");
    for step in 0..steps {
        if paused == 0 && rng.chance(0.03) {
            paused = 1 + rng.below_u32(12);
        }
        if storm == 0 && rng.chance(0.03) {
            storm = 1 + rng.below_u32(3 * retention.max_epochs as u32 + 4);
        }
        let held = storm > 0 || rng.chance(0.15);
        storm = storm.saturating_sub(1);
        let put_fail = rng.chance(0.2);
        let what = format!("seed {seed} step {step}");
        match rng.below_u32(10) {
            0..=3 if paused == 0 => {
                // A tick with 0..=3 applies.
                let t = run.prod.tick() + 1;
                for _ in 0..rng.below_u32(4) {
                    let op = random_op(&mut rng);
                    let res = run.world.apply(t, &[op]);
                    run.prod.add_apply(&res.delta, &run.world);
                }
                if put_fail {
                    run.prod.fail_next_puts(1);
                }
                let e = if held {
                    let _h = run.log.hold_lock();
                    run.prod.finish_tick(t, &run.world)
                } else {
                    run.prod.finish_tick(t, &run.world)
                };
                run.prod.fail_next_puts(0);
                let bytes = adr_bytes(&e);
                assert_eq!(
                    e.byte_size(),
                    bytes,
                    "{what}: byte_size against §6 rule 3 with the ADR's record sizes"
                );
                run.published.insert(t, e);
                let built = run.r.finish_tick(bytes, !held, !put_fail);
                if let Some(b) = built {
                    assert_eq!(b, t);
                    // The true I(t), from the world at t (only where the reference builds one).
                    run.true_images.insert(t, Run::true_image(&run.world, t));
                }
                run.check(&format!("{what}: tick {t} (held {held}, put_fail {put_fail})"));
            }
            0..=5 => {
                // A platform-loop iteration's flush (also while paused: then 0..=3 lands here).
                if put_fail {
                    run.prod.fail_next_puts(1);
                }
                let got = if held {
                    let _h = run.log.hold_lock();
                    run.prod.flush(&run.world)
                } else {
                    run.prod.flush(&run.world)
                };
                run.prod.fail_next_puts(0);
                let (want, built) = run.r.flush(!held, !put_fail);
                assert_eq!(got, want, "{what}: flush result");
                if let Some(b) = built {
                    run.true_images.insert(b, Run::true_image(&run.world, b));
                }
                run.check(&format!("{what}: flush (held {held}, put_fail {put_fail})"));
                paused = paused.saturating_sub(1);
            }
            6 => {
                if rng.chance(0.3) {
                    let got = run.prod.settle(&run.world);
                    let (want, built) = run.r.settle();
                    assert_eq!(got, want, "{what}: settle result");
                    if let Some(b) = built {
                        run.true_images.insert(b, Run::true_image(&run.world, b));
                    }
                    run.check(&format!("{what}: settle"));
                } else {
                    run.log.request_image();
                    run.r.flag = true;
                    run.check(&format!("{what}: request"));
                }
            }
            _ => {
                // A consumer step: take an image if it has none, else pull (and advance fully or
                // to a random retained point).
                let i = rng.below_u32(3) as usize;
                match cursors[i] {
                    None => {
                        let got = run.log.image();
                        assert_eq!(got.as_ref().map(|g| g.to()), run.r.image(), "{what}: image()");
                        match got {
                            Some(img) => {
                                assert_eq!(
                                    img.canonical_bytes(),
                                    run.true_images[&img.to()],
                                    "{what}: slot image content"
                                );
                                cursors[i] = Some(img.to());
                            }
                            None => {
                                run.log.request_image();
                                run.r.flag = true;
                            }
                        }
                    }
                    Some(c) => {
                        let mut out = Vec::new();
                        let got = run.log.pull_since(c, &mut out);
                        let want = run.r.pull_since(c);
                        match (&got, &want) {
                            (Ok(()), Ok(ticks)) => {
                                let got_ticks: Vec<u64> = out.iter().map(|e| e.to()).collect();
                                assert_eq!(&got_ticks, ticks, "{what}: pull_since({c})");
                                for e in &out {
                                    assert!(Arc::ptr_eq(e, &run.published[&e.to()]));
                                }
                                if let Some(last) = ticks.last() {
                                    cursors[i] = Some(if rng.chance(0.7) {
                                        *last
                                    } else {
                                        ticks[rng.below_u32(ticks.len() as u32) as usize]
                                    });
                                }
                            }
                            (Err(Lagged { oldest_from }), Err(w)) => {
                                assert_eq!(oldest_from, w, "{what}: Lagged at {c}");
                                assert!(out.is_empty(), "{what}: Lagged appends nothing");
                                cursors[i] = None;
                            }
                            _ => panic!(
                                "{what}: pull_since({c}): got {got:?} ({} epochs), want {want:?}",
                                out.len()
                            ),
                        }
                    }
                }
                run.check(&format!("{what}: consumer {i}"));
            }
        }
    }
    // The end of a run: settle, then flush per round until every request is served.
    run.prod.settle(&run.world);
    if let (_, Some(b)) = run.r.settle() {
        run.true_images.insert(b, Run::true_image(&run.world, b));
    }
    run.check(&format!("seed {seed}: final settle"));
    run.r.c
}

/// Random schedules: every step of the implementation equals the reference (state, results and
/// every counter). The assertions at the end check that the schedules reach every rule.
#[test]
fn review_log_equals_the_adr_reference_on_random_schedules() {
    let mut total = RefCounters::default();
    for seed in 0..60 {
        let c = run_schedule(seed, 350);
        total.stash_publishes += c.stash_publishes;
        total.stash_drops += c.stash_drops;
        total.stash_drops_by_bytes += c.stash_drops_by_bytes;
        total.gap_clears += c.gap_clears;
        total.flush_publishes += c.flush_publishes;
        total.flush_lock_misses += c.flush_lock_misses;
        total.settle_publishes += c.settle_publishes;
        total.images_built += c.images_built;
        total.served_by_slot += c.served_by_slot;
        total.deferred += c.deferred;
        total.waited += c.waited;
        total.waiting_dropped += c.waiting_dropped;
        total.evicted_by_count += c.evicted_by_count;
        total.evicted_by_bytes += c.evicted_by_bytes;
        total.cleared_by_gap += c.cleared_by_gap;
        total.slot_drops += c.slot_drops;
    }
    println!("totals {total:?}");
    // Coverage: every rule was exercised.
    assert!(total.stash_drops > 0 && total.stash_drops_by_bytes > 0, "{total:?}");
    assert!(total.stash_drops > total.stash_drops_by_bytes, "count drops too: {total:?}");
    assert!(total.gap_clears > 0 && total.cleared_by_gap > 0, "{total:?}");
    assert!(total.evicted_by_count > 0 && total.evicted_by_bytes > 0, "{total:?}");
    assert!(total.images_built > 0 && total.served_by_slot > 0 && total.deferred > 0, "{total:?}");
    assert!(total.waited > 0 && total.waiting_dropped > 0, "{total:?}");
    assert!(
        total.flush_publishes > 0 && total.flush_lock_misses > 0 && total.settle_publishes > 0,
        "{total:?}"
    );
    assert!(total.slot_drops > 0, "{total:?}");
}

/// `Lagged` exactly at W and W + 1 behind, when the bytes bind (every epoch above the queue's
/// budget): the queue keeps exactly its newest W epochs; a consumer W ticks behind the newest
/// pulls all W, one W + 1 behind gets `Lagged` with the exact `oldest_from`.
#[test]
fn review_lagged_exactly_at_w_and_w_plus_1() {
    for w in [1usize, 2, 8] {
        let extent = Extent::from_chunks(IVec3::ZERO, [2, 1, 2]).unwrap();
        let mut world = VoxelWorld::new(extent);
        let log = EpochLog::with_retention(Retention {
            max_epochs: 64,
            queue_bytes: 1,
            stash_bytes: 0,
            min_window: w,
        });
        let mut prod = EpochProducer::new(&world, 0, Arc::clone(&log));
        for t in 1..=30u64 {
            // Every tick changes something, so every epoch is above 1 byte.
            let x = (t as i32 * 3) % 120;
            let op = EditOp::fill(
                Shape::voxel_box(IVec3::new(x, 1, 1), IVec3::new(x + 2, 3, 3)).unwrap(),
                1 + (t % 3) as u16,
                MatFilter::Any,
            )
            .unwrap();
            let r = world.apply(t, &[op]);
            prod.add_apply(&r.delta, &world);
            let e = prod.finish_tick(t, &world);
            assert!(e.byte_size() > 1);
            let n = (t as usize).min(w) as u64;
            assert_eq!(log.retained(), Some((t - n, t)), "W = {w}, tick {t}");
            let mut out = Vec::new();
            if t >= w as u64 {
                assert_eq!(log.pull_since(t - w as u64, &mut out), Ok(()));
                assert_eq!(out.len(), w);
                out.clear();
            }
            if t > w as u64 {
                assert_eq!(
                    log.pull_since(t - w as u64 - 1, &mut out),
                    Err(Lagged { oldest_from: t - w as u64 })
                );
                assert!(out.is_empty());
            }
        }
    }
}

/// One tick of a small edit (every epoch is non-empty).
fn small_tick(world: &mut VoxelWorld, prod: &mut EpochProducer, t: u64) -> Arc<Epoch> {
    let x = (t as i32 * 5) % 120;
    let op = EditOp::fill(
        Shape::voxel_box(IVec3::new(x, 2, 2), IVec3::new(x + 3, 5, 5)).unwrap(),
        1 + (t % 4) as u16,
        MatFilter::Any,
    )
    .unwrap();
    let r = world.apply(t, &[op]);
    prod.add_apply(&r.delta, world);
    prod.finish_tick(t, world)
}

/// Review finding R-1: with ADR 0021's own retention (64 epochs), an image that waits in the
/// stash (a consumer took the lock at its put) while the lock is then held for exactly 64 ticks
/// meets a stash of 64 epochs that trimming keeps (its first epoch continues the image). The next
/// T9 appends 65 epochs (the stash plus the new one), the count evicts the image's continuation,
/// and the image arrives without it. Before the fix, a debug build panicked ("a waiting image
/// arrived without its continuation") and a release build put the image in the slot, dropped it
/// at once and left the request flag cleared: the request was lost (a consumer that requested
/// once waits forever, against §6 rule 5's "a request is served by the first `finish_tick`,
/// `flush` or `settle` that gets the lock and empties the stash"). Now the image is dropped with
/// its continuation, as when the stash drops it, the flag is set again, and the same
/// `finish_tick`, which found the stash empty, builds the next image.
#[test]
fn review_r1_waiting_image_whose_continuation_the_queue_evicts_by_count() {
    let extent = Extent::from_chunks(IVec3::ZERO, [2, 1, 2]).unwrap();
    let mut world = VoxelWorld::new(extent);
    let log = EpochLog::new();
    assert_eq!(log.retention(), Retention::M1);
    let mut prod = EpochProducer::new(&world, 0, Arc::clone(&log));
    for t in 1..=70 {
        small_tick(&mut world, &mut prod, t);
    }
    assert_eq!(log.retained(), Some((6, 70)));
    assert_eq!(log.slot_tick(), None, "I(0) is no longer continued");
    // A request; at T9 of tick 71 a consumer takes the lock between the publish and the put.
    log.request_image();
    prod.fail_next_puts(1);
    small_tick(&mut world, &mut prod, 71);
    prod.fail_next_puts(0);
    assert_eq!(prod.waiting_image().map(|i| i.to()), Some(71));
    assert!(!log.image_requested());
    // The lock is held for exactly 64 ticks: the stash keeps E(72..=135), which continues I(71).
    {
        let _h = log.hold_lock();
        for t in 72..=135 {
            small_tick(&mut world, &mut prod, t);
        }
    }
    assert_eq!(prod.stash_len(), 64);
    assert_eq!(prod.stats().stash_drops, 0);
    assert_eq!(prod.waiting_image().map(|i| i.to()), Some(71), "the stash still continues I(71)");
    // T9 of tick 136 gets the lock: 65 epochs reach the queue and E(72) is evicted by count.
    small_tick(&mut world, &mut prod, 136);
    assert_eq!(log.retained(), Some((72, 136)));
    let s = prod.stats();
    assert_eq!(s.waiting_images_dropped, 1, "I(71) is dropped with its continuation");
    assert_eq!(s.images_built, 2, "I(71), then I(136)");
    assert!(!log.image_requested(), "the request was served");
    let img = log.image().expect("the request is served by the same finish_tick");
    assert_eq!(img.to(), 136);
    assert_eq!(img.canonical_bytes(), Run::true_image(&world, 136));
}

/// R-1 by bytes: the stash keeps its newest W epochs whatever their bytes, and the new epoch is
/// added at the drain, so the queue's byte rule can evict the image's continuation too (W = 2:
/// a stash of 2 epochs plus the new one, every epoch above the queue's budget).
#[test]
fn review_r1_waiting_image_whose_continuation_the_queue_evicts_by_bytes() {
    let extent = Extent::from_chunks(IVec3::ZERO, [2, 1, 2]).unwrap();
    let mut world = VoxelWorld::new(extent);
    let log =
        EpochLog::with_retention(Retention { max_epochs: 64, queue_bytes: 1, stash_bytes: 1, min_window: 2 });
    let mut prod = EpochProducer::new(&world, 0, Arc::clone(&log));
    for t in 1..=5 {
        small_tick(&mut world, &mut prod, t);
    }
    assert_eq!(log.retained(), Some((3, 5)));
    log.request_image();
    prod.fail_next_puts(1);
    small_tick(&mut world, &mut prod, 6);
    prod.fail_next_puts(0);
    assert_eq!(prod.waiting_image().map(|i| i.to()), Some(6));
    {
        let _h = log.hold_lock();
        small_tick(&mut world, &mut prod, 7);
        small_tick(&mut world, &mut prod, 8);
    }
    assert_eq!(prod.stash_len(), 2);
    assert_eq!(prod.waiting_image().map(|i| i.to()), Some(6));
    small_tick(&mut world, &mut prod, 9);
    assert_eq!(log.retained(), Some((7, 9)), "the queue keeps its newest W = 2");
    assert_eq!(prod.stats().waiting_images_dropped, 1);
    let img = log.image().expect("served by the same finish_tick");
    assert_eq!(img.to(), 9);
    assert_eq!(img.canonical_bytes(), Run::true_image(&world, 9));
}
