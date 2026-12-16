//! Mode V against the guarded f64 oracle (ADR 0020 §11, c-eng E4): voxel, face and hit versus
//! Miss may differ only on rays the oracle flags as tied.

mod common;

use common::{Mixed, Random, Terrain, build, checker, extent, random_rays};
use vx_core::{IVec3, Rng, Vec3};
use vx_jobs::JobSystem;
use vx_raycast::{ADVERSARIAL_T_MAX, OracleReport, Ray, adversarial_rays, compare_oracle_with, oracle};
use vx_voxel::{VoxelWorld, WorldSource};

/// A random small world: 1–3 chunks per axis at a random corner, random content.
fn random_world(seed: u64) -> VoxelWorld {
    let mut rng = Rng::new(seed, 0, 0x0AC1);
    let size = [0; 3].map(|_| 1 + rng.below_u32(3));
    let min = [0; 3].map(|_| rng.range_i64(-4, 4) as i32);
    let e = extent(min, size);
    let source: Box<dyn WorldSource> = match rng.below_u32(5) {
        0 => Box::new(Random { seed, p: 0.001 }),
        1 => Box::new(Random { seed, p: 0.05 }),
        2 => Box::new(Mixed { seed }),
        3 => Box::new(Terrain { seed, base: min[1] * 64 + 30, amp: 30 }),
        _ => Box::new(checker),
    };
    build(e, &*source)
}

#[derive(Default, Debug)]
struct Sum {
    rays: u64,
    hits: u64,
    tied: u64,
    mismatches_tied: u64,
}

fn add(sum: &mut Sum, rep: &OracleReport, what: &str) {
    assert_eq!(rep.mismatches_untied, 0, "{what}: untied mismatches {:#?}", rep.examples_untied);
    sum.rays += rep.rays - rep.invalid;
    sum.hits += rep.hits_v;
    sum.tied += rep.tied;
    sum.mismatches_tied += rep.mismatches_tied;
}

fn run(worlds: u64, rays_per_world: usize, adversarial: usize) -> (Sum, Sum) {
    let jobs = JobSystem::new(vx_jobs::recommended_workers());
    let mut random = Sum::default();
    for s in 0..worlds {
        let w = random_world(1000 + s);
        let rays = random_rays(&w.extent(), 2000 + s, rays_per_world, 16);
        let t_max = if s % 4 == 3 { 23.75 } else { f32::INFINITY };
        let rep = compare_oracle_with(&w, &jobs, &rays, t_max);
        add(&mut random, &rep, &format!("random world {s}"));
    }
    let mut adv = Sum::default();
    for s in 0..2u64 {
        let w = random_world(5000 + s);
        let rays = adversarial_rays(&w.extent(), 6000 + s, adversarial);
        for t in ADVERSARIAL_T_MAX {
            let rep = compare_oracle_with(&w, &jobs, &rays, t);
            add(&mut adv, &rep, &format!("adversarial world {s}, t_max {t:e}"));
        }
    }
    (random, adv)
}

#[test]
fn v_matches_the_oracle_on_untied_rays() {
    let (random, adv) = run(20, 3000, 500);
    eprintln!("oracle, random rays: {random:?}");
    eprintln!("oracle, adversarial rays: {adv:?}");
    assert!(random.hits > random.rays / 10);
}

/// 10⁶ random rays over random small worlds plus the adversarial set with every `t_max`.
/// Run with `cargo test --release -p vx-raycast --test oracle -- --ignored`.
#[test]
#[ignore = "long: 10^6 random rays plus the adversarial set; run in release with --ignored"]
fn v_matches_the_oracle_on_a_million_rays() {
    let (random, adv) = run(100, 10_000, 20_000);
    eprintln!("oracle, random rays: {random:?}");
    eprintln!("oracle, adversarial rays: {adv:?}");
    assert!(random.rays >= 1_000_000);
}

/// The guard is part of the reference geometry: an axis-aligned ray whose `frac` lies within
/// t·1e-8 of a boundary on a guarded axis crosses it in mode V and in the oracle alike.
#[test]
fn guarded_axes_cross_boundaries_in_v_and_in_the_oracle() {
    let e = extent([0, 0, 0], [2, 1, 1]);
    // A wall at y = 6 for x ≥ 100 (z any); the ray runs along +x at y = 5 + (1 − 1e-7).
    let w = build(e, &|q: IVec3| u16::from(q.y == 6 && q.x >= 100));
    let frac_y = 1.0 - 1.0e-7f32;
    let r = Ray::new(IVec3::new(0, 5, 3), Vec3::new(0.5, frac_y, 0.5), Vec3::new(1.0, 0.0, 0.0));
    // The guarded y axis crosses boundary 6 at (1 − frac_y)/1e-8 ≈ 10 (f32: 1.1920929e-7/1e-8).
    let ty = ((6 - 5) as f32 - frac_y) * (1.0 / 1e-8f32);
    assert!(ty > 5.0 && ty < 20.0, "{ty}");
    let v = vx_raycast::cast_reference(&w, &r, f32::INFINITY).unwrap().hit.unwrap();
    assert_eq!(v.voxel, IVec3::new(100, 6, 3));
    assert_eq!(v.face, 0);
    let o = oracle(&w, &r, f32::INFINITY).unwrap();
    assert_eq!(o.hit, Some((IVec3::new(100, 6, 3), 0)));
    assert!(!o.tied);
}

/// The oracle flags ties: the 45° ray from a voxel centre has three equal crossings.
#[test]
fn the_oracle_flags_equal_crossings_and_t_max_ties() {
    let e = extent([0, 0, 0], [1, 1, 1]);
    let w = build(e, &|q: IVec3| u16::from(q == IVec3::new(9, 9, 9)));
    let diag = Ray::new(IVec3::new(5, 5, 5), Vec3::splat(0.5), Vec3::ONE);
    assert!(oracle(&w, &diag, f32::INFINITY).unwrap().tied);
    let axis = Ray::new(IVec3::new(5, 9, 9), Vec3::new(0.5, 0.25, 0.75), Vec3::X);
    let o = oracle(&w, &axis, f32::INFINITY).unwrap();
    assert_eq!(o.hit, Some((IVec3::new(9, 9, 9), 0)));
    assert!(!o.tied);
    // t_max at the entry t (3.5) is a tie; far from it is not.
    assert!(oracle(&w, &axis, 3.5).unwrap().tied);
    assert!(!oracle(&w, &axis, 3.4).unwrap().tied);
    assert!(!oracle(&w, &axis, 0.0).unwrap().tied, "t_max = 0 is not a decision");
}
