// Critic prototype (GPU-performance critique). World/tracer code copied from report 04 gi_bench (proto-lighting), unmodified apart from visibility.
// Throwaway prototype for the lighting research report (docs/research/04-lighting-materials.md).
// Measures, on synthetic 2.5 cm voxel scenes, quantities that size lighting caches and GI ray budgets:
//  (1) surface statistics per m^2 of footprint: exposed faces, surface 4^3 cells, surface 8^3 bricks;
//  (2) traversal steps of cosine-distributed diffuse rays from surfaces, by max ray length
//      (3-level hierarchy: 64^3 chunk / 8^3 brick / voxel DDA), hit fraction, mean hit distance;
//  (3) steps of sun shadow rays;
//  (4) destruction invalidation: per blast radius, faces newly exposed, surface bricks touched,
//      and probes inside the DDGI-style wake box, per probe spacing.
// A plain voxel-DDA reference checks that the hierarchical tracer returns the same hit voxel.
use std::sync::Arc;
use std::thread;
use std::time::Instant;

pub const WX: i32 = 1024;
pub const WY: i32 = 512;
pub const WZ: i32 = 1024; // 25.6 x 12.8 x 25.6 m at 2.5 cm
pub const BX: i32 = WX / 8;
pub const BY: i32 = WY / 8;
pub const BZ: i32 = WZ / 8;
pub const CX: i32 = WX / 64;
pub const CY: i32 = WY / 64;
pub const CZ: i32 = WZ / 64;
pub const VOX_M: f64 = 0.025;

pub fn hash(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E3779B97F4A7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
    x ^ (x >> 31)
}
pub fn h3(x: i64, y: i64, z: i64, s: u64) -> u64 {
    hash((x as u64).wrapping_mul(0x9E3779B1) ^ (y as u64).wrapping_mul(0x85EBCA77) ^ (z as u64).wrapping_mul(0xC2B2AE3D) ^ s.wrapping_mul(0x27D4EB2F))
}
pub fn rnd2(x: i64, z: i64, s: u64) -> f64 {
    (h3(x, 0, z, s) >> 11) as f64 / (1u64 << 53) as f64
}
pub fn vnoise2(x: f64, z: f64, s: u64) -> f64 {
    let (xi, zi) = (x.floor() as i64, z.floor() as i64);
    let (fx, fz) = (x - x.floor(), z - z.floor());
    let (ux, uz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let (a, b, c, d) = (rnd2(xi, zi, s), rnd2(xi + 1, zi, s), rnd2(xi, zi + 1, s), rnd2(xi + 1, zi + 1, s));
    let ab = a + (b - a) * ux;
    ab + ((c + (d - c) * ux) - ab) * uz
}
pub fn fbm(x: f64, z: f64, s: u64, oct: u32) -> f64 {
    let (mut a, mut f, mut v) = (0.5, 1.0, 0.0);
    for o in 0..oct {
        v += a * (vnoise2(x * f, z * f, s + o as u64) - 0.5);
        a *= 0.5;
        f *= 2.0;
    }
    v
}

// Sparse world: brick table (0 empty, 1 full, n>=2 -> bricks[n-2]); chunk state (0 empty,1 full,2 mixed).
pub struct World {
    btab: Vec<u32>,
    bricks: Vec<[u64; 8]>,
    chunk: Vec<u8>,
}
#[inline]
pub fn bidx(x: i32, y: i32, z: i32) -> usize {
    (x + BX * (y + BY * z)) as usize
}
impl World {
    #[inline]
    fn occ(&self, x: i32, y: i32, z: i32) -> bool {
        if x < 0 || y < 0 || z < 0 || x >= WX || y >= WY || z >= WZ {
            return false;
        }
        let e = self.btab[bidx(x >> 3, y >> 3, z >> 3)];
        if e < 2 {
            return e == 1;
        }
        let b = &self.bricks[(e - 2) as usize];
        (b[(z & 7) as usize] >> ((x & 7) + 8 * (y & 7))) & 1 != 0
    }
    #[inline]
    fn brick_state(&self, bx: i32, by: i32, bz: i32) -> u8 {
        let e = self.btab[bidx(bx, by, bz)];
        if e == 0 {
            0
        } else if e == 1 {
            1
        } else {
            2
        }
    }
}

pub fn build(scene: &str) -> World {
    let n = (WX * WZ) as usize;
    // per-column helpers
    let mut ground = vec![0i32; n];
    for z in 0..WZ {
        for x in 0..WX {
            let (fx, fz) = (x as f64, z as f64);
            let g = match scene {
                "city" => 40.0,
                _ => 120.0 + 90.0 * fbm(fx / 700.0, fz / 700.0, 1, 4) + 10.0 * fbm(fx / 24.0, fz / 24.0, 2, 3) + (rnd2(x as i64, z as i64, 3) - 0.5) * 2.0,
            };
            ground[(z * WX + x) as usize] = g as i32;
        }
    }
    // scene-specific voxel predicate
    let pred = |x: i32, y: i32, z: i32| -> bool {
        let g = ground[(z * WX + x) as usize];
        if y <= g {
            return true;
        }
        match scene {
            "terrain" => {
                // grass: 25% of columns carry a blade 2..10 voxels tall
                if rnd2(x as i64, z as i64, 5) < 0.25 {
                    let hgt = 2 + (h3(x as i64, 0, z as i64, 7) % 9) as i32;
                    return y <= g + hgt;
                }
                false
            }
            "rubble" => {
                let (fx, fz) = (x as f64, z as f64);
                let pile = (60.0 + 120.0 * fbm(fx / 160.0, fz / 160.0, 21, 3) + 40.0 * fbm(fx / 20.0, fz / 20.0, 22, 2)).max(0.0);
                if (y as f64) <= g as f64 + pile {
                    // porous debris: 4^3 cells 45% full
                    return h3((x >> 2) as i64, (y >> 2) as i64, (z >> 2) as i64, 11) % 100 < 45;
                }
                false
            }
            "forest" => {
                // trees on a jittered 5 m (200 vox) grid
                let (cx, cz) = (x.div_euclid(200), z.div_euclid(200));
                for dz in -1..=1 {
                    for dx in -1..=1 {
                        let (tx, tz) = (cx + dx, cz + dz);
                        let hh = h3(tx as i64, 0, tz as i64, 31);
                        let px = tx * 200 + 40 + (hh % 120) as i32;
                        let pz = tz * 200 + 40 + ((hh >> 8) % 120) as i32;
                        if px < 0 || pz < 0 || px >= WX || pz >= WZ {
                            continue;
                        }
                        let gb = ground[(pz * WX + px) as usize];
                        let r_tr = 8 + ((hh >> 16) % 5) as i32;
                        let th = 200 + ((hh >> 24) % 160) as i32;
                        let (ddx, ddz) = (x - px, z - pz);
                        if ddx * ddx + ddz * ddz <= r_tr * r_tr && y <= gb + th {
                            return true;
                        }
                        // canopy ellipsoid
                        let cr = 70 + ((hh >> 32) % 40) as i32;
                        let cy = gb + th;
                        let dy = y - cy;
                        let d2 = (ddx * ddx + ddz * ddz) as f64 / (cr * cr) as f64 + (dy * dy) as f64 / ((cr as f64 * 0.7).powi(2));
                        if d2 <= 1.0 && h3(x as i64, y as i64, z as i64, 41) % 100 < 22 {
                            return true;
                        }
                    }
                }
                false
            }
            "city" => {
                // 8 m lots (320 vox): box building, 8-voxel walls and slabs, windows, a door, blast holes
                let (lx, lz) = (x.div_euclid(320), z.div_euclid(320));
                let hh = h3(lx as i64, 0, lz as i64, 51);
                let w = 160 + (hh % 100) as i32; // 4..6.5 m
                let d = 160 + ((hh >> 8) % 100) as i32;
                let floors = 1 + ((hh >> 16) % 3) as i32;
                let x0 = lx * 320 + 40;
                let z0 = lz * 320 + 40;
                let (ix, iz) = (x - x0, z - z0);
                if ix < 0 || iz < 0 || ix >= w || iz >= d {
                    return false;
                }
                let iy = y - (g + 1);
                let top = floors * 120 + 8;
                if iy < 0 || iy >= top {
                    return false;
                }
                // blast holes (two per building, r = 1 m)
                for k in 0..2u64 {
                    let hk = h3(lx as i64, k as i64, lz as i64, 61);
                    let (hx, hy, hz) = (x0 + (hk % w as u64) as i32, g + 1 + ((hk >> 12) % top as u64) as i32, if k == 0 { z0 } else { z0 + d - 1 });
                    let (ex, ey, ez) = (x - hx, y - hy, z - hz);
                    if ex * ex + ey * ey + ez * ez < 40 * 40 {
                        return false;
                    }
                }
                let wall = ix < 8 || iz < 8 || ix >= w - 8 || iz >= d - 8;
                let slab = iy % 120 < 8;
                if slab {
                    return true;
                }
                if wall {
                    let fy = iy % 120;
                    let along = if ix < 8 || ix >= w - 8 { iz } else { ix };
                    // windows 40 wide x 48 tall every 100, sill at 40
                    if fy >= 40 && fy < 88 && along % 100 >= 30 && along % 100 < 70 {
                        return false;
                    }
                    // door on ground floor
                    if iy < 88 && iz < 8 && ix >= w / 2 - 20 && ix < w / 2 + 20 {
                        return false;
                    }
                    return true;
                }
                false
            }
            _ => false,
        }
    };
    let mut btab = vec![0u32; (BX * BY * BZ) as usize];
    let mut bricks: Vec<[u64; 8]> = Vec::new();
    for bz in 0..BZ {
        for by in 0..BY {
            for bx in 0..BX {
                let mut b = [0u64; 8];
                for z in 0..8 {
                    for y in 0..8 {
                        for x in 0..8 {
                            if pred(bx * 8 + x, by * 8 + y, bz * 8 + z) {
                                b[z as usize] |= 1u64 << (x + 8 * y);
                            }
                        }
                    }
                }
                let e = if b.iter().all(|w| *w == 0) {
                    0
                } else if b.iter().all(|w| *w == !0u64) {
                    1
                } else {
                    bricks.push(b);
                    bricks.len() as u32 + 1
                };
                btab[bidx(bx, by, bz)] = e;
            }
        }
    }
    let mut chunk = vec![0u8; (CX * CY * CZ) as usize];
    for cz in 0..CZ {
        for cy in 0..CY {
            for cx in 0..CX {
                let (mut any, mut all) = (false, true);
                for z in 0..8 {
                    for y in 0..8 {
                        for x in 0..8 {
                            let e = btab[bidx(cx * 8 + x, cy * 8 + y, cz * 8 + z)];
                            any |= e != 0;
                            all &= e == 1;
                        }
                    }
                }
                chunk[(cx + CX * (cy + CY * cz)) as usize] = if !any { 0 } else if all { 1 } else { 2 };
            }
        }
    }
    World { btab, bricks, chunk }
}

#[derive(Clone, Copy, Default)]
pub struct Hit {
    hit: bool,
    t: f64,
    v: [i32; 3],
    steps: u32,
}

// Generic DDA over cells of size `s` inside box [lo, hi) (voxel units), starting at parameter t0.
// state(cell_min) -> 0 empty, 1 full (hit), 2 mixed (descend).
pub fn trace_level(w: &World, o: [f64; 3], d: [f64; 3], inv: [f64; 3], level: u32, lo: [i32; 3], hi: [i32; 3], t0: f64, tmax: f64, st: &mut u32) -> Option<(f64, [i32; 3])> {
    let s = [64, 8, 1][level as usize];
    let mut t = t0;
    let p = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
    let mut c = [0i32; 3];
    let mut step = [0i32; 3];
    let mut tnext = [0f64; 3];
    let mut tdelta = [0f64; 3];
    for a in 0..3 {
        let v = (p[a].floor() as i32).clamp(lo[a], hi[a] - 1);
        c[a] = v.div_euclid(s) * s;
        step[a] = if d[a] > 0.0 { 1 } else { -1 };
        tdelta[a] = (s as f64 * inv[a]).abs();
        let bound = if d[a] > 0.0 { (c[a] + s) as f64 } else { c[a] as f64 };
        tnext[a] = if d[a] != 0.0 { (bound - o[a]) * inv[a] } else { f64::INFINITY };
    }
    loop {
        if t > tmax {
            return None;
        }
        *st += 1;
        let state = match level {
            0 => w.chunk[((c[0] / 64) + CX * ((c[1] / 64) + CY * (c[2] / 64))) as usize],
            1 => w.brick_state(c[0] / 8, c[1] / 8, c[2] / 8),
            _ => w.occ(c[0], c[1], c[2]) as u8,
        };
        if state == 1 {
            // hit at the first voxel of a full cell along the ray: report the cell's entry voxel
            let p = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
            let mut v = [0; 3];
            for a in 0..3 {
                v[a] = (p[a].floor() as i32).clamp(c[a], c[a] + s - 1);
            }
            return Some((t, v));
        } else if state == 2 {
            let clo = c;
            let chi = [c[0] + s, c[1] + s, c[2] + s];
            if let Some(r) = trace_level(w, o, d, inv, level + 1, clo, chi, t, tmax, st) {
                return Some(r);
            }
        }
        // advance
        let a = if tnext[0] < tnext[1] && tnext[0] < tnext[2] {
            0
        } else if tnext[1] < tnext[2] {
            1
        } else {
            2
        };
        t = tnext[a];
        tnext[a] += tdelta[a];
        c[a] += step[a] * s;
        if c[a] < lo[a] || c[a] >= hi[a] {
            return None;
        }
    }
}

pub fn trace(w: &World, o: [f64; 3], d: [f64; 3], tmax: f64) -> Hit {
    let inv = [1.0 / d[0], 1.0 / d[1], 1.0 / d[2]];
    // clip to world box
    let mut t0: f64 = 0.0;
    let mut t1: f64 = tmax;
    let hi = [WX as f64, WY as f64, WZ as f64];
    for a in 0..3 {
        if d[a] == 0.0 {
            if o[a] < 0.0 || o[a] >= hi[a] {
                return Hit::default();
            }
            continue;
        }
        let (ta, tb) = ((0.0 - o[a]) * inv[a], (hi[a] - o[a]) * inv[a]);
        t0 = t0.max(ta.min(tb));
        t1 = t1.min(ta.max(tb));
    }
    let mut st = 0;
    if t0 >= t1 {
        return Hit::default();
    }
    match trace_level(w, o, d, inv, 0, [0, 0, 0], [WX, WY, WZ], t0, t1, &mut st) {
        Some((t, v)) => Hit { hit: true, t, v, steps: st },
        None => Hit { hit: false, t: t1, v: [0; 3], steps: st },
    }
}

// reference: plain voxel DDA
pub fn trace_ref(w: &World, o: [f64; 3], d: [f64; 3], tmax: f64) -> Hit {
    let inv = [1.0 / d[0], 1.0 / d[1], 1.0 / d[2]];
    let mut st = 0;
    let mut t0: f64 = 0.0;
    let mut t1: f64 = tmax;
    let hi = [WX as f64, WY as f64, WZ as f64];
    for a in 0..3 {
        let (ta, tb) = ((0.0 - o[a]) * inv[a], (hi[a] - o[a]) * inv[a]);
        t0 = t0.max(ta.min(tb));
        t1 = t1.min(ta.max(tb));
    }
    if t0 >= t1 {
        return Hit::default();
    }
    match trace_level_ref(w, o, d, inv, t0, t1, &mut st) {
        Some((t, v)) => Hit { hit: true, t, v, steps: st },
        None => Hit { hit: false, t: t1, v: [0; 3], steps: st },
    }
}
pub fn trace_level_ref(w: &World, o: [f64; 3], d: [f64; 3], inv: [f64; 3], t0: f64, tmax: f64, st: &mut u32) -> Option<(f64, [i32; 3])> {
    let mut t = t0;
    let p = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
    let hi = [WX, WY, WZ];
    let mut c = [0i32; 3];
    let mut step = [0i32; 3];
    let mut tnext = [0f64; 3];
    let mut tdelta = [0f64; 3];
    for a in 0..3 {
        c[a] = (p[a].floor() as i32).clamp(0, hi[a] - 1);
        step[a] = if d[a] > 0.0 { 1 } else { -1 };
        tdelta[a] = inv[a].abs();
        let bound = if d[a] > 0.0 { (c[a] + 1) as f64 } else { c[a] as f64 };
        tnext[a] = (bound - o[a]) * inv[a];
    }
    loop {
        if t > tmax {
            return None;
        }
        *st += 1;
        if w.occ(c[0], c[1], c[2]) {
            return Some((t, c));
        }
        let a = if tnext[0] < tnext[1] && tnext[0] < tnext[2] {
            0
        } else if tnext[1] < tnext[2] {
            1
        } else {
            2
        };
        t = tnext[a];
        tnext[a] += tdelta[a];
        c[a] += step[a];
        if c[a] < 0 || c[a] >= hi[a] {
            return None;
        }
    }
}

pub const NB: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

pub struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        hash(self.0)
    }
    fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

// pick a random exposed face, uniformly over all exposed faces: brick chosen by face count (CDF), then rejection
pub struct Surf {
    bricks: Vec<([i32; 3], u64)>,
    cdf: Vec<u64>,
}
pub fn random_face(w: &World, sf: &Surf, rng: &mut Rng) -> ([i32; 3], usize) {
    let total = *sf.cdf.last().unwrap();
    let u = rng.next() % total;
    let i = sf.cdf.partition_point(|&c| c <= u);
    let b = sf.bricks[i].0;
    loop {
        let v = [b[0] * 8 + (rng.next() % 8) as i32, b[1] * 8 + (rng.next() % 8) as i32, b[2] * 8 + (rng.next() % 8) as i32];
        if !w.occ(v[0], v[1], v[2]) {
            continue;
        }
        let f = (rng.next() % 6) as usize;
        let n = NB[f];
        let y = v[1] + n[1];
        if y >= 0 && y < WY && !w.occ(v[0] + n[0], y, v[2] + n[2]) {
            return (v, f);
        }
    }
}

pub fn cosine_dir(n: [i32; 3], rng: &mut Rng) -> [f64; 3] {
    let (u1, u2) = (rng.f(), rng.f());
    let r = u1.sqrt();
    let ph = 2.0 * std::f64::consts::PI * u2;
    let (lx, ly, lz) = (r * ph.cos(), r * ph.sin(), (1.0 - u1).max(0.0).sqrt());
    // build basis around axis normal
    let nn = [n[0] as f64, n[1] as f64, n[2] as f64];
    let (t, b) = if n[0] != 0 { ([0.0, 1.0, 0.0], [0.0, 0.0, 1.0]) } else if n[1] != 0 { ([1.0, 0.0, 0.0], [0.0, 0.0, 1.0]) } else { ([1.0, 0.0, 0.0], [0.0, 1.0, 0.0]) };
    let mut d = [0.0; 3];
    for a in 0..3 {
        d[a] = t[a] * lx + b[a] * ly + nn[a] * lz;
        if d[a] == 0.0 {
            d[a] = 1e-9;
        }
    }
    d
}

pub fn face_origin(v: [i32; 3], f: usize, rng: &mut Rng) -> [f64; 3] {
    let n = NB[f];
    let mut o = [0.0; 3];
    for a in 0..3 {
        o[a] = v[a] as f64 + if n[a] > 0 { 1.0 + 1e-4 } else if n[a] < 0 { -1e-4 } else { rng.f() };
    }
    o
}

pub static CELLFACES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub static BRICKDIRS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn surface_stats(w: &World) -> (u64, u64, u64, u64, Surf) {
    // exposed faces, exposed voxels, surface 4^3 cells, surface bricks, sampler
    let (mut faces, mut vox, mut cells, mut sb) = (0u64, 0u64, 0u64, 0u64);
    let mut bricks = Vec::new();
    let mut cdf = Vec::new();
    for bz in 0..BZ {
        for by in 0..BY {
            for bx in 0..BX {
                let s = w.brick_state(bx, by, bz);
                if s == 0 {
                    continue;
                }
                if s == 1 {
                    let mut buried = true;
                    for n in NB {
                        let (x, y, z) = (bx + n[0], by + n[1], bz + n[2]);
                        if x < 0 || z < 0 || x >= BX || z >= BZ || y < 0 {
                            continue;
                        }
                        if y >= BY || w.brick_state(x, y, z) != 1 {
                            buried = false;
                        }
                    }
                    if buried {
                        continue;
                    }
                }
                let mut bf = 0u64;
                let mut cellm = [false; 8];
                let mut celld = [0u8; 8];
                for z in 0..8 {
                    for y in 0..8 {
                        for x in 0..8 {
                            let v = [bx * 8 + x, by * 8 + y, bz * 8 + z];
                            if !w.occ(v[0], v[1], v[2]) {
                                continue;
                            }
                            let mut e = 0;
                            let ci = ((x >> 2) + 2 * (y >> 2) + 4 * (z >> 2)) as usize;
                            for (k, n) in NB.iter().enumerate() {
                                let yy = v[1] + n[1];
                                if yy >= 0 && yy < WY && !w.occ(v[0] + n[0], yy, v[2] + n[2]) {
                                    e += 1;
                                    celld[ci] |= 1 << k;
                                }
                            }
                            bf += e;
                            if e > 0 {
                                vox += 1;
                                cellm[((x >> 2) + 2 * (y >> 2) + 4 * (z >> 2)) as usize] = true;
                            }
                        }
                    }
                }
                if bf > 0 {
                    faces += bf;
                    sb += 1;
                    cells += cellm.iter().filter(|b| **b).count() as u64;
                    CELLFACES.fetch_add(celld.iter().map(|d| d.count_ones() as u64).sum::<u64>(), std::sync::atomic::Ordering::Relaxed);
                    BRICKDIRS.fetch_add(celld.iter().fold(0u8, |a, d| a | d).count_ones() as u64, std::sync::atomic::Ordering::Relaxed);
                    bricks.push(([bx, by, bz], bf));
                    cdf.push(faces);
                }
            }
        }
    }
    (faces, vox, cells, sb, Surf { bricks, cdf })
}


// ---------------------------------------------------------------------------------------------
// Critic experiments (new code below this line).
// E1: distinct VSRC tiles (4^3 cell x face) and brick-level tiles (8^3 x face) hit by primary rays,
//     vs report 04's bound pixels/(4k)^2 (face-on) .. pixels/(4k) (grazing).
// E2: sun shadow ray steps vs sun elevation, with 8x4 SIMD32 tile utilisation.
// E3: upload bytes per blast: brick-granular COW vs whole-chunk-blob COW (report 05 6.4).
// ---------------------------------------------------------------------------------------------
fn norm(v: [f64; 3]) -> [f64; 3] {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    let mut r = [v[0] / l, v[1] / l, v[2] / l];
    for a in 0..3 {
        if r[a] == 0.0 {
            r[a] = 1e-9;
        }
    }
    r
}
fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn entering_face(o: [f64; 3], d: [f64; 3], t: f64, v: [i32; 3]) -> usize {
    let mut best = (f64::INFINITY, 0usize);
    for a in 0..3 {
        let plane = if d[a] > 0.0 { v[a] as f64 } else { v[a] as f64 + 1.0 };
        let dist = (o[a] + d[a] * t - plane).abs();
        if dist < best.0 {
            best = (dist, if d[a] > 0.0 { 2 * a + 1 } else { 2 * a });
        }
    }
    best.1
}
fn key(l: u64, c: [i32; 3], f: usize) -> u64 {
    (l << 62) | ((c[0] as u64 & 0xFFFF) << 40) | ((c[1] as u64 & 0xFFFF) << 24) | ((c[2] as u64 & 0xFFFF) << 8) | f as u64
}
fn pct(v: &mut Vec<u32>, p: f64) -> u32 {
    if v.is_empty() {
        return 0;
    }
    v.sort_unstable();
    v[((v.len() - 1) as f64 * p) as usize]
}
struct PixOut {
    hit: bool,
    t: f64,
    v: [i32; 3],
    f: usize,
    steps: u32,
}
fn render(w: &Arc<World>, cam: [f64; 3], fwd: [f64; 3], width: usize, height: usize) -> Vec<PixOut> {
    let up0 = [0.0, 1.0, 0.0];
    let right = norm(cross(fwd, up0));
    let up = cross(right, fwd);
    let tv = (30f64).to_radians().tan();
    let th = tv * width as f64 / height as f64;
    let nt = 4;
    let rows_per = (height + nt - 1) / nt;
    let parts: Vec<Vec<PixOut>> = (0..nt)
        .map(|ti| {
            let w = w.clone();
            thread::spawn(move || {
                let mut out = Vec::new();
                for j in ti * rows_per..((ti + 1) * rows_per).min(height) {
                    for i in 0..width {
                        let x = (2.0 * (i as f64 + 0.5) / width as f64 - 1.0) * th;
                        let y = (1.0 - 2.0 * (j as f64 + 0.5) / height as f64) * tv;
                        let d = norm([fwd[0] + x * right[0] + y * up[0], fwd[1] + x * right[1] + y * up[1], fwd[2] + x * right[2] + y * up[2]]);
                        let h = trace(&w, cam, d, 1e9);
                        let f = if h.hit { entering_face(cam, d, h.t, h.v) } else { 0 };
                        out.push(PixOut { hit: h.hit, t: h.t, v: h.v, f, steps: h.steps });
                    }
                }
                out
            })
        })
        .collect::<Vec<_>>()
        .into_iter()
        .map(|h| h.join().unwrap())
        .collect();
    parts.into_iter().flatten().collect()
}
fn warp_stats(steps: &[u32], width: usize, height: usize) -> (f64, f64) {
    // 8x4 tiles: util = sum / (32 * max); eff = sum over tiles of 32*max / pixels
    let (mut sum, mut paid) = (0u64, 0u64);
    for ty in (0..height).step_by(4) {
        for tx in (0..width).step_by(8) {
            let mut mx = 0u32;
            for y in ty..(ty + 4).min(height) {
                for x in tx..(tx + 8).min(width) {
                    let s = steps[y * width + x];
                    sum += s as u64;
                    mx = mx.max(s);
                }
            }
            paid += 32 * mx as u64;
        }
    }
    (if paid > 0 { sum as f64 / paid as f64 } else { 1.0 }, paid as f64 / (width * height) as f64)
}

fn motion(sc: &str) {
    // E4: first-time-seen VSRC tiles per frame for a camera moving forward (MID 1080p, kappa=1)
    let w = Arc::new(build(sc));
    let (cx, cz) = (40i32, 40i32);
    let mut gy = 0;
    for y in (0..WY).rev() {
        if w.occ(cx, y, cz) {
            gy = y;
            break;
        }
    }
    let pitch = -(8f64).to_radians();
    let fwd = norm([pitch.cos() * 0.7071, pitch.sin(), pitch.cos() * 0.7071]);
    let low = std::env::var("LOW").is_ok();
    let (width, height, kappa) = if low { (1280usize, 720usize, 2.0f64) } else { (1920usize, 1080usize, 1.0f64) };
    let theta = 2.0 * (30f64).to_radians().tan() / height as f64;
    let th0 = 1.0 / (theta * kappa);
    for &speed in &[8.0f64, 20.0] {
        let step_vox = speed / 60.0 / VOX_M;
        let mut seen = std::collections::HashSet::new();
        let mut news = Vec::new();
        for fr in 0..36 {
            let d = fr as f64 * step_vox * 0.7071;
            // keep eye height 1.7 m above the local ground
            let (px_, pz_) = ((cx as f64 + d) as i32, (cz as f64 + d) as i32);
            let mut g = 0;
            for y in (0..WY).rev() {
                if w.occ(px_, y, pz_) && y < 400 {
                    g = y;
                    break;
                }
            }
            let _ = gy;
            let cam = [cx as f64 + 0.5 + d, g as f64 + 68.5, cz as f64 + 0.5 + d];
            let px = render(&w, cam, fwd, width, height);
            let mut new_this = 0u64;
            let mut vis = std::collections::HashSet::new();
            for p in &px {
                if !p.hit {
                    continue;
                }
                let l = if p.t < th0 { 0 } else if p.t < 2.0 * th0 { 1 } else if p.t < 4.0 * th0 { 2 } else { 3 };
                let sh = 2 + l;
                let k = key(l as u64, [p.v[0] >> sh, p.v[1] >> sh, p.v[2] >> sh], p.f);
                vis.insert(k);
                if seen.insert(k) {
                    new_this += 1;
                }
            }
            news.push((new_this, vis.len()));
        }
        let steady: Vec<u64> = news[6..].iter().map(|x| x.0).collect();
        let mut sv: Vec<u32> = steady.iter().map(|&x| x as u32).collect();
        println!(
            "{{\"scene\":\"{}\",\"exp\":\"E4_new_tiles_per_frame\",\"cfg\":\"{}\",\"speed_m_s\":{},\"first_frame_tiles\":{},\"visible_tiles_mean\":{:.0},\"new_per_frame_mean_after6\":{:.0},\"new_per_frame_max_after6\":{},\"new_per_frame_p50\":{}}}",
            sc, if low { "LOW_720p_k2_60Hz" } else { "MID_1080p_k1_60Hz" }, speed, news[0].0, news.iter().map(|x| x.1 as f64).sum::<f64>() / news.len() as f64,
            steady.iter().sum::<u64>() as f64 / steady.len() as f64, steady.iter().max().unwrap(), pct(&mut sv, 0.5)
        );
    }
}


// E5: memory-sector footprint. Instrumented copy of trace_level that logs 32-byte sector ids of every load
// under gi_bench's layout: chunk state u8[], brick table u32[] (8 entries per sector), brick occupancy [u64;8]
// (64 B = 2 sectors; a voxel test reads one word).
fn sec(region: u64, byte: u64) -> u64 {
    (region << 60) | (byte >> 5)
}
fn trace_level_cnt(w: &World, o: [f64; 3], d: [f64; 3], inv: [f64; 3], level: u32, lo: [i32; 3], hi: [i32; 3], t0: f64, tmax: f64, log: &mut Vec<u64>) -> Option<(f64, [i32; 3])> {
    let s = [64, 8, 1][level as usize];
    let mut t = t0;
    let p = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
    let mut c = [0i32; 3];
    let mut step = [0i32; 3];
    let mut tnext = [0f64; 3];
    let mut tdelta = [0f64; 3];
    for a in 0..3 {
        let v = (p[a].floor() as i32).clamp(lo[a], hi[a] - 1);
        c[a] = v.div_euclid(s) * s;
        step[a] = if d[a] > 0.0 { 1 } else { -1 };
        tdelta[a] = (s as f64 * inv[a]).abs();
        let bound = if d[a] > 0.0 { (c[a] + s) as f64 } else { c[a] as f64 };
        tnext[a] = if d[a] != 0.0 { (bound - o[a]) * inv[a] } else { f64::INFINITY };
    }
    loop {
        if t > tmax {
            return None;
        }
        let state = match level {
            0 => {
                let i = ((c[0] / 64) + CX * ((c[1] / 64) + CY * (c[2] / 64))) as u64;
                log.push(sec(0, i));
                w.chunk[i as usize]
            }
            1 => {
                let i = bidx(c[0] / 8, c[1] / 8, c[2] / 8) as u64;
                log.push(sec(1, i * 4));
                w.brick_state(c[0] / 8, c[1] / 8, c[2] / 8)
            }
            _ => {
                let i = bidx(c[0] >> 3, c[1] >> 3, c[2] >> 3) as u64;
                log.push(sec(1, i * 4));
                let e = w.btab[i as usize];
                if e >= 2 {
                    log.push(sec(2, (e as u64 - 2) * 64 + (c[2] & 7) as u64 * 8));
                }
                w.occ(c[0], c[1], c[2]) as u8
            }
        };
        if state == 1 {
            let p = [o[0] + d[0] * t, o[1] + d[1] * t, o[2] + d[2] * t];
            let mut v = [0; 3];
            for a in 0..3 {
                v[a] = (p[a].floor() as i32).clamp(c[a], c[a] + s - 1);
            }
            return Some((t, v));
        } else if state == 2 {
            let clo = c;
            let chi = [c[0] + s, c[1] + s, c[2] + s];
            if let Some(r) = trace_level_cnt(w, o, d, inv, level + 1, clo, chi, t, tmax, log) {
                return Some(r);
            }
        }
        let a = if tnext[0] < tnext[1] && tnext[0] < tnext[2] { 0 } else if tnext[1] < tnext[2] { 1 } else { 2 };
        t = tnext[a];
        tnext[a] += tdelta[a];
        c[a] += step[a] * s;
        if c[a] < lo[a] || c[a] >= hi[a] {
            return None;
        }
    }
}
fn trace_cnt(w: &World, o: [f64; 3], d: [f64; 3], tmax: f64, log: &mut Vec<u64>) -> bool {
    let inv = [1.0 / d[0], 1.0 / d[1], 1.0 / d[2]];
    let (mut t0, mut t1): (f64, f64) = (0.0, tmax);
    let hi = [WX as f64, WY as f64, WZ as f64];
    for a in 0..3 {
        let (ta, tb) = ((0.0 - o[a]) * inv[a], (hi[a] - o[a]) * inv[a]);
        t0 = t0.max(ta.min(tb));
        t1 = t1.min(ta.max(tb));
    }
    if t0 >= t1 {
        return false;
    }
    trace_level_cnt(w, o, d, inv, 0, [0, 0, 0], [WX, WY, WZ], t0, t1, log).is_some()
}
fn sectors(sc: &str) {
    let w = Arc::new(build(sc));
    let (cx, cz) = (40i32, 40i32);
    let mut gy = 0;
    for y in (0..WY).rev() {
        if w.occ(cx, y, cz) {
            gy = y;
            break;
        }
    }
    let cam = [cx as f64 + 0.5, gy as f64 + 68.5, cz as f64 + 0.5];
    let pitch = -(8f64).to_radians();
    let fwd = norm([pitch.cos() * 0.7071, pitch.sin(), pitch.cos() * 0.7071]);
    let (width, height) = (1920usize, 1080usize);
    let up0 = [0.0, 1.0, 0.0];
    let right = norm(cross(fwd, up0));
    let up = cross(right, fwd);
    let tv = (30f64).to_radians().tan();
    let th = tv * width as f64 / height as f64;
    // primary: per 8x4 tile, distinct sectors (sample every 4th tile row/col to save time)
    let (mut tiles, mut dist_sum, mut raw_sum) = (0u64, 0u64, 0u64);
    let mut log = Vec::new();
    for ty in (0..height / 4).step_by(4) {
        for tx in (0..width / 8).step_by(4) {
            log.clear();
            for y in ty * 4..ty * 4 + 4 {
                for x in tx * 8..tx * 8 + 8 {
                    let xx = (2.0 * (x as f64 + 0.5) / width as f64 - 1.0) * th;
                    let yy = (1.0 - 2.0 * (y as f64 + 0.5) / height as f64) * tv;
                    let d = norm([fwd[0] + xx * right[0] + yy * up[0], fwd[1] + xx * right[1] + yy * up[1], fwd[2] + xx * right[2] + yy * up[2]]);
                    trace_cnt(&w, cam, d, 1e9, &mut log);
                }
            }
            raw_sum += log.len() as u64;
            log.sort_unstable();
            log.dedup();
            dist_sum += log.len() as u64;
            tiles += 1;
        }
    }
    println!("{{\"scene\":\"{}\",\"exp\":\"E5_sectors\",\"ray\":\"primary_8x4_tile\",\"loads_per_ray\":{:.1},\"distinct_32B_sectors_per_ray\":{:.2},\"bytes_per_ray_if_no_L2_reuse\":{:.0}}}", sc, raw_sum as f64 / (tiles * 32) as f64, dist_sum as f64 / (tiles * 32) as f64, 32.0 * dist_sum as f64 / (tiles * 32) as f64);
    // incoherent diffuse rays: 32 independent surface samples per "warp"
    let (_f, _v, _c, _sb, surf) = surface_stats(&w);
    for &lm in &[0.5f64, 1e6] {
        let mut rng = Rng(9090);
        let (mut warps, mut dist_sum, mut raw_sum) = (0u64, 0u64, 0u64);
        for _ in 0..4000 {
            log.clear();
            for _ in 0..32 {
                let (v, f) = random_face(&w, &surf, &mut rng);
                let o = face_origin(v, f, &mut rng);
                let d = cosine_dir(NB[f], &mut rng);
                trace_cnt(&w, o, d, lm / VOX_M, &mut log);
            }
            raw_sum += log.len() as u64;
            log.sort_unstable();
            log.dedup();
            dist_sum += log.len() as u64;
            warps += 1;
        }
        println!("{{\"scene\":\"{}\",\"exp\":\"E5_sectors\",\"ray\":\"incoherent_cosine_maxlen_{}m\",\"loads_per_ray\":{:.1},\"distinct_32B_sectors_per_ray\":{:.2},\"bytes_per_ray_if_no_L2_reuse\":{:.0}}}", sc, if lm > 1e5 { -1.0 } else { lm }, raw_sum as f64 / (warps * 32) as f64, dist_sum as f64 / (warps * 32) as f64, 32.0 * dist_sum as f64 / (warps * 32) as f64);
    }
}

// E6: VSRC pool entries implied by page-per-brick allocation (report 04 6.3: page entries = popcount(tile_mask),
// tile_mask = 8 cells x 6 dirs with any exposed face, size classes 4/8/16/32/48) for the LOD0 bricks hit by primary rays.
fn brick_tile_mask(w: &World, bx: i32, by: i32, bz: i32) -> u64 {
    let mut m = 0u64;
    for z in 0..8 {
        for y in 0..8 {
            for x in 0..8 {
                let v = [bx * 8 + x, by * 8 + y, bz * 8 + z];
                if !w.occ(v[0], v[1], v[2]) {
                    continue;
                }
                let ci = ((x >> 2) + 2 * (y >> 2) + 4 * (z >> 2)) as u64;
                for (k, n) in NB.iter().enumerate() {
                    let yy = v[1] + n[1];
                    if yy >= 0 && yy < WY && !w.occ(v[0] + n[0], yy, v[2] + n[2]) {
                        m |= 1u64 << (ci * 6 + k as u64);
                    }
                }
            }
        }
    }
    m
}
fn pool_entries(sc: &str) {
    let w = Arc::new(build(sc));
    let (cx, cz) = (40i32, 40i32);
    let mut gy = 0;
    for y in (0..WY).rev() {
        if w.occ(cx, y, cz) {
            gy = y;
            break;
        }
    }
    let cam = [cx as f64 + 0.5, gy as f64 + 68.5, cz as f64 + 0.5];
    let pitch = -(8f64).to_radians();
    let fwd = norm([pitch.cos() * 0.7071, pitch.sin(), pitch.cos() * 0.7071]);
    for &(name, width, height, kappa) in &[("LOW_720p_k2", 1280usize, 720usize, 2.0f64), ("MID_1080p_k1", 1920, 1080, 1.0)] {
        let theta = 2.0 * (30f64).to_radians().tan() / height as f64;
        let th0 = 1.0 / (theta * kappa);
        let px = render(&w, cam, fwd, width, height);
        let mut bricks = std::collections::BTreeSet::new();
        let mut tiles = std::collections::HashSet::new();
        for p in &px {
            if p.hit && p.t < th0 {
                bricks.insert((p.v[0] >> 3, p.v[1] >> 3, p.v[2] >> 3));
                tiles.insert(key(0, [p.v[0] >> 2, p.v[1] >> 2, p.v[2] >> 2], p.f));
            }
        }
        let (mut exact, mut classed) = (0u64, 0u64);
        for b in &bricks {
            let n = brick_tile_mask(&w, b.0, b.1, b.2).count_ones() as u64;
            exact += n;
            classed += [4u64, 8, 16, 32, 48].iter().copied().find(|&c| c >= n).unwrap_or(48);
        }
        println!("{{\"scene\":\"{}\",\"exp\":\"E6_vsrc_pool_entries\",\"cfg\":\"{}\",\"lod0_visible_tiles\":{},\"lod0_visible_bricks\":{},\"entries_all_exposed_tiles_of_visible_bricks\":{},\"entries_with_size_classes\":{},\"ratio_to_visible_tiles\":{:.1}}}", sc, name, tiles.len(), bricks.len(), exact, classed, classed as f64 / tiles.len().max(1) as f64);
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(|s| s == "--pool").unwrap_or(false) {
        for sc in &args[1..] {
            pool_entries(sc);
        }
        return;
    }
    if args.first().map(|s| s == "--sectors").unwrap_or(false) {
        for sc in &args[1..] {
            sectors(sc);
        }
        return;
    }
    if args.first().map(|s| s == "--motion").unwrap_or(false) {
        for sc in &args[1..] {
            motion(sc);
        }
        return;
    }
    let scenes: Vec<String> = args;
    let scenes = if scenes.is_empty() { vec!["terrain".into(), "forest".into(), "rubble".into(), "city".into()] } else { scenes };
    println!("{{\"machine\":\"4-vCPU Xeon @2.30GHz AVX-512 VM, rustc 1.97\",\"world_vox\":[{},{},{}],\"voxel_m\":{}}}", WX, WY, WZ, VOX_M);
    for sc in scenes {
        let t0 = Instant::now();
        let w = Arc::new(build(&sc));
        eprintln!("{} built in {:.1}s, {} mixed bricks", sc, t0.elapsed().as_secs_f64(), w.bricks.len());
        // camera: 1.7 m above ground near the (40,40) corner, looking diagonally into the world, pitch -8 deg
        let (cx, cz) = (40i32, 40i32);
        let mut gy = 0;
        for y in (0..WY).rev() {
            if w.occ(cx, y, cz) {
                gy = y;
                break;
            }
        }
        let cam = [cx as f64 + 0.5, gy as f64 + 68.5, cz as f64 + 0.5];
        let pitch = -(8f64).to_radians();
        let fwd = norm([pitch.cos() * 0.7071, pitch.sin(), pitch.cos() * 0.7071]);
        // ---------------- E1 + primary warp util ----------------
        for &(name, width, height, kappa) in &[("LOW_720p_k2", 1280usize, 720usize, 2.0f64), ("MID_1080p_k1", 1920, 1080, 1.0), ("HIGH_1440p_k1", 2560, 1440, 1.0)] {
            let theta = 2.0 * (30f64).to_radians().tan() / height as f64;
            let th0 = 1.0 / (theta * kappa); // LOD0 handoff distance in voxels (report 02 t_hand)
            let px = render(&w, cam, fwd, width, height);
            let mut tiles = std::collections::HashSet::new();
            let mut btiles = std::collections::HashSet::new();
            let mut tiles_lod0only = std::collections::HashSet::new();
            let mut hits = 0u64;
            let mut lodcount = [0u64; 4];
            for p in &px {
                if !p.hit {
                    continue;
                }
                hits += 1;
                let l = if p.t < th0 { 0 } else if p.t < 2.0 * th0 { 1 } else if p.t < 4.0 * th0 { 2 } else { 3 };
                lodcount[l as usize] += 1;
                let sh = 2 + l;
                tiles.insert(key(l as u64, [p.v[0] >> sh, p.v[1] >> sh, p.v[2] >> sh], p.f));
                btiles.insert(key(l as u64, [p.v[0] >> (sh + 1), p.v[1] >> (sh + 1), p.v[2] >> (sh + 1)], p.f));
                tiles_lod0only.insert(key(0, [p.v[0] >> 2, p.v[1] >> 2, p.v[2] >> 2], p.f));
            }
            let npx = (width * height) as f64;
            let steps: Vec<u32> = px.iter().map(|p| p.steps).collect();
            let (util, eff) = warp_stats(&steps, width, height);
            let mut sv = steps.clone();
            println!(
                "{{\"scene\":\"{}\",\"exp\":\"E1_visible_tiles\",\"cfg\":\"{}\",\"pixels\":{},\"hit_px\":{},\"lod_hits\":[{},{},{},{}],\"t_hand0_m\":{:.2},\"tiles_cell4xdir\":{},\"tiles_per_hit_px\":{:.3},\"tiles_brick8xdir\":{},\"tiles_cell4_if_all_lod0\":{},\"bound04_faceon\":{:.0},\"bound04_grazing\":{:.0},\"primary_mean_steps\":{:.1},\"primary_p99\":{},\"primary_simd32_util\":{:.2},\"primary_eff_lane_steps\":{:.1}}}",
                sc, name, npx, hits, lodcount[0], lodcount[1], lodcount[2], lodcount[3], th0 * VOX_M, tiles.len(), tiles.len() as f64 / hits.max(1) as f64, btiles.len(), tiles_lod0only.len(),
                npx / (16.0 * kappa * kappa), npx / (4.0 * kappa),
                steps.iter().map(|&s| s as f64).sum::<f64>() / npx, pct(&mut sv, 0.99), util, eff
            );
            // ---------------- E2: sun rays vs elevation (MID config only) ----------------
            if name != "MID_1080p_k1" {
                continue;
            }
            for &el_deg in &[3.0f64, 6.0, 10.0, 20.0, 35.0, 60.0] {
                let el = el_deg.to_radians();
                let az = (30f64).to_radians();
                let sd = norm([el.cos() * az.cos(), el.sin(), el.cos() * az.sin()]);
                let nt = 4;
                let chunk = (px.len() + nt - 1) / nt;
                let pxa = Arc::new(px.iter().map(|p| (p.hit, p.t, p.v, p.f)).collect::<Vec<_>>());
                let res: Vec<Vec<(u32, bool, bool)>> = (0..nt)
                    .map(|ti| {
                        let w = w.clone();
                        let pxa = pxa.clone();
                        let d0 = norm([fwd[0], fwd[1], fwd[2]]);
                        let _ = d0;
                        thread::spawn(move || {
                            let mut out = Vec::new();
                            for k in ti * chunk..((ti + 1) * chunk).min(pxa.len()) {
                                let (hit, _t, v, f) = pxa[k];
                                if !hit {
                                    out.push((0, false, false));
                                    continue;
                                }
                                let n = NB[f];
                                if n[0] as f64 * sd[0] + n[1] as f64 * sd[1] + n[2] as f64 * sd[2] <= 0.0 {
                                    out.push((0, false, false));
                                    continue;
                                }
                                // origin: centre of the hit face, nudged out along the normal
                                let mut o = [v[0] as f64 + 0.5, v[1] as f64 + 0.5, v[2] as f64 + 0.5];
                                for a in 0..3 {
                                    o[a] += n[a] as f64 * (0.5 + 1e-3);
                                }
                                let h = trace(&w, o, sd, 1e9);
                                out.push((h.steps, true, h.hit));
                            }
                            out
                        })
                    })
                    .collect::<Vec<_>>()
                    .into_iter()
                    .map(|h| h.join().unwrap())
                    .collect();
                let flat: Vec<(u32, bool, bool)> = res.into_iter().flatten().collect();
                let steps: Vec<u32> = flat.iter().map(|r| r.0).collect();
                let traced: Vec<u32> = flat.iter().filter(|r| r.1).map(|r| r.0).collect();
                let occl = flat.iter().filter(|r| r.1 && r.2).count();
                let (util, eff) = warp_stats(&steps, width, height);
                let mut tv2 = traced.clone();
                println!(
                    "{{\"scene\":\"{}\",\"exp\":\"E2_sun_steps\",\"cfg\":\"{}\",\"sun_elev_deg\":{},\"rays\":{},\"mean_steps\":{:.1},\"p99\":{},\"max\":{},\"occluded_frac\":{:.3},\"simd32_util\":{:.2},\"eff_lane_steps_per_px\":{:.1}}}",
                    sc, name, el_deg, traced.len(), traced.iter().map(|&s| s as f64).sum::<f64>() / traced.len().max(1) as f64, pct(&mut tv2, 0.99), tv2.last().copied().unwrap_or(0), occl as f64 / traced.len().max(1) as f64, util, eff
                );
            }
        }
        // ---------------- E3: blast upload bytes, brick COW vs chunk-blob COW ----------------
        let (_f, _v, _c, _sb, surf) = surface_stats(&w);
        let b_mixed = 110.0f64; // report 01: mean B8P mixed-brick payload 87-133 B
        for &rm in &[0.5f64, 1.0, 3.0] {
            let r = rm / VOX_M;
            let mut rng = Rng(4242 + (rm * 10.0) as u64);
            let trials = 20;
            let (mut brick_bytes, mut chunk_bytes, mut nb, mut nc) = (0f64, 0f64, 0u64, 0u64);
            for _ in 0..trials {
                let (v, _) = random_face(&w, &surf, &mut rng);
                let c = [v[0] as f64 + 0.5, v[1] as f64 + 0.5, v[2] as f64 + 0.5];
                let ri = r.ceil() as i32 + 1;
                let mut touched = std::collections::BTreeSet::new();
                for z in (v[2] - ri).max(0)..=(v[2] + ri).min(WZ - 1) {
                    for y in (v[1] - ri).max(0)..=(v[1] + ri).min(WY - 1) {
                        for x in (v[0] - ri).max(0)..=(v[0] + ri).min(WX - 1) {
                            let (dx, dy, dz) = (x as f64 + 0.5 - c[0], y as f64 + 0.5 - c[1], z as f64 + 0.5 - c[2]);
                            if dx * dx + dy * dy + dz * dz < r * r && w.occ(x, y, z) {
                                touched.insert((x >> 3, y >> 3, z >> 3));
                            }
                        }
                    }
                }
                let chunks: std::collections::BTreeSet<(i32, i32, i32)> = touched.iter().map(|b| (b.0 >> 3, b.1 >> 3, b.2 >> 3)).collect();
                nb += touched.len() as u64;
                nc += chunks.len() as u64;
                brick_bytes += touched.len() as f64 * (b_mixed + 4.0);
                for ch in &chunks {
                    let (mut nonempty, mut mixed) = (0u64, 0u64);
                    for bz in ch.2 * 8..ch.2 * 8 + 8 {
                        for by in ch.1 * 8..ch.1 * 8 + 8 {
                            for bx in ch.0 * 8..ch.0 * 8 + 8 {
                                let s = w.brick_state(bx, by, bz);
                                if s != 0 {
                                    nonempty += 1;
                                }
                                if s == 2 || touched.contains(&(bx, by, bz)) {
                                    mixed += 1;
                                }
                            }
                        }
                    }
                    chunk_bytes += 16.0 + 128.0 + 4.0 * nonempty as f64 + b_mixed * mixed as f64;
                }
            }
            let tr = trials as f64;
            println!(
                "{{\"scene\":\"{}\",\"exp\":\"E3_blast_upload\",\"r_m\":{},\"bricks_touched\":{:.0},\"chunks_touched\":{:.1},\"brick_cow_KB\":{:.1},\"chunk_blob_cow_KB\":{:.1},\"amplification\":{:.2}}}",
                sc, rm, nb as f64 / tr, nc as f64 / tr, brick_bytes / tr / 1024.0, chunk_bytes / tr / 1024.0, chunk_bytes / brick_bytes
            );
        }
    }
}
