//! M1 gate 2: every mode equals mode V ray by ray (hit voxel, face and the bits of `t`), and
//! mode V against the guarded f64 oracle (B-ORACLE-1: mismatches only on tied rays).
//!
//! The comparison loop is generic over [`Caster`] so that a test can plant a wrong hit through a
//! wrapper (the production caster is `vx_raycast::Tracer`, unchanged). It processes rays in
//! blocks of 1024 on the job system and merges blocks in order, so the report does not depend on
//! the worker count.

use vx_bench::json::{Json, ObjBuilder};
use vx_jobs::{Chunking, JobSystem};
use vx_raycast::{
    CastError, Mode, OracleReport, PreparedRay, Ray, StepStats, Traced, Tracer, VoxelGridView, VoxelHit,
};

/// Modes compared against V, in report order.
pub const MODES: [Mode; 5] = [Mode::V, Mode::T1, Mode::B, Mode::C, Mode::A];

/// Rays per parallel block.
const BLOCK: usize = 1024;
/// Mismatch examples kept per mode.
const EXAMPLES: usize = 8;

/// What the comparison needs from a tracer. `index` is the ray's position in the input slice.
pub trait Caster: Sync {
    /// Validates and prepares a ray.
    fn prepare(&self, ray: &Ray, t_max: f32) -> Result<PreparedRay, CastError>;
    /// Traces a prepared ray in `mode`.
    fn trace(&self, mode: Mode, r: &PreparedRay, index: usize) -> Traced;
}

impl<V: VoxelGridView + Sync + ?Sized> Caster for Tracer<'_, V> {
    fn prepare(&self, ray: &Ray, t_max: f32) -> Result<PreparedRay, CastError> {
        Tracer::prepare(self, ray, t_max)
    }
    fn trace(&self, mode: Mode, r: &PreparedRay, _index: usize) -> Traced {
        Tracer::trace(self, mode, r)
    }
}

/// One mismatch example.
#[derive(Clone, Debug, PartialEq)]
pub struct Example {
    /// Ray index.
    pub index: usize,
    /// Mode V's result.
    pub expected: Option<VoxelHit>,
    /// The mode's result.
    pub actual: Option<VoxelHit>,
}

/// Per-mode result.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeResult {
    /// The mode.
    pub mode: Mode,
    /// Rays on which the mode differs from V.
    pub mismatches: u64,
    /// The first mismatches in ray order.
    pub examples: Vec<Example>,
    /// Steps (`outer + inner`) per valid ray.
    pub steps: StepStats,
}

/// The comparison of one ray set.
#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    /// Rays given.
    pub rays: u64,
    /// Rays rejected by validation (identical in every mode, since validation is shared).
    pub invalid: u64,
    /// Valid rays on which V hits.
    pub hits: u64,
    /// Per mode, in [`MODES`] order.
    pub modes: Vec<ModeResult>,
    /// Per mode (in [`MODES`] order), steps of every ray in input order; 0 for invalid rays.
    pub per_ray: Vec<Vec<u32>>,
    /// Per ray: whether it passed validation.
    pub valid: Vec<bool>,
}

impl Comparison {
    /// Mismatches summed over the modes.
    pub fn total_mismatches(&self) -> u64 {
        self.modes.iter().map(|m| m.mismatches).sum()
    }
}

struct Block {
    invalid: u64,
    hits: u64,
    mism: Vec<u64>,
    examples: Vec<Vec<Example>>,
    steps: Vec<Vec<u32>>,
    valid: Vec<bool>,
}

/// Compares every mode with V on `rays` at `t_max`.
pub fn compare<C: Caster>(caster: &C, jobs: &JobSystem, rays: &[Ray], t_max: f32) -> Comparison {
    let n = MODES.len();
    let blocks = jobs.map_indices(rays.len().div_ceil(BLOCK), Chunking::Len(1), |bi| {
        let start = bi * BLOCK;
        let chunk = &rays[start..(start + BLOCK).min(rays.len())];
        let mut b = Block {
            invalid: 0,
            hits: 0,
            mism: vec![0; n],
            examples: vec![Vec::new(); n],
            steps: vec![Vec::with_capacity(chunk.len()); n],
            valid: Vec::with_capacity(chunk.len()),
        };
        for (k, ray) in chunk.iter().enumerate() {
            let index = start + k;
            let Ok(r) = caster.prepare(ray, t_max) else {
                b.invalid += 1;
                b.valid.push(false);
                b.steps.iter_mut().for_each(|s| s.push(0));
                continue;
            };
            b.valid.push(true);
            let v = caster.trace(Mode::V, &r, index);
            b.hits += u64::from(v.hit.is_some());
            for (mi, &m) in MODES.iter().enumerate() {
                let got = if m == Mode::V { v } else { caster.trace(m, &r, index) };
                if got.hit != v.hit {
                    b.mism[mi] += 1;
                    if b.examples[mi].len() < EXAMPLES {
                        b.examples[mi].push(Example { index, expected: v.hit, actual: got.hit });
                    }
                }
                b.steps[mi].push(u32::try_from(got.steps.total()).unwrap_or(u32::MAX));
            }
        }
        b
    });
    let mut out = Comparison {
        rays: rays.len() as u64,
        invalid: 0,
        hits: 0,
        modes: Vec::new(),
        per_ray: Vec::new(),
        valid: Vec::with_capacity(rays.len()),
    };
    let mut mism = vec![0u64; n];
    let mut examples: Vec<Vec<Example>> = vec![Vec::new(); n];
    let mut steps: Vec<Vec<u32>> = vec![Vec::with_capacity(rays.len()); n];
    for b in blocks {
        out.invalid += b.invalid;
        out.hits += b.hits;
        out.valid.extend_from_slice(&b.valid);
        for mi in 0..n {
            mism[mi] += b.mism[mi];
            for e in &b.examples[mi] {
                if examples[mi].len() < EXAMPLES {
                    examples[mi].push(e.clone());
                }
            }
            steps[mi].extend_from_slice(&b.steps[mi]);
        }
    }
    for (mi, &mode) in MODES.iter().enumerate() {
        let valid: Vec<u32> =
            steps[mi].iter().zip(&out.valid).filter(|(_, v)| **v).map(|(s, _)| *s).collect();
        out.modes.push(ModeResult {
            mode,
            mismatches: mism[mi],
            examples: std::mem::take(&mut examples[mi]),
            steps: StepStats::of(&valid),
        });
    }
    out.per_ray = steps;
    out
}

fn hit_json(h: &Option<VoxelHit>) -> Json {
    match h {
        None => Json::Null,
        Some(h) => ObjBuilder::new()
            .put("voxel", Json::Arr(h.voxel.to_array().iter().map(|&x| Json::i64(x as i64)).collect()))
            .put("face", Json::u64(h.face as u64))
            .put("t_bits", Json::str(format!("{:#010x}", h.t.to_bits())))
            .build(),
    }
}

/// JSON of a step statistic.
pub fn steps_json(s: &StepStats) -> Json {
    ObjBuilder::new()
        .put("count", Json::u64(s.count))
        .put("mean", crate::record::num(s.mean))
        .put("p99", Json::u64(s.p99))
        .put("max", Json::u64(s.max))
        .build()
}

impl Comparison {
    /// JSON of the comparison.
    pub fn to_json(&self) -> Json {
        let modes = self
            .modes
            .iter()
            .map(|m| {
                ObjBuilder::new()
                    .put("mode", Json::str(m.mode.name()))
                    .put("mismatches", Json::u64(m.mismatches))
                    .put(
                        "examples",
                        Json::Arr(
                            m.examples
                                .iter()
                                .map(|e| {
                                    ObjBuilder::new()
                                        .put("index", Json::u64(e.index as u64))
                                        .put("expected", hit_json(&e.expected))
                                        .put("actual", hit_json(&e.actual))
                                        .build()
                                })
                                .collect(),
                        ),
                    )
                    .put("steps", steps_json(&m.steps))
                    .build()
            })
            .collect();
        ObjBuilder::new()
            .put("rays", Json::u64(self.rays))
            .put("invalid", Json::u64(self.invalid))
            .put("hits_v", Json::u64(self.hits))
            .put("mismatches_total", Json::u64(self.total_mismatches()))
            .put("modes", Json::Arr(modes))
            .build()
    }
}

/// JSON of an oracle report.
pub fn oracle_json(r: &OracleReport) -> Json {
    ObjBuilder::new()
        .put("rays", Json::u64(r.rays))
        .put("invalid", Json::u64(r.invalid))
        .put("hits_v", Json::u64(r.hits_v))
        .put("hits_oracle", Json::u64(r.hits_oracle))
        .put("tied", Json::u64(r.tied))
        .put("mismatches_tied", Json::u64(r.mismatches_tied))
        .put("mismatches_untied", Json::u64(r.mismatches_untied))
        .put(
            "examples_untied",
            Json::Arr(r.examples_untied.iter().map(|e| Json::u64(e.index as u64)).collect()),
        )
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worlds::tiny_world;
    use vx_raycast::compare_modes_with;

    /// A test-only wrapper that returns a wrong hit for one (mode, ray index); never used in
    /// production code.
    struct Planted<'t, 'v> {
        inner: &'t Tracer<'v, vx_voxel::VoxelWorld>,
        mode: Mode,
        index: usize,
    }

    impl Caster for Planted<'_, '_> {
        fn prepare(&self, ray: &Ray, t_max: f32) -> Result<PreparedRay, CastError> {
            self.inner.prepare(ray, t_max)
        }
        fn trace(&self, mode: Mode, r: &PreparedRay, index: usize) -> Traced {
            let mut t = self.inner.trace(mode, r);
            if mode == self.mode && index == self.index {
                t.hit = Some(VoxelHit { voxel: vx_core::IVec3::new(-77, -77, -77), face: 0, t: 1.0 });
            }
            t
        }
    }

    fn rays(world: &vx_voxel::VoxelWorld) -> Vec<Ray> {
        let views = crate::views::box_views(world, 59.0);
        let mut cam = views[1].gate2_camera();
        cam.width = 48;
        cam.height = 40;
        let mut rays = cam.rays();
        rays.extend(vx_raycast::adversarial_rays(&world.extent(), 3, 300));
        rays
    }

    #[test]
    fn own_loop_equals_the_crate_comparison() {
        let world = tiny_world();
        let tracer = Tracer::new(&world);
        let jobs = JobSystem::new(2);
        let rays = rays(&world);
        for t in [f32::INFINITY, 7.5, 0.0] {
            let mine = compare(&tracer, &jobs, &rays, t);
            let theirs = compare_modes_with(&tracer, &jobs, &rays, t);
            assert_eq!(mine.rays, theirs.rays);
            assert_eq!(mine.invalid, theirs.invalid);
            assert_eq!(mine.hits, theirs.hits);
            assert!(mine.hits > 0, "the tiny world must stop some rays");
            for m in &mine.modes {
                let s = theirs.mode(m.mode).expect("every mode is supported");
                assert_eq!(m.mismatches, 0);
                assert_eq!(m.mismatches, s.mismatches);
                assert_eq!(m.steps, s.steps, "{:?}", m.mode);
            }
        }
    }

    #[test]
    fn a_planted_mismatch_is_reported_with_its_index_and_mode() {
        let world = tiny_world();
        let tracer = Tracer::new(&world);
        let jobs = JobSystem::new(3);
        let rays = rays(&world);
        // Ray 1500 lies in the second block; plant in mode C.
        let planted = Planted { inner: &tracer, mode: Mode::C, index: 1500 };
        let rep = compare(&planted, &jobs, &rays, f32::INFINITY);
        assert_eq!(rep.total_mismatches(), 1);
        let c = rep.modes.iter().find(|m| m.mode == Mode::C).unwrap();
        assert_eq!(c.mismatches, 1);
        assert_eq!(c.examples.len(), 1);
        assert_eq!(c.examples[0].index, 1500);
        assert_eq!(c.examples[0].actual.unwrap().voxel, vx_core::IVec3::new(-77, -77, -77));
        for m in rep.modes.iter().filter(|m| m.mode != Mode::C) {
            assert_eq!(m.mismatches, 0, "{:?}", m.mode);
        }
        // The JSON carries it.
        let j = rep.to_json();
        assert_eq!(j.get("mismatches_total").and_then(Json::as_u64), Some(1));
    }
}
