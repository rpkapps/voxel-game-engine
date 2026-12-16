//! Side structures of modes C and A, built deterministically from the read-only view
//! (`docs/research/prototypes/proto-synthesis/aadf_vs_masks/src/main.rs`).
//!
//! * **C** ([`ChunkCubes`]): per Empty chunk, the Chebyshev radius `r ≤ 15`: the largest `r` such
//!   that the cube `[c − r, c + r]³`, clipped to the extent, contains only Empty chunks
//!   (the prototype's `ccheb`).
//! * **A** ([`SectorAccel`], report 02's layout): 32³-voxel sectors with a 6 × 5-bit AADF
//!   (cap 31, `aadf_build(socc, ., 31)`), a brick AADF with cap 3 (`aadf_build(bocc, ., 3)`,
//!   clamped to the brick's sector at traversal), and a 4³ cell mask (2³ voxels per cell) per
//!   brick.
//!
//! In M1 these are **rebuilt, not kept up to date**: a structure describes the view as it was
//! when built, and must be rebuilt after any edit (the README says so). Chunk entries of kind 3
//! count as occupied, so no box ever skips through them.

use vx_voxel::aadf::Sat;
use vx_voxel::n2::{n2, n2_inv};
use vx_voxel::node::BRICK_REF_UNIFORM;
use vx_voxel::{ChunkKey, EntryValue, Extent, VoxelGridView};

/// Cap of the chunk Chebyshev radius (mode C).
pub const CHEB_CAP: i32 = 15;
/// Cap of the sector AADF (mode A, 5 bits per face).
pub const SECTOR_CAP: i32 = 31;
/// Cap of the brick AADF (mode A, 2 bits per face).
pub const BRICK_CAP: i32 = 3;

/// The prototype's sequential greedy growth (`aadf_build`'s inner loop) for the empty cell `c`
/// of a grid with `dims` cells per axis: rounds until nothing grows; in each round the faces
/// +x, −x, +y, −y, +z, −z one at a time, each one-cell slab taken from the box as grown so
/// far; a face grows iff its slab lies inside the grid, keeps the face within `cap` of `c`, and
/// `empty(lo, hi)` says the inclusive slab `[lo, hi]` holds no occupied cell. Returns the face
/// distances `[+x, −x, +y, −y, +z, −z]`.
pub fn greedy_aadf(
    c: [i32; 3],
    dims: [i32; 3],
    cap: i32,
    empty: impl Fn([i32; 3], [i32; 3]) -> bool,
) -> [u8; 6] {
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
                if empty(l2, h2) {
                    if s == 0 {
                        hi[a] += 1;
                    } else {
                        lo[a] -= 1;
                    }
                    grew = true;
                }
            }
        }
    }
    [
        (hi[0] - c[0]) as u8,
        (c[0] - lo[0]) as u8,
        (hi[1] - c[1]) as u8,
        (c[1] - lo[1]) as u8,
        (hi[2] - c[2]) as u8,
        (c[2] - lo[2]) as u8,
    ]
}

#[inline]
fn lin(c: [usize; 3], d: [usize; 3]) -> usize {
    c[0] + d[0] * (c[1] + d[1] * c[2])
}

fn extent_dims(e: &Extent) -> ([i64; 3], [usize; 3]) {
    let m = e.min_chunk();
    let s = e.size_chunks();
    ([m.x as i64, m.y as i64, m.z as i64], [s[0] as usize, s[1] as usize, s[2] as usize])
}

/// Whether a chunk is occupied for the side structures (anything but an Empty entry).
fn chunk_occupied<V: VoxelGridView + ?Sized>(view: &V, key: ChunkKey) -> bool {
    !matches!(view.entry(key).map(|e| e.value()), Some(EntryValue::Empty(_)) | None)
}

/// Mode C's side structure: the Chebyshev radius of every Empty chunk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkCubes {
    min_chunk: [i64; 3],
    dims: [usize; 3],
    radius: Vec<u8>,
}

impl ChunkCubes {
    /// Builds the radii from the view (the prototype's `ccheb` loop over a summed-area table of
    /// chunk occupancy).
    pub fn build<V: VoxelGridView + ?Sized>(view: &V) -> ChunkCubes {
        let extent = view.extent();
        let (min_chunk, dims) = extent_dims(&extent);
        let n = dims[0] * dims[1] * dims[2];
        let occ: Vec<bool> = (0..n).map(|i| chunk_occupied(view, extent.chunk_at(i))).collect();
        let sat = Sat::new(&occ, dims);
        let di = dims.map(|d| d as i32);
        let mut radius = vec![0u8; n];
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let i = lin([x, y, z], dims);
                    if occ[i] {
                        continue;
                    }
                    let c = [x as i32, y as i32, z as i32];
                    let mut r = 0i32;
                    while r < CHEB_CAP {
                        let rr = r + 1;
                        let lo = [0, 1, 2].map(|a| (c[a] - rr).max(0));
                        let hi = [0, 1, 2].map(|a| (c[a] + rr).min(di[a] - 1));
                        if sat.sum(lo, hi) != 0 {
                            break;
                        }
                        r = rr;
                    }
                    radius[i] = r as u8;
                }
            }
        }
        ChunkCubes { min_chunk, dims, radius }
    }

    /// The radius of the Empty chunk with absolute chunk coordinates `c` (inside the extent).
    #[inline]
    pub fn radius(&self, c: [i64; 3]) -> u8 {
        let r = [0, 1, 2].map(|a| (c[a] - self.min_chunk[a]) as usize);
        self.radius[lin(r, self.dims)]
    }
}

/// Packs six distances of `bits` bits each (face j at bit `bits·j`).
#[inline]
fn pack(d: [u8; 6], bits: u32) -> u32 {
    d.iter().enumerate().fold(0u32, |acc, (j, &v)| acc | (v as u32) << (bits * j as u32))
}

/// Unpacks six distances of `bits` bits each.
#[inline]
pub fn unpack(p: u32, bits: u32) -> [u8; 6] {
    let mask = (1u32 << bits) - 1;
    core::array::from_fn(|j| ((p >> (bits * j as u32)) & mask) as u8)
}

/// Mode A's side structures (report 02 §6.1–6.2 as ported in `aadf_vs_masks`, mode 4).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectorAccel {
    min_chunk: [i64; 3],
    cdims: [usize; 3],
    sdims: [usize; 3],
    socc: Vec<bool>,
    /// Per sector: the 6 × 5-bit AADF (meaningful for empty sectors).
    saadf: Vec<u32>,
    /// Per sector: index into `brick_aadf`, `u32::MAX` for empty sectors.
    brick_slot: Vec<u32>,
    /// Per non-empty sector: the 6 × 2-bit brick AADF of its 64 bricks (`x + 4y + 16z`), as built
    /// over the whole brick grid with cap 3 (not yet clamped to the sector).
    brick_aadf: Vec<[u16; 64]>,
    /// Per chunk: index of its first cell mask in `cell_masks`, `u32::MAX` if not a Node.
    cell_base: Vec<u32>,
    /// Per Node chunk, per non-empty brick in rank order: the 4³ cell mask (bit
    /// `cx + 4cy + 16cz` set iff the 2³ cell has a non-empty voxel); all ones for full and
    /// inline-uniform bricks.
    cell_masks: Vec<u64>,
}

/// The 4³ cell mask of a brick from its N2 occupancy.
pub fn cell_mask_of(occ: &[u64; 8]) -> u64 {
    let mut m = 0u64;
    for (w, &word) in occ.iter().enumerate() {
        let mut bits = word;
        while bits != 0 {
            let i = w * 64 + bits.trailing_zeros() as usize;
            bits &= bits - 1;
            let [x, y, z] = n2_inv(i);
            m |= 1u64 << ((x >> 1) + 4 * (y >> 1) + 16 * (z >> 1));
        }
    }
    m
}

impl SectorAccel {
    /// Builds every structure from the view.
    pub fn build<V: VoxelGridView + ?Sized>(view: &V) -> SectorAccel {
        let extent = view.extent();
        let (min_chunk, cdims) = extent_dims(&extent);
        let nchunks = cdims[0] * cdims[1] * cdims[2];
        let sdims = cdims.map(|d| 2 * d);
        let bdims = cdims.map(|d| 8 * d);
        let nsec = sdims[0] * sdims[1] * sdims[2];

        // Sector occupancy: a sector is the N2 block of 4³ bricks = one word of the node mask.
        let mut socc = vec![false; nsec];
        let mut cell_base = vec![u32::MAX; nchunks];
        let mut cell_masks = Vec::new();
        for (ci, base) in cell_base.iter_mut().enumerate() {
            let key = extent.chunk_at(ci);
            let cr = [
                (key.x as i64 - min_chunk[0]) as usize,
                (key.y as i64 - min_chunk[1]) as usize,
                (key.z as i64 - min_chunk[2]) as usize,
            ];
            let value = view.entry(key).expect("chunk inside the extent").value();
            for sz in 0..2 {
                for sy in 0..2 {
                    for sx in 0..2 {
                        let occupied = match value {
                            EntryValue::Empty(_) => false,
                            EntryValue::Uniform { .. } | EntryValue::NotResident => true,
                            EntryValue::Node { node_ref } => {
                                view.node(node_ref).masks.nonempty[sx + 2 * sz + 4 * sy] != 0
                            }
                        };
                        let s = [2 * cr[0] + sx, 2 * cr[1] + sy, 2 * cr[2] + sz];
                        socc[lin(s, sdims)] = occupied;
                    }
                }
            }
            if let EntryValue::Node { node_ref } = value {
                let node = view.node(node_ref);
                *base = u32::try_from(cell_masks.len()).expect("cell mask table below 2^32 entries");
                for &br in node.brick_ref {
                    let m = if br & BRICK_REF_UNIFORM != 0 {
                        !0u64
                    } else {
                        let p = view.payload(node_ref, br);
                        if p.is_full() { !0u64 } else { cell_mask_of(&p.occupancy()) }
                    };
                    cell_masks.push(m);
                }
            }
        }

        // Sector AADF, cap 31.
        let sat = Sat::new(&socc, sdims);
        let sd = sdims.map(|d| d as i32);
        let mut saadf = vec![0u32; nsec];
        for z in 0..sdims[2] {
            for y in 0..sdims[1] {
                for x in 0..sdims[0] {
                    let i = lin([x, y, z], sdims);
                    if !socc[i] {
                        let d = greedy_aadf([x as i32, y as i32, z as i32], sd, SECTOR_CAP, |l, h| {
                            sat.sum(l, h) == 0
                        });
                        saadf[i] = pack(d, 5);
                    }
                }
            }
        }

        // Brick AADF, cap 3, for the bricks of non-empty sectors. A brick's greedy box depends only
        // on bricks within ±3 of it, so each sector's bricks are grown on a local summed-area
        // table over the sector's bricks ±3, with the global grid's bounds: the same result as
        // `aadf_build` over the whole brick grid.
        let bd = bdims.map(|d| d as i32);
        let brick_occ = |b: [i32; 3]| -> bool {
            let c = [0, 1, 2].map(|a| b[a] >> 3);
            let key = ChunkKey::lod0(
                (c[0] as i64 + min_chunk[0]) as i32,
                (c[1] as i64 + min_chunk[1]) as i32,
                (c[2] as i64 + min_chunk[2]) as i32,
            );
            match view.entry(key).expect("brick inside the extent").value() {
                EntryValue::Empty(_) => false,
                EntryValue::Uniform { .. } | EntryValue::NotResident => true,
                EntryValue::Node { node_ref } => view.node(node_ref).masks.is_nonempty(n2(
                    (b[0] & 7) as usize,
                    (b[1] & 7) as usize,
                    (b[2] & 7) as usize,
                )),
            }
        };
        let mut brick_slot = vec![u32::MAX; nsec];
        let mut brick_aadf = Vec::new();
        for z in 0..sdims[2] {
            for y in 0..sdims[1] {
                for x in 0..sdims[0] {
                    let si = lin([x, y, z], sdims);
                    if !socc[si] {
                        continue;
                    }
                    let s0 = [4 * x as i32, 4 * y as i32, 4 * z as i32];
                    let wlo = [0, 1, 2].map(|a| (s0[a] - BRICK_CAP).max(0));
                    let whi = [0, 1, 2].map(|a| (s0[a] + 3 + BRICK_CAP).min(bd[a] - 1));
                    let wd = [0, 1, 2].map(|a| (whi[a] - wlo[a] + 1) as usize);
                    let mut wocc = vec![false; wd[0] * wd[1] * wd[2]];
                    for wz in 0..wd[2] {
                        for wy in 0..wd[1] {
                            for wx in 0..wd[0] {
                                let b = [wlo[0] + wx as i32, wlo[1] + wy as i32, wlo[2] + wz as i32];
                                wocc[lin([wx, wy, wz], wd)] = brick_occ(b);
                            }
                        }
                    }
                    let wsat = Sat::new(&wocc, wd);
                    let mut block = [0u16; 64];
                    for lz in 0..4 {
                        for ly in 0..4 {
                            for lx in 0..4 {
                                let b = [s0[0] + lx, s0[1] + ly, s0[2] + lz];
                                let wb = [0, 1, 2].map(|a| (b[a] - wlo[a]) as usize);
                                if wocc[lin(wb, wd)] {
                                    continue;
                                }
                                let d = greedy_aadf(b, bd, BRICK_CAP, |l, h| {
                                    let l = [0, 1, 2].map(|a| l[a] - wlo[a]);
                                    let h = [0, 1, 2].map(|a| h[a] - wlo[a]);
                                    wsat.sum(l, h) == 0
                                });
                                block[(lx + 4 * ly + 16 * lz) as usize] = pack(d, 2) as u16;
                            }
                        }
                    }
                    brick_slot[si] =
                        u32::try_from(brick_aadf.len()).expect("fewer than 2^32 non-empty sectors");
                    brick_aadf.push(block);
                }
            }
        }
        SectorAccel { min_chunk, cdims, sdims, socc, saadf, brick_slot, brick_aadf, cell_base, cell_masks }
    }

    /// The sector (relative to the extent's first sector) of LOD-0 voxel `v` inside the extent.
    #[inline]
    pub fn sector_of(&self, v: [i64; 3]) -> [usize; 3] {
        [0, 1, 2].map(|a| ((v[a] >> 5) - 2 * self.min_chunk[a]) as usize)
    }

    /// Whether a sector (relative coordinates) holds a non-empty brick.
    #[inline]
    pub fn sector_occupied(&self, s: [usize; 3]) -> bool {
        self.socc[lin(s, self.sdims)]
    }

    /// The AADF `[+x, −x, +y, −y, +z, −z]` of an empty sector, in sectors.
    #[inline]
    pub fn sector_aadf(&self, s: [usize; 3]) -> [u8; 6] {
        unpack(self.saadf[lin(s, self.sdims)], 5)
    }

    /// The (unclamped) cap-3 AADF of an empty brick in a non-empty sector, in bricks; `babs` is
    /// the brick's absolute coordinate (`voxel >> 3`), inside the extent.
    #[inline]
    pub fn brick_aadf(&self, babs: [i64; 3]) -> [u8; 6] {
        let b = [0, 1, 2].map(|a| (babs[a] - 8 * self.min_chunk[a]) as usize);
        let s = b.map(|v| v >> 2);
        let slot = self.brick_slot[lin(s, self.sdims)];
        debug_assert_ne!(slot, u32::MAX, "brick AADF asked for an empty sector");
        let l = (b[0] & 3) + 4 * (b[1] & 3) + 16 * (b[2] & 3);
        unpack(self.brick_aadf[slot as usize][l] as u32, 2)
    }

    /// The 4³ cell mask of the non-empty brick with `rank` in the Node chunk `c` (absolute chunk
    /// coordinates).
    #[inline]
    pub fn cell_mask(&self, c: [i64; 3], rank: usize) -> u64 {
        let r = [0, 1, 2].map(|a| (c[a] - self.min_chunk[a]) as usize);
        let base = self.cell_base[lin(r, self.cdims)];
        debug_assert_ne!(base, u32::MAX, "cell mask asked for a chunk that is not a Node");
        self.cell_masks[base as usize + rank]
    }

    /// Sectors per axis.
    pub fn sector_dims(&self) -> [usize; 3] {
        self.sdims
    }

    /// Number of non-empty sectors (each has a brick AADF block).
    pub fn occupied_sectors(&self) -> usize {
        self.brick_aadf.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pack_round_trip() {
        let d = [31, 0, 17, 5, 30, 1];
        assert_eq!(unpack(pack(d, 5), 5), d);
        let d = [3, 0, 2, 1, 3, 3];
        assert_eq!(unpack(pack(d, 2), 2), d);
        assert!(pack([31; 6], 5) < 1 << 30);
        assert!(pack([3; 6], 2) < 1 << 12);
    }

    #[test]
    fn cell_mask_of_single_voxels() {
        for i in 0..512 {
            let mut occ = [0u64; 8];
            occ[i >> 6] = 1 << (i & 63);
            let [x, y, z] = n2_inv(i);
            assert_eq!(cell_mask_of(&occ), 1u64 << ((x >> 1) + 4 * (y >> 1) + 16 * (z >> 1)));
        }
        assert_eq!(cell_mask_of(&[!0u64; 8]), !0u64);
    }

    #[test]
    fn greedy_on_an_empty_grid_is_capped_by_grid_and_cap() {
        let d = greedy_aadf([2, 0, 7], [10, 1, 40], 3, |_, _| true);
        assert_eq!(d, [3, 2, 0, 0, 3, 3]);
        let d = greedy_aadf([0, 0, 0], [100, 100, 100], 31, |_, _| true);
        assert_eq!(d, [31, 0, 31, 0, 31, 0]);
    }
}
