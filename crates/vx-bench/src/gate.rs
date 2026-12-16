//! Regression gate: compares a candidate JSONL result set against a baseline and produces a
//! machine-readable verdict (report 07 §6.1 `tools/perf-gate`, §6.3; ADR 0004 §4–5).
//!
//! Records are matched by key = (id, kind, arm, params, LL geometry for icount); when a file
//! holds several records for a key, the **last** one is used.
//!
//! | kind | metric | significant when |
//! |---|---|---|
//! | icount | `per_iter.Ir` | \|cand/base − 1\| > max(floor_ir = 0.5%, history fence) |
//! | icount | `L1_misses` (I1mr + D1mr + D1mw) and `LL_misses` (ILmr + DLmr + DLmw) per iteration | as above with floor_misses (gating only with `gate_misses`) |
//! | wall | median ns/iter | ratio-of-medians bootstrap CI excludes 1 **and** \|ratio − 1\| > max(floor_wall = 3%, fence); *unchanged* only when the whole CI lies within 1 ± threshold, else *inconclusive* (underpowered) |
//! | alloc | allocs, bytes_allocated, reallocs per iteration | any change (exact counters) |
//! | frames | — | not compared (not implemented; frame tails are not judged on this VM) |
//!
//! Wall records are *inconclusive* when either run started at 1-minute load > `max_load`
//! (ADR 0004 §5) or when the CI is too wide to show either a change or its absence, *invalid*
//! when recorded with a reduced protocol (unless `allow_reduced`), and *incomparable* when CPU
//! model, target_cpu or opt-level differ. A record without a load reading (Windows has no
//! `/proc/loadavg`) gets a note, and the load rule is not applied to it. Icount records are
//! incomparable across target_cpu values, and their miss metrics also across iteration counts N
//! (per-iteration misses of kernels with evolving state depend on N; exact Ir does not).
//!
//! The history fence is Q3 + 1.5·IQR (rustc-perf) of the magnitudes of historical relative
//! changes for the same id and kind: consecutive records of the same arm, plus `|ab.ratio − 1|` of
//! A/A records. It is used only with at least `min_history` changes.
//!
//! The verdict is "fail" when a gating comparison is a regression, when no candidate record
//! matches any baseline record (nothing was compared), or when a baseline key has no candidate
//! record (unless `allow_missing`): a benchmark that crashed or was dropped writes no record, and
//! a gate that passed on missing data could never catch that. For the same reason it is "fail"
//! when a gating comparison could not be judged: *invalid* always, *inconclusive* or
//! *incomparable* unless `allow_unjudged`, and in any case when no gating comparison was judged
//! at all (a candidate whose wall records all started on a loaded machine proves nothing).

use crate::json::{self, Json, ObjBuilder};
use crate::stats::{self, BootstrapConfig};
use std::collections::BTreeMap;

/// Gate settings.
#[derive(Clone, Debug, PartialEq)]
pub struct GateConfig {
    /// Minimum relative Ir change that counts (ADR 0004 §4: 0.5%).
    pub floor_ir: f64,
    /// Minimum relative wall-time change that counts (ADR 0004 §4: 3%).
    pub floor_wall: f64,
    /// Minimum relative change of simulated misses.
    pub floor_misses: f64,
    /// Whether miss regressions fail the gate.
    pub gate_misses: bool,
    /// Wall records starting above this 1-minute load are inconclusive.
    pub max_load: f64,
    /// Accept wall records with a reduced protocol.
    pub allow_reduced: bool,
    /// Bootstrap for wall ratio CIs.
    pub bootstrap: BootstrapConfig,
    /// Minimum number of historical changes before a fence is used.
    pub min_history: usize,
    /// Pass even if some baseline keys have no candidate record (e.g. the candidate ran a
    /// filtered subset). A run with no matching record at all fails regardless.
    pub allow_missing: bool,
    /// Pass even if some gating comparisons are inconclusive or incomparable. A run in which no
    /// gating comparison was judged (regression, improvement or unchanged) fails regardless,
    /// and invalid gating comparisons always fail.
    pub allow_unjudged: bool,
}

impl Default for GateConfig {
    fn default() -> Self {
        GateConfig {
            floor_ir: 0.005,
            floor_wall: 0.03,
            floor_misses: 0.02,
            gate_misses: false,
            max_load: 1.5,
            allow_reduced: false,
            bootstrap: BootstrapConfig::default(),
            min_history: 4,
            allow_missing: false,
            allow_unjudged: false,
        }
    }
}

/// Outcome of one comparison.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Worse beyond the threshold (and, for wall, CI excludes 1).
    Regression,
    /// Better beyond the threshold.
    Improvement,
    /// Within the threshold.
    Unchanged,
    /// Cannot decide (e.g. noisy machine state).
    Inconclusive,
    /// Records describe different machines/builds.
    Incomparable,
    /// A record violates the protocol.
    Invalid,
    /// This kind is not compared.
    NotCompared,
}

impl Status {
    /// Lower-case name used in JSON.
    pub fn as_str(self) -> &'static str {
        match self {
            Status::Regression => "regression",
            Status::Improvement => "improvement",
            Status::Unchanged => "unchanged",
            Status::Inconclusive => "inconclusive",
            Status::Incomparable => "incomparable",
            Status::Invalid => "invalid",
            Status::NotCompared => "not-compared",
        }
    }
}

/// One metric comparison.
#[derive(Clone, Debug, PartialEq)]
pub struct Comparison {
    /// Benchmark id.
    pub id: String,
    /// Record kind.
    pub kind: String,
    /// Arm label, if any.
    pub arm: Option<String>,
    /// Metric name.
    pub metric: String,
    /// Baseline value.
    pub base: Option<f64>,
    /// Candidate value.
    pub cand: Option<f64>,
    /// cand / base.
    pub ratio: Option<f64>,
    /// Bootstrap CI of the ratio (wall only).
    pub ci: Option<(f64, f64)>,
    /// Relative threshold applied.
    pub threshold: f64,
    /// History fence, if one was computed.
    pub fence: Option<f64>,
    /// Whether this comparison can fail the gate.
    pub gating: bool,
    /// Outcome.
    pub status: Status,
    /// Explanations.
    pub notes: Vec<String>,
}

/// Result of [`compare`].
#[derive(Clone, Debug, PartialEq)]
pub struct GateReport {
    /// All comparisons, in key order.
    pub comparisons: Vec<Comparison>,
    /// Keys present only in the baseline.
    pub missing_in_candidate: Vec<String>,
    /// Keys present only in the candidate.
    pub new_in_candidate: Vec<String>,
    /// Copy of [`GateConfig::allow_missing`] used by [`GateReport::verdict`].
    pub allow_missing: bool,
    /// Copy of [`GateConfig::allow_unjudged`] used by [`GateReport::verdict`].
    pub allow_unjudged: bool,
}

impl GateReport {
    /// Why the verdict is "fail" (empty when it is "pass"): gating regressions, no comparison at
    /// all, baseline keys without a candidate record (unless `allow_missing`), invalid gating
    /// comparisons, inconclusive or incomparable gating comparisons (unless `allow_unjudged`),
    /// or no judged gating comparison at all.
    pub fn failure_reasons(&self) -> Vec<String> {
        let mut reasons = Vec::new();
        let gating = |st: Status| self.comparisons.iter().filter(|c| c.gating && c.status == st).count();
        let regressions = gating(Status::Regression);
        if regressions > 0 {
            reasons.push(format!("{regressions} gating regression(s)"));
        }
        if self.comparisons.is_empty() {
            reasons.push("no candidate record matches a baseline record: nothing was compared".to_string());
        }
        let invalid = gating(Status::Invalid);
        if invalid > 0 {
            reasons.push(format!(
                "{invalid} gating comparison(s) are invalid (a protocol violation or missing data; see notes)"
            ));
        }
        let unjudged = gating(Status::Inconclusive) + gating(Status::Incomparable);
        if unjudged > 0 && !self.allow_unjudged {
            reasons.push(format!(
                "{unjudged} gating comparison(s) are inconclusive or incomparable (see notes; --allow-unjudged to accept)"
            ));
        }
        let judged = regressions + gating(Status::Improvement) + gating(Status::Unchanged);
        if judged == 0 && !self.comparisons.is_empty() {
            reasons.push("no gating comparison was judged: the candidate proves nothing".to_string());
        }
        if !self.missing_in_candidate.is_empty() && !self.allow_missing {
            reasons.push(format!(
                "{} baseline key(s) have no candidate record (see missing_in_candidate; --allow-missing to accept)",
                self.missing_in_candidate.len()
            ));
        }
        reasons
    }

    /// "fail" if [`GateReport::failure_reasons`] is non-empty, else "pass".
    pub fn verdict(&self) -> &'static str {
        if self.failure_reasons().is_empty() { "pass" } else { "fail" }
    }
}

/// Parses JSONL text into records (blank lines ignored; every record must have
/// `"schema": "vx-bench/1"`).
pub fn parse_records(text: &str) -> Result<Vec<Json>, String> {
    let mut v = Vec::new();
    for (i, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let j = json::parse(line).map_err(|e| format!("line {}: {e}", i + 1))?;
        if j.get("schema").and_then(Json::as_str) != Some(crate::runner::SCHEMA) {
            return Err(format!("line {}: not a {} record", i + 1, crate::runner::SCHEMA));
        }
        v.push(j);
    }
    Ok(v)
}

fn s<'a>(j: &'a Json, path: &[&str]) -> Option<&'a str> {
    j.path(path).and_then(Json::as_str)
}

fn f(j: &Json, path: &[&str]) -> Option<f64> {
    j.path(path).and_then(Json::as_f64)
}

/// Matching key of a record.
pub fn record_key(r: &Json) -> String {
    let params = r.get("params").map_or_else(|| "null".to_string(), Json::to_compact);
    let ll = s(r, &["harness", "cache", "LL"]).unwrap_or("");
    format!(
        "{} | {} | {} | {} | {}",
        s(r, &["id"]).unwrap_or("?"),
        s(r, &["kind"]).unwrap_or("?"),
        s(r, &["arm"]).unwrap_or("-"),
        params,
        ll
    )
}

/// Last record per key, in key order.
pub fn latest_by_key(records: &[Json]) -> BTreeMap<String, Json> {
    let mut m = BTreeMap::new();
    for r in records {
        m.insert(record_key(r), r.clone());
    }
    m
}

/// Per-invocation per-iteration samples of a wall record (`raw.samples_ns / raw.iters_per_sample`).
pub fn wall_groups(r: &Json) -> Option<Vec<Vec<f64>>> {
    let k = r.path(&["raw", "iters_per_sample"]).and_then(Json::as_u64)? as f64;
    if k <= 0.0 {
        return None;
    }
    r.path(&["raw", "samples_ns"])?
        .as_array()?
        .iter()
        .map(|inv| {
            inv.as_array().map(|a| a.iter().filter_map(Json::as_u64).map(|ns| ns as f64 / k).collect())
        })
        .collect()
}

fn icount_metric(r: &Json, metric: &str) -> Option<f64> {
    let g = |e: &str| f(r, &["per_iter", e]);
    match metric {
        "Ir" => g("Ir"),
        "L1_misses" => Some(g("I1mr")? + g("D1mr")? + g("D1mw")?),
        "LL_misses" => Some(g("ILmr")? + g("DLmr")? + g("DLmw")?),
        _ => None,
    }
}

fn metric_value(r: &Json, metric: &str) -> Option<f64> {
    match s(r, &["kind"])? {
        "icount" => icount_metric(r, metric),
        "wall" => f(r, &["summary", "median"]),
        "alloc" => f(r, &["per_iter", metric]),
        _ => None,
    }
}

/// Magnitudes of historical relative changes for (id, kind, metric).
pub fn history_changes(history: &[Json], id: &str, kind: &str, metric: &str) -> Vec<f64> {
    let mut series: BTreeMap<String, Vec<f64>> = BTreeMap::new();
    let mut changes = Vec::new();
    for r in history {
        if s(r, &["id"]) != Some(id) || s(r, &["kind"]) != Some(kind) {
            continue;
        }
        if let Some(v) = metric_value(r, metric) {
            series.entry(record_key(r)).or_default().push(v);
        }
        if (metric == "Ir" || kind == "wall")
            && let Some(ratio) = f(r, &["ab", "ratio"])
        {
            changes.push((ratio - 1.0).abs());
        }
    }
    for vals in series.values() {
        for w in vals.windows(2) {
            if w[0] != 0.0 {
                changes.push((w[1] / w[0] - 1.0).abs());
            }
        }
    }
    changes
}

fn rel_status(rel: f64, thr: f64) -> Status {
    if rel > thr {
        Status::Regression
    } else if rel < -thr {
        Status::Improvement
    } else {
        Status::Unchanged
    }
}

struct Ctx<'a> {
    cfg: &'a GateConfig,
    history: &'a [Json],
}

impl Ctx<'_> {
    fn threshold(
        &self,
        floor: f64,
        id: &str,
        kind: &str,
        metric: &str,
    ) -> (f64, Option<f64>, Option<String>) {
        let ch = history_changes(self.history, id, kind, metric);
        if ch.len() >= self.cfg.min_history {
            let fence = stats::iqr_fence(&ch);
            (floor.max(fence), Some(fence), None)
        } else if self.history.is_empty() {
            (floor, None, None)
        } else {
            (
                floor,
                None,
                Some(format!("history has {} changes (< {}); floor only", ch.len(), self.cfg.min_history)),
            )
        }
    }
}

fn base_comparison(r: &Json, metric: &str, gating: bool) -> Comparison {
    Comparison {
        id: s(r, &["id"]).unwrap_or("?").to_string(),
        kind: s(r, &["kind"]).unwrap_or("?").to_string(),
        arm: s(r, &["arm"]).map(str::to_string),
        metric: metric.to_string(),
        base: None,
        cand: None,
        ratio: None,
        ci: None,
        threshold: 0.0,
        fence: None,
        gating,
        status: Status::NotCompared,
        notes: Vec::new(),
    }
}

fn compare_icount(ctx: &Ctx, b: &Json, c: &Json, out: &mut Vec<Comparison>) {
    let tb = s(b, &["toolchain", "target_cpu"]);
    let tc = s(c, &["toolchain", "target_cpu"]);
    for (metric, floor, gating) in [
        ("Ir", ctx.cfg.floor_ir, true),
        ("L1_misses", ctx.cfg.floor_misses, ctx.cfg.gate_misses),
        ("LL_misses", ctx.cfg.floor_misses, ctx.cfg.gate_misses),
    ] {
        let mut cmp = base_comparison(c, metric, gating);
        cmp.base = icount_metric(b, metric);
        cmp.cand = icount_metric(c, metric);
        if tb != tc {
            cmp.status = Status::Incomparable;
            cmp.notes.push(format!("target_cpu differs: {tb:?} vs {tc:?}"));
            out.push(cmp);
            continue;
        }
        // Per-iteration misses are measured over the iteration window N..2N, so for kernels whose
        // state evolves across iterations they depend on N (A/A calibration 0002: 2.1% for the
        // pointer chase at N = 16 vs 32). Exact Ir does not depend on N.
        let (nb, nc) = (f(b, &["harness", "iters"]), f(c, &["harness", "iters"]));
        if metric != "Ir" && nb != nc {
            cmp.status = Status::Incomparable;
            let show = |n: Option<f64>| n.map_or_else(|| "missing".to_string(), |v| v.to_string());
            cmp.notes.push(format!(
                "iteration count N differs ({} vs {}); pin --icount-iters to compare misses",
                show(nb),
                show(nc)
            ));
            out.push(cmp);
            continue;
        }
        let (mut thr, fence, note) = ctx.threshold(floor, &cmp.id, "icount", metric);
        cmp.fence = fence;
        cmp.notes.extend(note);
        // Non-linear runs (N→2N vs 2N→3N differ) carry their own uncertainty; widen by it.
        for (r, who) in [(b, "baseline"), (c, "candidate")] {
            if r.path(&["harness", "ir_exact"]).and_then(Json::as_bool) == Some(false) {
                let (lo, hi) = (f(r, &["summary", "min"]), f(r, &["summary", "max"]));
                if let (Some(lo), Some(hi)) = (lo, hi)
                    && lo > 0.0
                {
                    thr = thr.max(hi / lo - 1.0);
                }
                cmp.notes.push(format!("{who} Ir not exact across N/2N/3N; threshold widened"));
            }
        }
        cmp.threshold = thr;
        match (cmp.base, cmp.cand) {
            (Some(x), Some(y)) if x > 0.0 => {
                cmp.ratio = Some(y / x);
                cmp.status = rel_status(y / x - 1.0, thr);
            }
            (Some(x), Some(y)) if x == 0.0 && y == 0.0 => {
                cmp.ratio = None;
                cmp.status = Status::Unchanged;
            }
            (Some(_), Some(y)) => {
                cmp.status = if y > 0.0 { Status::Regression } else { Status::Unchanged };
                cmp.notes.push("baseline value is zero".into());
            }
            _ => {
                cmp.status = Status::Invalid;
                cmp.notes.push("metric missing in a record".into());
            }
        }
        out.push(cmp);
    }
}

fn compare_wall(ctx: &Ctx, b: &Json, c: &Json, out: &mut Vec<Comparison>) {
    let mut cmp = base_comparison(c, "median_ns_per_iter", true);
    cmp.base = f(b, &["summary", "median"]);
    cmp.cand = f(c, &["summary", "median"]);
    let (thr, fence, note) = ctx.threshold(ctx.cfg.floor_wall, &cmp.id, "wall", "median");
    cmp.threshold = thr;
    cmp.fence = fence;
    cmp.notes.extend(note);
    for (path, what) in [
        (&["machine", "cpu"][..], "CPU model"),
        (&["toolchain", "target_cpu"][..], "target_cpu"),
        (&["toolchain", "opt_level"][..], "opt-level"),
    ] {
        if s(b, path) != s(c, path) {
            cmp.status = Status::Incomparable;
            cmp.notes.push(format!("{what} differs"));
        }
    }
    if cmp.status == Status::Incomparable {
        out.push(cmp);
        return;
    }
    for (r, who) in [(b, "baseline"), (c, "candidate")] {
        if s(r, &["harness", "protocol"]) == Some("reduced") && !ctx.cfg.allow_reduced {
            cmp.status = Status::Invalid;
            cmp.notes.push(format!("{who} used a reduced protocol"));
        }
    }
    if cmp.status == Status::Invalid {
        out.push(cmp);
        return;
    }
    let (Some(gb), Some(gc)) = (wall_groups(b), wall_groups(c)) else {
        cmp.status = Status::Invalid;
        cmp.notes.push("raw samples missing".into());
        out.push(cmp);
        return;
    };
    let Some(r) = stats::ratio_of_medians(&gb, &gc, &ctx.cfg.bootstrap) else {
        cmp.status = Status::Invalid;
        cmp.notes.push("empty sample set".into());
        out.push(cmp);
        return;
    };
    cmp.ratio = Some(r.ratio);
    cmp.ci = Some((r.lo, r.hi));
    // A change needs the CI to exclude 1 and the point estimate to exceed the threshold (ADR 0004
    // §5). "Unchanged" needs the whole CI inside [1 - thr, 1 + thr]: a CI that includes 1 but
    // reaches past the threshold has shown neither a change nor its absence (review finding: such
    // underpowered comparisons used to count as judged and let the gate pass).
    let mut status = if r.lo > 1.0 && r.ratio - 1.0 > thr {
        Status::Regression
    } else if r.hi < 1.0 && 1.0 - r.ratio > thr {
        Status::Improvement
    } else if r.lo >= 1.0 - thr && r.hi <= 1.0 + thr {
        Status::Unchanged
    } else {
        cmp.notes.push(format!(
            "underpowered: CI [{:.4}, {:.4}] reaches beyond 1 ± {thr}; neither a change nor its absence is shown",
            r.lo, r.hi
        ));
        Status::Inconclusive
    };
    if r.excludes_one() && status == Status::Unchanged {
        cmp.notes.push("CI excludes 1 but the change is below the threshold".into());
    }
    for (rec, who) in [(b, "baseline"), (c, "candidate")] {
        match rec
            .path(&["env", "load_start"])
            .and_then(Json::as_array)
            .and_then(|a| a.first())
            .and_then(Json::as_f64)
        {
            Some(l) if l > ctx.cfg.max_load => {
                cmp.notes.push(format!("{who} started at 1-minute load {l:.2} > {}", ctx.cfg.max_load));
                status = Status::Inconclusive;
            }
            Some(_) => {}
            // No load in the record (e.g. written on Windows, which has no /proc/loadavg): the
            // load rule cannot be applied. Say so rather than silently treating it as idle.
            None => cmp.notes.push(format!("{who} load unknown; load rule not applied")),
        }
    }
    cmp.status = status;
    out.push(cmp);
}

fn compare_alloc(b: &Json, c: &Json, out: &mut Vec<Comparison>) {
    for metric in ["allocs", "bytes_allocated", "reallocs"] {
        let mut cmp = base_comparison(c, metric, true);
        cmp.base = f(b, &["per_iter", metric]);
        cmp.cand = f(c, &["per_iter", metric]);
        cmp.status = match (cmp.base, cmp.cand) {
            (Some(x), Some(y)) => {
                if x > 0.0 {
                    cmp.ratio = Some(y / x);
                }
                if y > x {
                    Status::Regression
                } else if y < x {
                    Status::Improvement
                } else {
                    Status::Unchanged
                }
            }
            _ => {
                cmp.notes.push("metric missing in a record".into());
                Status::Invalid
            }
        };
        out.push(cmp);
    }
}

/// Compares candidate records against baseline records.
pub fn compare(base: &[Json], cand: &[Json], history: &[Json], cfg: &GateConfig) -> GateReport {
    let bm = latest_by_key(base);
    let cm = latest_by_key(cand);
    let ctx = Ctx { cfg, history };
    let mut comparisons = Vec::new();
    let mut missing = Vec::new();
    for (k, b) in &bm {
        let Some(c) = cm.get(k) else {
            missing.push(k.clone());
            continue;
        };
        match s(c, &["kind"]) {
            Some("icount") => compare_icount(&ctx, b, c, &mut comparisons),
            Some("wall") => compare_wall(&ctx, b, c, &mut comparisons),
            Some("alloc") => compare_alloc(b, c, &mut comparisons),
            _ => {
                let mut cmp = base_comparison(c, "-", false);
                cmp.notes.push("comparison of this kind is not implemented".into());
                comparisons.push(cmp);
            }
        }
    }
    let new_in_candidate = cm.keys().filter(|k| !bm.contains_key(*k)).cloned().collect();
    GateReport {
        comparisons,
        missing_in_candidate: missing,
        new_in_candidate,
        allow_missing: cfg.allow_missing,
        allow_unjudged: cfg.allow_unjudged,
    }
}

fn opt(v: Option<f64>) -> Json {
    v.map_or(Json::Null, Json::f64)
}

/// The machine-readable verdict.
pub fn report_json(rep: &GateReport, cfg: &GateConfig) -> Json {
    let count = |st: Status| Json::u64(rep.comparisons.iter().filter(|c| c.status == st).count() as u64);
    ObjBuilder::new()
        .put("schema", Json::str("vx-bench-gate/1"))
        .put("verdict", Json::str(rep.verdict()))
        .put("failure_reasons", Json::Arr(rep.failure_reasons().into_iter().map(Json::str).collect()))
        .put(
            "counts",
            ObjBuilder::new()
                .put("regression", count(Status::Regression))
                .put("improvement", count(Status::Improvement))
                .put("unchanged", count(Status::Unchanged))
                .put("inconclusive", count(Status::Inconclusive))
                .put("incomparable", count(Status::Incomparable))
                .put("invalid", count(Status::Invalid))
                .put("not_compared", count(Status::NotCompared))
                .build(),
        )
        .put(
            "config",
            ObjBuilder::new()
                .put("floor_ir", Json::f64(cfg.floor_ir))
                .put("floor_wall", Json::f64(cfg.floor_wall))
                .put("floor_misses", Json::f64(cfg.floor_misses))
                .put("gate_misses", Json::Bool(cfg.gate_misses))
                .put("max_load", Json::f64(cfg.max_load))
                .put("allow_reduced", Json::Bool(cfg.allow_reduced))
                .put("bootstrap_resamples", Json::u64(u64::from(cfg.bootstrap.resamples)))
                .put("bootstrap_seed", Json::u64(cfg.bootstrap.seed))
                .put("min_history", Json::u64(cfg.min_history as u64))
                .put("allow_missing", Json::Bool(cfg.allow_missing))
                .put("allow_unjudged", Json::Bool(cfg.allow_unjudged))
                .build(),
        )
        .put(
            "comparisons",
            Json::Arr(
                rep.comparisons
                    .iter()
                    .map(|c| {
                        ObjBuilder::new()
                            .put("id", Json::str(&c.id))
                            .put("kind", Json::str(&c.kind))
                            .put("arm", Json::opt_str(c.arm.as_deref()))
                            .put("metric", Json::str(&c.metric))
                            .put("status", Json::str(c.status.as_str()))
                            .put("gating", Json::Bool(c.gating))
                            .put("base", opt(c.base))
                            .put("cand", opt(c.cand))
                            .put("ratio", opt(c.ratio))
                            .put("ci95", c.ci.map_or(Json::Null, |(a, b)| Json::f64_array(&[a, b])))
                            .put("threshold", Json::f64(c.threshold))
                            .put("fence", opt(c.fence))
                            .put("notes", Json::Arr(c.notes.iter().map(Json::str).collect()))
                            .build()
                    })
                    .collect(),
            ),
        )
        .put("missing_in_candidate", Json::Arr(rep.missing_in_candidate.iter().map(Json::str).collect()))
        .put("new_in_candidate", Json::Arr(rep.new_in_candidate.iter().map(Json::str).collect()))
        .build()
}

/// Usage of the `vx-bench-gate` binary.
pub const GATE_USAGE: &str = "\
vx-bench-gate: compare two vx-bench/1 JSONL result sets

USAGE: vx-bench-gate --baseline FILE... --candidate FILE... [OPTIONS]

  --baseline FILE      baseline records (repeatable)
  --candidate FILE     candidate records (repeatable)
  --history FILE       A/A or unchanged-code history for noise fences (repeatable)
  --floor-ir X         relative Ir floor (default 0.005)
  --floor-wall X       relative wall floor (default 0.03)
  --floor-misses X     relative simulated-miss floor (default 0.02)
  --gate-misses        miss regressions fail the gate (default: reported only)
  --max-load X         wall records starting above this 1-min load are inconclusive (default 1.5)
  --allow-reduced      accept wall records with a reduced protocol
  --allow-missing      pass even if some baseline records have no candidate record
  --allow-unjudged     pass even if some gating comparisons are inconclusive or incomparable
                       (at least one gating comparison must still be judged)
  --pretty             pretty-print the JSON verdict

Prints one JSON object (schema vx-bench-gate/1). Exit status: 0 pass, 1 fail (a gating
regression; no record compared at all; a baseline record without a candidate record unless
--allow-missing; an invalid gating comparison; an inconclusive or incomparable gating
comparison unless --allow-unjudged; no gating comparison judged; see failure_reasons),
2 usage or input error.
";

/// Parsed CLI of `vx-bench-gate`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct GateArgs {
    /// Baseline files.
    pub baseline: Vec<String>,
    /// Candidate files.
    pub candidate: Vec<String>,
    /// History files.
    pub history: Vec<String>,
    /// Settings.
    pub cfg: GateConfig,
    /// Pretty output.
    pub pretty: bool,
    /// `--help`.
    pub help: bool,
}

/// Parses `vx-bench-gate` arguments.
pub fn parse_gate_args(args: &[String]) -> Result<GateArgs, String> {
    let mut g = GateArgs::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut val = || it.next().cloned().ok_or_else(|| format!("{a} needs a value"));
        // Thresholds must be finite and >= 0: NaN would make every comparison "unchanged" (all
        // comparisons with NaN are false), so the gate could never fail.
        let fnum = |v: String| match v.parse::<f64>() {
            Ok(x) if x.is_finite() && x >= 0.0 => Ok(x),
            _ => Err(format!("{a}: expected a finite number >= 0, got {v:?}")),
        };
        match a.as_str() {
            "--baseline" => g.baseline.push(val()?),
            "--candidate" => g.candidate.push(val()?),
            "--history" => g.history.push(val()?),
            "--floor-ir" => g.cfg.floor_ir = fnum(val()?)?,
            "--floor-wall" => g.cfg.floor_wall = fnum(val()?)?,
            "--floor-misses" => g.cfg.floor_misses = fnum(val()?)?,
            "--max-load" => g.cfg.max_load = fnum(val()?)?,
            "--gate-misses" => g.cfg.gate_misses = true,
            "--allow-reduced" => g.cfg.allow_reduced = true,
            "--allow-missing" => g.cfg.allow_missing = true,
            "--allow-unjudged" => g.cfg.allow_unjudged = true,
            "--pretty" => g.pretty = true,
            "--help" | "-h" => g.help = true,
            other => return Err(format!("unknown argument {other:?} (see --help)")),
        }
    }
    if !g.help && (g.baseline.is_empty() || g.candidate.is_empty()) {
        return Err("--baseline and --candidate are required".into());
    }
    Ok(g)
}

/// Reads and concatenates record files.
pub fn read_records(files: &[String]) -> Result<Vec<Json>, String> {
    let mut v = Vec::new();
    for f in files {
        let text = std::fs::read_to_string(f).map_err(|e| format!("{f}: {e}"))?;
        v.extend(parse_records(&text).map_err(|e| format!("{f}: {e}"))?);
    }
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icount_rec(id: &str, ir: f64, target_cpu: &str) -> Json {
        json::parse(&format!(
            r#"{{"schema":"vx-bench/1","id":"{id}","kind":"icount","arm":null,
            "toolchain":{{"target_cpu":"{target_cpu}"}},"params":{{}},
            "harness":{{"cache":{{"LL":"33554432,16,64"}},"ir_exact":true}},
            "summary":{{"min":{ir},"max":{ir}}},
            "per_iter":{{"Ir":{ir},"I1mr":0.0,"ILmr":0.0,"D1mr":1.0,"D1mw":0.0,"DLmr":0.5,"DLmw":0.0}}}}"#
        ))
        .unwrap()
    }

    fn wall_rec(id: &str, base_ns: u64, load: f64, protocol: &str) -> Json {
        // 5 invocations x 30 samples, k = 10, constant-ish samples around base_ns*10.
        let inv: Vec<String> = (0..5)
            .map(|i| {
                let v: Vec<String> =
                    (0..30).map(|j| (base_ns * 10 + (i * 7 + j * 3) % 5).to_string()).collect();
                format!("[{}]", v.join(","))
            })
            .collect();
        json::parse(&format!(
            r#"{{"schema":"vx-bench/1","id":"{id}","kind":"wall","arm":null,"machine":{{"cpu":"X"}},
            "toolchain":{{"target_cpu":"x86-64-v3","opt_level":"3"}},"env":{{"load_start":[{load},0.1,0.1]}},
            "params":{{"n":1}},"harness":{{"protocol":"{protocol}"}},"summary":{{"median":{base_ns}.0}},
            "raw":{{"iters_per_sample":10,"samples_ns":[{}]}}}}"#,
            inv.join(",")
        ))
        .unwrap()
    }

    #[test]
    fn icount_regression_floor_and_incomparable() {
        let cfg = GateConfig::default();
        let b = vec![icount_rec("k", 1000.0, "x86-64-v3")];
        let same = compare(&b, &[icount_rec("k", 1004.0, "x86-64-v3")], &[], &cfg);
        assert_eq!(same.comparisons[0].status, Status::Unchanged);
        assert_eq!(same.verdict(), "pass");
        let worse = compare(&b, &[icount_rec("k", 1006.0, "x86-64-v3")], &[], &cfg);
        assert_eq!(worse.comparisons[0].status, Status::Regression);
        assert_eq!(worse.verdict(), "fail");
        let better = compare(&b, &[icount_rec("k", 900.0, "x86-64-v3")], &[], &cfg);
        assert_eq!(better.comparisons[0].status, Status::Improvement);
        let other = compare(&b, &[icount_rec("k", 900.0, "native")], &[], &cfg);
        assert_eq!(other.comparisons[0].status, Status::Incomparable);
        assert_eq!(other.verdict(), "fail", "an incomparable gating comparison is not a pass");
        let missing = compare(&b, &[icount_rec("other", 1.0, "x86-64-v3")], &[], &cfg);
        assert_eq!(missing.missing_in_candidate.len(), 1);
        assert_eq!(missing.new_in_candidate.len(), 1);
        assert_eq!(missing.verdict(), "fail", "nothing compared");
        // Misses are reported but not gating by default.
        assert!(!worse.comparisons[1].gating && worse.comparisons[0].gating);
    }

    #[test]
    fn icount_misses_are_incomparable_across_iteration_counts() {
        let with_n = |ir: f64, n: u64| {
            let text = icount_rec("k", ir, "x86-64-v3").to_compact();
            json::parse(&text.replacen("\"ir_exact\":true", &format!("\"ir_exact\":true,\"iters\":{n}"), 1))
                .unwrap()
        };
        let cfg = GateConfig { gate_misses: true, ..GateConfig::default() };
        let rep = compare(&[with_n(1000.0, 16)], &[with_n(1000.0, 32)], &[], &cfg);
        let st: Vec<(&str, Status)> = rep.comparisons.iter().map(|c| (c.metric.as_str(), c.status)).collect();
        assert_eq!(
            st,
            [
                ("Ir", Status::Unchanged),
                ("L1_misses", Status::Incomparable),
                ("LL_misses", Status::Incomparable)
            ]
        );
        assert!(
            rep.comparisons[1].notes[0].contains("iteration count N differs (16 vs 32)"),
            "{:?}",
            rep.comparisons[1].notes
        );
        // With --gate-misses the incomparable misses are gating, so the gate fails unless
        // --allow-unjudged (Ir was judged, so that is enough to pass)...
        assert_eq!(rep.verdict(), "fail");
        let cfg_u = GateConfig { allow_unjudged: true, ..cfg.clone() };
        let rep_u = compare(&[with_n(1000.0, 16)], &[with_n(1000.0, 32)], &[], &cfg_u);
        assert_eq!(rep_u.verdict(), "pass", "{:?}", rep_u.failure_reasons());
        // ...and without it they are informational and do not affect the verdict.
        let rep_i = compare(&[with_n(1000.0, 16)], &[with_n(1000.0, 32)], &[], &GateConfig::default());
        assert!(rep_i.comparisons[1..].iter().all(|c| !c.gating && c.status == Status::Incomparable));
        assert_eq!(rep_i.verdict(), "pass", "{:?}", rep_i.failure_reasons());
        // Same N: misses are compared.
        let same = compare(&[with_n(1000.0, 32)], &[with_n(1000.0, 32)], &[], &cfg);
        assert!(same.comparisons.iter().all(|c| c.status == Status::Unchanged));
        assert_eq!(same.verdict(), "pass");
    }

    #[test]
    fn unjudged_gating_comparisons_fail_the_gate() {
        let cfg = GateConfig::default();
        let cfg_u = GateConfig { allow_unjudged: true, ..cfg.clone() };
        let has = |rep: &GateReport, what: &str| rep.failure_reasons().iter().any(|r| r.contains(what));
        // Review finding: a candidate whose wall records all started on a loaded machine used to
        // pass, although every comparison was inconclusive (here it even hides a +10% change).
        let b = vec![wall_rec("w", 1000, 0.2, "full"), wall_rec("v", 1000, 0.2, "full")];
        let loaded = vec![wall_rec("w", 1100, 2.5, "full"), wall_rec("v", 1000, 2.5, "full")];
        for c in [&cfg, &cfg_u] {
            let rep = compare(&b, &loaded, &[], c);
            assert!(rep.comparisons.iter().all(|x| x.gating && x.status == Status::Inconclusive));
            assert_eq!(rep.verdict(), "fail", "allow_unjudged={}", c.allow_unjudged);
            assert!(has(&rep, "no gating comparison was judged"));
            assert_eq!(has(&rep, "inconclusive or incomparable"), !c.allow_unjudged);
        }
        // Partly judged: one inconclusive comparison fails unless allow_unjudged.
        let mixed = vec![wall_rec("w", 1000, 0.2, "full"), wall_rec("v", 1000, 2.5, "full")];
        let rep = compare(&b, &mixed, &[], &cfg);
        assert_eq!(rep.verdict(), "fail");
        assert!(has(&rep, "1 gating comparison(s) are inconclusive or incomparable"));
        assert!(!has(&rep, "no gating comparison was judged"));
        let rep = compare(&b, &mixed, &[], &cfg_u);
        assert_eq!(rep.verdict(), "pass", "{:?}", rep.failure_reasons());
        // allow_unjudged never hides a regression among the judged comparisons.
        let worse = vec![wall_rec("w", 1100, 0.2, "full"), wall_rec("v", 1000, 2.5, "full")];
        let rep = compare(&b, &worse, &[], &cfg_u);
        assert_eq!(rep.verdict(), "fail");
        assert!(has(&rep, "1 gating regression(s)"));
        // Invalid gating comparisons fail even with allow_unjudged; allow_reduced accepts the
        // reduced protocol explicitly.
        let reduced = vec![wall_rec("w", 1000, 0.2, "reduced"), wall_rec("v", 1000, 0.2, "full")];
        let rep = compare(&b, &reduced, &[], &cfg_u);
        assert_eq!(rep.comparisons[1].status, Status::Invalid);
        assert_eq!(rep.verdict(), "fail");
        assert!(has(&rep, "1 gating comparison(s) are invalid"));
        let rep = compare(&b, &reduced, &[], &GateConfig { allow_reduced: true, ..cfg.clone() });
        assert_eq!(rep.verdict(), "pass", "{:?}", rep.failure_reasons());
        // Only non-gating comparisons (a kind that is not compared): nothing was judged.
        let frames = json::parse(r#"{"schema":"vx-bench/1","id":"f","kind":"frames","arm":null}"#).unwrap();
        let rep = compare(std::slice::from_ref(&frames), std::slice::from_ref(&frames), &[], &cfg_u);
        assert_eq!(rep.comparisons[0].status, Status::NotCompared);
        assert_eq!(rep.verdict(), "fail");
        assert!(has(&rep, "no gating comparison was judged"));
        // The report carries the flag and the reasons.
        let j = report_json(&compare(&b, &mixed, &[], &cfg_u), &cfg_u);
        assert_eq!(j.path(&["config", "allow_unjudged"]).and_then(Json::as_bool), Some(true));
        assert_eq!(j.get("verdict").and_then(Json::as_str), Some("pass"));
        let a: Vec<String> = ["--baseline", "a", "--candidate", "b", "--allow-unjudged"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(parse_gate_args(&a).unwrap().cfg.allow_unjudged);
    }

    #[test]
    fn history_fence_raises_threshold() {
        let cfg = GateConfig::default();
        // History: consecutive Ir values with 1%, 2%, 1%, 2% changes -> fence = Q3 + 1.5 IQR.
        let hist: Vec<Json> = [1000.0, 1010.0, 1030.2, 1040.502, 1061.31204]
            .iter()
            .map(|&v| icount_rec("k", v, "x86-64-v3"))
            .collect();
        let ch = history_changes(&hist, "k", "icount", "Ir");
        assert_eq!(ch.len(), 4);
        let fence = stats::iqr_fence(&ch);
        assert!(fence > 0.02 && fence < 0.04, "{fence}");
        let rep = compare(
            &[icount_rec("k", 1000.0, "x86-64-v3")],
            &[icount_rec("k", 1025.0, "x86-64-v3")],
            &hist,
            &cfg,
        );
        assert_eq!(rep.comparisons[0].status, Status::Unchanged);
        assert_eq!(rep.comparisons[0].fence, Some(fence));
    }

    #[test]
    fn wall_rules() {
        let cfg = GateConfig::default();
        let b = vec![wall_rec("w", 1000, 0.2, "full")];
        let r = compare(&b, &[wall_rec("w", 1100, 0.2, "full")], &[], &cfg);
        assert_eq!(r.comparisons[0].status, Status::Regression, "{:?}", r.comparisons[0]);
        let r = compare(&b, &[wall_rec("w", 1010, 0.2, "full")], &[], &cfg);
        assert_eq!(r.comparisons[0].status, Status::Unchanged);
        let r = compare(&b, &[wall_rec("w", 1100, 2.5, "full")], &[], &cfg);
        assert_eq!(r.comparisons[0].status, Status::Inconclusive);
        let r = compare(&b, &[wall_rec("w", 1100, 0.2, "reduced")], &[], &cfg);
        assert_eq!(r.comparisons[0].status, Status::Invalid);
        let r = compare(
            &b,
            &[wall_rec("w", 1100, 0.2, "reduced")],
            &[],
            &GateConfig { allow_reduced: true, ..cfg.clone() },
        );
        assert_eq!(r.comparisons[0].status, Status::Regression);
        let r = compare(&b, &[wall_rec("w", 800, 0.2, "full")], &[], &cfg);
        assert_eq!(r.comparisons[0].status, Status::Improvement);
        let j = report_json(&r, &cfg);
        assert_eq!(j.get("verdict").and_then(Json::as_str), Some("pass"));
        assert!(json::parse(&j.to_compact()).is_ok());
    }

    /// A wall record whose 5 invocations have medians spread by `spread` (relative) around
    /// `base_ns`, so the bootstrap CI of a ratio is wide.
    fn wall_rec_spread(id: &str, base_ns: u64, spread: f64, load: Option<f64>) -> Json {
        let inv: Vec<String> = (0..5)
            .map(|i| {
                let m = base_ns as f64 * 10.0 * (1.0 + spread * (i as f64 - 2.0) / 2.0);
                let v: Vec<String> = (0..30).map(|j| (m as u64 + (j * 3) % 5).to_string()).collect();
                format!("[{}]", v.join(","))
            })
            .collect();
        let load = load.map_or("null".to_string(), |l| format!("[{l},0.1,0.1]"));
        json::parse(&format!(
            r#"{{"schema":"vx-bench/1","id":"{id}","kind":"wall","arm":null,"machine":{{"cpu":"X"}},
            "toolchain":{{"target_cpu":"x86-64-v3","opt_level":"3"}},"env":{{"load_start":{load}}},
            "params":{{"n":1}},"harness":{{"protocol":"full"}},"summary":{{"median":{base_ns}.0}},
            "raw":{{"iters_per_sample":10,"samples_ns":[{}]}}}}"#,
            inv.join(",")
        ))
        .unwrap()
    }

    #[test]
    fn wall_unchanged_needs_the_ci_inside_the_threshold() {
        // Review finding: a CI that includes 1 but reaches far past the 3% threshold was judged
        // "unchanged", so an underpowered comparison let the gate pass.
        let cfg = GateConfig::default();
        let b = vec![wall_rec_spread("w", 1000, 0.4, Some(0.2))];
        let rep = compare(&b, &[wall_rec_spread("w", 1050, 0.4, Some(0.2))], &[], &cfg);
        let c = &rep.comparisons[0];
        let (lo, hi) = c.ci.unwrap();
        assert!(lo < 1.0 && hi > 1.03, "the CI must include 1 and reach past the threshold: {:?}", c.ci);
        assert_eq!(c.status, Status::Inconclusive, "{c:?}");
        assert!(c.notes.iter().any(|n| n.contains("underpowered")), "{:?}", c.notes);
        assert_eq!(rep.verdict(), "fail");
        // With a threshold wide enough to contain the CI, the same pair is judged unchanged.
        let wide = GateConfig { floor_wall: hi - 1.0 + 0.01, ..cfg.clone() };
        let rep = compare(&b, &[wall_rec_spread("w", 1050, 0.4, Some(0.2))], &[], &wide);
        assert_eq!(rep.comparisons[0].status, Status::Unchanged, "{:?}", rep.comparisons[0]);
        assert_eq!(rep.verdict(), "pass");
        // A tight CI inside the threshold is unchanged at the default floor.
        let tight =
            compare(&[wall_rec("w", 1000, 0.2, "full")], &[wall_rec("w", 1010, 0.2, "full")], &[], &cfg);
        let (lo, hi) = tight.comparisons[0].ci.unwrap();
        assert!(lo >= 0.97 && hi <= 1.03, "{:?}", tight.comparisons[0].ci);
        assert_eq!(tight.comparisons[0].status, Status::Unchanged);
    }

    #[test]
    fn wall_records_without_load_get_a_note() {
        // Windows has no /proc/loadavg, so load_start is null there: the load rule cannot apply.
        let cfg = GateConfig { max_load: 0.0, ..GateConfig::default() };
        let rec = wall_rec_spread("w", 1000, 0.0, None);
        let rep = compare(std::slice::from_ref(&rec), std::slice::from_ref(&rec), &[], &cfg);
        let c = &rep.comparisons[0];
        assert_eq!(c.status, Status::Unchanged, "{c:?}");
        assert!(c.notes.iter().any(|n| n == "baseline load unknown; load rule not applied"), "{:?}", c.notes);
        assert!(
            c.notes.iter().any(|n| n == "candidate load unknown; load rule not applied"),
            "{:?}",
            c.notes
        );
    }

    #[test]
    fn alloc_record_missing_a_counter_is_invalid_with_a_note() {
        let rec = |reallocs: &str| {
            json::parse(&format!(
                r#"{{"schema":"vx-bench/1","id":"a","kind":"alloc","arm":null,"params":{{}},
                "per_iter":{{"allocs":2.0,"bytes_allocated":64.0{reallocs}}}}}"#
            ))
            .unwrap()
        };
        let rep = compare(&[rec(r#","reallocs":0.0"#)], &[rec("")], &[], &GateConfig::default());
        let c = rep.comparisons.iter().find(|c| c.metric == "reallocs").unwrap();
        assert_eq!(c.status, Status::Invalid);
        assert_eq!(c.notes, ["metric missing in a record"]);
        assert_eq!(rep.verdict(), "fail");
    }

    #[test]
    fn latest_record_wins_and_parse_rejects_foreign_lines() {
        let a = icount_rec("k", 1.0, "x");
        let b = icount_rec("k", 2.0, "x");
        let m = latest_by_key(&[a, b]);
        assert_eq!(m.len(), 1);
        assert_eq!(m.values().next().unwrap().path(&["per_iter", "Ir"]).and_then(Json::as_f64), Some(2.0));
        assert!(parse_records("{\"schema\":\"other\"}").is_err());
        assert!(parse_records("\n\n").unwrap().is_empty());
    }

    #[test]
    fn gate_args() {
        let a: Vec<String> = ["--baseline", "a", "--candidate", "b", "--floor-ir", "0.01", "--gate-misses"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let g = parse_gate_args(&a).unwrap();
        assert_eq!(g.cfg.floor_ir, 0.01);
        assert!(g.cfg.gate_misses);
        assert!(parse_gate_args(&["--baseline".to_string(), "a".to_string()]).is_err());
        assert!(parse_gate_args(&["--bogus".to_string()]).is_err());
        // Non-finite or negative thresholds are rejected (NaN would make the gate unfailable).
        for (flag, bad) in [
            ("--floor-ir", "NaN"),
            ("--floor-ir", "-0.01"),
            ("--floor-wall", "inf"),
            ("--floor-misses", "nan"),
            ("--max-load", "NaN"),
        ] {
            let a: Vec<String> =
                ["--baseline", "a", "--candidate", "b", flag, bad].iter().map(|s| s.to_string()).collect();
            assert!(parse_gate_args(&a).is_err(), "{flag} {bad}");
        }
        let a: Vec<String> = ["--baseline", "a", "--candidate", "b", "--allow-missing"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert!(parse_gate_args(&a).unwrap().cfg.allow_missing);
    }

    #[test]
    fn nan_threshold_would_have_hidden_a_regression() {
        // Why the argument check matters: with a NaN floor a +50% Ir change is "unchanged".
        let cfg = GateConfig { floor_ir: f64::NAN, ..GateConfig::default() };
        let b = vec![icount_rec("k", 1000.0, "x86-64-v3")];
        let rep = compare(&b, &[icount_rec("k", 1500.0, "x86-64-v3")], &[], &cfg);
        assert_eq!(rep.comparisons[0].status, Status::Unchanged);
    }

    #[test]
    fn missing_or_unmatched_candidate_records_fail_the_gate() {
        let cfg = GateConfig::default();
        let b = vec![icount_rec("k", 1000.0, "x86-64-v3"), icount_rec("j", 1000.0, "x86-64-v3")];
        // Empty candidate: nothing compared -> fail, even with allow_missing.
        for allow_missing in [false, true] {
            let rep = compare(&b, &[], &[], &GateConfig { allow_missing, ..cfg.clone() });
            assert!(rep.comparisons.is_empty());
            assert_eq!(rep.verdict(), "fail", "allow_missing={allow_missing}");
            assert!(rep.failure_reasons().iter().any(|r| r.contains("nothing was compared")));
        }
        // Candidate with only unrelated records: also nothing compared.
        let rep = compare(&b, &[icount_rec("other", 1000.0, "x86-64-v3")], &[], &cfg);
        assert_eq!(rep.verdict(), "fail");
        // One of two baseline keys missing (e.g. the benchmark crashed and wrote no record).
        let rep = compare(&b, &[icount_rec("k", 1000.0, "x86-64-v3")], &[], &cfg);
        assert_eq!(rep.comparisons[0].status, Status::Unchanged);
        assert_eq!(rep.missing_in_candidate.len(), 1);
        assert_eq!(rep.verdict(), "fail");
        let j = report_json(&rep, &cfg);
        let reasons = j.get("failure_reasons").and_then(Json::as_array).unwrap();
        assert!(reasons[0].as_str().unwrap().contains("1 baseline key(s) have no candidate record"));
        // ... accepted with allow_missing.
        let cfg_m = GateConfig { allow_missing: true, ..cfg.clone() };
        let rep = compare(&b, &[icount_rec("k", 1000.0, "x86-64-v3")], &[], &cfg_m);
        assert_eq!(rep.verdict(), "pass");
        assert!(rep.failure_reasons().is_empty());
        let j = report_json(&rep, &cfg_m);
        assert_eq!(j.get("failure_reasons").and_then(Json::as_array).map(<[Json]>::len), Some(0));
        // Complete candidate: pass.
        let rep = compare(&b, &b, &[], &cfg);
        assert_eq!(rep.verdict(), "pass");
    }
}
