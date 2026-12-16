//! ADR 0021 Verification V4 (per key): the exhaustive single-key check of the fragment algebra,
//! ported from the model's `exhaustive()` (docs/research/prototypes/proto-adr0021/epoch_model.py)
//! and run on the crate's `merge` and `Mirror`.
//!
//! Net fragments are enumerated with a composition written here from ADR 0021 §8.2's table (it
//! shares no code with the crate), encoded to §10.2 streams with the independent writer of
//! `tests/common` and decoded. Every pair (A, B) is merged: an error must be sound (no mirror
//! state applies A then B), a result must be a homomorphism (for every state that applies A then
//! B, applying A·B gives the same state and the same effect). Every triple checks associativity;
//! where one bracketing errs, no state applies A, B, C.

mod common;

use std::collections::BTreeMap;

use common::{C, Stream, partial_payload};
use vx_core::IVec3;
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::epoch_reference::Mirror;
use vx_epoch::{Epoch, merge};
use vx_voxel::{BrickKey, ChunkKey, Extent};

const IDS: [u32; 2] = [1, 2];
const GENS: [u16; 2] = [1, 2];
const MASKS: [u8; 2] = [1, 2];
const EXP: u8 = 1;
const REP: u8 = 2;

/// Content: U1, Pa, Pb (index into [`contents`]).
type Content = u8;

fn contents() -> [C; 3] {
    [C::U(1), C::P(partial_payload(&[0], 1)), C::P(partial_payload(&[0], 2))]
}

/// The model's fragment: (start, end, gen, content, born, chg, mask, flags).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct F {
    start: Option<u32>,
    end: Option<u32>,
    generation: Option<u16>,
    content: Option<Content>,
    born: bool,
    chg: bool,
    mask: u8,
    flags: u8,
}

/// The model's per-key state: None or (id, gen, content, uniform chunk).
type S = Option<(u32, u16, Content, bool)>;

/// ADR 0021 §8.2's composition table (x then y), written from the ADR; `None` is a lifetime
/// error.
fn compose(a: F, b: F) -> Option<F> {
    if a.end != b.start {
        return None;
    }
    let (end, generation, content) = if b.end.is_some() {
        (b.end, b.generation, if b.content.is_some() { b.content } else { a.content })
    } else {
        (None, None, None)
    };
    Some(F {
        start: a.start,
        end,
        generation,
        content,
        born: a.born || b.born,
        chg: a.chg || b.chg,
        mask: a.mask | b.mask,
        flags: a.flags | b.flags,
    })
}

/// The (fragment, end state) pairs one apply can produce from `s` (the model's `single`).
fn single(s: S) -> Vec<(Option<F>, S)> {
    let mut out = vec![(None, s)];
    let f = |start, end, generation, content, born, chg, mask, flags| F {
        start,
        end,
        generation,
        content,
        born,
        chg,
        mask,
        flags,
    };
    match s {
        None => {
            for i in IDS {
                for g in GENS {
                    for c in 0..3 {
                        out.push((
                            Some(f(None, Some(i), Some(g), Some(c), true, true, 0xFF, 0)),
                            Some((i, g, c, false)),
                        ));
                    }
                }
            }
        }
        Some((i0, g0, c0, uni)) => {
            out.push((Some(f(Some(i0), None, None, None, false, false, 0, 0)), None));
            out.push((Some(f(Some(i0), Some(i0), Some(g0), None, false, false, 0, EXP)), s));
            if uni {
                let end = Some((i0, g0, c0, false));
                out.push((Some(f(Some(i0), Some(i0), Some(g0), Some(c0), false, false, 0, REP)), end));
                out.push((Some(f(Some(i0), Some(i0), Some(g0), Some(c0), false, false, 0, REP | EXP)), end));
            }
            for g in GENS {
                for c in 0..3 {
                    for m in MASKS {
                        out.push((
                            Some(f(Some(i0), Some(i0), Some(g), Some(c), false, true, m, 0)),
                            Some((i0, g, c, false)),
                        ));
                    }
                }
            }
        }
    }
    out
}

fn key() -> BrickKey {
    BrickKey::lod0(0, 0, 0)
}

fn extent() -> Extent {
    Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap()
}

/// The model's `encode` of one fragment at key (0,0,0) as a §10.2 stream `from → from + 1`.
fn stream_of(f: &F, from: u64, conts: &[C; 3]) -> Stream {
    let mut s = Stream { from: Some(from), to: from + 1, ..Stream::default() };
    if let Some(st) = f.start
        && (f.end.is_none() || f.born)
    {
        s.retired.push((key(), st));
    }
    if let Some(end) = f.end {
        let g = f.generation.expect("a live fragment has a generation");
        if f.chg {
            let c = conts[f.content.expect("changed with content") as usize].clone();
            s.changed.push((key(), end, g, f.mask, f.born as u8, c));
        } else {
            assert_ne!(f.flags, 0, "unreachable: listed, unchanged and no flag");
            let m = if f.flags & REP != 0 {
                match conts[f.content.expect("REPRESENTATION carries content") as usize] {
                    C::U(m) => Some(m),
                    C::P(_) => panic!("REPRESENTATION of a payload"),
                }
            } else {
                None
            };
            s.kept.push((key(), end, g, f.flags, m));
        }
    }
    s
}

/// Applies `e` to a copy of `m`; `None` if the mirror refuses it.
fn tapply(m: &Mirror, e: &Epoch) -> Option<Mirror> {
    let mut m2 = m.clone();
    m2.apply(e).ok()?;
    Some(m2)
}

/// The anchor: a brick of the same chunk that no fragment touches (id 100, outside [`IDS`]).
/// Revision 7's §8.5 step 6 requires a touched chunk to agree with its entry (an Empty chunk
/// holds no brick, a Node chunk at least one); with the anchor every per-key state's chunk is a
/// Node that keeps a brick whatever happens at [`key`], as in the model's revision 5, whose
/// per-key states have the same anchor; the counts equal the model's.
fn anchor() -> BrickKey {
    BrickKey::lod0(7, 7, 7)
}

/// Every per-key mirror state, acked at tick 0: empty, or a brick (id, gen, content), each next
/// to the anchor in a Node chunk (13 states).
fn mirror_states(conts: &[C; 3]) -> Vec<Mirror> {
    let chunk = ChunkKey::lod0(0, 0, 0);
    let a = (anchor(), 100, 1, 0xFF, 1, C::U(1));
    let mut images = vec![Stream {
        from: None,
        to: 0,
        changed: vec![a.clone()],
        entries: vec![(chunk, 2)],
        ..Stream::default()
    }];
    for i in IDS {
        for g in GENS {
            for c in conts {
                images.push(Stream {
                    from: None,
                    to: 0,
                    changed: vec![(key(), i, g, 0xFF, 1, c.clone()), a.clone()],
                    entries: vec![(chunk, 2)],
                    ..Stream::default()
                });
            }
        }
    }
    images
        .iter()
        .map(|s| {
            let mut m = Mirror::new(extent());
            m.apply(&s.decode(&extent()).unwrap()).unwrap();
            m.ack();
            m
        })
        .collect()
}

/// The counts of the check: net records, pairs, merge errors, homomorphism checks, triples,
/// equal triples.
#[derive(Debug, PartialEq, Eq)]
struct Counts {
    nets: usize,
    pairs: usize,
    errors: usize,
    hom: usize,
    triples: usize,
    triples_equal: usize,
}

fn exhaustive() -> Counts {
    let conts = contents();
    // Every start state; then every net fragment of up to three applies.
    let mut starts: Vec<S> = vec![None];
    for i in IDS {
        for g in GENS {
            for c in 0..3u8 {
                for u in [false, true] {
                    if !u || c == 0 {
                        starts.push(Some((i, g, c, u)));
                    }
                }
            }
        }
    }
    let mut nets = std::collections::BTreeSet::new();
    for s0 in starts {
        let mut frontier: Vec<(Option<F>, S)> = vec![(None, s0)];
        for _ in 0..3 {
            let mut next = Vec::new();
            for (f, s) in &frontier {
                for (d, s1) in single(*s) {
                    let nf = match (f, d) {
                        (_, None) => *f,
                        (None, Some(d)) => Some(d),
                        (Some(f), Some(d)) => Some(compose(*f, d).expect("one history composes")),
                    };
                    if let Some(nf) = nf {
                        nets.insert(nf);
                    }
                    next.push((nf, s1));
                }
            }
            frontier = next;
        }
    }
    // Distinct transitions: fragments that differ only in fields no encoding shows are one epoch.
    let mut by_stream: BTreeMap<Vec<u8>, F> = BTreeMap::new();
    for f in &nets {
        by_stream.entry(stream_of(f, 0, &conts).bytes()).or_insert(*f);
    }
    // Each distinct transition at 0 → 1, 1 → 2 and 2 → 3.
    let eps: Vec<[Epoch; 3]> = by_stream
        .values()
        .map(|f| {
            [0, 1, 2].map(|from| {
                let s = stream_of(f, from, &conts);
                let e = s.decode(&extent()).unwrap_or_else(|err| panic!("{err:?}: {f:?}"));
                assert_eq!(e.canonical_bytes(), s.bytes(), "the decoder round-trips the stream");
                e
            })
        })
        .collect();
    let states = mirror_states(&conts);
    let n = eps.len();
    let mut c = Counts { nets: n, pairs: 0, errors: 0, hom: 0, triples: 0, triples_equal: 0 };
    let mut ab: Vec<Option<Epoch>> = Vec::with_capacity(n * n);
    for a in &eps {
        for b in &eps {
            let (a0, b1) = (&a[0], &b[1]);
            c.pairs += 1;
            match merge(a0, b1) {
                Err(_) => {
                    c.errors += 1;
                    for m in &states {
                        // A sound error: no state applies A, then B.
                        assert!(tapply(m, a0).and_then(|r| tapply(&r, b1)).is_none(), "false merge error");
                    }
                    ab.push(None);
                }
                Ok(r) => {
                    r.validate(&extent()).unwrap();
                    for m in &states {
                        let Some(lhs) = tapply(m, a0).and_then(|x| tapply(&x, b1)) else { continue };
                        let rhs = tapply(m, &r).expect("A·B applies where A then B does");
                        assert!(lhs.same_state(&rhs) && lhs.effect() == rhs.effect(), "homomorphism");
                        c.hom += 1;
                    }
                    ab.push(Some(r));
                }
            }
        }
    }
    // B·C at 1 → 3, for the right bracketing.
    let mut bc: Vec<Option<Epoch>> = Vec::with_capacity(n * n);
    for b in &eps {
        for cc in &eps {
            bc.push(merge(&b[1], &cc[2]).ok());
        }
    }
    for ia in 0..n {
        for ib in 0..n {
            for ic in 0..n {
                c.triples += 1;
                let l = ab[ia * n + ib].as_ref().and_then(|x| merge(x, &eps[ic][2]).ok());
                let r = bc[ib * n + ic].as_ref().and_then(|x| merge(&eps[ia][0], x).ok());
                let equal = match (&l, &r) {
                    (None, None) => true,
                    (Some(l), Some(r)) => {
                        assert_eq!(l.canonical_bytes(), r.canonical_bytes(), "associativity");
                        true
                    }
                    _ => false,
                };
                if equal {
                    c.triples_equal += 1;
                    continue;
                }
                for m in &states {
                    let r = tapply(m, &eps[ia][0])
                        .and_then(|x| tapply(&x, &eps[ib][1]))
                        .and_then(|x| tapply(&x, &eps[ic][2]));
                    assert!(r.is_none(), "one bracketing errs but a state applies A, B, C");
                }
            }
        }
    }
    c
}

/// V4: the exhaustive per-key check reproduces the model's counts (87 net records, 7,569 pairs
/// with 4,264 sound merge errors, 13,781 homomorphism checks, 658,503 triples of which 656,607
/// are equal and the rest err on one side with no valid state); the model reports the same
/// numbers (`python3 -I epoch_model.py`, line "exhaustive per-key").
#[test]
fn v4_exhaustive_per_key_matches_the_model() {
    let c = exhaustive();
    println!("V4 per key: {c:?}");
    assert_eq!(
        c,
        Counts { nets: 87, pairs: 7569, errors: 4264, hom: 13781, triples: 658_503, triples_equal: 656_607 }
    );
}
