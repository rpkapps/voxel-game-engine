//! B-REP-1 (bytes per surface voxel, per brick and per column; raw-mode bricks; distinct
//! materials per brick; LOD 0 window bytes) and B-ID-1's memory part (ids and generations).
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
                    }
                }
            }
        }
        c
    }

    /// Report 01 Table A's palette-size buckets plus wider ones.
    pub fn distinct_buckets(&self) -> Json {
        let mut b = [("1", 0u64), ("2", 0), ("3-4", 0), ("5-8", 0), ("9-16", 0), ("17-255", 0), ("256+", 0)];
        for (&k, &n) in &self.distinct {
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

/// Bytes resident in the LOD 0 window around `focus` (accounting R, and chunk counts).
pub fn window_bytes(w: &VoxelWorld, win: &SimWindow, focus: IVec3) -> (u64, u64, u64) {
    let e = w.extent();
    let (mut chunks, mut nodes, mut bytes) = (0u64, 0u64, 0u64);
    for ci in 0..e.chunk_count() {
        let k = e.chunk_at(ci);
        if !win.chunk_intersects(focus, IVec3::new(k.x, k.y, k.z)) {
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

/// ACCEPTANCE ME-3 thresholds.
pub const ME3_B_PER_SURF: f64 = 3.0;
/// ACCEPTANCE ME-3 thresholds.
pub const ME3_B_PER_COL: f64 = 16.0;
/// B-REP-1's tolerance against Table A (ADR 0005, ACCEPTANCE ME-3).
pub const TABLE_A_FACTOR: f64 = 1.5;

/// B-REP-1 counters and verdicts.
pub fn rep_json(c: &Counts, s: &SurfaceTotals, scene: Option<(&str, f64)>, windows: Json) -> (Json, Json) {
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
        .put("distinct_materials_per_brick", c.distinct_buckets())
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
    v.push(
        "me3_bytes_per_surface_voxel",
        verdict(
            r / surf <= ME3_B_PER_SURF,
            "ACCEPTANCE ME-3: <= 3.0 B per surface voxel (resident accounting R)",
            num(r / surf),
        ),
    );
    v.push(
        "me3_bytes_per_column",
        verdict(
            r / cols <= ME3_B_PER_COL,
            "ACCEPTANCE ME-3: <= 16 B per 2.5 cm column (resident accounting R)",
            num(r / cols),
        ),
    );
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
        let (counters, _) = rep_json(&c, &s, None, Json::Null);
        assert_eq!(counters.get("t_bytes_per_surface_voxel").and_then(Json::as_f64), Some(216.0));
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
}
