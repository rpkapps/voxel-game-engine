//! The preview's worlds and views: the vx-fixtures worlds with their views, the W-LIT scenes with
//! the stage C harness's generic box views plus two preview-only overviews, and a small
//! synthetic floor-and-box world (the tests' world).

use crate::render::CameraSpec;
use vx_core::IVec3;
use vx_fixtures::lit::{LitFixture, LitScene};
use vx_fixtures::materials as mat;
use vx_fixtures::{Fixture, FixtureId};
use vx_jobs::JobSystem;
use vx_voxel::{Extent, MaterialId, VoxelGridView, VoxelWorld, material_via_view};

/// A `--world` argument.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldArg {
    /// A generated fixture (W-TG, W-RUB-M1, W-CITY; W-TG-L is refused).
    Fixture(FixtureId),
    /// A W-LIT scene (assets from `VX_W_LIT_DIR`).
    Lit(LitScene),
    /// The synthetic floor-and-box world ([`floor_box_world`]).
    FloorBox,
}

impl WorldArg {
    /// Parses a fixture name, a W-LIT scene name or `synthetic:floor-box`. W-TG-L is refused:
    /// its LOD 0 world peaks at 6.6 GB and took 34 min to build (vx-fixtures `fixture_stats`).
    pub fn parse(s: &str) -> Result<WorldArg, String> {
        const W_TG_L_REFUSED: &str = "W-TG-L is not previewed (6.6 GB peak, 34 min to build)";
        if s == "synthetic:floor-box" {
            return Ok(WorldArg::FloorBox);
        }
        if let Some(scene) = LitScene::from_name(s) {
            return Ok(WorldArg::Lit(scene));
        }
        match FixtureId::from_name(s) {
            Some(FixtureId::WTgL) => Err(W_TG_L_REFUSED.into()),
            Some(id) => Ok(WorldArg::Fixture(id)),
            None => Err(format!("unknown world {s:?}")),
        }
    }

    /// The world's name for files and records.
    pub fn name(&self) -> &'static str {
        match self {
            WorldArg::Fixture(id) => id.name(),
            WorldArg::Lit(scene) => scene.name(),
            WorldArg::FloorBox => "synthetic-floor-box",
        }
    }
}

/// One view to render.
#[derive(Clone, Debug, PartialEq)]
pub struct PreviewView {
    /// Name (the fixture's view name where it has one).
    pub name: String,
    /// Where the view comes from.
    pub source: &'static str,
    /// The camera.
    pub cam: CameraSpec,
}

/// A built world with its views.
#[derive(Debug)]
pub struct Scene {
    /// The world.
    pub world: VoxelWorld,
    /// The fixture seed, for generated fixtures.
    pub seed: Option<u64>,
    /// Its views.
    pub views: Vec<PreviewView>,
}

/// Source label of the vx-fixtures views.
pub const SRC_FIXTURE: &str = "vx-fixtures (Fixture::views)";
/// Source label of the box views.
pub const SRC_BOX: &str = "stage C harness box view \
    (examples/m1_stage_c/views.rs box_views, B-0011)";
/// Source label of the overviews.
pub const SRC_OVERVIEW: &str = "preview-only overview from outside the extent \
    (scenes::overview_views)";
/// Source label of the floor-and-box world's view.
pub const SRC_SYNTHETIC: &str = "preview test view (scenes::floor_box_view)";

/// Builds the world of `arg` (fixtures on `jobs`) with its views.
pub fn build(arg: WorldArg, jobs: &JobSystem) -> Result<Scene, String> {
    let vfov = vx_fixtures::views::vfov_deg();
    match arg {
        WorldArg::Fixture(id) => {
            let f = Fixture::canonical(id);
            let world = f.build(jobs).map_err(|e| format!("{}: {e}", id.name()))?;
            let views = f
                .views()
                .iter()
                .map(|v| PreviewView {
                    name: v.name.to_string(),
                    source: SRC_FIXTURE,
                    cam: CameraSpec {
                        eye: v.eye,
                        yaw_deg: v.yaw_deg,
                        pitch_deg: v.pitch_deg,
                        vfov_deg: v.vfov_deg,
                    },
                })
                .collect();
            Ok(Scene { world, seed: Some(f.seed), views })
        }
        WorldArg::Lit(scene) => {
            let f = LitFixture::load_from_env(scene).map_err(|e| format!("{scene}: {e}"))?;
            let world = f.build(jobs).map_err(|e| format!("{scene}: {e}"))?;
            let mut views = box_views(&world, vfov);
            views.extend(overview_views(&world.extent(), vfov));
            Ok(Scene { world, seed: None, views })
        }
        WorldArg::FloorBox => {
            let world = floor_box_world();
            let cam = floor_box_view();
            let main = PreviewView { name: "floor_box".into(), source: SRC_SYNTHETIC, cam };
            let mut views = vec![main];
            views.extend(overview_views(&world.extent(), vfov));
            Ok(Scene { world, seed: None, views })
        }
    }
}

/// The topmost non-empty voxel of column `(x, z)` inside the extent, if any.
fn top_voxel<V: VoxelGridView + ?Sized>(view: &V, x: i32, z: i32) -> Option<IVec3> {
    let e = view.extent();
    let (lo, hi) = (e.min_voxel().y, e.max_voxel().y);
    (lo..=hi).rev().map(|y| IVec3::new(x, y, z)).find(|&p| material_via_view(view, p) != 0)
}

/// The stage C harness's four generic views of an extent (a port of `box_views` in
/// `examples/m1_stage_c/views.rs`, the views of the W-LIT records in B-0011): a grazing view 68
/// voxels (1.7 m) above the ground at the west edge looking +x, a 45° down view from the top
/// centre, an aerial view from near a corner, and a level view across the centre. Eyes stay
/// inside the extent's x/z range; `y` is clamped to the extent.
pub fn box_views<V: VoxelGridView + ?Sized>(view: &V, vfov_deg: f64) -> Vec<PreviewView> {
    let e: Extent = view.extent();
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let c = [(lo.x + hi.x) / 2, (lo.z + hi.z) / 2];
    let ground = |x: i32, z: i32| top_voxel(view, x, z).map_or(lo.y, |p| p.y);
    let clamp_y = |y: i32| y.clamp(lo.y, hi.y) as f64 + 0.5;
    let wx = lo.x + (hi.x - lo.x) / 16;
    let ax = lo.x + (hi.x - lo.x) / 10;
    let az = lo.z + (hi.z - lo.z) / 10;
    let mk = |name: &str, x: i32, y: f64, z: i32, yaw: f64, pitch: f64| PreviewView {
        name: name.to_string(),
        source: SRC_BOX,
        cam: CameraSpec {
            eye: [x as f64 + 0.5, y, z as f64 + 0.5],
            yaw_deg: yaw,
            pitch_deg: pitch,
            vfov_deg,
        },
    };
    vec![
        mk("box_grazing_1.7m", wx, clamp_y(ground(wx, c[1]) + 68), c[1], 90.0, -4.0),
        mk("box_down45", c[0], clamp_y(hi.y), c[1], 40.0, -45.0),
        mk("box_aerial", ax, clamp_y(hi.y), az, 45.0, -20.0),
        mk("box_level", c[0], clamp_y(ground(c[0], c[1]) + 40), c[1], 0.0, 0.0),
    ]
}

/// Two preview-only views of the whole extent from outside it, looking at its centre with
/// pitch −25°: `overview_yaw45` from the −x −z side (yaw 45°) and `overview_yaw225` from the +x +z
/// side (yaw 225°). The eye is `centre − fwd · d` with `d = r / sin(vfov / 2)`, `r` half the
/// extent's diagonal, so the extent's bounding sphere fits the vertical field of view.
pub fn overview_views(e: &Extent, vfov_deg: f64) -> Vec<PreviewView> {
    use vx_core::dmath::f64 as dm;
    let (lo, hi) = (e.min_voxel().to_array(), e.max_voxel().to_array());
    let centre = [0, 1, 2].map(|a| (lo[a] as f64 + hi[a] as f64 + 1.0) * 0.5);
    let size = [0, 1, 2].map(|a| (hi[a] - lo[a] + 1) as f64);
    let r = 0.5 * (size[0] * size[0] + size[1] * size[1] + size[2] * size[2]).sqrt();
    let d = r / dm::sin(vfov_deg.to_radians() * 0.5);
    let pitch = -25.0f64;
    [("overview_yaw45", 45.0f64), ("overview_yaw225", 225.0)]
        .into_iter()
        .map(|(name, yaw)| {
            let (sy, cy) = dm::sin_cos(yaw.to_radians());
            let (sp, cp) = dm::sin_cos(pitch.to_radians());
            let fwd = [sy * cp, sp, cy * cp];
            PreviewView {
                name: name.to_string(),
                source: SRC_OVERVIEW,
                cam: CameraSpec {
                    eye: [0, 1, 2].map(|a| centre[a] - fwd[a] * d),
                    yaw_deg: yaw,
                    pitch_deg: pitch,
                    vfov_deg,
                },
            }
        })
        .collect()
}

/// The floor-and-box world's floor: voxels with `y < FLOOR_TOP` (concrete).
pub const FLOOR_TOP: i32 = 8;
/// Its box: voxels in `[BOX_LO, BOX_HI)` per axis (brick).
pub const BOX_LO: [i32; 3] = [56, 8, 56];
/// Its box's exclusive upper corner.
pub const BOX_HI: [i32; 3] = [72, 24, 72];

/// The floor-and-box world's material at `p`.
pub fn floor_box_material(p: IVec3) -> MaterialId {
    let in_box = (0..3).all(|a| (BOX_LO[a]..BOX_HI[a]).contains(&p.to_array()[a]));
    if in_box {
        mat::BRICK
    } else if p.y < FLOOR_TOP {
        mat::CONCRETE
    } else {
        0
    }
}

/// A 2 × 1 × 2-chunk world (voxels 0..128 × 0..64 × 0..128): a concrete floor 8 voxels thick and
/// a 16³ brick box standing on it at (56..72, 8..24, 56..72). Built with `VoxelWorld::build`, as
/// vx-raycast's own tests build their worlds.
pub fn floor_box_world() -> VoxelWorld {
    let extent = Extent::from_chunks(IVec3::ZERO, [2, 1, 2]).expect("valid extent");
    VoxelWorld::build(extent, &floor_box_material).expect("the floor-and-box world builds")
}

/// The floor-and-box world's view: from (64.5, 40.5, 4.5) looking +z (yaw 0), 22° down (at the
/// box's centre), 60° vertical field of view. The box is in the centre, the floor below, and the
/// rows above pitch 0 (the top 8°) see the sky.
pub fn floor_box_view() -> CameraSpec {
    CameraSpec { eye: [64.5, 40.5, 4.5], yaw_deg: 0.0, pitch_deg: -22.0, vfov_deg: 60.0 }
}
