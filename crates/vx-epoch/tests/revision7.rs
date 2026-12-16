//! ADR 0021 revision 7: the ids reserved at the M1 freeze and the decoder's rule for them (§3,
//! §10.2 item 5, §10.3), and the reference consumer's representation preconditions (§8.5 steps 2
//! and 6, the F3 choice) with the merge's `Representation` error (§8.3).
//!
//! Each test fails on revision 6's crate: the constants did not exist, the decoder reported every
//! later byte as `TrailingBytes`, and the `Mirror` admitted transitions that disagree with the
//! representation.

mod common;

use common::{C, Stream, fill};
use vx_core::IVec3;
use vx_epoch::canonical::{FORMAT, VOXEL_PART_TAG};
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::epoch_reference::{Mirror, MirrorError};
use vx_epoch::reserved::{
    BODY_PART_TAG, ENVIRONMENT_PART_TAG, EVENT_KIND_BUILD_FX, EVENT_PART_TAG, FIELD_PART_TAG, PLANE_PART_TAG,
    RESERVED_PART_TAGS,
};
use vx_epoch::{DecodeError, Epoch, EpochProducer, MergeError, merge};
use vx_voxel::{BrickKey, ChunkKey, Extent, VoxelWorld};

// ------------------------------------------------------------------------------------------------
// §3: the reserved ids.

/// The frozen values: changing one after the M1 freeze needs a superseding ADR (§3 rule 2).
#[test]
fn reserved_ids_are_pinned() {
    assert_eq!(FORMAT, 1, "later parts do not raise the format number");
    assert_eq!(VOXEL_PART_TAG, 0x56);
    assert_eq!(
        [EVENT_PART_TAG, BODY_PART_TAG, ENVIRONMENT_PART_TAG, FIELD_PART_TAG, PLANE_PART_TAG],
        [b'A', b'B', b'E', b'F', b'P']
    );
    assert_eq!(RESERVED_PART_TAGS, [0x41, 0x42, 0x45, 0x46, 0x50]);
    assert!(RESERVED_PART_TAGS.windows(2).all(|w| w[0] < w[1]), "stream order is ascending");
    assert!(!RESERVED_PART_TAGS.contains(&VOXEL_PART_TAG));
    assert_eq!(EVENT_KIND_BUILD_FX, 0x0100);
}

// ------------------------------------------------------------------------------------------------
// §10.3: the decoder's rule for a reserved part.

/// An image and a transition of a small world, as produced.
fn real_epochs() -> (Extent, Vec<Epoch>) {
    let x = Extent::from_chunks(IVec3::ZERO, [2, 1, 1]).unwrap();
    let mut w = VoxelWorld::new(x);
    let mut p = EpochProducer::unlogged(&w, 0);
    let image = p.image(&w);
    let r = w.apply(1, &[fill(IVec3::new(60, 0, 0), IVec3::new(70, 3, 2), 3)]);
    p.add_apply(&r.delta, &w);
    let t = p.finish_tick(1, &w);
    assert!(!t.voxel().changed().is_empty());
    (x, vec![(*image).clone(), (*t).clone()])
}

/// A later part after the voxel part is `ReservedPart` when its first byte is a reserved tag,
/// whatever follows (a well-formed frame, a bare tag, a frame with a bad length), and
/// `TrailingBytes` for every other byte value (including a second voxel part). The stream
/// without it decodes and re-encodes to the same bytes, so revision 7 changes no format-1 stream.
#[test]
fn a_reserved_part_is_rejected_never_skipped() {
    let (x, epochs) = real_epochs();
    for e in &epochs {
        let bytes = e.canonical_bytes();
        let back = Epoch::from_canonical_bytes(&bytes, &x).unwrap();
        assert_eq!(back.canonical_bytes(), bytes);
        assert_eq!(back.digest(), e.digest());
        for tag in RESERVED_PART_TAGS {
            let frames: [Vec<u8>; 4] = [
                vec![tag],
                vec![tag, 1, 0, 0, 0, 0],
                vec![tag, 1, 4, 0, 0, 0, 0xde, 0xad, 0xbe, 0xef],
                vec![tag, 9, 0xff, 0xff, 0xff, 0xff],
            ];
            for f in frames {
                let mut b = bytes.clone();
                b.extend_from_slice(&f);
                assert_eq!(
                    Epoch::from_canonical_bytes(&b, &x).err(),
                    Some(DecodeError::ReservedPart { tag })
                );
            }
        }
        for byte in 0..=255u8 {
            if RESERVED_PART_TAGS.contains(&byte) {
                continue;
            }
            let mut b = bytes.clone();
            b.extend_from_slice(&[byte, 1, 0, 0, 0, 0]);
            assert_eq!(
                Epoch::from_canonical_bytes(&b, &x).err(),
                Some(DecodeError::TrailingBytes),
                "byte {byte}"
            );
        }
    }
}

// ------------------------------------------------------------------------------------------------
// §8.5 steps 2 and 6 (F3): the representation preconditions, on chunks with negative keys.

/// Chunk A (-1,-1,-1): a Node with bricks a0 and a1. Chunk B (0,-1,-1): a Node with brick b0.
/// Chunk U (1,-1,-1): Uniform material 4, ids 1000..1512. Chunk E (2,-1,-1): Empty.
fn extent() -> Extent {
    Extent::from_chunks(IVec3::new(-1, -1, -1), [4, 1, 1]).unwrap()
}

fn ca() -> ChunkKey {
    ChunkKey::lod0(-1, -1, -1)
}
fn cb() -> ChunkKey {
    ChunkKey::lod0(0, -1, -1)
}
fn cu() -> ChunkKey {
    ChunkKey::lod0(1, -1, -1)
}
fn ce() -> ChunkKey {
    ChunkKey::lod0(2, -1, -1)
}

/// a0 is the chunk's first brick in key order, a1 its last; b0 is B's first brick, the key right
/// after a1 in the order if the order were not per chunk.
fn a0() -> BrickKey {
    BrickKey::lod0(-8, -8, -8)
}
fn a1() -> BrickKey {
    BrickKey::lod0(-1, -1, -1)
}
fn b0() -> BrickKey {
    BrickKey::lod0(0, -8, -8)
}

const NODE: u64 = 2;
const EMPTY: u64 = 0;

fn image() -> Epoch {
    let mut changed =
        vec![(a0(), 1, 1, 0xFF, 1, C::U(2)), (a1(), 2, 1, 0xFF, 1, C::U(2)), (b0(), 3, 1, 0xFF, 1, C::U(2))];
    changed.sort_by_key(|c| c.0);
    Stream {
        from: None,
        to: 0,
        changed,
        entries: vec![(ca(), NODE), (cb(), NODE), (cu(), 1 | 4 << 16 | 1000 << 32), (ce(), EMPTY)],
        ..Stream::default()
    }
    .decode(&extent())
    .unwrap()
}

fn tr(f: impl FnOnce(&mut Stream)) -> Epoch {
    let mut s = Stream { from: Some(0), to: 1, ..Stream::default() };
    f(&mut s);
    s.retired.sort_by_key(|r| r.0);
    s.changed.sort_by_key(|c| c.0);
    s.kept.sort_by_key(|k| k.0);
    s.entries.sort_by_key(|e| e.0);
    s.decode(&extent()).unwrap_or_else(|e| panic!("{e:?}"))
}

/// The mirror's answer to the image, then `y`; when it admits `y`, `merge(image, y)` is the image
/// of the state it reaches (P1, P3).
fn check(y: &Epoch) -> Result<(), MirrorError> {
    let img = image();
    let mut m = Mirror::new(extent());
    m.apply(&img).unwrap();
    m.ack();
    m.apply(y)?;
    let merged = merge(&img, y).expect("P1: an admitted pair merges");
    merged.validate(&extent()).unwrap();
    let mut seq = Mirror::new(extent());
    seq.apply(&merged).unwrap();
    assert!(seq.same_state(&m), "P3");
    Ok(())
}

fn refused(chunk: ChunkKey) -> Result<(), MirrorError> {
    Err(MirrorError::Representation { chunk })
}

/// Step 6, Node: a touched Node chunk keeps at least one brick, whether or not the transition
/// lists its entry; an unlisted Node chunk whose last brick is retired is refused, and the merge
/// reports `Representation` for it (the image would carry a Node entry without a brick).
#[test]
fn a_node_chunk_keeps_a_brick() {
    assert_eq!(check(&tr(|s| s.retired = vec![(a0(), 1)])), Ok(()));
    assert_eq!(check(&tr(|s| s.retired = vec![(a1(), 2)])), Ok(()));
    let both = tr(|s| s.retired = vec![(a0(), 1), (a1(), 2)]);
    assert_eq!(check(&both), refused(ca()));
    assert_eq!(merge(&image(), &both), Err(MergeError::Representation { chunk: ca() }));
    // B's last brick (the key after A's bricks if the range were not per chunk).
    let b = tr(|s| s.retired = vec![(b0(), 3)]);
    assert_eq!(check(&b), refused(cb()));
    assert_eq!(merge(&image(), &b), Err(MergeError::Representation { chunk: cb() }));
    // Listing the chunk as Empty makes it consistent.
    assert_eq!(
        check(&tr(|s| {
            s.retired = vec![(a0(), 1), (a1(), 2)];
            s.entries = vec![(ca(), EMPTY)];
        })),
        Ok(())
    );
    // A listed Node entry without a brick is refused too.
    assert_eq!(
        check(&tr(|s| {
            s.retired = vec![(b0(), 3)];
            s.entries = vec![(cb(), NODE)];
        })),
        refused(cb())
    );
}

/// Step 6, Empty: a touched Empty chunk holds no brick. A born brick in E without E's entry
/// listed as Node is refused (and merge returns `Representation`); with the entry it is admitted.
/// A chunk set to Empty that keeps a brick is refused.
#[test]
fn an_empty_chunk_holds_no_brick() {
    let e0 = BrickKey::lod0(16, -8, -8);
    assert_eq!(ChunkKey::lod0(2, -1, -1), ce());
    let born = tr(|s| s.changed = vec![(e0, 9, 1, 0xFF, 1, C::U(2))]);
    assert_eq!(check(&born), refused(ce()));
    assert_eq!(merge(&image(), &born), Err(MergeError::Representation { chunk: ce() }));
    assert_eq!(
        check(&tr(|s| {
            s.changed = vec![(e0, 9, 1, 0xFF, 1, C::U(2))];
            s.entries = vec![(ce(), NODE)];
        })),
        Ok(())
    );
    let emptied = tr(|s| {
        s.retired = vec![(a0(), 1)];
        s.entries = vec![(ca(), EMPTY)];
    });
    assert_eq!(check(&emptied), refused(ca()));
    assert_eq!(merge(&image(), &emptied), Err(MergeError::Representation { chunk: ca() }));
}

/// Step 6, Uniform: a chunk that stays Uniform has no retired or changed brick; a kept
/// `EXPOSURE` record that agrees with the entry is admitted.
#[test]
fn a_uniform_chunk_rewrites_no_brick() {
    let u5 = cu().brick(5);
    assert_eq!(check(&tr(|s| s.kept = vec![(u5, 1005, 1, 1, None)])), Ok(()));
    let rewritten = tr(|s| s.changed = vec![(u5, 1005, 2, 0x01, 0, C::U(6))]);
    assert_eq!(check(&rewritten), refused(cu()));
    let retired = tr(|s| s.retired = vec![(u5, 1005)]);
    assert_eq!(check(&retired), refused(cu()));
    // V10: the merge answers each refused case with an error or a valid image, never a panic or
    // an invalid image (the retirement merges into the image's Uniform entry, which implies u5).
    assert_eq!(merge(&image(), &rewritten), Err(MergeError::UniformMismatch { key: u5 }));
    merge(&image(), &retired).unwrap().validate(&extent()).unwrap();
}

/// Step 2: a chunk that leaves Uniform lists each of its 512 held bricks as retired, changed or
/// kept with `REPRESENTATION`. Omitting one brick, or listing it with `EXPOSURE` alone, is
/// refused.
#[test]
fn a_chunk_leaving_uniform_lists_every_brick() {
    let conversion = |last: Option<u8>| {
        tr(|s| {
            s.entries = vec![(cu(), NODE)];
            s.changed = vec![(cu().brick(0), 1000, 2, 0x01, 0, C::U(6))];
            for n in 1..511 {
                s.kept.push((cu().brick(n), 1000 + n as u32, 1, 2, Some(4)));
            }
            match last {
                Some(2) => s.kept.push((cu().brick(511), 1511, 1, 2, Some(4))),
                Some(flags) => s.kept.push((cu().brick(511), 1511, 1, flags, None)),
                None => {}
            }
        })
    };
    assert_eq!(check(&conversion(Some(2))), Ok(()));
    assert_eq!(check(&conversion(None)), refused(cu()));
    assert_eq!(check(&conversion(Some(1))), refused(cu()));
    // Emptying: every brick retired is admitted; one left is refused.
    let empty = |n: u32| {
        tr(|s| {
            s.entries = vec![(cu(), EMPTY)];
            s.retired = (0..n as usize).map(|i| (cu().brick(i), 1000 + i as u32)).collect();
        })
    };
    assert_eq!(check(&empty(512)), Ok(()));
    assert_eq!(check(&empty(511)), refused(cu()));
}

/// VR6 of revision 7 and the merge: a transition that gives a brick an id of a still-Uniform
/// chunk's implied block is refused by the mirror (`IdTwice`) and by merge (`Id`), so merge never
/// returns an image that VR6 rejects.
#[test]
fn an_implied_id_reused_by_a_transition() {
    let y = tr(|s| s.changed = vec![(BrickKey::lod0(-4, -4, -4), 1007, 1, 0xFF, 1, C::U(2))]);
    let mut m = Mirror::new(extent());
    m.apply(&image()).unwrap();
    assert_eq!(m.apply(&y), Err(MirrorError::IdTwice));
    assert_eq!(merge(&image(), &y), Err(MergeError::Id));
}
