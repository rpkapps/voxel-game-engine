// Throwaway SYNTHESIS copy of the destruction critic prototype, extended with report 01 traversal modes 5/6 (not for the repo).
// Original header follows. Throwaway critic prototype (not for the repo). Question: what happens to report 02's AADF-accelerated
// traversal while destruction INSERTS geometry into previously empty space (rubble bake-back, debris piles,
// moving fragments registered NAADF-style)? Derived from report 02's trace_bench (same world generator,
// same brick/cell-mask kernel), extended with 02's actual two-level layout: 32^3-voxel sectors with a
// 6x5-bit AADF (cap 31 sectors), 8^3 bricks with a sector-bounded AADF (cap 3), 4^3 cell mask in bricks.
// Experiment: world W0 (terrain+grass+rubble field) and W1 = W0 + a 10 m radius, 3 m high porous rubble pile.
// Sector AADFs for W1 are evaluated (a) rebuilt (steady state), (b) after NAADF's published reset policy
// (all AADFs within 63^3 sectors of any sector that turned non-empty are reset), (c) after an exact
// minimal reset (only empty sectors whose old box contains a new sector). All variants must give
// identical hits (checked against T4 and plain brick DDA).
use std::sync::Arc;
use std::thread;

const WX: usize = 4096; const WY: usize = 512; const WZ: usize = 4096;
const BX: usize = WX / 8; const BY: usize = WY / 8; const BZ: usize = WZ / 8;
const SX: usize = BX / 4; const SY: usize = BY / 4; const SZ: usize = BZ / 4;
const SITE: [usize; 2] = [2900, 2900]; const PILE_R: f32 = 400.0; const PILE_H: f32 = 120.0;

fn hash(mut x: u64) -> u64 { x = x.wrapping_add(0x9E3779B97F4A7C15); x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9); x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB); x ^ (x >> 31) }
fn rnd(x: i64, z: i64, s: u64) -> f32 { (hash((x as u64).wrapping_mul(73856093) ^ (z as u64).wrapping_mul(83492791) ^ s.wrapping_mul(0x51ED27)) >> 40) as f32 / (1u64 << 24) as f32 }
fn vnoise2(x: f32, z: f32, s: u64) -> f32 {
    let (xi, zi) = (x.floor() as i64, z.floor() as i64); let (fx, fz) = (x - x.floor(), z - z.floor());
    let (ux, uz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let (a, b, c, d) = (rnd(xi, zi, s), rnd(xi + 1, zi, s), rnd(xi, zi + 1, s), rnd(xi + 1, zi + 1, s));
    let ab = a + (b - a) * ux; ab + ((c + (d - c) * ux) - ab) * uz
}
fn fbm(x: f32, z: f32, s: u64, oct: u32) -> f32 { let (mut a, mut f, mut v) = (0.5, 1.0, 0.0); for o in 0..oct { v += a * (vnoise2(x * f, z * f, s + o as u64) - 0.5); a *= 0.5; f *= 2.0; } v }
#[inline] fn bidx(x: usize, y: usize, z: usize) -> usize { x + BX * (y + BY * z) }
#[inline] fn sidx(x: usize, y: usize, z: usize) -> usize { x + SX * (y + SY * z) }

struct World { grid: Vec<u32>, bricks: Vec<[u64; 8]>, cellmask: Vec<u64>, aadf15: Vec<[u8; 6]>, aadf3: Vec<[u8; 6]>, socc: Vec<bool>, saadf: Vec<[u8; 6]>,
    // synthesis additions: report 01's mask hierarchy
    blockmask: Vec<u8>, gocc: Vec<bool>, cocc: Vec<bool>, ccheb: Vec<u8>, caadf: Vec<[u8; 6]> }
const GX: usize = BX / 4; const GY: usize = BY / 4; const GZ: usize = BZ / 4; // 32^3-voxel groups (= 02's sector size)
const CX: usize = BX / 8; const CY: usize = BY / 8; const CZ: usize = BZ / 8; // 64^3-voxel chunks
#[inline] fn gidx(x: usize, y: usize, z: usize) -> usize { x + GX * (y + GY * z) }
#[inline] fn cidx(x: usize, y: usize, z: usize) -> usize { x + CX * (y + CY * z) }

fn build_grid(pile: bool) -> (Vec<u32>, Vec<[u64; 8]>) {
    let mut h = vec![0u16; WX * WZ]; let mut g = vec![0u16; WX * WZ];
    for z in 0..WZ { for x in 0..WX {
        let (fx, fz) = (x as f32, z as f32);
        let mut y = 160.0 + 200.0 * fbm(fx / 2048.0, fz / 2048.0, 1, 4) + 14.0 * fbm(fx / 24.0, fz / 24.0, 2, 3) + (rnd(x as i64, z as i64, 3) - 0.5) * 2.0;
        let r = vnoise2(fx / 300.0, fz / 300.0, 9); if r > 0.72 { y += (r - 0.72) * 900.0; }
        let hi = y.clamp(1.0, (WY - 20) as f32) as u16; h[z * WX + x] = hi;
        g[z * WX + x] = if rnd(x as i64, z as i64, 5) < 0.25 { hi + 2 + (hash((x * 7919 + z) as u64) % 9) as u16 } else { hi };
    }}
    let in_rubble = |x: usize, z: usize| x >= 1024 && x < 2224 && z >= 1024 && z < 2224;
    let mut rt = vec![0u16; WX * WZ];
    for z in 0..WZ { for x in 0..WX {
        if in_rubble(x, z) {
            let (fx, fz) = (x as f32, z as f32);
            let pile = (60.0 + 120.0 * fbm(fx / 160.0, fz / 160.0, 21, 3) + 40.0 * fbm(fx / 20.0, fz / 20.0, 22, 2)).max(0.0);
            rt[z * WX + x] = (h[z * WX + x] as f32 + pile).min((WY - 2) as f32) as u16;
            g[z * WX + x] = h[z * WX + x];
        }
        if pile {
            let d = (((x as f32 - SITE[0] as f32).powi(2) + (z as f32 - SITE[1] as f32).powi(2)).sqrt()) / PILE_R;
            if d < 1.0 {
                let top = h[z * WX + x] as f32 + PILE_H * (1.0 - d) * (0.75 + 0.5 * vnoise2(x as f32 / 30.0, z as f32 / 30.0, 77));
                rt[z * WX + x] = rt[z * WX + x].max(top.min((WY - 2) as f32) as u16);
            }
        }
    }}
    let debris = |x: usize, y: usize, z: usize| -> bool { hash(((x >> 2) as u64).wrapping_mul(0x9E37) ^ ((y >> 2) as u64).wrapping_mul(0x85EB_CA6B) ^ ((z >> 2) as u64).wrapping_mul(0xC2B2_AE35)) % 100 < 45 };
    let mut grid = vec![0u32; BX * BY * BZ]; let mut bricks: Vec<[u64; 8]> = Vec::new();
    for bz in 0..BZ { for bx in 0..BX {
        let (mut lo, mut hiv) = (u16::MAX, 0u16);
        for z in 0..8 { for x in 0..8 { let i = (bz * 8 + z) * WX + bx * 8 + x; lo = lo.min(h[i]); hiv = hiv.max(g[i]).max(rt[i]); } }
        for by in 0..BY {
            let (y0, y1) = ((by * 8) as u16, (by * 8 + 7) as u16);
            if y1 <= lo { grid[bidx(bx, by, bz)] = 1; continue; }
            if y0 > hiv { continue; }
            let mut b = [0u64; 8];
            for z in 0..8 { for x in 0..8 { let i = (bz * 8 + z) * WX + bx * 8 + x; for y in 0..8 {
                let wy = y0 + y as u16; let (vx, vz) = (bx * 8 + x, bz * 8 + z);
                if wy <= h[i] || wy <= g[i] || (wy <= rt[i] && debris(vx, wy as usize, vz)) { b[z] |= 1u64 << (x + 8 * y); }
            }}}
            if b.iter().all(|w| *w == 0) { continue; }
            if b.iter().all(|w| *w == !0u64) { grid[bidx(bx, by, bz)] = 1; continue; }
            grid[bidx(bx, by, bz)] = bricks.len() as u32 + 2; bricks.push(b);
        }
    }}
    (grid, bricks)
}

struct Ps { v: Vec<u32>, d: [usize; 3] }
impl Ps {
    fn new(occ: &[bool], d: [usize; 3]) -> Ps {
        let (px, py, pz) = (d[0] + 1, d[1] + 1, d[2] + 1);
        let mut v = vec![0u32; px * py * pz];
        let pi = |x: usize, y: usize, z: usize| x + px * (y + py * z);
        for z in 0..d[2] { for y in 0..d[1] { for x in 0..d[0] {
            let o = occ[x + d[0] * (y + d[1] * z)] as u32;
            v[pi(x + 1, y + 1, z + 1)] = o + v[pi(x, y + 1, z + 1)] + v[pi(x + 1, y, z + 1)] + v[pi(x + 1, y + 1, z)]
                - v[pi(x, y, z + 1)] - v[pi(x, y + 1, z)] - v[pi(x + 1, y, z)] + v[pi(x, y, z)];
        }}}
        Ps { v, d }
    }
    fn sum(&self, l: [i32; 3], h: [i32; 3]) -> u32 { // inclusive box
        let (px, py) = (self.d[0] + 1, self.d[1] + 1);
        let pi = |x: i32, y: i32, z: i32| x as usize + px * (y as usize + py * z as usize);
        let (x0, y0, z0, x1, y1, z1) = (l[0], l[1], l[2], h[0] + 1, h[1] + 1, h[2] + 1);
        self.v[pi(x1, y1, z1)].wrapping_sub(self.v[pi(x0, y1, z1)]).wrapping_sub(self.v[pi(x1, y0, z1)]).wrapping_sub(self.v[pi(x1, y1, z0)])
            .wrapping_add(self.v[pi(x0, y0, z1)]).wrapping_add(self.v[pi(x0, y1, z0)]).wrapping_add(self.v[pi(x1, y0, z0)]).wrapping_sub(self.v[pi(x0, y0, z0)])
    }
}

fn aadf_build(occ: &[bool], d: [usize; 3], cap: i32) -> Vec<[u8; 6]> {
    let ps = Ps::new(occ, d);
    let n = d[0] * d[1] * d[2];
    let mut out = vec![[0u8; 6]; n];
    let dims = [d[0] as i32, d[1] as i32, d[2] as i32];
    for z in 0..d[2] { for y in 0..d[1] { for x in 0..d[0] {
        let i = x + d[0] * (y + d[1] * z); if occ[i] { continue; }
        let c = [x as i32, y as i32, z as i32];
        let (mut lo, mut hi) = (c, c);
        let mut grew = true;
        while grew { grew = false;
            for a in 0..3 { for s in 0..2 {
                let (mut l2, mut h2) = (lo, hi);
                if s == 0 { if hi[a] + 1 >= dims[a] || hi[a] - c[a] >= cap { continue; } h2[a] += 1; l2[a] = h2[a]; }
                else { if lo[a] - 1 < 0 || c[a] - lo[a] >= cap { continue; } l2[a] -= 1; h2[a] = l2[a]; }
                if ps.sum(l2, h2) == 0 { if s == 0 { hi[a] += 1 } else { lo[a] -= 1 }; grew = true; }
            }}
        }
        out[i] = [(hi[0] - c[0]) as u8, (c[0] - lo[0]) as u8, (hi[1] - c[1]) as u8, (c[1] - lo[1]) as u8, (hi[2] - c[2]) as u8, (c[2] - lo[2]) as u8];
    }}}
    out
}

fn make_world(pile: bool) -> World {
    let (grid, bricks) = build_grid(pile);
    let cellmask = bricks.iter().map(|bk| { let mut m = 0u64; for z in 0..8 { for y in 0..8 { for x in 0..8 { if (bk[z] >> (x + 8 * y)) & 1 == 1 { m |= 1u64 << ((x >> 1) + 4 * (y >> 1) + 16 * (z >> 1)); } } } } m }).collect();
    let bocc: Vec<bool> = grid.iter().map(|&e| e != 0).collect();
    let aadf15 = aadf_build(&bocc, [BX, BY, BZ], 15);
    let aadf3 = aadf_build(&bocc, [BX, BY, BZ], 3);
    let mut socc = vec![false; SX * SY * SZ];
    for bz in 0..BZ { for by in 0..BY { for bx in 0..BX { if bocc[bidx(bx, by, bz)] { socc[sidx(bx >> 2, by >> 2, bz >> 2)] = true; } } } }
    let saadf = aadf_build(&socc, [SX, SY, SZ], 31);
    // report 01: per-brick 2^3 mask of 4^3-voxel blocks, 4^3-brick group occupancy, chunk occupancy,
    // chunk-level Chebyshev cube radius (cap 15) and chunk-level AADF (cap 15)
    let blockmask: Vec<u8> = bricks.iter().map(|bk| { let mut m = 0u8; for z in 0..8 { for y in 0..8 { for x in 0..8 { if (bk[z] >> (x + 8 * y)) & 1 == 1 { m |= 1u8 << ((x >> 2) + 2 * (y >> 2) + 4 * (z >> 2)); } } } } m }).collect();
    let mut gocc = vec![false; GX * GY * GZ];
    let mut cocc = vec![false; CX * CY * CZ];
    for bz in 0..BZ { for by in 0..BY { for bx in 0..BX { if bocc[bidx(bx, by, bz)] { gocc[gidx(bx >> 2, by >> 2, bz >> 2)] = true; cocc[cidx(bx >> 3, by >> 3, bz >> 3)] = true; } } } }
    let psc = Ps::new(&cocc, [CX, CY, CZ]);
    let mut ccheb = vec![0u8; CX * CY * CZ];
    for z in 0..CZ { for y in 0..CY { for x in 0..CX {
        let i = cidx(x, y, z); if cocc[i] { continue; }
        let c = [x as i32, y as i32, z as i32]; let dims = [CX as i32, CY as i32, CZ as i32];
        let mut r = 0i32;
        while r < 15 {
            let rr = r + 1;
            let lo = [ (c[0]-rr).max(0), (c[1]-rr).max(0), (c[2]-rr).max(0) ];
            let hi = [ (c[0]+rr).min(dims[0]-1), (c[1]+rr).min(dims[1]-1), (c[2]+rr).min(dims[2]-1) ];
            if psc.sum(lo, hi) != 0 { break; }
            r = rr;
        }
        ccheb[i] = r as u8;
    }}}
    let caadf = aadf_build(&cocc, [CX, CY, CZ], 15);
    World { grid, bricks, cellmask, aadf15, aadf3, socc, saadf, blockmask, gocc, cocc, ccheb, caadf }
}

#[derive(Clone, Copy, Default)] struct Res { hit: Option<[i32; 3]>, outer: u32, inner: u32 }

#[inline] fn exit_t(ro: [f64; 3], inv: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> f64 {
    let mut t = f64::INFINITY;
    for a in 0..3 { let b = if inv[a] >= 0.0 { hi[a] } else { lo[a] }; t = t.min((b - ro[a]) * inv[a]); }
    t
}

// in-brick traversal over the 4^3 cell mask then voxels (report 02's T4 kernel)
fn brick_inner(w: &World, e: u32, b: [i32; 3], v: [i32; 3], ro: [f64; 3], rd: [f64; 3], inv: [f64; 3], t: f64, r: &mut Res) -> bool {
    let bk = &w.bricks[(e - 2) as usize];
    let step = [rd[0].signum() as i32, rd[1].signum() as i32, rd[2].signum() as i32];
    let cm = w.cellmask[(e - 2) as usize];
    let mut cc = [(v[0] - b[0] * 8) >> 1, (v[1] - b[1] * 8) >> 1, (v[2] - b[2] * 8) >> 1];
    let mut tn = [0f64; 3]; let mut td = [0f64; 3];
    for a in 0..3 { td[a] = 2.0 * inv[a].abs(); tn[a] = (((b[a] * 8 + cc[a] * 2) as f64 + if rd[a] > 0.0 { 2.0 } else { 0.0 }) - ro[a]) * inv[a]; }
    let mut tc = t;
    loop {
        r.inner += 1;
        if cc.iter().any(|&q| q < 0 || q > 3) { return false; }
        if (cm >> (cc[0] + 4 * cc[1] + 16 * cc[2])) & 1 == 1 {
            let cmin = [b[0] * 8 + cc[0] * 2, b[1] * 8 + cc[1] * 2, b[2] * 8 + cc[2] * 2];
            let pp = [ro[0] + rd[0] * (tc + 1e-7), ro[1] + rd[1] * (tc + 1e-7), ro[2] + rd[2] * (tc + 1e-7)];
            let mut c = [0i32; 3];
            for a in 0..3 { c[a] = (pp[a].floor() as i32).clamp(cmin[a], cmin[a] + 1); }
            let mut vn = [0f64; 3]; let mut vd = [0f64; 3];
            for a in 0..3 { vd[a] = inv[a].abs(); vn[a] = ((c[a] as f64 + if rd[a] > 0.0 { 1.0 } else { 0.0 }) - ro[a]) * inv[a]; }
            loop {
                r.inner += 1;
                if (0..3).any(|a| c[a] < cmin[a] || c[a] > cmin[a] + 1) { break; }
                let l = [c[0] - b[0] * 8, c[1] - b[1] * 8, c[2] - b[2] * 8];
                if (bk[l[2] as usize] >> (l[0] + 8 * l[1])) & 1 == 1 { r.hit = Some(c); return true; }
                let a = if vn[0] < vn[1] && vn[0] < vn[2] { 0 } else if vn[1] < vn[2] { 1 } else { 2 };
                c[a] += step[a]; vn[a] += vd[a];
            }
        }
        let a = if tn[0] < tn[1] && tn[0] < tn[2] { 0 } else if tn[1] < tn[2] { 1 } else { 2 };
        tc = tn[a]; cc[a] += step[a]; tn[a] += td[a];
        if tc > 1e30 { return false; }
    }
}

// report 01 in-brick traversal: DDA over the 2^3 blocks of 4^3 voxels (one u64 each in 01's N2 layout), then voxels
fn brick_inner_blocks(w: &World, e: u32, b: [i32; 3], v: [i32; 3], ro: [f64; 3], rd: [f64; 3], inv: [f64; 3], t: f64, r: &mut Res) -> bool {
    let bk = &w.bricks[(e - 2) as usize];
    let step = [rd[0].signum() as i32, rd[1].signum() as i32, rd[2].signum() as i32];
    let bm = w.blockmask[(e - 2) as usize];
    let mut cc = [(v[0] - b[0] * 8) >> 2, (v[1] - b[1] * 8) >> 2, (v[2] - b[2] * 8) >> 2];
    let mut tn = [0f64; 3]; let mut td = [0f64; 3];
    for a in 0..3 { td[a] = 4.0 * inv[a].abs(); tn[a] = (((b[a] * 8 + cc[a] * 4) as f64 + if rd[a] > 0.0 { 4.0 } else { 0.0 }) - ro[a]) * inv[a]; }
    let mut tc = t;
    loop {
        r.inner += 1;
        if cc.iter().any(|&q| q < 0 || q > 1) { return false; }
        if (bm >> (cc[0] + 2 * cc[1] + 4 * cc[2])) & 1 == 1 {
            let cmin = [b[0] * 8 + cc[0] * 4, b[1] * 8 + cc[1] * 4, b[2] * 8 + cc[2] * 4];
            let pp = [ro[0] + rd[0] * (tc + 1e-7), ro[1] + rd[1] * (tc + 1e-7), ro[2] + rd[2] * (tc + 1e-7)];
            let mut c = [0i32; 3];
            for a in 0..3 { c[a] = (pp[a].floor() as i32).clamp(cmin[a], cmin[a] + 3); }
            let mut vn = [0f64; 3]; let mut vd = [0f64; 3];
            for a in 0..3 { vd[a] = inv[a].abs(); vn[a] = ((c[a] as f64 + if rd[a] > 0.0 { 1.0 } else { 0.0 }) - ro[a]) * inv[a]; }
            loop {
                r.inner += 1;
                if (0..3).any(|a| c[a] < cmin[a] || c[a] > cmin[a] + 3) { break; }
                let l = [c[0] - b[0] * 8, c[1] - b[1] * 8, c[2] - b[2] * 8];
                if (bk[l[2] as usize] >> (l[0] + 8 * l[1])) & 1 == 1 { r.hit = Some(c); return true; }
                let a = if vn[0] < vn[1] && vn[0] < vn[2] { 0 } else if vn[1] < vn[2] { 1 } else { 2 };
                c[a] += step[a]; vn[a] += vd[a];
            }
        }
        let a = if tn[0] < tn[1] && tn[0] < tn[2] { 0 } else if tn[1] < tn[2] { 1 } else { 2 };
        tc = tn[a]; cc[a] += step[a]; tn[a] += td[a];
        if tc > 1e30 { return false; }
    }
}

// mode 5: report 01 = chunk-level Chebyshev cube (cap 15) + 32^3 group mask + brick mask + 4^3 block mask + voxels
// mode 6: same masks, chunk-level AADF (cap 15) instead of the Chebyshev cube
fn trace01(w: &World, ro: [f64; 3], rd: [f64; 3], mode: u32, tmax: f64) -> Res {
    let mut r = Res::default();
    let inv = [1.0 / rd[0], 1.0 / rd[1], 1.0 / rd[2]];
    let dimv = [WX as f64, WY as f64, WZ as f64];
    let (mut t0, mut t1) = (0.0f64, tmax);
    for a in 0..3 { let (ta, tb) = ((0.0 - ro[a]) * inv[a], (dimv[a] - ro[a]) * inv[a]); t0 = t0.max(ta.min(tb)); t1 = t1.min(ta.max(tb)); }
    if t0 >= t1 { return r; }
    let mut t = t0;
    loop {
        if t >= t1 || r.outer > 8000 { return r; }
        r.outer += 1;
        let p = [ro[0] + rd[0] * (t + 1e-7), ro[1] + rd[1] * (t + 1e-7), ro[2] + rd[2] * (t + 1e-7)];
        let v = [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32];
        if v[0] < 0 || v[1] < 0 || v[2] < 0 || v[0] >= WX as i32 || v[1] >= WY as i32 || v[2] >= WZ as i32 { return r; }
        let c = [v[0] >> 6, v[1] >> 6, v[2] >> 6];
        let ci = cidx(c[0] as usize, c[1] as usize, c[2] as usize);
        if !w.cocc[ci] {
            let (lo, hi) = if mode == 5 {
                let rr = w.ccheb[ci] as i32;
                ([c[0] - rr, c[1] - rr, c[2] - rr], [c[0] + rr, c[1] + rr, c[2] + rr])
            } else {
                let a = w.caadf[ci];
                ([c[0] - a[1] as i32, c[1] - a[3] as i32, c[2] - a[5] as i32], [c[0] + a[0] as i32, c[1] + a[2] as i32, c[2] + a[4] as i32])
            };
            let lo = [(lo[0] * 64) as f64, (lo[1] * 64) as f64, (lo[2] * 64) as f64];
            let hi = [(hi[0] * 64 + 64) as f64, (hi[1] * 64 + 64) as f64, (hi[2] * 64 + 64) as f64];
            t = exit_t(ro, inv, lo, hi).max(t + 1e-9);
            continue;
        }
        let g = [v[0] >> 5, v[1] >> 5, v[2] >> 5];
        if !w.gocc[gidx(g[0] as usize, g[1] as usize, g[2] as usize)] {
            let lo = [(g[0] * 32) as f64, (g[1] * 32) as f64, (g[2] * 32) as f64];
            t = exit_t(ro, inv, lo, [lo[0] + 32.0, lo[1] + 32.0, lo[2] + 32.0]).max(t + 1e-9);
            continue;
        }
        let b = [v[0] >> 3, v[1] >> 3, v[2] >> 3];
        let bi = bidx(b[0] as usize, b[1] as usize, b[2] as usize);
        let e = w.grid[bi];
        if e == 1 { r.hit = Some(v); return r; }
        if e >= 2 && brick_inner_blocks(w, e, b, v, ro, rd, inv, t, &mut r) { return r; }
        let lo = [(b[0] * 8) as f64, (b[1] * 8) as f64, (b[2] * 8) as f64];
        t = exit_t(ro, inv, lo, [lo[0] + 8.0, lo[1] + 8.0, lo[2] + 8.0]).max(t + 1e-9);
    }
}

// mode 0: plain brick DDA (T1); mode 3: brick AADF cap 15 + cell mask (T4); mode 4: sector AADF + bounded brick AADF + cell mask (02 §6.1/6.2)
fn trace(w: &World, saadf: &[[u8; 6]], ro: [f64; 3], rd: [f64; 3], mode: u32, tmax: f64) -> Res {
    if mode >= 5 { return trace01(w, ro, rd, mode, tmax); }
    let mut r = Res::default();
    let inv = [1.0 / rd[0], 1.0 / rd[1], 1.0 / rd[2]];
    let dimv = [WX as f64, WY as f64, WZ as f64];
    let (mut t0, mut t1) = (0.0f64, tmax);
    for a in 0..3 { let (ta, tb) = ((0.0 - ro[a]) * inv[a], (dimv[a] - ro[a]) * inv[a]); t0 = t0.max(ta.min(tb)); t1 = t1.min(ta.max(tb)); }
    if t0 >= t1 { return r; }
    let mut t = t0;
    loop {
        if t >= t1 || r.outer > 8000 { return r; }
        r.outer += 1;
        let p = [ro[0] + rd[0] * (t + 1e-7), ro[1] + rd[1] * (t + 1e-7), ro[2] + rd[2] * (t + 1e-7)];
        let v = [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32];
        if v[0] < 0 || v[1] < 0 || v[2] < 0 || v[0] >= WX as i32 || v[1] >= WY as i32 || v[2] >= WZ as i32 { return r; }
        if mode == 4 {
            let s = [v[0] >> 5, v[1] >> 5, v[2] >> 5];
            let si = sidx(s[0] as usize, s[1] as usize, s[2] as usize);
            if !w.socc[si] {
                let a = saadf[si];
                let lo = [((s[0] - a[1] as i32) * 32) as f64, ((s[1] - a[3] as i32) * 32) as f64, ((s[2] - a[5] as i32) * 32) as f64];
                let hi = [((s[0] + a[0] as i32) * 32 + 32) as f64, ((s[1] + a[2] as i32) * 32 + 32) as f64, ((s[2] + a[4] as i32) * 32 + 32) as f64];
                t = exit_t(ro, inv, lo, hi).max(t + 1e-9);
                continue;
            }
        }
        let b = [v[0] >> 3, v[1] >> 3, v[2] >> 3];
        let bi = bidx(b[0] as usize, b[1] as usize, b[2] as usize);
        let e = w.grid[bi];
        if e == 1 { r.hit = Some(v); return r; }
        if e >= 2 {
            if mode == 0 {
                let bk = &w.bricks[(e - 2) as usize];
                let step = [rd[0].signum() as i32, rd[1].signum() as i32, rd[2].signum() as i32];
                let mut c = v; let mut tn = [0f64; 3]; let mut td = [0f64; 3];
                for a in 0..3 { td[a] = inv[a].abs(); tn[a] = ((c[a] as f64 + if rd[a] > 0.0 { 1.0 } else { 0.0 }) - ro[a]) * inv[a]; }
                loop {
                    r.inner += 1;
                    let l = [c[0] - b[0] * 8, c[1] - b[1] * 8, c[2] - b[2] * 8];
                    if l.iter().any(|&q| q < 0 || q > 7) { break; }
                    if (bk[l[2] as usize] >> (l[0] + 8 * l[1])) & 1 == 1 { r.hit = Some(c); return r; }
                    let a = if tn[0] < tn[1] && tn[0] < tn[2] { 0 } else if tn[1] < tn[2] { 1 } else { 2 };
                    c[a] += step[a]; tn[a] += td[a];
                }
            } else if brick_inner(w, e, b, v, ro, rd, inv, t, &mut r) { return r; }
            let lo = [(b[0] * 8) as f64, (b[1] * 8) as f64, (b[2] * 8) as f64];
            t = exit_t(ro, inv, lo, [lo[0] + 8.0, lo[1] + 8.0, lo[2] + 8.0]).max(t + 1e-9);
            continue;
        }
        let (mut lo, mut hi) = match mode {
            0 => (b, b),
            3 => { let a = w.aadf15[bi]; ([b[0] - a[1] as i32, b[1] - a[3] as i32, b[2] - a[5] as i32], [b[0] + a[0] as i32, b[1] + a[2] as i32, b[2] + a[4] as i32]) }
            _ => { let a = w.aadf3[bi]; ([b[0] - a[1] as i32, b[1] - a[3] as i32, b[2] - a[5] as i32], [b[0] + a[0] as i32, b[1] + a[2] as i32, b[2] + a[4] as i32]) }
        };
        if mode == 4 { for k in 0..3 { let s0 = (b[k] >> 2) << 2; lo[k] = lo[k].max(s0); hi[k] = hi[k].min(s0 + 3); } }
        let lo = [(lo[0] * 8) as f64, (lo[1] * 8) as f64, (lo[2] * 8) as f64];
        let hi = [(hi[0] * 8 + 8) as f64, (hi[1] * 8 + 8) as f64, (hi[2] * 8 + 8) as f64];
        t = exit_t(ro, inv, lo, hi).max(t + 1e-9);
    }
}

fn ground_at(w: &World, x: usize, z: usize) -> usize {
    for y in (0..WY).rev() { let e = w.grid[bidx(x / 8, y / 8, z / 8)]; if e == 1 { return y; } if e >= 2 { let bk = &w.bricks[(e - 2) as usize]; if (bk[z % 8] >> (x % 8 + 8 * (y % 8))) & 1 == 1 { return y; } } }
    0
}

struct Stat { mean: f64, p50: u32, p99: u32, max: u32, util: f64 }
fn stats(steps: &[u32], rw: usize, rh: usize) -> Stat {
    let mean = steps.iter().map(|&s| s as f64).sum::<f64>() / steps.len() as f64;
    let (mut s_sum, mut s_max) = (0f64, 0f64);
    for ty in (0..rh).step_by(4) { for tx in (0..rw).step_by(8) {
        let mut mx = 0u32; for y in ty..ty + 4 { for x in tx..tx + 8 { let s = steps[y * rw + x]; mx = mx.max(s); s_sum += s as f64; } }
        s_max += mx as f64 * 32.0;
    }}
    let mut s = steps.to_vec(); s.sort();
    let p = |q: f64| s[((s.len() - 1) as f64 * q) as usize];
    Stat { mean, p50: p(0.5), p99: p(0.99), max: s[s.len() - 1], util: s_sum / s_max }
}

fn main() {
    let t = std::time::Instant::now();
    let w0 = make_world(false);
    eprintln!("W0 built {:.1}s mixed {}", t.elapsed().as_secs_f32(), w0.bricks.len());
    let w1 = make_world(true);
    eprintln!("W1 built {:.1}s mixed {}", t.elapsed().as_secs_f32(), w1.bricks.len());

    // ---- sector-level invalidation sets
    let ns = SX * SY * SZ;
    let newsec: Vec<bool> = (0..ns).map(|i| w1.socc[i] && !w0.socc[i]).collect();
    let n_new = newsec.iter().filter(|&&b| b).count();
    let empty1 = (0..ns).filter(|&i| !w1.socc[i]).count();
    // (b) NAADF policy: reset every AADF within the 63^3-sector cube around each changed sector
    let mut naadf_reset = vec![false; ns];
    for z in 0..SZ { for y in 0..SY { for x in 0..SX { if newsec[sidx(x, y, z)] {
        for zz in z.saturating_sub(31)..(z + 32).min(SZ) { for yy in y.saturating_sub(31)..(y + 32).min(SY) { for xx in x.saturating_sub(31)..(x + 32).min(SX) { naadf_reset[sidx(xx, yy, zz)] = true; } } }
    }}}}
    // (c) exact minimal reset: empty sectors whose OLD box contains a new sector
    let psn = Ps::new(&newsec, [SX, SY, SZ]);
    let mut exact_reset = vec![false; ns];
    for z in 0..SZ { for y in 0..SY { for x in 0..SX {
        let i = sidx(x, y, z); if w1.socc[i] { continue; }
        let a = w0.saadf[i]; let c = [x as i32, y as i32, z as i32];
        if psn.sum([c[0] - a[1] as i32, c[1] - a[3] as i32, c[2] - a[5] as i32], [c[0] + a[0] as i32, c[1] + a[2] as i32, c[2] + a[4] as i32]) > 0 { exact_reset[i] = true; }
    }}}
    let n_naadf = (0..ns).filter(|&i| naadf_reset[i] && !w1.socc[i]).count();
    let n_exact = exact_reset.iter().filter(|&&b| b).count();
    let mut sa_naadf = w0.saadf.clone(); let mut sa_exact = w0.saadf.clone();
    for i in 0..ns { if naadf_reset[i] { sa_naadf[i] = [0; 6]; } if exact_reset[i] { sa_exact[i] = [0; 6]; } }
    println!("{{\"sectors\":{},\"empty_sectors_w1\":{},\"new_nonempty_sectors\":{},\"reset_naadf_policy\":{},\"reset_exact\":{},\"reset_naadf_frac_of_empty\":{:.3},\"reset_exact_frac_of_empty\":{:.4}}}",
        ns, empty1, n_new, n_naadf, n_exact, n_naadf as f64 / empty1 as f64, n_exact as f64 / empty1 as f64);

    // ---- cost of an exact, immediate repair: rebuild the SAT of W1 sector occupancy, then recompute only the exact-reset entries
    {
        let tt = std::time::Instant::now();
        let ps1 = Ps::new(&w1.socc, [SX, SY, SZ]);
        let t_sat = tt.elapsed().as_secs_f64() * 1e3;
        let tt = std::time::Instant::now();
        let dims = [SX as i32, SY as i32, SZ as i32];
        let mut boxsums = 0u64; let mut agree = 0usize;
        for z in 0..SZ { for y in 0..SY { for x in 0..SX {
            let i = sidx(x, y, z); if !exact_reset[i] { continue; }
            let c = [x as i32, y as i32, z as i32]; let (mut lo, mut hi) = (c, c); let mut grew = true;
            while grew { grew = false; for a in 0..3 { for s in 0..2 {
                let (mut l2, mut h2) = (lo, hi);
                if s == 0 { if hi[a] + 1 >= dims[a] || hi[a] - c[a] >= 31 { continue; } h2[a] += 1; l2[a] = h2[a]; }
                else { if lo[a] - 1 < 0 || c[a] - lo[a] >= 31 { continue; } l2[a] -= 1; h2[a] = l2[a]; }
                boxsums += 1;
                if ps1.sum(l2, h2) == 0 { if s == 0 { hi[a] += 1 } else { lo[a] -= 1 }; grew = true; }
            }}}
            let r = [(hi[0] - c[0]) as u8, (c[0] - lo[0]) as u8, (hi[1] - c[1]) as u8, (c[1] - lo[1]) as u8, (hi[2] - c[2]) as u8, (c[2] - lo[2]) as u8];
            if r == w1.saadf[i] { agree += 1; }
        }}}
        let t_rep = tt.elapsed().as_secs_f64() * 1e3;
        println!("{{\"exact_repair\":{{\"sat_rebuild_ms_1core\":{:.2},\"entries\":{},\"box_sums\":{},\"repair_ms_1core\":{:.2},\"identical_to_full_rebuild\":{}}}}}", t_sat, n_exact, boxsums, t_rep, agree);
    }
    // ---- per-insert footprint: a single debris brick resting in the empty sector just above the surface
    let ps0 = Ps::new(&w0.socc, [SX, SY, SZ]); let _ = &ps0;
    let mut foot: Vec<u32> = Vec::new();
    let mut k = 0u64;
    while foot.len() < 400 {
        k += 1; let x = (hash(k * 3) % SX as u64) as usize; let z = (hash(k * 3 + 1) % SZ as u64) as usize;
        let mut ys = None; for y in 1..SY { if !w0.socc[sidx(x, y, z)] && w0.socc[sidx(x, y - 1, z)] { ys = Some(y); break; } }
        let Some(y) = ys else { continue };
        let mut cnt = 0u32;
        for zz in z.saturating_sub(31)..(z + 32).min(SZ) { for yy in y.saturating_sub(31)..(y + 32).min(SY) { for xx in x.saturating_sub(31)..(x + 32).min(SX) {
            let i = sidx(xx, yy, zz); if w0.socc[i] || (xx, yy, zz) == (x, y, z) { continue; }
            let a = w0.saadf[i]; let c = [xx as i32, yy as i32, zz as i32];
            if (c[0] - a[1] as i32) <= x as i32 && x as i32 <= c[0] + a[0] as i32 && (c[1] - a[3] as i32) <= y as i32 && y as i32 <= c[1] + a[2] as i32 && (c[2] - a[5] as i32) <= z as i32 && z as i32 <= c[2] + a[4] as i32 { cnt += 1; }
        }}}
        foot.push(cnt);
    }
    foot.sort();
    let fm = foot.iter().map(|&c| c as f64).sum::<f64>() / foot.len() as f64;
    println!("{{\"single_insert_exact_reset_sectors\":{{\"n\":{},\"mean\":{:.0},\"p50\":{},\"p90\":{},\"max\":{}}},\"naadf_cube_sectors_max\":{}}}", foot.len(), fm, foot[foot.len() / 2], foot[foot.len() * 9 / 10], foot[foot.len() - 1], 63 * SY * 63);

    // ---- step counts
    let w1 = Arc::new(w1);
    let (rw, rh) = (960usize, 544usize);
    let sun = { let l = [0.35f64, 0.8, 0.25]; let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt(); [l[0] / n, l[1] / n, l[2] / n] };
    let views: [(&str, [f32; 2], f32, f32, f32); 4] = [
        ("site_grazing_20m", [SITE[0] as f32, SITE[1] as f32 - 800.0], 68.0, 0.0, -4.0),
        ("site_aerial_25m", [SITE[0] as f32 - 700.0, SITE[1] as f32 - 700.0], 1000.0, 45.0, -30.0),
        ("near_site_look_away", [SITE[0] as f32, SITE[1] as f32 + 500.0], 68.0, 0.0, -4.0),
        ("far_from_site", [600.0, 3600.0], 68.0, 90.0, -4.0),
    ];
    let variants: [(&str, u32, u8); 7] = [("T1_brickDDA", 0, 0), ("T4_brickAADF15", 3, 0), ("S_rebuilt", 4, 0), ("S_naadf_reset", 4, 1), ("S_exact_reset", 4, 2), ("M01_chunkCheb_masks", 5, 0), ("M01_chunkAADF_masks", 6, 0)];
    let sa = Arc::new([w1.saadf.clone(), sa_naadf, sa_exact]);
    println!("view,variant,ray,mean,p50,p99,max,simd32_util,eff_lane_steps,hit_mismatch_vs_T1");
    for (name, exz, above, yaw, pitch) in views {
        let ground = ground_at(&w1, exz[0] as usize, exz[1] as usize);
        let eye = [exz[0] as f64 + 0.5, (ground as f64 + above as f64).min(WY as f64 - 1.0), exz[1] as f64 + 0.5];
        let (cy, sy, cp, sp) = ((yaw as f64).to_radians().cos(), (yaw as f64).to_radians().sin(), (pitch as f64).to_radians().cos(), (pitch as f64).to_radians().sin());
        let fwd = [sy * cp, sp, cy * cp]; let right = [cy, 0.0, -sy]; let up = [-sy * sp, cp, -cy * sp];
        let tanh = (90f64.to_radians() / 2.0).tan(); let tanv = tanh * rh as f64 / rw as f64;
        let mut base: Vec<Option<[i32; 3]>> = Vec::new();
        let mut base_sh: Vec<Option<[i32; 3]>> = Vec::new();
        for (vname, mode, sv) in variants {
            let mut handles = Vec::new();
            for th in 0..4 {
                let w = w1.clone(); let sa = sa.clone();
                handles.push(thread::spawn(move || {
                    let mut out = Vec::new();
                    for py in (th..rh).step_by(4) { for px in 0..rw {
                        let u = ((px as f64 + 0.5) / rw as f64 * 2.0 - 1.0) * tanh; let v = (1.0 - (py as f64 + 0.5) / rh as f64 * 2.0) * tanv;
                        let mut d = [fwd[0] + right[0] * u + up[0] * v, fwd[1] + right[1] * u + up[1] * v, fwd[2] + right[2] * u + up[2] * v];
                        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt(); for a in 0..3 { d[a] /= l; if d[a].abs() < 1e-6 { d[a] = 1e-6; } }
                        let r = trace(&w, &sa[sv as usize], eye, d, mode, f64::INFINITY);
                        // sun shadow ray from just in front of the primary hit
                        let rs = if let Some(c) = r.hit {
                            let inv = [1.0 / d[0], 1.0 / d[1], 1.0 / d[2]];
                            let mut te = f64::NEG_INFINITY;
                            for a in 0..3 { let (ta, tb) = ((c[a] as f64 - eye[a]) * inv[a], (c[a] as f64 + 1.0 - eye[a]) * inv[a]); te = te.max(ta.min(tb)); }
                            let o = [eye[0] + d[0] * (te - 0.05), eye[1] + d[1] * (te - 0.05), eye[2] + d[2] * (te - 0.05)];
                            trace(&w, &sa[sv as usize], o, sun, mode, f64::INFINITY)
                        } else { Res::default() };
                        out.push((py, px, r, rs));
                    }}
                    out
                }));
            }
            let mut img = vec![(Res::default(), Res::default()); rw * rh];
            for h in handles { for (py, px, r, rs) in h.join().unwrap() { img[py * rw + px] = (r, rs); } }
            let prim: Vec<u32> = img.iter().map(|(r, _)| r.outer + r.inner).collect();
            let shad: Vec<u32> = img.iter().map(|(_, s)| s.outer + s.inner).collect();
            let hits: Vec<Option<[i32; 3]>> = img.iter().map(|(r, _)| r.hit).collect();
            let shits: Vec<Option<[i32; 3]>> = img.iter().map(|(_, s)| s.hit).collect();
            if mode == 0 { base = hits.clone(); base_sh = shits.clone(); }
            let mm = hits.iter().zip(base.iter()).filter(|(a, b)| a != b).count();
            let mms = shits.iter().zip(base_sh.iter()).filter(|(a, b)| a != b).count();
            for (kind, st, m) in [("primary", stats(&prim, rw, rh), mm), ("sun_shadow", stats(&shad, rw, rh), mms)] {
                println!("{},{},{},{:.1},{},{},{},{:.2},{:.1},{}", name, vname, kind, st.mean, st.p50, st.p99, st.max, st.util, st.mean / st.util, m);
            }
        }
    }
    eprintln!("total {:.1}s", t.elapsed().as_secs_f32());
}
