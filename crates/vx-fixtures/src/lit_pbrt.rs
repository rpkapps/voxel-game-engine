//! W-LIT-BATH and W-LIT-BISTRO: two scenes of the pbrt-v4-scenes repository voxelised at
//! 2.5 cm like the other W-LIT scenes (`crate::lit`), for record 0013 (ADR 0020 asks for an
//! openly licensed interior; c-skep M2 for B8P bytes next to published numbers). Dev, test and
//! benchmark use only.
//!
//! # The scenes
//!
//! | Fixture | pbrt-v4-scenes file | Licence (as the repository states it) | Triangles |
//! |---|---|---|---|
//! | [`PbrtLitScene::Bath`] W-LIT-BATH | `contemporary-bathroom/contemporary-bathroom.pbrt` | CC Zero (Public Domain) | 601,642 |
//! | [`PbrtLitScene::Bistro`] W-LIT-BISTRO | `bistro/bistro_cafe.pbrt` | CC BY 4.0 | 2,832,120 |
//!
//! * W-LIT-BATH is an **interior**: a closed bathroom (floor, walls, ceiling, a window) with its
//!   fittings, by Mareck via Blend Swap (blend 13303). The repository's README.md states "CC
//!   Zero (Public Domain) license" and links the Public Domain Mark 1.0; the folder has no
//!   licence file; stated, not independently verified.
//! * W-LIT-BISTRO is the **exterior** of Amazon Lumberyard's Bistro (a Parisian street; its
//!   triangle count is ORCA's "Exterior" count in `bistro/README.txt`), not an interior.
//!   Attribution (CC BY 4.0, `bistro/LICENSE.txt`): "Amazon Lumberyard Bistro, Open Research
//!   Content Archive (ORCA)", Amazon Lumberyard, 2017,
//!   <http://developer.nvidia.com/orca/amazon-lumberyard-bistro>, converted to pbrt-v4 in
//!   mmp/pbrt-v4-scenes; voxelised here (a change).
//!
//! The files are **not** in the repository: `tools/m1/fetch-w-lit-pbrt.sh DIR` puts them under
//! `DIR/pbrt-v4-scenes/<path>`, and every file the reader opens is checked against
//! `tools/m1/w-lit-pbrt.pins` (size and SHA-256; an unpinned file is an error) before it is
//! parsed. `DIR` is `VX_W_LIT_DIR`, shared with the glTF W-LIT scenes.
//!
//! # From pbrt to voxels
//!
//! `crate::pbrt` reads the scene (its subset: PLY meshes, triangle meshes, Loop subdivision
//! surfaces, transforms, named materials). [`read_scene`] then multiplies every position and the
//! camera eye by the scene's metres per scene unit ([`PbrtLitScene::metres_per_unit`],
//! [`scale_to_metres`]), and the voxeliser takes 40 voxels per metre, as for every W-LIT scene
//! (2.5 cm voxels). The bathroom's unit is the metre (record 0013: its ceiling is at 2.79 m, its
//! bathtub 1.65 m long). The Bistro's unit is read as **0.625 m** (record 0013, "Units and
//! scale", finding RV1): its meshes are centimetres (the FBX metadata in `bistro_cafe.pbrt`:
//! `OriginalUnitScaleFactor : 1`; a terrace table's mesh is 84.34 units tall) and 1,545 of its
//! 1,591 shapes sit under a uniform 0.016 `Transform` scale, so a scene unit is 62.5 cm and the
//! Bistro is voxelised at 25 voxels per scene unit. That reading is inferred, not proven: the
//! file's declared unit (`UnitScaleFactor : 100`) is the metre, under which the same table would
//! be 1.35 m tall; record 0013's first filing used it (40 voxels per scene unit) and keeps those
//! results as context. Area lights (emissive shapes)
//! are voxelised like any shape with their material; alpha textures are ignored (whole
//! triangles); both are counted ([`PbrtInfo`]). `crate::voxelize` then places, voxelises and
//! solidifies with two additions for these scenes (its documentation): the camera eye seeds the
//! outside too (the bathroom is a closed room), and the interior material is the fixture
//! material with the most shell voxels next to a cavity.
//!
//! **Bistro region.** The whole Bistro at 2.5 cm needs far more than the 4 GiB build budget, so
//! W-LIT-BISTRO is a column region of it, by a rule written down before any voxelisation ran
//! (record 0013; applied unchanged at the corrected unit): a square of `2^k` chunks per side
//! centred on
//! the `bistro_cafe.pbrt` camera eye's column, all heights the kept triangles reach, with `k`
//! the largest of 7, 6, ..., 0 whose static build bytes (`voxelize::build_bytes`) fit half of
//! `voxelize::MAX_BUILD_BYTES` ([`choose_region`]); no other fallback. The fixture's extent is
//! the region's columns exactly (world voxel = domain voxel − (1, 0, 1)).
//!
//! **Materials.** One fixture material per `MakeNamedMaterial`, in definition order: id
//! [`MATERIAL_BASE`] + index (provisional, like every fixture material id; record 0013 lists the
//! names and pbrt types). The shell's smallest id wins where materials meet (the voxeliser's
//! rule), so earlier definitions win.

use std::collections::BTreeMap;
use std::path::Path;

use vx_voxel::MaterialId;

use crate::gltf::TriangleMesh;
use crate::lit::{LitError, LitFixture, asset_dir_from_env};
use crate::pbrt::{PbrtMaterial, PbrtScene, parse_scene};
use crate::sha256::{hex, sha256};
use crate::voxelize::{BuildOptions, ColumnRegion, MAX_BUILD_BYTES, VoxError, build_bytes, place_region};

/// The pins: `tools/m1/w-lit-pbrt.pins` (also read by `tools/m1/fetch-w-lit-pbrt.sh`).
pub const PINS_TEXT: &str = include_str!("../../../tools/m1/w-lit-pbrt.pins");

/// The subdirectory of the asset directory holding the repository's files.
pub const SUBDIR: &str = "pbrt-v4-scenes";

/// Fixture material of the first named material.
pub const MATERIAL_BASE: MaterialId = 64;

/// Candidate region sides in chunks, largest first ([`choose_region`]).
pub const REGION_CHUNKS: [u32; 8] = [128, 64, 32, 16, 8, 4, 2, 1];

/// The pbrt W-LIT scenes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PbrtLitScene {
    /// W-LIT-BATH: `contemporary-bathroom` (an interior).
    Bath,
    /// W-LIT-BISTRO: `bistro`, the `bistro_cafe` view (the exterior; a column region).
    Bistro,
}

impl PbrtLitScene {
    /// Both scenes.
    pub const ALL: [PbrtLitScene; 2] = [PbrtLitScene::Bath, PbrtLitScene::Bistro];

    /// The fixture name.
    pub fn name(self) -> &'static str {
        match self {
            PbrtLitScene::Bath => "W-LIT-BATH",
            PbrtLitScene::Bistro => "W-LIT-BISTRO",
        }
    }

    /// The scene with this fixture name (ASCII case-insensitive).
    pub fn from_name(name: &str) -> Option<PbrtLitScene> {
        PbrtLitScene::ALL.into_iter().find(|s| s.name().eq_ignore_ascii_case(name))
    }

    /// The top scene file in the repository.
    pub fn top_file(self) -> &'static str {
        match self {
            PbrtLitScene::Bath => "contemporary-bathroom/contemporary-bathroom.pbrt",
            PbrtLitScene::Bistro => "bistro/bistro_cafe.pbrt",
        }
    }

    /// Triangles the scene has (checked after reading).
    pub fn triangles(self) -> usize {
        match self {
            PbrtLitScene::Bath => 601_642,
            PbrtLitScene::Bistro => 2_832_120,
        }
    }

    /// Whether the scene is an interior (the bathroom) rather than an exterior (the Bistro).
    pub fn is_interior(self) -> bool {
        self == PbrtLitScene::Bath
    }

    /// Whether the fixture is a column region of the scene ([`choose_region`]).
    pub fn is_region(self) -> bool {
        self == PbrtLitScene::Bistro
    }

    /// Metres per scene unit (module documentation, "From pbrt to voxels"; record 0013, finding
    /// RV1): 1 for the bathroom, 0.625 for the Bistro (centimetre meshes under 0.016-scale
    /// transforms; inferred, not proven). Exact in binary.
    pub fn metres_per_unit(self) -> f64 {
        match self {
            PbrtLitScene::Bath => 1.0,
            PbrtLitScene::Bistro => 0.625,
        }
    }

    /// The licence as the repository states it. For the Bistro (CC BY 4.0) it names the licence
    /// with its URI (§3(a)(1)(C)) and the licence text's place, whose Section 5 is the
    /// disclaimer of warranties (§3(a)(1)(A)(iv)); the repository supplies no copyright notice.
    pub fn licence(self) -> &'static str {
        match self {
            PbrtLitScene::Bath => {
                "CC Zero (Public Domain), as stated in pbrt-v4-scenes README.md (link: Public Domain Mark \
                 1.0); no licence file in the folder; not independently verified"
            }
            PbrtLitScene::Bistro => {
                "CC BY 4.0, https://creativecommons.org/licenses/by/4.0/ (text: bistro/LICENSE.txt; its \
                 Section 5 disclaims warranties); no copyright notice supplied"
            }
        }
    }

    /// Author and source, as the repository credits them.
    pub fn attribution(self) -> &'static str {
        match self {
            PbrtLitScene::Bath => {
                "Mareck via Blend Swap (blend 13303); pbrt-v4 conversion: mmp/pbrt-v4-scenes"
            }
            PbrtLitScene::Bistro => {
                "Amazon Lumberyard Bistro, Open Research Content Archive (ORCA), Amazon Lumberyard, 2017, \
                 http://developer.nvidia.com/orca/amazon-lumberyard-bistro; pbrt-v4 conversion: \
                 mmp/pbrt-v4-scenes; voxelised by vx-fixtures"
            }
        }
    }
}

impl core::fmt::Display for PbrtLitScene {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.name())
    }
}

/// The parsed pins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pins {
    /// The repository commit.
    pub commit: String,
    /// Path → (bytes, SHA-256 lowercase hex).
    pub files: BTreeMap<String, (u64, String)>,
}

/// Parses a pins text: `#` comment lines, one `commit <40 hex>` line, then
/// `file <path> <bytes> <sha256>` lines (paths unique).
pub fn parse_pins(text: &str) -> Result<Pins, LitError> {
    let bad = |n: usize, m: &str| LitError::Pins(format!("line {}: {m}", n + 1));
    let mut commit = None;
    let mut files = BTreeMap::new();
    for (n, line) in text.lines().enumerate() {
        if line.starts_with('#') {
            continue;
        }
        let w: Vec<&str> = line.split(' ').collect();
        let hex_ok =
            |s: &str, len: usize| s.len() == len && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        match w.as_slice() {
            ["commit", c] if hex_ok(c, 40) && commit.is_none() && files.is_empty() => {
                commit = Some(c.to_string())
            }
            ["file", path, bytes, sum] if commit.is_some() && hex_ok(sum, 64) => {
                let b = bytes.parse::<u64>().map_err(|_| bad(n, "size"))?;
                if !bytes.bytes().all(|c| c.is_ascii_digit()) {
                    return Err(bad(n, "size"));
                }
                if files.insert(path.to_string(), (b, sum.to_string())).is_some() {
                    return Err(bad(n, "duplicate path"));
                }
            }
            _ => return Err(bad(n, "not a comment, commit or file line")),
        }
    }
    let commit = commit.ok_or_else(|| LitError::Pins("no commit line".into()))?;
    if files.is_empty() {
        return Err(LitError::Pins("no file line".into()));
    }
    Ok(Pins { commit, files })
}

/// The committed pins ([`PINS_TEXT`]).
pub fn pins() -> Result<Pins, LitError> {
    parse_pins(PINS_TEXT)
}

/// Reads `scene` from `dir/pbrt-v4-scenes/`: every file is checked against the pins before the
/// reader sees a byte. Positions and the camera eye are in metres ([`read_scene_pinned`]).
pub fn read_scene(scene: PbrtLitScene, dir: &Path) -> Result<PbrtScene, LitError> {
    read_scene_pinned(scene, &dir.join(SUBDIR), &pins()?)
}

/// Reads `scene`'s top file from `root` with `pins` ([`read_pinned`]), then converts it to metres
/// with [`scale_to_metres`] and [`PbrtLitScene::metres_per_unit`].
pub fn read_scene_pinned(scene: PbrtLitScene, root: &Path, pins: &Pins) -> Result<PbrtScene, LitError> {
    let mut parsed = read_pinned(scene.top_file(), root, pins)?;
    scale_to_metres(&mut parsed, scene.metres_per_unit());
    Ok(parsed)
}

/// Multiplies every position and the camera eye of `scene` by `metres_per_unit` (one rounded
/// `f64` product per coordinate; a factor of 1 changes nothing). Nothing else of the scene is a
/// length.
pub fn scale_to_metres(scene: &mut PbrtScene, metres_per_unit: f64) {
    for p in &mut scene.mesh.positions {
        *p = p.map(|c| c * metres_per_unit);
    }
    if let Some(eye) = &mut scene.camera_eye {
        *eye = eye.map(|c| c * metres_per_unit);
    }
}

/// Reads the scene whose top file is `top` from `root`, checking every file against `pins`.
pub fn read_pinned(top: &str, root: &Path, pins: &Pins) -> Result<PbrtScene, LitError> {
    let mut failure: Option<LitError> = None;
    let mut read = |path: &str| -> Result<Vec<u8>, String> {
        let r = (|| {
            let (bytes, sum) = pins.files.get(path).ok_or_else(|| LitError::Unpinned(path.to_string()))?;
            let full = root.join(path);
            let data =
                std::fs::read(&full).map_err(|e| LitError::Io(full.display().to_string(), e.to_string()))?;
            if data.len() as u64 != *bytes {
                return Err(LitError::PinnedSize(path.to_string(), *bytes, data.len() as u64));
            }
            let got = hex(&sha256(&data));
            if got != *sum {
                return Err(LitError::PinnedHash(path.to_string(), sum.clone(), got));
            }
            Ok(data)
        })();
        r.map_err(|e| {
            let m = e.to_string();
            failure = Some(e);
            m
        })
    };
    let parsed = parse_scene(top, &mut read);
    match (parsed, failure) {
        (Ok(s), _) => Ok(s),
        (Err(_), Some(e)) => Err(e),
        (Err(e), None) => Err(LitError::Pbrt(e)),
    }
}

/// What a pbrt W-LIT fixture was built from (record 0013's scene table).
#[derive(Clone, Debug, PartialEq)]
pub struct PbrtInfo {
    /// The scene.
    pub scene: PbrtLitScene,
    /// The named materials (fixture id = [`MATERIAL_BASE`] + index).
    pub materials: Vec<PbrtMaterial>,
    /// The camera eye in metres (scene units × [`PbrtLitScene::metres_per_unit`]), the air seed.
    pub camera_eye: [f64; 3],
    /// Files read and their bytes.
    pub files: usize,
    /// Bytes of the files read.
    pub file_bytes: u64,
    /// Shapes per type, in type-name order.
    pub shapes: Vec<(&'static str, usize)>,
    /// Shapes and triangles inside an `AreaLightSource` (emissive; voxelised as any shape).
    pub area_light: (usize, u64),
    /// Shapes and triangles with an alpha texture (ignored: whole triangles voxelised).
    pub alpha_texture: (usize, u64),
    /// Shapes under `ReverseOrientation` (no effect on voxels).
    pub reverse_orientation: usize,
    /// Shapes under a `Rotate` (0 on the pinned scenes; their sin and cos would round
    /// differently in another implementation).
    pub rotated: usize,
    /// Loop subdivision: control triangles, levels, triangles produced (per shape).
    pub loop_subdiv: Vec<(u32, u32, u32)>,
    /// For a region: the candidates tried by [`choose_region`] (chunks per side, static build
    /// bytes) and the chosen side in chunks.
    pub region: Option<(Vec<(u32, u64)>, u32)>,
}

/// The Bistro region rule (module documentation): the largest side in [`REGION_CHUNKS`] whose
/// static build bytes fit `MAX_BUILD_BYTES / 2`, centred on `eye`. Returns every candidate tried
/// (side, bytes) and the chosen side, or the last refusal.
pub fn choose_region(
    mesh: &TriangleMesh,
    material_of: impl Fn(Option<u32>) -> Option<MaterialId> + Copy,
    eye: [f64; 3],
) -> Result<(Vec<(u32, u64)>, u32), VoxError> {
    let mut tried = Vec::new();
    let mut last = None;
    for chunks in REGION_CHUNKS {
        let region = ColumnRegion { anchor_m: eye, half: 32 * chunks as i64 };
        let (p, tris) = place_region(mesh, material_of, [0.0; 3], region)?;
        let bytes = build_bytes(p.domain, tris.len());
        tried.push((chunks, bytes));
        if bytes <= MAX_BUILD_BYTES / 2 {
            return Ok((tried, chunks));
        }
        last = Some(VoxError::OverBudget {
            domain: p.domain,
            needs_at_least: bytes,
            budget: MAX_BUILD_BYTES / 2,
        });
    }
    Err(last.expect("REGION_CHUNKS is not empty"))
}

/// Loads and voxelises `scene` from `dir` (module documentation).
pub fn load(scene: PbrtLitScene, dir: &Path) -> Result<LitFixture, LitError> {
    let parsed = read_scene(scene, dir)?;
    if parsed.mesh.triangles.len() != scene.triangles() {
        return Err(LitError::Triangles(scene.triangles(), parsed.mesh.triangles.len()));
    }
    let eye = parsed.camera_eye.ok_or(LitError::NoCamera)?;
    if parsed.materials.len() > (MaterialId::MAX - MATERIAL_BASE) as usize {
        return Err(LitError::Pins("more named materials than fixture ids".into()));
    }
    let table: Vec<(&str, MaterialId)> = parsed
        .materials
        .iter()
        .enumerate()
        .map(|(i, m)| (m.name.as_str(), MATERIAL_BASE + i as MaterialId))
        .collect();
    let map = |m: Option<u32>| m.and_then(|i| table.get(i as usize)).map(|e| e.1);
    let region = if scene.is_region() {
        let (tried, chunks) = choose_region(&parsed.mesh, map, eye)?;
        Some((tried, chunks))
    } else {
        None
    };
    let options = BuildOptions {
        region: region.as_ref().map(|r| ColumnRegion { anchor_m: eye, half: 32 * r.1 as i64 }),
        air_seed_m: Some(eye),
        interior_from_shell: true,
        ..BuildOptions::default()
    };
    let mut f = LitFixture::from_mesh_with(&parsed.mesh, &table, MATERIAL_BASE, options)?;
    let pins = pins()?;
    let mut kinds: BTreeMap<&'static str, usize> = BTreeMap::new();
    for s in &parsed.shapes {
        *kinds.entry(s.kind).or_insert(0) += 1;
    }
    let count = |pred: &dyn Fn(&crate::pbrt::PbrtShape) -> bool| {
        let v: Vec<_> = parsed.shapes.iter().filter(|s| pred(s)).collect();
        (v.len(), v.iter().map(|s| s.triangles as u64).sum::<u64>())
    };
    f.pbrt = Some(PbrtInfo {
        scene,
        materials: parsed.materials.clone(),
        camera_eye: eye,
        files: parsed.files.len(),
        file_bytes: parsed.files.iter().map(|p| pins.files[p].0).sum(),
        shapes: kinds.into_iter().collect(),
        area_light: count(&|s| s.area_light),
        alpha_texture: count(&|s| s.alpha_texture),
        reverse_orientation: count(&|s| s.reverse_orientation).0,
        rotated: count(&|s| s.rotated).0,
        loop_subdiv: parsed
            .shapes
            .iter()
            .filter(|s| s.kind == "loopsubdiv")
            .map(|s| (s.control_triangles, s.levels, s.triangles))
            .collect(),
        region,
    });
    Ok(f)
}

/// Loads `scene` from the directory named by `VX_W_LIT_DIR`.
pub fn load_from_env(scene: PbrtLitScene) -> Result<LitFixture, LitError> {
    load(scene, &asset_dir_from_env()?)
}

/// The SHA-256 of a triangle list in voxel coordinates: per triangle its three vertices (x, y,
/// z, f64 little-endian) and its material (u32 little-endian; `u32::MAX` for none), in order.
/// `examples/w_lit_pbrt_review.rs` and `tools/m1/w-lit-pbrt-oracle.py` print it for the oracle
/// check.
pub fn triangle_hash(tris: &[([[f64; 3]; 3], Option<u32>)]) -> String {
    let mut buf = Vec::with_capacity(tris.len() * 76);
    for (v, m) in tris {
        for p in v {
            for c in p {
                buf.extend_from_slice(&c.to_le_bytes());
            }
        }
        buf.extend_from_slice(&m.unwrap_or(u32::MAX).to_le_bytes());
    }
    hex(&sha256(&buf))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pins_parse_and_cover_the_documents() {
        let p = pins().unwrap();
        assert_eq!(p.commit, "30cf4a0346ae5a80a2d7a530a3ef7d0fa4f70572");
        assert_eq!(p.files.len(), 1731);
        for doc in ["README.md", "bistro/LICENSE.txt", "bistro/README.txt"] {
            assert!(p.files.contains_key(doc), "{doc}");
        }
        for s in PbrtLitScene::ALL {
            assert!(p.files.contains_key(s.top_file()), "{s}");
        }
        // Geometry and scene files only: no texture or image.
        for path in p.files.keys() {
            let ok = path.ends_with(".ply")
                || path.ends_with(".pbrt")
                || path.ends_with(".txt")
                || path == "README.md";
            assert!(ok, "{path}");
        }
        assert_eq!(p.files.values().map(|f| f.0).sum::<u64>(), 338_262_222);
    }

    #[test]
    fn malformed_pins_are_refused() {
        let good = "# c\ncommit 30cf4a0346ae5a80a2d7a530a3ef7d0fa4f70572\nfile a.ply 3 \
                    ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n";
        assert_eq!(parse_pins(good).unwrap().files["a.ply"].0, 3);
        for bad in [
            good.replace("commit 30cf", "commit 30cg"),
            good.replace("file a.ply 3", "file a.ply -3"),
            good.replace("file a.ply 3", "file a.ply +3"),
            good.replace(" 3 ", " 3  "),
            good.replace("ba78", "BA78"),
            format!("{good}file a.ply 3 ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad\n"),
            good.replace("# c\ncommit 30cf4a0346ae5a80a2d7a530a3ef7d0fa4f70572\n", ""),
            "commit 30cf4a0346ae5a80a2d7a530a3ef7d0fa4f70572\n".to_string(),
            format!("{good}\n"),
            format!("{good}commit 30cf4a0346ae5a80a2d7a530a3ef7d0fa4f70572\n"),
        ] {
            assert!(matches!(parse_pins(&bad), Err(LitError::Pins(_))), "{bad:?}");
        }
    }

    #[test]
    fn the_fetch_script_reads_the_same_pins_file() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/m1");
        let script = std::fs::read_to_string(root.join("fetch-w-lit-pbrt.sh")).unwrap();
        assert!(script.contains("PINS=\"$HERE/w-lit-pbrt.pins\""));
        assert_eq!(std::fs::read_to_string(root.join("w-lit-pbrt.pins")).unwrap(), PINS_TEXT);
    }

    #[test]
    fn names_round_trip() {
        for s in PbrtLitScene::ALL {
            assert_eq!(PbrtLitScene::from_name(s.name()), Some(s));
            assert_eq!(PbrtLitScene::from_name(&s.name().to_ascii_lowercase()), Some(s));
            assert!(crate::lit::LitScene::from_name(s.name()).is_none());
        }
        assert!(PbrtLitScene::Bath.is_interior() && !PbrtLitScene::Bistro.is_interior());
        assert_eq!(PbrtLitScene::from_name("W-LIT-FORT"), None);
    }

    /// Reads go through the pins: a missing directory, an unpinned include, a wrong size and a
    /// wrong hash are typed errors raised before parsing.
    #[test]
    fn every_read_is_checked_against_the_pins() {
        let tmp = std::env::temp_dir().join(format!("vx-fixtures-lit-pbrt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        assert!(matches!(read_scene(PbrtLitScene::Bath, &tmp), Err(LitError::Io(..))));
        let top = tmp.join(SUBDIR).join(PbrtLitScene::Bath.top_file());
        std::fs::create_dir_all(top.parent().unwrap()).unwrap();
        std::fs::write(&top, b"WorldBegin\n").unwrap();
        let pinned = pins().unwrap().files[PbrtLitScene::Bath.top_file()].0;
        assert_eq!(
            read_scene(PbrtLitScene::Bath, &tmp).unwrap_err(),
            LitError::PinnedSize(PbrtLitScene::Bath.top_file().into(), pinned, 11)
        );
        let mut same_size = vec![b'#'; pinned as usize];
        same_size[0] = b'x';
        std::fs::write(&top, &same_size).unwrap();
        assert!(matches!(read_scene(PbrtLitScene::Bath, &tmp), Err(LitError::PinnedHash(..))));
        // A hand-made scene whose top file is pinned but whose include is not.
        let root = tmp.join("hand");
        std::fs::create_dir_all(&root).unwrap();
        let top = b"WorldBegin\nInclude \"more.pbrt\"\n";
        std::fs::write(root.join("top.pbrt"), top).unwrap();
        std::fs::write(root.join("more.pbrt"), b"").unwrap();
        let mut p = Pins { commit: "0".repeat(40), files: BTreeMap::new() };
        p.files.insert("top.pbrt".into(), (top.len() as u64, hex(&sha256(top))));
        assert_eq!(read_pinned("top.pbrt", &root, &p).unwrap_err(), LitError::Unpinned("more.pbrt".into()));
        p.files.insert("more.pbrt".into(), (0, hex(&sha256(b""))));
        let s = read_pinned("top.pbrt", &root, &p).unwrap();
        assert_eq!(s.files, ["top.pbrt", "more.pbrt"]);
        // A pbrt error after the pinned reads.
        std::fs::write(root.join("more.pbrt"), b"").unwrap();
        let bad = b"WorldBegin\nFrob\n";
        std::fs::write(root.join("bad.pbrt"), bad).unwrap();
        p.files.insert("bad.pbrt".into(), (bad.len() as u64, hex(&sha256(bad))));
        assert!(matches!(read_pinned("bad.pbrt", &root, &p), Err(LitError::Pbrt(_))));
        std::fs::remove_dir_all(&tmp).unwrap();
        assert_eq!(triangle_hash(&[]), "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    }

    /// Finding RV1 of record 0013: the Bistro is read in metres at 0.625 m per scene unit, the
    /// bathroom at 1 m; positions and the camera eye are scaled, through the same path as
    /// [`read_scene`], on hand-made files under both scenes' top-file names.
    #[test]
    fn the_scenes_are_read_in_metres() {
        assert_eq!(PbrtLitScene::Bath.metres_per_unit(), 1.0);
        assert_eq!(PbrtLitScene::Bistro.metres_per_unit(), 0.625);
        let tmp = std::env::temp_dir().join(format!("vx-fixtures-lit-pbrt-units-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let text =
            b"LookAt -11.7 2.5 6.5   -8.5 2.8 8   0 1 0\nCamera \"perspective\" \"float fov\" [ 53 ]\n\
                     WorldBegin\nMakeNamedMaterial \"m\" \"string type\" \"diffuse\"\nNamedMaterial \"m\"\n\
                     Shape \"trianglemesh\" \"point3 P\" [ 8 0 -16  0.8 4 0  -11.7 0.3 6.5 ]\n";
        let mut p = Pins { commit: "0".repeat(40), files: BTreeMap::new() };
        for s in PbrtLitScene::ALL {
            let f = tmp.join(s.top_file());
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, text).unwrap();
            p.files.insert(s.top_file().into(), (text.len() as u64, hex(&sha256(text))));
        }
        let scene_units = [[8.0, 0.0, -16.0], [0.8, 4.0, 0.0], [-11.7, 0.3, 6.5]];
        let bath = read_scene_pinned(PbrtLitScene::Bath, &tmp, &p).unwrap();
        assert_eq!(bath.mesh.positions, scene_units);
        assert_eq!(bath.camera_eye, Some([-11.7, 2.5, 6.5]));
        let bistro = read_scene_pinned(PbrtLitScene::Bistro, &tmp, &p).unwrap();
        assert_eq!(
            bistro.mesh.positions,
            [[5.0, 0.0, -10.0], [0.5, 2.5, 0.0], [-11.7 * 0.625, 0.3 * 0.625, 4.0625]]
        );
        assert_eq!(bistro.camera_eye, Some([-7.3125, 1.5625, 4.0625]));
        assert_eq!((&bistro.mesh.triangles, &bistro.materials), (&bath.mesh.triangles, &bath.materials));
        assert_eq!((bistro.shapes.len(), bistro.shapes[0].triangles), (1, 1));
        // A factor of 1 leaves every bit as it was (the bathroom), including signed zeros.
        let mut z = bath.clone();
        z.mesh.positions.push([-0.0, 0.0, -0.0]);
        let before = z.clone();
        scale_to_metres(&mut z, 1.0);
        assert!(
            z.mesh
                .positions
                .iter()
                .flatten()
                .zip(before.mesh.positions.iter().flatten())
                .all(|(a, b)| a.to_bits() == b.to_bits())
        );
        std::fs::remove_dir_all(&tmp).unwrap();
    }

    /// Finding RV6 of record 0013: CC BY 4.0 §3(a)(1) asks whoever shares the Bistro (modified)
    /// for the creator, the material's URI, an indication of changes, a notice referring to the
    /// disclaimer of warranties and the licence's text, URI or hyperlink.
    #[test]
    fn the_bistro_licence_and_attribution_carry_cc_by_4_0_s_notices() {
        let l = PbrtLitScene::Bistro.licence();
        assert!(l.starts_with("CC BY 4.0, https://creativecommons.org/licenses/by/4.0/ "), "{l}");
        assert!(l.contains("bistro/LICENSE.txt") && l.contains("Section 5 disclaims warranties"), "{l}");
        assert!(pins().unwrap().files.contains_key("bistro/LICENSE.txt"));
        let a = PbrtLitScene::Bistro.attribution();
        for part in [
            "Amazon Lumberyard Bistro",
            "http://developer.nvidia.com/orca/amazon-lumberyard-bistro",
            "voxelised",
        ] {
            assert!(a.contains(part), "{a}");
        }
    }

    #[test]
    fn the_region_rule_takes_the_largest_side_within_half_the_budget() {
        use crate::gltf::Triangle;
        // A ground triangle wider than the largest candidate and a small one 66 m up at the
        // eye's column: every candidate keeps both. In the whole placement the shift is -2 on y,
        // so the triangles lie at q_y = 2 and 2,642; their layers run 1 ..= 2,642 and the
        // region's domain is 2,642 - 1 + 3 = 2,644 voxels tall. The 32-chunk side then needs
        // more than half the budget but less than all of it.
        let mesh = TriangleMesh {
            positions: vec![
                [-300.0, 0.0, -300.0],
                [300.0, 0.0, -300.0],
                [0.0, 0.0, 300.0],
                [0.0, 66.0, 0.0],
                [0.5, 66.0, 0.0],
                [0.0, 66.0, 0.5],
            ],
            triangles: vec![
                Triangle { v: [0, 1, 2], material: Some(0) },
                Triangle { v: [3, 4, 5], material: Some(1) },
            ],
        };
        let map = |m: Option<u32>| m.map(|i| MATERIAL_BASE + i as MaterialId);
        let (tried, chunks) = choose_region(&mesh, map, [0.1, 1.0, 0.1]).unwrap();
        // By hand (voxelize::build_bytes): side 2 * 32 * c + 2 columns, 2,644 layers, 2
        // triangles of 80 bytes.
        let by_hand = |c: u64| {
            let (n, ny) = (64 * c + 2, 2644u64);
            let (words, rows, bricks) = (n.div_ceil(64), ny * n, n.div_ceil(8).pow(2) * ny.div_ceil(8));
            2 * 80 + bricks * 4 + words * rows * 16 + words * 32 + rows * 17 + n * n * 4 + 32 + 32 + 256 * 48
        };
        let want: Vec<(u32, u64)> = [128u32, 64, 32, 16].iter().map(|&c| (c, by_hand(c as u64))).collect();
        assert_eq!(tried, want);
        assert_eq!(chunks, 16);
        assert!(want[1].1 > MAX_BUILD_BYTES);
        assert!(want[2].1 > MAX_BUILD_BYTES / 2 && want[2].1 <= MAX_BUILD_BYTES);
        assert!(want[3].1 <= MAX_BUILD_BYTES / 2);
        // A scene taller than a domain may be: the placement's refusal.
        let mut tall = mesh.clone();
        tall.positions[3][1] = 1.0e6;
        assert!(matches!(choose_region(&tall, map, [0.1, 1.0, 0.1]), Err(VoxError::TooLarge(_))));
    }
}
