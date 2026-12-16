//! M0 exit gate 3 (`docs/research/SYNTHESIS.md` §6, M0 row): the ordered combines of `vx-jobs`
//! give one bit pattern across separate process runs with 1-7 workers, several chunkings and
//! schedule fuzzing, and that pattern is the one of the inline (`workers = 0`) reference.
//!
//! Record: `docs/benchmarks/0004-m0-vx-jobs-1000-runs.md`. Driver that runs this example as 1,000
//! separate processes and counts distinct digests: `tools/m0/gate3-jobs-1000.sh`.
//!
//! # One process run (`--run K`)
//!
//! The same workload (below) is computed by
//!
//! * an independent sequential implementation that does not call `vx-jobs` at all (the
//!   documented reduction shape written from its recursive definition, plain loops for maps),
//! * the inline reference: a `JobSystem` with `workers = 0`, no schedule fuzzing,
//!   `Chunking::Auto` (items on the caller, in item order),
//! * 60 configurations, each with a fresh `JobSystem`: `workers` 1..=7 x 4 chunkings x schedule
//!   fuzzing off / on (56), plus `workers = 0` with fuzzing on for each chunking (4). The fuzz
//!   seed is [`fuzz_seed`]`(K, workers, chunking index)`; the idle spin mode is chosen by `K % 3`
//!   ([`spin_for_run`]) so that the park/wake path is exercised too.
//!
//! Every computation feeds all its result bit patterns, in a fixed order with section tags, into
//! XXH64 (seed 0): one digest per computation. The run `digest` is XXH64 of the 60 configuration
//! digests (8 bytes little-endian each, in configuration order); `expected` is the same hash of
//! 60 copies of the inline `reference` digest. Output: one JSON line. The `run`, `sched` and
//! `diag` fields differ between runs by design (`diag` holds `JobStats` counters, which depend on
//! thread timing, including `worker_chunks`, the chunks run by worker threads per configuration);
//! every other field must be identical in every run.
//!
//! # Workload
//!
//! All data comes from fixed seeds and does not depend on the run index.
//!
//! * (a) `map_reduce_ordered_with` sums of 2^20, 4099 and 1000 `f32` values over a wide exponent
//!   range (magnitudes in [2^-24, 2^24), random signs). Their bits depend on the association
//!   order: `--selftest` computes other association orders and shows different bits. With
//!   `TWO_PHASE_BLOCKS_PER_THREAD = 4` in `src/pool.rs` as of this example, 4099 values (17
//!   blocks) take the fused path at 1-3 workers and the two-phase path at 4-7 workers, and 1000
//!   values (4 blocks) the two-phase path at every worker count. Plus a non-associative,
//!   non-commutative `u64` combine with an index-dependent map, which exposes the exact tree.
//! * (b) ordered maps: `for_each_ordered_with` into a `Vec<u32>` (hashed in item order),
//!   `map_indices` into owned `Vec<Vec<u32>>` values (the results-need-drop path),
//!   `for_each_mut_with`, and `for_each_chunk_mut` with a fixed 777-element chunk (chained values
//!   within each chunk).
//! * (c) nested calls: an ordered map whose items run an inner `f32` reduction and an inner
//!   ordered map; a reduction whose map is itself a parallel reduction; three levels (ordered map,
//!   ordered map, reduction).
//!
//! `--control` appends a deliberately unordered computation (the negative control): partial `f32`
//! sums of 4096-value chunks are added to one shared `AtomicU32` (`f32` bits, compare-and-swap)
//! in completion order. This breaks the determinism contract on purpose (the closure is not a
//! pure function of its arguments). The driver repeats `--run 0 --control` with identical
//! arguments, so the fuzz seeds are the same in every control process and only thread timing can
//! differ; it must observe more than one digest.
//!
//! # Other modes
//!
//! * `--selftest`: XXH64 against the published sanity vectors; other association orders of the
//!   2^20-value sum give other bits; swapping two items of the ordered map changes its digest;
//!   schedule fuzzing permutes the chunk order; the control depends on the order of its
//!   additions; the inline reference equals the independent implementation. Prints one JSON line
//!   and exits with status 1 if any check fails.
//! * `--list-configs [--run K]`: the configuration order of `config_digests` (with the fuzz seeds
//!   of run `K`), one JSON line.

use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, Ordering};

use vx_jobs::{Chunking, DEFAULT_SPIN, JobConfig, JobStats, JobSystem, REDUCE_BLOCK_LEN, Spin};

// ------------------------------------------------------------------------------------------------
// Workload sizes and seeds
// ------------------------------------------------------------------------------------------------

/// The `f32` data set: the 2^20-value sum of the gate.
const BIG_LEN: usize = 1 << 20;
/// Lengths of the `f32` sums (prefixes of the data set).
const SUM_LENS: [usize; 3] = [BIG_LEN, 4099, 1000];
/// The `u64` data set.
const U64_LEN: usize = 65_539;
/// Lengths of the non-associative `u64` chains.
const CHAIN_LENS: [usize; 2] = [U64_LEN, 1000];
/// Multiplier of the non-associative, non-commutative combine `a * K + b`.
const CHAIN_K: u64 = 0x0000_0100_0000_01B3;
const MAP_LEN: usize = 1 << 16;
const OWNED_LEN: usize = 5000;
const MUT_LEN: usize = 1 << 16;
const PREFIX_CHUNK: usize = 777;
const NEST_OUTER: usize = 32;
const NEST_INNER: usize = 4096;
const NEST_INNER_MAP: usize = 1024;
const NEST2_OUTER: usize = 64;
const NEST2_INNER: usize = 2048;
const NEST3_FAN: usize = 8;
const NEST3_INNER: usize = 2048;
/// Values per partial sum of the negative control.
const CONTROL_CHUNK: usize = 4096;

const F32_SEED: u64 = 0x6761_7465_332d_6633; // "gate3-f3"
const U64_SEED: u64 = 0x6761_7465_332d_7536; // "gate3-u6"
const FUZZ_SEED_BASE: u64 = 0x6761_7465_332d_667a; // "gate3-fz"

/// Chunkings of the configurations: the default, one item per chunk, a length that is not a
/// multiple of the reduction block, and a length that makes several calls a single (inline) chunk.
const CHUNKINGS: [Chunking; 4] =
    [Chunking::Auto, Chunking::Len(1), Chunking::Len(1000), Chunking::Len(1 << 16)];
const CHUNKING_NAMES: [&str; 4] = ["auto", "len_1", "len_1000", "len_65536"];
const MAX_WORKERS: usize = 7;

// ------------------------------------------------------------------------------------------------
// XXH64 (from the xxHash specification; checked against the published sanity vectors by
// `--selftest`, the same vectors `vx-core`'s implementation is tested with)
// ------------------------------------------------------------------------------------------------

const P1: u64 = 0x9E37_79B1_85EB_CA87;
const P2: u64 = 0xC2B2_AE3D_27D4_EB4F;
const P3: u64 = 0x1656_67B1_9E37_79F9;
const P4: u64 = 0x85EB_CA77_C2B2_AE63;
const P5: u64 = 0x27D4_EB2F_1656_67C5;

fn read64(b: &[u8]) -> u64 {
    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

fn read32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

fn xxh_round(acc: u64, input: u64) -> u64 {
    acc.wrapping_add(input.wrapping_mul(P2)).rotate_left(31).wrapping_mul(P1)
}

fn xxh_merge(acc: u64, val: u64) -> u64 {
    (acc ^ xxh_round(0, val)).wrapping_mul(P1).wrapping_add(P4)
}

fn xxh_finalize(mut acc: u64, mut tail: &[u8]) -> u64 {
    while tail.len() >= 8 {
        acc ^= xxh_round(0, read64(tail));
        acc = acc.rotate_left(27).wrapping_mul(P1).wrapping_add(P4);
        tail = &tail[8..];
    }
    if tail.len() >= 4 {
        acc ^= u64::from(read32(tail)).wrapping_mul(P1);
        acc = acc.rotate_left(23).wrapping_mul(P2).wrapping_add(P3);
        tail = &tail[4..];
    }
    for &b in tail {
        acc ^= u64::from(b).wrapping_mul(P5);
        acc = acc.rotate_left(11).wrapping_mul(P1);
    }
    acc ^= acc >> 33;
    acc = acc.wrapping_mul(P2);
    acc ^= acc >> 29;
    acc = acc.wrapping_mul(P3);
    acc ^ (acc >> 32)
}

/// Streaming XXH64: any split of the input gives the digest of the whole input.
struct Xxh64 {
    seed: u64,
    lanes: [u64; 4],
    buf: [u8; 32],
    buf_len: usize,
    total_len: u64,
}

impl Xxh64 {
    fn new(seed: u64) -> Self {
        Xxh64 {
            seed,
            lanes: [
                seed.wrapping_add(P1).wrapping_add(P2),
                seed.wrapping_add(P2),
                seed,
                seed.wrapping_sub(P1),
            ],
            buf: [0; 32],
            buf_len: 0,
            total_len: 0,
        }
    }

    fn consume_stripe(&mut self, stripe: &[u8]) {
        for (k, lane) in self.lanes.iter_mut().enumerate() {
            *lane = xxh_round(*lane, read64(&stripe[8 * k..]));
        }
    }

    fn update(&mut self, mut data: &[u8]) {
        self.total_len = self.total_len.wrapping_add(data.len() as u64);
        if self.buf_len > 0 {
            let take = (32 - self.buf_len).min(data.len());
            self.buf[self.buf_len..self.buf_len + take].copy_from_slice(&data[..take]);
            self.buf_len += take;
            data = &data[take..];
            if self.buf_len < 32 {
                return;
            }
            let stripe = self.buf;
            self.consume_stripe(&stripe);
            self.buf_len = 0;
        }
        while data.len() >= 32 {
            self.consume_stripe(&data[..32]);
            data = &data[32..];
        }
        self.buf[..data.len()].copy_from_slice(data);
        self.buf_len = data.len();
    }

    fn digest(&self) -> u64 {
        let mut acc = if self.total_len >= 32 {
            let v = &self.lanes;
            let mut acc = v[0]
                .rotate_left(1)
                .wrapping_add(v[1].rotate_left(7))
                .wrapping_add(v[2].rotate_left(12))
                .wrapping_add(v[3].rotate_left(18));
            for &lane in v {
                acc = xxh_merge(acc, lane);
            }
            acc
        } else {
            self.seed.wrapping_add(P5)
        };
        acc = acc.wrapping_add(self.total_len);
        xxh_finalize(acc, &self.buf[..self.buf_len])
    }
}

fn xxh64(data: &[u8], seed: u64) -> u64 {
    let mut h = Xxh64::new(seed);
    h.update(data);
    h.digest()
}

/// XXH64 (seed 0) of the little-endian bytes of `digests`, in order.
fn digest_of(digests: &[u64]) -> u64 {
    let bytes: Vec<u8> = digests.iter().flat_map(|d| d.to_le_bytes()).collect();
    xxh64(&bytes, 0)
}

/// Result bit patterns go into XXH64 in a fixed order; sections are tagged with their length so
/// that different result layouts cannot produce the same byte stream.
struct Sink(Xxh64);

impl Sink {
    fn new() -> Self {
        Sink(Xxh64::new(0))
    }

    fn section(&mut self, tag: u32, len: usize) {
        self.0.update(&tag.to_le_bytes());
        self.0.update(&(len as u64).to_le_bytes());
    }

    fn u32(&mut self, v: u32) {
        self.0.update(&v.to_le_bytes());
    }

    fn u64(&mut self, v: u64) {
        self.0.update(&v.to_le_bytes());
    }

    fn digest(&self) -> u64 {
        self.0.digest()
    }
}

// ------------------------------------------------------------------------------------------------
// Data
// ------------------------------------------------------------------------------------------------

/// SplitMix64 finaliser (counter-based: no sequential state).
fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// An `f32` built from bits: random sign, exponent uniform over 48 binades (magnitude in
/// [2^-24, 2^24)), random mantissa. Finite and normal; no libm.
fn wide_f32(i: usize) -> f32 {
    let h = mix(F32_SEED ^ mix(i as u64));
    let sign = ((h & 1) as u32) << 31;
    let exponent = (127 - 24 + ((h >> 1) % 48) as u32) << 23;
    let mantissa = ((h >> 8) as u32) & 0x007F_FFFF;
    f32::from_bits(sign | exponent | mantissa)
}

struct Data {
    f32s: Vec<f32>,
    u64s: Vec<u64>,
}

impl Data {
    fn new() -> Self {
        Data {
            f32s: (0..BIG_LEN).map(wide_f32).collect(),
            u64s: (0..U64_LEN).map(|i| mix(U64_SEED ^ mix(i as u64))).collect(),
        }
    }
}

fn add_f32(a: f32, b: f32) -> f32 {
    a + b
}

/// Neither associative nor commutative: any change of the combine tree changes the result.
fn chain(a: u64, b: u64) -> u64 {
    a.wrapping_mul(CHAIN_K).wrapping_add(b)
}

// ------------------------------------------------------------------------------------------------
// Executors: the job system under test and an independent sequential implementation
// ------------------------------------------------------------------------------------------------

/// The parallel operations the workload uses.
trait Exec: Sync {
    fn map_indices<R, F>(&self, count: usize, f: F) -> Vec<R>
    where
        R: Send,
        F: Fn(usize) -> R + Sync;

    fn map_ordered<I, R, F>(&self, items: &[I], f: F) -> Vec<R>
    where
        I: Sync,
        R: Send,
        F: Fn(usize, &I) -> R + Sync;

    fn map_reduce<I, R, M, C>(&self, items: &[I], map: M, identity: fn() -> R, combine: C) -> R
    where
        I: Sync,
        R: Send + Clone,
        M: Fn(usize, &I) -> R + Sync,
        C: Fn(R, R) -> R + Sync;

    fn for_each_mut<T, F>(&self, items: &mut [T], f: F)
    where
        T: Send,
        F: Fn(usize, &mut T) + Sync;

    fn for_each_chunk_mut<T, F>(&self, items: &mut [T], chunk_len: usize, f: F)
    where
        T: Send,
        F: Fn(usize, &mut [T]) + Sync;
}

/// A `JobSystem` with one chunking for every call (nested calls included).
struct Pool<'a> {
    jobs: &'a JobSystem,
    chunking: Chunking,
}

impl Exec for Pool<'_> {
    fn map_indices<R, F>(&self, count: usize, f: F) -> Vec<R>
    where
        R: Send,
        F: Fn(usize) -> R + Sync,
    {
        self.jobs.map_indices(count, self.chunking, f)
    }

    fn map_ordered<I, R, F>(&self, items: &[I], f: F) -> Vec<R>
    where
        I: Sync,
        R: Send,
        F: Fn(usize, &I) -> R + Sync,
    {
        self.jobs.for_each_ordered_with(items, self.chunking, f)
    }

    fn map_reduce<I, R, M, C>(&self, items: &[I], map: M, identity: fn() -> R, combine: C) -> R
    where
        I: Sync,
        R: Send + Clone,
        M: Fn(usize, &I) -> R + Sync,
        C: Fn(R, R) -> R + Sync,
    {
        self.jobs.map_reduce_ordered_with(items, self.chunking, map, identity, combine)
    }

    fn for_each_mut<T, F>(&self, items: &mut [T], f: F)
    where
        T: Send,
        F: Fn(usize, &mut T) + Sync,
    {
        self.jobs.for_each_mut_with(items, self.chunking, f);
    }

    fn for_each_chunk_mut<T, F>(&self, items: &mut [T], chunk_len: usize, f: F)
    where
        T: Send,
        F: Fn(usize, &mut [T]) + Sync,
    {
        self.jobs.for_each_chunk_mut(items, chunk_len, f);
    }
}

/// Plain loops and the documented reduction shape; does not call `vx-jobs`.
struct Sequential;

impl Exec for Sequential {
    fn map_indices<R, F>(&self, count: usize, f: F) -> Vec<R>
    where
        R: Send,
        F: Fn(usize) -> R + Sync,
    {
        (0..count).map(f).collect()
    }

    fn map_ordered<I, R, F>(&self, items: &[I], f: F) -> Vec<R>
    where
        I: Sync,
        R: Send,
        F: Fn(usize, &I) -> R + Sync,
    {
        items.iter().enumerate().map(|(i, x)| f(i, x)).collect()
    }

    fn map_reduce<I, R, M, C>(&self, items: &[I], map: M, identity: fn() -> R, combine: C) -> R
    where
        I: Sync,
        R: Send + Clone,
        M: Fn(usize, &I) -> R + Sync,
        C: Fn(R, R) -> R + Sync,
    {
        let mapped: Vec<R> = items.iter().enumerate().map(|(i, x)| map(i, x)).collect();
        blocked_tree(&mapped, REDUCE_BLOCK_LEN, &combine).unwrap_or_else(identity)
    }

    fn for_each_mut<T, F>(&self, items: &mut [T], f: F)
    where
        T: Send,
        F: Fn(usize, &mut T) + Sync,
    {
        for (i, x) in items.iter_mut().enumerate() {
            f(i, x);
        }
    }

    fn for_each_chunk_mut<T, F>(&self, items: &mut [T], chunk_len: usize, f: F)
    where
        T: Send,
        F: Fn(usize, &mut [T]) + Sync,
    {
        let chunk_len = chunk_len.max(1);
        for (k, chunk) in items.chunks_mut(chunk_len).enumerate() {
            f(k * chunk_len, chunk);
        }
    }
}

/// The documented shape of `map_reduce_ordered` (the crate's `src/reduce.rs` module docs), written
/// from its recursive definition, with the block length as a parameter: consecutive blocks of
/// `block` values are left-folded from their first value, then the block values are combined by
/// the left-aligned pairwise tree over power-of-two ranges. `None` for no values.
fn blocked_tree<R: Clone>(values: &[R], block: usize, combine: &impl Fn(R, R) -> R) -> Option<R> {
    if values.is_empty() {
        return None;
    }
    let blocks: Vec<R> =
        values.chunks(block).map(|c| c[1..].iter().cloned().fold(c[0].clone(), combine)).collect();
    fn rec<R: Clone>(b: &[R], lo: usize, hi: usize, size: usize, combine: &impl Fn(R, R) -> R) -> R {
        if size == 1 {
            return b[lo].clone();
        }
        let mid = lo + size / 2;
        if mid >= hi {
            return rec(b, lo, hi, size / 2, combine);
        }
        combine(rec(b, lo, mid, size / 2, combine), rec(b, mid, hi, size / 2, combine))
    }
    Some(rec(&blocks, 0, blocks.len(), blocks.len().next_power_of_two(), combine))
}

// ------------------------------------------------------------------------------------------------
// The workload
// ------------------------------------------------------------------------------------------------

/// The ordered map of section (b): item order is part of the result.
fn ordered_map<E: Exec>(e: &E, d: &Data) -> Vec<u32> {
    e.map_ordered(&d.f32s[..MAP_LEN], |i, x| (x * 0.75 + i as f32).to_bits())
}

fn workload<E: Exec>(e: &E, d: &Data, control: bool) -> u64 {
    let mut s = Sink::new();

    // (a) Order-sensitive f32 sums.
    for &len in &SUM_LENS {
        let sum = e.map_reduce(&d.f32s[..len], |_, x| *x, || 0.0f32, add_f32);
        s.section(1, len);
        s.u32(sum.to_bits());
    }
    // (a) A non-associative, non-commutative combine with an index-dependent map.
    for &len in &CHAIN_LENS {
        let r = e.map_reduce(&d.u64s[..len], |i, x| x ^ i as u64, || 0u64, chain);
        s.section(2, len);
        s.u64(r);
    }

    // (b) Ordered map into a Vec whose order matters (hashed in item order).
    let mapped = ordered_map(e, d);
    s.section(3, mapped.len());
    for &bits in &mapped {
        s.u32(bits);
    }
    // (b) Owned results (the output path for results that need drop).
    let owned: Vec<Vec<u32>> = e
        .map_indices(OWNED_LEN, |i| (0..(i % 5) as u64).map(|k| mix(((i as u64) << 3) | k) as u32).collect());
    s.section(4, owned.len());
    for v in &owned {
        s.u64(v.len() as u64);
        for &x in v {
            s.u32(x);
        }
    }
    // (b) In-place updates: per item, then chained values inside fixed 777-element chunks.
    let mut cells = d.u64s[..MUT_LEN].to_vec();
    e.for_each_mut(&mut cells, |i, x| *x = mix(*x ^ i as u64));
    e.for_each_chunk_mut(&mut cells, PREFIX_CHUNK, |start, chunk| {
        let mut acc = start as u64;
        for x in chunk.iter_mut() {
            acc = chain(acc, *x);
            *x = acc;
        }
    });
    s.section(5, cells.len());
    for &x in &cells {
        s.u64(x);
    }

    // (c) Nested: an ordered map whose items run an inner reduction and an inner ordered map.
    let nested: Vec<(u32, u64)> = e.map_indices(NEST_OUTER, |o| {
        let sum = e.map_reduce(&d.f32s[o * NEST_INNER..(o + 1) * NEST_INNER], |_, x| *x, || 0.0f32, add_f32);
        let inner =
            e.map_ordered(&d.u64s[o * NEST_INNER_MAP..(o + 1) * NEST_INNER_MAP], |i, x| mix(x ^ i as u64));
        (sum.to_bits(), inner.iter().fold(0u64, |a, &b| chain(a, b)))
    });
    s.section(6, nested.len());
    for &(sum, folded) in &nested {
        s.u32(sum);
        s.u64(folded);
    }
    // (c) A reduction whose map is itself a parallel reduction.
    let units = vec![(); NEST2_OUTER];
    let sum_of_sums = e.map_reduce(
        &units,
        |o, _| e.map_reduce(&d.f32s[o * NEST2_INNER..(o + 1) * NEST2_INNER], |_, x| *x, || 0.0f32, add_f32),
        || 0.0f32,
        add_f32,
    );
    s.section(7, units.len());
    s.u32(sum_of_sums.to_bits());
    // (c) Three levels: ordered map, ordered map, reduction.
    let three: Vec<Vec<u32>> = e.map_indices(NEST3_FAN, |a| {
        e.map_indices(NEST3_FAN, |b| {
            let k = a * NEST3_FAN + b;
            e.map_reduce(&d.f32s[k * NEST3_INNER..(k + 1) * NEST3_INNER], |_, x| *x, || 0.0f32, add_f32)
                .to_bits()
        })
    });
    s.section(8, three.len());
    for row in &three {
        for &bits in row {
            s.u32(bits);
        }
    }

    // (d) Negative control only: deliberately unordered accumulation.
    if control {
        s.section(9, BIG_LEN / CONTROL_CHUNK);
        s.u32(unordered_control(e, d));
    }
    s.digest()
}

/// The negative control: partial sums added to a shared atomic in completion order. Breaks the
/// determinism contract on purpose (the closure has shared mutable state).
fn unordered_control<E: Exec>(e: &E, d: &Data) -> u32 {
    let acc = AtomicU32::new(0.0f32.to_bits());
    let _: Vec<()> = e.map_indices(BIG_LEN / CONTROL_CHUNK, |c| {
        let part = d.f32s[c * CONTROL_CHUNK..(c + 1) * CONTROL_CHUNK].iter().fold(0.0f32, |a, &x| a + x);
        // `fetch_update` retries until its compare-and-swap succeeds, so it always returns `Ok`.
        let _ = acc.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |bits| {
            Some((f32::from_bits(bits) + part).to_bits())
        });
    });
    acc.into_inner()
}

// ------------------------------------------------------------------------------------------------
// Configurations
// ------------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
struct Config {
    workers: usize,
    chunking_index: usize,
    fuzz: Option<u64>,
}

/// Schedule fuzz seed of a configuration of run `run`.
fn fuzz_seed(run: u64, workers: usize, chunking_index: usize) -> u64 {
    mix(FUZZ_SEED_BASE ^ (run << 16) ^ ((workers as u64) << 8) ^ chunking_index as u64)
}

/// The configurations of run `run`, in `config_digests` order.
fn configs(run: u64) -> Vec<Config> {
    let mut v = Vec::new();
    for workers in 1..=MAX_WORKERS {
        for chunking_index in 0..CHUNKINGS.len() {
            for fuzzed in [false, true] {
                let fuzz = fuzzed.then(|| fuzz_seed(run, workers, chunking_index));
                v.push(Config { workers, chunking_index, fuzz });
            }
        }
    }
    for chunking_index in 0..CHUNKINGS.len() {
        v.push(Config { workers: 0, chunking_index, fuzz: Some(fuzz_seed(run, 0, chunking_index)) });
    }
    v
}

/// Idle spin mode of run `run` (the same for all its configurations).
fn spin_for_run(run: u64) -> (Spin, &'static str) {
    match run % 3 {
        0 => (DEFAULT_SPIN, "default_30us"),
        1 => (Spin::None, "none"),
        _ => (Spin::Iterations(64), "iterations_64"),
    }
}

/// Timing-dependent diagnostics (never compared): sums over the configurations with workers, and
/// the chunks run by worker threads per configuration.
///
/// `JobSystem::stats` is read when the workload returns, before the `JobSystem` is dropped. A
/// worker adds its chunk count to the statistics only after it marked those chunks finished (which
/// lets the call return), so a count that a worker has not added yet when `stats` is read (most
/// likely from the workload's last parallel calls) is missing: `chunks_by_workers` and
/// `worker_chunks` are lower bounds. `parallel_calls`, `inline_calls` and `chunks_by_callers` are
/// counted by the calling thread before its call returns and are exact.
#[derive(Default)]
struct Diag {
    /// Chunks of published calls run by worker threads, per configuration in `config_digests`
    /// order (0 for the `workers = 0` configurations).
    worker_chunks: Vec<u64>,
    parallel_configs: u64,
    parallel_configs_with_worker_chunks: u64,
    parallel_calls: u64,
    inline_calls: u64,
    chunks_by_callers: u64,
    chunks_by_workers: u64,
    worker_parks: u64,
}

impl Diag {
    fn add(&mut self, cfg: &Config, st: &JobStats) {
        self.worker_chunks.push(st.chunks_by_workers);
        if cfg.workers == 0 {
            return;
        }
        self.parallel_configs += 1;
        self.parallel_configs_with_worker_chunks += u64::from(st.chunks_by_workers > 0);
        self.parallel_calls += st.parallel_calls;
        self.inline_calls += st.inline_calls;
        self.chunks_by_callers += st.chunks_by_callers;
        self.chunks_by_workers += st.chunks_by_workers;
        self.worker_parks += st.worker_parks;
    }

    fn json(&self) -> String {
        let worker_chunks: Vec<String> = self.worker_chunks.iter().map(u64::to_string).collect();
        format!(
            "{{\"parallel_configs\":{},\"parallel_configs_with_worker_chunks\":{},\"parallel_calls\":{},\
             \"inline_calls\":{},\"chunks_by_callers\":{},\"chunks_by_workers\":{},\"worker_parks\":{},\
             \"worker_chunks\":[{}]}}",
            self.parallel_configs,
            self.parallel_configs_with_worker_chunks,
            self.parallel_calls,
            self.inline_calls,
            self.chunks_by_callers,
            self.chunks_by_workers,
            self.worker_parks,
            worker_chunks.join(",")
        )
    }
}

fn hex(v: u64) -> String {
    format!("\"{v:016x}\"")
}

// ------------------------------------------------------------------------------------------------
// Modes
// ------------------------------------------------------------------------------------------------

fn run_mode(run: u64, control: bool) {
    let data = Data::new();
    let independent = workload(&Sequential, &data, control);
    let reference = {
        let inline = JobSystem::new(0);
        workload(&Pool { jobs: &inline, chunking: Chunking::Auto }, &data, control)
    };
    let (spin, spin_name) = spin_for_run(run);
    let configs = configs(run);
    let mut digests = Vec::with_capacity(configs.len());
    let mut diag = Diag::default();
    for cfg in &configs {
        let jobs =
            JobSystem::with_config(JobConfig::new(cfg.workers).with_spin(spin).with_schedule_fuzz(cfg.fuzz));
        digests.push(workload(
            &Pool { jobs: &jobs, chunking: CHUNKINGS[cfg.chunking_index] },
            &data,
            control,
        ));
        diag.add(cfg, &jobs.stats());
    }
    let matching = digests.iter().filter(|&&d| d == reference).count();
    let config_digests: Vec<String> = digests.iter().map(|&d| hex(d)).collect();
    println!(
        "{{\"mode\":\"{}\",\"run\":{run},\"digest\":{},\"expected\":{},\"reference\":{},\"independent\":{},\
         \"configs\":{},\"configs_matching_reference\":{matching},\"config_digests\":[{}],\
         \"sched\":{{\"spin\":\"{spin_name}\"}},\"diag\":{}}}",
        if control { "control" } else { "ordered" },
        hex(digest_of(&digests)),
        hex(digest_of(&vec![reference; configs.len()])),
        hex(reference),
        hex(independent),
        configs.len(),
        config_digests.join(","),
        diag.json()
    );
}

fn list_configs(run: Option<u64>) {
    let entries: Vec<String> = configs(run.unwrap_or(0))
        .iter()
        .enumerate()
        .map(|(index, cfg)| {
            let seed = match (run, cfg.fuzz) {
                (Some(_), Some(seed)) => format!(",\"fuzz_seed\":{}", hex(seed)),
                _ => String::new(),
            };
            format!(
                "{{\"index\":{index},\"workers\":{},\"chunking\":\"{}\",\"fuzz\":{}{seed}}}",
                cfg.workers,
                CHUNKING_NAMES[cfg.chunking_index],
                cfg.fuzz.is_some()
            )
        })
        .collect();
    println!("[{}]", entries.join(","));
}

/// The byte buffer of the xxHash sanity test (`xxhsum` self-test).
fn sanity_buffer(len: usize) -> Vec<u8> {
    let mut g: u64 = 2_654_435_761;
    (0..len)
        .map(|_| {
            let b = (g >> 56) as u8;
            g = g.wrapping_mul(11_400_714_785_074_694_797);
            b
        })
        .collect()
}

/// Published XXH64 sanity vectors: (length, seed, digest).
const XXH64_VECTORS: [(usize, u64, u64); 8] = [
    (0, 0, 0xEF46_DB37_51D8_E999),
    (0, 2_654_435_761, 0xAC75_FDA2_929B_17EF),
    (1, 0, 0xE934_A84A_DB05_2768),
    (1, 2_654_435_761, 0x5014_6076_43A9_B4C3),
    (14, 0, 0x8282_DCC4_994E_35C8),
    (14, 2_654_435_761, 0xC3BD_6BF6_3DEB_6DF0),
    (222, 0, 0xB641_AE8C_B691_C174),
    (222, 2_654_435_761, 0x20CB_8AB7_AE10_C14A),
];

/// Blocks of `chunk` values left-folded from 0.0, then the partials left-folded from 0.0: the
/// result of "sum per chunk, then combine the chunks in chunk order".
fn chunk_partials_fold(x: &[f32], chunk: usize) -> f32 {
    x.chunks(chunk).map(|c| c.iter().fold(0.0f32, |a, &b| a + b)).fold(0.0f32, |a, b| a + b)
}

fn selftest() -> bool {
    let mut failures: Vec<String> = Vec::new();
    let mut check = |name: &str, pass: bool| {
        if !pass {
            failures.push(name.to_string());
        }
        pass
    };

    // 1. XXH64: published vectors, one-shot and fed in pieces.
    let buf = sanity_buffer(222);
    let mut vectors_ok = 0;
    for (len, seed, want) in XXH64_VECTORS {
        let mut pieces_ok = true;
        for piece in [1usize, 3, 7, 31, 32, 33] {
            let mut h = Xxh64::new(seed);
            for p in buf[..len].chunks(piece) {
                h.update(p);
            }
            pieces_ok &= h.digest() == want;
        }
        if check(
            &format!("xxh64 vector len {len} seed {seed}"),
            xxh64(&buf[..len], seed) == want && pieces_ok,
        ) {
            vectors_ok += 1;
        }
    }

    // 2. The 2^20-value sum depends on the association order. The documented shape is computed by
    //    the independent implementation and by vx-jobs inline; every variant below associates
    //    differently and must give other bits.
    let data = Data::new();
    let x = &data.f32s[..];
    let documented = blocked_tree(x, REDUCE_BLOCK_LEN, &add_f32).unwrap_or(0.0);
    let inline = JobSystem::new(0).map_reduce_ordered(x, |v| *v, || 0.0f32, add_f32);
    check(
        "vx-jobs inline sum equals the independent documented shape",
        inline.to_bits() == documented.to_bits(),
    );
    let block_values: Vec<f32> =
        x.chunks(REDUCE_BLOCK_LEN).map(|c| c[1..].iter().fold(c[0], |a, &b| a + b)).collect();
    let variants: Vec<(&str, f32)> = vec![
        ("left fold from 0.0 in item order", x.iter().fold(0.0f32, |a, &b| a + b)),
        ("left fold from 0.0 in reverse item order", x.iter().rev().fold(0.0f32, |a, &b| a + b)),
        ("pairwise tree over single values (block length 1)", blocked_tree(x, 1, &add_f32).unwrap_or(0.0)),
        ("blocks of 128, same tree", blocked_tree(x, 128, &add_f32).unwrap_or(0.0)),
        ("blocks of 512, same tree", blocked_tree(x, 512, &add_f32).unwrap_or(0.0)),
        (
            "blocks of 256, block values left-folded (no tree)",
            block_values[1..].iter().fold(block_values[0], |a, &b| a + b),
        ),
        ("chunks of 8192 (Auto chunk length) summed, partials left-folded", chunk_partials_fold(x, 8192)),
        ("chunks of 1000 summed, partials left-folded", chunk_partials_fold(x, 1000)),
    ];
    let mut patterns: Vec<u32> = variants.iter().map(|(_, v)| v.to_bits()).collect();
    patterns.push(documented.to_bits());
    patterns.sort_unstable();
    patterns.dedup();
    let mut variant_json = Vec::new();
    for (name, value) in &variants {
        let differs = value.to_bits() != documented.to_bits();
        check(&format!("variant differs: {name}"), differs);
        variant_json.push(format!(
            "{{\"association\":\"{name}\",\"bits\":\"{:08x}\",\"value\":{value:e},\"differs_from_documented\":{differs}}}",
            value.to_bits()
        ));
    }

    // 3. The ordered map's order matters: swapping two adjacent items changes its digest.
    let mapped = ordered_map(&Sequential, &data);
    let hash_u32s = |v: &[u32]| {
        let mut s = Sink::new();
        for &b in v {
            s.u32(b);
        }
        s.digest()
    };
    let mut swapped = mapped.clone();
    let swap_at = (0..swapped.len() - 1).find(|&i| swapped[i] != swapped[i + 1]).unwrap_or(0);
    swapped.swap(swap_at, swap_at + 1);
    let map_in_order = hash_u32s(&mapped);
    let map_swapped = hash_u32s(&swapped);
    check("swapping two items changes the ordered-map digest", map_in_order != map_swapped);

    // 4. Schedule fuzzing permutes the chunk order (inline mode, where the order is deterministic).
    let chunk_order = |fuzz: Option<u64>| {
        let jobs = JobSystem::with_config(JobConfig::new(0).with_schedule_fuzz(fuzz));
        let seen = Mutex::new(Vec::new());
        let _: Vec<()> = jobs
            .map_indices(64, Chunking::Len(1), |i| seen.lock().unwrap_or_else(|e| e.into_inner()).push(i));
        seen.into_inner().unwrap_or_else(|e| e.into_inner())
    };
    let identity: Vec<usize> = (0..64).collect();
    let plain = chunk_order(None);
    let fuzz_a = chunk_order(Some(fuzz_seed(0, 0, 0)));
    let fuzz_b = chunk_order(Some(fuzz_seed(1, 0, 0)));
    let is_permutation = |v: &[usize]| {
        let mut s = v.to_vec();
        s.sort_unstable();
        s == identity
    };
    check("without fuzzing, inline chunks run in item order", plain == identity);
    check("fuzzed chunk order is a permutation", is_permutation(&fuzz_a) && is_permutation(&fuzz_b));
    check("fuzzed chunk order is not the item order", fuzz_a != identity && fuzz_b != identity);
    check("different fuzz seeds give different chunk orders", fuzz_a != fuzz_b);
    let first = |v: &[usize]| v[..12].iter().map(usize::to_string).collect::<Vec<_>>().join(",");

    // 5. The control depends on the order of its additions (computed sequentially: chunk order
    //    versus reversed chunk order).
    let partials: Vec<f32> = x.chunks(CONTROL_CHUNK).map(|c| c.iter().fold(0.0f32, |a, &b| a + b)).collect();
    let control_in_order = partials.iter().fold(0.0f32, |a, &b| a + b);
    let control_reversed = partials.iter().rev().fold(0.0f32, |a, &b| a + b);
    check(
        "the control's result depends on the order of its additions",
        control_in_order.to_bits() != control_reversed.to_bits(),
    );
    check(
        "inline control (item order) equals the sequential control",
        unordered_control(&Pool { jobs: &JobSystem::new(0), chunking: Chunking::Auto }, &data)
            == control_in_order.to_bits(),
    );

    // 6. Inline reference equals the independent implementation, in both modes.
    let inline_jobs = JobSystem::new(0);
    let inline_pool = Pool { jobs: &inline_jobs, chunking: Chunking::Auto };
    let ordered_ref = workload(&inline_pool, &data, false);
    let ordered_ind = workload(&Sequential, &data, false);
    let control_ref = workload(&inline_pool, &data, true);
    let control_ind = workload(&Sequential, &data, true);
    check("ordered workload: inline reference equals independent", ordered_ref == ordered_ind);
    check("control workload: inline reference equals independent", control_ref == control_ind);

    let pass = failures.is_empty();
    let failure_json: Vec<String> = failures.iter().map(|f| format!("\"{f}\"")).collect();
    println!(
        "{{\"selftest\":\"{}\",\"failures\":[{}],\
         \"target_features\":{{\"avx2\":{},\"fma\":{},\"bmi2\":{},\"avx512f\":{}}},\
         \"xxh64_published_vectors_passed\":{vectors_ok},\"xxh64_published_vectors\":{},\
         \"order_dependence\":{{\"values\":{},\"documented_shape_bits\":\"{:08x}\",\"documented_shape_value\":{documented:e},\
         \"vx_jobs_inline_bits\":\"{:08x}\",\"variants\":[{}],\"distinct_bit_patterns_incl_documented\":{}}},\
         \"ordered_map_swap\":{{\"swapped_index\":{swap_at},\"digest_in_order\":{},\"digest_swapped\":{}}},\
         \"fuzz_chunk_order_inline_first12\":{{\"none\":\"{}\",\"seed_a\":\"{}\",\"seed_b\":\"{}\"}},\
         \"control_sequential\":{{\"chunk_order_bits\":\"{:08x}\",\"reversed_chunk_order_bits\":\"{:08x}\"}},\
         \"workload_digests\":{{\"ordered_reference\":{},\"ordered_independent\":{},\"control_reference\":{},\"control_independent\":{}}}}}",
        if pass { "pass" } else { "FAIL" },
        failure_json.join(","),
        cfg!(target_feature = "avx2"),
        cfg!(target_feature = "fma"),
        cfg!(target_feature = "bmi2"),
        cfg!(target_feature = "avx512f"),
        XXH64_VECTORS.len(),
        x.len(),
        documented.to_bits(),
        inline.to_bits(),
        variant_json.join(","),
        patterns.len(),
        hex(map_in_order),
        hex(map_swapped),
        first(&plain),
        first(&fuzz_a),
        first(&fuzz_b),
        control_in_order.to_bits(),
        control_reversed.to_bits(),
        hex(ordered_ref),
        hex(ordered_ind),
        hex(control_ref),
        hex(control_ind)
    );
    pass
}

const USAGE: &str = "usage: determinism_runs --run <K> [--control] | --selftest | --list-configs [--run <K>]";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut run: Option<u64> = None;
    let mut control = false;
    let mut selftest_mode = false;
    let mut list = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--run" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<u64>().ok()) {
                    Some(k) if k < (1 << 40) => run = Some(k),
                    _ => {
                        eprintln!("--run needs an integer below 2^40\n{USAGE}");
                        return ExitCode::from(2);
                    }
                }
            }
            "--control" => control = true,
            "--selftest" => selftest_mode = true,
            "--list-configs" => list = true,
            other => {
                eprintln!("unknown argument {other:?}\n{USAGE}");
                return ExitCode::from(2);
            }
        }
        i += 1;
    }
    match (selftest_mode, list, run) {
        (true, false, None) if !control => {
            if selftest() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        (false, true, _) if !control => {
            list_configs(run);
            ExitCode::SUCCESS
        }
        (false, false, Some(k)) => {
            run_mode(k, control);
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
