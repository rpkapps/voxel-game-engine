//! `frames` mode: tail statistics of frame-time streams (report 07 §3.3, §6.3).
//!
//! Input: JSONL streams of [`FrameRecord`]s (one replay or capture per file). The frame time is
//! the present-to-present interval between consecutive records **of the same stream**; streams
//! are pooled for quantiles (report 07 §1: "frames from ≥ 5 replays are pooled") and also
//! reported individually (max and hitch counts per run, for short windows).
//!
//! - Quantile point estimates are nearest-rank (an observed frame); their 95% CIs are exact
//!   distribution-free order-statistic intervals. When `n` is too small for a two-sided interval
//!   the quantile is reported as "insufficient n" with the minimum `n` instead of a value.
//! - Hitch (> 1.5 T) and visible-stall (> 3 T) rates carry two-sided Clopper–Pearson intervals
//!   and a one-sided 95% upper bound.

use crate::json::{self, Json, ObjBuilder};
use crate::machine;
use crate::stats;
use std::path::Path;

/// One frame as written by the engine (report 07 §6.2). Arrays are variable-length here; the
/// engine fixes their sizes (`N_SUBSYS`, `N_PASS`, ...). Only `frame` and `t_present_ns` are
/// required by the analysis.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FrameRecord {
    /// Frame index (strictly increasing within a stream).
    pub frame: u64,
    /// Simulation tick presented by this frame.
    pub tick: u64,
    /// Present timestamp in ns (monotonic clock; non-decreasing within a stream).
    pub t_present_ns: u64,
    /// Main-thread CPU time of the frame.
    pub cpu_main_ns: Option<u32>,
    /// Per-subsystem job time.
    pub cpu_jobs_ns: Vec<u32>,
    /// Per-pass GPU time.
    pub gpu_pass_ns: Vec<u32>,
    /// GPU frame time (last minus first timestamp).
    pub gpu_frame_ns: Option<u32>,
    /// Work meters.
    pub meters: Vec<u32>,
    /// Queue lengths.
    pub queue_len: Vec<u32>,
    /// VRAM bytes per pool.
    pub vram_bytes: Vec<u64>,
    /// Tagged RAM bytes.
    pub ram_tagged: Vec<u64>,
}

fn u32_arr(v: &[u32]) -> Json {
    Json::Arr(v.iter().map(|&x| Json::u64(u64::from(x))).collect())
}

fn u64_arr(v: &[u64]) -> Json {
    Json::Arr(v.iter().map(|&x| Json::u64(x)).collect())
}

fn get_u64(j: &Json, k: &str) -> Result<Option<u64>, String> {
    match j.get(k) {
        None | Some(Json::Null) => Ok(None),
        Some(v) => v.as_u64().map(Some).ok_or_else(|| format!("field {k:?} is not a non-negative integer")),
    }
}

fn get_u32(j: &Json, k: &str) -> Result<Option<u32>, String> {
    get_u64(j, k)?.map(|v| u32::try_from(v).map_err(|_| format!("field {k:?} exceeds u32"))).transpose()
}

fn get_arr<T>(j: &Json, k: &str, conv: impl Fn(u64) -> Option<T>) -> Result<Vec<T>, String> {
    match j.get(k) {
        None | Some(Json::Null) => Ok(Vec::new()),
        Some(Json::Arr(a)) => a
            .iter()
            .map(|v| {
                v.as_u64()
                    .and_then(&conv)
                    .ok_or_else(|| format!("field {k:?} has a non-integer or out-of-range element"))
            })
            .collect(),
        Some(_) => Err(format!("field {k:?} is not an array")),
    }
}

impl FrameRecord {
    /// JSON object (one JSONL line).
    pub fn to_json(&self) -> Json {
        ObjBuilder::new()
            .put("frame", Json::u64(self.frame))
            .put("tick", Json::u64(self.tick))
            .put("t_present_ns", Json::u64(self.t_present_ns))
            .put("cpu_main_ns", self.cpu_main_ns.map_or(Json::Null, |v| Json::u64(u64::from(v))))
            .put("cpu_jobs_ns", u32_arr(&self.cpu_jobs_ns))
            .put("gpu_pass_ns", u32_arr(&self.gpu_pass_ns))
            .put("gpu_frame_ns", self.gpu_frame_ns.map_or(Json::Null, |v| Json::u64(u64::from(v))))
            .put("meters", u32_arr(&self.meters))
            .put("queue_len", u32_arr(&self.queue_len))
            .put("vram_bytes", u64_arr(&self.vram_bytes))
            .put("ram_tagged", u64_arr(&self.ram_tagged))
            .build()
    }

    /// Parses a record; `frame` and `t_present_ns` are required, unknown fields are ignored.
    pub fn from_json(j: &Json) -> Result<FrameRecord, String> {
        if j.as_object().is_none() {
            return Err("not a JSON object".into());
        }
        let u32c = |v: u64| u32::try_from(v).ok();
        Ok(FrameRecord {
            frame: get_u64(j, "frame")?.ok_or("missing field \"frame\"")?,
            tick: get_u64(j, "tick")?.unwrap_or(0),
            t_present_ns: get_u64(j, "t_present_ns")?.ok_or("missing field \"t_present_ns\"")?,
            cpu_main_ns: get_u32(j, "cpu_main_ns")?,
            cpu_jobs_ns: get_arr(j, "cpu_jobs_ns", u32c)?,
            gpu_pass_ns: get_arr(j, "gpu_pass_ns", u32c)?,
            gpu_frame_ns: get_u32(j, "gpu_frame_ns")?,
            meters: get_arr(j, "meters", u32c)?,
            queue_len: get_arr(j, "queue_len", u32c)?,
            vram_bytes: get_arr(j, "vram_bytes", Some)?,
            ram_tagged: get_arr(j, "ram_tagged", Some)?,
        })
    }
}

/// Parses a JSONL stream (blank lines ignored). Errors name the 1-based line. Frames must be
/// strictly increasing and present timestamps non-decreasing.
pub fn parse_jsonl(text: &str) -> Result<Vec<FrameRecord>, String> {
    let mut out: Vec<FrameRecord> = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let j = json::parse(line).map_err(|e| format!("line {}: {e}", i + 1))?;
        let r = FrameRecord::from_json(&j).map_err(|e| format!("line {}: {e}", i + 1))?;
        if let Some(prev) = out.last() {
            if r.frame <= prev.frame {
                return Err(format!(
                    "line {}: frame {} does not increase (previous {})",
                    i + 1,
                    r.frame,
                    prev.frame
                ));
            }
            if r.t_present_ns < prev.t_present_ns {
                return Err(format!("line {}: t_present_ns goes backwards", i + 1));
            }
        }
        out.push(r);
    }
    Ok(out)
}

/// Analysis settings.
#[derive(Clone, Debug, PartialEq)]
pub struct FramesConfig {
    /// Display refresh rate defining the period T.
    pub refresh_hz: f64,
    /// Records dropped from the start of every stream (explicit, recorded; never implicit).
    pub skip_frames: u64,
    /// Confidence level of all intervals.
    pub confidence: f64,
    /// Quantiles to report.
    pub quantiles: Vec<f64>,
}

impl Default for FramesConfig {
    fn default() -> Self {
        FramesConfig {
            refresh_hz: 60.0,
            skip_frames: 0,
            confidence: 0.95,
            quantiles: vec![0.5, 0.9, 0.99, 0.999],
        }
    }
}

impl FramesConfig {
    /// The display period T in ms.
    pub fn period_ms(&self) -> f64 {
        1000.0 / self.refresh_hz
    }
}

/// A quantile estimate or an "insufficient n" verdict.
#[derive(Clone, Debug, PartialEq)]
pub struct QuantileEst {
    /// The quantile, e.g. 0.99.
    pub q: f64,
    /// Nearest-rank value; `None` = insufficient n.
    pub value: Option<f64>,
    /// Order-statistic CI values.
    pub ci: Option<(f64, f64)>,
    /// 1-based ranks of the CI ends.
    pub ranks: Option<(u64, u64)>,
    /// Minimum n for a two-sided CI at this quantile.
    pub n_min: u64,
}

/// Distribution summary of one metric.
#[derive(Clone, Debug, PartialEq)]
pub struct MetricStats {
    /// Metric name, e.g. "present_ms".
    pub name: String,
    /// Number of values.
    pub n: u64,
    /// Minimum.
    pub min: f64,
    /// Maximum.
    pub max: f64,
    /// Unscaled MAD.
    pub mad: f64,
    /// Requested quantiles.
    pub quantiles: Vec<QuantileEst>,
}

/// A rare-event rate with exact binomial bounds.
#[derive(Clone, Debug, PartialEq)]
pub struct RateEst {
    /// Threshold in ms (events are frames strictly above it).
    pub threshold_ms: f64,
    /// Events.
    pub count: u64,
    /// Trials (frame intervals).
    pub n: u64,
    /// Two-sided Clopper–Pearson interval.
    pub ci: (f64, f64),
    /// One-sided upper bound at the same confidence.
    pub upper: f64,
}

/// Per-stream figures.
#[derive(Clone, Debug, PartialEq)]
pub struct StreamStats {
    /// Stream label (file name).
    pub name: String,
    /// Records after skipping.
    pub frames: u64,
    /// Present intervals.
    pub intervals: u64,
    /// Largest interval (ms), NaN if none.
    pub max_ms: f64,
    /// Intervals > 1.5 T.
    pub hitches: u64,
    /// Intervals > 3 T.
    pub stalls: u64,
}

/// Result of [`analyze`].
#[derive(Clone, Debug, PartialEq)]
pub struct FramesReport {
    /// Present-to-present intervals, pooled.
    pub present: MetricStats,
    /// Main-thread CPU time, if any record carries it.
    pub cpu_main: Option<MetricStats>,
    /// GPU frame time, if any record carries it.
    pub gpu_frame: Option<MetricStats>,
    /// Hitches (> 1.5 T).
    pub hitches: RateEst,
    /// Visible stalls (> 3 T).
    pub stalls: RateEst,
    /// Per stream.
    pub streams: Vec<StreamStats>,
    /// T in ms.
    pub period_ms: f64,
}

/// Distribution summary with order-statistic CIs. `values` need not be sorted.
pub fn metric_stats(name: &str, values: &[f64], quantiles: &[f64], confidence: f64) -> MetricStats {
    let s = stats::sorted(values);
    let n = s.len() as u64;
    let (min, max) = stats::min_max(&s);
    let qs = quantiles
        .iter()
        .map(|&q| {
            let n_min = stats::min_n_for_quantile(q, confidence);
            match stats::order_stat_ci(n, q, confidence) {
                Some((l, u)) => QuantileEst {
                    q,
                    value: Some(stats::nearest_rank_sorted(&s, q)),
                    ci: Some((s[(l - 1) as usize], s[(u - 1) as usize])),
                    ranks: Some((l, u)),
                    n_min,
                },
                None => QuantileEst { q, value: None, ci: None, ranks: None, n_min },
            }
        })
        .collect();
    MetricStats { name: name.to_string(), n, min, max, mad: stats::mad(&s), quantiles: qs }
}

fn rate(threshold_ms: f64, count: u64, n: u64, confidence: f64) -> RateEst {
    RateEst {
        threshold_ms,
        count,
        n,
        ci: stats::clopper_pearson(count, n, confidence),
        upper: stats::clopper_pearson_upper(count, n, confidence),
    }
}

/// Analyses named streams.
pub fn analyze(streams: &[(String, Vec<FrameRecord>)], cfg: &FramesConfig) -> Result<FramesReport, String> {
    if !(cfg.refresh_hz > 0.0 && cfg.refresh_hz.is_finite()) {
        return Err("refresh rate must be positive".into());
    }
    let t = cfg.period_ms();
    let (hitch_ms, stall_ms) = (1.5 * t, 3.0 * t);
    let mut present = Vec::new();
    let mut cpu = Vec::new();
    let mut gpu = Vec::new();
    let mut per = Vec::new();
    for (name, recs) in streams {
        // `parse_jsonl` enforces this order, but `analyze` is public and takes any records: a
        // decreasing timestamp would underflow the u64 subtraction below (a panic in debug
        // builds, a ~584-year "interval" in release builds).
        if let Some(i) = recs.windows(2).position(|w| w[1].t_present_ns < w[0].t_present_ns) {
            return Err(format!("stream {name}: t_present_ns goes backwards at record index {}", i + 1));
        }
        let recs = recs.get(cfg.skip_frames as usize..).unwrap_or(&[]);
        let iv: Vec<f64> =
            recs.windows(2).map(|w| (w[1].t_present_ns - w[0].t_present_ns) as f64 / 1e6).collect();
        per.push(StreamStats {
            name: name.clone(),
            frames: recs.len() as u64,
            intervals: iv.len() as u64,
            max_ms: iv.iter().copied().fold(f64::NAN, f64::max),
            hitches: iv.iter().filter(|&&x| x > hitch_ms).count() as u64,
            stalls: iv.iter().filter(|&&x| x > stall_ms).count() as u64,
        });
        present.extend(iv);
        cpu.extend(recs.iter().filter_map(|r| r.cpu_main_ns).map(|v| f64::from(v) / 1e6));
        gpu.extend(recs.iter().filter_map(|r| r.gpu_frame_ns).map(|v| f64::from(v) / 1e6));
    }
    if present.is_empty() {
        return Err("no frame intervals (need at least 2 records per stream after skipping)".into());
    }
    let n = present.len() as u64;
    let hitches = present.iter().filter(|&&x| x > hitch_ms).count() as u64;
    let stalls = present.iter().filter(|&&x| x > stall_ms).count() as u64;
    Ok(FramesReport {
        present: metric_stats("present_ms", &present, &cfg.quantiles, cfg.confidence),
        cpu_main: (!cpu.is_empty())
            .then(|| metric_stats("cpu_main_ms", &cpu, &cfg.quantiles, cfg.confidence)),
        gpu_frame: (!gpu.is_empty())
            .then(|| metric_stats("gpu_frame_ms", &gpu, &cfg.quantiles, cfg.confidence)),
        hitches: rate(hitch_ms, hitches, n, cfg.confidence),
        stalls: rate(stall_ms, stalls, n, cfg.confidence),
        streams: per,
        period_ms: t,
    })
}

/// "p50", "p99", "p99.9".
pub fn quantile_label(q: f64) -> String {
    let p = q * 100.0;
    let s = format!("{p:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    format!("p{s}")
}

fn metric_json(m: &MetricStats) -> Json {
    let mut qs = ObjBuilder::new();
    for q in &m.quantiles {
        let j = match q.value {
            Some(v) => ObjBuilder::new()
                .put("value", Json::f64(v))
                .put("ci95", q.ci.map_or(Json::Null, |(a, b)| Json::f64_array(&[a, b])))
                .put(
                    "ranks",
                    q.ranks.map_or(Json::Null, |(l, u)| Json::Arr(vec![Json::u64(l), Json::u64(u)])),
                )
                .put("n_min", Json::u64(q.n_min))
                .build(),
            None => ObjBuilder::new()
                .put("value", Json::Null)
                .put("status", Json::str("insufficient n"))
                .put("n_min", Json::u64(q.n_min))
                .build(),
        };
        qs.push(&quantile_label(q.q), j);
    }
    ObjBuilder::new()
        .put("unit", Json::str("ms"))
        .put("n", Json::u64(m.n))
        .put("min", Json::f64(m.min))
        .put("max", Json::f64(m.max))
        .put("mad", Json::f64(m.mad))
        .put("quantiles", qs.build())
        .build()
}

fn rate_json(r: &RateEst) -> Json {
    ObjBuilder::new()
        .put("threshold_ms", Json::f64(r.threshold_ms))
        .put("count", Json::u64(r.count))
        .put("n", Json::u64(r.n))
        .put("rate", Json::f64(if r.n > 0 { r.count as f64 / r.n as f64 } else { f64::NAN }))
        .put("ci95_clopper_pearson", Json::f64_array(&[r.ci.0, r.ci.1]))
        .put("upper95_one_sided", Json::f64(r.upper))
        .build()
}

/// The report body (everything except the common record header).
pub fn report_body_json(rep: &FramesReport) -> Vec<(String, Json)> {
    let med = rep.present.quantiles.iter().find(|q| q.q == 0.5);
    let summary = ObjBuilder::new()
        .put("unit", Json::str("ms"))
        .put("estimator", Json::str("nearest-rank median of pooled present intervals"))
        .put("n", Json::u64(rep.present.n))
        .put("median", med.and_then(|q| q.value).map_or(Json::Null, Json::f64))
        .put("ci95", med.and_then(|q| q.ci).map_or(Json::Null, |(a, b)| Json::f64_array(&[a, b])))
        .put("mad", Json::f64(rep.present.mad))
        .put("min", Json::f64(rep.present.min))
        .put("max", Json::f64(rep.present.max))
        .build();
    let mut metrics = ObjBuilder::new().put("present_ms", metric_json(&rep.present));
    if let Some(m) = &rep.cpu_main {
        metrics.push("cpu_main_ms", metric_json(m));
    }
    if let Some(m) = &rep.gpu_frame {
        metrics.push("gpu_frame_ms", metric_json(m));
    }
    let frames: u64 = rep.streams.iter().map(|s| s.frames).sum();
    let counters = ObjBuilder::new()
        .put("frames", Json::u64(frames))
        .put("intervals", Json::u64(rep.present.n))
        .put("hitches", Json::u64(rep.hitches.count))
        .put("stalls", Json::u64(rep.stalls.count))
        .put("streams", Json::u64(rep.streams.len() as u64))
        .build();
    let per_stream = Json::Arr(
        rep.streams
            .iter()
            .map(|s| {
                ObjBuilder::new()
                    .put("name", Json::str(&s.name))
                    .put("frames", Json::u64(s.frames))
                    .put("intervals", Json::u64(s.intervals))
                    .put("max_ms", Json::f64(s.max_ms))
                    .put("hitches", Json::u64(s.hitches))
                    .put("stalls", Json::u64(s.stalls))
                    .build()
            })
            .collect(),
    );
    vec![
        ("summary".into(), summary),
        ("counters".into(), counters),
        ("metrics".into(), metrics.build()),
        ("hitches".into(), rate_json(&rep.hitches)),
        ("stalls".into(), rate_json(&rep.stalls)),
        ("per_stream".into(), per_stream),
    ]
}

fn fmt_q(q: &QuantileEst) -> String {
    match (q.value, q.ci) {
        (Some(v), Some((a, b))) => format!("{} {v:.3} [{a:.3}, {b:.3}]", quantile_label(q.q)),
        _ => format!("{} insufficient n (need >= {})", quantile_label(q.q), q.n_min),
    }
}

/// Human-readable summary lines.
pub fn report_text(id: &str, rep: &FramesReport) -> String {
    let mut s = format!(
        "frames {id}: {} intervals from {} stream(s), T = {:.3} ms\n",
        rep.present.n,
        rep.streams.len(),
        rep.period_ms
    );
    for m in [Some(&rep.present), rep.cpu_main.as_ref(), rep.gpu_frame.as_ref()].into_iter().flatten() {
        let qs: Vec<String> = m.quantiles.iter().map(fmt_q).collect();
        s += &format!(
            "  {:<13} {}  min {:.3}  max {:.3}  MAD {:.3}  (n={})\n",
            m.name,
            qs.join("  "),
            m.min,
            m.max,
            m.mad,
            m.n
        );
    }
    for (label, r) in [("hitches", &rep.hitches), ("stalls", &rep.stalls)] {
        s += &format!(
            "  {label:<8} (> {:.3} ms): {} / {}  CP95 [{:.3e}, {:.3e}]  one-sided upper95 {:.3e}\n",
            r.threshold_ms, r.count, r.n, r.ci.0, r.ci.1, r.upper
        );
    }
    for st in &rep.streams {
        s += &format!(
            "  stream {}: {} frames, max {:.3} ms, {} hitches, {} stalls\n",
            st.name, st.frames, st.max_ms, st.hitches, st.stalls
        );
    }
    s
}

/// Usage of the `vx-bench-frames` binary.
pub const FRAMES_USAGE: &str = "\
vx-bench-frames: frame-time tail statistics from FrameRecord JSONL streams

USAGE: vx-bench-frames --id ID --out PATH|-|none [--refresh-hz HZ] [--skip-frames K]
                       [--confidence C] FILE.jsonl...

Each FILE is one stream (replay/capture); intervals are computed within a stream and pooled.
Output: one vx-bench/1 record (kind \"frames\") appended to --out, which is required: '-'
stdout, 'none' do not write, *.jsonl that file, any other path a directory (<dir>/<id>.jsonl).
There is no default destination (records used to go to docs/benchmarks/results/ by default).
";

/// Runs the `vx-bench-frames` CLI; returns the record.
pub fn run_cli(args: &[String]) -> Result<Option<Json>, String> {
    let mut cfg = FramesConfig::default();
    let mut id = None;
    let mut out = crate::config::Output::Unset;
    let mut files = Vec::new();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| format!("{a} needs a value"));
        match a.as_str() {
            "--id" => id = Some(val()?),
            "--refresh-hz" => cfg.refresh_hz = val()?.parse().map_err(|_| "--refresh-hz: invalid number")?,
            "--skip-frames" => {
                cfg.skip_frames = val()?.parse().map_err(|_| "--skip-frames: invalid number")?
            }
            "--confidence" => {
                cfg.confidence = val()?.parse().map_err(|_| "--confidence: invalid number")?;
                if !(cfg.confidence > 0.0 && cfg.confidence < 1.0) {
                    return Err("--confidence must be in (0, 1)".into());
                }
            }
            "--out" => out = crate::config::Output::parse(&val()?),
            "--help" | "-h" => {
                print!("{FRAMES_USAGE}");
                return Ok(None);
            }
            s if s.starts_with('-') => return Err(format!("unknown option {s:?}")),
            f => files.push(f.to_string()),
        }
    }
    let id = id.ok_or("--id is required")?;
    if out == crate::config::Output::Unset {
        return Err("--out is required (FILE.jsonl, DIR, - for stdout or none); there is no default \
                    destination"
            .into());
    }
    if files.is_empty() {
        return Err("no input files".into());
    }
    let date = machine::now_utc();
    let start = machine::load_snapshot();
    let mut streams = Vec::new();
    for f in &files {
        let text = std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?;
        streams.push((f.clone(), parse_jsonl(&text).map_err(|e| format!("{f}: {e}"))?));
    }
    let rep = analyze(&streams, &cfg)?;
    eprint!("{}", report_text(&id, &rep));
    let end = machine::load_snapshot();
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let mut command = vec!["vx-bench-frames".to_string()];
    command.extend(args.iter().map(|a| crate::config::shell_quote(a)));
    let harness = ObjBuilder::new()
        .put("mode", Json::str("frames"))
        .put("refresh_hz", Json::f64(cfg.refresh_hz))
        .put("period_ms", Json::f64(cfg.period_ms()))
        .put("skip_frames", Json::u64(cfg.skip_frames))
        .put("confidence", Json::f64(cfg.confidence))
        .put("inputs", Json::Arr(files.iter().map(Json::str).collect()))
        .put("quantile_method", Json::str("nearest-rank point; exact binomial order-statistic CI"))
        .put("hitch_rule", Json::str("interval > 1.5 T"))
        .put("stall_rule", Json::str("interval > 3 T"))
        .build();
    let mut rec = ObjBuilder::new()
        .put("schema", Json::str(crate::runner::SCHEMA))
        .put("id", Json::str(&id))
        .put("kind", Json::str("frames"))
        .put("arm", Json::Null)
        .put("git", machine::git_info(&cwd).to_json())
        .put("date_utc", Json::str(date))
        .put("command", Json::str(command.join(" ")))
        .put("machine", machine::machine().to_json())
        .put(
            "machine_role",
            Json::str("analysis machine (FrameRecord streams do not carry the capture machine)"),
        )
        .put("toolchain", machine::toolchain().to_json())
        .put("env", machine::env_info(&start, &end).to_json())
        .put("harness", harness)
        .put("params", Json::Obj(Vec::new()));
    for (k, v) in report_body_json(&rep) {
        rec.push(&k, v);
    }
    let rec = rec
        .put("exit_status", Json::Null)
        .put("stderr_tail", Json::Null)
        .put("artifact_exists", Json::Bool(files.iter().all(|f| Path::new(f).exists())))
        .build();
    let line = rec.to_compact();
    let path = match out {
        crate::config::Output::Unset => unreachable!("refused above"),
        crate::config::Output::Dir(d) => Some(d.join(format!("{}.jsonl", crate::runner::sanitize_id(&id)))),
        crate::config::Output::File(f) => Some(f),
        crate::config::Output::Stdout => {
            println!("{line}");
            None
        }
        crate::config::Output::Discard => None,
    };
    if let Some(p) = path {
        if let Some(d) = p.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(d).map_err(|e| format!("{}: {e}", d.display()))?;
        }
        use std::io::Write;
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&p)
            .map_err(|e| format!("{}: {e}", p.display()))?;
        writeln!(f, "{line}").map_err(|e| format!("{}: {e}", p.display()))?;
        eprintln!("    -> {}", p.display());
    }
    Ok(Some(rec))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stream(intervals_ms: &[f64]) -> Vec<FrameRecord> {
        let mut t = 1_000_000u64;
        let mut v = vec![FrameRecord { frame: 0, t_present_ns: t, ..Default::default() }];
        for (i, &ms) in intervals_ms.iter().enumerate() {
            t += (ms * 1e6).round() as u64;
            v.push(FrameRecord {
                frame: i as u64 + 1,
                t_present_ns: t,
                cpu_main_ns: Some(4_000_000),
                ..Default::default()
            });
        }
        v
    }

    #[test]
    fn record_round_trip() {
        let r = FrameRecord {
            frame: 7,
            tick: 3,
            t_present_ns: 123_456_789_012,
            cpu_main_ns: Some(4_200_000),
            cpu_jobs_ns: vec![1, 2],
            gpu_pass_ns: vec![3],
            gpu_frame_ns: None,
            meters: vec![9, 8, 7],
            queue_len: vec![0],
            vram_bytes: vec![u64::MAX],
            ram_tagged: vec![],
        };
        let line = r.to_json().to_compact();
        let back = parse_jsonl(&line).unwrap();
        assert_eq!(back, vec![r]);
    }

    #[test]
    fn jsonl_validation() {
        assert!(parse_jsonl("{\"frame\":1}\n").unwrap_err().contains("t_present_ns"));
        assert!(
            parse_jsonl("{\"frame\":1,\"t_present_ns\":5}\n{\"frame\":1,\"t_present_ns\":6}")
                .unwrap_err()
                .contains("line 2")
        );
        assert!(parse_jsonl("{\"frame\":1,\"t_present_ns\":5}\n{\"frame\":2,\"t_present_ns\":4}").is_err());
        assert!(parse_jsonl("{\"frame\":1,\"t_present_ns\":5,\"cpu_main_ns\":5000000000}").is_err());
        assert!(parse_jsonl("{\"frame\":-1,\"t_present_ns\":5}").is_err());
        assert_eq!(parse_jsonl("\n{\"frame\":1,\"t_present_ns\":5,\"extra\":[1]}\n\n").unwrap().len(), 1);
    }

    #[test]
    fn quantiles_hand_computed() {
        // 30 intervals 1..=30 ms. Median nearest rank = x_(15) = 15; CI ranks (10, 21) -> [10, 21].
        let iv: Vec<f64> = (1..=30).map(f64::from).collect();
        let rep = analyze(&[("s".into(), stream(&iv))], &FramesConfig::default()).unwrap();
        let p50 = &rep.present.quantiles[0];
        assert_eq!(p50.value, Some(15.0));
        assert_eq!(p50.ranks, Some((10, 21)));
        assert_eq!(p50.ci, Some((10.0, 21.0)));
        // p90 at n=30: min n is 36 -> insufficient.
        assert_eq!(rep.present.quantiles[1].value, None);
        assert_eq!(rep.present.quantiles[1].n_min, 36);
        assert_eq!(rep.present.quantiles[3].n_min, 3688);
        assert_eq!((rep.present.min, rep.present.max, rep.present.n), (1.0, 30.0, 30));
        // T = 16.667: hitches > 25 ms are 26..=30 (5); stalls > 50 ms: 0.
        assert_eq!(rep.hitches.count, 5);
        assert_eq!(rep.stalls.count, 0);
        let (lo, hi) = rep.hitches.ci;
        assert!(lo > 0.0 && lo < 5.0 / 30.0 && hi > 5.0 / 30.0 && hi < 1.0);
        assert!((rep.stalls.upper - (1.0 - 0.05f64.powf(1.0 / 30.0))).abs() < 1e-12);
        let cpu = rep.cpu_main.as_ref().unwrap();
        assert_eq!(cpu.n, 30);
        assert!(rep.gpu_frame.is_none());
    }

    #[test]
    fn streams_are_not_bridged_and_skip_is_applied() {
        let a = stream(&[10.0, 10.0]);
        let mut b = stream(&[20.0]);
        // Stream b starts much later; a bridged interval would be huge.
        for r in &mut b {
            r.t_present_ns += 10_000_000_000;
        }
        let rep = analyze(&[("a".into(), a.clone()), ("b".into(), b)], &FramesConfig::default()).unwrap();
        assert_eq!(rep.present.n, 3);
        assert_eq!(rep.present.max, 20.0);
        assert_eq!(rep.streams[0].intervals, 2);
        let cfg = FramesConfig { skip_frames: 1, ..Default::default() };
        let rep = analyze(&[("a".into(), a)], &cfg).unwrap();
        assert_eq!(rep.present.n, 1);
        assert!(analyze(&[("a".into(), stream(&[]))], &FramesConfig::default()).is_err());
    }

    #[test]
    fn analyze_rejects_backwards_timestamps_instead_of_underflowing() {
        let mut s = stream(&[10.0, 10.0, 10.0]);
        s[2].t_present_ns = s[1].t_present_ns - 1;
        let e = analyze(&[("bad".into(), s.clone())], &FramesConfig::default()).unwrap_err();
        assert!(e.contains("stream bad") && e.contains("index 2"), "{e}");
        // Also when the bad pair lies in the skipped prefix (the stream is invalid as a whole).
        let cfg = FramesConfig { skip_frames: 3, ..Default::default() };
        assert!(analyze(&[("bad".into(), s)], &cfg).is_err());
    }

    #[test]
    fn labels() {
        assert_eq!(quantile_label(0.5), "p50");
        assert_eq!(quantile_label(0.99), "p99");
        assert_eq!(quantile_label(0.999), "p99.9");
        assert_eq!(quantile_label(0.9999), "p99.99");
    }

    #[test]
    fn json_body_marks_insufficient_n() {
        let iv: Vec<f64> = (1..=30).map(f64::from).collect();
        let rep = analyze(&[("s".into(), stream(&iv))], &FramesConfig::default()).unwrap();
        let body = Json::Obj(report_body_json(&rep));
        let p999 = body.path(&["metrics", "present_ms", "quantiles", "p99.9"]).unwrap();
        assert_eq!(p999.get("status").and_then(Json::as_str), Some("insufficient n"));
        assert!(p999.get("value").unwrap().is_null());
        let p50 = body.path(&["metrics", "present_ms", "quantiles", "p50"]).unwrap();
        assert_eq!(p50.get("value").and_then(Json::as_f64), Some(15.0));
        assert!(report_text("x", &rep).contains("p99.9 insufficient n (need >= 3688)"));
    }

    /// Erratum 14(c): no default destination. The input file does not exist, so reaching the
    /// read would give a different error; `--out none` gets past the check.
    #[test]
    fn cli_requires_out() {
        let a = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        let missing = "/nonexistent/vx-bench-frames-input.jsonl";
        let e = run_cli(&a(&format!("--id t/frames {missing}"))).unwrap_err();
        assert!(e.contains("--out is required"), "{e}");
        let e = run_cli(&a(&format!("--id t/frames --out none {missing}"))).unwrap_err();
        assert!(e.starts_with(missing), "{e}");
    }
}
