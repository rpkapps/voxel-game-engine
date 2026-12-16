//! Views and ray generators: the fixtures' four views (vx-fixtures), generic "box views" for
//! sub-boxes and synthetic worlds, the gate 2 view generator (1024 × 1024 = 2^20 rays, 90° × 90°)
//! and the B-AADF-1 generator (960 × 544 at the view's own field of view).

use vx_bench::json::{Json, ObjBuilder};
use vx_core::{IVec3, Vec3};
use vx_raycast::{PinholeCamera, Ray};
use vx_voxel::{Extent, VoxelGridView, material_via_view};

/// One camera view (the harness's copy of `vx_fixtures::View`).
#[derive(Clone, Debug, PartialEq)]
pub struct ViewSpec {
    /// Name.
    pub name: String,
    /// Eye position in voxels (f64).
    pub eye: [f64; 3],
    /// Yaw in degrees (0 = +z, 90 = +x).
    pub yaw_deg: f64,
    /// Pitch in degrees (negative looks down).
    pub pitch_deg: f64,
    /// Vertical field of view in degrees of the 960 × 544 image.
    pub vfov_deg: f64,
}

/// Gate 2's image side: 1024 × 1024 = 2^20 rays per view.
pub const GATE2_SIDE: u32 = 1024;
/// Gate 2's field of view: 90° both ways, which contains the 960 × 544 frustum (90° horizontal).
pub const GATE2_FOV_DEG: f64 = 90.0;
/// B-AADF-1 image size.
pub const AADF_W: u32 = 960;
/// B-AADF-1 image size.
pub const AADF_H: u32 = 544;

impl ViewSpec {
    /// From a fixture view.
    pub fn from_fixture(v: &vx_fixtures::views::View) -> ViewSpec {
        ViewSpec {
            name: v.name.to_string(),
            eye: v.eye,
            yaw_deg: v.yaw_deg,
            pitch_deg: v.pitch_deg,
            vfov_deg: v.vfov_deg,
        }
    }

    /// The eye as a ray origin (cell and f32 fraction, as `Ray::from_point` splits it).
    pub fn eye_ray_origin(&self) -> (IVec3, Vec3) {
        let r = Ray::from_point(self.eye, Vec3::new(0.0, 0.0, 1.0));
        (r.cell, r.frac)
    }

    /// A pinhole camera of `width × height` with vertical field of view `vfov_deg`.
    pub fn camera(&self, width: u32, height: u32, vfov_deg: f64) -> PinholeCamera {
        let (eye_cell, eye_frac) = self.eye_ray_origin();
        PinholeCamera {
            eye_cell,
            eye_frac,
            yaw: self.yaw_deg.to_radians(),
            pitch: self.pitch_deg.to_radians(),
            vfov: vfov_deg.to_radians(),
            width,
            height,
        }
    }

    /// Gate 2's camera: 1024 × 1024 at 90° × 90°.
    pub fn gate2_camera(&self) -> PinholeCamera {
        self.camera(GATE2_SIDE, GATE2_SIDE, GATE2_FOV_DEG)
    }

    /// B-AADF-1's camera: 960 × 544 at the view's vertical field of view.
    pub fn aadf_camera(&self) -> PinholeCamera {
        self.camera(AADF_W, AADF_H, self.vfov_deg)
    }

    /// JSON description.
    pub fn to_json(&self) -> Json {
        ObjBuilder::new()
            .put("name", Json::str(self.name.clone()))
            .put("eye", Json::f64_array(&self.eye))
            .put("yaw_deg", Json::f64(self.yaw_deg))
            .put("pitch_deg", Json::f64(self.pitch_deg))
            .put("vfov_deg", Json::f64(self.vfov_deg))
            .build()
    }
}

/// The topmost non-empty voxel of column `(x, z)` inside the extent, if any.
pub fn top_voxel<V: VoxelGridView + ?Sized>(view: &V, x: i32, z: i32) -> Option<IVec3> {
    let e = view.extent();
    let (lo, hi) = (e.min_voxel().y, e.max_voxel().y);
    (lo..=hi).rev().map(|y| IVec3::new(x, y, z)).find(|&p| material_via_view(view, p) != 0)
}

/// Four generic views of an extent (for sub-boxes and synthetic worlds, which have no authored
/// views): a grazing view 68 voxels (1.7 m) above the ground at the west edge looking east, a
/// 45° down view from the top centre, an aerial view from a corner, and a level view across
/// the centre. Eyes stay inside the extent's x/z range; `y` is clamped to the top voxel.
pub fn box_views<V: VoxelGridView + ?Sized>(view: &V, vfov_deg: f64) -> Vec<ViewSpec> {
    let e: Extent = view.extent();
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let c = [(lo.x + hi.x) / 2, (lo.z + hi.z) / 2];
    let ground = |x: i32, z: i32| top_voxel(view, x, z).map_or(lo.y, |p| p.y);
    let clamp_y = |y: i32| y.clamp(lo.y, hi.y) as f64 + 0.5;
    let wx = lo.x + (hi.x - lo.x) / 16;
    let ax = lo.x + (hi.x - lo.x) / 10;
    let az = lo.z + (hi.z - lo.z) / 10;
    let mk = |name: &str, x: i32, y: f64, z: i32, yaw: f64, pitch: f64| ViewSpec {
        name: name.to_string(),
        eye: [x as f64 + 0.5, y, z as f64 + 0.5],
        yaw_deg: yaw,
        pitch_deg: pitch,
        vfov_deg,
    };
    vec![
        mk("box_grazing_1.7m", wx, clamp_y(ground(wx, c[1]) + 68), c[1], 90.0, -4.0),
        mk("box_down45", c[0], clamp_y(hi.y), c[1], 40.0, -45.0),
        mk("box_aerial", ax, clamp_y(hi.y), az, 45.0, -20.0),
        mk("box_level", c[0], clamp_y(ground(c[0], c[1]) + 40), c[1], 0.0, 0.0),
    ]
}

/// The sun direction of B-AADF-1: `normalize(0.35, 0.8, 0.25)` (aadf_vs_masks), rounded to f32
/// with `|d| <= 1` (largest component moved toward 0 by one ulp until the f64 sum of squares is
/// at most 1, as `PinholeCamera` does).
pub fn sun_dir() -> Vec3 {
    let d = [0.35f64, 0.8, 0.25];
    let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
    let mut f = d.map(|x| (x / n) as f32);
    loop {
        let n2: f64 = f.iter().map(|&x| x as f64 * x as f64).sum();
        if n2 <= 1.0 {
            return Vec3::from_array(f);
        }
        let (i, _) =
            f.iter().enumerate().fold((0, 0.0f32), |b, (i, &x)| if x.abs() > b.1 { (i, x.abs()) } else { b });
        f[i] = f32::from_bits(f[i].to_bits() - 1);
    }
}

/// The sun ray's origin for a primary hit at parameter `t`: `origin + dir·(t − 0.05)`, computed
/// in f64 (aadf_vs_masks starts the sun ray 0.05 voxel in front of the primary hit's entry
/// point).
pub fn sun_origin(primary: &Ray, t: f32) -> [f64; 3] {
    let o = [0, 1, 2].map(|a| primary.cell.to_array()[a] as f64 + primary.frac.to_array()[a] as f64);
    let d = primary.dir.to_array();
    [0, 1, 2].map(|a| o[a] + d[a] as f64 * (t as f64 - 0.05))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view() -> ViewSpec {
        // W-TG's grazing view (vx-fixtures).
        ViewSpec {
            name: "grazing_1.7m".into(),
            eye: [2048.5, 267.0, 600.5],
            yaw_deg: 0.0,
            pitch_deg: -4.0,
            vfov_deg: vx_fixtures::views::vfov_deg(),
        }
    }

    #[test]
    fn the_gate2_generator_makes_2_pow_20_rays_covering_the_960_x_544_frustum() {
        let v = view();
        let g = v.gate2_camera();
        assert_eq!((g.width, g.height), (1024, 1024));
        let rays = g.rays();
        assert_eq!(rays.len(), 1 << 20);
        // Every ray starts at the eye as Ray::from_point splits it.
        let e = Ray::from_point(v.eye, Vec3::Z);
        assert!(rays.iter().all(|r| r.cell == e.cell && r.frac == e.frac));
        assert_eq!((e.cell, e.frac), (IVec3::new(2048, 267, 600), Vec3::new(0.5, 0.0, 0.5)));
        // 90° × 90°: at yaw 0 and pitch 0 the corner pixel (0, 0) has u = v = (1 − 1/1024)·tan 45°.
        let mut level = v.clone();
        level.pitch_deg = 0.0;
        let d = level.gate2_camera().ray(0, 0).dir;
        let k = 1.0 - 1.0 / 1024.0;
        let n = (1.0f64 + 2.0 * k * k).sqrt();
        // right = (−cos yaw, 0, sin yaw) = −x at yaw 0, so the left column (u = −k) looks toward
        // +x; up = +y; fwd = +z.
        assert!((d.x as f64 - k / n).abs() < 1e-6, "{d:?}");
        assert!((d.y as f64 - k / n).abs() < 1e-6, "{d:?}");
        assert!((d.z as f64 - 1.0 / n).abs() < 1e-6, "{d:?}");
        // The 960 × 544 image's corner rays lie inside the gate 2 frustum (|tan| ≤ 1 both ways).
        let a = v.aadf_camera();
        assert_eq!((a.width, a.height), (AADF_W, AADF_H));
        let (sy, cy) = v.yaw_deg.to_radians().sin_cos();
        let (sp, cp) = v.pitch_deg.to_radians().sin_cos();
        let fwd = [sy * cp, sp, cy * cp];
        let right = [-cy, 0.0, sy];
        let up = [-sy * sp, cp, -cy * sp];
        let dot = |a: [f64; 3], b: [f32; 3]| a[0] * b[0] as f64 + a[1] * b[1] as f64 + a[2] * b[2] as f64;
        for (px, py) in [(0, 0), (AADF_W - 1, 0), (0, AADF_H - 1), (AADF_W - 1, AADF_H - 1)] {
            let d = a.ray(px, py).dir.to_array();
            let f = dot(fwd, d);
            assert!(f > 0.0);
            assert!(dot(right, d).abs() / f <= 1.0 && dot(up, d).abs() / f <= 1.0);
        }
    }

    #[test]
    fn box_views_stay_inside_the_extent_columns() {
        let w = crate::worlds::tiny_world();
        let e = w.extent();
        for v in box_views(&w, 59.0) {
            assert!(v.eye[0] >= e.min_voxel().x as f64 && v.eye[0] <= e.max_voxel().x as f64 + 1.0);
            assert!(v.eye[2] >= e.min_voxel().z as f64 && v.eye[2] <= e.max_voxel().z as f64 + 1.0);
            assert!(v.eye[1] <= e.max_voxel().y as f64 + 1.0);
        }
    }
}
