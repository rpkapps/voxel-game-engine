//! The dense reference implementation for the vx-voxel integration tests (M1 gate 1).
//!
//! Everything here is written from the text of ADR 0020 and does **not** call vx-voxel's
//! algorithms: it has its own N2 mapping, its own Morton definition (the literal `u128`), its own
//! membership and AABB code, its own id/generation model (§6), its own representation and
//! `edit_version` model (§4), and a verbatim port of the prototype's `aadf_build` (§5). It uses
//! vx-voxel only for the public types it compares against (ops are read by pattern matching).

#![allow(dead_code, clippy::needless_range_loop)]

use std::collections::{BTreeMap, BTreeSet};

use std::hash::Hasher;

use vx_core::{IVec3, Rng, StableHasher};
use vx_voxel::{
    BrickId, BrickKey, ChunkKey, EditOp, EntryKind, EntryValue, Extent, MatFilter, MatSet, MaterialId, Shape,
    VoxelQuery, VoxelWorld,
};

// ------------------------------------------------------------------------------------------------
// Independent primitives.

/// N2 index, from ADR 0020 §2's formula.
pub fn ref_n2(x: usize, y: usize, z: usize) -> usize {
    let block = (x / 4) + 2 * (z / 4) + 4 * (y / 4);
    block * 64 + (x % 4) + 4 * (z % 4) + 16 * (y % 4)
}

/// Local coordinates of every N2 index, built by inverting `ref_n2` by search.
pub fn ref_n2_table() -> Vec<[usize; 3]> {
    let mut t = vec![[0usize; 3]; 512];
    for z in 0..8 {
        for y in 0..8 {
            for x in 0..8 {
                t[ref_n2(x, y, z)] = [x, y, z];
            }
        }
    }
    t
}

/// The literal Morton definition of ADR 0020 §1.
pub fn ref_morton(x: i32, y: i32, z: i32) -> u128 {
    let u = [(x as u32) ^ 0x8000_0000, (y as u32) ^ 0x8000_0000, (z as u32) ^ 0x8000_0000];
    let mut r = 0u128;
    for i in 0..32 {
        for a in 0..3 {
            if (u[a] >> i) & 1 == 1 {
                r |= 1u128 << (3 * i + a);
            }
        }
    }
    r
}

pub fn brick_morton(k: &BrickKey) -> (u8, u128) {
    (k.lod, ref_morton(k.x, k.y, k.z))
}

pub fn chunk_morton(k: &ChunkKey) -> (u8, u128) {
    (k.lod, ref_morton(k.x, k.y, k.z))
}

fn q8(p: i32) -> i128 {
    256 * p as i128 + 128
}

/// Membership from ADR 0020 §7, in i128 (only called inside the AABB).
pub fn ref_inside(shape: &Shape, p: [i32; 3]) -> bool {
    match *shape {
        Shape::Sphere { center, radius, .. } => {
            let c = [center.x as i128, center.y as i128, center.z as i128];
            let mut s = 0i128;
            for a in 0..3 {
                let d = q8(p[a]) - c[a];
                s += d * d;
            }
            s <= radius as i128 * radius as i128
        }
        Shape::Capsule { a, b, radius, .. } => {
            let a = [a.x as i128, a.y as i128, a.z as i128];
            let b = [b.x as i128, b.y as i128, b.z as i128];
            let q = [q8(p[0]), q8(p[1]), q8(p[2])];
            let dot = |x: [i128; 3], y: [i128; 3]| x[0] * y[0] + x[1] * y[1] + x[2] * y[2];
            let u = [q[0] - a[0], q[1] - a[1], q[2] - a[2]];
            let w = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let r2 = radius as i128 * radius as i128;
            if dot(u, w) <= 0 {
                dot(u, u) <= r2
            } else if dot(u, w) >= dot(w, w) {
                let v = [q[0] - b[0], q[1] - b[1], q[2] - b[2]];
                dot(v, v) <= r2
            } else {
                dot(u, u) * dot(w, w) - dot(u, w) * dot(u, w) <= r2 * dot(w, w)
            }
        }
        Shape::Box { min, max, .. } => {
            (min.x..max.x).contains(&p[0]) && (min.y..max.y).contains(&p[1]) && (min.z..max.z).contains(&p[2])
        }
    }
}

/// The unclipped inclusive AABB from ADR 0020 §7 (ceil via `(a + 255) div 256`).
pub fn ref_aabb(shape: &Shape) -> ([i64; 3], [i64; 3]) {
    let fl = |a: i128| a.div_euclid(256) as i64;
    let ce = |a: i128| (a + 255).div_euclid(256) as i64;
    match *shape {
        Shape::Sphere { center, radius, .. } => {
            let c = [center.x as i128, center.y as i128, center.z as i128];
            let r = radius as i128;
            ([0, 1, 2].map(|i| ce(c[i] - r - 128)), [0, 1, 2].map(|i| fl(c[i] + r - 128)))
        }
        Shape::Capsule { a, b, radius, .. } => {
            let a = [a.x as i128, a.y as i128, a.z as i128];
            let b = [b.x as i128, b.y as i128, b.z as i128];
            let r = radius as i128;
            ([0, 1, 2].map(|i| ce(a[i].min(b[i]) - r - 128)), [0, 1, 2].map(|i| fl(a[i].max(b[i]) + r - 128)))
        }
        Shape::Box { min, max, .. } => (
            [min.x as i64, min.y as i64, min.z as i64],
            [max.x as i64 - 1, max.y as i64 - 1, max.z as i64 - 1],
        ),
    }
}

pub fn ref_passes(f: &MatFilter, m: MaterialId) -> bool {
    match f {
        MatFilter::Any => true,
        MatFilter::Only(s) => s.as_slice().contains(&m),
        MatFilter::Except(s) => !s.as_slice().contains(&m),
    }
}

// ------------------------------------------------------------------------------------------------
// Verbatim port of `aadf_build` from
// docs/research/prototypes/proto-synthesis/aadf_vs_masks/src/main.rs (Ps and aadf_build), with
// only the formatting changed.

pub struct Ps {
    v: Vec<u32>,
    d: [usize; 3],
}

impl Ps {
    pub fn new(occ: &[bool], d: [usize; 3]) -> Ps {
        let (px, py, pz) = (d[0] + 1, d[1] + 1, d[2] + 1);
        let mut v = vec![0u32; px * py * pz];
        let pi = |x: usize, y: usize, z: usize| x + px * (y + py * z);
        for z in 0..d[2] {
            for y in 0..d[1] {
                for x in 0..d[0] {
                    let o = occ[x + d[0] * (y + d[1] * z)] as u32;
                    v[pi(x + 1, y + 1, z + 1)] =
                        o + v[pi(x, y + 1, z + 1)] + v[pi(x + 1, y, z + 1)] + v[pi(x + 1, y + 1, z)]
                            - v[pi(x, y, z + 1)]
                            - v[pi(x, y + 1, z)]
                            - v[pi(x + 1, y, z)]
                            + v[pi(x, y, z)];
                }
            }
        }
        Ps { v, d }
    }
    pub fn sum(&self, l: [i32; 3], h: [i32; 3]) -> u32 {
        // inclusive box
        let (px, py) = (self.d[0] + 1, self.d[1] + 1);
        let pi = |x: i32, y: i32, z: i32| x as usize + px * (y as usize + py * z as usize);
        let (x0, y0, z0, x1, y1, z1) = (l[0], l[1], l[2], h[0] + 1, h[1] + 1, h[2] + 1);
        self.v[pi(x1, y1, z1)]
            .wrapping_sub(self.v[pi(x0, y1, z1)])
            .wrapping_sub(self.v[pi(x1, y0, z1)])
            .wrapping_sub(self.v[pi(x1, y1, z0)])
            .wrapping_add(self.v[pi(x0, y0, z1)])
            .wrapping_add(self.v[pi(x0, y1, z0)])
            .wrapping_add(self.v[pi(x1, y0, z0)])
            .wrapping_sub(self.v[pi(x0, y0, z0)])
    }
}

pub fn aadf_build(occ: &[bool], d: [usize; 3], cap: i32) -> Vec<[u8; 6]> {
    let ps = Ps::new(occ, d);
    let n = d[0] * d[1] * d[2];
    let mut out = vec![[0u8; 6]; n];
    let dims = [d[0] as i32, d[1] as i32, d[2] as i32];
    for z in 0..d[2] {
        for y in 0..d[1] {
            for x in 0..d[0] {
                let i = x + d[0] * (y + d[1] * z);
                if occ[i] {
                    continue;
                }
                let c = [x as i32, y as i32, z as i32];
                let (mut lo, mut hi) = (c, c);
                let mut grew = true;
                while grew {
                    grew = false;
                    for a in 0..3 {
                        for s in 0..2 {
                            let (mut l2, mut h2) = (lo, hi);
                            if s == 0 {
                                if hi[a] + 1 >= dims[a] || hi[a] - c[a] >= cap {
                                    continue;
                                }
                                h2[a] += 1;
                                l2[a] = h2[a];
                            } else {
                                if lo[a] - 1 < 0 || c[a] - lo[a] >= cap {
                                    continue;
                                }
                                l2[a] -= 1;
                                h2[a] = l2[a];
                            }
                            if ps.sum(l2, h2) == 0 {
                                if s == 0 {
                                    hi[a] += 1
                                } else {
                                    lo[a] -= 1
                                };
                                grew = true;
                            }
                        }
                    }
                }
                out[i] = [
                    (hi[0] - c[0]) as u8,
                    (c[0] - lo[0]) as u8,
                    (hi[1] - c[1]) as u8,
                    (c[1] - lo[1]) as u8,
                    (hi[2] - c[2]) as u8,
                    (c[2] - lo[2]) as u8,
                ];
            }
        }
    }
    out
}

// ------------------------------------------------------------------------------------------------
// The dense reference world.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RefKind {
    Empty,
    Uniform,
    Node,
}

impl RefKind {
    pub fn of(k: EntryKind) -> RefKind {
        match k {
            EntryKind::Empty => RefKind::Empty,
            EntryKind::Uniform => RefKind::Uniform,
            EntryKind::Node => RefKind::Node,
            other => panic!("unexpected kind {other:?}"),
        }
    }
}

/// Expected results of one apply, built by the reference.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RefResult {
    pub removed: Vec<(MaterialId, u64)>,
    pub added: Vec<(MaterialId, u64)>,
    /// (key, block_mask), Morton-sorted.
    pub changed: Vec<(BrickKey, u8)>,
    pub exposure_changed: Vec<BrickKey>,
    /// (key, id, generation, block_mask)
    pub delta_changed: Vec<(BrickKey, u32, u16, u8)>,
    pub retired: Vec<(BrickKey, u32)>,
    pub allocated: Vec<(BrickKey, u32)>,
    pub exposure_ids: Vec<(BrickKey, u32)>,
    pub changed_entries: Vec<ChunkKey>,
}

/// A dense, brick-major array over the extent plus the reference models of §4, §5 and §6.
///
/// Storage: brick `bi` (linear over the extent's brick grid, x fastest) holds its 512 voxels at
/// `mat[bi * 512 + ref_n2(local)]`.
#[derive(Clone)]
pub struct DenseRef {
    pub vmin: [i32; 3],
    pub cmin: [i32; 3],
    pub csize: [usize; 3],
    pub bsize: [usize; 3],
    pub mat: Vec<MaterialId>,
    /// Non-empty voxel count per brick.
    pub cnt: Vec<u16>,
    pub n2t: Vec<[usize; 3]>,
    n2f: Vec<usize>,
    // §6 model.
    pub ids: Vec<u32>,
    pub free: BTreeSet<u32>,
    pub next: u32,
    pub gens: Vec<u16>,
    // §4 model.
    pub kind: Vec<RefKind>,
    pub edit_version: Vec<u32>,
    // §5 model.
    pub aadf: Vec<[u8; 6]>,
    /// Start content of every brick modified in the current batch.
    start: BTreeMap<usize, Box<[MaterialId; 512]>>,
    /// Per chunk, the §8 stream segment of a from-scratch one-chunk rebuild of its content.
    segments: Vec<Vec<u8>>,
}

impl DenseRef {
    pub fn new(extent: &Extent, content: &dyn Fn([i32; 3]) -> MaterialId) -> DenseRef {
        let cmin = extent.min_chunk().to_array();
        let cs = extent.size_chunks();
        let csize = [cs[0] as usize, cs[1] as usize, cs[2] as usize];
        let bsize = csize.map(|c| c * 8);
        let vmin = cmin.map(|c| c * 64);
        let nb = bsize[0] * bsize[1] * bsize[2];
        let n2t = ref_n2_table();
        let mut n2f = vec![0usize; 512];
        for z in 0..8 {
            for y in 0..8 {
                for x in 0..8 {
                    n2f[x + 8 * y + 64 * z] = ref_n2(x, y, z);
                }
            }
        }
        let mut r = DenseRef {
            vmin,
            cmin,
            csize,
            bsize,
            mat: vec![0; nb * 512],
            cnt: vec![0; nb],
            n2t,
            n2f,
            ids: vec![u32::MAX; nb],
            free: BTreeSet::new(),
            next: 0,
            gens: Vec::new(),
            kind: vec![RefKind::Empty; csize[0] * csize[1] * csize[2]],
            edit_version: vec![0; csize[0] * csize[1] * csize[2]],
            aadf: Vec::new(),
            start: BTreeMap::new(),
            segments: vec![Vec::new(); csize[0] * csize[1] * csize[2]],
        };
        for bi in 0..nb {
            let k = r.brick_key(bi);
            for i in 0..512 {
                let [x, y, z] = r.n2t[i];
                let m = content([k.x * 8 + x as i32, k.y * 8 + y as i32, k.z * 8 + z as i32]);
                r.mat[bi * 512 + i] = m;
                if m != 0 {
                    r.cnt[bi] += 1;
                }
            }
        }
        r.build_model();
        for ci in 0..r.chunk_count() {
            r.segments[ci] = r.rebuilt_segment(ci);
        }
        r
    }

    /// Index into `mat` of voxel `p`, `None` outside the extent.
    #[inline]
    pub fn vidx(&self, p: [i32; 3]) -> Option<usize> {
        let mut b = [0usize; 3];
        let mut l = [0usize; 3];
        for a in 0..3 {
            let r = p[a] as i64 - self.vmin[a] as i64;
            if r < 0 || r >= 8 * self.bsize[a] as i64 {
                return None;
            }
            b[a] = (r >> 3) as usize;
            l[a] = (r & 7) as usize;
        }
        let bi = b[0] + self.bsize[0] * (b[1] + self.bsize[1] * b[2]);
        Some(bi * 512 + self.n2f[l[0] + 8 * l[1] + 64 * l[2]])
    }

    pub fn get(&self, p: [i32; 3]) -> MaterialId {
        self.vidx(p).map_or(0, |i| self.mat[i])
    }

    pub fn chunk_count(&self) -> usize {
        self.csize[0] * self.csize[1] * self.csize[2]
    }

    pub fn brick_count(&self) -> usize {
        self.bsize[0] * self.bsize[1] * self.bsize[2]
    }

    pub fn chunk_key(&self, ci: usize) -> ChunkKey {
        let c = self.csize;
        ChunkKey::lod0(
            self.cmin[0] + (ci % c[0]) as i32,
            self.cmin[1] + ((ci / c[0]) % c[1]) as i32,
            self.cmin[2] + (ci / (c[0] * c[1])) as i32,
        )
    }

    pub fn chunk_index(&self, k: &ChunkKey) -> Option<usize> {
        let r = [k.x - self.cmin[0], k.y - self.cmin[1], k.z - self.cmin[2]];
        if (0..3).any(|a| r[a] < 0 || r[a] as usize >= self.csize[a]) {
            return None;
        }
        Some(r[0] as usize + self.csize[0] * (r[1] as usize + self.csize[1] * r[2] as usize))
    }

    pub fn brick_index(&self, k: &BrickKey) -> Option<usize> {
        let r = [k.x - self.cmin[0] * 8, k.y - self.cmin[1] * 8, k.z - self.cmin[2] * 8];
        if (0..3).any(|a| r[a] < 0 || r[a] as usize >= self.bsize[a]) {
            return None;
        }
        Some(r[0] as usize + self.bsize[0] * (r[1] as usize + self.bsize[1] * r[2] as usize))
    }

    pub fn brick_key(&self, bi: usize) -> BrickKey {
        let b = self.bsize;
        BrickKey::lod0(
            self.cmin[0] * 8 + (bi % b[0]) as i32,
            self.cmin[1] * 8 + ((bi / b[0]) % b[1]) as i32,
            self.cmin[2] * 8 + (bi / (b[0] * b[1])) as i32,
        )
    }

    /// The chunk (as a chunk index) that holds brick `bi`.
    fn chunk_of_brick(&self, bi: usize) -> usize {
        let k = self.brick_key(bi);
        self.chunk_index(&ChunkKey::lod0(k.x.div_euclid(8), k.y.div_euclid(8), k.z.div_euclid(8))).unwrap()
    }

    /// The 512 materials of a brick in N2 order.
    pub fn brick_materials(&self, k: &BrickKey) -> [MaterialId; 512] {
        match self.brick_index(k) {
            Some(bi) => self.mat[bi * 512..bi * 512 + 512].try_into().unwrap(),
            None => [0; 512],
        }
    }

    /// The bricks of a chunk as brick indices, in N2 order within the chunk.
    pub fn chunk_bricks(&self, ci: usize) -> Vec<usize> {
        let ck = self.chunk_key(ci);
        (0..512)
            .map(|i| {
                let [x, y, z] = self.n2t[i];
                self.brick_index(&BrickKey::lod0(
                    ck.x * 8 + x as i32,
                    ck.y * 8 + y as i32,
                    ck.z * 8 + z as i32,
                ))
                .unwrap()
            })
            .collect()
    }

    fn alloc_counter(&mut self) -> u32 {
        let id = self.next;
        self.next += 1;
        self.gens.push(1);
        id
    }

    /// Builder model (§4, §6): chunks in Morton order; Uniform takes 512 consecutive ids, a Node
    /// one id per non-empty brick in N2 rank order.
    fn build_model(&mut self) {
        let mut order: Vec<usize> = (0..self.chunk_count()).collect();
        order.sort_by_key(|&ci| chunk_morton(&self.chunk_key(ci)));
        for ci in order {
            let bricks = self.chunk_bricks(ci);
            let first = self.mat[bricks[0] * 512];
            let empty = bricks.iter().all(|&b| self.cnt[b] == 0);
            let uniform = first != 0
                && bricks.iter().all(|&b| self.mat[b * 512..b * 512 + 512].iter().all(|&m| m == first));
            if empty {
                self.kind[ci] = RefKind::Empty;
            } else if uniform {
                self.kind[ci] = RefKind::Uniform;
                for &b in &bricks {
                    self.ids[b] = self.alloc_counter();
                }
            } else {
                self.kind[ci] = RefKind::Node;
                for &b in &bricks {
                    if self.cnt[b] > 0 {
                        self.ids[b] = self.alloc_counter();
                    }
                }
            }
            self.edit_version[ci] = 0;
        }
        self.aadf = self.compute_aadf();
    }

    fn compute_aadf(&self) -> Vec<[u8; 6]> {
        let occ: Vec<bool> = self.kind.iter().map(|&k| k != RefKind::Empty).collect();
        aadf_build(&occ, self.csize, 15)
    }

    /// The §8 stream segment of chunk `ci`, from a from-scratch one-chunk world built by
    /// `VoxelWorld::build` over the reference content.
    fn rebuilt_segment(&self, ci: usize) -> Vec<u8> {
        let ck = self.chunk_key(ci);
        let e = Extent::from_chunks(IVec3::new(ck.x, ck.y, ck.z), [1, 1, 1]).unwrap();
        let src = |p: IVec3| self.get(p.to_array());
        VoxelWorld::build(e, &src).unwrap().content_hash_stream()
    }

    /// The §8 stream of a from-scratch rebuild (chunk segments in Morton order).
    pub fn rebuilt_stream(&self) -> Vec<u8> {
        let mut order: Vec<usize> = (0..self.chunk_count()).collect();
        order.sort_by_key(|&ci| chunk_morton(&self.chunk_key(ci)));
        order.iter().flat_map(|&ci| self.segments[ci].iter().copied()).collect()
    }

    /// The content hash of a from-scratch rebuild of the whole reference content.
    pub fn rebuilt_hash_full(&self) -> u64 {
        let extent = Extent::from_chunks(IVec3::from(self.cmin), self.csize.map(|c| c as u32)).unwrap();
        let src = |p: IVec3| self.get(p.to_array());
        VoxelWorld::build(extent, &src).unwrap().content_hash()
    }

    #[inline]
    fn set(&mut self, i: usize, m: MaterialId) {
        let bi = i / 512;
        if !self.start.contains_key(&bi) {
            let copy: [MaterialId; 512] = self.mat[bi * 512..bi * 512 + 512].try_into().unwrap();
            self.start.insert(bi, Box::new(copy));
        }
        let old = self.mat[i];
        if old == 0 && m != 0 {
            self.cnt[bi] += 1;
        } else if old != 0 && m == 0 {
            self.cnt[bi] -= 1;
        }
        self.mat[i] = m;
    }

    /// Applies one op to the dense array (membership for every voxel of the clipped AABB).
    pub fn apply_op(&mut self, op: &EditOp) {
        let shape = match op {
            EditOp::Carve { shape, .. } | EditOp::Fill { shape, .. } => *shape,
            _ => panic!("unknown op"),
        };
        let (lo, hi) = ref_aabb(&shape);
        let elo = self.vmin.map(|v| v as i64);
        let ehi = [0, 1, 2].map(|a| self.vmin[a] as i64 + 8 * self.bsize[a] as i64 - 1);
        let lo = [0, 1, 2].map(|a| lo[a].max(elo[a]));
        let hi = [0, 1, 2].map(|a| hi[a].min(ehi[a]));
        if (0..3).any(|a| lo[a] > hi[a]) {
            return;
        }
        for z in lo[2]..=hi[2] {
            for y in lo[1]..=hi[1] {
                for x in lo[0]..=hi[0] {
                    let p = [x as i32, y as i32, z as i32];
                    if !ref_inside(&shape, p) {
                        continue;
                    }
                    let i = self.vidx(p).unwrap();
                    let cur = self.mat[i];
                    match op {
                        EditOp::Carve { filter, .. } => {
                            if cur != 0 && ref_passes(filter, cur) {
                                self.set(i, 0);
                            }
                        }
                        EditOp::Fill { mat, replace, .. } => {
                            if cur != *mat && ref_passes(replace, cur) {
                                self.set(i, *mat);
                            }
                        }
                        _ => panic!("unknown op"),
                    }
                }
            }
        }
    }

    /// Applies a batch and returns the expected report and delta contents.
    pub fn apply(&mut self, ops: &[EditOp]) -> RefResult {
        self.start.clear();
        for op in ops {
            self.apply_op(op);
        }
        self.diff()
    }

    /// The bricks modified by the last batch (a superset of the changed bricks).
    pub fn touched_bricks(&self) -> Vec<usize> {
        self.start.keys().copied().collect()
    }

    /// Derives every expected list from the start copies and the current content.
    fn diff(&mut self) -> RefResult {
        let mut res = RefResult::default();
        let mut removed: BTreeMap<MaterialId, u64> = BTreeMap::new();
        let mut added: BTreeMap<MaterialId, u64> = BTreeMap::new();
        struct Ch {
            bi: usize,
            key: BrickKey,
            mask: u8,
            s_ne: bool,
            e_ne: bool,
            faces: [bool; 6],
        }
        let mut changes: Vec<Ch> = Vec::new();
        for (&bi, s) in &self.start {
            let e = &self.mat[bi * 512..bi * 512 + 512];
            if s[..] == *e {
                continue;
            }
            let mut mask = 0u8;
            let mut faces = [false; 6];
            for i in 0..512 {
                if s[i] == e[i] {
                    continue;
                }
                mask |= 1 << (i / 64);
                if s[i] != 0 {
                    *removed.entry(s[i]).or_default() += 1;
                }
                if e[i] != 0 {
                    *added.entry(e[i]).or_default() += 1;
                }
                if (s[i] == 0) != (e[i] == 0) {
                    let c = self.n2t[i];
                    for (f, face) in faces.iter_mut().enumerate() {
                        let layer = if f % 2 == 0 { 7 } else { 0 };
                        if c[f / 2] == layer {
                            *face = true;
                        }
                    }
                }
            }
            changes.push(Ch {
                bi,
                key: self.brick_key(bi),
                mask,
                s_ne: s.iter().any(|&m| m != 0),
                e_ne: self.cnt[bi] > 0,
                faces,
            });
        }
        changes.sort_by_key(|c| brick_morton(&c.key));
        res.removed = removed.into_iter().collect();
        res.added = added.into_iter().collect();
        res.changed = changes.iter().map(|c| (c.key, c.mask)).collect();
        let changed_set: BTreeSet<usize> = changes.iter().map(|c| c.bi).collect();

        // §6 commit pass model: retire, then allocate lowest-free, both in Morton order.
        for c in changes.iter().filter(|c| c.s_ne && !c.e_ne) {
            let id = self.ids[c.bi];
            res.retired.push((c.key, id));
            self.free.insert(id);
            self.ids[c.bi] = u32::MAX;
        }
        for c in changes.iter().filter(|c| !c.s_ne && c.e_ne) {
            let id = match self.free.pop_first() {
                Some(id) => id,
                None => {
                    self.gens.push(0);
                    self.next += 1;
                    self.next - 1
                }
            };
            self.gens[id as usize] = self.gens[id as usize].wrapping_add(1);
            self.ids[c.bi] = id;
            res.allocated.push((c.key, id));
        }
        for c in changes.iter().filter(|c| c.s_ne && c.e_ne) {
            let id = self.ids[c.bi] as usize;
            self.gens[id] = self.gens[id].wrapping_add(1);
        }
        for c in changes.iter().filter(|c| c.e_ne) {
            let id = self.ids[c.bi];
            res.delta_changed.push((c.key, id, self.gens[id as usize], c.mask));
        }

        // Exposure (the conservative rule of §8).
        let mut exposure: BTreeMap<(u8, u128), BrickKey> = BTreeMap::new();
        for c in &changes {
            for f in 0..6 {
                if !c.faces[f] {
                    continue;
                }
                let mut d = [0i32; 3];
                d[f / 2] = if f % 2 == 0 { 1 } else { -1 };
                let n = BrickKey::lod0(c.key.x + d[0], c.key.y + d[1], c.key.z + d[2]);
                let Some(nbi) = self.brick_index(&n) else { continue };
                if changed_set.contains(&nbi) || self.cnt[nbi] == 0 {
                    continue;
                }
                exposure.insert(brick_morton(&n), n);
            }
        }
        res.exposure_changed = exposure.values().copied().collect();
        res.exposure_ids =
            res.exposure_changed.iter().map(|k| (*k, self.ids[self.brick_index(k).unwrap()])).collect();

        // §4 representation model, once per apply from the net diff and the end content.
        let old_kind = self.kind.clone();
        let old_aadf = self.aadf.clone();
        let changed_chunks: BTreeSet<usize> = changes.iter().map(|c| self.chunk_of_brick(c.bi)).collect();
        for &ci in &changed_chunks {
            let end_empty = self.chunk_bricks(ci).iter().all(|&b| self.cnt[b] == 0);
            let (kind, ev) = match (old_kind[ci], end_empty) {
                (_, true) => (RefKind::Empty, self.edit_version[ci]),
                (RefKind::Node, false) => (RefKind::Node, self.edit_version[ci].wrapping_add(1)),
                (_, false) => (RefKind::Node, 1),
            };
            self.kind[ci] = kind;
            self.edit_version[ci] = ev;
            self.segments[ci] = self.rebuilt_segment(ci);
        }
        self.aadf = self.compute_aadf();
        let mut entries: Vec<ChunkKey> = Vec::new();
        for ci in 0..self.chunk_count() {
            let kind_changed = old_kind[ci] != self.kind[ci];
            let aadf_changed = old_kind[ci] == RefKind::Empty
                && self.kind[ci] == RefKind::Empty
                && old_aadf[ci] != self.aadf[ci];
            if kind_changed || aadf_changed {
                entries.push(self.chunk_key(ci));
            }
        }
        entries.sort_by_key(chunk_morton);
        res.changed_entries = entries;
        res
    }

    /// Asserts the world's content of the given bricks equals the reference's.
    pub fn check_bricks(&self, w: &VoxelWorld, bricks: &[usize], ctx: &str) {
        for &bi in bricks {
            let key = self.brick_key(bi);
            let got = w.brick(key).to_materials();
            let want = &self.mat[bi * 512..bi * 512 + 512];
            if got[..] != *want {
                let i = (0..512).find(|&i| got[i] != want[i]).unwrap();
                panic!("{ctx}: content mismatch in brick {key:?} at N2 {i}: got {} want {}", got[i], want[i]);
            }
        }
    }

    /// Asserts the world's content equals the reference's everywhere.
    pub fn check_content(&self, w: &VoxelWorld, ctx: &str) {
        let all: Vec<usize> = (0..self.brick_count()).collect();
        self.check_bricks(w, &all, ctx);
    }

    /// Asserts the world's kinds, `edit_version`s (read from the serialised blob), AADF nibbles
    /// and ids equal the reference's. Blobs of the chunks in `strict` are also decoded strictly.
    pub fn check_entries(&self, w: &VoxelWorld, strict: &dyn Fn(usize) -> bool, ctx: &str) {
        for ci in 0..self.chunk_count() {
            let ck = self.chunk_key(ci);
            let e = w.chunk_entry(ck).expect("chunk in extent");
            assert_eq!(RefKind::of(e.kind()), self.kind[ci], "{ctx}: kind of {ck:?}");
            match e.value() {
                EntryValue::Empty(d) => assert_eq!(d, self.aadf[ci], "{ctx}: AADF of {ck:?}"),
                EntryValue::Uniform { base, .. } => {
                    for (i, &b) in self.chunk_bricks(ci).iter().enumerate() {
                        assert_eq!(
                            base.0 + i as u32,
                            self.ids[b],
                            "{ctx}: uniform id of brick {i} of {ck:?}"
                        );
                    }
                }
                EntryValue::Node { .. } => {
                    let node = w.chunk_node(ck).unwrap();
                    let blob = node.blob();
                    let ev = u32::from_le_bytes(blob[8..12].try_into().unwrap());
                    assert_eq!(ev, self.edit_version[ci], "{ctx}: edit_version of {ck:?}");
                    if strict(ci) {
                        let d = vx_voxel::ChunkNode::decode(blob).expect("store blobs decode strictly");
                        assert_eq!(d.blob(), blob, "{ctx}: blob round trip of {ck:?}");
                    }
                    let mut rank = 0;
                    for (i, &b) in self.chunk_bricks(ci).iter().enumerate() {
                        if node.masks().is_nonempty(i) {
                            assert_eq!(
                                node.brick_ids()[rank],
                                BrickId(self.ids[b]),
                                "{ctx}: id of brick {i} of {ck:?}"
                            );
                            rank += 1;
                        } else {
                            assert_eq!(
                                self.ids[b],
                                u32::MAX,
                                "{ctx}: empty brick {i} of {ck:?} has a reference id"
                            );
                        }
                    }
                }
                other => panic!("{ctx}: unexpected entry {other:?}"),
            }
        }
    }

    /// Asserts the world's §8 stream equals the from-scratch rebuild's and its hash equals the
    /// XXH64 of that stream.
    pub fn check_hash(&self, w: &VoxelWorld, ctx: &str) {
        let want = self.rebuilt_stream();
        let got = w.content_hash_stream();
        assert!(got == want, "{ctx}: logical stream differs from the rebuild's");
        let mut h = StableHasher::new();
        h.write(&want);
        assert_eq!(w.content_hash(), h.finish(), "{ctx}: content_hash");
    }

    /// Every check.
    pub fn check_world(&self, w: &VoxelWorld, ctx: &str) {
        self.check_content(w, ctx);
        self.check_entries(w, &|_| true, ctx);
        self.check_hash(w, ctx);
    }
}

/// Asserts an apply result equals the reference's expectations.
pub fn check_result(res: &vx_voxel::ApplyResult, want: &RefResult, tick: u64, ctx: &str) {
    let r = &res.report;
    assert_eq!(r.tick, tick, "{ctx}: tick");
    assert_eq!(r.removed, want.removed, "{ctx}: removed");
    assert_eq!(r.added, want.added, "{ctx}: added");
    let changed: Vec<(BrickKey, u8)> = r.changed.iter().map(|c| (c.key, c.block_mask)).collect();
    assert_eq!(changed, want.changed, "{ctx}: changed");
    assert_eq!(r.exposure_changed, want.exposure_changed, "{ctx}: exposure_changed");
    let d = res.delta.for_vx_epoch_only();
    let dc: Vec<(BrickKey, u32, u16, u8)> =
        d.changed.iter().map(|c| (c.key, c.id.0, c.generation, c.block_mask)).collect();
    assert_eq!(dc, want.delta_changed, "{ctx}: delta.changed");
    let ret: Vec<(BrickKey, u32)> = d.retired.iter().map(|&(k, id)| (k, id.0)).collect();
    assert_eq!(ret, want.retired, "{ctx}: delta.retired");
    let al: Vec<(BrickKey, u32)> = d.allocated.iter().map(|&(k, id)| (k, id.0)).collect();
    assert_eq!(al, want.allocated, "{ctx}: delta.allocated");
    let ex: Vec<(BrickKey, u32)> = d.exposure_changed.iter().map(|&(k, id)| (k, id.0)).collect();
    assert_eq!(ex, want.exposure_ids, "{ctx}: delta.exposure_changed");
    assert_eq!(d.changed_entries, &want.changed_entries[..], "{ctx}: delta.changed_entries");
}

// ------------------------------------------------------------------------------------------------
// Random ops.

/// Parameters of the random op generator.
#[derive(Clone, Copy, Debug)]
pub struct OpGen {
    pub vmin: [i32; 3],
    pub vmax: [i32; 3], // inclusive
}

impl OpGen {
    pub fn for_extent(e: &Extent) -> OpGen {
        OpGen { vmin: e.min_voxel().to_array(), vmax: e.max_voxel().to_array() }
    }

    fn point(&self, rng: &mut Rng) -> [i32; 3] {
        let mut p = [0i32; 3];
        let mode = rng.below_u32(100);
        for a in 0..3 {
            let (lo, hi) = (self.vmin[a], self.vmax[a]);
            p[a] = match mode {
                0..60 => rng.range_i32(lo - 24, hi + 25),
                60..85 => {
                    // Near a chunk boundary (multiple of 64), incl. the extent faces.
                    let c = rng.range_i32(lo.div_euclid(64), hi.div_euclid(64) + 2) * 64;
                    c + rng.range_i32(-5, 6)
                }
                85..95 => {
                    let c = rng.range_i32(lo.div_euclid(8), hi.div_euclid(8) + 2) * 8;
                    c + rng.range_i32(-2, 3)
                }
                _ => {
                    // Far outside or straddling an extent face.
                    if rng.next_bool() { lo - rng.range_i32(0, 90) } else { hi + rng.range_i32(0, 90) }
                }
            };
        }
        p
    }

    fn radius_vox(rng: &mut Rng) -> i64 {
        match rng.below_u32(1000) {
            0..750 => rng.range_i64(0, 5),
            750..960 => rng.range_i64(5, 16),
            960..997 => rng.range_i64(16, 40),
            _ => rng.range_i64(40, 80),
        }
    }

    fn filter(rng: &mut Rng) -> MatFilter {
        let set = |rng: &mut Rng| MatSet::new((0..1 + rng.below_u32(4)).map(|_| rng.below_u32(9) as u16));
        match rng.below_u32(4) {
            0 | 1 => MatFilter::Any,
            2 => MatFilter::Only(set(rng)),
            _ => MatFilter::Except(set(rng)),
        }
    }

    fn material(rng: &mut Rng) -> MaterialId {
        match rng.below_u32(100) {
            0..85 => 1 + rng.below_u32(8) as u16,
            85..95 => 9 + rng.below_u32(56) as u16,
            _ => 65 + rng.below_u32(636) as u16,
        }
    }

    pub fn shape(&self, rng: &mut Rng) -> Shape {
        let p = self.point(rng);
        let q8 = |v: i32, rng: &mut Rng| v as i64 * 256 + rng.range_i64(0, 256);
        match rng.below_u32(100) {
            0..45 => {
                let c = vx_core::I64Vec3::new(q8(p[0], rng), q8(p[1], rng), q8(p[2], rng));
                let r = Self::radius_vox(rng) * 256 + rng.range_i64(0, 256);
                Shape::sphere(c, r).unwrap()
            }
            45..70 => {
                let a = vx_core::I64Vec3::new(q8(p[0], rng), q8(p[1], rng), q8(p[2], rng));
                let span = Self::radius_vox(rng) * 2 + 8;
                let b = a + vx_core::I64Vec3::new(
                    rng.range_i64(-span, span + 1) * 256 + rng.range_i64(0, 256),
                    rng.range_i64(-span, span + 1) * 256 + rng.range_i64(0, 256),
                    rng.range_i64(-span, span + 1) * 256 + rng.range_i64(0, 256),
                );
                let r = (Self::radius_vox(rng) / 2) * 256 + rng.range_i64(0, 256);
                Shape::capsule(a, b, r).unwrap()
            }
            _ => {
                let r = Self::radius_vox(rng) as i32;
                let lo = IVec3::new(
                    p[0] - rng.range_i32(0, r + 1),
                    p[1] - rng.range_i32(0, r + 1),
                    p[2] - rng.range_i32(0, r + 1),
                );
                let hi = IVec3::new(
                    p[0] + 1 + rng.range_i32(0, r + 1),
                    p[1] + 1 + rng.range_i32(0, r + 1),
                    p[2] + 1 + rng.range_i32(0, r + 1),
                );
                Shape::voxel_box(lo, hi).unwrap()
            }
        }
    }

    /// One random op (mix of shapes, sizes, filters, materials).
    pub fn op(&self, rng: &mut Rng) -> EditOp {
        let shape = self.shape(rng);
        if rng.next_bool() {
            EditOp::carve(shape, Self::filter(rng))
        } else {
            EditOp::fill(shape, Self::material(rng), Self::filter(rng)).unwrap()
        }
    }

    /// A whole-chunk Carve or Fill aligned to a random chunk of the extent.
    pub fn chunk_op(&self, rng: &mut Rng) -> EditOp {
        let c = [0, 1, 2]
            .map(|a| rng.range_i32(self.vmin[a].div_euclid(64), self.vmax[a].div_euclid(64) + 1) * 64);
        let shape = Shape::voxel_box(IVec3::from(c), IVec3::from(c) + IVec3::splat(64)).unwrap();
        if rng.next_bool() {
            EditOp::carve(shape, MatFilter::Any)
        } else {
            EditOp::fill(shape, 1 + rng.below_u32(8) as u16, MatFilter::Any).unwrap()
        }
    }

    /// `n` single-voxel fills with distinct materials inside one random brick of the extent
    /// (drives palettes past 255 entries into raw mode).
    pub fn speckle_burst(&self, rng: &mut Rng, n: usize) -> Vec<EditOp> {
        let b =
            [0, 1, 2].map(|a| rng.range_i32(self.vmin[a].div_euclid(8), self.vmax[a].div_euclid(8) + 1) * 8);
        let base = 1000 + rng.below_u32(20_000) as u16;
        (0..n)
            .map(|k| {
                let p = IVec3::new(
                    b[0] + rng.range_i32(0, 8),
                    b[1] + rng.range_i32(0, 8),
                    b[2] + rng.range_i32(0, 8),
                );
                EditOp::fill(Shape::voxel_box(p, p + IVec3::ONE).unwrap(), base + k as u16, MatFilter::Any)
                    .unwrap()
            })
            .collect()
    }

    /// A batch: mostly random ops; 1 % whole-chunk ops; 0.2 % speckle bursts of 450 single-voxel
    /// fills with distinct materials in one brick (when the batch has room for one).
    pub fn batch(&self, rng: &mut Rng, len: usize) -> Vec<EditOp> {
        let mut v = Vec::with_capacity(len);
        while v.len() < len {
            match rng.below_u32(1000) {
                0..10 => v.push(self.chunk_op(rng)),
                10..12 if len - v.len() >= 450 => v.extend(self.speckle_burst(rng, 450)),
                _ => v.push(self.op(rng)),
            }
        }
        v.truncate(len);
        v
    }
}

/// The terrain used by the gate-1 world: Uniform bottom layer (y < 0, stone 1), mixed surface
/// layer (dirt, grass, ores), a pillar reaching into the top layer, Empty sky.
pub fn terrain(p: [i32; 3]) -> MaterialId {
    let [x, y, z] = p;
    let h = 20 + ((x * 7 + z * 13).rem_euclid(23) - 11) / 2 + ((x / 9 + z / 7).rem_euclid(5));
    let pillar = (x - 30).abs() <= 3 && (z - 40).abs() <= 3 && y < 100;
    if y < 0 {
        return 1;
    }
    if pillar {
        return 5;
    }
    if y < h - 6 {
        let ore = ((x * 31 + y * 17 + z * 7).rem_euclid(97)) == 0;
        if ore { 4 } else { 1 }
    } else if y < h {
        2
    } else if y == h {
        3
    } else {
        0
    }
}
