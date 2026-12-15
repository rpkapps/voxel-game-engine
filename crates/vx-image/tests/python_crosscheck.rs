//! Optional cross-checks against independent implementations driven through `python3`
//! (`tests/fixtures/pycheck.py`): CPython's zlib for our compressed streams and for a
//! differential fuzz of the decompressor, and a small independent Python PNG decoder for our
//! encoder. Each test prints a note and passes when `python3` is unavailable.

mod common;

use common::Rng;
use std::path::Path;
use std::process::Command;
use vx_image::crc32::crc32;
use vx_image::deflate::Strategy;
use vx_image::png::{self, ColorType, EncodeOptions, FilterStrategy, FilterType, PngImage, Transparency};
use vx_image::{Samples, deflate, zlib};

fn run_pycheck(cmd: &str, input: &Path, output: &Path) -> Vec<String> {
    let script = common::fixtures_dir().join("pycheck.py");
    let st =
        Command::new("python3").arg(script).arg(cmd).arg(input).arg(output).status().expect("run python3");
    assert!(st.success(), "pycheck.py {cmd} failed");
    std::fs::read_to_string(output).expect("pycheck output").lines().map(str::to_owned).collect()
}

/// Our result in pycheck's line format. `mode` 0 = zlib, 1 = raw deflate.
fn our_line(mode: u8, blob: &[u8]) -> String {
    let r = if mode == 0 {
        zlib::decompress_with_limit(blob, usize::MAX).map(|o| (o.data, o.consumed))
    } else {
        deflate::decompress(blob, usize::MAX).map(|o| (o.data, o.consumed))
    };
    match r {
        Ok((data, consumed)) => format!("ok {} {:08x} {}", data.len(), crc32(&data), consumed),
        Err(_) => "err".to_string(),
    }
}

fn corpora(rng: &mut Rng) -> Vec<Vec<u8>> {
    let mut v = vec![Vec::new(), vec![42], vec![0; 100_000], rng.bytes(50_000)];
    let text: Vec<u8> = b"Voxel engines store worlds as dense or sparse grids of small cubes. "
        .iter()
        .cycle()
        .take(80_000)
        .copied()
        .collect();
    v.push(text);
    // Image-like rows with noise (filtered-scanline statistics).
    v.push((0..300_000).map(|i| ((i % 1024) / 5) as u8 ^ (rng.below(4) as u8)).collect());
    let mut mixed = Vec::new();
    while mixed.len() < 200_000 {
        let k = rng.below(3);
        let len = 1 + rng.below(3000) as usize;
        match k {
            0 => mixed.extend(rng.bytes(len)),
            1 => mixed.extend(std::iter::repeat_n(rng.byte(), len)),
            _ if mixed.len() > 100 => {
                let start = rng.below(mixed.len() as u64 - 50) as usize;
                let end = (start + len).min(mixed.len());
                let copy = mixed[start..end].to_vec();
                mixed.extend(copy);
            }
            _ => {}
        }
    }
    v.push(mixed);
    v
}

#[test]
fn python_zlib_accepts_our_streams() {
    if !common::python_available() {
        eprintln!("python3 not available: cross-check skipped");
        return;
    }
    let dir = common::scratch_dir("zlib_accept");
    let mut rng = Rng(11);
    let mut batch = Vec::new();
    let mut expected = Vec::new();
    let configs: Vec<(u8, Strategy)> = (0..=9u8)
        .map(|l| (l, Strategy::Default))
        .chain([(6, Strategy::Rle), (1, Strategy::HuffmanOnly)])
        .collect();
    for data in corpora(&mut rng) {
        for &(level, strategy) in &configs {
            for mode in [0u8, 1] {
                let blob = if mode == 0 {
                    zlib::compress_with(&data, level, strategy)
                } else {
                    deflate::compress_with(&data, level, strategy)
                };
                batch.push(mode);
                batch.extend_from_slice(&(blob.len() as u32).to_le_bytes());
                batch.extend_from_slice(&blob);
                // Python must reproduce the original data exactly and consume the whole stream.
                expected.push(format!("ok {} {:08x} {}", data.len(), crc32(&data), blob.len()));
            }
        }
    }
    let (inp, out) = (dir.join("in.bin"), dir.join("out.txt"));
    std::fs::write(&inp, &batch).unwrap();
    let got = run_pycheck("zlib", &inp, &out);
    assert_eq!(got, expected);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn differential_fuzz_against_python_zlib() {
    if !common::python_available() {
        eprintln!("python3 not available: differential fuzz skipped");
        return;
    }
    let dir = common::scratch_dir("zlib_diff");
    let mut rng = Rng(12);
    // Seeds: our streams (small corpora) and the reference-zlib fixtures (fixed, Huffman-only,
    // RLE, stored and small-window streams).
    let mut seeds: Vec<(u8, Vec<u8>)> = Vec::new();
    for data in corpora(&mut rng) {
        let data = &data[..data.len().min(20_000)];
        for level in [0u8, 1, 6, 9] {
            seeds.push((0, zlib::compress(data, level)));
            seeds.push((1, deflate::compress(data, level)));
        }
    }
    let zdir = common::fixtures_dir().join("zlib");
    let mut names: Vec<_> = std::fs::read_dir(&zdir).unwrap().map(|e| e.unwrap().path()).collect();
    names.sort();
    for p in names {
        let z = std::fs::read(&p).unwrap();
        if z.len() > 2 {
            // Also the raw deflate body (strip header and trailer when present).
            seeds.push((1, z[2..z.len().saturating_sub(4)].to_vec()));
        }
        seeds.push((0, z));
    }
    let n = common::fuzz_iters(6000);
    let mut batch = Vec::new();
    let mut ours = Vec::new();
    for i in 0..n {
        let (mode, seed) = &seeds[i % seeds.len()];
        let m = common::mutate(&mut rng, seed);
        batch.push(*mode);
        batch.extend_from_slice(&(m.len() as u32).to_le_bytes());
        batch.extend_from_slice(&m);
        ours.push(our_line(*mode, &m));
    }
    let (inp, out) = (dir.join("in.bin"), dir.join("out.txt"));
    std::fs::write(&inp, &batch).unwrap();
    let theirs = run_pycheck("zlib", &inp, &out);
    assert_eq!(theirs.len(), ours.len());
    let mut mismatches = Vec::new();
    for (i, (a, b)) in ours.iter().zip(&theirs).enumerate() {
        if a != b {
            mismatches.push(format!("case {i}: ours `{a}` python `{b}`"));
        }
    }
    let accepted = ours.iter().filter(|l| l.starts_with("ok")).count();
    eprintln!("differential fuzz: {n} cases, {accepted} accepted by both, {} mismatches", mismatches.len());
    assert!(mismatches.is_empty(), "{}", mismatches[..mismatches.len().min(10)].join("\n"));
    // The mutations must exercise both outcomes.
    assert!(accepted > n / 50 && accepted < n - n / 10, "accepted {accepted} of {n}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn python_png_decoder_agrees_with_our_encoder() {
    if !common::python_available() {
        eprintln!("python3 not available: cross-check skipped");
        return;
    }
    let dir = common::scratch_dir("png_decode");
    let mut rng = Rng(13);
    let mut batch = Vec::new();
    let mut expected = Vec::new();
    let colors = [ColorType::Gray, ColorType::Rgb, ColorType::Indexed, ColorType::GrayAlpha, ColorType::Rgba];
    let mut k = 0usize;
    for color in colors {
        for &depth in color.allowed_bit_depths() {
            for interlaced in [false, true] {
                for filter in [
                    FilterStrategy::Adaptive,
                    FilterStrategy::Fixed(FilterType::Sub),
                    FilterStrategy::Fixed(FilterType::Average),
                    FilterStrategy::Fixed(FilterType::Paeth),
                ] {
                    k += 1;
                    let (w, h) = (1 + rng.below(40) as u32, 1 + rng.below(40) as u32);
                    let n = (w * h) as usize * color.channels();
                    let max = (1u32 << depth) - 1;
                    let palette: Vec<[u8; 3]> = if color == ColorType::Indexed {
                        (0..=max.min(255)).map(|i| [i as u8, 0, 0]).collect()
                    } else {
                        vec![]
                    };
                    let vals: Vec<u32> = (0..n)
                        .map(|i| {
                            if k.is_multiple_of(2) {
                                (rng.next_u64() as u32) & max
                            } else {
                                (i as u32 * 3 / 2) & max
                            }
                        })
                        .collect();
                    let samples = if depth == 16 {
                        Samples::U16(vals.iter().map(|&v| v as u16).collect())
                    } else {
                        Samples::U8(vals.iter().map(|&v| v as u8).collect())
                    };
                    let transparency = (color == ColorType::Gray).then_some(Transparency::Gray(0));
                    let img = PngImage {
                        width: w,
                        height: h,
                        color_type: color,
                        bit_depth: depth,
                        interlaced,
                        palette,
                        transparency,
                        samples,
                    };
                    let strategy = [Strategy::Default, Strategy::Rle, Strategy::HuffmanOnly][k % 3];
                    let enc = png::encode(&img, &EncodeOptions { level: (k % 10) as u8, strategy, filter })
                        .unwrap();
                    batch.extend_from_slice(&(enc.len() as u32).to_le_bytes());
                    batch.extend_from_slice(&enc);
                    let bytes: Vec<u8> = vals.iter().flat_map(|&v| (v as u16).to_le_bytes()).collect();
                    expected.push(format!(
                        "ok {w} {h} {} {depth} {} {n} {:08x}",
                        color.code(),
                        u8::from(interlaced),
                        crc32(&bytes)
                    ));
                }
            }
        }
    }
    // A larger 8-bit RGBA image through the default (adaptive) path.
    let (w, h) = (160u32, 90u32);
    let data: Vec<u8> =
        (0..w * h * 4).map(|i| ((i / 4 % w) as u8).wrapping_mul(3) ^ (rng.below(3) as u8)).collect();
    let enc = png::encode8(w, h, ColorType::Rgba, &data, &EncodeOptions::default()).unwrap();
    batch.extend_from_slice(&(enc.len() as u32).to_le_bytes());
    batch.extend_from_slice(&enc);
    let bytes: Vec<u8> = data.iter().flat_map(|&v| u16::from(v).to_le_bytes()).collect();
    expected.push(format!("ok {w} {h} 6 8 0 {} {:08x}", data.len(), crc32(&bytes)));

    let (inp, out) = (dir.join("in.bin"), dir.join("out.txt"));
    std::fs::write(&inp, &batch).unwrap();
    let got = run_pycheck("png", &inp, &out);
    assert_eq!(got, expected);
    let _ = std::fs::remove_dir_all(&dir);
}
