//! Counter-based deterministic random numbers.
//!
//! # Generator
//!
//! [`rng64`] is a pure function of `(seed, tick, stream, index)`: there is no hidden state, so
//! any system can draw the random numbers it needs for a given tick in any order, on any thread,
//! and get the same values (AGENTS.md rule 4). It is built on **Philox4x32-10** (Salmon, Moraes,
//! Dror, Shaw: "Parallel random numbers: as easy as 1, 2, 3", SC 2011), a 10-round
//! multiply/xor bijection on a 128-bit counter under a 64-bit key that passes TestU01 BigCrush.
//! [`philox4x32_10`] reproduces the published Random123 known-answer vectors (see tests).
//!
//! Input mapping (all little-endian 32-bit words):
//!
//! ```text
//! counter = [index_lo, index_hi, stream, tick_lo]
//! key     = [seed_lo, seed_hi ^ tick_hi]
//! rng64   = out[0] | out[1] << 32            (out = philox4x32_10(counter, key))
//! ```
//!
//! For a fixed seed the map `(tick, stream, index) -> (counter, key)` is injective, so no two
//! draws under one seed share a Philox input block. Across *different* seeds, `(seed, tick)` and
//! `(seed ^ (d << 32), tick ^ (d << 32))` collide; with 60 Hz ticks that needs a tick difference
//! of at least `2^32` ticks (2.27 years of simulation). The upper 64 bits of each block are not
//! used by [`rng64`].
//!
//! # Conventions
//!
//! * [`Rng`] draws `rng64(seed, tick, stream, 0)`, `rng64(.., 1)`, ... — one 64-bit value per
//!   draw, so its sequence can be reproduced (or skipped) with [`Rng::set_index`].
//! * Floats in `[0, 1)` use the top 53 (f64) or 24 (f32) bits: every value is an exact multiple
//!   of `2^-53` / `2^-24`, each with equal probability.
//! * Integer ranges use Lemire's multiply-and-reject method: exactly unbiased.
//! * Gaussian and direction sampling use [`crate::dmath`], so they are bit-reproducible.

use crate::dmath;
use glam::{Vec2, Vec3};

const PHILOX_M0: u64 = 0xD251_1F53;
const PHILOX_M1: u64 = 0xCD9E_8D57;
const PHILOX_W0: u32 = 0x9E37_79B9;
const PHILOX_W1: u32 = 0xBB67_AE85;

/// Philox4x32 with 10 rounds (Random123 `philox4x32_R(10, ctr, key)`).
#[inline]
pub fn philox4x32_10(ctr: [u32; 4], key: [u32; 2]) -> [u32; 4] {
    let mut c = ctr;
    let mut k = key;
    for round in 0..10 {
        if round > 0 {
            k[0] = k[0].wrapping_add(PHILOX_W0);
            k[1] = k[1].wrapping_add(PHILOX_W1);
        }
        let p0 = PHILOX_M0 * c[0] as u64;
        let p1 = PHILOX_M1 * c[2] as u64;
        c = [(p1 >> 32) as u32 ^ c[1] ^ k[0], p1 as u32, (p0 >> 32) as u32 ^ c[3] ^ k[1], p0 as u32];
    }
    c
}

/// Stateless 64-bit random value for `(seed, tick, stream, index)`; see the [module docs](self).
#[inline]
pub fn rng64(seed: u64, tick: u64, stream: u32, index: u64) -> u64 {
    let ctr = [index as u32, (index >> 32) as u32, stream, tick as u32];
    let key = [seed as u32, (seed >> 32) as u32 ^ (tick >> 32) as u32];
    let o = philox4x32_10(ctr, key);
    o[0] as u64 | (o[1] as u64) << 32
}

/// A small deterministic generator: a key `(seed, tick, stream)` plus a draw counter.
///
/// Draw `i` (counting from the index given at construction) is `rng64(seed, tick, stream, i)`.
/// Cloning an `Rng` duplicates its position; use distinct `stream`s for independent consumers.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Rng {
    seed: u64,
    tick: u64,
    stream: u32,
    index: u64,
}

impl Rng {
    /// Generator for `(seed, tick, stream)` starting at index 0.
    #[inline]
    pub const fn new(seed: u64, tick: u64, stream: u32) -> Self {
        Self { seed, tick, stream, index: 0 }
    }

    /// The index of the next draw.
    #[inline]
    pub const fn index(&self) -> u64 {
        self.index
    }

    /// Moves to an absolute draw index (O(1) skip-ahead or rewind).
    #[inline]
    pub fn set_index(&mut self, index: u64) {
        self.index = index;
    }

    /// The `(seed, tick, stream)` key.
    #[inline]
    pub const fn key(&self) -> (u64, u64, u32) {
        (self.seed, self.tick, self.stream)
    }

    /// Next 64 random bits.
    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        let v = rng64(self.seed, self.tick, self.stream, self.index);
        self.index = self.index.wrapping_add(1);
        v
    }

    /// Next 32 random bits (the upper half of one 64-bit draw).
    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// Uniform `f64` in `[0, 1)`: a multiple of `2^-53`.
    #[inline]
    pub fn next_f64(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// Uniform `f32` in `[0, 1)`: a multiple of `2^-24`.
    #[inline]
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 * (1.0 / (1u32 << 24) as f32)
    }

    /// Fair coin flip (top bit of one draw).
    #[inline]
    pub fn next_bool(&mut self) -> bool {
        (self.next_u64() >> 63) != 0
    }

    /// `true` with probability `p` (exactly `ceil(p * 2^53) / 2^53` for `p` in `[0, 1]`);
    /// `p <= 0` or NaN is never, `p >= 1` always.
    #[inline]
    pub fn chance(&mut self, p: f64) -> bool {
        self.next_f64() < p
    }

    /// Uniform integer in `[0, n)`, exactly unbiased (Lemire). Panics if `n == 0`.
    #[inline]
    #[track_caller]
    pub fn below_u32(&mut self, n: u32) -> u32 {
        assert!(n > 0, "Rng::below_u32: empty range");
        let mut m = (self.next_u32() as u64) * n as u64;
        if (m as u32) < n {
            let threshold = n.wrapping_neg() % n; // 2^32 mod n
            while (m as u32) < threshold {
                m = (self.next_u32() as u64) * n as u64;
            }
        }
        (m >> 32) as u32
    }

    /// Uniform integer in `[0, n)`, exactly unbiased (Lemire). Panics if `n == 0`.
    #[inline]
    #[track_caller]
    pub fn below_u64(&mut self, n: u64) -> u64 {
        assert!(n > 0, "Rng::below_u64: empty range");
        let mut m = (self.next_u64() as u128) * n as u128;
        if (m as u64) < n {
            let threshold = n.wrapping_neg() % n; // 2^64 mod n
            while (m as u64) < threshold {
                m = (self.next_u64() as u128) * n as u128;
            }
        }
        (m >> 64) as u64
    }

    /// Uniform integer in `[lo, hi)`. Panics if `lo >= hi`.
    #[inline]
    #[track_caller]
    pub fn range_i32(&mut self, lo: i32, hi: i32) -> i32 {
        assert!(lo < hi, "Rng::range_i32: empty range");
        lo.wrapping_add(self.below_u32(hi.wrapping_sub(lo) as u32) as i32)
    }

    /// Uniform integer in `[lo, hi)`. Panics if `lo >= hi`.
    #[inline]
    #[track_caller]
    pub fn range_i64(&mut self, lo: i64, hi: i64) -> i64 {
        assert!(lo < hi, "Rng::range_i64: empty range");
        lo.wrapping_add(self.below_u64(hi.wrapping_sub(lo) as u64) as i64)
    }

    /// Uniform integer in `[lo, hi)`. Panics if `lo >= hi`.
    #[inline]
    #[track_caller]
    pub fn range_u64(&mut self, lo: u64, hi: u64) -> u64 {
        assert!(lo < hi, "Rng::range_u64: empty range");
        lo + self.below_u64(hi - lo)
    }

    /// Uniform `f64` in `[lo, hi)` computed as `lo + (hi - lo) * u`; a draw that rounds up to
    /// `hi` is rejected and redrawn. Panics unless `lo < hi` and `hi - lo` is finite (so a range
    /// such as `-f64::MAX..f64::MAX`, whose width overflows, panics too).
    #[inline]
    #[track_caller]
    pub fn range_f64(&mut self, lo: f64, hi: f64) -> f64 {
        assert!(lo < hi && (hi - lo).is_finite(), "Rng::range_f64: invalid range");
        loop {
            let v = lo + (hi - lo) * self.next_f64();
            if v < hi {
                return v;
            }
        }
    }

    /// Uniform `f32` in `[lo, hi)`; see [`Rng::range_f64`].
    #[inline]
    #[track_caller]
    pub fn range_f32(&mut self, lo: f32, hi: f32) -> f32 {
        assert!(lo < hi && (hi - lo).is_finite(), "Rng::range_f32: invalid range");
        loop {
            let v = lo + (hi - lo) * self.next_f32();
            if v < hi {
                return v;
            }
        }
    }

    /// Two independent standard normal samples (Box–Muller with [`dmath`]; two draws).
    pub fn normal_pair_f64(&mut self) -> (f64, f64) {
        let u1 = 1.0 - self.next_f64(); // (0, 1]: ln is finite
        let u2 = self.next_f64();
        let r = dmath::sqrt(-2.0 * dmath::ln(u1));
        let (s, c) = dmath::sin_cos(core::f64::consts::TAU * u2);
        (r * c, r * s)
    }

    /// One standard normal sample (the first of [`Rng::normal_pair_f64`]; two draws).
    #[inline]
    pub fn normal_f64(&mut self) -> f64 {
        self.normal_pair_f64().0
    }

    /// Normal sample with the given mean and standard deviation.
    #[inline]
    pub fn gaussian_f64(&mut self, mean: f64, std_dev: f64) -> f64 {
        mean + std_dev * self.normal_f64()
    }

    /// Two independent standard normal samples in `f32` arithmetic (two draws). The tails are
    /// truncated at `sqrt(-2 ln 2^-24) ≈ 5.77` standard deviations.
    pub fn normal_pair_f32(&mut self) -> (f32, f32) {
        let u1 = 1.0 - self.next_f32();
        let u2 = self.next_f32();
        let r = dmath::sqrt(-2.0 * dmath::ln(u1));
        let (s, c) = dmath::sin_cos(core::f32::consts::TAU * u2);
        (r * c, r * s)
    }

    /// One standard normal `f32` sample (two draws).
    #[inline]
    pub fn normal_f32(&mut self) -> f32 {
        self.normal_pair_f32().0
    }

    /// Uniformly distributed unit vector in 2D (one draw).
    pub fn unit_vec2(&mut self) -> Vec2 {
        let (s, c) = dmath::sin_cos(core::f32::consts::TAU * self.next_f32());
        Vec2::new(c, s)
    }

    /// Uniformly distributed unit vector on the sphere (two draws; Archimedes' method:
    /// `z` uniform in `[-1, 1)`, azimuth uniform).
    pub fn unit_vec3(&mut self) -> Vec3 {
        let z = 2.0 * self.next_f32() - 1.0;
        let (s, c) = dmath::sin_cos(core::f32::consts::TAU * self.next_f32());
        let r = dmath::sqrt((1.0 - z * z).max(0.0));
        Vec3::new(r * c, r * s, z)
    }

    /// Shuffles `slice` uniformly (Fisher–Yates; `len - 1` draws).
    pub fn shuffle<T>(&mut self, slice: &mut [T]) {
        for i in (1..slice.len()).rev() {
            let j = self.below_u64(i as u64 + 1) as usize;
            slice.swap(i, j);
        }
    }

    /// A uniformly chosen element, or `None` if `slice` is empty (one draw if non-empty).
    pub fn choose<'a, T>(&mut self, slice: &'a [T]) -> Option<&'a T> {
        if slice.is_empty() { None } else { Some(&slice[self.below_u64(slice.len() as u64) as usize]) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Random123 `kat_vectors` for philox4x32 with 10 rounds: (counter, key, expected).
    const KAT: [([u32; 4], [u32; 2], [u32; 4]); 3] = [
        ([0, 0, 0, 0], [0, 0], [0x6627e8d5, 0xe169c58d, 0xbc57ac4c, 0x9b00dbd8]),
        ([u32::MAX; 4], [u32::MAX; 2], [0x408f276d, 0x41c83b0e, 0xa20bc7c6, 0x6d5451fd]),
        (
            [0x243f6a88, 0x85a308d3, 0x13198a2e, 0x03707344],
            [0xa4093822, 0x299f31d0],
            [0xd16cfe09, 0x94fdcceb, 0x5001e420, 0x24126ea1],
        ),
    ];

    #[test]
    fn philox_known_answers() {
        for (ctr, key, want) in KAT {
            assert_eq!(philox4x32_10(ctr, key), want);
        }
    }

    #[test]
    fn rng64_input_mapping() {
        let o = philox4x32_10([5, 6, 7, 8], [1, 2 ^ 9]);
        let v = rng64(0x0000_0002_0000_0001, 0x0000_0009_0000_0008, 7, 0x0000_0006_0000_0005);
        assert_eq!(v, o[0] as u64 | (o[1] as u64) << 32);
    }

    /// Golden values: any change to the generator or its input mapping fails here.
    #[test]
    fn rng64_golden() {
        let got: Vec<u64> = [
            (0, 0, 0, 0),
            (1, 0, 0, 0),
            (0, 1, 0, 0),
            (0, 0, 1, 0),
            (0, 0, 0, 1),
            (u64::MAX, u64::MAX, u32::MAX, u64::MAX),
            (0x1234_5678_9ABC_DEF0, 60 * 3600, 42, 1_000_000),
        ]
        .iter()
        .map(|&(s, t, st, i)| rng64(s, t, st, i))
        .collect();
        assert_eq!(got, GOLDEN_RNG64);
        let mut r = Rng::new(7, 11, 13);
        let seq: Vec<u64> = (0..4).map(|_| r.next_u64()).collect();
        assert_eq!(seq, GOLDEN_SEQ);
    }

    const GOLDEN_RNG64: [u64; 7] = [
        16242730742183356629,
        16504019988892878448,
        1389609246023119845,
        17333632219461522913,
        6679402142117448868,
        5388024112386244011,
        4109303437002362015,
    ];
    const GOLDEN_SEQ: [u64; 4] =
        [5583504109599798606, 9395458870383241991, 14492242705944548980, 17874087628103164869];

    /// FNV-1a digest of every derived `Rng` output (floats, ranges, Gaussian, unit vectors,
    /// shuffle, choose): pins the bit patterns, which `rng64_golden` alone does not (it only
    /// covers the raw 64-bit draws).
    fn derived_digest() -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |v: u64| {
            for b in v.to_le_bytes() {
                h = (h ^ b as u64).wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        let mut r = Rng::new(0xFEED, 42, 9);
        for i in 0..2000u64 {
            eat(r.next_u32() as u64);
            eat(r.next_f64().to_bits());
            eat(r.next_f32().to_bits() as u64);
            eat(r.next_bool() as u64);
            eat(r.chance(0.3) as u64);
            eat(r.below_u32(1 + (i as u32).wrapping_mul(2_654_435_761) % 1000) as u64);
            eat(r.below_u64((1u64 << 63) + (1 << 62) + i));
            eat(r.range_i32(-7, 1000) as u64);
            eat(r.range_i64(i64::MIN, i64::MAX) as u64);
            eat(r.range_u64(10, 10 + i + 1));
            eat(r.range_f64(-3.5, 2.25).to_bits());
            eat(r.range_f32(1.0, 1.0 + f32::EPSILON).to_bits() as u64);
            let (a, b) = r.normal_pair_f64();
            eat(a.to_bits());
            eat(b.to_bits());
            let (c, d) = r.normal_pair_f32();
            eat(c.to_bits() as u64 | (d.to_bits() as u64) << 32);
            eat(r.gaussian_f64(10.0, 2.0).to_bits());
            let v2 = r.unit_vec2();
            eat(v2.x.to_bits() as u64 | (v2.y.to_bits() as u64) << 32);
            let v3 = r.unit_vec3();
            eat(v3.x.to_bits() as u64 | (v3.y.to_bits() as u64) << 32);
            eat(v3.z.to_bits() as u64);
            let mut p = [0u8, 1, 2, 3, 4, 5, 6, 7, 8, 9];
            r.shuffle(&mut p);
            eat(u64::from_le_bytes(p[..8].try_into().unwrap()));
            eat(*r.choose(&[3u64, 5, 7, 11, 13]).unwrap());
        }
        eat(r.index());
        h
    }

    /// Generated with `derived_digest()` (see above); a change means some derived output changed.
    const GOLDEN_DERIVED: u64 = 0x9441_1DC5_899B_0FD2;

    #[test]
    fn derived_outputs_golden() {
        assert_eq!(derived_digest(), GOLDEN_DERIVED, "digest {:#018X}", derived_digest());
    }

    #[test]
    fn rng_matches_rng64_and_seeks() {
        let mut r = Rng::new(99, 5, 3);
        for i in 0..100 {
            assert_eq!(r.next_u64(), rng64(99, 5, 3, i));
        }
        r.set_index(10);
        assert_eq!(r.next_u64(), rng64(99, 5, 3, 10));
        assert_eq!(r.index(), 11);
        assert_eq!(r.key(), (99, 5, 3));
    }

    // ---------------------------------------------------------------------------------------
    // Statistical battery. Thresholds are ~6 sigma (or the chi-square equivalent), so with
    // the fixed seeds a correct generator passes deterministically, while each deliberately
    // broken generator below fails at least one test.
    // ---------------------------------------------------------------------------------------

    const SAMPLES: usize = 1 << 18;

    /// Chi-square statistic of 256 buckets of byte `shift/8` against the uniform distribution.
    fn chi2_bytes(xs: &[u64], shift: u32) -> f64 {
        let mut b = [0u64; 256];
        for &x in xs {
            b[((x >> shift) & 0xff) as usize] += 1;
        }
        let e = xs.len() as f64 / 256.0;
        b.iter().map(|&o| (o as f64 - e) * (o as f64 - e) / e).sum()
    }

    /// 255 degrees of freedom: mean 255, sd 22.6; accept [255 - 6 sd, 255 + 6 sd].
    fn chi2_ok(c: f64) -> bool {
        (119.0..=391.0).contains(&c)
    }

    fn battery(xs: &[u64]) -> Vec<(&'static str, bool)> {
        let n = xs.len() as f64;
        let mut res = Vec::new();
        // Bit balance: each bit set with frequency 1/2 (sd = 0.5/sqrt(n)).
        let tol = 6.0 * 0.5 / n.sqrt();
        let balanced = (0..64).all(|bit| {
            let ones = xs.iter().filter(|&&x| (x >> bit) & 1 == 1).count() as f64;
            (ones / n - 0.5).abs() < tol
        });
        res.push(("bit balance", balanced));
        res.push(("chi2 top byte", chi2_ok(chi2_bytes(xs, 56))));
        res.push(("chi2 low byte", chi2_ok(chi2_bytes(xs, 0))));
        res.push(("chi2 middle byte", chi2_ok(chi2_bytes(xs, 28))));
        // Lag-1 serial correlation of the values as uniforms in [0,1) (sd = 1/sqrt(n)).
        let u: Vec<f64> = xs.iter().map(|&x| (x >> 11) as f64 / (1u64 << 53) as f64).collect();
        let mean = u.iter().sum::<f64>() / n;
        let var = u.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / n;
        let cov = u.windows(2).map(|w| (w[0] - mean) * (w[1] - mean)).sum::<f64>() / (n - 1.0);
        res.push(("serial correlation", (cov / var).abs() < 6.0 / n.sqrt()));
        // Lag-1 correlation of the lowest bit (catches weak low bits).
        let lb: Vec<f64> = xs.iter().map(|&x| (x & 1) as f64 - 0.5).collect();
        let c1 = lb.windows(2).map(|w| w[0] * w[1]).sum::<f64>() / ((n - 1.0) * 0.25);
        res.push(("low-bit serial correlation", c1.abs() < 6.0 / n.sqrt()));
        res
    }

    fn assert_passes(name: &str, xs: &[u64]) {
        for (test, ok) in battery(xs) {
            assert!(ok, "{name}: failed {test}");
        }
    }

    fn assert_fails(name: &str, xs: &[u64]) {
        let r = battery(xs);
        assert!(r.iter().any(|(_, ok)| !ok), "{name}: broken generator passed every test: {r:?}");
    }

    #[test]
    fn statistics_sequential_index() {
        let xs: Vec<u64> = (0..SAMPLES as u64).map(|i| rng64(12345, 0, 0, i)).collect();
        assert_passes("index", &xs);
    }

    #[test]
    fn statistics_structured_counters() {
        // Vary tick, stream and seed instead of index: every input word must be well mixed.
        let by_tick: Vec<u64> = (0..SAMPLES as u64).map(|t| rng64(1, t, 0, 0)).collect();
        assert_passes("tick", &by_tick);
        let by_stream: Vec<u64> = (0..SAMPLES as u32).map(|s| rng64(1, 0, s, 0)).collect();
        assert_passes("stream", &by_stream);
        let by_seed: Vec<u64> = (0..SAMPLES as u64).map(|s| rng64(s, 0, 0, 0)).collect();
        assert_passes("seed", &by_seed);
        let by_tick_hi: Vec<u64> = (0..SAMPLES as u64).map(|t| rng64(1, t << 32, 0, 0)).collect();
        assert_passes("tick high word", &by_tick_hi);
    }

    #[test]
    fn statistics_detect_broken_generators() {
        let n = SAMPLES as u64;
        let good: Vec<u64> = (0..n).map(|i| rng64(5, 0, 0, i)).collect();
        assert_fails("counter", &(0..n).collect::<Vec<_>>());
        assert_fails("weyl", &(0..n).map(|i| i.wrapping_mul(0x9E37_79B9_7F4A_7C15)).collect::<Vec<_>>());
        let mut x = 1u64;
        let lcg: Vec<u64> = (0..n)
            .map(|_| {
                x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                x
            })
            .collect();
        assert_fails("64-bit LCG", &lcg);
        assert_fails("stuck bit", &good.iter().map(|&v| v & !(1 << 17)).collect::<Vec<_>>());
        assert_fails("repeated values", &(0..n).map(|i| good[(i / 2) as usize]).collect::<Vec<_>>());
        assert_fails(
            "biased top byte",
            &good.iter().map(|&v| if v >> 56 == 0 { v | (1 << 63) } else { v }).collect::<Vec<_>>(),
        );
    }

    #[test]
    fn avalanche() {
        // Flipping any single input bit flips each output bit with probability ~1/2.
        let mut r = Rng::new(0xABCD, 0, 0);
        let trials = 400;
        let mut worst: f64 = 0.0;
        for bit in 0..224u32 {
            let mut total = 0u32;
            for _ in 0..trials {
                let (s, t, st, i) = (r.next_u64(), r.next_u64(), r.next_u32(), r.next_u64());
                let base = rng64(s, t, st, i);
                let flipped = match bit {
                    0..=63 => rng64(s ^ (1 << bit), t, st, i),
                    64..=127 => rng64(s, t ^ (1 << (bit - 64)), st, i),
                    128..=159 => rng64(s, t, st ^ (1 << (bit - 128)), i),
                    _ => rng64(s, t, st, i ^ (1 << (bit - 160))),
                };
                total += (base ^ flipped).count_ones();
            }
            let mean = total as f64 / trials as f64;
            worst = worst.max((mean - 32.0).abs());
        }
        // sd of the mean = 4 / sqrt(400) = 0.2; 6 sd = 1.2.
        assert!(worst < 1.2, "avalanche deviation {worst}");
    }

    #[test]
    fn floats_and_ranges() {
        let mut r = Rng::new(1, 2, 3);
        let (mut s64, mut s32) = (0.0, 0.0);
        for _ in 0..100_000 {
            let a = r.next_f64();
            let b = r.next_f32();
            assert!((0.0..1.0).contains(&a) && (0.0..1.0).contains(&b));
            assert_eq!(a * (1u64 << 53) as f64, (a * (1u64 << 53) as f64).trunc());
            assert_eq!(b * (1u32 << 24) as f32, (b * (1u32 << 24) as f32).trunc());
            s64 += a;
            s32 += b as f64;
            let v = r.range_i32(-5, 5);
            assert!((-5..5).contains(&v));
            let w = r.range_i64(i64::MIN, i64::MAX);
            assert!(w < i64::MAX);
            let f = r.range_f32(-1.0, 1.0);
            assert!((-1.0..1.0).contains(&f));
            assert!(r.range_u64(10, 11) == 10);
        }
        assert!((s64 / 1e5 - 0.5).abs() < 0.006 && (s32 / 1e5 - 0.5).abs() < 0.006);
        assert!(Rng::new(0, 0, 0).range_i32(i32::MIN, i32::MAX) < i32::MAX);
        // Exact extremes of the float mapping.
        assert_eq!((u64::MAX >> 11) as f64 * (1.0 / (1u64 << 53) as f64), 1.0 - f64::EPSILON / 2.0);
        // A range so narrow that rounding to hi is likely: results stay below hi.
        let hi = 1.0f32 + f32::EPSILON;
        for _ in 0..1000 {
            assert!(r.range_f32(1.0, hi) < hi);
        }
    }

    #[test]
    fn below_is_unbiased() {
        let mut r = Rng::new(77, 0, 0);
        for &n in &[1u32, 2, 3, 7, 10, 255, 1000] {
            let k = n as usize; // one bucket per value
            let mut b = vec![0u64; k];
            let draws = 200_000;
            for _ in 0..draws {
                let v = r.below_u32(n);
                assert!(v < n);
                b[v as usize] += 1;
            }
            if k > 1 {
                let e = draws as f64 / k as f64;
                let c: f64 = b.iter().map(|&o| (o as f64 - e).powi(2) / e).sum();
                let dof = (k - 1) as f64;
                assert!(c < dof + 6.0 * (2.0 * dof).sqrt() + 10.0, "below_u32({n}) chi2 {c}");
            }
        }
        // A modulo reduction of 2^64 by n = 2^63 + 2^62 would hit [0, 2^62) twice as often;
        // Lemire must give a uniform split (each third ~1/3).
        let n = (1u64 << 63) + (1u64 << 62);
        let mut thirds = [0u32; 3];
        for _ in 0..90_000 {
            thirds[(r.below_u64(n) / (1u64 << 62)) as usize] += 1;
        }
        for t in thirds {
            assert!((t as i64 - 30_000).abs() < 6 * 142, "{thirds:?}"); // sd = sqrt(90000*2/9)
        }
    }

    #[test]
    fn chance_and_bool() {
        let mut r = Rng::new(3, 0, 0);
        let n = 200_000;
        let hits = (0..n).filter(|_| r.chance(0.3)).count() as f64;
        assert!((hits / n as f64 - 0.3).abs() < 6.0 * (0.21f64 / n as f64).sqrt());
        assert!(!(0..1000).any(|_| r.chance(0.0)));
        assert!((0..1000).all(|_| r.chance(1.0)));
        assert!(!(0..100).any(|_| r.chance(f64::NAN)));
        let t = (0..n).filter(|_| r.next_bool()).count() as f64;
        assert!((t / n as f64 - 0.5).abs() < 6.0 * 0.5 / (n as f64).sqrt());
    }

    #[test]
    fn normal_moments() {
        let mut r = Rng::new(4, 0, 0);
        let n = 200_000;
        let xs: Vec<f64> = (0..n / 2)
            .flat_map(|_| {
                let (a, b) = r.normal_pair_f64();
                [a, b]
            })
            .collect();
        let nf = xs.len() as f64;
        let mean = xs.iter().sum::<f64>() / nf;
        let var = xs.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / nf;
        let kurt = xs.iter().map(|x| (x - mean).powi(4)).sum::<f64>() / nf / (var * var);
        let within1 = xs.iter().filter(|x| x.abs() < 1.0).count() as f64 / nf;
        assert!(mean.abs() < 6.0 / nf.sqrt(), "mean {mean}");
        assert!((var - 1.0).abs() < 6.0 * (2.0 / nf).sqrt(), "var {var}");
        assert!((kurt - 3.0).abs() < 6.0 * (24.0 / nf).sqrt(), "kurtosis {kurt}");
        assert!((within1 - 0.682689492).abs() < 6.0 * (0.2167 / nf).sqrt(), "P(|x|<1) {within1}");
        let ys: Vec<f32> = (0..n).map(|_| r.normal_f32()).collect();
        let m32 = ys.iter().map(|&y| y as f64).sum::<f64>() / n as f64;
        let v32 = ys.iter().map(|&y| (y as f64 - m32).powi(2)).sum::<f64>() / n as f64;
        assert!(m32.abs() < 6.0 / (n as f64).sqrt() && (v32 - 1.0).abs() < 6.0 * (2.0 / n as f64).sqrt());
        let g = Rng::new(4, 0, 0).gaussian_f64(10.0, 2.0);
        assert_eq!(g, 10.0 + 2.0 * Rng::new(4, 0, 0).normal_f64());
    }

    #[test]
    fn unit_vectors() {
        let mut r = Rng::new(5, 0, 0);
        let n = 100_000;
        let mut sum = Vec3::ZERO;
        let mut sq = Vec3::ZERO;
        for _ in 0..n {
            let v = r.unit_vec3();
            assert!((v.length() - 1.0).abs() < 1e-6, "{v}");
            sum += v;
            sq += v * v;
            let w = r.unit_vec2();
            assert!((w.length() - 1.0).abs() < 1e-6);
        }
        let nf = n as f32;
        assert!((sum / nf).abs().max_element() < 0.01, "mean {sum}");
        assert!(((sq / nf) - Vec3::splat(1.0 / 3.0)).abs().max_element() < 0.01, "second moments {sq}");
    }

    #[test]
    fn shuffle_is_uniform_permutation() {
        let mut r = Rng::new(6, 0, 0);
        let mut counts = std::collections::BTreeMap::new();
        let n = 240_000;
        for _ in 0..n {
            let mut a = [0u8, 1, 2, 3];
            r.shuffle(&mut a);
            *counts.entry(a).or_insert(0u32) += 1;
        }
        assert_eq!(counts.len(), 24);
        let e = n as f64 / 24.0;
        let c: f64 = counts.values().map(|&o| (o as f64 - e).powi(2) / e).sum();
        assert!(c < 23.0 + 6.0 * 46f64.sqrt(), "chi2 {c}");
        let mut v: Vec<u32> = (0..1000).collect();
        r.shuffle(&mut v);
        let mut sorted = v.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..1000).collect::<Vec<_>>());
        let mut empty: [u8; 0] = [];
        r.shuffle(&mut empty);
        assert_eq!(r.choose::<u8>(&[]), None);
        assert!([1, 2, 3].contains(r.choose(&[1, 2, 3]).unwrap()));
    }

    #[test]
    #[should_panic(expected = "empty range")]
    fn below_zero_panics() {
        Rng::new(0, 0, 0).below_u64(0);
    }

    /// `cargo test -p vx-core --release -- --ignored --nocapture timing_rng`
    #[test]
    #[ignore]
    fn timing_rng() {
        let n = 50_000_000u64;
        let t = std::time::Instant::now();
        let mut acc = 0u64;
        for i in 0..n {
            acc ^= rng64(1, 2, 3, std::hint::black_box(i));
        }
        std::hint::black_box(acc);
        println!("rng64: {:.2} ns/call", t.elapsed().as_nanos() as f64 / n as f64);
        let mut r = Rng::new(1, 2, 3);
        let t = std::time::Instant::now();
        let mut f = 0.0;
        for _ in 0..n {
            f += r.next_f32();
        }
        std::hint::black_box(f);
        println!("Rng::next_f32: {:.2} ns/call", t.elapsed().as_nanos() as f64 / n as f64);
    }
}
