//! Independent reviewer's adversarial tests (AGENTS.md rule 8) for ADR 0020 §4–§8 and §10.
//!
//! Expectations here are computed **by hand** from the ADR text (the arithmetic is in the
//! comments) or by brute force written for this file, never by the crate's own algorithms. Where
//! a test compares against `tests/common`, it is the dense reference used by gate 1.

#![allow(clippy::needless_range_loop)]

mod common;

use std::collections::BTreeSet;

use common::{DenseRef, aadf_build, check_result, ref_morton};
use vx_core::{I64Vec3, IVec3, Rng};
use vx_voxel::{
    BrickId, BrickKey, ChunkKey, EditOp, EntryKind, EntryValue, Extent, MatFilter, MatSet, MaterialId, Shape,
    VoxelQuery, VoxelWorld, WorldSource,
};

fn bx(lo: [i32; 3], hi: [i32; 3]) -> Shape {
    Shape::voxel_box(IVec3::from(lo), IVec3::from(hi)).unwrap()
}

fn vox(p: [i32; 3]) -> Shape {
    bx(p, p.map(|v| v + 1))
}

fn fill(s: Shape, m: MaterialId) -> EditOp {
    EditOp::fill(s, m, MatFilter::Any).unwrap()
}

fn bk(x: i32, y: i32, z: i32) -> BrickKey {
    BrickKey::lod0(x, y, z)
}

fn edit_version(w: &VoxelWorld, ck: ChunkKey) -> u32 {
    let blob = w.chunk_blob(ck).expect("a Node chunk");
    u32::from_le_bytes(blob[8..12].try_into().unwrap())
}

type DeltaLists = (
    Vec<(BrickKey, u32, u16, u8)>,
    Vec<(BrickKey, u32)>,
    Vec<(BrickKey, u32)>,
    Vec<(BrickKey, u32)>,
    Vec<ChunkKey>,
);

fn delta_lists(r: &vx_voxel::ApplyResult) -> DeltaLists {
    let d = r.delta.for_vx_epoch_only();
    (
        d.changed.iter().map(|c| (c.key, c.id.0, c.generation, c.block_mask)).collect(),
        d.retired.iter().map(|&(k, id)| (k, id.0)).collect(),
        d.allocated.iter().map(|&(k, id)| (k, id.0)).collect(),
        d.exposure_changed.iter().map(|&(k, id)| (k, id.0)).collect(),
        d.changed_entries.to_vec(),
    )
}

// ------------------------------------------------------------------------------------------------
// §6 commit pass, §8 reports: a fully hand-computed scenario.
//
// Extent: chunks (0,0,0) and (1,0,0). Content:
//   voxel (1,1,1) = 4  -> brick (0,0,0), N2 index 0 in chunk 0
//   voxel (8,0,0) = 5  -> brick (1,0,0), N2 index 1
//   voxel (0,8,0) = 4  -> brick (0,1,0), N2 index 16 (local brick y = 1 -> 16 * y4)
//   chunk (1,0,0) all 9 -> Uniform
// Builder (§6): chunk (0,0,0) precedes (1,0,0) in Morton order. Chunk 0 is a Node, ids in N2 rank
// order: N2 0 -> 0, N2 1 -> 1, N2 16 -> 2. Chunk 1 takes the block 3..=514 (brick N2 i -> 3 + i).
// Every builder allocation sets generation 0 + 1 = 1.

fn scenario_source(p: IVec3) -> MaterialId {
    match p.to_array() {
        _ if p.x >= 64 => 9,
        [1, 1, 1] | [0, 8, 0] => 4,
        [8, 0, 0] => 5,
        _ => 0,
    }
}

#[test]
fn commit_pass_ids_generations_exposure_by_hand() {
    let e = Extent::from_chunks(IVec3::ZERO, [2, 1, 1]).unwrap();
    let mut w = VoxelWorld::build(e, &scenario_source).unwrap();
    let c0 = ChunkKey::lod0(0, 0, 0);
    let c1 = ChunkKey::lod0(1, 0, 0);
    assert_eq!(w.chunk_node(c0).unwrap().brick_ids(), &[BrickId(0), BrickId(1), BrickId(2)]);
    assert_eq!(w.chunk_entry(c1).unwrap().value(), EntryValue::Uniform { material: 9, base: BrickId(3) });

    // Apply 1, one batch:
    //   carve voxel (8,0,0)           -> brick (1,0,0) empties: retire id 1
    //   carve brick (64..72, 0..8, 0..8) -> brick (8,0,0) = chunk 1 N2 0 empties: retire id 3
    //   fill voxel (0,0,8) with 6     -> brick (0,0,1) appears
    //   fill voxel (32,0,0) with 7    -> brick (4,0,0) appears
    // Allocation in Morton order of the new keys: (0,0,1) has interleave bit 2 (z bit 0) = 4,
    // (4,0,0) has bit 6 (x bit 2) = 64, so (0,0,1) first. Lowest free first: (0,0,1) <- 1,
    // (4,0,0) <- 3. Both ids had generation 1, so both get 2.
    let ops = [
        EditOp::carve(vox([8, 0, 0]), MatFilter::Any),
        EditOp::carve(bx([64, 0, 0], [72, 8, 8]), MatFilter::Any),
        fill(vox([0, 0, 8]), 6),
        fill(vox([32, 0, 0]), 7),
    ];
    let r = w.apply(10, &ops);
    assert_eq!(r.report.tick, 10);
    assert_eq!(r.report.removed, vec![(5, 1), (9, 512)]);
    assert_eq!(r.report.added, vec![(6, 1), (7, 1)]);
    // Changed bricks in Morton order: (1,0,0) = 1, (0,0,1) = 4, (4,0,0) = 64, (8,0,0) = 512
    // (x bit 3 -> interleave bit 9). Single voxels at local (0,0,0) lie in N2 block 0 -> mask 1;
    // the emptied brick changed every block -> 0xFF.
    let changed: Vec<(BrickKey, u8)> = r.report.changed.iter().map(|c| (c.key, c.block_mask)).collect();
    assert_eq!(changed, vec![(bk(1, 0, 0), 1), (bk(0, 0, 1), 1), (bk(4, 0, 0), 1), (bk(8, 0, 0), 0xFF)]);
    // Exposure (conservative rule): occupancy changed in these face layers:
    //   (1,0,0): voxel local (0,0,0) -> -x, -y, -z: -x neighbour (0,0,0) is non-empty, unchanged
    //            -> listed; -y and -z neighbours lie outside the extent.
    //   (0,0,1): local (0,0,0) -> -z neighbour (0,0,0) (already listed); -x, -y outside.
    //   (4,0,0): local (0,0,0) -> -x neighbour (3,0,0) is empty -> not listed.
    //   (8,0,0): every layer -> +x (9,0,0), +y (8,1,0), +z (8,0,1) are non-empty (chunk 1);
    //            -x (7,0,0) is empty; -y, -z outside.
    // Morton: (0,0,0) = 0, (9,0,0) = 512 + 1 = 513, (8,1,0) = 512 + 2 = 514, (8,0,1) = 512 + 4.
    assert_eq!(r.report.exposure_changed, vec![bk(0, 0, 0), bk(9, 0, 0), bk(8, 1, 0), bk(8, 0, 1)]);
    let (dc, retired, allocated, exposure, entries) = delta_lists(&r);
    assert_eq!(dc, vec![(bk(0, 0, 1), 1, 2, 1), (bk(4, 0, 0), 3, 2, 1)]);
    assert_eq!(retired, vec![(bk(1, 0, 0), 1), (bk(8, 0, 0), 3)]);
    assert_eq!(allocated, vec![(bk(0, 0, 1), 1), (bk(4, 0, 0), 3)]);
    // Exposure ids: (0,0,0) -> 0; chunk 1 bricks keep B + i with B = 3: (9,0,0) is local
    // (1,0,0) -> N2 1 -> 4; (8,1,0) local (0,1,0) -> N2 16 -> 19; (8,0,1) local (0,0,1) -> N2 4
    // -> 7.
    assert_eq!(exposure, vec![(bk(0, 0, 0), 0), (bk(9, 0, 0), 4), (bk(8, 1, 0), 19), (bk(8, 0, 1), 7)]);
    // Chunk 1 went Uniform -> Node (listed); chunk 0 is a Node at both ends (never listed).
    assert_eq!(entries, vec![c1]);
    assert_eq!(edit_version(&w, c0), 1);
    assert_eq!(edit_version(&w, c1), 1);
    let ids1: Vec<u32> = w.chunk_node(c1).unwrap().brick_ids().iter().map(|i| i.0).collect();
    assert_eq!(ids1, (4..=514).collect::<Vec<u32>>(), "B + i for the 511 remaining bricks");
    // Chunk 0's side array in N2 rank order: N2 0 (0,0,0) -> 0, N2 4 (0,0,1) -> 1,
    // N2 16 (0,1,0) -> 2, N2 64 (4,0,0) -> 3.
    let n0 = w.chunk_node(c0).unwrap();
    assert_eq!(n0.brick_ids(), &[BrickId(0), BrickId(1), BrickId(2), BrickId(3)]);
    assert!(n0.masks().is_nonempty(4) && n0.masks().is_nonempty(64) && !n0.masks().is_nonempty(1));

    // Apply 2: a material-only change in a face layer (no occupancy change) bumps the generation
    // once and lists no exposure.
    let r = w.apply(11, &[EditOp::fill(vox([1, 1, 1]), 8, MatFilter::Only(MatSet::new([4]))).unwrap()]);
    assert_eq!(r.report.exposure_changed, vec![]);
    let (dc, retired, allocated, exposure, entries) = delta_lists(&r);
    assert_eq!(dc, vec![(bk(0, 0, 0), 0, 2, 1)]);
    assert!(retired.is_empty() && allocated.is_empty() && exposure.is_empty() && entries.is_empty());
    assert_eq!(edit_version(&w, c0), 2);

    // Apply 3: an occupancy change strictly inside the brick (local (3,3,3), no face layer)
    // lists no exposure although every neighbour is non-empty or changed; a second voxel in the
    // +y layer (local (2,7,2)) lists the +y neighbour (0,1,0) only.
    let r = w.apply(12, &[fill(vox([3, 3, 3]), 4)]);
    assert_eq!(r.report.exposure_changed, vec![]);
    assert_eq!(delta_lists(&r).0, vec![(bk(0, 0, 0), 0, 3, 1)]);
    let r = w.apply(13, &[fill(vox([2, 7, 2]), 4)]);
    assert_eq!(r.report.exposure_changed, vec![bk(0, 1, 0)]);
    // local (2,7,2): block = 0 + 2*0 + 4*1 = 4 -> mask 1 << 4.
    assert_eq!(delta_lists(&r).0, vec![(bk(0, 0, 0), 0, 4, 1 << 4)]);
    assert_eq!(delta_lists(&r).3, vec![(bk(0, 1, 0), 2)]);

    // Apply 4: no free id left (1 and 3 were reused), so a new brick takes the high-water mark
    // 515 with generation 0 + 1.
    let r = w.apply(14, &[fill(vox([16, 0, 0]), 2)]);
    assert_eq!(delta_lists(&r).2, vec![(bk(2, 0, 0), 515)]);
    assert_eq!(delta_lists(&r).0, vec![(bk(2, 0, 0), 515, 1, 1)]);
    // An empty batch changes nothing and still reports its tick.
    let r = w.apply(15, &[]);
    assert_eq!(r.report.tick, 15);
    assert!(r.report.changed.is_empty() && delta_lists(&r).4.is_empty());
}

// ------------------------------------------------------------------------------------------------
// §6 generations wrap: a pair (id, generation) recurs only after 65,536 changes to one id.

#[test]
#[cfg_attr(debug_assertions, ignore = "65,536 applies: run with --release -- --include-ignored")]
fn generation_wraps_after_65536_net_changes() {
    let e = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
    let src = |p: IVec3| if p == IVec3::new(2, 3, 4) || p == IVec3::new(20, 3, 4) { 2 } else { 0 };
    let mut w = VoxelWorld::build(e, &src).unwrap();
    let key = bk(0, 0, 0);
    let c0 = ChunkKey::lod0(0, 0, 0);
    // Builder: brick (0,0,0) id 0 and brick (2,0,0) id 1, generation 1. Voxel (2,3,4) is local
    // (2,3,4): bx = 0, bz = 1, by = 0 -> N2 block 0 + 2 * 1 + 4 * 0 = 2 -> block mask 1 << 2.
    let mut gen_now = 1u16;
    for k in 1..=65_536u32 {
        let (from, to) = if k % 2 == 1 { (2, 3) } else { (3, 2) };
        let op = EditOp::fill(vox([2, 3, 4]), to, MatFilter::Only(MatSet::new([from]))).unwrap();
        let r = w.apply(k as u64, &[op]);
        gen_now = gen_now.wrapping_add(1);
        let (dc, retired, allocated, _, _) = delta_lists(&r);
        assert_eq!(dc, vec![(key, 0, gen_now, 1 << 2)], "apply {k}");
        assert!(retired.is_empty() && allocated.is_empty());
        if k == 65_535 {
            assert_eq!(gen_now, 0, "wraps through 0");
        }
    }
    // 65,536 net changes: (id 0, generation 1) recurs, exactly as documented.
    assert_eq!(gen_now, 1);
    assert_eq!(edit_version(&w, c0), 65_536, "edit_version counts applies with a net change");
    // A net-zero apply (change and restore within one apply) bumps nothing.
    let r = w.apply(
        70_000,
        &[
            EditOp::fill(vox([2, 3, 4]), 9, MatFilter::Any).unwrap(),
            EditOp::fill(vox([2, 3, 4]), 2, MatFilter::Any).unwrap(),
        ],
    );
    assert!(r.report.changed.is_empty());
    assert_eq!(edit_version(&w, c0), 65_536);
    // Retire and re-allocate the same id: the generation continues from 1 to 2 (never reset).
    let r = w.apply(70_001, &[EditOp::carve(vox([2, 3, 4]), MatFilter::Any)]);
    assert_eq!(delta_lists(&r).1, vec![(key, 0)]);
    let r = w.apply(70_002, &[fill(vox([2, 3, 4]), 5)]);
    assert_eq!(delta_lists(&r).0, vec![(key, 0, 2, 1 << 2)]);
}

// ------------------------------------------------------------------------------------------------
// §4/§7 extents at the ends of the i32 range against the dense reference.

/// Content that does not overflow anywhere in i32 (wrapping arithmetic only).
fn extreme_content(p: [i32; 3]) -> MaterialId {
    let h = (p[0] as u32).wrapping_mul(0x9E37_79B1)
        ^ (p[1] as u32).wrapping_mul(0x85EB_CA77)
        ^ (p[2] as u32).wrapping_mul(0xC2B2_AE3D);
    let h = h ^ (h >> 15);
    match h % 16 {
        0..7 => 0,
        7..13 => 1 + (h >> 8) as u16 % 3,
        _ => 300 + (h >> 8) as u16 % 400,
    }
}

/// Random valid ops near the corners of an extent that touches i32::MIN or i32::MAX, generated
/// in i64 so the generator itself never overflows; invalid shapes (AABB outside i32) are retried.
fn extreme_op(rng: &mut Rng, lo: [i64; 3], hi: [i64; 3]) -> EditOp {
    loop {
        let p: [i64; 3] = core::array::from_fn(|a| {
            let corner = if rng.next_bool() { lo[a] } else { hi[a] };
            (corner + rng.range_i64(-20, 21)).clamp(i32::MIN as i64, i32::MAX as i64)
        });
        let q8 = |v: i64, rng: &mut Rng| v * 256 + rng.range_i64(0, 256);
        let r = rng.range_i64(0, 14 * 256);
        let shape = match rng.below_u32(3) {
            0 => Shape::sphere(I64Vec3::new(q8(p[0], rng), q8(p[1], rng), q8(p[2], rng)), r),
            1 => {
                let a = I64Vec3::new(q8(p[0], rng), q8(p[1], rng), q8(p[2], rng));
                let d = I64Vec3::new(
                    rng.range_i64(-3000, 3001),
                    rng.range_i64(-3000, 3001),
                    rng.range_i64(-3000, 3001),
                );
                Shape::capsule(a, a + d, r / 2)
            }
            _ => {
                let s: [i64; 3] = core::array::from_fn(|_| rng.range_i64(1, 30));
                let min: [i64; 3] = core::array::from_fn(|a| (p[a] - s[a] / 2).max(i32::MIN as i64));
                let max: [i64; 3] = core::array::from_fn(|a| (min[a] + s[a]).min(i32::MAX as i64));
                Shape::voxel_box(
                    IVec3::new(min[0] as i32, min[1] as i32, min[2] as i32),
                    IVec3::new(max[0] as i32, max[1] as i32, max[2] as i32),
                )
            }
        };
        let Ok(shape) = shape else { continue };
        let filter = match rng.below_u32(3) {
            0 => MatFilter::Any,
            1 => MatFilter::Only(MatSet::new([0, 1, 2])),
            _ => MatFilter::Except(MatSet::new([3])),
        };
        return if rng.next_bool() {
            EditOp::carve(shape, filter)
        } else {
            EditOp::fill(shape, 1 + rng.below_u32(5) as u16, filter).unwrap()
        };
    }
}

#[test]
fn extents_at_the_ends_of_i32_against_reference() {
    // Chunk coordinates span -(2^25) ..= 2^25 - 1 (voxels i32::MIN ..= i32::MAX).
    let top = (1 << 25) - 2;
    let bottom = -(1 << 25);
    for (min, size) in [([top, bottom, top], [2, 1, 2]), ([bottom, top, bottom + 1], [1, 2, 2])] {
        let e = Extent::from_chunks(IVec3::from(min), size).unwrap();
        let (vlo, vhi) = (e.min_voxel().to_array(), e.max_voxel().to_array());
        assert!(vlo.contains(&i32::MIN) || vhi.contains(&i32::MAX));
        let mut w = VoxelWorld::build(e, &|p: IVec3| extreme_content(p.to_array())).unwrap();
        let mut r = DenseRef::new(&e, &extreme_content);
        r.check_world(&w, "extreme build");
        let mut rng = Rng::new(0xE87E, min[0] as u64, 0);
        let lo = vlo.map(|v| v as i64);
        let hi = vhi.map(|v| v as i64);
        let batches = if cfg!(debug_assertions) { 25 } else { 150 };
        for tick in 1..=batches {
            let n = 1 + rng.below_u32(12) as usize;
            let ops: Vec<EditOp> = (0..n).map(|_| extreme_op(&mut rng, lo, hi)).collect();
            let res = w.apply(tick, &ops);
            let want = r.apply(&ops);
            let ctx = format!("extent {min:?} tick {tick}");
            check_result(&res, &want, tick, &ctx);
            r.check_world(&w, &ctx);
        }
        // Queries at the very corners.
        for p in [vlo, vhi] {
            assert_eq!(w.material(IVec3::from(p)), r.get(p));
        }
    }
}

// ------------------------------------------------------------------------------------------------
// §5 AADF upkeep on grids larger than the cap (distances reach 15; the ±15 window matters).

struct ChunkGrid {
    min: IVec3,
    occ: Vec<bool>,
    d: [usize; 3],
}

impl WorldSource for ChunkGrid {
    fn material(&self, p: IVec3) -> MaterialId {
        self.chunk_hint(ChunkKey::from_voxel(0, p)).unwrap()
    }
    fn chunk_hint(&self, c: ChunkKey) -> Option<MaterialId> {
        let r = [(c.x - self.min.x) as usize, (c.y - self.min.y) as usize, (c.z - self.min.z) as usize];
        Some(self.occ[r[0] + self.d[0] * (r[1] + self.d[1] * r[2])] as MaterialId)
    }
}

#[test]
fn aadf_upkeep_on_large_sparse_grids_equals_rebuild() {
    for (d, density, seed) in [([41usize, 3, 37], 2u64, 1u64), ([36, 34, 2], 1, 2), ([33, 33, 33], 1, 3)] {
        let min = IVec3::new(-17, -2, 5);
        let n = d[0] * d[1] * d[2];
        let occ: Vec<bool> = (0..n).map(|i| vx_core::rng64(seed, i as u64, 0, 0) % 100 < density).collect();
        let e = Extent::from_chunks(min, d.map(|v| v as u32)).unwrap();
        let mut w = VoxelWorld::build(e, &ChunkGrid { min, occ: occ.clone(), d }).unwrap();
        let keys: Vec<ChunkKey> = (0..n).map(|i| e.chunk_at(i)).collect();
        let mut rng = Rng::new(seed, 7, 0);
        let steps = if cfg!(debug_assertions) { 12 } else { 80 };
        for step in 0..steps {
            let before: Vec<vx_voxel::ChunkEntry> = keys.iter().map(|&k| w.chunk_entry(k).unwrap()).collect();
            let mut ops = Vec::new();
            for _ in 0..1 + rng.below_u32(4) {
                let i = rng.below_u32(n as u32) as usize;
                let c = keys[i];
                let lo = [c.x * 64, c.y * 64, c.z * 64];
                // Remove a whole chunk, or add one voxel to it.
                ops.push(if rng.below_u32(2) == 0 {
                    EditOp::carve(bx(lo, lo.map(|v| v + 64)), MatFilter::Any)
                } else {
                    fill(vox([lo[0] + 7, lo[1] + 9, lo[2] + 11]), 3)
                });
            }
            let res = w.apply(step + 1, &ops);
            let after: Vec<vx_voxel::ChunkEntry> = keys.iter().map(|&k| w.chunk_entry(k).unwrap()).collect();
            let occ_now: Vec<bool> = after.iter().map(|e| e.kind() != EntryKind::Empty).collect();
            let port = aadf_build(&occ_now, d, 15);
            for i in 0..n {
                if let Some(dist) = after[i].aadf() {
                    assert_eq!(dist, port[i], "grid {d:?} step {step} chunk {:?}", keys[i]);
                }
            }
            // changed_entries = kind changes plus Empty-at-both-ends nibble changes, Morton order.
            let mut want: Vec<ChunkKey> = (0..n)
                .filter(|&i| {
                    before[i].kind() != after[i].kind()
                        || (before[i].kind() == EntryKind::Empty && before[i] != after[i])
                })
                .map(|i| keys[i])
                .collect();
            want.sort_by_key(|k| ref_morton(k.x, k.y, k.z));
            assert_eq!(delta_lists(&res).4, want, "grid {d:?} step {step}");
        }
        assert!(
            keys.iter().any(|&k| w.chunk_entry(k).unwrap().aadf().is_some_and(|a| a.contains(&15))),
            "grid {d:?} reaches the cap"
        );
    }
}

// ------------------------------------------------------------------------------------------------
// §8 the PresentationDelta is opaque: its Debug output carries no ids or generations.

#[test]
fn presentation_delta_debug_reveals_no_ids() {
    let e = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
    let mut w = VoxelWorld::new(e);
    // Allocate ids 0..=40 so the next id is a recognisable number.
    let ops: Vec<EditOp> = (0..41).map(|i| fill(vox([(i % 8) * 8, (i / 8) * 8, 0]), 3)).collect();
    w.apply(1, &ops);
    let r = w.apply(2, &[fill(vox([0, 0, 40]), 7777)]);
    let (dc, ..) = delta_lists(&r);
    assert_eq!(dc.len(), 1);
    let id = dc[0].1;
    assert_eq!(id, 41);
    let dbg = format!("{:?}", r.delta);
    assert!(!dbg.contains("41") && !dbg.contains("BrickId") && !dbg.contains("generation"), "{dbg}");
    let dbg = format!("{r:?}");
    assert!(!dbg.contains("BrickId") && !dbg.contains("generation"), "{dbg}");
}

// ------------------------------------------------------------------------------------------------
// §3/§4 strict decoders never panic on arbitrary bytes.

#[test]
fn decoders_never_panic_on_arbitrary_bytes() {
    let mut rng = Rng::new(0xF022, 0, 0);
    let mut accepted = 0u32;
    for case in 0..20_000 {
        let len = match case % 4 {
            0 => rng.below_u32(80) as usize,
            1 => rng.below_u32(1200) as usize,
            2 => 4 + 64 + rng.below_u32(64) as usize,
            _ => 144 + rng.below_u32(400) as usize,
        };
        let mut b: Vec<u8> = (0..len).map(|_| rng.next_u32() as u8).collect();
        // Bias towards plausible headers so the deeper checks are reached.
        if len >= 4 && rng.next_bool() {
            let plen = rng.below_u32(20);
            let code = rng.below_u32(8);
            let full = rng.below_u32(2);
            let h = plen | code << 8 | full << 11;
            b[..4].copy_from_slice(&h.to_le_bytes());
        }
        if let Ok(p) = vx_voxel::BrickPayload::decode(&b) {
            accepted += 1;
            assert_eq!(vx_voxel::encode_brick(&p.to_materials()), vx_voxel::EncodedBrick::Payload(b.clone()));
        }
        let _ = vx_voxel::BrickPayload::parse_trusted(&b);
        if len >= 16 && rng.next_bool() {
            b[..16].fill(0);
            if len >= 24 {
                // A small non-empty mask.
                b[16..24].copy_from_slice(&(rng.next_u64() & 0xF).to_le_bytes());
                for x in &mut b[24..len.min(144)] {
                    *x = 0;
                }
            }
        }
        let _ = vx_voxel::ChunkNode::decode(&b);
    }
    // Random bytes are essentially never canonical; the decoders' job here is not to panic.
    assert!(accepted < 20);
}

// ------------------------------------------------------------------------------------------------
// §10 overlap and material at random boxes in a world whose chunks hold every brick kind,
// against brute force over `material` (whose correctness the gate establishes).

#[test]
fn overlap_equals_brute_force_over_material_with_raw_and_full_bricks() {
    let e = Extent::from_chunks(IVec3::new(-1, 0, -1), [2, 1, 2]).unwrap();
    let src = |p: IVec3| -> MaterialId {
        let c = ChunkKey::from_voxel(0, p);
        match (c.x, c.z) {
            (-1, -1) => 6, // Uniform chunk
            (0, -1) => {
                // Raw-mode brick at brick (0,0,-8) (512 distinct materials), a full mixed brick
                // next to it, partial bricks elsewhere.
                let b = BrickKey::from_voxel(0, p);
                let l = (p & IVec3::splat(7)).to_array();
                if b == bk(0, 0, -8) {
                    1 + (l[0] + 8 * l[1] + 64 * l[2]) as u16
                } else if b == bk(1, 0, -8) {
                    1 + ((l[0] + l[1]) % 3) as u16
                } else if p.y < 5 + (p.x & 7) {
                    2
                } else {
                    0
                }
            }
            (-1, 0) => (p.y < 30) as MaterialId * 3,
            _ => 0,
        }
    };
    let w = VoxelWorld::build(e, &src).unwrap();
    let s = w.stats();
    assert!(s.raw_mode_bricks == 1 && s.node_bricks_full_mixed >= 1 && s.chunks_uniform == 1, "{s:?}");
    let mut rng = Rng::new(0x0BB, 0, 0);
    let filters =
        [MatFilter::Any, MatFilter::Except(MatSet::new([2, 6])), MatFilter::Only(MatSet::new([7, 300]))];
    for _ in 0..120 {
        let a = IVec3::new(rng.range_i32(-80, 80), rng.range_i32(-10, 75), rng.range_i32(-80, 80));
        let sz = IVec3::new(rng.range_i32(-2, 50), rng.range_i32(-2, 50), rng.range_i32(-2, 50));
        let b = vx_voxel::IAabb { min: a, max: a + sz };
        for f in &filters {
            let mut want = std::collections::BTreeMap::new();
            for z in b.min.z..b.max.z {
                for y in b.min.y..b.max.y {
                    for x in b.min.x..b.max.x {
                        let m = src(IVec3::new(x, y, z));
                        let inside = e.contains_voxel(IVec3::new(x, y, z));
                        if inside && m != 0 && f.passes(m) {
                            *want.entry(m).or_insert(0u64) += 1;
                        }
                    }
                }
            }
            let want: Vec<(MaterialId, u64)> = want.into_iter().collect();
            assert_eq!(w.overlap(b, f).counts, want, "{b:?} {f:?}");
        }
    }
}

// ------------------------------------------------------------------------------------------------
// §1 keys: Ord and Eq agree and sort like the literal Morton key; RegionKey of negative chunks.

#[test]
fn key_order_is_total_and_consistent_with_eq() {
    let mut rng = Rng::new(0x0BE7, 0, 0);
    let mut keys = BTreeSet::new();
    let mut v = Vec::new();
    for _ in 0..3000 {
        let c = |rng: &mut Rng| match rng.below_u32(3) {
            0 => rng.range_i32(-3, 3),
            1 => rng.next_u32() as i32,
            _ => [i32::MIN, i32::MAX, -1, 0][rng.below_u32(4) as usize],
        };
        let k = BrickKey::new(rng.below_u32(3) as u8, c(&mut rng), c(&mut rng), c(&mut rng));
        keys.insert(k);
        v.push(k);
    }
    v.sort();
    v.dedup();
    assert_eq!(v.len(), keys.len(), "Ord-equal iff Eq-equal");
    assert!(
        v.windows(2).all(|p| (p[0].lod, ref_morton(p[0].x, p[0].y, p[0].z))
            < (p[1].lod, ref_morton(p[1].x, p[1].y, p[1].z)))
    );
    // RegionKey = ChunkKey >> 2 (floor) at the same LOD.
    assert_eq!(ChunkKey::new(3, -5, -4, 3).region(), vx_voxel::RegionKey::new(3, -2, -1, 0));
}

// ------------------------------------------------------------------------------------------------
// §3, §4, §8: an independent encoder, blob writer and logical-stream writer (written for this
// file from the ADR text; index words are produced as an LSB-first bit stream, a different
// derivation from the crate's word arithmetic) compared byte for byte with the store on random
// worlds that contain raw-mode, full-mixed, inline-uniform and partial bricks. The reviewer also
// ran the same comparison from a separate Python implementation (with the `xxhash` package) on
// dumped worlds during the review.

/// Independent N2 index (ADR 0020 §2), written out from the formula.
fn ind_n2(x: usize, y: usize, z: usize) -> usize {
    let block = x / 4 + 2 * (z / 4) + 4 * (y / 4);
    64 * block + x % 4 + 4 * (z % 4) + 16 * (y % 4)
}

enum IndBrick {
    Empty,
    Uniform(u16),
    Payload { bytes: Vec<u8>, full: bool },
}

/// Independent §3 encoder.
fn ind_encode(m: &[u16; 512]) -> IndBrick {
    let nz: Vec<u16> = m.iter().copied().filter(|&v| v != 0).collect();
    if nz.is_empty() {
        return IndBrick::Empty;
    }
    let mut pal = nz.clone();
    pal.sort_unstable();
    pal.dedup();
    let full = nz.len() == 512;
    if full && pal.len() == 1 {
        return IndBrick::Uniform(pal[0]);
    }
    // (code, bits): the smallest of 0, 1, 2, 4, 8 bits that addresses the palette, else raw.
    let (code, bits, plen) = if pal.len() > 255 {
        (5u32, 16usize, 0usize)
    } else {
        let (c, b) = [(0u32, 0usize), (1, 1), (2, 2), (3, 4), (4, 8)]
            .into_iter()
            .find(|&(_, b)| (1usize << b) >= pal.len())
            .unwrap();
        (c, b, pal.len())
    };
    let mut out = Vec::new();
    out.extend_from_slice(&(plen as u32 | code << 8 | (full as u32) << 11).to_le_bytes());
    if !full {
        for w in 0..8 {
            let mut word = 0u64;
            for k in 0..64 {
                if m[64 * w + k] != 0 {
                    word |= 1 << k;
                }
            }
            out.extend_from_slice(&word.to_le_bytes());
        }
    }
    if code != 5 {
        for &p in &pal {
            out.extend_from_slice(&p.to_le_bytes());
        }
        if plen % 2 == 1 {
            out.extend_from_slice(&[0, 0]);
        }
    }
    // Index j occupies stream bits j*bits .. (j+1)*bits, LSB first; bytes are LSB first.
    let mut stream: Vec<bool> = Vec::new();
    for &v in &nz {
        let idx = if code == 5 { v as usize } else { pal.iter().position(|&p| p == v).unwrap() };
        for b in 0..bits {
            stream.push((idx >> b) & 1 == 1);
        }
    }
    while !stream.len().is_multiple_of(32) {
        stream.push(false);
    }
    for byte in stream.chunks(8) {
        out.push(byte.iter().enumerate().fold(0u8, |acc, (b, &on)| acc | (on as u8) << b));
    }
    IndBrick::Payload { bytes: out, full }
}

fn ind_chunk_bricks(w: &VoxelWorld, c: ChunkKey) -> Vec<IndBrick> {
    let mut mats = vec![[0u16; 512]; 512];
    for z in 0..64usize {
        for y in 0..64usize {
            for x in 0..64usize {
                let p = IVec3::new(c.x * 64 + x as i32, c.y * 64 + y as i32, c.z * 64 + z as i32);
                mats[ind_n2(x / 8, y / 8, z / 8)][ind_n2(x % 8, y % 8, z % 8)] = w.material(p);
            }
        }
    }
    mats.iter().map(ind_encode).collect()
}

fn ind_masks(bricks: &[IndBrick]) -> ([u64; 8], [u64; 8]) {
    let (mut ne, mut fu) = ([0u64; 8], [0u64; 8]);
    for (i, b) in bricks.iter().enumerate() {
        let full = match b {
            IndBrick::Empty => continue,
            IndBrick::Uniform(_) => true,
            IndBrick::Payload { full, .. } => *full,
        };
        ne[i / 64] |= 1 << (i % 64);
        if full {
            fu[i / 64] |= 1 << (i % 64);
        }
    }
    (ne, fu)
}

/// Independent §4 serialised blob writer.
fn ind_blob(bricks: &[IndBrick], ids: &[u32], edit_version: u32) -> Vec<u8> {
    let r16 = |n: usize| n.div_ceil(16) * 16;
    let (ne, fu) = ind_masks(bricks);
    let present: Vec<&IndBrick> = bricks.iter().filter(|b| !matches!(b, IndBrick::Empty)).collect();
    let p = present.len();
    let mut out = Vec::new();
    for v in [0u32, 0, edit_version, 0] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for w in ne.iter().chain(&fu) {
        out.extend_from_slice(&w.to_le_bytes());
    }
    let first_payload = r16(144 + 8 * p);
    let mut payloads: Vec<u8> = Vec::new();
    for b in &present {
        let r = match b {
            IndBrick::Uniform(m) => 0x8000_0000 | *m as u32,
            IndBrick::Payload { bytes, .. } => {
                let r = ((first_payload + payloads.len()) / 16) as u32;
                payloads.extend_from_slice(bytes);
                payloads.resize(r16(payloads.len()), 0);
                r
            }
            IndBrick::Empty => unreachable!(),
        };
        out.extend_from_slice(&r.to_le_bytes());
    }
    for id in ids {
        out.extend_from_slice(&id.to_le_bytes());
    }
    out.resize(first_payload, 0);
    out.extend_from_slice(&payloads);
    out
}

/// Independent §8 stream of one chunk (canonical from content).
fn ind_stream(c: ChunkKey, bricks: &[IndBrick], out: &mut Vec<u8>) {
    let (ne, fu) = ind_masks(bricks);
    out.push(c.lod);
    for v in [c.x, c.y, c.z] {
        out.extend_from_slice(&v.to_le_bytes());
    }
    for w in ne.iter().chain(&fu) {
        out.extend_from_slice(&w.to_le_bytes());
    }
    for b in bricks {
        match b {
            IndBrick::Empty => {}
            IndBrick::Uniform(m) => {
                out.push(0x01);
                out.extend_from_slice(&m.to_le_bytes());
            }
            IndBrick::Payload { bytes, .. } => {
                out.push(0x02);
                out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
                out.extend_from_slice(bytes);
            }
        }
    }
}

#[test]
fn independent_encoder_blob_and_stream_match_the_store() {
    let e = Extent::from_chunks(IVec3::new(-1, -1, 0), [2, 2, 2]).unwrap();
    let mut w = VoxelWorld::build(e, &|p: IVec3| common::terrain(p.to_array())).unwrap();
    // A raw-mode brick (300 distinct materials) present from round 0 on, whatever the batches do.
    let raw: Vec<EditOp> =
        (0..300).map(|i| fill(vox([i % 8, 56 + (i / 8) % 8, 8 + i / 64]), 1000 + i as u16)).collect();
    w.apply(0, &raw);
    let g = common::OpGen::for_extent(&e);
    let mut rng = Rng::new(0x1D, 0, 0);
    let rounds = if cfg!(debug_assertions) { 2 } else { 6 };
    let mut raw_seen = 0;
    for round in 0..=rounds {
        if round > 0 {
            for t in 0..15 {
                let n = 1 + rng.below_u32(200) as usize;
                let mut ops = g.batch(&mut rng, n);
                if t % 5 == 0 {
                    ops.extend(g.speckle_burst(&mut rng, 450));
                }
                w.apply(t, &ops);
            }
        }
        let mut stream = Vec::new();
        let mut keys: Vec<ChunkKey> = (0..e.chunk_count()).map(|i| e.chunk_at(i)).collect();
        keys.sort_by_key(|k| ref_morton(k.x, k.y, k.z));
        for c in keys {
            let bricks = ind_chunk_bricks(&w, c);
            let empty = bricks.iter().all(|b| matches!(b, IndBrick::Empty));
            let entry = w.chunk_entry(c).unwrap();
            assert_eq!(entry.kind() == EntryKind::Empty, empty, "round {round} {c:?}");
            if empty {
                continue;
            }
            ind_stream(c, &bricks, &mut stream);
            if let Some(blob) = w.chunk_blob(c) {
                let p = bricks.iter().filter(|b| !matches!(b, IndBrick::Empty)).count();
                let ids: Vec<u32> = (0..p)
                    .map(|k| {
                        u32::from_le_bytes(blob[144 + 4 * p + 4 * k..148 + 4 * p + 4 * k].try_into().unwrap())
                    })
                    .collect();
                let ev = u32::from_le_bytes(blob[8..12].try_into().unwrap());
                assert!(blob == ind_blob(&bricks, &ids, ev), "round {round}: blob of {c:?}");
                raw_seen += bricks
                    .iter()
                    .filter(|b| matches!(b, IndBrick::Payload { bytes, .. } if bytes[1] & 7 == 5))
                    .count();
            }
        }
        assert!(stream == w.content_hash_stream(), "round {round}: logical stream");
        assert_eq!(vx_core::xxh64(&stream, 0), w.content_hash(), "round {round}: hash");
    }
    assert!(raw_seen > 0, "raw-mode bricks were compared");
}
