//! ADR 0020 §11 input validation: every rejection, the accepted boundary values, validation by
//! value before the subnormal flush, and identical errors in every mode and in the oracle.

mod common;

use vx_core::{IVec3, Vec3};
use vx_raycast::{
    Bounds, CastError, FRAC_MAX, GUARD, MAX_CELL_OUTSIDE, Mode, PreparedRay, Ray, Tracer, cast, oracle,
};
use vx_voxel::{Extent, VoxelWorld};

fn world() -> VoxelWorld {
    // Extent: voxels [-128, 63] x [0, 63] x [64, 191].
    let extent = Extent::from_chunks(IVec3::new(-2, 0, 1), [3, 1, 2]).unwrap();
    common::build(extent, &|q: IVec3| u16::from(q.y == 0))
}

fn ok_ray() -> Ray {
    Ray::new(IVec3::new(0, 10, 100), Vec3::splat(0.5), Vec3::new(0.3, -0.6, 0.1))
}

/// The result of every entry point for one query; asserts that they all agree on validation.
fn all_results(w: &VoxelWorld, ray: &Ray, t_max: f32) -> Result<(), CastError> {
    let tracer = Tracer::new(w);
    let first = tracer.cast(Mode::V, ray, t_max).map(|_| ());
    for m in Mode::ALL {
        assert_eq!(tracer.cast(m, ray, t_max).map(|_| ()), first, "mode {m:?} on {ray:?} t_max {t_max:?}");
        assert_eq!(tracer.cast_counted(m, ray, t_max).map(|_| ()), first);
    }
    assert_eq!(cast(w, ray, t_max).map(|_| ()), first);
    assert_eq!(vx_raycast::cast_reference(w, ray, t_max).map(|_| ()), first);
    assert_eq!(oracle(w, ray, t_max).map(|_| ()), first);
    first
}

#[test]
fn every_invalid_input_is_rejected_with_its_reason() {
    let w = world();
    let sub = f32::from_bits(1);
    for axis in 0..3u8 {
        let a = axis as usize;
        let with_frac = |x: f32| {
            let mut f = [0.5f32; 3];
            f[a] = x;
            Ray { frac: Vec3::from_array(f), ..ok_ray() }
        };
        let with_dir = |x: f32| {
            let mut d = [0.3f32, -0.6, 0.1];
            d[a] = x;
            Ray { dir: Vec3::from_array(d), ..ok_ray() }
        };
        for x in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(all_results(&w, &with_frac(x), 1.0), Err(CastError::FracNotFinite { axis }));
            assert_eq!(all_results(&w, &with_dir(x), 1.0), Err(CastError::DirNotFinite { axis }));
        }
        // Negative values, the negative subnormal included (validation is before the flush).
        for x in [-sub, -f32::MIN_POSITIVE, -1e-30, -0.5, -1.0] {
            assert_eq!(all_results(&w, &with_frac(x), 1.0), Err(CastError::FracNegative { axis }), "{x:e}");
        }
        for x in [1.0, 1.0 + f32::EPSILON, 2.0, f32::MAX] {
            assert_eq!(all_results(&w, &with_frac(x), 1.0), Err(CastError::FracNotBelowOne { axis }), "{x}");
        }
        for x in [1.0 + f32::EPSILON, -1.0 - f32::EPSILON, 2.0, f32::MAX, -f32::MAX] {
            assert_eq!(all_results(&w, &with_dir(x), 1.0), Err(CastError::DirTooLarge { axis }), "{x}");
        }
    }
    for t in [f32::NAN, -f32::NAN] {
        assert_eq!(all_results(&w, &ok_ray(), t), Err(CastError::TMaxNaN));
    }
    for t in [-sub, -1e-30, -1.0, f32::NEG_INFINITY] {
        assert_eq!(all_results(&w, &ok_ray(), t), Err(CastError::TMaxNegative), "{t:e}");
    }
}

#[test]
fn errors_are_reported_in_the_documented_order() {
    let w = world();
    // frac before dir before t_max before cell; x before y before z.
    let bad = Ray::new(IVec3::new(i32::MAX, 0, 0), Vec3::new(0.5, 1.0, f32::NAN), Vec3::new(2.0, 0.0, 0.0));
    assert_eq!(all_results(&w, &bad, f32::NAN), Err(CastError::FracNotBelowOne { axis: 1 }));
    let bad = Ray { frac: Vec3::splat(0.5), ..bad };
    assert_eq!(all_results(&w, &bad, f32::NAN), Err(CastError::DirTooLarge { axis: 0 }));
    let bad = Ray { dir: Vec3::X, ..bad };
    assert_eq!(all_results(&w, &bad, f32::NAN), Err(CastError::TMaxNaN));
    assert_eq!(all_results(&w, &bad, 1.0), Err(CastError::CellOutOfRange { axis: 0 }));
}

#[test]
fn cell_range_is_lo_minus_2_23_to_hi_plus_2_23() {
    let w = world();
    let lo = [-128i64, 0, 64];
    let hi = [63i64, 63, 191];
    for a in 0..3 {
        let at = |c: i64| {
            let mut cell = [0i32, 10, 100];
            cell[a] = c as i32;
            Ray { cell: IVec3::from_array(cell), ..ok_ray() }
        };
        for t_max in [0.0, 5.0, f32::INFINITY] {
            assert!(all_results(&w, &at(lo[a] - MAX_CELL_OUTSIDE), t_max).is_ok());
            assert!(all_results(&w, &at(hi[a] + MAX_CELL_OUTSIDE), t_max).is_ok());
            assert_eq!(
                all_results(&w, &at(lo[a] - MAX_CELL_OUTSIDE - 1), t_max),
                Err(CastError::CellOutOfRange { axis: a as u8 })
            );
            assert_eq!(
                all_results(&w, &at(hi[a] + MAX_CELL_OUTSIDE + 1), t_max),
                Err(CastError::CellOutOfRange { axis: a as u8 })
            );
        }
        assert_eq!(
            all_results(&w, &at(i32::MIN as i64), 1.0),
            Err(CastError::CellOutOfRange { axis: a as u8 })
        );
        assert_eq!(
            all_results(&w, &at(i32::MAX as i64), 1.0),
            Err(CastError::CellOutOfRange { axis: a as u8 })
        );
    }
}

#[test]
fn boundary_values_are_accepted() {
    let w = world();
    let sub = f32::from_bits(1);
    for f in [0.0, -0.0, sub, f32::MIN_POSITIVE, FRAC_MAX] {
        let r = Ray { frac: Vec3::new(f, 0.5, f), ..ok_ray() };
        assert!(all_results(&w, &r, 1.0).is_ok(), "frac {f:e}");
    }
    for d in [1.0, -1.0, 0.0, -0.0, sub, -sub, GUARD, -GUARD] {
        let r = Ray { dir: Vec3::new(d, 0.5, -d), ..ok_ray() };
        assert!(all_results(&w, &r, 1.0).is_ok(), "dir {d:e}");
    }
    for t in [0.0, -0.0, sub, 1.0, f32::MAX, f32::INFINITY] {
        assert!(all_results(&w, &ok_ray(), t).is_ok(), "t_max {t:e}");
    }
    // |d| = 1 on every axis at once (the direction need not be normalised).
    let r = Ray { dir: Vec3::new(1.0, -1.0, 1.0), ..ok_ray() };
    assert!(all_results(&w, &r, f32::INFINITY).is_ok());
}

#[test]
fn subnormals_are_flushed_after_validation() {
    let bounds = Bounds { lo: [0; 3], hi: [63; 3] };
    let sub = f32::from_bits(1);
    let ray = Ray::new(IVec3::new(5, 5, 5), Vec3::new(sub, 0.25, sub), Vec3::new(-sub, sub, -1.0));
    let r = PreparedRay::new(&ray, f32::INFINITY, &bounds).unwrap();
    assert_eq!(r.frac.map(f32::to_bits), [0, 0.25f32.to_bits(), 0]);
    assert_eq!(r.dir.map(f32::to_bits), [0, 0, (-1.0f32).to_bits()]);
    // A negative subnormal direction becomes +0.0 and so guards to +1e-8 (step +1), as on a GPU
    // that flushes it to −0.0.
    assert_eq!(r.g.map(f32::to_bits), [GUARD.to_bits(), GUARD.to_bits(), (-1.0f32).to_bits()]);
    assert_eq!(r.step, [1, 1, -1]);
    assert_eq!(r.inv[0], 1.0 / GUARD);
    // Not subnormal: kept with its sign; −0.0 guards to +1e-8 as well.
    let ray = Ray::new(IVec3::new(5, 5, 5), Vec3::splat(0.0), Vec3::new(-0.0, -f32::MIN_POSITIVE, -GUARD));
    let r = PreparedRay::new(&ray, 0.0, &bounds).unwrap();
    assert_eq!(r.step, [1, -1, -1]);
    assert_eq!(r.g.map(f32::to_bits), [GUARD.to_bits(), (-GUARD).to_bits(), (-GUARD).to_bits()]);
}

/// `t_max` is validated but not flushed (§11 flushes `frac` and `dir` only). A subnormal
/// `t_max` still behaves exactly like 0 in every mode, because no `t_entry` lies in
/// (0, 2⁻¹²⁶): after the flush, `(n − cell) as f32 − frac` is 0 or at least 2⁻¹²⁶ in magnitude
/// and |inv| ≥ 1. `f32::MIN_POSITIVE` itself can differ from 0 (an entry at exactly 2⁻¹²⁶).
#[test]
fn a_subnormal_t_max_behaves_like_zero() {
    let extent = common::extent([-1, 0, 0], [2, 1, 1]);
    let w = common::build(extent, &common::Mixed { seed: 21 });
    let tracer = Tracer::new(&w);
    let mut rays = common::random_rays(&extent, 22, 20_000, 3);
    // Origins with tiny normal fractions moving toward lower boundaries: entries at t = frac.
    for (i, r) in rays.iter_mut().enumerate().take(5_000) {
        r.frac = Vec3::new(f32::MIN_POSITIVE, [0.0, f32::MIN_POSITIVE, 0.5][i % 3], 0.25);
        r.dir = Vec3::new(-1.0, -0.5, [1.0, -1.0, 0.0][i % 3]);
    }
    let sub = [f32::from_bits(1), f32::from_bits(0x007F_FFFF)];
    let mut differs_at_min_positive = 0;
    for r in &rays {
        for m in Mode::ALL {
            let zero = tracer.cast(m, r, 0.0).unwrap();
            for s in sub {
                assert_eq!(tracer.cast(m, r, s).unwrap(), zero, "mode {m:?}, t_max {s:e}, {r:?}");
            }
            differs_at_min_positive += usize::from(tracer.cast(m, r, f32::MIN_POSITIVE).unwrap() != zero);
        }
    }
    assert!(differs_at_min_positive > 0, "the test rays must reach t_entry = 2^-126");
}
