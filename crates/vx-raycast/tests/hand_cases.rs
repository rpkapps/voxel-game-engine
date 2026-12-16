//! Hand-computed cases of the canonical sequence (mode V), each checked in every mode too, plus
//! pinned step counts that document the counting convention of each mode.

mod common;

use vx_core::{IVec3, Vec3};
use vx_raycast::{FACE_NONE, Mode, Ray, Steps, Tracer, VoxelHit, oracle};
use vx_voxel::{Extent, VoxelWorld};

fn one_chunk() -> Extent {
    Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap()
}

fn solids(extent: Extent, list: &[[i32; 3]]) -> VoxelWorld {
    let list: Vec<IVec3> = list.iter().map(|&p| IVec3::from_array(p)).collect();
    common::build(extent, &move |q: IVec3| u16::from(list.contains(&q)))
}

fn hit(v: [i32; 3], face: u8, t: f32) -> Option<VoxelHit> {
    Some(VoxelHit { voxel: IVec3::from_array(v), face, t })
}

/// Casts in every mode; asserts that all modes agree with V (bitwise) and, unless the ray is
/// tied, that the oracle agrees on voxel and face; returns V's result.
fn cast_all(w: &VoxelWorld, ray: Ray, t_max: f32) -> Option<VoxelHit> {
    let tracer = Tracer::new(w);
    let v = tracer.cast(Mode::V, &ray, t_max).unwrap();
    for m in Mode::ALL {
        assert_eq!(tracer.cast(m, &ray, t_max).unwrap(), v, "mode {m:?} on {ray:?}, t_max {t_max}");
    }
    let o = oracle(w, &ray, t_max).unwrap();
    if !o.tied {
        assert_eq!(o.hit, v.map(|h| (h.voxel, h.face)), "oracle on {ray:?}");
    }
    v
}

fn ray(cell: [i32; 3], frac: [f32; 3], dir: [f32; 3]) -> Ray {
    Ray::new(IVec3::from_array(cell), Vec3::from_array(frac), Vec3::from_array(dir))
}

#[test]
fn hit_in_the_start_voxel_has_face_none_and_t_zero() {
    let w = solids(one_chunk(), &[[5, 6, 7]]);
    for t_max in [0.0, -0.0, 1.0, f32::INFINITY] {
        let h = cast_all(&w, ray([5, 6, 7], [0.25, 0.5, 0.75], [0.3, -0.2, 0.1]), t_max);
        assert_eq!(h, hit([5, 6, 7], FACE_NONE, 0.0));
        assert_eq!(h.unwrap().t.to_bits(), 0);
    }
}

#[test]
fn each_face_with_its_entry_t() {
    // Solids at distance 4 on each side of (20, 20, 20); the origin is (20.5, 20.5, 20.5).
    let w = solids(
        one_chunk(),
        &[[24, 20, 20], [16, 20, 20], [20, 24, 20], [20, 16, 20], [20, 20, 24], [20, 20, 16]],
    );
    let o = [20, 20, 20];
    let f = [0.5; 3];
    // +x: boundary 24 at t = (24 − 20 − 0.5)/1 = 3.5, entered through its −x face: face 0.
    assert_eq!(cast_all(&w, ray(o, f, [1.0, 0.0, 0.0]), f32::INFINITY), hit([24, 20, 20], 0, 3.5));
    // −x: boundary 17 (the +x side of voxel 16) at t = (17 − 20 − 0.5)/−1 = 3.5: face 1.
    assert_eq!(cast_all(&w, ray(o, f, [-1.0, 0.0, 0.0]), f32::INFINITY), hit([16, 20, 20], 1, 3.5));
    assert_eq!(cast_all(&w, ray(o, f, [0.0, 1.0, 0.0]), f32::INFINITY), hit([20, 24, 20], 2, 3.5));
    assert_eq!(cast_all(&w, ray(o, f, [0.0, -1.0, 0.0]), f32::INFINITY), hit([20, 16, 20], 3, 3.5));
    assert_eq!(cast_all(&w, ray(o, f, [0.0, 0.0, 1.0]), f32::INFINITY), hit([20, 20, 24], 4, 3.5));
    assert_eq!(cast_all(&w, ray(o, f, [0.0, 0.0, -1.0]), f32::INFINITY), hit([20, 20, 16], 5, 3.5));
    // Half speed doubles t: (3.5)·(1/0.5) = 7.
    assert_eq!(cast_all(&w, ray(o, f, [0.0, 0.0, -0.5]), f32::INFINITY), hit([20, 20, 16], 5, 7.0));
}

#[test]
fn ties_are_taken_x_then_y_then_z() {
    // From the centre of (5, 5, 5) along (1, 1, 1): all three crossings at t = 0.5. The
    // canonical sequence steps X, then Y, then Z at the same t: (6,5,5), (6,6,5), (6,6,6).
    let o = [5, 5, 5];
    let f = [0.5; 3];
    let d = [1.0, 1.0, 1.0];
    let w = solids(one_chunk(), &[[6, 6, 6], [5, 6, 5], [5, 5, 6], [5, 6, 6]]);
    assert_eq!(cast_all(&w, ray(o, f, d), f32::INFINITY), hit([6, 6, 6], 4, 0.5));
    let w = solids(one_chunk(), &[[6, 6, 5], [5, 6, 5], [6, 5, 6]]);
    assert_eq!(cast_all(&w, ray(o, f, d), f32::INFINITY), hit([6, 6, 5], 2, 0.5));
    let w = solids(one_chunk(), &[[6, 5, 5]]);
    assert_eq!(cast_all(&w, ray(o, f, d), f32::INFINITY), hit([6, 5, 5], 0, 0.5));
    // Negative directions: (−1, −1, 0.75): x and y tie at 0.5, z later (0.5/0.75); X first.
    let w = solids(one_chunk(), &[[4, 5, 5], [5, 4, 5]]);
    assert_eq!(cast_all(&w, ray(o, f, [-1.0, -1.0, 0.75]), f32::INFINITY), hit([4, 5, 5], 1, 0.5));
    // Y–Z tie with X later: (0.25, −1, −1) → Y first.
    let w = solids(one_chunk(), &[[5, 4, 5], [5, 5, 4]]);
    assert_eq!(cast_all(&w, ray(o, f, [0.25, -1.0, -1.0]), f32::INFINITY), hit([5, 4, 5], 3, 0.5));
    // The diagonal passes through the edge between (5,6,5) and (6,5,5) without entering (5,6,5).
    let w = solids(one_chunk(), &[[5, 6, 5], [5, 5, 6], [7, 7, 7]]);
    assert_eq!(cast_all(&w, ray(o, f, d), f32::INFINITY), hit([7, 7, 7], 4, 1.5));
}

#[test]
fn t_max_equal_to_the_entry_t_hits_and_one_ulp_less_misses() {
    let w = solids(one_chunk(), &[[24, 20, 20]]);
    let r = ray([20, 20, 20], [0.5; 3], [1.0, 0.0, 0.0]);
    assert_eq!(cast_all(&w, r, 3.5), hit([24, 20, 20], 0, 3.5));
    let below = f32::from_bits(3.5f32.to_bits() - 1);
    assert_eq!(cast_all(&w, r, below), None);
    // With an inexact t: dir 0.3, boundary 24: ((24 − 20) as f32 − 0.5) * (1/0.3).
    let r = ray([20, 20, 20], [0.5; 3], [0.3, 0.0, 0.0]);
    let t = (4.0f32 - 0.5) * (1.0f32 / 0.3);
    assert_eq!(cast_all(&w, r, t), hit([24, 20, 20], 0, t));
    assert_eq!(cast_all(&w, r, f32::from_bits(t.to_bits() - 1)), None);
    // The f64 oracle computes this crossing as 3.5 / 0.3f32 ≠ t: a t_max tie, where V decides.
    assert!(oracle(&w, &r, t).unwrap().tied);
    // t_max = 0: only the start voxel (and voxels entered at t = 0) can be hit.
    assert_eq!(cast_all(&w, r, 0.0), None);
}

#[test]
fn negative_zero_entry_t_is_canonicalised() {
    // frac.x = 0 moving −x: the first crossing is boundary 5 at ((5 − 5) − 0)·(1/−1) = −0.0.
    let w = solids(one_chunk(), &[[4, 5, 5]]);
    let r = ray([5, 5, 5], [0.0, 0.5, 0.5], [-1.0, 0.0, 0.0]);
    let raw = (0.0f32 - 0.0) * (1.0 / -1.0f32);
    assert_eq!(raw.to_bits(), (-0.0f32).to_bits(), "the raw entry t is −0.0");
    let h = cast_all(&w, r, f32::INFINITY).unwrap();
    assert_eq!(h, VoxelHit { voxel: IVec3::new(4, 5, 5), face: 1, t: 0.0 });
    assert_eq!(h.t.to_bits(), 0, "canon(−0.0) = +0.0");
    // t_max = 0 and −0.0 accept the voxel entered at t = −0.0.
    assert_eq!(cast_all(&w, r, 0.0).unwrap().t.to_bits(), 0);
    assert_eq!(cast_all(&w, r, -0.0).unwrap().t.to_bits(), 0);
}

#[test]
fn leaving_the_extent_is_a_miss() {
    let w = VoxelWorld::new(one_chunk());
    for d in [[1.0, 0.0, 0.0], [-0.5, 0.3, 0.2], [0.0, 0.0, -1.0], [0.7, 0.7, 0.7]] {
        assert_eq!(cast_all(&w, ray([30, 31, 32], [0.5; 3], d), f32::INFINITY), None);
    }
    // A solid voxel just beyond the exit does not exist (outside the extent): still a Miss, and
    // a solid voxel behind the origin is never reached.
    let w = solids(one_chunk(), &[[0, 5, 5]]);
    assert_eq!(cast_all(&w, ray([1, 5, 5], [0.5; 3], [1.0, 0.0, 0.0]), f32::INFINITY), None);
}

#[test]
fn origins_outside_enter_the_extent() {
    let w = solids(one_chunk(), &[[0, 5, 5], [63, 63, 63], [0, 0, 0]]);
    // From x = −10.5 along +x: boundary 0 at t = (0 − (−11) − 0.5) = 10.5, face 0.
    assert_eq!(
        cast_all(&w, ray([-11, 5, 5], [0.5; 3], [1.0, 0.0, 0.0]), f32::INFINITY),
        hit([0, 5, 5], 0, 10.5)
    );
    // Pointing away: Miss at once.
    assert_eq!(cast_all(&w, ray([-11, 5, 5], [0.5; 3], [-1.0, 0.0, 0.0]), f32::INFINITY), None);
    // Outside on all three axes along (−1, −1, −1) from (70.5, 70.5, 70.5): the boundaries 64
    // tie at t = 6.5 (X, Y, Z in order), entering (63, 63, 63) through its +z face.
    assert_eq!(
        cast_all(&w, ray([70, 70, 70], [0.5; 3], [-1.0, -1.0, -1.0]), f32::INFINITY),
        hit([63, 63, 63], 5, 6.5)
    );
    // Outside on all three axes along (1, 1, 1) from (−2.5, −2.5, −2.5): enters (0, 0, 0) at 2.5.
    assert_eq!(
        cast_all(&w, ray([-3, -3, -3], [0.5; 3], [1.0, 1.0, 1.0]), f32::INFINITY),
        hit([0, 0, 0], 4, 2.5)
    );
    // Outside on x moving toward, inside on y moving out: leaves on y before entering on x.
    assert_eq!(cast_all(&w, ray([-11, 60, 5], [0.5; 3], [1.0, 1.0, 0.0]), f32::INFINITY), None);
    // The entry t above t_max: Miss.
    assert_eq!(cast_all(&w, ray([-11, 5, 5], [0.5; 3], [1.0, 0.0, 0.0]), 10.0), None);
    // From the farthest valid cell, 2²³ voxels out, frac 0.5, along +x: boundary 0 is crossed at
    // 2²³ − 0.5 (exact in f32), boundary 1 at 2²³ + 1 − 0.5, which rounds to 2²³ (ties to
    // even), and boundaries 2 and 3 both at 2²³ + 2: voxels 2 and 3 are entered at the same t.
    let far = -(1 << 23);
    let r = ray([far, 5, 5], [0.5; 3], [1.0, 0.0, 0.0]);
    assert_eq!(cast_all(&w, r, f32::INFINITY), hit([0, 5, 5], 0, 8_388_607.5));
    let w1 = solids(one_chunk(), &[[1, 5, 5]]);
    assert_eq!(cast_all(&w1, r, f32::INFINITY), hit([1, 5, 5], 0, 8_388_608.0));
    let w2 = solids(one_chunk(), &[[2, 5, 5]]);
    assert_eq!(cast_all(&w2, r, f32::INFINITY), hit([2, 5, 5], 0, 8_388_610.0));
    let w3 = solids(one_chunk(), &[[3, 5, 5]]);
    assert_eq!(cast_all(&w3, r, f32::INFINITY), hit([3, 5, 5], 0, 8_388_610.0));
    assert_eq!(cast_all(&w3, r, 8_388_609.0), None);
}

/// Pinned step counts: the counting convention of each mode on small cases (see the README).
#[test]
fn step_counts_follow_the_prototype_convention() {
    let counts = |w: &VoxelWorld, r: Ray| -> Vec<(Mode, Steps, Option<VoxelHit>)> {
        let tracer = Tracer::new(w);
        Mode::ALL
            .iter()
            .map(|&m| {
                let t = tracer.cast_counted(m, &r, f32::INFINITY).unwrap();
                (m, t.steps, t.hit)
            })
            .collect()
    };
    let s = |outer, inner| Steps { outer, inner };
    // Empty one-chunk world, +x through the whole chunk from (0.5, 5.5, 5.5).
    let w = VoxelWorld::new(one_chunk());
    let r = ray([0, 5, 5], [0.5; 3], [1.0, 0.0, 0.0]);
    let got: Vec<(Mode, Steps)> = counts(&w, r).into_iter().map(|(m, st, _)| (m, st)).collect();
    // V: voxels 0..=63 and the first voxel outside (64), where it sees that it leaves.
    // T1: eight empty bricks. B: one chunk-AADF box. C: one Chebyshev cube. A: one sector box.
    assert_eq!(
        got,
        vec![
            (Mode::V, s(65, 0)),
            (Mode::T1, s(8, 0)),
            (Mode::B, s(1, 0)),
            (Mode::C, s(1, 0)),
            (Mode::A, s(1, 0))
        ]
    );

    // One solid voxel at (10, 5, 5), same ray.
    let w = solids(one_chunk(), &[[10, 5, 5]]);
    let got = counts(&w, r);
    for (_, _, h) in &got {
        assert_eq!(*h, hit([10, 5, 5], 0, 9.5));
    }
    let got: Vec<(Mode, Steps)> = got.into_iter().map(|(m, st, _)| (m, st)).collect();
    // V: voxels 0..=10. T1: empty brick 0 (outer 1), then brick 1 (outer 2) voxel by voxel:
    // 8, 9, 10 (inner 3). B, C: brick 0 empty (outer 1), brick 1 (outer 2): block [8, 11]
    // (inner 1), then voxels 8, 9, 10 (inner 2–4). A: brick 0 by its brick AADF (outer 1),
    // brick 1 (outer 2): cell [8, 9] empty and skipped (inner 1), cell [10, 11] (inner 2),
    // voxel 10 (inner 3).
    assert_eq!(
        got,
        vec![
            (Mode::V, s(11, 0)),
            (Mode::T1, s(2, 3)),
            (Mode::B, s(2, 4)),
            (Mode::C, s(2, 4)),
            (Mode::A, s(2, 3))
        ]
    );
}
