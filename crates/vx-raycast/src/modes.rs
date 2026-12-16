//! The accelerated modes of ADR 0020 §11 and the [`Tracer`] that runs every mode.
//!
//! | Mode | Hierarchy (every empty region is left with [`crate::skip::skip_box`]) |
//! |---|---|
//! | V | the canonical sequence ([`crate::canonical::trace_v`]) |
//! | T1 | brick DDA: an empty brick (in an Empty chunk or a Node) is skipped as an 8³ box; a mixed brick is walked voxel by voxel |
//! | B | Empty chunk: its chunk-AADF box (the entry's nibbles, ADR 0020 §5); Node: an empty 32³ group (a zero word of `nonempty_brick_mask`), then an empty 8³ brick, then an empty 4³ block (a zero word of the payload's `occ`), then voxels |
//! | C | as B, with the chunk Chebyshev cube ([`ChunkCubes`]) instead of the AADF box |
//! | A | an empty 32³ sector: its sector-AADF box (cap 31); else an empty brick: its brick-AADF box (cap 3) clamped to the sector; a mixed brick: 2³ cells by the cell mask, then voxels ([`SectorAccel`]) |
//!
//! Uniform chunks, full bricks and inline-uniform bricks are hits at the current voxel (every
//! voxel in them is non-empty). Chunk entries of kind 3 are an opaque stop (`None`).
//!
//! Each skip lands exactly on the voxel, `t_entry` and face of mode V at the same event, so all
//! modes return the same hit as mode V; the tests check this on random and adversarial rays.

use crate::canonical::{Steps, Traced, ivec, trace_v};
use crate::ray::{Bounds, CastError, FACE_NONE, PreparedRay, Ray, VoxelHit, canon};
use crate::side::{ChunkCubes, SectorAccel};
use crate::skip::{Advance, Entry, enter, skip_box, step1};
use vx_voxel::n2::n2;
use vx_voxel::node::BRICK_REF_UNIFORM;
use vx_voxel::{BrickPayload, ChunkKey, EntryValue, VoxelGridView};

/// A traversal mode (ADR 0020 §11). Every mode returns exactly mode V's result.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Mode {
    /// The canonical sequence, the reference.
    V,
    /// Brick DDA: empty bricks skipped as 8³ boxes.
    T1,
    /// Masks plus the chunk AADF (the default, ADR 0008).
    B,
    /// Masks plus the chunk Chebyshev cube.
    C,
    /// Report 02's sector AADF (32³, cap 31) and brick AADF (cap 3) plus a cell mask.
    A,
}

impl Mode {
    /// Every mode, V first.
    pub const ALL: [Mode; 5] = [Mode::V, Mode::T1, Mode::B, Mode::C, Mode::A];

    /// A short name ("V", "T1", "B", "C", "A").
    pub fn name(self) -> &'static str {
        match self {
            Mode::V => "V",
            Mode::T1 => "T1",
            Mode::B => "B",
            Mode::C => "C",
            Mode::A => "A",
        }
    }

    /// Whether the mode needs a side structure built by [`Tracer::with_modes`].
    pub fn needs_side_structure(self) -> bool {
        matches!(self, Mode::C | Mode::A)
    }
}

/// What an iteration decided.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Flow {
    Hit,
    Miss,
    /// The ray moved on (out of the current box): continue the enclosing loop.
    Left,
}

/// The traversal state shared by the accelerated modes.
struct Walk<'a> {
    r: &'a PreparedRay,
    b: &'a Bounds,
    v: [i64; 3],
    t: f32,
    face: u8,
    steps: Steps,
}

impl<'a> Walk<'a> {
    /// The first voxel inside the extent with `t_entry <= t_max`, or `None` (a Miss).
    fn start(r: &'a PreparedRay, b: &'a Bounds) -> Option<Walk<'a>> {
        let (v, t, face) = match enter(r, b) {
            Entry::Inside => (r.cell, 0.0, FACE_NONE),
            Entry::Entered(a) => (a.v, a.t, a.face),
            Entry::Miss => return None,
        };
        (t <= r.t_max).then_some(Walk { r, b, v, t, face, steps: Steps::default() })
    }

    fn finish(&self, flow: Flow) -> Traced {
        let hit =
            (flow == Flow::Hit).then(|| VoxelHit { voxel: ivec(self.v), face: self.face, t: canon(self.t) });
        Traced { hit, steps: self.steps }
    }

    /// Takes an advance; a Miss if there is none, if `t_entry > t_max`, or if the new voxel is
    /// outside the extent (boxes lie inside the extent, so the ray then moves away from it).
    fn take(&mut self, a: Option<Advance>) -> Flow {
        let Some(a) = a else { return Flow::Miss };
        self.v = a.v;
        self.t = a.t;
        self.face = a.face;
        if self.t <= self.r.t_max && self.b.contains(self.v) { Flow::Left } else { Flow::Miss }
    }

    /// Skips the empty box `[lo, hi]` (clipped to the extent) that contains the current voxel.
    fn skip(&mut self, lo: [i64; 3], hi: [i64; 3]) -> Flow {
        let lo = [0, 1, 2].map(|a| lo[a].max(self.b.lo[a]));
        let hi = [0, 1, 2].map(|a| hi[a].min(self.b.hi[a]));
        self.take(skip_box(self.r, self.b, self.v, lo, hi))
    }

    /// Skips the aligned `2^shift`-voxel cube that contains the current voxel.
    fn skip_aligned(&mut self, shift: u32) -> Flow {
        let (lo, hi) = aligned(self.v, shift);
        self.skip(lo, hi)
    }

    /// The canonical single step.
    fn step(&mut self) -> Flow {
        let a = step1(self.r, self.v);
        self.take(Some(a))
    }
}

#[inline]
fn aligned(v: [i64; 3], shift: u32) -> ([i64; 3], [i64; 3]) {
    let lo = v.map(|x| (x >> shift) << shift);
    (lo, lo.map(|x| x + (1 << shift) - 1))
}

#[inline]
fn in_box(v: [i64; 3], lo: [i64; 3], hi: [i64; 3]) -> bool {
    (0..3).all(|a| lo[a] <= v[a] && v[a] <= hi[a])
}

#[inline]
fn chunk_key(v: [i64; 3]) -> ChunkKey {
    ChunkKey::lod0((v[0] >> 6) as i32, (v[1] >> 6) as i32, (v[2] >> 6) as i32)
}

/// N2 index of the brick containing `v` inside its chunk.
#[inline]
fn brick_n2(v: [i64; 3]) -> usize {
    n2(((v[0] >> 3) & 7) as usize, ((v[1] >> 3) & 7) as usize, ((v[2] >> 3) & 7) as usize)
}

/// N2 index of voxel `v` inside its brick.
#[inline]
fn voxel_n2(v: [i64; 3]) -> usize {
    n2((v[0] & 7) as usize, (v[1] & 7) as usize, (v[2] & 7) as usize)
}

fn entry_value<V: VoxelGridView + ?Sized>(view: &V, v: [i64; 3]) -> EntryValue {
    view.entry(chunk_key(v)).expect("a voxel inside the extent has a chunk entry").value()
}

/// Voxel by voxel through the box `[lo, hi]` of a payload brick (T1: the brick; B, C: a 4³
/// block; A: a 2³ cell).
fn voxel_loop(w: &mut Walk<'_>, p: &BrickPayload<'_>, lo: [i64; 3], hi: [i64; 3]) -> Flow {
    loop {
        w.steps.inner += 1;
        if !in_box(w.v, lo, hi) {
            return Flow::Left;
        }
        if p.is_occupied(voxel_n2(w.v)) {
            return Flow::Hit;
        }
        let f = w.step();
        if f != Flow::Left {
            return f;
        }
    }
}

/// B and C inside a payload brick: 4³ blocks by the payload's `occ` words, then voxels.
fn block_loop(w: &mut Walk<'_>, p: &BrickPayload<'_>) -> Flow {
    let (blo, bhi) = aligned(w.v, 3);
    let occ = p.occupancy();
    loop {
        w.steps.inner += 1;
        if !in_box(w.v, blo, bhi) {
            return Flow::Left;
        }
        let (lo, hi) = aligned(w.v, 2);
        let f = if occ[voxel_n2(w.v) >> 6] == 0 { w.skip(lo, hi) } else { voxel_loop(w, p, lo, hi) };
        if f != Flow::Left {
            return f;
        }
    }
}

/// A inside a payload brick: 2³ cells by the cell mask, then voxels.
fn cell_loop(w: &mut Walk<'_>, p: &BrickPayload<'_>, cell_mask: u64) -> Flow {
    let (blo, bhi) = aligned(w.v, 3);
    loop {
        w.steps.inner += 1;
        if !in_box(w.v, blo, bhi) {
            return Flow::Left;
        }
        let l = w.v.map(|x| ((x & 7) >> 1) as u32);
        let bit = l[0] + 4 * l[1] + 16 * l[2];
        let (lo, hi) = aligned(w.v, 1);
        let f = if (cell_mask >> bit) & 1 == 0 { w.skip(lo, hi) } else { voxel_loop(w, p, lo, hi) };
        if f != Flow::Left {
            return f;
        }
    }
}

fn trace_t1<V: VoxelGridView + ?Sized>(view: &V, r: &PreparedRay, b: &Bounds) -> Traced {
    let Some(mut w) = Walk::start(r, b) else { return Traced { hit: None, steps: Steps::default() } };
    loop {
        w.steps.outer += 1;
        let flow = match entry_value(view, w.v) {
            EntryValue::Empty(_) => w.skip_aligned(3),
            EntryValue::Uniform { .. } => Flow::Hit,
            EntryValue::NotResident => Flow::Miss,
            EntryValue::Node { node_ref } => {
                let node = view.node(node_ref);
                let bi = brick_n2(w.v);
                if !node.masks.is_nonempty(bi) {
                    w.skip_aligned(3)
                } else {
                    let br = node.brick_ref[node.masks.rank(bi)];
                    if node.masks.is_full(bi) || br & BRICK_REF_UNIFORM != 0 {
                        Flow::Hit
                    } else {
                        let p = view.payload(node_ref, br);
                        let (lo, hi) = aligned(w.v, 3);
                        voxel_loop(&mut w, &p, lo, hi)
                    }
                }
            }
        };
        if flow != Flow::Left {
            return w.finish(flow);
        }
    }
}

/// Modes B (`cubes = None`: the entry's AADF) and C (`cubes = Some`: the Chebyshev cube).
fn trace_masks<V: VoxelGridView + ?Sized>(
    view: &V,
    r: &PreparedRay,
    b: &Bounds,
    cubes: Option<&ChunkCubes>,
) -> Traced {
    let Some(mut w) = Walk::start(r, b) else { return Traced { hit: None, steps: Steps::default() } };
    loop {
        w.steps.outer += 1;
        let flow = match entry_value(view, w.v) {
            EntryValue::Empty(d) => {
                let c = w.v.map(|x| x >> 6);
                let (lo, hi) = match cubes {
                    None => (
                        [c[0] - d[1] as i64, c[1] - d[3] as i64, c[2] - d[5] as i64],
                        [c[0] + d[0] as i64, c[1] + d[2] as i64, c[2] + d[4] as i64],
                    ),
                    Some(cc) => {
                        let rr = cc.radius(c) as i64;
                        (c.map(|x| x - rr), c.map(|x| x + rr))
                    }
                };
                w.skip(lo.map(|x| x * 64), hi.map(|x| x * 64 + 63))
            }
            EntryValue::Uniform { .. } => Flow::Hit,
            EntryValue::NotResident => Flow::Miss,
            EntryValue::Node { node_ref } => {
                let node = view.node(node_ref);
                let bi = brick_n2(w.v);
                if node.masks.nonempty[bi >> 6] == 0 {
                    w.skip_aligned(5)
                } else if !node.masks.is_nonempty(bi) {
                    w.skip_aligned(3)
                } else {
                    let br = node.brick_ref[node.masks.rank(bi)];
                    if node.masks.is_full(bi) || br & BRICK_REF_UNIFORM != 0 {
                        Flow::Hit
                    } else {
                        let p = view.payload(node_ref, br);
                        block_loop(&mut w, &p)
                    }
                }
            }
        };
        if flow != Flow::Left {
            return w.finish(flow);
        }
    }
}

fn trace_a<V: VoxelGridView + ?Sized>(view: &V, r: &PreparedRay, b: &Bounds, sa: &SectorAccel) -> Traced {
    let Some(mut w) = Walk::start(r, b) else { return Traced { hit: None, steps: Steps::default() } };
    loop {
        w.steps.outer += 1;
        let s = sa.sector_of(w.v);
        let flow = if !sa.sector_occupied(s) {
            let d = sa.sector_aadf(s);
            let sabs = w.v.map(|x| x >> 5);
            let lo = [sabs[0] - d[1] as i64, sabs[1] - d[3] as i64, sabs[2] - d[5] as i64];
            let hi = [sabs[0] + d[0] as i64, sabs[1] + d[2] as i64, sabs[2] + d[4] as i64];
            w.skip(lo.map(|x| x * 32), hi.map(|x| x * 32 + 31))
        } else {
            match entry_value(view, w.v) {
                EntryValue::Uniform { .. } => Flow::Hit,
                EntryValue::NotResident => Flow::Miss,
                // Not reachable while the side structure matches the view (an occupied sector lies
                // in a non-Empty chunk); one brick is always a safe empty box.
                EntryValue::Empty(_) => w.skip_aligned(3),
                EntryValue::Node { node_ref } => {
                    let node = view.node(node_ref);
                    let bi = brick_n2(w.v);
                    if !node.masks.is_nonempty(bi) {
                        let babs = w.v.map(|x| x >> 3);
                        let d = sa.brick_aadf(babs);
                        let s0 = w.v.map(|x| (x >> 5) << 2);
                        let lo = [babs[0] - d[1] as i64, babs[1] - d[3] as i64, babs[2] - d[5] as i64];
                        let hi = [babs[0] + d[0] as i64, babs[1] + d[2] as i64, babs[2] + d[4] as i64];
                        let lo = [0, 1, 2].map(|a| lo[a].max(s0[a]));
                        let hi = [0, 1, 2].map(|a| hi[a].min(s0[a] + 3));
                        w.skip(lo.map(|x| x * 8), hi.map(|x| x * 8 + 7))
                    } else {
                        let rank = node.masks.rank(bi);
                        let br = node.brick_ref[rank];
                        if node.masks.is_full(bi) || br & BRICK_REF_UNIFORM != 0 {
                            Flow::Hit
                        } else {
                            let p = view.payload(node_ref, br);
                            let cm = sa.cell_mask(w.v.map(|x| x >> 6), rank);
                            cell_loop(&mut w, &p, cm)
                        }
                    }
                }
            }
        };
        if flow != Flow::Left {
            return w.finish(flow);
        }
    }
}

/// Runs every mode over one read-only view. Modes C and A need side structures, built by
/// [`Tracer::new`] or [`Tracer::with_modes`] from the view as it is at that moment; after an
/// edit the tracer must be rebuilt (M1 rebuilds side structures, it does not maintain them).
pub struct Tracer<'v, V: VoxelGridView + ?Sized> {
    view: &'v V,
    bounds: Bounds,
    cubes: Option<ChunkCubes>,
    sectors: Option<SectorAccel>,
}

impl<V: VoxelGridView + ?Sized> core::fmt::Debug for Tracer<'_, V> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Tracer")
            .field("bounds", &self.bounds)
            .field("mode_c", &self.cubes.is_some())
            .field("mode_a", &self.sectors.is_some())
            .finish_non_exhaustive()
    }
}

impl<'v, V: VoxelGridView + ?Sized> Tracer<'v, V> {
    /// A tracer for every mode (builds the side structures of C and A).
    pub fn new(view: &'v V) -> Self {
        Self::with_modes(view, &Mode::ALL)
    }

    /// A tracer that builds only the side structures the listed modes need. V, T1 and B need
    /// none and are always available.
    pub fn with_modes(view: &'v V, modes: &[Mode]) -> Self {
        let bounds = Bounds::from_extent(&view.extent());
        let cubes = modes.contains(&Mode::C).then(|| ChunkCubes::build(view));
        let sectors = modes.contains(&Mode::A).then(|| SectorAccel::build(view));
        Tracer { view, bounds, cubes, sectors }
    }

    /// Whether `mode` can be cast with this tracer.
    pub fn supports(&self, mode: Mode) -> bool {
        match mode {
            Mode::V | Mode::T1 | Mode::B => true,
            Mode::C => self.cubes.is_some(),
            Mode::A => self.sectors.is_some(),
        }
    }

    /// The view.
    pub fn view(&self) -> &'v V {
        self.view
    }

    /// The extent's bounds.
    pub fn bounds(&self) -> &Bounds {
        &self.bounds
    }

    /// Mode C's side structure, if built.
    pub fn chunk_cubes(&self) -> Option<&ChunkCubes> {
        self.cubes.as_ref()
    }

    /// Mode A's side structures, if built.
    pub fn sector_accel(&self) -> Option<&SectorAccel> {
        self.sectors.as_ref()
    }

    /// Validates and prepares a query (ADR 0020 §11).
    pub fn prepare(&self, ray: &Ray, t_max: f32) -> Result<PreparedRay, CastError> {
        PreparedRay::new(ray, t_max, &self.bounds)
    }

    /// Casts `ray` up to `t_max` in `mode`.
    ///
    /// # Panics
    ///
    /// If `mode` is C or A and the tracer was built without it ([`Tracer::supports`]).
    pub fn cast(&self, mode: Mode, ray: &Ray, t_max: f32) -> Result<Option<VoxelHit>, CastError> {
        self.cast_counted(mode, ray, t_max).map(|t| t.hit)
    }

    /// [`Tracer::cast`] with the step counters.
    pub fn cast_counted(&self, mode: Mode, ray: &Ray, t_max: f32) -> Result<Traced, CastError> {
        let r = self.prepare(ray, t_max)?;
        Ok(self.trace(mode, &r))
    }

    /// Traces an already prepared ray (see [`Tracer::cast`] for the panics).
    pub fn trace(&self, mode: Mode, r: &PreparedRay) -> Traced {
        let b = &self.bounds;
        match mode {
            Mode::V => trace_v(self.view, r, b),
            Mode::T1 => trace_t1(self.view, r, b),
            Mode::B => trace_masks(self.view, r, b, None),
            Mode::C => {
                let cc = self.cubes.as_ref().expect("Tracer built without mode C (Tracer::with_modes)");
                trace_masks(self.view, r, b, Some(cc))
            }
            Mode::A => {
                let sa = self.sectors.as_ref().expect("Tracer built without mode A (Tracer::with_modes)");
                trace_a(self.view, r, b, sa)
            }
        }
    }
}

/// Casts `ray` up to `t_max` in the default mode B (masks plus chunk AADF, ADR 0008), which
/// needs no side structure.
pub fn cast<V: VoxelGridView + ?Sized>(
    view: &V,
    ray: &Ray,
    t_max: f32,
) -> Result<Option<VoxelHit>, CastError> {
    let bounds = Bounds::from_extent(&view.extent());
    let r = PreparedRay::new(ray, t_max, &bounds)?;
    Ok(trace_masks(view, &r, &bounds, None).hit)
}

/// Casts `ray` up to `t_max` in mode V, the reference, with its step counter.
pub fn cast_reference<V: VoxelGridView + ?Sized>(
    view: &V,
    ray: &Ray,
    t_max: f32,
) -> Result<Traced, CastError> {
    let bounds = Bounds::from_extent(&view.extent());
    let r = PreparedRay::new(ray, t_max, &bounds)?;
    Ok(trace_v(view, &r, &bounds))
}
