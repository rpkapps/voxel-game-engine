//! Statistics for benchmark results (report 07 §6.3).
//!
//! - Robust summaries: median, MAD (unscaled), min, max, type-7 and nearest-rank quantiles.
//! - Hierarchical percentile bootstrap over process invocations and samples within invocations,
//!   with a fixed-seed [`SplitMix64`] so that every interval is bit-reproducible.
//! - Ratio-of-medians bootstrap CI for A/B comparisons.
//! - Distribution-free order-statistic confidence intervals for quantiles (exact binomial).
//! - Clopper–Pearson binomial intervals for rare-event (hitch) rates.
//! - The rustc-perf style IQR fence Q3 + 1.5·IQR used for noise-calibrated gates (report 07 N6).
//!
//! All functions are deterministic: no hashing, no threads, no wall clock; floating-point
//! operations happen in a fixed order.

use crate::rng::SplitMix64;

/// Default bootstrap seed: the ASCII bytes of "vx-bench" as a big-endian u64.
pub const DEFAULT_SEED: u64 = 0x7678_2d62_656e_6368;

/// Default number of bootstrap resamples (report 07 §6.3).
pub const DEFAULT_RESAMPLES: u32 = 2000;

/// Returns a sorted copy (ascending, IEEE total order, so NaN sorts last).
pub fn sorted(xs: &[f64]) -> Vec<f64> {
    let mut v = xs.to_vec();
    v.sort_by(f64::total_cmp);
    v
}

/// Type-7 (linear interpolation, the R/numpy default) quantile of an ascending slice.
/// Returns NaN for an empty slice. `q` is clamped to `[0, 1]`.
pub fn quantile_sorted(sorted: &[f64], q: f64) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return f64::NAN;
    }
    let q = q.clamp(0.0, 1.0);
    let h = (n - 1) as f64 * q;
    let lo = h.floor() as usize;
    let hi = (lo + 1).min(n - 1);
    let frac = h - lo as f64;
    sorted[lo] + frac * (sorted[hi] - sorted[lo])
}

/// Nearest-rank (type 1) quantile of an ascending slice: the observed value `x_(⌈n·q⌉)` (1-based),
/// with `q = 0` giving the minimum. Used for frame-time percentiles so that a reported p99 is a
/// frame that actually happened. Returns NaN for an empty slice.
pub fn nearest_rank_sorted(sorted: &[f64], q: f64) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return f64::NAN;
    }
    let q = q.clamp(0.0, 1.0);
    let rank = ((n as f64) * q).ceil() as usize; // 1-based
    sorted[rank.clamp(1, n) - 1]
}

/// Median of an ascending slice (mean of the two middle values for even length); NaN if empty.
pub fn median_sorted(sorted: &[f64]) -> f64 {
    let n = sorted.len();
    if n == 0 {
        return f64::NAN;
    }
    if n % 2 == 1 { sorted[n / 2] } else { 0.5 * (sorted[n / 2 - 1] + sorted[n / 2]) }
}

/// Median of an unsorted slice; NaN if empty.
pub fn median(xs: &[f64]) -> f64 {
    median_sorted(&sorted(xs))
}

/// Median absolute deviation from the median, **unscaled** (multiply by 1.4826 for a
/// normal-consistent estimate of the standard deviation). NaN if empty.
pub fn mad(xs: &[f64]) -> f64 {
    let m = median(xs);
    let dev: Vec<f64> = xs.iter().map(|x| (x - m).abs()).collect();
    median(&dev)
}

/// `(min, max)`; `(NaN, NaN)` if empty.
pub fn min_max(xs: &[f64]) -> (f64, f64) {
    if xs.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    let mut lo = f64::INFINITY;
    let mut hi = f64::NEG_INFINITY;
    for &x in xs {
        lo = lo.min(x);
        hi = hi.max(x);
    }
    (lo, hi)
}

/// Settings of the percentile bootstrap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BootstrapConfig {
    /// Number of resamples B.
    pub resamples: u32,
    /// Seed of the SplitMix64 stream.
    pub seed: u64,
    /// Two-sided confidence level, e.g. 0.95.
    pub confidence: f64,
}

impl Default for BootstrapConfig {
    fn default() -> Self {
        Self { resamples: DEFAULT_RESAMPLES, seed: DEFAULT_SEED, confidence: 0.95 }
    }
}

/// Median of the per-group medians: the point estimate for wall-time results, where a group is
/// one process invocation. Empty groups are ignored; NaN if there is no non-empty group.
pub fn median_of_medians(groups: &[Vec<f64>]) -> f64 {
    let meds: Vec<f64> = groups.iter().filter(|g| !g.is_empty()).map(|g| median(g)).collect();
    median(&meds)
}

/// One hierarchical resample: draw `P` groups with replacement, then within each drawn group draw
/// its `n_i` samples with replacement; return the median of the resampled group medians.
fn hierarchical_replicate(
    groups: &[&[f64]],
    rng: &mut SplitMix64,
    meds: &mut Vec<f64>,
    scratch: &mut Vec<f64>,
) -> f64 {
    meds.clear();
    for _ in 0..groups.len() {
        let g = groups[rng.index(groups.len())];
        scratch.clear();
        for _ in 0..g.len() {
            scratch.push(g[rng.index(g.len())]);
        }
        scratch.sort_by(f64::total_cmp);
        meds.push(median_sorted(scratch));
    }
    meds.sort_by(f64::total_cmp);
    median_sorted(meds)
}

fn non_empty(groups: &[Vec<f64>]) -> Vec<&[f64]> {
    groups.iter().filter(|g| !g.is_empty()).map(Vec::as_slice).collect()
}

/// The `B` bootstrap replicates of the median-of-medians statistic, in generation order.
/// Empty if there is no non-empty group.
pub fn hierarchical_replicates(groups: &[Vec<f64>], cfg: &BootstrapConfig) -> Vec<f64> {
    let gs = non_empty(groups);
    if gs.is_empty() {
        return Vec::new();
    }
    let mut rng = SplitMix64::new(cfg.seed);
    let mut meds = Vec::with_capacity(gs.len());
    let mut scratch = Vec::new();
    (0..cfg.resamples).map(|_| hierarchical_replicate(&gs, &mut rng, &mut meds, &mut scratch)).collect()
}

/// Percentile interval `[q(α/2), q(1−α/2)]` (type-7 quantiles) of bootstrap replicates.
pub fn percentile_interval(replicates: &[f64], confidence: f64) -> (f64, f64) {
    let s = sorted(replicates);
    let a = (1.0 - confidence) / 2.0;
    (quantile_sorted(&s, a), quantile_sorted(&s, 1.0 - a))
}

/// Hierarchical percentile-bootstrap CI of the median of per-group medians.
/// `None` if there is no non-empty group.
pub fn hierarchical_ci(groups: &[Vec<f64>], cfg: &BootstrapConfig) -> Option<(f64, f64)> {
    let reps = hierarchical_replicates(groups, cfg);
    if reps.is_empty() { None } else { Some(percentile_interval(&reps, cfg.confidence)) }
}

/// Ratio of medians `median(b) / median(a)` with its bootstrap CI.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RatioEstimate {
    /// Point estimate: median-of-medians of `b` divided by that of `a`.
    pub ratio: f64,
    /// Lower end of the percentile CI.
    pub lo: f64,
    /// Upper end of the percentile CI.
    pub hi: f64,
}

impl RatioEstimate {
    /// `true` when the CI does not contain 1.
    pub fn excludes_one(&self) -> bool {
        self.lo > 1.0 || self.hi < 1.0
    }
}

/// Hierarchical bootstrap CI of `median_of_medians(b) / median_of_medians(a)`.
///
/// Each replicate resamples `a` and `b` **independently** (unpaired), which is conservative when
/// interleaved invocations share machine state. The RNG stream is consumed in a fixed order
/// (a, then b, per replicate). `None` if either side has no data.
pub fn ratio_of_medians(a: &[Vec<f64>], b: &[Vec<f64>], cfg: &BootstrapConfig) -> Option<RatioEstimate> {
    let ga = non_empty(a);
    let gb = non_empty(b);
    if ga.is_empty() || gb.is_empty() {
        return None;
    }
    let ratio = median_of_medians(b) / median_of_medians(a);
    let mut rng = SplitMix64::new(cfg.seed);
    let mut meds = Vec::new();
    let mut scratch = Vec::new();
    let reps: Vec<f64> = (0..cfg.resamples)
        .map(|_| {
            let ma = hierarchical_replicate(&ga, &mut rng, &mut meds, &mut scratch);
            let mb = hierarchical_replicate(&gb, &mut rng, &mut meds, &mut scratch);
            mb / ma
        })
        .collect();
    let (lo, hi) = percentile_interval(&reps, cfg.confidence);
    Some(RatioEstimate { ratio, lo, hi })
}

/// Robust summary of grouped samples (groups = process invocations).
#[derive(Clone, Debug, PartialEq)]
pub struct Summary {
    /// Total number of samples over all groups.
    pub n: usize,
    /// Number of non-empty groups.
    pub groups: usize,
    /// Median of per-group medians.
    pub median: f64,
    /// Hierarchical bootstrap CI of `median`.
    pub ci: Option<(f64, f64)>,
    /// Unscaled MAD of all samples pooled.
    pub mad: f64,
    /// Minimum over all samples.
    pub min: f64,
    /// Maximum over all samples.
    pub max: f64,
    /// Median of each group, in group order.
    pub group_medians: Vec<f64>,
}

/// Computes [`Summary`] for grouped samples.
pub fn summarize(groups: &[Vec<f64>], cfg: &BootstrapConfig) -> Summary {
    let pooled: Vec<f64> = groups.iter().flatten().copied().collect();
    let (min, max) = min_max(&pooled);
    Summary {
        n: pooled.len(),
        groups: groups.iter().filter(|g| !g.is_empty()).count(),
        median: median_of_medians(groups),
        ci: hierarchical_ci(groups, cfg),
        mad: mad(&pooled),
        min,
        max,
        group_medians: groups.iter().filter(|g| !g.is_empty()).map(|g| median(g)).collect(),
    }
}

/// Q3 + 1.5·IQR of `xs` (type-7 quartiles): the upper outlier fence used by rustc-perf to decide
/// significance against a history of changes. NaN if empty.
pub fn iqr_fence(xs: &[f64]) -> f64 {
    let s = sorted(xs);
    let q1 = quantile_sorted(&s, 0.25);
    let q3 = quantile_sorted(&s, 0.75);
    q3 + 1.5 * (q3 - q1)
}

// ---------------------------------------------------------------------------------------------
// Special functions: ln Γ, regularized incomplete beta, binomial CDF.
// ---------------------------------------------------------------------------------------------

/// Natural log of the gamma function for `x > 0` (Lanczos approximation, g = 7, 9 terms; relative
/// error of Γ about 1e-15). Returns NaN for `x <= 0` or NaN input.
pub fn ln_gamma(x: f64) -> f64 {
    const G: f64 = 7.0;
    const C: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if x.is_nan() || x <= 0.0 {
        return f64::NAN;
    }
    if x < 0.5 {
        // Reflection: Γ(x)Γ(1−x) = π / sin(πx); for 0 < x < 0.5 everything is positive.
        let pi = std::f64::consts::PI;
        return (pi / (pi * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = C[0];
    let t = x + G + 0.5;
    for (i, &c) in C.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

/// Continued fraction for the incomplete beta (modified Lentz; Numerical Recipes `betacf`).
fn beta_cf(a: f64, b: f64, x: f64) -> f64 {
    const MAX_ITER: usize = 1_000_000;
    const EPS: f64 = 1e-16;
    const FPMIN: f64 = 1e-300;
    let qab = a + b;
    let qap = a + 1.0;
    let qam = a - 1.0;
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < FPMIN {
        d = FPMIN;
    }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..=MAX_ITER {
        let m = m as f64;
        let m2 = 2.0 * m;
        let aa = m * (b - m) * x / ((qam + m2) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < FPMIN {
            d = FPMIN;
        }
        c = 1.0 + aa / c;
        if c.abs() < FPMIN {
            c = FPMIN;
        }
        d = 1.0 / d;
        h *= d * c;
        let aa = -(a + m) * (qab + m) * x / ((a + m2) * (qap + m2));
        d = 1.0 + aa * d;
        if d.abs() < FPMIN {
            d = FPMIN;
        }
        c = 1.0 + aa / c;
        if c.abs() < FPMIN {
            c = FPMIN;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() <= EPS {
            break;
        }
    }
    h
}

/// Regularized incomplete beta function `I_x(a, b)` for `a, b > 0`, `x` in `[0, 1]`.
/// This is the CDF of a Beta(a, b) variable at `x`.
pub fn reg_inc_beta(a: f64, b: f64, x: f64) -> f64 {
    if x.is_nan() || a <= 0.0 || b <= 0.0 {
        return f64::NAN;
    }
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let ln_front = ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.ln() + b * (-x).ln_1p();
    let front = ln_front.exp();
    if x < (a + 1.0) / (a + b + 2.0) {
        front * beta_cf(a, b, x) / a
    } else {
        1.0 - front * beta_cf(b, a, 1.0 - x) / b
    }
}

/// Binomial CDF `P(B ≤ k)` for `B ~ Binomial(n, p)`.
///
/// Uses `P(B ≤ k) = I_{1−p}(n − k, k + 1)`, with exact closed forms for `k = 0`
/// (`(1−p)^n`) and `k = n − 1` (`1 − p^n`), which decide whether an order-statistic interval
/// exists at all.
pub fn binom_cdf(k: u64, n: u64, p: f64) -> f64 {
    if k >= n {
        return 1.0;
    }
    if p <= 0.0 {
        return 1.0;
    }
    if p >= 1.0 {
        return 0.0;
    }
    let nf = n as f64;
    if k == 0 {
        return (nf * (-p).ln_1p()).exp();
    }
    if k == n - 1 {
        return -(nf * p.ln()).exp_m1();
    }
    reg_inc_beta((n - k) as f64, (k + 1) as f64, 1.0 - p)
}

/// Distribution-free confidence interval for the `q`-quantile of a continuous distribution from
/// `n` i.i.d. samples, as 1-based ranks `(l, u)` into the ascending sample:
/// `P(X_(l) ≤ ξ_q ≤ X_(u)) ≥ confidence`.
///
/// Equal-tailed construction on `B ~ Binomial(n, q)`: `l` is the largest rank with
/// `P(B ≤ l − 1) ≤ α/2`, `u` the smallest rank with `P(B ≤ u − 1) ≥ 1 − α/2`. Returns `None`
/// ("insufficient n") when either rank would fall outside `1..=n`, i.e. when the sample cannot
/// bound the quantile from both sides.
pub fn order_stat_ci(n: u64, q: f64, confidence: f64) -> Option<(u64, u64)> {
    if n == 0 || !(q > 0.0 && q < 1.0) || !(confidence > 0.0 && confidence < 1.0) {
        return None;
    }
    let half = (1.0 - confidence) / 2.0;
    let cdf = |k: u64| binom_cdf(k, n, q);
    if cdf(0) > half {
        return None;
    }
    // Largest k in [0, n] with cdf(k) <= half (cdf is non-decreasing; cdf(n) = 1 > half).
    let (mut lo, mut hi) = (0u64, n);
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if cdf(mid) <= half {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    let l = lo + 1;
    let upper_target = 1.0 - half;
    if cdf(n - 1) < upper_target {
        return None;
    }
    // Smallest k in [0, n-1] with cdf(k) >= 1 - half.
    let (mut lo2, mut hi2) = (0u64, n - 1);
    if cdf(0) >= upper_target {
        hi2 = 0;
    } else {
        while hi2 - lo2 > 1 {
            let mid = lo2 + (hi2 - lo2) / 2;
            if cdf(mid) >= upper_target {
                hi2 = mid;
            } else {
                lo2 = mid;
            }
        }
    }
    let u = hi2 + 1;
    Some((l, u))
}

/// Smallest `n` for which [`order_stat_ci`] returns an interval for quantile `q`.
///
/// Both conditions are monotone in `n`: `(1 − q)^n ≤ α/2` (the lower rank exists) and
/// `q^n ≤ α/2` (the upper rank exists). Returns `u64::MAX` for degenerate inputs.
pub fn min_n_for_quantile(q: f64, confidence: f64) -> u64 {
    if !(q > 0.0 && q < 1.0) || !(confidence > 0.0 && confidence < 1.0) {
        return u64::MAX;
    }
    let half = (1.0 - confidence) / 2.0;
    let est = (half.ln() / (1.0 - q).ln()).max(half.ln() / q.ln());
    let mut n = (est.floor() as u64).saturating_sub(2).max(1);
    while order_stat_ci(n, q, confidence).is_none() {
        n += 1;
    }
    n
}

/// Solves `f(p) = target` for a non-decreasing `f` on `[0, 1]` by bisection to full f64
/// resolution (deterministic: fixed iteration rule).
fn bisect_increasing(f: impl Fn(f64) -> f64, target: f64) -> f64 {
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    for _ in 0..2000 {
        let mid = 0.5 * (lo + hi);
        if mid <= lo || mid >= hi {
            break;
        }
        if f(mid) < target {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// Two-sided Clopper–Pearson ("exact") interval for a binomial proportion with `x` successes
/// in `n` trials. `(0, 1)` if `n == 0`.
///
/// Lower bound solves `P(B ≥ x | p) = α/2` (`I_p(x, n−x+1) = α/2`), 0 when `x = 0`; upper bound
/// solves `P(B ≤ x | p) = α/2` (`I_p(x+1, n−x) = 1 − α/2`), 1 when `x = n`.
pub fn clopper_pearson(x: u64, n: u64, confidence: f64) -> (f64, f64) {
    if n == 0 {
        return (0.0, 1.0);
    }
    let x = x.min(n);
    let half = (1.0 - confidence) / 2.0;
    let lo =
        if x == 0 { 0.0 } else { bisect_increasing(|p| reg_inc_beta(x as f64, (n - x + 1) as f64, p), half) };
    let hi = if x == n {
        1.0
    } else {
        bisect_increasing(|p| reg_inc_beta((x + 1) as f64, (n - x) as f64, p), 1.0 - half)
    };
    (lo, hi)
}

/// One-sided Clopper–Pearson upper bound at level `confidence`: solves `P(B ≤ x | p) = 1 −
/// confidence`. For `x = 0` this is `1 − (1 − confidence)^(1/n)` (≈ 3/n at 95%, the rule of
/// three). 1 if `x ≥ n` or `n == 0`.
pub fn clopper_pearson_upper(x: u64, n: u64, confidence: f64) -> f64 {
    if n == 0 || x >= n {
        return 1.0;
    }
    bisect_increasing(|p| reg_inc_beta((x + 1) as f64, (n - x) as f64, p), confidence)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64, tol: f64) -> bool {
        (a - b).abs() <= tol * b.abs().max(1e-300)
    }

    #[test]
    fn median_mad_minmax_hand_values() {
        assert_eq!(median(&[3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median(&[4.0, 1.0, 3.0, 2.0]), 2.5);
        assert!(median(&[]).is_nan());
        // |x - 3| for [1,2,3,4,100] = [2,1,0,1,97] -> median 1.
        assert_eq!(mad(&[1.0, 2.0, 3.0, 4.0, 100.0]), 1.0);
        // [1,1,2,2,4,6,9]: median 2; deviations [1,1,0,0,2,4,7] -> median 1.
        assert_eq!(mad(&[1.0, 1.0, 2.0, 2.0, 4.0, 6.0, 9.0]), 1.0);
        assert_eq!(min_max(&[3.0, -1.0, 7.5]), (-1.0, 7.5));
    }

    #[test]
    fn quantile_type7_hand_values() {
        let s = [1.0, 2.0, 3.0, 4.0];
        // h = 3q: q=0.25 -> h=0.75 -> 1 + 0.75*(2-1) = 1.75
        assert_eq!(quantile_sorted(&s, 0.25), 1.75);
        assert_eq!(quantile_sorted(&s, 0.5), 2.5);
        assert_eq!(quantile_sorted(&s, 0.75), 3.25);
        assert_eq!(quantile_sorted(&s, 0.0), 1.0);
        assert_eq!(quantile_sorted(&s, 1.0), 4.0);
        assert_eq!(quantile_sorted(&[5.0], 0.3), 5.0);
    }

    #[test]
    fn nearest_rank_hand_values() {
        let s: Vec<f64> = (1..=100).map(f64::from).collect();
        assert_eq!(nearest_rank_sorted(&s, 0.99), 99.0);
        assert_eq!(nearest_rank_sorted(&s, 0.995), 100.0);
        assert_eq!(nearest_rank_sorted(&s, 0.5), 50.0);
        assert_eq!(nearest_rank_sorted(&s, 0.0), 1.0);
        assert_eq!(nearest_rank_sorted(&s, 1.0), 100.0);
    }

    #[test]
    fn iqr_fence_hand_value() {
        // [1..8]: type-7 Q1 = 1 + 7*0.25 = 2.75, Q3 = 1 + 7*0.75 = 6.25, IQR = 3.5.
        let xs: Vec<f64> = (1..=8).map(f64::from).collect();
        assert_eq!(iqr_fence(&xs), 6.25 + 1.5 * 3.5);
    }

    #[test]
    fn median_of_medians_hand_value() {
        let g = vec![vec![1.0, 2.0, 3.0], vec![10.0, 20.0], vec![5.0], vec![]];
        // medians 2, 15, 5 -> 5
        assert_eq!(median_of_medians(&g), 5.0);
    }

    #[test]
    fn bootstrap_is_reproducible_and_seed_sensitive() {
        let groups: Vec<Vec<f64>> =
            (0..5).map(|i| (0..30).map(|j| 100.0 + f64::from((i * 31 + j * 17) % 13)).collect()).collect();
        let cfg = BootstrapConfig::default();
        let a = hierarchical_replicates(&groups, &cfg);
        let b = hierarchical_replicates(&groups, &cfg);
        assert_eq!(a.len(), 2000);
        assert!(a.iter().zip(&b).all(|(x, y)| x.to_bits() == y.to_bits()));
        let c = hierarchical_replicates(&groups, &BootstrapConfig { seed: 1, ..cfg });
        assert!(a.iter().zip(&c).any(|(x, y)| x != y));
        let s1 = summarize(&groups, &cfg);
        let s2 = summarize(&groups, &cfg);
        assert_eq!(s1, s2);
        let (lo, hi) = s1.ci.unwrap();
        assert!(lo <= s1.median && s1.median <= hi);
    }

    #[test]
    fn bootstrap_hand_computed_two_constant_groups() {
        // Groups are constant, so within-group resampling is irrelevant and the replicate is the
        // median of two group medians drawn with replacement from {1, 3}:
        // (1,1) -> 1 w.p. 1/4, (3,3) -> 3 w.p. 1/4, mixed -> 2 w.p. 1/2.
        let groups = vec![vec![1.0; 3], vec![3.0; 3]];
        let reps = hierarchical_replicates(&groups, &BootstrapConfig::default());
        let ones = reps.iter().filter(|&&x| x == 1.0).count() as f64;
        let twos = reps.iter().filter(|&&x| x == 2.0).count() as f64;
        let threes = reps.iter().filter(|&&x| x == 3.0).count() as f64;
        assert_eq!(ones + twos + threes, 2000.0);
        // Binomial sd for p=0.5, n=2000 is ~22; for p=0.25 ~19. Allow 5 sd.
        assert!((twos - 1000.0).abs() < 112.0, "{twos}");
        assert!((ones - 500.0).abs() < 97.0, "{ones}");
        let (lo, hi) = percentile_interval(&reps, 0.95);
        assert_eq!((lo, hi), (1.0, 3.0));
    }

    #[test]
    fn bootstrap_resamples_within_groups_hand_computed() {
        // One group [1, 2, 3]: group-level resampling always draws it, so all variation comes
        // from resampling *within* the group. The replicate is the median of 3 draws with
        // replacement: P(1) = P(at least two 1s) = 3·(1/3)²·(2/3) + (1/3)³ = 7/27, P(3) = 7/27,
        // P(2) = 13/27. Without within-group resampling every replicate would be 2.
        let reps = hierarchical_replicates(&[vec![1.0, 2.0, 3.0]], &BootstrapConfig::default());
        let count = |v: f64| reps.iter().filter(|&&x| x == v).count() as f64;
        let (ones, twos, threes) = (count(1.0), count(2.0), count(3.0));
        assert_eq!(ones + twos + threes, 2000.0);
        // Expected 518.5 / 963.0 / 518.5; binomial sd ~19.6 / ~22.3. Allow 5 sd.
        assert!((ones - 2000.0 * 7.0 / 27.0).abs() < 98.0, "{ones}");
        assert!((threes - 2000.0 * 7.0 / 27.0).abs() < 98.0, "{threes}");
        assert!((twos - 2000.0 * 13.0 / 27.0).abs() < 112.0, "{twos}");
        assert_eq!(percentile_interval(&reps, 0.95), (1.0, 3.0));
    }

    #[test]
    fn bootstrap_constant_data_gives_degenerate_ci() {
        let groups = vec![vec![7.0; 30]; 5];
        let s = summarize(&groups, &BootstrapConfig::default());
        assert_eq!(s.ci, Some((7.0, 7.0)));
        assert_eq!((s.median, s.mad, s.min, s.max, s.n, s.groups), (7.0, 0.0, 7.0, 7.0, 150, 5));
    }

    #[test]
    fn ratio_of_medians_hand_values() {
        let a = vec![vec![10.0; 30]; 5];
        let b = vec![vec![12.0; 30]; 5];
        let r = ratio_of_medians(&a, &b, &BootstrapConfig::default()).unwrap();
        assert_eq!((r.ratio, r.lo, r.hi), (1.2, 1.2, 1.2));
        assert!(r.excludes_one());
        // A/A with the same data: ratio exactly 1, CI contains 1.
        let groups: Vec<Vec<f64>> =
            (0..5).map(|i| (0..30).map(|j| 50.0 + f64::from((i * 7 + j * 3) % 11)).collect()).collect();
        let r = ratio_of_medians(&groups, &groups, &BootstrapConfig::default()).unwrap();
        assert_eq!(r.ratio, 1.0);
        assert!(r.lo <= 1.0 && r.hi >= 1.0 && !r.excludes_one());
        assert!(ratio_of_medians(&[], &groups, &BootstrapConfig::default()).is_none());
    }

    #[test]
    fn ln_gamma_known_values() {
        // Γ(n) = (n-1)! exactly for integers.
        let mut fact = 1.0f64;
        for n in 1..=25u32 {
            if n > 1 {
                fact *= f64::from(n - 1);
            }
            assert!(close(ln_gamma(f64::from(n)), fact.ln(), 1e-13) || fact.ln().abs() < 1e-14, "n={n}");
        }
        assert!((ln_gamma(1.0)).abs() < 1e-14);
        assert!((ln_gamma(2.0)).abs() < 1e-14);
        // Γ(1/2) = √π.
        assert!(close(ln_gamma(0.5), 0.5 * std::f64::consts::PI.ln(), 1e-14));
        // Γ(0.1) = 9.513507698668731836... (reflection branch).
        assert!(close(ln_gamma(0.1), 9.513_507_698_668_732_f64.ln(), 1e-13));
        // Stirling with 3 correction terms is accurate to ~1e-17 relative at x = 1e6.
        let x = 1e6f64;
        let stirling = (x - 0.5) * x.ln() - x + 0.5 * (2.0 * std::f64::consts::PI).ln() + 1.0 / (12.0 * x)
            - 1.0 / (360.0 * x.powi(3));
        assert!(close(ln_gamma(x), stirling, 1e-14));
        assert!(ln_gamma(0.0).is_nan() && ln_gamma(-1.0).is_nan());
    }

    /// Binomial CDF by direct summation of the pmf (independent of the incomplete beta and of
    /// `ln_gamma`): each term is `exp(ln C(n,i) + i ln p + (n−i) ln(1−p))` with `ln C(n,i)`
    /// accumulated as a sum of `ln((n−j)/(j+1))`, so no term underflows prematurely.
    fn binom_cdf_direct(k: u64, n: u64, p: f64) -> f64 {
        let (lp, lq) = (p.ln(), (1.0 - p).ln());
        let mut ln_comb = 0.0f64;
        let mut acc = 0.0;
        for i in 0..=k.min(n) {
            if i > 0 {
                ln_comb += ((n - i + 1) as f64 / i as f64).ln();
            }
            acc += (ln_comb + i as f64 * lp + (n - i) as f64 * lq).exp();
        }
        acc
    }

    #[test]
    fn binom_cdf_matches_direct_summation() {
        for &n in &[1u64, 2, 5, 10, 30, 60, 100] {
            for &p in &[0.01, 0.1, 0.25, 0.5, 0.9, 0.99] {
                for k in 0..=n {
                    let a = binom_cdf(k, n, p);
                    let b = binom_cdf_direct(k, n, p).min(1.0);
                    assert!((a - b).abs() < 1e-12, "n={n} p={p} k={k}: {a} vs {b}");
                }
            }
        }
    }

    #[test]
    fn reg_inc_beta_symmetry_and_known_values() {
        // I_x(a, b) = 1 - I_{1-x}(b, a).
        for &(a, b, x) in &[(2.0, 3.0, 0.3), (0.5, 0.5, 0.2), (10.0, 1.0, 0.9), (100.0, 250.0, 0.31)] {
            let l = reg_inc_beta(a, b, x);
            let r = 1.0 - reg_inc_beta(b, a, 1.0 - x);
            assert!((l - r).abs() < 1e-13, "{a} {b} {x}");
        }
        // I_x(1, 1) = x; I_x(a, 1) = x^a; I_x(1, b) = 1 - (1-x)^b.
        assert!((reg_inc_beta(1.0, 1.0, 0.37) - 0.37).abs() < 1e-15);
        assert!((reg_inc_beta(3.0, 1.0, 0.5) - 0.125).abs() < 1e-15);
        assert!((reg_inc_beta(1.0, 4.0, 0.5) - (1.0 - 0.0625)).abs() < 1e-15);
        // I_{1/2}(1/2, 1/2) = 1/2 (arcsine distribution median).
        assert!((reg_inc_beta(0.5, 0.5, 0.5) - 0.5).abs() < 1e-14);
    }

    #[test]
    fn order_stat_ci_textbook_median_n30() {
        // P(B<=9)=0.0214 <= 0.025 < P(B<=10)=0.0494 for B~Bin(30, 1/2): l = 10, u = 21 (classic
        // table value for the 95% median CI at n = 30).
        assert_eq!(order_stat_ci(30, 0.5, 0.95), Some((10, 21)));
        // n = 6 is the smallest n with a 95% median interval: P(B=0) = 1/64 <= 0.025.
        assert_eq!(order_stat_ci(6, 0.5, 0.95), Some((1, 6)));
        assert_eq!(order_stat_ci(5, 0.5, 0.95), None);
        assert_eq!(min_n_for_quantile(0.5, 0.95), 6);
    }

    #[test]
    fn order_stat_ci_coverage_and_minimality_small_n() {
        // Verify the defining inequalities with the independent direct-summation CDF.
        for &q in &[0.1, 0.5, 0.9, 0.95, 0.99] {
            for n in 1..=120u64 {
                let half = 0.025;
                match order_stat_ci(n, q, 0.95) {
                    Some((l, u)) => {
                        assert!(1 <= l && l < u && u <= n, "q={q} n={n} l={l} u={u}");
                        let f = |k: u64| binom_cdf_direct(k, n, q);
                        assert!(f(l - 1) <= half + 1e-12);
                        assert!(f(l) > half - 1e-12, "l not maximal: q={q} n={n}");
                        assert!(f(u - 1) >= 1.0 - half - 1e-12);
                        if u >= 2 {
                            assert!(f(u - 2) < 1.0 - half + 1e-12, "u not minimal: q={q} n={n}");
                        }
                        // Coverage P(l <= B <= u-1) >= 0.95.
                        assert!(f(u - 1) - f(l - 1) >= 0.95 - 1e-12);
                    }
                    None => {
                        let lower_missing = (1.0 - q).powi(n as i32) > half;
                        let upper_missing = q.powi(n as i32) > half;
                        assert!(lower_missing || upper_missing, "q={q} n={n}");
                    }
                }
            }
        }
    }

    #[test]
    fn min_n_for_tail_quantiles() {
        // q^n <= 0.025: n >= ln(0.025)/ln(q). p99: 367.04 -> 368; p99.9: 3687.04 -> 3688.
        assert_eq!(min_n_for_quantile(0.99, 0.95), 368);
        assert_eq!(min_n_for_quantile(0.999, 0.95), 3688);
        assert!(order_stat_ci(3687, 0.999, 0.95).is_none());
        assert!(order_stat_ci(3688, 0.999, 0.95).is_some());
        // Median of 1 sample: nothing.
        assert!(order_stat_ci(1, 0.5, 0.95).is_none());
    }

    #[test]
    fn clopper_pearson_closed_forms() {
        for &n in &[1u64, 5, 10, 100, 3000] {
            let (lo, hi) = clopper_pearson(0, n, 0.95);
            assert_eq!(lo, 0.0);
            let expect = 1.0 - 0.025f64.powf(1.0 / n as f64);
            assert!(close(hi, expect, 1e-12), "n={n} {hi} {expect}");
            let (lo, hi) = clopper_pearson(n, n, 0.95);
            assert_eq!(hi, 1.0);
            assert!(close(lo, 0.025f64.powf(1.0 / n as f64), 1e-12));
            let up = clopper_pearson_upper(0, n, 0.95);
            assert!(close(up, 1.0 - 0.05f64.powf(1.0 / n as f64), 1e-12));
        }
        // Rule of three: 0 events in 3000 trials -> one-sided 95% upper bound ~ 3/3000.
        let up = clopper_pearson_upper(0, 3000, 0.95);
        assert!((up - 0.001).abs() < 0.000_01, "{up}");
    }

    // Reference values below were produced by tests/ref/stats_ref.py (exact integer arithmetic for
    // binomial CDFs and order statistics; 50-digit decimal arithmetic for Clopper–Pearson), run
    // with `python3 -I crates/vx-bench/tests/ref/stats_ref.py`. They are independent of the
    // Lanczos / continued-fraction code under test. tests/stats_reference.rs re-runs the script
    // when python3 is available.

    #[test]
    fn order_stat_ci_matches_exact_reference() {
        type Case = (u64, f64, Option<(u64, u64)>);
        let cases: [Case; 11] = [
            (30, 0.5, Some((10, 21))),
            (100, 0.5, Some((40, 61))),
            (1000, 0.5, Some((469, 532))),
            (50, 0.9, Some((41, 50))),
            (1000, 0.99, Some((983, 997))),
            (3687, 0.999, None),
            (3688, 0.999, Some((3680, 3688))),
            (18000, 0.999, Some((17973, 17991))),
            (36000, 0.999, Some((35952, 35976))),
            (500, 0.1, Some((37, 65))),
            (2000, 0.99, Some((1971, 1989))),
        ];
        for (n, q, want) in cases {
            assert_eq!(order_stat_ci(n, q, 0.95), want, "n={n} q={q}");
        }
        assert_eq!(min_n_for_quantile(0.9, 0.95), 36);
    }

    #[test]
    fn binom_cdf_matches_exact_reference() {
        let cases = [
            (3u64, 10u64, 0.5, 0.171875),
            (9, 30, 0.5, 0.02138697262853384),
            (10, 30, 0.5, 0.04936857335269451),
            (95, 100, 0.99, 0.003432321587754515),
            (0, 50, 0.05, 0.07694497527671333),
            (40, 200, 0.25, 0.057849829136712605),
        ];
        for (k, n, p, want) in cases {
            let got = binom_cdf(k, n, p);
            assert!(close(got, want, 1e-11), "k={k} n={n} p={p}: {got} vs {want}");
        }
    }

    #[test]
    fn clopper_pearson_matches_reference() {
        let cases = [
            (0u64, 10u64, 0.0, 0.30849710781876083),
            (10, 10, 0.6915028921812392, 1.0),
            (1, 10, 0.0025285785444617843, 0.44501611702819543),
            (5, 10, 0.18708602844739852, 0.8129139715526015),
            (5, 20, 0.08657146910143454, 0.49104587170795755),
            (1, 100, 0.00025314603297742064, 0.05445938539208066),
            (50, 100, 0.39832112950330095, 0.601678870496699),
            (3, 1000, 0.0006190999316495713, 0.008742023238478303),
            (0, 3600, 0.0, 0.001024163923022127),
            (12, 18000, 0.000344522331688706, 0.0011642426155838558),
        ];
        for (x, n, lo, hi) in cases {
            let (a, b) = clopper_pearson(x, n, 0.95);
            assert!(close(a, lo, 1e-9) || (lo == 0.0 && a == 0.0), "x={x} n={n}: lo {a} vs {lo}");
            assert!(close(b, hi, 1e-9), "x={x} n={n}: hi {b} vs {hi}");
        }
        let one_sided = [
            (0u64, 3000u64, 0.000998079011996587),
            (0, 108000, 2.7737877090139953e-05),
            (2, 1000, 0.006282284546723427),
            (15, 3600, 0.006408652587300711),
        ];
        for (x, n, want) in one_sided {
            let got = clopper_pearson_upper(x, n, 0.95);
            assert!(close(got, want, 1e-9), "x={x} n={n}: {got} vs {want}");
        }
    }

    #[test]
    fn clopper_pearson_root_property_by_direct_summation() {
        for &(x, n) in &[(1u64, 10u64), (5, 10), (5, 20), (3, 50), (50, 100), (99, 100), (7, 60)] {
            let (lo, hi) = clopper_pearson(x, n, 0.95);
            // P(B >= x | lo) = 0.025 and P(B <= x | hi) = 0.025.
            let upper_tail_at_lo = 1.0 - binom_cdf_direct(x - 1, n, lo);
            let lower_tail_at_hi = binom_cdf_direct(x, n, hi);
            assert!((upper_tail_at_lo - 0.025).abs() < 1e-11, "x={x} n={n}: {upper_tail_at_lo}");
            assert!((lower_tail_at_hi - 0.025).abs() < 1e-11, "x={x} n={n}: {lower_tail_at_hi}");
        }
    }
}
