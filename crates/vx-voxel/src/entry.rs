//! ADR 0020 §4: the 8-byte chunk entry (ADR 0019 L15).
//!
//! Bits from the least significant bit up:
//!
//! | bits | meaning |
//! |---|---|
//! | 0–1 | kind: 0 = Empty, 1 = Uniform, 2 = Node, 3 = reserved for "not resident" (M2) |
//! | Empty: 8–31 | six 4-bit AADF distances +x, −x, +y, −y, +z, −z (nibble j at bit 8 + 4j) |
//! | Uniform: 16–31 | the `MaterialId` |
//! | Uniform: 32–63 | `BrickId` base B (the brick at N2 index i has id B + i) |
//! | Node: 32–63 | the node reference (M1 CPU store: index into its node table) |
//!
//! All other bits are reserved and 0. Kind 3 never occurs in M1; [`ChunkEntry::from_bits`]
//! accepts it only as the exact value 3 (all other bits 0) and traversal treats it as an opaque
//! stop.

use crate::id::BrickId;
use crate::key::MaterialId;

/// Face order of the AADF distances: +x, −x, +y, −y, +z, −z.
pub const AADF_FACES: [&str; 6] = ["+x", "-x", "+y", "-y", "+z", "-z"];

/// The kind tag of a chunk entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum EntryKind {
    /// All-empty chunk with six AADF distances.
    Empty = 0,
    /// All-non-empty single-material chunk; written only by the world builder.
    Uniform = 1,
    /// A chunk node (blob).
    Node = 2,
    /// Reserved for "not resident" (M2). Never produced in M1.
    NotResident = 3,
}

/// The decoded value of a chunk entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EntryValue {
    /// An Empty chunk with its AADF distances (+x, −x, +y, −y, +z, −z), each 0..=15.
    Empty([u8; 6]),
    /// A Uniform chunk.
    Uniform {
        /// The chunk's material (non-zero).
        material: MaterialId,
        /// Id of the brick at N2 index 0; the brick at N2 index i has id `base + i`.
        base: BrickId,
    },
    /// A Node chunk.
    Node {
        /// The node reference (store-defined).
        node_ref: u32,
    },
    /// Kind 3, reserved for "not resident" (M2).
    NotResident,
}

/// A chunk's logical entry (ADR 0021 §2, §5): [`EntryValue`] without the node reference, which is
/// store-internal. `vx-epoch` records it and re-exports this type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LogicalEntry {
    /// An Empty chunk with its AADF distances (+x, −x, +y, −y, +z, −z), each 0..=15.
    Empty {
        /// The six AADF distances.
        aadf: [u8; 6],
    },
    /// A Uniform chunk.
    Uniform {
        /// The chunk's material (non-zero).
        material: MaterialId,
        /// Id of the brick at N2 index 0; the brick at N2 index i has id `base + i`.
        base: BrickId,
    },
    /// A Node chunk (the node reference is store-internal and absent).
    Node,
}

impl LogicalEntry {
    /// The logical entry of an entry value: drops `node_ref`, and returns `None` for
    /// [`EntryValue::NotResident`], which no M1 store produces.
    #[inline]
    pub fn from_value(v: EntryValue) -> Option<LogicalEntry> {
        match v {
            EntryValue::Empty(aadf) => Some(LogicalEntry::Empty { aadf }),
            EntryValue::Uniform { material, base } => Some(LogicalEntry::Uniform { material, base }),
            EntryValue::Node { .. } => Some(LogicalEntry::Node),
            EntryValue::NotResident => None,
        }
    }
}

/// Why [`ChunkEntry::from_bits`] rejected a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EntryError {
    /// A reserved bit is set for this kind.
    ReservedBits {
        /// The decoded kind.
        kind: EntryKind,
    },
    /// A Uniform entry with material 0.
    UniformZeroMaterial,
    /// A Uniform entry whose id block `B..B + 512` would contain the invalid id `u32::MAX`.
    UniformBaseOutOfRange,
}

impl core::fmt::Display for EntryError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "invalid chunk entry: {self:?}")
    }
}

impl std::error::Error for EntryError {}

/// Largest valid Uniform base: `B + 511` must stay below the invalid id `u32::MAX`.
pub const MAX_UNIFORM_BASE: u32 = u32::MAX - 512;

/// An 8-byte chunk entry (see the module documentation for the bit layout).
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChunkEntry(u64);

impl core::fmt::Debug for ChunkEntry {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "ChunkEntry({:#018x} = {:?})", self.0, self.value())
    }
}

impl ChunkEntry {
    /// The "not resident" entry (kind 3). Never produced by the M1 store.
    pub const NOT_RESIDENT: ChunkEntry = ChunkEntry(3);

    /// An Empty entry with AADF distances (+x, −x, +y, −y, +z, −z). Panics if one exceeds 15.
    #[inline]
    pub fn empty(dist: [u8; 6]) -> ChunkEntry {
        let mut bits = 0u64;
        for (j, &d) in dist.iter().enumerate() {
            assert!(d <= 15, "AADF distance {d} > 15");
            bits |= (d as u64) << (8 + 4 * j);
        }
        ChunkEntry(bits)
    }

    /// A Uniform entry. Panics if `material == 0` or `base > MAX_UNIFORM_BASE`.
    #[inline]
    pub fn uniform(material: MaterialId, base: BrickId) -> ChunkEntry {
        assert!(material != 0, "uniform chunk with material 0");
        assert!(base.0 <= MAX_UNIFORM_BASE, "uniform id block out of range");
        ChunkEntry(1 | (material as u64) << 16 | (base.0 as u64) << 32)
    }

    /// A Node entry.
    #[inline]
    pub fn node(node_ref: u32) -> ChunkEntry {
        ChunkEntry(2 | (node_ref as u64) << 32)
    }

    /// The raw 64-bit value.
    #[inline]
    pub fn to_bits(self) -> u64 {
        self.0
    }

    /// Validates a raw value: reserved bits 0 for its kind, Uniform material non-zero and id block
    /// in range, kind 3 only as the exact value 3.
    pub fn from_bits(bits: u64) -> Result<ChunkEntry, EntryError> {
        let kind = kind_of(bits);
        let allowed: u64 = match kind {
            EntryKind::Empty => 0x0000_0000_FFFF_FF00,
            EntryKind::Uniform => 0xFFFF_FFFF_FFFF_0000,
            EntryKind::Node => 0xFFFF_FFFF_0000_0000,
            EntryKind::NotResident => 0,
        };
        if bits & !3 & !allowed != 0 {
            return Err(EntryError::ReservedBits { kind });
        }
        if kind == EntryKind::Uniform {
            if (bits >> 16) & 0xFFFF == 0 {
                return Err(EntryError::UniformZeroMaterial);
            }
            if (bits >> 32) as u32 > MAX_UNIFORM_BASE {
                return Err(EntryError::UniformBaseOutOfRange);
            }
        }
        Ok(ChunkEntry(bits))
    }

    /// The kind tag.
    #[inline]
    pub fn kind(self) -> EntryKind {
        kind_of(self.0)
    }

    /// The decoded value.
    #[inline]
    pub fn value(self) -> EntryValue {
        match self.kind() {
            EntryKind::Empty => EntryValue::Empty(self.aadf_unchecked()),
            EntryKind::Uniform => {
                EntryValue::Uniform { material: (self.0 >> 16) as u16, base: BrickId((self.0 >> 32) as u32) }
            }
            EntryKind::Node => EntryValue::Node { node_ref: (self.0 >> 32) as u32 },
            EntryKind::NotResident => EntryValue::NotResident,
        }
    }

    /// The AADF distances of an Empty entry, `None` for other kinds.
    #[inline]
    pub fn aadf(self) -> Option<[u8; 6]> {
        (self.kind() == EntryKind::Empty).then(|| self.aadf_unchecked())
    }

    #[inline]
    fn aadf_unchecked(self) -> [u8; 6] {
        core::array::from_fn(|j| ((self.0 >> (8 + 4 * j)) & 0xF) as u8)
    }

    /// The node reference of a Node entry.
    #[inline]
    pub fn node_ref(self) -> Option<u32> {
        (self.kind() == EntryKind::Node).then_some((self.0 >> 32) as u32)
    }
}

#[inline]
fn kind_of(bits: u64) -> EntryKind {
    match bits & 3 {
        0 => EntryKind::Empty,
        1 => EntryKind::Uniform,
        2 => EntryKind::Node,
        _ => EntryKind::NotResident,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_entries_exhaustive_over_distance_nibbles() {
        // All 16^6 = 16,777,216 combinations of the six nibbles.
        for v in 0u32..(1 << 24) {
            let dist: [u8; 6] = core::array::from_fn(|j| ((v >> (4 * j)) & 0xF) as u8);
            let e = ChunkEntry::empty(dist);
            // Literal layout: nibble j at bit 8 + 4j, nothing else set.
            assert_eq!(e.to_bits(), (v as u64) << 8);
            let back = ChunkEntry::from_bits(e.to_bits()).unwrap();
            assert_eq!(back, e);
            assert_eq!(back.kind(), EntryKind::Empty);
            assert_eq!(back.aadf(), Some(dist));
            assert_eq!(back.value(), EntryValue::Empty(dist));
        }
    }

    #[test]
    fn uniform_and_node_round_trip_and_layout() {
        for &(m, b) in &[(1u16, 0u32), (0xFFFF, MAX_UNIFORM_BASE), (513, 12345)] {
            let e = ChunkEntry::uniform(m, BrickId(b));
            assert_eq!(e.to_bits(), 1 | (m as u64) << 16 | (b as u64) << 32);
            let back = ChunkEntry::from_bits(e.to_bits()).unwrap();
            assert_eq!(back.value(), EntryValue::Uniform { material: m, base: BrickId(b) });
            assert_eq!(back.aadf(), None);
        }
        for &r in &[0u32, 1, 0xDEAD_BEEF, u32::MAX] {
            let e = ChunkEntry::node(r);
            assert_eq!(e.to_bits(), 2 | (r as u64) << 32);
            assert_eq!(ChunkEntry::from_bits(e.to_bits()).unwrap().node_ref(), Some(r));
        }
        assert_eq!(ChunkEntry::from_bits(3).unwrap().value(), EntryValue::NotResident);
    }

    #[test]
    fn reserved_bits_rejected_for_every_kind() {
        let reserved = |kind: u64| -> Vec<u32> {
            (2..64)
                .filter(|&b| match kind {
                    0 => !(8..32).contains(&b),
                    1 => !(16..64).contains(&b),
                    2 => !(32..64).contains(&b),
                    _ => true,
                })
                .collect()
        };
        for kind in 0..4u64 {
            let base_val = match kind {
                1 => 1 | (5u64 << 16),
                k => k,
            };
            assert!(ChunkEntry::from_bits(base_val).is_ok());
            for b in reserved(kind) {
                let err = ChunkEntry::from_bits(base_val | (1u64 << b)).unwrap_err();
                assert!(matches!(err, EntryError::ReservedBits { .. }), "kind {kind} bit {b}");
            }
        }
    }

    #[test]
    fn uniform_material_zero_and_base_range_rejected() {
        assert_eq!(ChunkEntry::from_bits(1 | (7u64 << 32)), Err(EntryError::UniformZeroMaterial));
        let ok = 1 | (5u64 << 16) | ((MAX_UNIFORM_BASE as u64) << 32);
        assert!(ChunkEntry::from_bits(ok).is_ok());
        let bad = 1 | (5u64 << 16) | (((MAX_UNIFORM_BASE + 1) as u64) << 32);
        assert_eq!(ChunkEntry::from_bits(bad), Err(EntryError::UniformBaseOutOfRange));
    }

    /// ADR 0021 §5: `LogicalEntry::from_value` keeps the Empty and Uniform fields, drops the
    /// node reference and maps "not resident" to `None`.
    #[test]
    fn logical_entry_from_value_drops_the_node_reference() {
        let d = [1, 2, 3, 4, 5, 15];
        assert_eq!(LogicalEntry::from_value(EntryValue::Empty(d)), Some(LogicalEntry::Empty { aadf: d }));
        let u = EntryValue::Uniform { material: 9, base: BrickId(512) };
        assert_eq!(
            LogicalEntry::from_value(u),
            Some(LogicalEntry::Uniform { material: 9, base: BrickId(512) })
        );
        for r in [0u32, 7, u32::MAX] {
            let v = ChunkEntry::node(r).value();
            assert_eq!(LogicalEntry::from_value(v), Some(LogicalEntry::Node));
        }
        assert_eq!(LogicalEntry::from_value(ChunkEntry::NOT_RESIDENT.value()), None);
    }

    #[test]
    #[should_panic(expected = "AADF distance 16 > 15")]
    fn empty_entry_rejects_distance_16() {
        let _ = ChunkEntry::empty([0, 0, 16, 0, 0, 0]);
    }
}
