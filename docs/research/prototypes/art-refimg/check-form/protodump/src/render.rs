//! Geometry-check renderer on vx-raycast's exact traversal (mode B via `vx_raycast::cast`; every
//! mode equals mode V exactly, ADR 0020 §11). Shading is a geometry check only: Lambert sun +
//! constant sky ambient + one hard shadow ray + per-voxel colour variation by a hash. It is NOT
//! the planned renderer's shading (no GI, no AO, no translucency, no soft shadows, no AgX, no
//! grade, no TAAU). Anti-aliasing: ss x ss supersampling with PinholeCamera rays of an ss-times
//! larger image, box-filtered.

use crate::util::*;
use vx_core::dmath::f64 as dm;
use vx_core::{IVec3, Vec3};
use vx_raycast::{FACE_NONE, PinholeCamera, Ray, cast, cast_reference};
use vx_voxel::{VoxelQuery, VoxelWorld};

pub const CLASS_NONE: u8 = 0;
pub const CLASS_FOLIAGE: u8 = 1;
pub const CLASS_OTHER: u8 = 2;

pub struct MatTable {
    pub albedo: Vec<[f32; 3]>,
    pub class: Vec<u8>,
    pub var_amp: Vec<f32>,
}

impl MatTable {
    pub fn new() -> MatTable {
        MatTable { albedo: vec![[1.0, 0.0, 1.0]; 65536], class: vec![CLASS_NONE; 65536], var_amp: vec![0.0; 65536] }
    }
    pub fn set(&mut self, m: u16, srgb: [u8; 3], class: u8, amp: f32) {
        self.albedo[m as usize] = srgb.map(|c| srgb_to_lin(c as f64 / 255.0) as f32);
        self.class[m as usize] = class;
        self.var_amp[m as usize] = amp;
    }
}

pub fn srgb_to_lin(c: f64) -> f64 {
    if c <= 0.04045 { c / 12.92 } else { dm::pow((c + 0.055) / 1.055, 2.4) }
}

pub fn lin_to_srgb8(c: f64) -> u8 {
    let c = c.clamp(0.0, 1.0);
    let s = if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * dm::pow(c, 1.0 / 2.4) - 0.055 };
    (s * 255.0 + 0.5).floor().clamp(0.0, 255.0) as u8
}

#[derive(Clone, Debug)]
pub struct View {
    pub name: String,
    /// Eye position in metres relative to the scene anchor.
    pub eye_m: V3,
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub vfov_deg: f64,
    pub w: u32,
    pub h: u32,
    pub ss: u32,
}

pub struct Lighting {
    /// Unit vector toward the sun.
    pub sun: V3,
    pub sun_rgb: [f64; 3],
    pub amb_rgb: [f64; 3],
    pub sky_rgb: [f64; 3],
}

pub struct RenderResult {
    pub rgb: Vec<u8>,
    pub mask: Vec<u8>,
    pub w: u32,
    pub h: u32,
    pub px_object: u64,
    pub px_background: u64,
    pub px_other: u64,
}

/// The f64 point -> (cell, frac) split of `Ray::from_point`.
fn split(p: V3) -> (IVec3, Vec3) {
    let r = Ray::from_point(p, Vec3::X);
    (r.cell, r.frac)
}

pub fn render(world: &VoxelWorld, anchor_vox: V3, voxel_m: f64, view: &View, mats: &MatTable, light: &Lighting, threads: usize) -> RenderResult {
    let eye = add(anchor_vox, scale(view.eye_m, 1.0 / voxel_m));
    let (cell, frac) = split(eye);
    let ss = view.ss;
    let cam = PinholeCamera {
        eye_cell: cell,
        eye_frac: frac,
        yaw: view.yaw_deg.to_radians(),
        pitch: view.pitch_deg.to_radians(),
        vfov: view.vfov_deg.to_radians(),
        width: view.w * ss,
        height: view.h * ss,
    };
    let sun32 = Vec3::new(light.sun[0] as f32, light.sun[1] as f32, light.sun[2] as f32);
    let w = view.w as usize;
    let h = view.h as usize;
    // Each thread renders the output rows r with r % threads == t.
    let rows: Vec<Vec<(usize, Vec<[f64; 3]>, Vec<[u32; 3]>)>> = std::thread::scope(|sc| {
        let mut hs = Vec::new();
        for t in 0..threads {
            let cam = &cam;
            hs.push(sc.spawn(move || {
                let mut out = Vec::new();
                let mut r = t;
                while r < h {
                    let mut col = vec![[0.0f64; 3]; w];
                    let mut cls = vec![[0u32; 3]; w];
                    for sy in 0..ss {
                        let py = r as u32 * ss + sy;
                        for px in 0..(w as u32 * ss) {
                            let ray = cam.ray(px, py);
                            let (c, k) = shade(world, &ray, mats, light, sun32);
                            let o = px as usize / ss as usize;
                            for a in 0..3 {
                                col[o][a] += c[a];
                            }
                            cls[o][k as usize] += 1;
                        }
                    }
                    out.push((r, col, cls));
                    r += threads;
                }
                out
            }));
        }
        hs.into_iter().map(|j| j.join().expect("render thread")).collect()
    });
    let n = (ss * ss) as f64;
    let mut rgb = vec![0u8; w * h * 3];
    let mut mask = vec![0u8; w * h];
    let (mut po, mut pb, mut pt) = (0, 0, 0);
    for part in rows {
        for (r, col, cls) in part {
            for x in 0..w {
                for a in 0..3 {
                    rgb[(r * w + x) * 3 + a] = lin_to_srgb8(col[x][a] / n);
                }
                // cls[0] = background (sky), cls[1] = foliage (object), cls[2] = other.
                let [s, f, o] = cls[x];
                let v = if o >= f && o >= s {
                    pt += 1;
                    128
                } else if f >= s {
                    po += 1;
                    255
                } else {
                    pb += 1;
                    0
                };
                mask[r * w + x] = v;
            }
        }
    }
    RenderResult { rgb, mask, w: view.w, h: view.h, px_object: po, px_background: pb, px_other: pt }
}

/// Colour (linear) and class (0 sky, 1 foliage, 2 other) of one primary ray.
fn shade(world: &VoxelWorld, ray: &Ray, mats: &MatTable, light: &Lighting, sun32: Vec3) -> ([f64; 3], u8) {
    let hit = match cast(world, ray, f32::INFINITY) {
        Ok(Some(hit)) => hit,
        Ok(None) => return (light.sky_rgb, 0),
        Err(e) => panic!("cast rejected a camera ray: {e:?}"),
    };
    let m = world.material(hit.voxel) as usize;
    let class = if mats.class[m] == CLASS_FOLIAGE { 1 } else { 2 };
    let v = hit.voxel;
    let u = unit(hash3(v.x as i64, v.y as i64, v.z as i64, 0x5151)) * 2.0 - 1.0;
    let f = 1.0 + mats.var_amp[m] as f64 * u;
    let alb = mats.albedo[m].map(|c| c as f64 * f);
    if hit.face == FACE_NONE {
        return ([alb[0] * light.amb_rgb[0], alb[1] * light.amb_rgb[1], alb[2] * light.amb_rgb[2]], class);
    }
    let a = (hit.face / 2) as usize;
    let sgn = if hit.face % 2 == 0 { -1.0 } else { 1.0 };
    let mut nrm = [0.0; 3];
    nrm[a] = sgn;
    let ndl = dot(nrm, light.sun);
    let mut vis = 0.0;
    if ndl > 0.0 {
        let o = [
            ray.cell.x as f64 + ray.frac.x as f64,
            ray.cell.y as f64 + ray.frac.y as f64,
            ray.cell.z as f64 + ray.frac.z as f64,
        ];
        let d = [ray.dir.x as f64, ray.dir.y as f64, ray.dir.z as f64];
        let t = hit.t as f64;
        let vv = [v.x as f64, v.y as f64, v.z as f64];
        let mut p = add(o, scale(d, t));
        for b in 0..3 {
            if b == a {
                let plane = if sgn > 0.0 { vv[b] + 1.0 } else { vv[b] };
                p[b] = plane + sgn * 1e-3;
            } else {
                p[b] = p[b].clamp(vv[b] + 1e-3, vv[b] + 1.0 - 1e-3);
            }
        }
        let sray = Ray::from_point(p, sun32);
        match cast(world, &sray, f32::INFINITY) {
            Ok(None) => vis = 1.0,
            Ok(Some(_)) => vis = 0.0,
            Err(e) => panic!("cast rejected a shadow ray: {e:?}"),
        }
    }
    let mut c = [0.0; 3];
    for k in 0..3 {
        c[k] = alb[k] * (light.sun_rgb[k] * ndl.max(0.0) * vis + light.amb_rgb[k]);
    }
    (c, class)
}

/// CHECK-ONLY: compares mode B (`cast`) with mode V (`cast_reference`) on every primary ray of
/// the view at its full supersampled resolution; returns (rays, hits, mismatches).
pub fn compare_modes(world: &VoxelWorld, anchor_vox: V3, voxel_m: f64, view: &View) -> (u64, u64, u64) {
    let eye = add(anchor_vox, scale(view.eye_m, 1.0 / voxel_m));
    let (cell, frac) = split(eye);
    let ss = view.ss;
    let cam = PinholeCamera { eye_cell: cell, eye_frac: frac, yaw: view.yaw_deg.to_radians(), pitch: view.pitch_deg.to_radians(), vfov: view.vfov_deg.to_radians(), width: view.w * ss, height: view.h * ss };
    let (mut n, mut hits, mut bad) = (0u64, 0u64, 0u64);
    for py in 0..view.h * ss {
        for px in 0..view.w * ss {
            let ray = cam.ray(px, py);
            let a = cast(world, &ray, f32::INFINITY).expect("b");
            let b = cast_reference(world, &ray, f32::INFINITY).expect("v").hit;
            n += 1;
            if a.is_some() { hits += 1; }
            if a != b { bad += 1; }
        }
    }
    (n, hits, bad)
}
