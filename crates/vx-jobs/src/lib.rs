//! Deterministic job system: ordered parallel map/reduce and fixed-latency jobs.
//!
//! Design: report 06 (`docs/research/06-engine-architecture-tooling.md`) section 6.3 and idea N2,
//! with the inline mode and iteration-counted spinning from critique E12
//! (`docs/research/critiques/engineering-ai.md`).
//!
//! # Model
//!
//! A [`JobSystem`] owns `workers` threads. The thread that makes a parallel call (the *caller*)
//! works on that call too, so a call uses up to `workers + 1` threads. With `workers = 0`
//! everything runs inline on the caller, in item order: the single-threaded baseline for
//! instruction-count measurements and debugging.
//!
//! * **Fork-join** ([`JobSystem::for_each_ordered`], [`JobSystem::for_each_mut`],
//!   [`JobSystem::map_reduce_ordered`], ...): scoped, so closures may borrow from the caller's
//!   stack. Items are split into chunks by a static rule ([`Chunking`]); chunks are claimed
//!   dynamically through one atomic counter per call. Nested calls from inside a job publish
//!   their own call and are helped by idle threads; they never deadlock.
//! * **Fixed-latency jobs** ([`JobSystem::launch_fixed`] -> [`Due`]): run in the background; the
//!   result becomes visible exactly at a chosen tick.
//! * **Low-priority jobs** ([`JobSystem::spawn_background`] -> [`Background`]): streaming-style
//!   work that runs only when nothing else is waiting.
//!
//! Idle workers spin briefly ([`Spin`], default 30 us) and then block on a condition variable.
//!
//! # Determinism contract
//!
//! The results never depend on the worker count, the chunking, the schedule fuzz seed or thread
//! timing, provided the user closures are pure functions of their arguments (no shared mutable
//! state, no thread identity, no clocks):
//!
//! * `for_each_ordered` / `map_indices` return results in item order; `for_each_mut` gives each
//!   item to exactly one call.
//! * `map_reduce_ordered` combines in a fixed tree that depends only on the item count (see
//!   [`REDUCE_BLOCK_LEN`]), so even `f32` sums are bit-identical for 0, 1, ..., N workers.
//! * A [`Due`] yields its result at the first `take_at(now)` with `now >= due`, never earlier,
//!   whenever the job actually finished.
//! * A panic in a job is re-raised on the caller after the call's other running chunks finished;
//!   the pool stays usable. For the `for_each_*` calls the re-raised panic is the one of the
//!   lowest-index panicking item, as in inline mode. Panic propagation requires `panic = "unwind"`;
//!   with `panic = "abort"` (this workspace's release profile) any panic aborts the process.
//!
//! What is timing-dependent (and must not feed simulation state): [`JobStats`],
//! [`Background::is_finished`] / [`Background::try_take`], and which thread ran what.
//!
//! # Example
//!
//! ```
//! use vx_jobs::JobSystem;
//!
//! let jobs = JobSystem::new(3);
//! let items: Vec<f32> = (0..10_000).map(|i| i as f32 * 0.25).collect();
//! let squares = jobs.for_each_ordered(&items, |x| x * x);
//! assert_eq!(squares[3], 0.5625);
//! let sum = jobs.map_reduce_ordered(&items, |x| *x, || 0.0f32, |a, b| a + b);
//! // Bit-identical to the inline baseline.
//! let inline = JobSystem::new(0).map_reduce_ordered(&items, |x| *x, || 0.0f32, |a, b| a + b);
//! assert_eq!(sum.to_bits(), inline.to_bits());
//!
//! // A fixed-latency job launched at tick 10, applied at tick 16.
//! let mut due = jobs.launch_fixed(16, || 6 * 7);
//! assert_eq!(due.take_at(15), None);
//! assert_eq!(due.take_at(16), Some(42));
//! ```
//!
//! # Unsafe code
//!
//! All `unsafe` code lives in the private `raw` module (the scoped fork-join protocol and its two
//! output adapters); the rest of the crate denies `unsafe_code`.

#![deny(unsafe_code)]
#![warn(missing_docs)]

mod config;
mod fixed;
mod pool;
mod raw;
mod reduce;
mod spin;
mod stats;

pub use config::{AUTO_CHUNK_COUNT, Chunking, DEFAULT_SPIN, JobConfig, Spin};
pub use fixed::{Background, Due};
pub use pool::{JobSystem, recommended_workers};
pub use reduce::REDUCE_BLOCK_LEN;
pub use stats::JobStats;
