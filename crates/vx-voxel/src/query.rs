//! ADR 0020 §10: `VoxelQuery` (material, brick view, overlap) and the world statistics.
//!
//! Ray casting is not a `VoxelQuery` method; it lives in `vx-raycast` (§11).

use crate::brick::{BrickMaterials, BrickPayload};
use crate::edit::MatFilter;
use crate::key::{BrickKey, MaterialId};
use crate::n2::n2;
use vx_core::IVec3;

/// An integer box, `min` inclusive and `max` exclusive (as `Shape::Box`). A box with
/// `min[a] >= max[a]` on some axis is empty.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IAabb {
    /// Smallest voxel (inclusive).
    pub min: IVec3,
    /// One past the largest voxel (exclusive).
    pub max: IVec3,
}

impl IAabb {
    /// `true` if `min[a] >= max[a]` on some axis.
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.min.cmpge(self.max).any()
    }
}

/// The result of [`VoxelQuery::overlap`]: per-material counts of the non-empty voxels in the box
/// whose material passes the filter, sorted by material, zero entries omitted.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct OverlapSummary {
    /// `(material, count)`, sorted by material, no zero counts.
    pub counts: Vec<(MaterialId, u64)>,
}

impl OverlapSummary {
    /// The total count over all materials.
    pub fn total(&self) -> u64 {
        self.counts.iter().map(|&(_, n)| n).sum()
    }
}

/// A mixed brick: occupancy and material access only (no id, generation, offset or allocation
/// data).
#[derive(Clone, Copy, Debug)]
pub struct MixedBrick<'a> {
    payload: BrickPayload<'a>,
}

impl<'a> MixedBrick<'a> {
    pub(crate) fn new(payload: BrickPayload<'a>) -> Self {
        Self { payload }
    }

    /// Occupancy in N2 order (word w = 4³ block w).
    #[inline]
    pub fn occupancy(&self) -> [u64; 8] {
        self.payload.occupancy()
    }

    /// Whether all 512 voxels are non-empty (with several materials).
    #[inline]
    pub fn is_full(&self) -> bool {
        self.payload.is_full()
    }

    /// Number of non-empty voxels.
    #[inline]
    pub fn count(&self) -> usize {
        self.payload.count()
    }

    /// The material at N2 index `i` (0 if empty).
    #[inline]
    pub fn material_at_n2(&self, i: usize) -> MaterialId {
        self.payload.material_at(i)
    }

    /// The material at brick-local coordinates (each 0..8).
    #[inline]
    pub fn material_at(&self, local: [usize; 3]) -> MaterialId {
        self.payload.material_at(n2(local[0], local[1], local[2]))
    }

    /// All 512 materials in N2 order.
    #[inline]
    pub fn to_materials(&self) -> BrickMaterials {
        self.payload.to_materials()
    }

    /// Whether the brick is stored in raw mode (more than 255 distinct materials).
    #[inline]
    pub fn is_raw(&self) -> bool {
        self.payload.is_raw()
    }
}

/// A read-only view of one brick (§10).
#[derive(Clone, Copy, Debug)]
pub enum BrickView<'a> {
    /// All voxels empty (also every brick outside the extent).
    Empty,
    /// All 512 voxels non-empty with one material.
    Uniform(MaterialId),
    /// Anything else.
    Mixed(MixedBrick<'a>),
}

impl BrickView<'_> {
    /// The material at N2 index `i`.
    #[inline]
    pub fn material_at_n2(&self, i: usize) -> MaterialId {
        match self {
            BrickView::Empty => 0,
            BrickView::Uniform(m) => *m,
            BrickView::Mixed(b) => b.material_at_n2(i),
        }
    }

    /// All 512 materials in N2 order.
    pub fn to_materials(&self) -> BrickMaterials {
        match self {
            BrickView::Empty => [0; 512],
            BrickView::Uniform(m) => [*m; 512],
            BrickView::Mixed(b) => b.to_materials(),
        }
    }

    /// Occupancy in N2 order.
    pub fn occupancy(&self) -> [u64; 8] {
        match self {
            BrickView::Empty => [0; 8],
            BrickView::Uniform(_) => [!0; 8],
            BrickView::Mixed(b) => b.occupancy(),
        }
    }
}

/// Voxel queries (§10).
pub trait VoxelQuery {
    /// The material of LOD-0 voxel `p` (0 outside the extent).
    fn material(&self, p: IVec3) -> MaterialId;

    /// A view of a brick. Bricks outside the extent are [`BrickView::Empty`]. In M1 this panics,
    /// in every build profile, on a key with `lod > 0`.
    fn brick(&self, key: BrickKey) -> BrickView<'_>;

    /// Per-material counts of the non-empty voxels in `aabb` whose material passes `filter`.
    /// Voxels outside the extent are empty; an empty box gives empty counts. Never fails.
    fn overlap(&self, aabb: IAabb, filter: &MatFilter) -> OverlapSummary;
}

/// World statistics (plain counters, §10).
///
/// A **surface voxel** is a non-empty voxel with at least one empty 6-neighbour; voxels outside
/// the extent count as empty neighbours.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct VoxelStats {
    /// Empty chunk entries.
    pub chunks_empty: u64,
    /// Uniform chunk entries.
    pub chunks_uniform: u64,
    /// Node chunk entries.
    pub chunks_node: u64,
    /// Bricks inside Uniform chunks (512 per chunk).
    pub bricks_in_uniform_chunks: u64,
    /// Inline uniform bricks inside nodes.
    pub node_bricks_uniform: u64,
    /// Payload bricks with `full = 1` (several materials).
    pub node_bricks_full_mixed: u64,
    /// Payload bricks with `full = 0`.
    pub node_bricks_partial: u64,
    /// Payload bricks in raw mode (code 5).
    pub raw_mode_bricks: u64,
    /// Sum of §3 payload lengths (without granule padding).
    pub payload_bytes: u64,
    /// Sum of serialised node blob lengths (headers, masks, arrays, padding and payloads).
    pub node_blob_bytes: u64,
    /// Non-empty voxels.
    pub nonempty_voxels: u64,
    /// Non-empty voxels with at least one empty 6-neighbour.
    pub surface_voxels: u64,
}
