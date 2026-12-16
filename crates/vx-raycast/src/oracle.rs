//! The guarded f64 oracle of ADR 0020 §11 (c-eng E4), the reference for mode V's float
//! decisions.
//!
//! It traces the **guarded** ray: `frac` and `dir` as `cast` holds them after validation and
//! flushing, `g[a] = guard(dir[a])` widened to f64, step, start voxel, extent and Miss rules as in
//! mode V, and crossings `((n − cell[a]) as f64 − frac[a] as f64) / g[a]`.
//!
//! Decisions and ties, with ε(t) = 2⁻²⁰·max(|t|, 1):
//!
//! * every step's `argmin` is a decision, an oracle tie when the two smallest candidate
//!   crossings differ by at most ε(t), t the smaller of the two;
//! * every `t_entry ≤ t_max` test with a finite `t_max > 0` is a decision, an oracle tie when
//!   |t_entry − t_max| ≤ ε(t_entry). The oracle makes this test at every voxel it visits
//!   (mode V's Miss rule "as soon as t_entry > t_max" applies at every voxel).
//!
//! A ray is tied if any decision up to and including the one at which the oracle stops (hit or
//! Miss) is tied. Mode V may differ from the oracle in voxel, face, or hit versus Miss only on
//! tied rays.

use crate::canonical::{Occupancy, ivec, occupancy};
use crate::ray::{Bounds, CastError, FACE_NONE, PreparedRay, Ray};
use vx_core::IVec3;
use vx_voxel::VoxelGridView;

/// The relative tie threshold 2⁻²⁰.
pub const ORACLE_EPS: f64 = 1.0 / (1u64 << 20) as f64;

/// The oracle's result.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OracleOutcome {
    /// The hit voxel and face (`FACE_NONE` in the start voxel), `None` for a Miss.
    pub hit: Option<(IVec3, u8)>,
    /// `t_entry` of the voxel at which the oracle stopped, in f64.
    pub t: f64,
    /// Whether any decision up to and including the stopping one was an oracle tie.
    pub tied: bool,
    /// Voxels visited (as mode V's `outer`).
    pub steps: u64,
}

/// ε(t) = 2⁻²⁰·max(|t|, 1).
#[inline]
pub fn tie_eps(t: f64) -> f64 {
    ORACLE_EPS * t.abs().max(1.0)
}

/// Runs the oracle on a validated, flushed ray (the result of [`PreparedRay::new`]).
pub fn oracle_prepared<V: VoxelGridView + ?Sized>(
    view: &V,
    r: &PreparedRay,
    bounds: &Bounds,
) -> OracleOutcome {
    let g = r.g.map(|x| x as f64);
    let frac = r.frac.map(|x| x as f64);
    let cross = |a: usize, n: i64| ((n - r.cell[a]) as f64 - frac[a]) / g[a];
    let t_max = r.t_max as f64;
    let t_max_decides = r.t_max.is_finite() && r.t_max > 0.0;
    let mut v = r.cell;
    let mut t = 0.0f64;
    let mut face = FACE_NONE;
    let mut tied = false;
    let mut steps = 0u64;
    loop {
        steps += 1;
        if t_max_decides && (t - t_max).abs() <= tie_eps(t) {
            tied = true;
        }
        if t > t_max {
            return OracleOutcome { hit: None, t, tied, steps };
        }
        if bounds.contains(v) {
            match occupancy(view, ivec(v)) {
                Occupancy::Solid => return OracleOutcome { hit: Some((ivec(v), face)), t, tied, steps },
                Occupancy::NotResident => return OracleOutcome { hit: None, t, tied, steps },
                Occupancy::Empty => {}
            }
        }
        if bounds.leaving(r, v) {
            return OracleOutcome { hit: None, t, tied, steps };
        }
        let c = [0, 1, 2].map(|a| cross(a, r.bound(a, v[a])));
        let mut s = c;
        s.sort_by(f64::total_cmp);
        if s[1] - s[0] <= tie_eps(s[0]) {
            tied = true;
        }
        let a = if c[0] <= c[1] && c[0] <= c[2] {
            0
        } else if c[1] <= c[2] {
            1
        } else {
            2
        };
        t = c[a];
        v[a] += r.step[a];
        face = r.face(a);
    }
}

/// Validates `ray` and `t_max` exactly as `cast` does, then runs the oracle.
pub fn oracle<V: VoxelGridView + ?Sized>(
    view: &V,
    ray: &Ray,
    t_max: f32,
) -> Result<OracleOutcome, CastError> {
    let bounds = Bounds::from_extent(&view.extent());
    let r = PreparedRay::new(ray, t_max, &bounds)?;
    Ok(oracle_prepared(view, &r, &bounds))
}
