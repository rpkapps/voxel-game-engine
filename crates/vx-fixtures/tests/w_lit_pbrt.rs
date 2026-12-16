//! Goldens of the pbrt W-LIT scenes (record 0013), `#[ignore]`d: they need the pinned files of
//! `mmp/pbrt-v4-scenes`, which are not in the repository:
//!
//! ```text
//! tools/m1/fetch-w-lit-pbrt.sh DIR [--from CLONE]
//! VX_W_LIT_DIR=DIR cargo test --release -p vx-fixtures --test w_lit_pbrt -- --ignored --nocapture
//! ```
//!
//! W-LIT-BISTRO peaks above 2 GB of RSS: on a shared machine run it under the big-fixture lock
//! (`flock LOCK cargo test ... w_lit_bistro`). Without `VX_W_LIT_DIR` the tests fail. Each
//! checks what the scene was read from (files, bytes, shapes, materials, the camera eye, every
//! file's SHA-256 in `lit_pbrt::load`), the placement and region, the voxelisation counts and
//! the interior material, the world's content hash, chunk and brick counts, and 4,096 sampled
//! voxels of the world against the fixture.

use std::time::Instant;

use vx_core::IVec3;
use vx_fixtures::lit::LitError;
use vx_fixtures::lit_pbrt::{self, PbrtLitScene};
use vx_fixtures::stats::{WorldCounts, peak_rss_bytes};
use vx_jobs::JobSystem;
use vx_voxel::{MaterialId, VoxelQuery, VoxelWorld};

/// A region's candidates (chunks per side, static build bytes), chosen side, kept triangles.
type Region = (&'static [(u32, u64)], u32, usize);

struct Golden {
    files: usize,
    file_bytes: u64,
    shapes: &'static [(&'static str, usize)],
    named_materials: usize,
    camera_eye: [f64; 3],
    area_light: (usize, u64),
    alpha_texture: (usize, u64),
    loop_subdiv: &'static [(u32, u32, u32)],
    region: Option<Region>,
    shift: [f64; 3],
    domain: [usize; 3],
    extent_chunks: [u32; 3],
    shell_voxels: u64,
    interior_voxels: u64,
    interior: MaterialId,
    hash: u64,
    chunks_node: u64,
    nonempty_bricks: u64,
    node_partial: u64,
}

/// Values from the runs of record 0013 (`w_lit_pbrt_review` and these tests' own output; the
/// voxel-space triangles were checked against `tools/m1/w-lit-pbrt-oracle.py`). W-LIT-BISTRO's are
/// those of the corrected unit, 0.625 m per scene unit (finding RV1; the first filing's, at 1 m per
/// scene unit, are in its `first-filing-40-per-unit/` results).
fn golden(s: PbrtLitScene) -> Golden {
    match s {
        PbrtLitScene::Bath => Golden {
            files: 875,
            file_bytes: 16_871_502,
            shapes: &[("loopsubdiv", 2), ("plymesh", 872)],
            named_materials: 41,
            camera_eye: [0.0, 1.25, -0.5],
            area_light: (5, 1_538),
            alpha_texture: (0, 0),
            loop_subdiv: &[(2_048, 2, 32_768), (2_336, 2, 37_376)],
            region: None,
            shift: [-311.0, -178.0, -452.0],
            domain: [455, 306, 552],
            extent_chunks: [8, 5, 9],
            shell_voxels: 389_736,
            interior_voxels: 33_335,
            interior: 101,
            hash: 0xbc22_7f53_ba73_3f4e,
            chunks_node: 84,
            nonempty_bricks: 5_302,
            node_partial: 5_258,
        },
        PbrtLitScene::Bistro => Golden {
            files: 853,
            file_bytes: 321_357_313,
            shapes: &[("plymesh", 850), ("trianglemesh", 741)],
            named_materials: 132,
            // The LookAt eye (-11.7, 2.5, 6.5) in scene units, times 0.625 m per unit (exact here).
            camera_eye: [-7.3125, 1.5625, 4.0625],
            area_light: (102, 20_638),
            alpha_texture: (243, 300_828),
            loop_subdiv: &[],
            region: Some((&[(128, 23_015_000_758), (64, 5_988_275_270), (32, 1_423_719_646)], 32, 1_782_243)),
            shift: [-1318.0, -9.0, -863.0],
            domain: [2050, 1099, 2050],
            extent_chunks: [32, 18, 32],
            shell_voxels: 40_958_987,
            interior_voxels: 112_840_265,
            interior: 139,
            hash: 0x3644_c6a3_36c0_413b,
            chunks_node: 5_060,
            nonempty_bricks: 677_614,
            node_partial: 492_848,
        },
    }
}

fn check_scene(s: PbrtLitScene) {
    let t = Instant::now();
    let f = match lit_pbrt::load_from_env(s) {
        Ok(f) => f,
        Err(LitError::NoAssetDir) => panic!("{s}: set VX_W_LIT_DIR (tools/m1/fetch-w-lit-pbrt.sh DIR)"),
        Err(e) => panic!("{s}: {e}"),
    };
    let load_s = t.elapsed().as_secs_f64();
    let info = f.pbrt().expect("loaded from pbrt").clone();
    let v = f.voxels();
    let w: VoxelWorld = f.build(&JobSystem::new(3)).unwrap();
    let c = WorldCounts::of(&w);
    let hash = w.content_hash();
    eprintln!(
        "{s}: load {load_s:.1} s, total {:.1} s, VmHWM {:?} bytes, domain {:?}, shell {}, interior {}, \
         interior material {}, hash {hash:#018x}, extent {:?}, node chunks {}, bricks {}, partial {}",
        t.elapsed().as_secs_f64(),
        peak_rss_bytes(),
        v.dims(),
        v.shell_voxels(),
        v.interior_voxels(),
        v.interior(),
        f.extent().size_chunks(),
        c.chunks_node,
        c.nonempty_bricks(),
        c.node_bricks_partial
    );
    let g = golden(s);
    // What the scene was read from.
    let pins = lit_pbrt::pins().unwrap();
    let folder = s.top_file().split('/').next().unwrap();
    let docs = ["bistro/LICENSE.txt", "bistro/README.txt"];
    let pinned =
        pins.files.keys().filter(|p| p.starts_with(&format!("{folder}/")) && !docs.contains(&p.as_str()));
    assert_eq!(info.files, pinned.count(), "{s}: every pinned scene file of the folder is read");
    assert_eq!((info.files, info.file_bytes), (g.files, g.file_bytes), "{s}");
    assert_eq!(info.shapes, g.shapes.to_vec(), "{s}");
    assert_eq!(info.materials.len(), g.named_materials, "{s}");
    assert_eq!(info.camera_eye, g.camera_eye, "{s}");
    assert_eq!((info.area_light, info.alpha_texture), (g.area_light, g.alpha_texture), "{s}");
    assert_eq!(info.rotated, 0, "{s}: no Rotate reaches a shape");
    assert_eq!(info.loop_subdiv, g.loop_subdiv.to_vec(), "{s}");
    assert_eq!(f.triangles(), s.triangles(), "{s}");
    // Placement, region and voxelisation.
    let p = v.placement();
    assert_eq!((p.shift, p.domain), (g.shift, g.domain), "{s}");
    assert_eq!(f.extent().size_chunks(), g.extent_chunks, "{s}");
    match (g.region, &info.region, p.region) {
        (None, None, None) => assert_eq!(f.origin(), [0, 0, 0]),
        (Some((tried, chunks, kept)), Some((t, c)), Some(r)) => {
            assert_eq!((t.as_slice(), *c, r.triangles), (tried, chunks, kept), "{s}");
            assert_eq!(f.origin(), [1, 0, 1]);
            assert_eq!(g.extent_chunks[0] as usize * 64 + 2, g.domain[0]);
        }
        other => panic!("{s}: region {other:?}"),
    }
    assert_eq!(
        (v.shell_voxels(), v.interior_voxels(), v.interior()),
        (g.shell_voxels, g.interior_voxels, g.interior),
        "{s}"
    );
    let (best, _) = v.interior_votes().iter().fold((0, 0), |b, &(m, n)| if n > b.1 { (m, n) } else { b });
    assert_eq!(best, v.interior(), "{s}: the interior material has the most votes");
    // The world.
    assert_eq!(
        (hash, c.chunks_node, c.nonempty_bricks(), c.node_bricks_partial),
        (g.hash, g.chunks_node, g.nonempty_bricks, g.node_partial),
        "{s}"
    );
    assert_eq!(c.nonempty_voxels(), v.occupied_voxels(), "{s}: the world holds every occupied voxel");
    let e = f.extent();
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let mut rng = vx_core::Rng::new(0x5749_4c54, 1, s as u32);
    let mut occupied = 0;
    for _ in 0..4096 {
        let mut span = |a: i32, b: i32| a + rng.below_u32((b - a + 1) as u32) as i32;
        let p = IVec3::new(span(lo.x, hi.x), span(lo.y, hi.y), span(lo.z, hi.z));
        let m = f.material(p);
        occupied += (m != 0) as u32;
        assert_eq!(w.material(p), m, "{s} {p:?}");
    }
    assert!(occupied > 0, "{s}: no sampled voxel is occupied");
}

#[test]
#[ignore = "needs the pinned pbrt-v4-scenes files: tools/m1/fetch-w-lit-pbrt.sh DIR, VX_W_LIT_DIR=DIR, --release --ignored"]
fn w_lit_bath() {
    check_scene(PbrtLitScene::Bath);
}

#[test]
#[ignore = "needs the pinned pbrt-v4-scenes files (and the big-fixture lock): VX_W_LIT_DIR=DIR, --release --ignored"]
fn w_lit_bistro() {
    check_scene(PbrtLitScene::Bistro);
}
