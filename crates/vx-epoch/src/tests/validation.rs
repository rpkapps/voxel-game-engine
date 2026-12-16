//! ADR 0021 Verification V9: one rejection test per rule VR1–VR10, with and without the extent,
//! on epochs built field by field (so that cases no stream can express, such as an AADF value of
//! 16 or a Uniform base past `MAX_UNIFORM_BASE`, are covered too).

use vx_core::IVec3;
use vx_voxel::entry::MAX_UNIFORM_BASE;
use vx_voxel::{BrickId, BrickKey, ChunkKey, Extent, LogicalEntry};

use crate::record::{BrickContent, Changed, Epoch, Kept, VoxelPart};
use crate::validate::Rule;

fn extent() -> Extent {
    Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap()
}

fn k(x: i32) -> BrickKey {
    BrickKey::lod0(x, 0, 0)
}

fn c0() -> ChunkKey {
    ChunkKey::lod0(0, 0, 0)
}

fn ch(key: BrickKey, id: u32, born: bool, mask: u8) -> Changed {
    Changed { key, id: BrickId(id), generation: 1, mask, born, content: BrickContent::Uniform(1) }
}

fn kp(key: BrickKey, id: u32, flags: u8, uniform: Option<u16>) -> Kept {
    Kept { key, id: BrickId(id), generation: 1, flags, uniform }
}

/// A valid transition 0 → 1 (one changed, one kept, one retired brick, no entries).
fn transition() -> Epoch {
    Epoch {
        from: Some(0),
        to: 1,
        voxel: VoxelPart {
            retired: vec![(k(0), BrickId(10))],
            changed: vec![ch(k(1), 11, false, 0x01)],
            kept: vec![kp(k(2), 12, 1, None)],
            entries: vec![],
            payloads: vec![],
        },
    }
}

/// A valid image at 0: one Node chunk with one brick.
fn image() -> Epoch {
    Epoch {
        from: None,
        to: 0,
        voxel: VoxelPart {
            retired: vec![],
            changed: vec![ch(k(1), 11, true, 0xFF)],
            kept: vec![],
            entries: vec![(c0(), LogicalEntry::Node)],
            payloads: vec![],
        },
    }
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

/// The rule each validation reports: (with the extent, without it).
fn rules(e: &Epoch) -> (Option<Rule>, Option<Rule>) {
    (e.validate(&extent()).err().map(|v| v.rule), e.validate_without_extent().err().map(|v| v.rule))
}

/// Asserts that `f` applied to a copy of `base` breaks `rule` with and without the extent.
#[track_caller]
fn breaks(base: &Epoch, rule: Rule, f: impl FnOnce(&mut Epoch)) {
    let mut e = base.clone();
    f(&mut e);
    assert_eq!(rules(&e), (Some(rule), Some(rule)), "{e:?}");
}

/// Asserts that `f` applied to a copy of `base` breaks `rule` only against the extent.
#[track_caller]
fn breaks_with_extent_only(base: &Epoch, rule: Rule, f: impl FnOnce(&mut Epoch)) {
    let mut e = base.clone();
    f(&mut e);
    assert_eq!(rules(&e), (Some(rule), None), "{e:?}");
}

#[test]
fn the_bases_are_valid() {
    assert_eq!(rules(&transition()), (None, None));
    assert_eq!(rules(&image()), (None, None));
}

/// V9, VR1: every list strictly increasing by key (unsorted and duplicate keys).
#[test]
fn v9_vr1_sorted_lists() {
    let t = transition();
    breaks(&t, Rule::Vr1, |e| e.voxel.retired = vec![(k(3), BrickId(1)), (k(0), BrickId(2))]);
    breaks(&t, Rule::Vr1, |e| e.voxel.retired = vec![(k(0), BrickId(1)), (k(0), BrickId(2))]);
    breaks(&t, Rule::Vr1, |e| e.voxel.changed = vec![ch(k(4), 1, false, 1), ch(k(3), 2, false, 1)]);
    breaks(&t, Rule::Vr1, |e| e.voxel.kept = vec![kp(k(3), 1, 1, None), kp(k(3), 2, 1, None)]);
    breaks(&t, Rule::Vr1, |e| {
        e.voxel.entries = vec![(c0(), LogicalEntry::Node), (c0(), LogicalEntry::Node)];
    });
}

/// V9, VR2: no key in changed and kept, or in retired and kept.
#[test]
fn v9_vr2_disjoint_lists() {
    let t = transition();
    breaks(&t, Rule::Vr2, |e| e.voxel.kept = vec![kp(k(1), 12, 1, None)]);
    breaks(&t, Rule::Vr2, |e| e.voxel.kept = vec![kp(k(0), 12, 1, None)]);
}

/// V9, VR3: a key in retired and changed is born.
#[test]
fn v9_vr3_retired_and_changed_is_born() {
    let t = transition();
    breaks(&t, Rule::Vr3, |e| e.voxel.changed = vec![ch(k(0), 11, false, 0x01)]);
    let mut ok = t.clone();
    ok.voxel.changed = vec![ch(k(0), 11, true, 0xFF)];
    assert_eq!(rules(&ok), (None, None));
}

/// V9, VR4: born iff mask 0xFF, and no mask 0.
#[test]
fn v9_vr4_masks() {
    let t = transition();
    breaks(&t, Rule::Vr4, |e| e.voxel.changed[0] = ch(k(1), 11, true, 0x0F));
    breaks(&t, Rule::Vr4, |e| e.voxel.changed[0] = ch(k(1), 11, false, 0));
}

/// V9, VR5: flags in 1..=3 and `uniform` Some iff REPRESENTATION.
#[test]
fn v9_vr5_kept_flags() {
    let t = transition();
    breaks(&t, Rule::Vr5, |e| e.voxel.kept[0] = kp(k(2), 12, 0, None));
    breaks(&t, Rule::Vr5, |e| e.voxel.kept[0] = kp(k(2), 12, 4, None));
    breaks(&t, Rule::Vr5, |e| e.voxel.kept[0] = kp(k(2), 12, 1, Some(3)));
    breaks(&t, Rule::Vr5, |e| e.voxel.kept[0] = kp(k(2), 12, 2, None));
}

/// V9, VR6: ids distinct across changed and kept, and within retired.
#[test]
fn v9_vr6_distinct_ids() {
    let t = transition();
    breaks(&t, Rule::Vr6, |e| e.voxel.kept[0].id = BrickId(11));
    breaks(&t, Rule::Vr6, |e| e.voxel.retired = vec![(k(0), BrickId(10)), (k(3), BrickId(10))]);
    breaks(&t, Rule::Vr6, |e| e.voxel.changed = vec![ch(k(1), 11, false, 1), ch(k(3), 11, false, 1)]);
    // A retired id equal to a live id is allowed (reuse).
    let mut ok = t.clone();
    ok.voxel.retired[0].1 = BrickId(11);
    assert_eq!(rules(&ok), (None, None));
}

/// V9, VR6 (revision 7, review note N1): in an image, the implied ids `base..base + 512` of the
/// Uniform entries are pairwise disjoint and contain no changed id. Before revision 7 such an
/// image passed validation and the decoder, and only the reference consumer refused it.
#[test]
fn v9_vr6_implied_ids_of_an_image() {
    let uniform = |x: i32, base: u32| {
        (ChunkKey::lod0(x, 0, 0), LogicalEntry::Uniform { material: 2, base: BrickId(base) })
    };
    // Two Uniform chunks with disjoint blocks next to a Node chunk with brick id 11.
    let mut i = image();
    i.voxel.entries.push(uniform(1, 1024));
    i.voxel.entries.push(uniform(2, 1536));
    assert_eq!(i.validate_without_extent().err().map(|v| v.rule), None);
    // Overlapping blocks (by one id, either order).
    let mut e = i.clone();
    e.voxel.entries[2].1 = LogicalEntry::Uniform { material: 2, base: BrickId(1535) };
    assert_eq!(e.validate_without_extent().err().map(|v| v.rule), Some(Rule::Vr6));
    e.voxel.entries[1].1 = LogicalEntry::Uniform { material: 2, base: BrickId(1536 + 511) };
    e.voxel.entries[2].1 = LogicalEntry::Uniform { material: 2, base: BrickId(1536) };
    assert_eq!(e.validate_without_extent().err().map(|v| v.rule), Some(Rule::Vr6));
    // A changed id at the first and the last id of a block, inside it, and just outside it.
    let cases = [
        (11, 11, Some(Rule::Vr6)),
        (11, 0, Some(Rule::Vr6)),
        (11, 12, None),
        (600, 89, Some(Rule::Vr6)),
        (600, 88, None),
    ];
    for (id, base, rule) in cases {
        let mut e = image();
        e.voxel.changed[0].id = BrickId(id);
        e.voxel.entries.push(uniform(1, base));
        assert_eq!(e.validate_without_extent().err().map(|v| v.rule), rule, "id {id}, base {base}");
    }
    // A transition carries no Uniform entry (VR10), so the rule is about images only; the extent
    // check is VR10's, so the extent-free result is the point here.
    assert_eq!(rules(&image()), (None, None));
}

/// V9, VR7: no id is u32::MAX; payloads canonical and covering the arena; no material 0; a
/// Uniform entry's id block does not contain u32::MAX.
#[test]
fn v9_vr7_ids_payloads_materials() {
    let t = transition();
    breaks(&t, Rule::Vr7, |e| e.voxel.retired[0].1 = BrickId(u32::MAX));
    breaks(&t, Rule::Vr7, |e| e.voxel.changed[0].id = BrickId(u32::MAX));
    breaks(&t, Rule::Vr7, |e| e.voxel.kept[0].id = BrickId(u32::MAX));
    breaks(&t, Rule::Vr7, |e| e.voxel.changed[0].content = BrickContent::Uniform(0));
    breaks(&t, Rule::Vr7, |e| e.voxel.kept[0] = kp(k(2), 12, 2, Some(0)));
    let p = payload();
    let len = p.len() as u32;
    let mut with_payload = t.clone();
    with_payload.voxel.changed[0].content = BrickContent::Payload { offset: 0, len };
    with_payload.voxel.payloads = p.clone();
    assert_eq!(rules(&with_payload), (None, None));
    breaks(&with_payload, Rule::Vr7, |e| e.voxel.payloads.push(0)); // uncovered byte
    breaks(&with_payload, Rule::Vr7, |e| {
        e.voxel.payloads.insert(0, 0); // a gap before the range
        e.voxel.changed[0].content = BrickContent::Payload { offset: 1, len };
    });
    breaks(&with_payload, Rule::Vr7, |e| {
        e.voxel.changed[0].content = BrickContent::Payload { offset: 0, len: len + 1 }
    });
    breaks(&with_payload, Rule::Vr7, |e| e.voxel.payloads[0] ^= 0x10); // not canonical
    // A Uniform entry: material 0, or an id block past MAX_UNIFORM_BASE (image, so VR10 allows
    // the Uniform entry).
    let uniform = |material, base| Epoch {
        from: None,
        to: 0,
        voxel: VoxelPart {
            entries: vec![(c0(), LogicalEntry::Uniform { material, base: BrickId(base) })],
            ..VoxelPart::default()
        },
    };
    assert_eq!(rules(&uniform(3, MAX_UNIFORM_BASE)), (None, None));
    breaks(&uniform(0, 0), Rule::Vr7, |_| {});
    breaks(&uniform(3, MAX_UNIFORM_BASE + 1), Rule::Vr7, |_| {});
}

/// V9, VR8: every AADF value ≤ 15 (no stream can carry 16: an entry nibble has four bits).
#[test]
fn v9_vr8_aadf() {
    let t = transition();
    let mut ok = t.clone();
    ok.voxel.entries = vec![(c0(), LogicalEntry::Empty { aadf: [15; 6] })];
    assert_eq!(rules(&ok), (None, None));
    breaks(&ok, Rule::Vr8, |e| e.voxel.entries[0].1 = LogicalEntry::Empty { aadf: [0, 0, 16, 0, 0, 0] });
}

/// V9, VR9: an image has the image shape and (with the extent) lists every chunk; a transition
/// has `from < to` (ADR 0021 §2; the model's `from <= to` is not followed).
#[test]
fn v9_vr9_shapes() {
    let t = transition();
    breaks(&t, Rule::Vr9, |e| e.from = Some(1));
    breaks(&t, Rule::Vr9, |e| e.from = Some(2));
    let i = image();
    breaks(&i, Rule::Vr9, |e| e.voxel.retired = vec![(k(0), BrickId(1))]);
    breaks(&i, Rule::Vr9, |e| e.voxel.kept = vec![kp(k(2), 1, 1, None)]);
    breaks(&i, Rule::Vr9, |e| e.voxel.changed[0] = ch(k(1), 11, false, 1));
    breaks(&i, Rule::Vr9, |e| e.voxel.entries[0].1 = LogicalEntry::Empty { aadf: [0; 6] });
    // A brick in a Uniform chunk (base 512: the implied ids 512..1024 do not contain the brick's
    // id 11, so VR6 of revision 7 does not fire first).
    breaks(&i, Rule::Vr9, |e| {
        e.voxel.entries[0].1 = LogicalEntry::Uniform { material: 1, base: BrickId(512) };
    });
    breaks(&i, Rule::Vr9, |e| e.voxel.changed[0].key = BrickKey::lod0(8, 0, 0)); // chunk absent
    breaks_with_extent_only(&i, Rule::Vr9, |e| {
        e.voxel.changed.clear();
        e.voxel.entries.clear();
    });
}

/// Review finding F1: VR9's image shape (every non-empty brick of a Node chunk listed) together
/// with ADR 0020 §5 (a Node left without a non-empty brick becomes Empty) means an image's Node
/// entry lists at least one brick. Before the fix an image with a brick-less Node entry passed
/// both validations and the decoder.
#[test]
fn v9_vr9_image_node_without_a_brick() {
    let i = image();
    breaks(&i, Rule::Vr9, |e| e.voxel.changed.clear());
    // A second Node chunk without a brick next to one with a brick (outside the 1-chunk extent,
    // so only the extent-free result is the point; VR9 still comes before VR10).
    breaks(&i, Rule::Vr9, |e| e.voxel.entries.push((ChunkKey::lod0(1, 0, 0), LogicalEntry::Node)));
    // The decoder rejects the stream too.
    let mut e = image();
    e.voxel.changed.clear();
    let bytes = crate::canonical::canonical_bytes(&e);
    match Epoch::from_canonical_bytes(&bytes, &extent()) {
        Err(crate::DecodeError::Invalid(v)) => assert_eq!(v.rule, Rule::Vr9),
        other => panic!("decoded a brick-less Node image: {other:?}"),
    }
    // A transition may list a Node entry without bricks (its bricks are unchanged).
    let mut t = transition();
    t.voxel.entries.push((c0(), LogicalEntry::Node));
    assert_eq!(rules(&t), (None, None));
}

/// V9, VR10: no Uniform entry in a transition; LOD 0 keys; (with the extent) keys inside it.
#[test]
fn v9_vr10_entries_and_keys() {
    let t = transition();
    breaks(&t, Rule::Vr10, |e| {
        e.voxel.entries = vec![(c0(), LogicalEntry::Uniform { material: 1, base: BrickId(0) })];
    });
    breaks(&t, Rule::Vr10, |e| e.voxel.kept[0].key = BrickKey::new(1, 2, 0, 0));
    breaks(&t, Rule::Vr10, |e| e.voxel.entries = vec![(ChunkKey::new(1, 0, 0, 0), LogicalEntry::Node)]);
    breaks_with_extent_only(&t, Rule::Vr10, |e| e.voxel.kept[0].key = k(8));
    breaks_with_extent_only(&t, Rule::Vr10, |e| e.voxel.retired[0].0 = BrickKey::lod0(-1, 0, 0));
    breaks_with_extent_only(&t, Rule::Vr10, |e| {
        e.voxel.entries = vec![(ChunkKey::lod0(0, 1, 0), LogicalEntry::Node)];
    });
}

/// V9: the first failing rule in rule order is reported (VR1 before VR6).
#[test]
fn v9_rule_order() {
    let mut e = transition();
    e.voxel.retired = vec![(k(3), BrickId(1)), (k(0), BrickId(1))];
    assert_eq!(rules(&e), (Some(Rule::Vr1), Some(Rule::Vr1)));
}
