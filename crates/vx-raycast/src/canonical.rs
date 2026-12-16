//! Mode **V**: the canonical sequence of ADR 0020 §11, the reference for every other mode
//! (AGENTS.md rule 3). It is written as plainly as possible: one voxel per iteration, the
//! material read through `vx_voxel::material_via_view`, no skips and no side structures.
//!
//! ```text
//! v = cell, t_entry = 0.0, face = NONE
//! loop:
//!   1. if v is inside the extent and t_entry <= t_max and material(v) != 0: Hit(v, face, canon(t_entry))
//!      Miss as soon as t_entry > t_max, or v is outside on some axis and stepping away from it there
//!   2. a = argmin(cross(X, bound(X, v.x)), cross(Y, bound(Y, v.y)), cross(Z, bound(Z, v.z)))
//!   3. t_entry = cross(a, bound(a, v[a])); v[a] += step[a]; face = 2a + (step[a] < 0)
//! ```
//!
//! Chunk entries of kind 3 ("not resident", never produced in M1) are an opaque stop: the cast
//! ends there with `None` in every mode (see [`crate::Occupancy`]).

use crate::ray::{Bounds, FACE_NONE, PreparedRay, VoxelHit, argmin, canon};
use vx_core::IVec3;
use vx_voxel::{ChunkKey, EntryKind, VoxelGridView, material_via_view};

/// The per-cast step counters (see the crate README for the counting convention).
///
/// * `outer`: iterations of the top-level loop. Mode V: one per voxel visited (inside or
///   outside the extent). Other modes: one per look-up at chunk, sector, 32³-group or brick level
///   that ends in a hit, a skip of an empty box at that level, or a descent into a brick.
/// * `inner`: iterations of the in-brick loops (0 in mode V): one per 4³ block (B, C) or 2³ cell
///   (A) visited, one per voxel tested, and one for the iteration that finds the ray has left
///   the current voxel group (T1: the brick; B, C: the block, then the brick; A: the cell, then
///   the brick), as in the prototypes, whose `inner += 1` precedes the range check.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Steps {
    /// Top-level iterations.
    pub outer: u32,
    /// In-brick iterations.
    pub inner: u32,
}

impl Steps {
    /// `outer + inner`, the prototypes' "steps".
    #[inline]
    pub fn total(&self) -> u64 {
        self.outer as u64 + self.inner as u64
    }
}

/// A cast's result with its step counters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Traced {
    /// The hit, `None` for a Miss.
    pub hit: Option<VoxelHit>,
    /// The step counters.
    pub steps: Steps,
}

/// What a voxel holds for traversal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Occupancy {
    /// Empty (material 0), or outside the extent.
    Empty,
    /// Non-empty: the ray stops with a hit.
    Solid,
    /// In a chunk whose entry has kind 3 ("not resident", ADR 0020 §4). Never produced in M1;
    /// traversal treats it as an opaque stop and returns `None`.
    // STUB: ADR 0020 §4 leaves the result of a "not resident" stop to M2 (vx-world); M1 returns
    // `None` (no hit) in every mode.
    NotResident,
}

/// The occupancy of LOD-0 voxel `p` through the read-only view (`material_via_view` for the
/// material; the entry kind for "not resident").
pub fn occupancy<V: VoxelGridView + ?Sized>(view: &V, p: IVec3) -> Occupancy {
    let Some(entry) = view.entry(ChunkKey::from_voxel(0, p)) else { return Occupancy::Empty };
    if entry.kind() == EntryKind::NotResident {
        return Occupancy::NotResident;
    }
    if material_via_view(view, p) != 0 { Occupancy::Solid } else { Occupancy::Empty }
}

#[inline]
pub(crate) fn ivec(v: [i64; 3]) -> IVec3 {
    IVec3::new(v[0] as i32, v[1] as i32, v[2] as i32)
}

/// Mode V on a prepared ray.
pub fn trace_v<V: VoxelGridView + ?Sized>(view: &V, r: &PreparedRay, bounds: &Bounds) -> Traced {
    let mut v = r.cell;
    let mut t_entry = 0.0f32;
    let mut face = FACE_NONE;
    let mut steps = Steps::default();
    loop {
        steps.outer += 1;
        // Step 1.
        if bounds.contains(v) && t_entry <= r.t_max {
            match occupancy(view, ivec(v)) {
                Occupancy::Solid => {
                    let hit = VoxelHit { voxel: ivec(v), face, t: canon(t_entry) };
                    return Traced { hit: Some(hit), steps };
                }
                Occupancy::NotResident => return Traced { hit: None, steps },
                Occupancy::Empty => {}
            }
        }
        // Miss rules.
        if t_entry > r.t_max || bounds.leaving(r, v) {
            return Traced { hit: None, steps };
        }
        // Steps 2 and 3.
        let c = [r.cross(0, r.bound(0, v[0])), r.cross(1, r.bound(1, v[1])), r.cross(2, r.bound(2, v[2]))];
        let a = argmin(c);
        t_entry = c[a];
        v[a] += r.step[a];
        face = r.face(a);
    }
}
