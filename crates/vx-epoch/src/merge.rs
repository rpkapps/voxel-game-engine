//! ADR 0021 §8: merge, fold and normalization.
//!
//! An epoch describes each listed brick key by a **fragment** (§8.2); a merge composes the
//! fragments of keys both operands list with §8.2's table, keeps the others, encodes the result
//! and copies the surviving payloads. When the left operand is an image the result is normalized
//! onto an image (§8.3). The merge is a merge of sorted lists: O(|x| + |y|) records plus the
//! surviving payload bytes and the VR6 check (§8.8).

use std::cmp::Ordering;
use std::sync::Arc;

use vx_voxel::{BrickId, BrickKey, ChunkKey, LogicalEntry, MaterialId};

use crate::record::{BrickContent, Changed, Epoch, Kept, REPRESENTATION, VoxelPart};
use crate::validate::ids_distinct;

/// Why a merge failed (§8). Carries keys (not ids or generations) where a key is at fault.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MergeError {
    /// `y.from` is not `x.to`.
    NotContiguous,
    /// `y` is an image (an image is never on the right).
    ImageOnRight,
    /// A key both operands list has `x.end ≠ y.start` (adjacency per key, §8.2).
    Lifetime {
        /// The key.
        key: BrickKey,
    },
    /// The encoded result has one id at two keys, or one id retired twice (VR6, §8.6 P1).
    Id,
    /// Normalization (§8.3): a live brick of a chunk whose entry at `to` is Uniform has an id
    /// other than base + n2, a generation other than 1 or content other than the chunk's
    /// material.
    UniformMismatch {
        /// The key.
        key: BrickKey,
    },
    /// Normalization (§8.3): a live brick of a non-Uniform chunk has no content.
    MissingContent {
        /// The key.
        key: BrickKey,
    },
    /// Normalization (§8.3, revision 7): the image would break VR9's shape: a live brick lies in
    /// a chunk whose entry at `to` is neither Node nor Uniform (or is not listed), or a Node
    /// entry at `to` has no live brick. No consumer admits such a pair (§8.5 steps 2 and 6), so
    /// `merge` refuses it instead of returning an invalid image.
    Representation {
        /// The chunk.
        chunk: ChunkKey,
    },
}

impl core::fmt::Display for MergeError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "merge failed: {self:?}")
    }
}

impl std::error::Error for MergeError {}

/// A fragment's content: "unchanged", a material, or a payload in operand `src`'s arena.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FragContent {
    Unchanged,
    Uniform(MaterialId),
    Payload { src: u8, offset: u32, len: u32 },
}

/// One brick key's fragment (§8.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Frag {
    pub key: BrickKey,
    /// The id at `from`, if any.
    pub start: Option<BrickId>,
    /// The id at `to`, if any.
    pub end: Option<BrickId>,
    pub generation: u16,
    pub content: FragContent,
    pub born: bool,
    pub chg: bool,
    pub mask: u8,
    pub flags: u8,
}

impl Frag {
    pub(crate) fn new(key: BrickKey) -> Frag {
        Frag {
            key,
            start: None,
            end: None,
            generation: 0,
            content: FragContent::Unchanged,
            born: false,
            chg: false,
            mask: 0,
            flags: 0,
        }
    }

    /// §8.2's table: `self` (x) then `y`, for one key both list.
    #[inline]
    pub(crate) fn compose(&self, y: &Frag) -> Result<Frag, MergeError> {
        debug_assert_eq!(self.key, y.key);
        if self.end != y.start {
            return Err(MergeError::Lifetime { key: self.key });
        }
        let (end, generation, content) = match y.end {
            Some(_) => (
                y.end,
                y.generation,
                if y.content == FragContent::Unchanged { self.content } else { y.content },
            ),
            None => (None, 0, FragContent::Unchanged),
        };
        Ok(Frag {
            key: self.key,
            start: self.start,
            end,
            generation,
            content,
            born: self.born || y.born,
            chg: self.chg || y.chg,
            mask: self.mask | y.mask,
            flags: self.flags | y.flags,
        })
    }

    /// Encoding (§8.2): the retired id, if the key is in `retired`.
    #[inline]
    pub(crate) fn retired(&self) -> Option<BrickId> {
        if self.start.is_some() && (self.end.is_none() || self.born) { self.start } else { None }
    }

    /// Encoding (§8.2): whether the key is in `changed`.
    #[inline]
    pub(crate) fn in_changed(&self) -> bool {
        self.end.is_some() && self.chg
    }

    /// Encoding (§8.2): whether the key is in `kept`. A fragment with an end, no change and no
    /// flag comes from no list (it cannot occur).
    #[inline]
    pub(crate) fn in_kept(&self) -> bool {
        let k = self.end.is_some() && !self.chg && self.flags != 0;
        debug_assert!(
            !(self.end.is_some() && !self.chg && self.flags == 0),
            "a fragment with an end, no change and no flag (ADR 0021 §8.2: cannot occur)"
        );
        k
    }
}

/// The fragments of an epoch's bricks, in key order (§8.2), with payloads in arena `src`.
pub(crate) fn frags_of(e: &Epoch, src: u8, out: &mut Vec<Frag>) {
    let v = &e.voxel;
    let (mut r, mut c, mut k) = (0usize, 0usize, 0usize);
    loop {
        let kr = v.retired.get(r).map(|x| x.0);
        let kc = v.changed.get(c).map(|x| x.key);
        let kk = v.kept.get(k).map(|x| x.key);
        let Some(key) = [kr, kc, kk].into_iter().flatten().min() else { break };
        let mut f = Frag::new(key);
        if kr == Some(key) {
            f.start = Some(v.retired[r].1);
            r += 1;
        }
        if kc == Some(key) {
            let ch = &v.changed[c];
            c += 1;
            if !ch.born {
                f.start = Some(ch.id);
            }
            f.end = Some(ch.id);
            f.generation = ch.generation;
            f.content = match ch.content {
                BrickContent::Uniform(m) => FragContent::Uniform(m),
                BrickContent::Payload { offset, len } => FragContent::Payload { src, offset, len },
            };
            f.born = ch.born;
            f.chg = true;
            f.mask = ch.mask;
        }
        if kk == Some(key) {
            let kp = &v.kept[k];
            k += 1;
            f.start = Some(kp.id);
            f.end = Some(kp.id);
            f.generation = kp.generation;
            f.content = kp.uniform.map_or(FragContent::Unchanged, FragContent::Uniform);
            f.flags = kp.flags;
        }
        out.push(f);
    }
}

/// Merge-join of two key-sorted fragment lists with §8.2's rule.
pub(crate) fn compose_lists(x: &[Frag], y: &[Frag], out: &mut Vec<Frag>) -> Result<(), MergeError> {
    let (mut i, mut j) = (0usize, 0usize);
    while i < x.len() || j < y.len() {
        let ord = match (x.get(i), y.get(j)) {
            (Some(a), Some(b)) => a.key.cmp(&b.key),
            (Some(_), None) => Ordering::Less,
            (None, _) => Ordering::Greater,
        };
        match ord {
            Ordering::Less => {
                out.push(x[i]);
                i += 1;
            }
            Ordering::Greater => {
                out.push(y[j]);
                j += 1;
            }
            Ordering::Equal => {
                out.push(x[i].compose(&y[j])?);
                i += 1;
                j += 1;
            }
        }
    }
    Ok(())
}

/// Union of two key-sorted entry lists; `y` wins where both list a chunk (last writer).
fn merge_entries(
    x: &[(ChunkKey, LogicalEntry)],
    y: &[(ChunkKey, LogicalEntry)],
) -> Vec<(ChunkKey, LogicalEntry)> {
    let mut n = 0usize;
    let (mut i, mut j) = (0usize, 0usize);
    while i < x.len() || j < y.len() {
        match (x.get(i), y.get(j)) {
            (Some(a), Some(b)) if a.0 == b.0 => {
                i += 1;
                j += 1;
            }
            (Some(a), Some(b)) if a.0 < b.0 => i += 1,
            (Some(_), None) => i += 1,
            _ => j += 1,
        }
        n += 1;
    }
    let mut out = Vec::with_capacity(n);
    let (mut i, mut j) = (0usize, 0usize);
    while i < x.len() || j < y.len() {
        match (x.get(i), y.get(j)) {
            (Some(a), Some(b)) if a.0 == b.0 => {
                out.push(*b);
                i += 1;
                j += 1;
            }
            (Some(a), Some(b)) if a.0 < b.0 => {
                out.push(*a);
                i += 1;
            }
            (Some(a), None) => {
                out.push(*a);
                i += 1;
            }
            (_, Some(b)) => {
                out.push(*b);
                j += 1;
            }
            (None, None) => unreachable!(),
        }
    }
    out
}

/// Encodes composed fragments into a transition (§8.2), copying each surviving payload, in
/// record order, from `payload` (the operand arenas for a merge, the view for the producer).
/// Every list has exact capacity.
pub(crate) fn encode<'a>(
    from: Option<u64>,
    to: u64,
    fr: &[Frag],
    entries: Vec<(ChunkKey, LogicalEntry)>,
    payload: impl Fn(&Frag) -> &'a [u8],
) -> Epoch {
    let (mut nr, mut nc, mut nk, mut nb) = (0usize, 0usize, 0usize, 0usize);
    for f in fr {
        nr += f.retired().is_some() as usize;
        if f.in_changed() {
            nc += 1;
            if let FragContent::Payload { len, .. } = f.content {
                nb += len as usize;
            }
        } else if f.in_kept() {
            nk += 1;
        }
    }
    let mut v = VoxelPart {
        retired: Vec::with_capacity(nr),
        changed: Vec::with_capacity(nc),
        kept: Vec::with_capacity(nk),
        entries,
        payloads: Vec::with_capacity(nb),
    };
    for f in fr {
        if let Some(id) = f.retired() {
            v.retired.push((f.key, id));
        }
        let Some(end) = f.end else { continue };
        if f.chg {
            let content = match f.content {
                FragContent::Uniform(m) => BrickContent::Uniform(m),
                FragContent::Payload { len, .. } => {
                    let off = v.payloads.len() as u32;
                    let bytes = payload(f);
                    assert_eq!(bytes.len(), len as usize, "payload length changed while encoding");
                    v.payloads.extend_from_slice(bytes);
                    BrickContent::Payload { offset: off, len }
                }
                FragContent::Unchanged => unreachable!("a changed fragment carries content"),
            };
            v.changed.push(Changed {
                key: f.key,
                id: end,
                generation: f.generation,
                mask: f.mask,
                born: f.born,
                content,
            });
        } else if f.in_kept() {
            let uniform = if f.flags & REPRESENTATION != 0 {
                match f.content {
                    FragContent::Uniform(m) => Some(m),
                    _ => unreachable!("a REPRESENTATION fragment carries a uniform material"),
                }
            } else {
                None
            };
            v.kept.push(Kept { key: f.key, id: end, generation: f.generation, flags: f.flags, uniform });
        }
    }
    debug_assert_eq!(v.payloads.len(), nb);
    Epoch { from, to, voxel: v }
}

/// Payload bytes of a merge fragment in the operand arenas.
#[inline]
fn arena_bytes<'a>(srcs: &[&'a [u8]; 2], f: &Frag) -> &'a [u8] {
    match f.content {
        FragContent::Payload { src, offset, len } => {
            &srcs[src as usize][offset as usize..offset as usize + len as usize]
        }
        _ => unreachable!("payload bytes of a non-payload fragment"),
    }
}

/// §8.3: merged fragments of `merge(image, y)` become an image.
///
/// Revision 7: a live brick of a chunk whose entry at `to` is Empty (or missing), or a Node
/// entry without a live brick, is `MergeError::Representation`; before, such a result broke VR9
/// (a debug-build panic in `merge`'s self-check, an invalid image in release builds).
fn normalize(
    to: u64,
    fr: &[Frag],
    entries: Vec<(ChunkKey, LogicalEntry)>,
    srcs: &[&[u8]; 2],
) -> Result<Epoch, MergeError> {
    let entry_at = |k: BrickKey| -> Result<usize, MergeError> {
        let c = k.chunk();
        entries.binary_search_by(|e| e.0.cmp(&c)).map_err(|_| MergeError::Representation { chunk: c })
    };
    let mut holds_brick = vec![false; entries.len()];
    let (mut nc, mut nb) = (0usize, 0usize);
    for f in fr {
        let Some(end) = f.end else { continue };
        let i = entry_at(f.key)?;
        match entries[i].1 {
            LogicalEntry::Uniform { material, base } => {
                let id_ok = base.0.checked_add(f.key.n2_in_chunk() as u32) == Some(end.0);
                let content_ok = matches!(f.content, FragContent::Unchanged)
                    || f.content == FragContent::Uniform(material);
                if !id_ok || f.generation != 1 || !content_ok {
                    return Err(MergeError::UniformMismatch { key: f.key });
                }
                continue;
            }
            LogicalEntry::Empty { .. } => return Err(MergeError::Representation { chunk: entries[i].0 }),
            LogicalEntry::Node => holds_brick[i] = true,
        }
        match f.content {
            FragContent::Unchanged => return Err(MergeError::MissingContent { key: f.key }),
            FragContent::Payload { len, .. } => nb += len as usize,
            FragContent::Uniform(_) => {}
        }
        nc += 1;
    }
    if let Some(i) = (0..entries.len()).find(|&i| entries[i].1 == LogicalEntry::Node && !holds_brick[i]) {
        return Err(MergeError::Representation { chunk: entries[i].0 });
    }
    let mut v = VoxelPart {
        retired: Vec::new(),
        changed: Vec::with_capacity(nc),
        kept: Vec::new(),
        entries: Vec::new(),
        payloads: Vec::with_capacity(nb),
    };
    for f in fr {
        let Some(end) = f.end else { continue };
        if !matches!(entries[entry_at(f.key)?].1, LogicalEntry::Node) {
            continue;
        }
        let content = match f.content {
            FragContent::Uniform(m) => BrickContent::Uniform(m),
            FragContent::Payload { len, .. } => {
                let off = v.payloads.len() as u32;
                v.payloads.extend_from_slice(arena_bytes(srcs, f));
                BrickContent::Payload { offset: off, len }
            }
            FragContent::Unchanged => unreachable!("checked above"),
        };
        v.changed.push(Changed {
            key: f.key,
            id: end,
            generation: f.generation,
            mask: 0xFF,
            born: true,
            content,
        });
    }
    v.entries = entries;
    Ok(Epoch { from: None, to, voxel: v })
}

/// `merge(x, y)` (§8.1): the transition from `x.from` to `y.to`. Requires `y.from = Some(x.to)`.
/// When `x` is an image the result is normalized onto an image (§8.3).
///
/// Checks VR6 on its result in every build (`MergeError::Id`, §8.6 P1; for an image result also
/// against the ids its Uniform entries imply, revision 7). In debug builds it also checks the
/// result against the extent-free rules and panics if they fail (ADR 0021 §2): with valid inputs
/// they never do, because normalization refuses what would break VR9 (`Representation`).
pub fn merge(x: &Epoch, y: &Epoch) -> Result<Epoch, MergeError> {
    match y.from {
        None => return Err(MergeError::ImageOnRight),
        Some(f) if f != x.to => return Err(MergeError::NotContiguous),
        Some(_) => {}
    }
    let mut fx = Vec::with_capacity(x.voxel.retired.len() + x.voxel.changed.len() + x.voxel.kept.len());
    frags_of(x, 0, &mut fx);
    let mut fy = Vec::with_capacity(y.voxel.retired.len() + y.voxel.changed.len() + y.voxel.kept.len());
    frags_of(y, 1, &mut fy);
    let mut fr = Vec::with_capacity(fx.len() + fy.len());
    compose_lists(&fx, &fy, &mut fr)?;
    let entries = merge_entries(&x.voxel.entries, &y.voxel.entries);
    let srcs = [x.voxel.payloads.as_slice(), y.voxel.payloads.as_slice()];
    let out = match x.from {
        None => normalize(y.to, &fr, entries, &srcs)?,
        Some(_) => encode(x.from, y.to, &fr, entries, |f| arena_bytes(&srcs, f)),
    };
    if !ids_distinct(&out) {
        return Err(MergeError::Id);
    }
    if cfg!(debug_assertions)
        && let Err(e) = out.validate_without_extent()
    {
        panic!("merge result fails the extent-free rules: {e}");
    }
    Ok(out)
}

/// The left fold of [`merge`] over `epochs` (§8.1). Any bracketing gives the same bytes (§8.6
/// P2). A single epoch folds to a copy of itself.
///
/// Panics if `epochs` is empty.
pub fn fold(epochs: &[Arc<Epoch>]) -> Result<Epoch, MergeError> {
    let (first, rest) = epochs.split_first().expect("fold of no epochs");
    let Some((second, rest)) = rest.split_first() else { return Ok(Epoch::clone(first)) };
    let mut acc = merge(first, second)?;
    for e in rest {
        acc = merge(&acc, e)?;
    }
    Ok(acc)
}
