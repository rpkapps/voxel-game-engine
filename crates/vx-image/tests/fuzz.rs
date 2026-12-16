//! Fuzz-style robustness tests: mutated and random inputs must produce `Ok` or `Err`, never a
//! panic, and every `Ok` result must be internally consistent. Iteration counts scale with
//! `VX_FUZZ_ITERS` (see `common::fuzz_iters`).

mod common;

use common::{Rng, mutate};
use vx_image::crc32::Crc32;
use vx_image::png::{self, ColorType, EncodeOptions, PngImage, Transparency};
use vx_image::{Error, Samples, deflate, pnm, zlib};

fn seed_pngs() -> Vec<Vec<u8>> {
    let dir = common::fixtures_dir().join("png");
    let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    names.sort();
    let mut v: Vec<Vec<u8>> = names.iter().map(|p| std::fs::read(p).unwrap()).collect();
    // A few of our own: interlaced palette with tRNS, 16-bit RGBA, 1-bit grey.
    let img = PngImage {
        width: 19,
        height: 11,
        color_type: ColorType::Indexed,
        bit_depth: 4,
        interlaced: true,
        palette: (0..16).map(|i| [i * 16, 255 - i * 16, i]).collect(),
        transparency: Some(Transparency::Palette(vec![0, 64, 128])),
        samples: Samples::U8((0..19 * 11).map(|i| (i % 16) as u8).collect()),
    };
    v.push(png::encode(&img, &EncodeOptions::default()).unwrap());
    let data16: Vec<u16> = (0..12 * 9 * 4).map(|i| (i * 977) as u16).collect();
    v.push(png::encode16(12, 9, ColorType::Rgba, &data16, &EncodeOptions::default()).unwrap());
    let data1: Vec<u8> = (0..33 * 7).map(|i| ((i * 5) % 7 % 2) as u8).collect();
    let img1 = PngImage {
        width: 33,
        height: 7,
        color_type: ColorType::Gray,
        bit_depth: 1,
        interlaced: false,
        palette: vec![],
        transparency: Some(Transparency::Gray(1)),
        samples: Samples::U8(data1),
    };
    v.push(png::encode(&img1, &EncodeOptions::default()).unwrap());
    v
}

/// Splits a PNG into (type, data) chunks without validation (best effort).
fn raw_chunks(f: &[u8]) -> Vec<([u8; 4], Vec<u8>)> {
    let mut out = Vec::new();
    let mut p = 8;
    while p + 12 <= f.len() {
        let n = u32::from_be_bytes(f[p..p + 4].try_into().unwrap()) as usize;
        if p + 12 + n > f.len() {
            break;
        }
        out.push((f[p + 4..p + 8].try_into().unwrap(), f[p + 8..p + 8 + n].to_vec()));
        p += 12 + n;
    }
    out
}

fn assemble(chunks: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut f = png::SIGNATURE.to_vec();
    for (k, d) in chunks {
        f.extend_from_slice(&(d.len() as u32).to_be_bytes());
        f.extend_from_slice(k);
        f.extend_from_slice(d);
        let mut c = Crc32::new();
        c.update(k);
        c.update(d);
        f.extend_from_slice(&c.value().to_be_bytes());
    }
    f
}

/// Structure-aware mutation: changes chunk contents (or the decompressed image data) and
/// rewrites every CRC, so the mutation reaches the decoder logic behind the CRC check.
fn mutate_png_deep(rng: &mut Rng, f: &[u8]) -> Vec<u8> {
    let mut chunks = raw_chunks(f);
    if chunks.is_empty() {
        return mutate(rng, f);
    }
    match rng.below(6) {
        0 => {
            // Mutate the IHDR fields.
            if let Some(c) = chunks.iter_mut().find(|c| &c.0 == b"IHDR") {
                c.1 = mutate(rng, &c.1);
            }
        }
        1 | 2 => {
            // Mutate the decompressed image data and recompress it.
            let z: Vec<u8> = chunks.iter().filter(|c| &c.0 == b"IDAT").flat_map(|c| c.1.clone()).collect();
            if let Ok(raw) = zlib::decompress(&z) {
                let m = mutate(rng, &raw);
                chunks.retain(|c| &c.0 != b"IDAT");
                let at = chunks.len().saturating_sub(1);
                chunks.insert(at, (*b"IDAT", zlib::compress(&m, 1)));
            }
        }
        3 => {
            // Mutate a random chunk's data.
            let i = rng.below(chunks.len() as u64) as usize;
            chunks[i].1 = mutate(rng, &chunks[i].1);
        }
        4 => {
            // Reorder, duplicate or drop a chunk.
            let i = rng.below(chunks.len() as u64) as usize;
            let j = rng.below(chunks.len() as u64) as usize;
            match rng.below(3) {
                0 => chunks.swap(i, j),
                1 => {
                    let c = chunks[i].clone();
                    chunks.insert(j, c);
                }
                _ => {
                    chunks.remove(i);
                }
            }
        }
        _ => {
            // Insert a chunk of a random type.
            let kinds: [&[u8; 4]; 6] = [b"PLTE", b"tRNS", b"IDAT", b"IEND", b"gAMA", b"QQQQ"];
            let k = *kinds[rng.below(6) as usize];
            let n = rng.below(40) as usize;
            let i = rng.below(chunks.len() as u64 + 1) as usize;
            chunks.insert(i, (k, rng.bytes(n)));
        }
    }
    assemble(&chunks)
}

fn check_png(m: &[u8]) -> bool {
    match png::decode(m) {
        Ok(img) => {
            img.validate().expect("decoded image must validate");
            let px = img.width as usize * img.height as usize;
            assert_eq!(img.to_rgba8().unwrap().len(), px * 4);
            assert_eq!(img.to_rgba16().unwrap().len(), px * 4);
            let re = png::encode(&img, &EncodeOptions { level: 1, ..Default::default() }).unwrap();
            assert_eq!(png::decode(&re).unwrap(), img);
            true
        }
        Err(_) => false,
    }
}

#[test]
fn png_mutations_never_panic() {
    let seeds = seed_pngs();
    let mut rng = Rng(21);
    let n = common::fuzz_iters(30_000);
    let (mut ok, mut err) = (0usize, 0usize);
    for i in 0..n {
        let s = &seeds[i % seeds.len()];
        let m = if i % 2 == 0 { mutate(&mut rng, s) } else { mutate_png_deep(&mut rng, s) };
        if check_png(&m) { ok += 1 } else { err += 1 }
    }
    eprintln!("png fuzz: {n} cases, {ok} decoded, {err} rejected");
    assert!(err > n / 4, "mutations should mostly be rejected");
    assert!(ok > 0, "some mutations (e.g. ancillary data) should still decode");
}

#[test]
fn deflate_and_zlib_mutations_never_panic() {
    let mut rng = Rng(22);
    let mut seeds = Vec::new();
    for data in [
        b"".to_vec(),
        b"a".to_vec(),
        rng.bytes(3000),
        (0..20_000).map(|i| (i % 7) as u8 * 3).collect::<Vec<u8>>(),
        b"compression compresses compressible content".repeat(50),
    ] {
        for level in [0u8, 1, 6, 9] {
            seeds.push(zlib::compress(&data, level));
        }
    }
    let n = common::fuzz_iters(40_000);
    let mut accepted = 0;
    for i in 0..n {
        let m = mutate(&mut rng, &seeds[i % seeds.len()]);
        if let Ok(o) = zlib::decompress_with_limit(&m, 1 << 24) {
            assert!(o.consumed <= m.len());
            accepted += 1;
        }
        if let Ok(o) = deflate::decompress(&m, 1 << 24) {
            assert!(o.consumed <= m.len() && o.data.len() <= 1 << 24);
        }
        // A small output limit is never exceeded.
        if let Ok(o) = deflate::decompress(&m, 100) {
            assert!(o.data.len() <= 100);
        }
    }
    eprintln!("zlib fuzz: {n} cases, {accepted} zlib-accepted");
    assert!(accepted < n / 2);
}

#[test]
fn random_garbage_never_panics() {
    let mut rng = Rng(23);
    for _ in 0..common::fuzz_iters(40_000) {
        let len = rng.below(300) as usize;
        let mut g = rng.bytes(len);
        // Make some inputs look like the start of a valid stream.
        if !g.is_empty() && rng.below(2) == 0 {
            g[0] &= 0xFD; // BFINAL random, BTYPE 0b?0 or 0b?1
        }
        let _ = deflate::decompress(&g, 1 << 20);
        let _ = zlib::decompress(&g);
        let mut p = png::SIGNATURE.to_vec();
        p.extend_from_slice(&g);
        let _ = check_png(&p);
        let _ = pnm::decode_pnm(&g);
        let _ = pnm::decode_pfm(&g);
    }
}

#[test]
fn single_bit_flips_in_zlib_streams_are_detected_or_harmless() {
    // Every single-bit flip of these streams must either be rejected or decode to the
    // original data (flips in padding bits are harmless).
    for (data, level) in [
        (b"hello hello hello hello".to_vec(), 0u8),
        (b"hello hello hello hello".to_vec(), 1),
        ((0..2000).map(|i| (i * i % 251) as u8).collect::<Vec<u8>>(), 6),
        (b"abcdefghij".repeat(40), 9),
    ] {
        let z = zlib::compress(&data, level);
        for bit in 0..z.len() * 8 {
            let mut m = z.clone();
            m[bit / 8] ^= 1 << (bit % 8);
            match zlib::decompress(&m) {
                Err(_) => {}
                Ok(out) => assert_eq!(out, data, "level {level} bit {bit}"),
            }
        }
    }
}

#[test]
fn pnm_and_pfm_mutations_never_panic() {
    let mut rng = Rng(24);
    let p6 = pnm::encode_pnm(&pnm::PnmImage {
        width: 7,
        height: 5,
        channels: 3,
        maxval: 255,
        samples: Samples::U8(rng.bytes(105)),
    })
    .unwrap();
    let p5 = pnm::encode_pnm(&pnm::PnmImage {
        width: 4,
        height: 3,
        channels: 1,
        maxval: 4000,
        samples: Samples::U16((0..12).map(|i| i * 300).collect()),
    })
    .unwrap();
    let pf = pnm::encode_pfm(&pnm::PfmImage {
        width: 3,
        height: 2,
        channels: 3,
        scale: 1.0,
        data: (0..18).map(|i| i as f32 * 0.25).collect(),
    })
    .unwrap();
    let seeds = [p6, p5, pf, b"P5\n# comment\n2 2\n255\n\x01\x02\x03\x04".to_vec()];
    for i in 0..common::fuzz_iters(20_000) {
        let m = mutate(&mut rng, &seeds[i % seeds.len()]);
        if let Ok(img) = pnm::decode_pnm(&m) {
            assert_eq!(
                img.samples.len(),
                img.width as usize * img.height as usize * usize::from(img.channels)
            );
            assert_eq!(pnm::decode_pnm(&pnm::encode_pnm(&img).unwrap()).unwrap(), img);
        }
        if let Ok(img) = pnm::decode_pfm(&m) {
            assert_eq!(img.data.len(), img.width as usize * img.height as usize * usize::from(img.channels));
            let back = pnm::decode_pfm(&pnm::encode_pfm(&img).unwrap()).unwrap();
            assert_eq!(
                back.data.iter().map(|v| v.to_bits()).collect::<Vec<_>>(),
                img.data.iter().map(|v| v.to_bits()).collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn truncated_pngs_are_rejected() {
    for s in seed_pngs().iter().filter(|s| png::decode(s).is_ok()) {
        // The decoder needs everything up to and including IEND's CRC.
        let end = s.len();
        for cut in (0..end).step_by((end / 60).max(1)) {
            let r = png::decode(&s[..cut]);
            assert!(r.is_err(), "cut {cut}/{end}");
            if cut >= 8 {
                assert!(!matches!(r, Err(Error::Png("bad signature"))));
            }
        }
    }
}
