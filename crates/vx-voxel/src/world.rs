//! The M1 `VoxelWorld` (ADR 0020 §4–§8, §10): a fixed, chunk-aligned LOD-0 extent with a dense
//! table of 8-byte chunk entries, a node table of serialised blobs, the `BrickId` allocator and
//! the chunk AADF.
//!
//! **Apply** (§7): the ops of a batch run in sequence order over their touched chunks (each chunk
//! on its own scratch; chunks in any order, on any number of threads), then the sequential
//! **commit pass** (§6) retires and allocates ids and rewrites the changed chunks in Morton order,
//! then the AADF upkeep (§5) runs. Representation changes are decided once per apply from the net
//! diff and the end content (§4).

use std::collections::{BTreeMap, BTreeSet};
use std::hash::Hasher;

use crate::aadf::{Sat, grow, upkeep_set};
use crate::brick::{EncodedBrick, encode_brick};
use crate::edit::EditOp;
use crate::entry::{ChunkEntry, EntryKind, EntryValue, LogicalEntry};
use crate::extent::{Extent, VoxelBox};
use crate::id::{BrickId, IdAllocator};
use crate::key::{BrickKey, CHUNK_EDGE, ChunkKey, MaterialId};
use crate::n2::{FACE_LAYER_MASKS, n2, n2_inv};
use crate::node::{BrickData, BrickIn, ChunkNode, NodeBrick};
use crate::query::{BrickView, IAabb, MixedBrick, OverlapSummary, VoxelQuery, VoxelStats};
use crate::report::{ApplyResult, ChangedBrick, DeltaChangedBrick, EditReport, PresentationDelta, WorkMeter};
use crate::scratch::{ChunkOutcome, ChunkScratch, StartRepr, apply_op_clipped};
use crate::view::{NodeView, VoxelGridView};
use vx_core::{IVec3, Rng, StableHasher};

/// Content for the world builder.
pub trait WorldSource {
    /// The material of LOD-0 voxel `p` (inside the extent).
    fn material(&self, p: IVec3) -> MaterialId;

    /// Optional fast path: `Some(m)` declares that every voxel of `chunk` has material `m`
    /// (`Some(0)`: all empty). The builder trusts it and does not sample the chunk.
    fn chunk_hint(&self, _chunk: ChunkKey) -> Option<MaterialId> {
        None
    }
}

impl<F: Fn(IVec3) -> MaterialId> WorldSource for F {
    fn material(&self, p: IVec3) -> MaterialId {
        self(p)
    }
}

/// Why the builder failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum BuildError {
    /// The content needs more than `u32::MAX` brick ids (possible in theory: a 2¹⁵-voxel extent
    /// holds up to 2³⁶ bricks).
    IdsExhausted,
}

impl core::fmt::Display for BuildError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "world build failed: {self:?}")
    }
}

impl std::error::Error for BuildError {}

/// The order in which an apply processes its touched chunks before the commit pass. Results are
/// identical for every order (tested); the option exists to test that.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ChunkOrder {
    /// Morton order of `ChunkKey`.
    #[default]
    Morton,
    /// Reversed Morton order.
    Reversed,
    /// A shuffle seeded by the value (vx-core counter RNG).
    Shuffled(u64),
}

/// Options of [`VoxelWorld::apply_with`]. Every option gives identical results.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ApplyOptions {
    /// Worker threads for the per-chunk phase (`std::thread::scope`, static contiguous split of
    /// the ordered chunk list). 0 and 1 run on the calling thread.
    pub threads: usize,
    /// Processing order of the per-chunk phase.
    pub chunk_order: ChunkOrder,
}

impl Default for ApplyOptions {
    fn default() -> Self {
        ApplyOptions { threads: 1, chunk_order: ChunkOrder::Morton }
    }
}

/// The M1 voxel world (see the module documentation).
#[derive(Clone)]
pub struct VoxelWorld {
    extent: Extent,
    dims: [usize; 3],
    entries: Vec<ChunkEntry>,
    occ: Vec<bool>,
    nodes: Vec<Option<ChunkNode>>,
    free_nodes: BTreeSet<u32>,
    nonempty: BTreeSet<ChunkKey>,
    ids: IdAllocator,
    sat: Sat,
    /// Applies since the build (ADR 0021 §5): 0 for a built world, +1 per apply.
    apply_seq: u64,
}

impl core::fmt::Debug for VoxelWorld {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("VoxelWorld")
            .field("extent", &self.extent)
            .field("nonempty_chunks", &self.nonempty.len())
            .field("ids_high_water", &self.ids.high_water())
            .finish()
    }
}

/// Per-brick information for the commit pass.
struct CommitBrick {
    key: BrickKey,
    outcome: usize,
    change: usize,
}

impl VoxelWorld {
    /// An all-empty world over `extent`.
    pub fn new(extent: Extent) -> VoxelWorld {
        /// All-empty content, declared per chunk so the builder samples nothing.
        struct EmptySource;
        impl WorldSource for EmptySource {
            fn material(&self, _p: IVec3) -> MaterialId {
                0
            }
            fn chunk_hint(&self, _chunk: ChunkKey) -> Option<MaterialId> {
                Some(0)
            }
        }
        VoxelWorld::build(extent, &EmptySource).expect("an empty world allocates no ids")
    }

    /// The world builder (§4, §6): builds from content canonically. All-empty chunks become
    /// Empty, chunks that are all non-empty in one material become Uniform (with a block of 512
    /// consecutive ids), anything else a Node (`edit_version` 0, ids in N2 rank order). Chunks
    /// are visited in Morton order on a fresh allocator.
    pub fn build<S: WorldSource + ?Sized>(extent: Extent, source: &S) -> Result<VoxelWorld, BuildError> {
        let s = extent.size_chunks();
        let dims = [s[0] as usize, s[1] as usize, s[2] as usize];
        let n = extent.chunk_count();
        let mut w = VoxelWorld {
            extent,
            dims,
            entries: vec![ChunkEntry::empty([0; 6]); n],
            occ: vec![false; n],
            nodes: Vec::new(),
            free_nodes: BTreeSet::new(),
            nonempty: BTreeSet::new(),
            ids: IdAllocator::new(),
            sat: Sat::new(&vec![false; n], dims),
            apply_seq: 0,
        };
        for key in extent.chunks_morton() {
            let ci = extent.chunk_index(key).expect("chunk of the extent");
            if let Some(m) = source.chunk_hint(key) {
                if m != 0 {
                    let base = w.ids.alloc_block(512).map_err(|_| BuildError::IdsExhausted)?;
                    w.entries[ci] = ChunkEntry::uniform(m, BrickId(base));
                    w.occ[ci] = true;
                    w.nonempty.insert(key);
                }
                continue;
            }
            let cmin = key.min_voxel();
            let mut bricks: Vec<(usize, EncodedBrick)> = Vec::new();
            let mut all_uniform: Option<Option<MaterialId>> = Some(None);
            for bi in 0..512 {
                let [bx, by, bz] = n2_inv(bi);
                let bmin = cmin + IVec3::new(bx as i32, by as i32, bz as i32) * 8;
                let mut m = [0u16; 512];
                for (vi, v) in m.iter_mut().enumerate() {
                    let [x, y, z] = n2_inv(vi);
                    *v = source.material(bmin + IVec3::new(x as i32, y as i32, z as i32));
                }
                let e = encode_brick(&m);
                all_uniform = match (&e, all_uniform) {
                    (EncodedBrick::Uniform(u), Some(None)) => Some(Some(*u)),
                    (EncodedBrick::Uniform(u), Some(Some(prev))) if *u == prev => Some(Some(prev)),
                    _ => None,
                };
                if e.is_nonempty() {
                    bricks.push((bi, e));
                }
            }
            if bricks.is_empty() {
                continue;
            }
            if let Some(Some(m)) = all_uniform {
                debug_assert_eq!(bricks.len(), 512);
                let base = w.ids.alloc_block(512).map_err(|_| BuildError::IdsExhausted)?;
                w.entries[ci] = ChunkEntry::uniform(m, BrickId(base));
            } else {
                let mut ins = Vec::with_capacity(bricks.len());
                for (bi, e) in &bricks {
                    let id = w.ids.alloc_block(1).map_err(|_| BuildError::IdsExhausted)?;
                    ins.push(BrickIn { index: *bi, id: BrickId(id), data: data_of(e) });
                }
                let node = ChunkNode::build(0, 0, &ins);
                let r = w.nodes.len() as u32;
                w.nodes.push(Some(node));
                w.entries[ci] = ChunkEntry::node(r);
            }
            w.occ[ci] = true;
            w.nonempty.insert(key);
        }
        w.sat = Sat::new(&w.occ, dims);
        let mut tests = 0u64;
        for ci in 0..n {
            if !w.occ[ci] {
                w.entries[ci] = ChunkEntry::empty(grow(&w.sat, w.coords(ci), &mut tests));
            }
        }
        Ok(w)
    }

    /// The extent.
    #[inline]
    pub fn extent(&self) -> Extent {
        self.extent
    }

    #[inline]
    fn coords(&self, ci: usize) -> [i32; 3] {
        let d = self.dims;
        [(ci % d[0]) as i32, ((ci / d[0]) % d[1]) as i32, (ci / (d[0] * d[1])) as i32]
    }

    /// The entry of a chunk, `None` outside the extent or for `lod > 0`.
    #[inline]
    pub fn chunk_entry(&self, key: ChunkKey) -> Option<ChunkEntry> {
        self.extent.chunk_index(key).map(|i| self.entries[i])
    }

    /// The node of a Node chunk.
    #[inline]
    pub fn chunk_node(&self, key: ChunkKey) -> Option<&ChunkNode> {
        let r = self.chunk_entry(key)?.node_ref()?;
        self.nodes[r as usize].as_ref()
    }

    /// The serialised blob (§4, `brick_ref_base = 0`) of a Node chunk.
    pub fn chunk_blob(&self, key: ChunkKey) -> Option<Vec<u8>> {
        self.chunk_node(key).map(|n| n.blob().to_vec())
    }

    /// Every chunk that is not Empty, in Morton order.
    pub fn nonempty_chunks(&self) -> impl Iterator<Item = ChunkKey> + '_ {
        self.nonempty.iter().copied()
    }

    fn node_ref_node(&self, r: u32) -> &ChunkNode {
        self.nodes[r as usize].as_ref().expect("live node reference")
    }

    /// The id of a non-empty LOD-0 brick at the current state (presentation bookkeeping).
    fn brick_id(&self, key: BrickKey) -> Option<BrickId> {
        let e = self.chunk_entry(key.chunk())?;
        let i = key.n2_in_chunk();
        match e.value() {
            EntryValue::Uniform { base, .. } => Some(BrickId(base.0 + i as u32)),
            EntryValue::Node { node_ref } => {
                let node = self.node_ref_node(node_ref);
                node.masks().is_nonempty(i).then(|| node.brick_ids()[node.masks().rank(i)])
            }
            _ => None,
        }
    }

    fn brick_nonempty(&self, key: BrickKey) -> bool {
        match self.chunk_entry(key.chunk()).map(|e| e.value()) {
            Some(EntryValue::Uniform { .. }) => true,
            Some(EntryValue::Node { node_ref }) => {
                self.node_ref_node(node_ref).masks().is_nonempty(key.n2_in_chunk())
            }
            _ => false,
        }
    }

    fn start_repr(&self, ci: usize) -> StartRepr<'_> {
        match self.entries[ci].value() {
            EntryValue::Uniform { material, .. } => StartRepr::Uniform(material),
            EntryValue::Node { node_ref } => StartRepr::Node(self.node_ref_node(node_ref)),
            _ => StartRepr::Empty,
        }
    }

    /// A scratch of a chunk's current content, for [`crate::apply_op_to_chunk`].
    pub fn chunk_scratch(&self, key: ChunkKey) -> ChunkScratch<'_> {
        match self.extent.chunk_index(key) {
            Some(ci) => ChunkScratch::new(key, self.start_repr(ci)),
            None => ChunkScratch::empty(key),
        }
    }

    /// Applies a batch of ops in sequence order (default options).
    pub fn apply(&mut self, tick: u64, ops: &[EditOp]) -> ApplyResult {
        self.apply_with(tick, ops, &ApplyOptions::default())
    }

    /// Applies a batch of ops in sequence order: per-chunk phase (in `opts.chunk_order`, on
    /// `opts.threads` threads), commit pass, AADF upkeep. The result does not depend on `opts`.
    ///
    /// Panics if the brick id space is exhausted.
    pub fn apply_with(&mut self, tick: u64, ops: &[EditOp], opts: &ApplyOptions) -> ApplyResult {
        let mut meter = WorkMeter { ops: ops.len() as u64, ..WorkMeter::default() };
        let clipped: Vec<Option<VoxelBox>> = ops.iter().map(|op| op.clipped_aabb(&self.extent)).collect();
        let mut per_chunk: BTreeMap<ChunkKey, Vec<u32>> = BTreeMap::new();
        for (i, b) in clipped.iter().enumerate() {
            let Some(b) = b else { continue };
            for z in (b.lo.z >> 6)..=(b.hi.z >> 6) {
                for y in (b.lo.y >> 6)..=(b.hi.y >> 6) {
                    for x in (b.lo.x >> 6)..=(b.hi.x >> 6) {
                        per_chunk.entry(ChunkKey::lod0(x, y, z)).or_default().push(i as u32);
                    }
                }
            }
        }
        meter.chunk_ops = per_chunk.values().map(|v| v.len() as u64).sum();
        let mut work: Vec<(ChunkKey, Vec<u32>)> = per_chunk.into_iter().collect();
        match opts.chunk_order {
            ChunkOrder::Morton => {}
            ChunkOrder::Reversed => work.reverse(),
            ChunkOrder::Shuffled(seed) => Rng::new(seed, 0, 0).shuffle(&mut work),
        }
        let mut outcomes = self.run_chunks(&work, ops, &clipped, opts.threads);
        outcomes.sort_by_key(|o| o.key);
        for o in &outcomes {
            meter.voxels_tested += o.voxels_tested;
            meter.bricks_materialized += o.bricks_materialized;
            meter.bricks_encoded += o.bricks_encoded;
        }
        outcomes.retain(|o| !o.changes.is_empty());
        self.commit(tick, outcomes, meter)
    }

    fn run_chunk(
        &self,
        key: ChunkKey,
        list: &[u32],
        ops: &[EditOp],
        clipped: &[Option<VoxelBox>],
    ) -> ChunkOutcome {
        let ci = self.extent.chunk_index(key).expect("touched chunks lie in the extent");
        let mut s = ChunkScratch::new(key, self.start_repr(ci));
        for &i in list {
            let b = clipped[i as usize].as_ref().expect("touched op has a clipped box");
            apply_op_clipped(&ops[i as usize], b, &mut s);
        }
        s.finish()
    }

    fn run_chunks(
        &self,
        work: &[(ChunkKey, Vec<u32>)],
        ops: &[EditOp],
        clipped: &[Option<VoxelBox>],
        threads: usize,
    ) -> Vec<ChunkOutcome> {
        let threads = threads.max(1).min(work.len().max(1));
        if threads == 1 {
            return work.iter().map(|(k, l)| self.run_chunk(*k, l, ops, clipped)).collect();
        }
        let part = work.len().div_ceil(threads);
        std::thread::scope(|s| {
            let handles: Vec<_> = work
                .chunks(part)
                .map(|slice| {
                    s.spawn(move || {
                        slice.iter().map(|(k, l)| self.run_chunk(*k, l, ops, clipped)).collect::<Vec<_>>()
                    })
                })
                .collect();
            handles.into_iter().flat_map(|h| h.join().expect("apply worker panicked")).collect()
        })
    }

    /// The commit pass (§6), chunk rewrite (§4), AADF upkeep (§5) and reports (§8).
    fn commit(&mut self, tick: u64, outcomes: Vec<ChunkOutcome>, mut meter: WorkMeter) -> ApplyResult {
        // Start ids and the retire / allocate / bump lists.
        let mut retire: Vec<(BrickKey, u32)> = Vec::new();
        let mut alloc: Vec<CommitBrick> = Vec::new();
        let mut bump: Vec<u32> = Vec::new();
        let mut end_ids: Vec<Vec<u32>> = Vec::with_capacity(outcomes.len());
        for (oi, o) in outcomes.iter().enumerate() {
            let ci = self.extent.chunk_index(o.key).expect("chunk in extent");
            let start = self.entries[ci].value();
            let mut ids = vec![u32::MAX; o.changes.len()];
            for (k, ch) in o.changes.iter().enumerate() {
                let key = o.key.brick(ch.index);
                let start_id = || -> u32 {
                    match start {
                        EntryValue::Uniform { base, .. } => base.0 + ch.index as u32,
                        EntryValue::Node { node_ref } => {
                            let node = self.node_ref_node(node_ref);
                            node.brick_ids()[node.masks().rank(ch.index)].0
                        }
                        _ => unreachable!("a non-empty start brick lies in a Uniform or Node chunk"),
                    }
                };
                match (ch.start_nonempty, ch.end.is_nonempty()) {
                    (true, false) => retire.push((key, start_id())),
                    (false, true) => alloc.push(CommitBrick { key, outcome: oi, change: k }),
                    (true, true) => {
                        let id = start_id();
                        ids[k] = id;
                        bump.push(id);
                    }
                    (false, false) => unreachable!("a changed brick is non-empty at one end"),
                }
            }
            end_ids.push(ids);
        }
        assert!(alloc.len() as u64 <= self.ids.available() + retire.len() as u64, "BrickId space exhausted");
        retire.sort_unstable_by_key(|&(k, _)| k);
        for &(_, id) in &retire {
            self.ids.retire(id);
        }
        alloc.sort_unstable_by_key(|c| c.key);
        let mut allocated: Vec<(BrickKey, BrickId)> = Vec::with_capacity(alloc.len());
        for c in &alloc {
            let id = self.ids.alloc_lowest().expect("checked above");
            end_ids[c.outcome][c.change] = id;
            allocated.push((c.key, BrickId(id)));
        }
        for &id in &bump {
            self.ids.bump(id);
        }

        // Rewrite every chunk with a net change, in Morton order.
        let mut became_nonempty: Vec<usize> = Vec::new();
        let mut became_empty: Vec<usize> = Vec::new();
        let mut changed_entries: Vec<ChunkKey> = Vec::new();
        for (oi, o) in outcomes.iter().enumerate() {
            let ci = self.extent.chunk_index(o.key).expect("chunk in extent");
            let start = self.entries[ci];
            let mut change_at = vec![usize::MAX; 512];
            for (k, ch) in o.changes.iter().enumerate() {
                change_at[ch.index] = k;
            }
            let new_node = {
                let mut ins: Vec<BrickIn<'_>> = Vec::new();
                let old_node = start.node_ref().map(|r| self.node_ref_node(r));
                for (i, &k) in change_at.iter().enumerate() {
                    if k != usize::MAX {
                        let ch = &o.changes[k];
                        if ch.end.is_nonempty() {
                            ins.push(BrickIn {
                                index: i,
                                id: BrickId(end_ids[oi][k]),
                                data: data_of(&ch.end),
                            });
                        }
                        continue;
                    }
                    match start.value() {
                        EntryValue::Uniform { material, base } => ins.push(BrickIn {
                            index: i,
                            id: BrickId(base.0 + i as u32),
                            data: BrickData::Uniform(material),
                        }),
                        EntryValue::Node { .. } => {
                            let node = old_node.expect("node entry");
                            if node.masks().is_nonempty(i) {
                                let rank = node.masks().rank(i);
                                ins.push(BrickIn {
                                    index: i,
                                    id: node.brick_ids()[rank],
                                    data: node.brick_data(rank),
                                });
                            }
                        }
                        _ => {}
                    }
                }
                if ins.is_empty() {
                    None
                } else {
                    let ev = match old_node {
                        Some(n) => n.edit_version().wrapping_add(1),
                        None => 1,
                    };
                    Some(ChunkNode::build(0, ev, &ins))
                }
            };
            let end_kind = match new_node {
                None => {
                    if let Some(r) = start.node_ref() {
                        self.nodes[r as usize] = None;
                        self.free_nodes.insert(r);
                    }
                    // AADF nibbles are written by the upkeep below.
                    self.entries[ci] = ChunkEntry::empty([0; 6]);
                    self.occ[ci] = false;
                    self.nonempty.remove(&o.key);
                    became_empty.push(ci);
                    EntryKind::Empty
                }
                Some(node) => {
                    let r = match start.node_ref() {
                        Some(r) => r,
                        None => match self.free_nodes.pop_first() {
                            Some(r) => r,
                            None => {
                                self.nodes.push(None);
                                (self.nodes.len() - 1) as u32
                            }
                        },
                    };
                    self.nodes[r as usize] = Some(node);
                    self.entries[ci] = ChunkEntry::node(r);
                    if start.kind() == EntryKind::Empty {
                        became_nonempty.push(ci);
                        self.occ[ci] = true;
                        self.nonempty.insert(o.key);
                    }
                    EntryKind::Node
                }
            };
            if end_kind != start.kind() {
                changed_entries.push(o.key);
            }
        }

        // AADF upkeep (§5).
        if !became_nonempty.is_empty() || !became_empty.is_empty() {
            let mut from = [usize::MAX; 3];
            for &ci in became_nonempty.iter().chain(&became_empty) {
                let c = self.coords(ci);
                for a in 0..3 {
                    from[a] = from[a].min(c[a] as usize);
                }
            }
            meter.sat_cells_updated += self.sat.update(&self.occ, from);
            let entries = &self.entries;
            let set = upkeep_set(
                self.dims,
                &self.occ,
                |i| entries[i].aadf().expect("empty at both ends"),
                &became_nonempty,
                &became_empty,
            );
            let became_empty_set: BTreeSet<usize> = became_empty.iter().copied().collect();
            for ci in set {
                let new = ChunkEntry::empty(grow(&self.sat, self.coords(ci), &mut meter.aadf_slab_tests));
                meter.aadf_entries_recomputed += 1;
                if !became_empty_set.contains(&ci) && self.entries[ci] != new {
                    changed_entries.push(self.extent.chunk_at(ci));
                }
                self.entries[ci] = new;
            }
        }
        changed_entries.sort_unstable();

        // Reports (§8).
        let mut removed: BTreeMap<MaterialId, u64> = BTreeMap::new();
        let mut added: BTreeMap<MaterialId, u64> = BTreeMap::new();
        let mut changed: Vec<ChangedBrick> = Vec::new();
        let mut delta_changed: Vec<DeltaChangedBrick> = Vec::new();
        for (oi, o) in outcomes.iter().enumerate() {
            for (m, n) in &o.removed {
                *removed.entry(*m).or_insert(0) += n;
            }
            for (m, n) in &o.added {
                *added.entry(*m).or_insert(0) += n;
            }
            for (k, ch) in o.changes.iter().enumerate() {
                let key = o.key.brick(ch.index);
                let block_mask = block_mask(&ch.changed);
                changed.push(ChangedBrick { key, block_mask });
                if ch.end.is_nonempty() {
                    let id = end_ids[oi][k];
                    delta_changed.push(DeltaChangedBrick {
                        key,
                        id: BrickId(id),
                        generation: self.ids.generation(id),
                        block_mask,
                    });
                }
            }
        }
        changed.sort_unstable_by_key(|c| c.key);
        delta_changed.sort_unstable_by_key(|c| c.key);
        let changed_set: BTreeSet<BrickKey> = changed.iter().map(|c| c.key).collect();
        let mut exposure: BTreeSet<BrickKey> = BTreeSet::new();
        for o in &outcomes {
            for ch in &o.changes {
                let key = o.key.brick(ch.index);
                for (f, mask) in FACE_LAYER_MASKS.iter().enumerate() {
                    if (0..8).all(|w| ch.occ_change[w] & mask[w] == 0) {
                        continue;
                    }
                    let d = face_dir(f);
                    let n = BrickKey::lod0(key.x + d[0], key.y + d[1], key.z + d[2]);
                    if self.extent.contains_brick(n) && !changed_set.contains(&n) && self.brick_nonempty(n) {
                        exposure.insert(n);
                    }
                }
            }
        }
        let exposure_changed: Vec<BrickKey> = exposure.into_iter().collect();
        let exposure_ids: Vec<(BrickKey, BrickId)> = exposure_changed
            .iter()
            .map(|&k| (k, self.brick_id(k).expect("exposure bricks are non-empty")))
            .collect();
        let retired: Vec<(BrickKey, BrickId)> = retire.iter().map(|&(k, id)| (k, BrickId(id))).collect();
        self.apply_seq += 1;
        ApplyResult {
            report: EditReport {
                tick,
                removed: removed.into_iter().filter(|&(_, n)| n != 0).collect(),
                added: added.into_iter().filter(|&(_, n)| n != 0).collect(),
                changed,
                exposure_changed,
            },
            delta: PresentationDelta {
                apply_seq: self.apply_seq,
                changed: delta_changed,
                retired,
                allocated,
                exposure_changed: exposure_ids,
                changed_entries,
            },
            meter,
        }
    }

    /// The logical content hash (§8): XXH64 (`StableHasher::new()`, seed 0) of the logical stream.
    /// Different edit histories that reach the same content hash alike.
    pub fn content_hash(&self) -> u64 {
        let mut h = StableHasher::new();
        self.write_logical_stream(&mut |b: &[u8]| h.write(b));
        h.finish()
    }

    /// The §8 logical stream that [`VoxelWorld::content_hash`] hashes, as bytes.
    pub fn content_hash_stream(&self) -> Vec<u8> {
        let mut v = Vec::new();
        self.write_logical_stream(&mut |b: &[u8]| v.extend_from_slice(b));
        v
    }

    /// For every non-Empty chunk in Morton order: `lod` (1 byte), x, y, z (i32 LE), both masks
    /// (8 u64 LE each); then per non-empty brick in N2 rank order `0x01, material u16 LE` if
    /// uniform, else `0x02, payload length u32 LE, payload bytes`. A Uniform chunk is written as
    /// a Node of 512 uniform bricks.
    fn write_logical_stream(&self, out: &mut dyn FnMut(&[u8])) {
        for &key in &self.nonempty {
            out(&[key.lod]);
            out(&key.x.to_le_bytes());
            out(&key.y.to_le_bytes());
            out(&key.z.to_le_bytes());
            match self.chunk_entry(key).map(|e| e.value()) {
                Some(EntryValue::Uniform { material, .. }) => {
                    for _ in 0..16 {
                        out(&u64::MAX.to_le_bytes());
                    }
                    for _ in 0..512 {
                        out(&[0x01]);
                        out(&material.to_le_bytes());
                    }
                }
                Some(EntryValue::Node { node_ref }) => {
                    let node = self.node_ref_node(node_ref);
                    for w in node.masks().nonempty.iter().chain(node.masks().full.iter()) {
                        out(&w.to_le_bytes());
                    }
                    for rank in 0..node.brick_count() {
                        match node.brick_at_rank(rank) {
                            NodeBrick::Uniform(m) => {
                                out(&[0x01]);
                                out(&m.to_le_bytes());
                            }
                            NodeBrick::Payload(p) => {
                                out(&[0x02]);
                                out(&(p.bytes().len() as u32).to_le_bytes());
                                out(p.bytes());
                            }
                        }
                    }
                }
                _ => unreachable!("the non-empty set holds Uniform and Node chunks only"),
            }
        }
    }

    /// N2 occupancy of a LOD-0 brick (zero outside the extent).
    fn brick_occupancy(&self, key: BrickKey) -> [u64; 8] {
        self.brick(key).occupancy()
    }

    /// World statistics (§10). Walks every non-empty brick; not for per-tick use.
    pub fn stats(&self) -> VoxelStats {
        let mut s = VoxelStats::default();
        for e in &self.entries {
            match e.value() {
                EntryValue::Empty(_) | EntryValue::NotResident => s.chunks_empty += 1,
                EntryValue::Uniform { .. } => {
                    s.chunks_uniform += 1;
                    s.bricks_in_uniform_chunks += 512;
                    s.nonempty_voxels += 512 * 512;
                }
                EntryValue::Node { node_ref } => {
                    s.chunks_node += 1;
                    let node = self.node_ref_node(node_ref);
                    s.node_blob_bytes += node.blob().len() as u64;
                    for rank in 0..node.brick_count() {
                        match node.brick_at_rank(rank) {
                            NodeBrick::Uniform(_) => {
                                s.node_bricks_uniform += 1;
                                s.nonempty_voxels += 512;
                            }
                            NodeBrick::Payload(p) => {
                                if p.is_full() {
                                    s.node_bricks_full_mixed += 1;
                                } else {
                                    s.node_bricks_partial += 1;
                                }
                                if p.is_raw() {
                                    s.raw_mode_bricks += 1;
                                }
                                s.payload_bytes += p.bytes().len() as u64;
                                s.nonempty_voxels += p.count() as u64;
                            }
                        }
                    }
                }
            }
        }
        for &ck in &self.nonempty {
            for bi in 0..512 {
                let key = ck.brick(bi);
                let occ = self.brick_occupancy(key);
                if occ.iter().all(|&w| w == 0) {
                    continue;
                }
                let nb: [[u64; 8]; 6] = core::array::from_fn(|f| {
                    let d = face_dir(f);
                    self.brick_occupancy(BrickKey::lod0(key.x + d[0], key.y + d[1], key.z + d[2]))
                });
                for i in 0..512 {
                    if (occ[i >> 6] >> (i & 63)) & 1 == 0 {
                        continue;
                    }
                    let c = n2_inv(i);
                    let exposed = (0..6).any(|f| {
                        let d = face_dir(f);
                        let q = [c[0] as i32 + d[0], c[1] as i32 + d[1], c[2] as i32 + d[2]];
                        let inside = q.iter().all(|&v| (0..8).contains(&v));
                        let mask = if inside { &occ } else { &nb[f] };
                        let j = n2((q[0] & 7) as usize, (q[1] & 7) as usize, (q[2] & 7) as usize);
                        (mask[j >> 6] >> (j & 63)) & 1 == 0
                    });
                    s.surface_voxels += exposed as u64;
                }
            }
        }
        s
    }
}

#[inline]
fn data_of(e: &EncodedBrick) -> BrickData<'_> {
    match e {
        EncodedBrick::Uniform(m) => BrickData::Uniform(*m),
        EncodedBrick::Payload(v) => BrickData::Payload(v),
        EncodedBrick::Empty => unreachable!("empty bricks are not stored"),
    }
}

#[inline]
fn block_mask(changed: &[u64; 8]) -> u8 {
    let mut m = 0u8;
    for (b, &w) in changed.iter().enumerate() {
        if w != 0 {
            m |= 1 << b;
        }
    }
    m
}

/// Unit step of face f (+x, −x, +y, −y, +z, −z).
#[inline]
pub(crate) fn face_dir(f: usize) -> [i32; 3] {
    let mut d = [0; 3];
    d[f / 2] = if f.is_multiple_of(2) { 1 } else { -1 };
    d
}

impl VoxelQuery for VoxelWorld {
    fn material(&self, p: IVec3) -> MaterialId {
        let Some(ci) = self.extent.chunk_index(ChunkKey::from_voxel(0, p)) else { return 0 };
        match self.entries[ci].value() {
            EntryValue::Uniform { material, .. } => material,
            EntryValue::Node { node_ref } => {
                let node = self.node_ref_node(node_ref);
                let b = n2(((p.x >> 3) & 7) as usize, ((p.y >> 3) & 7) as usize, ((p.z >> 3) & 7) as usize);
                match node.brick(b) {
                    None => 0,
                    Some(NodeBrick::Uniform(m)) => m,
                    Some(NodeBrick::Payload(pl)) => {
                        pl.material_at(n2((p.x & 7) as usize, (p.y & 7) as usize, (p.z & 7) as usize))
                    }
                }
            }
            _ => 0,
        }
    }

    fn brick(&self, key: BrickKey) -> BrickView<'_> {
        assert!(key.lod == 0, "VoxelWorld stores LOD 0 only (M1): brick() with lod {}", key.lod);
        let Some(ci) = self.extent.chunk_index(key.chunk()) else { return BrickView::Empty };
        match self.entries[ci].value() {
            EntryValue::Uniform { material, .. } => BrickView::Uniform(material),
            EntryValue::Node { node_ref } => match self.node_ref_node(node_ref).brick(key.n2_in_chunk()) {
                None => BrickView::Empty,
                Some(NodeBrick::Uniform(m)) => BrickView::Uniform(m),
                Some(NodeBrick::Payload(p)) => BrickView::Mixed(MixedBrick::new(p)),
            },
            _ => BrickView::Empty,
        }
    }

    fn overlap(&self, aabb: IAabb, filter: &crate::edit::MatFilter) -> OverlapSummary {
        if aabb.is_empty() {
            return OverlapSummary::default();
        }
        let q = VoxelBox { lo: aabb.min, hi: aabb.max - IVec3::ONE };
        let Some(q) = self.extent.clip(&q) else { return OverlapSummary::default() };
        let mut counts: BTreeMap<MaterialId, u64> = BTreeMap::new();
        let mut add = |m: MaterialId, n: u64| {
            if m != 0 && n != 0 && filter.passes(m) {
                *counts.entry(m).or_insert(0) += n;
            }
        };
        for cz in (q.lo.z >> 6)..=(q.hi.z >> 6) {
            for cy in (q.lo.y >> 6)..=(q.hi.y >> 6) {
                for cx in (q.lo.x >> 6)..=(q.hi.x >> 6) {
                    let key = ChunkKey::lod0(cx, cy, cz);
                    let cmin = key.min_voxel();
                    let cbox = VoxelBox { lo: cmin, hi: cmin + IVec3::splat(CHUNK_EDGE - 1) };
                    let Some(cq) = q.intersect(&cbox) else { continue };
                    match self.chunk_entry(key).map(|e| e.value()) {
                        Some(EntryValue::Uniform { material, .. }) => add(material, cq.volume() as u64),
                        Some(EntryValue::Node { node_ref }) => {
                            let node = self.node_ref_node(node_ref);
                            for bz in (cq.lo.z >> 3)..=(cq.hi.z >> 3) {
                                for by in (cq.lo.y >> 3)..=(cq.hi.y >> 3) {
                                    for bx in (cq.lo.x >> 3)..=(cq.hi.x >> 3) {
                                        let bi = n2((bx & 7) as usize, (by & 7) as usize, (bz & 7) as usize);
                                        let Some(brick) = node.brick(bi) else { continue };
                                        let bmin = IVec3::new(bx, by, bz) * 8;
                                        let bbox = VoxelBox { lo: bmin, hi: bmin + IVec3::splat(7) };
                                        let bq = cq.intersect(&bbox).expect("brick intersects the box");
                                        match brick {
                                            NodeBrick::Uniform(m) => add(m, bq.volume() as u64),
                                            NodeBrick::Payload(p) if bq == bbox => {
                                                // Whole brick covered: count by rank.
                                                let mut local: BTreeMap<MaterialId, u64> = BTreeMap::new();
                                                for j in 0..p.count() {
                                                    *local.entry(p.material_of_rank(j)).or_insert(0) += 1;
                                                }
                                                for (m, n) in local {
                                                    add(m, n);
                                                }
                                            }
                                            NodeBrick::Payload(p) => {
                                                for z in bq.lo.z..=bq.hi.z {
                                                    for y in bq.lo.y..=bq.hi.y {
                                                        for x in bq.lo.x..=bq.hi.x {
                                                            let i = n2(
                                                                (x & 7) as usize,
                                                                (y & 7) as usize,
                                                                (z & 7) as usize,
                                                            );
                                                            add(p.material_at(i), 1);
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        OverlapSummary { counts: counts.into_iter().collect() }
    }
}

impl VoxelGridView for VoxelWorld {
    fn extent(&self) -> Extent {
        self.extent
    }

    fn entry(&self, chunk: ChunkKey) -> Option<ChunkEntry> {
        self.chunk_entry(chunk)
    }

    fn node(&self, node_ref: u32) -> NodeView<'_> {
        let n = self.node_ref_node(node_ref);
        NodeView { lod: n.lod(), masks: n.masks(), brick_ref: n.brick_refs() }
    }

    fn payload(&self, node_ref: u32, brick_ref: u32) -> crate::brick::BrickPayload<'_> {
        self.node_ref_node(node_ref).payload_at(brick_ref)
    }
}

/// ADR 0021 §5, for `vx-epoch` only (see [`crate::epoch_view`]).
impl crate::epoch_view::PresentationView for VoxelWorld {
    #[inline]
    fn apply_seq(&self) -> u64 {
        self.apply_seq
    }

    #[inline]
    fn extent(&self) -> Extent {
        self.extent
    }

    fn entry(&self, chunk: ChunkKey) -> LogicalEntry {
        let e = self.chunk_entry(chunk).unwrap_or_else(|| panic!("chunk {chunk:?} outside the extent"));
        LogicalEntry::from_value(e.value()).expect("the M1 store has no not-resident entries")
    }

    fn brick(&self, key: BrickKey) -> Option<(BrickId, u16, NodeBrick<'_>)> {
        let e = self.chunk_entry(key.chunk())?;
        let i = key.n2_in_chunk();
        match e.value() {
            EntryValue::Uniform { material, base } => {
                let id = base.0 + i as u32;
                Some((BrickId(id), self.ids.generation(id), NodeBrick::Uniform(material)))
            }
            EntryValue::Node { node_ref } => {
                let node = self.node_ref_node(node_ref);
                if !node.masks().is_nonempty(i) {
                    return None;
                }
                let rank = node.masks().rank(i);
                let id = node.brick_ids()[rank];
                Some((id, self.ids.generation(id.0), node.brick_at_rank(rank)))
            }
            _ => None,
        }
    }
}
