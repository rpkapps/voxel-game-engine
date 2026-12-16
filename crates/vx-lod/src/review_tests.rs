//! Independent-review tests (AGENTS.md rule 8) for the policy, focus, window and Morton modules,
//! written by the reviewer to break the implementation where the original tests did not reach:
//! `exact_reach_chunks` over the whole positive `f32` range (subnormals, the shift-overflow guard
//! and `None` results, which the original bracket test skipped), the `MAX_RING_RADIUS` edge,
//! exact inclusive window boundaries at chunk corners, the default-size Circle window, ties at
//! extreme distances, and Morton goldens written out by hand.

use crate::focus::{FocusPoint, FocusSet, dist2};
use crate::morton::{ChunkCoord, morton_interleave};
use crate::policy::{LodPolicy, LodPolicyError, MAX_RING_RADIUS, WindowShape, exact_reach_chunks};
use crate::window::{SimWindow, SimWindowShape};
use std::collections::BTreeSet;
use vx_core::{IVec3, Rng};

/// Independent reference for `exact_reach_chunks`: `32·q·vfov` is formed in `f64`, where it is
/// exact (two significands of at most 24 bits multiply into at most 48 bits, and the magnitude,
/// 2^-293 to 2^135, lies in `f64`'s normal range; `mul_add` confirms it), then split from its own
/// `f64` bit pattern into `m · 2^e` with a 53-bit `m`. This route shares nothing with the
/// implementation's per-`f32` split or its thresholds.
fn reference_reach(res_y: u32, q: f32, vfov: f32) -> Option<u32> {
    let (q64, v64) = (f64::from(q), f64::from(vfov));
    let prod = q64 * v64;
    assert_eq!(q64.mul_add(v64, -prod), 0.0, "q·vfov is not exact in f64");
    let den = 32.0 * prod;
    let bits = den.to_bits();
    let biased = ((bits >> 52) & 0x7ff) as i64;
    assert!(biased != 0 && biased != 0x7ff, "den must be a normal f64");
    let m = u128::from((bits & ((1u64 << 52) - 1)) | (1u64 << 52));
    let e = biased - 1075; // den = m · 2^e
    let d = if e >= 0 {
        // den ≥ m ≥ 2^52 > res_y: the quotient lies in (0, 1).
        1
    } else {
        let s = u32::try_from(-e).unwrap();
        if s >= 75 {
            // res_y · 2^s ≥ 2^75 and m < 2^53: the quotient exceeds 2^22 > MAX_RING_RADIUS.
            return None;
        }
        let num = u128::from(res_y) << s; // < 2^107
        let d = num.div_ceil(m);
        assert!((d - 1) * m < num && num <= d * m);
        d
    };
    if d <= u128::from(MAX_RING_RADIUS) { Some(u32::try_from(d).unwrap()) } else { None }
}

/// The binary exponent `e` of a positive finite `f32` written as `m · 2^e` with an integer
/// `m < 2^24` (the split the implementation uses; here only to count the overflow zone).
fn f32_exponent(x: f32) -> i32 {
    let biased = ((x.to_bits() >> 23) & 0xff) as i32;
    if biased == 0 { -149 } else { biased - 150 }
}

/// `exact_reach_chunks` equals the independent reference on 200,000 draws in four modes:
/// any positive finite `q` and any `vfov` in (0, π) including subnormals; realistic values;
/// near-integer quotients (q from a target D, then ±3 ulps); and small `q·vfov` around 2^-100.
/// The last mode reaches the implementation's shift `res_y << s` with `s` in 96..=127 and
/// `res_y ≥ 2^(128 − s)`, where only its `s > 95` guard prevents a silent `u128` overflow (a
/// weaker guard turns some of these into `Some(0)`). `None` results are checked too.
#[test]
fn exact_reach_matches_independent_f64_reference() {
    let mut rng = Rng::new(0x2e71e, 0, 0);
    let (mut none, mut one, mut many, mut overflow_zone) = (0u32, 0u32, 0u32, 0u32);
    let vfov_bits_max = core::f32::consts::PI.to_bits() - 1;
    let mut i = 0u32;
    while i < 200_000 {
        let mode = i % 4;
        let res_y = match mode {
            1 => rng.range_u64(1, 16_385) as u32,
            _ => rng.range_u64(1, 1 << 32) as u32,
        };
        let (q, vfov) = match mode {
            0 => (
                f32::from_bits(rng.range_u64(1, 0x7f80_0000) as u32),
                f32::from_bits(rng.range_u64(1, u64::from(vfov_bits_max) + 1) as u32),
            ),
            1 => (
                f32::from_bits(rng.range_u64(0x3a80_0000, 0x4580_0000) as u32),
                f32::from_bits(rng.range_u64(0x3c23_d70a, u64::from(vfov_bits_max) + 1) as u32),
            ),
            2 => {
                let vfov = f32::from_bits(rng.range_u64(0x3c00_0000, u64::from(vfov_bits_max) + 1) as u32);
                let target = rng.range_u64(1, u64::from(MAX_RING_RADIUS) + 2) as f64;
                let q0 = (f64::from(res_y) / (32.0 * f64::from(vfov) * target)) as f32;
                let delta = rng.range_i32(-3, 4);
                let qb = i64::from(q0.to_bits()) + i64::from(delta);
                let q = f32::from_bits(u32::try_from(qb.max(1)).unwrap());
                if !(q.is_finite() && q > 0.0) {
                    continue;
                }
                (q, vfov)
            }
            _ => (
                f32::from_bits(rng.range_u64(0x2000_0000, 0x3800_0000) as u32),
                f32::from_bits(rng.range_u64(0x2000_0000, 0x3800_0000) as u32),
            ),
        };
        let got = exact_reach_chunks(res_y, q, vfov);
        assert_eq!(
            got,
            reference_reach(res_y, q, vfov),
            "res_y={res_y} q={q:e} ({:#x}) vfov={vfov:e}",
            q.to_bits()
        );
        match got {
            None => none += 1,
            Some(1) => one += 1,
            Some(_) => many += 1,
        }
        let s = -(f32_exponent(q) + f32_exponent(vfov) + 5);
        if (96..=127).contains(&s) && u128::from(res_y) >= 1u128 << (128 - s) {
            overflow_zone += 1;
        }
        i += 1;
    }
    // The draws are not vacuous: every outcome and the overflow zone occur many times.
    assert!(none > 20_000 && one > 5_000 && many > 50_000, "{none} {one} {many}");
    assert!(overflow_zone > 5_000, "{overflow_zone}");
}

/// The `MAX_RING_RADIUS` edge of `exact_reach_chunks` and of validation, with exact integer
/// quotients (q = 1, vfov = 0.5: `D = ceil(res_y / 16)`).
#[test]
fn reach_and_radius_guards_at_their_exact_edges() {
    let max = MAX_RING_RADIUS;
    assert_eq!(exact_reach_chunks(16 * max, 1.0, 0.5), Some(max));
    assert_eq!(exact_reach_chunks(16 * max + 1, 1.0, 0.5), None);
    assert_eq!(exact_reach_chunks(16 * (max - 1), 1.0, 0.5), Some(max - 1));
    let policy = |res_y: u32, h: u32| LodPolicy {
        internal_res: (1, res_y),
        vfov: 0.5,
        q: 1.0,
        window_shape: WindowShape::Full,
        hysteresis_chunks: h,
    };
    // R = D + h + 1 = 2^20 accepted; R = 2^20 + 1 rejected, reached once through h = 1 and once
    // with h = 0 and D = 2^20 (which `exact_reach_chunks` itself still accepts).
    assert_eq!(policy(16 * (max - 1), 0).validate().unwrap().radius_chunks(), max);
    assert_eq!(policy(16 * (max - 2), 1).validate().unwrap().radius_chunks(), max);
    assert_eq!(policy(16 * (max - 1), 1).validate(), Err(LodPolicyError::RingTooLarge));
    assert_eq!(policy(16 * max, 0).validate(), Err(LodPolicyError::RingTooLarge));
    // Exact quotient 100: D = 100 (not 101); nesting bound h = 101 accepted, 102 rejected.
    let g = policy(1600, 101).validate().unwrap();
    assert_eq!((g.reach_chunks(), g.radius_chunks()), (100, 202));
    assert_eq!(
        policy(1600, 102).validate(),
        Err(LodPolicyError::HysteresisBreaksNesting { hysteresis: 102, max: 101 })
    );
    // One row more makes the quotient 100.0625: D = 101.
    assert_eq!(policy(1601, 0).validate().unwrap().reach_chunks(), 101);
    // The non-negative-exponent guard (`e > 79`): with power-of-two q = 2^k and vfov ∈ {1, 2},
    // the implementation's `p = 2^46` and `e = k − 18` or `k − 17`, so `p << e` would wrap to 0
    // in `u128` for e ≥ 82 (k ≥ 99) without the guard. The quotient is below 1 for every k here.
    for k in 40..=127u32 {
        let q = f32::from_bits((k + 127) << 23);
        assert_eq!(f64::from(q), 2f64.powi(i32::try_from(k).unwrap()));
        for vfov in [1.0f32, 2.0] {
            assert_eq!(exact_reach_chunks(u32::MAX, q, vfov), Some(1), "q=2^{k} vfov={vfov}");
            assert_eq!(exact_reach_chunks(u32::MAX, q, vfov), reference_reach(u32::MAX, q, vfov));
        }
    }
}

#[test]
#[should_panic(expected = "hand-off index 17")]
fn handoff_distance_panics_above_16() {
    let p = crate::presets::PROVISIONAL_MID.policy;
    let _ = p.handoff_distance_m(17);
}

/// Brute force: does any column of LOD-0 chunk `c` lie in the window around `f`?
fn brute_chunk(w: &SimWindow, f: IVec3, c: IVec3) -> bool {
    (0..64).any(|i| (0..64).any(|j| w.contains_column(f, IVec3::new(64 * c.x + i, 0, 64 * c.z + j))))
}

/// Chunk membership exactly at the inclusive boundary, where the nearest column is a chunk corner
/// and the distance is an exact square: 3-4-5 and 5-12-13 triangles in all four quadrants.
/// Circle: hw = hypotenuse is in, hw − 1 is out; Square: hw = the larger leg is in, one less out.
#[test]
fn chunk_corner_boundaries_are_inclusive() {
    for (a, b, hyp) in [(30i32, 40i32, 50u32), (50, 120, 130), (3, 4, 5)] {
        for (sx, sz) in [(1i32, 1i32), (-1, 1), (1, -1), (-1, -1)] {
            // Chunk c = (2sx, ·, 3sz) at the far side; its nearest column to f is its corner
            // facing f, and f sits (a, b) away from it, outside the chunk on both axes.
            let c = IVec3::new(2 * sx, 7, 3 * sz);
            let corner_x = if sx > 0 { 64 * c.x } else { 64 * c.x + 63 };
            let corner_z = if sz > 0 { 64 * c.z } else { 64 * c.z + 63 };
            let f = IVec3::new(corner_x - sx * a, -5, corner_z - sz * b);
            let leg = a.max(b).unsigned_abs();
            for (shape, edge) in [(SimWindowShape::Circle, hyp), (SimWindowShape::Square, leg)] {
                let inside = SimWindow { shape, half_width_vox: edge };
                let outside = SimWindow { shape, half_width_vox: edge - 1 };
                assert!(inside.chunk_intersects(f, c), "{shape:?} hw={edge} f={f} c={c}");
                assert!(!outside.chunk_intersects(f, c), "{shape:?} hw={} f={f} c={c}", edge - 1);
                assert!(brute_chunk(&inside, f, c) && !brute_chunk(&outside, f, c));
            }
        }
    }
}

/// The default-size window (hw = 1,920) as a Circle and as a Square, around focus points at
/// negative coordinates: `union_chunks` equals the chunks that pass `chunk_intersects` in a
/// bounding square, in Morton order, once each; `chunk_intersects` equals brute force on every
/// chunk whose decision is close (nearest-column distance within 2 chunks of hw).
#[test]
fn default_size_windows_against_brute_force() {
    let points = [
        FocusPoint { id: 4, pos: IVec3::new(-1_000_003, 77, -64) },
        FocusPoint { id: 9, pos: IVec3::new(-997_001, -3, 1_500) },
    ];
    let set = FocusSet::from_points(points).unwrap();
    let hw = SimWindow::DEFAULT.half_width_vox;
    // Whether the chunk's nearest column is within 128 voxels of the boundary (for the shape's
    // own metric): there the decision is not obvious, so it is brute-forced.
    let close_band = |shape: SimWindowShape, f: IVec3, c: IVec3| {
        let near = |v: i32, cc: i32| {
            let lo = 64 * i64::from(cc);
            (i64::from(v).clamp(lo, lo + 63) - i64::from(v)).abs()
        };
        let (dx, dz) = (near(f.x, c.x), near(f.z, c.z));
        let (lo, hi) = (i64::from(hw) - 128, i64::from(hw) + 128);
        match shape {
            SimWindowShape::Square => (lo..=hi).contains(&dx.max(dz)),
            SimWindowShape::Circle => (lo * lo..=hi * hi).contains(&(dx * dx + dz * dz)),
        }
    };
    for shape in [SimWindowShape::Square, SimWindowShape::Circle] {
        let w = SimWindow { shape, half_width_vox: hw };
        let got = w.union_chunks(&set, -1..=1);
        assert!(got.windows(2).all(|p| p[0] < p[1]));
        let mut expected = BTreeSet::new();
        let mut brute_checked = 0;
        for f in &set {
            let (fx, fz) = (f.pos.x.div_euclid(64), f.pos.z.div_euclid(64));
            for cz in fz - 32..=fz + 32 {
                for cx in fx - 32..=fx + 32 {
                    let c = IVec3::new(cx, 0, cz);
                    let inside = w.chunk_intersects(f.pos, c);
                    if close_band(shape, f.pos, c) {
                        assert_eq!(inside, brute_chunk(&w, f.pos, c), "{shape:?} f={} c={c}", f.pos);
                        brute_checked += 1;
                    }
                    if inside {
                        for y in -1..=1 {
                            expected.insert((morton_interleave(IVec3::new(cx, y, cz)), cx, y, cz));
                        }
                    }
                }
            }
        }
        let expected: Vec<ChunkCoord> =
            expected.into_iter().map(|(_, x, y, z)| ChunkCoord { lod: 0, x, y, z }).collect();
        assert_eq!(got, expected, "{shape:?}");
        assert!(brute_checked > 500, "{brute_checked}");
        if shape == SimWindowShape::Square {
            // Two overlapping 61 × 61 footprints (their centres are 47 and 24 chunks apart).
            let single = 61 * 61;
            assert!(got.len() < 2 * single * 3 && got.len() > single * 3);
        }
    }
}

/// Ties at extreme, beyond-`u64` distances go to the smallest id, whatever the insertion order.
#[test]
fn nearest_ties_at_extreme_distances() {
    let a = FocusPoint { id: 5, pos: IVec3::new(i32::MIN + 1, 0, 0) };
    let b = FocusPoint { id: 3, pos: IVec3::new(i32::MAX, 0, 0) };
    let c = FocusPoint { id: 4, pos: IVec3::new(0, i32::MIN + 1, i32::MAX) };
    for order in [[a, b, c], [c, b, a], [b, c, a]] {
        let set = FocusSet::from_points(order).unwrap();
        // a and b are both (2^31 − 1)^2 from the origin; c is twice that.
        let (best, d) = set.nearest(IVec3::ZERO).unwrap();
        assert_eq!((best.id, d), (3, ((1i128 << 31) - 1).pow(2)));
        assert_eq!(dist2(c.pos, IVec3::ZERO), 2 * d);
        // From another extreme point c is 1 away and a and b about 2^63.6: c wins outright.
        let far = IVec3::new(0, i32::MIN, i32::MAX);
        assert_eq!(set.nearest(far).unwrap().0.id, 4);
    }
}

/// ADR 0020 §1 interleave goldens, written out by hand from the definition and cross-checked
/// with a throwaway Python script: `u = (v as u32) ^ 0x8000_0000`, bit i of x/y/z at 3i/3i+1/3i+2.
/// For example 0 → u = 2^31 on every axis → bits 93, 94, 95 → `0xe` followed by 23 zero nibbles.
#[test]
fn morton_hand_goldens() {
    let (lo, hi) = (i32::MIN, i32::MAX);
    let goldens: [((i32, i32, i32), u128); 11] = [
        ((0, 0, 0), 0xe000_0000_0000_0000_0000_0000),
        ((-1, 0, 0), 0xc492_4924_9249_2492_4924_9249),
        ((1, 0, 0), 0xe000_0000_0000_0000_0000_0001),
        ((0, 1, 0), 0xe000_0000_0000_0000_0000_0002),
        ((0, 0, 1), 0xe000_0000_0000_0000_0000_0004),
        ((-1, -1, -1), 0x1fff_ffff_ffff_ffff_ffff_ffff),
        ((lo, hi, -1), 0x5b6d_b6db_6db6_db6d_b6db_6db6),
        ((lo, lo, lo), 0),
        ((hi, hi, hi), 0xffff_ffff_ffff_ffff_ffff_ffff),
        ((5, -7, 9), 0xa924_9249_2492_4924_9249_2c47),
        ((1 << 20, -(1 << 20), (1 << 21) - 1), 0xa924_9249_7924_9249_2492_4924),
    ];
    for ((x, y, z), g) in goldens {
        assert_eq!(morton_interleave(IVec3::new(x, y, z)), g, "({x}, {y}, {z})");
    }
    // A hand-sorted list: the sign octants {-1, 0}^3 in x-fastest order, then keys that differ
    // in low bits only, then a coarser LOD after everything at LOD 0.
    let k = |lod: u8, x: i32, y: i32, z: i32| ChunkCoord { lod, x, y, z };
    let sorted = [
        k(0, -1, -1, -1),
        k(0, 0, -1, -1),
        k(0, -1, 0, -1),
        k(0, 0, 0, -1),
        k(0, -1, -1, 0),
        k(0, 63, -64, 0),
        k(0, 0, -2, 0),
        k(0, 0, -1, 0),
        k(0, -1, 0, 0),
        k(0, -64, 63, 0),
        k(0, 0, 0, 0),
        k(0, 2, 0, 0),
        k(0, hi, hi, hi),
        k(1, lo, lo, lo),
    ];
    assert!(sorted.windows(2).all(|p| p[0] < p[1]), "{sorted:?}");
    let mut shuffled = sorted;
    shuffled.reverse();
    shuffled.swap(2, 9);
    shuffled.sort();
    assert_eq!(shuffled, sorted);
}
