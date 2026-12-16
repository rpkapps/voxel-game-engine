//! The debug preview's renderer: a DEBUG LOOK, deliberately simple. It is not the engine's
//! renderer (the GPU path, M3) and not its look (ADR 0023, M3 to M5).
//!
//! Per pixel, `ss × ss` primary rays: the [`PinholeCamera`] of a `ss·W × ss·H` image, so sample
//! `(sx, sy)` of pixel `(px, py)` is camera pixel `(ss·px + sx, ss·py + sy)` (an ordered grid at
//! the sub-pixel centres). Rays are cast in mode A ([`MODE`]) up to `t_max = +∞`. A hit is shaded
//! with:
//!
//! * **albedo**: one flat debug colour per `MaterialId` ([`PALETTE`]);
//! * **normal**: the outward normal of the entry face (`face = 2a + (step[a] < 0)`: an even face
//!   was entered moving +a, so its normal is −a; an odd face has normal +a);
//! * **sun**: Lambert `n·L` times a hard shadow: one shadow ray toward the sun ([`shadow_ray`]),
//!   cast only when `n·L > 0`;
//! * **ambient**: hemispherical by normal: sky ambient on up faces, ground bounce on down faces,
//!   their mean on side faces;
//! * **haze**: a mild blend toward the horizon colour with distance.
//!
//! A miss gets a sky gradient by the ray's elevation. There is no tone curve: a hit whose colour
//! exceeds 1 in some channel is scaled down so that its largest channel is 1, which keeps its hue
//! ([`fit_to_display`]; counted as `clipped_samples`). With the default sun only FLOWER's sunlit
//! faces exceed 1 (tested). Samples are averaged in linear RGB and encoded as 8-bit sRGB. Not
//! here, and not to be judged here: ambient occlusion, global illumination, smooth (non-blocky)
//! surfaces, textures, per-voxel colour variation, tone mapping and every art-direction item.
//! They come with the GPU renderer and lighting (M3 to M5).
//!
//! Correctness (AGENTS.md rule 3): on the pixels with `(px + py) % check_every == 0`, every
//! primary and shadow ray is also cast in mode V ([`REFERENCE`], the canonical sequence of ADR 0020
//! §11) and the two results are compared (voxel, face and the bits of `t`); [`Stats`] counts the
//! checks and the mismatches. A mismatch is a traversal bug: it is reported, never hidden.

use vx_core::dmath::f64 as dm;
use vx_core::{IVec3, Vec3};
use vx_fixtures::materials as mat;
use vx_jobs::{Chunking, JobSystem};
use vx_raycast::{FACE_NONE, FRAC_MAX, GUARD, Mode, PinholeCamera, Ray};
use vx_raycast::{Tracer, VoxelGridView, VoxelHit};
use vx_voxel::{MaterialId, material_via_view};

/// The mode that renders the image.
pub const MODE: Mode = Mode::A;
/// The canonical mode the cross-check compares [`MODE`] with.
pub const REFERENCE: Mode = Mode::V;
/// Metres per voxel.
pub const VOXEL_M: f64 = 0.025;
/// Mismatch examples kept per image.
pub const MAX_EXAMPLES: usize = 8;

/// The debug palette: an sRGB colour per provisional material id.
// STUB: the material ids are provisional (`vx_fixtures::materials`) until the vx-material
// schema (ADR 0025); this palette is a debug look keyed on them, not material data.
pub const PALETTE: [(MaterialId, [u8; 3]); 17] = [
    (mat::STONE_A, [0x8a, 0x84, 0x78]),
    (mat::STONE_B, [0x76, 0x72, 0x6b]),
    (mat::STONE_C, [0x9c, 0x93, 0x86]),
    (mat::DIRT, [0x7a, 0x5a, 0x3c]),
    (mat::TURF, [0x5c, 0x86, 0x38]),
    (mat::PEBBLE, [0x90, 0x8b, 0x82]),
    (mat::GRASS_A, [0x6c, 0x9e, 0x40]),
    (mat::GRASS_B, [0x86, 0xae, 0x4c]),
    (mat::FLOWER, [0xe6, 0xd0, 0x4a]),
    (mat::BRICK, [0xa4, 0x52, 0x3a]),
    (mat::MORTAR, [0xc8, 0xc1, 0xb3]),
    (mat::CONCRETE, [0xa8, 0xa6, 0xa1]),
    (mat::WOOD, [0x8b, 0x62, 0x38]),
    (mat::GLASS, [0x9e, 0xc5, 0xd5]),
    (mat::PAVING, [0x6d, 0x6a, 0x66]),
    (mat::STEEL, [0x7c, 0x84, 0x8f]),
    (mat::PLASTER, [0xd6, 0xcd, 0xbd]),
];
/// The colour of a material the palette does not know (magenta, counted in [`Stats`]).
pub const UNKNOWN_SRGB: [u8; 3] = [0xff, 0x00, 0xff];

// Debug lighting constants (linear RGB; chosen by eye for legibility, not physically derived).
// The tests restate them as literals (`tests.rs`, `ref_hit`, `ref_sky`): change both together.
/// Sun radiance scale: low enough that, with the default sun, every palette colour but FLOWER's
/// stays at or below 1 on every face (PLASTER's sunlit −x faces reach 0.98 in red).
const SUN_RADIANCE: [f64; 3] = [1.80, 1.70, 1.53];
/// Ambient light on faces with normal +y (sky).
const SKY_AMBIENT: [f64; 3] = [0.26, 0.31, 0.40];
/// Ambient light on faces with normal −y (ground bounce).
const GROUND_AMBIENT: [f64; 3] = [0.11, 0.10, 0.08];
/// Sky colour straight up.
const ZENITH: [f64; 3] = [0.16, 0.31, 0.66];
/// Sky colour at the horizon (also the haze colour).
const HORIZON: [f64; 3] = [0.60, 0.68, 0.78];
/// Colour of misses below the horizon (rays that leave the world downward or sideways).
const BELOW_HORIZON: [f64; 3] = [0.25, 0.25, 0.27];
/// Haze: fraction `HAZE_MAX · (1 − exp(−d / HAZE_DISTANCE_M))` of the horizon colour at `d` metres.
const HAZE_DISTANCE_M: f64 = 500.0;
/// Haze: the largest fraction.
const HAZE_MAX: f64 = 0.85;

/// The sun, as the direction toward it: azimuth in degrees with the yaw convention (0 = +z,
/// 90 = +x) and elevation above the horizon in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sun {
    /// Azimuth, degrees (0 = +z, 90 = +x).
    pub azimuth_deg: f64,
    /// Elevation above the horizon, degrees.
    pub elevation_deg: f64,
}

impl Sun {
    /// The preview's sun, chosen here (the fixture views carry none): azimuth 240°, elevation
    /// 35°. For a view at yaw 0 (looking +z, image right = −x) it stands behind the camera and to
    /// the right, so shadows fall forward and to the left, about 1.4 times as long as the
    /// occluder is high.
    pub const DEFAULT: Sun = Sun { azimuth_deg: 240.0, elevation_deg: 35.0 };

    /// The unit direction toward the sun, `(sin az cos el, sin el, cos az cos el)`, in f64 with
    /// `vx_core::dmath` (bit-identical on every IEEE platform).
    pub fn dir_f64(&self) -> [f64; 3] {
        let (sa, ca) = dm::sin_cos(self.azimuth_deg.to_radians());
        let (se, ce) = dm::sin_cos(self.elevation_deg.to_radians());
        [sa * ce, se, ca * ce]
    }

    /// [`Sun::dir_f64`] rounded to f32: the direction of every shadow ray and of the Lambert term
    /// (each component has `|d| ≤ 1`, so the ray is valid).
    pub fn dir(&self) -> Vec3 {
        let d = self.dir_f64();
        Vec3::new(d[0] as f32, d[1] as f32, d[2] as f32)
    }
}

/// A camera as the fixture views give it (vx-fixtures `View`): eye in voxels, yaw (0 = +z,
/// 90 = +x), pitch (negative looks down), vertical field of view, all in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CameraSpec {
    /// Eye position in voxels.
    pub eye: [f64; 3],
    /// Yaw, degrees.
    pub yaw_deg: f64,
    /// Pitch, degrees.
    pub pitch_deg: f64,
    /// Vertical field of view, degrees.
    pub vfov_deg: f64,
}

impl CameraSpec {
    /// `vx_raycast::PinholeCamera` for a `width × height` image: right-handed, y up, pixel (0, 0)
    /// top left, image right = `fwd × up` (−x at yaw 0). The eye is split as `Ray::from_point`
    /// splits it.
    pub fn camera(&self, width: u32, height: u32) -> PinholeCamera {
        let r = Ray::from_point(self.eye, Vec3::Z);
        PinholeCamera {
            eye_cell: r.cell,
            eye_frac: r.frac,
            yaw: self.yaw_deg.to_radians(),
            pitch: self.pitch_deg.to_radians(),
            vfov: self.vfov_deg.to_radians(),
            width,
            height,
        }
    }

    /// The horizontal field of view of a `width × height` image, degrees.
    pub fn hfov_deg(&self, width: u32, height: u32) -> f64 {
        let t = dm::tan(self.vfov_deg.to_radians() * 0.5) * width as f64 / height as f64;
        2.0 * dm::atan(t).to_degrees()
    }
}

/// Render settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    /// Image width in pixels.
    pub width: u32,
    /// Image height in pixels.
    pub height: u32,
    /// Samples per pixel side (1: one ray per pixel; 2: 2 × 2 supersampling).
    pub ss: u32,
    /// Cross-check against mode V on pixels with `(px + py) % check_every == 0` (1: every pixel;
    /// 0: none).
    pub check_every: u32,
    /// The sun.
    pub sun: Sun,
    /// Keep every sample's [`SampleInfo`] in [`Frame::samples`] (tests; costs memory).
    pub keep_samples: bool,
}

/// How a sample was lit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Light {
    /// A miss: sky colour.
    Sky,
    /// The ray's query was rejected (never expected; counted as `invalid_rays`).
    Invalid,
    /// A hit in the start voxel (the eye is inside a solid voxel): no normal, ambient only.
    StartVoxel,
    /// The entry face faces away from the sun (`n·L ≤ 0`): ambient only, no shadow ray.
    FacingAway,
    /// The shadow ray reached the sky: sun plus ambient.
    Lit,
    /// The shadow ray hit a voxel: ambient only.
    Shadowed,
}

/// What one sample saw (kept only with [`Settings::keep_samples`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampleInfo {
    /// Mode A's primary hit.
    pub hit: Option<VoxelHit>,
    /// The hit voxel's material (0 for a miss).
    pub material: MaterialId,
    /// How it was lit.
    pub light: Light,
    /// The shadow ray's hit, when one was cast and hit.
    pub occluder: Option<VoxelHit>,
    /// The sample's linear RGB colour.
    pub rgb: [f64; 3],
}

/// A primary or a shadow ray.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RayKind {
    /// A camera ray.
    Primary,
    /// A ray from a hit toward the sun.
    Shadow,
}

impl RayKind {
    /// `"primary"` or `"shadow"`.
    pub fn name(self) -> &'static str {
        match self {
            RayKind::Primary => "primary",
            RayKind::Shadow => "shadow",
        }
    }
}

/// Where a ray comes from: pixel, sample index inside the pixel, kind.
#[derive(Clone, Copy, Debug)]
struct At {
    pixel: [u32; 2],
    sample: u32,
    kind: RayKind,
}

/// One mode A result that differs from mode V's on the same ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MismatchExample {
    /// The pixel.
    pub pixel: [u32; 2],
    /// The sample index inside the pixel (`sy·ss + sx`).
    pub sample: u32,
    /// Which ray.
    pub ray: RayKind,
    /// The cast ray.
    pub cast: Ray,
    /// Mode A's result.
    pub mode_a: Option<VoxelHit>,
    /// Mode V's result.
    pub mode_v: Option<VoxelHit>,
}

/// Counts of one rendered frame (integers, so their sum over rows does not depend on order).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    /// Primary rays cast (pixels × samples).
    pub primary_rays: u64,
    /// Primary hits.
    pub hits: u64,
    /// Primary misses (sky).
    pub misses: u64,
    /// Primary hits in the start voxel (`FACE_NONE`).
    pub start_voxel_hits: u64,
    /// Hits on a material the palette does not know (drawn magenta).
    pub unknown_material_hits: u64,
    /// Hits whose entry face faces away from the sun (no shadow ray).
    pub facing_away: u64,
    /// Shadow rays cast.
    pub shadow_rays: u64,
    /// Shadow rays that hit a voxel.
    pub shadowed: u64,
    /// Shadow rays that hit their own primary hit voxel (impossible by construction; must be 0).
    pub shadow_self_hits: u64,
    /// Rays whose query `cast` rejected (must be 0).
    pub invalid_rays: u64,
    /// Hits whose colour exceeded 1 in some channel and was scaled down ([`fit_to_display`]).
    pub clipped_samples: u64,
    /// Primary rays also cast in mode V.
    pub primary_checked: u64,
    /// Of those, results that differ from mode A's.
    pub primary_mismatches: u64,
    /// Shadow rays also cast in mode V.
    pub shadow_checked: u64,
    /// Of those, results that differ from mode A's.
    pub shadow_mismatches: u64,
    /// The first [`MAX_EXAMPLES`] mismatches in pixel order.
    pub examples: Vec<MismatchExample>,
}

impl Stats {
    /// Adds `o` (rows are merged in row order, so `examples` stay in pixel order).
    fn add(&mut self, o: Stats) {
        self.primary_rays += o.primary_rays;
        self.hits += o.hits;
        self.misses += o.misses;
        self.start_voxel_hits += o.start_voxel_hits;
        self.unknown_material_hits += o.unknown_material_hits;
        self.facing_away += o.facing_away;
        self.shadow_rays += o.shadow_rays;
        self.shadowed += o.shadowed;
        self.shadow_self_hits += o.shadow_self_hits;
        self.invalid_rays += o.invalid_rays;
        self.clipped_samples += o.clipped_samples;
        self.primary_checked += o.primary_checked;
        self.primary_mismatches += o.primary_mismatches;
        self.shadow_checked += o.shadow_checked;
        self.shadow_mismatches += o.shadow_mismatches;
        for e in o.examples {
            if self.examples.len() < MAX_EXAMPLES {
                self.examples.push(e);
            }
        }
    }

    /// Whether the frame shows a defect: a mismatch, a shadow self-hit or a rejected ray.
    pub fn has_defects(&self) -> bool {
        let mismatches = self.primary_mismatches + self.shadow_mismatches;
        mismatches + self.shadow_self_hits + self.invalid_rays > 0
    }
}

/// A rendered frame.
#[derive(Clone, Debug)]
pub struct Frame {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// 8-bit sRGB, row-major from the top row, RGB interleaved.
    pub rgb8: Vec<u8>,
    /// Every sample, pixel by pixel in row-major order, `ss²` per pixel (empty unless
    /// [`Settings::keep_samples`]).
    pub samples: Vec<SampleInfo>,
    /// Counts.
    pub stats: Stats,
}

/// sRGB transfer function (IEC 61966-2-1) of a linear value, clamped to [0, 1], as 8 bits.
pub fn srgb8(linear: f64) -> u8 {
    let c = if linear.is_nan() { 0.0 } else { linear.clamp(0.0, 1.0) };
    let s = if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * dm::pow(c, 1.0 / 2.4) - 0.055 };
    (s * 255.0).round().clamp(0.0, 255.0) as u8
}

/// The inverse of the sRGB transfer function for an 8-bit value.
pub fn linear_from_srgb8(v: u8) -> f64 {
    let s = v as f64 / 255.0;
    if s <= 0.040_45 { s / 12.92 } else { dm::pow((s + 0.055) / 1.055, 2.4) }
}

/// The palette in linear RGB, indexed by material id (ids without a colour are `None`).
struct Palette {
    table: Vec<Option<[f64; 3]>>,
}

impl Palette {
    fn new() -> Palette {
        let n = PALETTE.iter().map(|p| p.0 as usize).max().unwrap_or(0) + 1;
        let mut table = vec![None; n];
        for (id, c) in PALETTE {
            table[id as usize] = Some(c.map(linear_from_srgb8));
        }
        Palette { table }
    }

    fn albedo(&self, m: MaterialId) -> Option<[f64; 3]> {
        self.table.get(m as usize).copied().flatten()
    }
}

/// The outward normal of entry face `face` as (axis, sign): `face = 2a + (step[a] < 0)`, so an
/// even face (entered moving +a) has normal −a and an odd one +a. `None` for [`FACE_NONE`].
pub fn face_normal(face: u8) -> Option<(usize, i32)> {
    (face != FACE_NONE).then_some(((face / 2) as usize, if face & 1 == 1 { 1 } else { -1 }))
}

/// The shadow ray of `hit` (seen by `primary` through its entry face, whose outward normal is
/// `sign` on `axis`) toward `sun`.
///
/// It starts on the entry face, in the face's neighbour voxel `n = voxel + sign·e_axis`, the
/// voxel the primary ray came through (empty, or outside the extent). On `axis` the origin is the
/// face plane itself: `frac = 0` in `n` when `sign > 0` (the plane `voxel + 1` is `n`'s lower
/// boundary, and cells are half-open), and `frac = FRAC_MAX = 1 − 2⁻²⁴` in `n` when `sign < 0`
/// (the plane `voxel` belongs to the hit voxel itself, so the origin sits 2⁻²⁴ voxel outside it).
/// On the other two axes the origin is the primary ray's entry point (f64), clamped to the face.
/// The shadow ray is cast only when the sun is on the face's outward side (`sign·L[axis] ≥ 1e-8`,
/// so `step[axis] = sign` with no guard involved): it never moves back toward the hit voxel on
/// `axis`, so it cannot hit its own voxel (no self-shadowing, no "shadow acne"), and no epsilon
/// depends on the scale of the scene. Neighbouring voxels on the same face plane are not on its
/// path either; voxels that touch the face's edges can occlude it, which is correct for a hard
/// shadow.
pub fn shadow_ray(primary: &Ray, hit: &VoxelHit, axis: usize, sign: i32, sun: Vec3) -> Ray {
    let cell = primary.cell.to_array();
    let frac = primary.frac.to_array();
    let dir = primary.dir.to_array();
    let v = hit.voxel.to_array();
    let t = hit.t as f64;
    let mut c = v;
    let mut f = [0f32; 3];
    for k in 0..3 {
        if k == axis {
            c[k] = v[k] + sign;
            f[k] = if sign > 0 { 0.0 } else { FRAC_MAX };
        } else {
            let p = cell[k] as f64 + frac[k] as f64 + dir[k] as f64 * t;
            f[k] = ((p - v[k] as f64) as f32).clamp(0.0, FRAC_MAX);
        }
    }
    Ray::new(IVec3::from_array(c), Vec3::from_array(f), sun)
}

/// The sky colour in direction `dir` (need not be normalised): horizon to zenith by
/// `sqrt(elevation sine)` above the horizon, a quick fade to a dark grey below it.
pub fn sky(dir: [f64; 3]) -> [f64; 3] {
    let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
    let y = if len > 0.0 { dir[1] / len } else { 0.0 };
    if y >= 0.0 {
        return lerp(HORIZON, ZENITH, y.sqrt());
    }
    lerp(HORIZON, BELOW_HORIZON, (-y * 6.0).min(1.0))
}

fn lerp(a: [f64; 3], b: [f64; 3], w: f64) -> [f64; 3] {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * w)
}

/// The shaded colour of a hit: `albedo · (sun · sun_term + ambient(normal))`, then haze over
/// `dist_vox` voxels. `ny` is the normal's y component (−1, 0 or 1; 0 also when unknown).
pub fn shade_hit(albedo: [f64; 3], ny: f64, sun_term: f64, dist_vox: f64) -> [f64; 3] {
    let w = 0.5 + 0.5 * ny;
    let c = [0, 1, 2].map(|k| {
        let ambient = GROUND_AMBIENT[k] + (SKY_AMBIENT[k] - GROUND_AMBIENT[k]) * w;
        albedo[k] * (SUN_RADIANCE[k] * sun_term + ambient)
    });
    let haze = HAZE_MAX * (1.0 - dm::exp(-dist_vox * VOXEL_M / HAZE_DISTANCE_M));
    lerp(c, HORIZON, haze)
}

/// `c` scaled down so that its largest channel is 1, if it exceeds 1 (the hue, the ratio of the
/// channels, is kept), and whether it was scaled. Not a tone curve: values up to 1 are unchanged.
pub fn fit_to_display(c: [f64; 3]) -> ([f64; 3], bool) {
    let m = c[0].max(c[1]).max(c[2]);
    if m > 1.0 { (c.map(|x| x / m), true) } else { (c, false) }
}

/// Deliberate faults, for the tests only: they show that the defect counters count.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Faults {
    /// Start every shadow ray at the centre of its primary hit voxel instead of in the entry
    /// face's neighbour ([`shadow_ray`]), so that it hits its own voxel.
    pub shadow_from_hit_voxel: bool,
}

/// Everything one frame's rows share.
struct Ctx<'a, 'v, V: VoxelGridView + ?Sized> {
    tracer: &'a Tracer<'v, V>,
    cam: PinholeCamera,
    s: Settings,
    palette: Palette,
    sun: Vec3,
    faults: Faults,
}

impl<V: VoxelGridView + ?Sized> Ctx<'_, '_, V> {
    /// Casts `ray` in [`MODE`] and, if `check`, in [`REFERENCE`]; a difference is counted.
    fn cast(&self, ray: &Ray, check: bool, at: At, st: &mut Stats) -> CastOut {
        let Ok(p) = self.tracer.prepare(ray, f32::INFINITY) else {
            st.invalid_rays += 1;
            return CastOut::Invalid;
        };
        let hit = self.tracer.trace(MODE, &p).hit;
        if !check {
            return CastOut::Done(hit);
        }
        let reference = self.tracer.trace(REFERENCE, &p).hit;
        let (checked, mismatches) = match at.kind {
            RayKind::Primary => (&mut st.primary_checked, &mut st.primary_mismatches),
            RayKind::Shadow => (&mut st.shadow_checked, &mut st.shadow_mismatches),
        };
        *checked += 1;
        if reference != hit {
            *mismatches += 1;
            if st.examples.len() < MAX_EXAMPLES {
                st.examples.push(MismatchExample {
                    pixel: at.pixel,
                    sample: at.sample,
                    ray: at.kind,
                    cast: *ray,
                    mode_a: hit,
                    mode_v: reference,
                });
            }
        }
        CastOut::Done(hit)
    }

    /// One sample: the primary ray, its material and normal, the shadow ray, the colour.
    fn sample(&self, ray: &Ray, check: bool, at: At, st: &mut Stats) -> SampleInfo {
        st.primary_rays += 1;
        let dir = ray.dir.to_array().map(f64::from);
        let rgb = sky(dir);
        let none = SampleInfo { hit: None, material: 0, light: Light::Sky, occluder: None, rgb };
        let h = match self.cast(ray, check, at, st) {
            CastOut::Invalid => return SampleInfo { light: Light::Invalid, ..none },
            CastOut::Done(None) => {
                st.misses += 1;
                return none;
            }
            CastOut::Done(Some(h)) => h,
        };
        st.hits += 1;
        let material = material_via_view(self.tracer.view(), h.voxel);
        let albedo = self.palette.albedo(material).unwrap_or_else(|| {
            st.unknown_material_hits += 1;
            UNKNOWN_SRGB.map(linear_from_srgb8)
        });
        let len = (dir[0] * dir[0] + dir[1] * dir[1] + dir[2] * dir[2]).sqrt();
        let dist = h.t as f64 * len;
        let hit = Some(h);
        let Some((axis, sign)) = face_normal(h.face) else {
            st.start_voxel_hits += 1;
            let (rgb, clipped) = fit_to_display(shade_hit(albedo, 0.0, 0.0, dist));
            st.clipped_samples += u64::from(clipped);
            return SampleInfo { hit, material, light: Light::StartVoxel, occluder: None, rgb };
        };
        let ny = if axis == 1 { sign as f64 } else { 0.0 };
        let ndl = sign as f64 * self.sun.to_array()[axis] as f64;
        let (light, sun_term, occluder) = if ndl < GUARD as f64 {
            st.facing_away += 1;
            (Light::FacingAway, 0.0, None)
        } else {
            st.shadow_rays += 1;
            let sr = if self.faults.shadow_from_hit_voxel {
                Ray::new(h.voxel, Vec3::splat(0.5), self.sun)
            } else {
                shadow_ray(ray, &h, axis, sign, self.sun)
            };
            match self.cast(&sr, check, At { kind: RayKind::Shadow, ..at }, st) {
                CastOut::Invalid => (Light::Invalid, ndl, None),
                CastOut::Done(None) => (Light::Lit, ndl, None),
                CastOut::Done(Some(o)) => {
                    st.shadowed += 1;
                    if o.voxel == h.voxel {
                        st.shadow_self_hits += 1;
                    }
                    (Light::Shadowed, 0.0, Some(o))
                }
            }
        };
        let (rgb, clipped) = fit_to_display(shade_hit(albedo, ny, sun_term, dist));
        st.clipped_samples += u64::from(clipped);
        SampleInfo { hit, material, light, occluder, rgb }
    }

    /// One image row: `ss²` samples per pixel, averaged in linear RGB, encoded as sRGB.
    fn row(&self, py: u32) -> Row {
        let (w, ss) = (self.s.width, self.s.ss);
        let rgb8 = Vec::with_capacity(3 * w as usize);
        let mut row = Row { rgb8, samples: Vec::new(), stats: Stats::default() };
        let n = (ss * ss) as f64;
        for px in 0..w {
            let check = self.s.check_every > 0 && (px + py).is_multiple_of(self.s.check_every);
            let mut acc = [0.0f64; 3];
            for sy in 0..ss {
                for sx in 0..ss {
                    let ray = self.cam.ray(px * ss + sx, py * ss + sy);
                    let at = At { pixel: [px, py], sample: sy * ss + sx, kind: RayKind::Primary };
                    let info = self.sample(&ray, check, at, &mut row.stats);
                    for (a, c) in acc.iter_mut().zip(info.rgb) {
                        *a += c;
                    }
                    if self.s.keep_samples {
                        row.samples.push(info);
                    }
                }
            }
            row.rgb8.extend(acc.map(|c| srgb8(c / n)));
        }
        row
    }
}

enum CastOut {
    Invalid,
    Done(Option<VoxelHit>),
}

struct Row {
    rgb8: Vec<u8>,
    samples: Vec<SampleInfo>,
    stats: Stats,
}

/// Renders `cam` over `tracer`'s view (which must support [`MODE`]) with one job per row on
/// `jobs`. Every row is a pure function of its inputs and rows are joined in order, so the frame
/// is identical for every worker count.
///
/// # Panics
///
/// If `settings.ss` is 0, the image is empty, or the tracer was built without mode A.
pub fn render<V: VoxelGridView + Sync + ?Sized>(
    tracer: &Tracer<'_, V>,
    cam: &CameraSpec,
    settings: &Settings,
    jobs: &JobSystem,
) -> Frame {
    render_with_faults(tracer, cam, settings, jobs, Faults::default())
}

/// [`render`] with deliberate `faults` (the tests' hook; [`render`] passes none).
pub fn render_with_faults<V: VoxelGridView + Sync + ?Sized>(
    tracer: &Tracer<'_, V>,
    cam: &CameraSpec,
    settings: &Settings,
    jobs: &JobSystem,
    faults: Faults,
) -> Frame {
    let s = settings;
    assert!(s.ss >= 1 && s.width >= 1 && s.height >= 1, "empty image or ss = 0");
    assert!(tracer.supports(MODE), "the tracer must be built with mode A");
    let ctx = Ctx {
        tracer,
        cam: cam.camera(s.width * s.ss, s.height * s.ss),
        s: *s,
        palette: Palette::new(),
        sun: s.sun.dir(),
        faults,
    };
    let rows = jobs.map_indices(s.height as usize, Chunking::Len(1), |py| ctx.row(py as u32));
    let mut f = Frame {
        width: s.width,
        height: s.height,
        rgb8: Vec::with_capacity(3 * s.width as usize * s.height as usize),
        samples: Vec::new(),
        stats: Stats::default(),
    };
    for r in rows {
        f.rgb8.extend_from_slice(&r.rgb8);
        f.samples.extend_from_slice(&r.samples);
        f.stats.add(r.stats);
    }
    f
}

/// The frame as a PNG (8-bit RGB, vx-image's default options).
pub fn encode_png(f: &Frame) -> Vec<u8> {
    use vx_image::png::{ColorType, EncodeOptions, encode8};
    let opts = EncodeOptions::default();
    encode8(f.width, f.height, ColorType::Rgb, &f.rgb8, &opts).expect("a valid RGB frame")
}
