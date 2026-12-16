//! The benchmark runner: registration API ([`Runner`], [`Bencher`]), the parent/child process
//! protocol, and the `wall`, `icount` and `alloc` modes.
//!
//! **Process model.** The same binary plays two roles. Without the marker variable
//! `VX_BENCH_CHILD` it is the *parent*: it walks the registered benchmarks and, for each, spawns
//! child invocations of `std::env::current_exe()` (with the same arguments). A child runs the
//! registration closure, skips every benchmark except the one named in `VX_BENCH_ID`, measures
//! it, prints one result line prefixed with [`LINE_PREFIX`] on stdout and exits. In `icount`
//! mode the child runs under `valgrind --tool=cachegrind`. `alloc` mode runs in-process.

use crate::alloc;
use crate::cachegrind::{self, CacheGeometry, CgOut};
use crate::config::{Config, Mode, Output, lossy_process_args, shell_quote, utf8_args};
use crate::json::{self, Json, ObjBuilder};
use crate::machine::{self, EnvInfo};
use crate::stats::{self, BootstrapConfig};
use std::collections::BTreeMap;
use std::hint::black_box;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

/// Record schema identifier.
pub const SCHEMA: &str = "vx-bench/1";
/// Version of the parent/child protocol; parent and child must agree.
pub const PROTOCOL: u64 = 1;
/// Marker environment variable that makes a process a child; its value is the child role.
pub const ENV_CHILD: &str = "VX_BENCH_CHILD";
const ENV_PROTO: &str = "VX_BENCH_PROTO";
const ENV_ID: &str = "VX_BENCH_ID";
const ENV_ARM: &str = "VX_BENCH_ARM";
const ENV_ITERS: &str = "VX_BENCH_ITERS";
const ENV_WARMUP_NS: &str = "VX_BENCH_WARMUP_NS";
const ENV_SAMPLES: &str = "VX_BENCH_SAMPLES";
const ENV_MIN_SAMPLE_NS: &str = "VX_BENCH_MIN_SAMPLE_NS";
const ENV_VARIANT: &str = "VX_BENCH_VARIANT";
/// Prefix of the result line a child prints on stdout.
pub const LINE_PREFIX: &str = "@@vx-bench@@ ";
/// Why a measuring run without `--out` or `VX_BENCH_OUT` is refused ([`Output::Unset`]).
pub const NO_OUTPUT: &str = "no output destination: pass --out FILE.jsonl, --out DIR (one \
     <id>.jsonl per benchmark), --out - (stdout) or --out none, or set VX_BENCH_OUT. There is no \
     default: records used to be appended under docs/benchmarks/results/; to write there, name it \
     (--out <repository root>/docs/benchmarks/results)";
/// Warm-up of the native calibration run that picks N for icount mode.
const ICOUNT_CALIBRATION_WARMUP_NS: u64 = 200_000_000;
/// icount N is rounded up to a multiple of this so that loop unrolling remainders are identical
/// in the N, 2N and 3N runs.
pub const ICOUNT_ITER_GRANULE: u64 = 16;
/// Distinguishes the cachegrind scratch directories of [`Runner`]s that live in one process
/// (possibly on different threads), so that their `cg-NNNNNN.out` files cannot collide.
static RUNNER_INSTANCE: AtomicU64 = AtomicU64::new(0);

/// `true` if this process is a vx-bench child invocation.
pub fn is_child() -> bool {
    std::env::var_os(ENV_CHILD).is_some()
}

/// User parameters of a benchmark, recorded verbatim in `params` (insertion order kept).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Params {
    members: Vec<(String, Json)>,
}

impl Params {
    /// No parameters.
    pub fn new() -> Self {
        Self::default()
    }
    /// Adds a signed integer.
    pub fn int(mut self, key: &str, v: i64) -> Self {
        self.members.push((key.into(), Json::i64(v)));
        self
    }
    /// Adds an unsigned integer.
    pub fn uint(mut self, key: &str, v: u64) -> Self {
        self.members.push((key.into(), Json::u64(v)));
        self
    }
    /// Adds a float (non-finite becomes null).
    pub fn float(mut self, key: &str, v: f64) -> Self {
        self.members.push((key.into(), Json::f64(v)));
        self
    }
    /// Adds a string.
    pub fn str(mut self, key: &str, v: &str) -> Self {
        self.members.push((key.into(), Json::str(v)));
        self
    }
    /// Adds a boolean.
    pub fn bool(mut self, key: &str, v: bool) -> Self {
        self.members.push((key.into(), Json::Bool(v)));
        self
    }
    /// The JSON object.
    pub fn to_json(&self) -> Json {
        Json::Obj(self.members.clone())
    }
    /// The first key given twice, if any. Such a benchmark is refused at registration: every
    /// record reader refuses a repeated member name ([`crate::gate::parse_records`]).
    fn repeated_key(&self) -> Option<&str> {
        let mut seen = std::collections::BTreeSet::new();
        self.members.iter().map(|(k, _)| k.as_str()).find(|k| !seen.insert(*k))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ChildRole {
    Wall,
    Icount,
    Calibrate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variant {
    /// setup + routine (or the plain closure).
    Full,
    /// setup only (icount subtraction for `iter_with_setup`).
    SetupOnly,
}

#[derive(Clone, Debug)]
struct ChildSpec {
    role: ChildRole,
    id: String,
    arm: String,
    iters: u64,
    warmup_ns: u64,
    samples: u32,
    min_sample_ns: u64,
    variant: Variant,
}

fn env_req(name: &str) -> Result<String, String> {
    std::env::var(name).map_err(|_| format!("child: missing environment variable {name}"))
}

fn env_u64(name: &str) -> Result<u64, String> {
    let v = env_req(name)?;
    v.parse().map_err(|_| format!("child: {name}={v:?} is not an integer"))
}

fn child_spec_from_env() -> Result<ChildSpec, String> {
    let role = match env_req(ENV_CHILD)?.as_str() {
        "wall" => ChildRole::Wall,
        "icount" => ChildRole::Icount,
        "calibrate" => ChildRole::Calibrate,
        r => return Err(format!("child: unknown role {r:?}")),
    };
    let proto = env_u64(ENV_PROTO)?;
    if proto != PROTOCOL {
        return Err(format!("child: protocol {proto} requested, this binary speaks {PROTOCOL}"));
    }
    Ok(ChildSpec {
        role,
        id: env_req(ENV_ID)?,
        arm: env_req(ENV_ARM)?,
        iters: env_u64(ENV_ITERS)?,
        warmup_ns: env_u64(ENV_WARMUP_NS)?,
        samples: u32::try_from(env_u64(ENV_SAMPLES)?).map_err(|_| "child: samples out of range")?,
        min_sample_ns: env_u64(ENV_MIN_SAMPLE_NS)?,
        variant: match env_req(ENV_VARIANT)?.as_str() {
            "full" => Variant::Full,
            "setup" => Variant::SetupOnly,
            v => return Err(format!("child: unknown variant {v:?}")),
        },
    })
}

#[derive(Clone, Copy, Debug)]
enum BenchMode {
    Wall { warmup_ns: u64, samples: u32, min_sample_ns: u64, fixed_k: Option<u64> },
    Icount { iters: u64, variant: Variant },
    Calibrate { warmup_ns: u64 },
    Alloc { iters: u64 },
}

#[derive(Clone, Debug)]
struct WallMeasure {
    iters_per_sample: u64,
    warmup_iters: u64,
    warmup_ns: u64,
    samples_ns: Vec<u64>,
}

#[derive(Clone, Debug)]
struct AllocMeasure {
    iters: u64,
    global: alloc::Counts,
    tags: Vec<(alloc::Tag, alloc::Counts)>,
    net_live_bytes: i64,
    peak_above_start: i64,
}

#[derive(Clone, Debug)]
enum Measured {
    Wall(WallMeasure),
    Icount,
    Calibrate { best_ns_per_iter: f64, iters: u64 },
    Alloc(AllocMeasure),
}

/// Handed to a benchmark closure; call exactly one of [`Bencher::iter`] or
/// [`Bencher::iter_with_setup`] exactly once. Code in the closure before that call is setup and
/// is not measured.
#[derive(Debug)]
pub struct Bencher {
    mode: BenchMode,
    result: Option<Result<Measured, String>>,
    uses_setup: bool,
}

/// Warm-up: batches of doubling size until at least `warmup_ns` have elapsed **and** at least
/// 10 iterations ran; returns (iterations, elapsed ns, fastest per-iteration ns of any batch).
fn warm_up(warmup_ns: u64, mut run_batch: impl FnMut(u64) -> u64) -> (u64, u64, f64) {
    let start = Instant::now();
    let mut done = 0u64;
    let mut batch = 1u64;
    let mut best = f64::INFINITY;
    loop {
        let dt = run_batch(batch);
        done += batch;
        best = best.min(dt as f64 / batch as f64);
        let elapsed = start.elapsed().as_nanos() as u64;
        if elapsed >= warmup_ns && done >= 10 {
            return (done, elapsed, best);
        }
        if dt < 10_000_000 && batch < (1 << 40) {
            batch *= 2;
        }
    }
}

/// Iterations per sample so that a sample lasts at least `min_sample_ns` with a 25% margin,
/// based on the fastest warm-up batch.
fn iters_for(min_sample_ns: u64, best_ns_per_iter: f64) -> u64 {
    let per = best_ns_per_iter.max(1e-3);
    ((min_sample_ns as f64 * 1.25) / per).ceil().clamp(1.0, 1e12) as u64
}

impl Bencher {
    fn new(mode: BenchMode) -> Self {
        Bencher { mode, result: None, uses_setup: false }
    }

    fn set(&mut self, r: Result<Measured, String>) {
        if self.result.is_some() {
            self.result = Some(Err("iter()/iter_with_setup() called more than once".into()));
        } else {
            self.result = Some(r);
        }
    }

    /// Measures `f`. Its return value is passed through [`black_box`] and dropped inside the
    /// measured region.
    pub fn iter<R>(&mut self, mut f: impl FnMut() -> R) {
        let r = match self.mode {
            BenchMode::Wall { warmup_ns, samples, min_sample_ns, fixed_k } => {
                let mut timed = |k: u64| {
                    let t0 = Instant::now();
                    for _ in 0..k {
                        black_box(f());
                    }
                    t0.elapsed().as_nanos() as u64
                };
                let (warmup_iters, warm_ns, best) = warm_up(warmup_ns, &mut timed);
                let k = fixed_k.unwrap_or_else(|| iters_for(min_sample_ns, best));
                let samples_ns = (0..samples).map(|_| timed(k)).collect();
                Ok(Measured::Wall(WallMeasure {
                    iters_per_sample: k,
                    warmup_iters,
                    warmup_ns: warm_ns,
                    samples_ns,
                }))
            }
            BenchMode::Icount { iters, variant } => {
                if variant == Variant::SetupOnly {
                    Err("setup-only icount variant requested for a benchmark without setup".into())
                } else {
                    let n = black_box(iters);
                    for _ in 0..n {
                        black_box(f());
                    }
                    Ok(Measured::Icount)
                }
            }
            BenchMode::Calibrate { warmup_ns } => {
                let (iters, _, best) = warm_up(warmup_ns, |k| {
                    let t0 = Instant::now();
                    for _ in 0..k {
                        black_box(f());
                    }
                    t0.elapsed().as_nanos() as u64
                });
                Ok(Measured::Calibrate { best_ns_per_iter: best, iters })
            }
            BenchMode::Alloc { iters } => {
                black_box(f());
                let s0 = alloc::snapshot();
                alloc::reset_peak();
                for _ in 0..iters {
                    black_box(f());
                }
                let s1 = alloc::snapshot();
                Ok(Measured::Alloc(alloc_measure(iters, &s0, &s1)))
            }
        };
        self.set(r);
    }

    /// Measures `routine` on inputs produced by `setup`; setup is excluded from the measurement.
    ///
    /// - wall: per sample, `k` inputs are built first (untimed), then the `k` routine calls are
    ///   timed; outputs are collected and dropped after the timer stops.
    /// - icount: runs (setup + routine) and (setup only) at N, 2N, 3N iterations and subtracts,
    ///   so the count is routine + drop(output) − drop(input).
    /// - alloc: inputs are built before, outputs dropped after the counted region.
    pub fn iter_with_setup<I, R>(&mut self, mut setup: impl FnMut() -> I, mut routine: impl FnMut(I) -> R) {
        self.uses_setup = true;
        let mut batch = |k: u64| -> u64 {
            let mut inputs: Vec<I> = (0..k).map(|_| setup()).collect();
            let mut outputs: Vec<R> = Vec::with_capacity(inputs.len());
            let t0 = Instant::now();
            // `drain` (not `into_iter`) so that freeing the input buffer is outside the timer.
            for x in inputs.drain(..) {
                outputs.push(black_box(routine(black_box(x))));
            }
            let dt = t0.elapsed().as_nanos() as u64;
            drop(outputs);
            drop(inputs);
            dt
        };
        let r = match self.mode {
            BenchMode::Wall { warmup_ns, samples, min_sample_ns, fixed_k } => {
                let (warmup_iters, warm_ns, best) = warm_up(warmup_ns, &mut batch);
                let k = fixed_k.unwrap_or_else(|| iters_for(min_sample_ns, best));
                let samples_ns = (0..samples).map(|_| batch(k)).collect();
                Ok(Measured::Wall(WallMeasure {
                    iters_per_sample: k,
                    warmup_iters,
                    warmup_ns: warm_ns,
                    samples_ns,
                }))
            }
            BenchMode::Calibrate { warmup_ns } => {
                // Calibration sizes N for icount, whose runs execute setup + routine per iteration
                // (plus setup alone for the subtraction), so it times exactly that loop. Timing the
                // routine alone made N, and the valgrind runs, too long by the setup/routine cost
                // ratio when the setup is expensive.
                let (iters, _, best) = warm_up(warmup_ns, |k| {
                    let t0 = Instant::now();
                    for _ in 0..k {
                        let x = setup();
                        black_box(routine(black_box(x)));
                    }
                    t0.elapsed().as_nanos() as u64
                });
                Ok(Measured::Calibrate { best_ns_per_iter: best, iters })
            }
            BenchMode::Icount { iters, variant } => {
                let n = black_box(iters);
                match variant {
                    Variant::Full => {
                        for _ in 0..n {
                            let x = setup();
                            black_box(routine(black_box(x)));
                        }
                    }
                    Variant::SetupOnly => {
                        for _ in 0..n {
                            black_box(setup());
                        }
                    }
                }
                Ok(Measured::Icount)
            }
            BenchMode::Alloc { iters } => {
                // Warm-up iteration (not counted).
                let x = setup();
                black_box(routine(black_box(x)));
                let mut inputs: Vec<I> = (0..iters).map(|_| setup()).collect();
                let mut outputs: Vec<R> = Vec::with_capacity(inputs.len());
                let s0 = alloc::snapshot();
                alloc::reset_peak();
                for x in inputs.drain(..) {
                    outputs.push(black_box(routine(black_box(x))));
                }
                let s1 = alloc::snapshot();
                drop(outputs);
                drop(inputs);
                Ok(Measured::Alloc(alloc_measure(iters, &s0, &s1)))
            }
        };
        self.set(r);
    }
}

fn alloc_measure(iters: u64, s0: &alloc::AllocSnapshot, s1: &alloc::AllocSnapshot) -> AllocMeasure {
    let tags = (0..alloc::MAX_TAGS)
        .filter_map(|i| {
            let d = s1.tags[i].since(&s0.tags[i]);
            (!d.is_zero()).then(|| (alloc::tag_from_index(i), d))
        })
        .collect();
    AllocMeasure {
        iters,
        global: s1.global.since(&s0.global),
        tags,
        net_live_bytes: s1.live_bytes - s0.live_bytes,
        peak_above_start: (s1.peak_live_bytes - s0.live_bytes).max(0),
    }
}

/// Context computed once per parent run.
#[derive(Debug, Clone)]
struct Ctx {
    machine: Json,
    toolchain: Json,
    git: Json,
    exe: PathBuf,
    valgrind_version: Option<String>,
}

/// Collects benchmark registrations and runs them according to the [`Config`] and the process
/// role. Obtained only inside [`crate::main`] / [`crate::run`] / [`crate::run_with_config`].
#[derive(Debug)]
pub struct Runner {
    cfg: Config,
    child: Option<ChildSpec>,
    seen: Vec<String>,
    matched: usize,
    records: Vec<Json>,
    error: Option<String>,
    ctx: Option<Ctx>,
    tmp_seq: u64,
    /// Process-unique number of this runner (scratch directory name).
    instance: u64,
    noted_target_cpu: bool,
}

fn tail(s: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = s.lines().collect();
    let start = lines.len().saturating_sub(max_lines);
    let mut t = lines[start..].join("\n");
    if t.len() > 4000 {
        let mut cut = t.len() - 4000;
        while !t.is_char_boundary(cut) {
            cut += 1;
        }
        t = t[cut..].to_string();
    }
    t
}

/// Formats nanoseconds with a unit and 4 significant digits.
pub fn fmt_ns(ns: f64) -> String {
    if !ns.is_finite() {
        return format!("{ns}");
    }
    let (v, unit) = if ns.abs() < 1e3 {
        (ns, "ns")
    } else if ns.abs() < 1e6 {
        (ns / 1e3, "us")
    } else if ns.abs() < 1e9 {
        (ns / 1e6, "ms")
    } else {
        (ns / 1e9, "s")
    };
    let digits = if v.abs() >= 100.0 {
        1
    } else if v.abs() >= 10.0 {
        2
    } else {
        3
    };
    format!("{v:.digits$} {unit}")
}

/// File name for an id: characters outside `[A-Za-z0-9._-]` and a leading '.' become '_'.
pub fn sanitize_id(id: &str) -> String {
    let mut s: String = id
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') { c } else { '_' })
        .collect();
    if s.starts_with('.') {
        s.replace_range(0..1, "_");
    }
    s
}

fn validate_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.len() > 200 || id.chars().any(char::is_control) {
        return Err(format!("invalid benchmark id {id:?} (1..=200 printable characters)"));
    }
    Ok(())
}

struct ArmSpec {
    label: Option<&'static str>,
    child_arm: &'static str,
    exe: PathBuf,
    external: bool,
}

/// One arm's finished icount measurement for one LL geometry.
struct IcountArm {
    harness: Json,
    body: Vec<(&'static str, Json)>,
    per_iter: BTreeMap<String, f64>,
    exact: bool,
    stderr_tail: String,
    toolchain: Option<Json>,
}

/// Result of one cachegrind run.
struct CgRun {
    toolchain: Option<Json>,
    totals: BTreeMap<String, u64>,
    uses_setup: bool,
    stderr: String,
    desc: Vec<String>,
}

impl Runner {
    fn new(cfg: Config, child: Option<ChildSpec>) -> Self {
        Runner {
            cfg,
            child,
            seen: Vec::new(),
            matched: 0,
            records: Vec::new(),
            error: None,
            ctx: None,
            tmp_seq: 0,
            instance: RUNNER_INSTANCE.fetch_add(1, Ordering::Relaxed),
            noted_target_cpu: false,
        }
    }

    /// Scratch directory for this runner's cachegrind output files: unique per process **and**
    /// per runner, so concurrent runners in one process never share (or remove) each other's files.
    fn cg_dir(&self) -> PathBuf {
        std::env::temp_dir().join(format!("vx-bench-{}-{}", std::process::id(), self.instance))
    }

    /// Registers and (depending on role and filters) runs a benchmark.
    pub fn bench<F: FnMut(&mut Bencher)>(&mut self, id: &str, params: Params, mut f: F) {
        let mut fns: [&mut dyn FnMut(&mut Bencher); 1] = [&mut f];
        self.dispatch(id, &params, &mut fns);
    }

    /// Registers an in-binary A/B pair measured with interleaved invocations (ABAB). Arm B's
    /// record carries the ratio B/A. Use the same closure twice for an A/A noise calibration.
    pub fn bench_ab<FA: FnMut(&mut Bencher), FB: FnMut(&mut Bencher)>(
        &mut self,
        id: &str,
        params: Params,
        mut fa: FA,
        mut fb: FB,
    ) {
        let mut fns: [&mut dyn FnMut(&mut Bencher); 2] = [&mut fa, &mut fb];
        self.dispatch(id, &params, &mut fns);
    }

    fn fail(&mut self, e: String) {
        if self.error.is_none() {
            self.error = Some(e);
        }
    }

    fn dispatch(&mut self, id: &str, params: &Params, fns: &mut [&mut dyn FnMut(&mut Bencher)]) {
        if self.error.is_some() {
            return;
        }
        if let Err(e) = validate_id(id) {
            return self.fail(e);
        }
        if let Some(k) = params.repeated_key() {
            return self.fail(format!("benchmark {id:?}: params key {k:?} given twice"));
        }
        if self.seen.iter().any(|s| s == id) {
            return self.fail(format!("duplicate benchmark id {id:?}"));
        }
        self.seen.push(id.to_string());
        if let Some(spec) = self.child.clone() {
            if spec.id == id {
                run_child(&spec, fns);
            }
            return;
        }
        if self.cfg.mode == Mode::List {
            println!("{id}{}", if fns.len() == 2 { "  (A/B)" } else { "" });
            return;
        }
        if !self.cfg.selects(id) {
            return;
        }
        self.matched += 1;
        let r = match self.cfg.mode {
            Mode::Wall => self.run_wall(id, params, fns.len() == 2),
            Mode::Icount => self.run_icount(id, params, fns.len() == 2),
            Mode::Alloc => self.run_alloc(id, params, fns),
            Mode::List => Ok(()),
        };
        if let Err(e) = r {
            self.fail(format!("benchmark {id:?}: {e}"));
        }
    }

    fn finish(self) -> Result<Vec<Json>, String> {
        if let Some(e) = self.error {
            return Err(e);
        }
        if self.cfg.mode != Mode::List && self.matched == 0 {
            return Err(if self.seen.is_empty() {
                "no benchmarks were registered".to_string()
            } else {
                format!("no benchmark id matched the filters {:?}", self.cfg.filters)
            });
        }
        Ok(self.records)
    }

    fn ctx(&mut self) -> Result<Ctx, String> {
        if let Some(c) = &self.ctx {
            return Ok(c.clone());
        }
        let cwd = std::env::current_dir().map_err(|e| format!("current_dir: {e}"))?;
        let exe = std::env::current_exe().map_err(|e| format!("current_exe: {e}"))?;
        let c = Ctx {
            machine: machine::machine().to_json(),
            toolchain: machine::toolchain().to_json(),
            git: machine::git_info(&cwd).to_json(),
            exe,
            valgrind_version: None,
        };
        self.ctx = Some(c.clone());
        Ok(c)
    }

    fn arms(&self, ab: bool, exe: &Path) -> Result<Vec<ArmSpec>, String> {
        Ok(match (&self.cfg.b_exe, ab) {
            (Some(_), true) => {
                return Err("--b-exe cannot be combined with an in-binary A/B benchmark".into());
            }
            (Some(b), false) => vec![
                ArmSpec { label: Some("A"), child_arm: "-", exe: exe.to_path_buf(), external: false },
                ArmSpec { label: Some("B"), child_arm: "-", exe: resolve_b_exe(b)?, external: true },
            ],
            (None, true) => vec![
                ArmSpec { label: Some("A"), child_arm: "A", exe: exe.to_path_buf(), external: false },
                ArmSpec { label: Some("B"), child_arm: "B", exe: exe.to_path_buf(), external: false },
            ],
            (None, false) => {
                vec![ArmSpec { label: None, child_arm: "-", exe: exe.to_path_buf(), external: false }]
            }
        })
    }

    /// Spawns one child (optionally under `prefix` = valgrind + args) and returns its parsed
    /// result line and stderr.
    fn spawn_child(
        &self,
        exe: &Path,
        prefix: Option<(&str, &[String])>,
        env: &[(&str, String)],
    ) -> Result<(Json, String), String> {
        let mut cmd = match prefix {
            Some((prog, pre)) => {
                let mut c = Command::new(prog);
                c.args(pre).arg(exe);
                c
            }
            None => Command::new(exe),
        };
        cmd.args(std::env::args_os().skip(1));
        for (k, v) in env {
            cmd.env(k, v);
        }
        cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let out = cmd.output().map_err(|e| format!("cannot spawn {}: {e}", exe.display()))?;
        let stdout = String::from_utf8_lossy(&out.stdout);
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        let mut line = None;
        for l in stdout.lines() {
            if let Some(rest) = l.strip_prefix(LINE_PREFIX) {
                line = Some(rest.to_string());
            } else if !self.cfg.quiet {
                eprintln!("[child stdout] {l}");
            }
        }
        if !out.status.success() {
            return Err(format!(
                "child process failed ({}); refusing to record. stderr tail:\n{}",
                out.status,
                tail(&stderr, 25)
            ));
        }
        let line = line
            .ok_or_else(|| format!("child produced no result line; stderr tail:\n{}", tail(&stderr, 25)))?;
        let j = json::parse(&line).map_err(|e| format!("child result line: {e}"))?;
        if j.get("proto").and_then(Json::as_u64) != Some(PROTOCOL) {
            return Err("child result line has the wrong protocol version".into());
        }
        Ok((j, stderr))
    }

    fn child_env(
        &self,
        role: &str,
        id: &str,
        arm: &str,
        iters: u64,
        warmup_ns: u64,
        variant: &str,
    ) -> Vec<(&'static str, String)> {
        vec![
            (ENV_CHILD, role.to_string()),
            (ENV_PROTO, PROTOCOL.to_string()),
            (ENV_ID, id.to_string()),
            (ENV_ARM, arm.to_string()),
            // Fixed width so that the child's environment block has the same size for every N
            // (icount subtraction; report 07 §3.2 on environment-size bias).
            (ENV_ITERS, format!("{iters:020}")),
            (ENV_WARMUP_NS, format!("{warmup_ns:020}")),
            (ENV_SAMPLES, format!("{:010}", self.cfg.samples)),
            (ENV_MIN_SAMPLE_NS, format!("{:020}", self.cfg.min_sample_ns)),
            (ENV_VARIANT, variant.to_string()),
        ]
    }

    /// Common record header. `exe_toolchain` is the toolchain reported by the measured
    /// executable's children (it differs from this process's for `--b-exe`); `external` marks an
    /// executable other than this one, whose source commit the harness cannot know.
    #[allow(clippy::too_many_arguments)]
    fn header(
        &self,
        ctx: &Ctx,
        id: &str,
        kind: &str,
        arm: Option<&str>,
        date: &str,
        env: &EnvInfo,
        exe_toolchain: Option<&Json>,
        external: bool,
    ) -> ObjBuilder {
        let git = if external {
            ObjBuilder::new()
                .put("commit", Json::Null)
                .put("dirty", Json::Null)
                .put("note", Json::str("external executable (--b-exe): source commit unknown to the harness"))
                .build()
        } else {
            ctx.git.clone()
        };
        ObjBuilder::new()
            .put("schema", Json::str(SCHEMA))
            .put("id", Json::str(id))
            .put("kind", Json::str(kind))
            .put("arm", Json::opt_str(arm))
            .put("git", git)
            .put("date_utc", Json::str(date))
            .put("command", Json::str(&self.cfg.command))
            .put("machine", ctx.machine.clone())
            .put(
                "toolchain",
                match (exe_toolchain, external) {
                    (Some(t), _) => t.clone(),
                    // Never attribute this process's toolchain to another executable.
                    (None, true) => Json::Null,
                    (None, false) => ctx.toolchain.clone(),
                },
            )
            .put("env", env.to_json())
    }

    fn emit(&mut self, id: &str, rec: Json) -> Result<(), String> {
        let line = rec.to_compact();
        let path = match &self.cfg.out {
            // run_with_config refuses this before anything is measured.
            Output::Unset => return Err(NO_OUTPUT.to_string()),
            Output::Dir(d) => Some(d.join(format!("{}.jsonl", sanitize_id(id)))),
            Output::File(f) => Some(f.clone()),
            Output::Stdout => {
                println!("{line}");
                None
            }
            Output::Discard => None,
        };
        if let Some(p) = path {
            if let Some(dir) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
                std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
            }
            let mut f = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(&p)
                .map_err(|e| format!("open {}: {e}", p.display()))?;
            writeln!(f, "{line}").map_err(|e| format!("write {}: {e}", p.display()))?;
            if !self.cfg.quiet {
                eprintln!("    -> {}", p.display());
            }
        }
        self.records.push(rec);
        Ok(())
    }

    fn note_load(&self, env: &EnvInfo) {
        if let Some(l) = env.load_start
            && l[0] > 1.5
            && !self.cfg.quiet
        {
            eprintln!(
                "    note: 1-minute load average was {:.2} (> 1.5) at the start; ADR 0004 §5 says to discard \
                 wall-time runs that start above 1.5 (the gate treats them as inconclusive)",
                l[0]
            );
        }
    }

    // ----------------------------------------------------------------------------------------
    // wall
    // ----------------------------------------------------------------------------------------

    fn run_wall(&mut self, id: &str, params: &Params, ab: bool) -> Result<(), String> {
        let ctx = self.ctx()?;
        let arms = self.arms(ab, &ctx.exe)?;
        let date = machine::now_utc();
        let start = machine::load_snapshot();
        let mut k: Vec<Option<u64>> = vec![None; arms.len()];
        let mut raw: Vec<Vec<Vec<u64>>> = vec![Vec::new(); arms.len()];
        let mut warm_min: Vec<u64> = vec![u64::MAX; arms.len()];
        let mut warm_ns_min: Vec<u64> = vec![u64::MAX; arms.len()];
        let mut last_stderr = vec![String::new(); arms.len()];
        let mut arm_tc: Vec<Option<Json>> = vec![None; arms.len()];
        let warmup_ns = self.cfg.warmup_ms.saturating_mul(1_000_000);
        for _inv in 0..self.cfg.invocations {
            for (ai, arm) in arms.iter().enumerate() {
                let env = self.child_env("wall", id, arm.child_arm, k[ai].unwrap_or(0), warmup_ns, "full");
                let (j, stderr) = self.spawn_child(&arm.exe, None, &env)?;
                let kk =
                    j.get("iters_per_sample").and_then(Json::as_u64).ok_or("child: no iters_per_sample")?;
                let samples: Vec<u64> = j
                    .get("samples_ns")
                    .and_then(Json::as_array)
                    .ok_or("child: no samples_ns")?
                    .iter()
                    .map(|v| v.as_u64().ok_or("child: bad sample"))
                    .collect::<Result<_, _>>()?;
                if samples.len() != self.cfg.samples as usize {
                    return Err(format!(
                        "child returned {} samples, expected {}",
                        samples.len(),
                        self.cfg.samples
                    ));
                }
                if let Some(prev) = k[ai]
                    && prev != kk
                {
                    return Err(format!("child used {kk} iterations per sample, expected {prev}"));
                }
                k[ai] = Some(kk);
                warm_min[ai] = warm_min[ai].min(j.get("warmup_iters").and_then(Json::as_u64).unwrap_or(0));
                warm_ns_min[ai] = warm_ns_min[ai].min(j.get("warmup_ns").and_then(Json::as_u64).unwrap_or(0));
                raw[ai].push(samples);
                last_stderr[ai] = stderr;
                if arm_tc[ai].is_none() {
                    arm_tc[ai] = j.get("toolchain").cloned();
                }
            }
        }
        let end = machine::load_snapshot();
        let env = machine::env_info(&start, &end);
        let boot = self.cfg.bootstrap;
        let per_iter: Vec<Vec<Vec<f64>>> = raw
            .iter()
            .zip(&k)
            .map(|(inv, kk)| {
                let kk = kk.unwrap_or(1) as f64;
                inv.iter().map(|s| s.iter().map(|&ns| ns as f64 / kk).collect()).collect()
            })
            .collect();
        let ratio =
            if arms.len() == 2 { stats::ratio_of_medians(&per_iter[0], &per_iter[1], &boot) } else { None };
        for (ai, arm) in arms.iter().enumerate() {
            let summ = stats::summarize(&per_iter[ai], &boot);
            let kk = k[ai].unwrap_or(0);
            let short = raw[ai].iter().flatten().filter(|&&ns| ns < self.cfg.min_sample_ns).count() as u64;
            let min_sample = raw[ai].iter().flatten().copied().min().unwrap_or(0);
            let harness = ObjBuilder::new()
                .put("mode", Json::str("wall"))
                .put("protocol", Json::str(if self.cfg.wall_protocol_full() { "full" } else { "reduced" }))
                .put("warmup_ms", Json::u64(self.cfg.warmup_ms))
                .put("samples", Json::u64(u64::from(self.cfg.samples)))
                .put("invocations", Json::u64(u64::from(self.cfg.invocations)))
                .put("min_sample_ns", Json::u64(self.cfg.min_sample_ns))
                .put("iters_per_sample", Json::u64(kk))
                .put("interleaving", Json::str(if arms.len() == 2 { "ABAB" } else { "none" }))
                .put("exe", Json::str(arm.exe.display().to_string()))
                .put("load_ok", Json::Bool(env.load_start.is_none_or(|l| l[0] <= 1.5)))
                .put("bootstrap", bootstrap_json(&boot))
                .build();
            let summary = summary_json(&summ, "ns/iter", boot.confidence);
            let counters = ObjBuilder::new()
                .put("min_sample_ns_observed", Json::u64(min_sample))
                .put("samples", Json::u64(summ.n as u64))
                .put("short_samples", Json::u64(short))
                .put("warmup_iters_min", Json::u64(warm_min[ai]))
                .put("warmup_ns_min", Json::u64(warm_ns_min[ai]))
                .build();
            let raw_json = ObjBuilder::new()
                .put("iters_per_sample", Json::u64(kk))
                .put(
                    "samples_ns",
                    Json::Arr(
                        raw[ai]
                            .iter()
                            .map(|s| Json::Arr(s.iter().map(|&v| Json::u64(v)).collect()))
                            .collect(),
                    ),
                )
                .build();
            let mut rec = self
                .header(&ctx, id, "wall", arm.label, &date, &env, arm_tc[ai].as_ref(), arm.external)
                .put("harness", harness)
                .put("params", params.to_json())
                .put("summary", summary)
                .put("counters", counters)
                .put("raw", raw_json);
            if ai == 1
                && let Some(r) = ratio
            {
                rec = rec.put(
                    "ab",
                    ObjBuilder::new()
                        .put("baseline_arm", Json::str("A"))
                        .put("metric", Json::str("median ns/iter"))
                        .put("ratio", Json::f64(r.ratio))
                        .put("ci95", Json::f64_array(&[r.lo, r.hi]))
                        .put("ci_excludes_1", Json::Bool(r.excludes_one()))
                        .build(),
                );
            }
            let rec = rec
                .put("exit_status", Json::u64(0))
                .put("stderr_tail", Json::str(tail(&last_stderr[ai], 10)))
                .put("artifact_exists", Json::Null)
                .build();
            if !self.cfg.quiet {
                let ci =
                    summ.ci.map_or("n/a".to_string(), |(lo, hi)| format!("[{}, {}]", fmt_ns(lo), fmt_ns(hi)));
                eprintln!(
                    "wall   {id}{}  median {}/iter  CI95 {}  min {}  max {}  MAD {}  n={} ({} inv x {}, k={})",
                    arm.label.map_or(String::new(), |l| format!(" [{l}]")),
                    fmt_ns(summ.median),
                    ci,
                    fmt_ns(summ.min),
                    fmt_ns(summ.max),
                    fmt_ns(summ.mad),
                    summ.n,
                    summ.groups,
                    self.cfg.samples,
                    kk
                );
                if ai == 1
                    && let Some(r) = ratio
                {
                    eprintln!(
                        "       {id} ratio B/A {:.4}  CI95 [{:.4}, {:.4}]  CI excludes 1: {}",
                        r.ratio,
                        r.lo,
                        r.hi,
                        if r.excludes_one() { "yes" } else { "no" }
                    );
                }
            }
            self.emit(id, rec)?;
        }
        self.note_load(&env);
        if !self.cfg.wall_protocol_full() && !self.cfg.quiet {
            eprintln!(
                "    note: settings are below the wall protocol minimums; record marked \"protocol\": \"reduced\""
            );
        }
        Ok(())
    }

    // ----------------------------------------------------------------------------------------
    // icount
    // ----------------------------------------------------------------------------------------

    fn valgrind_version(&mut self) -> Result<String, String> {
        if let Some(v) = self.ctx.as_ref().and_then(|c| c.valgrind_version.clone()) {
            return Ok(v);
        }
        let o = Command::new(&self.cfg.valgrind).arg("--version").output().map_err(|e| {
            format!("icount mode needs valgrind, but '{}' cannot be run: {e}", self.cfg.valgrind)
        })?;
        if !o.status.success() {
            return Err(format!("'{} --version' failed", self.cfg.valgrind));
        }
        let v = String::from_utf8_lossy(&o.stdout).trim().to_string();
        if let Some(c) = self.ctx.as_mut() {
            c.valgrind_version = Some(v.clone());
        }
        Ok(v)
    }

    fn cg_run(
        &mut self,
        arm: &ArmSpec,
        id: &str,
        ll: &CacheGeometry,
        iters: u64,
        variant: Variant,
    ) -> Result<CgRun, String> {
        self.tmp_seq += 1;
        let dir = self.cg_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
        let file = dir.join(format!("cg-{:06}.out", self.tmp_seq));
        let file_s = file.to_string_lossy().into_owned();
        let pre = cachegrind::valgrind_args(ll, &file_s);
        let variant_s = if variant == Variant::Full { "full" } else { "setup" };
        let env = self.child_env("icount", id, arm.child_arm, iters, 0, variant_s);
        let valgrind = self.cfg.valgrind.clone();
        let (j, stderr) = self.spawn_child(&arm.exe, Some((&valgrind, &pre)), &env)?;
        let text = std::fs::read_to_string(&file).map_err(|e| {
            format!("cachegrind output {} missing after a successful run: {e}", file.display())
        })?;
        let cg: CgOut = cachegrind::parse_cg_out(&text)?;
        if self.cfg.keep_cg {
            if !self.cfg.quiet {
                eprintln!("    kept {}", file.display());
            }
        } else {
            let _ = std::fs::remove_file(&file);
        }
        Ok(CgRun {
            toolchain: j.get("toolchain").cloned(),
            totals: cg.totals,
            uses_setup: j.get("uses_setup").and_then(Json::as_bool).unwrap_or(false),
            stderr,
            desc: cg.desc,
        })
    }

    fn icount_iters(&mut self, id: &str, arm: &ArmSpec) -> Result<u64, String> {
        if let Some(n) = self.cfg.icount_iters {
            return Ok(n);
        }
        let env = self.child_env("calibrate", id, arm.child_arm, 0, ICOUNT_CALIBRATION_WARMUP_NS, "full");
        let (j, _) = self.spawn_child(&arm.exe, None, &env)?;
        let best =
            j.get("best_ns_per_iter").and_then(Json::as_f64).ok_or("calibration: no best_ns_per_iter")?;
        let target = self.cfg.icount_target_ms * 1e6;
        let n = (target / best.max(1e-3)).ceil().clamp(1.0, 1e9) as u64;
        Ok(n.div_ceil(ICOUNT_ITER_GRANULE) * ICOUNT_ITER_GRANULE)
    }

    /// The AVX-512 refusal also covers an external arm B (`--b-exe`): this binary's `cfg!` says
    /// nothing about another executable, and under valgrind an AVX-512 build dies with SIGILL
    /// instead of a clear message. A short native child (calibration role, no warm-up time, so
    /// about 15 iterations) reports the executable's toolchain, whose target features decide.
    fn refuse_external_avx512(&self, id: &str, arm: &ArmSpec) -> Result<(), String> {
        let env = self.child_env("calibrate", id, arm.child_arm, 0, 0, "full");
        let (j, _) = self.spawn_child(&arm.exe, None, &env)?;
        let features: Vec<&str> = j
            .path(&["toolchain", "target_features"])
            .and_then(Json::as_array)
            .map(|a| a.iter().filter_map(Json::as_str).collect())
            .unwrap_or_default();
        if machine::features_contain_avx512(&features) {
            return Err(format!("--b-exe {}: {}", arm.exe.display(), cachegrind::avx512_refusal(&features)));
        }
        Ok(())
    }

    fn run_icount(&mut self, id: &str, params: &Params, ab: bool) -> Result<(), String> {
        if machine::compiled_with_avx512() {
            return Err(cachegrind::avx512_refusal(&machine::toolchain().target_features));
        }
        // Create the cached context first: valgrind_version() stores the version in it.
        self.ctx()?;
        let vg_version = self.valgrind_version()?;
        let ctx = self.ctx()?;
        let arms = self.arms(ab, &ctx.exe)?;
        let tc = machine::toolchain();
        if tc.target_cpu != "x86-64-v3" && !self.noted_target_cpu && !self.cfg.quiet {
            eprintln!(
                "    note: target_cpu is {:?}; the icount baseline is x86-64-v3 (ADR 0004 R2). Counts are comparable \
                 only between builds with the same target_cpu.",
                tc.target_cpu
            );
            self.noted_target_cpu = true;
        }
        for arm in arms.iter().filter(|a| a.external) {
            self.refuse_external_avx512(id, arm)?;
        }
        let date = machine::now_utc();
        let start = machine::load_snapshot();
        let n = self.icount_iters(id, &arms[0])?;
        let lls = self.cfg.ll.clone();
        for ll in &lls {
            let mut per_arm: Vec<IcountArm> = Vec::new();
            for arm in &arms {
                let mut full = Vec::new();
                for m in 1..=3u64 {
                    full.push(self.cg_run(arm, id, ll, m * n, Variant::Full)?);
                }
                let uses_setup = full[0].uses_setup;
                let mut setup = Vec::new();
                if uses_setup {
                    for m in 1..=3u64 {
                        setup.push(self.cg_run(arm, id, ll, m * n, Variant::SetupOnly)?);
                    }
                }
                let events: Vec<String> = full[0].totals.keys().cloned().collect();
                for r in full.iter().chain(&setup) {
                    if r.totals.keys().ne(events.iter()) {
                        return Err("cachegrind runs reported different event sets".into());
                    }
                }
                let get = |runs: &Vec<CgRun>, m: usize, e: &str| -> i128 {
                    runs.get(m).map_or(0, |r| i128::from(r.totals[e]))
                };
                let mut counters = ObjBuilder::new();
                let mut per_iter = ObjBuilder::new();
                let mut check = ObjBuilder::new();
                let mut per_iter_map = BTreeMap::new();
                let mut d_ir = (0i128, 0i128);
                for (prefix, runs) in [("", &full), ("setup.", &setup)] {
                    if runs.is_empty() {
                        continue;
                    }
                    for e in &events {
                        for (m, tag) in [(0usize, "N"), (1, "2N"), (2, "3N")] {
                            counters.push(&format!("{prefix}{tag}.{e}"), Json::u64(runs[m].totals[e]));
                        }
                    }
                }
                for e in &events {
                    let d1 = (get(&full, 1, e) - get(&full, 0, e)) - (get(&setup, 1, e) - get(&setup, 0, e));
                    let d2 = (get(&full, 2, e) - get(&full, 1, e)) - (get(&setup, 2, e) - get(&setup, 1, e));
                    let v1 = d1 as f64 / n as f64;
                    let v2 = d2 as f64 / n as f64;
                    per_iter.push(e, Json::f64(v1));
                    check.push(e, Json::f64(v2));
                    per_iter_map.insert(e.clone(), v1);
                    if e == "Ir" {
                        d_ir = (d1, d2);
                    }
                }
                let exact = d_ir.0 == d_ir.1;
                let (a, b) = (d_ir.0 as f64 / n as f64, d_ir.1 as f64 / n as f64);
                let summary = ObjBuilder::new()
                    .put("unit", Json::str("Ir/iter"))
                    .put("n", Json::u64(2))
                    .put("median", Json::f64(0.5 * (a + b)))
                    .put("ci95", Json::Null)
                    .put("mad", Json::f64(0.5 * (a - b).abs()))
                    .put("min", Json::f64(a.min(b)))
                    .put("max", Json::f64(a.max(b)))
                    .build();
                let cache = ObjBuilder::new()
                    .put("I1", Json::str(cachegrind::L1_ARG))
                    .put("D1", Json::str(cachegrind::L1_ARG))
                    .put("LL", Json::str(ll.arg()))
                    .put("ll_preset", Json::str(&ll.name))
                    .put("simulated", Json::Arr(full[0].desc.iter().map(Json::str).collect()))
                    .build();
                let mut cmdline = vec![self.cfg.valgrind.clone()];
                cmdline.extend(cachegrind::valgrind_args(ll, "<tmp>"));
                cmdline.push(arm.exe.display().to_string());
                cmdline.extend(lossy_process_args().into_iter().skip(1));
                let harness = ObjBuilder::new()
                    .put("mode", Json::str("icount"))
                    .put("tool", Json::str("cachegrind"))
                    .put("valgrind", Json::str(&vg_version))
                    .put("iters", Json::u64(n))
                    .put("multipliers", Json::Arr(vec![Json::u64(1), Json::u64(2), Json::u64(3)]))
                    .put("uses_setup", Json::Bool(uses_setup))
                    .put("method", Json::str(if uses_setup {
                        "per_iter = ((F(2N)-F(N)) - (S(2N)-S(N)))/N; check uses 3N-2N; F = setup+routine, S = setup only"
                    } else {
                        "per_iter = (C(2N)-C(N))/N; check = (C(3N)-C(2N))/N"
                    }))
                    .put("ir_exact", Json::Bool(exact))
                    .put("cache", cache)
                    .put("child_command", Json::str(cmdline.iter().map(|s| shell_quote(s)).collect::<Vec<_>>().join(" ")))
                    .put("exe", Json::str(arm.exe.display().to_string()))
                    .build();
                per_arm.push(IcountArm {
                    harness,
                    body: vec![
                        ("summary", summary),
                        ("counters", counters.build()),
                        ("per_iter", per_iter.build()),
                        ("per_iter_check", check.build()),
                    ],
                    per_iter: per_iter_map,
                    exact,
                    stderr_tail: tail(&full[2].stderr, 10),
                    toolchain: full[0].toolchain.clone(),
                });
            }
            let end = machine::load_snapshot();
            let env = machine::env_info(&start, &end);
            let base_ir = per_arm[0].per_iter.get("Ir").copied();
            let base_exact = per_arm[0].exact;
            for (ai, a) in per_arm.into_iter().enumerate() {
                let arm = &arms[ai];
                let (pim, exact) = (&a.per_iter, a.exact);
                let mut rec = self
                    .header(&ctx, id, "icount", arm.label, &date, &env, a.toolchain.as_ref(), arm.external)
                    .put("harness", a.harness)
                    .put("params", params.to_json());
                for (key, v) in a.body {
                    rec = rec.put(key, v);
                }
                if ai == 1 {
                    let ratio = match (base_ir, pim.get("Ir")) {
                        (Some(a), Some(b)) if a != 0.0 => Json::f64(b / a),
                        _ => Json::Null,
                    };
                    rec = rec.put(
                        "ab",
                        ObjBuilder::new()
                            .put("baseline_arm", Json::str("A"))
                            .put("metric", Json::str("Ir/iter"))
                            .put("ratio", ratio)
                            .put("ci95", Json::Null)
                            .put("both_exact", Json::Bool(exact && base_exact))
                            .build(),
                    );
                }
                let rec = rec
                    .put("exit_status", Json::u64(0))
                    .put("stderr_tail", Json::str(a.stderr_tail))
                    .put("artifact_exists", Json::Bool(true))
                    .build();
                if !self.cfg.quiet {
                    let g = |k: &str| pim.get(k).copied().unwrap_or(f64::NAN);
                    eprintln!(
                        "icount {id}{}  LL {}  Ir/iter {:.3}  L1 miss/iter {:.4}  LL miss/iter {:.4}  N={}  Ir exact across N/2N/3N: {}",
                        arm.label.map_or(String::new(), |l| format!(" [{l}]")),
                        ll.name,
                        g("Ir"),
                        g("I1mr") + g("D1mr") + g("D1mw"),
                        g("ILmr") + g("DLmr") + g("DLmw"),
                        n,
                        if exact { "yes" } else { "NO" }
                    );
                }
                self.emit(id, rec)?;
            }
        }
        let _ = std::fs::remove_dir(self.cg_dir());
        Ok(())
    }

    // ----------------------------------------------------------------------------------------
    // alloc
    // ----------------------------------------------------------------------------------------

    fn run_alloc(
        &mut self,
        id: &str,
        params: &Params,
        fns: &mut [&mut dyn FnMut(&mut Bencher)],
    ) -> Result<(), String> {
        if !alloc::installed() {
            return Err("alloc mode needs the counting allocator installed in the benchmark binary:\n  \
                 #[global_allocator]\n  static ALLOC: vx_bench::alloc::CountingAlloc = vx_bench::alloc::CountingAlloc::new();"
                .into());
        }
        if self.cfg.b_exe.is_some() {
            return Err("--b-exe is not supported in alloc mode".into());
        }
        let ctx = self.ctx()?;
        let date = machine::now_utc();
        let labels: &[Option<&str>] = if fns.len() == 2 { &[Some("A"), Some("B")] } else { &[None] };
        let mut base: Option<alloc::Counts> = None;
        for (ai, f) in fns.iter_mut().enumerate() {
            let start = machine::load_snapshot();
            let was = alloc::enabled();
            alloc::set_enabled(true);
            let mut b = Bencher::new(BenchMode::Alloc { iters: self.cfg.alloc_iters });
            f(&mut b);
            alloc::set_enabled(was);
            let m = match b.result {
                None => return Err("benchmark closure did not call iter()/iter_with_setup()".into()),
                Some(Err(e)) => return Err(e),
                Some(Ok(Measured::Alloc(m))) => m,
                Some(Ok(_)) => return Err("internal: unexpected measurement kind".into()),
            };
            let end = machine::load_snapshot();
            let env = machine::env_info(&start, &end);
            let g = m.global;
            let mut counters = ObjBuilder::new()
                .put("allocs", Json::u64(g.allocs))
                .put("deallocs", Json::u64(g.deallocs))
                .put("reallocs", Json::u64(g.reallocs))
                .put("bytes_allocated", Json::u64(g.bytes_allocated))
                .put("bytes_freed", Json::u64(g.bytes_freed))
                .put("peak_live_bytes_above_start", Json::u64(m.peak_above_start as u64));
            for (tag, c) in &m.tags {
                let name = alloc::tag_name(*tag).unwrap_or("?");
                for (k, v) in [
                    ("allocs", c.allocs),
                    ("deallocs", c.deallocs),
                    ("reallocs", c.reallocs),
                    ("bytes_allocated", c.bytes_allocated),
                    ("bytes_freed", c.bytes_freed),
                ] {
                    counters.push(&format!("tag.{name}.{k}"), Json::u64(v));
                }
            }
            let it = m.iters as f64;
            let per_iter = ObjBuilder::new()
                .put("allocs", Json::f64(g.allocs as f64 / it))
                .put("deallocs", Json::f64(g.deallocs as f64 / it))
                .put("reallocs", Json::f64(g.reallocs as f64 / it))
                .put("bytes_allocated", Json::f64(g.bytes_allocated as f64 / it))
                .put("bytes_freed", Json::f64(g.bytes_freed as f64 / it))
                .build();
            let harness = ObjBuilder::new()
                .put("mode", Json::str("alloc"))
                .put("iters", Json::u64(m.iters))
                .put("warmup_iters", Json::u64(1))
                .put("in_process", Json::Bool(true))
                .put("exe", Json::str(ctx.exe.display().to_string()))
                .build();
            let mut rec = self
                .header(&ctx, id, "alloc", labels[ai], &date, &env, None, false)
                .put("harness", harness)
                .put("params", params.to_json())
                .put("summary", Json::Null)
                .put("counters", counters.build())
                .put("per_iter", per_iter)
                .put("net_live_bytes", Json::i64(m.net_live_bytes));
            if ai == 1
                && let Some(a) = base
            {
                rec = rec.put(
                    "ab",
                    ObjBuilder::new()
                        .put("baseline_arm", Json::str("A"))
                        .put("allocs_delta", Json::i64(g.allocs as i64 - a.allocs as i64))
                        .put(
                            "bytes_allocated_delta",
                            Json::i64(g.bytes_allocated as i64 - a.bytes_allocated as i64),
                        )
                        .build(),
                );
            }
            base.get_or_insert(g);
            let rec = rec
                .put("exit_status", Json::Null)
                .put("stderr_tail", Json::Null)
                .put("artifact_exists", Json::Null)
                .build();
            if !self.cfg.quiet {
                eprintln!(
                    "alloc  {id}{}  allocs/iter {:.3}  bytes/iter {:.1}  reallocs/iter {:.3}  peak above start {} B  ({} iters)",
                    labels[ai].map_or(String::new(), |l| format!(" [{l}]")),
                    g.allocs as f64 / it,
                    g.bytes_allocated as f64 / it,
                    g.reallocs as f64 / it,
                    m.peak_above_start,
                    m.iters
                );
            }
            self.emit(id, rec)?;
        }
        Ok(())
    }
}

/// Resolves `--b-exe` to an absolute path. `Command::new` searches `PATH` for a bare name, so
/// `--b-exe mybench` could otherwise run an unrelated program of that name instead of
/// `./mybench`; canonicalising also gives a clear error for a missing file.
fn resolve_b_exe(p: &Path) -> Result<PathBuf, String> {
    std::fs::canonicalize(p).map_err(|e| format!("--b-exe {}: {e}", p.display()))
}

fn bootstrap_json(b: &BootstrapConfig) -> Json {
    ObjBuilder::new()
        .put("resamples", Json::u64(u64::from(b.resamples)))
        .put("seed", Json::u64(b.seed))
        .put("confidence", Json::f64(b.confidence))
        .put("rng", Json::str("splitmix64"))
        .put("method", Json::str("hierarchical percentile bootstrap (invocations, then samples)"))
        .build()
}

/// JSON form of a [`stats::Summary`].
pub fn summary_json(s: &stats::Summary, unit: &str, confidence: f64) -> Json {
    ObjBuilder::new()
        .put("unit", Json::str(unit))
        .put("estimator", Json::str("median of per-invocation medians"))
        .put("n", Json::u64(s.n as u64))
        .put("invocations", Json::u64(s.groups as u64))
        .put("median", Json::f64(s.median))
        .put("ci95", s.ci.map_or(Json::Null, |(lo, hi)| Json::f64_array(&[lo, hi])))
        .put("confidence", Json::f64(confidence))
        .put("mad", Json::f64(s.mad))
        .put("min", Json::f64(s.min))
        .put("max", Json::f64(s.max))
        .put("per_invocation_medians", Json::f64_array(&s.group_medians))
        .build()
}

/// Runs the requested benchmark in a child process and exits. Never returns.
fn run_child(spec: &ChildSpec, fns: &mut [&mut dyn FnMut(&mut Bencher)]) -> ! {
    let idx = match (spec.arm.as_str(), fns.len()) {
        ("-", 1) | ("A", 2) => 0,
        ("B", 2) => 1,
        (a, n) => child_exit(4, &format!("arm {a:?} does not match a benchmark with {n} closure(s)")),
    };
    let mode = match spec.role {
        ChildRole::Wall => BenchMode::Wall {
            warmup_ns: spec.warmup_ns,
            samples: spec.samples,
            min_sample_ns: spec.min_sample_ns,
            fixed_k: (spec.iters > 0).then_some(spec.iters),
        },
        ChildRole::Icount => BenchMode::Icount { iters: spec.iters, variant: spec.variant },
        ChildRole::Calibrate => BenchMode::Calibrate { warmup_ns: spec.warmup_ns },
    };
    let mut b = Bencher::new(mode);
    (fns[idx])(&mut b);
    let measured = match b.result {
        None => child_exit(4, "benchmark closure did not call iter()/iter_with_setup()"),
        Some(Err(e)) => child_exit(4, &e),
        Some(Ok(m)) => m,
    };
    let mut o = ObjBuilder::new()
        .put("proto", Json::u64(PROTOCOL))
        .put("id", Json::str(&spec.id))
        .put("arm", Json::str(&spec.arm))
        .put("uses_setup", Json::Bool(b.uses_setup))
        .put("toolchain", machine::toolchain().to_json());
    match measured {
        Measured::Wall(w) => {
            o = o
                .put("iters_per_sample", Json::u64(w.iters_per_sample))
                .put("warmup_iters", Json::u64(w.warmup_iters))
                .put("warmup_ns", Json::u64(w.warmup_ns))
                .put("samples_ns", Json::Arr(w.samples_ns.iter().map(|&v| Json::u64(v)).collect()));
        }
        Measured::Calibrate { best_ns_per_iter, iters } => {
            o = o.put("best_ns_per_iter", Json::f64(best_ns_per_iter)).put("iters", Json::u64(iters));
        }
        Measured::Icount => {}
        Measured::Alloc(_) => child_exit(4, "internal: alloc measurement in a child"),
    }
    let line = format!("{LINE_PREFIX}{}\n", o.build().to_compact());
    let mut out = std::io::stdout().lock();
    if out.write_all(line.as_bytes()).and_then(|()| out.flush()).is_err() {
        std::process::exit(5);
    }
    std::process::exit(0);
}

fn child_exit(code: i32, msg: &str) -> ! {
    eprintln!("vx-bench child: {msg}");
    std::process::exit(code);
}

/// Entry for benchmark binaries: parses the process arguments, runs, and exits with status 2 on
/// error (after printing it), including a non-UTF-8 argument. In a child invocation it runs the
/// requested benchmark and exits.
pub fn main(register: impl FnMut(&mut Runner)) {
    if let Err(e) = utf8_args(std::env::args_os().skip(1)).and_then(|args| run(&args, register)) {
        eprintln!("vx-bench: error: {e}");
        std::process::exit(2);
    }
}

fn recorded_command(args: &[String]) -> String {
    let mut parts = Vec::new();
    if let Ok(v) = std::env::var("VX_BENCH_OUT") {
        parts.push(format!("VX_BENCH_OUT={}", shell_quote(&v)));
    }
    parts.push(shell_quote(lossy_process_args().first().map_or("<bench>", String::as_str)));
    parts.extend(args.iter().map(|a| shell_quote(a)));
    parts.join(" ")
}

/// Parses `args` (without argv\[0\]), runs the registered benchmarks and returns the emitted
/// records. In a child invocation this never returns (the process exits).
///
/// A run without an output destination ([`Output::Unset`]: no `--out`, no `VX_BENCH_OUT`)
/// measures nothing. With no arguments at all, which is how `cargo test --benches` and
/// `cargo test --all-targets` run `harness = false` bench targets, it returns `Ok` with no
/// records after a note on stderr, so such a test run neither fails nor writes into the
/// repository. With other arguments (`cargo bench` passes `--bench`) it is an error.
pub fn run(args: &[String], register: impl FnMut(&mut Runner)) -> Result<Vec<Json>, String> {
    run_with_env(args, std::env::var("VX_BENCH_OUT").ok().as_deref(), register)
}

/// [`run`] with the value of `VX_BENCH_OUT` passed in (unit tests cannot set the process
/// environment safely).
fn run_with_env(
    args: &[String],
    env_out: Option<&str>,
    register: impl FnMut(&mut Runner),
) -> Result<Vec<Json>, String> {
    if is_child() {
        run_as_child(register);
    }
    let mut cfg = Config::parse(args, env_out)?;
    if cfg.help {
        print!("{}", crate::config::USAGE);
        return Ok(Vec::new());
    }
    if args.is_empty() && cfg.out == Output::Unset {
        eprintln!(
            "vx-bench: run without arguments (as `cargo test` runs bench targets) and without \
             VX_BENCH_OUT: nothing measured, nothing written. Pass --out (see --help) to measure."
        );
        return Ok(Vec::new());
    }
    cfg.command = recorded_command(args);
    run_with_config(cfg, register)
}

/// Runs with an explicit configuration (used by tests and tools). Children are spawned with this
/// process's own arguments. In a child invocation this never returns. Measuring modes refuse
/// [`Output::Unset`] before anything runs ([`NO_OUTPUT`]); `--list` needs no output.
pub fn run_with_config(cfg: Config, mut register: impl FnMut(&mut Runner)) -> Result<Vec<Json>, String> {
    if is_child() {
        run_as_child(register);
    }
    if cfg.out == Output::Unset && cfg.mode != Mode::List {
        return Err(NO_OUTPUT.to_string());
    }
    let mut cfg = cfg;
    if cfg.command.is_empty() {
        cfg.command = recorded_command(&lossy_process_args().into_iter().skip(1).collect::<Vec<_>>());
    }
    let mut r = Runner::new(cfg, None);
    register(&mut r);
    r.finish()
}

fn run_as_child(mut register: impl FnMut(&mut Runner)) -> ! {
    let spec = match child_spec_from_env() {
        Ok(s) => s,
        Err(e) => child_exit(4, &e),
    };
    let id = spec.id.clone();
    let mut r = Runner::new(Config::default(), Some(spec));
    register(&mut r);
    if let Some(e) = r.error {
        child_exit(4, &e);
    }
    child_exit(3, &format!("benchmark id {id:?} is not registered in this binary"));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_string).collect()
    }

    /// Erratum 14(c): without `--out` and `VX_BENCH_OUT` nothing is measured or written. The
    /// registration closure registers a benchmark that panics if it is ever run.
    #[test]
    fn no_output_destination_measures_nothing() {
        let register = |r: &mut Runner| {
            r.bench("t/never", Params::new(), |_| panic!("must not run without an output"));
        };
        // `cargo test` runs harness = false bench targets with no arguments: Ok, nothing run.
        let mut called = false;
        let recs = run_with_env(&[], None, |r: &mut Runner| {
            called = true;
            register(r)
        })
        .expect("no arguments: Ok");
        assert!(recs.is_empty());
        assert!(!called, "the benchmarks are not even registered");
        // Any other arguments without a destination are an error: `cargo bench` passes --bench.
        for a in ["--bench", "--mode alloc", "--mode icount t/never", "--mode wall --exact t/never"] {
            let err = run_with_env(&argv(a), None, register).expect_err(a);
            assert!(err.contains("no output destination"), "{a}: {err}");
        }
        let err = run_with_config(Config::default(), register).expect_err("Config::default()");
        assert_eq!(err, NO_OUTPUT);
        // Listing needs no destination.
        assert_eq!(run_with_env(&argv("--list --quiet"), None, register), Ok(Vec::new()));
        // VX_BENCH_OUT counts as a destination: with no arguments the run proceeds (here it
        // registers nothing, which is the usual error).
        let err = run_with_env(&[], Some("none"), |_: &mut Runner| ()).expect_err("nothing registered");
        assert_eq!(err, "no benchmarks were registered");
    }

    #[test]
    fn repeated_params_key_is_refused() {
        let reg = |r: &mut Runner| r.bench("t/p", Params::new().uint("n", 1).str("n", "x"), |_| ());
        let e = run_with_env(&argv("--list --quiet"), None, reg).unwrap_err();
        assert_eq!(e, r#"benchmark "t/p": params key "n" given twice"#);
        let ok = |r: &mut Runner| r.bench("t/p", Params::new().uint("n", 1).uint("m", 1), |_| ());
        assert_eq!(run_with_env(&argv("--list --quiet"), None, ok), Ok(Vec::new()));
    }

    #[test]
    fn sanitize_and_format() {
        assert_eq!(sanitize_id("aa/alu xorshift"), "aa_alu_xorshift");
        assert_eq!(sanitize_id(".hidden"), "_hidden");
        assert_eq!(sanitize_id("ok-1.2_x"), "ok-1.2_x");
        assert_eq!(fmt_ns(12.3456), "12.35 ns");
        assert_eq!(fmt_ns(1234.5), "1.234 us");
        assert_eq!(fmt_ns(2.5e6), "2.500 ms");
        assert_eq!(fmt_ns(123.4e9), "123.4 s");
        assert!(validate_id("").is_err());
        assert!(validate_id("a\nb").is_err());
        assert!(validate_id("a/b").is_ok());
    }

    #[test]
    fn iters_for_meets_min_sample() {
        // 1 µs per iteration, 1 ms minimum: 1.25 ms / 1 µs = 1250.
        assert_eq!(iters_for(1_000_000, 1000.0), 1250);
        assert_eq!(iters_for(1_000_000, 5e9), 1);
        assert!(iters_for(1_000_000, 0.0) >= 1);
    }

    #[test]
    fn warm_up_respects_time_and_iteration_minimums() {
        // Fake clock: every iteration "takes" 1 ms; warm-up 5 ms but >= 10 iterations.
        let mut calls = 0u64;
        let (iters, _, best) = warm_up(0, |k| {
            calls += k;
            k * 1_000_000
        });
        assert!(iters >= 10, "{iters}");
        assert_eq!(calls, iters);
        assert_eq!(best, 1_000_000.0);
    }

    #[test]
    fn bencher_rejects_double_iter_and_missing_setup_variant() {
        let mut b = Bencher::new(BenchMode::Icount { iters: 3, variant: Variant::Full });
        let mut count = 0;
        b.iter(|| count += 1);
        assert_eq!(count, 3);
        b.iter(|| ());
        assert!(matches!(b.result, Some(Err(_))));
        let mut b = Bencher::new(BenchMode::Icount { iters: 3, variant: Variant::SetupOnly });
        b.iter(|| ());
        assert!(matches!(b.result, Some(Err(_))));
    }

    #[test]
    fn icount_setup_variants_run_the_right_closures() {
        let (mut s, mut r) = (0, 0);
        let mut b = Bencher::new(BenchMode::Icount { iters: 4, variant: Variant::Full });
        b.iter_with_setup(|| s += 1, |()| r += 1);
        assert_eq!((s, r), (4, 4));
        let mut b = Bencher::new(BenchMode::Icount { iters: 4, variant: Variant::SetupOnly });
        b.iter_with_setup(|| s += 1, |()| r += 1);
        assert_eq!((s, r), (8, 4));
        assert!(b.uses_setup);
    }

    #[test]
    fn wall_bencher_uses_fixed_k_and_sample_count() {
        let mut b = Bencher::new(BenchMode::Wall {
            warmup_ns: 1_000_000,
            samples: 7,
            min_sample_ns: 0,
            fixed_k: Some(13),
        });
        let mut n = 0u64;
        b.iter(|| n += 1);
        match b.result {
            Some(Ok(Measured::Wall(w))) => {
                assert_eq!(w.iters_per_sample, 13);
                assert_eq!(w.samples_ns.len(), 7);
                assert!(w.warmup_iters >= 10);
                assert_eq!(n, w.warmup_iters + 7 * 13);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn icount_calibration_of_iter_with_setup_includes_the_setup_cost() {
        // icount runs setup + routine per iteration, so N must be sized on both. Setup spins for
        // 200 us, the routine is trivial: sized on the routine alone, N would be ~10^4-10^5 times
        // too large (and the valgrind runs would take hours instead of ~20 ms native).
        let spin = |ns: u128| {
            let t = Instant::now();
            while t.elapsed().as_nanos() < ns {
                std::hint::spin_loop();
            }
        };
        let mut b = Bencher::new(BenchMode::Calibrate { warmup_ns: 0 });
        b.iter_with_setup(|| spin(200_000), |()| 1u8);
        match b.result {
            Some(Ok(Measured::Calibrate { best_ns_per_iter, iters })) => {
                assert!(best_ns_per_iter >= 200_000.0, "{best_ns_per_iter}");
                assert!(iters >= 10);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn runners_in_one_process_use_distinct_scratch_dirs() {
        let a = Runner::new(Config::default(), None);
        let b = Runner::new(Config::default(), None);
        assert_ne!(a.cg_dir(), b.cg_dir());
        let name = a.cg_dir().file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with(&format!("vx-bench-{}-", std::process::id())), "{name}");
    }

    #[test]
    fn b_exe_is_resolved_without_a_path_search() {
        // "sh" exists on PATH but not in the working directory: it must not resolve to /bin/sh.
        assert!(!Path::new("sh").exists());
        let e = resolve_b_exe(Path::new("sh")).unwrap_err();
        assert!(e.starts_with("--b-exe sh: "), "{e}");
        let me = std::env::current_exe().unwrap();
        let r = resolve_b_exe(&me).unwrap();
        assert!(r.is_absolute() && r.exists());
    }

    #[test]
    fn params_json_order() {
        let p = Params::new().int("a", -1).uint("b", 2).float("c", 0.5).str("d", "x").bool("e", true);
        assert_eq!(p.to_json().to_compact(), r#"{"a":-1,"b":2,"c":0.5,"d":"x","e":true}"#);
    }
}
