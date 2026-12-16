//! Morton (Z-order) codes: 3D with 21 bits per axis into a `u64`, 2D with 32 bits per axis.
//!
//! # Bit layout
//!
//! * 3D: bit `b` of `x`, `y`, `z` goes to code bit `3b`, `3b + 1`, `3b + 2` respectively
//!   (`x` is the least significant axis). Bits 0..63 are used; bit 63 of a code is always 0
//!   from the encoder and ignored by the decoder.
//! * 2D: bit `b` of `x`, `y` goes to code bit `2b`, `2b + 1`.
//!
//! # Out-of-range input
//!
//! The 3D encoders **mask** each coordinate to its low 21 bits (`& 0x1F_FFFF`) before encoding;
//! higher bits are silently discarded, they do not spill into other axes. Callers that need to
//! detect overflow must check `v <= MORTON3_MAX` themselves. [`encode3_i32`] maps signed
//! coordinates in `-2^20..2^20` with a `+2^20` bias (order-preserving per axis) and masks the
//! biased value the same way.
//!
//! All functions are branch-free `const fn`s using the standard shift-and-mask "magic number"
//! sequences (O(1), 5 steps per axis); they are tested against a bit-by-bit reference.

use glam::{IVec3, UVec3};

/// Bits per axis in a 3D Morton code.
pub const MORTON3_AXIS_BITS: u32 = 21;
/// Largest per-axis coordinate representable in a 3D Morton code (`2^21 - 1`).
pub const MORTON3_MAX: u32 = (1 << MORTON3_AXIS_BITS) - 1;
/// Bias added by [`encode3_i32`]: signed coordinates in `-2^20 ..= 2^20 - 1` are representable.
pub const MORTON3_I32_BIAS: i32 = 1 << 20;

/// Spreads the low 21 bits of `v` so bit `b` lands at bit `3b` (other bits zero). Bits 21..32 of
/// `v` are ignored.
#[inline]
pub const fn spread_bits3(v: u32) -> u64 {
    let mut x = (v & MORTON3_MAX) as u64;
    x = (x | x << 32) & 0x001F_0000_0000_FFFF;
    x = (x | x << 16) & 0x001F_0000_FF00_00FF;
    x = (x | x << 8) & 0x100F_00F0_0F00_F00F;
    x = (x | x << 4) & 0x10C3_0C30_C30C_30C3;
    x = (x | x << 2) & 0x1249_2492_4924_9249;
    x
}

/// Inverse of [`spread_bits3`]: gathers bits `0, 3, 6, …, 60` of `code` into the low 21 bits.
#[inline]
pub const fn compact_bits3(code: u64) -> u32 {
    let mut x = code & 0x1249_2492_4924_9249;
    x = (x ^ (x >> 2)) & 0x10C3_0C30_C30C_30C3;
    x = (x ^ (x >> 4)) & 0x100F_00F0_0F00_F00F;
    x = (x ^ (x >> 8)) & 0x001F_0000_FF00_00FF;
    x = (x ^ (x >> 16)) & 0x001F_0000_0000_FFFF;
    x = (x ^ (x >> 32)) & MORTON3_MAX as u64;
    x as u32
}

/// Spreads the 32 bits of `v` so bit `b` lands at bit `2b`.
#[inline]
pub const fn spread_bits2(v: u32) -> u64 {
    let mut x = v as u64;
    x = (x | x << 16) & 0x0000_FFFF_0000_FFFF;
    x = (x | x << 8) & 0x00FF_00FF_00FF_00FF;
    x = (x | x << 4) & 0x0F0F_0F0F_0F0F_0F0F;
    x = (x | x << 2) & 0x3333_3333_3333_3333;
    x = (x | x << 1) & 0x5555_5555_5555_5555;
    x
}

/// Inverse of [`spread_bits2`]: gathers the even bits of `code`.
#[inline]
pub const fn compact_bits2(code: u64) -> u32 {
    let mut x = code & 0x5555_5555_5555_5555;
    x = (x ^ (x >> 1)) & 0x3333_3333_3333_3333;
    x = (x ^ (x >> 2)) & 0x0F0F_0F0F_0F0F_0F0F;
    x = (x ^ (x >> 4)) & 0x00FF_00FF_00FF_00FF;
    x = (x ^ (x >> 8)) & 0x0000_FFFF_0000_FFFF;
    x = (x ^ (x >> 16)) & 0x0000_0000_FFFF_FFFF;
    x as u32
}

/// 3D Morton code of `(x, y, z)`; each coordinate is masked to 21 bits (see the module docs).
#[inline]
pub const fn encode3(x: u32, y: u32, z: u32) -> u64 {
    spread_bits3(x) | spread_bits3(y) << 1 | spread_bits3(z) << 2
}

/// Decodes a 3D Morton code into `(x, y, z)`, each `<= MORTON3_MAX`. Bit 63 is ignored.
#[inline]
pub const fn decode3(code: u64) -> (u32, u32, u32) {
    (compact_bits3(code), compact_bits3(code >> 1), compact_bits3(code >> 2))
}

/// [`encode3`] for a `UVec3` (components masked to 21 bits).
#[inline]
pub const fn encode3_uvec(v: UVec3) -> u64 {
    encode3(v.x, v.y, v.z)
}

/// [`decode3`] returning a `UVec3`.
#[inline]
pub const fn decode3_uvec(code: u64) -> UVec3 {
    let (x, y, z) = decode3(code);
    UVec3::new(x, y, z)
}

/// 3D Morton code of signed coordinates: `encode3(x + 2^20, y + 2^20, z + 2^20)` (wrapping add,
/// then masked to 21 bits). Exact and order-preserving per axis for coordinates in
/// `-2^20 ..= 2^20 - 1`; other values wrap modulo 2^21.
#[inline]
pub const fn encode3_i32(v: IVec3) -> u64 {
    let b = MORTON3_I32_BIAS;
    encode3(v.x.wrapping_add(b) as u32, v.y.wrapping_add(b) as u32, v.z.wrapping_add(b) as u32)
}

/// Inverse of [`encode3_i32`]: components are in `-2^20 ..= 2^20 - 1`.
#[inline]
pub const fn decode3_i32(code: u64) -> IVec3 {
    let (x, y, z) = decode3(code);
    let b = MORTON3_I32_BIAS;
    IVec3::new(x as i32 - b, y as i32 - b, z as i32 - b)
}

/// 2D Morton code of `(x, y)` (all 64 bits used).
#[inline]
pub const fn encode2(x: u32, y: u32) -> u64 {
    spread_bits2(x) | spread_bits2(y) << 1
}

/// Decodes a 2D Morton code into `(x, y)`.
#[inline]
pub const fn decode2(code: u64) -> (u32, u32) {
    (compact_bits2(code), compact_bits2(code >> 1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    fn ref_encode3(x: u32, y: u32, z: u32) -> u64 {
        let mut c = 0u64;
        for b in 0..21 {
            c |= ((x as u64 >> b) & 1) << (3 * b);
            c |= ((y as u64 >> b) & 1) << (3 * b + 1);
            c |= ((z as u64 >> b) & 1) << (3 * b + 2);
        }
        c
    }

    fn ref_decode3(c: u64) -> (u32, u32, u32) {
        let (mut x, mut y, mut z) = (0u32, 0u32, 0u32);
        for b in 0..21 {
            x |= ((c >> (3 * b)) as u32 & 1) << b;
            y |= ((c >> (3 * b + 1)) as u32 & 1) << b;
            z |= ((c >> (3 * b + 2)) as u32 & 1) << b;
        }
        (x, y, z)
    }

    fn ref_encode2(x: u32, y: u32) -> u64 {
        let mut c = 0u64;
        for b in 0..32 {
            c |= ((x as u64 >> b) & 1) << (2 * b);
            c |= ((y as u64 >> b) & 1) << (2 * b + 1);
        }
        c
    }

    fn ref_decode2(c: u64) -> (u32, u32) {
        let (mut x, mut y) = (0u32, 0u32);
        for b in 0..32 {
            x |= ((c >> (2 * b)) as u32 & 1) << b;
            y |= ((c >> (2 * b + 1)) as u32 & 1) << b;
        }
        (x, y)
    }

    /// Edge values: 0, all-ones, single bits, alternating patterns, values just outside 21 bits.
    fn edge_u32() -> Vec<u32> {
        let mut v = vec![0, 1, 2, 3, MORTON3_MAX, MORTON3_MAX - 1, MORTON3_MAX + 1, u32::MAX, u32::MAX - 1];
        v.extend([0x5555_5555, 0xAAAA_AAAA, 0x0F0F_0F0F, 0xF0F0_F0F0, 0x8000_0000, 0x0010_0000, 0x0020_0000]);
        for b in 0..32 {
            v.push(1 << b);
            v.push((1u32 << b).wrapping_sub(1));
        }
        v
    }

    #[test]
    fn known_values() {
        assert_eq!(encode3(1, 0, 0), 1);
        assert_eq!(encode3(0, 1, 0), 2);
        assert_eq!(encode3(0, 0, 1), 4);
        assert_eq!(encode3(MORTON3_MAX, MORTON3_MAX, MORTON3_MAX), (1 << 63) - 1);
        assert_eq!(encode3(MORTON3_MAX, 0, 0), 0x1249_2492_4924_9249);
        assert_eq!(encode3(5, 3, 1), 0b001_010_111); // bit triples (z y x) per level: 111, 010, 001
        assert_eq!(encode2(1, 0), 1);
        assert_eq!(encode2(0, 1), 2);
        assert_eq!(encode2(u32::MAX, u32::MAX), u64::MAX);
        assert_eq!(encode2(u32::MAX, 0), 0x5555_5555_5555_5555);
        assert_eq!(decode3(u64::MAX), (MORTON3_MAX, MORTON3_MAX, MORTON3_MAX));
        assert_eq!(decode3(1 << 63), (0, 0, 0), "bit 63 is ignored");
    }

    #[test]
    fn matches_reference_on_edges_and_random() {
        let edges = edge_u32();
        let mut r = Rng::new(5, 0, 0);
        let mut vals: Vec<(u32, u32, u32)> = Vec::new();
        for &a in &edges {
            for &b in &edges {
                vals.push((a, b, edges[(a ^ b) as usize % edges.len()]));
            }
        }
        for _ in 0..200_000 {
            vals.push((r.next_u32(), r.next_u32(), r.next_u32()));
            vals.push((r.next_u32() & MORTON3_MAX, r.next_u32() & MORTON3_MAX, r.next_u32() & MORTON3_MAX));
        }
        for (x, y, z) in vals {
            let m = MORTON3_MAX;
            let c = encode3(x, y, z);
            assert_eq!(c, ref_encode3(x & m, y & m, z & m), "{x:#x} {y:#x} {z:#x}");
            assert_eq!(decode3(c), (x & m, y & m, z & m));
            assert_eq!(encode3_uvec(UVec3::new(x, y, z)), c);
            assert_eq!(decode3_uvec(c), UVec3::new(x & m, y & m, z & m));
            assert_eq!(spread_bits3(x), ref_encode3(x & m, 0, 0));
            let c2 = encode2(x, y);
            assert_eq!(c2, ref_encode2(x, y));
            assert_eq!(decode2(c2), (x, y));
            // Arbitrary codes decode like the reference, and re-encode to themselves.
            let code = (x as u64) << 32 | y as u64;
            assert_eq!(decode3(code), ref_decode3(code));
            let (a, b, cc) = decode3(code);
            assert_eq!(encode3(a, b, cc), code & !(1 << 63));
            assert_eq!(decode2(code), ref_decode2(code));
            let (a, b) = decode2(code);
            assert_eq!(encode2(a, b), code);
        }
    }

    #[test]
    fn exhaustive_small_cube_and_z_order() {
        // All coordinates in 0..32: codes are a bijection onto 0..32^3 and follow Z-order.
        let mut seen = vec![false; 1 << 15];
        for z in 0..32 {
            for y in 0..32 {
                for x in 0..32 {
                    let c = encode3(x, y, z);
                    assert_eq!(c, ref_encode3(x, y, z));
                    assert!(!seen[c as usize]);
                    seen[c as usize] = true;
                }
            }
        }
        assert!(seen.iter().all(|&s| s));
        // Within one 2x2x2 cell the order is x fastest, then y, then z.
        let order: Vec<u64> = (0..8).map(|i| encode3(i & 1, i >> 1 & 1, i >> 2)).collect();
        assert_eq!(order, (0..8).collect::<Vec<_>>());
    }

    #[test]
    fn signed_coordinates() {
        let lo = -MORTON3_I32_BIAS;
        let hi = MORTON3_I32_BIAS - 1;
        let mut r = Rng::new(6, 0, 0);
        let mut vals =
            vec![IVec3::ZERO, IVec3::splat(lo), IVec3::splat(hi), IVec3::new(lo, 0, hi), IVec3::NEG_ONE];
        for _ in 0..50_000 {
            let mut c = || r.range_i32(lo, hi + 1);
            vals.push(IVec3::new(c(), c(), c()));
        }
        for v in &vals {
            let c = encode3_i32(*v);
            assert_eq!(decode3_i32(c), *v);
            let b = MORTON3_I32_BIAS;
            assert_eq!(c, ref_encode3((v.x + b) as u32, (v.y + b) as u32, (v.z + b) as u32));
        }
        assert_eq!(encode3_i32(IVec3::splat(lo)), 0);
        assert_eq!(encode3_i32(IVec3::splat(hi)), (1 << 63) - 1);
        // Per-axis order preservation.
        for w in [-5, -1, 0, 1, 1000] {
            assert!(encode3_i32(IVec3::new(w, 0, 0)) < encode3_i32(IVec3::new(w + 1, 0, 0)));
        }
        // Out-of-range wraps modulo 2^21 (documented).
        assert_eq!(decode3_i32(encode3_i32(IVec3::new(hi + 1, 0, 0))), IVec3::new(lo, 0, 0));
    }
}
