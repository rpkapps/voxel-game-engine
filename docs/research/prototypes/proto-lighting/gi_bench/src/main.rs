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

const WX: i32 = 1024;
const WY: i32 = 512;
const WZ: i32 = 1024; // 25.6 x 12.8 x 25.6 m at 2.5 cm
const BX: i32 = WX / 8;
const BY: i32 = WY / 8;
const BZ: i32 = WZ / 8;
const CX: i32 = WX / 64;
const CY: i32 = WY / 64;
const CZ: i32 = WZ / 64;
const VOX_M: f64 = 0.025;

fn hash(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E3779B97F4A7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
    x ^ (x >> 31)
}
fn h3(x: i64, y: i64, z: i64, s: u64) -> u64 {
    hash((x as u64).wrapping_mul(0x9E3779B1) ^ (y as u64).wrapping_mul(0x85EBCA77) ^ (z as u64).wrapping_mul(0xC2B2AE3D) ^ s.wrapping_mul(0x27D4EB2F))
}
fn rnd2(x: i64, z: i64, s: u64) -> f64 {
    (h3(x, 0, z, s) >> 11) as f64 / (1u64 << 53) as f64
}
fn vnoise2(x: f64, z: f64, s: u64) -> f64 {
    let (xi, zi) = (x.floor() as i64, z.floor() as i64);
    let (fx, fz) = (x - x.floor(), z - z.floor());
    let (ux, uz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let (a, b, c, d) = (rnd2(xi, zi, s), rnd2(xi + 1, zi, s), rnd2(xi, zi + 1, s), rnd2(xi + 1, zi + 1, s));
    let ab = a + (b - a) * ux;
    ab + ((c + (d - c) * ux) - ab) * uz
}
fn fbm(x: f64, z: f64, s: u64, oct: u32) -> f64 {
    let (mut a, mut f, mut v) = (0.5, 1.0, 0.0);
    for o in 0..oct {
        v += a * (vnoise2(x * f, z * f, s + o as u64) - 0.5);
        a *= 0.5;
        f *= 2.0;
    }
    v
}

// Sparse world: brick table (0 empty, 1 full, n>=2 -> bricks[n-2]); chunk state (0 empty,1 full,2 mixed).
struct World {
    btab: Vec<u32>,
    bricks: Vec<[u64; 8]>,
    chunk: Vec<u8>,
}
#[inline]
fn bidx(x: i32, y: i32, z: i32) -> usize {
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

fn build(scene: &str) -> World {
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
struct Hit {
    hit: bool,
    t: f64,
    v: [i32; 3],
    steps: u32,
}

// Generic DDA over cells of size `s` inside box [lo, hi) (voxel units), starting at parameter t0.
// state(cell_min) -> 0 empty, 1 full (hit), 2 mixed (descend).
fn trace_level(w: &World, o: [f64; 3], d: [f64; 3], inv: [f64; 3], level: u32, lo: [i32; 3], hi: [i32; 3], t0: f64, tmax: f64, st: &mut u32) -> Option<(f64, [i32; 3])> {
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

fn trace(w: &World, o: [f64; 3], d: [f64; 3], tmax: f64) -> Hit {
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
fn trace_ref(w: &World, o: [f64; 3], d: [f64; 3], tmax: f64) -> Hit {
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
fn trace_level_ref(w: &World, o: [f64; 3], d: [f64; 3], inv: [f64; 3], t0: f64, tmax: f64, st: &mut u32) -> Option<(f64, [i32; 3])> {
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

const NB: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];

struct Rng(u64);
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
struct Surf {
    bricks: Vec<([i32; 3], u64)>,
    cdf: Vec<u64>,
}
fn random_face(w: &World, sf: &Surf, rng: &mut Rng) -> ([i32; 3], usize) {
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

fn cosine_dir(n: [i32; 3], rng: &mut Rng) -> [f64; 3] {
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

fn face_origin(v: [i32; 3], f: usize, rng: &mut Rng) -> [f64; 3] {
    let n = NB[f];
    let mut o = [0.0; 3];
    for a in 0..3 {
        o[a] = v[a] as f64 + if n[a] > 0 { 1.0 + 1e-4 } else if n[a] < 0 { -1e-4 } else { rng.f() };
    }
    o
}

static CELLFACES: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static BRICKDIRS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
fn surface_stats(w: &World) -> (u64, u64, u64, u64, Surf) {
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

fn main() {
    let scenes: Vec<String> = std::env::args().skip(1).collect();
    let scenes = if scenes.is_empty() { vec!["terrain".into(), "rubble".into(), "forest".into(), "city".into()] } else { scenes };
    let foot_m2 = (WX as f64 * VOX_M) * (WZ as f64 * VOX_M);
    println!("{{\"machine\":\"4-core Xeon AVX-512 VM\",\"world_vox\":[{},{},{}],\"voxel_m\":{},\"footprint_m2\":{:.2}}}", WX, WY, WZ, VOX_M, foot_m2);
    for sc in scenes {
        let t = Instant::now();
        let w = Arc::new(build(&sc));
        let build_s = t.elapsed().as_secs_f64();
        let (faces, vox, cells, sb, surf) = surface_stats(&w);
        let surf = Arc::new(surf);
        let cf = CELLFACES.swap(0, std::sync::atomic::Ordering::Relaxed);
        let bd = BRICKDIRS.swap(0, std::sync::atomic::Ordering::Relaxed);
        println!("{{\"scene\":\"{}\",\"surface_cell4_dirs_per_m2\":{:.1},\"surface_brick_dirs_per_m2\":{:.1}}}", sc, cf as f64 / foot_m2, bd as f64 / foot_m2);
        if std::env::var("STATS_ONLY").is_ok() { continue; }
        println!(
            "{{\"scene\":\"{}\",\"build_s\":{:.1},\"mixed_bricks\":{},\"exposed_faces_per_m2\":{:.0},\"exposed_voxels_per_m2\":{:.0},\"surface_cells4_per_m2\":{:.1},\"surface_bricks_per_m2\":{:.2},\"faces_per_surface_brick\":{:.1}}}",
            sc,
            build_s,
            w.bricks.len(),
            faces as f64 / foot_m2,
            vox as f64 / foot_m2,
            cells as f64 / foot_m2,
            sb as f64 / foot_m2,
            faces as f64 / sb as f64
        );
        // correctness: hierarchical vs reference on 20k random diffuse rays (unbounded)
        {
            let mut rng = Rng(12345);
            let mut mism = 0;
            let n = 20000;
            for _ in 0..n {
                let (v, f) = random_face(&w, &surf, &mut rng);
                let o = face_origin(v, f, &mut rng);
                let d = cosine_dir(NB[f], &mut rng);
                let a = trace(&w, o, d, 1e9);
                let b = trace_ref(&w, o, d, 1e9);
                if a.hit != b.hit || (a.hit && a.v != b.v) {
                    mism += 1;
                }
            }
            println!("{{\"scene\":\"{}\",\"check\":\"hier_vs_ref_hit_voxel\",\"rays\":{},\"mismatches\":{}}}", sc, n, mism);
        }
        // diffuse rays by max length
        for &lm in &[0.25f64, 1.0, 4.0, 16.0, 1e6] {
            let tmax = lm / VOX_M;
            let nthreads = 4;
            let per = 50000;
            let t0 = Instant::now();
            let res: Vec<(u64, u64, f64, u64, u64)> = (0..nthreads)
                .map(|ti| {
                    let w = w.clone();
                    let surf = surf.clone();
                    thread::spawn(move || {
                        let mut rng = Rng(777 + ti as u64 * 1000003 + (lm * 1000.0) as u64);
                        let (mut steps, mut hits, mut tsum, mut refsteps, mut maxs) = (0u64, 0u64, 0f64, 0u64, 0u64);
                        for i in 0..per {
                            let (v, f) = random_face(&w, &surf, &mut rng);
                            let o = face_origin(v, f, &mut rng);
                            let d = cosine_dir(NB[f], &mut rng);
                            let h = trace(&w, o, d, tmax);
                            steps += h.steps as u64;
                            maxs = maxs.max(h.steps as u64);
                            if h.hit {
                                hits += 1;
                                tsum += h.t;
                            }
                            if i % 10 == 0 {
                                refsteps += trace_ref(&w, o, d, tmax).steps as u64;
                            }
                        }
                        (steps, hits, tsum, refsteps, maxs)
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
                .map(|h| h.join().unwrap())
                .collect();
            let el = t0.elapsed().as_secs_f64();
            let n = (nthreads * per) as f64;
            let steps: u64 = res.iter().map(|r| r.0).sum();
            let hits: u64 = res.iter().map(|r| r.1).sum();
            let tsum: f64 = res.iter().map(|r| r.2).sum();
            let rsteps: u64 = res.iter().map(|r| r.3).sum();
            let maxs: u64 = res.iter().map(|r| r.4).max().unwrap();
            println!(
                "{{\"scene\":\"{}\",\"ray\":\"diffuse\",\"max_len_m\":{},\"mean_steps\":{:.1},\"max_steps\":{},\"ref_dda_mean_steps\":{:.1},\"hit_frac\":{:.3},\"mean_hit_dist_m\":{:.3},\"cpu_mrays_s_4thr_incl_10pct_ref\":{:.2}}}",
                sc,
                if lm > 1e5 { -1.0 } else { lm },
                steps as f64 / n,
                maxs,
                rsteps as f64 / (n / 10.0),
                hits as f64 / n,
                if hits > 0 { tsum / hits as f64 * VOX_M } else { 0.0 },
                n / el / 1e6
            );
        }
        // sun rays: elevation 35 deg, azimuth 30 deg, from faces facing the sun
        {
            let el = 35f64.to_radians();
            let az = 30f64.to_radians();
            let sd = [el.cos() * az.cos(), el.sin(), el.cos() * az.sin()];
            let mut rng = Rng(999);
            let (mut steps, mut occl, mut n) = (0u64, 0u64, 0u64);
            while n < 100000 {
                let (v, f) = random_face(&w, &surf, &mut rng);
                let nn = NB[f];
                if (nn[0] as f64) * sd[0] + (nn[1] as f64) * sd[1] + (nn[2] as f64) * sd[2] <= 0.0 {
                    continue;
                }
                let o = face_origin(v, f, &mut rng);
                let h = trace(&w, o, sd, 1e9);
                steps += h.steps as u64;
                occl += h.hit as u64;
                n += 1;
            }
            println!("{{\"scene\":\"{}\",\"ray\":\"sun\",\"mean_steps\":{:.1},\"occluded_frac\":{:.3}}}", sc, steps as f64 / n as f64, occl as f64 / n as f64);
        }
        // destruction invalidation
        for &rm in &[0.25f64, 1.0, 3.0] {
            let r = rm / VOX_M;
            let mut rng = Rng(4242);
            let trials = 20;
            let (mut newf, mut sbt, mut remv) = (0u64, 0u64, 0u64);
            let mut probes = [0u64; 3];
            for _ in 0..trials {
                let (v, _) = random_face(&w, &surf, &mut rng);
                let c = [v[0] as f64 + 0.5, v[1] as f64 + 0.5, v[2] as f64 + 0.5];
                let inside = |x: i32, y: i32, z: i32| {
                    let (dx, dy, dz) = (x as f64 + 0.5 - c[0], y as f64 + 0.5 - c[1], z as f64 + 0.5 - c[2]);
                    dx * dx + dy * dy + dz * dz < r * r
                };
                let occ2 = |x: i32, y: i32, z: i32| w.occ(x, y, z) && !inside(x, y, z);
                let ri = r.ceil() as i32 + 1;
                let mut touched = std::collections::BTreeSet::new();
                for z in v[2] - ri..=v[2] + ri {
                    for y in v[1] - ri..=v[1] + ri {
                        for x in v[0] - ri..=v[0] + ri {
                            if w.occ(x, y, z) && inside(x, y, z) {
                                remv += 1;
                                touched.insert((x >> 3, y >> 3, z >> 3));
                            }
                            if !occ2(x, y, z) {
                                continue;
                            }
                            for n in NB {
                                let (a, b, cc) = (x + n[0], y + n[1], z + n[2]);
                                if !occ2(a, b, cc) && w.occ(a, b, cc) {
                                    newf += 1;
                                    touched.insert((x >> 3, y >> 3, z >> 3));
                                }
                            }
                        }
                    }
                }
                sbt += touched.len() as u64;
                // DDGI-style wake box: probes inside the blast AABB grown by one probe spacing
                for (k, sp) in [0.5f64, 1.0, 2.0].iter().enumerate() {
                    let side = 2.0 * (rm + sp);
                    let per_axis = (side / sp).floor() + 1.0;
                    probes[k] += (per_axis * per_axis * per_axis) as u64;
                }
            }
            let tr = trials as f64;
            println!(
                "{{\"scene\":\"{}\",\"blast_r_m\":{},\"removed_voxels\":{:.0},\"new_exposed_faces\":{:.0},\"bricks_touched\":{:.0},\"ddgi_wake_probes_0.5m\":{:.0},\"_1m\":{:.0},\"_2m\":{:.0}}}",
                sc,
                rm,
                remv as f64 / tr,
                newf as f64 / tr,
                sbt as f64 / tr,
                probes[0] as f64 / tr,
                probes[1] as f64 / tr,
                probes[2] as f64 / tr
            );
        }
    }
}
