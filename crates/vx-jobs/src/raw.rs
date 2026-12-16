//! The crate's only `unsafe` code: the scoped fork-join protocol and the two output adapters
//! (ordered results, disjoint mutable chunks) built directly on it.
//!
//! # Protocol
//!
//! A fork-join call is a *batch* of `n_chunks` chunk indices. The calling thread (the *owner*)
//! erases the lifetime of its `&dyn Fn(usize)` job closure, stores the raw pointer in an
//! `Arc<Batch>` and hands the `Arc` to the pool ([`Context::publish`]).
//!
//! 1. **Claiming.** Any thread may claim a chunk with `next.fetch_add(1)`. A claim succeeds iff the
//!    returned value is `< n_chunks`. Each claim index is returned by exactly one `fetch_add`, and
//!    claim indices map to chunk indices through a permutation, so every chunk is claimed by at
//!    most one thread.
//! 2. **Running.** Only a thread holding a successful claim dereferences the job pointer, and only
//!    before it adds that chunk to `done`. A thread counts the chunks it finished locally and adds
//!    them to `done` in one `fetch_add` when it runs out of claims (one contended operation per
//!    thread instead of one per chunk); that addition is its last access to the borrowed state.
//!    Nothing between a claim and that addition unwinds: job panics are caught, and a panicking
//!    destructor of a discarded panic payload is contained by [`drop_payload`]. (An unwind there
//!    would leave claimed chunks out of `done` and the owner waiting forever.)
//! 3. **Waiting.** The owner returns from [`run_chunks`] only after `done == n_chunks`. Before
//!    waiting it cancels every chunk nobody claimed yet (claims them itself without running them).
//!    Cancel and wait happen in a drop guard, so they also happen when the owner unwinds.
//!    Every claimed chunk is added to `done` exactly once, after it finished, so
//!    `done == n_chunks` implies that no chunk is running and no claim can succeed any more.
//!
//! Hence the closure, and everything it borrows from the owner's stack, outlives every access.
//! Threads that still hold an `Arc<Batch>` after the owner returned only touch the atomics and
//! the owner's `Thread` handle, which live in the `Arc`, never the closure.
//!
//! `done` is increased with release ordering and read by the owner with acquire ordering. All
//! additions are read-modify-write operations on one atomic, so they form a release sequence:
//! the owner's acquire load that observes `n_chunks` synchronises with every addition, and every
//! write a chunk made happens-before the owner continues.
//!
//! Everything else in the crate is safe code. The safe [`Context`] trait cannot break these
//! invariants: it only decides whether helpers ever see the batch and how long to spin.

#![allow(unsafe_code)]

use std::any::Any;
use std::mem;
use std::panic::{self, AssertUnwindSafe};
use std::ptr;
use std::slice;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, Thread};

use crate::config::Spin;
use crate::spin::spin_until;

/// A caught panic payload.
pub(crate) type Payload = Box<dyn Any + Send + 'static>;

/// Nested payloads [`drop_payload`] drops before it leaks the rest of the chain.
const MAX_NESTED_PAYLOAD_DROPS: u32 = 8;

/// Drops a caught panic payload without ever unwinding.
///
/// A payload's destructor is user code (`std::panic::panic_any` accepts any `Send` value) and may
/// itself panic. Inside the protocol an unwind is fatal: a thread unwinding out of
/// [`Batch::drain`] would never add its claimed chunks to `done`, so the owner would wait forever
/// (and a worker thread would die). A panic of the destructor is therefore caught and the new
/// payload dropped the same way; after [`MAX_NESTED_PAYLOAD_DROPS`] panicking destructors in a
/// row the remaining payload is leaked (so the loop terminates for any user code).
pub(crate) fn drop_payload(payload: Payload) {
    let mut payload = payload;
    for _ in 0..MAX_NESTED_PAYLOAD_DROPS {
        match panic::catch_unwind(AssertUnwindSafe(move || drop(payload))) {
            Ok(()) => return,
            Err(nested) => payload = nested,
        }
    }
    mem::forget(payload);
}

/// The type-erased per-chunk job of a fork-join call.
type JobFn<'a> = dyn Fn(usize) + Sync + 'a;

/// What a fork-join call needs from the pool. Safe to implement: no method can violate the
/// protocol's invariants (see the module documentation).
pub(crate) trait Context: Sync {
    /// `false` runs every call inline on the caller.
    fn parallel(&self) -> bool;
    /// Spin budget of the owner while it waits for chunks running on other threads.
    fn spin(&self) -> Spin;
    /// Seed for the chunk claim order of the next call, if schedule fuzzing is enabled.
    fn fuzz_seed(&self) -> Option<u64>;
    /// Makes the batch visible to helper threads. The pool may drop its reference once the
    /// batch has no unclaimed chunks ([`Batch::unclaimed`] is 0).
    fn publish(&self, batch: &Arc<Batch>);
    /// Statistics: a call ran inline.
    fn note_inline(&self);
    /// Statistics: a published call finished; the owner ran `chunks` of its chunks.
    fn note_parallel(&self, chunks: usize);
}

/// One published fork-join call. Shared through an `Arc` between the owner and helper threads.
pub(crate) struct Batch {
    n_chunks: usize,
    /// Claim index `k` runs chunk `order[k]`; `None` is the identity permutation.
    order: Option<Box<[usize]>>,
    /// Next claim index (may run past `n_chunks`; such claims fail).
    next: AtomicUsize,
    /// Chunks finished (run to completion, panicked, skipped or cancelled).
    done: AtomicUsize,
    /// Lowest chunk index that panicked so far (`usize::MAX`: none). Chunks above it are skipped.
    panic_floor: AtomicUsize,
    /// Payload of the lowest-index panicking chunk.
    panic: Mutex<Option<(usize, Payload)>>,
    /// The owner's thread, unparked by the thread that finishes the last chunk.
    owner: Thread,
    /// Lifetime-erased pointer to the owner's job closure; see the module documentation.
    job: *const JobFn<'static>,
}

// SAFETY: `job` points to a `dyn Fn(usize) + Sync` closure, so calling it from any thread through a
// shared reference is sound; the pointer is only dereferenced under the claim protocol, which
// keeps the pointee alive (module documentation, rules 1-3). All other fields are `Send + Sync`.
unsafe impl Send for Batch {}
// SAFETY: as for `Send`: shared access to the closure is sound because it is `Sync`, and its
// lifetime is guaranteed by the claim protocol.
unsafe impl Sync for Batch {}

impl Batch {
    /// Number of chunks nobody has claimed yet (racy snapshot).
    pub(crate) fn unclaimed(&self) -> usize {
        self.n_chunks.saturating_sub(self.next.load(Ordering::Relaxed))
    }

    /// Claims and runs chunks until none are left. Safe to call from any thread at any time.
    /// Returns the number of chunks this call ran.
    pub(crate) fn help(&self) -> usize {
        self.drain(false)
    }

    fn claim(&self) -> Option<usize> {
        // Cheap pre-check so exhausted batches do not keep incrementing `next`.
        if self.next.load(Ordering::Relaxed) >= self.n_chunks {
            return None;
        }
        let k = self.next.fetch_add(1, Ordering::Relaxed);
        if k >= self.n_chunks {
            return None;
        }
        Some(match &self.order {
            Some(order) => order[k],
            None => k,
        })
    }

    /// Claims and runs chunks until no claim succeeds, then adds them to `done` (rule 2).
    fn drain(&self, is_owner: bool) -> usize {
        let mut ran = 0;
        while let Some(chunk) = self.claim() {
            self.run_claimed(chunk);
            ran += 1;
        }
        if ran > 0 {
            self.complete(ran, is_owner);
        }
        ran
    }

    /// Runs a chunk this thread successfully claimed. The caller adds it to `done` afterwards.
    fn run_claimed(&self, chunk: usize) {
        // Chunks above the lowest panicking chunk are skipped: their results would be discarded
        // and their panics would not be the one propagated.
        if chunk <= self.panic_floor.load(Ordering::Relaxed) {
            // SAFETY: this thread holds the only successful claim for `chunk` (rule 1), and
            // `chunk` has not been added to `done` yet (`drain` adds it after this returns), so
            // `done < n_chunks` and the owner is still inside `run_chunks`, keeping the closure
            // alive (rule 3). The closure is `Sync`, so calling it through a shared reference from
            // this thread is sound.
            let job = unsafe { &*self.job };
            if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(|| job(chunk))) {
                self.record_panic(chunk, payload);
            }
        }
    }

    fn record_panic(&self, chunk: usize, payload: Payload) {
        self.panic_floor.fetch_min(chunk, Ordering::Relaxed);
        let replaced = {
            let mut slot = self.panic.lock().unwrap_or_else(PoisonError::into_inner);
            match &*slot {
                Some((existing, _)) if *existing < chunk => Some(payload),
                _ => slot.replace((chunk, payload)).map(|(_, old)| old),
            }
        };
        // Dropped outside the lock, and never unwinding: a payload's destructor is user code, and
        // this thread has claimed chunks that it has not added to `done` yet.
        if let Some(replaced) = replaced {
            drop_payload(replaced);
        }
    }

    /// Marks `k` chunks finished; the thread that finishes the last one wakes the owner.
    fn complete(&self, k: usize, is_owner: bool) {
        let before = self.done.fetch_add(k, Ordering::Release);
        if before + k == self.n_chunks && !is_owner {
            // The batch is kept alive by this thread's `Arc`. An unpark of a thread that is not
            // parked only makes its next `park` return early, which every `park` caller tolerates.
            self.owner.unpark();
        }
    }

    /// Claims every chunk nobody claimed yet and marks it finished without running it.
    fn cancel_unclaimed(&self) {
        let old = self.next.swap(self.n_chunks, Ordering::Relaxed);
        if old < self.n_chunks {
            self.complete(self.n_chunks - old, true);
        }
    }

    fn wait_done(&self, spin: Spin) {
        let n = self.n_chunks;
        if spin_until(spin, || self.done.load(Ordering::Acquire) == n) {
            return;
        }
        while self.done.load(Ordering::Acquire) != n {
            thread::park();
        }
    }

    fn take_panic(&self) -> Option<Payload> {
        let mut slot = self.panic.lock().unwrap_or_else(PoisonError::into_inner);
        slot.take().map(|(_, payload)| payload)
    }
}

/// Erases the trait-object lifetime of the job closure.
fn erase(job: &JobFn<'_>) -> *const JobFn<'static> {
    let ptr: *const JobFn<'_> = job;
    // SAFETY: only the lifetime bound of the trait object changes; both types are the same fat
    // raw pointer with the same layout. The result is only dereferenced under the claim protocol,
    // which guarantees the borrow is still live (module documentation).
    unsafe { mem::transmute::<*const JobFn<'_>, *const JobFn<'static>>(ptr) }
}

/// Fisher-Yates shuffle of `0..n` driven by SplitMix64. Swaps keep it a permutation whatever the
/// generator returns, which the claim protocol relies on.
fn shuffled(n: usize, seed: u64) -> Box<[usize]> {
    let mut order: Vec<usize> = (0..n).collect();
    let mut state = seed;
    for i in (1..n).rev() {
        state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        let j = (z % (i as u64 + 1)) as usize;
        order.swap(i, j);
    }
    order.into_boxed_slice()
}

/// Cancels the unclaimed chunks of a published batch and waits for the claimed ones when dropped,
/// including during unwinding.
struct Scope<'a> {
    batch: &'a Arc<Batch>,
    ctx: &'a dyn Context,
}

impl Drop for Scope<'_> {
    fn drop(&mut self) {
        self.batch.cancel_unclaimed();
        self.batch.wait_done(self.ctx.spin());
    }
}

/// Runs `job(c)` for every chunk index `c` in `0..n_chunks`, on the caller and on helper threads.
///
/// Guarantees: every index is run at most once; on `Ok` every index was run exactly once and
/// returned normally; whether `Ok` or `Err`, every run finished and happens-before the return.
/// On `Err`, the payload is that of the lowest chunk index that panicked; chunks above it may have
/// been skipped, chunks below it all ran.
pub(crate) fn run_chunks(ctx: &dyn Context, n_chunks: usize, job: &JobFn<'_>) -> Result<(), Payload> {
    if n_chunks == 0 {
        return Ok(());
    }
    let order = ctx.fuzz_seed().map(|seed| shuffled(n_chunks, seed));
    if !ctx.parallel() || n_chunks == 1 {
        ctx.note_inline();
        return run_inline(n_chunks, order.as_deref(), job);
    }
    let batch = Arc::new(Batch {
        n_chunks,
        order,
        next: AtomicUsize::new(0),
        done: AtomicUsize::new(0),
        panic_floor: AtomicUsize::new(usize::MAX),
        panic: Mutex::new(None),
        owner: thread::current(),
        job: erase(job),
    });
    let scope = Scope { batch: &batch, ctx };
    ctx.publish(&batch);
    let mine = batch.drain(true);
    drop(scope);
    ctx.note_parallel(mine);
    match batch.take_panic() {
        Some(payload) => Err(payload),
        None => Ok(()),
    }
}

/// Inline execution with the same panic semantics as the parallel path.
fn run_inline(n_chunks: usize, order: Option<&[usize]>, job: &JobFn<'_>) -> Result<(), Payload> {
    let mut first: Option<(usize, Payload)> = None;
    for k in 0..n_chunks {
        let chunk = order.map_or(k, |order| order[k]);
        if first.as_ref().is_some_and(|(lowest, _)| chunk > *lowest) {
            continue;
        }
        if let Err(payload) = panic::catch_unwind(AssertUnwindSafe(|| job(chunk))) {
            // `chunk` is below any recorded panic (checked above), so it becomes the lowest. The
            // replaced payload (only possible with schedule fuzzing) is dropped as in the parallel
            // path, so the propagated panic is the same.
            if let Some((_, replaced)) = first.replace((chunk, payload)) {
                drop_payload(replaced);
            }
        }
    }
    match first {
        Some((_, payload)) => Err(payload),
        None => Ok(()),
    }
}

/// A raw pointer that may be shared between the threads of one fork-join call.
struct SyncPtr<T>(*mut T);

impl<T> SyncPtr<T> {
    /// The pointer. A method (not field access) so that closures capture the whole `SyncPtr`,
    /// which is `Sync`, rather than the raw-pointer field, which is not.
    fn get(self) -> *mut T {
        self.0
    }
}

impl<T> Clone for SyncPtr<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for SyncPtr<T> {}

// SAFETY: the pointer is only used inside `run_chunks` jobs to access disjoint element ranges, one
// chunk per claim; values of `T` move between threads, hence the `T: Send` bound.
unsafe impl<T: Send> Send for SyncPtr<T> {}
// SAFETY: as for `Send`; concurrent jobs never access the same element.
unsafe impl<T: Send> Sync for SyncPtr<T> {}

/// Drops the results a chunk wrote so far if `f` unwinds in the middle of the chunk.
struct Partial<R> {
    base: SyncPtr<R>,
    start: usize,
    written: usize,
}

impl<R> Drop for Partial<R> {
    fn drop(&mut self) {
        // SAFETY: slots `start..start + written` were initialised by this chunk (the only chunk
        // that covers them) and have not been handed to the output vector, whose length is still
        // 0; they are dropped exactly once, here.
        unsafe {
            ptr::drop_in_place(ptr::slice_from_raw_parts_mut(self.base.get().add(self.start), self.written));
        }
    }
}

/// Computes `f(i)` for `i in 0..count` and returns the results in index order.
///
/// On `Err` (a panic in `f`), every result that was produced has been dropped exactly once.
pub(crate) fn ordered_map<R, F>(
    ctx: &dyn Context,
    count: usize,
    chunk_len: usize,
    f: &F,
) -> Result<Vec<R>, Payload>
where
    R: Send,
    F: Fn(usize) -> R + Sync,
{
    let chunk_len = chunk_len.max(1);
    let n_chunks = count.div_ceil(chunk_len);
    let mut out: Vec<R> = Vec::with_capacity(count);
    let base = SyncPtr(out.as_mut_ptr());
    // Per-chunk "fully written" flags, needed only to drop finished chunks after a panic.
    let finished: Box<[AtomicBool]> = if mem::needs_drop::<R>() {
        (0..n_chunks).map(|_| AtomicBool::new(false)).collect()
    } else {
        Box::default()
    };
    let range = |chunk: usize| {
        let start = chunk * chunk_len;
        (start, start.saturating_add(chunk_len).min(count))
    };
    let job = |chunk: usize| {
        let (start, end) = range(chunk);
        let mut partial = Partial { base, start, written: 0 };
        for i in start..end {
            let value = f(i);
            // SAFETY: `i < count <= out.capacity()`, so the slot is inside the allocation. Chunk
            // ranges are disjoint and `run_chunks` runs each chunk at most once, so no other
            // thread accesses slot `i`. The slot is uninitialised (the vector's length stays 0
            // until every chunk finished), so nothing is overwritten without being dropped.
            unsafe { base.get().add(i).write(value) };
            partial.written += 1;
        }
        // The chunk is complete: its slots now belong to the output vector.
        mem::forget(partial);
        if let Some(flag) = finished.get(chunk) {
            // Relaxed is enough: this thread's later `done` addition (release) publishes it.
            flag.store(true, Ordering::Relaxed);
        }
    };
    match run_chunks(ctx, n_chunks, &job) {
        Ok(()) => {
            // SAFETY: `Ok` means every chunk ran to completion exactly once, so all `count` slots
            // (`count <= capacity`) are initialised, and all writes happen-before this point
            // (`run_chunks` guarantee).
            unsafe { out.set_len(count) };
            Ok(out)
        }
        Err(payload) => {
            for (chunk, flag) in finished.iter().enumerate() {
                if flag.load(Ordering::Relaxed) {
                    let (start, end) = range(chunk);
                    // SAFETY: the flag is set only after chunk `chunk` initialised all of
                    // `start..end`; that chunk ran at most once, the vector's length is 0, and
                    // each finished chunk is visited once here, so every value is dropped exactly
                    // once. All runs finished before `run_chunks` returned.
                    unsafe {
                        ptr::drop_in_place(ptr::slice_from_raw_parts_mut(base.get().add(start), end - start));
                    }
                }
            }
            drop(out);
            Err(payload)
        }
    }
}

/// Calls `f(start, chunk)` for consecutive disjoint chunks of `items` (`start` is the index of the
/// chunk's first element), each exactly once unless a call panics.
pub(crate) fn chunks_mut<T, F>(
    ctx: &dyn Context,
    items: &mut [T],
    chunk_len: usize,
    f: &F,
) -> Result<(), Payload>
where
    T: Send,
    F: Fn(usize, &mut [T]) + Sync,
{
    let chunk_len = chunk_len.max(1);
    let len = items.len();
    let n_chunks = len.div_ceil(chunk_len);
    let base = SyncPtr(items.as_mut_ptr());
    let job = |chunk: usize| {
        let start = chunk * chunk_len;
        let end = start.saturating_add(chunk_len).min(len);
        // SAFETY: `start < end <= len`, so the range lies inside `items`. Chunk ranges are
        // disjoint and each chunk runs at most once, so this is the only live reference to these
        // elements. `items` is exclusively borrowed for the whole call, and `run_chunks` returns
        // only after every run finished, so the slice never outlives that borrow.
        let chunk_slice = unsafe { slice::from_raw_parts_mut(base.get().add(start), end - start) };
        f(start, chunk_slice);
    };
    run_chunks(ctx, n_chunks, &job)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU64;

    /// A context whose "pool" is a set of helper threads driven by the test.
    struct TestCtx {
        parallel: bool,
        fuzz: Option<u64>,
        published: Mutex<Vec<Arc<Batch>>>,
    }

    impl Context for TestCtx {
        fn parallel(&self) -> bool {
            self.parallel
        }
        fn spin(&self) -> Spin {
            Spin::Iterations(100)
        }
        fn fuzz_seed(&self) -> Option<u64> {
            self.fuzz
        }
        fn publish(&self, batch: &Arc<Batch>) {
            self.published.lock().unwrap().push(Arc::clone(batch));
        }
        fn note_inline(&self) {}
        fn note_parallel(&self, _chunks: usize) {}
    }

    fn ctx(parallel: bool, fuzz: Option<u64>) -> TestCtx {
        TestCtx { parallel, fuzz, published: Mutex::new(Vec::new()) }
    }

    #[test]
    fn shuffled_is_a_permutation() {
        for n in [0usize, 1, 2, 3, 10, 257] {
            for seed in 0..20 {
                let mut order = shuffled(n, seed).into_vec();
                order.sort_unstable();
                assert_eq!(order, (0..n).collect::<Vec<_>>());
            }
        }
        // Not the identity for a non-trivial size (otherwise fuzzing would test nothing).
        assert_ne!(shuffled(64, 1).into_vec(), (0..64).collect::<Vec<_>>());
    }

    #[test]
    fn unhelped_batch_is_completed_by_owner() {
        let ctx = ctx(true, None);
        let hits: Vec<AtomicU64> = (0..37).map(|_| AtomicU64::new(0)).collect();
        run_chunks(&ctx, hits.len(), &|c| {
            hits[c].fetch_add(1, Ordering::Relaxed);
        })
        .unwrap();
        assert!(hits.iter().all(|h| h.load(Ordering::Relaxed) == 1));
        // A late helper on the stale batch must find nothing to do (and must not touch the job).
        let stale = ctx.published.lock().unwrap().pop().unwrap();
        assert_eq!(stale.unclaimed(), 0);
        assert_eq!(stale.help(), 0);
    }

    #[test]
    fn helpers_share_work_and_every_chunk_runs_once() {
        let ctx = ctx(true, Some(7));
        let hits: Vec<AtomicU64> = (0..1000).map(|_| AtomicU64::new(0)).collect();
        // Helpers poll the published list until the owner has finished.
        let stop = AtomicBool::new(false);
        thread::scope(|s| {
            for _ in 0..3 {
                s.spawn(|| {
                    while !stop.load(Ordering::Acquire) {
                        let batch = ctx.published.lock().unwrap().last().cloned();
                        if let Some(batch) = batch {
                            batch.help();
                        }
                        std::hint::spin_loop();
                    }
                });
            }
            for _ in 0..20 {
                run_chunks(&ctx, hits.len(), &|c| {
                    hits[c].fetch_add(1, Ordering::Relaxed);
                })
                .unwrap();
            }
            stop.store(true, Ordering::Release);
        });
        assert!(hits.iter().all(|h| h.load(Ordering::Relaxed) == 20));
    }

    #[test]
    fn lowest_panicking_chunk_wins_inline_and_fuzzed() {
        for (parallel, fuzz) in [(false, None), (false, Some(3)), (true, None), (true, Some(9))] {
            let ctx = ctx(parallel, fuzz);
            let err = run_chunks(&ctx, 50, &|c| {
                if c % 7 == 3 {
                    panic!("chunk {c}");
                }
            })
            .unwrap_err();
            assert_eq!(err.downcast_ref::<String>().map(String::as_str), Some("chunk 3"));
        }
    }

    #[test]
    fn ordered_map_drops_every_value_exactly_once_on_panic() {
        static LIVE: AtomicU64 = AtomicU64::new(0);
        struct Tracked;
        impl Drop for Tracked {
            fn drop(&mut self) {
                LIVE.fetch_sub(1, Ordering::Relaxed);
            }
        }
        for fuzz in [None, Some(5)] {
            let ctx = ctx(true, fuzz);
            let r = ordered_map(&ctx, 100, 3, &|i| {
                assert!(i != 50, "boom");
                LIVE.fetch_add(1, Ordering::Relaxed);
                Tracked
            });
            assert!(r.is_err());
            assert_eq!(LIVE.load(Ordering::Relaxed), 0);
            let ok = ordered_map(&ctx, 100, 3, &|_| {
                LIVE.fetch_add(1, Ordering::Relaxed);
                Tracked
            })
            .unwrap();
            assert_eq!(LIVE.load(Ordering::Relaxed), 100);
            drop(ok);
            assert_eq!(LIVE.load(Ordering::Relaxed), 0);
        }
    }

    /// A payload whose destructor panics with `Chain(k - 1)` until `k == 0`.
    struct Chain(u32, &'static AtomicU64);

    impl Drop for Chain {
        fn drop(&mut self) {
            self.1.fetch_add(1, Ordering::Relaxed);
            if self.0 > 0 {
                panic::panic_any(Chain(self.0 - 1, self.1));
            }
        }
    }

    #[test]
    fn drop_payload_drops_nested_panicking_payloads_without_unwinding() {
        static DROPS: AtomicU64 = AtomicU64::new(0);
        drop_payload(Box::new(Chain(3, &DROPS)));
        assert_eq!(DROPS.load(Ordering::Relaxed), 4, "Chain(3), (2), (1) and (0) all dropped");
        drop_payload(Box::new(String::from("plain")));
    }

    #[test]
    #[cfg_attr(miri, ignore = "leaks the rest of an endless payload chain by design")]
    fn drop_payload_terminates_on_an_endless_chain() {
        static DROPS: AtomicU64 = AtomicU64::new(0);
        drop_payload(Box::new(Chain(u32::MAX, &DROPS)));
        assert_eq!(DROPS.load(Ordering::Relaxed), u64::from(MAX_NESTED_PAYLOAD_DROPS));
    }

    #[test]
    fn chunks_mut_covers_each_element_once() {
        let ctx = ctx(true, Some(11));
        let mut v = vec![0u32; 103];
        chunks_mut(&ctx, &mut v, 10, &|start, chunk: &mut [u32]| {
            for (k, x) in chunk.iter_mut().enumerate() {
                *x += (start + k) as u32 + 1;
            }
        })
        .unwrap();
        assert!(v.iter().enumerate().all(|(i, &x)| x == i as u32 + 1));
    }
}
