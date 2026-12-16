//! Reports and ray sets are independent of the worker count and the schedule, and the ray
//! generators are pure functions of their parameters.

mod common;

use vx_core::{IVec3, Vec3};
use vx_jobs::{JobConfig, JobSystem};
use vx_raycast::{
    ADVERSARIAL_CLASSES, PinholeCamera, Tracer, adversarial_ray, adversarial_rays, compare_modes_with,
    compare_oracle_with,
};

#[test]
fn compare_reports_do_not_depend_on_the_worker_count_or_schedule() {
    let extent = common::extent([-1, 0, 0], [2, 1, 2]);
    let world = common::build(extent, &common::Mixed { seed: 77 });
    let tracer = Tracer::new(&world);
    let mut rays = common::random_rays(&extent, 78, 5000, 10);
    rays.extend(adversarial_rays(&extent, 79, 600));
    let configs = [
        JobConfig::new(0),
        JobConfig::new(1),
        JobConfig::new(2),
        JobConfig::new(3),
        JobConfig::new(3).with_schedule_fuzz(Some(1)),
        JobConfig::new(0).with_schedule_fuzz(Some(2)),
        JobConfig::new(2).with_schedule_fuzz(Some(3)),
    ];
    let mut first_modes = None;
    let mut first_oracle = None;
    for cfg in configs {
        let jobs = JobSystem::with_config(cfg.clone());
        let m = compare_modes_with(&tracer, &jobs, &rays, 150.0);
        let o = compare_oracle_with(&world, &jobs, &rays, 150.0);
        assert_eq!(m.total_mismatches(), 0);
        assert_eq!(o.mismatches_untied, 0);
        match (&first_modes, &first_oracle) {
            (None, None) => {
                first_modes = Some(m);
                first_oracle = Some(o);
            }
            (Some(fm), Some(fo)) => {
                assert_eq!(&m, fm, "mode report differs with {cfg:?}");
                assert_eq!(&o, fo, "oracle report differs with {cfg:?}");
            }
            _ => unreachable!(),
        }
    }
}

#[test]
fn ray_generators_are_pure_functions() {
    let extent = common::extent([2, -3, 0], [3, 1, 2]);
    let a = adversarial_rays(&extent, 5, 2000);
    let b = adversarial_rays(&extent, 5, 2000);
    let bits = |r: &[vx_raycast::Ray]| -> Vec<[u32; 9]> {
        r.iter()
            .map(|r| {
                let c = r.cell.to_array().map(|x| x as u32);
                let f = r.frac.to_array().map(f32::to_bits);
                let d = r.dir.to_array().map(f32::to_bits);
                [c[0], c[1], c[2], f[0], f[1], f[2], d[0], d[1], d[2]]
            })
            .collect()
    };
    assert_eq!(bits(&a), bits(&b));
    assert_eq!(bits(&a[700..701]), bits(&[adversarial_ray(&extent, 5, 700)]));
    assert_ne!(bits(&a), bits(&adversarial_rays(&extent, 6, 2000)));
    assert_eq!(ADVERSARIAL_CLASSES, 10);
    let cam = PinholeCamera {
        eye_cell: IVec3::new(10, 70, -5),
        eye_frac: Vec3::new(0.5, 0.25, 0.0),
        yaw: 0.7,
        pitch: -0.3,
        vfov: 1.0,
        width: 64,
        height: 48,
    };
    assert_eq!(bits(&cam.rays()), bits(&cam.rays()));
}
