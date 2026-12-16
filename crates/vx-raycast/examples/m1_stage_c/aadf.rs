//! B-AADF-1 on the CPU: steps per ray (mean, p99, max) and eff lane-steps for primary and sun
//! rays at 960 × 544 over each view, per mode.
//!
//! * Steps are `outer + inner` (`vx_raycast::Steps::total`, the prototypes' convention).
//! * **Waves.** Rays are grouped into SIMD32 waves exactly as `aadf_vs_masks`' `stats()` does
//!   (report 02 §4.2): one wave per 8 × 4 pixel tile (8 columns, 4 rows; 960 × 544 is 120 × 136
//!   full tiles). A wave costs `32 × (its largest step count)` lane-steps, because its lanes run
//!   in lockstep until the slowest finishes. `eff lane-steps per ray = Σ_waves 32·max / N`, and
//!   `utilisation = Σ steps / Σ_waves 32·max`, so `eff = mean / utilisation`. N counts every
//!   lane, idle ones included.
//! * **Sun rays.** For every pixel whose mode V primary ray hits at `t`, a sun ray starts at
//!   `origin + dir·(t − 0.05)` (in f64, then `Ray::from_point`) with direction [`sun_dir`] and
//!   `t_max = +∞`, as in `aadf_vs_masks`. A pixel without a primary hit has an idle sun lane
//!   (0 steps). Means and percentiles are given over all pixels (idle = 0, the prototype's
//!   convention) and over the cast sun rays only.
//! * **Adversarial set.** Consecutive groups of 32 rays in generator order (`t_max = +∞`);
//!   invalid rays are idle lanes; a last partial group costs 32 × its max.
//! * The image's right vector is `PinholeCamera`'s (−x at yaw 0); the prototypes' is mirrored.
//!   A mirror maps 8 × 4 tiles of a 960-wide image onto tiles, so every statistic here is
//!   unchanged by it.

use crate::gate2::{Comparison, MODES, steps_json};
use crate::record::{num, ratio};
use crate::views::{ViewSpec, sun_dir, sun_origin};
use vx_bench::json::{Json, ObjBuilder};
use vx_jobs::{Chunking, JobSystem};
use vx_raycast::{PinholeCamera, Ray, StepStats, Tracer, VoxelGridView};

/// Lanes per wave.
pub const WAVE: usize = 32;
/// Tile width in pixels.
pub const TILE_W: usize = 8;
/// Tile height in pixels.
pub const TILE_H: usize = 4;

/// Lane-step totals of a set of waves.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WaveCost {
    /// Σ steps over lanes.
    pub steps: u64,
    /// Σ over waves of 32 × the wave's largest step count.
    pub lane_steps: u64,
    /// Lanes (rays, idle ones included).
    pub lanes: u64,
}

impl WaveCost {
    /// Adds another set.
    pub fn add(&mut self, o: WaveCost) {
        self.steps += o.steps;
        self.lane_steps += o.lane_steps;
        self.lanes += o.lanes;
    }

    /// eff lane-steps per ray.
    pub fn eff(&self) -> f64 {
        if self.lanes == 0 { f64::NAN } else { self.lane_steps as f64 / self.lanes as f64 }
    }

    /// SIMD utilisation.
    pub fn util(&self) -> f64 {
        if self.lane_steps == 0 { f64::NAN } else { self.steps as f64 / self.lane_steps as f64 }
    }

    /// JSON.
    pub fn to_json(self) -> Json {
        ObjBuilder::new()
            .put("eff_lane_steps_per_ray", num(self.eff()))
            .put("simd32_utilisation", num(self.util()))
            .put("lane_steps", Json::u64(self.lane_steps))
            .put("steps", Json::u64(self.steps))
            .put("lanes", Json::u64(self.lanes))
            .build()
    }
}

/// Waves of 8 × 4 pixel tiles over a row-major `width × height` image (partial edge tiles cost
/// 32 lanes like full ones).
pub fn tile_waves(steps: &[u32], width: usize, height: usize) -> WaveCost {
    assert_eq!(steps.len(), width * height);
    let mut c = WaveCost { lanes: steps.len() as u64, ..Default::default() };
    for ty in 0..height.div_ceil(TILE_H) {
        for tx in 0..width.div_ceil(TILE_W) {
            let mut m = 0u32;
            for y in ty * TILE_H..((ty + 1) * TILE_H).min(height) {
                for x in tx * TILE_W..((tx + 1) * TILE_W).min(width) {
                    m = m.max(steps[y * width + x]);
                }
            }
            c.lane_steps += WAVE as u64 * m as u64;
        }
    }
    c.steps = steps.iter().map(|&s| s as u64).sum();
    c
}

/// Waves of 32 consecutive rays.
pub fn consecutive_waves(steps: &[u32]) -> WaveCost {
    let mut c = WaveCost { lanes: steps.len() as u64, ..Default::default() };
    for w in steps.chunks(WAVE) {
        c.lane_steps += WAVE as u64 * *w.iter().max().unwrap_or(&0) as u64;
    }
    c.steps = steps.iter().map(|&s| s as u64).sum();
    c
}

/// Per-pixel steps of one view.
pub struct ViewSteps {
    /// View name.
    pub name: String,
    /// Image size.
    pub width: usize,
    /// Image size.
    pub height: usize,
    /// Primary steps per mode ([`MODES`] order) per pixel.
    pub primary: Vec<Vec<u32>>,
    /// Sun steps per mode per pixel (0 for idle lanes).
    pub sun: Vec<Vec<u32>>,
    /// Whether the pixel cast a sun ray.
    pub sun_cast: Vec<bool>,
    /// Per mode: rays (primary + sun) whose hit differs from mode V.
    pub mismatches: Vec<u64>,
    /// Rays rejected by validation (primary, sun).
    pub invalid: [u64; 2],
}

struct Row {
    primary: Vec<Vec<u32>>,
    sun: Vec<Vec<u32>>,
    sun_cast: Vec<bool>,
    mism: Vec<u64>,
    invalid: [u64; 2],
}

/// Traces every pixel of `cam` (and its sun ray) in every mode.
pub fn view_steps<V: VoxelGridView + Sync + ?Sized>(
    tracer: &Tracer<'_, V>,
    jobs: &JobSystem,
    name: &str,
    cam: &PinholeCamera,
) -> ViewSteps {
    let (w, h) = (cam.width as usize, cam.height as usize);
    let rays = cam.rays();
    let sun = sun_dir();
    let n = MODES.len();
    let rows = jobs.map_indices(h.div_ceil(TILE_H), Chunking::Len(1), |ty| {
        let lo = ty * TILE_H * w;
        let hi = ((ty + 1) * TILE_H).min(h) * w;
        let mut r = Row {
            primary: vec![Vec::with_capacity(hi - lo); n],
            sun: vec![Vec::with_capacity(hi - lo); n],
            sun_cast: Vec::with_capacity(hi - lo),
            mism: vec![0; n],
            invalid: [0; 2],
        };
        for ray in &rays[lo..hi] {
            let Ok(p) = tracer.prepare(ray, f32::INFINITY) else {
                r.invalid[0] += 1;
                r.sun_cast.push(false);
                for mi in 0..n {
                    r.primary[mi].push(0);
                    r.sun[mi].push(0);
                }
                continue;
            };
            let v = tracer.trace(vx_raycast::Mode::V, &p);
            for (mi, &m) in MODES.iter().enumerate() {
                let t = if mi == 0 { v } else { tracer.trace(m, &p) };
                r.mism[mi] += u64::from(t.hit != v.hit);
                r.primary[mi].push(u32::try_from(t.steps.total()).unwrap_or(u32::MAX));
            }
            let sp = v.hit.and_then(|hit| {
                tracer.prepare(&Ray::from_point(sun_origin(ray, hit.t), sun), f32::INFINITY).ok()
            });
            if v.hit.is_some() && sp.is_none() {
                r.invalid[1] += 1;
            }
            r.sun_cast.push(sp.is_some());
            match sp {
                None => (0..n).for_each(|mi| r.sun[mi].push(0)),
                Some(sp) => {
                    let sv = tracer.trace(vx_raycast::Mode::V, &sp);
                    for (mi, &m) in MODES.iter().enumerate() {
                        let t = if mi == 0 { sv } else { tracer.trace(m, &sp) };
                        r.mism[mi] += u64::from(t.hit != sv.hit);
                        r.sun[mi].push(u32::try_from(t.steps.total()).unwrap_or(u32::MAX));
                    }
                }
            }
        }
        r
    });
    let mut out = ViewSteps {
        name: name.to_string(),
        width: w,
        height: h,
        primary: vec![Vec::with_capacity(w * h); n],
        sun: vec![Vec::with_capacity(w * h); n],
        sun_cast: Vec::with_capacity(w * h),
        mismatches: vec![0; n],
        invalid: [0; 2],
    };
    for r in rows {
        for mi in 0..n {
            out.primary[mi].extend_from_slice(&r.primary[mi]);
            out.sun[mi].extend_from_slice(&r.sun[mi]);
            out.mismatches[mi] += r.mism[mi];
        }
        out.sun_cast.extend_from_slice(&r.sun_cast);
        out.invalid[0] += r.invalid[0];
        out.invalid[1] += r.invalid[1];
    }
    out
}

/// Statistics of one ray class in one mode.
pub struct ClassStats {
    /// Over all lanes (idle = 0).
    pub all: StepStats,
    /// Over cast rays only.
    pub cast: StepStats,
    /// Waves.
    pub waves: WaveCost,
}

impl ClassStats {
    fn to_json(&self) -> Json {
        ObjBuilder::new()
            .put("steps_all_lanes", steps_json(&self.all))
            .put("steps_cast_rays", steps_json(&self.cast))
            .put("waves", self.waves.to_json())
            .build()
    }
}

fn class_stats(steps: &[u32], cast: Option<&[bool]>, waves: WaveCost) -> ClassStats {
    let c: Vec<u32> = match cast {
        None => steps.to_vec(),
        Some(m) => steps.iter().zip(m).filter(|(_, c)| **c).map(|(s, _)| *s).collect(),
    };
    ClassStats { all: StepStats::of(steps), cast: StepStats::of(&c), waves }
}

/// JSON of a set of views (per view and pooled over the views).
pub fn views_json(views: &[ViewSteps]) -> Json {
    let n = MODES.len();
    let mut per_view = Vec::new();
    let mut pooled_p: Vec<Vec<u32>> = vec![Vec::new(); n];
    let mut pooled_s: Vec<Vec<u32>> = vec![Vec::new(); n];
    let mut pooled_c: Vec<bool> = Vec::new();
    let mut wp = vec![WaveCost::default(); n];
    let mut ws = vec![WaveCost::default(); n];
    for v in views {
        let mut modes = Vec::new();
        for (mi, m) in MODES.iter().enumerate() {
            let tp = tile_waves(&v.primary[mi], v.width, v.height);
            let ts = tile_waves(&v.sun[mi], v.width, v.height);
            wp[mi].add(tp);
            ws[mi].add(ts);
            pooled_p[mi].extend_from_slice(&v.primary[mi]);
            pooled_s[mi].extend_from_slice(&v.sun[mi]);
            modes.push(
                ObjBuilder::new()
                    .put("mode", Json::str(m.name()))
                    .put("hit_mismatches_vs_v", Json::u64(v.mismatches[mi]))
                    .put("primary", class_stats(&v.primary[mi], None, tp).to_json())
                    .put("sun", class_stats(&v.sun[mi], Some(&v.sun_cast), ts).to_json())
                    .build(),
            );
        }
        pooled_c.extend_from_slice(&v.sun_cast);
        per_view.push(
            ObjBuilder::new()
                .put("view", Json::str(v.name.clone()))
                .put("pixels", Json::u64((v.width * v.height) as u64))
                .put("sun_rays_cast", Json::u64(v.sun_cast.iter().filter(|&&c| c).count() as u64))
                .put("invalid_primary", Json::u64(v.invalid[0]))
                .put("invalid_sun", Json::u64(v.invalid[1]))
                .put("modes", Json::Arr(modes))
                .build(),
        );
    }
    let pooled = (0..n)
        .map(|mi| {
            let p = class_stats(&pooled_p[mi], None, wp[mi]);
            let s = class_stats(&pooled_s[mi], Some(&pooled_c), ws[mi]);
            let b = 2usize; // Mode B's index in MODES.
            ObjBuilder::new()
                .put("mode", Json::str(MODES[mi].name()))
                .put("primary", p.to_json())
                .put("sun", s.to_json())
                .put("primary_eff_vs_b", ratio(wp[mi].eff(), wp[b].eff()))
                .put("sun_eff_vs_b", ratio(ws[mi].eff(), ws[b].eff()))
                .build()
        })
        .collect();
    ObjBuilder::new().put("views", Json::Arr(per_view)).put("pooled_over_views", Json::Arr(pooled)).build()
}

/// JSON of the adversarial set's waves at `t_max = +∞` (from gate 2's comparison).
pub fn adversarial_json(c: &Comparison) -> Json {
    let modes = MODES
        .iter()
        .enumerate()
        .map(|(mi, m)| {
            let w = consecutive_waves(&c.per_ray[mi]);
            ObjBuilder::new()
                .put("mode", Json::str(m.name()))
                .put("steps_valid_rays", steps_json(&c.modes[mi].steps))
                .put("waves_32_consecutive", w.to_json())
                .build()
        })
        .collect();
    ObjBuilder::new()
        .put("rays", Json::u64(c.rays))
        .put("invalid", Json::u64(c.invalid))
        .put("modes", Json::Arr(modes))
        .build()
}

/// Measures the views of a world.
pub fn measure<V: VoxelGridView + Sync + ?Sized>(
    tracer: &Tracer<'_, V>,
    jobs: &JobSystem,
    views: &[ViewSpec],
    size: (u32, u32),
) -> Vec<ViewSteps> {
    views
        .iter()
        .map(|v| {
            let mut cam = v.aadf_camera();
            (cam.width, cam.height) = size;
            view_steps(tracer, jobs, &v.name, &cam)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eff_of_a_known_wave() {
        // Steps 1..=32 in one wave: max 32, Σ 528, mean 16.5.
        let s: Vec<u32> = (1..=32).collect();
        let c = consecutive_waves(&s);
        assert_eq!(c.lane_steps, 32 * 32);
        assert_eq!(c.steps, 528);
        assert_eq!(c.eff(), 32.0);
        assert_eq!(c.util(), 528.0 / 1024.0);
        assert_eq!(c.eff(), 16.5 / c.util(), "eff = mean / utilisation");
        // An 8 × 4 image is one tile: the same wave.
        assert_eq!(tile_waves(&s, 8, 4), c);
        // A 32 × 1 image is four 8 × 1 partial tiles, each charged 32 lanes:
        // maxima 8, 16, 24, 32.
        let t = tile_waves(&s, 32, 1);
        assert_eq!(t.lane_steps, 32 * (8 + 16 + 24 + 32));
    }

    #[test]
    fn tiles_are_8_wide_and_4_tall() {
        // 16 × 8 image: 4 tiles; a single 100 in pixel (9, 5) lies in tile (1, 1).
        let mut s = vec![1u32; 16 * 8];
        s[5 * 16 + 9] = 100;
        let c = tile_waves(&s, 16, 8);
        assert_eq!(c.lane_steps, 32 * (1 + 1 + 1 + 100));
        assert_eq!(c.lanes, 128);
        assert_eq!(c.eff(), (32.0 * 103.0) / 128.0);
        // Idle lanes (0) count in N.
        let z = consecutive_waves(&[0, 0, 4, 0]);
        assert_eq!((z.lane_steps, z.lanes), (128, 4));
        assert_eq!(z.eff(), 32.0);
    }

    #[test]
    fn sun_rays_start_in_front_of_the_hit_and_modes_agree() {
        let world = crate::worlds::tiny_world();
        let tracer = Tracer::new(&world);
        let jobs = JobSystem::new(2);
        let views = crate::views::box_views(&world, 59.0);
        let mut cam = views[1].aadf_camera();
        (cam.width, cam.height) = (48, 24);
        let v = view_steps(&tracer, &jobs, "t", &cam);
        assert!(v.mismatches.iter().all(|&m| m == 0));
        assert!(
            v.sun_cast.iter().any(|&c| c) && v.sun_cast.iter().any(|&c| !c) || v.sun_cast.iter().all(|&c| c)
        );
        // Idle sun lanes have 0 steps in every mode.
        for mi in 0..MODES.len() {
            for (s, c) in v.sun[mi].iter().zip(&v.sun_cast) {
                if !c {
                    assert_eq!(*s, 0);
                }
            }
        }
        let d = sun_dir();
        let n2: f64 = d.to_array().iter().map(|&x| x as f64 * x as f64).sum();
        assert!(n2 <= 1.0 && n2 > 0.999_999);
        assert!(d.y > d.x && d.x > d.z && d.z > 0.0);
    }
}
