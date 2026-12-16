//! One JSON record per measurement, with the ADR 0004 fields: schema, git commit and dirty flag,
//! dates, machine, toolchain, environment (1-minute load before and after), the command line,
//! parameters, counters, timing and verdicts.
//!
//! Every record names its evidence class (ADR 0004 §1): the counters (steps, bytes, sectors,
//! counts, hashes, mismatches) are class (a). Wall and CPU time are one sample of one invocation,
//! so they are never an ADR 0004 §5 wall-mode result (N ≥ 30 samples, P ≥ 5 invocations): they
//! are context when the 1-minute load is ≤ 1.5 at both ends (ADR 0004's idle rule) and "not
//! measured" otherwise. `exit_status`, `stderr_tail` and `artifact_exists` (ADR 0004 §9) are the
//! Run stage's to fill when it files a record: a record is written before its process exits.

use std::path::{Path, PathBuf};
use std::time::Instant;
use vx_bench::json::{Json, ObjBuilder};
use vx_bench::machine::{self, LoadSnapshot};

/// The record schema id.
pub const SCHEMA: &str = "vx-raycast/m1_stage_c/1";

/// ADR 0004 §1 evidence class of every stage C record.
pub const EVIDENCE_CLASS: &str = "a (counters: steps, bytes, sectors, counts, hashes, mismatches); timing is context only (one sample, one invocation)";

/// Timing status at idle load: context, not a wall-mode result.
pub const TIMING_IDLE: &str = "context: one sample of one invocation at 1-minute load <= 1.5 at start and end (not an ADR 0004 §5 wall-mode result, which needs N >= 30 samples and P >= 5 invocations)";

/// ADR 0004's idle rule: a timing is a result only if the 1-minute load is at most this at the
/// start and at the end.
pub const IDLE_LOAD_MAX: f64 = 1.5;

/// What every record of one run shares.
pub struct RunInfo {
    /// Output directory of this world.
    pub dir: PathBuf,
    /// The command line.
    pub argv: Vec<String>,
    /// World description (extent, content hash, seed).
    pub world_json: Json,
    /// `git_info` of the source tree.
    pub git: Json,
    /// Options that differ from the gate run (empty for a gate run); every record carries them.
    pub reduced: Vec<String>,
}

/// A measurement in progress: started at construction, written by [`Measurement::finish`].
pub struct Measurement {
    name: &'static str,
    gate: &'static str,
    start: LoadSnapshot,
    date_start: String,
    t0: Instant,
    cpu0: Option<u64>,
}

/// Process CPU time (user + system) in milliseconds, from `/proc/self/stat` (Linux only).
pub fn cpu_ms() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let s = std::fs::read_to_string("/proc/self/stat").ok()?;
        // Fields after the parenthesised command name; utime and stime are fields 14 and 15.
        let rest = &s[s.rfind(')')? + 2..];
        let f: Vec<&str> = rest.split_whitespace().collect();
        let utime: u64 = f.get(11)?.parse().ok()?;
        let stime: u64 = f.get(12)?.parse().ok()?;
        // USER_HZ is 100 on every Linux configuration this project targets.
        Some((utime + stime) * 10)
    }
    #[cfg(not(target_os = "linux"))]
    {
        None
    }
}

impl Measurement {
    /// Starts a measurement.
    pub fn start(name: &'static str, gate: &'static str) -> Measurement {
        Measurement {
            name,
            gate,
            start: machine::load_snapshot(),
            date_start: machine::now_utc(),
            t0: Instant::now(),
            cpu0: cpu_ms(),
        }
    }

    /// Writes `DIR/<name>.json` and returns its path.
    pub fn finish(self, run: &RunInfo, params: Json, counters: Json, verdicts: Json) -> PathBuf {
        let wall_ms = self.t0.elapsed().as_secs_f64() * 1e3;
        let cpu_ms = match (self.cpu0, cpu_ms()) {
            (Some(a), Some(b)) => Some(b.saturating_sub(a)),
            _ => None,
        };
        let end = machine::load_snapshot();
        let env = machine::env_info(&self.start, &end);
        let idle = |l: Option<[f64; 3]>| l.is_some_and(|l| l[0] <= IDLE_LOAD_MAX);
        let valid = idle(self.start.load) && idle(end.load);
        let timing = ObjBuilder::new()
            .put(
                "status",
                Json::str(if valid {
                    TIMING_IDLE
                } else {
                    "not measured (1-minute load above 1.5 at start or end, or unknown; wall and CPU time are context only)"
                }),
            )
            .put("wall_ms", Json::f64(wall_ms))
            .put("cpu_ms", cpu_ms.map_or(Json::Null, Json::u64))
            .build();
        let rec = ObjBuilder::new()
            .put("schema", Json::str(SCHEMA))
            .put("measurement", Json::str(self.name))
            .put("gate", Json::str(self.gate))
            .put("evidence_class", Json::str(EVIDENCE_CLASS))
            .put("world", run.world_json.clone())
            .put("git", run.git.clone())
            .put("date_start", Json::str(self.date_start.clone()))
            .put("date_end", Json::str(machine::now_utc()))
            .put("command", Json::str(run.argv.join(" ")))
            .put("machine", machine::machine().to_json())
            .put("toolchain", machine::toolchain().to_json())
            .put("env", env.to_json())
            .put("timing", timing)
            .put("reduced_parameters", Json::Arr(run.reduced.iter().map(|r| Json::str(r.clone())).collect()))
            .put("params", params)
            .put("counters", counters)
            .put("verdicts", verdicts)
            .put("exit_status", Json::Null)
            .put("stderr_tail", Json::Null)
            .put("artifact_exists", Json::Null)
            .put(
                "provenance_note",
                Json::str("exit_status, stderr_tail and artifact_exists (ADR 0004 §9) are filled by the Run stage when it files the record; the harness writes the record before its process exits"),
            )
            .build();
        let path = run.dir.join(format!("{}.json", self.name));
        write_json(&path, &rec);
        path
    }
}

/// Writes pretty JSON with a trailing newline; panics on I/O errors (the harness cannot continue).
pub fn write_json(path: &Path, v: &Json) {
    let mut s = v.to_pretty();
    s.push('\n');
    std::fs::write(path, s).unwrap_or_else(|e| panic!("cannot write {}: {e}", path.display()));
}

/// `{ "pass": bool, "rule": ..., "detail": ... }`.
pub fn verdict(pass: bool, rule: &str, detail: Json) -> Json {
    ObjBuilder::new()
        .put("verdict", Json::str(if pass { "pass" } else { "fail" }))
        .put("rule", Json::str(rule))
        .put("detail", detail)
        .build()
}

/// A verdict that only reports (no pass/fail rule applies in M1).
pub fn context(note: &str) -> Json {
    ObjBuilder::new().put("verdict", Json::str("context")).put("rule", Json::str(note)).build()
}

/// `Json::f64` that maps non-finite values to null.
pub fn num(v: f64) -> Json {
    if v.is_finite() { Json::f64(v) } else { Json::Null }
}

/// A ratio `a / b` as JSON (null when `b == 0`).
pub fn ratio(a: f64, b: f64) -> Json {
    if b == 0.0 { Json::Null } else { num(a / b) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_name_their_evidence_class_and_never_call_one_sample_a_result() {
        let dir = std::env::temp_dir().join(format!("m1_stage_c_record_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let run = RunInfo {
            dir: dir.clone(),
            argv: vec!["x".into()],
            world_json: Json::Null,
            git: Json::Null,
            reduced: vec!["--gate2-side 8 (< 1024)".into()],
        };
        let path = Measurement::start("probe", "none").finish(&run, Json::Null, Json::Null, Json::Null);
        let j = vx_bench::json::parse(&std::fs::read_to_string(&path).unwrap()).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(j.get("evidence_class").and_then(Json::as_str), Some(EVIDENCE_CLASS));
        let status = j.get("timing").and_then(|t| t.get("status")).and_then(Json::as_str).unwrap();
        assert!(status.starts_with("context") || status.starts_with("not measured"), "{status}");
        assert!(!status.starts_with("result"));
        assert_eq!(j.get("exit_status"), Some(&Json::Null), "not known when the record is written");
        assert_eq!(j.get("reduced_parameters").and_then(Json::as_array).map(<[Json]>::len), Some(1));
        for k in ["stderr_tail", "artifact_exists", "env", "machine", "toolchain", "command", "git"] {
            assert!(j.get(k).is_some(), "{k}");
        }
    }
}
