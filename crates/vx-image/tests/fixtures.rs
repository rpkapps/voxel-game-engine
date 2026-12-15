//! Decodes the independent fixtures produced by `tests/fixtures/gen_fixtures.py` (Python
//! standard library + the zlib C library) and compares against the expected values recorded in
//! `tests/fixtures/manifest.txt`.

mod common;

use vx_image::crc32::crc32;
use vx_image::png::{self, ColorType};
use vx_image::{Samples, pnm, zlib};

fn samples_crc(s: &Samples) -> u32 {
    let bytes: Vec<u8> = match s {
        Samples::U8(v) => v.iter().flat_map(|&x| u16::from(x).to_le_bytes()).collect(),
        Samples::U16(v) => v.iter().flat_map(|x| x.to_le_bytes()).collect(),
    };
    crc32(&bytes)
}

fn parse_hex(s: &str) -> u32 {
    u32::from_str_radix(s, 16).expect("hex in manifest")
}

#[test]
fn manifest_fixtures_decode_as_expected() {
    let dir = common::fixtures_dir();
    let manifest = std::fs::read_to_string(dir.join("manifest.txt")).expect("manifest.txt");
    let (mut png_ok, mut png_err, mut zl, mut netpbm) = (0, 0, 0, 0);
    for line in manifest.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        let f: Vec<&str> = line.split_whitespace().collect();
        match (f[0], f[2]) {
            ("png", "ok") => {
                let bytes = std::fs::read(dir.join("png").join(format!("{}.png", f[1]))).expect("fixture");
                let img = png::decode(&bytes).unwrap_or_else(|e| panic!("{}: {e}", f[1]));
                let want: Vec<u32> = f[3..9].iter().map(|s| s.parse().expect("number")).collect();
                assert_eq!(img.width, want[0], "{}", f[1]);
                assert_eq!(img.height, want[1], "{}", f[1]);
                assert_eq!(u32::from(img.color_type.code()), want[2], "{}", f[1]);
                assert_eq!(u32::from(img.bit_depth), want[3], "{}", f[1]);
                assert_eq!(u32::from(img.interlaced), want[4], "{}", f[1]);
                assert_eq!(img.samples.len() as u32, want[5], "{}", f[1]);
                assert_eq!(samples_crc(&img.samples), parse_hex(f[9]), "{}: samples", f[1]);
                let rgba8 = img.to_rgba8().expect("valid image");
                assert_eq!(crc32(&rgba8), parse_hex(f[10]), "{}: rgba8", f[1]);
                let rgba16: Vec<u8> =
                    img.to_rgba16().expect("valid image").iter().flat_map(|v| v.to_le_bytes()).collect();
                assert_eq!(crc32(&rgba16), parse_hex(f[11]), "{}: rgba16", f[1]);
                // Decoded images re-encode and decode to the same thing.
                let re = png::encode(&img, &png::EncodeOptions::default()).expect("re-encode");
                assert_eq!(png::decode(&re).expect("decode re-encoded"), img, "{}", f[1]);
                png_ok += 1;
            }
            ("png", "err") => {
                let bytes = std::fs::read(dir.join("png").join(format!("{}.png", f[1]))).expect("fixture");
                let r = png::decode(&bytes);
                assert!(r.is_err(), "{} decoded but must be rejected", f[1]);
                png_err += 1;
            }
            ("zlib", _) => {
                let bytes = std::fs::read(dir.join("zlib").join(format!("{}.z", f[1]))).expect("fixture");
                let out = zlib::decompress(&bytes).unwrap_or_else(|e| panic!("{}: {e}", f[1]));
                assert_eq!(out.len(), f[2].parse::<usize>().expect("length"), "{}", f[1]);
                assert_eq!(crc32(&out), parse_hex(f[3]), "{}", f[1]);
                zl += 1;
            }
            ("pnm", _) => {
                let bytes = std::fs::read(dir.join("pnm").join(f[1])).expect("fixture");
                let img = pnm::decode_pnm(&bytes).unwrap_or_else(|e| panic!("{}: {e}", f[1]));
                let want: Vec<u32> = f[2..6].iter().map(|s| s.parse().expect("number")).collect();
                assert_eq!(
                    (img.width, img.height, u32::from(img.channels), u32::from(img.maxval)),
                    (want[0], want[1], want[2], want[3]),
                    "{}",
                    f[1]
                );
                assert_eq!(samples_crc(&img.samples), parse_hex(f[6]), "{}", f[1]);
                // Our encoder's output decodes to the same image.
                assert_eq!(pnm::decode_pnm(&pnm::encode_pnm(&img).unwrap()).unwrap(), img);
                netpbm += 1;
            }
            ("pfm", _) => {
                let bytes = std::fs::read(dir.join("pnm").join(f[1])).expect("fixture");
                let img = pnm::decode_pfm(&bytes).unwrap_or_else(|e| panic!("{}: {e}", f[1]));
                let want: Vec<u32> = f[2..5].iter().map(|s| s.parse().expect("number")).collect();
                assert_eq!(
                    (img.width, img.height, u32::from(img.channels)),
                    (want[0], want[1], want[2]),
                    "{}",
                    f[1]
                );
                assert_eq!(img.scale, f[5].parse::<f32>().unwrap(), "{}", f[1]);
                let bits: Vec<u8> = img.data.iter().flat_map(|v| v.to_bits().to_le_bytes()).collect();
                assert_eq!(crc32(&bits), parse_hex(f[6]), "{}", f[1]);
                let back = pnm::decode_pfm(&pnm::encode_pfm(&img).unwrap()).unwrap();
                assert_eq!(
                    back.data.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                    img.data.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
                );
                netpbm += 1;
            }
            _ => panic!("bad manifest line: {line}"),
        }
    }
    // Guard against a silently truncated manifest.
    assert_eq!((png_ok, png_err, zl, netpbm), (60, 20, 60, 7));
    // Every colour type / depth combination is covered.
    for ct in [ColorType::Gray, ColorType::Rgb, ColorType::Indexed, ColorType::GrayAlpha, ColorType::Rgba] {
        for &d in ct.allowed_bit_depths() {
            for i in 0..2 {
                assert!(manifest.contains(&format!("png ct{}_d{d}_i{i}_v0 ok", ct.code())), "{ct:?} {d} {i}");
            }
        }
    }
}

#[test]
fn malformed_fixtures_fail_for_the_intended_reason() {
    use vx_image::{ChecksumKind, Error};
    let dir = common::fixtures_dir().join("png");
    let read = |n: &str| std::fs::read(dir.join(format!("bad_{n}.png"))).expect("fixture");
    let dec = |n: &str| png::decode(&read(n)).expect_err(n);
    assert_eq!(dec("bad_signature"), Error::Png("bad signature"));
    assert!(matches!(dec("bad_crc"), Error::ChecksumMismatch { kind: ChecksumKind::Crc32, .. }));
    assert!(matches!(dec("truncated_mid_idat"), Error::UnexpectedEof(_)));
    assert_eq!(dec("missing_iend"), Error::UnexpectedEof("IEND chunk"));
    assert_eq!(dec("ihdr_not_first"), Error::Png("first chunk is not IHDR"));
    assert_eq!(dec("bad_color_depth"), Error::Png("bit depth not allowed for the colour type"));
    assert_eq!(dec("bad_interlace"), Error::Png("unknown interlace method"));
    assert_eq!(dec("zero_width"), Error::Png("width and height must be in 1..=2^31-1"));
    assert_eq!(dec("idat_too_short"), Error::Png("IDAT ends before the image data is complete"));
    assert_eq!(dec("idat_too_long"), Error::Png("IDAT contains more image data than the image needs"));
    assert_eq!(dec("bad_filter_type"), Error::Png("invalid filter type"));
    assert!(matches!(dec("bad_zlib_checksum"), Error::ChecksumMismatch { kind: ChecksumKind::Adler32, .. }));
    assert_eq!(dec("unknown_critical_chunk"), Error::Unsupported("unknown critical chunk"));
    assert_eq!(dec("duplicate_ihdr"), Error::Png("duplicate IHDR"));
    assert_eq!(dec("plte_in_gray"), Error::Png("PLTE in a greyscale image"));
    assert_eq!(dec("indexed_without_plte"), Error::Png("indexed image without PLTE"));
    assert_eq!(dec("non_consecutive_idat"), Error::Png("IDAT chunks are not consecutive"));
    assert_eq!(dec("trns_rgb_wrong_length"), Error::Png("truecolour tRNS length is not 6"));
    assert_eq!(dec("iend_not_empty"), Error::Png("IEND chunk is not empty"));
    assert_eq!(dec("palette_index_out_of_range"), Error::Png("palette index out of range"));
}
