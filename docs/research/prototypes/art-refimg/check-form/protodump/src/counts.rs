//! Counts from vx-voxel's real storage: `VoxelWorld::stats()` (B8P payload lengths and
//! serialised chunk-blob lengths) plus a walk over every node brick for palette sizes, index
//! widths and a hypothetical payload-dedup figure.

use crate::util::J;
use std::collections::BTreeMap;
use vx_voxel::{NodeBrick, VoxelWorld};

#[derive(Clone, Debug, Default)]
pub struct Counts {
    pub voxels: u64,
    pub surface_voxels: u64,
    pub chunks_node: u64,
    pub chunks_uniform: u64,
    pub bricks: u64,
    pub bricks_uniform_inline: u64,
    pub bricks_in_uniform_chunks: u64,
    pub bricks_full_mixed: u64,
    pub bricks_partial: u64,
    pub payload_bytes: u64,
    pub blob_bytes: u64,
    pub entry_bytes: u64,
    /// Palette length histogram over payload bricks: 1, 2, 3, 4, 5..16, 17+.
    pub palette_hist: [u64; 6],
    /// Index width code histogram (0..5 = 0, 1, 2, 4, 8, 16 bits).
    pub width_hist: [u64; 6],
    /// Hypothetical (NOT allowed by ADR 0020): bytes of distinct payloads only.
    pub unique_payload_bytes: u64,
    pub unique_payloads: u64,
    pub content_hash: u64,
}

impl Counts {
    pub fn total_bytes(&self) -> u64 {
        self.blob_bytes + self.entry_bytes
    }
    pub fn bricks_full(&self) -> u64 {
        self.bricks_uniform_inline + self.bricks_in_uniform_chunks + self.bricks_full_mixed
    }
    pub fn to_json(&self) -> J {
        J::obj()
            .put("voxels", J::U(self.voxels))
            .put("surface_voxels", J::U(self.surface_voxels))
            .put("chunks_node", J::U(self.chunks_node))
            .put("chunks_uniform", J::U(self.chunks_uniform))
            .put("bricks_occupied", J::U(self.bricks))
            .put("bricks_full_total", J::U(self.bricks_full()))
            .put("bricks_full_uniform_inline", J::U(self.bricks_uniform_inline))
            .put("bricks_in_uniform_chunks", J::U(self.bricks_in_uniform_chunks))
            .put("bricks_full_mixed", J::U(self.bricks_full_mixed))
            .put("bricks_partial", J::U(self.bricks_partial))
            .put("payload_bytes", J::U(self.payload_bytes))
            .put("blob_bytes", J::U(self.blob_bytes))
            .put("entry_bytes", J::U(self.entry_bytes))
            .put("total_bytes", J::U(self.total_bytes()))
            .put("bytes_per_surface_voxel", J::Num(self.total_bytes() as f64 / self.surface_voxels.max(1) as f64))
            .put("palette_hist_1_2_3_4_5to16_17plus", J::Arr(self.palette_hist.iter().map(|&x| J::U(x)).collect()))
            .put("width_hist_0_1_2_4_8_16bits", J::Arr(self.width_hist.iter().map(|&x| J::U(x)).collect()))
            .put("HYPOTHETICAL_unique_payloads", J::U(self.unique_payloads))
            .put("HYPOTHETICAL_unique_payload_bytes", J::U(self.unique_payload_bytes))
            .put("content_hash", J::Str(format!("{:016x}", self.content_hash)))
    }
}

pub fn count(w: &VoxelWorld) -> Counts {
    let s = w.stats();
    let mut c = Counts {
        voxels: s.nonempty_voxels,
        surface_voxels: s.surface_voxels,
        chunks_node: s.chunks_node,
        chunks_uniform: s.chunks_uniform,
        bricks_uniform_inline: s.node_bricks_uniform,
        bricks_in_uniform_chunks: s.bricks_in_uniform_chunks,
        bricks_full_mixed: s.node_bricks_full_mixed,
        bricks_partial: s.node_bricks_partial,
        payload_bytes: s.payload_bytes,
        blob_bytes: s.node_blob_bytes,
        content_hash: w.content_hash(),
        ..Default::default()
    };
    c.bricks = c.bricks_uniform_inline + c.bricks_in_uniform_chunks + c.bricks_full_mixed + c.bricks_partial;
    c.entry_bytes = 8 * (c.chunks_node + c.chunks_uniform);
    let mut uniq: BTreeMap<(u64, usize), u64> = BTreeMap::new();
    let keys: Vec<_> = w.nonempty_chunks().collect();
    for ck in keys {
        let Some(node) = w.chunk_node(ck) else { continue };
        for rank in 0..node.brick_count() {
            if let NodeBrick::Payload(p) = node.brick_at_rank(rank) {
                let k = p.palette_len();
                let slot = match k {
                    0 => 5, // raw mode (never expected here)
                    1..=4 => k - 1,
                    5..=16 => 4,
                    _ => 5,
                };
                c.palette_hist[slot] += 1;
                c.width_hist[p.width_code() as usize] += 1;
                let b = p.bytes();
                *uniq.entry((vx_core::xxh64(b, 0), b.len())).or_insert(0) += 1;
            }
        }
    }
    c.unique_payloads = uniq.len() as u64;
    c.unique_payload_bytes = uniq.keys().map(|(_, l)| *l as u64).sum();
    c
}
