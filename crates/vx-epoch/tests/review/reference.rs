//! The independent review's reference (AGENTS.md rule 8), written from ADR 0021 alone before the
//! implementer's tests were read. It shares no code with `vx-epoch`'s `src/`:
//!
//! - [`RefEpoch`] is a plain transition; [`encode`] writes §10.2's stream from the table in the ADR
//!   (entries as ADR 0020 §4's bits, written here by hand), and [`decode`] parses it back;
//! - [`RefState`] with [`ref_apply`] is §8.5's consumer: a state per key and `dirty` per key;
//! - [`effect_epoch`] encodes what a consumer saw over a window as one transition (§8.2's
//!   encoding, applied to the per-key effect), and [`image_of`] builds §2's image of a state.
//!   So the expected fold of a window is "apply the epochs one by one, then encode the effect":
//!   by P3 (sequential equivalence, state and effect) that is what `merge` and `fold` must return;
//! - [`ref_validate`] checks VR1–VR10 in rule order;
//! - [`snapshot`] reads a `VoxelWorld` through its ordinary public API (entries, nodes, brick ids;
//!   generations tracked here from ADR 0020 §6's rules, not read through `PresentationView`), and
//!   [`apply_transition`] builds one apply's transition from the snapshots before and after it and
//!   the apply's `EditReport` (ADR 0020 §8, ADR 0021 §5 and §8.4).

#![allow(dead_code)]

use std::collections::{BTreeMap, BTreeSet};

use vx_voxel::{BrickKey, BrickPayload, ChunkKey, EditReport, EntryValue, Extent, NodeBrick, VoxelWorld};

/// A brick's content.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum RContent {
    Uniform(u16),
    Payload(Vec<u8>),
}

/// A logical chunk entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum REntry {
    Empty([u8; 6]),
    Uniform { material: u16, base: u32 },
    Node,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RChanged {
    pub key: BrickKey,
    pub id: u32,
    pub generation: u16,
    pub mask: u8,
    pub born: bool,
    pub content: RContent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RKept {
    pub key: BrickKey,
    pub id: u32,
    pub generation: u16,
    pub flags: u8,
    pub uniform: Option<u16>,
}

/// A transition, as plain lists.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RefEpoch {
    pub from: Option<u64>,
    pub to: u64,
    pub retired: Vec<(BrickKey, u32)>,
    pub changed: Vec<RChanged>,
    pub kept: Vec<RKept>,
    pub entries: Vec<(ChunkKey, REntry)>,
}

// ---------------------------------------------------------------------------------------------
// §10.2: the canonical stream, written from the ADR's table.

fn put_key(o: &mut Vec<u8>, lod: u8, x: i32, y: i32, z: i32) {
    o.push(lod);
    o.extend_from_slice(&x.to_le_bytes());
    o.extend_from_slice(&y.to_le_bytes());
    o.extend_from_slice(&z.to_le_bytes());
}

/// ADR 0020 §4's entry bits with the Node reference zeroed: kind in bits 0–1 (0 Empty,
/// 1 Uniform, 2 Node); Empty nibble j at bit 8 + 4j; Uniform material in bits 16–31 and base in
/// bits 32–63.
pub fn entry_u64(e: REntry) -> u64 {
    match e {
        REntry::Empty(d) => (0..6).fold(0u64, |b, j| b | ((d[j] as u64) << (8 + 4 * j))),
        REntry::Uniform { material, base } => 1 | ((material as u64) << 16) | ((base as u64) << 32),
        REntry::Node => 2,
    }
}

/// §10.2's stream of `e`.
pub fn encode(e: &RefEpoch) -> Vec<u8> {
    let mut o = Vec::new();
    o.extend_from_slice(&1u16.to_le_bytes());
    match e.from {
        None => o.push(0x00),
        Some(f) => {
            o.push(0x01);
            o.extend_from_slice(&f.to_le_bytes());
        }
    }
    o.extend_from_slice(&e.to.to_le_bytes());
    o.push(0x56);
    o.extend_from_slice(&(e.retired.len() as u32).to_le_bytes());
    for &(k, id) in &e.retired {
        put_key(&mut o, k.lod, k.x, k.y, k.z);
        o.extend_from_slice(&id.to_le_bytes());
    }
    o.extend_from_slice(&(e.changed.len() as u32).to_le_bytes());
    for c in &e.changed {
        put_key(&mut o, c.key.lod, c.key.x, c.key.y, c.key.z);
        o.extend_from_slice(&c.id.to_le_bytes());
        o.extend_from_slice(&c.generation.to_le_bytes());
        o.push(c.mask);
        o.push(c.born as u8);
        match &c.content {
            RContent::Uniform(m) => {
                o.push(0x01);
                o.extend_from_slice(&m.to_le_bytes());
            }
            RContent::Payload(p) => {
                o.push(0x02);
                o.extend_from_slice(&(p.len() as u32).to_le_bytes());
                o.extend_from_slice(p);
            }
        }
    }
    o.extend_from_slice(&(e.kept.len() as u32).to_le_bytes());
    for k in &e.kept {
        put_key(&mut o, k.key.lod, k.key.x, k.key.y, k.key.z);
        o.extend_from_slice(&k.id.to_le_bytes());
        o.extend_from_slice(&k.generation.to_le_bytes());
        o.push(k.flags);
        if k.flags & 2 != 0 {
            o.extend_from_slice(&k.uniform.expect("REPRESENTATION carries a material").to_le_bytes());
        }
    }
    o.extend_from_slice(&(e.entries.len() as u32).to_le_bytes());
    for &(c, en) in &e.entries {
        put_key(&mut o, c.lod, c.x, c.y, c.z);
        o.extend_from_slice(&entry_u64(en).to_le_bytes());
    }
    o
}

struct Rd<'a> {
    b: &'a [u8],
    at: usize,
}

impl Rd<'_> {
    fn take(&mut self, n: usize) -> &[u8] {
        let s = &self.b[self.at..self.at + n];
        self.at += n;
        s
    }
    fn u8(&mut self) -> u8 {
        self.take(1)[0]
    }
    fn u16(&mut self) -> u16 {
        u16::from_le_bytes(self.take(2).try_into().unwrap())
    }
    fn u32(&mut self) -> u32 {
        u32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn i32(&mut self) -> i32 {
        i32::from_le_bytes(self.take(4).try_into().unwrap())
    }
    fn u64(&mut self) -> u64 {
        u64::from_le_bytes(self.take(8).try_into().unwrap())
    }
    fn bkey(&mut self) -> BrickKey {
        BrickKey::new(self.u8(), self.i32(), self.i32(), self.i32())
    }
    fn ckey(&mut self) -> ChunkKey {
        ChunkKey::new(self.u8(), self.i32(), self.i32(), self.i32())
    }
}

/// Parses a well-formed §10.2 stream (panics on anything else: it reads the engine's output).
pub fn decode(b: &[u8]) -> RefEpoch {
    let mut r = Rd { b, at: 0 };
    assert_eq!(r.u16(), 1, "format");
    let from = match r.u8() {
        0 => None,
        1 => Some(r.u64()),
        t => panic!("from tag {t}"),
    };
    let to = r.u64();
    assert_eq!(r.u8(), 0x56, "part tag");
    let n = r.u32();
    let retired = (0..n).map(|_| (r.bkey(), r.u32())).collect();
    let n = r.u32();
    let mut changed = Vec::new();
    for _ in 0..n {
        let key = r.bkey();
        let id = r.u32();
        let generation = r.u16();
        let mask = r.u8();
        let born = match r.u8() {
            0 => false,
            1 => true,
            v => panic!("born byte {v}"),
        };
        let content = match r.u8() {
            1 => RContent::Uniform(r.u16()),
            2 => {
                let len = r.u32() as usize;
                RContent::Payload(r.take(len).to_vec())
            }
            t => panic!("content tag {t}"),
        };
        changed.push(RChanged { key, id, generation, mask, born, content });
    }
    let n = r.u32();
    let mut kept = Vec::new();
    for _ in 0..n {
        let key = r.bkey();
        let id = r.u32();
        let generation = r.u16();
        let flags = r.u8();
        let uniform = if flags & 2 != 0 { Some(r.u16()) } else { None };
        kept.push(RKept { key, id, generation, flags, uniform });
    }
    let n = r.u32();
    let mut entries = Vec::new();
    for _ in 0..n {
        let c = r.ckey();
        let bits = r.u64();
        let e = match bits & 3 {
            0 => {
                assert_eq!(bits & !0xFFFF_FF00, 0, "empty entry reserved bits");
                let mut d = [0u8; 6];
                for (j, v) in d.iter_mut().enumerate() {
                    *v = ((bits >> (8 + 4 * j)) & 15) as u8;
                }
                REntry::Empty(d)
            }
            1 => {
                assert_eq!(bits & 0xFFFC, 0, "uniform entry reserved bits");
                REntry::Uniform { material: (bits >> 16) as u16, base: (bits >> 32) as u32 }
            }
            2 => {
                assert_eq!(bits, 2, "node entry with a reference or reserved bits");
                REntry::Node
            }
            _ => panic!("kind 3"),
        };
        entries.push((c, e));
    }
    assert_eq!(r.at, b.len(), "trailing bytes");
    RefEpoch { from, to, retired, changed, kept, entries }
}

// ---------------------------------------------------------------------------------------------
// §2: VR1–VR10, in rule order (returns the first failing rule's number).

fn sorted_strict<T, K: Ord>(v: &[T], k: impl Fn(&T) -> K) -> bool {
    v.windows(2).all(|w| k(&w[0]) < k(&w[1]))
}

/// VR1–VR10 of ADR 0021 §2; `extent = None` checks only the rules that need no extent.
pub fn ref_validate(e: &RefEpoch, extent: Option<&Extent>) -> Result<(), u8> {
    // VR1
    if !sorted_strict(&e.retired, |r| r.0)
        || !sorted_strict(&e.changed, |c| c.key)
        || !sorted_strict(&e.kept, |k| k.key)
        || !sorted_strict(&e.entries, |c| c.0)
    {
        return Err(1);
    }
    let retired: BTreeMap<BrickKey, u32> = e.retired.iter().copied().collect();
    let changed: BTreeMap<BrickKey, &RChanged> = e.changed.iter().map(|c| (c.key, c)).collect();
    let kept: BTreeSet<BrickKey> = e.kept.iter().map(|k| k.key).collect();
    // VR2
    if kept.iter().any(|k| changed.contains_key(k) || retired.contains_key(k)) {
        return Err(2);
    }
    // VR3
    if retired.keys().any(|k| changed.get(k).is_some_and(|c| !c.born)) {
        return Err(3);
    }
    // VR4
    if e.changed.iter().any(|c| if c.born { c.mask != 0xFF } else { c.mask == 0 }) {
        return Err(4);
    }
    // VR5
    if e.kept.iter().any(|k| !(1..=3).contains(&k.flags) || k.uniform.is_some() != (k.flags & 2 != 0)) {
        return Err(5);
    }
    // VR6
    let mut live: Vec<u32> = e.changed.iter().map(|c| c.id).chain(e.kept.iter().map(|k| k.id)).collect();
    let mut dead: Vec<u32> = e.retired.iter().map(|r| r.1).collect();
    live.sort_unstable();
    dead.sort_unstable();
    if live.windows(2).any(|w| w[0] == w[1]) || dead.windows(2).any(|w| w[0] == w[1]) {
        return Err(6);
    }
    // VR6 of revision 7: in an image, every implied id `base + n` (n < 512) of a Uniform entry is
    // distinct from every other implied id and from every listed id (a set of all of them).
    if e.from.is_none() {
        let mut all: BTreeSet<u64> = live.iter().map(|&id| id as u64).collect();
        for &(_, en) in &e.entries {
            if let REntry::Uniform { base, .. } = en {
                for n in 0..512u64 {
                    if !all.insert(base as u64 + n) {
                        return Err(6);
                    }
                }
            }
        }
    }
    // VR7
    if live.iter().chain(&dead).any(|&id| id == u32::MAX) {
        return Err(7);
    }
    for c in &e.changed {
        match &c.content {
            RContent::Uniform(m) => {
                if *m == 0 {
                    return Err(7);
                }
            }
            RContent::Payload(p) => {
                if BrickPayload::decode(p).is_err() {
                    return Err(7);
                }
            }
        }
    }
    if e.kept.iter().any(|k| k.uniform == Some(0)) {
        return Err(7);
    }
    for &(_, en) in &e.entries {
        if let REntry::Uniform { material, base } = en
            && (material == 0 || base.checked_add(511).is_none_or(|last| last == u32::MAX))
        {
            return Err(7);
        }
    }
    // VR8
    if e.entries.iter().any(|(_, en)| matches!(en, REntry::Empty(d) if d.iter().any(|&v| v > 15))) {
        return Err(8);
    }
    // VR9
    match e.from {
        None => {
            if !e.retired.is_empty() || !e.kept.is_empty() {
                return Err(9);
            }
            let entries: BTreeMap<ChunkKey, REntry> = e.entries.iter().copied().collect();
            let mut node_bricks: BTreeMap<ChunkKey, usize> = BTreeMap::new();
            for c in &e.changed {
                if !c.born || entries.get(&c.key.chunk()) != Some(&REntry::Node) {
                    return Err(9);
                }
                *node_bricks.entry(c.key.chunk()).or_default() += 1;
            }
            // The image shape: every non-empty brick of every Node chunk is listed, and a Node
            // chunk always holds one (ADR 0020 §4).
            if entries.iter().any(|(c, en)| *en == REntry::Node && !node_bricks.contains_key(c)) {
                return Err(9);
            }
            if let Some(x) = extent
                && e.entries.iter().filter(|c| x.contains_chunk(c.0)).count() != x.chunk_count()
            {
                return Err(9);
            }
        }
        Some(f) => {
            if f >= e.to {
                return Err(9);
            }
        }
    }
    // VR10
    if e.from.is_some() && e.entries.iter().any(|c| matches!(c.1, REntry::Uniform { .. })) {
        return Err(10);
    }
    let bricks = e
        .retired
        .iter()
        .map(|r| r.0)
        .chain(e.changed.iter().map(|c| c.key))
        .chain(e.kept.iter().map(|k| k.key));
    for k in bricks {
        if k.lod != 0 || extent.is_some_and(|x| !x.contains_brick(k)) {
            return Err(10);
        }
    }
    for (c, _) in &e.entries {
        if c.lod != 0 || extent.is_some_and(|x| !x.contains_chunk(*c)) {
            return Err(10);
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// §8.5: the reference consumer, per key.

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RBrick {
    pub id: u32,
    pub generation: u16,
    pub content: RContent,
}

/// A presented state: entries and bricks.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct RefState {
    pub to: Option<u64>,
    pub entries: BTreeMap<ChunkKey, REntry>,
    pub bricks: BTreeMap<BrickKey, RBrick>,
}

/// `dirty[K]` = (start, born, chg, mask, flags).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct RDirty {
    pub start: Option<u32>,
    pub born: bool,
    pub chg: bool,
    pub mask: u8,
    pub flags: u8,
}

pub type Dirty = BTreeMap<BrickKey, RDirty>;

/// The held bricks of chunk `c` (a plain scan, independent of the key order).
fn bricks_of(s: &RefState, c: ChunkKey) -> Vec<BrickKey> {
    s.bricks.keys().copied().filter(|k| k.chunk() == c).collect()
}

/// Applies `t` to (`s`, `d`) by §8.5 steps 1–7, checking every precondition (I4), including
/// revision 7's representation preconditions (F3): a chunk that leaves Uniform lists each of its
/// held bricks (retired, changed, or kept with `REPRESENTATION`), and after the transition every
/// chunk it touches agrees with its entry (Empty: no brick; Uniform: no retired or changed brick;
/// Node: at least one brick). `contiguous` checks `t.from = s.to` (off for chains of one tick's
/// per-apply transitions). Does not run `validate`. On error the state is unspecified.
pub fn ref_apply(s: &mut RefState, d: &mut Dirty, t: &RefEpoch, contiguous: bool) -> Result<(), String> {
    match t.from {
        None => {
            *s = RefState::default();
            d.clear();
        }
        Some(f) => {
            if contiguous && s.to != Some(f) {
                return Err(format!("not contiguous: state at {:?}, transition from {f}", s.to));
            }
            let listed: BTreeSet<BrickKey> = t
                .retired
                .iter()
                .map(|r| r.0)
                .chain(t.changed.iter().map(|c| c.key))
                .chain(t.kept.iter().filter(|k| k.flags & 2 != 0).map(|k| k.key))
                .collect();
            for &(c, _) in &t.entries {
                if matches!(s.entries.get(&c), Some(REntry::Uniform { .. }))
                    && bricks_of(s, c).iter().any(|k| !listed.contains(k))
                {
                    return Err(format!("chunk {c:?} leaves Uniform without listing every brick"));
                }
            }
        }
    }
    for &(c, e) in &t.entries {
        s.entries.insert(c, e);
    }
    if t.from.is_none() {
        for &(c, e) in &t.entries {
            if let REntry::Uniform { material, base } = e {
                for n in 0..512usize {
                    let k = c.brick(n);
                    s.bricks.insert(
                        k,
                        RBrick { id: base + n as u32, generation: 1, content: RContent::Uniform(material) },
                    );
                    d.insert(k, RDirty { start: None, born: true, chg: true, mask: 0xFF, flags: 0 });
                }
            }
        }
    }
    for &(k, x) in &t.retired {
        match s.bricks.get(&k) {
            Some(b) if b.id == x => {}
            _ => return Err(format!("retire {k:?} {x}: not held")),
        }
        let start = d.get(&k).map_or(Some(x), |e| e.start);
        d.insert(k, RDirty { start, born: false, chg: false, mask: 0, flags: 0 });
        s.bricks.remove(&k);
    }
    for c in &t.changed {
        let held = s.bricks.get(&c.key).map(|b| b.id);
        if c.born {
            if held.is_some() {
                return Err(format!("born {:?}: occupied", c.key));
            }
            let start = d.get(&c.key).and_then(|e| e.start);
            d.insert(c.key, RDirty { start, born: true, chg: true, mask: 0xFF, flags: 0 });
        } else {
            if held != Some(c.id) {
                return Err(format!("change {:?} {}: not held", c.key, c.id));
            }
            let e = d.entry(c.key).or_insert(RDirty {
                start: Some(c.id),
                born: false,
                chg: false,
                mask: 0,
                flags: 0,
            });
            e.chg = true;
            e.mask = if e.born { 0xFF } else { e.mask | c.mask };
            e.flags = 0;
        }
        s.bricks.insert(c.key, RBrick { id: c.id, generation: c.generation, content: c.content.clone() });
    }
    for k in &t.kept {
        let ok = s.bricks.get(&k.key).is_some_and(|b| {
            b.id == k.id
                && b.generation == k.generation
                && (k.flags & 2 == 0 || Some(&b.content) == k.uniform.map(RContent::Uniform).as_ref())
        });
        if !ok {
            return Err(format!("kept {:?}: disagrees", k.key));
        }
        let e = d.entry(k.key).or_insert(RDirty {
            start: Some(k.id),
            born: false,
            chg: false,
            mask: 0,
            flags: 0,
        });
        if !e.chg {
            e.flags |= k.flags;
        }
    }
    let mut ids: Vec<u32> = s.bricks.values().map(|b| b.id).collect();
    ids.sort_unstable();
    if ids.windows(2).any(|w| w[0] == w[1]) {
        return Err("one id at two keys".into());
    }
    if t.from.is_some() {
        let rewritten: BTreeSet<ChunkKey> =
            t.retired.iter().map(|r| r.0.chunk()).chain(t.changed.iter().map(|c| c.key.chunk())).collect();
        let touched: BTreeSet<ChunkKey> = t
            .entries
            .iter()
            .map(|e| e.0)
            .chain(rewritten.iter().copied())
            .chain(t.kept.iter().map(|k| k.key.chunk()))
            .collect();
        for c in touched {
            let n = bricks_of(s, c).len();
            let ok = match s.entries.get(&c) {
                Some(REntry::Empty(_)) => n == 0,
                Some(REntry::Uniform { .. }) => !rewritten.contains(&c),
                Some(REntry::Node) => n >= 1,
                None => false,
            };
            if !ok {
                return Err(format!("chunk {c:?} disagrees with its entry"));
            }
        }
    }
    let bricks = &s.bricks;
    d.retain(|k, e| e.start.is_some() || bricks.contains_key(k));
    s.to = Some(t.to);
    Ok(())
}

/// §8.2's encoding of the per-key effect of a window (from `from` to `to`), with `entries` the
/// union of the window's entries (last writer).
pub fn effect_epoch(
    from: Option<u64>,
    to: u64,
    s: &RefState,
    d: &Dirty,
    entries: &BTreeMap<ChunkKey, REntry>,
) -> RefEpoch {
    let mut e = RefEpoch { from, to, ..RefEpoch::default() };
    for (&k, f) in d {
        let end = s.bricks.get(&k);
        if let Some(st) = f.start
            && (end.is_none() || f.born)
        {
            e.retired.push((k, st));
        }
        let Some(b) = end else { continue };
        if f.chg {
            e.changed.push(RChanged {
                key: k,
                id: b.id,
                generation: b.generation,
                mask: f.mask,
                born: f.born,
                content: b.content.clone(),
            });
        } else if f.flags != 0 {
            let uniform = (f.flags & 2 != 0).then(|| match b.content {
                RContent::Uniform(m) => m,
                RContent::Payload(_) => panic!("REPRESENTATION of a payload brick"),
            });
            e.kept.push(RKept { key: k, id: b.id, generation: b.generation, flags: f.flags, uniform });
        }
    }
    e.entries = entries.iter().map(|(c, v)| (*c, *v)).collect();
    e
}

/// §2's image of a state: every chunk; every brick of every Node chunk as born, mask 0xFF;
/// Uniform chunks' bricks implied (checked: base + n2, generation 1, the chunk's material).
/// `Err` if a brick lies in an Empty chunk or a Uniform chunk's brick disagrees with its entry.
pub fn image_of(s: &RefState, to: u64) -> Result<RefEpoch, String> {
    let mut e = RefEpoch { from: None, to, ..RefEpoch::default() };
    for (&k, b) in &s.bricks {
        match s.entries.get(&k.chunk()) {
            Some(REntry::Node) => e.changed.push(RChanged {
                key: k,
                id: b.id,
                generation: b.generation,
                mask: 0xFF,
                born: true,
                content: b.content.clone(),
            }),
            Some(REntry::Uniform { material, base }) => {
                if b.id != base + k.n2_in_chunk() as u32
                    || b.generation != 1
                    || b.content != RContent::Uniform(*material)
                {
                    return Err(format!("brick {k:?} disagrees with its Uniform entry"));
                }
            }
            other => return Err(format!("brick {k:?} in a chunk with entry {other:?}")),
        }
    }
    // ADR 0020 §5: a Node chunk of a state holds a non-empty brick (one left without becomes
    // Empty), so a state with a brick-less Node chunk has no image (VR9, review finding F1).
    for (c, v) in &s.entries {
        if *v == REntry::Node && !e.changed.iter().any(|b| b.key.chunk() == *c) {
            return Err(format!("Node chunk {c:?} without a brick"));
        }
    }
    e.entries = s.entries.iter().map(|(c, v)| (*c, *v)).collect();
    Ok(e)
}

/// The expected fold of `ts` (P3, P5): applied one by one from `start` (ignored when `ts[0]` is an
/// image), then encoded from the effect, or as the image of the final state.
pub fn ref_fold(start: &RefState, ts: &[RefEpoch], contiguous: bool) -> Result<RefEpoch, String> {
    let first = ts.first().expect("a window");
    let mut s = start.clone();
    let mut d = Dirty::new();
    let mut entries = BTreeMap::new();
    for t in ts {
        ref_apply(&mut s, &mut d, t, contiguous)?;
        for &(c, e) in &t.entries {
            entries.insert(c, e);
        }
    }
    let to = ts.last().unwrap().to;
    match first.from {
        None => image_of(&s, to),
        Some(_) => Ok(effect_epoch(first.from, to, &s, &d, &entries)),
    }
}

// ---------------------------------------------------------------------------------------------
// World snapshots and per-apply transitions (ADR 0020 §6, §8; ADR 0021 §5, §8.4).

/// The state of a world through its public, non-presentation API. Generations come from `gens`,
/// which [`track_generations`] maintains by ADR 0020 §6's rules.
pub fn snapshot(w: &VoxelWorld, gens: &BTreeMap<u32, u16>, to: u64) -> RefState {
    let mut s = RefState { to: Some(to), ..RefState::default() };
    for c in w.extent().chunks_morton() {
        match w.chunk_entry(c).expect("chunk of the extent").value() {
            EntryValue::Empty(d) => {
                s.entries.insert(c, REntry::Empty(d));
            }
            EntryValue::Uniform { material, base } => {
                s.entries.insert(c, REntry::Uniform { material, base: base.0 });
                for n in 0..512usize {
                    let id = base.0 + n as u32;
                    let generation = gens.get(&id).copied().unwrap_or(0);
                    s.bricks
                        .insert(c.brick(n), RBrick { id, generation, content: RContent::Uniform(material) });
                }
            }
            EntryValue::Node { .. } => {
                s.entries.insert(c, REntry::Node);
                let node = w.chunk_node(c).expect("node");
                for n in 0..512usize {
                    if !node.masks().is_nonempty(n) {
                        continue;
                    }
                    let id = node.brick_ids()[node.masks().rank(n)].0;
                    let content = match node.brick(n).expect("non-empty") {
                        NodeBrick::Uniform(m) => RContent::Uniform(m),
                        NodeBrick::Payload(p) => RContent::Payload(p.bytes().to_vec()),
                    };
                    let generation = gens.get(&id).copied().unwrap_or(0);
                    s.bricks.insert(c.brick(n), RBrick { id, generation, content });
                }
            }
            EntryValue::NotResident => panic!("not resident in M1"),
        }
    }
    s
}

/// ADR 0020 §6: allocation sets old + 1 (wrapping, never reset); a brick non-empty at both ends
/// of an apply with net different content gets + 1. `before` and `after` carry ids and content.
pub fn track_generations(before: &RefState, after: &RefState, gens: &mut BTreeMap<u32, u16>) {
    for (k, a) in &after.bricks {
        match before.bricks.get(k) {
            None => {
                let g = gens.entry(a.id).or_insert(0);
                *g = g.wrapping_add(1);
            }
            Some(b) => {
                assert_eq!(b.id, a.id, "an id changed at a key non-empty at both ends");
                if b.content != a.content {
                    let g = gens.entry(a.id).or_insert(0);
                    *g = g.wrapping_add(1);
                }
            }
        }
    }
}

/// Re-reads the generations of `s`'s bricks from `gens`.
pub fn with_generations(mut s: RefState, gens: &BTreeMap<u32, u16>) -> RefState {
    for b in s.bricks.values_mut() {
        b.generation = gens.get(&b.id).copied().unwrap_or(0);
    }
    s
}

/// One apply's transition from the states before and after it and its report (§8.4 and §5):
/// `retired` for bricks emptied; `changed` for the report's changed bricks non-empty after it
/// (born iff empty before, then mask 0xFF, else the report's block mask); `kept` with `EXPOSURE`
/// for the report's exposure bricks and `REPRESENTATION` for the unchanged bricks of a chunk that
/// went from Uniform to Node; `entries` for every chunk whose logical entry differs.
pub fn apply_transition(b: &RefState, a: &RefState, rep: &EditReport, from: u64, to: u64) -> RefEpoch {
    let mut e = RefEpoch { from: Some(from), to, ..RefEpoch::default() };
    for (k, br) in &b.bricks {
        if !a.bricks.contains_key(k) {
            e.retired.push((*k, br.id));
        }
    }
    let changed: BTreeMap<BrickKey, u8> = rep.changed.iter().map(|c| (c.key, c.block_mask)).collect();
    // The report is consistent with the snapshots: every key whose content differs is listed.
    for (k, ab) in &a.bricks {
        if let Some(bb) = b.bricks.get(k) {
            assert_eq!(bb.content != ab.content, changed.contains_key(k), "report vs snapshot at {k:?}");
        } else {
            assert!(changed.contains_key(k), "allocated brick {k:?} not in the report");
        }
    }
    for (&k, &mask) in &changed {
        let Some(ab) = a.bricks.get(&k) else { continue };
        let born = !b.bricks.contains_key(&k);
        e.changed.push(RChanged {
            key: k,
            id: ab.id,
            generation: ab.generation,
            mask: if born { 0xFF } else { mask },
            born,
            content: ab.content.clone(),
        });
    }
    let mut kept: BTreeMap<BrickKey, u8> = BTreeMap::new();
    for &k in &rep.exposure_changed {
        assert!(a.bricks.contains_key(&k) && !changed.contains_key(&k), "exposure brick {k:?}");
        *kept.entry(k).or_default() |= 1;
    }
    for (&c, &eb) in &b.entries {
        if matches!(eb, REntry::Uniform { .. }) && a.entries.get(&c) == Some(&REntry::Node) {
            for n in 0..512usize {
                let k = c.brick(n);
                if a.bricks.contains_key(&k) && !changed.contains_key(&k) {
                    *kept.entry(k).or_default() |= 2;
                }
            }
        }
    }
    for (k, flags) in kept {
        let ab = &a.bricks[&k];
        let uniform = (flags & 2 != 0).then(|| match ab.content {
            RContent::Uniform(m) => m,
            RContent::Payload(_) => panic!("unchanged brick of a Uniform chunk is a payload"),
        });
        e.kept.push(RKept { key: k, id: ab.id, generation: ab.generation, flags, uniform });
    }
    for (&c, &ae) in &a.entries {
        if b.entries.get(&c) != Some(&ae) {
            e.entries.push((c, ae));
        }
    }
    e
}

/// ADR 0020 §8's `content_hash` stream of a state (for V2 against `VoxelWorld::content_hash`).
pub fn content_stream(s: &RefState) -> Vec<u8> {
    let mut out = Vec::new();
    let mut by_chunk: BTreeMap<ChunkKey, Vec<(usize, &RBrick)>> = BTreeMap::new();
    for (k, b) in &s.bricks {
        by_chunk.entry(k.chunk()).or_default().push((k.n2_in_chunk(), b));
    }
    for (c, mut v) in by_chunk {
        v.sort_by_key(|e| e.0);
        put_key(&mut out, c.lod, c.x, c.y, c.z);
        let (mut ne, mut full) = ([0u64; 8], [0u64; 8]);
        for &(i, b) in &v {
            ne[i / 64] |= 1 << (i % 64);
            let is_full = match &b.content {
                RContent::Uniform(_) => true,
                RContent::Payload(p) => BrickPayload::decode(p).unwrap().is_full(),
            };
            if is_full {
                full[i / 64] |= 1 << (i % 64);
            }
        }
        for w in ne.iter().chain(full.iter()) {
            out.extend_from_slice(&w.to_le_bytes());
        }
        for &(_, b) in &v {
            match &b.content {
                RContent::Uniform(m) => {
                    out.push(1);
                    out.extend_from_slice(&m.to_le_bytes());
                }
                RContent::Payload(p) => {
                    out.push(2);
                    out.extend_from_slice(&(p.len() as u32).to_le_bytes());
                    out.extend_from_slice(p);
                }
            }
        }
    }
    out
}
