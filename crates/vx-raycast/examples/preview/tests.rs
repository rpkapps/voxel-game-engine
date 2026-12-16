//! Tests of the debug preview (`cargo test -p vx-raycast`): small renders of the synthetic
//! floor-and-box world and of a marker world, checked against independent f64 geometry.

use crate::render::{CameraSpec, Frame, Light, MAX_EXAMPLES, PALETTE, SampleInfo, Settings, Sun};
use crate::render::{encode_png, face_normal, linear_from_srgb8, render, shadow_ray, sky, srgb8};
use crate::scenes::{BOX_HI, BOX_LO, FLOOR_TOP, WorldArg, box_views, overview_views};
use crate::scenes::{floor_box_material, floor_box_view, floor_box_world};
use std::sync::atomic::{AtomicBool, Ordering};
use vx_core::{IVec3, Vec3};
use vx_fixtures::FixtureId;
use vx_fixtures::lit::LitScene;
use vx_fixtures::materials as mat;
use vx_jobs::{JobConfig, JobSystem};
use vx_raycast::{FACE_NONE, FRAC_MAX, Mode, Ray, Tracer, VoxelHit};
use vx_voxel::{BrickPayload, ChunkEntry, ChunkKey, Extent, MaterialId, NodeView};
use vx_voxel::{VoxelGridView, VoxelWorld};

/// The test sun (the default one, spelled out so that the tests do not move with the default).
const SUN: Sun = Sun { azimuth_deg: 240.0, elevation_deg: 35.0 };

fn settings(width: u32, height: u32, ss: u32) -> Settings {
    Settings { width, height, ss, check_every: 1, sun: SUN, keep_samples: true }
}

fn render_world(world: &VoxelWorld, cam: &CameraSpec, s: &Settings, workers: usize) -> Frame {
    let tracer = Tracer::with_modes(world, &[Mode::A]);
    render(&tracer, cam, s, &JobSystem::new(workers))
}

/// The pixel `(px, py)` (fractional, pixel centres at `.0`) at which point `q` appears, from the
/// pinhole model written out again in f64 with std trigonometry (independent of `PinholeCamera`):
/// `fwd = (sin y cos p, sin p, cos y cos p)`, `right = (−cos y, 0, sin y)`,
/// `up = (−sin y sin p, cos p, −cos y sin p)`.
fn project(cam: &CameraSpec, w: u32, h: u32, q: [f64; 3]) -> (f64, f64) {
    let (sy, cy) = cam.yaw_deg.to_radians().sin_cos();
    let (sp, cp) = cam.pitch_deg.to_radians().sin_cos();
    let fwd = [sy * cp, sp, cy * cp];
    let right = [-cy, 0.0, sy];
    let up = [-sy * sp, cp, -cy * sp];
    let d = [0, 1, 2].map(|a| q[a] - cam.eye[a]);
    let dot = |a: [f64; 3]| a[0] * d[0] + a[1] * d[1] + a[2] * d[2];
    let tan_v = (cam.vfov_deg.to_radians() * 0.5).tan();
    let tan_h = tan_v * w as f64 / h as f64;
    let (u, v) = (dot(right) / dot(fwd) / tan_h, dot(up) / dot(fwd) / tan_v);
    ((u + 1.0) * 0.5 * w as f64 - 0.5, (1.0 - v) * 0.5 * h as f64 - 0.5)
}

/// Whether the segment from `p` toward `l` (infinite) passes through the box `[lo, hi]` (f64 slab
/// test), the box grown by `grow` on every side.
fn ray_hits_box(p: [f64; 3], l: [f64; 3], lo: [f64; 3], hi: [f64; 3], grow: f64) -> bool {
    let (mut t0, mut t1) = (0.0f64, f64::INFINITY);
    for a in 0..3 {
        let (lo, hi) = (lo[a] - grow, hi[a] + grow);
        if l[a] == 0.0 {
            if p[a] < lo || p[a] > hi {
                return false;
            }
            continue;
        }
        let (ta, tb) = ((lo - p[a]) / l[a], (hi - p[a]) / l[a]);
        t0 = t0.max(ta.min(tb));
        t1 = t1.min(ta.max(tb));
    }
    t0 <= t1
}

/// The f64 entry point of a primary hit.
fn entry_point(ray: &Ray, h: &VoxelHit) -> [f64; 3] {
    let (c, f, d) = (ray.cell.to_array(), ray.frac.to_array(), ray.dir.to_array());
    [0, 1, 2].map(|a| c[a] as f64 + f[a] as f64 + d[a] as f64 * h.t as f64)
}

fn luminance(c: [f64; 3]) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

#[test]
fn the_palette_covers_every_fixture_material_once() {
    for id in mat::ALL {
        let n = PALETTE.iter().filter(|p| p.0 == id).count();
        assert_eq!(n, 1, "material {id} ({})", mat::name(id));
    }
    assert_eq!(PALETTE.len(), mat::ALL.len());
}

#[test]
fn srgb_encoding_matches_the_transfer_function() {
    assert_eq!(srgb8(0.0), 0);
    assert_eq!(srgb8(-1.0), 0);
    assert_eq!(srgb8(f64::NAN), 0);
    assert_eq!(srgb8(1.0), 255);
    assert_eq!(srgb8(7.0), 255);
    // 0.18 linear = 0.4614 sRGB = 117.7 / 255; the linear segment: 0.002 · 12.92 · 255 = 6.6.
    assert_eq!(srgb8(0.18), 118);
    assert_eq!(srgb8(0.002), 7);
    for v in 0..=255u8 {
        assert_eq!(srgb8(linear_from_srgb8(v)), v, "round trip of {v}");
    }
    let mut last = 0;
    for i in 0..=1000 {
        let s = srgb8(i as f64 / 1000.0);
        assert!(s >= last);
        last = s;
    }
}

#[test]
fn face_normals_follow_the_face_rule() {
    // face = 2a + (step[a] < 0): even faces were entered moving +a (normal −a), odd faces
    // moving −a (normal +a).
    let want = [(0, -1), (0, 1), (1, -1), (1, 1), (2, -1), (2, 1)];
    for (face, n) in want.iter().enumerate() {
        assert_eq!(face_normal(face as u8), Some(*n));
    }
    assert_eq!(face_normal(FACE_NONE), None);
    // On a real cast: a ray moving +x into a voxel enters through its −x face.
    let extent = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
    let one = |p: IVec3| MaterialId::from(p == IVec3::new(10, 5, 5));
    let world = VoxelWorld::build(extent, &one).unwrap();
    for (dir, origin) in [
        (Vec3::X, [2.5, 5.5, 5.5]),
        (-Vec3::X, [20.5, 5.5, 5.5]),
        (Vec3::Y, [10.5, 0.5, 5.5]),
        (-Vec3::Y, [10.5, 20.5, 5.5]),
        (Vec3::Z, [10.5, 5.5, 0.5]),
        (-Vec3::Z, [10.5, 5.5, 20.5]),
    ] {
        let ray = Ray::from_point(origin, dir);
        let h = vx_raycast::cast(&world, &ray, f32::INFINITY).unwrap().unwrap();
        let (a, s) = face_normal(h.face).unwrap();
        assert!(dir.to_array()[a] * (s as f32) < 0.0, "the normal faces the ray: {dir:?} {h:?}");
    }
}

#[test]
fn the_shadow_ray_starts_in_the_entry_face_neighbour() {
    let sun = SUN.dir();
    // A ray going down onto the top (+y) face of voxel (10, 7, 20): face 3, normal +y. It meets
    // the plane y = 8 at t = 4 / 0.8 = 5, at (10.25, 8, 20.5).
    let primary = Ray::from_point([10.25, 12.0, 17.5], Vec3::new(0.0, -0.8, 0.6));
    let h = VoxelHit { voxel: IVec3::new(10, 7, 20), face: 3, t: 5.0 };
    let r = shadow_ray(&primary, &h, 1, 1, sun);
    assert_eq!(r.cell, IVec3::new(10, 8, 20));
    assert_eq!(r.frac.y, 0.0);
    assert!((r.frac.x - 0.25).abs() < 1e-6 && (r.frac.z - 0.5).abs() < 1e-6, "{r:?}");
    assert_eq!(r.dir, sun);
    // A ray going up into the bottom (−y) face: face 2, normal −y: origin just below the plane.
    let primary = Ray::from_point([10.5, 2.0, 20.5], Vec3::Y);
    let h = VoxelHit { voxel: IVec3::new(10, 7, 20), face: 2, t: 5.0 };
    let r = shadow_ray(&primary, &h, 1, -1, sun);
    assert_eq!(r.cell, IVec3::new(10, 6, 20));
    assert_eq!(r.frac.y, FRAC_MAX);
    assert_eq!((r.frac.x, r.frac.z), (0.5, 0.5));
    // Entry points rounded outside the face are clamped onto it.
    let primary = Ray::from_point([9.0, 12.0, 20.5], Vec3::new(-0.01, -1.0, 0.0));
    let h = VoxelHit { voxel: IVec3::new(10, 7, 20), face: 3, t: 4.0 };
    let r = shadow_ray(&primary, &h, 1, 1, sun);
    assert_eq!((r.cell, r.frac.x), (IVec3::new(10, 8, 20), 0.0));
}

#[test]
fn floor_box_render_shows_sky_floor_box_and_the_box_shadow() {
    let world = floor_box_world();
    let cam = floor_box_view();
    let (w, h) = (96, 64);
    let s = settings(w, h, 1);
    let f = render_world(&world, &cam, &s, 2);
    let st = &f.stats;
    assert_eq!(f.samples.len(), (w * h) as usize);
    // Every ray was cross-checked against mode V (check_every = 1): no mismatch, no defect.
    assert_eq!(st.primary_checked, (w * h) as u64);
    assert_eq!(st.shadow_checked, st.shadow_rays);
    assert_eq!((st.primary_mismatches, st.shadow_mismatches), (0, 0), "{:#?}", st.examples);
    assert_eq!((st.shadow_self_hits, st.invalid_rays, st.unknown_material_hits), (0, 0, 0));
    assert_eq!(st.hits + st.misses, st.primary_rays);
    assert!(!st.has_defects());
    // One sample per pixel: every pixel's bytes are its sample's colour in sRGB, in sample order.
    for (i, smp) in f.samples.iter().enumerate() {
        assert_eq!(f.rgb8[3 * i..3 * i + 3], smp.rgb.map(srgb8), "pixel {i}");
    }

    let tracer_cam = cam.camera(w, h);
    let l = SUN.dir_f64();
    let (lo, hi) = (BOX_LO.map(f64::from), BOX_HI.map(f64::from));
    let (mut lit_floor, mut shadowed_floor, mut box_samples, mut sky_samples) = (0, 0, 0, 0);
    for py in 0..h {
        for px in 0..w {
            let i = (py * w + px) as usize;
            let smp = &f.samples[i];
            let ray = tracer_cam.ray(px, py);
            let dir = ray.dir.to_array().map(f64::from);
            match smp.hit {
                None => {
                    // Sky: a miss looks above the horizon, or leaves the 128 × 128 extent through
                    // a side before it reaches the floor's top plane (f64 check).
                    assert_eq!(smp.light, Light::Sky);
                    if dir[1] <= 0.0 {
                        let t = (FLOOR_TOP as f64 - cam.eye[1]) / dir[1];
                        let (x, z) = (cam.eye[0] + dir[0] * t, cam.eye[2] + dir[2] * t);
                        let inside = (0.0..=128.0).contains(&x) && (0.0..=128.0).contains(&z);
                        assert!(!inside, "({px}, {py})");
                    }
                    assert_eq!(smp.rgb, sky(dir));
                    assert!(smp.rgb[2] > smp.rgb[0], "the sky is blue");
                    sky_samples += 1;
                }
                Some(hit) => {
                    assert_eq!(smp.material, floor_box_material(hit.voxel), "({px}, {py})");
                    assert_ne!(smp.material, 0);
                    let (a, sign) = face_normal(hit.face).expect("the eye is in empty space");
                    assert!(dir[a] * sign as f64 <= 0.0, "the normal faces the camera");
                    if smp.material == mat::BRICK {
                        box_samples += 1;
                    } else if hit.face == 3 {
                        // Floor top: compare the shadow with an f64 slab test against the box,
                        // skipping rays within 1e-3 voxel of its edges.
                        let p = entry_point(&ray, &hit);
                        let (inner, outer) =
                            (ray_hits_box(p, l, lo, hi, -1e-3), ray_hits_box(p, l, lo, hi, 1e-3));
                        if inner == outer {
                            let want = if inner { Light::Shadowed } else { Light::Lit };
                            assert_eq!(smp.light, want, "floor at {p:?}, pixel ({px}, {py})");
                        }
                        match smp.light {
                            Light::Lit => lit_floor += 1,
                            Light::Shadowed => {
                                shadowed_floor += 1;
                                let o = smp.occluder.unwrap();
                                let m = floor_box_material(o.voxel);
                                assert_eq!(m, mat::BRICK, "only the box casts");
                            }
                            other => panic!("floor top lit as {other:?}"),
                        }
                    }
                }
            }
        }
    }
    assert!(sky_samples >= w as usize, "the top rows see the sky: {sky_samples}");
    assert!(
        box_samples > 200 && lit_floor > 1000 && shadowed_floor > 50,
        "{box_samples} {lit_floor} {shadowed_floor}"
    );
    // The top row is sky, the centre pixel is the box (brick, reddish).
    assert!((0..w).all(|px| f.samples[px as usize].light == Light::Sky));
    let centre = &f.samples[(h / 2 * w + w / 2) as usize];
    assert_eq!(centre.material, mat::BRICK);
    assert!(centre.rgb[0] > centre.rgb[1] && centre.rgb[0] > centre.rgb[2]);

    // The floor behind the box, opposite the sun: the point (80.5, 8, 70.5) lies in the box's
    // shadow (its sun ray enters the box's +x face) and is visible to the right of the box (+x).
    let q = [80.5, FLOOR_TOP as f64, 70.5];
    assert!(ray_hits_box(q, l, lo, hi, -0.5), "q is deep in the shadow");
    let (qx, qy) = project(&cam, w, h, q);
    let (qx, qy) = (qx.round() as u32, qy.round() as u32);
    let s_q = &f.samples[(qy * w + qx) as usize];
    let v = s_q.hit.expect("q's pixel sees the floor").voxel;
    assert_eq!(v.y, FLOOR_TOP - 1);
    assert!((v.x - 80).abs() <= 2 && (v.z - 70).abs() <= 3, "{v:?}");
    assert_eq!(s_q.light, Light::Shadowed);
    // A lit floor point at the same distance from the box on the sun side: (47.5, 8, 70.5).
    let (lx, ly) = project(&cam, w, h, [47.5, FLOOR_TOP as f64, 70.5]);
    let s_l = &f.samples[(ly.round() as u32 * w + lx.round() as u32) as usize];
    assert_eq!((s_l.material, s_l.light), (mat::CONCRETE, Light::Lit));
    assert!(luminance(s_q.rgb) < 0.5 * luminance(s_l.rgb), "{:?} vs {:?}", s_q.rgb, s_l.rgb);
    // And the image (sRGB bytes) agrees: the shadowed pixel is darker than the lit one.
    let px_lum = |x: u32, y: u32| {
        let i = 3 * (y * w + x) as usize;
        f.rgb8[i] as u32 + f.rgb8[i + 1] as u32 + f.rgb8[i + 2] as u32
    };
    assert!(px_lum(qx, qy) < px_lum(lx.round() as u32, ly.round() as u32));
}

/// A marker world: 5³ cubes around (64, 32, 60) (+z of the eye), (84, 32, 60) (+x), (64, 50, 60)
/// (+y) and (104, 32, 20) (+x of the eye, for yaw 90), nothing else.
fn marker_world() -> VoxelWorld {
    let cube = |p: IVec3, c: [i32; 3]| (0..3).all(|a| (p.to_array()[a] - c[a]).abs() <= 2);
    let extent = Extent::from_chunks(IVec3::ZERO, [2, 1, 2]).unwrap();
    VoxelWorld::build(extent, &move |p: IVec3| {
        if cube(p, [64, 32, 60]) {
            mat::STONE_A
        } else if cube(p, [84, 32, 60]) {
            mat::GRASS_A
        } else if cube(p, [64, 50, 60]) {
            mat::BRICK
        } else if cube(p, [104, 32, 20]) {
            mat::WOOD
        } else {
            0
        }
    })
    .unwrap()
}

/// The mean pixel position of the samples of material `m` (one sample per pixel).
fn centroid(f: &Frame, m: MaterialId) -> (f64, f64) {
    let (mut sx, mut sy, mut n) = (0.0, 0.0, 0.0);
    for (i, s) in f.samples.iter().enumerate() {
        if s.material == m {
            sx += (i as u32 % f.width) as f64;
            sy += (i as u32 / f.width) as f64;
            n += 1.0;
        }
    }
    assert!(n > 0.0, "material {m} not seen");
    (sx / n, sy / n)
}

#[test]
fn camera_convention_yaw0_looks_along_z_up_is_up_and_x_is_on_the_left() {
    let world = marker_world();
    let cam = CameraSpec { eye: [64.5, 32.5, 20.5], yaw_deg: 0.0, pitch_deg: 0.0, vfov_deg: 60.0 };
    let (w, h) = (65, 49);
    let f = render_world(&world, &cam, &settings(w, h, 1), 1);
    assert_eq!(f.stats.primary_mismatches + f.stats.shadow_mismatches, 0);
    // Straight ahead (+z): the image centre.
    assert_eq!(f.samples[(24 * w + 32) as usize].material, mat::STONE_A);
    let (ax, ay) = centroid(&f, mat::STONE_A);
    assert!((ax - 32.0).abs() < 0.5 && (ay - 24.0).abs() < 0.5, "{ax} {ay}");
    // +x: left of the centre (right-handed, y up, looking +z: the image right is fwd × up = −x).
    let (bx, by) = centroid(&f, mat::GRASS_A);
    assert!(bx < 32.0 - 10.0 && (by - 24.0).abs() < 0.5, "+x marker at ({bx}, {by})");
    // +y: above the centre (rows go down, so a smaller row index).
    let (cx, cy) = centroid(&f, mat::BRICK);
    assert!(cy < 24.0 - 8.0 && (cx - 32.0).abs() < 0.5, "+y marker at ({cx}, {cy})");
    // The independent projection agrees with where the markers appear.
    for (c, (x, y)) in [([84.5, 32.5, 60.5], (bx, by)), ([64.5, 50.5, 60.5], (cx, cy))] {
        let (px, py) = project(&cam, w, h, c);
        assert!(
            (px - x).abs() < 1.0 && (py - y).abs() < 1.0,
            "{c:?}: projected ({px}, {py}), seen ({x}, {y})"
        );
    }
    // The PNG stores the top row first: decoding gives back the frame's bytes in the same order.
    let png = vx_image::png::decode(&encode_png(&f)).unwrap();
    assert_eq!((png.width, png.height), (w, h));
    assert_eq!(png.samples, vx_image::Samples::U8(f.rgb8.clone()));
    // Yaw 90 looks along +x: the +x marker at (104, 32, 20) is in the centre.
    let cam90 = CameraSpec { yaw_deg: 90.0, ..cam };
    let f90 = render_world(&world, &cam90, &settings(w, h, 1), 1);
    assert_eq!(f90.samples[(24 * w + 32) as usize].material, mat::WOOD);
    // Pitch −30 looks down: the straight-ahead marker moves up in the image.
    let down = CameraSpec { pitch_deg: -30.0, ..cam };
    let fd = render_world(&world, &down, &settings(w, h, 1), 1);
    let (_, dy) = centroid(&fd, mat::STONE_A);
    assert!(dy < 24.0 - 5.0, "{dy}");
}

#[test]
fn renders_are_byte_identical_for_every_worker_count_and_schedule() {
    let world = floor_box_world();
    let cam = floor_box_view();
    let s = Settings { keep_samples: false, check_every: 4, ..settings(48, 32, 2) };
    let tracer = Tracer::with_modes(&world, &[Mode::A]);
    let a = render(&tracer, &cam, &s, &JobSystem::new(0));
    let png_a = encode_png(&a);
    for jobs in [
        JobSystem::new(0),
        JobSystem::new(3),
        JobSystem::with_config(JobConfig::new(2).with_schedule_fuzz(Some(0x5EED))),
    ] {
        let b = render(&tracer, &cam, &s, &jobs);
        assert_eq!(a.stats, b.stats);
        assert_eq!(png_a, encode_png(&b), "PNG bytes differ");
    }
    // 2 × 2 samples; every sample of the pixels with (px + py) % 4 == 0 is checked (48·32/4).
    assert_eq!(a.stats.primary_rays, 48 * 32 * 4);
    assert_eq!(a.stats.primary_checked, 48 * 32 / 4 * 4);
    assert!(a.stats.shadow_checked > 0 && a.stats.shadow_checked < a.stats.shadow_rays);
    assert!(!a.stats.has_defects());
}

/// A view that shows world `a` until `second` is set, then world `b` (same extent): a tracer
/// built before the switch keeps mode A's side structure of `a`.
struct SwitchView {
    a: VoxelWorld,
    b: VoxelWorld,
    second: AtomicBool,
}

impl SwitchView {
    fn cur(&self) -> &VoxelWorld {
        if self.second.load(Ordering::SeqCst) { &self.b } else { &self.a }
    }
}

impl VoxelGridView for SwitchView {
    fn extent(&self) -> Extent {
        self.cur().extent()
    }
    fn entry(&self, chunk: ChunkKey) -> Option<ChunkEntry> {
        self.cur().entry(chunk)
    }
    fn node(&self, node_ref: u32) -> NodeView<'_> {
        self.cur().node(node_ref)
    }
    fn payload(&self, node_ref: u32, brick_ref: u32) -> BrickPayload<'_> {
        self.cur().payload(node_ref, brick_ref)
    }
}

#[test]
fn a_stale_mode_a_side_structure_shows_up_as_counted_mismatches() {
    // World a: a floor. World b: the same floor and a floating box in chunk row y = 1, which is
    // Empty in a, so mode A's sector AADF (built from a) skips the box while mode V sees it.
    let extent = Extent::from_chunks(IVec3::ZERO, [2, 2, 2]).unwrap();
    let floor = |p: IVec3| if p.y < FLOOR_TOP { mat::CONCRETE } else { 0 };
    fn in_box(p: IVec3) -> bool {
        let xz = 56..72;
        xz.contains(&p.x) && (70..86).contains(&p.y) && xz.contains(&p.z)
    }
    let with_box = move |p: IVec3| if in_box(p) { mat::BRICK } else { floor(p) };
    let a = VoxelWorld::build(extent, &floor).unwrap();
    let b = VoxelWorld::build(extent, &with_box).unwrap();
    let view = SwitchView { a, b, second: AtomicBool::new(false) };
    let tracer = Tracer::with_modes(&view, &[Mode::A]);
    view.second.store(true, Ordering::SeqCst);
    // A high sun (elevation 70°) puts the box's shadow on the visible floor at about x 78..94,
    // z 69..85.
    let cam = CameraSpec { eye: [64.5, 78.5, 4.5], yaw_deg: 0.0, pitch_deg: -20.0, vfov_deg: 60.0 };
    let (w, h) = (40, 30);
    let s = Settings { sun: Sun { azimuth_deg: 240.0, elevation_deg: 70.0 }, ..settings(w, h, 1) };
    let f = render(&tracer, &cam, &s, &JobSystem::new(1));
    let st = &f.stats;
    assert!(st.primary_mismatches > 0 && st.shadow_mismatches > 0, "{st:?}");
    assert!(st.has_defects());
    assert_eq!(st.primary_checked, (w * h) as u64);
    assert_eq!(st.examples.len(), MAX_EXAMPLES);
    for e in &st.examples {
        // Mode A (stale) passes through the box; mode V stops in it.
        let v = e.mode_v.expect("mode V sees the box").voxel;
        assert!(in_box(v), "{e:?}");
        assert!(e.mode_a.is_none_or(|h| !in_box(h.voxel)), "{e:?}");
        assert!(e.pixel[0] < w && e.pixel[1] < h && e.sample == 0);
    }
    // The image is mode A's: it does not show the box.
    assert!(f.samples.iter().all(|s| s.material != mat::BRICK));
    // With `check_every = 4` exactly the pixels with (px + py) % 4 == 0 are checked (10 of each
    // row of 40), every mismatch example lies on them, and the image does not change.
    let f4 = render(&tracer, &cam, &Settings { check_every: 4, ..s }, &JobSystem::new(1));
    assert_eq!(f4.stats.primary_checked, (w * h / 4) as u64);
    assert!(f4.stats.primary_mismatches > 0, "{:?}", f4.stats);
    assert!(f4.stats.examples.iter().all(|e| (e.pixel[0] + e.pixel[1]).is_multiple_of(4)));
    assert_eq!(f4.rgb8, f.rgb8);
}

#[test]
fn an_eye_inside_a_solid_voxel_is_reported_not_shaded_with_a_normal() {
    let world = floor_box_world();
    let cam = CameraSpec { eye: [20.5, 3.5, 20.5], ..floor_box_view() };
    let f = render_world(&world, &cam, &settings(8, 6, 1), 0);
    assert_eq!(f.stats.start_voxel_hits, 48);
    let start = |s: &SampleInfo| s.light == Light::StartVoxel && s.hit.unwrap().face == FACE_NONE;
    assert!(f.samples.iter().all(start));
    assert_eq!(f.stats.shadow_rays, 0);
}

#[test]
fn world_arguments_parse_and_w_tg_l_is_refused() {
    assert_eq!(WorldArg::parse("W-TG"), Ok(WorldArg::Fixture(FixtureId::WTg)));
    assert_eq!(WorldArg::parse("w-city"), Ok(WorldArg::Fixture(FixtureId::WCity)));
    assert_eq!(WorldArg::parse("W-LIT-CLIFF"), Ok(WorldArg::Lit(LitScene::Cliff)));
    assert_eq!(WorldArg::parse("synthetic:floor-box"), Ok(WorldArg::FloorBox));
    assert!(WorldArg::parse("W-TG-L").is_err());
    assert!(WorldArg::parse("W-XX").is_err());
    assert_eq!(WorldArg::parse("W-RUB-M1").unwrap().name(), "W-RUB-M1");
}

#[test]
fn box_and_overview_views_frame_the_world() {
    let world = floor_box_world();
    let e = world.extent();
    let boxes = box_views(&world, 59.0);
    let names: Vec<&str> = boxes.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(names, ["box_grazing_1.7m", "box_down45", "box_aerial", "box_level"]);
    // The grazing eye is 68 voxels above the ground, clamped to the extent (64 high).
    assert_eq!(boxes[0].cam.eye, [7.5, 63.5, 63.5]);
    for v in &boxes {
        let [x, y, z] = v.cam.eye;
        let side = 0.0..=128.0;
        assert!(side.contains(&x) && side.contains(&z) && y <= 64.0, "{v:?}");
    }
    for v in overview_views(&e, 59.0) {
        let [x, y, z] = v.cam.eye;
        let side = 0.0..=128.0;
        let outside = !side.contains(&x) || !side.contains(&z) || y > 64.0;
        assert!(outside, "outside the extent: {v:?}");
        let f = render_world(&world, &v.cam, &settings(33, 19, 1), 0);
        assert!(f.samples[(9 * 33 + 16) as usize].hit.is_some(), "{} looks at the world", v.name);
        assert!(!f.stats.has_defects());
    }
}
