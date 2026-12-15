//! ITU-R BS.1770-4 style meters: true peak (Annex 2) and K-weighted loudness (Annex 1).
use crate::dsp::{Biquad, db10};

/// BS.1770-4 Annex 2 4x polyphase interpolation filter (12 taps per phase), as reproduced in
/// crate ebur128-stream 0.2.0 src/peak.rs (which states it copies Annex 2 verbatim).
pub const TP_ITU: [[f64; 12]; 4] = [
    [
        0.0017089843750, 0.0109863281250, -0.0196533203125, 0.0332031250000, -0.0594482421875,
        0.1373291015625, 0.9721679687500, -0.1022949218750, 0.0476074218750, -0.0266113281250,
        0.0148925781250, -0.0083007812500,
    ],
    [
        -0.0291748046875, 0.0292968750000, -0.0517578125000, 0.0891113281250, -0.1665039062500,
        0.4650878906250, 0.7797851562500, -0.2003173828125, 0.1015625000000, -0.0582275390625,
        0.0330810546875, -0.0189208984375,
    ],
    [
        -0.0189208984375, 0.0330810546875, -0.0582275390625, 0.1015625000000, -0.2003173828125,
        0.7797851562500, 0.4650878906250, -0.1665039062500, 0.0891113281250, -0.0517578125000,
        0.0292968750000, -0.0291748046875,
    ],
    [
        -0.0083007812500, 0.0148925781250, -0.0266113281250, 0.0476074218750, -0.1022949218750,
        0.9721679687500, 0.1373291015625, -0.0594482421875, 0.0332031250000, -0.0196533203125,
        0.0109863281250, 0.0017089843750,
    ],
];

/// The table shipped in crate math-dsp 0.5.20 src/ebur128.rs (claims "BS.1770-4 Table 2").
/// Included only to test it against the analytic reference.
pub const TP_MATHDSP: [[f64; 12]; 4] = [
    [
        0.0017089843750, -0.0291748046875, -0.0189208984375, 0.0776367187500, 0.0983886718750,
        -0.1897583007813, -0.3953857421875, 0.8893127441406, 0.6444091796875, -0.0517578125000,
        -0.0245361328125, 0.0015869140625,
    ],
    [
        -0.0291748046875, 0.0017089843750, 0.0776367187500, -0.0189208984375, -0.1897583007813,
        0.0983886718750, 0.8893127441406, -0.3953857421875, -0.0517578125000, 0.6444091796875,
        0.0015869140625, -0.0245361328125,
    ],
    [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    [
        -0.0245361328125, 0.0015869140625, 0.6444091796875, -0.0517578125000, -0.3953857421875,
        0.8893127441406, 0.0983886718750, -0.1897583007813, -0.0189208984375, 0.0776367187500,
        0.0017089843750, -0.0291748046875,
    ],
];

/// True peak (linear) of the 4x-interpolated signal. `skip` edge samples are ignored on both
/// ends of the *output* to avoid start-up transients in sweep tests (use 0 in production).
/// `include_samples` additionally takes max with |x[n]| (common implementation choice).
pub fn true_peak(x: &[f64], c: &[[f64; 12]; 4], skip: usize, include_samples: bool) -> f64 {
    let mut peak = 0.0f64;
    let n = x.len();
    for i in 0..n + 11 {
        if i < skip + 11 || i + skip >= n {
            continue;
        }
        for ph in c.iter() {
            let mut acc = 0.0;
            for (k, &ck) in ph.iter().enumerate() {
                let idx = i as isize - k as isize;
                if idx >= 0 && (idx as usize) < n {
                    acc += ck * x[idx as usize];
                }
            }
            peak = peak.max(acc.abs());
        }
        if include_samples {
            let j = i - 5; // centre-ish sample, inside the valid range
            if j < n {
                peak = peak.max(x[j].abs());
            }
        }
    }
    peak
}

pub fn sample_peak(x: &[f64], skip: usize) -> f64 {
    x[skip..x.len() - skip].iter().fold(0.0f64, |m, v| m.max(v.abs()))
}

/// BS.1770 K-weighting at 48 kHz (pre-filter + RLB), coefficients from BS.1770-4 Annex 1 as
/// reproduced in ebur128-stream 0.2.0 src/filter.rs test comments.
pub fn k_filters() -> (Biquad, Biquad) {
    (
        Biquad::new(1.53512485958697, -2.69169618940638, 1.19839281085285, -1.69065929318241, 0.73248077421585),
        Biquad::new(1.0, -2.0, 1.0, -1.99004745483398, 0.99007225036621),
    )
}

pub fn k_weight(x: &[f64]) -> Vec<f64> {
    let (mut a, mut b) = k_filters();
    x.iter().map(|&v| b.process(a.process(v))).collect()
}

/// Integrated loudness (LKFS/LUFS) of a set of channels (all weight 1.0), BS.1770-4 gating:
/// 400 ms blocks, 75 % overlap, absolute gate -70 LKFS, relative gate -10 LU.
pub fn integrated_loudness(chans: &[&[f64]], fs: f64) -> f64 {
    let kw: Vec<Vec<f64>> = chans.iter().map(|c| k_weight(c)).collect();
    let n = kw[0].len();
    let blk = (0.4 * fs) as usize;
    let hop = blk / 4;
    let mut zs = Vec::new();
    let mut start = 0;
    while start + blk <= n {
        let mut z = 0.0;
        for c in &kw {
            z += c[start..start + blk].iter().map(|v| v * v).sum::<f64>() / blk as f64;
        }
        zs.push(z);
        start += hop;
    }
    let l = |z: f64| -0.691 + db10(z);
    let abs: Vec<f64> = zs.iter().cloned().filter(|&z| l(z) > -70.0).collect();
    if abs.is_empty() {
        return f64::NEG_INFINITY;
    }
    let mean_abs = abs.iter().sum::<f64>() / abs.len() as f64;
    let rel_thr = l(mean_abs) - 10.0;
    let rel: Vec<f64> = abs.iter().cloned().filter(|&z| l(z) > rel_thr).collect();
    l(rel.iter().sum::<f64>() / rel.len() as f64)
}

/// Maximum momentary loudness (400 ms rectangular window, 10 ms steps), mono. This is the
/// event-loudness measure proposed for short SFX, where integrated gating is ill-defined.
pub fn max_momentary(x: &[f64], fs: f64) -> f64 {
    let kw = k_weight(x);
    let blk = (0.4 * fs) as usize;
    let step = (0.01 * fs) as usize;
    let mut padded = kw.clone();
    padded.extend(std::iter::repeat(0.0).take(blk));
    let mut best = 0.0f64;
    let mut s = 0;
    while s + blk <= padded.len() {
        let z = padded[s..s + blk].iter().map(|v| v * v).sum::<f64>() / blk as f64;
        best = best.max(z);
        s += step;
    }
    -0.691 + db10(best)
}
