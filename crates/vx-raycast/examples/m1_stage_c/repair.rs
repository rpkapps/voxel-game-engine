//! DS5-style repair cost in deterministic units (B-AADF-1).
//!
//! **Workload.** DS5 (report 07 §2.1) is a storm of 10 blasts per second at r = 1 m for 60 s:
//! 600 sphere carves of radius 40 voxels (`MatFilter::Any`), one `VoxelWorld::apply` per blast
//! (at 60 Hz a blast every 6 ticks). Blast `i` hits the topmost non-empty voxel of a column drawn
//! uniformly (`vx_core::Rng::new(seed, i, 0)`) from the 1024 × 1024-voxel square at the
//! extent's centre (clipped to the extent); a column without a voxel is skipped.
//!
//! **Mode B.** `WorkMeter` of each apply (vx-voxel: the chunk AADF upkeep of ADR 0020 §5 and
//! the edit counters).
//!
//! **Mode A.** The exact repair of its side structures (`vx_raycast::SectorAccel`), counted:
//!
//! * sectors (32³): occupancy from the changed bricks; the sector SAT updated from the lowest
//!   changed sector corner (`Sat::update`, cells written); every Empty sector entry within ±31 of
//!   a sector that became empty, and every Empty sector whose stored box contains a sector that
//!   became non-empty, regrown with cap 31 (entries, slab tests);
//! * bricks (8³) of occupied sectors: every Empty brick within ±3 of a brick that became empty
//!   (or whose stored box contains a brick that became non-empty), and every Empty brick of a
//!   sector that became non-empty, regrown with cap 3 on its sector's local SAT window
//!   (sector ± 3 bricks, as `SectorAccel::build` does): window SAT cells once per affected
//!   sector, entries, slab tests;
//! * cell masks: one per changed brick that keeps a payload; plus the rank-ordered cell mask
//!   array rewritten for every node whose brick set changed (entries rewritten).
//!
//! The repaired structures are compared with `SectorAccel::build` on the world after the storm
//! (sectors everywhere; bricks inside the tracked region around the blast square).
//!
//! Carving never makes a brick or sector non-empty, so DS5 exercises only the "became empty"
//! rules; the "became non-empty" rules are implemented and covered by the unit test's fills.

use crate::record::num;
use crate::views::top_voxel;
use std::cell::Cell;
use std::collections::BTreeSet;
use vx_bench::json::{Json, ObjBuilder};
use vx_core::{I64Vec3, IVec3, Rng};
use vx_raycast::SectorAccel;
use vx_raycast::side::{BRICK_CAP, SECTOR_CAP, greedy_aadf};
use vx_voxel::aadf::{Sat, box_contains};
use vx_voxel::n2::n2;
use vx_voxel::{ChunkKey, EditOp, EntryValue, MatFilter, Shape, VoxelGridView, VoxelWorld, WorkMeter};

/// DS5's blast radius in voxels (1 m).
pub const DS5_RADIUS: i64 = 40;
/// DS5's blast count (10 per second for 60 s).
pub const DS5_BLASTS: u64 = 600;
/// Side of the blast square in voxels.
pub const DS5_SQUARE: i32 = 1024;

fn lin(c: [i64; 3], d: [i64; 3]) -> usize {
    (c[0] + d[0] * (c[1] + d[1] * c[2])) as usize
}

fn coords(i: usize, d: [i64; 3]) -> [i64; 3] {
    let i = i as i64;
    [i % d[0], (i / d[0]) % d[1], i / (d[0] * d[1])]
}

/// Greedy growth with counted slab tests.
fn grow(
    c: [i64; 3],
    dims: [i64; 3],
    cap: i32,
    empty: impl Fn([i32; 3], [i32; 3]) -> bool,
    tests: &mut u64,
) -> [u8; 6] {
    let n = Cell::new(0u64);
    let d = greedy_aadf(c.map(|x| x as i32), dims.map(|x| x as i32), cap, |l, h| {
        n.set(n.get() + 1);
        empty(l, h)
    });
    *tests += n.get();
    d
}

/// Mode A's repair counters of one blast.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ACounts {
    /// Sectors that became empty.
    pub sectors_became_empty: u64,
    /// Sectors that became non-empty.
    pub sectors_became_nonempty: u64,
    /// Sector SAT cells written.
    pub sector_sat_cells: u64,
    /// Sector entries regrown.
    pub sector_entries: u64,
    /// Sector slab tests.
    pub sector_slab_tests: u64,
    /// Bricks that became empty.
    pub bricks_became_empty: u64,
    /// Bricks that became non-empty.
    pub bricks_became_nonempty: u64,
    /// Brick window SAT cells built.
    pub brick_sat_cells: u64,
    /// Brick entries regrown.
    pub brick_entries: u64,
    /// Brick slab tests.
    pub brick_slab_tests: u64,
    /// Cell masks recomputed.
    pub cell_masks: u64,
    /// Cell mask array entries rewritten (rank shifts).
    pub cell_mask_rank_rewrites: u64,
}

impl ACounts {
    const NAMES: [&'static str; 12] = [
        "sectors_became_empty",
        "sectors_became_nonempty",
        "sector_sat_cells",
        "sector_entries",
        "sector_slab_tests",
        "bricks_became_empty",
        "bricks_became_nonempty",
        "brick_sat_cells",
        "brick_entries",
        "brick_slab_tests",
        "cell_masks",
        "cell_mask_rank_rewrites",
    ];
    fn values(&self) -> [u64; 12] {
        [
            self.sectors_became_empty,
            self.sectors_became_nonempty,
            self.sector_sat_cells,
            self.sector_entries,
            self.sector_slab_tests,
            self.bricks_became_empty,
            self.bricks_became_nonempty,
            self.brick_sat_cells,
            self.brick_entries,
            self.brick_slab_tests,
            self.cell_masks,
            self.cell_mask_rank_rewrites,
        ]
    }

    /// Adds another blast's counts.
    #[cfg(test)]
    pub fn add(&mut self, o: &ACounts) {
        let (a, b) = (self.values(), o.values());
        let v: [u64; 12] = std::array::from_fn(|k| a[k] + b[k]);
        *self = ACounts {
            sectors_became_empty: v[0],
            sectors_became_nonempty: v[1],
            sector_sat_cells: v[2],
            sector_entries: v[3],
            sector_slab_tests: v[4],
            bricks_became_empty: v[5],
            bricks_became_nonempty: v[6],
            brick_sat_cells: v[7],
            brick_entries: v[8],
            brick_slab_tests: v[9],
            cell_masks: v[10],
            cell_mask_rank_rewrites: v[11],
        };
    }
}

/// Mode A's side structures as the repair maintains them.
pub struct RepairA {
    min_brick: [i64; 3],
    sdims: [i64; 3],
    socc: Vec<bool>,
    ssat: Sat,
    saadf: Vec<[u8; 6]>,
    bdims: [i64; 3],
    /// Tracked brick region, global brick coordinates relative to the extent's first brick.
    rlo: [i64; 3],
    rdims: [i64; 3],
    bocc: Vec<bool>,
    baadf: Vec<[u8; 6]>,
}

fn brick_nonempty<V: VoxelGridView + ?Sized>(view: &V, b: [i64; 3]) -> bool {
    let key = ChunkKey::lod0((b[0] >> 3) as i32, (b[1] >> 3) as i32, (b[2] >> 3) as i32);
    match view.entry(key).map(|e| e.value()) {
        None | Some(EntryValue::Empty(_)) => false,
        Some(EntryValue::Uniform { .. } | EntryValue::NotResident) => true,
        Some(EntryValue::Node { node_ref }) => view.node(node_ref).masks.is_nonempty(n2(
            (b[0] & 7) as usize,
            (b[1] & 7) as usize,
            (b[2] & 7) as usize,
        )),
    }
}

impl RepairA {
    /// Copies the structures of `sa` (built from `world`), tracking bricks in `[rlo, rhi]`
    /// (absolute brick coordinates, clipped to the extent).
    pub fn new(world: &VoxelWorld, sa: &SectorAccel, rlo: [i64; 3], rhi: [i64; 3]) -> RepairA {
        let e = world.extent();
        let m = e.min_chunk();
        let s = e.size_chunks();
        let min_brick = [m.x as i64 * 8, m.y as i64 * 8, m.z as i64 * 8];
        let bdims = [s[0] as i64 * 8, s[1] as i64 * 8, s[2] as i64 * 8];
        let sdims = bdims.map(|d| d / 4);
        let ns = (sdims[0] * sdims[1] * sdims[2]) as usize;
        let mut socc = vec![false; ns];
        let mut saadf = vec![[0u8; 6]; ns];
        for i in 0..ns {
            let c = coords(i, sdims).map(|x| x as usize);
            socc[i] = sa.sector_occupied(c);
            if !socc[i] {
                saadf[i] = sa.sector_aadf(c);
            }
        }
        let ssat = Sat::new(&socc, sdims.map(|d| d as usize));
        let rlo = [0, 1, 2].map(|a| (rlo[a] - min_brick[a]).max(0));
        let rhi = [0, 1, 2].map(|a| (rhi[a] - min_brick[a]).min(bdims[a] - 1));
        let rdims = [0, 1, 2].map(|a| rhi[a] - rlo[a] + 1);
        let nb = (rdims[0] * rdims[1] * rdims[2]) as usize;
        let mut bocc = vec![false; nb];
        let mut baadf = vec![[0u8; 6]; nb];
        let mut r = RepairA {
            min_brick,
            sdims,
            socc,
            ssat,
            saadf,
            bdims,
            rlo,
            rdims,
            bocc: Vec::new(),
            baadf: Vec::new(),
        };
        for i in 0..nb {
            let l = coords(i, rdims);
            let g = [0, 1, 2].map(|a| l[a] + rlo[a]);
            let abs = [0, 1, 2].map(|a| g[a] + min_brick[a]);
            bocc[i] = brick_nonempty(world, abs);
            if !bocc[i] && r.socc[r.sector_index(g)] {
                baadf[i] = sa.brick_aadf(abs);
            }
        }
        r.bocc = bocc;
        r.baadf = baadf;
        r
    }

    fn sector_index(&self, g: [i64; 3]) -> usize {
        lin(g.map(|x| x >> 2), self.sdims)
    }

    fn in_region(&self, g: [i64; 3]) -> bool {
        (0..3).all(|a| g[a] >= self.rlo[a] && g[a] < self.rlo[a] + self.rdims[a])
    }

    fn ridx(&self, g: [i64; 3]) -> usize {
        lin([0, 1, 2].map(|a| g[a] - self.rlo[a]), self.rdims)
    }

    /// Repairs after an apply whose changed bricks are `changed` (absolute brick coordinates).
    pub fn repair(&mut self, world: &VoxelWorld, changed: &[[i64; 3]]) -> ACounts {
        let mut n = ACounts::default();
        let mut b_empty = Vec::new();
        let mut b_nonempty = Vec::new();
        let mut sectors = BTreeSet::new();
        for &abs in changed {
            let g = [0, 1, 2].map(|a| abs[a] - self.min_brick[a]);
            assert!(self.in_region(g), "changed brick {abs:?} outside the tracked region");
            let i = self.ridx(g);
            let now = brick_nonempty(world, abs);
            if self.bocc[i] && !now {
                b_empty.push(g);
            } else if !self.bocc[i] && now {
                b_nonempty.push(g);
            }
            self.bocc[i] = now;
            sectors.insert(self.sector_index(g));
            let key = ChunkKey::lod0((abs[0] >> 3) as i32, (abs[1] >> 3) as i32, (abs[2] >> 3) as i32);
            if now && let Some(node) = world.chunk_node(key) {
                let bi = n2((abs[0] & 7) as usize, (abs[1] & 7) as usize, (abs[2] & 7) as usize);
                let br = node.brick_refs()[node.masks().rank(bi)];
                n.cell_masks +=
                    u64::from(br & vx_voxel::node::BRICK_REF_UNIFORM == 0 && !node.masks().is_full(bi));
            }
        }
        n.bricks_became_empty = b_empty.len() as u64;
        n.bricks_became_nonempty = b_nonempty.len() as u64;
        if !b_empty.is_empty() || !b_nonempty.is_empty() {
            // Nodes whose brick set changed rewrite their rank-ordered cell mask array.
            let mut touched = BTreeSet::new();
            for g in b_empty.iter().chain(&b_nonempty) {
                let abs = [0, 1, 2].map(|a| g[a] + self.min_brick[a]);
                touched.insert(((abs[0] >> 3) as i32, (abs[1] >> 3) as i32, (abs[2] >> 3) as i32));
            }
            for (x, y, z) in touched {
                n.cell_mask_rank_rewrites +=
                    world.chunk_node(ChunkKey::lod0(x, y, z)).map_or(0, |nd| nd.brick_count() as u64);
            }
        }

        // Sectors.
        let mut s_empty = Vec::new();
        let mut s_nonempty = Vec::new();
        for &si in &sectors {
            let sc = coords(si, self.sdims);
            let b0 = sc.map(|x| 4 * x);
            let mut any = false;
            'o: for z in 0..4 {
                for y in 0..4 {
                    for x in 0..4 {
                        let g = [b0[0] + x, b0[1] + y, b0[2] + z];
                        let now = if self.in_region(g) {
                            self.bocc[self.ridx(g)]
                        } else {
                            brick_nonempty(world, [0, 1, 2].map(|a| g[a] + self.min_brick[a]))
                        };
                        if now {
                            any = true;
                            break 'o;
                        }
                    }
                }
            }
            if self.socc[si] && !any {
                s_empty.push(si);
            } else if !self.socc[si] && any {
                s_nonempty.push(si);
            }
        }
        n.sectors_became_empty = s_empty.len() as u64;
        n.sectors_became_nonempty = s_nonempty.len() as u64;
        if !s_empty.is_empty() || !s_nonempty.is_empty() {
            let mut from = [usize::MAX; 3];
            for &si in s_empty.iter().chain(&s_nonempty) {
                let c = coords(si, self.sdims);
                for a in 0..3 {
                    from[a] = from[a].min(c[a] as usize);
                }
            }
            for &si in &s_empty {
                self.socc[si] = false;
            }
            for &si in &s_nonempty {
                self.socc[si] = true;
            }
            n.sector_sat_cells += self.ssat.update(&self.socc, from);
            let set = upkeep(self.sdims, SECTOR_CAP as i64, &self.socc, &self.saadf, &s_nonempty, &s_empty);
            for si in set {
                let c = coords(si, self.sdims);
                let ssat = &self.ssat;
                self.saadf[si] =
                    grow(c, self.sdims, SECTOR_CAP, |l, h| ssat.sum(l, h) == 0, &mut n.sector_slab_tests);
                n.sector_entries += 1;
            }
        }

        // Bricks of occupied sectors.
        let mut set = BTreeSet::new();
        let empty_end =
            |r: &RepairA, g: [i64; 3]| r.in_region(g) && !r.bocc[r.ridx(g)] && r.socc[r.sector_index(g)];
        for &g in &b_empty {
            for_box(g, BRICK_CAP as i64, self.bdims, |q| {
                if empty_end(self, q) {
                    set.insert(self.ridx(q));
                }
            });
        }
        let be: BTreeSet<usize> = b_empty.iter().map(|&g| self.ridx(g)).collect();
        for &g in &b_nonempty {
            for_box(g, BRICK_CAP as i64, self.bdims, |q| {
                let i = self.ridx(q);
                if empty_end(self, q)
                    && !be.contains(&i)
                    && box_contains(q.map(|x| x as i32), self.baadf[i], g.map(|x| x as i32))
                {
                    set.insert(i);
                }
            });
        }
        for &si in &s_nonempty {
            let b0 = coords(si, self.sdims).map(|x| 4 * x);
            for_box([b0[0] + 1, b0[1] + 1, b0[2] + 1], 2, self.bdims, |q| {
                if (0..3).all(|a| q[a] >= b0[a] && q[a] < b0[a] + 4) && empty_end(self, q) {
                    set.insert(self.ridx(q));
                }
            });
        }
        // Group by sector: one local SAT window per sector (sector ± 3 bricks, clipped).
        let mut by_sector: std::collections::BTreeMap<usize, Vec<usize>> = Default::default();
        for i in set {
            let g = [0, 1, 2].map(|a| coords(i, self.rdims)[a] + self.rlo[a]);
            by_sector.entry(self.sector_index(g)).or_default().push(i);
        }
        for (si, bricks) in by_sector {
            let s0 = coords(si, self.sdims).map(|x| 4 * x);
            let wlo = [0, 1, 2].map(|a| (s0[a] - BRICK_CAP as i64).max(0));
            let whi = [0, 1, 2].map(|a| (s0[a] + 3 + BRICK_CAP as i64).min(self.bdims[a] - 1));
            let wd = [0, 1, 2].map(|a| whi[a] - wlo[a] + 1);
            let mut wocc = vec![false; (wd[0] * wd[1] * wd[2]) as usize];
            for (k, o) in wocc.iter_mut().enumerate() {
                let l = coords(k, wd);
                let g = [0, 1, 2].map(|a| l[a] + wlo[a]);
                *o = if self.in_region(g) {
                    self.bocc[self.ridx(g)]
                } else {
                    brick_nonempty(world, [0, 1, 2].map(|a| g[a] + self.min_brick[a]))
                };
            }
            let wsat = Sat::new(&wocc, wd.map(|x| x as usize));
            n.brick_sat_cells += wsat.cells() as u64;
            for i in bricks {
                let g = [0, 1, 2].map(|a| coords(i, self.rdims)[a] + self.rlo[a]);
                self.baadf[i] = grow(
                    g,
                    self.bdims,
                    BRICK_CAP,
                    |l, h| {
                        let l = [0, 1, 2].map(|a| l[a] - wlo[a] as i32);
                        let h = [0, 1, 2].map(|a| h[a] - wlo[a] as i32);
                        wsat.sum(l, h) == 0
                    },
                    &mut n.brick_slab_tests,
                );
                n.brick_entries += 1;
            }
        }
        n
    }

    /// Mismatches against a fresh build: (sectors compared, sector mismatches, bricks compared,
    /// brick mismatches). Bricks are compared where the tracked region holds every brick of
    /// the window that decides them (the region shrunk by 3).
    pub fn compare(&self, sa: &SectorAccel) -> (u64, u64, u64, u64) {
        let mut out = (0, 0, 0, 0);
        for i in 0..self.socc.len() {
            let c = coords(i, self.sdims).map(|x| x as usize);
            out.0 += 1;
            let bad = sa.sector_occupied(c) != self.socc[i]
                || (!self.socc[i] && sa.sector_aadf(c) != self.saadf[i]);
            out.1 += u64::from(bad);
        }
        for i in 0..self.bocc.len() {
            let l = coords(i, self.rdims);
            let g = [0, 1, 2].map(|a| l[a] + self.rlo[a]);
            let inner = (0..3).all(|a| {
                (g[a] - 3 >= self.rlo[a] || g[a] - 3 < 0)
                    && (g[a] + 3 < self.rlo[a] + self.rdims[a] || g[a] + 3 >= self.bdims[a])
            });
            if !inner || self.bocc[i] || !self.socc[self.sector_index(g)] {
                continue;
            }
            out.2 += 1;
            let abs = [0, 1, 2].map(|a| g[a] + self.min_brick[a]);
            out.3 += u64::from(sa.brick_aadf(abs) != self.baadf[i]);
        }
        out
    }
}

fn for_box(c: [i64; 3], r: i64, d: [i64; 3], mut f: impl FnMut([i64; 3])) {
    let lo = [0, 1, 2].map(|a| (c[a] - r).max(0));
    let hi = [0, 1, 2].map(|a| (c[a] + r).min(d[a] - 1));
    for z in lo[2]..=hi[2] {
        for y in lo[1]..=hi[1] {
            for x in lo[0]..=hi[0] {
                f([x, y, z]);
            }
        }
    }
}

/// `vx_voxel::aadf::upkeep_set`'s rule with a cap: cells Empty at the end within ±cap of a cell
/// that became empty (itself included), and cells Empty at both ends whose stored box contains
/// a cell that became non-empty.
fn upkeep(
    d: [i64; 3],
    cap: i64,
    occ_end: &[bool],
    stored: &[[u8; 6]],
    nonempty: &[usize],
    empty: &[usize],
) -> Vec<usize> {
    let became_empty: BTreeSet<usize> = empty.iter().copied().collect();
    let mut set = BTreeSet::new();
    for &m in empty {
        for_box(coords(m, d), cap, d, |q| {
            let i = lin(q, d);
            if !occ_end[i] {
                set.insert(i);
            }
        });
    }
    for &nn in nonempty {
        let nc = coords(nn, d);
        for_box(nc, cap, d, |q| {
            let i = lin(q, d);
            if !occ_end[i]
                && !became_empty.contains(&i)
                && box_contains(q.map(|x| x as i32), stored[i], nc.map(|x| x as i32))
            {
                set.insert(i);
            }
        });
    }
    set.into_iter().collect()
}

/// The blast centres' columns: `count` columns in the centre square.
pub fn blast_column(world: &VoxelWorld, seed: u64, i: u64) -> (i32, i32) {
    let e = world.extent();
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let c = [(lo.x + hi.x) / 2, (lo.z + hi.z) / 2];
    let x0 = (c[0] - DS5_SQUARE / 2).max(lo.x);
    let x1 = (c[0] + DS5_SQUARE / 2).min(hi.x + 1);
    let z0 = (c[1] - DS5_SQUARE / 2).max(lo.z);
    let z1 = (c[1] + DS5_SQUARE / 2).min(hi.z + 1);
    let mut rng = Rng::new(seed, i, 0);
    (rng.range_i32(x0, x1), rng.range_i32(z0, z1))
}

/// The carve of a blast whose centre is voxel `top` (the voxel's centre, radius
/// [`DS5_RADIUS`], `MatFilter::Any`).
pub fn blast_op(top: IVec3) -> EditOp {
    let centre = I64Vec3::new(top.x as i64 * 256 + 128, top.y as i64 * 256 + 128, top.z as i64 * 256 + 128);
    EditOp::carve(Shape::sphere(centre, DS5_RADIUS * 256).expect("valid sphere"), MatFilter::Any)
}

/// The tracked brick region of the storm: the blast square ± (radius + 16 bricks), all heights.
pub fn region(world: &VoxelWorld) -> ([i64; 3], [i64; 3]) {
    let e = world.extent();
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let c = [(lo.x + hi.x) / 2, (lo.z + hi.z) / 2];
    let m = DS5_RADIUS / 8 + 1 + 16;
    let bx0 = (c[0] - DS5_SQUARE / 2) as i64 / 8 - m;
    let bx1 = (c[0] + DS5_SQUARE / 2) as i64 / 8 + m;
    let bz0 = (c[1] - DS5_SQUARE / 2) as i64 / 8 - m;
    let bz1 = (c[1] + DS5_SQUARE / 2) as i64 / 8 + m;
    ([bx0, (lo.y as i64) >> 3, bz0], [bx1, (hi.y as i64) >> 3, bz1])
}

/// Results of the storm.
pub struct Ds5 {
    /// Blasts applied.
    pub applied: u64,
    /// Columns without a voxel (skipped).
    pub skipped: u64,
    /// B's meter per blast.
    pub b: Vec<WorkMeter>,
    /// A's counts per blast.
    pub a: Vec<ACounts>,
    /// (sectors compared, mismatches, bricks compared, mismatches) after the storm.
    pub check: (u64, u64, u64, u64),
    /// Voxels removed.
    pub removed_voxels: u64,
}

/// Runs the storm on `world` (mutates it).
pub fn run(world: &mut VoxelWorld, seed: u64, blasts: u64, tick0: u64) -> Ds5 {
    let sa = SectorAccel::build(&*world);
    let (rlo, rhi) = region(world);
    let mut rep = RepairA::new(world, &sa, rlo, rhi);
    drop(sa);
    let mut out =
        Ds5 { applied: 0, skipped: 0, b: Vec::new(), a: Vec::new(), check: (0, 0, 0, 0), removed_voxels: 0 };
    for i in 0..blasts {
        let (x, z) = blast_column(world, seed, i);
        let Some(top) = top_voxel(&*world, x, z) else {
            out.skipped += 1;
            continue;
        };
        let r = world.apply(tick0 + 6 * i, &[blast_op(top)]);
        out.removed_voxels += r.report.removed.iter().map(|&(_, n)| n).sum::<u64>();
        let changed: Vec<[i64; 3]> =
            r.report.changed.iter().map(|c| [c.key.x as i64, c.key.y as i64, c.key.z as i64]).collect();
        out.a.push(rep.repair(world, &changed));
        out.b.push(r.meter);
        out.applied += 1;
    }
    let sa = SectorAccel::build(&*world);
    out.check = rep.compare(&sa);
    out
}

/// Sum, mean, p99 (index ⌊(n − 1)·99/100⌋ of the sorted values) and max of `v`.
pub fn dist_json(v: &[u64]) -> Json {
    let mut s = v.to_vec();
    s.sort_unstable();
    let n = s.len();
    let sum: u64 = s.iter().sum();
    ObjBuilder::new()
        .put("sum", Json::u64(sum))
        .put("mean", if n == 0 { Json::Null } else { num(sum as f64 / n as f64) })
        .put("p99", if n == 0 { Json::Null } else { Json::u64(s[(n - 1) * 99 / 100]) })
        .put("max", Json::u64(s.last().copied().unwrap_or(0)))
        .build()
}

impl Ds5 {
    /// JSON counters.
    pub fn to_json(&self) -> Json {
        let bnames = [
            "ops",
            "chunk_ops",
            "voxels_tested",
            "bricks_materialized",
            "bricks_encoded",
            "aadf_slab_tests",
            "aadf_entries_recomputed",
            "sat_cells_updated",
        ];
        let bvals = |m: &WorkMeter| {
            [
                m.ops,
                m.chunk_ops,
                m.voxels_tested,
                m.bricks_materialized,
                m.bricks_encoded,
                m.aadf_slab_tests,
                m.aadf_entries_recomputed,
                m.sat_cells_updated,
            ]
        };
        let mut b = ObjBuilder::new();
        for (k, name) in bnames.iter().enumerate() {
            let v: Vec<u64> = self.b.iter().map(|m| bvals(m)[k]).collect();
            b.push(name, dist_json(&v));
        }
        let mut a = ObjBuilder::new();
        for (k, name) in ACounts::NAMES.iter().enumerate() {
            let v: Vec<u64> = self.a.iter().map(|c| c.values()[k]).collect();
            a.push(name, dist_json(&v));
        }
        ObjBuilder::new()
            .put("blasts_applied", Json::u64(self.applied))
            .put("blasts_skipped_empty_column", Json::u64(self.skipped))
            .put("voxels_removed", Json::u64(self.removed_voxels))
            .put("mode_b_work_meter_per_blast", b.build())
            .put("mode_a_exact_repair_per_blast", a.build())
            .put(
                "mode_a_repair_vs_rebuild",
                ObjBuilder::new()
                    .put("sectors_compared", Json::u64(self.check.0))
                    .put("sector_mismatches", Json::u64(self.check.1))
                    .put("bricks_compared", Json::u64(self.check.2))
                    .put("brick_mismatches", Json::u64(self.check.3))
                    .build(),
            )
            .build()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Carves and fills on the tiny world; after every apply the repaired structures equal a
    /// rebuild.
    #[test]
    fn the_exact_repair_equals_a_rebuild_after_carves_and_fills() {
        let mut w = crate::worlds::tiny_world();
        let sa = SectorAccel::build(&w);
        let e = w.extent();
        let (lo, hi) = (e.min_voxel(), e.max_voxel());
        let rlo = [lo.x as i64 >> 3, lo.y as i64 >> 3, lo.z as i64 >> 3];
        let rhi = [hi.x as i64 >> 3, hi.y as i64 >> 3, hi.z as i64 >> 3];
        let mut rep = RepairA::new(&w, &sa, rlo, rhi);
        assert_eq!(rep.compare(&sa).1, 0);
        let mut total = ACounts::default();
        let ops = [
            EditOp::carve(
                Shape::sphere(I64Vec3::new(20 * 256, 34 * 256, 20 * 256), 30 * 256).unwrap(),
                MatFilter::Any,
            ),
            EditOp::carve(
                Shape::sphere(I64Vec3::new(-30 * 256, 40 * 256, 50 * 256), 20 * 256).unwrap(),
                MatFilter::Any,
            ),
            EditOp::fill(
                Shape::sphere(I64Vec3::new(60 * 256, 100 * 256, 60 * 256), 6 * 256).unwrap(),
                9,
                MatFilter::Any,
            )
            .unwrap(),
            EditOp::carve(
                Shape::sphere(I64Vec3::new(12 * 256, 90 * 256, 12 * 256), 12 * 256).unwrap(),
                MatFilter::Any,
            ),
            EditOp::fill(
                Shape::sphere(I64Vec3::new(-90 * 256, 110 * 256, -90 * 256), 4 * 256).unwrap(),
                9,
                MatFilter::Any,
            )
            .unwrap(),
        ];
        for (t, op) in ops.iter().enumerate() {
            let r = w.apply(t as u64, std::slice::from_ref(op));
            let changed: Vec<[i64; 3]> =
                r.report.changed.iter().map(|c| [c.key.x as i64, c.key.y as i64, c.key.z as i64]).collect();
            let c = rep.repair(&w, &changed);
            total.add(&c);
            let fresh = SectorAccel::build(&w);
            let (sc, sm, bc, bm) = rep.compare(&fresh);
            assert!(sc > 0 && bc > 0);
            assert_eq!((sm, bm), (0, 0), "after op {t}");
        }
        assert!(total.bricks_became_empty > 0 && total.bricks_became_nonempty > 0);
        assert!(total.sectors_became_empty > 0 && total.sectors_became_nonempty > 0);
        assert!(total.sector_entries > 0 && total.brick_entries > 0 && total.cell_masks > 0);
    }

    #[test]
    fn blast_columns_are_deterministic_and_inside_the_square() {
        let w = crate::worlds::tiny_world();
        let a: Vec<_> = (0..50).map(|i| blast_column(&w, 7, i)).collect();
        let b: Vec<_> = (0..50).map(|i| blast_column(&w, 7, i)).collect();
        assert_eq!(a, b);
        let e = w.extent();
        for (x, z) in a {
            assert!((e.min_voxel().x..=e.max_voxel().x).contains(&x));
            assert!((e.min_voxel().z..=e.max_voxel().z).contains(&z));
        }
    }
}
