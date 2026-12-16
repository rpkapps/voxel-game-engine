//! Chunk generation: the per-chunk pure function, parallel generation with `vx-jobs`, and the
//! [`WorldSource`] that feeds `vx-voxel`'s world builder.
//!
//! # Contract
//!
//! The content of a chunk is a pure function of (generator, seed, chunk key): [`gen_chunk`]
//! reads only the chunk's own 64 × 64 columns ([`ColumnGen::column`], itself a pure function of
//! the column) and per-voxel hashes. Nothing depends on which other chunks are generated, in
//! which order, or on how many threads.
//!
//! # Building a world
//!
//! [`build_world`] hands a [`WindowSource`] to `VoxelWorld::build`, which visits chunks in Morton
//! order, asks `chunk_hint` first and samples `material(p)` only for chunks that are neither
//! empty nor uniform. The source generates the chunks in windows of consecutive Morton keys on
//! the job system: first the column data of every chunk column the window touches, then every
//! chunk of the window (each a list of canonical brick encodings). The builder then reads the
//! window sequentially. Windows only change *when* chunks are generated, never their content: if
//! the builder asked in another order, the source would regenerate windows (or single chunks)
//! and return the same materials.

use std::cell::RefCell;

use vx_core::IVec3;
use vx_jobs::{Chunking, JobSystem};
use vx_voxel::brick::{BrickMaterials, BrickPayload, EncodedBrick, encode_brick};
use vx_voxel::key::CHUNK_EDGE;
use vx_voxel::n2::{n2, n2_inv};
use vx_voxel::{BuildError, ChunkKey, Extent, MaterialId, VoxelWorld, WorldSource};

/// Columns per chunk column (64 × 64), indexed `x + 64 z` (chunk-local).
pub const COLUMNS: usize = 64 * 64;

/// A fixture generator expressed per column: what is known about a column of voxels, and the
/// material of any voxel given its column.
pub trait ColumnGen: Sync {
    /// Per-column data.
    type Col: Copy + Send + Sync;

    /// The data of world column `(x, z)` (pure).
    fn column(&self, x: i32, z: i32) -> Self::Col;

    /// An upper bound of the y of every non-empty voxel of the column (`i32::MIN` if none).
    fn top(&self, col: &Self::Col) -> i32;

    /// The material of world voxel `(x, y, z)` whose column is `col` (pure).
    fn voxel(&self, col: &Self::Col, x: i32, y: i32, z: i32) -> MaterialId;
}

/// The column data of one chunk column, `x + 64 z` chunk-local.
#[derive(Debug)]
pub struct ColumnBlock<C> {
    /// Chunk column coordinates.
    pub cx: i32,
    /// Chunk column coordinates.
    pub cz: i32,
    cols: Vec<C>,
    /// Upper bound of the y of every non-empty voxel in the block, per 8 × 8 brick column
    /// (`bx + 8 bz`).
    brick_top: [i32; 64],
    /// Maximum of `brick_top`.
    top: i32,
}

/// Computes the column data of chunk column `(cx, cz)`.
pub fn column_block<G: ColumnGen>(g: &G, cx: i32, cz: i32) -> ColumnBlock<G::Col> {
    let (x0, z0) = (cx * CHUNK_EDGE, cz * CHUNK_EDGE);
    let mut cols = Vec::with_capacity(COLUMNS);
    let mut brick_top = [i32::MIN; 64];
    for lz in 0..64 {
        for lx in 0..64 {
            let c = g.column(x0 + lx, z0 + lz);
            let t = g.top(&c);
            let b = (lx / 8 + 8 * (lz / 8)) as usize;
            brick_top[b] = brick_top[b].max(t);
            cols.push(c);
        }
    }
    let top = brick_top.iter().copied().max().unwrap_or(i32::MIN);
    ColumnBlock { cx, cz, cols, brick_top, top }
}

/// How a generated chunk is represented.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChunkClass {
    /// Every voxel empty.
    Empty,
    /// Every voxel non-empty with this one material.
    Uniform(MaterialId),
    /// Anything else.
    Mixed,
}

/// A generated chunk: its class and its non-empty bricks as canonical B8P encodings, in N2 order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GenChunk {
    /// The chunk.
    pub key: ChunkKey,
    /// Its class.
    pub class: ChunkClass,
    /// `(N2 brick index, encoding)` of every non-empty brick, ascending index.
    pub bricks: Vec<(u16, EncodedBrick)>,
}

impl GenChunk {
    /// The 512 materials (N2 order) of brick `n2_index` of this chunk.
    pub fn brick_materials(&self, n2_index: usize) -> BrickMaterials {
        match self.bricks.binary_search_by_key(&(n2_index as u16), |b| b.0) {
            Err(_) => [0; 512],
            Ok(i) => match &self.bricks[i].1 {
                EncodedBrick::Empty => [0; 512],
                EncodedBrick::Uniform(m) => [*m; 512],
                EncodedBrick::Payload(p) => {
                    BrickPayload::parse_trusted(p).expect("our own canonical encoding").to_materials()
                }
            },
        }
    }

    /// The material of world voxel `p` of this chunk.
    pub fn material(&self, p: IVec3) -> MaterialId {
        debug_assert_eq!(ChunkKey::from_voxel(0, p), self.key);
        let b = n2(((p.x >> 3) & 7) as usize, ((p.y >> 3) & 7) as usize, ((p.z >> 3) & 7) as usize);
        self.brick_materials(b)[n2((p.x & 7) as usize, (p.y & 7) as usize, (p.z & 7) as usize)]
    }
}

/// Generates chunk `key` (LOD 0) from its chunk column's data (pure).
///
/// # Panics
///
/// If `key.lod > 0` or `block` is not the data of `key`'s chunk column (checked in every build
/// profile: a mismatched block would silently give another column's content).
pub fn gen_chunk<G: ColumnGen>(g: &G, key: ChunkKey, block: &ColumnBlock<G::Col>) -> GenChunk {
    assert!(
        key.lod == 0 && key.x == block.cx && key.z == block.cz,
        "gen_chunk: {key:?} needs LOD 0 and the block of chunk column ({}, {})",
        block.cx,
        block.cz
    );
    let y0 = key.y * CHUNK_EDGE;
    let mut bricks = Vec::new();
    if block.top >= y0 {
        let (x0, z0) = (key.x * CHUNK_EDGE, key.z * CHUNK_EDGE);
        let mut m: BrickMaterials = [0; 512];
        for bi in 0..512 {
            let [bx, by, bz] = n2_inv(bi);
            let by0 = y0 + 8 * by as i32;
            if block.brick_top[bx + 8 * bz] < by0 {
                continue;
            }
            for (vi, v) in m.iter_mut().enumerate() {
                let [x, y, z] = n2_inv(vi);
                let (lx, lz) = (8 * bx + x, 8 * bz + z);
                let col = &block.cols[lx + 64 * lz];
                *v = g.voxel(col, x0 + lx as i32, by0 + y as i32, z0 + lz as i32);
            }
            let e = encode_brick(&m);
            if e.is_nonempty() {
                bricks.push((bi as u16, e));
            }
        }
    }
    let class = classify(&bricks);
    GenChunk { key, class, bricks }
}

fn classify(bricks: &[(u16, EncodedBrick)]) -> ChunkClass {
    if bricks.is_empty() {
        return ChunkClass::Empty;
    }
    if bricks.len() == 512
        && let EncodedBrick::Uniform(m0) = bricks[0].1
        && bricks.iter().all(|b| b.1 == EncodedBrick::Uniform(m0))
    {
        return ChunkClass::Uniform(m0);
    }
    ChunkClass::Mixed
}

/// Generates one chunk on its own (computes its column block first).
pub fn gen_chunk_alone<G: ColumnGen>(g: &G, key: ChunkKey) -> GenChunk {
    gen_chunk(g, key, &column_block(g, key.x, key.z))
}

/// Generates `keys` (LOD 0) on the job system, results in `keys` order. Each distinct chunk
/// column's data is computed once per call.
pub fn gen_chunks<G: ColumnGen>(g: &G, keys: &[ChunkKey], jobs: &JobSystem) -> Vec<GenChunk> {
    let mut cols: Vec<(i32, i32)> = keys.iter().map(|k| (k.x, k.z)).collect();
    cols.sort_unstable();
    cols.dedup();
    let blocks = jobs.for_each_ordered_with(&cols, Chunking::Len(1), |_, &(cx, cz)| column_block(g, cx, cz));
    jobs.for_each_ordered_with(keys, Chunking::Len(2), |_, &key| {
        let i = cols.binary_search(&(key.x, key.z)).expect("column of a requested chunk");
        gen_chunk(g, key, &blocks[i])
    })
}

/// Counters of a [`WindowSource`] (generation bookkeeping, not content).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SourceStats {
    /// Windows generated.
    pub windows: u64,
    /// Chunks generated inside windows.
    pub window_chunks: u64,
    /// Chunks generated alone because the builder asked out of window order (0 with the M1
    /// builder, which visits chunks in Morton order).
    pub single_chunks: u64,
}

struct SourceState {
    /// Index into `order` of `chunks[0]`.
    start: usize,
    chunks: Vec<GenChunk>,
    /// The chunk `material` samples, if any (a copy is kept only for out-of-window requests).
    current: Option<usize>,
    alone: Option<GenChunk>,
    /// N2 index of the decoded brick in `mats` (`usize::MAX`: none).
    brick: usize,
    mats: BrickMaterials,
    stats: SourceStats,
}

/// A [`WorldSource`] that generates chunks in parallel windows of consecutive Morton keys.
pub struct WindowSource<'a, G: ColumnGen> {
    g: &'a G,
    jobs: &'a JobSystem,
    order: Vec<ChunkKey>,
    window: usize,
    st: RefCell<SourceState>,
}

impl<G: ColumnGen> core::fmt::Debug for WindowSource<'_, G> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("WindowSource")
            .field("chunks", &self.order.len())
            .field("window", &self.window)
            .finish()
    }
}

impl<'a, G: ColumnGen> WindowSource<'a, G> {
    /// A source for the chunks of `extent`, generated `window` chunks at a time (at least 1).
    pub fn new(g: &'a G, extent: Extent, jobs: &'a JobSystem, window: usize) -> Self {
        WindowSource {
            g,
            jobs,
            order: extent.chunks_morton(),
            window: window.max(1),
            st: RefCell::new(SourceState {
                start: 0,
                chunks: Vec::new(),
                current: None,
                alone: None,
                brick: usize::MAX,
                mats: [0; 512],
                stats: SourceStats::default(),
            }),
        }
    }

    /// Generation counters so far.
    pub fn stats(&self) -> SourceStats {
        self.st.borrow().stats
    }

    /// Makes `key` the current chunk; returns its class.
    fn select(&self, key: ChunkKey) -> ChunkClass {
        let mut st = self.st.borrow_mut();
        st.brick = usize::MAX;
        if let Ok(i) = self.order.binary_search(&key) {
            let in_window = i >= st.start && i < st.start + st.chunks.len();
            if !in_window {
                let end = (i + self.window).min(self.order.len());
                st.chunks = gen_chunks(self.g, &self.order[i..end], self.jobs);
                st.start = i;
                st.stats.windows += 1;
                st.stats.window_chunks += (end - i) as u64;
            }
            let j = i - st.start;
            st.current = Some(j);
            st.alone = None;
            return st.chunks[j].class;
        }
        // Not a chunk of the extent (the builder never asks for one): generate it alone.
        let c = gen_chunk_alone(self.g, key);
        let class = c.class;
        st.current = None;
        st.alone = Some(c);
        st.stats.single_chunks += 1;
        class
    }
}

impl<G: ColumnGen> WorldSource for WindowSource<'_, G> {
    fn material(&self, p: IVec3) -> MaterialId {
        let key = ChunkKey::from_voxel(0, p);
        let is_current = {
            let st = self.st.borrow();
            let cur = match (st.current, &st.alone) {
                (Some(j), _) => Some(st.chunks[j].key),
                (None, Some(c)) => Some(c.key),
                _ => None,
            };
            cur == Some(key)
        };
        if !is_current {
            self.select(key);
        }
        let mut st = self.st.borrow_mut();
        let b = n2(((p.x >> 3) & 7) as usize, ((p.y >> 3) & 7) as usize, ((p.z >> 3) & 7) as usize);
        if st.brick != b {
            let mats = match (st.current, &st.alone) {
                (Some(j), _) => st.chunks[j].brick_materials(b),
                (None, Some(c)) => c.brick_materials(b),
                _ => unreachable!("select sets a current chunk"),
            };
            st.mats = mats;
            st.brick = b;
        }
        st.mats[n2((p.x & 7) as usize, (p.y & 7) as usize, (p.z & 7) as usize)]
    }

    fn chunk_hint(&self, chunk: ChunkKey) -> Option<MaterialId> {
        match self.select(chunk) {
            ChunkClass::Empty => Some(0),
            ChunkClass::Uniform(m) => Some(m),
            ChunkClass::Mixed => None,
        }
    }
}

/// Chunks per generation window: 4,096 consecutive Morton keys of the extent. In the fixtures
/// (extents at the origin, sizes multiples of 16 chunks in x and z, at most 16 in y) a window is
/// one 16³-chunk Morton cube (W-CITY, W-TG-L) or two 16 × 8 × 16 blocks (W-TG, W-RUB-M1), so it
/// holds whole chunk columns and each column's data is computed once.
pub const DEFAULT_WINDOW: usize = 4096;

/// Builds the world over `extent` from `g` through `VoxelWorld::build` (canonical at build,
/// ADR 0020 §4), generating chunks on `jobs`.
pub fn build_world<G: ColumnGen>(g: &G, extent: Extent, jobs: &JobSystem) -> Result<VoxelWorld, BuildError> {
    let src = WindowSource::new(g, extent, jobs, DEFAULT_WINDOW);
    VoxelWorld::build(extent, &src)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A small generator with all three classes: a uniform layer, a mixed layer, empty above.
    struct Layers;
    impl ColumnGen for Layers {
        type Col = i32;
        fn column(&self, x: i32, z: i32) -> i32 {
            70 + (x * 7 + z * 3).rem_euclid(9)
        }
        fn top(&self, c: &i32) -> i32 {
            *c
        }
        fn voxel(&self, c: &i32, x: i32, y: i32, _z: i32) -> MaterialId {
            if y < 64 {
                5
            } else if y <= *c {
                1 + (x & 1) as MaterialId
            } else {
                0
            }
        }
    }

    #[test]
    fn classes_and_point_lookup() {
        let g = Layers;
        let u = gen_chunk_alone(&g, ChunkKey::lod0(0, 0, 0));
        assert_eq!(u.class, ChunkClass::Uniform(5));
        let m = gen_chunk_alone(&g, ChunkKey::lod0(1, 1, 0));
        assert_eq!(m.class, ChunkClass::Mixed);
        let e = gen_chunk_alone(&g, ChunkKey::lod0(0, 2, 0));
        assert_eq!(e.class, ChunkClass::Empty);
        for p in
            [IVec3::new(64, 64, 0), IVec3::new(65, 70, 3), IVec3::new(127, 78, 63), IVec3::new(100, 127, 5)]
        {
            let c = g.column(p.x, p.z);
            assert_eq!(m.material(p), g.voxel(&c, p.x, p.y, p.z), "{p}");
        }
    }

    #[test]
    fn window_source_matches_direct_sampling_for_any_window() {
        let g = Layers;
        let extent = Extent::from_chunks(IVec3::new(-1, 0, 0), [3, 3, 2]).unwrap();
        let jobs = JobSystem::new(2);
        let direct =
            VoxelWorld::build(extent, &|p: IVec3| g.voxel(&g.column(p.x, p.z), p.x, p.y, p.z)).unwrap();
        for window in [1, 2, 5, 18, 1000] {
            let src = WindowSource::new(&g, extent, &jobs, window);
            let w = VoxelWorld::build(extent, &src).unwrap();
            assert_eq!(w.content_hash_stream(), direct.content_hash_stream(), "window {window}");
            assert_eq!(src.stats().single_chunks, 0);
            assert_eq!(src.stats().window_chunks, 18);
            // Out-of-order sampling regenerates and still returns the same materials.
            for p in [
                IVec3::new(-64, 0, 0),
                IVec3::new(127, 191, 127),
                IVec3::new(0, 70, 64),
                IVec3::new(500, 70, 0),
            ] {
                assert_eq!(src.material(p), g.voxel(&g.column(p.x, p.z), p.x, p.y, p.z), "{p}");
            }
            assert_eq!(src.stats().single_chunks, 1, "the chunk outside the extent");
        }
    }
}
