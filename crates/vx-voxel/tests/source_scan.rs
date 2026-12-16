//! ADR 0020 §8: the `PresentationDelta` accessor is for `vx-epoch` only. Rust visibility cannot
//! restrict a `pub fn` to one crate, so this source scan fails if any `.rs` file under `crates/`
//! outside `crates/vx-voxel` and `crates/vx-epoch` names the accessor. The scanning test excludes
//! its own file, and new crates are covered without editing the test. It lives in `vx-voxel`
//! until `vx-test` exists (M2).

use std::fs;
use std::path::{Path, PathBuf};

/// The accessor's name, assembled so that this file does not contain it as one token.
fn accessor() -> String {
    ["for", "vx", "epoch", "only"].join("_")
}

/// Crates allowed to name the accessor.
const ALLOWED: [&str; 2] = ["vx-voxel", "vx-epoch"];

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

/// Scans every `.rs` file under `root/crates` except those of the allowed crates and
/// `self_file`, and returns the files that name the accessor.
fn scan(root: &Path, self_file: &Path) -> Scan {
    let crates = root.join("crates");
    let self_file = fs::canonicalize(self_file).ok();
    let mut files = Vec::new();
    walk(&crates, &mut files);
    let needle = accessor();
    let mut s = Scan::default();
    for f in files {
        let rel = f.strip_prefix(&crates).expect("under crates/");
        let krate = rel.components().next().and_then(|c| c.as_os_str().to_str()).unwrap_or("");
        if ALLOWED.contains(&krate) {
            continue;
        }
        if self_file.is_some() && fs::canonicalize(&f).ok() == self_file {
            continue;
        }
        s.scanned += 1;
        let text = fs::read_to_string(&f).unwrap_or_else(|e| panic!("read {}: {e}", f.display()));
        if text.contains(&needle) {
            s.offenders.push(f.strip_prefix(root).unwrap().to_path_buf());
        }
    }
    s
}

#[test]
fn no_crate_outside_vx_voxel_and_vx_epoch_names_the_accessor() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let self_file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join(file!().trim_start_matches("crates/vx-voxel/"));
    assert!(root.join("crates/vx-core/src/lib.rs").exists(), "workspace root found");
    // The accessor really exists in vx-voxel (so the needle is right).
    let report = fs::read_to_string(root.join("crates/vx-voxel/src/report.rs")).unwrap();
    assert!(report.contains(&format!("pub fn {}(", accessor())));
    let s = scan(&root, &self_file);
    assert!(s.scanned > 0, "the scan read files outside the allowed crates");
    assert!(s.offenders.is_empty(), "files outside vx-voxel / vx-epoch name the accessor: {:?}", s.offenders);
}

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
    let _ = fs::remove_dir_all(&root);
}
