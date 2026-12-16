# vx-jobs

Deterministic job system for the engine: scoped, ordered fork-join calls (`for_each_ordered`,
`for_each_mut`, `map_reduce_ordered`), fixed-latency jobs whose results become visible at a
predetermined tick (`launch_fixed` -> `Due`), and a low-priority background queue.

Design source: report 06 (`docs/research/06-engine-architecture-tooling.md`) section 6.3 and idea
N2; inline mode and iteration-counted spinning from critique E12
(`docs/research/critiques/engineering-ai.md`). Standard library only, no dependencies.

## API overview

| Item | Purpose |
| --- | --- |
| `JobSystem::new(workers)` | `workers` worker threads plus the calling thread; `0` = everything inline on the caller, in item order. |
| `JobSystem::with_config(JobConfig)` / `try_with_config` | Full configuration; `try_` returns the thread-spawn error instead of panicking. |
| `JobConfig { workers, spin, background_threads, schedule_fuzz }` | `spin`: idle busy-wait before blocking (`Spin::None`, `Spin::Iterations(n)`, `Spin::Duration(d)`; default `DEFAULT_SPIN` = 30 us). `background_threads`: max workers running fixed/low-priority jobs at once (default `max(1, workers - 1)`; `0` = never queued, run by the taker). `schedule_fuzz`: pseudo-random chunk claim order for determinism tests. |
| `recommended_workers()` | `available_parallelism - 2` (one core for the sim thread, one for audio/OS). |
| `for_each_ordered(&items, f) -> Vec<R>` | Parallel map, results in item order. `f` may borrow from the caller's stack. |
| `for_each_ordered_with(&items, Chunking, f(i, &item))` | Same with explicit chunking and the item index. |
| `map_indices(count, Chunking, f(i)) -> Vec<R>` | Parallel map over `0..count`. |
| `for_each_mut(&mut items, f)` / `for_each_mut_with` | Parallel in-place update, each item to exactly one call. |
| `for_each_chunk_mut(&mut items, chunk_len, f(start, &mut [T]))` | Parallel over consecutive disjoint sub-slices. |
| `map_reduce_ordered(&items, map, identity, combine) -> R` / `_with` | Parallel map plus reduction in a fixed order that depends only on `items.len()`. |
| `launch_fixed(due, f) -> Due<R>` | Fixed-latency job (N2). `Due::take_at(now)`: `None` while `now < due`; at `now >= due` the result, blocking until it exists, or running the job on the caller if nobody started it. `due()`, `is_taken()`. |
| `spawn_background(f) -> Background<R>` | Low-priority job. `is_finished`, `try_take`, `wait`, `detach`. |
| `stats() -> JobStats` | Diagnostic counters (timing-dependent; never simulation input). |
| `Chunking::{Auto, Len(n)}`, `AUTO_CHUNK_COUNT` (128) | Static decomposition: `Auto` = `ceil(n / 128)` items per chunk, a function of `n` only. |
| `REDUCE_BLOCK_LEN` (256) | Block length of the reduction shape (part of the result definition). |

```rust
use vx_jobs::JobSystem;

let jobs = JobSystem::new(vx_jobs::recommended_workers());
let positions: Vec<[f32; 3]> = vec![[1.0, 2.0, 3.0]; 10_000];
let lengths = jobs.for_each_ordered(&positions, |p| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt());
let total = jobs.map_reduce_ordered(&lengths, |x| *x, || 0.0f32, |a, b| a + b); // bit-identical for any worker count

let tick = 100;
let mut nav = jobs.launch_fixed(tick + 6, move || lengths.len()); // visible at tick 106
assert_eq!(nav.take_at(tick + 5), None); // never early, however fast the job was
assert_eq!(nav.take_at(tick + 6), Some(10_000)); // blocks here if the job is still running
```

### How it works

* A fork-join call splits its items into chunks (static rule), publishes one batch (one mutex
  lock, at most one condvar notify) and works on its own batch. Every thread claims chunks through
  one atomic counter per call; each finished thread adds its chunk count to a `done` counter once
  per call. The caller returns when every chunk has finished. A call with one chunk, or with
  `workers = 0`, runs inline without publishing.
* Woken workers chain the wake-ups (each wakes the next while unclaimed chunks remain), so the
  caller pays for at most one wake-up.
* Workers take work in this order: the newest fork-join batch with unclaimed chunks, then
  fixed-latency jobs by earliest `due` (then launch order), then low-priority jobs in spawn order.
  At most `background_threads` workers run fixed/low-priority jobs at the same time.
* Nested calls (a parallel call inside a job) publish their own batch. A thread only waits for
  chunks that are already running on other threads, and the owner of a batch can always run all
  of its unclaimed chunks itself, so nesting cannot deadlock (also with every worker busy).
* Idle workers spin (`Spin`, default 30 us) and then block on a condition variable. A caller
  waiting for chunks running elsewhere spins the same way, then parks.
* All `unsafe` code (the lifetime-erased scoped closure, the output-slot writes) is in the private
  `raw` module, each block with a SAFETY comment; the rest of the crate denies `unsafe_code`.

## Guarantees

**Determinism** (results never depend on worker count, chunking, schedule fuzz seed or timing,
provided the closures are pure functions of their arguments):

* `for_each_ordered` / `map_indices` return results in item order; every item is passed exactly
  once. `for_each_mut` / `for_each_chunk_mut` give each element to exactly one call; chunk
  boundaries depend only on the length and the chunking.
* `map_reduce_ordered`: for `n > 0` mapped values, consecutive blocks of `REDUCE_BLOCK_LEN` (256)
  values are left-folded starting from their first value, and the block values are combined by a
  left-aligned pairwise tree over power-of-two ranges (exact definition in `src/reduce.rs`). The
  shape depends only on `n`; scheduling groups are power-of-two numbers of aligned blocks, i.e.
  whole subtrees, so `f32` sums are bit-identical for any worker count. `combine` is called
  exactly `n - 1` times; `identity` is called only for empty input and never mixed into a
  non-empty reduction (so a sum of `[-0.0]` is `-0.0`).
* `Due::take_at(now)` returns `None` for every `now < due` and the result at the first
  `now >= due`, regardless of when the job finished.
* Timing-dependent (must not feed simulation state): `JobStats`, `Background::is_finished` /
  `try_take`, which thread ran what.

**Accuracy** (of the fixed reduction order, for an `f32` sum): first-order rounding error bound
`(255 + ceil(log2(n / 256))) * (eps / 2) * sum(|x|)`, versus `(n - 1) * (eps / 2) * sum(|x|)` for
a naive left fold. The 16M-element test checks the error against an `f64` sum to within twice that
bound.

**Panics** (with `panic = "unwind"`): a panic in a job is caught, the call waits for its other
running chunks, chunks with a higher index than a recorded panic are skipped if not yet started
(their results would be discarded), results already produced are dropped exactly once, and the
panic is re-raised on the caller. For the `for_each_*` calls and for `map` in
`map_reduce_ordered` the re-raised payload is that of the lowest-index panicking item (as inline);
if `combine` panics, which of several panics is re-raised is unspecified. Fixed and background job
panics are re-raised by `take_at` / `wait` / `try_take`. The pool stays usable after any panic,
including a panicking destructor of a discarded job result and a panicking destructor of a
discarded panic payload (`panic_any` accepts any value): such a payload is dropped inside
`catch_unwind`, nested payloads likewise up to 8 levels deep, and the rest of an endless chain is
leaked rather than unwinding through the scheduler. A panicking destructor of a produced result
(`R`) while a call is already unwinding aborts the process, as everywhere in Rust. This workspace's
release profile sets `panic = "abort"`, where any panic aborts the process instead (`cargo test`
builds use unwind).

**Shutdown**: dropping the `JobSystem` stops and joins the workers. Running jobs finish first;
queued fixed/background jobs that have not started stay with their handles (taking the result
runs them on the taker); jobs whose handles were dropped or detached are discarded. Dropping the
last owner from inside one of its own jobs does not deadlock (that worker is not joined and exits
after the job). Dropping a `Due` / `Background` before its job started cancels the job.

**Complexity and memory per fork-join call**: one `Arc` allocation for the batch, one output
`Vec<R>` (`for_each_ordered`), one `AtomicBool` per chunk when `R` needs drop, one index vector per
call with schedule fuzzing. One mutex acquisition to publish (plus `O(live batches)` pruning), one
atomic `fetch_add` per claimed chunk, one per participating thread for completion.
`map_reduce_ordered` evaluates the tree in a streaming way (`O(log n)` stack); with at least
`4 * (workers + 1)` blocks each scheduling group maps and reduces its own blocks (no `n`-sized
buffer); below that it maps item by item into an `n`-element vector and reduces on the caller
(same result). `launch_fixed` / `spawn_background`: one boxed closure and one shared slot, queue
insertion `O(log q)` / `O(1)`.

## Test coverage

`cargo test -p vx-jobs` (debug and `--release`): 18 unit tests, 58 integration tests
(`tests/jobs/`), 1 doctest.

* Unit (`src/`): streaming tree equals the recursive definition (1..70 leaves), known small
  shapes, aligned groups are subtrees, block fold then tree, power-of-two grouping; the raw
  protocol with a test context (owner completes an unhelped batch, helpers share work with every
  chunk run once, lowest panicking chunk wins inline and fuzzed, every value dropped exactly once
  on panic, chunk coverage, fuzz permutation, panicking payload destructors contained and
  terminating); spin modes; chunking and background-cap defaults.
* `determinism`: sum of 16,777,216 random `f32` (bit-constructed, wide exponent range; a naive fold
  rounds differently) is bit-identical to a recursive reference for workers 0..=8, 3 runs each,
  for 6 explicit chunkings and 3 fuzzed schedules, and within the accuracy bound; a
  non-associative, non-commutative `u64` combine matches the reference shape for many lengths
  around block and group boundaries; `combine` runs exactly `n - 1` times on both reduce paths;
  string concatenation keeps item order; `identity` only for empty input; map indices; `f64` and
  ordered map across worker counts.
* `ordering`: result order, exactly-once visits, static chunk boundaries, borrowing from the
  caller's stack, owned results dropped exactly once, zero-sized types, caller and all workers
  running concurrently (barrier), inline mode runs in item order on the caller.
* `panics`: lowest-index panic propagation, `for_each_mut` and `map_reduce`, nested panics through
  two levels, non-string payloads, results dropped exactly once after a panic, 300 panicking calls
  without wedging the pool, fixed and background job panics at take; payloads whose destructors
  panic (parallel path with a deadlock watchdog, fuzzed inline path, discarded background result).
* `nested`: nested calls helped by idle workers, three levels, deep recursive parallelism,
  nested `for_each_mut` and reduce, parallel calls from background jobs, concurrent external
  callers sharing one pool.
* `fixed`: `take_at` before due returns `None` without blocking, blocks at due, results visible
  at the predetermined tick, unstarted job runs on the taker, earliest-due-first ordering before
  background jobs, cancellation on drop, `Due` outliving the job system, taking on other threads,
  taking twice panics, inline mode, 5000 fixed jobs (workers 0/1/3), zero background threads,
  panicking result destructor.
* `shutdown`: create/drop idle pools, drop right after a burst, drop while jobs run, drop with
  pending fixed jobs (handles stay usable), discarded or run-exactly-once queued jobs, drop from
  inside a job; an absurd worker count (`usize::MAX`) is an `Err`, not a panic or abort.
* `miri_smoke`: three small end-to-end tests of the real pool (ordered map with drop tracking,
  `for_each_mut`, `for_each_chunk_mut`, both reduce paths against the reference, nested calls,
  nested panics, fixed/background jobs, drop with queued work) sized for Miri.
* `stress`: 3000 tiny calls per configuration for workers 1/2/4/8 and three spin settings
  (`Spin::None`, the hardest sleep/wake path; `Iterations(64)`; the 30 us default), concurrent
  callers with mixed work, fuzzed schedules under load.

Additional checks run on 2026-12-15 (results are for the committed code):

* Mutation checks (one deliberate bug at a time, then the relevant integration test module): all
  13 detected.
  Disabled partial-chunk drop guard; finished-chunk flags never set (both: values dropped other
  than exactly once); tree collapse order swapped; scheduling groups not a power of two; block
  fold operands swapped (fused and two-phase paths, separately); reduction block length halved;
  wrong item index passed to `map`; `identity` mixed into non-empty reductions; highest instead of
  lowest panicking chunk propagated; chain wake-ups removed (a barrier test times out after 30 s);
  jobs queued although no worker may run them; `take_at` ignoring `due` (fails after a 10 s
  timeout). One further mutation, removing the skip of chunks above a recorded panic, is not
  detectable by design: it only changes how much work is wasted.
* Valgrind 3.22 memcheck (`--leak-check=full`, debug build, `--test-threads=1`): all 16 unit tests
  and all 50 integration tests (28 s under valgrind): 0 invalid reads/writes,
  0 uses of uninitialised values, 0 bytes definitely or indirectly lost. The only record is 48
  bytes "possibly lost" in std's main-thread `Thread` handle created by the test harness
  (`std::thread::current::init_current` from its result channel), not by this crate.
* Repeatability: 15 consecutive `--release` runs of the integration tests, and 3 rounds of 3
  concurrent debug runs with `--test-threads=8` (oversubscribing the 4 vCPUs), all passed.
* Helgrind and DRD (valgrind 3.22) were run on the `raw::` unit tests only. They reported 385 and
  408 errors, all inside std internals (thread spawn bookkeeping, `thread_local`, the test
  harness's channel, stdio capture), because neither tool models std's futex-based `Mutex` /
  `Condvar` / `park` or Rust atomics. These results are neither evidence of a race nor of the
  absence of races; they were not pursued further.
* Miri: not run. `cargo miri --version` reports that the `miri` component is not available for
  the installed stable 1.97.0 toolchain, and installing a nightly toolchain was out of scope.
  ThreadSanitizer (nightly `-Zsanitizer`) was not run for the same reason.

## Measured performance

Machine: 4 vCPU Intel Xeon @ 2.30GHz (AVX-512) in a Firecracker VM, Linux 6.18, rustc 1.97.0,
release profile. Command: `cargo bench -p vx-jobs --bench jobs` (prints JSON lines; `-- --quick`
for a short run). Two full runs on 2026-12-15 at 22:21 and 22:22 UTC on top of commit 95faf6c
plus this crate; the CPU was idle before each run (`top`), the 1-minute load average still showed
4.1 and 1.9 from a preceding test run. Values: run 1 / run 2.

Overhead of an empty `for_each_ordered` over 64 items (the closure only `black_box`es the item),
in ns per call. "Hot" = back-to-back calls (median of 31 samples x 2000 calls); "after idle" =
isolated calls after a 300 us sleep, so the workers are parked (percentiles of 2000 calls).

| workers | hot, default spin, `Auto` (64 chunks) | hot, default spin, `Len(16)` (4 chunks) | after idle, default spin, p50 / p90 / p99 | hot, `Spin::None`, `Auto` |
| --- | --- | --- | --- | --- |
| 0 | 146 / 150 | 44 / 44 | 598 / 1422 / 2265 and 468 / 1253 / 2476 | 146 / 194 |
| 1 | 2717 / 1780 | 1254 / 1309 | 12946 / 17329 / 45693 and 13393 / 24236 / 53907 | 3050 / 3104 |
| 2 | 2957 / 3403 | 965 / 1082 | 12950 / 17426 / 32312 and 12415 / 17554 / 43070 | 8315 / 9707 |
| 3 | 3184 / 4019 | 2405 / 1419 | 13404 / 17094 / 37025 and 11526 / 16185 / 31242 | 20189 / 19193 |
| 4 | 3931 / 3238 | 2214 / 2501 | 13019 / 21988 / 53323 and 12194 / 18803 / 37360 | 18890 / 19493 |

The after-idle cost (about 12-13 us at any worker count) is dominated by waking a parked worker
on this VM: in a separate std-only program, the `Condvar::notify_one` call that wakes one parked
waiter (after a 300 us sleep, 2000 calls) took p10 8.5 / p50 10.7 / p90 15.4 us and
8.5 / 10.5 / 12.9 us (two runs) on the notifying thread alone. A parallel call pays this once (the
woken workers chain the further wake-ups); an instrumented run during development showed the
caller running all 64 empty items itself before any woken worker arrived. With `Spin::None`,
back-to-back calls at 3-4 workers cost about 19 us; the likely cause (not separately measured) is
that the workers park after every call and the caller parks as soon as it has to wait for a chunk
a just-woken worker claimed, so a call pays for two kernel wake-ups.

Compute-bound map: `for_each_ordered` over 2048 items, each 20,000 iterations of a dependent
multiply-rotate-xor chain (about 27 us per item), median of 9 interleaved runs:

| workers (threads) | median ms | speedup vs inline |
| --- | --- | --- |
| 0 (1) | 54.99 / 54.91 | 1.00 / 1.00 |
| 1 (2) | 27.48 / 28.24 | 2.00 / 1.94 |
| 2 (3) | 18.61 / 18.58 | 2.96 / 2.96 |
| 3 (4) | 14.12 / 15.00 | 3.89 / 3.66 |
| 4 (5, on 4 vCPUs) | 14.04 / 14.18 | 3.92 / 3.87 |

Memory-bound reduction: sum of 16,777,216 `f32` (64 MiB), median ms of 9 runs; every
`map_reduce_ordered` result was asserted bit-identical across worker counts.

| variant | median ms |
| --- | --- |
| naive sequential `fold` | 19.21 / 20.02 |
| `map_reduce_ordered`, 0 workers | 17.07 / 17.14 |
| 1 worker | 9.81 / 9.82 |
| 2 workers | 6.77 / 6.98 |
| 3 workers | 5.09 / 5.29 |
| 4 workers | 5.24 / 5.01 |

These are single-machine numbers from a shared VM; they show orders of magnitude, not guarantees.

## Known limitations and not implemented

* Waking parked workers costs about 10-13 us per call on this VM (kernel futex wake), so short
  calls after an idle gap longer than the spin window pay that latency. There is no lazy or
  delayed wake-up policy.
* Spinning trades CPU time for latency: idle workers busy-wait up to 30 us after every call by
  default. `Spin::None` saves the CPU but makes back-to-back calls much slower (see above).
* Scheduling is dynamic claiming of statically sized chunks from one shared counter per call; there
  is no work stealing inside a chunk, no guided/adaptive chunk sizes, and no per-worker queues.
  Load imbalance is bounded by the chunk size.
* A caller waiting for its own call's chunks does not help with other batches (it only spins or
  parks). Workers do help every batch.
* Priorities are fixed: fork-join > fixed-latency (earliest due) > low-priority FIFO. There are no
  further priority levels, no deadlines beyond `due`, and no preemption of a running background
  job (a long background job occupies its worker until it returns; `background_threads` limits
  how many workers that can affect).
* Running jobs cannot be cancelled; only jobs that have not started are cancelled when their
  handle is dropped.
* `Due::take_at` at the due tick runs a job that no worker has started yet on the calling (tick)
  thread, so a fixed job queued behind long background work stalls the tick for its full run time.
  With `workers = 1` the default `background_threads` is 1, so a long background job leaves
  fork-join calls to the caller alone until it returns.
* Every parallel fork-join call allocates (the batch `Arc`, the output vector, per-chunk flags for
  results that need drop); there is no allocation-free call path.
* No thread pinning/affinity, no thread priorities, no fibers or cooperative yielding inside jobs.
* Panic propagation needs `panic = "unwind"`; under this workspace's release profile
  (`panic = "abort"`) a job panic aborts the process. Which panic is re-raised when `combine`
  panics in `map_reduce_ordered` is unspecified.
* `Due::take_at` after the result was taken panics (the handle is single-use).
* `JobStats` is a plain struct; there is no JSON export or integration with other crates' stats
  writers yet.
* Not verified with Miri or ThreadSanitizer (unavailable on the installed stable toolchain);
  helgrind/DRD output is not usable for std-based synchronization (see Test coverage).
