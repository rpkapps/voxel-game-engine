//! Deterministic ray sets: the adversarial set of ADR 0020's Verification section and ADR 0002
//! §5, and pinhole-camera view rays. Both are pure functions of their parameters (counter-based
//! RNG `vx_core::Rng`, `vx_core::dmath` transcendentals, IEEE arithmetic), so the stage C gate
//! runner and later the GPU kernel tests regenerate exactly the same rays.

use crate::ray::{FRAC_MAX, GUARD, MAX_CELL_OUTSIDE, Ray};
use vx_core::dmath::f64 as dm;
use vx_core::{IVec3, Rng, Vec3};
use vx_voxel::Extent;

/// RNG stream of the adversarial generator.
const STREAM_ADVERSARIAL: u32 = 0x00AD_0020;

/// The `t_max` values of the adversarial set: 0 (and −0.0, which counts as 0), the smallest
/// subnormal (behaves exactly like 0, since no `t_entry` is subnormal), finite values that
/// coincide with crossings of integer and half-integer origins, a large finite value,
/// `f32::MAX`, and +∞. Run each ray set once per value.
pub const ADVERSARIAL_T_MAX: [f32; 10] =
    [0.0, -0.0, 1.0e-45, 0.5, 1.0, 7.5, 64.0, 1500.0, f32::MAX, f32::INFINITY];

/// Number of ray classes; ray `i` belongs to class `i % ADVERSARIAL_CLASSES`.
pub const ADVERSARIAL_CLASSES: u64 = 10;

/// The classes of the adversarial set (ray `i` is of class `i % 10`).
///
/// | class | origin | direction |
/// |---|---|---|
/// | 0 | integer (`frac` ±0.0, or a positive subnormal that the flush makes +0.0) in or next to the extent | axis-aligned; the other two components special |
/// | 1 | half-integer (`frac` 0.5) | axis-aligned; the other two special |
/// | 2 | integer (as class 0) | 45° in two axes (equal magnitudes); the third special |
/// | 3 | half-integer | 45° in three axes |
/// | 4 | per axis 0, 0.5, 0.25 or the largest f32 below 1 | 45° in two or three axes |
/// | 5 | random | random, with one to three components special |
/// | 6 | `frac` near 1 (`1 − 2⁻²⁴`, `1 − 2⁻²³`, `1 − 2⁻²⁰`) | axis-aligned, 45° or random |
/// | 7 | on chunk, brick and extent boundaries (`frac` 0 or the largest below 1) | axis-aligned, 45° or random |
/// | 8 | outside the extent on 1–3 axes, 1 to 2²³ voxels away (2²³ exactly included) | aimed at the extent or away, some components special |
/// | 9 | random in and around the extent | random |
///
/// "Special" components are ±0.0, ±subnormal (the smallest), ±`f32::MIN_POSITIVE`, ±1e-30,
/// ±1e-9, ±5e-9, ± the largest f32 below 1e-8 (guarded) and ±1e-8 itself (the guard's boundary,
/// not guarded). Axis-aligned and 45° magnitudes include 1.0 (|d| = 1), 0.5, 1/√2, 1/√3, 1/3,
/// 0.1 and 2⁻¹⁰.
pub fn adversarial_ray(extent: &Extent, seed: u64, index: u64) -> Ray {
    let mut g = Gen {
        rng: Rng::new(seed, index, STREAM_ADVERSARIAL),
        lo: extent.min_voxel(),
        hi: extent.max_voxel(),
    };
    match index % ADVERSARIAL_CLASSES {
        0 => g.axis_ray([0.0, 0.0, 0.0], true),
        1 => g.axis_ray([0.5, 0.5, 0.5], false),
        2 => {
            let cell = g.cell_near(2);
            let frac = Vec3::from_array([0, 1, 2].map(|_| g.zero_frac()));
            Ray::new(cell, frac, g.diag_dir(2))
        }
        3 => {
            let cell = g.cell_near(2);
            Ray::new(cell, Vec3::splat(0.5), g.diag_dir(3))
        }
        4 => {
            let cell = g.cell_near(2);
            let frac = Vec3::from_array([0, 1, 2].map(|_| g.pick(&[0.0, 0.5, 0.25, FRAC_MAX])));
            let n = 2 + g.rng.below_u32(2) as usize;
            Ray::new(cell, frac, g.diag_dir(n))
        }
        5 => {
            let cell = g.cell_near(4);
            let frac = g.random_frac();
            let mut d = g.random_dir();
            let k = 1 + g.rng.below_u32(3) as usize;
            for _ in 0..k {
                let a = g.rng.below_u32(3) as usize;
                d[a] = g.special();
            }
            Ray::new(cell, frac, Vec3::from_array(d))
        }
        6 => {
            let cell = g.cell_near(2);
            let near1 = [FRAC_MAX, 1.0 - f32::EPSILON, 1.0 - 1.0 / (1u32 << 20) as f32];
            let frac = Vec3::from_array(
                [0, 1, 2].map(|_| if g.rng.chance(0.7) { g.pick(&near1) } else { g.rng.next_f32() }),
            );
            let dir = g.any_dir();
            Ray::new(cell, frac, dir)
        }
        7 => {
            let mut cell = [0i32; 3];
            let mut frac = [0f32; 3];
            for a in 0..3 {
                cell[a] = g.boundary_coord(a);
                frac[a] = g.pick(&[0.0, 0.0, -0.0, FRAC_MAX]);
            }
            let dir = g.any_dir();
            Ray::new(IVec3::from_array(cell), Vec3::from_array(frac), dir)
        }
        8 => g.outside_ray(),
        _ => {
            let cell = g.cell_near(64);
            let frac = g.random_frac();
            let dir = if g.rng.next_bool() { g.unit_dir() } else { Vec3::from_array(g.random_dir()) };
            Ray::new(cell, frac, dir)
        }
    }
}

/// `count` adversarial rays for `extent`: `adversarial_ray(extent, seed, i)` for i in
/// `0..count`. Use with every value of [`ADVERSARIAL_T_MAX`].
pub fn adversarial_rays(extent: &Extent, seed: u64, count: usize) -> Vec<Ray> {
    (0..count as u64).map(|i| adversarial_ray(extent, seed, i)).collect()
}

/// Saturates a coordinate to the i32 range (only extents within 2²³ of the i32 limits need it;
/// such a ray may then be rejected by `cast`).
fn sat_i32(x: i64) -> i32 {
    x.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

struct Gen {
    rng: Rng,
    lo: IVec3,
    hi: IVec3,
}

/// The largest f32 below the guard magnitude 1e-8.
fn below_guard() -> f32 {
    f32::from_bits(GUARD.to_bits() - 1)
}

impl Gen {
    fn pick<T: Copy>(&mut self, v: &[T]) -> T {
        v[self.rng.below_u32(v.len() as u32) as usize]
    }

    fn sign(&mut self) -> f32 {
        if self.rng.next_bool() { 1.0 } else { -1.0 }
    }

    /// An integer-origin fraction: +0.0 (1/2), −0.0 (1/4), or the smallest or largest positive
    /// subnormal (1/8 each), which are valid and flushed to +0.0 after validation (ADR 0020
    /// Verification: "±0.0 and ±subnormal components"; a negative subnormal `frac` is invalid).
    fn zero_frac(&mut self) -> f32 {
        self.pick(&[0.0, 0.0, 0.0, 0.0, -0.0, -0.0, f32::from_bits(1), f32::from_bits(0x007F_FFFF)])
    }

    /// A "special" direction component (zeros, subnormals, values around and below 1e-8).
    fn special(&mut self) -> f32 {
        let mag = self.pick(&[
            0.0,
            f32::from_bits(1),
            f32::MIN_POSITIVE,
            1.0e-30,
            1.0e-9,
            5.0e-9,
            below_guard(),
            GUARD,
        ]);
        mag * self.sign()
    }

    fn magnitude(&mut self) -> f32 {
        let m = self.pick(&[
            1.0,
            1.0,
            0.5,
            core::f32::consts::FRAC_1_SQRT_2,
            0.577_350_26,
            1.0 / 3.0,
            0.1,
            1.0 / 1024.0,
            0.0,
        ]);
        if m == 0.0 { 1.0 - self.rng.next_f32() } else { m }
    }

    fn coord(&mut self, a: usize, margin: i32) -> i32 {
        let (lo, hi) = (self.lo.to_array()[a] as i64, self.hi.to_array()[a] as i64);
        sat_i32(self.rng.range_i64(lo - margin as i64, hi + margin as i64 + 1))
    }

    fn cell_near(&mut self, margin: i32) -> IVec3 {
        IVec3::new(self.coord(0, margin), self.coord(1, margin), self.coord(2, margin))
    }

    fn random_frac(&mut self) -> Vec3 {
        Vec3::new(self.rng.next_f32(), self.rng.next_f32(), self.rng.next_f32())
    }

    fn random_dir(&mut self) -> [f32; 3] {
        [0, 1, 2].map(|_| self.rng.range_f32(-1.0, 1.0))
    }

    fn unit_dir(&mut self) -> Vec3 {
        let u = self.rng.unit_vec3();
        Vec3::new(u.x.clamp(-1.0, 1.0), u.y.clamp(-1.0, 1.0), u.z.clamp(-1.0, 1.0))
    }

    /// Axis-aligned: one component of magnitude `magnitude()`, the other two special.
    fn axis_dir(&mut self) -> Vec3 {
        let a = self.rng.below_u32(3) as usize;
        let mut d = [0f32; 3];
        for (b, x) in d.iter_mut().enumerate() {
            *x = if b == a { self.magnitude() * self.sign() } else { self.special() };
        }
        Vec3::from_array(d)
    }

    /// 45° in `n` axes (equal magnitudes, random signs); for n = 2 the third is special.
    fn diag_dir(&mut self, n: usize) -> Vec3 {
        let m = self.magnitude();
        let skip = if n == 2 { self.rng.below_u32(3) as usize } else { 3 };
        let mut d = [0f32; 3];
        for (b, x) in d.iter_mut().enumerate() {
            *x = if b == skip { self.special() } else { m * self.sign() };
        }
        Vec3::from_array(d)
    }

    fn any_dir(&mut self) -> Vec3 {
        match self.rng.below_u32(4) {
            0 => self.axis_dir(),
            1 => {
                let n = 2 + self.rng.below_u32(2) as usize;
                self.diag_dir(n)
            }
            2 => self.unit_dir(),
            _ => Vec3::from_array(self.random_dir()),
        }
    }

    fn axis_ray(&mut self, frac: [f32; 3], zero_frac: bool) -> Ray {
        let cell = self.cell_near(2);
        let frac = if zero_frac { [0, 1, 2].map(|_| self.zero_frac()) } else { frac };
        let dir = self.axis_dir();
        Ray::new(cell, Vec3::from_array(frac), dir)
    }

    /// A coordinate on a chunk or brick boundary of the extent, or just outside it.
    fn boundary_coord(&mut self, a: usize) -> i32 {
        let (lo, hi) = (self.lo.to_array()[a] as i64, self.hi.to_array()[a] as i64);
        let chunks = (hi - lo + 1) / 64;
        let c = match self.rng.below_u32(6) {
            0 => lo,
            1 => hi + 1,
            2 => lo - 1,
            3 => hi,
            4 => lo + 64 * self.rng.range_i64(0, chunks + 1),
            _ => lo + 8 * self.rng.range_i64(0, 8 * chunks + 1),
        };
        sat_i32(c)
    }

    /// Outside on 1–3 axes, up to 2²³ voxels away; aimed at a point of the extent or away.
    fn outside_ray(&mut self) -> Ray {
        let mut cell = [0i64; 3];
        let lo = self.lo.to_array().map(|x| x as i64);
        let hi = self.hi.to_array().map(|x| x as i64);
        let outside = 1 + self.rng.below_u32(7); // non-empty subset of the axes
        for a in 0..3 {
            if outside & (1 << a) != 0 {
                let dist = match self.rng.below_u32(16) {
                    0 => MAX_CELL_OUTSIDE,
                    1 => MAX_CELL_OUTSIDE - 1,
                    2 | 3 => {
                        // log-uniform in [1, 2^23]
                        let e = self.rng.range_f64(0.0, 23.0);
                        (dm::exp2(e) as i64).clamp(1, MAX_CELL_OUTSIDE)
                    }
                    k => [1, 2, 3, 7, 8, 63, 64, 65, 200, 1000, 4096, 65536][k as usize - 4],
                };
                cell[a] = if self.rng.next_bool() { lo[a] - dist } else { hi[a] + dist };
            } else {
                cell[a] = self.rng.range_i64(lo[a], hi[a] + 1);
            }
        }
        let frac = match self.rng.below_u32(3) {
            0 => [0.0; 3],
            1 => [0.5; 3],
            _ => self.random_frac().to_array(),
        };
        let o = [0, 1, 2].map(|a| cell[a] as f64 + frac[a] as f64);
        let mut d = match self.rng.below_u32(8) {
            // 45° / axis-aligned directions from far away
            0 => {
                let n = 2 + self.rng.below_u32(2) as usize;
                self.diag_dir(n).to_array().map(|x| x as f64)
            }
            1 => self.axis_dir().to_array().map(|x| x as f64),
            // away from a point of the extent
            2 => {
                let t = [0, 1, 2].map(|a| self.rng.range_i64(lo[a], hi[a] + 1) as f64 + 0.5);
                [0, 1, 2].map(|a| o[a] - t[a])
            }
            // aimed at a point of the extent
            _ => {
                let t = [0, 1, 2].map(|a| self.rng.range_i64(lo[a], hi[a] + 1) as f64 + self.rng.next_f64());
                [0, 1, 2].map(|a| t[a] - o[a])
            }
        };
        let m = d.iter().fold(0.0f64, |m, x| m.max(x.abs()));
        if m > 0.0 {
            d = d.map(|x| x / m);
        }
        let mut df = d.map(|x| x as f32);
        if self.rng.chance(0.3) {
            let a = self.rng.below_u32(3) as usize;
            df[a] = self.special();
        }
        Ray::new(
            IVec3::new(sat_i32(cell[0]), sat_i32(cell[1]), sat_i32(cell[2])),
            Vec3::from_array(frac),
            Vec3::from_array(df),
        )
    }
}

/// A pinhole camera that generates one ray per pixel (right-handed, y up; yaw 0 looks along +z,
/// positive yaw turns toward +x, positive pitch looks up; pixel (0, 0) is the top-left corner,
/// rows go down; the image's right is `fwd × up`, which is −x at yaw 0).
///
/// Pixel `(px, py)` gets the direction `fwd + u·right + v·up`, with
/// `u = ((px + 0.5)/width·2 − 1)·tan(vfov/2)·width/height`, `v = (1 − (py + 0.5)/height·2)·tan(vfov/2)`,
/// `fwd = (sin yaw·cos pitch, sin pitch, cos yaw·cos pitch)`, `right = (−cos yaw, 0, sin yaw)`,
/// `up = right × fwd`. It is normalised in f64, rounded to f32, and then, while the f32 vector's
/// squared length (summed in f64) exceeds 1, its largest component is moved one ulp toward 0;
/// so every ray has `|dir| ≤ 1` and each component lies in `[−1, 1]`. Transcendentals come from
/// `vx_core::dmath`, so the rays are bit-identical on every IEEE platform.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PinholeCamera {
    /// The voxel that contains the eye.
    pub eye_cell: IVec3,
    /// The eye's position inside `eye_cell`, each component in `[0, 1)`.
    pub eye_frac: Vec3,
    /// Yaw in radians.
    pub yaw: f64,
    /// Pitch in radians.
    pub pitch: f64,
    /// Vertical field of view in radians.
    pub vfov: f64,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
}

/// The camera's basis and half-extents of the image plane at distance 1.
struct Basis {
    fwd: [f64; 3],
    right: [f64; 3],
    up: [f64; 3],
    tan_h: f64,
    tan_v: f64,
}

impl PinholeCamera {
    fn basis(&self) -> Basis {
        let (sy, cy) = dm::sin_cos(self.yaw);
        let (sp, cp) = dm::sin_cos(self.pitch);
        let tan_v = dm::tan(self.vfov * 0.5);
        Basis {
            fwd: [sy * cp, sp, cy * cp],
            right: [-cy, 0.0, sy],
            up: [-sy * sp, cp, -cy * sp],
            tan_h: tan_v * self.width as f64 / self.height as f64,
            tan_v,
        }
    }

    fn ray_in(&self, b: &Basis, px: u32, py: u32) -> Ray {
        let u = ((px as f64 + 0.5) / self.width as f64 * 2.0 - 1.0) * b.tan_h;
        let v = (1.0 - (py as f64 + 0.5) / self.height as f64 * 2.0) * b.tan_v;
        let d = [0, 1, 2].map(|a| b.fwd[a] + b.right[a] * u + b.up[a] * v);
        let len = dm::sqrt(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
        Ray::new(self.eye_cell, self.eye_frac, within_unit(d.map(|x| x / len)))
    }

    /// The ray of pixel `(px, py)`. Panics if the pixel is outside the image.
    pub fn ray(&self, px: u32, py: u32) -> Ray {
        assert!(px < self.width && py < self.height, "pixel ({px}, {py}) outside the image");
        self.ray_in(&self.basis(), px, py)
    }

    /// Every pixel's ray, row by row from the top (`py` outer, `px` inner).
    pub fn rays(&self) -> Vec<Ray> {
        let b = self.basis();
        let mut out = Vec::with_capacity(self.width as usize * self.height as usize);
        for py in 0..self.height {
            for px in 0..self.width {
                out.push(self.ray_in(&b, px, py));
            }
        }
        out
    }
}

/// Rounds a unit f64 vector to f32 so that its squared length (summed in f64) is at most 1.
fn within_unit(d: [f64; 3]) -> Vec3 {
    let mut f = d.map(|x| x as f32);
    loop {
        let n2: f64 = f.iter().map(|&x| x as f64 * x as f64).sum();
        if n2 <= 1.0 {
            return Vec3::from_array(f);
        }
        let i = (0..3).max_by(|&i, &j| f[i].abs().total_cmp(&f[j].abs())).expect("three components");
        f[i] = f32::from_bits(f[i].to_bits() - 1); // one ulp toward 0 (|f[i]| > 0 here)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn within_unit_shrinks_only_when_needed() {
        let v = within_unit([1.0, 0.0, 0.0]);
        assert_eq!(v, Vec3::X);
        let s = 1.0 / 3f64.sqrt();
        let v = within_unit([s, s, s]);
        let n2: f64 = v.to_array().iter().map(|&x| x as f64 * x as f64).sum();
        assert!(n2 <= 1.0);
    }

    #[test]
    fn below_guard_is_guarded_and_guard_is_not() {
        assert!(below_guard().abs() < GUARD);
        assert!(GUARD.abs() >= GUARD);
    }
}
