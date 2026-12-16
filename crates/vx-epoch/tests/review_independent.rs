//! Independent review of ADR 0021 stage A (AGENTS.md rule 8), against the reference in
//! `review/reference.rs`, which was written from the ADR alone and shares no code with `src/`.
//!
//! - `producer_epochs_and_images_equal_the_reference`: on random edit streams over two small
//!   worlds (one built with Uniform, Node and Empty chunks, one built empty), every E(N) equals
//!   the fold of its per-apply transitions built from world snapshots and the apply's report
//!   (P6, §2 "Meaning", §5); every I(N) equals §2's image of the snapshot; digests are XXH64 of
//!   the reference stream; the reference's content hash equals the world's (V2's oracle).
//! - `folds_and_mirror_effects_equal_the_reference`: random windows in random bracketings equal
//!   the reference's sequential application, both over the engine's epochs and over the per-apply
//!   chain (P2, P3, P5); the engine's `Mirror` holds the reference's state and reports its effect.
//! - `perturbed_windows_obey_p1_p3_p4_and_validation`: a valid window with one record perturbed
//!   is decoded (compared with the reference's VR1–VR10) and merged; whenever the true state
//!   admits the pair, the merge succeeds and equals the reference (P1, P3); whenever the merge
//!   fails, the true state does not admit it (P4). Revision 7: the engine's `Mirror` admits
//!   exactly the pairs the reference admits, and `merge` never panics or returns an invalid
//!   epoch.

use std::collections::BTreeMap;
use std::sync::Arc;

use vx_core::{I64Vec3, IVec3, Rng, StableHasher, xxh64};
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::epoch_reference::Mirror;
use vx_epoch::{DecodeError, Epoch, EpochProducer, MergeError, merge};
use vx_voxel::{BrickKey, EditOp, Extent, MatFilter, MatSet, Shape, VoxelWorld};

#[path = "review/reference.rs"]
mod reference;
use reference::*;

/// Compares an engine epoch with the reference, field by field first for a readable failure.
fn assert_same(e: &Epoch, want: &RefEpoch, ctx: &str) {
    let got = decode(&e.canonical_bytes());
    assert_eq!(got.from, want.from, "{ctx}: from");
    assert_eq!(got.to, want.to, "{ctx}: to");
    assert_eq!(got.retired, want.retired, "{ctx}: retired");
    assert_eq!(got.changed.len(), want.changed.len(), "{ctx}: changed length");
    for (g, w) in got.changed.iter().zip(&want.changed) {
        assert_eq!(g, w, "{ctx}: changed");
    }
    assert_eq!(got.kept, want.kept, "{ctx}: kept");
    assert_eq!(got.entries, want.entries, "{ctx}: entries");
    let bytes = encode(want);
    assert_eq!(e.canonical_bytes(), bytes, "{ctx}: canonical bytes");
    assert_eq!(e.digest(), xxh64(&bytes, 0), "{ctx}: digest");
    let mut h = StableHasher::new();
    std::hash::Hasher::write(&mut h, &bytes);
    assert_eq!(e.digest(), std::hash::Hasher::finish(&h), "{ctx}: digest (StableHasher)");
}

// ---------------------------------------------------------------------------------------------
// Worlds and random edits.

fn extent() -> Extent {
    Extent::from_chunks(IVec3::ZERO, [2, 2, 2]).unwrap()
}

fn mixed_world() -> VoxelWorld {
    VoxelWorld::build(extent(), &|p: IVec3| {
        let (cx, cy, cz) = (p.x >> 6, p.y >> 6, p.z >> 6);
        match (cx, cy, cz) {
            (0, 0, 0) => 1,
            (1, 0, 0) => 2,
            (1, 0, 1) => 4,
            (0, 0, 1) => {
                let h = (p.x.wrapping_mul(73) ^ p.z.wrapping_mul(151)) & 15;
                if p.y < 20 + h { 3 } else { 0 }
            }
            (0, 1, 0) if (p.x + p.y + p.z) % 97 == 0 => 5,
            _ => 0,
        }
    })
    .unwrap()
}

fn q8(v: i32) -> i64 {
    v as i64 * 256 + 128
}

/// A random voxel, often on a chunk face so that edits reach neighbouring chunks.
fn voxel(rng: &mut Rng) -> IVec3 {
    let mut c = [0i32; 3];
    for v in c.iter_mut() {
        *v = if rng.chance(0.3) { 62 + rng.range_i32(0, 4) } else { rng.range_i32(-4, 132) };
    }
    IVec3::new(c[0], c[1], c[2])
}

/// One random op (materials 1..=6; 9 is reserved for net-zero pairs).
fn random_op(rng: &mut Rng) -> EditOp {
    let p = voxel(rng);
    let m = 1 + rng.below_u32(6) as u16;
    match rng.below_u32(9) {
        0 | 1 => EditOp::carve(
            Shape::sphere(I64Vec3::new(q8(p.x), q8(p.y), q8(p.z)), 256 * rng.range_i64(1, 10)).unwrap(),
            MatFilter::Any,
        ),
        2 | 3 => EditOp::fill(
            Shape::sphere(I64Vec3::new(q8(p.x), q8(p.y), q8(p.z)), 256 * rng.range_i64(1, 8)).unwrap(),
            m,
            MatFilter::Any,
        )
        .unwrap(),
        4 => {
            let b = IVec3::new(p.x >> 3 << 3, p.y >> 3 << 3, p.z >> 3 << 3);
            EditOp::fill(Shape::voxel_box(b, b + IVec3::splat(8)).unwrap(), m, MatFilter::Any).unwrap()
        }
        5 => {
            let b = IVec3::new(p.x >> 3 << 3, p.y >> 3 << 3, p.z >> 3 << 3);
            EditOp::carve(Shape::voxel_box(b, b + IVec3::splat(8)).unwrap(), MatFilter::Any)
        }
        6 => {
            let c = IVec3::new(rng.range_i32(0, 2) * 64, rng.range_i32(0, 2) * 64, rng.range_i32(0, 2) * 64);
            if rng.chance(0.5) {
                EditOp::carve(Shape::voxel_box(c, c + IVec3::splat(64)).unwrap(), MatFilter::Any)
            } else {
                EditOp::fill(Shape::voxel_box(c, c + IVec3::splat(64)).unwrap(), m, MatFilter::Any).unwrap()
            }
        }
        7 => {
            let q = voxel(rng);
            EditOp::carve(
                Shape::capsule(
                    I64Vec3::new(q8(p.x), q8(p.y), q8(p.z)),
                    I64Vec3::new(q8(q.x), q8(q.y), q8(q.z)),
                    256 * rng.range_i64(1, 4),
                )
                .unwrap(),
                MatFilter::Only(MatSet::new([1, 2, m])),
            )
        }
        _ => EditOp::fill(
            Shape::sphere(I64Vec3::new(q8(p.x), q8(p.y), q8(p.z)), 256 * rng.range_i64(1, 6)).unwrap(),
            m,
            MatFilter::Only(MatSet::new([0])),
        )
        .unwrap(),
    }
}

/// A random batch: empty, ordinary, or a net-zero pair (fill empties with 9, carve 9).
fn random_batch(rng: &mut Rng) -> Vec<EditOp> {
    match rng.below_u32(10) {
        0 => Vec::new(),
        1 => {
            let p = voxel(rng);
            let s =
                Shape::sphere(I64Vec3::new(q8(p.x), q8(p.y), q8(p.z)), 256 * rng.range_i64(1, 9)).unwrap();
            vec![
                EditOp::fill(s, 9, MatFilter::Only(MatSet::new([0]))).unwrap(),
                EditOp::carve(s, MatFilter::Only(MatSet::new([9]))),
            ]
        }
        _ => (0..1 + rng.below_u32(3)).map(|_| random_op(rng)).collect(),
    }
}

/// A recorded run: states S(0..=n), per-apply reference transitions per tick, the engine's
/// E(1..=n) and I(0..=n).
struct Run {
    extent: Extent,
    cov: Coverage,
    states: Vec<RefState>,
    applies: Vec<Vec<RefEpoch>>,
    epochs: Vec<Arc<Epoch>>,
    images: Vec<Arc<Epoch>>,
}

/// What a recorded run exercised (counted from the reference's per-apply transitions).
#[derive(Debug, Default, Clone, Copy)]
struct Coverage {
    /// An apply retires id x at one key and allocates x at another (same-pass reuse).
    same_pass_reuse: usize,
    /// A chunk goes Uniform -> Node / Uniform -> Empty in an apply.
    uniform_to_node: usize,
    uniform_to_empty: usize,
    /// A chunk is Node, then Empty, then Node again within one tick.
    node_empty_node_in_tick: usize,
    /// An apply that changes nothing (empty or net-zero batch).
    net_zero_applies: usize,
    /// A tick whose applies changed bricks but whose epoch lists a brick changed and restored.
    changed_and_restored: usize,
    /// An EXPOSURE record of E(N) inside a chunk that is Uniform at N.
    exposure_in_uniform: usize,
    /// Ticks with 0 applies and with 3 or more.
    empty_ticks: usize,
    multi_apply_ticks: usize,
}

impl Coverage {
    fn add(&mut self, o: &Coverage) {
        self.same_pass_reuse += o.same_pass_reuse;
        self.uniform_to_node += o.uniform_to_node;
        self.uniform_to_empty += o.uniform_to_empty;
        self.node_empty_node_in_tick += o.node_empty_node_in_tick;
        self.net_zero_applies += o.net_zero_applies;
        self.changed_and_restored += o.changed_and_restored;
        self.exposure_in_uniform += o.exposure_in_uniform;
        self.empty_ticks += o.empty_ticks;
        self.multi_apply_ticks += o.multi_apply_ticks;
    }
}

fn count_tick(cov: &mut Coverage, start: &RefState, ts: &[RefEpoch], e: &RefEpoch, end: &RefState) {
    if ts.is_empty() {
        cov.empty_ticks += 1;
    }
    if ts.len() >= 3 {
        cov.multi_apply_ticks += 1;
    }
    let mut prev = start.clone();
    let mut seen_empty_after_node: std::collections::BTreeSet<vx_voxel::ChunkKey> = Default::default();
    for t in ts {
        let born: BTreeMap<u32, BrickKey> =
            t.changed.iter().filter(|c| c.born).map(|c| (c.id, c.key)).collect();
        cov.same_pass_reuse += t.retired.iter().filter(|r| born.get(&r.1).is_some_and(|k| *k != r.0)).count();
        if t.retired.is_empty() && t.changed.is_empty() && t.kept.is_empty() && t.entries.is_empty() {
            cov.net_zero_applies += 1;
        }
        for &(c, en) in &t.entries {
            let was = prev.entries[&c];
            match (was, en) {
                (REntry::Uniform { .. }, REntry::Node) => cov.uniform_to_node += 1,
                (REntry::Uniform { .. }, REntry::Empty(_)) => cov.uniform_to_empty += 1,
                (REntry::Node, REntry::Empty(_)) => {
                    seen_empty_after_node.insert(c);
                }
                (REntry::Empty(_), REntry::Node) if seen_empty_after_node.contains(&c) => {
                    cov.node_empty_node_in_tick += 1
                }
                _ => {}
            }
            prev.entries.insert(c, en);
        }
    }
    for c in &e.changed {
        if !c.born && start.bricks.get(&c.key).map(|b| &b.content) == Some(&c.content) {
            cov.changed_and_restored += 1;
        }
    }
    for k in &e.kept {
        if k.flags & 1 != 0 && matches!(end.entries[&k.key.chunk()], REntry::Uniform { .. }) {
            cov.exposure_in_uniform += 1;
        }
    }
}

impl Run {
    fn e(&self, t: u64) -> &Arc<Epoch> {
        &self.epochs[t as usize - 1]
    }
}

/// Drives a world and the producer apply by apply and checks every tick against the reference:
/// E(t) equals the fold of the per-apply transitions built from snapshots (P6), the reference's
/// content hash equals the world's, and I(t) equals §2's image of the snapshot.
struct Recorder {
    w: VoxelWorld,
    gens: BTreeMap<u32, u16>,
    producer: EpochProducer,
    cur: RefState,
    ts: Vec<RefEpoch>,
    run: Run,
    label: String,
}

impl Recorder {
    fn new(w: VoxelWorld, label: &str) -> Recorder {
        let mut gens: BTreeMap<u32, u16> = BTreeMap::new();
        let s0 = snapshot(&w, &gens, 0);
        for b in s0.bricks.values() {
            gens.insert(b.id, 1); // the builder allocates on a fresh allocator: 0 + 1
        }
        let s0 = with_generations(s0, &gens);
        let mut producer = EpochProducer::unlogged(&w, 0);
        let i0 = producer.image(&w);
        assert_same(&i0, &image_of(&s0, 0).unwrap(), &format!("{label}: I(0)"));
        let run = Run {
            extent: w.extent(),
            cov: Coverage::default(),
            states: vec![s0.clone()],
            applies: Vec::new(),
            epochs: Vec::new(),
            images: vec![i0],
        };
        Recorder { w, gens, producer, cur: s0, ts: Vec::new(), run, label: label.to_string() }
    }

    /// One apply of tick `t`.
    fn apply(&mut self, t: u64, ops: &[EditOp]) {
        let r = self.w.apply(t, ops);
        self.producer.add_apply(&r.delta, &self.w);
        let after = snapshot(&self.w, &self.gens, t);
        track_generations(&self.cur, &after, &mut self.gens);
        let after = with_generations(after, &self.gens);
        self.ts.push(apply_transition(&self.cur, &after, &r.report, t - 1, t));
        self.cur = after;
    }

    /// Ends tick `t` and checks E(t), the content hash and I(t).
    fn finish(&mut self, t: u64) {
        let label = &self.label;
        let e = self.producer.finish_tick(t, &self.w);
        let ts = std::mem::take(&mut self.ts);
        let start = self.run.states.last().unwrap();
        let want = if ts.is_empty() {
            RefEpoch { from: Some(t - 1), to: t, ..RefEpoch::default() }
        } else {
            ref_fold(start, &ts, false).expect("per-apply chain applies")
        };
        assert_same(&e, &want, &format!("{label}: E({t})"));
        self.cur.to = Some(t);
        count_tick(&mut self.run.cov, start, &ts, &want, &self.cur);
        assert_eq!(
            xxh64(&content_stream(&self.cur), 0),
            self.w.content_hash(),
            "{label}: content hash at {t}"
        );
        let it = self.producer.image(&self.w);
        assert_same(&it, &image_of(&self.cur, t).unwrap(), &format!("{label}: I({t})"));
        self.run.states.push(self.cur.clone());
        self.run.applies.push(ts);
        self.run.epochs.push(e);
        self.run.images.push(it);
    }
}

fn record(w: VoxelWorld, seed: u64, ticks: u64) -> Run {
    let mut rng = Rng::new(seed, 0, 0x7e1);
    let mut rec = Recorder::new(w, &format!("seed {seed}"));
    let mut late_net_zero: Option<Shape> = None;
    for t in 1..=ticks {
        let n = if t == 3 { 1 + rng.below_u32(3) } else { rng.below_u32(4) };
        for i in 0..n {
            // A tick-level net-zero pair: fill empties with 9 in one apply, carve 9 in the next.
            let ops = if t == 3 && i == 0 {
                // Directed: carve chunk (1, 0, 1) whole (Uniform in the mixed world: Uniform ->
                // Empty), then the random edits of the tick may refill it (Empty -> Node).
                let c = IVec3::new(64, 0, 64);
                vec![EditOp::carve(Shape::voxel_box(c, c + IVec3::splat(64)).unwrap(), MatFilter::Any)]
            } else if let Some(s) = late_net_zero.take() {
                vec![EditOp::carve(s, MatFilter::Only(MatSet::new([9])))]
            } else if i + 1 < n && rng.chance(0.15) {
                let p = voxel(&mut rng);
                let s = Shape::sphere(I64Vec3::new(q8(p.x), q8(p.y), q8(p.z)), 256 * rng.range_i64(1, 9))
                    .unwrap();
                late_net_zero = Some(s);
                vec![EditOp::fill(s, 9, MatFilter::Only(MatSet::new([0]))).unwrap()]
            } else {
                random_batch(&mut rng)
            };
            rec.apply(t, &ops);
        }
        if let Some(s) = late_net_zero.take() {
            // Close a pending pair inside the same tick.
            rec.apply(t, &[EditOp::carve(s, MatFilter::Only(MatSet::new([9])))]);
        }
        rec.finish(t);
    }
    rec.run
}

#[test]
fn producer_epochs_and_images_equal_the_reference() {
    let mut kinds = [0usize; 6];
    let mut cov = Coverage::default();
    for seed in 0..6u64 {
        let w = if seed % 3 == 2 { VoxelWorld::new(extent()) } else { mixed_world() };
        let run = record(w, seed, 30);
        cov.add(&run.cov);
        for e in &run.epochs {
            let v = e.voxel();
            kinds[0] += v.retired().len();
            kinds[1] += v.changed().iter().filter(|c| c.born()).count();
            kinds[2] += v.changed().iter().filter(|c| !c.born()).count();
            kinds[3] += v.kept().iter().filter(|k| k.flags() & 1 != 0).count();
            kinds[4] += v.kept().iter().filter(|k| k.flags() & 2 != 0).count();
            kinds[5] += v.entries().len();
        }
    }
    // The streams reach every list (retired, born, changed, EXPOSURE, REPRESENTATION, entries)
    // and every case V1 names.
    eprintln!("lists {kinds:?}, coverage {cov:?}");
    assert!(kinds.iter().all(|&k| k > 0), "coverage {kinds:?}");
    let c = cov;
    for (name, v) in [
        ("same-pass reuse", c.same_pass_reuse),
        ("Uniform -> Node", c.uniform_to_node),
        ("Uniform -> Empty", c.uniform_to_empty),
        ("Node -> Empty -> Node in one tick", c.node_empty_node_in_tick),
        ("net-zero applies", c.net_zero_applies),
        ("changed and restored within a tick", c.changed_and_restored),
        ("EXPOSURE inside a Uniform chunk", c.exposure_in_uniform),
        ("empty ticks", c.empty_ticks),
        ("ticks with 3 or more applies", c.multi_apply_ticks),
    ] {
        assert!(v > 0, "the random streams never reach {name}: {c:?}");
    }
}

/// A random bracketing of `merge` over `es`.
fn bracket(es: &[Arc<Epoch>], rng: &mut Rng) -> Result<Epoch, MergeError> {
    if es.len() == 1 {
        return Ok(Epoch::clone(&es[0]));
    }
    let k = 1 + rng.below_u32(es.len() as u32 - 1) as usize;
    let l = bracket(&es[..k], rng)?;
    let r = bracket(&es[k..], rng)?;
    merge(&l, &r)
}

/// The reference's effect in the engine `Mirror`'s terms: (key, start, end, born, chg, mask, flags).
type Eff = (BrickKey, Option<u32>, Option<u32>, bool, bool, u8, u8);

fn ref_effect(s: &RefState, d: &Dirty) -> Vec<Eff> {
    d.iter()
        .map(|(&k, f)| match s.bricks.get(&k) {
            None => (k, f.start, None, false, false, 0, 0),
            Some(b) => (k, f.start, Some(b.id), f.born, f.chg, f.mask, f.flags),
        })
        .collect()
}

fn mirror_effect(m: &Mirror) -> Vec<Eff> {
    m.effect()
        .into_iter()
        .map(|(k, e)| (k, e.start.map(|i| i.0), e.end.map(|i| i.0), e.born, e.chg, e.mask, e.flags))
        .collect()
}

/// Checks the window E(a..=b) of `run` against the reference: a random bracketing and the left
/// fold equal the sequential application over the engine's epochs and over the per-apply chain
/// (P2, P3, P6); the fold onto I(a − 1) equals I(b) (P5); the engine's `Mirror` holds the
/// reference's bricks and content hash and reports its effect, one by one and folded.
fn check_window(run: &Run, a: u64, b: u64, rng: &mut Rng, ctx: &str) {
    let es: Vec<Arc<Epoch>> = (a..=b).map(|t| run.e(t).clone()).collect();
    // Over the engine's epochs.
    let refs: Vec<RefEpoch> = es.iter().map(|e| decode(&e.canonical_bytes())).collect();
    let want = ref_fold(&run.states[a as usize - 1], &refs, true).unwrap();
    let f = bracket(&es, rng).unwrap();
    assert_same(&f, &want, &format!("{ctx} F({a}..{b})"));
    assert_same(&vx_epoch::fold(&es).unwrap(), &want, &format!("{ctx} left fold {a}..{b}"));
    // Over the per-apply chain (P6 and P3 at once).
    let mut chain: Vec<RefEpoch> = (a..=b).flat_map(|t| run.applies[t as usize - 1].clone()).collect();
    let want2 = if chain.is_empty() {
        RefEpoch { from: Some(a - 1), to: b, ..RefEpoch::default() }
    } else {
        chain[0].from = Some(a - 1);
        chain.last_mut().unwrap().to = b;
        ref_fold(&run.states[a as usize - 1], &chain, false).unwrap()
    };
    assert_eq!(want, want2, "{ctx}: fold of E({a}..{b}) vs the per-apply chain");
    // Onto an image (P5).
    let mut with_image = vec![run.images[a as usize - 1].clone()];
    with_image.extend(es.iter().cloned());
    let img = bracket(&with_image, rng).unwrap();
    assert_same(&img, &image_of(&run.states[b as usize], b).unwrap(), &format!("{ctx} I({})+E..{b}", a - 1));
    // The engine's Mirror: state and effect equal the reference's, one by one and folded.
    let mut m = Mirror::new(run.extent);
    m.apply(&run.images[a as usize - 1]).unwrap();
    m.ack();
    let mut m2 = m.clone();
    for e in &es {
        m.apply(e).unwrap();
    }
    m2.apply(&f).unwrap();
    let mut s = run.states[a as usize - 1].clone();
    let mut d = Dirty::new();
    for r in &refs {
        ref_apply(&mut s, &mut d, r, true).unwrap();
    }
    let want_eff = ref_effect(&s, &d);
    assert_eq!(mirror_effect(&m), want_eff, "{ctx}: Mirror effect over E({a}..{b})");
    assert_eq!(mirror_effect(&m2), want_eff, "{ctx}: Mirror effect of F({a}..{b})");
    let held: Vec<(BrickKey, u32, u16)> = m.bricks().map(|(k, b)| (k, b.id.0, b.generation)).collect();
    let want_held: Vec<(BrickKey, u32, u16)> =
        s.bricks.iter().map(|(k, b)| (*k, b.id, b.generation)).collect();
    assert_eq!(held, want_held, "{ctx}: Mirror bricks at {b}");
    assert_eq!(m.content_hash(), xxh64(&content_stream(&s), 0), "{ctx}: Mirror content hash");
}

#[test]
fn folds_and_mirror_effects_equal_the_reference() {
    let mut windows = 0;
    for seed in 10..14u64 {
        let w = if seed == 13 { VoxelWorld::new(extent()) } else { mixed_world() };
        let run = record(w, seed, 24);
        let n = run.epochs.len() as u64;
        let mut rng = Rng::new(seed, 1, 0xf01d);
        for _ in 0..40 {
            let a = 1 + rng.below_u64(n);
            let b = a + rng.below_u64((n - a + 1).min(8));
            check_window(&run, a, b, &mut rng, &format!("seed {seed}"));
            windows += 1;
        }
    }
    assert_eq!(windows, 160);
}

/// Huge epochs (review): a 4 × 1 × 4-chunk world built Uniform is carved whole in one apply (16
/// Uniform → Empty, 8,192 bricks retired), refilled whole (Empty → Node, 8,192 born bricks),
/// half carved and half recoloured in two applies, left alone for a tick, and refilled with
/// another material. Every tick equals the reference and so does every window.
#[test]
fn huge_epochs_equal_the_reference() {
    let ext = Extent::from_chunks(IVec3::ZERO, [4, 1, 4]).unwrap();
    let w = VoxelWorld::build(ext, &|_p: IVec3| 1).unwrap();
    let mut rec = Recorder::new(w, "huge");
    let all = || Shape::voxel_box(IVec3::ZERO, IVec3::new(256, 64, 256)).unwrap();
    let low = Shape::voxel_box(IVec3::ZERO, IVec3::new(128, 64, 256)).unwrap();
    let high = Shape::voxel_box(IVec3::new(128, 0, 0), IVec3::new(256, 64, 256)).unwrap();
    rec.apply(1, &[EditOp::carve(all(), MatFilter::Any)]);
    rec.finish(1);
    rec.apply(2, &[EditOp::fill(all(), 2, MatFilter::Any).unwrap()]);
    rec.finish(2);
    rec.apply(3, &[EditOp::carve(low, MatFilter::Any)]);
    rec.apply(3, &[EditOp::fill(high, 3, MatFilter::Any).unwrap()]);
    rec.finish(3);
    rec.finish(4);
    rec.apply(5, &[EditOp::fill(all(), 4, MatFilter::Any).unwrap()]);
    rec.finish(5);
    let run = rec.run;
    // (retired, born, changed, kept, entries) per tick.
    let lens: Vec<[usize; 5]> = run
        .epochs
        .iter()
        .map(|e| {
            let v = e.voxel();
            let born = v.changed().iter().filter(|c| c.born()).count();
            [v.retired().len(), born, v.changed().len() - born, v.kept().len(), v.entries().len()]
        })
        .collect();
    assert_eq!(
        lens,
        vec![[8192, 0, 0, 0, 16], [0, 8192, 0, 0, 16], [4096, 0, 4096, 0, 8], [0; 5], [0, 4096, 4096, 0, 8]]
    );
    let mut rng = Rng::new(99, 0, 0x419e);
    for a in 1..=5 {
        for b in a..=5 {
            check_window(&run, a, b, &mut rng, "huge");
        }
    }
}

/// Generation wrap (ADR 0020 §6: generations are `u16`, wrapping, never reset; ADR 0021 Q12):
/// one brick's content toggles in 65,536 applies over ticks 2 and 3, so at tick 3 its id,
/// generation and content equal those at tick 1. E(2), E(3) and their fold still list it as
/// changed (the fold's record equals I(1)'s brick in id, generation and content), the `Mirror`'s
/// effect over the window is `chg`, and every window equals the reference: nothing decides
/// "changed" by comparing generations.
#[test]
fn generation_wrap_keeps_the_change() {
    let ext = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
    let mut rec = Recorder::new(VoxelWorld::new(ext), "wrap");
    let one = |p: IVec3| Shape::voxel_box(p, p + IVec3::splat(1)).unwrap();
    let x = IVec3::new(1, 0, 0);
    rec.apply(1, &[EditOp::fill(one(IVec3::ZERO), 1, MatFilter::Any).unwrap()]);
    rec.finish(1);
    for t in 2..=3 {
        for i in 0..32_768u32 {
            let op = if i % 2 == 0 {
                EditOp::fill(one(x), 2, MatFilter::Any).unwrap()
            } else {
                EditOp::carve(one(x), MatFilter::Any)
            };
            rec.apply(t, &[op]);
        }
        rec.finish(t);
    }
    let run = rec.run;
    let i1 = decode(&run.images[1].canonical_bytes());
    let i3 = decode(&run.images[3].canonical_bytes());
    assert_eq!(i1.changed.len(), 1);
    assert_eq!(i1.changed, i3.changed, "id, generation and content are back after 65,536 changes");
    let start = &i1.changed[0];
    let e2 = decode(&run.e(2).canonical_bytes());
    assert_eq!(e2.changed.len(), 1);
    assert_eq!(e2.changed[0].generation, start.generation.wrapping_add(32_768));
    let f = decode(&vx_epoch::fold(&[run.e(2).clone(), run.e(3).clone()]).unwrap().canonical_bytes());
    assert_eq!(f.changed.len(), 1, "the fold keeps the change");
    let c = &f.changed[0];
    assert_eq!(
        (c.key, c.id, c.generation, &c.content, c.born),
        (start.key, start.id, start.generation, &start.content, false)
    );
    assert!(c.mask != 0 && c.mask != 0xFF, "one N2 block changed: {:#x}", c.mask);
    let mut m = Mirror::new(run.extent);
    m.apply(&run.images[1]).unwrap();
    m.ack();
    m.apply(run.e(2)).unwrap();
    m.apply(run.e(3)).unwrap();
    let eff = m.effect();
    assert_eq!(eff.len(), 1);
    assert!(eff[0].1.chg && !eff[0].1.born && eff[0].1.start == eff[0].1.end);
    let mut rng = Rng::new(7, 0, 0x3a9);
    for a in 1..=3 {
        for b in a..=3 {
            check_window(&run, a, b, &mut rng, "wrap");
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Perturbations.

/// One random perturbation of `e` (lists re-sorted; duplicate keys may remain on purpose).
fn perturb(e: &RefEpoch, rng: &mut Rng, ids: &[u32]) -> RefEpoch {
    let mut p = e.clone();
    let pick_id = |rng: &mut Rng| -> u32 {
        if !ids.is_empty() && rng.chance(0.8) {
            ids[rng.below_u32(ids.len() as u32) as usize]
        } else {
            rng.below_u32(4096)
        }
    };
    let key_near = |rng: &mut Rng, k: BrickKey| -> BrickKey {
        BrickKey::lod0(k.x + rng.range_i32(-1, 2), k.y + rng.range_i32(-1, 2), k.z + rng.range_i32(-1, 2))
    };
    let any_key =
        |rng: &mut Rng| BrickKey::lod0(rng.range_i32(0, 16), rng.range_i32(0, 16), rng.range_i32(0, 16));
    match rng.below_u32(14) {
        0 if !p.retired.is_empty() => {
            let i = rng.below_u32(p.retired.len() as u32) as usize;
            p.retired[i].1 = pick_id(rng);
        }
        1 if !p.retired.is_empty() => {
            let i = rng.below_u32(p.retired.len() as u32) as usize;
            p.retired.remove(i);
        }
        2 if !p.changed.is_empty() => {
            let i = rng.below_u32(p.changed.len() as u32) as usize;
            let c = &mut p.changed[i];
            c.born = !c.born;
            c.mask = if c.born { 0xFF } else { 1 << rng.below_u32(8) };
        }
        3 if !p.changed.is_empty() => {
            let i = rng.below_u32(p.changed.len() as u32) as usize;
            p.changed[i].id = pick_id(rng);
        }
        4 if !p.kept.is_empty() => {
            let i = rng.below_u32(p.kept.len() as u32) as usize;
            if rng.chance(0.5) {
                p.kept[i].id = pick_id(rng);
            } else {
                p.kept[i].generation = p.kept[i].generation.wrapping_add(1);
            }
        }
        5 if !p.kept.is_empty() => {
            let i = rng.below_u32(p.kept.len() as u32) as usize;
            let k = &mut p.kept[i];
            k.flags = 1 + rng.below_u32(3) as u8;
            k.uniform =
                if k.flags & 2 != 0 { Some(k.uniform.unwrap_or(1 + rng.below_u32(6) as u16)) } else { None };
        }
        6 => {
            let k = match p.changed.first() {
                Some(c) if rng.chance(0.7) => key_near(rng, c.key),
                _ => any_key(rng),
            };
            let id = pick_id(rng);
            p.retired.push((k, id));
        }
        7 => {
            let k = match p.retired.first() {
                Some(r) if rng.chance(0.5) => r.0,
                _ => any_key(rng),
            };
            let id = pick_id(rng);
            p.changed.push(RChanged {
                key: k,
                id,
                generation: 1,
                mask: 0xFF,
                born: true,
                content: RContent::Uniform(3),
            });
        }
        8 if !p.changed.is_empty() => {
            let i = rng.below_u32(p.changed.len() as u32) as usize;
            p.changed[i].content = RContent::Uniform(1 + rng.below_u32(6) as u16);
        }
        9 if p.changed.len() >= 2 => {
            let i = rng.below_u32(p.changed.len() as u32) as usize;
            let j = rng.below_u32(p.changed.len() as u32) as usize;
            let t = p.changed[i].id;
            p.changed[i].id = p.changed[j].id;
            p.changed[j].id = t;
        }
        10 if !p.entries.is_empty() => {
            let i = rng.below_u32(p.entries.len() as u32) as usize;
            p.entries[i].1 = match rng.below_u32(3) {
                0 => REntry::Empty([1, 0, 2, 0, 3, 15]),
                1 => REntry::Node,
                _ => REntry::Uniform { material: 2, base: pick_id(rng) },
            };
        }
        11 if !p.entries.is_empty() => {
            let i = rng.below_u32(p.entries.len() as u32) as usize;
            p.entries.remove(i);
        }
        12 => {
            // A kept EXPOSURE record for a key that is listed nowhere.
            let k = any_key(rng);
            let id = pick_id(rng);
            p.kept.push(RKept { key: k, id, generation: 1, flags: 1, uniform: None });
        }
        _ if !p.changed.is_empty() => {
            let i = rng.below_u32(p.changed.len() as u32) as usize;
            p.changed.remove(i);
        }
        _ => {}
    }
    p.retired.sort_by_key(|r| r.0);
    p.changed.sort_by_key(|a| a.key);
    p.kept.sort_by_key(|a| a.key);
    p
}

/// The engine's merge, with a debug-build self-check panic reported as `None`.
fn try_merge(x: &Epoch, y: &Epoch) -> Option<Result<Epoch, MergeError>> {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| merge(x, y)));
    std::panic::set_hook(prev);
    r.ok()
}

/// What the true state does with x, then y.
enum Admit {
    /// It applies both; the expected merge.
    Yes(RefEpoch),
    /// It refuses (revision 7: including a y that disagrees with the representation, F3).
    No(#[allow(dead_code)] String),
}

/// Before revision 7 a third outcome existed: the reference consumer admitted a y that
/// disagreed with x's representation (a chunk leaving Uniform without listing its bricks, a
/// brick left in an Empty chunk, a Node chunk without a brick), and the merge could not equal
/// the sequential result. Revision 7 makes those preconditions of §8.5 (in `ref_apply`), so the
/// image of an admitted state always exists.
fn admit(start: &RefState, x: &RefEpoch, y: &RefEpoch) -> Admit {
    if x.from.is_some() {
        return match ref_fold(start, &[x.clone(), y.clone()], true) {
            Ok(e) => Admit::Yes(e),
            Err(e) => Admit::No(e),
        };
    }
    let mut s = start.clone();
    let mut d = Dirty::new();
    if let Err(e) = ref_apply(&mut s, &mut d, x, true) {
        return Admit::No(e);
    }
    if let Err(e) = ref_apply(&mut s, &mut d, y, true) {
        return Admit::No(e);
    }
    Admit::Yes(image_of(&s, y.to).unwrap_or_else(|e| panic!("an admitted state has no image: {e}")))
}

#[derive(Debug, Default)]
struct Tally {
    decoded: usize,
    rejected: usize,
    admitted_ok: usize,
    refused_err: usize,
    refused_ok: usize,
    refused_panic: usize,
}

#[test]
fn perturbed_windows_obey_p1_p3_p4_and_validation() {
    let mut tally = Tally::default();
    let mut rule_hist = [0usize; 11];
    for seed in 20..23u64 {
        let run = record(mixed_world(), seed, 20);
        let n = run.epochs.len() as u64;
        let mut rng = Rng::new(seed, 2, 0xbad);
        for _ in 0..400 {
            let a = 1 + rng.below_u64(n - 1);
            let b = a + rng.below_u64((n - a).min(4));
            let c = b + 1 + rng.below_u64((n - b).min(4));
            let with_image = rng.chance(0.3);
            let mut xs: Vec<Arc<Epoch>> = Vec::new();
            if with_image {
                xs.push(run.images[a as usize - 1].clone());
            }
            xs.extend((a..=b).map(|t| run.e(t).clone()));
            let x = vx_epoch::fold(&xs).unwrap();
            let ys: Vec<Arc<Epoch>> = (b + 1..=c).map(|t| run.e(t).clone()).collect();
            let y = vx_epoch::fold(&ys).unwrap();
            let (xr, yr) = (decode(&x.canonical_bytes()), decode(&y.canonical_bytes()));
            let ids: Vec<u32> = xr
                .retired
                .iter()
                .map(|r| r.1)
                .chain(xr.changed.iter().map(|c| c.id))
                .chain(yr.changed.iter().map(|c| c.id))
                .chain(yr.retired.iter().map(|r| r.1))
                .collect();
            // Perturb y (or, for non-image windows, sometimes x).
            let perturb_x = !with_image && rng.chance(0.3);
            let (xp, yp) = if perturb_x {
                (perturb(&xr, &mut rng, &ids), yr.clone())
            } else {
                (xr.clone(), perturb(&yr, &mut rng, &ids))
            };
            let target = if perturb_x { &xp } else { &yp };
            let decoded = Epoch::from_canonical_bytes(&encode(target), &run.extent);
            let want_rule = ref_validate(target, Some(&run.extent));
            match (&decoded, want_rule) {
                (Ok(_), Ok(())) => {}
                (Err(DecodeError::Invalid(v)), Err(r)) => {
                    let got = format!("{:?}", v.rule);
                    assert_eq!(got, format!("Vr{r}"), "seed {seed}: rule for {target:?}");
                    rule_hist[r as usize] += 1;
                }
                (Err(DecodeError::InvalidEntry), Err(7)) => rule_hist[7] += 1,
                (got, want) => panic!("seed {seed}: decoder {got:?} vs reference {want:?} for {target:?}"),
            }
            let Ok(te) = decoded else {
                tally.rejected += 1;
                continue;
            };
            tally.decoded += 1;
            let (xe, ye) = if perturb_x { (te, y.clone()) } else { (x.clone(), te) };
            // The true state at x.from (or the empty world for an image).
            let start = if with_image { RefState::default() } else { run.states[a as usize - 1].clone() };
            let admitted = admit(&start, &xp, &yp);
            // The engine's reference consumer from the same true state agrees with the review's.
            let mut m = Mirror::new(run.extent);
            if !with_image {
                m.apply(&run.images[a as usize - 1]).unwrap();
            }
            let mirror_admits = m.apply(&xe).is_ok() && m.apply(&ye).is_ok();
            assert_eq!(mirror_admits, matches!(admitted, Admit::Yes(_)), "seed {seed}: Mirror vs reference");
            let got = try_merge(&xe, &ye);
            if let Some(Ok(m)) = &got {
                // Revision 7: merge never returns an invalid epoch (P4's other half).
                assert_eq!(m.validate(&run.extent), Ok(()), "seed {seed}: merge returned an invalid epoch");
            }
            match (admitted, got) {
                (Admit::Yes(want), Some(Ok(m))) => {
                    tally.admitted_ok += 1;
                    assert_same(&m, &want, &format!("seed {seed}: P3 on a perturbed window"));
                }
                (Admit::Yes(_), other) => {
                    panic!("seed {seed}: P1: the true state admits x then y, merge gave {other:?}")
                }
                (Admit::No(_), Some(Err(_))) => tally.refused_err += 1,
                (Admit::No(_), Some(Ok(_))) => tally.refused_ok += 1,
                (Admit::No(_), None) => tally.refused_panic += 1,
            }
        }
    }
    eprintln!("perturbation tally {tally:?}, rules {rule_hist:?}");
    assert!(
        tally.decoded > 100 && tally.rejected > 100 && tally.refused_err > 20 && tally.admitted_ok > 20,
        "{tally:?}"
    );
    // Revision 7: no merge panics (before it, normalization's self-check could, F3 (d)).
    assert_eq!(tally.refused_panic, 0, "{tally:?}");
}
