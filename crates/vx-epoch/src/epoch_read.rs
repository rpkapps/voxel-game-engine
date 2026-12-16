//! ADR 0021 §10.3–§10.4: the read API. **Every read of an epoch's contents goes through
//! [`EpochRead`].**
//!
//! Ids and generations must not reach simulation code (ADR 0006 §1, ADR 0020 §8), but
//! simulation code holds `Epoch` values to publish them. So this module and its trait are
//! re-exported nowhere (no `pub use`, no glob, no prelude): `use vx_epoch::*` cannot bring the
//! trait into scope, and a crate that calls its methods must name `EpochRead` or `epoch_read`.
//! The source scan in `tests/access_scan.rs` fails if a `.rs` file under `crates/` outside the
//! allow-list (`vx-epoch`, `vx-render`, `vx-light`, `vx-audio-synth`, `vx-audio-prop`,
//! `vx-audio`, `vx-ctl`, `vx-test`, `vxe`) names either, and the compile-fail doctests in the
//! crate documentation catch a re-export that the text checks miss.

use crate::canonical;
use crate::record::{Epoch, VoxelPart};

/// Read access to an epoch's contents (ADR 0021 §10.3, §10.4).
pub trait EpochRead {
    /// The tick of the state the transition starts from; `None` for an image (the empty world).
    fn from(&self) -> Option<u64>;
    /// The tick of the state the transition ends at.
    fn to(&self) -> u64;
    /// The voxel part: `retired`, `changed`, `kept`, `entries` and the payload arena.
    fn voxel(&self) -> &VoxelPart;
    /// The canonical byte stream (§10.2).
    fn canonical_bytes(&self) -> Vec<u8>;
    /// XXH64 (`vx_core::StableHasher`, seed 0) of the canonical stream.
    fn digest(&self) -> u64;
}

impl EpochRead for Epoch {
    #[inline]
    fn from(&self) -> Option<u64> {
        self.from
    }
    #[inline]
    fn to(&self) -> u64 {
        self.to
    }
    #[inline]
    fn voxel(&self) -> &VoxelPart {
        &self.voxel
    }
    fn canonical_bytes(&self) -> Vec<u8> {
        canonical::canonical_bytes(self)
    }
    fn digest(&self) -> u64 {
        canonical::digest(self)
    }
}
