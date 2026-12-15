// Throwaway prototype: minimal PNG encoder (std only): stored-deflate and fixed-Huffman greedy LZ77.
use std::time::Instant;

fn crc_table() -> [u32; 256] {
    let mut t = [0u32; 256];
    for n in 0..256u32 { let mut c = n; for _ in 0..8 { c = if c & 1 != 0 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 }; } t[n as usize] = c; }
    t
}
fn crc32(t: &[u32; 256], parts: &[&[u8]]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for p in parts { for &b in *p { c = t[((c ^ b as u32) & 0xFF) as usize] ^ (c >> 8); } }
    c ^ 0xFFFF_FFFF
}
fn adler32(d: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for ch in d.chunks(5552) { for &x in ch { a += x as u32; b += a; } a %= 65521; b %= 65521; }
    (b << 16) | a
}
struct Bits { out: Vec<u8>, acc: u64, n: u32 }
impl Bits {
    fn put(&mut self, v: u32, n: u32) { self.acc |= (v as u64) << self.n; self.n += n; while self.n >= 8 { self.out.push(self.acc as u8); self.acc >>= 8; self.n -= 8; } }
    fn put_rev(&mut self, code: u32, n: u32) { let mut r = 0; for i in 0..n { r |= ((code >> i) & 1) << (n - 1 - i); } self.put(r, n); }
    fn flush(&mut self) { if self.n > 0 { self.out.push(self.acc as u8); self.acc = 0; self.n = 0; } }
}
// fixed Huffman literal/length codes (RFC 1951 3.2.6)
fn put_lit(b: &mut Bits, v: u32) {
    match v { 0..=143 => b.put_rev(0x30 + v, 8), 144..=255 => b.put_rev(0x190 + v - 144, 9), 256..=279 => b.put_rev(v - 256, 7), _ => b.put_rev(0xC0 + v - 280, 8) }
}
const LBASE: [u16; 29] = [3,4,5,6,7,8,9,10,11,13,15,17,19,23,27,31,35,43,51,59,67,83,99,115,131,163,195,227,258];
const LEXT: [u8; 29] = [0,0,0,0,0,0,0,0,1,1,1,1,2,2,2,2,3,3,3,3,4,4,4,4,5,5,5,5,0];
const DBASE: [u16; 30] = [1,2,3,4,5,7,9,13,17,25,33,49,65,97,129,193,257,385,513,769,1025,1537,2049,3073,4097,6145,8193,12289,16385,24577];
const DEXT: [u8; 30] = [0,0,0,0,1,1,2,2,3,3,4,4,5,5,6,6,7,7,8,8,9,9,10,10,11,11,12,12,13,13];
fn put_match(b: &mut Bits, len: usize, dist: usize) {
    let li = LBASE.iter().rposition(|&x| x as usize <= len).unwrap();
    put_lit(b, 257 + li as u32); b.put((len - LBASE[li] as usize) as u32, LEXT[li] as u32);
    let di = DBASE.iter().rposition(|&x| x as usize <= dist).unwrap();
    b.put_rev(di as u32, 5); b.put((dist - DBASE[di] as usize) as u32, DEXT[di] as u32);
}
fn deflate_fixed(d: &[u8]) -> Vec<u8> {
    let mut b = Bits { out: Vec::with_capacity(d.len() / 2), acc: 0, n: 0 };
    b.put(1, 1); b.put(1, 2); // BFINAL, fixed huffman
    const HB: usize = 15; let mut head = vec![usize::MAX; 1 << HB];
    let mut i = 0;
    while i < d.len() {
        let mut best = (0usize, 0usize);
        if i + 3 <= d.len() {
            let h = ((d[i] as u32) | (d[i + 1] as u32) << 8 | (d[i + 2] as u32) << 16).wrapping_mul(2654435761) >> (32 - HB);
            let cand = head[h as usize]; head[h as usize] = i;
            if cand != usize::MAX && i - cand <= 32768 {
                let max = (d.len() - i).min(258);
                let mut l = 0; while l < max && d[cand + l] == d[i + l] { l += 1; }
                if l >= 3 { best = (l, i - cand); }
            }
        }
        if best.0 >= 3 { put_match(&mut b, best.0, best.1); i += best.0; } else { put_lit(&mut b, d[i] as u32); i += 1; }
    }
    put_lit(&mut b, 256); b.flush(); b.out
}
fn deflate_stored(d: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(d.len() + d.len() / 65535 * 5 + 5);
    let n = d.chunks(65535).count();
    for (k, c) in d.chunks(65535).enumerate() {
        o.push(if k + 1 == n { 1 } else { 0 });
        o.extend_from_slice(&(c.len() as u16).to_le_bytes()); o.extend_from_slice(&(!(c.len() as u16)).to_le_bytes());
        o.extend_from_slice(c);
    }
    o
}
fn encode_png(rgb: &[u8], w: usize, h: usize, fixed: bool) -> Vec<u8> {
    let t = crc_table();
    // filter: Sub (1) on every row
    let mut raw = Vec::with_capacity((w * 3 + 1) * h);
    for y in 0..h { raw.push(1u8); let row = &rgb[y * w * 3..(y + 1) * w * 3]; for x in 0..w * 3 { raw.push(if x >= 3 { row[x].wrapping_sub(row[x - 3]) } else { row[x] }); } }
    let mut z = vec![0x78, 0x01];
    z.extend(if fixed { deflate_fixed(&raw) } else { deflate_stored(&raw) });
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
    let mut chunk = |ty: &[u8], data: &[u8], png: &mut Vec<u8>| {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes()); png.extend_from_slice(ty); png.extend_from_slice(data);
        png.extend_from_slice(&crc32(&t, &[ty, data]).to_be_bytes());
    };
    let mut ihdr = Vec::new(); ihdr.extend_from_slice(&(w as u32).to_be_bytes()); ihdr.extend_from_slice(&(h as u32).to_be_bytes()); ihdr.extend_from_slice(&[8, 2, 0, 0, 0]);
    chunk(b"IHDR", &ihdr, &mut png); chunk(b"IDAT", &z, &mut png); chunk(b"IEND", &[], &mut png);
    png
}
fn main() {
    let (w, h) = (1280usize, 720usize);
    let mut s = 0x1234_5678u64;
    let mut rnd = || { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s };
    // "render-like": smooth sky gradient top, blocky voxel-ish shaded surfaces bottom with mild noise
    let mut img = vec![0u8; w * h * 3];
    for y in 0..h { for x in 0..w {
        let i = (y * w + x) * 3;
        if y < h / 2 { img[i] = (90 + y / 8) as u8; img[i + 1] = (140 + y / 10) as u8; img[i + 2] = 230; }
        else { let blk = ((x / 12) * 31 + (y / 12) * 17) % 40; let n = (rnd() % 6) as usize;
               img[i] = (70 + blk + n) as u8; img[i + 1] = (60 + blk / 2 + n) as u8; img[i + 2] = (40 + n) as u8; }
    }}
    let noise: Vec<u8> = (0..w * h * 3).map(|_| rnd() as u8).collect();
    for (name, im) in [("render-like", &img), ("white-noise", &noise)] {
        for fixed in [false, true] {
            let t = Instant::now(); let p = encode_png(im, w, h, fixed); let dt = t.elapsed().as_secs_f64();
            let f = format!("{}_{}.png", name, if fixed { "fixed" } else { "stored" });
            std::fs::write(&f, &p).unwrap();
            println!("{name} {}x{} {}: {} bytes ({:.3} of raw), {:.2} ms", w, h, if fixed { "fixed-huffman LZ77" } else { "stored" }, p.len(), p.len() as f64 / (w * h * 3) as f64, dt * 1e3);
        }
    }
    std::fs::write("render-like.raw", &img).unwrap();
}
