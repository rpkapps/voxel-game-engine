//! ADR 0021 §6: the epoch log (M1: no resets, rule 8).
//!
//! One bounded queue of retained tick epochs, contiguous in ticks, and one image slot, behind one
//! `std::sync::Mutex` (rule 1). The producer ([`crate::EpochProducer`]) is the only writer: it
//! publishes with `try_lock` during a tick and keeps what it cannot publish in its private
//! **stash** (rule 2). Consumers hold the lock only to clone `Arc`s; [`EpochLog::pull_since`]
//! reserves capacity before it locks, so nothing allocates or frees under the lock. Image requests
//! live in an `AtomicBool` outside the mutex (rule 1, rule 5).
//!
//! **Retention** ([`Retention`], rule 3): the queue keeps at most 64 epochs; older epochs are
//! evicted, oldest first, while it holds more than 24 MiB, but its newest W = 8 epochs are never
//! evicted for bytes. The producer's stash has the same rule with 8 MiB. Epoch bytes are list
//! lengths × record sizes plus payload bytes ([`Epoch::byte_size`]).
//!
//! **Counters** ([`LogStats`], §5 item 4, §10.1) are presentation counters: they depend on
//! consumer timing and are never part of a work meter, a hash lane, a replay or an overload input.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError};

use vx_voxel::{BrickId, BrickKey, ChunkKey, LogicalEntry};

use crate::record::{Changed, Epoch, Kept};

/// Bytes of one `retired` record, `(BrickKey, BrickId)` (§6 rule 3; ADR 0021 Context measures
/// 20 B).
pub const RETIRED_RECORD_BYTES: u64 = core::mem::size_of::<(BrickKey, BrickId)>() as u64;
/// Bytes of one `changed` record (ADR 0021 Context: 36 B).
pub const CHANGED_RECORD_BYTES: u64 = core::mem::size_of::<Changed>() as u64;
/// Bytes of one `kept` record (ADR 0021 Context: 28 B).
pub const KEPT_RECORD_BYTES: u64 = core::mem::size_of::<Kept>() as u64;
/// Bytes of one `entries` record, `(ChunkKey, LogicalEntry)` (ADR 0021 Context: 24 B).
pub const ENTRY_RECORD_BYTES: u64 = core::mem::size_of::<(ChunkKey, LogicalEntry)>() as u64;

impl Epoch {
    /// The epoch's bytes as §6 rule 3 counts them: list lengths × record sizes plus payload
    /// bytes. The producer builds its lists at exact capacity, so this is also what its lists
    /// hold. Reveals list lengths only, as `Debug` does.
    pub fn byte_size(&self) -> u64 {
        let v = &self.voxel;
        v.retired.len() as u64 * RETIRED_RECORD_BYTES
            + v.changed.len() as u64 * CHANGED_RECORD_BYTES
            + v.kept.len() as u64 * KEPT_RECORD_BYTES
            + v.entries.len() as u64 * ENTRY_RECORD_BYTES
            + v.payloads.len() as u64
    }
}

/// The retention limits of §6 rule 3 [ALLOC ADR 0021]. The queue and the stash each keep at most
/// `max_epochs` epochs; the queue evicts its oldest epochs while it holds more than `queue_bytes`
/// and the stash drops its oldest while it holds more than `stash_bytes`, but neither goes below
/// its newest `min_window` epochs for bytes.
///
/// [`Retention::M1`] is the ADR's value (64 epochs; 24 + 8 MiB; W = 8). ADR 0021 §12 item 5 calls
/// these defaults; tests and the model's scaled runs use smaller values through
/// [`EpochLog::with_retention`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Retention {
    /// The most epochs the queue (and, separately, the stash) holds: 64.
    pub max_epochs: usize,
    /// The queue's byte budget: 24 MiB.
    pub queue_bytes: u64,
    /// The stash's byte budget: 8 MiB.
    pub stash_bytes: u64,
    /// W: the newest epochs never evicted or dropped for bytes: 8.
    pub min_window: usize,
}

impl Retention {
    /// ADR 0021 §6 rule 3: 64 epochs; 24 MiB queue; 8 MiB stash; W = 8.
    pub const M1: Retention =
        Retention { max_epochs: 64, queue_bytes: 24 << 20, stash_bytes: 8 << 20, min_window: 8 };

    /// Panics unless `1 ≤ min_window ≤ max_epochs` and `stash_bytes ≤ queue_bytes` (the ADR's
    /// split, 8 ≤ 24 MiB). Neither keeps a waiting image's continuation in the queue: at T9 the
    /// stash (up to `max_epochs` epochs, or its newest W whatever their bytes) is appended with
    /// the new epoch, one more than the stash's bound, and eviction can take the continuation;
    /// the producer then drops the image and sets the request flag again (§6 rule 5; review
    /// finding R-1).
    pub fn check(&self) {
        assert!(
            self.min_window >= 1 && self.min_window <= self.max_epochs,
            "Retention: need 1 <= min_window <= max_epochs ({self:?})"
        );
        assert!(
            self.stash_bytes <= self.queue_bytes,
            "Retention: need stash_bytes <= queue_bytes ({self:?})"
        );
    }
}

impl Default for Retention {
    fn default() -> Self {
        Retention::M1
    }
}

/// `pull_since` found the consumer past retention: the oldest retained epoch starts after the
/// consumer's tick (§6 rule 6). Atomic consumers restart from an image (C6).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Lagged {
    /// `from` of the oldest retained epoch.
    pub oldest_from: u64,
}

impl core::fmt::Display for Lagged {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "lagged: the oldest retained epoch starts at tick {}", self.oldest_from)
    }
}

impl std::error::Error for Lagged {}

/// The log's presentation counters (§5 item 4, §10.1): plain `u64` fields, a snapshot taken under
/// the lock. Never part of a work meter, a hash lane, a replay or an overload input.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct LogStats {
    /// Epochs in the queue now.
    pub queue_epochs: u64,
    /// Bytes in the queue now ([`Epoch::byte_size`]).
    pub queue_bytes: u64,
    /// Most epochs the queue held after a publish (after eviction).
    pub queue_peak_epochs: u64,
    /// Most bytes the queue held after a publish (after eviction).
    pub queue_peak_bytes: u64,
    /// Epochs appended to the queue (from the producer's stash, which every new epoch passes).
    pub epochs_appended: u64,
    /// Epochs evicted because the queue held more than `max_epochs` (the count binds).
    pub evicted_by_count: u64,
    /// Epochs evicted because the queue held more than `queue_bytes` (the bytes bind).
    pub evicted_by_bytes: u64,
    /// Epochs removed by gap clears (a stash drop left a gap; §6 rule 3).
    pub cleared_by_gap: u64,
    /// Images put in the slot (I(tick0) included).
    pub slot_puts: u64,
    /// Slot images dropped because the queue no longer continued them.
    pub slot_drops: u64,
    /// `pull_since` calls.
    pub pulls: u64,
    /// `Arc`s handed out by `pull_since`.
    pub pulled_epochs: u64,
    /// `pull_since` calls that returned [`Lagged`].
    pub lagged: u64,
    /// `get` calls.
    pub gets: u64,
    /// `get` calls that found no retained epoch.
    pub get_misses: u64,
    /// `image` calls that returned the slot's image.
    pub image_hits: u64,
    /// `image` calls that returned none.
    pub image_misses: u64,
    /// `request_image` calls.
    pub image_requests: u64,
}

/// State behind the mutex (crate-internal; the producer mutates it, consumers clone `Arc`s).
pub(crate) struct LogInner {
    /// Retained tick epochs, contiguous in ticks; capacity `2 · max_epochs + 1`, reserved at
    /// construction (a stash of up to `max_epochs + 1` epochs lands on a full queue before
    /// eviction), so pushes never reallocate.
    pub(crate) queue: VecDeque<Arc<Epoch>>,
    pub(crate) queue_bytes: u64,
    /// The image slot.
    pub(crate) slot: Option<Arc<Epoch>>,
    pub(crate) stats: LogStats,
}

impl LogInner {
    /// §6 rule 5: the queue continues the slot's image iff the queue is empty (only until the
    /// first tick epoch reaches it) or its oldest `from` is at most the image's `to`.
    pub(crate) fn slot_continued(&self) -> bool {
        match (&self.slot, self.queue.front()) {
            (None, _) => false,
            (Some(_), None) => true,
            (Some(s), Some(f)) => f.from.expect("the queue holds tick epochs") <= s.to,
        }
    }
}

/// The epoch log (§6). Shared by its producer and its consumers through `Arc`; see the module
/// documentation.
pub struct EpochLog {
    retention: Retention,
    pub(crate) inner: Mutex<LogInner>,
    /// Image requests (rule 1: an `AtomicBool` outside the mutex).
    pub(crate) image_requested: AtomicBool,
    image_requests: AtomicU64,
    /// Set by the first producer; a second one panics (the producer is the only writer).
    pub(crate) has_producer: AtomicBool,
}

impl core::fmt::Debug for EpochLog {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("EpochLog")
            .field("retention", &self.retention)
            .field("image_requested", &self.image_requested.load(Ordering::SeqCst))
            .finish_non_exhaustive()
    }
}

/// Takes the lock, using a poisoned lock as is (§6 rule 2: the queue holds only `Arc`s and no
/// step can leave it half-changed).
pub(crate) fn lock(m: &Mutex<LogInner>) -> MutexGuard<'_, LogInner> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `try_lock`, using a poisoned lock as is; `None` if another thread holds it.
pub(crate) fn try_lock(m: &Mutex<LogInner>) -> Option<MutexGuard<'_, LogInner>> {
    match m.try_lock() {
        Ok(g) => Some(g),
        Err(TryLockError::Poisoned(p)) => Some(p.into_inner()),
        Err(TryLockError::WouldBlock) => None,
    }
}

/// The log's lock, held by [`EpochLog::hold_lock`] until dropped. Exposes nothing.
pub struct LogLockHold<'a> {
    _guard: MutexGuard<'a, LogInner>,
}

impl core::fmt::Debug for LogLockHold<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("LogLockHold")
    }
}

impl EpochLog {
    /// A log with ADR 0021's retention ([`Retention::M1`]), shared through `Arc`. It holds no
    /// epoch and no image until a producer is created on it ([`crate::EpochProducer::new`]).
    #[allow(clippy::new_ret_no_self)]
    pub fn new() -> Arc<EpochLog> {
        EpochLog::with_retention(Retention::M1)
    }

    /// A log with other retention limits (tests, scaled runs). Panics if
    /// [`Retention::check`] fails.
    pub fn with_retention(retention: Retention) -> Arc<EpochLog> {
        retention.check();
        Arc::new(EpochLog {
            retention,
            inner: Mutex::new(LogInner {
                queue: VecDeque::with_capacity(2 * retention.max_epochs + 1),
                queue_bytes: 0,
                slot: None,
                stats: LogStats::default(),
            }),
            image_requested: AtomicBool::new(false),
            image_requests: AtomicU64::new(0),
            has_producer: AtomicBool::new(false),
        })
    }

    /// The retention limits.
    pub fn retention(&self) -> Retention {
        self.retention
    }

    /// Appends, in order, every retained epoch with `to > last_to` (§6 rule 6). If the oldest
    /// retained epoch's `from` is greater than `last_to`, appends nothing and returns
    /// [`Lagged`]. An empty queue, or one whose newest `to` is at most `last_to`, appends
    /// nothing and returns `Ok`.
    ///
    /// Reserves room for `max_epochs` more `Arc`s before it takes the lock, so the lock is held
    /// only to clone `Arc`s (rule 1); a caller that clears `out` between pulls allocates only on
    /// its first pull.
    pub fn pull_since(&self, last_to: u64, out: &mut Vec<Arc<Epoch>>) -> Result<(), Lagged> {
        out.reserve(self.retention.max_epochs);
        let mut g = lock(&self.inner);
        g.stats.pulls += 1;
        let (oldest_from, oldest_to, newest_to) = match (g.queue.front(), g.queue.back()) {
            (Some(f), Some(b)) => (f.from.expect("the queue holds tick epochs"), f.to, b.to),
            _ => return Ok(()),
        };
        if newest_to <= last_to {
            return Ok(());
        }
        if oldest_from > last_to {
            g.stats.lagged += 1;
            return Err(Lagged { oldest_from });
        }
        // Contiguous tick epochs: queue[i].to = oldest_to + i, and oldest_to - 1 <= last_to.
        let start = (last_to + 1 - oldest_to) as usize;
        let n = g.queue.len() - start;
        out.extend(g.queue.range(start..).cloned());
        g.stats.pulled_epochs += n as u64;
        Ok(())
    }

    /// The retained epoch with this `to`, if any (§6 rule 6).
    pub fn get(&self, to: u64) -> Option<Arc<Epoch>> {
        let mut g = lock(&self.inner);
        g.stats.gets += 1;
        let oldest_to = g.queue.front().map(|f| f.to);
        let found = match oldest_to {
            Some(o) if to >= o => g.queue.get((to - o) as usize).cloned(),
            _ => None,
        };
        if found.is_none() {
            g.stats.get_misses += 1;
        }
        found
    }

    /// The slot's image while the queue continues it (an empty queue continues it; §6 rules 5
    /// and 6), else `None`.
    pub fn image(&self) -> Option<Arc<Epoch>> {
        let mut g = lock(&self.inner);
        let img = if g.slot_continued() { g.slot.clone() } else { None };
        if img.is_some() {
            g.stats.image_hits += 1;
        } else {
            g.stats.image_misses += 1;
        }
        img
    }

    /// Requests an image (§6 rule 5): sets the flag; the next `finish_tick`, `flush` or `settle`
    /// that finds the producer's stash empty serves it, also while no tick runs.
    pub fn request_image(&self) {
        self.image_requests.fetch_add(1, Ordering::Relaxed);
        self.image_requested.store(true, Ordering::SeqCst);
    }

    /// Whether an image request is pending (the flag).
    pub fn image_requested(&self) -> bool {
        self.image_requested.load(Ordering::SeqCst)
    }

    /// `(oldest from, newest to)` of the retained epochs, or `None` while the queue is empty.
    /// Ticks only (VXP reports the oldest retained tick, §6 rule 7).
    pub fn retained(&self) -> Option<(u64, u64)> {
        let g = lock(&self.inner);
        match (g.queue.front(), g.queue.back()) {
            (Some(f), Some(b)) => Some((f.from.expect("the queue holds tick epochs"), b.to)),
            _ => None,
        }
    }

    /// The tick of the slot's image if the queue continues it (what [`EpochLog::image`] would
    /// return), without counting a hit or a miss.
    pub fn slot_tick(&self) -> Option<u64> {
        let g = lock(&self.inner);
        if g.slot_continued() { g.slot.as_ref().map(|s| s.to) } else { None }
    }

    /// The presentation counters (§5 item 4).
    pub fn stats(&self) -> LogStats {
        let g = lock(&self.inner);
        let mut s = g.stats;
        s.queue_epochs = g.queue.len() as u64;
        s.queue_bytes = g.queue_bytes;
        s.image_requests = self.image_requests.load(Ordering::Relaxed);
        s
    }

    /// Takes the log's lock and holds it until the returned guard is dropped, as a consumer that
    /// is preempted while it clones `Arc`s would. For tests, benchmarks and stall scripts
    /// (V13, V18, B-EPOCH-1); no consumer needs it. While it is held the producer stashes
    /// (`publish`, `flush`) and `settle` waits; other consumers wait.
    pub fn hold_lock(&self) -> LogLockHold<'_> {
        LogLockHold { _guard: lock(&self.inner) }
    }
}
