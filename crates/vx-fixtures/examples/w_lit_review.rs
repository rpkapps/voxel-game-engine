//! Independent checks of a W-LIT scene for review (AGENTS.md rule 8): dumps what an outside
//! reference needs and checks the solidification with a second algorithm.
//!
//! ```text
//! cargo run --release -p vx-fixtures --example w_lit_review -- <W-LIT-FORT|W-LIT-CLIFF|W-LIT-FACADE>
//!     [--assets DIR] [--boxes FILE --out DIR] [--face-planes] [--bfs]
//! ```
//!
//! * Always: loads the scene (pinned SHA-256 checked), prints a JSON summary with the SHA-256 of
//!   every triangle's voxel-space vertices (f64 little-endian, traversal order, then the glTF
//!   material index as u32, `u32::MAX` for none), so a reader in another language can check that
//!   it computes the same coordinates bit for bit (`tools/m1/w-lit-oracle.py`).
//! * `--boxes FILE --out DIR`: FILE lists sub-boxes, one per line `x0 y0 z0 nx ny nz`; for box `i`
//!   writes `DIR/box-<i>-shell.u16` (the voxeliser's shell material, 0 if not a shell voxel)
//!   and `DIR/box-<i>-solid.u16` (the fixture's material after solidification), u16
//!   little-endian, x fastest, then y, then z.
//! * `--face-planes`: for every triangle lying exactly in a voxel face plane (its three vertices
//!   share an integer coordinate `K` on one axis), takes the cell holding its centroid (skipped if
//!   the centroid lies on a cell boundary) and checks the two voxels on either side of the plane,
//!   layers `K - 1` and `K`: the closed triangle touches both closed cubes, so the voxel rule must
//!   mark both. Counts `voxel_overlaps` outcomes (both, below only, above only, neither) and
//!   voxels the shell grid lacks. Uses only API that predates the review's fix, so the example
//!   also builds against the earlier commit (record 0011, "Review").
//! * `--bfs`: recomputes the voxels reachable from the domain boundary by a plain breadth-first
//!   search over voxels (a different algorithm from `voxelize::fill_outside`'s row runs) and
//!   compares every voxel of the domain: outside → 0, shell → its shell material, else the
//!   interior material. Memory: two bits per domain voxel plus the queue (about 0.7 GB for
//!   W-LIT-FORT).

use std::collections::VecDeque;
use std::io::Write;
use std::process::ExitCode;

use vx_core::IVec3;
use vx_fixtures::lit::{self, LitFixture, LitScene};
use vx_fixtures::sha256::{Sha256, hex};
use vx_fixtures::voxelize::{self, SurfaceGrid};
use vx_json::{Map, Value};

fn usage() -> ExitCode {
    eprintln!(
        "usage: w_lit_review <W-LIT-FORT|W-LIT-CLIFF|W-LIT-FACADE> [--assets DIR] [--boxes FILE --out DIR] \
         [--face-planes] [--bfs]"
    );
    ExitCode::from(2)
}

struct Bits(Vec<u64>);

impl Bits {
    fn new(n: usize) -> Bits {
        Bits(vec![0; n.div_ceil(64)])
    }
    #[inline]
    fn get(&self, i: usize) -> bool {
        self.0[i / 64] >> (i % 64) & 1 != 0
    }
    #[inline]
    fn set(&mut self, i: usize) {
        self.0[i / 64] |= 1 << (i % 64);
    }
}

/// `--face-planes` (module documentation).
fn face_plane_census(tris: &[voxelize::VoxTri], shell: &SurfaceGrid) -> Value {
    let mut n = [0u64; 4]; // both, below only, above only, neither
    let (mut skipped, mut grid_missing) = (0u64, 0u64);
    let mut first: [Value; 4] = Default::default();
    for (i, t) in tris.iter().enumerate() {
        let v = &t.v;
        let Some(k) = (0..3).find(|&k| v[0][k] == v[1][k] && v[1][k] == v[2][k] && v[0][k].fract() == 0.0)
        else {
            continue;
        };
        let cen = [0, 1, 2].map(|j| (v[0][j] + v[1][j] + v[2][j]) / 3.0);
        if (0..3).any(|j| j != k && cen[j] == cen[j].floor()) {
            skipped += 1;
            continue;
        }
        let kk = v[0][k] as usize;
        let at = |layer: usize| {
            let mut p = cen.map(|c| c.floor() as usize);
            p[k] = layer;
            p
        };
        let (lo, hi) = (at(kk - 1), at(kk));
        let (a, b) = (voxelize::voxel_overlaps(v, lo), voxelize::voxel_overlaps(v, hi));
        grid_missing += u64::from(shell.get(lo) == 0) + u64::from(shell.get(hi) == 0);
        let c = match (a, b) {
            (true, true) => 0,
            (true, false) => 1,
            (false, true) => 2,
            (false, false) => 3,
        };
        n[c] += 1;
        if first[c] == Value::Null {
            first[c] = Value::from(format!("triangle {i}, axis {k}, plane {kk}, below voxel {lo:?}"));
        }
    }
    let mut o = Map::new();
    let names = ["both", "below_only", "above_only", "neither"];
    for (j, name) in names.iter().enumerate() {
        o.insert(*name, Value::from(n[j]));
    }
    o.insert("centroid_on_cell_boundary_skipped", Value::from(skipped));
    o.insert("shell_grid_voxels_missing", Value::from(grid_missing));
    let mut f = Map::new();
    for (j, name) in names.iter().enumerate() {
        f.insert(*name, first[j].clone());
    }
    o.insert("first_example", Value::Object(f));
    Value::Object(o)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut name, mut assets, mut boxes, mut out, mut bfs) = (None, None, None, None, false);
    let mut face_planes = false;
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
            "--face-planes" => face_planes = true,
            s if name.is_none() && !s.starts_with("--") => name = Some(s.to_string()),
            _ => return usage(),
        }
        i += 1;
    }
    let Some(scene) = name.as_deref().and_then(LitScene::from_name) else { return usage() };
    if boxes.is_some() != out.is_some() {
        return usage();
    }
    let dir = match assets.map(Ok).unwrap_or_else(lit::asset_dir_from_env) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("w_lit_review: {e}");
            return ExitCode::FAILURE;
        }
    };
    let fixture = match LitFixture::load(scene, &dir) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("w_lit_review: {scene}: {e}");
            return ExitCode::FAILURE;
        }
    };
    // The same bytes again (LitFixture::load checked them), for the shell grid and the hash.
    let spec = scene.spec();
    let d = dir.join(spec.asset);
    let gltf = std::fs::read(d.join(spec.gltf.name)).expect("read the glTF file");
    let bin = std::fs::read(d.join(spec.bin.name)).expect("read the .bin file");
    lit::verify(&spec.gltf, &gltf).expect("pinned glTF");
    lit::verify(&spec.bin, &bin).expect("pinned .bin");
    let mesh = lit::read_mesh(&gltf, &bin, spec.bin.name, spec.materials).expect("mesh");
    drop(bin);
    let map = |m: Option<u32>| m.and_then(|i| spec.materials.get(i as usize)).map(|e| e.1);
    let (placement, tris) = voxelize::place(&mesh, map).expect("placement");
    assert_eq!(placement, *fixture.voxels().placement());
    let mut h = Sha256::new();
    for (t, vt) in mesh.triangles.iter().zip(&tris) {
        for v in &vt.v {
            for c in v {
                h.update(&c.to_le_bytes());
            }
        }
        h.update(&t.material.unwrap_or(u32::MAX).to_le_bytes());
    }
    let tri_hash = hex(&h.finish());
    let dims = placement.domain;
    let shell: SurfaceGrid = voxelize::voxelize(&tris, dims);
    let planes = face_planes.then(|| face_plane_census(&tris, &shell));
    drop(tris);
    drop(mesh);

    let mut o = Map::new();
    o.insert("fixture", Value::from(scene.name()));
    o.insert("triangles", Value::from(fixture.triangles() as u64));
    o.insert("triangle_vertices_sha256", Value::from(tri_hash));
    o.insert("domain_voxels", Value::Array(dims.iter().map(|&x| Value::from(x as u64)).collect()));
    o.insert("shell_voxels", Value::from(shell.count()));
    o.insert("fixture_shell_voxels", Value::from(fixture.voxels().shell_voxels()));
    o.insert("fixture_interior_voxels", Value::from(fixture.voxels().interior_voxels()));
    if let Some(p) = planes {
        o.insert("face_planes", p);
    }

    if let (Some(boxes), Some(out)) = (boxes, out) {
        let text = std::fs::read_to_string(&boxes).expect("read the box list");
        std::fs::create_dir_all(&out).expect("create the output directory");
        let mut n = 0u64;
        for (bi, line) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
            let v: Vec<usize> = line.split_whitespace().map(|x| x.parse().expect("box number")).collect();
            assert_eq!(v.len(), 6, "box line: x0 y0 z0 nx ny nz");
            let (mut sh, mut so) = (Vec::new(), Vec::new());
            for z in v[2]..v[2] + v[5] {
                for y in v[1]..v[1] + v[4] {
                    for x in v[0]..v[0] + v[3] {
                        let inside = x < dims[0] && y < dims[1] && z < dims[2];
                        let s = if inside { shell.get([x, y, z]) } else { 0 };
                        let m = fixture.material(IVec3::new(x as i32, y as i32, z as i32));
                        sh.extend_from_slice(&s.to_le_bytes());
                        so.extend_from_slice(&m.to_le_bytes());
                    }
                }
            }
            let mut f = std::fs::File::create(out.join(format!("box-{bi}-shell.u16"))).expect("create");
            f.write_all(&sh).expect("write");
            let mut f = std::fs::File::create(out.join(format!("box-{bi}-solid.u16"))).expect("create");
            f.write_all(&so).expect("write");
            n += 1;
        }
        o.insert("boxes_written", Value::from(n));
    }

    if bfs {
        let [nx, ny, nz] = dims;
        let total = nx * ny * nz;
        assert!(total <= u32::MAX as usize, "the queue stores u32 voxel indices");
        let idx = |x: usize, y: usize, z: usize| x + nx * (y + ny * z);
        let mut solid = Bits::new(total);
        shell.for_each(|p, _| solid.set(idx(p[0], p[1], p[2])));
        let mut outside = Bits::new(total);
        let mut q: VecDeque<u32> = VecDeque::new();
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let b = x == 0 || y == 0 || z == 0 || x + 1 == nx || y + 1 == ny || z + 1 == nz;
                    let i = idx(x, y, z);
                    if b && !solid.get(i) {
                        outside.set(i);
                        q.push_back(i as u32);
                    }
                }
            }
        }
        let mut max_queue = q.len();
        while let Some(i) = q.pop_front() {
            let i = i as usize;
            let (x, y, z) = (i % nx, (i / nx) % ny, i / (nx * ny));
            let mut visit = |j: usize| {
                if !solid.get(j) && !outside.get(j) {
                    outside.set(j);
                    q.push_back(j as u32);
                }
            };
            if x > 0 {
                visit(i - 1);
            }
            if x + 1 < nx {
                visit(i + 1);
            }
            if y > 0 {
                visit(i - nx);
            }
            if y + 1 < ny {
                visit(i + nx);
            }
            if z > 0 {
                visit(i - nx * ny);
            }
            if z + 1 < nz {
                visit(i + nx * ny);
            }
            max_queue = max_queue.max(q.len());
        }
        let interior = fixture.voxels().interior();
        let (mut outside_n, mut shell_n, mut interior_n, mut mismatches) = (0u64, 0u64, 0u64, 0u64);
        let mut first = Value::Null;
        for z in 0..nz {
            for y in 0..ny {
                for x in 0..nx {
                    let i = idx(x, y, z);
                    let s = shell.get([x, y, z]);
                    let want = if s != 0 {
                        shell_n += 1;
                        s
                    } else if outside.get(i) {
                        outside_n += 1;
                        0
                    } else {
                        interior_n += 1;
                        interior
                    };
                    let got = fixture.material(IVec3::new(x as i32, y as i32, z as i32));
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
        o.insert("bfs", Value::Object(b));
    }
    println!("{}", vx_json::to_string_pretty(&Value::Object(o)).expect("finite numbers"));
    ExitCode::SUCCESS
}
