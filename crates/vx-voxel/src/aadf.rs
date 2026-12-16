//! ADR 0020 §5: the chunk-level AADF (axis-aligned distance field), O1 default B (ADR 0008).
//!
//! For an Empty chunk c start with the box [c, c]. Repeat rounds until a round grows nothing; in
//! each round try the faces **one at a time** in the order +x, −x, +y, −y, +z, −z, each face's
//! one-chunk slab taken from the box as already grown earlier in the same round. A face grows iff
//! its slab is all Empty chunks, lies inside the extent, and leaves the face's distance from c at
//! ≤ 15. The stored distances are the face offsets from c. This is `aadf_build` of
//! `docs/research/prototypes/proto-synthesis/aadf_vs_masks/src/main.rs` (cap 15); a golden test
//! compares against a verbatim port of it.
//!
//! Slab emptiness tests use a summed-area table ([`Sat`], 3-D prefix counts over chunk
//! occupancy), O(1) per test. Grids are indexed `x + dx * (y + dy * z)`.

/// The distance cap (4-bit nibbles).
pub const AADF_CAP: i32 = 15;

/// Summed-area table over a 3-D occupancy grid: `v[X, Y, Z]` = occupied cells in
/// `[0, X) × [0, Y) × [0, Z)`.
#[derive(Clone, Debug)]
pub struct Sat {
    d: [usize; 3],
    v: Vec<u32>,
}

impl Sat {
    /// Builds the table for `occ` (length `d[0] * d[1] * d[2]`).
    pub fn new(occ: &[bool], d: [usize; 3]) -> Sat {
        assert_eq!(occ.len(), d[0] * d[1] * d[2]);
        let mut s = Sat { d, v: vec![0; (d[0] + 1) * (d[1] + 1) * (d[2] + 1)] };
        s.update(occ, [0, 0, 0]);
        s
    }

    #[inline]
    fn pi(&self, x: usize, y: usize, z: usize) -> usize {
        x + (self.d[0] + 1) * (y + (self.d[1] + 1) * z)
    }

    /// Recomputes every prefix cell that can depend on a cell at or after `from` (component-wise),
    /// i.e. exactly the cells whose box can contain a changed cell when `from` is the
    /// component-wise minimum of the changed cells. Returns the number of prefix cells written.
    pub fn update(&mut self, occ: &[bool], from: [usize; 3]) -> u64 {
        let [dx, dy, dz] = self.d;
        let mut n = 0u64;
        for z in from[2]..dz {
            for y in from[1]..dy {
                for x in from[0]..dx {
                    let o = occ[x + dx * (y + dy * z)] as u32;
                    let v = o
                        .wrapping_add(self.v[self.pi(x, y + 1, z + 1)])
                        .wrapping_add(self.v[self.pi(x + 1, y, z + 1)])
                        .wrapping_add(self.v[self.pi(x + 1, y + 1, z)])
                        .wrapping_sub(self.v[self.pi(x, y, z + 1)])
                        .wrapping_sub(self.v[self.pi(x, y + 1, z)])
                        .wrapping_sub(self.v[self.pi(x + 1, y, z)])
                        .wrapping_add(self.v[self.pi(x, y, z)]);
                    let i = self.pi(x + 1, y + 1, z + 1);
                    self.v[i] = v;
                    n += 1;
                }
            }
        }
        n
    }

    /// The number of occupied cells in the inclusive box `[l, h]` (inside the grid).
    #[inline]
    pub fn sum(&self, l: [i32; 3], h: [i32; 3]) -> u32 {
        let p = |x: i32, y: i32, z: i32| self.v[self.pi(x as usize, y as usize, z as usize)];
        let (x0, y0, z0, x1, y1, z1) = (l[0], l[1], l[2], h[0] + 1, h[1] + 1, h[2] + 1);
        p(x1, y1, z1)
            .wrapping_sub(p(x0, y1, z1))
            .wrapping_sub(p(x1, y0, z1))
            .wrapping_sub(p(x1, y1, z0))
            .wrapping_add(p(x0, y0, z1))
            .wrapping_add(p(x0, y1, z0))
            .wrapping_add(p(x1, y0, z0))
            .wrapping_sub(p(x0, y0, z0))
    }

    /// Number of prefix cells.
    pub fn cells(&self) -> usize {
        self.v.len()
    }
}

/// Sequential greedy growth for the Empty cell `c` (see the module documentation). Adds the
/// number of slab tests performed to `slab_tests`.
pub fn grow(sat: &Sat, c: [i32; 3], slab_tests: &mut u64) -> [u8; 6] {
    let dims = [sat.d[0] as i32, sat.d[1] as i32, sat.d[2] as i32];
    let (mut lo, mut hi) = (c, c);
    let mut grew = true;
    while grew {
        grew = false;
        for a in 0..3 {
            for s in 0..2 {
                let (mut l2, mut h2) = (lo, hi);
                if s == 0 {
                    if hi[a] + 1 >= dims[a] || hi[a] - c[a] >= AADF_CAP {
                        continue;
                    }
                    h2[a] += 1;
                    l2[a] = h2[a];
                } else {
                    if lo[a] - 1 < 0 || c[a] - lo[a] >= AADF_CAP {
                        continue;
                    }
                    l2[a] -= 1;
                    h2[a] = l2[a];
                }
                *slab_tests += 1;
                if sat.sum(l2, h2) == 0 {
                    if s == 0 {
                        hi[a] += 1;
                    } else {
                        lo[a] -= 1;
                    }
                    grew = true;
                }
            }
        }
    }
    [
        (hi[0] - c[0]) as u8,
        (c[0] - lo[0]) as u8,
        (hi[1] - c[1]) as u8,
        (c[1] - lo[1]) as u8,
        (hi[2] - c[2]) as u8,
        (c[2] - lo[2]) as u8,
    ]
}

/// The AADF of every cell of an occupancy grid (`[0; 6]` for occupied cells): a full build.
pub fn build_all(occ: &[bool], d: [usize; 3]) -> Vec<[u8; 6]> {
    let sat = Sat::new(occ, d);
    let mut tests = 0u64;
    let mut out = vec![[0u8; 6]; occ.len()];
    for z in 0..d[2] {
        for y in 0..d[1] {
            for x in 0..d[0] {
                let i = x + d[0] * (y + d[1] * z);
                if !occ[i] {
                    out[i] = grow(&sat, [x as i32, y as i32, z as i32], &mut tests);
                }
            }
        }
    }
    out
}

/// Whether the stored box `dist` of cell `e` contains cell `n`.
#[inline]
pub fn box_contains(e: [i32; 3], dist: [u8; 6], n: [i32; 3]) -> bool {
    (0..3).all(|a| e[a] - dist[2 * a + 1] as i32 <= n[a] && n[a] <= e[a] + dist[2 * a] as i32)
}

/// The cells to recompute after an apply (§5 upkeep), sorted by linear index:
///
/// * for a cell that became **non-empty**: exactly the cells that are Empty at the end and whose
///   stored (pre-apply) box contains it;
/// * for a cell that became **Empty**: every cell within ±15 of it (on every axis) that is Empty
///   at the end, the cell itself included.
///
/// `occ_end` is the occupancy after the apply; `stored(i)` returns the pre-apply distances of a
/// cell that was Empty before the apply (it is only called for cells Empty at both ends).
pub fn upkeep_set(
    d: [usize; 3],
    occ_end: &[bool],
    stored: impl Fn(usize) -> [u8; 6],
    became_nonempty: &[usize],
    became_empty: &[usize],
) -> Vec<usize> {
    let coords = |i: usize| [(i % d[0]) as i32, ((i / d[0]) % d[1]) as i32, (i / (d[0] * d[1])) as i32];
    let mut set = std::collections::BTreeSet::new();
    let around = |c: [i32; 3], f: &mut dyn FnMut(usize, [i32; 3])| {
        let lo = [0, 1, 2].map(|a| (c[a] - AADF_CAP).max(0));
        let hi = [0, 1, 2].map(|a| (c[a] + AADF_CAP).min(d[a] as i32 - 1));
        for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                for x in lo[0]..=hi[0] {
                    f(x as usize + d[0] * (y as usize + d[1] * z as usize), [x, y, z]);
                }
            }
        }
    };
    let became_empty_set: std::collections::BTreeSet<usize> = became_empty.iter().copied().collect();
    // Empty at both ends of the apply: only these have a stored (pre-apply) box.
    let empty_both = |i: usize| !occ_end[i] && !became_empty_set.contains(&i);
    for &n in became_nonempty {
        let nc = coords(n);
        around(nc, &mut |i, e| {
            if empty_both(i) && box_contains(e, stored(i), nc) {
                set.insert(i);
            }
        });
    }
    for &m in became_empty {
        around(coords(m), &mut |i, _| {
            if !occ_end[i] {
                set.insert(i);
            }
        });
    }
    set.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use vx_core::Rng;

    #[test]
    fn sat_sums_match_brute_force_and_incremental_update() {
        let d = [7usize, 5, 6];
        let mut rng = Rng::new(3, 0, 0);
        let mut occ: Vec<bool> = (0..d[0] * d[1] * d[2]).map(|_| rng.below_u32(4) == 0).collect();
        let mut sat = Sat::new(&occ, d);
        for round in 0..40 {
            if round > 0 {
                let mut min = [usize::MAX; 3];
                for _ in 0..1 + rng.below_u32(4) {
                    let i = rng.below_u32(occ.len() as u32) as usize;
                    occ[i] = !occ[i];
                    let c = [i % d[0], (i / d[0]) % d[1], i / (d[0] * d[1])];
                    for a in 0..3 {
                        min[a] = min[a].min(c[a]);
                    }
                }
                let n = sat.update(&occ, min);
                assert_eq!(n as usize, (d[0] - min[0]) * (d[1] - min[1]) * (d[2] - min[2]));
            }
            for _ in 0..200 {
                let mut l = [0i32; 3];
                let mut h = [0i32; 3];
                for a in 0..3 {
                    let p = rng.below_u32(d[a] as u32) as i32;
                    let q = rng.below_u32(d[a] as u32) as i32;
                    l[a] = p.min(q);
                    h[a] = p.max(q);
                }
                let mut want = 0;
                for z in l[2]..=h[2] {
                    for y in l[1]..=h[1] {
                        for x in l[0]..=h[0] {
                            want += occ[x as usize + d[0] * (y as usize + d[1] * z as usize)] as u32;
                        }
                    }
                }
                assert_eq!(sat.sum(l, h), want);
            }
        }
    }

    #[test]
    fn all_empty_grid_distances_are_capped_by_extent_and_15() {
        let d = [40usize, 3, 1];
        let occ = vec![false; d[0] * d[1] * d[2]];
        let a = build_all(&occ, d);
        assert_eq!(a[0], [15, 0, 2, 0, 0, 0]);
        assert_eq!(a[20 + 40], [15, 15, 1, 1, 0, 0]);
        assert_eq!(a[39 + 40 * 2], [0, 15, 0, 2, 0, 0]);
    }
}
