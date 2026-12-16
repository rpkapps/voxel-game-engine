//! # vx-core — engine foundation
//!
//! Small, dependency-light building blocks shared by every other engine crate:
//!
//! | module | contents |
//! |---|---|
//! | [`dmath`] | deterministic `sin`, `cos`, `tan`, `atan`, `atan2`, `asin`, `acos`, `exp`, `exp2`, `ln`, `log2`, `pow`, `sqrt` for `f32` and `f64` |
//! | [`fixed`] | fixed-point [`Fx32`] (Q16.16) and [`Fx64`] (Q32.32) with round-half-to-even `*` and `/` |
//! | [`rng`] | counter-based RNG [`rng64`] (Philox4x32-10) and the [`Rng`] convenience struct |
//! | [`hash`] | [`xxh64`], [`StableHasher`] (platform-stable), [`FxHasher`], [`FxHashMap`], [`FxHashSet`] |
//! | [`handle`], [`pool`] | generational [`Handle`], slot map [`Pool`] (lowest-free-index reuse), bump [`Arena`] |
//! | [`bits`] | dynamic [`BitSet`], 8³-brick [`Bits512`], 4³-brick [`Bits64`] with rank/select |
//! | [`morton`] | 2D and 3D Morton (Z-order) encode/decode |
//!
//! The crate also re-exports [`glam`] (as `vx_core::glam`) and its most common types. glam's own
//! transcendental functions (`Vec3::length` is fine: it only uses `sqrt`; `Quat::from_axis_angle`
//! is **not**: it calls `f32::sin_cos`) must not be used on simulation paths; use [`dmath`].
//!
//! The crate contains no `unsafe` code (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod bits;
pub mod dmath;
pub mod fixed;
pub mod handle;
pub mod hash;
pub mod morton;
pub mod pool;
pub mod rng;

pub use glam;
pub use glam::{I64Vec3, IVec3, Mat3, Mat4, Quat, UVec3, Vec2, Vec3, Vec4};

pub use bits::{BitSet, Bits64, Bits512};
pub use fixed::{Fx32, Fx64};
pub use handle::Handle;
pub use hash::{FxBuildHasher, FxHashMap, FxHashSet, FxHasher, StableHasher, xxh64};
pub use pool::{Arena, ArenaIndex, Pool};
pub use rng::{Rng, rng64};
