//! A read-only view of a chunk store for traversal (`vx-raycast`, ADR 0020 §4 and §11).
//!
//! It exposes the extent, the 8-byte chunk entries, each node's masks and `brick_ref` array, and
//! payload access **resolved through `brick_ref`** (never by slicing a blob). The M1
//! [`VoxelWorld`](crate::VoxelWorld) implements it; `vx-world`'s streamed store (M2) can implement
//! it over a GPU-style pool, where `brick_ref` is an absolute granule offset.

use crate::brick::BrickPayload;
use crate::entry::{ChunkEntry, EntryValue};
use crate::extent::Extent;
use crate::key::{ChunkKey, MaterialId};
use crate::n2::n2;
use crate::node::{BRICK_REF_UNIFORM, NodeMasks};
use vx_core::IVec3;

/// One node as traversal sees it.
#[derive(Clone, Copy, Debug)]
pub struct NodeView<'a> {
    /// The node's LOD.
    pub lod: u8,
    /// The brick masks.
    pub masks: &'a NodeMasks,
    /// `brick_ref`, one per non-empty brick in N2 rank order: `0x8000_0000 | material` for a
    /// uniform brick, else a payload reference to pass to [`VoxelGridView::payload`].
    pub brick_ref: &'a [u32],
}

/// Read-only access to a chunk store (see the module documentation).
pub trait VoxelGridView {
    /// The store's extent (LOD 0).
    fn extent(&self) -> Extent;

    /// The entry of a chunk, `None` outside the extent (or for `lod > 0` in M1).
    fn entry(&self, chunk: ChunkKey) -> Option<ChunkEntry>;

    /// The node a Node entry refers to. Panics on a reference the store did not hand out.
    fn node(&self, node_ref: u32) -> NodeView<'_>;

    /// The payload a non-uniform `brick_ref` of node `node_ref` refers to.
    fn payload(&self, node_ref: u32, brick_ref: u32) -> BrickPayload<'_>;
}

/// The material of LOD-0 voxel `p` read through a [`VoxelGridView`] only (entries, masks,
/// `brick_ref`, payload by rank). A reference for traversal code; it equals
/// `VoxelQuery::material` on the same store (tested).
pub fn material_via_view<V: VoxelGridView + ?Sized>(view: &V, p: IVec3) -> MaterialId {
    let Some(entry) = view.entry(ChunkKey::from_voxel(0, p)) else { return 0 };
    match entry.value() {
        EntryValue::Empty(_) | EntryValue::NotResident => 0,
        EntryValue::Uniform { material, .. } => material,
        EntryValue::Node { node_ref } => {
            let node = view.node(node_ref);
            let b = n2(((p.x >> 3) & 7) as usize, ((p.y >> 3) & 7) as usize, ((p.z >> 3) & 7) as usize);
            if !node.masks.is_nonempty(b) {
                return 0;
            }
            let r = node.brick_ref[node.masks.rank(b)];
            if r & BRICK_REF_UNIFORM != 0 {
                return (r & 0xFFFF) as MaterialId;
            }
            view.payload(node_ref, r).material_at(n2(
                (p.x & 7) as usize,
                (p.y & 7) as usize,
                (p.z & 7) as usize,
            ))
        }
    }
}
