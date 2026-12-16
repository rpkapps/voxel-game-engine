//! W-LIT tests: the whole pipeline (glTF → voxels → world) on the hand-made `cube.gltf` against a
//! brute-force reference (default tests), and the three scenes' goldens (`#[ignore]`d: they need
//! the downloaded assets, see below).

use std::time::Instant;

use vx_core::IVec3;
use vx_fixtures::gltf::TriangleMesh;
use vx_fixtures::lit::{self, LitError, LitFixture, LitScene};
use vx_fixtures::materials::{PLASTER, STONE_A, STONE_B};
use vx_fixtures::stats::{WorldCounts, peak_rss_bytes};
use vx_fixtures::voxelize::{self, VoxelScene};
use vx_jobs::JobSystem;
use vx_voxel::{MaterialId, VoxelQuery, VoxelWorld};

fn data(name: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/gltf").join(name)
}

const CUBE_TABLE: &[(&str, MaterialId)] = &[("side", STONE_B), ("cap", PLASTER)];

/// `cube.gltf` (two unit cubes, one scaled by 2 and rotated) scaled by `s` metres per unit.
fn cube_mesh(s: f64) -> TriangleMesh {
    let text = std::fs::read(data("cube.gltf")).unwrap();
    let bin = std::fs::read(data("cube.bin")).unwrap();
    let mut m = lit::read_mesh(&text, &bin, "cube.bin", CUBE_TABLE).unwrap();
    for p in &mut m.positions {
        *p = p.map(|c| c * s);
    }
    m
}

/// The reference: every voxel against every triangle, breadth-first flood fill from the domain
/// boundary, enclosed voxels get the interior material.
fn reference(mesh: &TriangleMesh, interior: MaterialId) -> (voxelize::Placement, Vec<MaterialId>) {
    let map = |m: Option<u32>| m.map(|i| CUBE_TABLE[i as usize].1);
    let (placement, tris) = voxelize::place(mesh, map).unwrap();
    let d = placement.domain;
    let shell = voxelize::voxelize_brute_force(&tris, d);
    let idx = |p: [usize; 3]| p[0] + d[0] * (p[1] + d[1] * p[2]);
    let outside = voxelize::fill_outside_brute_force(d, |p| shell[idx(p)] != 0);
    let dense = (0..shell.len())
        .map(|i| {
            if outside[i] {
                0
            } else if shell[i] != 0 {
                shell[i]
            } else {
                interior
            }
        })
        .collect();
    (placement, dense)
}

#[test]
fn the_pipeline_equals_the_reference_on_every_voxel() {
    let mesh = cube_mesh(0.5);
    let f = LitFixture::from_mesh(&mesh, CUBE_TABLE, STONE_A).unwrap();
    let (placement, dense) = reference(&mesh, STONE_A);
    assert_eq!(*f.voxels().placement(), placement);
    let d = placement.domain;
    // x 0 ..= 6 m, y 0 ..= 2 m, z -1 ..= 0.5 m: the rotation's rounding puts the lowest z just
    // below -1 m (floor(40 z) = -41), so the domain has one more z layer.
    assert!(placement.bounds_m[0][2] < -1.0 && placement.bounds_m[0][2] > -1.0 - 1e-12);
    assert_eq!(placement.shift, [-2.0, -2.0, -43.0]);
    assert_eq!(d, [244, 84, 65]);
    let e = f.extent();
    assert_eq!(e.size_chunks(), [4, 2, 2]);
    let world = f.build(&JobSystem::new(0)).unwrap();
    let (min, max) = (e.min_voxel(), e.max_voxel());
    let mut seen = [0u64; 3];
    for z in min.z..=max.z {
        for y in min.y..=max.y {
            for x in min.x..=max.x {
                let p = IVec3::new(x, y, z);
                let inside = (x as usize) < d[0] && (y as usize) < d[1] && (z as usize) < d[2];
                let want =
                    if inside { dense[x as usize + d[0] * (y as usize + d[1] * z as usize)] } else { 0 };
                assert_eq!(world.material(p), want, "{p:?}");
                assert_eq!(f.material(p), want, "{p:?}");
                seen[match want {
                    0 => 0,
                    STONE_A => 1,
                    _ => 2,
                }] += 1;
            }
        }
    }
    // Both cubes are closed: their insides are filled with the interior material.
    assert!(seen[1] > 0 && seen[2] > 0, "{seen:?}");
    assert_eq!(seen[1], f.voxels().interior_voxels());
    assert_eq!(seen[1] + seen[2], f.voxels().occupied_voxels());
    assert_eq!(seen[2], f.voxels().shell_voxels());
    let c = WorldCounts::of(&world);
    assert_eq!(c.nonempty_voxels(), f.voxels().occupied_voxels());
}

#[test]
fn worker_count_and_rebuild_independence() {
    let mesh = cube_mesh(0.5);
    let a = LitFixture::from_mesh(&mesh, CUBE_TABLE, STONE_A).unwrap();
    let b = LitFixture::from_mesh(&mesh, CUBE_TABLE, STONE_A).unwrap();
    let hashes: Vec<u64> = [0, 1, 3]
        .iter()
        .map(|&n| a.build(&JobSystem::new(n)).unwrap().content_hash())
        .chain([b.build(&JobSystem::new(2)).unwrap().content_hash()])
        .collect();
    assert!(hashes.windows(2).all(|w| w[0] == w[1]), "{hashes:x?}");
    // The interior material is part of the content.
    let c = LitFixture::from_mesh(&mesh, CUBE_TABLE, STONE_B).unwrap();
    assert_ne!(c.build(&JobSystem::new(0)).unwrap().content_hash(), hashes[0]);
}

#[test]
fn an_open_shell_is_not_filled() {
    // Drop the top cap (the last 2 triangles of each instance's cap primitive).
    let mut mesh = cube_mesh(0.5);
    let mut keep = Vec::new();
    for (i, t) in mesh.triangles.iter().enumerate() {
        // Per instance: 8 side triangles, then 4 cap triangles (bottom, then top).
        if i % 12 < 10 {
            keep.push(*t);
        }
    }
    mesh.triangles = keep;
    let s = VoxelScene::build(&mesh, |m| m.map(|i| CUBE_TABLE[i as usize].1), STONE_A).unwrap();
    assert_eq!(s.interior_voxels(), 0);
    assert_eq!(s.occupied_voxels(), s.shell_voxels());
}

// ---------------------------------------------------------------------------------------------
// Scene goldens. They need the assets, which are not in the repository:
//
//   tools/m1/fetch-w-lit.sh DIR
//   VX_W_LIT_DIR=DIR cargo test --release -p vx-fixtures --test w_lit -- --ignored --nocapture
//
// Without VX_W_LIT_DIR they fail (they are ignored by default so that `cargo test` needs no
// download). Each checks the pinned SHA-256 (in `LitFixture::load`), the voxelisation counts,
// the world's content hash, chunk and brick counts, and 4,096 sampled voxels against the scene.
// ---------------------------------------------------------------------------------------------

struct LitGolden {
    domain: [usize; 3],
    shell_voxels: u64,
    interior_voxels: u64,
    hash: u64,
    chunks_node: u64,
    nonempty_bricks: u64,
    node_partial: u64,
}

/// Values from `fixture_stats` runs (crate README; benchmark record 0011).
fn golden(s: LitScene) -> LitGolden {
    match s {
        LitScene::Fort => LitGolden {
            domain: [1710, 551, 2859],
            shell_voxels: 10_426_480,
            interior_voxels: 20_515_442,
            hash: 0x4ba9_fa20_ae69_1c0a,
            chunks_node: 2_200,
            nonempty_bricks: 183_447,
            node_partial: 153_085,
        },
        LitScene::Cliff => LitGolden {
            domain: [3475, 444, 974],
            shell_voxels: 5_813_640,
            interior_voxels: 30,
            hash: 0xa2a5_d495_ac26_3976,
            chunks_node: 1_304,
            nonempty_bricks: 88_888,
            node_partial: 88_888,
        },
        LitScene::Facade => LitGolden {
            domain: [2066, 684, 271],
            shell_voxels: 1_902_500,
            interior_voxels: 88_395,
            hash: 0xea39_06e6_c494_8265,
            chunks_node: 553,
            nonempty_bricks: 23_478,
            node_partial: 23_450,
        },
    }
}

fn check_scene(s: LitScene) {
    let t = Instant::now();
    let f = match LitFixture::load_from_env(s) {
        Ok(f) => f,
        Err(LitError::NoAssetDir) => panic!("{s}: set VX_W_LIT_DIR (tools/m1/fetch-w-lit.sh DIR)"),
        Err(e) => panic!("{s}: {e}"),
    };
    let v = f.voxels();
    let w: VoxelWorld = f.build(&JobSystem::new(3)).unwrap();
    let c = WorldCounts::of(&w);
    let hash = w.content_hash();
    eprintln!(
        "{s}: {:.1} s, VmHWM {:?} bytes, domain {:?}, shell {}, interior {}, hash {hash:#018x}, node chunks {}, \
         bricks {}, partial {}",
        t.elapsed().as_secs_f64(),
        peak_rss_bytes(),
        v.dims(),
        v.shell_voxels(),
        v.interior_voxels(),
        c.chunks_node,
        c.nonempty_bricks(),
        c.node_bricks_partial
    );
    let g = golden(s);
    assert_eq!(
        (
            v.dims(),
            v.shell_voxels(),
            v.interior_voxels(),
            hash,
            c.chunks_node,
            c.nonempty_bricks(),
            c.node_bricks_partial
        ),
        (
            g.domain,
            g.shell_voxels,
            g.interior_voxels,
            g.hash,
            g.chunks_node,
            g.nonempty_bricks,
            g.node_partial
        ),
        "{s}"
    );
    assert_eq!(c.nonempty_voxels(), v.occupied_voxels());
    // Random voxels of the domain, and the top voxels of random non-empty columns.
    let d = v.dims();
    let mut rng = vx_core::Rng::new(0x5749_4c54, 0, s as u32);
    let mut tops = 0;
    for _ in 0..4096 {
        let (x, z) = (rng.below_u32(d[0] as u32) as i32, rng.below_u32(d[2] as u32) as i32);
        let p = IVec3::new(x, rng.below_u32(d[1] as u32) as i32, z);
        assert_eq!(w.material(p), f.material(p), "{s} {p:?}");
        if let Some(t) = v.column_top(x as i64, z as i64) {
            tops += 1;
            assert_ne!(f.material(IVec3::new(x, t, z)), 0);
            assert_eq!(f.material(IVec3::new(x, t + 1, z)), 0);
            for y in t - 2..=t + 1 {
                assert_eq!(w.material(IVec3::new(x, y, z)), f.material(IVec3::new(x, y, z)), "{s}");
            }
        }
    }
    assert!(tops > 0, "{s}: no sampled column is occupied");
}

#[test]
#[ignore = "needs the W-LIT assets: tools/m1/fetch-w-lit.sh DIR, VX_W_LIT_DIR=DIR, --release --ignored"]
fn w_lit_fort() {
    check_scene(LitScene::Fort);
}

#[test]
#[ignore = "needs the W-LIT assets: tools/m1/fetch-w-lit.sh DIR, VX_W_LIT_DIR=DIR, --release --ignored"]
fn w_lit_cliff() {
    check_scene(LitScene::Cliff);
}

#[test]
#[ignore = "needs the W-LIT assets: tools/m1/fetch-w-lit.sh DIR, VX_W_LIT_DIR=DIR, --release --ignored"]
fn w_lit_facade() {
    check_scene(LitScene::Facade);
}
