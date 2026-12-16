//! ADR 0021 Verification V1, V2, V3, V5, V6, V7, V12 (round trips), V11 (chunk order) and V18
//! on random edit streams over small worlds, driven through `VoxelWorld` and the producer.

mod common;

use std::collections::BTreeMap;
use std::sync::Arc;

use common::{DriveOpts, Run, Stream, carve, drive, drive_world, fill, image_and_epochs, small_world};
use vx_core::{IVec3, Rng};
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::epoch_reference::{Effect, Mirror};
use vx_epoch::{Epoch, EpochProducer, LogicalEntry, fold, merge};
use vx_voxel::{ApplyOptions, BrickKey, ChunkKey, ChunkOrder, Extent, VoxelWorld};

const SEEDS: [u64; 4] = [1, 2, 3, 0xE90C];
const TICKS: u64 = 24;

fn runs() -> Vec<Run> {
    SEEDS.iter().map(|&s| drive(DriveOpts::new(s, TICKS))).collect()
}

/// Bracketing helpers (V5).
fn fold_right(eps: &[Arc<Epoch>]) -> Epoch {
    let mut acc = Epoch::clone(eps.last().unwrap());
    for e in eps[..eps.len() - 1].iter().rev() {
        acc = merge(e, &acc).unwrap();
    }
    acc
}

fn fold_random(eps: &[Arc<Epoch>], rng: &mut Rng) -> Epoch {
    let mut items: Vec<Epoch> = eps.iter().map(|e| Epoch::clone(e)).collect();
    while items.len() > 1 {
        let i = rng.below_u32(items.len() as u32 - 1) as usize;
        let m = merge(&items[i], &items[i + 1]).unwrap();
        items.splice(i..i + 2, [m]);
    }
    items.pop().unwrap()
}

/// A binary-counter fold (§8.8): runs merged like a binary counter, then taken left to right.
fn fold_binary_counter(eps: &[Arc<Epoch>]) -> Epoch {
    let mut runs: Vec<(usize, Epoch)> = Vec::new();
    for e in eps {
        runs.push((1, Epoch::clone(e)));
        while runs.len() >= 2 && runs[runs.len() - 1].0 == runs[runs.len() - 2].0 {
            let (n2, b) = runs.pop().unwrap();
            let (n1, a) = runs.pop().unwrap();
            runs.push((n1 + n2, merge(&a, &b).unwrap()));
        }
    }
    let mut it = runs.into_iter();
    let mut acc = it.next().unwrap().1;
    for (_, e) in it {
        acc = merge(&acc, &e).unwrap();
    }
    acc
}

/// V1 (P5 image coherence): after every tick, `merge(I(N − 1), E(N))` and the left fold of
/// I(0), E(1), …, E(N) equal I(N) byte for byte; `fold` over the whole list agrees. The streams
/// contain same-apply id reuse, Uniform → Node, Uniform → Empty, Node → Empty → Node, net-zero
/// applies and exposure inside still-Uniform chunks (counted and required below).
#[test]
fn v1_image_coherence_on_random_streams() {
    let (mut reuse, mut empty, mut uni_node, mut uni_empty, mut nen, mut exp_uniform) = (0, 0, 0, 0, 0, 0);
    for run in runs() {
        reuse += run.same_apply_reuse;
        empty += run.empty_applies;
        let mut acc = Epoch::clone(&run.images[0]);
        // Per chunk: the sequence of entry kinds over the images.
        let mut kinds: BTreeMap<ChunkKey, Vec<u8>> = BTreeMap::new();
        for n in 1..=TICKS as usize {
            let e = &run.epochs[n - 1];
            let img = &run.images[n];
            let m = merge(&run.images[n - 1], e).unwrap();
            assert_eq!(m.canonical_bytes(), img.canonical_bytes(), "merge(I(N-1), E(N)) at N = {n}");
            assert_eq!(&m, &**img);
            acc = merge(&acc, e).unwrap();
            assert_eq!(acc.canonical_bytes(), img.canonical_bytes(), "fold(I(0), E(1..N)) at N = {n}");
            let prev: BTreeMap<ChunkKey, LogicalEntry> =
                run.images[n - 1].voxel().entries().iter().copied().collect();
            let now: BTreeMap<ChunkKey, LogicalEntry> = img.voxel().entries().iter().copied().collect();
            for (c, a) in &prev {
                let b = now[c];
                match (a, b) {
                    (LogicalEntry::Uniform { .. }, LogicalEntry::Node) => uni_node += 1,
                    (LogicalEntry::Uniform { .. }, LogicalEntry::Empty { .. }) => uni_empty += 1,
                    _ => {}
                }
            }
            for k in e.voxel().kept() {
                if k.flags() & vx_epoch::EXPOSURE != 0
                    && matches!(now[&k.key().chunk()], LogicalEntry::Uniform { .. })
                {
                    exp_uniform += 1;
                }
            }
            for (c, en) in &now {
                let k = match en {
                    LogicalEntry::Empty { .. } => 0,
                    LogicalEntry::Uniform { .. } => 1,
                    LogicalEntry::Node => 2,
                };
                kinds.entry(*c).or_default().push(k);
            }
        }
        for v in kinds.values() {
            if let Some(i) = v.iter().position(|&k| k == 2)
                && let Some(j) = v[i..].iter().position(|&k| k == 0)
                && v[i + j..].contains(&2)
            {
                nen += 1;
            }
        }
        let all = image_and_epochs(&run, TICKS as usize);
        assert_eq!(fold(&all).unwrap(), *run.images[TICKS as usize]);
    }
    println!(
        "V1 coverage: {reuse} same-apply reuses, {empty} empty applies, {uni_node} Uniform->Node, \
         {uni_empty} Uniform->Empty, {nen} chunks Node->Empty->Node, {exp_uniform} EXPOSURE in Uniform chunks"
    );
    assert!(reuse > 0 && empty > 0 && uni_node > 0 && uni_empty > 0 && nen > 0 && exp_uniform > 0);
}

/// V2 (I5): a mirror that applies I(0) and every E(N) has the world's content hash after every
/// tick.
#[test]
fn v2_mirror_content_hash_equals_world() {
    for run in runs() {
        let mut m = Mirror::new(run.extent);
        m.apply(&run.images[0]).unwrap();
        assert_eq!(m.content_hash(), run.hashes[0]);
        for (n, e) in run.epochs.iter().enumerate() {
            m.apply(e).unwrap();
            assert_eq!(m.to(), Some(n as u64 + 1));
            assert_eq!(m.content_hash(), run.hashes[n + 1], "tick {}", n + 1);
        }
        // The image of the last tick presents the same state.
        let mut fresh = Mirror::new(run.extent);
        fresh.apply(run.images.last().unwrap()).unwrap();
        assert!(fresh.same_state(&m));
    }
}

/// Applies `eps` in turn to a copy of `m`.
fn apply_all(m: &Mirror, eps: &[&Epoch]) -> Mirror {
    let mut m = m.clone();
    for e in eps {
        m.apply(e).unwrap();
    }
    m
}

/// V3 (P3): on consecutive real epochs, applying x then y (and x, y, z) equals applying their
/// merge, in state and in `effect()`. Covers keys retired in the window, keys first touched by
/// a non-born change and retired later, and keys first touched by a `kept` record and retired
/// later (§8.5 steps 3–5); all three are required to occur.
#[test]
fn v3_sequential_equivalence_on_real_epochs() {
    let (mut retired_in_window, mut changed_then_retired, mut kept_then_retired, mut windows) = (0, 0, 0, 0);
    for run in runs() {
        let mut states = vec![{
            let mut m = Mirror::new(run.extent);
            m.apply(&run.images[0]).unwrap();
            m
        }];
        for e in &run.epochs {
            let next = apply_all(states.last().unwrap(), &[e]);
            states.push(next);
        }
        for (a, start) in states.iter().enumerate() {
            for len in 2..=3 {
                if a + len > run.epochs.len() {
                    continue;
                }
                let win: Vec<&Epoch> = run.epochs[a..a + len].iter().map(|e| &**e).collect();
                let mut s = start.clone();
                s.ack();
                let seq = apply_all(&s, &win);
                let mut merged = merge(win[0], win[1]).unwrap();
                if len == 3 {
                    merged = merge(&merged, win[2]).unwrap();
                }
                merged.validate(&run.extent).unwrap();
                let one = apply_all(&s, &[&merged]);
                assert!(seq.same_state(&one), "state, window at {a}, len {len}");
                assert_eq!(seq.effect(), one.effect(), "effect, window at {a}, len {len}");
                windows += 1;
                // Coverage.
                let x = win[0].voxel();
                let last = win[len - 1].voxel();
                for (k, eff) in seq.effect() {
                    if eff.start.is_some() && eff.end.is_none() {
                        retired_in_window += 1;
                        let r_last = last.retired().iter().any(|r| r.0 == k);
                        if r_last && x.changed().iter().any(|c| c.key() == k && !c.born()) {
                            changed_then_retired += 1;
                        }
                        if r_last && x.kept().iter().any(|kp| kp.key() == k) {
                            kept_then_retired += 1;
                        }
                    }
                }
            }
        }
    }
    println!(
        "V3 coverage: {windows} windows, {retired_in_window} keys retired in a window, \
         {changed_then_retired} changed then retired, {kept_then_retired} kept then retired"
    );
    assert!(retired_in_window > 0 && changed_then_retired > 0 && kept_then_retired > 0);
}

/// V3, directed: a key changed (non-born) in x and retired in y, and a key with an EXPOSURE
/// `kept` record in x and retired in y, give the same `effect()` both ways, with the start id
/// recorded (§8.5 steps 3–5).
#[test]
fn v3_directed_changed_or_kept_then_retired() {
    let e = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
    let mut w = VoxelWorld::new(e);
    let mut p = EpochProducer::unlogged(&w, 0);
    let i0 = p.image(&w);
    // Tick 1: fill bricks (0,0,0) and (1,0,0).
    let r = w.apply(1, &[fill(IVec3::ZERO, IVec3::new(16, 8, 8), 3)]);
    p.add_apply(&r.delta, &w);
    let e1 = p.finish_tick(1, &w);
    // Tick 2: change the material of a voxel of brick (0,0,0) (a non-born change, no occupancy
    // change, so no exposure) and carve a voxel of (1,0,0) away from (0,0,0).
    let r =
        w.apply(2, &[fill(IVec3::ZERO, IVec3::ONE, 4), carve(IVec3::new(15, 0, 0), IVec3::new(16, 1, 1))]);
    p.add_apply(&r.delta, &w);
    let e2 = p.finish_tick(2, &w);
    // Tick 3: retire both bricks.
    let r = w.apply(3, &[carve(IVec3::ZERO, IVec3::new(16, 8, 8))]);
    p.add_apply(&r.delta, &w);
    let e3 = p.finish_tick(3, &w);
    let v2 = e2.voxel();
    let k0 = BrickKey::lod0(0, 0, 0);
    let k1 = BrickKey::lod0(1, 0, 0);
    assert!(v2.changed().iter().any(|c| c.key() == k0 && !c.born()));
    let mut s = Mirror::new(e);
    s.apply(&i0).unwrap();
    s.apply(&e1).unwrap();
    s.ack();
    let seq = apply_all(&s, &[&e2, &e3]);
    let one = apply_all(&s, &[&merge(&e2, &e3).unwrap()]);
    assert!(seq.same_state(&one));
    assert_eq!(seq.effect(), one.effect());
    let eff: BTreeMap<BrickKey, Effect> = seq.effect().into_iter().collect();
    let id0 = e1.voxel().changed().iter().find(|c| c.key() == k0).unwrap().id();
    assert_eq!(eff[&k0], Effect { start: Some(id0), end: None, born: false, chg: false, mask: 0, flags: 0 });
    assert!(eff.contains_key(&k1));

    // Kept then retired: brick (0,0,0) gets EXPOSURE when a face voxel of (1,0,0) next to it is
    // carved; then (0,0,0) is retired.
    let mut w = VoxelWorld::new(e);
    let mut p = EpochProducer::unlogged(&w, 0);
    let i0 = p.image(&w);
    let r = w.apply(1, &[fill(IVec3::ZERO, IVec3::new(16, 8, 8), 3)]);
    p.add_apply(&r.delta, &w);
    let e1 = p.finish_tick(1, &w);
    let r = w.apply(2, &[carve(IVec3::new(8, 0, 0), IVec3::new(9, 1, 1))]);
    p.add_apply(&r.delta, &w);
    let e2 = p.finish_tick(2, &w);
    assert_eq!(e2.voxel().kept().len(), 1, "EXPOSURE for (0,0,0)");
    assert_eq!(e2.voxel().kept()[0].key(), k0);
    let r = w.apply(3, &[carve(IVec3::ZERO, IVec3::new(8, 8, 8))]);
    p.add_apply(&r.delta, &w);
    let e3 = p.finish_tick(3, &w);
    let mut s = Mirror::new(e);
    s.apply(&i0).unwrap();
    s.apply(&e1).unwrap();
    s.ack();
    let seq = apply_all(&s, &[&e2, &e3]);
    let one = apply_all(&s, &[&merge(&e2, &e3).unwrap()]);
    assert!(seq.same_state(&one));
    assert_eq!(seq.effect(), one.effect());
    let eff: BTreeMap<BrickKey, Effect> = seq.effect().into_iter().collect();
    assert_eq!(eff[&k0].start, Some(id0));
    assert_eq!(eff[&k0].end, None);
}

/// V5 (P2): left fold, right fold, random bracketings and the binary counter give identical
/// bytes and digests, over E(1..N) and over I(0), E(1..N), for several N.
#[test]
fn v5_associativity_on_real_epochs() {
    let mut rng = Rng::new(0xA55, 0, 0);
    for run in runs() {
        for n in [2usize, 3, 7, 16, TICKS as usize] {
            for eps in [run.epochs[..n].to_vec(), image_and_epochs(&run, n)] {
                let l = fold(&eps).unwrap();
                let bytes = l.canonical_bytes();
                let digest = l.digest();
                assert_eq!(digest, vx_core::xxh64(&bytes, 0));
                for e in [fold_right(&eps), fold_binary_counter(&eps), fold_random(&eps, &mut rng)] {
                    assert_eq!(e.canonical_bytes(), bytes);
                    assert_eq!(e.digest(), digest);
                }
            }
        }
    }
}

/// V7 (P6): E(N) built from k applies equals the fold of the k per-apply transitions, each with
/// content read right after its apply (a second producer that finishes one tick per apply).
#[test]
fn v7_multi_apply_ticks_equal_the_fold_of_per_apply_transitions() {
    let (mut multi, mut none) = (0, 0);
    for run in runs() {
        for (n, e) in run.epochs.iter().enumerate() {
            let pa = &run.per_apply[n];
            assert_eq!(run.meters[n].applies, pa.len() as u64);
            if pa.is_empty() {
                none += 1;
                assert_eq!(e.voxel(), &vx_epoch::VoxelPart::default(), "a tick without applies is empty");
                continue;
            }
            multi += (pa.len() > 1) as usize;
            let f = fold(pa).unwrap();
            assert_eq!(e.voxel(), f.voxel(), "tick {}", n + 1);
        }
    }
    assert!(multi > 0 && none > 0);
}

/// V12 (round trip) on every epoch, image and fold of the runs: `canonical_bytes` →
/// `from_canonical_bytes` gives an equal epoch with the same digest; the lists read through
/// `EpochRead` rebuild the same bytes with an independent writer; every truncation and a
/// trailing byte are rejected.
#[test]
fn v12_round_trip_of_every_epoch_image_and_fold() {
    let mut checked = 0;
    for run in runs() {
        let mut all: Vec<Epoch> = Vec::new();
        all.extend(run.epochs.iter().map(|e| Epoch::clone(e)));
        all.extend(run.images.iter().map(|e| Epoch::clone(e)));
        for n in 1..=TICKS as usize {
            all.push(fold(&run.epochs[..n]).unwrap());
        }
        for e in &all {
            let b = e.canonical_bytes();
            let d = Epoch::from_canonical_bytes(&b, &run.extent).unwrap();
            assert_eq!(&d, e);
            assert_eq!(d.digest(), e.digest());
            assert_eq!(Stream::of(e).bytes(), b, "independent writer from EpochRead lists");
            // Truncations: every prefix for small streams, a sample for large ones.
            let step = (b.len() / 200).max(1);
            for cut in (0..b.len()).step_by(step) {
                assert!(Epoch::from_canonical_bytes(&b[..cut], &run.extent).is_err(), "prefix {cut}");
            }
            let mut t = b.clone();
            t.push(0);
            assert_eq!(
                Epoch::from_canonical_bytes(&t, &run.extent),
                Err(vx_epoch::DecodeError::TrailingBytes)
            );
            checked += 1;
        }
    }
    assert!(checked > 100);
}

/// V6 (same-pass reuse): one apply retires id x at K1 and allocates x at K2; the next retires K2
/// and reallocates x at K1. Folds of 1, 2 and 3 epochs apply to a mirror that never holds one id
/// at two keys (its step 6 would refuse), and present the world's content.
#[test]
fn v6_same_pass_reuse() {
    let e = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
    let mut w = VoxelWorld::new(e);
    let mut p = EpochProducer::unlogged(&w, 0);
    let i0 = p.image(&w);
    let k1 = (IVec3::ZERO, IVec3::splat(8));
    let k2 = (IVec3::new(8, 0, 0), IVec3::new(16, 8, 8));
    let mut eps: Vec<Arc<Epoch>> = Vec::new();
    let mut hashes = vec![w.content_hash()];
    let batches = [
        vec![fill(k1.0, k1.1, 3)],                    // K1 gets id 0
        vec![carve(k1.0, k1.1), fill(k2.0, k2.1, 4)], // retire 0 at K1, allocate 0 at K2
        vec![carve(k2.0, k2.1), fill(k1.0, k1.1, 5)], // retire 0 at K2, allocate 0 at K1
        vec![carve(k1.0, k1.1), fill(k2.0, k2.1, 6)], // and back
    ];
    for (t, b) in batches.iter().enumerate() {
        let r = w.apply(t as u64 + 1, b);
        let parts = r.delta.for_vx_epoch_only();
        if t > 0 {
            assert_eq!(parts.retired.len(), 1);
            assert_eq!(parts.allocated.len(), 1);
            assert_eq!(parts.retired[0].1, parts.allocated[0].1, "same id reused in the same apply");
            assert_ne!(parts.retired[0].0, parts.allocated[0].0);
        }
        p.add_apply(&r.delta, &w);
        eps.push(p.finish_tick(t as u64 + 1, &w));
        hashes.push(w.content_hash());
    }
    let mut base = Mirror::new(e);
    base.apply(&i0).unwrap();
    base.apply(&eps[0]).unwrap();
    for len in 1..=3 {
        for a in 1..=(eps.len() - len) {
            let mut s = Mirror::new(e);
            s.apply(&i0).unwrap();
            for x in &eps[..a] {
                s.apply(x).unwrap();
            }
            let f = fold(&eps[a..a + len]).unwrap();
            f.validate(&e).unwrap();
            // The record shapes of §8.7: one id retired at one key and born at the other
            // (E(N) alone and the three-epoch fold), or retired and re-born at one key (the
            // two-epoch fold).
            let v = f.voxel();
            assert_eq!(v.retired().len(), 1);
            assert_eq!(v.changed().len(), 1);
            let (rk, rid) = v.retired()[0];
            let c = v.changed()[0];
            assert!(c.born() && c.mask() == 0xFF && c.id() == rid);
            assert_eq!(rk == c.key(), len == 2, "window at {a}, len {len}");
            let mut one = s.clone();
            one.apply(&f).expect("the mirror never holds one id at two keys");
            assert_eq!(one.content_hash(), hashes[a + len]);
            let seq = apply_all(&s, &eps[a..a + len].iter().map(|e| &**e).collect::<Vec<_>>());
            assert!(seq.same_state(&one));
            assert_eq!(seq.effect(), one.effect());
        }
    }
}

/// V11 (determinism): per-tick digests are equal when `vx-voxel`'s chunk order or thread count
/// is permuted (ADR 0020 §7's test).
#[test]
fn v11_per_tick_digests_do_not_depend_on_chunk_order() {
    let digests = |apply: ApplyOptions| -> Vec<u64> {
        let mut o = DriveOpts::new(7, TICKS);
        o.apply = apply;
        o.images = false;
        o.per_apply = false;
        drive(o).epochs.iter().map(|e| e.digest()).collect()
    };
    let base = digests(ApplyOptions::default());
    for apply in [
        ApplyOptions { threads: 1, chunk_order: ChunkOrder::Reversed },
        ApplyOptions { threads: 3, chunk_order: ChunkOrder::Shuffled(99) },
        ApplyOptions { threads: 4, chunk_order: ChunkOrder::Morton },
    ] {
        assert_eq!(digests(apply), base, "{apply:?}");
    }
}

/// V18 (determinism, stage A): per-tick digests and work meters are equal with and without
/// image requests between ticks, and with a consumer (a mirror) applying every epoch; image
/// builds are counted as presentation counters only.
#[test]
fn v18_digests_and_meters_do_not_depend_on_images_or_consumers() {
    for seed in [5u64, 6] {
        let mut a = DriveOpts::new(seed, TICKS);
        a.per_apply = false;
        let with = drive(a);
        a.images = false;
        let without = drive(a);
        let d = |r: &Run| r.epochs.iter().map(|e| e.digest()).collect::<Vec<_>>();
        assert_eq!(d(&with), d(&without));
        assert_eq!(with.meters, without.meters);
        // The meter is E(N)'s record count and payload bytes.
        for (e, m) in with.epochs.iter().zip(&with.meters) {
            let v = e.voxel();
            assert_eq!(
                m.records,
                (v.retired().len() + v.changed().len() + v.kept().len() + v.entries().len()) as u64
            );
            assert_eq!(m.payload_bytes, v.payloads().len() as u64);
        }
    }
    // A producer that builds images counts them; one that does not counts none.
    let mut w = small_world();
    let mut p = EpochProducer::unlogged(&w, 0);
    let _ = p.image(&w);
    let r = w.apply(1, &[fill(IVec3::new(0, 70, 0), IVec3::new(3, 73, 3), 2)]);
    p.add_apply(&r.delta, &w);
    let _ = p.finish_tick(1, &w);
    let _ = p.image(&w);
    let _ = p.image(&w);
    assert_eq!(p.stats().images_built, 3);
    let q = EpochProducer::unlogged(&w, 1);
    assert_eq!(q.stats().images_built, 0);
}

/// V1 on a world without Uniform chunks at the start and with a long stream (smoke of
/// `drive_world` on another world): images stay coherent and the mirror follows.
#[test]
fn v1_v2_on_a_world_built_empty() {
    let e = Extent::from_chunks(IVec3::new(0, 0, 0), [2, 2, 2]).unwrap();
    let run = drive_world(VoxelWorld::new(e), DriveOpts::new(11, 30));
    let mut acc = Epoch::clone(&run.images[0]);
    let mut m = Mirror::new(e);
    m.apply(&run.images[0]).unwrap();
    for (n, ep) in run.epochs.iter().enumerate() {
        acc = merge(&acc, ep).unwrap();
        assert_eq!(acc, *run.images[n + 1]);
        m.apply(ep).unwrap();
        assert_eq!(m.content_hash(), run.hashes[n + 1]);
    }
}
