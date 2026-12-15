// Throwaway prototype: count traversal steps per primary ray (hardware-independent cost proxy) for
// empty-space-skipping variants over an 8^3-brick sparse grid of a cm-scale terrain with grass.
// T1: plain brick DDA (skip one empty brick per step); T2: Chebyshev (L-inf) distance leaps (reference engine);
// T3: axis-aligned distance field (AADF, 6 extents per empty brick, NAADF-style). All must return identical hits.
use std::sync::Arc;
use std::thread;

const WX: usize = 4096; const WY: usize = 512; const WZ: usize = 4096; // voxels (2.5 cm) -> 102 x 12.8 x 102 m
const BX: usize = WX / 8; const BY: usize = WY / 8; const BZ: usize = WZ / 8;
const CAP: i32 = 15;

fn hash(mut x: u64) -> u64 { x = x.wrapping_add(0x9E3779B97F4A7C15); x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9); x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB); x ^ (x >> 31) }
fn rnd(x: i64, z: i64, s: u64) -> f32 { (hash((x as u64).wrapping_mul(73856093) ^ (z as u64).wrapping_mul(83492791) ^ s.wrapping_mul(0x51ED27)) >> 40) as f32 / (1u64 << 24) as f32 }
fn vnoise2(x: f32, z: f32, s: u64) -> f32 {
    let (xi, zi) = (x.floor() as i64, z.floor() as i64); let (fx, fz) = (x - x.floor(), z - z.floor());
    let (ux, uz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let (a, b, c, d) = (rnd(xi, zi, s), rnd(xi + 1, zi, s), rnd(xi, zi + 1, s), rnd(xi + 1, zi + 1, s));
    let ab = a + (b - a) * ux; ab + ((c + (d - c) * ux) - ab) * uz
}
fn fbm(x: f32, z: f32, s: u64, oct: u32) -> f32 { let (mut a, mut f, mut v) = (0.5, 1.0, 0.0); for o in 0..oct { v += a * (vnoise2(x * f, z * f, s + o as u64) - 0.5); a *= 0.5; f *= 2.0; } v }

struct World { grid: Vec<u32>, bricks: Vec<[u64; 8]>, cellmask: Vec<u64>, cheb: Vec<u8>, aadf: Vec<[u8; 6]> }
#[inline] fn bidx(x: usize, y: usize, z: usize) -> usize { x + BX * (y + BY * z) }

fn build() -> World {
    // column heights + grass blade tops
    let mut h = vec![0u16; WX * WZ]; let mut g = vec![0u16; WX * WZ];
    for z in 0..WZ { for x in 0..WX {
        let (fx, fz) = (x as f32, z as f32);
        let mut y = 160.0 + 200.0 * fbm(fx / 2048.0, fz / 2048.0, 1, 4) + 14.0 * fbm(fx / 24.0, fz / 24.0, 2, 3) + (rnd(x as i64, z as i64, 3) - 0.5) * 2.0;
        // a few rock outcrops / walls (occluders)
        let r = vnoise2(fx / 300.0, fz / 300.0, 9); if r > 0.72 { y += (r - 0.72) * 900.0; }
        let hi = y.clamp(1.0, (WY - 20) as f32) as u16; h[z * WX + x] = hi;
        g[z * WX + x] = if rnd(x as i64, z as i64, 5) < 0.25 { hi + 2 + (hash((x * 7919 + z) as u64) % 9) as u16 } else { hi };
    }}
    // rubble field (destruction aftermath): pile height per column, porous 4^3-voxel debris cells inside
    let in_rubble = |x: usize, z: usize| x >= 1024 && x < 2224 && z >= 1024 && z < 2224;
    let mut rt = vec![0u16; WX * WZ];
    for z in 0..WZ { for x in 0..WX { if in_rubble(x, z) {
        let (fx, fz) = (x as f32, z as f32);
        let pile = (60.0 + 120.0 * fbm(fx / 160.0, fz / 160.0, 21, 3) + 40.0 * fbm(fx / 20.0, fz / 20.0, 22, 2)).max(0.0);
        rt[z * WX + x] = (h[z * WX + x] as f32 + pile).min((WY - 2) as f32) as u16;
        g[z * WX + x] = h[z * WX + x]; // no grass under rubble
    }}}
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
                let wy = y0 + y as u16;
                let (vx, vz) = (bx * 8 + x, bz * 8 + z);
                if wy <= h[i] || wy <= g[i] || (wy <= rt[i] && debris(vx, wy as usize, vz)) { b[z] |= 1u64 << (x + 8 * y); }
            }}}
            if b.iter().all(|w| *w == 0) { continue; }
            if b.iter().all(|w| *w == !0u64) { grid[bidx(bx, by, bz)] = 1; continue; }
            grid[bidx(bx, by, bz)] = bricks.len() as u32 + 2; bricks.push(b);
        }
    }}
    // Chebyshev distance (capped) by repeated separable cube dilation
    let n = BX * BY * BZ;
    let mut cheb = vec![0u8; n];
    let mut occ: Vec<bool> = grid.iter().map(|&e| e != 0).collect();
    for i in 0..n { if !occ[i] { cheb[i] = CAP as u8 + 1; } }
    for k in 1..=CAP as u8 {
        let mut d = occ.clone();
        for z in 0..BZ { for y in 0..BY { for x in 0..BX { let i = bidx(x, y, z); if occ[i] { if x > 0 { d[i - 1] = true; } if x + 1 < BX { d[i + 1] = true; } } } } }
        let mut d2 = d.clone();
        for z in 0..BZ { for y in 0..BY { for x in 0..BX { let i = bidx(x, y, z); if d[i] { if y > 0 { d2[i - BX] = true; } if y + 1 < BY { d2[i + BX] = true; } } } } }
        let mut d3 = d2.clone();
        for z in 0..BZ { for y in 0..BY { for x in 0..BX { let i = bidx(x, y, z); if d2[i] { if z > 0 { d3[i - BX * BY] = true; } if z + 1 < BZ { d3[i + BX * BY] = true; } } } } }
        for i in 0..n { if d3[i] && !occ[i] && cheb[i] > k { cheb[i] = k; } }
        occ = d3;
    }
    // AADF via 3D prefix sums of occupancy; greedy round-robin expansion, capped at CAP per direction
    let (px, py, pz) = (BX + 1, BY + 1, BZ + 1);
    let mut ps = vec![0u32; px * py * pz];
    let pi = |x: usize, y: usize, z: usize| x + px * (y + py * z);
    for z in 0..BZ { for y in 0..BY { for x in 0..BX {
        let v = (grid[bidx(x, y, z)] != 0) as u32;
        ps[pi(x + 1, y + 1, z + 1)] = v + ps[pi(x, y + 1, z + 1)] + ps[pi(x + 1, y, z + 1)] + ps[pi(x + 1, y + 1, z)]
            - ps[pi(x, y, z + 1)] - ps[pi(x, y + 1, z)] - ps[pi(x + 1, y, z)] + ps[pi(x, y, z)];
    }}}
    let boxsum = |x0: i32, y0: i32, z0: i32, x1: i32, y1: i32, z1: i32| -> u32 { // inclusive cell box
        let (x0, y0, z0, x1, y1, z1) = (x0 as usize, y0 as usize, z0 as usize, x1 as usize + 1, y1 as usize + 1, z1 as usize + 1);
        ps[pi(x1, y1, z1)] - ps[pi(x0, y1, z1)] - ps[pi(x1, y0, z1)] - ps[pi(x1, y1, z0)] + ps[pi(x0, y0, z1)] + ps[pi(x0, y1, z0)] + ps[pi(x1, y0, z0)] - ps[pi(x0, y0, z0)]
    };
    let mut aadf = vec![[0u8; 6]; n];
    for z in 0..BZ { for y in 0..BY { for x in 0..BX {
        let i = bidx(x, y, z); if grid[i] != 0 { continue; }
        let (mut lo, mut hi) = ([x as i32, y as i32, z as i32], [x as i32, y as i32, z as i32]);
        let dims = [BX as i32, BY as i32, BZ as i32];
        let mut grew = true;
        while grew { grew = false;
            for a in 0..3 { for s in 0..2 {
                let (mut l2, mut h2) = (lo, hi);
                if s == 0 { if hi[a] + 1 >= dims[a] || hi[a] - [x as i32, y as i32, z as i32][a] >= CAP { continue; } h2[a] += 1; l2[a] = h2[a]; }
                else { if lo[a] - 1 < 0 || [x as i32, y as i32, z as i32][a] - lo[a] >= CAP { continue; } l2[a] -= 1; h2[a] = l2[a]; }
                if boxsum(l2[0], l2[1], l2[2], h2[0], h2[1], h2[2]) == 0 { if s == 0 { hi[a] += 1 } else { lo[a] -= 1 }; grew = true; }
            }}
        }
        aadf[i] = [(hi[0] - x as i32) as u8, (x as i32 - lo[0]) as u8, (hi[1] - y as i32) as u8, (y as i32 - lo[1]) as u8, (hi[2] - z as i32) as u8, (z as i32 - lo[2]) as u8];
    }}}
    let cellmask = bricks.iter().map(|bk| { let mut m = 0u64; for z in 0..8 { for y in 0..8 { for x in 0..8 { if (bk[z] >> (x + 8 * y)) & 1 == 1 { m |= 1u64 << ((x >> 1) + 4 * (y >> 1) + 16 * (z >> 1)); } } } } m }).collect();
    World { grid, bricks, cellmask, cheb, aadf }
}

#[derive(Clone, Copy, Default)] struct Res { hit: Option<[i32; 3]>, outer: u32, inner: u32 }

#[inline] fn exit_t(ro: [f64; 3], inv: [f64; 3], lo: [f64; 3], hi: [f64; 3]) -> f64 {
    let mut t = f64::INFINITY;
    for a in 0..3 { let b = if inv[a] >= 0.0 { hi[a] } else { lo[a] }; t = t.min((b - ro[a]) * inv[a]); }
    t
}

fn trace(w: &World, ro: [f64; 3], rd: [f64; 3], mode: u32) -> Res {
    let mut r = Res::default();
    let inv = [1.0 / rd[0], 1.0 / rd[1], 1.0 / rd[2]];
    let dimv = [WX as f64, WY as f64, WZ as f64];
    // clip to world box
    let (mut t0, mut t1) = (0.0f64, f64::INFINITY);
    for a in 0..3 { let (ta, tb) = ((0.0 - ro[a]) * inv[a], (dimv[a] - ro[a]) * inv[a]); t0 = t0.max(ta.min(tb)); t1 = t1.min(ta.max(tb)); }
    if t0 >= t1 { return r; }
    let mut t = t0;
    loop {
        if t >= t1 || r.outer > 4000 { return r; }
        r.outer += 1;
        let p = [ro[0] + rd[0] * (t + 1e-7), ro[1] + rd[1] * (t + 1e-7), ro[2] + rd[2] * (t + 1e-7)];
        let v = [p[0].floor() as i32, p[1].floor() as i32, p[2].floor() as i32];
        if v[0] < 0 || v[1] < 0 || v[2] < 0 || v[0] >= WX as i32 || v[1] >= WY as i32 || v[2] >= WZ as i32 { return r; }
        let b = [v[0] >> 3, v[1] >> 3, v[2] >> 3];
        let bi = bidx(b[0] as usize, b[1] as usize, b[2] as usize);
        let e = w.grid[bi];
        if e == 1 { r.hit = Some(v); return r; }
        if e >= 2 {
            // voxel DDA inside the brick (modes 0-2), or 2-level: 4^3 cells of 2^3 voxels via a 64-bit mask (mode 3)
            let bk = &w.bricks[(e - 2) as usize];
            let step = [rd[0].signum() as i32, rd[1].signum() as i32, rd[2].signum() as i32];
            if mode < 3 {
                let mut c = v;
                let mut tn = [0f64; 3]; let mut td = [0f64; 3];
                for a in 0..3 { td[a] = inv[a].abs(); tn[a] = ((c[a] as f64 + if rd[a] > 0.0 { 1.0 } else { 0.0 }) - ro[a]) * inv[a]; }
                loop {
                    r.inner += 1;
                    let l = [c[0] - b[0] * 8, c[1] - b[1] * 8, c[2] - b[2] * 8];
                    if l.iter().any(|&q| q < 0 || q > 7) { break; }
                    if (bk[l[2] as usize] >> (l[0] + 8 * l[1])) & 1 == 1 { r.hit = Some(c); return r; }
                    let a = if tn[0] < tn[1] && tn[0] < tn[2] { 0 } else if tn[1] < tn[2] { 1 } else { 2 };
                    c[a] += step[a]; tn[a] += td[a];
                }
            } else {
                let cm = w.cellmask[(e - 2) as usize];
                let mut cc = [(v[0] - b[0] * 8) >> 1, (v[1] - b[1] * 8) >> 1, (v[2] - b[2] * 8) >> 1];
                let mut tn = [0f64; 3]; let mut td = [0f64; 3];
                for a in 0..3 { td[a] = 2.0 * inv[a].abs(); tn[a] = (((b[a] * 8 + cc[a] * 2) as f64 + if rd[a] > 0.0 { 2.0 } else { 0.0 }) - ro[a]) * inv[a]; }
                let mut tc = t;
                'cells: loop {
                    r.inner += 1;
                    if cc.iter().any(|&q| q < 0 || q > 3) { break; }
                    if (cm >> (cc[0] + 4 * cc[1] + 16 * cc[2])) & 1 == 1 {
                        // voxel DDA within the 2^3 cell, starting where the ray is at tc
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
                            if (bk[l[2] as usize] >> (l[0] + 8 * l[1])) & 1 == 1 { r.hit = Some(c); return r; }
                            let a = if vn[0] < vn[1] && vn[0] < vn[2] { 0 } else if vn[1] < vn[2] { 1 } else { 2 };
                            c[a] += step[a]; vn[a] += vd[a];
                        }
                    }
                    let a = if tn[0] < tn[1] && tn[0] < tn[2] { 0 } else if tn[1] < tn[2] { 1 } else { 2 };
                    tc = tn[a]; cc[a] += step[a]; tn[a] += td[a];
                    if tc > 1e30 { break 'cells; }
                }
            }
            let lo = [(b[0] * 8) as f64, (b[1] * 8) as f64, (b[2] * 8) as f64];
            t = exit_t(ro, inv, lo, [lo[0] + 8.0, lo[1] + 8.0, lo[2] + 8.0]).max(t + 1e-9);
            continue;
        }
        let (lo, hi) = match mode {
            0 => ([b[0], b[1], b[2]], [b[0], b[1], b[2]]),
            1 => { let d = w.cheb[bi] as i32 - 1; ([b[0] - d, b[1] - d, b[2] - d], [b[0] + d, b[1] + d, b[2] + d]) }
            _ => { let a = w.aadf[bi]; ([b[0] - a[1] as i32, b[1] - a[3] as i32, b[2] - a[5] as i32], [b[0] + a[0] as i32, b[1] + a[2] as i32, b[2] + a[4] as i32]) }
        };
        let lo = [(lo[0] * 8) as f64, (lo[1] * 8) as f64, (lo[2] * 8) as f64];
        let hi = [(hi[0] * 8 + 8) as f64, (hi[1] * 8 + 8) as f64, (hi[2] * 8 + 8) as f64];
        t = exit_t(ro, inv, lo, hi).max(t + 1e-9);
    }
}

fn main() {
    let t = std::time::Instant::now();
    let w = Arc::new(build());
    let mixed = w.bricks.len(); let full = w.grid.iter().filter(|&&e| e == 1).count();
    eprintln!("build {:.1}s mixed_bricks {} full_bricks {} logical_voxels {:.2e}", t.elapsed().as_secs_f32(), mixed, full, (WX * WY * WZ) as f64);
    let rw: usize = std::env::args().nth(1).map(|a| a.parse().unwrap()).unwrap_or(960); let rh: usize = std::env::args().nth(2).map(|a| a.parse().unwrap()).unwrap_or(544);
    // views: (name, eye, yaw, pitch, hfov)
    let views: [(&str, [f32; 3], f32, f32); 4] = [
        ("grazing_1.7m", [2048.0, 0.0, 600.0], 0.0, -4.0),
        ("down45_3m", [1500.0, 0.0, 1500.0], 40.0, -45.0),
        ("aerial_25m", [400.0, 0.0, 400.0], 45.0, -20.0),
        ("rubble_1.7m", [1624.0, 0.0, 900.0], 0.0, -8.0),
    ];
    println!("view,res,mode,mean_steps,p99,util32_8x4,util64_8x8,eff32,eff64,hit_frac");
    for (name, eye0, yaw, pitch) in views {
        // place eye above terrain at this xz: find top solid voxel column
        let (ex, ez) = (eye0[0] as usize, eye0[2] as usize);
        let mut ground = 0; for y in (0..WY).rev() { let e = w.grid[bidx(ex / 8, y / 8, ez / 8)]; if e == 1 { ground = y; break; } if e >= 2 { let bk = &w.bricks[(e - 2) as usize]; if (bk[ez % 8] >> (ex % 8 + 8 * (y % 8))) & 1 == 1 { ground = y; break; } } }
        let above = match name { "grazing_1.7m" | "rubble_1.7m" => 68.0, "down45_3m" => 120.0, _ => 1000.0 };
        let eye = [eye0[0] + 0.5, (ground as f32 + above).min(WY as f32 - 1.0), eye0[2] + 0.5];
        let (cy, sy, cp, sp) = (yaw.to_radians().cos(), yaw.to_radians().sin(), pitch.to_radians().cos(), pitch.to_radians().sin());
        let fwd = [sy * cp, sp, cy * cp]; let right = [cy, 0.0, -sy]; let up = [-sy * sp, cp, -cy * sp];
        let tanh = (90f32.to_radians() / 2.0).tan(); let tanv = tanh * rh as f32 / rw as f32;
        let mut base: Vec<Res> = Vec::new();
        for mode in [0u32, 3u32] {
            let tm = std::time::Instant::now();
            let mut handles = Vec::new();
            for th in 0..4 {
                let w = w.clone();
                handles.push(thread::spawn(move || {
                    let mut out = Vec::new();
                    for py in (th..rh).step_by(4) { for px in 0..rw {
                        let u = ((px as f32 + 0.5) / rw as f32 * 2.0 - 1.0) * tanh; let v = (1.0 - (py as f32 + 0.5) / rh as f32 * 2.0) * tanv;
                        let mut d = [fwd[0] + right[0] * u + up[0] * v, fwd[1] + right[1] * u + up[1] * v, fwd[2] + right[2] * u + up[2] * v];
                        let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt(); for a in 0..3 { d[a] /= l; if d[a].abs() < 1e-6 { d[a] = 1e-6; } }
                        out.push((py, px, trace(&w, [eye[0] as f64, eye[1] as f64, eye[2] as f64], [d[0] as f64, d[1] as f64, d[2] as f64], mode)));
                    }}
                    out
                }));
            }
            let mut img = vec![Res::default(); rw * rh];
            for h in handles { for (py, px, r) in h.join().unwrap() { img[py * rw + px] = r; } }
            let ms = tm.elapsed().as_secs_f64() * 1000.0;
            let mut steps: Vec<u32> = img.iter().map(|r| r.outer + r.inner).collect();
            let mean = steps.iter().map(|&s| s as f64).sum::<f64>() / steps.len() as f64;
            let mo = img.iter().map(|r| r.outer as f64).sum::<f64>() / img.len() as f64;
            let mi = img.iter().map(|r| r.inner as f64).sum::<f64>() / img.len() as f64;
            let util = |tw: usize, th: usize| { let (mut ss, mut sm) = (0f64, 0f64);
                for ty in (0..rh - rh % th).step_by(th) { for tx in (0..rw - rw % tw).step_by(tw) {
                    let mut mx = 0u32; for y in ty..ty + th { for x in tx..tx + tw { let s = img[y * rw + x].outer + img[y * rw + x].inner; mx = mx.max(s); ss += s as f64; } }
                    sm += mx as f64 * (tw * th) as f64; }}
                ss / sm };
            let (u32_, u64_) = (util(8, 4), util(8, 8));
            let hits = img.iter().filter(|r| r.hit.is_some()).count() as f64 / img.len() as f64;
            steps.sort();
            let p = |q: f64| steps[((steps.len() - 1) as f64 * q) as usize];
            let _ = (mo, mi, ms);
            println!("{},{}x{},T{},{:.1},{},{:.2},{:.2},{:.1},{:.1},{:.3}", name, rw, rh, mode + 1, mean, p(0.99), u32_, u64_, mean / u32_, mean / u64_, hits);
            if mode == 0 { base = img; }
        }
    }
}
