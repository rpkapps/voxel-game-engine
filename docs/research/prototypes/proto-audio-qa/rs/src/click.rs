//! Click / discontinuity detectors.
use crate::dsp::median;

/// D0: naive first-difference detector (the rule in report 09 T4):
/// flag n if |x[n]-x[n-1]| > k * RMS of first differences over +-half samples.
pub fn naive_detect(x: &[f64], k: f64, half: usize) -> Vec<usize> {
    let n = x.len();
    let d: Vec<f64> = (0..n).map(|i| if i == 0 { 0.0 } else { x[i] - x[i - 1] }).collect();
    // prefix sums of d^2
    let mut ps = vec![0.0; n + 1];
    for i in 0..n {
        ps[i + 1] = ps[i] + d[i] * d[i];
    }
    let mut out = Vec::new();
    for i in 1..n {
        let a = i.saturating_sub(half);
        let b = (i + half).min(n);
        let r = ((ps[b] - ps[a]) / (b - a) as f64).sqrt();
        if d[i].abs() > k * r && d[i].abs() > 1e-9 {
            out.push(i);
        }
    }
    out
}

/// Levinson-Durbin on autocorrelation r[0..=p]; returns predictor a[1..=p] with
/// x[n] ~ sum_k a[k] x[n-k].
fn levinson(r: &[f64], p: usize) -> Vec<f64> {
    let mut a = vec![0.0; p + 1];
    let mut e = r[0];
    if e <= 0.0 {
        return vec![0.0; p];
    }
    for i in 1..=p {
        let mut acc = r[i];
        for j in 1..i {
            acc -= a[j] * r[i - j];
        }
        let k = acc / e;
        let prev = a.clone();
        a[i] = k;
        for j in 1..i {
            a[j] = prev[j] - k * prev[i - j];
        }
        e *= 1.0 - k * k;
        if e <= 0.0 {
            break;
        }
    }
    a[1..].to_vec()
}

pub struct ArParams {
    pub order: usize,
    pub block: usize,
    pub k: f64,       // threshold in robust sigmas
    pub rel_floor: f64, // sigma floor relative to block RMS
    pub abs_floor: f64, // sigma floor absolute (FS units)
    pub diff: bool,     // test the first difference of the residual
}

impl Default for ArParams {
    fn default() -> Self {
        ArParams { order: 32, block: 1024, k: 12.0, rel_floor: 1e-4, abs_floor: 1e-7, diff: true }
    }
}

/// D1: AR(p) prediction-residual detector (Vaseghi / Godsill-Rayner style, simplified).
/// The AR model is fitted on the *previous* block (so a click inside the current block cannot
/// corrupt its own model), residual threshold = k * max(1.4826*MAD, floors).
pub fn ar_detect(x: &[f64], prm: &ArParams) -> Vec<usize> {
    let n = x.len();
    let p = prm.order;
    let bl = prm.block;
    let win = crate::dsp::hann(bl);
    let mut out = Vec::new();
    let mut start = bl; // first analysed block uses block [0, bl) as model
    while start < n {
        let end = (start + bl).min(n);
        // fit on [start-bl, start)
        let seg: Vec<f64> = x[start - bl..start].iter().zip(win.iter()).map(|(a, w)| a * w).collect();
        let mut r = vec![0.0; p + 1];
        for lag in 0..=p {
            let mut s = 0.0;
            for i in lag..bl {
                s += seg[i] * seg[i - lag];
            }
            r[lag] = s;
        }
        r[0] *= 1.0 + 1e-9; // white-noise correction (regularisation)
        let a = levinson(&r, p);
        // residual on current block
        let mut e = Vec::with_capacity(end - start);
        for i in start..end {
            let mut pred = 0.0;
            for k in 1..=p {
                pred += a[k - 1] * x[i - k];
            }
            e.push(x[i] - pred);
        }
        // First difference of the residual: removes the persistent residual offset that a DC or
        // gain step leaves when the prediction-error filter has non-zero DC gain.
        if prm.diff {
            let first = {
                let i = start - 1;
                let mut pred = 0.0;
                for k in 1..=p {
                    pred += a[k - 1] * x[i - k];
                }
                x[i] - pred
            };
            let mut prev = first;
            for v in e.iter_mut() {
                let cur = *v;
                *v = cur - prev;
                prev = cur;
            }
        }
        let mut abs_e: Vec<f64> = e.iter().map(|v| v.abs()).collect();
        let mad = median(&mut abs_e);
        let blk_rms = crate::dsp::rms(&x[start - bl..end]);
        let sigma = (1.4826 * mad).max(prm.rel_floor * blk_rms).max(prm.abs_floor);
        for (j, v) in e.iter().enumerate() {
            if v.abs() > prm.k * sigma {
                out.push(start + j);
            }
        }
        start = end;
    }
    out
}

/// Remove flags that fall inside declared intentional-onset windows [o - pre, o + post].
pub fn mask(flags: &[usize], onsets: &[usize], pre: usize, post: usize) -> Vec<usize> {
    flags
        .iter()
        .cloned()
        .filter(|&f| !onsets.iter().any(|&o| f + pre >= o && f <= o + post))
        .collect()
}

/// Merge flags closer than `gap` samples into events; returns event start indices.
pub fn events(flags: &[usize], gap: usize) -> Vec<usize> {
    let mut ev = Vec::new();
    let mut last: Option<usize> = None;
    for &f in flags {
        match last {
            Some(l) if f <= l + gap => {}
            _ => ev.push(f),
        }
        last = Some(f);
    }
    ev
}

/// D2: runs of >= min_run exact zeros inside active signal (buffer underrun / dropout), and
/// blocks of `blk` samples bit-identical to the previous block (buffer repeat).
pub fn zero_and_repeat_detect(x: &[f64], min_run: usize, blk: usize, act_db: f64) -> Vec<usize> {
    let n = x.len();
    let act = 10f64.powf(act_db / 20.0);
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        if x[i] == 0.0 {
            let s = i;
            while i < n && x[i] == 0.0 {
                i += 1;
            }
            if i - s >= min_run && s > 480 && i + 480 < n {
                let before = crate::dsp::rms(&x[s - 480..s]);
                let after = crate::dsp::rms(&x[i..i + 480]);
                if before > act && after > act {
                    out.push(s);
                }
            }
        } else {
            i += 1;
        }
    }
    let mut b = blk;
    while b + blk <= n {
        // a *sudden* repeat: block equals the previous one, which itself was new
        let sudden = b >= 2 * blk && x[b - blk..b] != x[b - 2 * blk..b - blk];
        if sudden && x[b..b + blk] == x[b - blk..b] && x[b..b + blk].iter().any(|&v| v != 0.0) {
            out.push(b);
        }
        b += blk;
    }
    out.sort();
    out
}
