//! Independent review of ADR 0021 stage A (AGENTS.md rule 8): directed cases built as streams
//! with the reference encoder of `review/reference.rs` (written from the ADR alone).
//!
//! - `f3_*`: transitions that §8.5's consumer admits after an image but that no world produces,
//!   because they disagree with the image's representation. For them `merge(image, y)` cannot be
//!   the image of the state the consumer reaches (P1 and P3 do not hold): the tests pin what the
//!   crate does, and the review proposes an erratum to §8.5 (see the README, "Review").
//! - `empty_epochs_and_folds`: empty transitions, an empty world's image, folds of one epoch and
//!   of none.
//! - `decoder_fuzz_*`: every truncation and many byte flips of real streams never panic; a stream
//!   the decoder accepts re-encodes to the same bytes and passes the reference's VR1–VR10; a
//!   stream it rejects for a rule breaks that rule in the reference; huge counts and payload
//!   lengths are `Truncated` without allocating.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;

use vx_core::{IVec3, Rng};
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::epoch_reference::Mirror;
use vx_epoch::{DecodeError, Epoch, EpochProducer, MergeError, Rule, fold, merge};
use vx_voxel::{ChunkKey, EditOp, Extent, MatFilter, Shape, VoxelWorld};

#[path = "review/reference.rs"]
mod reference;
use reference::*;

fn one_chunk() -> Extent {
    Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap()
}

fn c0() -> ChunkKey {
    ChunkKey::lod0(0, 0, 0)
}

/// An epoch from a reference stream (it must decode).
fn ep(r: &RefEpoch) -> Epoch {
    Epoch::from_canonical_bytes(&encode(r), &one_chunk()).unwrap_or_else(|e| panic!("{e:?}: {r:?}"))
}

/// A canonical partial payload (one voxel of material 4).
fn payload() -> Vec<u8> {
    let mut m = [0u16; 512];
    m[0] = 4;
    match vx_voxel::encode_brick(&m) {
        vx_voxel::EncodedBrick::Payload(p) => p,
        other => panic!("not a payload: {other:?}"),
    }
}

/// I(0) of a one-chunk world whose chunk is Uniform material 3 with base id 1000.
fn uniform_image() -> RefEpoch {
    RefEpoch {
        from: None,
        to: 0,
        entries: vec![(c0(), REntry::Uniform { material: 3, base: 1000 })],
        ..RefEpoch::default()
    }
}

/// The mirror after `ts`, one by one.
fn mirror(ts: &[&Epoch]) -> Result<Mirror, vx_epoch::epoch_reference::MirrorError> {
    let mut m = Mirror::new(one_chunk());
    for t in ts {
        m.apply(t)?;
    }
    Ok(m)
}

/// The conversion record of brick 0: content changed to a payload (generation 1 → 2).
fn convert_brick0() -> RChanged {
    RChanged {
        key: c0().brick(0),
        id: 1000,
        generation: 2,
        mask: 0x01,
        born: false,
        content: RContent::Payload(payload()),
    }
}

/// F3, positive control: a Uniform → Node conversion that lists brick 0 as changed and the other
/// 511 bricks as kept with `REPRESENTATION` (what the producer emits, §5) merges onto the image
/// into exactly the image of the state the consumer reaches.
#[test]
fn f3_control_a_full_conversion_merges_onto_the_image() {
    let i0 = ep(&uniform_image());
    let mut y = RefEpoch { from: Some(0), to: 1, entries: vec![(c0(), REntry::Node)], ..RefEpoch::default() };
    y.changed.push(convert_brick0());
    for n in 1..512 {
        y.kept.push(RKept {
            key: c0().brick(n),
            id: 1000 + n as u32,
            generation: 1,
            flags: 2,
            uniform: Some(3),
        });
    }
    y.kept.sort_by_key(|k| k.key);
    let y = ep(&y);
    let seq = mirror(&[&i0, &y]).unwrap();
    let m = merge(&i0, &y).unwrap();
    assert_eq!(m.voxel().changed().len(), 512);
    assert!(mirror(&[&m]).unwrap().same_state(&seq));
}

/// F3 (a): the same conversion listing only brick 0. The consumer admits it and holds 512
/// bricks; `merge` succeeds with a valid image of one brick (the 511 implied bricks are lost).
/// P1/P3 fail silently. No world produces this y (the producer lists every brick of a chunk that
/// leaves Uniform, §5).
#[test]
fn f3a_a_conversion_that_omits_bricks_merges_into_a_smaller_image() {
    let i0 = ep(&uniform_image());
    let y = ep(&RefEpoch {
        from: Some(0),
        to: 1,
        changed: vec![convert_brick0()],
        entries: vec![(c0(), REntry::Node)],
        ..RefEpoch::default()
    });
    let seq = mirror(&[&i0, &y]).unwrap();
    assert_eq!(seq.bricks().count(), 512, "the consumer admits y and keeps the implied bricks");
    let m = merge(&i0, &y).unwrap();
    assert_eq!(m.validate(&one_chunk()), Ok(()));
    assert_eq!(m.voxel().changed().len(), 1, "pinned: the merge drops the 511 unlisted bricks");
    assert!(!mirror(&[&m]).unwrap().same_state(&seq), "pinned: P3 fails for this y");
}

/// F3 (b): the conversion lists the other 511 bricks as kept with `EXPOSURE` only. The consumer
/// admits it (it checks id and generation, §8.5 step 5); `merge` refuses with `MissingContent`
/// (§8.3: a live brick of a non-Uniform chunk without content), so P1 fails.
#[test]
fn f3b_a_conversion_with_exposure_only_records_is_refused_by_merge() {
    let i0 = ep(&uniform_image());
    let mut y = RefEpoch { from: Some(0), to: 1, entries: vec![(c0(), REntry::Node)], ..RefEpoch::default() };
    y.changed.push(convert_brick0());
    for n in 1..512 {
        y.kept.push(RKept {
            key: c0().brick(n),
            id: 1000 + n as u32,
            generation: 1,
            flags: 1,
            uniform: None,
        });
    }
    y.kept.sort_by_key(|k| k.key);
    let y = ep(&y);
    assert!(mirror(&[&i0, &y]).is_ok(), "the consumer admits y");
    assert!(matches!(merge(&i0, &y), Err(MergeError::MissingContent { .. })), "pinned: merge refuses");
}

/// F3 (c): a Uniform chunk set Empty without retiring its bricks. The consumer admits it and
/// still holds the 512 bricks (in an Empty chunk); `merge` returns a valid image without them.
/// (The Node analogue is the implementer's deviation 2, pinned by
/// `literal_normalization_keeps_a_brick_of_a_chunk_set_to_empty`.)
#[test]
fn f3c_a_uniform_chunk_emptied_without_retirements() {
    let i0 = ep(&uniform_image());
    let y = ep(&RefEpoch {
        from: Some(0),
        to: 1,
        entries: vec![(c0(), REntry::Empty([0; 6]))],
        ..RefEpoch::default()
    });
    let seq = mirror(&[&i0, &y]).unwrap();
    assert_eq!(seq.bricks().count(), 512, "the consumer keeps bricks in an Empty chunk");
    let m = merge(&i0, &y).unwrap();
    assert_eq!(m.validate(&one_chunk()), Ok(()));
    assert!(m.voxel().changed().is_empty());
    assert!(!mirror(&[&m]).unwrap().same_state(&seq), "pinned: P3 fails for this y");
}

/// F3 (d): an Empty chunk set to Node with no born brick. The consumer admits it; the merged
/// image has a Node chunk without a brick, which VR9 rejects since review finding F1: `merge`'s
/// debug self-check panics and a release build returns the invalid image (as in deviation 2).
/// Before F1 the merge returned this image as valid.
#[test]
fn f3d_a_node_without_bricks_after_merge_is_invalid() {
    let i0 = ep(&RefEpoch {
        from: None,
        to: 0,
        entries: vec![(c0(), REntry::Empty([0; 6]))],
        ..RefEpoch::default()
    });
    let y =
        ep(&RefEpoch { from: Some(0), to: 1, entries: vec![(c0(), REntry::Node)], ..RefEpoch::default() });
    assert!(mirror(&[&i0, &y]).is_ok(), "the consumer admits y");
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let r = catch_unwind(AssertUnwindSafe(|| merge(&i0, &y)));
    std::panic::set_hook(hook);
    if cfg!(debug_assertions) {
        assert!(r.is_err(), "the debug self-check panics");
    } else {
        let m = r.expect("no panic in release").expect("merge returns the image");
        assert_eq!(m.validate_without_extent().map_err(|e| e.rule), Err(Rule::Vr9));
    }
}

/// Review note (ADR gap, pinned): VR6 makes the ids listed in `changed` and `kept` pairwise
/// distinct, but not distinct from the ids an image implies for its Uniform chunks (base + n2).
/// An image whose Node brick reuses an implied id passes `validate` and the decoder; the
/// `Mirror` refuses it (`IdTwice`, §8.5 step 6). No world produces it (ADR 0020 §6: ids are
/// unique).
#[test]
fn vr6_does_not_cover_the_implied_ids_of_an_image() {
    let x = Extent::from_chunks(IVec3::ZERO, [2, 1, 1]).unwrap();
    let c1 = ChunkKey::lod0(1, 0, 0);
    let img = RefEpoch {
        from: None,
        to: 0,
        changed: vec![RChanged {
            key: c1.brick(0),
            id: 1005,
            generation: 1,
            mask: 0xFF,
            born: true,
            content: RContent::Uniform(2),
        }],
        entries: vec![(c0(), REntry::Uniform { material: 3, base: 1000 }), (c1, REntry::Node)],
        ..RefEpoch::default()
    };
    let e = Epoch::from_canonical_bytes(&encode(&img), &x).expect("pinned: VR6 passes");
    assert_eq!(ref_validate(&img, Some(&x)), Ok(()));
    let mut m = Mirror::new(x);
    assert!(matches!(m.apply(&e), Err(vx_epoch::epoch_reference::MirrorError::IdTwice)));
}

/// Empty epochs (review): an empty tick's epoch is valid and merges as the identity on both
/// sides (only `from`/`to` move); an empty world's image is all Empty entries; `fold` of one
/// epoch is a copy and `fold` of none panics (the implementer's deviation 7; the ADR defines
/// `fold` as the left fold of `merge` and says nothing about an empty slice).
#[test]
fn empty_epochs_and_folds() {
    let x = one_chunk();
    let mut w = VoxelWorld::new(x);
    let mut p = EpochProducer::unlogged(&w, 0);
    let i0 = p.image(&w);
    let r0 = decode(&i0.canonical_bytes());
    assert!(r0.changed.is_empty() && r0.entries.len() == 1 && matches!(r0.entries[0].1, REntry::Empty(_)));
    let e1 = p.finish_tick(1, &w);
    assert_eq!(decode(&e1.canonical_bytes()), RefEpoch { from: Some(0), to: 1, ..RefEpoch::default() });
    let r = w.apply(
        2,
        &[EditOp::fill(Shape::voxel_box(IVec3::ZERO, IVec3::splat(3)).unwrap(), 5, MatFilter::Any).unwrap()],
    );
    p.add_apply(&r.delta, &w);
    let e2 = p.finish_tick(2, &w);
    let e3 = p.finish_tick(3, &w);
    let i3 = p.image(&w);
    // Identity on the left and on the right.
    let mut want = decode(&e2.canonical_bytes());
    want.from = Some(0);
    assert_eq!(decode(&merge(&e1, &e2).unwrap().canonical_bytes()), want);
    let mut want = decode(&e2.canonical_bytes());
    want.to = 3;
    assert_eq!(decode(&merge(&e2, &e3).unwrap().canonical_bytes()), want);
    assert_eq!(
        decode(
            &merge(&e1, &ep(&RefEpoch { from: Some(1), to: 2, ..RefEpoch::default() }))
                .unwrap()
                .canonical_bytes()
        ),
        RefEpoch { from: Some(0), to: 2, ..RefEpoch::default() }
    );
    // Onto an image: I(0) + E(1) is I(0) at 1; the whole fold is I(3).
    let mut want = r0.clone();
    want.to = 1;
    assert_eq!(decode(&merge(&i0, &e1).unwrap().canonical_bytes()), want);
    let all: Vec<Arc<Epoch>> = vec![i0.clone(), e1.clone(), e2.clone(), e3.clone()];
    assert_eq!(fold(&all).unwrap().canonical_bytes(), i3.canonical_bytes());
    assert_eq!(fold(std::slice::from_ref(&e2)).unwrap().canonical_bytes(), e2.canonical_bytes());
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let none = catch_unwind(|| fold(&[]));
    std::panic::set_hook(hook);
    assert!(none.is_err(), "pinned: fold of no epoch panics");
}

// ---------------------------------------------------------------------------------------------
// Decoder fuzz.

/// Real streams: I(0), E(1..=4), I(4) and the fold of E(1..=4) of a 2 × 1 × 1-chunk world with a
/// Uniform chunk and a layered Node chunk, edited so that the epochs carry every list (retired,
/// born and changed records with Uniform and payload content, EXPOSURE and REPRESENTATION kept
/// records, entries).
fn streams() -> (Extent, Vec<Vec<u8>>) {
    let x = Extent::from_chunks(IVec3::ZERO, [2, 1, 1]).unwrap();
    let mut w = VoxelWorld::build(x, &|p: IVec3| {
        if p.x < 64 {
            7
        } else if p.y < 3 {
            2
        } else {
            0
        }
    })
    .unwrap();
    let mut p = EpochProducer::unlogged(&w, 0);
    let mut out = vec![p.image(&w)];
    let b = |lo: [i32; 3], hi: [i32; 3]| {
        Shape::voxel_box(IVec3::new(lo[0], lo[1], lo[2]), IVec3::new(hi[0], hi[1], hi[2])).unwrap()
    };
    let ticks: Vec<Vec<EditOp>> = vec![
        vec![EditOp::carve(b([60, 0, 0], [70, 4, 4]), MatFilter::Any)],
        vec![EditOp::fill(b([64, 0, 8], [80, 8, 16]), 9, MatFilter::Any).unwrap()],
        vec![EditOp::carve(b([64, 0, 0], [128, 64, 64]), MatFilter::Any)],
        vec![EditOp::fill(b([64, 0, 0], [72, 8, 8]), 9, MatFilter::Any).unwrap()],
    ];
    for (t, ops) in ticks.iter().enumerate() {
        let r = w.apply(t as u64 + 1, ops);
        p.add_apply(&r.delta, &w);
        out.push(p.finish_tick(t as u64 + 1, &w));
    }
    out.push(p.image(&w));
    let f = fold(&out[1..5]).unwrap();
    let mut v: Vec<Vec<u8>> = out.iter().map(|e| e.canonical_bytes()).collect();
    v.push(f.canonical_bytes());
    (x, v)
}

/// Offsets of the four list counts of a stream (retired, changed, kept, entries) and of each
/// payload length field, from the reference's reading of it.
fn count_offsets(r: &RefEpoch) -> (Vec<usize>, Vec<usize>) {
    let mut at = 2 + if r.from.is_some() { 9 } else { 1 } + 8 + 1;
    let mut counts = vec![at];
    at += 4 + 17 * r.retired.len();
    counts.push(at);
    at += 4;
    let mut lens = Vec::new();
    for c in &r.changed {
        at += 13 + 4 + 2 + 1 + 1 + 1;
        match &c.content {
            RContent::Uniform(_) => at += 2,
            RContent::Payload(p) => {
                lens.push(at);
                at += 4 + p.len();
            }
        }
    }
    counts.push(at);
    at += 4 + r.kept.iter().map(|k| 20 + if k.flags & 2 != 0 { 2 } else { 0 }).sum::<usize>();
    counts.push(at);
    (counts, lens)
}

#[derive(Debug, Default)]
struct Fuzz {
    accepted: usize,
    rejected: [usize; 8],
    rule_checked: usize,
    /// Streams accepted against the larger extent, whose `validate(x)` and
    /// `validate_without_extent()` were compared with the reference.
    big_checked: usize,
    /// First rule broken against `x` (index 1..=10), from either path.
    rules: [usize; 11],
    /// First rule broken without an extent.
    rules_without_extent: [usize; 11],
}

/// A larger extent around the streams' 2 × 1 × 1 chunks, so that streams breaking an
/// extent-only rule against those still decode and can be validated both ways.
fn big_extent() -> Extent {
    Extent::from_chunks(IVec3::new(-4, -4, -4), [10, 9, 9]).unwrap()
}

fn rule_index(r: Rule) -> usize {
    format!("{r:?}")[2..].parse().unwrap()
}

/// Decodes `bytes` and checks it against the reference; panics on a decoder panic or a
/// disagreement. Then decodes it against [`big_extent`] and, if it decodes there, compares
/// `validate(x)` and `validate_without_extent()` with the reference's rule (or none).
fn check(bytes: &[u8], x: &Extent, f: &mut Fuzz) {
    check_against(bytes, x, f);
    let big = big_extent();
    let got = catch_unwind(AssertUnwindSafe(|| Epoch::from_canonical_bytes(bytes, &big)))
        .unwrap_or_else(|_| panic!("the decoder panicked on {} bytes", bytes.len()));
    if let Ok(e) = got {
        let r = decode(bytes);
        let ours = |v: Result<(), vx_epoch::ValidationError>| v.err().map(|v| rule_index(v.rule));
        let theirs = |v: Result<(), u8>| v.err().map(usize::from);
        let with = ours(e.validate(x));
        assert_eq!(with, theirs(ref_validate(&r, Some(x))), "validate(x) disagrees with the reference");
        let without = ours(e.validate_without_extent());
        assert_eq!(
            without,
            theirs(ref_validate(&r, None)),
            "validate_without_extent disagrees with the reference"
        );
        if let Some(i) = with {
            f.rules[i] += 1;
        }
        if let Some(i) = without {
            f.rules_without_extent[i] += 1;
        }
        f.big_checked += 1;
    }
}

fn check_against(bytes: &[u8], x: &Extent, f: &mut Fuzz) {
    let got = catch_unwind(AssertUnwindSafe(|| Epoch::from_canonical_bytes(bytes, x)))
        .unwrap_or_else(|_| panic!("the decoder panicked on {} bytes", bytes.len()));
    match got {
        Ok(e) => {
            f.accepted += 1;
            assert_eq!(e.canonical_bytes(), bytes, "an accepted stream re-encodes to itself");
            let r = decode(bytes);
            assert_eq!(encode(&r), bytes);
            assert_eq!(ref_validate(&r, Some(x)), Ok(()), "accepted, but the reference rejects it");
        }
        Err(err) => {
            let i = match err {
                DecodeError::Truncated => 0,
                DecodeError::TrailingBytes => 1,
                DecodeError::UnknownFormat(_) => 2,
                DecodeError::UnknownTag { .. } => 3,
                DecodeError::BadBool => 4,
                DecodeError::InvalidEntry => 5,
                DecodeError::Invalid(_) => 6,
                _ => 7,
            };
            f.rejected[i] += 1;
            if let DecodeError::Invalid(v) = err {
                // The reference parses what the decoder parsed and finds the same first rule.
                let r = decode(bytes);
                let want =
                    ref_validate(&r, Some(x)).expect_err("rejected for a rule the reference does not break");
                assert_eq!(rule_index(v.rule), usize::from(want));
                f.rules[usize::from(want)] += 1;
                f.rule_checked += 1;
            }
        }
    }
}

/// Every strict prefix of every real stream is rejected (never accepted, never a panic), and a
/// trailing byte is `TrailingBytes`.
#[test]
fn decoder_fuzz_truncations() {
    let (x, ss) = streams();
    let mut f = Fuzz::default();
    for s in &ss {
        check(s, &x, &mut f);
        for n in 0..s.len() {
            let got = catch_unwind(AssertUnwindSafe(|| Epoch::from_canonical_bytes(&s[..n], &x)))
                .unwrap_or_else(|_| panic!("the decoder panicked on a {n}-byte prefix"));
            assert!(got.is_err(), "a {n}-byte prefix of a {}-byte stream decoded", s.len());
            check(&s[..n], &x, &mut f);
        }
        let mut t = s.clone();
        t.push(0);
        assert_eq!(Epoch::from_canonical_bytes(&t, &x), Err(DecodeError::TrailingBytes));
    }
    eprintln!("truncations: {} streams, {:?}", ss.len(), f);
    assert_eq!(f.accepted, ss.len());
}

/// Byte flips (every byte with 0x01, 0x80 and 0xFF, and random bytes at random places) never
/// panic; what decodes re-encodes to itself and passes the reference's validation; what fails a
/// rule fails the same rule in the reference.
#[test]
fn decoder_fuzz_byte_flips() {
    let (x, ss) = streams();
    let mut f = Fuzz::default();
    let mut rng = Rng::new(0xf1, 0, 0xdec0de);
    for s in &ss {
        for i in 0..s.len() {
            for m in [0x01u8, 0x80, 0xFF] {
                let mut t = s.clone();
                t[i] ^= m;
                check(&t, &x, &mut f);
            }
        }
        for _ in 0..2000 {
            let mut t = s.clone();
            for _ in 0..1 + rng.below_u32(3) {
                let i = rng.below_u32(t.len() as u32) as usize;
                t[i] = rng.below_u32(256) as u8;
            }
            check(&t, &x, &mut f);
        }
    }
    eprintln!("byte flips: {f:?}");
    assert!(f.accepted > 0 && f.rule_checked > 100 && f.rejected[0] > 0 && f.rejected[5] > 0, "{f:?}");
    // The flips reach VR9's and VR10's extent-only parts through the larger extent, and every
    // rule a stream can express (VR8 cannot be written) on one path or the other. What decodes
    // against the larger extent passes every extent-free rule, so `validate_without_extent`
    // accepts it too (checked above, for each).
    assert!(f.big_checked > 1000 && f.rules[9] > 0 && f.rules[10] > 0, "{f:?}");
    assert!((1..=10).filter(|&r| r != 8).all(|r| f.rules[r] > 0), "{f:?}");
    assert!(f.rules_without_extent.iter().all(|&n| n == 0), "{f:?}");
}

/// Huge list counts and payload lengths (u32::MAX, and the true value + 1) are rejected, and
/// the decoder does not allocate for them (it caps each list's capacity by the bytes left; a
/// capacity of u32::MAX records would abort the test). The `retired` count gives `Truncated`
/// (its records are fixed-size and unchecked while parsed); other fields may first meet an
/// invalid tag, entry or rule.
#[test]
fn decoder_fuzz_huge_counts() {
    let (x, ss) = streams();
    let mut f = Fuzz::default();
    let mut payload_fields = 0;
    for s in &ss {
        let r = decode(s);
        let (counts, lens) = count_offsets(&r);
        payload_fields += lens.len();
        for &at in counts.iter().chain(&lens) {
            let mut t = s.clone();
            t[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
            if at == counts[0] {
                assert_eq!(
                    Epoch::from_canonical_bytes(&t, &x),
                    Err(DecodeError::Truncated),
                    "u32::MAX at {at}"
                );
            }
            check(&t, &x, &mut f);
            let mut t = s.clone();
            let v = u32::from_le_bytes(t[at..at + 4].try_into().unwrap());
            t[at..at + 4].copy_from_slice(&(v + 1).to_le_bytes());
            check(&t, &x, &mut f);
        }
    }
    assert!(payload_fields > 0, "the streams carry payloads");
    assert_eq!(f.accepted, 0, "{f:?}");
}

/// The fuzzed streams reach every list and both content kinds.
#[test]
fn decoder_fuzz_streams_reach_every_list() {
    let (_, ss) = streams();
    let rs: Vec<RefEpoch> = ss.iter().map(|s| decode(s)).collect();
    let born = rs.iter().flat_map(|r| &r.changed).filter(|c| c.born).count();
    let changed = rs.iter().flat_map(|r| &r.changed).filter(|c| !c.born).count();
    let payloads =
        rs.iter().flat_map(|r| &r.changed).filter(|c| matches!(c.content, RContent::Payload(_))).count();
    let exposure = rs.iter().flat_map(|r| &r.kept).filter(|k| k.flags & 1 != 0).count();
    let representation = rs.iter().flat_map(|r| &r.kept).filter(|k| k.flags & 2 != 0).count();
    let retired = rs.iter().map(|r| r.retired.len()).sum::<usize>();
    let entries = rs.iter().filter(|r| r.from.is_some()).map(|r| r.entries.len()).sum::<usize>();
    let counts = [retired, born, changed, payloads, exposure, representation, entries];
    eprintln!("streams {:?}, lists {counts:?}", ss.iter().map(|s| s.len()).collect::<Vec<_>>());
    assert!(counts.iter().all(|&c| c > 0), "{counts:?}");
}
