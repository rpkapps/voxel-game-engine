//! ADR 0021 §2: the M1 epoch record.
//!
//! Every value of type [`Epoch`] is a transition from the state at `from` (`None`: the empty
//! world, an image) to the state at `to`. Fields are private: contents are read through
//! [`crate::epoch_read::EpochRead`] (§10.4), so simulation code that holds an epoch to publish it
//! cannot read ids or generations without naming that trait.

use vx_voxel::{BrickId, BrickKey, ChunkKey, LogicalEntry, MaterialId};

/// `kept` flag: ADR 0020 §8's exposure rule fired for the brick. No content is carried.
pub const EXPOSURE: u8 = 1;
/// `kept` flag: the brick's chunk went from Uniform to Node; the record carries the material.
pub const REPRESENTATION: u8 = 2;

/// The content of a `changed` record at `to`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BrickContent {
    /// A full single-material brick, material ≠ 0.
    Uniform(MaterialId),
    /// The canonical B8P payload (ADR 0020 §3, no granule padding) at
    /// `payloads[offset..offset + len]` of the epoch's voxel part.
    Payload {
        /// Byte offset into the payload arena.
        offset: u32,
        /// Payload length in bytes.
        len: u32,
    },
}

/// A `changed` record: the brick is non-empty at `to` and its content changed or its lifetime
/// began in the transition (`born`).
///
/// ADR 0021 §2 names the generation field `gen`, a reserved keyword in Rust 2024; it is
/// `generation` here, as in `vx_voxel::DeltaChangedBrick`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Changed {
    pub(crate) key: BrickKey,
    pub(crate) id: BrickId,
    pub(crate) generation: u16,
    pub(crate) mask: u8,
    pub(crate) born: bool,
    pub(crate) content: BrickContent,
}

impl Changed {
    /// The brick key.
    #[inline]
    pub fn key(&self) -> BrickKey {
        self.key
    }
    /// The id at `to`.
    #[inline]
    pub fn id(&self) -> BrickId {
        self.id
    }
    /// The generation at `to`.
    #[inline]
    pub fn generation(&self) -> u16 {
        self.generation
    }
    /// Bit i set iff N2 block i changed during the brick's current lifetime inside the
    /// transition (an OR over applies); 0xFF if `born`.
    #[inline]
    pub fn mask(&self) -> u8 {
        self.mask
    }
    /// The brick's lifetime began inside the transition.
    #[inline]
    pub fn born(&self) -> bool {
        self.born
    }
    /// The content at `to`.
    #[inline]
    pub fn content(&self) -> BrickContent {
        self.content
    }
}

/// A `kept` record: the brick is non-empty at `to`, kept its content, and needs attention anyway
/// ([`EXPOSURE`], [`REPRESENTATION`] or both). Carries the unchanged id and generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Kept {
    pub(crate) key: BrickKey,
    pub(crate) id: BrickId,
    pub(crate) generation: u16,
    pub(crate) flags: u8,
    pub(crate) uniform: Option<MaterialId>,
}

impl Kept {
    /// The brick key.
    #[inline]
    pub fn key(&self) -> BrickKey {
        self.key
    }
    /// The (unchanged) id.
    #[inline]
    pub fn id(&self) -> BrickId {
        self.id
    }
    /// The (unchanged) generation.
    #[inline]
    pub fn generation(&self) -> u16 {
        self.generation
    }
    /// [`EXPOSURE`] | [`REPRESENTATION`]: 1, 2 or 3.
    #[inline]
    pub fn flags(&self) -> u8 {
        self.flags
    }
    /// The brick's material, `Some` iff `flags` has [`REPRESENTATION`].
    #[inline]
    pub fn uniform(&self) -> Option<MaterialId> {
        self.uniform
    }
}

/// The voxel part of an epoch (the only part in M1). Each list is strictly increasing by key in
/// ADR 0020 §1's Morton order.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct VoxelPart {
    pub(crate) retired: Vec<(BrickKey, BrickId)>,
    pub(crate) changed: Vec<Changed>,
    pub(crate) kept: Vec<Kept>,
    pub(crate) entries: Vec<(ChunkKey, LogicalEntry)>,
    pub(crate) payloads: Vec<u8>,
}

impl core::fmt::Debug for VoxelPart {
    /// List lengths only.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("VoxelPart")
            .field("retired", &self.retired.len())
            .field("changed", &self.changed.len())
            .field("kept", &self.kept.len())
            .field("entries", &self.entries.len())
            .field("payload_bytes", &self.payloads.len())
            .finish()
    }
}

impl VoxelPart {
    /// (key, id) of every brick whose lifetime at `from` ended in the transition.
    #[inline]
    pub fn retired(&self) -> &[(BrickKey, BrickId)] {
        &self.retired
    }
    /// The `changed` records.
    #[inline]
    pub fn changed(&self) -> &[Changed] {
        &self.changed
    }
    /// The `kept` records.
    #[inline]
    pub fn kept(&self) -> &[Kept] {
        &self.kept
    }
    /// Every chunk whose logical entry was written in the transition, with its entry at `to`
    /// (for an image: every chunk of the extent).
    #[inline]
    pub fn entries(&self) -> &[(ChunkKey, LogicalEntry)] {
        &self.entries
    }
    /// The payload arena: the canonical payloads of `changed`, in record order.
    #[inline]
    pub fn payloads(&self) -> &[u8] {
        &self.payloads
    }
    /// The payload bytes of a `changed` record of this part, `None` for `Uniform` content.
    ///
    /// Panics if the range lies outside the arena (a record of another epoch).
    #[inline]
    pub fn payload(&self, c: &Changed) -> Option<&[u8]> {
        match c.content {
            BrickContent::Uniform(_) => None,
            BrickContent::Payload { offset, len } => {
                Some(&self.payloads[offset as usize..offset as usize + len as usize])
            }
        }
    }
}

/// A transition (ADR 0021 §1, §2): a tick epoch E(N) (from N − 1 to N), an image I(N) (from the
/// empty world to N) or a fold. Immutable once built; shared as `Arc<Epoch>`; owns its bytes
/// (§4: at most six heap blocks with its `Arc`: five lists).
///
/// Constructors: the producer ([`crate::EpochProducer`]), [`crate::merge`], [`crate::fold`] and
/// [`Epoch::from_canonical_bytes`]. Contents are read through
/// [`crate::epoch_read::EpochRead`].
#[derive(Clone, PartialEq, Eq)]
pub struct Epoch {
    pub(crate) from: Option<u64>,
    pub(crate) to: u64,
    pub(crate) voxel: VoxelPart,
}

impl core::fmt::Debug for Epoch {
    /// Ticks and list lengths only (no keys, ids or generations).
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Epoch")
            .field("from", &self.from)
            .field("to", &self.to)
            .field("voxel", &self.voxel)
            .finish()
    }
}
