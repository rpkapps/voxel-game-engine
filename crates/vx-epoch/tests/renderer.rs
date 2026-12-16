//! ADR 0021 Verification V15 (M1's form of B-ATOM-1): a simulated renderer with a byte budget
//! per frame follows C1–C6 on a W-TG sub-extent (`vx-fixtures`' default-test sub-box) with
//! DS1-like blasts (sphere carves of radius 8–80 voxels, DS1's r = 2 m at 40 voxels/m, and
//! rebuilding fills), at most 3 applies per tick, two frames per tick (120 Hz frames, 60 Hz
//! ticks), single-threaded and deterministic.
//!
//! Its "GPU" is a `Mirror` (the reference consumer): a transition's simulated uploads take
//! `ceil(bytes / budget)` frames, and the switch applies it (C4). In every frame the shown
//! mirror equals S(t) of the reference for its own t (I1). The renderer stalls twice for more
//! than retention (no poll for 70 ticks), meets `Lagged`, drops its transitions, takes or
//! requests an image and restarts (C6), showing its old state until the image's uploads are
//! resident. It runs twice: with A_max unset, where every resync uploads the whole image; and
//! with A_max = 3, where the resyncs skip at least one brick, and every skipped brick (equal key,
//! id and generation in the shown state and the image) is checked to have the image's content.
//!
//! Upload bytes (a model, not a GPU measurement): a brick's payload bytes plus 8 per `changed`
//! record and per entry, 4 per `retired` and `kept` record.

mod common;

use common::{mirror_state_digest, world_state_digest};
use vx_core::{I64Vec3, IVec3, Rng};
use vx_epoch::consumer::{AtomicPoll, upload_skip_allowed};
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::epoch_reference::{Mirror, MirrorContent};
use vx_epoch::{AtomicConsumer, BrickContent, Epoch, EpochLog, EpochProducer};
use vx_fixtures::{Fixture, FixtureId};
use vx_jobs::JobSystem;
use vx_voxel::{EditOp, Extent, MatFilter, Shape, VoxelQuery, VoxelWorld};

/// Bytes uploaded per frame.
const BUDGET: u64 = 48 * 1024;
const TICKS: u64 = 260;
/// Ticks at which the renderer stalls for STALL ticks (more than the 64 retained).
const STALLS: [u64; 2] = [60, 170];
const STALL: u64 = 70;

fn sub_extent() -> Extent {
    Extent::from_chunks(IVec3::new(16, 0, 16), [2, 8, 2]).unwrap()
}

fn build() -> VoxelWorld {
    Fixture::canonical(FixtureId::WTg).build_region(sub_extent(), &JobSystem::new(0)).unwrap()
}

/// The highest non-empty voxel's y in column (x, z), if any.
fn surface(w: &VoxelWorld, x: i32, z: i32) -> Option<i32> {
    let e = w.extent();
    (e.min_voxel().y..=e.max_voxel().y).rev().find(|&y| w.material(IVec3::new(x, y, z)) != 0)
}

/// A tick's applies: 0–3, each one DS1-like blast or a rebuilding fill at the surface.
fn tick_ops(w: &VoxelWorld, rng: &mut Rng) -> Vec<Vec<EditOp>> {
    let e = w.extent();
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let n = rng.range_i32(0, 4);
    (0..n)
        .map(|_| {
            let x = rng.range_i32(lo.x, hi.x + 1);
            let z = rng.range_i32(lo.z, hi.z + 1);
            let y = surface(w, x, z).unwrap_or(lo.y + 64);
            let r = rng.range_i64(8, 81);
            let c = I64Vec3::new(x as i64 * 256 + 128, y as i64 * 256 + 128, z as i64 * 256 + 128);
            let s = Shape::sphere(c, 256 * r).unwrap();
            if rng.chance(0.6) {
                vec![EditOp::carve(s, MatFilter::Any)]
            } else {
                vec![EditOp::fill(s, 1 + rng.below_u32(9) as u16, MatFilter::Any).unwrap()]
            }
        })
        .collect()
}

/// The reference run: S(t) per tick and the op stream.
struct Reference {
    states: Vec<u64>,
    ops: Vec<Vec<Vec<EditOp>>>,
}

fn reference() -> Reference {
    let mut w = build();
    let mut p = EpochProducer::unlogged(&w, 0);
    let mut rng = Rng::new(15, 0, 0);
    let mut states = vec![world_state_digest(&w)];
    let mut ops = Vec::new();
    let mut edited = 0;
    for t in 1..=TICKS {
        let o = tick_ops(&w, &mut rng);
        for a in &o {
            let r = w.apply(t, a);
            p.add_apply(&r.delta, &w);
        }
        let e = p.finish_tick(t, &w);
        edited += (!e.voxel().changed().is_empty() || !e.voxel().retired().is_empty()) as u64;
        states.push(world_state_digest(&w));
        ops.push(o);
    }
    assert!(edited > TICKS / 2, "the blasts edit the world in most ticks ({edited} of {TICKS})");
    Reference { states, ops }
}

fn upload_bytes(e: &Epoch, skip: impl Fn(&vx_epoch::Changed) -> bool) -> (u64, u64) {
    let v = e.voxel();
    let mut bytes = 8 * v.entries().len() as u64 + 4 * (v.retired().len() + v.kept().len()) as u64;
    let mut skipped = 0;
    for c in v.changed() {
        if skip(c) {
            skipped += 1;
            continue;
        }
        bytes += 8 + v.payload(c).map_or(0, |p| p.len() as u64);
    }
    (bytes.max(1), skipped)
}

#[derive(Debug, Default, PartialEq, Eq)]
struct Outcome {
    frames: u64,
    switches: u64,
    resyncs: u64,
    restarts: u64,
    skipped_bricks: u64,
    image_bricks: u64,
    image_bytes_uploaded: u64,
    image_bytes_full: u64,
    frames_checked: u64,
    frames_before_first_switch: u64,
}

fn run(r: &Reference, a_max: Option<u64>) -> Outcome {
    let mut w = build();
    let log = EpochLog::new();
    let mut p = EpochProducer::new(&w, 0, log.clone());
    let mut c = AtomicConsumer::new(log.clone());
    let mut shown = Mirror::new(w.extent());
    let mut out = Outcome::default();
    // Uploads left for the frozen transition (None: nothing frozen or not yet measured).
    let mut left: Option<u64> = None;
    // (switch count, digest of the shown mirror after it).
    let mut shown_digest: Option<(u64, u64)> = None;
    for t in 1..=TICKS + 40 {
        if t <= TICKS {
            for a in &r.ops[t as usize - 1] {
                let res = w.apply(t, a);
                p.add_apply(&res.delta, &w);
            }
            p.finish_tick(t, &w);
        }
        for _frame in 0..2 {
            p.flush(&w);
            out.frames += 1;
            let stalled = STALLS.iter().any(|&s| t > s && t <= s + STALL);
            if !stalled {
                let before = c.stats().resyncs;
                let polled = c.poll();
                if c.stats().resyncs > before {
                    out.resyncs += 1;
                    left = None;
                }
                if polled != AtomicPoll::WaitingForImage {
                    if c.frozen().is_none() {
                        c.freeze();
                    }
                    if let Some(f) = c.frozen()
                        && left.is_none()
                    {
                        // Measure the frozen transition's uploads once (C3: it does not change).
                        let e = &f.transition;
                        let bytes = if f.restart && shown.to().is_some() {
                            let allowed = upload_skip_allowed(shown.to().unwrap(), e.to(), a_max);
                            let (bytes, skipped) = upload_bytes(e, |ch| {
                                let Some(b) = shown.brick(ch.key()) else { return false };
                                let skip = allowed && b.id == ch.id() && b.generation == ch.generation();
                                if skip {
                                    // C6: a skipped brick has the image's content.
                                    let same = match (&b.content, ch.content()) {
                                        (MirrorContent::Uniform(m), BrickContent::Uniform(n)) => *m == n,
                                        (MirrorContent::Payload(x), BrickContent::Payload { .. }) => {
                                            Some(x.as_slice()) == e.voxel().payload(ch)
                                        }
                                        _ => false,
                                    };
                                    assert!(same, "a skipped brick at {:?} differs from the image", ch.key());
                                }
                                skip
                            });
                            out.restarts += 1;
                            out.skipped_bricks += skipped;
                            out.image_bricks += e.voxel().changed().len() as u64;
                            out.image_bytes_uploaded += bytes;
                            out.image_bytes_full += upload_bytes(e, |_| false).0;
                            bytes
                        } else {
                            upload_bytes(e, |_| false).0
                        };
                        left = Some(bytes);
                    }
                    if let Some(l) = left {
                        let l = l.saturating_sub(BUDGET);
                        if l == 0 {
                            // C4: every upload is resident; switch.
                            let f = c.switch().expect("frozen");
                            if f.restart {
                                shown = Mirror::new(shown.extent());
                            }
                            shown.apply(&f.transition).unwrap();
                            out.switches += 1;
                            left = None;
                        } else {
                            left = Some(l);
                        }
                    }
                }
            }
            // I1: the shown state is S(t) for the renderer's own t, in every frame (its digest
            // is recomputed whenever a switch changed it).
            if let Some(st) = shown.to() {
                if shown_digest.is_none_or(|(t0, _)| t0 != out.switches) {
                    shown_digest = Some((out.switches, mirror_state_digest(&shown)));
                }
                assert_eq!(shown_digest.unwrap().1, r.states[st as usize], "frame {}: S({st})", out.frames);
                out.frames_checked += 1;
            } else {
                out.frames_before_first_switch += 1;
            }
        }
    }
    assert_eq!(shown.to(), Some(TICKS), "the renderer caught up after the last tick");
    out
}

#[test]
fn v15_simulated_renderer_a_max_unset_and_3() {
    let r = reference();
    let unset = run(&r, None);
    let three = run(&r, Some(3));
    for o in [&unset, &three] {
        assert_eq!(o.resyncs, 2, "{o:?}: one resync per stall");
        assert_eq!(o.restarts, 2, "{o:?}: both restarts uploaded an image over a shown state");
        assert_eq!(o.frames_checked + o.frames_before_first_switch, o.frames);
        // I(0)'s uploads take ceil(bytes / BUDGET) frames before the first switch.
        assert!(o.frames_before_first_switch >= 1 && o.frames_before_first_switch < 40, "{o:?}");
    }
    // A_max unset: every resync uploads the whole image.
    assert_eq!(unset.skipped_bricks, 0);
    assert_eq!(unset.image_bytes_uploaded, unset.image_bytes_full);
    // A_max = 3: the resyncs skip bricks (each checked above), so they upload less.
    assert!(three.skipped_bricks >= 1, "{three:?}");
    assert!(three.image_bytes_uploaded < three.image_bytes_full);
    println!("V15 A_max unset: {unset:?}");
    println!("V15 A_max = 3:   {three:?}");
}
