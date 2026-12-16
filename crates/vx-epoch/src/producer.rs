//! ADR 0021 §5 and §6 rule 2: production at T9 and publication.
//!
//! The simulation owns the [`EpochProducer`] (tests and benchmarks in M1). It never sees a
//! camera, a time, a thread id or a consumer cursor. Per apply, [`EpochProducer::add_apply`]
//! turns the `PresentationDelta` into per-key fragments (§8.4) and composes them into the tick's
//! accumulator with §8.2's rule, reading no content. At T9, [`EpochProducer::finish_tick`] reads
//! ids, generations, content and entries once through the view, adds `REPRESENTATION`, encodes
//! E(tick), validates it in debug builds, publishes it to the log and serves an image request.
//!
//! **Publication** (§6 rule 2; only for a producer created with [`EpochProducer::new`]):
//!
//! - `finish_tick` publishes with `try_lock`: if the lock is free it appends its stash and the new
//!   epoch to the queue, evicts (rule 3), releases the lock and only then drops the evicted
//!   epochs; if a consumer holds the lock, the epoch goes to the producer's private **stash**
//!   (at most 64 epochs and 8 MiB, never fewer than its newest W for bytes; a drop leaves a gap
//!   that the next successful publish finds: it clears the queue, and consumers see `Lagged`).
//! - [`EpochProducer::flush`] (`try_lock`, never waits) and [`EpochProducer::settle`] (blocking
//!   `lock`) publish the stash between ticks; the driver calls `flush` once per platform-loop
//!   iteration, also when no tick ran, and `settle` after the last tick and, in offline runs,
//!   after every tick.
//! - After it publishes, each of the three serves a pending image request (§6 rule 5): only if
//!   the stash is empty and no image waits; by the slot if the queue still continues it; else it
//!   builds I(t) for the last finished tick t and puts it in the slot (`try_lock`; `settle`:
//!   `lock`), or, if a consumer took the lock meanwhile, keeps it as the **waiting image**, which
//!   the next publish moves to the slot.
//!
//! Nothing here reads or changes simulation state: the stash, the image flag, `flush` and
//! `settle` change the producer's work and the log, never any E(N) or the work meter (§10.1);
//! they are counted in [`ProducerStats`].

use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use vx_voxel::epoch_view::{N2_IN_MORTON_ORDER, PresentationView};
use vx_voxel::{ChunkKey, Extent, LogicalEntry, NodeBrick, PresentationDelta, PresentationDeltaParts};

use crate::log::{EpochLog, LogInner, Retention, lock, try_lock};
use crate::merge::{Frag, FragContent, compose_lists, encode};
use crate::record::{BrickContent, Changed, EXPOSURE, Epoch, REPRESENTATION, VoxelPart};

/// The deterministic work meter of one tick, for E(tick) only (§5 item 4). `vx-sim` records it
/// from M4 (ADR 0010 §3). It never counts images or anything that depends on consumers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct TickMeter {
    /// Records of E(tick): `retired` + `changed` + `kept` + `entries`.
    pub records: u64,
    /// Payload bytes of E(tick).
    pub payload_bytes: u64,
    /// Applies of the tick.
    pub applies: u64,
}

/// Presentation counters of the producer (§5 item 4, §6): plain `u64` fields that depend on
/// consumer timing. They are never part of a work meter, a hash lane, a replay or an overload
/// input (ADR 0002 §2, ADR 0004 §3, PH-4); their owner records them under `epoch.*`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct ProducerStats {
    /// Images built: to serve requests (§6 rule 5) and by [`EpochProducer::image`]. I(tick0),
    /// which [`EpochProducer::new`] builds into the slot, is not counted.
    pub images_built: u64,
    /// Bytes of the largest image built (I(tick0) included).
    pub image_peak_bytes: u64,
    /// Requests served by the slot's image, which the queue still continued (nothing built).
    pub image_requests_served_by_slot: u64,
    /// Serving attempts that found the stash holding epochs or an image waiting: nothing built,
    /// the flag stays set.
    pub image_requests_deferred: u64,
    /// Built images that found the lock held at their put and waited in the stash.
    pub images_waited: u64,
    /// Waiting images dropped because the stash dropped the epoch that continued them (the flag
    /// is set again).
    pub waiting_images_dropped: u64,
    /// Tick epochs that found the lock held at T9 and went to the stash.
    pub stash_publishes: u64,
    /// Epochs dropped from the stash (count or bytes).
    pub stash_drops: u64,
    /// Of `stash_drops`, those dropped for bytes (the stash held more than its budget and more
    /// than W epochs).
    pub stash_drops_by_bytes: u64,
    /// `flush` calls that published stashed epochs or a waiting image.
    pub flush_publishes: u64,
    /// `flush` calls that found the lock held (they did nothing).
    pub flush_lock_misses: u64,
    /// `settle` calls that published stashed epochs or a waiting image.
    pub settle_publishes: u64,
    /// Publishes that found a gap after a stash drop and cleared the queue.
    pub gap_clears: u64,
    /// Epochs in the stash now.
    pub stash_epochs: u64,
    /// Bytes in the stash now.
    pub stash_bytes: u64,
    /// Most epochs the stash held.
    pub stash_peak_epochs: u64,
    /// Most bytes the stash held.
    pub stash_peak_bytes: u64,
    /// Most bytes the queue and the stash held together, after each producer step.
    pub log_peak_bytes: u64,
    /// Bytes of the largest tick epoch built.
    pub largest_epoch_bytes: u64,
}

/// The producer's side of the log (§6 rule 2): the log, the private stash and the waiting
/// image. Every buffer is reserved at construction, so publishing allocates nothing.
struct Publisher {
    log: Arc<EpochLog>,
    retention: Retention,
    /// Tick epochs that found the lock held, in order; capacity `max_epochs + 1`.
    stash: VecDeque<Arc<Epoch>>,
    stash_bytes: u64,
    /// An image that found the lock held at its put (at most one, §6 rule 5).
    waiting_image: Option<Arc<Epoch>>,
    /// Epochs removed under the lock, dropped after it is released; capacity
    /// `2 · max_epochs + 4`.
    drops: Vec<Arc<Epoch>>,
    /// Whether the queue continues the slot's image, as of the last locked step. Only the
    /// producer changes the queue and the slot, so it stays true until its next locked step.
    slot_continued: bool,
    /// The queue's bytes, as of the last locked step (same reason).
    queue_bytes: u64,
    /// Test hook: the next `n` image puts behave as if a consumer held the lock.
    #[cfg(test)]
    fail_puts: u32,
}

impl Publisher {
    /// With the lock: the stash (and a waiting image) reach the queue; a gap after a stash drop
    /// clears the queue first; then eviction (§6 rule 3) and the slot rules (rule 5). Removed
    /// epochs go to `drops`, which the caller clears after it releases the lock.
    fn drain(&mut self, g: &mut LogInner, stats: &mut ProducerStats) {
        let r = self.retention;
        if let Some(first) = self.stash.front() {
            let first_from = first.from.expect("the stash holds tick epochs");
            if let Some(back) = g.queue.back()
                && back.to != first_from
            {
                // A stash drop left a gap: every consumer sees `Lagged` (rule 3).
                g.stats.cleared_by_gap += g.queue.len() as u64;
                self.drops.extend(g.queue.drain(..));
                g.queue_bytes = 0;
                stats.gap_clears += 1;
            }
            while let Some(e) = self.stash.pop_front() {
                g.queue_bytes += e.byte_size();
                g.queue.push_back(e);
                g.stats.epochs_appended += 1;
            }
            self.stash_bytes = 0;
            while g.queue.len() > r.max_epochs
                || (g.queue.len() > r.min_window && g.queue_bytes > r.queue_bytes)
            {
                if g.queue.len() > r.max_epochs {
                    g.stats.evicted_by_count += 1;
                } else {
                    g.stats.evicted_by_bytes += 1;
                }
                let old = g.queue.pop_front().expect("non-empty");
                g.queue_bytes -= old.byte_size();
                self.drops.push(old);
            }
        }
        if let Some(img) = self.waiting_image.take() {
            if g.queue.front().is_none_or(|f| f.from.expect("tick epoch") <= img.to) {
                if let Some(old) = g.slot.replace(img) {
                    self.drops.push(old);
                }
                g.stats.slot_puts += 1;
            } else {
                // The eviction above took the image's continuation: the stash plus the new
                // epoch can exceed the queue's count, or its bytes beyond W (the stash keeps
                // its newest W whatever their bytes). As when the stash drops the continuation
                // (rule 5), the image goes and the flag is set again; the caller's serving step
                // finds the stash empty and builds the next image (review finding R-1).
                self.drops.push(img);
                self.log.image_requested.store(true, Ordering::SeqCst);
                stats.waiting_images_dropped += 1;
            }
        }
        if g.slot.is_some() && !g.slot_continued() {
            self.drops.push(g.slot.take().expect("some"));
            g.stats.slot_drops += 1;
        }
        self.slot_continued = g.slot_continued();
        self.queue_bytes = g.queue_bytes;
        g.stats.queue_peak_epochs = g.stats.queue_peak_epochs.max(g.queue.len() as u64);
        g.stats.queue_peak_bytes = g.stats.queue_peak_bytes.max(g.queue_bytes);
        // §6 rule 4: the queue holds at most its budget, or only its newest W epochs.
        assert!(
            g.queue.len() <= r.max_epochs
                && (g.queue_bytes <= r.queue_bytes || g.queue.len() <= r.min_window),
            "the queue exceeds its bound"
        );
        self.note(stats);
    }

    /// Without the lock (a consumer holds it): the stash keeps at most `max_epochs` epochs and,
    /// beyond its newest W, at most `stash_bytes`; it drops its oldest. A waiting image whose
    /// continuation is dropped is dropped too, and the request flag is set again (rule 5).
    fn trim_stash(&mut self, stats: &mut ProducerStats) {
        let r = self.retention;
        while self.stash.len() > r.max_epochs
            || (self.stash.len() > r.min_window && self.stash_bytes > r.stash_bytes)
        {
            if self.stash.len() <= r.max_epochs {
                stats.stash_drops_by_bytes += 1;
            }
            let old = self.stash.pop_front().expect("non-empty");
            self.stash_bytes -= old.byte_size();
            stats.stash_drops += 1;
            drop(old); // no lock is held here
        }
        if let (Some(img), Some(first)) = (&self.waiting_image, self.stash.front())
            && first.from.expect("tick epoch") > img.to
        {
            self.waiting_image = None;
            self.log.image_requested.store(true, Ordering::SeqCst);
            stats.waiting_images_dropped += 1;
        }
        assert!(
            self.stash.len() <= r.max_epochs
                && (self.stash_bytes <= r.stash_bytes || self.stash.len() <= r.min_window),
            "the stash exceeds its bound"
        );
        self.note(stats);
    }

    /// Gauges and peaks after a producer step.
    fn note(&self, stats: &mut ProducerStats) {
        stats.stash_epochs = self.stash.len() as u64;
        stats.stash_bytes = self.stash_bytes;
        stats.stash_peak_epochs = stats.stash_peak_epochs.max(self.stash.len() as u64);
        stats.stash_peak_bytes = stats.stash_peak_bytes.max(self.stash_bytes);
        stats.log_peak_bytes = stats.log_peak_bytes.max(self.queue_bytes + self.stash_bytes);
    }

    /// §6 rule 2 at T9: the new epoch joins the stash; with the lock, the stash reaches the
    /// queue; without it, the stash is trimmed. Never waits; allocates nothing.
    fn publish(&mut self, e: Arc<Epoch>, stats: &mut ProducerStats) {
        self.stash_bytes += e.byte_size();
        self.stash.push_back(e);
        let log = Arc::clone(&self.log);
        match try_lock(&log.inner) {
            Some(mut g) => {
                self.drain(&mut g, stats);
                drop(g);
                self.release_drops(); // evicted epochs are dropped after the lock is released
            }
            None => {
                stats.stash_publishes += 1;
                self.trim_stash(stats);
            }
        }
    }

    /// Drops what the last locked step removed (evicted and gap-cleared epochs, replaced or
    /// stale slot images). §6 rule 2: the producer "releases the lock and only then drops the
    /// evicted epochs", so every caller drops its guard first. The crate's unit tests, where no
    /// other thread holds the lock, check that the lock is free here (review: mutation S13 of
    /// the stage-B README, uncaught before, is caught by this check).
    fn release_drops(&mut self) {
        #[cfg(test)]
        assert!(
            self.drops.is_empty()
                || !matches!(self.log.inner.try_lock(), Err(std::sync::TryLockError::WouldBlock)),
            "epochs dropped while the log's lock is held (§6 rule 2: drop after unlock)"
        );
        self.drops.clear();
    }

    /// Whether the stash holds epochs or an image.
    fn holds_anything(&self) -> bool {
        !self.stash.is_empty() || self.waiting_image.is_some()
    }
}

/// The epoch producer (§5). See the module documentation.
pub struct EpochProducer {
    extent: Extent,
    /// The last finished tick (tick0 before the first `finish_tick`).
    tick: u64,
    /// `apply_seq` of the last reported apply.
    last_seq: u64,
    /// Applies reported since the last `finish_tick`.
    applies: u64,
    /// The open tick's fragments, key-sorted (reused).
    acc: Vec<Frag>,
    /// Scratch for composition (reused).
    scratch: Vec<Frag>,
    /// One apply's fragments (reused).
    apply_frags: Vec<Frag>,
    /// New `REPRESENTATION` fragments at T9 (reused).
    rep: Vec<Frag>,
    /// Chunks of the tick's `changed_entries` (reused; sorted and deduplicated at T9).
    chunks: Vec<ChunkKey>,
    meter: TickMeter,
    stats: ProducerStats,
    /// The log side (§6), absent for an unlogged producer.
    publisher: Option<Publisher>,
}

impl core::fmt::Debug for EpochProducer {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("EpochProducer")
            .field("extent", &self.extent)
            .field("tick", &self.tick)
            .field("applies_in_open_tick", &self.applies)
            .field("meter", &self.meter)
            .field("stats", &self.stats)
            .field("logged", &self.publisher.is_some())
            .finish()
    }
}

impl EpochProducer {
    /// The producer of `log` (§5 item 1), for a world whose last finished tick is `tick0` (0 in
    /// M1). It keeps `view.extent()` and the view's apply counter, builds I(tick0) and puts it in
    /// the log's image slot, where it serves consumers that start before the first tick epoch
    /// reaches the queue (an empty queue continues the slot, §6 rule 5). I(tick0) is not counted
    /// in [`ProducerStats::images_built`].
    ///
    /// Panics if `log` already has a producer (the producer is the log's only writer).
    pub fn new<V: PresentationView + ?Sized>(view: &V, tick0: u64, log: Arc<EpochLog>) -> EpochProducer {
        assert!(
            !log.has_producer.swap(true, Ordering::SeqCst),
            "EpochProducer::new: the log already has a producer"
        );
        let mut p = EpochProducer::unlogged(view, tick0);
        let r = log.retention();
        let img = Arc::new(build_image(view, tick0));
        if cfg!(debug_assertions)
            && let Err(err) = img.validate(&p.extent)
        {
            panic!("I(tick0) is invalid: {err}");
        }
        p.stats.image_peak_bytes = img.byte_size();
        {
            let mut g = lock(&log.inner);
            assert!(g.queue.is_empty() && g.slot.is_none(), "EpochProducer::new: the log is not new");
            g.slot = Some(img);
            g.stats.slot_puts += 1;
        }
        p.publisher = Some(Publisher {
            log,
            retention: r,
            stash: VecDeque::with_capacity(r.max_epochs + 1),
            stash_bytes: 0,
            waiting_image: None,
            drops: Vec::with_capacity(2 * r.max_epochs + 4),
            slot_continued: true,
            queue_bytes: 0,
            #[cfg(test)]
            fail_puts: 0,
        });
        p
    }

    /// A producer without a log (stage A), for a world whose last finished tick is `tick0`
    /// (0 in M1). It keeps `view.extent()` and the view's apply counter. It builds no image:
    /// [`EpochProducer::image`] builds I(t) on request. `finish_tick` publishes nothing, and
    /// `flush` and `settle` only check their guard.
    pub fn unlogged<V: PresentationView + ?Sized>(view: &V, tick0: u64) -> EpochProducer {
        EpochProducer {
            extent: view.extent(),
            tick: tick0,
            last_seq: view.apply_seq(),
            applies: 0,
            acc: Vec::new(),
            scratch: Vec::new(),
            apply_frags: Vec::new(),
            rep: Vec::new(),
            chunks: Vec::new(),
            meter: TickMeter::default(),
            stats: ProducerStats::default(),
            publisher: None,
        }
    }

    /// The log, for a producer created with [`EpochProducer::new`].
    pub fn log(&self) -> Option<&Arc<EpochLog>> {
        self.publisher.as_ref().map(|p| &p.log)
    }

    /// The world's extent.
    pub fn extent(&self) -> Extent {
        self.extent
    }

    /// The last finished tick.
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// The work meter of the last finished tick (§5 item 4).
    pub fn work_meter(&self) -> TickMeter {
        self.meter
    }

    /// Presentation counters (§5 item 4).
    pub fn stats(&self) -> ProducerStats {
        self.stats
    }

    /// Reports an apply (§5 item 2), in apply order. Reads no content.
    ///
    /// Panics unless `delta.apply_seq() = last + 1 = view.apply_seq()` (an apply was skipped,
    /// reordered or reported late), or if the delta contradicts the tick's earlier applies.
    pub fn add_apply<V: PresentationView + ?Sized>(&mut self, delta: &PresentationDelta, view: &V) {
        self.add_apply_parts(delta.apply_seq(), delta.for_vx_epoch_only(), view.apply_seq());
    }

    /// [`EpochProducer::add_apply`] on the delta's parts (also used by the two-key test, which
    /// drives the producer with its own store).
    pub(crate) fn add_apply_parts(&mut self, seq: u64, parts: PresentationDeltaParts<'_>, view_seq: u64) {
        assert!(
            seq == self.last_seq + 1 && view_seq == seq,
            "add_apply: delta apply_seq {seq}, view apply_seq {view_seq}, last reported {} \
             (an apply was skipped, reordered or reported late)",
            self.last_seq
        );
        // §8.4: the delta's fragments, key-sorted (each key is in at most one list).
        self.apply_frags.clear();
        let (mut r, mut c, mut x, mut a) = (0usize, 0usize, 0usize, 0usize);
        loop {
            let kr = parts.retired.get(r).map(|e| e.0);
            let kc = parts.changed.get(c).map(|e| e.key);
            let kx = parts.exposure_changed.get(x).map(|e| e.0);
            let Some(key) = [kr, kc, kx].into_iter().flatten().min() else { break };
            let mut f = Frag::new(key);
            let mut lists = 0;
            if kr == Some(key) {
                f.start = Some(parts.retired[r].1);
                r += 1;
                lists += 1;
            }
            if kc == Some(key) {
                let ch = parts.changed[c];
                c += 1;
                lists += 1;
                while a < parts.allocated.len() && parts.allocated[a].0 < key {
                    a += 1;
                }
                if parts.allocated.get(a).is_some_and(|e| e.0 == key) {
                    assert_eq!(parts.allocated[a].1, ch.id, "allocated id differs from the changed id");
                    a += 1;
                    f.end = Some(ch.id);
                    f.born = true;
                    f.mask = 0xFF;
                } else {
                    f.start = Some(ch.id);
                    f.end = Some(ch.id);
                    f.mask = ch.block_mask;
                }
                f.chg = true;
            }
            if kx == Some(key) {
                let id = parts.exposure_changed[x].1;
                x += 1;
                lists += 1;
                f.start = Some(id);
                f.end = Some(id);
                f.flags = EXPOSURE;
            }
            assert_eq!(lists, 1, "a key in two lists of one PresentationDelta");
            self.apply_frags.push(f);
        }
        self.scratch.clear();
        if let Err(e) = compose_lists(&self.acc, &self.apply_frags, &mut self.scratch) {
            panic!("add_apply: the delta contradicts the tick's earlier applies: {e}");
        }
        core::mem::swap(&mut self.acc, &mut self.scratch);
        self.chunks.extend_from_slice(parts.changed_entries);
        self.last_seq = seq;
        self.applies += 1;
    }

    /// T9 (§5 item 3): reads ids, generations, content and entries once through the view, adds
    /// `REPRESENTATION`, encodes E(tick) (empty if the tick had no apply) and validates it in
    /// debug builds. A logged producer then publishes it without waiting (§6 rule 2) and serves a
    /// pending image request (§6 rule 5). Returns E(tick), which an offline consumer may take
    /// directly (§7.1).
    ///
    /// Panics unless `view.apply_seq()` equals the last reported apply (no unreported apply) and
    /// `tick` is the previous tick + 1, or if the view contradicts the deltas.
    pub fn finish_tick<V: PresentationView + ?Sized>(&mut self, tick: u64, view: &V) -> Arc<Epoch> {
        assert!(
            view.apply_seq() == self.last_seq,
            "finish_tick: view apply_seq {} but the last reported apply is {} (an unreported apply)",
            view.apply_seq(),
            self.last_seq
        );
        assert!(tick == self.tick + 1, "finish_tick: tick {tick} is not the previous tick {} + 1", self.tick);
        // Entries of every recorded chunk, at T9.
        self.chunks.sort_unstable();
        self.chunks.dedup();
        let mut entries = Vec::with_capacity(self.chunks.len());
        for &c in &self.chunks {
            entries.push((c, view.entry(c)));
        }
        // REPRESENTATION: every non-empty brick of a recorded chunk that ends as a Node and is
        // not in `changed` (only a Uniform start leaves such bricks; they are uniform).
        self.rep.clear();
        for &(c, e) in &entries {
            if e != LogicalEntry::Node {
                continue;
            }
            for &i in N2_IN_MORTON_ORDER.iter() {
                let key = c.brick(i as usize);
                let Some((id, generation, content)) = view.brick(key) else { continue };
                let material = match content {
                    NodeBrick::Uniform(m) => Some(m),
                    NodeBrick::Payload(_) => None,
                };
                match self.acc.binary_search_by(|f| f.key.cmp(&key)) {
                    Ok(j) => {
                        let f = &mut self.acc[j];
                        assert!(f.end == Some(id), "finish_tick: the view holds a brick the deltas do not");
                        if f.chg {
                            continue;
                        }
                        let m = material.expect("an unlisted brick of a converted chunk is uniform");
                        f.flags |= REPRESENTATION;
                        f.content = FragContent::Uniform(m);
                    }
                    Err(_) => {
                        let m = material.expect("an unlisted brick of a converted chunk is uniform");
                        let mut f = Frag::new(key);
                        f.start = Some(id);
                        f.end = Some(id);
                        f.generation = generation;
                        f.content = FragContent::Uniform(m);
                        f.flags = REPRESENTATION;
                        self.rep.push(f);
                    }
                }
            }
        }
        if !self.rep.is_empty() {
            self.scratch.clear();
            compose_lists(&self.acc, &self.rep, &mut self.scratch).expect("disjoint lists");
            core::mem::swap(&mut self.acc, &mut self.scratch);
        }
        // Generations and content at T9.
        for f in self.acc.iter_mut() {
            let Some(end) = f.end else { continue };
            let (id, generation, content) = view
                .brick(f.key)
                .expect("finish_tick: a brick the deltas leave non-empty is empty in the view");
            assert_eq!(id, end, "finish_tick: the view's id differs from the deltas'");
            f.generation = generation;
            if f.chg {
                f.content = match content {
                    NodeBrick::Uniform(m) => FragContent::Uniform(m),
                    NodeBrick::Payload(p) => {
                        FragContent::Payload { src: 0, offset: 0, len: p.bytes().len() as u32 }
                    }
                };
            }
        }
        let e = encode(Some(self.tick), tick, &self.acc, entries, |f| match view.brick(f.key) {
            Some((_, _, NodeBrick::Payload(p))) => p.bytes(),
            _ => panic!("finish_tick: payload content changed while encoding"),
        });
        if cfg!(debug_assertions)
            && let Err(err) = e.validate(&self.extent)
        {
            panic!("finish_tick produced an invalid epoch: {err}");
        }
        let v = &e.voxel;
        self.meter = TickMeter {
            records: (v.retired.len() + v.changed.len() + v.kept.len() + v.entries.len()) as u64,
            payload_bytes: v.payloads.len() as u64,
            applies: self.applies,
        };
        self.acc.clear();
        self.chunks.clear();
        self.applies = 0;
        self.tick = tick;
        let e = Arc::new(e);
        if let Some(p) = &mut self.publisher {
            self.stats.largest_epoch_bytes = self.stats.largest_epoch_bytes.max(e.byte_size());
            p.publish(Arc::clone(&e), &mut self.stats);
            self.serve_image_request(view, false);
        }
        e
    }

    /// Panics unless the view is at the last finished tick: no apply since the last
    /// `finish_tick` (reported or not) and the producer's extent.
    fn check_between_ticks<V: PresentationView + ?Sized>(&self, view: &V, what: &str) {
        assert!(
            view.apply_seq() == self.last_seq && self.applies == 0,
            "{what}: an apply since the last finish_tick (view apply_seq {}, last reported {}, {} \
             applies in the open tick)",
            view.apply_seq(),
            self.last_seq,
            self.applies
        );
        assert!(view.extent() == self.extent, "{what}: the view is not the producer's world");
    }

    /// Between ticks (§6 rule 2): takes the log's lock with `try_lock` and never waits. If it
    /// gets the lock it publishes the stash (and a waiting image) and then serves a pending image
    /// request (§6 rule 5); if not, it does nothing, and the next call tries again. The driver
    /// calls it once per platform-loop iteration, after that iteration's ticks, also when no tick
    /// ran (a paused simulation, the end of a run).
    ///
    /// Returns whether it published stashed epochs or a waiting image. An unlogged producer only
    /// checks the guard and returns `false`.
    ///
    /// Panics if an apply ran since the last `finish_tick` (reported or not), or if `view` is not
    /// the producer's world (another extent).
    pub fn flush<V: PresentationView + ?Sized>(&mut self, view: &V) -> bool {
        self.check_between_ticks(view, "flush");
        let Some(p) = &mut self.publisher else { return false };
        let log = Arc::clone(&p.log);
        let Some(mut g) = try_lock(&log.inner) else {
            self.stats.flush_lock_misses += 1;
            return false;
        };
        let published = p.holds_anything();
        if published {
            p.drain(&mut g, &mut self.stats);
            self.stats.flush_publishes += 1;
        }
        drop(g);
        p.release_drops();
        self.serve_image_request(view, false);
        published
    }

    /// After the last tick of a run and, in an offline run, after every tick (§6 rule 2, §7.1):
    /// publishes the stash with a blocking `lock` (a holder only clones `Arc`s; no tick runs),
    /// then serves a pending image request (§6 rule 5), putting a built image with a blocking
    /// `lock` too. Returns whether it published stashed epochs or a waiting image.
    ///
    /// Panics as [`EpochProducer::flush`] does.
    pub fn settle<V: PresentationView + ?Sized>(&mut self, view: &V) -> bool {
        self.check_between_ticks(view, "settle");
        let Some(p) = &mut self.publisher else { return false };
        let log = Arc::clone(&p.log);
        let mut g = lock(&log.inner);
        let published = p.holds_anything();
        if published {
            p.drain(&mut g, &mut self.stats);
            self.stats.settle_publishes += 1;
        }
        drop(g);
        p.release_drops();
        self.serve_image_request(view, true);
        published
    }

    /// §6 rule 5, after `finish_tick`, `flush` or `settle` published: if a request is pending,
    /// serve it only when the stash is empty and no image waits; by the slot if the queue still
    /// continues it (nothing built); else build I(t) for the last finished tick t and put it in
    /// the slot (`blocking`: with `lock`; else `try_lock`, and on failure it waits in the stash).
    fn serve_image_request<V: PresentationView + ?Sized>(&mut self, view: &V, blocking: bool) {
        let Some(p) = &mut self.publisher else { return };
        if !p.log.image_requested.load(Ordering::SeqCst) {
            return;
        }
        if p.holds_anything() {
            self.stats.image_requests_deferred += 1;
            return;
        }
        if p.slot_continued {
            p.log.image_requested.store(false, Ordering::SeqCst);
            self.stats.image_requests_served_by_slot += 1;
            return;
        }
        p.log.image_requested.store(false, Ordering::SeqCst);
        let img = Arc::new(build_image(view, self.tick));
        if cfg!(debug_assertions)
            && let Err(err) = img.validate(&self.extent)
        {
            panic!("an image built for a request is invalid: {err}");
        }
        self.stats.images_built += 1;
        self.stats.image_peak_bytes = self.stats.image_peak_bytes.max(img.byte_size());
        let log = Arc::clone(&p.log);
        #[cfg(test)]
        let forced_miss = if p.fail_puts > 0 {
            p.fail_puts -= 1;
            true
        } else {
            false
        };
        #[cfg(not(test))]
        let forced_miss = false;
        let guard = if forced_miss {
            None
        } else if blocking {
            Some(lock(&log.inner))
        } else {
            try_lock(&log.inner)
        };
        match guard {
            Some(mut g) => {
                // Stash empty: the queue ends at E(t) (or is empty, before the first epoch
                // reached it), so it continues I(t).
                if let Some(old) = g.slot.replace(img) {
                    p.drops.push(old);
                }
                g.stats.slot_puts += 1;
                debug_assert!(g.slot_continued());
                p.slot_continued = true;
                drop(g);
                p.release_drops();
            }
            None => {
                p.waiting_image = Some(img);
                self.stats.images_waited += 1;
            }
        }
    }

    /// Test hook: the next `n` image puts behave as if a consumer held the lock (the image waits
    /// in the stash).
    #[cfg(test)]
    pub(crate) fn fail_next_puts(&mut self, n: u32) {
        self.publisher.as_mut().expect("a logged producer").fail_puts = n;
    }

    /// Test hook: the image waiting in the stash.
    #[cfg(test)]
    pub(crate) fn waiting_image(&self) -> Option<&Arc<Epoch>> {
        self.publisher.as_ref().expect("a logged producer").waiting_image.as_ref()
    }

    /// Test hook: the number of stashed epochs.
    #[cfg(test)]
    pub(crate) fn stash_len(&self) -> usize {
        self.publisher.as_ref().expect("a logged producer").stash.len()
    }

    /// Builds the image I(t) of the last finished tick t from the view (§2 "Images"), validates
    /// it in debug builds and counts it in [`ProducerStats::images_built`]. It changes no E(N)
    /// and no work meter (§10.1).
    ///
    /// Panics if the view has an unreported apply or the tick is open (an apply was reported
    /// since the last `finish_tick`): the view is not at a finished tick.
    pub fn image<V: PresentationView + ?Sized>(&mut self, view: &V) -> Arc<Epoch> {
        assert!(
            view.apply_seq() == self.last_seq && self.applies == 0,
            "image: the view is not at the last finished tick (apply_seq {}, last reported {}, {} \
             applies in the open tick)",
            view.apply_seq(),
            self.last_seq,
            self.applies
        );
        let e = build_image(view, self.tick);
        if cfg!(debug_assertions)
            && let Err(err) = e.validate(&self.extent)
        {
            panic!("image is invalid: {err}");
        }
        self.stats.images_built += 1;
        self.stats.image_peak_bytes = self.stats.image_peak_bytes.max(e.byte_size());
        Arc::new(e)
    }
}

/// I(to) from the view: every chunk in `entries` (Morton order); every non-empty brick of every
/// Node chunk in `changed`, born, mask 0xFF, in Morton order of `BrickKey`; Uniform chunks'
/// bricks implied.
fn build_image<V: PresentationView + ?Sized>(view: &V, to: u64) -> Epoch {
    let mut entries = Vec::with_capacity(view.extent().chunk_count());
    view.for_each_chunk(&mut |c, e| entries.push((c, e)));
    let (mut n, mut nb) = (0usize, 0usize);
    for &(c, e) in &entries {
        if e == LogicalEntry::Node {
            view.for_each_brick(c, &mut |_, _, _, b| {
                n += 1;
                if let NodeBrick::Payload(p) = b {
                    nb += p.bytes().len();
                }
            });
        }
    }
    let mut changed = Vec::with_capacity(n);
    let mut payloads = Vec::with_capacity(nb);
    for &(c, e) in &entries {
        if e == LogicalEntry::Node {
            view.for_each_brick(c, &mut |key, id, generation, b| {
                let content = match b {
                    NodeBrick::Uniform(m) => BrickContent::Uniform(m),
                    NodeBrick::Payload(p) => {
                        let offset = payloads.len() as u32;
                        payloads.extend_from_slice(p.bytes());
                        BrickContent::Payload { offset, len: p.bytes().len() as u32 }
                    }
                };
                changed.push(Changed { key, id, generation, mask: 0xFF, born: true, content });
            });
        }
    }
    Epoch {
        from: None,
        to,
        voxel: VoxelPart { retired: Vec::new(), changed, kept: Vec::new(), entries, payloads },
    }
}
