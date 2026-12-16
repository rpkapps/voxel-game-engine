//! ADR 0021 §10.4 and §5 (Verification V16): who may read epoch contents.
//!
//! - **Name scan.** No `.rs` file under `crates/` names `EpochRead`, `epoch_read` or
//!   `epoch_reference` unless it lies in an allow-listed crate (`vx-epoch`, `vx-render`,
//!   `vx-light`, `vx-audio-synth`, `vx-audio-prop`, `vx-audio`, `vx-ctl`, `vx-test`, `vxe`). The
//!   names are bare, so `use vx_epoch::*; use epoch_reference::Mirror;` is caught too. A new
//!   crate is denied until it is listed. This file is excluded (it names them as needles).
//! - **`pub use` scan.** No file under `crates/` (`vx-epoch` included) contains a `pub use` whose
//!   path names `PresentationView`, `epoch_view`, `EpochRead`, `epoch_read` or
//!   `epoch_reference`, and neither `vx-epoch` nor `vx-voxel` contains a glob `pub use`.
//! - **Doctest pairing.** A text check cannot see every path (`use self::epoch_read as er;
//!   pub use er::*;` names none of the names), so `src/lib.rs` has compile-fail doctests. Stable
//!   rustdoc does not check their error codes, so a typo would make them pass vacuously: this
//!   test checks that each compile-fail block equals its compiling neighbour except for the
//!   `use` lines. (The nightly toolchain also checks the error code E0599:
//!   `cargo +nightly-2026-12-01 test -p vx-epoch --doc`.)
//! - **Crate graph.** `vx-epoch` depends on `vx-core` and `vx-voxel` only; `vx-voxel` does not
//!   depend on `vx-epoch`.

use std::fs;
use std::path::{Path, PathBuf};

/// Names only the allow-listed crates may contain.
const READ_NAMES: [&str; 3] = ["EpochRead", "epoch_read", "epoch_reference"];

/// Crates allowed to name them (§10.4).
const ALLOWED: [&str; 9] = [
    "vx-epoch",
    "vx-render",
    "vx-light",
    "vx-audio-synth",
    "vx-audio-prop",
    "vx-audio",
    "vx-ctl",
    "vx-test",
    "vxe",
];

/// Names no `pub use` under `crates/` may contain (§5, §10.4).
const NO_PUB_USE: [&str; 5] =
    ["PresentationView", "epoch_view", "EpochRead", "epoch_read", "epoch_reference"];

/// Crates that may contain no glob `pub use`.
const NO_GLOB: [&str; 2] = ["vx-epoch", "vx-voxel"];

/// Result of a scan.
#[derive(Debug, Default)]
struct Scan {
    /// `.rs` files read.
    scanned: usize,
    /// Offending files (relative to `root`), sorted.
    offenders: Vec<PathBuf>,
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()))
        .map(|e| e.expect("dir entry").path())
        .collect();
    entries.sort();
    for p in entries {
        let ft = fs::symlink_metadata(&p).expect("metadata").file_type();
        if ft.is_dir() {
            walk(&p, out);
        } else if ft.is_file() && p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The tokens of a Rust source outside comments, string, raw-string and char literals:
/// identifiers (and numbers) as words, every other non-whitespace character on its own.
/// Lifetimes (`'a`) are not char literals.
fn tokens(src: &str) -> Vec<String> {
    let c: Vec<char> = src.chars().collect();
    let ident = |ch: char| ch.is_alphanumeric() || ch == '_';
    let (mut i, mut out) = (0usize, Vec::new());
    while i < c.len() {
        let next = c.get(i + 1).copied();
        if c[i] == '/' && next == Some('/') {
            while i < c.len() && c[i] != '\n' {
                i += 1;
            }
        } else if c[i] == '/' && next == Some('*') {
            // Block comments nest in Rust.
            let mut depth = 0usize;
            while i < c.len() {
                if c[i] == '/' && c.get(i + 1) == Some(&'*') {
                    depth += 1;
                    i += 2;
                } else if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                    depth -= 1;
                    i += 2;
                    if depth == 0 {
                        break;
                    }
                } else {
                    i += 1;
                }
            }
        } else if c[i] == '"' {
            i += 1;
            while i < c.len() && c[i] != '"' {
                i += if c[i] == '\\' { 2 } else { 1 };
            }
            i += 1;
        } else if c[i] == '\'' && next == Some('\\') {
            // Escaped char literal: quote, backslash, escaped char, then up to the closing quote.
            i += 3;
            while i < c.len() && c[i] != '\'' {
                i += 1;
            }
            i += 1;
        } else if c[i] == '\'' && c.get(i + 2) == Some(&'\'') {
            i += 3;
        } else if ident(c[i]) {
            let start = i;
            while i < c.len() && ident(c[i]) {
                i += 1;
            }
            let word: String = c[start..i].iter().collect();
            // Raw strings: r"..", r#".."#, br"..", with any number of hashes.
            if (word == "r" || word == "br") && matches!(c.get(i), Some('"') | Some('#')) {
                let mut hashes = 0usize;
                while c.get(i) == Some(&'#') {
                    hashes += 1;
                    i += 1;
                }
                if c.get(i) == Some(&'"') {
                    i += 1;
                    loop {
                        if i >= c.len() {
                            break;
                        }
                        if c[i] == '"' && (1..=hashes).all(|h| c.get(i + h) == Some(&'#')) {
                            i += 1 + hashes;
                            break;
                        }
                        i += 1;
                    }
                    continue;
                }
                // `r#ident` (a raw identifier): keep the identifier.
                out.push(word);
                continue;
            }
            out.push(word);
        } else {
            if !c[i].is_whitespace() {
                out.push(c[i].to_string());
            }
            i += 1;
        }
    }
    out
}

/// Every `pub use` statement (also `pub(crate) use` and the like) of a source, as the tokens
/// between `use` and `;`.
fn pub_uses(src: &str) -> Vec<Vec<String>> {
    let t = tokens(src);
    let mut out = Vec::new();
    let mut i = 0;
    while i < t.len() {
        if t[i] == "pub" {
            let mut j = i + 1;
            if t.get(j).is_some_and(|x| x == "(") {
                while j < t.len() && t[j] != ")" {
                    j += 1;
                }
                j += 1;
            }
            if t.get(j).is_some_and(|x| x == "use") {
                let start = j + 1;
                let mut k = start;
                while k < t.len() && t[k] != ";" {
                    k += 1;
                }
                out.push(t[start..k.min(t.len())].to_vec());
                i = k;
                continue;
            }
        }
        i += 1;
    }
    out
}

/// The crate directory name of a file under `crates/`.
fn crate_of<'a>(crates: &Path, f: &'a Path) -> &'a str {
    let rel = f.strip_prefix(crates).expect("under crates/");
    rel.components().next().and_then(|c| c.as_os_str().to_str()).unwrap_or("")
}

/// Files under `root/crates` outside the allowed crates (and not `self_file`) that name one of
/// the read names.
fn scan_names(root: &Path, self_file: &Path) -> Scan {
    let crates = root.join("crates");
    let self_file = fs::canonicalize(self_file).ok();
    let mut files = Vec::new();
    walk(&crates, &mut files);
    let mut s = Scan::default();
    for f in files {
        if ALLOWED.contains(&crate_of(&crates, &f)) {
            continue;
        }
        if self_file.is_some() && fs::canonicalize(&f).ok() == self_file {
            continue;
        }
        s.scanned += 1;
        let text = fs::read_to_string(&f).unwrap_or_else(|e| panic!("read {}: {e}", f.display()));
        if READ_NAMES.iter().any(|n| text.contains(n)) {
            s.offenders.push(f.strip_prefix(root).unwrap().to_path_buf());
        }
    }
    s
}

/// Files under `root/crates` (except `self_file`) with a `pub use` naming one of
/// [`NO_PUB_USE`], or, in a [`NO_GLOB`] crate, a glob `pub use`.
fn scan_pub_uses(root: &Path, self_file: &Path) -> Scan {
    let crates = root.join("crates");
    let self_file = fs::canonicalize(self_file).ok();
    let mut files = Vec::new();
    walk(&crates, &mut files);
    let mut s = Scan::default();
    for f in files {
        if self_file.is_some() && fs::canonicalize(&f).ok() == self_file {
            continue;
        }
        let krate = crate_of(&crates, &f);
        s.scanned += 1;
        let text = fs::read_to_string(&f).unwrap_or_else(|e| panic!("read {}: {e}", f.display()));
        let bad = pub_uses(&text).iter().any(|u| {
            u.iter().any(|t| NO_PUB_USE.contains(&t.as_str()))
                || (NO_GLOB.contains(&krate) && u.iter().any(|t| t == "*"))
        });
        if bad {
            s.offenders.push(f.strip_prefix(root).unwrap().to_path_buf());
        }
    }
    s
}

fn root_and_self() -> (PathBuf, PathBuf) {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest.join("../..");
    let self_file = manifest.join(file!().trim_start_matches("crates/vx-epoch/"));
    assert!(self_file.exists(), "self file {}", self_file.display());
    assert!(root.join("crates/vx-core/src/lib.rs").exists(), "workspace root found");
    (root, self_file)
}

/// V16: no crate outside the allow-list names `EpochRead`, `epoch_read` or `epoch_reference`.
#[test]
fn v16_no_crate_outside_the_allow_list_names_the_read_api() {
    let (root, self_file) = root_and_self();
    // The needles are right: the trait and modules exist under these names.
    let lib = fs::read_to_string(root.join("crates/vx-epoch/src/lib.rs")).unwrap();
    assert!(lib.contains("pub mod epoch_read;") && lib.contains("pub mod epoch_reference;"));
    let read = fs::read_to_string(root.join("crates/vx-epoch/src/epoch_read.rs")).unwrap();
    assert!(read.contains("pub trait EpochRead"));
    let s = scan_names(&root, &self_file);
    assert!(s.scanned > 0);
    assert!(s.offenders.is_empty(), "files outside the allow-list name the read API: {:?}", s.offenders);
}

/// V16: no `pub use` under `crates/` names the five names, and `vx-epoch` / `vx-voxel` have no
/// glob `pub use`.
#[test]
fn v16_no_pub_use_re_exports_the_read_api_or_the_view() {
    let (root, self_file) = root_and_self();
    let s = scan_pub_uses(&root, &self_file);
    assert!(s.scanned > 0);
    assert!(s.offenders.is_empty(), "pub use re-exports: {:?}", s.offenders);
    // The lexer sees vx-epoch's real re-exports (an empty result is not a lexer failure).
    let lib = fs::read_to_string(root.join("crates/vx-epoch/src/lib.rs")).unwrap();
    let uses = pub_uses(&lib);
    assert!(uses.iter().any(|u| u.iter().any(|t| t == "EpochProducer")), "{uses:?}");
    assert!(uses.iter().any(|u| u.iter().any(|t| t == "LogicalEntry")), "{uses:?}");
}

/// The scanners flag planted files: names outside the allow-list (a new crate is denied), `pub
/// use` re-exports by name anywhere, globs in vx-epoch / vx-voxel; comments and strings are
/// ignored.
#[test]
fn v16_scanners_flag_planted_files() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("vx_epoch_access_scan_fixture");
    let _ = fs::remove_dir_all(&root);
    let write = |rel: &str, text: &str| {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    };
    write("crates/vx-epoch/src/lib.rs", "pub mod epoch_read;\npub use merge::{fold, merge};\n");
    write("crates/vx-epoch/src/a.rs", "pub use epoch_read::EpochRead as _;\n");
    write("crates/vx-epoch/src/b.rs", "use self::epoch_read as er;\npub use er::*;\n");
    write("crates/vx-render/src/lib.rs", "use vx_epoch::epoch_read::EpochRead;\n");
    write("crates/vx-sim/src/lib.rs", "use vx_epoch::*;\nuse epoch_reference::Mirror;\n");
    write(
        "crates/vx-newcrate/src/lib.rs",
        "fn f(e: &vx_epoch::Epoch) { let _ = <vx_epoch::Epoch as EpochRead>::digest(e); }\n",
    );
    write("crates/vx-world/src/lib.rs", "pub use vx_voxel::epoch_view::PresentationView;\n");
    write("crates/vx-voxel/src/lib.rs", "pub use key::*;\n");
    write(
        "crates/vx-clean/src/lib.rs",
        "// EpochRead in a comment is still a name\npub use x::*; // glob outside the two crates\n",
    );
    write(
        "crates/vx-test/tests/scan.rs",
        "use vx_epoch::epoch_read::EpochRead;\npub use epoch_read::EpochRead;\n",
    );
    let self_file = root.join("crates/vx-test/tests/scan.rs");
    let names = scan_names(&root, &self_file);
    let want: Vec<PathBuf> =
        ["crates/vx-clean/src/lib.rs", "crates/vx-newcrate/src/lib.rs", "crates/vx-sim/src/lib.rs"]
            .iter()
            .map(PathBuf::from)
            .collect();
    assert_eq!(names.offenders, want, "the name scan is textual: a comment counts");
    let uses = scan_pub_uses(&root, &self_file);
    let want: Vec<PathBuf> = [
        "crates/vx-epoch/src/a.rs",
        "crates/vx-epoch/src/b.rs",
        "crates/vx-voxel/src/lib.rs",
        "crates/vx-world/src/lib.rs",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    assert_eq!(uses.offenders, want);
    let _ = fs::remove_dir_all(&root);
}

/// The fenced code blocks of a doc comment (`//!` lines), as (info string, body lines).
fn doc_blocks(src: &str) -> Vec<(String, Vec<String>)> {
    let mut out = Vec::new();
    let mut cur: Option<(String, Vec<String>)> = None;
    for line in src.lines() {
        let Some(doc) = line.trim_start().strip_prefix("//!") else { continue };
        let doc = doc.strip_prefix(' ').unwrap_or(doc);
        if let Some(info) = doc.strip_prefix("```") {
            match cur.take() {
                Some(b) => out.push(b),
                None => cur = Some((info.to_string(), Vec::new())),
            }
        } else if let Some(b) = cur.as_mut() {
            b.1.push(doc.to_string());
        }
    }
    out
}

/// V16: each compile-fail doctest of `src/lib.rs` sits beside a compiling doctest that differs
/// only in its `use` lines, and the compile-fail ones import by glob only.
#[test]
fn v16_compile_fail_doctests_are_paired_with_compiling_ones() {
    let (root, _) = root_and_self();
    let lib = fs::read_to_string(root.join("crates/vx-epoch/src/lib.rs")).unwrap();
    let blocks = doc_blocks(&lib);
    let body = |b: &[String]| b.iter().filter(|l| !l.starts_with("use ")).cloned().collect::<Vec<_>>();
    let mut pairs = 0;
    for (i, (info, lines)) in blocks.iter().enumerate() {
        if !info.starts_with("compile_fail") {
            continue;
        }
        assert_eq!(info, "compile_fail,E0599");
        assert!(lines.iter().filter(|l| l.starts_with("use ")).all(|l| l.ends_with("::*;")), "{lines:?}");
        let (next_info, next) = &blocks[i + 1];
        assert!(next_info.is_empty(), "the next block compiles");
        assert_eq!(body(lines), body(next), "same code apart from the imports");
        assert!(
            next.iter()
                .any(|l| l.contains("epoch_read::EpochRead") || l.contains("epoch_view::PresentationView"))
        );
        pairs += 1;
    }
    assert_eq!(pairs, 2);
}

/// The keys of a manifest section (`[dependencies]` etc.); `None` if the section is absent.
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
            keys.as_mut().unwrap().push(line.split('=').next().unwrap().trim().to_string());
        }
    }
    keys
}

/// §10.3, ARCHITECTURE §3: vx-epoch depends on vx-core and vx-voxel only (no other dependency
/// table), and vx-voxel names no vx-epoch crate (acyclic, ADR 0003 §2 rule 1).
#[test]
fn crate_graph_vx_core_and_vx_voxel_only() {
    let manifest = include_str!("../Cargo.toml");
    assert_eq!(
        section_keys(manifest, "[dependencies]"),
        Some(vec!["vx-core".to_string(), "vx-voxel".to_string()])
    );
    for line in manifest.lines().map(str::trim) {
        assert!(
            !(line.starts_with('[') && line.contains("dependencies") && line != "[dependencies]"),
            "unexpected dependency table {line}"
        );
    }
    let voxel = include_str!("../../vx-voxel/Cargo.toml");
    assert_eq!(section_keys(voxel, "[dependencies]"), Some(vec!["vx-core".to_string()]));
    assert!(!voxel.contains("vx-epoch"));
}
