//! Fixed-latency jobs ([`Due`]) and low-priority background jobs ([`Background`]).
//!
//! Both are a shared [`Slot`] holding the job's state, referenced by the handle and (while queued)
//! by the pool's queue. Whoever gets to a pending job first runs it: a worker, or the thread that
//! needs the result (take/wait). So a result is never waited for while nobody runs its job, even
//! with every worker busy or after the [`JobSystem`](crate::JobSystem) was dropped.

use std::fmt;
use std::mem;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;

use crate::stats::{Counters, add};

/// A boxed job closure.
pub(crate) type JobBox<R> = Box<dyn FnOnce() -> R + Send + 'static>;

/// A queued job as the pool sees it.
pub(crate) trait QueuedJob: Send + Sync {
    /// Runs the job if nobody started it yet (otherwise does nothing).
    fn run_queued(&self);
}

enum SlotState<R> {
    /// Not started; the closure waits here.
    Pending(JobBox<R>),
    /// A worker is running it.
    Running,
    /// Finished; the result (or the caught panic) waits here.
    Done(thread::Result<R>),
    /// The handle took the closure or the result, or cancelled the job.
    Empty,
}

pub(crate) struct Slot<R> {
    state: Mutex<SlotState<R>>,
    finished: Condvar,
}

/// What a blocking take found.
enum Take<R> {
    /// The finished result; `true` if the taker had to wait for a running job.
    Value(thread::Result<R>, bool),
    /// The job had not started: the taker runs it.
    Run(JobBox<R>),
}

impl<R> Slot<R> {
    pub(crate) fn pending(job: JobBox<R>) -> Arc<Self> {
        Arc::new(Slot { state: Mutex::new(SlotState::Pending(job)), finished: Condvar::new() })
    }

    pub(crate) fn finished(result: thread::Result<R>) -> Arc<Self> {
        Arc::new(Slot { state: Mutex::new(SlotState::Done(result)), finished: Condvar::new() })
    }

    fn lock(&self) -> MutexGuard<'_, SlotState<R>> {
        // No user code runs while the lock is held, so poisoning cannot happen; be robust anyway.
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn take_blocking(&self) -> Take<R> {
        let mut state = self.lock();
        let mut waited = false;
        loop {
            match mem::replace(&mut *state, SlotState::Empty) {
                SlotState::Done(result) => return Take::Value(result, waited),
                SlotState::Pending(job) => return Take::Run(job),
                SlotState::Running => {
                    *state = SlotState::Running;
                    waited = true;
                    state = self.finished.wait(state).unwrap_or_else(PoisonError::into_inner);
                }
                SlotState::Empty => unreachable!("vx-jobs: job slot taken twice (internal invariant)"),
            }
        }
    }

    fn try_take(&self) -> Option<thread::Result<R>> {
        let mut state = self.lock();
        match mem::replace(&mut *state, SlotState::Empty) {
            SlotState::Done(result) => Some(result),
            other => {
                *state = other;
                None
            }
        }
    }

    fn is_finished(&self) -> bool {
        matches!(*self.lock(), SlotState::Done(_))
    }

    /// Drops the closure if the job has not started. Returns whether it was cancelled.
    fn cancel(&self) -> bool {
        let job = {
            let mut state = self.lock();
            match mem::replace(&mut *state, SlotState::Empty) {
                SlotState::Pending(job) => Some(job),
                other => {
                    *state = other;
                    None
                }
            }
        };
        // Dropped outside the lock: captured values have user destructors.
        let cancelled = job.is_some();
        drop(job);
        cancelled
    }
}

impl<R: Send> QueuedJob for Slot<R> {
    fn run_queued(&self) {
        let job = {
            let mut state = self.lock();
            match mem::replace(&mut *state, SlotState::Running) {
                SlotState::Pending(job) => job,
                other => {
                    *state = other;
                    return;
                }
            }
        };
        let result = panic::catch_unwind(AssertUnwindSafe(job));
        *self.lock() = SlotState::Done(result);
        self.finished.notify_all();
    }
}

/// Unwraps a job result, re-raising a panic from the job on the current thread.
fn unwrap_result<R>(result: thread::Result<R>) -> R {
    match result {
        Ok(value) => value,
        Err(payload) => panic::resume_unwind(payload),
    }
}

/// Handle to a fixed-latency job launched with [`JobSystem::launch_fixed`](crate::JobSystem::launch_fixed).
///
/// The result becomes visible exactly at the due tick: [`Due::take_at`] returns `None` for every
/// `now < due` (without blocking, however long ago the job finished) and the result for the first
/// call with `now >= due` (blocking until it exists). Timing therefore cannot change *when* the
/// simulation sees the result, only whether the tick has to wait for it.
///
/// Dropping a `Due` before taking the result cancels the job if it has not started yet; a job that
/// already started runs to completion and its result is dropped.
#[must_use = "dropping a Due cancels its job if it has not started"]
pub struct Due<R> {
    due: u64,
    slot: Option<Arc<Slot<R>>>,
    counters: Arc<Counters>,
}

impl<R> Due<R> {
    pub(crate) fn new(due: u64, slot: Arc<Slot<R>>, counters: Arc<Counters>) -> Self {
        Due { due, slot: Some(slot), counters }
    }

    /// The tick at which the result becomes visible.
    pub fn due(&self) -> u64 {
        self.due
    }

    /// Whether the result was already taken.
    pub fn is_taken(&self) -> bool {
        self.slot.is_none()
    }

    /// Returns `None` while `now < due`. At `now >= due`, returns the result, blocking until the
    /// job has finished; if no thread has started the job yet, runs it on the calling thread.
    ///
    /// If the job panicked, the panic is resumed here (at the deterministic tick).
    ///
    /// # Panics
    ///
    /// Panics if the result was already taken, and re-raises a panic of the job.
    pub fn take_at(&mut self, now: u64) -> Option<R> {
        assert!(self.slot.is_some(), "vx-jobs: Due::take_at called after the result was taken");
        if now < self.due {
            return None;
        }
        let slot = self.slot.take()?;
        match slot.take_blocking() {
            Take::Value(result, waited) => {
                if waited {
                    add(&self.counters.fixed_waited, 1);
                }
                Some(unwrap_result(result))
            }
            Take::Run(job) => {
                add(&self.counters.fixed_run_by_taker, 1);
                Some(job())
            }
        }
    }
}

impl<R> Drop for Due<R> {
    fn drop(&mut self) {
        if let Some(slot) = self.slot.take()
            && slot.cancel()
        {
            add(&self.counters.cancelled, 1);
        }
    }
}

impl<R> fmt::Debug for Due<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Due").field("due", &self.due).field("taken", &self.slot.is_none()).finish()
    }
}

/// Handle to a low-priority background job spawned with
/// [`JobSystem::spawn_background`](crate::JobSystem::spawn_background).
///
/// When the result becomes available depends on thread timing. Use these jobs for work whose
/// arrival time may vary (streaming, caches); route anything that feeds simulation state through
/// [`JobSystem::launch_fixed`](crate::JobSystem::launch_fixed) instead.
///
/// Dropping the handle cancels the job if it has not started; use [`Background::detach`] to let it
/// run anyway.
#[must_use = "dropping a Background handle cancels its job if it has not started"]
pub struct Background<R> {
    slot: Option<Arc<Slot<R>>>,
    counters: Arc<Counters>,
}

impl<R> Background<R> {
    pub(crate) fn new(slot: Arc<Slot<R>>, counters: Arc<Counters>) -> Self {
        Background { slot: Some(slot), counters }
    }

    fn slot(&self) -> &Arc<Slot<R>> {
        match &self.slot {
            Some(slot) => slot,
            None => panic!("vx-jobs: background result already taken"),
        }
    }

    /// Whether the job has finished. Timing-dependent: never feed this into simulation state.
    ///
    /// # Panics
    ///
    /// Panics if the result was already taken.
    pub fn is_finished(&self) -> bool {
        self.slot().is_finished()
    }

    /// Returns the result if the job has finished, without blocking.
    ///
    /// # Panics
    ///
    /// Panics if the result was already taken, and re-raises a panic of the job.
    pub fn try_take(&mut self) -> Option<R> {
        let result = self.slot().try_take()?;
        self.slot = None;
        Some(unwrap_result(result))
    }

    /// Blocks until the result exists and returns it. Runs the job on the calling thread if no
    /// thread has started it yet.
    ///
    /// # Panics
    ///
    /// Panics if the result was already taken, and re-raises a panic of the job.
    pub fn wait(mut self) -> R {
        let slot = self.slot.take().unwrap_or_else(|| panic!("vx-jobs: background result already taken"));
        match slot.take_blocking() {
            Take::Value(result, _) => unwrap_result(result),
            Take::Run(job) => {
                add(&self.counters.background_run_by_waiter, 1);
                job()
            }
        }
    }

    /// Drops the handle without cancelling: the job still runs (if a worker gets to it before the
    /// pool is dropped) and its result is discarded. If the job has already finished, the result
    /// (or the job's panic payload) is dropped here, on the calling thread, and a panicking
    /// destructor propagates from this call.
    pub fn detach(mut self) {
        self.slot = None;
    }
}

impl<R> Drop for Background<R> {
    fn drop(&mut self) {
        if let Some(slot) = self.slot.take()
            && slot.cancel()
        {
            add(&self.counters.cancelled, 1);
        }
    }
}

impl<R> fmt::Debug for Background<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Background").field("taken", &self.slot.is_none()).finish()
    }
}
