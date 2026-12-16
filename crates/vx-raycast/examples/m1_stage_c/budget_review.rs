//! Independent review of the ADR 0027 budget counters (B-0010; AGENTS.md rules 3 and 8).
//!
//! Written by the reviewer from the definitions (B-0010 "Method", `tools/m1/README.md`, ADR 0020
//! §2–§4 and §8) without the author's helpers: nothing from `budget`, `budget_dedup`,
//! `budget_storm` or `budget_ref` computes a reference value here. `budget::run` is only the
//! system under test, and its JSON (the record's own output, so field names and units are checked
//! too) is compared with:
//!
//! * a dense copy of the content (read once through `material_via_view`);
//! * N2 order and payload lengths written from ADR 0020 §2 and §3 (header, `occ` unless full,
//!   palette padded to 4 B, index words), cross-checked against `encode_brick`'s bytes;
//! * surface voxels, N1a, N1b and the outside-solid variant by plain voxel loops;
//! * rows by their geometric definitions (ring 0 as the cube of radius R around the eye's chunk,
//!   the simulation window as a square of half-width 1,920 voxels in x and z);
//! * dedup with sets of byte strings;
//! * the storm on the dense array: carves by the sphere's definition (voxel centre within 40
//!   voxels of the top voxel's centre), predicates recomputed around every blast, and the
//!   policies by their meaning (P1, P2: a deferred brick returns when touched or when it is no
//!   longer N1a; P3: when touched or when a face neighbour changed), never by the `EditReport`.
//!
//! Every per-blast array, every statistic (sum, mean, p99, max, 10-blast window) and the worst
//! blasts are compared.

#![allow(clippy::needless_range_loop)]

use crate::views::{box_views, sun_dir, sun_origin};
use std::collections::{BTreeMap, BTreeSet};
use vx_bench::json::Json;
use vx_core::{IVec3, Rng};
use vx_fixtures::{Fixture, FixtureId};
use vx_jobs::JobSystem;
use vx_lod::SimWindow;
use vx_lod::presets::PROVISIONAL_TIER_PRESETS;
use vx_lod::rings::ClipmapRings;
use vx_raycast::{Mode, PinholeCamera, Ray, Tracer};
use vx_voxel::{
    ChunkKey, EncodedBrick, EntryValue, Extent, MaterialId, VoxelGridView, VoxelWorld, encode_brick,
    material_via_view,
};

const DIR6: [[i32; 3]; 6] = [[-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1]];

fn p16(x: u64) -> u64 {
    x.div_ceil(16) * 16
}

/// ADR 0020 §2: `n2(x, y, z) = block·64 + x4 + 4·z4 + 16·y4`, `block = bx + 2·bz + 4·by`.
fn n2_adr(x: usize, y: usize, z: usize) -> usize {
    ((x >> 2) + 2 * (z >> 2) + 4 * (y >> 2)) * 64 + (x & 3) + 4 * (z & 3) + 16 * (y & 3)
}

fn n2_table() -> [[usize; 3]; 512] {
    let mut t = [[usize::MAX; 3]; 512];
    for z in 0..8 {
        for y in 0..8 {
            for x in 0..8 {
                let i = n2_adr(x, y, z);
                assert_eq!(t[i], [usize::MAX; 3], "n2 is a bijection");
                t[i] = [x, y, z];
                assert_eq!(i, vx_voxel::n2::n2(x, y, z), "ADR 0020 §2 order");
            }
        }
    }
    t
}

/// Dense content of the extent.
#[derive(Clone)]
struct Grid {
    lo: [i32; 3],
    d: [i32; 3],
    m: Vec<MaterialId>,
}

impl Grid {
    fn of(w: &VoxelWorld) -> Grid {
        let e = w.extent();
        let (a, b) = (e.min_voxel(), e.max_voxel());
        let lo = [a.x, a.y, a.z];
        let d = [b.x - a.x + 1, b.y - a.y + 1, b.z - a.z + 1];
        let mut m = Vec::with_capacity(d.iter().map(|&x| x as usize).product());
        for z in 0..d[2] {
            for y in 0..d[1] {
                for x in 0..d[0] {
                    m.push(material_via_view(w, IVec3::new(lo[0] + x, lo[1] + y, lo[2] + z)));
                }
            }
        }
        Grid { lo, d, m }
    }

    fn index(&self, p: [i32; 3]) -> Option<usize> {
        let l = [p[0] - self.lo[0], p[1] - self.lo[1], p[2] - self.lo[2]];
        if (0..3).all(|a| l[a] >= 0 && l[a] < self.d[a]) {
            Some(((l[2] as usize * self.d[1] as usize) + l[1] as usize) * self.d[0] as usize + l[0] as usize)
        } else {
            None
        }
    }

    /// `None` outside the extent.
    fn get(&self, p: [i32; 3]) -> Option<MaterialId> {
        self.index(p).map(|i| self.m[i])
    }

    /// Bricks per axis and the first brick.
    fn bricks(&self) -> ([i32; 3], [i32; 3]) {
        ([self.lo[0] >> 3, self.lo[1] >> 3, self.lo[2] >> 3], [self.d[0] / 8, self.d[1] / 8, self.d[2] / 8])
    }
}

/// One brick, from the definitions.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct B {
    count: u32,
    distinct: u32,
    /// Distinct materials if the brick is one material (inline uniform when full).
    single: Option<MaterialId>,
    /// Table A surface voxels (outside empty) and the outside-solid variant.
    sigma: u32,
    sigma_solid: u32,
    /// Payload length by ADR 0020 §3 (`None`: empty or inline uniform).
    len: Option<u64>,
    /// Payload bytes (`encode_brick`), for dedup.
    bytes: Option<Vec<u8>>,
    /// Index width in bits (payloads only).
    width: u64,
}

impl B {
    fn full(&self) -> bool {
        self.count == 512
    }
    fn nonempty(&self) -> bool {
        self.count > 0
    }
    fn inline(&self) -> bool {
        self.full() && self.distinct == 1
    }
}

/// ADR 0020 §3's length and index width of a payload brick.
fn payload_len(count: u32, full: bool, distinct: u32) -> (u64, u64) {
    let (w, pal) = match distinct {
        0 => unreachable!("payload bricks are non-empty"),
        1 => (0, 2),
        2 => (1, 4),
        3..=4 => (2, 2 * distinct as u64),
        5..=16 => (4, 2 * distinct as u64),
        17..=255 => (8, 2 * distinct as u64),
        _ => (16, 0),
    };
    let pal = pal.div_ceil(4) * 4;
    let idx = 4 * (count as u64 * w).div_ceil(32);
    (4 + if full { 0 } else { 64 } + pal + idx, w)
}

fn brick_info(g: &Grid, t: &[[usize; 3]; 512], b: [i32; 3]) -> B {
    let mut mats = [0 as MaterialId; 512];
    let mut out = B::default();
    let mut set = BTreeSet::new();
    for i in 0..512 {
        let [x, y, z] = t[i];
        let p = [8 * b[0] + x as i32, 8 * b[1] + y as i32, 8 * b[2] + z as i32];
        let m = g.get(p).expect("brick inside");
        mats[i] = m;
        if m == 0 {
            continue;
        }
        out.count += 1;
        set.insert(m);
        let mut s = false;
        let mut s_solid = false;
        for d in DIR6 {
            match g.get([p[0] + d[0], p[1] + d[1], p[2] + d[2]]) {
                None => s = true,
                Some(0) => {
                    s = true;
                    s_solid = true;
                }
                Some(_) => {}
            }
        }
        out.sigma += u32::from(s);
        out.sigma_solid += u32::from(s_solid);
    }
    out.distinct = set.len() as u32;
    if out.distinct == 1 {
        out.single = set.first().copied();
    }
    let enc = encode_brick(&mats);
    match (&enc, out.count) {
        (EncodedBrick::Empty, 0) => {}
        (EncodedBrick::Uniform(m), 512) => assert!(out.distinct == 1 && Some(*m) == out.single, "{b:?}"),
        (EncodedBrick::Payload(bytes), _) => {
            assert!(!out.inline(), "{b:?}: a full one-material brick is inline");
            let (len, w) = payload_len(out.count, out.full(), out.distinct);
            assert_eq!(bytes.len() as u64, len, "{b:?}: ADR 0020 §3 length");
            assert_eq!(bytes[0] as u32, if out.distinct > 255 { 0 } else { out.distinct }, "palette_len");
            assert_eq!((bytes[1] >> 3) & 1 == 1, out.full(), "{b:?}: header bit 11");
            out.len = Some(len);
            out.width = w;
            out.bytes = Some(bytes.clone());
        }
        _ => panic!("{b:?}: encode_brick disagrees with the counts"),
    }
    out
}

/// Every brick of the grid, indexed by brick coordinates.
struct Bricks {
    b0: [i32; 3],
    n: [i32; 3],
    v: Vec<B>,
}

impl Bricks {
    fn of(g: &Grid, t: &[[usize; 3]; 512]) -> Bricks {
        let (b0, n) = g.bricks();
        let mut v = Vec::with_capacity((n[0] * n[1] * n[2]) as usize);
        for z in 0..n[2] {
            for y in 0..n[1] {
                for x in 0..n[0] {
                    v.push(brick_info(g, t, [b0[0] + x, b0[1] + y, b0[2] + z]));
                }
            }
        }
        Bricks { b0, n, v }
    }

    fn idx(&self, b: [i32; 3]) -> Option<usize> {
        let l = [b[0] - self.b0[0], b[1] - self.b0[1], b[2] - self.b0[2]];
        (0..3)
            .all(|a| l[a] >= 0 && l[a] < self.n[a])
            .then(|| ((l[2] * self.n[1] + l[1]) * self.n[0] + l[0]) as usize)
    }

    fn get(&self, b: [i32; 3]) -> Option<&B> {
        self.idx(b).map(|i| &self.v[i])
    }

    fn n1a(&self, b: [i32; 3]) -> bool {
        self.get(b).is_some_and(|x| x.nonempty() && x.sigma == 0)
    }

    /// Full and the six face-neighbour bricks inside the extent and full.
    fn n1b(&self, b: [i32; 3]) -> bool {
        self.get(b).is_some_and(|x| x.full())
            && DIR6.iter().all(|d| self.get([b[0] + d[0], b[1] + d[1], b[2] + d[2]]).is_some_and(B::full))
    }

    fn n1a_solid(&self, b: [i32; 3]) -> bool {
        self.get(b).is_some_and(|x| x.nonempty() && x.sigma_solid == 0)
    }

    fn preds(&self, b: [i32; 3]) -> [bool; 3] {
        [self.n1a(b), self.n1b(b), self.n1a_solid(b)]
    }
}

fn bucket(k: u32) -> usize {
    match k {
        0 | 1 => 0,
        2 => 1,
        3 | 4 => 2,
        5..=8 => 3,
        9..=16 => 4,
        17..=255 => 5,
        _ => 6,
    }
}

/// Per-predicate counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Pd {
    bricks: u64,
    inline: u64,
    payload: u64,
    pad: u64,
    len: u64,
    ra: u64,
    rb: u64,
    hist: [u64; 7],
}

/// Per-row counters.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Row {
    chunks: u64,
    node: u64,
    uniform: u64,
    nonempty: u64,
    inline: u64,
    pfull: u64,
    ppart: u64,
    surf: u64,
    surf_solid: u64,
    occ: u64,
    r: u64,
    exposed: u64,
    ri: u64,
    p: [Pd; 3],
    a_not_b: u64,
    a_not_full: u64,
    b_not_a: u64,
    lay: [u64; 10],
}

impl Row {
    fn add(&mut self, o: &Row) {
        macro_rules! add {
            ($($f:ident),*) => { $( self.$f += o.$f; )* };
        }
        add!(chunks, node, uniform, nonempty, inline, pfull, ppart, surf, surf_solid, occ, r, exposed, ri);
        add!(a_not_b, a_not_full, b_not_a);
        for k in 0..3 {
            let (a, b) = (&mut self.p[k], &o.p[k]);
            a.bricks += b.bricks;
            a.inline += b.inline;
            a.payload += b.payload;
            a.pad += b.pad;
            a.len += b.len;
            a.ra += b.ra;
            a.rb += b.rb;
            for h in 0..7 {
                a.hist[h] += b.hist[h];
            }
        }
        for j in 0..10 {
            self.lay[j] += o.lay[j];
        }
    }
}

/// The global brick coordinates of N2 index `bi` of chunk `k`.
fn brick_at(k: ChunkKey, t: &[[usize; 3]; 512], bi: usize) -> [i32; 3] {
    let [x, y, z] = t[bi];
    [8 * k.x + x as i32, 8 * k.y + y as i32, 8 * k.z + z as i32]
}

/// Exposed-only compaction (ADR 0005 §5 as B-FMT-1 sizes it): the index words of every occupied
/// voxel replaced by a 64 B exposed mask, 16 B of rank prefixes and the indices of the exposed
/// voxels; chosen at index widths of at least 4 bits when shorter.
fn compacted(b: &B) -> u64 {
    let len = b.len.expect("payload");
    if b.width < 4 {
        return len;
    }
    let words = |n: u64| 4 * (n * b.width).div_ceil(32);
    let c = len - words(b.count as u64) + 64 + 16 + words(b.sigma as u64);
    c.min(len)
}

/// The counters of chunk `k`; `kind` 0 Empty, 1 Uniform, 2 Node from the definitions.
fn chunk_row(br: &Bricks, k: ChunkKey, t: &[[usize; 3]; 512]) -> (Row, u8) {
    let mut s = Row { chunks: 1, r: 8, ri: 8, lay: [8; 10], ..Default::default() };
    for p in s.p.iter_mut() {
        p.ra = 8;
        p.rb = 8;
    }
    let bs: Vec<(usize, &B, [bool; 3])> = (0..512)
        .map(|bi| {
            let b = brick_at(k, t, bi);
            (bi, br.get(b).expect("inside"), br.preds(b))
        })
        .filter(|(_, b, _)| b.nonempty())
        .collect();
    if bs.is_empty() {
        return (s, 0);
    }
    let uniform = bs.len() == 512 && bs.iter().all(|(_, b, _)| b.inline() && b.single == bs[0].1.single);
    for (_, b, d) in &bs {
        s.surf += b.sigma as u64;
        s.surf_solid += b.sigma_solid as u64;
        s.occ += b.count as u64;
        s.exposed += u64::from(b.sigma > 0);
        s.a_not_b += u64::from(d[0] && !d[1]);
        s.a_not_full += u64::from(d[0] && !b.full());
        s.b_not_a += u64::from(d[1] && !d[0]);
        for k in 0..3 {
            if d[k] {
                s.p[k].bricks += 1;
                s.p[k].hist[bucket(b.distinct)] += 1;
                if b.inline() {
                    s.p[k].inline += 1;
                }
            }
        }
    }
    s.nonempty = bs.len() as u64;
    if uniform {
        s.uniform = 1;
        return (s, 1);
    }
    s.node = 1;
    let np = bs.len() as u64;
    let head = 144 + p16(8 * np);
    let mut pay = 0;
    let mut keep = [0u64; 3];
    let mut nd = [0u64; 3];
    let mut lay = [0u64; 10];
    for (_, b, d) in &bs {
        for k in 0..3 {
            nd[k] += u64::from(d[k]);
        }
        let Some(len) = b.len else {
            s.inline += 1;
            continue;
        };
        if b.full() {
            s.pfull += 1;
        } else {
            s.ppart += 1;
        }
        pay += p16(len);
        let part = |x: u64| if b.full() { 0 } else { x };
        let v = [p16(len + 4), p16(len + 8), p16(len + part(4)), p16(len + part(8)), p16(compacted(b))];
        for j in 0..5 {
            lay[j] += v[j];
            if !d[0] {
                lay[5 + j] += v[j];
            }
        }
        for k in 0..3 {
            if d[k] {
                s.p[k].payload += 1;
                s.p[k].pad += p16(len);
                s.p[k].len += len;
            } else {
                keep[k] += p16(len);
            }
        }
    }
    s.r = 8 + head + pay;
    s.ri = 8 + 144 + 64 + p16(4 * np + 4 * s.exposed) + pay;
    for k in 0..3 {
        s.p[k].ra = 8 + head + keep[k];
        s.p[k].rb = 8 + 144 + if nd[k] > 0 { 64 } else { 0 } + p16(8 * (np - nd[k])) + keep[k];
    }
    for j in 0..10 {
        s.lay[j] = 8 + head + lay[j];
    }
    (s, 2)
}

/// Row membership by the definitions: whole; ring 0 (cube of radius R around the eye's chunk)
/// per PROVISIONAL preset and eye; the default simulation window (square of half-width 1,920
/// voxels in x and z, all heights) around the extent centre and each eye clamped to the extent.
fn row_sets(e: &Extent, eyes: &[(String, IVec3)]) -> Vec<(String, Vec<bool>)> {
    let n = e.chunk_count();
    let mut out = vec![("whole//world".to_string(), vec![true; n])];
    for preset in PROVISIONAL_TIER_PRESETS.iter() {
        let r = match preset.name {
            "LOW" => 24,
            "MID" => 45,
            "HIGH" => 88,
            other => panic!("unknown preset {other}"),
        };
        for (name, eye) in eyes {
            let rings = ClipmapRings::new(&preset.policy, 1, *eye).unwrap();
            assert_eq!(rings.radius(), r, "{}", preset.name);
            let c = [eye.x >> 6, eye.y >> 6, eye.z >> 6];
            let v = (0..n)
                .map(|ci| {
                    let k = e.chunk_at(ci);
                    (k.x - c[0]).abs() <= r as i32
                        && (k.y - c[1]).abs() <= r as i32
                        && (k.z - c[2]).abs() <= r as i32
                })
                .collect();
            out.push((format!("render_lod0_ring/{}/{name}", preset.name), v));
        }
    }
    assert_eq!(SimWindow::DEFAULT.half_width_vox, 1920);
    let hw = 1920i64;
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let mut foci = vec![("extent_centre".to_string(), (lo.x + hi.x) / 2, (lo.z + hi.z) / 2)];
    foci.extend(eyes.iter().map(|(n, p)| (n.clone(), p.x.clamp(lo.x, hi.x), p.z.clamp(lo.z, hi.z))));
    for (name, fx, fz) in foci {
        let hit = |c: i32, f: i32| {
            let (a, b) = (64 * c as i64, 64 * c as i64 + 63);
            a <= f as i64 + hw && b >= f as i64 - hw
        };
        let v = (0..n)
            .map(|ci| {
                let k = e.chunk_at(ci);
                hit(k.x, fx) && hit(k.z, fz)
            })
            .collect();
        out.push((format!("simulation_window//{name}"), v));
    }
    out
}

fn get<'a>(j: &'a Json, path: &[&str]) -> &'a Json {
    path.iter().fold(j, |j, k| j.get(k).unwrap_or_else(|| panic!("missing {k} in {path:?}")))
}

fn u(j: &Json, path: &[&str]) -> u64 {
    get(j, path).as_u64().unwrap_or_else(|| panic!("{path:?} is not a u64"))
}

fn arr(j: &Json, path: &[&str]) -> Vec<u64> {
    get(j, path).as_array().unwrap().iter().map(|x| x.as_u64().unwrap()).collect()
}

/// `a / b` as the record writes it (`null` when `b == 0`).
fn check_ratio(j: &Json, path: &[&str], a: u64, b: u64, what: &str) {
    let v = get(j, path);
    if b == 0 {
        assert!(matches!(v, Json::Null), "{what}: {path:?} should be null");
    } else {
        let want = a as f64 / b as f64;
        let got = v.as_f64().unwrap();
        assert!((got - want).abs() <= 1e-12 * want.abs().max(1.0), "{what}: {path:?} {got} vs {want}");
    }
}

/// Dedup of one row and configuration: (bricks, unique, bytes of all, bytes of unique).
fn dedup_of<'a>(it: impl Iterator<Item = &'a [u8]>) -> [u64; 4] {
    let mut set: BTreeSet<&[u8]> = BTreeSet::new();
    let (mut n, mut all) = (0, 0);
    for b in it {
        n += 1;
        all += p16(b.len() as u64);
        set.insert(b);
    }
    let uniq: u64 = set.iter().map(|b| p16(b.len() as u64)).sum();
    [n, set.len() as u64, all, uniq]
}

/// Compares every row of the static part of `budget.json` with the reference.
fn check_static(
    what: &str,
    w: &VoxelWorld,
    br: &Bricks,
    t: &[[usize; 3]; 512],
    eyes: &[(String, IVec3)],
    hash: fn(&[u8]) -> u64,
    c: &Json,
) {
    let e = w.extent();
    let n = e.chunk_count();
    // Per chunk: counters, kind, and the payload byte strings with their deferral bits.
    let mut per: Vec<Row> = Vec::with_capacity(n);
    let mut pays: Vec<Vec<(&[u8], [bool; 3])>> = Vec::with_capacity(n);
    for ci in 0..n {
        let k = e.chunk_at(ci);
        let (row, kind) = chunk_row(br, k, t);
        let store_kind = match w.entry(k).unwrap().value() {
            EntryValue::Empty(_) => 0,
            EntryValue::Uniform { .. } => 1,
            EntryValue::Node { .. } => 2,
            EntryValue::NotResident => panic!("{what}: not resident"),
        };
        assert_eq!(kind, store_kind, "{what}: kind of chunk {ci}");
        if kind == 2 {
            let blob = w.chunk_node(k).unwrap().blob().len() as u64;
            assert_eq!(8 + blob, row.r, "{what}: R of chunk {ci} vs its serialised blob");
        }
        per.push(row);
        let mut v = Vec::new();
        for bi in 0..512 {
            let b = brick_at(k, t, bi);
            let x = br.get(b).unwrap();
            if let Some(bytes) = &x.bytes {
                v.push((bytes.as_slice(), br.preds(b)));
            }
        }
        pays.push(v);
    }
    let sets = row_sets(&e, eyes);
    let rows = get(c, &["rows"]).as_array().unwrap();
    assert_eq!(rows.len(), sets.len(), "{what}: rows");
    let preds = ["n1a", "n1b", "n1a_outside_solid"];
    let lays = [
        "occ_aligned_8_all_payloads",
        "cell_mask_all_payloads",
        "occ_aligned_8_partial_only",
        "cell_mask_partial_only",
        "exposed_only_compaction",
        "occ_aligned_8_all_payloads_after_n1a_marker_a",
        "cell_mask_all_payloads_after_n1a_marker_a",
        "occ_aligned_8_partial_only_after_n1a_marker_a",
        "cell_mask_partial_only_after_n1a_marker_a",
        "exposed_only_compaction_after_n1a_marker_a",
    ];
    for (ri, ((label, member), j)) in sets.iter().zip(rows).enumerate() {
        let what = format!("{what}: row {ri} {label}");
        let mut parts = label.split('/');
        let (kind, tier, focus) = (parts.next().unwrap(), parts.next().unwrap(), parts.next().unwrap());
        assert_eq!(get(j, &["kind"]).as_str(), Some(kind), "{what}");
        assert_eq!(get(j, &["tier_preset"]).as_str(), (!tier.is_empty()).then_some(tier), "{what}");
        assert_eq!(get(j, &["focus"]).as_str(), Some(focus), "{what}");
        let mut s = Row::default();
        let mut cols = BTreeSet::new();
        for ci in 0..n {
            if member[ci] {
                s.add(&per[ci]);
                let k = e.chunk_at(ci);
                cols.insert((k.x, k.z));
            }
        }
        let columns = 4096 * cols.len() as u64;
        let pairs: [(&str, u64); 16] = [
            ("columns", columns),
            ("chunks", s.chunks),
            ("node_chunks", s.node),
            ("uniform_chunks", s.uniform),
            ("nonempty_bricks", s.nonempty),
            ("inline_uniform_bricks", s.inline),
            ("payload_bricks_full", s.pfull),
            ("payload_bricks_partial", s.ppart),
            ("surface_voxels", s.surf),
            ("surface_voxels_outside_solid", s.surf_solid),
            ("occupied_voxels", s.occ),
            ("cells_of_nonempty_chunks", 262_144 * (s.node + s.uniform)),
            ("bytes_r", s.r),
            ("n1a_minus_n1b_bricks", s.a_not_b),
            ("n1a_not_full_bricks", s.a_not_full),
            ("n1b_not_in_n1a_bricks", s.b_not_a),
        ];
        for (k, v) in pairs {
            assert_eq!(u(j, &[k]), v, "{what}: {k}");
        }
        assert_eq!(u(j, &["modelled_blob_vs_serialised_mismatching_nodes"]), 0, "{what}");
        check_ratio(j, &["r_bytes_per_surface_voxel"], s.r, s.surf, &what);
        check_ratio(j, &["r_bytes_per_column"], s.r, columns, &what);
        check_ratio(j, &["r_bytes_per_nonempty_brick"], s.r, s.nonempty, &what);
        for (k, name) in preds.iter().enumerate() {
            let p = &s.p[k];
            let q = |f: &str| u(j, &["predicates", name, f]);
            assert_eq!(q("deferred_bricks"), p.bricks, "{what}: {name}");
            assert_eq!(q("deferred_inline_bricks"), p.inline, "{what}: {name}");
            assert_eq!(q("deferred_payload_bricks"), p.payload, "{what}: {name}");
            assert_eq!(p.inline + p.payload, p.bricks, "{what}: {name}");
            assert_eq!(q("deferred_payload_bytes_pad16"), p.pad, "{what}: {name}");
            assert_eq!(q("deferred_payload_bytes_len"), p.len, "{what}: {name}");
            assert_eq!(q("deferred_voxels"), 512 * p.bricks, "{what}: {name}");
            assert_eq!(q("bytes_r_marker_a"), p.ra, "{what}: {name}");
            assert_eq!(s.r - p.ra, p.pad, "{what}: {name}: marker A saves exactly the payloads");
            assert_eq!(q("bytes_r_marker_b"), p.rb, "{what}: {name}");
            for (h, hn) in ["1", "2", "3-4", "5-8", "9-16", "17-255", "256+"].iter().enumerate() {
                assert_eq!(
                    u(j, &["predicates", name, "deferred_distinct_materials", hn]),
                    p.hist[h],
                    "{what}"
                );
            }
            for (acc, b) in [("marker_a", p.ra), ("marker_b", p.rb)] {
                check_ratio(
                    j,
                    &["predicates", name, &format!("{acc}_bytes_per_surface_voxel")],
                    b,
                    s.surf,
                    &what,
                );
                check_ratio(j, &["predicates", name, &format!("{acc}_bytes_per_column")], b, columns, &what);
                check_ratio(
                    j,
                    &["predicates", name, &format!("{acc}_bytes_per_nonempty_brick")],
                    b,
                    s.nonempty,
                    &what,
                );
            }
        }
        let un = s.nonempty - s.exposed;
        let ids: [(&str, u64); 10] = [
            ("exposed_bricks", s.exposed),
            ("unexposed_bricks", un),
            ("id_bytes_every_brick", 4 * s.nonempty),
            ("id_bytes_exposed_only", 4 * s.exposed),
            ("generation_bytes_every_brick", 2 * s.nonempty),
            ("generation_bytes_exposed_only", 2 * s.exposed),
            ("bytes_r_i2_compacted", s.ri),
            ("i1_sentinel_generation_saving_bytes", 2 * un),
            ("i1_light_page_m5_projection_bytes", 4 * un),
            ("b0009_exposed_only_saving_6u_bytes", 6 * un),
        ];
        for (k, v) in ids {
            assert_eq!(u(j, &["ids", k]), v, "{what}: ids {k}");
        }
        assert_eq!(un, s.p[0].bricks, "{what}: unexposed bricks are the N1a bricks");
        for (jx, name) in lays.iter().enumerate() {
            assert_eq!(u(j, &["layouts_bytes_r_style", name]), s.lay[jx], "{what}: {name}");
        }
        // Dedup, pool scope per row: every payload, after N1a, after N1b.
        for (cfg, name) in ["all_payloads", "after_n1a", "after_n1b"].iter().enumerate() {
            let keep = |d: &[bool; 3]| cfg == 0 || !d[cfg - 1];
            let it = (0..n)
                .filter(|&ci| member[ci])
                .flat_map(|ci| pays[ci].iter().filter(|(_, d)| keep(d)).map(|(b, _)| *b));
            let [nb, nu, all, uniq] = dedup_of(it);
            let base = if cfg == 0 { s.r } else { s.p[cfg - 1].ra };
            let q = |f: &str| u(j, &["dedup_exact", name, f]);
            assert_eq!(q("payload_bricks"), nb, "{what}: dedup {name}");
            assert_eq!(q("unique_payloads"), nu, "{what}: dedup {name}");
            assert_eq!(q("duplicate_bricks"), nb - nu, "{what}: dedup {name}");
            assert_eq!(q("payload_bytes_pad16"), all, "{what}: dedup {name}");
            assert_eq!(q("unique_payload_bytes_pad16"), uniq, "{what}: dedup {name}");
            assert_eq!(q("bytes_saved"), all - uniq, "{what}: dedup {name}");
            assert_eq!(q("bytes_r_base"), base, "{what}: dedup {name}");
            assert_eq!(q("bytes_r_base_minus_saved"), base - (all - uniq), "{what}: dedup {name}");
            check_ratio(j, &["dedup_exact", name, "ratio_bricks_per_unique"], nb, nu, &what);
        }
    }
    // Dedup context: chunk scope (whole world), largest group, hash-equal byte-different groups.
    let whole: Row = per.iter().fold(Row::default(), |mut a, b| {
        a.add(b);
        a
    });
    for (cfg, name) in ["all_payloads", "after_n1a", "after_n1b"].iter().enumerate() {
        let keep = |d: &[bool; 3]| cfg == 0 || !d[cfg - 1];
        let (mut pairs, mut uniq, mut all) = (0u64, 0u64, 0u64);
        for v in &pays {
            let set: BTreeSet<&[u8]> = v.iter().filter(|(_, d)| keep(d)).map(|(b, _)| *b).collect();
            pairs += set.len() as u64;
            uniq += set.iter().map(|b| p16(b.len() as u64)).sum::<u64>();
            all += v.iter().filter(|(_, d)| keep(d)).map(|(b, _)| p16(b.len() as u64)).sum::<u64>();
        }
        let base = if cfg == 0 { whole.r } else { whole.p[cfg - 1].ra };
        let q = |f: &str| u(c, &["dedup_meta", "chunk_scope_whole_world", name, f]);
        assert_eq!(q("group_chunk_pairs"), pairs, "{what}: chunk scope {name}");
        assert_eq!(q("unique_payload_bytes_pad16"), uniq, "{what}: chunk scope {name}");
        assert_eq!(q("bytes_saved"), all - uniq, "{what}: chunk scope {name}");
        assert_eq!(q("bytes_r_base_minus_saved"), base - (all - uniq), "{what}: chunk scope {name}");
    }
    let mut groups: BTreeMap<&[u8], u64> = BTreeMap::new();
    for v in &pays {
        for (b, _) in v {
            *groups.entry(*b).or_default() += 1;
        }
    }
    assert_eq!(
        u(c, &["dedup_meta", "largest_group_all_payloads"]),
        groups.values().copied().max().unwrap_or(0)
    );
    let hashes: BTreeSet<u64> = groups.keys().map(|b| hash(b)).collect();
    assert_eq!(
        u(c, &["dedup_meta", "hash_equal_byte_different_groups"]),
        (groups.len() - hashes.len()) as u64,
        "{what}"
    );
}

/// The ray counters: walks counted as the harness defines them (every valid primary ray, the
/// sun ray of every hit), and the premise of the zero count: no ray hits an N1a or N1b brick
/// (a walk from empty space enters bricks through empty voxels, so it can only read a deferred
/// brick by hitting it).
fn check_rays(what: &str, w: &VoxelWorld, br: &Bricks, cams: &[(String, PinholeCamera)], c: &Json) {
    let tr = Tracer::with_modes(w, &[Mode::V]);
    let (mut primary, mut sun, mut hits_deferred) = (0u64, 0u64, 0u64);
    for (_, cam) in cams {
        for r in cam.rays() {
            if tr.prepare(&r, f32::INFINITY).is_err() {
                continue;
            }
            primary += 1;
            let Some(h) = tr.cast(Mode::V, &r, f32::INFINITY).unwrap() else { continue };
            let b = [h.voxel.x >> 3, h.voxel.y >> 3, h.voxel.z >> 3];
            hits_deferred += u64::from(br.n1a(b) || br.n1b(b));
            let s = Ray::from_point(sun_origin(&r, h.t), sun_dir());
            if tr.prepare(&s, f32::INFINITY).is_err() {
                continue;
            }
            sun += 1;
            if let Some(h) = tr.cast(Mode::V, &s, f32::INFINITY).unwrap() {
                let b = [h.voxel.x >> 3, h.voxel.y >> 3, h.voxel.z >> 3];
                hits_deferred += u64::from(br.n1a(b) || br.n1b(b));
            }
        }
    }
    let rr = get(c, &["rays_reading_deferred_bricks"]);
    assert_eq!(u(rr, &["primary_walks"]), primary, "{what}");
    assert_eq!(u(rr, &["sun_walks"]), sun, "{what}");
    assert!(primary > 0 && sun > 0, "{what}");
    assert_eq!(hits_deferred, 0, "{what}: a ray hits a deferred brick");
    assert_eq!(arr(rr, &["walks_reading_deferred_brick_ref"])[..2], [0, 0], "{what}");
    assert_eq!(arr(rr, &["walks_reading_deferred_payload"])[..2], [0, 0], "{what}");
}

/// One blast of the reference storm (the record's per-blast fields).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct RBlast {
    index: u64,
    /// Per policy: a, t, x, m, m_payload, t_pad, x_pad, m_pad, m_len, voxels, chunks.
    p: [[u64; 11]; 3],
    shared: [u64; 11],
    /// Bricks of ∪ M (regenerated once per blast) and their chunks.
    regen: (u64, u64),
}

struct RStorm {
    blasts: Vec<RBlast>,
    /// The content after the storm.
    grid: Grid,
    skipped: u64,
    deferred: ([u64; 3], [u64; 3]),
    ra: ([u64; 3], [u64; 3]),
    r: (u64, u64),
}

/// (R, R^A per policy) of the whole world with deferred sets `d`.
fn world_bytes(
    br: &Bricks,
    e: &Extent,
    t: &[[usize; 3]; 512],
    d: &[BTreeSet<[i32; 3]>; 3],
) -> (u64, [u64; 3]) {
    let (mut r, mut ra) = (0u64, [0u64; 3]);
    for ci in 0..e.chunk_count() {
        let k = e.chunk_at(ci);
        let bs: Vec<([i32; 3], &B)> = (0..512)
            .map(|bi| brick_at(k, t, bi))
            .map(|b| (b, br.get(b).unwrap()))
            .filter(|(_, x)| x.nonempty())
            .collect();
        let uniform = bs.len() == 512 && bs.iter().all(|(_, x)| x.inline() && x.single == bs[0].1.single);
        if bs.is_empty() || uniform {
            r += 8;
            ra.iter_mut().for_each(|x| *x += 8);
            continue;
        }
        let head = 8 + 144 + p16(8 * bs.len() as u64);
        r += head;
        ra.iter_mut().for_each(|x| *x += head);
        for (b, x) in &bs {
            if let Some(len) = x.len {
                r += p16(len);
                for p in 0..3 {
                    if !d[p].contains(b) {
                        ra[p] += p16(len);
                    }
                }
            }
        }
    }
    (r, ra)
}

/// The storm by its definitions on the dense array, starting from `g` (the world at storm start).
fn ref_storm(mut g: Grid, e: &Extent, t: &[[usize; 3]; 512], seed: u64, blasts: u64) -> RStorm {
    let mut br = Bricks::of(&g, t);
    let all: Vec<[i32; 3]> = (0..br.v.len())
        .map(|i| {
            let i = i as i32;
            let (nx, ny) = (br.n[0], br.n[1]);
            [br.b0[0] + i % nx, br.b0[1] + (i / nx) % ny, br.b0[2] + i / (nx * ny)]
        })
        .collect();
    let mut d: [BTreeSet<[i32; 3]>; 3] = [
        all.iter().copied().filter(|&b| br.n1a(b)).collect(),
        all.iter().copied().filter(|&b| br.n1b(b)).collect(),
        all.iter().copied().filter(|&b| br.n1b(b)).collect(),
    ];
    let start_deferred = [0, 1, 2].map(|p| d[p].len() as u64);
    let (r0, ra0) = world_bytes(&br, e, t, &d);
    // Exact dedup groups at start (every payload, whole world) and each brick's start payload.
    let mut members: BTreeMap<Vec<u8>, u64> = BTreeMap::new();
    let mut start_payload: BTreeMap<[i32; 3], Vec<u8>> = BTreeMap::new();
    for &b in &all {
        if let Some(bytes) = &br.get(b).unwrap().bytes {
            *members.entry(bytes.clone()).or_default() += 1;
            start_payload.insert(b, bytes.clone());
        }
    }
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let c = [(lo.x + hi.x) / 2, (lo.z + hi.z) / 2];
    let (x0, x1) = ((c[0] - 512).max(lo.x), (c[0] + 512).min(hi.x + 1));
    let (z0, z1) = ((c[1] - 512).max(lo.z), (c[1] + 512).min(hi.z + 1));
    let mut out = RStorm {
        blasts: Vec::new(),
        grid: Grid { lo: [0; 3], d: [0; 3], m: Vec::new() },
        skipped: 0,
        deferred: ([0; 3], [0; 3]),
        ra: ([0; 3], [0; 3]),
        r: (0, 0),
    };
    for i in 0..blasts {
        let mut rng = Rng::new(seed, i, 0);
        let (x, z) = (rng.range_i32(x0, x1), rng.range_i32(z0, z1));
        let Some(y) = (lo.y..=hi.y).rev().find(|&y| g.get([x, y, z]) != Some(0)) else {
            out.skipped += 1;
            continue;
        };
        let top = [x, y, z];
        let blo = [0, 1, 2].map(|a| (top[a] - 40).max(g.lo[a]));
        let bhi = [0, 1, 2].map(|a| (top[a] + 40).min(g.lo[a] + g.d[a] - 1));
        let mut rb = RBlast { index: i, ..Default::default() };
        let overlaps = |b: &[i32; 3]| (0..3).all(|a| 8 * b[a] <= bhi[a] && 8 * b[a] + 7 >= blo[a]);
        for p in 0..3 {
            rb.p[p][0] = d[p].iter().filter(|b| overlaps(b)).count() as u64;
        }
        // The carve: voxel centres within 40 voxels of the top voxel's centre.
        let mut changed_vox = Vec::new();
        for z in blo[2]..=bhi[2] {
            for y in blo[1]..=bhi[1] {
                for x in blo[0]..=bhi[0] {
                    let dd = [x - top[0], y - top[1], z - top[2]];
                    if dd[0] * dd[0] + dd[1] * dd[1] + dd[2] * dd[2] <= 1600 {
                        let vi = g.index([x, y, z]).unwrap();
                        if g.m[vi] != 0 {
                            g.m[vi] = 0;
                            changed_vox.push([x, y, z]);
                        }
                    }
                }
            }
        }
        let bk = |p: [i32; 3]| [p[0] >> 3, p[1] >> 3, p[2] >> 3];
        let changed: BTreeSet<[i32; 3]> = changed_vox.iter().map(|&p| bk(p)).collect();
        // Bricks before (for bytes) and the recomputed bricks around the blast.
        let (cb_lo, cb_hi) = (bk(blo).map(|v| v - 1), bk(bhi).map(|v| v + 1));
        let mut before: BTreeMap<[i32; 3], B> = BTreeMap::new();
        for bz in cb_lo[2]..=cb_hi[2] {
            for by in cb_lo[1]..=cb_hi[1] {
                for bx in cb_lo[0]..=cb_hi[0] {
                    let b = [bx, by, bz];
                    if let Some(ix) = br.idx(b) {
                        let nb = brick_info(&g, t, b);
                        before.insert(b, std::mem::replace(&mut br.v[ix], nb));
                    }
                }
            }
        }
        // ADR 0020 §8's exposure list: non-empty after, inside, not changed, with a face-adjacent
        // changed voxel in another brick.
        let mut expo: BTreeSet<[i32; 3]> = BTreeSet::new();
        for &p in &changed_vox {
            for dd in DIR6 {
                let nb = bk([p[0] + dd[0], p[1] + dd[1], p[2] + dd[2]]);
                if nb != bk(p) && !changed.contains(&nb) && br.get(nb).is_some_and(B::nonempty) {
                    expo.insert(nb);
                }
            }
        }
        let mut union: BTreeSet<[i32; 3]> = BTreeSet::new();
        for p in 0..3 {
            let tt: BTreeSet<[i32; 3]> = changed.iter().filter(|b| d[p].contains(*b)).copied().collect();
            let xs: BTreeSet<[i32; 3]> = d[p]
                .iter()
                .filter(|b| !tt.contains(*b))
                .filter(|&&b| {
                    if p < 2 {
                        !br.n1a(b)
                    } else {
                        DIR6.iter().any(|dd| changed.contains(&[b[0] + dd[0], b[1] + dd[1], b[2] + dd[2]]))
                    }
                })
                .copied()
                .collect();
            let q = &mut rb.p[p];
            q[1] = tt.len() as u64;
            q[2] = xs.len() as u64;
            q[3] = q[1] + q[2];
            let mut chunks = BTreeSet::new();
            for (b, touched) in tt.iter().map(|b| (b, true)).chain(xs.iter().map(|b| (b, false))) {
                let old = before.get(b).expect("un-deferred bricks lie near the blast");
                if let Some(len) = old.len {
                    q[4] += 1;
                    q[if touched { 5 } else { 6 }] += p16(len);
                    q[8] += len;
                }
                chunks.insert([b[0] >> 3, b[1] >> 3, b[2] >> 3]);
                d[p].remove(b);
                union.insert(*b);
            }
            q[7] = q[5] + q[6];
            q[9] = 512 * q[3];
            q[10] = chunks.len() as u64;
            if p == 0 {
                rb.shared[3] = q[2] + tt.iter().filter(|&&b| br.get(b).unwrap().nonempty()).count() as u64;
            }
        }
        rb.regen = (
            union.len() as u64,
            union.iter().map(|b| [b[0] >> 3, b[1] >> 3, b[2] >> 3]).collect::<BTreeSet<_>>().len() as u64,
        );
        let sh = &mut rb.shared;
        sh[0] = changed.len() as u64;
        sh[1] = expo.len() as u64;
        sh[2] = changed_vox.len() as u64;
        for b in &changed {
            let x = br.get(*b).unwrap();
            if let Some(len) = x.len {
                sh[4] += 1;
                sh[5] += p16(len);
                sh[6] += p16(len + 4);
                sh[7] += p16(len + 8);
                sh[8] += 4;
            } else if x.nonempty() {
                sh[8] += 4;
            }
            if let Some(bytes) = start_payload.remove(b) {
                let m = members.get_mut(&bytes).unwrap();
                if *m >= 2 {
                    sh[9] += 1;
                    sh[10] += p16(bytes.len() as u64);
                }
                *m -= 1;
            }
        }
        out.blasts.push(rb);
    }
    // The sets equal the predicates at the end (P1 = N1a, P3 = N1b, P2 within N1a).
    let n1a: BTreeSet<[i32; 3]> = all.iter().copied().filter(|&b| br.n1a(b)).collect();
    let n1b: BTreeSet<[i32; 3]> = all.iter().copied().filter(|&b| br.n1b(b)).collect();
    assert_eq!(d[0], n1a, "P1 tracks N1a");
    assert_eq!(d[2], n1b, "P3 tracks N1b");
    assert!(d[1].is_subset(&d[0]));
    // The incrementally updated bricks equal a fresh pass.
    assert!(Bricks::of(&g, t).v == br.v, "incremental brick state");
    let (r1, ra1) = world_bytes(&br, e, t, &d);
    out.deferred = (start_deferred, [0, 1, 2].map(|p| d[p].len() as u64));
    out.ra = (ra0, ra1);
    out.r = (r0, r1);
    out.grid = g;
    out
}

/// Sum, mean, p99 (index ⌊(n − 1)·99/100⌋), max and the largest sum over 10 consecutive blast
/// indices (skipped blasts count 0).
fn check_stats(j: &Json, idx: &[u64], v: &[u64], requested: u64, what: &str) {
    assert_eq!(arr(j, &["per_blast"]), v, "{what}: per-blast array");
    let mut s = v.to_vec();
    s.sort_unstable();
    let sum: u64 = v.iter().sum();
    assert_eq!(u(j, &["sum"]), sum, "{what}: sum");
    assert_eq!(u(j, &["max"]), s.last().copied().unwrap_or(0), "{what}: max");
    if !s.is_empty() {
        assert_eq!(u(j, &["p99"]), s[(s.len() - 1) * 99 / 100], "{what}: p99");
        let mean = sum as f64 / s.len() as f64;
        assert!((get(j, &["mean"]).as_f64().unwrap() - mean).abs() <= 1e-9 * mean.max(1.0), "{what}: mean");
    }
    let mut full = vec![0u64; requested as usize];
    for (&i, &x) in idx.iter().zip(v) {
        full[i as usize] = x;
    }
    let best = (0..full.len().saturating_sub(9).max(1))
        .map(|a| full[a..(a + 10).min(full.len())].iter().sum::<u64>())
        .max()
        .unwrap_or(0);
    assert_eq!(u(j, &["max_10_consecutive_blasts"]), best, "{what}: 10-blast window");
}

/// Compares the storm part of `budget.json` with the reference storm.
fn check_storm(what: &str, c: &Json, rs: &RStorm, blasts: u64) {
    let s = get(c, &["ds5_storm"]);
    let idx: Vec<u64> = rs.blasts.iter().map(|b| b.index).collect();
    assert_eq!(u(s, &["blasts_requested"]), blasts, "{what}");
    assert_eq!(u(s, &["blasts_applied"]), rs.blasts.len() as u64, "{what}");
    assert_eq!(u(s, &["blasts_skipped_empty_column"]), rs.skipped, "{what}");
    assert_eq!(arr(s, &["blast_index"]), idx, "{what}");
    assert_eq!(u(s, &["voxels_removed"]), rs.blasts.iter().map(|b| b.shared[2]).sum::<u64>(), "{what}");
    assert_eq!(u(s, &["start", "bytes_r"]), rs.r.0, "{what}");
    assert_eq!(u(s, &["end", "bytes_r"]), rs.r.1, "{what}");
    let pols = ["p1_n1a_exposure_lists", "p2_n1b_exposure_lists", "p3_n1b_invariant"];
    let names = [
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
    for (p, pol) in pols.iter().enumerate() {
        let pj = get(s, &["policies", pol]);
        assert_eq!(u(pj, &["deferred_bricks_at_start"]), rs.deferred.0[p], "{what}: {pol}");
        assert_eq!(u(pj, &["deferred_bricks_at_end"]), rs.deferred.1[p], "{what}: {pol}");
        assert_eq!(u(pj, &["bytes_r_marker_a_at_start"]), rs.ra.0[p], "{what}: {pol}");
        assert_eq!(u(pj, &["bytes_r_marker_a_at_end"]), rs.ra.1[p], "{what}: {pol}");
        assert_eq!(u(s, &["start", "deferred_bricks", pol]), rs.deferred.0[p], "{what}");
        assert_eq!(u(s, &["end", "bytes_r_marker_a", pol]), rs.ra.1[p], "{what}");
        for (k, name) in names.iter().enumerate() {
            let v: Vec<u64> = rs.blasts.iter().map(|b| b.p[p][k]).collect();
            check_stats(get(pj, &["per_blast", name]), &idx, &v, blasts, &format!("{what}: {pol} {name}"));
        }
        // Worst blasts: the first with the largest bytes (T + X payloads) and bricks (M).
        for (key, k) in [("worst_blast_by_bytes", 7), ("worst_blast_by_bricks", 3)] {
            let mut best: Option<&RBlast> = None;
            for b in &rs.blasts {
                if best.is_none_or(|w| b.p[p][k] > w.p[p][k]) {
                    best = Some(b);
                }
            }
            if let Some(b) = best {
                assert_eq!(u(pj, &[key, "index"]), b.index, "{what}: {pol} {key}");
                assert_eq!(u(pj, &[key, "tick"]), 2_000_000 + 6 * b.index, "{what}: {pol} {key}");
            }
        }
    }
    let shared = [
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
    for (k, name) in shared.iter().enumerate() {
        let v: Vec<u64> = rs.blasts.iter().map(|b| b.shared[k]).collect();
        check_stats(get(s, &["shared", name]), &idx, &v, blasts, &format!("{what}: shared {name}"));
    }
    let rg = get(s, &["regeneration"]);
    if rg.get("applicable").and_then(Json::as_bool) == Some(true) {
        assert_eq!(u(rg, &["bricks_compared"]), rs.blasts.iter().map(|b| b.regen.0).sum::<u64>(), "{what}");
        assert_eq!(
            u(rg, &["chunks_regenerated"]),
            rs.blasts.iter().map(|b| b.regen.1).sum::<u64>(),
            "{what}"
        );
        assert_eq!(u(rg, &["mismatches"]), 0, "{what}");
    }
    assert_eq!(u(s, &["changed_bricks_outside_region"]), 0, "{what}");
    assert_eq!(u(s, &["touched_without_captured_content"]), 0, "{what}");
    let checks = get(s, &["region_checks"]).as_array().unwrap();
    assert!(!checks.is_empty(), "{what}");
    for ch in checks {
        for k in ["p1_vs_n1a_recomputed", "p3_vs_n1b_recomputed", "p2_not_in_n1a", "p2_vs_n1b_start_and_p1"] {
            assert_eq!(u(ch, &[k]), 0, "{what}: {k}");
        }
        assert_eq!(arr(ch, &["visible_pending_per_policy"]), [0, 0, 0], "{what}");
    }
}

/// The regeneration sample at build: chunk indices 0, stride, 2·stride, … that hold an N1a
/// brick; every N1a brick of those chunks compared with the generator's encoding.
fn check_regen_sample(
    what: &str,
    w: &VoxelWorld,
    br: &Bricks,
    t: &[[usize; 3]; 512],
    f: &Fixture,
    stride: usize,
    c: &Json,
) {
    let e = w.extent();
    let jobs = JobSystem::new(2);
    let keys: Vec<ChunkKey> = (0..e.chunk_count())
        .step_by(stride)
        .map(|ci| e.chunk_at(ci))
        .filter(|&k| (0..512).any(|bi| br.n1a(brick_at(k, t, bi))))
        .collect();
    let gens = f.chunks(&keys, &jobs);
    let mut bricks = 0u64;
    for (k, g) in keys.iter().zip(&gens) {
        for bi in 0..512 {
            let b = brick_at(*k, t, bi);
            if !br.n1a(b) {
                continue;
            }
            bricks += 1;
            let x = br.get(b).unwrap();
            let got = g.bricks.iter().find(|e| e.0 as usize == bi).map(|e| &e.1);
            match (got, &x.bytes) {
                (Some(EncodedBrick::Payload(a)), Some(bytes)) => assert_eq!(a, bytes, "{what}: {b:?}"),
                (Some(EncodedBrick::Uniform(m)), None) => assert_eq!(Some(*m), x.single, "{what}: {b:?}"),
                other => panic!("{what}: {b:?}: generator {other:?}"),
            }
        }
    }
    let rs = get(c, &["regeneration_sample_at_build"]);
    assert_eq!(u(rs, &["chunks_regenerated"]), keys.len() as u64, "{what}");
    assert_eq!(u(rs, &["n1a_bricks_compared"]), bricks, "{what}");
    assert_eq!(u(rs, &["mismatches"]), 0, "{what}");
}

/// What a review exercised, so that a test can refuse a vacuous pass: N1a bricks, N1b bricks,
/// N1a bricks with a payload, payload bricks in a duplicate group, then the storm's Σ M and
/// Σ X (I for P3) per policy.
type Exercised = [u64; 10];

/// Runs `budget::run` on `w` (no B-ID-1 blasts, so the storm starts from the built world; the
/// record's identity with B-0008 covers the replay) and compares everything with the reference.
fn review(
    what: &str,
    w: VoxelWorld,
    fixture: Option<Fixture>,
    blasts: u64,
    hash: fn(&[u8]) -> u64,
) -> Exercised {
    let t = n2_table();
    let jobs = JobSystem::new(2);
    let views = box_views(&w, 59.0);
    let eyes: Vec<(String, IVec3)> = views
        .iter()
        .map(|v| {
            let p = v.eye.map(|c| c.floor() as i32);
            (format!("eye_{}", v.name), IVec3::new(p[0], p[1], p[2]))
        })
        .collect();
    let cams: Vec<(String, PinholeCamera)> = views
        .iter()
        .map(|v| {
            let mut c = v.aadf_camera();
            (c.width, c.height) = (64, 36);
            (v.name.clone(), c)
        })
        .collect();
    let g = Grid::of(&w);
    let br = Bricks::of(&g, &t);
    let o = crate::budget::Opts {
        ds5_seed: 0x5EED_0D55,
        ds5_blasts: blasts,
        ds5_tick0: 2_000_000,
        check_every: 25,
        id_cams: Vec::new(),
        id_tick0: 1_000_000,
        ray_cams: cams.clone(),
        fixture,
        lossless_stride: 3,
        hash,
        log: format!("review {what}"),
    };
    let e = w.extent();
    let mut ws = w.clone();
    let (_, c, _, ok) = crate::budget::run(&mut ws, &jobs, &eyes, &o);
    assert!(ok, "{what}: the harness's own verdict");
    check_static(what, &w, &br, &t, &eyes, hash, &c);
    check_rays(what, &w, &br, &cams, &c);
    if let Some(f) = &fixture {
        check_regen_sample(what, &w, &br, &t, f, 3, &c);
    }
    let mut ex = [0u64; 10];
    let mut groups: BTreeMap<&[u8], u64> = BTreeMap::new();
    for x in &br.v {
        if let Some(bytes) = &x.bytes {
            *groups.entry(bytes).or_default() += 1;
        }
    }
    ex[3] = groups.values().filter(|&&n| n > 1).sum();
    drop(groups);
    for (i, x) in br.v.iter().enumerate() {
        let i = i as i32;
        let (nx, ny) = (br.n[0], br.n[1]);
        let b = [br.b0[0] + i % nx, br.b0[1] + (i / nx) % ny, br.b0[2] + i / (nx * ny)];
        ex[0] += u64::from(br.n1a(b));
        ex[1] += u64::from(br.n1b(b));
        ex[2] += u64::from(br.n1a(b) && x.len.is_some());
    }
    drop(br);
    let rs = ref_storm(g, &e, &t, o.ds5_seed, blasts);
    check_storm(what, &c, &rs, blasts);
    // The store's world after the storm equals the reference's carves.
    assert!(Grid::of(&ws).m == rs.grid.m, "{what}: content after the storm");
    for p in 0..3 {
        ex[4 + p] = rs.blasts.iter().map(|b| b.p[p][3]).sum();
        ex[7 + p] = rs.blasts.iter().map(|b| b.p[p][2]).sum();
    }
    println!("review {what}: exercised {ex:?}");
    ex
}

/// Refuses a vacuous pass: some N1a brick, N1b a strict subset, some N1a payload, some
/// duplicate payload, and every policy moved bricks (M) and re-checked bricks (X or I).
fn assert_exercised(what: &str, ex: &[Exercised]) {
    let s: Vec<u64> = (0..10).map(|i| ex.iter().map(|e| e[i]).sum()).collect();
    assert!(s[0] > 0 && s[1] < s[0] && s[2] > 0 && s[3] > 0, "{what}: static part vacuous {s:?}");
    assert!(s[4..].iter().all(|&v| v > 0), "{what}: storm part vacuous {s:?}");
}

fn length_hash(b: &[u8]) -> u64 {
    b.len() as u64
}

#[test]
fn review_budget_counters_on_synthetic_worlds() {
    let blasts = if cfg!(debug_assertions) { 8 } else { 150 };
    let mut ex = vec![review("tiny", crate::worlds::tiny_world(), None, blasts, crate::budget::xxh)];
    // A hash that only separates lengths: groups must still follow the bytes.
    ex.push(review("tiny, length hash", crate::worlds::tiny_world(), None, 8, length_hash));
    if !cfg!(debug_assertions) {
        ex.push(review("hills", crate::worlds::hills_world(), None, 120, crate::budget::xxh));
    }
    assert_exercised("synthetic", &ex);
}

/// Fixture sub-boxes: three of W-TG (one at the extent corner) and one of W-TG-L, the W-RUB-M1
/// pile, a W-CITY building with its street (release only: generation is slow in debug).
#[test]
fn review_budget_counters_on_fixture_sub_boxes() {
    if cfg!(debug_assertions) {
        return;
    }
    let jobs = JobSystem::new(2);
    let mut ex = Vec::new();
    for (id, lo, s, blasts) in [
        (FixtureId::WTg, [30, 0, 30], [4u32, 8, 4], 120),
        // The extent corner (walls on two sides, rings clipped) and another interior box.
        (FixtureId::WTg, [0, 0, 0], [3, 8, 3], 60),
        (FixtureId::WTg, [52, 0, 12], [4, 8, 4], 60),
        (FixtureId::WRubM1, [43, 0, 43], [4, 8, 4], 120),
        (FixtureId::WCity, [4, 0, 4], [6, 8, 6], 120),
        (FixtureId::WTgL, [126, 0, 126], [3, 16, 3], 80),
    ] {
        let f = Fixture::canonical(id);
        let e = Extent::from_chunks(IVec3::new(lo[0], lo[1], lo[2]), s).unwrap();
        let w = f.build_region(e, &jobs).unwrap();
        ex.push(review(&format!("{id:?}@{lo:?}+{s:?}"), w, Some(f), blasts, crate::budget::xxh));
    }
    assert_exercised("fixture sub-boxes", &ex);
}
