//! ADR 0020 §11: the ray, the hit record, input validation and the normative f32 arithmetic.
//!
//! ```text
//! guard(d)         = if !(d.abs() >= 1e-8) { if d >= 0.0 { 1e-8 } else { -1e-8 } } else { d }
//! inv[a]           = 1.0 / guard(dir[a])
//! step[a]          = if guard(dir[a]) > 0.0 { +1 } else { -1 }
//! cross(a, n)      = (((n - cell[a]) as f32) - frac[a]) * inv[a]   // n - cell[a] exact in i64
//! bound(a, v)      = if step[a] > 0 { v + 1 } else { v }
//! argmin(tx,ty,tz) = if tx <= ty && tx <= tz { X } else if ty <= tz { Y } else { Z }
//! ```
//!
//! Every operation is a single IEEE-754 f32 operation in exactly this order: no `mul_add`, no
//! reassociation, no reciprocal approximation. Rust never contracts `a * b + c` on its own
//! (ADR 0002 §4).

use vx_core::{IVec3, Vec3};
use vx_voxel::Extent;

/// `face` of a hit in the start voxel (ADR 0020 §11).
pub const FACE_NONE: u8 = 0xFF;

/// The guard magnitude: a direction component with `!(|d| >= GUARD)` is replaced by `±GUARD`.
pub const GUARD: f32 = 1e-8;

/// How far outside the extent `cell` may lie on each axis, in voxels: 2²³.
pub const MAX_CELL_OUTSIDE: i64 = 1 << 23;

/// The largest f32 below 1.0 (`1 - 2⁻²⁴`), the largest valid `frac` component.
pub const FRAC_MAX: f32 = 1.0 - f32::EPSILON / 2.0;

/// A ray (ADR 0020 §11). The origin is `cell + frac`; a point on the ray is
/// `origin + t * dir`, in voxels.
///
/// * every `frac` component is finite and in `[0, 1)` (`-0.0` counts as 0);
/// * every `dir` component is finite with `|d| <= 1`; `dir` need not be normalised;
/// * `cell[a]` lies in `[lo[a] - 2²³, hi[a] + 2²³]` for the extent's inclusive voxel range.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray {
    /// The voxel that contains the origin.
    pub cell: IVec3,
    /// The origin's position inside `cell`, each component in `[0, 1)`.
    pub frac: Vec3,
    /// The direction, each component in `[-1, 1]`.
    pub dir: Vec3,
}

impl Ray {
    /// A ray from its parts (no validation; `cast` validates).
    #[inline]
    pub const fn new(cell: IVec3, frac: Vec3, dir: Vec3) -> Ray {
        Ray { cell, frac, dir }
    }

    /// A ray whose origin is the f64 point `p` (split into `floor(p)` and a fraction rounded to
    /// f32; a fraction that rounds to 1.0 moves to the next cell with fraction 0). Panics if a
    /// component of `p` is not finite or `floor(p)` is outside the i32 range.
    pub fn from_point(p: [f64; 3], dir: Vec3) -> Ray {
        let mut cell = [0i32; 3];
        let mut frac = [0f32; 3];
        for a in 0..3 {
            assert!(p[a].is_finite(), "ray origin component {a} is not finite");
            let f = p[a].floor();
            assert!(f >= i32::MIN as f64 && f <= i32::MAX as f64, "ray origin out of the i32 range");
            let mut c = f as i64;
            let mut r = (p[a] - f) as f32;
            if r >= 1.0 {
                c += 1;
                r = 0.0;
            }
            cell[a] = i32::try_from(c).expect("ray origin out of the i32 range");
            frac[a] = r;
        }
        Ray { cell: IVec3::from_array(cell), frac: Vec3::from_array(frac), dir }
    }
}

/// The result of a cast that stops at a non-empty voxel.
///
/// `face = 2a + (step[a] < 0)` names the face through which the ray entered `voxel` (0 = through
/// the −x face moving +x, 1 = through the +x face moving −x, and so on for y and z), or
/// [`FACE_NONE`] for a hit in the start voxel. `t` is the entry parameter after `canon` (−0.0
/// becomes +0.0). Equality compares the bits of `t`.
#[derive(Clone, Copy, Debug)]
pub struct VoxelHit {
    /// The hit voxel (LOD 0, inside the extent).
    pub voxel: IVec3,
    /// The entry face, or [`FACE_NONE`].
    pub face: u8,
    /// The entry parameter `t_entry` after `canon`.
    pub t: f32,
}

impl PartialEq for VoxelHit {
    fn eq(&self, o: &Self) -> bool {
        self.voxel == o.voxel && self.face == o.face && self.t.to_bits() == o.t.to_bits()
    }
}

impl Eq for VoxelHit {}

/// Why `cast` rejected its input (ADR 0020 §11). Validation is by value, before any flush.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CastError {
    /// A `frac` component is NaN or infinite.
    FracNotFinite {
        /// The axis (0 = x, 1 = y, 2 = z).
        axis: u8,
    },
    /// A `frac` component is `< 0` (a negative subnormal included; −0.0 is accepted).
    FracNegative {
        /// The axis.
        axis: u8,
    },
    /// A `frac` component is `>= 1` (`frac = 1.0` is not normalised).
    FracNotBelowOne {
        /// The axis.
        axis: u8,
    },
    /// A `dir` component is NaN or infinite.
    DirNotFinite {
        /// The axis.
        axis: u8,
    },
    /// A `dir` component has `|d| > 1`.
    DirTooLarge {
        /// The axis.
        axis: u8,
    },
    /// `t_max` is NaN.
    TMaxNaN,
    /// `t_max < 0` (−0.0 is accepted as 0).
    TMaxNegative,
    /// `cell[axis]` lies outside `[lo - 2²³, hi + 2²³]`.
    CellOutOfRange {
        /// The axis.
        axis: u8,
    },
}

impl core::fmt::Display for CastError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "invalid ray query: {self:?}")
    }
}

impl std::error::Error for CastError {}

/// `guard(d)` (ADR 0020 §11): components with `!(|d| >= 1e-8)` (NaN included) become `±1e-8`
/// by the sign test `d >= 0.0`, so −0.0 maps to +1e-8.
#[inline]
#[allow(clippy::neg_cmp_op_on_partial_ord)] // the normative literal form: NaN takes the first branch
pub fn guard(d: f32) -> f32 {
    if !(d.abs() >= GUARD) { if d >= 0.0 { GUARD } else { -GUARD } } else { d }
}

/// `argmin(tx, ty, tz)` with the tie order X < Y < Z: the lexicographic minimum of `(t, axis)`.
#[inline]
pub fn argmin(t: [f32; 3]) -> usize {
    if t[0] <= t[1] && t[0] <= t[2] {
        0
    } else if t[1] <= t[2] {
        1
    } else {
        2
    }
}

/// `canon(t)`: −0.0 becomes +0.0, every other value is unchanged.
#[inline]
pub fn canon(t: f32) -> f32 {
    if t == 0.0 { 0.0 } else { t }
}

/// Whether event `(t1, a1)` sorts strictly before `(t2, a2)` in lexicographic `(t, axis)` order.
#[inline]
pub fn event_before(t1: f32, a1: usize, t2: f32, a2: usize) -> bool {
    t1 < t2 || (t1 == t2 && a1 < a2)
}

/// The extent's inclusive voxel range in i64.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    /// Smallest voxel inside the extent.
    pub lo: [i64; 3],
    /// Largest voxel inside the extent.
    pub hi: [i64; 3],
}

impl Bounds {
    /// The bounds of an extent.
    pub fn from_extent(e: &Extent) -> Bounds {
        let lo = e.min_voxel();
        let hi = e.max_voxel();
        Bounds { lo: [lo.x as i64, lo.y as i64, lo.z as i64], hi: [hi.x as i64, hi.y as i64, hi.z as i64] }
    }

    /// Whether voxel `v` lies inside.
    #[inline]
    pub fn contains(&self, v: [i64; 3]) -> bool {
        (0..3).all(|a| self.lo[a] <= v[a] && v[a] <= self.hi[a])
    }

    /// Whether `v` is outside on some axis and the ray steps away from the extent on that axis
    /// (the mode V Miss rule).
    #[inline]
    pub fn leaving(&self, r: &PreparedRay, v: [i64; 3]) -> bool {
        (0..3).any(|a| (v[a] < self.lo[a] && r.step[a] < 0) || (v[a] > self.hi[a] && r.step[a] > 0))
    }
}

/// A validated, flushed ray with its guarded direction, reciprocals and steps: what every mode,
/// the oracle and the skip functions work on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreparedRay {
    /// `cell` widened to i64.
    pub cell: [i64; 3],
    /// `frac` after flushing subnormals to +0.0.
    pub frac: [f32; 3],
    /// `dir` after flushing subnormals to +0.0.
    pub dir: [f32; 3],
    /// `guard(dir[a])`.
    pub g: [f32; 3],
    /// `1.0 / g[a]`.
    pub inv: [f32; 3],
    /// `+1` or `-1`.
    pub step: [i64; 3],
    /// `t_max` as given (validated).
    pub t_max: f32,
}

#[inline]
fn flush(x: f32) -> f32 {
    if x.is_subnormal() { 0.0 } else { x }
}

impl PreparedRay {
    /// Validates `ray` and `t_max` against `bounds` by value (ADR 0020 §11), then flushes
    /// subnormal `frac` and `dir` components to +0.0 and computes `g`, `inv` and `step`.
    ///
    /// Order of the checks: `frac` (x, y, z), `dir` (x, y, z), `t_max`, `cell` (x, y, z).
    pub fn new(ray: &Ray, t_max: f32, bounds: &Bounds) -> Result<PreparedRay, CastError> {
        let frac = ray.frac.to_array();
        let dir = ray.dir.to_array();
        let cell = [ray.cell.x as i64, ray.cell.y as i64, ray.cell.z as i64];
        for (a, &f) in frac.iter().enumerate() {
            let axis = a as u8;
            if !f.is_finite() {
                return Err(CastError::FracNotFinite { axis });
            }
            if f < 0.0 {
                return Err(CastError::FracNegative { axis });
            }
            if f >= 1.0 {
                return Err(CastError::FracNotBelowOne { axis });
            }
        }
        for (a, &d) in dir.iter().enumerate() {
            let axis = a as u8;
            if !d.is_finite() {
                return Err(CastError::DirNotFinite { axis });
            }
            if d.abs() > 1.0 {
                return Err(CastError::DirTooLarge { axis });
            }
        }
        if t_max.is_nan() {
            return Err(CastError::TMaxNaN);
        }
        if t_max < 0.0 {
            return Err(CastError::TMaxNegative);
        }
        for (a, &c) in cell.iter().enumerate() {
            if c < bounds.lo[a] - MAX_CELL_OUTSIDE || c > bounds.hi[a] + MAX_CELL_OUTSIDE {
                return Err(CastError::CellOutOfRange { axis: a as u8 });
            }
        }
        // Only after validation: flush subnormals to +0.0.
        let frac = frac.map(flush);
        let dir = dir.map(flush);
        let g = dir.map(guard);
        let inv = g.map(|g| 1.0 / g);
        let step = g.map(|g| if g > 0.0 { 1i64 } else { -1 });
        Ok(PreparedRay { cell, frac, dir, g, inv, step, t_max })
    }

    /// `cross(a, n)`: the ray parameter at which it crosses boundary `n` (the plane `x_a = n`)
    /// on axis `a`. `n - cell[a]` is computed exactly in i64 and must be below 2²⁴ in magnitude,
    /// so that its conversion to f32 is exact (ADR 0020 §11; asserted in debug builds).
    #[inline]
    pub fn cross(&self, a: usize, n: i64) -> f32 {
        let k = n - self.cell[a];
        debug_assert!(k.abs() < 1 << 24, "n - cell = {k} is not exact in f32");
        let t = ((k as f32) - self.frac[a]) * self.inv[a];
        debug_assert!(t.is_finite());
        t
    }

    /// `bound(a, v)`: the boundary through which the ray leaves voxel coordinate `v` on axis `a`.
    #[inline]
    pub fn bound(&self, a: usize, v: i64) -> i64 {
        if self.step[a] > 0 { v + 1 } else { v }
    }

    /// `face = 2a + (step[a] < 0)`: the face through which a step on axis `a` enters a voxel.
    #[inline]
    pub fn face(&self, a: usize) -> u8 {
        (2 * a) as u8 + u8::from(self.step[a] < 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_literal_cases() {
        assert_eq!(guard(0.0).to_bits(), GUARD.to_bits());
        assert_eq!(guard(-0.0).to_bits(), GUARD.to_bits());
        assert_eq!(guard(f32::from_bits(1)).to_bits(), GUARD.to_bits());
        assert_eq!(guard(-f32::from_bits(1)).to_bits(), (-GUARD).to_bits());
        assert_eq!(guard(GUARD), GUARD);
        assert_eq!(guard(-GUARD), -GUARD);
        let below = f32::from_bits(GUARD.to_bits() - 1);
        assert_eq!(guard(below), GUARD);
        assert_eq!(guard(-below), -GUARD);
        assert_eq!(guard(0.5), 0.5);
        assert_eq!(guard(-1.0), -1.0);
        // Not reachable through `cast` (NaN is rejected), but the literal rule gives −1e-8:
        // `!(NaN >= 1e-8)` holds and `NaN >= 0.0` does not.
        assert_eq!(guard(f32::NAN), -GUARD);
    }

    #[test]
    fn argmin_tie_order_is_x_then_y_then_z() {
        assert_eq!(argmin([1.0, 1.0, 1.0]), 0);
        assert_eq!(argmin([2.0, 1.0, 1.0]), 1);
        assert_eq!(argmin([1.0, 2.0, 1.0]), 0);
        assert_eq!(argmin([2.0, 2.0, 1.0]), 2);
        assert_eq!(argmin([0.0, -0.0, 0.0]), 0);
        assert_eq!(argmin([3.0, 2.0, 2.0]), 1);
        // argmin is the lexicographic minimum of (t, axis) on all orderings of a few values.
        let vals = [-1.0f32, -0.0, 0.0, 0.5, 1.0];
        for &x in &vals {
            for &y in &vals {
                for &z in &vals {
                    let t = [x, y, z];
                    let lex = (0..3)
                        .min_by(|&i, &j| {
                            if event_before(t[i], i, t[j], j) {
                                core::cmp::Ordering::Less
                            } else if event_before(t[j], j, t[i], i) {
                                core::cmp::Ordering::Greater
                            } else {
                                core::cmp::Ordering::Equal
                            }
                        })
                        .unwrap();
                    assert_eq!(argmin(t), lex, "{t:?}");
                }
            }
        }
    }

    #[test]
    fn canon_maps_negative_zero_only() {
        assert_eq!(canon(-0.0).to_bits(), 0);
        assert_eq!(canon(0.0).to_bits(), 0);
        assert_eq!(canon(1.5), 1.5);
        assert_eq!(canon(-2.0), -2.0);
    }

    #[test]
    fn frac_max_is_the_largest_f32_below_one() {
        assert_eq!(f32::from_bits(FRAC_MAX.to_bits() + 1), 1.0);
        assert_eq!(FRAC_MAX, 0.99999994);
    }

    #[test]
    fn from_point_splits_and_normalises() {
        let r = Ray::from_point([1.5, -0.25, 3.0], Vec3::X);
        assert_eq!(r.cell, IVec3::new(1, -1, 3));
        assert_eq!(r.frac, Vec3::new(0.5, 0.75, 0.0));
        // 1 - 2^-30 rounds to 1.0 in f32: the next cell with fraction 0.
        let r = Ray::from_point([5.0 - 2f64.powi(-30), 0.0, 0.0], Vec3::X);
        assert_eq!(r.cell.x, 5);
        assert_eq!(r.frac.x, 0.0);
    }
}
