//! Cross-check of the glTF reader against a second reader: `tools/m1/w-lit-oracle.py file`
//! (Python, written from the glTF 2.0 specification; review of record 0011, finding R5). The
//! W-LIT files use only node translations and no byte strides, so the reader's rotation, scale,
//! matrix and stride paths meet the second reader here, on the hand-made test files
//! (`tests/data/gltf/`): every triangle's world-space vertices must agree bit for bit, and its
//! material index exactly. The test prints a notice and passes if `python3` is not available.

use std::path::PathBuf;
use std::process::Command;

use vx_fixtures::gltf::Document;
use vx_json::{Value, parse};

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn python_available() -> bool {
    let ok = Command::new("python3")
        .args(["-I", "-c", "import json, struct"])
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false);
    if !ok {
        println!("python3 is not available: skipping the glTF cross-check");
    }
    ok
}

/// The second reader's triangles of `file`: per triangle, the f64 bits of its three vertices
/// and its material index.
fn oracle(file: &str) -> Vec<([[u64; 3]; 3], Option<u32>)> {
    let script = root().join("../../tools/m1/w-lit-oracle.py");
    let gltf = root().join("tests/data/gltf").join(file);
    let out = Command::new("python3")
        .arg("-I")
        .arg(&script)
        .arg("file")
        .arg(&gltf)
        .current_dir(env!("CARGO_TARGET_TMPDIR"))
        .output()
        .expect("python3 failed to start");
    assert!(out.status.success(), "{file}: oracle failed:\n{}", String::from_utf8_lossy(&out.stderr));
    let doc = parse(core::str::from_utf8(&out.stdout).unwrap()).unwrap();
    assert_eq!(doc.get("file").and_then(Value::as_str), Some(file));
    let bits = |v: &Value| u64::from_str_radix(v.as_str().unwrap(), 16).unwrap();
    doc.get("triangles")
        .and_then(Value::as_array)
        .unwrap()
        .iter()
        .map(|t| {
            let vs = t.at(0).and_then(Value::as_array).unwrap();
            assert_eq!(vs.len(), 3);
            let v = [0, 1, 2].map(|i| {
                let c = vs[i].as_array().unwrap();
                assert_eq!(c.len(), 3);
                [bits(&c[0]), bits(&c[1]), bits(&c[2])]
            });
            let m = t.at(1).unwrap();
            let m = if *m == Value::Null { None } else { Some(u32::try_from(m.as_i64().unwrap()).unwrap()) };
            (v, m)
        })
        .collect()
}

#[test]
fn the_second_reader_agrees_bit_for_bit_on_the_hand_made_files() {
    if !python_available() {
        return;
    }
    // (file, triangles): together they exercise a node translation, a matrix node, TRS with
    // rotation and non-uniform and negative scale, nested children, byte strides 16 and 24 with
    // an accessor offset, u8, u16 and u32 indices, a primitive without indices, a primitive
    // without a material and a default scene other than 0.
    for (file, n) in [("triangle.gltf", 1), ("cube.gltf", 24), ("quad_u8.gltf", 2), ("transforms.gltf", 6)] {
        let (doc, bin) = Document::load(&root().join("tests/data/gltf").join(file)).unwrap();
        let mesh = doc.triangles(&bin).unwrap();
        let ours: Vec<([[u64; 3]; 3], Option<u32>)> = mesh
            .triangles
            .iter()
            .map(|t| (t.v.map(|i| mesh.positions[i as usize].map(f64::to_bits)), t.material))
            .collect();
        let theirs = oracle(file);
        assert_eq!(ours.len(), n, "{file}");
        for (i, (a, b)) in ours.iter().zip(&theirs).enumerate() {
            let show = |v: &[[u64; 3]; 3]| v.map(|p| p.map(f64::from_bits));
            assert_eq!(a, b, "{file}: triangle {i}: ours {:?}, the oracle's {:?}", show(&a.0), show(&b.0));
        }
        assert_eq!(ours.len(), theirs.len(), "{file}");
        println!("{file}: {n} triangles agree bit for bit");
    }
}

/// `transforms.gltf` is not trivially placed: its transforms are inexact in f64 (so the
/// bit-for-bit agreement above checks the documented operation order), and its world-space
/// vertices match the transforms written out by hand to within rounding.
#[test]
fn transforms_gltf_matches_its_transforms_written_out() {
    let (doc, bin) = Document::load(&root().join("tests/data/gltf/transforms.gltf")).unwrap();
    let mesh = doc.triangles(&bin).unwrap();
    // Node 0: a general affine matrix (every entry non-zero, so the products' sums have three or
    // four non-zero terms and their order shows in the roundings), columns (0.8, 0.36, −0.48),
    // (−0.6, 0.48, −0.64), (0.1, 0.75, 0.55), translation (3.5, −1.75, 0.3).
    let m0 = |p: [f64; 3]| {
        [
            0.8 * p[0] - 0.6 * p[1] + 0.1 * p[2] + 3.5,
            0.36 * p[0] + 0.48 * p[1] + 0.75 * p[2] - 1.75,
            -0.48 * p[0] - 0.64 * p[1] + 0.55 * p[2] + 0.3,
        ]
    };
    // Node 1: T (−3.25, 0.5, 7.1) · R(q) · S (1.5, 0.25, 2), q = (1, 2, 3, 4) / √30.
    let rot = |q: [f64; 4], p: [f64; 3]| {
        // v' = v + 2 w (u × v) + 2 u × (u × v), u = (x, y, z).
        let (u, w) = ([q[0], q[1], q[2]], q[3]);
        let cross = |a: [f64; 3], b: [f64; 3]| {
            [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
        };
        let c = cross(u, p);
        let cc = cross(u, c);
        [0, 1, 2].map(|k| p[k] + 2.0 * w * c[k] + 2.0 * cc[k])
    };
    let s30 = 30f64.sqrt();
    let q1 = [1.0 / s30, 2.0 / s30, 3.0 / s30, 4.0 / s30];
    let n1 = |p: [f64; 3]| {
        let r = rot(q1, [1.5 * p[0], 0.25 * p[1], 2.0 * p[2]]);
        m0([r[0] - 3.25, r[1] + 0.5, r[2] + 7.1])
    };
    // Node 2 (scale −1, 1, 1) with child node 3: T (0.1, 0.2, 0.3) · R (45° about +Z).
    let h = (std::f64::consts::PI / 8.0).sin();
    let q3 = [0.0, 0.0, h, (std::f64::consts::PI / 8.0).cos()];
    let n3 = |p: [f64; 3]| {
        let r = rot(q3, p);
        m0([-(r[0] + 0.1), r[1] + 0.2, r[2] + 0.3])
    };
    let f = |x: f64| x as f32 as f64;
    let strided = [[0.1, 0.2, 0.3], [1.7, -0.4, 0.9], [0.25, 1.1, -0.6], [-0.8, 0.45, 1.35], [0.6, 0.6, 0.6]]
        .map(|p: [f64; 3]| p.map(f));
    let packed = [[0.0, 0.0, 0.0], [1.5, 0.0, 0.5], [0.2, 2.2, -0.1]].map(|p: [f64; 3]| p.map(f));
    let mut want = Vec::new();
    for node in [&n1 as &dyn Fn([f64; 3]) -> [f64; 3], &n3] {
        for t in [[0, 1, 2], [2, 3, 4]] {
            want.push((t.map(|i| node(strided[i])), Some(0)));
        }
        want.push(([node(packed[0]), node(packed[1]), node(packed[2])], Some(1)));
    }
    assert_eq!(mesh.triangles.len(), want.len());
    let mut inexact = 0;
    for (t, (w, m)) in mesh.triangles.iter().zip(&want) {
        assert_eq!(t.material, *m);
        for (k, &i) in t.v.iter().enumerate() {
            let p = mesh.positions[i as usize];
            for c in 0..3 {
                assert!((p[c] - w[k][c]).abs() < 1e-12, "{p:?} vs {:?}", w[k]);
                inexact += (p[c] != w[k][c]) as u32;
            }
        }
    }
    // A different operation order than the reader's gives different roundings somewhere.
    assert!(inexact > 0);
}
