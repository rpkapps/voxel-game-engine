//! Tests written by the independent reviewer (AGENTS.md rule 8), designed to break the fixture
//! contract rather than confirm it:
//!
//! * random sub-boxes (and the extent's far corner) built through `Fixture::build_region` equal
//!   a world built by sampling the generator's column and voxel functions directly, voxel by
//!   voxel, without the crate's per-column `top` bound, chunk classes or window source; and every
//!   chunk of those boxes generated alone equals the built world;
//! * worker counts 2, 4 and 7 (the implementer's test covers 0, 1 and 3);
//! * the seed changes the *shape* of the W-TG family, not only the materials;
//! * `chunks` with repeated and unsorted keys; keys above LOD 0;
//! * `WorldCounts` (the numbers handed to B-REP-1 and B-ID-1) against `VoxelWorld::stats` and a
//!   brute-force count over every brick of a fixture sub-box;
//! * a source scan of the generation code for the operations ADR 0002 §4 and §6 ban (f32/f64
//!   transcendentals, `mul_add`, hash-map iteration, wall-clock time);
//! * tests added for mutations of `src/` that the suite did not catch (review record in the
//!   README): the documented seed rule on every prototype hash input, the window source's brick
//!   cache across chunks, chunk classes one voxel away from Uniform, W-CITY's wall styles, and
//!   the window count of a build.

use std::collections::BTreeMap;

use vx_core::{IVec3, rng64};
use vx_fixtures::generate::{
    ChunkClass, ColumnGen, DEFAULT_WINDOW, WindowSource, column_block, gen_chunk, gen_chunk_alone,
};
use vx_fixtures::stats::WorldCounts;
use vx_fixtures::{Fixture, FixtureId};
use vx_jobs::JobSystem;
use vx_voxel::{BrickView, ChunkKey, Extent, MaterialId, VoxelQuery, VoxelWorld};

fn region(min: [i32; 3], size: [u32; 3]) -> Extent {
    Extent::from_chunks(IVec3::new(min[0], min[1], min[2]), size).unwrap()
}

/// A world over `e` built by sampling `g`'s column and voxel functions at every voxel (columns
/// cached per region), with no chunk hint: independent of `generate`'s blocks, `top` bounds,
/// chunk classes and `WindowSource`.
fn direct_world<G: ColumnGen>(g: &G, e: Extent) -> VoxelWorld {
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let nx = (hi.x - lo.x + 1) as usize;
    let nz = (hi.z - lo.z + 1) as usize;
    let cols: Vec<G::Col> = (0..nz)
        .flat_map(|z| (0..nx).map(move |x| (x, z)))
        .map(|(x, z)| g.column(lo.x + x as i32, lo.z + z as i32))
        .collect();
    let sample = |p: IVec3| -> MaterialId {
        let c = &cols[(p.x - lo.x) as usize + nx * (p.z - lo.z) as usize];
        g.voxel(c, p.x, p.y, p.z)
    };
    VoxelWorld::build(e, &sample).unwrap()
}

fn direct_world_of(f: &Fixture, e: Extent) -> VoxelWorld {
    match (f.tg_gen(), f.city_gen()) {
        (Some(g), None) => direct_world(&g, e),
        (None, Some(g)) => direct_world(&g, e),
        _ => unreachable!("every fixture has exactly one generator"),
    }
}

/// Random column boxes of each fixture (1–2 chunks in x, 1 in z, chunk layers 0..8, where all
/// the content lies), drawn with the counter RNG, plus the box at the extent's far corner over
/// the full height (it touches the top and the far faces of the extent).
fn random_boxes(id: FixtureId) -> Vec<Extent> {
    let s = id.size_chunks();
    let mut v = Vec::new();
    for i in 0..3u64 {
        let r = rng64(0x5EED_F1C5, 0, id as u32, i);
        let w = 1 + (r & 1) as u32;
        let x = ((r >> 8) % (s[0] - w + 1) as u64) as i32;
        let z = ((r >> 32) % s[2] as u64) as i32;
        v.push(region([x, 0, z], [w, s[1].min(8), 1]));
    }
    v.push(region([s[0] as i32 - 1, 0, s[2] as i32 - 1], [1, s[1], 1]));
    v
}

#[test]
fn random_sub_boxes_equal_direct_sampling_and_chunks_alone() {
    let jobs = JobSystem::new(2);
    for id in FixtureId::ALL {
        let f = Fixture::canonical(id);
        let mut nonempty_chunks = 0;
        for e in random_boxes(id) {
            let w = f.build_region(e, &jobs).unwrap();
            let d = direct_world_of(&f, e);
            assert!(w.content_hash_stream() == d.content_hash_stream(), "{id} {e:?}: content differs");
            for key in e.chunks_morton() {
                assert_eq!(w.chunk_entry(key), d.chunk_entry(key), "{id} {key:?}: entry differs");
                let c = f.chunk(key);
                assert_eq!(c.key, key);
                for n in 0..512 {
                    assert!(c.brick_materials(n) == w.brick(key.brick(n)).to_materials(), "{id} {key:?} {n}");
                }
            }
            nonempty_chunks += w.nonempty_chunks().count();
        }
        assert!(nonempty_chunks > 0, "{id}: the random boxes have content");
    }
}

#[test]
fn more_worker_counts_give_the_same_world() {
    for id in FixtureId::ALL {
        let e = random_boxes(id)[0];
        let f = Fixture::canonical(id);
        let base = f.build_region(e, &JobSystem::new(0)).unwrap().content_hash_stream();
        for n in [2, 4, 7] {
            let w = f.build_region(e, &JobSystem::new(n)).unwrap();
            assert!(w.content_hash_stream() == base, "{id}: {n} workers");
        }
    }
}

#[test]
fn the_seed_changes_the_shape_of_the_w_tg_family() {
    // The README says another seed changes "shape and materials". A seed that reached only the
    // material rules would still change `content_hash`, so the shape is checked on its own.
    for id in [FixtureId::WTg, FixtureId::WRubM1, FixtureId::WTgL] {
        let a = Fixture::canonical(id).tg_gen().unwrap();
        let b = Fixture::new(id, 7).tg_gen().unwrap();
        let (mut h_differs, mut n) = (0, 0);
        for z in (0..4096).step_by(61) {
            for x in (0..4096).step_by(67) {
                let (ca, cb) = (a.proto_column(x, z), b.proto_column(x, z));
                h_differs += (ca.0 != cb.0) as u32;
                n += 1;
            }
        }
        assert!(h_differs * 2 > n, "{id}: terrain height differs in only {h_differs} of {n} columns");
        // Debris occupancy too.
        let differs = (0..4096)
            .filter(|&i| a.debris(i, 3 * i % 509, 7 * i % 4093) != b.debris(i, 3 * i % 509, 7 * i % 4093))
            .count();
        assert!(differs > 1000, "{id}: debris differs in only {differs} of 4096 cells");
    }
}

#[test]
fn chunks_accepts_repeated_and_unsorted_keys() {
    let jobs = JobSystem::new(3);
    let f = Fixture::canonical(FixtureId::WRubM1);
    let a = ChunkKey::lod0(45, 3, 45);
    let b = ChunkKey::lod0(46, 3, 45);
    let outside = ChunkKey::lod0(64, 3, 45);
    let keys = [b, a, outside, b, a, a];
    let got = f.chunks(&keys, &jobs);
    assert_eq!(got.len(), keys.len());
    for (k, c) in keys.iter().zip(&got) {
        assert!(*c == f.chunk(*k), "{k:?}");
    }
    assert!(got[0].class != vx_fixtures::generate::ChunkClass::Empty);
    assert!(f.chunks(&[], &jobs).is_empty());
}

#[test]
#[should_panic(expected = "LOD 0")]
fn chunk_panics_above_lod_0() {
    // The fixtures are LOD 0 only (ADR 0020 §4); a LOD-1 key must not come back as an empty
    // chunk, which a caller could take for content.
    Fixture::canonical(FixtureId::WTg).chunk(ChunkKey::new(1, 8, 1, 8));
}

#[test]
#[should_panic(expected = "LOD 0")]
fn chunks_panics_above_lod_0() {
    Fixture::canonical(FixtureId::WTg)
        .chunks(&[ChunkKey::lod0(8, 1, 8), ChunkKey::new(2, 8, 1, 8)], &JobSystem::new(0));
}

/// Bricks by kind, bricks by number of distinct materials, voxels per material.
type BruteCounts = (BTreeMap<&'static str, u64>, BTreeMap<u32, u64>, BTreeMap<MaterialId, u64>);

/// Brute-force counts over every brick of `w` through the query interface only.
fn brute_counts(w: &VoxelWorld) -> BruteCounts {
    let mut kinds = BTreeMap::new();
    let mut distinct = BTreeMap::new();
    let mut per_mat = BTreeMap::new();
    for key in w.extent().chunks_morton() {
        for n in 0..512 {
            let view = w.brick(key.brick(n));
            let kind = match &view {
                BrickView::Empty => continue,
                BrickView::Uniform(_) => "uniform",
                BrickView::Mixed(m) if m.is_full() => "full_mixed",
                BrickView::Mixed(_) => "partial",
            };
            *kinds.entry(kind).or_default() += 1;
            let mats = view.to_materials();
            let mut set = std::collections::BTreeSet::new();
            for &m in mats.iter().filter(|&&m| m != 0) {
                set.insert(m);
                *per_mat.entry(m).or_default() += 1;
            }
            *distinct.entry(set.len() as u32).or_default() += 1;
        }
    }
    (kinds, distinct, per_mat)
}

#[test]
fn world_counts_equal_brute_force_and_voxel_stats_on_fixture_content() {
    let jobs = JobSystem::new(2);
    for (id, e) in [
        (FixtureId::WRubM1, region([45, 0, 45], [1, 8, 1])),
        (FixtureId::WCity, region([5, 0, 6], [2, 8, 1])),
        (FixtureId::WTg, region([17, 0, 16], [1, 8, 1])),
    ] {
        let w = Fixture::canonical(id).build_region(e, &jobs).unwrap();
        let c = WorldCounts::of(&w);
        let s = w.stats();
        assert_eq!(
            (c.chunks_empty, c.chunks_uniform, c.chunks_node, c.bricks_in_uniform_chunks),
            (s.chunks_empty, s.chunks_uniform, s.chunks_node, s.bricks_in_uniform_chunks),
            "{id}"
        );
        assert_eq!(
            (c.node_bricks_uniform, c.node_bricks_full_mixed, c.node_bricks_partial, c.raw_mode_bricks),
            (s.node_bricks_uniform, s.node_bricks_full_mixed, s.node_bricks_partial, s.raw_mode_bricks),
            "{id}"
        );
        assert_eq!(
            (c.payload_bytes, c.node_blob_bytes, c.nonempty_voxels()),
            (s.payload_bytes, s.node_blob_bytes, s.nonempty_voxels),
            "{id}"
        );
        let (kinds, distinct, per_mat) = brute_counts(&w);
        let k = |name: &str| kinds.get(name).copied().unwrap_or(0);
        assert_eq!(k("uniform"), c.node_bricks_uniform + c.bricks_in_uniform_chunks, "{id}");
        assert_eq!(
            (k("full_mixed"), k("partial")),
            (c.node_bricks_full_mixed, c.node_bricks_partial),
            "{id}"
        );
        assert_eq!(distinct, c.distinct_materials_per_brick, "{id}");
        assert_eq!(per_mat, c.voxels_per_material, "{id}");
        assert!(
            c.node_bricks_partial > 0 && c.node_bricks_full_mixed > 0 && distinct.len() >= 3,
            "{id}: {distinct:?}"
        );
    }
}

/// The non-test part of a source file: everything before its first `#[cfg(test)]`.
fn non_test_source(path: &std::path::Path) -> String {
    let s = std::fs::read_to_string(path).unwrap();
    match s.find("#[cfg(test)]") {
        Some(i) => s[..i].to_string(),
        None => s,
    }
}

#[test]
fn generation_code_uses_no_banned_operation() {
    // ADR 0002 §4 and §6: no f32/f64 transcendental outside vx_core::dmath, no mul_add, no
    // hash-map iteration, no wall-clock time in generation. `floor`, `ceil` and `round` are
    // listed too: the crate replaces them with exact integer conversions.
    const BANNED: [&str; 26] = [
        ".sin(",
        ".cos(",
        ".tan(",
        ".sin_cos(",
        ".exp(",
        ".exp2(",
        ".exp_m1(",
        ".ln(",
        ".ln_1p(",
        ".log(",
        ".log2(",
        ".log10(",
        ".powf(",
        ".powi(",
        ".atan(",
        ".atan2(",
        ".asin(",
        ".acos(",
        ".cbrt(",
        ".hypot(",
        "mul_add",
        ".floor(",
        ".ceil(",
        ".round(",
        "HashMap",
        "SystemTime",
    ];
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).collect();
    files.sort();
    assert!(files.len() >= 9, "{files:?}");
    let mut hits = Vec::new();
    for f in &files {
        let src = non_test_source(f);
        for (ln, line) in src.lines().enumerate() {
            let code = line.split("//").next().unwrap_or("");
            for b in BANNED.iter().chain(["Instant", "HashSet", "thread_rng", ".tanh("].iter()) {
                if code.contains(b) {
                    hits.push(format!("{}:{}: {b}", f.display(), ln + 1));
                }
            }
        }
    }
    assert!(hits.is_empty(), "banned operations in generation code: {hits:#?}");
}

/// The prototype's column code (`aadf_vs_masks::build_grid`), copied again here with the seed
/// rule the crate documents applied by hand: `k = seed * 0x9E37_79B9_7F4A_7C15` XORed into every
/// `hash` input (`rnd`, the blade height, the debris cells). Seed 0 is the prototype.
mod seeded_proto {
    pub fn hash(mut x: u64) -> u64 {
        x = x.wrapping_add(0x9E3779B97F4A7C15);
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
        x ^ (x >> 31)
    }
    pub fn rnd(x: i64, z: i64, s: u64, k: u64) -> f32 {
        (hash(
            (x as u64).wrapping_mul(73856093)
                ^ (z as u64).wrapping_mul(83492791)
                ^ s.wrapping_mul(0x51ED27)
                ^ k,
        ) >> 40) as f32
            / (1u64 << 24) as f32
    }
    pub fn vnoise2(x: f32, z: f32, s: u64, k: u64) -> f32 {
        let (xi, zi) = (x.floor() as i64, z.floor() as i64);
        let (fx, fz) = (x - x.floor(), z - z.floor());
        let (ux, uz) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
        let (a, b, c, d) =
            (rnd(xi, zi, s, k), rnd(xi + 1, zi, s, k), rnd(xi, zi + 1, s, k), rnd(xi + 1, zi + 1, s, k));
        let ab = a + (b - a) * ux;
        ab + ((c + (d - c) * ux) - ab) * uz
    }
    pub fn fbm(x: f32, z: f32, s: u64, oct: u32, k: u64) -> f32 {
        let (mut a, mut f, mut v) = (0.5, 1.0, 0.0);
        for o in 0..oct {
            v += a * (vnoise2(x * f, z * f, s + o as u64, k) - 0.5);
            a *= 0.5;
            f *= 2.0;
        }
        v
    }
    /// `(h, g, rt)` of column `(x, z)`.
    pub fn column(x: usize, z: usize, wy: usize, pile: bool, seed: u64) -> (i32, i32, i32) {
        let k = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        let (fx, fz) = (x as f32, z as f32);
        let mut y = 160.0
            + 200.0 * fbm(fx / 2048.0, fz / 2048.0, 1, 4, k)
            + 14.0 * fbm(fx / 24.0, fz / 24.0, 2, 3, k)
            + (rnd(x as i64, z as i64, 3, k) - 0.5) * 2.0;
        let r = vnoise2(fx / 300.0, fz / 300.0, 9, k);
        if r > 0.72 {
            y += (r - 0.72) * 900.0;
        }
        let h = y.clamp(1.0, (wy - 20) as f32) as u16;
        let mut g = if rnd(x as i64, z as i64, 5, k) < 0.25 {
            h + 2 + (hash(((x * 7919 + z) as u64) ^ k) % 9) as u16
        } else {
            h
        };
        let mut rt = 0u16;
        if (1024..2224).contains(&x) && (1024..2224).contains(&z) {
            let pile = (60.0
                + 120.0 * fbm(fx / 160.0, fz / 160.0, 21, 3, k)
                + 40.0 * fbm(fx / 20.0, fz / 20.0, 22, 2, k))
            .max(0.0);
            rt = (h as f32 + pile).min((wy - 2) as f32) as u16;
            g = h;
        }
        if pile {
            let d = (((x as f32 - 2900.0).powi(2) + (z as f32 - 2900.0).powi(2)).sqrt()) / 400.0;
            if d < 1.0 {
                let top = h as f32
                    + 120.0 * (1.0 - d) * (0.75 + 0.5 * vnoise2(x as f32 / 30.0, z as f32 / 30.0, 77, k));
                rt = rt.max(top.min((wy - 2) as f32) as u16);
            }
        }
        (h as i32, g as i32, rt as i32)
    }
    pub fn debris(x: usize, y: usize, z: usize, seed: u64) -> bool {
        let k = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        hash(
            ((x >> 2) as u64).wrapping_mul(0x9E37)
                ^ ((y >> 2) as u64).wrapping_mul(0x85EB_CA6B)
                ^ ((z >> 2) as u64).wrapping_mul(0xC2B2_AE35)
                ^ k,
        ) % 100
            < 45
    }
}

#[test]
fn seeded_columns_follow_the_documented_seed_rule() {
    // Catches a prototype-family hash input that does not receive the seed (for example the
    // large-scale terrain fBm), which `determinism_and_seed` cannot see: the materials alone
    // already change the hash.
    for (wy, pile) in [(512usize, false), (512, true), (1024, false)] {
        for seed in [0u64, 1, 7, 0xDEAD_BEEF_0123_4567] {
            let id = match (wy, pile) {
                (512, false) => FixtureId::WTg,
                (512, true) => FixtureId::WRubM1,
                _ => FixtureId::WTgL,
            };
            let g = Fixture::new(id, seed).tg_gen().unwrap();
            for (x, z) in [
                (1000usize, 1000usize),
                (1100, 2200),
                (2900, 2900),
                (2700, 3300),
                (1200, 896),
                (4095, 17),
                (16000, 9000),
            ] {
                for (dx, dz) in [(0, 0), (1, 0), (0, 1), (37, 53)] {
                    let (x, z) = (x + dx, z + dz);
                    let (h, gg, rt, _, _) = g.proto_column(x as i32, z as i32);
                    assert_eq!(
                        (h, gg, rt),
                        seeded_proto::column(x, z, wy, pile, seed),
                        "{id} seed {seed} ({x}, {z})"
                    );
                    for y in [0usize, 4, 200, 333, 510] {
                        assert_eq!(
                            g.debris(x as i32, y as i32, z as i32),
                            seeded_proto::debris(x, y, z, seed)
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn window_source_resets_its_brick_cache_between_chunks() {
    // Two chunks of W-TG with different content at the same N2 brick index, sampled one after
    // the other outside the builder's order.
    let f = Fixture::canonical(FixtureId::WTg);
    let g = f.tg_gen().unwrap();
    let e = region([16, 0, 16], [2, 8, 2]);
    let jobs = JobSystem::new(1);
    let src = WindowSource::new(&g, e, &jobs, 3);
    let mut checked = 0;
    for y in [160, 200, 240, 280] {
        for (a, b) in [
            ((1024, y, 1024), (1088, y, 1024)),
            ((1100, y, 1030), (1100, y, 1094)),
            ((1030, y, 1100), (1094, y, 1100)),
        ] {
            for p in [IVec3::new(a.0, a.1, a.2), IVec3::new(b.0, b.1, b.2), IVec3::new(a.0, a.1, a.2)] {
                assert_eq!(vx_voxel::WorldSource::material(&src, p), f.material(p), "{p}");
                checked += 1;
            }
        }
    }
    // The pairs are meaningful only if some differ.
    let differ = [160, 200, 240, 280]
        .iter()
        .filter(|&&y| f.material(IVec3::new(1024, y, 1024)) != f.material(IVec3::new(1088, y, 1024)))
        .count();
    assert!(differ > 0 && checked == 36);
}

/// A generator that is all `m` except voxel `odd` (world coordinates), which is `odd_mat`.
struct AllButOne {
    m: MaterialId,
    odd: IVec3,
    odd_mat: MaterialId,
}
impl ColumnGen for AllButOne {
    type Col = ();
    fn column(&self, _x: i32, _z: i32) {}
    fn top(&self, _c: &()) -> i32 {
        i32::MAX
    }
    fn voxel(&self, _c: &(), x: i32, y: i32, z: i32) -> MaterialId {
        if IVec3::new(x, y, z) == self.odd { self.odd_mat } else { self.m }
    }
}

#[test]
fn chunk_classes_one_voxel_from_uniform() {
    // One different (or empty) voxel in the first, a middle or the last N2 brick of a chunk makes
    // it Mixed; without it the chunk is Uniform. The builder through `WindowSource` agrees with
    // direct sampling.
    let e = region([-1, 0, 0], [2, 1, 1]);
    let jobs = JobSystem::new(2);
    for odd in [
        IVec3::new(0, 0, 0),
        IVec3::new(63, 63, 63),
        IVec3::new(5, 40, 33),
        IVec3::new(-1, 63, 63),
        IVec3::new(-64, 0, 0),
    ] {
        for odd_mat in [0, 4, 7] {
            let g = AllButOne { m: 7, odd, odd_mat };
            let key = ChunkKey::from_voxel(0, odd);
            let c = gen_chunk_alone(&g, key);
            let expect = if odd_mat == 7 { ChunkClass::Uniform(7) } else { ChunkClass::Mixed };
            assert_eq!(c.class, expect, "{odd} {odd_mat}");
            let src = WindowSource::new(&g, e, &jobs, DEFAULT_WINDOW);
            let w = VoxelWorld::build(e, &src).unwrap();
            let d = direct_world(&g, e);
            assert!(w.content_hash_stream() == d.content_hash_stream(), "{odd} {odd_mat}");
            for k in e.chunks_morton() {
                assert_eq!(w.chunk_entry(k), d.chunk_entry(k), "{odd} {odd_mat} {k:?}");
            }
        }
    }
}

#[test]
fn city_wall_styles_golden() {
    // Bit `i + 8 j` set iff building (i, j) has masonry walls (canonical seed). Pins the style
    // rule (probability 1/2 per building, `rng64` stream 0xC1_0001), which no default test
    // fixed: the sub-box golden contains only building (0, 0).
    let g = Fixture::canonical(FixtureId::WCity).city_gen().unwrap();
    let mut mask = 0u64;
    for j in 0..8 {
        for i in 0..8 {
            mask |= (g.masonry(i, j) as u64) << (i + 8 * j);
        }
    }
    assert_eq!(mask, CITY_STYLE_GOLDEN, "{mask:#018x}");
    // The same mask from the documented rule, with `vx_core::rng64` directly: building (i, j) is
    // masonry iff the top bit of `rng64(seed, 0, 0xC1_0001, i | j << 42)` is 0 (`chance(r, 1, 2)`
    // maps the high 32 bits to 0..2; `pack3(i, 0, j) = i | j << 42`).
    let mut by_rule = 0u64;
    for j in 0..8u64 {
        for i in 0..8u64 {
            by_rule |= ((rng64(0, 0, 0xC1_0001, i | j << 42) >> 63 == 0) as u64) << (i + 8 * j);
        }
    }
    assert_eq!(by_rule, CITY_STYLE_GOLDEN);
    assert!((20..=44).contains(&mask.count_ones()), "about half masonry: {}", mask.count_ones());
}

/// Masonry wall styles of W-CITY's 64 buildings (`city_wall_styles_golden`).
const CITY_STYLE_GOLDEN: u64 = 0x2ae0_5aff_e378_1560;

#[test]
fn a_build_generates_whole_windows() {
    // `DEFAULT_WINDOW` chunks per window (fewer only at the end): a window source that
    // regenerated one chunk per request would give the same content, so the count is checked.
    let f = Fixture::canonical(FixtureId::WTg);
    let g = f.tg_gen().unwrap();
    let jobs = JobSystem::new(2);
    for (e, window) in
        [(region([0, 0, 0], [3, 8, 2]), 5usize), (region([10, 0, 20], [2, 8, 2]), DEFAULT_WINDOW)]
    {
        let src = WindowSource::new(&g, e, &jobs, window);
        VoxelWorld::build(e, &src).unwrap();
        let n = e.chunk_count() as u64;
        let st = src.stats();
        assert_eq!(
            (st.windows, st.window_chunks, st.single_chunks),
            (n.div_ceil(window as u64), n, 0),
            "{e:?}"
        );
    }
}

#[test]
fn gen_chunk_checks_its_block_in_every_profile() {
    // In release the precondition was a `debug_assert`: a block of another chunk column
    // silently gave that column's content.
    let g = Fixture::canonical(FixtureId::WTg).tg_gen().unwrap();
    let block = column_block(&g, 16, 16);
    let r = std::panic::catch_unwind(|| gen_chunk(&g, ChunkKey::lod0(17, 3, 16), &block));
    assert!(r.is_err(), "a mismatched block must be refused");
    let ok = gen_chunk(&g, ChunkKey::lod0(16, 3, 16), &block);
    assert!(ok == gen_chunk_alone(&g, ChunkKey::lod0(16, 3, 16)));
}
