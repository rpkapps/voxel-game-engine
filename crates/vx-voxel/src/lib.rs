//! # vx-voxel — the M1 voxel contract (ADR 0020)
//!
//! Class I (integer-exact) data and edit layer of the engine. Every section of ADR 0020 §1–§10
//! maps to a module:
//!
//! | ADR 0020 | module | main items |
//! |---|---|---|
//! | §1 keys and Morton order | [`key`] | [`BrickKey`], [`ChunkKey`], [`RegionKey`], [`MaterialId`] |
//! | §2 N2 order | [`n2`] | [`n2::n2`], [`n2::n2_inv`] |
//! | §3 brick payload | [`brick`] | [`encode_brick`], [`BrickPayload`], [`BrickDecodeError`] |
//! | §4 chunk entry | [`entry`] | [`ChunkEntry`], [`EntryValue`], [`LogicalEntry`] (ADR 0021 §5) |
//! | §4 chunk blob | [`node`] | [`ChunkNode`], [`BlobError`] |
//! | §4 world extent, store | [`extent`], [`world`] | [`Extent`], [`VoxelWorld`] |
//! | §5 chunk AADF | [`aadf`] | [`aadf::grow`], [`aadf::Sat`] |
//! | §6 ids, generations | [`id`] | [`BrickId`] (allocator internal) |
//! | §7 edits | [`edit`], [`scratch`] | [`Shape`], [`EditOp`], [`MatFilter`], [`apply_op_to_chunk`] |
//! | §8 reports, hash | [`report`], [`world`] | [`EditReport`], [`PresentationDelta`], [`VoxelWorld::content_hash`] |
//! | §9 LOD rule | [`lod`] | [`lod_parent`] |
//! | §10 queries | [`query`] | [`VoxelQuery`], [`BrickView`], [`IAabb`], [`VoxelStats`] |
//! | traversal view (§4, §11) | [`view`] | [`VoxelGridView`] |
//! | ADR 0021 §5 epoch view | [`epoch_view`] | `epoch_view::PresentationView` (for `vx-epoch` only; not re-exported) |
//!
//! No floats are used in the edit, format or query paths, iteration that influences results is
//! in Morton order or over sorted containers, and the crate contains no `unsafe` code.
//!
//! **Not implemented (M4):** `EditOp::ExtractFragment` and `EditOp::BakeFragment` (ADR 0015).
//! `EditOp` is `#[non_exhaustive]` so they can be added.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod aadf;
pub mod brick;
pub mod edit;
pub mod entry;
pub mod epoch_view;
pub mod extent;
pub mod id;
pub mod key;
pub mod lod;
pub mod n2;
pub mod node;
pub mod query;
pub mod report;
pub mod scratch;
pub mod view;
pub mod world;

pub use brick::{BrickDecodeError, BrickMaterials, BrickPayload, EncodedBrick, encode_brick};
pub use edit::{EditOp, EditOpError, MatFilter, MatSet, Shape, ShapeError, ceil_div, floor_div};
pub use entry::{ChunkEntry, EntryError, EntryKind, EntryValue, LogicalEntry};
pub use extent::{Extent, ExtentError, MAX_EXTENT_CHUNKS, MAX_EXTENT_VOXELS, VoxelBox};
pub use id::BrickId;
pub use key::{BrickKey, ChunkKey, EMPTY, MaterialId, RegionKey};
pub use lod::lod_parent;
pub use node::{BlobError, ChunkNode, NodeBrick, NodeMasks};
pub use query::{BrickView, IAabb, MixedBrick, OverlapSummary, VoxelQuery, VoxelStats};
pub use report::{
    ApplyResult, ChangedBrick, DeltaChangedBrick, EditReport, PresentationDelta, PresentationDeltaParts,
    WorkMeter,
};
pub use scratch::{ChunkScratch, apply_op_to_chunk};
pub use view::{NodeView, VoxelGridView, material_via_view};
pub use world::{ApplyOptions, BuildError, ChunkOrder, VoxelWorld, WorldSource};
