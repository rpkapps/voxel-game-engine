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
//!   them, and they import nothing from the presentation modules. A source-scan test (a small
//!   lexer over their production code and `morton`'s) checks that no presentation module or type,
//!   no camera, no floating point and no hash container is named there.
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
mod review_tests;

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

    /// What a Rust source contains outside comments, string literals and char literals:
    /// identifiers and numeric literals, plus whether any numeric literal is a float.
    ///
    /// A deliberately small lexer for the source-scan tests below. Lifetimes (`'a`) are not char
    /// literals; a number right after `.` is a tuple index (`t.0.1`), not a float.
    fn code_tokens(src: &str) -> (Vec<String>, bool) {
        let c: Vec<char> = src.chars().collect();
        let (mut i, mut idents, mut has_float) = (0, Vec::new(), false);
        let ident_char = |ch: char| ch.is_ascii_alphanumeric() || ch == '_';
        while i < c.len() {
            let next = c.get(i + 1).copied();
            if c[i] == '/' && next == Some('/') {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            } else if c[i] == '/' && next == Some('*') {
                i += 2;
                while i + 1 < c.len() && !(c[i] == '*' && c[i + 1] == '/') {
                    i += 1;
                }
                i += 2;
            } else if c[i] == '"' {
                i += 1;
                while i < c.len() && c[i] != '"' {
                    i += if c[i] == '\\' { 2 } else { 1 };
                }
                i += 1;
            } else if c[i] == '\'' && next == Some('\\') {
                i += 2;
                while i < c.len() && c[i] != '\'' {
                    i += 1;
                }
                i += 1;
            } else if c[i] == '\'' && c.get(i + 2) == Some(&'\'') {
                i += 3;
            } else if c[i].is_ascii_digit() {
                let tuple_index = i > 0 && c[i - 1] == '.';
                let start = i;
                while i < c.len() && ident_char(c[i]) {
                    i += 1;
                }
                let mut lit: String = c[start..i].iter().collect();
                if !tuple_index && c.get(i) == Some(&'.') && c.get(i + 1).is_some_and(|d| d.is_ascii_digit())
                {
                    i += 1;
                    while i < c.len() && ident_char(c[i]) {
                        i += 1;
                    }
                    lit = c[start..i].iter().collect();
                }
                let radix_prefixed = lit.starts_with("0x") || lit.starts_with("0b") || lit.starts_with("0o");
                if !tuple_index
                    && (lit.contains('.')
                        || lit.ends_with("f32")
                        || lit.ends_with("f64")
                        || (!radix_prefixed && lit.contains(['e', 'E'])))
                {
                    has_float = true;
                }
            } else if ident_char(c[i]) {
                let start = i;
                while i < c.len() && ident_char(c[i]) {
                    i += 1;
                }
                idents.push(c[start..i].iter().collect());
            } else {
                i += 1;
            }
        }
        (idents, has_float)
    }

    /// Identifiers the simulation-side (Class I) modules must not use: the presentation modules
    /// and their types, the camera, floating-point types, and hash containers.
    const CLASS_I_FORBIDDEN: [&str; 21] = [
        "policy",
        "rings",
        "presets",
        "LodPolicy",
        "LodPolicyError",
        "WindowShape",
        "RingGeometry",
        "ClipmapRings",
        "RingUpdate",
        "LevelDelta",
        "ChunkBox",
        "TierPreset",
        "view_chunk",
        "camera",
        "Camera",
        "f32",
        "f64",
        "HashMap",
        "HashSet",
        "FxHashMap",
        "FxHashSet",
    ];

    fn class_i_violations(src: &str) -> Vec<String> {
        let (idents, has_float) = code_tokens(src);
        let mut bad: Vec<String> =
            idents.into_iter().filter(|t| CLASS_I_FORBIDDEN.contains(&t.as_str())).collect();
        if has_float {
            bad.push("float literal".to_string());
        }
        bad
    }

    /// The production code (everything before the first `#[cfg(test)]`) of the simulation-side
    /// modules (`focus`, `window`) and of the shared `morton` module imports and names nothing
    /// from the presentation-side modules (so no view, ring or `LodPolicy` value can reach a
    /// simulation API), and uses no floating point and no hash containers (Class I). Their test
    /// modules may use floats (for example `Rng::chance`).
    ///
    /// Comments, strings and char literals are skipped by a small lexer, so grouped or relative
    /// imports (`use crate::{policy::X}`, `use super::rings`) are caught; the earlier line-based
    /// scan (`line.contains("crate::policy")`) missed both.
    #[test]
    fn simulation_modules_do_not_import_presentation_modules() {
        for (name, src) in [
            ("focus.rs", include_str!("focus.rs")),
            ("window.rs", include_str!("window.rs")),
            ("morton.rs", include_str!("morton.rs")),
        ] {
            let production = src.split("#[cfg(test)]").next().unwrap();
            assert!(production.len() > 1000 && production.contains("pub "), "{name}");
            assert_eq!(class_i_violations(production), Vec::<String>::new(), "{name}");
        }
    }

    /// The scanner itself: it flags what the old line scan missed and ignores comments,
    /// strings, lifetimes, ranges and tuple indices.
    #[test]
    fn source_scanner_catches_evasions_and_ignores_non_code() {
        let flagged = [
            ("use crate::{morton::ChunkCoord, policy::CHUNK_SHIFT};", "policy"),
            ("use super::rings::view_chunk;", "rings"),
            ("use crate :: presets;", "presets"),
            ("fn f(p: crate::LodPolicy) {}", "LodPolicy"),
            ("impl<'a> X for &'a Y { fn f() -> f64 { 0 } }", "f64"),
            ("let x = 1.5;", "float literal"),
            ("let x = 2e3;", "float literal"),
            ("let x = 7f32;", "float literal"),
            ("let m: HashMap<u8, u8>;", "HashMap"),
        ];
        for (src, what) in flagged {
            assert!(
                class_i_violations(src).iter().any(|v| v == what),
                "{src}: {:?}",
                class_i_violations(src)
            );
        }
        let clean = [
            "// f64 and crate::policy in a comment\nlet a = 1;",
            "/* LodPolicy */ let b = 2;",
            r#"let s = "policy rings f64 1.5";"#,
            "let c = '\"'; let d = '\\''; let e = 'x';",
            "for i in 0..64 {} let t = p.0.1; let h = 0x1e5; let r = 1..=2;",
            "impl<'a> IntoIterator for &'a FocusSet {}",
        ];
        for src in clean {
            assert_eq!(class_i_violations(src), Vec::<String>::new(), "{src}");
        }
    }
}
