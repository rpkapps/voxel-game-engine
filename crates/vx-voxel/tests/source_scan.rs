//! ADR 0020 §8 and ADR 0021 §5, §10.4 (V16): presentation-only names stay with `vx-epoch`.
//!
//! - The `PresentationDelta` accessor, the trait `PresentationView` and its module `epoch_view`
//!   are for `vx-epoch` only. Rust visibility cannot restrict a `pub` item to one crate, so this
//!   source scan fails if any `.rs` file under `crates/` outside `crates/vx-voxel` and
//!   `crates/vx-epoch` names one of them (bare names, so a glob import followed by
//!   `use epoch_view::PresentationView` is caught too).
//! - No `.rs` file under `crates/` (allowed crates included) may contain a `pub use` whose path
//!   names `PresentationView` or `epoch_view`, and `vx-voxel` may contain no glob `pub use`
//!   (`pub use ...::*`): either would let `use vx_voxel::*` bring the trait into scope.
//!
//! The scanning test excludes its own file, and new crates are covered without editing the test.
//! It lives in `vx-voxel` until `vx-test` exists (M2).

use std::fs;
use std::path::{Path, PathBuf};

/// The accessor's name, assembled so that this file does not contain it as one token.
fn accessor() -> String {
    ["for", "vx", "epoch", "only"].join("_")
}

/// The bare names only the allowed crates may contain: the accessor, the trait and its module.
fn needles() -> [String; 3] {
    [accessor(), "PresentationView".to_string(), "epoch_view".to_string()]
}

/// Names no `pub use` anywhere under `crates/` may contain (ADR 0021 §5).
const NO_PUB_USE: [&str; 2] = ["PresentationView", "epoch_view"];

/// Crates allowed to name the accessor, the trait and its module.
const ALLOWED: [&str; 2] = ["vx-voxel", "vx-epoch"];

/// Result of a scan.
#[derive(Debug, Default)]
struct Scan {
    /// `.rs` files read.
    scanned: usize,
    /// Offending files (relative to `root`), sorted.
    offenders: Vec<PathBuf>,
}

/// The `.rs` files under `dir`, and every symlink (file or directory), which is not followed: a
/// symlinked module would bring code the scans do not read, so a symlink is an offender.
fn walk(dir: &Path, out: &mut Vec<PathBuf>, links: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("read_dir {}: {e}", dir.display()))
        .map(|e| e.expect("dir entry").path())
        .collect();
    entries.sort();
    for p in entries {
        let ft = fs::symlink_metadata(&p).expect("metadata").file_type();
        if ft.is_symlink() {
            links.push(p);
        } else if ft.is_dir() {
            walk(&p, out, links);
        } else if ft.is_file() && p.extension().is_some_and(|x| x == "rs") {
            out.push(p);
        }
    }
}

/// The crate directory name of a file under `crates/`.
fn crate_of<'a>(crates: &Path, f: &'a Path) -> &'a str {
    let rel = f.strip_prefix(crates).expect("under crates/");
    rel.components().next().and_then(|c| c.as_os_str().to_str()).unwrap_or("")
}

/// Whether a source brings in code from a file the scans do not read (review finding): an
/// `include!` whose argument is not one string literal naming a `.rs` file of the same crate (a
/// non-`.rs` file, a file of another crate or outside `crates/`, or generated code such as
/// `concat!(env!("OUT_DIR"), ..)`), or a `path = ".."` inside an attribute (`#[path]`, also in
/// `cfg_attr`) that does likewise. Paths resolve against the source's directory.
fn hidden_code(crates: &Path, f: &Path, text: &str) -> bool {
    let t = tokens(text);
    let dir = f.parent().expect("a file has a directory");
    let home = fs::canonicalize(crates.join(crate_of(crates, f))).ok();
    let same_crate_rs = |tok: Option<&String>| -> bool {
        let Some(lit) = tok.and_then(|s| s.strip_prefix('"')).and_then(|s| s.strip_suffix('"')) else {
            return false;
        };
        let target = fs::canonicalize(dir.join(lit)).ok();
        lit.ends_with(".rs")
            && fs::symlink_metadata(dir.join(lit)).is_ok_and(|m| m.file_type().is_file())
            && matches!((&target, &home), (Some(t), Some(h)) if t.starts_with(h))
    };
    // Attribute token ranges: `#` [`!`] `[` ... the matching `]`.
    let mut in_attr = vec![false; t.len()];
    let mut i = 0;
    while i < t.len() {
        let open = if t[i] == "#" && t.get(i + 1).is_some_and(|x| x == "[") {
            Some(i + 1)
        } else if t[i] == "#"
            && t.get(i + 1).is_some_and(|x| x == "!")
            && t.get(i + 2).is_some_and(|x| x == "[")
        {
            Some(i + 2)
        } else {
            None
        };
        if let Some(o) = open {
            let mut depth = 0usize;
            let mut j = o;
            while j < t.len() {
                match t[j].as_str() {
                    "[" => depth += 1,
                    "]" => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    _ => {}
                }
                in_attr[j] = true;
                j += 1;
            }
            i = j;
        }
        i += 1;
    }
    for i in 0..t.len() {
        if t[i] == "include" && t.get(i + 1).is_some_and(|x| x == "!") {
            let ok = t.get(i + 2).is_some_and(|x| matches!(x.as_str(), "(" | "[" | "{"))
                && same_crate_rs(t.get(i + 3))
                && t.get(i + 4).is_some_and(|x| matches!(x.as_str(), ")" | "]" | "}"));
            if !ok {
                return true;
            }
        }
        if in_attr[i]
            && t[i] == "path"
            && t.get(i + 1).is_some_and(|x| x == "=")
            && !same_crate_rs(t.get(i + 2))
        {
            return true;
        }
    }
    false
}

/// Scans every `.rs` file under `root/crates` except those of the allowed crates and
/// `self_file`, and returns the files that name the accessor, the trait or its module.
fn scan(root: &Path, self_file: &Path) -> Scan {
    let crates = root.join("crates");
    let self_file = fs::canonicalize(self_file).ok();
    let (mut files, mut links) = (Vec::new(), Vec::new());
    walk(&crates, &mut files, &mut links);
    let needles = needles();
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
        if needles.iter().any(|n| text.contains(n.as_str())) || hidden_code(&crates, &f, &text) {
            s.offenders.push(f.strip_prefix(root).unwrap().to_path_buf());
        }
    }
    for l in links {
        if !ALLOWED.contains(&crate_of(&crates, &l)) {
            s.offenders.push(l.strip_prefix(root).unwrap().to_path_buf());
        }
    }
    s.offenders.sort();
    s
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
            // A string literal is one token: its text between the quotes, quotes included, so
            // that it never equals an identifier or a punctuation token.
            let start = i;
            i += 1;
            while i < c.len() && c[i] != '"' {
                i += if c[i] == '\\' { 2 } else { 1 };
            }
            i += 1;
            out.push(c[start..i.min(c.len())].iter().collect());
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

/// Files under `root/crates` (except `self_file`) with a `pub use` naming one of `names`, and
/// files under `root/crates/<glob_crate>` for each `glob_crates` entry with a glob `pub use`.
fn scan_pub_uses(root: &Path, self_file: &Path, names: &[&str], glob_crates: &[&str]) -> Scan {
    let crates = root.join("crates");
    let self_file = fs::canonicalize(self_file).ok();
    let (mut files, mut links) = (Vec::new(), Vec::new());
    walk(&crates, &mut files, &mut links);
    let mut s = Scan::default();
    for f in files {
        if self_file.is_some() && fs::canonicalize(&f).ok() == self_file {
            continue;
        }
        let krate = crate_of(&crates, &f);
        s.scanned += 1;
        let text = fs::read_to_string(&f).unwrap_or_else(|e| panic!("read {}: {e}", f.display()));
        let bad = pub_uses(&text).iter().any(|u| {
            u.iter().any(|t| names.contains(&t.as_str()))
                || (glob_crates.contains(&krate) && u.iter().any(|t| t == "*"))
        });
        if bad || hidden_code(&crates, &f, &text) {
            s.offenders.push(f.strip_prefix(root).unwrap().to_path_buf());
        }
    }
    s.offenders.extend(links.iter().map(|l| l.strip_prefix(root).unwrap().to_path_buf()));
    s.offenders.sort();
    s
}

/// ADR 0020 §8, ADR 0021 §5 (V16): no file outside `vx-voxel` and `vx-epoch` names the accessor,
/// `PresentationView` or `epoch_view`.
#[test]
fn no_crate_outside_vx_voxel_and_vx_epoch_names_the_accessor() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let self_file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(file!().trim_start_matches("crates/vx-voxel/"));
    assert!(root.join("crates/vx-core/src/lib.rs").exists(), "workspace root found");
    // The accessor really exists in vx-voxel (so the needle is right).
    let report = fs::read_to_string(root.join("crates/vx-voxel/src/report.rs")).unwrap();
    assert!(report.contains(&format!("pub fn {}(", accessor())));
    let view = fs::read_to_string(root.join("crates/vx-voxel/src/epoch_view.rs")).unwrap();
    assert!(view.contains("pub trait PresentationView"));
    let lib = fs::read_to_string(root.join("crates/vx-voxel/src/lib.rs")).unwrap();
    assert!(lib.contains("pub mod epoch_view;"));
    let s = scan(&root, &self_file);
    assert!(s.scanned > 0, "the scan read files outside the allowed crates");
    assert!(
        s.offenders.is_empty(),
        "files outside vx-voxel / vx-epoch name the accessor, the trait or its module: {:?}",
        s.offenders
    );
}

/// ADR 0021 §5, §10.4 (V16): no `pub use` under `crates/` names `PresentationView` or
/// `epoch_view`, and `vx-voxel` has no glob `pub use`.
#[test]
fn no_pub_use_re_exports_the_presentation_view() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let self_file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(file!().trim_start_matches("crates/vx-voxel/"));
    let s = scan_pub_uses(&root, &self_file, &NO_PUB_USE, &["vx-voxel"]);
    assert!(s.scanned > 0);
    assert!(s.offenders.is_empty(), "pub use re-exports the presentation view: {:?}", s.offenders);
    // The lexer sees vx-voxel's real re-exports (so an empty result is not a lexer failure).
    let lib = fs::read_to_string(root.join("crates/vx-voxel/src/lib.rs")).unwrap();
    let uses = pub_uses(&lib);
    assert!(uses.iter().any(|u| u.iter().any(|t| t == "LogicalEntry")), "{uses:?}");
    assert!(uses.iter().all(|u| !u.iter().any(|t| t == "*")));
}

/// The `pub use` scan flags re-exports by name and globs in the listed crates only, and ignores
/// comments, strings and raw strings.
#[test]
fn pub_use_scan_flags_planted_re_exports() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("vx_voxel_pub_use_scan_fixture");
    let _ = fs::remove_dir_all(&root);
    let write = |rel: &str, text: &str| {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    };
    write("crates/vx-voxel/src/lib.rs", "pub mod epoch_view;\npub use entry::{ChunkEntry, LogicalEntry};\n");
    write("crates/vx-voxel/src/a.rs", "pub use crate::epoch_view::PresentationView as _;\n");
    write("crates/vx-voxel/src/b.rs", "pub use self::key::*;\n");
    write("crates/vx-voxel/src/c.rs", "pub(crate) use super::epoch_view;\n");
    write("crates/vx-epoch/src/lib.rs", "pub use vx_voxel::epoch_view::{self as v};\n");
    write("crates/vx-epoch/src/glob.rs", "pub use self::x::*; // glob outside vx-voxel: not this scan's\n");
    write("crates/vx-foo/src/lib.rs", "pub use vx_voxel::{epoch_view::PresentationView};\n");
    write(
        "crates/vx-clean/src/lib.rs",
        "// pub use epoch_view::PresentationView;\n/* pub use x::*; */\nconst S: &str = \"pub use epoch_view;\";\n\
         const R: &str = r#\"pub use epoch_view::*;\"#;\nuse vx_voxel::epoch_view::PresentationView;\n\
         fn f<'a>(c: char) -> bool { c == '\\'' || c == '\"' }\npub use vx_voxel::LogicalEntry;\n",
    );
    write("crates/vx-test/tests/scan.rs", "pub use epoch_view::PresentationView;\n");
    let self_file = root.join("crates/vx-test/tests/scan.rs");
    let s = scan_pub_uses(&root, &self_file, &NO_PUB_USE, &["vx-voxel"]);
    let want: Vec<PathBuf> = [
        "crates/vx-epoch/src/lib.rs",
        "crates/vx-foo/src/lib.rs",
        "crates/vx-voxel/src/a.rs",
        "crates/vx-voxel/src/b.rs",
        "crates/vx-voxel/src/c.rs",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    assert_eq!(s.offenders, want);
    assert_eq!(s.scanned, 8, "every file but the self file");
    let _ = fs::remove_dir_all(&root);
}

/// The name scan flags planted files outside the allowed crates, for each of the three names.
#[test]
fn scan_flags_a_planted_file_in_a_fixture_tree() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("vx_voxel_source_scan_fixture");
    let _ = fs::remove_dir_all(&root);
    let needle = accessor();
    let write = |rel: &str, text: &str| {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    };
    let call = format!("fn f(d: &PresentationDelta) {{ let _ = d.{needle}(); }}\n");
    write("crates/vx-voxel/src/report.rs", &format!("pub fn {needle}() {{}}\n"));
    write("crates/vx-epoch/src/lib.rs", &call);
    write("crates/vx-foo/src/lib.rs", &call);
    write("crates/vx-baz/src/deep/nested/mod.rs", &call);
    write("crates/vx-voxel-extra/src/lib.rs", &call);
    write("crates/vx-clean/src/lib.rs", "pub fn g() {}\n");
    write("crates/vx-bar/README.md", &call);
    write("crates/vx-test/tests/scan.rs", &call);
    let self_file = root.join("crates/vx-test/tests/scan.rs");
    let s = scan(&root, &self_file);
    let want: Vec<PathBuf> = [
        "crates/vx-baz/src/deep/nested/mod.rs",
        "crates/vx-foo/src/lib.rs",
        "crates/vx-voxel-extra/src/lib.rs",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    assert_eq!(s.offenders, want);
    assert_eq!(s.scanned, 4, "vx-foo, vx-baz, vx-voxel-extra, vx-clean (README and the self file skipped)");
    // Without the self-file exclusion, the scanning file itself is flagged.
    let s = scan(&root, &root.join("does-not-exist.rs"));
    assert!(s.offenders.contains(&PathBuf::from("crates/vx-test/tests/scan.rs")));
    // The trait and module names are caught too, as bare names.
    write("crates/vx-trait/src/lib.rs", "use vx_voxel::*;\nuse epoch_view::PresentationView;\n");
    write("crates/vx-module/src/lib.rs", "fn f() { let _ = vx_voxel::epoch_view::N2_IN_MORTON_ORDER; }\n");
    write("crates/vx-epoch/src/view.rs", "use vx_voxel::epoch_view::PresentationView;\n");
    let s = scan(&root, &self_file);
    assert!(s.offenders.contains(&PathBuf::from("crates/vx-trait/src/lib.rs")));
    assert!(s.offenders.contains(&PathBuf::from("crates/vx-module/src/lib.rs")));
    assert!(!s.offenders.iter().any(|p| p.starts_with("crates/vx-epoch")));
    let _ = fs::remove_dir_all(&root);
}

/// Review finding (V16 evasion): code can reach a crate from files the scans do not read: a
/// non-`.rs` file pulled in by `include!` or a `path` attribute, generated code under `OUT_DIR`,
/// an `include!` of an allowed crate's file, or a symlinked module. Each of these is an offender
/// of the name scan and of the `pub use` scan; a literal `include!` or `path` of a `.rs` file of
/// the same crate is not (that file is scanned itself), nor are `include_str!`, comments and
/// strings.
#[test]
fn scans_see_through_include_path_and_symlinks() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("vx_voxel_source_scan_hidden");
    let _ = fs::remove_dir_all(&root);
    let write = |rel: &str, text: &str| {
        let p = root.join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    };
    let reader = "use vx_voxel::epoch_view::PresentationView;\n";
    write("crates/vx-voxel/src/view_impl.rs", reader);
    write("crates/vx-a/src/lib.rs", "include!(\"reader.txt\");\n");
    write("crates/vx-a/src/reader.txt", reader);
    write("crates/vx-b/src/lib.rs", "#[path = \"reader.inc\"]\nmod reader;\n");
    write("crates/vx-b/src/reader.inc", reader);
    write("crates/vx-c/src/lib.rs", "include!(concat!(env!(\"OUT_DIR\"), \"/gen.rs\"));\n");
    write("crates/vx-d/src/lib.rs", "include!(\"../../vx-voxel/src/view_impl.rs\");\n");
    write("outside/reader.rs", reader);
    write("crates/vx-e/src/lib.rs", "mod reader;\n");
    write(
        "crates/vx-f/src/lib.rs",
        "#[cfg_attr(unix, path = \"../../../outside/reader.rs\")]\nmod reader;\n",
    );
    write("crates/vx-voxel/src/hidden.rs", "include!(\"reexport.txt\");\n");
    write("crates/vx-voxel/src/reexport.txt", "pub use epoch_view::PresentationView as _;\n");
    write(
        "crates/vx-ok/src/lib.rs",
        "include!(\"table.rs\");\n#[path = \"imp_unix.rs\"]\nmod imp;\nconst T: &str = include_str!(\"data.txt\");\n\
         // include!(\"reader.txt\");\nconst S: &str = \"include!(\\\"reader.txt\\\")\";\nfn f() { let path = \"x.txt\"; }\n",
    );
    write("crates/vx-ok/src/table.rs", "const X: u8 = 1;\n");
    write("crates/vx-ok/src/imp_unix.rs", "pub fn g() {}\n");
    write("crates/vx-ok/src/data.txt", reader);
    let link = root.join("crates/vx-e/src/reader.rs");
    #[cfg(unix)]
    std::os::unix::fs::symlink(root.join("outside/reader.rs"), &link).unwrap();
    #[cfg(not(unix))]
    fs::write(&link, "include!(\"../../../outside/reader.rs\");\n").unwrap();
    let self_file = root.join("crates/vx-test/tests/scan.rs");
    let s = scan(&root, &self_file);
    let want: Vec<PathBuf> = [
        "crates/vx-a/src/lib.rs",
        "crates/vx-b/src/lib.rs",
        "crates/vx-c/src/lib.rs",
        "crates/vx-d/src/lib.rs",
        "crates/vx-e/src/reader.rs",
        "crates/vx-f/src/lib.rs",
    ]
    .iter()
    .map(PathBuf::from)
    .collect();
    assert_eq!(s.offenders, want, "hidden code outside vx-voxel and vx-epoch");
    let u = scan_pub_uses(&root, &self_file, &NO_PUB_USE, &["vx-voxel"]);
    assert!(u.offenders.contains(&PathBuf::from("crates/vx-voxel/src/hidden.rs")), "{:?}", u.offenders);
    assert!(!u.offenders.iter().any(|p| p.starts_with("crates/vx-ok")), "{:?}", u.offenders);
    let _ = fs::remove_dir_all(&root);
}
