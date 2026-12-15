// Throwaway prototype: measures bytes/voxel of several voxel representations on synthetic
// cm-scale content, plus CPU edit (carve) throughput and point-query cost.
// Not engine code. Single-threaded unless noted. Deterministic content (fixed seeds).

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
