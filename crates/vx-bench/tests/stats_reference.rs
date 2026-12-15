//! Optional independent cross-check: runs `tests/ref/stats_ref.py` (Python standard library only:
//! exact integer/rational arithmetic and 50-digit `decimal`, no scipy) and compares every value
//! with `vx_bench::stats`. Skipped (with a message) when `python3` is not installed. The same
//! values are also hard-coded in the unit tests of `src/stats.rs`, so coverage does not depend on
//! Python being present.

use std::process::Command;
use vx_bench::json::{self, Json};
use vx_bench::stats;

fn close(a: f64, b: f64, tol: f64) -> bool {
    (a - b).abs() <= tol * b.abs().max(1e-300)
}

fn reference() -> Option<Json> {
    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/ref/stats_ref.py");
    let out = match Command::new("python3").arg("-I").arg(script).output() {
        Ok(o) => o,
        Err(e) => {
            eprintln!("SKIPPED: python3 not available ({e})");
            return None;
        }
    };
    assert!(out.status.success(), "stats_ref.py failed: {}", String::from_utf8_lossy(&out.stderr));
    Some(json::parse(String::from_utf8(out.stdout).unwrap().trim()).expect("reference JSON"))
}

fn u(j: &Json, k: &str) -> u64 {
    j.get(k).and_then(Json::as_u64).unwrap_or_else(|| panic!("missing {k}"))
}

fn ratio(j: &Json, num: &str, den: &str) -> f64 {
    u(j, num) as f64 / u(j, den) as f64
}

fn list<'a>(r: &'a Json, k: &str) -> &'a [Json] {
    let v = r.get(k).and_then(Json::as_array).unwrap_or_else(|| panic!("missing {k}"));
    assert!(!v.is_empty(), "{k} is empty");
    v
}

#[test]
fn statistics_match_the_independent_python_reference() {
    let Some(r) = reference() else { return };
    let mut checked = 0;
    for c in list(&r, "order_stat_ci") {
        let (n, q) = (u(c, "n"), ratio(c, "q_num", "q_den"));
        let want =
            c.get("ranks").and_then(Json::as_array).map(|a| (a[0].as_u64().unwrap(), a[1].as_u64().unwrap()));
        assert_eq!(stats::order_stat_ci(n, q, 0.95), want, "order_stat_ci n={n} q={q}");
        checked += 1;
    }
    for c in list(&r, "clopper_pearson") {
        let (x, n) = (u(c, "x"), u(c, "n"));
        let ci = c.get("ci").and_then(Json::as_array).unwrap();
        let (lo, hi) = (ci[0].as_f64().unwrap(), ci[1].as_f64().unwrap());
        let (a, b) = stats::clopper_pearson(x, n, 0.95);
        assert!(close(a, lo, 1e-9) || (lo == 0.0 && a == 0.0), "CP x={x} n={n}: lower {a} vs {lo}");
        assert!(close(b, hi, 1e-9), "CP x={x} n={n}: upper {b} vs {hi}");
        checked += 1;
    }
    for c in list(&r, "cp_upper") {
        let (x, n) = (u(c, "x"), u(c, "n"));
        let want = c.get("upper").and_then(Json::as_f64).unwrap();
        let got = stats::clopper_pearson_upper(x, n, 0.95);
        assert!(close(got, want, 1e-9), "one-sided x={x} n={n}: {got} vs {want}");
        checked += 1;
    }
    for c in list(&r, "binom_cdf") {
        let (k, n, p) = (u(c, "k"), u(c, "n"), ratio(c, "p_num", "p_den"));
        let want = c.get("cdf").and_then(Json::as_f64).unwrap();
        let got = stats::binom_cdf(k, n, p);
        assert!(close(got, want, 1e-11), "binom_cdf k={k} n={n} p={p}: {got} vs {want}");
        checked += 1;
    }
    for c in list(&r, "min_n") {
        let q = ratio(c, "q_num", "q_den");
        assert_eq!(stats::min_n_for_quantile(q, 0.95), u(c, "n"), "min_n q={q}");
        checked += 1;
    }
    eprintln!("checked {checked} values against tests/ref/stats_ref.py");
    assert_eq!(checked, 11 + 10 + 4 + 6 + 4);
}
