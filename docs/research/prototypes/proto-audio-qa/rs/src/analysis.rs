//! Decay, spectral and repetition analysis.
use crate::dsp::{blackman_harris, db10, fft_band, hann, power_spectrum};
use std::f64::consts::PI;

/// Least-squares slope (dB/s) of EDC (dB) between levels hi_db and lo_db (e.g. -5, -35).
/// Returns T60 = -60/slope, or None if the EDC never reaches lo_db.
pub fn t_from_edc(edc_db: &[f64], fs: f64, hi_db: f64, lo_db: f64) -> Option<f64> {
    let i0 = edc_db.iter().position(|&v| v <= hi_db)?;
    let i1 = edc_db.iter().position(|&v| v <= lo_db)?;
    if i1 <= i0 + 2 {
        return None;
    }
    let (mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0);
    let m = (i1 - i0) as f64;
    for i in i0..i1 {
        let t = i as f64 / fs;
        sx += t;
        sy += edc_db[i];
        sxx += t * t;
        sxy += t * edc_db[i];
    }
    let slope = (m * sxy - sx * sy) / (m * sxx - sx * sx);
    if slope >= 0.0 { None } else { Some(-60.0 / slope) }
}

/// Schroeder backward integral in dB re total, from index `from`.
/// noise_comp: subtract an estimated noise power (from the last 10 % of the signal) and
/// truncate integration where the smoothed envelope reaches noise + 5 dB (simplified Lundeby).
pub fn edc_db(y: &[f64], from: usize, noise_comp: bool, fs: f64) -> Vec<f64> {
    let y = &y[from..];
    let n = y.len();
    let mut end = n;
    let mut npow = 0.0;
    if noise_comp {
        let tail = &y[n - n / 10..];
        npow = tail.iter().map(|v| v * v).sum::<f64>() / tail.len() as f64;
        // smoothed envelope in 10 ms frames; find first frame below noise*10^(5/10)
        let fr = (0.01 * fs) as usize;
        let mut i = 0;
        while i + fr <= n {
            let p = y[i..i + fr].iter().map(|v| v * v).sum::<f64>() / fr as f64;
            if p < npow * 10f64.powf(0.5) {
                end = i;
                break;
            }
            i += fr;
        }
    }
    let mut e = vec![0.0; n];
    let mut acc = 0.0;
    for i in (0..end).rev() {
        acc += y[i] * y[i] - npow;
        e[i] = acc.max(1e-300);
    }
    let tot = e[0];
    e.iter().take(end).map(|&v| db10(v / tot)).collect()
}

/// Octave band T30 (or T20) using zero-phase FFT band filter around fc.
pub fn band_t(y: &[f64], fc: f64, fs: f64, from: usize, noise_comp: bool, t20: bool) -> Option<f64> {
    let lo = fc / 2f64.sqrt();
    let hi = fc * 2f64.sqrt();
    let b = fft_band(y, lo, hi, fs);
    let e = edc_db(&b, from, noise_comp, fs);
    if t20 { t_from_edc(&e, fs, -5.0, -25.0) } else { t_from_edc(&e, fs, -5.0, -35.0) }
}

/// Spectral centroid (Hz), 95 % roll-off (Hz), and flatness (GM/AM of power) over [flo, fhi]
/// for a segment. `welch_frames`: if >1, average power spectra over that many hops (50 % overlap).
pub fn spectral_feats(x: &[f64], fs: f64, nfft: usize, welch: bool, flo: f64, fhi: f64) -> (f64, f64, f64) {
    let win = hann(nfft);
    let mut acc = vec![0.0; nfft / 2 + 1];
    let mut frames = 0;
    if welch {
        let mut s = 0;
        while s + nfft <= x.len() {
            let p = power_spectrum(&x[s..s + nfft], &win, nfft);
            for (a, b) in acc.iter_mut().zip(p.iter()) {
                *a += b;
            }
            frames += 1;
            s += nfft / 2;
        }
    } else {
        let mut fr = vec![0.0; nfft];
        let m = x.len().min(nfft);
        fr[..m].copy_from_slice(&x[..m]);
        acc = power_spectrum(&fr, &win, nfft);
        frames = 1;
    }
    let _ = frames;
    let df = fs / nfft as f64;
    let k0 = (flo / df).ceil() as usize;
    let k1 = ((fhi / df).floor() as usize).min(nfft / 2);
    let (mut sp, mut sfp, mut slog) = (0.0, 0.0, 0.0);
    for k in k0..=k1 {
        let p = acc[k].max(1e-300);
        sp += p;
        sfp += p * k as f64 * df;
        slog += p.ln();
    }
    let cnt = (k1 - k0 + 1) as f64;
    let centroid = sfp / sp;
    let mut c = 0.0;
    let mut roll = fhi;
    for k in k0..=k1 {
        c += acc[k];
        if c >= 0.95 * sp {
            roll = k as f64 * df;
            break;
        }
    }
    let flat = (slog / cnt).exp() / (sp / cnt);
    (centroid, roll, flat)
}

/// Attack time 10 % -> 90 % of the max of a 0.25 ms-RMS envelope (seconds).
pub fn attack_time(x: &[f64], fs: f64) -> f64 {
    let w = ((0.25e-3 * fs) as usize).max(1);
    let env: Vec<f64> = (0..x.len())
        .map(|i| {
            let a = i.saturating_sub(w / 2);
            let b = (i + w / 2 + 1).min(x.len());
            (x[a..b].iter().map(|v| v * v).sum::<f64>() / (b - a) as f64).sqrt()
        })
        .collect();
    let mx = env.iter().cloned().fold(0.0, f64::max);
    let imax = env.iter().position(|&v| v == mx).unwrap();
    let i10 = env[..=imax].iter().position(|&v| v >= 0.1 * mx).unwrap();
    let i90 = env[..=imax].iter().position(|&v| v >= 0.9 * mx).unwrap();
    (i90 - i10) as f64 / fs
}

/// Ratio of energy above f_split in the first `win_s` seconds after onset to total in that window.
pub fn onset_hf_ratio_db(x: &[f64], fs: f64, f_split: f64, win_s: f64) -> f64 {
    let n = ((win_s * fs) as usize).min(x.len());
    let nfft = n.next_power_of_two() * 2;
    let ones = vec![1.0; n];
    let p = power_spectrum(&x[..n], &ones, nfft);
    let df = fs / nfft as f64;
    let tot: f64 = p.iter().sum();
    let hf: f64 = p.iter().enumerate().filter(|(k, _)| *k as f64 * df >= f_split).map(|(_, v)| v).sum();
    db10(hf / tot)
}

/// Third-octave band levels (dB) per frame: frames of `hop` samples, FFT `nfft`, Hann.
/// Bands: centres 50 Hz .. 16 kHz (24 bands). Returns frames x bands.
pub fn third_octave_spectrogram(x: &[f64], fs: f64, nfft: usize, hop: usize, nframes: usize) -> Vec<Vec<f64>> {
    let win = hann(nfft);
    let centres: Vec<f64> = (0..26).map(|i| 50.0 * 2f64.powf(i as f64 / 3.0)).filter(|&f| f <= 16_500.0).collect();
    let df = fs / nfft as f64;
    let mut out = Vec::new();
    for fi in 0..nframes {
        let s = fi * hop;
        let mut fr = vec![0.0; nfft];
        for i in 0..nfft {
            if s + i < x.len() {
                fr[i] = x[s + i];
            }
        }
        let p = power_spectrum(&fr, &win, nfft);
        let row: Vec<f64> = centres
            .iter()
            .map(|&fc| {
                let lo = fc / 2f64.powf(1.0 / 6.0);
                let hi = fc * 2f64.powf(1.0 / 6.0);
                let k0 = (lo / df).ceil() as usize;
                let k1 = ((hi / df).floor() as usize).max(k0);
                let e: f64 = p[k0..=k1.min(nfft / 2)].iter().sum();
                db10(e)
            })
            .collect();
        out.push(row);
    }
    out
}

/// Repetition distance between two events (dB RMS over bands x frames), each spectrogram floored
/// at (its own max - floor_db). Onsets must be aligned by the caller.
pub fn rep_distance(a: &[Vec<f64>], b: &[Vec<f64>], floor_db: f64) -> f64 {
    let mx = |s: &[Vec<f64>]| s.iter().flatten().cloned().fold(f64::NEG_INFINITY, f64::max);
    let (ma, mb) = (mx(a), mx(b));
    let fl = ma.max(mb) - floor_db;
    let mut acc = 0.0;
    let mut cnt = 0.0;
    for (ra, rb) in a.iter().zip(b.iter()) {
        for (&va, &vb) in ra.iter().zip(rb.iter()) {
            let (va, vb) = (va.max(fl), vb.max(fl));
            if va > fl || vb > fl {
                acc += (va - vb).powi(2);
                cnt += 1.0;
            }
        }
    }
    if cnt == 0.0 { 0.0 } else { (acc / cnt).sqrt() }
}

/// Sideband level (dB re carrier) at f0 +- k*fb, k=1..kmax, via Blackman-Harris FFT over x.
pub fn sideband_db(x: &[f64], fs: f64, f0: f64, fb: f64, kmax: usize) -> f64 {
    let nfft = x.len().next_power_of_two();
    let win = blackman_harris(x.len());
    let p = power_spectrum(x, &win, nfft);
    let df = fs / nfft as f64;
    let band = |f: f64| -> f64 {
        let k = (f / df).round() as isize;
        let mut s = 0.0;
        for j in (k - 4)..=(k + 4) {
            if j >= 0 && (j as usize) < p.len() {
                s += p[j as usize];
            }
        }
        s
    };
    let c = band(f0);
    let mut sb = 0.0;
    for k in 1..=kmax {
        sb += band(f0 + k as f64 * fb);
        if f0 > k as f64 * fb + 10.0 {
            sb += band(f0 - k as f64 * fb);
        }
    }
    db10(sb / c)
}

/// Alias-to-signal ratio for a periodic test signal with fundamental f0: energy in bins farther
/// than `guard` bins from any harmonic k*f0 (< fs/2), relative to total.
pub fn alias_ratio_db(x: &[f64], fs: f64, f0: f64) -> f64 {
    let nfft = x.len().next_power_of_two();
    let win = blackman_harris(x.len());
    let p = power_spectrum(x, &win, nfft);
    let df = fs / nfft as f64;
    let guard = 6.0 * df;
    let mut tot = 0.0;
    let mut bad = 0.0;
    for (k, &v) in p.iter().enumerate().skip(1) {
        let f = k as f64 * df;
        tot += v;
        let h = (f / f0).round();
        if h < 1.0 || (f - h * f0).abs() > guard {
            bad += v;
        }
    }
    db10(bad / tot)
}

/// Fraction of partial energy within +-tol (relative) of integer multiples of the lowest strong
/// partial (or its 1/2, 1/3) -> "beep-likeness" (1 = perfectly harmonic). Peaks > -50 dB re max.
pub fn harmonic_fraction(x: &[f64], fs: f64, tol: f64) -> (f64, usize) {
    let nfft = 1 << 17;
    let n = x.len().min(nfft);
    let win = hann(n);
    let p = power_spectrum(&x[..n], &win, nfft);
    let df = fs / nfft as f64;
    let mx = p.iter().cloned().fold(0.0, f64::max);
    let mut peaks: Vec<(f64, f64)> = Vec::new();
    for k in 2..p.len() - 1 {
        if p[k] > p[k - 1] && p[k] >= p[k + 1] && p[k] > mx * 1e-5 && (k as f64 * df) > 30.0 {
            // parabolic interpolation on dB
            let (a, b, c) = (db10(p[k - 1]), db10(p[k]), db10(p[k + 1]));
            let d = 0.5 * (a - c) / (a - 2.0 * b + c);
            peaks.push(((k as f64 + d) * df, p[k]));
        }
    }
    if peaks.is_empty() {
        return (0.0, 0);
    }
    if peaks.len() < 3 {
        return (f64::NAN, peaks.len());
    }
    let f_low = peaks[0].0;
    let tot: f64 = peaks.iter().map(|p| p.1).sum();
    let mut best = 0.0f64;
    for div in 1..=3 {
        let f0 = f_low / div as f64;
        // tolerance in units of the harmonic spacing f0; harmonics above 24 are ignored
        let e: f64 = peaks
            .iter()
            .filter(|(f, _)| {
                let h = (f / f0).round().max(1.0);
                h <= 24.0 && (f / f0 - h).abs() <= tol
            })
            .map(|p| p.1)
            .sum();
        best = best.max(e / tot);
    }
    let _ = PI;
    (best, peaks.len())
}

/// Level-normalised variant: each spectrogram is shifted so that its energy-mean level over
/// band-frames above the floor is 0 dB, then rep_distance is applied ("shape" distance).
pub fn rep_distance_shape(a: &[Vec<f64>], b: &[Vec<f64>], floor_db: f64) -> (f64, f64) {
    let mean_db = |s: &[Vec<f64>]| -> f64 {
        let mx = s.iter().flatten().cloned().fold(f64::NEG_INFINITY, f64::max);
        let v: Vec<f64> = s.iter().flatten().cloned().filter(|&x| x > mx - floor_db).collect();
        db10(v.iter().map(|x| 10f64.powf(x / 10.0)).sum::<f64>() / v.len() as f64)
    };
    let (la, lb) = (mean_db(a), mean_db(b));
    let sa: Vec<Vec<f64>> = a.iter().map(|r| r.iter().map(|x| x - la).collect()).collect();
    let sb: Vec<Vec<f64>> = b.iter().map(|r| r.iter().map(|x| x - lb).collect()).collect();
    (rep_distance(&sa, &sb, floor_db), la - lb)
}
