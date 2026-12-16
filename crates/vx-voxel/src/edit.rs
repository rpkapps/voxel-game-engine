//! ADR 0020 §7: edit shapes, exact integer membership, validation, AABBs, filters and `EditOp`.
//!
//! * `Sphere { center, radius }` and `Capsule { a, b, radius }` are in Q8 fixed point (1/256
//!   voxel); `Box { min, max }` is in voxels, min inclusive, max exclusive, min < max per axis.
//! * A voxel p is inside iff its centre `q = 256p + 128` satisfies the shape's test, computed in
//!   i128 (sphere `|q − c|² ≤ r²`; capsule with `u = q − a`, `w = b − a`: `u·w ≤ 0` → `|u|² ≤ r²`,
//!   `u·w ≥ |w|²` → `|q − b|² ≤ r²`, else `|u|²·|w|² − (u·w)² ≤ r²·|w|²`).
//! * Validation (in i128, when the shape is created): `0 ≤ r ≤ 2²⁸`, capsule `|b_i − a_i| ≤ 2²⁸`,
//!   box `max_i − min_i ≤ 2²⁰`, and the unclipped AABB fits in i32.
//! * Voxel AABB (inclusive): sphere `lo = ceil_div(c − r − 128, 256)`,
//!   `hi = floor_div(c + r − 128, 256)` per axis; capsule the same over min(a, b) and max(a, b);
//!   box `[min, max − 1]`. It is then clipped to the extent, and membership is evaluated only for
//!   voxels inside the clipped AABB.
//!
//! Shapes and ops can only be built through the validating constructors (their variants are
//! `#[non_exhaustive]`), so every `EditOp` that reaches an apply is valid.

use crate::extent::{Extent, VoxelBox};
use crate::key::{ChunkKey, MaterialId};
use vx_core::{I64Vec3, IVec3};

/// Largest radius in Q8 (2²⁸ = 2²⁰ voxels).
pub const MAX_RADIUS_Q8: i64 = 1 << 28;
/// Largest capsule span `|b_i − a_i|` per axis in Q8.
pub const MAX_CAPSULE_SPAN_Q8: i64 = 1 << 28;
/// Largest box size `max_i − min_i` per axis in voxels.
pub const MAX_BOX_SIZE: i64 = 1 << 20;

/// Floor division for `b > 0` (Euclidean division, which equals floor division for a positive
/// divisor). Panics if `b <= 0`.
#[inline]
pub fn floor_div(a: i64, b: i64) -> i64 {
    assert!(b > 0, "floor_div needs a positive divisor");
    a.div_euclid(b)
}

/// Ceiling division for `b > 0`. Panics if `b <= 0`. Exact for every `a` (computed in i128).
#[inline]
pub fn ceil_div(a: i64, b: i64) -> i64 {
    assert!(b > 0, "ceil_div needs a positive divisor");
    ceil_div_i128(a as i128, b as i128) as i64
}

#[inline]
fn floor_div_i128(a: i128, b: i128) -> i128 {
    a.div_euclid(b)
}

#[inline]
fn ceil_div_i128(a: i128, b: i128) -> i128 {
    -((-a).div_euclid(b))
}

/// Why a shape was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ShapeError {
    /// `r < 0`.
    NegativeRadius,
    /// `r > 2²⁸`.
    RadiusTooLarge,
    /// A capsule with `|b_i − a_i| > 2²⁸` on an axis.
    CapsuleTooLong {
        /// The axis.
        axis: usize,
    },
    /// A box with `min_i ≥ max_i` on an axis.
    EmptyBox {
        /// The axis.
        axis: usize,
    },
    /// A box with `max_i − min_i > 2²⁰` on an axis.
    BoxTooLarge {
        /// The axis.
        axis: usize,
    },
    /// The unclipped AABB does not fit in i32.
    AabbOutOfRange,
}

impl core::fmt::Display for ShapeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "invalid edit shape: {self:?}")
    }
}

impl std::error::Error for ShapeError {}

/// An edit shape (exact integer geometry, Class I). Build it with [`Shape::sphere`],
/// [`Shape::capsule`] or [`Shape::voxel_box`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// A sphere in Q8 fixed point.
    #[non_exhaustive]
    Sphere {
        /// Centre (Q8).
        center: I64Vec3,
        /// Radius (Q8).
        radius: i64,
    },
    /// A capsule (segment a–b swept by a sphere) in Q8 fixed point.
    #[non_exhaustive]
    Capsule {
        /// First end (Q8).
        a: I64Vec3,
        /// Second end (Q8).
        b: I64Vec3,
        /// Radius (Q8).
        radius: i64,
    },
    /// A voxel box, `min` inclusive and `max` exclusive.
    #[non_exhaustive]
    Box {
        /// Smallest voxel (inclusive).
        min: IVec3,
        /// One past the largest voxel.
        max: IVec3,
    },
}

#[inline]
fn arr(v: I64Vec3) -> [i128; 3] {
    [v.x as i128, v.y as i128, v.z as i128]
}

/// The i128 AABB of a Q8 interval set `[lo_q8 - r, hi_q8 + r]` per axis, or an error if it
/// leaves i32.
fn q8_aabb(lo_q8: [i128; 3], hi_q8: [i128; 3], r: i128) -> Result<VoxelBox, ShapeError> {
    let mut lo = [0i32; 3];
    let mut hi = [0i32; 3];
    for a in 0..3 {
        let l = ceil_div_i128(lo_q8[a] - r - 128, 256);
        let h = floor_div_i128(hi_q8[a] + r - 128, 256);
        let fits = |v: i128| v >= i32::MIN as i128 && v <= i32::MAX as i128;
        if !fits(l) || !fits(h) {
            return Err(ShapeError::AabbOutOfRange);
        }
        lo[a] = l as i32;
        hi[a] = h as i32;
    }
    Ok(VoxelBox { lo: IVec3::from(lo), hi: IVec3::from(hi) })
}

impl Shape {
    /// A validated sphere: `0 ≤ radius ≤ 2²⁸` and its AABB fits in i32.
    pub fn sphere(center: I64Vec3, radius: i64) -> Result<Shape, ShapeError> {
        let s = Shape::Sphere { center, radius };
        s.validate()?;
        Ok(s)
    }

    /// A validated capsule: `0 ≤ radius ≤ 2²⁸`, `|b_i − a_i| ≤ 2²⁸` and its AABB fits in i32.
    pub fn capsule(a: I64Vec3, b: I64Vec3, radius: i64) -> Result<Shape, ShapeError> {
        let s = Shape::Capsule { a, b, radius };
        s.validate()?;
        Ok(s)
    }

    /// A validated voxel box: `min < max` and `max − min ≤ 2²⁰` per axis.
    pub fn voxel_box(min: IVec3, max: IVec3) -> Result<Shape, ShapeError> {
        let s = Shape::Box { min, max };
        s.validate()?;
        Ok(s)
    }

    fn validate(&self) -> Result<(), ShapeError> {
        match *self {
            Shape::Sphere { radius, .. } | Shape::Capsule { radius, .. } => {
                if radius < 0 {
                    return Err(ShapeError::NegativeRadius);
                }
                if radius > MAX_RADIUS_Q8 {
                    return Err(ShapeError::RadiusTooLarge);
                }
                if let Shape::Capsule { a, b, .. } = *self {
                    let (a, b) = (arr(a), arr(b));
                    for axis in 0..3 {
                        if (b[axis] - a[axis]).abs() > MAX_CAPSULE_SPAN_Q8 as i128 {
                            return Err(ShapeError::CapsuleTooLong { axis });
                        }
                    }
                }
                self.aabb_checked().map(|_| ())
            }
            Shape::Box { min, max } => {
                let (lo, hi) = (min.to_array(), max.to_array());
                for axis in 0..3 {
                    if lo[axis] >= hi[axis] {
                        return Err(ShapeError::EmptyBox { axis });
                    }
                    if hi[axis] as i64 - lo[axis] as i64 > MAX_BOX_SIZE {
                        return Err(ShapeError::BoxTooLarge { axis });
                    }
                }
                Ok(())
            }
        }
    }

    fn aabb_checked(&self) -> Result<VoxelBox, ShapeError> {
        match *self {
            Shape::Sphere { center, radius } => q8_aabb(arr(center), arr(center), radius as i128),
            Shape::Capsule { a, b, radius } => {
                let (a, b) = (arr(a), arr(b));
                let lo = [0, 1, 2].map(|i| a[i].min(b[i]));
                let hi = [0, 1, 2].map(|i| a[i].max(b[i]));
                q8_aabb(lo, hi, radius as i128)
            }
            Shape::Box { min, max } => Ok(VoxelBox { lo: min, hi: max - IVec3::ONE }),
        }
    }

    /// The unclipped inclusive voxel AABB (empty, `lo > hi`, when no voxel centre can be inside).
    /// Every voxel outside it is outside the shape.
    #[inline]
    pub fn aabb(&self) -> VoxelBox {
        // Shapes are validated at construction, so this cannot fail.
        self.aabb_checked().unwrap_or(VoxelBox { lo: IVec3::ONE, hi: IVec3::ZERO })
    }

    /// Exact membership of voxel `p` (false outside the AABB).
    #[inline]
    pub fn contains(&self, p: IVec3) -> bool {
        self.aabb().contains(p) && self.contains_in_aabb(p)
    }

    /// Exact membership for a voxel known to lie inside the AABB (the i128 bounds of §7 hold
    /// only there).
    #[inline]
    pub(crate) fn contains_in_aabb(&self, p: IVec3) -> bool {
        match *self {
            Shape::Box { .. } => true,
            Shape::Sphere { center, radius } => {
                let q = q8_centre(p);
                let c = arr(center);
                let d = [q[0] - c[0], q[1] - c[1], q[2] - c[2]];
                let r = radius as i128;
                d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= r * r
            }
            Shape::Capsule { a, b, radius } => {
                let q = q8_centre(p);
                let (a, b) = (arr(a), arr(b));
                let u = [q[0] - a[0], q[1] - a[1], q[2] - a[2]];
                let w = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let r2 = radius as i128 * radius as i128;
                let uw = u[0] * w[0] + u[1] * w[1] + u[2] * w[2];
                let uu = u[0] * u[0] + u[1] * u[1] + u[2] * u[2];
                if uw <= 0 {
                    return uu <= r2;
                }
                let ww = w[0] * w[0] + w[1] * w[1] + w[2] * w[2];
                if uw >= ww {
                    let v = [q[0] - b[0], q[1] - b[1], q[2] - b[2]];
                    return v[0] * v[0] + v[1] * v[1] + v[2] * v[2] <= r2;
                }
                uu * ww - uw * uw <= r2 * ww
            }
        }
    }
}

#[inline]
fn q8_centre(p: IVec3) -> [i128; 3] {
    [256 * p.x as i128 + 128, 256 * p.y as i128 + 128, 256 * p.z as i128 + 128]
}

/// A sorted, deduplicated set of materials (0 may be included).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub struct MatSet(Vec<MaterialId>);

impl MatSet {
    /// The set of the given materials (sorted and deduplicated here).
    pub fn new(materials: impl IntoIterator<Item = MaterialId>) -> MatSet {
        let mut v: Vec<MaterialId> = materials.into_iter().collect();
        v.sort_unstable();
        v.dedup();
        MatSet(v)
    }

    /// Membership.
    #[inline]
    pub fn contains(&self, m: MaterialId) -> bool {
        self.0.binary_search(&m).is_ok()
    }

    /// The materials, sorted ascending.
    #[inline]
    pub fn as_slice(&self) -> &[MaterialId] {
        &self.0
    }
}

/// A material filter (§7).
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum MatFilter {
    /// Every material passes.
    #[default]
    Any,
    /// Only materials in the set pass.
    Only(MatSet),
    /// Materials not in the set pass.
    Except(MatSet),
}

impl MatFilter {
    /// Whether material `m` passes.
    #[inline]
    pub fn passes(&self, m: MaterialId) -> bool {
        match self {
            MatFilter::Any => true,
            MatFilter::Only(s) => s.contains(m),
            MatFilter::Except(s) => !s.contains(m),
        }
    }
}

/// Why an op was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EditOpError {
    /// `Fill` with material 0.
    FillMaterialZero,
}

impl core::fmt::Display for EditOpError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "invalid edit op: {self:?}")
    }
}

impl std::error::Error for EditOpError {}

/// One voxel edit (§7). `#[non_exhaustive]`: `ExtractFragment` and `BakeFragment` come with the
/// fragment representation (ADR 0015, M4) and are **not implemented** in M1.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EditOp {
    /// Empties every non-empty voxel inside the shape whose material passes `filter`.
    #[non_exhaustive]
    Carve {
        /// The shape.
        shape: Shape,
        /// Which materials are carved.
        filter: MatFilter,
    },
    /// Sets to `mat` every voxel inside the shape whose current material (0 included) passes
    /// `replace`. `mat` is non-zero.
    #[non_exhaustive]
    Fill {
        /// The shape.
        shape: Shape,
        /// The new material (non-zero).
        mat: MaterialId,
        /// Which current materials are replaced.
        replace: MatFilter,
    },
}

impl EditOp {
    /// A `Carve` op.
    pub fn carve(shape: Shape, filter: MatFilter) -> EditOp {
        EditOp::Carve { shape, filter }
    }

    /// A `Fill` op; `mat` must be non-zero.
    pub fn fill(shape: Shape, mat: MaterialId, replace: MatFilter) -> Result<EditOp, EditOpError> {
        if mat == 0 {
            return Err(EditOpError::FillMaterialZero);
        }
        Ok(EditOp::Fill { shape, mat, replace })
    }

    /// The op's shape.
    #[inline]
    pub fn shape(&self) -> &Shape {
        match self {
            EditOp::Carve { shape, .. } | EditOp::Fill { shape, .. } => shape,
        }
    }

    /// The unclipped inclusive voxel AABB.
    #[inline]
    pub fn aabb(&self) -> VoxelBox {
        self.shape().aabb()
    }

    /// The AABB clipped to the extent, `None` if empty.
    #[inline]
    pub fn clipped_aabb(&self, extent: &Extent) -> Option<VoxelBox> {
        let b = self.aabb();
        if b.is_empty() {
            return None;
        }
        extent.clip(&b)
    }

    /// The LOD-0 chunks that intersect the clipped AABB, in Morton order.
    pub fn touched_chunks(&self, extent: &Extent) -> Vec<ChunkKey> {
        let Some(b) = self.clipped_aabb(extent) else { return Vec::new() };
        let mut v = Vec::new();
        for z in (b.lo.z >> 6)..=(b.hi.z >> 6) {
            for y in (b.lo.y >> 6)..=(b.hi.y >> 6) {
                for x in (b.lo.x >> 6)..=(b.hi.x >> 6) {
                    v.push(ChunkKey::lod0(x, y, z));
                }
            }
        }
        v.sort_unstable();
        v
    }

    /// The work estimate (§7): the number of bricks that intersect the clipped AABB (0 when it is
    /// empty).
    pub fn work_estimate(&self, extent: &Extent) -> u64 {
        let Some(b) = self.clipped_aabb(extent) else { return 0 };
        let n = |lo: i32, hi: i32| ((hi >> 3) as i64 - (lo >> 3) as i64 + 1) as u64;
        n(b.lo.x, b.hi.x) * n(b.lo.y, b.hi.y) * n(b.lo.z, b.hi.z)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn floor_and_ceil_div_negative() {
        assert_eq!(floor_div(-1, 256), -1);
        assert_eq!(floor_div(-256, 256), -1);
        assert_eq!(floor_div(-257, 256), -2);
        assert_eq!(floor_div(255, 256), 0);
        assert_eq!(ceil_div(-1, 256), 0);
        assert_eq!(ceil_div(-255, 256), 0);
        assert_eq!(ceil_div(-256, 256), -1);
        assert_eq!(ceil_div(-257, 256), -1);
        assert_eq!(ceil_div(1, 256), 1);
        assert_eq!(ceil_div(256, 256), 1);
        assert_eq!(ceil_div(i64::MIN, 256), i64::MIN / 256);
        assert_eq!(floor_div(i64::MIN, 256), i64::MIN / 256);
        assert_eq!(ceil_div(i64::MAX, 256), i64::MAX / 256 + 1);
        for a in -1000i64..1000 {
            for b in [1i64, 3, 8, 256] {
                // Reference: truncating division corrected towards -inf / +inf.
                let t = a / b;
                let f = if a % b != 0 && a < 0 { t - 1 } else { t };
                let c = if a % b != 0 && a > 0 { t + 1 } else { t };
                assert_eq!(floor_div(a, b), f);
                assert_eq!(ceil_div(a, b), c);
                assert!(f * b <= a && a < (f + 1) * b);
                assert!((c - 1) * b < a && a <= c * b);
            }
        }
    }

    #[test]
    fn mat_set_sorted_dedup() {
        let s = MatSet::new([5, 1, 5, 0, 3]);
        assert_eq!(s.as_slice(), &[0, 1, 3, 5]);
        assert!(MatFilter::Only(s.clone()).passes(0));
        assert!(!MatFilter::Except(s).passes(3));
        assert!(MatFilter::Any.passes(0));
    }

    #[test]
    fn fill_material_zero_rejected() {
        let s = Shape::voxel_box(IVec3::ZERO, IVec3::ONE).unwrap();
        assert_eq!(EditOp::fill(s, 0, MatFilter::Any), Err(EditOpError::FillMaterialZero));
        assert!(EditOp::fill(s, 1, MatFilter::Any).is_ok());
    }
}
