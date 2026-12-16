//! ADR 0020 §8: `EditReport` (simulation-facing, no ids) and `PresentationDelta`
//! (presentation-only and opaque), plus the apply's work meter (§5).
//!
//! A **changed voxel** is one whose material at the end of the apply differs from its material at
//! the start (a net diff).

use crate::id::BrickId;
use crate::key::{BrickKey, ChunkKey, MaterialId};

/// A brick that contains a changed voxel. Bit b of `block_mask` is set iff N2 block b (the
/// 4³ block of voxels 64b..64b+63) contains one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChangedBrick {
    /// The brick (LOD 0).
    pub key: BrickKey,
    /// Changed 4³ blocks.
    pub block_mask: u8,
}

/// The simulation-facing result of an apply (§8). Carries no ids or generations.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct EditReport {
    /// The tick passed to the apply.
    pub tick: u64,
    /// Start materials of changed voxels, per material, sorted by material, zeros omitted,
    /// material 0 excluded.
    pub removed: Vec<(MaterialId, u64)>,
    /// End materials of changed voxels, per material, sorted, zeros omitted, 0 excluded.
    pub added: Vec<(MaterialId, u64)>,
    /// Bricks that contain a changed voxel, Morton-sorted.
    pub changed: Vec<ChangedBrick>,
    /// Bricks non-empty at the end, inside the extent and not in `changed`, that are
    /// face-adjacent to a changed brick which has a voxel that changed occupancy in the face
    /// layer next to them (the conservative rule), Morton-sorted.
    pub exposure_changed: Vec<BrickKey>,
}

/// A changed brick in a [`PresentationDelta`]: key, id, generation after the apply, block mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DeltaChangedBrick {
    /// The brick.
    pub key: BrickKey,
    /// Its id.
    pub id: BrickId,
    /// Its generation after the apply.
    pub generation: u16,
    /// Changed 4³ blocks (as in [`ChangedBrick`]).
    pub block_mask: u8,
}

/// The parts of a [`PresentationDelta`], borrowed. Reachable only through
/// [`PresentationDelta::for_vx_epoch_only`].
#[derive(Clone, Copy, Debug)]
pub struct PresentationDeltaParts<'a> {
    /// Every changed brick that is non-empty at the end, Morton-sorted.
    pub changed: &'a [DeltaChangedBrick],
    /// (key, id) of every brick non-empty at the start and empty at the end (not in `changed`).
    pub retired: &'a [(BrickKey, BrickId)],
    /// (key, id) of every brick empty at the start and non-empty at the end (also in `changed`).
    pub allocated: &'a [(BrickKey, BrickId)],
    /// (key, id) of the report's `exposure_changed` bricks.
    pub exposure_changed: &'a [(BrickKey, BrickId)],
    /// Every chunk whose logical entry differs between start and end: kind changed, or Empty at
    /// both ends with different AADF nibbles. A Node at both ends is never listed.
    pub changed_entries: &'a [ChunkKey],
}

/// The presentation-only result of an apply (§8). Opaque: it has no public fields, and its parts
/// are reachable only through [`PresentationDelta::for_vx_epoch_only`]. Its `Debug` output shows
/// only the apply counter and the list lengths (no keys, ids or generations), so formatting it
/// cannot leak ids either.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct PresentationDelta {
    /// The world's apply counter after the apply (ADR 0021 §5).
    pub(crate) apply_seq: u64,
    pub(crate) changed: Vec<DeltaChangedBrick>,
    pub(crate) retired: Vec<(BrickKey, BrickId)>,
    pub(crate) allocated: Vec<(BrickKey, BrickId)>,
    pub(crate) exposure_changed: Vec<(BrickKey, BrickId)>,
    pub(crate) changed_entries: Vec<ChunkKey>,
}

impl core::fmt::Debug for PresentationDelta {
    /// Lengths only: ids and generations stay behind the `vx-epoch` accessor (§8, ADR 0006 §1).
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("PresentationDelta")
            .field("apply_seq", &self.apply_seq)
            .field("changed", &self.changed.len())
            .field("retired", &self.retired.len())
            .field("allocated", &self.allocated.len())
            .field("exposure_changed", &self.exposure_changed.len())
            .field("changed_entries", &self.changed_entries.len())
            .finish()
    }
}

impl PresentationDelta {
    /// The world's apply counter after this apply (ADR 0021 §5, amending ADR 0020 §8): a built
    /// world has counter 0 and every apply adds 1, including one that changes nothing. The epoch
    /// producer checks it to detect a skipped, reordered or late-reported apply. It is a count of
    /// applies, not an id, so it is not behind the accessor below.
    #[inline]
    pub fn apply_seq(&self) -> u64 {
        self.apply_seq
    }

    /// **For `vx-epoch` only.** Simulation code must never read ids, generations or allocation
    /// order (ADR 0006 §1). Rust visibility cannot restrict a `pub fn` to one crate, so a
    /// source-scan test in `vx-voxel` fails if any `.rs` file under `crates/` outside
    /// `crates/vx-voxel` and `crates/vx-epoch` names this accessor.
    pub fn for_vx_epoch_only(&self) -> PresentationDeltaParts<'_> {
        PresentationDeltaParts {
            changed: &self.changed,
            retired: &self.retired,
            allocated: &self.allocated,
            exposure_changed: &self.exposure_changed,
            changed_entries: &self.changed_entries,
        }
    }
}

/// Deterministic work counters of one apply (§5's AADF meter plus edit counters). `vx-world`
/// (M2) records them through `vx-trace`. They depend only on the world and the ops, never on
/// chunk order or thread count.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct WorkMeter {
    /// Ops in the batch.
    pub ops: u64,
    /// Per-chunk primitive invocations (op × touched chunk).
    pub chunk_ops: u64,
    /// Membership evaluations (voxels whose material could change).
    pub voxels_tested: u64,
    /// Bricks decoded into a scratch.
    pub bricks_materialized: u64,
    /// Bricks re-encoded because they have a net change.
    pub bricks_encoded: u64,
    /// AADF slab emptiness tests.
    pub aadf_slab_tests: u64,
    /// AADF entries recomputed.
    pub aadf_entries_recomputed: u64,
    /// Summed-area-table cells rebuilt or updated.
    pub sat_cells_updated: u64,
}

/// Everything an apply returns.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct ApplyResult {
    /// Simulation-facing report.
    pub report: EditReport,
    /// Presentation-only delta.
    pub delta: PresentationDelta,
    /// Work counters.
    pub meter: WorkMeter,
}
