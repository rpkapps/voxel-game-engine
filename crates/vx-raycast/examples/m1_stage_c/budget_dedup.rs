//! Exact payload dedup (ADR 0027 brief §3.3): byte-identical payloads stored once.
//!
//! **Equality is by bytes.** A hash (XXH64 by default, any `fn(&[u8]) -> u64` in tests) only
//! shards the payloads and orders them; inside a shard the payloads are sorted by (hash, bytes,
//! chunk index, brick) and a group is a run of equal bytes. Two payloads with equal hashes and
//! different bytes land in different groups (counted: `hash_equal_byte_different_groups`), so a
//! constant hash gives the same groups (tested). Nothing iterates a `HashMap`.
//!
//! **Scopes.** Pool scope per row (a group counts once in a row if any member lies in the row's
//! chunks); chunk scope (groups within one chunk) for the whole world as context.
//! **Configurations** ([`DEDUP_CONFIGS`]): every payload; the payloads N1a keeps; the payloads
//! N1b keeps (deferred payloads are not stored, so they cannot be shared).
//!
//! **Memory.** Entries are 16 B (hash, chunk index, N2 index, rank); `shards` passes each hold one
//! shard (the record uses ⌈payload bricks / 4,000,000⌉ shards).
//!
//! [`region_groups`] is the storm's variant: the groups of the payloads inside the storm's
//! region with their member count over the whole world, found without holding every entry.

use crate::budget::{Masks, NO_SLOT, Stat, bit, pad16};
use vx_bench::json::{Json, ObjBuilder};
use vx_jobs::{Chunking, JobSystem};
use vx_voxel::node::BRICK_REF_UNIFORM;
use vx_voxel::{EntryValue, VoxelGridView};

/// The dedup configurations.
pub const DEDUP_CONFIGS: [&str; 3] = ["all_payloads", "after_n1a", "after_n1b"];

/// Dedup counters of one row, per configuration.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DedupRow {
    /// Payload bricks.
    pub bricks: [u64; 3],
    /// Distinct payloads (groups with a member in the row).
    pub unique: [u64; 3],
    /// Σ pad16(len) over every payload brick.
    pub bytes_all: [u64; 3],
    /// Σ pad16(len) over the distinct payloads.
    pub bytes_unique: [u64; 3],
}

/// Dedup results.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dedup {
    /// Per row.
    pub rows: Vec<DedupRow>,
    /// Chunk scope, whole world: (group, chunk) pairs per configuration.
    pub chunk_unique: [u64; 3],
    /// Chunk scope: Σ pad16(len) over the (group, chunk) pairs.
    pub chunk_bytes_unique: [u64; 3],
    /// Groups that share a hash with an earlier group of different bytes.
    pub hash_equal_byte_different_groups: u64,
    /// Largest group (every payload, whole world).
    pub largest_group: u64,
    /// Shards used.
    pub shards: u64,
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    h: u64,
    ci: u32,
    bi: u16,
    rank: u16,
}

fn node_ref_of<V: VoxelGridView + ?Sized>(view: &V, ci: usize) -> Option<u32> {
    match view.entry(view.extent().chunk_at(ci))?.value() {
        EntryValue::Node { node_ref } => Some(node_ref),
        _ => None,
    }
}

fn payload_bytes<V: VoxelGridView + ?Sized>(view: &V, ci: usize, rank: usize) -> &[u8] {
    let r = node_ref_of(view, ci).expect("a payload lies in a Node");
    view.payload(r, view.node(r).brick_ref[rank]).bytes()
}

/// The payload entries of chunk `ci` whose hash falls in shard `s` of `shards`.
fn entries<V: VoxelGridView + ?Sized>(
    view: &V,
    ci: usize,
    hash: fn(&[u8]) -> u64,
    shards: u64,
    s: u64,
) -> Vec<Entry> {
    let Some(r) = node_ref_of(view, ci) else { return Vec::new() };
    let n = view.node(r);
    let mut out = Vec::new();
    let mut rank = 0;
    for bi in 0..512 {
        if !n.masks.is_nonempty(bi) {
            continue;
        }
        let br = n.brick_ref[rank];
        if br & BRICK_REF_UNIFORM == 0 {
            let h = hash(view.payload(r, br).bytes());
            if h % shards == s {
                out.push(Entry { h, ci: ci as u32, bi: bi as u16, rank: rank as u16 });
            }
        }
        rank += 1;
    }
    out
}

/// Chunks per parallel batch.
const BATCH: usize = 8192;

/// Every entry of shard `s` (chunks filtered by `keep`), sorted by (hash, bytes, chunk, brick).
fn shard<V: VoxelGridView + Sync + ?Sized>(
    view: &V,
    jobs: &JobSystem,
    hash: fn(&[u8]) -> u64,
    shards: u64,
    s: u64,
    keep: &(dyn Fn(usize) -> bool + Sync),
) -> Vec<Entry> {
    let n = view.extent().chunk_count();
    let mut v: Vec<Entry> = Vec::new();
    let mut start = 0;
    while start < n {
        let len = BATCH.min(n - start);
        let parts = jobs.map_indices(len, Chunking::Len(64), |j| {
            if keep(start + j) { entries(view, start + j, hash, shards, s) } else { Vec::new() }
        });
        for p in parts {
            v.extend(p);
        }
        start += len;
    }
    let bytes = |e: &Entry| payload_bytes(view, e.ci as usize, e.rank as usize);
    v.sort_unstable_by(|x, y| {
        x.h.cmp(&y.h).then_with(|| bytes(x).cmp(bytes(y))).then((x.ci, x.bi).cmp(&(y.ci, y.bi)))
    });
    v
}

/// Calls `f(hash_run_start, group)` for every group (run of equal bytes) of a sorted shard.
fn for_groups<V: VoxelGridView + ?Sized>(view: &V, v: &[Entry], mut f: impl FnMut(bool, &[Entry], usize)) {
    let bytes = |e: &Entry| payload_bytes(view, e.ci as usize, e.rank as usize);
    let mut g0 = 0;
    while g0 < v.len() {
        let b0 = bytes(&v[g0]);
        let mut g1 = g0 + 1;
        while g1 < v.len() && v[g1].h == v[g0].h && bytes(&v[g1]) == b0 {
            g1 += 1;
        }
        let first_of_hash = g0 == 0 || v[g0 - 1].h != v[g0].h;
        f(first_of_hash, &v[g0..g1], b0.len());
        g0 = g1;
    }
}

/// Exact dedup per row (`member[ci]`'s bit r: chunk ci lies in row r) and configuration.
#[allow(clippy::too_many_arguments)]
pub fn dedup<V: VoxelGridView + Sync + ?Sized>(
    view: &V,
    jobs: &JobSystem,
    slot: &[u32],
    masks: &[Masks],
    member: &[u32],
    nrows: usize,
    hash: fn(&[u8]) -> u64,
    shards: u64,
) -> Dedup {
    let mut d = Dedup { rows: vec![DedupRow::default(); nrows], shards, ..Default::default() };
    let mut gid: u64 = 0;
    let mut last_row = vec![[0u64; 3]; nrows];
    let mut last_chunk = [(0u64, 0u32); 3];
    for s in 0..shards {
        let v = shard(view, jobs, hash, shards, s, &|_| true);
        for_groups(view, &v, |first_of_hash, g, len| {
            gid += 1;
            d.hash_equal_byte_different_groups += u64::from(!first_of_hash);
            d.largest_group = d.largest_group.max(g.len() as u64);
            let pad = pad16(len as u64);
            for e in g {
                let (ci, bi) = (e.ci as usize, e.bi as usize);
                debug_assert_ne!(slot[ci], NO_SLOT);
                let m = &masks[slot[ci] as usize];
                let keep = [true, !bit(&m.def[0], bi), !bit(&m.def[1], bi)];
                let mut bits = member[ci];
                while bits != 0 {
                    let r = bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    let row = &mut d.rows[r];
                    for c in 0..3 {
                        if keep[c] {
                            row.bricks[c] += 1;
                            row.bytes_all[c] += pad;
                            if last_row[r][c] != gid {
                                last_row[r][c] = gid;
                                row.unique[c] += 1;
                                row.bytes_unique[c] += pad;
                            }
                        }
                    }
                }
                for c in 0..3 {
                    if keep[c] && last_chunk[c] != (gid, e.ci) {
                        last_chunk[c] = (gid, e.ci);
                        d.chunk_unique[c] += 1;
                        d.chunk_bytes_unique[c] += pad;
                    }
                }
            }
        });
    }
    d
}

/// The chunk-scope context of the whole world (row 0).
pub fn chunk_scope_json(d: &Dedup, whole: &Stat) -> Json {
    let mut o = ObjBuilder::new();
    for (c, name) in DEDUP_CONFIGS.iter().enumerate() {
        let all = d.rows[0].bytes_all[c];
        let base = if c == 0 { whole.bytes_r } else { whole.def[c - 1].bytes_ra };
        o.push(
            name,
            ObjBuilder::new()
                .put("group_chunk_pairs", Json::u64(d.chunk_unique[c]))
                .put("unique_payload_bytes_pad16", Json::u64(d.chunk_bytes_unique[c]))
                .put("bytes_saved", Json::u64(all - d.chunk_bytes_unique[c]))
                .put("bytes_r_base_minus_saved", Json::u64(base - (all - d.chunk_bytes_unique[c])))
                .build(),
        );
    }
    o.build()
}

/// The groups of the payloads in a region (chunks with `in_region(ci)`), each with its member
/// count over the whole world, for the storm's "shared payloads un-shared" counter.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RegionGroups {
    /// (chunk index << 16 | N2 index, group) of every region payload brick, sorted.
    keys: Vec<(u64, u32)>,
    /// Whether the brick left its group (edited).
    removed: Vec<bool>,
    /// Current members per group (whole world).
    pub count: Vec<u32>,
    /// pad16(len) per group.
    pub pad: Vec<u64>,
}

impl RegionGroups {
    /// Region payload bricks (members at the start).
    pub fn members(&self) -> u64 {
        self.keys.len() as u64
    }

    /// Groups (distinct payloads) of the region.
    pub fn groups(&self) -> u64 {
        self.count.len() as u64
    }

    /// (chunk index << 16 | N2 index, members, pad16(len)) of every region payload brick.
    #[cfg(test)]
    pub fn per_brick(&self) -> Vec<(u64, u32, u64)> {
        self.keys.iter().map(|&(k, g)| (k, self.count[g as usize], self.pad[g as usize])).collect()
    }

    /// Brick (ci, bi) is edited: it leaves its group. Returns (whether the group had at least
    /// two members, the group's pad16(len)) if the brick was still a member.
    pub fn take(&mut self, ci: usize, bi: usize) -> Option<(bool, u64)> {
        let k = ((ci as u64) << 16) | bi as u64;
        let i = self.keys.binary_search_by_key(&k, |e| e.0).ok()?;
        if self.removed[i] {
            return None;
        }
        self.removed[i] = true;
        let g = self.keys[i].1 as usize;
        let shared = self.count[g] >= 2;
        self.count[g] -= 1;
        Some((shared, self.pad[g]))
    }
}

/// Builds the [`RegionGroups`] of the payloads in the chunks with `in_region(ci)`.
pub fn region_groups<V: VoxelGridView + Sync + ?Sized>(
    view: &V,
    jobs: &JobSystem,
    in_region: &(dyn Fn(usize) -> bool + Sync),
    hash: fn(&[u8]) -> u64,
) -> RegionGroups {
    let v = shard(view, jobs, hash, 1, 0, in_region);
    // Representatives (hash, chunk index, rank) in (hash, bytes) order.
    let mut reps: Vec<(u64, u32, u16)> = Vec::new();
    let mut keys = Vec::with_capacity(v.len());
    let mut pad = Vec::new();
    for_groups(view, &v, |_, g, len| {
        let gi = reps.len() as u32;
        reps.push((g[0].h, g[0].ci, g[0].rank));
        pad.push(pad16(len as u64));
        for e in g {
            keys.push((((e.ci as u64) << 16) | e.bi as u64, gi));
        }
    });
    drop(v);
    keys.sort_unstable();
    // Count every payload of the world that equals a representative (by bytes).
    let n = view.extent().chunk_count();
    let mut count = vec![0u32; reps.len()];
    let mut start = 0;
    while start < n {
        let len = BATCH.min(n - start);
        let parts = jobs.map_indices(len, Chunking::Len(64), |j| {
            let ci = start + j;
            let mut hits: Vec<u32> = Vec::new();
            let Some(r) = node_ref_of(view, ci) else { return hits };
            for &br in view.node(r).brick_ref {
                if br & BRICK_REF_UNIFORM != 0 {
                    continue;
                }
                let b = view.payload(r, br).bytes();
                let h = hash(b);
                let mut g = reps.partition_point(|x| x.0 < h);
                while g < reps.len() && reps[g].0 == h {
                    if payload_bytes(view, reps[g].1 as usize, reps[g].2 as usize) == b {
                        hits.push(g as u32);
                        break;
                    }
                    g += 1;
                }
            }
            hits
        });
        for p in parts {
            for g in p {
                count[g as usize] += 1;
            }
        }
        start += len;
    }
    let removed = vec![false; keys.len()];
    RegionGroups { keys, removed, count, pad }
}
