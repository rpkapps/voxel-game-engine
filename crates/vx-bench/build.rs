//! Captures toolchain facts that a benchmark record must carry (report 07 §6.2 `Toolchain`):
//! the `rustc -V` string, the cargo profile, the opt-level, the target triple, the `-C target-cpu`
//! value and the enabled target features. They are passed to the library as `rustc-env`
//! variables and read with `env!`.
//!
//! The target-feature list is the one cargo computed for this crate (`CARGO_CFG_TARGET_FEATURE`);
//! RUSTFLAGS apply uniformly to every crate of one cargo invocation, so it equals the list of the
//! benchmark binary that links this library. The library additionally checks the AVX-512 features
//! with `cfg!(target_feature = ...)`, which cannot be stale.

use std::env;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=RUSTFLAGS");
    println!("cargo:rerun-if-env-changed=CARGO_ENCODED_RUSTFLAGS");
    println!("cargo:rerun-if-env-changed=CARGO_BUILD_RUSTFLAGS");

    let rustc = env::var("RUSTC").unwrap_or_else(|_| "rustc".to_string());
    let rustc_version = Command::new(&rustc)
        .arg("-V")
        .output()
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .unwrap_or_else(|| "unknown".to_string());

    let encoded = env::var("CARGO_ENCODED_RUSTFLAGS").unwrap_or_default();
    let flags: Vec<&str> = if encoded.is_empty() { Vec::new() } else { encoded.split('\x1f').collect() };
    let target_cpu = target_cpu_from_flags(&flags).unwrap_or_else(|| "default".to_string());

    // OUT_DIR = <target>/<profile-dir>/build/<pkg>-<hash>/out; the profile directory is "debug"
    // for the dev/test profiles and the profile name otherwise (e.g. "release", "profiling").
    let out_dir = env::var("OUT_DIR").unwrap_or_default();
    let profile_dir = profile_dir_from_out_dir(&out_dir).unwrap_or_else(|| "unknown".to_string());

    let profile = env::var("PROFILE").unwrap_or_else(|_| "unknown".to_string());
    let opt_level = env::var("OPT_LEVEL").unwrap_or_else(|_| "unknown".to_string());
    let target = env::var("TARGET").unwrap_or_else(|_| "unknown".to_string());
    let features = env::var("CARGO_CFG_TARGET_FEATURE").unwrap_or_default();

    println!("cargo:rustc-env=VX_BENCH_RUSTC_VERSION={}", sanitize(&rustc_version));
    println!("cargo:rustc-env=VX_BENCH_TARGET_CPU={}", sanitize(&target_cpu));
    println!("cargo:rustc-env=VX_BENCH_PROFILE={}", sanitize(&profile));
    println!("cargo:rustc-env=VX_BENCH_PROFILE_DIR={}", sanitize(&profile_dir));
    println!("cargo:rustc-env=VX_BENCH_OPT_LEVEL={}", sanitize(&opt_level));
    println!("cargo:rustc-env=VX_BENCH_TARGET={}", sanitize(&target));
    println!("cargo:rustc-env=VX_BENCH_TARGET_FEATURES={}", sanitize(&features));
}

/// Last `-C target-cpu=` wins, as in rustc.
fn target_cpu_from_flags(flags: &[&str]) -> Option<String> {
    let mut cpu = None;
    let mut i = 0;
    while i < flags.len() {
        let f = flags[i];
        let codegen = if f == "-C" || f == "--codegen" {
            i += 1;
            flags.get(i).copied()
        } else if let Some(rest) = f.strip_prefix("--codegen=") {
            Some(rest)
        } else {
            f.strip_prefix("-C")
        };
        if let Some(cg) = codegen
            && let Some(v) = cg.strip_prefix("target-cpu=")
        {
            cpu = Some(v.to_string());
        }
        i += 1;
    }
    cpu
}

fn profile_dir_from_out_dir(out_dir: &str) -> Option<String> {
    let parts: Vec<&str> = out_dir.split(['/', '\\']).filter(|s| !s.is_empty()).collect();
    let pos = parts.iter().rposition(|p| *p == "build")?;
    if pos == 0 {
        return None;
    }
    Some(parts[pos - 1].to_string())
}

/// `rustc-env` values must be single-line.
fn sanitize(s: &str) -> String {
    s.replace(['\n', '\r'], " ")
}
