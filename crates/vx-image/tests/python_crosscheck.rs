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
    // `-I` (isolated mode): no user site-packages and no script-directory imports, so a stray
    // `zlib.py` or `struct.py` cannot replace the reference implementation.
    let st = Command::new("python3")
        .arg("-I")
        .arg(script)
        .arg(cmd)
        .arg(input)
        .arg(output)
        .status()
        .expect("run python3");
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

/// LSB-first bit writer for generated DEFLATE streams.
#[derive(Default)]
struct BitOut {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl BitOut {
    fn bits(&mut self, v: u32, n: u32) {
        self.acc |= u64::from(v) << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push(self.acc as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }
    /// A Huffman code given MSB-first.
    fn code(&mut self, code: u32, len: u32) {
        for i in (0..len).rev() {
            self.bits((code >> i) & 1, 1);
        }
    }
    fn align(&mut self) {
        if self.n > 0 {
            self.bits(0, 8 - self.n);
        }
    }
    fn finish(mut self) -> Vec<u8> {
        self.align();
        self.out
    }
}

/// Code lengths of a random complete prefix code with `k >= 2` codes of at most `max` bits
/// (repeatedly splits a random leaf into two).
fn complete_code(rng: &mut Rng, k: usize, max: u8) -> Vec<u8> {
    let mut leaves = vec![1u8, 1];
    while leaves.len() < k {
        let cands: Vec<usize> = (0..leaves.len()).filter(|&i| leaves[i] < max).collect();
        if cands.is_empty() {
            break;
        }
        let i = cands[rng.below(cands.len() as u64) as usize];
        leaves[i] += 1;
        leaves.push(leaves[i]);
    }
    leaves
}

/// Random code lengths over `m` symbols: usually complete, sometimes incomplete,
/// over-subscribed, a single code of 1-3 bits, or empty. `must` (if any) gets a length most of
/// the time.
fn random_lengths(rng: &mut Rng, m: usize, max: u8, must: Option<usize>) -> Vec<u8> {
    let mut lens = vec![0u8; m];
    let mode = if m < 2 { rng.below(2) } else { rng.below(10) };
    if mode == 0 {
        // A single code (zlib accepts it only with length 1, and not for the code-length code).
        let s = must.unwrap_or(rng.below(m as u64) as usize);
        lens[s] = 1 + rng.below(3) as u8;
        return lens;
    }
    if (mode == 1 && must.is_none()) || m < 2 {
        return lens; // no codes at all
    }
    let k = 2 + rng.below((m as u64 - 1).min(40)) as usize;
    let code = complete_code(rng, k, max);
    let mut syms: Vec<usize> = (0..m).collect();
    for i in (1..m).rev() {
        syms.swap(i, rng.below(i as u64 + 1) as usize);
    }
    if let Some(s) = must {
        let p = syms.iter().position(|&x| x == s).unwrap();
        syms.swap(0, p);
        if rng.below(20) == 0 {
            syms.swap(0, m - 1); // occasionally leave `must` without a code
        }
    }
    for (l, &s) in code.iter().zip(&syms) {
        lens[s] = *l;
    }
    match rng.below(8) {
        0 => {
            // Incomplete: drop one code.
            let used: Vec<usize> = (0..m).filter(|&i| lens[i] > 0).collect();
            lens[used[rng.below(used.len() as u64) as usize]] = 0;
        }
        1 => {
            // Over-subscribed: one extra code.
            if let Some(s) = (0..m).find(|&i| lens[i] == 0) {
                lens[s] = 1 + rng.below(u64::from(max)) as u8;
            }
        }
        _ => {}
    }
    lens
}

/// Canonical codes (MSB-first) for `lens`; meaningless for over-subscribed codes, which the
/// decoders must reject before using them.
fn canonical(lens: &[u8]) -> Vec<u32> {
    let mut count = [0u32; 16];
    for &l in lens {
        count[usize::from(l)] += 1;
    }
    count[0] = 0;
    let mut next = [0u32; 16];
    let mut code = 0u32;
    for b in 1..16 {
        code = (code + count[b - 1]) << 1;
        next[b] = code;
    }
    lens.iter()
        .map(|&l| {
            if l == 0 {
                return 0;
            }
            let c = next[usize::from(l)];
            next[usize::from(l)] += 1;
            c & ((1 << l) - 1)
        })
        .collect()
}

const LEN_BASE: [u32; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195,
    227, 258,
];
const LEN_EXTRA: [u32; 29] =
    [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [u32; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073,
    4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u32; 30] =
    [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];
const CL_ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/// Writes random symbols of a Huffman block with the given codes, ending with end-of-block
/// when it has a code. Distances usually stay within the output so far. `out_len` tracks the
/// decoded length.
fn write_symbols(rng: &mut Rng, w: &mut BitOut, lit: &[u8], dist: &[u8], out_len: &mut u64) {
    let lc = canonical(lit);
    let dc = canonical(dist);
    let lit_syms: Vec<usize> = (0..lit.len()).filter(|&s| lit[s] > 0 && s != 256).collect();
    let dist_syms: Vec<usize> = (0..dist.len()).filter(|&s| dist[s] > 0).collect();
    for _ in 0..rng.below(80) {
        let Some(&s) = lit_syms.get(rng.below(lit_syms.len().max(1) as u64) as usize) else { break };
        w.code(lc[s], u32::from(lit[s]));
        if s < 256 {
            *out_len += 1;
            continue;
        }
        let k = s - 257;
        let Some(&lb) = LEN_BASE.get(k) else { return }; // symbols 286/287: the decoders must stop
        let le = rng.below(1 << LEN_EXTRA[k]) as u32;
        w.bits(le, LEN_EXTRA[k]);
        if dist_syms.is_empty() {
            return; // a length with no distance code: the decoders must reject
        }
        // Prefer a distance code that fits the output so far.
        let fit: Vec<usize> =
            dist_syms.iter().copied().filter(|&d| d < 30 && u64::from(DIST_BASE[d]) <= *out_len).collect();
        let d = if !fit.is_empty() && rng.below(8) != 0 {
            fit[rng.below(fit.len() as u64) as usize]
        } else {
            dist_syms[rng.below(dist_syms.len() as u64) as usize]
        };
        w.code(dc[d], u32::from(dist[d]));
        let Some(&db) = DIST_BASE.get(d) else { return }; // codes 30/31
        let max_extra = (*out_len).saturating_sub(u64::from(db)).min((1 << DIST_EXTRA[d]) - 1);
        let de =
            if rng.below(8) == 0 { rng.below(1 << DIST_EXTRA[d]) } else { rng.below(max_extra + 1) } as u32;
        w.bits(de, DIST_EXTRA[d]);
        *out_len += u64::from(lb + le);
    }
    if lit.get(256).is_some_and(|&l| l > 0) {
        w.code(lc[256], u32::from(lit[256]));
    }
}

/// One random dynamic block (header + data).
fn write_dynamic_block(rng: &mut Rng, w: &mut BitOut, out_len: &mut u64) {
    let hlit = if rng.below(30) == 0 { 287 + rng.below(2) as usize } else { 257 + rng.below(30) as usize };
    let hdist = if rng.below(30) == 0 { 31 + rng.below(2) as usize } else { 1 + rng.below(30) as usize };
    let lit = random_lengths(rng, hlit, 15, Some(256.min(hlit - 1)));
    let dist = random_lengths(rng, hdist, 15, None);
    let seq: Vec<u8> = lit.iter().chain(&dist).copied().collect();
    // Run-length code the lengths with random use of codes 16, 17 and 18.
    let mut cl_syms: Vec<(usize, u32, u32)> = Vec::new(); // (symbol, extra value, extra bits)
    let mut i = 0;
    while i < seq.len() {
        let mut run = 1;
        while i + run < seq.len() && seq[i + run] == seq[i] {
            run += 1;
        }
        let take = 1 + rng.below(run as u64) as usize;
        if seq[i] == 0 && take >= 11 && rng.below(2) == 0 {
            let t = take.min(138);
            cl_syms.push((18, (t - 11) as u32, 7));
            i += t;
        } else if seq[i] == 0 && take >= 3 && rng.below(2) == 0 {
            let t = take.min(10);
            cl_syms.push((17, (t - 3) as u32, 3));
            i += t;
        } else if i > 0 && seq[i - 1] == seq[i] && take >= 3 && rng.below(2) == 0 {
            let t = take.min(6);
            cl_syms.push((16, (t - 3) as u32, 2));
            i += t;
        } else {
            cl_syms.push((usize::from(seq[i]), 0, 0));
            i += 1;
        }
    }
    if rng.below(40) == 0 {
        cl_syms.insert(0, (16, 0, 2)); // repeat with no previous length
    }
    if rng.below(40) == 0 {
        cl_syms.push((18, 127, 7)); // repeat past the end
    }
    // A code-length code over the symbols used (complete, occasionally broken).
    let mut used: Vec<usize> = cl_syms.iter().map(|c| c.0).collect();
    used.sort_unstable();
    used.dedup();
    if used.len() < 2 {
        used.push(if used[0] == 0 { 1 } else { 0 });
    }
    let code = complete_code(rng, used.len(), 7);
    let mut cl_len = [0u8; 19];
    for (s, l) in used.iter().zip(&code) {
        cl_len[*s] = *l;
    }
    match rng.below(25) {
        0 => cl_len[used[0]] = 0,                                          // incomplete
        1 => cl_len[(0..19).find(|s| !used.contains(s)).unwrap_or(0)] = 1, // over-subscribed
        _ => {}
    }
    let last = (0..19).rev().find(|&k| cl_len[CL_ORDER[k]] > 0).unwrap_or(0);
    let hclen = (last + 1).max(4).max(if rng.below(4) == 0 { 4 + rng.below(16) as usize } else { 0 }).min(19);
    w.bits((hlit - 257) as u32, 5);
    w.bits((hdist - 1) as u32, 5);
    w.bits((hclen - 4) as u32, 4);
    for &s in &CL_ORDER[..hclen] {
        w.bits(u32::from(cl_len[s]), 3);
    }
    let clc = canonical(&cl_len);
    for &(s, v, n) in &cl_syms {
        w.code(clc[s], u32::from(cl_len[s]));
        w.bits(v, n);
    }
    if hlit <= 286 && hdist <= 30 {
        write_symbols(rng, w, &lit, &dist, out_len);
    }
}

/// A random raw DEFLATE stream of 1-3 blocks (dynamic, fixed or stored), sometimes cut short or
/// followed by garbage.
fn random_deflate_stream(rng: &mut Rng) -> Vec<u8> {
    let mut w = BitOut::default();
    let mut out_len = 0u64;
    let blocks = 1 + rng.below(3);
    for b in 0..blocks {
        let last = b + 1 == blocks && rng.below(20) != 0;
        w.bits(u32::from(last), 1);
        match rng.below(10) {
            0 => {
                w.bits(0, 2);
                w.align();
                let n = rng.below(40) as u32;
                let nn = if rng.below(10) == 0 { n ^ 1 } else { !n & 0xFFFF };
                w.bits(n, 16);
                w.bits(nn, 16);
                for _ in 0..n {
                    w.bits(u32::from(rng.byte()), 8);
                }
                out_len += u64::from(n);
            }
            1 => {
                w.bits(1, 2);
                let mut lit = [8u8; 288];
                lit[144..256].fill(9);
                lit[256..280].fill(7);
                write_symbols(rng, &mut w, &lit, &[5u8; 32], &mut out_len);
            }
            2 if rng.below(10) == 0 => w.bits(3, 2), // reserved block type
            _ => {
                w.bits(2, 2);
                write_dynamic_block(rng, &mut w, &mut out_len);
            }
        }
    }
    let mut s = w.finish();
    match rng.below(10) {
        0 => {
            let cut = rng.below(s.len() as u64 + 1) as usize;
            s.truncate(cut);
        }
        1 => {
            let k = 1 + rng.below(4) as usize;
            s.extend(rng.bytes(k));
        }
        _ => {}
    }
    s
}

#[test]
fn structured_differential_fuzz_against_python_zlib() {
    // Mutating valid streams rarely produces unusual Huffman tables. This generator builds
    // dynamic headers directly: complete, incomplete, over-subscribed, single-code and empty
    // literal/length, distance and code-length codes, invalid repeats, too-long HLIT/HDIST,
    // fixed-block symbols 286/287 and distance codes 30/31, distances past the start of the
    // output, bad stored lengths and truncation. Accept/reject, output and consumed length must
    // match CPython's zlib exactly.
    if !common::python_available() {
        eprintln!("python3 not available: structured differential fuzz skipped");
        return;
    }
    let dir = common::scratch_dir("zlib_struct_diff");
    let mut rng = Rng(14);
    let n = common::fuzz_iters(20_000);
    let mut batch = Vec::new();
    let mut ours = Vec::new();
    for _ in 0..n {
        let s = random_deflate_stream(&mut rng);
        batch.push(1u8);
        batch.extend_from_slice(&(s.len() as u32).to_le_bytes());
        batch.extend_from_slice(&s);
        ours.push(our_line(1, &s));
    }
    let (inp, out) = (dir.join("in.bin"), dir.join("out.txt"));
    std::fs::write(&inp, &batch).unwrap();
    let theirs = run_pycheck("zlib", &inp, &out);
    assert_eq!(theirs.len(), ours.len());
    let mismatches: Vec<String> = ours
        .iter()
        .zip(&theirs)
        .enumerate()
        .filter(|(_, (a, b))| a != b)
        .map(|(i, (a, b))| format!("case {i}: ours `{a}` python `{b}`"))
        .collect();
    let accepted = ours.iter().filter(|l| l.starts_with("ok")).count();
    let nonempty = ours.iter().filter(|l| l.starts_with("ok") && !l.starts_with("ok 0 ")).count();
    eprintln!(
        "structured differential fuzz: {n} cases, {accepted} accepted ({nonempty} with output), {} mismatches",
        mismatches.len()
    );
    assert!(mismatches.is_empty(), "{}", mismatches[..mismatches.len().min(10)].join("\n"));
    // Both outcomes must be well exercised.
    assert!(nonempty > n / 20 && accepted < n - n / 5, "accepted {accepted} ({nonempty} non-empty) of {n}");
    let _ = std::fs::remove_dir_all(&dir);
}
