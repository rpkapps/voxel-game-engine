//! ADR 0021 §5: the presentation view of a voxel store, **for `vx-epoch` only**.
//!
//! The epoch producer reads ids, generations, content and logical entries through
//! [`PresentationView`]. Simulation code must never read ids, generations or allocation order
//! (ADR 0006 §1), so:
//!
//! - `lib.rs` does not re-export this module's items (no `pub use`, no glob): `use vx_voxel::*`
//!   cannot bring the trait into scope, and a crate that calls its methods must name the trait
//!   or this module;
//! - ADR 0020 §8's source scan (`tests/source_scan.rs`) fails if a `.rs` file under `crates/`
//!   outside `vx-voxel` and `vx-epoch` names either, or if any file contains a `pub use` whose
//!   path names either, or if `vx-voxel` contains a glob `pub use`.
//!
//! `VoxelWorld` implements the trait in M1 (in `world.rs`, beside its private state).
//!
//! **Order.** Chunks are visited in Morton order of [`ChunkKey`]; a chunk's bricks in Morton order
//! of [`BrickKey`], which is not N2 order (ADR 0020 §1, §2). Within one chunk all bricks share the
//! coordinate bits above bit 2, so their Morton order is the interleave of the local coordinates
//! (x bit i at 3i, y at 3i + 1, z at 3i + 2): the fixed permutation [`N2_IN_MORTON_ORDER`], which
//! a test checks against a sort. Across chunks the chunk's Morton order decides, because the
//! highest differing interleaved bit lies in the chunk part of the coordinates.

use crate::entry::LogicalEntry;
use crate::extent::Extent;
use crate::id::BrickId;
use crate::key::{BrickKey, ChunkKey};
use crate::n2::n2;
use crate::node::NodeBrick;

/// `N2_IN_MORTON_ORDER[m]` is the N2 index (ADR 0020 §2) of the brick at position `m` when the
/// 512 bricks of one chunk are sorted in Morton order of [`BrickKey`].
pub const N2_IN_MORTON_ORDER: [u16; 512] = n2_in_morton_order();

const fn n2_in_morton_order() -> [u16; 512] {
    let mut out = [0u16; 512];
    let mut m = 0usize;
    while m < 512 {
        let (mut x, mut y, mut z) = (0usize, 0usize, 0usize);
        let mut i = 0;
        while i < 3 {
            x |= ((m >> (3 * i)) & 1) << i;
            y |= ((m >> (3 * i + 1)) & 1) << i;
            z |= ((m >> (3 * i + 2)) & 1) << i;
            i += 1;
        }
        out[m] = n2(x, y, z) as u16;
        m += 1;
    }
    out
}

/// The presentation view of a voxel store (ADR 0021 §5). **For `vx-epoch` only** (see the module
/// documentation).
///
/// Implemented by `VoxelWorld` in M1 and by `vx-world`'s store from M2.
pub trait PresentationView {
    /// The store's apply counter: 0 for a built world, + 1 per apply (including one that changes
    /// nothing). Equals the last apply's `PresentationDelta::apply_seq()`.
    fn apply_seq(&self) -> u64;

    /// The world's chunk-aligned LOD-0 extent.
    fn extent(&self) -> Extent;

    /// The logical entry of a chunk of the extent.
    ///
    /// Panics if `chunk` lies outside the extent (or has `lod > 0`), or if its entry is "not
    /// resident" (which no M1 store produces).
    fn entry(&self, chunk: ChunkKey) -> LogicalEntry;

    /// Id, generation and content of a non-empty brick; `None` for an empty brick, a brick
    /// outside the extent or `lod > 0`. A Uniform chunk's brick at N2 index i gives
    /// `(base + i, its generation, NodeBrick::Uniform(material))`. A payload's canonical bytes
    /// are `BrickPayload::bytes()`.
    fn brick(&self, key: BrickKey) -> Option<(BrickId, u16, NodeBrick<'_>)>;

    /// Calls `f` for every chunk of the extent, in Morton order, with its logical entry.
    fn for_each_chunk(&self, f: &mut dyn FnMut(ChunkKey, LogicalEntry)) {
        for c in self.extent().chunks_morton() {
            f(c, self.entry(c));
        }
    }

    /// Calls `f` for every non-empty brick of `chunk`, in Morton order of [`BrickKey`] (through
    /// [`N2_IN_MORTON_ORDER`]), with its key, id, generation and content. A Uniform chunk yields
    /// all 512 bricks; an Empty chunk or one outside the extent yields none.
    fn for_each_brick(&self, chunk: ChunkKey, f: &mut dyn FnMut(BrickKey, BrickId, u16, NodeBrick<'_>)) {
        for &i in N2_IN_MORTON_ORDER.iter() {
            let key = chunk.brick(i as usize);
            if let Some((id, generation, content)) = self.brick(key) {
                f(key, id, generation, content);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::n2::n2_inv;

    /// ADR 0021 §5: the fixed permutation equals a sort of each chunk's 512 brick keys in
    /// Morton order (`BrickKey: Ord`), for chunks at the origin, at negative coordinates, at
    /// mixed signs and at the extremes of the coordinate range, and it is not N2 order.
    #[test]
    fn n2_in_morton_order_matches_a_sort_of_brick_keys() {
        let lim = i32::MAX >> 6; // the largest chunk coordinate whose voxels fit in i32
        let chunks = [
            ChunkKey::lod0(0, 0, 0),
            ChunkKey::lod0(1, 2, 3),
            ChunkKey::lod0(-1, -1, -1),
            ChunkKey::lod0(-5, 7, -9),
            ChunkKey::lod0(lim, lim, lim),
            ChunkKey::lod0(-lim - 1, -lim - 1, -lim - 1),
            ChunkKey::lod0(lim, -lim - 1, 0),
        ];
        for c in chunks {
            let mut keys: Vec<BrickKey> = (0..512).map(|i| c.brick(i)).collect();
            keys.sort();
            let from_perm: Vec<BrickKey> = N2_IN_MORTON_ORDER.iter().map(|&i| c.brick(i as usize)).collect();
            assert_eq!(from_perm, keys, "chunk {c:?}");
        }
        // A permutation of 0..512 ...
        let mut seen = [false; 512];
        for &i in N2_IN_MORTON_ORDER.iter() {
            assert!(!seen[i as usize]);
            seen[i as usize] = true;
        }
        // ... that differs from N2 order (ADR 0020 §1): the first difference is at position 2,
        // where Morton order has (0, 1, 0) and N2 order (2, 0, 0).
        assert_eq!(&N2_IN_MORTON_ORDER[..2], &[0, 1]);
        assert_eq!(n2_inv(N2_IN_MORTON_ORDER[2] as usize), [0, 1, 0]);
        assert_eq!(n2_inv(2), [2, 0, 0]);
    }

    /// Bricks of different chunks sort by chunk: the Morton order of all bricks of a block of
    /// chunks is the chunks' Morton order, each followed by its bricks in permutation order.
    #[test]
    fn brick_morton_order_across_chunks_follows_chunk_order() {
        let mut chunks = Vec::new();
        for z in -1..=1 {
            for y in -1..=1 {
                for x in -1..=1 {
                    chunks.push(ChunkKey::lod0(x, y, z));
                }
            }
        }
        chunks.sort();
        let mut all: Vec<BrickKey> = chunks.iter().flat_map(|c| (0..512).map(|i| c.brick(i))).collect();
        all.sort();
        let want: Vec<BrickKey> = chunks
            .iter()
            .flat_map(|c| N2_IN_MORTON_ORDER.iter().map(move |&i| c.brick(i as usize)))
            .collect();
        assert_eq!(all, want);
    }
}
