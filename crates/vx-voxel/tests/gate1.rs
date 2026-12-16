//! M1 gate 1 (ADR 0020 Verification): `VoxelWorld` against the dense reference of
//! `tests/common` over random ops, comparing after **every batch** the content (bricks the batch
//! touched, plus the whole world every few batches and at the end of each segment), the
//! `EditReport`, the `PresentationDelta` (ids and generations against the reference's §6 model,
//! `changed_entries` against its §4/§5 model), every chunk entry (kind, `edit_version` read from
//! the serialised blob, AADF nibbles, ids) and the logical stream and `content_hash` against a
//! from-scratch rebuild of the reference content.
//!
//! The full run (10⁶ ops) is `#[ignore]` in debug builds and runs with
//! `cargo test -p vx-voxel --release -- --include-ignored`; a smaller run is not ignored.

mod common;

use common::{DenseRef, OpGen, check_result, terrain};
use vx_core::{IVec3, Rng};
use vx_voxel::{ApplyOptions, ChunkOrder, EditOp, Extent, VoxelWorld};

/// The gate world: 3 × 3 × 2 chunks; the y = −1 layer is Uniform stone, the y = 0 layer holds
/// the terrain surface (Nodes), the y = 1 layer is Empty sky except one chunk with a pillar.
fn gate_extent() -> Extent {
    Extent::from_chunks(IVec3::new(-1, -1, -1), [3, 3, 2]).unwrap()
}

#[derive(Default, Debug)]
struct Totals {
    ops: u64,
    batches: u64,
    segments: u64,
    changed_bricks: u64,
    retired: u64,
    allocated: u64,
    changed_entries: u64,
    /// Sum over the sampled states of the raw-mode bricks present (coverage only).
    raw_bricks_seen: u64,
}

fn batch_len(rng: &mut Rng) -> usize {
    match rng.below_u32(10) {
        0..3 => 1 + rng.below_u32(4) as usize,
        3..8 => 5 + rng.below_u32(196) as usize,
        _ => 200 + rng.below_u32(1301) as usize,
    }
}

/// Runs `total_ops` random ops in segments of `segment_ops` ops (each segment starts from a
/// fresh build of a shifted terrain) and panics on the first mismatch.
fn run_gate(seed: u64, total_ops: u64, segment_ops: u64, full_every: u64) -> Totals {
    let extent = gate_extent();
    let gen_ = OpGen::for_extent(&extent);
    let mut rng = Rng::new(seed, 0, 0);
    let mut t = Totals::default();
    let mut tick = 0u64;
    while t.ops < total_ops {
        let s = t.segments as i32;
        let shift = [s * 17, 0, s * 29];
        let content = move |p: [i32; 3]| terrain([p[0] + shift[0], p[1], p[2] + shift[2]]);
        let mut world = VoxelWorld::build(extent, &|p: IVec3| content(p.to_array())).unwrap();
        let mut reference = DenseRef::new(&extent, &content);
        reference.check_world(&world, &format!("seed {seed} segment {s} build"));
        let seg_end = (t.ops + segment_ops).min(total_ops);
        let mut seg_batches = 0u64;
        while t.ops < seg_end {
            let len = batch_len(&mut rng).min((seg_end - t.ops) as usize);
            let ops: Vec<EditOp> = gen_.batch(&mut rng, len);
            tick += 1;
            let opts = ApplyOptions {
                threads: 1 + rng.below_u32(3) as usize,
                chunk_order: match rng.below_u32(3) {
                    0 => ChunkOrder::Morton,
                    1 => ChunkOrder::Reversed,
                    _ => ChunkOrder::Shuffled(rng.next_u64()),
                },
            };
            let ctx = format!("seed {seed} segment {s} tick {tick}");
            let res = world.apply_with(tick, &ops, &opts);
            let want = reference.apply(&ops);
            check_result(&res, &want, tick, &ctx);
            reference.check_bricks(&world, &reference.touched_bricks(), &ctx);
            let changed_chunks: Vec<usize> =
                want.changed.iter().map(|(k, _)| reference.chunk_index(&k.chunk()).unwrap()).collect();
            reference.check_entries(&world, &|ci| changed_chunks.contains(&ci), &ctx);
            reference.check_hash(&world, &ctx);
            seg_batches += 1;
            if seg_batches.is_multiple_of(full_every) {
                reference.check_content(&world, &ctx);
                t.raw_bricks_seen += world.stats().raw_mode_bricks;
            }
            t.ops += ops.len() as u64;
            t.batches += 1;
            t.changed_bricks += want.changed.len() as u64;
            t.retired += want.retired.len() as u64;
            t.allocated += want.allocated.len() as u64;
            t.changed_entries += want.changed_entries.len() as u64;
        }
        let ctx = format!("seed {seed} segment {s} end");
        reference.check_world(&world, &ctx);
        assert_eq!(world.content_hash(), reference.rebuilt_hash_full(), "{ctx}: full rebuild hash");
        t.raw_bricks_seen += world.stats().raw_mode_bricks;
        t.segments += 1;
    }
    t
}

/// A short gate run that is part of every `cargo test`.
#[test]
fn gate1_short() {
    let t = run_gate(0x5EED_0001, 1_500, 500, 8);
    assert_eq!(t.ops, 1_500);
    println!("gate1_short: {t:?}");
}

/// **Gate 1:** 10⁶ random ops, 0 mismatches. Seed 0x5EED_0020, 20 segments of 50,000 ops.
#[test]
#[cfg_attr(debug_assertions, ignore = "10^6 ops: run with --release -- --include-ignored")]
fn gate1_one_million_ops() {
    let t = run_gate(0x5EED_0020, 1_000_000, 50_000, 16);
    assert_eq!(t.ops, 1_000_000);
    println!("gate1: 0 mismatches over {} ops: {t:?}", t.ops);
}
