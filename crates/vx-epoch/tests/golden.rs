//! ADR 0021 Verification V11: the canonical stream and digest of fixed epochs over ADR 0020's
//! two-chunk golden world, compared with bytes written by hand from §10.2 and with pinned
//! XXH64 values. These are **new goldens** of this crate (ADR 0021 pins none); the pinned values
//! were also recomputed with the model's independent Python XXH64
//! (`docs/research/prototypes/proto-adr0021/epoch_model.py`, function `xxh64`).

mod common;

use common::{C, Stream, carve, fill};
use vx_core::IVec3;
use vx_epoch::epoch_read::EpochRead;
use vx_epoch::epoch_reference::Mirror;
use vx_epoch::{EpochProducer, merge};
use vx_voxel::{BrickKey, ChunkKey, EncodedBrick, Extent, MaterialId, VoxelWorld, encode_brick};

/// ADR 0020's golden two-chunk world (`crates/vx-voxel/tests/format.rs`): chunk A (0,0,0)
/// Uniform material 7 (ids 0..512); chunk B (1,0,0) a Node with brick (8,0,0) inline uniform 3
/// (id 512) and brick (9,0,0) mixed: voxels (72,0,0) = 5 and (73,0,0) = 9 (id 513).
fn two_chunk_source(p: IVec3) -> MaterialId {
    if p.x < 64 {
        7
    } else if p.x < 72 && p.y < 8 && p.z < 8 {
        3
    } else if p == IVec3::new(72, 0, 0) {
        5
    } else if p == IVec3::new(73, 0, 0) {
        9
    } else {
        0
    }
}

fn two_chunk_world() -> VoxelWorld {
    let e = Extent::from_chunks(IVec3::ZERO, [2, 1, 1]).unwrap();
    VoxelWorld::build(e, &two_chunk_source).unwrap()
}

/// The mixed brick's payload (ADR 0020 §3): header 0x0000_0102 (2 palette entries, 1-bit
/// indices), occupancy word 0 = 0b11, palette [5, 9], index word 0b10. 76 bytes.
fn mixed_payload() -> Vec<u8> {
    let mut b = Vec::new();
    b.extend_from_slice(&0x0000_0102u32.to_le_bytes());
    b.extend_from_slice(&0x3u64.to_le_bytes());
    b.extend_from_slice(&[0u8; 56]);
    b.extend_from_slice(&5u16.to_le_bytes());
    b.extend_from_slice(&9u16.to_le_bytes());
    b.extend_from_slice(&0x2u32.to_le_bytes());
    assert_eq!(b.len(), 76);
    b
}

/// I(0)'s stream, byte by byte from §10.2.
fn image_bytes_by_hand() -> Vec<u8> {
    let mut b: Vec<u8> = vec![
        0x01, 0x00, // format 1
        0x00, // from: none (an image)
        0, 0, 0, 0, 0, 0, 0, 0,    // to = 0
        0x56, // voxel part
        0, 0, 0, 0, // retired: 0
        2, 0, 0, 0, // changed: 2
        // (8,0,0): lod 0, x 8, y 0, z 0; id 512; generation 1; mask 0xFF; born 1; Uniform(3)
        0, 8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x00, 0x02, 0, 0, 1, 0, 0xFF, 1, 0x01, 3, 0,
        // (9,0,0): id 513; generation 1; mask 0xFF; born 1; payload of 76 bytes
        0, 9, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x02, 0, 0, 1, 0, 0xFF, 1, 0x02, 76, 0, 0, 0,
    ];
    b.extend_from_slice(&mixed_payload());
    b.extend_from_slice(&[
        0, 0, 0, 0, // kept: 0
        2, 0, 0, 0, // entries: 2
        // chunk (0,0,0): Uniform, material 7, base 0 = 1 | 7 << 16
        0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x01, 0x00, 0x07, 0x00, 0, 0, 0, 0,
        // chunk (1,0,0): Node (reference zeroed) = 2
        0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0x02, 0, 0, 0, 0, 0, 0, 0,
    ]);
    b
}

/// Pinned XXH64 (seed 0) of I(0)'s stream. New golden (ADR 0021 V11).
const GOLDEN_IMAGE_DIGEST: u64 = 0x46DD_63C9_3139_08E1;
/// Pinned XXH64 (seed 0) of E(1)'s stream. New golden (ADR 0021 V11).
const GOLDEN_E1_DIGEST: u64 = 0x60E4_7C8D_BC08_F343;

/// V11: I(0) of the golden world equals the hand-written stream; its digest is the seed-0
/// XXH64 of those bytes and equals the pinned value.
#[test]
fn v11_golden_image_stream_and_digest() {
    let w = two_chunk_world();
    let mut p = EpochProducer::unlogged(&w, 0);
    let i0 = p.image(&w);
    let hand = image_bytes_by_hand();
    assert_eq!(hand.len(), 2 + 1 + 8 + 1 + 4 + 4 + 24 + 26 + 76 + 4 + 4 + 2 * 21);
    assert_eq!(i0.canonical_bytes(), hand);
    assert_eq!(i0.digest(), vx_core::xxh64(&hand, 0));
    assert_eq!(i0.digest(), GOLDEN_IMAGE_DIGEST, "pinned digest {:#018x}", i0.digest());
}

/// V11: E(1) after carving the mixed brick (retired, and EXPOSURE for its −x neighbour) and
/// changing one voxel of the Uniform chunk (Uniform → Node: a non-born change plus 511
/// REPRESENTATION records) equals the stream written from §10.2, and its digest is pinned.
#[test]
fn v11_golden_transition_stream_and_digest() {
    let mut w = two_chunk_world();
    let mut p = EpochProducer::unlogged(&w, 0);
    let i0 = p.image(&w);
    let r =
        w.apply(1, &[carve(IVec3::new(72, 0, 0), IVec3::new(80, 8, 8)), fill(IVec3::ZERO, IVec3::ONE, 8)]);
    p.add_apply(&r.delta, &w);
    let e1 = p.finish_tick(1, &w);
    // The full brick (0,0,0): voxel 0 is 8, the rest 7 (ADR 0020 §3: full flag 0x800, 1-bit
    // indices 0x100, 2 palette entries; palette [7, 8]; 512 index bits, only bit 0 set).
    let mut mats = [7 as MaterialId; 512];
    mats[0] = 8;
    let EncodedBrick::Payload(full) = encode_brick(&mats) else { panic!("a payload") };
    let mut want_full = Vec::new();
    want_full.extend_from_slice(&0x0000_0902u32.to_le_bytes());
    want_full.extend_from_slice(&7u16.to_le_bytes());
    want_full.extend_from_slice(&8u16.to_le_bytes());
    want_full.extend_from_slice(&1u32.to_le_bytes());
    want_full.extend_from_slice(&[0u8; 60]);
    assert_eq!(full, want_full);
    // Kept: the 511 other bricks of chunk A (REPRESENTATION, ids n2, generation 1, material 7)
    // and (8,0,0) (EXPOSURE, id 512, generation 1), in Morton order.
    let a = ChunkKey::lod0(0, 0, 0);
    let mut rep: Vec<BrickKey> = (1..512).map(|n| a.brick(n)).collect();
    rep.sort();
    let mut kept: Vec<common::KeptRec> =
        rep.iter().map(|&k| (k, k.n2_in_chunk() as u32, 1, 2, Some(7))).collect();
    kept.push((BrickKey::lod0(8, 0, 0), 512, 1, 1, None));
    let s = Stream {
        from: Some(0),
        to: 1,
        retired: vec![(BrickKey::lod0(9, 0, 0), 513)],
        changed: vec![(BrickKey::lod0(0, 0, 0), 0, 2, 0x01, 0, C::P(want_full))],
        kept,
        entries: vec![(a, 2)],
    };
    let hand = s.bytes();
    assert_eq!(hand.len(), 2 + 9 + 8 + 1 + 4 + 17 + 4 + (21 + 5 + 72) + 4 + 511 * 22 + 20 + 4 + 21);
    assert_eq!(e1.canonical_bytes(), hand);
    assert_eq!(e1.digest(), vx_core::xxh64(&hand, 0));
    assert_eq!(e1.digest(), GOLDEN_E1_DIGEST, "pinned digest {:#018x}", e1.digest());
    // The golden epochs are coherent: I(0) then E(1) is I(1), and the mirror has the world's
    // content hash.
    let i1 = p.image(&w);
    assert_eq!(merge(&i0, &e1).unwrap(), *i1);
    let mut m = Mirror::new(w.extent());
    m.apply(&i0).unwrap();
    m.apply(&e1).unwrap();
    assert_eq!(m.content_hash(), w.content_hash());
}
