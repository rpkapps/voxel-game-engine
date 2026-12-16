//! ADR 0020 §11 "Skips" (steps 1–5) and "Entry into the extent": the one shared function that
//! every accelerated mode uses to move through an empty region, [`advance_to`], with its two
//! callers [`skip_box`] and [`enter`], and the canonical single step [`step1`].
//!
//! The canonical sequence is the merge of the per-axis boundary-crossing events in lexicographic
//! `(t, axis)` order (X < Y < Z), where one axis's events come in boundary order even when their
//! `t` values are equal (`cross` is monotone non-decreasing along the ray, not strictly
//! increasing). To jump to the event `(t*, a*)` of boundary `n*` on axis `a*`:
//!
//! * the new coordinate on `a*` is the voxel the boundary leads into:
//!   `n* + (step[a*] < 0 ? −1 : 0)`;
//! * on every other axis `b`, the coordinate moves by `step[b]` once for every b-boundary whose
//!   event `(cross(b, n), b)` sorts **lexicographically before** `(t*, a*)` ([`count_before`]).
//!   A floor estimate is corrected with `cross` itself, so the count is exact whatever the
//!   estimate's error;
//! * counting on `b` stops at the first b-boundary that leaves the extent: a count that reaches
//!   it means that the canonical sequence leaves the extent moving away on `b` before the event,
//!   which mode V reports as a Miss.
//!
//! Because each axis's events are sorted and different axes never compare equal, this reproduces
//! exactly the voxel that mode V reaches at that event, provided that every voxel mode V visits
//! before it is empty (the box is known to be empty, or, for entry, those voxels are outside the
//! extent and never tested).

use crate::ray::{Bounds, PreparedRay, argmin, event_before};

/// The state after an event: the voxel entered, its entry parameter and its entry face.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Advance {
    /// The voxel entered.
    pub v: [i64; 3],
    /// `t_entry` of that voxel (not canonicalised).
    pub t: f32,
    /// `2a + (step[a] < 0)` of the event's axis.
    pub face: u8,
}

/// The number of boundaries on axis `b` that the ray crosses after leaving voxel coordinate
/// `start` before it crosses the boundary that leaves the extent, i.e. the index of that leaving
/// boundary among `bound(b, start) + step[b]·k`, k = 0, 1, … . `None` if `start` is already
/// outside the extent on `b` and the ray moves away from it on `b` (a mode V Miss).
#[inline]
pub fn leave_limit(r: &PreparedRay, bounds: &Bounds, b: usize, start: i64) -> Option<u64> {
    let k = if r.step[b] > 0 { bounds.hi[b] - start } else { start - bounds.lo[b] };
    u64::try_from(k).ok()
}

/// The lexicographic count on axis `b` (ADR 0020 §11 Skips step 4).
///
/// Boundaries `n_k = bound(b, start) + step[b]·k` are examined for k = 0..=`limit`. Returns the
/// number K of them whose event `(cross(b, n_k), b)` sorts before `(t_star, a_star)`, which is in
/// `0..=limit + 1`; `limit + 1` means that boundary `n_limit` itself sorts before the event.
/// `b != a_star` is required. Exact: the estimate only decides where the correction starts.
pub fn count_before(r: &PreparedRay, b: usize, start: i64, t_star: f32, a_star: usize, limit: u64) -> u64 {
    debug_assert_ne!(b, a_star);
    let n0 = r.bound(b, start);
    let step = r.step[b];
    let before = |k: u64| {
        let c = r.cross(b, n0 + step * k as i64);
        event_before(c, b, t_star, a_star)
    };
    // Real-valued estimate: boundary k is crossed at about (r0 + step·k − frac) / g, so about
    // ceil(|g|·t* − step·(r0 − frac)) boundaries lie before t*.
    let r0 = (n0 - r.cell[b]) as f64;
    let x = (r.g[b].abs() as f64) * (t_star as f64) - (step as f64) * (r0 - r.frac[b] as f64);
    let mut k = if x.is_nan() || x <= 0.0 {
        0
    } else if x >= (limit as f64) + 1.0 {
        limit + 1
    } else {
        (x.ceil() as u64).min(limit + 1)
    };
    // Correction with `cross` itself. `before` is a true prefix (monotone in k), so after the two
    // loops `before(k − 1)` holds (or k = 0) and `before(k)` does not (or k = limit + 1).
    while k > 0 && !before(k - 1) {
        k -= 1;
    }
    while k <= limit && before(k) {
        k += 1;
    }
    k
}

/// Moves from voxel `v` to the voxel entered by the event `(t_star, a_star)` at boundary
/// `n_star` on axis `a_star` (ADR 0020 §11 Skips steps 3–5): `None` if the canonical sequence
/// leaves the extent moving away on another axis first (a Miss).
///
/// Preconditions (the callers' responsibility): every voxel that mode V would visit between `v`
/// and the event is empty or outside the extent, and `(t_star, a_star)` is that event.
pub fn advance_to(
    r: &PreparedRay,
    bounds: &Bounds,
    v: [i64; 3],
    a_star: usize,
    n_star: i64,
    t_star: f32,
) -> Option<Advance> {
    let mut out = v;
    for b in 0..3 {
        if b == a_star {
            continue;
        }
        let limit = leave_limit(r, bounds, b, v[b])?;
        let k = count_before(r, b, v[b], t_star, a_star, limit);
        if k > limit {
            return None;
        }
        out[b] = v[b] + r.step[b] * k as i64;
    }
    out[a_star] = n_star - i64::from(r.step[a_star] < 0);
    Some(Advance { v: out, t: t_star, face: r.face(a_star) })
}

/// Skips the box `[lo, hi]` (inclusive voxel bounds, known to be empty, containing `v`): ADR 0020
/// §11 Skips steps 1–5. The exit boundary on each axis is `hi + 1` (step > 0) or `lo`
/// (step < 0); the exit event is their `argmin`. `None` is a Miss (the ray leaves the extent
/// moving away on an axis other than the exit axis, possible only if the box reaches outside
/// the extent).
///
/// For a one-voxel box `[v, v]` this is exactly [`step1`].
pub fn skip_box(
    r: &PreparedRay,
    bounds: &Bounds,
    v: [i64; 3],
    lo: [i64; 3],
    hi: [i64; 3],
) -> Option<Advance> {
    debug_assert!(
        (0..3).all(|a| lo[a] <= v[a] && v[a] <= hi[a]),
        "box {lo:?}..{hi:?} does not contain {v:?}"
    );
    let n = [0, 1, 2].map(|a| if r.step[a] > 0 { hi[a] + 1 } else { lo[a] });
    let c = [r.cross(0, n[0]), r.cross(1, n[1]), r.cross(2, n[2])];
    let a = argmin(c);
    advance_to(r, bounds, v, a, n[a], c[a])
}

/// The canonical single step from voxel `v` (mode V steps 2–3).
#[inline]
pub fn step1(r: &PreparedRay, v: [i64; 3]) -> Advance {
    let c = [r.cross(0, r.bound(0, v[0])), r.cross(1, r.bound(1, v[1])), r.cross(2, r.bound(2, v[2]))];
    let a = argmin(c);
    let mut out = v;
    out[a] += r.step[a];
    Advance { v: out, t: c[a], face: r.face(a) }
}

/// The result of [`enter`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Entry {
    /// The origin voxel `cell` is inside the extent (`t_entry = 0`, face NONE).
    Inside,
    /// The first voxel of the canonical sequence inside the extent (its `t` may exceed `t_max`;
    /// the caller tests that).
    Entered(Advance),
    /// The canonical sequence never enters the extent: on some axis it starts outside moving
    /// away, or it leaves on another axis before entering.
    Miss,
}

/// Entry into the extent for an origin outside it (ADR 0020 §11): the canonical sequence's first
/// voxel inside the extent, by the same lexicographic counting.
///
/// Each axis on which `cell` is outside must move toward the extent (else Miss); its entering
/// boundary is `lo` (step > 0) or `hi + 1` (step < 0). The ray is inside after the
/// lexicographically **last** of these entering events, `(t*, a*)`. Every other axis is counted
/// up to that event with [`advance_to`], which reports a Miss if one of them leaves the extent
/// first.
pub fn enter(r: &PreparedRay, bounds: &Bounds) -> Entry {
    let v = r.cell;
    let mut last: Option<(f32, usize, i64)> = None;
    for (a, &va) in v.iter().enumerate() {
        let n = if va < bounds.lo[a] {
            if r.step[a] < 0 {
                return Entry::Miss;
            }
            bounds.lo[a]
        } else if va > bounds.hi[a] {
            if r.step[a] > 0 {
                return Entry::Miss;
            }
            bounds.hi[a] + 1
        } else {
            continue;
        };
        let t = r.cross(a, n);
        // Lexicographic maximum: axes are visited in increasing order, so (t, a) sorts after the
        // current maximum (t', a') iff t >= t'.
        if last.is_none_or(|(tl, _, _)| t >= tl) {
            last = Some((t, a, n));
        }
    }
    match last {
        None => Entry::Inside,
        Some((t, a, n)) => match advance_to(r, bounds, v, a, n, t) {
            Some(adv) => Entry::Entered(adv),
            None => Entry::Miss,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ray::Ray;
    use vx_core::{IVec3, Vec3};

    fn bounds() -> Bounds {
        Bounds { lo: [0, 0, 0], hi: [63, 63, 63] }
    }

    fn prep(cell: [i32; 3], frac: [f32; 3], dir: [f32; 3]) -> PreparedRay {
        let ray = Ray::new(IVec3::from_array(cell), Vec3::from_array(frac), Vec3::from_array(dir));
        PreparedRay::new(&ray, f32::INFINITY, &bounds()).unwrap()
    }

    #[test]
    fn count_before_equals_a_linear_scan() {
        let r = prep([3, 4, 5], [0.25, 0.5, 0.75], [0.3, -0.7, 0.2]);
        for t_star in [0.0f32, 0.5, 1.0, 3.3, 10.0, 100.0] {
            for a_star in [0usize, 2] {
                let b = 1;
                let limit = leave_limit(&r, &bounds(), b, 4).unwrap();
                let mut scan = 0u64;
                while scan <= limit
                    && event_before(r.cross(b, r.bound(b, 4) - scan as i64), b, t_star, a_star)
                {
                    scan += 1;
                }
                assert_eq!(count_before(&r, b, 4, t_star, a_star, limit), scan);
            }
        }
    }

    #[test]
    fn one_voxel_box_skip_is_step1() {
        let r = prep([10, 20, 30], [0.5, 0.5, 0.5], [1.0, 1.0, 1.0]);
        let v = [10, 20, 30];
        let s = skip_box(&r, &bounds(), v, v, v).unwrap();
        assert_eq!(s, step1(&r, v));
        assert_eq!(s.v, [11, 20, 30]);
        assert_eq!(s.face, 0);
        assert_eq!(s.t, 0.5);
    }
}
