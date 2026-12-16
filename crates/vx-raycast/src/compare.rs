//! Mode-against-mode and mode-V-against-oracle comparisons over ray sets (ADR 0020 §11 and the
//! M1 gate 2 / B-ORACLE-1 checks), with step statistics.
//!
//! Rays are processed in blocks of [`BLOCK_RAYS`] on a `vx_jobs::JobSystem`; each block is a pure
//! function of its rays, and blocks are combined in block order, so a report never depends on
//! the worker count or the schedule (tested with 0–3 workers and schedule fuzzing).

use crate::canonical::Traced;
use crate::modes::{Mode, Tracer};
use crate::oracle::{OracleOutcome, oracle_prepared};
use crate::ray::{PreparedRay, Ray, VoxelHit};
use vx_jobs::{Chunking, JobSystem};
use vx_voxel::VoxelGridView;

/// The number of mismatching rays kept as examples per mode (the first ones in ray order).
pub const MAX_EXAMPLES: usize = 8;

/// Rays per parallel block.
pub const BLOCK_RAYS: usize = 1024;

/// One ray on which a mode differs from mode V.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mismatch {
    /// Index of the ray in the input slice.
    pub index: usize,
    /// The ray.
    pub ray: Ray,
    /// Mode V's result (`None`: Miss).
    pub expected: Option<VoxelHit>,
    /// The mode's result.
    pub actual: Option<VoxelHit>,
}

/// Statistics of a per-ray step count over the valid rays.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct StepStats {
    /// Number of rays.
    pub count: u64,
    /// Sum over the rays.
    pub sum: u64,
    /// `sum / count` (0 for no rays).
    pub mean: f64,
    /// The value at index `(count − 1)·99 / 100` (integer division) of the ascending sort.
    pub p99: u64,
    /// The maximum.
    pub max: u64,
}

impl StepStats {
    /// Statistics of `values`.
    pub fn of(values: &[u32]) -> StepStats {
        if values.is_empty() {
            return StepStats::default();
        }
        let mut s = values.to_vec();
        s.sort_unstable();
        let n = s.len();
        let sum: u64 = s.iter().map(|&x| x as u64).sum();
        StepStats {
            count: n as u64,
            sum,
            mean: sum as f64 / n as f64,
            p99: s[(n - 1) * 99 / 100] as u64,
            max: s[n - 1] as u64,
        }
    }
}

/// One mode's comparison against mode V and its step statistics.
#[derive(Clone, Debug, PartialEq)]
pub struct ModeStats {
    /// The mode.
    pub mode: Mode,
    /// Rays whose result (voxel, face, bits of `t`, or Miss) differs from mode V's (0 for V).
    pub mismatches: u64,
    /// The first [`MAX_EXAMPLES`] mismatching rays, in ray order.
    pub examples: Vec<Mismatch>,
    /// `outer + inner` per ray.
    pub steps: StepStats,
    /// `outer` per ray.
    pub outer: StepStats,
    /// `inner` per ray.
    pub inner: StepStats,
}

/// The result of [`compare_modes`].
#[derive(Clone, Debug, PartialEq)]
pub struct ModeReport {
    /// Rays given.
    pub rays: u64,
    /// Rays rejected by validation (every mode shares the validation; they are not traced).
    pub invalid: u64,
    /// Valid rays on which mode V hits.
    pub hits: u64,
    /// Mode V first, then every other mode the tracer supports, in [`Mode::ALL`] order.
    pub modes: Vec<ModeStats>,
}

impl ModeReport {
    /// The statistics of `mode`, if it was compared.
    pub fn mode(&self, mode: Mode) -> Option<&ModeStats> {
        self.modes.iter().find(|m| m.mode == mode)
    }

    /// Mismatches summed over all modes.
    pub fn total_mismatches(&self) -> u64 {
        self.modes.iter().map(|m| m.mismatches).sum()
    }
}

struct ModeBlock {
    mismatches: u64,
    examples: Vec<Mismatch>,
    total: Vec<u32>,
    outer: Vec<u32>,
    inner: Vec<u32>,
}

struct Block {
    invalid: u64,
    hits: u64,
    modes: Vec<ModeBlock>,
}

/// [`compare_modes_with`] on a [`Tracer::new`] tracer (every mode) and a job system with
/// `vx_jobs::recommended_workers()` workers.
pub fn compare_modes<V: VoxelGridView + Sync + ?Sized>(view: &V, rays: &[Ray], t_max: f32) -> ModeReport {
    let tracer = Tracer::new(view);
    let jobs = JobSystem::new(vx_jobs::recommended_workers());
    compare_modes_with(&tracer, &jobs, rays, t_max)
}

/// Casts every ray in every mode the tracer supports and compares each mode with mode V
/// exactly (voxel, face and the bits of `t` after `canon`, or Miss).
pub fn compare_modes_with<V: VoxelGridView + Sync + ?Sized>(
    tracer: &Tracer<'_, V>,
    jobs: &JobSystem,
    rays: &[Ray],
    t_max: f32,
) -> ModeReport {
    let modes: Vec<Mode> = Mode::ALL.into_iter().filter(|&m| tracer.supports(m)).collect();
    let nblocks = rays.len().div_ceil(BLOCK_RAYS);
    let blocks = jobs.map_indices(nblocks, Chunking::Len(1), |bi| {
        let start = bi * BLOCK_RAYS;
        let chunk = &rays[start..(start + BLOCK_RAYS).min(rays.len())];
        let mut blk = Block {
            invalid: 0,
            hits: 0,
            modes: modes
                .iter()
                .map(|_| ModeBlock {
                    mismatches: 0,
                    examples: Vec::new(),
                    total: Vec::with_capacity(chunk.len()),
                    outer: Vec::with_capacity(chunk.len()),
                    inner: Vec::with_capacity(chunk.len()),
                })
                .collect(),
        };
        for (k, ray) in chunk.iter().enumerate() {
            let r = match tracer.prepare(ray, t_max) {
                Ok(r) => r,
                Err(_) => {
                    blk.invalid += 1;
                    continue;
                }
            };
            let reference = tracer.trace(Mode::V, &r);
            blk.hits += u64::from(reference.hit.is_some());
            for (mi, &m) in modes.iter().enumerate() {
                let got: Traced = if m == Mode::V { reference } else { tracer.trace(m, &r) };
                let mb = &mut blk.modes[mi];
                if got.hit != reference.hit {
                    mb.mismatches += 1;
                    if mb.examples.len() < MAX_EXAMPLES {
                        mb.examples.push(Mismatch {
                            index: start + k,
                            ray: *ray,
                            expected: reference.hit,
                            actual: got.hit,
                        });
                    }
                }
                mb.total.push(u32::try_from(got.steps.total()).unwrap_or(u32::MAX));
                mb.outer.push(got.steps.outer);
                mb.inner.push(got.steps.inner);
            }
        }
        blk
    });
    let mut invalid = 0;
    let mut hits = 0;
    let mut per: Vec<ModeBlock> = modes
        .iter()
        .map(|_| ModeBlock {
            mismatches: 0,
            examples: Vec::new(),
            total: Vec::new(),
            outer: Vec::new(),
            inner: Vec::new(),
        })
        .collect();
    for blk in blocks {
        invalid += blk.invalid;
        hits += blk.hits;
        for (acc, mb) in per.iter_mut().zip(blk.modes) {
            acc.mismatches += mb.mismatches;
            for e in mb.examples {
                if acc.examples.len() < MAX_EXAMPLES {
                    acc.examples.push(e);
                }
            }
            acc.total.extend_from_slice(&mb.total);
            acc.outer.extend_from_slice(&mb.outer);
            acc.inner.extend_from_slice(&mb.inner);
        }
    }
    ModeReport {
        rays: rays.len() as u64,
        invalid,
        hits,
        modes: modes
            .iter()
            .zip(per)
            .map(|(&mode, acc)| ModeStats {
                mode,
                mismatches: acc.mismatches,
                examples: acc.examples,
                steps: StepStats::of(&acc.total),
                outer: StepStats::of(&acc.outer),
                inner: StepStats::of(&acc.inner),
            })
            .collect(),
    }
}

/// One ray on which mode V and the oracle differ in voxel, face, or hit versus Miss.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OracleMismatch {
    /// Index of the ray in the input slice.
    pub index: usize,
    /// The ray.
    pub ray: Ray,
    /// Mode V's result.
    pub v: Option<VoxelHit>,
    /// The oracle's result.
    pub oracle: OracleOutcome,
}

/// The result of [`compare_oracle`].
#[derive(Clone, Debug, PartialEq)]
pub struct OracleReport {
    /// Rays given.
    pub rays: u64,
    /// Rays rejected by validation.
    pub invalid: u64,
    /// Valid rays on which mode V hits.
    pub hits_v: u64,
    /// Valid rays on which the oracle hits.
    pub hits_oracle: u64,
    /// Valid rays the oracle flags as tied.
    pub tied: u64,
    /// Tied rays on which mode V and the oracle differ (allowed).
    pub mismatches_tied: u64,
    /// Untied rays on which they differ (must be 0).
    pub mismatches_untied: u64,
    /// The first [`MAX_EXAMPLES`] untied mismatches, in ray order.
    pub examples_untied: Vec<OracleMismatch>,
    /// The first [`MAX_EXAMPLES`] tied mismatches, in ray order.
    pub examples_tied: Vec<OracleMismatch>,
}

/// [`compare_oracle_with`] with `vx_jobs::recommended_workers()` workers.
pub fn compare_oracle<V: VoxelGridView + Sync + ?Sized>(view: &V, rays: &[Ray], t_max: f32) -> OracleReport {
    let jobs = JobSystem::new(vx_jobs::recommended_workers());
    compare_oracle_with(view, &jobs, rays, t_max)
}

/// Mode V against the guarded f64 oracle: a mismatch is a different voxel, face, or hit versus
/// Miss (`t` is not compared); it is tied when the oracle flags the ray as tied.
pub fn compare_oracle_with<V: VoxelGridView + Sync + ?Sized>(
    view: &V,
    jobs: &JobSystem,
    rays: &[Ray],
    t_max: f32,
) -> OracleReport {
    let tracer = Tracer::with_modes(view, &[Mode::V]);
    let nblocks = rays.len().div_ceil(BLOCK_RAYS);
    let blocks = jobs.map_indices(nblocks, Chunking::Len(1), |bi| {
        let start = bi * BLOCK_RAYS;
        let chunk = &rays[start..(start + BLOCK_RAYS).min(rays.len())];
        let mut rep = OracleReport {
            rays: chunk.len() as u64,
            invalid: 0,
            hits_v: 0,
            hits_oracle: 0,
            tied: 0,
            mismatches_tied: 0,
            mismatches_untied: 0,
            examples_untied: Vec::new(),
            examples_tied: Vec::new(),
        };
        for (k, ray) in chunk.iter().enumerate() {
            let r: PreparedRay = match tracer.prepare(ray, t_max) {
                Ok(r) => r,
                Err(_) => {
                    rep.invalid += 1;
                    continue;
                }
            };
            let v = tracer.trace(Mode::V, &r).hit;
            let o = oracle_prepared(view, &r, tracer.bounds());
            rep.hits_v += u64::from(v.is_some());
            rep.hits_oracle += u64::from(o.hit.is_some());
            rep.tied += u64::from(o.tied);
            let same = v.map(|h| (h.voxel, h.face)) == o.hit;
            if !same {
                let m = OracleMismatch { index: start + k, ray: *ray, v, oracle: o };
                if o.tied {
                    rep.mismatches_tied += 1;
                    if rep.examples_tied.len() < MAX_EXAMPLES {
                        rep.examples_tied.push(m);
                    }
                } else {
                    rep.mismatches_untied += 1;
                    if rep.examples_untied.len() < MAX_EXAMPLES {
                        rep.examples_untied.push(m);
                    }
                }
            }
        }
        rep
    });
    let mut out = OracleReport {
        rays: 0,
        invalid: 0,
        hits_v: 0,
        hits_oracle: 0,
        tied: 0,
        mismatches_tied: 0,
        mismatches_untied: 0,
        examples_untied: Vec::new(),
        examples_tied: Vec::new(),
    };
    for b in blocks {
        out.rays += b.rays;
        out.invalid += b.invalid;
        out.hits_v += b.hits_v;
        out.hits_oracle += b.hits_oracle;
        out.tied += b.tied;
        out.mismatches_tied += b.mismatches_tied;
        out.mismatches_untied += b.mismatches_untied;
        for e in b.examples_untied {
            if out.examples_untied.len() < MAX_EXAMPLES {
                out.examples_untied.push(e);
            }
        }
        for e in b.examples_tied {
            if out.examples_tied.len() < MAX_EXAMPLES {
                out.examples_tied.push(e);
            }
        }
    }
    out
}
