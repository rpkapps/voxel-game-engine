//! Fixture contract tests: determinism, chunk locality, worker-count independence, extents,
//! report 03's building counts inside W-CITY, sub-box goldens and view goldens (default tests),
//! and full-world goldens (`#[ignore]`d: run in release, see each test).

use std::time::Instant;

use vx_core::{IVec3, rng64};
use vx_fixtures::city::{BUILDING_BASE_Y, BUILDING_OFFSET, CELL, CELLS};
use vx_fixtures::stats::{WorldCounts, peak_rss_bytes};
use vx_fixtures::{Fixture, FixtureId, building};
use vx_jobs::JobSystem;
use vx_voxel::{ChunkKey, Extent, VoxelQuery, VoxelWorld};

fn region(min: [i32; 3], size: [u32; 3]) -> Extent {
    Extent::from_chunks(IVec3::new(min[0], min[1], min[2]), size).unwrap()
}

/// The default-test sub-boxes, one per fixture (chunk coordinates, full fixture height):
///
/// * W-TG: the rubble field's south-west corner (voxels 1024..1152), rubble, turf, grass;
/// * W-RUB-M1: the pile's centre (2880..3008), pile on top of turf;
/// * W-CITY: a strip from the road (x 128) across curb, sidewalk and yard into building (0, 0)'s
///   south-west corner (x 447), z 384..447;
/// * W-TG-L: terrain at (12800, 12800), outside W-TG's 4096² area.
fn sub_box(id: FixtureId) -> Extent {
    match id {
        FixtureId::WTg => region([16, 0, 16], [2, 8, 2]),
        FixtureId::WRubM1 => region([45, 0, 45], [2, 8, 2]),
        FixtureId::WCity => region([2, 0, 6], [5, 8, 1]),
        FixtureId::WTgL => region([200, 0, 200], [2, 16, 2]),
    }
}

/// Golden `content_hash` of `sub_box(id)` built with the canonical seed (provisional material
/// ids included: a change to `materials` changes these on purpose).
fn sub_box_golden(id: FixtureId) -> u64 {
    match id {
        FixtureId::WTg => 0x7578_f01a_5585_43f3,
        FixtureId::WRubM1 => 0x8615_9440_ebd8_413e,
        FixtureId::WCity => 0xfb14_ef2d_b68d_5fd9,
        FixtureId::WTgL => 0x3a27_ffdb_c69a_d121,
    }
}

fn assert_bricks_equal(a: &VoxelWorld, b: &VoxelWorld, e: Extent) -> u64 {
    let mut nonempty = 0;
    for key in e.chunks_morton() {
        for n in 0..512 {
            let bk = key.brick(n);
            let (ma, mb) = (a.brick(bk).to_materials(), b.brick(bk).to_materials());
            assert!(ma == mb, "brick {bk:?} differs");
            nonempty += ma.iter().any(|&m| m != 0) as u64;
        }
    }
    nonempty
}

#[test]
fn sub_box_goldens() {
    let jobs = JobSystem::new(2);
    let mut report = Vec::new();
    for id in FixtureId::ALL {
        let w = Fixture::canonical(id).build_region(sub_box(id), &jobs).unwrap();
        let c = WorldCounts::of(&w);
        assert!(c.chunks_node > 0 && c.nonempty_voxels() > 0, "{id}: the sub-box has content");
        report.push((id, w.content_hash()));
    }
    let wrong: Vec<String> = report
        .iter()
        .filter(|&&(id, h)| h != sub_box_golden(id))
        .map(|(id, h)| format!("{id}: {h:#018x}"))
        .collect();
    assert!(wrong.is_empty(), "sub-box goldens differ: {wrong:?}");
}

#[test]
fn determinism_and_seed() {
    let jobs = JobSystem::new(0);
    for id in FixtureId::ALL {
        let e = sub_box(id);
        let a = Fixture::canonical(id).build_region(e, &jobs).unwrap();
        let b = Fixture::canonical(id).build_region(e, &jobs).unwrap();
        assert_eq!(a.content_hash_stream(), b.content_hash_stream(), "{id}");
        let other = Fixture::new(id, 7).build_region(e, &jobs).unwrap();
        assert_ne!(a.content_hash(), other.content_hash(), "{id}: the seed changes the content");
    }
}

#[test]
fn worker_count_independence() {
    for id in FixtureId::ALL {
        let e = sub_box(id);
        let hashes: Vec<u64> = [0, 1, 3]
            .iter()
            .map(|&n| Fixture::canonical(id).build_region(e, &JobSystem::new(n)).unwrap().content_hash())
            .collect();
        assert!(hashes.iter().all(|&h| h == hashes[0]), "{id}: {hashes:x?}");
        // `chunks` on 0 and 3 workers, and `chunk` alone, give the same chunks.
        let keys = e.chunks_morton();
        let f = Fixture::canonical(id);
        let a = f.chunks(&keys, &JobSystem::new(0));
        let b = f.chunks(&keys, &JobSystem::new(3));
        assert!(a == b, "{id}");
        for (k, c) in keys.iter().zip(&a).step_by(5) {
            assert!(f.chunk(*k) == *c, "{id} {k:?}");
        }
    }
}

#[test]
fn chunk_locality() {
    // A world over a sub-box equals the same sub-box of a world over a larger box, which equals
    // the chunks generated alone and the generator's point function.
    let jobs = JobSystem::new(2);
    for id in FixtureId::ALL {
        let big = sub_box(id);
        let lo = big.min_chunk();
        let s = big.size_chunks();
        let small = region([lo.x + s[0] as i32 - 1, 1, lo.z], [1, 3, s[2]]);
        let f = Fixture::canonical(id);
        let wb = f.build_region(big, &jobs).unwrap();
        let ws = f.build_region(small, &jobs).unwrap();
        let nonempty = assert_bricks_equal(&wb, &ws, small);
        assert!(nonempty > 0, "{id}: the compared box has content");
        for key in small.chunks_morton() {
            let c = f.chunk(key);
            for n in 0..512 {
                assert!(c.brick_materials(n) == ws.brick(key.brick(n)).to_materials(), "{id} {key:?} {n}");
            }
        }
        // Point samples (counter RNG) against the generator's point function.
        let (min, max) = (small.min_voxel(), small.max_voxel());
        for i in 0..2000u64 {
            let r = rng64(1, 0, id as u32, i);
            let p = IVec3::new(
                min.x + (r % (max.x - min.x + 1) as u64) as i32,
                min.y + ((r >> 20) % (max.y - min.y + 1) as u64) as i32,
                min.z + ((r >> 40) % (max.z - min.z + 1) as u64) as i32,
            );
            assert_eq!(ws.material(p), f.material(p), "{id} {p:?}");
        }
    }
}

#[test]
fn w_tg_l_extends_w_tg() {
    // The same generator: inside W-TG's 4096 x 4096 area, W-TG-L's voxels below y = 512 are
    // W-TG's and the voxels above are empty (wherever W-TG's height clamps do not bind; the
    // ignored `tg::tests::all_columns_equal_the_prototype` reports whether they bind anywhere).
    let jobs = JobSystem::new(2);
    let small = region([16, 0, 16], [2, 8, 2]);
    let tall = region([16, 0, 16], [2, 16, 2]);
    let a = Fixture::canonical(FixtureId::WTg).build_region(small, &jobs).unwrap();
    let b = Fixture::canonical(FixtureId::WTgL).build_region(tall, &jobs).unwrap();
    assert!(assert_bricks_equal(&a, &b, small) > 0);
    let above = region([16, 8, 16], [2, 8, 2]);
    assert!(
        above
            .chunks_morton()
            .iter()
            .all(|&k| matches!(b.chunk_entry(k).unwrap().value(), vx_voxel::EntryValue::Empty(_)))
    );
}

#[test]
fn extents_of_built_worlds() {
    let jobs = JobSystem::new(0);
    for id in FixtureId::ALL {
        let e = sub_box(id);
        let w = Fixture::canonical(id).build_region(e, &jobs).unwrap();
        assert_eq!(w.extent(), e);
        // The fixture extent is chunk-aligned, at most 2^15 voxels per axis, and starts at 0.
        let fe = id.extent();
        assert_eq!(fe.min_voxel(), IVec3::ZERO);
        assert!(fe.size_chunks().iter().all(|&s| s as i64 * 64 <= 1 << 15));
        // Nothing outside the extent: the point function is empty there.
        let f = Fixture::canonical(id);
        let m = fe.max_voxel();
        assert_eq!(f.material(IVec3::new(m.x + 1, 0, 0)), 0);
        assert_eq!(f.material(IVec3::new(0, -1, 0)), 0);
    }
}

/// Non-empty voxels and bricks of building `(i, j)`'s box (chunk-aligned, above the dirt).
fn building_counts(w: &VoxelWorld, i: i32, j: i32) -> (u64, u64) {
    let (bx, bz) = ((i * CELL + BUILDING_OFFSET) / 64, (j * CELL + BUILDING_OFFSET) / 64);
    let by = BUILDING_BASE_Y / 64;
    let (mut voxels, mut bricks) = (0u64, 0u64);
    for cz in bz..bz + 8 {
        for cy in by..by + 7 {
            for cx in bx..bx + 8 {
                let key = ChunkKey::new(0, cx, cy, cz);
                for n in 0..512 {
                    let occ = w.brick(key.brick(n)).occupancy();
                    let c: u64 = occ.iter().map(|o| o.count_ones() as u64).sum();
                    voxels += c;
                    bricks += (c > 0) as u64;
                }
            }
        }
    }
    (voxels, bricks)
}

#[test]
fn city_buildings_have_report_03s_counts() {
    // Two buildings, one with masonry walls and one with concrete walls, built as regions.
    let f = Fixture::canonical(FixtureId::WCity);
    let g = f.city_gen().unwrap();
    let cells: Vec<(i32, i32)> = (0..CELLS * CELLS).map(|k| (k % CELLS, k / CELLS)).collect();
    let masonry = *cells.iter().find(|&&(i, j)| g.masonry(i, j)).unwrap();
    let concrete = *cells.iter().find(|&&(i, j)| !g.masonry(i, j)).unwrap();
    let jobs = JobSystem::new(2);
    for (i, j) in [masonry, concrete] {
        let (bx, bz) = ((i * CELL + BUILDING_OFFSET) / 64, (j * CELL + BUILDING_OFFSET) / 64);
        // One chunk of margin on every side but below: the building's bricks hold nothing else.
        let e = region([bx - 1, 1, bz - 1], [10, 8, 10]);
        let w = f.build_region(e, &jobs).unwrap();
        assert_eq!(building_counts(&w, i, j), (building::VOXELS, building::BRICKS), "building ({i}, {j})");
        assert_eq!((building::VOXELS, building::BRICKS), (12_487_008, 27_648));
    }
}

#[test]
fn view_goldens() {
    let name_eyes = |id: FixtureId| -> Vec<(&'static str, [f64; 3], f64, f64)> {
        Fixture::canonical(id).views().iter().map(|v| (v.name, v.eye, v.yaw_deg, v.pitch_deg)).collect()
    };
    // The W-TG family's eyes follow the prototypes' rule on the canonical worlds (ground under
    // the aerial views: 178 at (400, 400), 211 at (2200, 2200), so the "25 m" views are clamped).
    let tg = vec![
        ("grazing_1.7m", [2048.5, 267.0, 600.5], 0.0, -4.0),
        ("down45_3m", [1500.5, 508.0, 1500.5], 40.0, -45.0),
        ("aerial_25m", [400.5, 511.0, 400.5], 45.0, -20.0),
        ("rubble_1.7m", [1624.5, 238.0, 900.5], 0.0, -8.0),
    ];
    let mut tg_l = tg.clone();
    tg_l[2].1[1] = 1023.0;
    assert_eq!(name_eyes(FixtureId::WTg), tg);
    assert_eq!(name_eyes(FixtureId::WTgL), tg_l);
    assert_eq!(
        name_eyes(FixtureId::WRubM1),
        vec![
            ("site_grazing_20m", [2900.5, 214.0, 2100.5], 0.0, -4.0),
            ("site_aerial_25m", [2200.5, 511.0, 2200.5], 45.0, -30.0),
            ("near_site_look_away", [2900.5, 246.0, 3400.5], 0.0, -4.0),
            ("far_from_site", [600.5, 255.0, 3600.5], 90.0, -4.0),
        ]
    );
    assert_eq!(
        name_eyes(FixtureId::WCity),
        vec![
            ("street_1.7m", [4040.5, 138.0, 4040.5], 225.0, 0.0),
            ("aerial_23m", [1280.5, 1000.0, 1280.5], 45.0, -30.0),
            ("long_street_1.7m", [32.5, 132.0, 5120.5], 90.0, -2.0),
            ("window_1.7m", [4320.5, 139.0, 4176.5], 0.0, 0.0),
        ]
    );
    let all: Vec<_> = FixtureId::ALL.iter().map(|&id| (id, name_eyes(id))).collect();
    for (id, views) in &all {
        assert_eq!(views.len(), 4, "{id}");
        for (name, eye, _, _) in views {
            let p = IVec3::new(eye[0].floor() as i32, eye[1].floor() as i32, eye[2].floor() as i32);
            assert!(id.extent().contains_voxel(p), "{id} {name}: eye inside the extent");
            assert_eq!(Fixture::canonical(*id).material(p), 0, "{id} {name}: eye in empty space");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Full-world goldens. Each builds a whole fixture (minutes in release); run one at a time:
//
//   cargo test --release -p vx-fixtures --test fixtures -- --ignored --exact <name> --nocapture
//
// They check the full `content_hash`, the chunk and brick counts, and (W-TG, W-RUB-M1) the
// prototype's recorded partial-brick count; they print time and peak RSS (VmHWM).
// ---------------------------------------------------------------------------------------------

struct FullGolden {
    hash: u64,
    chunks_node: u64,
    nonempty_bricks: u64,
    node_partial: u64,
    nonempty_voxels: u64,
}

/// Values from `fixture_stats` runs at the canonical seed (README, run records), re-checked by
/// the ignored tests below.
fn full_golden(id: FixtureId) -> FullGolden {
    match id {
        FixtureId::WTg => FullGolden {
            hash: 0x71ea_c971_54cf_844e,
            chunks_node: 14_897,
            nonempty_bricks: 6_270_476,
            node_partial: 797_465,
            nonempty_voxels: 2_960_004_860,
        },
        FixtureId::WRubM1 => FullGolden {
            hash: 0x7876_7b6d_92cb_efd8,
            chunks_node: 14_944,
            nonempty_bricks: 6_301_269,
            node_partial: 827_728,
            nonempty_voxels: 2_968_576_426,
        },
        FixtureId::WCity => FullGolden {
            hash: 0x200e_492d_85ba_8b6d,
            chunks_node: 62_336,
            nonempty_bricks: 16_236_831,
            node_partial: 1_523_758,
            nonempty_voxels: 7_835_758_530,
        },
        FixtureId::WTgL => FullGolden {
            hash: 0x5abe_9104_b92b_20cf,
            chunks_node: 239_303,
            nonempty_bricks: 101_220_178,
            node_partial: 10_669_978,
            nonempty_voxels: 48_365_239_774,
        },
    }
}

fn check_full(id: FixtureId) -> VoxelWorld {
    let t = Instant::now();
    let w = Fixture::canonical(id).build(&JobSystem::new(3)).unwrap();
    let build_s = t.elapsed().as_secs_f64();
    let c = WorldCounts::of(&w);
    let hash = w.content_hash();
    eprintln!(
        "{id}: build {build_s:.1} s, total {:.1} s, VmHWM {:?} bytes, hash {hash:#018x}, node chunks {}, \
         bricks {}, partial {}, voxels {}",
        t.elapsed().as_secs_f64(),
        peak_rss_bytes(),
        c.chunks_node,
        c.nonempty_bricks(),
        c.node_bricks_partial,
        c.nonempty_voxels()
    );
    let g = full_golden(id);
    assert_eq!(
        (hash, c.chunks_node, c.nonempty_bricks(), c.node_bricks_partial, c.nonempty_voxels()),
        (g.hash, g.chunks_node, g.nonempty_bricks, g.node_partial, g.nonempty_voxels),
        "{id}"
    );
    check_sub_boxes_of_the_full_world(id, &w);
    w
}

/// Review addition (chunk locality against the *full* world, which the default tests cannot
/// build): 48 random non-empty chunks and 16 random chunks of the extent, each generated alone,
/// and two random 2 × 2-column regions built with `build_region`, equal the full world brick
/// for brick.
fn check_sub_boxes_of_the_full_world(id: FixtureId, w: &VoxelWorld) {
    let t = Instant::now();
    let f = Fixture::canonical(id);
    let e = id.extent();
    let nonempty: Vec<ChunkKey> = w.nonempty_chunks().collect();
    let all = e.chunks_morton();
    let mut keys = Vec::new();
    for i in 0..64u64 {
        let r = rng64(0xF011, 0, id as u32, i);
        let pool = if i < 48 { &nonempty } else { &all };
        keys.push(pool[(r % pool.len() as u64) as usize]);
    }
    for key in &keys {
        let c = f.chunk(*key);
        for n in 0..512 {
            assert!(c.brick_materials(n) == w.brick(key.brick(n)).to_materials(), "{id} {key:?} brick {n}");
        }
    }
    let s = id.size_chunks();
    let jobs = JobSystem::new(3);
    for i in 0..2u64 {
        let r = rng64(0xF012, 0, id as u32, i);
        let (x, z) = ((r % (s[0] - 1) as u64) as i32, ((r >> 32) % (s[2] - 1) as u64) as i32);
        let sub = region([x, 0, z], [2, s[1], 2]);
        let ws = f.build_region(sub, &jobs).unwrap();
        assert_bricks_equal(w, &ws, sub);
    }
    eprintln!(
        "{id}: 64 chunks alone and 2 regions equal the full world ({:.1} s)",
        t.elapsed().as_secs_f64()
    );
}

/// SYNTHESIS §2.1's W0: the prototype printed `W0 built ... mixed 797465`
/// (`docs/research/prototypes/proto-synthesis/aadf_vs_masks/err_synth.txt`), its count of
/// non-empty bricks that are not full, which is `node_partial` here.
#[test]
#[ignore = "builds all of W-TG (about 3 minutes in release); run with --release --ignored"]
fn full_w_tg() {
    check_full(FixtureId::WTg);
    assert_eq!(full_golden(FixtureId::WTg).node_partial, 797_465);
}

/// SYNTHESIS §2.1's W1: `W1 built ... mixed 827728` (same file).
#[test]
#[ignore = "builds all of W-RUB-M1 (about 3 minutes in release); run with --release --ignored"]
fn full_w_rub_m1() {
    check_full(FixtureId::WRubM1);
    assert_eq!(full_golden(FixtureId::WRubM1).node_partial, 827_728);
}

/// Also checks report 03's counts for all 64 buildings.
#[test]
#[ignore = "builds all of W-CITY (about 12 minutes in release); run with --release --ignored"]
fn full_w_city() {
    let w = check_full(FixtureId::WCity);
    for j in 0..CELLS {
        for i in 0..CELLS {
            assert_eq!(
                building_counts(&w, i, j),
                (building::VOXELS, building::BRICKS),
                "building ({i}, {j})"
            );
        }
    }
}

#[test]
#[ignore = "builds all of W-TG-L (25 to 45 minutes and 6.6 GB in release); run with --release --ignored"]
fn full_w_tg_l() {
    check_full(FixtureId::WTgL);
}
