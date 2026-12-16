//! [`LodPolicy`]: hand-off distances and the validated ring geometry (ADR 0020 §12, ADR 0007 §1).
//!
//! `LodPolicy` is a **presentation** parameter (ADR 0007 §1, R1): tier presets choose its values,
//! and floats are allowed. It never feeds simulation state.
//!
//! # Hand-off distance (ADR 0020 §12, 01/05's convention)
//!
//! `θ = vfov / res_y` (radians per pixel, `res_y = internal_res.1`) and `d_k = s_k / (q·θ)` with
//! `s_k = 0.025 m · 2^k`. A LOD-k voxel spans `q` pixels at `d_k`. LOD k is used from `d_k` out to
//! `d_{k+1}`, and LOD 0 also covers `[0, d_0]` (05 §4.1). [`LodPolicy::handoff_distance_m`]
//! evaluates this in `f64` in exactly that order.
//!
//! # Ring radius (ADR 0020 §12)
//!
//! `R = D + h + 1` with `D = ceil(d_{k+1} / (1.6 m · 2^k))` and `h = hysteresis_chunks`. Since
//! `d_{k+1} / (1.6 m · 2^k) = res_y / (32 · q · vfov)` for every k, `D` and `R` do not depend on
//! k. `D` is computed **exactly** from the `f32` inputs taken at their exact binary values (integer
//! arithmetic on their mantissas and exponents, [`exact_reach_chunks`]), so the ceiling has no
//! rounding error: a plain `f64` evaluation gets it wrong for some inputs (see the tests).
//!
//! # Validation
//!
//! [`LodPolicy::validate`] checks, in this order: both resolution components are non-zero;
//! `vfov` is finite and in `(0, π)`; `q` is finite and `> 0`; `window_shape` is
//! [`WindowShape::Full`] (`Annular` is rejected in M1, ADR 0020 §12); `D` and `R` are at most
//! [`MAX_RING_RADIUS`] (an overflow guard, not a budget); and the nesting condition `R ≥ 2h`,
//! i.e. `h ≤ D + 1`.

use core::fmt;

/// Edge of one LOD-0 voxel in metres (ADR 0005, ADR 0020 §1). Used only for the presentation-side
/// hand-off distance in metres; ring and window arithmetic is in integer voxels and chunks.
pub const VOXEL_M: f64 = 0.025;

/// log2 of the chunk edge in voxels: a LOD-k chunk key is `p_k >> 6` (ADR 0020 §1).
pub const CHUNK_SHIFT: u32 = 6;

/// Chunk edge in voxels at its own LOD (64; ADR 0020 §1). A LOD-k chunk spans
/// `64 · 2^k` LOD-0 voxels, i.e. `1.6 m · 2^k`.
pub const CHUNK_VOX: i32 = 1 << CHUNK_SHIFT;

/// Number of LOD levels keys can address: `lod` ranges `0..=15` (ADR 0020 §1).
pub const MAX_LEVELS: u8 = 16;

/// Upper bound on the reach `D` and the ring radius `R`, in chunks.
///
/// An overflow guard, not a budget: with `R ≤ 2^20`, `c ± R` stays inside `i32` for every chunk
/// coordinate derived from an `i32` voxel coordinate (`|c| ≤ 2^25`), and a ring's chunk count
/// `(2R + 1)^3` fits in `u64`. Real policies have `R` below 100 (README table).
pub const MAX_RING_RADIUS: u32 = 1 << 20;

/// Ring window shape (ADR 0007 §1; ADR 0020 §12).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindowShape {
    /// Every level holds its full clipmap window, so a coarser parent always exists under a finer
    /// level (05 §4.1). The only shape M1 accepts.
    Full,
    /// 05 §4.1's LOW-only option: a ring stores only its annulus and parents are not resident
    /// under finer rings. **Rejected by validation** until an ADR defines it (ADR 0020 §12).
    Annular,
}

/// The one LOD policy every consumer reads (ADR 0007 §1, ADR 0020 §12). Presentation parameters
/// only; floats are allowed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LodPolicy {
    /// Internal render resolution `(width, height)` in pixels. Only the height `res_y` enters the
    /// hand-off formula (`θ = vfov / res_y`); the width is carried for consumers.
    pub internal_res: (u32, u32),
    /// Vertical field of view in radians.
    pub vfov: f32,
    /// Pixels per voxel at hand-off (ADR 0007's `px_per_voxel_at_handoff`): a LOD-k voxel spans
    /// `q` pixels at `d_k`.
    pub q: f32,
    /// Ring window shape; M1 accepts only [`WindowShape::Full`].
    pub window_shape: WindowShape,
    /// Ring hysteresis `h` in chunks of each ring's own LOD: a ring centre moves only when the
    /// view's chunk is more than `h` chunks away (Chebyshev).
    pub hysteresis_chunks: u32,
}

/// Why a [`LodPolicy`] (or a ring configuration) was rejected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LodPolicyError {
    /// `internal_res.0` or `internal_res.1` is 0.
    ZeroResolution,
    /// `vfov` is not finite or not in `(0, π)`.
    InvalidVfov,
    /// `q` is not finite or not `> 0`.
    InvalidQ,
    /// `window_shape` is [`WindowShape::Annular`], which M1 rejects (ADR 0020 §12).
    AnnularNotSupported,
    /// `D` or `R = D + h + 1` exceeds [`MAX_RING_RADIUS`].
    RingTooLarge,
    /// `h > D + 1`, i.e. `R < 2h`: the rings would not nest (ADR 0020 §12).
    HysteresisBreaksNesting {
        /// The rejected `hysteresis_chunks`.
        hysteresis: u32,
        /// The largest accepted value, `D + 1`.
        max: u32,
    },
    /// A ring set was asked for a level count outside `1..=16`.
    InvalidLevels {
        /// The rejected level count.
        levels: u8,
    },
}

impl fmt::Display for LodPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroResolution => write!(f, "internal_res has a zero component"),
            Self::InvalidVfov => write!(f, "vfov must be finite and in (0, pi) radians"),
            Self::InvalidQ => write!(f, "q must be finite and > 0"),
            Self::AnnularNotSupported => {
                write!(f, "window_shape Annular is rejected in M1 until an ADR defines it (ADR 0020 §12)")
            }
            Self::RingTooLarge => write!(f, "ring radius exceeds MAX_RING_RADIUS ({MAX_RING_RADIUS} chunks)"),
            Self::HysteresisBreaksNesting { hysteresis, max } => write!(
                f,
                "hysteresis_chunks {hysteresis} > D + 1 = {max}: R < 2h, rings would not nest (ADR 0020 §12)"
            ),
            Self::InvalidLevels { levels } => write!(f, "level count {levels} is not in 1..={MAX_LEVELS}"),
        }
    }
}

impl std::error::Error for LodPolicyError {}

/// The ring geometry a [`LodPolicy`] implies; equal at every LOD (ADR 0020 §12).
///
/// Obtained from [`LodPolicy::validate`], which guarantees `R ≥ 2h` (nesting). Crate-internal
/// test code can build one without the nesting check (`from_parts_unchecked`) to show that the
/// check is necessary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RingGeometry {
    reach: u32,
    hysteresis: u32,
    radius: u32,
}

impl RingGeometry {
    /// Builds `R = reach + hysteresis + 1` without the nesting check (`R ≥ 2h`).
    ///
    /// Test-only: the ring tests use it to run the centre update on small geometries, including
    /// a hysteresis that validation rejects. Panics if `R` would exceed [`MAX_RING_RADIUS`].
    #[cfg(test)]
    pub(crate) fn from_parts_unchecked(reach: u32, hysteresis: u32) -> Self {
        let radius = u64::from(reach) + u64::from(hysteresis) + 1;
        assert!(radius <= u64::from(MAX_RING_RADIUS), "ring radius {radius} > MAX_RING_RADIUS");
        Self { reach, hysteresis, radius: radius as u32 }
    }

    /// `D = ceil(d_{k+1} / (1.6 m · 2^k))`: how many chunks of a ring's own LOD the outer
    /// hand-off distance spans, rounded up (exact; independent of k).
    pub const fn reach_chunks(&self) -> u32 {
        self.reach
    }

    /// `h`, the hysteresis in chunks.
    pub const fn hysteresis_chunks(&self) -> u32 {
        self.hysteresis
    }

    /// `R = D + h + 1`, the ring radius in chunks: ring k is `[c_k − R, c_k + R]^3`.
    pub const fn radius_chunks(&self) -> u32 {
        self.radius
    }

    /// `2R + 1`, the ring side in chunks and the toroidal period per axis.
    pub const fn side_chunks(&self) -> u32 {
        2 * self.radius + 1
    }

    /// The largest hysteresis for which rings nest at this reach: `D + 1`.
    pub const fn max_nesting_hysteresis(&self) -> u32 {
        self.reach + 1
    }

    /// Whether the nesting condition `R ≥ 2h` holds (ADR 0020 §12).
    pub const fn nests(&self) -> bool {
        self.radius as u64 >= 2 * self.hysteresis as u64
    }
}

impl LodPolicy {
    /// `res_y`, the internal resolution's height in pixels.
    pub const fn res_y(&self) -> u32 {
        self.internal_res.1
    }

    /// `θ = vfov / res_y`, radians per pixel, in `f64` (01/05's convention, ADR 0020 §12).
    pub fn theta(&self) -> f64 {
        f64::from(self.vfov) / f64::from(self.internal_res.1)
    }

    /// The hand-off distance `d_k = s_k / (q·θ)` in metres, `s_k = 0.025 m · 2^k`: LOD k is used
    /// from `d_k` to `d_{k+1}` (LOD 0 also on `[0, d_0]`).
    ///
    /// Evaluated in `f64` as `(0.025 · 2^k) / (q · (vfov / res_y))` with the `f32` inputs widened
    /// exactly; deterministic for a given input (IEEE basic operations only). Presentation value:
    /// ring extents do not use it (they use the exact [`RingGeometry`]).
    ///
    /// # Panics
    ///
    /// If `k > 16` (`d_16` is the outer distance of LOD 15, the coarsest key LOD).
    pub fn handoff_distance_m(&self, k: u8) -> f64 {
        assert!(k <= MAX_LEVELS, "hand-off index {k} > {MAX_LEVELS}");
        let s_k = VOXEL_M * (1u64 << k) as f64;
        s_k / (f64::from(self.q) * self.theta())
    }

    /// Checks the policy and returns its ring geometry (see the module documentation for the
    /// list of checks). `Annular` is rejected; `h ≤ D + 1` (rings nest) is enforced.
    pub fn validate(&self) -> Result<RingGeometry, LodPolicyError> {
        let geometry = self.ring_geometry_without_nesting_check()?;
        if !geometry.nests() {
            return Err(LodPolicyError::HysteresisBreaksNesting {
                hysteresis: self.hysteresis_chunks,
                max: geometry.max_nesting_hysteresis(),
            });
        }
        Ok(geometry)
    }

    /// Every check of [`LodPolicy::validate`] except the nesting condition.
    ///
    /// Crate-internal: the nesting tests use it to run the centre update with `h = D + 2`.
    pub(crate) fn ring_geometry_without_nesting_check(&self) -> Result<RingGeometry, LodPolicyError> {
        if self.internal_res.0 == 0 || self.internal_res.1 == 0 {
            return Err(LodPolicyError::ZeroResolution);
        }
        if !(self.vfov.is_finite() && self.vfov > 0.0 && self.vfov < core::f32::consts::PI) {
            return Err(LodPolicyError::InvalidVfov);
        }
        if !(self.q.is_finite() && self.q > 0.0) {
            return Err(LodPolicyError::InvalidQ);
        }
        if self.window_shape != WindowShape::Full {
            return Err(LodPolicyError::AnnularNotSupported);
        }
        let reach =
            exact_reach_chunks(self.internal_res.1, self.q, self.vfov).ok_or(LodPolicyError::RingTooLarge)?;
        let radius = u64::from(reach) + u64::from(self.hysteresis_chunks) + 1;
        if radius > u64::from(MAX_RING_RADIUS) {
            return Err(LodPolicyError::RingTooLarge);
        }
        Ok(RingGeometry { reach, hysteresis: self.hysteresis_chunks, radius: radius as u32 })
    }
}

/// Splits a positive finite `f32` into `(m, e)` with `x = m · 2^e` exactly, `1 ≤ m < 2^24`.
fn decompose_positive_f32(x: f32) -> (u64, i32) {
    debug_assert!(x.is_finite() && x > 0.0);
    let bits = x.to_bits();
    let exp_bits = ((bits >> 23) & 0xff) as i32;
    let frac = u64::from(bits & 0x7f_ffff);
    if exp_bits == 0 {
        // Subnormal: frac · 2^-149.
        (frac, -149)
    } else {
        (frac | 0x80_0000, exp_bits - 150)
    }
}

/// `D = ceil(res_y / (32 · q · vfov))`, computed exactly for the `f32` inputs taken at their
/// exact binary values; `None` if `D > MAX_RING_RADIUS`.
///
/// This is ADR 0020 §12's `ceil(d_{k+1} / (1.6 m · 2^k))`: `d_{k+1} / (1.6 m · 2^k)
/// = 0.025 m · 2^{k+1} · res_y / (q · vfov · 1.6 m · 2^k) = res_y / (32 · q · vfov)`.
///
/// The result is at least 1 (the quotient is positive).
///
/// # Panics
///
/// Unless `res_y ≥ 1` and `q` and `vfov` are positive and finite ([`LodPolicy::validate`]
/// checks these before calling).
pub fn exact_reach_chunks(res_y: u32, q: f32, vfov: f32) -> Option<u32> {
    assert!(res_y >= 1 && q.is_finite() && q > 0.0 && vfov.is_finite() && vfov > 0.0);
    let (mq, eq) = decompose_positive_f32(q);
    let (mv, ev) = decompose_positive_f32(vfov);
    // 32 · q · vfov = p · 2^e with 1 ≤ p < 2^48.
    let p = u128::from(mq) * u128::from(mv);
    let e = eq + ev + 5;
    let res = u128::from(res_y);
    let d = if e >= 0 {
        if e > 79 {
            // The denominator is ≥ 2^80 > res_y ≥ 1, so the quotient is in (0, 1).
            1
        } else {
            // p · 2^e < 2^48 · 2^79 = 2^127: no overflow. (For f32 inputs this branch always
            // yields 1: e ≥ 0 needs both operands normal, so p ≥ 2^46 > res_y. The general form
            // is kept so the function does not rely on that argument.)
            res.div_ceil(p << e)
        }
    } else {
        let s = e.unsigned_abs();
        if s > 95 {
            // The quotient is ≥ 2^96 / 2^48 = 2^48 > MAX_RING_RADIUS.
            return None;
        }
        // res_y · 2^s < 2^32 · 2^95 = 2^127: no overflow.
        (res << s).div_ceil(p)
    };
    if d > u128::from(MAX_RING_RADIUS) { None } else { Some(d as u32) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::f32::consts::FRAC_PI_3;

    fn policy(q: f32, h: u32) -> LodPolicy {
        LodPolicy {
            internal_res: (2560, 1440),
            vfov: FRAC_PI_3,
            q,
            window_shape: WindowShape::Full,
            hysteresis_chunks: h,
        }
    }

    /// ADR 0020 §12 / ADR 0007: vfov 60°, res_y 1440, q = 2 / 1 / 0.5 give
    /// d_0 = 17.2 / 34.4 / 68.8 m to 0.1 m; d_k doubles per level.
    #[test]
    fn handoff_distances_match_adr() {
        for (q, expected) in [(2.0f32, 17.2f64), (1.0, 34.4), (0.5, 68.8)] {
            let p = policy(q, 0);
            let d0 = p.handoff_distance_m(0);
            assert!((d0 - expected).abs() <= 0.05, "q={q}: d0={d0}");
            // Rounded to 0.1 m it prints exactly as the ADR states.
            assert_eq!(format!("{d0:.1}"), format!("{expected:.1}"));
            for k in 0..MAX_LEVELS {
                // Doubling is exact in binary floating point.
                assert_eq!(p.handoff_distance_m(k + 1), 2.0 * p.handoff_distance_m(k));
            }
        }
    }

    /// The README's reach and radius table: D = 22 / 43 / 86, R = D + h + 1 for h = 0..=4.
    #[test]
    fn radius_table_matches_readme() {
        let table: [(f32, u32, [u32; 5]); 3] = [
            (2.0, 22, [23, 24, 25, 26, 27]),
            (1.0, 43, [44, 45, 46, 47, 48]),
            (0.5, 86, [87, 88, 89, 90, 91]),
        ];
        for (q, reach, radii) in table {
            for (h, r) in radii.iter().enumerate() {
                let g = policy(q, h as u32).validate().unwrap();
                assert_eq!(g.reach_chunks(), reach, "q={q}");
                assert_eq!(g.radius_chunks(), *r, "q={q} h={h}");
                assert_eq!(g.side_chunks(), 2 * r + 1);
            }
            // D matches the f64 hand-off distance divided by the LOD-k chunk side at every k.
            let p = policy(q, 0);
            for k in 0..MAX_LEVELS {
                let ratio = p.handoff_distance_m(k + 1) / (1.6 * (1u64 << k) as f64);
                assert_eq!(ratio.ceil() as u32, reach, "q={q} k={k} ratio={ratio}");
            }
        }
    }

    /// Nesting: validation accepts h = D + 1 (R = 2h) and rejects h = D + 2 (R = 2h − 1).
    #[test]
    fn nesting_condition_boundary() {
        for q in [2.0f32, 1.0, 0.5, 0.37, 3.0] {
            let reach = policy(q, 0).validate().unwrap().reach_chunks();
            let ok = policy(q, reach + 1).validate().unwrap();
            assert_eq!(ok.radius_chunks(), 2 * (reach + 1));
            assert!(ok.nests());
            let err = policy(q, reach + 2).validate().unwrap_err();
            assert_eq!(
                err,
                LodPolicyError::HysteresisBreaksNesting { hysteresis: reach + 2, max: reach + 1 }
            );
            let unchecked = policy(q, reach + 2).ring_geometry_without_nesting_check().unwrap();
            assert_eq!(unchecked.radius_chunks(), 2 * (reach + 2) - 1);
            assert!(!unchecked.nests());
        }
    }

    #[test]
    fn annular_rejected() {
        let mut p = policy(1.0, 1);
        p.window_shape = WindowShape::Annular;
        assert_eq!(p.validate(), Err(LodPolicyError::AnnularNotSupported));
        assert_eq!(p.ring_geometry_without_nesting_check(), Err(LodPolicyError::AnnularNotSupported));
    }

    #[test]
    fn invalid_inputs_rejected() {
        let base = policy(1.0, 1);
        let cases: [(LodPolicy, LodPolicyError); 12] = [
            (LodPolicy { internal_res: (0, 1440), ..base }, LodPolicyError::ZeroResolution),
            (LodPolicy { internal_res: (2560, 0), ..base }, LodPolicyError::ZeroResolution),
            (LodPolicy { vfov: 0.0, ..base }, LodPolicyError::InvalidVfov),
            (LodPolicy { vfov: -0.5, ..base }, LodPolicyError::InvalidVfov),
            (LodPolicy { vfov: core::f32::consts::PI, ..base }, LodPolicyError::InvalidVfov),
            (LodPolicy { vfov: f32::NAN, ..base }, LodPolicyError::InvalidVfov),
            (LodPolicy { vfov: f32::INFINITY, ..base }, LodPolicyError::InvalidVfov),
            (LodPolicy { q: 0.0, ..base }, LodPolicyError::InvalidQ),
            (LodPolicy { q: -1.0, ..base }, LodPolicyError::InvalidQ),
            (LodPolicy { q: f32::NAN, ..base }, LodPolicyError::InvalidQ),
            (LodPolicy { q: f32::INFINITY, ..base }, LodPolicyError::InvalidQ),
            // Tiny q: the ring would be astronomically large.
            (LodPolicy { q: 1e-30, ..base }, LodPolicyError::RingTooLarge),
        ];
        for (p, e) in cases {
            assert_eq!(p.validate(), Err(e), "{p:?}");
        }
        // Huge q gives the minimum reach 1 (the quotient is in (0, 1)).
        assert_eq!(LodPolicy { q: f32::MAX, ..base }.validate().unwrap().reach_chunks(), 1);
        // A subnormal q is handled exactly (and rejected as too large).
        assert_eq!(LodPolicy { q: f32::from_bits(1), ..base }.validate(), Err(LodPolicyError::RingTooLarge));
        // h so large that R overflows the guard.
        assert_eq!(policy(1.0, u32::MAX).validate(), Err(LodPolicyError::RingTooLarge));
    }

    /// Exact ceiling against goldens computed with Python's `fractions.Fraction` (exact
    /// rationals) for random `f32` bit patterns, generated by a throwaway script
    /// (`math.ceil(Fraction(res_y) / (32 * Fraction(q) * Fraction(vfov)))`).
    #[test]
    fn exact_reach_against_python_fraction_goldens() {
        let goldens: [(u32, u32, u32, u32); 12] = [
            (404257172, 0x43d2c67e, 0x3d7d48a1, 484631),
            (9293, 0x41253edc, 0x3e6d5da4, 122),
            (1747101363, 0x447a1149, 0x3e39ad78, 301018),
            (46388, 0x42d1fe1d, 0x3caa6695, 664),
            (1446943726, 0x44cc6d8f, 0x3e28801a, 168024),
            (21797, 0x3b64f151, 0x3e7d5b79, 788074),
            (47051440, 0x454ff00a, 0x3ccef15e, 17495),
            (52234, 0x3af552c9, 0x3fb83261, 606042),
            (2022543, 0x40bb6a3d, 0x3db3f2eb, 122822),
            (65399, 0x3e511488, 0x3e6ee3a6, 42906),
            (3566066164, 0x43c3ecb5, 0x3ea1b361, 900490),
            (4811, 0x3ebdbf09, 0x3f16e046, 689),
        ];
        for (res_y, qb, vb, d) in goldens {
            assert_eq!(exact_reach_chunks(res_y, f32::from_bits(qb), f32::from_bits(vb)), Some(d), "{res_y}");
        }
    }

    /// Inputs (found with exact rationals) whose quotient is `N + 1/M` with `M ≈ 2^40`: a plain
    /// `f64` evaluation rounds the quotient to `N` and gets the ceiling wrong; the exact one does not.
    #[test]
    fn exact_reach_beats_naive_f64() {
        let cases: [(u32, u32, u32, u32); 3] = [
            (2380795886, 0x448da9f0, 0x3f634d10, 73938),
            (1511609977, 0x44dc1a70, 0x3f73fa50, 28150),
            (2017681471, 0x44ba2db0, 0x3f0bab50, 77594),
        ];
        for (res_y, qb, vb, d) in cases {
            let (q, vfov) = (f32::from_bits(qb), f32::from_bits(vb));
            let naive = (f64::from(res_y) / (32.0 * f64::from(q) * f64::from(vfov))).ceil() as u32;
            assert_eq!(naive, d - 1, "the naive f64 ceiling is one short here");
            assert_eq!(exact_reach_chunks(res_y, q, vfov), Some(d));
            // Validation uses the exact value: R = D + h + 1, and h = D + 1 is accepted.
            let p = LodPolicy {
                internal_res: (1, res_y),
                vfov,
                q,
                window_shape: WindowShape::Full,
                hysteresis_chunks: 0,
            };
            assert_eq!(p.validate().unwrap().reach_chunks(), d);
            assert_eq!(p.validate().unwrap().radius_chunks(), d + 1);
            assert!(LodPolicy { hysteresis_chunks: d + 1, ..p }.validate().is_ok());
            assert!(LodPolicy { hysteresis_chunks: d + 2, ..p }.validate().is_err());
        }
    }

    /// Exact ceiling against an independent check: `(D − 1)·den < num ≤ D·den` in exact integers,
    /// on random inputs, plus exact integer quotients.
    #[test]
    fn exact_reach_brackets_quotient() {
        let mut rng = vx_core::Rng::new(0x10d, 0, 1);
        let mut checked = 0;
        while checked < 20_000 {
            let res_y = if rng.next_bool() {
                rng.range_u64(1, 1 << 32) as u32
            } else {
                rng.range_u64(1, 4096) as u32
            };
            // Mostly q in about [4.9e-4, 4096]; some huge q (up to about 2^100) for the
            // non-negative-exponent branch.
            let q_hi = if checked % 8 == 0 { 0x7180_0000 } else { 0x4580_0000 };
            let q = f32::from_bits(rng.range_u64(0x3a00_0000, q_hi) as u32);
            let vfov = f32::from_bits(rng.range_u64(0x3c00_0000, 0x4049_0fdb) as u32);
            let Some(d) = exact_reach_chunks(res_y, q, vfov) else { continue };
            // 32·q·vfov = p·2^e; compare res_y·2^max(0,-e) against D·p·2^max(0,e).
            let (mq, eq) = decompose_positive_f32(q);
            let (mv, ev) = decompose_positive_f32(vfov);
            let p = u128::from(mq) * u128::from(mv);
            let e = eq + ev + 5;
            let (num, den) =
                if e >= 0 { (u128::from(res_y), p << e) } else { (u128::from(res_y) << (-e), p) };
            let d = u128::from(d);
            assert!((d - 1) * den < num && num <= d * den, "res_y={res_y} q={q} vfov={vfov}");
            checked += 1;
        }
        // Exact integer quotients: 1600 / (32 · 1 · 0.5) = 100 exactly, so D = 100, not 101.
        assert_eq!(exact_reach_chunks(1600, 1.0, 0.5), Some(100));
        assert_eq!(exact_reach_chunks(1601, 1.0, 0.5), Some(101));
        assert_eq!(exact_reach_chunks(16, 1.0, 0.5), Some(1));
        assert_eq!(exact_reach_chunks(1, 1.0, 0.5), Some(1));
    }

    /// The centre-of-screen alternative `θ_c = 2·tan(vfov/2) / res_y` (stated in the README,
    /// not used): ratio θ_c / θ = 1.102658 at vfov 60°, so d_0 would be 9.310% shorter.
    #[test]
    fn centre_of_screen_alternative_figures() {
        let vfov = f64::from(FRAC_PI_3);
        let ratio = 2.0 * vx_core::dmath::f64::tan(vfov / 2.0) / vfov;
        assert!((ratio - 1.102658).abs() < 5e-7, "{ratio}");
        // (q, d_0 under the alternative, D under the alternative): 20 / 39 / 78 instead of 22 / 43 / 86.
        for (q, d0_alt, alt_reach) in [(2.0f32, 15.5885f64, 20u32), (1.0, 31.1769, 39), (0.5, 62.3538, 78)] {
            let d0 = policy(q, 0).handoff_distance_m(0);
            assert!((d0 / ratio - d0_alt).abs() < 5e-5, "q={q}: {}", d0 / ratio);
            assert_eq!((2.0 * d0 / ratio / 1.6).ceil() as u32, alt_reach, "q={q}");
        }
        assert!(((1.0 / ratio - 1.0) * 100.0 + 9.310).abs() < 5e-4);
    }

    #[test]
    fn decompose_is_exact() {
        for x in [1.0f32, 0.5, 3.0, f32::MIN_POSITIVE, f32::from_bits(1), f32::MAX, FRAC_PI_3, 1440.0] {
            let (m, e) = decompose_positive_f32(x);
            assert!((1..1 << 24).contains(&m));
            // 2^e built from its bit pattern (exact; e is in -149..=104).
            let pow2 = f64::from_bits(((1023 + e) as u64) << 52);
            assert_eq!(m as f64 * pow2, f64::from(x), "{x}");
        }
    }

    #[test]
    fn error_display_is_informative() {
        let e = LodPolicyError::HysteresisBreaksNesting { hysteresis: 24, max: 23 };
        assert!(e.to_string().contains("24") && e.to_string().contains("23"));
        assert!(LodPolicyError::AnnularNotSupported.to_string().contains("Annular"));
    }
}
