//! The shared skip function (ADR 0020 §11 Skips steps 1–5 and entry) against the brute-force
//! canonical stepper: `argmin` single steps, the definition of the canonical sequence.

mod common;

use common::{Walked, dir, frac, walk_in, walk_out_of_box};
use vx_core::{IVec3, Rng, Vec3};
use vx_raycast::ray::event_before;
use vx_raycast::skip::{Advance, Entry, count_before, enter, skip_box, step1};
use vx_raycast::{Bounds, MAX_CELL_OUTSIDE, PreparedRay, Ray};

fn prepared(cell: [i64; 3], frac: Vec3, dir: Vec3, bounds: &Bounds) -> PreparedRay {
    let ray = Ray::new(IVec3::new(cell[0] as i32, cell[1] as i32, cell[2] as i32), frac, dir);
    PreparedRay::new(&ray, f32::INFINITY, bounds).expect("valid test ray")
}

fn random_frac(rng: &mut Rng) -> Vec3 {
    Vec3::new(frac(rng), frac(rng), frac(rng))
}

/// The lexicographic count against a linear scan of the definition, with starts up to
/// 2²³ + 2¹⁵ boundaries from the origin (where consecutive crossings of one axis can be equal)
/// and event times taken from the scanned crossings themselves (exact ties).
#[test]
fn count_before_equals_a_linear_scan_including_far_boundaries() {
    let bounds = Bounds { lo: [-100, -50, -80], hi: [155, 77, 300] };
    let mut equal_neighbours = 0u64;
    let mut exact_hits = 0u64;
    for i in 0..60_000u64 {
        let mut rng = Rng::new(11, i, 0x5C);
        let cell = [0, 1, 2].map(|a| rng.range_i64(bounds.lo[a] - 8, bounds.hi[a] + 9));
        let r = prepared(cell, random_frac(&mut rng), dir(&mut rng), &bounds);
        let b = rng.below_u32(3) as usize;
        let a_star = (b + 1 + rng.below_u32(2) as usize) % 3;
        let off = match rng.below_u32(4) {
            0 => rng.range_i64(0, 64),
            1 => rng.range_i64(0, 1 << 16),
            2 => (1 << 23) + rng.range_i64(-64, 1 << 15),
            _ => (1 << 23) - rng.range_i64(0, 64),
        };
        let start = cell[b] + r.step[b] * off;
        let limit = rng.range_i64(0, 300) as u64;
        let n0 = r.bound(b, start);
        let cross_k = |k: u64| r.cross(b, n0 + r.step[b] * k as i64);
        let t_star = match rng.below_u32(5) {
            0 => rng.range_f32(0.0, 1e9),
            1 => rng.range_f32(-10.0, 1e3),
            _ => {
                let k = rng.range_i64(0, limit as i64 + 2) as u64;
                let t = cross_k(k);
                match rng.below_u32(3) {
                    0 => t,
                    1 => f32::from_bits(t.to_bits().wrapping_add(1)),
                    _ => f32::from_bits(t.to_bits().wrapping_sub(1)),
                }
            }
        };
        if !t_star.is_finite() {
            continue;
        }
        let mut scan = 0u64;
        while scan <= limit && event_before(cross_k(scan), b, t_star, a_star) {
            scan += 1;
        }
        for k in 0..limit {
            if cross_k(k) == cross_k(k + 1) {
                equal_neighbours += 1;
            }
        }
        if (0..=limit).any(|k| cross_k(k) == t_star) {
            exact_hits += 1;
        }
        assert_eq!(
            count_before(&r, b, start, t_star, a_star, limit),
            scan,
            "ray {i}: {r:?} b={b} a*={a_star} start={start}"
        );
    }
    eprintln!(
        "count_before: {equal_neighbours} equal consecutive crossings, {exact_hits} queries with t* on a crossing"
    );
    assert!(equal_neighbours > 1000, "the test must exercise equal consecutive crossings");
    assert!(exact_hits > 1000, "the test must exercise t* equal to a crossing");
}

/// Checks `skip_box` from voxel `v` (on the canonical sequence) out of `[lo, hi]` against the
/// stepper; returns whether the result was an exit inside the bounds.
fn check_skip(r: &PreparedRay, bounds: &Bounds, v: [i64; 3], lo: [i64; 3], hi: [i64; 3]) -> bool {
    let want = walk_out_of_box(r, bounds, v, lo, hi);
    let got = skip_box(r, bounds, v, lo, hi);
    match want {
        Walked::Exit(w, t, face) => {
            let got = got.unwrap_or_else(|| panic!("skip_box missed: {r:?} v={v:?} box={lo:?}..{hi:?}"));
            assert_eq!(
                (got.v, got.t.to_bits(), got.face),
                (w, t.to_bits(), face),
                "{r:?} v={v:?} box={lo:?}..{hi:?}"
            );
            true
        }
        Walked::Left => {
            assert!(
                got.is_none_or(|a| !bounds.contains(a.v)),
                "{r:?} v={v:?} box={lo:?}..{hi:?}: got {got:?}"
            );
            false
        }
    }
}

/// Moves `v` along the canonical sequence by up to `n` single steps while it stays inside
/// `bounds`.
fn pre_walk(r: &PreparedRay, bounds: &Bounds, mut v: [i64; 3], n: u64) -> [i64; 3] {
    for _ in 0..n {
        let a: Advance = step1(r, v);
        if !bounds.contains(a.v) {
            break;
        }
        v = a.v;
    }
    v
}

/// `skip_box` against the stepper in random boxes around random points of the canonical
/// sequence: boxes inside the bounds (as the modes use them) and boxes reaching outside.
#[test]
fn skip_box_equals_the_canonical_stepper() {
    let bounds = Bounds { lo: [-70, -40, -90], hi: [60, 80, 40] };
    let (mut exits, mut lefts) = (0u64, 0u64);
    for i in 0..60_000u64 {
        let mut rng = Rng::new(12, i, 0x5C);
        let cell = [0, 1, 2].map(|a| rng.range_i64(bounds.lo[a], bounds.hi[a] + 1));
        let r = prepared(cell, random_frac(&mut rng), dir(&mut rng), &bounds);
        let v = pre_walk(&r, &bounds, cell, rng.range_i64(0, 60) as u64);
        let mut lo = [0, 1, 2].map(|a| v[a] - rng.range_i64(0, 13));
        let mut hi = [0, 1, 2].map(|a| v[a] + rng.range_i64(0, 13));
        if rng.chance(0.75) {
            lo = [0, 1, 2].map(|a| lo[a].max(bounds.lo[a]));
            hi = [0, 1, 2].map(|a| hi[a].min(bounds.hi[a]));
        }
        if check_skip(&r, &bounds, v, lo, hi) {
            exits += 1;
        } else {
            lefts += 1;
        }
    }
    eprintln!("skip_box: {exits} exits, {lefts} left the bounds");
    assert!(exits > 10_000 && lefts > 1_000);
}

/// A one-voxel box is the canonical single step.
#[test]
fn one_voxel_boxes_are_single_steps() {
    let bounds = Bounds { lo: [-64, -64, -64], hi: [63, 63, 63] };
    for i in 0..20_000u64 {
        let mut rng = Rng::new(13, i, 0x5C);
        let cell = [0, 1, 2].map(|a| rng.range_i64(bounds.lo[a], bounds.hi[a] + 1));
        let r = prepared(cell, random_frac(&mut rng), dir(&mut rng), &bounds);
        let v = pre_walk(&r, &bounds, cell, rng.range_i64(0, 50) as u64);
        let s = step1(&r, v);
        match skip_box(&r, &bounds, v, v, v) {
            Some(a) => assert_eq!((a.v, a.t.to_bits(), a.face), (s.v, s.t.to_bits(), s.face)),
            None => panic!("a one-voxel box inside the bounds never misses"),
        }
    }
}

/// A random cell outside `bounds` on 1–3 axes, `dist` voxels away on those axes.
fn outside_cell(rng: &mut Rng, bounds: &Bounds, dist: impl Fn(&mut Rng) -> i64) -> [i64; 3] {
    let axes = 1 + rng.below_u32(7);
    [0, 1, 2].map(|a| {
        if axes & (1 << a) != 0 {
            let d = dist(rng);
            if rng.next_bool() { bounds.lo[a] - d } else { bounds.hi[a] + d }
        } else {
            rng.range_i64(bounds.lo[a], bounds.hi[a] + 1)
        }
    })
}

/// A direction from `cell + frac` toward a random point of the bounds (max component ±1), with
/// a special component sometimes.
fn aimed(rng: &mut Rng, bounds: &Bounds, cell: [i64; 3], f: Vec3) -> Vec3 {
    let target = [0, 1, 2].map(|a| rng.range_i64(bounds.lo[a], bounds.hi[a] + 1) as f64 + rng.next_f64());
    let d = [0, 1, 2].map(|a| target[a] - (cell[a] as f64 + f.to_array()[a] as f64));
    let m = d.iter().fold(0f64, |m, x| m.max(x.abs()));
    let mut d = d.map(|x| (x / m) as f32);
    if rng.chance(0.3) {
        d[rng.below_u32(3) as usize] = common::special(rng);
    }
    Vec3::from_array(d)
}

/// A ray outside on two or three axes, all on the same side at the same distance with the same
/// `frac` and equal direction magnitudes toward the extent: its entering events tie exactly
/// (the lexicographically last one, Z before Y before X, is the one that enters).
fn tied_entry_ray(rng: &mut Rng, bounds: &Bounds) -> PreparedRay {
    let n_out = 2 + rng.below_u32(2) as usize;
    let skip = if n_out == 2 { rng.below_u32(3) as usize } else { 3 };
    let dist = (2f64.powf(rng.range_f64(0.0, 12.0)) as i64).max(1);
    let below = rng.next_bool();
    let fr = frac(rng);
    let m = [1.0f32, 0.75, 0.5, 1.0 / 3.0][rng.below_u32(4) as usize];
    let mut cell = [0i64; 3];
    let mut f = [0f32; 3];
    let mut d = [0f32; 3];
    for a in 0..3 {
        if a == skip {
            cell[a] = rng.range_i64(bounds.lo[a] - 2, bounds.hi[a] + 3);
            f[a] = frac(rng);
            d[a] = if rng.chance(0.5) { common::special(rng) } else { rng.range_f32(-1.0, 1.0) };
        } else {
            cell[a] = if below { bounds.lo[a] - dist } else { bounds.hi[a] + dist };
            f[a] = fr;
            d[a] = if below { m } else { -m };
        }
    }
    prepared(cell, Vec3::from_array(f), Vec3::from_array(d), bounds)
}

/// Entry from outside against the stepper, for origins 1 to 2¹⁶ voxels away (log-uniform), aimed
/// at the extent or random, and rays whose entering events tie exactly.
#[test]
fn enter_equals_the_canonical_stepper() {
    let bounds = Bounds { lo: [64, -128, -32], hi: [191, -1, 95] };
    let (mut entered, mut missed, mut inside) = (0u64, 0u64, 0u64);
    for i in 0..20_000u64 {
        let mut rng = Rng::new(14, i, 0x5C);
        let r = if rng.chance(0.3) {
            tied_entry_ray(&mut rng, &bounds)
        } else {
            let cell = if rng.chance(0.05) {
                [0, 1, 2].map(|a| rng.range_i64(bounds.lo[a], bounds.hi[a] + 1))
            } else {
                outside_cell(&mut rng, &bounds, |rng| (2f64.powf(rng.range_f64(0.0, 16.0)) as i64).max(1))
            };
            let f = random_frac(&mut rng);
            let d = if rng.chance(0.7) { aimed(&mut rng, &bounds, cell, f) } else { dir(&mut rng) };
            prepared(cell, f, d, &bounds)
        };
        let (want, _, _) = walk_in(&r, &bounds);
        match (want, enter(&r, &bounds)) {
            (Some((v, _, 0xFF)), Entry::Inside) => {
                assert_eq!(v, r.cell);
                inside += 1;
            }
            (Some((v, t, face)), Entry::Entered(a)) => {
                assert_eq!((a.v, a.t.to_bits(), a.face), (v, t.to_bits(), face), "{r:?}");
                entered += 1;
            }
            (None, Entry::Miss) => missed += 1,
            (w, g) => panic!("{r:?}: stepper {w:?}, enter {g:?}"),
        }
    }
    eprintln!("enter: {entered} entered, {missed} missed, {inside} inside");
    assert!(entered > 5_000 && missed > 2_000 && inside > 500);
}

/// Origins 2²³ − 3 … 2²³ voxels outside (the largest distance `cast` accepts), aimed at the
/// extent: entry and then skips against the stepper, where |n − cell| ≥ 2²³ and consecutive
/// crossings of one axis can be equal (the merge must take them in boundary order). About
/// 2²³–2²⁴ single steps per ray.
#[test]
fn far_entry_and_skips_with_crossing_ties() {
    let bounds = Bounds { lo: [0, 0, 0], hi: [127, 63, 191] };
    let mut ties = 0u64;
    let mut ties_inside = 0u64;
    let mut far_steps = 0u64;
    let mut checked = 0u64;
    for i in 0..12u64 {
        let mut rng = Rng::new(15, i, 0x5C);
        let cell = outside_cell(&mut rng, &bounds, |rng| MAX_CELL_OUTSIDE - rng.range_i64(0, 4));
        let f = if i % 2 == 0 { Vec3::splat(0.5) } else { random_frac(&mut rng) };
        let d = aimed(&mut rng, &bounds, cell, f);
        let r = prepared(cell, f, d, &bounds);
        let (want, steps, t) = walk_in(&r, &bounds);
        far_steps += steps;
        ties += t;
        let Some((v, wt, wface)) = want else {
            assert_eq!(enter(&r, &bounds), Entry::Miss, "{r:?}");
            continue;
        };
        let Entry::Entered(a) = enter(&r, &bounds) else { panic!("{r:?}: enter disagrees with the stepper") };
        assert_eq!((a.v, a.t.to_bits(), a.face), (v, wt.to_bits(), wface), "{r:?}");
        // Equal consecutive crossings of one axis inside the bounds, where |n − cell| > 2²³.
        let mut last = [f32::NAN; 3];
        let mut u = v;
        loop {
            let s = step1(&r, u);
            let a = s.face as usize / 2;
            ties_inside += u64::from(s.t == last[a]);
            last[a] = s.t;
            if !bounds.contains(s.v) {
                break;
            }
            u = s.v;
        }
        // Skips from the entry voxel and from points further along, far from the origin.
        let mut v = v;
        for _ in 0..200 {
            let lo = [0, 1, 2].map(|a| (v[a] - rng.range_i64(0, 9)).max(bounds.lo[a]));
            let hi = [0, 1, 2].map(|a| (v[a] + rng.range_i64(0, 9)).min(bounds.hi[a]));
            check_skip(&r, &bounds, v, lo, hi);
            checked += 1;
            v = pre_walk(&r, &bounds, v, rng.range_i64(1, 6) as u64);
        }
    }
    eprintln!(
        "far rays: {far_steps} single steps, {ties} equal consecutive crossings before entry, \
         {ties_inside} inside the bounds, {checked} far skips"
    );
    assert!(ties_inside > 100, "far rays must produce equal consecutive crossings where the skips run");
    assert!(checked > 1000);
}
