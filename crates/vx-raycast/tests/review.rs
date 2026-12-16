//! Independent review tests (AGENTS.md rule 8), written by the reviewer from ADR 0020 §11 alone.
//!
//! * `ref_cast` is a second canonical stepper written from §11's text before reading
//!   `canonical.rs`. It validates, flushes, guards and steps on its own (it reads materials
//!   through `VoxelQuery::material`, not through the view), and is compared with mode V and
//!   every other mode.
//! * The other tests attack the skips, the oracle's tie rules, the side structures, validation
//!   order, −0.0 handling and schedule independence.

use vx_core::{IVec3, Rng, Vec3};
use vx_jobs::{JobConfig, JobSystem};
use vx_raycast::{
    FACE_NONE, FRAC_MAX, Mode, ModeReport, Ray, Steps, Tracer, VoxelGridView, VoxelHit, adversarial_rays,
    cast, cast_reference, compare_modes, compare_modes_with, oracle,
};
use vx_voxel::{
    BrickPayload, ChunkEntry, ChunkKey, EditOp, EntryValue, Extent, MatFilter, MaterialId, NodeView, Shape,
    VoxelQuery, VoxelWorld,
};

// ---------------------------------------------------------------------------------------------
// The reviewer's canonical stepper (ADR 0020 §11, written from the text).
// ---------------------------------------------------------------------------------------------

/// `Err(())` for an invalid query, `Ok(None)` for a Miss, `Ok(Some(hit))` for a hit.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // §11's literal guard: `!(|d| >= 1e-8)`
fn ref_cast(w: &VoxelWorld, ray: &Ray, t_max: f32) -> Result<Option<VoxelHit>, ()> {
    let e = w.extent();
    let lo = e.min_voxel().to_array().map(i64::from);
    let hi = e.max_voxel().to_array().map(i64::from);
    let (cell, frac, dir) = (ray.cell.to_array().map(i64::from), ray.frac.to_array(), ray.dir.to_array());
    // Validation by value, before any flush.
    for a in 0..3 {
        if !frac[a].is_finite() || frac[a] < 0.0 || frac[a] >= 1.0 {
            return Err(());
        }
        if !dir[a].is_finite() || dir[a].abs() > 1.0 {
            return Err(());
        }
        if cell[a] < lo[a] - (1 << 23) || cell[a] > hi[a] + (1 << 23) {
            return Err(());
        }
    }
    if t_max.is_nan() || t_max < 0.0 {
        return Err(());
    }
    let flush = |x: f32| if x.is_subnormal() { 0.0 } else { x };
    let frac = frac.map(flush);
    let dir = dir.map(flush);
    let g = dir.map(|d| if !(d.abs() >= 1e-8) { if d >= 0.0 { 1e-8 } else { -1e-8 } } else { d });
    let inv = g.map(|g| 1.0 / g);
    let step = g.map(|g| if g > 0.0 { 1i64 } else { -1 });
    let cross = |a: usize, n: i64| (((n - cell[a]) as f32) - frac[a]) * inv[a];
    let bound = |a: usize, v: i64| if step[a] > 0 { v + 1 } else { v };
    let (mut v, mut t_entry, mut face) = (cell, 0.0f32, FACE_NONE);
    loop {
        let inside = (0..3).all(|a| lo[a] <= v[a] && v[a] <= hi[a]);
        if inside && t_entry <= t_max {
            let p = IVec3::new(v[0] as i32, v[1] as i32, v[2] as i32);
            if w.material(p) != 0 {
                let t = if t_entry == 0.0 { 0.0 } else { t_entry };
                return Ok(Some(VoxelHit { voxel: p, face, t }));
            }
        }
        if t_entry > t_max {
            return Ok(None);
        }
        if (0..3).any(|a| (v[a] < lo[a] && step[a] < 0) || (v[a] > hi[a] && step[a] > 0)) {
            return Ok(None);
        }
        let t = [cross(0, bound(0, v[0])), cross(1, bound(1, v[1])), cross(2, bound(2, v[2]))];
        let a = if t[0] <= t[1] && t[0] <= t[2] {
            0
        } else if t[1] <= t[2] {
            1
        } else {
            2
        };
        t_entry = t[a];
        v[a] += step[a];
        face = (2 * a + usize::from(step[a] < 0)) as u8;
    }
}

// ---------------------------------------------------------------------------------------------
// Worlds and rays (the reviewer's own generators).
// ---------------------------------------------------------------------------------------------

fn h(seed: u64, p: IVec3) -> u64 {
    vx_core::rng64(seed, p.x as u32 as u64 | ((p.y as u32 as u64) << 32), 0x5EED, p.z as u32 as u64)
}

/// A random world: `kind` picks the content (sparse, dense, checker, slabs, single voxel, empty,
/// full uniform, chunk-uniform mix), and a few random edits make history-dependent nodes.
fn world(kind: u32, extent: Extent, seed: u64) -> VoxelWorld {
    let lo = extent.min_voxel();
    let single = lo + IVec3::new(17, 9, 33);
    let f = move |p: IVec3| -> MaterialId {
        let r = h(seed, p);
        match kind {
            0 => u16::from(r.is_multiple_of(97)) * (1 + (r >> 32) as u16 % 3),
            1 => u16::from(!r.is_multiple_of(5)),
            2 => u16::from(((p.x >> 2) + (p.y >> 1) + (p.z >> 3)) & 1 == 0),
            3 => u16::from((p.y - lo.y) % 23 < 2) * 2,
            4 => u16::from(p == single) * 7,
            5 => 0,
            6 => 3,
            8 => {
                // Solid 8^3 bricks with probability 1/40, sparse voxels elsewhere.
                let b = h(seed ^ 0xB, IVec3::new(p.x >> 3, p.y >> 3, p.z >> 3));
                if b.is_multiple_of(40) {
                    1 + (b >> 33) as u16 % 2
                } else {
                    u16::from(r.is_multiple_of(211)) * 3
                }
            }
            _ => {
                // Whole chunks uniform (by chunk hash), others sparse: Uniform + Node + Empty.
                let c = ChunkKey::from_voxel(0, p);
                let rc = h(seed ^ 0xC, IVec3::new(c.x, c.y, c.z));
                match rc % 4 {
                    0 => 1 + (rc >> 40) as u16 % 2,
                    1 => u16::from(r.is_multiple_of(31)),
                    _ => 0,
                }
            }
        }
    };
    let mut w = VoxelWorld::build(extent, &f).expect("build");
    if kind != 5 && kind != 6 {
        let mut rng = Rng::new(seed, 1, 0xED17);
        let size = extent.max_voxel() - extent.min_voxel();
        for tick in 0..3u64 {
            let c = lo
                + IVec3::new(
                    rng.range_i32(0, size.x + 1),
                    rng.range_i32(0, size.y + 1),
                    rng.range_i32(0, size.z + 1),
                );
            let r = rng.range_i32(2, 12);
            let shape = Shape::sphere(c.as_i64vec3(), i64::from(r)).expect("sphere");
            let op = if rng.next_bool() {
                EditOp::carve(shape, MatFilter::Any)
            } else {
                EditOp::fill(shape, 1 + rng.below_u32(4) as u16, MatFilter::Any).expect("fill")
            };
            w.apply(tick, &[op]);
        }
    }
    w
}

fn rand_ray(rng: &mut Rng, e: &Extent) -> Ray {
    let lo = e.min_voxel();
    let hi = e.max_voxel();
    let mut cell = [0i32; 3];
    let mut frac = [0f32; 3];
    let mut dir = [0f32; 3];
    for a in 0..3 {
        let span = hi[a] - lo[a] + 1;
        cell[a] = match rng.below_u32(8) {
            0 => lo[a] - rng.range_i32(1, 200),
            1 => hi[a] + rng.range_i32(1, 200),
            _ => rng.range_i32(lo[a], lo[a] + span),
        };
        frac[a] = match rng.below_u32(6) {
            0 => 0.0,
            1 => 0.5,
            2 => vx_raycast::FRAC_MAX,
            _ => rng.next_f32(),
        };
        dir[a] = match rng.below_u32(10) {
            0 => 0.0,
            1 => -0.0,
            2 => 1e-9 * if rng.next_bool() { 1.0 } else { -1.0 },
            3 => {
                if rng.next_bool() {
                    1.0
                } else {
                    -1.0
                }
            }
            4 => {
                if rng.next_bool() {
                    core::f32::consts::FRAC_1_SQRT_2
                } else {
                    -core::f32::consts::FRAC_1_SQRT_2
                }
            }
            5 => f32::from_bits(1) * if rng.next_bool() { 1.0 } else { -1.0 },
            _ => rng.range_f32(-1.0, 1.0),
        };
    }
    // Occasionally an invalid field, at or just past a validation boundary.
    if rng.below_u32(40) == 0 {
        let a = rng.below_u32(3) as usize;
        match rng.below_u32(7) {
            0 => frac[a] = 1.0,
            1 => frac[a] = -f32::from_bits(1),
            2 => frac[a] = f32::NAN,
            3 => dir[a] = f32::from_bits(1.0f32.to_bits() + 1),
            4 => dir[a] = -f32::INFINITY,
            5 => cell[a] = e.min_voxel()[a] - (1 << 23) - 1,
            _ => cell[a] = e.max_voxel()[a] + (1 << 23) + 1,
        }
    }
    Ray::new(IVec3::from_array(cell), Vec3::from_array(frac), Vec3::from_array(dir))
}

fn extents() -> Vec<Extent> {
    vec![
        Extent::from_chunks(IVec3::new(-1, 0, -1), [2, 1, 2]).unwrap(),
        Extent::from_chunks(IVec3::new(3, -2, 0), [1, 1, 1]).unwrap(),
        Extent::from_chunks(IVec3::new(0, 0, 0), [3, 1, 2]).unwrap(),
    ]
}

const T_MAXES: [f32; 6] = [f32::INFINITY, 0.0, 37.5, 1.0, 200.0, -0.0];

/// Every mode against the reviewer's stepper, plus validation agreement.
fn check_all_modes(w: &VoxelWorld, rays: &[Ray], t_maxes: &[f32], what: &str) -> (u64, u64, u64) {
    let tracer = Tracer::new(w);
    let (mut n, mut hits, mut errs) = (0u64, 0u64, 0u64);
    for (i, ray) in rays.iter().enumerate() {
        let t_max = t_maxes[i % t_maxes.len()];
        let mine = ref_cast(w, ray, t_max);
        for m in Mode::ALL {
            let theirs = tracer.cast(m, ray, t_max);
            match (&mine, theirs) {
                (Err(()), Err(_)) => {}
                (Ok(a), Ok(b)) => assert_eq!(*a, b, "{what}: mode {m:?}, ray {i} {ray:?}, t_max {t_max:e}"),
                (a, b) => {
                    panic!("{what}: validation differs in mode {m:?}: mine {a:?}, theirs {b:?}, {ray:?}")
                }
            }
        }
        match mine {
            Err(()) => errs += 1,
            Ok(h) => {
                hits += u64::from(h.is_some());
                // The default entry point (mode B) and the reference entry point.
                assert_eq!(cast(w, ray, t_max).unwrap(), h, "{what}: cast, {ray:?}");
                assert_eq!(cast_reference(w, ray, t_max).unwrap().hit, h, "{what}: cast_reference, {ray:?}");
            }
        }
        n += 1;
    }
    (n, hits, errs)
}

fn near(e: &Extent, r: &Ray, margin: i64) -> bool {
    let c = r.cell.as_i64vec3();
    let (lo, hi) = (e.min_voxel().as_i64vec3(), e.max_voxel().as_i64vec3());
    (0..3).all(|a| c[a] > lo[a] - margin && c[a] < hi[a] + margin)
}

fn stepper_run(rays_per: usize, adv_per: usize, far_ok: bool) -> (u64, u64, u64) {
    let mut tot = (0u64, 0u64, 0u64);
    for (ei, e) in extents().iter().enumerate() {
        for kind in 0..8u32 {
            let w = world(kind, *e, 1000 + ei as u64 * 16 + kind as u64);
            let mut rng = Rng::new(7, ei as u64, kind);
            let mut rays: Vec<Ray> = (0..rays_per).map(|_| rand_ray(&mut rng, e)).collect();
            // Adversarial rays; the far ones (up to 2^23 single steps each) only when asked.
            let adv = adversarial_rays(e, 99 + kind as u64, adv_per);
            rays.extend(adv.into_iter().filter(|r| far_ok || near(e, r, 4096)));
            let (n, h, x) = check_all_modes(&w, &rays, &T_MAXES, &format!("world kind {kind}, extent {ei}"));
            tot = (tot.0 + n, tot.1 + h, tot.2 + x);
        }
    }
    tot
}

/// The reviewer's stepper against every mode (V, T1, B, C, A), `cast` and `cast_reference` on
/// random and adversarial rays over every world kind. Equality is on voxel, face and the bits of
/// `t`; validation must agree.
#[test]
fn reviewer_stepper_equals_every_mode() {
    let (n, hits, errs) = stepper_run(600, 200, false);
    println!("reviewer stepper vs every mode: {n} rays, {hits} hits, {errs} rejected, 0 mismatches");
    assert!(hits > n / 20 && errs > n / 100, "the test must exercise hits and rejections");
}

/// 10^6 rays: `cargo test --release -p vx-raycast --test review -- --ignored --nocapture`
/// (several minutes). Same check as above, including the far adversarial rays.
#[test]
#[ignore = "long: 10^6 rays in every mode against the reviewer's stepper; run in release with --ignored"]
fn reviewer_stepper_equals_every_mode_on_a_million_rays() {
    let (n, hits, errs) = stepper_run(40_000, 1_700, true);
    println!("reviewer stepper vs every mode: {n} rays, {hits} hits, {errs} rejected, 0 mismatches");
    assert!(n >= 1_000_000);
}

// ---------------------------------------------------------------------------------------------
// Far rays: origins 2^23 - k voxels outside, where one axis's consecutive crossings tie.
// ---------------------------------------------------------------------------------------------

/// A ray whose origin is `2^23 - k` (k < 4) voxels outside on 1–3 axes, aimed at a point of the
/// extent, with fractions that make consecutive crossings of the far axes equal (0.5, 0, the
/// largest below 1, …). With two or three far axes at the same distance and equal direction
/// magnitudes, the far axes' crossings also tie across axes.
fn far_ray(rng: &mut Rng, e: &Extent) -> Ray {
    let lo = e.min_voxel().as_i64vec3().to_array();
    let hi = e.max_voxel().as_i64vec3().to_array();
    let far_mask = 1 + rng.below_u32(7);
    let same = rng.next_bool();
    let k0 = rng.range_i64(0, 4);
    let side0 = rng.next_bool();
    let f0 = [0.5f32, 0.0, FRAC_MAX, 0.25, 0.75, 0.3][rng.below_u32(6) as usize];
    let mut cell = [0i64; 3];
    let mut frac = [0f32; 3];
    for a in 0..3 {
        if far_mask & (1 << a) != 0 {
            let (k, side, f) = if same {
                (k0, side0, f0)
            } else {
                (
                    rng.range_i64(0, 4),
                    rng.next_bool(),
                    [0.5f32, 0.0, FRAC_MAX, rng.next_f32()][rng.below_u32(4) as usize],
                )
            };
            let d = (1 << 23) - k;
            cell[a] = if side { lo[a] - d } else { hi[a] + d };
            frac[a] = f;
        } else {
            cell[a] = rng.range_i64(lo[a], hi[a] + 1);
            frac[a] = [0.5f32, 0.0, rng.next_f32()][rng.below_u32(3) as usize];
        }
    }
    // Aim at a random point of the extent; scale so the largest component is 1.
    let o = [0, 1, 2].map(|a| cell[a] as f64 + frac[a] as f64);
    let t = [0, 1, 2].map(|a| rng.range_i64(lo[a], hi[a] + 1) as f64 + rng.next_f64());
    let mut d = [0, 1, 2].map(|a| t[a] - o[a]);
    let m = d.iter().fold(0f64, |m, x| m.max(x.abs()));
    d = d.map(|x| x / m);
    let mut df = d.map(|x| x as f32);
    if same {
        // Equal magnitudes on the far axes (exact cross-axis ties).
        for (a, x) in df.iter_mut().enumerate() {
            if far_mask & (1 << a) != 0 {
                *x = 1.0f32.copysign(*x);
            }
        }
    }
    if rng.chance(0.2) {
        let a = rng.below_u32(3) as usize;
        if far_mask & (1 << a) == 0 {
            df[a] = [0.0f32, -0.0, 1e-9, -1e-9, f32::from_bits(1)][rng.below_u32(5) as usize];
        }
    }
    Ray::new(
        IVec3::new(cell[0] as i32, cell[1] as i32, cell[2] as i32),
        Vec3::from_array(frac),
        Vec3::from_array(df),
    )
}

/// Number of equal consecutive crossings of one axis among the boundaries inside the extent.
fn equal_crossings_inside(e: &Extent, ray: &Ray) -> u64 {
    let r = vx_raycast::PreparedRay::new(ray, f32::INFINITY, &vx_raycast::Bounds::from_extent(e)).unwrap();
    let (lo, hi) = (e.min_voxel().as_i64vec3().to_array(), e.max_voxel().as_i64vec3().to_array());
    let mut n = 0;
    for a in 0..3 {
        for b in lo[a]..=hi[a] {
            if r.cross(a, b) == r.cross(a, b + 1) {
                n += 1;
            }
        }
    }
    n
}

/// Far rays enter at t ≈ 2^23: t_max values around that, plus +inf and `f32::MAX`.
const FAR_T_MAXES: [f32; 4] = [f32::INFINITY, f32::MAX, 8_388_700.0, 8_388_640.0];

fn far_run(count: usize, seed: u64) -> (u64, u64, u64) {
    let (mut n, mut hits, mut ties) = (0u64, 0u64, 0u64);
    let exts = [
        Extent::from_chunks(IVec3::new(-1, 0, -1), [2, 1, 2]).unwrap(),
        Extent::from_chunks(IVec3::new(2, -1, 0), [1, 2, 1]).unwrap(),
    ];
    for (ei, e) in exts.iter().enumerate() {
        for kind in [0u32, 3, 7, 8] {
            let w = world(kind, *e, seed + 31 * ei as u64 + kind as u64);
            let mut rng = Rng::new(seed, ei as u64, 0xFA00 + kind);
            let rays: Vec<Ray> = (0..count).map(|_| far_ray(&mut rng, e)).collect();
            for r in &rays {
                ties += equal_crossings_inside(e, r);
            }
            let (c, h, x) = check_all_modes(
                &w,
                &rays,
                &FAR_T_MAXES,
                &format!("far rays, world kind {kind}, extent {ei}"),
            );
            assert_eq!(x, 0, "far rays are valid");
            n += c;
            hits += h;
        }
    }
    (n, hits, ties)
}

/// Every mode against the reviewer's stepper on far rays (|n − cell| ≥ 2^23 on the far axes
/// inside the extent, so their consecutive crossings tie and skips must count them
/// lexicographically).
#[test]
fn far_rays_with_tied_crossings_every_mode() {
    let (n, hits, ties) = far_run(3, 0xFA);
    println!("far rays: {n} rays, {hits} hits, {ties} equal consecutive crossings inside the extent");
    assert!(hits > 4 && ties > 100);
}

/// `cargo test --release -p vx-raycast --test review -- --ignored --nocapture`.
#[test]
#[ignore = "long: far rays cost up to 3 x 2^23 single steps each; run in release with --ignored"]
fn far_rays_with_tied_crossings_every_mode_long() {
    let (n, hits, ties) = far_run(64, 0xFB);
    println!("far rays: {n} rays, {hits} hits, {ties} equal consecutive crossings inside the extent");
    assert!(n >= 512);
}

// ---------------------------------------------------------------------------------------------
// −0.0 entry parameters and faces.
// ---------------------------------------------------------------------------------------------

/// Entries at t = −0.0 (fraction ±0.0 on a negative-step axis), from inside and from outside the
/// extent, with t_max ±0.0: every mode returns t = +0.0 (bits) and the face of the last axis.
#[test]
fn negative_zero_entries_in_every_mode() {
    let e = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
    let r = |c: [i32; 3], f: [f32; 3], d: [f32; 3]| {
        Ray::new(IVec3::from_array(c), Vec3::from_array(f), Vec3::from_array(d))
    };
    type Case = (Vec<[i32; 3]>, Ray, Option<([i32; 3], u8, f32)>);
    let cases: [Case; 7] = [
        // From outside on x (cell 64 = hi + 1, frac 0, moving −x): enters 63 at −0.0 through +x.
        (vec![[63, 5, 5]], r([64, 5, 5], [0.0, 0.5, 0.5], [-1.0, 0.0, 0.0]), Some(([63, 5, 5], 1, 0.0))),
        (vec![[63, 5, 5]], r([64, 5, 5], [-0.0, 0.5, 0.5], [-0.25, 0.0, 0.0]), Some(([63, 5, 5], 1, 0.0))),
        // Outside on x and y, both entering at −0.0: X first, then Y (face 3).
        (vec![[63, 63, 5]], r([64, 64, 5], [0.0, -0.0, 0.5], [-1.0, -1.0, 0.0]), Some(([63, 63, 5], 3, 0.0))),
        // Inside, both x and y crossings at −0.0, z later: X, then Y at −0.0.
        (vec![[9, 9, 9]], r([10, 10, 9], [0.0, 0.0, 0.5], [-0.5, -1.0, 0.25]), Some(([9, 9, 9], 3, 0.0))),
        // Only Y at −0.0 (x moves +x: its first crossing is at (1 − 0)/0.5 = 2).
        (vec![[10, 9, 9]], r([10, 10, 9], [0.0, 0.0, 0.5], [0.5, -1.0, 0.0]), Some(([10, 9, 9], 3, 0.0))),
        // A solid further on: t after −0.0 entries is ordinary.
        (vec![[60, 5, 5]], r([64, 5, 5], [0.0, 0.5, 0.5], [-1.0, 0.0, 0.0]), Some(([60, 5, 5], 1, 3.0))),
        // −0.0 direction guards to +1e-8 (step +1): no −0.0 crossing, Miss along x.
        (vec![[4, 5, 5]], r([5, 5, 5], [0.0, 0.5, 0.5], [-0.0, 0.0, -0.0]), None),
    ];
    for (solids, ray, want) in cases {
        let w = VoxelWorld::build(e, &move |p: IVec3| u16::from(solids.contains(&p.to_array()))).unwrap();
        let tracer = Tracer::new(&w);
        for t_max in [f32::INFINITY, 0.0, -0.0] {
            let want_here = want.filter(|&(_, _, t)| t <= t_max);
            let expect = want_here.map(|(v, f, t)| VoxelHit { voxel: IVec3::from_array(v), face: f, t });
            assert_eq!(ref_cast(&w, &ray, t_max).unwrap(), expect, "reviewer stepper, {ray:?} t_max {t_max}");
            for m in Mode::ALL {
                let got = tracer.cast(m, &ray, t_max).unwrap();
                assert_eq!(got, expect, "mode {m:?}, {ray:?}, t_max {t_max}");
                if let Some(h) = got
                    && h.t == 0.0
                {
                    assert_eq!(h.t.to_bits(), 0, "canon: +0.0 bits, mode {m:?}");
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// The reviewer's guarded f64 oracle (from §11's text) against the crate's oracle and mode V.
// ---------------------------------------------------------------------------------------------

/// `literal`: a `t_entry ≤ t_max` decision at every voxel visited (the crate's reading); else only
/// at voxels inside the extent, where step 1 of mode V makes the test. Returns
/// `(hit voxel and face, tied)`.
#[allow(clippy::neg_cmp_op_on_partial_ord)] // §11's literal guard
fn ref_oracle(w: &VoxelWorld, ray: &Ray, t_max: f32, literal: bool) -> (Option<(IVec3, u8)>, bool) {
    let e = w.extent();
    let lo = e.min_voxel().to_array().map(i64::from);
    let hi = e.max_voxel().to_array().map(i64::from);
    let cell = ray.cell.to_array().map(i64::from);
    let flush = |x: f32| if x.is_subnormal() { 0.0 } else { x };
    let frac = ray.frac.to_array().map(flush);
    let g = ray
        .dir
        .to_array()
        .map(flush)
        .map(|d| if !(d.abs() >= 1e-8) { if d >= 0.0 { 1e-8f32 } else { -1e-8 } } else { d });
    let step = g.map(|g| if g > 0.0 { 1i64 } else { -1 });
    let eps = |t: f64| t.abs().max(1.0) / 1_048_576.0;
    let cross = |a: usize, n: i64| ((n - cell[a]) as f64 - frac[a] as f64) / g[a] as f64;
    let tm = t_max as f64;
    let decides = t_max.is_finite() && t_max > 0.0;
    let (mut v, mut t, mut face, mut tied) = (cell, 0.0f64, FACE_NONE, false);
    loop {
        let inside = (0..3).all(|a| lo[a] <= v[a] && v[a] <= hi[a]);
        if decides && (inside || literal) && (t - tm).abs() <= eps(t) {
            tied = true;
        }
        if t > tm {
            return (None, tied);
        }
        if inside && w.material(IVec3::new(v[0] as i32, v[1] as i32, v[2] as i32)) != 0 {
            return (Some((IVec3::new(v[0] as i32, v[1] as i32, v[2] as i32), face)), tied);
        }
        if (0..3).any(|a| (v[a] < lo[a] && step[a] < 0) || (v[a] > hi[a] && step[a] > 0)) {
            return (None, tied);
        }
        let c = [0, 1, 2].map(|a| cross(a, if step[a] > 0 { v[a] + 1 } else { v[a] }));
        let mut s = c;
        s.sort_by(f64::total_cmp);
        if s[1] - s[0] <= eps(s[0]) {
            tied = true;
        }
        let a = if c[0] <= c[1] && c[0] <= c[2] {
            0
        } else if c[1] <= c[2] {
            1
        } else {
            2
        };
        t = c[a];
        v[a] += step[a];
        face = (2 * a + usize::from(step[a] < 0)) as u8;
    }
}

fn oracle_run(rays_per: usize, far_ok: bool) -> [u64; 5] {
    // [rays, tied (literal), tied (narrow), mismatches (tied, narrow), hits]
    let mut s = [0u64; 5];
    for (ei, e) in extents().iter().enumerate() {
        for kind in [0u32, 1, 2, 3, 4, 7] {
            let w = world(kind, *e, 4000 + ei as u64 * 16 + kind as u64);
            let mut rng = Rng::new(8, ei as u64, kind);
            let mut rays: Vec<Ray> = (0..rays_per).map(|_| rand_ray(&mut rng, e)).collect();
            rays.extend(
                adversarial_rays(e, 77 + kind as u64, rays_per / 2)
                    .into_iter()
                    .filter(|r| far_ok || near(e, r, 4096)),
            );
            for (i, ray) in rays.iter().enumerate() {
                let t_max = [f32::INFINITY, 0.0, 37.5, 1.0, 7.5, f32::from_bits(1), 1500.0][i % 7];
                let Ok(theirs) = oracle(&w, ray, t_max) else { continue };
                let (hit_l, tied_l) = ref_oracle(&w, ray, t_max, true);
                let (hit_n, tied_n) = ref_oracle(&w, ray, t_max, false);
                assert_eq!(
                    (theirs.hit, theirs.tied),
                    (hit_l, tied_l),
                    "oracle differs: {ray:?}, t_max {t_max:e}"
                );
                assert_eq!(hit_n, hit_l);
                assert!(!tied_n || tied_l, "the narrow reading flags a subset");
                let v = cast_reference(&w, ray, t_max).unwrap().hit.map(|h| (h.voxel, h.face));
                if v != hit_n {
                    assert!(
                        tied_n,
                        "untied mismatch under the narrow t_max reading: {ray:?}, t_max {t_max:e}: V {v:?}, oracle {hit_n:?}"
                    );
                    s[3] += 1;
                }
                s[0] += 1;
                s[1] += u64::from(tied_l);
                s[2] += u64::from(tied_n);
                s[4] += u64::from(hit_n.is_some());
            }
        }
    }
    s
}

/// The crate's oracle equals the reviewer's oracle (hit, face and the tied flag) under the literal
/// reading, and mode V differs from the oracle only on rays that are tied even under the narrower
/// reading (t_max decisions only inside the extent).
#[test]
fn oracle_equals_the_reviewers_and_v_mismatches_only_on_tied_rays() {
    let s = oracle_run(800, false);
    println!(
        "reviewer oracle: {} rays, {} hits, tied {} (literal) / {} (narrow), {} tied mismatches, 0 untied",
        s[0], s[4], s[1], s[2], s[3]
    );
    assert!(s[1] > s[2] && s[2] > 0 && s[3] > 0, "the test must exercise both readings and tied mismatches");
}

/// `cargo test --release -p vx-raycast --test review -- --ignored --nocapture`. Same checks as
/// above on 10^6 valid rays (invalid ones, about 1/40 of the random rays, are not counted),
/// including the far adversarial rays.
#[test]
#[ignore = "long: 10^6 rays against the reviewer's oracle; run in release with --ignored"]
fn oracle_equals_the_reviewers_on_a_million_rays() {
    let s = oracle_run(38_000, true);
    println!(
        "reviewer oracle: {} rays, {} hits, tied {} (literal) / {} (narrow), {} tied mismatches, 0 untied",
        s[0], s[4], s[1], s[2], s[3]
    );
    assert!(s[0] >= 1_000_000);
}

// ---------------------------------------------------------------------------------------------
// Side structures of modes C and A against brute force over voxels.
// ---------------------------------------------------------------------------------------------

/// Occupancy grids of a world at brick, sector (32³) and chunk level, from `VoxelQuery::material`
/// of every voxel (not from masks, entries or the view).
struct Grids {
    min_chunk: [i64; 3],
    cdims: [i64; 3],
    brick: Vec<bool>,
    voxel: Vec<bool>,
}

impl Grids {
    fn new(w: &VoxelWorld) -> Grids {
        let e = w.extent();
        let mc = e.min_chunk().as_i64vec3().to_array();
        let cd = e.size_chunks().map(i64::from);
        let vd = cd.map(|c| c * 64);
        let lo = e.min_voxel();
        let mut voxel = vec![false; (vd[0] * vd[1] * vd[2]) as usize];
        let mut brick = vec![false; (vd[0] * vd[1] * vd[2] / 512) as usize];
        for z in 0..vd[2] {
            for y in 0..vd[1] {
                for x in 0..vd[0] {
                    let p = lo + IVec3::new(x as i32, y as i32, z as i32);
                    if w.material(p) != 0 {
                        voxel[(x + vd[0] * (y + vd[1] * z)) as usize] = true;
                        let b = [x >> 3, y >> 3, z >> 3];
                        brick[(b[0] + vd[0] / 8 * (b[1] + vd[1] / 8 * b[2])) as usize] = true;
                    }
                }
            }
        }
        Grids { min_chunk: mc, cdims: cd, brick, voxel }
    }

    fn bdims(&self) -> [i64; 3] {
        self.cdims.map(|c| c * 8)
    }

    /// Whether the brick-grid box `[lo, hi]` (relative, inclusive) holds a non-empty brick.
    fn bricks_any(&self, lo: [i64; 3], hi: [i64; 3]) -> bool {
        let d = self.bdims();
        for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                for x in lo[0]..=hi[0] {
                    if self.brick[(x + d[0] * (y + d[1] * z)) as usize] {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// Occupancy of a cell of `2^k` bricks per axis (k = 2: sectors, k = 3: chunks).
    fn cells_any(&self, k: u32, lo: [i64; 3], hi: [i64; 3]) -> bool {
        self.bricks_any(lo.map(|x| x << k), hi.map(|x| ((x + 1) << k) - 1))
    }

    fn voxel_at(&self, rel: [i64; 3]) -> bool {
        let d = self.cdims.map(|c| c * 64);
        self.voxel[(rel[0] + d[0] * (rel[1] + d[1] * rel[2])) as usize]
    }
}

/// The greedy growth of ADR 0020 §5 written from the text: rounds until nothing grows; in each
/// round the faces +x, −x, +y, −y, +z, −z one at a time, each slab taken from the box as grown so
/// far; a face grows iff its slab is empty, inside the grid and within `cap` of `c`.
fn greedy(c: [i64; 3], dims: [i64; 3], cap: i64, any: &dyn Fn([i64; 3], [i64; 3]) -> bool) -> [u8; 6] {
    let (mut lo, mut hi) = (c, c);
    loop {
        let mut grew = false;
        for a in 0..3 {
            for up in [true, false] {
                let n = if up { hi[a] + 1 } else { lo[a] - 1 };
                if n < 0 || n >= dims[a] || (n - c[a]).abs() > cap {
                    continue;
                }
                let (mut sl, mut sh) = (lo, hi);
                sl[a] = n;
                sh[a] = n;
                if !any(sl, sh) {
                    if up {
                        hi[a] = n;
                    } else {
                        lo[a] = n;
                    }
                    grew = true;
                }
            }
        }
        if !grew {
            break;
        }
    }
    [hi[0] - c[0], c[0] - lo[0], hi[1] - c[1], c[1] - lo[1], hi[2] - c[2], c[2] - lo[2]].map(|x| x as u8)
}

fn side_worlds() -> Vec<VoxelWorld> {
    let mut out = Vec::new();
    // Long extents so that the caps are reached and would be exceeded without them (20 chunks =
    // 40 sectors along x; 17 chunks along z): content only in the last two chunk layers along
    // the long axis, so long empty runs exist; the third world is small and busy.
    let specs: [([i32; 3], [u32; 3], usize); 3] =
        [([-9, 0, 0], [20, 1, 2], 0), ([0, -1, 0], [2, 3, 17], 2), ([1, 1, 1], [3, 2, 2], 9)];
    for (i, (min, size, long)) in specs.iter().enumerate() {
        let e = Extent::from_chunks(IVec3::from_array(*min), *size).unwrap();
        let lo = e.min_voxel();
        let seed = 900 + i as u64;
        let (long, first) = (*long, if *long < 3 { size[*long] as i32 - 2 } else { 0 });
        // Occupied spots: single voxels, solid bricks, a solid chunk (Uniform), plus edits.
        let src = move |p: IVec3| -> MaterialId {
            let q = p - lo;
            let c = IVec3::new(q.x >> 6, q.y >> 6, q.z >> 6);
            if long < 3 && c[long] < first {
                return 0;
            }
            let hc = h(seed, c);
            let r = h(seed ^ 1, p);
            match hc % 5 {
                0 => 2,
                1 => u16::from(r.is_multiple_of(300)),
                2 => u16::from((q.x >> 3) % 3 == 1 && (q.y >> 3) % 4 == 2 && (q.z >> 3) % 2 == 0) * 3,
                _ => u16::from(r.is_multiple_of(5000)),
            }
        };
        let mut w = VoxelWorld::build(e, &src).unwrap();
        let mut rng = Rng::new(seed, 2, 0x51DE);
        let size_v = e.max_voxel() - e.min_voxel();
        for tick in 0..4u64 {
            let mut c = IVec3::new(
                rng.range_i32(0, size_v.x + 1),
                rng.range_i32(0, size_v.y + 1),
                rng.range_i32(0, size_v.z + 1),
            );
            if long < 3 {
                c[long] = rng.range_i32(first * 64, size_v[long] + 1);
            }
            let shape = Shape::sphere((lo + c).as_i64vec3(), rng.range_i64(1, 20)).unwrap();
            let op = if tick % 2 == 0 {
                EditOp::carve(shape, MatFilter::Any)
            } else {
                EditOp::fill(shape, 4, MatFilter::Any).unwrap()
            };
            w.apply(tick, &[op]);
        }
        out.push(w);
    }
    out
}

/// Mode C's Chebyshev radii and mode A's sector AADF, brick AADF and cell masks against brute
/// force over voxels, with the reviewer's own greedy growth.
#[test]
fn side_structures_equal_brute_force() {
    let (mut cubes, mut cap15, mut sectors, mut cap31, mut bricks, mut cap3, mut masks) =
        (0, 0, 0, 0, 0, 0, 0);
    let (mut beyond15, mut beyond31) = (0, 0);
    for w in side_worlds() {
        let g = Grids::new(&w);
        let tracer = Tracer::new(&w);
        let cc = tracer.chunk_cubes().unwrap();
        let sa = tracer.sector_accel().unwrap();
        let cd = g.cdims;
        // C: largest r <= 15 whose clipped cube holds only empty chunks.
        for z in 0..cd[2] {
            for y in 0..cd[1] {
                for x in 0..cd[0] {
                    let c = [x, y, z];
                    if g.cells_any(3, c, c) {
                        continue;
                    }
                    let mut r = 0;
                    while r < 15 {
                        let lo = [0, 1, 2].map(|a| (c[a] - r - 1).max(0));
                        let hi = [0, 1, 2].map(|a| (c[a] + r + 1).min(cd[a] - 1));
                        if g.cells_any(3, lo, hi) {
                            break;
                        }
                        r += 1;
                    }
                    let abs = [0, 1, 2].map(|a| c[a] + g.min_chunk[a]);
                    assert_eq!(cc.radius(abs) as i64, r, "Chebyshev radius of chunk {abs:?}");
                    cubes += 1;
                    cap15 += u64::from(r == 15);
                    // Would radius 16 also be empty (so the cap binds)?
                    let lo = [0, 1, 2].map(|a| (c[a] - 16).max(0));
                    let hi = [0, 1, 2].map(|a| (c[a] + 16).min(cd[a] - 1));
                    beyond15 += u64::from(r == 15 && !g.cells_any(3, lo, hi));
                }
            }
        }
        // A: sectors.
        let sd = cd.map(|c| c * 2);
        assert_eq!(sa.sector_dims().map(|x| x as i64), sd);
        let mut occupied = 0;
        for z in 0..sd[2] {
            for y in 0..sd[1] {
                for x in 0..sd[0] {
                    let s = [x, y, z];
                    let occ = g.cells_any(2, s, s);
                    assert_eq!(sa.sector_occupied(s.map(|v| v as usize)), occ, "sector {s:?}");
                    if occ {
                        occupied += 1;
                        continue;
                    }
                    let want = greedy(s, sd, 31, &|l, h| g.cells_any(2, l, h));
                    assert_eq!(sa.sector_aadf(s.map(|v| v as usize)), want, "sector AADF {s:?}");
                    sectors += 1;
                    cap31 += u64::from(want.contains(&31));
                    beyond31 += u64::from(greedy(s, sd, 32, &|l, h| g.cells_any(2, l, h)) != want);
                }
            }
        }
        assert_eq!(sa.occupied_sectors(), occupied);
        // A: brick AADF (cap 3, unclamped) for empty bricks of occupied sectors.
        let bd = g.bdims();
        for z in 0..bd[2] {
            for y in 0..bd[1] {
                for x in 0..bd[0] {
                    let b = [x, y, z];
                    let s = b.map(|v| v >> 2);
                    if !g.cells_any(2, s, s) || g.bricks_any(b, b) {
                        continue;
                    }
                    let want = greedy(b, bd, 3, &|l, h| g.bricks_any(l, h));
                    let babs = [0, 1, 2].map(|a| b[a] + 8 * g.min_chunk[a]);
                    assert_eq!(sa.brick_aadf(babs), want, "brick AADF {babs:?}");
                    bricks += 1;
                    cap3 += u64::from(want.contains(&3));
                }
            }
        }
        // A: cell masks of every non-empty brick of every Node chunk, in N2 rank order.
        for z in 0..cd[2] {
            for y in 0..cd[1] {
                for x in 0..cd[0] {
                    let abs = [x + g.min_chunk[0], y + g.min_chunk[1], z + g.min_chunk[2]];
                    let key = ChunkKey::lod0(abs[0] as i32, abs[1] as i32, abs[2] as i32);
                    if !matches!(w.chunk_entry(key).unwrap().value(), EntryValue::Node { .. }) {
                        continue;
                    }
                    let mut rank = 0;
                    for i in 0..512 {
                        let [bx, by, bz] = vx_voxel::n2::n2_inv(i).map(|v| v as i64);
                        let b = [x * 8 + bx, y * 8 + by, z * 8 + bz];
                        if !g.bricks_any(b, b) {
                            continue;
                        }
                        let mut m = 0u64;
                        for lz in 0..8 {
                            for ly in 0..8 {
                                for lx in 0..8 {
                                    if g.voxel_at([b[0] * 8 + lx, b[1] * 8 + ly, b[2] * 8 + lz]) {
                                        m |= 1 << ((lx >> 1) + 4 * (ly >> 1) + 16 * (lz >> 1));
                                    }
                                }
                            }
                        }
                        assert_eq!(
                            sa.cell_mask(abs, rank),
                            m,
                            "cell mask of brick {b:?} (rank {rank}) in {abs:?}"
                        );
                        rank += 1;
                        masks += 1;
                    }
                }
            }
        }
    }
    println!(
        "side structures: {cubes} radii ({cap15} at 15, {beyond15} capped), {sectors} sector AADFs \
         ({cap31} reach 31, {beyond31} capped), {bricks} brick AADFs ({cap3} reach 3), {masks} cell masks"
    );
    assert!(cap15 > 0 && cap31 > 0 && cap3 > 0 && masks > 100);
    assert!(beyond15 > 0 && beyond31 > 0, "the caps must bind: {beyond15}, {beyond31}");
}

// ---------------------------------------------------------------------------------------------
// compare_modes reports exactly what a plain sequential loop computes.
// ---------------------------------------------------------------------------------------------

/// A view whose Empty entries claim the largest AADF box (15 on every face): mode B then skips
/// through occupied chunks, so B mismatches V on many rays in many blocks.
struct LyingView<'a>(&'a VoxelWorld);

impl VoxelGridView for LyingView<'_> {
    fn extent(&self) -> Extent {
        VoxelGridView::extent(self.0)
    }
    fn entry(&self, chunk: ChunkKey) -> Option<ChunkEntry> {
        self.0.entry(chunk).map(|e| if e.aadf().is_some() { ChunkEntry::empty([15; 6]) } else { e })
    }
    fn node(&self, node_ref: u32) -> NodeView<'_> {
        self.0.node(node_ref)
    }
    fn payload(&self, node_ref: u32, brick_ref: u32) -> BrickPayload<'_> {
        self.0.payload(node_ref, brick_ref)
    }
}

/// The report a plain loop computes: per mode (mismatches, first 8 mismatching ray indices,
/// (count, sum, p99, max) of total / outer / inner steps), plus invalid and hit counts.
type PlainMode = (Mode, u64, Vec<usize>, [(u64, u64, u64, u64); 3]);
type PlainAcc = (Mode, u64, Vec<usize>, [Vec<u64>; 3]);

fn plain_report<V: VoxelGridView + ?Sized>(
    t: &Tracer<'_, V>,
    rays: &[Ray],
    t_max: f32,
) -> (u64, u64, Vec<PlainMode>) {
    let (mut invalid, mut hits) = (0, 0);
    let mut per: Vec<PlainAcc> =
        Mode::ALL.iter().map(|&m| (m, 0, Vec::new(), [Vec::new(), Vec::new(), Vec::new()])).collect();
    for (i, ray) in rays.iter().enumerate() {
        let Ok(v) = t.cast_counted(Mode::V, ray, t_max) else {
            invalid += 1;
            continue;
        };
        hits += u64::from(v.hit.is_some());
        for p in per.iter_mut() {
            let got = t.cast_counted(p.0, ray, t_max).unwrap();
            if got.hit != v.hit {
                p.1 += 1;
                if p.2.len() < 8 {
                    p.2.push(i);
                }
            }
            let Steps { outer, inner } = got.steps;
            p.3[0].push(outer as u64 + inner as u64);
            p.3[1].push(outer as u64);
            p.3[2].push(inner as u64);
        }
    }
    let stats = |mut v: Vec<u64>| {
        v.sort();
        let n = v.len() as u64;
        (n, v.iter().sum(), v[(v.len() - 1) * 99 / 100], *v.last().unwrap())
    };
    let out =
        per.into_iter().map(|(m, mm, ex, [a, b, c])| (m, mm, ex, [stats(a), stats(b), stats(c)])).collect();
    (invalid, hits, out)
}

fn as_plain(r: &ModeReport) -> (u64, u64, Vec<PlainMode>) {
    let s = |x: &vx_raycast::StepStats| {
        assert_eq!(x.mean, x.sum as f64 / x.count as f64);
        (x.count, x.sum, x.p99, x.max)
    };
    let modes = r
        .modes
        .iter()
        .map(|m| {
            (
                m.mode,
                m.mismatches,
                m.examples.iter().map(|e| e.index).collect(),
                [s(&m.steps), s(&m.outer), s(&m.inner)],
            )
        })
        .collect();
    (r.invalid, r.hits, modes)
}

/// `compare_modes` and `compare_modes_with` (0–4 workers, schedule fuzzing) equal a plain
/// sequential loop: mismatch counts, the first mismatching rays in ray order across blocks, and
/// the step statistics. The lying view makes mode B mismatch in many blocks.
#[test]
fn compare_modes_equals_a_plain_loop_for_every_schedule() {
    let e = Extent::from_chunks(IVec3::new(-1, 0, 0), [3, 1, 2]).unwrap();
    let w = world(7, e, 4242);
    let lying = LyingView(&w);
    let tracer = Tracer::new(&lying);
    let mut rng = Rng::new(5, 5, 5);
    // 5 blocks of 1024 rays and a partial one; invalid rays included.
    let rays: Vec<Ray> = (0..5 * 1024 + 300).map(|_| rand_ray(&mut rng, &e)).collect();
    let want = plain_report(&tracer, &rays, f32::INFINITY);
    let b = want.2.iter().find(|m| m.0 == Mode::B).unwrap();
    assert!(b.1 > 100 && b.2.len() == 8, "mode B must mismatch on many rays: {}", b.1);
    assert!(want.0 > 0, "invalid rays included");
    // Mismatches must occur in several blocks, not only the first.
    let late = (0..rays.len()).filter(|&i| i >= 2048).any(|i| {
        let r = &rays[i];
        tracer.cast(Mode::B, r, f32::INFINITY).ok() != tracer.cast(Mode::V, r, f32::INFINITY).ok()
    });
    assert!(late);
    assert_eq!(as_plain(&compare_modes(&lying, &rays, f32::INFINITY)), want, "compare_modes");
    for cfg in [
        JobConfig::new(0),
        JobConfig::new(1),
        JobConfig::new(4),
        JobConfig::new(3).with_schedule_fuzz(Some(9)),
        JobConfig::new(2).with_schedule_fuzz(Some(10)),
    ] {
        let jobs = JobSystem::with_config(cfg.clone());
        assert_eq!(as_plain(&compare_modes_with(&tracer, &jobs, &rays, f32::INFINITY)), want, "{cfg:?}");
    }
}

// ---------------------------------------------------------------------------------------------
// Step counts computed by hand from the prototypes' convention.
// ---------------------------------------------------------------------------------------------

#[test]
fn step_counts_by_hand() {
    let counts = |w: &VoxelWorld, r: Ray| -> Vec<(Mode, (u32, u32), Option<VoxelHit>)> {
        let t = Tracer::new(w);
        Mode::ALL
            .iter()
            .map(|&m| {
                let c = t.cast_counted(m, &r, f32::INFINITY).unwrap();
                (m, (c.steps.outer, c.steps.inner), c.hit)
            })
            .collect()
    };
    let steps = |v: Vec<(Mode, (u32, u32), Option<VoxelHit>)>| {
        v.into_iter().map(|(m, s, _)| (m, s)).collect::<Vec<_>>()
    };
    // 3 x 3 x 1 chunks, one solid voxel at (100, 100, 5) in chunk (1, 1, 0); a ray along +x at
    // y = 5.5, z = 5.5 crosses chunks (0..2, 0, 0) and leaves. B: the AADF box of chunk (0,0,0)
    // is x 0..2 (the +y slab meets chunk (1,1,0)): one skip. C: every radius is 0 (each cube of
    // radius 1 meets chunk (1,1,0)): three skips. T1: 24 bricks. A: the sector AADF box of
    // sector (0,0,0) grows to x 0..5, y 0..2, z 0..1: one skip. V: 192 voxels + 1 outside.
    let e = Extent::from_chunks(IVec3::ZERO, [3, 3, 1]).unwrap();
    let w = VoxelWorld::build(e, &|p: IVec3| u16::from(p == IVec3::new(100, 100, 5))).unwrap();
    let r = Ray::new(IVec3::new(0, 5, 5), Vec3::splat(0.5), Vec3::X);
    assert_eq!(
        steps(counts(&w, r)),
        vec![
            (Mode::V, (193, 0)),
            (Mode::T1, (24, 0)),
            (Mode::B, (1, 0)),
            (Mode::C, (3, 0)),
            (Mode::A, (1, 0))
        ]
    );
    // Start inside a Uniform chunk: one look-up in every accelerated mode, FACE_NONE, t = +0.
    let e1 = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
    let full = VoxelWorld::build(e1, &|_p: IVec3| 6u16).unwrap();
    let c = counts(&full, Ray::new(IVec3::new(3, 4, 5), Vec3::splat(0.5), Vec3::new(0.3, -0.4, 0.5)));
    for (m, s, h) in c {
        assert_eq!(h, Some(VoxelHit { voxel: IVec3::new(3, 4, 5), face: FACE_NONE, t: 0.0 }));
        assert_eq!(s, (1, 0), "mode {m:?}");
    }
    // From outside: V counts the 10 voxels before the extent; the other modes do not count the
    // entry. A solid voxel at (10, 5, 5): T1 brick 0 (empty) then brick 1 voxels 8, 9, 10.
    let w = VoxelWorld::build(e1, &|p: IVec3| u16::from(p == IVec3::new(10, 5, 5))).unwrap();
    let c = counts(&w, Ray::new(IVec3::new(-10, 5, 5), Vec3::splat(0.5), Vec3::X));
    for (_, _, h) in &c {
        assert_eq!(*h, Some(VoxelHit { voxel: IVec3::new(10, 5, 5), face: 0, t: 19.5 }));
    }
    assert_eq!(
        steps(c),
        vec![(Mode::V, (21, 0)), (Mode::T1, (2, 3)), (Mode::B, (2, 4)), (Mode::C, (2, 4)), (Mode::A, (2, 3))]
    );
    // An empty 32³ group inside a Node: solid voxel at (40, 5, 5), ray along +x from x = 0.5.
    // T1: bricks 0–4 empty, brick 5 voxel 40. B, C: group x 0..31 (one zero mask word), brick
    // 4, then brick 5: block 40..43, voxel 40. A: sector 0's AADF box stops at sector 1 (x
    // 0..31), brick 4's AADF box clamped to sector 1 (x 32..39), brick 5: cell 40..41, voxel 40.
    let w = VoxelWorld::build(e1, &|p: IVec3| u16::from(p == IVec3::new(40, 5, 5))).unwrap();
    assert_eq!(
        steps(counts(&w, Ray::new(IVec3::new(0, 5, 5), Vec3::splat(0.5), Vec3::X))),
        vec![(Mode::V, (41, 0)), (Mode::T1, (6, 1)), (Mode::B, (3, 2)), (Mode::C, (3, 2)), (Mode::A, (3, 2))]
    );
    // A full brick with two materials (a payload with `full = 1`, not inline uniform) is a hit at
    // the brick look-up in every accelerated mode, like a uniform brick: brick 0 skipped, brick 1
    // hit at its first voxel (8, 5, 5).
    let w = VoxelWorld::build(e1, &|p: IVec3| {
        if (8..16).contains(&p.x) && p.y < 8 && p.z < 8 { 1 + (p.y & 1) as u16 } else { 0 }
    })
    .unwrap();
    let c = counts(&w, Ray::new(IVec3::new(0, 5, 5), Vec3::splat(0.5), Vec3::X));
    for (_, _, h) in &c {
        assert_eq!(*h, Some(VoxelHit { voxel: IVec3::new(8, 5, 5), face: 0, t: 7.5 }));
    }
    assert_eq!(
        steps(c),
        vec![(Mode::V, (9, 0)), (Mode::T1, (2, 0)), (Mode::B, (2, 0)), (Mode::C, (2, 0)), (Mode::A, (2, 0))]
    );
    // Mode A's brick AADF box is clamped to its sector (02 §6.2, `aadf_vs_masks` mode 4): solid
    // voxels at (2, 30, 5) (sector 0 occupied) and (62, 5, 5); ray along +x from x = 24.5
    // (brick 3). Brick 3's cap-3 box is x 0..6 in bricks, clamped to x 0..3: exit at x = 32;
    // brick 4's box x 1..6 clamped to 4..6: exit at x = 56; brick 7: cells 56, 58, 60 empty,
    // cell 62, voxel 62. Without the clamp A would take 2 outer steps.
    let two = [IVec3::new(2, 30, 5), IVec3::new(62, 5, 5)];
    let w = VoxelWorld::build(e1, &move |p: IVec3| u16::from(two.contains(&p))).unwrap();
    let c = counts(&w, Ray::new(IVec3::new(24, 5, 5), Vec3::splat(0.5), Vec3::X));
    for (_, _, h) in &c {
        assert_eq!(*h, Some(VoxelHit { voxel: IVec3::new(62, 5, 5), face: 0, t: 37.5 }));
    }
    assert_eq!(
        steps(c),
        vec![(Mode::V, (39, 0)), (Mode::T1, (5, 7)), (Mode::B, (5, 5)), (Mode::C, (5, 5)), (Mode::A, (3, 5))]
    );
}

// ---------------------------------------------------------------------------------------------
// Coverage of the adversarial set (ADR 0020 Verification, ADR 0002 §5).
// ---------------------------------------------------------------------------------------------

/// The adversarial set contains every item of ADR 0020's list: integer and half-integer origins;
/// axis-aligned and 45° directions; ±0.0 and ±subnormal components (frac: +0.0, −0.0 and a
/// positive subnormal, the valid ones; dir: all four); components below 1e-8; frac near 1;
/// origins on boundaries; origins outside the extent up to 2^23 away (2^23 exactly included);
/// and t_max 0, finite and +∞. Every generated ray is valid.
#[test]
fn adversarial_set_covers_the_adr_list() {
    let e = Extent::from_chunks(IVec3::new(-2, 1, 0), [3, 2, 1]).unwrap();
    let (lo, hi) = (e.min_voxel().as_i64vec3().to_array(), e.max_voxel().as_i64vec3().to_array());
    let rays = adversarial_rays(&e, 31337, 20_000);
    let w = VoxelWorld::new(e);
    let mut seen = std::collections::BTreeSet::new();
    for r in &rays {
        assert!(cast_reference(&w, r, 0.0).is_ok(), "every adversarial ray is valid: {r:?}");
        let f = r.frac.to_array();
        let d = r.dir.to_array();
        let c = r.cell.as_i64vec3().to_array();
        let mut mark = |k: &'static str, b: bool| {
            if b {
                seen.insert(k);
            }
        };
        mark("integer origin", f.iter().all(|&x| x == 0.0));
        mark("half-integer origin", f.iter().all(|&x| x == 0.5));
        let big: Vec<f32> = d.iter().copied().filter(|x| x.abs() >= 1e-8).collect();
        mark("axis-aligned", big.len() == 1);
        mark(
            "axis-aligned, others exactly 0",
            big.len() == 1 && d.iter().filter(|&&x| x == 0.0).count() == 2,
        );
        mark("45 degrees (2 axes)", big.len() == 2 && big[0].abs() == big[1].abs());
        mark("45 degrees (3 axes)", big.len() == 3 && big.iter().all(|x| x.abs() == big[0].abs()));
        for x in d {
            mark("dir +0.0", x.to_bits() == 0);
            mark("dir -0.0", x.to_bits() == (-0.0f32).to_bits());
            mark("dir +subnormal", x.is_subnormal() && x > 0.0);
            mark("dir -subnormal", x.is_subnormal() && x < 0.0);
            mark("dir normal below 1e-8", x.is_normal() && x.abs() < 1e-8);
            mark("|dir| = 1", x.abs() == 1.0);
        }
        for x in f {
            mark("frac +0.0", x.to_bits() == 0);
            mark("frac -0.0", x.to_bits() == (-0.0f32).to_bits());
            mark("frac +subnormal", x.is_subnormal() && x > 0.0);
            mark("frac near 1", x == FRAC_MAX);
        }
        for a in 0..3 {
            mark(
                "on a chunk boundary inside",
                f[a] == 0.0 && c[a] > lo[a] && c[a] <= hi[a] && c[a].rem_euclid(64) == 0,
            );
            mark("on the extent's low boundary", f[a] == 0.0 && c[a] == lo[a]);
            mark("on the extent's high boundary", f[a] == 0.0 && c[a] == hi[a] + 1);
            mark("outside, 1 away", c[a] == lo[a] - 1 || c[a] == hi[a] + 1);
            mark("outside, 2^23 away", c[a] == lo[a] - (1 << 23) || c[a] == hi[a] + (1 << 23));
        }
    }
    let t = vx_raycast::ADVERSARIAL_T_MAX;
    if t.contains(&0.0) {
        seen.insert("t_max 0");
    }
    if t.iter().any(|x| x.is_finite() && *x > 0.0) {
        seen.insert("t_max finite");
    }
    if t.contains(&f32::INFINITY) {
        seen.insert("t_max +inf");
    }
    let want = [
        "integer origin",
        "half-integer origin",
        "axis-aligned",
        "axis-aligned, others exactly 0",
        "45 degrees (2 axes)",
        "45 degrees (3 axes)",
        "dir +0.0",
        "dir -0.0",
        "dir +subnormal",
        "dir -subnormal",
        "dir normal below 1e-8",
        "|dir| = 1",
        "frac +0.0",
        "frac -0.0",
        "frac +subnormal",
        "frac near 1",
        "on a chunk boundary inside",
        "on the extent's low boundary",
        "on the extent's high boundary",
        "outside, 1 away",
        "outside, 2^23 away",
        "t_max 0",
        "t_max finite",
        "t_max +inf",
    ];
    let missing: Vec<&str> = want.iter().copied().filter(|k| !seen.contains(k)).collect();
    assert!(missing.is_empty(), "the adversarial set lacks: {missing:?}");
}
