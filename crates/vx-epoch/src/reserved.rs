//! ADR 0021 §3 (revision 7): the ids the M1 freeze reserves for the later parts.
//!
//! These are constants, not parts: M1 code has no field, type or method for a later part
//! (§3 rule 1). What M1 code does with them is the decoder's rule (§10.3): a stream that carries
//! a later part after the voxel part is rejected with [`crate::DecodeError::ReservedPart`], never
//! skipped, because the epoch it would build would lack that part and so would not re-encode to
//! the same stream or digest.
//!
//! The canonical stream's frame for a later part (§10.2 item 5) is frozen with these ids: its
//! tag (`u8`), its layout version (`u8`, from 1), the byte length of its body (`u32`), then the
//! body, whose layout the part's own ADR defines. A part is written only if it carries something;
//! later parts follow the voxel part in ascending tag order; the format number stays 1. An epoch
//! with the voxel part alone is therefore written exactly as in revision 6, whatever parts later
//! milestones add.
//!
//! [`RESERVED_PART_TAGS`] and [`EVENT_KIND_BUILD_FX`] are pinned by `tests/revision7.rs`.

/// Events: audio events (ADR 0016 §1; produced from M4) and `BuildFx` records (ADR 0024 §8.1;
/// from M3b). Merge class: stream. ASCII `A`.
pub const EVENT_PART_TAG: u8 = 0x41;
/// Bodies (§3; M4). Merge class: keyed state with lifetimes, poses later-wins. ASCII `B`.
pub const BODY_PART_TAG: u8 = 0x42;
/// Environment state: `SunState` and `WeatherState` (ADR 0023 §1.1; layout by M4b; §3's
/// weather part). Merge class: later-wins state. ASCII `E`.
pub const ENVIRONMENT_PART_TAG: u8 = 0x45;
/// Field slices (§3; M4 with O12). Merge class: keyed state, later-wins. ASCII `F`.
pub const FIELD_PART_TAG: u8 = 0x46;
/// Attribute-plane deltas: soot, age, wetness, wear and reserved growth (ADR 0023 §7.1; layout
/// by M4). Merge class: keyed state, later-wins. ASCII `P`.
pub const PLANE_PART_TAG: u8 = 0x50;

/// Every reserved later-part tag, in stream order (ascending). The voxel part's tag is
/// [`crate::canonical::VOXEL_PART_TAG`] (0x56), which precedes them all in the stream.
pub const RESERVED_PART_TAGS: [u8; 5] =
    [EVENT_PART_TAG, BODY_PART_TAG, ENVIRONMENT_PART_TAG, FIELD_PART_TAG, PLANE_PART_TAG];

/// The `EventKind` id of `BuildFx` records (ADR 0024 §8.1, freeze item F2), a `u16` in the
/// event part. Ids 0x0001–0x00FF are for ADR 0016 §1's simulation events (assigned by M4's
/// ADR), 0x0100–0x01FF for construction and presentation records; 0 is never a kind. Every
/// event record carries its kind and its payload's version, so a later `BuildFx` payload raises
/// the version, never the id.
pub const EVENT_KIND_BUILD_FX: u16 = 0x0100;
