//! Independent checks of W-LIT-BATH and W-LIT-BISTRO for review (AGENTS.md rule 8; record
//! 0013): what `tools/m1/w-lit-pbrt-oracle.py` compares, and the solidification by a second
//! algorithm.
//!
//! ```text
//! cargo run --release -p vx-fixtures --example w_lit_pbrt_review -- <W-LIT-BATH|W-LIT-BISTRO>
//!     [--assets DIR] [--boxes FILE --out DIR] [--bfs]
//! ```
//!
//! * Always: loads the fixture (`lit_pbrt::load`: pins checked), reads the scene again and
//!   prints a JSON summary: the SHA-256 of every triangle's vertices in the whole placement and
//!   of the fixture's triangles (the region's kept ones for W-LIT-BISTRO) in the fixture's
//!   coordinates (f64 little-endian per vertex, then the fixture material id as u32, scene
//!   order), the region rule's candidates, the placement, counts, the interior material and its
//!   votes, and the scene's shape statistics.
//! * `--boxes FILE --out DIR`: as `w_lit_review` (domain coordinates of the fixture's own
//!   placement: `box-<i>-shell.u16` from the voxeliser with the build's clip,
//!   `box-<i>-solid.u16` from the fixture).
//! * `--bfs`: a plain breadth-first search over voxels from the domain boundary and the air seed
//!   (a different algorithm from the row-run fill), compared with every voxel of the fixture;
//!   also recounts the interior votes from it. Memory: two bits per domain voxel plus the queue
//!   (record 0013 ran it on both scenes and lists the peaks; the Bistro region's billions of
//!   voxels need gigabytes: take the big-fixture lock).

use std::collections::{BTreeMap, VecDeque};
use std::io::Write;
use std::process::ExitCode;

use vx_core::IVec3;
use vx_fixtures::lit;
use vx_fixtures::lit_pbrt::{self, MATERIAL_BASE, PbrtLitScene, triangle_hash};
use vx_fixtures::voxelize::{self, ColumnRegion, SurfaceGrid, VoxTri};
use vx_json::{Map, Value};

fn usage() -> ExitCode {
    eprintln!(
        "usage: w_lit_pbrt_review <W-LIT-BATH|W-LIT-BISTRO> [--assets DIR] [--boxes FILE --out DIR] [--bfs]"
    );
    ExitCode::from(2)
}

fn arr<T: Copy>(v: &[T], f: impl Fn(T) -> Value) -> Value {
    Value::Array(v.iter().map(|&x| f(x)).collect())
}

fn hash(tris: &[VoxTri]) -> String {
    let list: Vec<_> = tris.iter().map(|t| (t.v, Some(t.material as u32))).collect();
    triangle_hash(&list)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut name, mut assets, mut boxes, mut out, mut bfs) = (None, None, None, None, false);
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--assets" | "--boxes" | "--out" => {
                let Some(v) = args.get(i + 1) else { return usage() };
                let v = std::path::PathBuf::from(v);
                match args[i].as_str() {
                    "--assets" => assets = Some(v),
                    "--boxes" => boxes = Some(v),
                    _ => out = Some(v),
                }
                i += 1;
            }
            "--bfs" => bfs = true,
            s if name.is_none() && !s.starts_with("--") => name = Some(s.to_string()),
            _ => return usage(),
        }
        i += 1;
    }
    let Some(scene) = name.as_deref().and_then(PbrtLitScene::from_name) else { return usage() };
    if boxes.is_some() != out.is_some() {
        return usage();
    }
    let dir = match assets.map(Ok).unwrap_or_else(lit::asset_dir_from_env) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("w_lit_pbrt_review: {e}");
            return ExitCode::FAILURE;
        }
    };
    let fixture = match lit_pbrt::load(scene, &dir) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("w_lit_pbrt_review: {scene}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let info = fixture.pbrt().expect("loaded from pbrt").clone();
    let parsed = lit_pbrt::read_scene(scene, &dir).expect("the same pinned files again");
    let map = |m: Option<u32>| m.map(|i| MATERIAL_BASE + i as u16);
    let (whole, whole_tris) = voxelize::place(&parsed.mesh, map).expect("placement");
    let whole_hash = hash(&whole_tris);
    drop(whole_tris);
    let (placement, tris) = match info.region.as_ref() {
        None => (whole, voxelize::place(&parsed.mesh, map).expect("placement").1),
        Some((_, chunks)) => {
            let r = ColumnRegion { anchor_m: info.camera_eye, half: 32 * *chunks as i64 };
            voxelize::place_region(&parsed.mesh, map, [0.0; 3], r).expect("region")
        }
    };
    let v = fixture.voxels();
    assert_eq!(placement, *v.placement(), "the fixture's placement");
    let fixture_hash = hash(&tris);
    let dims = placement.domain;
    let shell: SurfaceGrid = voxelize::voxelize_clipped(&tris, dims, 1, usize::MAX).expect("no limit");
    assert_eq!(shell.count(), v.shell_voxels());
    let ntris = tris.len();
    drop(tris);
    drop(parsed);

    let mut o = Map::new();
    o.insert("fixture", Value::from(scene.name()));
    o.insert("interior_scene", Value::from(scene.is_interior()));
    o.insert("licence", Value::from(scene.licence()));
    o.insert("attribution", Value::from(scene.attribution()));
    o.insert("triangles", Value::from(fixture.triangles() as u64));
    o.insert("voxtri_bytes", Value::from(core::mem::size_of::<VoxTri>() as u64));
    o.insert("files_read", Value::from(info.files as u64));
    o.insert("file_bytes", Value::from(info.file_bytes));
    o.insert("named_materials", Value::from(info.materials.len() as u64));
    o.insert("metres_per_scene_unit", Value::from(scene.metres_per_unit()));
    o.insert("camera_eye", arr(&info.camera_eye, Value::from));
    let mut shapes = Map::new();
    for (k, n) in &info.shapes {
        shapes.insert(*k, Value::from(*n as u64));
    }
    o.insert("shapes", Value::Object(shapes));
    o.insert("area_light_shapes_triangles", arr(&[info.area_light.0 as u64, info.area_light.1], Value::from));
    o.insert(
        "alpha_texture_shapes_triangles",
        arr(&[info.alpha_texture.0 as u64, info.alpha_texture.1], Value::from),
    );
    o.insert("reverse_orientation_shapes", Value::from(info.reverse_orientation as u64));
    o.insert("rotated_shapes", Value::from(info.rotated as u64));
    o.insert(
        "loop_subdiv_control_levels_triangles",
        Value::Array(
            info.loop_subdiv
                .iter()
                .map(|&(c, l, t)| arr(&[c as u64, l as u64, t as u64], Value::from))
                .collect(),
        ),
    );
    o.insert("whole_shift", arr(&whole.shift, Value::from));
    o.insert("whole_domain", arr(&whole.domain, |x| Value::from(x as u64)));
    o.insert("whole_bounds_m", Value::Array(whole.bounds_m.iter().map(|b| arr(b, Value::from)).collect()));
    o.insert("whole_triangle_sha256", Value::from(whole_hash));
    if let Some((tried, chunks)) = &info.region {
        o.insert(
            "region_tried",
            Value::Array(tried.iter().map(|&(c, b)| arr(&[c as u64, b], Value::from)).collect()),
        );
        o.insert("region_chunks", Value::from(*chunks as u64));
        let r = placement.region.expect("a region");
        o.insert("region_anchor", arr(&r.anchor, Value::from));
        o.insert("region_lo", arr(&r.lo, Value::from));
    }
    o.insert("fixture_shift", arr(&placement.shift, Value::from));
    o.insert("fixture_domain", arr(&dims, |x| Value::from(x as u64)));
    o.insert("fixture_triangles", Value::from(ntris as u64));
    o.insert("fixture_triangle_sha256", Value::from(fixture_hash));
    o.insert("fixture_origin", arr(&fixture.origin(), Value::from));
    let e = fixture.extent();
    o.insert("extent_chunks", arr(&e.size_chunks(), |x| Value::from(x as u64)));
    o.insert("build_bytes_static", Value::from(voxelize::build_bytes(dims, ntris)));
    o.insert("air_seed_voxel", v.seed().map_or(Value::Null, |s| arr(&s, |x| Value::from(x as u64))));
    o.insert("shell_voxels", Value::from(v.shell_voxels()));
    o.insert("shell_bricks", Value::from(v.shell_bricks() as u64));
    o.insert("interior_voxels", Value::from(v.interior_voxels()));
    o.insert("occupied_voxels", Value::from(v.occupied_voxels()));
    o.insert("interior_material", Value::from(v.interior() as u64));
    let iname = info.materials.get((v.interior() - MATERIAL_BASE) as usize).map(|m| m.name.clone());
    o.insert("interior_material_name", iname.map_or(Value::Null, Value::from));
    let mut votes: Vec<(u16, u64)> = v.interior_votes().to_vec();
    votes.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    o.insert(
        "interior_votes_top",
        Value::Array(
            votes
                .iter()
                .take(8)
                .map(|&(m, n)| {
                    let mut e = Map::new();
                    e.insert("material", Value::from(m as u64));
                    e.insert("name", Value::from(info.materials[(m - MATERIAL_BASE) as usize].name.clone()));
                    e.insert("kind", Value::from(info.materials[(m - MATERIAL_BASE) as usize].kind.clone()));
                    e.insert("shell_voxels_next_to_a_cavity", Value::from(n));
                    Value::Object(e)
                })
                .collect(),
        ),
    );
    o.insert("interior_votes_total", Value::from(v.interior_votes().iter().map(|x| x.1).sum::<u64>()));
    let mut mats = Map::new();
    for (i, m) in info.materials.iter().enumerate() {
        mats.insert(
            format!("{}", MATERIAL_BASE as usize + i),
            Value::from(format!("{} ({})", m.name, m.kind)),
        );
    }
    o.insert("materials", Value::Object(mats));
    let origin = fixture.origin();
    let world = |x: usize, y: usize, z: usize| {
        fixture.material(IVec3::new(
            (x as i64 - origin[0]) as i32,
            (y as i64 - origin[1]) as i32,
            (z as i64 - origin[2]) as i32,
        ))
    };

    if let (Some(boxes), Some(out)) = (boxes, out) {
        let text = std::fs::read_to_string(&boxes).expect("read the box list");
        std::fs::create_dir_all(&out).expect("create the output directory");
        let mut n = 0u64;
        for (bi, line) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
            let b: Vec<usize> = line.split_whitespace().map(|x| x.parse().expect("box number")).collect();
            assert_eq!(b.len(), 6, "box line: x0 y0 z0 nx ny nz");
            let (mut sh, mut so) = (Vec::new(), Vec::new());
            for z in b[2]..b[2] + b[5] {
                for y in b[1]..b[1] + b[4] {
                    for x in b[0]..b[0] + b[3] {
                        let inside = x < dims[0] && y < dims[1] && z < dims[2];
                        let s = if inside { shell.get([x, y, z]) } else { 0 };
                        sh.extend_from_slice(&s.to_le_bytes());
                        so.extend_from_slice(&world(x, y, z).to_le_bytes());
                    }
                }
            }
            std::fs::File::create(out.join(format!("box-{bi}-shell.u16")))
                .and_then(|mut f| f.write_all(&sh))
                .expect("write");
            std::fs::File::create(out.join(format!("box-{bi}-solid.u16")))
                .and_then(|mut f| f.write_all(&so))
                .expect("write");
            n += 1;
        }
        o.insert("boxes_written", Value::from(n));
    }

    if bfs {
        let [nx, ny, nz] = dims;
        let total = nx * ny * nz;
        let idx = |x: usize, y: usize, z: usize| x + nx * (y + ny * z);
        let mut solid = vec![0u64; total.div_ceil(64)];
        let mut outside = vec![0u64; total.div_ceil(64)];
        let get = |b: &[u64], i: usize| b[i / 64] >> (i % 64) & 1 != 0;
        let set = |b: &mut [u64], i: usize| b[i / 64] |= 1 << (i % 64);
        shell.for_each(|p, _| set(&mut solid, idx(p[0], p[1], p[2])));
        let mut q: VecDeque<u64> = VecDeque::new();
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let b = x == 0 || y == 0 || z == 0 || x + 1 == nx || y + 1 == ny || z + 1 == nz;
                    let i = idx(x, y, z);
                    if b && !get(&solid, i) {
                        set(&mut outside, i);
                        q.push_back(i as u64);
                    }
                }
            }
        }
        if let Some(s) = v.seed() {
            let i = idx(s[0], s[1], s[2]);
            if !get(&solid, i) && !get(&outside, i) {
                set(&mut outside, i);
                q.push_back(i as u64);
            }
        }
        let mut max_queue = q.len();
        while let Some(i) = q.pop_front() {
            let i = i as usize;
            let (x, y, z) = (i % nx, (i / nx) % ny, i / (nx * ny));
            let mut nb = [usize::MAX; 6];
            if x > 0 {
                nb[0] = i - 1;
            }
            if x + 1 < nx {
                nb[1] = i + 1;
            }
            if y > 0 {
                nb[2] = i - nx;
            }
            if y + 1 < ny {
                nb[3] = i + nx;
            }
            if z > 0 {
                nb[4] = i - nx * ny;
            }
            if z + 1 < nz {
                nb[5] = i + nx * ny;
            }
            for j in nb.into_iter().filter(|&j| j != usize::MAX) {
                if !get(&solid, j) && !get(&outside, j) {
                    set(&mut outside, j);
                    q.push_back(j as u64);
                }
            }
            max_queue = max_queue.max(q.len());
        }
        let interior = v.interior();
        let (mut outside_n, mut shell_n, mut interior_n, mut mismatches) = (0u64, 0u64, 0u64, 0u64);
        let mut votes: BTreeMap<u16, u64> = BTreeMap::new();
        let mut first = Value::Null;
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let i = idx(x, y, z);
                    let s = shell.get([x, y, z]);
                    let want = if s != 0 {
                        shell_n += 1;
                        let cavity = |j: usize| !get(&solid, j) && !get(&outside, j);
                        let mut c = false;
                        c |= x > 0 && cavity(i - 1);
                        c |= x + 1 < nx && cavity(i + 1);
                        c |= y > 0 && cavity(i - nx);
                        c |= y + 1 < ny && cavity(i + nx);
                        c |= z > 0 && cavity(i - nx * ny);
                        c |= z + 1 < nz && cavity(i + nx * ny);
                        if c {
                            *votes.entry(s).or_insert(0) += 1;
                        }
                        s
                    } else if get(&outside, i) {
                        outside_n += 1;
                        0
                    } else {
                        interior_n += 1;
                        interior
                    };
                    // Pad layers of a region lie outside the extent; the fixture reads them
                    // through the domain, which is what is compared.
                    let got = v.material(x as i64, y as i64, z as i64);
                    if got != want {
                        if mismatches == 0 {
                            first = Value::from(format!("({x}, {y}, {z}): fixture {got}, reference {want}"));
                        }
                        mismatches += 1;
                    }
                }
            }
        }
        let mut b = Map::new();
        b.insert("outside_voxels", Value::from(outside_n));
        b.insert("shell_voxels", Value::from(shell_n));
        b.insert("interior_voxels", Value::from(interior_n));
        b.insert("mismatched_voxels", Value::from(mismatches));
        b.insert("first_mismatch", first);
        b.insert("max_queue", Value::from(max_queue as u64));
        let votes: Vec<(u16, u64)> = votes.into_iter().collect();
        b.insert("interior_votes_equal", Value::from(votes.as_slice() == v.interior_votes()));
        o.insert("bfs", Value::Object(b));
    }
    println!("{}", vx_json::to_string_pretty(&Value::Object(o)).expect("finite numbers"));
    ExitCode::SUCCESS
}
