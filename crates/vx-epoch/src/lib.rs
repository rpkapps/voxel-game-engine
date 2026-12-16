//! # vx-epoch — presentation epochs (ADR 0021)
//!
//! The simulation publishes what it changed as **epochs**: immutable transitions from the state
//! at `from` to the state at `to` that consumers (renderer, lighting, audio) turn into their own
//! state. This crate is ADR 0021's M1 subset (revision 7): the record, merge and reference
//! consumer (stage A), the log without resets, publication, images and the consumer helpers
//! (stage B), and the ids reserved for later parts:
//!
//! | ADR 0021 | module | main items |
//! |---|---|---|
//! | §2 the record | [`record`] | [`Epoch`], [`VoxelPart`], [`Changed`], [`Kept`], [`BrickContent`], [`LogicalEntry`] |
//! | §2 validation | [`validate`] | [`Epoch::validate`], [`Rule`], [`ValidationError`] |
//! | §5 production at T9, §6 rules 2 and 5 publication and images | [`producer`] | [`EpochProducer`] (`new`, `finish_tick`, `flush`, `settle`), [`TickMeter`], [`ProducerStats`] |
//! | §6 the log (no resets in M1) | [`log`] | [`EpochLog`], [`Retention`], [`Lagged`], [`LogStats`], [`Epoch::byte_size`] |
//! | §7 consumers (M1: no audio events) | [`consumer`] | [`AtomicConsumer`], [`StreamConsumer`], [`LossyReader`], [`BinaryCounterFold`], [`consumer::upload_skip_allowed`] |
//! | §8 merge, fold, normalization | [`merge`] (function) | [`merge()`], [`fold`], [`MergeError`] |
//! | §8.5 reference consumer | `epoch_reference` | `Mirror` (re-exported nowhere) |
//! | §10.2–§10.3 stream, digest, decoder | [`canonical`] | [`Epoch::from_canonical_bytes`], [`DecodeError`] |
//! | §10.3–§10.4 read API | `epoch_read` | `EpochRead` (re-exported nowhere) |
//! | §3 ids reserved at the M1 freeze (revision 7) | [`reserved`] | part tags, `EventKind` of `BuildFx` |
//!
//! `vx-epoch` depends on `vx-core` and `vx-voxel` only, contains no `unsafe` code and no floats,
//! and iterates only sorted lists. The log uses `std::sync::Mutex` and atomics only; nothing in
//! it reaches the simulation's state, digests or work meters (§10.1). The crate reads ids,
//! generations and content through `vx_voxel::epoch_view::PresentationView`, which its API names
//! by path; it does not re-export that trait or its module.
//!
//! ## Who may read contents (§10.4)
//!
//! Every read of an epoch's contents goes through `epoch_read::EpochRead`, and the reference
//! consumer lives in `epoch_reference`; both modules are re-exported nowhere, so a glob import
//! cannot bring them into scope. A source scan (`tests/access_scan.rs`) limits the crates that
//! may name them. These doctests catch a re-export that the text checks miss:
//!
//! A glob import does not bring `EpochRead` into scope:
//!
//! ```compile_fail,E0599
//! use vx_epoch::*;
//! fn digest_of(e: &Epoch) -> u64 {
//!     e.digest()
//! }
//! ```
//!
//! The explicit import compiles:
//!
//! ```
//! use vx_epoch::Epoch;
//! use vx_epoch::epoch_read::EpochRead;
//! fn digest_of(e: &Epoch) -> u64 {
//!     e.digest()
//! }
//! ```
//!
//! Glob imports of both crates do not bring `PresentationView` into scope:
//!
//! ```compile_fail,E0599
//! use vx_voxel::*;
//! use vx_epoch::*;
//! fn applies(w: &VoxelWorld) -> u64 {
//!     w.apply_seq()
//! }
//! ```
//!
//! The explicit import compiles:
//!
//! ```
//! use vx_voxel::VoxelWorld;
//! use vx_voxel::epoch_view::PresentationView;
//! fn applies(w: &VoxelWorld) -> u64 {
//!     w.apply_seq()
//! }
//! ```
//!
//! ## Example
//!
//! ```
//! use vx_core::IVec3;
//! use vx_epoch::epoch_read::EpochRead;
//! use vx_epoch::epoch_reference::Mirror;
//! use vx_epoch::{EpochProducer, merge};
//! use vx_voxel::{EditOp, Extent, MatFilter, Shape, VoxelWorld};
//!
//! let extent = Extent::from_chunks(IVec3::ZERO, [2, 1, 1]).unwrap();
//! let mut world = VoxelWorld::new(extent);
//! let mut producer = EpochProducer::unlogged(&world, 0);
//! let i0 = producer.image(&world);
//! let fill = Shape::voxel_box(IVec3::new(1, 2, 3), IVec3::new(9, 9, 9)).unwrap();
//! let r = world.apply(1, &[EditOp::fill(fill, 5, MatFilter::Any).unwrap()]);
//! producer.add_apply(&r.delta, &world);
//! let e1 = producer.finish_tick(1, &world);
//! // An image followed by a tick epoch folds into the next image (P5).
//! let i1 = producer.image(&world);
//! assert_eq!(merge(&i0, &e1).unwrap().canonical_bytes(), i1.canonical_bytes());
//! // The reference consumer presents the world's content.
//! let mut mirror = Mirror::new(extent);
//! mirror.apply(&i0).unwrap();
//! mirror.apply(&e1).unwrap();
//! assert_eq!(mirror.content_hash(), world.content_hash());
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod canonical;
pub mod consumer;
pub mod epoch_read;
pub mod epoch_reference;
pub mod log;
pub mod merge;
pub mod producer;
pub mod record;
pub mod reserved;
pub mod validate;

#[cfg(test)]
mod tests;

pub use canonical::DecodeError;
pub use consumer::{AtomicConsumer, BinaryCounterFold, LossyReader, StreamConsumer, StreamItem};
pub use log::{EpochLog, Lagged, LogLockHold, LogStats, Retention};
pub use merge::{MergeError, fold, merge};
pub use producer::{EpochProducer, ProducerStats, TickMeter};
pub use record::{BrickContent, Changed, EXPOSURE, Epoch, Kept, REPRESENTATION, VoxelPart};
pub use validate::{Rule, ValidationError};
pub use vx_voxel::LogicalEntry;
