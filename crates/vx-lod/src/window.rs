//! Simulation windows (ADR 0020 §12, ADR 0007 §4, ADR 0019 L5, ADR 0022 L31): **simulation
//! state**, a `SimProfile` value. Class I: integer-only, deterministic.
//!
//! - A [`SimWindow`] is a **column window** around each focus point over the world's whole
//!   vertical extent (05 §4.6 sizes it in columns): `y` never matters.
//! - Membership is integer and inclusive. With `Δ = p − f` in `i64`: `Square` iff
//!   `|Δx| ≤ hw` and `|Δz| ≤ hw`; `Circle` iff `Δx² + Δz² ≤ hw²` in `i128`.
//! - The default is **Square, half-width 1,920 voxels**: side 2 · 1,920 + 1 = 3,841 voxels
//!   = 96.025 m ([`DEFAULT_SIM_WINDOW_HALF_WIDTH_VOX`]). This is "the 96 m square (±48 m)" of
//!   ADR 0007 §4, ADR 0019 L5, ADR 0022 L31, ARCHITECTURE and ACCEPTANCE (05 §4.6: 96² m² ×
//!   1,600 columns/m² × 9.5–16.9 B/column gives its 140–250 MB).
//! - A LOD-0 chunk belongs to the union of windows iff one of its voxels lies in some focus
//!   point's window: clamp `f.x` into `[64·c.x, 64·c.x + 63]` and `f.z` into
//!   `[64·c.z, 64·c.z + 63]` (inclusive, not a half-open max) and test that column
//!   ([`SimWindow::chunk_intersects`]).
//! - [`SimWindow::union_chunks`] lists the union's chunks once each, sorted by key in ADR 0020
//!   §1's Morton order ([`ChunkCoord`]'s `Ord`).
//!
//! Nothing here takes a camera, view, ring or `LodPolicy` argument (ADR 0007 §3).

use crate::focus::FocusSet;
use crate::morton::ChunkCoord;
use core::ops::RangeInclusive;
use vx_core::IVec3;

/// Default simulation-window half-width in LOD-0 voxels: 1,920 (ADR 0020 §12; 05 §4.6's 96 m
/// LOW figure, ADR 0019 L5, shape per ADR 0022 L31).
pub const DEFAULT_SIM_WINDOW_HALF_WIDTH_VOX: u32 = 1_920;

/// Default simulation-window side in voxels: `2 · 1,920 + 1 = 3,841` (inclusive bounds;
/// ADR 0020 §12).
pub const DEFAULT_SIM_WINDOW_SIDE_VOX: u32 = 2 * DEFAULT_SIM_WINDOW_HALF_WIDTH_VOX + 1;

/// Edge of one LOD-0 voxel in millimetres (0.025 m, ADR 0005; ADR 0020 §1), as an exact integer.
pub const VOXEL_MM: u32 = 25;

/// Default simulation-window side in millimetres: `3,841 × 25 = 96,025` (96.025 m; ADR 0020 §12).
pub const DEFAULT_SIM_WINDOW_SIDE_MM: u32 = DEFAULT_SIM_WINDOW_SIDE_VOX * VOXEL_MM;

/// LOD-0 chunk edge in voxels (ADR 0020 §1).
const CHUNK: i64 = 64;

/// Smallest and largest LOD-0 chunk coordinate that contains an `i32` voxel.
const MIN_CHUNK: i64 = (i32::MIN >> 6) as i64;
const MAX_CHUNK: i64 = (i32::MAX >> 6) as i64;

/// The window's footprint shape in the x–z plane.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SimWindowShape {
    /// `|Δx| ≤ hw` and `|Δz| ≤ hw`. The default.
    Square,
    /// `Δx² + Δz² ≤ hw²` (in `i128`).
    Circle,
}

/// A simulation window: a column window of the given shape and half-width around each focus
/// point (ADR 0020 §12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SimWindow {
    /// Footprint shape.
    pub shape: SimWindowShape,
    /// Half-width `hw` in LOD-0 voxels; the window's side is `2·hw + 1` voxels.
    pub half_width_vox: u32,
}

impl Default for SimWindow {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl SimWindow {
    /// The default profile's window: Square, half-width 1,920 voxels (side 3,841 voxels,
    /// 96.025 m; ADR 0020 §12).
    pub const DEFAULT: Self =
        Self { shape: SimWindowShape::Square, half_width_vox: DEFAULT_SIM_WINDOW_HALF_WIDTH_VOX };

    /// The side `2·hw + 1` in voxels.
    pub const fn side_vox(&self) -> u64 {
        2 * self.half_width_vox as u64 + 1
    }

    /// The membership rule for a column offset `(Δx, Δz)` from the focus point.
    fn offset_inside(&self, dx: i64, dz: i64) -> bool {
        let hw = i64::from(self.half_width_vox);
        match self.shape {
            SimWindowShape::Square => dx.abs() <= hw && dz.abs() <= hw,
            SimWindowShape::Circle => {
                let (dx, dz, hw) = (i128::from(dx), i128::from(dz), i128::from(hw));
                dx * dx + dz * dz <= hw * hw
            }
        }
    }

    /// Whether voxel `p` lies in the window around `focus` (`y` ignored: a column window).
    pub fn contains_column(&self, focus: IVec3, p: IVec3) -> bool {
        self.offset_inside(i64::from(p.x) - i64::from(focus.x), i64::from(p.z) - i64::from(focus.z))
    }

    /// Whether LOD-0 chunk `chunk` has a voxel in the window around `focus` (`chunk.y` ignored).
    ///
    /// Clamps `focus.x` into `[64·c.x, 64·c.x + 63]` and `focus.z` into `[64·c.z, 64·c.z + 63]`
    /// (inclusive) and tests that column; the clamped column is the chunk's closest column to the
    /// focus point for both shapes, so the test is exact.
    pub fn chunk_intersects(&self, focus: IVec3, chunk: IVec3) -> bool {
        let clamp = |f: i32, c: i32| {
            let lo = CHUNK * i64::from(c);
            i64::from(f).clamp(lo, lo + CHUNK - 1)
        };
        let px = clamp(focus.x, chunk.x);
        let pz = clamp(focus.z, chunk.z);
        self.offset_inside(px - i64::from(focus.x), pz - i64::from(focus.z))
    }

    /// Whether voxel `p` lies in the union of the windows around every focus point.
    pub fn union_contains(&self, focus: &FocusSet, p: IVec3) -> bool {
        focus.iter().any(|f| self.contains_column(f.pos, p))
    }

    /// Whether LOD-0 chunk `chunk` belongs to the union of windows.
    pub fn union_contains_chunk(&self, focus: &FocusSet, chunk: IVec3) -> bool {
        focus.iter().any(|f| self.chunk_intersects(f.pos, chunk))
    }

    /// Every LOD-0 chunk of the union of windows whose chunk y lies in `y_chunks` (the world's
    /// vertical extent in chunks), once each, sorted by ADR 0020 §1's Morton order.
    ///
    /// Only chunks that contain an `i32` voxel are listed (x and z in
    /// `[i32::MIN >> 6, i32::MAX >> 6]`). Cost: O(F · (2·hw/64 + 2)² + N log N) for F focus points
    /// and N listed chunks; the caller bounds `hw` and `y_chunks`.
    pub fn union_chunks(&self, focus: &FocusSet, y_chunks: RangeInclusive<i32>) -> Vec<ChunkCoord> {
        let hw = i64::from(self.half_width_vox);
        let mut columns: Vec<(i32, i32)> = Vec::new();
        for f in focus {
            let range = |v: i32| {
                let lo = (i64::from(v) - hw).div_euclid(CHUNK).max(MIN_CHUNK);
                let hi = (i64::from(v) + hw).div_euclid(CHUNK).min(MAX_CHUNK);
                lo..=hi
            };
            for cz in range(f.pos.z) {
                for cx in range(f.pos.x) {
                    // Both are within [MIN_CHUNK, MAX_CHUNK], so they fit in i32.
                    let (cx, cz) = (cx as i32, cz as i32);
                    if self.chunk_intersects(f.pos, IVec3::new(cx, 0, cz)) {
                        columns.push((cx, cz));
                    }
                }
            }
        }
        columns.sort_unstable();
        columns.dedup();
        let mut out = Vec::with_capacity(columns.len().saturating_mul(y_chunks.clone().count()));
        for (x, z) in columns {
            for y in y_chunks.clone() {
                out.push(ChunkCoord { lod: 0, x, y, z });
            }
        }
        // Keys are unique, so an unstable sort is deterministic.
        out.sort_unstable();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::focus::FocusPoint;
    use vx_core::Rng;

    fn win(shape: SimWindowShape, hw: u32) -> SimWindow {
        SimWindow { shape, half_width_vox: hw }
    }

    /// Brute force: does any column of the chunk lie in the window?
    fn brute_chunk(w: &SimWindow, f: IVec3, c: IVec3) -> bool {
        (0..64).any(|i| (0..64).any(|j| w.contains_column(f, IVec3::new(64 * c.x + i, 0, 64 * c.z + j))))
    }

    #[test]
    fn default_constants() {
        assert_eq!(DEFAULT_SIM_WINDOW_HALF_WIDTH_VOX, 1920);
        assert_eq!(DEFAULT_SIM_WINDOW_SIDE_VOX, 3841);
        assert_eq!(DEFAULT_SIM_WINDOW_SIDE_MM, 96_025);
        assert_eq!(SimWindow::default(), SimWindow::DEFAULT);
        assert_eq!(SimWindow::DEFAULT.shape, SimWindowShape::Square);
        assert_eq!(SimWindow::DEFAULT.side_vox(), 3841);
        // The side covers 3,841 columns inclusive: -1920..=1920 around the focus.
        let w = SimWindow::DEFAULT;
        let f = IVec3::new(-7, 0, 1_000_000);
        let inside = (-2000..=2000).filter(|d| w.contains_column(f, f + IVec3::new(*d, 0, 0))).count();
        assert_eq!(inside, 3841);
        assert!(w.contains_column(f, f + IVec3::new(1920, 0, -1920)));
        assert!(!w.contains_column(f, f + IVec3::new(1921, 0, 0)));
        assert!(!w.contains_column(f, f + IVec3::new(0, 0, -1921)));
        // For every alignment of the focus within a chunk, the default window touches exactly
        // 61 x 61 chunk columns (3,841 = 60·64 + 1).
        for a in 0..64 {
            let set = FocusSet::from_points([FocusPoint { id: 0, pos: IVec3::new(a, 0, 63 - a) }]).unwrap();
            assert_eq!(w.union_chunks(&set, 0..=0).len(), 61 * 61, "alignment {a}");
        }
    }

    #[test]
    fn column_window_ignores_y() {
        let f = IVec3::new(5, 0, 5);
        for w in [win(SimWindowShape::Square, 3), win(SimWindowShape::Circle, 3)] {
            for y in [i32::MIN, -1, 0, 1, i32::MAX] {
                assert!(w.contains_column(f, IVec3::new(5, y, 5)));
                assert!(w.contains_column(f, IVec3::new(8, y, 5)));
                assert!(!w.contains_column(f, IVec3::new(9, y, 5)));
                assert!(w.chunk_intersects(f, IVec3::new(0, y, 0)));
            }
        }
    }

    #[test]
    fn membership_rules_square_and_circle() {
        let f = IVec3::new(-100, 0, -100);
        let sq = win(SimWindowShape::Square, 5);
        let ci = win(SimWindowShape::Circle, 5);
        // Corner (5, 5): in the square, out of the circle (50 > 25).
        assert!(sq.contains_column(f, f + IVec3::new(5, 0, 5)));
        assert!(!ci.contains_column(f, f + IVec3::new(5, 0, 5)));
        // (3, 4): 9 + 16 = 25 = hw², inclusive.
        assert!(ci.contains_column(f, f + IVec3::new(3, 0, -4)));
        assert!(!ci.contains_column(f, f + IVec3::new(3, 0, 5)));
        // hw = 0: only the focus column.
        for shape in [SimWindowShape::Square, SimWindowShape::Circle] {
            let w = win(shape, 0);
            assert!(w.contains_column(f, f + IVec3::new(0, 77, 0)));
            assert!(!w.contains_column(f, f + IVec3::new(1, 0, 0)));
        }
        // Exhaustive against the definition on a small grid.
        for hw in 0..12u32 {
            for dx in -14i32..=14 {
                for dz in -14i32..=14 {
                    let p = f + IVec3::new(dx, 3, dz);
                    let h = hw as i32;
                    assert_eq!(
                        win(SimWindowShape::Square, hw).contains_column(f, p),
                        dx.abs() <= h && dz.abs() <= h
                    );
                    assert_eq!(
                        win(SimWindowShape::Circle, hw).contains_column(f, p),
                        dx * dx + dz * dz <= h * h
                    );
                }
            }
        }
    }

    #[test]
    fn extreme_coordinates_and_half_widths() {
        let lo = IVec3::splat(i32::MIN);
        let hi = IVec3::splat(i32::MAX);
        let max_sq = win(SimWindowShape::Square, u32::MAX);
        let max_ci = win(SimWindowShape::Circle, u32::MAX);
        // |Δ| = 2^32 − 1 = u32::MAX on both axes: inside the square, outside the circle.
        assert!(max_sq.contains_column(lo, hi) && max_sq.contains_column(hi, lo));
        assert!(!max_ci.contains_column(lo, hi));
        assert!(max_ci.contains_column(lo, IVec3::new(i32::MAX, 0, i32::MIN)));
        assert!(!win(SimWindowShape::Square, u32::MAX - 1).contains_column(lo, hi));
        // Circle boundary at Δ = (2^31 − 1, 2^31 − 1), Δx² + Δz² = 9,223,372,028,264,841,218:
        // hw = 3,037,000,499 is the smallest hw that contains it; at 3,037,000,500, hw² exceeds
        // i64::MAX, so this needs i128.
        let p = IVec3::new(i32::MIN + i32::MAX, 0, i32::MIN + i32::MAX);
        assert!(!win(SimWindowShape::Circle, 3_037_000_498).contains_column(lo, p));
        assert!(win(SimWindowShape::Circle, 3_037_000_499).contains_column(lo, p));
        assert!(win(SimWindowShape::Circle, 3_037_000_500).contains_column(lo, p));
        // Chunk tests at the extreme chunks.
        assert!(win(SimWindowShape::Square, 0).chunk_intersects(lo, IVec3::splat(i32::MIN >> 6)));
        assert!(win(SimWindowShape::Square, 0).chunk_intersects(hi, IVec3::splat(i32::MAX >> 6)));
        // Enumeration is clamped to chunks that contain i32 voxels.
        let set = FocusSet::from_points([
            FocusPoint { id: 1, pos: IVec3::new(i32::MAX, 0, i32::MAX) },
            FocusPoint { id: 2, pos: IVec3::new(i32::MIN, 0, i32::MIN) },
        ])
        .unwrap();
        let chunks = win(SimWindowShape::Square, 100).union_chunks(&set, -1..=0);
        assert_eq!(chunks.len(), 2 * 2 * 2 * 2);
        for c in &chunks {
            assert!(
                c.x >= i32::MIN >> 6 && c.x <= i32::MAX >> 6 && c.z >= i32::MIN >> 6 && c.z <= i32::MAX >> 6
            );
        }
    }

    /// The inclusive clamp: the last voxel of a chunk counts (a half-open max would miss it).
    #[test]
    fn chunk_test_uses_inclusive_bounds() {
        for shape in [SimWindowShape::Square, SimWindowShape::Circle] {
            for hw in [0u32, 1, 10, 64, 1920] {
                let h = hw as i32;
                let w = win(shape, hw);
                // Window's lowest column is 63 + 64·c: chunk c's last column.
                for c in [-3i32, 0, 5] {
                    let f = IVec3::new(64 * c + 63 + h, 0, 64 * c + 10);
                    assert!(w.chunk_intersects(f, IVec3::new(c, 0, c)), "{shape:?} hw={hw} c={c}");
                    let f = IVec3::new(64 * c + 64 + h, 0, 64 * c + 10);
                    assert!(!w.chunk_intersects(f, IVec3::new(c, 0, c)), "{shape:?} hw={hw} c={c}");
                    // Window's highest column is chunk c's first column.
                    let f = IVec3::new(64 * c - h, 0, 64 * c + 10);
                    assert!(w.chunk_intersects(f, IVec3::new(c, 0, c)));
                    let f = IVec3::new(64 * c - h - 1, 0, 64 * c + 10);
                    assert!(!w.chunk_intersects(f, IVec3::new(c, 0, c)));
                }
            }
        }
    }

    /// Chunk membership against brute force over every column, both shapes, negative coordinates.
    #[test]
    fn chunk_membership_against_brute_force() {
        let mut rng = Rng::new(0x51d, 0, 0);
        let cases = if cfg!(debug_assertions) { 60 } else { 400 };
        for i in 0..cases {
            let shape = if i % 2 == 0 { SimWindowShape::Square } else { SimWindowShape::Circle };
            let hw = if i % 5 == 0 { rng.below_u32(4) } else { rng.below_u32(150) };
            let w = win(shape, hw);
            let f = IVec3::new(rng.range_i32(-300, 300), rng.range_i32(-9, 9), rng.range_i32(-300, 300));
            let f = if i % 7 == 0 {
                IVec3::new(i32::MIN + rng.range_i32(0, 200), 0, i32::MAX - rng.range_i32(0, 200))
            } else {
                f
            };
            let span = i64::from(hw) / 64 + 2;
            let (fcx, fcz) = (i64::from(f.x).div_euclid(64), i64::from(f.z).div_euclid(64));
            for cz in (fcz - span).max(MIN_CHUNK)..=(fcz + span).min(MAX_CHUNK) {
                for cx in (fcx - span).max(MIN_CHUNK)..=(fcx + span).min(MAX_CHUNK) {
                    let c = IVec3::new(cx as i32, rng.range_i32(-3, 3), cz as i32);
                    assert_eq!(w.chunk_intersects(f, c), brute_chunk(&w, f, c), "{w:?} f={f} c={c}");
                }
            }
        }
    }

    /// Union enumeration against brute force: once per chunk, Morton-sorted, both shapes.
    #[test]
    fn union_enumeration_against_brute_force() {
        let mut rng = Rng::new(0x51e, 0, 0);
        let cases = if cfg!(debug_assertions) { 40 } else { 300 };
        for i in 0..cases {
            let shape = if i % 2 == 0 { SimWindowShape::Square } else { SimWindowShape::Circle };
            let w = win(shape, rng.below_u32(130));
            let n = rng.range_u64(0, 5);
            let pts: Vec<FocusPoint> = (0..n)
                .map(|id| FocusPoint {
                    id: id * 10,
                    pos: IVec3::new(
                        rng.range_i32(-400, 400),
                        rng.range_i32(-50, 50),
                        rng.range_i32(-400, 400),
                    ),
                })
                .collect();
            let set = FocusSet::from_points(pts).unwrap();
            let y_lo = rng.range_i32(-3, 1);
            let y_hi = y_lo + rng.range_i32(-1, 3); // may be empty
            let got = w.union_chunks(&set, y_lo..=y_hi);
            // Strictly increasing in Morton order: sorted and unique.
            assert!(got.windows(2).all(|p| p[0] < p[1]));
            // Brute force over a region that contains every window.
            let mut expected = Vec::new();
            let reach = (400 + 130) / 64 + 3;
            for cz in -reach..=reach {
                for cx in -reach..=reach {
                    let col = IVec3::new(cx, 0, cz);
                    if set.iter().any(|f| brute_chunk(&w, f.pos, col)) {
                        for cy in y_lo..=y_hi {
                            expected.push(ChunkCoord { lod: 0, x: cx, y: cy, z: cz });
                            assert!(w.union_contains_chunk(&set, IVec3::new(cx, cy, cz)));
                        }
                    } else {
                        assert!(!w.union_contains_chunk(&set, col));
                    }
                }
            }
            expected.sort_by_key(|c| (c.lod, crate::morton::morton_interleave(c.pos())));
            assert_eq!(got, expected, "{w:?} {set:?} y={y_lo}..={y_hi}");
        }
    }

    #[test]
    fn union_contains_point() {
        let set = FocusSet::from_points([
            FocusPoint { id: 1, pos: IVec3::new(0, 0, 0) },
            FocusPoint { id: 2, pos: IVec3::new(100, 0, 0) },
        ])
        .unwrap();
        let w = win(SimWindowShape::Square, 10);
        assert!(w.union_contains(&set, IVec3::new(10, 9, 0)));
        assert!(!w.union_contains(&set, IVec3::new(11, 9, 0)));
        assert!(w.union_contains(&set, IVec3::new(90, -9, 10)));
        assert!(!w.union_contains(&FocusSet::new(), IVec3::ZERO));
        assert!(w.union_chunks(&FocusSet::new(), 0..=10).is_empty());
    }
}
