//! ADR 0021 Verification V1 and V2 on sub-extents of the fixture worlds W-TG, W-RUB-M1 and
//! W-CITY (`vx-fixtures`, a dev-dependency), added by the independent review in place of the
//! implementer's STUB (`v1_on_fixture_sub_extents`, which needed `vx-fixtures` on its base).
//!
//! Each sub-extent is the fixture crate's own default-test sub-box (full fixture height, content
//! checked there). After every tick of a random edit stream with directed cases:
//! `merge(I(N − 1), E(N))` and the left fold `I(0), E(1), …, E(N)` equal I(N) byte for byte
//! (V1, P5), and the `Mirror`'s `content_hash()` equals the world's (V2); at the end
//! `fold(&[I(0), E(1), …, E(N)])` equals I(N). The streams reach (asserted over the three
//! fixtures): same-pass id reuse, Node → Empty → Node within a tick, and net-zero applies. The
//! fixtures have no Uniform chunk (their builder's statistics: 0 Uniform chunks in every fixture,
//! `vx-fixtures` README) and edits never create one, so Uniform → Node, Uniform → Empty and
//! EXPOSURE inside Uniform chunks are reached only on the small worlds (`tests/coherence.rs`,
//! `tests/review_independent.rs`); the test requires them here if a sub-extent has a Uniform
//! chunk.

use std::sync::Arc;

use vx_core::{I64Vec3, IVec3, Rng};
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::epoch_reference::Mirror;
use vx_epoch::{Epoch, EpochProducer, LogicalEntry, fold, merge};
use vx_fixtures::{Fixture, FixtureId};
use vx_jobs::JobSystem;
use vx_voxel::{ChunkKey, EditOp, EntryValue, Extent, MatFilter, MatSet, Shape, VoxelWorld};

fn region(min: [i32; 3], size: [u32; 3]) -> Extent {
    Extent::from_chunks(IVec3::new(min[0], min[1], min[2]), size).unwrap()
}

/// `vx-fixtures`' default-test sub-boxes (tests/fixtures.rs `sub_box`): W-TG's rubble field
/// corner, W-RUB-M1's pile centre, and a W-CITY strip from the road into a building.
const CASES: [(FixtureId, [i32; 3], [u32; 3]); 3] = [
    (FixtureId::WTg, [16, 0, 16], [2, 8, 2]),
    (FixtureId::WRubM1, [45, 0, 45], [2, 8, 2]),
    (FixtureId::WCity, [2, 0, 6], [5, 8, 1]),
];

#[derive(Debug, Default, Clone, Copy)]
struct Cov {
    uniform_chunks: usize,
    same_pass_reuse: usize,
    uniform_to_node: usize,
    uniform_to_empty: usize,
    node_empty_node_in_tick: usize,
    net_zero_applies: usize,
    exposure_in_uniform: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Empty,
    Uniform,
    Node,
}

fn kinds(w: &VoxelWorld, chunks: &[ChunkKey]) -> Vec<Kind> {
    chunks
        .iter()
        .map(|&c| match w.chunk_entry(c).unwrap().value() {
            EntryValue::Empty(_) => Kind::Empty,
            EntryValue::Uniform { .. } => Kind::Uniform,
            EntryValue::Node { .. } => Kind::Node,
            EntryValue::NotResident => panic!("not resident in M1"),
        })
        .collect()
}

fn whole(c: ChunkKey) -> Shape {
    let lo = c.min_voxel();
    Shape::voxel_box(lo, lo + IVec3::splat(64)).unwrap()
}

/// A random edit near the surface layers `[ylo, yhi)`.
fn random_op(rng: &mut Rng, e: &Extent, ylo: i32, yhi: i32) -> EditOp {
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let p = IVec3::new(rng.range_i32(lo.x, hi.x + 1), rng.range_i32(ylo, yhi), rng.range_i32(lo.z, hi.z + 1));
    let mat = 1 + rng.below_u32(9) as u16;
    match rng.below_u32(4) {
        0 | 1 => {
            let c = I64Vec3::new(p.x as i64 * 256 + 128, p.y as i64 * 256 + 128, p.z as i64 * 256 + 128);
            let s = Shape::sphere(c, 256 * rng.range_i64(1, 12)).unwrap();
            if rng.chance(0.5) {
                EditOp::carve(s, MatFilter::Any)
            } else {
                EditOp::fill(s, mat, MatFilter::Any).unwrap()
            }
        }
        _ => {
            let d = IVec3::new(rng.range_i32(1, 20), rng.range_i32(1, 20), rng.range_i32(1, 20));
            let s = Shape::voxel_box(p, p + d).unwrap();
            if rng.chance(0.5) {
                EditOp::carve(s, MatFilter::Any)
            } else {
                EditOp::fill(s, mat, MatFilter::Any).unwrap()
            }
        }
    }
}

fn run(id: FixtureId, e: Extent, seed: u64, ticks: u64, cov: &mut Cov) {
    let jobs = JobSystem::new(0);
    let mut w = Fixture::canonical(id).build_region(e, &jobs).unwrap();
    let chunks = e.chunks_morton();
    let k0 = kinds(&w, &chunks);
    let node_ys: Vec<i32> =
        chunks.iter().zip(&k0).filter(|(_, k)| **k == Kind::Node).map(|(c, _)| c.y).collect();
    assert!(!node_ys.is_empty(), "{id}: the sub-extent has Node chunks");
    let (ylo, yhi) = (node_ys.iter().min().unwrap() * 64, (node_ys.iter().max().unwrap() + 1) * 64);
    cov.uniform_chunks += k0.iter().filter(|&&k| k == Kind::Uniform).count();
    // Directed targets: a Uniform chunk (if any) and two Node chunks, the second one above a
    // Uniform chunk if there is one (its top bricks get EXPOSURE when the Node chunk is carved).
    let at = |c: ChunkKey| chunks.iter().position(|&d| d == c).map(|i| k0[i]);
    let nodes: Vec<ChunkKey> =
        chunks.iter().zip(&k0).filter(|(_, k)| **k == Kind::Node).map(|(c, _)| *c).collect();
    assert!(nodes.len() >= 2, "{id}: two Node chunks");
    let uniform = chunks.iter().zip(&k0).rev().find(|(_, k)| **k == Kind::Uniform).map(|(c, _)| *c);
    let node_a = nodes[0];
    let node_b = nodes[1..]
        .iter()
        .copied()
        .find(|c| at(ChunkKey::new(0, c.x, c.y - 1, c.z)) == Some(Kind::Uniform))
        .unwrap_or(nodes[nodes.len() - 1]);

    let mut rng = Rng::new(seed, 0, 0xf1c);
    let mut p = EpochProducer::unlogged(&w, 0);
    let i0 = p.image(&w);
    let mut all: Vec<Arc<Epoch>> = vec![i0.clone()];
    let mut acc = Epoch::clone(&i0);
    let mut prev = i0.clone();
    let mut m = Mirror::new(e);
    m.apply(&i0).unwrap();
    assert_eq!(m.content_hash(), w.content_hash(), "{id}: V2 at 0");
    for t in 1..=ticks {
        let air = IVec3::new(e.min_voxel().x + 3, yhi.min(e.max_voxel().y - 8), e.min_voxel().z + 3);
        let batches: Vec<Vec<EditOp>> = match t {
            // A whole Node chunk (and a Uniform chunk, if any) carved, and a fill in the air in
            // the same apply: the carve's retired ids are the lowest free ones, so the fill
            // reuses them in the same pass.
            1 => {
                let mut ops = vec![EditOp::carve(whole(node_a), MatFilter::Any)];
                ops.extend(uniform.map(|c| EditOp::carve(whole(c), MatFilter::Any)));
                ops.push(
                    EditOp::fill(Shape::voxel_box(air, air + IVec3::splat(6)).unwrap(), 9, MatFilter::Any)
                        .unwrap(),
                );
                vec![ops]
            }
            // A Node chunk carved whole, then partly refilled in the next apply of the tick.
            2 => vec![
                vec![EditOp::carve(whole(node_b), MatFilter::Any)],
                vec![
                    EditOp::fill(
                        Shape::voxel_box(node_b.min_voxel(), node_b.min_voxel() + IVec3::splat(5)).unwrap(),
                        4,
                        MatFilter::Any,
                    )
                    .unwrap(),
                ],
            ],
            // Net-zero applies: an empty batch, and a fill of empties undone in the next apply.
            3 => {
                let s = Shape::voxel_box(air, air + IVec3::new(9, 4, 9)).unwrap();
                vec![
                    vec![],
                    vec![EditOp::fill(s, 11, MatFilter::Only(MatSet::new([0]))).unwrap()],
                    vec![EditOp::carve(s, MatFilter::Only(MatSet::new([11])))],
                ]
            }
            _ => (0..rng.below_u32(4))
                .map(|_| (0..1 + rng.below_u32(3)).map(|_| random_op(&mut rng, &e, ylo, yhi)).collect())
                .collect(),
        };
        let mut emptied = Vec::new();
        for ops in &batches {
            let before = kinds(&w, &chunks);
            let r = w.apply(t, ops);
            p.add_apply(&r.delta, &w);
            let after = kinds(&w, &chunks);
            if r.report.changed.is_empty() {
                cov.net_zero_applies += 1;
            }
            for (i, (b, a)) in before.iter().zip(&after).enumerate() {
                match (b, a) {
                    (Kind::Uniform, Kind::Node) => cov.uniform_to_node += 1,
                    (Kind::Uniform, Kind::Empty) => cov.uniform_to_empty += 1,
                    (Kind::Node, Kind::Empty) => emptied.push(i),
                    (Kind::Empty, Kind::Node) if emptied.contains(&i) => cov.node_empty_node_in_tick += 1,
                    _ => {}
                }
            }
        }
        let en = p.finish_tick(t, &w);
        let it = p.image(&w);
        // Coverage read from E(N): an id retired at one key and born at another in a one-apply
        // tick (same-pass reuse), and EXPOSURE inside chunks Uniform at N.
        let v = en.voxel();
        if batches.len() == 1 {
            cov.same_pass_reuse += v
                .retired()
                .iter()
                .filter(|(k, x)| v.changed().iter().any(|c| c.born() && c.id() == *x && c.key() != *k))
                .count();
        }
        let uniform_at_n: Vec<ChunkKey> = it
            .voxel()
            .entries()
            .iter()
            .filter(|(_, e)| matches!(e, LogicalEntry::Uniform { .. }))
            .map(|(c, _)| *c)
            .collect();
        cov.exposure_in_uniform +=
            v.kept().iter().filter(|k| k.flags() & 1 != 0 && uniform_at_n.contains(&k.key().chunk())).count();
        // V1.
        assert_eq!(
            merge(&prev, &en).unwrap().canonical_bytes(),
            it.canonical_bytes(),
            "{id}: merge(I({}), E({t}))",
            t - 1
        );
        acc = merge(&acc, &en).unwrap();
        assert_eq!(acc.canonical_bytes(), it.canonical_bytes(), "{id}: fold to {t}");
        // V2.
        m.apply(&en).unwrap();
        assert_eq!(m.content_hash(), w.content_hash(), "{id}: V2 at {t}");
        all.push(en);
        prev = it;
    }
    assert_eq!(fold(&all).unwrap().digest(), prev.digest(), "{id}: fold(I(0), E(1..={ticks}))");
}

/// V1 and V2 on W-TG, W-RUB-M1 and W-CITY sub-extents (see the module documentation).
#[test]
fn v1_v2_on_fixture_sub_extents() {
    let mut cov = Cov::default();
    for (i, &(id, min, size)) in CASES.iter().enumerate() {
        run(id, region(min, size), 40 + i as u64, 14, &mut cov);
    }
    eprintln!("fixture coverage {cov:?}");
    let c = cov;
    let mut required = vec![
        ("same-pass reuse", c.same_pass_reuse),
        ("Node -> Empty -> Node in one tick", c.node_empty_node_in_tick),
        ("net-zero applies", c.net_zero_applies),
    ];
    if c.uniform_chunks > 0 {
        required.extend([
            ("Uniform -> Node", c.uniform_to_node),
            ("Uniform -> Empty", c.uniform_to_empty),
            ("EXPOSURE inside a Uniform chunk", c.exposure_in_uniform),
        ]);
    }
    for (name, v) in required {
        assert!(v > 0, "the fixture streams never reach {name}: {c:?}");
    }
}
