//! ADR 0020 §7 "Application": the per-chunk primitive (one op on one chunk) and the scratch it
//! edits.
//!
//! A [`ChunkScratch`] is a working copy of one chunk for the duration of an apply. It starts from
//! the chunk's representation at the start of the apply (Empty, Uniform or a Node, borrowed) and
//! decodes a brick into 512 materials the first time an op can change it. Ops are applied to it
//! in sequence order with [`apply_op_to_chunk`]. Each voxel's result depends only on its own
//! material and the op, so applying each op chunk by chunk equals applying it to the whole world,
//! and the chunks of an apply can be processed in any order or in parallel.
//!
//! At the end of the apply the scratch is reduced to its **net** difference from the start
//! (`finish`, crate-internal): bricks with no changed voxel are dropped even if ops changed and
//! restored them.

use std::collections::BTreeMap;

use crate::brick::{BrickMaterials, EncodedBrick, encode_brick};
use crate::edit::{EditOp, Shape};
use crate::extent::{Extent, VoxelBox};
use crate::key::{BRICK_EDGE, CHUNK_EDGE, ChunkKey, MaterialId};
use crate::n2::n2;
use crate::node::{ChunkNode, NodeBrick};
use vx_core::IVec3;

/// The start representation of a chunk.
#[derive(Clone, Copy, Debug)]
pub(crate) enum StartRepr<'w> {
    Empty,
    Uniform(MaterialId),
    Node(&'w ChunkNode),
}

#[derive(Clone)]
struct ScratchBrick {
    start: BrickMaterials,
    cur: BrickMaterials,
}

/// A working copy of one chunk during an apply (see the module documentation).
#[derive(Clone)]
pub struct ChunkScratch<'w> {
    key: ChunkKey,
    start: StartRepr<'w>,
    bricks: Vec<Option<Box<ScratchBrick>>>,
    voxels_tested: u64,
    bricks_materialized: u64,
}

impl core::fmt::Debug for ChunkScratch<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ChunkScratch")
            .field("key", &self.key)
            .field("start", &self.start)
            .field("materialized", &self.bricks.iter().filter(|b| b.is_some()).count())
            .finish()
    }
}

/// The net result of one brick of a scratch.
#[derive(Clone, Debug)]
pub(crate) struct BrickChange {
    /// N2 index of the brick inside the chunk.
    pub index: usize,
    /// Voxels whose material differs between start and end (N2 bit mask).
    pub changed: [u64; 8],
    /// Voxels whose occupancy differs between start and end.
    pub occ_change: [u64; 8],
    /// Whether the brick was non-empty at the start.
    pub start_nonempty: bool,
    /// The brick's end content, encoded.
    pub end: EncodedBrick,
}

/// The net result of one chunk of an apply.
#[derive(Clone, Debug)]
pub(crate) struct ChunkOutcome {
    pub key: ChunkKey,
    /// Bricks with at least one changed voxel, by N2 index.
    pub changes: Vec<BrickChange>,
    /// Start materials of changed voxels (0 excluded).
    pub removed: BTreeMap<MaterialId, u64>,
    /// End materials of changed voxels (0 excluded).
    pub added: BTreeMap<MaterialId, u64>,
    pub voxels_tested: u64,
    pub bricks_materialized: u64,
    pub bricks_encoded: u64,
}

impl<'w> ChunkScratch<'w> {
    pub(crate) fn new(key: ChunkKey, start: StartRepr<'w>) -> Self {
        ChunkScratch { key, start, bricks: vec![None; 512], voxels_tested: 0, bricks_materialized: 0 }
    }

    /// A scratch for an all-empty chunk.
    pub fn empty(key: ChunkKey) -> Self {
        Self::new(key, StartRepr::Empty)
    }

    /// A scratch for a Uniform chunk of material `m`.
    pub fn uniform(key: ChunkKey, m: MaterialId) -> Self {
        Self::new(key, StartRepr::Uniform(m))
    }

    /// A scratch for a Node chunk.
    pub fn from_node(key: ChunkKey, node: &'w ChunkNode) -> Self {
        Self::new(key, StartRepr::Node(node))
    }

    /// The chunk's key.
    #[inline]
    pub fn key(&self) -> ChunkKey {
        self.key
    }

    /// Membership evaluations performed so far (a work counter).
    #[inline]
    pub fn voxels_tested(&self) -> u64 {
        self.voxels_tested
    }

    /// The current material of the chunk-local voxel `local` (each coordinate 0..64).
    pub fn material(&self, local: [usize; 3]) -> MaterialId {
        let b = n2(local[0] >> 3, local[1] >> 3, local[2] >> 3);
        let v = n2(local[0] & 7, local[1] & 7, local[2] & 7);
        match &self.bricks[b] {
            Some(sb) => sb.cur[v],
            None => self.start_material(b, v),
        }
    }

    fn start_material(&self, b: usize, v: usize) -> MaterialId {
        match self.start {
            StartRepr::Empty => 0,
            StartRepr::Uniform(m) => m,
            StartRepr::Node(node) => match node.brick(b) {
                None => 0,
                Some(NodeBrick::Uniform(m)) => m,
                Some(NodeBrick::Payload(p)) => p.material_at(v),
            },
        }
    }

    /// `Some(m)` if the whole brick is material `m` at the start (`Some(0)` if empty).
    fn start_uniform(&self, b: usize) -> Option<MaterialId> {
        match self.start {
            StartRepr::Empty => Some(0),
            StartRepr::Uniform(m) => Some(m),
            StartRepr::Node(node) => match node.brick(b) {
                None => Some(0),
                Some(NodeBrick::Uniform(m)) => Some(m),
                Some(NodeBrick::Payload(_)) => None,
            },
        }
    }

    fn start_materials(&self, b: usize) -> BrickMaterials {
        match self.start {
            StartRepr::Empty => [0; 512],
            StartRepr::Uniform(m) => [m; 512],
            StartRepr::Node(node) => match node.brick(b) {
                None => [0; 512],
                Some(NodeBrick::Uniform(m)) => [m; 512],
                Some(NodeBrick::Payload(p)) => p.to_materials(),
            },
        }
    }

    fn brick_mut(&mut self, b: usize) -> &mut ScratchBrick {
        if self.bricks[b].is_none() {
            let start = self.start_materials(b);
            self.bricks[b] = Some(Box::new(ScratchBrick { start, cur: start }));
            self.bricks_materialized += 1;
        }
        self.bricks[b].as_mut().expect("materialized above")
    }

    /// Reduces the scratch to its net difference from the start.
    pub(crate) fn finish(self) -> ChunkOutcome {
        let mut out = ChunkOutcome {
            key: self.key,
            changes: Vec::new(),
            removed: BTreeMap::new(),
            added: BTreeMap::new(),
            voxels_tested: self.voxels_tested,
            bricks_materialized: self.bricks_materialized,
            bricks_encoded: 0,
        };
        for (index, sb) in self.bricks.into_iter().enumerate() {
            let Some(sb) = sb else { continue };
            let mut changed = [0u64; 8];
            let mut occ_change = [0u64; 8];
            let mut start_nonempty = false;
            for i in 0..512 {
                let (s, e) = (sb.start[i], sb.cur[i]);
                start_nonempty |= s != 0;
                if s != e {
                    changed[i >> 6] |= 1u64 << (i & 63);
                    if (s == 0) != (e == 0) {
                        occ_change[i >> 6] |= 1u64 << (i & 63);
                    }
                    if s != 0 {
                        *out.removed.entry(s).or_insert(0) += 1;
                    }
                    if e != 0 {
                        *out.added.entry(e).or_insert(0) += 1;
                    }
                }
            }
            if changed.iter().any(|&w| w != 0) {
                out.bricks_encoded += 1;
                out.changes.push(BrickChange {
                    index,
                    changed,
                    occ_change,
                    start_nonempty,
                    end: encode_brick(&sb.cur),
                });
            }
        }
        out
    }
}

/// The per-chunk primitive: applies one op to one chunk's scratch. Only voxels inside the op's
/// AABB clipped to `extent` (and to the chunk) are evaluated.
pub fn apply_op_to_chunk(op: &EditOp, extent: &Extent, scratch: &mut ChunkScratch<'_>) {
    if let Some(b) = op.clipped_aabb(extent) {
        apply_op_clipped(op, &b, scratch);
    }
}

/// [`apply_op_to_chunk`] with the clipped AABB already computed.
pub(crate) fn apply_op_clipped(op: &EditOp, clipped: &VoxelBox, scratch: &mut ChunkScratch<'_>) {
    let cmin = scratch.key.min_voxel();
    let chunk_box = VoxelBox { lo: cmin, hi: cmin + IVec3::splat(CHUNK_EDGE - 1) };
    let Some(b) = clipped.intersect(&chunk_box) else { return };
    let (shape, kind): (&Shape, OpKind<'_>) = match op {
        EditOp::Carve { shape, filter } => (shape, OpKind::Carve(filter)),
        EditOp::Fill { shape, mat, replace } => (shape, OpKind::Fill(*mat, replace)),
    };
    for bz in (b.lo.z >> 3)..=(b.hi.z >> 3) {
        for by in (b.lo.y >> 3)..=(b.hi.y >> 3) {
            for bx in (b.lo.x >> 3)..=(b.hi.x >> 3) {
                let bidx = n2((bx & 7) as usize, (by & 7) as usize, (bz & 7) as usize);
                // Skip bricks that no voxel of this op can change.
                if scratch.bricks[bidx].is_none()
                    && let Some(m) = scratch.start_uniform(bidx)
                {
                    let inert = match kind {
                        OpKind::Carve(filter) => m == 0 || !filter.passes(m),
                        OpKind::Fill(mat, replace) => m == mat || !replace.passes(m),
                    };
                    if inert {
                        continue;
                    }
                }
                let bmin = IVec3::new(bx, by, bz) * BRICK_EDGE;
                let lo = b.lo.max(bmin);
                let hi = b.hi.min(bmin + IVec3::splat(BRICK_EDGE - 1));
                let mut tested = 0u64;
                let sb = scratch.brick_mut(bidx);
                for z in lo.z..=hi.z {
                    for y in lo.y..=hi.y {
                        for x in lo.x..=hi.x {
                            let i = n2((x & 7) as usize, (y & 7) as usize, (z & 7) as usize);
                            let cur = sb.cur[i];
                            match kind {
                                OpKind::Carve(filter) => {
                                    if cur != 0 && filter.passes(cur) {
                                        tested += 1;
                                        if shape.contains_in_aabb(IVec3::new(x, y, z)) {
                                            sb.cur[i] = 0;
                                        }
                                    }
                                }
                                OpKind::Fill(mat, replace) => {
                                    if cur != mat && replace.passes(cur) {
                                        tested += 1;
                                        if shape.contains_in_aabb(IVec3::new(x, y, z)) {
                                            sb.cur[i] = mat;
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                scratch.voxels_tested += tested;
            }
        }
    }
}

#[derive(Clone, Copy)]
enum OpKind<'a> {
    Carve(&'a crate::edit::MatFilter),
    Fill(MaterialId, &'a crate::edit::MatFilter),
}
