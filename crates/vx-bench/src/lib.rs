//! `vx-bench`: the engine's zero-dependency benchmark harness (report 07 §6; ADR 0004).
//!
//! Four modes:
//!
//! - **`wall`**: wall-clock time. Each arm runs in `P ≥ 5` fresh processes (re-executions of the
//!   current binary marked by `VX_BENCH_CHILD`); each process warms up for ≥ 1 s and ≥ 10
//!   iterations, then takes `N ≥ 30` samples batched to ≥ 1 ms. A/B pairs are interleaved ABAB.
//!   The point estimate is the median of per-invocation medians with a hierarchical percentile
//!   bootstrap CI (B = 2000, fixed-seed SplitMix64); A/B pairs get a ratio-of-medians CI.
//! - **`icount`**: instruction counts and simulated cache misses. The benchmarked region is run
//!   N, 2N and 3N times in three `valgrind --tool=cachegrind` runs of the current binary;
//!   per-iteration counts are differences, so everything outside the region cancels exactly
//!   (no client requests needed); the 3N run checks linearity. Valgrind runs with `--vgdb=no`.
//!   Refuses AVX-512 builds.
//! - **`frames`**: tail statistics of [`frames::FrameRecord`] JSONL streams with exact
//!   order-statistic CIs and Clopper–Pearson hitch-rate bounds (binary `vx-bench-frames`).
//! - **`alloc`**: allocation counts through the opt-in counting global allocator
//!   [`alloc::CountingAlloc`] with per-tag counters set by a thread-local scope guard.
//!
//! Results are `vx-bench/1` JSON lines (report 07 §6.2) with machine, toolchain, git and load
//! provenance; `vx-bench-gate` compares two result sets. They go where `--out` (or
//! `VX_BENCH_OUT`) says; there is no default destination, and a benchmark binary run with no
//! arguments (as `cargo test` runs bench targets) measures and writes nothing ([`run`]).
//!
//! ```no_run
//! use vx_bench::{Params, black_box};
//!
//! fn main() {
//!     vx_bench::main(|r| {
//!         let data: Vec<u64> = (0..4096).collect();
//!         r.bench("example/sum", Params::new().uint("len", 4096), |b| {
//!             b.iter(|| black_box(&data).iter().sum::<u64>())
//!         });
//!     });
//! }
//! ```

#![warn(missing_docs)]

pub mod alloc;
mod alloc_unsafe;
pub mod cachegrind;
pub mod config;
pub mod frames;
pub mod gate;
pub mod json;
pub mod machine;
pub mod rng;
pub mod runner;
pub mod stats;

pub use config::{Config, Mode, Output};
pub use runner::{Bencher, Params, Runner, is_child, main, run, run_with_config};
pub use std::hint::black_box;
