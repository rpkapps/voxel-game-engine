//! Byte formats of ADR 0020: B8P brick payloads (§3), chunk entries and chunk blobs (§4) and the
//! `content_hash` logical stream (§8).
//!
//! Golden byte strings are written by hand from the ADR text; the arithmetic behind every
//! non-obvious word is in the comments. Brick contents are given **in N2 order** (index i of a
//! content array is the voxel with N2 index i), which is the order `encode_brick` takes.

#![allow(clippy::needless_range_loop)]

use std::hash::Hasher;

use vx_core::{IVec3, Rng, StableHasher};
use vx_voxel::{
    BlobError, BrickDecodeError, BrickId, BrickPayload, ChunkEntry, ChunkKey, ChunkNode, EditOp,
    EncodedBrick, EntryError, EntryKind, EntryValue, Extent, MatFilter, MatSet, NodeBrick, Shape, VoxelWorld,
    encode_brick,
};

/// Little-endian byte-string builder for hand-written goldens.
#[derive(Clone, Default)]
struct B(Vec<u8>);

impl B {
    fn new() -> B {
        B(Vec::new())
    }
    fn u8(mut self, v: u8) -> B {
        self.0.push(v);
        self
    }
    fn u16(mut self, v: u16) -> B {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    fn u32(mut self, v: u32) -> B {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    fn u64(mut self, v: u64) -> B {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    fn i32(mut self, v: i32) -> B {
        self.0.extend_from_slice(&v.to_le_bytes());
        self
    }
    fn zeros(mut self, n: usize) -> B {
        self.0.resize(self.0.len() + n, 0);
        self
    }
    fn bytes(mut self, b: &[u8]) -> B {
        self.0.extend_from_slice(b);
        self
    }
    fn occ(self, words: [u64; 8]) -> B {
        words.iter().fold(self, |b, &w| b.u64(w))
    }
    fn u16s(self, v: impl IntoIterator<Item = u16>) -> B {
        v.into_iter().fold(self, |b, x| b.u16(x))
    }
    fn u32s(self, v: impl IntoIterator<Item = u32>) -> B {
        v.into_iter().fold(self, |b, x| b.u32(x))
    }
    fn done(self) -> Vec<u8> {
        self.0
    }
}

type Content = [u16; 512];

fn content_from(f: impl Fn(usize) -> u16) -> Content {
    core::array::from_fn(f)
}

// ------------------------------------------------------------------------------------------------
// §3 golden payloads. Header = palette_len | code << 8 | full << 11.

/// 1 distinct, not full: voxels N2 0, 1 and 64 hold material 7.
/// header 0x0001 (len 1, code 0: 0-bit indices); occ word 0 = 0b11, word 1 = 0b1;
/// palette [7] padded to 4 bytes; no index words. 4 + 64 + 4 = 72 bytes.
fn g_nf1() -> (Content, Vec<u8>) {
    let c = content_from(|i| if i == 0 || i == 1 || i == 64 { 7 } else { 0 });
    let b = B::new().u32(0x0000_0001).occ([0x3, 0x1, 0, 0, 0, 0, 0, 0]).u16s([7, 0]).done();
    (c, b)
}

/// 2 distinct, not full: N2 0 → 9, N2 1 → 3. Palette [3, 9], code 1 (1-bit indices).
/// Indices in rank order [1, 0] → word 0b01. 4 + 64 + 4 + 4 = 76 bytes.
fn g_nf2() -> (Content, Vec<u8>) {
    let c = content_from(|i| [9, 3].get(i).copied().unwrap_or(0));
    let b = B::new().u32(0x0000_0102).occ([0x3, 0, 0, 0, 0, 0, 0, 0]).u16s([3, 9]).u32(0x1).done();
    (c, b)
}

/// 3 distinct, not full: N2 0..3 → [9, 5, 2]. Palette [2, 5, 9] (+1 zero u16 of padding),
/// code 2. Indices [2, 1, 0] → 2 | 1 << 2 | 0 << 4 = 0x6. 4 + 64 + 8 + 4 = 80 bytes.
fn g_nf3() -> (Content, Vec<u8>) {
    let c = content_from(|i| [9, 5, 2].get(i).copied().unwrap_or(0));
    let b = B::new().u32(0x0000_0203).occ([0x7, 0, 0, 0, 0, 0, 0, 0]).u16s([2, 5, 9, 0]).u32(0x6).done();
    (c, b)
}

/// 4 distinct, not full: N2 0..4 → [40, 30, 20, 10]. Palette [10, 20, 30, 40], code 2.
/// Indices [3, 2, 1, 0] → 3 | 2 << 2 | 1 << 4 = 0x1B. 80 bytes.
fn g_nf4() -> (Content, Vec<u8>) {
    let c = content_from(|i| [40, 30, 20, 10].get(i).copied().unwrap_or(0));
    let b = B::new().u32(0x0000_0204).occ([0xF, 0, 0, 0, 0, 0, 0, 0]).u16s([10, 20, 30, 40]).u32(0x1B).done();
    (c, b)
}

/// 5 distinct, not full: N2 0..5 → [50, 40, 30, 20, 10]. Palette [10..50] (+ padding), code 3
/// (4-bit). Indices [4, 3, 2, 1, 0] → nibbles 4, 3, 2, 1, 0 from the LSB:
/// 4 + 3·16 + 2·256 + 1·4096 = 0x0000_1234. 4 + 64 + 12 + 4 = 84 bytes.
fn g_nf5() -> (Content, Vec<u8>) {
    let c = content_from(|i| [50, 40, 30, 20, 10].get(i).copied().unwrap_or(0));
    let b = B::new()
        .u32(0x0000_0305)
        .occ([0x1F, 0, 0, 0, 0, 0, 0, 0])
        .u16s([10, 20, 30, 40, 50, 0])
        .u32(0x0000_1234)
        .done();
    (c, b)
}

/// 16 distinct, not full: N2 j → 16 − j for j < 16. Palette [1..=16], code 3. Index j = 15 − j:
/// word 0 holds j = 0..8 → nibbles F, E, D, C, B, A, 9, 8 from the LSB = 0x89AB_CDEF; word 1
/// holds 7..0 = 0x0123_4567. 4 + 64 + 32 + 8 = 108 bytes.
fn g_nf16() -> (Content, Vec<u8>) {
    let c = content_from(|i| if i < 16 { 16 - i as u16 } else { 0 });
    let b = B::new()
        .u32(0x0000_0310)
        .occ([0xFFFF, 0, 0, 0, 0, 0, 0, 0])
        .u16s(1..=16)
        .u32(0x89AB_CDEF)
        .u32(0x0123_4567)
        .done();
    (c, b)
}

/// 17 distinct, not full: N2 j → 17 − j for j < 17. Palette [1..=17] (34 bytes + 2 padding),
/// code 4 (8-bit). Index j = 16 − j, one byte each: 0x10, 0x0F, …, 0x00, then 3 zero bytes to
/// the word boundary. 4 + 64 + 36 + 20 = 124 bytes.
fn g_nf17() -> (Content, Vec<u8>) {
    let c = content_from(|i| if i < 17 { 17 - i as u16 } else { 0 });
    let idx: Vec<u8> = (0..17).map(|j| 16 - j as u8).collect();
    let b = B::new()
        .u32(0x0000_0411)
        .occ([0x1_FFFF, 0, 0, 0, 0, 0, 0, 0])
        .u16s(1..=17)
        .u16(0)
        .bytes(&idx)
        .zeros(3)
        .done();
    (c, b)
}

/// 255 distinct, not full: N2 j → 255 − j for j < 255. occ: words 0–2 all ones (192 voxels),
/// word 3 = 2⁶³ − 1 (63 more). Palette [1..=255] (510 bytes + 2 padding), code 4; index bytes
/// 254, 253, …, 0 (255 bytes + 1 padding). 4 + 64 + 512 + 256 = 836 bytes.
fn g_nf255() -> (Content, Vec<u8>) {
    let c = content_from(|i| if i < 255 { 255 - i as u16 } else { 0 });
    let idx: Vec<u8> = (0..255).map(|j| 254 - j as u8).collect();
    let b = B::new()
        .u32(0x0000_04FF)
        .occ([u64::MAX, u64::MAX, u64::MAX, 0x7FFF_FFFF_FFFF_FFFF, 0, 0, 0, 0])
        .u16s(1..=255)
        .u16(0)
        .bytes(&idx)
        .zeros(1)
        .done();
    (c, b)
}

/// 256 distinct, not full: raw mode. N2 j → 1000 + 3·(255 − j) for j < 256. header 0x0500
/// (palette_len 0, code 5); occ words 0–3 all ones; no palette; the 256 materials as u16 in rank
/// order. 4 + 64 + 512 = 580 bytes.
fn g_nf256() -> (Content, Vec<u8>) {
    let m = |j: usize| 1000 + 3 * (255 - j as u16);
    let c = content_from(|i| if i < 256 { m(i) } else { 0 });
    let b = B::new()
        .u32(0x0000_0500)
        .occ([u64::MAX, u64::MAX, u64::MAX, u64::MAX, 0, 0, 0, 0])
        .u16s((0..256).map(m))
        .done();
    (c, b)
}

/// 2 distinct, full: N2 j → 3 if (j / 32) is even else 9. header 0x0902; no occ; palette [3, 9];
/// 1-bit indices, so index word k covers voxels 32k..32k+31, all index k % 2: words alternate
/// 0x0000_0000 / 0xFFFF_FFFF (16 words). 4 + 4 + 64 = 72 bytes.
fn g_f2() -> (Content, Vec<u8>) {
    let c = content_from(|i| if (i / 32) % 2 == 0 { 3 } else { 9 });
    let b =
        B::new().u32(0x0000_0902).u16s([3, 9]).u32s((0..16).map(|k| if k % 2 == 0 { 0 } else { !0 })).done();
    (c, b)
}

/// 3 distinct, full: N2 j → [2, 5, 9][(j / 16) % 3]. header 0x0A03; palette [2, 5, 9, pad];
/// 2-bit indices, word k covers voxels 16k..16k+15 with index k % 3: 0x0, 0x5555_5555,
/// 0xAAAA_AAAA repeating (32 words). 4 + 8 + 128 = 140 bytes.
fn g_f3() -> (Content, Vec<u8>) {
    let c = content_from(|i| [2, 5, 9][(i / 16) % 3]);
    let w = [0u32, 0x5555_5555, 0xAAAA_AAAA];
    let b = B::new().u32(0x0000_0A03).u16s([2, 5, 9, 0]).u32s((0..32).map(|k| w[k % 3])).done();
    (c, b)
}

/// 4 distinct, full: N2 j → [10, 20, 30, 40][(j / 16) % 4]. header 0x0A04; words 0x0,
/// 0x5555_5555, 0xAAAA_AAAA, 0xFFFF_FFFF repeating. 140 bytes.
fn g_f4() -> (Content, Vec<u8>) {
    let c = content_from(|i| [10, 20, 30, 40][(i / 16) % 4]);
    let w = [0u32, 0x5555_5555, 0xAAAA_AAAA, 0xFFFF_FFFF];
    let b = B::new().u32(0x0000_0A04).u16s([10, 20, 30, 40]).u32s((0..32).map(|k| w[k % 4])).done();
    (c, b)
}

/// 5 distinct, full: N2 j → [10, 20, 30, 40, 50][(j / 8) % 5]. header 0x0B05 (code 3); palette
/// [10..50, pad]; 4-bit indices, word k covers 8 voxels with index k % 5: 0x1111_1111 · (k % 5)
/// (64 words). 4 + 12 + 256 = 272 bytes.
fn g_f5() -> (Content, Vec<u8>) {
    let c = content_from(|i| [10, 20, 30, 40, 50][(i / 8) % 5]);
    let b = B::new()
        .u32(0x0000_0B05)
        .u16s([10, 20, 30, 40, 50, 0])
        .u32s((0..64).map(|k| 0x1111_1111 * (k % 5)))
        .done();
    (c, b)
}

/// 16 distinct, full: N2 j → 1 + (j / 8) % 16. header 0x0B10; palette [1..=16]; word k =
/// 0x1111_1111 · (k % 16). 4 + 32 + 256 = 292 bytes.
fn g_f16() -> (Content, Vec<u8>) {
    let c = content_from(|i| 1 + ((i / 8) % 16) as u16);
    let b = B::new().u32(0x0000_0B10).u16s(1..=16).u32s((0..64).map(|k| 0x1111_1111 * (k % 16))).done();
    (c, b)
}

/// 17 distinct, full: N2 j → 1 + (j / 4) % 17. header 0x0C11 (code 4); palette [1..=17, pad];
/// 8-bit indices, word k covers 4 voxels with index k % 17: 0x0101_0101 · (k % 17) (128
/// words). 4 + 36 + 512 = 552 bytes.
fn g_f17() -> (Content, Vec<u8>) {
    let c = content_from(|i| 1 + ((i / 4) % 17) as u16);
    let b =
        B::new().u32(0x0000_0C11).u16s(1..=17).u16(0).u32s((0..128).map(|k| 0x0101_0101 * (k % 17))).done();
    (c, b)
}

/// 255 distinct, full: N2 j → 1 + j % 255. header 0x0CFF; palette [1..=255, pad]; index byte j =
/// j % 255. 4 + 512 + 512 = 1028 bytes.
fn g_f255() -> (Content, Vec<u8>) {
    let c = content_from(|i| 1 + (i % 255) as u16);
    let idx: Vec<u8> = (0..512).map(|j| (j % 255) as u8).collect();
    let b = B::new().u32(0x0000_0CFF).u16s(1..=255).u16(0).bytes(&idx).done();
    (c, b)
}

/// 256 distinct, full: raw. N2 j → 1 + j % 256. header 0x0D00 (code 5, full); materials as u16.
/// 4 + 1024 = 1028 bytes.
fn g_f256() -> (Content, Vec<u8>) {
    let c = content_from(|i| 1 + (i % 256) as u16);
    let b = B::new().u32(0x0000_0D00).u16s(c).done();
    (c, b)
}

/// 512 distinct (necessarily full): raw. N2 j → 512 − j. 1028 bytes.
fn g_f512() -> (Content, Vec<u8>) {
    let c = content_from(|i| 512 - i as u16);
    let b = B::new().u32(0x0000_0D00).u16s(c).done();
    (c, b)
}

#[allow(clippy::type_complexity)]
fn goldens() -> Vec<(&'static str, usize, bool, fn() -> (Content, Vec<u8>))> {
    vec![
        ("nf1", 1, false, g_nf1),
        ("nf2", 2, false, g_nf2),
        ("nf3", 3, false, g_nf3),
        ("nf4", 4, false, g_nf4),
        ("nf5", 5, false, g_nf5),
        ("nf16", 16, false, g_nf16),
        ("nf17", 17, false, g_nf17),
        ("nf255", 255, false, g_nf255),
        ("nf256", 256, false, g_nf256),
        ("f2", 2, true, g_f2),
        ("f3", 3, true, g_f3),
        ("f4", 4, true, g_f4),
        ("f5", 5, true, g_f5),
        ("f16", 16, true, g_f16),
        ("f17", 17, true, g_f17),
        ("f255", 255, true, g_f255),
        ("f256", 256, true, g_f256),
        ("f512", 512, true, g_f512),
    ]
}

/// Every golden: encode gives exactly the hand-written bytes; strict decode accepts them and
/// returns the content (via rank); re-encoding gives the same bytes.
#[test]
fn codec_golden_bytes_at_every_width_boundary() {
    let expected_len =
        [72, 76, 80, 80, 84, 108, 124, 836, 580, 72, 140, 140, 272, 292, 552, 1028, 1028, 1028];
    for ((name, distinct, full, g), len) in goldens().into_iter().zip(expected_len) {
        let (c, bytes) = g();
        assert_eq!(bytes.len(), len, "{name}: hand-written length");
        let mut d: Vec<u16> = c.iter().copied().filter(|&m| m != 0).collect();
        d.sort_unstable();
        d.dedup();
        assert_eq!(d.len(), distinct, "{name}: distinct materials of the content");
        assert_eq!(c.iter().all(|&m| m != 0), full, "{name}: fullness of the content");
        assert_eq!(encode_brick(&c), EncodedBrick::Payload(bytes.clone()), "{name}: encode");
        let p = BrickPayload::decode(&bytes).unwrap_or_else(|e| panic!("{name}: decode: {e:?}"));
        assert_eq!(p.to_materials(), c, "{name}: decoded content");
        for (i, &m) in c.iter().enumerate() {
            assert_eq!(p.material_at(i), m, "{name}: material_at({i})");
            assert_eq!(p.is_occupied(i), m != 0, "{name}: is_occupied({i})");
        }
        assert_eq!(p.is_full(), full, "{name}");
        assert_eq!(p.is_raw(), distinct > 255, "{name}");
        assert_eq!(p.count(), c.iter().filter(|&&m| m != 0).count(), "{name}");
        assert_eq!(BrickPayload::len_from_prefix(&bytes), Ok(bytes.len()), "{name}");
        assert_eq!(encode_brick(&p.to_materials()), EncodedBrick::Payload(bytes), "{name}: re-encode");
    }
}

/// An all-empty brick has no payload; a full single-material brick is inline uniform.
#[test]
fn codec_empty_and_uniform_have_no_payload() {
    assert_eq!(encode_brick(&[0; 512]), EncodedBrick::Empty);
    assert_eq!(encode_brick(&[7; 512]), EncodedBrick::Uniform(7));
    assert_eq!(encode_brick(&[u16::MAX; 512]), EncodedBrick::Uniform(u16::MAX));
}

fn decode_err(bytes: &[u8]) -> BrickDecodeError {
    match BrickPayload::decode(bytes) {
        Ok(_) => panic!("decoder accepted a non-canonical payload"),
        Err(e) => e,
    }
}

fn with_u32(mut b: Vec<u8>, off: usize, v: u32) -> Vec<u8> {
    b[off..off + 4].copy_from_slice(&v.to_le_bytes());
    b
}

fn with_u16(mut b: Vec<u8>, off: usize, v: u16) -> Vec<u8> {
    b[off..off + 2].copy_from_slice(&v.to_le_bytes());
    b
}

// One test per §3 rejection rule.

#[test]
fn reject_width_codes_6_and_7() {
    let (_, b) = g_nf2();
    assert_eq!(decode_err(&with_u32(b.clone(), 0, 0x0000_0602)), BrickDecodeError::InvalidWidthCode(6));
    assert_eq!(decode_err(&with_u32(b, 0, 0x0000_0702)), BrickDecodeError::InvalidWidthCode(7));
}

#[test]
fn reject_reserved_header_bits() {
    let (_, b) = g_nf2();
    for bit in 13..32 {
        assert_eq!(
            decode_err(&with_u32(b.clone(), 0, 0x0000_0102 | 1 << bit)),
            BrickDecodeError::ReservedBits
        );
    }
}

#[test]
fn reject_has_sdf() {
    let (_, b) = g_nf2();
    assert_eq!(decode_err(&with_u32(b, 0, 0x0000_0102 | 1 << 12)), BrickDecodeError::HasSdf);
}

#[test]
fn reject_nonzero_palette_padding() {
    // nf3's palette is [2, 5, 9, pad] at bytes 68..76; the padding u16 is at 74.
    let (_, b) = g_nf3();
    assert_eq!(decode_err(&with_u16(b, 74, 1)), BrickDecodeError::PalettePadding);
}

#[test]
fn reject_nonzero_bits_after_last_index() {
    // nf3's 3 two-bit indices use bits 0..6 of the word at 76; set bit 6, then bit 31.
    let (_, b) = g_nf3();
    assert_eq!(decode_err(&with_u32(b.clone(), 76, 0x6 | 1 << 6)), BrickDecodeError::TrailingIndexBits);
    assert_eq!(decode_err(&with_u32(b, 76, 0x6 | 1 << 31)), BrickDecodeError::TrailingIndexBits);
}

#[test]
fn reject_empty_palette_with_code_other_than_5() {
    let (_, b) = g_nf1();
    for code in 0..5u32 {
        assert_eq!(decode_err(&with_u32(b.clone(), 0, code << 8)), BrickDecodeError::EmptyPaletteNotRaw);
    }
}

#[test]
fn reject_code_5_with_palette() {
    let (_, b) = g_nf256();
    assert_eq!(decode_err(&with_u32(b, 0, 0x0000_0501)), BrickDecodeError::RawWithPalette);
}

#[test]
fn reject_code_5_with_at_most_255_distinct() {
    // nf256 with voxel 1 given voxel 0's material: 255 distinct.
    let (_, b) = g_nf256();
    let m0 = u16::from_le_bytes([b[68], b[69]]);
    assert_eq!(decode_err(&with_u16(b, 70, m0)), BrickDecodeError::RawTooFewMaterials { distinct: 255 });
    // A raw payload with 2 voxels and 2 distinct materials: header 0x0500, occ 0b11, [7, 9].
    let small = B::new().u32(0x0000_0500).occ([0x3, 0, 0, 0, 0, 0, 0, 0]).u16s([7, 9]).done();
    assert_eq!(decode_err(&small), BrickDecodeError::RawTooFewMaterials { distinct: 2 });
}

#[test]
fn reject_non_canonical_width_narrower_and_wider() {
    // 3 entries need 2 bits: code 1 is narrower, code 3 is wider.
    let (_, b) = g_nf3();
    assert_eq!(
        decode_err(&with_u32(b.clone(), 0, 0x0000_0103)),
        BrickDecodeError::WidthNotCanonical { code: 1, palette_len: 3 }
    );
    assert_eq!(
        decode_err(&with_u32(b, 0, 0x0000_0303)),
        BrickDecodeError::WidthNotCanonical { code: 3, palette_len: 3 }
    );
    // 2 entries need 1 bit: code 2 is wider; 1 entry needs 0 bits: code 1 is wider.
    let (_, b) = g_nf2();
    assert_eq!(
        decode_err(&with_u32(b, 0, 0x0000_0202)),
        BrickDecodeError::WidthNotCanonical { code: 2, palette_len: 2 }
    );
    let (_, b) = g_nf1();
    assert_eq!(
        decode_err(&with_u32(b, 0, 0x0000_0101)),
        BrickDecodeError::WidthNotCanonical { code: 1, palette_len: 1 }
    );
    // 17 entries need 8 bits: code 3 is narrower.
    let (_, b) = g_nf17();
    assert_eq!(
        decode_err(&with_u32(b, 0, 0x0000_0311)),
        BrickDecodeError::WidthNotCanonical { code: 3, palette_len: 17 }
    );
}

#[test]
fn reject_palette_not_strictly_ascending() {
    let (_, b) = g_nf3();
    // [5, 2, 9]
    let swapped = with_u16(with_u16(b.clone(), 68, 5), 70, 2);
    assert_eq!(decode_err(&swapped), BrickDecodeError::PaletteNotAscending);
    // [2, 2, 9]
    assert_eq!(decode_err(&with_u16(b, 70, 2)), BrickDecodeError::PaletteNotAscending);
}

#[test]
fn reject_palette_containing_zero() {
    let (_, b) = g_nf3();
    assert_eq!(decode_err(&with_u16(b, 68, 0)), BrickDecodeError::PaletteZero);
}

#[test]
fn reject_unused_palette_entry() {
    // Indices [2, 1, 1] (word 2 | 1 << 2 | 1 << 4 = 0x16): entry 0 is unused.
    let (_, b) = g_nf3();
    assert_eq!(decode_err(&with_u32(b, 76, 0x16)), BrickDecodeError::PaletteEntryUnused { entry: 0 });
}

#[test]
fn reject_index_past_palette() {
    // Indices [2, 1, 3] (word 2 | 1 << 2 | 3 << 4 = 0x36): index 3 ≥ palette_len 3.
    let (_, b) = g_nf3();
    assert_eq!(decode_err(&with_u32(b, 76, 0x36)), BrickDecodeError::IndexOutOfPalette { rank: 2 });
}

#[test]
fn reject_raw_index_zero() {
    // nf256's rank-5 material (u16 at 68 + 2·5) set to 0.
    let (_, b) = g_nf256();
    assert_eq!(decode_err(&with_u16(b, 78, 0)), BrickDecodeError::RawZeroMaterial { rank: 5 });
}

#[test]
fn reject_not_full_with_occupancy_all_zero_or_all_ones() {
    let (_, b) = g_nf1();
    let mut zero = b.clone();
    zero[4..68].fill(0);
    assert_eq!(decode_err(&zero), BrickDecodeError::OccupancyEmpty);
    let mut ones = b;
    ones[4..68].fill(0xFF);
    assert_eq!(decode_err(&ones), BrickDecodeError::OccupancyFull);
}

#[test]
fn reject_full_with_one_material() {
    // header 0x0801 (palette_len 1, code 0, full), palette [7, pad], no index bits: 8 bytes.
    let b = B::new().u32(0x0000_0801).u16s([7, 0]).done();
    assert_eq!(decode_err(&b), BrickDecodeError::FullUniform);
}

#[test]
fn reject_wrong_lengths() {
    for (name, _, _, g) in goldens() {
        let (_, b) = g();
        let short = &b[..b.len() - 1];
        assert!(matches!(decode_err(short), BrickDecodeError::Length { .. }), "{name}: one byte short");
        let mut long = b.clone();
        long.push(0);
        assert!(matches!(decode_err(&long), BrickDecodeError::Length { .. }), "{name}: one byte long");
        let mut long4 = b.clone();
        long4.extend_from_slice(&[0; 4]);
        assert!(matches!(decode_err(&long4), BrickDecodeError::Length { .. }), "{name}: one word long");
    }
    assert!(matches!(decode_err(&[]), BrickDecodeError::Length { .. }));
    assert!(matches!(decode_err(&[1, 0, 0]), BrickDecodeError::Length { .. }));
    // Not full, header present but occ cut.
    let (_, b) = g_nf2();
    assert!(matches!(decode_err(&b[..40]), BrickDecodeError::Length { .. }));
}

// ------------------------------------------------------------------------------------------------
// Random contents.

/// A random brick content with `distinct` materials (≥ 1) and a random occupancy.
fn random_content(rng: &mut Rng) -> Content {
    let distinct = match rng.below_u32(10) {
        0 => 1,
        1 => 2,
        2 => 3 + rng.below_u32(3),
        3 => 5 + rng.below_u32(13),
        4 => 17 + rng.below_u32(239),
        5 => 250 + rng.below_u32(12),
        6 => 256 + rng.below_u32(257),
        _ => 1 + rng.below_u32(40),
    } as usize;
    let mats: Vec<u16> = {
        let mut s = std::collections::BTreeSet::new();
        while s.len() < distinct {
            s.insert(1 + rng.below_u32(u16::MAX as u32) as u16);
        }
        let mut v: Vec<u16> = s.into_iter().collect();
        rng.shuffle(&mut v);
        v
    };
    let full = rng.below_u32(3) == 0 || distinct > 400;
    let density = rng.below_u32(101);
    let mut c = [0u16; 512];
    let mut k = 0usize;
    for (i, v) in c.iter_mut().enumerate() {
        if full || rng.below_u32(100) < density || i < distinct {
            // The first `distinct` voxels (in a shuffled place) guarantee every material appears.
            *v = if k < distinct { mats[k] } else { mats[rng.below_u32(distinct as u32) as usize] };
            k += 1;
        }
    }
    let mut idx: Vec<usize> = (0..512).collect();
    rng.shuffle(&mut idx);
    let mut out = [0u16; 512];
    for (i, &j) in idx.iter().enumerate() {
        out[j] = c[i];
    }
    out
}

/// Random contents: encode → strict decode → content, material via rank, re-encode identical.
#[test]
fn codec_random_round_trip_and_reencode() {
    let mut rng = Rng::new(0xC0DEC, 0, 0);
    let mut seen = [0usize; 6];
    for _ in 0..4000 {
        let c = random_content(&mut rng);
        match encode_brick(&c) {
            EncodedBrick::Empty => assert!(c.iter().all(|&m| m == 0)),
            EncodedBrick::Uniform(m) => assert!(c.iter().all(|&v| v == m) && m != 0),
            EncodedBrick::Payload(bytes) => {
                let p = BrickPayload::decode(&bytes).expect("canonical encoding decodes");
                seen[p.width_code() as usize] += 1;
                assert_eq!(p.to_materials(), c);
                for (i, &m) in c.iter().enumerate() {
                    assert_eq!(p.material_at(i), m);
                }
                assert_eq!(encode_brick(&p.to_materials()), EncodedBrick::Payload(bytes.clone()));
                // parse_trusted with granule padding after the payload sees the same content.
                let mut padded = bytes.clone();
                padded.resize(bytes.len().div_ceil(16) * 16, 0);
                assert_eq!(BrickPayload::parse_trusted(&padded).unwrap().to_materials(), c);
            }
        }
    }
    assert!(seen.iter().all(|&n| n > 0), "every width code exercised: {seen:?}");
}

/// Canonical bytes: equal contents encode identically, different contents differently.
#[test]
fn codec_canonical_bytes() {
    let mut rng = Rng::new(0xCA70, 0, 0);
    for _ in 0..500 {
        let a = random_content(&mut rng);
        let a2: Content = core::array::from_fn(|i| a[i]);
        assert_eq!(encode_brick(&a), encode_brick(&a2));
        let mut b = a;
        let i = rng.below_u32(512) as usize;
        b[i] = if b[i] == 0 { 1 } else { 0 };
        assert_ne!(encode_brick(&a), encode_brick(&b));
    }
}

/// Mutated payloads: the decoder accepts a mutated payload only if it is the canonical encoding
/// of a *different* content (canonical encodings are unique).
#[test]
fn codec_random_mutations_rejected_unless_canonical() {
    let mut rng = Rng::new(0xF1F1, 0, 0);
    let mut accepted = 0;
    let mut rejected = 0;
    for _ in 0..3000 {
        let c = random_content(&mut rng);
        let EncodedBrick::Payload(bytes) = encode_brick(&c) else { continue };
        let mut m = bytes.clone();
        match rng.below_u32(4) {
            0 => {
                let bit = rng.below_u32(8 * m.len() as u32) as usize;
                m[bit / 8] ^= 1 << (bit % 8);
            }
            1 => {
                // XOR with a non-zero byte, so the byte always changes.
                let i = rng.below_u32(m.len() as u32) as usize;
                m[i] ^= 1 + rng.below_u32(255) as u8;
            }
            2 => {
                m.push(0);
            }
            _ => {
                m.pop();
            }
        }
        match BrickPayload::decode(&m) {
            Ok(p) => {
                accepted += 1;
                assert_ne!(p.to_materials(), c, "a different byte string decoded to the same content");
                assert_eq!(encode_brick(&p.to_materials()), EncodedBrick::Payload(m));
            }
            Err(_) => rejected += 1,
        }
    }
    assert!(rejected > 2000, "rejected {rejected}, accepted {accepted}");
}

// ------------------------------------------------------------------------------------------------
// §4 chunk entry.

#[test]
fn entry_golden_bits() {
    // Empty: kind 0, nibble j at bit 8 + 4j: +x=1, −x=2, +y=3, −y=4, +z=5, −z=15.
    let e = ChunkEntry::empty([1, 2, 3, 4, 5, 15]);
    assert_eq!(e.to_bits(), 0x0000_0000_F543_2100);
    assert_eq!(e.kind(), EntryKind::Empty);
    assert_eq!(e.value(), EntryValue::Empty([1, 2, 3, 4, 5, 15]));
    // Uniform: kind 1, material at bits 16–31, base at 32–63.
    let u = ChunkEntry::uniform(7, BrickId(512));
    assert_eq!(u.to_bits(), 0x0000_0200_0007_0001);
    assert_eq!(u.value(), EntryValue::Uniform { material: 7, base: BrickId(512) });
    // Node: kind 2, reference at 32–63.
    let n = ChunkEntry::node(0xDEAD_BEEF);
    assert_eq!(n.to_bits(), 0xDEAD_BEEF_0000_0002);
    assert_eq!(n.value(), EntryValue::Node { node_ref: 0xDEAD_BEEF });
    for bits in [e.to_bits(), u.to_bits(), n.to_bits()] {
        assert_eq!(ChunkEntry::from_bits(bits).unwrap().to_bits(), bits);
    }
    // Kind 3 is reserved ("not resident").
    assert_eq!(ChunkEntry::from_bits(3).unwrap().kind(), EntryKind::NotResident);
    assert!(matches!(ChunkEntry::from_bits(3 | 1 << 8), Err(EntryError::ReservedBits { .. })));
    assert!(matches!(ChunkEntry::from_bits(1 | 1 << 2 | 7 << 16), Err(EntryError::ReservedBits { .. })));
    assert!(matches!(ChunkEntry::from_bits(2 | 1 << 31), Err(EntryError::ReservedBits { .. })));
    assert!(matches!(ChunkEntry::from_bits(1 << 63), Err(EntryError::ReservedBits { .. })));
    assert_eq!(ChunkEntry::from_bits(0x0000_0200_0000_0001), Err(EntryError::UniformZeroMaterial));
}

// ------------------------------------------------------------------------------------------------
// §4 chunk blob and §8 content hash, on the fixed two-chunk world:
// chunk A = (0,0,0) Uniform material 7; chunk B = (1,0,0) a Node whose brick N2 0 (local brick
// (0,0,0)) is uniform material 3 and whose brick N2 1 (local brick (1,0,0)) is mixed with
// voxel N2 0 → 5 and voxel N2 1 → 9 (world voxels (72,0,0) and (73,0,0)).

fn two_chunk_source(p: IVec3) -> u16 {
    if p.x < 64 {
        7
    } else if p.x < 72 && p.y < 8 && p.z < 8 {
        3
    } else if p == IVec3::new(72, 0, 0) {
        5
    } else if p == IVec3::new(73, 0, 0) {
        9
    } else {
        0
    }
}

fn two_chunk_world() -> VoxelWorld {
    let e = Extent::from_chunks(IVec3::ZERO, [2, 1, 1]).unwrap();
    VoxelWorld::build(e, &two_chunk_source).unwrap()
}

/// The mixed brick's payload: header 0x0102 (2 entries, 1-bit); occ word 0 = 0b11; palette
/// [5, 9]; indices [0, 1] → word 0b10. 76 bytes.
fn mixed_payload() -> Vec<u8> {
    B::new().u32(0x0000_0102).occ([0x3, 0, 0, 0, 0, 0, 0, 0]).u16s([5, 9]).u32(0x2).done()
}

/// Chunk B's serialised blob: header (lod 0, base 0, edit_version 0, reserved 0); nonempty mask
/// word 0 = 0b11, full mask word 0 = 0b01; brick_ref [0x8000_0003 (inline 3), 10 (payload at
/// byte 160 = granule 10)]; brick_id [512, 513] (chunk A took 0..512 first, Morton order); the
/// arrays end at 144 + 16 = 160, already granule-aligned; payload 76 bytes + 4 padding. 240 bytes.
fn chunk_b_blob() -> Vec<u8> {
    B::new()
        .u32s([0, 0, 0, 0])
        .occ([0x3, 0, 0, 0, 0, 0, 0, 0])
        .occ([0x1, 0, 0, 0, 0, 0, 0, 0])
        .u32s([0x8000_0003, 10])
        .u32s([512, 513])
        .bytes(&mixed_payload())
        .zeros(4)
        .done()
}

#[test]
fn blob_golden_bytes_and_round_trip() {
    let w = two_chunk_world();
    let a = ChunkKey::lod0(0, 0, 0);
    let b = ChunkKey::lod0(1, 0, 0);
    assert_eq!(w.chunk_entry(a).unwrap().value(), EntryValue::Uniform { material: 7, base: BrickId(0) });
    assert_eq!(w.chunk_entry(b).unwrap().kind(), EntryKind::Node);
    let blob = chunk_b_blob();
    assert_eq!(blob.len(), 240);
    assert_eq!(w.chunk_blob(b).unwrap(), blob, "builder blob equals the hand-written bytes");
    let n = ChunkNode::decode(&blob).unwrap();
    assert_eq!(n.blob(), &blob[..]);
    assert_eq!(n.lod(), 0);
    assert_eq!(n.edit_version(), 0);
    assert_eq!(n.brick_ids(), &[BrickId(512), BrickId(513)]);
    assert_eq!(n.brick_refs(), &[0x8000_0003, 10]);
    assert!(matches!(n.brick(0), Some(NodeBrick::Uniform(3))));
    match n.brick(1) {
        Some(NodeBrick::Payload(p)) => assert_eq!(p.bytes(), &mixed_payload()[..]),
        other => panic!("{other:?}"),
    }
    assert!(n.brick(2).is_none());
}

/// A blob with one payload brick (P = 1): the arrays end at 152 and are zero-padded to 160.
fn odd_blob() -> Vec<u8> {
    B::new()
        .u32s([0, 0, 0, 0])
        .occ([0x2, 0, 0, 0, 0, 0, 0, 0])
        .occ([0; 8])
        .u32(10)
        .u32(4)
        .zeros(8)
        .bytes(&mixed_payload())
        .zeros(4)
        .done()
}

/// A blob with one inline brick and no payload: 152 bytes + 8 padding = 160.
fn inline_only_blob() -> Vec<u8> {
    B::new()
        .u32s([0, 0, 0, 0])
        .occ([0x1, 0, 0, 0, 0, 0, 0, 0])
        .occ([0x1, 0, 0, 0, 0, 0, 0, 0])
        .u32(0x8000_0003)
        .u32(4)
        .zeros(8)
        .done()
}

/// Chunk B with brick N2 1 replaced by the full two-material golden `f2` (72 + 8 padding).
fn full_mixed_blob() -> Vec<u8> {
    let (_, f2) = g_f2();
    B::new()
        .u32s([0, 0, 0, 0])
        .occ([0x3, 0, 0, 0, 0, 0, 0, 0])
        .occ([0x3, 0, 0, 0, 0, 0, 0, 0])
        .u32s([0x8000_0003, 10])
        .u32s([1, 2])
        .bytes(&f2)
        .zeros(8)
        .done()
}

fn blob_err(b: &[u8]) -> BlobError {
    match ChunkNode::decode(b) {
        Ok(_) => panic!("blob decoder accepted an invalid blob"),
        Err(e) => e,
    }
}

#[test]
fn blob_valid_variants_decode() {
    for b in [chunk_b_blob(), odd_blob(), inline_only_blob(), full_mixed_blob()] {
        assert_eq!(ChunkNode::decode(&b).unwrap().blob(), &b[..]);
    }
    // lod is any 4-bit value.
    let b = with_u32(chunk_b_blob(), 0, 15);
    assert_eq!(ChunkNode::decode(&b).unwrap().lod(), 15);
}

// One test per §4 blob rejection rule.

#[test]
fn reject_blob_full_bit_not_matching_content() {
    // A non-full payload brick with its full bit set.
    let b = with_u32(chunk_b_blob(), 80, 0x3);
    assert_eq!(blob_err(&b), BlobError::FullMaskMismatch { rank: 1 });
    // A full (two-material) payload brick with its full bit clear.
    let b = with_u32(full_mixed_blob(), 80, 0x1);
    assert_eq!(blob_err(&b), BlobError::FullMaskMismatch { rank: 1 });
}

#[test]
fn reject_blob_full_bit_outside_nonempty() {
    let b = with_u32(chunk_b_blob(), 80, 0x5);
    assert_eq!(blob_err(&b), BlobError::FullOutsideNonempty);
}

#[test]
fn reject_blob_inline_material_zero() {
    let b = with_u32(chunk_b_blob(), 144, 0x8000_0000);
    assert_eq!(blob_err(&b), BlobError::InlineZeroMaterial { rank: 0 });
}

#[test]
fn reject_blob_inline_bits_16_to_30() {
    for bit in 16..31 {
        let b = with_u32(chunk_b_blob(), 144, 0x8000_0003 | 1 << bit);
        assert_eq!(blob_err(&b), BlobError::InlineReservedBits { rank: 0 });
    }
}

#[test]
fn reject_blob_inline_for_brick_not_full() {
    // Clear the inline brick's full bit: masks say "not full", the reference says "uniform".
    let b = with_u32(chunk_b_blob(), 80, 0x0);
    assert_eq!(blob_err(&b), BlobError::InlineNotFull { rank: 0 });
}

#[test]
fn reject_blob_payload_for_full_single_material_brick() {
    // A payload holding a full single-material brick (palette-1 full encoding, 8 bytes + 8 pad).
    let b = B::new()
        .u32s([0, 0, 0, 0])
        .occ([0x1, 0, 0, 0, 0, 0, 0, 0])
        .occ([0x1, 0, 0, 0, 0, 0, 0, 0])
        .u32(10)
        .u32(0)
        .zeros(8)
        .u32(0x0000_0801)
        .u16s([7, 0])
        .zeros(8)
        .done();
    assert_eq!(blob_err(&b), BlobError::PayloadForUniformBrick { rank: 0 });
    // The same content as a raw-mode payload (512 × material 7).
    let raw = B::new()
        .u32s([0, 0, 0, 0])
        .occ([0x1, 0, 0, 0, 0, 0, 0, 0])
        .occ([0x1, 0, 0, 0, 0, 0, 0, 0])
        .u32(10)
        .u32(0)
        .zeros(8)
        .u32(0x0000_0D00)
        .u16s([7; 512])
        .zeros(12)
        .done();
    assert_eq!(blob_err(&raw), BlobError::PayloadForUniformBrick { rank: 0 });
}

#[test]
fn reject_blob_payload_offsets_not_contiguous() {
    // A gap of one granule (offset 11, payload moved accordingly).
    let mut gap = chunk_b_blob();
    gap[148..152].copy_from_slice(&11u32.to_le_bytes());
    gap.splice(160..160, [0u8; 16]);
    assert_eq!(blob_err(&gap), BlobError::NonContiguousPayload { rank: 1 });
    // An offset pointing back into the arrays.
    let back = with_u32(chunk_b_blob(), 148, 9);
    assert_eq!(blob_err(&back), BlobError::NonContiguousPayload { rank: 1 });
    // Two payloads in the wrong order: refs [11, 10] for payload bricks 0 and 1.
    let p = mixed_payload();
    let two = B::new()
        .u32s([0, 0, 0, 0])
        .occ([0x3, 0, 0, 0, 0, 0, 0, 0])
        .occ([0; 8])
        .u32s([15, 10])
        .u32s([0, 1])
        .bytes(&p)
        .zeros(4)
        .bytes(&p)
        .zeros(4)
        .done();
    assert_eq!(blob_err(&two), BlobError::NonContiguousPayload { rank: 0 });
}

#[test]
fn reject_blob_reserved_header_bits() {
    for (off, v) in [(0, 1 << 4), (0, 1 << 31), (12, 1)] {
        let b = with_u32(chunk_b_blob(), off, v);
        assert_eq!(blob_err(&b), BlobError::ReservedHeaderBits, "word at {off} = {v:#x}");
    }
}

#[test]
fn reject_blob_nonzero_padding() {
    // brick_id array padding (P = 1: bytes 152..160).
    let mut b = odd_blob();
    b[155] = 1;
    assert_eq!(blob_err(&b), BlobError::NonZeroPadding);
    // Payload granule padding (bytes 236..240 of chunk B's blob).
    let mut b = chunk_b_blob();
    b[239] = 1;
    assert_eq!(blob_err(&b), BlobError::NonZeroPadding);
}

#[test]
fn reject_blob_brick_id_invalid_or_repeated() {
    let b = with_u32(chunk_b_blob(), 152, u32::MAX);
    assert_eq!(blob_err(&b), BlobError::InvalidBrickId { rank: 0 });
    let b = with_u32(chunk_b_blob(), 156, 512);
    assert_eq!(blob_err(&b), BlobError::DuplicateBrickId);
}

#[test]
fn reject_blob_all_zero_nonempty_mask() {
    let b = B::new().u32s([0, 0, 0, 0]).occ([0; 8]).occ([0; 8]).done();
    assert_eq!(blob_err(&b), BlobError::EmptyNode);
}

#[test]
fn reject_blob_nonzero_brick_ref_base() {
    let b = with_u32(chunk_b_blob(), 4, 16);
    assert_eq!(blob_err(&b), BlobError::NonZeroBrickRefBase);
}

#[test]
fn reject_blob_trailing_bytes() {
    // After the last payload's granule.
    for extra in [1usize, 16] {
        let mut b = chunk_b_blob();
        b.extend(std::iter::repeat_n(0u8, extra));
        assert_eq!(blob_err(&b), BlobError::TrailingBytes, "{extra} extra bytes after a payload");
    }
    // After the brick_id padding when there is no payload.
    let mut b = inline_only_blob();
    b.extend_from_slice(&[0; 16]);
    assert_eq!(blob_err(&b), BlobError::TrailingBytes);
}

#[test]
fn reject_blob_truncated_and_bad_payload() {
    let b = chunk_b_blob();
    for cut in [0, 15, 143, 150, 159, 170, 236] {
        assert_eq!(blob_err(&b[..cut]), BlobError::Truncated, "cut at {cut}");
    }
    // A payload failing §3 (width code 6).
    let bad = with_u32(chunk_b_blob(), 160, 0x0000_0602);
    assert_eq!(blob_err(&bad), BlobError::Brick { rank: 1, error: BrickDecodeError::InvalidWidthCode(6) });
    // A payload failing §3 after the header (palette not ascending: [9, 5]).
    let bad = with_u32(chunk_b_blob(), 228, 0x0005_0009);
    assert_eq!(blob_err(&bad), BlobError::Brick { rank: 1, error: BrickDecodeError::PaletteNotAscending });
}

/// The hand-written §8 stream of the two-chunk world.
fn golden_stream() -> Vec<u8> {
    // Chunk A: lod 0; x, y, z = 0; both masks all ones (8 words each); 512 × (0x01, 7u16).
    let mut a = B::new().u8(0).i32(0).i32(0).i32(0).occ([u64::MAX; 8]).occ([u64::MAX; 8]);
    for _ in 0..512 {
        a = a.u8(0x01).u16(7);
    }
    // Chunk B: lod 0; x = 1, y = z = 0; nonempty word 0 = 0b11; full word 0 = 0b01; brick rank 0
    // uniform 3: (0x01, 3u16); brick rank 1 mixed: (0x02, 76u32, payload).
    a.u8(0)
        .i32(1)
        .i32(0)
        .i32(0)
        .occ([0x3, 0, 0, 0, 0, 0, 0, 0])
        .occ([0x1, 0, 0, 0, 0, 0, 0, 0])
        .u8(0x01)
        .u16(3)
        .u8(0x02)
        .u32(76)
        .bytes(&mixed_payload())
        .done()
}

/// The pinned seed-0 XXH64 digest of `golden_stream()` (1,902 bytes). It was computed once from
/// the implementation and cross-checked against an independent XXH64 implementation, the Python
/// `xxhash` package 4.1.0 (`xxhash.xxh64(stream, seed=0)`) over the same stream rebuilt with
/// Python's `struct` from §8: 13997254766972078598 = 0xC240_3D0C_C803_8A06.
const GOLDEN_DIGEST: u64 = 0xC240_3D0C_C803_8A06;

#[test]
fn content_hash_golden_two_chunk_world() {
    let w = two_chunk_world();
    let s = golden_stream();
    assert_eq!(s.len(), (13 + 128 + 512 * 3) + (13 + 128 + 3 + 1 + 4 + 76));
    assert_eq!(w.content_hash_stream(), s, "logical stream equals the hand-written bytes");
    let mut h = StableHasher::new();
    h.write(&s);
    assert_eq!(h.finish(), vx_core::xxh64(&s, 0));
    assert_eq!(w.content_hash(), vx_core::xxh64(&s, 0));
    assert_eq!(w.content_hash(), GOLDEN_DIGEST, "pinned digest");
}

/// A Uniform chunk hashes exactly like a Node of 512 uniform bricks of its material: turn chunk
/// A into a Node with the same content (change a voxel, then restore it in a second apply; edits
/// never create Uniform entries).
#[test]
fn content_hash_uniform_equals_expanded_node() {
    let mut w = two_chunk_world();
    let a = ChunkKey::lod0(0, 0, 0);
    let one = Shape::voxel_box(IVec3::new(5, 6, 7), IVec3::new(6, 7, 8)).unwrap();
    w.apply(1, &[EditOp::fill(one, 8, MatFilter::Any).unwrap()]);
    assert_eq!(w.chunk_entry(a).unwrap().kind(), EntryKind::Node);
    w.apply(2, &[EditOp::fill(one, 7, MatFilter::Only(MatSet::new([8]))).unwrap()]);
    assert_eq!(w.chunk_entry(a).unwrap().kind(), EntryKind::Node, "edits never create Uniform");
    let n = w.chunk_node(a).unwrap();
    assert_eq!(n.masks().nonempty, [u64::MAX; 8]);
    assert_eq!(n.masks().full, [u64::MAX; 8]);
    assert!(n.brick_refs().iter().all(|&r| r == 0x8000_0007));
    assert_eq!(w.content_hash_stream(), golden_stream());
    assert_eq!(w.content_hash(), two_chunk_world().content_hash());
}

/// Different histories that reach the same content hash alike (and like a fresh build).
#[test]
fn content_hash_history_independent() {
    let e = Extent::from_chunks(IVec3::new(-1, 0, -1), [2, 1, 2]).unwrap();
    let src =
        |p: IVec3| -> u16 { if p.y < 10 + (p.x.rem_euclid(5)) { 1 + (p.z.rem_euclid(3)) as u16 } else { 0 } };
    let base = VoxelWorld::build(e, &src).unwrap();
    let s = Shape::sphere(vx_core::I64Vec3::new(5 * 256, 12 * 256, 3 * 256), 20 * 256).unwrap();
    let cap = Shape::capsule(
        vx_core::I64Vec3::new(-40 * 256, 4 * 256, -30 * 256),
        vx_core::I64Vec3::new(30 * 256 + 77, 9 * 256, 20 * 256),
        6 * 256,
    )
    .unwrap();
    // History 1: one apply.
    let mut h1 = base.clone();
    h1.apply(1, &[EditOp::fill(s, 5, MatFilter::Any).unwrap(), EditOp::carve(cap, MatFilter::Any)]);
    // History 2: several applies in a different op order, through an intermediate material.
    let mut h2 = base.clone();
    h2.apply(1, &[EditOp::carve(cap, MatFilter::Any)]);
    h2.apply(2, &[EditOp::fill(s, 6, MatFilter::Any).unwrap()]);
    h2.apply(3, &[EditOp::carve(cap, MatFilter::Only(MatSet::new([6])))]);
    h2.apply(4, &[EditOp::fill(s, 5, MatFilter::Only(MatSet::new([6]))).unwrap()]);
    // History 3: carve everything and rebuild by voxel fills of the end content.
    let mut h3 = base.clone();
    let all = Shape::voxel_box(IVec3::new(-64, 0, -64), IVec3::new(64, 64, 64)).unwrap();
    h3.apply(1, &[EditOp::carve(all, MatFilter::Any)]);
    assert_eq!(h3.nonempty_chunks().count(), 0);
    let mut fills = Vec::new();
    for z in -64..64 {
        for y in 0..64 {
            for x in -64..64 {
                let p = IVec3::new(x, y, z);
                let m = vx_voxel::VoxelQuery::material(&h1, p);
                if m != 0 {
                    fills.push(
                        EditOp::fill(Shape::voxel_box(p, p + IVec3::ONE).unwrap(), m, MatFilter::Any)
                            .unwrap(),
                    );
                }
            }
        }
    }
    h3.apply(2, &fills);
    let fresh = VoxelWorld::build(e, &|p: IVec3| vx_voxel::VoxelQuery::material(&h1, p)).unwrap();
    for (name, w) in [("h2", &h2), ("h3", &h3), ("fresh", &fresh)] {
        assert_eq!(w.content_hash_stream(), h1.content_hash_stream(), "{name}");
        assert_eq!(w.content_hash(), h1.content_hash(), "{name}");
    }
    assert_ne!(h1.content_hash(), base.content_hash());
}
