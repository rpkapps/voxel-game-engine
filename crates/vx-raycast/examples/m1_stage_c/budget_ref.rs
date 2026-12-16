//! Brute-force references for ADR 0027's budget counters (brief §3.7), hand-made worlds and
//! planted faults (AGENTS.md rules 3 and 8).
//!
//! The references read content only: a dense array filled from the world's
//! `material_via_view` (or a hand-made source). Surface voxels by six-neighbour tests on the
//! array, N1a and N1b by occupancy, payload lengths by re-encoding every brick with
//! `vx_voxel::encode_brick`, bytes by the brief §3.1 formulas, rows by membership per chunk, dedup
//! with a `BTreeMap` over byte strings (no hashing), and the storm on the array with each carve
//! applied by shape membership. None of the harness's surface rows, masks, byte sums or exposure
//! lists is used.

#![allow(clippy::needless_range_loop)]

use crate::budget::{self, DIRS, Fault, Masks, NO_SLOT, Stat};
use crate::budget_dedup::{self, DedupRow};
use crate::budget_storm::{self, Session, StormOpts};
use crate::fmt;
use crate::repair::{blast_column, blast_op};
use std::collections::{BTreeMap, BTreeSet};
use vx_core::IVec3;
use vx_fixtures::{Fixture, FixtureId};
use vx_jobs::JobSystem;
use vx_lod::presets::PROVISIONAL_TIER_PRESETS;
use vx_lod::rings::ClipmapRings;
use vx_lod::{SimWindow, SimWindowShape};
use vx_voxel::n2::n2_inv;
use vx_voxel::{
    ChunkKey, EditOp, EncodedBrick, Extent, MatFilter, MaterialId, Shape, VoxelWorld, encode_brick,
    material_via_view,
};

const fn pad(x: u64) -> u64 {
    x.div_ceil(16) * 16
}

/// A dense copy of an extent's content.
#[derive(Clone, PartialEq, Eq)]
struct Dense {
    lo: [i32; 3],
    d: [i32; 3],
    m: Vec<MaterialId>,
}

impl Dense {
    fn new(e: &Extent, f: impl Fn(IVec3) -> MaterialId) -> Dense {
        let (lo, hi) = (e.min_voxel(), e.max_voxel());
        let lo = [lo.x, lo.y, lo.z];
        let d = [hi.x - lo[0] + 1, hi.y - lo[1] + 1, hi.z - lo[2] + 1];
        let mut m = vec![0; d.iter().map(|&x| x as usize).product()];
        for z in 0..d[2] {
            for y in 0..d[1] {
                for x in 0..d[0] {
                    m[((z * d[1] + y) * d[0] + x) as usize] = f(IVec3::new(lo[0] + x, lo[1] + y, lo[2] + z));
                }
            }
        }
        Dense { lo, d, m }
    }

    fn of(w: &VoxelWorld) -> Dense {
        Dense::new(&w.extent(), |p| material_via_view(w, p))
    }

    fn idx(&self, p: [i32; 3]) -> Option<usize> {
        let l = [p[0] - self.lo[0], p[1] - self.lo[1], p[2] - self.lo[2]];
        (0..3)
            .all(|a| l[a] >= 0 && l[a] < self.d[a])
            .then(|| ((l[2] * self.d[1] + l[1]) * self.d[0] + l[0]) as usize)
    }

    fn at(&self, p: [i32; 3]) -> MaterialId {
        self.idx(p).map_or(0, |i| self.m[i])
    }

    /// Brick `b`'s 512 materials in N2 order.
    fn brick(&self, b: [i32; 3]) -> [MaterialId; 512] {
        std::array::from_fn(|i| {
            let [x, y, z] = n2_inv(i);
            self.at([8 * b[0] + x as i32, 8 * b[1] + y as i32, 8 * b[2] + z as i32])
        })
    }

    fn brick_inside(&self, b: [i32; 3]) -> bool {
        self.idx([8 * b[0], 8 * b[1], 8 * b[2]]).is_some()
    }

    fn full(&self, b: [i32; 3]) -> bool {
        self.brick_inside(b) && self.brick(b).iter().all(|&m| m != 0)
    }

    fn nonempty(&self, b: [i32; 3]) -> bool {
        self.brick(b).iter().any(|&m| m != 0)
    }

    /// Surface voxels of brick `b`: occupied voxels with a six-neighbour that is empty (outside
    /// the box reads empty, or occupied with `outside_solid`).
    fn sigma(&self, b: [i32; 3], outside_solid: bool) -> u32 {
        let occ = |p: [i32; 3]| self.idx(p).map_or(outside_solid, |i| self.m[i] != 0);
        let mut s = 0;
        for i in 0..512 {
            let [x, y, z] = n2_inv(i);
            let p = [8 * b[0] + x as i32, 8 * b[1] + y as i32, 8 * b[2] + z as i32];
            if self.at(p) != 0 && DIRS.iter().any(|d| !occ([p[0] + d[0], p[1] + d[1], p[2] + d[2]])) {
                s += 1;
            }
        }
        s
    }

    fn top(&self, x: i32, z: i32) -> Option<IVec3> {
        (self.lo[1]..self.lo[1] + self.d[1])
            .rev()
            .find(|&y| self.at([x, y, z]) != 0)
            .map(|y| IVec3::new(x, y, z))
    }
}

/// One non-empty brick, recomputed.
#[derive(Clone, Debug)]
struct RBrick {
    bi: usize,
    enc: EncodedBrick,
    count: u32,
    distinct: u32,
    sigma: u32,
    sigma_solid: u32,
    full: bool,
    n1a: bool,
    n1b: bool,
    n1a_solid: bool,
}

impl RBrick {
    fn defs(&self) -> [bool; 3] {
        [self.n1a, self.n1b, self.n1a_solid]
    }
}

/// One chunk, recomputed.
struct RChunk {
    key: ChunkKey,
    uniform: bool,
    bricks: Vec<RBrick>,
}

fn brick_of(key: ChunkKey, bi: usize) -> [i32; 3] {
    let [x, y, z] = n2_inv(bi);
    [8 * key.x + x as i32, 8 * key.y + y as i32, 8 * key.z + z as i32]
}

fn reference(dn: &Dense, e: &Extent) -> Vec<RChunk> {
    (0..e.chunk_count())
        .map(|ci| {
            let key = e.chunk_at(ci);
            let mut bricks = Vec::new();
            for bi in 0..512 {
                let b = brick_of(key, bi);
                let mats = dn.brick(b);
                let count = mats.iter().filter(|&&m| m != 0).count() as u32;
                if count == 0 {
                    continue;
                }
                let mut ms: Vec<MaterialId> = mats.iter().copied().filter(|&m| m != 0).collect();
                ms.sort_unstable();
                ms.dedup();
                let full = count == 512;
                let (sigma, sigma_solid) = (dn.sigma(b, false), dn.sigma(b, true));
                let n1b = full && DIRS.iter().all(|d| dn.full([b[0] + d[0], b[1] + d[1], b[2] + d[2]]));
                bricks.push(RBrick {
                    bi,
                    enc: encode_brick(&mats),
                    count,
                    distinct: ms.len() as u32,
                    sigma,
                    sigma_solid,
                    full,
                    n1a: sigma == 0,
                    n1b,
                    n1a_solid: sigma_solid == 0,
                });
            }
            let uniform = bricks.len() == 512
                && matches!(bricks[0].enc, EncodedBrick::Uniform(_))
                && bricks.iter().all(|b| b.enc == bricks[0].enc);
            RChunk { key, uniform, bricks }
        })
        .collect()
}

fn ref_masks(c: &RChunk) -> [[u64; 8]; 3] {
    let mut m = [[0u64; 8]; 3];
    for b in &c.bricks {
        for (k, d) in b.defs().into_iter().enumerate() {
            if d {
                budget::set(&mut m[k], b.bi);
            }
        }
    }
    m
}

fn bucket(k: u32) -> usize {
    match k {
        0 | 1 => 0,
        2 => 1,
        3..=4 => 2,
        5..=8 => 3,
        9..=16 => 4,
        17..=255 => 5,
        _ => 6,
    }
}

/// B-FMT-1's exposed-only compaction (ADR 0005 §5 sizes): 64 + 16 B plus the indices of the
/// exposed voxels, when the index width is at least 4 bits and the result is smaller.
fn exposed_len(len: u64, b: &RBrick) -> u64 {
    let w: u64 = match b.distinct {
        0 | 1 => 0,
        2 => 1,
        3..=4 => 2,
        5..=16 => 4,
        17..=255 => 8,
        _ => 16,
    };
    if w < 4 {
        return len;
    }
    let idx = |n: u64| 4 * (n * w).div_ceil(32);
    let c = len - idx(b.count as u64) + 80 + idx(b.sigma as u64);
    c.min(len)
}

/// The counters of one chunk from the definitions (brief §3.1).
fn ref_stat(c: &RChunk) -> Stat {
    let mut s = Stat { chunks: 1, bytes_r: 8, bytes_ri: 8, layout: [8; 10], ..Default::default() };
    for d in s.def.iter_mut() {
        d.bytes_ra = 8;
        d.bytes_rb = 8;
    }
    if c.bricks.is_empty() {
        return s;
    }
    for b in &c.bricks {
        s.surface += b.sigma as u64;
        s.surface_solid += b.sigma_solid as u64;
        s.exposed += u64::from(b.sigma > 0);
        s.a_not_b += u64::from(b.n1a && !b.n1b);
        s.a_not_full += u64::from(b.n1a && !b.full);
        s.b_not_a += u64::from(b.n1b && !b.n1a);
        s.occupied += b.count as u64;
        for (k, d) in b.defs().into_iter().enumerate() {
            if d {
                s.def[k].bricks += 1;
                s.def[k].hist[bucket(b.distinct)] += 1;
            }
        }
    }
    if c.uniform {
        s.chunks_uniform = 1;
        s.nonempty = 512;
        for d in s.def.iter_mut() {
            d.inline = d.bricks;
        }
        return s;
    }
    s.chunks_node = 1;
    let p = c.bricks.len() as u64;
    s.nonempty = p;
    let head = 144 + pad(8 * p);
    let (mut pay, mut keep, mut nd, mut lay) = (0u64, [0u64; 3], [0u64; 3], [0u64; 10]);
    for b in &c.bricks {
        let dk = b.defs();
        for k in 0..3 {
            nd[k] += u64::from(dk[k]);
        }
        match &b.enc {
            EncodedBrick::Uniform(_) => {
                s.inline_uniform += 1;
                for k in 0..3 {
                    s.def[k].inline += u64::from(dk[k]);
                }
            }
            EncodedBrick::Payload(bytes) => {
                let len = bytes.len() as u64;
                if b.full {
                    s.payload_full += 1;
                } else {
                    s.payload_partial += 1;
                }
                pay += pad(len);
                let part = |x: u64| if b.full { 0 } else { x };
                let v = [
                    pad(len + 4),
                    pad(len + 8),
                    pad(len + part(4)),
                    pad(len + part(8)),
                    pad(exposed_len(len, b)),
                ];
                for j in 0..5 {
                    lay[j] += v[j];
                    if !b.n1a {
                        lay[5 + j] += v[j];
                    }
                }
                for k in 0..3 {
                    if dk[k] {
                        s.def[k].payload += 1;
                        s.def[k].payload_pad += pad(len);
                        s.def[k].payload_len += len;
                    } else {
                        keep[k] += pad(len);
                    }
                }
            }
            EncodedBrick::Empty => unreachable!("non-empty bricks only"),
        }
    }
    s.bytes_r = 8 + head + pay;
    s.bytes_ri = 8 + 144 + 64 + pad(4 * p + 4 * s.exposed) + pay;
    for k in 0..3 {
        s.def[k].bytes_ra = 8 + head + keep[k];
        s.def[k].bytes_rb = 8 + 144 + if nd[k] > 0 { 64 } else { 0 } + pad(8 * (p - nd[k])) + keep[k];
    }
    for j in 0..10 {
        s.layout[j] = 8 + head + lay[j];
    }
    s
}

fn sum(cs: &[RChunk], keep: impl Fn(usize) -> bool) -> Stat {
    let mut s = Stat::default();
    for (ci, c) in cs.iter().enumerate() {
        if keep(ci) {
            s.add(&ref_stat(c));
        }
    }
    s
}

/// Row membership from the definitions: ring 0 of each PROVISIONAL preset and eye, then the
/// default simulation window (a square of half-width `hw` voxels in x and z) around the extent
/// centre and each eye clamped to the extent.
fn ref_rows(e: &Extent, eyes: &[(String, IVec3)]) -> Vec<Vec<bool>> {
    let n = e.chunk_count();
    let mut rows = vec![vec![true; n]];
    for preset in PROVISIONAL_TIER_PRESETS.iter() {
        for (_, eye) in eyes {
            let ring = ClipmapRings::new(&preset.policy, 1, *eye).unwrap().ring(0);
            rows.push(
                (0..n)
                    .map(|ci| {
                        let k = e.chunk_at(ci);
                        ring.contains(IVec3::new(k.x, k.y, k.z))
                    })
                    .collect(),
            );
        }
    }
    let win = SimWindow::DEFAULT;
    assert_eq!(win.shape, SimWindowShape::Square);
    let hw = win.half_width_vox as i64;
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let mut foci = vec![((lo.x + hi.x) / 2, (lo.z + hi.z) / 2)];
    foci.extend(eyes.iter().map(|(_, p)| (p.x.clamp(lo.x, hi.x), p.z.clamp(lo.z, hi.z))));
    for (fx, fz) in foci {
        let hit = |c: i32, f: i32| 64 * c as i64 <= f as i64 + hw && 64 * c as i64 + 63 >= f as i64 - hw;
        rows.push(
            (0..n)
                .map(|ci| {
                    let k = e.chunk_at(ci);
                    hit(k.x, fx) && hit(k.z, fz)
                })
                .collect(),
        );
    }
    rows
}

fn eyes_of(w: &VoxelWorld) -> Vec<(String, IVec3)> {
    crate::views::box_views(w, 59.0)
        .iter()
        .map(|v| {
            let p = v.eye.map(|c| c.floor() as i32);
            (format!("eye_{}", v.name), IVec3::new(p[0], p[1], p[2]))
        })
        .collect()
}

/// Exact dedup from the definitions: per row and configuration a set of byte strings.
fn ref_dedup(cs: &[RChunk], rows: &[Vec<bool>]) -> (Vec<DedupRow>, [u64; 3], [u64; 3], u64) {
    let keep = |b: &RBrick, c: usize| c == 0 || !b.defs()[c - 1];
    let mut out = Vec::new();
    for row in rows {
        let mut r = DedupRow::default();
        for c in 0..3 {
            let mut set: BTreeSet<&[u8]> = BTreeSet::new();
            for (ci, ch) in cs.iter().enumerate() {
                if !row[ci] {
                    continue;
                }
                for b in &ch.bricks {
                    if let EncodedBrick::Payload(bytes) = &b.enc
                        && keep(b, c)
                    {
                        r.bricks[c] += 1;
                        r.bytes_all[c] += pad(bytes.len() as u64);
                        set.insert(bytes);
                    }
                }
            }
            r.unique[c] = set.len() as u64;
            r.bytes_unique[c] = set.iter().map(|b| pad(b.len() as u64)).sum();
        }
        out.push(r);
    }
    let (mut cu, mut cb) = ([0u64; 3], [0u64; 3]);
    for c in 0..3 {
        let mut set: BTreeSet<(usize, &[u8])> = BTreeSet::new();
        for (ci, ch) in cs.iter().enumerate() {
            for b in &ch.bricks {
                if let EncodedBrick::Payload(bytes) = &b.enc
                    && keep(b, c)
                {
                    set.insert((ci, bytes));
                }
            }
        }
        cu[c] = set.len() as u64;
        cb[c] = set.iter().map(|(_, b)| pad(b.len() as u64)).sum();
    }
    let mut groups: BTreeMap<&[u8], u64> = BTreeMap::new();
    for ch in cs {
        for b in &ch.bricks {
            if let EncodedBrick::Payload(bytes) = &b.enc {
                *groups.entry(bytes).or_default() += 1;
            }
        }
    }
    (out, cu, cb, groups.values().copied().max().unwrap_or(0))
}

/// Distinct byte strings minus distinct hashes among them (pairs the hash cannot separate).
fn ref_hash_clashes(cs: &[RChunk], hash: fn(&[u8]) -> u64) -> u64 {
    let set: BTreeSet<&[u8]> = cs
        .iter()
        .flat_map(|c| c.bricks.iter())
        .filter_map(|b| match &b.enc {
            EncodedBrick::Payload(x) => Some(x.as_slice()),
            _ => None,
        })
        .collect();
    let hashes: BTreeSet<u64> = set.iter().map(|b| hash(b)).collect();
    (set.len() - hashes.len()) as u64
}

fn constant_hash(_: &[u8]) -> u64 {
    7
}

fn length_hash(b: &[u8]) -> u64 {
    b.len() as u64
}

/// Checks every static counter, mask, row, dedup and layout identity of `w` against the
/// references. Returns the reference chunks and the walks that read a brick when every brick is
/// marked deferred (planted).
fn check_static_with_rays(name: &str, w: &VoxelWorld, dn: &Dense) -> (Vec<RChunk>, budget::RayReads) {
    let jobs = JobSystem::new(2);
    let e = w.extent();
    let cs = reference(dn, &e);
    // Blob identity: the re-encoded bricks give the stored blob lengths.
    for c in &cs {
        let blob = w.chunk_node(c.key).map(|n| n.blob().len() as u64);
        let s = ref_stat(c);
        assert_eq!(
            blob.map(|l| l + 8),
            (s.chunks_node == 1).then_some(s.bytes_r),
            "{name}: blob of {:?}",
            c.key
        );
    }
    // Masks.
    let eyes = eyes_of(w);
    let (specs, member, columns) = budget::rows(w, &eyes);
    let st = budget::static_pass(w, &jobs, &member, specs.len());
    for (ci, c) in cs.iter().enumerate() {
        let want = ref_masks(c);
        match st.slot[ci] {
            NO_SLOT => assert!(c.bricks.is_empty(), "{name}: chunk {ci} has bricks but no masks"),
            s => assert_eq!(st.masks[s as usize].def, want, "{name}: masks of chunk {ci}"),
        }
    }
    // Rows: membership, columns and every counter.
    let rows = ref_rows(&e, &eyes);
    assert_eq!(rows.len(), specs.len(), "{name}");
    for (r, row) in rows.iter().enumerate() {
        for (ci, &m) in row.iter().enumerate() {
            assert_eq!(member[ci] >> r & 1 == 1, m, "{name}: row {r} chunk {ci}");
        }
        let cols: BTreeSet<(i32, i32)> = (0..e.chunk_count())
            .filter(|&ci| row[ci])
            .map(|ci| (e.chunk_at(ci).x, e.chunk_at(ci).z))
            .collect();
        assert_eq!(columns[r], 4096 * cols.len() as u64, "{name}: columns of row {r}");
        assert_eq!(st.rows[r], sum(&cs, |ci| row[ci]), "{name}: row {r} (harness left, reference right)");
    }
    let whole = st.rows[0];
    assert_eq!((whole.a_not_full, whole.b_not_a, whole.layout_mismatch_nodes), (0, 0, 0), "{name}");
    // B-FMT-1's pools (B-0009 Table 6) are reproduced: pool = round16(8 n) + Σ blobs.
    let surf = crate::surface::all_chunks(w, &jobs);
    let n = e.chunk_count() as u64;
    let pool = |l| fmt::Pool::new(w, &surf, l).bytes - pad(8 * n) + 8 * n;
    assert_eq!(pool(fmt::Layout::Base), whole.bytes_r, "{name}");
    assert_eq!(pool(fmt::Layout::OccAligned8), whole.layout[0], "{name}");
    assert_eq!(pool(fmt::Layout::CellMask), whole.layout[1], "{name}");
    assert_eq!(pool(fmt::Layout::Exposed), whole.layout[4], "{name}");
    // Dedup: real hash, a constant hash and a length hash give the same groups (by bytes).
    let (rows_ref, cu, cb, largest) = ref_dedup(&cs, &rows);
    for (hash, shards) in
        [(budget::xxh as fn(&[u8]) -> u64, 1), (budget::xxh, 3), (constant_hash, 1), (length_hash, 2)]
    {
        let d = budget_dedup::dedup(w, &jobs, &st.slot, &st.masks, &member, specs.len(), hash, shards);
        assert_eq!(d.rows, rows_ref, "{name}: dedup rows, shards {shards}");
        assert_eq!((d.chunk_unique, d.chunk_bytes_unique, d.largest_group), (cu, cb, largest), "{name}");
        if shards == 1 {
            assert_eq!(d.hash_equal_byte_different_groups, ref_hash_clashes(&cs, hash), "{name}");
        }
    }
    // Rays: no walk reads a deferred brick; with every brick marked deferred, walks do.
    let cams: Vec<_> = crate::views::box_views(w, 59.0)
        .iter()
        .map(|v| {
            let mut c = v.aadf_camera();
            (c.width, c.height) = (48, 27);
            (v.name.clone(), c)
        })
        .collect();
    let rr = budget::ray_reads(w, &jobs, &st.slot, &st.masks, &cams);
    assert!(rr.primary > 0, "{name}");
    // N1a and N1b: never read; the outside-solid variant (context) defers the walls, which the
    // box views look through.
    assert_eq!(
        (&rr.reads_ref[..2], &rr.reads_payload[..2], rr.examples.len()),
        (&[0, 0][..], &[0, 0][..], 0),
        "{name}: {:?}",
        rr.examples
    );
    let all: Vec<Masks> = st.masks.iter().map(|m| Masks { def: [m.nonempty; 3], ..*m }).collect();
    let planted = budget::ray_reads(w, &jobs, &st.slot, &all, &cams);
    assert!(planted.reads_ref[0] > 0, "{name}: planted deferred bricks unseen: {planted:?}");
    assert!(planted.reads_payload[0] <= planted.reads_ref[0], "{name}: a payload read without its brick_ref");
    (cs, planted)
}

fn check_static(name: &str, w: &VoxelWorld, dn: &Dense) -> Vec<RChunk> {
    check_static_with_rays(name, w, dn).0
}

/// Hand-made world W1: 2 × 1 × 1 chunks, every voxel occupied with materials 1 and 2 alternating
/// (`1 + (x + y + z) mod 2`), optionally without voxel (63, 24, 24).
fn w1(hole: bool) -> (VoxelWorld, Dense) {
    let e = Extent::from_chunks(IVec3::new(0, 0, 0), [2, 1, 1]).unwrap();
    let f = move |p: IVec3| -> MaterialId {
        if hole && p == IVec3::new(63, 24, 24) {
            0
        } else {
            1 + (p.x + p.y + p.z).rem_euclid(2) as MaterialId
        }
    };
    (VoxelWorld::build(e, &f).unwrap(), Dense::new(&e, f))
}

/// Hand-made world W2: one chunk, occupied below y = 33 (material 1 below y = 20, then 2): the
/// interior bricks of y-row 3 are full under a partial brick (N1a, not N1b), the wall bricks
/// are neither.
fn w2() -> (VoxelWorld, Dense) {
    let e = Extent::from_chunks(IVec3::new(0, 0, 0), [1, 1, 1]).unwrap();
    let f = |p: IVec3| -> MaterialId {
        if p.y >= 33 {
            0
        } else if p.y < 20 {
            1
        } else {
            2
        }
    };
    (VoxelWorld::build(e, &f).unwrap(), Dense::new(&e, f))
}

/// A world with every brick kind: a Uniform chunk, a raw-mode brick (300 materials), full
/// mixed, inline uniform, partial bricks of 1–20 materials, terrain touching the walls.
fn mixed() -> (VoxelWorld, Dense) {
    let e = Extent::from_chunks(IVec3::new(-1, -1, 0), [3, 2, 2]).unwrap();
    let f = |p: IVec3| -> MaterialId {
        let (x, y, z) = (p.x, p.y, p.z);
        if (-64..0).contains(&x) && (-64..0).contains(&y) && (0..64).contains(&z) {
            return 7;
        }
        if (64..72).contains(&x) && (0..8).contains(&y) && (8..16).contains(&z) {
            return 100 + ((x - 64) + 8 * y + 64 * (z - 8)) as MaterialId % 300;
        }
        let h = 20 + (x * 5 + z * 3).rem_euclid(13);
        if y >= h {
            return 0;
        }
        if y >= -8 && (x + 3 * y + 5 * z).rem_euclid(29) == 0 {
            return 30 + (x.rem_euclid(20)) as MaterialId;
        }
        if y < h - 9 { 1 } else { 2 }
    };
    (VoxelWorld::build(e, &f).unwrap(), Dense::new(&e, f))
}

fn count(cs: &[RChunk], f: impl Fn(&RBrick) -> bool) -> usize {
    cs.iter().flat_map(|c| c.bricks.iter()).filter(|b| f(b)).count()
}

#[test]
fn select_pad_and_bit_helpers() {
    let mut m = [0u64; 8];
    for i in [3, 64, 65, 200, 511] {
        budget::set(&mut m, i);
    }
    assert_eq!(budget::popcount(&m), 5);
    assert_eq!((0..5).map(|r| budget::select(&m, r)).collect::<Vec<_>>(), [3, 64, 65, 200, 511]);
    budget::clear(&mut m, 64);
    assert!(!budget::bit(&m, 64) && budget::bit(&m, 65));
    assert_eq!([0, 1, 16, 17, 72].map(budget::pad16), [0, 16, 16, 32, 80]);
}

/// The hand-made W1: sets and bytes by hand (brief §3.8's 72 B smallest full payload).
#[test]
fn hand_made_world_with_one_hole_counts_by_hand() {
    let (w, dn) = w1(true);
    let cs = check_static("W1 hole", &w, &dn);
    // 16 × 8 × 8 bricks; interior 14 × 6 × 6 = 504. The hole at (63, 24, 24) (brick (7, 3, 3),
    // local x = 7) exposes its own brick and bricks (8, 3, 3), (7, 2, 3), (7, 3, 2): N1a = 500.
    // N1b drops the hole's brick and its six neighbours: 497. Outside solid: 1024 − 4.
    assert_eq!(count(&cs, |b| b.n1a), 500);
    assert_eq!(count(&cs, |b| b.n1b), 497);
    assert_eq!(count(&cs, |b| b.n1a && !b.n1b), 3);
    assert_eq!(count(&cs, |b| b.n1a_solid), 1020);
    let jobs = JobSystem::new(2);
    let eyes = eyes_of(&w);
    let (specs, member, _) = budget::rows(&w, &eyes);
    let st = budget::static_pass(&w, &jobs, &member, specs.len());
    let s = st.rows[0];
    assert_eq!([s.def[0].bricks, s.def[1].bricks, s.def[2].bricks, s.a_not_b], [500, 497, 1020, 3]);
    // Every full brick is the same 2-material payload: 4 B header + 2 · 2 B palette + 64 B of
    // 1-bit indices = 72 B (80 padded); the hole's brick adds 64 B of occ and 511 indices
    // (4 + 64 + 4 + 64 = 136 B, 144 padded). Blobs: 144 + 8 · 512 + payloads.
    let r = 2 * 8 + 2 * (144 + 4096) + 1023 * 80 + 144;
    assert_eq!(s.bytes_r, r);
    assert_eq!(s.def[0].bytes_ra, r - 500 * 80);
    assert_eq!(s.def[1].bytes_ra, r - 497 * 80);
    assert_eq!(s.payload_full, 1023);
    assert_eq!(s.payload_partial, 1);
    // Dedup: two distinct payloads.
    let d = budget_dedup::dedup(&w, &jobs, &st.slot, &st.masks, &member, specs.len(), budget::xxh, 1);
    assert_eq!((d.rows[0].bricks[0], d.rows[0].unique[0]), (1024, 2));
    assert_eq!(d.rows[0].bytes_all[0] - d.rows[0].bytes_unique[0], 1022 * 80);
    assert_eq!(d.largest_group, 1023);
    // Without the hole: N1a = N1b = 504, the outside-solid variant every brick.
    let (w, dn) = w1(false);
    let cs = check_static("W1 full", &w, &dn);
    assert_eq!([count(&cs, |b| b.n1a), count(&cs, |b| b.n1b), count(&cs, |b| b.n1a_solid)], [504, 504, 1024]);
}

/// W2: full bricks under a partial brick are N1a only; wall bricks are neither; every hidden
/// brick is full.
#[test]
fn hand_made_ground_world_full_under_partial_and_walls() {
    let (w, dn) = w2();
    let cs = check_static("W2", &w, &dn);
    let at = |b: [i32; 3]| cs[0].bricks.iter().find(|r| brick_of(cs[0].key, r.bi) == b).unwrap().clone();
    assert_eq!(count(&cs, |b| b.n1a), 6 * 6 * 3);
    assert_eq!(count(&cs, |b| b.n1b), 6 * 6 * 2);
    assert_eq!(count(&cs, |b| b.n1a_solid), 8 * 8 * 4);
    let under = at([3, 3, 3]);
    assert!(under.full && under.n1a && !under.n1b, "full under a partial brick: N1a only");
    for b in [[0, 2, 3], [3, 0, 3], [7, 1, 1], [3, 2, 0]] {
        let r = at(b);
        assert!(r.full && !r.n1a && !r.n1b && r.n1a_solid, "wall brick {b:?}: neither");
    }
    assert!(at([3, 2, 3]).n1b);
    assert!(!at([3, 4, 3]).full && !at([3, 4, 3]).n1a);
    // Every hidden brick is full (brief §2.1), here and in every world below.
    assert_eq!(count(&cs, |b| b.n1a && !b.full), 0);
}

/// Each planted classification fault changes the masks against the reference; the N1b faults
/// also trip the harness's own inclusion check (N1b ⊆ N1a).
#[test]
fn planted_classification_faults_are_detected() {
    let faults = [
        ("a_outside_solid", Fault { a_outside_solid: true, ..Default::default() }, false),
        ("b_cross_chunk_full", Fault { b_cross_chunk_full: true, ..Default::default() }, true),
        ("b_outside_full", Fault { b_outside_full: true, ..Default::default() }, true),
        ("b_ignores_own_fullness", Fault { b_ignores_own_fullness: true, ..Default::default() }, true),
    ];
    let (w, dn) = w1(true);
    let e = w.extent();
    let cs = reference(&dn, &e);
    for (name, f, inclusion) in faults {
        let (mut diff, mut b_not_a) = (0u64, 0u64);
        for (ci, c) in cs.iter().enumerate() {
            let m = budget::classify_with(&w, e.chunk_at(ci), f).unwrap().masks;
            let want = ref_masks(c);
            for k in 0..2 {
                diff += (0..8).map(|i| (m.def[k][i] ^ want[k][i]).count_ones() as u64).sum::<u64>();
            }
            b_not_a += (0..8).map(|i| (m.def[1][i] & !m.def[0][i]).count_ones() as u64).sum::<u64>();
        }
        assert!(diff > 0, "{name}: planted fault not seen by the reference");
        assert_eq!(b_not_a > 0, inclusion, "{name}: inclusion check");
        // The unfaulted classification agrees.
        let ok: u64 = cs
            .iter()
            .enumerate()
            .map(|(ci, c)| {
                let m = budget::classify(&w, e.chunk_at(ci)).unwrap().masks;
                let want = ref_masks(c);
                (0..8)
                    .map(|i| ((m.def[0][i] ^ want[0][i]) | (m.def[1][i] ^ want[1][i])).count_ones() as u64)
                    .sum::<u64>()
            })
            .sum();
        assert_eq!(ok, 0);
    }
}

/// Synthetic worlds (every brick kind, a Uniform chunk, raw mode); hills and W-TG sub-boxes in
/// release builds (generation is slow in debug).
#[test]
fn static_counters_equal_the_brute_force_reference_on_synthetic_worlds() {
    let (w, dn) = mixed();
    let cs = check_static("mixed", &w, &dn);
    assert!(cs.iter().any(|c| c.uniform));
    assert!(count(&cs, |b| b.distinct > 255) > 0, "a raw-mode brick");
    assert!(count(&cs, |b| b.n1a && matches!(b.enc, EncodedBrick::Payload(_))) > 0);
    let w = crate::worlds::tiny_world();
    let (_, planted) = check_static_with_rays("tiny", &w, &Dense::of(&w));
    assert!(planted.reads_payload[0] > 0, "payload reads are counted: {planted:?}");
    if !cfg!(debug_assertions) {
        let w = crate::worlds::hills_world();
        check_static("hills", &w, &Dense::of(&w));
    }
}

/// W-TG sub-boxes (as `review.rs`); the regeneration sample compares every N1a brick of the box
/// with `Fixture::chunk`.
#[test]
fn static_counters_and_regeneration_on_w_tg_sub_boxes() {
    let boxes: &[([i32; 3], [u32; 3])] = if cfg!(debug_assertions) {
        &[([0, 2, 0], [2, 3, 2])]
    } else {
        &[([0, 0, 0], [2, 8, 2]), ([15, 0, 15], [3, 8, 3])]
    };
    let jobs = JobSystem::new(2);
    let f = Fixture::canonical(FixtureId::WTg);
    for &(lo, s) in boxes {
        let e = Extent::from_chunks(IVec3::new(lo[0], lo[1], lo[2]), s).unwrap();
        let w = f.build_region(e, &jobs).unwrap();
        let cs = check_static(&format!("W-TG@{lo:?}+{s:?}"), &w, &Dense::of(&w));
        let (specs, member, _) = budget::rows(&w, &[]);
        let st = budget::static_pass(&w, &jobs, &member, specs.len());
        let (chunks, bricks, bad) = budget::lossless_sample(&w, &jobs, &st.slot, &st.masks, &f, 1);
        assert_eq!(bricks as usize, count(&cs, |b| b.n1a), "every N1a brick compared");
        assert!(chunks > 0 && bricks > 0);
        assert_eq!(bad, 0);
    }
}

/// The storm by brute force on the dense array: per blast T, X, I, M, A, bytes, chunks, ids,
/// copy-on-write and dedup counters; the deferred sets after the storm; the world's content.
struct RefStorm {
    blasts: Vec<budget_storm::Blast>,
    deferred_end: [u64; 3],
    ra: ([u64; 3], [u64; 3]),
    r: (u64, u64),
    dense: Dense,
}

fn ra_of(cs: &[RChunk], d: &[BTreeSet<[i32; 3]>; 3]) -> (u64, [u64; 3]) {
    let (mut r, mut ra) = (0, [0; 3]);
    for c in cs {
        if c.uniform || c.bricks.is_empty() {
            r += 8;
            for x in ra.iter_mut() {
                *x += 8;
            }
            continue;
        }
        let head = 8 + 144 + pad(8 * c.bricks.len() as u64);
        r += head;
        for x in ra.iter_mut() {
            *x += head;
        }
        for b in &c.bricks {
            if let EncodedBrick::Payload(bytes) = &b.enc {
                let p = pad(bytes.len() as u64);
                r += p;
                for k in 0..3 {
                    if !d[k].contains(&brick_of(c.key, b.bi)) {
                        ra[k] += p;
                    }
                }
            }
        }
    }
    (r, ra)
}

fn ref_storm(w0: &VoxelWorld, mut dn: Dense, seed: u64, blasts: u64) -> RefStorm {
    let e = w0.extent();
    let cs0 = reference(&dn, &e);
    let set = |f: &dyn Fn(&RBrick) -> bool| -> BTreeSet<[i32; 3]> {
        cs0.iter().flat_map(|c| c.bricks.iter().filter(|b| f(b)).map(|b| brick_of(c.key, b.bi))).collect()
    };
    let mut d = [set(&|b| b.n1a), set(&|b| b.n1b), set(&|b| b.n1b)];
    let (r0, ra0) = ra_of(&cs0, &d);
    // Exact dedup groups at start: payload bytes per brick and members per byte string.
    let mut payload0: BTreeMap<[i32; 3], Vec<u8>> = BTreeMap::new();
    let mut members: BTreeMap<Vec<u8>, u64> = BTreeMap::new();
    for c in &cs0 {
        for b in &c.bricks {
            if let EncodedBrick::Payload(bytes) = &b.enc {
                payload0.insert(brick_of(c.key, b.bi), bytes.clone());
                *members.entry(bytes.clone()).or_default() += 1;
            }
        }
    }
    drop(cs0);
    let mut out = Vec::new();
    for i in 0..blasts {
        let (x, z) = blast_column(w0, seed, i);
        let Some(top) = dn.top(x, z) else { continue };
        let op = blast_op(top);
        let bb = op.clipped_aabb(&e).unwrap();
        let mut blast = budget_storm::Blast {
            index: i,
            tick: 2_000_000 + 6 * i,
            centre: [top.x, top.y, top.z],
            ..Default::default()
        };
        let overlaps = |b: &[i32; 3]| {
            (0..3).all(|a| 8 * b[a] <= bb.hi.to_array()[a] && 8 * b[a] + 7 >= bb.lo.to_array()[a])
        };
        for p in 0..3 {
            blast.p[p].a = d[p].iter().filter(|b| overlaps(b)).count() as u64;
        }
        let before = dn.clone();
        let mut changed_vox = Vec::new();
        for z in bb.lo.z..=bb.hi.z {
            for y in bb.lo.y..=bb.hi.y {
                for x in bb.lo.x..=bb.hi.x {
                    let vi = dn.idx([x, y, z]).unwrap();
                    if dn.m[vi] != 0 && op.shape().contains(IVec3::new(x, y, z)) {
                        dn.m[vi] = 0;
                        changed_vox.push([x, y, z]);
                    }
                }
            }
        }
        let bk = |p: [i32; 3]| [p[0] >> 3, p[1] >> 3, p[2] >> 3];
        let changed: BTreeSet<[i32; 3]> = changed_vox.iter().map(|&p| bk(p)).collect();
        let mut expo: BTreeSet<[i32; 3]> = BTreeSet::new();
        for &p in &changed_vox {
            for dd in DIRS {
                let q = [p[0] + dd[0], p[1] + dd[1], p[2] + dd[2]];
                let nb = bk(q);
                if nb != bk(p) && dn.brick_inside(nb) && !changed.contains(&nb) && dn.nonempty(nb) {
                    expo.insert(nb);
                }
            }
        }
        let enc_len = |dn: &Dense, b: [i32; 3]| match encode_brick(&dn.brick(b)) {
            EncodedBrick::Payload(x) => Some(x.len() as u64),
            _ => None,
        };
        for p in 0..3 {
            let t: BTreeSet<[i32; 3]> = changed.iter().filter(|b| d[p].contains(*b)).copied().collect();
            let xs: BTreeSet<[i32; 3]> = if p < 2 {
                expo.iter().filter(|b| d[p].contains(*b) && !t.contains(*b)).copied().collect()
            } else {
                d[p].iter()
                    .filter(|b| {
                        !changed.contains(*b)
                            && DIRS
                                .iter()
                                .any(|dd| changed.contains(&[b[0] + dd[0], b[1] + dd[1], b[2] + dd[2]]))
                    })
                    .copied()
                    .collect()
            };
            let pb = &mut blast.p[p];
            pb.t = t.len() as u64;
            pb.x = xs.len() as u64;
            pb.m = pb.t + pb.x;
            let mut chunks = BTreeSet::new();
            for (b, touched) in t.iter().map(|b| (b, true)).chain(xs.iter().map(|b| (b, false))) {
                if let Some(len) = enc_len(&before, *b) {
                    pb.m_payload += 1;
                    pb.m_len += len;
                    if touched {
                        pb.t_pad += pad(len);
                    } else {
                        pb.x_pad += pad(len);
                    }
                }
                chunks.insert([b[0] >> 3, b[1] >> 3, b[2] >> 3]);
                d[p].remove(b);
            }
            pb.chunks = chunks.len() as u64;
            if p == 0 {
                blast.shared[3] = xs.len() as u64 + t.iter().filter(|b| dn.nonempty(**b)).count() as u64;
            }
        }
        let sh = &mut blast.shared;
        sh[0] = changed.len() as u64;
        sh[1] = expo.len() as u64;
        sh[2] = changed_vox.len() as u64;
        for &b in &changed {
            match encode_brick(&dn.brick(b)) {
                EncodedBrick::Payload(x) => {
                    let len = x.len() as u64;
                    sh[4] += 1;
                    sh[5] += pad(len);
                    sh[6] += pad(len + 4);
                    sh[7] += pad(len + 8);
                    sh[8] += 4;
                }
                EncodedBrick::Uniform(_) => sh[8] += 4,
                EncodedBrick::Empty => {}
            }
            if let Some(bytes) = payload0.remove(&b) {
                let c = members.get_mut(&bytes).unwrap();
                if *c >= 2 {
                    sh[9] += 1;
                    sh[10] += pad(bytes.len() as u64);
                }
                *c -= 1;
            }
        }
        out.push(blast);
    }
    let cs1 = reference(&dn, &e);
    let (r1, ra1) = ra_of(&cs1, &d);
    // Under carves P1 tracks N1a and P3 tracks N1b exactly (brief §3.6).
    let n1a: BTreeSet<[i32; 3]> =
        cs1.iter().flat_map(|c| c.bricks.iter().filter(|b| b.n1a).map(|b| brick_of(c.key, b.bi))).collect();
    let n1b: BTreeSet<[i32; 3]> =
        cs1.iter().flat_map(|c| c.bricks.iter().filter(|b| b.n1b).map(|b| brick_of(c.key, b.bi))).collect();
    assert_eq!(d[0], n1a);
    assert_eq!(d[2], n1b);
    assert!(d[1].is_subset(&d[0]));
    RefStorm { blasts: out, deferred_end: d.map(|s| s.len() as u64), ra: (ra0, ra1), r: (r0, r1), dense: dn }
}

/// A reduced DS5 storm on the tiny world, checked after every blast; every per-blast counter
/// equals the brute force; the apply's work meter equals `repair::run`'s.
#[test]
fn storm_equals_the_brute_force_reference() {
    let w0 = crate::worlds::tiny_world();
    let blasts = if cfg!(debug_assertions) { 10 } else { 40 };
    let jobs = JobSystem::new(2);
    let mut w = w0.clone();
    let o = StormOpts {
        seed: 0x5EED_0D55,
        blasts,
        tick0: 2_000_000,
        check_every: 1,
        fixture: None,
        hash: budget::xxh,
        log: "test".into(),
    };
    let s = budget_storm::run(&mut w, &jobs, &o);
    let rf = ref_storm(&w0, Dense::of(&w0), o.seed, blasts);
    assert_eq!(s.check_mismatches(), 0);
    assert_eq!(s.checks.len() as u64, blasts, "one check per blast (the last at the end)");
    assert!(s.checks.iter().all(|c| c.chunks == w0.extent().chunk_count() as u64));
    assert_eq!(s.blasts.len(), rf.blasts.len());
    for (a, b) in s.blasts.iter().zip(&rf.blasts) {
        assert_eq!((a.index, a.tick, a.centre, a.p, a.shared), (b.index, b.tick, b.centre, b.p, b.shared));
    }
    assert!(s.blasts.iter().any(|b| b.p[0].x > 0 && b.p[2].x > 0 && b.p[0].t > 0));
    assert!(s.blasts.iter().any(|b| b.shared[9] > 0));
    assert_eq!(s.end.deferred, rf.deferred_end);
    assert_eq!((s.start.ra, s.end.ra), rf.ra);
    assert_eq!((s.start.r, s.end.r), rf.r);
    // The store's carves equal the reference's (applied by shape membership).
    assert!(Dense::of(&w) == rf.dense, "world content after the storm");
    // B-0008's identity: the apply's work meter per blast equals repair::run's.
    let mut w2 = w0.clone();
    let d = crate::repair::run(&mut w2, o.seed, blasts, 2_000_000);
    assert_eq!(d.b, s.blasts.iter().map(|b| b.meter).collect::<Vec<_>>());
    assert_eq!((d.applied, d.skipped), (s.applied, s.skipped));
    assert_eq!(w2.content_hash(), w.content_hash());
}

/// A hand-made carve of one interior brick of W1 (no hole): it is touched, its six neighbours are
/// exposed (P1, P2) and invariant-materialised (P3). With exposure lists ignored (planted), the
/// region check sees the six bricks that are no longer N1a.
#[test]
fn hand_made_carve_exposes_six_neighbours() {
    let jobs = JobSystem::new(2);
    for planted in [false, true] {
        let (mut w, _) = w1(false);
        let mut s = Session::start(&w, &jobs, budget::xxh, false);
        if planted {
            s.plant_skip_exposure();
        }
        let k = vx_voxel::BrickKey::lod0(4, 3, 3);
        assert!((0..3).all(|p| s.deferred(&w, k, p)));
        let op = EditOp::carve(
            Shape::voxel_box(IVec3::new(32, 24, 24), IVec3::new(40, 32, 32)).unwrap(),
            MatFilter::Any,
        );
        s.blast(&mut w, &jobs, None, op, 0, 0, [36, 28, 28]);
        let b = s.out.blasts[0].clone();
        let st = s.finish(&w, &jobs, 1);
        for p in 0..3 {
            let pb = b.p[p];
            assert_eq!((pb.a, pb.t), (1, 1), "policy {p}");
            let x = if planted && p < 2 { 0 } else { 6 };
            assert_eq!((pb.x, pb.m, pb.m_payload), (x, 1 + x, 1 + x), "policy {p}");
            assert_eq!((pb.t_pad, pb.x_pad, pb.m_len), (80, 80 * x, 72 * (1 + x)), "policy {p}");
            assert_eq!(pb.chunks, 1);
        }
        // changed, exposure, voxels, ids (six exposed; the carved brick is empty), no payload
        // after, no patch, one payload un-shared (1024 copies), 80 B lost.
        let ids = if planted { 0 } else { 6 };
        assert_eq!(b.shared, [1, 6, 512, ids, 0, 0, 0, 0, 0, 1, 80]);
        if planted {
            assert_eq!(st.checks[0].p1_vs_n1a, 6);
            assert!(st.check_mismatches() > 0);
        } else {
            assert_eq!(st.check_mismatches(), 0);
            assert_eq!(st.end.deferred, [504 - 7, 504 - 7, 504 - 7]);
        }
    }
}

/// Region groups: members per group equal a byte-string count over the world; a constant hash
/// gives the same groups.
#[test]
fn region_groups_count_by_bytes() {
    let (w, dn) = mixed();
    let jobs = JobSystem::new(2);
    let cs = reference(&dn, &w.extent());
    let mut members: BTreeMap<&[u8], u32> = BTreeMap::new();
    for c in &cs {
        for b in &c.bricks {
            if let EncodedBrick::Payload(x) = &b.enc {
                *members.entry(x).or_default() += 1;
            }
        }
    }
    let half = |ci: usize| ci.is_multiple_of(2);
    let g1 = budget_dedup::region_groups(&w, &jobs, &half, budget::xxh);
    let g2 = budget_dedup::region_groups(&w, &jobs, &half, constant_hash);
    // Same groups whatever the hash (group numbering follows the hash order).
    assert_eq!(g1.per_brick(), g2.per_brick());
    assert_eq!(g1.members(), g2.members());
    let in_half: BTreeSet<&[u8]> = cs
        .iter()
        .enumerate()
        .filter(|(ci, _)| half(*ci))
        .flat_map(|(_, c)| c.bricks.iter())
        .filter_map(|b| match &b.enc {
            EncodedBrick::Payload(x) => Some(x.as_slice()),
            _ => None,
        })
        .collect();
    assert_eq!(g1.groups(), in_half.len() as u64);
    let mut want: Vec<(u32, u64)> = in_half.iter().map(|b| (members[b], pad(b.len() as u64))).collect();
    let mut got: Vec<(u32, u64)> = g1.count.iter().copied().zip(g1.pad.iter().copied()).collect();
    want.sort_unstable();
    got.sort_unstable();
    assert_eq!(got, want);
    // Per brick: the members of its byte string over the whole world.
    let mut n = 0;
    for (ci, c) in cs.iter().enumerate().filter(|(ci, _)| half(*ci)) {
        for b in &c.bricks {
            if let EncodedBrick::Payload(x) = &b.enc {
                let k = ((ci as u64) << 16) | b.bi as u64;
                assert!(g1.per_brick().contains(&(k, members[x.as_slice()], pad(x.len() as u64))));
                n += 1;
            }
        }
    }
    assert_eq!(g1.members(), n);
}

/// The whole measurement on a W-TG sub-box with a reduced storm passes its own checks, and its
/// regeneration covers every un-deferred brick of the storm.
#[test]
fn the_budget_measurement_passes_on_a_w_tg_sub_box() {
    let jobs = JobSystem::new(2);
    let f = Fixture::canonical(FixtureId::WTg);
    let (lo, s) = if cfg!(debug_assertions) { ([0, 2, 0], [2, 3, 2]) } else { ([15, 0, 15], [3, 8, 3]) };
    let e = Extent::from_chunks(IVec3::new(lo[0], lo[1], lo[2]), s).unwrap();
    let mut w = f.build_region(e, &jobs).unwrap();
    let views = crate::views::box_views(&w, 59.0);
    let cam = |v: &crate::views::ViewSpec| {
        let mut c = v.aadf_camera();
        (c.width, c.height) = (32, 18);
        c
    };
    let o = budget::Opts {
        ds5_seed: 0x5EED_0D55,
        ds5_blasts: 6,
        ds5_tick0: 2_000_000,
        check_every: 2,
        id_cams: views.iter().take(2).map(cam).collect(),
        id_tick0: 1_000_000,
        ray_cams: views.iter().map(|v| (v.name.clone(), cam(v))).collect(),
        fixture: Some(f),
        lossless_stride: 1,
        hash: budget::xxh,
        log: "test".into(),
    };
    let eyes = eyes_of(&w);
    let (_, counters, verdict, ok) = budget::run(&mut w, &jobs, &eyes, &o);
    let mut v = String::new();
    verdict.write_compact(&mut v);
    assert!(ok, "{v}");
    let storm = counters.get("ds5_storm").unwrap();
    let regen = storm.get("regeneration").unwrap();
    let u = |j: &vx_bench::json::Json, k: &str| j.get(k).and_then(vx_bench::json::Json::as_u64).unwrap();
    assert_eq!(u(regen, "mismatches"), 0);
    assert!(u(storm, "blasts_applied") > 0);
}
