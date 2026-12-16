//! ADR 0021 Verification V4 (two-key extension), ported from the model's `two_key_check`
//! (docs/research/prototypes/proto-adr0021/epoch_model.py).
//!
//! Two face-adjacent keys K1 = (0,0,0) and K2 = (1,0,0) of one chunk are edited through a small
//! store ([`Mini`], a [`PresentationView`] written for this test) with one shared id pool
//! (lowest free id first). Every sequence of three applies, each setting each key to nothing,
//! empty, U1 or Pa, is enumerated from 50 start states (a Uniform chunk, or the keys empty, U1 or
//! Pa with every id and generation assignment), with generations modulo 2 and modulo 4. The
//! producer runs on the store's deltas (one tick per apply, and one tick of all three applies).
//! Checked on every distinct sequence: P6 (the three-apply tick equals the fold of the per-apply
//! epochs), and on every window of two or three epochs: P2 (both bracketings), P3 (applying the
//! fold equals applying the window, state and effect, from the window's acked start state) and
//! VR6 (merge refuses a result with a repeated id).
//!
//! The model's chunk has 8 bricks; the engine's has 512. The store reproduces the model's chunk
//! as the sub-block {0,1}³: exposure reaches only sub-block neighbours, as in the model. The
//! other 504 bricks exist only in the Uniform start (U1, never edited) and add 504
//! REPRESENTATION records to each tick that converts the chunk; the test checks that relation.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};
use std::rc::Rc;
use std::sync::Arc;

use vx_core::IVec3;
use vx_voxel::epoch_view::PresentationView;
use vx_voxel::{
    BrickId, BrickKey, BrickPayload, ChunkKey, DeltaChangedBrick, Extent, LogicalEntry, NodeBrick,
    PresentationDeltaParts,
};

use crate::epoch_read::EpochRead;
use crate::epoch_reference::Mirror;
use crate::record::{EXPOSURE, Epoch, REPRESENTATION};
use crate::{EpochProducer, fold, merge};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cont {
    U1,
    Pa,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Empty,
    Uniform,
    Node,
}

/// One key's edit in an apply: untouched, emptied, or set to a content.
#[derive(Clone, Copy, Debug)]
enum Op {
    Keep,
    Empty,
    Set(Cont),
}

const OPS: [Op; 4] = [Op::Keep, Op::Empty, Op::Set(Cont::U1), Op::Set(Cont::Pa)];
const K1: usize = 0; // N2 index of (0,0,0)
const K2: usize = 1; // N2 index of (1,0,0)

fn c0() -> ChunkKey {
    ChunkKey::lod0(0, 0, 0)
}

fn key(n2: usize) -> BrickKey {
    c0().brick(n2)
}

fn in_sub_block(k: BrickKey) -> bool {
    (0..2).contains(&k.x) && (0..2).contains(&k.y) && (0..2).contains(&k.z)
}

/// Face neighbours of `n2` inside the sub-block {0,1}³ (the model's 2³-brick chunk).
fn neighbours(n2: usize) -> Vec<usize> {
    let k = key(n2);
    let mut out = Vec::new();
    for d in [
        IVec3::new(1, 0, 0),
        IVec3::new(-1, 0, 0),
        IVec3::new(0, 1, 0),
        IVec3::new(0, -1, 0),
        IVec3::new(0, 0, 1),
        IVec3::new(0, 0, -1),
    ] {
        let n = BrickKey::lod0(k.x + d.x, k.y + d.y, k.z + d.z);
        if in_sub_block(n) {
            out.push(n.n2_in_chunk());
        }
    }
    out
}

/// An apply's delta, owned.
struct Delta {
    seq: u64,
    changed: Vec<DeltaChangedBrick>,
    retired: Vec<(BrickKey, BrickId)>,
    allocated: Vec<(BrickKey, BrickId)>,
    exposure: Vec<(BrickKey, BrickId)>,
    changed_entries: Vec<ChunkKey>,
}

impl Delta {
    fn parts(&self) -> PresentationDeltaParts<'_> {
        PresentationDeltaParts {
            changed: &self.changed,
            retired: &self.retired,
            allocated: &self.allocated,
            exposure_changed: &self.exposure,
            changed_entries: &self.changed_entries,
        }
    }
}

/// The model's `MiniWorld`: one chunk, contents by N2 index, ids, generations by id, a min-heap
/// of free ids and a high-water mark.
#[derive(Clone)]
struct Mini {
    cont: Vec<Option<Cont>>,
    ids: Vec<Option<u32>>,
    generation: Vec<u16>,
    free: BinaryHeap<Reverse<u32>>,
    hwm: u32,
    kind: Kind,
    gen_mod: u16,
    apply_seq: u64,
    pa: Rc<Vec<u8>>,
}

impl Mini {
    fn entry_value(&self) -> LogicalEntry {
        match self.kind {
            Kind::Empty => LogicalEntry::Empty { aadf: [0; 6] },
            Kind::Uniform => LogicalEntry::Uniform { material: 1, base: BrickId(0) },
            Kind::Node => LogicalEntry::Node,
        }
    }

    fn apply(&mut self, ops: [(usize, Op); 2]) -> Delta {
        let start = [self.cont[K1], self.cont[K2]];
        let start_entry = self.entry_value();
        for (n, op) in ops {
            match op {
                Op::Keep => {}
                Op::Empty => self.cont[n] = None,
                Op::Set(c) => self.cont[n] = Some(c),
            }
        }
        // Changed keys (K1 < K2 in Morton order), mask 1 iff the face (occupancy) changed.
        let mut changed: Vec<(usize, u8)> = Vec::new();
        for (i, n) in [K1, K2].into_iter().enumerate() {
            let (a, b) = (start[i], self.cont[n]);
            if a != b {
                changed.push((n, if a.is_some() != b.is_some() { 1 } else { 2 }));
            }
        }
        if !changed.is_empty() {
            self.kind = if self.cont.iter().any(Option::is_some) { Kind::Node } else { Kind::Empty };
        }
        let mut retired = Vec::new();
        for (i, n) in [K1, K2].into_iter().enumerate() {
            if start[i].is_some() && self.cont[n].is_none() {
                let id = self.ids[n].take().unwrap();
                self.free.push(Reverse(id));
                retired.push((key(n), BrickId(id)));
            }
        }
        let mut allocated = Vec::new();
        for (i, n) in [K1, K2].into_iter().enumerate() {
            if start[i].is_none() && self.cont[n].is_some() {
                let id = match self.free.pop() {
                    Some(Reverse(id)) => id,
                    None => {
                        self.hwm += 1;
                        self.hwm - 1
                    }
                };
                self.ids[n] = Some(id);
                let g = &mut self.generation[id as usize];
                *g = (*g + 1) % self.gen_mod;
                allocated.push((key(n), BrickId(id)));
            }
        }
        for &(n, _) in &changed {
            let s = if n == K1 { start[0] } else { start[1] };
            if s.is_some() && self.cont[n].is_some() {
                let g = &mut self.generation[self.ids[n].unwrap() as usize];
                *g = (*g + 1) % self.gen_mod;
            }
        }
        let mut exposure = BTreeSet::new();
        for &(n, m) in &changed {
            if m == 1 {
                for x in neighbours(n) {
                    if self.cont[x].is_some() && !changed.iter().any(|c| c.0 == x) {
                        exposure.insert((key(x), BrickId(self.ids[x].unwrap())));
                    }
                }
            }
        }
        self.apply_seq += 1;
        Delta {
            seq: self.apply_seq,
            changed: changed
                .iter()
                .filter(|(n, _)| self.cont[*n].is_some())
                .map(|&(n, m)| {
                    let id = self.ids[n].unwrap();
                    DeltaChangedBrick {
                        key: key(n),
                        id: BrickId(id),
                        generation: self.generation[id as usize],
                        block_mask: m,
                    }
                })
                .collect(),
            retired,
            allocated,
            exposure: exposure.into_iter().collect(),
            changed_entries: if self.entry_value() != start_entry { vec![c0()] } else { vec![] },
        }
    }
}

impl PresentationView for Mini {
    fn apply_seq(&self) -> u64 {
        self.apply_seq
    }

    fn extent(&self) -> Extent {
        Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap()
    }

    fn entry(&self, chunk: ChunkKey) -> LogicalEntry {
        assert_eq!(chunk, c0());
        self.entry_value()
    }

    fn brick(&self, k: BrickKey) -> Option<(BrickId, u16, NodeBrick<'_>)> {
        if k.chunk() != c0() {
            return None;
        }
        let n = k.n2_in_chunk();
        let c = self.cont[n]?;
        let id = self.ids[n].unwrap();
        let content = match c {
            Cont::U1 => NodeBrick::Uniform(1),
            Cont::Pa => NodeBrick::Payload(BrickPayload::decode(&self.pa).unwrap()),
        };
        Some((BrickId(id), self.generation[id as usize], content))
    }
}

/// The model's 50 start states (`tk_starts`).
fn starts(gen_mod: u16) -> Vec<Mini> {
    let mut m = [0u16; 512];
    m[0] = 1;
    let pa = Rc::new(match vx_voxel::encode_brick(&m) {
        vx_voxel::EncodedBrick::Payload(p) => p,
        other => panic!("not a payload: {other:?}"),
    });
    let blank = Mini {
        cont: vec![None; 512],
        ids: vec![None; 512],
        generation: vec![0; 1024],
        free: BinaryHeap::new(),
        hwm: 2,
        kind: Kind::Empty,
        gen_mod,
        apply_seq: 0,
        pa,
    };
    let mut out = Vec::new();
    // A Uniform chunk: 512 bricks U1, ids n2, generation 1.
    let mut u = blank.clone();
    for n in 0..512 {
        u.cont[n] = Some(Cont::U1);
        u.ids[n] = Some(n as u32);
        u.generation[n] = 1;
    }
    u.hwm = 512;
    u.kind = Kind::Uniform;
    out.push(u);
    let g2 = 2 % gen_mod;
    let conts = [None, Some(Cont::U1), Some(Cont::Pa)];
    for c1 in conts {
        for c2 in conts {
            let used: Vec<(usize, Cont)> =
                [(K1, c1), (K2, c2)].into_iter().filter_map(|(n, c)| c.map(|c| (n, c))).collect();
            let id_opts: Vec<Vec<u32>> = match used.len() {
                0 => vec![vec![]],
                1 => vec![vec![0], vec![1]],
                _ => vec![vec![0, 1], vec![1, 0]],
            };
            for ids in &id_opts {
                for gi in 0..(1usize << used.len()) {
                    let mut w = blank.clone();
                    w.generation[0] = 1;
                    w.generation[1] = 1;
                    for (j, &(n, c)) in used.iter().enumerate() {
                        w.cont[n] = Some(c);
                        w.ids[n] = Some(ids[j]);
                        w.generation[ids[j] as usize] = if gi >> j & 1 == 0 { 1 } else { g2 };
                    }
                    for id in 0..2u32 {
                        if !ids.contains(&id) {
                            w.free.push(Reverse(id));
                        }
                    }
                    w.kind = if used.is_empty() { Kind::Empty } else { Kind::Node };
                    out.push(w);
                }
            }
        }
    }
    assert_eq!(out.len(), 50);
    out
}

/// The check's counts, named as in the model's report line.
#[derive(Debug, Default, PartialEq, Eq)]
struct Counts {
    sequences: usize,
    distinct: usize,
    windows: usize,
    p6: usize,
    same_apply_reuse: usize,
    cross: usize,
    rep_sub_block: usize,
    exposure: usize,
    /// Engine-only: REPRESENTATION records outside the sub-block, and distinct ticks that convert
    /// the Uniform chunk.
    rep_outside: usize,
    conversions: usize,
}

fn check(gen_mod: u16) -> Counts {
    let extent = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
    let mut n = Counts::default();
    let mut seen: BTreeSet<(usize, [(u64, usize); 3])> = BTreeSet::new();
    for (si, w0) in starts(gen_mod).into_iter().enumerate() {
        let image = EpochProducer::unlogged(&w0, 0).image(&w0);
        let mut m0 = Mirror::new(extent);
        m0.apply(&image).unwrap();
        for s in 0..4096usize {
            let ops: [[Op; 2]; 3] =
                core::array::from_fn(|a| core::array::from_fn(|j| OPS[s >> (2 * (2 * a + j)) & 3]));
            let mut w = w0.clone();
            let mut p = EpochProducer::unlogged(&w, 0);
            let mut eps: Vec<Arc<Epoch>> = Vec::with_capacity(3);
            let mut deltas = Vec::with_capacity(3);
            for (i, o) in ops.iter().enumerate() {
                let d = w.apply([(K1, o[0]), (K2, o[1])]);
                if d.retired.iter().any(|r| d.allocated.iter().any(|a| a.1 == r.1)) {
                    n.same_apply_reuse += 1;
                }
                p.add_apply_parts(d.seq, d.parts(), w.apply_seq);
                let e = p.finish_tick(i as u64 + 1, &w);
                e.validate(&extent).unwrap();
                eps.push(e);
                deltas.push(d);
            }
            n.sequences += 1;
            let sig = core::array::from_fn(|i| (eps[i].digest(), crate::canonical::canonical_len(&eps[i])));
            if !seen.insert((si, sig)) {
                continue;
            }
            // P6: one tick of the three applies (content read once, at the end).
            let mut q = EpochProducer::unlogged(&w0, 0);
            for d in &deltas {
                q.add_apply_parts(d.seq, d.parts(), d.seq);
            }
            let tick = q.finish_tick(1, &w);
            tick.validate(&extent).unwrap();
            let whole = fold(&eps).unwrap();
            assert!(whole.voxel == tick.voxel, "P6 (two keys)");
            n.p6 += 1;
            for k in &tick.voxel.kept {
                if k.flags & REPRESENTATION != 0 {
                    if in_sub_block(k.key) {
                        n.rep_sub_block += 1;
                    } else {
                        n.rep_outside += 1;
                    }
                }
                if k.flags & EXPOSURE != 0 {
                    n.exposure += 1;
                }
            }
            if w0.kind == Kind::Uniform && !tick.voxel.entries.is_empty() {
                n.conversions += 1;
            }
            // Sequential states.
            let mut states = vec![m0.clone()];
            for e in &eps {
                let mut m = states.last().unwrap().clone();
                m.apply(e).unwrap();
                states.push(m);
            }
            for a in 0..3 {
                for b in a + 1..3 {
                    let win = &eps[a..=b];
                    let left = fold(win).unwrap();
                    left.validate(&extent).unwrap();
                    if win.len() == 3 {
                        let right = merge(&win[0], &merge(&win[1], &win[2]).unwrap()).unwrap();
                        assert_eq!(left.canonical_bytes(), right.canonical_bytes(), "P2 (two keys)");
                    }
                    let mut s0 = states[a].clone();
                    s0.ack();
                    let mut seqm = s0.clone();
                    for e in win {
                        seqm.apply(e).unwrap();
                    }
                    let mut one = s0;
                    one.apply(&left).unwrap();
                    assert!(one.same_state(&seqm) && one.effect() == seqm.effect(), "P3 (two keys)");
                    let born_at: BTreeMap<u32, BrickKey> =
                        left.voxel.changed.iter().filter(|c| c.born).map(|c| (c.id.0, c.key)).collect();
                    if left.voxel.retired.iter().any(|(k, i)| born_at.get(&i.0).is_some_and(|b| b != k)) {
                        n.cross += 1;
                    }
                    n.windows += 1;
                }
            }
        }
    }
    n.distinct = seen.len();
    n
}

/// V4 (two keys): every window passes P2, P3 (with effect) and VR6, every distinct sequence
/// passes P6, and the counts equal the model's (`python3 -I epoch_model.py`, lines "two-key
/// check, generations mod 2" and "mod 4": 204,800 sequences, 36,450 distinct, 109,350 windows,
/// 36,450 P6 ticks, same-apply reuse in 17,146 applies, 14,068 windows retiring an id at one key
/// that is born at the other, 4,420 REPRESENTATION and 3,722 EXPOSURE records). The engine's
/// REPRESENTATION records outside the model's 2³ bricks are 504 per converting tick.
#[test]
fn v4_two_key_extension_matches_the_model() {
    for gen_mod in [2, 4] {
        let n = check(gen_mod);
        println!("V4 two keys, generations mod {gen_mod}: {n:?}");
        assert_eq!(
            (
                n.sequences,
                n.distinct,
                n.windows,
                n.p6,
                n.same_apply_reuse,
                n.cross,
                n.rep_sub_block,
                n.exposure
            ),
            (204_800, 36_450, 109_350, 36_450, 17_146, 14_068, 4_420, 3_722),
            "generations mod {gen_mod}"
        );
        assert_eq!(n.rep_outside, 504 * n.conversions);
        assert!(n.conversions > 0);
    }
}
