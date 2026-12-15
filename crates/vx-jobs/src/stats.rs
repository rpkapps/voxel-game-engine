//! Diagnostic counters. They depend on thread timing and must never feed simulation state.

use std::sync::atomic::{AtomicU64, Ordering};

/// Snapshot of a [`JobSystem`](crate::JobSystem)'s diagnostic counters.
///
/// All values except `*_launched`/`*_spawned` depend on thread timing. Use them for profiling and
/// budget monitoring only, never as simulation input (AGENTS.md rule 4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct JobStats {
    /// Fork-join calls that were published to the workers.
    pub parallel_calls: u64,
    /// Fork-join calls that ran entirely on the caller (no workers, or a single chunk).
    pub inline_calls: u64,
    /// Chunks of published calls that the calling thread ran itself.
    pub chunks_by_callers: u64,
    /// Chunks of published calls that worker threads ran.
    pub chunks_by_workers: u64,
    /// Fixed-latency jobs launched.
    pub fixed_launched: u64,
    /// [`Due::take_at`](crate::Due::take_at) calls that blocked on a job still running elsewhere.
    pub fixed_waited: u64,
    /// [`Due::take_at`](crate::Due::take_at) calls that found the job not started and ran it
    /// themselves.
    pub fixed_run_by_taker: u64,
    /// Low-priority background jobs spawned.
    pub background_spawned: u64,
    /// [`Background::wait`](crate::Background::wait) calls that ran a not-yet-started job
    /// themselves.
    pub background_run_by_waiter: u64,
    /// Queued jobs that were cancelled because their handle was dropped before they started.
    pub cancelled: u64,
    /// Times a worker blocked in the kernel after its spin budget ran out.
    pub worker_parks: u64,
}

/// Live counters shared by the pool and the job handles.
#[derive(Debug, Default)]
pub(crate) struct Counters {
    pub(crate) parallel_calls: AtomicU64,
    pub(crate) inline_calls: AtomicU64,
    pub(crate) chunks_by_callers: AtomicU64,
    pub(crate) chunks_by_workers: AtomicU64,
    pub(crate) fixed_launched: AtomicU64,
    pub(crate) fixed_waited: AtomicU64,
    pub(crate) fixed_run_by_taker: AtomicU64,
    pub(crate) background_spawned: AtomicU64,
    pub(crate) background_run_by_waiter: AtomicU64,
    pub(crate) cancelled: AtomicU64,
    pub(crate) worker_parks: AtomicU64,
}

/// Adds `n` to a counter. Relaxed: the counters order nothing.
pub(crate) fn add(counter: &AtomicU64, n: u64) {
    counter.fetch_add(n, Ordering::Relaxed);
}

impl Counters {
    pub(crate) fn snapshot(&self) -> JobStats {
        let get = |c: &AtomicU64| c.load(Ordering::Relaxed);
        JobStats {
            parallel_calls: get(&self.parallel_calls),
            inline_calls: get(&self.inline_calls),
            chunks_by_callers: get(&self.chunks_by_callers),
            chunks_by_workers: get(&self.chunks_by_workers),
            fixed_launched: get(&self.fixed_launched),
            fixed_waited: get(&self.fixed_waited),
            fixed_run_by_taker: get(&self.fixed_run_by_taker),
            background_spawned: get(&self.background_spawned),
            background_run_by_waiter: get(&self.background_run_by_waiter),
            cancelled: get(&self.cancelled),
            worker_parks: get(&self.worker_parks),
        }
    }
}
