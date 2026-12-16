//! ADR 0021 §8.5: the reference consumer [`Mirror`], for tests and inspection.
//!
//! Like [`crate::epoch_read`], this module is re-exported nowhere (§10.4): a crate that uses it
//! must name `epoch_reference`, and the source scan in `tests/access_scan.rs` fails if a crate
//! outside the allow-list does.

use std::collections::BTreeMap;
use std::hash::Hasher;

use vx_core::StableHasher;
use vx_voxel::{BrickId, BrickKey, BrickPayload, ChunkKey, Extent, LogicalEntry, MaterialId};

use crate::record::{BrickContent, Epoch, REPRESENTATION};
use crate::validate::ValidationError;

/// A brick's content in the mirror (owned).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MirrorContent {
    /// A full single-material brick.
    Uniform(MaterialId),
    /// A canonical B8P payload.
    Payload(Vec<u8>),
}

/// A brick held by the mirror: id, generation and content.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MirrorBrick {
    /// The brick's id.
    pub id: BrickId,
    /// Its generation.
    pub generation: u16,
    /// Its content.
    pub content: MirrorContent,
}

/// One key's entry of [`Mirror::effect`]: the dirty record since the last [`Mirror::ack`].
/// A key that holds no brick at `to` carries only its `start`; its other fields are 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Effect {
    /// The id the key held at the last `ack` (none if it was empty).
    pub start: Option<BrickId>,
    /// The id the key holds now (none if empty).
    pub end: Option<BrickId>,
    /// A lifetime began since the last `ack`.
    pub born: bool,
    /// The content changed since the last `ack`.
    pub chg: bool,
    /// Changed N2 blocks (0xFF once born).
    pub mask: u8,
    /// `kept` flags received while unchanged.
    pub flags: u8,
}

/// `dirty[K]`: (start id, born, chg, mask, flags) (§8.5).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct Dirty {
    start: Option<BrickId>,
    born: bool,
    chg: bool,
    mask: u8,
    flags: u8,
}

/// Why [`Mirror::apply`] refused a transition (a violated precondition of §8.5, invariant I4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MirrorError {
    /// The transition fails `validate(extent)`.
    Invalid(ValidationError),
    /// `T.from` is not the mirror's `to`.
    NotContiguous,
    /// A `retired` record names an id the key does not hold.
    RetireNotHeld {
        /// The key.
        key: BrickKey,
    },
    /// A born `changed` record finds its key occupied.
    BornOccupied {
        /// The key.
        key: BrickKey,
    },
    /// A non-born `changed` record names an id the key does not hold.
    ChangeNotHeld {
        /// The key.
        key: BrickKey,
    },
    /// A `kept` record disagrees with the held id, generation or (for `REPRESENTATION`) content.
    KeptDisagrees {
        /// The key.
        key: BrickKey,
    },
    /// After the transition one id is held at two keys.
    IdTwice,
    /// The transition leaves a chunk's bricks inconsistent with its entry (revision 7, §8.5
    /// steps 2 and 6, invariant I4): a chunk that leaves Uniform without each of its bricks
    /// listed as retired, changed or kept with `REPRESENTATION`; a brick in an Empty chunk; a
    /// brick of a Uniform chunk retired or changed; or a Node chunk without a brick.
    Representation {
        /// The chunk.
        chunk: ChunkKey,
    },
}

impl core::fmt::Display for MirrorError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "mirror refused the transition: {self:?}")
    }
}

impl std::error::Error for MirrorError {}

/// The reference consumer (§8.5): a full copy of the presented world (entries by chunk, bricks
/// by key), the `dirty` effect since the last [`Mirror::ack`], and `to`.
///
/// [`Mirror::apply`] checks every precondition of §8.5 (invariant I4), revision 7's
/// representation rules included. On an error the mirror is left in an unspecified state: clone
/// it first to keep it.
#[derive(Clone, PartialEq, Eq)]
pub struct Mirror {
    extent: Extent,
    to: Option<u64>,
    entries: BTreeMap<ChunkKey, LogicalEntry>,
    bricks: BTreeMap<BrickKey, MirrorBrick>,
    dirty: BTreeMap<BrickKey, Dirty>,
}

impl core::fmt::Debug for Mirror {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Mirror")
            .field("extent", &self.extent)
            .field("to", &self.to)
            .field("entries", &self.entries.len())
            .field("bricks", &self.bricks.len())
            .field("dirty", &self.dirty.len())
            .finish()
    }
}

impl Mirror {
    /// An empty mirror over `extent` that has applied nothing (`to` is `None`; the first
    /// transition must be an image).
    pub fn new(extent: Extent) -> Mirror {
        Mirror { extent, to: None, entries: BTreeMap::new(), bricks: BTreeMap::new(), dirty: BTreeMap::new() }
    }

    /// The extent.
    pub fn extent(&self) -> Extent {
        self.extent
    }

    /// The tick of the presented state, `None` before the first image.
    pub fn to(&self) -> Option<u64> {
        self.to
    }

    /// The held entries, in Morton order.
    pub fn entries(&self) -> impl Iterator<Item = (ChunkKey, LogicalEntry)> + '_ {
        self.entries.iter().map(|(k, e)| (*k, *e))
    }

    /// The held bricks, in Morton order.
    pub fn bricks(&self) -> impl Iterator<Item = (BrickKey, &MirrorBrick)> + '_ {
        self.bricks.iter().map(|(k, b)| (*k, b))
    }

    /// The brick held at `key`.
    pub fn brick(&self, key: BrickKey) -> Option<&MirrorBrick> {
        self.bricks.get(&key)
    }

    /// Whether both mirrors present the same state: `to`, entries and bricks (`dirty` aside).
    pub fn same_state(&self, other: &Mirror) -> bool {
        self.to == other.to && self.entries == other.entries && self.bricks == other.bricks
    }

    /// `dirty[K]`, created as (held id or none, false, false, 0, 0) if absent.
    fn touch(&mut self, key: BrickKey) -> &mut Dirty {
        let held = self.bricks.get(&key).map(|b| b.id);
        self.dirty.entry(key).or_insert(Dirty { start: held, born: false, chg: false, mask: 0, flags: 0 })
    }

    /// The held bricks of `chunk`, in Morton order (a chunk's bricks are contiguous in
    /// ADR 0020 §1's Morton order of `BrickKey`).
    fn chunk_bricks(&self, chunk: ChunkKey) -> impl Iterator<Item = BrickKey> + '_ {
        let [x, y, z] = [chunk.x, chunk.y, chunk.z].map(|c| c.wrapping_shl(3));
        let lo = BrickKey::new(chunk.lod, x, y, z);
        let hi = BrickKey::new(chunk.lod, x.wrapping_add(7), y.wrapping_add(7), z.wrapping_add(7));
        self.bricks.range(lo..=hi).map(|(k, _)| *k)
    }

    /// Applies a transition (§8.5 steps 1–7), after `T.validate(extent)` (in every build).
    pub fn apply(&mut self, t: &Epoch) -> Result<(), MirrorError> {
        t.validate(&self.extent).map_err(MirrorError::Invalid)?;
        let v = &t.voxel;
        // 1. An image clears everything; otherwise the transition starts where the mirror is.
        match t.from {
            None => {
                self.entries.clear();
                self.bricks.clear();
                self.dirty.clear();
            }
            Some(f) => {
                if self.to != Some(f) {
                    return Err(MirrorError::NotContiguous);
                }
                // 2 (revision 7). A listed chunk that was Uniform leaves Uniform (VR10: a
                // transition writes no Uniform entry); each brick it held is listed as retired,
                // changed, or kept with REPRESENTATION, so that no consumer keeps a brick the
                // transition does not mention (review finding F3 (a)-(c)).
                for &(c, _) in &v.entries {
                    if !matches!(self.entries.get(&c), Some(LogicalEntry::Uniform { .. })) {
                        continue;
                    }
                    let listed = |k: BrickKey| {
                        v.retired.binary_search_by(|r| r.0.cmp(&k)).is_ok()
                            || v.changed.binary_search_by(|r| r.key.cmp(&k)).is_ok()
                            || v.kept
                                .binary_search_by(|r| r.key.cmp(&k))
                                .is_ok_and(|i| v.kept[i].flags & REPRESENTATION != 0)
                    };
                    if !self.chunk_bricks(c).all(listed) {
                        return Err(MirrorError::Representation { chunk: c });
                    }
                }
            }
        }
        // 2. Every listed entry.
        for &(c, e) in &v.entries {
            self.entries.insert(c, e);
        }
        // 1 (continued). An image's Uniform chunks: bricks base + n2, generation 1, born.
        if t.from.is_none() {
            for &(c, e) in &v.entries {
                if let LogicalEntry::Uniform { material, base } = e {
                    for n in 0..512usize {
                        let key = c.brick(n);
                        let id = BrickId(base.0 + n as u32);
                        self.bricks.insert(
                            key,
                            MirrorBrick { id, generation: 1, content: MirrorContent::Uniform(material) },
                        );
                        self.dirty
                            .insert(key, Dirty { start: None, born: true, chg: true, mask: 0xFF, flags: 0 });
                    }
                }
            }
        }
        // 3. Retirements first (C4).
        for &(key, x) in &v.retired {
            if self.bricks.get(&key).map(|b| b.id) != Some(x) {
                return Err(MirrorError::RetireNotHeld { key });
            }
            let d = self.touch(key);
            *d = Dirty { start: d.start, born: false, chg: false, mask: 0, flags: 0 };
            self.bricks.remove(&key);
        }
        // 4. Changed records.
        for c in &v.changed {
            let held = self.bricks.get(&c.key).map(|b| b.id);
            let d = self.touch(c.key);
            if c.born {
                if held.is_some() {
                    return Err(MirrorError::BornOccupied { key: c.key });
                }
                *d = Dirty { start: d.start, born: true, chg: true, mask: 0xFF, flags: 0 };
            } else {
                if held != Some(c.id) {
                    return Err(MirrorError::ChangeNotHeld { key: c.key });
                }
                d.chg = true;
                d.mask = if d.born { 0xFF } else { d.mask | c.mask };
                d.flags = 0;
            }
            let content = match c.content {
                BrickContent::Uniform(m) => MirrorContent::Uniform(m),
                BrickContent::Payload { .. } => {
                    MirrorContent::Payload(v.payload(c).expect("payload content").to_vec())
                }
            };
            self.bricks.insert(c.key, MirrorBrick { id: c.id, generation: c.generation, content });
        }
        // 5. Kept records.
        for k in &v.kept {
            let ok = match self.bricks.get(&k.key) {
                Some(b) => {
                    b.id == k.id
                        && b.generation == k.generation
                        && (k.flags & REPRESENTATION == 0
                            || k.uniform.map(MirrorContent::Uniform).as_ref() == Some(&b.content))
                }
                None => false,
            };
            if !ok {
                return Err(MirrorError::KeptDisagrees { key: k.key });
            }
            let d = self.touch(k.key);
            if !d.chg {
                d.flags |= k.flags;
            }
        }
        // 6. Ids unique over all bricks; drop the dirty records of keys that lived and died
        //    inside (no start, empty now).
        let mut ids: Vec<u32> = self.bricks.values().map(|b| b.id.0).collect();
        ids.sort_unstable();
        if ids.windows(2).any(|w| w[0] == w[1]) {
            return Err(MirrorError::IdTwice);
        }
        // 6 (revision 7). Every chunk the transition touches (a listed entry, or a listed brick)
        //    agrees with its entry at `to`: Empty holds no brick; Uniform loses and changes none
        //    (its bricks stay base + n2, generation 1); Node holds one (ADR 0020 §5). An image
        //    has this shape by VR9.
        if t.from.is_some() {
            // Chunks with a retired or changed brick, then every touched chunk.
            let mut rewritten: Vec<ChunkKey> = v
                .retired
                .iter()
                .map(|r| r.0.chunk())
                .chain(v.changed.iter().map(|c| c.key.chunk()))
                .collect();
            rewritten.sort_unstable();
            rewritten.dedup();
            let mut touched: Vec<ChunkKey> = v
                .entries
                .iter()
                .map(|e| e.0)
                .chain(rewritten.iter().copied())
                .chain(v.kept.iter().map(|k| k.key.chunk()))
                .collect();
            touched.sort_unstable();
            touched.dedup();
            for c in touched {
                let ok = match self.entries.get(&c) {
                    Some(LogicalEntry::Empty { .. }) => self.chunk_bricks(c).next().is_none(),
                    Some(LogicalEntry::Uniform { .. }) => rewritten.binary_search(&c).is_err(),
                    Some(LogicalEntry::Node) => self.chunk_bricks(c).next().is_some(),
                    None => false,
                };
                if !ok {
                    return Err(MirrorError::Representation { chunk: c });
                }
            }
        }
        let bricks = &self.bricks;
        self.dirty.retain(|k, d| d.start.is_some() || bricks.contains_key(k));
        // 7.
        self.to = Some(t.to);
        Ok(())
    }

    /// The effect since the last [`Mirror::ack`], in key order (§8.5).
    pub fn effect(&self) -> Vec<(BrickKey, Effect)> {
        self.dirty
            .iter()
            .map(|(k, d)| {
                let e = match self.bricks.get(k) {
                    None => Effect { start: d.start, end: None, born: false, chg: false, mask: 0, flags: 0 },
                    Some(b) => Effect {
                        start: d.start,
                        end: Some(b.id),
                        born: d.born,
                        chg: d.chg,
                        mask: d.mask,
                        flags: d.flags,
                    },
                };
                (*k, e)
            })
            .collect()
    }

    /// Clears the effect.
    pub fn ack(&mut self) {
        self.dirty.clear();
    }

    /// ADR 0020 §8's logical stream, written from the mirror's bricks: for every chunk that holds
    /// a brick, in Morton order: `lod`, x, y, z, the nonempty and full masks (N2 order), then per
    /// brick in N2 order `0x01, material` or `0x02, length, payload`.
    pub fn content_hash_stream(&self) -> Vec<u8> {
        let mut v = Vec::new();
        self.write_content_stream(&mut |b: &[u8]| v.extend_from_slice(b));
        v
    }

    /// XXH64 (seed 0) of [`Mirror::content_hash_stream`]; equals `VoxelWorld::content_hash()`
    /// of the presented state (invariant I5).
    pub fn content_hash(&self) -> u64 {
        let mut h = StableHasher::new();
        self.write_content_stream(&mut |b: &[u8]| h.write(b));
        h.finish()
    }

    fn write_content_stream(&self, out: &mut dyn FnMut(&[u8])) {
        let mut it = self.bricks.iter().peekable();
        let mut by_n2: Vec<(usize, &MirrorBrick)> = Vec::with_capacity(512);
        while let Some((k0, _)) = it.peek() {
            let chunk = k0.chunk();
            by_n2.clear();
            while let Some((k, b)) = it.next_if(|(k, _)| k.chunk() == chunk) {
                by_n2.push((k.n2_in_chunk(), b));
            }
            by_n2.sort_unstable_by_key(|e| e.0);
            let (mut nonempty, mut full) = ([0u64; 8], [0u64; 8]);
            for &(i, b) in &by_n2 {
                nonempty[i >> 6] |= 1 << (i & 63);
                let is_full = match &b.content {
                    MirrorContent::Uniform(_) => true,
                    MirrorContent::Payload(p) => {
                        BrickPayload::decode(p).expect("validated payload").is_full()
                    }
                };
                if is_full {
                    full[i >> 6] |= 1 << (i & 63);
                }
            }
            out(&[chunk.lod]);
            out(&chunk.x.to_le_bytes());
            out(&chunk.y.to_le_bytes());
            out(&chunk.z.to_le_bytes());
            for w in nonempty.iter().chain(full.iter()) {
                out(&w.to_le_bytes());
            }
            for &(_, b) in &by_n2 {
                match &b.content {
                    MirrorContent::Uniform(m) => {
                        out(&[0x01]);
                        out(&m.to_le_bytes());
                    }
                    MirrorContent::Payload(p) => {
                        out(&[0x02]);
                        out(&(p.len() as u32).to_le_bytes());
                        out(p);
                    }
                }
            }
        }
    }
}
