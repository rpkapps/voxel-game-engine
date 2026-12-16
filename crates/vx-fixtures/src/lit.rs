//! W-LIT: published scenes voxelised at 2.5 cm, for B-REP-LIT (ADR 0020 Follow-ups "W-LIT",
//! M1 gate 3; SYNTHESIS §3.2 row 2 and §6). Dev, test and benchmark use only.
//!
//! # The scenes
//!
//! Three Poly Haven models, geometry only (the 1k glTF file and its `.bin` buffer; no textures):
//!
//! | Fixture | Poly Haven asset | Author(s) | Triangles | Size (m, x × y × z) |
//! |---|---|---|---|---|
//! | [`LitScene::Fort`] W-LIT-FORT | `modular_fort_01` | Rico Cilliers | 28,218 | 42.7 × 13.7 × 71.4 |
//! | [`LitScene::Cliff`] W-LIT-CLIFF | `coastal_cliff_04` | Rob Tuytel, Rico Cilliers | 1,537,926 | 86.8 × 11.0 × 24.2 |
//! | [`LitScene::Facade`] W-LIT-FACADE | `modular_urban_apartments_facade` | James Ray Cock | 270,045 | 51.5 × 17.0 × 6.7 |
//!
//! Poly Haven publishes its assets under CC0 1.0 (as stated to this project; its licence page
//! was not reachable from the build machine). The assets are **not** in the repository:
//! `tools/m1/fetch-w-lit.sh DIR` downloads them into `DIR/<asset>/` and checks the pinned
//! SHA-256 below; [`LitFixture::load`] checks size and SHA-256 again before it parses a byte.
//! [`asset_dir_from_env`] reads the directory from `VX_W_LIT_DIR`.
//!
//! # From glTF to voxels
//!
//! `crate::gltf` reads the scene's triangles (metres, +Y up); `crate::voxelize` places them
//! (the scene's minimum corner in voxel 2 of every axis), marks every voxel a triangle touches
//! (conservative, smallest material id wins) and fills enclosed cavities with the scene's
//! interior material. The fixture's extent is chunks `0 .. ⌈D_k / 64⌉` per axis, where `D_k` is
//! the voxelised domain; voxels outside the domain are empty.
//!
//! # Materials
//!
//! Each glTF material maps to one fixture material ([`SceneSpec::materials`]); the glTF names
//! are checked. The names of the fixture materials are stand-ins (the ids are provisional,
//! `crate::materials`): what the mapping preserves is the partition of the surface into the
//! scene's materials. Per-voxel variation from the textures is not represented (geometry only).

use std::path::{Path, PathBuf};

use vx_core::IVec3;
use vx_jobs::JobSystem;
use vx_voxel::{BuildError, Extent, MaterialId, VoxelWorld};

use crate::generate::{self, ColumnGen};
use crate::gltf::{Document, GltfError, TriangleMesh};
use crate::materials::{CONCRETE, GLASS, PLASTER, STEEL, STONE_A, STONE_B, STONE_C};
use crate::sha256::{hex, sha256};
use crate::voxelize::{BuildOptions, VoxError, VoxelScene};

/// The environment variable naming the W-LIT asset directory.
pub const ENV_DIR: &str = "VX_W_LIT_DIR";

/// The W-LIT scenes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LitScene {
    /// W-LIT-FORT: Poly Haven `modular_fort_01` (stone fort kit).
    Fort,
    /// W-LIT-CLIFF: Poly Haven `coastal_cliff_04` (scanned rock cliff).
    Cliff,
    /// W-LIT-FACADE: Poly Haven `modular_urban_apartments_facade` (apartment facade kit).
    Facade,
}

/// One pinned file of a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssetFile {
    /// File name inside the asset's directory.
    pub name: &'static str,
    /// Where `tools/m1/fetch-w-lit.sh` downloads it (the Poly Haven API's `gltf.1k` listing).
    pub url: &'static str,
    /// Size in bytes.
    pub bytes: u64,
    /// SHA-256, lowercase hex.
    pub sha256: &'static str,
}

/// Everything pinned about a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SceneSpec {
    /// Poly Haven asset id (also the directory name under the asset directory).
    pub asset: &'static str,
    /// Author(s) as Poly Haven lists them.
    pub authors: &'static str,
    /// The glTF file.
    pub gltf: AssetFile,
    /// Its one buffer.
    pub bin: AssetFile,
    /// Triangles of the default scene (checked after reading).
    pub triangles: usize,
    /// glTF material `i` (by name) → fixture material.
    pub materials: &'static [(&'static str, MaterialId)],
    /// The material of enclosed cavities (solidification).
    pub interior: MaterialId,
}

const PH: &str = "https://dl.polyhaven.org/file/ph-assets/Models/gltf";

const FORT: SceneSpec = SceneSpec {
    asset: "modular_fort_01",
    authors: "Rico Cilliers",
    gltf: AssetFile {
        name: "modular_fort_01_1k.gltf",
        url: "1k/modular_fort_01/modular_fort_01_1k.gltf",
        bytes: 71_433,
        sha256: "829ac97d4c5c5672d3055d772e0ef4b545ad93cb4b639296f34e3ddf04cf9faf",
    },
    bin: AssetFile {
        name: "modular_fort_01.bin",
        url: "8k/modular_fort_01/modular_fort_01.bin",
        bytes: 1_288_144,
        sha256: "de86e71af4cd5b37006914a8e7ae7de59b245b73364317f1886285a6aa797f57",
    },
    triangles: 28_218,
    materials: &[
        ("modular_fort_01_wall_1", STONE_A),
        ("modular_fort_01_trim_1", STONE_B),
        ("modular_fort_01_plaster_1", PLASTER),
    ],
    interior: STONE_A,
};

const CLIFF: SceneSpec = SceneSpec {
    asset: "coastal_cliff_04",
    authors: "Rob Tuytel (photography, processing), Rico Cilliers (cleanup)",
    gltf: AssetFile {
        name: "coastal_cliff_04_1k.gltf",
        url: "1k/coastal_cliff_04/coastal_cliff_04_1k.gltf",
        bytes: 2_828,
        sha256: "645cadf494f60e247434451af6a88291d3be3019aa0973d635596810b0fe2d11",
    },
    bin: AssetFile {
        name: "coastal_cliff_04.bin",
        url: "8k/coastal_cliff_04/coastal_cliff_04.bin",
        bytes: 43_704_136,
        sha256: "f7c3a18acc848552b91b0de931ba8439d5f2a8849bd0d4ac718878aa4a90abcf",
    },
    triangles: 1_537_926,
    materials: &[("coastal_cliff_04", STONE_A)],
    interior: STONE_A,
};

const FACADE: SceneSpec = SceneSpec {
    asset: "modular_urban_apartments_facade",
    authors: "James Ray Cock",
    gltf: AssetFile {
        name: "modular_urban_apartments_facade_1k.gltf",
        url: "1k/modular_urban_apartments_facade/modular_urban_apartments_facade_1k.gltf",
        bytes: 270_799,
        sha256: "1a5a17dffd27fb9e1236dea7e51c4e0393a9d88ed0885a0621e67a37f80b27eb",
    },
    bin: AssetFile {
        name: "modular_urban_apartments_facade.bin",
        url: "8k/modular_urban_apartments_facade/modular_urban_apartments_facade.bin",
        bytes: 8_168_772,
        sha256: "f041e71b6bd31864f20dd64d3a82519454a603c300686161e0349ff44f838bf2",
    },
    triangles: 270_045,
    materials: &[
        ("modular_urban_apartments_facade_objects", STEEL),
        ("modular_urban_apartments_facade_glass", GLASS),
        ("modular_urban_apartments_facade_trim_01", CONCRETE),
        ("modular_urban_apartments_facade_trim_02", STONE_C),
        ("modular_urban_apartments_facade_plaster", PLASTER),
    ],
    interior: PLASTER,
};

impl LitScene {
    /// Every scene.
    pub const ALL: [LitScene; 3] = [LitScene::Fort, LitScene::Cliff, LitScene::Facade];

    /// The fixture name (`"W-LIT-FORT"`, ...).
    pub fn name(self) -> &'static str {
        match self {
            LitScene::Fort => "W-LIT-FORT",
            LitScene::Cliff => "W-LIT-CLIFF",
            LitScene::Facade => "W-LIT-FACADE",
        }
    }

    /// The scene with this fixture name (ASCII case-insensitive).
    pub fn from_name(name: &str) -> Option<LitScene> {
        LitScene::ALL.into_iter().find(|s| s.name().eq_ignore_ascii_case(name))
    }

    /// The pinned description.
    pub fn spec(self) -> &'static SceneSpec {
        match self {
            LitScene::Fort => &FORT,
            LitScene::Cliff => &CLIFF,
            LitScene::Facade => &FACADE,
        }
    }

    /// The download URL of `file` (one of this scene's two files).
    pub fn url(file: &AssetFile) -> String {
        format!("{PH}/{}", file.url)
    }
}

impl core::fmt::Display for LitScene {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.name())
    }
}

/// Why a W-LIT scene could not be loaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LitError {
    /// `VX_W_LIT_DIR` is not set (or empty).
    NoAssetDir,
    /// A file could not be read: path and message.
    Io(String, String),
    /// A file has the wrong size: name, pinned, found.
    Size(&'static str, u64, u64),
    /// A file has the wrong SHA-256: name, pinned, found.
    Hash(&'static str, &'static str, String),
    /// The glTF file is not UTF-8.
    NotUtf8,
    /// The glTF reader refused the scene.
    Gltf(GltfError),
    /// The glTF buffer is not the pinned `.bin`: found URI.
    BufferUri(String),
    /// The glTF materials are not the pinned ones: index and found name.
    MaterialName(usize, Option<String>),
    /// The scene has another number of triangles than pinned: pinned, found.
    Triangles(usize, usize),
    /// Voxelisation failed.
    Vox(VoxError),
    /// The voxelised domain does not fit an extent.
    Extent,
    /// The pbrt reader refused the scene (`crate::pbrt`).
    Pbrt(crate::pbrt::PbrtError),
    /// A file the pbrt scene reads is not in `tools/m1/w-lit-pbrt.pins`.
    Unpinned(String),
    /// A pbrt scene file has the wrong size: path, pinned, found.
    PinnedSize(String, u64, u64),
    /// A pbrt scene file has the wrong SHA-256: path, pinned, found.
    PinnedHash(String, String, String),
    /// `tools/m1/w-lit-pbrt.pins` is malformed (what).
    Pins(String),
    /// The pbrt scene has no camera eye to seed its air (`crate::lit_pbrt`).
    NoCamera,
}

impl core::fmt::Display for LitError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            LitError::NoAssetDir => {
                write!(f, "{ENV_DIR} is not set: run tools/m1/fetch-w-lit.sh DIR and set {ENV_DIR}=DIR")
            }
            LitError::Io(p, e) => write!(f, "{p}: {e}"),
            LitError::Size(n, want, got) => write!(f, "{n}: {got} bytes, pinned {want}"),
            LitError::Hash(n, want, got) => write!(f, "{n}: SHA-256 {got}, pinned {want}"),
            LitError::NotUtf8 => f.write_str("glTF file is not UTF-8"),
            LitError::Gltf(e) => write!(f, "glTF: {e}"),
            LitError::BufferUri(u) => write!(f, "glTF buffer URI {u:?} is not the pinned .bin"),
            LitError::MaterialName(i, n) => write!(f, "glTF material {i} is {n:?}, not the pinned name"),
            LitError::Triangles(want, got) => write!(f, "{got} triangles, pinned {want}"),
            LitError::Vox(e) => write!(f, "voxelisation: {e}"),
            LitError::Extent => f.write_str("voxelised domain does not fit an extent"),
            LitError::Pbrt(e) => write!(f, "pbrt: {e}"),
            LitError::Unpinned(p) => write!(f, "{p}: not in tools/m1/w-lit-pbrt.pins"),
            LitError::PinnedSize(p, want, got) => write!(f, "{p}: {got} bytes, pinned {want}"),
            LitError::PinnedHash(p, want, got) => write!(f, "{p}: SHA-256 {got}, pinned {want}"),
            LitError::Pins(m) => write!(f, "tools/m1/w-lit-pbrt.pins: {m}"),
            LitError::NoCamera => f.write_str("the pbrt scene sets no LookAt camera"),
        }
    }
}

impl std::error::Error for LitError {}

impl From<GltfError> for LitError {
    fn from(e: GltfError) -> Self {
        LitError::Gltf(e)
    }
}

impl From<VoxError> for LitError {
    fn from(e: VoxError) -> Self {
        LitError::Vox(e)
    }
}

/// The asset directory from `VX_W_LIT_DIR`.
pub fn asset_dir_from_env() -> Result<PathBuf, LitError> {
    match std::env::var_os(ENV_DIR) {
        Some(d) if !d.is_empty() => Ok(PathBuf::from(d)),
        _ => Err(LitError::NoAssetDir),
    }
}

/// Checks `bytes` against `file`'s pinned size and SHA-256.
pub fn verify(file: &AssetFile, bytes: &[u8]) -> Result<(), LitError> {
    if bytes.len() as u64 != file.bytes {
        return Err(LitError::Size(file.name, file.bytes, bytes.len() as u64));
    }
    let got = hex(&sha256(bytes));
    if got != file.sha256 {
        return Err(LitError::Hash(file.name, file.sha256, got));
    }
    Ok(())
}

fn read(path: &Path) -> Result<Vec<u8>, LitError> {
    std::fs::read(path).map_err(|e| LitError::Io(path.display().to_string(), e.to_string()))
}

/// Reads the triangles of a glTF document whose buffer must be `bin_name`, checking that its
/// materials are named as in `materials` (in order, same count).
pub fn read_mesh(
    gltf_text: &[u8],
    bin: &[u8],
    bin_name: &str,
    materials: &[(&str, MaterialId)],
) -> Result<TriangleMesh, LitError> {
    let text = core::str::from_utf8(gltf_text).map_err(|_| LitError::NotUtf8)?;
    let doc = Document::parse(text)?;
    if doc.buffer_uri() != bin_name {
        return Err(LitError::BufferUri(doc.buffer_uri().to_string()));
    }
    let names = doc.material_names();
    for i in 0..names.len().max(materials.len()) {
        let found = names.get(i).cloned().flatten();
        if found.as_deref() != materials.get(i).map(|m| m.0) {
            return Err(LitError::MaterialName(i, found));
        }
    }
    Ok(doc.triangles(bin)?)
}

/// A voxelised W-LIT scene (or any glTF scene voxelised the same way) as a fixture generator.
#[derive(Debug)]
pub struct LitFixture {
    scene: Option<LitScene>,
    pub(crate) pbrt: Option<crate::lit_pbrt::PbrtInfo>,
    voxels: VoxelScene,
    triangles: usize,
    extent: Extent,
    offset: [f64; 3],
    /// The domain voxel of world voxel 0: `(1, 0, 1)` for a column region (its x and z pad
    /// layers lie outside the extent), else 0.
    origin: [i64; 3],
}

impl LitFixture {
    /// Loads `scene` from `dir/<asset>/`: reads both files, checks their pinned sizes and
    /// SHA-256, then parses and voxelises those same bytes.
    pub fn load(scene: LitScene, dir: &Path) -> Result<LitFixture, LitError> {
        LitFixture::load_with(scene, dir, BuildOptions::default())
    }

    /// [`LitFixture::load`] with other voxelisation options (a placement offset of ½ voxel, to
    /// measure the placement's effect; record 0011). The W-LIT fixtures are offset 0.
    pub fn load_with(scene: LitScene, dir: &Path, options: BuildOptions) -> Result<LitFixture, LitError> {
        let s = scene.spec();
        let d = dir.join(s.asset);
        let gltf = read(&d.join(s.gltf.name))?;
        verify(&s.gltf, &gltf)?;
        let bin = read(&d.join(s.bin.name))?;
        verify(&s.bin, &bin)?;
        let mesh = read_mesh(&gltf, &bin, s.bin.name, s.materials)?;
        drop(bin);
        if mesh.triangles.len() != s.triangles {
            return Err(LitError::Triangles(s.triangles, mesh.triangles.len()));
        }
        let mut f = LitFixture::from_mesh_with(&mesh, s.materials, s.interior, options)?;
        f.scene = Some(scene);
        Ok(f)
    }

    /// Loads `scene` from the directory named by `VX_W_LIT_DIR`.
    pub fn load_from_env(scene: LitScene) -> Result<LitFixture, LitError> {
        LitFixture::load(scene, &asset_dir_from_env()?)
    }

    /// Voxelises `mesh` with the material table `materials` (glTF material `i` → `materials[i].1`;
    /// a triangle without a material is refused) and `interior` for enclosed cavities, within
    /// `voxelize::MAX_BUILD_BYTES` (else `LitError::Vox(VoxError::OverBudget { .. })`).
    pub fn from_mesh(
        mesh: &TriangleMesh,
        materials: &[(&str, MaterialId)],
        interior: MaterialId,
    ) -> Result<LitFixture, LitError> {
        LitFixture::from_mesh_with(mesh, materials, interior, BuildOptions::default())
    }

    /// [`LitFixture::from_mesh`] with other voxelisation options (`VoxelScene::build_with`).
    pub fn from_mesh_with(
        mesh: &TriangleMesh,
        materials: &[(&str, MaterialId)],
        interior: MaterialId,
        options: BuildOptions,
    ) -> Result<LitFixture, LitError> {
        let map =
            |m: Option<u32>| m.and_then(|i| materials.get(i as usize)).map(|e| e.1).filter(|&id| id != 0);
        let voxels = VoxelScene::build_with(mesh, map, interior, options)?;
        // A column region's extent is its columns exactly (module documentation of
        // `crate::lit_pbrt`); a whole scene's is its domain.
        let (origin, cols) = match voxels.placement().region {
            Some(_) => ([1, 0, 1], [voxels.dims()[0] - 2, voxels.dims()[1], voxels.dims()[2] - 2]),
            None => ([0; 3], voxels.dims()),
        };
        let size = cols.map(|d| d.div_ceil(64) as u32);
        let extent = Extent::from_chunks(IVec3::ZERO, size).map_err(|_| LitError::Extent)?;
        let offset = options.offset;
        Ok(LitFixture {
            scene: None,
            pbrt: None,
            voxels,
            triangles: mesh.triangles.len(),
            extent,
            offset,
            origin,
        })
    }

    /// The pbrt scene, if loaded with `crate::lit_pbrt::load`.
    pub fn pbrt(&self) -> Option<&crate::lit_pbrt::PbrtInfo> {
        self.pbrt.as_ref()
    }

    /// The fixture's name: the W-LIT scene's (`W-LIT-FORT`, ..., `W-LIT-BATH`), or `None`.
    pub fn name(&self) -> Option<&'static str> {
        match (&self.scene, &self.pbrt) {
            (Some(s), _) => Some(s.name()),
            (None, Some(p)) => Some(p.scene.name()),
            (None, None) => None,
        }
    }

    /// The domain voxel of world voxel 0 (`(1, 0, 1)` for a column region, else 0).
    pub fn origin(&self) -> [i64; 3] {
        self.origin
    }

    /// The placement offset in voxels per axis (0 unless built with other options).
    pub fn placement_offset(&self) -> [f64; 3] {
        self.offset
    }

    /// The scene, if loaded with [`LitFixture::load`].
    pub fn scene(&self) -> Option<LitScene> {
        self.scene
    }

    /// The voxelised scene (placement, counts, per-voxel material).
    pub fn voxels(&self) -> &VoxelScene {
        &self.voxels
    }

    /// Triangles read from the glTF scene.
    pub fn triangles(&self) -> usize {
        self.triangles
    }

    /// The extent: chunks `0 .. ⌈D_k / 64⌉` per axis (for a column region, `0 .. ⌈(D_k − 2) / 64⌉`
    /// in x and z: its columns; world voxel `p` is domain voxel `p + origin`).
    pub fn extent(&self) -> Extent {
        self.extent
    }

    /// The material of voxel `p` (empty outside the voxelised domain).
    pub fn material(&self, p: IVec3) -> MaterialId {
        let o = self.origin;
        self.voxels.material(p.x as i64 + o[0], p.y as i64 + o[1], p.z as i64 + o[2])
    }

    /// Builds the world over [`LitFixture::extent`], generating chunks on `jobs` (any worker
    /// count gives the same world).
    pub fn build(&self, jobs: &JobSystem) -> Result<VoxelWorld, BuildError> {
        generate::build_world(self, self.extent, jobs)
    }
}

impl ColumnGen for LitFixture {
    type Col = i32;

    fn column(&self, x: i32, z: i32) -> i32 {
        let o = self.origin;
        // Column tops are domain y; the y origin is 0 for every fixture.
        self.voxels.column_top(x as i64 + o[0], z as i64 + o[2]).unwrap_or(i32::MIN)
    }

    fn top(&self, col: &i32) -> i32 {
        *col
    }

    fn voxel(&self, col: &i32, x: i32, y: i32, z: i32) -> MaterialId {
        let o = self.origin;
        if y > *col { 0 } else { self.voxels.material(x as i64 + o[0], y as i64 + o[1], z as i64 + o[2]) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::materials;

    fn data(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/gltf").join(name)
    }

    #[test]
    fn names_round_trip_and_specs_are_consistent() {
        for s in LitScene::ALL {
            assert_eq!(LitScene::from_name(s.name()), Some(s));
            assert_eq!(LitScene::from_name(&s.name().to_ascii_lowercase()), Some(s));
            let p = s.spec();
            assert!(p.gltf.name.starts_with(p.asset) && p.gltf.name.ends_with("_1k.gltf"));
            assert_eq!(p.bin.name, format!("{}.bin", p.asset));
            for f in [p.gltf, p.bin] {
                assert_eq!(f.sha256.len(), 64);
                assert!(f.sha256.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)));
                assert!(f.url.ends_with(&format!("/{}/{}", p.asset, f.name)), "{}", f.url);
                assert!(LitScene::url(&f).starts_with("https://dl.polyhaven.org/"));
            }
            assert!(p.materials.iter().all(|m| materials::name(m.1) != "?" && m.1 != 0));
            assert!(materials::name(p.interior) != "?" && p.interior != 0);
            // One fixture material per glTF material: the partition is preserved.
            let mut ids: Vec<MaterialId> = p.materials.iter().map(|m| m.1).collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), p.materials.len());
        }
        assert_eq!(LitScene::from_name("W-LIT"), None);
        assert_eq!(LitScene::from_name("W-TG"), None);
    }

    #[test]
    fn the_fetch_script_lists_the_same_pins() {
        let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/m1/fetch-w-lit.sh");
        let text = std::fs::read_to_string(script).unwrap();
        let block = text.split_once("PINS=\"\n").unwrap().1.split_once("\n\"\n").unwrap().0;
        let rows: Vec<&str> = block.lines().collect();
        let mut want = Vec::new();
        for s in LitScene::ALL {
            let p = s.spec();
            for f in [p.gltf, p.bin] {
                want.push(format!("{} {} {} {} {}", p.asset, f.name, f.url, f.bytes, f.sha256));
            }
        }
        assert_eq!(rows, want);
        assert!(text.contains(&format!("PH={PH}\n")));
    }

    #[test]
    fn verify_checks_size_then_hash() {
        let f = AssetFile {
            name: "abc",
            url: "x/abc",
            bytes: 3,
            sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
        };
        assert_eq!(verify(&f, b"abc"), Ok(()));
        assert_eq!(verify(&f, b"abcd"), Err(LitError::Size("abc", 3, 4)));
        assert!(matches!(verify(&f, b"abd"), Err(LitError::Hash("abc", _, _))));
    }

    #[test]
    fn a_missing_directory_or_file_is_an_error() {
        let dir = data("does-not-exist");
        for s in LitScene::ALL {
            assert!(matches!(LitFixture::load(s, &dir), Err(LitError::Io(..))));
        }
        // A wrong file under the pinned name fails the size check before anything is parsed.
        let tmp = std::env::temp_dir().join(format!("vx-fixtures-lit-{}", std::process::id()));
        let d = tmp.join(FORT.asset);
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join(FORT.gltf.name), b"{}").unwrap();
        let e = LitFixture::load(LitScene::Fort, &tmp).unwrap_err();
        std::fs::remove_dir_all(&tmp).unwrap();
        assert_eq!(e, LitError::Size(FORT.gltf.name, FORT.gltf.bytes, 2));
    }

    #[test]
    fn material_names_and_buffer_are_checked() {
        let text = std::fs::read(data("cube.gltf")).unwrap();
        let bin = std::fs::read(data("cube.bin")).unwrap();
        let ok: &[(&str, MaterialId)] = &[("side", 1), ("cap", 2)];
        assert!(read_mesh(&text, &bin, "cube.bin", ok).is_ok());
        assert_eq!(
            read_mesh(&text, &bin, "other.bin", ok).unwrap_err(),
            LitError::BufferUri("cube.bin".into())
        );
        let swapped: &[(&str, MaterialId)] = &[("cap", 1), ("side", 2)];
        assert_eq!(
            read_mesh(&text, &bin, "cube.bin", swapped).unwrap_err(),
            LitError::MaterialName(0, Some("side".into()))
        );
        let short: &[(&str, MaterialId)] = &[("side", 1)];
        assert_eq!(
            read_mesh(&text, &bin, "cube.bin", short).unwrap_err(),
            LitError::MaterialName(1, Some("cap".into()))
        );
        let long: &[(&str, MaterialId)] = &[("side", 1), ("cap", 2), ("x", 3)];
        assert_eq!(read_mesh(&text, &bin, "cube.bin", long).unwrap_err(), LitError::MaterialName(2, None));
        assert_eq!(read_mesh(&[0xff], &bin, "cube.bin", ok).unwrap_err(), LitError::NotUtf8);
        // A triangle without a material (quad_u8 has none) is refused by the voxeliser.
        let text = std::fs::read(data("quad_u8.gltf")).unwrap();
        let bin = std::fs::read(data("quad_u8.bin")).unwrap();
        let mesh = read_mesh(&text, &bin, "quad_u8.bin", &[]).unwrap();
        assert_eq!(
            LitFixture::from_mesh(&mesh, &[], 1).unwrap_err(),
            LitError::Vox(VoxError::UnmappedMaterial(None))
        );
    }

    #[test]
    fn build_options_reach_the_voxeliser() {
        let text = std::fs::read(data("cube.gltf")).unwrap();
        let bin = std::fs::read(data("cube.bin")).unwrap();
        let mats: &[(&str, MaterialId)] = &[("side", 1), ("cap", 2)];
        let mesh = read_mesh(&text, &bin, "cube.bin", mats).unwrap();
        let a = LitFixture::from_mesh(&mesh, mats, 3).unwrap();
        let b = LitFixture::from_mesh_with(&mesh, mats, 3, BuildOptions::default()).unwrap();
        assert_eq!((a.placement_offset(), b.placement_offset()), ([0.0; 3], [0.0; 3]));
        assert_eq!(a.voxels().placement(), b.voxels().placement());
        assert_eq!(a.voxels().occupied_voxels(), b.voxels().occupied_voxels());
        let half = BuildOptions { offset: [0.5; 3], ..BuildOptions::default() };
        let c = LitFixture::from_mesh_with(&mesh, mats, 3, half).unwrap();
        assert_eq!(c.placement_offset(), [0.5; 3]);
        assert_eq!(c.voxels().placement().shift, a.voxels().placement().shift.map(|x| x - 0.5));
        let tight = BuildOptions { budget: 1000, ..BuildOptions::default() };
        assert!(matches!(
            LitFixture::from_mesh_with(&mesh, mats, 3, tight),
            Err(LitError::Vox(VoxError::OverBudget { budget: 1000, .. }))
        ));
    }
}
