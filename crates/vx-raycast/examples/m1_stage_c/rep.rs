//! B-REP-1 (bytes per surface voxel, per brick and per column; raw-mode bricks; distinct
//! materials per brick; render LOD 0 window bytes) and B-ID-1's memory part (ids and generations).
//!
//! Two byte accountings:
//!
//! * **T (Table A style)**, the accounting of report 01's `proto-voxrep` (`analyze`): payload
//!   bytes (ADR 0020 §3 lengths, 4-byte aligned, no granule padding) + 4 B per chunk of the
//!   whole extent + per Node chunk 8 + 64 + 64 + 4 B per non-empty brick. This is the
//!   accounting Table A's "B8P palette, rank-compacted indices" row uses, so B-REP-1's 1.5×
//!   rule compares T with Table A.
//! * **R (resident M1 store)**: 8 B per chunk entry + the serialised node blobs (ADR 0020 §4:
//!   16 B header, 128 B masks, 4 B `brick_ref` and 4 B `brick_id` per non-empty brick, 16-byte
//!   granule padding, payloads). ME-3 is checked on R.

use crate::record::{num, ratio, verdict};
use crate::surface::ChunkSurface;
use std::collections::BTreeMap;
use vx_bench::json::{Json, ObjBuilder};
use vx_core::IVec3;
use vx_lod::SimWindow;
use vx_lod::presets::PROVISIONAL_TIER_PRESETS;
use vx_lod::rings::{ChunkBox, ClipmapRings, view_chunk};
use vx_voxel::node::BRICK_REF_UNIFORM;
use vx_voxel::{EntryValue, VoxelWorld};

/// Byte and brick counts of a world.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    /// Chunks of the extent.
    pub chunks: u64,
    /// Empty chunk entries.
    pub chunks_empty: u64,
    /// Uniform chunk entries.
    pub chunks_uniform: u64,
    /// Node chunk entries.
    pub chunks_node: u64,
    /// Non-empty bricks of Nodes (Σ P).
    pub node_bricks: u64,
    /// Inline uniform bricks of Nodes.
    pub node_uniform_bricks: u64,
    /// Payload bricks with `full = 1`.
    pub full_mixed_bricks: u64,
    /// Payload bricks with `full = 0`.
    pub partial_bricks: u64,
    /// Raw-mode payload bricks.
    pub raw_mode_bricks: u64,
    /// Σ ADR 0020 §3 payload lengths.
    pub payload_bytes: u64,
    /// Σ serialised node blob lengths.
    pub blob_bytes: u64,
    /// Bricks by distinct non-empty materials (Uniform chunks: 512 bricks of 1).
    pub distinct: BTreeMap<u32, u64>,
    /// Payload bricks only by distinct non-empty materials: report 01 Table A's "palette size"
    /// histogram counts mixed bricks only (`proto-voxrep` `analyze`: `palette_hist`).
    pub distinct_payload: BTreeMap<u32, u64>,
    /// Largest brick id + 1 (ids of Node bricks and Uniform chunk bases).
    pub id_high_water: u64,
    /// Voxel columns of the extent (x · z).
    pub columns: u64,
}

impl Counts {
    /// Non-empty bricks, those of Uniform chunks included.
    pub fn nonempty_bricks(&self) -> u64 {
        self.node_bricks + 512 * self.chunks_uniform
    }
    /// Payload bricks.
    pub fn payload_bricks(&self) -> u64 {
        self.full_mixed_bricks + self.partial_bricks
    }
    /// Accounting T.
    pub fn bytes_t(&self) -> u64 {
        self.payload_bytes + 4 * self.chunks + (8 + 64 + 64) * self.chunks_node + 4 * self.node_bricks
    }
    /// Accounting R.
    pub fn bytes_r(&self) -> u64 {
        8 * self.chunks + self.blob_bytes
    }

    /// Counts every chunk of `w`.
    pub fn of(w: &VoxelWorld) -> Counts {
        let e = w.extent();
        let s = e.size_chunks();
        let mut c = Counts {
            chunks: e.chunk_count() as u64,
            columns: 64 * 64 * s[0] as u64 * s[2] as u64,
            ..Default::default()
        };
        for ci in 0..e.chunk_count() {
            let key = e.chunk_at(ci);
            match w.chunk_entry(key).expect("inside").value() {
                EntryValue::Empty(_) => c.chunks_empty += 1,
                EntryValue::NotResident => unreachable!("M1 stores have no NotResident entries"),
                EntryValue::Uniform { base, .. } => {
                    c.chunks_uniform += 1;
                    *c.distinct.entry(1).or_default() += 512;
                    c.id_high_water = c.id_high_water.max(base.0 as u64 + 512);
                }
                EntryValue::Node { .. } => {
                    c.chunks_node += 1;
                    let node = w.chunk_node(key).expect("node");
                    c.blob_bytes += node.blob().len() as u64;
                    c.node_bricks += node.brick_count() as u64;
                    for id in node.brick_ids() {
                        c.id_high_water = c.id_high_water.max(id.0 as u64 + 1);
                    }
                    for &br in node.brick_refs() {
                        if br & BRICK_REF_UNIFORM != 0 {
                            c.node_uniform_bricks += 1;
                            *c.distinct.entry(1).or_default() += 1;
                            continue;
                        }
                        let p = node.payload_at(br);
                        c.payload_bytes += p.bytes().len() as u64;
                        if p.is_full() {
                            c.full_mixed_bricks += 1;
                        } else {
                            c.partial_bricks += 1;
                        }
                        let k = if p.is_raw() {
                            c.raw_mode_bricks += 1;
                            let mut m: Vec<_> =
                                p.to_materials().iter().copied().filter(|&m| m != 0).collect();
                            m.sort_unstable();
                            m.dedup();
                            m.len() as u32
                        } else {
                            p.palette_len() as u32
                        };
                        *c.distinct.entry(k).or_default() += 1;
                        *c.distinct_payload.entry(k).or_default() += 1;
                    }
                }
            }
        }
        c
    }

    /// Report 01 Table A's palette-size buckets plus wider ones, over every non-empty brick.
    pub fn distinct_buckets(&self) -> Json {
        Counts::buckets(&self.distinct)
    }

    /// The same buckets over payload (mixed) bricks only, as Table A's histogram counts them.
    pub fn distinct_payload_buckets(&self) -> Json {
        Counts::buckets(&self.distinct_payload)
    }

    fn buckets(m: &BTreeMap<u32, u64>) -> Json {
        let mut b = [("1", 0u64), ("2", 0), ("3-4", 0), ("5-8", 0), ("9-16", 0), ("17-255", 0), ("256+", 0)];
        for (&k, &n) in m {
            let i = match k {
                0 | 1 => 0,
                2 => 1,
                3..=4 => 2,
                5..=8 => 3,
                9..=16 => 4,
                17..=255 => 5,
                _ => 6,
            };
            b[i].1 += n;
        }
        let mut o = ObjBuilder::new();
        for (k, n) in b {
            o.push(k, Json::u64(n));
        }
        o.build()
    }
}

/// Surface totals over the chunks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SurfaceTotals {
    /// Table A surface voxels.
    pub surface: u64,
    /// Variant with outside = solid.
    pub surface_outside_solid: u64,
    /// Non-empty bricks without a surface voxel.
    pub unexposed_bricks: u64,
    /// Bricks of Uniform chunks without a surface voxel.
    pub unexposed_uniform_chunk_bricks: u64,
}

/// Sums the per-chunk surface data.
pub fn surface_totals(s: &[Option<ChunkSurface>]) -> SurfaceTotals {
    let mut t = SurfaceTotals::default();
    for c in s.iter().flatten() {
        t.surface += c.surface;
        t.surface_outside_solid += c.surface_outside_solid;
        t.unexposed_bricks += c.unexposed_bricks;
        if c.uniform_chunk {
            t.unexposed_uniform_chunk_bricks += c.unexposed_bricks;
        }
    }
    t
}

/// Bytes of the extent's chunks that `keep` selects (accounting R: 8 B entry + node blob), with
/// the chunk and node-chunk counts.
fn bytes_where(w: &VoxelWorld, keep: impl Fn(IVec3) -> bool) -> (u64, u64, u64) {
    let e = w.extent();
    let (mut chunks, mut nodes, mut bytes) = (0u64, 0u64, 0u64);
    for ci in 0..e.chunk_count() {
        let k = e.chunk_at(ci);
        if !keep(IVec3::new(k.x, k.y, k.z)) {
            continue;
        }
        chunks += 1;
        bytes += 8;
        if let Some(n) = w.chunk_node(k) {
            nodes += 1;
            bytes += n.blob().len() as u64;
        }
    }
    (chunks, nodes, bytes)
}

/// Bytes resident in the simulation window around `focus` (accounting R, and chunk counts). This
/// is a RAM residency window (05 §4.6's RAM table), not the render LOD 0 window.
pub fn window_bytes(w: &VoxelWorld, win: &SimWindow, focus: IVec3) -> (u64, u64, u64) {
    bytes_where(w, |c| win.chunk_intersects(focus, c))
}

/// Bytes of the chunks of a render ring that lie in the extent (accounting R, chunk counts).
pub fn ring_bytes(w: &VoxelWorld, ring: &ChunkBox) -> (u64, u64, u64) {
    bytes_where(w, |c| ring.contains(c))
}

/// 05 §4.6's VRAM estimate for LOD 0 per tier (MB; full clipmap window, terrain-like content,
/// 9.47 B per LOD-0 column), in `PROVISIONAL_TIER_PRESETS` order.
pub const VRAM_LOD0_05_MB: [f64; 3] = [56.0, 225.0, 901.0];

/// B-REP-1's "VRAM at the LOD0 window" (SYNTHESIS §3.2): the render LOD 0 window is a
/// `LodPolicy` value (ADR 0007), ring 0 of `ClipmapRings` (the cube `[c0 − R, c0 + R]^3` chunks
/// around the view's chunk), per PROVISIONAL tier preset and per view eye. Rows whose ring is
/// not inside the extent are lower bounds. The simulation window (ADR 0020 §12 `SimWindow`,
/// RAM) is reported beside it as context, around the same eyes and the extent centre.
pub fn lod0_windows_json(w: &VoxelWorld, eyes: &[(String, IVec3)]) -> Json {
    let e = w.extent();
    let (lo, hi) = (e.min_voxel(), e.max_voxel());
    let ext = ChunkBox::new(view_chunk(lo, 0), view_chunk(hi, 0));
    let mut rows = Vec::new();
    for (preset, ref_mb) in PROVISIONAL_TIER_PRESETS.iter().zip(VRAM_LOD0_05_MB) {
        for (name, eye) in eyes {
            let rings = ClipmapRings::new(&preset.policy, 1, *eye).expect("a PROVISIONAL preset validates");
            let ring = rings.ring(0);
            let (chunks, nodes, bytes) = ring_bytes(w, &ring);
            let cols = {
                let (a, b) = (ring.min.max(ext.min), ring.max.min(ext.max));
                let span = |l: i32, h: i32| if h < l { 0 } else { (h - l + 1) as u64 };
                span(a.x, b.x) * span(a.z, b.z) * 4096
            };
            rows.push(
                ObjBuilder::new()
                    .put("tier_preset", Json::str(preset.name))
                    .put("focus", Json::str(name.clone()))
                    .put("eye_voxel", Json::Arr([eye.x, eye.y, eye.z].map(|v| Json::i64(v as i64)).to_vec()))
                    .put("ring_radius_chunks", Json::u64(rings.radius() as u64))
                    .put("ring_chunks", Json::u64(ring.count()))
                    .put("ring_chunks_in_extent", Json::u64(chunks))
                    .put("ring_inside_extent", Json::Bool(ext.contains_box(&ring)))
                    .put("node_chunks", Json::u64(nodes))
                    .put("bytes_r", Json::u64(bytes))
                    .put("mib_r", Json::f64(bytes as f64 / (1u64 << 20) as f64))
                    .put("columns_in_extent", Json::u64(cols))
                    .put("bytes_r_per_column", ratio(bytes as f64, cols as f64))
                    .put("ref_05_vram_lod0_mb", num(ref_mb))
                    .build(),
            );
        }
    }
    let win = SimWindow::DEFAULT;
    let mut foci = vec![("extent_centre".to_string(), IVec3::new((lo.x + hi.x) / 2, 0, (lo.z + hi.z) / 2))];
    foci.extend(
        eyes.iter().map(|(n, p)| (n.clone(), IVec3::new(p.x.clamp(lo.x, hi.x), 0, p.z.clamp(lo.z, hi.z)))),
    );
    let sim = foci
        .iter()
        .map(|(n, f)| {
            let (chunks, nodes, bytes) = window_bytes(w, &win, *f);
            ObjBuilder::new()
                .put("focus", Json::str(n.clone()))
                .put("focus_xz", Json::Arr(vec![Json::i64(f.x as i64), Json::i64(f.z as i64)]))
                .put("chunks", Json::u64(chunks))
                .put("node_chunks", Json::u64(nodes))
                .put("bytes_r", Json::u64(bytes))
                .put("mib_r", Json::f64(bytes as f64 / (1u64 << 20) as f64))
                .build()
        })
        .collect();
    ObjBuilder::new()
        .put(
            "render_lod0_ring_definition",
            Json::str("B-REP-1 'VRAM at the LOD0 window': ring 0 of vx_lod::ClipmapRings for each PROVISIONAL tier preset (LodPolicy, ADR 0007/0020 §12): the cube [c0 - R, c0 + R]^3 chunks around the eye's chunk; bytes are accounting R of the ring's chunks inside the extent (a lower bound when ring_inside_extent is false). ref_05_vram_lod0_mb is report 05 §4.6's estimate (full clipmap window, terrain-like content, 9.47 B per LOD-0 column), a different window geometry: compare bytes_r_per_column with 9.47"),
        )
        .put("render_lod0_ring", Json::Arr(rows))
        .put(
            "simulation_window_definition",
            Json::str(format!(
                "context, not the B-REP-1 quantity: ADR 0020 §12 default SimWindow (RAM residency, 05 §4.6 RAM table: 140-250 MB LOW), square, half-width {} voxels (side {} voxels = {:.3} m), all heights; a chunk is in it if the focus clamped into the chunk's x/z range is within the half-width (vx_lod::SimWindow::chunk_intersects)",
                win.half_width_vox,
                win.side_vox(),
                win.side_vox() as f64 * 0.025
            )),
        )
        .put("simulation_window", Json::Arr(sim))
        .build()
}

/// Report 01 Table A's "B8P palette, rank-compacted indices" row: (scene, B per surface voxel,
/// the value Table A prints in parentheses), for every scene. Table A's heading says "bytes per
/// surface voxel (and KB per m²)"; the parenthesised values are KiB per m² (1,024 B): terrain
/// 2.94 B × 5.33 surface voxels per column (report 01 §2, Q4) × 1,600 columns per m² / 1,024 =
/// 24.5, and likewise 11.3, 14.8 and 20.3 for the other scenes. See [`table_a_b_per_column`].
pub const TABLE_A_B8P: [(&str, f64, f64); 4] = [
    ("terrain_grass", 2.94, 24.5),
    ("buildings", 1.11, 11.3),
    ("rubble", 1.74, 14.8),
    ("foliage", 1.72, 20.3),
];

/// 2.5 cm voxel columns per m² (40 × 40).
pub const COLUMNS_PER_M2: f64 = 1600.0;

/// Bytes per 2.5 cm column from Table A's KiB per m²: `kib × 1024 / 1600` (terrain 15.68 B).
pub fn table_a_b_per_column(kib_per_m2: f64) -> f64 {
    kib_per_m2 * 1024.0 / COLUMNS_PER_M2
}

/// T's ratios to every Table A scene (context: the verdict uses the world's own scene).
pub fn table_a_context(t: f64, surf: f64, cols: f64) -> Json {
    Json::Arr(
        TABLE_A_B8P
            .iter()
            .map(|&(scene, bs, kib)| {
                let bc = table_a_b_per_column(kib);
                ObjBuilder::new()
                    .put("scene", Json::str(scene))
                    .put("table_a_b_per_surf", num(bs))
                    .put("t_b_per_surf_ratio", ratio(t / surf, bs))
                    .put("table_a_kib_per_m2", num(kib))
                    .put("table_a_b_per_column", num(bc))
                    .put("t_b_per_column_ratio", ratio(t / cols, bc))
                    .build()
            })
            .collect(),
    )
}

/// ACCEPTANCE ME-3 thresholds.
pub const ME3_B_PER_SURF: f64 = 3.0;
/// ACCEPTANCE ME-3 thresholds.
pub const ME3_B_PER_COL: f64 = 16.0;
/// B-REP-1's tolerance against Table A (ADR 0005, ACCEPTANCE ME-3).
pub const TABLE_A_FACTOR: f64 = 1.5;

/// Every distinct-material count of payload bricks (a full histogram, not bucketed).
pub fn palette_histogram(m: &BTreeMap<u32, u64>) -> Json {
    let mut o = ObjBuilder::new();
    for (k, n) in m {
        o.push(&k.to_string(), Json::u64(*n));
    }
    o.build()
}

/// Bytes per occupied column (columns holding a non-empty voxel), for worlds that do not cover
/// their extent (W-LIT); `None` for the fixtures.
fn occupied_json(t: f64, r: f64, occupied: Option<u64>) -> Json {
    match occupied {
        None => Json::str("not computed"),
        Some(n) => ObjBuilder::new()
            .put("columns_occupied", Json::u64(n))
            .put("t_bytes_per_occupied_column", ratio(t, n as f64))
            .put("r_bytes_per_occupied_column", ratio(r, n as f64))
            .build(),
    }
}

/// B-REP-1 counters and verdicts. `occupied`: occupied columns, if counted
/// (`surface::occupied_columns`).
pub fn rep_json(
    c: &Counts,
    s: &SurfaceTotals,
    scene: Option<(&str, f64)>,
    windows: Json,
    occupied: Option<u64>,
    filled: bool,
) -> (Json, Json) {
    let (t, r) = (c.bytes_t() as f64, c.bytes_r() as f64);
    let surf = s.surface as f64;
    let cols = c.columns as f64;
    let counters = ObjBuilder::new()
        .put(
            "surface_voxel_definition",
            Json::str(
                "report 01 Table A: an occupied voxel with at least one empty 6-neighbour; neighbours outside the extent count as empty (proto-voxrep Grid::get returns 0 outside)",
            ),
        )
        .put("surface_voxels", Json::u64(s.surface))
        .put("surface_voxels_outside_solid_variant", Json::u64(s.surface_outside_solid))
        .put("chunks", Json::u64(c.chunks))
        .put("chunks_empty", Json::u64(c.chunks_empty))
        .put("chunks_uniform", Json::u64(c.chunks_uniform))
        .put("chunks_node", Json::u64(c.chunks_node))
        .put("nonempty_bricks", Json::u64(c.nonempty_bricks()))
        .put("node_uniform_bricks", Json::u64(c.node_uniform_bricks))
        .put("payload_bricks_full_mixed", Json::u64(c.full_mixed_bricks))
        .put("payload_bricks_partial", Json::u64(c.partial_bricks))
        .put("raw_mode_bricks", Json::u64(c.raw_mode_bricks))
        .put("hidden_bricks", Json::u64(s.unexposed_bricks))
        .put("hidden_brick_share", ratio(s.unexposed_bricks as f64, c.nonempty_bricks() as f64))
        .put(
            "hidden_brick_definition",
            Json::str("non-empty bricks (inline uniform and Uniform-chunk bricks included) without a Table A surface voxel, as B-0009's hidden-brick share"),
        )
        .put("palette_histogram_payload_bricks", palette_histogram(&c.distinct_payload))
        .put("distinct_materials_per_brick", c.distinct_buckets())
        .put("distinct_materials_per_payload_brick", c.distinct_payload_buckets())
        .put(
            "distinct_materials_note",
            Json::str("per_brick counts every non-empty brick (inline uniform and Uniform-chunk bricks in bucket 1); per_payload_brick counts mixed bricks only, as report 01 Table A's palette-size row (proto-voxrep palette_hist)"),
        )
        .put("payload_bytes", Json::u64(c.payload_bytes))
        .put("node_blob_bytes", Json::u64(c.blob_bytes))
        .put("bytes_t_table_a_style", Json::u64(c.bytes_t()))
        .put("bytes_r_resident", Json::u64(c.bytes_r()))
        .put("columns", Json::u64(c.columns))
        .put("t_bytes_per_surface_voxel", ratio(t, surf))
        .put("r_bytes_per_surface_voxel", ratio(r, surf))
        .put("t_bytes_per_column", ratio(t, cols))
        .put("r_bytes_per_column", ratio(r, cols))
        .put("t_bytes_per_m2", ratio(t * 1600.0, cols))
        .put("r_bytes_per_m2", ratio(r * 1600.0, cols))
        .put("mean_payload_bytes_per_payload_brick", ratio(c.payload_bytes as f64, c.payload_bricks() as f64))
        .put("t_bytes_per_nonempty_brick", ratio(t, c.nonempty_bricks() as f64))
        .put("r_bytes_per_nonempty_brick", ratio(r, c.nonempty_bricks() as f64))
        .put("occupied_columns", occupied_json(t, r, occupied))
        .put("table_a_context", table_a_context(t, surf, cols))
        .put("lod0_window", windows)
        .build();
    let b_per_surf_t = t / surf;
    let mut v = ObjBuilder::new();
    match scene {
        Some((name, refv)) => v.push(
            "table_a_1_5x",
            verdict(
                b_per_surf_t <= TABLE_A_FACTOR * refv,
                "B-REP-1: T bytes per surface voxel within 1.5x of report 01 Table A (B8P palette, rank-compacted indices)",
                ObjBuilder::new()
                    .put("scene", Json::str(name))
                    .put("table_a_b_per_surf", num(refv))
                    .put("measured_t_b_per_surf", num(b_per_surf_t))
                    .put("ratio", num(b_per_surf_t / refv))
                    .build(),
            ),
        ),
        None => v.push("table_a_1_5x", crate::record::context("synthetic world: no Table A scene")),
    }
    // ADR 0028 L52: the registered rule is two-sided ("differ by more than 1.5x"): the judged
    // verdict. `table_a_1_5x` above stays one-sided, as B-0009 and B-0011 recorded it.
    match scene {
        Some((name, refv)) => {
            let r = b_per_surf_t / refv;
            v.push(
                "table_a_1_5x_two_sided",
                verdict(
                    (1.0 / TABLE_A_FACTOR..=TABLE_A_FACTOR).contains(&r),
                    "B-REP-1 / B-REP-LIT (ADR 0028 L52): T bytes per surface voxel within 1.5x of report 01 Table A both ways (1/1.5 <= ratio <= 1.5)",
                    ObjBuilder::new()
                        .put("scene", Json::str(name))
                        .put("table_a_b_per_surf", num(refv))
                        .put("measured_t_b_per_surf", num(b_per_surf_t))
                        .put("ratio", num(r))
                        .build(),
                ),
            )
        }
        None => v.push("table_a_1_5x_two_sided", crate::record::context("synthetic world: no Table A scene")),
    }
    v.push(
        "me3_bytes_per_surface_voxel",
        verdict(
            r / surf <= ME3_B_PER_SURF,
            "ACCEPTANCE ME-3: <= 3.0 B per surface voxel (resident accounting R)",
            num(r / surf),
        ),
    );
    if filled {
        v.push(
            "me3_bytes_per_column",
            verdict(
                r / cols <= ME3_B_PER_COL,
                "ACCEPTANCE ME-3: <= 16 B per 2.5 cm column (resident accounting R)",
                num(r / cols),
            ),
        );
    } else {
        // ADR 0028 L54: the per-column rule is judged on filled-world fixtures only.
        let mut c = crate::record::context(
            "ACCEPTANCE ME-3 per column (<= 16 B per 2.5 cm column, accounting R) is judged on filled-world fixtures only (ADR 0028 L54): value per extent column, context",
        );
        if let Json::Obj(m) = &mut c {
            m.push(("detail".to_string(), num(r / cols)));
        }
        v.push("me3_bytes_per_column", c);
    }
    (counters, v.build())
}

/// B-ID-1 memory counters: ids (4 B per non-empty brick) and generations (2 B per id up to the
/// high-water mark).
pub fn id_json(c: &Counts, s: &SurfaceTotals) -> Json {
    ObjBuilder::new()
        .put("ids", Json::u64(c.nonempty_bricks()))
        .put("id_bytes", Json::u64(4 * c.nonempty_bricks()))
        .put("id_bytes_in_node_side_arrays", Json::u64(4 * c.node_bricks))
        .put("ids_in_uniform_chunks", Json::u64(512 * c.chunks_uniform))
        .put("ids_in_uniform_chunk_interior_bricks", Json::u64(s.unexposed_uniform_chunk_bricks))
        .put("id_high_water_mark_observed", Json::u64(c.id_high_water))
        .put("generation_bytes", Json::u64(2 * c.id_high_water))
        .put("generation_bytes_in_uniform_chunks", Json::u64(1024 * c.chunks_uniform))
        .put("unexposed_bricks_holding_ids", Json::u64(s.unexposed_bricks))
        .put("ids_only_for_exposed_bricks_saving_bytes", Json::u64(6 * s.unexposed_bricks))
        .put(
            "id_and_generation_bytes_per_surface_voxel",
            ratio((4 * c.nonempty_bricks() + 2 * c.id_high_water) as f64, s.surface as f64),
        )
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use vx_voxel::{Extent, MaterialId};

    /// Table A's parenthesised values are KiB per m²: with report 01's measured surface voxels
    /// per column (terrain 5.33, buildings 6.51, rubble 5.44, foliage 7.52) they equal
    /// B/surf × surface voxels per column × 1,600 / 1,024 to Table A's rounding, and not with
    /// 1,000 B or with the value read as bytes per column.
    #[test]
    fn table_a_parenthesised_values_are_kib_per_m2() {
        let surf_per_col = [5.33, 6.51, 5.44, 7.52];
        for ((scene, bs, kib), spc) in TABLE_A_B8P.into_iter().zip(surf_per_col) {
            let b_per_col = bs * spc;
            assert!((table_a_b_per_column(kib) - b_per_col).abs() / b_per_col < 0.01, "{scene}");
            assert!((kib * 1000.0 / 1600.0 - b_per_col).abs() / b_per_col > 0.015, "{scene}: not KB");
            assert!((kib - b_per_col).abs() / b_per_col > 0.4, "{scene}: not B per column");
        }
        assert!((table_a_b_per_column(24.5) - 15.68).abs() < 1e-12);
    }

    #[test]
    fn counts_agree_with_world_stats_and_hand_computed_bytes() {
        let w = crate::worlds::tiny_world();
        let c = Counts::of(&w);
        let st = w.stats();
        assert_eq!(c.payload_bytes, st.payload_bytes);
        assert_eq!(c.blob_bytes, st.node_blob_bytes);
        assert_eq!(c.chunks_uniform, st.chunks_uniform);
        assert_eq!(c.node_uniform_bricks, st.node_bricks_uniform);
        assert_eq!(c.full_mixed_bricks, st.node_bricks_full_mixed);
        assert_eq!(c.partial_bricks, st.node_bricks_partial);
        assert_eq!(c.distinct.values().sum::<u64>(), c.nonempty_bricks());
        assert_eq!(c.id_high_water, c.nonempty_bricks(), "ids are dense after a build");

        // One chunk with a single voxel of material 7 at (1, 2, 3): one partial brick with a
        // one-entry palette (0-bit indices): payload 4 + 64 + 4 (palette, 2 B rounded to 4) = 72;
        // T = 72 + 4 (entry) + 136 + 4 = 216; R = 8 + blob (16 + 128 + 4 + 4 = 152 → 160, + 72
        // → 80) = 248. One surface voxel; 64² columns.
        let extent = Extent::from_chunks(IVec3::ZERO, [1, 1, 1]).unwrap();
        let src = |p: IVec3| -> MaterialId { if p == IVec3::new(1, 2, 3) { 7 } else { 0 } };
        let w = VoxelWorld::build(extent, &src).unwrap();
        let c = Counts::of(&w);
        assert_eq!(c.payload_bytes, 72);
        assert_eq!(c.bytes_t(), 216);
        assert_eq!(c.blob_bytes, 240);
        assert_eq!(c.bytes_r(), 248);
        assert_eq!(c.columns, 4096);
        let s = SurfaceTotals { surface: 1, surface_outside_solid: 1, ..Default::default() };
        let (counters, _) = rep_json(&c, &s, None, Json::Null, Some(3), true);
        assert_eq!(counters.get("t_bytes_per_surface_voxel").and_then(Json::as_f64), Some(216.0));
        assert_eq!(counters.get("hidden_bricks").and_then(Json::as_u64), Some(0));
        assert_eq!(counters.get("hidden_brick_share").and_then(Json::as_f64), Some(0.0));
        let h = counters.get("palette_histogram_payload_bricks").expect("histogram");
        assert_eq!(h.get("1").and_then(Json::as_u64), Some(1));
        let occ = counters.get("occupied_columns").expect("occupied");
        assert_eq!(occ.get("t_bytes_per_occupied_column").and_then(Json::as_f64), Some(72.0));
        let (counters, _) = rep_json(&c, &s, None, Json::Null, None, true);
        assert_eq!(counters.get("occupied_columns").and_then(Json::as_str), Some("not computed"));
        // ADR 0028 L52: the two-sided verdict beside the one-sided one (216 B per surface voxel
        // against Table A values giving ratios 0.5, 2/3, 1, 1.5 and 2), and L54: ME-3 per
        // column is context on a world that is not filled.
        let verdict_of = |v: &Json, k: &str| {
            v.get(k).and_then(|x| x.get("verdict")).and_then(Json::as_str).map(str::to_string)
        };
        for (refv, one, two) in [
            (432.0, "pass", "fail"),
            (324.0, "pass", "pass"),
            (216.0, "pass", "pass"),
            (144.0, "pass", "pass"),
            (108.0, "fail", "fail"),
        ] {
            let (_, v) = rep_json(&c, &s, Some(("buildings", refv)), Json::Null, None, true);
            assert_eq!(verdict_of(&v, "table_a_1_5x").as_deref(), Some(one), "{refv}");
            assert_eq!(verdict_of(&v, "table_a_1_5x_two_sided").as_deref(), Some(two), "{refv}");
        }
        let (_, v) = rep_json(&c, &s, None, Json::Null, None, true);
        assert_eq!(verdict_of(&v, "table_a_1_5x_two_sided").as_deref(), Some("context"));
        assert_eq!(verdict_of(&v, "me3_bytes_per_column").as_deref(), Some("pass"));
        let (_, v) = rep_json(&c, &s, None, Json::Null, None, false);
        assert_eq!(verdict_of(&v, "me3_bytes_per_column").as_deref(), Some("context"));
        let det = v.get("me3_bytes_per_column").and_then(|x| x.get("detail")).and_then(Json::as_f64);
        assert_eq!(det, Some(248.0 / 4096.0));
        assert_eq!(verdict_of(&v, "me3_bytes_per_surface_voxel").as_deref(), Some("fail"));
        // Table A context against every scene: 216 B per surface voxel / 2.94 etc.
        let ctx = match counters.get("table_a_context") {
            Some(Json::Arr(a)) => a.clone(),
            _ => panic!("table_a_context"),
        };
        assert_eq!(ctx.len(), 4);
        for (row, (scene, bs, kib)) in ctx.iter().zip(TABLE_A_B8P) {
            assert_eq!(row.get("scene").and_then(Json::as_str), Some(scene));
            assert_eq!(row.get("t_b_per_surf_ratio").and_then(Json::as_f64), Some(216.0 / bs));
            assert_eq!(row.get("table_a_kib_per_m2").and_then(Json::as_f64), Some(kib));
            let bc = kib * 1024.0 / 1600.0;
            assert_eq!(row.get("table_a_b_per_column").and_then(Json::as_f64), Some(bc));
            assert_eq!(row.get("t_b_per_column_ratio").and_then(Json::as_f64), Some(216.0 / 4096.0 / bc));
        }
        let ids = id_json(&c, &s);
        assert_eq!(ids.get("ids").and_then(Json::as_u64), Some(1));
        assert_eq!(ids.get("id_bytes").and_then(Json::as_u64), Some(4));
        assert_eq!(ids.get("generation_bytes").and_then(Json::as_u64), Some(2));
    }

    #[test]
    fn the_window_holds_the_chunks_it_intersects() {
        let w = crate::worlds::tiny_world();
        let win = SimWindow { shape: vx_lod::SimWindowShape::Square, half_width_vox: 10 };
        // Focus in chunk (0, *, 0) away from its borders: only the chunk column (0, *, 0).
        let (chunks, nodes, bytes) = window_bytes(&w, &win, IVec3::new(30, 0, 30));
        assert_eq!(chunks, 2);
        let col: u64 = (0..2)
            .map(|y| 8 + w.chunk_node(vx_voxel::ChunkKey::lod0(0, y, 0)).map_or(0, |n| n.blob().len() as u64))
            .sum();
        assert_eq!(bytes, col);
        assert!(nodes >= 1);
        // The default window covers all of the tiny world.
        let all = window_bytes(&w, &SimWindow::DEFAULT, IVec3::new(0, 0, 0));
        assert_eq!(all.0, 18);
        assert_eq!(all.2, Counts::of(&w).bytes_r());
    }

    /// B-REP-1's LOD 0 window is the render ring 0 of each tier preset (ADR 0007: a `LodPolicy`
    /// value), not the simulation window: radii 24 / 45 / 88 chunks, Chebyshev around the eye's
    /// chunk in all three axes (heights included), clipped to the extent.
    #[test]
    fn the_lod0_window_is_render_ring_0_per_tier_preset() {
        let w = crate::worlds::tiny_world();
        let r = |k: vx_voxel::ChunkKey| 8 + w.chunk_node(k).map_or(0, |n| n.blob().len() as u64);
        // Eye in chunk (25, 0, 0): LOW's ring 0 is x in 1..=49, so only the chunks x = 1 of the
        // tiny world (x -1..=1, y 0..=1, z -1..=1); MID (R = 45) and HIGH (R = 88) hold all 18.
        let eye = IVec3::new(25 * 64 + 5, 3, 7);
        let j = lod0_windows_json(&w, &[("e".to_string(), eye)]);
        let rows = match j.get("render_lod0_ring") {
            Some(Json::Arr(a)) => a.clone(),
            _ => panic!("render_lod0_ring rows"),
        };
        assert_eq!(rows.len(), 3);
        let u = |row: &Json, k: &str| row.get(k).and_then(Json::as_u64).expect(k);
        let low_bytes: u64 = (0..2)
            .flat_map(|y| (-1..2).map(move |z| (y, z)))
            .map(|(y, z)| r(vx_voxel::ChunkKey::lod0(1, y, z)))
            .sum();
        for (row, (name, radius, chunks, bytes)) in rows.iter().zip([
            ("LOW", 24, 6, low_bytes),
            ("MID", 45, 18, Counts::of(&w).bytes_r()),
            ("HIGH", 88, 18, Counts::of(&w).bytes_r()),
        ]) {
            assert_eq!(row.get("tier_preset").and_then(Json::as_str), Some(name));
            assert_eq!(u(row, "ring_radius_chunks"), radius);
            assert_eq!(u(row, "ring_chunks"), (2 * radius + 1).pow(3));
            assert_eq!(u(row, "ring_chunks_in_extent"), chunks, "{name}");
            assert_eq!(u(row, "bytes_r"), bytes, "{name}");
            assert_eq!(row.get("ring_inside_extent"), Some(&Json::Bool(false)));
        }
        assert_eq!(u(&rows[0], "columns_in_extent"), 3 * 4096);
        // A ring above the world (eye 30 chunks up) holds none of it; the simulation window,
        // which spans all heights, holds all of it: the two windows are different quantities.
        let high = lod0_windows_json(&w, &[("up".to_string(), IVec3::new(0, 30 * 64, 0))]);
        let first = match high.get("render_lod0_ring") {
            Some(Json::Arr(a)) => a[0].clone(),
            _ => panic!(),
        };
        assert_eq!(u(&first, "ring_chunks_in_extent"), 0);
        let sim = match high.get("simulation_window") {
            Some(Json::Arr(a)) => a.clone(),
            _ => panic!(),
        };
        assert_eq!(sim.len(), 2);
        assert!(sim.iter().all(|row| u(row, "chunks") == 18));
    }
}
