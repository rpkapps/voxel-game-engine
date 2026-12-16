//! Machine, toolchain and environment facts recorded with every result (report 07 §6.2, §6.4;
//! ADR 0004 §9).
//!
//! Everything is read from `/proc`, `/sys` and a few commands (`git`, `systemd-detect-virt`).
//! Missing sources produce `None` / `"unknown"`, never an error: a record on an unusual machine is
//! still better than no record, and the gaps are visible in the JSON. All parsers are pure
//! functions on strings so they are unit-tested without the files.

use crate::json::{Json, ObjBuilder};
use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

/// CPU flags kept in the record (ISA levels relevant to x86-64-v2/v3/v4 builds and to the
/// valgrind AVX-512 limitation). The full flag list is long and mostly irrelevant.
pub const RECORDED_CPU_FLAGS: &[&str] = &[
    "sse4_2",
    "popcnt",
    "avx",
    "avx2",
    "fma",
    "bmi1",
    "bmi2",
    "abm",
    "movbe",
    "f16c",
    "avx512f",
    "avx512dq",
    "avx512cd",
    "avx512bw",
    "avx512vl",
    "avx512_vnni",
    "hypervisor",
    "constant_tsc",
    "nonstop_tsc",
];

/// Static description of the machine.
#[derive(Clone, Debug, PartialEq)]
pub struct Machine {
    /// `model name` of the first CPU.
    pub cpu: String,
    /// `cpu family`/`model`/`stepping` of the first CPU, e.g. "6/173/0".
    pub cpu_id: String,
    /// Logical CPUs listed in /proc/cpuinfo.
    pub cores: u32,
    /// The subset of [`RECORDED_CPU_FLAGS`] that the CPU reports.
    pub flags: Vec<String>,
    /// `cache size` of the first CPU as reported (usually the LLC), e.g. "516096 KB".
    pub cache_size: Option<String>,
    /// MemTotal in GiB.
    pub ram_gib: Option<f64>,
    /// `uname -srvm` equivalent from /proc/sys/kernel and the compile-time arch.
    pub kernel: String,
    /// Virtualisation as detected by `systemd-detect-virt` plus the cpuinfo hypervisor flag.
    pub virt: String,
    /// Current clocksource from /sys.
    pub clocksource: Option<String>,
}

fn read(path: &str) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Parsed subset of /proc/cpuinfo.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CpuInfo {
    /// First `model name`.
    pub model_name: Option<String>,
    /// First `cpu family`, `model`, `stepping` joined with '/'.
    pub cpu_id: Option<String>,
    /// Number of `processor` entries.
    pub processors: u32,
    /// All flags of the first CPU.
    pub flags: Vec<String>,
    /// First `cache size`.
    pub cache_size: Option<String>,
}

/// Parses /proc/cpuinfo text.
pub fn parse_cpuinfo(text: &str) -> CpuInfo {
    let mut info = CpuInfo::default();
    let (mut family, mut model, mut stepping) = (None, None, None);
    for line in text.lines() {
        let Some((k, v)) = line.split_once(':') else { continue };
        let (k, v) = (k.trim(), v.trim());
        match k {
            "processor" => info.processors += 1,
            "model name" if info.model_name.is_none() => info.model_name = Some(v.to_string()),
            "cpu family" if family.is_none() => family = Some(v.to_string()),
            "model" if model.is_none() => model = Some(v.to_string()),
            "stepping" if stepping.is_none() => stepping = Some(v.to_string()),
            "flags" if info.flags.is_empty() => {
                info.flags = v.split_whitespace().map(str::to_string).collect()
            }
            "cache size" if info.cache_size.is_none() => info.cache_size = Some(v.to_string()),
            _ => {}
        }
    }
    if family.is_some() || model.is_some() {
        info.cpu_id = Some(format!(
            "{}/{}/{}",
            family.unwrap_or_else(|| "?".into()),
            model.unwrap_or_else(|| "?".into()),
            stepping.unwrap_or_else(|| "?".into())
        ));
    }
    info
}

/// MemTotal from /proc/meminfo in KiB.
pub fn parse_meminfo_total_kib(text: &str) -> Option<u64> {
    text.lines().find_map(|l| {
        let rest = l.strip_prefix("MemTotal:")?;
        rest.split_whitespace().next()?.parse().ok()
    })
}

/// The three load averages from /proc/loadavg.
pub fn parse_loadavg(text: &str) -> Option<[f64; 3]> {
    let mut it = text.split_whitespace().map(|t| t.parse::<f64>().ok());
    Some([it.next()??, it.next()??, it.next()??])
}

/// Aggregate steal ticks (USER_HZ units) from the `cpu ` line of /proc/stat
/// (fields: user nice system idle iowait irq softirq **steal** guest guest_nice).
pub fn parse_proc_stat_steal(text: &str) -> Option<u64> {
    let line = text.lines().find(|l| l.starts_with("cpu "))?;
    line.split_whitespace().nth(8)?.parse().ok()
}

/// Parses a CPU list such as "0-3,6" into the CPU numbers.
pub fn parse_cpu_list(text: &str) -> Option<Vec<u32>> {
    let mut cpus = Vec::new();
    for part in text.trim().split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        if let Some((a, b)) = part.split_once('-') {
            let (a, b): (u32, u32) = (a.parse().ok()?, b.parse().ok()?);
            if b < a || b - a > 65_536 {
                return None;
            }
            cpus.extend(a..=b);
        } else {
            cpus.push(part.parse().ok()?);
        }
    }
    Some(cpus)
}

/// `Cpus_allowed_list` from /proc/self/status.
pub fn parse_status_cpus_allowed(text: &str) -> Option<String> {
    text.lines().find_map(|l| l.strip_prefix("Cpus_allowed_list:").map(|v| v.trim().to_string()))
}

/// `(nice, policy)` from /proc/self/stat (fields 19 and 41; the comm field may contain spaces and
/// parentheses, so parsing starts after the last ')').
pub fn parse_stat_nice_policy(text: &str) -> Option<(i64, u32)> {
    let rest = &text[text.rfind(')')? + 1..];
    let fields: Vec<&str> = rest.split_whitespace().collect();
    // rest starts at field 3 (state), so field k is fields[k - 3].
    let nice = fields.get(19 - 3)?.parse().ok()?;
    let policy = fields.get(41 - 3)?.parse().ok()?;
    Some((nice, policy))
}

/// Name of a Linux scheduling policy number.
pub fn sched_policy_name(policy: u32) -> &'static str {
    match policy {
        0 => "SCHED_OTHER",
        1 => "SCHED_FIFO",
        2 => "SCHED_RR",
        3 => "SCHED_BATCH",
        5 => "SCHED_IDLE",
        6 => "SCHED_DEADLINE",
        _ => "unknown",
    }
}

/// Collects [`Machine`].
pub fn machine() -> Machine {
    let cpu = parse_cpuinfo(&read("/proc/cpuinfo").unwrap_or_default());
    let flags: Vec<String> = RECORDED_CPU_FLAGS
        .iter()
        .filter(|f| cpu.flags.iter().any(|g| g == *f))
        .map(|f| f.to_string())
        .collect();
    let ram_gib = read("/proc/meminfo")
        .and_then(|t| parse_meminfo_total_kib(&t))
        .map(|kib| kib as f64 / (1024.0 * 1024.0));
    let kparts: Vec<String> =
        ["/proc/sys/kernel/ostype", "/proc/sys/kernel/osrelease", "/proc/sys/kernel/version"]
            .iter()
            .map(|p| read(p).map(|s| s.trim().to_string()).unwrap_or_else(|| "?".into()))
            .collect();
    let kernel = format!("{} {}", kparts.join(" "), std::env::consts::ARCH);
    let detect = Command::new("systemd-detect-virt")
        .output()
        .ok()
        .and_then(|o| String::from_utf8(o.stdout).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());
    let hyper = cpu.flags.iter().any(|f| f == "hypervisor");
    let virt = format!(
        "systemd-detect-virt: {}; cpuinfo hypervisor flag: {}",
        detect.as_deref().unwrap_or("unavailable"),
        if hyper { "yes" } else { "no" }
    );
    let clocksource = read("/sys/devices/system/clocksource/clocksource0/current_clocksource")
        .map(|s| s.trim().to_string());
    Machine {
        cpu: cpu.model_name.unwrap_or_else(|| "unknown".into()),
        cpu_id: cpu.cpu_id.unwrap_or_else(|| "unknown".into()),
        cores: cpu.processors,
        flags,
        cache_size: cpu.cache_size,
        ram_gib,
        kernel,
        virt,
        clocksource,
    }
}

impl Machine {
    /// JSON encoding (field names per report 07 §6.2; `ram_gb` is GiB; `gpu` is always null
    /// because the harness does not query GPUs).
    pub fn to_json(&self) -> Json {
        ObjBuilder::new()
            .put("cpu", Json::str(&self.cpu))
            .put("cpu_id", Json::str(&self.cpu_id))
            .put("cores", Json::u64(u64::from(self.cores)))
            .put("flags", Json::Arr(self.flags.iter().map(Json::str).collect()))
            .put("cache_size", Json::opt_str(self.cache_size.as_deref()))
            .put("ram_gb", self.ram_gib.map_or(Json::Null, |g| Json::f64((g * 100.0).round() / 100.0)))
            .put("kernel", Json::str(&self.kernel))
            .put("virt", Json::str(&self.virt))
            .put("clocksource", Json::opt_str(self.clocksource.as_deref()))
            .put("gpu", Json::Null)
            .build()
    }
}

/// Facts about the compiler and build of the running binary, captured by `build.rs` and `cfg!`.
#[derive(Clone, Debug, PartialEq)]
pub struct Toolchain {
    /// `rustc -V`.
    pub rustc: &'static str,
    /// Cargo `PROFILE` ("debug" or "release"; custom profiles report their base).
    pub profile: &'static str,
    /// Profile output directory name ("debug", "release", or a custom profile name).
    pub profile_dir: &'static str,
    /// `OPT_LEVEL`.
    pub opt_level: &'static str,
    /// Target triple.
    pub target: &'static str,
    /// `-C target-cpu` from the encoded RUSTFLAGS, or "default" if none was given.
    pub target_cpu: &'static str,
    /// Enabled target features (`CARGO_CFG_TARGET_FEATURE`).
    pub target_features: Vec<&'static str>,
    /// `cfg!(debug_assertions)`.
    pub debug_assertions: bool,
}

/// Whether this binary was compiled with any AVX-512 target feature enabled. Checked with
/// `cfg!` (cannot be stale) and with the build-script feature list.
pub fn compiled_with_avx512() -> bool {
    let cfg = cfg!(any(
        target_feature = "avx512f",
        target_feature = "avx512bw",
        target_feature = "avx512cd",
        target_feature = "avx512dq",
        target_feature = "avx512vl"
    ));
    cfg || features_contain_avx512(&toolchain().target_features)
}

/// True if any feature name starts with "avx512".
pub fn features_contain_avx512(features: &[&str]) -> bool {
    features.iter().any(|f| f.starts_with("avx512"))
}

/// The toolchain facts of this binary.
pub fn toolchain() -> Toolchain {
    let features = env!("VX_BENCH_TARGET_FEATURES");
    Toolchain {
        rustc: env!("VX_BENCH_RUSTC_VERSION"),
        profile: env!("VX_BENCH_PROFILE"),
        profile_dir: env!("VX_BENCH_PROFILE_DIR"),
        opt_level: env!("VX_BENCH_OPT_LEVEL"),
        target: env!("VX_BENCH_TARGET"),
        target_cpu: env!("VX_BENCH_TARGET_CPU"),
        target_features: features.split(',').filter(|s| !s.is_empty()).collect(),
        debug_assertions: cfg!(debug_assertions),
    }
}

impl Toolchain {
    /// JSON encoding. `lto` is null: the LTO setting of a profile is passed by cargo directly to
    /// rustc and is not observable from a build script.
    pub fn to_json(&self) -> Json {
        ObjBuilder::new()
            .put("rustc", Json::str(self.rustc))
            .put("profile", Json::str(self.profile))
            .put("profile_dir", Json::str(self.profile_dir))
            .put("opt_level", Json::str(self.opt_level))
            .put("target", Json::str(self.target))
            .put("target_cpu", Json::str(self.target_cpu))
            .put("target_features", Json::Arr(self.target_features.iter().map(|f| Json::str(*f)).collect()))
            .put("debug_assertions", Json::Bool(self.debug_assertions))
            .put("lto", Json::Null)
            .build()
    }
}

/// Load and steal at one instant.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LoadSnapshot {
    /// 1/5/15-minute load averages.
    pub load: Option<[f64; 3]>,
    /// Aggregate steal ticks since boot (USER_HZ units).
    pub steal_ticks: Option<u64>,
}

/// Reads /proc/loadavg and /proc/stat.
pub fn load_snapshot() -> LoadSnapshot {
    LoadSnapshot {
        load: read("/proc/loadavg").and_then(|t| parse_loadavg(&t)),
        steal_ticks: read("/proc/stat").and_then(|t| parse_proc_stat_steal(&t)),
    }
}

/// Process environment relevant to timing (report 07 §6.2 `Env`).
#[derive(Clone, Debug, PartialEq)]
pub struct EnvInfo {
    /// Load averages before the measurement.
    pub load_start: Option<[f64; 3]>,
    /// Load averages after the measurement.
    pub load_end: Option<[f64; 3]>,
    /// Steal ticks accumulated during the measurement (all CPUs).
    pub steal_ticks: Option<u64>,
    /// The CPU this process is pinned to, if its affinity is a single CPU.
    pub pinned_cpu: Option<u32>,
    /// Allowed CPU list.
    pub cpus_allowed: Option<String>,
    /// Scheduling policy and nice value, e.g. "SCHED_OTHER nice=0".
    pub sched: String,
    /// `LP_NUM_THREADS` if set and numeric.
    pub lp_num_threads: Option<u32>,
    /// Environment variables that change what icount and alloc measure (see [`MeasurementVars`]).
    pub vars: MeasurementVars,
}

/// Environment variables that change the measured code paths without changing the binary, as
/// recorded in a record's `env` (B-0005: glibc's allocator settings change the instruction
/// counts of allocating kernels, and valgrind reads extra options from `VALGRIND_OPTS`). Values
/// are kept as set (`Some("")` for a variable that is set but empty); non-UTF-8 values are
/// converted lossily. A name that occurs more than once in the environment block (possible when
/// a parent passes a hand-built `envp` to `execve`) is recorded once, with its first value, which
/// is the one glibc's `getenv` returns; so `malloc_vars` never repeats a member name, which the
/// record readers would refuse.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MeasurementVars {
    /// `VALGRIND_OPTS`: extra valgrind options (icount mode runs valgrind with this environment).
    pub valgrind_opts: Option<String>,
    /// `GLIBC_TUNABLES`: glibc tunables, for example the malloc tcache and fastbin settings.
    pub glibc_tunables: Option<String>,
    /// Every `MALLOC_*` variable (glibc's older allocator settings), sorted by name.
    pub malloc: Vec<(String, String)>,
}

impl MeasurementVars {
    /// Picks the recorded variables out of `(name, value)` pairs in environment order, e.g.
    /// `std::env::vars_os()`; the first value of a repeated name is kept.
    pub fn from_vars(vars: impl IntoIterator<Item = (OsString, OsString)>) -> MeasurementVars {
        let mut m = MeasurementVars::default();
        for (k, v) in vars {
            let (k, v) = (k.to_string_lossy().into_owned(), v.to_string_lossy().into_owned());
            match k.as_str() {
                "VALGRIND_OPTS" => {
                    m.valgrind_opts.get_or_insert(v);
                }
                "GLIBC_TUNABLES" => {
                    m.glibc_tunables.get_or_insert(v);
                }
                _ if k.starts_with("MALLOC_") && !m.malloc.iter().any(|(n, _)| *n == k) => {
                    m.malloc.push((k, v))
                }
                _ => {}
            }
        }
        m.malloc.sort();
        m
    }
}

/// Collects [`EnvInfo`] from two snapshots taken around a measurement.
pub fn env_info(start: &LoadSnapshot, end: &LoadSnapshot) -> EnvInfo {
    let cpus_allowed = read("/proc/self/status").and_then(|t| parse_status_cpus_allowed(&t));
    let pinned_cpu = cpus_allowed.as_deref().and_then(parse_cpu_list).and_then(|v| match v.as_slice() {
        [one] => Some(*one),
        _ => None,
    });
    let sched = match read("/proc/self/stat").and_then(|t| parse_stat_nice_policy(&t)) {
        Some((nice, pol)) => format!("{} nice={}", sched_policy_name(pol), nice),
        None => "unknown".to_string(),
    };
    let steal_ticks = match (start.steal_ticks, end.steal_ticks) {
        (Some(a), Some(b)) => Some(b.saturating_sub(a)),
        _ => None,
    };
    EnvInfo {
        load_start: start.load,
        load_end: end.load,
        steal_ticks,
        pinned_cpu,
        cpus_allowed,
        sched,
        lp_num_threads: std::env::var("LP_NUM_THREADS").ok().and_then(|v| v.parse().ok()),
        vars: MeasurementVars::from_vars(std::env::vars_os()),
    }
}

fn load_json(l: Option<[f64; 3]>) -> Json {
    l.map_or(Json::Null, |l| Json::f64_array(&l))
}

impl EnvInfo {
    /// JSON encoding.
    pub fn to_json(&self) -> Json {
        ObjBuilder::new()
            .put("load_start", load_json(self.load_start))
            .put("load_end", load_json(self.load_end))
            .put("steal_ticks", self.steal_ticks.map_or(Json::Null, Json::u64))
            .put("pinned_cpu", self.pinned_cpu.map_or(Json::Null, |c| Json::u64(u64::from(c))))
            .put("cpus_allowed", Json::opt_str(self.cpus_allowed.as_deref()))
            .put("sched", Json::str(&self.sched))
            .put("lp_num_threads", self.lp_num_threads.map_or(Json::Null, |c| Json::u64(u64::from(c))))
            .put("valgrind_opts", Json::opt_str(self.vars.valgrind_opts.as_deref()))
            .put("glibc_tunables", Json::opt_str(self.vars.glibc_tunables.as_deref()))
            .put(
                "malloc_vars",
                Json::Obj(self.vars.malloc.iter().map(|(k, v)| (k.clone(), Json::str(v))).collect()),
            )
            .build()
    }
}

/// Git state of the working tree containing `dir`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitInfo {
    /// `git rev-parse HEAD`.
    pub commit: Option<String>,
    /// Whether `git status --porcelain` reports changes, **excluding** paths under
    /// `docs/benchmarks/results/` (result files written by earlier runs do not change the code
    /// being measured). `None` if git is unavailable.
    pub dirty: Option<bool>,
}

/// Paths excluded from the dirty check.
pub const DIRTY_EXCLUDE: &str = ":(exclude)docs/benchmarks/results";

/// Queries git in `dir`.
pub fn git_info(dir: &Path) -> GitInfo {
    let run = |args: &[&str]| -> Option<String> {
        let o = Command::new("git").args(args).current_dir(dir).output().ok()?;
        if !o.status.success() {
            return None;
        }
        String::from_utf8(o.stdout).ok()
    };
    let commit = run(&["rev-parse", "HEAD"]).map(|s| s.trim().to_string());
    let dirty = commit.as_ref().and_then(|_| {
        // Top-level-relative pathspec so the exclusion works from any subdirectory.
        let top = run(&["rev-parse", "--show-toplevel"])?;
        let o = Command::new("git")
            .args(["status", "--porcelain", "--", ".", DIRTY_EXCLUDE])
            .current_dir(top.trim())
            .output()
            .ok()?;
        if !o.status.success() {
            return None;
        }
        Some(!o.stdout.is_empty())
    });
    GitInfo { commit, dirty }
}

/// `git rev-parse --show-toplevel` from `dir`.
pub fn git_toplevel(dir: &Path) -> Option<std::path::PathBuf> {
    let o = Command::new("git").args(["rev-parse", "--show-toplevel"]).current_dir(dir).output().ok()?;
    if !o.status.success() {
        return None;
    }
    let s = String::from_utf8(o.stdout).ok()?;
    Some(std::path::PathBuf::from(s.trim()))
}

impl GitInfo {
    /// JSON encoding.
    pub fn to_json(&self) -> Json {
        ObjBuilder::new()
            .put("commit", Json::opt_str(self.commit.as_deref()))
            .put("dirty", self.dirty.map_or(Json::Null, Json::Bool))
            .build()
    }
}

/// Civil date (proleptic Gregorian) from days since 1970-01-01 (H. Hinnant's algorithm).
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// ISO-8601 UTC timestamp ("YYYY-MM-DDTHH:MM:SSZ") for seconds since the Unix epoch.
pub fn iso8601_utc(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let sod = secs.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", sod / 3600, (sod % 3600) / 60, sod % 60)
}

/// The current UTC time as ISO 8601 (wall clock; used only for record metadata).
pub fn now_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    iso8601_utc(secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CPUINFO: &str = "processor\t: 0\nvendor_id\t: GenuineIntel\ncpu family\t: 6\nmodel\t\t: 173\n\
model name\t: Intel(R) Xeon(R) Processor @ 2.30GHz\nstepping\t: 0\ncache size\t: 516096 KB\n\
flags\t\t: fpu sse4_2 avx avx2 fma bmi2 avx512f hypervisor\n\nprocessor\t: 1\ncpu family\t: 6\n\
model\t\t: 173\nmodel name\t: Intel(R) Xeon(R) Processor @ 2.30GHz\nflags\t\t: fpu\n";

    #[test]
    fn cpuinfo_parsing() {
        let c = parse_cpuinfo(CPUINFO);
        assert_eq!(c.processors, 2);
        assert_eq!(c.model_name.as_deref(), Some("Intel(R) Xeon(R) Processor @ 2.30GHz"));
        assert_eq!(c.cpu_id.as_deref(), Some("6/173/0"));
        assert_eq!(c.cache_size.as_deref(), Some("516096 KB"));
        assert_eq!(c.flags, ["fpu", "sse4_2", "avx", "avx2", "fma", "bmi2", "avx512f", "hypervisor"]);
    }

    #[test]
    fn proc_parsers() {
        assert_eq!(parse_meminfo_total_kib("MemTotal:       16473196 kB\nMemFree: 1 kB\n"), Some(16_473_196));
        assert_eq!(parse_loadavg("2.07 1.58 1.15 2/160 24995\n"), Some([2.07, 1.58, 1.15]));
        assert_eq!(parse_loadavg("garbage"), None);
        assert_eq!(
            parse_proc_stat_steal(
                "cpu  1537687 0 67505 3847299 1852 0 7487 12450 0 0\ncpu0 1 2 3 4 5 6 7 8 9 10\n"
            ),
            Some(12_450)
        );
        assert_eq!(parse_cpu_list("0-3,6"), Some(vec![0, 1, 2, 3, 6]));
        assert_eq!(parse_cpu_list("2"), Some(vec![2]));
        assert_eq!(parse_cpu_list("3-1"), None);
        assert_eq!(parse_status_cpus_allowed("Name:\tx\nCpus_allowed_list:\t0-3\n").as_deref(), Some("0-3"));
        let stat = "28918 (c a) t) R 28911 28918 28911 0 -1 4194304 86 0 0 0 0 0 0 0 20 5 1 0 1370649 \
2932736 365 18446744073709551615 1 2 3 0 0 0 0 0 0 0 0 0 17 3 0 1 0 0 0";
        assert_eq!(parse_stat_nice_policy(stat), Some((5, 1)));
        assert_eq!(sched_policy_name(0), "SCHED_OTHER");
    }

    #[test]
    fn dates() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_723), (2024, 1, 1));
        assert_eq!(civil_from_days(-1), (1969, 12, 31));
        // 2000-02-29 is day 11016 (leap day in a century leap year).
        assert_eq!(civil_from_days(11_016), (2000, 2, 29));
        // 1_781_481_600 s = 2026-06-15T00:00:00Z (checked with python3 datetime).
        assert_eq!(iso8601_utc(1_781_481_600 + 3_723), "2026-06-15T01:02:03Z");
    }

    #[test]
    fn toolchain_is_populated() {
        let t = toolchain();
        assert!(t.rustc.starts_with("rustc "), "{}", t.rustc);
        assert!(!t.target.is_empty());
        assert!(!t.opt_level.is_empty());
        assert_eq!(
            compiled_with_avx512(),
            cfg!(target_feature = "avx512f") || features_contain_avx512(&t.target_features)
        );
        assert!(features_contain_avx512(&["sse2", "avx512bw"]));
        assert!(!features_contain_avx512(&["sse2", "avx2", "fma"]));
    }

    #[test]
    fn live_machine_and_env_do_not_panic_and_encode() {
        let m = machine();
        let j = m.to_json();
        assert!(crate::json::parse(&j.to_compact()).is_ok());
        let s = load_snapshot();
        let e = env_info(&s, &s);
        assert_eq!(e.steal_ticks.unwrap_or(0), 0);
        assert!(crate::json::parse(&e.to_json().to_compact()).is_ok());
        // The live record carries this process's values (null when unset).
        let j = e.to_json();
        for (key, var) in [("valgrind_opts", "VALGRIND_OPTS"), ("glibc_tunables", "GLIBC_TUNABLES")] {
            let want = std::env::var_os(var).map(|v| v.to_string_lossy().into_owned());
            assert_eq!(j.get(key).and_then(Json::as_str).map(str::to_string), want, "{key}");
            assert!(j.get(key).is_some(), "{key} missing");
        }
        assert!(j.get("malloc_vars").and_then(Json::as_object).is_some());
    }

    #[test]
    fn measurement_vars_are_recorded() {
        // Erratum 14(b): VALGRIND_OPTS and GLIBC_TUNABLES change icount results without changing
        // the binary, but records did not carry them (B-0005: only the gate-4 script did).
        let os = |k: &str, v: &str| (OsString::from(k), OsString::from(v));
        let m = MeasurementVars::from_vars([
            os("PATH", "/usr/bin"),
            os("MALLOC_TOP_PAD_", "1"),
            os("GLIBC_TUNABLES", "glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0"),
            os("VALGRIND_OPTS", ""),
            os("MALLOC_ARENA_MAX", "2"),
            os("MALLOCX", "not recorded"),
            os("LD_PRELOAD", "not recorded"),
        ]);
        assert_eq!(m.valgrind_opts.as_deref(), Some(""), "set but empty is recorded as set");
        assert_eq!(m.glibc_tunables.as_deref(), Some("glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0"));
        assert_eq!(
            m.malloc,
            [
                ("MALLOC_ARENA_MAX".to_string(), "2".to_string()),
                ("MALLOC_TOP_PAD_".to_string(), "1".to_string())
            ]
        );
        let s = LoadSnapshot { load: None, steal_ticks: None };
        let mut e = env_info(&s, &s);
        e.vars = m;
        let j = e.to_json();
        assert_eq!(j.get("valgrind_opts").and_then(Json::as_str), Some(""));
        assert_eq!(
            j.get("glibc_tunables").and_then(Json::as_str),
            Some("glibc.malloc.tcache_count=0:glibc.malloc.mxfast=0")
        );
        assert_eq!(j.path(&["malloc_vars", "MALLOC_ARENA_MAX"]).and_then(Json::as_str), Some("2"));
        assert_eq!(j.path(&["malloc_vars", "MALLOC_TOP_PAD_"]).and_then(Json::as_str), Some("1"));
        // Review finding F9: a name repeated in the environment block keeps its first value (as
        // getenv), and malloc_vars does not repeat a member name, so the record stays readable.
        let m = MeasurementVars::from_vars([
            os("VALGRIND_OPTS", "--vgdb=no"),
            os("MALLOC_ARENA_MAX", "2"),
            os("GLIBC_TUNABLES", "first"),
            os("VALGRIND_OPTS", "--vgdb=yes"),
            os("MALLOC_ARENA_MAX", "8"),
            os("GLIBC_TUNABLES", "second"),
        ]);
        assert_eq!(m.valgrind_opts.as_deref(), Some("--vgdb=no"));
        assert_eq!(m.glibc_tunables.as_deref(), Some("first"));
        assert_eq!(m.malloc, [("MALLOC_ARENA_MAX".to_string(), "2".to_string())]);
        e.vars = m;
        let line = format!(r#"{{"schema":"vx-bench/1","env":{}}}"#, e.to_json().to_compact());
        assert!(crate::gate::parse_records(&line).is_ok(), "{line}");
        // Unset variables are null, and no MALLOC_* variable gives an empty object.
        e.vars = MeasurementVars::from_vars([os("HOME", "/root")]);
        let j = e.to_json();
        assert!(j.get("valgrind_opts").is_some_and(|v| *v == Json::Null));
        assert!(j.get("glibc_tunables").is_some_and(|v| *v == Json::Null));
        assert_eq!(j.get("malloc_vars"), Some(&Json::Obj(Vec::new())));
    }
}
