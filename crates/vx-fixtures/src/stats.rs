//! Statistics of a built fixture world (inputs to B-REP-1 and B-ID-1; counts, not timings) and
//! the process's peak resident set size.

use std::collections::BTreeMap;

use vx_json::{Map, Value};
use vx_voxel::node::NodeBrick;
use vx_voxel::{EntryValue, MaterialId, VoxelWorld};

/// Counts over a [`VoxelWorld`], computed from its entries and serialised nodes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WorldCounts {
    /// Chunk entries: Empty.
    pub chunks_empty: u64,
    /// Chunk entries: Uniform.
    pub chunks_uniform: u64,
    /// Chunk entries: Node.
    pub chunks_node: u64,
    /// Bricks inside Uniform chunks (512 each).
    pub bricks_in_uniform_chunks: u64,
    /// Inline uniform bricks inside Nodes.
    pub node_bricks_uniform: u64,
    /// Payload bricks with all 512 voxels non-empty (several materials).
    pub node_bricks_full_mixed: u64,
    /// Payload bricks with empty voxels.
    pub node_bricks_partial: u64,
    /// Payload bricks in raw mode (more than 255 distinct materials).
    pub raw_mode_bricks: u64,
    /// Sum of B8P payload lengths (ADR 0020 §3, without granule padding).
    pub payload_bytes: u64,
    /// Sum of serialised node blob lengths (ADR 0020 §4).
    pub node_blob_bytes: u64,
    /// Bricks by number of distinct non-empty materials.
    pub distinct_materials_per_brick: BTreeMap<u32, u64>,
    /// Non-empty voxels per material.
    pub voxels_per_material: BTreeMap<MaterialId, u64>,
}

impl WorldCounts {
    /// Walks every non-empty chunk of `w` (every payload brick is decoded once).
    pub fn of(w: &VoxelWorld) -> WorldCounts {
        let mut c = WorldCounts { chunks_empty: w.extent().chunk_count() as u64, ..Default::default() };
        for key in w.nonempty_chunks() {
            c.chunks_empty -= 1;
            match w.chunk_entry(key).expect("chunk of the extent").value() {
                EntryValue::Uniform { material, .. } => {
                    c.chunks_uniform += 1;
                    c.bricks_in_uniform_chunks += 512;
                    *c.distinct_materials_per_brick.entry(1).or_default() += 512;
                    *c.voxels_per_material.entry(material).or_default() += 512 * 512;
                }
                EntryValue::Node { .. } => {
                    c.chunks_node += 1;
                    let node = w.chunk_node(key).expect("node of a Node entry");
                    c.node_blob_bytes += node.blob().len() as u64;
                    for rank in 0..node.brick_count() {
                        match node.brick_at_rank(rank) {
                            NodeBrick::Uniform(m) => {
                                c.node_bricks_uniform += 1;
                                *c.distinct_materials_per_brick.entry(1).or_default() += 1;
                                *c.voxels_per_material.entry(m).or_default() += 512;
                            }
                            NodeBrick::Payload(p) => {
                                if p.is_full() {
                                    c.node_bricks_full_mixed += 1;
                                } else {
                                    c.node_bricks_partial += 1;
                                }
                                c.raw_mode_bricks += p.is_raw() as u64;
                                c.payload_bytes += p.bytes().len() as u64;
                                let mut mats = p.to_materials();
                                for &m in mats.iter().filter(|&&m| m != 0) {
                                    *c.voxels_per_material.entry(m).or_default() += 1;
                                }
                                mats.sort_unstable();
                                let mut distinct = 0u32;
                                let mut prev = 0;
                                for &m in mats.iter() {
                                    if m != 0 && m != prev {
                                        distinct += 1;
                                        prev = m;
                                    }
                                }
                                debug_assert!(p.is_raw() || distinct as usize == p.palette_len());
                                *c.distinct_materials_per_brick.entry(distinct).or_default() += 1;
                            }
                        }
                    }
                }
                _ => unreachable!("the non-empty set holds Uniform and Node chunks"),
            }
        }
        c
    }

    /// Non-empty bricks.
    pub fn nonempty_bricks(&self) -> u64 {
        self.bricks_in_uniform_chunks
            + self.node_bricks_uniform
            + self.node_bricks_full_mixed
            + self.node_bricks_partial
    }

    /// Non-empty voxels.
    pub fn nonempty_voxels(&self) -> u64 {
        self.voxels_per_material.values().sum()
    }

    /// Bricks with `k` distinct materials, grouped as report 01's Table A supporting counts
    /// (1, 2, 3–4, 5–8) plus 9–16, 17–255 and 256+ (raw mode).
    pub fn distinct_buckets(&self) -> [(&'static str, u64); 7] {
        let mut b = [("1", 0), ("2", 0), ("3-4", 0), ("5-8", 0), ("9-16", 0), ("17-255", 0), ("256+", 0)];
        for (&k, &n) in &self.distinct_materials_per_brick {
            let i = match k {
                0 => unreachable!("non-empty bricks have a material"),
                1 => 0,
                2 => 1,
                3..=4 => 2,
                5..=8 => 3,
                9..=16 => 4,
                17..=255 => 5,
                _ => 6,
            };
            b[i].1 += n;
        }
        b
    }

    /// The counts as a JSON object.
    pub fn to_json(&self) -> Value {
        let mut chunks = Map::new();
        chunks.insert("empty", Value::from(self.chunks_empty));
        chunks.insert("uniform", Value::from(self.chunks_uniform));
        chunks.insert("node", Value::from(self.chunks_node));
        let mut bricks = Map::new();
        bricks.insert("nonempty", Value::from(self.nonempty_bricks()));
        bricks.insert("in_uniform_chunks", Value::from(self.bricks_in_uniform_chunks));
        bricks.insert("node_uniform", Value::from(self.node_bricks_uniform));
        bricks.insert("node_full_mixed", Value::from(self.node_bricks_full_mixed));
        bricks.insert("node_partial", Value::from(self.node_bricks_partial));
        let hist: Vec<Value> = self
            .distinct_materials_per_brick
            .iter()
            .map(|(&k, &n)| Value::Array(vec![Value::from(k as u64), Value::from(n)]))
            .collect();
        let mut buckets = Map::new();
        for (name, n) in self.distinct_buckets() {
            buckets.insert(name, Value::from(n));
        }
        let mut per_mat = Map::new();
        for (&m, &n) in &self.voxels_per_material {
            per_mat.insert(format!("{m}:{}", crate::materials::name(m)), Value::from(n));
        }
        let mut o = Map::new();
        o.insert("chunks", Value::Object(chunks));
        o.insert("bricks", Value::Object(bricks));
        o.insert("payload_bytes", Value::from(self.payload_bytes));
        o.insert("node_blob_bytes", Value::from(self.node_blob_bytes));
        o.insert("raw_mode_bricks", Value::from(self.raw_mode_bricks));
        o.insert("distinct_materials_per_brick", Value::Array(hist));
        o.insert("distinct_materials_buckets", Value::Object(buckets));
        o.insert("nonempty_voxels", Value::from(self.nonempty_voxels()));
        o.insert("voxels_per_material", Value::Object(per_mat));
        Value::Object(o)
    }
}

/// The build context a record carries (ADR 0004: every record names its target CPU): the build
/// profile, the target architecture and OS, the x86 target features the code was compiled with,
/// and the `x86-64` microarchitecture level they imply (`.cargo/config.toml` sets x86-64-v3).
pub fn build_info() -> Value {
    let features: Vec<&str> = [
        ("sse4.2", cfg!(target_feature = "sse4.2")),
        ("popcnt", cfg!(target_feature = "popcnt")),
        ("avx", cfg!(target_feature = "avx")),
        ("avx2", cfg!(target_feature = "avx2")),
        ("bmi2", cfg!(target_feature = "bmi2")),
        ("fma", cfg!(target_feature = "fma")),
        ("avx512f", cfg!(target_feature = "avx512f")),
    ]
    .iter()
    .filter(|f| f.1)
    .map(|f| f.0)
    .collect();
    let has = |f: &str| features.contains(&f);
    let level = if !cfg!(target_arch = "x86_64") {
        "not x86-64"
    } else if has("avx512f") {
        "x86-64-v4 or a native build (AVX-512 enabled)"
    } else if has("avx2") && has("bmi2") && has("fma") {
        "x86-64-v3"
    } else if has("sse4.2") && has("popcnt") {
        "x86-64-v2"
    } else {
        "x86-64 baseline"
    };
    let mut m = Map::new();
    m.insert("profile", Value::from(if cfg!(debug_assertions) { "debug assertions on" } else { "release" }));
    m.insert("target_arch", Value::from(std::env::consts::ARCH));
    m.insert("target_os", Value::from(std::env::consts::OS));
    m.insert("target_features", Value::Array(features.iter().map(|&f| Value::from(f)).collect()));
    m.insert("target_cpu", Value::from(level));
    Value::Object(m)
}

/// The peak resident set size of this process in bytes (`VmHWM` of `/proc/self/status`), or
/// `None` where it is not available (not Linux, or `/proc` unreadable). Peak over the whole
/// process lifetime: measure one fixture per process for a per-fixture figure.
pub fn peak_rss_bytes() -> Option<u64> {
    proc_status_kib("VmHWM:").map(|k| k * 1024)
}

/// The current resident set size in bytes (`VmRSS`), or `None` where not available.
pub fn current_rss_bytes() -> Option<u64> {
    proc_status_kib("VmRSS:").map(|k| k * 1024)
}

#[cfg(target_os = "linux")]
fn proc_status_kib(field: &str) -> Option<u64> {
    let s = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = s.lines().find(|l| l.starts_with(field))?;
    line[field.len()..].trim().trim_end_matches("kB").trim().parse().ok()
}

/// Windows (and other non-Linux targets): no portable peak-RSS query without an OS binding
/// crate, which this crate does not take (AGENTS.md rule 6); callers report "not measured".
#[cfg(not(target_os = "linux"))]
fn proc_status_kib(_field: &str) -> Option<u64> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use vx_core::IVec3;
    use vx_voxel::Extent;

    #[test]
    fn counts_of_a_small_world() {
        // Chunk 0: uniform 3. Chunk 1: two materials in a half-filled chunk. Chunk 2: empty.
        let e = Extent::from_chunks(IVec3::ZERO, [3, 1, 1]).unwrap();
        let w = VoxelWorld::build(e, &|p: IVec3| -> MaterialId {
            match p.x >> 6 {
                0 => 3,
                1 if p.y < 32 => 1 + (p.z & 1) as MaterialId,
                _ => 0,
            }
        })
        .unwrap();
        let c = WorldCounts::of(&w);
        assert_eq!((c.chunks_empty, c.chunks_uniform, c.chunks_node), (1, 1, 1));
        assert_eq!(c.bricks_in_uniform_chunks, 512);
        assert_eq!(c.node_bricks_full_mixed, 8 * 4 * 8);
        assert_eq!(c.node_bricks_uniform + c.node_bricks_partial, 0);
        assert_eq!(c.nonempty_voxels(), 64 * 64 * 64 + 64 * 32 * 64);
        assert_eq!(c.voxels_per_material[&1], 64 * 32 * 32);
        assert_eq!(c.distinct_materials_per_brick[&2], 256);
        assert_eq!(c.distinct_buckets()[1], ("2", 256));
        // Full, 2 materials: header 4 + palette 4 + 512 one-bit indices 64 = 72 bytes.
        assert_eq!(c.payload_bytes, 256 * 72);
        let stats = w.stats();
        assert_eq!(c.payload_bytes, stats.payload_bytes);
        assert_eq!(c.node_blob_bytes, stats.node_blob_bytes);
        assert_eq!(c.nonempty_voxels(), stats.nonempty_voxels);
        let j = vx_json::to_string(&c.to_json()).unwrap();
        assert!(j.contains("\"node_full_mixed\":256"), "{j}");
    }

    #[test]
    fn build_info_reports_the_x86_64_v3_baseline() {
        // `.cargo/config.toml` builds both the Linux and the Windows targets with
        // `target-cpu=x86-64-v3` (ADR 0019 L20); a record from another build must say so.
        let j = vx_json::to_string(&build_info()).unwrap();
        if cfg!(target_arch = "x86_64") {
            assert!(j.contains("\"target_cpu\":\"x86-64-v3\""), "{j}");
            for f in ["avx2", "bmi2", "fma"] {
                assert!(j.contains(&format!("\"{f}\"")), "{j}");
            }
        }
        assert!(j.contains("\"profile\":"), "{j}");
    }

    #[test]
    fn rss_is_reported_on_linux() {
        if cfg!(target_os = "linux") {
            // Current first: the high-water mark read afterwards is at least the earlier RSS (the
            // process may grow between the two reads, so the other order can fail).
            let current = current_rss_bytes().expect("VmRSS on Linux");
            let peak = peak_rss_bytes().expect("VmHWM on Linux");
            assert!(peak >= current && peak > 1 << 20, "{peak} {current}");
        } else {
            assert_eq!(peak_rss_bytes(), None);
        }
    }
}
