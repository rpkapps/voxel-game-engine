//! `VoxelWorld` behaviour against the dense reference of `tests/common`: representation
//! transitions and `edit_version` (§4), builder id order (§6), AADF (§5), queries and stats
//! (§10), the read-only view, extent limits, and invariance under chunk order and thread count
//! (§6, §7).

#![allow(clippy::needless_range_loop)]

mod common;

use std::collections::BTreeSet;

use common::{DenseRef, OpGen, RefKind, aadf_build, check_result, ref_morton, terrain};
use vx_core::{IVec3, Rng};
use vx_voxel::{
    ApplyOptions, BrickId, BrickKey, BrickView, ChunkKey, ChunkOrder, EditOp, EntryKind, EntryValue, Extent,
    ExtentError, IAabb, MatFilter, MatSet, MaterialId, NodeBrick, Shape, VoxelQuery, VoxelWorld, WorldSource,
    material_via_view,
};

fn bx(lo: [i32; 3], hi: [i32; 3]) -> Shape {
    Shape::voxel_box(IVec3::from(lo), IVec3::from(hi)).unwrap()
}

fn chunk_box(c: [i32; 3]) -> Shape {
    let lo = c.map(|v| v * 64);
    bx(lo, lo.map(|v| v + 64))
}

fn edit_version(w: &VoxelWorld, ck: ChunkKey) -> u32 {
    let blob = w.chunk_blob(ck).expect("a Node chunk");
    u32::from_le_bytes(blob[8..12].try_into().unwrap())
}

// ------------------------------------------------------------------------------------------------
// §4 representation transitions and edit_version.

/// Chunks along x: 0 Uniform(1), 1 Uniform(2), 2 a Node (box A of material 3), 3 Empty.
fn transitions_content(p: [i32; 3]) -> MaterialId {
    match p[0].div_euclid(64) {
        0 => 1,
        1 => 2,
        2 if (130..150).contains(&p[0]) && p[1] < 10 => 3,
        _ => 0,
    }
}

const BOX_A: ([i32; 3], [i32; 3]) = ([130, 0, 0], [150, 10, 64]);
const BOX_B: ([i32; 3], [i32; 3]) = ([160, 20, 5], [170, 30, 15]);
const BOX_C: ([i32; 3], [i32; 3]) = ([140, 40, 30], [145, 50, 40]);

struct Fixture {
    w: VoxelWorld,
    r: DenseRef,
    tick: u64,
}

impl Fixture {
    fn new() -> Fixture {
        let e = Extent::from_chunks(IVec3::ZERO, [4, 1, 1]).unwrap();
        let w = VoxelWorld::build(e, &|p: IVec3| transitions_content(p.to_array())).unwrap();
        let r = DenseRef::new(&e, &transitions_content);
        r.check_world(&w, "build");
        assert_eq!(r.kind, vec![RefKind::Uniform, RefKind::Uniform, RefKind::Node, RefKind::Empty]);
        Fixture { w, r, tick: 0 }
    }

    /// Applies `ops` to both, checks everything, returns the changed entries.
    fn apply(&mut self, ops: &[EditOp]) -> Vec<ChunkKey> {
        self.tick += 1;
        let res = self.w.apply(self.tick, ops);
        let want = self.r.apply(ops);
        let ctx = format!("tick {}", self.tick);
        check_result(&res, &want, self.tick, &ctx);
        self.r.check_world(&self.w, &ctx);
        res.delta.for_vx_epoch_only().changed_entries.to_vec()
    }

    fn kind(&self, x: i32) -> EntryKind {
        self.w.chunk_entry(ChunkKey::lod0(x, 0, 0)).unwrap().kind()
    }
}

fn c(x: i32) -> ChunkKey {
    ChunkKey::lod0(x, 0, 0)
}

#[test]
fn transition_uniform_to_node() {
    let mut f = Fixture::new();
    let listed = f.apply(&[EditOp::carve(bx([5, 5, 5], [6, 6, 6]), MatFilter::Any)]);
    assert_eq!(f.kind(0), EntryKind::Node);
    assert_eq!(edit_version(&f.w, c(0)), 1);
    assert_eq!(listed, vec![c(0)]);
    // The bricks keep ids B + i.
    let node = f.w.chunk_node(c(0)).unwrap();
    assert_eq!(node.brick_ids(), &(0..512).map(BrickId).collect::<Vec<_>>()[..]);
}

#[test]
fn transition_uniform_to_empty() {
    let mut f = Fixture::new();
    let listed = f.apply(&[EditOp::carve(chunk_box([1, 0, 0]), MatFilter::Any)]);
    assert_eq!(f.kind(1), EntryKind::Empty);
    assert_eq!(listed, vec![c(1)]);
}

#[test]
fn transition_node_to_empty() {
    let mut f = Fixture::new();
    let listed = f.apply(&[EditOp::carve(chunk_box([2, 0, 0]), MatFilter::Any)]);
    assert_eq!(f.kind(2), EntryKind::Empty);
    // Chunk 3 stays Empty but its −x distance grows to 1: also listed (Morton: 2 < 3).
    assert_eq!(listed, vec![c(2), c(3)]);
    assert_eq!(f.w.chunk_entry(c(3)).unwrap().aadf(), Some([0, 1, 0, 0, 0, 0]));
}

#[test]
fn transition_empty_to_node_by_one_brick() {
    let mut f = Fixture::new();
    let listed = f.apply(&[EditOp::fill(bx([200, 3, 3], [202, 5, 4]), 7, MatFilter::Any).unwrap()]);
    assert_eq!(f.kind(3), EntryKind::Node);
    assert_eq!(edit_version(&f.w, c(3)), 1);
    assert_eq!(f.w.chunk_node(c(3)).unwrap().brick_count(), 1);
    assert_eq!(listed, vec![c(3)]);
}

#[test]
fn transition_empty_to_node_by_whole_chunk_fill_stays_node() {
    let mut f = Fixture::new();
    let listed = f.apply(&[EditOp::fill(chunk_box([3, 0, 0]), 4, MatFilter::Any).unwrap()]);
    assert_eq!(f.kind(3), EntryKind::Node, "edits never create a Uniform entry");
    assert_eq!(edit_version(&f.w, c(3)), 1);
    let node = f.w.chunk_node(c(3)).unwrap();
    assert_eq!(node.masks().full, [u64::MAX; 8]);
    assert!((0..512).all(|i| matches!(node.brick(i), Some(NodeBrick::Uniform(4)))));
    assert_eq!(listed, vec![c(3)]);
}

fn fill(b: ([i32; 3], [i32; 3]), m: MaterialId) -> EditOp {
    EditOp::fill(bx(b.0, b.1), m, MatFilter::Any).unwrap()
}

/// Chunk 2 at edit_version 2 after two applies.
fn node_at_version_2() -> Fixture {
    let mut f = Fixture::new();
    assert!(f.apply(&[fill(BOX_B, 4)]).is_empty());
    assert_eq!(edit_version(&f.w, c(2)), 1);
    assert!(f.apply(&[fill(BOX_C, 5)]).is_empty());
    assert_eq!(edit_version(&f.w, c(2)), 2);
    f
}

#[test]
fn transition_node_emptied_and_refilled_with_different_content() {
    let mut f = node_at_version_2();
    let listed =
        f.apply(&[EditOp::carve(chunk_box([2, 0, 0]), MatFilter::Any), fill(BOX_A, 3), fill(BOX_B, 4)]);
    assert_eq!(f.kind(2), EntryKind::Node);
    assert_eq!(edit_version(&f.w, c(2)), 3);
    assert!(listed.is_empty(), "a chunk that is a Node at both ends is never listed");
}

#[test]
fn transition_node_emptied_and_refilled_with_start_content() {
    let mut f = node_at_version_2();
    let blob = f.w.chunk_blob(c(2)).unwrap();
    let tick = f.tick + 1;
    let res = f.w.clone().apply(
        tick,
        &[
            EditOp::carve(chunk_box([2, 0, 0]), MatFilter::Any),
            fill(BOX_A, 3),
            fill(BOX_B, 4),
            fill(BOX_C, 5),
        ],
    );
    assert!(res.report.changed.is_empty() && res.report.removed.is_empty());
    let listed = f.apply(&[
        EditOp::carve(chunk_box([2, 0, 0]), MatFilter::Any),
        fill(BOX_A, 3),
        fill(BOX_B, 4),
        fill(BOX_C, 5),
    ]);
    assert_eq!(edit_version(&f.w, c(2)), 2, "no changed voxel: kind, edit_version and node unchanged");
    assert_eq!(f.w.chunk_blob(c(2)).unwrap(), blob);
    assert!(listed.is_empty());
}

#[test]
fn transition_net_zero_apply_on_uniform_stays_uniform() {
    let mut f = Fixture::new();
    let e0 = f.w.chunk_entry(c(1)).unwrap();
    let listed = f.apply(&[
        EditOp::carve(bx([70, 0, 0], [80, 10, 10]), MatFilter::Any),
        fill(([70, 0, 0], [80, 10, 10]), 2),
    ]);
    assert_eq!(f.kind(1), EntryKind::Uniform);
    assert_eq!(f.w.chunk_entry(c(1)).unwrap(), e0);
    assert!(listed.is_empty());
}

// ------------------------------------------------------------------------------------------------
// §6 builder id order.

/// Content declared per chunk through `chunk_hint` (the builder samples nothing).
struct ChunkSource<F: Fn(ChunkKey) -> MaterialId>(F);

impl<F: Fn(ChunkKey) -> MaterialId> WorldSource for ChunkSource<F> {
    fn material(&self, p: IVec3) -> MaterialId {
        (self.0)(ChunkKey::from_voxel(0, p))
    }
    fn chunk_hint(&self, chunk: ChunkKey) -> Option<MaterialId> {
        Some((self.0)(chunk))
    }
}

#[test]
fn builder_allocates_ids_in_chunk_morton_order() {
    // 4 × 1 × 2 chunks, all Uniform: Morton order is (0,0,0), (1,0,0), (0,0,1), (1,0,1), (2,0,0),
    // (3,0,0), (2,0,1), (3,0,1) (x bit 1 goes to Morton bit 3, z bit 0 to bit 2), unlike linear.
    let e = Extent::from_chunks(IVec3::ZERO, [4, 1, 2]).unwrap();
    let w = VoxelWorld::build(e, &ChunkSource(|k: ChunkKey| 1 + k.x as u16)).unwrap();
    let order = [(0, 0), (1, 0), (0, 1), (1, 1), (2, 0), (3, 0), (2, 1), (3, 1)];
    for (n, (x, z)) in order.iter().enumerate() {
        let entry = w.chunk_entry(ChunkKey::lod0(*x, 0, *z)).unwrap().value();
        assert_eq!(entry, EntryValue::Uniform { material: 1 + *x as u16, base: BrickId(512 * n as u32) });
    }
    // Negative keys: (−1, 0, 0) precedes (0, 0, 0). A Node's ids follow N2 rank order.
    let e = Extent::from_chunks(IVec3::new(-1, 0, 0), [2, 1, 1]).unwrap();
    let src = |p: IVec3| -> MaterialId {
        let local = BrickKey::from_voxel(0, p);
        // Bricks with N2 index 5 and 300 of chunk (−1, 0, 0) hold one voxel each.
        let ck = ChunkKey::from_voxel(0, p);
        if ck.x == -1 && [5usize, 300].contains(&local.n2_in_chunk()) && (p & IVec3::splat(7)) == IVec3::ZERO
        {
            9
        } else if ck.x == 0 {
            8
        } else {
            0
        }
    };
    let w = VoxelWorld::build(e, &src).unwrap();
    let node = w.chunk_node(ChunkKey::lod0(-1, 0, 0)).unwrap();
    assert_eq!(node.brick_ids(), &[BrickId(0), BrickId(1)]);
    assert!(node.masks().is_nonempty(5) && node.masks().is_nonempty(300));
    assert_eq!(
        w.chunk_entry(ChunkKey::lod0(0, 0, 0)).unwrap().value(),
        EntryValue::Uniform { material: 8, base: BrickId(2) }
    );
}

// ------------------------------------------------------------------------------------------------
// §5 AADF.

fn grid_world(d: [usize; 3], occupied: &dyn Fn([usize; 3]) -> bool) -> (VoxelWorld, Vec<bool>) {
    let e = Extent::from_chunks(IVec3::new(-3, -1, 2), [d[0] as u32, d[1] as u32, d[2] as u32]).unwrap();
    let mut occ = vec![false; d[0] * d[1] * d[2]];
    for z in 0..d[2] {
        for y in 0..d[1] {
            for x in 0..d[0] {
                occ[x + d[0] * (y + d[1] * z)] = occupied([x, y, z]);
            }
        }
    }
    let src = ChunkSource(|k: ChunkKey| {
        let r = [(k.x + 3) as usize, (k.y + 1) as usize, (k.z - 2) as usize];
        occupied(r) as MaterialId
    });
    (VoxelWorld::build(e, &src).unwrap(), occ)
}

/// The world's Empty entries equal the port, and every stored box is empty and in the extent.
fn check_aadf(w: &VoxelWorld, d: [usize; 3], ctx: &str) {
    let e = w.extent();
    let m = e.min_chunk();
    let idx = |x: usize, y: usize, z: usize| x + d[0] * (y + d[1] * z);
    let key = |x: usize, y: usize, z: usize| ChunkKey::lod0(m.x + x as i32, m.y + y as i32, m.z + z as i32);
    let mut occ = vec![false; d[0] * d[1] * d[2]];
    for z in 0..d[2] {
        for y in 0..d[1] {
            for x in 0..d[0] {
                occ[idx(x, y, z)] = w.chunk_entry(key(x, y, z)).unwrap().kind() != EntryKind::Empty;
            }
        }
    }
    let port = aadf_build(&occ, d, 15);
    for z in 0..d[2] {
        for y in 0..d[1] {
            for x in 0..d[0] {
                let Some(dist) = w.chunk_entry(key(x, y, z)).unwrap().aadf() else { continue };
                assert_eq!(dist, port[idx(x, y, z)], "{ctx}: chunk {:?}", [x, y, z]);
                // Brute force: the stored box is inside the extent and all Empty.
                let c = [x as i64, y as i64, z as i64];
                let lo = [c[0] - dist[1] as i64, c[1] - dist[3] as i64, c[2] - dist[5] as i64];
                let hi = [c[0] + dist[0] as i64, c[1] + dist[2] as i64, c[2] + dist[4] as i64];
                for a in 0..3 {
                    assert!(lo[a] >= 0 && hi[a] < d[a] as i64, "{ctx}: box leaves the extent");
                }
                for bz in lo[2]..=hi[2] {
                    for by in lo[1]..=hi[1] {
                        for bxx in lo[0]..=hi[0] {
                            assert!(
                                !occ[idx(bxx as usize, by as usize, bz as usize)],
                                "{ctx}: box not empty"
                            );
                        }
                    }
                }
            }
        }
    }
}

fn hash3(x: usize, y: usize, z: usize, s: u64) -> u64 {
    vx_core::rng64(s, (x + 1000 * y) as u64, z as u32, 0)
}

#[test]
fn aadf_golden_against_port_of_aadf_build() {
    type Grid = ([usize; 3], Box<dyn Fn([usize; 3]) -> bool>);
    let grids: Vec<Grid> = vec![
        // SYN §2.1's shape: 24 × 8 × 24 with about 4 % occupied.
        ([24, 8, 24], Box::new(|p: [usize; 3]| hash3(p[0], p[1], p[2], 1) % 100 < 4)),
        // All empty, longer than the cap on two axes.
        ([17, 3, 40], Box::new(|_| false)),
        // One occupied chunk in the middle of a 33 × 5 × 33 grid.
        ([33, 5, 33], Box::new(|p: [usize; 3]| p == [16, 2, 16])),
        // A floor plus pillars.
        ([20, 6, 20], Box::new(|p: [usize; 3]| p[1] == 0 || (p[0] % 7 == 3 && p[2] % 5 == 1))),
        // Dense: 40 % occupied.
        ([12, 12, 12], Box::new(|p: [usize; 3]| hash3(p[0], p[1], p[2], 7) % 10 < 4)),
    ];
    for (d, f) in grids {
        let (w, occ) = grid_world(d, &*f);
        let port = aadf_build(&occ, d, 15);
        if d == [17, 3, 40] || d == [33, 5, 33] {
            assert!(port.iter().any(|p| p.contains(&15)), "grid {d:?} reaches the cap");
        }
        check_aadf(&w, d, &format!("grid {d:?}"));
    }
}

/// Reference upkeep set of §5 (independent of the implementation's).
fn reference_upkeep_count(d: [usize; 3], before: &[Option<[u8; 6]>], after_occ: &[bool]) -> u64 {
    let coords = |i: usize| [(i % d[0]) as i64, ((i / d[0]) % d[1]) as i64, (i / (d[0] * d[1])) as i64];
    let n = before.len();
    let mut set = BTreeSet::new();
    for ch in 0..n {
        let was_empty = before[ch].is_some();
        let cc = coords(ch);
        if was_empty && after_occ[ch] {
            // Became non-empty: Empty-at-both-ends entries whose stored box contains it.
            for i in 0..n {
                if let Some(dist) = before[i]
                    && !after_occ[i]
                {
                    let c = coords(i);
                    let inside = (0..3).all(|a| {
                        c[a] - dist[2 * a + 1] as i64 <= cc[a] && cc[a] <= c[a] + dist[2 * a] as i64
                    });
                    if inside {
                        set.insert(i);
                    }
                }
            }
        }
        if !was_empty && !after_occ[ch] {
            // Became Empty: every Empty entry within ±15, and itself.
            for i in 0..n {
                let c = coords(i);
                if !after_occ[i] && (0..3).all(|a| (c[a] - cc[a]).abs() <= 15) {
                    set.insert(i);
                }
            }
        }
    }
    set.len() as u64
}

/// Incremental upkeep after random inserts and removes equals a full rebuild (the port); the
/// work meter counts exactly the §5 upkeep set; `changed_entries` lists exactly the Empty-at-both
/// -ends entries whose nibbles changed plus the kind changes.
#[test]
fn aadf_incremental_upkeep_equals_full_rebuild() {
    let d = [20usize, 4, 20];
    let (mut w, _) = grid_world(d, &|p: [usize; 3]| hash3(p[0], p[1], p[2], 3) % 100 < 6);
    let e = w.extent();
    let m = e.min_chunk();
    let all: Vec<ChunkKey> = (0..e.chunk_count()).map(|i| e.chunk_at(i)).collect();
    let mut rng = Rng::new(0xAAD, 0, 0);
    let steps = if cfg!(debug_assertions) { 60 } else { 300 };
    for step in 0..steps {
        let before: Vec<Option<[u8; 6]>> = all.iter().map(|&k| w.chunk_entry(k).unwrap().aadf()).collect();
        let before_kinds: Vec<EntryKind> = all.iter().map(|&k| w.chunk_entry(k).unwrap().kind()).collect();
        let mut ops = Vec::new();
        for _ in 0..1 + rng.below_u32(3) {
            let c = [
                m.x + rng.below_u32(d[0] as u32) as i32,
                m.y + rng.below_u32(d[1] as u32) as i32,
                m.z + rng.below_u32(d[2] as u32) as i32,
            ];
            let lo = c.map(|v| v * 64);
            ops.push(match rng.below_u32(5) {
                0 | 1 => EditOp::carve(chunk_box(c), MatFilter::Any),
                2 => EditOp::fill(chunk_box(c), 2, MatFilter::Any).unwrap(),
                // A single voxel: Empty → Node.
                3 => EditOp::fill(bx(lo, lo.map(|v| v + 1)), 3, MatFilter::Any).unwrap(),
                // A slab spanning several chunks.
                _ => EditOp::carve(bx(lo, [lo[0] + 64 * 3, lo[1] + 64, lo[2] + 64 * 2]), MatFilter::Any),
            });
        }
        let res = w.apply(step + 1, &ops);
        let after_occ: Vec<bool> =
            all.iter().map(|&k| w.chunk_entry(k).unwrap().kind() != EntryKind::Empty).collect();
        check_aadf(&w, d, &format!("step {step}"));
        assert_eq!(
            res.meter.aadf_entries_recomputed,
            reference_upkeep_count(d, &before, &after_occ),
            "step {step}"
        );
        let mut want: Vec<ChunkKey> = Vec::new();
        for (i, &k) in all.iter().enumerate() {
            let after = w.chunk_entry(k).unwrap().aadf();
            let (was_empty, is_empty) = (before[i].is_some(), !after_occ[i]);
            let kind_changed = before_kinds[i] != w.chunk_entry(k).unwrap().kind();
            if kind_changed || (was_empty && is_empty && before[i] != after) {
                want.push(k);
            }
        }
        want.sort_by_key(|k| ref_morton(k.x, k.y, k.z));
        let got = res.delta.for_vx_epoch_only().changed_entries.to_vec();
        assert_eq!(got, want, "step {step}");
        if after_occ == before.iter().map(|b| b.is_none()).collect::<Vec<_>>() {
            assert_eq!(res.meter.aadf_entries_recomputed, 0);
            assert_eq!(res.meter.sat_cells_updated, 0);
        } else {
            assert!(res.meter.sat_cells_updated > 0);
        }
    }
}

// ------------------------------------------------------------------------------------------------
// §10 queries.

/// A world with Uniform chunks, Nodes with uniform, full-mixed, partial and raw bricks.
fn query_world() -> (VoxelWorld, DenseRef) {
    let e = Extent::from_chunks(IVec3::new(-1, -1, 0), [3, 2, 1]).unwrap();
    let content = |p: [i32; 3]| terrain(p);
    let mut w = VoxelWorld::build(e, &|p: IVec3| content(p.to_array())).unwrap();
    let mut r = DenseRef::new(&e, &content);
    // Ops centred in the upper layer, so some of the Uniform y = −1 chunks stay Uniform.
    let g = OpGen { vmin: [-64, 40, 0], vmax: [127, 63, 63] };
    let mut rng = Rng::new(0x9E57, 0, 0);
    let mut ops = g.batch(&mut rng, 300);
    // Keep chunk (−1, −1, 0) Uniform: drop ops whose AABB reaches it.
    ops.retain(|op| op.aabb().lo.y >= 0 || op.aabb().lo.x >= 0);
    // A full mixed brick and a raw-mode brick.
    for i in 0..512 {
        let p = IVec3::new(8 + (i % 8), 40 + (i / 8) % 8, 8 + i / 64);
        ops.push(
            EditOp::fill(bx(p.to_array(), (p + IVec3::ONE).to_array()), 100 + (i % 3) as u16, MatFilter::Any)
                .unwrap(),
        );
        let q = p + IVec3::new(16, 0, 0);
        ops.push(
            EditOp::fill(bx(q.to_array(), (q + IVec3::ONE).to_array()), 1000 + i as u16, MatFilter::Any)
                .unwrap(),
        );
    }
    w.apply(1, &ops);
    r.apply(&ops);
    r.check_world(&w, "query world");
    let s = w.stats();
    assert!(s.raw_mode_bricks >= 1 && s.node_bricks_full_mixed >= 1 && s.chunks_uniform >= 1, "{s:?}");
    (w, r)
}

fn brute_overlap(r: &DenseRef, b: &IAabb, f: &MatFilter) -> Vec<(MaterialId, u64)> {
    let mut m = std::collections::BTreeMap::new();
    for z in b.min.z..b.max.z {
        for y in b.min.y..b.max.y {
            for x in b.min.x..b.max.x {
                let v = r.get([x, y, z]);
                if v != 0 && f.passes(v) {
                    *m.entry(v).or_insert(0u64) += 1;
                }
            }
        }
    }
    m.into_iter().collect()
}

#[test]
fn overlap_against_brute_force() {
    let (w, r) = query_world();
    let e = w.extent();
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let mut rng = Rng::new(0x0E7, 0, 0);
    let filters = [
        MatFilter::Any,
        MatFilter::Only(MatSet::new([1, 2])),
        MatFilter::Except(MatSet::new([1])),
        MatFilter::Only(MatSet::new([0])),
        MatFilter::Only(MatSet::new([1000, 1100, 100])),
    ];
    let mut boxes: Vec<IAabb> = vec![
        // The whole extent and more (Uniform chunks, uniform and mixed bricks wholly covered).
        IAabb { min: lo - IVec3::splat(10), max: hi + IVec3::splat(11) },
        // Exactly a Uniform chunk (y = −1 layer), exactly a brick, a wholly covered mixed brick.
        IAabb { min: IVec3::new(-64, -64, 0), max: IVec3::new(0, 0, 64) },
        IAabb { min: IVec3::new(8, 40, 8), max: IVec3::new(16, 48, 16) },
        IAabb { min: IVec3::new(24, 40, 8), max: IVec3::new(32, 48, 16) },
        // Empty boxes.
        IAabb { min: IVec3::new(5, 5, 5), max: IVec3::new(5, 9, 9) },
        IAabb { min: IVec3::new(5, 5, 5), max: IVec3::new(-5, 9, 9) },
        IAabb { min: IVec3::splat(i32::MAX), max: IVec3::splat(i32::MIN) },
        // Wholly outside the extent.
        IAabb { min: IVec3::new(500, 0, 0), max: IVec3::new(600, 10, 10) },
        IAabb { min: IVec3::new(0, 0, -100), max: IVec3::new(10, 10, 0) },
    ];
    for _ in 0..150 {
        let a = IVec3::new(
            rng.range_i32(lo.x - 30, hi.x + 30),
            rng.range_i32(lo.y - 30, hi.y + 30),
            rng.range_i32(lo.z - 30, hi.z + 30),
        );
        let s = IVec3::new(rng.range_i32(-3, 70), rng.range_i32(-3, 70), rng.range_i32(-3, 70));
        boxes.push(IAabb { min: a, max: a + s });
    }
    for b in &boxes {
        for f in &filters {
            let got = w.overlap(*b, f);
            if b.is_empty() {
                assert!(got.counts.is_empty());
                continue;
            }
            assert_eq!(got.counts, brute_overlap(&r, b, f), "{b:?} {f:?}");
            assert_eq!(got.total(), got.counts.iter().map(|c| c.1).sum::<u64>());
        }
    }
}

#[test]
fn material_brick_and_view_agree_with_reference() {
    let (w, r) = query_world();
    let e = w.extent();
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let mut rng = Rng::new(0x3A7, 0, 0);
    for _ in 0..20_000 {
        let p = IVec3::new(
            rng.range_i32(lo.x - 70, hi.x + 70),
            rng.range_i32(lo.y - 70, hi.y + 70),
            rng.range_i32(lo.z - 70, hi.z + 70),
        );
        let want = r.get(p.to_array());
        assert_eq!(w.material(p), want, "{p:?}");
        assert_eq!(material_via_view(&w, p), want, "{p:?}");
    }
    for (x, y, z) in [(i32::MIN, 0, 0), (i32::MAX, i32::MAX, i32::MAX), (0, i32::MIN, 5)] {
        assert_eq!(w.material(IVec3::new(x, y, z)), 0);
        assert_eq!(material_via_view(&w, IVec3::new(x, y, z)), 0);
        assert!(matches!(w.brick(BrickKey::from_voxel(0, IVec3::new(x, y, z))), BrickView::Empty));
    }
    for bi in 0..r.brick_count() {
        let k = r.brick_key(bi);
        let v = w.brick(k);
        let want = r.brick_materials(&k);
        assert_eq!(v.to_materials(), want);
        match v {
            BrickView::Empty => assert!(want.iter().all(|&m| m == 0)),
            BrickView::Uniform(m) => assert!(want.iter().all(|&x| x == m) && m != 0),
            BrickView::Mixed(mb) => {
                assert!(want.contains(&0) || want.iter().any(|&x| x != want[0]));
                for i in 0..512 {
                    assert_eq!(mb.material_at_n2(i), want[i]);
                }
                assert_eq!(mb.count(), want.iter().filter(|&&x| x != 0).count());
                assert_eq!(mb.is_full(), want.iter().all(|&x| x != 0));
            }
        }
    }
}

#[test]
fn stats_against_brute_force() {
    let (w, r) = query_world();
    let s = w.stats();
    let mut want = vx_voxel::VoxelStats::default();
    for ci in 0..r.chunk_count() {
        let ck = r.chunk_key(ci);
        match r.kind[ci] {
            RefKind::Empty => want.chunks_empty += 1,
            RefKind::Uniform => {
                want.chunks_uniform += 1;
                want.bricks_in_uniform_chunks += 512;
            }
            RefKind::Node => {
                want.chunks_node += 1;
                let node = w.chunk_node(ck).unwrap();
                want.node_blob_bytes += node.blob().len() as u64;
                for bi in r.chunk_bricks(ci) {
                    let m = r.brick_materials(&r.brick_key(bi));
                    let mut d: Vec<u16> = m.iter().copied().filter(|&x| x != 0).collect();
                    let n = d.len();
                    d.sort_unstable();
                    d.dedup();
                    if n == 0 {
                        continue;
                    }
                    if n == 512 && d.len() == 1 {
                        want.node_bricks_uniform += 1;
                        continue;
                    }
                    if n == 512 {
                        want.node_bricks_full_mixed += 1;
                    } else {
                        want.node_bricks_partial += 1;
                    }
                    if d.len() > 255 {
                        want.raw_mode_bricks += 1;
                    }
                    if let vx_voxel::EncodedBrick::Payload(p) = vx_voxel::encode_brick(&m) {
                        want.payload_bytes += p.len() as u64;
                    }
                }
            }
        }
    }
    let e = w.extent();
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    for z in lo.z..=hi.z {
        for y in lo.y..=hi.y {
            for x in lo.x..=hi.x {
                if r.get([x, y, z]) == 0 {
                    continue;
                }
                want.nonempty_voxels += 1;
                let n = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
                if n.iter().any(|d| r.get([x + d[0], y + d[1], z + d[2]]) == 0) {
                    want.surface_voxels += 1;
                }
            }
        }
    }
    assert_eq!(s, want);
}

#[test]
#[should_panic(expected = "LOD 0 only")]
fn brick_with_lod_above_zero_panics() {
    let w = VoxelWorld::new(Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap());
    let _ = w.brick(BrickKey::new(1, 0, 0, 0));
}

#[test]
fn extent_limits() {
    assert!(Extent::from_chunks(IVec3::ZERO, [512, 1, 1]).is_ok());
    for axis in 0..3 {
        let mut s = [1u32; 3];
        s[axis] = 513;
        assert_eq!(Extent::from_chunks(IVec3::ZERO, s), Err(ExtentError::TooLarge { axis }));
        s[axis] = 0;
        assert_eq!(Extent::from_chunks(IVec3::ZERO, s), Err(ExtentError::EmptyAxis { axis }));
    }
    // In voxels: 2¹⁵ is accepted, 2¹⁵ + 64 (the next chunk-aligned size) is not.
    assert!(Extent::from_voxels(IVec3::ZERO, IVec3::new(1 << 15, 64, 64)).is_ok());
    assert_eq!(
        Extent::from_voxels(IVec3::ZERO, IVec3::new((1 << 15) + 64, 64, 64)),
        Err(ExtentError::TooLarge { axis: 0 })
    );
    assert_eq!(Extent::from_voxels(IVec3::ZERO, IVec3::new(65, 64, 64)), Err(ExtentError::NotChunkAligned));
    // A maximal world is created (Empty everywhere) and edits outside it change nothing.
    let e = Extent::from_chunks(IVec3::new(-256, 0, 0), [512, 1, 1]).unwrap();
    let mut w = VoxelWorld::new(e);
    let r = w.apply(1, &[EditOp::fill(bx([-20_000, 0, 0], [-16_384, 8, 8]), 3, MatFilter::Any).unwrap()]);
    assert!(r.report.changed.is_empty());
    let r = w.apply(2, &[EditOp::fill(bx([16_380, 0, 0], [16_400, 1, 1]), 3, MatFilter::Any).unwrap()]);
    assert_eq!(r.report.added, vec![(3, 4)], "only x = 16380..16383 lies in the extent");
    assert_eq!(w.material(IVec3::new(16_383, 0, 0)), 3);
    assert_eq!(w.material(IVec3::new(16_384, 0, 0)), 0);
}

// ------------------------------------------------------------------------------------------------
// §6/§7 invariance under chunk order and thread count (and determinism).

#[test]
fn results_invariant_under_chunk_order_and_thread_count() {
    let e = Extent::from_chunks(IVec3::new(-1, -1, -1), [3, 2, 2]).unwrap();
    let content = |p: IVec3| terrain([p.x, p.y + 10, p.z]);
    let base = VoxelWorld::build(e, &content).unwrap();
    let opts = [
        ApplyOptions { threads: 1, chunk_order: ChunkOrder::Morton },
        ApplyOptions { threads: 1, chunk_order: ChunkOrder::Reversed },
        ApplyOptions { threads: 1, chunk_order: ChunkOrder::Shuffled(7) },
        ApplyOptions { threads: 1, chunk_order: ChunkOrder::Shuffled(0xDEAD_BEEF) },
        ApplyOptions { threads: 2, chunk_order: ChunkOrder::Morton },
        ApplyOptions { threads: 3, chunk_order: ChunkOrder::Reversed },
        ApplyOptions { threads: 4, chunk_order: ChunkOrder::Shuffled(99) },
    ];
    let mut worlds: Vec<VoxelWorld> = opts.iter().map(|_| base.clone()).collect();
    let g = OpGen::for_extent(&e);
    let mut rng = Rng::new(0x0DE5, 0, 0);
    let batches = if cfg!(debug_assertions) { 25 } else { 120 };
    for tick in 1..=batches {
        let len = 1 + rng.below_u32(120) as usize;
        let ops = g.batch(&mut rng, len);
        let results: Vec<_> =
            worlds.iter_mut().zip(&opts).map(|(w, o)| w.apply_with(tick, &ops, o)).collect();
        for (i, r) in results.iter().enumerate().skip(1) {
            assert_eq!(r, &results[0], "tick {tick}: options {:?}", opts[i]);
        }
        let h = worlds[0].content_hash();
        for (i, w) in worlds.iter().enumerate().skip(1) {
            assert_eq!(w.content_hash(), h, "tick {tick}: options {:?}", opts[i]);
            for ci in 0..e.chunk_count() {
                let k = e.chunk_at(ci);
                assert_eq!(w.chunk_entry(k).unwrap().kind(), worlds[0].chunk_entry(k).unwrap().kind());
                assert_eq!(w.chunk_blob(k), worlds[0].chunk_blob(k), "tick {tick}: blob of {k:?}");
            }
        }
    }
}
