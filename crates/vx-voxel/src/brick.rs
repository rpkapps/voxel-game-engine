//! ADR 0020 §3: the B8P brick payload codec.
//!
//! Layout (little-endian):
//!
//! ```text
//! u32 header   bits 0-7 palette_len | bits 8-10 width code (0..5 = 0,1,2,4,8,16 bits) |
//!              bit 11 full | bit 12 has_sdf (reserved, 0) | bits 13-31 reserved (0)
//! [u64; 8] occ     omitted if full; N2 order, word w = 4³ block w
//! [u16; palette_len] palette, sorted ascending, padded with zero to a 4-byte boundary
//! [u32; ..] index words: index j at word j*w/32, bit (j*w)%32; one index per occupied voxel in
//!           rank (N2) order; unused bits of the last word are 0
//! ```
//!
//! * The palette holds the brick's distinct non-zero materials sorted ascending; the width is the
//!   smallest of {0, 1, 2, 4, 8} bits that addresses `palette_len` entries.
//! * More than 255 distinct materials: **raw mode**, code 5, `palette_len = 0`, no palette, and the
//!   indices are the `MaterialId`s themselves.
//! * An all-empty brick has no payload ([`EncodedBrick::Empty`]); a full single-material brick is
//!   *uniform* and has no payload ([`EncodedBrick::Uniform`], stored inline in `brick_ref`); a full
//!   brick with several materials has `full = 1` and no `occ`.
//! * [`BrickPayload::decode`] accepts a payload **iff** it is the canonical encoding of the content
//!   it decodes to. Each rejection rule of §3 has its own [`BrickDecodeError`] variant; a final
//!   re-encode-and-compare check backs the explicit rules.
//!
//! Brick content is passed around as [`BrickMaterials`]: 512 `MaterialId`s **in N2 order**.

use crate::key::MaterialId;

/// The 512 materials of a brick, indexed by N2 index (ADR 0020 §2). 0 is empty.
pub type BrickMaterials = [MaterialId; 512];

/// Header bit of `full`.
pub const HEADER_FULL: u32 = 1 << 11;
/// Header bit of `has_sdf` (reserved, must be 0).
pub const HEADER_HAS_SDF: u32 = 1 << 12;
/// Header reserved bits 13–31 (must be 0).
pub const HEADER_RESERVED: u32 = !0u32 << 13;
/// Shift of the 3-bit width code in the header.
pub const HEADER_CODE_SHIFT: u32 = 8;
/// Index widths in bits for width codes 0..=5. Codes 6 and 7 are invalid.
pub const WIDTH_BITS: [u32; 6] = [0, 1, 2, 4, 8, 16];
/// The raw-mode width code (16-bit indices that are the materials themselves).
pub const RAW_CODE: u32 = 5;

/// The canonical width code for a palette of `palette_len` (1..=255) entries: the smallest of
/// {0, 1, 2, 4, 8} bits that addresses it (codes 0..=4).
///
/// Panics if `palette_len` is 0 or above 255.
#[inline]
pub const fn canonical_width_code(palette_len: usize) -> u32 {
    match palette_len {
        1 => 0,
        2 => 1,
        3..=4 => 2,
        5..=16 => 3,
        17..=255 => 4,
        _ => panic!("palette_len must be 1..=255"),
    }
}

#[inline]
const fn round4(n: usize) -> usize {
    (n + 3) & !3
}

/// The exact payload length in bytes for the given header fields and occupied-voxel count.
#[inline]
pub const fn payload_len(full: bool, palette_len: usize, code: u32, count: usize) -> usize {
    let w = WIDTH_BITS[code as usize] as usize;
    4 + if full { 0 } else { 64 } + round4(2 * palette_len) + 4 * (count * w).div_ceil(32)
}

/// A brick in its stored form (ADR 0020 §3, §4).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum EncodedBrick {
    /// All 512 voxels empty: no payload, not stored.
    Empty,
    /// All 512 voxels non-empty with one material: no payload, stored inline in `brick_ref`.
    Uniform(MaterialId),
    /// The canonical §3 payload bytes (without §4's granule padding).
    Payload(Vec<u8>),
}

impl EncodedBrick {
    /// `true` unless [`EncodedBrick::Empty`].
    #[inline]
    pub fn is_nonempty(&self) -> bool {
        !matches!(self, EncodedBrick::Empty)
    }
}

/// Encodes 512 materials (N2 order) canonically. Equal contents give identical bytes.
pub fn encode_brick(m: &BrickMaterials) -> EncodedBrick {
    let mut occ = [0u64; 8];
    let mut count = 0usize;
    let mut palette: Vec<MaterialId> = Vec::with_capacity(64);
    for (i, &v) in m.iter().enumerate() {
        if v != 0 {
            occ[i >> 6] |= 1u64 << (i & 63);
            count += 1;
            palette.push(v);
        }
    }
    if count == 0 {
        return EncodedBrick::Empty;
    }
    palette.sort_unstable();
    palette.dedup();
    let full = count == 512;
    if full && palette.len() == 1 {
        return EncodedBrick::Uniform(palette[0]);
    }
    let raw = palette.len() > 255;
    let (code, plen) = if raw { (RAW_CODE, 0) } else { (canonical_width_code(palette.len()), palette.len()) };
    let w = WIDTH_BITS[code as usize] as usize;
    let len = payload_len(full, plen, code, count);
    let mut out = Vec::with_capacity(len);
    let header = plen as u32 | (code << HEADER_CODE_SHIFT) | if full { HEADER_FULL } else { 0 };
    out.extend_from_slice(&header.to_le_bytes());
    if !full {
        for word in occ {
            out.extend_from_slice(&word.to_le_bytes());
        }
    }
    if !raw {
        for &p in &palette {
            out.extend_from_slice(&p.to_le_bytes());
        }
        if plen % 2 == 1 {
            out.extend_from_slice(&[0, 0]);
        }
    }
    let nwords = (count * w).div_ceil(32);
    let mut words = vec![0u32; nwords];
    if w > 0 {
        let mut j = 0usize;
        for &v in m.iter() {
            if v == 0 {
                continue;
            }
            let idx = if raw {
                v as u32
            } else {
                // The palette holds every non-zero material, so the search always succeeds.
                palette.binary_search(&v).unwrap_or(0) as u32
            };
            let bit = j * w;
            words[bit / 32] |= idx << (bit % 32);
            j += 1;
        }
    }
    for word in words {
        out.extend_from_slice(&word.to_le_bytes());
    }
    debug_assert_eq!(out.len(), len);
    EncodedBrick::Payload(out)
}

/// Why [`BrickPayload::decode`] rejected a payload. One variant per §3 rejection rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BrickDecodeError {
    /// The byte length differs from the one the header and `occ` imply, or is too short to hold
    /// them ("wrong lengths").
    Length {
        /// The required length (or the minimum needed to read the header and `occ`).
        expected: usize,
        /// The given length.
        actual: usize,
    },
    /// Width code 6 or 7.
    InvalidWidthCode(u8),
    /// A reserved header bit (13–31) is set.
    ReservedBits,
    /// `has_sdf = 1`.
    HasSdf,
    /// `palette_len = 0` with a code other than 5.
    EmptyPaletteNotRaw,
    /// Code 5 with a non-zero `palette_len`.
    RawWithPalette,
    /// In codes 0–4, a code other than the smallest width that addresses `palette_len` entries.
    WidthNotCanonical {
        /// The header's code.
        code: u8,
        /// The header's palette length.
        palette_len: u16,
    },
    /// `full = 0` with `occ` all zero.
    OccupancyEmpty,
    /// `full = 0` with `occ` all ones.
    OccupancyFull,
    /// Non-zero palette padding.
    PalettePadding,
    /// The palette contains material 0.
    PaletteZero,
    /// The palette is not strictly ascending.
    PaletteNotAscending,
    /// An index past the palette.
    IndexOutOfPalette {
        /// The rank of the offending voxel.
        rank: u16,
    },
    /// In code 5, index 0 for an occupied voxel.
    RawZeroMaterial {
        /// The rank of the offending voxel.
        rank: u16,
    },
    /// Non-zero bits after the last index.
    TrailingIndexBits,
    /// A palette entry no index uses.
    PaletteEntryUnused {
        /// The unused entry's position.
        entry: u16,
    },
    /// Code 5 with at most 255 distinct non-zero materials.
    RawTooFewMaterials {
        /// The number of distinct materials.
        distinct: u16,
    },
    /// `full = 1` with one distinct material (that brick is inline uniform, §4).
    FullUniform,
    /// Passed every explicit rule but does not re-encode to the same bytes. Unreachable if the
    /// explicit rules are complete; kept as the definition's backstop.
    NotCanonical,
}

impl core::fmt::Display for BrickDecodeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "invalid B8P brick payload: {self:?}")
    }
}

impl std::error::Error for BrickDecodeError {}

#[inline]
fn read_u32(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([b[off], b[off + 1], b[off + 2], b[off + 3]])
}

#[inline]
fn read_u64(b: &[u8], off: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[off..off + 8]);
    u64::from_le_bytes(a)
}

#[inline]
fn read_u16(b: &[u8], off: usize) -> u16 {
    u16::from_le_bytes([b[off], b[off + 1]])
}

/// Header checks that need only the header word.
fn check_header(h: u32) -> Result<(bool, usize, u32), BrickDecodeError> {
    let plen = (h & 0xFF) as usize;
    let code = (h >> HEADER_CODE_SHIFT) & 7;
    if code >= 6 {
        return Err(BrickDecodeError::InvalidWidthCode(code as u8));
    }
    if h & HEADER_RESERVED != 0 {
        return Err(BrickDecodeError::ReservedBits);
    }
    if h & HEADER_HAS_SDF != 0 {
        return Err(BrickDecodeError::HasSdf);
    }
    if plen == 0 && code != RAW_CODE {
        return Err(BrickDecodeError::EmptyPaletteNotRaw);
    }
    if code == RAW_CODE && plen != 0 {
        return Err(BrickDecodeError::RawWithPalette);
    }
    if code != RAW_CODE && code != canonical_width_code(plen) {
        return Err(BrickDecodeError::WidthNotCanonical { code: code as u8, palette_len: plen as u16 });
    }
    Ok((h & HEADER_FULL != 0, plen, code))
}

/// A read-only view of one B8P payload (ADR 0020 §3): occupancy and material access via rank.
#[derive(Clone, Copy, Debug)]
pub struct BrickPayload<'a> {
    bytes: &'a [u8],
    occ: [u64; 8],
    rank_base: [u16; 8],
    count: u16,
    palette_len: u16,
    code: u8,
    full: bool,
    palette_off: u16,
    index_off: u16,
}

impl<'a> BrickPayload<'a> {
    fn from_parts(bytes: &'a [u8], full: bool, plen: usize, code: u32, occ: [u64; 8]) -> Self {
        let mut rank_base = [0u16; 8];
        let mut acc = 0u16;
        for (w, rb) in occ.iter().zip(rank_base.iter_mut()) {
            *rb = acc;
            acc += w.count_ones() as u16;
        }
        let palette_off = if full { 4 } else { 68 };
        Self {
            bytes,
            occ,
            rank_base,
            count: acc,
            palette_len: plen as u16,
            code: code as u8,
            full,
            palette_off: palette_off as u16,
            index_off: (palette_off + round4(2 * plen)) as u16,
        }
    }

    /// Reads the header and `occ` at the start of `bytes` and returns the payload length they
    /// imply. Only the header rules and the minimum lengths are checked.
    pub fn len_from_prefix(bytes: &[u8]) -> Result<usize, BrickDecodeError> {
        if bytes.len() < 4 {
            return Err(BrickDecodeError::Length { expected: 4, actual: bytes.len() });
        }
        let (full, plen, code) = check_header(read_u32(bytes, 0))?;
        let count = if full {
            512
        } else {
            if bytes.len() < 68 {
                return Err(BrickDecodeError::Length { expected: 68, actual: bytes.len() });
            }
            (0..8).map(|w| read_u64(bytes, 4 + 8 * w).count_ones() as usize).sum()
        };
        Ok(payload_len(full, plen, code, count))
    }

    /// A view of the payload at the start of `bytes` (which may continue past it, e.g. granule
    /// padding), checking only the header rules and that the implied length is present.
    ///
    /// For payloads from a trusted store whose payloads are canonical by construction. It does
    /// **not** check canonicity: an index past the palette reads as material 0. Use
    /// [`BrickPayload::decode`] for untrusted bytes.
    pub fn parse_trusted(bytes: &'a [u8]) -> Result<Self, BrickDecodeError> {
        let len = Self::len_from_prefix(bytes)?;
        if bytes.len() < len {
            return Err(BrickDecodeError::Length { expected: len, actual: bytes.len() });
        }
        let (full, plen, code) = check_header(read_u32(bytes, 0))?;
        let occ = if full { [!0u64; 8] } else { core::array::from_fn(|w| read_u64(bytes, 4 + 8 * w)) };
        Ok(Self::from_parts(&bytes[..len], full, plen, code, occ))
    }

    /// Strict decoder: accepts `bytes` iff they are exactly the canonical §3 encoding of the
    /// content they decode to.
    pub fn decode(bytes: &'a [u8]) -> Result<Self, BrickDecodeError> {
        let len = bytes.len();
        if len < 4 {
            return Err(BrickDecodeError::Length { expected: 4, actual: len });
        }
        let (full, plen, code) = check_header(read_u32(bytes, 0))?;
        let occ_end = if full { 4 } else { 68 };
        if len < occ_end {
            return Err(BrickDecodeError::Length { expected: occ_end, actual: len });
        }
        let occ: [u64; 8] =
            if full { [!0u64; 8] } else { core::array::from_fn(|w| read_u64(bytes, 4 + 8 * w)) };
        let count: usize = occ.iter().map(|w| w.count_ones() as usize).sum();
        if !full {
            if count == 0 {
                return Err(BrickDecodeError::OccupancyEmpty);
            }
            if count == 512 {
                return Err(BrickDecodeError::OccupancyFull);
            }
        }
        let expected = payload_len(full, plen, code, count);
        if len != expected {
            return Err(BrickDecodeError::Length { expected, actual: len });
        }
        let p = Self::from_parts(bytes, full, plen, code, occ);
        let poff = p.palette_off as usize;
        if bytes[poff + 2 * plen..p.index_off as usize].iter().any(|&b| b != 0) {
            return Err(BrickDecodeError::PalettePadding);
        }
        if (0..plen).any(|k| read_u16(bytes, poff + 2 * k) == 0) {
            return Err(BrickDecodeError::PaletteZero);
        }
        if (1..plen).any(|k| read_u16(bytes, poff + 2 * k) <= read_u16(bytes, poff + 2 * (k - 1))) {
            return Err(BrickDecodeError::PaletteNotAscending);
        }
        let raw = code == RAW_CODE;
        let mut used = [false; 256];
        let mut raw_mats: Vec<MaterialId> = Vec::new();
        for j in 0..count {
            let idx = p.index(j);
            if raw {
                if idx == 0 {
                    return Err(BrickDecodeError::RawZeroMaterial { rank: j as u16 });
                }
                raw_mats.push(idx as MaterialId);
            } else {
                if idx as usize >= plen {
                    return Err(BrickDecodeError::IndexOutOfPalette { rank: j as u16 });
                }
                used[idx as usize] = true;
            }
        }
        let bits = count * WIDTH_BITS[code as usize] as usize;
        if !bits.is_multiple_of(32) {
            let last = read_u32(bytes, p.index_off as usize + 4 * (bits / 32));
            if last >> (bits % 32) != 0 {
                return Err(BrickDecodeError::TrailingIndexBits);
            }
        }
        if let Some(k) = (0..plen).find(|&k| !used[k]) {
            return Err(BrickDecodeError::PaletteEntryUnused { entry: k as u16 });
        }
        if raw {
            raw_mats.sort_unstable();
            raw_mats.dedup();
            if raw_mats.len() <= 255 {
                return Err(BrickDecodeError::RawTooFewMaterials { distinct: raw_mats.len() as u16 });
            }
        }
        if full && !raw && plen == 1 {
            return Err(BrickDecodeError::FullUniform);
        }
        match encode_brick(&p.to_materials()) {
            EncodedBrick::Payload(v) if v == bytes => Ok(p),
            _ => Err(BrickDecodeError::NotCanonical),
        }
    }

    /// The payload bytes (exactly the §3 encoding, without granule padding).
    #[inline]
    pub fn bytes(&self) -> &'a [u8] {
        self.bytes
    }

    /// `true` iff the header's `full` bit is set (all 512 voxels non-empty).
    #[inline]
    pub fn is_full(&self) -> bool {
        self.full
    }

    /// `true` iff the brick is in raw mode (code 5).
    #[inline]
    pub fn is_raw(&self) -> bool {
        self.code as u32 == RAW_CODE
    }

    /// The width code (0..=5).
    #[inline]
    pub fn width_code(&self) -> u32 {
        self.code as u32
    }

    /// The palette length (0 in raw mode).
    #[inline]
    pub fn palette_len(&self) -> usize {
        self.palette_len as usize
    }

    /// Palette entry `k`.
    #[inline]
    pub fn palette_entry(&self, k: usize) -> MaterialId {
        debug_assert!(k < self.palette_len as usize);
        read_u16(self.bytes, self.palette_off as usize + 2 * k)
    }

    /// The occupancy mask in N2 order (all ones if full).
    #[inline]
    pub fn occupancy(&self) -> [u64; 8] {
        self.occ
    }

    /// The number of occupied voxels.
    #[inline]
    pub fn count(&self) -> usize {
        self.count as usize
    }

    /// Whether the voxel at N2 index `i` is non-empty.
    #[inline]
    pub fn is_occupied(&self, i: usize) -> bool {
        (self.occ[i >> 6] >> (i & 63)) & 1 == 1
    }

    /// The rank of N2 index `i`: the number of occupied voxels before it.
    #[inline]
    pub fn rank(&self, i: usize) -> usize {
        let w = i >> 6;
        let below = (1u64 << (i & 63)) - 1;
        self.rank_base[w] as usize + (self.occ[w] & below).count_ones() as usize
    }

    /// The raw index of rank `j` (palette position, or the material in raw mode).
    #[inline]
    fn index(&self, j: usize) -> u32 {
        let w = WIDTH_BITS[self.code as usize] as usize;
        if w == 0 {
            return 0;
        }
        let bit = j * w;
        let word = read_u32(self.bytes, self.index_off as usize + 4 * (bit / 32));
        let mask = if w == 32 { !0 } else { (1u32 << w) - 1 };
        (word >> (bit % 32)) & mask
    }

    /// The material of the voxel with rank `j`.
    #[inline]
    pub fn material_of_rank(&self, j: usize) -> MaterialId {
        let idx = self.index(j);
        if self.is_raw() {
            idx as MaterialId
        } else if (idx as usize) < self.palette_len as usize {
            self.palette_entry(idx as usize)
        } else {
            // Only reachable for non-canonical bytes accepted by `parse_trusted`.
            0
        }
    }

    /// The material of the voxel at N2 index `i` (0 if empty), via rank.
    #[inline]
    pub fn material_at(&self, i: usize) -> MaterialId {
        if !self.is_occupied(i) {
            return 0;
        }
        self.material_of_rank(self.rank(i))
    }

    /// All 512 materials in N2 order.
    pub fn to_materials(&self) -> BrickMaterials {
        let mut out = [0u16; 512];
        let mut j = 0usize;
        for (i, o) in out.iter_mut().enumerate() {
            if self.is_occupied(i) {
                *o = self.material_of_rank(j);
                j += 1;
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vx_core::Rng;

    fn payload(m: &BrickMaterials) -> Vec<u8> {
        match encode_brick(m) {
            EncodedBrick::Payload(v) => v,
            other => panic!("expected payload, got {other:?}"),
        }
    }

    #[test]
    fn empty_and_uniform_have_no_payload() {
        assert_eq!(encode_brick(&[0; 512]), EncodedBrick::Empty);
        assert_eq!(encode_brick(&[9; 512]), EncodedBrick::Uniform(9));
        let mut m = [9u16; 512];
        m[511] = 0;
        assert!(matches!(encode_brick(&m), EncodedBrick::Payload(_)));
    }

    #[test]
    fn canonical_width_codes() {
        assert_eq!(canonical_width_code(1), 0);
        assert_eq!(canonical_width_code(2), 1);
        assert_eq!(canonical_width_code(3), 2);
        assert_eq!(canonical_width_code(4), 2);
        assert_eq!(canonical_width_code(5), 3);
        assert_eq!(canonical_width_code(16), 3);
        assert_eq!(canonical_width_code(17), 4);
        assert_eq!(canonical_width_code(255), 4);
    }

    #[test]
    fn material_at_via_rank_matches_content() {
        let mut rng = Rng::new(11, 0, 0);
        for case in 0..300 {
            let distinct = [1u16, 2, 3, 5, 16, 17, 200, 255, 256, 400][case % 10];
            let density = rng.below_u32(513);
            let mut m = [0u16; 512];
            for v in m.iter_mut() {
                if rng.below_u32(512) < density {
                    *v = if distinct >= 256 {
                        1 + rng.below_u32(600) as u16
                    } else {
                        1 + rng.below_u32(distinct as u32) as u16
                    };
                }
            }
            match encode_brick(&m) {
                EncodedBrick::Empty => assert!(m.iter().all(|&v| v == 0)),
                EncodedBrick::Uniform(u) => assert!(m.iter().all(|&v| v == u)),
                EncodedBrick::Payload(bytes) => {
                    let p = BrickPayload::decode(&bytes).expect("canonical");
                    let t = BrickPayload::parse_trusted(&bytes).unwrap();
                    for (i, &want) in m.iter().enumerate() {
                        assert_eq!(p.material_at(i), want);
                        assert_eq!(t.material_at(i), want);
                    }
                    assert_eq!(p.to_materials(), m);
                    assert_eq!(BrickPayload::len_from_prefix(&bytes).unwrap(), bytes.len());
                }
            }
        }
    }

    #[test]
    fn parse_trusted_ignores_trailing_granule_padding() {
        let mut m = [0u16; 512];
        m[3] = 4;
        m[100] = 5;
        let mut bytes = payload(&m);
        let len = bytes.len();
        bytes.extend_from_slice(&[0; 12]);
        let p = BrickPayload::parse_trusted(&bytes).unwrap();
        assert_eq!(p.bytes().len(), len);
        assert_eq!(p.material_at(100), 5);
        // decode is strict about the length.
        assert!(matches!(BrickPayload::decode(&bytes), Err(BrickDecodeError::Length { .. })));
    }
}
