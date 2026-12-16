//! ADR 0020 §4 "World extent (M1)": a fixed, chunk-aligned LOD-0 extent of at most 2¹⁵ voxels
//! (512 chunks) per axis. Voxels outside it read as empty and edits do not change them.

use crate::key::{BrickKey, CHUNK_EDGE, ChunkKey};
use vx_core::IVec3;

/// The largest extent per axis, in voxels (§4: 2¹⁵; §11's exactness precondition depends on it).
pub const MAX_EXTENT_VOXELS: u32 = 1 << 15;

/// The largest extent per axis, in chunks.
pub const MAX_EXTENT_CHUNKS: u32 = MAX_EXTENT_VOXELS / CHUNK_EDGE as u32;

/// An inclusive voxel box `[lo, hi]`; empty if `lo > hi` on some axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct VoxelBox {
    /// Smallest voxel (inclusive).
    pub lo: IVec3,
    /// Largest voxel (inclusive).
    pub hi: IVec3,
}

impl VoxelBox {
    /// `true` if `lo > hi` on some axis.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.lo.x > self.hi.x || self.lo.y > self.hi.y || self.lo.z > self.hi.z
    }

    /// The intersection, `None` if empty.
    #[inline]
    pub fn intersect(&self, o: &VoxelBox) -> Option<VoxelBox> {
        let b = VoxelBox { lo: self.lo.max(o.lo), hi: self.hi.min(o.hi) };
        (!b.is_empty()).then_some(b)
    }

    /// Number of voxels (0 if empty).
    #[inline]
    pub fn volume(&self) -> u128 {
        if self.is_empty() {
            return 0;
        }
        let e = |a: i32, b: i32| (b as i64 - a as i64 + 1) as u128;
        e(self.lo.x, self.hi.x) * e(self.lo.y, self.hi.y) * e(self.lo.z, self.hi.z)
    }

    /// Whether `p` lies in the box.
    #[inline]
    pub fn contains(&self, p: IVec3) -> bool {
        p.cmpge(self.lo).all() && p.cmple(self.hi).all()
    }
}

/// Why an extent was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExtentError {
    /// Zero (or negative) size on an axis.
    EmptyAxis {
        /// The axis (0 = x, 1 = y, 2 = z).
        axis: usize,
    },
    /// More than 2¹⁵ voxels (512 chunks) on an axis.
    TooLarge {
        /// The axis.
        axis: usize,
    },
    /// Voxel bounds that are not multiples of 64.
    NotChunkAligned,
    /// Voxel bounds outside the i32 range.
    OutOfRange,
}

impl core::fmt::Display for ExtentError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "invalid world extent: {self:?}")
    }
}

impl std::error::Error for ExtentError {}

/// A chunk-aligned LOD-0 extent: chunks `min_chunk .. min_chunk + size` per axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Extent {
    min_chunk: IVec3,
    size: [u32; 3],
}

impl Extent {
    /// An extent from its first chunk and its size in chunks (1..=512 per axis).
    pub fn from_chunks(min_chunk: IVec3, size_chunks: [u32; 3]) -> Result<Extent, ExtentError> {
        let m = [min_chunk.x, min_chunk.y, min_chunk.z];
        for (axis, &s) in size_chunks.iter().enumerate() {
            if s == 0 {
                return Err(ExtentError::EmptyAxis { axis });
            }
            if s > MAX_EXTENT_CHUNKS {
                return Err(ExtentError::TooLarge { axis });
            }
            let lo = m[axis] as i64 * CHUNK_EDGE as i64;
            let hi = (m[axis] as i64 + s as i64) * CHUNK_EDGE as i64 - 1;
            if lo < i32::MIN as i64 || hi > i32::MAX as i64 {
                return Err(ExtentError::OutOfRange);
            }
        }
        Ok(Extent { min_chunk, size: size_chunks })
    }

    /// An extent from voxel bounds, `min` inclusive and `max` exclusive, both multiples of 64.
    pub fn from_voxels(min: IVec3, max: IVec3) -> Result<Extent, ExtentError> {
        let (lo, hi) = (min.to_array(), max.to_array());
        let mut size = [0u32; 3];
        for axis in 0..3 {
            let span = hi[axis] as i64 - lo[axis] as i64;
            if span <= 0 {
                return Err(ExtentError::EmptyAxis { axis });
            }
            if span > MAX_EXTENT_VOXELS as i64 {
                return Err(ExtentError::TooLarge { axis });
            }
            if lo[axis].rem_euclid(CHUNK_EDGE) != 0 || hi[axis].rem_euclid(CHUNK_EDGE) != 0 {
                return Err(ExtentError::NotChunkAligned);
            }
            size[axis] = (span / CHUNK_EDGE as i64) as u32;
        }
        Extent::from_chunks(IVec3::new(lo[0] >> 6, lo[1] >> 6, lo[2] >> 6), size)
    }

    /// The first chunk (smallest coordinates).
    #[inline]
    pub fn min_chunk(&self) -> IVec3 {
        self.min_chunk
    }

    /// Size in chunks per axis.
    #[inline]
    pub fn size_chunks(&self) -> [u32; 3] {
        self.size
    }

    /// Number of chunks.
    #[inline]
    pub fn chunk_count(&self) -> usize {
        self.size.iter().map(|&s| s as usize).product()
    }

    /// The smallest voxel inside the extent.
    #[inline]
    pub fn min_voxel(&self) -> IVec3 {
        self.min_chunk * CHUNK_EDGE
    }

    /// The largest voxel inside the extent (inclusive).
    #[inline]
    pub fn max_voxel(&self) -> IVec3 {
        // In i64: (min + size) * 64 can be 2^31 at the top of the i32 range.
        let f = |m: i32, s: u32| ((m as i64 + s as i64) * CHUNK_EDGE as i64 - 1) as i32;
        IVec3::new(
            f(self.min_chunk.x, self.size[0]),
            f(self.min_chunk.y, self.size[1]),
            f(self.min_chunk.z, self.size[2]),
        )
    }

    /// The extent as an inclusive voxel box.
    #[inline]
    pub fn voxel_box(&self) -> VoxelBox {
        VoxelBox { lo: self.min_voxel(), hi: self.max_voxel() }
    }

    /// Whether voxel `p` lies inside.
    #[inline]
    pub fn contains_voxel(&self, p: IVec3) -> bool {
        self.voxel_box().contains(p)
    }

    /// Linear index (`x + sx * (y + sy * z)`) of a LOD-0 chunk, `None` outside or for `lod > 0`.
    #[inline]
    pub fn chunk_index(&self, c: ChunkKey) -> Option<usize> {
        if c.lod != 0 {
            return None;
        }
        let r = [
            c.x as i64 - self.min_chunk.x as i64,
            c.y as i64 - self.min_chunk.y as i64,
            c.z as i64 - self.min_chunk.z as i64,
        ];
        if (0..3).any(|a| r[a] < 0 || r[a] >= self.size[a] as i64) {
            return None;
        }
        let s = self.size.map(|v| v as usize);
        Some(r[0] as usize + s[0] * (r[1] as usize + s[1] * r[2] as usize))
    }

    /// The LOD-0 chunk at linear index `i`.
    #[inline]
    pub fn chunk_at(&self, i: usize) -> ChunkKey {
        let s = self.size.map(|v| v as usize);
        debug_assert!(i < s[0] * s[1] * s[2]);
        ChunkKey::lod0(
            self.min_chunk.x + (i % s[0]) as i32,
            self.min_chunk.y + ((i / s[0]) % s[1]) as i32,
            self.min_chunk.z + (i / (s[0] * s[1])) as i32,
        )
    }

    /// Whether a LOD-0 chunk lies inside.
    #[inline]
    pub fn contains_chunk(&self, c: ChunkKey) -> bool {
        self.chunk_index(c).is_some()
    }

    /// Whether a LOD-0 brick lies inside.
    #[inline]
    pub fn contains_brick(&self, b: BrickKey) -> bool {
        self.contains_chunk(b.chunk())
    }

    /// `b` clipped to the extent, `None` if the result is empty.
    #[inline]
    pub fn clip(&self, b: &VoxelBox) -> Option<VoxelBox> {
        b.intersect(&self.voxel_box())
    }

    /// Every chunk of the extent, sorted in Morton order.
    pub fn chunks_morton(&self) -> Vec<ChunkKey> {
        let mut v: Vec<ChunkKey> = (0..self.chunk_count()).map(|i| self.chunk_at(i)).collect();
        v.sort_unstable();
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extent_limits() {
        assert!(Extent::from_chunks(IVec3::ZERO, [512, 1, 512]).is_ok());
        assert_eq!(Extent::from_chunks(IVec3::ZERO, [513, 1, 1]), Err(ExtentError::TooLarge { axis: 0 }));
        assert_eq!(Extent::from_chunks(IVec3::ZERO, [1, 0, 1]), Err(ExtentError::EmptyAxis { axis: 1 }));
        assert!(Extent::from_voxels(IVec3::splat(-64), IVec3::new(32768 - 64, 64, 64)).is_ok());
        assert_eq!(
            Extent::from_voxels(IVec3::ZERO, IVec3::new(64, 32768 + 64, 64)),
            Err(ExtentError::TooLarge { axis: 1 })
        );
        assert_eq!(
            Extent::from_voxels(IVec3::ZERO, IVec3::new(64, 64, 65)),
            Err(ExtentError::NotChunkAligned)
        );
        assert_eq!(Extent::from_chunks(IVec3::new(1 << 25, 0, 0), [1, 1, 1]), Err(ExtentError::OutOfRange));
        let e = Extent::from_chunks(IVec3::new(-(1 << 25), 0, (1 << 25) - 512), [512, 1, 512]).unwrap();
        assert_eq!(e.min_voxel().x, i32::MIN);
        assert_eq!(e.max_voxel().z, i32::MAX);
    }

    #[test]
    fn chunk_index_round_trip() {
        let e = Extent::from_chunks(IVec3::new(-2, -1, 3), [3, 2, 4]).unwrap();
        for i in 0..e.chunk_count() {
            let c = e.chunk_at(i);
            assert_eq!(e.chunk_index(c), Some(i));
        }
        assert_eq!(e.chunk_index(ChunkKey::lod0(1, 0, 3)), None);
        assert_eq!(e.chunk_index(ChunkKey::new(1, -2, -1, 3)), None);
        let m = e.chunks_morton();
        assert!(m.windows(2).all(|w| w[0] < w[1]));
        assert_eq!(m.len(), 24);
    }
}
