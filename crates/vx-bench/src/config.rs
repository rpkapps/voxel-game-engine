//! Command-line configuration of benchmark binaries built on [`crate::main`].

use crate::cachegrind::{CacheGeometry, DEFAULT_LL};
use crate::stats::{BootstrapConfig, DEFAULT_RESAMPLES, DEFAULT_SEED};
use std::path::PathBuf;

/// Measurement mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// Wall-clock time over repeated process invocations.
    Wall,
    /// Instruction and simulated-cache counts under cachegrind.
    Icount,
    /// Allocation counts with the counting allocator.
    Alloc,
    /// List the benchmark ids and exit.
    List,
}

impl Mode {
    /// The record `kind` string.
    pub fn as_str(self) -> &'static str {
        match self {
            Mode::Wall => "wall",
            Mode::Icount => "icount",
            Mode::Alloc => "alloc",
            Mode::List => "list",
        }
    }
}

/// Where result records go.
///
/// There is no default destination: a run that measures needs `--out` or `VX_BENCH_OUT`. Records
/// used to be appended under `<git toplevel>/docs/benchmarks/results/` by default, so
/// `cargo test --benches` (which runs `harness = false` bench targets without arguments) wrote
/// into the repository (B-0005, review finding R6; the bench files' guard covers debug builds
/// only, this covers every build).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Output {
    /// Neither `--out` nor `VX_BENCH_OUT` was given. [`crate::run`] measures nothing when the
    /// binary got no arguments at all (as under `cargo test`) and refuses otherwise.
    Unset,
    /// One JSON line per record on stdout.
    Stdout,
    /// `<dir>/<id>.jsonl`.
    Dir(PathBuf),
    /// Append every record to this one file.
    File(PathBuf),
    /// Do not write (records are still returned by [`crate::run`]).
    Discard,
}

impl Output {
    /// Interprets an `--out` / `VX_BENCH_OUT` value: `-` = stdout, `none` = discard, a path
    /// ending in `.jsonl` = single file, anything else = directory.
    pub fn parse(s: &str) -> Output {
        match s {
            "-" => Output::Stdout,
            "none" => Output::Discard,
            p if p.ends_with(".jsonl") => Output::File(PathBuf::from(p)),
            p => Output::Dir(PathBuf::from(p)),
        }
    }
}

/// Minimums of the full wall protocol (report 07 §6.1, ADR 0004 §5).
pub const PROTOCOL_MIN_WARMUP_MS: u64 = 1000;
/// Minimum samples per invocation.
pub const PROTOCOL_MIN_SAMPLES: u32 = 30;
/// Minimum invocations per arm.
pub const PROTOCOL_MIN_INVOCATIONS: u32 = 5;
/// Minimum duration of one batched sample in nanoseconds.
pub const PROTOCOL_MIN_SAMPLE_NS: u64 = 1_000_000;

/// Full configuration of a run.
#[derive(Clone, Debug, PartialEq)]
pub struct Config {
    /// Measurement mode.
    pub mode: Mode,
    /// Substring filters on benchmark ids (any match selects); empty = all.
    pub filters: Vec<String>,
    /// Match filters exactly instead of as substrings.
    pub exact: bool,
    /// Output destination.
    pub out: Output,
    /// Wall: warm-up duration per invocation (also at least 10 iterations).
    pub warmup_ms: u64,
    /// Wall: samples per invocation.
    pub samples: u32,
    /// Wall: process invocations per arm.
    pub invocations: u32,
    /// Wall: minimum duration of a batched sample.
    pub min_sample_ns: u64,
    /// Bootstrap settings.
    pub bootstrap: BootstrapConfig,
    /// Cross-binary A/B: arm B is this other executable built with vx-bench.
    pub b_exe: Option<PathBuf>,
    /// Icount: LL geometries to simulate (one record per geometry).
    pub ll: Vec<CacheGeometry>,
    /// Icount: iterations N (runs use N, 2N, 3N); `None` = calibrate natively.
    pub icount_iters: Option<u64>,
    /// Icount: native time target for N iterations when calibrating.
    pub icount_target_ms: f64,
    /// Alloc: measured iterations (after one warm-up iteration).
    pub alloc_iters: u64,
    /// Valgrind executable.
    pub valgrind: String,
    /// Keep cachegrind.out files (paths are printed).
    pub keep_cg: bool,
    /// Suppress the human-readable summary on stderr.
    pub quiet: bool,
    /// The command line recorded in results.
    pub command: String,
    /// Print usage and exit.
    pub help: bool,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            mode: Mode::Wall,
            filters: Vec::new(),
            exact: false,
            out: Output::Unset,
            warmup_ms: PROTOCOL_MIN_WARMUP_MS,
            samples: PROTOCOL_MIN_SAMPLES,
            invocations: PROTOCOL_MIN_INVOCATIONS,
            min_sample_ns: PROTOCOL_MIN_SAMPLE_NS,
            bootstrap: BootstrapConfig { resamples: DEFAULT_RESAMPLES, seed: DEFAULT_SEED, confidence: 0.95 },
            b_exe: None,
            ll: vec![CacheGeometry::parse(DEFAULT_LL).expect("default LL preset is valid")],
            icount_iters: None,
            icount_target_ms: 20.0,
            alloc_iters: 10,
            valgrind: "valgrind".to_string(),
            keep_cg: false,
            quiet: false,
            command: String::new(),
            help: false,
        }
    }
}

/// Usage text.
pub const USAGE: &str = "\
vx-bench benchmark binary

USAGE: <bench-binary> [OPTIONS] [FILTER...]

  --mode wall|icount|alloc   measurement mode (default wall)
  --list                     list benchmark ids and exit
  --exact                    FILTERs must equal the id (default: substring match)
  --out PATH                 where records are appended: '-' stdout, 'none' discard, *.jsonl one
                             file, any other path a directory (<dir>/<id>.jsonl). Required to
                             measure; env VX_BENCH_OUT is used when --out is absent. There is no
                             default: with no arguments at all (as cargo test runs bench
                             targets) the binary measures nothing and exits 0
wall:
  --warmup-ms MS             warm-up per invocation (default 1000; also >= 10 iterations)
  --samples N                samples per invocation (default 30)
  --invocations P            process invocations per arm (default 5)
  --min-sample-ms MS         minimum batched sample duration (default 1)
  --b-exe PATH               A/B against another vx-bench binary (arm B), interleaved ABAB
  --resamples B              bootstrap resamples (default 2000)
  --seed S                   bootstrap seed (default 0x7678_2d62_656e_6368)
  --confidence C             CI level (default 0.95)
icount:
  --ll PRESET[,PRESET...]    LL geometry: 8m 9m 16m 32m 96m or size:assoc:line (default 32m)
  --icount-iters N           iterations N (runs at N, 2N, 3N); default: calibrated natively
  --icount-target-ms MS      native time of N iterations when calibrating (default 20)
  --valgrind PATH            valgrind executable (default 'valgrind')
  --keep-cg                  keep cachegrind.out files
alloc:
  --alloc-iters N            measured iterations after 1 warm-up iteration (default 10)
general:
  --quiet                    no human-readable summary on stderr
  --help

Settings below the wall-protocol minimums (warm-up 1000 ms, 30 samples, 5 invocations, 1 ms
samples) are allowed but the record is marked \"protocol\": \"reduced\".
";

fn need<'a>(it: &mut impl Iterator<Item = &'a String>, flag: &str) -> Result<&'a String, String> {
    it.next().ok_or_else(|| format!("{flag} needs a value"))
}

fn num<T: std::str::FromStr>(s: &str, flag: &str) -> Result<T, String> {
    s.parse().map_err(|_| format!("{flag}: invalid value {s:?}"))
}

fn parse_u64_maybe_hex(s: &str, flag: &str) -> Result<u64, String> {
    let t = s.replace('_', "");
    if let Some(h) = t.strip_prefix("0x") {
        u64::from_str_radix(h, 16).map_err(|_| format!("{flag}: invalid value {s:?}"))
    } else {
        num(&t, flag)
    }
}

/// Converts command-line arguments to `String`s with an error (instead of the panic of
/// `std::env::args()`) when one is not valid UTF-8.
pub fn utf8_args(args: impl IntoIterator<Item = std::ffi::OsString>) -> Result<Vec<String>, String> {
    args.into_iter()
        .map(|a| a.into_string().map_err(|a| format!("argument {a:?} is not valid UTF-8")))
        .collect()
}

/// The process arguments (including argv\[0\]) converted lossily, for recorded command lines:
/// never panics on non-UTF-8 arguments.
pub(crate) fn lossy_process_args() -> Vec<String> {
    std::env::args_os().map(|a| a.to_string_lossy().into_owned()).collect()
}

/// Shell-quotes one argument for the recorded command line.
pub fn shell_quote(s: &str) -> String {
    if !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"-_./=:,+@%".contains(&b)) {
        s.to_string()
    } else {
        format!("'{}'", s.replace('\'', "'\\''"))
    }
}

impl Config {
    /// Parses arguments (excluding argv\[0\]). `env_out` is the value of `VX_BENCH_OUT`, used when
    /// `--out` is absent. Unknown options are errors; `--bench` (added by `cargo bench`) is
    /// ignored.
    pub fn parse(args: &[String], env_out: Option<&str>) -> Result<Config, String> {
        let mut c = Config::default();
        let mut out_set = false;
        let mut it = args.iter();
        while let Some(a) = it.next() {
            match a.as_str() {
                "--mode" => {
                    c.mode = match need(&mut it, a)?.as_str() {
                        "wall" => Mode::Wall,
                        "icount" => Mode::Icount,
                        "alloc" => Mode::Alloc,
                        m => return Err(format!("--mode: unknown mode {m:?} (wall|icount|alloc)")),
                    }
                }
                "--list" => c.mode = Mode::List,
                "--exact" => c.exact = true,
                "--out" => {
                    c.out = Output::parse(need(&mut it, a)?);
                    out_set = true;
                }
                "--warmup-ms" => c.warmup_ms = num(need(&mut it, a)?, a)?,
                "--samples" => c.samples = num(need(&mut it, a)?, a)?,
                "--invocations" => c.invocations = num(need(&mut it, a)?, a)?,
                "--min-sample-ms" => {
                    let ms: f64 = num(need(&mut it, a)?, a)?;
                    if !(ms >= 0.0 && ms.is_finite()) {
                        return Err("--min-sample-ms must be >= 0".into());
                    }
                    c.min_sample_ns = (ms * 1e6).round() as u64;
                }
                "--b-exe" => c.b_exe = Some(PathBuf::from(need(&mut it, a)?)),
                "--resamples" => c.bootstrap.resamples = num(need(&mut it, a)?, a)?,
                "--seed" => c.bootstrap.seed = parse_u64_maybe_hex(need(&mut it, a)?, a)?,
                "--confidence" => {
                    let v: f64 = num(need(&mut it, a)?, a)?;
                    if !(v > 0.0 && v < 1.0) {
                        return Err("--confidence must be in (0, 1)".into());
                    }
                    c.bootstrap.confidence = v;
                }
                "--ll" => {
                    c.ll = need(&mut it, a)?
                        .split(',')
                        .map(|p| CacheGeometry::parse(&p.replace(':', ",")))
                        .collect::<Result<_, _>>()?;
                }
                "--icount-iters" => {
                    let n: u64 = num(need(&mut it, a)?, a)?;
                    if n == 0 {
                        return Err("--icount-iters must be > 0".into());
                    }
                    c.icount_iters = Some(n);
                }
                "--icount-target-ms" => c.icount_target_ms = num(need(&mut it, a)?, a)?,
                "--alloc-iters" => {
                    c.alloc_iters = num(need(&mut it, a)?, a)?;
                    if c.alloc_iters == 0 {
                        return Err("--alloc-iters must be > 0".into());
                    }
                }
                "--valgrind" => c.valgrind = need(&mut it, a)?.clone(),
                "--keep-cg" => c.keep_cg = true,
                "--quiet" => c.quiet = true,
                "--help" | "-h" => c.help = true,
                "--bench" => {}
                s if s.starts_with('-') => return Err(format!("unknown option {s:?} (see --help)")),
                s => c.filters.push(s.to_string()),
            }
        }
        if !out_set && let Some(e) = env_out.filter(|e| !e.is_empty()) {
            c.out = Output::parse(e);
        }
        if c.samples == 0 {
            return Err("--samples must be > 0".into());
        }
        if c.invocations == 0 {
            return Err("--invocations must be > 0".into());
        }
        if c.bootstrap.resamples == 0 {
            return Err("--resamples must be > 0".into());
        }
        // Finite: an infinite target would clamp N to 10^9 iterations per valgrind run.
        if !(c.icount_target_ms > 0.0 && c.icount_target_ms.is_finite()) {
            return Err("--icount-target-ms must be finite and > 0".into());
        }
        Ok(c)
    }

    /// Whether the wall settings meet the full protocol (report 07 §6.1).
    pub fn wall_protocol_full(&self) -> bool {
        self.warmup_ms >= PROTOCOL_MIN_WARMUP_MS
            && self.samples >= PROTOCOL_MIN_SAMPLES
            && self.invocations >= PROTOCOL_MIN_INVOCATIONS
            && self.min_sample_ns >= PROTOCOL_MIN_SAMPLE_NS
    }

    /// Whether `id` is selected by the filters.
    pub fn selects(&self, id: &str) -> bool {
        self.filters.is_empty()
            || self.filters.iter().any(|f| if self.exact { id == f } else { id.contains(f.as_str()) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn defaults_meet_the_protocol() {
        let c = Config::parse(&[], None).unwrap();
        assert_eq!(c.mode, Mode::Wall);
        assert!(c.wall_protocol_full());
        assert_eq!((c.warmup_ms, c.samples, c.invocations, c.min_sample_ns), (1000, 30, 5, 1_000_000));
        assert_eq!(c.bootstrap.resamples, 2000);
        assert_eq!(c.ll[0].arg(), "33554432,16,64");
        assert_eq!(c.out, Output::Unset, "no default destination");
        assert_eq!(Config::parse(&[], Some("")).unwrap().out, Output::Unset, "empty VX_BENCH_OUT");
    }

    #[test]
    fn parses_options() {
        let c = Config::parse(
            &args(
                "--mode icount --ll 8m,96m --icount-iters 64 --out x.jsonl --quiet --seed 0x10 foo bar --exact --bench",
            ),
            Some("ignored"),
        )
        .unwrap();
        assert_eq!(c.mode, Mode::Icount);
        assert_eq!(c.ll.len(), 2);
        assert_eq!(c.ll[1].arg(), "100663296,12,64");
        assert_eq!(c.icount_iters, Some(64));
        assert_eq!(c.out, Output::File("x.jsonl".into()));
        assert_eq!(c.bootstrap.seed, 16);
        assert!(c.quiet && c.exact);
        assert_eq!(c.filters, ["foo", "bar"]);
        assert!(c.selects("foo") && !c.selects("foo2"));

        let c = Config::parse(&args("--warmup-ms 50 --samples 10 --min-sample-ms 0.25"), Some("-")).unwrap();
        assert!(!c.wall_protocol_full());
        assert_eq!(c.min_sample_ns, 250_000);
        assert_eq!(c.out, Output::Stdout);
        let c = Config::parse(&args("--ll 33554432:16:64 alu"), Some("res")).unwrap();
        assert_eq!(c.out, Output::Dir("res".into()));
        assert!(c.selects("x/alu/y"));
    }

    #[test]
    fn rejects_bad_options() {
        for bad in [
            "--mode fast",
            "--samples 0",
            "--invocations x",
            "--frobnicate",
            "--ll 12m",
            "--confidence 1",
            "--samples",
            "--icount-target-ms inf",
            "--icount-target-ms NaN",
            "--icount-target-ms 0",
            "--ll 64:4611686018427387904:64",
        ] {
            assert!(Config::parse(&args(bad), None).is_err(), "{bad}");
        }
    }

    #[test]
    fn non_utf8_arguments_are_an_error_not_a_panic() {
        use std::ffi::OsString;
        let ok = utf8_args([OsString::from("--mode"), OsString::from("wall")]).unwrap();
        assert_eq!(ok, ["--mode", "wall"]);
        // An argument that is not valid Unicode: a stray 0xFF byte on Unix, an unpaired
        // surrogate on Windows.
        #[cfg(unix)]
        let bad = std::os::unix::ffi::OsStringExt::from_vec(vec![b'f', 0xFF]);
        #[cfg(windows)]
        let bad = std::os::windows::ffi::OsStringExt::from_wide(&[u16::from(b'f'), 0xD800]);
        let e = utf8_args([OsString::from("--out"), bad]).unwrap_err();
        assert!(e.contains("not valid UTF-8"), "{e}");
        assert!(!lossy_process_args().is_empty());
    }

    #[test]
    fn quoting() {
        assert_eq!(shell_quote("--mode"), "--mode");
        assert_eq!(shell_quote("a b"), "'a b'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
        assert_eq!(shell_quote(""), "''");
    }
}
