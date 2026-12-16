//! ADR 0027 budget counters (`budget.json`, selected with `--only budget`): the counters of the
//! ADR 0027 brief §3 over the ADR 0020 structures, one record per world. Counters only
//! (ADR 0004 evidence class (a)); nothing here is a timing.
//!
//! **Predicates** (per non-empty LOD-0 brick b; [`PREDICATES`]):
//!
//! * **N1a**: b holds no Table A surface voxel (an occupied voxel with an empty 6-neighbour; a
//!   neighbour outside the extent counts as empty, as in B-REP-1). Such a brick is full and the
//!   six 64-voxel layers next to it are inside the extent and occupied (brief §2.1, proved; the
//!   record counts the violations, `n1a_not_full_bricks`, which must be 0).
//! * **N1b** (report 05's wording): b is full and each of its six face-neighbour bricks is inside
//!   the extent and full (a brick of a Uniform chunk is full; one of an Empty chunk is not; a Node
//!   brick by its `full_brick_mask` bit or an inline uniform `brick_ref`). N1b ⊆ N1a (counted:
//!   `n1b_not_in_n1a_bricks`, must be 0).
//! * **N1a, outside solid** (context only): N1a with the surface variant in which a neighbour
//!   outside the extent counts as occupied (the fixtures' walls are not real surfaces).
//!
//! **Byte accountings** of a Node with P non-empty bricks, payload lengths `len` (ADR 0020 §3)
//! and `pad16(x) = 16·⌈x/16⌉`; every chunk adds its 8 B entry (accounting R of B-REP-1):
//!
//! * R: `L = 144 + pad16(8P) + Σ_payload pad16(len)`; checked against every serialised blob.
//! * Marker A (bit 30 of an inline `brick_ref`, 0 B): deferred bricks keep `brick_ref` and
//!   `brick_id` and lose their payload: `L^A = 144 + pad16(8P) + Σ_{payload ∖ D} pad16(len)`.
//! * Marker B (a 64 B deferred mask): deferred bricks leave both arrays:
//!   `L^B = 144 + 64·[D ≠ ∅] + pad16(8(P − |D|)) + Σ_{payload ∖ D} pad16(len)`.
//! * Exposed-only ids, I2 (a 64 B exposed mask, ids only for the bricks E with a surface voxel):
//!   `L^I = 144 + 64 + pad16(4P + 4|E|) + Σ_payload pad16(len)`.
//! * Layout candidates through B-FMT-1's padding rules (`fmt::node_layout`): `occ_aligned_8`
//!   (+4 B) and the cell mask (+8 B) on every payload brick (B-0009 Table 6's pools) and on
//!   partial bricks only, and `exposed_only_compaction`; each also after N1a with marker A.
//!   Uniform and Empty chunks hold no blob (8 B each in every accounting).
//!
//! **Rows**: the whole world; ring 0 of `ClipmapRings` per PROVISIONAL tier preset and view eye
//! (B-0009 Table 3's 12 rows); ADR 0020 §12's default simulation window around the extent's
//! centre and each eye (context). Predicates are properties of the world, never clipped to a row.
//!
//! **Other parts**: exact dedup ([`crate::budget_dedup`]), the walks of B-FMT-1's 960 × 544
//! primary and sun rays that read a deferred brick ([`ray_reads`], expected 0), a deterministic
//! regeneration sample of deferred bricks against `Fixture::chunk` ([`lossless_sample`]), and
//! the DS5 storm's exposure and regeneration per blast ([`crate::budget_storm`]).

#![allow(clippy::needless_range_loop)] // index loops over parallel per-predicate arrays

use crate::budget_dedup::{self, DEDUP_CONFIGS, Dedup};
use crate::budget_storm::{self, StormOpts};
use crate::fmt::{Access, Grid, Inner, Recorder, exposed_len, walk_b};
use crate::record::ratio;
use crate::surface;
use crate::views::{sun_dir, sun_origin};
use vx_bench::json::{Json, ObjBuilder};
use vx_core::IVec3;
use vx_fixtures::Fixture;
use vx_fixtures::generate::GenChunk;
use vx_jobs::{Chunking, JobSystem};
use vx_lod::SimWindow;
use vx_lod::presets::PROVISIONAL_TIER_PRESETS;
use vx_lod::rings::{ChunkBox, ClipmapRings, view_chunk};
use vx_raycast::{Mode, PinholeCamera, Ray, Tracer};
use vx_voxel::n2::{n2, n2_inv};
use vx_voxel::node::BRICK_REF_UNIFORM;
use vx_voxel::{ChunkKey, EncodedBrick, EntryValue, MaterialId, VoxelGridView, VoxelWorld};

/// The deferral predicates, in mask order.
pub const PREDICATES: [&str; 3] = ["n1a", "n1b", "n1a_outside_solid"];

/// No slot (a chunk without masks).
pub const NO_SLOT: u32 = u32::MAX;

/// `16·⌈x/16⌉`.
#[inline]
pub const fn pad16(x: u64) -> u64 {
    (x + 15) & !15
}

/// Bit `i` of a 512-bit mask.
#[inline]
pub fn bit(m: &[u64; 8], i: usize) -> bool {
    (m[i >> 6] >> (i & 63)) & 1 == 1
}

/// Sets bit `i`.
#[inline]
pub fn set(m: &mut [u64; 8], i: usize) {
    m[i >> 6] |= 1u64 << (i & 63);
}

/// Clears bit `i`.
#[inline]
pub fn clear(m: &mut [u64; 8], i: usize) {
    m[i >> 6] &= !(1u64 << (i & 63));
}

/// Set bits of a 512-bit mask.
#[inline]
pub fn popcount(m: &[u64; 8]) -> u64 {
    m.iter().map(|w| w.count_ones() as u64).sum()
}

/// The N2 index of the `rank`-th set bit of `m` (panics if there are fewer set bits).
pub fn select(m: &[u64; 8], mut rank: usize) -> usize {
    for (w, &word) in m.iter().enumerate() {
        let c = word.count_ones() as usize;
        if rank < c {
            let mut x = word;
            for _ in 0..rank {
                x &= x - 1;
            }
            return 64 * w + x.trailing_zeros() as usize;
        }
        rank -= c;
    }
    panic!("select: rank beyond the set bits")
}

/// Report 01 Table A's distinct-material buckets (as `rep::Counts::buckets`).
pub const BUCKETS: [&str; 7] = ["1", "2", "3-4", "5-8", "9-16", "17-255", "256+"];

/// The bucket of `k` distinct materials.
pub fn bucket(k: u32) -> usize {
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

/// Distinct non-empty materials of a payload brick.
fn distinct_materials(p: &vx_voxel::BrickPayload<'_>) -> u32 {
    if p.is_raw() {
        let mut m: Vec<MaterialId> = p.to_materials().iter().copied().filter(|&m| m != 0).collect();
        m.sort_unstable();
        m.dedup();
        m.len() as u32
    } else {
        p.palette_len() as u32
    }
}

/// Planted faults of the classification (tests only set them; production uses the default).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fault {
    /// N1a judged with the outside-solid surface (walls not exposed).
    pub a_outside_solid: bool,
    /// N1b treats every neighbour in another chunk as full.
    pub b_cross_chunk_full: bool,
    /// N1b treats a neighbour outside the extent as full.
    pub b_outside_full: bool,
    /// N1b does not require the brick itself to be full.
    pub b_ignores_own_fullness: bool,
}

/// Deferral masks of one non-empty chunk (N2 brick order).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Masks {
    /// Non-empty bricks.
    pub nonempty: [u64; 8],
    /// Full bricks (all 512 voxels occupied: `full = 1` payloads, inline uniform bricks, the
    /// bricks of a Uniform chunk).
    pub full: [u64; 8],
    /// Deferred bricks per predicate ([`PREDICATES`] order).
    pub def: [[u64; 8]; 3],
}

/// The classification of one non-empty chunk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Class {
    /// Masks.
    pub masks: Masks,
    /// Table A surface voxels per brick (N2 order).
    pub sigma: [u16; 512],
    /// Table A surface voxels of the chunk.
    pub surface: u64,
    /// Surface voxels with outside = solid.
    pub surface_solid: u64,
}

/// Full bricks of a chunk (`None` outside the extent): an Empty chunk has none, a Uniform (or
/// not resident) chunk all, a Node its `full_brick_mask` plus its inline uniform bricks.
pub fn full_mask<V: VoxelGridView + ?Sized>(view: &V, key: ChunkKey) -> Option<[u64; 8]> {
    Some(match view.entry(key)?.value() {
        EntryValue::Empty(_) => [0; 8],
        EntryValue::Uniform { .. } | EntryValue::NotResident => [!0; 8],
        EntryValue::Node { node_ref } => {
            let n = view.node(node_ref);
            let mut f = n.masks.full;
            let mut rank = 0;
            for bi in 0..512 {
                if n.masks.is_nonempty(bi) {
                    if n.brick_ref[rank] & BRICK_REF_UNIFORM != 0 {
                        set(&mut f, bi);
                    }
                    rank += 1;
                }
            }
            f
        }
    })
}

/// Face directions (−x, +x, −y, +y, −z, +z).
pub const DIRS: [[i32; 3]; 6] = [[-1, 0, 0], [1, 0, 0], [0, -1, 0], [0, 1, 0], [0, 0, -1], [0, 0, 1]];

/// Classifies one chunk (`None` for Empty chunks and outside the extent).
pub fn classify<V: VoxelGridView + ?Sized>(view: &V, key: ChunkKey) -> Option<Class> {
    classify_with(view, key, Fault::default())
}

/// [`classify`] with planted faults (tests).
pub fn classify_with<V: VoxelGridView + ?Sized>(view: &V, key: ChunkKey, fault: Fault) -> Option<Class> {
    let rows = surface::chunk_rows(view, key)?;
    let s0 = surface::surface_rows(&rows, &surface::neighbour_planes(view, key, false));
    let e = view.extent();
    let (lo, hi) = (e.min_chunk(), e.max_voxel());
    let boundary = key.x == lo.x
        || key.y == lo.y
        || key.z == lo.z
        || (key.x + 1) * 64 - 1 == hi.x
        || (key.y + 1) * 64 - 1 == hi.y
        || (key.z + 1) * 64 - 1 == hi.z;
    let sigma = surface::per_brick(&s0);
    let sigma_solid = if boundary {
        surface::per_brick(&surface::surface_rows(&rows, &surface::neighbour_planes(view, key, true)))
    } else {
        sigma
    };
    let nonempty = match view.entry(key)?.value() {
        EntryValue::Node { node_ref } => view.node(node_ref).masks.nonempty,
        _ => [!0; 8],
    };
    let full = full_mask(view, key)?;
    let nfull: [Option<[u64; 8]>; 6] =
        DIRS.map(|d| full_mask(view, ChunkKey::lod0(key.x + d[0], key.y + d[1], key.z + d[2])));
    let mut m = Masks { nonempty, full, def: [[0; 8]; 3] };
    for bi in 0..512 {
        if !bit(&nonempty, bi) {
            continue;
        }
        let sa = if fault.a_outside_solid { sigma_solid[bi] } else { sigma[bi] };
        if sa == 0 {
            set(&mut m.def[0], bi);
        }
        if sigma_solid[bi] == 0 {
            set(&mut m.def[2], bi);
        }
        if bit(&full, bi) || fault.b_ignores_own_fullness {
            let [bx, by, bz] = n2_inv(bi).map(|c| c as i32);
            let ok = DIRS.iter().enumerate().all(|(k, d)| {
                let nb = [bx + d[0], by + d[1], bz + d[2]];
                if nb.iter().all(|&c| (0..8).contains(&c)) {
                    bit(&full, n2(nb[0] as usize, nb[1] as usize, nb[2] as usize))
                } else if fault.b_cross_chunk_full {
                    true
                } else {
                    let l = nb.map(|c| c.rem_euclid(8) as usize);
                    match nfull[k] {
                        None => fault.b_outside_full,
                        Some(f) => bit(&f, n2(l[0], l[1], l[2])),
                    }
                }
            });
            if ok {
                set(&mut m.def[1], bi);
            }
        }
    }
    let sum = |s: &[u16; 512]| s.iter().map(|&c| c as u64).sum::<u64>();
    Some(Class { masks: m, sigma, surface: sum(&sigma), surface_solid: sum(&sigma_solid) })
}

/// Deferred-brick counters of one predicate over a chunk set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Def {
    /// Deferred bricks.
    pub bricks: u64,
    /// Of which inline uniform (or Uniform-chunk) bricks.
    pub inline: u64,
    /// Of which payload bricks.
    pub payload: u64,
    /// Σ pad16(len) of the deferred payloads.
    pub payload_pad: u64,
    /// Σ len of the deferred payloads.
    pub payload_len: u64,
    /// R with marker A (8 B per entry + L^A).
    pub bytes_ra: u64,
    /// R with marker B (8 B per entry + L^B).
    pub bytes_rb: u64,
    /// Deferred bricks by distinct materials ([`BUCKETS`]).
    pub hist: [u64; 7],
}

impl Def {
    fn add(&mut self, o: &Def) {
        self.bricks += o.bricks;
        self.inline += o.inline;
        self.payload += o.payload;
        self.payload_pad += o.payload_pad;
        self.payload_len += o.payload_len;
        self.bytes_ra += o.bytes_ra;
        self.bytes_rb += o.bytes_rb;
        for k in 0..7 {
            self.hist[k] += o.hist[k];
        }
    }
}

/// The layout variants (pool bytes, accounting R style: 8 B per entry + modelled blob).
pub const LAYOUTS: [&str; 10] = [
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

/// Static counters of a chunk set.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stat {
    /// Chunks.
    pub chunks: u64,
    /// Node chunks.
    pub chunks_node: u64,
    /// Uniform chunks.
    pub chunks_uniform: u64,
    /// Non-empty bricks (512 per Uniform chunk).
    pub nonempty: u64,
    /// Inline uniform bricks of Nodes.
    pub inline_uniform: u64,
    /// Payload bricks with `full = 1`.
    pub payload_full: u64,
    /// Payload bricks with `full = 0`.
    pub payload_partial: u64,
    /// Table A surface voxels.
    pub surface: u64,
    /// Surface voxels, outside = solid.
    pub surface_solid: u64,
    /// Occupied voxels.
    pub occupied: u64,
    /// Accounting R.
    pub bytes_r: u64,
    /// Nodes whose modelled L differs from the serialised blob (must be 0).
    pub layout_mismatch_nodes: u64,
    /// Bricks with a surface voxel (E).
    pub exposed: u64,
    /// R with exposed-only ids (I2).
    pub bytes_ri: u64,
    /// Per predicate.
    pub def: [Def; 3],
    /// N1a bricks not in N1b.
    pub a_not_b: u64,
    /// N1a bricks that are not full (must be 0).
    pub a_not_full: u64,
    /// N1b bricks not in N1a (must be 0).
    pub b_not_a: u64,
    /// Pool bytes per [`LAYOUTS`] entry.
    pub layout: [u64; 10],
}

impl Stat {
    /// Adds another chunk set's counters.
    pub fn add(&mut self, o: &Stat) {
        self.chunks += o.chunks;
        self.chunks_node += o.chunks_node;
        self.chunks_uniform += o.chunks_uniform;
        self.nonempty += o.nonempty;
        self.inline_uniform += o.inline_uniform;
        self.payload_full += o.payload_full;
        self.payload_partial += o.payload_partial;
        self.surface += o.surface;
        self.surface_solid += o.surface_solid;
        self.occupied += o.occupied;
        self.bytes_r += o.bytes_r;
        self.layout_mismatch_nodes += o.layout_mismatch_nodes;
        self.exposed += o.exposed;
        self.bytes_ri += o.bytes_ri;
        for k in 0..3 {
            self.def[k].add(&o.def[k]);
        }
        self.a_not_b += o.a_not_b;
        self.a_not_full += o.a_not_full;
        self.b_not_a += o.b_not_a;
        for k in 0..10 {
            self.layout[k] += o.layout[k];
        }
    }

    /// Payload bricks.
    pub fn payload(&self) -> u64 {
        self.payload_full + self.payload_partial
    }
}

/// The static counters of one chunk (`class` is its classification, `None` for Empty chunks).
pub fn chunk_stat(view: &VoxelWorld, key: ChunkKey, class: Option<&Class>) -> Stat {
    let mut s = Stat { chunks: 1, bytes_r: 8, bytes_ri: 8, layout: [8; 10], ..Default::default() };
    for d in s.def.iter_mut() {
        d.bytes_ra = 8;
        d.bytes_rb = 8;
    }
    let Some(c) = class else { return s };
    let m = &c.masks;
    s.surface = c.surface;
    s.surface_solid = c.surface_solid;
    for bi in 0..512 {
        if bit(&m.nonempty, bi) && c.sigma[bi] > 0 {
            s.exposed += 1;
        }
    }
    let a_mask = m.def[0];
    for bi in 0..512 {
        if !bit(&m.nonempty, bi) {
            continue;
        }
        let (a, b) = (bit(&m.def[0], bi), bit(&m.def[1], bi));
        s.a_not_b += u64::from(a && !b);
        s.a_not_full += u64::from(a && !bit(&m.full, bi));
        s.b_not_a += u64::from(b && !a);
    }
    let node_ref = match view.entry(key).expect("inside").value() {
        EntryValue::Node { node_ref } => node_ref,
        _ => {
            // A Uniform chunk: 512 full single-material bricks, no blob.
            s.chunks_uniform = 1;
            s.nonempty = 512;
            s.occupied = 512 * 512;
            for (k, d) in s.def.iter_mut().enumerate() {
                d.bricks = popcount(&m.def[k]);
                d.inline = d.bricks;
                d.hist[0] = d.bricks;
            }
            return s;
        }
    };
    s.chunks_node = 1;
    let node = view.node(node_ref);
    let p = node.brick_ref.len() as u64;
    s.nonempty = p;
    let head = 144 + pad16(8 * p);
    let mut l = head;
    let mut la = [head; 3];
    let mut lb_pay = [0u64; 3];
    let mut ndef = [0u64; 3];
    let mut lay = [head; 10];
    let mut rank = 0;
    for bi in 0..512 {
        if !bit(&m.nonempty, bi) {
            continue;
        }
        let br = node.brick_ref[rank];
        rank += 1;
        let dk: [bool; 3] = std::array::from_fn(|k| bit(&m.def[k], bi));
        for k in 0..3 {
            if dk[k] {
                ndef[k] += 1;
                s.def[k].bricks += 1;
            }
        }
        if br & BRICK_REF_UNIFORM != 0 {
            s.inline_uniform += 1;
            s.occupied += 512;
            for k in 0..3 {
                if dk[k] {
                    s.def[k].inline += 1;
                    s.def[k].hist[0] += 1;
                }
            }
            continue;
        }
        let pl = view.payload(node_ref, br);
        let len = pl.bytes().len() as u64;
        let full = pl.is_full();
        if full {
            s.payload_full += 1;
            s.occupied += 512;
        } else {
            s.payload_partial += 1;
            s.occupied += pl.count() as u64;
        }
        l += pad16(len);
        let ex = exposed_len(&pl, c.sigma[bi] as u64).unwrap_or(len);
        let v = [
            pad16(len + 4),
            pad16(len + 8),
            pad16(len + if full { 0 } else { 4 }),
            pad16(len + if full { 0 } else { 8 }),
            pad16(ex),
        ];
        for j in 0..5 {
            lay[j] += v[j];
            if !bit(&a_mask, bi) {
                lay[5 + j] += v[j];
            }
        }
        let dm = (dk.iter().any(|&x| x)).then(|| bucket(distinct_materials(&pl)));
        for k in 0..3 {
            if dk[k] {
                let d = &mut s.def[k];
                d.payload += 1;
                d.payload_pad += pad16(len);
                d.payload_len += len;
                d.hist[dm.expect("deferred")] += 1;
            } else {
                la[k] += pad16(len);
                lb_pay[k] += pad16(len);
            }
        }
    }
    s.bytes_r = 8 + l;
    s.layout_mismatch_nodes = u64::from(Some(l) != view.chunk_node(key).map(|n| n.blob().len() as u64));
    s.bytes_ri = 8 + 144 + 64 + pad16(4 * p + 4 * s.exposed) + (l - head);
    for k in 0..3 {
        s.def[k].bytes_ra = 8 + la[k];
        let lb = 144 + if ndef[k] > 0 { 64 } else { 0 } + pad16(8 * (p - ndef[k])) + lb_pay[k];
        s.def[k].bytes_rb = 8 + lb;
    }
    for j in 0..10 {
        s.layout[j] = 8 + lay[j];
    }
    s
}

/// One row: a chunk set with its description.
#[derive(Clone, Debug)]
pub struct RowSpec {
    /// `whole`, `render_lod0_ring` or `simulation_window`.
    pub kind: &'static str,
    /// Tier preset of a ring row.
    pub tier: Option<&'static str>,
    /// Focus name (`world`, `eye_<view>`, `extent_centre`).
    pub focus: String,
    /// Extra description (ring radius, eye voxel, ...).
    pub meta: Json,
}

/// The rows of a world: (specs, per-chunk row bits, voxel columns per row). Ring rows as
/// `rep::lod0_windows_json`, simulation-window rows around the extent centre and each eye.
pub fn rows(w: &VoxelWorld, eyes: &[(String, IVec3)]) -> (Vec<RowSpec>, Vec<u32>, Vec<u64>) {
    let e = w.extent();
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let ext = ChunkBox::new(view_chunk(lo, 0), view_chunk(hi, 0));
    let mut specs = vec![RowSpec { kind: "whole", tier: None, focus: "world".into(), meta: Json::Null }];
    let mut tests: Vec<Box<dyn Fn(IVec3) -> bool>> = vec![Box::new(|_| true)];
    for preset in PROVISIONAL_TIER_PRESETS.iter() {
        for (name, eye) in eyes {
            let rings = ClipmapRings::new(&preset.policy, 1, *eye).expect("a PROVISIONAL preset validates");
            let ring = rings.ring(0);
            specs.push(RowSpec {
                kind: "render_lod0_ring",
                tier: Some(preset.name),
                focus: name.clone(),
                meta: ObjBuilder::new()
                    .put("eye_voxel", Json::Arr([eye.x, eye.y, eye.z].map(|v| Json::i64(v as i64)).to_vec()))
                    .put("ring_radius_chunks", Json::u64(rings.radius() as u64))
                    .put("ring_chunks", Json::u64(ring.count()))
                    .put("ring_inside_extent", Json::Bool(ext.contains_box(&ring)))
                    .build(),
            });
            tests.push(Box::new(move |c| ring.contains(c)));
        }
    }
    let win = SimWindow::DEFAULT;
    let mut foci = vec![("extent_centre".to_string(), IVec3::new((lo.x + hi.x) / 2, 0, (lo.z + hi.z) / 2))];
    foci.extend(
        eyes.iter().map(|(n, p)| (n.clone(), IVec3::new(p.x.clamp(lo.x, hi.x), 0, p.z.clamp(lo.z, hi.z)))),
    );
    for (name, f) in foci {
        specs.push(RowSpec {
            kind: "simulation_window",
            tier: None,
            focus: name,
            meta: ObjBuilder::new()
                .put("focus_xz", Json::Arr(vec![Json::i64(f.x as i64), Json::i64(f.z as i64)]))
                .put("half_width_vox", Json::u64(win.half_width_vox as u64))
                .build(),
        });
        tests.push(Box::new(move |c| win.chunk_intersects(f, c)));
    }
    assert!(specs.len() <= 32, "row bits are a u32");
    let s = e.size_chunks();
    let m = e.min_chunk();
    let mut member = vec![0u32; e.chunk_count()];
    let mut cols = vec![vec![false; (s[0] * s[2]) as usize]; specs.len()];
    for (ci, bits) in member.iter_mut().enumerate() {
        let k = e.chunk_at(ci);
        let c = IVec3::new(k.x, k.y, k.z);
        let col = ((k.x - m.x) + s[0] as i32 * (k.z - m.z)) as usize;
        for (r, t) in tests.iter().enumerate() {
            if t(c) {
                *bits |= 1 << r;
                cols[r][col] = true;
            }
        }
    }
    let columns = cols.iter().map(|c| 4096 * c.iter().filter(|&&x| x).count() as u64).collect();
    (specs, member, columns)
}

/// Results of the static pass.
pub struct Static {
    /// Counters per row.
    pub rows: Vec<Stat>,
    /// Slot of each chunk in `masks` ([`NO_SLOT`] for Empty chunks).
    pub slot: Vec<u32>,
    /// Masks of the non-empty chunks.
    pub masks: Vec<Masks>,
}

/// Chunks per parallel batch (bounds the per-chunk results held at once).
const BATCH: usize = 8192;

/// Classifies every chunk and sums the counters per row.
pub fn static_pass(view: &VoxelWorld, jobs: &JobSystem, member: &[u32], nrows: usize) -> Static {
    let e = view.extent();
    let n = e.chunk_count();
    let mut out = Static { rows: vec![Stat::default(); nrows], slot: vec![NO_SLOT; n], masks: Vec::new() };
    let mut start = 0;
    while start < n {
        let len = BATCH.min(n - start);
        let part = jobs.map_indices(len, Chunking::Len(16), |j| {
            let key = e.chunk_at(start + j);
            let class = classify(view, key);
            (chunk_stat(view, key, class.as_ref()), class.map(|c| c.masks))
        });
        for (j, (st, m)) in part.into_iter().enumerate() {
            let ci = start + j;
            let mut bits = member[ci];
            while bits != 0 {
                let r = bits.trailing_zeros() as usize;
                bits &= bits - 1;
                out.rows[r].add(&st);
            }
            if let Some(m) = m {
                out.slot[ci] = out.masks.len() as u32;
                out.masks.push(m);
            }
        }
        start += len;
    }
    out
}

/// Walks that read a deferred brick (brief §3.5: expected 0).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RayReads {
    /// Primary walks.
    pub primary: u64,
    /// Sun walks.
    pub sun: u64,
    /// Walks (primary and sun) that read a deferred brick's `brick_ref`, per predicate.
    pub reads_ref: [u64; 3],
    /// Walks that read a deferred brick's payload (header, cell mask or `occ`), per predicate.
    pub reads_payload: [u64; 3],
    /// Up to 8 walks that read an N1a or N1b deferred brick (the checked predicates; the
    /// outside-solid variant defers the extent's walls, which cameras see): view, pixel, ray,
    /// chunk index, rank.
    pub examples: Vec<String>,
}

struct DeferRec<'a> {
    slot: &'a [u32],
    masks: &'a [Masks],
    refs: [bool; 3],
    pays: [bool; 3],
    first: Option<(usize, usize)>,
}

impl Recorder for DeferRec<'_> {
    fn read(&mut self, a: Access) {
        let (ci, rank, payload) = match a {
            Access::BrickRef { ci, rank } => (ci, rank, false),
            Access::Header { ci, rank, .. }
            | Access::CellMask { ci, rank, .. }
            | Access::Occ { ci, rank, .. } => (ci, rank, true),
            Access::Entry { .. } | Access::NodeWord { .. } => return,
        };
        let s = self.slot[ci];
        if s == NO_SLOT {
            return;
        }
        let m = &self.masks[s as usize];
        let bi = select(&m.nonempty, rank);
        for k in 0..3 {
            if bit(&m.def[k], bi) {
                if payload {
                    self.pays[k] = true;
                } else {
                    self.refs[k] = true;
                }
                if k < 2 {
                    self.first.get_or_insert((ci, rank));
                }
            }
        }
    }
}

/// Casts every camera's primary rays and, for each hit, its sun ray (B-FMT-1's rays) with mode B's
/// walk (`fmt::walk_b`) and counts the walks that read a deferred brick.
pub fn ray_reads<V: VoxelGridView + Sync + ?Sized>(
    view: &V,
    jobs: &JobSystem,
    slot: &[u32],
    masks: &[Masks],
    cams: &[(String, PinholeCamera)],
) -> RayReads {
    let tracer = Tracer::with_modes(view, &[Mode::B]);
    let grid = Grid::of(view);
    let bounds = *tracer.bounds();
    let sun = sun_dir();
    let mut out = RayReads::default();
    for (name, cam) in cams {
        let rays = cam.rays();
        let w = cam.width as usize;
        let parts = jobs.map_indices(rays.len().div_ceil(4096), Chunking::Len(1), |b| {
            let mut o = RayReads::default();
            let mut rec = DeferRec { slot, masks, refs: [false; 3], pays: [false; 3], first: None };
            let mut walk = |p: &vx_raycast::PreparedRay, o: &mut RayReads, pix: usize, is_sun: bool| {
                rec.refs = [false; 3];
                rec.pays = [false; 3];
                rec.first = None;
                let t = walk_b(view, &grid, p, &bounds, Inner::Blocks, &mut rec);
                for k in 0..3 {
                    o.reads_ref[k] += u64::from(rec.refs[k]);
                    o.reads_payload[k] += u64::from(rec.pays[k]);
                }
                if let Some((ci, rank)) = rec.first
                    && o.examples.len() < 8
                {
                    o.examples.push(format!(
                        "{name} pixel ({}, {}) {} ray: chunk index {ci}, rank {rank}",
                        pix % w,
                        pix / w,
                        if is_sun { "sun" } else { "primary" }
                    ));
                }
                t
            };
            for i in b * 4096..((b + 1) * 4096).min(rays.len()) {
                let Ok(p) = tracer.prepare(&rays[i], f32::INFINITY) else { continue };
                o.primary += 1;
                let t = walk(&p, &mut o, i, false);
                let Some(hit) = t.hit else { continue };
                let Ok(sp) =
                    tracer.prepare(&Ray::from_point(sun_origin(&rays[i], hit.t), sun), f32::INFINITY)
                else {
                    continue;
                };
                o.sun += 1;
                walk(&sp, &mut o, i, true);
            }
            o
        });
        for p in parts {
            out.primary += p.primary;
            out.sun += p.sun;
            for k in 0..3 {
                out.reads_ref[k] += p.reads_ref[k];
                out.reads_payload[k] += p.reads_payload[k];
            }
            for x in p.examples {
                if out.examples.len() < 8 {
                    out.examples.push(x);
                }
            }
        }
    }
    out
}

/// Stored content of a brick (inline material or payload bytes); `None` if empty.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stored {
    /// An inline uniform brick or a brick of a Uniform chunk.
    Inline(MaterialId),
    /// A payload.
    Payload(Vec<u8>),
}

/// The stored content of brick `bi` of chunk `key` (`None` if the brick is empty).
pub fn stored<V: VoxelGridView + ?Sized>(view: &V, key: ChunkKey, bi: usize) -> Option<Stored> {
    match view.entry(key)?.value() {
        EntryValue::Uniform { material, .. } => Some(Stored::Inline(material)),
        EntryValue::Node { node_ref } => {
            let n = view.node(node_ref);
            if !n.masks.is_nonempty(bi) {
                return None;
            }
            let br = n.brick_ref[n.masks.rank(bi)];
            Some(if br & BRICK_REF_UNIFORM != 0 {
                Stored::Inline((br & 0xFFFF) as MaterialId)
            } else {
                Stored::Payload(view.payload(node_ref, br).bytes().to_vec())
            })
        }
        _ => None,
    }
}

/// Whether `s` equals brick `bi` of a generated chunk (byte for byte).
pub fn matches_generated(s: &Stored, g: &GenChunk, bi: usize) -> bool {
    let want = g.bricks.binary_search_by_key(&(bi as u16), |b| b.0).ok().map(|i| &g.bricks[i].1);
    match (s, want) {
        (Stored::Inline(m), Some(EncodedBrick::Uniform(g))) => m == g,
        (Stored::Payload(b), Some(EncodedBrick::Payload(g))) => b == g,
        _ => false,
    }
}

/// Regeneration sample: every `stride`-th chunk (by extent chunk index) with an N1a brick is
/// regenerated with `Fixture::chunk` and each of its N1a bricks compared byte for byte with the
/// store: (chunks, bricks compared, mismatches).
pub fn lossless_sample<V: VoxelGridView + ?Sized>(
    view: &V,
    jobs: &JobSystem,
    slot: &[u32],
    masks: &[Masks],
    fixture: &Fixture,
    stride: usize,
) -> (u64, u64, u64) {
    let e = view.extent();
    let keys: Vec<(usize, ChunkKey)> = (0..e.chunk_count())
        .step_by(stride.max(1))
        .filter(|&ci| slot[ci] != NO_SLOT && popcount(&masks[slot[ci] as usize].def[0]) > 0)
        .map(|ci| (ci, e.chunk_at(ci)))
        .collect();
    let (mut bricks, mut bad) = (0u64, 0u64);
    for part in keys.chunks(256) {
        let ks: Vec<ChunkKey> = part.iter().map(|x| x.1).collect();
        let gens = fixture.chunks(&ks, jobs);
        for ((ci, key), g) in part.iter().zip(&gens) {
            let m = &masks[slot[*ci] as usize];
            for bi in 0..512 {
                if bit(&m.def[0], bi) {
                    bricks += 1;
                    let s = stored(view, *key, bi).expect("a deferred brick is non-empty");
                    bad += u64::from(!matches_generated(&s, g, bi));
                }
            }
        }
    }
    (keys.len() as u64, bricks, bad)
}

/// Options of the budget measurement.
pub struct Opts {
    /// DS5 seed.
    pub ds5_seed: u64,
    /// DS5 blasts.
    pub ds5_blasts: u64,
    /// The storm's first tick (B-0008: 2,000,000).
    pub ds5_tick0: u64,
    /// The region check runs after every this many blasts and at the end.
    pub check_every: u64,
    /// B-ID-1's cameras (its blasts are replayed before the storm).
    pub id_cams: Vec<PinholeCamera>,
    /// B-ID-1's first tick (1,000,000).
    pub id_tick0: u64,
    /// B-FMT-1's cameras (rays reading deferred bricks).
    pub ray_cams: Vec<(String, PinholeCamera)>,
    /// The fixture, for the regeneration checks (`None` for synthetic worlds).
    pub fixture: Option<Fixture>,
    /// Stride of the regeneration sample at build.
    pub lossless_stride: usize,
    /// Dedup hash (only partitions and sorts).
    pub hash: fn(&[u8]) -> u64,
    /// Prefix of the progress lines on stderr (`m1_stage_c: <world>: budget`).
    pub log: String,
}

/// The default dedup hash: XXH64, seed 0.
pub fn xxh(b: &[u8]) -> u64 {
    vx_core::hash::xxh64(b, 0)
}

fn def_json(d: &Def, st: &Stat, columns: u64) -> Json {
    let mut h = ObjBuilder::new();
    for (k, name) in BUCKETS.iter().enumerate() {
        h.push(name, Json::u64(d.hist[k]));
    }
    let (s, c, b) = (st.surface as f64, columns as f64, st.nonempty as f64);
    ObjBuilder::new()
        .put("deferred_bricks", Json::u64(d.bricks))
        .put("deferred_inline_bricks", Json::u64(d.inline))
        .put("deferred_payload_bricks", Json::u64(d.payload))
        .put("deferred_payload_bytes_pad16", Json::u64(d.payload_pad))
        .put("deferred_payload_bytes_len", Json::u64(d.payload_len))
        .put("deferred_voxels", Json::u64(512 * d.bricks))
        .put("deferred_distinct_materials", h.build())
        .put("bytes_r_marker_a", Json::u64(d.bytes_ra))
        .put("marker_a_bytes_per_surface_voxel", ratio(d.bytes_ra as f64, s))
        .put("marker_a_bytes_per_column", ratio(d.bytes_ra as f64, c))
        .put("marker_a_bytes_per_nonempty_brick", ratio(d.bytes_ra as f64, b))
        .put("bytes_r_marker_b", Json::u64(d.bytes_rb))
        .put("marker_b_bytes_per_surface_voxel", ratio(d.bytes_rb as f64, s))
        .put("marker_b_bytes_per_column", ratio(d.bytes_rb as f64, c))
        .put("marker_b_bytes_per_nonempty_brick", ratio(d.bytes_rb as f64, b))
        .build()
}

fn dedup_json(d: &Dedup, r: usize, st: &Stat) -> Json {
    let row = &d.rows[r];
    let mut o = ObjBuilder::new();
    for (c, name) in DEDUP_CONFIGS.iter().enumerate() {
        let saved = row.bytes_all[c] - row.bytes_unique[c];
        let base = if c == 0 { st.bytes_r } else { st.def[c - 1].bytes_ra };
        o.push(
            name,
            ObjBuilder::new()
                .put("payload_bricks", Json::u64(row.bricks[c]))
                .put("unique_payloads", Json::u64(row.unique[c]))
                .put("duplicate_bricks", Json::u64(row.bricks[c] - row.unique[c]))
                .put("payload_bytes_pad16", Json::u64(row.bytes_all[c]))
                .put("unique_payload_bytes_pad16", Json::u64(row.bytes_unique[c]))
                .put("bytes_saved", Json::u64(saved))
                .put("ratio_bricks_per_unique", ratio(row.bricks[c] as f64, row.unique[c] as f64))
                .put("bytes_r_base", Json::u64(base))
                .put("bytes_r_base_minus_saved", Json::u64(base - saved))
                .build(),
        );
    }
    o.build()
}

fn row_json(spec: &RowSpec, st: &Stat, columns: u64, dedup: &Dedup, r: usize) -> Json {
    let (s, c, b) = (st.surface as f64, columns as f64, st.nonempty as f64);
    let mut preds = ObjBuilder::new();
    for (k, name) in PREDICATES.iter().enumerate() {
        preds.push(name, def_json(&st.def[k], st, columns));
    }
    let mut lay = ObjBuilder::new();
    for (k, name) in LAYOUTS.iter().enumerate() {
        lay.push(name, Json::u64(st.layout[k]));
    }
    let u = st.nonempty - st.exposed;
    ObjBuilder::new()
        .put("kind", Json::str(spec.kind))
        .put("tier_preset", spec.tier.map_or(Json::Null, Json::str))
        .put("focus", Json::str(spec.focus.clone()))
        .put("meta", spec.meta.clone())
        .put("columns", Json::u64(columns))
        .put("chunks", Json::u64(st.chunks))
        .put("node_chunks", Json::u64(st.chunks_node))
        .put("uniform_chunks", Json::u64(st.chunks_uniform))
        .put("nonempty_bricks", Json::u64(st.nonempty))
        .put("inline_uniform_bricks", Json::u64(st.inline_uniform))
        .put("payload_bricks_full", Json::u64(st.payload_full))
        .put("payload_bricks_partial", Json::u64(st.payload_partial))
        .put("surface_voxels", Json::u64(st.surface))
        .put("surface_voxels_outside_solid", Json::u64(st.surface_solid))
        .put("occupied_voxels", Json::u64(st.occupied))
        .put("cells_of_nonempty_chunks", Json::u64(262_144 * (st.chunks_node + st.chunks_uniform)))
        .put("bytes_r", Json::u64(st.bytes_r))
        .put("r_bytes_per_surface_voxel", ratio(st.bytes_r as f64, s))
        .put("r_bytes_per_column", ratio(st.bytes_r as f64, c))
        .put("r_bytes_per_nonempty_brick", ratio(st.bytes_r as f64, b))
        .put("predicates", preds.build())
        .put("n1a_minus_n1b_bricks", Json::u64(st.a_not_b))
        .put("n1a_not_full_bricks", Json::u64(st.a_not_full))
        .put("n1b_not_in_n1a_bricks", Json::u64(st.b_not_a))
        .put("modelled_blob_vs_serialised_mismatching_nodes", Json::u64(st.layout_mismatch_nodes))
        .put(
            "ids",
            ObjBuilder::new()
                .put("exposed_bricks", Json::u64(st.exposed))
                .put("unexposed_bricks", Json::u64(u))
                .put("id_bytes_every_brick", Json::u64(4 * st.nonempty))
                .put("id_bytes_exposed_only", Json::u64(4 * st.exposed))
                .put("generation_bytes_every_brick", Json::u64(2 * st.nonempty))
                .put("generation_bytes_exposed_only", Json::u64(2 * st.exposed))
                .put("bytes_r_i2_compacted", Json::u64(st.bytes_ri))
                .put("i1_sentinel_generation_saving_bytes", Json::u64(2 * u))
                .put("i1_light_page_m5_projection_bytes", Json::u64(4 * u))
                .put("b0009_exposed_only_saving_6u_bytes", Json::u64(6 * u))
                .build(),
        )
        .put("layouts_bytes_r_style", lay.build())
        .put("dedup_exact", dedup_json(dedup, r, st))
        .build()
}

/// The verdict-relevant checks (each must be 0).
fn checks(
    st: &Stat,
    rays: &RayReads,
    lossless: (u64, u64, u64),
    storm_bad: u64,
    identity_bad: u64,
) -> Vec<(&'static str, u64)> {
    vec![
        ("modelled_blob_vs_serialised_mismatching_nodes", st.layout_mismatch_nodes),
        ("n1a_not_full_bricks", st.a_not_full),
        ("n1b_not_in_n1a_bricks", st.b_not_a),
        ("walks_reading_a_deferred_brick_ref_n1a", rays.reads_ref[0]),
        ("walks_reading_a_deferred_brick_ref_n1b", rays.reads_ref[1]),
        ("walks_reading_a_deferred_payload_n1a", rays.reads_payload[0]),
        ("walks_reading_a_deferred_payload_n1b", rays.reads_payload[1]),
        ("regeneration_sample_mismatches", lossless.2),
        ("storm_check_mismatches", storm_bad),
        ("whole_world_vs_rep_counts_mismatches", identity_bad),
    ]
}

/// Runs the whole measurement on `world` (mutates it: B-ID-1's blasts, then the storm).
/// Returns (params, counters, verdict, pass).
pub fn run(
    world: &mut VoxelWorld,
    jobs: &JobSystem,
    eyes: &[(String, IVec3)],
    o: &Opts,
) -> (Json, Json, Json, bool) {
    let (specs, member, columns) = rows(world, eyes);
    let st = static_pass(&*world, jobs, &member, specs.len());
    eprintln!("{}: static pass done", o.log);
    let whole = st.rows[0];
    // Identity with B-REP-1's counters (rep::Counts, the same code B-0009 ran).
    let rc = crate::rep::Counts::of(world);
    let identity_bad = [
        (rc.bytes_r(), whole.bytes_r),
        (rc.nonempty_bricks(), whole.nonempty),
        (rc.node_uniform_bricks, whole.inline_uniform),
        (rc.full_mixed_bricks, whole.payload_full),
        (rc.partial_bricks, whole.payload_partial),
        (rc.chunks_node, whole.chunks_node),
        (rc.chunks_uniform, whole.chunks_uniform),
        (rc.chunks, whole.chunks),
    ]
    .iter()
    .filter(|(a, b)| a != b)
    .count() as u64;
    let payloads = whole.payload();
    let shards = payloads.div_ceil(4_000_000).max(1);
    let dedup = budget_dedup::dedup(&*world, jobs, &st.slot, &st.masks, &member, specs.len(), o.hash, shards);
    eprintln!("{}: dedup done", o.log);
    let rays = ray_reads(&*world, jobs, &st.slot, &st.masks, &o.ray_cams);
    eprintln!("{}: rays done", o.log);
    let lossless = match &o.fixture {
        Some(f) => lossless_sample(&*world, jobs, &st.slot, &st.masks, f, o.lossless_stride),
        None => (0, 0, 0),
    };
    let row_jsons: Vec<Json> = specs
        .iter()
        .enumerate()
        .map(|(r, spec)| row_json(spec, &st.rows[r], columns[r], &dedup, r))
        .collect();
    drop(st);

    // B-ID-1's blasts (same carves and ticks, without its renders), then the storm.
    let (id_blasts, id_skipped) = crate::ids::blasts_only(world, &o.id_cams, o.id_tick0);
    eprintln!("{}: B-ID-1 blasts replayed ({id_blasts} applied, {id_skipped} skipped)", o.log);
    let storm = budget_storm::run(
        world,
        jobs,
        &StormOpts {
            seed: o.ds5_seed,
            blasts: o.ds5_blasts,
            tick0: o.ds5_tick0,
            check_every: o.check_every,
            fixture: o.fixture,
            hash: o.hash,
            log: o.log.clone(),
        },
    );
    eprintln!("{}: storm done", o.log);
    let storm_bad = storm.check_mismatches();

    let checks = checks(&whole, &rays, lossless, storm_bad, identity_bad);
    let bad: u64 = checks.iter().map(|c| c.1).sum();
    let mut cj = ObjBuilder::new();
    for (k, v) in &checks {
        cj.push(k, Json::u64(*v));
    }
    let checks_json = cj.build();
    let counters = ObjBuilder::new()
        .put("rows", Json::Arr(row_jsons))
        .put(
            "dedup_meta",
            ObjBuilder::new()
                .put("shards", Json::u64(dedup.shards))
                .put("hash_equal_byte_different_groups", Json::u64(dedup.hash_equal_byte_different_groups))
                .put("largest_group_all_payloads", Json::u64(dedup.largest_group))
                .put("chunk_scope_whole_world", budget_dedup::chunk_scope_json(&dedup, &whole))
                .build(),
        )
        .put(
            "rays_reading_deferred_bricks",
            ObjBuilder::new()
                .put("primary_walks", Json::u64(rays.primary))
                .put("sun_walks", Json::u64(rays.sun))
                .put(
                    "walks_reading_deferred_brick_ref",
                    Json::Arr(rays.reads_ref.iter().map(|&x| Json::u64(x)).collect()),
                )
                .put(
                    "walks_reading_deferred_payload",
                    Json::Arr(rays.reads_payload.iter().map(|&x| Json::u64(x)).collect()),
                )
                .put("predicate_order", Json::Arr(PREDICATES.iter().map(|&p| Json::str(p)).collect()))
                .put("examples", Json::Arr(rays.examples.iter().map(|x| Json::str(x.clone())).collect()))
                .build(),
        )
        .put(
            "regeneration_sample_at_build",
            ObjBuilder::new()
                .put("applicable", Json::Bool(o.fixture.is_some()))
                .put("stride_chunks", Json::u64(o.lossless_stride as u64))
                .put("chunks_regenerated", Json::u64(lossless.0))
                .put("n1a_bricks_compared", Json::u64(lossless.1))
                .put("mismatches", Json::u64(lossless.2))
                .build(),
        )
        .put(
            "b_id_1_blasts_replayed",
            ObjBuilder::new()
                .put("applied", Json::u64(id_blasts))
                .put("skipped", Json::u64(id_skipped))
                .put("tick0", Json::u64(o.id_tick0))
                .build(),
        )
        .put("ds5_storm", storm.to_json())
        .put("checks", checks_json.clone())
        .put("peak_rss_bytes", vx_fixtures::stats::peak_rss_bytes().map_or(Json::Null, Json::u64))
        .build();
    let params = ObjBuilder::new()
        .put("predicates", Json::Arr(PREDICATES.iter().map(|&p| Json::str(p)).collect()))
        .put("predicate_definitions", Json::str("n1a: non-empty brick with no Table A surface voxel (occupied voxel with an empty 6-neighbour; outside the extent = empty); n1b: full brick whose six face-neighbour bricks are inside the extent and full (Uniform chunk bricks full, Empty chunk bricks not, Node bricks by full_brick_mask or an inline brick_ref); n1a_outside_solid: n1a with outside the extent = occupied (context)"))
        .put("accountings", Json::str("R = 8 B per chunk entry + L, L = 144 + pad16(8P) + sum pad16(len) over payload bricks; marker A: L^A drops deferred payloads (brick_ref and id kept); marker B: L^B = 144 + 64 [D nonempty] + pad16(8 (P - |D|)) + sum over non-deferred payloads; I2: L^I = 144 + 64 + pad16(4P + 4|E|) + sum pad16(len); Uniform and Empty chunks 8 B"))
        .put("layouts", Json::str("fmt::node_layout padding rules: occ_aligned_8 +4 B, cell mask +8 B after the header, on every payload brick or on partial bricks only; exposed_only_compaction as B-FMT-1 (fmt::exposed_len with the brick's Table A surface voxels); after_n1a_marker_a: the same over the payloads that N1a does not defer"))
        .put("rows", Json::str("whole world; render ring 0 of ClipmapRings per PROVISIONAL tier preset and view eye (as B-REP-1); ADR 0020 §12 default SimWindow around the extent centre and each eye (context); columns = 4096 x distinct chunk columns (x, z) of the row's chunks"))
        .put("dedup", Json::str("exact: payload byte strings equal; the hash (XXH64 seed 0) only shards and sorts, groups are formed by byte comparison; pool scope per row, chunk scope (whole world) as context; configurations: every payload, payloads N1a keeps, payloads N1b keeps"))
        .put("dedup_shards", Json::u64(shards))
        .put("rays", Json::str("B-FMT-1's primary rays (960 x 544 per view unless --aadf-size) and the sun ray of each hit, mode B walk (fmt::walk_b); a walk counts once per predicate if it reads a deferred brick's brick_ref (or payload)"))
        .put("regeneration_stride_chunks", Json::u64(o.lossless_stride as u64))
        .put("ds5_seed", Json::u64(o.ds5_seed))
        .put("ds5_blasts", Json::u64(o.ds5_blasts))
        .put("ds5_radius_voxels", Json::u64(crate::repair::DS5_RADIUS as u64))
        .put("ds5_tick0", Json::u64(o.ds5_tick0))
        .put("storm_check_every_blasts", Json::u64(o.check_every))
        .put("storm_start", Json::str("the world after B-ID-1's blasts (replayed: same carves and ticks, no renders), as B-0008's DS5 storm"))
        .put("not_measured", Json::str("LOD 1-3 bytes (brief §3.2 item 7; M1 stores LOD 0 only); timing of anything (counters only); GPU upload time"))
        .build();
    let ok = bad == 0;
    let verdict = crate::record::verdict(
        ok,
        "consistency: modelled blobs == serialised; N1a bricks all full; N1b inside N1a; no walk reads a deferred brick; regenerated bricks == stored; storm sets == recomputed predicates; whole-world counts == B-REP-1's",
        checks_json,
    );
    (params, counters, verdict, ok)
}
