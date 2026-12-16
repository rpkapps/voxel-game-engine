//! Focus points (ADR 0007 §3, ADR 0020 §12): **simulation state**.
//!
//! A focus point is a player entity, gameplay anchor, AI agent or active event. Every simulation
//! decision that used "distance to the camera" uses the distance to the nearest focus point
//! (structural priority, field activity, fragment LOD, bake priority). The render camera is never
//! an input here: nothing in this module takes a view, ring or `LodPolicy` argument.
//!
//! [`FocusSet`] keeps the points **sorted by id** (ids unique). Distances are exact squared
//! Euclidean distances in `i128` over LOD-0 voxel coordinates ([`dist2`]); they never wrap.
//! Ties for "nearest" go to the smallest id. Class I: integer-only, deterministic.

use core::fmt;
use vx_core::IVec3;

/// A simulation focus point: a stable id and a LOD-0 voxel position.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FocusPoint {
    /// Stable id; the list order key.
    pub id: u64,
    /// LOD-0 voxel position.
    pub pos: IVec3,
}

/// Exact squared Euclidean distance between two voxel positions, in `i128`.
///
/// Each axis difference is formed in `i64` (|Δ| ≤ 2^32 − 1) and squared in `i128`, so the sum
/// (< 3 · 2^64) never wraps.
pub fn dist2(a: IVec3, b: IVec3) -> i128 {
    let d = |p: i32, q: i32| {
        let v = i128::from(i64::from(p) - i64::from(q));
        v * v
    };
    d(a.x, b.x) + d(a.y, b.y) + d(a.z, b.z)
}

/// A focus-point id appeared twice in [`FocusSet::from_points`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DuplicateFocusId(pub u64);

impl fmt::Display for DuplicateFocusId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "focus point id {} appears more than once", self.0)
    }
}

impl std::error::Error for DuplicateFocusId {}

/// The focus-point list, sorted by id with unique ids. Iteration order is by id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct FocusSet {
    points: Vec<FocusPoint>,
}

impl FocusSet {
    /// An empty set.
    pub const fn new() -> Self {
        Self { points: Vec::new() }
    }

    /// Builds a set from points in any order; rejects a repeated id (reporting the smallest).
    pub fn from_points(points: impl IntoIterator<Item = FocusPoint>) -> Result<Self, DuplicateFocusId> {
        let mut points: Vec<FocusPoint> = points.into_iter().collect();
        points.sort_by_key(|p| p.id);
        if let Some(w) = points.windows(2).find(|w| w[0].id == w[1].id) {
            return Err(DuplicateFocusId(w[0].id));
        }
        Ok(Self { points })
    }

    /// Inserts a point or moves an existing one; returns the previous position if the id existed.
    pub fn upsert(&mut self, point: FocusPoint) -> Option<IVec3> {
        match self.points.binary_search_by_key(&point.id, |p| p.id) {
            Ok(i) => Some(core::mem::replace(&mut self.points[i].pos, point.pos)),
            Err(i) => {
                self.points.insert(i, point);
                None
            }
        }
    }

    /// Removes a point by id.
    pub fn remove(&mut self, id: u64) -> Option<FocusPoint> {
        let i = self.points.binary_search_by_key(&id, |p| p.id).ok()?;
        Some(self.points.remove(i))
    }

    /// The point with this id.
    pub fn get(&self, id: u64) -> Option<&FocusPoint> {
        let i = self.points.binary_search_by_key(&id, |p| p.id).ok()?;
        Some(&self.points[i])
    }

    /// The points, sorted by id.
    pub fn as_slice(&self) -> &[FocusPoint] {
        &self.points
    }

    /// Iterates the points by increasing id.
    pub fn iter(&self) -> core::slice::Iter<'_, FocusPoint> {
        self.points.iter()
    }

    /// Number of points.
    pub fn len(&self) -> usize {
        self.points.len()
    }

    /// Whether the set is empty.
    pub fn is_empty(&self) -> bool {
        self.points.is_empty()
    }

    /// The nearest focus point to `p` and its exact squared distance; ties go to the smallest
    /// id. `None` if the set is empty.
    pub fn nearest(&self, p: IVec3) -> Option<(FocusPoint, i128)> {
        let mut best: Option<(FocusPoint, i128)> = None;
        for f in &self.points {
            let d = dist2(f.pos, p);
            // Strict `<` keeps the first (smallest-id) point among equals.
            if best.is_none_or(|(_, bd)| d < bd) {
                best = Some((*f, d));
            }
        }
        best
    }
}

impl<'a> IntoIterator for &'a FocusSet {
    type Item = &'a FocusPoint;
    type IntoIter = core::slice::Iter<'a, FocusPoint>;

    fn into_iter(self) -> Self::IntoIter {
        self.points.iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vx_core::Rng;

    fn fp(id: u64, x: i32, y: i32, z: i32) -> FocusPoint {
        FocusPoint { id, pos: IVec3::new(x, y, z) }
    }

    #[test]
    fn dist2_exact_at_extreme_coordinates() {
        let lo = IVec3::splat(i32::MIN);
        let hi = IVec3::splat(i32::MAX);
        // (2^32 − 1)^2 · 3, written out independently.
        let axis: i128 = 18_446_744_065_119_617_025; // (2^32 - 1)^2
        assert_eq!(axis, (1i128 << 64) - (1i128 << 33) + 1);
        assert_eq!(dist2(lo, hi), 3 * axis);
        assert_eq!(dist2(hi, lo), 3 * axis);
        assert_eq!(dist2(lo, lo), 0);
        assert_eq!(dist2(IVec3::new(i32::MIN, 0, i32::MAX), IVec3::new(i32::MAX, 0, i32::MIN)), 2 * axis);
        assert_eq!(dist2(IVec3::new(i32::MIN, 0, 0), IVec3::ZERO), 1i128 << 62);
        // The value exceeds u64 and i64: a narrower type would have wrapped.
        assert!(3 * axis > i128::from(u64::MAX));
        // Agrees with an f64-free reference over random extreme-ish inputs (u128 arithmetic).
        let mut rng = Rng::new(0xd2, 0, 0);
        for _ in 0..100_000 {
            let a = IVec3::new(rng.next_u32() as i32, rng.next_u32() as i32, rng.next_u32() as i32);
            let b = IVec3::new(rng.next_u32() as i32, rng.next_u32() as i32, rng.next_u32() as i32);
            let r = |p: i32, q: i32| {
                let d = (i64::from(p) - i64::from(q)).unsigned_abs() as u128;
                d * d
            };
            let reference = r(a.x, b.x) + r(a.y, b.y) + r(a.z, b.z);
            assert_eq!(dist2(a, b) as u128, reference);
        }
    }

    #[test]
    fn kept_sorted_by_id_with_unique_ids() {
        let set =
            FocusSet::from_points([fp(9, 0, 0, 0), fp(2, 1, 1, 1), fp(u64::MAX, 2, 2, 2), fp(0, 3, 3, 3)])
                .unwrap();
        let ids: Vec<u64> = set.iter().map(|p| p.id).collect();
        assert_eq!(ids, vec![0, 2, 9, u64::MAX]);
        assert_eq!(
            FocusSet::from_points([fp(5, 0, 0, 0), fp(3, 0, 0, 0), fp(5, 1, 0, 0)]),
            Err(DuplicateFocusId(5))
        );

        // Random upserts and removals against a BTreeMap model.
        let mut rng = Rng::new(0xf0c, 0, 0);
        let mut set = FocusSet::new();
        let mut model = std::collections::BTreeMap::new();
        for _ in 0..20_000 {
            let id = rng.below_u64(64);
            if rng.chance(0.3) {
                assert_eq!(set.remove(id).map(|p| p.pos), model.remove(&id));
            } else {
                let pos = IVec3::new(rng.next_u32() as i32, rng.range_i32(-9, 9), rng.next_u32() as i32);
                assert_eq!(set.upsert(FocusPoint { id, pos }), model.insert(id, pos));
            }
            assert_eq!(set.len(), model.len());
            assert!(set.as_slice().windows(2).all(|w| w[0].id < w[1].id));
            assert_eq!(set.get(id).map(|p| p.pos), model.get(&id).copied());
        }
        let from_model: Vec<FocusPoint> = model.iter().map(|(&id, &pos)| FocusPoint { id, pos }).collect();
        assert_eq!(set.as_slice(), from_model.as_slice());
        assert_eq!((&set).into_iter().count(), set.len());
    }

    #[test]
    fn nearest_is_exact_with_smallest_id_ties() {
        assert_eq!(FocusSet::new().nearest(IVec3::ZERO), None);
        // Equidistant points: the smallest id wins regardless of insertion order.
        let set = FocusSet::from_points([fp(7, 10, 0, 0), fp(3, -10, 0, 0), fp(5, 0, 10, 0)]).unwrap();
        assert_eq!(set.nearest(IVec3::ZERO), Some((fp(3, -10, 0, 0), 100)));
        // Distances of about 2^65.6 (beyond u64) that differ by 2^33 - 3: compared exactly.
        let a = fp(1, i32::MIN, i32::MIN, i32::MIN);
        let b = fp(2, i32::MIN + 1, i32::MIN, i32::MIN);
        let set = FocusSet::from_points([a, b]).unwrap();
        let p = IVec3::splat(i32::MAX);
        let (best, d) = set.nearest(p).unwrap();
        assert_eq!(best.id, 2);
        assert_eq!(d, dist2(b.pos, p));
        assert_eq!(dist2(a.pos, p) - d, 2 * ((1i128 << 32) - 1) - 1);
        // Brute force against a sorted list of (distance, id).
        let mut rng = Rng::new(0xf0d, 0, 0);
        for _ in 0..2_000 {
            let n = rng.range_u64(1, 12) as usize;
            let pts: Vec<FocusPoint> = (0..n)
                .map(|i| FocusPoint {
                    id: i as u64 * 3 + rng.below_u64(3),
                    pos: IVec3::new(rng.range_i32(-4, 4), rng.range_i32(-4, 4), rng.range_i32(-4, 4)),
                })
                .collect();
            let set = FocusSet::from_points(pts.clone()).unwrap();
            let p = IVec3::new(rng.range_i32(-5, 5), rng.range_i32(-5, 5), rng.range_i32(-5, 5));
            let reference = pts.iter().map(|f| (dist2(f.pos, p), f.id)).min().unwrap();
            let (f, d) = set.nearest(p).unwrap();
            assert_eq!((d, f.id), reference);
        }
    }
}
