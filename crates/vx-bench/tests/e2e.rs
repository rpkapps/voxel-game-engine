//! End-to-end self-test (`harness = false`): the test binary is itself a vx-bench benchmark
//! binary. The parent part below drives the real runner, which re-executes this binary as
//! wall/icount children (marker variable `VX_BENCH_CHILD`), and checks the records:
//!
//! 1. wall mode (reduced settings): records, statistics invariants, A/B ratio record;
//! 2. alloc mode (in-process, counting allocator installed below): exact counts;
//! 3. icount mode, if valgrind is installed and this build has no AVX-512 features: run twice and
//!    require identical instruction counts, exact N/2N/3N linearity, a 2x workload giving 2x Ir,
//!    A/A ratio exactly 1, and the 9 MiB / 96 MiB LL presets accepted by valgrind;
//!    with AVX-512 features: require the refusal;
//!    an expensive setup is subtracted exactly (iter_with_setup Ir = plain routine Ir); `--b-exe`
//!    with the same binary gives Ir ratio exactly 1, and an external executable that reports
//!    AVX-512 target features is refused before valgrind runs;
//! 4. the `vx-bench-gate` binary on those records (pass), on a doctored regression (fail), on
//!    empty or incomplete candidates (fail unless `--allow-missing`) and on invalid or
//!    inconclusive comparisons (fail);
//! 5. the `vx-bench-frames` binary on synthetic FrameRecord streams.

use std::path::{Path, PathBuf};
use std::process::Command;
use vx_bench::json::Json;
use vx_bench::{Bencher, Config, Params, Runner, black_box};

#[global_allocator]
static ALLOC: vx_bench::alloc::CountingAlloc = vx_bench::alloc::CountingAlloc::new();

fn alu(rounds: u64) -> u64 {
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    let mut acc = 0u64;
    for _ in 0..rounds {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        acc = acc.wrapping_add(u64::from(x.count_ones()));
    }
    acc
}

/// Not inlined, so that the setup-alu and alu1k benchmarks execute the identical function body and
/// their per-iteration instruction counts differ only by call-site overhead.
#[inline(never)]
fn alu_call(rounds: u64) -> u64 {
    alu(rounds)
}

fn register(r: &mut Runner) {
    r.bench("e2e/alu", Params::new().uint("rounds", 2000), |b| b.iter(|| alu(black_box(2000))));
    r.bench("e2e/alu2x", Params::new().uint("rounds", 4000), |b| b.iter(|| alu(black_box(4000))));
    // The same (Copy) closure for both arms: identical code, so icount A/A must be exactly 1.
    let aa = |b: &mut Bencher| b.iter(|| alu(black_box(1000)));
    r.bench_ab("e2e/aa", Params::new().uint("rounds", 1000), aa, aa);
    r.bench("e2e/setup", Params::new().uint("len", 256), |b| {
        b.iter_with_setup(
            || vec![3u64; 256],
            |mut v| {
                for x in &mut v {
                    *x = x.wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(7);
                }
                v
            },
        )
    });
    r.bench("e2e/alloc", Params::new(), |b| b.iter(|| vec![black_box(7u8); 100]));
    r.bench("e2e/alu1k", Params::new().uint("rounds", 1000), |b| b.iter(|| alu_call(black_box(1000))));
    // Expensive setup (5x the routine) that every mode must exclude from the measurement.
    r.bench("e2e/setup-alu", Params::new().uint("rounds", 1000).uint("setup_rounds", 5000), |b| {
        b.iter_with_setup(|| alu_call(black_box(5000)), |x| alu_call(black_box(1000)) ^ x)
    });
}

fn args(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}

fn run(cli: &str, out: &Path) -> Vec<Json> {
    let mut a = args(cli);
    a.push("--exact".into());
    a.push("--out".into());
    a.push(out.display().to_string());
    a.push("--quiet".into());
    let mut cfg = Config::parse(&a, None).expect("config");
    cfg.command = format!("e2e {cli}");
    let recs = vx_bench::run_with_config(cfg, register).unwrap_or_else(|e| panic!("run {cli:?}: {e}"));
    // Everything returned was also appended to the output file.
    let text = std::fs::read_to_string(out).expect("output file");
    let parsed = vx_bench::gate::parse_records(&text).expect("records parse");
    assert!(parsed.len() >= recs.len());
    assert_eq!(&parsed[parsed.len() - recs.len()..], &recs[..]);
    recs
}

fn f(j: &Json, p: &[&str]) -> f64 {
    j.path(p).and_then(Json::as_f64).unwrap_or_else(|| panic!("missing number {p:?} in {}", j.to_compact()))
}

fn st<'a>(j: &'a Json, p: &[&str]) -> &'a str {
    j.path(p).and_then(Json::as_str).unwrap_or_else(|| panic!("missing string {p:?}"))
}

fn set_num(j: &mut Json, p: &[&str], v: f64) {
    set_val(j, p, Json::f64(v));
}

fn set_val(j: &mut Json, p: &[&str], v: Json) {
    let mut cur = j;
    for k in p {
        let Json::Obj(fields) = cur else { panic!("not an object at {k}") };
        cur = &mut fields.iter_mut().find(|(n, _)| n == k).unwrap_or_else(|| panic!("no field {k}")).1;
    }
    *cur = v;
}

fn find<'a>(recs: &'a [Json], id: &str, arm: Option<&str>) -> &'a Json {
    recs.iter()
        .find(|r| {
            r.get("id").and_then(Json::as_str) == Some(id) && r.get("arm").and_then(Json::as_str) == arm
        })
        .unwrap_or_else(|| panic!("no record {id} {arm:?}"))
}

fn check_common(r: &Json, kind: &str) {
    assert_eq!(st(r, &["schema"]), "vx-bench/1");
    assert_eq!(st(r, &["kind"]), kind);
    assert!(st(r, &["toolchain", "rustc"]).starts_with("rustc "));
    assert!(!st(r, &["machine", "cpu"]).is_empty());
    assert!(r.path(&["machine", "cores"]).and_then(Json::as_u64).unwrap() >= 1);
    assert!(st(r, &["date_utc"]).ends_with('Z'));
    assert!(st(r, &["command"]).starts_with("e2e "));
    assert!(r.get("env").and_then(|e| e.get("load_start")).is_some());
    // Erratum 14(b): the variables that change valgrind and glibc's allocator are recorded
    // (null when unset; malloc_vars an object).
    for k in ["valgrind_opts", "glibc_tunables"] {
        let v = r.path(&["env", k]).unwrap_or_else(|| panic!("missing env.{k}"));
        assert!(v.is_null() || v.as_str().is_some(), "env.{k}: {}", v.to_compact());
    }
    assert!(r.path(&["env", "malloc_vars"]).and_then(Json::as_object).is_some(), "env.malloc_vars");
    for k in ["git", "params", "counters", "exit_status", "stderr_tail", "artifact_exists"] {
        assert!(r.get(k).is_some(), "missing {k}");
    }
}

fn wall(dir: &Path) {
    let out = dir.join("wall.jsonl");
    let recs = run(
        "--mode wall --warmup-ms 30 --samples 10 --invocations 3 --min-sample-ms 0.2 e2e/alu e2e/aa e2e/setup \
         e2e/alu1k e2e/setup-alu",
        &out,
    );
    assert_eq!(recs.len(), 6, "alu + aa[A] + aa[B] + setup + alu1k + setup-alu");
    for r in &recs {
        check_common(r, "wall");
        assert_eq!(st(r, &["harness", "protocol"]), "reduced");
        let med = f(r, &["summary", "median"]);
        let ci = r.path(&["summary", "ci95"]).and_then(Json::as_array).unwrap();
        let (lo, hi) = (ci[0].as_f64().unwrap(), ci[1].as_f64().unwrap());
        let (mn, mx) = (f(r, &["summary", "min"]), f(r, &["summary", "max"]));
        assert!(mn <= lo && lo <= med && med <= hi && hi <= mx, "{mn} {lo} {med} {hi} {mx}");
        assert!(med > 0.0);
        assert_eq!(f(r, &["summary", "n"]), 30.0);
        assert_eq!(f(r, &["summary", "invocations"]), 3.0);
        let raw = r.path(&["raw", "samples_ns"]).and_then(Json::as_array).unwrap();
        assert_eq!(raw.len(), 3);
        assert!(raw.iter().all(|inv| inv.as_array().unwrap().len() == 10));
        assert!(f(r, &["counters", "warmup_iters_min"]) >= 10.0);
        // Re-derive the median of per-invocation medians from the raw samples.
        let groups = vx_bench::gate::wall_groups(r).unwrap();
        assert_eq!(vx_bench::stats::median_of_medians(&groups), med);
    }
    let b = find(&recs, "e2e/aa", Some("B"));
    assert_eq!(st(b, &["harness", "interleaving"]), "ABAB");
    let ratio = f(b, &["ab", "ratio"]);
    assert!(ratio > 0.5 && ratio < 2.0, "A/A ratio {ratio}");
    assert!(find(&recs, "e2e/aa", Some("A")).get("ab").is_none());
    // The setup (5000 rounds) is excluded: setup-alu costs about one 1000-round call, not six.
    let plain = f(find(&recs, "e2e/alu1k", None), &["summary", "median"]);
    let with_setup = f(find(&recs, "e2e/setup-alu", None), &["summary", "median"]);
    assert!(with_setup < 2.0 * plain, "setup not excluded: {with_setup} vs {plain} ns/iter");
    // Cross-executable A/B (`--b-exe`), here with this same test binary as arm B.
    let me = std::env::current_exe().unwrap();
    let recs = run(
        &format!(
            "--mode wall --warmup-ms 30 --samples 10 --invocations 3 --min-sample-ms 0.2 --b-exe {} e2e/alu",
            me.display()
        ),
        &dir.join("wall-bexe.jsonl"),
    );
    assert_eq!(recs.len(), 2);
    let (a, b) = (find(&recs, "e2e/alu", Some("A")), find(&recs, "e2e/alu", Some("B")));
    assert_eq!(st(b, &["harness", "interleaving"]), "ABAB");
    assert!(b.path(&["git", "commit"]).unwrap().is_null(), "external arm: commit unknown");
    assert!(a.path(&["git", "commit"]).is_some());
    assert!(st(b, &["toolchain", "rustc"]).starts_with("rustc "), "B toolchain reported by its child");
    let bexe_ratio = f(b, &["ab", "ratio"]);
    assert!(bexe_ratio > 0.5 && bexe_ratio < 2.0, "{bexe_ratio}");
    eprintln!(
        "e2e: wall ok (A/A ratio {ratio:.4}, --b-exe ratio {bexe_ratio:.4}, setup {with_setup:.0} vs {plain:.0} ns)"
    );
}

fn alloc_mode(dir: &Path) {
    let out = dir.join("alloc.jsonl");
    let recs = run("--mode alloc --alloc-iters 10 e2e/alloc e2e/setup e2e/alu", &out);
    assert_eq!(recs.len(), 3);
    let a = find(&recs, "e2e/alloc", None);
    check_common(a, "alloc");
    for (k, v) in [
        ("allocs", 10.0),
        ("deallocs", 10.0),
        ("bytes_allocated", 1000.0),
        ("bytes_freed", 1000.0),
        ("reallocs", 0.0),
    ] {
        assert_eq!(f(a, &["counters", k]), v, "{k}");
    }
    assert_eq!(f(a, &["per_iter", "allocs"]), 1.0);
    assert_eq!(f(a, &["counters", "peak_live_bytes_above_start"]), 100.0);
    // Setup allocations and the input/output buffers are outside the counted region; the routine
    // returns its input, so nothing is allocated or freed inside.
    let s = find(&recs, "e2e/setup", None);
    for k in ["allocs", "deallocs", "bytes_allocated", "bytes_freed"] {
        assert_eq!(f(s, &["counters", k]), 0.0, "setup {k}");
    }
    assert_eq!(f(find(&recs, "e2e/alu", None), &["counters", "allocs"]), 0.0);
    eprintln!("e2e: alloc ok");
}

fn valgrind_available() -> bool {
    Command::new("valgrind").arg("--version").output().map(|o| o.status.success()).unwrap_or(false)
}

fn ir(r: &Json) -> f64 {
    f(r, &["per_iter", "Ir"])
}

fn icount(dir: &Path) -> Option<(PathBuf, PathBuf)> {
    if vx_bench::machine::compiled_with_avx512() {
        let cfg = Config::parse(&args("--mode icount --out none --quiet e2e/alu"), None).unwrap();
        let err = vx_bench::run_with_config(cfg, register).expect_err("AVX-512 build must be refused");
        assert!(err.contains("refusing to run icount mode"), "{err}");
        eprintln!("e2e: icount refused as expected (AVX-512 build)");
        return None;
    }
    if !valgrind_available() {
        eprintln!("e2e: icount SKIPPED (valgrind not found)");
        return None;
    }
    let out1 = dir.join("icount1.jsonl");
    let out2 = dir.join("icount2.jsonl");
    let cli = "--mode icount --icount-iters 32 e2e/alu e2e/aa e2e/setup e2e/alu1k e2e/setup-alu";
    let r1 = run(cli, &out1);
    let r2 = run(cli, &out2);
    assert_eq!(r1.len(), 6);
    for (a, b) in r1.iter().zip(&r2) {
        check_common(a, "icount");
        assert_eq!(a.get("id"), b.get("id"));
        assert_eq!(
            a.path(&["harness", "ir_exact"]).and_then(Json::as_bool),
            Some(true),
            "N/2N/3N not linear"
        );
        // Identical instruction counts across two complete runs: per-iteration and raw totals.
        assert_eq!(a.path(&["per_iter", "Ir"]), b.path(&["per_iter", "Ir"]));
        let (ca, cb) = (a.get("counters").unwrap(), b.get("counters").unwrap());
        for (k, v) in ca.as_object().unwrap() {
            if k.ends_with(".Ir") {
                assert_eq!(Some(v), cb.get(k), "{k}");
            }
        }
        assert_eq!(f(a, &["per_iter", "Ir"]), f(a, &["per_iter_check", "Ir"]));
        assert_eq!(a.path(&["harness", "cache", "LL"]).and_then(Json::as_str), Some("33554432,16,64"));
        assert_eq!(a.get("artifact_exists").and_then(Json::as_bool), Some(true));
        // Erratum 14(a): valgrind itself gets --vgdb=no (the first valgrind option).
        let child = st(a, &["harness", "child_command"]);
        assert!(child.contains("valgrind --vgdb=no --tool=cachegrind"), "{child}");
    }
    let alu_ir = ir(find(&r1, "e2e/alu", None));
    assert!(alu_ir > 2000.0, "{alu_ir}");
    let aa_b = find(&r1, "e2e/aa", Some("B"));
    assert_eq!(f(aa_b, &["ab", "ratio"]), 1.0, "icount A/A must be exactly 1");
    assert_eq!(ir(find(&r1, "e2e/aa", Some("A"))), ir(aa_b));
    let setup = find(&r1, "e2e/setup", None);
    assert_eq!(setup.path(&["harness", "uses_setup"]).and_then(Json::as_bool), Some(true));
    assert!(setup.path(&["counters", "setup.N.Ir"]).is_some());
    // The setup-only runs are subtracted exactly: a 5000-round setup leaves the Ir of a plain
    // 1000-round call plus call-site overhead (a few instructions), not ~6x.
    let (plain, with_setup) = (ir(find(&r1, "e2e/alu1k", None)), ir(find(&r1, "e2e/setup-alu", None)));
    assert!((with_setup - plain).abs() <= 16.0, "setup-alu {with_setup} vs alu1k {plain} Ir/iter");
    // The measured region scales with the work: 2x rounds -> ~2x Ir (startup cancels exactly).
    let r3 = run("--mode icount --icount-iters 32 e2e/alu2x", &dir.join("icount3.jsonl"));
    let ratio = ir(&r3[0]) / alu_ir;
    assert!((1.95..=2.05).contains(&ratio), "2x workload gave Ir ratio {ratio}");
    // Non-default LL presets that need non-16-way associativity are accepted by valgrind.
    let r4 = run("--mode icount --icount-iters 16 --ll 9m,96m e2e/alu", &dir.join("icount4.jsonl"));
    assert_eq!(r4.len(), 2);
    assert_eq!(st(&r4[0], &["harness", "cache", "LL"]), "9437184,9,64");
    assert_eq!(st(&r4[1], &["harness", "cache", "LL"]), "100663296,12,64");
    let sim = r4[1].path(&["harness", "cache", "simulated"]).and_then(Json::as_array).unwrap();
    assert!(sim.iter().any(|d| d.as_str().unwrap_or("").contains("100663296 B")), "{sim:?}");
    assert_eq!(ir(&r4[0]), alu_ir, "Ir does not depend on the LL geometry");
    // `--b-exe` with this same binary: identical code in two "executables" -> Ir ratio exactly 1.
    let me = std::env::current_exe().unwrap();
    let r5 = run(
        &format!("--mode icount --icount-iters 16 --b-exe {} e2e/alu", me.display()),
        &dir.join("ic5.jsonl"),
    );
    assert_eq!(r5.len(), 2);
    let b5 = find(&r5, "e2e/alu", Some("B"));
    assert_eq!(f(b5, &["ab", "ratio"]), 1.0);
    assert_eq!(ir(b5), alu_ir);
    assert!(b5.path(&["git", "commit"]).unwrap().is_null());
    // An external executable built with AVX-512 must be refused before valgrind runs it (valgrind
    // 3.22 would die with SIGILL). The fake executable answers the toolchain probe like a vx-bench
    // child of an AVX-512 build would. It is a shell script, so this part is Unix-only (icount
    // mode needs valgrind, which is Linux-only anyway).
    #[cfg(unix)]
    {
        let fake = dir.join("fake-avx512-bench");
        std::fs::write(
        &fake,
        "#!/bin/sh\necho '@@vx-bench@@ {\"proto\":1,\"id\":\"e2e/alu\",\"arm\":\"-\",\"uses_setup\":false,\
         \"toolchain\":{\"target_cpu\":\"native\",\"target_features\":[\"avx2\",\"avx512f\"]},\
         \"best_ns_per_iter\":1.0,\"iters\":15}'\n",
    )
    .unwrap();
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let a = args(&format!(
            "--mode icount --icount-iters 16 --b-exe {} --out none --quiet --exact e2e/alu",
            fake.display()
        ));
        let err = vx_bench::run_with_config(Config::parse(&a, None).unwrap(), register)
            .expect_err("an AVX-512 --b-exe must be refused");
        assert!(err.contains("refusing to run icount mode") && err.contains("avx512f"), "{err}");
        assert!(err.contains("fake-avx512-bench"), "{err}");
    }
    eprintln!(
        "e2e: icount ok (alu {alu_ir} Ir/iter, identical across runs, 2x ratio {ratio:.4}, setup-alu {with_setup} vs \
         alu1k {plain})"
    );
    Some((out1, out2))
}

fn gate(dir: &Path, icount_files: Option<(PathBuf, PathBuf)>) {
    let exe = env!("CARGO_BIN_EXE_vx-bench-gate");
    let run_gate = |a: &[&str]| {
        let o = Command::new(exe).args(a).output().expect("run vx-bench-gate");
        let j = vx_bench::json::parse(String::from_utf8_lossy(&o.stdout).trim()).expect("gate JSON");
        (o.status.code(), j)
    };
    let wall = dir.join("wall.jsonl");
    let w = wall.to_str().unwrap();
    // The live wall records come from a reduced protocol on a possibly busy machine, so two rules
    // would make the checks below about other rules depend on the machine: the load rule and the
    // underpowered rule (a wide CI is inconclusive at the 3% floor). Those checks therefore pass
    // --max-load 1000 and --floor-wall 10; the two rules are tested on doctored records instead.
    let calm = ["--max-load", "1000", "--floor-wall", "10"];
    // Wall records against themselves: ratio exactly 1, never a regression.
    let (code, j) = run_gate(&[&["--baseline", w, "--candidate", w, "--allow-reduced"][..], &calm].concat());
    assert_eq!(code, Some(0), "{}", j.to_compact());
    assert_eq!(j.get("verdict").and_then(Json::as_str), Some("pass"));
    // Without --allow-reduced the reduced-protocol records are invalid, which fails the gate
    // (a gate must not pass on comparisons it could not judge).
    let (code, j) = run_gate(&[&["--baseline", w, "--candidate", w][..], &calm].concat());
    assert_eq!(code, Some(1), "{}", j.to_compact());
    assert!(j.path(&["counts", "invalid"]).and_then(Json::as_u64).unwrap() > 0);
    // Records that started on a loaded machine (load_start set to 99, so the check does not
    // depend on this machine's load, nor on /proc/loadavg existing) are all inconclusive: fail,
    // even with --allow-unjudged, because nothing was judged.
    let loaded: Vec<String> = std::fs::read_to_string(&wall)
        .unwrap()
        .lines()
        .map(|l| {
            let mut rec = vx_bench::json::parse(l).unwrap();
            set_val(&mut rec, &["env", "load_start"], Json::f64_array(&[99.0, 99.0, 99.0]));
            rec.to_compact()
        })
        .collect();
    let loaded_file = dir.join("wall-loaded.jsonl");
    std::fs::write(&loaded_file, loaded.join("\n") + "\n").unwrap();
    let l = loaded_file.to_str().unwrap();
    for extra in [&[][..], &["--allow-unjudged"][..]] {
        let a = [&["--baseline", w, "--candidate", l, "--allow-reduced", "--floor-wall", "10"][..], extra]
            .concat();
        let (code, j) = run_gate(&a);
        assert_eq!(code, Some(1), "{}", j.to_compact());
        assert_eq!(j.path(&["counts", "unchanged"]).and_then(Json::as_u64), Some(0), "{}", j.to_compact());
        assert!(
            j.path(&["counts", "inconclusive"]).and_then(Json::as_u64).unwrap() > 0,
            "{}",
            j.to_compact()
        );
    }
    if let Some((a, b)) = icount_files {
        let (a, b) = (a.to_str().unwrap(), b.to_str().unwrap());
        let (code, j) = run_gate(&["--baseline", a, "--candidate", b]);
        assert_eq!(code, Some(0), "{}", j.to_compact());
        let comps = j.get("comparisons").and_then(Json::as_array).unwrap();
        for c in comps.iter().filter(|c| c.get("metric").and_then(Json::as_str) == Some("Ir")) {
            assert_eq!(c.get("status").and_then(Json::as_str), Some("unchanged"));
            assert_eq!(c.get("ratio").and_then(Json::as_f64), Some(1.0));
        }
        // Doctor one candidate record: +10% Ir must fail the gate with exit status 1.
        let text = std::fs::read_to_string(b).unwrap();
        let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
        let mut rec = vx_bench::json::parse(&lines[0]).unwrap();
        let old = ir(&rec);
        set_num(&mut rec, &["per_iter", "Ir"], old * 1.1);
        assert_eq!(ir(&rec), old * 1.1);
        lines[0] = rec.to_compact();
        let bad = dir.join("icount-doctored.jsonl");
        std::fs::write(&bad, lines.join("\n") + "\n").unwrap();
        let (code, j) = run_gate(&["--baseline", a, "--candidate", bad.to_str().unwrap()]);
        assert_eq!(code, Some(1), "{}", j.to_compact());
        assert_eq!(j.get("verdict").and_then(Json::as_str), Some("fail"));
    }
    // An empty candidate (e.g. the benchmark run crashed before writing anything) fails.
    let empty = dir.join("empty.jsonl");
    std::fs::write(&empty, "").unwrap();
    let (code, j) = run_gate(&["--baseline", w, "--candidate", empty.to_str().unwrap(), "--allow-reduced"]);
    assert_eq!(code, Some(1), "{}", j.to_compact());
    assert_eq!(j.get("verdict").and_then(Json::as_str), Some("fail"));
    // A candidate missing some baseline records fails unless --allow-missing.
    let first = std::fs::read_to_string(&wall).unwrap().lines().next().unwrap().to_string() + "\n";
    let partial = dir.join("partial.jsonl");
    std::fs::write(&partial, first).unwrap();
    let p = partial.to_str().unwrap();
    let (code, j) = run_gate(&["--baseline", w, "--candidate", p, "--allow-reduced"]);
    assert_eq!(code, Some(1), "{}", j.to_compact());
    assert!(!j.get("missing_in_candidate").and_then(Json::as_array).unwrap().is_empty());
    let (code, j) = run_gate(
        &[&["--baseline", w, "--candidate", p, "--allow-reduced", "--allow-missing"][..], &calm].concat(),
    );
    assert_eq!(code, Some(0), "{}", j.to_compact());
    // Erratum 14(e): a key that occurs twice in a result set is an input error (exit 2, both
    // places named), here the wall run given twice as the candidate, then twice as the baseline
    // (review finding F4: the binary reads both sets this way); the history may repeat keys.
    let candidate_twice = ["--baseline", w, "--candidate", w, "--candidate", w];
    let baseline_twice = ["--baseline", w, "--baseline", w, "--candidate", w];
    for (set, twice) in [("candidate", candidate_twice), ("baseline", baseline_twice)] {
        let o = Command::new(exe).args(twice).arg("--allow-reduced").output().unwrap();
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(2), "{set} twice: {err}");
        assert!(err.contains("occurs twice") && err.contains(&format!("{w}:1")), "{set} twice: {err}");
        assert!(o.stdout.is_empty(), "{set} twice: no verdict is printed");
    }
    let (code, j) = run_gate(
        &[&["--baseline", w, "--candidate", w, "--history", w, "--history", w, "--allow-reduced"][..], &calm]
            .concat(),
    );
    assert_eq!(code, Some(0), "{}", j.to_compact());
    // Usage errors -> exit 2 (an unknown flag; a NaN threshold that would disable the gate).
    let o = Command::new(exe).arg("--bogus").output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    let o =
        Command::new(exe).args(["--baseline", w, "--candidate", w, "--floor-wall", "NaN"]).output().unwrap();
    assert_eq!(o.status.code(), Some(2));
    eprintln!("e2e: gate ok");
}

fn frames(dir: &Path) {
    use vx_bench::frames::FrameRecord;
    let mut rng = vx_bench::rng::SplitMix64::new(42);
    let mut files = Vec::new();
    let mut injected_hitches = 0u64;
    for s in 0..3u64 {
        let mut t = 1_000_000_000u64 * (s + 1);
        let mut lines = Vec::new();
        for frame in 0..4000u64 {
            if frame > 0 {
                // 16.0-17.0 ms, plus a 30 ms hitch every 500 frames.
                let mut dt = 16_000_000 + rng.below(1_000_001);
                if frame % 500 == 0 {
                    dt = 30_000_000;
                    injected_hitches += 1;
                }
                t += dt;
            }
            let rec = FrameRecord {
                frame,
                tick: frame,
                t_present_ns: t,
                cpu_main_ns: Some(4_000_000),
                ..Default::default()
            };
            lines.push(rec.to_json().to_compact());
        }
        let p = dir.join(format!("frames{s}.jsonl"));
        std::fs::write(&p, lines.join("\n") + "\n").unwrap();
        files.push(p);
    }
    let out = dir.join("frames-out.jsonl");
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_vx-bench-frames"));
    cmd.args(["--id", "e2e/frames", "--refresh-hz", "60", "--out", out.to_str().unwrap()]).args(&files);
    let o = cmd.output().expect("run vx-bench-frames");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let recs = vx_bench::gate::parse_records(&std::fs::read_to_string(&out).unwrap()).unwrap();
    let r = &recs[0];
    assert_eq!(st(r, &["kind"]), "frames");
    assert_eq!(f(r, &["counters", "intervals"]), 3.0 * 3999.0);
    assert_eq!(f(r, &["counters", "hitches"]), injected_hitches as f64);
    assert_eq!(f(r, &["counters", "stalls"]), 0.0);
    // n = 11997 >= 3688, so p99.9 has a value and a CI; p50 lies in [16, 17] ms.
    let p999 = r.path(&["metrics", "present_ms", "quantiles", "p99.9"]).unwrap();
    assert!(p999.get("value").and_then(Json::as_f64).is_some(), "{}", p999.to_compact());
    let p50 = f(r, &["metrics", "present_ms", "quantiles", "p50", "value"]);
    assert!((16.0..=17.0).contains(&p50), "{p50}");
    assert_eq!(f(r, &["metrics", "cpu_main_ms", "max"]), 4.0);
    let hi = r.path(&["hitches", "ci95_clopper_pearson"]).and_then(Json::as_array).unwrap();
    let rate = injected_hitches as f64 / (3.0 * 3999.0);
    assert!(hi[0].as_f64().unwrap() < rate && rate < hi[1].as_f64().unwrap());
    assert_eq!(r.path(&["per_stream"]).and_then(Json::as_array).unwrap().len(), 3);
    // Too few frames for p99.9 in one short stream -> "insufficient n".
    let short = dir.join("short.jsonl");
    let text: Vec<String> =
        std::fs::read_to_string(&files[0]).unwrap().lines().take(400).map(str::to_string).collect();
    std::fs::write(&short, text.join("\n")).unwrap();
    let o = Command::new(env!("CARGO_BIN_EXE_vx-bench-frames"))
        .args(["--id", "e2e/frames-short", "--out", "-", short.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(o.status.success());
    let j = vx_bench::json::parse(String::from_utf8_lossy(&o.stdout).trim()).unwrap();
    let q = j.path(&["metrics", "present_ms", "quantiles", "p99.9"]).unwrap();
    assert_eq!(q.get("status").and_then(Json::as_str), Some("insufficient n"));
    assert!(String::from_utf8_lossy(&o.stderr).contains("insufficient n"));
    eprintln!("e2e: frames ok ({injected_hitches} injected hitches found)");
}

/// Marker of a top-level run of this binary as an ordinary benchmark binary (see [`env_vars`]).
const ENV_TOP_LEVEL: &str = "VX_BENCH_E2E_TOP_LEVEL";

/// Erratum 14(b), review finding F2: a record carries the `VALGRIND_OPTS`, `GLIBC_TUNABLES` and
/// `MALLOC_*` values of the process that wrote it. This process normally has none of them set
/// (so the records above carry null and `{}`), so it runs this binary once more as a top-level
/// benchmark binary (alloc mode, in-process) with known values and checks its record.
fn env_vars(dir: &Path) {
    let out = dir.join("env-vars.jsonl");
    let me = std::env::current_exe().unwrap();
    let o = Command::new(&me)
        .args(["--mode", "alloc", "--alloc-iters", "1", "--exact", "--quiet", "--out"])
        .arg(&out)
        .arg("e2e/alu")
        .env(ENV_TOP_LEVEL, "1")
        .env_remove(vx_bench::runner::ENV_CHILD)
        .env("VALGRIND_OPTS", "--vgdb=no")
        .env("GLIBC_TUNABLES", "glibc.malloc.arena_max=2")
        .env("MALLOC_ARENA_MAX", "2")
        .output()
        .expect("run e2e as a benchmark binary");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let recs = vx_bench::gate::parse_records(&std::fs::read_to_string(&out).unwrap()).unwrap();
    assert_eq!(recs.len(), 1);
    let r = &recs[0];
    assert_eq!(st(r, &["kind"]), "alloc");
    assert_eq!(st(r, &["env", "valgrind_opts"]), "--vgdb=no");
    assert_eq!(st(r, &["env", "glibc_tunables"]), "glibc.malloc.arena_max=2");
    assert_eq!(st(r, &["env", "malloc_vars", "MALLOC_ARENA_MAX"]), "2");
    eprintln!("e2e: recorded environment variables ok");
}

fn main() {
    if vx_bench::is_child() || std::env::var_os(ENV_TOP_LEVEL).is_some() {
        vx_bench::main(register);
        return;
    }
    let dir = std::env::temp_dir().join(format!("vx-bench-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    wall(&dir);
    alloc_mode(&dir);
    env_vars(&dir);
    let ic = icount(&dir);
    gate(&dir, ic);
    frames(&dir);
    std::fs::remove_dir_all(&dir).unwrap();
    eprintln!("e2e: all checks passed");
}
