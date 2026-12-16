//! Hashing: XXH64, a platform-stable [`Hasher`], and a fast deterministic hasher for maps.
//!
//! * [`xxh64`] / [`Xxh64`]: XXH64 implemented from the xxHash specification
//!   (`doc/xxhash_spec.md` in the xxHash repository), verified against the published sanity
//!   vectors. Use it for content hashes, persisted data and state-hash lanes.
//! * [`StableHasher`]: a [`Hasher`] whose output is the XXH64 (seed 0 by default) of a byte
//!   stream in which every integer is written as **fixed-width little-endian** bytes. `usize`
//!   and `isize` are always written as 8 bytes (`u64`/`i64`), so the same values hash the same on
//!   32-bit and 64-bit and on little- and big-endian targets.
//! * [`FxHasher`] with [`FxHashMap`] / [`FxHashSet`]: a fast multiply-rotate hasher (FxHash
//!   style, as used inside rustc) with no random state, for in-memory maps.
//!
//! # Determinism warning for maps
//!
//! [`FxHashMap`] and [`FxHashSet`] have no per-process random seed, so their iteration order is
//! reproducible for the same insertion/removal sequence on the same build. It is still an
//! artifact of the hash function, the table capacity and the std version: **iteration order of a
//! hash map or set must never influence simulation state** (AGENTS.md rule 4). Iterate a
//! `BTreeMap`, a sorted `Vec`, or sort the keys first when order matters.
//!
//! # Stability of `Hash` impls
//!
//! [`StableHasher`] fixes the encoding of the primitive `write_*` calls. What std's `Hash` impls
//! *write* for composite types (e.g. a `str` writes its bytes then `0xFF`; slices write their
//! length as a `usize` first) is a std implementation detail that could change between Rust
//! releases. For hashes that are persisted or compared across builds, write the fields explicitly
//! with the `write_*` methods instead of relying on `#[derive(Hash)]`.
//!
//! **Integer slices and arrays bypass the fixed-width little-endian encoding.** std hashes a
//! `[u16]`, `[u32]`, `[u64]`, `[usize]`, `Vec<i32>`, `[u64; N]`, ... (any slice or array of a
//! primitive integer type) by passing the elements' in-memory bytes to [`Hasher::write`] in one
//! call (`Hash::hash_slice`), so those bytes are native-endian and `usize`/`isize` elements are
//! native-width. A `Hasher` cannot tell these bytes apart from a `&[u8]`, so `StableHasher` cannot
//! correct them: a `#[derive(Hash)]` type containing such a field hashes differently on big-endian
//! or 32-bit targets. Hash such fields element by element (`for &v in s { state.write_u32(v) }`),
//! as this crate's [`BitSet`](crate::BitSet) and [`Bits512`](crate::Bits512) do (test
//! `std_integer_slices_hash_as_raw_bytes` checks that std still behaves this way).

use core::hash::{BuildHasherDefault, Hasher};
use std::collections::{HashMap, HashSet};

const P1: u64 = 0x9E37_79B1_85EB_CA87;
const P2: u64 = 0xC2B2_AE3D_27D4_EB4F;
const P3: u64 = 0x1656_67B1_9E37_79F9;
const P4: u64 = 0x85EB_CA77_C2B2_AE63;
const P5: u64 = 0x27D4_EB2F_1656_67C5;

#[inline(always)]
fn read64(b: &[u8]) -> u64 {
    u64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]])
}

#[inline(always)]
fn read32(b: &[u8]) -> u32 {
    u32::from_le_bytes([b[0], b[1], b[2], b[3]])
}

#[inline(always)]
fn round(acc: u64, input: u64) -> u64 {
    acc.wrapping_add(input.wrapping_mul(P2)).rotate_left(31).wrapping_mul(P1)
}

#[inline(always)]
fn merge_round(acc: u64, val: u64) -> u64 {
    (acc ^ round(0, val)).wrapping_mul(P1).wrapping_add(P4)
}

/// Hashes the final (< 32 byte) tail and applies the avalanche.
#[inline]
fn finalize(mut acc: u64, mut tail: &[u8]) -> u64 {
    while tail.len() >= 8 {
        acc ^= round(0, read64(tail));
        acc = acc.rotate_left(27).wrapping_mul(P1).wrapping_add(P4);
        tail = &tail[8..];
    }
    if tail.len() >= 4 {
        acc ^= (read32(tail) as u64).wrapping_mul(P1);
        acc = acc.rotate_left(23).wrapping_mul(P2).wrapping_add(P3);
        tail = &tail[4..];
    }
    for &b in tail {
        acc ^= (b as u64).wrapping_mul(P5);
        acc = acc.rotate_left(11).wrapping_mul(P1);
    }
    acc ^= acc >> 33;
    acc = acc.wrapping_mul(P2);
    acc ^= acc >> 29;
    acc = acc.wrapping_mul(P3);
    acc ^ (acc >> 32)
}

#[inline]
fn converge(v: &[u64; 4]) -> u64 {
    let mut acc = v[0]
        .rotate_left(1)
        .wrapping_add(v[1].rotate_left(7))
        .wrapping_add(v[2].rotate_left(12))
        .wrapping_add(v[3].rotate_left(18));
    for &x in v {
        acc = merge_round(acc, x);
    }
    acc
}

#[inline]
fn init_lanes(seed: u64) -> [u64; 4] {
    [seed.wrapping_add(P1).wrapping_add(P2), seed.wrapping_add(P2), seed, seed.wrapping_sub(P1)]
}

#[inline]
fn consume_stripe(v: &mut [u64; 4], stripe: &[u8]) {
    v[0] = round(v[0], read64(&stripe[0..]));
    v[1] = round(v[1], read64(&stripe[8..]));
    v[2] = round(v[2], read64(&stripe[16..]));
    v[3] = round(v[3], read64(&stripe[24..]));
}

/// One-shot XXH64 of `data` with `seed`.
pub fn xxh64(data: &[u8], seed: u64) -> u64 {
    let len = data.len() as u64;
    let mut rest = data;
    let mut acc = if data.len() >= 32 {
        let mut v = init_lanes(seed);
        while rest.len() >= 32 {
            consume_stripe(&mut v, &rest[..32]);
            rest = &rest[32..];
        }
        converge(&v)
    } else {
        seed.wrapping_add(P5)
    };
    acc = acc.wrapping_add(len);
    finalize(acc, rest)
}

/// Streaming XXH64. Feeding data in any split gives the same digest as [`xxh64`].
#[derive(Clone, Debug)]
pub struct Xxh64 {
    seed: u64,
    lanes: [u64; 4],
    buf: [u8; 32],
    buf_len: usize,
    total_len: u64,
}

impl Xxh64 {
    /// A new hasher state.
    pub const fn new(seed: u64) -> Self {
        Self {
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

    /// Appends `data`.
    pub fn update(&mut self, mut data: &[u8]) {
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
            consume_stripe(&mut self.lanes, &stripe);
            self.buf_len = 0;
        }
        while data.len() >= 32 {
            consume_stripe(&mut self.lanes, &data[..32]);
            data = &data[32..];
        }
        self.buf[..data.len()].copy_from_slice(data);
        self.buf_len = data.len();
    }

    /// The digest of everything appended so far (the state is not consumed).
    pub fn digest(&self) -> u64 {
        let mut acc = if self.total_len >= 32 { converge(&self.lanes) } else { self.seed.wrapping_add(P5) };
        acc = acc.wrapping_add(self.total_len);
        finalize(acc, &self.buf[..self.buf_len])
    }

    /// Resets to the empty state with the original seed.
    pub fn reset(&mut self) {
        *self = Self::new(self.seed);
    }
}

/// A [`Hasher`] with a platform-independent result: XXH64 of the written byte stream, with
/// integers encoded as fixed-width little-endian (`usize`/`isize` as 8 bytes).
///
/// The encoding covers the `write_*` calls only. std's `Hash` impls for integer slices and arrays
/// call [`Hasher::write`] with the raw in-memory (native-endian, native-width) bytes, which no
/// `Hasher` can re-encode; see the [module docs](self#stability-of-hash-impls).
///
/// ```
/// use std::hash::Hasher;
/// use vx_core::{xxh64, StableHasher};
/// let mut h = StableHasher::new();
/// h.write_u32(7);
/// h.write_usize(1);
/// let mut bytes = 7u32.to_le_bytes().to_vec();
/// bytes.extend(1u64.to_le_bytes());
/// assert_eq!(h.finish(), xxh64(&bytes, 0));
/// ```
#[derive(Clone, Debug)]
pub struct StableHasher(Xxh64);

impl StableHasher {
    /// A hasher with seed 0.
    pub const fn new() -> Self {
        Self(Xxh64::new(0))
    }

    /// A hasher with the given XXH64 seed.
    pub const fn with_seed(seed: u64) -> Self {
        Self(Xxh64::new(seed))
    }
}

impl Default for StableHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl Hasher for StableHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0.digest()
    }
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }
    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.0.update(&[i]);
    }
    #[inline]
    fn write_u16(&mut self, i: u16) {
        self.0.update(&i.to_le_bytes());
    }
    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.0.update(&i.to_le_bytes());
    }
    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.0.update(&i.to_le_bytes());
    }
    #[inline]
    fn write_u128(&mut self, i: u128) {
        self.0.update(&i.to_le_bytes());
    }
    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.0.update(&(i as u64).to_le_bytes());
    }
    #[inline]
    fn write_i8(&mut self, i: i8) {
        self.write_u8(i as u8);
    }
    #[inline]
    fn write_i16(&mut self, i: i16) {
        self.write_u16(i as u16);
    }
    #[inline]
    fn write_i32(&mut self, i: i32) {
        self.write_u32(i as u32);
    }
    #[inline]
    fn write_i64(&mut self, i: i64) {
        self.write_u64(i as u64);
    }
    #[inline]
    fn write_i128(&mut self, i: i128) {
        self.write_u128(i as u128);
    }
    #[inline]
    fn write_isize(&mut self, i: isize) {
        self.write_u64(i as i64 as u64);
    }
}

/// Hashes `value` with a fresh [`StableHasher`] (see its caveat about std `Hash` impls).
pub fn stable_hash<T: core::hash::Hash + ?Sized>(value: &T) -> u64 {
    let mut h = StableHasher::new();
    value.hash(&mut h);
    h.finish()
}

const FX_K: u64 = 0x517c_c1b7_2722_0a95;
const FOLD_K: u64 = 0x9E37_79B9_7F4A_7C15;

/// Fast deterministic hasher for in-memory hash maps.
///
/// Per 64-bit word: `h = (h.rotate_left(5) ^ word) * K` (FxHash, as in rustc). `finish` then
/// applies a folded multiply, `hi ^ lo` of the 128-bit product `h * K2`, so that every output
/// bit depends on every input bit. Plain FxHash lets the low bits (which std's `HashMap` uses to
/// pick buckets) depend only on low input bits: 1024 keys `i << 54` all land in one bucket of a
/// 1024-bucket table (see `fx_low_bits_depend_on_high_input_bits`). Always 64-bit, independent
/// of the target's pointer width. Not DoS-resistant; not for persisted hashes (use
/// [`StableHasher`]).
#[derive(Clone, Copy, Debug, Default)]
pub struct FxHasher {
    hash: u64,
}

impl FxHasher {
    #[inline(always)]
    fn add(&mut self, word: u64) {
        self.hash = (self.hash.rotate_left(5) ^ word).wrapping_mul(FX_K);
    }
}

impl Hasher for FxHasher {
    #[inline]
    fn finish(&self) -> u64 {
        let p = self.hash as u128 * FOLD_K as u128;
        (p >> 64) as u64 ^ p as u64
    }
    #[inline]
    fn write(&mut self, mut bytes: &[u8]) {
        while bytes.len() >= 8 {
            self.add(read64(bytes));
            bytes = &bytes[8..];
        }
        if bytes.len() >= 4 {
            self.add(read32(bytes) as u64);
            bytes = &bytes[4..];
        }
        if bytes.len() >= 2 {
            self.add(u16::from_le_bytes([bytes[0], bytes[1]]) as u64);
            bytes = &bytes[2..];
        }
        if let Some(&b) = bytes.first() {
            self.add(b as u64);
        }
    }
    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.add(i as u64);
    }
    #[inline]
    fn write_u16(&mut self, i: u16) {
        self.add(i as u64);
    }
    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.add(i as u64);
    }
    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.add(i);
    }
    #[inline]
    fn write_u128(&mut self, i: u128) {
        self.add(i as u64);
        self.add((i >> 64) as u64);
    }
    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64);
    }
}

/// `BuildHasher` for [`FxHasher`] (no random state).
pub type FxBuildHasher = BuildHasherDefault<FxHasher>;

/// `HashMap` with [`FxHasher`]. **Iteration order must never influence simulation state**; see
/// the [module docs](self).
pub type FxHashMap<K, V> = HashMap<K, V, FxBuildHasher>;

/// `HashSet` with [`FxHasher`]. **Iteration order must never influence simulation state**; see
/// the [module docs](self).
pub type FxHashSet<K> = HashSet<K, FxBuildHasher>;

#[cfg(test)]
mod tests {
    use super::*;
    use core::hash::Hash;

    /// The xxHash sanity buffer: `byteGen = PRIME32; buf[i] = byteGen >> 56; byteGen *= PRIME64`.
    fn sanity_buffer(len: usize) -> Vec<u8> {
        let mut g: u64 = 2654435761;
        (0..len)
            .map(|_| {
                let b = (g >> 56) as u8;
                g = g.wrapping_mul(11400714785074694797);
                b
            })
            .collect()
    }

    /// Published XXH64 sanity vectors (xxHash `xxhsum` self-test): (length, seed, digest).
    const VECTORS: [(usize, u64, u64); 8] = [
        (0, 0, 0xEF46DB3751D8E999),
        (0, 2654435761, 0xAC75FDA2929B17EF),
        (1, 0, 0xE934A84ADB052768),
        (1, 2654435761, 0x5014607643A9B4C3),
        (14, 0, 0x8282DCC4994E35C8),
        (14, 2654435761, 0xC3BD6BF63DEB6DF0),
        (222, 0, 0xB641AE8CB691C174),
        (222, 2654435761, 0x20CB8AB7AE10C14A),
    ];

    #[test]
    fn xxh64_published_vectors() {
        let buf = sanity_buffer(222);
        for (len, seed, want) in VECTORS {
            assert_eq!(xxh64(&buf[..len], seed), want, "len {len} seed {seed}");
            let mut s = Xxh64::new(seed);
            s.update(&buf[..len]);
            assert_eq!(s.digest(), want);
        }
    }

    #[test]
    fn streaming_matches_one_shot_for_all_splits() {
        let buf = sanity_buffer(300);
        for len in [0usize, 1, 3, 4, 7, 8, 15, 31, 32, 33, 63, 64, 65, 100, 255, 300] {
            let want = xxh64(&buf[..len], 42);
            for split in [1usize, 2, 3, 5, 7, 13, 31, 32, 33, 64] {
                let mut s = Xxh64::new(42);
                for chunk in buf[..len].chunks(split) {
                    s.update(chunk);
                }
                assert_eq!(s.digest(), want, "len {len} split {split}");
                assert_eq!(s.digest(), want, "digest must not consume state");
            }
            let mut s = Xxh64::new(42);
            s.update(&buf[..len / 2]);
            s.update(&[]);
            s.update(&buf[len / 2..len]);
            assert_eq!(s.digest(), want);
            s.reset();
            assert_eq!(s.digest(), xxh64(&[], 42));
        }
    }

    #[test]
    fn stable_hasher_encodes_fixed_width_le() {
        let mut h = StableHasher::new();
        h.write_u8(1);
        h.write_u16(0x0203);
        h.write_u32(0x0405_0607);
        h.write_u64(0x0809_0A0B_0C0D_0E0F);
        h.write_u128(1);
        h.write_usize(5);
        h.write_isize(-1);
        h.write_i32(-2);
        h.write(b"xyz");
        let mut bytes = vec![1u8, 3, 2, 7, 6, 5, 4, 0x0F, 0x0E, 0x0D, 0x0C, 0x0B, 0x0A, 9, 8];
        bytes.extend(1u128.to_le_bytes());
        bytes.extend(5u64.to_le_bytes());
        bytes.extend([0xFF; 8]);
        bytes.extend((-2i32).to_le_bytes());
        bytes.extend(b"xyz");
        assert_eq!(h.finish(), xxh64(&bytes, 0));
        let mut a = StableHasher::new();
        a.write_usize(123);
        let mut b = StableHasher::new();
        b.write_u64(123);
        assert_eq!(a.finish(), b.finish());
        assert_eq!(StableHasher::with_seed(9).finish(), xxh64(&[], 9));
    }

    #[test]
    fn stable_hash_golden() {
        // Golden values: fail if the encoding or XXH64 changes.
        #[derive(Hash)]
        struct S {
            a: u32,
            b: i64,
            c: [u8; 3],
        }
        let mut h = StableHasher::new();
        h.write_u32(1);
        h.write_i64(-2);
        h.write_usize(3); // std's array/slice Hash writes the length first
        h.write(&[3, 4, 5]);
        let golden = h.finish();
        assert_eq!(golden, 0x75A4_B8DE_0222_A9EE);
        // The derived Hash writes the same stream (with today's std).
        assert_eq!(stable_hash(&S { a: 1, b: -2, c: [3, 4, 5] }), golden);
        assert_eq!(stable_hash(&0u64), xxh64(&[0; 8], 0));
    }

    /// Records the `Hasher` calls a `Hash` impl makes.
    #[derive(Default)]
    struct Recorder(Vec<String>);
    impl Hasher for Recorder {
        fn finish(&self) -> u64 {
            0
        }
        fn write(&mut self, bytes: &[u8]) {
            self.0.push(format!("write {bytes:?}"));
        }
        fn write_u32(&mut self, v: u32) {
            self.0.push(format!("u32 {v}"));
        }
        fn write_usize(&mut self, v: usize) {
            self.0.push(format!("usize {v}"));
        }
    }

    /// Backs the module-doc warning: std hashes integer slices and arrays (here `[u32]`, `Vec<u32>`
    /// and `[u32; 2]`) as one `write` of their in-memory bytes (after a `usize` length), not as
    /// per-element `write_u32` calls, so `StableHasher` sees native-endian bytes.
    #[test]
    fn std_integer_slices_hash_as_raw_bytes() {
        let raw: Vec<u8> = [1u32, 0x0102_0304].iter().flat_map(|v| v.to_ne_bytes()).collect();
        let want = vec!["usize 2".to_string(), format!("write {raw:?}")];
        let mut r = Recorder::default();
        [1u32, 0x0102_0304][..].hash(&mut r);
        assert_eq!(r.0, want);
        let mut r = Recorder::default();
        vec![1u32, 0x0102_0304].hash(&mut r);
        assert_eq!(r.0, want);
        let mut r = Recorder::default();
        [1u32, 0x0102_0304].hash(&mut r);
        assert_eq!(r.0, want);
        // A scalar goes through `write_u32`, which `StableHasher` encodes little-endian.
        let mut r = Recorder::default();
        7u32.hash(&mut r);
        assert_eq!(r.0, ["u32 7"]);
    }

    #[test]
    fn fx_hasher_golden_and_deterministic() {
        let h = |v: u64| {
            let mut f = FxHasher::default();
            f.write_u64(v);
            f.finish()
        };
        let fold = |x: u64| {
            let p = x as u128 * FOLD_K as u128;
            (p >> 64) as u64 ^ p as u64
        };
        assert_eq!(h(0), 0);
        assert_eq!(h(1), fold(FX_K));
        assert_eq!(h(0x1234), fold(0x1234u64.wrapping_mul(FX_K)));
        let mut f = FxHasher::default();
        f.write(b"hello world!");
        let mut g = FxHasher::default();
        g.write_u64(u64::from_le_bytes(*b"hello wo"));
        g.write_u32(u32::from_le_bytes(*b"rld!"));
        assert_eq!(f.finish(), g.finish());
        // usize is always hashed as u64.
        let mut a = FxHasher::default();
        a.write_usize(77);
        assert_eq!(a.finish(), h(77));
    }

    #[test]
    fn fx_low_bits_depend_on_high_input_bits() {
        // For every shift s, 1024 keys `i << s` must spread over the low 10 bits used for bucket
        // selection (random hashing gives ~647 distinct values; the measured minimum over all
        // shifts with this finisher is 265; plain FxHash with or without a final rotation
        // collapses to 1 for large shifts).
        let mut worst = usize::MAX;
        for shift in 0..=54 {
            let mut seen = std::collections::BTreeSet::new();
            for i in 0..1024u64 {
                let mut f = FxHasher::default();
                f.write_u64(i << shift);
                seen.insert(f.finish() & 1023);
            }
            worst = worst.min(seen.len());
        }
        assert!(worst >= 200, "only {worst} distinct low-bit patterns");
    }

    #[test]
    fn fx_map_works_and_is_reproducible() {
        let build = || {
            let mut m: FxHashMap<u64, u32> = FxHashMap::default();
            for i in 0..1000u64 {
                m.insert(i.wrapping_mul(0x9E37_79B9_7F4A_7C15), i as u32);
            }
            for i in (0..1000u64).step_by(3) {
                m.remove(&i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            }
            m
        };
        let (a, b) = (build(), build());
        assert_eq!(a.len(), 666);
        // Same op sequence, same build: same iteration order (no random state).
        assert!(a.iter().zip(b.iter()).all(|(x, y)| x == y));
        let s: FxHashSet<&str> = ["a", "b", "a"].into_iter().collect();
        assert_eq!(s.len(), 2);
        let mut sh = StableHasher::new();
        "abc".hash(&mut sh);
        assert_ne!(sh.finish(), 0);
    }

    /// `cargo test -p vx-core --release -- --ignored --nocapture timing_hash`
    #[test]
    #[ignore]
    fn timing_hash() {
        let data = sanity_buffer(1 << 20);
        let t = std::time::Instant::now();
        let mut acc = 0;
        for i in 0..200 {
            acc ^= xxh64(std::hint::black_box(&data), i);
        }
        std::hint::black_box(acc);
        let secs = t.elapsed().as_secs_f64();
        println!("xxh64: {:.2} GB/s", 200.0 * data.len() as f64 / secs / 1e9);
    }
}
