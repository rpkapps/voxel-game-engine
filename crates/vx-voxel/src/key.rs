//! ADR 0020 §1: units, keys, floor shifts and the Morton order of keys.
//!
//! * Axes are right-handed with **y up**. World voxel coordinates are `IVec3` (i32).
//! * At LOD k a voxel coordinate is `p_k = p_0 >> k` (arithmetic shift = floor division), the
//!   brick key is `p_k >> 3`, the chunk key is `p_k >> 6`, and a [`RegionKey`] is a
//!   [`ChunkKey`] `>> 2` per axis at the same LOD.
//! * Keys compare by `lod` first, then by the 96-bit interleave of `u = (v as u32) ^ 0x8000_0000`
//!   compared as `u128` (bit i of x goes to bit 3i, y to 3i + 1, z to 3i + 2). The comparison is
//!   implemented without building the `u128` (most-significant-differing-bit test); the
//!   [`BrickKey::morton_u128`] style functions return the literal definition and the tests check
//!   one against the other. `vx_core::morton::encode3_i32` is deliberately not used (it wraps
//!   beyond ±2²⁰).

use core::cmp::Ordering;
use vx_core::IVec3;

/// A material id. `0` is empty (air).
pub type MaterialId = u16;

/// The empty material.
pub const EMPTY: MaterialId = 0;

/// Voxel edge length in micrometres (ADR 0005: `VOXEL = 0.025 m`), exact.
pub const VOXEL_SIZE_UM: u32 = 25_000;

/// Voxel edge length in metres, for presentation code only (vx-voxel's paths never use floats).
pub const VOXEL_SIZE_M: f32 = 0.025;

/// Voxels per brick edge.
pub const BRICK_EDGE: i32 = 8;

/// Voxels per chunk edge (8 bricks).
pub const CHUNK_EDGE: i32 = 64;

/// Chunks per region edge.
pub const REGION_CHUNKS: i32 = 4;

/// Voxels per brick.
pub const BRICK_VOXELS: usize = 512;

/// Bricks per chunk.
pub const CHUNK_BRICKS: usize = 512;

/// Largest LOD a key may carry (`lod` ranges 0..=15).
pub const MAX_LOD: u8 = 15;

const BIAS: u32 = 0x8000_0000;

#[inline]
const fn bias(v: i32) -> u32 {
    (v as u32) ^ BIAS
}

/// `true` iff the most significant set bit of `x` is below that of `y` (0 has no set bit).
#[inline]
const fn less_msb(x: u32, y: u32) -> bool {
    x < y && x < (x ^ y)
}

/// Morton comparison of two coordinate triples (ADR 0020 §1), without building the interleave.
///
/// The interleave places bit i of z above bit i of y above bit i of x, so the comparison is
/// decided by the axis whose biased coordinates differ in the most significant bit, and at an
/// equal bit position by the higher axis (z, then y, then x).
#[inline]
pub(crate) fn morton_cmp_xyz(a: [i32; 3], b: [i32; 3]) -> Ordering {
    let ua = [bias(a[0]), bias(a[1]), bias(a[2])];
    let ub = [bias(b[0]), bias(b[1]), bias(b[2])];
    let mut axis = 2usize;
    let mut best = ua[2] ^ ub[2];
    for d in [1usize, 0] {
        let x = ua[d] ^ ub[d];
        if less_msb(best, x) {
            axis = d;
            best = x;
        }
    }
    ua[axis].cmp(&ub[axis])
}

/// The literal 96-bit Morton interleave of ADR 0020 §1 as a `u128` (bit i of the biased x at bit
/// 3i, y at 3i + 1, z at 3i + 2). This is the definition the comparison is tested against.
pub fn morton_u128_xyz(x: i32, y: i32, z: i32) -> u128 {
    let u = [bias(x), bias(y), bias(z)];
    let mut r = 0u128;
    for i in 0..32 {
        for (axis, v) in u.iter().enumerate() {
            r |= (((v >> i) & 1) as u128) << (3 * i + axis);
        }
    }
    r
}

macro_rules! key_type {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        ///
        /// `Ord` is the Morton order of ADR 0020 §1: `lod` first, then the 96-bit interleave of the
        /// biased coordinates. `Eq` and `Hash` are field-wise.
        #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
        pub struct $name {
            /// Level of detail, 0..=15 (0 is the finest). M1's `VoxelWorld` uses LOD 0 only.
            pub lod: u8,
            /// x coordinate at this LOD.
            pub x: i32,
            /// y coordinate at this LOD (y is up).
            pub y: i32,
            /// z coordinate at this LOD.
            pub z: i32,
        }

        impl $name {
            /// A key from its fields.
            #[inline]
            pub const fn new(lod: u8, x: i32, y: i32, z: i32) -> Self {
                Self { lod, x, y, z }
            }

            /// A LOD-0 key.
            #[inline]
            pub const fn lod0(x: i32, y: i32, z: i32) -> Self {
                Self { lod: 0, x, y, z }
            }

            /// A key from a coordinate vector.
            #[inline]
            pub const fn from_ivec(lod: u8, v: IVec3) -> Self {
                Self { lod, x: v.x, y: v.y, z: v.z }
            }

            /// The coordinates as a vector.
            #[inline]
            pub const fn xyz(&self) -> IVec3 {
                IVec3::new(self.x, self.y, self.z)
            }

            /// The literal 96-bit Morton interleave of the coordinates (ADR 0020 §1), without
            /// `lod`. `a.cmp(&b) == (a.lod, a.morton_u128()).cmp(&(b.lod, b.morton_u128()))`.
            pub fn morton_u128(&self) -> u128 {
                morton_u128_xyz(self.x, self.y, self.z)
            }
        }

        impl Ord for $name {
            #[inline]
            fn cmp(&self, other: &Self) -> Ordering {
                self.lod
                    .cmp(&other.lod)
                    .then_with(|| morton_cmp_xyz([self.x, self.y, self.z], [other.x, other.y, other.z]))
            }
        }

        impl PartialOrd for $name {
            #[inline]
            fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
                Some(self.cmp(other))
            }
        }
    };
}

key_type!(
    /// The key of an 8³ brick: `(p_0 >> lod) >> 3` per axis.
    BrickKey
);
key_type!(
    /// The key of a 64³ chunk (8³ bricks): `(p_0 >> lod) >> 6` per axis.
    ChunkKey
);
key_type!(
    /// The key of a region of 4³ chunks: `ChunkKey >> 2` per axis at the same LOD.
    RegionKey
);

#[inline]
fn shr3(v: IVec3, s: u32) -> IVec3 {
    IVec3::new(v.x >> s, v.y >> s, v.z >> s)
}

/// The LOD-k coordinate of a LOD-0 voxel coordinate: `p_0 >> k` per axis (floor division).
///
/// Panics if `lod > 15`.
#[inline]
pub fn voxel_at_lod(p0: IVec3, lod: u8) -> IVec3 {
    assert!(lod <= MAX_LOD, "lod {lod} > 15");
    shr3(p0, lod as u32)
}

impl BrickKey {
    /// The brick containing the LOD-0 voxel `p0`, at `lod`: `(p0 >> lod) >> 3`.
    ///
    /// Panics if `lod > 15`.
    #[inline]
    pub fn from_voxel(lod: u8, p0: IVec3) -> Self {
        Self::from_ivec(lod, shr3(voxel_at_lod(p0, lod), 3))
    }

    /// The chunk containing this brick (`>> 3` per axis).
    #[inline]
    pub fn chunk(&self) -> ChunkKey {
        ChunkKey::new(self.lod, self.x >> 3, self.y >> 3, self.z >> 3)
    }

    /// The brick's coordinates inside its chunk, each in 0..8.
    #[inline]
    pub fn local(&self) -> [usize; 3] {
        [(self.x & 7) as usize, (self.y & 7) as usize, (self.z & 7) as usize]
    }

    /// The brick's N2 index inside its chunk (ADR 0020 §2).
    #[inline]
    pub fn n2_in_chunk(&self) -> usize {
        let [x, y, z] = self.local();
        crate::n2::n2(x, y, z)
    }

    /// The smallest voxel coordinate (at this brick's LOD) inside the brick: `8 * key`. Wraps for
    /// keys that do not come from an i32 voxel coordinate.
    #[inline]
    pub fn min_voxel(&self) -> IVec3 {
        IVec3::new(self.x.wrapping_shl(3), self.y.wrapping_shl(3), self.z.wrapping_shl(3))
    }
}

impl ChunkKey {
    /// The chunk containing the LOD-0 voxel `p0`, at `lod`: `(p0 >> lod) >> 6`.
    ///
    /// Panics if `lod > 15`.
    #[inline]
    pub fn from_voxel(lod: u8, p0: IVec3) -> Self {
        Self::from_ivec(lod, shr3(voxel_at_lod(p0, lod), 6))
    }

    /// The region containing this chunk (`>> 2` per axis).
    #[inline]
    pub fn region(&self) -> RegionKey {
        RegionKey::new(self.lod, self.x >> 2, self.y >> 2, self.z >> 2)
    }

    /// The brick at N2 index `n2` (0..512) inside this chunk.
    #[inline]
    pub fn brick(&self, n2: usize) -> BrickKey {
        let [x, y, z] = crate::n2::n2_inv(n2);
        BrickKey::new(
            self.lod,
            self.x.wrapping_shl(3) + x as i32,
            self.y.wrapping_shl(3) + y as i32,
            self.z.wrapping_shl(3) + z as i32,
        )
    }

    /// The smallest voxel coordinate (at this chunk's LOD) inside the chunk: `64 * key`. Wraps for
    /// keys that do not come from an i32 voxel coordinate.
    #[inline]
    pub fn min_voxel(&self) -> IVec3 {
        IVec3::new(self.x.wrapping_shl(6), self.y.wrapping_shl(6), self.z.wrapping_shl(6))
    }
}

impl RegionKey {
    /// The region containing the LOD-0 voxel `p0`, at `lod`: `((p0 >> lod) >> 6) >> 2`.
    ///
    /// Panics if `lod > 15`.
    #[inline]
    pub fn from_voxel(lod: u8, p0: IVec3) -> Self {
        ChunkKey::from_voxel(lod, p0).region()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vx_core::Rng;

    const EDGES: [i32; 17] = [
        i32::MIN,
        i32::MIN + 1,
        -(1 << 28) - 1,
        -(1 << 20) - 1,
        -(1 << 20),
        -65,
        -64,
        -1,
        0,
        1,
        63,
        64,
        (1 << 20) - 1,
        1 << 20,
        1 << 28,
        i32::MAX - 1,
        i32::MAX,
    ];

    fn check_all_pairs(keys: &[BrickKey]) {
        // The literal definition, computed once per key.
        let refs: Vec<(u8, u128)> = keys.iter().map(|k| (k.lod, k.morton_u128())).collect();
        for (&a, ra_ref) in keys.iter().zip(&refs) {
            for (&b, rb_ref) in keys.iter().zip(&refs) {
                let want = ra_ref.cmp(rb_ref);
                assert_eq!(a.cmp(&b), want, "{a:?} vs {b:?}");
                assert_eq!(a.cmp(&b) == Ordering::Equal, a == b);
                let ca = ChunkKey::new(a.lod, a.x, a.y, a.z);
                let cb = ChunkKey::new(b.lod, b.x, b.y, b.z);
                assert_eq!(ca.cmp(&cb), want);
                let ra = RegionKey::new(a.lod, a.x, a.y, a.z);
                let rb = RegionKey::new(b.lod, b.x, b.y, b.z);
                assert_eq!(ra.cmp(&rb), want);
            }
        }
    }

    #[test]
    fn morton_u128_literal_bits() {
        // Biased 0 is 0x8000_0000: bit 31 of every axis set -> bits 93, 94, 95.
        assert_eq!(morton_u128_xyz(0, 0, 0), (1u128 << 93) | (1u128 << 94) | (1u128 << 95));
        // i32::MIN biases to 0.
        assert_eq!(morton_u128_xyz(i32::MIN, i32::MIN, i32::MIN), 0);
        // x = MIN + 1 -> biased 1 -> bit 0; y -> bit 1; z -> bit 2.
        assert_eq!(morton_u128_xyz(i32::MIN + 1, i32::MIN, i32::MIN), 1);
        assert_eq!(morton_u128_xyz(i32::MIN, i32::MIN + 1, i32::MIN), 2);
        assert_eq!(morton_u128_xyz(i32::MIN, i32::MIN, i32::MIN + 1), 4);
        assert_eq!(morton_u128_xyz(i32::MIN + 2, i32::MIN, i32::MIN), 8);
        // All ones.
        assert_eq!(morton_u128_xyz(i32::MAX, i32::MAX, i32::MAX), (1u128 << 96) - 1);
    }

    #[test]
    fn morton_order_edge_and_extreme_keys() {
        let mut keys = Vec::new();
        for lod in [0u8, 1, 7, 15] {
            for &x in &EDGES {
                for &y in &[i32::MIN, -1, 0, 1, i32::MAX] {
                    for &z in &[i32::MIN, 0, i32::MAX, -64] {
                        keys.push(BrickKey::new(lod, x, y, z));
                    }
                }
            }
        }
        check_all_pairs(&keys);
    }

    #[test]
    fn morton_order_random_keys() {
        let mut rng = Rng::new(0x5EED_0001, 0, 0);
        let mut keys = Vec::new();
        for i in 0..1500 {
            let lod = rng.below_u32(16) as u8;
            let coord = |rng: &mut Rng| -> i32 {
                match rng.below_u32(4) {
                    0 => rng.next_u32() as i32,
                    1 => rng.range_i32(-300, 300),
                    2 => EDGES[rng.below_u32(EDGES.len() as u32) as usize],
                    _ => (rng.next_u32() as i32) >> rng.below_u32(31),
                }
            };
            let k = BrickKey::new(lod, coord(&mut rng), coord(&mut rng), coord(&mut rng));
            keys.push(k);
            // Near neighbours exercise single-bit differences.
            if i % 3 == 0 {
                keys.push(BrickKey::new(lod, k.x.wrapping_add(1), k.y, k.z));
                keys.push(BrickKey::new(lod, k.x, k.y ^ 1, k.z));
            }
        }
        check_all_pairs(&keys);
        // Sorting agrees with sorting by the literal definition.
        let mut a = keys.clone();
        a.sort();
        let mut b = keys;
        b.sort_by_key(|k| (k.lod, k.morton_u128()));
        assert_eq!(a, b);
    }

    #[test]
    fn morton_equal_bit_position_tie_goes_to_higher_axis() {
        // x and z differ at the same bit; z decides.
        let a = BrickKey::lod0(1, 0, 0);
        let b = BrickKey::lod0(0, 0, 1);
        assert!(a < b);
        let a = BrickKey::lod0(1, 0, 0);
        let b = BrickKey::lod0(0, 1, 0);
        assert!(a < b);
        // Negative coordinates sort before non-negative ones on the deciding axis.
        assert!(BrickKey::lod0(-1, 0, 0) < BrickKey::lod0(0, 0, 0));
        // lod dominates.
        assert!(
            BrickKey::new(0, i32::MAX, i32::MAX, i32::MAX) < BrickKey::new(1, i32::MIN, i32::MIN, i32::MIN)
        );
    }

    #[test]
    fn floor_shifts_match_floor_division() {
        let mut rng = Rng::new(7, 0, 1);
        let mut values: Vec<i32> = EDGES.to_vec();
        for _ in 0..2000 {
            values.push(rng.next_u32() as i32);
            values.push(rng.range_i32(-1000, 1000));
        }
        for &v in &values {
            for lod in 0..=MAX_LOD {
                let p = IVec3::new(v, v.wrapping_mul(3), -(v / 2));
                let pk = voxel_at_lod(p, lod);
                let fl = |a: i32, d: i64| (a as i64).div_euclid(d) as i32;
                let d = 1i64 << lod;
                assert_eq!(pk, IVec3::new(fl(p.x, d), fl(p.y, d), fl(p.z, d)));
                let b = BrickKey::from_voxel(lod, p);
                assert_eq!(b, BrickKey::new(lod, fl(p.x, d * 8), fl(p.y, d * 8), fl(p.z, d * 8)));
                let c = ChunkKey::from_voxel(lod, p);
                assert_eq!(c, ChunkKey::new(lod, fl(p.x, d * 64), fl(p.y, d * 64), fl(p.z, d * 64)));
                assert_eq!(b.chunk(), c);
                let r = RegionKey::from_voxel(lod, p);
                assert_eq!(r, RegionKey::new(lod, fl(p.x, d * 256), fl(p.y, d * 256), fl(p.z, d * 256)));
                assert_eq!(c.region(), r);
            }
        }
        // Explicit negative cases.
        assert_eq!(BrickKey::from_voxel(0, IVec3::new(-1, -8, -9)), BrickKey::lod0(-1, -1, -2));
        assert_eq!(ChunkKey::from_voxel(0, IVec3::new(-1, -64, -65)), ChunkKey::lod0(-1, -1, -2));
        assert_eq!(ChunkKey::lod0(-1, -4, -5).region(), RegionKey::lod0(-1, -1, -2));
    }

    #[test]
    #[should_panic(expected = "lod 16 > 15")]
    fn lod_above_15_panics() {
        let _ = voxel_at_lod(IVec3::ZERO, 16);
    }

    #[test]
    fn brick_chunk_round_trip() {
        for cx in [-3, 0, 5] {
            let c = ChunkKey::lod0(cx, -cx, 1);
            for i in 0..CHUNK_BRICKS {
                let b = c.brick(i);
                assert_eq!(b.chunk(), c);
                assert_eq!(b.n2_in_chunk(), i);
                assert_eq!(b.min_voxel(), c.min_voxel() + IVec3::from(b.local().map(|v| v as i32)) * 8);
            }
        }
    }
}
