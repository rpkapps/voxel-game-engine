//! Unit tests for the DEFLATE compressor and decompressor.

use super::*;
use crate::Error;

fn hex(s: &str) -> Vec<u8> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
}

struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 11
    }
}

/// Test corpora with very different statistics.
fn corpora() -> Vec<(&'static str, Vec<u8>)> {
    let mut r = Lcg(42);
    let mut v = vec![
        ("empty", vec![]),
        ("one byte", vec![0x5A]),
        ("two bytes", vec![1, 2]),
        ("three equal", vec![9, 9, 9]),
        ("zeros 300k", vec![0u8; 300_000]),
        ("random 70k", (0..70_000).map(|_| r.next() as u8).collect()),
    ];
    let text: Vec<u8> =
        b"the quick brown fox jumps over the lazy dog; pack my box with five dozen liquor jugs. "
            .iter()
            .cycle()
            .take(100_000)
            .copied()
            .collect();
    v.push(("text 100k", text));
    for period in [1usize, 2, 3, 4, 7, 300] {
        let pat: Vec<u8> = (0..period).map(|_| r.next() as u8).collect();
        v.push(("periodic", pat.iter().cycle().take(50_000).copied().collect()));
    }
    // Image-like: smooth gradient with small noise, typical of filtered scanlines.
    let img: Vec<u8> = (0..200_000).map(|i| ((i % 640) / 3 + (r.next() % 3) as usize) as u8).collect();
    v.push(("gradient", img));
    // Mixed: random runs and repeats at distances up to and beyond the window.
    let mut mixed = Vec::new();
    while mixed.len() < 150_000 {
        match r.next() % 4 {
            0 => mixed.extend((0..r.next() % 500).map(|_| r.next() as u8)),
            1 if mixed.len() > 10 => {
                let d = 1 + (r.next() as usize % mixed.len().min(40_000));
                let l = 3 + (r.next() as usize % 400);
                for _ in 0..l {
                    let b = mixed[mixed.len() - d];
                    mixed.push(b);
                }
            }
            2 => mixed.extend(std::iter::repeat_n(r.next() as u8, (r.next() % 1000) as usize)),
            _ => mixed.extend_from_slice(b"abcabcabd"),
        }
    }
    v.push(("mixed", mixed));
    v
}

#[test]
fn round_trip_all_levels() {
    for (name, data) in corpora() {
        for level in 0..=9u8 {
            let c = compress(&data, level);
            let d = decompress(&c, usize::MAX).unwrap_or_else(|e| panic!("{name} level {level}: {e}"));
            assert_eq!(d.data, data, "{name} level {level}");
            assert_eq!(d.consumed, c.len(), "{name} level {level}");
            // Never much larger than stored: a block holds at least 16384 input bytes (one per
            // symbol) unless it is the last, and a stored block costs at most 5 header bytes per
            // 65535 bytes, plus the final padding.
            let bound = data.len() + 5 * (data.len().div_ceil(16_384).max(1) + data.len() / 65_535) + 8;
            assert!(c.len() <= bound, "{name} level {level}: {} > {bound}", c.len());
        }
    }
}

#[test]
fn round_trip_rle_and_huffman_only() {
    for (name, data) in corpora() {
        for strategy in [Strategy::Rle, Strategy::HuffmanOnly] {
            for level in [0u8, 1, 9] {
                let c = compress_with(&data, level, strategy);
                let d = decompress(&c, usize::MAX).unwrap_or_else(|e| panic!("{name} {strategy:?}: {e}"));
                assert_eq!(d.data, data, "{name} {strategy:?} level {level}");
                assert_eq!(d.consumed, c.len());
            }
            // Level 0 is stored for every strategy; other levels do not matter.
            assert_eq!(compress_with(&data, 0, strategy), compress(&data, 0));
            assert_eq!(compress_with(&data, 1, strategy), compress_with(&data, 9, strategy));
        }
    }
    // RLE turns a long run into distance-1 matches: far smaller than Huffman-only.
    let run = vec![5u8; 100_000];
    assert!(
        compress_with(&run, 6, Strategy::Rle).len() * 20
            < compress_with(&run, 6, Strategy::HuffmanOnly).len()
    );
}

#[test]
fn compression_is_deterministic_and_levels_clamp() {
    let data: Vec<u8> = corpora().into_iter().flat_map(|(_, d)| d).take(300_000).collect();
    assert_eq!(compress(&data, 6), compress(&data, 6));
    assert_eq!(compress(&data, 9), compress(&data, 200));
}

#[test]
fn higher_levels_compress_text_better() {
    let (_, text) = corpora().into_iter().find(|(n, _)| *n == "mixed").unwrap();
    let l1 = compress(&text, 1).len();
    let l6 = compress(&text, 6).len();
    let l9 = compress(&text, 9).len();
    let l0 = compress(&text, 0).len();
    assert!(l9 <= l6 && l6 <= l1 && l1 < l0, "l0 {l0} l1 {l1} l6 {l6} l9 {l9}");
}

#[test]
fn empty_input_matches_zlib_encoding() {
    // zlib emits a single final fixed-Huffman block holding only end-of-block: 03 00.
    assert_eq!(compress(&[], 6), vec![0x03, 0x00]);
    assert_eq!(compress(&[], 0), vec![0x01, 0x00, 0x00, 0xFF, 0xFF]);
}

#[test]
fn segment_reset_round_trip() {
    for (name, data) in corpora() {
        for level in [1u8, 4, 6, 9] {
            let c = compress_with_segment(&data, level, 1 << 15);
            assert_eq!(decompress(&c, usize::MAX).unwrap().data, data, "{name} level {level}");
            let c = compress_with_segment(&data, level, 100_000);
            assert_eq!(decompress(&c, usize::MAX).unwrap().data, data, "{name} level {level}");
        }
    }
}

#[test]
fn decodes_streams_from_zlib() {
    // Produced by Python's zlib (raw deflate, wbits = -15).
    let fixed = hex("f348cdc9c9d751f040a1caf38b72521401");
    assert_eq!(decompress(&fixed, usize::MAX).unwrap().data, b"Hello, Hello, Hello, world!");
    let stored = hex("010800f7ff6162636465666768");
    assert_eq!(decompress(&stored, usize::MAX).unwrap().data, b"abcdefgh");
    let dynamic = hex(concat!(
        "ed8fd16d03310c4357e1004126c96f07506d21206059174b2e327e74bd2d8afe4910f9283e7ca981476c43f7e1",
        "0bc18498e60dcd67684bcdbd209d07a3713ea183750ced658072877947aa1d65e66cecec7b267662c877e1a179",
        "a11526cf2990c1d7963bbe123a69c586f11c7e6a15bbe1b519981eb97687be7535a6247d628f21d6fc229f2206",
        "cfa45f248f1243a51eb7fac9af021595f7c77fcd3f54f303"
    ));
    let text: &[u8] = b"Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do eiusmod tempor incididunt ut labore et dolore magna aliqua. Ut enim ad minim veniam, quis nostrud exercitation ullamco laboris nisi ut aliquip ex ea commodo consequat.";
    let d = decompress(&dynamic, usize::MAX).unwrap();
    assert_eq!(d.data, text.repeat(3));
    assert_eq!(d.consumed, dynamic.len());
}

#[test]
fn trailing_bytes_are_reported_not_consumed() {
    let mut c = compress(b"hello hello hello", 6);
    let n = c.len();
    c.extend_from_slice(b"TRAILER");
    let d = decompress(&c, usize::MAX).unwrap();
    assert_eq!(d.data, b"hello hello hello");
    assert_eq!(d.consumed, n);
}

#[test]
fn output_limit() {
    let data = vec![7u8; 10_000];
    for level in [0u8, 1, 6] {
        let c = compress(&data, level);
        assert_eq!(decompress(&c, 10_000).unwrap().data, data);
        assert!(matches!(decompress(&c, 9_999), Err(Error::LimitExceeded(_))), "level {level}");
        assert!(matches!(decompress(&c, 0), Err(Error::LimitExceeded(_))));
    }
}

#[test]
fn decompress_into_does_not_reference_existing_output() {
    // Fixed block: match length 3 distance 3 as the very first symbol.
    let mut w = TestBits::default();
    w.bits(1, 1);
    w.bits(1, 2);
    w.code(0b0000001, 7); // length code 257 (length 3)
    w.code(0b00010, 5); // distance code 2 (distance 3)
    w.code(0, 7); // end of block
    let mut out = b"abc".to_vec();
    let r = decompress_into(&w.finish(), &mut out, usize::MAX, 0);
    assert_eq!(r, Err(Error::Deflate("distance too far back")));
}

/// Bit writer for hand-crafted streams.
#[derive(Default)]
struct TestBits {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl TestBits {
    /// Writes `v` LSB-first (header fields, extra bits).
    fn bits(&mut self, v: u32, n: u32) {
        self.acc |= u64::from(v) << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    /// Writes a Huffman code given MSB-first.
    fn code(&mut self, code: u32, len: u32) {
        for i in (0..len).rev() {
            self.bits((code >> i) & 1, 1);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push(self.acc as u8);
        }
        self.out
    }
}

fn err(stream: &[u8]) -> Error {
    match decompress(stream, usize::MAX) {
        Ok(d) => panic!("stream unexpectedly decoded to {} bytes", d.data.len()),
        Err(e) => e,
    }
}

#[test]
fn rejects_malformed_streams() {
    // Empty input and block type 3.
    assert!(matches!(err(&[]), Error::UnexpectedEof(_)));
    assert_eq!(err(&[0x07]), Error::Deflate("invalid block type 3"));
    // Stored: LEN/NLEN mismatch, truncated data.
    assert!(matches!(err(&[0x01, 0x05, 0x00, 0x00, 0x00]), Error::Deflate(_)));
    assert!(matches!(err(&[0x01, 0x05, 0x00, 0xFA, 0xFF, b'a', b'b']), Error::UnexpectedEof(_)));
    // Non-final block with nothing after it.
    assert!(matches!(err(&[0x00, 0x00, 0x00, 0xFF, 0xFF]), Error::UnexpectedEof(_)));

    // Fixed block: distance too far back.
    let mut w = TestBits::default();
    w.bits(1, 1);
    w.bits(1, 2);
    w.code(0x30 + u32::from(b'a'), 8); // literal 'a'
    w.code(0b0000001, 7); // length 3
    w.code(0b00001, 5); // distance 2
    w.code(0, 7);
    assert_eq!(err(&w.finish()), Error::Deflate("distance too far back"));

    // Fixed block: literal/length symbol 286.
    let mut w = TestBits::default();
    w.bits(1, 1);
    w.bits(1, 2);
    w.code(0b11000110, 8);
    assert_eq!(err(&w.finish()), Error::Deflate("invalid literal/length code"));

    // Fixed block: distance symbol 30.
    let mut w = TestBits::default();
    w.bits(1, 1);
    w.bits(1, 2);
    w.code(0x30 + u32::from(b'a'), 8);
    w.code(0b0000001, 7);
    w.code(0b11110, 5);
    assert_eq!(err(&w.finish()), Error::Deflate("invalid distance code"));

    // Dynamic: HLIT = 287.
    let mut w = TestBits::default();
    w.bits(1, 1);
    w.bits(2, 2);
    w.bits(30, 5);
    w.bits(0, 5);
    w.bits(0, 4);
    w.bits(0, 16);
    assert_eq!(err(&w.finish()), Error::Deflate("too many length or distance symbols"));

    // Dynamic: HDIST = 31.
    let mut w = TestBits::default();
    w.bits(1, 1);
    w.bits(2, 2);
    w.bits(0, 5);
    w.bits(30, 5);
    w.bits(0, 4);
    w.bits(0, 16);
    assert_eq!(err(&w.finish()), Error::Deflate("too many length or distance symbols"));

    // Dynamic: over-subscribed code-length code (four 1-bit codes).
    let mut w = TestBits::default();
    w.bits(1, 1);
    w.bits(2, 2);
    w.bits(0, 5);
    w.bits(0, 5);
    w.bits(0, 4);
    for _ in 0..4 {
        w.bits(1, 3);
    }
    w.bits(0, 16);
    assert_eq!(err(&w.finish()), Error::Deflate("over-subscribed code-length code"));

    // Dynamic: incomplete code-length code (a single 1-bit code is not allowed here).
    let mut w = TestBits::default();
    w.bits(1, 1);
    w.bits(2, 2);
    w.bits(0, 5);
    w.bits(0, 5);
    w.bits(0, 4);
    w.bits(1, 3);
    w.bits(0, 3);
    w.bits(0, 3);
    w.bits(0, 3);
    w.bits(0, 16);
    assert_eq!(err(&w.finish()), Error::Deflate("incomplete code-length code"));
}

/// Writes a dynamic header whose code-length code gives symbols 16, 17, 18 and 0..=15 codes we
/// control: code-length alphabet with lengths 2 for {0, 8, 16, 18} (complete, 4 codes).
fn dyn_header(w: &mut TestBits, hlit: u32, hdist: u32) {
    w.bits(1, 1);
    w.bits(2, 2);
    w.bits(hlit - 257, 5);
    w.bits(hdist - 1, 5);
    w.bits(15, 4); // all 19 code-length code lengths follow
    for &s in &CL_ORDER {
        w.bits(if matches!(s, 0 | 8 | 16 | 18) { 2 } else { 0 }, 3);
    }
}
// Canonical 2-bit codes in symbol order 0, 8, 16, 18 -> 00, 01, 10, 11.
const CL0: u32 = 0b00;
const CL8: u32 = 0b01;
const CL16: u32 = 0b10;
const CL18: u32 = 0b11;

#[test]
fn rejects_malformed_dynamic_code_lengths() {
    // Repeat code 16 as the first symbol.
    let mut w = TestBits::default();
    dyn_header(&mut w, 257, 1);
    w.code(CL16, 2);
    w.bits(0, 2);
    assert_eq!(err(&w.finish()), Error::Deflate("repeat code with no previous length"));

    // Repeat overflowing HLIT + HDIST: 257 + 1 = 258 lengths, 18 (138 zeros) twice = 276.
    let mut w = TestBits::default();
    dyn_header(&mut w, 257, 1);
    w.code(CL18, 2);
    w.bits(127, 7);
    w.code(CL18, 2);
    w.bits(127, 7);
    assert_eq!(err(&w.finish()), Error::Deflate("code-length repeat overflows the code lengths"));

    // Missing end-of-block: all 258 lengths zero (138 + 120 zeros).
    let mut w = TestBits::default();
    dyn_header(&mut w, 257, 1);
    w.code(CL18, 2);
    w.bits(127, 7);
    w.code(CL18, 2);
    w.bits(120 - 11, 7);
    assert_eq!(err(&w.finish()), Error::Deflate("missing end-of-block code"));

    // Over-subscribed literal/length code: 257 lengths of 8 (2^8 = 256 codes available).
    let mut w = TestBits::default();
    dyn_header(&mut w, 257, 1);
    w.code(CL8, 2);
    for _ in 0..(256 / 6) {
        w.code(CL16, 2);
        w.bits(3, 2); // 6 repeats
    }
    // 1 + 42 * 6 = 253 so far; 4 more eights.
    for _ in 0..4 {
        w.code(CL8, 2);
    }
    w.code(CL0, 2); // the single distance length
    assert_eq!(err(&w.finish()), Error::Deflate("over-subscribed literal/length code"));

    // Incomplete literal/length code: only symbol 256 with length 8.
    let mut w = TestBits::default();
    dyn_header(&mut w, 257, 1);
    w.code(CL18, 2);
    w.bits(127, 7); // 138 zeros
    w.code(CL18, 2);
    w.bits(118 - 11, 7); // 118 zeros -> 256 so far
    w.code(CL8, 2); // symbol 256: length 8
    w.code(CL0, 2); // distance: none
    assert_eq!(err(&w.finish()), Error::Deflate("incomplete literal/length code"));
}

#[test]
fn accepts_single_one_bit_codes_like_zlib() {
    // Literal/length code with only end-of-block (1 bit) and no distance codes: an empty block.
    // zlib accepts this (incomplete codes are allowed when the only code has length 1).
    let mut w = TestBits::default();
    // Code-length alphabet: symbols 0 and 1 with length 1 (complete).
    w.bits(1, 1);
    w.bits(2, 2);
    w.bits(0, 5); // HLIT 257
    w.bits(0, 5); // HDIST 1
    w.bits(14, 4); // 18 code-length code lengths (up to symbol 1 in CL_ORDER)
    for &s in &CL_ORDER[..18] {
        w.bits(if s == 0 || s == 1 { 1 } else { 0 }, 3);
    }
    // 256 zeros (code 0) then a 1 (code 1) for symbol 256, then distance length 0.
    for _ in 0..256 {
        w.code(0, 1);
    }
    w.code(1, 1);
    w.code(0, 1);
    // Data: end-of-block is the single 1-bit code "0".
    w.code(0, 1);
    let s = w.finish();
    let d = decompress(&s, usize::MAX).unwrap();
    assert!(d.data.is_empty());
    assert_eq!(d.consumed, s.len());
}

#[test]
fn truncation_anywhere_is_an_error() {
    for (name, data) in corpora().into_iter().filter(|(_, d)| !d.is_empty() && d.len() < 120_000) {
        for level in [0u8, 1, 6] {
            let c = compress(&data, level);
            let step = (c.len() / 200).max(1);
            for cut in (0..c.len()).step_by(step) {
                let r = decompress(&c[..cut], usize::MAX);
                assert!(r.is_err(), "{name} level {level} cut {cut}/{}", c.len());
            }
        }
    }
}

#[test]
fn output_buffer_never_allocates_past_the_limit() {
    // Regression: the output used to grow by `Vec`'s doubling, so a 600 000-byte limit could
    // allocate a 1 060 864-byte buffer (1.77x) and hostile input could make any limit cost up to
    // twice its size in memory.
    let mut r = Lcg(9);
    let corpora: [(Vec<u8>, u8); 3] = [
        (vec![7u8; 600_000], 6),
        ((0..600_000u32).map(|i| (i % 251) as u8).collect(), 0),
        ((0..300_000).map(|_| (r.next() % 7) as u8).collect(), 1),
    ];
    for (data, level) in &corpora {
        let c = compress(data, *level);
        let n = data.len();
        for limit in [n, n + 1, n * 3 / 2] {
            let d = decompress(&c, limit).unwrap();
            assert_eq!(&d.data, data);
            assert!(
                d.data.capacity() <= limit,
                "level {level} limit {limit}: capacity {}",
                d.data.capacity()
            );
        }
        // Appending: the limit counts from the existing length.
        let mut out = vec![1u8; 1000];
        decompress_into(&c, &mut out, n, 0).unwrap();
        assert_eq!(&out[1000..], &data[..]);
        assert!(out.capacity() <= 1000 + n, "capacity {}", out.capacity());
        // Over the limit: an error, and still no allocation past the limit.
        let mut out = Vec::new();
        assert!(matches!(decompress_into(&c, &mut out, n / 2, 0), Err(Error::LimitExceeded(_))));
        assert!(out.capacity() <= n / 2, "capacity {}", out.capacity());
    }
}
