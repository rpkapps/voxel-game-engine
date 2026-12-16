//! A minimal local chunk key with ADR 0020 §1's Morton order.
//!
//! `vx-voxel`'s `ChunkKey { lod: u8, x: i32, y: i32, z: i32 }` is not available to this crate
//! (`vx-lod` depends on `vx-core` only; ARCHITECTURE §3). [`ChunkCoord`] has the same fields and
//! **must order exactly like `vx-voxel`'s `ChunkKey`**: keys compare by `lod` first, then by the
//! 96-bit interleave of `u = (v as u32) ^ 0x8000_0000` compared as `u128`, with bit i of x at bit
//! 3i, y at 3i + 1 and z at 3i + 2 (ADR 0020 §1). `vx_core::morton::encode3_i32` (21 bits per
//! axis, wraps beyond ±2^20) is not used. The tests check [`ChunkCoord`]'s `Ord` against a
//! bit-by-bit `u128` reference on random, edge and extreme keys; a cross-crate test against
//! `vx-voxel`'s comparator belongs in a crate that depends on both (`vx-world`, M2).

use core::cmp::Ordering;
use vx_core::IVec3;
use vx_core::morton::spread_bits3;

/// A chunk key at some LOD: chunk coordinates of LOD `lod` (`p_lod >> 6`, ADR 0020 §1).
///
/// Same fields and order as `vx-voxel`'s `ChunkKey`; `Ord` is ADR 0020 §1's Morton order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkCoord {
    /// LOD level, `0..=15`.
    pub lod: u8,
    /// Chunk x at this LOD.
    pub x: i32,
    /// Chunk y at this LOD.
    pub y: i32,
    /// Chunk z at this LOD.
    pub z: i32,
}

impl ChunkCoord {
    /// Builds a key from a LOD and chunk coordinates.
    pub const fn new(lod: u8, pos: IVec3) -> Self {
        Self { lod, x: pos.x, y: pos.y, z: pos.z }
    }

    /// The chunk coordinates as a vector.
    pub const fn pos(&self) -> IVec3 {
        IVec3::new(self.x, self.y, self.z)
    }

    /// ADR 0020 §1's interleave of this key's coordinates (the `lod` is compared separately).
    pub const fn morton(&self) -> u128 {
        morton_interleave(self.pos())
    }
}

impl Ord for ChunkCoord {
    fn cmp(&self, other: &Self) -> Ordering {
        self.lod.cmp(&other.lod).then_with(|| self.morton().cmp(&other.morton()))
    }
}

impl PartialOrd for ChunkCoord {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Spreads the 32 bits of `u` so bit i lands at bit 3i of the result (bits 0..96).
const fn spread32(u: u32) -> u128 {
    // vx_core's spread handles 21 bits; split into two 16-bit halves (bit 16 lands at bit 48).
    (spread_bits3(u & 0xffff) as u128) | ((spread_bits3(u >> 16) as u128) << 48)
}

/// ADR 0020 §1's 96-bit interleave: `u = (v as u32) ^ 0x8000_0000` per axis, bit i of x at bit
/// 3i, y at 3i + 1, z at 3i + 2.
pub const fn morton_interleave(v: IVec3) -> u128 {
    let ux = (v.x as u32) ^ 0x8000_0000;
    let uy = (v.y as u32) ^ 0x8000_0000;
    let uz = (v.z as u32) ^ 0x8000_0000;
    spread32(ux) | (spread32(uy) << 1) | (spread32(uz) << 2)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Bit-by-bit reference of ADR 0020 §1's definition.
    fn reference_u128(v: IVec3) -> u128 {
        let u = [(v.x as u32) ^ 0x8000_0000, (v.y as u32) ^ 0x8000_0000, (v.z as u32) ^ 0x8000_0000];
        let mut out = 0u128;
        for i in 0..32 {
            for (axis, ua) in u.iter().enumerate() {
                if (ua >> i) & 1 == 1 {
                    out |= 1u128 << (3 * i + axis);
                }
            }
        }
        out
    }

    fn reference_cmp(a: &ChunkCoord, b: &ChunkCoord) -> Ordering {
        (a.lod, reference_u128(a.pos())).cmp(&(b.lod, reference_u128(b.pos())))
    }

    fn edge_values() -> Vec<i32> {
        let mut v = vec![0, 1, -1, 2, -2, 63, 64, -64, -65, i32::MIN, i32::MIN + 1, i32::MAX, i32::MAX - 1];
        for s in [15, 16, 17, 20, 21, 25, 30] {
            v.extend([1 << s, (1 << s) - 1, -(1 << s), -(1 << s) - 1]);
        }
        v
    }

    #[test]
    fn interleave_matches_bitwise_reference() {
        let edges = edge_values();
        for &x in &edges {
            for &y in &edges {
                for &z in &edges {
                    let v = IVec3::new(x, y, z);
                    assert_eq!(morton_interleave(v), reference_u128(v), "{v}");
                }
            }
        }
        let mut rng = vx_core::Rng::new(0x3d, 0, 0);
        for _ in 0..200_000 {
            let v = IVec3::new(rng.next_u32() as i32, rng.next_u32() as i32, rng.next_u32() as i32);
            assert_eq!(morton_interleave(v), reference_u128(v), "{v}");
        }
    }

    #[test]
    fn ord_matches_u128_definition() {
        let edges = edge_values();
        let mut keys = Vec::new();
        for lod in [0u8, 1, 15] {
            for &x in &edges {
                for &z in &edges {
                    keys.push(ChunkCoord { lod, x, y: x.wrapping_mul(3), z });
                }
            }
        }
        let mut rng = vx_core::Rng::new(0x3d, 0, 1);
        for _ in 0..4_000 {
            let lod = rng.below_u32(16) as u8;
            // Mix full-range and small coordinates so near-equal keys occur.
            let pick = |rng: &mut vx_core::Rng| {
                if rng.next_bool() { rng.next_u32() as i32 } else { rng.range_i32(-40, 40) }
            };
            keys.push(ChunkCoord { lod, x: pick(&mut rng), y: pick(&mut rng), z: pick(&mut rng) });
        }
        // The reference keys are computed once per key (the bit loop is slow in debug builds).
        let reference: Vec<(u8, u128)> = keys.iter().map(|k| (k.lod, reference_u128(k.pos()))).collect();
        for (a, ra) in keys.iter().zip(&reference).step_by(3) {
            for (b, rb) in keys.iter().zip(&reference) {
                assert_eq!(a.cmp(b), ra.cmp(rb), "{a:?} vs {b:?}");
            }
        }
        // Sorting with Ord equals sorting by the definition.
        let mut by_ord = keys.clone();
        by_ord.sort();
        let mut by_def = keys;
        by_def.sort_by(reference_cmp);
        assert_eq!(by_ord, by_def);
    }

    #[test]
    fn order_examples() {
        let k = |lod, x, y, z| ChunkCoord { lod, x, y, z };
        // lod first.
        assert!(k(0, i32::MAX, i32::MAX, i32::MAX) < k(1, i32::MIN, i32::MIN, i32::MIN));
        // Negative before non-negative on every axis (the 0x8000_0000 bias).
        assert!(k(0, -1, 0, 0) < k(0, 0, 0, 0));
        // Within a 2x2x2 cell, x is the least significant axis, z the most.
        assert!(k(0, 1, 0, 0) < k(0, 0, 1, 0));
        assert!(k(0, 0, 1, 0) < k(0, 0, 0, 1));
        assert!(k(0, 1, 1, 0) < k(0, 0, 0, 1));
        assert_eq!(k(0, 5, -7, 9).cmp(&k(0, 5, -7, 9)), Ordering::Equal);
    }
}
