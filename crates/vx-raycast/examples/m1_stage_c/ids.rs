//! B-ID-1's CPU part (ADR 0006, c-gpu F2): with a static camera, history-rejected pixels after
//! an edit must lie within the screen area of the changed bricks plus one brick.
//!
//! Per view, up to four 1 m blasts (sphere carves of radius 40 voxels, `MatFilter::Any`) at the
//! voxels seen by pixels (W/2, H/2), (W/4, H/2), (3W/4, H/2) and (W/2, 3H/4) of the 960 × 544
//! image (a pixel that sees nothing is skipped). Before and after each blast every pixel is cast
//! in mode B; a pixel's history key is (brick id, generation) of the brick it sees. Generations
//! are counted here from `EditReport::changed` (one bump per apply that changes the brick):
//! the store's own generation accessor is reserved for vx-epoch. A pixel is **rejected** unless
//! it misses both times or sees bricks with equal id and generation. A rejected pixel is
//! **allowed** when the brick it sees before or after lies within Chebyshev distance 1 (in
//! bricks) of a changed brick. The whole-chunk scheme (every brick of a touched chunk gets a
//! new id) is reported as context: it rejects every pixel that sees a touched chunk.
//!
//! Deferred to a GPU (M3): reprojection under camera motion, VSRC tiles reset, upload bytes and
//! allocator operations per frame.

use std::collections::{BTreeMap, BTreeSet};
use vx_bench::json::{Json, ObjBuilder};
use vx_core::{I64Vec3, IVec3};
use vx_jobs::{Chunking, JobSystem};
use vx_raycast::{Mode, PinholeCamera, Tracer};
use vx_voxel::n2::n2;
use vx_voxel::{ChunkKey, EditOp, EntryValue, MatFilter, Shape, VoxelWorld};

/// What a pixel sees: hit voxel, brick (absolute brick coordinates) and the brick's id.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Seen {
    /// The hit voxel.
    pub voxel: IVec3,
    /// Its brick.
    pub brick: [i32; 3],
    /// The brick's id.
    pub id: u32,
}

/// The id of the brick holding `v`.
pub fn brick_id(world: &VoxelWorld, v: IVec3) -> u32 {
    let key = ChunkKey::lod0(v.x >> 6, v.y >> 6, v.z >> 6);
    let bi = n2(((v.x >> 3) & 7) as usize, ((v.y >> 3) & 7) as usize, ((v.z >> 3) & 7) as usize);
    match world.chunk_entry(key).expect("hit inside the extent").value() {
        EntryValue::Uniform { base, .. } => base.0 + bi as u32,
        EntryValue::Node { .. } => {
            let n = world.chunk_node(key).expect("node");
            n.brick_ids()[n.masks().rank(bi)].0
        }
        _ => unreachable!("a hit lies in a non-empty chunk"),
    }
}

/// Casts every pixel in mode B.
pub fn render(world: &VoxelWorld, jobs: &JobSystem, cam: &PinholeCamera) -> Vec<Option<Seen>> {
    let tracer = Tracer::with_modes(world, &[Mode::B]);
    let rays = cam.rays();
    let rows = jobs.map_indices(rays.len().div_ceil(4096), Chunking::Len(1), |b| {
        rays[b * 4096..((b + 1) * 4096).min(rays.len())]
            .iter()
            .map(|r| {
                let h = tracer.cast(Mode::B, r, f32::INFINITY).ok().flatten()?;
                let v = h.voxel;
                Some(Seen { voxel: v, brick: [v.x >> 3, v.y >> 3, v.z >> 3], id: brick_id(world, v) })
            })
            .collect::<Vec<_>>()
    });
    rows.into_iter().flatten().collect()
}

/// Totals of the experiment.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IdTotals {
    /// Blasts applied.
    pub blasts: u64,
    /// Blasts skipped (pixel saw nothing).
    pub skipped: u64,
    /// Pixels compared (per blast, summed).
    pub pixels: u64,
    /// Changed bricks (summed).
    pub changed_bricks: u64,
    /// Rejected pixels.
    pub rejected: u64,
    /// Pixels in the allowed area (changed bricks plus one brick, before or after).
    pub allowed_area: u64,
    /// Rejected pixels outside the allowed area (must be 0).
    pub rejected_outside: u64,
    /// Pixels that see the same unchanged brick before and after but whose id differs (must be 0).
    pub unstable_ids: u64,
    /// Whole-chunk scheme: pixels that see a chunk holding a changed brick (before or after).
    pub chunk_scheme_rejected: u64,
}

impl IdTotals {
    /// JSON.
    pub fn to_json(&self) -> Json {
        ObjBuilder::new()
            .put("blasts", Json::u64(self.blasts))
            .put("blasts_skipped", Json::u64(self.skipped))
            .put("pixels_compared", Json::u64(self.pixels))
            .put("changed_bricks", Json::u64(self.changed_bricks))
            .put("rejected_pixels", Json::u64(self.rejected))
            .put("allowed_area_pixels", Json::u64(self.allowed_area))
            .put("rejected_outside_allowed_area", Json::u64(self.rejected_outside))
            .put("unstable_ids_of_unchanged_bricks", Json::u64(self.unstable_ids))
            .put("whole_chunk_scheme_rejected_pixels", Json::u64(self.chunk_scheme_rejected))
            .build()
    }
}

/// Compares two renders around one apply.
pub fn compare(
    before: &[Option<Seen>],
    after: &[Option<Seen>],
    changed: &BTreeSet<[i32; 3]>,
    gens_before: &BTreeMap<[i32; 3], u32>,
    gens_after: &BTreeMap<[i32; 3], u32>,
    t: &mut IdTotals,
) {
    let near = |b: [i32; 3]| {
        (-1..=1).any(|dz| {
            (-1..=1).any(|dy| (-1..=1).any(|dx| changed.contains(&[b[0] + dx, b[1] + dy, b[2] + dz])))
        })
    };
    let chunks: BTreeSet<[i32; 3]> = changed.iter().map(|b| b.map(|x| x >> 3)).collect();
    let generation = |m: &BTreeMap<[i32; 3], u32>, b: [i32; 3]| m.get(&b).copied().unwrap_or(0);
    for (b, a) in before.iter().zip(after) {
        t.pixels += 1;
        let rejected = match (b, a) {
            (None, None) => false,
            (Some(x), Some(y)) => {
                x.id != y.id || generation(gens_before, x.brick) != generation(gens_after, y.brick)
            }
            _ => true,
        };
        let allowed = b.is_some_and(|x| near(x.brick)) || a.is_some_and(|y| near(y.brick));
        t.rejected += u64::from(rejected);
        t.allowed_area += u64::from(allowed);
        t.rejected_outside += u64::from(rejected && !allowed);
        if let (Some(x), Some(y)) = (b, a) {
            t.unstable_ids += u64::from(x.brick == y.brick && !changed.contains(&x.brick) && x.id != y.id);
        }
        let in_chunk = |s: &Option<Seen>| s.is_some_and(|x| chunks.contains(&x.brick.map(|c| c >> 3)));
        t.chunk_scheme_rejected += u64::from(in_chunk(b) || in_chunk(a));
    }
}

/// The blast pixels of a `w` × `h` image.
fn targets(w: usize, h: usize) -> [(usize, usize); 4] {
    [(w / 2, h / 2), (w / 4, h / 2), (3 * w / 4, h / 2), (w / 2, 3 * h / 4)]
}

/// The 1 m carve at voxel `v`.
fn blast(v: IVec3) -> EditOp {
    let c = I64Vec3::new(v.x as i64 * 256 + 128, v.y as i64 * 256 + 128, v.z as i64 * 256 + 128);
    EditOp::carve(Shape::sphere(c, 40 * 256).expect("valid sphere"), MatFilter::Any)
}

/// Runs the blasts of every camera on `world` (mutates it).
pub fn run(world: &mut VoxelWorld, jobs: &JobSystem, cams: &[PinholeCamera], tick0: u64) -> IdTotals {
    let mut t = IdTotals::default();
    let mut gens: BTreeMap<[i32; 3], u32> = BTreeMap::new();
    let mut tick = tick0;
    for cam in cams {
        let (w, h) = (cam.width as usize, cam.height as usize);
        let mut before = render(world, jobs, cam);
        for (px, py) in targets(w, h) {
            let Some(s) = before[py * w + px] else {
                t.skipped += 1;
                continue;
            };
            let r = world.apply(tick, &[blast(s.voxel)]);
            tick += 6;
            let changed: BTreeSet<[i32; 3]> =
                r.report.changed.iter().map(|c| [c.key.x, c.key.y, c.key.z]).collect();
            let gens_before = gens.clone();
            for b in &changed {
                *gens.entry(*b).or_default() += 1;
            }
            let after = render(world, jobs, cam);
            compare(&before, &after, &changed, &gens_before, &gens, &mut t);
            t.blasts += 1;
            t.changed_bricks += changed.len() as u64;
            before = after;
        }
    }
    t
}

/// [`run`]'s blasts alone: the same carves at the same ticks, without the renders (the target
/// pixel's ray is cast in mode B on the world as it stands, as `run`'s render does). For
/// measurements that start from the world after B-ID-1 (the budget storm). Returns (applied,
/// skipped).
pub fn blasts_only(world: &mut VoxelWorld, cams: &[PinholeCamera], tick0: u64) -> (u64, u64) {
    let (mut applied, mut skipped) = (0, 0);
    let mut tick = tick0;
    for cam in cams {
        let (w, h) = (cam.width as usize, cam.height as usize);
        let rays = cam.rays();
        for (px, py) in targets(w, h) {
            let hit =
                Tracer::with_modes(&*world, &[Mode::B]).cast(Mode::B, &rays[py * w + px], f32::INFINITY);
            let Some(h) = hit.ok().flatten() else {
                skipped += 1;
                continue;
            };
            world.apply(tick, &[blast(h.voxel)]);
            tick += 6;
            applied += 1;
        }
    }
    (applied, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(b: [i32; 3], id: u32) -> Option<Seen> {
        Some(Seen { voxel: IVec3::new(b[0] * 8, b[1] * 8, b[2] * 8), brick: b, id })
    }

    #[test]
    fn rejection_and_allowed_area_on_hand_made_pixels() {
        let changed: BTreeSet<[i32; 3]> = [[10, 2, 10]].into_iter().collect();
        let g0 = BTreeMap::new();
        let g1: BTreeMap<[i32; 3], u32> = [([10, 2, 10], 1)].into_iter().collect();
        let before = [
            seen([10, 2, 10], 5), // changed brick, same id, generation bumped: rejected, allowed
            seen([11, 3, 9], 6),  // neighbour of the changed brick, sees through to (12, 3, 9)
            seen([30, 2, 30], 7), // far away, unchanged
            None,                 // sky
            seen([30, 2, 31], 8), // far away, id changed without a change: rejected outside
        ];
        let after =
            [seen([10, 2, 10], 5), seen([12, 3, 9], 9), seen([30, 2, 30], 7), None, seen([30, 2, 31], 99)];
        let mut t = IdTotals::default();
        compare(&before, &after, &changed, &g0, &g1, &mut t);
        assert_eq!(t.pixels, 5);
        assert_eq!(t.rejected, 3);
        assert_eq!(t.allowed_area, 2);
        assert_eq!(t.rejected_outside, 1);
        assert_eq!(t.unstable_ids, 1);
        // Chunk (1, 0, 1) holds the changed brick: pixels 0 and 1 see it.
        assert_eq!(t.chunk_scheme_rejected, 2);
    }

    #[test]
    fn blasts_on_the_tiny_world_reject_only_near_changed_bricks() {
        let mut w = crate::worlds::tiny_world();
        let jobs = JobSystem::new(2);
        let views = crate::views::box_views(&w, 59.0);
        let cams: Vec<PinholeCamera> = views
            .iter()
            .take(2)
            .map(|v| {
                let mut c = v.aadf_camera();
                (c.width, c.height) = (64, 36);
                c
            })
            .collect();
        let mut w2 = w.clone();
        let t = run(&mut w, &jobs, &cams, 0);
        // The blasts alone give the same world (the budget storm starts from it).
        assert_eq!(blasts_only(&mut w2, &cams, 0), (t.blasts, t.skipped));
        assert_eq!(w2.content_hash(), w.content_hash());
        assert!(t.blasts >= 2);
        assert!(t.rejected > 0);
        assert_eq!(t.rejected_outside, 0);
        assert_eq!(t.unstable_ids, 0);
        assert!(t.chunk_scheme_rejected > 0);
    }
}
