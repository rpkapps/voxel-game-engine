//! ADR 0021 §10.2–§10.3: the canonical byte stream, its digest and the decoder.
//!
//! Stream (integers little-endian, as ADR 0020 §8):
//!
//! 1. `u16` format = 1;
//! 2. `from`: byte `0x00`, or byte `0x01` and a `u64`; then `to`: `u64`;
//! 3. part tag `0x56` (voxel), then four sections, each a `u32` count and its items in order:
//!    - `retired`: key (`lod` 1 byte, then x, y, z as `i32`: 13 B), id `u32`;
//!    - `changed`: key, id `u32`, generation `u16`, mask `u8`, born `u8` (0 or 1), content;
//!    - `kept`: key, id `u32`, generation `u16`, flags `u8`, then the material as `u16` iff
//!      `REPRESENTATION`;
//!    - `entries`: chunk key (13 B), then the logical entry as `u64`: ADR 0020 §4's bits with the
//!      Node reference zeroed;
//! 4. content: byte `0x01` and the material as `u16`; or byte `0x02`, the payload length as
//!    `u32`, and the payload bytes.
//!
//! 5. later parts (revision 7, [`crate::reserved`]): none in M1. Each would follow the voxel
//!    part, in ascending tag order, as its tag, its layout version, its body length (`u32`) and
//!    its body; the format number stays 1. The decoder rejects a reserved tag after the voxel
//!    part with [`DecodeError::ReservedPart`] and any other byte with
//!    [`DecodeError::TrailingBytes`].
//!
//! The digest is `vx_core`'s XXH64 [`StableHasher`] (seed 0) over this stream, written with
//! `StableHasher::write` only.

use std::hash::Hasher;

use vx_core::StableHasher;
use vx_voxel::{BrickId, BrickKey, ChunkEntry, ChunkKey, EntryValue, Extent, LogicalEntry};

use crate::record::{BrickContent, Changed, Epoch, Kept, REPRESENTATION, VoxelPart};
use crate::reserved::RESERVED_PART_TAGS;
use crate::validate::ValidationError;

/// The stream's format number (§10.2 item 1).
pub const FORMAT: u16 = 1;
/// The voxel part's tag (§10.2 item 3).
pub const VOXEL_PART_TAG: u8 = 0x56;

const CONTENT_UNIFORM: u8 = 0x01;
const CONTENT_PAYLOAD: u8 = 0x02;

/// Why [`Epoch::from_canonical_bytes`] rejected a stream. Carries no key, id or generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum DecodeError {
    /// The stream ends inside an item.
    Truncated,
    /// Bytes follow the voxel part that do not start a reserved part.
    TrailingBytes,
    /// A later part follows the voxel part: its tag is one of [`crate::reserved`]'s, whose
    /// layout this build does not implement (ADR 0021 §3 and §10.3, revision 7). The stream is
    /// rejected, never skipped.
    ReservedPart {
        /// The part's tag.
        tag: u8,
    },
    /// The format number is not 1.
    UnknownFormat(u16),
    /// An unknown tag byte: the `from` flag (not 0 or 1), the part tag (not 0x56) or a content
    /// tag (not 1 or 2).
    UnknownTag {
        /// Which tag.
        what: &'static str,
        /// Its value.
        value: u8,
    },
    /// A `born` byte other than 0 or 1.
    BadBool,
    /// An entry `u64` that is not a valid ADR 0020 §4 entry, is "not resident", or is a Node
    /// with a non-zero reference.
    InvalidEntry,
    /// The decoded epoch fails VR1–VR10 against the extent.
    Invalid(ValidationError),
}

impl core::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "epoch stream rejected: {self:?}")
    }
}

impl std::error::Error for DecodeError {}

/// The `u64` of a logical entry: ADR 0020 §4's bits with the Node reference zeroed. Uses
/// `vx_voxel`'s entry encoding (panics on values no valid epoch holds: an AADF value above 15, a
/// Uniform material 0 or an id block containing `u32::MAX`).
pub(crate) fn entry_bits(e: LogicalEntry) -> u64 {
    match e {
        LogicalEntry::Empty { aadf } => ChunkEntry::empty(aadf).to_bits(),
        LogicalEntry::Uniform { material, base } => ChunkEntry::uniform(material, base).to_bits(),
        LogicalEntry::Node => ChunkEntry::node(0).to_bits(),
    }
}

#[inline]
fn put_key(buf: &mut [u8], at: &mut usize, lod: u8, x: i32, y: i32, z: i32) {
    buf[*at] = lod;
    buf[*at + 1..*at + 5].copy_from_slice(&x.to_le_bytes());
    buf[*at + 5..*at + 9].copy_from_slice(&y.to_le_bytes());
    buf[*at + 9..*at + 13].copy_from_slice(&z.to_le_bytes());
    *at += 13;
}

#[inline]
fn put(buf: &mut [u8], at: &mut usize, bytes: &[u8]) {
    buf[*at..*at + bytes.len()].copy_from_slice(bytes);
    *at += bytes.len();
}

/// Writes the canonical stream of `e` to `out`, one record (or payload) per call.
pub(crate) fn write_canonical(e: &Epoch, out: &mut dyn FnMut(&[u8])) {
    let mut b = [0u8; 32];
    let mut n = 0usize;
    put(&mut b, &mut n, &FORMAT.to_le_bytes());
    match e.from {
        None => put(&mut b, &mut n, &[0x00]),
        Some(f) => {
            put(&mut b, &mut n, &[0x01]);
            put(&mut b, &mut n, &f.to_le_bytes());
        }
    }
    put(&mut b, &mut n, &e.to.to_le_bytes());
    put(&mut b, &mut n, &[VOXEL_PART_TAG]);
    out(&b[..n]);
    let v = &e.voxel;
    out(&(v.retired.len() as u32).to_le_bytes());
    for &(k, id) in &v.retired {
        let mut n = 0;
        put_key(&mut b, &mut n, k.lod, k.x, k.y, k.z);
        put(&mut b, &mut n, &id.0.to_le_bytes());
        out(&b[..n]);
    }
    out(&(v.changed.len() as u32).to_le_bytes());
    for c in &v.changed {
        let mut n = 0;
        put_key(&mut b, &mut n, c.key.lod, c.key.x, c.key.y, c.key.z);
        put(&mut b, &mut n, &c.id.0.to_le_bytes());
        put(&mut b, &mut n, &c.generation.to_le_bytes());
        put(&mut b, &mut n, &[c.mask, c.born as u8]);
        match c.content {
            BrickContent::Uniform(m) => {
                put(&mut b, &mut n, &[CONTENT_UNIFORM]);
                put(&mut b, &mut n, &m.to_le_bytes());
                out(&b[..n]);
            }
            BrickContent::Payload { offset, len } => {
                put(&mut b, &mut n, &[CONTENT_PAYLOAD]);
                put(&mut b, &mut n, &len.to_le_bytes());
                out(&b[..n]);
                out(&v.payloads[offset as usize..offset as usize + len as usize]);
            }
        }
    }
    out(&(v.kept.len() as u32).to_le_bytes());
    for k in &v.kept {
        let mut n = 0;
        put_key(&mut b, &mut n, k.key.lod, k.key.x, k.key.y, k.key.z);
        put(&mut b, &mut n, &k.id.0.to_le_bytes());
        put(&mut b, &mut n, &k.generation.to_le_bytes());
        put(&mut b, &mut n, &[k.flags]);
        if k.flags & REPRESENTATION != 0 {
            let m = k.uniform.expect("a REPRESENTATION record carries its material (VR5)");
            put(&mut b, &mut n, &m.to_le_bytes());
        }
        out(&b[..n]);
    }
    out(&(v.entries.len() as u32).to_le_bytes());
    for &(c, e) in &v.entries {
        let mut n = 0;
        put_key(&mut b, &mut n, c.lod, c.x, c.y, c.z);
        put(&mut b, &mut n, &entry_bits(e).to_le_bytes());
        out(&b[..n]);
    }
}

/// The stream's length in bytes.
pub(crate) fn canonical_len(e: &Epoch) -> usize {
    let v = &e.voxel;
    let head = 2 + if e.from.is_some() { 9 } else { 1 } + 8 + 1 + 4 * 4;
    let changed: usize = v
        .changed
        .iter()
        .map(|c| {
            13 + 4
                + 2
                + 2
                + match c.content {
                    BrickContent::Uniform(_) => 3,
                    BrickContent::Payload { len, .. } => 5 + len as usize,
                }
        })
        .sum();
    let kept: usize =
        v.kept.iter().map(|k| 13 + 4 + 2 + 1 + if k.flags & REPRESENTATION != 0 { 2 } else { 0 }).sum();
    head + v.retired.len() * 17 + changed + kept + v.entries.len() * 21
}

/// The canonical stream as bytes (exact capacity).
pub(crate) fn canonical_bytes(e: &Epoch) -> Vec<u8> {
    let mut v = Vec::with_capacity(canonical_len(e));
    write_canonical(e, &mut |b: &[u8]| v.extend_from_slice(b));
    debug_assert_eq!(v.len(), v.capacity());
    v
}

/// XXH64 (seed 0, `StableHasher::write` only) of the canonical stream.
pub(crate) fn digest(e: &Epoch) -> u64 {
    let mut h = StableHasher::new();
    write_canonical(e, &mut |b: &[u8]| h.write(b));
    h.finish()
}

/// A bounds-checked reader.
struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], DecodeError> {
        if self.b.len() - self.at < n {
            return Err(DecodeError::Truncated);
        }
        let s = &self.b[self.at..self.at + n];
        self.at += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, DecodeError> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, DecodeError> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().expect("2 bytes")))
    }
    fn u32(&mut self) -> Result<u32, DecodeError> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().expect("4 bytes")))
    }
    fn i32(&mut self) -> Result<i32, DecodeError> {
        Ok(i32::from_le_bytes(self.take(4)?.try_into().expect("4 bytes")))
    }
    fn u64(&mut self) -> Result<u64, DecodeError> {
        Ok(u64::from_le_bytes(self.take(8)?.try_into().expect("8 bytes")))
    }
    fn key(&mut self) -> Result<(u8, i32, i32, i32), DecodeError> {
        Ok((self.u8()?, self.i32()?, self.i32()?, self.i32()?))
    }
    /// A section count, with the list capacity capped by the bytes left (no allocation beyond
    /// what the stream can fill).
    fn count(&mut self, min_item: usize) -> Result<(usize, usize), DecodeError> {
        let n = self.u32()? as usize;
        let cap = n.min((self.b.len() - self.at) / min_item);
        Ok((n, cap))
    }
}

impl Epoch {
    /// Parses §10.2's stream and runs [`Epoch::validate`] (in every build). Rejects a truncated
    /// stream, trailing bytes, a reserved later part (revision 7), an unknown format or tag, and
    /// any stream whose epoch fails VR1–VR10. A changed byte that yields another valid epoch
    /// decodes to that epoch: the digest, not the decoder, detects such changes.
    pub fn from_canonical_bytes(bytes: &[u8], extent: &Extent) -> Result<Epoch, DecodeError> {
        let mut r = Reader { b: bytes, at: 0 };
        let format = r.u16()?;
        if format != FORMAT {
            return Err(DecodeError::UnknownFormat(format));
        }
        let from = match r.u8()? {
            0x00 => None,
            0x01 => Some(r.u64()?),
            value => return Err(DecodeError::UnknownTag { what: "from", value }),
        };
        let to = r.u64()?;
        let tag = r.u8()?;
        if tag != VOXEL_PART_TAG {
            return Err(DecodeError::UnknownTag { what: "part", value: tag });
        }
        let (n, cap) = r.count(17)?;
        let mut retired = Vec::with_capacity(cap);
        for _ in 0..n {
            let (lod, x, y, z) = r.key()?;
            retired.push((BrickKey::new(lod, x, y, z), BrickId(r.u32()?)));
        }
        let (n, cap) = r.count(24)?;
        let mut changed = Vec::with_capacity(cap);
        let mut payload_spans: Vec<(usize, usize)> = Vec::with_capacity(cap);
        let mut payload_total = 0usize;
        for _ in 0..n {
            let (lod, x, y, z) = r.key()?;
            let id = BrickId(r.u32()?);
            let generation = r.u16()?;
            let mask = r.u8()?;
            let born = match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err(DecodeError::BadBool),
            };
            let content = match r.u8()? {
                CONTENT_UNIFORM => BrickContent::Uniform(r.u16()?),
                CONTENT_PAYLOAD => {
                    let len = r.u32()?;
                    let start = r.at;
                    r.take(len as usize)?;
                    payload_spans.push((start, len as usize));
                    let c = BrickContent::Payload { offset: payload_total as u32, len };
                    payload_total += len as usize;
                    c
                }
                value => return Err(DecodeError::UnknownTag { what: "content", value }),
            };
            changed.push(Changed { key: BrickKey::new(lod, x, y, z), id, generation, mask, born, content });
        }
        let (n, cap) = r.count(20)?;
        let mut kept = Vec::with_capacity(cap);
        for _ in 0..n {
            let (lod, x, y, z) = r.key()?;
            let id = BrickId(r.u32()?);
            let generation = r.u16()?;
            let flags = r.u8()?;
            let uniform = if flags & REPRESENTATION != 0 { Some(r.u16()?) } else { None };
            kept.push(Kept { key: BrickKey::new(lod, x, y, z), id, generation, flags, uniform });
        }
        let (n, cap) = r.count(21)?;
        let mut entries = Vec::with_capacity(cap);
        for _ in 0..n {
            let (lod, x, y, z) = r.key()?;
            let bits = r.u64()?;
            let entry = ChunkEntry::from_bits(bits).map_err(|_| DecodeError::InvalidEntry)?;
            let logical = match entry.value() {
                EntryValue::Node { node_ref } if node_ref != 0 => return Err(DecodeError::InvalidEntry),
                v => LogicalEntry::from_value(v).ok_or(DecodeError::InvalidEntry)?,
            };
            entries.push((ChunkKey::new(lod, x, y, z), logical));
        }
        if r.at != bytes.len() {
            let tag = bytes[r.at];
            return Err(if RESERVED_PART_TAGS.contains(&tag) {
                DecodeError::ReservedPart { tag }
            } else {
                DecodeError::TrailingBytes
            });
        }
        let mut payloads = Vec::with_capacity(payload_total);
        for (s, l) in payload_spans {
            payloads.extend_from_slice(&bytes[s..s + l]);
        }
        let e = Epoch { from, to, voxel: VoxelPart { retired, changed, kept, entries, payloads } };
        e.validate(extent).map_err(DecodeError::Invalid)?;
        Ok(e)
    }
}
