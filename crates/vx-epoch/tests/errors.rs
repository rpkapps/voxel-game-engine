//! ADR 0021 Verification V8 (producer guards), V9 (`merge` on the P1 counterexample), V10
//! (merge errors), V12 (rejected streams), and revision 7's refusal of an image whose live brick
//! lies in a chunk whose entry at `to` is Empty (F3).

mod common;

use common::{C, Stream, carve, fill, partial_payload, seq};
use vx_core::IVec3;
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::epoch_reference::{Mirror, MirrorError};
use vx_epoch::{DecodeError, Epoch, EpochProducer, MergeError, Rule, merge};
use vx_voxel::{BrickKey, ChunkKey, Extent, VoxelWorld};

fn one_chunk() -> Extent {
    Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap()
}

fn world() -> VoxelWorld {
    VoxelWorld::new(one_chunk())
}

fn small_fill(t: i32) -> vx_voxel::EditOp {
    fill(IVec3::new(t, 0, 0), IVec3::new(t + 1, 1, 1), 3)
}

// ------------------------------------------------------------------------------------------------
// V8: producer guards.

/// V8: a skipped apply (the producer sees the second delta first) panics.
#[test]
#[should_panic(expected = "an apply was skipped, reordered or reported late")]
fn v8_skipped_apply_panics() {
    let mut w = world();
    let mut p = EpochProducer::unlogged(&w, 0);
    let _r1 = w.apply(1, &[small_fill(0)]);
    let r2 = w.apply(1, &[small_fill(1)]);
    p.add_apply(&r2.delta, &w);
}

/// V8: reordered applies (both reported, second first) panic at the first report.
#[test]
#[should_panic(expected = "an apply was skipped, reordered or reported late")]
fn v8_reordered_applies_panic() {
    let mut w = world();
    let mut p = EpochProducer::unlogged(&w, 0);
    let r1 = w.apply(1, &[small_fill(0)]);
    let r2 = w.apply(1, &[small_fill(1)]);
    p.add_apply(&r2.delta, &w);
    p.add_apply(&r1.delta, &w);
}

/// V8: `add_apply` of an apply after a later apply was made (the view is ahead) panics.
#[test]
#[should_panic(expected = "an apply was skipped, reordered or reported late")]
fn v8_add_apply_after_a_later_apply_panics() {
    let mut w = world();
    let mut p = EpochProducer::unlogged(&w, 0);
    let r1 = w.apply(1, &[small_fill(0)]);
    let _r2 = w.apply(1, &[small_fill(1)]);
    assert_eq!(r1.delta.apply_seq(), 1);
    assert_eq!(seq(&w), 2);
    p.add_apply(&r1.delta, &w);
}

/// V8: the same delta reported twice panics.
#[test]
#[should_panic(expected = "an apply was skipped, reordered or reported late")]
fn v8_duplicate_report_panics() {
    let mut w = world();
    let mut p = EpochProducer::unlogged(&w, 0);
    let r1 = w.apply(1, &[small_fill(0)]);
    p.add_apply(&r1.delta, &w);
    p.add_apply(&r1.delta, &w);
}

/// V8: `finish_tick` with an unreported apply panics.
#[test]
#[should_panic(expected = "an unreported apply")]
fn v8_finish_tick_with_an_unreported_apply_panics() {
    let mut w = world();
    let mut p = EpochProducer::unlogged(&w, 0);
    let r1 = w.apply(1, &[small_fill(0)]);
    p.add_apply(&r1.delta, &w);
    let _ = w.apply(1, &[]); // an apply that changes nothing still counts
    let _ = p.finish_tick(1, &w);
}

/// V8: a tick that is not the previous tick + 1 panics (a gap).
#[test]
#[should_panic(expected = "is not the previous tick 0 + 1")]
fn v8_tick_gap_panics() {
    let w = world();
    let mut p = EpochProducer::unlogged(&w, 0);
    let _ = p.finish_tick(2, &w);
}

/// V8: a repeated tick panics.
#[test]
#[should_panic(expected = "is not the previous tick 1 + 1")]
fn v8_repeated_tick_panics() {
    let w = world();
    let mut p = EpochProducer::unlogged(&w, 0);
    let _ = p.finish_tick(1, &w);
    let _ = p.finish_tick(1, &w);
}

/// V8 (stage A's image request): an image inside an open tick panics; between ticks it works.
#[test]
#[should_panic(expected = "the view is not at the last finished tick")]
fn v8_image_inside_an_open_tick_panics() {
    let mut w = world();
    let mut p = EpochProducer::unlogged(&w, 0);
    let _ = p.image(&w);
    let r1 = w.apply(1, &[small_fill(0)]);
    p.add_apply(&r1.delta, &w);
    let _ = p.image(&w);
}

/// The guards accept the correct sequence, including empty applies and empty ticks.
#[test]
fn v8_correct_sequences_pass() {
    let mut w = world();
    let mut p = EpochProducer::unlogged(&w, 0);
    let _ = p.finish_tick(1, &w); // no apply: empty E(1)
    let r = w.apply(2, &[]);
    p.add_apply(&r.delta, &w);
    let r = w.apply(2, &[small_fill(0)]);
    p.add_apply(&r.delta, &w);
    let e = p.finish_tick(2, &w);
    assert_eq!(p.work_meter().applies, 2);
    assert_eq!(e.voxel().changed().len(), 1);
    let _ = p.image(&w);
}

// ------------------------------------------------------------------------------------------------
// V9 / V10: merge errors, on epochs decoded from hand-written streams.

fn k(x: i32) -> BrickKey {
    BrickKey::lod0(x, 0, 0)
}

fn decode(s: &Stream) -> Epoch {
    s.decode(&one_chunk()).unwrap_or_else(|e| panic!("{e:?}: {s:?}"))
}

/// A transition `from → from + 1` with the given lists and no entries.
fn tr(
    from: u64,
    retired: Vec<(BrickKey, u32)>,
    changed: Vec<common::ChangedRec>,
    kept: Vec<common::KeptRec>,
) -> Epoch {
    decode(&Stream { from: Some(from), to: from + 1, retired, changed, kept, entries: vec![] })
}

/// V9, V10, §8.6 P1: x = changed (K1, 7, born), y = changed (K2, 7, born) are each valid and
/// merge to `MergeError::Id`; no state applies x, then y.
#[test]
fn v9_v10_p1_counterexample_is_an_id_error() {
    let x = tr(0, vec![], vec![(k(0), 7, 1, 0xFF, 1, C::U(1))], vec![]);
    let y = tr(1, vec![], vec![(k(1), 7, 1, 0xFF, 1, C::U(1))], vec![]);
    assert_eq!(merge(&x, &y), Err(MergeError::Id));
    // No state applies both: from a state that admits x (chunk 0 a Node whose only brick is an
    // anchor at key 2, so the chunk stays a Node; revision 7's step 6 refuses a born brick in
    // an Empty chunk whose entry x does not list) y must fail.
    let i0 = decode(&Stream {
        from: None,
        to: 0,
        changed: vec![(k(2), 9, 1, 0xFF, 1, C::U(1))],
        entries: vec![(ChunkKey::lod0(0, 0, 0), 2)],
        ..Stream::default()
    });
    let mut m = Mirror::new(one_chunk());
    m.apply(&i0).unwrap();
    m.apply(&x).unwrap();
    assert!(m.apply(&y).is_err());
}

/// V10: non-contiguous ticks and an image on the right.
#[test]
fn v10_not_contiguous_and_image_on_the_right() {
    let x = tr(0, vec![], vec![(k(0), 1, 1, 0xFF, 1, C::U(1))], vec![]);
    let y = tr(2, vec![], vec![(k(1), 2, 1, 0xFF, 1, C::U(1))], vec![]);
    assert_eq!(merge(&x, &y), Err(MergeError::NotContiguous));
    let img = decode(&Stream {
        from: None,
        to: 1,
        entries: vec![(ChunkKey::lod0(0, 0, 0), 0)],
        ..Stream::default()
    });
    assert_eq!(merge(&x, &img), Err(MergeError::ImageOnRight));
    // An image on the left is fine.
    assert!(merge(&img, &y).is_err_and(|e| e == MergeError::NotContiguous));
}

/// V10: every lifetime violation `x.end ≠ y.start` for one key, with x's end from `changed`,
/// `kept` or `retired` and y's start from born `changed`, `retired`, non-born `changed` or
/// `kept`.
#[test]
fn v10_each_lifetime_violation() {
    let key = k(0);
    // x variants: end Some(1) (changed born / changed non-born / kept), end None (retired).
    let x_end_1 = [
        tr(0, vec![], vec![(key, 1, 1, 0xFF, 1, C::U(1))], vec![]),
        tr(0, vec![], vec![(key, 1, 2, 0x01, 0, C::U(2))], vec![]),
        tr(0, vec![], vec![], vec![(key, 1, 1, 1, None)]),
    ];
    let x_end_none = tr(0, vec![(key, 1)], vec![], vec![]);
    // y variants: start None (born), start Some(1), start Some(2).
    let y_born = tr(1, vec![], vec![(key, 5, 1, 0xFF, 1, C::U(1))], vec![]);
    let y_start = |id: u32| {
        [
            tr(1, vec![(key, id)], vec![], vec![]),
            tr(1, vec![], vec![(key, id, 3, 0x02, 0, C::U(3))], vec![]),
            tr(1, vec![], vec![], vec![(key, id, 1, 1, None)]),
        ]
    };
    let lifetime = Err(MergeError::Lifetime { key });
    let mut cases = 0;
    for x in &x_end_1 {
        assert_eq!(merge(x, &y_born), lifetime, "end Some, start None");
        for y in y_start(2) {
            assert_eq!(merge(x, &y), lifetime, "end Some(1), start Some(2)");
            cases += 1;
        }
        for y in y_start(1) {
            assert!(merge(x, &y).is_ok(), "end = start merges");
        }
        cases += 1;
    }
    for y in y_start(1) {
        assert_eq!(merge(&x_end_none, &y), lifetime, "end None, start Some");
        cases += 1;
    }
    assert!(merge(&x_end_none, &y_born).is_ok());
    assert_eq!(cases, 15);
}

/// The two-chunk extent for normalization cases: chunk (0,0,0) and (1,0,0).
fn two_chunks() -> Extent {
    Extent::from_chunks(IVec3::ZERO, [2, 1, 1]).unwrap()
}

/// An image at 0 with chunk A = Uniform(7, base 0) and chunk B = Node with brick (8,0,0)
/// (id 512, Uniform(3)).
fn image_uniform_and_node() -> Epoch {
    Stream {
        from: None,
        to: 0,
        changed: vec![(k(8), 512, 1, 0xFF, 1, C::U(3))],
        entries: vec![(ChunkKey::lod0(0, 0, 0), 1 | 7 << 16), (ChunkKey::lod0(1, 0, 0), 2)],
        ..Stream::default()
    }
    .decode(&two_chunks())
    .unwrap()
}

fn tr2(kept: Vec<common::KeptRec>, changed: Vec<common::ChangedRec>) -> Epoch {
    Stream { from: Some(0), to: 1, kept, changed, ..Stream::default() }.decode(&two_chunks()).unwrap()
}

/// V10: during normalization a brick of a still-Uniform chunk that disagrees with its entry
/// (wrong id, wrong generation, wrong material) is `UniformMismatch`; an agreeing EXPOSURE
/// record is dropped; a live brick of a Node chunk without content is `MissingContent`.
#[test]
fn v10_normalization_errors() {
    let img = image_uniform_and_node();
    let b = k(1); // brick (1,0,0) of chunk A: n2 1, id 1
    // Agreeing EXPOSURE: dropped, the result is the image.
    let ok = merge(&img, &tr2(vec![(b, 1, 1, 1, None)], vec![])).unwrap();
    assert_eq!(ok.voxel(), img.voxel());
    let mismatch = Err(MergeError::UniformMismatch { key: b });
    assert_eq!(merge(&img, &tr2(vec![(b, 2, 1, 1, None)], vec![])), mismatch, "id");
    assert_eq!(merge(&img, &tr2(vec![(b, 1, 2, 1, None)], vec![])), mismatch, "generation");
    assert_eq!(merge(&img, &tr2(vec![(b, 1, 1, 2, Some(9))], vec![])), mismatch, "material");
    assert_eq!(merge(&img, &tr2(vec![], vec![(b, 1, 2, 0x01, 0, C::U(9))])), mismatch, "changed content");
    // A Node chunk's brick that the image does not list, touched by EXPOSURE: no content.
    let nb = k(9);
    assert_eq!(
        merge(&img, &tr2(vec![(nb, 600, 1, 1, None)], vec![])),
        Err(MergeError::MissingContent { key: nb })
    );
}

/// ADR 0021 §8.3 and §8.5 of revision 7 (F3, deviation 2 absorbed): a transition that sets a
/// chunk to Empty without retiring the image's live brick in it. Revision 6's reference consumer
/// applied both (it did not compare entries with bricks) and literal normalization kept the brick
/// as `changed` in a non-Node chunk, an image that broke VR9 (a debug panic, a release-build
/// invalid image). Revision 7: the reference consumer refuses the transition (step 6: an Empty
/// chunk holds no brick) and normalization returns `Representation` in every build.
#[test]
fn a_chunk_set_to_empty_with_a_live_brick_is_refused() {
    let img = image_uniform_and_node();
    let y = Stream { from: Some(0), to: 1, entries: vec![(ChunkKey::lod0(1, 0, 0), 0)], ..Stream::default() }
        .decode(&two_chunks())
        .unwrap();
    let chunk = ChunkKey::lod0(1, 0, 0);
    let mut m = Mirror::new(two_chunks());
    m.apply(&img).unwrap();
    assert_eq!(m.apply(&y), Err(MirrorError::Representation { chunk }));
    assert_eq!(merge(&img, &y), Err(MergeError::Representation { chunk }));
    // Retiring the brick as well makes both admit the transition, and the merge is a valid image
    // with the chunk Empty and no brick.
    let y2 = Stream {
        from: Some(0),
        to: 1,
        retired: vec![(k(8), 512)],
        entries: vec![(chunk, 0)],
        ..Stream::default()
    }
    .decode(&two_chunks())
    .unwrap();
    let mut m = Mirror::new(two_chunks());
    m.apply(&img).unwrap();
    m.apply(&y2).unwrap();
    let out = merge(&img, &y2).unwrap();
    out.validate(&two_chunks()).unwrap();
    assert!(out.voxel().changed().is_empty());
}

// ------------------------------------------------------------------------------------------------
// V12: rejected streams.

/// V12: unknown format, unknown tags, a bad `born` byte and invalid entries are rejected; the
/// error names no id.
#[test]
fn v12_malformed_streams_are_rejected() {
    let e = one_chunk();
    let good = Stream {
        from: Some(0),
        to: 1,
        changed: vec![(k(0), 1, 1, 0xFF, 1, C::U(1))],
        entries: vec![(ChunkKey::lod0(0, 0, 0), 2)],
        ..Stream::default()
    };
    let b = good.bytes();
    assert!(Epoch::from_canonical_bytes(&b, &e).is_ok());
    let patch = |at: usize, v: u8| {
        let mut c = b.clone();
        c[at] = v;
        Epoch::from_canonical_bytes(&c, &e)
    };
    assert_eq!(patch(0, 2), Err(DecodeError::UnknownFormat(2)));
    assert_eq!(patch(2, 2), Err(DecodeError::UnknownTag { what: "from", value: 2 }));
    // Offsets: format 2, from 1 + 8, to 8 → part tag at 19.
    assert_eq!(patch(19, 0x57), Err(DecodeError::UnknownTag { what: "part", value: 0x57 }));
    // retired count at 20..24, changed count 24..28, record at 28: key 13, id 4, gen 2, mask 1,
    // born at 48, content tag at 49.
    assert_eq!(patch(48, 2), Err(DecodeError::BadBool));
    assert_eq!(patch(49, 3), Err(DecodeError::UnknownTag { what: "content", value: 3 }));
    // Entries: kept count 52..56, entries count 56..60, chunk key 60..73, entry u64 at 73.
    assert_eq!(b.len(), 81);
    assert_eq!(patch(73, 3), Err(DecodeError::InvalidEntry), "not resident");
    assert_eq!(patch(73 + 4, 1), Err(DecodeError::InvalidEntry), "a Node with a reference");
    assert_eq!(patch(73 + 1, 1), Err(DecodeError::InvalidEntry), "a reserved bit of a Node");
    assert_eq!(patch(73, 1), Err(DecodeError::InvalidEntry), "a Uniform with material 0");
    // An unknown later part (a format raise is required for new parts).
    let mut c = b.clone();
    c.push(0x57);
    assert_eq!(Epoch::from_canonical_bytes(&c, &e), Err(DecodeError::TrailingBytes));
    // A huge count does not allocate: it is truncated.
    let mut c = b.clone();
    c[24..28].copy_from_slice(&u32::MAX.to_le_bytes());
    assert_eq!(Epoch::from_canonical_bytes(&c, &e), Err(DecodeError::Truncated));
    // A payload length past the end.
    let p = Stream { changed: vec![(k(0), 1, 1, 0xFF, 1, C::P(partial_payload(&[0], 4)))], ..good.clone() };
    let mut c = p.bytes();
    c[50..54].copy_from_slice(&1000u32.to_le_bytes());
    assert_eq!(Epoch::from_canonical_bytes(&c, &e), Err(DecodeError::Truncated));
}

/// The rule a stream breaks, through the decoder (which validates against the extent).
fn rule_of(s: &Stream, e: &Extent) -> Rule {
    match s.decode(e) {
        Err(DecodeError::Invalid(v)) => v.rule,
        other => panic!("expected a validation error, got {other:?} for {s:?}"),
    }
}

/// V12: streams whose epoch breaks a VR rule are rejected with that rule (every rule the stream
/// can express; VR8 cannot be written, since an entry nibble is at most 15: the in-crate
/// validation tests cover it).
#[test]
fn v12_streams_breaking_each_rule_are_rejected() {
    let e = one_chunk();
    let base = Stream { from: Some(0), to: 1, ..Stream::default() };
    let ch = |x: i32, id: u32, born: u8, mask: u8| (k(x), id, 1u16, mask, born, C::U(1));
    let with = |f: &dyn Fn(&mut Stream)| {
        let mut s = base.clone();
        f(&mut s);
        s
    };
    assert_eq!(rule_of(&with(&|s| s.changed = vec![ch(1, 1, 1, 0xFF), ch(0, 2, 1, 0xFF)]), &e), Rule::Vr1);
    assert_eq!(rule_of(&with(&|s| s.retired = vec![(k(0), 1), (k(0), 2)]), &e), Rule::Vr1);
    assert_eq!(
        rule_of(&with(&|s| s.entries = vec![(ChunkKey::lod0(0, 0, 0), 2), (ChunkKey::lod0(0, 0, 0), 2)]), &e),
        Rule::Vr1
    );
    assert_eq!(
        rule_of(
            &with(&|s| {
                s.changed = vec![ch(0, 1, 1, 0xFF)];
                s.kept = vec![(k(0), 2, 1, 1, None)]
            }),
            &e
        ),
        Rule::Vr2
    );
    assert_eq!(
        rule_of(
            &with(&|s| {
                s.retired = vec![(k(0), 1)];
                s.kept = vec![(k(0), 2, 1, 1, None)]
            }),
            &e
        ),
        Rule::Vr2
    );
    assert_eq!(
        rule_of(
            &with(&|s| {
                s.retired = vec![(k(0), 1)];
                s.changed = vec![ch(0, 2, 0, 0x01)]
            }),
            &e
        ),
        Rule::Vr3
    );
    assert_eq!(rule_of(&with(&|s| s.changed = vec![ch(0, 1, 1, 0x7F)]), &e), Rule::Vr4);
    assert_eq!(rule_of(&with(&|s| s.changed = vec![ch(0, 1, 0, 0)]), &e), Rule::Vr4);
    assert_eq!(rule_of(&with(&|s| s.kept = vec![(k(0), 1, 1, 4, None)]), &e), Rule::Vr5);
    assert_eq!(rule_of(&with(&|s| s.kept = vec![(k(0), 1, 1, 0, None)]), &e), Rule::Vr5);
    assert_eq!(
        rule_of(
            &with(&|s| {
                s.changed = vec![ch(0, 3, 1, 0xFF)];
                s.kept = vec![(k(1), 3, 1, 1, None)]
            }),
            &e
        ),
        Rule::Vr6
    );
    assert_eq!(rule_of(&with(&|s| s.retired = vec![(k(0), 3), (k(1), 3)]), &e), Rule::Vr6);
    assert_eq!(rule_of(&with(&|s| s.changed = vec![ch(0, u32::MAX, 1, 0xFF)]), &e), Rule::Vr7);
    assert_eq!(rule_of(&with(&|s| s.changed = vec![(k(0), 1, 1, 0xFF, 1, C::U(0))]), &e), Rule::Vr7);
    assert_eq!(rule_of(&with(&|s| s.kept = vec![(k(0), 1, 1, 2, Some(0))]), &e), Rule::Vr7);
    // A non-canonical payload (the full single-material brick is `Uniform`).
    let mut full_uniform = Vec::new();
    full_uniform.extend_from_slice(&0x0000_0801u32.to_le_bytes());
    full_uniform.extend_from_slice(&[4, 0, 0, 0]);
    assert_eq!(
        rule_of(&with(&|s| s.changed = vec![(k(0), 1, 1, 0xFF, 1, C::P(full_uniform.clone()))]), &e),
        Rule::Vr7
    );
    let mut junk = partial_payload(&[3], 4);
    junk[0] ^= 0x10;
    assert_eq!(
        rule_of(&with(&|s| s.changed = vec![(k(0), 1, 1, 0xFF, 1, C::P(junk.clone()))]), &e),
        Rule::Vr7
    );
    // VR9: from >= to; an image with retired, kept, non-born or non-Node-chunk records, with a
    // Node chunk that lists no brick (review finding F1), or without every chunk of the extent.
    // The base image holds one born brick: a Node chunk of a state always holds a non-empty
    // brick (ADR 0020 §5), so a brick-less Node image is no image of a state (before the review
    // this base had no brick and decoded).
    assert_eq!(rule_of(&Stream { from: Some(1), to: 1, ..Stream::default() }, &e), Rule::Vr9);
    let img = |f: &dyn Fn(&mut Stream)| {
        let mut s = Stream {
            from: None,
            to: 0,
            changed: vec![ch(0, 1, 1, 0xFF)],
            entries: vec![(ChunkKey::lod0(0, 0, 0), 2)],
            ..Stream::default()
        };
        f(&mut s);
        s
    };
    assert!(img(&|_| {}).decode(&e).is_ok());
    assert_eq!(rule_of(&img(&|s| s.changed = vec![]), &e), Rule::Vr9);
    assert_eq!(rule_of(&img(&|s| s.retired = vec![(k(0), 1)]), &e), Rule::Vr9);
    assert_eq!(rule_of(&img(&|s| s.kept = vec![(k(1), 2, 1, 1, None)]), &e), Rule::Vr9);
    assert_eq!(rule_of(&img(&|s| s.changed = vec![ch(0, 1, 0, 0x01)]), &e), Rule::Vr9);
    assert_eq!(
        rule_of(
            &img(&|s| {
                s.changed = vec![ch(0, 1, 1, 0xFF)];
                s.entries = vec![(ChunkKey::lod0(0, 0, 0), 0)]
            }),
            &e
        ),
        Rule::Vr9
    );
    assert_eq!(rule_of(&img(&|s| s.entries = vec![]), &e), Rule::Vr9);
    // Only the extent's "every chunk" part: no entry and no brick.
    assert_eq!(
        rule_of(
            &img(&|s| {
                s.changed = vec![];
                s.entries = vec![]
            }),
            &e
        ),
        Rule::Vr9
    );
    // VR10: a Uniform entry in a transition; keys with lod > 0 or outside the extent.
    assert_eq!(rule_of(&with(&|s| s.entries = vec![(ChunkKey::lod0(0, 0, 0), 1 | 7 << 16)]), &e), Rule::Vr10);
    assert_eq!(
        rule_of(&with(&|s| s.changed = vec![(BrickKey::new(1, 0, 0, 0), 1, 1, 0xFF, 1, C::U(1))]), &e),
        Rule::Vr10
    );
    assert_eq!(rule_of(&with(&|s| s.changed = vec![ch(8, 1, 1, 0xFF)]), &e), Rule::Vr10);
    assert_eq!(rule_of(&with(&|s| s.entries = vec![(ChunkKey::lod0(1, 0, 0), 0)]), &e), Rule::Vr10);
    assert_eq!(rule_of(&with(&|s| s.retired = vec![(k(-1), 1)]), &e), Rule::Vr10);
}

/// The world builder's Uniform chunk, carved whole (Uniform → Empty), and a Node chunk emptied
/// and refilled within one tick, through the producer (directed V1 cases).
#[test]
fn v1_directed_uniform_to_empty_and_node_empty_node_in_one_tick() {
    let e = Extent::from_chunks(IVec3::ZERO, [2, 1, 1]).unwrap();
    let mut w = VoxelWorld::build(e, &|p: IVec3| {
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
    let i0 = p.image(&w);
    // Tick 1: carve chunk A whole; empty chunk B, then refill part of it, in two applies.
    for ops in [
        vec![carve(IVec3::ZERO, IVec3::splat(64)), carve(IVec3::new(64, 0, 0), IVec3::new(128, 64, 64))],
        vec![fill(IVec3::new(70, 0, 0), IVec3::new(90, 2, 2), 5)],
    ] {
        let r = w.apply(1, &ops);
        p.add_apply(&r.delta, &w);
    }
    let e1 = p.finish_tick(1, &w);
    let v = e1.voxel();
    assert_eq!(v.retired().len(), 512 + 8 * 8, "512 bricks of A, all ground bricks of B");
    assert!(v.changed().iter().all(|c| c.born() && c.mask() == 0xFF));
    let i1 = p.image(&w);
    assert_eq!(merge(&i0, &e1).unwrap(), *i1);
    let mut m = Mirror::new(e);
    m.apply(&i0).unwrap();
    m.apply(&e1).unwrap();
    assert_eq!(m.content_hash(), w.content_hash());
}

// V1 on ADR 0021's fixture sub-extents (W-TG, W-CITY, W-RUB-M1): `tests/fixture_coherence.rs`
// (added by the independent review; it replaces the STUB that stood here).
