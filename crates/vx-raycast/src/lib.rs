//! # vx-raycast — the CPU twin of voxel traversal (ADR 0020 §11)
//!
//! Class F (float, traversal) kernel of ADR 0002 §5, written as the specification the GPU kernel
//! (`vx_trace`, M3) must reproduce. It traverses `vx_voxel`'s read-only [`VoxelGridView`]
//! (entries, node masks, payloads resolved through `brick_ref`), at LOD 0 over the M1 extent.
//!
//! | ADR 0020 §11 | module | main items |
//! |---|---|---|
//! | ray, hit, validation, f32 arithmetic | [`ray`] | [`Ray`], [`VoxelHit`], [`FACE_NONE`], [`CastError`], [`PreparedRay`], [`guard`], [`argmin`], [`canon`] |
//! | canonical sequence (mode V) | [`canonical`] | [`canonical::trace_v`], [`Steps`], [`Traced`] |
//! | skips and entry | [`skip`] | [`skip::advance_to`], [`skip::count_before`], [`skip::skip_box`], [`skip::enter`] |
//! | modes T1, B, C, A | [`modes`], [`side`] | [`Mode`], [`Tracer`], [`cast`], [`ChunkCubes`], [`SectorAccel`] |
//! | guarded f64 oracle | [`mod@oracle`] | [`oracle::oracle`], [`OracleOutcome`] |
//! | adversarial and view rays | [`rays`] | [`adversarial_rays`], [`ADVERSARIAL_T_MAX`], [`PinholeCamera`] |
//! | comparisons | [`compare`] | [`compare_modes`], [`compare_oracle`], [`ModeReport`], [`OracleReport`] |
//!
//! Every mode returns exactly mode V's result (voxel, face, and the bits of `t` after `canon`).
//! No `mul_add`, no reassociation, no step caps, no epsilons in the f32 path. Side structures
//! (C, A) are built deterministically from the view and, in M1, rebuilt rather than kept up to
//! date. The crate contains no `unsafe` code.
//!
//! ```
//! use vx_core::{IVec3, Vec3};
//! use vx_raycast::{FACE_NONE, Ray, VoxelHit, cast};
//! use vx_voxel::{Extent, VoxelWorld};
//!
//! let extent = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
//! // One solid voxel at (10, 5, 5).
//! let world = VoxelWorld::build(extent, &|p: IVec3| u16::from(p == IVec3::new(10, 5, 5))).unwrap();
//! let ray = Ray::new(IVec3::new(2, 5, 5), Vec3::splat(0.5), Vec3::X);
//! let hit = cast(&world, &ray, f32::INFINITY).unwrap();
//! assert_eq!(hit, Some(VoxelHit { voxel: IVec3::new(10, 5, 5), face: 0, t: 7.5 }));
//! # let _ = FACE_NONE;
//! ```

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod canonical;
pub mod compare;
pub mod modes;
pub mod oracle;
pub mod ray;
pub mod rays;
pub mod side;
pub mod skip;

pub use canonical::{Occupancy, Steps, Traced, occupancy};
pub use compare::{
    MAX_EXAMPLES, Mismatch, ModeReport, ModeStats, OracleMismatch, OracleReport, StepStats, compare_modes,
    compare_modes_with, compare_oracle, compare_oracle_with,
};
pub use modes::{Mode, Tracer, cast, cast_reference};
pub use oracle::{ORACLE_EPS, OracleOutcome, oracle};
pub use ray::{
    Bounds, CastError, FACE_NONE, FRAC_MAX, GUARD, MAX_CELL_OUTSIDE, PreparedRay, Ray, VoxelHit, argmin,
    canon, guard,
};
pub use rays::{ADVERSARIAL_CLASSES, ADVERSARIAL_T_MAX, PinholeCamera, adversarial_ray, adversarial_rays};
pub use side::{ChunkCubes, SectorAccel};
pub use vx_voxel::VoxelGridView;
