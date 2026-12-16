//! The worker pool and the public [`JobSystem`] API.

use std::cmp::Ordering as CmpOrdering;
use std::collections::{BinaryHeap, VecDeque};
use std::fmt;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::{self, JoinHandle};

use crate::config::{Chunking, JobConfig, Spin};
use crate::fixed::{Background, Due, QueuedJob, Slot};
use crate::raw::{self, Batch, Context, Payload};
use crate::reduce::{self, REDUCE_BLOCK_LEN};
use crate::spin::spin_until;
use crate::stats::{Counters, JobStats, add};

/// `map_reduce_ordered` maps into a temporary vector first (then reduces on the caller) when it
/// has fewer than this many reduction blocks per thread; otherwise every scheduling group maps and
/// reduces its own blocks. Both paths produce bit-identical results; this only affects speed.
const TWO_PHASE_BLOCKS_PER_THREAD: usize = 4;

/// Worker count that leaves one core for the calling (simulation) thread and one for the audio
/// thread and the OS: `available_parallelism - 2`, at least 0 (report 06 section 6.3).
pub fn recommended_workers() -> usize {
    thread::available_parallelism().map_or(1, |n| n.get()).saturating_sub(2)
}

/// A deterministic job system: a fixed set of worker threads plus the calling thread.
///
/// See the crate documentation for the determinism contract. All methods take `&self`; a
/// `JobSystem` can be shared between threads (it is `Sync`), and parallel calls may be nested
/// inside jobs.
pub struct JobSystem {
    shared: Arc<Shared>,
    threads: Vec<JoinHandle<()>>,
    config: JobConfig,
}

/// State shared by the handle and the worker threads.
struct Shared {
    state: Mutex<State>,
    /// Workers block here when idle.
    wake: Condvar,
    /// Incremented (under the state lock) whenever work is published or shutdown starts.
    /// Idle workers spin on it without taking the lock.
    epoch: AtomicU64,
    workers: usize,
    spin: Spin,
    fuzz: Option<u64>,
    fuzz_calls: AtomicU64,
    counters: Arc<Counters>,
}

struct State {
    /// Published fork-join calls, oldest first. Workers help the newest one with unclaimed chunks
    /// (most likely a nested call that an older chunk waits for).
    batches: Vec<Arc<Batch>>,
    /// Fixed-latency jobs, earliest due tick first, then launch order.
    fixed: BinaryHeap<FixedEntry>,
    /// Low-priority jobs, first in first out.
    background: VecDeque<Arc<dyn QueuedJob>>,
    /// Workers currently running a background job, and the cap on that number.
    bg_running: usize,
    bg_limit: usize,
    /// Workers blocked on `wake`.
    sleepers: usize,
    shutdown: bool,
    next_seq: u64,
}

struct FixedEntry {
    due: u64,
    seq: u64,
    job: Arc<dyn QueuedJob>,
}

impl PartialEq for FixedEntry {
    fn eq(&self, other: &Self) -> bool {
        (self.due, self.seq) == (other.due, other.seq)
    }
}
impl Eq for FixedEntry {}
impl PartialOrd for FixedEntry {
    fn partial_cmp(&self, other: &Self) -> Option<CmpOrdering> {
        Some(self.cmp(other))
    }
}
impl Ord for FixedEntry {
    /// Reversed, so the max-heap pops the earliest `(due, seq)` first.
    fn cmp(&self, other: &Self) -> CmpOrdering {
        (other.due, other.seq).cmp(&(self.due, self.seq))
    }
}

enum Work {
    Batch(Arc<Batch>),
    Job(Arc<dyn QueuedJob>),
}

enum QueueKind {
    Fixed(u64),
    Low,
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        // No user code runs while the lock is held, so poisoning cannot happen; be robust anyway.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Must be called with the state lock held (all epoch changes are serialised by it).
    fn bump_epoch(&self) {
        self.epoch.fetch_add(1, Ordering::Release);
    }

    fn push_job(&self, kind: QueueKind, job: Arc<dyn QueuedJob>) {
        let mut st = self.lock();
        let seq = st.next_seq;
        st.next_seq += 1;
        match kind {
            QueueKind::Fixed(due) => st.fixed.push(FixedEntry { due, seq, job }),
            QueueKind::Low => st.background.push_back(job),
        }
        self.bump_epoch();
        let notify = st.sleepers > 0 && st.bg_running < st.bg_limit;
        drop(st);
        if notify {
            self.wake.notify_one();
        }
    }
}

impl State {
    /// Drops published batches that have no unclaimed chunks left: no thread can claim from them
    /// any more, so nobody needs to find them. Their owners and helpers hold their own `Arc`s.
    /// No user code runs here (an owner takes its panic payload before releasing its `Arc`).
    fn prune_batches(&mut self) {
        self.batches.retain(|b| b.unclaimed() > 0);
    }

    /// Takes the next piece of work, highest priority first. The flag reports whether other work
    /// was left behind, in which case the worker must scan again after this piece.
    fn find_work(&mut self, wake: &Condvar) -> (Option<Work>, bool) {
        self.prune_batches();
        let background_waiting = !self.fixed.is_empty() || !self.background.is_empty();
        if let Some(batch) = self.batches.last() {
            // Chain wake-ups: each woken worker wakes the next one while work remains, so the
            // publishing thread pays for at most one wake-up.
            if batch.unclaimed() > 1 && self.sleepers > 0 {
                wake.notify_one();
            }
            let more = self.batches.len() > 1 || background_waiting;
            return (Some(Work::Batch(Arc::clone(batch))), more);
        }
        if self.bg_running < self.bg_limit {
            let job = match self.fixed.pop() {
                Some(entry) => Some(entry.job),
                None => self.background.pop_front(),
            };
            if let Some(job) = job {
                self.bg_running += 1;
                return (Some(Work::Job(job)), true);
            }
        }
        (None, false)
    }
}

impl Context for Shared {
    fn parallel(&self) -> bool {
        self.workers > 0
    }

    fn spin(&self) -> Spin {
        self.spin
    }

    fn fuzz_seed(&self) -> Option<u64> {
        let seed = self.fuzz?;
        let call = self.fuzz_calls.fetch_add(1, Ordering::Relaxed);
        Some(seed ^ call.wrapping_mul(0xD6E8_FEB8_6659_FD93))
    }

    fn publish(&self, batch: &Arc<Batch>) {
        let mut st = self.lock();
        st.prune_batches();
        st.batches.push(Arc::clone(batch));
        self.bump_epoch();
        let notify = st.sleepers > 0;
        drop(st);
        if notify {
            self.wake.notify_one();
        }
    }

    fn note_inline(&self) {
        add(&self.counters.inline_calls, 1);
    }

    fn note_parallel(&self, chunks: usize) {
        add(&self.counters.parallel_calls, 1);
        add(&self.counters.chunks_by_callers, chunks as u64);
    }
}

fn worker_main(shared: Arc<Shared>) {
    let mut st = shared.lock();
    loop {
        if st.shutdown {
            return;
        }
        // Read under the lock: any work published after this scan bumps the epoch past `seen`.
        let seen = shared.epoch.load(Ordering::Relaxed);
        let (work, more) = st.find_work(&shared.wake);
        match work {
            Some(Work::Batch(batch)) => {
                drop(st);
                let ran = batch.help();
                add(&shared.counters.chunks_by_workers, ran as u64);
                drop(batch);
                // Nothing else was waiting at the scan and nothing was published since: skip
                // the rescan (one lock acquisition less per call and worker) and go idle.
                st = if more || shared.epoch.load(Ordering::Acquire) != seen {
                    shared.lock()
                } else {
                    shared.idle(seen)
                };
            }
            Some(Work::Job(job)) => {
                drop(st);
                job.run_queued();
                // Dropped before re-locking: if the handle is gone, this is the last reference
                // and drops the result, whose destructor is user code. A panicking destructor
                // must not kill the worker (and leak its background slot); neither may a
                // panicking destructor of that panic's payload.
                if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(move || drop(job))) {
                    raw::drop_payload(payload);
                }
                st = shared.lock();
                st.bg_running -= 1;
            }
            None => {
                drop(st);
                st = shared.idle(seen);
            }
        }
    }
}

impl Shared {
    /// Waits (spin, then block) until the epoch moves past `seen`, i.e. until something was
    /// published after the scan that found nothing, or shutdown starts. Returns with the lock held.
    fn idle(&self, seen: u64) -> MutexGuard<'_, State> {
        let woken = spin_until(self.spin, || self.epoch.load(Ordering::Acquire) != seen);
        let mut st = self.lock();
        if !woken {
            while !st.shutdown && self.epoch.load(Ordering::Relaxed) == seen {
                st.sleepers += 1;
                add(&self.counters.worker_parks, 1);
                st = self.wake.wait(st).unwrap_or_else(PoisonError::into_inner);
                st.sleepers -= 1;
            }
        }
        st
    }
}

/// Re-raises a caught panic on the calling thread.
fn resume<T>(result: Result<T, Payload>) -> T {
    match result {
        Ok(value) => value,
        Err(payload) => panic::resume_unwind(payload),
    }
}

impl JobSystem {
    /// Creates a job system with `workers` worker threads and the default configuration.
    /// `workers = 0` runs everything inline on the calling thread.
    ///
    /// # Panics
    ///
    /// Panics if [`JobSystem::try_with_config`] fails (the operating system refuses to create a
    /// thread, or the worker count is too large to allocate).
    pub fn new(workers: usize) -> Self {
        Self::with_config(JobConfig::new(workers))
    }

    /// Creates a job system from a full configuration.
    ///
    /// # Panics
    ///
    /// Panics if [`JobSystem::try_with_config`] fails (the operating system refuses to create a
    /// thread, or the worker count is too large to allocate).
    pub fn with_config(config: JobConfig) -> Self {
        match Self::try_with_config(config) {
            Ok(jobs) => jobs,
            Err(err) => panic!("vx-jobs: failed to start the worker threads: {err}"),
        }
    }

    /// Creates a job system, returning the error if a worker thread cannot be spawned (threads
    /// already started are shut down and joined first) or if the handle table for `workers`
    /// threads cannot be allocated (`io::ErrorKind::OutOfMemory`, e.g. for absurd worker counts).
    pub fn try_with_config(config: JobConfig) -> io::Result<Self> {
        // Reserved fallibly: `Vec::with_capacity` would panic on capacity overflow, or abort the
        // process when the allocation fails, instead of returning the error.
        let mut threads = Vec::new();
        threads
            .try_reserve_exact(config.workers)
            .map_err(|err| io::Error::new(io::ErrorKind::OutOfMemory, err))?;
        let shared = Arc::new(Shared {
            state: Mutex::new(State {
                batches: Vec::new(),
                fixed: BinaryHeap::new(),
                background: VecDeque::new(),
                bg_running: 0,
                bg_limit: config.background_threads.min(config.workers),
                sleepers: 0,
                shutdown: false,
                next_seq: 0,
            }),
            wake: Condvar::new(),
            epoch: AtomicU64::new(0),
            workers: config.workers,
            spin: config.spin,
            fuzz: config.schedule_fuzz,
            fuzz_calls: AtomicU64::new(0),
            counters: Arc::new(Counters::default()),
        });
        let mut jobs = JobSystem { shared, threads, config };
        for index in 0..jobs.config.workers {
            let shared = Arc::clone(&jobs.shared);
            // On error, dropping `jobs` shuts down and joins the threads started so far.
            let handle =
                thread::Builder::new().name(format!("vx-job-{index}")).spawn(move || worker_main(shared))?;
            jobs.threads.push(handle);
        }
        Ok(jobs)
    }

    /// Number of worker threads (the calling thread participates in addition).
    pub fn workers(&self) -> usize {
        self.config.workers
    }

    /// The configuration this job system was created with.
    pub fn config(&self) -> &JobConfig {
        &self.config
    }

    /// Snapshot of the diagnostic counters (timing-dependent; never simulation input).
    pub fn stats(&self) -> JobStats {
        self.shared.counters.snapshot()
    }

    /// Calls `f` on every item, in parallel, and returns the results in item order.
    ///
    /// `f` may borrow from the caller's stack. Each item is passed to `f` exactly once (unless
    /// `f` panics). The calling thread works on the items too and returns when all are done.
    ///
    /// # Panics
    ///
    /// Re-raises a panic of `f` after all running calls finished: the one of the lowest-index item
    /// that panicked (items after it may have been skipped). Results already produced are dropped.
    pub fn for_each_ordered<I, R, F>(&self, items: &[I], f: F) -> Vec<R>
    where
        I: Sync,
        R: Send,
        F: Fn(&I) -> R + Sync,
    {
        self.for_each_ordered_with(items, Chunking::Auto, |_, item| f(item))
    }

    /// [`JobSystem::for_each_ordered`] with explicit chunking; `f` also receives the item index.
    pub fn for_each_ordered_with<I, R, F>(&self, items: &[I], chunking: Chunking, f: F) -> Vec<R>
    where
        I: Sync,
        R: Send,
        F: Fn(usize, &I) -> R + Sync,
    {
        self.map_indices(items.len(), chunking, |i| f(i, &items[i]))
    }

    /// Calls `f(i)` for every `i in 0..count`, in parallel, and returns the results in index
    /// order. Same guarantees as [`JobSystem::for_each_ordered`].
    pub fn map_indices<R, F>(&self, count: usize, chunking: Chunking, f: F) -> Vec<R>
    where
        R: Send,
        F: Fn(usize) -> R + Sync,
    {
        resume(raw::ordered_map(&*self.shared, count, chunking.chunk_len(count), &f))
    }

    /// Calls `f` on every item, in parallel, with exclusive access to the item.
    ///
    /// # Panics
    ///
    /// Re-raises a panic of `f` (lowest-index panicking item) after all running calls finished.
    /// Which other items were already modified is unspecified.
    pub fn for_each_mut<T, F>(&self, items: &mut [T], f: F)
    where
        T: Send,
        F: Fn(&mut T) + Sync,
    {
        self.for_each_mut_with(items, Chunking::Auto, |_, item| f(item));
    }

    /// [`JobSystem::for_each_mut`] with explicit chunking; `f` also receives the item index.
    pub fn for_each_mut_with<T, F>(&self, items: &mut [T], chunking: Chunking, f: F)
    where
        T: Send,
        F: Fn(usize, &mut T) + Sync,
    {
        let chunk_len = chunking.chunk_len(items.len());
        self.for_each_chunk_mut(items, chunk_len, |start, chunk| {
            for (k, item) in chunk.iter_mut().enumerate() {
                f(start + k, item);
            }
        });
    }

    /// Splits `items` into consecutive chunks of `chunk_len` items (the last may be shorter; `0`
    /// acts as `1`) and calls `f(start, chunk)` once per chunk, in parallel. `start` is the index
    /// of the chunk's first item. The chunk boundaries depend only on `items.len()` and
    /// `chunk_len`.
    ///
    /// # Panics
    ///
    /// Re-raises a panic of `f` (lowest-index panicking chunk) after all running calls finished.
    pub fn for_each_chunk_mut<T, F>(&self, items: &mut [T], chunk_len: usize, f: F)
    where
        T: Send,
        F: Fn(usize, &mut [T]) + Sync,
    {
        resume(raw::chunks_mut(&*self.shared, items, chunk_len, &f));
    }

    /// Maps every item and combines the mapped values in a fixed order that depends only on
    /// `items.len()`, so the result is bit-identical for any worker count, chunking and schedule
    /// (also for floating-point `combine`).
    ///
    /// The order is defined in [`REDUCE_BLOCK_LEN`]'s module: consecutive blocks of
    /// `REDUCE_BLOCK_LEN` values are folded left to right starting from their first value, and
    /// the block values are combined by a left-aligned pairwise tree. `identity` is called only
    /// when `items` is empty; it is never mixed into non-empty reductions.
    ///
    /// # Panics
    ///
    /// Re-raises a panic of `map` or `combine` after all running calls finished. If only `map`
    /// panics, the propagated panic is that of the lowest-index panicking item; if `combine`
    /// panics, which of several panics is propagated is unspecified.
    pub fn map_reduce_ordered<I, R, M, C>(
        &self,
        items: &[I],
        map: M,
        identity: impl FnOnce() -> R,
        combine: C,
    ) -> R
    where
        I: Sync,
        R: Send,
        M: Fn(&I) -> R + Sync,
        C: Fn(R, R) -> R + Sync,
    {
        self.map_reduce_ordered_with(items, Chunking::Auto, |_, item| map(item), identity, combine)
    }

    /// [`JobSystem::map_reduce_ordered`] with explicit chunking; `map` also receives the item
    /// index. The chunking only affects scheduling: groups are rounded to a power-of-two number
    /// of reduction blocks, so a `Chunking::Len` below [`REDUCE_BLOCK_LEN`] acts as one block,
    /// except for small inputs, which are mapped with the requested chunking and reduced on the
    /// calling thread.
    pub fn map_reduce_ordered_with<I, R, M, C>(
        &self,
        items: &[I],
        chunking: Chunking,
        map: M,
        identity: impl FnOnce() -> R,
        combine: C,
    ) -> R
    where
        I: Sync,
        R: Send,
        M: Fn(usize, &I) -> R + Sync,
        C: Fn(R, R) -> R + Sync,
    {
        let n = items.len();
        let blocks = n.div_ceil(REDUCE_BLOCK_LEN);
        let threads = self.config.workers + 1;
        let reduced = if self.config.workers > 0 && blocks < TWO_PHASE_BLOCKS_PER_THREAD * threads {
            // Few blocks: parallelise the maps item by item, reduce on the caller.
            let mapped = self.map_indices(n, chunking, |i| map(i, &items[i]));
            reduce::reduce_values(mapped, &combine)
        } else {
            let group_len = reduce::group_blocks(blocks, chunking) * REDUCE_BLOCK_LEN;
            let groups = n.div_ceil(group_len);
            let partials = self.map_indices(groups, Chunking::Len(1), |g| {
                let start = g * group_len;
                let group = &items[start..start.saturating_add(group_len).min(n)];
                // `start < n`, so the group is non-empty and yields `Some`. Group starts are
                // multiples of a power-of-two number of blocks: each group is one subtree.
                reduce::reduce_blocks(
                    group.len(),
                    |s, e| reduce::fold_mapped(&group[s..e], start + s, &map, &combine),
                    &combine,
                )
            });
            reduce::tree(partials.into_iter().flatten(), &combine)
        };
        match reduced {
            Some(value) => value,
            None => identity(),
        }
    }

    /// Launches a fixed-latency job whose result becomes visible at tick `due` (report 06 N2).
    ///
    /// The job runs on a worker when one is free (fork-join work first, then fixed jobs by
    /// earliest `due`, then low-priority jobs). [`Due::take_at`] returns the result at the first
    /// `now >= due`, waiting for the job or running it on the caller if nobody has started it.
    /// With `workers = 0` the job runs inline, now; its panic (if any) is re-raised by `take_at`.
    pub fn launch_fixed<R, F>(&self, due: u64, f: F) -> Due<R>
    where
        R: Send + 'static,
        F: FnOnce() -> R + Send + 'static,
    {
        add(&self.shared.counters.fixed_launched, 1);
        let slot = self.submit(QueueKind::Fixed(due), f);
        Due::new(due, slot, Arc::clone(&self.shared.counters))
    }

    /// Spawns a low-priority background job (streaming-style work). Workers run these only when
    /// no fork-join or fixed-latency work is waiting, in spawn order. With `workers = 0` the job
    /// runs inline, now.
    pub fn spawn_background<R, F>(&self, f: F) -> Background<R>
    where
        R: Send + 'static,
        F: FnOnce() -> R + Send + 'static,
    {
        add(&self.shared.counters.background_spawned, 1);
        let slot = self.submit(QueueKind::Low, f);
        Background::new(slot, Arc::clone(&self.shared.counters))
    }

    /// Runs `f` inline (no workers) or queues it for the workers. With no worker allowed to run
    /// background jobs the queue would never drain, so the job is not queued at all: its handle
    /// runs it when the result is taken.
    fn submit<R, F>(&self, kind: QueueKind, f: F) -> Arc<Slot<R>>
    where
        R: Send + 'static,
        F: FnOnce() -> R + Send + 'static,
    {
        if self.config.workers == 0 {
            return Slot::finished(panic::catch_unwind(AssertUnwindSafe(f)));
        }
        let slot = Slot::pending(Box::new(f));
        if self.config.background_threads.min(self.config.workers) > 0 {
            self.shared.push_job(kind, Arc::clone(&slot) as Arc<dyn QueuedJob>);
        }
        slot
    }
}

impl Drop for JobSystem {
    /// Stops the workers and joins them. Jobs that are running finish first; queued jobs that
    /// have not started stay with their handles (taking the result runs them on the taker), and
    /// queued jobs whose handles were dropped or detached are discarded.
    fn drop(&mut self) {
        {
            let mut st = self.shared.lock();
            st.shutdown = true;
            self.shared.bump_epoch();
        }
        self.shared.wake.notify_all();
        let me = thread::current().id();
        for handle in self.threads.drain(..) {
            // Dropped from inside one of our own jobs: that worker exits after the job returns.
            if handle.thread().id() == me {
                continue;
            }
            // Workers catch every job panic, so a join error would be an internal bug; there is
            // nothing useful to do with it in a destructor.
            let _ = handle.join();
        }
    }
}

impl fmt::Debug for JobSystem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("JobSystem")
            .field("config", &self.config)
            .field("threads", &self.threads.len())
            .finish()
    }
}
