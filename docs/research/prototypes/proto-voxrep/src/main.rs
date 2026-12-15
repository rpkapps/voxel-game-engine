// Throwaway prototype: measures bytes/voxel of several voxel representations on synthetic
// cm-scale content, plus CPU edit (carve) throughput and point-query cost.
// Not engine code. Single-threaded unless noted. Deterministic content (fixed seeds).
use std::collections::HashMap;
use std::time::Instant;

const X: usize = 1024;
const Y: usize = 256;
const Z: usize = 1024;

// ---------------------------------------------------------------- utilities
#[inline]
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}
#[inline]
fn h3(x: i64, y: i64, z: i64, s: u64) -> u64 {
    mix((x as u64).wrapping_mul(0x9E3779B97F4A7C15)
        ^ (y as u64).wrapping_mul(0xC2B2AE3D27D4EB4F)
        ^ (z as u64).wrapping_mul(0x165667B19E3779F9)
        ^ s.wrapping_mul(0xD6E8FEB86659FD93))
}
#[inline]
fn f01(h: u64) -> f32 {
    (h >> 40) as f32 / (1u64 << 24) as f32
}
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E3779B97F4A7C15);
        mix(self.0)
    }
    fn f(&mut self) -> f32 {
        f01(self.next())
    }
    fn range(&mut self, a: i64, b: i64) -> i64 {
        a + (self.next() % ((b - a) as u64).max(1)) as i64
    }
}
fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}
fn vnoise2(x: f32, z: f32, s: u64) -> f32 {
    let (xi, zi) = (x.floor() as i64, z.floor() as i64);
    let (fx, fz) = (smooth(x - xi as f32), smooth(z - zi as f32));
    let a = f01(h3(xi, 0, zi, s));
    let b = f01(h3(xi + 1, 0, zi, s));
    let c = f01(h3(xi, 0, zi + 1, s));
    let d = f01(h3(xi + 1, 0, zi + 1, s));
    (a + (b - a) * fx) + ((c + (d - c) * fx) - (a + (b - a) * fx)) * fz
}
fn fbm2(x: f32, z: f32, s: u64) -> f32 {
    let (mut sum, mut amp, mut fr, mut norm) = (0.0, 0.5, 1.0, 0.0);
    for o in 0..4 {
        sum += amp * vnoise2(x * fr, z * fr, s + o);
        norm += amp;
        amp *= 0.5;
        fr *= 2.0;
    }
    sum / norm
}
fn vnoise3(x: f32, y: f32, z: f32, s: u64) -> f32 {
    let (xi, yi, zi) = (x.floor() as i64, y.floor() as i64, z.floor() as i64);
    let (fx, fy, fz) = (smooth(x - xi as f32), smooth(y - yi as f32), smooth(z - zi as f32));
    let mut v = [0.0f32; 8];
    for i in 0..8 {
        v[i] = f01(h3(xi + (i & 1) as i64, yi + ((i >> 1) & 1) as i64, zi + (i >> 2) as i64, s));
    }
    let l = |a: f32, b: f32, t: f32| a + (b - a) * t;
    l(
        l(l(v[0], v[1], fx), l(v[2], v[3], fx), fy),
        l(l(v[4], v[5], fx), l(v[6], v[7], fx), fy),
        fz,
    )
}

// ---------------------------------------------------------------- dense scene
struct Grid {
    d: Vec<u8>,
}
impl Grid {
    fn new() -> Self {
        Grid { d: vec![0; X * Y * Z] }
    }
    #[inline]
    fn idx(x: usize, y: usize, z: usize) -> usize {
        (y * Z + z) * X + x
    }
    #[inline]
    fn get(&self, x: i64, y: i64, z: i64) -> u8 {
        if x < 0 || y < 0 || z < 0 || x >= X as i64 || y >= Y as i64 || z >= Z as i64 {
            return 0;
        }
        self.d[Self::idx(x as usize, y as usize, z as usize)]
    }
    #[inline]
    fn set(&mut self, x: i64, y: i64, z: i64, m: u8) {
        if x < 0 || y < 0 || z < 0 || x >= X as i64 || y >= Y as i64 || z >= Z as i64 {
            return;
        }
        self.d[Self::idx(x as usize, y as usize, z as usize)] = m;
    }
    fn set_if_empty(&mut self, x: i64, y: i64, z: i64, m: u8) -> bool {
        if self.get(x, y, z) == 0 && y >= 0 && (y as usize) < Y && x >= 0 && (x as usize) < X && z >= 0 && (z as usize) < Z {
            self.set(x, y, z, m);
            true
        } else {
            false
        }
    }
}

// materials: 1-3 stone strata, 4 dirt, 5 turf, 6 pebble, 7/8 grass, 9 flower, 10 brick, 11 mortar,
// 12 concrete, 13 wood, 14 glass, 15 roof tile, 16 bark, 17/18 leaves, 19 paving, 20 steel
fn ground_flat(g: &mut Grid, top: usize) {
    for y in 0..top {
        for z in 0..Z {
            for x in 0..X {
                let m = if y + 1 == top { 19 } else if y + 4 >= top { 4 } else { 1 };
                g.d[Grid::idx(x, y, z)] = m;
            }
        }
    }
}

fn grass_blade(g: &mut Grid, x: i64, base: i64, z: i64, s: u64) {
    let h = h3(x, 7, z, s);
    let len = 4 + (h % 13) as i64;
    let lx = ((h >> 8) % 3) as i64 - 1;
    let lz = ((h >> 12) % 3) as i64 - 1;
    let m = if (h >> 16) & 1 == 0 { 7 } else { 8 };
    let flower = f01(h3(x, 9, z, s)) < 0.01;
    for k in 0..len {
        let mm = if flower && k == len - 1 { 9 } else { m };
        g.set_if_empty(x + k * lx / 5, base + k, z + k * lz / 5, mm);
    }
}

fn scene_terrain(g: &mut Grid) {
    for z in 0..Z {
        for x in 0..X {
            let (xf, zf) = (x as f32, z as f32);
            let h = (128.0 + 80.0 * (fbm2(xf / 400.0, zf / 400.0, 1) - 0.5) + 12.0 * (fbm2(xf / 40.0, zf / 40.0, 2) - 0.5)) as usize;
            let h = h.min(Y - 20);
            let dirt = 12 + (fbm2(xf / 60.0, zf / 60.0, 3) * 12.0) as usize;
            let warp = 20.0 * fbm2(xf / 200.0, zf / 200.0, 4);
            for y in 0..h {
                let m = if y + 1 == h {
                    5
                } else if y + dirt >= h {
                    if f01(h3(x as i64, y as i64, z as i64, 5)) < 0.03 { 6 } else { 4 }
                } else {
                    1 + (((y as f32 + warp) / 24.0) as usize % 3) as u8
                };
                g.d[Grid::idx(x, y, z)] = m;
            }
        }
    }
    for z in 0..Z as i64 {
        for x in 0..X as i64 {
            if f01(h3(x, 1, z, 6)) < 0.4 {
                // find top
                let mut y = Y as i64 - 1;
                while y > 0 && g.get(x, y, z) == 0 {
                    y -= 1;
                }
                if g.get(x, y, z) == 5 {
                    grass_blade(g, x, y + 1, z, 6);
                }
            }
        }
    }
}

fn fill_box(g: &mut Grid, x0: i64, y0: i64, z0: i64, x1: i64, y1: i64, z1: i64, mat: &dyn Fn(i64, i64, i64) -> u8) {
    for y in y0.max(0)..y1.min(Y as i64) {
        for z in z0.max(0)..z1.min(Z as i64) {
            for x in x0.max(0)..x1.min(X as i64) {
                g.set(x, y, z, mat(x, y, z));
            }
        }
    }
}

fn scene_buildings(g: &mut Grid) {
    ground_flat(g, 16);
    let mut r = Rng(42);
    for pz in 0..4i64 {
        for px in 0..4i64 {
            let w = r.range(140, 231);
            let d = r.range(140, 231);
            let x0 = px * 256 + r.range(8, 256 - w - 8);
            let z0 = pz * 256 + r.range(8, 256 - d - 8);
            let floors = r.range(1, 3); // 1..2 floors fit in 256 with roof
            let masonry = r.f() < 0.5;
            let wall = move |x: i64, y: i64, z: i64| -> u8 {
                if !masonry {
                    return 12;
                }
                let along = x + z;
                let course = y / 4;
                if y % 4 == 3 || (along + (course & 1) * 5) % 10 == 9 { 11 } else { 10 }
            };
            let t = 8;
            let fh = 120;
            let top = 16 + floors * fh;
            // shell
            fill_box(g, x0, 16, z0, x0 + w, top, z0 + d, &wall);
            fill_box(g, x0 + t, 16, z0 + t, x0 + w - t, top, z0 + d - t, &|_, _, _| 0);
            // interior partition with door
            let mx = x0 + w / 2;
            fill_box(g, mx - 4, 16, z0 + t, mx + 4, top, z0 + d - t, &wall);
            for f in 0..floors {
                let fy = 16 + f * fh;
                let slab = if masonry { 13 } else { 12 };
                fill_box(g, x0 + t, fy, z0 + t, x0 + w - t, fy + 8, z0 + d - t, &|_, _, _| slab);
                fill_box(g, mx - 4, fy + 8, z0 + d / 2 - 16, mx + 4, fy + 88, z0 + d / 2 + 16, &|_, _, _| 0);
                // windows on the 4 walls
                let wy0 = fy + 36;
                let wy1 = wy0 + 48;
                let mut wx = x0 + 30;
                while wx + 32 < x0 + w - 20 {
                    for &(zz0, zz1) in &[(z0, z0 + t), (z0 + d - t, z0 + d)] {
                        fill_box(g, wx, wy0, zz0, wx + 32, wy1, zz1, &|_, _, _| 0);
                        let zm = (zz0 + zz1) / 2;
                        fill_box(g, wx, wy0, zm, wx + 32, wy1, zm + 1, &|_, _, _| 14);
                    }
                    wx += 60;
                }
                let mut wz = z0 + 30;
                while wz + 32 < z0 + d - 20 {
                    for &(xx0, xx1) in &[(x0, x0 + t), (x0 + w - t, x0 + w)] {
                        fill_box(g, xx0, wy0, wz, xx1, wy1, wz + 32, &|_, _, _| 0);
                        let xm = (xx0 + xx1) / 2;
                        fill_box(g, xm, wy0, wz, xm + 1, wy1, wz + 32, &|_, _, _| 14);
                    }
                    wz += 60;
                }
                // furniture: a few wooden tables/boxes
                for _ in 0..4 {
                    let bx = r.range(x0 + t + 4, x0 + w - t - 40);
                    let bz = r.range(z0 + t + 4, z0 + d - t - 30);
                    let bh = r.range(10, 36);
                    fill_box(g, bx, fy + 8, bz, bx + 32, fy + 8 + bh, bz + 24, &|_, _, _| 13);
                }
            }
            // door
            fill_box(g, x0 + w / 3, 16, z0, x0 + w / 3 + 40, 16 + 88, z0 + t, &|_, _, _| 0);
            // roof slab
            fill_box(g, x0 - 4, top, z0 - 4, x0 + w + 4, (top + 8).min(Y as i64), z0 + d + 4, &|_, _, _| 15);
        }
    }
}

fn rot_from(r: &mut Rng) -> [[f32; 3]; 3] {
    // random rotation via random unit quaternion
    let (u1, u2, u3) = (r.f(), r.f(), r.f());
    let (s1, s2) = ((1.0 - u1).sqrt(), u1.sqrt());
    let t = std::f32::consts::TAU;
    let (qx, qy, qz, qw) = (s1 * (t * u2).sin(), s1 * (t * u2).cos(), s2 * (t * u3).sin(), s2 * (t * u3).cos());
    [
        [1.0 - 2.0 * (qy * qy + qz * qz), 2.0 * (qx * qy - qz * qw), 2.0 * (qx * qz + qy * qw)],
        [2.0 * (qx * qy + qz * qw), 1.0 - 2.0 * (qx * qx + qz * qz), 2.0 * (qy * qz - qx * qw)],
        [2.0 * (qx * qz - qy * qw), 2.0 * (qy * qz + qx * qw), 1.0 - 2.0 * (qx * qx + qy * qy)],
    ]
}

fn scene_rubble(g: &mut Grid) {
    ground_flat(g, 16);
    let mut r = Rng(7);
    let mats = [10u8, 11, 12, 12, 12, 13, 14, 20, 4, 10];
    let piles = [(180i64, 180i64), (520, 200), (860, 180), (200, 600), (560, 620), (850, 850)];
    for &(cx, cz) in &piles {
        let (rad, hgt) = (180.0f32, 110.0f32);
        let target = (std::f32::consts::PI * rad * rad * hgt / 3.0 * 0.5) as i64;
        let mut filled = 0i64;
        let mut guard = 0;
        while filled < target && guard < 400000 {
            guard += 1;
            let rr = rad * r.f().sqrt();
            let th = r.f() * std::f32::consts::TAU;
            let px = cx as f32 + rr * th.cos();
            let pz = cz as f32 + rr * th.sin();
            let ymax = 16.0 + hgt * (1.0 - rr / rad);
            let py = 16.0 + r.f() * (ymax - 16.0);
            let m = mats[(r.next() % mats.len() as u64) as usize];
            let kind = r.f();
            if kind < 0.2 {
                // gravel: 1-3 voxels
                let n = r.range(1, 4);
                for k in 0..n {
                    if g.set_if_empty(px as i64 + k, py as i64, pz as i64, m) {
                        filled += 1;
                    }
                }
            } else if kind < 0.25 {
                // rebar line
                let len = r.range(20, 60) as f32;
                let rot = rot_from(&mut r);
                for k in 0..len as i64 {
                    let t = k as f32;
                    if g.set_if_empty((px + rot[0][0] * t) as i64, (py + rot[1][0] * t) as i64, (pz + rot[2][0] * t) as i64, 20) {
                        filled += 1;
                    }
                }
            } else {
                let he = [r.range(1, 13) as f32, r.range(1, 9) as f32, r.range(1, 6) as f32];
                let rot = rot_from(&mut r);
                let ext = (he[0] * he[0] + he[1] * he[1] + he[2] * he[2]).sqrt().ceil() as i64;
                for y in -ext..=ext {
                    for z in -ext..=ext {
                        for x in -ext..=ext {
                            let (fx, fy, fz) = (x as f32, y as f32, z as f32);
                            let mut inside = true;
                            for a in 0..3 {
                                let l = rot[0][a] * fx + rot[1][a] * fy + rot[2][a] * fz;
                                if l.abs() > he[a] {
                                    inside = false;
                                    break;
                                }
                            }
                            if inside && g.set_if_empty(px as i64 + x, py as i64 + y, pz as i64 + z, m) {
                                filled += 1;
                            }
                        }
                    }
                }
            }
        }
    }
}

fn scene_foliage(g: &mut Grid) {
    ground_flat(g, 16);
    for z in 0..Z as i64 {
        for x in 0..X as i64 {
            if f01(h3(x, 1, z, 16)) < 0.2 {
                g.set(x, 15, z, 5);
                grass_blade(g, x, 16, z, 16);
            }
        }
    }
    let mut r = Rng(99);
    for tz in 0..5i64 {
        for tx in 0..5i64 {
            let cx = tx * 200 + 100 + r.range(-40, 40);
            let cz = tz * 200 + 100 + r.range(-40, 40);
            let th = r.range(120, 150);
            let tr = r.range(8, 14) as f32;
            // trunk with bark ridges
            for y in 16..16 + th {
                for z in cz - 20..cz + 20 {
                    for x in cx - 20..cx + 20 {
                        let (dx, dz) = ((x - cx) as f32, (z - cz) as f32);
                        let ang = dz.atan2(dx);
                        let re = tr + 1.2 * (ang * 9.0 + y as f32 * 0.05).sin();
                        if dx * dx + dz * dz <= re * re {
                            g.set(x, y, z, 16);
                        }
                    }
                }
            }
            // branches
            let top = 16 + th;
            for _ in 0..7 {
                let ang = r.f() * std::f32::consts::TAU;
                let rise = 0.3 + r.f() * 0.6;
                let y0 = top - r.range(10, 50);
                for k in 0..70 {
                    let t = k as f32;
                    let bx = cx as f32 + ang.cos() * t;
                    let bz = cz as f32 + ang.sin() * t;
                    let by = y0 as f32 + rise * t;
                    let br = 3.0 - t / 35.0;
                    let bi = br.ceil() as i64;
                    for yy in -bi..=bi {
                        for zz in -bi..=bi {
                            for xx in -bi..=bi {
                                if ((xx * xx + yy * yy + zz * zz) as f32) <= br * br {
                                    g.set(bx as i64 + xx, by as i64 + yy, bz as i64 + zz, 16);
                                }
                            }
                        }
                    }
                }
            }
            // canopy
            let (rx, ry, rz) = (95.0f32, 55.0f32, 95.0f32);
            let cy = (top + 30).min(Y as i64 - 56);
            for y in cy - ry as i64..cy + ry as i64 {
                for z in cz - rx as i64..cz + rx as i64 {
                    for x in cx - rx as i64..cx + rx as i64 {
                        let (dx, dy, dz) = ((x - cx) as f32 / rx, (y - cy) as f32 / ry, (z - cz) as f32 / rz);
                        let e = dx * dx + dy * dy + dz * dz;
                        if e > 1.0 {
                            continue;
                        }
                        let cl = vnoise3(x as f32 / 10.0, y as f32 / 10.0, z as f32 / 10.0, 17);
                        if cl > 0.55 && f01(h3(x, y, z, 18)) < 0.18 {
                            let m = if h3(x, y, z, 19) & 1 == 0 { 17 } else { 18 };
                            g.set_if_empty(x, y, z, m);
                        }
                    }
                }
            }
        }
    }
}

// ---------------------------------------------------------------- brick helpers
fn brick(g: &Grid, bx: usize, by: usize, bz: usize, out: &mut [u8; 512]) {
    for y in 0..8 {
        for z in 0..8 {
            let row = Grid::idx(bx * 8, by * 8 + y, bz * 8 + z);
            out[(y * 8 + z) * 8..(y * 8 + z) * 8 + 8].copy_from_slice(&g.d[row..row + 8]);
        }
    }
}
// brick-local index: x + z*8 + y*64 (matches brick() above)
fn occ_mask(b: &[u8; 512]) -> [u64; 8] {
    let mut m = [0u64; 8];
    for i in 0..512 {
        if b[i] != 0 {
            m[i >> 6] |= 1 << (i & 63);
        }
    }
    m
}
fn pow2_bits(k: usize) -> u32 {
    match k {
        0 | 1 => 0,
        2 => 1,
        3..=4 => 2,
        5..=16 => 4,
        17..=256 => 8,
        _ => 16,
    }
}
// Serialize a non-uniform brick in the proposed "occupancy + palette" format.
// header u32: [k:8][bits:8][full:1]; then occupancy 64 B (omitted if full); palette u16*k; packed idx for occupied voxels.
fn b8p_serialize(b: &[u8; 512], out: &mut Vec<u8>, dense: bool) {
    let mut pal: Vec<u8> = Vec::new();
    let mut n = 0usize;
    for &v in b.iter() {
        if v != 0 {
            n += 1;
            if !pal.contains(&v) {
                pal.push(v);
            }
        }
    }
    pal.sort();
    let bits = pow2_bits(pal.len()) as usize;
    let full = n == 512;
    let start = out.len();
    out.extend_from_slice(&[pal.len() as u8, bits as u8, full as u8, 0]);
    if !full {
        for w in occ_mask(b) {
            out.extend_from_slice(&w.to_le_bytes());
        }
    }
    for &p in &pal {
        out.extend_from_slice(&(p as u16).to_le_bytes());
    }
    if bits > 0 {
        let mut acc: u64 = 0;
        let mut nb = 0usize;
        let mut words: Vec<u64> = Vec::new();
        for &v in b.iter() {
            if v == 0 && !dense {
                continue;
            }
            let ix = if v == 0 { 0 } else { pal.iter().position(|&p| p == v).unwrap() as u64 };
            acc |= ix << nb;
            nb += bits;
            if nb == 64 {
                words.push(acc);
                acc = 0;
                nb = 0;
            }
        }
        if nb > 0 {
            words.push(acc);
        }
        let nbytes = (if dense { 512 } else { n } * bits).div_ceil(8);
        let mut bytes: Vec<u8> = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        bytes.truncate(nbytes);
        out.extend_from_slice(&bytes);
    }
    while (out.len() - start) % 4 != 0 {
        out.push(0);
    }
}

#[derive(Default, Debug)]
struct Sizes {
    occupied: u64,
    surface: u64,
    bricks_nonempty: u64,
    bricks_uniform: u64,
    bricks_mixed: u64,
    bricks_full_mixed: u64,
    ref_bytes: u64,
    ref_collapsed_bytes: u64,
    b8p_bytes: u64,
    b8p_dense_bytes: u64,
    b8p_raw1b_bytes: u64,
    b8p_unique_brick_bytes: u64,
    b8p_unique_bricks: u64,
    palette_hist: [u64; 6],
    ref_zstd3: u64,
    b8p_zstd3: u64,
    b8p_zstd9: u64,
    t64_nodes: u64,
    t64_nodes_pruned: u64,
    t64_bytes: u64,
    t64_pruned_bytes: u64,
    svo_nodes: u64,
    svo_bytes_geom: u64,
    dag_leaves_total: u64,
    dag_leaves_unique: u64,
    dag_inner_unique: u64,
    dag_bytes_geom: u64,
    dag_colored_leaf_unique: u64,
    dag_colored_bytes: u64,
    morton_runs: u64,
    mat_rle_bytes: u64,
    mat_blockpal_bytes: u64,
}

fn analyze(g: &Grid) -> Sizes {
    let mut s = Sizes::default();
    let (bx_n, by_n, bz_n) = (X / 8, Y / 8, Z / 8);
    // brick classification: 0 empty, 1 uniform(full, one material), 2 mixed
    let mut cls = vec![0u8; bx_n * by_n * bz_n];
    let mut full = vec![false; bx_n * by_n * bz_n];
    let bi = |x: usize, y: usize, z: usize| (y * bz_n + z) * bx_n + x;
    let mut b = [0u8; 512];
    let mut uniq: HashMap<Vec<u8>, ()> = HashMap::new();
    let mut ser = Vec::new();
    // per-region payload streams for zstd (region = 256^3 voxels = 32^3 bricks)
    let mut ref_stream: HashMap<(usize, usize, usize), Vec<u8>> = HashMap::new();
    let mut b8p_stream: HashMap<(usize, usize, usize), Vec<u8>> = HashMap::new();
    for by in 0..by_n {
        for bz in 0..bz_n {
            for bx in 0..bx_n {
                brick(g, bx, by, bz, &mut b);
                let n = b.iter().filter(|&&v| v != 0).count();
                if n == 0 {
                    continue;
                }
                s.bricks_nonempty += 1;
                full[bi(bx, by, bz)] = n == 512;
                let m0 = b[0];
                if n == 512 && b.iter().all(|&v| v == m0) {
                    cls[bi(bx, by, bz)] = 1;
                    s.bricks_uniform += 1;
                    continue;
                }
                cls[bi(bx, by, bz)] = 2;
                s.bricks_mixed += 1;
                if n == 512 {
                    s.bricks_full_mixed += 1;
                }
                let reg = (bx / 32, by / 32, bz / 32);
                ref_stream.entry(reg).or_default().extend_from_slice(&b);
                ser.clear();
                b8p_serialize(&b, &mut ser, false);
                s.b8p_bytes += ser.len() as u64;
                b8p_stream.entry(reg).or_default().extend_from_slice(&ser);
                let k = ser[0] as usize;
                s.palette_hist[match k {
                    1 => 0,
                    2 => 1,
                    3..=4 => 2,
                    5..=8 => 3,
                    9..=16 => 4,
                    _ => 5,
                }] += 1;
                if uniq.insert(ser.clone(), ()).is_none() {
                    s.b8p_unique_brick_bytes += ser.len() as u64;
                    s.b8p_unique_bricks += 1;
                }
                let mut ser2 = Vec::new();
                b8p_serialize(&b, &mut ser2, true);
                s.b8p_dense_bytes += ser2.len() as u64;
                s.b8p_raw1b_bytes += (4 + if n == 512 { 0 } else { 64 } + n).div_ceil(4) as u64 * 4;
            }
        }
    }
    // occupancy + surface counts
    for y in 0..Y as i64 {
        for z in 0..Z as i64 {
            for x in 0..X as i64 {
                if g.d[Grid::idx(x as usize, y as usize, z as usize)] == 0 {
                    continue;
                }
                s.occupied += 1;
                if g.get(x - 1, y, z) == 0 || g.get(x + 1, y, z) == 0 || g.get(x, y - 1, z) == 0 || g.get(x, y + 1, z) == 0 || g.get(x, y, z - 1) == 0 || g.get(x, y, z + 1) == 0 {
                    s.surface += 1;
                }
            }
        }
    }
    // Reference layout: coarse 64^3 (4 B each over the bounding box), pages 2 KB, bricks 512 + 16 B mask.
    let (cx_n, cy_n, cz_n) = (X / 64, Y / 64, Z / 64);
    s.ref_bytes = (cx_n * cy_n * cz_n * 4) as u64;
    s.ref_collapsed_bytes = s.ref_bytes;
    let mut b8p_chunks = (cx_n * cy_n * cz_n * 4) as u64; // top-level entry per chunk
    for cy in 0..cy_n {
        for cz in 0..cz_n {
            for cx in 0..cx_n {
                let (mut ne, mut un, mut mx, mut mx_col) = (0, 0, 0u64, 0u64);
                let mut uni_mats = std::collections::HashSet::new();
                for y in 0..8 {
                    for z in 0..8 {
                        for x in 0..8 {
                            let (bx, by, bz) = (cx * 8 + x, cy * 8 + y, cz * 8 + z);
                            let c = cls[bi(bx, by, bz)];
                            if c == 0 {
                                continue;
                            }
                            ne += 1;
                            if c == 1 {
                                un += 1;
                                let mut bb = [0u8; 512];
                                brick(g, bx, by, bz, &mut bb);
                                uni_mats.insert(bb[0]);
                            } else {
                                mx += 1;
                                // hidden fully-solid brick collapse (lossy in the reference)
                                let hidden = full[bi(bx, by, bz)]
                                    && [(-1i64, 0i64, 0i64), (1, 0, 0), (0, -1, 0), (0, 1, 0), (0, 0, -1), (0, 0, 1)].iter().all(|&(dx, dy, dz)| {
                                        let (nx, ny, nz) = (bx as i64 + dx, by as i64 + dy, bz as i64 + dz);
                                        nx >= 0 && ny >= 0 && nz >= 0 && (nx as usize) < bx_n && (ny as usize) < by_n && (nz as usize) < bz_n && full[bi(nx as usize, ny as usize, nz as usize)]
                                    });
                                if !hidden {
                                    mx_col += 1;
                                }
                            }
                        }
                    }
                }
                if ne == 0 || (ne == 512 && mx == 0 && uni_mats.len() == 1) {
                    continue;
                }
                s.ref_bytes += 2048 + mx * 528;
                s.ref_collapsed_bytes += 2048 + mx_col * 528;
                // proposed chunk node: 8 B header + 64 B nonempty-brick mask + 64 B full-brick mask + 4 B per nonempty brick ref
                b8p_chunks += 8 + 64 + 64 + 4 * ne as u64;
            }
        }
    }
    s.b8p_bytes += b8p_chunks;
    s.b8p_dense_bytes += b8p_chunks;
    s.b8p_raw1b_bytes += b8p_chunks;
    s.b8p_unique_brick_bytes += b8p_chunks;
    // zstd per region
    for (_, v) in ref_stream.iter() {
        s.ref_zstd3 += zstd::bulk::compress(v, 3).unwrap().len() as u64;
    }
    for (_, v) in b8p_stream.iter() {
        s.b8p_zstd3 += zstd::bulk::compress(v, 3).unwrap().len() as u64;
        s.b8p_zstd9 += zstd::bulk::compress(v, 9).unwrap().len() as u64;
    }
    s.b8p_zstd3 += b8p_chunks; // chunk tables counted uncompressed (upper bound)
    s.b8p_zstd9 += b8p_chunks;
    s.ref_zstd3 += s.ref_bytes - (s.bricks_mixed * 512);

    // ------------------- trees: leaves are 4^3 blocks
    let (lx, ly, lz) = (X / 4, Y / 4, Z / 4);
    let li = |x: usize, y: usize, z: usize| (y * lz + z) * lx + x;
    let mut leaf_mask = vec![0u64; lx * ly * lz];
    let mut leaf_uni = vec![0u8; lx * ly * lz]; // material if full+uniform
    let mut leaf_mats: Vec<[u8; 64]> = vec![[0u8; 64]; lx * ly * lz];
    for y in 0..ly {
        for z in 0..lz {
            for x in 0..lx {
                let mut m = 0u64;
                let mut mats = [0u8; 64];
                for i in 0..64 {
                    let (ix, iz, iy) = (i & 3, (i >> 2) & 3, i >> 4);
                    let v = g.d[Grid::idx(x * 4 + ix, y * 4 + iy, z * 4 + iz)];
                    if v != 0 {
                        m |= 1 << i;
                    }
                    mats[i] = v;
                }
                leaf_mask[li(x, y, z)] = m;
                leaf_mats[li(x, y, z)] = mats;
                if m == u64::MAX && mats.iter().all(|&v| v == mats[0]) {
                    leaf_uni[li(x, y, z)] = mats[0];
                }
            }
        }
    }
    // 64-tree: levels of 4^3 grouping over 4^3 leaves; nodes 12 B; leaf payload 1 B per occupied voxel
    {
        // level arrays: (nonempty, uniform material or 0)
        let mut dims = (lx, ly, lz);
        let mut ne: Vec<bool> = leaf_mask.iter().map(|&m| m != 0).collect();
        let mut un: Vec<u8> = leaf_uni.clone();
        let mut occ_in: Vec<u64> = leaf_mask.iter().map(|m| m.count_ones() as u64).collect();
        // counts at the leaf level
        let leaves_ne = ne.iter().filter(|&&b| b).count() as u64;
        let mut nodes = leaves_ne;
        let mut stored_bytes_pruned_leaf = 0u64;
        // pruned leaves: uniform leaves stored as 12-byte node without payload; children of uniform parents not stored at all
        let mut keep: Vec<bool> = ne.clone(); // whether node stored (pruned variant), refined top-down later
        let mut levels: Vec<(Vec<bool>, Vec<u8>, Vec<u64>, (usize, usize, usize))> = vec![(ne.clone(), un.clone(), occ_in.clone(), dims)];
        while dims.0 > 1 || dims.1 > 1 || dims.2 > 1 {
            let nd = (dims.0.div_ceil(4), dims.1.div_ceil(4), dims.2.div_ceil(4));
            let mut nne = vec![false; nd.0 * nd.1 * nd.2];
            let mut nun = vec![0u8; nd.0 * nd.1 * nd.2];
            let mut nocc = vec![0u64; nd.0 * nd.1 * nd.2];
            for y in 0..nd.1 {
                for z in 0..nd.2 {
                    for x in 0..nd.0 {
                        let mut any = false;
                        let mut u: i32 = -1;
                        let mut uni = true;
                        let mut oc = 0;
                        for c in 0..64 {
                            let (cx, cz, cy) = (x * 4 + (c & 3), z * 4 + ((c >> 2) & 3), y * 4 + (c >> 4));
                            if cx >= dims.0 || cy >= dims.1 || cz >= dims.2 {
                                uni = false;
                                continue;
                            }
                            let i = (cy * dims.2 + cz) * dims.0 + cx;
                            any |= ne[i];
                            oc += occ_in[i];
                            let m = un[i];
                            if m == 0 || (u >= 0 && u != m as i32) {
                                uni = false;
                            }
                            u = m as i32;
                        }
                        let i = (y * nd.2 + z) * nd.0 + x;
                        nne[i] = any;
                        nun[i] = if uni && u > 0 { u as u8 } else { 0 };
                        nocc[i] = oc;
                    }
                }
            }
            nodes += nne.iter().filter(|&&b| b).count() as u64;
            ne = nne;
            un = nun;
            occ_in = nocc;
            dims = nd;
            levels.push((ne.clone(), un.clone(), occ_in.clone(), dims));
        }
        s.t64_nodes = nodes;
        s.t64_bytes = nodes * 12 + s.occupied; // dubiousconst282 layout: 12 B nodes + 1 B per voxel
        // pruned: walk top-down; a node is stored if nonempty and parent not uniform. Uniform nodes have no children/payload.
        let nl = levels.len();
        let mut parent_uni: Vec<bool> = vec![false; 1];
        let mut pruned_nodes = 0u64;
        let mut pruned_payload = 0u64;
        for li_ in (0..nl).rev() {
            let (ref ne_l, ref un_l, ref occ_l, d) = levels[li_];
            let mut this_uni_or_skipped = vec![false; d.0 * d.1 * d.2];
            for y in 0..d.1 {
                for z in 0..d.2 {
                    for x in 0..d.0 {
                        let i = (y * d.2 + z) * d.0 + x;
                        let pi = if li_ + 1 < nl {
                            let pd = levels[li_ + 1].3;
                            ((y / 4) * pd.2 + z / 4) * pd.0 + x / 4
                        } else {
                            0
                        };
                        let skipped = parent_uni[pi];
                        if skipped {
                            this_uni_or_skipped[i] = true;
                            continue;
                        }
                        if ne_l[i] {
                            pruned_nodes += 1;
                            if un_l[i] != 0 {
                                this_uni_or_skipped[i] = true;
                            } else if li_ == 0 {
                                pruned_payload += occ_l[i];
                            }
                        }
                    }
                }
            }
            parent_uni = this_uni_or_skipped;
        }
        let _ = (&mut keep, &mut stored_bytes_pruned_leaf);
        s.t64_nodes_pruned = pruned_nodes;
        s.t64_pruned_bytes = pruned_nodes * 12 + pruned_payload;
    }
    // SVO (ESVO-like, 4 B per node of size >= 2) and SVDAG (Kampe-style, 4^3 64-bit leaves)
    {
        let mut svo_nodes = 0u64;
        let mut leaf_ids: Vec<u32> = vec![0; lx * ly * lz]; // 0 = empty
        let mut leaf_table: HashMap<u64, u32> = HashMap::new();
        let mut col_table: HashMap<(u64, [u8; 64]), u32> = HashMap::new();
        for i in 0..leaf_mask.len() {
            let m = leaf_mask[i];
            if m == 0 {
                continue;
            }
            s.dag_leaves_total += 1;
            // ESVO nodes inside the 4^3 leaf: the size-4 node + nonempty size-2 nodes
            let mut sub = 0;
            for o in 0..8 {
                let (ox, oz, oy) = ((o & 1) * 2, ((o >> 1) & 1) * 2, (o >> 2) * 2);
                let mut bits = 0u64;
                for dy in 0..2 {
                    for dz in 0..2 {
                        for dx in 0..2 {
                            bits |= 1 << ((ox + dx) + (oz + dz) * 4 + (oy + dy) * 16);
                        }
                    }
                }
                if m & bits != 0 {
                    sub += 1;
                }
            }
            svo_nodes += 1 + sub;
            let n = leaf_table.len() as u32 + 1;
            leaf_ids[i] = *leaf_table.entry(m).or_insert(n);
            let n2 = col_table.len() as u32 + 1;
            col_table.entry((m, leaf_mats[i])).or_insert(n2);
        }
        s.dag_leaves_unique = leaf_table.len() as u64;
        s.dag_colored_leaf_unique = col_table.len() as u64;
        let colored_leaf_bytes: u64 = col_table.keys().map(|(m, _)| 8 + m.count_ones() as u64).sum();
        let mut dims = (lx, ly, lz);
        let mut ids = leaf_ids;
        let mut inner_bytes = 0u64;
        let mut inner_unique = 0u64;
        while dims.0 > 1 || dims.1 > 1 || dims.2 > 1 {
            let nd = (dims.0.div_ceil(2), dims.1.div_ceil(2), dims.2.div_ceil(2));
            let mut nids = vec![0u32; nd.0 * nd.1 * nd.2];
            let mut table: HashMap<[u32; 8], u32> = HashMap::new();
            for y in 0..nd.1 {
                for z in 0..nd.2 {
                    for x in 0..nd.0 {
                        let mut ch = [0u32; 8];
                        for c in 0..8 {
                            let (cx, cz, cy) = (x * 2 + (c & 1), z * 2 + ((c >> 1) & 1), y * 2 + (c >> 2));
                            if cx < dims.0 && cy < dims.1 && cz < dims.2 {
                                ch[c] = ids[(cy * dims.2 + cz) * dims.0 + cx];
                            }
                        }
                        if ch.iter().all(|&c| c == 0) {
                            continue;
                        }
                        svo_nodes += 1;
                        let n = table.len() as u32 + 1;
                        nids[(y * nd.2 + z) * nd.0 + x] = *table.entry(ch).or_insert(n);
                    }
                }
            }
            for ch in table.keys() {
                inner_bytes += 4 + 4 * ch.iter().filter(|&&c| c != 0).count() as u64;
            }
            inner_unique += table.len() as u64;
            ids = nids;
            dims = nd;
        }
        s.svo_nodes = svo_nodes;
        s.svo_bytes_geom = svo_nodes * 4;
        s.dag_inner_unique = inner_unique;
        s.dag_bytes_geom = inner_bytes + s.dag_leaves_unique * 8;
        s.dag_colored_bytes = inner_bytes + colored_leaf_bytes; // approx: inner node count unchanged (lower bound)
    }
    // materials in DFS (Morton) order: run-length and 512-voxel-block palette estimates
    {
        let mut runs = 0u64;
        let mut last = 0u8;
        let mut blk: Vec<u8> = Vec::with_capacity(512);
        let mut blockpal_bits = 0u64;
        let mut flush = |blk: &mut Vec<u8>, acc: &mut u64| {
            if blk.is_empty() {
                return;
            }
            let mut p: Vec<u8> = blk.clone();
            p.sort();
            p.dedup();
            *acc += 8 * (2 + p.len() as u64) + blk.len() as u64 * pow2_bits(p.len()) as u64;
            blk.clear();
        };
        // top-level 256^3 blocks in Morton order (x,z only since Y=256)
        let mut tops: Vec<(usize, usize)> = Vec::new();
        for c in 0..16usize {
            // morton over 4x4 in (x,z)
            let (mut tx, mut tz) = (0, 0);
            for bit in 0..2 {
                tx |= ((c >> (2 * bit)) & 1) << bit;
                tz |= ((c >> (2 * bit + 1)) & 1) << bit;
            }
            tops.push((tx, tz));
        }
        let compact = |mut v: u32| -> u32 {
            v &= 0x09249249;
            v = (v ^ (v >> 2)) & 0x030c30c3;
            v = (v ^ (v >> 4)) & 0x0300f00f;
            v = (v ^ (v >> 8)) & 0xff0000ff;
            v = (v ^ (v >> 16)) & 0x000003ff;
            v
        };
        for &(tx, tz) in &tops {
            for code in 0u32..(1 << 24) {
                let x = compact(code) as usize + tx * 256;
                let z = compact(code >> 1) as usize + tz * 256;
                let y = compact(code >> 2) as usize;
                let v = g.d[Grid::idx(x, y, z)];
                if v == 0 {
                    continue;
                }
                if v != last {
                    runs += 1;
                    last = v;
                }
                blk.push(v);
                if blk.len() == 512 {
                    flush(&mut blk, &mut blockpal_bits);
                }
            }
        }
        flush(&mut blk, &mut blockpal_bits);
        s.morton_runs = runs;
        s.mat_rle_bytes = runs * 3; // 1 B material + 2 B run length (lower-bound-ish estimate)
        s.mat_blockpal_bytes = blockpal_bits.div_ceil(8);
    }
    s
}

// ---------------------------------------------------------------- edit benchmark
const UNI: u32 = 0x8000_0000;
struct MBrick {
    occ: [u64; 8],
    pal: Vec<u16>,
    bits: u32,
    idx: Vec<u64>,
}
impl MBrick {
    #[inline]
    fn get_idx(&self, r: usize) -> u64 {
        if self.bits == 0 {
            return 0;
        }
        let b = r * self.bits as usize;
        (self.idx[b >> 6] >> (b & 63)) & ((1u64 << self.bits) - 1)
    }
}
struct B8World {
    chunks: Vec<[u32; 512]>, // per 64^3 chunk: brick slot (0 empty, UNI|m, else brick index+1)
    bricks: Vec<MBrick>,
    free: Vec<u32>,
}
struct RefWorld {
    pages: Vec<[u32; 512]>,
    bricks: Vec<[u8; 512]>,
    masks: Vec<[u32; 4]>,
    free: Vec<u32>,
}
const CXN: usize = X / 64;
const CYN: usize = Y / 64;
const CZN: usize = Z / 64;
#[inline]
fn chunk_i(cx: usize, cy: usize, cz: usize) -> usize {
    (cy * CZN + cz) * CXN + cx
}
fn build_b8(g: &Grid) -> B8World {
    let mut w = B8World { chunks: vec![[0u32; 512]; CXN * CYN * CZN], bricks: Vec::new(), free: Vec::new() };
    let mut b = [0u8; 512];
    for by in 0..Y / 8 {
        for bz in 0..Z / 8 {
            for bx in 0..X / 8 {
                brick(g, bx, by, bz, &mut b);
                let occ = occ_mask(&b);
                if occ.iter().all(|&m| m == 0) {
                    continue;
                }
                let slot = &mut w.chunks[chunk_i(bx / 8, by / 8, bz / 8)][(bx & 7) + (bz & 7) * 8 + (by & 7) * 64];
                if occ.iter().all(|&m| m == u64::MAX) && b.iter().all(|&v| v == b[0]) {
                    *slot = UNI | b[0] as u32;
                    continue;
                }
                let mut pal: Vec<u16> = Vec::new();
                for &v in b.iter() {
                    if v != 0 && !pal.contains(&(v as u16)) {
                        pal.push(v as u16);
                    }
                }
                let bits = pow2_bits(pal.len());
                let n: usize = occ.iter().map(|m| m.count_ones() as usize).sum();
                let mut idx = vec![0u64; (n * bits as usize).div_ceil(64)];
                let mut r = 0;
                for &v in b.iter() {
                    if v == 0 {
                        continue;
                    }
                    if bits > 0 {
                        let p = pal.iter().position(|&p| p == v as u16).unwrap() as u64;
                        let bb = r * bits as usize;
                        idx[bb >> 6] |= p << (bb & 63);
                    }
                    r += 1;
                }
                w.bricks.push(MBrick { occ, pal, bits, idx });
                *slot = w.bricks.len() as u32;
            }
        }
    }
    w
}
fn build_ref(g: &Grid) -> RefWorld {
    let mut w = RefWorld { pages: vec![[0u32; 512]; CXN * CYN * CZN], bricks: vec![[0u8; 512]], masks: vec![[0; 4]], free: Vec::new() };
    let mut b = [0u8; 512];
    for by in 0..Y / 8 {
        for bz in 0..Z / 8 {
            for bx in 0..X / 8 {
                brick(g, bx, by, bz, &mut b);
                if b.iter().all(|&v| v == 0) {
                    continue;
                }
                let slot = &mut w.pages[chunk_i(bx / 8, by / 8, bz / 8)][(bx & 7) + (bz & 7) * 8 + (by & 7) * 64];
                if b.iter().all(|&v| v == b[0]) {
                    *slot = UNI | b[0] as u32;
                    continue;
                }
                w.bricks.push(b);
                w.masks.push([0; 4]);
                *slot = (w.bricks.len() - 1) as u32;
            }
        }
    }
    w
}
// sphere mask for brick at voxel origin (ox,oy,oz); index x + z*8 + y*64
#[inline]
fn sphere_mask(ox: i64, oy: i64, oz: i64, c: (i64, i64, i64), r: i64) -> [u64; 8] {
    let mut m = [0u64; 8];
    let r2 = r * r;
    for y in 0..8i64 {
        let dy = oy + y - c.1;
        let ry = r2 - dy * dy;
        if ry < 0 {
            continue;
        }
        for z in 0..8i64 {
            let dz = oz + z - c.2;
            let rz = ry - dz * dz;
            if rz < 0 {
                continue;
            }
            let hw = (rz as f64).sqrt() as i64;
            let (x0, x1) = ((c.0 - hw - ox).max(0), (c.0 + hw - ox).min(7));
            if x0 > x1 {
                continue;
            }
            let row = ((1u64 << (x1 - x0 + 1)) - 1) << x0;
            let i = (z + y * 8) as usize; // row index 0..63; 8 bits per row
            m[i >> 3] |= row << ((i & 7) * 8);
        }
    }
    m
}
fn carve_b8(w: &mut B8World, c: (i64, i64, i64), r: i64) -> (u64, u64) {
    let (mut removed, mut touched) = (0u64, 0u64);
    let lo = |v: i64| ((v - r).max(0) >> 3);
    let (bx0, by0, bz0) = (lo(c.0), lo(c.1), lo(c.2));
    let (bx1, by1, bz1) = (((c.0 + r) >> 3).min(X as i64 / 8 - 1), ((c.1 + r) >> 3).min(Y as i64 / 8 - 1), ((c.2 + r) >> 3).min(Z as i64 / 8 - 1));
    for by in by0..=by1 {
        for bz in bz0..=bz1 {
            for bx in bx0..=bx1 {
                let ci = chunk_i(bx as usize / 8, by as usize / 8, bz as usize / 8);
                let si = (bx as usize & 7) + (bz as usize & 7) * 8 + (by as usize & 7) * 64;
                let slot = w.chunks[ci][si];
                if slot == 0 {
                    continue;
                }
                let rem = sphere_mask(bx * 8, by * 8, bz * 8, c, r);
                if rem.iter().all(|&m| m == 0) {
                    continue;
                }
                touched += 1;
                let bidx = if slot & UNI != 0 {
                    let m = (slot & 0xFFFF) as u16;
                    let nb = MBrick { occ: [u64::MAX; 8], pal: vec![m], bits: 0, idx: Vec::new() };
                    let id = if let Some(f) = w.free.pop() {
                        w.bricks[f as usize - 1] = nb;
                        f
                    } else {
                        w.bricks.push(nb);
                        w.bricks.len() as u32
                    };
                    w.chunks[ci][si] = id;
                    id
                } else {
                    slot
                };
                let br = &mut w.bricks[bidx as usize - 1];
                let old = br.occ;
                let mut new = [0u64; 8];
                let mut any = 0u64;
                for k in 0..8 {
                    new[k] = old[k] & !rem[k];
                    removed += (old[k] & rem[k]).count_ones() as u64;
                    any |= new[k];
                }
                if new == old {
                    continue;
                }
                if any == 0 {
                    w.chunks[ci][si] = 0;
                    w.free.push(bidx);
                    continue;
                }
                if br.bits > 0 {
                    // re-compact palette indices of surviving voxels (rank order preserved)
                    let bits = br.bits as usize;
                    let nn: usize = new.iter().map(|m| m.count_ones() as usize).sum();
                    let mut out = vec![0u64; (nn * bits).div_ceil(64)];
                    let (mut r_old, mut r_new) = (0usize, 0usize);
                    for k in 0..8 {
                        let mut o = old[k];
                        while o != 0 {
                            let bit = o & o.wrapping_neg();
                            if new[k] & bit != 0 {
                                let v = br.get_idx(r_old);
                                let b = r_new * bits;
                                out[b >> 6] |= v << (b & 63);
                                r_new += 1;
                            }
                            r_old += 1;
                            o ^= bit;
                        }
                    }
                    br.idx = out;
                }
                br.occ = new;
            }
        }
    }
    (removed, touched)
}
fn carve_ref(w: &mut RefWorld, c: (i64, i64, i64), r: i64) -> (u64, u64) {
    let (mut removed, mut touched) = (0u64, 0u64);
    let lo = |v: i64| ((v - r).max(0) >> 3);
    let (bx0, by0, bz0) = (lo(c.0), lo(c.1), lo(c.2));
    let (bx1, by1, bz1) = (((c.0 + r) >> 3).min(X as i64 / 8 - 1), ((c.1 + r) >> 3).min(Y as i64 / 8 - 1), ((c.2 + r) >> 3).min(Z as i64 / 8 - 1));
    for by in by0..=by1 {
        for bz in bz0..=bz1 {
            for bx in bx0..=bx1 {
                let ci = chunk_i(bx as usize / 8, by as usize / 8, bz as usize / 8);
                let si = (bx as usize & 7) + (bz as usize & 7) * 8 + (by as usize & 7) * 64;
                let slot = w.pages[ci][si];
                if slot == 0 {
                    continue;
                }
                let rem = sphere_mask(bx * 8, by * 8, bz * 8, c, r);
                if rem.iter().all(|&m| m == 0) {
                    continue;
                }
                touched += 1;
                let bidx = if slot & UNI != 0 {
                    let m = (slot & 0xFF) as u8;
                    let id = if let Some(f) = w.free.pop() {
                        w.bricks[f as usize] = [m; 512];
                        f
                    } else {
                        w.bricks.push([m; 512]);
                        w.masks.push([0; 4]);
                        (w.bricks.len() - 1) as u32
                    };
                    w.pages[ci][si] = id;
                    id
                } else {
                    slot
                };
                let b = &mut w.bricks[bidx as usize];
                for k in 0..8 {
                    let mut m = rem[k];
                    while m != 0 {
                        let t = m.trailing_zeros() as usize;
                        let i = k * 64 + t;
                        if b[i] != 0 {
                            b[i] = 0;
                            removed += 1;
                        }
                        m &= m - 1;
                    }
                }
                // reference: per-brick 4x4x4 mask refresh + empty check (as updateBrickMask / releaseEmptyBricks)
                let mut occ = 0u64;
                for i in 0..512 {
                    if b[i] != 0 {
                        let (x, z, y) = ((i & 7) >> 1, ((i >> 3) & 7) >> 1, i >> 7);
                        occ |= 1 << (x + z * 4 + y * 16);
                    }
                }
                w.masks[bidx as usize] = [occ as u32, (occ >> 32) as u32, 0, 0];
                if occ == 0 {
                    w.pages[ci][si] = 0;
                    w.free.push(bidx);
                }
            }
        }
    }
    (removed, touched)
}

// HashDAG-like editable DAG: global hash-consed levels; per 64^3 chunk a pyramid of node ids
struct DagWorld {
    leaf_of: HashMap<u64, u32>,
    leaves: Vec<u64>,
    inner_of: Vec<HashMap<[u32; 8], u32>>, // levels 1..=4 (8^3,16^3,32^3,64^3)
    inner: Vec<Vec<[u32; 8]>>,
    pyr: Vec<[Vec<u32>; 5]>, // per chunk: level0 16^3 leaf ids, l1 8^3, l2 4^3, l3 2^3, l4 1
    hash_ops: u64,
}
impl DagWorld {
    fn intern_leaf(&mut self, m: u64) -> u32 {
        self.hash_ops += 1;
        if m == 0 {
            return 0;
        }
        let n = self.leaves.len() as u32 + 1;
        let id = *self.leaf_of.entry(m).or_insert(n);
        if id == n {
            self.leaves.push(m);
        }
        id
    }
    fn intern(&mut self, lvl: usize, ch: [u32; 8]) -> u32 {
        self.hash_ops += 1;
        if ch.iter().all(|&c| c == 0) {
            return 0;
        }
        let n = self.inner[lvl].len() as u32 + 1;
        let id = *self.inner_of[lvl].entry(ch).or_insert(n);
        if id == n {
            self.inner[lvl].push(ch);
        }
        id
    }
    fn recompute(&mut self, ci: usize, lvl: usize, x0: usize, y0: usize, z0: usize, x1: usize, y1: usize, z1: usize) {
        // recompute nodes of level lvl (1..=4) in node-coord box (inclusive)
        let dim = 16 >> lvl;
        let cd = dim * 2;
        for y in y0..=y1 {
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let mut ch = [0u32; 8];
                    for c in 0..8 {
                        let (cx, cz, cy) = (x * 2 + (c & 1), z * 2 + ((c >> 1) & 1), y * 2 + (c >> 2));
                        ch[c] = self.pyr[ci][lvl - 1][(cy * cd + cz) * cd + cx];
                    }
                    let id = self.intern(lvl - 1, ch);
                    self.pyr[ci][lvl][(y * dim + z) * dim + x] = id;
                }
            }
        }
    }
}
fn build_dag(g: &Grid) -> DagWorld {
    let mut d = DagWorld { leaf_of: HashMap::new(), leaves: Vec::new(), inner_of: (0..4).map(|_| HashMap::new()).collect(), inner: vec![Vec::new(); 4], pyr: Vec::new(), hash_ops: 0 };
    for cy in 0..CYN {
        for cz in 0..CZN {
            for cx in 0..CXN {
                let _ = (cx, cy, cz);
                d.pyr.push([vec![0; 4096], vec![0; 512], vec![0; 64], vec![0; 8], vec![0; 1]]);
            }
        }
    }
    for cy in 0..CYN {
        for cz in 0..CZN {
            for cx in 0..CXN {
                let ci = chunk_i(cx, cy, cz);
                for ly in 0..16 {
                    for lz in 0..16 {
                        for lx in 0..16 {
                            let mut m = 0u64;
                            for i in 0..64 {
                                let (ix, iz, iy) = (i & 3, (i >> 2) & 3, i >> 4);
                                if g.d[Grid::idx(cx * 64 + lx * 4 + ix, cy * 64 + ly * 4 + iy, cz * 64 + lz * 4 + iz)] != 0 {
                                    m |= 1 << i;
                                }
                            }
                            let id = d.intern_leaf(m);
                            d.pyr[ci][0][(ly * 16 + lz) * 16 + lx] = id;
                        }
                    }
                }
                for l in 1..5 {
                    let dim = 16 >> l;
                    d.recompute(ci, l, 0, 0, 0, dim - 1, dim - 1, dim - 1);
                }
            }
        }
    }
    d
}
fn carve_dag(d: &mut DagWorld, c: (i64, i64, i64), r: i64) {
    let (x0, y0, z0) = ((c.0 - r).max(0), (c.1 - r).max(0), (c.2 - r).max(0));
    let (x1, y1, z1) = ((c.0 + r).min(X as i64 - 1), (c.1 + r).min(Y as i64 - 1), (c.2 + r).min(Z as i64 - 1));
    for cy in (y0 / 64)..=(y1 / 64) {
        for cz in (z0 / 64)..=(z1 / 64) {
            for cx in (x0 / 64)..=(x1 / 64) {
                let ci = chunk_i(cx as usize, cy as usize, cz as usize);
                let (ox, oy, oz) = (cx * 64, cy * 64, cz * 64);
                let l0 = ((x0 - ox).max(0) / 4, (y0 - oy).max(0) / 4, (z0 - oz).max(0) / 4);
                let l1 = ((x1 - ox).min(63) / 4, (y1 - oy).min(63) / 4, (z1 - oz).min(63) / 4);
                for ly in l0.1..=l1.1 {
                    for lz in l0.2..=l1.2 {
                        for lx in l0.0..=l1.0 {
                            let li = ((ly * 16 + lz) * 16 + lx) as usize;
                            let id = d.pyr[ci][0][li];
                            if id == 0 {
                                continue;
                            }
                            let m = d.leaves[id as usize - 1];
                            // 4^3 sphere mask
                            let mut rem = 0u64;
                            for i in 0..64i64 {
                                let (ix, iz, iy) = (i & 3, (i >> 2) & 3, i >> 4);
                                let (dx, dy, dz) = (ox + lx * 4 + ix - c.0, oy + ly * 4 + iy - c.1, oz + lz * 4 + iz - c.2);
                                if dx * dx + dy * dy + dz * dz <= r * r {
                                    rem |= 1 << i;
                                }
                            }
                            let nm = m & !rem;
                            if nm != m {
                                let nid = d.intern_leaf(nm);
                                d.pyr[ci][0][li] = nid;
                            }
                        }
                    }
                }
                let mut a = (l0.0 as usize, l0.1 as usize, l0.2 as usize);
                let mut b = (l1.0 as usize, l1.1 as usize, l1.2 as usize);
                for l in 1..5 {
                    a = (a.0 / 2, a.1 / 2, a.2 / 2);
                    b = (b.0 / 2, b.1 / 2, b.2 / 2);
                    d.recompute(ci, l, a.0, a.1, a.2, b.0, b.1, b.2);
                }
            }
        }
    }
}

// point queries (physics-style occupancy lookups)
#[inline]
fn q_b8(w: &B8World, x: usize, y: usize, z: usize) -> bool {
    let s = w.chunks[chunk_i(x >> 6, y >> 6, z >> 6)][((x >> 3) & 7) + ((z >> 3) & 7) * 8 + ((y >> 3) & 7) * 64];
    if s == 0 {
        return false;
    }
    if s & UNI != 0 {
        return true;
    }
    let i = (x & 7) + (z & 7) * 8 + (y & 7) * 64;
    (w.bricks[s as usize - 1].occ[i >> 6] >> (i & 63)) & 1 != 0
}
#[inline]
fn q_ref(w: &RefWorld, x: usize, y: usize, z: usize) -> bool {
    let s = w.pages[chunk_i(x >> 6, y >> 6, z >> 6)][((x >> 3) & 7) + ((z >> 3) & 7) * 8 + ((y >> 3) & 7) * 64];
    if s == 0 {
        return false;
    }
    if s & UNI != 0 {
        return true;
    }
    w.bricks[s as usize][(x & 7) + (z & 7) * 8 + (y & 7) * 64] != 0
}
#[inline]
fn q_dag(d: &DagWorld, x: usize, y: usize, z: usize) -> bool {
    // descend from the chunk root through 4 inner levels to a 4^3 leaf
    let ci = chunk_i(x >> 6, y >> 6, z >> 6);
    let mut id = d.pyr[ci][4][0];
    let (lx, ly, lz) = (x & 63, y & 63, z & 63);
    for l in (1..5).rev() {
        if id == 0 {
            return false;
        }
        let sh = l + 1; // child size at level l: 2^(l+1)
        let c = ((lx >> sh) & 1) + (((lz >> sh) & 1) << 1) + (((ly >> sh) & 1) << 2);
        id = d.inner[l - 1][id as usize - 1][c];
    }
    if id == 0 {
        return false;
    }
    let i = (lx & 3) + (lz & 3) * 4 + (ly & 3) * 16;
    (d.leaves[id as usize - 1] >> i) & 1 != 0
}

fn mat_b8(w: &B8World, x: usize, y: usize, z: usize) -> u16 {
    let s = w.chunks[chunk_i(x >> 6, y >> 6, z >> 6)][((x >> 3) & 7) + ((z >> 3) & 7) * 8 + ((y >> 3) & 7) * 64];
    if s == 0 {
        return 0;
    }
    if s & UNI != 0 {
        return (s & 0xFFFF) as u16;
    }
    let br = &w.bricks[s as usize - 1];
    let i = (x & 7) + (z & 7) * 8 + (y & 7) * 64;
    if (br.occ[i >> 6] >> (i & 63)) & 1 == 0 {
        return 0;
    }
    let mut rank = 0usize;
    for k in 0..(i >> 6) {
        rank += br.occ[k].count_ones() as usize;
    }
    rank += (br.occ[i >> 6] & ((1u64 << (i & 63)) - 1)).count_ones() as usize;
    br.pal[br.get_idx(rank) as usize]
}
fn mat_ref(w: &RefWorld, x: usize, y: usize, z: usize) -> u16 {
    let s = w.pages[chunk_i(x >> 6, y >> 6, z >> 6)][((x >> 3) & 7) + ((z >> 3) & 7) * 8 + ((y >> 3) & 7) * 64];
    if s == 0 {
        return 0;
    }
    if s & UNI != 0 {
        return (s & 0xFF) as u16;
    }
    w.bricks[s as usize][(x & 7) + (z & 7) * 8 + (y & 7) * 64] as u16
}

// ---------------------------------------------------------------- generic-dims LOD analysis
fn downsample(src: &[u8], nx: usize, ny: usize, nz: usize, min_count: usize) -> Vec<u8> {
    let (mx, my, mz) = (nx / 2, ny / 2, nz / 2);
    let mut out = vec![0u8; mx * my * mz];
    for y in 0..my {
        for z in 0..mz {
            for x in 0..mx {
                let mut cnt = [0u8; 256];
                let mut n = 0;
                for c in 0..8 {
                    let (sx, sz, sy) = (x * 2 + (c & 1), z * 2 + ((c >> 1) & 1), y * 2 + (c >> 2));
                    let v = src[(sy * nz + sz) * nx + sx];
                    if v != 0 {
                        cnt[v as usize] += 1;
                        n += 1;
                    }
                }
                if n >= min_count {
                    let mut best = 1;
                    for m in 1..256 {
                        if cnt[m] > cnt[best] {
                            best = m;
                        }
                    }
                    out[(y * mz + z) * mx + x] = best as u8;
                }
            }
        }
    }
    out
}
// returns (b8p bytes all bricks, b8p bytes shell-only, surface voxels)
fn b8p_generic(d: &[u8], nx: usize, ny: usize, nz: usize) -> (u64, u64, u64) {
    let get = |x: i64, y: i64, z: i64| -> u8 {
        if x < 0 || y < 0 || z < 0 || x >= nx as i64 || y >= ny as i64 || z >= nz as i64 { 0 } else { d[((y as usize) * nz + z as usize) * nx + x as usize] }
    };
    let (mut all, mut shell, mut surf) = (0u64, 0u64, 0u64);
    let mut b = [0u8; 512];
    let mut ser = Vec::new();
    let mut chunks: HashMap<(usize, usize, usize), (u64, u64)> = HashMap::new();
    for by in 0..ny / 8 {
        for bz in 0..nz / 8 {
            for bx in 0..nx / 8 {
                let mut n = 0;
                let mut exposed = 0;
                for y in 0..8 {
                    for z in 0..8 {
                        for x in 0..8 {
                            let (gx, gy, gz) = ((bx * 8 + x) as i64, (by * 8 + y) as i64, (bz * 8 + z) as i64);
                            let v = get(gx, gy, gz);
                            b[x + z * 8 + y * 64] = v;
                            if v != 0 {
                                n += 1;
                                if get(gx - 1, gy, gz) == 0 || get(gx + 1, gy, gz) == 0 || get(gx, gy - 1, gz) == 0 || get(gx, gy + 1, gz) == 0 || get(gx, gy, gz - 1) == 0 || get(gx, gy, gz + 1) == 0 {
                                    exposed += 1;
                                }
                            }
                        }
                    }
                }
                if n == 0 {
                    continue;
                }
                surf += exposed;
                let e = chunks.entry((bx / 8, by / 8, bz / 8)).or_default();
                e.0 += 1;
                if exposed > 0 {
                    e.1 += 1;
                }
                if n == 512 && b.iter().all(|&v| v == b[0]) {
                    continue;
                }
                ser.clear();
                b8p_serialize(&b, &mut ser, false);
                all += ser.len() as u64;
                if exposed > 0 {
                    shell += ser.len() as u64;
                }
            }
        }
    }
    let nch = ((nx / 64).max(1) * (ny / 64).max(1) * (nz / 64).max(1)) as u64 * 4;
    all += nch;
    shell += nch;
    for (_, (ne, ns)) in chunks {
        all += 8 + 128 + 4 * ne;
        if ns > 0 {
            shell += 8 + 128 + 4 * ns;
        }
    }
    (all, shell, surf)
}

fn surface_y(g: &Grid, x: i64, z: i64) -> i64 {
    let mut y = Y as i64 - 1;
    while y > 0 && g.get(x, y, z) == 0 {
        y -= 1;
    }
    y
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let which = args.get(1).map(|s| s.as_str()).unwrap_or("all");
    let scenes: Vec<(&str, fn(&mut Grid))> = vec![("terrain_grass", scene_terrain), ("buildings", scene_buildings), ("rubble", scene_rubble), ("foliage", scene_foliage)];
    for (name, f) in scenes {
        if which != "all" && which != name && which != "edits" {
            continue;
        }
        if which == "edits" && name != "terrain_grass" {
            continue;
        }
        let t = Instant::now();
        let mut g = Grid::new();
        f(&mut g);
        eprintln!("[{name}] generated in {:.2}s", t.elapsed().as_secs_f64());
        if which != "edits" {
            let t = Instant::now();
            let s = analyze(&g);
            eprintln!("[{name}] analyzed in {:.2}s", t.elapsed().as_secs_f64());
            let o = s.occupied as f64;
            let sf = s.surface as f64;
            let p = |label: &str, bytes: u64| {
                println!("{{\"scene\":\"{name}\",\"format\":\"{label}\",\"bytes\":{bytes},\"B_per_occupied\":{:.4},\"B_per_surface\":{:.4}}}", bytes as f64 / o, bytes as f64 / sf);
            };
            println!("{{\"scene\":\"{name}\",\"occupied\":{},\"surface\":{},\"bricks_nonempty\":{},\"bricks_uniform\":{},\"bricks_mixed\":{},\"bricks_full_mixed\":{},\"palette_hist_k1_k2_k3to4_k5to8_k9to16_k17plus\":{:?},\"b8p_unique_bricks\":{},\"dag_leaves_total\":{},\"dag_leaves_unique\":{},\"dag_inner_unique\":{},\"dag_colored_leaf_unique\":{},\"svo_nodes\":{},\"t64_nodes\":{},\"t64_nodes_pruned\":{},\"morton_runs\":{}}}",
                s.occupied, s.surface, s.bricks_nonempty, s.bricks_uniform, s.bricks_mixed, s.bricks_full_mixed, s.palette_hist, s.b8p_unique_bricks, s.dag_leaves_total, s.dag_leaves_unique, s.dag_inner_unique, s.dag_colored_leaf_unique, s.svo_nodes, s.t64_nodes, s.t64_nodes_pruned, s.morton_runs);
            p("raw_dense_1B_bbox", (X * Y * Z) as u64);
            p("ref_yoshie_64_8_8", s.ref_bytes);
            p("ref_yoshie_collapsed_hidden(lossy)", s.ref_collapsed_bytes);
            p("ref_yoshie_zstd3_bricks", s.ref_zstd3);
            p("b8p_mask_palette_compacted", s.b8p_bytes);
            p("b8p_mask_palette_dense_idx", s.b8p_dense_bytes);
            p("b8p_mask_raw1B_per_occupied", s.b8p_raw1b_bytes);
            p("b8p_brick_dedup", s.b8p_unique_brick_bytes);
            p("b8p_zstd3", s.b8p_zstd3);
            p("b8p_zstd9", s.b8p_zstd9);
            p("t64_12B_nodes_1B_vox", s.t64_bytes);
            p("t64_pruned_uniform", s.t64_pruned_bytes);
            p("svo_esvo_geom_only_4B_node", s.svo_bytes_geom);
            p("svo_geom+1B_mat", s.svo_bytes_geom + s.occupied);
            p("svdag_geom_only", s.dag_bytes_geom);
            p("svdag_geom+mat_rle_morton", s.dag_bytes_geom + s.mat_rle_bytes);
            p("svdag_geom+mat_blockpal512", s.dag_bytes_geom + s.mat_blockpal_bytes);
            p("svdag_geom+mat_1B", s.dag_bytes_geom + s.occupied);
            p("dag_materials_in_leaves(lower bound)", s.dag_colored_bytes);
            p("mat_only_rle_morton", s.mat_rle_bytes);
            p("mat_only_blockpal512", s.mat_blockpal_bytes);
        }
        if which != "edits" {
            let mut lvl = g.d.clone();
            let (mut nx, mut ny, mut nz) = (X, Y, Z);
            for k in 0..4 {
                let (a, sh, sf) = b8p_generic(&lvl, nx, ny, nz);
                let cols = (nx * nz) as f64;
                println!("{{\"scene\":\"{name}\",\"lod\":{k},\"dims\":[{nx},{ny},{nz}],\"b8p_bytes\":{a},\"b8p_shell_bytes\":{sh},\"surface_voxels\":{sf},\"B_per_lod_column\":{:.2},\"shell_B_per_lod_column\":{:.2},\"surface_vox_per_column\":{:.2}}}", a as f64 / cols, sh as f64 / cols, sf as f64 / cols);
                lvl = downsample(&lvl, nx, ny, nz, 2);
                nx /= 2;
                ny /= 2;
                nz /= 2;
            }
        }
        if which == "all" || which == "edits" {
            if name != "terrain_grass" {
                continue;
            }
            let t = Instant::now();
            let mut b8 = build_b8(&g);
            let mut rf = build_ref(&g);
            let mut dg = build_dag(&g);
            eprintln!("[{name}] built mutable structures in {:.2}s", t.elapsed().as_secs_f64());
            // point queries near the surface
            let mut rng = Rng(5);
            let pts: Vec<(usize, usize, usize)> = (0..4_000_000)
                .map(|_| {
                    let x = rng.range(0, X as i64);
                    let z = rng.range(0, Z as i64);
                    let y = (surface_y(&g, x, z) + rng.range(-24, 24)).clamp(0, Y as i64 - 1);
                    (x as usize, y as usize, z as usize)
                })
                .collect();
            for rep in 0..2 {
                let t = Instant::now();
                let mut c = 0u64;
                for &(x, y, z) in &pts {
                    c += q_ref(&rf, x, y, z) as u64;
                }
                let tr = t.elapsed().as_secs_f64();
                let t = Instant::now();
                let mut c2 = 0u64;
                for &(x, y, z) in &pts {
                    c2 += q_b8(&b8, x, y, z) as u64;
                }
                let tb = t.elapsed().as_secs_f64();
                let t = Instant::now();
                let mut c3 = 0u64;
                for &(x, y, z) in &pts {
                    c3 += q_dag(&dg, x, y, z) as u64;
                }
                let td = t.elapsed().as_secs_f64();
                assert_eq!(c, c2);
                assert_eq!(c, c3);
                if rep == 1 {
                    let n = pts.len() as f64;
                    println!("{{\"bench\":\"point_query_near_surface\",\"n\":{},\"ns_per_query_ref\":{:.2},\"ns_per_query_b8p\":{:.2},\"ns_per_query_dag_inner_arrays\":{:.2}}}", pts.len(), tr / n * 1e9, tb / n * 1e9, td / n * 1e9);
                }
            }
            for &r in &[8i64, 20, 40, 80] {
                let mut rng = Rng(1000 + r as u64);
                let n_edits = if r >= 80 { 40 } else { 200 };
                let centers: Vec<(i64, i64, i64)> = (0..n_edits)
                    .map(|_| {
                        let x = rng.range(r, X as i64 - r);
                        let z = rng.range(r, Z as i64 - r);
                        (x, surface_y(&g, x, z) - r / 2, z)
                    })
                    .collect();
                let t = Instant::now();
                let (mut rem_b, mut tch_b) = (0, 0);
                for &c in &centers {
                    let (a, b) = carve_b8(&mut b8, c, r);
                    rem_b += a;
                    tch_b += b;
                }
                let tb = t.elapsed().as_secs_f64();
                let t = Instant::now();
                let (mut rem_r, mut tch_r) = (0, 0);
                for &c in &centers {
                    let (a, b) = carve_ref(&mut rf, c, r);
                    rem_r += a;
                    tch_r += b;
                }
                let tr = t.elapsed().as_secs_f64();
                let h0 = dg.hash_ops;
                let t = Instant::now();
                for &c in &centers {
                    carve_dag(&mut dg, c, r);
                }
                let td = t.elapsed().as_secs_f64();
                assert_eq!(rem_b, rem_r);
                println!("{{\"bench\":\"carve_sphere\",\"radius_vox\":{r},\"edits\":{n_edits},\"voxels_removed\":{rem_b},\"bricks_touched\":{tch_b},\"ref_bricks_touched\":{tch_r},\"b8p_Mvox_per_s\":{:.1},\"ref_Mvox_per_s\":{:.1},\"dag_Mvox_per_s\":{:.1},\"dag_hash_ops\":{},\"b8p_us_per_edit\":{:.1},\"ref_us_per_edit\":{:.1},\"dag_us_per_edit\":{:.1}}}",
                    rem_b as f64 / tb / 1e6, rem_r as f64 / tr / 1e6, rem_b as f64 / td / 1e6, dg.hash_ops - h0, tb / n_edits as f64 * 1e6, tr / n_edits as f64 * 1e6, td / n_edits as f64 * 1e6);
            }
            // verify after edits
            let mut rng = Rng(77);
            for _ in 0..1_000_000 {
                let x = rng.range(0, X as i64) as usize;
                let z = rng.range(0, Z as i64) as usize;
                let y = rng.range(0, Y as i64) as usize;
                let a = q_ref(&rf, x, y, z);
                assert_eq!(a, q_b8(&b8, x, y, z));
                assert_eq!(mat_ref(&rf, x, y, z), mat_b8(&b8, x, y, z));
                assert_eq!(a, q_dag(&dg, x, y, z));
            }
            println!("{{\"verify\":\"ok\",\"dag_nodes_after_edits_incl_garbage\":{}}}", dg.leaves.len() + dg.inner.iter().map(|v| v.len()).sum::<usize>());
        }
    }
}
