//! The DS5 storm under deferral (ADR 0027 brief §3.6): which deferred bricks each blast forces
//! back into the store, and what they cost.
//!
//! **Storm.** B-0008's: `repair::DS5_BLASTS` carves of radius `repair::DS5_RADIUS` at
//! `repair::blast_column`'s columns (seed 0x5EED0D55), blast i at tick `tick0 + 6 i`, starting
//! from the world after B-ID-1's blasts. Mode A's side structures are not built here (they do not
//! change the world); the mode B `WorkMeter` per blast is recorded for the identity with B-0008.
//!
//! **Deferred sets** at storm start, by the exact predicates over the whole world (512-bit masks
//! per chunk): P1 = N1a, P2 = P3 = N1b. Per blast with `changed` and `exposure_changed` of its
//! `EditReport` (ADR 0020 §8) and each policy's set D:
//!
//! * touched `T = D ∩ changed`;
//! * P1, P2: exposed `X = (D ∩ exposure_changed) ∖ T`; P3: invariant `I = {b ∈ D ∖ T : a face
//!   neighbour of b ∈ changed}`;
//! * un-deferred `M = T ∪ X` (or `T ∪ I`), then `D ← D ∖ M`;
//! * admission bound `A` = bricks of D overlapping the op's AABB (before the apply).
//!
//! Bytes are the payloads' stored lengths before the apply (`pad16` and raw), split T / X (I);
//! regenerated voxels `512·|M|`; chunks = distinct chunks holding M. Context per blast (policy
//! independent): copy-on-write upload of the changed bricks' payloads after the apply under the
//! base, `occ_aligned_8` (+4 B) and cell-mask (+8 B) lengths, 4 B per `brick_ref` patch (changed
//! bricks non-empty after the apply); ids the exposed-only policy allocates (`|X_P1| + |T_P1 ∩
//! non-empty after|`: under carves a brick leaves N1a exactly when it turns exposed, checked
//! below); payloads that leave a shared exact-dedup group (pool scope, every payload, first
//! change of a brick only; re-sharing of new content is not counted) and the bytes the pool
//! loses (`pad16(len)` each).
//!
//! **Checks** (each must be 0), every `check_every` blasts and at the end, over the chunks of
//! `repair::region` (every changed brick lies inside it: counted): P1's D equals N1a recomputed
//! from scratch, P3's D equals N1b recomputed; P2's D lies in N1a and equals N1b(start) ∩ P1's D;
//! no deferred brick holds a surface voxel (no visible pending brick), per policy. Every brick of
//! every M is regenerated with `Fixture::chunk` and compared byte for byte with its stored content
//! before the apply (fixtures only). Touched bricks whose content was not captured: 0.

#![allow(clippy::needless_range_loop)] // index loops over parallel per-predicate arrays

use crate::budget::{
    DIRS, NO_SLOT, Stored, bit, classify, clear, matches_generated, pad16, popcount, stored,
};
use crate::budget_dedup::{RegionGroups, region_groups};
use crate::repair::{blast_column, blast_op, dist_json, region};
use crate::views::top_voxel;
use std::collections::{BTreeMap, BTreeSet};
use vx_bench::json::{Json, ObjBuilder};
use vx_fixtures::Fixture;
use vx_jobs::{Chunking, JobSystem};
use vx_voxel::node::BRICK_REF_UNIFORM;
use vx_voxel::{BrickKey, ChunkKey, EntryValue, VoxelGridView, VoxelWorld, WorkMeter};

/// The policies.
pub const POLICIES: [&str; 3] = ["p1_n1a_exposure_lists", "p2_n1b_exposure_lists", "p3_n1b_invariant"];

/// Storm options.
pub struct StormOpts {
    /// Seed of the blast columns.
    pub seed: u64,
    /// Blasts.
    pub blasts: u64,
    /// Tick of blast 0.
    pub tick0: u64,
    /// Region check period in blasts (and at the end).
    pub check_every: u64,
    /// The fixture (regeneration), `None` for synthetic worlds.
    pub fixture: Option<Fixture>,
    /// Dedup hash.
    pub hash: fn(&[u8]) -> u64,
    /// Prefix of the progress lines on stderr.
    pub log: String,
}

/// Deferred state: per chunk with a deferred brick, masks per policy plus N1b at start.
struct State {
    slot: Vec<u32>,
    d: Vec<[[u64; 8]; 4]>,
}

impl State {
    fn get(&self, ci: usize, bi: usize, p: usize) -> bool {
        let s = self.slot[ci];
        s != NO_SLOT && bit(&self.d[s as usize][p], bi)
    }

    fn clear(&mut self, ci: usize, bi: usize, p: usize) {
        let s = self.slot[ci];
        if s != NO_SLOT {
            clear(&mut self.d[s as usize][p], bi);
        }
    }

    fn count(&self, p: usize) -> u64 {
        self.d.iter().map(|m| popcount(&m[p])).sum()
    }
}

/// One policy's counters of one blast.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PolicyBlast {
    /// |A|.
    pub a: u64,
    /// |T|.
    pub t: u64,
    /// |X| (P1, P2) or |I| (P3).
    pub x: u64,
    /// |M|.
    pub m: u64,
    /// Payload bricks of M.
    pub m_payload: u64,
    /// Σ pad16(len) over T's payloads.
    pub t_pad: u64,
    /// Σ pad16(len) over X's (I's) payloads (W1's extra upload).
    pub x_pad: u64,
    /// Σ len over M's payloads.
    pub m_len: u64,
    /// Distinct chunks holding M.
    pub chunks: u64,
}

const PB_NAMES: [&str; 11] = [
    "admission_bound_bricks",
    "touched_bricks",
    "exposed_or_invariant_bricks",
    "un_deferred_bricks",
    "un_deferred_payload_bricks",
    "touched_payload_bytes_pad16",
    "w1_extra_upload_bytes_pad16",
    "un_deferred_payload_bytes_pad16",
    "un_deferred_payload_bytes_len",
    "regenerated_voxels",
    "chunks_to_regenerate",
];

impl PolicyBlast {
    fn values(&self) -> [u64; 11] {
        [
            self.a,
            self.t,
            self.x,
            self.m,
            self.m_payload,
            self.t_pad,
            self.x_pad,
            self.t_pad + self.x_pad,
            self.m_len,
            512 * self.m,
            self.chunks,
        ]
    }
}

/// One blast.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Blast {
    /// Blast index.
    pub index: u64,
    /// Tick.
    pub tick: u64,
    /// Centre voxel.
    pub centre: [i32; 3],
    /// Per policy.
    pub p: [PolicyBlast; 3],
    /// Policy-independent counters ([`SHARED_NAMES`]).
    pub shared: [u64; 11],
    /// The apply's work meter.
    pub meter: WorkMeter,
}

const SHARED_NAMES: [&str; 11] = [
    "changed_bricks",
    "exposure_changed_bricks",
    "voxels_removed",
    "ids_allocated_exposed_only",
    "cow_payload_bricks",
    "cow_upload_bytes_base",
    "cow_upload_bytes_occ_aligned_8",
    "cow_upload_bytes_cell_mask",
    "cow_brick_ref_patch_bytes",
    "shared_payloads_unshared",
    "dedup_bytes_lost",
];

/// A region check.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Check {
    /// After this many blasts (indices `0..after`).
    pub after: u64,
    /// Chunks classified.
    pub chunks: u64,
    /// |D_P1 Δ N1a(t)|.
    pub p1_vs_n1a: u64,
    /// |D_P3 Δ N1b(t)|.
    pub p3_vs_n1b: u64,
    /// |D_P2 ∖ N1a(t)|.
    pub p2_not_in_n1a: u64,
    /// |D_P2 Δ (N1b(start) ∩ D_P1)|.
    pub p2_vs_n1b_start_and_p1: u64,
    /// Deferred bricks with a surface voxel, per policy.
    pub visible_pending: [u64; 3],
    /// Deferred bricks in the region at the check, per policy (context).
    pub deferred: [u64; 3],
}

impl Check {
    fn bad(&self) -> u64 {
        self.p1_vs_n1a
            + self.p3_vs_n1b
            + self.p2_not_in_n1a
            + self.p2_vs_n1b_start_and_p1
            + self.visible_pending.iter().sum::<u64>()
    }
}

/// Whole-world bytes: R, and R with marker A per policy.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bytes {
    /// Accounting R.
    pub r: u64,
    /// R with marker A per policy.
    pub ra: [u64; 3],
    /// Deferred bricks per policy.
    pub deferred: [u64; 3],
}

/// Results of the storm.
#[derive(Clone, Debug, Default)]
pub struct Storm {
    /// Blasts requested.
    pub blasts_requested: u64,
    /// Blasts applied.
    pub applied: u64,
    /// Blasts skipped (column without a voxel).
    pub skipped: u64,
    /// Per applied blast.
    pub blasts: Vec<Blast>,
    /// Region checks.
    pub checks: Vec<Check>,
    /// (chunks regenerated, bricks compared, mismatches).
    pub regen: (u64, u64, u64),
    /// Whether regeneration applies (a fixture).
    pub regen_applicable: bool,
    /// Changed bricks outside the tracked region (must be 0).
    pub changed_outside_region: u64,
    /// Touched deferred bricks without captured content (must be 0).
    pub touched_without_capture: u64,
    /// Region chunks.
    pub region_chunks: u64,
    /// Region payload bricks grouped and their groups at start.
    pub region_groups: (u64, u64),
    /// Bytes at start and at end.
    pub start: Bytes,
    /// Bytes at end.
    pub end: Bytes,
}

/// (R, R^A per mask) of one chunk with deferred masks `ds` (`None`: nothing deferred).
fn chunk_bytes(view: &VoxelWorld, key: ChunkKey, ds: Option<&[[u64; 8]; 4]>) -> (u64, [u64; 3]) {
    let Some(EntryValue::Node { node_ref }) = view.entry(key).map(|e| e.value()) else {
        return (8, [8; 3]);
    };
    let n = view.node(node_ref);
    let head = 8 + 144 + pad16(8 * n.brick_ref.len() as u64);
    let (mut r, mut ra) = (head, [head; 3]);
    let mut rank = 0;
    for bi in 0..512 {
        if !n.masks.is_nonempty(bi) {
            continue;
        }
        let br = n.brick_ref[rank];
        rank += 1;
        if br & BRICK_REF_UNIFORM != 0 {
            continue;
        }
        let pad = pad16(view.payload(node_ref, br).bytes().len() as u64);
        r += pad;
        for (p, x) in ra.iter_mut().enumerate() {
            if !ds.is_some_and(|d| bit(&d[p], bi)) {
                *x += pad;
            }
        }
    }
    (r, ra)
}

/// Chunks per parallel batch.
const BATCH: usize = 8192;

/// Classifies the whole world: the deferred state and the bytes at start.
fn start_state(view: &VoxelWorld, jobs: &JobSystem) -> (State, Bytes) {
    let e = view.extent();
    let n = e.chunk_count();
    let mut st = State { slot: vec![NO_SLOT; n], d: Vec::new() };
    let mut b = Bytes::default();
    let mut start = 0;
    while start < n {
        let len = BATCH.min(n - start);
        let part = jobs.map_indices(len, Chunking::Len(16), |j| {
            let key = e.chunk_at(start + j);
            let d = classify(view, key).and_then(|c| {
                let m = c.masks;
                (m.def[0] != [0; 8] || m.def[1] != [0; 8]).then_some([m.def[0], m.def[1], m.def[1], m.def[1]])
            });
            (chunk_bytes(view, key, d.as_ref()), d)
        });
        for (j, ((r, ra), d)) in part.into_iter().enumerate() {
            b.r += r;
            for p in 0..3 {
                b.ra[p] += ra[p];
            }
            if let Some(d) = d {
                st.slot[start + j] = st.d.len() as u32;
                st.d.push(d);
            }
        }
        start += len;
    }
    for p in 0..3 {
        b.deferred[p] = st.count(p);
    }
    (st, b)
}

/// The bytes with the state's masks (end of the storm).
fn end_bytes(view: &VoxelWorld, jobs: &JobSystem, st: &State) -> Bytes {
    let e = view.extent();
    let n = e.chunk_count();
    let mut b = Bytes::default();
    let mut start = 0;
    while start < n {
        let len = BATCH.min(n - start);
        let part = jobs.map_indices(len, Chunking::Len(64), |j| {
            let ci = start + j;
            let s = st.slot[ci];
            chunk_bytes(view, e.chunk_at(ci), (s != NO_SLOT).then(|| &st.d[s as usize]))
        });
        for (r, ra) in part {
            b.r += r;
            for p in 0..3 {
                b.ra[p] += ra[p];
            }
        }
        start += len;
    }
    for p in 0..3 {
        b.deferred[p] = st.count(p);
    }
    b
}

/// The chunk indices of `repair::region` (clipped to the extent), ascending.
fn region_chunks(view: &VoxelWorld) -> Vec<usize> {
    let e = view.extent();
    let (lo, hi) = region(view);
    let (mc, s) = (e.min_chunk(), e.size_chunks());
    let lo_c = [0, 1, 2].map(|a| ((lo[a] >> 3) as i32).max(mc.to_array()[a]));
    let hi_c = [0, 1, 2].map(|a| ((hi[a] >> 3) as i32).min(mc.to_array()[a] + s[a] as i32 - 1));
    let mut v = Vec::new();
    for z in lo_c[2]..=hi_c[2] {
        for y in lo_c[1]..=hi_c[1] {
            for x in lo_c[0]..=hi_c[0] {
                v.push(e.chunk_index(ChunkKey::lod0(x, y, z)).expect("clipped to the extent"));
            }
        }
    }
    v.sort_unstable();
    v
}

/// Recomputes the predicates on `chunks` and compares them with the state.
fn region_check(view: &VoxelWorld, jobs: &JobSystem, st: &State, chunks: &[usize], after: u64) -> Check {
    let e = view.extent();
    let parts = jobs.map_indices(chunks.len(), Chunking::Len(16), |j| {
        let ci = chunks[j];
        let mut c = Check { chunks: 1, ..Default::default() };
        let class = classify(view, e.chunk_at(ci));
        let zero = [[0u64; 8]; 4];
        let d = match st.slot[ci] {
            NO_SLOT => &zero,
            s => &st.d[s as usize],
        };
        let (a, b, sigma) = match &class {
            Some(k) => (k.masks.def[0], k.masks.def[1], Some(&k.sigma)),
            None => ([0; 8], [0; 8], None),
        };
        for w in 0..8 {
            c.p1_vs_n1a += (d[0][w] ^ a[w]).count_ones() as u64;
            c.p3_vs_n1b += (d[2][w] ^ b[w]).count_ones() as u64;
            c.p2_not_in_n1a += (d[1][w] & !a[w]).count_ones() as u64;
            c.p2_vs_n1b_start_and_p1 += (d[1][w] ^ (d[3][w] & d[0][w])).count_ones() as u64;
        }
        for p in 0..3 {
            c.deferred[p] = popcount(&d[p]);
            for bi in 0..512 {
                if bit(&d[p], bi) && sigma.is_none_or(|s| s[bi] > 0) {
                    c.visible_pending[p] += 1;
                }
            }
        }
        c
    });
    let mut out = Check { after, ..Default::default() };
    for c in parts {
        out.chunks += c.chunks;
        out.p1_vs_n1a += c.p1_vs_n1a;
        out.p3_vs_n1b += c.p3_vs_n1b;
        out.p2_not_in_n1a += c.p2_not_in_n1a;
        out.p2_vs_n1b_start_and_p1 += c.p2_vs_n1b_start_and_p1;
        for p in 0..3 {
            out.visible_pending[p] += c.visible_pending[p];
            out.deferred[p] += c.deferred[p];
        }
    }
    out
}

/// (chunk index, N2 index) of a brick inside the extent.
fn locate(view: &VoxelWorld, k: BrickKey) -> Option<(usize, usize)> {
    Some((view.extent().chunk_index(k.chunk())?, k.n2_in_chunk()))
}

/// A storm in progress: the deferred state, the dedup groups of the region and the results.
pub struct Session {
    st: State,
    groups: RegionGroups,
    in_region: Vec<bool>,
    rchunks: Vec<usize>,
    skip_exposure: bool,
    /// Results so far.
    pub out: Storm,
}

impl Session {
    /// Classifies `world` (the deferred sets at storm start) and groups the region's payloads.
    pub fn start(world: &VoxelWorld, jobs: &JobSystem, hash: fn(&[u8]) -> u64, fixture: bool) -> Session {
        let e = world.extent();
        let (st, start) = start_state(world, jobs);
        let rchunks = region_chunks(world);
        let mut in_region = vec![false; e.chunk_count()];
        for &ci in &rchunks {
            in_region[ci] = true;
        }
        let groups = region_groups(world, jobs, &|ci| in_region[ci], hash);
        let out = Storm {
            regen_applicable: fixture,
            region_chunks: rchunks.len() as u64,
            region_groups: (groups.members(), groups.groups()),
            start,
            ..Default::default()
        };
        Session { st, groups, in_region, rchunks, skip_exposure: false, out }
    }

    /// Plants a fault (tests): P1 and P2 ignore `exposure_changed`.
    #[cfg(test)]
    pub fn plant_skip_exposure(&mut self) {
        self.skip_exposure = true;
    }

    /// Whether brick `k` is deferred under policy `p` (`p` = 3: N1b at start).
    #[cfg(test)]
    pub fn deferred(&self, world: &VoxelWorld, k: BrickKey, p: usize) -> bool {
        locate(world, k).is_some_and(|(ci, bi)| self.st.get(ci, bi, p))
    }

    /// Applies `op` at `tick` and records blast `index` (centre voxel `centre`).
    #[allow(clippy::too_many_arguments)]
    pub fn blast(
        &mut self,
        world: &mut VoxelWorld,
        jobs: &JobSystem,
        fixture: Option<&Fixture>,
        op: vx_voxel::EditOp,
        index: u64,
        tick: u64,
        centre: [i32; 3],
    ) {
        let e = world.extent();
        let (st, out) = (&mut self.st, &mut self.out);
        let mut blast = Blast { index, tick, centre, ..Default::default() };
        // Admission bound and the content of every deferred brick the op may touch.
        let mut cap: BTreeMap<BrickKey, Stored> = BTreeMap::new();
        if let Some(bb) = op.clipped_aabb(&e) {
            for bz in bb.lo.z >> 3..=bb.hi.z >> 3 {
                for by in bb.lo.y >> 3..=bb.hi.y >> 3 {
                    for bx in bb.lo.x >> 3..=bb.hi.x >> 3 {
                        let k = BrickKey::lod0(bx, by, bz);
                        let (ci, bi) = locate(world, k).expect("inside the extent");
                        let mut any = false;
                        for p in 0..3 {
                            if st.get(ci, bi, p) {
                                blast.p[p].a += 1;
                                any = true;
                            }
                        }
                        if any {
                            cap.insert(
                                k,
                                stored(&*world, k.chunk(), bi).expect("a deferred brick is non-empty"),
                            );
                        }
                    }
                }
            }
        }
        let r = world.apply(tick, &[op]);
        let changed: Vec<BrickKey> = r.report.changed.iter().map(|c| c.key).collect();
        let changed_set: BTreeSet<BrickKey> = changed.iter().copied().collect();
        let expo: &[BrickKey] = if self.skip_exposure { &[] } else { &r.report.exposure_changed };
        let mut regen: BTreeMap<BrickKey, Stored> = BTreeMap::new();
        // Ids the exposed-only policy allocates: P1's un-deferred bricks still non-empty.
        let mut ids = 0u64;
        for p in 0..3 {
            // brick -> touched
            let mut m: BTreeMap<BrickKey, bool> = BTreeMap::new();
            for &k in &changed {
                let (ci, bi) = locate(world, k).expect("changed bricks lie inside the extent");
                if st.get(ci, bi, p) {
                    m.insert(k, true);
                }
            }
            if p < 2 {
                for &k in expo {
                    let (ci, bi) = locate(world, k).expect("exposure bricks lie inside the extent");
                    if !changed_set.contains(&k) && st.get(ci, bi, p) {
                        m.entry(k).or_insert(false);
                    }
                }
            } else {
                for &k in &changed {
                    for d in DIRS {
                        let nb = BrickKey::lod0(k.x + d[0], k.y + d[1], k.z + d[2]);
                        let Some((ci, bi)) = locate(world, nb) else { continue };
                        if !changed_set.contains(&nb) && st.get(ci, bi, p) {
                            m.entry(nb).or_insert(false);
                        }
                    }
                }
            }
            let pb = &mut blast.p[p];
            let mut chunks = BTreeSet::new();
            for (&k, &touched) in &m {
                let (ci, bi) = locate(world, k).expect("inside");
                let content = match cap.get(&k) {
                    Some(s) => s.clone(),
                    None if touched => {
                        out.touched_without_capture += 1;
                        continue;
                    }
                    None => stored(&*world, k.chunk(), bi).expect("an untouched deferred brick is non-empty"),
                };
                if touched {
                    pb.t += 1;
                } else {
                    pb.x += 1;
                }
                if p == 0 && (!touched || stored(&*world, k.chunk(), bi).is_some()) {
                    ids += 1;
                }
                pb.m += 1;
                if let Stored::Payload(b) = &content {
                    let len = b.len() as u64;
                    pb.m_payload += 1;
                    pb.m_len += len;
                    if touched {
                        pb.t_pad += pad16(len);
                    } else {
                        pb.x_pad += pad16(len);
                    }
                }
                chunks.insert(k.chunk());
                st.clear(ci, bi, p);
                regen.entry(k).or_insert(content);
            }
            pb.chunks = chunks.len() as u64;
        }
        // Policy-independent counters.
        let mut sh = [0u64; 11];
        sh[0] = changed.len() as u64;
        sh[1] = r.report.exposure_changed.len() as u64;
        sh[2] = r.report.removed.iter().map(|&(_, n)| n).sum::<u64>();
        sh[3] = ids;
        for &k in &changed {
            let (ci, bi) = locate(world, k).expect("inside");
            if !self.in_region[ci] {
                out.changed_outside_region += 1;
            }
            match stored(&*world, k.chunk(), bi) {
                Some(Stored::Payload(b)) => {
                    let len = b.len() as u64;
                    sh[4] += 1;
                    sh[5] += pad16(len);
                    sh[6] += pad16(len + 4);
                    sh[7] += pad16(len + 8);
                    sh[8] += 4;
                }
                Some(Stored::Inline(_)) => sh[8] += 4,
                None => {}
            }
            if let Some((true, pad)) = self.groups.take(ci, bi) {
                sh[9] += 1;
                sh[10] += pad;
            }
        }
        blast.shared = sh;
        blast.meter = r.meter;
        out.blasts.push(blast);
        out.applied += 1;
        // Regeneration of every un-deferred brick, compared with its content before the apply.
        if let Some(f) = fixture
            && !regen.is_empty()
        {
            let keys: Vec<ChunkKey> =
                regen.keys().map(|k| k.chunk()).collect::<BTreeSet<_>>().into_iter().collect();
            let gens = f.chunks(&keys, jobs);
            out.regen.0 += keys.len() as u64;
            for (k, s) in &regen {
                let g = &gens[keys.binary_search(&k.chunk()).expect("generated")];
                out.regen.1 += 1;
                out.regen.2 += u64::from(!matches_generated(s, g, k.n2_in_chunk()));
            }
        }
    }

    /// Recomputes the predicates on the region and compares them with the deferred sets.
    pub fn check(&mut self, world: &VoxelWorld, jobs: &JobSystem, after: u64) {
        let c = region_check(world, jobs, &self.st, &self.rchunks, after);
        self.out.checks.push(c);
    }

    /// The final check and bytes.
    pub fn finish(mut self, world: &VoxelWorld, jobs: &JobSystem, after: u64) -> Storm {
        self.check(world, jobs, after);
        self.out.end = end_bytes(world, jobs, &self.st);
        self.out
    }
}

/// Runs the storm on `world` (mutates it).
pub fn run(world: &mut VoxelWorld, jobs: &JobSystem, o: &StormOpts) -> Storm {
    let mut s = Session::start(world, jobs, o.hash, o.fixture.is_some());
    s.out.blasts_requested = o.blasts;
    eprintln!("{}: storm start state classified", o.log);
    for i in 0..o.blasts {
        let (x, z) = blast_column(world, o.seed, i);
        match top_voxel(&*world, x, z) {
            Some(top) => s.blast(
                world,
                jobs,
                o.fixture.as_ref(),
                blast_op(top),
                i,
                o.tick0 + 6 * i,
                [top.x, top.y, top.z],
            ),
            None => s.out.skipped += 1,
        }
        if (i + 1) % o.check_every.max(1) == 0 && i + 1 < o.blasts {
            s.check(world, jobs, i + 1);
        }
    }
    s.finish(world, jobs, o.blasts)
}

/// The largest sum over 10 consecutive blast indices (one second at DS5's rate; skipped blasts
/// count 0).
pub fn max_window(blasts: u64, idx: &[u64], v: &[u64], window: u64) -> u64 {
    let mut full = vec![0u64; blasts as usize];
    for (&i, &x) in idx.iter().zip(v) {
        full[i as usize] = x;
    }
    if full.is_empty() {
        return 0;
    }
    let w = (window as usize).min(full.len());
    let mut s: u64 = full[..w].iter().sum();
    let mut best = s;
    for j in w..full.len() {
        s = s + full[j] - full[j - w];
        best = best.max(s);
    }
    best
}

fn stats_json(blasts: u64, idx: &[u64], v: &[u64]) -> Json {
    let mut o = match dist_json(v) {
        Json::Obj(m) => m,
        _ => unreachable!("dist_json builds an object"),
    };
    o.push(("max_10_consecutive_blasts".into(), Json::u64(max_window(blasts, idx, v, 10))));
    o.push(("per_blast".into(), Json::Arr(v.iter().map(|&x| Json::u64(x)).collect())));
    Json::Obj(o)
}

fn blast_json(b: &Blast) -> Json {
    let mut pol = ObjBuilder::new();
    for (p, name) in POLICIES.iter().enumerate() {
        let mut o = ObjBuilder::new();
        for (k, n) in PB_NAMES.iter().zip(b.p[p].values()) {
            o.push(k, Json::u64(n));
        }
        pol.push(name, o.build());
    }
    let mut sh = ObjBuilder::new();
    for (k, n) in SHARED_NAMES.iter().zip(b.shared) {
        sh.push(k, Json::u64(n));
    }
    ObjBuilder::new()
        .put("index", Json::u64(b.index))
        .put("tick", Json::u64(b.tick))
        .put("centre_voxel", Json::Arr(b.centre.iter().map(|&c| Json::i64(c as i64)).collect()))
        .put("policies", pol.build())
        .put("shared", sh.build())
        .build()
}

/// The first blast with the largest `key` (`None` without blasts).
fn worst(blasts: &[Blast], key: impl Fn(&Blast) -> u64) -> Json {
    let mut best: Option<&Blast> = None;
    for b in blasts {
        if best.is_none_or(|w| key(b) > key(w)) {
            best = Some(b);
        }
    }
    best.map_or(Json::Null, blast_json)
}

fn bytes_json(b: &Bytes) -> Json {
    let mut ra = ObjBuilder::new();
    let mut d = ObjBuilder::new();
    for (p, name) in POLICIES.iter().enumerate() {
        ra.push(name, Json::u64(b.ra[p]));
        d.push(name, Json::u64(b.deferred[p]));
    }
    ObjBuilder::new()
        .put("bytes_r", Json::u64(b.r))
        .put("bytes_r_marker_a", ra.build())
        .put("deferred_bricks", d.build())
        .build()
}

impl Storm {
    /// Check failures (each must be 0).
    pub fn check_mismatches(&self) -> u64 {
        self.checks.iter().map(Check::bad).sum::<u64>()
            + self.regen.2
            + self.changed_outside_region
            + self.touched_without_capture
    }

    /// JSON counters.
    pub fn to_json(&self) -> Json {
        let idx: Vec<u64> = self.blasts.iter().map(|b| b.index).collect();
        let n = self.blasts_requested;
        let meter_names = [
            "ops",
            "chunk_ops",
            "voxels_tested",
            "bricks_materialized",
            "bricks_encoded",
            "aadf_slab_tests",
            "aadf_entries_recomputed",
            "sat_cells_updated",
        ];
        let mut meter = ObjBuilder::new();
        for (k, name) in meter_names.iter().enumerate() {
            let v: Vec<u64> = self
                .blasts
                .iter()
                .map(|b| {
                    let m = &b.meter;
                    [
                        m.ops,
                        m.chunk_ops,
                        m.voxels_tested,
                        m.bricks_materialized,
                        m.bricks_encoded,
                        m.aadf_slab_tests,
                        m.aadf_entries_recomputed,
                        m.sat_cells_updated,
                    ][k]
                })
                .collect();
            meter.push(name, dist_json(&v));
        }
        let mut pol = ObjBuilder::new();
        for (p, name) in POLICIES.iter().enumerate() {
            let mut c = ObjBuilder::new();
            for (k, cn) in PB_NAMES.iter().enumerate() {
                let v: Vec<u64> = self.blasts.iter().map(|b| b.p[p].values()[k]).collect();
                c.push(cn, stats_json(n, &idx, &v));
            }
            pol.push(
                name,
                ObjBuilder::new()
                    .put("deferred_bricks_at_start", Json::u64(self.start.deferred[p]))
                    .put("deferred_bricks_at_end", Json::u64(self.end.deferred[p]))
                    .put("bytes_r_marker_a_at_start", Json::u64(self.start.ra[p]))
                    .put("bytes_r_marker_a_at_end", Json::u64(self.end.ra[p]))
                    .put("per_blast", c.build())
                    .put("worst_blast_by_bytes", worst(&self.blasts, |b| b.p[p].t_pad + b.p[p].x_pad))
                    .put("worst_blast_by_bricks", worst(&self.blasts, |b| b.p[p].m))
                    .build(),
            );
        }
        let mut sh = ObjBuilder::new();
        for (k, cn) in SHARED_NAMES.iter().enumerate() {
            let v: Vec<u64> = self.blasts.iter().map(|b| b.shared[k]).collect();
            sh.push(cn, stats_json(n, &idx, &v));
        }
        let checks: Vec<Json> = self
            .checks
            .iter()
            .map(|c| {
                let arr = |a: &[u64; 3]| Json::Arr(a.iter().map(|&x| Json::u64(x)).collect());
                ObjBuilder::new()
                    .put("after_blasts", Json::u64(c.after))
                    .put("chunks", Json::u64(c.chunks))
                    .put("p1_vs_n1a_recomputed", Json::u64(c.p1_vs_n1a))
                    .put("p3_vs_n1b_recomputed", Json::u64(c.p3_vs_n1b))
                    .put("p2_not_in_n1a", Json::u64(c.p2_not_in_n1a))
                    .put("p2_vs_n1b_start_and_p1", Json::u64(c.p2_vs_n1b_start_and_p1))
                    .put("visible_pending_per_policy", arr(&c.visible_pending))
                    .put("deferred_in_region_per_policy", arr(&c.deferred))
                    .build()
            })
            .collect();
        ObjBuilder::new()
            .put("blasts_requested", Json::u64(self.blasts_requested))
            .put("blasts_applied", Json::u64(self.applied))
            .put("blasts_skipped_empty_column", Json::u64(self.skipped))
            .put("voxels_removed", Json::u64(self.blasts.iter().map(|b| b.shared[2]).sum()))
            .put("mode_b_work_meter_per_blast", meter.build())
            .put("blast_index", Json::Arr(idx.iter().map(|&i| Json::u64(i)).collect()))
            .put("start", bytes_json(&self.start))
            .put("end", bytes_json(&self.end))
            .put("policies", pol.build())
            .put("shared", sh.build())
            .put("region_checks", Json::Arr(checks))
            .put(
                "regeneration",
                ObjBuilder::new()
                    .put("applicable", Json::Bool(self.regen_applicable))
                    .put("chunks_regenerated", Json::u64(self.regen.0))
                    .put("bricks_compared", Json::u64(self.regen.1))
                    .put("mismatches", Json::u64(self.regen.2))
                    .build(),
            )
            .put(
                "region",
                ObjBuilder::new()
                    .put("chunks", Json::u64(self.region_chunks))
                    .put("payload_bricks_grouped", Json::u64(self.region_groups.0))
                    .put("groups", Json::u64(self.region_groups.1))
                    .build(),
            )
            .put("changed_bricks_outside_region", Json::u64(self.changed_outside_region))
            .put("touched_without_captured_content", Json::u64(self.touched_without_capture))
            .put(
                "statistics_note",
                Json::str("sum, mean, p99 and max over applied blasts; max_10_consecutive_blasts over blast indices (skipped blasts count 0)"),
            )
            .build()
    }
}
