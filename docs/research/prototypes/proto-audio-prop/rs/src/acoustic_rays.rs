//! Reverb-parameter estimation from voxel ray casts (listener-centric, diffuse reflection).
use crate::grid::Grid;
use crate::rng::Pcg32;

pub const C: f64 = 343.0;

pub struct Scene { pub g: Grid, pub vox: f64, pub kind: SceneKind }
pub enum SceneKind { BoxRoom { alpha_floor: f64, alpha_ceil: f64, alpha_wall: f64, zlo: i32, zhi: i32 }, Uniform(f64) }

impl Scene {
    pub fn alpha(&self, cell: [i32; 3]) -> f64 {
        match self.kind {
            SceneKind::BoxRoom { alpha_floor, alpha_ceil, alpha_wall, zlo, zhi } => {
                if cell[2] < zlo { alpha_floor } else if cell[2] >= zhi { alpha_ceil } else { alpha_wall }
            }
            SceneKind::Uniform(a) => a,
        }
    }
}

/// Box room of interior lx*ly*lz metres, wall thickness 2 voxels, voxel size vox.
/// hole: optional opening (y0,y1,z0,z1 in metres) through the +x wall (rays escape the grid).
pub fn box_room(lx: f64, ly: f64, lz: f64, vox: f64, af: f64, ac: f64, aw: f64, hole: Option<[f64; 4]>) -> Scene {
    let ix = (lx / vox).round() as i32; let iy = (ly / vox).round() as i32; let iz = (lz / vox).round() as i32;
    let pad = |n: i32| ((n + 4 + 3) / 4) * 4; // 2 voxel walls each side, round up to brick multiple
    let (nx, ny, nz) = (pad(ix), pad(iy), pad(iz));
    let mut g = Grid::new(nx, ny, nz);
    g.fill_box([0, 0, 0], [nx, ny, nz], true);
    g.fill_box([2, 2, 2], [2 + ix, 2 + iy, 2 + iz], false);
    if let Some([y0, y1, z0, z1]) = hole {
        let (y0, y1, z0, z1) = (2 + (y0 / vox) as i32, 2 + (y1 / vox) as i32, 2 + (z0 / vox) as i32, 2 + (z1 / vox) as i32);
        g.fill_box([2 + ix, y0, z0], [nx, y1, z1], false); // carve through wall and padding to grid edge
    }
    Scene { g, vox, kind: SceneKind::BoxRoom { alpha_floor: af, alpha_ceil: ac, alpha_wall: aw, zlo: 2, zhi: 2 + iz } }
}

#[inline(always)]
pub fn sample_sphere(r: &mut Pcg32) -> [f64; 3] {
    let z = 1.0 - 2.0 * r.f64(); let phi = 2.0 * std::f64::consts::PI * r.f64(); let s = (1.0 - z * z).max(0.0).sqrt();
    [s * phi.cos(), s * phi.sin(), z]
}
/// cosine-weighted direction about axis-aligned normal (axis, sign)
#[inline(always)]
pub fn sample_lambert(r: &mut Pcg32, axis: usize, sign: f64) -> [f64; 3] {
    let u1 = r.f64(); let u2 = r.f64();
    let rr = u1.sqrt(); let phi = 2.0 * std::f64::consts::PI * u2;
    let (a, b, n) = (rr * phi.cos(), rr * phi.sin(), (1.0 - u1).max(0.0).sqrt());
    let mut d = [0.0; 3]; d[axis] = n * sign; d[(axis + 1) % 3] = a; d[(axis + 2) % 3] = b; d
}

pub struct RayStats { pub sum_len: f64, pub n_len: u64, pub sum_alpha: f64, pub n_hit: u64, pub segments: u64 }

/// Cheap estimator: N rays from listener, B bounces each. Returns stats for Eyring-from-rays.
pub fn trace_listener(s: &Scene, lis_m: [f64; 3], nrays: usize, bounces: usize, seed: u64) -> RayStats {
    let mut r = Pcg32::new(seed, 7);
    let o0 = [lis_m[0] / s.vox, lis_m[1] / s.vox, lis_m[2] / s.vox];
    let mut st = RayStats { sum_len: 0.0, n_len: 0, sum_alpha: 0.0, n_hit: 0, segments: 0 };
    let tmax = 1e9;
    for _ in 0..nrays {
        let mut o = o0; let mut d = sample_sphere(&mut r);
        for b in 0..bounces {
            st.segments += 1;
            match s.g.trace(o, d, tmax) {
                None => { st.sum_alpha += 1.0; st.n_hit += 1; break; } // escaped: perfectly absorbing opening
                Some(h) => {
                    let a = s.alpha(h.cell);
                    st.sum_alpha += a; st.n_hit += 1;
                    if b > 0 { st.sum_len += h.t * s.vox; st.n_len += 1; }
                    let sign = if d[h.axis] > 0.0 { -1.0 } else { 1.0 };
                    let mut p = [o[0] + d[0] * h.t, o[1] + d[1] * h.t, o[2] + d[2] * h.t];
                    p[h.axis] += sign * 1e-6;
                    o = p; d = sample_lambert(&mut r, h.axis, sign);
                }
            }
        }
    }
    st
}
pub fn t60_from_stats(st: &RayStats) -> f64 {
    let mfp = st.sum_len / st.n_len.max(1) as f64; let a = (st.sum_alpha / st.n_hit.max(1) as f64).min(0.999999);
    24.0 * 10f64.ln() * mfp / (4.0 * C * -(1.0 - a).ln())
}

/// "Ground truth" for geometric acoustics with diffuse reflection: energy remaining in the room vs time,
/// from many long ray paths; T60 fitted on -5..-35 dB.
pub fn ray_decay_t60(s: &Scene, lis_m: [f64; 3], nrays: usize, seed: u64) -> f64 {
    let mut r = Pcg32::new(seed, 11);
    let bin = 0.001; let nb = 20000usize; let mut hist = vec![0f64; nb]; // energy lost at time t
    let o0 = [lis_m[0] / s.vox, lis_m[1] / s.vox, lis_m[2] / s.vox];
    for _ in 0..nrays {
        let mut o = o0; let mut d = sample_sphere(&mut r); let mut e = 1.0f64; let mut t_m = 0.0f64;
        while e > 1e-8 {
            match s.g.trace(o, d, 1e9) {
                None => { let k = ((t_m / C / bin) as usize).min(nb - 1); hist[k] += e; e = 0.0; }
                Some(h) => {
                    t_m += h.t * s.vox; let a = s.alpha(h.cell);
                    let k = ((t_m / C / bin) as usize).min(nb - 1); hist[k] += e * a; e *= 1.0 - a;
                    let sign = if d[h.axis] > 0.0 { -1.0 } else { 1.0 };
                    let mut p = [o[0] + d[0] * h.t, o[1] + d[1] * h.t, o[2] + d[2] * h.t]; p[h.axis] += sign * 1e-6;
                    o = p; d = sample_lambert(&mut r, h.axis, sign);
                    if t_m / C > (nb as f64) * bin { break; }
                }
            }
        }
    }
    // remaining energy E(t) = total - cumulative lost
    let total: f64 = hist.iter().sum(); let mut cum = 0.0; let mut ts = vec![]; let mut ls = vec![];
    for (k, h) in hist.iter().enumerate() {
        cum += h; let rem = (total - cum) / total; if rem <= 0.0 { break; }
        let db = 10.0 * rem.log10();
        if (-35.0..=-5.0).contains(&db) { ts.push((k as f64 + 1.0) * bin); ls.push(db); }
    }
    let n = ts.len() as f64; let mt = ts.iter().sum::<f64>() / n; let ml = ls.iter().sum::<f64>() / n;
    let mut sxy = 0.0; let mut sxx = 0.0; for i in 0..ts.len() { sxy += (ts[i] - mt) * (ls[i] - ml); sxx += (ts[i] - mt).powi(2); }
    let slope = sxy / sxx; -60.0 / slope
}

/// Benchmark world: building of rooms (6.4 m cells, 3.2 m storeys) with doors, stair holes and rubble.
pub fn building(nx: i32, ny: i32, nz: i32, seed: u64) -> Grid {
    let mut g = Grid::new(nx, ny, nz);
    let mut r = Pcg32::new(seed, 3);
    for x in (0..nx).step_by(64) { g.fill_box([x, 0, 0], [x + 2, ny, nz], true); }
    for y in (0..ny).step_by(64) { g.fill_box([0, y, 0], [nx, y + 2, nz], true); }
    for z in (0..nz).step_by(32) { g.fill_box([0, 0, z], [nx, ny, z + 2], true); }
    g.fill_box([0, 0, nz - 2], [nx, ny, nz], true);
    g.fill_box([nx - 2, 0, 0], [nx, ny, nz], true); g.fill_box([0, ny - 2, 0], [nx, ny, nz], true);
    // doors 1.0 m x 2.0 m in each wall segment, random position
    for x in (64..nx).step_by(64) { for y in (0..ny).step_by(64) { for z in (0..nz).step_by(32) {
        let p = y + 8 + (r.next_u32() % 40) as i32; g.fill_box([x, p, z + 2], [x + 2, p + 10, z + 22], false);
    } } }
    for y in (64..ny).step_by(64) { for x in (0..nx).step_by(64) { for z in (0..nz).step_by(32) {
        let p = x + 8 + (r.next_u32() % 40) as i32; g.fill_box([p, y, z + 2], [p + 10, y + 2, z + 22], false);
    } } }
    // stair holes 1.2 m x 2.4 m in floors
    for z in (32..nz - 2).step_by(32) { for x in (0..nx).step_by(64) { for y in (0..ny).step_by(64) {
        g.fill_box([x + 20, y + 20, z], [x + 32, y + 44, z + 2], false);
    } } }
    // rubble: random boxes 0.2-0.8 m
    let nrub = (nx as u64 * ny as u64 * nz as u64 / 20000) as usize;
    for _ in 0..nrub {
        let s = [2 + (r.next_u32() % 7) as i32, 2 + (r.next_u32() % 7) as i32, 2 + (r.next_u32() % 7) as i32];
        let p = [(r.next_u32() % nx as u32) as i32, (r.next_u32() % ny as u32) as i32, (r.next_u32() % nz as u32) as i32];
        g.fill_box(p, [p[0] + s[0], p[1] + s[1], p[2] + s[2]], true);
    }
    g
}
