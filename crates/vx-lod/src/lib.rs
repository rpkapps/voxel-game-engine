//! # vx-lod — `LodPolicy`, clipmap rings, focus points and simulation windows
//!
//! Contract crate (ADR 0003 §2 rule 4; frozen at the end of M1) implementing ADR 0007 and
//! ADR 0020 §12 (revision 5). Keys and Morton order follow ADR 0020 §1.
//!
//! | Module | Side | Contents |
//! |---|---|---|
//! | [`policy`] | presentation | [`LodPolicy`], [`WindowShape`], validation, hand-off distances `d_k`, [`RingGeometry`] (`D`, `R`) |
//! | [`presets`] | presentation | **PROVISIONAL** tier presets (the M8 ADR decides) |
//! | [`rings`] | presentation | [`ClipmapRings`]: ring extents, centre update with hysteresis, toroidal slots, O(Δ) deltas, finest LOD containing a point |
//! | [`focus`] | simulation | [`FocusPoint`], [`FocusSet`] (sorted by id), exact `i128` squared distances |
//! | [`window`] | simulation | [`SimWindow`] (column window, Square or Circle), chunk membership, Morton-ordered union |
//! | [`morton`] | both | [`ChunkCoord`]: a local chunk key with ADR 0020 §1's Morton `Ord` |
//!
//! ## The camera never enters simulation APIs
//!
//! - **Presentation** (`policy`, `presets`, `rings`): parameters chosen per tier, floats allowed.
//!   Rings follow the view position passed to [`ClipmapRings::update`], never the focus points.
//!   Simulation code must not read them.
//! - **Simulation** (`focus`, `window`): Class I, integer-only. Their functions take focus points,
//!   voxel positions and chunk keys only; no view, camera, ring or `LodPolicy` argument exists in
//!   them, and they import nothing from the presentation modules (a source-scan test checks the
//!   imports).
//! - **Crate graph:** `vx-lod` depends on `vx-core` only (ARCHITECTURE §3), so it can never see a
//!   render, GPU, platform or camera type (ADR 0002 §6, ADR 0003). A test parses this crate's
//!   `Cargo.toml` and fails on any other dependency. The workspace-wide crate-graph test that
//!   simulation crates never depend on `vx-gpu`, `vx-render`, `vx-light`, `vx-platform` or camera
//!   types (ADR 0003 Verification) is not part of this crate.
//!
//! ## Example
//!
//! ```
//! use vx_core::IVec3;
//! use vx_lod::{ClipmapRings, FocusPoint, FocusSet, PROVISIONAL_MID, SimWindow};
//!
//! // Presentation: rings follow the view (the LOD-0 voxel containing the camera).
//! let preset = PROVISIONAL_MID; // PROVISIONAL: q = 1, h = 1 (placeholder), LOD 0-5
//! let mut rings = ClipmapRings::new(&preset.policy, preset.levels, IVec3::ZERO).unwrap();
//! assert_eq!(rings.geometry().reach_chunks(), 43); // D = ceil(42.97)
//! assert_eq!(rings.radius(), 45); // R = D + h + 1
//! let update = rings.update(IVec3::new(5 * 64, 0, 0)); // the view moves 5 LOD-0 chunks
//! assert_eq!(update.levels().len(), 2); // LOD 1 (2 chunks away > h) and LOD 0 moved
//! for _chunk in update.requests() { /* request coarse to fine */ }
//!
//! // Simulation: windows follow focus points, never the camera.
//! let focus = FocusSet::from_points([FocusPoint { id: 7, pos: IVec3::new(10, 0, -10) }]).unwrap();
//! let chunks = SimWindow::DEFAULT.union_chunks(&focus, 0..=7); // world 8 chunks tall
//! assert_eq!(chunks.len(), 61 * 61 * 8);
//! ```
//!
//! The crate contains no `unsafe` code (`#![forbid(unsafe_code)]`).

#![forbid(unsafe_code)]
#![warn(missing_docs)]

pub mod focus;
pub mod morton;
pub mod policy;
pub mod presets;
pub mod rings;
pub mod window;

pub use focus::{DuplicateFocusId, FocusPoint, FocusSet, dist2};
pub use morton::{ChunkCoord, morton_interleave};
pub use policy::{LodPolicy, LodPolicyError, RingGeometry, WindowShape};
pub use presets::{PROVISIONAL_HIGH, PROVISIONAL_LOW, PROVISIONAL_MID, PROVISIONAL_TIER_PRESETS, TierPreset};
pub use rings::{ChunkBox, ClipmapRings, LevelDelta, RingUpdate, view_chunk};
pub use window::{DEFAULT_SIM_WINDOW_HALF_WIDTH_VOX, DEFAULT_SIM_WINDOW_SIDE_VOX, SimWindow, SimWindowShape};

#[cfg(test)]
mod tests {
    /// Dependency names declared in one `[section]` of a manifest (keys before `=`).
    fn section_keys(manifest: &str, section: &str) -> Option<Vec<String>> {
        let mut keys = None;
        let mut inside = false;
        for line in manifest.lines() {
            let line = line.trim();
            if line.starts_with('[') {
                inside = line == section;
                if inside {
                    keys = Some(Vec::new());
                }
                continue;
            }
            if inside && !line.is_empty() && !line.starts_with('#') {
                let key = line.split('=').next().unwrap().trim().to_string();
                keys.as_mut().unwrap().push(key);
            }
        }
        keys
    }

    /// ARCHITECTURE §3: vx-lod's only dependency is vx-core; no dev, build or target-specific
    /// dependencies (so no render, GPU, platform or camera crate can ever be reached).
    #[test]
    fn crate_graph_depends_on_vx_core_only() {
        let manifest = include_str!("../Cargo.toml");
        assert_eq!(section_keys(manifest, "[dependencies]"), Some(vec!["vx-core".to_string()]));
        for line in manifest.lines().map(str::trim) {
            assert!(
                !(line.starts_with('[') && line.contains("dependencies") && line != "[dependencies]"),
                "unexpected dependency table {line}"
            );
        }
        // vx-core itself depends on glam only.
        let core = include_str!("../../vx-core/Cargo.toml");
        assert_eq!(section_keys(core, "[dependencies]"), Some(vec!["glam".to_string()]));
    }

    /// The simulation-side modules import nothing from the presentation-side modules, so no
    /// view, ring or `LodPolicy` value can reach a simulation API.
    #[test]
    fn simulation_modules_do_not_import_presentation_modules() {
        for (name, src) in [("focus.rs", include_str!("focus.rs")), ("window.rs", include_str!("window.rs"))]
        {
            for line in src.lines().map(str::trim) {
                if line.starts_with("//") {
                    continue;
                }
                for forbidden in
                    ["crate::policy", "crate::rings", "crate::presets", "LodPolicy", "ClipmapRings"]
                {
                    assert!(!line.contains(forbidden), "{name} uses {forbidden}: {line}");
                }
            }
        }
    }
}
