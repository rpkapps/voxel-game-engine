//! Clipmap rings (ADR 0020 §12, ADR 0007 §1). **Presentation only**: rings follow the view (the
//! camera), never the focus-point list, and no simulation code may read them.
//!
//! - Ring k is the cube `[c_k − R, c_k + R]^3` of LOD-k chunk coordinates, with
//!   `R = D + h + 1` ([`RingGeometry`]); R is the same at every k.
//! - `c_k` follows the view: it moves to the view's LOD-k chunk when the Chebyshev distance
//!   between them exceeds `h`. Centres update coarse to fine within one update. Every point
//!   within `d_{k+1}` of the view then lies in ring k.
//! - Rings nest (ring k + 1's region covers ring k's) iff `R ≥ 2h`, which [`LodPolicy::validate`]
//!   enforces.
//! - Toroidal slot = `rem_euclid(chunk, 2R + 1)` per axis ([`ClipmapRings::slot`]).
//! - Entering and leaving sets are O(Δ) slabs: at most 3 disjoint boxes each per level
//!   ([`LevelDelta`]).
//! - No chunk is requested before its parent: [`RingUpdate::requests`] lists entering chunks
//!   coarse to fine, and [`RingUpdate::releases`] lists leaving chunks fine to coarse; applying
//!   releases then requests keeps every resident LOD-k chunk's parent resident at every step
//!   (given nesting).
//!
//! The view is passed as the LOD-0 voxel that contains the camera (`IVec3`, as a ray's `cell`,
//! ADR 0020 §11). Its LOD-k chunk is `view >> (6 + k)` (arithmetic shift = floor division,
//! ADR 0020 §1). All ring arithmetic is integer.

use crate::morton::ChunkCoord;
use crate::policy::{CHUNK_SHIFT, LodPolicy, LodPolicyError, MAX_LEVELS, MAX_RING_RADIUS, RingGeometry};
use vx_core::{IVec3, UVec3};

/// An inclusive box of chunk coordinates at one LOD: `min ≤ c ≤ max` per axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChunkBox {
    /// Inclusive lower corner.
    pub min: IVec3,
    /// Inclusive upper corner.
    pub max: IVec3,
}

impl ChunkBox {
    /// A box from inclusive corners.
    pub const fn new(min: IVec3, max: IVec3) -> Self {
        Self { min, max }
    }

    /// The cube `[centre − radius, centre + radius]^3`.
    ///
    /// # Panics
    ///
    /// If a bound leaves `i32` (never for a ring of this crate: `|c| ≤ 2^25`, `R ≤ 2^20`).
    pub fn cube(centre: IVec3, radius: u32) -> Self {
        let r = i32::try_from(radius).expect("radius fits in i32");
        let lo = |v: i32| v.checked_sub(r).expect("ring bound overflows i32");
        let hi = |v: i32| v.checked_add(r).expect("ring bound overflows i32");
        Self {
            min: IVec3::new(lo(centre.x), lo(centre.y), lo(centre.z)),
            max: IVec3::new(hi(centre.x), hi(centre.y), hi(centre.z)),
        }
    }

    /// Whether the box holds no chunk (`min > max` on some axis).
    pub fn is_empty(&self) -> bool {
        self.min.x > self.max.x || self.min.y > self.max.y || self.min.z > self.max.z
    }

    /// The number of chunks in the box (0 if empty). Saturates at `u64::MAX`, which only a box
    /// of more than 2^64 chunks reaches (this crate never builds one).
    pub fn count(&self) -> u64 {
        if self.is_empty() {
            return 0;
        }
        let len = |lo: i32, hi: i32| (i64::from(hi) - i64::from(lo) + 1) as u64;
        len(self.min.x, self.max.x)
            .saturating_mul(len(self.min.y, self.max.y))
            .saturating_mul(len(self.min.z, self.max.z))
    }

    /// Whether `c` lies in the box.
    pub fn contains(&self, c: IVec3) -> bool {
        self.min.x <= c.x
            && c.x <= self.max.x
            && self.min.y <= c.y
            && c.y <= self.max.y
            && self.min.z <= c.z
            && c.z <= self.max.z
    }

    /// Whether every chunk of `other` lies in `self` (true for an empty `other`).
    pub fn contains_box(&self, other: &ChunkBox) -> bool {
        other.is_empty() || (self.contains(other.min) && self.contains(other.max))
    }

    /// Whether the boxes share a chunk.
    pub fn intersects(&self, other: &ChunkBox) -> bool {
        !self.is_empty()
            && !other.is_empty()
            && self.min.x <= other.max.x
            && other.min.x <= self.max.x
            && self.min.y <= other.max.y
            && other.min.y <= self.max.y
            && self.min.z <= other.max.z
            && other.min.z <= self.max.z
    }

    /// Iterates the box's chunks, x fastest, then y, then z.
    pub fn iter(&self) -> ChunkBoxIter {
        ChunkBoxIter { b: *self, next: if self.is_empty() { None } else { Some(self.min) } }
    }
}

/// Iterator over a [`ChunkBox`] (x fastest, then y, then z).
#[derive(Clone, Debug)]
pub struct ChunkBoxIter {
    b: ChunkBox,
    next: Option<IVec3>,
}

impl Iterator for ChunkBoxIter {
    type Item = IVec3;

    fn next(&mut self) -> Option<IVec3> {
        let cur = self.next?;
        let b = &self.b;
        self.next = if cur.x < b.max.x {
            Some(IVec3::new(cur.x + 1, cur.y, cur.z))
        } else if cur.y < b.max.y {
            Some(IVec3::new(b.min.x, cur.y + 1, cur.z))
        } else if cur.z < b.max.z {
            Some(IVec3::new(b.min.x, b.min.y, cur.z + 1))
        } else {
            None
        };
        Some(cur)
    }
}

/// `b \ a` as disjoint boxes: slabs peeled off `b` axis by axis (x, then y, then z), at most two
/// per axis; at most one per axis when `a` and `b` have equal extents (rings), so at most 3.
/// O(1) boxes for any Δ; the chunks they hold are exactly the set difference.
fn box_difference(b: ChunkBox, a: ChunkBox) -> Vec<ChunkBox> {
    if b.is_empty() {
        return Vec::new();
    }
    if !b.intersects(&a) {
        return vec![b];
    }
    let mut out = Vec::new();
    let mut core = b;
    for axis in 0..3 {
        if core.min[axis] < a.min[axis] {
            let mut slab = core;
            slab.max[axis] = a.min[axis] - 1;
            out.push(slab);
            core.min[axis] = a.min[axis];
        }
        if core.max[axis] > a.max[axis] {
            let mut slab = core;
            slab.min[axis] = a.max[axis] + 1;
            out.push(slab);
            core.max[axis] = a.max[axis];
        }
    }
    out
}

/// The view's LOD-k chunk: `view_voxel >> (6 + lod)` per axis (floor division, ADR 0020 §1).
///
/// # Panics
///
/// If `lod > 15`.
pub fn view_chunk(view_voxel: IVec3, lod: u8) -> IVec3 {
    assert!(lod < MAX_LEVELS, "lod {lod} > 15");
    let s = CHUNK_SHIFT + u32::from(lod);
    IVec3::new(view_voxel.x >> s, view_voxel.y >> s, view_voxel.z >> s)
}

/// Chebyshev distance `max_a |a − b|`, exact in `i64`.
fn chebyshev(a: IVec3, b: IVec3) -> u64 {
    let d = |p: i32, q: i32| (i64::from(p) - i64::from(q)).unsigned_abs();
    d(a.x, b.x).max(d(a.y, b.y)).max(d(a.z, b.z))
}

/// What one ring did in one update: its centre moved, and these chunks enter and leave.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LevelDelta {
    lod: u8,
    old_centre: IVec3,
    new_centre: IVec3,
    entering: Vec<ChunkBox>,
    leaving: Vec<ChunkBox>,
}

impl LevelDelta {
    /// The ring's LOD.
    pub const fn lod(&self) -> u8 {
        self.lod
    }

    /// The centre before the update.
    pub const fn old_centre(&self) -> IVec3 {
        self.old_centre
    }

    /// The centre after the update.
    pub const fn new_centre(&self) -> IVec3 {
        self.new_centre
    }

    /// New ring minus old ring, as at most 3 disjoint boxes.
    pub fn entering(&self) -> &[ChunkBox] {
        &self.entering
    }

    /// Old ring minus new ring, as at most 3 disjoint boxes.
    pub fn leaving(&self) -> &[ChunkBox] {
        &self.leaving
    }

    /// Number of entering chunks.
    pub fn entering_count(&self) -> u64 {
        self.entering.iter().map(ChunkBox::count).sum()
    }

    /// Number of leaving chunks.
    pub fn leaving_count(&self) -> u64 {
        self.leaving.iter().map(ChunkBox::count).sum()
    }
}

/// The result of one [`ClipmapRings::update`]: one [`LevelDelta`] per ring whose centre moved,
/// ordered **coarse to fine** (the order the centres were updated in).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RingUpdate {
    levels: Vec<LevelDelta>,
}

impl RingUpdate {
    /// The per-level deltas, coarse to fine. From [`ClipmapRings::update`], rings whose centre did
    /// not move are absent; from [`ClipmapRings::full_load`], every ring is listed (with
    /// `old_centre == new_centre` and the whole ring entering).
    pub fn levels(&self) -> &[LevelDelta] {
        &self.levels
    }

    /// Whether no level is listed (for [`ClipmapRings::update`]: no centre moved).
    pub fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }

    /// Entering chunks in **request order**: coarse to fine, then slab by slab, each slab x
    /// fastest. A parent is never requested after its child.
    pub fn requests(&self) -> impl Iterator<Item = ChunkCoord> + '_ {
        self.levels.iter().flat_map(|l| {
            l.entering.iter().flat_map(move |b| b.iter().map(move |c| ChunkCoord::new(l.lod, c)))
        })
    }

    /// Leaving chunks in **release order**: fine to coarse, then slab by slab. A parent is never
    /// released before its child.
    pub fn releases(&self) -> impl Iterator<Item = ChunkCoord> + '_ {
        self.levels.iter().rev().flat_map(|l| {
            l.leaving.iter().flat_map(move |b| b.iter().map(move |c| ChunkCoord::new(l.lod, c)))
        })
    }
}

/// The clipmap rings of one view: one centre per LOD `0..levels` and a shared [`RingGeometry`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipmapRings {
    geometry: RingGeometry,
    centres: Vec<IVec3>,
}

impl ClipmapRings {
    /// Rings for `levels` LODs (`1..=16`) centred on the view's chunks, after validating `policy`
    /// (which rejects `Annular` and enforces nesting, `h ≤ D + 1`).
    pub fn new(policy: &LodPolicy, levels: u8, view_voxel: IVec3) -> Result<Self, LodPolicyError> {
        let geometry = policy.validate()?;
        Self::with_geometry(geometry, levels, view_voxel)
    }

    /// Rings from an arbitrary geometry, without the nesting check: the nesting tests run the
    /// centre update with a hysteresis validation rejects. Crate-internal.
    pub(crate) fn with_geometry(
        geometry: RingGeometry,
        levels: u8,
        view_voxel: IVec3,
    ) -> Result<Self, LodPolicyError> {
        if levels == 0 || levels > MAX_LEVELS {
            return Err(LodPolicyError::InvalidLevels { levels });
        }
        debug_assert!(geometry.radius_chunks() <= MAX_RING_RADIUS);
        let centres = (0..levels).map(|k| view_chunk(view_voxel, k)).collect();
        Ok(Self { geometry, centres })
    }

    /// The shared ring geometry.
    pub const fn geometry(&self) -> RingGeometry {
        self.geometry
    }

    /// Number of rings (LODs `0..levels`).
    pub fn levels(&self) -> u8 {
        self.centres.len() as u8
    }

    /// `R`, the ring radius in chunks (equal at every LOD).
    pub const fn radius(&self) -> u32 {
        self.geometry.radius_chunks()
    }

    /// Centre `c_k` of ring `lod`, in LOD-`lod` chunk coordinates.
    ///
    /// # Panics
    ///
    /// If `lod >= levels`.
    pub fn centre(&self, lod: u8) -> IVec3 {
        self.centres[usize::from(lod)]
    }

    /// Ring `lod` as a box: `[c_k − R, c_k + R]^3`. Panics if `lod >= levels`.
    pub fn ring(&self, lod: u8) -> ChunkBox {
        ChunkBox::cube(self.centre(lod), self.radius())
    }

    /// Whether LOD-`lod` chunk `chunk` lies in ring `lod`. Panics if `lod >= levels`.
    pub fn contains(&self, lod: u8, chunk: IVec3) -> bool {
        chebyshev(chunk, self.centre(lod)) <= u64::from(self.radius())
    }

    /// The toroidal slot of a chunk: `rem_euclid(chunk, 2R + 1)` per axis. Within one ring every
    /// chunk has a distinct slot.
    pub fn slot(&self, chunk: IVec3) -> UVec3 {
        let n = self.geometry.side_chunks() as i32;
        UVec3::new(chunk.x.rem_euclid(n) as u32, chunk.y.rem_euclid(n) as u32, chunk.z.rem_euclid(n) as u32)
    }

    /// The finest LOD whose ring contains LOD-0 voxel `p` (where a ray starting at `p` starts,
    /// ADR 0007 §1), or `None` if no ring does.
    pub fn finest_lod_containing(&self, p_voxel: IVec3) -> Option<u8> {
        (0..self.levels()).find(|&k| self.contains(k, view_chunk(p_voxel, k)))
    }

    /// Whether ring k + 1's region covers ring k for every k (in LOD-k chunks, ring k + 1 covers
    /// `[2(c_{k+1} − R), 2(c_{k+1} + R) + 1]`). Always true for a validated policy.
    pub fn rings_nest(&self) -> bool {
        (0..self.levels().saturating_sub(1)).all(|k| self.ring_nests_in_parent(k))
    }

    /// Whether ring `lod`'s chunks all have their parents in ring `lod + 1`.
    ///
    /// # Panics
    ///
    /// If `lod + 1 >= levels`.
    pub fn ring_nests_in_parent(&self, lod: u8) -> bool {
        let child = self.ring(lod);
        let parent = self.ring(lod + 1);
        let ok = |c_lo: i32, c_hi: i32, p_lo: i32, p_hi: i32| {
            2 * i64::from(p_lo) <= i64::from(c_lo) && i64::from(c_hi) <= 2 * i64::from(p_hi) + 1
        };
        ok(child.min.x, child.max.x, parent.min.x, parent.max.x)
            && ok(child.min.y, child.max.y, parent.min.y, parent.max.y)
            && ok(child.min.z, child.max.z, parent.min.z, parent.max.z)
    }

    /// Moves the centres for a new view position, coarse to fine: `c_k` moves to the view's
    /// LOD-k chunk iff their Chebyshev distance exceeds `h`. Returns the O(Δ) deltas.
    pub fn update(&mut self, view_voxel: IVec3) -> RingUpdate {
        let h = u64::from(self.geometry.hysteresis_chunks());
        let r = self.radius();
        let mut levels = Vec::new();
        for lod in (0..self.levels()).rev() {
            let v = view_chunk(view_voxel, lod);
            let c = self.centres[usize::from(lod)];
            if chebyshev(c, v) > h {
                self.centres[usize::from(lod)] = v;
                let old_ring = ChunkBox::cube(c, r);
                let new_ring = ChunkBox::cube(v, r);
                levels.push(LevelDelta {
                    lod,
                    old_centre: c,
                    new_centre: v,
                    entering: box_difference(new_ring, old_ring),
                    leaving: box_difference(old_ring, new_ring),
                });
            }
        }
        RingUpdate { levels }
    }

    /// Every ring as entering, coarse to fine (a cold start): one box per level, no leaving.
    pub fn full_load(&self) -> RingUpdate {
        let levels = (0..self.levels())
            .rev()
            .map(|lod| LevelDelta {
                lod,
                old_centre: self.centre(lod),
                new_centre: self.centre(lod),
                entering: vec![self.ring(lod)],
                leaving: Vec::new(),
            })
            .collect();
        RingUpdate { levels }
    }
}

#[cfg(test)]
mod review_tests;
#[cfg(test)]
mod tests;
