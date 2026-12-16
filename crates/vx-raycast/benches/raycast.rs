//! Mode V (the canonical sequence) against mode B (masks plus chunk AADF, the default) on a
//! synthetic height-field world seen through a pinhole camera (vx-bench harness).
//!
//! One iteration casts every camera ray once. The setup checks that both modes return the same
//! hits and records the deterministic step counters (mean `outer + inner` per ray, per mode) in
//! the benchmark's params, so a record carries the work per ray next to its time or
//! instruction count.
//!
//! Run: `cargo bench -p vx-raycast --bench raycast -- --out <file>` (`--mode icount` for
//! instruction counts). `--out` or `VX_BENCH_OUT` is required to measure: vx-bench has no default.

use vx_bench::{Bencher, Params, Runner, black_box};
use vx_core::{IVec3, Vec3};
use vx_raycast::{Mode, PinholeCamera, PreparedRay, Ray, Tracer};
use vx_voxel::{Extent, MaterialId, VoxelWorld};

/// 8 × 2 × 8 chunks: 512 × 128 × 512 voxels.
fn world() -> VoxelWorld {
    let extent = Extent::from_chunks(IVec3::new(-4, 0, -4), [8, 2, 8]).expect("bench extent");
    let height = |x: i32, z: i32| -> i32 {
        // Integer rolling hills: two triangle waves and a coarse hash-free ripple.
        let tri = |v: i32, p: i32| (v.rem_euclid(p) - p / 2).abs();
        40 + tri(x, 96) / 3 + tri(z + 17, 80) / 3 + ((x / 8 + z / 8).rem_euclid(3))
    };
    let source = move |p: IVec3| -> MaterialId {
        let h = height(p.x, p.z);
        // A few towers on a 64-voxel grid.
        let tower = p.x.rem_euclid(64) < 6 && p.z.rem_euclid(64) < 6 && p.y < h + 30;
        if p.y < h - 4 {
            1
        } else if p.y < h || tower {
            2
        } else {
            0
        }
    };
    VoxelWorld::build(extent, &source).expect("bench world builds")
}

fn camera() -> PinholeCamera {
    PinholeCamera {
        eye_cell: IVec3::new(-200, 110, -230),
        eye_frac: Vec3::new(0.5, 0.25, 0.75),
        yaw: 0.75,
        pitch: -0.28,
        vfov: 1.0,
        width: 128,
        height: 96,
    }
}

fn cast_all(tracer: &Tracer<'_, VoxelWorld>, mode: Mode, rays: &[PreparedRay]) -> u64 {
    let mut acc = 0u64;
    for r in rays {
        if let Some(h) = tracer.trace(mode, black_box(r)).hit {
            acc = acc.wrapping_add(h.voxel.x as u64 ^ h.t.to_bits() as u64);
        }
    }
    acc
}

fn register(r: &mut Runner) {
    let w = world();
    let tracer = Tracer::with_modes(&w, &[Mode::V, Mode::B]);
    let rays: Vec<Ray> = camera().rays();
    let prepared: Vec<PreparedRay> =
        rays.iter().map(|ray| tracer.prepare(ray, f32::INFINITY).expect("camera rays are valid")).collect();
    let (mut sv, mut sb, mut hits) = ([0u64; 2], [0u64; 2], 0u64);
    for p in &prepared {
        let v = tracer.trace(Mode::V, p);
        let b = tracer.trace(Mode::B, p);
        assert_eq!(v.hit, b.hit, "mode B differs from mode V on {p:?}");
        hits += u64::from(v.hit.is_some());
        sv[0] += v.steps.outer as u64;
        sv[1] += v.steps.inner as u64;
        sb[0] += b.steps.outer as u64;
        sb[1] += b.steps.inner as u64;
    }
    let n = prepared.len() as f64;
    let params = Params::new()
        .str("world", "height field + towers, 512x128x512 voxels")
        .uint("rays", prepared.len() as u64)
        .uint("hits", hits)
        .float("v_steps_per_ray", (sv[0] + sv[1]) as f64 / n)
        .float("b_steps_per_ray", (sb[0] + sb[1]) as f64 / n)
        .float("b_outer_per_ray", sb[0] as f64 / n)
        .float("b_inner_per_ray", sb[1] as f64 / n);
    let arm = |mode: Mode| {
        let tracer = &tracer;
        let prepared = &prepared;
        move |b: &mut Bencher| b.iter(|| cast_all(tracer, mode, prepared))
    };
    r.bench_ab("raycast/v_vs_b", params, arm(Mode::V), arm(Mode::B));
}

fn main() {
    vx_bench::main(register);
}
