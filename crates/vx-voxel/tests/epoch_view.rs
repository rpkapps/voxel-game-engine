//! ADR 0021 §5: `PresentationDelta::apply_seq`, `LogicalEntry` and `VoxelWorld`'s
//! `epoch_view::PresentationView` implementation, checked against the world's own public API and
//! the delta's lists (not against the trait implementation itself).

use std::collections::BTreeMap;

use vx_core::IVec3;
use vx_voxel::epoch_view::{N2_IN_MORTON_ORDER, PresentationView};
use vx_voxel::{
    BrickId, BrickKey, BrickView, ChunkKey, EditOp, EntryValue, Extent, LogicalEntry, MatFilter, MaterialId,
    NodeBrick, Shape, VoxelQuery, VoxelWorld,
};

fn bx(lo: [i32; 3], hi: [i32; 3]) -> Shape {
    Shape::voxel_box(IVec3::from(lo), IVec3::from(hi)).unwrap()
}

fn fill(lo: [i32; 3], hi: [i32; 3], m: MaterialId) -> EditOp {
    EditOp::fill(bx(lo, hi), m, MatFilter::Any).unwrap()
}

fn carve(lo: [i32; 3], hi: [i32; 3]) -> EditOp {
    EditOp::carve(bx(lo, hi), MatFilter::Any)
}

/// Two chunks along x: chunk (0,0,0) Uniform material 7, chunk (1,0,0) Node with a ground slab
/// of material 3 under a mixed layer.
fn world() -> VoxelWorld {
    let e = Extent::from_chunks(IVec3::new(0, 0, 0), [2, 1, 2]).unwrap();
    VoxelWorld::build(e, &|p: IVec3| -> MaterialId {
        if p.x < 64 && p.z < 64 {
            7
        } else if p.x >= 64 && p.z < 64 && p.y < 9 {
            if p.y == 8 && (p.x + p.z) % 3 == 0 { 5 } else { 3 }
        } else {
            0
        }
    })
    .unwrap()
}

/// The id of a brick through the delta lists of the apply that last touched it is what
/// `brick()` reports; this map tracks it from the deltas alone.
fn track(ids: &mut BTreeMap<BrickKey, (BrickId, u16)>, d: &vx_voxel::PresentationDelta) {
    let parts = d.for_vx_epoch_only();
    for &(k, _) in parts.retired {
        ids.remove(&k);
    }
    for c in parts.changed {
        ids.insert(c.key, (c.id, c.generation));
    }
}

/// ADR 0021 §5: a built world has counter 0, every apply adds 1 (an empty batch and a no-op
/// batch included), and the delta carries the counter after its apply.
#[test]
fn apply_seq_counts_every_apply() {
    let mut w = world();
    assert_eq!(PresentationView::apply_seq(&w), 0);
    assert_eq!(vx_voxel::PresentationDelta::default().apply_seq(), 0);
    let batches: Vec<Vec<EditOp>> = vec![
        vec![],
        vec![fill([70, 20, 3], [72, 22, 5], 9)],
        vec![carve([200, 200, 200], [201, 201, 201])], // outside the extent: changes nothing
        vec![fill([70, 20, 3], [72, 22, 5], 9)],       // net-zero: same material again
        vec![carve([0, 0, 0], [3, 3, 3])],
    ];
    for (i, b) in batches.iter().enumerate() {
        let r = w.apply(i as u64 + 1, b);
        assert_eq!(r.delta.apply_seq(), i as u64 + 1);
        assert_eq!(PresentationView::apply_seq(&w), i as u64 + 1);
    }
    // A clone keeps the counter; the counter is part of the delta's equality.
    let c = w.clone();
    assert_eq!(PresentationView::apply_seq(&c), 5);
    let mut a = w.clone();
    let mut b = w.clone();
    let ra = a.apply(6, &[]);
    b.apply(6, &[]);
    let rb = b.apply(7, &[]);
    assert_ne!(ra.delta, rb.delta, "equal lists, different counters");
    assert!(format!("{:?}", rb.delta).contains("apply_seq: 7"));
}

/// ADR 0021 §5: `entry` is the world's entry without the node reference, for every kind.
#[test]
fn entry_is_the_logical_entry_of_the_world() {
    let mut w = world();
    w.apply(1, &[carve([0, 0, 0], [8, 8, 8])]); // chunk (0,0,0): Uniform -> Node
    let mut kinds = [0usize; 3];
    for c in w.extent().chunks_morton() {
        let e = w.chunk_entry(c).unwrap();
        let want = match e.value() {
            EntryValue::Empty(aadf) => LogicalEntry::Empty { aadf },
            EntryValue::Uniform { material, base } => LogicalEntry::Uniform { material, base },
            EntryValue::Node { .. } => LogicalEntry::Node,
            EntryValue::NotResident => unreachable!(),
        };
        kinds[match want {
            LogicalEntry::Empty { .. } => 0,
            LogicalEntry::Uniform { .. } => 1,
            LogicalEntry::Node => 2,
        }] += 1;
        assert_eq!(PresentationView::entry(&w, c), want);
    }
    assert_eq!(kinds, [2, 0, 2]);
    let u = world();
    assert_eq!(
        PresentationView::entry(&u, ChunkKey::lod0(0, 0, 0)),
        LogicalEntry::Uniform { material: 7, base: BrickId(0) }
    );
    // for_each_chunk visits every chunk of the extent in Morton order.
    let mut seen = Vec::new();
    w.for_each_chunk(&mut |c, e| seen.push((c, e)));
    let want: Vec<(ChunkKey, LogicalEntry)> =
        w.extent().chunks_morton().into_iter().map(|c| (c, PresentationView::entry(&w, c))).collect();
    assert_eq!(seen, want);
}

#[test]
#[should_panic(expected = "outside the extent")]
fn entry_outside_the_extent_panics() {
    let w = world();
    let _ = PresentationView::entry(&w, ChunkKey::lod0(5, 0, 0));
}

/// ADR 0021 §5: `brick` agrees with the world's content (`VoxelQuery::brick`) and with the ids
/// and generations the deltas report, across Uniform -> Node, retirement and id reuse; a Uniform
/// chunk's brick n2 is (base + n2, generation 1).
#[test]
fn brick_matches_content_and_delta_ids() {
    let mut w = world();
    let mut ids: BTreeMap<BrickKey, (BrickId, u16)> = BTreeMap::new();
    for c in w.extent().chunks_morton() {
        for i in 0..512 {
            let k = c.brick(i);
            if let Some((id, g, _)) = PresentationView::brick(&w, k) {
                ids.insert(k, (id, g));
            }
        }
    }
    // Uniform chunk (0,0,0): ids 0..512 in N2 order, generation 1.
    for i in 0..512 {
        let (id, g, b) = PresentationView::brick(&w, ChunkKey::lod0(0, 0, 0).brick(i)).unwrap();
        assert_eq!((id, g), (BrickId(i as u32), 1));
        assert!(matches!(b, NodeBrick::Uniform(7)));
    }
    let batches = [
        vec![carve([0, 0, 0], [8, 8, 8]), fill([70, 20, 3], [80, 22, 5], 9)],
        vec![fill([0, 0, 0], [8, 8, 8], 2), carve([64, 0, 0], [72, 9, 8])],
        vec![carve([0, 0, 0], [16, 16, 16]), fill([64, 0, 0], [72, 9, 8], 4)],
        vec![fill([1, 1, 1], [2, 2, 2], 6)],
    ];
    for (t, b) in batches.iter().enumerate() {
        let r = w.apply(t as u64 + 1, b);
        track(&mut ids, &r.delta);
        for c in w.extent().chunks_morton() {
            for i in 0..512 {
                let k = c.brick(i);
                let got = PresentationView::brick(&w, k);
                match (VoxelQuery::brick(&w, k), got) {
                    (BrickView::Empty, None) => assert!(!ids.contains_key(&k), "{k:?}"),
                    (BrickView::Uniform(m), Some((id, g, NodeBrick::Uniform(m2)))) => {
                        assert_eq!(m, m2);
                        assert_eq!(ids.get(&k), Some(&(id, g)), "{k:?}");
                    }
                    (BrickView::Mixed(mb), Some((id, g, NodeBrick::Payload(p)))) => {
                        assert_eq!(mb.to_materials(), p.to_materials());
                        assert_eq!(ids.get(&k), Some(&(id, g)), "{k:?}");
                    }
                    (v, g) => panic!("{k:?}: content {v:?} but view {:?}", g.map(|x| (x.0, x.1))),
                }
            }
        }
    }
    // Outside the extent and lod > 0: no brick.
    assert!(PresentationView::brick(&w, BrickKey::lod0(-1, 0, 0)).is_none());
    assert!(PresentationView::brick(&w, BrickKey::new(1, 0, 0, 0)).is_none());
}

/// ADR 0021 §5: `for_each_brick` yields a chunk's non-empty bricks in Morton order of
/// `BrickKey` (a sort, not the permutation), with what `brick` reports; 512 for a Uniform chunk,
/// none for an Empty chunk or one outside the extent.
#[test]
fn for_each_brick_is_in_morton_order() {
    let mut w = world();
    w.apply(1, &[carve([64, 0, 0], [72, 40, 40]), fill([70, 20, 70], [100, 40, 90], 9)]);
    for c in w.extent().chunks_morton().into_iter().chain([ChunkKey::lod0(9, 9, 9)]) {
        let mut got: Vec<BrickKey> = Vec::new();
        w.for_each_brick(c, &mut |k, id, g, _| {
            let (id2, g2, _) = PresentationView::brick(&w, k).expect("non-empty");
            assert_eq!((id, g), (id2, g2));
            got.push(k);
        });
        let mut want: Vec<BrickKey> =
            (0..512).map(|i| c.brick(i)).filter(|&k| PresentationView::brick(&w, k).is_some()).collect();
        want.sort();
        assert_eq!(got, want, "chunk {c:?}");
        match w.chunk_entry(c).map(|e| e.value()) {
            Some(EntryValue::Uniform { .. }) => assert_eq!(got.len(), 512),
            Some(EntryValue::Empty(_)) | None => assert!(got.is_empty()),
            _ => assert!(!got.is_empty()),
        }
    }
    // The permutation is the documented constant.
    assert_eq!(N2_IN_MORTON_ORDER.len(), 512);
}
