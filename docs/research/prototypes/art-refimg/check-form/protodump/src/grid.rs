//! Dense voxel grid used by the generators, the LOD downsampling (ADR 0020 §9 via
//! `vx_voxel::lod_parent`) and the world sources handed to `VoxelWorld::build`.

use std::collections::BTreeSet;
use vx_core::IVec3;
use vx_voxel::{ChunkKey, MaterialId, WorldSource, lod_parent};

/// A dense grid of materials. `origin` is the world voxel coordinate of local (0, 0, 0); dims
/// are multiples of 64 and `origin` is chunk-aligned, so the grid covers whole chunks.
#[derive(Clone)]
pub struct Grid {
    pub dims: [usize; 3],
    pub origin: IVec3,
    pub data: Vec<u16>,
}

impl Grid {
    pub fn new(origin: IVec3, dims: [usize; 3]) -> Grid {
        assert!(dims.iter().all(|d| d % 64 == 0), "grid dims must be whole chunks");
        assert!(origin.x % 64 == 0 && origin.y % 64 == 0 && origin.z % 64 == 0, "origin must be chunk-aligned");
        Grid { dims, origin, data: vec![0; dims[0] * dims[1] * dims[2]] }
    }

    #[inline]
    pub fn idx(&self, x: usize, y: usize, z: usize) -> usize {
        (y * self.dims[2] + z) * self.dims[0] + x
    }

    #[inline]
    pub fn inside(&self, x: i64, y: i64, z: i64) -> bool {
        x >= 0 && y >= 0 && z >= 0 && (x as usize) < self.dims[0] && (y as usize) < self.dims[1] && (z as usize) < self.dims[2]
    }

    #[inline]
    pub fn get(&self, x: i64, y: i64, z: i64) -> u16 {
        if !self.inside(x, y, z) {
            return 0;
        }
        self.data[self.idx(x as usize, y as usize, z as usize)]
    }

    /// Writes `m` if the voxel is inside and empty; returns whether it wrote.
    #[inline]
    pub fn set_if_empty(&mut self, x: i64, y: i64, z: i64, m: u16) -> bool {
        if !self.inside(x, y, z) {
            return false;
        }
        let i = self.idx(x as usize, y as usize, z as usize);
        if self.data[i] == 0 {
            self.data[i] = m;
            true
        } else {
            false
        }
    }

    #[inline]
    pub fn set(&mut self, x: i64, y: i64, z: i64, m: u16) {
        if self.inside(x, y, z) {
            let i = self.idx(x as usize, y as usize, z as usize);
            self.data[i] = m;
        }
    }

    pub fn count_nonzero(&self) -> u64 {
        self.data.iter().filter(|&&m| m != 0).count() as u64
    }

    /// Per-material voxel counts, sorted by material.
    pub fn material_counts(&self) -> Vec<(u16, u64)> {
        let mut c = vec![0u64; 65536];
        for &m in &self.data {
            c[m as usize] += 1;
        }
        c.iter().enumerate().filter(|(m, n)| *m != 0 && **n != 0).map(|(m, n)| (m as u16, *n)).collect()
    }

    /// The next LOD level with ADR 0020 §9's rule (`vx_voxel::lod_parent`): parent voxel q
    /// covers child voxels 2q .. 2q + 1 per axis in world coordinates. The origin must be even
    /// (it is chunk-aligned); dims are rounded up to whole chunks.
    pub fn lod_down(&self) -> Grid {
        let half = [self.dims[0] / 2, self.dims[1] / 2, self.dims[2] / 2];
        let nd = half.map(|d| d.div_ceil(64) * 64);
        let o = self.origin / 2;
        // A chunk-aligned origin halves to a multiple of 32; keep it chunk-aligned by padding.
        let oa = IVec3::new(o.x.div_euclid(64) * 64, o.y.div_euclid(64) * 64, o.z.div_euclid(64) * 64);
        let sh = [(o.x - oa.x) as usize, (o.y - oa.y) as usize, (o.z - oa.z) as usize];
        let nd = [
            (half[0] + sh[0]).div_ceil(64).max(nd[0] / 64) * 64,
            (half[1] + sh[1]).div_ceil(64).max(nd[1] / 64) * 64,
            (half[2] + sh[2]).div_ceil(64).max(nd[2] / 64) * 64,
        ];
        let mut g = Grid::new(oa, nd);
        for y in 0..half[1] {
            for z in 0..half[2] {
                for x in 0..half[0] {
                    let mut ch = [0u16; 8];
                    let mut k = 0;
                    let mut any = false;
                    for dy in 0..2 {
                        for dz in 0..2 {
                            for dx in 0..2 {
                                let m = self.data[self.idx(2 * x + dx, 2 * y + dy, 2 * z + dz)];
                                any |= m != 0;
                                ch[k] = m;
                                k += 1;
                            }
                        }
                    }
                    if !any {
                        continue;
                    }
                    let i = g.idx(x + sh[0], y + sh[1], z + sh[2]);
                    g.data[i] = lod_parent(ch);
                }
            }
        }
        g
    }

    /// World chunk keys (LOD 0 indexing of this grid's own voxel lattice) holding content.
    pub fn nonempty_chunks(&self) -> BTreeSet<(i32, i32, i32)> {
        let mut s = BTreeSet::new();
        let cd = [self.dims[0] / 64, self.dims[1] / 64, self.dims[2] / 64];
        for cy in 0..cd[1] {
            for cz in 0..cd[2] {
                for cx in 0..cd[0] {
                    let mut any = false;
                    'outer: for y in cy * 64..cy * 64 + 64 {
                        for z in cz * 64..cz * 64 + 64 {
                            let row = self.idx(cx * 64, y, z);
                            if self.data[row..row + 64].iter().any(|&m| m != 0) {
                                any = true;
                                break 'outer;
                            }
                        }
                    }
                    if any {
                        s.insert((
                            self.origin.x / 64 + cx as i32,
                            self.origin.y / 64 + cy as i32,
                            self.origin.z / 64 + cz as i32,
                        ));
                    }
                }
            }
        }
        s
    }
}

/// A world source: an optional ground (all voxels with y < 0) plus a grid placed with its
/// local (0, 0, 0) at `place` (world voxel coordinates, chunk-aligned or not: the lookup is a
/// plain offset, so the content may sit at any position).
pub struct SceneSource<'a> {
    pub grid: &'a Grid,
    pub place: IVec3,
    pub ground: MaterialId,
    pub chunks: BTreeSet<(i32, i32, i32)>,
}

impl<'a> SceneSource<'a> {
    pub fn new(grid: &'a Grid, place: IVec3, ground: MaterialId) -> SceneSource<'a> {
        // Chunks touched by any non-empty grid voxel after placement.
        let mut chunks = BTreeSet::new();
        for (cx, cy, cz) in grid.nonempty_chunks() {
            // The grid-local chunk (relative to the grid origin) spans 64 voxels; after the
            // placement offset it may straddle up to 2 chunks per axis.
            let lx = (cx - grid.origin.x / 64) * 64 + place.x;
            let ly = (cy - grid.origin.y / 64) * 64 + place.y;
            let lz = (cz - grid.origin.z / 64) * 64 + place.z;
            for ax in [lx.div_euclid(64), (lx + 63).div_euclid(64)] {
                for ay in [ly.div_euclid(64), (ly + 63).div_euclid(64)] {
                    for az in [lz.div_euclid(64), (lz + 63).div_euclid(64)] {
                        chunks.insert((ax, ay, az));
                    }
                }
            }
        }
        SceneSource { grid, place, ground, chunks }
    }
}

impl WorldSource for SceneSource<'_> {
    fn material(&self, p: IVec3) -> MaterialId {
        if p.y < 0 {
            return self.ground;
        }
        let q = p - self.place;
        self.grid.get(q.x as i64, q.y as i64, q.z as i64)
    }

    fn chunk_hint(&self, c: ChunkKey) -> Option<MaterialId> {
        if c.y < 0 {
            // Every voxel of a chunk with y < 0 lies below the ground plane y = 0. Grids are
            // placed at y >= 0 (checked by the callers).
            return Some(self.ground);
        }
        if self.chunks.contains(&(c.x, c.y, c.z)) { None } else { Some(0) }
    }
}
