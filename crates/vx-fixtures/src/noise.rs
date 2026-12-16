//! Noise and hashing for the fixture generators.
//!
//! Two families, kept apart on purpose:
//!
//! * **The prototype family** ([`proto_hash`], [`rnd`], [`vnoise2`], [`fbm`]): a port of the
//!   `hash`, `rnd`, `vnoise2` and `fbm` functions of
//!   `docs/research/prototypes/proto-synthesis/aadf_vs_masks/src/main.rs` (identical in
//!   `proto-rendering/trace_bench/src/main.rs`). They define the *shape* (occupancy) of W-TG,
//!   W-RUB-M1 and W-TG-L. With seed 0 the port is **bit-identical** to the prototype, so the
//!   fixture worlds are the worlds SYNTHESIS §2.1 measured (797,465 and 827,728 partial bricks,
//!   checked by the ignored tests). That is why the prototype's local hash is kept: `vx-core` has
//!   no SplitMix64 finalizer, and replacing it would change every voxel of the measured worlds.
//!   The arithmetic is f32 restricted to IEEE basic operations (add, sub, mul, div, compare,
//!   conversions) evaluated in the prototype's order: no transcendentals, no `mul_add` (ADR 0002
//!   §4). `floor` is done by exact integer conversion ([`floor_i64`]).
//! * **The engine family** ([`hash_u64`], [`chance`], [`below`], [`value_noise_q16`],
//!   [`fbm_q16`]): everything the prototypes did not define (materials, W-CITY) uses `vx-core`'s
//!   counter-based generator `rng64(seed, 0, stream, index)` (ADR 0002 §4: "generator randomness
//!   is hash(seed, coords, purpose)") and integer (Q16) value noise. No floats at all.
//!
//! A seed enters the prototype family as the key `k = seed * 0x9E37_79B9_7F4A_7C15` (wrapping),
//! XORed into every hash input; seed 0 gives `k = 0`, the prototype's exact streams.

use vx_core::rng64;

/// The prototypes' `hash`: the SplitMix64 finalizer applied to `x + 0x9E37_79B9_7F4A_7C15`.
#[inline]
pub fn proto_hash(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

/// The key XORed into every prototype-family hash input for `seed` (0 for seed 0).
#[inline]
pub const fn seed_key(seed: u64) -> u64 {
    seed.wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// The prototypes' `rnd(x, z, s)`: a uniform f32 in [0, 1) with 24 random bits.
#[inline]
pub fn rnd(x: i64, z: i64, s: u64, k: u64) -> f32 {
    let h = proto_hash(
        (x as u64).wrapping_mul(73_856_093)
            ^ (z as u64).wrapping_mul(83_492_791)
            ^ s.wrapping_mul(0x51ED27)
            ^ k,
    );
    (h >> 40) as f32 / (1u64 << 24) as f32
}

/// `floor(x)` as an integer, by exact conversion (no rounding-mode or libm dependence).
///
/// Exact for every finite `x` with `|x| < 2^63`. `x as i64` truncates toward zero; one is
/// subtracted when that lies above `x` (negative non-integers).
#[inline]
pub fn floor_i64(x: f32) -> i64 {
    let t = x as i64;
    if (t as f32) > x { t - 1 } else { t }
}

/// The prototypes' bilinear value noise with smoothstep weights, in [0, 1).
///
/// The fraction is `x - floor(x)` as in the prototype. (For `x = -0.0` the prototype computes
/// `+0.0` and this port `-0.0`; both square to `+0.0` in the weight, so the result is the same.
/// Fixture coordinates are non-negative and never produce `-0.0`.)
#[inline]
pub fn vnoise2(x: f32, z: f32, s: u64, k: u64) -> f32 {
    let (xi, zi) = (floor_i64(x), floor_i64(z));
    let (fx, fz) = (x - xi as f32, z - zi as f32);
    let (ux, uz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let (a, b, c, d) =
        (rnd(xi, zi, s, k), rnd(xi + 1, zi, s, k), rnd(xi, zi + 1, s, k), rnd(xi + 1, zi + 1, s, k));
    let ab = a + (b - a) * ux;
    ab + ((c + (d - c) * ux) - ab) * uz
}

/// The prototypes' `fbm(x, z, s, oct)`: `sum_o 0.5^(o+1) * (vnoise2(x 2^o, z 2^o, s + o) - 0.5)`,
/// accumulated in the prototype's order.
#[inline]
pub fn fbm(x: f32, z: f32, s: u64, oct: u32, k: u64) -> f32 {
    let (mut a, mut f, mut v) = (0.5f32, 1.0f32, 0.0f32);
    for o in 0..oct {
        v += a * (vnoise2(x * f, z * f, s + o as u64, k) - 0.5);
        a *= 0.5;
        f *= 2.0;
    }
    v
}

// ---------------------------------------------------------------------------------------------
// Engine family (integer only).

/// Packs three coordinates of at most 21 bits each (two's complement, so `-2^20..2^20`) into a
/// distinct `u64` index for `rng64`. Fixture coordinates lie in `0..2^15`.
#[inline]
pub fn pack3(x: i64, y: i64, z: i64) -> u64 {
    debug_assert!(
        [x, y, z].iter().all(|v| (-(1 << 20)..(1 << 20)).contains(v)),
        "coordinate out of the packing range"
    );
    const M: u64 = (1 << 21) - 1;
    (x as u64 & M) | ((y as u64 & M) << 21) | ((z as u64 & M) << 42)
}

/// `rng64(seed, 0, stream, pack3(x, y, z))`: the engine's generator hash of a position.
#[inline]
pub fn hash_u64(seed: u64, stream: u32, x: i64, y: i64, z: i64) -> u64 {
    rng64(seed, 0, stream, pack3(x, y, z))
}

/// Lemire's multiply-shift map of the high 32 bits of `r` to `0..n` (bias below `n / 2^32`).
#[inline]
pub fn below(r: u64, n: u32) -> u32 {
    (((r >> 32) * n as u64) >> 32) as u32
}

/// `true` with probability `num / den` (up to `den / 2^32`), from the high 32 bits of `r`.
#[inline]
pub fn chance(r: u64, num: u32, den: u32) -> bool {
    below(r, den) < num
}

/// One octave of integer value noise in Q16 (`0..=65535`) at column `(x, z)`.
///
/// Lattice cells are `2^log2_cell` voxels; lattice values are the top 16 bits of
/// `rng64(seed, 0, stream, pack3(i, 0, j))`; weights are the smoothstep `t^2 (3 - 2t)` in Q16,
/// and interpolation is `a + ((b - a) * s) >> 16` with an arithmetic (flooring) shift. Exact and
/// identical on every platform.
pub fn value_noise_q16(seed: u64, stream: u32, x: i64, z: i64, log2_cell: u32) -> u32 {
    debug_assert!((1..=16).contains(&log2_cell));
    let (i, j) = (x >> log2_cell, z >> log2_cell);
    let mask = (1i64 << log2_cell) - 1;
    let tx = ((x & mask) << 16) >> log2_cell;
    let tz = ((z & mask) << 16) >> log2_cell;
    let smooth = |t: i64| (t * t * (3 * 65_536 - 2 * t)) >> 32;
    let (sx, sz) = (smooth(tx), smooth(tz));
    let lat = |a: i64, b: i64| (rng64(seed, 0, stream, pack3(a, 0, b)) >> 48) as i64;
    let lerp = |a: i64, b: i64, s: i64| a + (((b - a) * s) >> 16);
    let top = lerp(lat(i, j), lat(i + 1, j), sx);
    let bottom = lerp(lat(i, j + 1), lat(i + 1, j + 1), sx);
    lerp(top, bottom, sz) as u32
}

/// Integer fBm in Q16 (`0..=65535`): octaves at cells `2^(log2_cell - o)` for `o` in `0..octaves`
/// (streams `stream + o`), weighted `2^(octaves - 1 - o)` and divided by `2^octaves - 1`.
pub fn fbm_q16(seed: u64, stream: u32, x: i64, z: i64, log2_cell: u32, octaves: u32) -> u32 {
    debug_assert!(octaves >= 1 && octaves <= log2_cell);
    let mut sum = 0u64;
    for o in 0..octaves {
        sum += (value_noise_q16(seed, stream + o, x, z, log2_cell - o) as u64) << (octaves - 1 - o);
    }
    (sum / ((1u64 << octaves) - 1)) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The prototype's functions, copied verbatim (with `seed_key` 0) as the reference.
    mod proto {
        pub fn hash(mut x: u64) -> u64 {
            x = x.wrapping_add(0x9E3779B97F4A7C15);
            x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
            x ^ (x >> 31)
        }
        pub fn rnd(x: i64, z: i64, s: u64) -> f32 {
            (hash(
                (x as u64).wrapping_mul(73856093)
                    ^ (z as u64).wrapping_mul(83492791)
                    ^ s.wrapping_mul(0x51ED27),
            ) >> 40) as f32
                / (1u64 << 24) as f32
        }
        pub fn vnoise2(x: f32, z: f32, s: u64) -> f32 {
            let (xi, zi) = (x.floor() as i64, z.floor() as i64);
            let (fx, fz) = (x - x.floor(), z - z.floor());
            let (ux, uz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
            let (a, b, c, d) =
                (rnd(xi, zi, s), rnd(xi + 1, zi, s), rnd(xi, zi + 1, s), rnd(xi + 1, zi + 1, s));
            let ab = a + (b - a) * ux;
            ab + ((c + (d - c) * ux) - ab) * uz
        }
        pub fn fbm(x: f32, z: f32, s: u64, oct: u32) -> f32 {
            let (mut a, mut f, mut v) = (0.5, 1.0, 0.0);
            for o in 0..oct {
                v += a * (vnoise2(x * f, z * f, s + o as u64) - 0.5);
                a *= 0.5;
                f *= 2.0;
            }
            v
        }
    }

    #[test]
    fn floor_matches_std_floor() {
        let mut vals =
            vec![0.0f32, 0.5, 1.0, 1.5, -0.5, -1.0, -1.5, 2047.999, 1e7, -1e7, 16_777_217.0, 3.0e9, -3.0e9];
        for i in 0..20_000u32 {
            vals.push((i as f32 - 10_000.0) / 7.3);
        }
        for v in vals {
            assert_eq!(floor_i64(v), v.floor() as i64, "{v}");
            assert_eq!((v - floor_i64(v) as f32).to_bits(), (v - v.floor()).to_bits(), "{v}");
        }
    }

    #[test]
    fn prototype_family_is_bit_identical_to_the_prototype() {
        for x in (0..4096).step_by(37) {
            for z in (0..4096).step_by(53) {
                let (fx, fz) = (x as f32, z as f32);
                assert_eq!(rnd(x, z, 3, 0).to_bits(), proto::rnd(x, z, 3).to_bits());
                for (sx, s, oct) in [(2048.0f32, 1u64, 4u32), (24.0, 2, 3), (160.0, 21, 3), (20.0, 22, 2)] {
                    assert_eq!(
                        fbm(fx / sx, fz / sx, s, oct, 0).to_bits(),
                        proto::fbm(fx / sx, fz / sx, s, oct).to_bits()
                    );
                }
                assert_eq!(
                    vnoise2(fx / 300.0, fz / 300.0, 9, 0).to_bits(),
                    proto::vnoise2(fx / 300.0, fz / 300.0, 9).to_bits()
                );
                assert_eq!(proto_hash(x as u64 * 7919 + z as u64), proto::hash(x as u64 * 7919 + z as u64));
            }
        }
    }

    #[test]
    fn seed_key_changes_streams() {
        assert_eq!(seed_key(0), 0);
        let same = (0..1000).filter(|&i| rnd(i, 7, 3, seed_key(1)) == rnd(i, 7, 3, 0)).count();
        assert!(same < 5, "{same}");
    }

    #[test]
    fn value_noise_range_continuity_and_lattice() {
        let (seed, stream) = (7u64, 100u32);
        for log2 in 1..=8u32 {
            let c = 1i64 << log2;
            for x in 0..(4 * c) {
                for z in [0i64, 1, c - 1, c, 3 * c + 1] {
                    let v = value_noise_q16(seed, stream, x, z, log2);
                    assert!(v <= 65_535);
                    if x % c == 0 && z % c == 0 {
                        // At a lattice point the value is the lattice value.
                        let l = (rng64(seed, 0, stream, pack3(x / c, 0, z / c)) >> 48) as u32;
                        assert_eq!(v, l);
                    }
                }
            }
            // Neighbouring voxels never differ by more than one lattice step's worth of weight
            // change: |dv| <= 65535 * max slope of smoothstep (1.5) / cell + 2 (rounding).
            for x in 0..(8 * c) {
                let a = value_noise_q16(seed, stream, x, 5, log2) as i64;
                let b = value_noise_q16(seed, stream, x + 1, 5, log2) as i64;
                assert!((a - b).abs() <= 65_535 * 3 / (2 * c) + 2, "log2 {log2} x {x}: {a} {b}");
            }
        }
    }

    #[test]
    fn fbm_q16_is_the_weighted_mean_of_octaves() {
        for (x, z) in [(0i64, 0i64), (13, 900), (4095, 17), (12_345, 16_000)] {
            let o: Vec<u64> = (0..3).map(|i| value_noise_q16(9, 40 + i, x, z, 6 - i) as u64).collect();
            assert_eq!(fbm_q16(9, 40, x, z, 6, 3) as u64, (4 * o[0] + 2 * o[1] + o[2]) / 7);
        }
    }

    #[test]
    fn below_and_chance() {
        assert_eq!(below(0, 100), 0);
        assert_eq!(below(u64::MAX, 100), 99);
        let n = 200_000u64;
        let hits = (0..n).filter(|&i| chance(rng64(1, 0, 5, i), 3, 100)).count() as f64 / n as f64;
        assert!((hits - 0.03).abs() < 0.003, "{hits}");
    }

    #[test]
    fn pack3_is_injective_on_the_range() {
        let vals = [-(1i64 << 20), -1, 0, 1, 4095, (1 << 20) - 1];
        let mut seen = std::collections::BTreeSet::new();
        for &x in &vals {
            for &y in &vals {
                for &z in &vals {
                    assert!(seen.insert(pack3(x, y, z)));
                }
            }
        }
    }
}
