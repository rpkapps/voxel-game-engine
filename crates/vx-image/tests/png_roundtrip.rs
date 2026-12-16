//! PNG encode/decode round trips over every colour type, bit depth, interlace mode and filter
//! strategy, plus behaviour tests for expansion helpers, limits and malformed input.

mod common;

use common::Rng;
use vx_image::deflate::Strategy;
use vx_image::png::{
    self, ColorType, DecodeOptions, EncodeOptions, FilterStrategy, FilterType, PngImage, Transparency,
};
use vx_image::{Error, Samples};

const ALL_COLORS: [ColorType; 5] =
    [ColorType::Gray, ColorType::Rgb, ColorType::Indexed, ColorType::GrayAlpha, ColorType::Rgba];

fn strategies() -> Vec<FilterStrategy> {
    let mut v = vec![FilterStrategy::Adaptive];
    v.extend(FilterType::ALL.iter().map(|&f| FilterStrategy::Fixed(f)));
    v
}

/// A random valid image. `smooth` gives gradient content (so filters and matches matter).
fn random_image(
    rng: &mut Rng,
    w: u32,
    h: u32,
    color: ColorType,
    depth: u8,
    interlaced: bool,
    smooth: bool,
) -> PngImage {
    let n = w as usize * h as usize * color.channels();
    let max = (1u32 << depth) - 1;
    let palette: Vec<[u8; 3]> = if color == ColorType::Indexed {
        let entries = 1 + rng.below(u64::from(max.min(255)) + 1) as usize;
        (0..entries).map(|_| [rng.byte(), rng.byte(), rng.byte()]).collect()
    } else if color == ColorType::Rgb && rng.below(4) == 0 {
        vec![[1, 2, 3]; 1 + rng.below(256) as usize]
    } else {
        Vec::new()
    };
    let value = |rng: &mut Rng, i: usize| -> u32 {
        if color == ColorType::Indexed {
            rng.below(palette.len() as u64) as u32
        } else if smooth {
            let (x, y) = ((i / color.channels()) % w as usize, (i / color.channels()) / w as usize);
            ((x * 7 + y * 3 + i % color.channels() * 40) as u32 * (max / 255).max(1) + rng.below(2) as u32)
                & max
        } else {
            (rng.next_u64() as u32) & max
        }
    };
    let samples = if depth == 16 {
        Samples::U16((0..n).map(|i| value(rng, i) as u16).collect())
    } else {
        Samples::U8((0..n).map(|i| value(rng, i) as u8).collect())
    };
    let transparency = match color {
        ColorType::Gray if rng.below(2) == 0 => {
            Some(Transparency::Gray((rng.next_u64() as u32 & max) as u16))
        }
        ColorType::Rgb if rng.below(2) == 0 => {
            let mut c = [0u16; 3];
            for v in &mut c {
                *v = (rng.next_u64() as u32 & max) as u16;
            }
            Some(Transparency::Rgb(c))
        }
        ColorType::Indexed if rng.below(2) == 0 => {
            let k = 1 + rng.below(palette.len() as u64) as usize;
            Some(Transparency::Palette(rng.bytes(k)))
        }
        _ => None,
    };
    PngImage {
        width: w,
        height: h,
        color_type: color,
        bit_depth: depth,
        interlaced,
        palette,
        transparency,
        samples,
    }
}

#[test]
fn round_trip_every_format() {
    let mut rng = Rng(1);
    let sizes = [(1u32, 1u32), (2, 1), (1, 2), (3, 3), (8, 8), (9, 7), (13, 17), (31, 2), (2, 31), (64, 40)];
    let mut count = 0;
    for color in ALL_COLORS {
        for &depth in color.allowed_bit_depths() {
            for interlaced in [false, true] {
                for (k, &(w, h)) in sizes.iter().enumerate() {
                    let smooth = k % 2 == 1;
                    let img = random_image(&mut rng, w, h, color, depth, interlaced, smooth);
                    img.validate().expect("generator makes valid images");
                    for (si, strategy) in strategies().into_iter().enumerate() {
                        let level = [0u8, 1, 4, 6, 9][(k + si) % 5];
                        let zs = [Strategy::Default, Strategy::Rle, Strategy::HuffmanOnly][(k + si) % 3];
                        let opts = EncodeOptions { level, strategy: zs, filter: strategy };
                        let enc = png::encode(&img, &opts).unwrap();
                        let dec =
                            png::decode(&enc).unwrap_or_else(|e| panic!("{color:?} {depth} {w}x{h}: {e}"));
                        assert_eq!(
                            dec, img,
                            "{color:?} depth {depth} {w}x{h} interlaced {interlaced} {strategy:?}"
                        );
                        count += 1;
                    }
                }
            }
        }
    }
    assert_eq!(count, 15 * 2 * sizes.len() * 6);
}

#[test]
fn encode8_encode16_round_trip_large() {
    let mut rng = Rng(2);
    for color in [ColorType::Gray, ColorType::GrayAlpha, ColorType::Rgb, ColorType::Rgba] {
        let (w, h) = (301u32, 123u32);
        let n = w as usize * h as usize * color.channels();
        // Half noise, half gradient.
        let data8: Vec<u8> = (0..n)
            .map(|i| if i < n / 2 { rng.byte() } else { ((i / 7) as u8).wrapping_add(rng.below(3) as u8) })
            .collect();
        for (level, strategy) in [
            (0u8, Strategy::Default),
            (1, Strategy::Default),
            (3, Strategy::Default),
            (6, Strategy::Default),
            (9, Strategy::Default),
            (6, Strategy::Rle),
            (6, Strategy::HuffmanOnly),
        ] {
            let opts = EncodeOptions { level, strategy, ..Default::default() };
            let enc = png::encode8(w, h, color, &data8, &opts).unwrap();
            let dec = png::decode(&enc).unwrap();
            assert_eq!((dec.width, dec.height, dec.color_type, dec.bit_depth), (w, h, color, 8));
            assert!(!dec.interlaced && dec.palette.is_empty() && dec.transparency.is_none());
            assert_eq!(dec.samples, Samples::U8(data8.clone()));
        }
        let data16: Vec<u16> =
            (0..n).map(|i| if i % 3 == 0 { rng.next_u64() as u16 } else { (i * 97) as u16 }).collect();
        let enc = png::encode16(w, h, color, &data16, &EncodeOptions::default()).unwrap();
        let dec = png::decode(&enc).unwrap();
        assert_eq!(dec.bit_depth, 16);
        assert_eq!(dec.samples, Samples::U16(data16));
    }
}

#[test]
fn encoding_is_deterministic() {
    let mut rng = Rng(3);
    let img = random_image(&mut rng, 100, 60, ColorType::Rgba, 8, false, true);
    let a = png::encode(&img, &EncodeOptions::default()).unwrap();
    let b = png::encode(&img, &EncodeOptions::default()).unwrap();
    assert_eq!(a, b);
}

#[test]
fn encoder_rejects_invalid_input() {
    let o = EncodeOptions::default();
    assert!(matches!(png::encode8(0, 1, ColorType::Rgb, &[], &o), Err(Error::InvalidInput(_))));
    assert!(matches!(png::encode8(2, 2, ColorType::Rgb, &[0; 11], &o), Err(Error::InvalidInput(_))));
    assert!(matches!(png::encode8(1, 1, ColorType::Indexed, &[0], &o), Err(Error::InvalidInput(_))));
    assert!(matches!(png::encode16(1 << 31, 1, ColorType::Gray, &[], &o), Err(Error::InvalidInput(_))));
    let mut img = PngImage {
        width: 2,
        height: 1,
        color_type: ColorType::Indexed,
        bit_depth: 1,
        interlaced: false,
        palette: vec![[0, 0, 0], [255, 255, 255]],
        transparency: None,
        samples: Samples::U8(vec![0, 1]),
    };
    assert!(png::encode(&img, &o).is_ok());
    img.palette.push([1, 1, 1]); // 3 entries cannot be indexed by 1 bit
    assert!(png::encode(&img, &o).is_err());
    img.palette.pop();
    img.samples = Samples::U8(vec![0, 2]); // exceeds bit depth
    assert!(png::encode(&img, &o).is_err());
    img.samples = Samples::U8(vec![0, 1]);
    img.transparency = Some(Transparency::Palette(vec![0, 0, 0]));
    assert!(png::encode(&img, &o).is_err());
    img.transparency = Some(Transparency::Gray(0));
    assert!(png::encode(&img, &o).is_err());
    img.transparency = None;
    img.bit_depth = 16;
    assert!(png::encode(&img, &o).is_err());
    img.bit_depth = 3;
    assert!(png::encode(&img, &o).is_err());
}

#[test]
fn rgba_expansion_hand_computed() {
    // 2-bit greyscale with a tRNS key on value 2.
    let img = PngImage {
        width: 4,
        height: 1,
        color_type: ColorType::Gray,
        bit_depth: 2,
        interlaced: false,
        palette: vec![],
        transparency: Some(Transparency::Gray(2)),
        samples: Samples::U8(vec![0, 1, 2, 3]),
    };
    assert_eq!(
        img.to_rgba8().unwrap(),
        [0, 0, 0, 255, 85, 85, 85, 255, 170, 170, 170, 0, 255, 255, 255, 255]
    );
    assert_eq!(
        img.to_rgba16().unwrap(),
        [0, 0, 0, 65535, 21845, 21845, 21845, 65535, 43690, 43690, 43690, 0, 65535, 65535, 65535, 65535]
    );
    // Indexed with partial palette alpha.
    let img = PngImage {
        width: 3,
        height: 1,
        color_type: ColorType::Indexed,
        bit_depth: 8,
        interlaced: false,
        palette: vec![[10, 20, 30], [40, 50, 60], [70, 80, 90]],
        transparency: Some(Transparency::Palette(vec![0, 128])),
        samples: Samples::U8(vec![2, 1, 0]),
    };
    assert_eq!(img.to_rgba8().unwrap(), [70, 80, 90, 255, 40, 50, 60, 128, 10, 20, 30, 0]);
    assert_eq!(img.to_rgba16().unwrap()[..4], [70 * 257, 80 * 257, 90 * 257, 65535]);
    // 16-bit RGB to 8 bits rounds to nearest; RGB key compares raw 16-bit values.
    let img = PngImage {
        width: 2,
        height: 1,
        color_type: ColorType::Rgb,
        bit_depth: 16,
        interlaced: false,
        palette: vec![],
        transparency: Some(Transparency::Rgb([1, 2, 3])),
        samples: Samples::U16(vec![1, 2, 3, 32896, 65535, 128]),
    };
    assert_eq!(img.to_rgba8().unwrap(), [0, 0, 0, 0, 128, 255, 0, 255]);
    // GrayAlpha 8-bit.
    let img = PngImage {
        width: 1,
        height: 1,
        color_type: ColorType::GrayAlpha,
        bit_depth: 8,
        interlaced: false,
        palette: vec![],
        transparency: None,
        samples: Samples::U8(vec![77, 9]),
    };
    assert_eq!(img.to_rgba8().unwrap(), [77, 77, 77, 9]);
    assert_eq!(img.to_rgba16().unwrap(), [77 * 257, 77 * 257, 77 * 257, 9 * 257]);
}

#[test]
fn decode_size_limit_is_checked_before_allocating() {
    // A tiny file claiming 100000 x 100000 RGBA16 (80 GB): rejected by the limit.
    let mut f = png::SIGNATURE.to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&100_000u32.to_be_bytes());
    ihdr.extend_from_slice(&100_000u32.to_be_bytes());
    ihdr.extend_from_slice(&[16, 6, 0, 0, 0]);
    push_chunk(&mut f, b"IHDR", &ihdr);
    push_chunk(&mut f, b"IDAT", &vx_image::zlib::compress(&[0; 100], 6));
    push_chunk(&mut f, b"IEND", &[]);
    assert!(matches!(png::decode(&f), Err(Error::LimitExceeded(_))));
    // A small image is rejected when the limit is set below its size, accepted at its size.
    let enc = png::encode8(10, 10, ColorType::Rgb, &[7; 300], &EncodeOptions::default()).unwrap();
    assert!(matches!(
        png::decode_with(&enc, &DecodeOptions { max_bytes: 299 }),
        Err(Error::LimitExceeded(_))
    ));
    assert!(png::decode_with(&enc, &DecodeOptions { max_bytes: 310 }).is_ok());
}

fn push_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut c = vx_image::crc32::Crc32::new();
    c.update(kind);
    c.update(data);
    out.extend_from_slice(&c.value().to_be_bytes());
}

#[test]
fn chunk_iterator_and_ancillary_chunks() {
    let enc = png::encode8(3, 2, ColorType::Gray, &[1, 2, 3, 4, 5, 6], &EncodeOptions::default()).unwrap();
    let kinds: Vec<[u8; 4]> = png::chunks(&enc).unwrap().map(|c| c.unwrap().kind).collect();
    assert_eq!(kinds, [*b"IHDR", *b"IDAT", *b"IEND"]);
    // Insert ancillary chunks (known and unknown) and trailing garbage after IEND: still decodes.
    let mut f = enc[..8].to_vec();
    let chunks: Vec<_> = png::chunks(&enc).unwrap().map(|c| c.unwrap()).collect();
    push_chunk(&mut f, b"IHDR", chunks[0].data);
    push_chunk(&mut f, b"gAMA", &45455u32.to_be_bytes());
    push_chunk(&mut f, b"zzZz", b"private");
    push_chunk(&mut f, b"IDAT", chunks[1].data);
    push_chunk(&mut f, b"tEXt", b"k\0v");
    push_chunk(&mut f, b"IEND", &[]);
    f.extend_from_slice(b"garbage after IEND");
    let img = png::decode(&f).unwrap();
    assert_eq!(img.samples, Samples::U8(vec![1, 2, 3, 4, 5, 6]));
    // An invalid chunk type byte is an error.
    let mut g = f.clone();
    g[8 + 25 + 4] = b'1'; // type of the chunk after IHDR (8 sig + 25 IHDR chunk + 4 length)
    assert_eq!(png::decode(&g), Err(Error::Png("invalid chunk type")));
}

#[test]
fn many_small_idat_chunks_and_empty_idat() {
    let data: Vec<u8> = (0..(40 * 30 * 3)).map(|i| (i % 251) as u8).collect();
    let enc = png::encode8(40, 30, ColorType::Rgb, &data, &EncodeOptions::default()).unwrap();
    let chunks: Vec<_> = png::chunks(&enc).unwrap().map(|c| c.unwrap()).collect();
    let z = chunks[1].data;
    let mut f = enc[..8].to_vec();
    push_chunk(&mut f, b"IHDR", chunks[0].data);
    push_chunk(&mut f, b"IDAT", &[]);
    for piece in z.chunks(3) {
        push_chunk(&mut f, b"IDAT", piece);
    }
    push_chunk(&mut f, b"IDAT", &[]);
    push_chunk(&mut f, b"IEND", &[]);
    assert_eq!(png::decode(&f).unwrap().samples, Samples::U8(data));
}

/// Builds a non-interlaced PNG by hand (filter None on every row) with the given extra chunks
/// between IHDR and IDAT.
fn handmade_png(
    w: u32,
    h: u32,
    depth: u8,
    color: u8,
    rows: &[Vec<u8>],
    extra: &[(&[u8; 4], Vec<u8>)],
) -> Vec<u8> {
    let mut f = png::SIGNATURE.to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[depth, color, 0, 0, 0]);
    push_chunk(&mut f, b"IHDR", &ihdr);
    for (k, d) in extra {
        push_chunk(&mut f, k, d);
    }
    let raw: Vec<u8> = rows.iter().flat_map(|r| std::iter::once(0u8).chain(r.iter().copied())).collect();
    push_chunk(&mut f, b"IDAT", &vx_image::zlib::compress(&raw, 6));
    push_chunk(&mut f, b"IEND", &[]);
    f
}

#[test]
fn trns_key_bits_above_the_bit_depth_are_masked() {
    // PNG specification, tRNS: "If the image bit depth is less than 16, the least significant
    // bits are used. Encoders should set the other bits to 0, and decoders must mask the other
    // bits to 0 before the value is used." Such files are valid and must decode.
    //
    // 2-bit greyscale, samples 0 1 2 3 (packed 0b00_01_10_11), key 0xFF02 -> 2.
    let f = handmade_png(4, 1, 2, 0, &[vec![0b0001_1011]], &[(b"tRNS", vec![0xFF, 0x02])]);
    let img = png::decode(&f).expect("tRNS key with high bits set must decode");
    assert_eq!(img.transparency, Some(Transparency::Gray(2)));
    assert_eq!(
        img.to_rgba8().unwrap(),
        [0, 0, 0, 255, 85, 85, 85, 255, 170, 170, 170, 0, 255, 255, 255, 255]
    );
    // The decoded image is valid and re-encodes with the masked (spec-conforming) key.
    let re = png::encode(&img, &EncodeOptions::default()).unwrap();
    assert_eq!(png::decode(&re).unwrap(), img);
    // 8-bit truecolour, key (0x0101, 0x0A02, 0xFF03) -> (1, 2, 3).
    let f = handmade_png(
        2,
        1,
        8,
        2,
        &[vec![1, 2, 3, 1, 2, 4]],
        &[(b"tRNS", vec![0x01, 0x01, 0x0A, 0x02, 0xFF, 0x03])],
    );
    let img = png::decode(&f).expect("tRNS key with high bits set must decode");
    assert_eq!(img.transparency, Some(Transparency::Rgb([1, 2, 3])));
    assert_eq!(img.to_rgba8().unwrap(), [1, 2, 3, 0, 1, 2, 4, 255]);
    // 16-bit keys use every bit and are kept as stored.
    let f = handmade_png(1, 1, 16, 0, &[vec![0xAB, 0xCD]], &[(b"tRNS", vec![0xAB, 0xCD])]);
    let img = png::decode(&f).unwrap();
    assert_eq!(img.transparency, Some(Transparency::Gray(0xABCD)));
    assert_eq!(img.to_rgba16().unwrap(), [0xABCD, 0xABCD, 0xABCD, 0]);
}
