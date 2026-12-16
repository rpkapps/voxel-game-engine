//! Every mode equals mode V exactly (voxel, face and the bits of `t`, or Miss) on vx-voxel
//! worlds of every kind: empty, full (Uniform chunks), single voxel, sparse, dense,
//! checkerboard, mixed (Empty/Uniform/Node chunks, empty 32³ groups, empty, inline-uniform,
//! full, sparse and dense bricks), terrain, and terrain after edits; on one-chunk, non-cubic
//! and elongated extents with negative corners; with random and adversarial rays.

mod common;

use common::{NotResidentView, TestWorld, random_rays, test_extents, worlds};
use vx_jobs::JobSystem;
use vx_raycast::{
    ADVERSARIAL_T_MAX, Mode, ModeReport, Ray, Tracer, VoxelGridView, adversarial_rays, compare_modes_with,
};
use vx_voxel::{ChunkKey, EntryKind, Extent};

fn check<V: VoxelGridView + Sync + ?Sized>(
    tracer: &Tracer<'_, V>,
    jobs: &JobSystem,
    what: &str,
    rays: &[Ray],
    t_max: f32,
) -> ModeReport {
    let rep = compare_modes_with(tracer, jobs, rays, t_max);
    for m in &rep.modes {
        assert_eq!(
            m.mismatches, 0,
            "{what}, t_max {t_max:e}: mode {:?} differs from V: {:#?}",
            m.mode, m.examples
        );
    }
    assert_eq!(rep.modes.len(), Mode::ALL.len());
    rep
}

struct Totals {
    rays: u64,
    hits: u64,
}

fn run(extents: &[Extent], random: usize, adversarial: usize, t_random: &[f32], t_adv: &[f32]) -> Totals {
    let jobs = JobSystem::new(vx_jobs::recommended_workers());
    let mut tot = Totals { rays: 0, hits: 0 };
    for (ei, extent) in extents.iter().enumerate() {
        let rays = random_rays(extent, 100 + ei as u64, random, 12);
        let adv = adversarial_rays(extent, 200 + ei as u64, adversarial);
        for TestWorld { name, world } in worlds(*extent, 300 + ei as u64) {
            let tracer = Tracer::new(&world);
            for &t in t_random {
                let rep = check(&tracer, &jobs, &format!("{name} on {extent:?}, random rays"), &rays, t);
                tot.rays += rep.rays - rep.invalid;
                tot.hits += rep.hits;
            }
            // The adversarial set's far rays cost up to 2²⁴ steps in mode V; run it on two worlds.
            if name == "mixed" || name == "edited" {
                for &t in t_adv {
                    let rep =
                        check(&tracer, &jobs, &format!("{name} on {extent:?}, adversarial rays"), &adv, t);
                    tot.rays += rep.rays - rep.invalid;
                    tot.hits += rep.hits;
                }
            }
        }
    }
    tot
}

#[test]
fn every_mode_equals_v_on_every_world_kind() {
    let tot = run(&test_extents(), 1500, 400, &[f32::INFINITY, 41.25, 0.0], &[f32::INFINITY, 7.5, 0.0]);
    eprintln!("modes == V: {} valid rays per mode, {} hits", tot.rays, tot.hits);
    assert!(tot.hits > tot.rays / 10, "the worlds must stop a good share of the rays");
}

/// At least 10⁶ rays per mode. Takes several minutes in debug builds; run with
/// `cargo test --release -p vx-raycast --test modes -- --ignored`.
#[test]
#[ignore = "long: 10^6+ rays per mode; run in release with --ignored"]
fn every_mode_equals_v_on_a_million_rays() {
    let tot = run(&test_extents(), 40_000, 10_000, &[f32::INFINITY, 37.5], &ADVERSARIAL_T_MAX);
    eprintln!("modes == V: {} valid rays per mode, {} hits", tot.rays, tot.hits);
    assert!(tot.rays >= 1_000_000);
}

/// Chunks of kind 3 ("not resident") are an opaque stop in every mode, and the side structures
/// of C and A never skip through them.
#[test]
fn not_resident_chunks_stop_every_mode() {
    let extent = common::extent([-1, 0, -1], [3, 2, 3]);
    let world = common::build(extent, &common::Mixed { seed: 5 });
    // Mark every second non-Empty chunk as not resident (Empty chunks keep the neighbours'
    // AADF boxes valid: a box never covers a non-Empty chunk).
    let keys: Vec<ChunkKey> = (0..extent.chunk_count())
        .map(|i| extent.chunk_at(i))
        .filter(|&k| world.entry(k).unwrap().kind() != EntryKind::Empty)
        .step_by(2)
        .collect();
    assert!(keys.len() >= 2);
    let view = NotResidentView { world: &world, keys };
    let tracer = Tracer::new(&view);
    let jobs = JobSystem::new(2);
    let rays = random_rays(&extent, 9, 6000, 8);
    let rep = check(&tracer, &jobs, "not resident", &rays, f32::INFINITY);
    // Some rays must actually end at a not-resident chunk: V misses there although a voxel lies
    // behind it.
    let stopped = rays
        .iter()
        .filter(|r| {
            let v = tracer.cast_counted(Mode::V, r, f32::INFINITY).unwrap();
            let w = vx_raycast::cast_reference(&world, r, f32::INFINITY).unwrap();
            v.hit.is_none() && w.hit.is_some()
        })
        .count();
    eprintln!(
        "not resident: {} rays, {} hits, {stopped} stopped by a not-resident chunk",
        rep.rays, rep.hits
    );
    assert!(stopped > 100);
}

/// Long extents where skips reach their caps (chunk AADF and Chebyshev cube 15, sector AADF 31):
/// rays mostly along the long axis.
#[test]
fn every_mode_equals_v_where_skips_reach_their_caps() {
    let extent = common::extent([-30, 0, 0], [40, 1, 2]);
    let lo = extent.min_voxel();
    let jobs = JobSystem::new(vx_jobs::recommended_workers());
    // Half-height walls every 1000 voxels.
    let sparse =
        common::build(extent, &move |q: vx_core::IVec3| u16::from((q.x - lo.x) % 1000 == 5 && q.y < 32));
    for (name, world) in
        [("single", common::single_voxel(extent, lo + vx_core::IVec3::new(5, 20, 70))), ("sparse", sparse)]
    {
        let tracer = Tracer::new(&world);
        let mut rays = random_rays(&extent, 31, 3000, 4);
        for r in rays.iter_mut() {
            // Mostly along ±x.
            r.dir.x = if r.dir.x >= 0.0 { 1.0 } else { -1.0 };
            r.dir.y *= 0.01;
            r.dir.z *= 0.01;
        }
        let rep = check(&tracer, &jobs, name, &rays, f32::INFINITY);
        let a = rep.mode(Mode::A).unwrap();
        let v = rep.mode(Mode::V).unwrap();
        eprintln!(
            "{name}: {} hits; mean steps V {:.1}, B {:.1}, A {:.1}",
            rep.hits,
            v.steps.mean,
            rep.mode(Mode::B).unwrap().steps.mean,
            a.steps.mean
        );
    }
}
