//! ADR 0021 §5: production at T9 (stage A: no log).
//!
//! The simulation owns the [`EpochProducer`] (tests and benchmarks in M1). It never sees a
//! camera, a time, a thread id or a consumer cursor. Per apply, [`EpochProducer::add_apply`]
//! turns the `PresentationDelta` into per-key fragments (§8.4) and composes them into the tick's
//! accumulator with §8.2's rule, reading no content. At T9, [`EpochProducer::finish_tick`] reads
//! ids, generations, content and entries once through the view, adds `REPRESENTATION`, encodes
//! E(tick) and validates it in debug builds.
//!
//! **Stage B** (the log of §6) adds, without changing any type or signature here:
//! `EpochProducer::new(&view, tick0, log)` (builds I(tick0) into the log's image slot), a private
//! log field (the struct has no public fields), publication inside `finish_tick` when a log is
//! attached, `flush(&view)` and `settle(&view)` with the same `apply_seq` guard as
//! `finish_tick`, image requests served by §6 rule 5, and more [`ProducerStats`] fields (the
//! struct is `#[non_exhaustive]`).

use std::sync::Arc;

use vx_voxel::epoch_view::{N2_IN_MORTON_ORDER, PresentationView};
use vx_voxel::{ChunkKey, Extent, LogicalEntry, NodeBrick, PresentationDelta, PresentationDeltaParts};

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

/// Presentation counters of the producer (§5 item 4): they depend on consumer timing and are
/// never part of a work meter, a hash lane, a replay or an overload input. Stage B adds the
/// log's counters (`stash_publishes`, `flush_publishes`, ...).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct ProducerStats {
    /// Images built.
    pub images_built: u64,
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
}

impl core::fmt::Debug for EpochProducer {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("EpochProducer")
            .field("extent", &self.extent)
            .field("tick", &self.tick)
            .field("applies_in_open_tick", &self.applies)
            .field("meter", &self.meter)
            .field("stats", &self.stats)
            .finish()
    }
}

impl EpochProducer {
    /// A producer without a log (stage A), for a world whose last finished tick is `tick0`
    /// (0 in M1). It keeps `view.extent()` and the view's apply counter. It builds no image:
    /// [`EpochProducer::image`] builds I(t) on request.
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
        }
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
    /// debug builds.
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
        Arc::new(e)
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
