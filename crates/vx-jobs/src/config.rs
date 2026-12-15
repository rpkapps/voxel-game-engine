//! Configuration: worker count, idle spinning, background-thread cap, chunking, schedule fuzzing.

use std::time::Duration;

/// Number of chunks [`Chunking::Auto`] aims for, independent of the worker count.
///
/// `Auto` splits `n` items into chunks of `ceil(n / AUTO_CHUNK_COUNT)` items (at least 1), so the
/// chunk boundaries are a function of `n` only. 128 chunks give every thread of a 16-core machine
/// about 8 claims, which keeps the tail imbalance small when one core is stolen by another process.
pub const AUTO_CHUNK_COUNT: usize = 128;

/// Default busy-wait time of an idle thread before it blocks (report 06 section 6.3: ~30 us).
pub const DEFAULT_SPIN: Spin = Spin::Duration(Duration::from_micros(30));

/// How long an idle thread busy-waits for new work before it blocks in the kernel.
///
/// Applies to idle workers (waiting for new work) and to a calling thread that waits for chunks
/// still running on other threads. Spinning only affects latency and CPU use, never results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spin {
    /// Block immediately.
    None,
    /// Poll at most this many times, with [`std::hint::spin_loop`] between polls.
    ///
    /// Independent of wall-clock time, so behaviour under valgrind does not depend on its
    /// slowdown (critique `engineering-ai.md` E12). The duration of one poll depends on the CPU
    /// (the x86 `pause` instruction takes between ~10 and ~140 cycles depending on the model).
    Iterations(u32),
    /// Poll until this much wall-clock time has passed (the clock is read every 32 polls).
    Duration(Duration),
}

/// How a parallel call splits its items into chunks.
///
/// Chunk boundaries are a static decomposition of the item range; chunks are claimed dynamically
/// by whichever thread is free, through one atomic counter per call. The chunking never changes
/// results: [`JobSystem::for_each_ordered`](crate::JobSystem::for_each_ordered) stores results by
/// item index, and [`JobSystem::map_reduce_ordered`](crate::JobSystem::map_reduce_ordered) uses a
/// combine tree that depends on the item count only.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Chunking {
    /// `ceil(n / AUTO_CHUNK_COUNT)` items per chunk (at least 1). Depends on `n` only.
    #[default]
    Auto,
    /// Exactly this many consecutive items per chunk (the last chunk may be shorter). `0` is
    /// treated as `1`.
    Len(usize),
}

impl Chunking {
    /// Chunk length in items for `count` items.
    pub(crate) fn chunk_len(self, count: usize) -> usize {
        match self {
            Chunking::Auto => count.div_ceil(AUTO_CHUNK_COUNT).max(1),
            Chunking::Len(len) => len.max(1),
        }
    }
}

/// Construction parameters of a [`JobSystem`](crate::JobSystem).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JobConfig {
    /// Number of worker threads in addition to the calling thread. `0` runs everything inline on
    /// the calling thread, in item order (the deterministic, single-threaded baseline).
    pub workers: usize,
    /// Idle spinning before blocking. Default: [`DEFAULT_SPIN`] (30 us).
    pub spin: Spin,
    /// Maximum number of workers that may run background jobs (fixed-latency and low-priority)
    /// at the same time. Default: `max(1, workers - 1)`, so with 2 or more workers at least one
    /// worker is always free for fork-join calls. Values above `workers` act as `workers`. `0`
    /// means background jobs are not queued and never run on workers; they run on the thread that
    /// takes their result ([`Due::take_at`](crate::Due::take_at),
    /// [`Background::wait`](crate::Background::wait)), and a detached background job never runs.
    pub background_threads: usize,
    /// Schedule fuzzing for determinism tests (report 07, N4). When `Some(seed)`, the chunks of
    /// every fork-join call are claimed in a pseudo-random order derived from the seed and a
    /// per-call counter, also in inline mode. Results must not change; this setting exists to
    /// prove that. Costs one allocation of `n_chunks` indices per call.
    pub schedule_fuzz: Option<u64>,
}

impl JobConfig {
    /// Default configuration for `workers` worker threads.
    pub fn new(workers: usize) -> Self {
        JobConfig {
            workers,
            spin: DEFAULT_SPIN,
            background_threads: workers.saturating_sub(1).max(1),
            schedule_fuzz: None,
        }
    }

    /// Returns the configuration with `spin` replaced.
    pub fn with_spin(mut self, spin: Spin) -> Self {
        self.spin = spin;
        self
    }

    /// Returns the configuration with `background_threads` replaced.
    pub fn with_background_threads(mut self, background_threads: usize) -> Self {
        self.background_threads = background_threads;
        self
    }

    /// Returns the configuration with `schedule_fuzz` replaced.
    pub fn with_schedule_fuzz(mut self, seed: Option<u64>) -> Self {
        self.schedule_fuzz = seed;
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn auto_chunking_depends_on_count_only() {
        assert_eq!(Chunking::Auto.chunk_len(0), 1);
        assert_eq!(Chunking::Auto.chunk_len(1), 1);
        assert_eq!(Chunking::Auto.chunk_len(128), 1);
        assert_eq!(Chunking::Auto.chunk_len(129), 2);
        assert_eq!(Chunking::Auto.chunk_len(1 << 24), (1 << 24) / 128);
        assert_eq!(Chunking::Len(0).chunk_len(10), 1);
        assert_eq!(Chunking::Len(7).chunk_len(10), 7);
        assert_eq!(Chunking::Len(usize::MAX).chunk_len(10), usize::MAX);
    }

    #[test]
    fn default_background_cap_leaves_one_worker_free() {
        assert_eq!(JobConfig::new(0).background_threads, 1);
        assert_eq!(JobConfig::new(1).background_threads, 1);
        assert_eq!(JobConfig::new(2).background_threads, 1);
        assert_eq!(JobConfig::new(4).background_threads, 3);
        assert_eq!(JobConfig::new(8).spin, DEFAULT_SPIN);
    }
}
