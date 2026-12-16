//! Seeded procedural trees at 2.5 cm voxels (our own rules; principles from the R-OI form
//! report, never a copy of a reference tree).
//!
//! * T0: ADR 0023 rev 3 §9's interim default: trunk and branches >= 10 cm as voxels, leaf mass as
//!   a coarse foliage volume (clumped lobes), no individual leaves.
//! * T1 / T2: the same skeleton and lobes, with a foliage core shrunk by a shell and a shell of
//!   1-voxel leaf "cards" (naive digital planes, lens-shaped) at the low and high end of the form
//!   report's leaf fidelity band.
//!
//! Units: voxels (2.5 cm), y up, grid-local coordinates; voxel (x, y, z) has centre
//! (x + 0.5, y + 0.5, z + 0.5).

use crate::grid::Grid;
use crate::util::*;
use vx_core::Rng;
use vx_core::dmath::f64 as dm;

/// Leaf card tints (pieces band of ADR 0023 rev 3 §8 item 3, below the core so leaves win LOD
/// ties against the core).
pub const M_LEAF: [u16; 3] = [4100, 4101, 4102];
/// T0 lobe tints (one per lobe).
pub const M_LOBE: [u16; 3] = [4105, 4106, 4107];
/// T1/T2 foliage core.
pub const M_CORE: u16 = 4110;
/// Trunk and branches.
pub const M_BARK: u16 = 4120;

pub fn is_foliage(m: u16) -> bool {
    M_LEAF.contains(&m) || M_LOBE.contains(&m) || m == M_CORE
}

/// Crown base height (voxels): 3.5 m.
pub const TRUNK_H: f64 = 140.0;
const NOISE_AMP: f64 = 0.07;
const NOISE_FREQ: f64 = 2.2;
const NOISE_OFF: V3 = [17.31, 5.17, 9.73];
/// Trunk radius at the base before flare and at the crown base (voxels).
const TRUNK_R0: f64 = 9.5;
const TRUNK_R1: f64 = 6.5;
/// Flare amplitude, e-folding height (voxels) and asymmetry.
const FLARE_A: f64 = 0.40;
const FLARE_HF: f64 = 6.0;
const FLARE_ASYM: f64 = 0.35;
/// Groove amplitude (voxels) and count.
const GROOVE_A: f64 = 1.2;
const GROOVE_N: f64 = 7.0;
/// Branch radii (voxels) at the crown base and at the lobe centre: 6.0 -> 3.0, i.e. diameters
/// 0.30 m -> 0.15 m, all >= 10 cm (ADR 0023 rev 3 §9).
const BR_R0: f64 = 6.0;
const BR_R1: f64 = 3.0;

#[derive(Clone, Copy, Debug)]
pub enum Foliage {
    Volume,
    Cards { len: f64, wid: f64, coverage: f64, shell: f64 },
}

#[derive(Clone, Copy, Debug)]
pub struct TreeSpec {
    pub name: &'static str,
    pub seed: u64,
    pub foliage: Foliage,
}

#[derive(Clone, Debug)]
pub struct Lobe {
    pub c: V3,
    pub r: f64,
    pub nseed: u64,
    pub tint: usize,
}

impl Lobe {
    pub fn radius(&self, dir: V3) -> f64 {
        self.r * (1.0 + NOISE_AMP * vnoise3(add(scale(dir, NOISE_FREQ), NOISE_OFF), self.nseed))
    }
    /// Is point q inside this lobe shrunk by `shrink` voxels?
    pub fn contains(&self, q: V3, shrink: f64) -> bool {
        let d = sub(q, self.c);
        let dist2 = dot(d, d);
        let lo = self.r * (1.0 - NOISE_AMP) - shrink;
        if lo > 0.0 && dist2 <= lo * lo {
            return true;
        }
        let hi = self.r * (1.0 + NOISE_AMP) - shrink;
        if hi <= 0.0 || dist2 > hi * hi {
            return false;
        }
        let dist = dm::sqrt(dist2);
        if dist < 1e-9 {
            return true;
        }
        dist <= self.radius(scale(d, 1.0 / dist)) - shrink
    }
}

#[derive(Clone, Debug, Default)]
pub struct TreeInfo {
    pub lobes: Vec<(V3, f64)>,
    pub leaves_target: u64,
    pub leaves_placed: u64,
    pub leaves_buried: u64,
    pub leaf_voxels: u64,
    pub core_voxels: u64,
    pub lobe_voxels: u64,
    pub bark_voxels: u64,
    pub height_vox: i64,
    pub canopy_x: (i64, i64),
    pub canopy_z: (i64, i64),
    pub canopy_y: (i64, i64),
    pub flare_x: f64,
    pub flare_z: f64,
    pub flare_h1: i64,
    pub width_base_x: i64,
    pub width_h1_x: i64,
}

/// The skeleton: lobes (5: one top, four around) from rng stream 1 of the seed. The base point is
/// grid-local (trunk base centre at ground level).
pub fn lobes_for(seed: u64, base: V3) -> Vec<Lobe> {
    let mut rng = Rng::new(seed, 0, 1);
    let mut v = Vec::new();
    v.push(Lobe {
        c: [base[0] + rng.range_f64(-8.0, 8.0), base[1] + 300.0 + rng.range_f64(-10.0, 10.0), base[2] + rng.range_f64(-8.0, 8.0)],
        r: 64.0 + rng.range_f64(-4.0, 4.0),
        nseed: rng.next_u64(),
        tint: 0,
    });
    let phi0 = rng.range_f64(0.0, 2.0 * core::f64::consts::PI);
    for i in 0..4 {
        let phi = phi0 + i as f64 * core::f64::consts::FRAC_PI_2 + rng.range_f64(-0.3, 0.3);
        let rho = 72.0 + rng.range_f64(-6.0, 6.0);
        let h = 225.0 + rng.range_f64(-20.0, 20.0);
        let (s, c) = dm::sin_cos(phi);
        v.push(Lobe {
            c: [base[0] + rho * c, base[1] + h, base[2] + rho * s],
            r: 62.0 + rng.range_f64(-5.0, 5.0),
            nseed: rng.next_u64(),
            tint: (i + 1) % 3,
        });
    }
    v
}

fn trunk_radius(h: f64, phi: f64, phif: f64) -> f64 {
    let rl = TRUNK_R0 + (TRUNK_R1 - TRUNK_R0) * (h / TRUNK_H).min(1.0);
    let fl = 1.0 + FLARE_A * dm::exp(-h / FLARE_HF) * (1.0 + FLARE_ASYM * dm::cos(phi - phif));
    rl * fl + GROOVE_A * dm::cos(GROOVE_N * phi + 0.02 * h)
}

fn stamp_sphere(g: &mut Grid, c: V3, r: f64, m: u16) -> u64 {
    let mut n = 0;
    let (x0, x1) = ((c[0] - r).floor() as i64, (c[0] + r).ceil() as i64);
    let (y0, y1) = ((c[1] - r).floor() as i64, (c[1] + r).ceil() as i64);
    let (z0, z1) = ((c[2] - r).floor() as i64, (c[2] + r).ceil() as i64);
    for y in y0..=y1 {
        for z in z0..=z1 {
            for x in x0..=x1 {
                let d = sub([x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5], c);
                if dot(d, d) <= r * r && g.set_if_empty(x, y, z, m) {
                    n += 1;
                }
            }
        }
    }
    n
}

/// Builds a tree into `g` with its trunk base centre at grid-local `base`.
pub fn build_tree(g: &mut Grid, base: V3, spec: &TreeSpec) -> TreeInfo {
    let lobes = lobes_for(spec.seed, base);
    let mut info = TreeInfo { lobes: lobes.iter().map(|l| (l.c, l.r)).collect(), ..Default::default() };
    let shell = match spec.foliage {
        Foliage::Volume => 0.0,
        Foliage::Cards { shell, .. } => shell,
    };

    // 1. Foliage volume (T0) or core (T1/T2). First lobe wins where lobes overlap.
    for l in &lobes {
        let rr = l.r * (1.0 + NOISE_AMP) - shell + 1.0;
        let (x0, x1) = ((l.c[0] - rr).floor() as i64, (l.c[0] + rr).ceil() as i64);
        let (y0, y1) = ((l.c[1] - rr).floor() as i64, (l.c[1] + rr).ceil() as i64);
        let (z0, z1) = ((l.c[2] - rr).floor() as i64, (l.c[2] + rr).ceil() as i64);
        let m = match spec.foliage {
            Foliage::Volume => M_LOBE[l.tint],
            Foliage::Cards { .. } => M_CORE,
        };
        for y in y0..=y1 {
            for z in z0..=z1 {
                for x in x0..=x1 {
                    if l.contains([x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5], shell) && g.set_if_empty(x, y, z, m) {
                        match spec.foliage {
                            Foliage::Volume => info.lobe_voxels += 1,
                            Foliage::Cards { .. } => info.core_voxels += 1,
                        }
                    }
                }
            }
        }
    }

    // 2. Trunk with flare and grooves (bark into empty voxels only).
    let mut rng = Rng::new(spec.seed, 0, 2);
    let phif = rng.range_f64(0.0, 2.0 * core::f64::consts::PI);
    let rmax = TRUNK_R0 * (1.0 + FLARE_A * (1.0 + FLARE_ASYM)) + GROOVE_A + 1.0;
    let ytop = (base[1] + TRUNK_H + 8.0) as i64;
    for y in (base[1].floor() as i64)..ytop {
        let h = y as f64 + 0.5 - base[1];
        for z in ((base[2] - rmax).floor() as i64)..=((base[2] + rmax).ceil() as i64) {
            for x in ((base[0] - rmax).floor() as i64)..=((base[0] + rmax).ceil() as i64) {
                let dx = x as f64 + 0.5 - base[0];
                let dz = z as f64 + 0.5 - base[2];
                let rho = dm::sqrt(dx * dx + dz * dz);
                if rho > rmax {
                    continue;
                }
                let phi = dm::atan2(dz, dx);
                if rho <= trunk_radius(h, phi, phif) && g.set_if_empty(x, y, z, M_BARK) {
                    info.bark_voxels += 1;
                }
            }
        }
    }

    // 3. Branches: quadratic Bezier from the crown base to each lobe centre, tapering 6 -> 3.
    let p0 = [base[0], base[1] + TRUNK_H - 6.0, base[2]];
    for l in &lobes {
        let dist = len(sub(l.c, p0));
        let mid = scale(add(p0, l.c), 0.5);
        let p1 = add(mid, [rng.range_f64(-10.0, 10.0), 0.12 * dist, rng.range_f64(-10.0, 10.0)]);
        let n = (dist * 2.0).ceil() as usize;
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let a = scale(p0, (1.0 - t) * (1.0 - t));
            let b = scale(p1, 2.0 * (1.0 - t) * t);
            let c = scale(l.c, t * t);
            let p = add(add(a, b), c);
            info.bark_voxels += stamp_sphere(g, p, BR_R0 + (BR_R1 - BR_R0) * t, M_BARK);
        }
    }

    // 4. Leaf cards (T1/T2).
    if let Foliage::Cards { len: ll, wid: ww, coverage, shell } = spec.foliage {
        let area = 2.0 / 3.0 * ll * ww;
        for (i, l) in lobes.iter().enumerate() {
            let mut rng = Rng::new(spec.seed, 0, 100 + i as u32);
            let n = (coverage * 4.0 * core::f64::consts::PI * l.r * l.r / area).round() as u64;
            info.leaves_target += n;
            for _ in 0..n {
                let u = unit_vec(rng.next_f64(), rng.next_f64());
                let depth = rng.range_f64(-shell, 0.3 * ll);
                let rnd = unit_vec(rng.next_f64(), rng.next_f64());
                let rnd2 = unit_vec(rng.next_f64(), rng.next_f64());
                let tint = rng.below_u32(3) as usize;
                let centre = add(l.c, scale(u, l.radius(u) + depth));
                let buried = lobes.iter().enumerate().any(|(k, o)| k != i && o.contains(centre, 0.5 * shell));
                if buried {
                    info.leaves_buried += 1;
                    continue;
                }
                let mut nrm = add(u, scale(rnd, 0.9));
                if len(nrm) < 1e-6 {
                    nrm = u;
                }
                let nrm = norm(nrm);
                let mut t = sub(rnd2, scale(nrm, dot(rnd2, nrm)));
                if len(t) < 1e-6 {
                    t = sub([1.0, 0.0, 0.0], scale(nrm, nrm[0]));
                    if len(t) < 1e-6 {
                        t = sub([0.0, 0.0, 1.0], scale(nrm, nrm[2]));
                    }
                }
                let t = norm(t);
                let b = cross(nrm, t);
                let k = if nrm[0].abs() >= nrm[1].abs() && nrm[0].abs() >= nrm[2].abs() {
                    0
                } else if nrm[1].abs() >= nrm[2].abs() {
                    1
                } else {
                    2
                };
                let nk = nrm[k].abs();
                let half = ll * 0.5 + 1.0;
                let m = M_LEAF[tint];
                let mut wrote = 0u64;
                for y in ((centre[1] - half).floor() as i64)..=((centre[1] + half).ceil() as i64) {
                    for z in ((centre[2] - half).floor() as i64)..=((centre[2] + half).ceil() as i64) {
                        for x in ((centre[0] - half).floor() as i64)..=((centre[0] + half).ceil() as i64) {
                            let d = sub([x as f64 + 0.5, y as f64 + 0.5, z as f64 + 0.5], centre);
                            let dn = dot(nrm, d);
                            if !(dn >= -0.5 * nk && dn < 0.5 * nk) {
                                continue;
                            }
                            let a = dot(t, d);
                            if a.abs() > ll * 0.5 {
                                continue;
                            }
                            let q = 2.0 * a / ll;
                            let hw = ww * 0.5 * (1.0 - q * q);
                            if dot(b, d).abs() > hw {
                                continue;
                            }
                            if g.set_if_empty(x, y, z, m) {
                                wrote += 1;
                            }
                        }
                    }
                }
                info.leaf_voxels += wrote;
                info.leaves_placed += 1;
            }
        }
    }

    // 5. Measurements on the voxelised result.
    measure(g, base, &mut info);
    info
}

fn measure(g: &Grid, base: V3, info: &mut TreeInfo) {
    let (mut fx0, mut fx1, mut fy0, mut fy1, mut fz0, mut fz1) = (i64::MAX, i64::MIN, i64::MAX, i64::MIN, i64::MAX, i64::MIN);
    let mut ymax = i64::MIN;
    for y in 0..g.dims[1] {
        for z in 0..g.dims[2] {
            let row = g.idx(0, y, z);
            for x in 0..g.dims[0] {
                let m = g.data[row + x];
                if m == 0 {
                    continue;
                }
                ymax = ymax.max(y as i64);
                if is_foliage(m) {
                    fx0 = fx0.min(x as i64);
                    fx1 = fx1.max(x as i64);
                    fy0 = fy0.min(y as i64);
                    fy1 = fy1.max(y as i64);
                    fz0 = fz0.min(z as i64);
                    fz1 = fz1.max(z as i64);
                }
            }
        }
    }
    info.height_vox = ymax + 1 - base[1].floor() as i64;
    info.canopy_x = (fx0, fx1 + 1);
    info.canopy_y = (fy0, fy1 + 1);
    info.canopy_z = (fz0, fz1 + 1);
    // Trunk flare: projected bark width along x (and z) of horizontal slices near the base.
    let by = base[1].floor() as i64;
    let width = |h: i64, axis: usize| -> i64 {
        let (mut lo, mut hi) = (i64::MAX, i64::MIN);
        for dz in -40i64..=40 {
            for dx in -40i64..=40 {
                let x = base[0].floor() as i64 + dx;
                let z = base[2].floor() as i64 + dz;
                if g.get(x, by + h, z) == M_BARK {
                    let v = if axis == 0 { x } else { z };
                    lo = lo.min(v);
                    hi = hi.max(v);
                }
            }
        }
        if hi < lo { 0 } else { hi - lo + 1 }
    };
    let mut best = (i64::MAX, 0i64);
    for h in 4..80 {
        let w = width(h, 0);
        let e = (h - w).abs();
        if e < best.0 {
            best = (e, h);
        }
    }
    let h1 = best.1;
    info.flare_h1 = h1;
    info.width_base_x = width(0, 0);
    info.width_h1_x = width(h1, 0);
    info.flare_x = width(0, 0) as f64 / width(h1, 0) as f64;
    info.flare_z = width(0, 2) as f64 / width(h1, 2) as f64;
}
