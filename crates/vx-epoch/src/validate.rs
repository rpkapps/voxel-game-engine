//! ADR 0021 §2: the validation rules VR1–VR10.
//!
//! [`Epoch::validate`] checks all of them against the world's extent.
//! [`Epoch::validate_without_extent`] checks the rules that need no extent (VR1–VR8, VR9 without
//! "every chunk of the extent", VR10 without "inside the extent"): `merge` and `fold` use it on
//! their results in debug builds.

use vx_voxel::entry::MAX_UNIFORM_BASE;
use vx_voxel::{BrickPayload, Extent, LogicalEntry};

use crate::record::{BrickContent, Epoch, REPRESENTATION};

/// A validation rule of ADR 0021 §2.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Rule {
    /// Each list is strictly increasing by key.
    Vr1,
    /// No key in both `changed` and `kept`, or in both `retired` and `kept`.
    Vr2,
    /// A key in both `retired` and `changed` has `born`.
    Vr3,
    /// `born` implies mask 0xFF; otherwise mask ≠ 0.
    Vr4,
    /// `kept.flags` is 1, 2 or 3; `uniform` is `Some` iff flags has `REPRESENTATION`.
    Vr5,
    /// Ids in `changed` and `kept` are pairwise distinct; ids in `retired` are pairwise distinct;
    /// in an image, also distinct from the ids its Uniform entries imply (revision 7).
    Vr6,
    /// No id is `u32::MAX`; payloads are canonical, not full single-material, and cover the
    /// arena in record order; no material is 0.
    Vr7,
    /// Every AADF value is ≤ 15.
    Vr8,
    /// An image has the image shape; otherwise `from < to`.
    Vr9,
    /// No Uniform entry in a transition from a state; every key has LOD 0 and lies inside the
    /// extent.
    Vr10,
}

/// Why an epoch failed validation. Carries the rule and a fixed description, never a key, id or
/// generation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValidationError {
    /// The rule that failed (the first failing check, in rule order).
    pub rule: Rule,
    /// What failed.
    pub detail: &'static str,
}

impl core::fmt::Display for ValidationError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "invalid epoch: {:?}: {}", self.rule, self.detail)
    }
}

impl std::error::Error for ValidationError {}

#[inline]
fn fail(rule: Rule, detail: &'static str) -> Result<(), ValidationError> {
    Err(ValidationError { rule, detail })
}

/// Whether `v` is strictly increasing under `key`.
fn strictly_increasing<T, K: Ord>(v: &[T], key: impl Fn(&T) -> K) -> bool {
    v.windows(2).all(|w| key(&w[0]) < key(&w[1]))
}

/// Whether two key-sorted lists share a key (two-pointer walk).
fn intersect<A, B, K: Ord>(a: &[A], ka: impl Fn(&A) -> K, b: &[B], kb: impl Fn(&B) -> K) -> bool {
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        match ka(&a[i]).cmp(&kb(&b[j])) {
            core::cmp::Ordering::Less => i += 1,
            core::cmp::Ordering::Greater => j += 1,
            core::cmp::Ordering::Equal => return true,
        }
    }
    false
}

/// Whether the values are pairwise distinct (sorts a copy).
pub(crate) fn distinct(mut ids: Vec<u32>) -> bool {
    ids.sort_unstable();
    ids.windows(2).all(|w| w[0] != w[1])
}

/// VR6 alone, for `merge` in every build (§8.2, §8.6 P1). For an image it also covers the ids
/// its Uniform chunks imply (revision 7, review note N1).
pub(crate) fn ids_distinct(e: &Epoch) -> bool {
    let v = &e.voxel;
    let mut live: Vec<u32> = v.changed.iter().map(|c| c.id.0).chain(v.kept.iter().map(|k| k.id.0)).collect();
    live.sort_unstable();
    if live.windows(2).any(|w| w[0] == w[1]) || !distinct(v.retired.iter().map(|r| r.1.0).collect()) {
        return false;
    }
    e.from.is_some() || implied_ids_distinct(&live, v)
}

/// VR6 for an image (revision 7): the id blocks `base..base + 512` of its Uniform entries are
/// pairwise disjoint and hold no id of `changed` or `kept` (`live`, sorted). `u64` arithmetic,
/// because VR7 (checked after VR6) is what rejects a block past `u32::MAX`.
fn implied_ids_distinct(live: &[u32], v: &crate::record::VoxelPart) -> bool {
    let mut bases: Vec<u64> = v
        .entries
        .iter()
        .filter_map(|e| match e.1 {
            LogicalEntry::Uniform { base, .. } => Some(u64::from(base.0)),
            _ => None,
        })
        .collect();
    if bases.is_empty() {
        return true;
    }
    bases.sort_unstable();
    if bases.windows(2).any(|w| w[1] < w[0] + 512) {
        return false;
    }
    let mut j = 0usize;
    for &id in live {
        let id = u64::from(id);
        while j < bases.len() && bases[j] + 512 <= id {
            j += 1;
        }
        if j < bases.len() && bases[j] <= id {
            return false;
        }
    }
    true
}

impl Epoch {
    /// Checks VR1–VR10 (ADR 0021 §2) against the world's extent.
    pub fn validate(&self, extent: &Extent) -> Result<(), ValidationError> {
        self.check(Some(extent))
    }

    /// Checks the rules that need no extent: VR1–VR8, VR9 without "every chunk of the extent is
    /// in `entries`", VR10 without "inside the extent" (§2; what `merge` and `fold` check on
    /// their results in debug builds).
    pub fn validate_without_extent(&self) -> Result<(), ValidationError> {
        self.check(None)
    }

    fn check(&self, extent: Option<&Extent>) -> Result<(), ValidationError> {
        let v = &self.voxel;
        // VR1
        if !strictly_increasing(&v.retired, |r| r.0) {
            return fail(Rule::Vr1, "retired is not strictly increasing by key");
        }
        if !strictly_increasing(&v.changed, |c| c.key) {
            return fail(Rule::Vr1, "changed is not strictly increasing by key");
        }
        if !strictly_increasing(&v.kept, |k| k.key) {
            return fail(Rule::Vr1, "kept is not strictly increasing by key");
        }
        if !strictly_increasing(&v.entries, |e| e.0) {
            return fail(Rule::Vr1, "entries is not strictly increasing by key");
        }
        // VR2
        if intersect(&v.changed, |c| c.key, &v.kept, |k| k.key) {
            return fail(Rule::Vr2, "a key is in both changed and kept");
        }
        if intersect(&v.retired, |r| r.0, &v.kept, |k| k.key) {
            return fail(Rule::Vr2, "a key is in both retired and kept");
        }
        // VR3
        {
            let (mut i, mut j) = (0, 0);
            while i < v.retired.len() && j < v.changed.len() {
                match v.retired[i].0.cmp(&v.changed[j].key) {
                    core::cmp::Ordering::Less => i += 1,
                    core::cmp::Ordering::Greater => j += 1,
                    core::cmp::Ordering::Equal => {
                        if !v.changed[j].born {
                            return fail(Rule::Vr3, "a key in retired and changed is not born");
                        }
                        i += 1;
                        j += 1;
                    }
                }
            }
        }
        // VR4
        for c in &v.changed {
            if c.born && c.mask != 0xFF {
                return fail(Rule::Vr4, "a born record has a mask other than 0xFF");
            }
            if !c.born && c.mask == 0 {
                return fail(Rule::Vr4, "a changed record has mask 0");
            }
        }
        // VR5
        for k in &v.kept {
            if !(1..=3).contains(&k.flags) {
                return fail(Rule::Vr5, "kept flags are not 1, 2 or 3");
            }
            if k.uniform.is_some() != (k.flags & REPRESENTATION != 0) {
                return fail(Rule::Vr5, "kept uniform is not Some iff REPRESENTATION");
            }
        }
        // VR6
        if !ids_distinct(self) {
            return fail(
                Rule::Vr6,
                "an id appears twice in changed and kept, twice in retired, or (in an image) in a \
                 Uniform entry's implied id block",
            );
        }
        // VR7
        let all_ids = v
            .retired
            .iter()
            .map(|r| r.1)
            .chain(v.changed.iter().map(|c| c.id))
            .chain(v.kept.iter().map(|k| k.id));
        if all_ids.into_iter().any(|id| id.0 == u32::MAX) {
            return fail(Rule::Vr7, "an id is u32::MAX");
        }
        let mut next = 0usize;
        for c in &v.changed {
            match c.content {
                BrickContent::Uniform(m) => {
                    if m == 0 {
                        return fail(Rule::Vr7, "uniform content with material 0");
                    }
                }
                BrickContent::Payload { offset, len } => {
                    if offset as usize != next {
                        return fail(Rule::Vr7, "payload ranges do not cover the arena in record order");
                    }
                    let end = next + len as usize;
                    if end > v.payloads.len() {
                        return fail(Rule::Vr7, "a payload range ends past the arena");
                    }
                    // The strict decoder rejects non-canonical bytes and a full single-material
                    // brick (which is `Uniform`); payload materials are never 0.
                    if BrickPayload::decode(&v.payloads[next..end]).is_err() {
                        return fail(Rule::Vr7, "a payload is not a canonical non-uniform B8P payload");
                    }
                    next = end;
                }
            }
        }
        if next != v.payloads.len() {
            return fail(Rule::Vr7, "the arena has bytes no record covers");
        }
        if v.kept.iter().any(|k| k.uniform == Some(0)) {
            return fail(Rule::Vr7, "a kept record carries material 0");
        }
        for (_, e) in &v.entries {
            if let LogicalEntry::Uniform { material, base } = *e {
                if material == 0 {
                    return fail(Rule::Vr7, "a Uniform entry has material 0");
                }
                // The implied ids base..base + 512 must not contain u32::MAX (ADR 0020 §4).
                if base.0 > MAX_UNIFORM_BASE {
                    return fail(Rule::Vr7, "a Uniform entry's id block contains u32::MAX");
                }
            }
        }
        // VR8
        for (_, e) in &v.entries {
            if let LogicalEntry::Empty { aadf } = e
                && aadf.iter().any(|&d| d > 15)
            {
                return fail(Rule::Vr8, "an AADF value exceeds 15");
            }
        }
        // VR9
        match self.from {
            None => {
                if !v.retired.is_empty() || !v.kept.is_empty() {
                    return fail(Rule::Vr9, "an image has retired or kept records");
                }
                // Which entries hold a listed brick: a Node chunk of a state always holds a
                // non-empty brick (ADR 0020 §5: a Node left with none becomes Empty), so an image
                // whose Node entry has no brick in `changed` is no image of a state (review
                // finding F1; before it, such an image passed validation and decoding).
                let mut holds_brick = vec![false; v.entries.len()];
                for c in &v.changed {
                    if !c.born {
                        return fail(Rule::Vr9, "an image has a changed record that is not born");
                    }
                    let chunk = c.key.chunk();
                    match v.entries.binary_search_by(|e| e.0.cmp(&chunk)) {
                        Ok(i) if v.entries[i].1 == LogicalEntry::Node => holds_brick[i] = true,
                        _ => return fail(Rule::Vr9, "an image lists a brick outside a Node chunk"),
                    }
                }
                if v.entries.iter().zip(&holds_brick).any(|(e, &h)| e.1 == LogicalEntry::Node && !h) {
                    return fail(Rule::Vr9, "an image has a Node chunk without a brick");
                }
                if let Some(x) = extent {
                    let inside = v.entries.iter().filter(|e| x.contains_chunk(e.0)).count();
                    if inside != x.chunk_count() {
                        return fail(Rule::Vr9, "an image does not list every chunk of the extent");
                    }
                }
            }
            Some(f) => {
                if f >= self.to {
                    return fail(Rule::Vr9, "a transition has from >= to");
                }
            }
        }
        // VR10
        if self.from.is_some() && v.entries.iter().any(|e| matches!(e.1, LogicalEntry::Uniform { .. })) {
            return fail(Rule::Vr10, "a transition from a state has a Uniform entry");
        }
        let brick_keys = v
            .retired
            .iter()
            .map(|r| r.0)
            .chain(v.changed.iter().map(|c| c.key))
            .chain(v.kept.iter().map(|k| k.key));
        for k in brick_keys {
            if k.lod != 0 {
                return fail(Rule::Vr10, "a brick key has lod > 0");
            }
            if extent.is_some_and(|x| !x.contains_brick(k)) {
                return fail(Rule::Vr10, "a brick key lies outside the extent");
            }
        }
        for (c, _) in &v.entries {
            if c.lod != 0 {
                return fail(Rule::Vr10, "a chunk key has lod > 0");
            }
            if extent.is_some_and(|x| !x.contains_chunk(*c)) {
                return fail(Rule::Vr10, "a chunk key lies outside the extent");
            }
        }
        Ok(())
    }
}
