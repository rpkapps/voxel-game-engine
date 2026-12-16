//! The pinhole-camera ray generator: |dir| ≤ 1 for every pixel of a 1024×1024 view, the image
//! orientation, and mode equality on camera rays over a terrain world.

mod common;

use vx_core::{IVec3, Vec3};
use vx_jobs::JobSystem;
use vx_raycast::{PinholeCamera, Tracer, compare_modes_with};

fn camera(width: u32, height: u32) -> PinholeCamera {
    PinholeCamera {
        eye_cell: IVec3::new(-20, 90, 40),
        eye_frac: Vec3::new(0.5, 0.25, 0.75),
        yaw: 0.6,
        pitch: -0.35,
        vfov: 1.1,
        width,
        height,
    }
}

#[test]
fn every_ray_of_a_1024_view_has_length_at_most_one() {
    let cam = camera(1024, 1024);
    let rays = cam.rays();
    assert_eq!(rays.len(), 1024 * 1024);
    let mut min_len2 = f64::MAX;
    for r in &rays {
        let d = r.dir.to_array();
        assert!(d.iter().all(|x| x.is_finite() && x.abs() <= 1.0));
        let len2: f64 = d.iter().map(|&x| x as f64 * x as f64).sum();
        assert!(len2 <= 1.0, "{r:?}");
        min_len2 = min_len2.min(len2);
        assert_eq!((r.cell, r.frac), (cam.eye_cell, cam.eye_frac));
    }
    assert!(min_len2 > 1.0 - 1e-6, "directions are unit up to f32 rounding: {min_len2}");
    assert_eq!(rays[1023 * 1024 + 5], cam.ray(5, 1023));
}

#[test]
fn image_orientation_follows_yaw_and_pitch() {
    let cam = PinholeCamera { yaw: 0.0, pitch: 0.0, ..camera(3, 3) };
    // The centre pixel looks along +z; right = fwd × up is −x (right-handed, y up), so the right
    // column has x < 0; the top row has y > 0.
    assert_eq!(cam.ray(1, 1).dir, Vec3::new(0.0, 0.0, 1.0));
    assert!(cam.ray(2, 1).dir.x < 0.0 && cam.ray(0, 1).dir.x > 0.0);
    assert!(cam.ray(1, 0).dir.y > 0.0 && cam.ray(1, 2).dir.y < 0.0);
    let cam = PinholeCamera { yaw: core::f64::consts::FRAC_PI_2, pitch: 0.0, ..camera(3, 3) };
    let d = cam.ray(1, 1).dir;
    assert!(d.x > 0.999_999 && d.z.abs() < 1e-6, "{d:?}");
    let cam = PinholeCamera { yaw: 0.0, pitch: 0.5, ..camera(3, 3) };
    assert!(cam.ray(1, 1).dir.y > 0.47);
}

#[test]
fn modes_equal_v_on_camera_rays() {
    let extent = common::extent([-1, 0, 0], [3, 2, 3]);
    let world = common::build(extent, &common::Terrain { seed: 8, base: 50, amp: 40 });
    let tracer = Tracer::new(&world);
    let rep = compare_modes_with(&tracer, &JobSystem::new(2), &camera(96, 64).rays(), f32::INFINITY);
    assert_eq!(rep.total_mismatches(), 0, "{:#?}", rep.modes);
    assert!(rep.hits > 1000, "the camera must see the terrain: {} hits", rep.hits);
}
