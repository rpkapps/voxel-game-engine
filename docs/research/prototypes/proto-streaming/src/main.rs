// Throwaway prototype for the streaming/memory research report (docs/research/05).
// Not engine code. Measures, on THIS machine (CPU only):
//   codec : compression ratio and single-thread decode speed of region blobs in a B8P-like format
//           (zstd C lib at several levels, ruzstd pure-Rust decoder, lz4_flex, and a ~80-line
//           custom stream-split order-0 rANS coder).
//   gen   : deterministic chunk-local procedural generation throughput (LOD0..3) at 1/2/4 threads,
//           bit-identity across thread counts / orders, and a seam test against a monolithic reference.
//   alloc : fragmentation of GPU-pool sub-allocation policies under a streaming + destruction trace,
//           using chunk/brick sizes produced by `gen`.
#![allow(dead_code, clippy::all)]
include!("scenes.rs");
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
static DEFER: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn fnv(h: &mut u64, d: &[u8]) {
    for &b in d {
        *h ^= b as u64;
        *h = h.wrapping_mul(0x100000001b3);
    }
}
fn pow2_bits(k: usize) -> usize {
    match k {
        0 | 1 => 0,
        2 => 1,
        3..=4 => 2,
        5..=16 => 4,
        _ => 8,
    }
}

// ------------------------------------------------------------------ B8P brick + chunk encoding
type Streams = [Vec<u8>; 5]; // 0 chunk records/masks/refs, 1 brick headers, 2 occupancy, 3 palettes, 4 indices

/// Writes one mixed brick (voxel order x + 8z + 64y). Returns in-memory size (16-B padded).
fn b8p_write(b: &[u8; 512], mono: &mut Vec<u8>, st: &mut Streams) -> usize {
    let mut pal: Vec<u8> = Vec::with_capacity(8);
    let mut n = 0usize;
    let mut occ = [0u64; 8];
    for i in 0..512 {
        let v = b[i];
        if v != 0 {
            n += 1;
            occ[i >> 6] |= 1u64 << (i & 63);
            if !pal.contains(&v) {
                pal.push(v);
            }
        }
    }
    pal.sort_unstable();
    let bits = pow2_bits(pal.len());
    let full = n == 512;
    let start = mono.len();
    let hdr = [pal.len() as u8, bits as u8, full as u8, 0];
    mono.extend_from_slice(&hdr);
    st[1].extend_from_slice(&hdr);
    if !full {
        for w in occ {
            mono.extend_from_slice(&w.to_le_bytes());
            st[2].extend_from_slice(&w.to_le_bytes());
        }
    }
    for &p in &pal {
        let x = (p as u16).to_le_bytes();
        mono.extend_from_slice(&x);
        st[3].extend_from_slice(&x);
    }
    if bits > 0 {
        let mut lut = [0u8; 256];
        for (i, &p) in pal.iter().enumerate() {
            lut[p as usize] = i as u8;
        }
        let nbytes = (n * bits).div_ceil(8);
        let mut words = vec![0u64; nbytes.div_ceil(8) + 1];
        let mut bp = 0usize;
        for &v in b.iter() {
            if v == 0 {
                continue;
            }
            words[bp >> 6] |= (lut[v as usize] as u64) << (bp & 63);
            bp += bits;
        }
        let bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        mono.extend_from_slice(&bytes[..nbytes]);
        st[4].extend_from_slice(&bytes[..nbytes]);
    }
    while (mono.len() - start) % 16 != 0 {
        mono.push(0);
    }
    mono.len() - start
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum BC {
    Empty,
    Uni(u8),
    Dense,
}
fn classify(b: &[u8; 512]) -> BC {
    let f = b[0];
    if b.iter().all(|&v| v == f) {
        if f == 0 { BC::Empty } else { BC::Uni(f) }
    } else {
        BC::Dense
    }
}

#[derive(Default, Clone)]
struct ChunkOut {
    kind: u8, // 0 empty, 1 uniform, 2 node
    uni: u8,
    mono: Vec<u8>, // in-memory == on-disk (pre-compression) image of the chunk node
    st: Streams,
    bricks: Vec<u16>, // in-memory size of every mixed brick
    n_uni_bricks: u32,
    n_full_mixed: u32,
    n_deferred: u32,
}

fn encode_chunk(cls: &[BC; 512], fetch: &mut dyn FnMut(usize, &mut [u8; 512])) -> ChunkOut {
    let mut ne = [0u64; 8];
    let mut fu = [0u64; 8];
    let mut refs: Vec<u32> = Vec::new();
    let mut payload = Vec::new();
    let mut st: Streams = Default::default();
    let mut bricks = Vec::new();
    let mut off16 = 0u32;
    let mut b = [0u8; 512];
    let mut first_uni: Option<u8> = None;
    let mut all_same_uni = true;
    let mut n_uni = 0;
    let mut nfm = 0u32;
    let mut ndef = 0u32;
    for i in 0..512 {
        let c = match cls[i] {
            BC::Dense => {
                fetch(i, &mut b);
                classify(&b)
            }
            x => x,
        };
        match c {
            BC::Empty => all_same_uni = false,
            BC::Uni(m) => {
                if m == 255 { ndef += 1; }
                ne[i >> 6] |= 1 << (i & 63);
                fu[i >> 6] |= 1 << (i & 63);
                refs.push(0x8000_0000 | m as u32);
                n_uni += 1;
                match first_uni {
                    None => first_uni = Some(m),
                    Some(f) if f != m => all_same_uni = false,
                    _ => {}
                }
            }
            BC::Dense => {
                all_same_uni = false;
                ne[i >> 6] |= 1 << (i & 63);
                refs.push(off16);
                if b.iter().all(|&x| x != 0) { nfm += 1; }
                let sz = b8p_write(&b, &mut payload, &mut st);
                off16 += (sz / 16) as u32;
                bricks.push(sz as u16);
            }
        }
    }
    let mut out = ChunkOut::default();
    if refs.is_empty() {
        return out;
    }
    if all_same_uni && n_uni == 512 {
        out.kind = 1;
        out.uni = first_uni.unwrap();
        return out;
    }
    out.kind = 2;
    let mut hdr = Vec::with_capacity(132 + refs.len() * 4);
    hdr.extend_from_slice(&(refs.len() as u32).to_le_bytes());
    for w in ne.iter().chain(fu.iter()) {
        hdr.extend_from_slice(&w.to_le_bytes());
    }
    for r in &refs {
        hdr.extend_from_slice(&r.to_le_bytes());
    }
    while hdr.len() % 16 != 0 {
        hdr.push(0);
    }
    st[0].extend_from_slice(&hdr);
    out.mono = hdr;
    out.mono.extend_from_slice(&payload);
    out.st = st;
    out.bricks = bricks;
    out.n_uni_bricks = n_uni;
    out.n_full_mixed = nfm;
    out.n_deferred = ndef;
    out
}

/// Region container: records of (local chunk index, kind, [uniform mat | u32 len + node bytes]).
fn region_blob(chunks: &[(u16, ChunkOut)]) -> (Vec<u8>, Streams) {
    let mut mono = Vec::new();
    let mut st: Streams = Default::default();
    for (idx, c) in chunks {
        if c.kind == 0 {
            continue;
        }
        let mut rec = Vec::new();
        rec.extend_from_slice(&idx.to_le_bytes());
        rec.push(c.kind);
        if c.kind == 1 {
            rec.push(c.uni);
        } else {
            rec.extend_from_slice(&(c.mono.len() as u32).to_le_bytes());
        }
        mono.extend_from_slice(&rec);
        st[0].extend_from_slice(&rec);
        if c.kind == 2 {
            mono.extend_from_slice(&c.mono);
            for s in 0..5 {
                st[s].extend_from_slice(&c.st[s]);
            }
        }
    }
    (mono, st)
}

// ------------------------------------------------------------------ custom order-0 rANS (ryg-style, byte renorm)
const SCALE: u32 = 12;
const MM: u32 = 1 << SCALE;
const RL: u32 = 1 << 23;
fn normalize(cnt: &[u64; 256]) -> [u32; 256] {
    let total: u64 = cnt.iter().sum();
    let mut f = [0u32; 256];
    let mut s: i64 = 0;
    for i in 0..256 {
        if cnt[i] > 0 {
            f[i] = ((cnt[i] * MM as u64) / total).max(1) as u32;
            s += f[i] as i64;
        }
    }
    let mut diff = MM as i64 - s;
    while diff != 0 {
        let i = (0..256).max_by_key(|&i| f[i]).unwrap();
        if diff > 0 {
            f[i] += diff as u32;
            diff = 0;
        } else {
            let take = (-diff).min(f[i] as i64 - 1);
            assert!(take > 0);
            f[i] -= take as u32;
            diff += take;
        }
    }
    f
}
fn rans_enc(data: &[u8], out: &mut Vec<u8>) {
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    if data.is_empty() {
        return;
    }
    let mut cnt = [0u64; 256];
    for &b in data {
        cnt[b as usize] += 1;
    }
    let freq = normalize(&cnt);
    let mut cum = [0u32; 257];
    for s in 0..256 {
        cum[s + 1] = cum[s] + freq[s];
    }
    let nsym = freq.iter().filter(|&&f| f > 0).count();
    out.extend_from_slice(&(nsym as u16).to_le_bytes());
    for s in 0..256 {
        if freq[s] > 0 {
            out.push(s as u8);
            out.extend_from_slice(&(freq[s] as u16).to_le_bytes());
        }
    }
    let mut buf: Vec<u8> = Vec::with_capacity(data.len() / 2 + 16);
    let mut x: u32 = RL;
    for &b in data.iter().rev() {
        let f = freq[b as usize];
        let xmax = ((RL >> SCALE) << 8) * f;
        while x >= xmax {
            buf.push(x as u8);
            x >>= 8;
        }
        x = ((x / f) << SCALE) + (x % f) + cum[b as usize];
    }
    buf.push((x >> 24) as u8);
    buf.push((x >> 16) as u8);
    buf.push((x >> 8) as u8);
    buf.push(x as u8);
    out.extend_from_slice(&(buf.len() as u32).to_le_bytes());
    out.extend(buf.iter().rev());
}
fn rans_dec(inp: &[u8], p: &mut usize, out: &mut Vec<u8>) {
    let rd32 = |p: &mut usize| {
        let v = u32::from_le_bytes(inp[*p..*p + 4].try_into().unwrap());
        *p += 4;
        v
    };
    let len = rd32(p) as usize;
    if len == 0 {
        return;
    }
    let nsym = u16::from_le_bytes([inp[*p], inp[*p + 1]]) as usize;
    *p += 2;
    let mut freq = [0u32; 256];
    let mut cum = [0u32; 256];
    let mut lut = vec![0u8; MM as usize];
    let mut c = 0u32;
    for _ in 0..nsym {
        let s = inp[*p] as usize;
        let f = u16::from_le_bytes([inp[*p + 1], inp[*p + 2]]) as u32;
        *p += 3;
        freq[s] = f;
        cum[s] = c;
        for k in c..c + f {
            lut[k as usize] = s as u8;
        }
        c += f;
    }
    let clen = rd32(p) as usize;
    let end = *p + clen;
    let mut q = *p;
    let mut x = u32::from_le_bytes(inp[q..q + 4].try_into().unwrap());
    q += 4;
    out.reserve(len);
    for _ in 0..len {
        let slot = x & (MM - 1);
        let s = lut[slot as usize];
        out.push(s);
        x = freq[s as usize] * (x >> SCALE) + slot - cum[s as usize];
        while x < RL {
            x = (x << 8) | inp[q] as u32;
            q += 1;
        }
    }
    debug_assert!(q <= end);
    *p = end;
}

// ------------------------------------------------------------------ codec benchmark
fn ruzstd_dec(fd: &mut ruzstd::decoding::FrameDecoder, c: &[u8], out: &mut Vec<u8>) {
    use std::io::Read;
    let mut d = ruzstd::decoding::StreamingDecoder::new_with_decoder(c, fd).unwrap();
    d.read_to_end(out).unwrap();
}
fn concat_streams(st: &Streams) -> Vec<u8> {
    let mut v = Vec::new();
    for s in st {
        v.extend_from_slice(&(s.len() as u32).to_le_bytes());
    }
    for s in st {
        v.extend_from_slice(s);
    }
    v
}

fn time_loop<F: FnMut() -> usize>(mut f: F) -> (f64, usize) {
    // returns (seconds per pass, bytes produced per pass); runs >= 0.6 s
    let t0 = Instant::now();
    let mut passes = 0;
    let mut bytes = 0;
    while passes < 2 || t0.elapsed().as_secs_f64() < 0.6 {
        bytes = f();
        passes += 1;
    }
    (t0.elapsed().as_secs_f64() / passes as f64, bytes)
}

fn codec_bench(name: &str, regions: &[(Vec<u8>, Streams)], area_m2: f64) {
    let raw: usize = regions.iter().map(|r| r.0.len()).sum();
    let splits: Vec<Vec<u8>> = regions.iter().map(|r| concat_streams(&r.1)).collect();
    let mut res: Vec<String> = Vec::new();
    let mut report = |codec: &str, comp: usize, ctime: f64, dtime: f64| {
        res.push(format!(
            "{{\"scene\":\"{}\",\"codec\":\"{}\",\"raw_bytes\":{},\"comp_bytes\":{},\"ratio\":{:.2},\"kb_per_m2\":{:.2},\"comp_mb_s\":{:.0},\"decomp_mb_s\":{:.0}}}",
            name, codec, raw, comp, raw as f64 / comp as f64, comp as f64 / area_m2 / 1024.0,
            raw as f64 / ctime / 1e6, raw as f64 / dtime / 1e6
        ));
    };
    // zstd (C library) on the monolithic in-memory image
    for &lvl in &[1, 3, 9, 19] {
        let t = Instant::now();
        let comp: Vec<Vec<u8>> = regions.iter().map(|r| zstd::bulk::compress(&r.0, lvl).unwrap()).collect();
        let ct = t.elapsed().as_secs_f64();
        let mut dec = zstd::bulk::Decompressor::new().unwrap();
        let mut buf = vec![0u8; regions.iter().map(|r| r.0.len()).max().unwrap()];
        for (c, r) in comp.iter().zip(regions) {
            let n = dec.decompress_to_buffer(c, &mut buf).unwrap();
            assert!(&buf[..n] == &r.0[..]);
        }
        let (dt, _) = time_loop(|| {
            let mut s = 0;
            for c in &comp {
                s += dec.decompress_to_buffer(c, &mut buf).unwrap();
            }
            s
        });
        report(&format!("zstd-{}", lvl), comp.iter().map(|c| c.len()).sum(), ct, dt);
        if lvl == 3 {
            // the same frames decoded by the pure-Rust ruzstd decoder
            let mut fd = ruzstd::decoding::FrameDecoder::new();
            let mut ob: Vec<u8> = Vec::new();
            for (c, r) in comp.iter().zip(regions) {
                ob.clear();
                ruzstd_dec(&mut fd, c, &mut ob);
                assert!(&ob[..] == &r.0[..]);
            }
            let (dt2, _) = time_loop(|| {
                let mut s = 0;
                for c in &comp {
                    ob.clear();
                    ruzstd_dec(&mut fd, c, &mut ob);
                    s += ob.len();
                }
                s
            });
            report("zstd-3 decoded by ruzstd", comp.iter().map(|c| c.len()).sum(), ct, dt2);
        }
    }
    // ruzstd encoder (only "Fastest" exists)
    {
        let t = Instant::now();
        let comp: Vec<Vec<u8>> = regions
            .iter()
            .map(|r| ruzstd::encoding::compress_to_vec(&r.0[..], ruzstd::encoding::CompressionLevel::Fastest))
            .collect();
        let ct = t.elapsed().as_secs_f64();
        let mut fd = ruzstd::decoding::FrameDecoder::new();
        let mut ob: Vec<u8> = Vec::new();
        for (c, r) in comp.iter().zip(regions) {
            ob.clear();
            ruzstd_dec(&mut fd, c, &mut ob);
            assert!(&ob[..] == &r.0[..]);
        }
        let (dt, _) = time_loop(|| {
            let mut s = 0;
            for c in &comp {
                ob.clear();
                ruzstd_dec(&mut fd, c, &mut ob);
                s += ob.len();
            }
            s
        });
        report("ruzstd-fastest (pure Rust enc+dec)", comp.iter().map(|c| c.len()).sum(), ct, dt);
    }
    // zstd-3 on the stream-split image
    {
        let t = Instant::now();
        let comp: Vec<Vec<u8>> = splits.iter().map(|r| zstd::bulk::compress(r, 3).unwrap()).collect();
        let ct = t.elapsed().as_secs_f64();
        let mut dec = zstd::bulk::Decompressor::new().unwrap();
        let mut buf = vec![0u8; splits.iter().map(|r| r.len()).max().unwrap()];
        let (dt, _) = time_loop(|| {
            let mut s = 0;
            for c in &comp {
                s += dec.decompress_to_buffer(c, &mut buf).unwrap();
            }
            s
        });
        report("zstd-3 stream-split", comp.iter().map(|c| c.len()).sum(), ct, dt);
    }
    // lz4_flex (pure Rust), mono and split
    for (label, src) in [("lz4_flex", regions.iter().map(|r| r.0.clone()).collect::<Vec<_>>()), ("lz4_flex stream-split", splits.clone())] {
        let t = Instant::now();
        let comp: Vec<Vec<u8>> = src.iter().map(|r| lz4_flex::block::compress_prepend_size(r)).collect();
        let ct = t.elapsed().as_secs_f64();
        for (c, r) in comp.iter().zip(&src) {
            assert!(&lz4_flex::block::decompress_size_prepended(c).unwrap() == r);
        }
        let mut buf = vec![0u8; src.iter().map(|r| r.len()).max().unwrap()];
        let (dt, _) = time_loop(|| {
            let mut s = 0;
            for (c, r) in comp.iter().zip(&src) {
                s += lz4_flex::block::decompress_into(&c[4..], &mut buf[..r.len()]).unwrap();
            }
            s
        });
        report(label, comp.iter().map(|c| c.len()).sum(), ct, dt);
    }
    // custom: stream split + order-0 rANS per stream
    {
        let t = Instant::now();
        let comp: Vec<Vec<u8>> = regions
            .iter()
            .map(|r| {
                let mut o = Vec::new();
                for s in &r.1 {
                    rans_enc(s, &mut o);
                }
                o
            })
            .collect();
        let ct = t.elapsed().as_secs_f64();
        for (c, r) in comp.iter().zip(regions) {
            let mut p = 0;
            for s in 0..5 {
                let mut o = Vec::new();
                rans_dec(c, &mut p, &mut o);
                assert!(o == r.1[s]);
            }
        }
        let mut outs: Vec<Vec<u8>> = (0..5).map(|_| Vec::new()).collect();
        let (dt, _) = time_loop(|| {
            let mut s = 0;
            for c in &comp {
                let mut p = 0;
                for k in 0..5 {
                    outs[k].clear();
                    rans_dec(c, &mut p, &mut outs[k]);
                    s += outs[k].len();
                }
            }
            s
        });
        // note: decoded bytes = split streams (smaller than mono: no 16-B padding, no refs); report vs mono raw
        report("custom split+rANS0", comp.iter().map(|c| c.len()).sum(), ct, dt);
    }
    for r in res {
        println!("{}", r);
    }
}

fn scene_regions(g: &Grid) -> (Vec<(Vec<u8>, Streams)>, Vec<ChunkOut>) {
    let mut regions = Vec::new();
    let mut all_chunks = Vec::new();
    for rz in 0..Z / 256 {
        for rx in 0..X / 256 {
            let mut chunks = Vec::new();
            for lcy in 0..Y / 64 {
                for lcz in 0..4 {
                    for lcx in 0..4 {
                        let (cx, cy, cz) = (rx * 4 + lcx, lcy, rz * 4 + lcz);
                        let cls = [BC::Dense; 512];
                        let mut fetch = |i: usize, b: &mut [u8; 512]| {
                            let (bx, bz, by) = (i & 7, (i >> 3) & 7, i >> 6);
                            for y in 0..8 {
                                for z in 0..8 {
                                    let row = Grid::idx(cx * 64 + bx * 8, cy * 64 + by * 8 + y, cz * 64 + bz * 8 + z);
                                    b[(y * 8 + z) * 8..(y * 8 + z) * 8 + 8].copy_from_slice(&g.d[row..row + 8]);
                                }
                            }
                        };
                        let c = encode_chunk(&cls, &mut fetch);
                        chunks.push(((lcx + 4 * (lcz + 4 * lcy)) as u16, c));
                    }
                }
            }
            regions.push(region_blob(&chunks));
            all_chunks.extend(chunks.into_iter().map(|c| c.1));
        }
    }
    (regions, all_chunks)
}

// ------------------------------------------------------------------ deterministic chunk-local generator
const CH: i64 = 64;
#[inline]
fn th(x: i64, z: i64) -> i64 {
    let (xf, zf) = (x as f32, z as f32);
    (128.0 + 80.0 * (fbm2(xf / 400.0, zf / 400.0, 1) - 0.5) + 12.0 * (fbm2(xf / 40.0, zf / 40.0, 2) - 0.5)) as i64
}
#[inline]
fn tdirt(x: i64, z: i64) -> i64 {
    12 + (fbm2(x as f32 / 60.0, z as f32 / 60.0, 3) * 12.0) as i64
}
#[inline]
fn twarp(x: i64, z: i64) -> f32 {
    20.0 * fbm2(x as f32 / 200.0, z as f32 / 200.0, 4)
}
#[inline]
fn strata(y: i64, w: f32) -> u8 {
    1 + (((y as f32 + w) / 24.0) as i64).rem_euclid(3) as u8
}
/// material of LOD-k voxel whose LOD0-space sample point is (xs, ys, zs), column data given
#[inline]
fn ground_mat(lod: u32, xs: i64, ys: i64, zs: i64, gy: i64, h: i64, dirt: i64, w: f32) -> u8 {
    let v = 1i64 << lod;
    if ys >= h {
        return 0;
    }
    if ys + v >= h {
        return if lod >= 2 { 7 } else { 5 };
    }
    if ys + dirt >= h {
        if f01(h3(xs, gy, zs, 5 + lod as u64)) < 0.03 { 6 } else { 4 }
    } else {
        strata(ys, w)
    }
}

struct GenOut {
    chunk: ChunkOut,
    cls: Vec<BC>,
    voxels: Option<Vec<u8>>, // full 64^3 (x + 64(z + 64y)) when verifying
}

fn gen_chunk(lod: u32, cx: i64, cy: i64, cz: i64, want_voxels: bool) -> GenOut {
    let v = 1i64 << lod;
    let defer = DEFER.load(Ordering::Relaxed);
    let m: i64 = if defer { 8 } else if lod == 0 { 3 } else { 0 };
    let w = (CH + 2 * m) as usize;
    let (x0, z0, y0) = (cx * CH, cz * CH, cy * CH); // LOD-k voxel coords
    // column tables (sample at voxel centre, LOD0 space)
    let mut hh = vec![0i64; w * w];
    let mut dd = vec![0i64; w * w];
    let mut ww = vec![0f32; w * w];
    for j in 0..w as i64 {
        for i in 0..w as i64 {
            let (gx, gz) = (x0 + i - m, z0 + j - m);
            let (xs, zs) = (gx * v + v / 2, gz * v + v / 2);
            let k = (j as usize) * w + i as usize;
            hh[k] = th(xs, zs);
            if i >= m && j >= m && i < CH + m && j < CH + m {
                dd[k] = tdirt(xs, zs);
                ww[k] = twarp(xs, zs);
            }
        }
    }
    let col = |i: i64, j: i64| ((j + m) as usize) * w + (i + m) as usize; // i,j local in [ -m, 64+m )
    let mut cls = [BC::Empty; 512];
    let mut dense = vec![0u8; (CH * CH * CH) as usize];
    // per 8x8 column tile minimum height, tiles -1..=8 (needs margin 8, only used when deferring)
    let mut tmin = [i64::MAX; 100];
    if defer {
        for j in -8..CH + 8 {
            for i in -8..CH + 8 {
                let t = (((j + 8) >> 3) * 10 + ((i + 8) >> 3)) as usize;
                tmin[t] = tmin[t].min(hh[col(i, j)]);
            }
        }
    }
    let blade_top: i64 = if lod == 0 { 16 } else if lod == 1 { v } else { 0 };
    for bi in 0..512usize {
        let (bx, bz, by) = ((bi & 7) as i64, ((bi >> 3) & 7) as i64, (bi >> 6) as i64);
        let (mut hmin, mut hmax, mut wmin, mut wmax) = (i64::MAX, i64::MIN, f32::MAX, f32::MIN);
        for j in bz * 8 - m..bz * 8 + 8 + m {
            for i in bx * 8 - m..bx * 8 + 8 + m {
                hmax = hmax.max(hh[col(i, j)]);
            }
        }
        for j in bz * 8..bz * 8 + 8 {
            for i in bx * 8..bx * 8 + 8 {
                hmin = hmin.min(hh[col(i, j)]);
                wmin = wmin.min(ww[col(i, j)]);
                wmax = wmax.max(ww[col(i, j)]);
            }
        }
        let gy0 = y0 + by * 8;
        let (ylo, yhi) = (gy0 * v + v / 2, (gy0 + 7) * v + v / 2);
        if defer {
            // hidden-full test: this brick, the one above and the 4 horizontal neighbours are all below every column top
            let mut hn = i64::MAX;
            for tj in bz - 1..=bz + 1 {
                for ti in bx - 1..=bx + 1 {
                    hn = hn.min(tmin[((tj + 1) * 10 + ti + 1) as usize]);
                }
            }
            if (gy0 + 15) * v + v / 2 + v < hn {
                cls[bi] = BC::Uni(255);
                continue;
            }
        }
        if ylo >= hmax + blade_top {
            cls[bi] = BC::Empty;
            continue;
        }
        if yhi + v + 24 < hmin {
            let (qa, qb) = (((ylo as f32 + wmin) / 24.0) as i64, ((yhi as f32 + wmax) / 24.0) as i64);
            if qa == qb {
                cls[bi] = BC::Uni(1 + qa.rem_euclid(3) as u8);
                continue;
            }
        }
        cls[bi] = BC::Dense;
        for ly in 0..8 {
            let gy = gy0 + ly;
            let ys = gy * v + v / 2;
            for lz in 0..8 {
                for lx in 0..8 {
                    let (i, j) = (bx * 8 + lx, bz * 8 + lz);
                    let c = col(i, j);
                    let mat = ground_mat(lod, (x0 + i) * v + v / 2, ys, (z0 + j) * v + v / 2, gy, hh[c], dd[c], ww[c]);
                    dense[((by * 8 + ly) * CH * CH + (bz * 8 + lz) * CH + (bx * 8 + lx)) as usize] = mat;
                }
            }
        }
    }
    // vegetation
    let mut put = |x: i64, y: i64, z: i64, mat: u8, cls: &[BC; 512], dense: &mut Vec<u8>| {
        let (lx, ly, lz) = (x - x0, y - y0, z - z0);
        if lx < 0 || ly < 0 || lz < 0 || lx >= CH || ly >= CH || lz >= CH {
            return;
        }
        let bi = ((lx >> 3) + 8 * (lz >> 3) + 64 * (ly >> 3)) as usize;
        assert!(cls[bi] == BC::Dense, "vegetation outside dense brick");
        let k = (ly * CH * CH + lz * CH + lx) as usize;
        if dense[k] == 0 {
            dense[k] = mat;
        }
    };
    if lod == 0 {
        // global (z, x) order over all columns whose blades can reach this chunk => chunking-independent
        for j in -m..CH + m {
            for i in -m..CH + m {
                let (gx, gz) = (x0 + i, z0 + j);
                if f01(h3(gx, 1, gz, 6)) >= 0.4 {
                    continue;
                }
                let base = hh[col(i, j)];
                let hsh = h3(gx, 7, gz, 6);
                let len = 4 + (hsh % 13) as i64;
                let lx = ((hsh >> 8) % 3) as i64 - 1;
                let lz = ((hsh >> 12) % 3) as i64 - 1;
                let mm = if (hsh >> 16) & 1 == 0 { 7 } else { 8 };
                let flower = f01(h3(gx, 9, gz, 6)) < 0.01;
                for k in 0..len {
                    let mat = if flower && k == len - 1 { 9 } else { mm };
                    put(gx + k * lx / 5, base + k, gz + k * lz / 5, mat, &cls, &mut dense);
                }
            }
        }
    } else if lod == 1 {
        for j in 0..CH {
            for i in 0..CH {
                let (gx, gz) = (x0 + i, z0 + j);
                let hcol = hh[col(i, j)];
                // top solid voxel index: largest gy with gy*v+v/2 < h
                let top = (hcol - v / 2 - 1).div_euclid(v);
                if f01(h3(gx, 11, gz, 6)) < 0.4 {
                    put(gx, top + 1, gz, 7, &cls, &mut dense);
                }
            }
        }
    }
    let mut fetch = |i: usize, b: &mut [u8; 512]| {
        let (bx, bz, by) = (i & 7, (i >> 3) & 7, i >> 6);
        for y in 0..8 {
            for z in 0..8 {
                let row = ((by * 8 + y) * 64 * 64 + (bz * 8 + z) * 64 + bx * 8) as usize;
                b[(y * 8 + z) * 8..(y * 8 + z) * 8 + 8].copy_from_slice(&dense[row..row + 8]);
            }
        }
    };
    let chunk = encode_chunk(&cls, &mut fetch);
    let voxels = if want_voxels {
        let mut full = dense.clone();
        for bi in 0..512usize {
            if let BC::Uni(mt) = cls[bi] {
                let (bx, bz, by) = (bi & 7, (bi >> 3) & 7, bi >> 6);
                for y in 0..8 {
                    for z in 0..8 {
                        for x in 0..8 {
                            full[(by * 8 + y) * 4096 + (bz * 8 + z) * 64 + bx * 8 + x] = mt;
                        }
                    }
                }
            }
        }
        Some(full)
    } else {
        None
    };
    GenOut { chunk, cls: cls.to_vec(), voxels }
}

/// Simple monolithic reference for LOD0 over [ax0, ax0+n) x [az0, az0+n) columns, y in [0, ny).
fn gen_reference(ax0: i64, az0: i64, n: i64, ny: i64) -> Vec<u8> {
    let mut g = vec![0u8; (n * n * ny) as usize];
    let idx = |x: i64, y: i64, z: i64| (y * n * n + (z - az0) * n + (x - ax0)) as usize;
    for z in az0..az0 + n {
        for x in ax0..ax0 + n {
            let (h, d, w) = (th(x, z), tdirt(x, z), twarp(x, z));
            for y in 0..ny {
                g[idx(x, y, z)] = ground_mat(0, x, y, z, y, h, d, w);
            }
        }
    }
    for z in az0 - 3..az0 + n + 3 {
        for x in ax0 - 3..ax0 + n + 3 {
            if f01(h3(x, 1, z, 6)) >= 0.4 {
                continue;
            }
            let base = th(x, z);
            let hsh = h3(x, 7, z, 6);
            let len = 4 + (hsh % 13) as i64;
            let lx = ((hsh >> 8) % 3) as i64 - 1;
            let lz = ((hsh >> 12) % 3) as i64 - 1;
            let mm = if (hsh >> 16) & 1 == 0 { 7 } else { 8 };
            let flower = f01(h3(x, 9, z, 6)) < 0.01;
            for k in 0..len {
                let mat = if flower && k == len - 1 { 9 } else { mm };
                let (px, py, pz) = (x + k * lx / 5, base + k, z + k * lz / 5);
                if px >= ax0 && px < ax0 + n && pz >= az0 && pz < az0 + n && py >= 0 && py < ny {
                    let i = idx(px, py, pz);
                    if g[i] == 0 {
                        g[i] = mat;
                    }
                }
            }
        }
    }
    g
}

fn gen_many(keys: &[(u32, i64, i64, i64)], threads: usize) -> Vec<ChunkOut> {
    let next = AtomicUsize::new(0);
    let mut out: Vec<ChunkOut> = vec![ChunkOut::default(); keys.len()];
    std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads)
            .map(|_| {
                s.spawn(|| {
                    let mut v = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= keys.len() {
                            break;
                        }
                        let (l, x, y, z) = keys[i];
                        v.push((i, gen_chunk(l, x, y, z, false).chunk));
                    }
                    v
                })
            })
            .collect();
        for h in hs {
            for (i, c) in h.join().unwrap() {
                out[i] = c;
            }
        }
    });
    out
}

fn hash_chunks(cs: &[ChunkOut]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for c in cs {
        fnv(&mut h, &[c.kind, c.uni]);
        fnv(&mut h, &c.mono);
    }
    h
}

fn gen_bench() -> Vec<Vec<Vec<(u32, Vec<u16>)>>> {
    // 1) seam test: chunked LOD0 vs monolithic reference, 3x3 chunk columns, y in [0,256)
    {
        let t = Instant::now();
        let (ax0, az0, n, ny) = (-64i64, 640i64, 192i64, 256i64);
        let r = gen_reference(ax0, az0, n, ny);
        let mut mism = 0u64;
        let mut total = 0u64;
        for cz in 0..3 {
            for cx in 0..3 {
                for cy in 0..4 {
                    let g = gen_chunk(0, ax0 / 64 + cx, cy, az0 / 64 + cz, true);
                    let vox = g.voxels.unwrap();
                    for y in 0..64i64 {
                        for z in 0..64i64 {
                            for x in 0..64i64 {
                                let a = vox[(y * 4096 + z * 64 + x) as usize];
                                let (gx, gy, gz) = (ax0 + cx * 64 + x, cy * 64 + y, az0 + cz * 64 + z);
                                let b = r[(gy * n * n + (gz - az0) * n + (gx - ax0)) as usize];
                                total += 1;
                                if a != b {
                                    mism += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        println!("{{\"test\":\"seam_chunked_vs_monolithic\",\"voxels\":{},\"mismatches\":{},\"secs\":{:.2}}}", total, mism, t.elapsed().as_secs_f64());
    }
    // 2) throughput per LOD, 1/2/4 threads, hash identity and order independence
    let mut pools = Vec::new();
    for lod in 0..4u32 {
        let v = 1i64 << lod;
        let ncols: i64 = if lod == 0 { 32 } else { 32 }; // chunk columns per side
        let ny = (256 / v / 64).max(1);
        let mut keys = Vec::new();
        for cz in 0..ncols {
            for cx in 0..ncols {
                for cy in 0..ny {
                    keys.push((lod, cx + 100, cy, cz - 50));
                }
            }
        }
        let side_m = ncols as f64 * 64.0 * v as f64 * 0.025;
        let area = side_m * side_m;
        let mut ref_hash = None;
        let mut out_keep = Vec::new();
        for &th_n in &[1usize, 2, 4] {
            let t = Instant::now();
            let out = gen_many(&keys, th_n);
            let secs = t.elapsed().as_secs_f64();
            let hsh = hash_chunks(&out);
            let mixed: usize = out.iter().map(|c| c.bricks.len()).sum();
            let bytes: usize = out.iter().map(|c| c.mono.len()).sum();
            let same = ref_hash.map_or(true, |r| r == hsh);
            ref_hash.get_or_insert(hsh);
            println!(
                "{{\"test\":\"gen\",\"lod\":{},\"voxel_cm\":{},\"threads\":{},\"chunks\":{},\"area_m2\":{:.0},\"secs\":{:.3},\"m2_per_s\":{:.0},\"chunks_per_s\":{:.0},\"mixed_bricks\":{},\"mixed_bricks_per_s\":{:.0},\"mixed_bricks_per_m2\":{:.1},\"b8p_bytes\":{},\"b8p_bytes_per_lod_column\":{:.2},\"full_mixed_frac\":{:.3},\"hash\":\"{:016x}\",\"hash_equal_to_1thread\":{}}}",
                lod, 2.5 * v as f64, th_n, keys.len(), area, secs, area / secs, keys.len() as f64 / secs, mixed, mixed as f64 / secs,
                mixed as f64 / area, bytes, bytes as f64 / (area / (0.025 * v as f64).powi(2)), out.iter().map(|c| c.n_full_mixed as f64).sum::<f64>() / mixed.max(1) as f64, hsh, same
            );
            out_keep = out;
        }
        // order independence: reversed key order, 3 threads, then compare per key
        let mut rk = keys.clone();
        rk.reverse();
        let mut out_r = gen_many(&rk, 3);
        out_r.reverse();
        println!("{{\"test\":\"order_independence\",\"lod\":{},\"equal\":{}}}", lod, hash_chunks(&out_r) == ref_hash.unwrap());
        // pool of chunk-column contents for the allocator simulation
        let mut pool = Vec::new();
        for c in 0..(ncols * ncols) as usize {
            let mut colv = Vec::new();
            for y in 0..ny as usize {
                let ch = &out_keep[c * ny as usize + y];
                if ch.kind == 2 {
                    colv.push((ch.mono.len() as u32, ch.bricks.clone()));
                }
            }
            pool.push(colv);
        }
        pools.push(pool);
    }
    pools
}

// ------------------------------------------------------------------ allocator simulation
trait Alloc {
    fn alloc(&mut self, sz: u64) -> u64;
    fn free(&mut self, off: u64, sz: u64);
    fn reserved(&self) -> u64; // bytes the backing GPU buffer must have
}
struct BestFit {
    by_size: BTreeSet<(u64, u64)>,
    by_off: BTreeMap<u64, u64>,
    top: u64,
    hw: u64,
    gran: u64,
}
impl BestFit {
    fn new(gran: u64) -> Self {
        BestFit { by_size: BTreeSet::new(), by_off: BTreeMap::new(), top: 0, hw: 0, gran }
    }
}
impl Alloc for BestFit {
    fn alloc(&mut self, sz: u64) -> u64 {
        let sz = sz.div_ceil(self.gran) * self.gran;
        if let Some(&(bs, bo)) = self.by_size.range((sz, 0)..).next() {
            self.by_size.remove(&(bs, bo));
            self.by_off.remove(&bo);
            if bs > sz {
                self.by_size.insert((bs - sz, bo + sz));
                self.by_off.insert(bo + sz, bs - sz);
            }
            return bo;
        }
        let o = self.top;
        self.top += sz;
        self.hw = self.hw.max(self.top);
        o
    }
    fn free(&mut self, mut off: u64, sz: u64) {
        let mut sz = sz.div_ceil(self.gran) * self.gran;
        if let Some((&po, &ps)) = self.by_off.range(..off).next_back() {
            if po + ps == off {
                self.by_off.remove(&po);
                self.by_size.remove(&(ps, po));
                off = po;
                sz += ps;
            }
        }
        if let Some(&ns) = self.by_off.get(&(off + sz)) {
            self.by_off.remove(&(off + sz));
            self.by_size.remove(&(ns, off + sz));
            sz += ns;
        }
        if off + sz == self.top {
            self.top = off;
        } else {
            self.by_off.insert(off, sz);
            self.by_size.insert((sz, off));
        }
    }
    fn reserved(&self) -> u64 {
        self.hw
    }
}
struct Buddy {
    free: Vec<BTreeSet<u64>>, // per order
    min_log: u32,
    hw: u64,
}
impl Buddy {
    fn new(min_log: u32) -> Self {
        let mut f = vec![BTreeSet::new(); 48];
        f[40].insert(0);
        Buddy { free: f, min_log, hw: 0 }
    }
    fn order(&self, sz: u64) -> usize {
        (64 - (sz.max(1) - 1).leading_zeros()).max(self.min_log) as usize
    }
}
impl Alloc for Buddy {
    fn alloc(&mut self, sz: u64) -> u64 {
        let o = self.order(sz);
        let mut k = o;
        while self.free[k].is_empty() {
            k += 1;
        }
        let off = *self.free[k].iter().next().unwrap();
        self.free[k].remove(&off);
        while k > o {
            k -= 1;
            self.free[k].insert(off + (1u64 << k));
        }
        self.hw = self.hw.max(off + (1u64 << o));
        off
    }
    fn free(&mut self, mut off: u64, sz: u64) {
        let mut k = self.order(sz);
        while k < 40 {
            let b = off ^ (1u64 << k);
            if self.free[k].remove(&b) {
                off = off.min(b);
                k += 1;
            } else {
                break;
            }
        }
        self.free[k].insert(off);
    }
    fn reserved(&self) -> u64 {
        self.hw
    }
}
/// Per-brick slab: one size class per 16-B granule count, 64 KiB pages, lowest page id first, page returned when empty.
struct Slab {
    nonfull: BTreeMap<u64, BTreeSet<u32>>, // class bytes -> pages with free slots
    used: Vec<(u64, u32)>,                  // per page id: (class, used slots)
    free_pages: BTreeSet<u32>,
    next_page: u32,
    pages_live: u64,
    pages_hw: u64,
}
const PAGE: u64 = 65536;
impl Slab {
    fn new() -> Self {
        Slab { nonfull: BTreeMap::new(), used: Vec::new(), free_pages: BTreeSet::new(), next_page: 0, pages_live: 0, pages_hw: 0 }
    }
    fn alloc(&mut self, sz: u64) -> (u64, u32) {
        let c = sz.div_ceil(16) * 16;
        let cap = (PAGE / c) as u32;
        let set = self.nonfull.entry(c).or_default();
        if let Some(&id) = set.iter().next() {
            let u = &mut self.used[id as usize];
            u.1 += 1;
            if u.1 == cap {
                set.remove(&id);
            }
            return (c, id);
        }
        let id = if let Some(&f) = self.free_pages.iter().next() {
            self.free_pages.remove(&f);
            f
        } else {
            self.next_page += 1;
            self.used.push((0, 0));
            self.next_page - 1
        };
        self.used[id as usize] = (c, 1);
        if cap > 1 {
            set.insert(id);
        }
        self.pages_live += 1;
        self.pages_hw = self.pages_hw.max(self.pages_live);
        (c, id)
    }
    fn free(&mut self, c: u64, id: u32) {
        let cap = (PAGE / c) as u32;
        let u = &mut self.used[id as usize];
        let was_full = u.1 == cap;
        u.1 -= 1;
        let set = self.nonfull.get_mut(&c).unwrap();
        if u.1 == 0 {
            set.remove(&id);
            self.free_pages.insert(id);
            self.pages_live -= 1;
        } else if was_full {
            set.insert(id);
        }
    }
}

fn alloc_sim(pools: &[Vec<Vec<(u32, Vec<u16>)>>], r0: f64, label: &str) {
    // LOD k covers [r0*2^(k-1), r0*2^k) for k>=1 and [0, r0) for k=0 (voxel >= q px convention);
    // chunk column side at LOD k = 1.6 m * 2^k. 4 LOD levels simulated (to 8 r0).
    let mut rng = Rng(12345);
    let mut pos = (0.0f64, 0.0f64);
    let mut heading = 0.0f64;
    let speed = 8.0; // m/s sprint
    let dt = 0.1;
    let steps = 30000; // 3000 s, 24 km
    #[derive(Clone)]
    struct Res {
        size: u64,
        bricks: Vec<u16>,
        bf: u64,
        bd: u64,
        slab: Vec<(u64, u32)>,
    }
    let mut resident: BTreeMap<(u32, i64, i64, u8), Res> = BTreeMap::new();
    let mut edited: BTreeMap<(u32, i64, i64, u8), f64> = BTreeMap::new();
    let mut bf = BestFit::new(16);
    let mut bd = Buddy::new(8);
    let mut sl = Slab::new();
    let (mut live, mut live_peak, mut live_bricks_peak) = (0u64, 0u64, 0u64);
    let mut live_bricks = 0u64;
    let mut lbb: u64 = 0;
    let mut lbb_peak: u64 = 0;
    let mut ops = 0u64;
    let mut peak_ratio_bf = 0.0f64;
    let content = |lod: u32, i: i64, j: i64| -> &Vec<(u32, Vec<u16>)> {
        let p = &pools[lod as usize];
        let h = h3(i, lod as i64, j, 77);
        &p[(h % p.len() as u64) as usize]
    };
    let mut add = |key: (u32, i64, i64, u8), size: u64, bricks: Vec<u16>, resident: &mut BTreeMap<_, Res>, bf: &mut BestFit, bd: &mut Buddy, sl: &mut Slab, live: &mut u64, live_bricks: &mut u64| {
        let a = bf.alloc(size);
        let b = bd.alloc(size);
        let s: Vec<(u64, u32)> = bricks.iter().map(|&x| sl.alloc(x as u64)).collect();
        *live += size;
        *live_bricks += bricks.len() as u64;
        resident.insert(key, Res { size, bricks, bf: a, bd: b, slab: s });
    };
    let remove = |key: &(u32, i64, i64, u8), resident: &mut BTreeMap<_, Res>, bf: &mut BestFit, bd: &mut Buddy, sl: &mut Slab, live: &mut u64, live_bricks: &mut u64| {
        let r = resident.remove(key).unwrap();
        bf.free(r.bf, r.size);
        bd.free(r.bd, r.size);
        for (c, id) in r.slab {
            sl.free(c, id);
        }
        *live -= r.size;
        *live_bricks -= r.bricks.len() as u64;
    };
    for step in 0..steps {
        heading += (rng.f() as f64 - 0.5) * 0.3;
        pos.0 += heading.cos() * speed * dt;
        pos.1 += heading.sin() * speed * dt;
        if step % 3000 == 2999 {
            // fast travel 1-5 km
            let a = rng.f() as f64 * 6.283;
            let d = 1000.0 + rng.f() as f64 * 4000.0;
            pos.0 += a.cos() * d;
            pos.1 += a.sin() * d;
        }
        // wanted set
        let mut want: BTreeSet<(u32, i64, i64)> = BTreeSet::new();
        for lod in 0..4u32 {
            let side = 1.6 * (1u64 << lod) as f64;
            let (rin, rout) = if lod == 0 { (0.0, r0) } else { (r0 * (1u64 << (lod - 1)) as f64, r0 * (1u64 << lod) as f64) };
            let (ci, cj) = ((pos.0 / side).floor() as i64, (pos.1 / side).floor() as i64);
            let rc = (rout / side).ceil() as i64 + 1;
            for j in cj - rc..=cj + rc {
                for i in ci - rc..=ci + rc {
                    let (dx, dz) = ((i as f64 + 0.5) * side - pos.0, (j as f64 + 0.5) * side - pos.1);
                    let d = (dx * dx + dz * dz).sqrt();
                    if d >= rin - side * 0.5 && d < rout + side * 0.5 {
                        want.insert((lod, i, j));
                    }
                }
            }
        }
        // evict
        let gone: Vec<_> = resident.keys().filter(|k| !want.contains(&(k.0, k.1, k.2))).cloned().collect();
        for k in gone {
            remove(&k, &mut resident, &mut bf, &mut bd, &mut sl, &mut live, &mut live_bricks);
            ops += 1;
        }
        // load
        for &(lod, i, j) in &want {
            let cs = content(lod, i, j);
            for (y, (size, bricks)) in cs.iter().enumerate() {
                let key = (lod, i, j, y as u8);
                if resident.contains_key(&key) {
                    continue;
                }
                let f = edited.get(&key).cloned().unwrap_or(1.0);
                let nb: Vec<u16> = bricks.iter().map(|&b| ((b as f64 * f) as u64).div_ceil(16).min(70) as u16 * 16).collect();
                let sz = 144 + nb.iter().map(|&b| b as u64).sum::<u64>() + 4 * nb.len() as u64;
                add(key, sz, nb, &mut resident, &mut bf, &mut bd, &mut sl, &mut live, &mut live_bricks);
                ops += 1;
            }
        }
        // destruction: 5% of steps, COW-rewrite 1-8 LOD0 chunks near the camera with grown size
        let eprob: f32 = std::env::var("EDIT_P").ok().and_then(|v| v.parse().ok()).unwrap_or(0.05);
        let (glo, ghi): (f64, f64) = if std::env::var("STORM").is_ok() { (0.4, 2.2) } else { (0.9, 1.5) };
        if rng.f() < eprob {
            let n = 1 + (rng.next() % 8) as i64;
            let (ci, cj) = ((pos.0 / 1.6).floor() as i64, (pos.1 / 1.6).floor() as i64);
            for _ in 0..n {
                let (i, j) = (ci + rng.range(-6, 7), cj + rng.range(-6, 7));
                let ys: Vec<u8> = resident.range((0, i, j, 0)..=(0, i, j, 255)).map(|(k, _)| k.3).collect();
                for y in ys {
                    let key = (0u32, i, j, y);
                    let f = edited.get(&key).cloned().unwrap_or(1.0) * (0.9 + rng.f() as f64 * 0.6);
                    let f = f.min(3.0);
                    edited.insert(key, f);
                    let old = resident.get(&key).unwrap().clone();
                    let nb: Vec<u16> = old.bricks.iter().map(|&b| ((b as f64 * (glo + rng.f() as f64 * (ghi - glo))) as u64).div_ceil(16).clamp(1, 70) as u16 * 16).collect();
                    let sz = 144 + nb.iter().map(|&b| b as u64).sum::<u64>() + 4 * nb.len() as u64;
                    // COW: allocate new before freeing old
                    let a = bf.alloc(sz);
                    let b = bd.alloc(sz);
                    let s: Vec<(u64, u32)> = nb.iter().map(|&x| sl.alloc(x as u64)).collect();
                    remove(&key, &mut resident, &mut bf, &mut bd, &mut sl, &mut live, &mut live_bricks);
                    live += sz;
                    live_bricks += nb.len() as u64;
                    resident.insert(key, Res { size: sz, bricks: nb, bf: a, bd: b, slab: s });
                    ops += 2;
                }
            }
        }
        if step % 50 == 0 { lbb = resident.values().map(|r| r.bricks.iter().map(|&b| b as u64).sum::<u64>()).sum();
        lbb_peak = lbb_peak.max(lbb); }
        live_peak = live_peak.max(live);
        live_bricks_peak = live_bricks_peak.max(live_bricks);
        if step > 1000 {
            peak_ratio_bf = peak_ratio_bf.max(bf.top as f64 / live as f64);
        }
    }
    let gb = |x: u64| x as f64 / 1048576.0;
    println!(
        "{{\"test\":\"alloc\",\"case\":\"{}\",\"r0_m\":{},\"steps\":{},\"ops\":{},\"live_peak_MiB\":{:.1},\"live_end_MiB\":{:.1},\"bestfit16_reserved_MiB\":{:.1},\"bestfit_overhead\":{:.3},\"bestfit_worst_top_over_live\":{:.3},\"buddy256_reserved_MiB\":{:.1},\"buddy_overhead\":{:.3},\"slab64k_pages_hw_MiB\":{:.1},\"slab_overhead_vs_brick_bytes\":{:.3},\"live_brick_bytes_peak_MiB\":{:.1},\"slab_end_pages_MiB\":{:.1},\"fixed512_per_brick_MiB\":{:.1},\"live_bricks_peak\":{}}}",
        label, r0, steps, ops, gb(live_peak), gb(live), gb(bf.reserved()), bf.reserved() as f64 / live_peak as f64, peak_ratio_bf,
        gb(bd.reserved()), bd.reserved() as f64 / live_peak as f64, gb(sl.pages_hw * PAGE), (sl.pages_hw * PAGE) as f64 / lbb_peak as f64, gb(lbb_peak),
        gb(sl.pages_live * PAGE), gb(live_bricks_peak * (512 + 16) + 0), live_bricks_peak
    );
}

fn defer_bench() {
    // correctness: every deferred brick must be completely full in the non-deferred generation
    let (ax0, az0) = (-64i64, 640i64);
    let mut bad = 0u64;
    let mut ndef = 0u64;
    for cz in 0..3 {
        for cx in 0..3 {
            for cy in 0..4 {
                DEFER.store(false, Ordering::Relaxed);
                let full = gen_chunk(0, ax0 / 64 + cx, cy, az0 / 64 + cz, true).voxels.unwrap();
                DEFER.store(true, Ordering::Relaxed);
                let d = gen_chunk(0, ax0 / 64 + cx, cy, az0 / 64 + cz, true);
                for bi in 0..512usize {
                    if d.cls[bi] == BC::Uni(255) {
                        ndef += 1;
                        let (bx, bz, by) = (bi & 7, (bi >> 3) & 7, bi >> 6);
                        for y in 0..8 { for z in 0..8 { for x in 0..8 {
                            if full[(by * 8 + y) * 4096 + (bz * 8 + z) * 64 + bx * 8 + x] == 0 { bad += 1; }
                        }}}
                        // neighbours must be full as well (hidden): check the 6 neighbours inside this chunk
                        for (dx, dy, dz) in [(1i64,0i64,0i64),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)] {
                            let (nx, ny, nz) = (bx as i64 + dx, by as i64 + dy, bz as i64 + dz);
                            if nx < 0 || ny < 0 || nz < 0 || nx > 7 || ny > 7 || nz > 7 { continue; }
                            for y in 0..8 { for z in 0..8 { for x in 0..8 {
                                if full[((ny * 8 + y) * 4096 + (nz * 8 + z) * 64 + nx * 8 + x) as usize] == 0 { bad += 1; }
                            }}}
                        }
                    }
                }
            }
        }
    }
    println!("{{\"test\":\"defer_hidden_full_check\",\"deferred_bricks\":{},\"non_solid_voxels_found\":{}}}", ndef, bad);
    let ncols = 32i64;
    let mut keys = Vec::new();
    for cz in 0..ncols { for cx in 0..ncols { for cy in 0..4 { keys.push((0u32, cx + 100, cy, cz - 50)); } } }
    let area = (ncols as f64 * 1.6).powi(2);
    for &thn in &[1usize, 4] {
        DEFER.store(true, Ordering::Relaxed);
        let t = Instant::now();
        let out = gen_many(&keys, thn);
        let secs = t.elapsed().as_secs_f64();
        let mixed: usize = out.iter().map(|c| c.bricks.len()).sum();
        let deferred: u64 = out.iter().map(|c| c.n_deferred as u64).sum();
        let bytes: usize = out.iter().map(|c| c.mono.len()).sum();
        println!("{{\"test\":\"gen_defer_hidden\",\"lod\":0,\"threads\":{},\"secs\":{:.3},\"m2_per_s\":{:.0},\"mixed_bricks_per_m2\":{:.1},\"deferred_bricks_per_m2\":{:.1},\"b8p_bytes_per_lod_column\":{:.2},\"full_mixed_frac\":{:.3}}}",
            thn, secs, area / secs, mixed as f64 / area, deferred as f64 / area, bytes as f64 / (area * 1600.0),
            out.iter().map(|c| c.n_full_mixed as f64).sum::<f64>() / mixed.max(1) as f64);
    }
    DEFER.store(false, Ordering::Relaxed);
}

fn genrep() {
    let ncols = 32i64;
    let mut keys = Vec::new();
    for cz in 0..ncols { for cx in 0..ncols { for cy in 0..4 { keys.push((0u32, cx + 100, cy, cz - 50)); } } }
    let area = (ncols as f64 * 1.6).powi(2);
    for rep in 0..3 {
        for &d in &[false, true] {
            for &thn in &[1usize, 4] {
                DEFER.store(d, Ordering::Relaxed);
                let t = Instant::now();
                let out = gen_many(&keys, thn);
                let secs = t.elapsed().as_secs_f64();
                let h = hash_chunks(&out);
                println!("{{\"test\":\"genrep\",\"rep\":{},\"defer\":{},\"threads\":{},\"m2_per_s\":{:.0},\"hash\":\"{:016x}\"}}", rep, d, thn, area / secs, h);
            }
        }
    }
    DEFER.store(false, Ordering::Relaxed);
}

/// Compressed size of generator output per LOD, per-region (4x4x4 chunks) and per-chunk frames, defer off/on.
fn gencodec() {
    let ncols = 32i64;
    for lod in 0..4u32 {
        for &d in &[false, true] {
            if d && lod > 0 { continue; }
            DEFER.store(d, Ordering::Relaxed);
            let mut keys = Vec::new();
            for cz in 0..ncols { for cx in 0..ncols { for cy in 0..4 { keys.push((lod, cx + 100, cy, cz - 50)); } } }
            let out = gen_many(&keys, 4);
            // group into regions of 4x4x4 chunks
            let mut regs: std::collections::BTreeMap<(i64, i64, i64), Vec<(u16, ChunkOut)>> = Default::default();
            for (k, c) in keys.iter().zip(out.iter()) {
                let (_, x, y, z) = *k;
                let r = (x.div_euclid(4), y.div_euclid(4), z.div_euclid(4));
                let idx = (x.rem_euclid(4) + 4 * z.rem_euclid(4) + 16 * y.rem_euclid(4)) as u16;
                regs.entry(r).or_default().push((idx, c.clone()));
            }
            let mut raw = 0usize; let mut c_reg = 0usize; let mut c_split = 0usize; let mut c_chunk = 0usize; let mut c_lz4 = 0usize;
            let mut dtime = 0.0f64;
            for (_, v) in regs.iter() {
                let (mono, st) = region_blob(v);
                raw += mono.len();
                let cm = zstd::bulk::compress(&mono, 3).unwrap();
                c_reg += cm.len();
                let mut dec = zstd::bulk::Decompressor::new().unwrap();
                let mut buf = vec![0u8; mono.len()];
                let t = Instant::now();
                for _ in 0..5 { dec.decompress_to_buffer(&cm, &mut buf).unwrap(); }
                dtime += t.elapsed().as_secs_f64() / 5.0;
                assert!(buf == mono);
                c_split += zstd::bulk::compress(&concat_streams(&st), 3).unwrap().len();
                c_lz4 += lz4_flex::block::compress_prepend_size(&mono).len();
                for (_, c) in v { if c.kind == 2 { c_chunk += zstd::bulk::compress(&c.mono, 3).unwrap().len() + 8; } else if c.kind == 1 { c_chunk += 2; } }
            }
            let s = 0.025 * (1u64 << lod) as f64;
            let area = (ncols as f64 * 64.0 * s).powi(2);
            let cols = area / (s * s);
            println!("{{\"test\":\"gencodec\",\"lod\":{},\"defer\":{},\"area_m2\":{:.0},\"raw_B_per_col\":{:.2},\"zstd3_region_B_per_col\":{:.2},\"zstd3_split_B_per_col\":{:.2},\"zstd3_per_chunk_B_per_col\":{:.2},\"lz4_region_B_per_col\":{:.2},\"ratio_region\":{:.2},\"zstd3_region_KB_per_m2\":{:.3},\"zstd3_split_KB_per_m2\":{:.3},\"raw_KB_per_m2\":{:.3},\"zstd_decode_MB_s_1t\":{:.0}}}",
                lod, d, area, raw as f64 / cols, c_reg as f64 / cols, c_split as f64 / cols, c_chunk as f64 / cols, c_lz4 as f64 / cols,
                raw as f64 / c_reg as f64, c_reg as f64 / area / 1024.0, c_split as f64 / area / 1024.0, raw as f64 / area / 1024.0, raw as f64 / dtime / 1e6);
            if d {
                let mixed: usize = out.iter().map(|c| c.bricks.len()).sum();
                let deferred: u64 = out.iter().map(|c| c.n_deferred as u64).sum();
                println!("{{\"test\":\"gencodec_defer_stats\",\"lod\":0,\"mixed_bricks_per_m2\":{:.1},\"deferred_bricks_per_m2\":{:.1},\"b8p_bytes_per_lod_column\":{:.2}}}",
                    mixed as f64 / area, deferred as f64 / area, raw as f64 / cols);
            }
        }
    }
    DEFER.store(false, Ordering::Relaxed);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mode = args.get(1).map(|s| s.as_str()).unwrap_or("all");
    if mode == "codec" || mode == "all" {
        for (name, f) in [
            ("terrain", scene_terrain as fn(&mut Grid)),
            ("buildings", scene_buildings),
            ("rubble", scene_rubble),
            ("foliage", scene_foliage),
        ] {
            let mut g = Grid::new();
            f(&mut g);
            let (regions, chunks) = scene_regions(&g);
            drop(g);
            let mem: usize = chunks.iter().map(|c| c.mono.len()).sum();
            let nb: usize = chunks.iter().map(|c| c.bricks.len()).sum();
            let nodes = chunks.iter().filter(|c| c.kind == 2).count();
            let area = (X as f64 * 0.025) * (Z as f64 * 0.025);
            println!(
                "{{\"scene\":\"{}\",\"in_memory_bytes\":{},\"kb_per_m2_mem\":{:.1},\"node_chunks\":{},\"mixed_bricks\":{},\"mean_mixed_brick_B\":{:.1},\"mean_node_chunk_KiB\":{:.2}}}",
                name, mem, mem as f64 / area / 1024.0, nodes, nb,
                chunks.iter().flat_map(|c| c.bricks.iter()).map(|&b| b as f64).sum::<f64>() / nb as f64,
                mem as f64 / nodes as f64 / 1024.0
            );
            codec_bench(name, &regions, area);
        }
    }
    if mode == "defer" { defer_bench(); }
    if mode == "genrep" { genrep(); }
    if mode == "gencodec" { gencodec(); }
    if mode == "allocstorm" { let pools = gen_bench(); for (r0, label) in [(34.0, "MID r0=34m storm")] { alloc_sim(&pools, r0, label); } }
    if mode == "gen" || mode == "alloc" || mode == "all" {
        let pools = gen_bench();
        if mode != "gen" {
            for (r0, label) in [(17.0, "LOW r0=17m"), (34.0, "MID r0=34m"), (68.0, "HIGH r0=68m")] {
                alloc_sim(&pools, r0, label);
            }
        }
    }
}
