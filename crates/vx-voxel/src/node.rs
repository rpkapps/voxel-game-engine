//! ADR 0020 §4: the chunk node and its serialised blob (the GPU and disk form).
//!
//! Little-endian, 16-byte granules:
//!
//! 1. Header, 16 bytes: u32 `word0` (bits 0–3 `lod`, bits 4–31 reserved 0), u32 `brick_ref_base`
//!    (0 in a serialised blob), u32 `edit_version`, u32 reserved 0.
//! 2. `nonempty_brick_mask: [u64; 8]`, then `full_brick_mask: [u64; 8]` (N2 order; a full bit
//!    means all 512 voxels of the brick are non-empty, whatever their materials).
//! 3. `brick_ref: [u32; P]`, P = popcount(nonempty), N2 rank order. Uniform brick:
//!    `0x8000_0000 | material`; otherwise the payload's granule offset from the blob start plus
//!    `brick_ref_base`.
//! 4. `brick_id: [u32; P]`, the side array (ADR 0019 L14), same order.
//! 5. Zero padding to 16 bytes, then the payloads in N2 rank order, each zero-padded to 16 bytes.
//!
//! The M1 CPU store keeps every Node as exactly this serialised form (`brick_ref_base = 0`), so
//! readers resolve payloads through `brick_ref` against the node's own blob.

use crate::brick::{BrickDecodeError, BrickPayload, HEADER_FULL};
use crate::id::BrickId;
use crate::key::MaterialId;

/// Bytes per granule.
pub const GRANULE: usize = 16;
/// Bytes of the blob header.
pub const BLOB_HEADER_BYTES: usize = 16;
/// Bytes of the header plus both masks.
pub const BLOB_FIXED_BYTES: usize = BLOB_HEADER_BYTES + 128;
/// The `brick_ref` bit that marks an inline uniform brick.
pub const BRICK_REF_UNIFORM: u32 = 0x8000_0000;

#[inline]
const fn round16(n: usize) -> usize {
    (n + 15) & !15
}

/// The two brick masks of a node, N2 order (word w = bricks 64w..64w+63).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct NodeMasks {
    /// Bit i set iff brick i has a non-empty voxel.
    pub nonempty: [u64; 8],
    /// Bit i set iff all 512 voxels of brick i are non-empty.
    pub full: [u64; 8],
}

impl NodeMasks {
    /// Whether brick `i` (N2 index) is non-empty.
    #[inline]
    pub fn is_nonempty(&self, i: usize) -> bool {
        (self.nonempty[i >> 6] >> (i & 63)) & 1 == 1
    }

    /// Whether brick `i` (N2 index) is full.
    #[inline]
    pub fn is_full(&self, i: usize) -> bool {
        (self.full[i >> 6] >> (i & 63)) & 1 == 1
    }

    /// The rank of brick `i` among the non-empty bricks (its position in `brick_ref`).
    #[inline]
    pub fn rank(&self, i: usize) -> usize {
        let w = i >> 6;
        let below = (1u64 << (i & 63)) - 1;
        self.nonempty[..w].iter().map(|v| v.count_ones() as usize).sum::<usize>()
            + (self.nonempty[w] & below).count_ones() as usize
    }

    /// The number of non-empty bricks (P).
    #[inline]
    pub fn count(&self) -> usize {
        self.nonempty.iter().map(|v| v.count_ones() as usize).sum()
    }
}

/// One stored brick of a node.
#[derive(Clone, Copy, Debug)]
pub enum NodeBrick<'a> {
    /// Inline uniform brick (`brick_ref = 0x8000_0000 | material`).
    Uniform(MaterialId),
    /// A payload brick.
    Payload(BrickPayload<'a>),
}

/// Input brick for building a node: N2 index, id and data.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BrickIn<'a> {
    pub index: usize,
    pub id: BrickId,
    pub data: BrickData<'a>,
}

/// Stored data of a brick being written into a node.
#[derive(Clone, Copy, Debug)]
pub(crate) enum BrickData<'a> {
    Uniform(MaterialId),
    Payload(&'a [u8]),
}

/// Why [`ChunkNode::decode`] rejected a serialised blob. One variant per blob-level rule of §4,
/// plus truncation and the payload's own §3 errors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BlobError {
    /// The blob ends before a structure it must contain.
    Truncated,
    /// Non-zero header reserved bits (`word0` bits 4–31 or the fourth header word).
    ReservedHeaderBits,
    /// A serialised blob with a non-zero `brick_ref_base`.
    NonZeroBrickRefBase,
    /// `nonempty_brick_mask` is all zero (such a chunk is Empty).
    EmptyNode,
    /// A `full_brick_mask` bit outside `nonempty_brick_mask`.
    FullOutsideNonempty,
    /// A payload brick whose `full_brick_mask` bit differs from "all 512 voxels non-empty".
    FullMaskMismatch {
        /// Rank of the brick.
        rank: u16,
    },
    /// An inline `brick_ref` with material 0.
    InlineZeroMaterial {
        /// Rank of the brick.
        rank: u16,
    },
    /// An inline `brick_ref` with bits 16–30 set.
    InlineReservedBits {
        /// Rank of the brick.
        rank: u16,
    },
    /// An inline `brick_ref` for a brick that is not full single-material (its full bit is 0).
    InlineNotFull {
        /// Rank of the brick.
        rank: u16,
    },
    /// A payload `brick_ref` for a full single-material brick.
    PayloadForUniformBrick {
        /// Rank of the brick.
        rank: u16,
    },
    /// Payload offsets that are not the contiguous, N2-ordered, 16-byte-aligned sequence.
    NonContiguousPayload {
        /// Rank of the brick.
        rank: u16,
    },
    /// Non-zero padding bytes.
    NonZeroPadding,
    /// A `brick_id` equal to `u32::MAX`.
    InvalidBrickId {
        /// Rank of the brick.
        rank: u16,
    },
    /// A repeated `brick_id`.
    DuplicateBrickId,
    /// Bytes after the last payload's granule (or after the `brick_id` padding).
    TrailingBytes,
    /// A payload that fails the §3 decoder.
    Brick {
        /// Rank of the brick.
        rank: u16,
        /// The payload error.
        error: BrickDecodeError,
    },
}

impl core::fmt::Display for BlobError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "invalid chunk blob: {self:?}")
    }
}

impl std::error::Error for BlobError {}

#[inline]
fn rd32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
fn rd64(b: &[u8], off: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[off..off + 8]);
    u64::from_le_bytes(a)
}

/// A chunk node, held as its serialised blob (`brick_ref_base = 0`) plus parsed copies of the
/// masks and arrays.
#[derive(Clone, PartialEq, Eq)]
pub struct ChunkNode {
    blob: Box<[u8]>,
    masks: NodeMasks,
    brick_ref: Box<[u32]>,
    brick_id: Box<[BrickId]>,
    lod: u8,
    edit_version: u32,
}

impl core::fmt::Debug for ChunkNode {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("ChunkNode")
            .field("lod", &self.lod)
            .field("edit_version", &self.edit_version)
            .field("bricks", &self.brick_ref.len())
            .field("blob_bytes", &self.blob.len())
            .finish()
    }
}

impl ChunkNode {
    /// Builds a node from bricks sorted by N2 index (unique, at least one).
    pub(crate) fn build(lod: u8, edit_version: u32, bricks: &[BrickIn<'_>]) -> ChunkNode {
        assert!(!bricks.is_empty(), "a node needs a non-empty brick");
        assert!(lod <= 15);
        let p = bricks.len();
        let mut masks = NodeMasks::default();
        let mut prev: Option<usize> = None;
        for b in bricks {
            assert!(prev.is_none_or(|q| q < b.index) && b.index < 512, "bricks must be sorted and unique");
            prev = Some(b.index);
            masks.nonempty[b.index >> 6] |= 1u64 << (b.index & 63);
            let full = match b.data {
                BrickData::Uniform(m) => {
                    assert!(m != 0);
                    true
                }
                BrickData::Payload(bytes) => rd32(bytes, 0) & HEADER_FULL != 0,
            };
            if full {
                masks.full[b.index >> 6] |= 1u64 << (b.index & 63);
            }
        }
        let arrays_end = BLOB_FIXED_BYTES + 8 * p;
        let payload_start = round16(arrays_end);
        let total = payload_start
            + bricks
                .iter()
                .map(|b| match b.data {
                    BrickData::Uniform(_) => 0,
                    BrickData::Payload(bytes) => round16(bytes.len()),
                })
                .sum::<usize>();
        let mut blob = vec![0u8; total];
        blob[0..4].copy_from_slice(&(lod as u32).to_le_bytes());
        // brick_ref_base (4..8) and the reserved word (12..16) stay 0.
        blob[8..12].copy_from_slice(&edit_version.to_le_bytes());
        for w in 0..8 {
            blob[16 + 8 * w..24 + 8 * w].copy_from_slice(&masks.nonempty[w].to_le_bytes());
            blob[80 + 8 * w..88 + 8 * w].copy_from_slice(&masks.full[w].to_le_bytes());
        }
        let mut brick_ref = Vec::with_capacity(p);
        let mut brick_id = Vec::with_capacity(p);
        let mut off = payload_start;
        for (k, b) in bricks.iter().enumerate() {
            assert!(b.id.is_valid());
            let r = match b.data {
                BrickData::Uniform(m) => BRICK_REF_UNIFORM | m as u32,
                BrickData::Payload(bytes) => {
                    let r = (off / GRANULE) as u32;
                    blob[off..off + bytes.len()].copy_from_slice(bytes);
                    off += round16(bytes.len());
                    r
                }
            };
            blob[BLOB_FIXED_BYTES + 4 * k..BLOB_FIXED_BYTES + 4 * k + 4].copy_from_slice(&r.to_le_bytes());
            blob[BLOB_FIXED_BYTES + 4 * p + 4 * k..BLOB_FIXED_BYTES + 4 * p + 4 * k + 4]
                .copy_from_slice(&b.id.0.to_le_bytes());
            brick_ref.push(r);
            brick_id.push(b.id);
        }
        debug_assert_eq!(off, total);
        ChunkNode {
            blob: blob.into_boxed_slice(),
            masks,
            brick_ref: brick_ref.into_boxed_slice(),
            brick_id: brick_id.into_boxed_slice(),
            lod,
            edit_version,
        }
    }

    /// Strict decoder for a **serialised** blob (standalone or on disk): accepts it iff it has
    /// exactly the §4 layout with `brick_ref_base = 0`, no trailing bytes, and canonical §3
    /// payloads.
    pub fn decode(bytes: &[u8]) -> Result<ChunkNode, BlobError> {
        let len = bytes.len();
        if len < BLOB_FIXED_BYTES {
            return Err(BlobError::Truncated);
        }
        let word0 = rd32(bytes, 0);
        if word0 >> 4 != 0 || rd32(bytes, 12) != 0 {
            return Err(BlobError::ReservedHeaderBits);
        }
        if rd32(bytes, 4) != 0 {
            return Err(BlobError::NonZeroBrickRefBase);
        }
        let lod = (word0 & 0xF) as u8;
        let edit_version = rd32(bytes, 8);
        let masks = NodeMasks {
            nonempty: core::array::from_fn(|w| rd64(bytes, 16 + 8 * w)),
            full: core::array::from_fn(|w| rd64(bytes, 80 + 8 * w)),
        };
        if masks.nonempty.iter().all(|&w| w == 0) {
            return Err(BlobError::EmptyNode);
        }
        if (0..8).any(|w| masks.full[w] & !masks.nonempty[w] != 0) {
            return Err(BlobError::FullOutsideNonempty);
        }
        let p = masks.count();
        let arrays_end = BLOB_FIXED_BYTES + 8 * p;
        if len < arrays_end {
            return Err(BlobError::Truncated);
        }
        let brick_ref: Vec<u32> = (0..p).map(|k| rd32(bytes, BLOB_FIXED_BYTES + 4 * k)).collect();
        let brick_id: Vec<BrickId> =
            (0..p).map(|k| BrickId(rd32(bytes, BLOB_FIXED_BYTES + 4 * p + 4 * k))).collect();
        if let Some(k) = brick_id.iter().position(|id| !id.is_valid()) {
            return Err(BlobError::InvalidBrickId { rank: k as u16 });
        }
        let mut sorted: Vec<u32> = brick_id.iter().map(|id| id.0).collect();
        sorted.sort_unstable();
        if sorted.windows(2).any(|w| w[0] == w[1]) {
            return Err(BlobError::DuplicateBrickId);
        }
        let pad_end = round16(arrays_end);
        if len < pad_end {
            return Err(BlobError::Truncated);
        }
        if bytes[arrays_end..pad_end].iter().any(|&b| b != 0) {
            return Err(BlobError::NonZeroPadding);
        }
        let mut next_off = pad_end;
        let mut k = 0usize;
        for w in 0..8 {
            let mut bits = masks.nonempty[w];
            while bits != 0 {
                let i = w * 64 + bits.trailing_zeros() as usize;
                bits &= bits - 1;
                let rank = k as u16;
                let r = brick_ref[k];
                let full_bit = masks.is_full(i);
                if r & BRICK_REF_UNIFORM != 0 {
                    if r & 0xFFFF == 0 {
                        return Err(BlobError::InlineZeroMaterial { rank });
                    }
                    if r & 0x7FFF_0000 != 0 {
                        return Err(BlobError::InlineReservedBits { rank });
                    }
                    if !full_bit {
                        return Err(BlobError::InlineNotFull { rank });
                    }
                } else {
                    if r as usize != next_off / GRANULE {
                        return Err(BlobError::NonContiguousPayload { rank });
                    }
                    let off = next_off;
                    if len < off + 4 {
                        return Err(BlobError::Truncated);
                    }
                    let plen = BrickPayload::len_from_prefix(&bytes[off..]).map_err(|error| match error {
                        // The blob ends inside the payload's header or occupancy.
                        BrickDecodeError::Length { .. } => BlobError::Truncated,
                        error => BlobError::Brick { rank, error },
                    })?;
                    if len < round16(off + plen) {
                        return Err(BlobError::Truncated);
                    }
                    // A payload whose content is full single-material (in any encoding) must have
                    // been an inline uniform brick_ref.
                    let view = BrickPayload::parse_trusted(&bytes[off..off + plen])
                        .map_err(|error| BlobError::Brick { rank, error })?;
                    if view.is_full() {
                        let m = view.to_materials();
                        if m.iter().all(|&v| v == m[0]) {
                            return Err(BlobError::PayloadForUniformBrick { rank });
                        }
                    }
                    let payload = BrickPayload::decode(&bytes[off..off + plen])
                        .map_err(|error| BlobError::Brick { rank, error })?;
                    if payload.is_full() != full_bit {
                        return Err(BlobError::FullMaskMismatch { rank });
                    }
                    if bytes[off + plen..round16(off + plen)].iter().any(|&b| b != 0) {
                        return Err(BlobError::NonZeroPadding);
                    }
                    next_off = round16(off + plen);
                }
                k += 1;
            }
        }
        if len != next_off {
            return Err(BlobError::TrailingBytes);
        }
        Ok(ChunkNode {
            blob: bytes.to_vec().into_boxed_slice(),
            masks,
            brick_ref: brick_ref.into_boxed_slice(),
            brick_id: brick_id.into_boxed_slice(),
            lod,
            edit_version,
        })
    }

    /// The serialised blob (`brick_ref_base = 0`).
    #[inline]
    pub fn blob(&self) -> &[u8] {
        &self.blob
    }

    /// The node's LOD (0 in M1's store).
    #[inline]
    pub fn lod(&self) -> u8 {
        self.lod
    }

    /// The node's `edit_version` (§4).
    #[inline]
    pub fn edit_version(&self) -> u32 {
        self.edit_version
    }

    /// The brick masks.
    #[inline]
    pub fn masks(&self) -> &NodeMasks {
        &self.masks
    }

    /// The `brick_ref` array (N2 rank order).
    #[inline]
    pub fn brick_refs(&self) -> &[u32] {
        &self.brick_ref
    }

    /// The `brick_id` side array (N2 rank order).
    #[inline]
    pub fn brick_ids(&self) -> &[BrickId] {
        &self.brick_id
    }

    /// The number of non-empty bricks (P).
    #[inline]
    pub fn brick_count(&self) -> usize {
        self.brick_ref.len()
    }

    /// The payload at granule offset `brick_ref` of this blob (`brick_ref_base = 0`).
    #[inline]
    pub fn payload_at(&self, brick_ref: u32) -> BrickPayload<'_> {
        debug_assert!(brick_ref & BRICK_REF_UNIFORM == 0);
        // Payloads written by `build` or accepted by `decode` are well formed.
        BrickPayload::parse_trusted(&self.blob[brick_ref as usize * GRANULE..])
            .unwrap_or_else(|e| panic!("node payload at granule {brick_ref} is malformed: {e}"))
    }

    /// The brick at `rank`, resolved through `brick_ref`.
    #[inline]
    pub fn brick_at_rank(&self, rank: usize) -> NodeBrick<'_> {
        let r = self.brick_ref[rank];
        if r & BRICK_REF_UNIFORM != 0 {
            NodeBrick::Uniform((r & 0xFFFF) as MaterialId)
        } else {
            NodeBrick::Payload(self.payload_at(r))
        }
    }

    /// The brick at N2 index `i`, or `None` if it is empty.
    #[inline]
    pub fn brick(&self, i: usize) -> Option<NodeBrick<'_>> {
        self.masks.is_nonempty(i).then(|| self.brick_at_rank(self.masks.rank(i)))
    }

    /// The stored data of the brick at `rank` (for rebuilding a node).
    pub(crate) fn brick_data(&self, rank: usize) -> BrickData<'_> {
        match self.brick_at_rank(rank) {
            NodeBrick::Uniform(m) => BrickData::Uniform(m),
            NodeBrick::Payload(p) => BrickData::Payload(p.bytes()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::brick::{EncodedBrick, encode_brick};

    fn payload_of(m: &[u16; 512]) -> Vec<u8> {
        match encode_brick(m) {
            EncodedBrick::Payload(v) => v,
            _ => unreachable!(),
        }
    }

    #[test]
    fn build_decode_round_trip() {
        let mut a = [0u16; 512];
        a[0] = 3;
        let mut b = [6u16; 512];
        b[7] = 9;
        let pa = payload_of(&a);
        let pb = payload_of(&b);
        let bricks = [
            BrickIn { index: 2, id: BrickId(40), data: BrickData::Payload(&pa) },
            BrickIn { index: 64, id: BrickId(7), data: BrickData::Uniform(5) },
            BrickIn { index: 511, id: BrickId(8), data: BrickData::Payload(&pb) },
        ];
        let n = ChunkNode::build(0, 77, &bricks);
        let d = ChunkNode::decode(n.blob()).unwrap();
        assert_eq!(d, n);
        assert_eq!(d.edit_version(), 77);
        assert!(d.masks().is_full(64) && d.masks().is_full(511) && !d.masks().is_full(2));
        assert_eq!(d.brick_ids(), &[BrickId(40), BrickId(7), BrickId(8)]);
        match d.brick(511).unwrap() {
            NodeBrick::Payload(p) => assert_eq!(p.to_materials(), b),
            _ => panic!(),
        }
        assert!(matches!(d.brick(64), Some(NodeBrick::Uniform(5))));
        assert!(d.brick(3).is_none());
        assert_eq!(n.blob().len() % 16, 0);
    }
}
