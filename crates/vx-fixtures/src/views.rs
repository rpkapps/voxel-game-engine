//! Camera views of the fixtures, as data.
//!
//! # Convention (the prototypes')
//!
//! Positions are in voxels (world coordinates, 1 voxel = 2.5 cm, y up). Angles are degrees.
//! With `yaw` and `pitch` the camera basis is, exactly as in `trace_bench` and `aadf_vs_masks`:
//!
//! ```text
//! fwd   = ( sin(yaw) cos(pitch),  sin(pitch),  cos(yaw) cos(pitch))   // yaw 0 looks along +z,
//! right = ( cos(yaw),             0,          -sin(yaw))              // yaw 90 along +x
//! up    = (-sin(yaw) sin(pitch),  cos(pitch), -cos(yaw) sin(pitch))
//! ```
//!
//! Pixel `(px, py)` of a `width × height` image gets the direction
//! `fwd + right u + up v` with `u = ((px + 0.5) / width * 2 - 1) tan(hfov / 2)` and
//! `v = (1 - (py + 0.5) / height * 2) tan(hfov / 2) height / width`, normalised. Note that `right`
//! is `fwd × up` reversed (the prototypes' image is mirrored relative to a right-handed camera);
//! it is kept so that rays equal the prototypes' rays.
//!
//! All views use the prototypes' 960 × 544 image with a 90° horizontal field of view, so
//! `vfov = 2 atan(tan(45°) 544 / 960) = 59.0776°`.
//!
//! # Eye height
//!
//! * W-TG, W-RUB-M1 and W-TG-L (the prototypes' rule): `eye = (x + 0.5, min(ground + above,
//!   WY - 1), z + 0.5)`, where `ground` is the topmost non-empty voxel of column `(x, z)` (grass
//!   blades and debris count, `TgGen::ground_at`) and `WY` the extent height. "1.7 m" views use
//!   `above = 68` voxels (1.675 m above the top face of the ground voxel). The "25 m" aerial views
//!   are clamped to `y = WY - 1`: 511 in W-TG and W-RUB-M1, as in the prototypes, which puts the
//!   eye 332 voxels (8.3 m) and 299 voxels (7.5 m) above the top of the ground voxel; 1023 in
//!   W-TG-L (21.1 m).
//! * W-CITY (chosen here): `eye.y = surface + 68`, where `surface` is the walking surface (one above
//!   the topmost ground voxel, blades excluded, `CityGen::surface`), i.e. exactly 1.7 m above it.

use crate::city::{BUILDING_OFFSET, CELL, CityGen};
use crate::tg::TgGen;

/// Image width of the prototypes' views.
pub const WIDTH: u32 = 960;
/// Image height of the prototypes' views.
pub const HEIGHT: u32 = 544;
/// Horizontal field of view of the prototypes' views, degrees.
pub const HFOV_DEG: f64 = 90.0;

/// The vertical field of view in degrees, `2 atan(tan(hfov / 2) height / width)` with
/// `tan(45°) = 1` (computed with `vx_core::dmath`).
pub fn vfov_deg() -> f64 {
    2.0 * vx_core::dmath::atan(HEIGHT as f64 / WIDTH as f64).to_degrees()
}

/// One camera view.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// Name (the prototype's, where it has one).
    pub name: &'static str,
    /// Eye position in voxels.
    pub eye: [f64; 3],
    /// Yaw in degrees (0 = +z, 90 = +x).
    pub yaw_deg: f64,
    /// Pitch in degrees (negative looks down).
    pub pitch_deg: f64,
    /// Vertical field of view in degrees.
    pub vfov_deg: f64,
    /// Horizontal field of view in degrees.
    pub hfov_deg: f64,
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
}

/// A prototype view: `(name, [x, z], above, yaw, pitch)`.
type ProtoView = (&'static str, [i32; 2], i32, f64, f64);

/// `trace_bench`'s four views (on its world W0 = W-TG).
pub const TRACE_BENCH_VIEWS: [ProtoView; 4] = [
    ("grazing_1.7m", [2048, 600], 68, 0.0, -4.0),
    ("down45_3m", [1500, 1500], 120, 40.0, -45.0),
    ("aerial_25m", [400, 400], 1000, 45.0, -20.0),
    ("rubble_1.7m", [1624, 900], 68, 0.0, -8.0),
];

/// `aadf_vs_masks`' four views (on its world W1 = W-RUB-M1; site = the pile centre).
pub const AADF_VS_MASKS_VIEWS: [ProtoView; 4] = [
    ("site_grazing_20m", [2900, 2100], 68, 0.0, -4.0),
    ("site_aerial_25m", [2200, 2200], 1000, 45.0, -30.0),
    ("near_site_look_away", [2900, 3400], 68, 0.0, -4.0),
    ("far_from_site", [600, 3600], 68, 90.0, -4.0),
];

fn view(name: &'static str, eye: [f64; 3], yaw_deg: f64, pitch_deg: f64) -> View {
    View {
        name,
        eye,
        yaw_deg,
        pitch_deg,
        vfov_deg: vfov_deg(),
        hfov_deg: HFOV_DEG,
        width: WIDTH,
        height: HEIGHT,
    }
}

/// The prototype views placed on a W-TG-family world (prototype eye rule).
pub fn tg_views(g: &TgGen, protos: &[ProtoView]) -> Vec<View> {
    protos
        .iter()
        .map(|&(name, [x, z], above, yaw, pitch)| {
            let y = (g.ground_at(x, z) + above).min(g.wy - 1);
            view(name, [x as f64 + 0.5, y as f64, z as f64 + 0.5], yaw, pitch)
        })
        .collect()
}

/// The four W-CITY views (chosen here; see the README).
///
/// 1. `street_1.7m`: on the sidewalk at the north-east corner of the crossing at (3840, 3840),
///    1.7 m eye height, looking south-west across the crossing (yaw 225°, pitch 0°).
/// 2. `aerial_23m`: above the crossing at (1280, 1280), 23.4 m above the road (y = 1000), looking
///    north-east over the grid (yaw 45°, pitch −30°).
/// 3. `long_street_1.7m`: on the centre line of the street z = 5120 at the west edge, 1.7 m,
///    looking east along the whole 256 m street (yaw 90°, pitch −2°).
/// 4. `window_1.7m`: in the yard 2 m in front of building (3, 3), 1.7 m, looking north (+z)
///    through the centre of its first ground-floor window (local x 72..120, sill 0.9 m above the
///    storey floor); the window in the opposite wall and those of the buildings behind lie on the
///    same line (pitch 0°).
pub fn city_views(g: &CityGen) -> Vec<View> {
    let eye = |x: i32, z: i32| [x as f64 + 0.5, (g.surface(x, z) + 68) as f64, z as f64 + 0.5];
    let b = 3 * CELL + BUILDING_OFFSET; // building (3, 3) foundation corner, x and z
    let (wx, wz) = (b + 96, b + 32 - 80); // window centre column; 80 voxels in front of the wall
    vec![
        view("street_1.7m", eye(3 * CELL + 200, 3 * CELL + 200), 225.0, 0.0),
        view("aerial_23m", [CELL as f64 + 0.5, 1000.0, CELL as f64 + 0.5], 45.0, -30.0),
        view("long_street_1.7m", eye(32, 4 * CELL), 90.0, -2.0),
        view("window_1.7m", eye(wx, wz), 0.0, 0.0),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::building;
    use crate::city::{BUILDING_BASE_Y, Zone};

    #[test]
    fn tg_eyes_follow_the_prototype_rule_on_the_verbatim_prototype() {
        // Review check: the eye heights from the verbatim copy of `build_grid`'s columns
        // (`tg::tests::ProtoRegion`, independent of `TgGen`), with the prototypes' `ground_at`
        // (topmost non-empty voxel below WY) and eye rule `min(ground + above, WY - 1)`.
        use crate::tg::tests::ProtoRegion;
        for (wy, pile, protos) in [
            (512usize, false, TRACE_BENCH_VIEWS),
            (512, true, AADF_VS_MASKS_VIEWS),
            (1024, false, TRACE_BENCH_VIEWS),
        ] {
            let g = TgGen { wy: wy as i32, pile, seed: 0 };
            let views = tg_views(&g, &protos);
            for (v, &(name, [x, z], above, yaw, pitch)) in views.iter().zip(&protos) {
                let r = ProtoRegion::new(x as usize, z as usize, 1, 1, wy, pile);
                let ground =
                    (0..wy).rev().find(|&y| r.occupied(x as usize, y, z as usize)).unwrap_or(0) as i32;
                let eye_y = (ground + above).min(wy as i32 - 1);
                assert_eq!(v.name, name);
                assert_eq!(
                    v.eye,
                    [x as f64 + 0.5, eye_y as f64, z as f64 + 0.5],
                    "{name} wy {wy} pile {pile}"
                );
                assert_eq!(
                    (v.yaw_deg, v.pitch_deg, v.width, v.height, v.hfov_deg),
                    (yaw, pitch, 960, 544, 90.0)
                );
            }
        }
    }

    #[test]
    fn vfov() {
        assert!((vfov_deg() - 59.077_564_519_116_19).abs() < 1e-9, "{}", vfov_deg());
    }

    #[test]
    fn city_views_are_where_the_docs_say() {
        let g = CityGen { seed: 0 };
        let v = city_views(&g);
        assert_eq!(v.len(), 4);
        // Street view: on a sidewalk, 1.7 m above it.
        assert_eq!(g.zone(4040, 4040), Zone::Sidewalk);
        assert_eq!(v[0].eye, [4040.5, 70.0 + 68.0, 4040.5]);
        // Long street: on the road, centre line z = 5120.
        assert_eq!(g.zone(32, 5120), Zone::Road);
        assert_eq!(v[2].eye, [32.5, 64.0 + 68.0, 5120.5]);
        // Window view: in a yard; the eye ray at pitch 0 passes the window opening of both walls.
        let [x, y, z] = v[3].eye;
        assert_eq!(g.zone(x as i32, z as i32), Zone::Yard);
        let (lx, ly) = (x as i32 - (3 * CELL + BUILDING_OFFSET), y as i32 - BUILDING_BASE_Y);
        for lz in 0..512 {
            assert!(!building::solid(lx, ly, lz), "line of sight blocked at local z {lz}");
        }
        assert!((8 + 36..8 + 84).contains(&ly), "eye between sill and lintel of the ground floor");
        assert!(building::solid(lx, 8 + 36 - 1, 35) && building::solid(lx, 8 + 84, 35), "sill and lintel");
        assert!(building::solid(lx - 30, ly, 35), "wall beside the window");
        for view in &v {
            assert!(view.eye[1] < 1024.0 && view.eye[1] > 64.0);
        }
    }
}
