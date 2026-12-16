//! B-FMT-1 (M1 form): each optional aid of ADR 0005 §5 on against off: storage bytes, steps per
//! ray and bytes per ray. Instructions per step are M3 (B-ISA).
//!
//! **Walk.** [`walk_b`] re-implements mode B (ADR 0020 §11; `vx_raycast` `trace_masks` with the
//! chunk AADF) from the crate's public skip primitives, with a [`Recorder`] that sees every
//! memory read, and an inner-loop option for the cell-mask aid:
//!
//! * [`Inner::Blocks`]: mode B as shipped (brick → 4³ blocks by `occ` → voxels). The harness
//!   checks hits **and** step counts against `Tracer::trace(Mode::B)` on every ray.
//! * [`Inner::BlocksCells`]: the 4³-cell mask (one `u64` per payload brick, bit
//!   `cx + 4cy + 16cz` set iff the 2³ cell holds a voxel; 02 T4) as an extra level inside each
//!   non-empty 4³ block: block → 2³ cells → voxels.
//! * [`Inner::Cells`]: the cell mask replacing the block level (mode A's in-brick loop):
//!   brick → 2³ cells → voxels.
//!
//! Both cell variants must return mode B's hits (checked on every ray).
//!
//! **Address model** (c-gpu E5's method: distinct 32-byte sectors touched per SIMD32 wave = 8 × 4
//! pixel tile, no reuse between waves; bytes per ray = 32 × Σ distinct sectors / cast rays; hit
//! shading excluded). The pool is the resident M1 store laid out flat: the entry table (8 B per
//! chunk, extent chunk-index order) at address 0, then every node blob in chunk-index order,
//! each starting on a 16-byte boundary. Reads: the entry (8 B); the node's `nonempty` word of
//! the current brick (8 B at blob + 16 + 8w); for a non-empty brick the lower `nonempty` words
//! (rank popcount), the `full` word (blob + 80 + 8w) and `brick_ref[rank]` (4 B at
//! blob + 144 + 4·rank); for a payload brick its 4-byte header, then the `occ` word of each 4³
//! block visited (8 B); in the [`Inner::Cells`] walk, which has no block level, the `occ` word
//! of the 4³ block of each non-empty 2³ cell visited (its voxel tests read it). With an aid, the payload grows by the aid's bytes right after the
//! header (cell mask 8 B, brick summary 4 B) and every later payload and blob moves; the
//! exposed-only variant changes payload lengths only. The base layout is checked against the
//! real blobs (modelled blob length = serialised length, payload offset = 16 × `brick_ref`).
//!
//! **Aids** (ADR 0005 §5): per-brick 4³-cell mask (8 B); coverage byte (1 B, for far LOD: fits
//! the payload header's reserved bits 13–31, so 0 B and an unchanged walk at LOD 0); exposed-only
//! payload compaction (encoder variant, only where the index width is ≥ 4 bits and the result
//! is smaller: 64 B exposed mask + 16 B rank prefixes + indices of the exposed voxels only,
//! c-gpu F1); brick summary for 02 N5 (4 B; far LOD only, unchanged walk at LOD 0).

use crate::aadf::{TILE_H, TILE_W, WaveCost, tile_waves};
use crate::gate2::steps_json;
use crate::record::{num, ratio};
use crate::surface::ChunkSurface;
use crate::views::{sun_dir, sun_origin};
use std::collections::HashMap;
use vx_bench::json::{Json, ObjBuilder};
use vx_jobs::{Chunking, JobSystem};
use vx_raycast::side::cell_mask_of;
use vx_raycast::skip::{Advance, Entry, enter, skip_box, step1};
use vx_raycast::{
    Bounds, FACE_NONE, Mode, PinholeCamera, PreparedRay, Ray, StepStats, Steps, Traced, Tracer, VoxelHit,
    canon,
};
use vx_voxel::brick::WIDTH_BITS;
use vx_voxel::n2::n2;
use vx_voxel::node::BRICK_REF_UNIFORM;
use vx_voxel::{BrickPayload, ChunkKey, EntryValue, VoxelGridView};

/// The in-brick loop of [`walk_b`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Inner {
    /// Mode B: 4³ blocks, then voxels.
    Blocks,
    /// 4³ blocks, then 2³ cells by the cell mask, then voxels.
    BlocksCells,
    /// 2³ cells by the cell mask, then voxels.
    Cells,
}

/// A memory read of the walk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    /// The chunk entry.
    Entry { ci: usize },
    /// Word `w` of the node's `nonempty` (`full = false`) or `full` mask.
    NodeWord { ci: usize, full: bool, w: usize },
    /// `brick_ref[rank]`.
    BrickRef { ci: usize, rank: usize },
    /// The payload header.
    Header { ci: usize, rank: usize, br: u32 },
    /// The cell mask aid.
    CellMask { ci: usize, rank: usize, br: u32 },
    /// The payload's `occ` word `k`.
    Occ { ci: usize, rank: usize, br: u32, k: usize },
}

/// Receives the walk's reads.
pub trait Recorder {
    /// One read.
    fn read(&mut self, a: Access);
}

/// Ignores reads.
pub struct NoRecord;
impl Recorder for NoRecord {
    fn read(&mut self, _: Access) {}
}

/// Chunk-index arithmetic of an extent.
#[derive(Clone, Copy, Debug)]
pub struct Grid {
    min: [i64; 3],
    size: [i64; 3],
}

impl Grid {
    /// From a view's extent.
    pub fn of<V: VoxelGridView + ?Sized>(view: &V) -> Grid {
        let e = view.extent();
        let (m, s) = (e.min_chunk(), e.size_chunks());
        Grid { min: [m.x as i64, m.y as i64, m.z as i64], size: [s[0] as i64, s[1] as i64, s[2] as i64] }
    }
    /// The chunk index of voxel `v` (inside the extent), as `Extent::chunk_at` orders chunks.
    #[inline]
    pub fn ci(&self, v: [i64; 3]) -> usize {
        let c = [0, 1, 2].map(|a| (v[a] >> 6) - self.min[a]);
        (c[0] + self.size[0] * (c[1] + self.size[1] * c[2])) as usize
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Flow {
    Hit,
    Miss,
    Left,
}

struct Walk<'a> {
    r: &'a PreparedRay,
    b: &'a Bounds,
    v: [i64; 3],
    t: f32,
    face: u8,
    steps: Steps,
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
fn voxel_n2(v: [i64; 3]) -> usize {
    n2((v[0] & 7) as usize, (v[1] & 7) as usize, (v[2] & 7) as usize)
}

impl<'a> Walk<'a> {
    fn start(r: &'a PreparedRay, b: &'a Bounds) -> Option<Walk<'a>> {
        let (v, t, face) = match enter(r, b) {
            Entry::Inside => (r.cell, 0.0, FACE_NONE),
            Entry::Entered(a) => (a.v, a.t, a.face),
            Entry::Miss => return None,
        };
        (t <= r.t_max).then_some(Walk { r, b, v, t, face, steps: Steps::default() })
    }
    fn finish(&self, f: Flow) -> Traced {
        let hit = (f == Flow::Hit).then(|| VoxelHit {
            voxel: vx_core::IVec3::new(self.v[0] as i32, self.v[1] as i32, self.v[2] as i32),
            face: self.face,
            t: canon(self.t),
        });
        Traced { hit, steps: self.steps }
    }
    fn take(&mut self, a: Option<Advance>) -> Flow {
        let Some(a) = a else { return Flow::Miss };
        (self.v, self.t, self.face) = (a.v, a.t, a.face);
        if self.t <= self.r.t_max && self.b.contains(self.v) { Flow::Left } else { Flow::Miss }
    }
    fn skip(&mut self, lo: [i64; 3], hi: [i64; 3]) -> Flow {
        let lo = [0, 1, 2].map(|a| lo[a].max(self.b.lo[a]));
        let hi = [0, 1, 2].map(|a| hi[a].min(self.b.hi[a]));
        self.take(skip_box(self.r, self.b, self.v, lo, hi))
    }
    fn skip_aligned(&mut self, shift: u32) -> Flow {
        let (lo, hi) = aligned(self.v, shift);
        self.skip(lo, hi)
    }
    fn step(&mut self) -> Flow {
        let a = step1(self.r, self.v);
        self.take(Some(a))
    }
}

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

/// Where [`cell_loop`] runs: inside a 4³ block whose `occ` word the block loop has read
/// ([`Inner::BlocksCells`]), or over the whole brick ([`Inner::Cells`]), where the voxel tests of
/// a non-empty 2³ cell read the `occ` word of the cell's 4³ block (a 2³ cell lies in one block).
enum CellCtx<'r, R> {
    /// The enclosing block loop read the `occ` word.
    InBlock,
    /// No block loop: a non-empty cell reads its block's `occ` word.
    Brick { rec: &'r mut R, ci: usize, rank: usize, br: u32 },
}

/// 2³ cells inside `[lo, hi]` (a 4³ block or the brick) by the cell mask, then voxels.
fn cell_loop<R: Recorder>(
    w: &mut Walk<'_>,
    p: &BrickPayload<'_>,
    cm: u64,
    lo: [i64; 3],
    hi: [i64; 3],
    ctx: &mut CellCtx<'_, R>,
) -> Flow {
    loop {
        w.steps.inner += 1;
        if !in_box(w.v, lo, hi) {
            return Flow::Left;
        }
        let l = w.v.map(|x| ((x & 7) >> 1) as u32);
        let bit = l[0] + 4 * l[1] + 16 * l[2];
        let (clo, chi) = aligned(w.v, 1);
        let f = if (cm >> bit) & 1 == 0 {
            w.skip(clo, chi)
        } else {
            if let CellCtx::Brick { rec, ci, rank, br } = ctx {
                rec.read(Access::Occ { ci: *ci, rank: *rank, br: *br, k: voxel_n2(w.v) >> 6 });
            }
            voxel_loop(w, p, clo, chi)
        };
        if f != Flow::Left {
            return f;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn block_loop<R: Recorder>(
    w: &mut Walk<'_>,
    p: &BrickPayload<'_>,
    cm: Option<u64>,
    rec: &mut R,
    ci: usize,
    rank: usize,
    br: u32,
) -> Flow {
    let (blo, bhi) = aligned(w.v, 3);
    let occ = p.occupancy();
    loop {
        w.steps.inner += 1;
        if !in_box(w.v, blo, bhi) {
            return Flow::Left;
        }
        let k = voxel_n2(w.v) >> 6;
        rec.read(Access::Occ { ci, rank, br, k });
        let (lo, hi) = aligned(w.v, 2);
        let f = if occ[k] == 0 {
            w.skip(lo, hi)
        } else {
            match cm {
                None => voxel_loop(w, p, lo, hi),
                Some(cm) => cell_loop::<R>(w, p, cm, lo, hi, &mut CellCtx::InBlock),
            }
        };
        if f != Flow::Left {
            return f;
        }
    }
}

/// Mode B with a recorder and an in-brick variant (see the module documentation).
pub fn walk_b<V: VoxelGridView + ?Sized, R: Recorder>(
    view: &V,
    grid: &Grid,
    r: &PreparedRay,
    b: &Bounds,
    inner: Inner,
    rec: &mut R,
) -> Traced {
    let Some(mut w) = Walk::start(r, b) else { return Traced { hit: None, steps: Steps::default() } };
    loop {
        w.steps.outer += 1;
        let ci = grid.ci(w.v);
        rec.read(Access::Entry { ci });
        let key = ChunkKey::lod0((w.v[0] >> 6) as i32, (w.v[1] >> 6) as i32, (w.v[2] >> 6) as i32);
        let flow = match view.entry(key).expect("a voxel inside the extent has an entry").value() {
            EntryValue::Empty(d) => {
                let c = w.v.map(|x| x >> 6);
                let lo = [c[0] - d[1] as i64, c[1] - d[3] as i64, c[2] - d[5] as i64];
                let hi = [c[0] + d[0] as i64, c[1] + d[2] as i64, c[2] + d[4] as i64];
                w.skip(lo.map(|x| x * 64), hi.map(|x| x * 64 + 63))
            }
            EntryValue::Uniform { .. } => Flow::Hit,
            EntryValue::NotResident => Flow::Miss,
            EntryValue::Node { node_ref } => {
                let node = view.node(node_ref);
                let bi = n2(
                    ((w.v[0] >> 3) & 7) as usize,
                    ((w.v[1] >> 3) & 7) as usize,
                    ((w.v[2] >> 3) & 7) as usize,
                );
                let word = bi >> 6;
                rec.read(Access::NodeWord { ci, full: false, w: word });
                if node.masks.nonempty[word] == 0 {
                    w.skip_aligned(5)
                } else if !node.masks.is_nonempty(bi) {
                    w.skip_aligned(3)
                } else {
                    for k in 0..word {
                        rec.read(Access::NodeWord { ci, full: false, w: k });
                    }
                    rec.read(Access::NodeWord { ci, full: true, w: word });
                    let rank = node.masks.rank(bi);
                    rec.read(Access::BrickRef { ci, rank });
                    let br = node.brick_ref[rank];
                    if node.masks.is_full(bi) || br & BRICK_REF_UNIFORM != 0 {
                        Flow::Hit
                    } else {
                        rec.read(Access::Header { ci, rank, br });
                        let p = view.payload(node_ref, br);
                        match inner {
                            Inner::Blocks => block_loop(&mut w, &p, None, rec, ci, rank, br),
                            Inner::BlocksCells => {
                                rec.read(Access::CellMask { ci, rank, br });
                                let cm = cell_mask_of(&p.occupancy());
                                block_loop(&mut w, &p, Some(cm), rec, ci, rank, br)
                            }
                            Inner::Cells => {
                                rec.read(Access::CellMask { ci, rank, br });
                                let cm = cell_mask_of(&p.occupancy());
                                let (lo, hi) = aligned(w.v, 3);
                                cell_loop(&mut w, &p, cm, lo, hi, &mut CellCtx::Brick { rec, ci, rank, br })
                            }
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

/// A payload layout variant.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    /// ADR 0020 as shipped.
    Base,
    /// + 8 B cell mask after the header.
    CellMask,
    /// + 4 B brick summary after the header.
    Summary,
    /// Exposed-only compaction where it applies.
    Exposed,
    /// ADR 0020 §3's 8-byte `occ` alignment candidate: 4 B of padding after the header, so `occ`
    /// starts at payload + 8 and no `occ` word straddles a 32-byte sector. At LOD 0 this is
    /// byte-for-byte the [`Layout::Summary`] layout with the summary unused.
    OccAligned8,
    /// c-gpu L3's node-mask interleaving: payloads as [`Layout::Base`]; `nonempty` word `w` at
    /// blob + 16 + 16w and `full` word `w` at blob + 24 + 16w (the same 128 B).
    MasksInterleaved,
}

#[inline]
const fn round16(n: u64) -> u64 {
    (n + 15) & !15
}

/// The exposed-only compacted length of a payload with `exposed` surface voxels, if the encoder
/// would choose it (index width ≥ 4 bits and smaller than the payload).
pub fn exposed_len(p: &BrickPayload<'_>, exposed: u64) -> Option<u64> {
    let w = WIDTH_BITS[p.width_code() as usize] as u64;
    if w < 4 {
        return None;
    }
    let len = p.bytes().len() as u64;
    let idx = |n: u64| 4 * (n * w).div_ceil(32);
    let c = len - idx(p.count() as u64) + 64 + 16 + idx(exposed);
    (c < len).then_some(c)
}

/// The length of payload `p` (exposed count `e`) under `layout`.
pub fn payload_len(layout: Layout, p: &BrickPayload<'_>, e: u64) -> u64 {
    let len = p.bytes().len() as u64;
    match layout {
        Layout::Base => len,
        Layout::CellMask => len + 8,
        Layout::Summary | Layout::OccAligned8 => len + 4,
        Layout::Exposed => exposed_len(p, e).unwrap_or(len),
        Layout::MasksInterleaved => len,
    }
}

/// Offsets of the node's payloads (per rank; 0 for inline uniform bricks) inside its modelled
/// blob, and the modelled blob length.
pub fn node_layout<V: VoxelGridView + ?Sized>(
    view: &V,
    node_ref: u32,
    exposed: Option<&[u16]>,
    layout: Layout,
) -> (Vec<u32>, u64) {
    let node = view.node(node_ref);
    let pn = node.brick_ref.len() as u64;
    let mut off = round16(144 + 8 * pn);
    let mut v = Vec::with_capacity(node.brick_ref.len());
    for (rank, &br) in node.brick_ref.iter().enumerate() {
        if br & BRICK_REF_UNIFORM != 0 {
            v.push(0);
            continue;
        }
        v.push(off as u32);
        let e = exposed.map_or(0, |x| x[rank] as u64);
        off += round16(payload_len(layout, &view.payload(node_ref, br), e));
    }
    (v, off)
}

/// The modelled pool of one layout: blob base address per chunk index.
pub struct Pool {
    layout: Layout,
    base: Vec<u64>,
    /// Total bytes of the pool.
    pub bytes: u64,
}

fn node_ref_of<V: VoxelGridView + ?Sized>(view: &V, ci: usize) -> Option<u32> {
    match view.entry(view.extent().chunk_at(ci))?.value() {
        EntryValue::Node { node_ref } => Some(node_ref),
        _ => None,
    }
}

impl Pool {
    /// Lays out every blob of `view` under `layout`.
    pub fn new<V: VoxelGridView + ?Sized>(view: &V, surf: &[Option<ChunkSurface>], layout: Layout) -> Pool {
        let n = view.extent().chunk_count();
        let mut addr = round16(8 * n as u64);
        let mut base = vec![u64::MAX; n];
        for (ci, b) in base.iter_mut().enumerate() {
            if let Some(r) = node_ref_of(view, ci) {
                *b = addr;
                let ex = surf[ci].as_ref().and_then(|s| s.exposed_per_rank.as_deref());
                addr += node_layout(view, r, ex, layout).1;
            }
        }
        Pool { layout, base, bytes: addr }
    }
}

/// Records the distinct 32-byte sectors of a wave under a pool.
pub struct SectorRec<'p, 'v, V: VoxelGridView + ?Sized> {
    view: &'v V,
    pool: &'p Pool,
    surf: &'p [Option<ChunkSurface>],
    cache: HashMap<usize, Vec<u32>>,
    /// Sector ids touched (with repeats).
    pub sectors: Vec<u64>,
    /// Reads recorded.
    pub loads: u64,
}

impl<'p, 'v, V: VoxelGridView + ?Sized> SectorRec<'p, 'v, V> {
    /// A recorder over `pool`.
    pub fn new(view: &'v V, pool: &'p Pool, surf: &'p [Option<ChunkSurface>]) -> Self {
        SectorRec { view, pool, surf, cache: HashMap::new(), sectors: Vec::new(), loads: 0 }
    }

    fn touch(&mut self, addr: u64, len: u64) {
        self.loads += 1;
        for s in addr / 32..=(addr + len - 1) / 32 {
            self.sectors.push(s);
        }
    }

    fn payload_addr(&mut self, ci: usize, rank: usize, br: u32) -> u64 {
        let base = self.pool.base[ci];
        if matches!(self.pool.layout, Layout::Base | Layout::MasksInterleaved) {
            return base + 16 * br as u64;
        }
        let (view, surf, layout) = (self.view, self.surf, self.pool.layout);
        let offs = self.cache.entry(ci).or_insert_with(|| {
            let r = node_ref_of(view, ci).expect("a node");
            let ex = surf[ci].as_ref().and_then(|s| s.exposed_per_rank.as_deref());
            node_layout(view, r, ex, layout).0
        });
        base + offs[rank] as u64
    }

    /// Distinct sectors recorded since the last call, then clears.
    pub fn take_distinct(&mut self) -> u64 {
        self.sectors.sort_unstable();
        self.sectors.dedup();
        let n = self.sectors.len() as u64;
        self.sectors.clear();
        n
    }
}

impl<V: VoxelGridView + ?Sized> Recorder for SectorRec<'_, '_, V> {
    fn read(&mut self, a: Access) {
        let occ_off = match self.pool.layout {
            Layout::CellMask => 12,
            Layout::Summary | Layout::OccAligned8 => 8,
            Layout::Base | Layout::Exposed | Layout::MasksInterleaved => 4,
        };
        match a {
            Access::Entry { ci } => self.touch(8 * ci as u64, 8),
            Access::NodeWord { ci, full, w } => {
                let off = if self.pool.layout == Layout::MasksInterleaved {
                    16 + 16 * w as u64 + if full { 8 } else { 0 }
                } else {
                    16 + if full { 64 } else { 0 } + 8 * w as u64
                };
                self.touch(self.pool.base[ci] + off, 8)
            }
            Access::BrickRef { ci, rank } => self.touch(self.pool.base[ci] + 144 + 4 * rank as u64, 4),
            Access::Header { ci, rank, br } => {
                let p = self.payload_addr(ci, rank, br);
                self.touch(p, 4)
            }
            Access::CellMask { ci, rank, br } => {
                let p = self.payload_addr(ci, rank, br);
                self.touch(p + 4, 8)
            }
            Access::Occ { ci, rank, br, k } => {
                let p = self.payload_addr(ci, rank, br);
                self.touch(p + occ_off + 8 * k as u64, 8)
            }
        }
    }
}

/// One aid configuration: a layout and a walk.
#[derive(Clone, Copy, Debug)]
pub struct Config {
    /// Name.
    pub name: &'static str,
    /// Layout.
    pub layout: Layout,
    /// Walk.
    pub inner: Inner,
}

/// The configurations measured (the coverage byte is the base configuration: 0 B in the header's
/// reserved bits and not read at LOD 0). `brick_summary_n5` and `occ_aligned_8` have the same
/// LOD 0 layout and walk: the summary's LOD 0 deltas are its 4 B and the `occ` alignment they
/// cause, which `occ_aligned_8` gets without a summary.
pub const CONFIGS: [Config; 7] = [
    Config { name: "off", layout: Layout::Base, inner: Inner::Blocks },
    Config { name: "cell_mask_in_blocks", layout: Layout::CellMask, inner: Inner::BlocksCells },
    Config { name: "cell_mask_replacing_blocks", layout: Layout::CellMask, inner: Inner::Cells },
    Config { name: "exposed_only_compaction", layout: Layout::Exposed, inner: Inner::Blocks },
    Config { name: "brick_summary_n5", layout: Layout::Summary, inner: Inner::Blocks },
    Config { name: "occ_aligned_8", layout: Layout::OccAligned8, inner: Inner::Blocks },
    Config { name: "node_masks_interleaved", layout: Layout::MasksInterleaved, inner: Inner::Blocks },
];

/// What each configuration's LOD 0 measurement means (JSON `meaning`).
fn meaning(name: &str) -> &'static str {
    match name {
        "off" => "ADR 0020 as shipped: mode B (brick -> 4^3 blocks by occ -> voxels); occ at payload + 4",
        "cell_mask_in_blocks" => {
            "ADR 0005 §5 aid: 8 B 4^3-cell mask after the header (occ at + 12), extra 2^3-cell level inside each non-empty 4^3 block"
        }
        "cell_mask_replacing_blocks" => {
            "ADR 0005 §5 aid: 8 B 4^3-cell mask after the header (occ at + 12), 2^3 cells replace the 4^3-block level"
        }
        "exposed_only_compaction" => {
            "ADR 0005 §5 aid (c-gpu F1): encoder variant, only where the index width is >= 4 bits and smaller; LOD 0 walk unchanged"
        }
        "brick_summary_n5" => {
            "ADR 0005 §5 aid for 02 N5 (far LOD only): 4 B after the header, walk unchanged at LOD 0; its LOD 0 deltas are the 4 B and the 8-byte occ alignment they cause (identical to occ_aligned_8), not a summary effect"
        }
        "occ_aligned_8" => {
            "ADR 0020 §3 candidate: 4 B pad after the header so occ starts at payload + 8 (no occ word straddles a 32-byte sector); same bytes as brick_summary_n5"
        }
        "node_masks_interleaved" => {
            "c-gpu L3 candidate: nonempty word w and full word w adjacent (blob + 16 + 16w, + 8); payloads and bytes as off"
        }
        _ => "",
    }
}

/// Storage deltas of the aids over the whole world.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Storage {
    /// Payload bricks.
    pub payload_bricks: u64,
    /// Σ payload lengths.
    pub payload_bytes: u64,
    /// Exposed-only compaction: bricks where it applies, raw byte delta (negative = saving).
    pub exposed_bricks: u64,
    /// Exposed-only compaction raw delta.
    pub exposed_delta: i64,
    /// Pool bytes per layout (Base, CellMask, Summary, Exposed), entry table and padding
    /// included.
    pub pool_bytes: [u64; 4],
}

/// Storage of every layout.
pub fn storage<V: VoxelGridView + ?Sized>(view: &V, surf: &[Option<ChunkSurface>]) -> Storage {
    let mut s = Storage::default();
    let n = view.extent().chunk_count();
    for (ci, sc) in surf.iter().enumerate().take(n) {
        let Some(r) = node_ref_of(view, ci) else { continue };
        let node = view.node(r);
        let ex = sc.as_ref().and_then(|s| s.exposed_per_rank.as_deref());
        for (rank, &br) in node.brick_ref.iter().enumerate() {
            if br & BRICK_REF_UNIFORM != 0 {
                continue;
            }
            let p = view.payload(r, br);
            s.payload_bricks += 1;
            s.payload_bytes += p.bytes().len() as u64;
            if let Some(c) = exposed_len(&p, ex.map_or(0, |x| x[rank] as u64)) {
                s.exposed_bricks += 1;
                s.exposed_delta += c as i64 - p.bytes().len() as i64;
            }
        }
    }
    for (i, l) in [Layout::Base, Layout::CellMask, Layout::Summary, Layout::Exposed].into_iter().enumerate() {
        s.pool_bytes[i] = Pool::new(view, surf, l).bytes;
    }
    s
}

/// Per-configuration totals over a set of rays.
#[derive(Clone, Debug, Default)]
pub struct ConfigTotals {
    /// Steps per primary lane.
    pub primary_steps: Vec<u32>,
    /// Steps per sun lane (0 idle).
    pub sun_steps: Vec<u32>,
    /// Σ distinct sectors over primary waves.
    pub primary_sectors: u64,
    /// Σ distinct sectors over sun waves.
    pub sun_sectors: u64,
    /// Reads over primary rays.
    pub primary_loads: u64,
    /// Reads over sun rays.
    pub sun_loads: u64,
    /// Rays (primary and sun) whose hit differs from the base walk.
    pub hit_mismatches: u64,
    /// Lane-step totals (primary, sun).
    pub waves: [WaveCost; 2],
}

/// Results of B-FMT-1 over views.
pub struct FmtResult {
    /// Per configuration ([`CONFIGS`] order).
    pub configs: Vec<ConfigTotals>,
    /// Primary rays (lanes).
    pub primary_rays: u64,
    /// Sun rays cast.
    pub sun_rays: u64,
    /// Rays (primary and sun) on which the base walk differs from `Tracer` mode B (hit or steps).
    pub b_mismatches: u64,
    /// Rays (primary and sun) compared with `Tracer` mode B.
    pub b_checked: u64,
    /// Nodes whose modelled base layout differs from the real blob.
    pub layout_mismatches: u64,
}

#[derive(Clone, Default)]
struct PerConfig {
    primary: Vec<u32>,
    sun: Vec<u32>,
    primary_sectors: u64,
    sun_sectors: u64,
    primary_loads: u64,
    sun_loads: u64,
    mism: u64,
}

struct TileOut {
    per: Vec<PerConfig>,
    sun_cast: u64,
    b_mism: u64,
    b_checked: u64,
}

/// Runs every configuration over one camera image and its sun rays and adds the results to
/// `acc`, per-lane steps in tile order (8 × 4 tiles, row-major tiles, row-major pixels inside).
pub fn measure_view<V: VoxelGridView + Sync + ?Sized>(
    tracer: &Tracer<'_, V>,
    jobs: &JobSystem,
    pools: &[Pool],
    surf: &[Option<ChunkSurface>],
    cam: &PinholeCamera,
    acc: &mut FmtResult,
) {
    let view = tracer.view();
    let grid = Grid::of(view);
    let bounds = *tracer.bounds();
    let (w, h) = (cam.width as usize, cam.height as usize);
    let rays = cam.rays();
    let sun = sun_dir();
    let (tw, th) = (w.div_ceil(TILE_W), h.div_ceil(TILE_H));
    let rows = jobs.map_indices(th, Chunking::Len(1), |ty| {
        let mut recs: Vec<SectorRec<'_, '_, V>> =
            pools.iter().map(|p| SectorRec::new(view, p, surf)).collect();
        let mut out =
            TileOut { per: vec![PerConfig::default(); CONFIGS.len()], sun_cast: 0, b_mism: 0, b_checked: 0 };
        for tx in 0..tw {
            let lanes: Vec<usize> = (ty * TILE_H..((ty + 1) * TILE_H).min(h))
                .flat_map(|y| (tx * TILE_W..((tx + 1) * TILE_W).min(w)).map(move |x| y * w + x))
                .collect();
            // Primary rays, base walk first (its hits give the sun rays).
            let mut sun_rays: Vec<Option<PreparedRay>> = Vec::with_capacity(lanes.len());
            let mut base_hits: Vec<Option<VoxelHit>> = Vec::with_capacity(lanes.len());
            let mut sun_hits: Vec<Option<VoxelHit>> = Vec::with_capacity(lanes.len());
            for &i in &lanes {
                let Ok(p) = tracer.prepare(&rays[i], f32::INFINITY) else {
                    sun_rays.push(None);
                    base_hits.push(None);
                    sun_hits.push(None);
                    continue;
                };
                let t = walk_b(view, &grid, &p, &bounds, Inner::Blocks, &mut NoRecord);
                let b = tracer.trace(Mode::B, &p);
                out.b_mism += u64::from(b.hit != t.hit || b.steps != t.steps);
                out.b_checked += 1;
                base_hits.push(t.hit);
                let s = t.hit.and_then(|hit| {
                    tracer.prepare(&Ray::from_point(sun_origin(&rays[i], hit.t), sun), f32::INFINITY).ok()
                });
                out.sun_cast += u64::from(s.is_some());
                // The sun rays are checked like the primary rays: base walk = mode B (hit and
                // steps), and every configuration's hit = the base walk's.
                let sh = s.as_ref().and_then(|sp| {
                    let t = walk_b(view, &grid, sp, &bounds, Inner::Blocks, &mut NoRecord);
                    let b = tracer.trace(Mode::B, sp);
                    out.b_mism += u64::from(b.hit != t.hit || b.steps != t.steps);
                    out.b_checked += 1;
                    t.hit
                });
                sun_hits.push(sh);
                sun_rays.push(s);
            }
            for (k, cfg) in CONFIGS.iter().enumerate() {
                let rec = &mut recs[k];
                let o = &mut out.per[k];
                let l0 = rec.loads;
                for (j, &i) in lanes.iter().enumerate() {
                    match tracer.prepare(&rays[i], f32::INFINITY) {
                        Ok(p) => {
                            let t = walk_b(view, &grid, &p, &bounds, cfg.inner, rec);
                            o.mism += u64::from(t.hit != base_hits[j]);
                            o.primary.push(u32::try_from(t.steps.total()).unwrap_or(u32::MAX));
                        }
                        Err(_) => o.primary.push(0),
                    }
                }
                o.primary_sectors += rec.take_distinct();
                o.primary_loads += rec.loads - l0;
                let l1 = rec.loads;
                for (j, s) in sun_rays.iter().enumerate() {
                    match s {
                        Some(sp) => {
                            let t = walk_b(view, &grid, sp, &bounds, cfg.inner, rec);
                            o.mism += u64::from(t.hit != sun_hits[j]);
                            o.sun.push(u32::try_from(t.steps.total()).unwrap_or(u32::MAX));
                        }
                        None => o.sun.push(0),
                    }
                }
                o.sun_sectors += rec.take_distinct();
                o.sun_loads += rec.loads - l1;
            }
        }
        out
    });
    for r in rows {
        acc.sun_rays += r.sun_cast;
        acc.b_mismatches += r.b_mism;
        acc.b_checked += r.b_checked;
        for (k, p) in r.per.into_iter().enumerate() {
            let c = &mut acc.configs[k];
            c.primary_steps.extend_from_slice(&p.primary);
            c.sun_steps.extend_from_slice(&p.sun);
            c.primary_sectors += p.primary_sectors;
            c.sun_sectors += p.sun_sectors;
            c.primary_loads += p.primary_loads;
            c.sun_loads += p.sun_loads;
            c.hit_mismatches += p.mism;
        }
    }
    acc.primary_rays += (w * h) as u64;
    // Waves: the lanes are already in tile order; tile_waves over a (32·tiles) × 1 image with
    // tiles laid out consecutively is the consecutive grouping when every tile is full.
    for c in acc.configs.iter_mut() {
        let n = c.primary_steps.len();
        let new_p = &c.primary_steps[n - w * h..];
        let new_s = &c.sun_steps[n - w * h..];
        if w % TILE_W == 0 && h % TILE_H == 0 {
            c.waves[0].add(crate::aadf::consecutive_waves(new_p));
            c.waves[1].add(crate::aadf::consecutive_waves(new_s));
        } else {
            // Partial tiles: regroup into the image and use tile_waves.
            c.waves[0].add(regroup(new_p, w, h));
            c.waves[1].add(regroup(new_s, w, h));
        }
    }
}

/// Tile-order lanes back to a row-major image, then [`tile_waves`].
fn regroup(lanes: &[u32], w: usize, h: usize) -> WaveCost {
    let mut img = vec![0u32; w * h];
    let mut k = 0;
    for ty in 0..h.div_ceil(TILE_H) {
        for tx in 0..w.div_ceil(TILE_W) {
            for y in ty * TILE_H..((ty + 1) * TILE_H).min(h) {
                for x in tx * TILE_W..((tx + 1) * TILE_W).min(w) {
                    img[y * w + x] = lanes[k];
                    k += 1;
                }
            }
        }
    }
    tile_waves(&img, w, h)
}

/// Checks the modelled base layout against every real blob; returns the mismatching nodes.
pub fn check_base_layout<V: VoxelGridView + ?Sized>(view: &V, blob_len: impl Fn(usize) -> u64) -> u64 {
    let mut bad = 0;
    for ci in 0..view.extent().chunk_count() {
        let Some(r) = node_ref_of(view, ci) else { continue };
        let (offs, len) = node_layout(view, r, None, Layout::Base);
        let node = view.node(r);
        let ok = len == blob_len(ci)
            && node
                .brick_ref
                .iter()
                .zip(&offs)
                .all(|(&br, &o)| br & BRICK_REF_UNIFORM != 0 || o as u64 == 16 * br as u64);
        bad += u64::from(!ok);
    }
    bad
}

impl FmtResult {
    /// Empty totals.
    pub fn empty() -> FmtResult {
        FmtResult {
            configs: vec![ConfigTotals::default(); CONFIGS.len()],
            primary_rays: 0,
            sun_rays: 0,
            b_mismatches: 0,
            b_checked: 0,
            layout_mismatches: 0,
        }
    }

    /// JSON with the storage deltas.
    pub fn to_json(&self, st: &Storage) -> Json {
        let base = &self.configs[0];
        let per_ray = |sectors: u64, rays: u64| ratio(32.0 * sectors as f64, rays as f64);
        let pool = |l: Layout| match l {
            Layout::Base | Layout::MasksInterleaved => st.pool_bytes[0],
            Layout::CellMask => st.pool_bytes[1],
            Layout::Summary | Layout::OccAligned8 => st.pool_bytes[2],
            Layout::Exposed => st.pool_bytes[3],
        };
        let configs = CONFIGS
            .iter()
            .zip(&self.configs)
            .map(|(cfg, c)| {
                let sp = StepStats::of(&c.primary_steps);
                let ss = StepStats::of(&c.sun_steps);
                ObjBuilder::new()
                    .put("config", Json::str(cfg.name))
                    .put("meaning", Json::str(meaning(cfg.name)))
                    .put("layout", Json::str(format!("{:?}", cfg.layout)))
                    .put("walk", Json::str(format!("{:?}", cfg.inner)))
                    .put("pool_bytes", Json::u64(pool(cfg.layout)))
                    .put(
                        "pool_bytes_delta_vs_off",
                        Json::i64(pool(cfg.layout) as i64 - st.pool_bytes[0] as i64),
                    )
                    .put("primary_steps", steps_json(&sp))
                    .put(
                        "primary_steps_mean_delta_vs_off",
                        num(sp.mean - StepStats::of(&base.primary_steps).mean),
                    )
                    .put("primary_waves", c.waves[0].to_json())
                    .put("primary_bytes_per_ray", per_ray(c.primary_sectors, self.primary_rays))
                    .put("primary_loads_per_ray", ratio(c.primary_loads as f64, self.primary_rays as f64))
                    .put("sun_steps_all_lanes", steps_json(&ss))
                    .put("sun_waves", c.waves[1].to_json())
                    .put("sun_bytes_per_cast_ray", per_ray(c.sun_sectors, self.sun_rays))
                    .put("sun_loads_per_cast_ray", ratio(c.sun_loads as f64, self.sun_rays as f64))
                    .put("hit_mismatches_vs_off_primary_and_sun", Json::u64(c.hit_mismatches))
                    .build()
            })
            .collect();
        ObjBuilder::new()
            .put("primary_rays", Json::u64(self.primary_rays))
            .put("sun_rays_cast", Json::u64(self.sun_rays))
            .put("base_walk_vs_tracer_mode_b_rays_checked_primary_and_sun", Json::u64(self.b_checked))
            .put("base_walk_vs_tracer_mode_b_mismatches_primary_and_sun", Json::u64(self.b_mismatches))
            .put("base_layout_vs_real_blob_mismatching_nodes", Json::u64(self.layout_mismatches))
            .put(
                "storage",
                ObjBuilder::new()
                    .put("payload_bricks", Json::u64(st.payload_bricks))
                    .put("payload_bytes", Json::u64(st.payload_bytes))
                    .put("cell_mask_raw_bytes", Json::u64(8 * st.payload_bricks))
                    .put("brick_summary_raw_bytes", Json::u64(4 * st.payload_bricks))
                    .put(
                        "coverage_byte_bytes",
                        Json::str("0 (payload header reserved bits 13-31 hold it; a separate byte would be 1 B per payload brick before padding)"),
                    )
                    .put("exposed_only_bricks_where_chosen", Json::u64(st.exposed_bricks))
                    .put("exposed_only_raw_delta_bytes", Json::i64(st.exposed_delta))
                    .put(
                        "pool_bytes",
                        ObjBuilder::new()
                            .put("base", Json::u64(st.pool_bytes[0]))
                            .put("cell_mask", Json::u64(st.pool_bytes[1]))
                            .put("brick_summary", Json::u64(st.pool_bytes[2]))
                            .put("exposed_only", Json::u64(st.pool_bytes[3]))
                            .build(),
                    )
                    .build(),
            )
            .put("configs", Json::Arr(configs))
            .build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use vx_core::IVec3;
    use vx_voxel::{Extent, MaterialId, VoxelWorld};

    #[test]
    fn grid_index_matches_the_extent_order() {
        let w = crate::worlds::tiny_world();
        let g = Grid::of(&w);
        let e = w.extent();
        for ci in 0..e.chunk_count() {
            let k = e.chunk_at(ci);
            assert_eq!(g.ci([k.x as i64 * 64 + 5, k.y as i64 * 64 + 63, k.z as i64 * 64]), ci);
        }
    }

    #[test]
    fn the_base_walk_is_mode_b_and_the_cell_walks_return_its_hits() {
        let world = crate::worlds::tiny_world();
        let tracer = Tracer::new(&world);
        let g = Grid::of(&world);
        let b = *tracer.bounds();
        let views = crate::views::box_views(&world, 59.0);
        let mut rays = Vec::new();
        for v in &views {
            let mut c = v.aadf_camera();
            (c.width, c.height) = (40, 24);
            rays.extend(c.rays());
        }
        rays.extend(vx_raycast::adversarial_rays(&world.extent(), 11, 100));
        let mut cells_fewer = 0;
        for ray in &rays {
            for t_max in [f32::INFINITY, 9.5] {
                let Ok(p) = tracer.prepare(ray, t_max) else { continue };
                let mine = walk_b(&world, &g, &p, &b, Inner::Blocks, &mut NoRecord);
                let theirs = tracer.trace(Mode::B, &p);
                assert_eq!(mine, theirs, "{ray:?}");
                for inner in [Inner::BlocksCells, Inner::Cells] {
                    let c = walk_b(&world, &g, &p, &b, inner, &mut NoRecord);
                    assert_eq!(c.hit, theirs.hit, "{inner:?} {ray:?}");
                    cells_fewer += u64::from(c.steps.total() < theirs.steps.total());
                }
            }
        }
        assert!(cells_fewer > 0, "the cell mask must save steps on some ray");
    }

    /// A voxel test reads the `occ` word of its 4³ block: every walk that hits a voxel of a
    /// payload brick has recorded that word, in each in-brick variant (the cell walk without a
    /// block level once recorded none: its bytes per ray missed every `occ` read).
    #[test]
    fn a_voxel_test_reads_its_occ_word() {
        struct Log(Vec<Access>);
        impl Recorder for Log {
            fn read(&mut self, a: Access) {
                self.0.push(a);
            }
        }
        let world = crate::worlds::tiny_world();
        let tracer = Tracer::with_modes(&world, &[Mode::V, Mode::B]);
        let g = Grid::of(&world);
        let b = *tracer.bounds();
        let mut rays = Vec::new();
        for v in crate::views::box_views(&world, 59.0) {
            let mut c = v.aadf_camera();
            (c.width, c.height) = (40, 24);
            rays.extend(c.rays());
        }
        let mut checked = [0u64; 3];
        for ray in &rays {
            let Ok(p) = tracer.prepare(ray, f32::INFINITY) else { continue };
            for (i, inner) in [Inner::Blocks, Inner::BlocksCells, Inner::Cells].into_iter().enumerate() {
                let mut log = Log(Vec::new());
                let Some(hit) = walk_b(&world, &g, &p, &b, inner, &mut log).hit else { continue };
                let v = [hit.voxel.x as i64, hit.voxel.y as i64, hit.voxel.z as i64];
                let key = ChunkKey::lod0(hit.voxel.x >> 6, hit.voxel.y >> 6, hit.voxel.z >> 6);
                let Some(EntryValue::Node { node_ref }) = world.entry(key).map(|e| e.value()) else {
                    continue;
                };
                let node = world.node(node_ref);
                let bi =
                    n2(((v[0] >> 3) & 7) as usize, ((v[1] >> 3) & 7) as usize, ((v[2] >> 3) & 7) as usize);
                let rank = node.masks.rank(bi);
                let br = node.brick_ref[rank];
                if node.masks.is_full(bi) || br & BRICK_REF_UNIFORM != 0 {
                    continue;
                }
                let want = Access::Occ { ci: g.ci(v), rank, br, k: voxel_n2(v) >> 6 };
                assert!(log.0.contains(&want), "{inner:?}: no read of {want:?} for {ray:?}");
                checked[i] += 1;
            }
        }
        assert!(checked.iter().all(|&n| n > 0), "{checked:?}");
    }

    #[test]
    fn the_modelled_base_layout_is_the_real_blob() {
        let world = crate::worlds::tiny_world();
        let e = world.extent();
        let bad =
            check_base_layout(&world, |ci| world.chunk_node(e.chunk_at(ci)).unwrap().blob().len() as u64);
        assert_eq!(bad, 0);
    }

    #[test]
    fn aid_byte_deltas_on_a_hand_made_brick() {
        // One brick with 20 materials (8-bit indices) in a 4 × 4 × 4 solid cube at (0..4)³:
        // n = 64 voxels, of which 56 are exposed (a 4³ cube has 2³ interior voxels).
        // Payload: 4 + 64 (occ) + 40 (palette, 2·20) + 64 (indices, 4·ceil(64·8/32)) = 172 B.
        // Exposed-only: 172 − 64 + 80 + 56 (4·ceil(56·8/32)) = 244 B: larger, so the encoder
        // keeps the base payload.
        let extent = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
        let src = |p: IVec3| -> MaterialId {
            if p.x < 4 && p.y < 4 && p.z < 4 {
                1 + ((p.x + 4 * p.y + 16 * p.z) % 20) as MaterialId
            } else {
                0
            }
        };
        let w = VoxelWorld::build(extent, &src).unwrap();
        let jobs = JobSystem::new(1);
        let surf = crate::surface::all_chunks(&w, &jobs);
        assert_eq!(surf[0].as_ref().unwrap().surface, 56);
        let node = w.chunk_node(vx_voxel::ChunkKey::lod0(0, 0, 0)).unwrap();
        let p = node.payload_at(node.brick_refs()[0]);
        assert_eq!(p.bytes().len(), 172);
        assert_eq!(exposed_len(&p, 56), None);
        // Even with 8 exposed voxels: 172 − 64 + 80 + 8 = 196 > 172; the fixed 80 B only pays
        // off when the index block is large.
        assert_eq!(exposed_len(&p, 8), None);
        let st = storage(&w, &surf);
        assert_eq!(st.payload_bricks, 1);
        // Pools: table round16(8) = 16; blob 16 + 128 + 8 = 152 → 160; payload 172 → 176.
        assert_eq!(st.pool_bytes[0], 16 + 160 + 176);
        assert_eq!(st.pool_bytes[1], 16 + 160 + 180 + 12, "172 + 8 = 180 -> 192");
        assert_eq!(st.pool_bytes[2], 16 + 160 + 176, "172 + 4 = 176 -> 176");
        assert_eq!(st.pool_bytes[3], st.pool_bytes[0]);
    }

    #[test]
    fn exposed_compaction_wins_on_a_large_8_bit_brick() {
        // A full brick of 20 materials (8-bit): n = 512, payload 4 + 0 (full) + 40 + 512 = 556.
        // Exposed-only with e = 100: 556 − 512 + 80 + 4·ceil(800/32) = 100 → 224.
        let extent = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
        let src = |p: IVec3| -> MaterialId {
            if p.x < 8 && p.y < 8 && p.z < 8 { 1 + ((p.x + 3 * p.y + 7 * p.z) % 20) as MaterialId } else { 0 }
        };
        let w = VoxelWorld::build(extent, &src).unwrap();
        let node = w.chunk_node(vx_voxel::ChunkKey::lod0(0, 0, 0)).unwrap();
        let p = node.payload_at(node.brick_refs()[0]);
        assert!(p.is_full());
        assert_eq!(p.bytes().len(), 556);
        assert_eq!(exposed_len(&p, 100), Some(224));
    }

    /// Every payload brick's 8 `occ` words: 2 of them straddle a 32-byte sector at payload + 4
    /// (payloads start on 16-byte boundaries), none at payload + 8. This is why the brick
    /// summary's LOD 0 bytes per ray differ from the base layout's: `occ_aligned_8` has the
    /// same layout without a summary.
    #[test]
    fn occ_alignment_not_the_summary_changes_the_sectors() {
        let world = crate::worlds::tiny_world();
        let jobs = JobSystem::new(1);
        let surf = crate::surface::all_chunks(&world, &jobs);
        let sectors = |layout: Layout| {
            let pool = Pool::new(&world, &surf, layout);
            let mut rec = SectorRec::new(&world, &pool, &surf);
            let (mut bricks, mut total) = (0u64, 0u64);
            for ci in 0..world.extent().chunk_count() {
                let Some(r) = node_ref_of(&world, ci) else { continue };
                for (rank, &br) in world.node(r).brick_ref.iter().enumerate() {
                    if br & BRICK_REF_UNIFORM != 0 || world.payload(r, br).is_full() {
                        continue;
                    }
                    bricks += 1;
                    for k in 0..8 {
                        rec.read(Access::Occ { ci, rank, br, k });
                        total += rec.take_distinct();
                    }
                }
            }
            (bricks, total, pool.bytes)
        };
        let (n, base, base_bytes) = sectors(Layout::Base);
        let (_, summary, summary_bytes) = sectors(Layout::Summary);
        let (_, aligned, aligned_bytes) = sectors(Layout::OccAligned8);
        assert!(n > 0);
        assert_eq!(base, 10 * n, "2 of 8 occ words straddle at payload + 4");
        assert_eq!(aligned, 8 * n);
        assert_eq!(summary, aligned);
        assert_eq!(summary_bytes, aligned_bytes);
        assert!(aligned_bytes >= base_bytes);
        let names: Vec<&str> = CONFIGS.iter().map(|c| c.name).collect();
        assert!(names.contains(&"occ_aligned_8") && names.contains(&"node_masks_interleaved"));
        assert!(CONFIGS.iter().all(|c| !meaning(c.name).is_empty()));
    }

    /// Interleaved node masks put `nonempty[w]` and `full[w]` in one 16-byte pair.
    #[test]
    fn interleaved_masks_share_a_sector() {
        let world = crate::worlds::tiny_world();
        let jobs = JobSystem::new(1);
        let surf = crate::surface::all_chunks(&world, &jobs);
        let ci = (0..world.extent().chunk_count()).find(|&ci| node_ref_of(&world, ci).is_some()).unwrap();
        for (layout, want) in [(Layout::Base, 2), (Layout::MasksInterleaved, 1)] {
            let pool = Pool::new(&world, &surf, layout);
            let mut rec = SectorRec::new(&world, &pool, &surf);
            for w in 0..8 {
                rec.read(Access::NodeWord { ci, full: false, w });
                rec.read(Access::NodeWord { ci, full: true, w });
                assert_eq!(rec.take_distinct(), want, "{layout:?} word {w}");
            }
        }
    }

    /// The sun rays are checked against mode B too (not only the primary rays).
    #[test]
    fn measure_view_checks_primary_and_sun_rays() {
        let world = crate::worlds::tiny_world();
        let jobs = JobSystem::new(1);
        let surf = crate::surface::all_chunks(&world, &jobs);
        let tracer = Tracer::with_modes(&world, &[Mode::V, Mode::B]);
        let pools: Vec<Pool> = CONFIGS.iter().map(|c| Pool::new(&world, &surf, c.layout)).collect();
        let mut acc = FmtResult::empty();
        for v in crate::views::box_views(&world, 59.0) {
            let mut c = v.aadf_camera();
            (c.width, c.height) = (24, 12);
            measure_view(&tracer, &jobs, &pools, &surf, &c, &mut acc);
        }
        assert!(acc.sun_rays > 0);
        assert_eq!(acc.b_checked, acc.primary_rays + acc.sun_rays);
        assert_eq!(acc.b_mismatches, 0);
        assert!(acc.configs.iter().all(|c| c.hit_mismatches == 0));
    }

    #[test]
    fn sectors_are_counted_once_per_wave() {
        let world = crate::worlds::tiny_world();
        let jobs = JobSystem::new(1);
        let surf = crate::surface::all_chunks(&world, &jobs);
        let pool = Pool::new(&world, &surf, Layout::Base);
        let mut rec = SectorRec::new(&world, &pool, &surf);
        rec.read(Access::Entry { ci: 0 });
        rec.read(Access::Entry { ci: 1 });
        rec.read(Access::Entry { ci: 4 });
        // Entries 0 and 1 share sector 0; entry 4 (bytes 32..40) is sector 1.
        assert_eq!(rec.loads, 3);
        assert_eq!(rec.take_distinct(), 2);
        assert_eq!(rec.take_distinct(), 0);
    }
}
