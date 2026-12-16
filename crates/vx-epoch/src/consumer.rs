//! ADR 0021 §7: consumer helpers for M1, for tests and later crates (`vx-render`, the audio
//! worker, VXP).
//!
//! | class (§7.1) | helper | protocol |
//! |---|---|---|
//! | atomic, coalescing (render and lighting) | [`AtomicConsumer`] | C1 start from an image; C2 pull every cycle and fold as a binary counter ([`BinaryCounterFold`]); C3 freeze, then accumulate; C4 switch the whole frozen transition; C6 restart on [`Lagged`] from the slot's image or a requested one; the upload skip of C6 is [`upload_skip_allowed`] |
//! | stream (the audio worker's cursor, without events in M1) | [`StreamConsumer`] | every pulled epoch delivered once, in order of `to`, never folded; on `Lagged` the undelivered items are dropped and a restart image carries the lost tick range |
//! | lossy reader (VXP) | [`LossyReader`] | `get` and ranges folded on request; keeps no window and pins nothing beyond a request |
//!
//! Offline consumers need no helper: they take E(N) from `finish_tick`'s return value or read
//! the log after `settle` (§7.1).
//!
//! The helpers hold the log's lock only inside [`EpochLog`]'s calls (to clone `Arc`s); merges run
//! on the caller's thread outside the lock (a renderer moves them to jobs, §7.4). No helper reads
//! the simulation; their counters are presentation counters (§5 item 4). Audio events are not in
//! M1 (§3), so the stream consumer has no event part.

use std::collections::VecDeque;
use std::sync::Arc;

use crate::log::{EpochLog, Lagged};
use crate::merge::{MergeError, merge};
use crate::record::Epoch;

/// C2: pulled epochs folded as a stack of runs merged like a binary counter: pushing an epoch
/// merges equal-length runs, so each epoch takes part in O(log L) merges for L pushes, and
/// [`BinaryCounterFold::take`] folds the runs oldest first. Any bracketing gives the same bytes
/// (§8.6 P2), so the result equals the left fold.
#[derive(Debug, Default)]
pub struct BinaryCounterFold {
    /// (epochs in the run, the run's fold), oldest first; run lengths strictly decrease.
    runs: Vec<(u64, Arc<Epoch>)>,
    merges: u64,
}

impl BinaryCounterFold {
    /// An empty fold.
    pub fn new() -> BinaryCounterFold {
        BinaryCounterFold::default()
    }

    /// Pushes the next epoch (contiguous with the last one pushed). On a merge error (epochs not
    /// from one consistent history, §8.6 P4) the fold's contents are unspecified: clear it.
    pub fn push(&mut self, e: Arc<Epoch>) -> Result<(), MergeError> {
        let mut run = (1u64, e);
        while let Some(top) = self.runs.last() {
            if top.0 != run.0 {
                break;
            }
            let merged = merge(&top.1, &run.1)?;
            self.merges += 1;
            let (n, _) = self.runs.pop().expect("non-empty");
            run = (n + run.0, Arc::new(merged));
        }
        self.runs.push(run);
        Ok(())
    }

    /// The fold of every epoch pushed since the last take (oldest first), or `None` if none was;
    /// empties the fold. On a merge error the fold is empty.
    pub fn take(&mut self) -> Result<Option<Arc<Epoch>>, MergeError> {
        let mut runs = core::mem::take(&mut self.runs).into_iter();
        let Some((_, mut acc)) = runs.next() else { return Ok(None) };
        for (_, e) in runs {
            acc = Arc::new(merge(&acc, &e)?);
            self.merges += 1;
        }
        Ok(Some(acc))
    }

    /// Whether nothing was pushed since the last take.
    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    /// Epochs pushed since the last take.
    pub fn epochs(&self) -> u64 {
        self.runs.iter().map(|r| r.0).sum()
    }

    /// The runs held now (at most ⌈log₂(epochs + 1)⌉).
    pub fn runs(&self) -> usize {
        self.runs.len()
    }

    /// Bytes held ([`Epoch::byte_size`] of every run).
    pub fn byte_size(&self) -> u64 {
        self.runs.iter().map(|r| r.1.byte_size()).sum()
    }

    /// Merges performed so far (a presentation counter).
    pub fn merges(&self) -> u64 {
        self.merges
    }

    /// Drops every run.
    pub fn clear(&mut self) {
        self.runs.clear();
    }
}

/// C6: whether a consumer that restarts from an image I(`image_to`) while it shows S(`shown_to`)
/// may skip uploading a brick whose key, id and generation are equal in both: only if fewer than
/// 65,536 applies ran between them, bounded by `(image_to − shown_to) × a_max` (each apply
/// raises an id's generation at most once, ADR 0020 §6). With `a_max` unset (until `vx-sim`'s
/// tick contract fixes it, M4), or if the bound reaches 65,536, every brick of the image counts
/// as changed (C5).
pub fn upload_skip_allowed(shown_to: u64, image_to: u64, a_max: Option<u64>) -> bool {
    let Some(a) = a_max else { return false };
    let Some(ticks) = image_to.checked_sub(shown_to) else { return false };
    ticks.checked_mul(a).is_some_and(|applies| applies < 65_536)
}

/// A transition an [`AtomicConsumer`] froze (C3): prepared (uploaded) before it is shown.
#[derive(Clone, Debug)]
pub struct Frozen {
    /// The transition: a fold of pulled tick epochs, or an image.
    pub transition: Arc<Epoch>,
    /// It is an image the consumer (re)started from (C1, C6): showing it replaces the shown state.
    pub restart: bool,
    /// Tick epochs folded into it (0 for an image).
    pub epochs: u64,
}

/// What [`AtomicConsumer::poll`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AtomicPoll {
    /// Pulled this many new epochs into the pending fold (0 if none was new).
    Pulled(usize),
    /// Waiting for an image (C1 before the first one, C6 after `Lagged`); it requested one.
    WaitingForImage,
}

/// Presentation counters of an [`AtomicConsumer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct AtomicStats {
    /// `poll` calls.
    pub polls: u64,
    /// Epochs pulled.
    pub pulled_epochs: u64,
    /// `Lagged` met (C6 restarts begun).
    pub resyncs: u64,
    /// Images taken (C1 start and C6 restarts).
    pub images_taken: u64,
    /// Polls that found no image and requested one.
    pub image_waits: u64,
    /// Transitions frozen (C3).
    pub freezes: u64,
    /// Switches (C4).
    pub switches: u64,
    /// Frozen and pending transitions dropped by C6.
    pub dropped_on_resync: u64,
    /// Merges of the pending fold.
    pub merges: u64,
    /// Most bytes held (frozen plus pending), after a poll or a freeze.
    pub peak_held_bytes: u64,
}

/// An atomic, coalescing consumer (§7.1, §7.2 C1–C6), e.g. the renderer's cursor.
///
/// Each cycle (a frame): [`poll`](AtomicConsumer::poll) pulls (C2); if nothing is frozen,
/// [`freeze`](AtomicConsumer::freeze) freezes the pending fold (C3); the caller prepares the
/// frozen transition (uploads) over as many cycles as it needs, while later epochs accumulate in
/// the pending fold, and calls [`switch`](AtomicConsumer::switch) when everything is resident
/// (C4), applying the returned transition to its shown state (retirements first). On `Lagged`
/// the frozen and pending transitions are dropped and the consumer restarts from the slot's
/// image, or requests one and waits (C6); its caller keeps showing the old state until the
/// image is switched to (I1).
#[derive(Debug)]
pub struct AtomicConsumer {
    log: Arc<EpochLog>,
    /// `to` of the newest transition taken (pulled or image); `None` before the first image.
    cursor: Option<u64>,
    /// `to` of the state shown (the last switch), `None` before the first switch.
    shown_to: Option<u64>,
    pending: BinaryCounterFold,
    frozen: Option<Frozen>,
    waiting: bool,
    buf: Vec<Arc<Epoch>>,
    stats: AtomicStats,
}

impl AtomicConsumer {
    /// A consumer of `log` that starts from an image (C1): its first poll takes the slot's image
    /// or requests one.
    pub fn new(log: Arc<EpochLog>) -> AtomicConsumer {
        AtomicConsumer {
            log,
            cursor: None,
            shown_to: None,
            pending: BinaryCounterFold::new(),
            frozen: None,
            waiting: true,
            buf: Vec::new(),
            stats: AtomicStats::default(),
        }
    }

    /// One cycle's pull (C2, C6). If waiting for an image, takes the slot's image (as a frozen
    /// restart transition, replacing anything frozen) or requests one and returns
    /// [`AtomicPoll::WaitingForImage`]. Then pulls every retained epoch after its cursor into the
    /// pending fold. On `Lagged` it drops the frozen and pending transitions and restarts at once
    /// if the slot holds a continued image, else requests one and waits.
    ///
    /// Panics if pulled epochs do not merge (impossible for one log, §8.6 P1).
    pub fn poll(&mut self) -> AtomicPoll {
        self.stats.polls += 1;
        loop {
            if self.waiting {
                match self.log.image() {
                    Some(img) => {
                        self.cursor = Some(img.to);
                        self.frozen = Some(Frozen { transition: img, restart: true, epochs: 0 });
                        self.waiting = false;
                        self.stats.images_taken += 1;
                    }
                    None => {
                        self.log.request_image();
                        self.stats.image_waits += 1;
                        return AtomicPoll::WaitingForImage;
                    }
                }
            }
            let cursor = self.cursor.expect("an image was taken");
            self.buf.clear();
            match self.log.pull_since(cursor, &mut self.buf) {
                Ok(()) => break,
                Err(Lagged { .. }) => {
                    // C6: drop the frozen and pending transitions; restart from an image.
                    self.stats.resyncs += 1;
                    self.stats.dropped_on_resync += self.frozen.take().map_or(0, |_| 1);
                    if !self.pending.is_empty() {
                        self.stats.dropped_on_resync += 1;
                    }
                    self.pending.clear();
                    self.waiting = true;
                }
            }
        }
        let n = self.buf.len();
        for e in self.buf.drain(..) {
            self.cursor = Some(e.to);
            self.pending.push(e).expect("epochs of one log merge (ADR 0021 §8.6 P1)");
        }
        self.stats.pulled_epochs += n as u64;
        self.note_held();
        AtomicPoll::Pulled(n)
    }

    /// C3: if nothing is frozen and epochs are pending, freezes their fold; returns the frozen
    /// transition, if any. Epochs pulled while it is prepared go into the next one.
    ///
    /// Panics if the pending epochs do not merge (impossible for one log).
    pub fn freeze(&mut self) -> Option<&Frozen> {
        if self.frozen.is_none() && !self.pending.is_empty() {
            let epochs = self.pending.epochs();
            let t = self.pending.take().expect("epochs of one log merge (ADR 0021 §8.6 P1)");
            self.frozen = t.map(|transition| Frozen { transition, restart: false, epochs });
            self.stats.freezes += 1;
            self.note_held();
        }
        self.frozen.as_ref()
    }

    /// The frozen transition, if any.
    pub fn frozen(&self) -> Option<&Frozen> {
        self.frozen.as_ref()
    }

    /// C4: every upload of the frozen transition is resident; returns it for the caller to show
    /// (apply `retired` before `changed` and `kept`; write id-indexed state only now).
    pub fn switch(&mut self) -> Option<Frozen> {
        let f = self.frozen.take()?;
        self.shown_to = Some(f.transition.to);
        self.stats.switches += 1;
        Some(f)
    }

    /// `to` of the newest transition taken (the pull cursor).
    pub fn cursor(&self) -> Option<u64> {
        self.cursor
    }

    /// `to` of the shown state (the last switch).
    pub fn shown_to(&self) -> Option<u64> {
        self.shown_to
    }

    /// Whether it waits for an image (C1, C6).
    pub fn is_waiting(&self) -> bool {
        self.waiting
    }

    /// Whether nothing is frozen or pending and no image is awaited.
    pub fn is_idle(&self) -> bool {
        !self.waiting && self.frozen.is_none() && self.pending.is_empty()
    }

    /// Bytes held: the frozen transition plus the pending fold.
    pub fn held_bytes(&self) -> u64 {
        self.frozen.as_ref().map_or(0, |f| f.transition.byte_size()) + self.pending.byte_size()
    }

    /// Epochs pending (pulled, not yet frozen).
    pub fn pending_epochs(&self) -> u64 {
        self.pending.epochs()
    }

    /// The counters.
    pub fn stats(&self) -> AtomicStats {
        let mut s = self.stats;
        s.merges = self.pending.merges();
        s
    }

    fn note_held(&mut self) {
        self.stats.peak_held_bytes = self.stats.peak_held_bytes.max(self.held_bytes());
    }
}

/// One item a [`StreamConsumer`] delivers, in order.
#[derive(Clone, Debug)]
pub enum StreamItem {
    /// An image to (re)start from: at the start (C1; `lost` is `None`) or after `Lagged` (C6),
    /// when `lost` holds the inclusive range of ticks whose epochs were never delivered; the
    /// next epoch delivered is E(image.to + 1).
    Image {
        /// The image.
        image: Arc<Epoch>,
        /// Ticks never delivered (first, last), after `Lagged`.
        lost: Option<(u64, u64)>,
    },
    /// The next tick epoch, E(to) with `from = to − 1`.
    Epoch(Arc<Epoch>),
}

/// What [`StreamConsumer::poll`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StreamPoll {
    /// Pulled this many new epochs (0 if none was new).
    Pulled(usize),
    /// Waiting for an image (C1, C6); it requested one.
    WaitingForImage,
}

/// Presentation counters of a [`StreamConsumer`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct StreamStats {
    /// `poll` calls.
    pub polls: u64,
    /// Epochs pulled (each delivered once).
    pub pulled_epochs: u64,
    /// `Lagged` met.
    pub gaps: u64,
    /// Ticks lost in gaps: the total length of the lost ranges carried by the restart images
    /// taken and not dropped by a later `Lagged` (a dropped one's range goes on to the next
    /// image and is counted there).
    pub lost_ticks: u64,
    /// Pulled epochs dropped undelivered at a `Lagged` (their ticks are in the lost ranges).
    pub dropped_on_lag: u64,
    /// Images taken.
    pub images_taken: u64,
    /// Polls that found no image and requested one.
    pub image_waits: u64,
    /// Most items held (pulled, not yet delivered).
    pub peak_held_items: u64,
}

/// A stream consumer (§7.1): one cursor; every pulled tick epoch is delivered once, in order of
/// `to`, never folded (§7.5's cursor discipline, without the audio-event part, which is M4/M6).
/// It keeps the `Arc`s its pulls return until they are delivered, so a slow owner never pushes
/// it out of retention by itself (§7.5). On `Lagged` it restarts from an image I(t) and continues
/// with E(t + 1) (C6, §7.5): the items it held and had not handed on are dropped with the lost
/// ticks ("the events of ticks up to t that it had not handed on are lost"), and the restart
/// image carries the lost range: every tick from the first one not handed on through t.
#[derive(Debug)]
pub struct StreamConsumer {
    log: Arc<EpochLog>,
    /// `to` of the newest epoch or image taken; `None` before the first image.
    cursor: Option<u64>,
    /// Set by `Lagged`: the first tick not handed on (the lost range starts there).
    lost_from: Option<u64>,
    waiting: bool,
    held: VecDeque<StreamItem>,
    buf: Vec<Arc<Epoch>>,
    stats: StreamStats,
}

impl StreamConsumer {
    /// A stream consumer of `log` that starts from an image (C1).
    pub fn new(log: Arc<EpochLog>) -> StreamConsumer {
        StreamConsumer {
            log,
            cursor: None,
            lost_from: None,
            waiting: true,
            held: VecDeque::new(),
            buf: Vec::new(),
            stats: StreamStats::default(),
        }
    }

    /// One job's pull (C2): takes an awaited image if the slot has one, then pulls every
    /// retained epoch after its cursor into the held items. On `Lagged` it marks the gap and
    /// restarts at once if the slot holds a continued image, else requests one and waits.
    pub fn poll(&mut self) -> StreamPoll {
        self.stats.polls += 1;
        loop {
            if self.waiting {
                match self.log.image() {
                    Some(image) => {
                        let lost = self.lost_from.take().map(|a| {
                            assert!(image.to >= a, "a restart image after Lagged lies beyond the cursor");
                            (a, image.to)
                        });
                        if let Some((a, b)) = lost {
                            self.stats.lost_ticks += b - a + 1;
                        }
                        self.cursor = Some(image.to);
                        self.held.push_back(StreamItem::Image { image, lost });
                        self.waiting = false;
                        self.stats.images_taken += 1;
                    }
                    None => {
                        self.log.request_image();
                        self.stats.image_waits += 1;
                        return StreamPoll::WaitingForImage;
                    }
                }
            }
            let cursor = self.cursor.expect("an image was taken");
            self.buf.clear();
            match self.log.pull_since(cursor, &mut self.buf) {
                Ok(()) => break,
                Err(Lagged { .. }) => {
                    // The first tick not handed on: the oldest held item's, else the cursor's
                    // successor. A held restart image passes its own lost range on.
                    let first = match self.held.front() {
                        Some(StreamItem::Image { lost: Some((a, b)), .. }) => {
                            // The held restart image is dropped and its range goes on to the
                            // next image, which counts it again: uncount it here (review
                            // finding R-2).
                            self.stats.lost_ticks -= b - a + 1;
                            *a
                        }
                        Some(StreamItem::Image { image, lost: None }) => image.to + 1,
                        Some(StreamItem::Epoch(e)) => e.to,
                        None => cursor + 1,
                    };
                    self.stats.gaps += 1;
                    self.stats.dropped_on_lag +=
                        self.held.iter().filter(|i| matches!(i, StreamItem::Epoch(_))).count() as u64;
                    self.held.clear();
                    self.lost_from = Some(first);
                    self.waiting = true;
                }
            }
        }
        let n = self.buf.len();
        for e in self.buf.drain(..) {
            self.cursor = Some(e.to);
            self.held.push_back(StreamItem::Epoch(e));
        }
        self.stats.pulled_epochs += n as u64;
        self.stats.peak_held_items = self.stats.peak_held_items.max(self.held.len() as u64);
        StreamPoll::Pulled(n)
    }

    /// The next item, in order.
    pub fn next_item(&mut self) -> Option<StreamItem> {
        self.held.pop_front()
    }

    /// `to` of the newest epoch or image taken.
    pub fn cursor(&self) -> Option<u64> {
        self.cursor
    }

    /// Whether it waits for an image.
    pub fn is_waiting(&self) -> bool {
        self.waiting
    }

    /// Items held (pulled, not yet delivered).
    pub fn held_items(&self) -> usize {
        self.held.len()
    }

    /// Bytes held by undelivered items.
    pub fn held_bytes(&self) -> u64 {
        self.held
            .iter()
            .map(|i| match i {
                StreamItem::Image { image, .. } => image.byte_size(),
                StreamItem::Epoch(e) => e.byte_size(),
            })
            .sum()
    }

    /// The counters.
    pub fn stats(&self) -> StreamStats {
        self.stats
    }
}

/// Why [`LossyReader::read_range`] returned no transition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RangeError {
    /// The range is empty (`to ≤ from`).
    Empty,
    /// E(from + 1) is no longer retained; the oldest retained epoch starts at `oldest_from`.
    NotRetained {
        /// `from` of the oldest retained epoch.
        oldest_from: u64,
    },
    /// E(to) is not published (yet); `newest_to` is the newest retained `to`, if any.
    NotPublished {
        /// The newest retained `to`.
        newest_to: Option<u64>,
    },
}

impl core::fmt::Display for RangeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "range not readable: {self:?}")
    }
}

impl std::error::Error for RangeError {}

/// A lossy reader of the log (§7.6, VXP): reads retained epochs with `get` and folds retained
/// ranges on request, between ticks. It keeps no window: a request's `Arc`s are released before
/// it returns.
#[derive(Debug)]
pub struct LossyReader {
    log: Arc<EpochLog>,
    buf: Vec<Arc<Epoch>>,
    fold: BinaryCounterFold,
}

impl LossyReader {
    /// A reader of `log`.
    pub fn new(log: Arc<EpochLog>) -> LossyReader {
        LossyReader { log, buf: Vec::new(), fold: BinaryCounterFold::new() }
    }

    /// The retained tick epoch E(`to`), if any.
    pub fn get(&self, to: u64) -> Option<Arc<Epoch>> {
        self.log.get(to)
    }

    /// The fold F(from + 1 .. to) of the retained epochs E(from + 1), …, E(to), the transition
    /// from S(from) to S(to).
    ///
    /// Panics if the retained epochs do not merge (impossible for one log).
    pub fn read_range(&mut self, from: u64, to: u64) -> Result<Arc<Epoch>, RangeError> {
        if to <= from {
            return Err(RangeError::Empty);
        }
        self.buf.clear();
        if let Err(Lagged { oldest_from }) = self.log.pull_since(from, &mut self.buf) {
            return Err(RangeError::NotRetained { oldest_from });
        }
        let newest = self.buf.last().map(|e| e.to);
        if newest.is_none_or(|n| n < to) {
            self.buf.clear();
            return Err(RangeError::NotPublished {
                newest_to: newest.or_else(|| self.log.retained().map(|r| r.1)),
            });
        }
        self.fold.clear();
        for e in self.buf.drain(..) {
            if e.to > to {
                break;
            }
            self.fold.push(e).expect("epochs of one log merge (ADR 0021 §8.6 P1)");
        }
        self.buf.clear();
        Ok(self.fold.take().expect("epochs of one log merge (ADR 0021 §8.6 P1)").expect("non-empty range"))
    }
}
