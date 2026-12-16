//! Independent review (AGENTS.md rule 8) of the harness's metric code: plain recomputations
//! from the definitions, compared with the harness on synthetic worlds and W-TG sub-boxes.
//!
//! Nothing here uses the harness's surface rows, byte counters, layouts or wave code, nor
//! vx-voxel's encoder: the content comes from the generator's point function (or the synthetic
//! source), and every quantity is computed from it as the sources define it:
//!
//! * surface voxels: report 01 §4.1 ("occupied voxels with an empty 6-neighbour"; outside the
//!   grid reads 0, `proto-voxrep` `Grid::get`), and the outside = solid variant;
//! * payload lengths: ADR 0020 §3 (header, `occ` unless full, palette padded to 4 B, index words
//!   of the smallest width in {0, 1, 2, 4, 8}, raw mode above 255 materials);
//! * accounting T: `proto-voxrep` `analyze` (4 B per chunk of the box, 8 + 64 + 64 + 4 B per
//!   non-empty brick of a node chunk, payloads of mixed bricks); accounting R: ADR 0020 §4 (8 B
//!   per entry, blob = 16 B header + 128 B masks + 8 B per non-empty brick padded to 16, then
//!   payloads each padded to 16);
//! * aid layouts: ADR 0005 §5 sizes (cell mask 8 B, summary 4 B, exposed-only compaction
//!   64 + 16 B plus indices of the exposed voxels when the width is ≥ 4 bits and it is smaller);
//! * steps: ADR 0020 §11's canonical sequence stepped here in f32 (mode V), the other modes'
//!   counts from `Tracer::cast_counted`; waves: 02 §4.2 (8 × 4 pixel tiles, util = Σ steps /
//!   Σ 32·max, eff = mean / util).

use crate::{aadf, fmt, rep, surface, views};
use std::collections::BTreeSet;
use vx_bench::json::Json;
use vx_core::{IVec3, Vec3};
use vx_fixtures::generate::ColumnGen;
use vx_fixtures::{Fixture, FixtureId};
use vx_jobs::JobSystem;
use vx_raycast::{Mode, PinholeCamera, Ray, Tracer};
use vx_voxel::{Extent, MaterialId, VoxelWorld};

/// A dense copy of a box's content.
struct Dense {
    lo: [i64; 3],
    d: [i64; 3],
    m: Vec<MaterialId>,
}

impl Dense {
    fn new(e: &Extent, mut f: impl FnMut(i32, i32, i32) -> MaterialId) -> Dense {
        let (lo, hi) = (e.min_voxel(), e.max_voxel());
        let lo = [lo.x as i64, lo.y as i64, lo.z as i64];
        let d = [hi.x as i64 - lo[0] + 1, hi.y as i64 - lo[1] + 1, hi.z as i64 - lo[2] + 1];
        let mut m = vec![0; (d[0] * d[1] * d[2]) as usize];
        for z in 0..d[2] {
            for x in 0..d[0] {
                for y in 0..d[1] {
                    m[((z * d[1] + y) * d[0] + x) as usize] =
                        f((lo[0] + x) as i32, (lo[1] + y) as i32, (lo[2] + z) as i32);
                }
            }
        }
        Dense { lo, d, m }
    }

    /// The fixture's content from its generator's column function.
    fn fixture(id: FixtureId, e: &Extent) -> Dense {
        let g = Fixture::canonical(id).tg_gen().expect("a W-TG-family fixture");
        let mut col = None;
        Dense::new(e, |x, y, z| {
            let c = match col {
                Some((cx, cz, c)) if (cx, cz) == (x, z) => c,
                _ => {
                    let c = g.column(x, z);
                    col = Some((x, z, c));
                    c
                }
            };
            if y > g.top(&c) { 0 } else { g.voxel(&c, x, y, z) }
        })
    }

    fn at(&self, p: [i64; 3]) -> Option<MaterialId> {
        let l = [p[0] - self.lo[0], p[1] - self.lo[1], p[2] - self.lo[2]];
        ((0..3).all(|a| l[a] >= 0 && l[a] < self.d[a]))
            .then(|| self.m[((l[2] * self.d[1] + l[1]) * self.d[0] + l[0]) as usize])
    }
}

const fn r16(n: u64) -> u64 {
    n.div_ceil(16) * 16
}

/// Index width in bits for `k` distinct materials (ADR 0020 §3); 16 = raw mode.
fn width(k: usize) -> u64 {
    match k {
        1 => 0,
        2 => 1,
        3..=4 => 2,
        5..=16 => 4,
        17..=255 => 8,
        _ => 16,
    }
}

fn bucket(k: usize) -> usize {
    match k {
        0 | 1 => 0,
        2 => 1,
        3..=4 => 2,
        5..=8 => 3,
        9..=16 => 4,
        17..=255 => 5,
        _ => 6,
    }
}

/// Everything recomputed from the dense content.
#[derive(Debug, Default, PartialEq, Eq)]
struct Indep {
    surface: u64,
    surface_solid: u64,
    chunks: u64,
    empty: u64,
    uniform: u64,
    node: u64,
    node_bricks: u64,
    inline_uniform: u64,
    full_mixed: u64,
    partial: u64,
    raw: u64,
    payload: u64,
    blob: u64,
    t: u64,
    r: u64,
    hist_all: [u64; 7],
    hist_payload: [u64; 7],
    unexposed_bricks: u64,
    /// Pools: base, cell mask, brick summary, exposed-only.
    pool: [u64; 4],
    exposed_bricks: u64,
    exposed_delta: i64,
}

fn independent(dn: &Dense) -> Indep {
    let mut o = Indep::default();
    // Surface bitmap (outside = empty), and the outside = solid count.
    let n = dn.m.len();
    let mut surf = vec![false; n];
    for z in 0..dn.d[2] {
        for y in 0..dn.d[1] {
            for x in 0..dn.d[0] {
                let p = [dn.lo[0] + x, dn.lo[1] + y, dn.lo[2] + z];
                if dn.at(p) == Some(0) {
                    continue;
                }
                let nb = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]]
                    .map(|d| dn.at([p[0] + d[0], p[1] + d[1], p[2] + d[2]]));
                if nb.iter().any(|m| m.unwrap_or(0) == 0) {
                    o.surface += 1;
                    surf[((z * dn.d[1] + y) * dn.d[0] + x) as usize] = true;
                }
                if nb.contains(&Some(0)) {
                    o.surface_solid += 1;
                }
            }
        }
    }
    let cd = dn.d.map(|v| v / 64);
    o.chunks = (cd[0] * cd[1] * cd[2]) as u64;
    o.pool = [r16(8 * o.chunks); 4];
    for cz in 0..cd[2] {
        for cy in 0..cd[1] {
            for cx in 0..cd[0] {
                // Bricks of the chunk: (n, distinct set, exposed count).
                let mut bricks = Vec::new();
                for bz in 0..8 {
                    for by in 0..8 {
                        for bx in 0..8 {
                            let mut mats = BTreeSet::new();
                            let (mut occ, mut exp) = (0u64, 0u64);
                            let mut first = None;
                            let mut all_same = true;
                            for z in 0..8 {
                                for y in 0..8 {
                                    for x in 0..8 {
                                        let l = [
                                            cx * 64 + bx * 8 + x,
                                            cy * 64 + by * 8 + y,
                                            cz * 64 + bz * 8 + z,
                                        ];
                                        let i = ((l[2] * dn.d[1] + l[1]) * dn.d[0] + l[0]) as usize;
                                        let m = dn.m[i];
                                        match first {
                                            None => first = Some(m),
                                            Some(f) => all_same &= f == m,
                                        }
                                        if m != 0 {
                                            occ += 1;
                                            mats.insert(m);
                                            exp += u64::from(surf[i]);
                                        }
                                    }
                                }
                            }
                            bricks.push((occ, mats, exp, all_same.then_some(first.unwrap_or(0))));
                        }
                    }
                }
                let nonempty: Vec<_> = bricks.iter().filter(|b| b.0 > 0).collect();
                if nonempty.is_empty() {
                    o.empty += 1;
                    continue;
                }
                let single = bricks[0].3;
                if single.is_some_and(|m| m != 0) && bricks.iter().all(|b| b.3 == single) {
                    o.uniform += 1;
                    o.hist_all[0] += 512;
                    o.unexposed_bricks += bricks.iter().filter(|b| b.2 == 0).count() as u64;
                    continue;
                }
                o.node += 1;
                let p = nonempty.len() as u64;
                o.node_bricks += p;
                let head = r16(144 + 8 * p);
                let mut blob = [head; 4];
                for (occ, mats, exp, same) in nonempty {
                    o.unexposed_bricks += u64::from(*exp == 0);
                    let k = mats.len();
                    o.hist_all[bucket(k)] += 1;
                    if *occ == 512 && same.is_some() {
                        o.inline_uniform += 1;
                        continue;
                    }
                    o.hist_payload[bucket(k)] += 1;
                    let full = *occ == 512;
                    if full {
                        o.full_mixed += 1;
                    } else {
                        o.partial += 1;
                    }
                    let w = width(k);
                    o.raw += u64::from(w == 16);
                    let pal = if w == 16 { 0 } else { (2 * k as u64).div_ceil(4) * 4 };
                    let idx = |c: u64| 4 * (c * w).div_ceil(32);
                    let len = 4 + if full { 0 } else { 64 } + pal + idx(*occ);
                    o.payload += len;
                    blob[0] += r16(len);
                    blob[1] += r16(len + 8);
                    blob[2] += r16(len + 4);
                    let ex = len - idx(*occ) + 80 + idx(*exp);
                    if w >= 4 && ex < len {
                        o.exposed_bricks += 1;
                        o.exposed_delta += ex as i64 - len as i64;
                        blob[3] += r16(ex);
                    } else {
                        blob[3] += r16(len);
                    }
                }
                o.blob += blob[0];
                for (k, b) in blob.iter().enumerate() {
                    o.pool[k] += b;
                }
                o.t += 136 + 4 * p;
            }
        }
    }
    o.t += o.payload + 4 * o.chunks;
    o.r = 8 * o.chunks + o.blob;
    o
}

/// The harness's numbers for the same world, in `Indep`'s shape.
fn harness(w: &VoxelWorld) -> (Indep, Json, Json) {
    let jobs = JobSystem::new(2);
    let s = surface::all_chunks(w, &jobs);
    let c = rep::Counts::of(w);
    let t = rep::surface_totals(&s);
    let st = fmt::storage(w, &s);
    let bucket_vals = |j: &Json| {
        let keys = ["1", "2", "3-4", "5-8", "9-16", "17-255", "256+"];
        keys.map(|k| j.get(k).and_then(Json::as_u64).expect("bucket"))
    };
    let (counters, _) = rep::rep_json(&c, &t, None, Json::Null, None, true);
    let out = Indep {
        surface: t.surface,
        surface_solid: t.surface_outside_solid,
        chunks: c.chunks,
        empty: c.chunks_empty,
        uniform: c.chunks_uniform,
        node: c.chunks_node,
        node_bricks: c.node_bricks,
        inline_uniform: c.node_uniform_bricks,
        full_mixed: c.full_mixed_bricks,
        partial: c.partial_bricks,
        raw: c.raw_mode_bricks,
        payload: c.payload_bytes,
        blob: c.blob_bytes,
        t: c.bytes_t(),
        r: c.bytes_r(),
        hist_all: bucket_vals(counters.get("distinct_materials_per_brick").expect("histogram")),
        hist_payload: bucket_vals(
            counters.get("distinct_materials_per_payload_brick").expect("payload-brick histogram"),
        ),
        unexposed_bricks: t.unexposed_bricks,
        pool: st.pool_bytes,
        exposed_bricks: st.exposed_bricks,
        exposed_delta: st.exposed_delta,
    };
    let ids = rep::id_json(&c, &t);
    (out, counters, ids)
}

fn check_world(name: &str, w: &VoxelWorld, dn: &Dense) -> Indep {
    let mine = independent(dn);
    let (theirs, counters, ids) = harness(w);
    assert_eq!(theirs, mine, "{name}: harness (left) vs independent (right)");
    // Ratios as Table A defines them.
    let f = |k: &str| counters.get(k).and_then(Json::as_f64).expect(k);
    assert_eq!(f("t_bytes_per_surface_voxel"), mine.t as f64 / mine.surface as f64, "{name}");
    assert_eq!(f("r_bytes_per_surface_voxel"), mine.r as f64 / mine.surface as f64, "{name}");
    let cols = (dn.d[0] * dn.d[2]) as f64;
    assert_eq!(f("t_bytes_per_column"), mine.t as f64 / cols, "{name}");
    assert_eq!(f("r_bytes_per_column"), mine.r as f64 / cols, "{name}");
    // Ids: one per non-empty brick (512 per Uniform chunk); 6 B saved per unexposed brick.
    let u = |k: &str| ids.get(k).and_then(Json::as_u64).expect(k);
    assert_eq!(u("ids"), mine.node_bricks + 512 * mine.uniform, "{name}");
    assert_eq!(u("unexposed_bricks_holding_ids"), mine.unexposed_bricks, "{name}");
    mine
}

/// A world with every brick kind: a Uniform chunk, a raw-mode brick (300 materials), full mixed,
/// inline uniform (below y = −8), partial bricks of 1–20 materials, and terrain touching the box
/// walls.
fn mixed_world() -> (VoxelWorld, Dense) {
    let e = Extent::from_chunks(IVec3::new(-1, -1, 0), [3, 2, 2]).unwrap();
    let f = |x: i32, y: i32, z: i32| -> MaterialId {
        if (-64..0).contains(&x) && (-64..0).contains(&y) && (0..64).contains(&z) {
            return 7;
        }
        if (64..72).contains(&x) && (0..8).contains(&y) && (8..16).contains(&z) {
            return 100 + ((x - 64) + 8 * y + 64 * (z - 8)) as MaterialId % 300;
        }
        let h = 20 + (x * 5 + z * 3).rem_euclid(13);
        if y >= h {
            return 0;
        }
        if y >= -8 && (x + 3 * y + 5 * z).rem_euclid(29) == 0 {
            return 30 + (x.rem_euclid(20)) as MaterialId;
        }
        if y < h - 9 { 1 } else { 2 }
    };
    let w = VoxelWorld::build(e, &|p: IVec3| f(p.x, p.y, p.z)).unwrap();
    let dn = Dense::new(&e, f);
    (w, dn)
}

#[test]
fn independent_surface_bytes_and_aids_equal_the_harness_on_synthetic_worlds() {
    let (w, dn) = mixed_world();
    let m = check_world("mixed", &w, &dn);
    assert!(
        m.uniform == 1 && m.raw > 0 && m.full_mixed > 0 && m.inline_uniform > 0 && m.partial > 0,
        "{m:?}"
    );
    assert!(m.exposed_bricks > 0, "the raw-mode bricks take the exposed-only variant");
    assert!(m.surface_solid < m.surface);
    for (name, w) in [("tiny", crate::worlds::tiny_world()), ("hills", crate::worlds::hills_world())] {
        let dn = Dense::new(&w.extent(), |x, y, z| vx_voxel::material_via_view(&w, IVec3::new(x, y, z)));
        check_world(name, &w, &dn);
    }
}

/// W-TG sub-boxes: a corner of the fixture (its walls are the box's), the rubble-field edge,
/// and grass terrain. In debug builds only the corner runs (generation is slow there).
#[test]
fn independent_surface_bytes_and_aids_equal_the_harness_on_w_tg_sub_boxes() {
    let boxes: &[([i32; 3], [u32; 3])] = if cfg!(debug_assertions) {
        &[([0, 2, 0], [2, 3, 2])]
    } else {
        &[([0, 0, 0], [2, 8, 2]), ([15, 0, 15], [3, 8, 3]), ([44, 0, 6], [3, 8, 3])]
    };
    let jobs = JobSystem::new(2);
    for &(lo, s) in boxes {
        let e = Extent::from_chunks(IVec3::new(lo[0], lo[1], lo[2]), s).unwrap();
        let w = Fixture::canonical(FixtureId::WTg).build_region(e, &jobs).unwrap();
        let dn = Dense::fixture(FixtureId::WTg, &e);
        let m = check_world(&format!("W-TG@{lo:?}+{s:?}"), &w, &dn);
        assert!(m.node > 0 && m.surface > 0);
    }
}

/// ADR 0020 §11's arithmetic and canonical sequence, written here (mode V): the hit and the
/// number of voxels visited (the harness's and the prototypes' "steps" of mode V).
fn my_v(dn: &Dense, r: &Ray) -> (Option<([i64; 3], u8, u32)>, u32) {
    let flush = |x: f32| if x.is_subnormal() { 0.0 } else { x };
    let frac = r.frac.to_array().map(flush);
    let dir = r.dir.to_array().map(flush);
    // Prepared directions are finite (validation), so `<` is the guard's test.
    let guard = |d: f32| if d.abs() < 1e-8 { if d >= 0.0 { 1e-8f32 } else { -1e-8 } } else { d };
    let g = dir.map(guard);
    let inv = g.map(|x| 1.0 / x);
    let step = g.map(|x| if x > 0.0 { 1i64 } else { -1 });
    let cell = r.cell.to_array().map(|c| c as i64);
    let hi = [0, 1, 2].map(|a| dn.lo[a] + dn.d[a] - 1);
    let (mut v, mut t, mut face, mut steps) = (cell, 0.0f32, 0xFFu8, 0u32);
    loop {
        steps += 1;
        let inside = (0..3).all(|a| dn.lo[a] <= v[a] && v[a] <= hi[a]);
        if inside && dn.at(v).unwrap_or(0) != 0 {
            let t = if t == 0.0 { 0.0 } else { t };
            return (Some((v, face, t.to_bits())), steps);
        }
        if (0..3).any(|a| (v[a] < dn.lo[a] && step[a] < 0) || (v[a] > hi[a] && step[a] > 0)) {
            return (None, steps);
        }
        let cr = |a: usize| {
            let n = if step[a] > 0 { v[a] + 1 } else { v[a] };
            (((n - cell[a]) as f32) - frac[a]) * inv[a]
        };
        let c = [cr(0), cr(1), cr(2)];
        let a = if c[0] <= c[1] && c[0] <= c[2] {
            0
        } else if c[1] <= c[2] {
            1
        } else {
            2
        };
        t = c[a];
        v[a] += step[a];
        face = 2 * a as u8 + u8::from(step[a] < 0);
    }
}

/// Mean, p99 (index ⌊(n − 1)·99/100⌋), max; and the 8 × 4-tile waves of a row-major image.
fn my_stats(v: &[u32]) -> (f64, u64, u64) {
    let mut s = v.to_vec();
    s.sort_unstable();
    let sum: u64 = s.iter().map(|&x| x as u64).sum();
    (sum as f64 / s.len() as f64, s[(s.len() - 1) * 99 / 100] as u64, *s.last().unwrap() as u64)
}

fn my_waves(v: &[u32], w: usize, h: usize) -> (f64, f64) {
    let (mut lane_steps, mut sum) = (0u64, 0u64);
    let mut ty = 0;
    while ty < h {
        let mut tx = 0;
        while tx < w {
            let mut mx = 0;
            for y in ty..(ty + 4).min(h) {
                for x in tx..(tx + 8).min(w) {
                    mx = mx.max(v[y * w + x]);
                }
            }
            lane_steps += 32 * mx as u64;
            tx += 8;
        }
        ty += 4;
    }
    for &s in v {
        sum += s as u64;
    }
    let mean = sum as f64 / v.len() as f64;
    let util = sum as f64 / lane_steps as f64;
    (mean / util, util)
}

/// `normalize(0.35, 0.8, 0.25)` in f64, rounded to f32, then the component of largest
/// magnitude shrunk by one ulp until |d|² ≤ 1 in f64.
fn my_sun() -> Vec3 {
    let n = (0.35f64 * 0.35 + 0.8 * 0.8 + 0.25 * 0.25).sqrt();
    let mut d = [(0.35 / n) as f32, (0.8 / n) as f32, (0.25 / n) as f32];
    while d.iter().map(|&x| x as f64 * x as f64).sum::<f64>() > 1.0 {
        d[1] = f32::from_bits(d[1].to_bits() - 1);
    }
    Vec3::from_array(d)
}

fn compare_view(dn: &Dense, w: &VoxelWorld, cam: &PinholeCamera) {
    let tracer = Tracer::new(w);
    let jobs = JobSystem::new(2);
    let vs = aadf::view_steps(&tracer, &jobs, "v", cam);
    let j = aadf::views_json(std::slice::from_ref(&vs));
    let view = &j.get("views").and_then(Json::as_array).unwrap()[0];
    let modes = view.get("modes").and_then(Json::as_array).unwrap();
    let (wd, ht) = (cam.width as usize, cam.height as usize);
    let sun = my_sun();
    assert_eq!(sun.to_array().map(f32::to_bits), views::sun_dir().to_array().map(f32::to_bits));
    let mut prim = vec![vec![0u32; wd * ht]; 5];
    let mut sunst = vec![vec![0u32; wd * ht]; 5];
    let mut cast = vec![false; wd * ht];
    for py in 0..ht {
        for px in 0..wd {
            let i = py * wd + px;
            let r = cam.ray(px as u32, py as u32);
            let (hit, sv) = my_v(dn, &r);
            prim[0][i] = sv;
            for (k, m) in [Mode::T1, Mode::B, Mode::C, Mode::A].into_iter().enumerate() {
                let t = tracer.cast_counted(m, &r, f32::INFINITY).unwrap();
                assert_eq!(t.hit.map(|h| h.voxel.to_array().map(|c| c as i64)), hit.map(|h| h.0));
                prim[k + 1][i] = t.steps.total() as u32;
            }
            let Some((_, _, tb)) = hit else { continue };
            // Sun ray: origin + dir·(t − 0.05) in f64 from the primary's cell + frac.
            let o: [f64; 3] = std::array::from_fn(|a| {
                (r.cell.to_array()[a] as f64 + r.frac.to_array()[a] as f64)
                    + r.dir.to_array()[a] as f64 * (f32::from_bits(tb) as f64 - 0.05)
            });
            let s = Ray::from_point(o, sun);
            cast[i] = true;
            sunst[0][i] = my_v(dn, &s).1;
            for (k, m) in [Mode::T1, Mode::B, Mode::C, Mode::A].into_iter().enumerate() {
                sunst[k + 1][i] = tracer.cast_counted(m, &s, f32::INFINITY).unwrap().steps.total() as u32;
            }
        }
    }
    assert!(cast.iter().any(|&c| c) && cast.iter().any(|&c| !c), "hits and misses in the view");
    for (k, mj) in modes.iter().enumerate() {
        assert_eq!(vs.primary[k], prim[k], "per-pixel primary steps, mode {k}");
        assert_eq!(vs.sun[k], sunst[k], "per-pixel sun steps, mode {k}");
        for (class, steps) in [("primary", &prim[k]), ("sun", &sunst[k])] {
            let c = mj.get(class).unwrap();
            let all = c.get("steps_all_lanes").unwrap();
            let (mean, p99, max) = my_stats(steps);
            assert_eq!(all.get("mean").and_then(Json::as_f64), Some(mean), "{class} {k}");
            assert_eq!(all.get("p99").and_then(Json::as_u64), Some(p99), "{class} {k}");
            assert_eq!(all.get("max").and_then(Json::as_u64), Some(max), "{class} {k}");
            let (eff, util) = my_waves(steps, wd, ht);
            let wv = c.get("waves").unwrap();
            let e = wv.get("eff_lane_steps_per_ray").and_then(Json::as_f64).unwrap();
            let u = wv.get("simd32_utilisation").and_then(Json::as_f64).unwrap();
            assert!((e - eff).abs() <= 1e-9 * eff && (u - util).abs() <= 1e-12, "{class} {k}: {e} {eff}");
            if class == "sun" {
                let cs: Vec<u32> = steps.iter().zip(&cast).filter(|(_, c)| **c).map(|(s, _)| *s).collect();
                let (mean, p99, max) = my_stats(&cs);
                let cj = c.get("steps_cast_rays").unwrap();
                assert_eq!(cj.get("mean").and_then(Json::as_f64), Some(mean));
                assert_eq!(cj.get("p99").and_then(Json::as_u64), Some(p99));
                assert_eq!(cj.get("max").and_then(Json::as_u64), Some(max));
            }
        }
    }
}

#[test]
fn independent_steps_and_eff_lane_steps_equal_the_harness_for_one_view() {
    let (w, dn) = mixed_world();
    let vfov = vx_fixtures::views::vfov_deg();
    for (k, v) in views::box_views(&w, vfov).iter().enumerate() {
        let mut cam = v.aadf_camera();
        // Full tiles, and an image with partial edge tiles.
        (cam.width, cam.height) = if k % 2 == 0 { (64, 36) } else { (61, 34) };
        compare_view(&dn, &w, &cam);
    }
}

#[test]
fn independent_steps_and_eff_lane_steps_on_a_w_tg_sub_box_view() {
    let e = Extent::from_chunks(IVec3::new(15, 2, 15), [2, 3, 2]).unwrap();
    let jobs = JobSystem::new(2);
    let w = Fixture::canonical(FixtureId::WTg).build_region(e, &jobs).unwrap();
    let dn = Dense::fixture(FixtureId::WTg, &e);
    let v = &views::box_views(&w, vx_fixtures::views::vfov_deg())[0];
    let mut cam = v.aadf_camera();
    (cam.width, cam.height) = (48, 28);
    compare_view(&dn, &w, &cam);
}
