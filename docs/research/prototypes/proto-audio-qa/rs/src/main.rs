mod analysis;
mod click;
mod dsp;
mod meter;
mod synth;
mod wav;

use analysis::*;
use dsp::*;
use meter::*;
use std::f64::consts::PI;
use synth::*;

fn main() {
    let what = std::env::args().nth(1).unwrap_or_else(|| "all".into());
    let run = |name: &str| what == "all" || what == name;
    if run("tp") {
        exp_true_peak();
    }
    if run("loud") {
        exp_loudness();
    }
    if run("click") {
        exp_click();
    }
    if run("decay") {
        exp_decay();
    }
    if run("feat") {
        exp_features();
    }
    if run("rep") {
        exp_repetition();
    }
    if run("zip") {
        exp_zipper();
    }
    if run("alias") {
        exp_alias();
    }
    if run("det") {
        exp_determinism();
    }
    if run("vel") {
        exp_velocity();
    }
    if what == "wav" {
        let files: Vec<String> = std::env::args().skip(2).collect();
        exp_wav(&files);
    }
}

// ---------------------------------------------------------------- true peak
fn exp_true_peak() {
    println!("== TRUE PEAK (BS.1770-4 Annex 2 4x polyphase) ==");
    // classic: fs/4, 45 deg
    let x = sine(12_000.0, 1.0, PI / 4.0, 4800, FS);
    println!(
        "fs/4 sine, phase 45deg, amp 1.0: sample peak {:.3} dBFS, TP(ITU) {:.3} dBTP, TP(math-dsp table) {:.3} dBTP",
        db20(sample_peak(&x, 64)),
        db20(true_peak(&x, &TP_ITU, 64, false)),
        db20(true_peak(&x, &TP_MATHDSP, 64, false))
    );
    // per-phase response of each table
    for (name, tab) in [("ITU", &TP_ITU), ("math-dsp", &TP_MATHDSP)] {
        for (p, ph) in tab.iter().enumerate() {
            let resp = |f: f64| -> (f64, f64) {
                let w = 2.0 * PI * f / FS;
                let (mut re, mut im) = (0.0, 0.0);
                for (k, &c) in ph.iter().enumerate() {
                    re += c * (w * k as f64).cos();
                    im -= c * (w * k as f64).sin();
                }
                ((re * re + im * im).sqrt(), im.atan2(re))
            };
            let (m1, ph1) = resp(1000.0);
            let (_, ph1b) = resp(1001.0);
            let gd = -(ph1b - ph1) / (2.0 * PI * 1.0 / FS); // samples
            println!(
                "  {name} phase {p}: |H| 100Hz {:+.3} dB, 1k {:+.3} dB, 10k {:+.3} dB, 16k {:+.3} dB, 20k {:+.3} dB; group delay @1k {:.3} samples",
                db20(resp(100.0).0),
                db20(m1),
                db20(resp(10_000.0).0),
                db20(resp(16_000.0).0),
                db20(resp(20_000.0).0),
                gd
            );
        }
    }
    // sweep: worst under/over-read vs analytic amplitude 1.0 over 48 phases
    println!("  freq_Hz | sample-peak min dB | ITU min/max dB | math-dsp min/max dB");
    let freqs = [
        50.0, 100.0, 500.0, 1000.0, 2000.0, 4000.0, 6000.0, 8000.0, 10000.0, 12000.0, 14000.0, 16000.0,
        17000.0, 18000.0, 19000.0, 20000.0, 21000.0, 22000.0,
    ];
    let mut worst_itu_20k = (0.0f64, 0.0f64);
    for &f in &freqs {
        let (mut smin, mut imin, mut imax, mut mmin, mut mmax) = (9.0f64, 9.0f64, -9.0f64, 9.0f64, -9.0f64);
        for k in 0..48 {
            let ph = 2.0 * PI * k as f64 / 48.0;
            // short, so the sine phase relative to samples is the varied parameter
            let x = sine(f, 1.0, ph, 1200, FS);
            let s = db20(sample_peak(&x, 64));
            let i = db20(true_peak(&x, &TP_ITU, 64, false));
            let m = db20(true_peak(&x, &TP_MATHDSP, 64, false));
            smin = smin.min(s);
            imin = imin.min(i);
            imax = imax.max(i);
            mmin = mmin.min(m);
            mmax = mmax.max(m);
        }
        if f <= 20000.0 {
            worst_itu_20k.0 = worst_itu_20k.0.min(imin);
            worst_itu_20k.1 = worst_itu_20k.1.max(imax);
        }
        println!("  {:>7} | {:>7.3} | {:+.3} / {:+.3} | {:+.3} / {:+.3}", f, smin, imin, imax, mmin, mmax);
    }
    println!(
        "  ITU worst over 50 Hz-20 kHz: under-read {:.3} dB, over-read {:+.3} dB",
        worst_itu_20k.0, worst_itu_20k.1
    );
    // math-dsp table in its own orientation (coeff[0] multiplies the OLDEST sample)
    let mut rev = TP_MATHDSP;
    for ph in rev.iter_mut() {
        ph.reverse();
    }
    let mut worst = (9.0f64, -9.0f64);
    for &f in &freqs[..16] {
        for k in 0..48 {
            let x = sine(f, 1.0, 2.0 * PI * k as f64 / 48.0, 1200, FS);
            let m = db20(true_peak(&x, &rev, 64, false));
            worst = (worst.0.min(m), worst.1.max(m));
        }
    }
    println!("  math-dsp table, reversed orientation, 50 Hz-20 kHz: min {:+.3} dB, max {:+.3} dB", worst.0, worst.1);
    // band-limited pulse at fractional positions (continuous-time peak = 1.0)
    for bw in [10_000.0, 15_000.0, 18_000.0, 20_000.0] {
        let (mut smin, mut imin, mut imax) = (9.0f64, 9.0f64, -9.0f64);
        for k in 0..64 {
            let t0 = 600.0 + k as f64 / 64.0; // samples
            let x: Vec<f64> = (0..1200)
                .map(|i| {
                    let u = (i as f64 - t0) / FS * 2.0 * bw;
                    let s = if u.abs() < 1e-12 { 1.0 } else { (PI * u).sin() / (PI * u) };
                    let wv = (i as f64 - t0) / 560.0; // Hann-type taper, half-width 560 samples
                    let w = if wv.abs() < 1.0 { 0.5 + 0.5 * (PI * wv).cos() } else { 0.0 };
                    s * w
                })
                .collect();
            smin = smin.min(db20(sample_peak(&x, 64)));
            let i = db20(true_peak(&x, &TP_ITU, 64, false));
            imin = imin.min(i);
            imax = imax.max(i);
        }
        println!("  band-limited pulse (B={} kHz) at 64 sub-sample offsets: sample-peak min {:.3} dB, ITU TP min {:+.3} / max {:+.3} dB", bw / 1000.0, smin, imin, imax);
    }
    // cost
    let mut rng = Rng::new(7);
    let x = white(48_000 * 20, 0.1, &mut rng);
    let t = std::time::Instant::now();
    let p = true_peak(&x, &TP_ITU, 0, true);
    let el = t.elapsed().as_secs_f64();
    println!(
        "  cost: {:.1} ns/sample (f64 scalar, 48 MAC/sample), TP of 20 s white noise = {:.2} dBTP",
        el * 1e9 / x.len() as f64,
        db20(p)
    );
}

// ---------------------------------------------------------------- loudness
fn exp_loudness() {
    println!("== LOUDNESS (BS.1770-4 K-weighting + gating) ==");
    let (a, b) = k_filters();
    for f in [31.5, 100.0, 1000.0, 2000.0, 4000.0, 10000.0] {
        println!("  K-weighting gain @ {:>6} Hz: {:+.3} dB", f, db20(a.mag(f, FS) * b.mag(f, FS)));
    }
    let x = sine(1000.0, 1.0, 0.0, 48_000 * 5, FS);
    println!("  mono 1 kHz sine, 0 dBFS peak, 5 s: {:.3} LKFS (BS.1770 expects -3.01)", integrated_loudness(&[&x], FS));
    let amp = 10f64.powf(-23.0 / 20.0);
    let s = sine(1000.0, amp, 0.0, 48_000 * 20, FS);
    println!(
        "  stereo 1 kHz sine -23 dBFS/ch, 20 s: {:.3} LUFS (EBU Tech 3341 case 1 expects -23.0 +-0.1)",
        integrated_loudness(&[&s, &s], FS)
    );
    // short events: integrated loudness depends on file padding; max momentary does not
    let ev = steel_plate_event(0.2, 0.15, 2.0, 0.0, 48_000);
    let pk = ev.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let ev: Vec<f64> = ev.iter().map(|v| v * 0.5 / pk).collect();
    for pad_s in [0.0, 1.0, 5.0] {
        let mut y = ev.clone();
        y.extend(std::iter::repeat(0.0).take((pad_s * FS) as usize));
        println!(
            "  steel impact (1 s, peak -6 dBFS) + {pad_s} s silence: integrated {:.2} LUFS, max-momentary {:.2} LUFS",
            integrated_loudness(&[&y], FS),
            max_momentary(&y, FS)
        );
    }
}

// steel plate (0.4 x 0.3 x 0.003 m), steel ball r=1 cm, Rayleigh (5, 3e-8) [NeuralSound preset]
fn steel_plate_event(xs: f64, ys: f64, v: f64, t0: f64, len: usize) -> Vec<f64> {
    let modes = plate_modes(0.4, 0.3, 0.003, 200e9, 0.29, 7850.0, 5.0, 3e-8, xs, ys, 0.13, 0.11, 21_000.0);
    let e_star = 1.0 / (2.0 * (1.0 - 0.29f64 * 0.29) / 200e9);
    let m = 7850.0 * 4.0 / 3.0 * PI * 0.01f64.powi(3);
    let dt = 1e-8;
    let (f, _tc, _fm, _j) = hertz_force(m, 0.01, e_star, v, dt);
    let mut out = vec![0.0; len];
    modal_response(&modes, Some((&f, dt)), 0.0, t0, len, FS, &mut out);
    out
}

#[allow(clippy::too_many_arguments)]
fn plate_event(
    mat: (f64, f64, f64, f64, f64, f64), // E, nu, rho, alpha, beta, h
    striker: (f64, f64, f64, f64),       // m, r, E, nu
    xs: f64, ys: f64, v: f64, t0: f64, len: usize, raw_impulse: bool,
) -> (Vec<f64>, f64) {
    let (e, nu, rho, al, be, h) = mat;
    let modes = plate_modes(0.4, 0.3, h, e, nu, rho, al, be, xs, ys, 0.13, 0.11, 21_000.0);
    let (sm, sr, se, snu) = striker;
    let e_star = 1.0 / ((1.0 - nu * nu) / e + (1.0 - snu * snu) / se);
    let dt = 2e-8;
    let (f, tc, _fm, j) = hertz_force(sm, sr, e_star, v, dt);
    let mut out = vec![0.0; len];
    if raw_impulse {
        modal_response(&modes, None, j, t0, len, FS, &mut out);
    } else {
        modal_response(&modes, Some((&f, dt)), 0.0, t0, len, FS, &mut out);
    }
    (out, tc)
}

const STEEL: (f64, f64, f64, f64, f64, f64) = (200e9, 0.29, 7850.0, 5.0, 3e-8, 0.003);
const WOOD: (f64, f64, f64, f64, f64, f64) = (1.1e10, 0.25, 750.0, 60.0, 2e-6, 0.01);
const GLASS: (f64, f64, f64, f64, f64, f64) = (6.2e10, 0.20, 2600.0, 1.0, 1e-7, 0.004);
fn steel_ball() -> (f64, f64, f64, f64) {
    (7850.0 * 4.0 / 3.0 * PI * 1e-6, 0.01, 200e9, 0.29)
}
fn rubber_ball() -> (f64, f64, f64, f64) {
    (1100.0 * 4.0 / 3.0 * PI * 8e-6, 0.02, 0.01e9, 0.49)
}

fn normalize(x: &mut [f64], peak: f64) {
    let pk = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    if pk > 0.0 {
        x.iter_mut().for_each(|v| *v *= peak / pk);
    }
}

// ---------------------------------------------------------------- clicks
fn impacts_signal(mat: (f64, f64, f64, f64, f64, f64), n: usize, seed: u64) -> (Vec<f64>, Vec<usize>) {
    let mut rng = Rng::new(seed);
    let mut y = vec![0.0; n];
    let mut onsets = Vec::new();
    for k in 0..4 {
        let t0 = 0.1 + 0.5 * k as f64 + rng.range(0.0, 0.01);
        let (mut e, _) = plate_event(mat, steel_ball(), rng.range(0.05, 0.35), rng.range(0.05, 0.25), rng.range(0.5, 3.0), t0, n, false);
        normalize(&mut e, rng.range(0.2, 0.5));
        // each event ends at next onset (voice ends) -> we instead let tails overlap (physical)
        for (a, b) in y.iter_mut().zip(e.iter()) {
            *a += b;
        }
        onsets.push((t0 * FS).ceil() as usize);
    }
    (y, onsets)
}

fn crackle_signal(n: usize, seed: u64) -> (Vec<f64>, Vec<usize>) {
    let mut rng = Rng::new(seed);
    let mut y = vec![0.0; n];
    let mut onsets = Vec::new();
    let mut t = 0.02;
    // smooth force pulse (sin^2, 0.2 ms) into 3 high-damped modes
    let dt = 1e-6;
    let tau = 0.2e-3;
    let pulse: Vec<f64> = (0..(tau / dt) as usize).map(|i| (PI * i as f64 * dt / tau).sin().powi(2)).collect();
    while t < n as f64 / FS - 0.05 {
        let modes: Vec<Mode> = (0..3)
            .map(|_| Mode { f: rng.range(1500.0, 9000.0), d: rng.range(300.0, 1500.0), g: rng.range(0.3, 1.0) * if rng.uniform() < 0.5 { -1.0 } else { 1.0 } })
            .collect();
        let mut e = vec![0.0; n];
        modal_response(&modes, Some((&pulse, dt)), 0.0, t, n, FS, &mut e);
        let amp = rng.range(0.02, 0.3);
        let pk = e.iter().fold(0.0f64, |m, v| m.max(v.abs())).max(1e-30);
        for (a, b) in y.iter_mut().zip(e.iter()) {
            *a += b * amp / pk;
        }
        onsets.push((t * FS).ceil() as usize);
        t += -rng.uniform().max(1e-9).ln() / 40.0; // Poisson, 40 /s
    }
    (y, onsets)
}

#[derive(Clone, Copy, Debug)]
enum Defect {
    GainStep(f64),
    Skip(usize),
    Spike(f64),
    DcStep(f64),
    Dropout(usize),
    Truncate(f64),
}

fn local_rms(x: &[f64], p: usize, half: usize) -> f64 {
    let a = p.saturating_sub(half);
    let b = (p + half).min(x.len());
    rms(&x[a..b])
}

fn apply_defect(x: &[f64], d: Defect, p: usize, onsets: &[usize]) -> Option<Vec<f64>> {
    let mut y = x.to_vec();
    match d {
        Defect::GainStep(db) => {
            let g = 10f64.powf(db / 20.0);
            y[p..].iter_mut().for_each(|v| *v *= g);
        }
        Defect::Skip(k) => {
            y = [&x[..p], &x[p + k..]].concat();
            y.extend(std::iter::repeat(0.0).take(k));
        }
        Defect::Spike(a) => {
            let r = local_rms(x, p, 480);
            y[p] += a * r;
        }
        Defect::DcStep(c) => {
            let r = local_rms(x, p, 4800);
            y[p..].iter_mut().for_each(|v| *v += c * r);
        }
        Defect::Dropout(k) => {
            y[p..p + k].iter_mut().for_each(|v| *v = 0.0);
        }
        Defect::Truncate(_) => {
            let next = onsets.iter().cloned().find(|&o| o > p).unwrap_or(x.len());
            // zero the remainder of the decaying event until the next onset
            y[p..next].iter_mut().for_each(|v| *v = 0.0);
        }
    }
    Some(y)
}

fn exp_click() {
    println!("== CLICK DETECTION ==");
    let n = 96_000;
    let mut rng = Rng::new(42);
    let mut clean: Vec<(String, Vec<f64>, Vec<usize>)> = Vec::new();
    for f in [100.0, 1000.0, 5000.0, 12000.0, 18000.0] {
        clean.push((format!("sine{}", f), sine(f, 0.5, 0.3, n, FS), vec![]));
    }
    clean.push(("white".into(), white(n, 0.1, &mut rng), vec![]));
    clean.push(("pink".into(), pink(n, 0.1, &mut rng), vec![]));
    clean.push(("chirp".into(), log_chirp(n, 0.5, FS), vec![]));
    let (s, o) = impacts_signal(STEEL, n, 1);
    clean.push(("steel_impacts".into(), s, o));
    let (s, o) = impacts_signal(WOOD, n, 2);
    clean.push(("wood_impacts".into(), s, o));
    let (s, o) = crackle_signal(n, 3);
    clean.push(("crackle".into(), s, o));
    // f32 quantise (engine output format)
    for c in clean.iter_mut() {
        c.1 = to_f32(&c.1);
    }
    let arp = click::ArParams::default();
    let pre = 64;
    let post = arp.block + 256;
    println!("  clean-signal false alarms (events per 2 s; masks = declared onsets [-64, +{}] samples):", post);
    for (name, x, on) in &clean {
        let nv = click::events(&click::naive_detect(x, 4.0, 256), 48);
        let av_raw = click::events(&click::ar_detect(x, &arp), 48);
        let av = click::events(&click::mask(&click::ar_detect(x, &arp), on, pre, post), 48);
        let zr = click::zero_and_repeat_detect(x, 8, 64, -60.0).len();
        if zr > 0 {
            println!("      zero-run/repeat detector false alarms: {zr}");
        }
        let nvm = click::events(&click::mask(&click::naive_detect(x, 4.0, 256), on, pre, post), 48);
        if !av.is_empty() && av.len() < 4 {
            println!("      AR flags at {:?} s", av.iter().map(|&i| (i as f64 / FS * 1000.0).round() / 1000.0).collect::<Vec<_>>());
        }
        println!(
            "    {:<14} naive: {:>4} (masked {:>4})   AR: {:>4} (masked {:>4})",
            name,
            nv.len(),
            nvm.len(),
            av_raw.len(),
            av.len()
        );
    }
    let defects = [
        Defect::GainStep(0.1),
        Defect::GainStep(0.3),
        Defect::GainStep(1.0),
        Defect::GainStep(3.0),
        Defect::Skip(1),
        Defect::Skip(4),
        Defect::Skip(16),
        Defect::Spike(0.5),
        Defect::Spike(1.0),
        Defect::Spike(2.0),
        Defect::Spike(4.0),
        Defect::DcStep(0.01),
        Defect::DcStep(0.03),
        Defect::DcStep(0.1),
        Defect::DcStep(0.3),
        Defect::Dropout(128),
        Defect::Truncate(-30.0),
        Defect::Truncate(-50.0),
        Defect::Truncate(-70.0),
    ];
    println!("  detection (hits/trials, 10 random positions per signal; hit = flag within +-1 ms); columns:");
    println!("    {}", clean.iter().map(|c| c.0.clone()).collect::<Vec<_>>().join(" | "));
    for d in defects {
        let (mut tot, mut hn, mut ha) = (0, 0, 0);
        let mut quiet = 0;
        let mut cells: Vec<String> = Vec::new();
        for (name, x, on) in &clean {
            let (t_before, hn_before, ha_before) = (tot, hn, ha);
            let is_noise = name == "white" || name == "pink";
            let is_impact = !on.is_empty() && name != "crackle";
            match d {
                Defect::Skip(_) if is_noise => {
                    cells.push("-".into());
                    continue;
                }
                Defect::Truncate(_) if !is_impact => {
                    cells.push("-".into());
                    continue;
                }
                _ => {}
            }
            let mut r = Rng::new(1000 + tot as u64);
            for _trial in 0..10 {
                // choose p outside masks
                let p = if let Defect::Truncate(l) = d {
                    // pick an onset, then find where the 10 ms RMS falls l dB below event peak RMS
                    let oi = (r.uniform() * on.len() as f64) as usize % on.len();
                    let o = on[oi];
                    let next = on.get(oi + 1).cloned().unwrap_or(x.len());
                    let fr = 480;
                    let pk = (o..(o + 4800).min(next)).step_by(fr).map(|i| rms(&x[i..(i + fr).min(x.len())])).fold(0.0, f64::max);
                    let mut found = None;
                    let mut i = o + post;
                    while i + fr < next {
                        if rms(&x[i..i + fr]) < pk * 10f64.powf(l / 20.0) {
                            found = Some(i);
                            break;
                        }
                        i += fr;
                    }
                    match found {
                        Some(i) => i,
                        None => continue,
                    }
                } else {
                    let mut found = None;
                    for _ in 0..100_000 {
                        let p = 6000 + (r.uniform() * (n - 12000) as f64) as usize;
                        if on.iter().all(|&o| p + 4000 < o || p > o + post + 500) {
                            found = Some(p);
                            break;
                        }
                    }
                    match found {
                        Some(p) => p,
                        None => continue,
                    }
                };
                let y = match apply_defect(x, d, p, on) {
                    Some(y) => to_f32(&y),
                    None => continue,
                };
                // only count trials where the signal is active (local RMS >= -60 dBFS)
                if db20(local_rms(x, p, 480)) < -80.0 {
                    quiet += 1;
                    continue;
                }
                tot += 1;
                let hit = |fl: &[usize]| fl.iter().any(|&f| f + 48 >= p && f <= p + 48);
                let nf = click::mask(&click::naive_detect(&y, 4.0, 256), on, pre, post);
                let mut af = click::mask(&click::ar_detect(&y, &arp), on, pre, post);
                af.extend(click::zero_and_repeat_detect(&y, 8, 64, -60.0));
                if hit(&nf) {
                    hn += 1;
                }
                if hit(&af) {
                    ha += 1;
                }
            }
            cells.push(format!("AR {}/{} nv {}", ha - ha_before, tot - t_before, hn - hn_before));
        }
        println!(
            "    {:<14} all (n={}, skipped quiet {}): naive {:>5.1}% AR+zero-run {:>5.1}% || {}",
            format!("{:?}", d),
            tot,
            quiet,
            100.0 * hn as f64 / tot.max(1) as f64,
            100.0 * ha as f64 / tot.max(1) as f64,
            cells.join(" | ")
        );
    }
    // cost
    let x = &clean[6].1;
    let t = std::time::Instant::now();
    let _ = click::ar_detect(x, &arp);
    println!("  AR(32) detector cost: {:.0} ns/sample (f64 scalar)", t.elapsed().as_secs_f64() * 1e9 / x.len() as f64);
}

// ---------------------------------------------------------------- decay
fn exp_decay() {
    println!("== DECAY (octave-band T30 via zero-phase FFT filter + Schroeder) ==");
    let n = 48_000 * 6;
    let bands = [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0];
    for eta in [0.001, 0.01, 0.05, 0.1] {
        // 3 modes per octave at 0.8, 1.0, 1.2 x fc; T60 = 2.2/(eta f) => d = 6.908/T60
        let mut modes = Vec::new();
        for &fc in &bands {
            for (r, g) in [(0.8, 0.7), (1.0, 1.0), (1.2, 0.5)] {
                let f: f64 = fc * r;
                let t60 = 2.2 / (eta * f);
                modes.push(Mode { f, d: 6.908 / t60, g });
            }
        }
        let mut y = vec![0.0; n];
        modal_response(&modes, None, 1.0, 0.01, n, FS, &mut y);
        normalize(&mut y, 0.5);
        let mut rng = Rng::new(9);
        let mut line = format!("  eta={eta:<5}");
        for &fc in &bands {
            // analytic EDC of the band's modes (incoherent sum): sum g^2/(4d) e^{-2 d t}
            let bm: Vec<&Mode> = modes.iter().filter(|m| m.f > fc / 2f64.sqrt() && m.f < fc * 2f64.sqrt()).collect();
            let edc: Vec<f64> = (0..n).map(|i| {
                let t = i as f64 / FS;
                bm.iter().map(|m| m.g * m.g / (4.0 * m.d) * (-2.0 * m.d * t).exp()).sum::<f64>()
            }).collect();
            let e0 = edc[0];
            let edc_db: Vec<f64> = edc.iter().map(|v| db10(v / e0)).collect();
            let truth = t_from_edc(&edc_db, FS, -5.0, -35.0).unwrap_or(f64::NAN);
            let from = (0.01 * FS) as usize;
            let meas = band_t(&y, fc, FS, from, false, false).unwrap_or(f64::NAN);
            // noise floor -60 dB re peak (white)
            let yn: Vec<f64> = y.iter().map(|v| v + 0.5e-3 * rng.gauss()).collect();
            let m_n = band_t(&yn, fc, FS, from, false, false).unwrap_or(f64::NAN);
            let m_nc = band_t(&yn, fc, FS, from, true, false).unwrap_or(f64::NAN);
            let m_nc20 = band_t(&yn, fc, FS, from, true, true).unwrap_or(f64::NAN);
            line += &format!(
                " | {fc}: true {:.3}s clean {:+.1}% noisy {:+.1}% comp {:+.1}% T20c {:+.1}%",
                truth,
                100.0 * (meas / truth - 1.0),
                100.0 * (m_n / truth - 1.0),
                100.0 * (m_nc / truth - 1.0),
                100.0 * (m_nc20 / truth - 1.0)
            );
        }
        println!("{line}");
    }
}

// ---------------------------------------------------------------- features
fn exp_features() {
    println!("== SPECTRAL FEATURES ==");
    let mut rng = Rng::new(5);
    let w = white(96_000, 0.1, &mut rng);
    let (_, _, f1) = spectral_feats(&w, FS, 4096, false, 50.0, 16_000.0);
    let (_, _, f2) = spectral_feats(&w, FS, 4096, true, 50.0, 16_000.0);
    let s = sine(1000.0, 0.5, 0.0, 96_000, FS);
    let (_, _, f3) = spectral_feats(&s, FS, 4096, true, 50.0, 16_000.0);
    let pk = pink(96_000, 0.1, &mut rng);
    let (_, _, f4) = spectral_feats(&pk, FS, 4096, true, 50.0, 16_000.0);
    println!(
        "  flatness: white single-periodogram {:.3} (theory e^-gamma = 0.561), white Welch(2 s) {:.3}, pink Welch {:.3}, 1 kHz sine {:.2e}",
        f1, f2, f4, f3
    );
    let len = 48_000;
    println!("  impacts (plate 0.4x0.3 m, strike (0.2,0.15) obs (0.13,0.11), v=2 m/s):");
    let cases: Vec<(&str, (f64, f64, f64, f64, f64, f64), (f64, f64, f64, f64), bool)> = vec![
        ("steel/steel-ball raw impulse", STEEL, steel_ball(), true),
        ("steel/steel-ball Hertz", STEEL, steel_ball(), false),
        ("glass/steel-ball Hertz", GLASS, steel_ball(), false),
        ("wood/steel-ball Hertz", WOOD, steel_ball(), false),
        ("wood/rubber-ball Hertz", WOOD, rubber_ball(), false),
    ];
    for (name, mat, st, raw) in cases {
        let (mut y, tc) = plate_event(mat, st, 0.2, 0.15, 2.0, 0.0, len, raw);
        normalize(&mut y, 0.5);
        let at = attack_time(&y, FS);
        let hf = onset_hf_ratio_db(&y, FS, 10_000.0, 0.002);
        let (c0, r0, fl0) = spectral_feats(&y[0..4096], FS, 4096, false, 50.0, 20_000.0);
        let (c1, _, fl1) = spectral_feats(&y[9600..9600 + 4096], FS, 4096, false, 50.0, 20_000.0);
        let (hfrac, np) = harmonic_fraction(&y[..32768], FS, 0.03);
        let dc = y.iter().sum::<f64>() / y.len() as f64;
        println!(
            "    {:<30} tc {:>7.1} us | attack(10-90%) {:>6.3} ms | E>10k in first 2 ms {:>6.1} dB | centroid 0-85ms {:>6.0} Hz -> 200-285ms {:>6.0} Hz | roll95 {:>6.0} Hz | flat {:.1e}->{:.1e} | harmonic-frac {:.2} ({} peaks) | DC {:.1e}",
            name, tc * 1e6, at * 1e3, hf, c0, c1, r0, fl0, fl1, hfrac, np, dc
        );
    }
    // uniform damping ("naive procedural") vs Rayleigh: centroid drift
    let mut modes = plate_modes(0.4, 0.3, 0.003, 200e9, 0.29, 7850.0, 5.0, 3e-8, 0.2, 0.15, 0.13, 0.11, 21_000.0);
    let mean_d = modes.iter().map(|m| m.d).sum::<f64>() / modes.len() as f64;
    for m in modes.iter_mut() {
        m.d = mean_d;
    }
    let mut y = vec![0.0; len];
    let dt = 1e-8;
    let e_star = 1.0 / (2.0 * (1.0 - 0.29f64 * 0.29) / 200e9);
    let (f, _, _, _) = hertz_force(steel_ball().0, 0.01, e_star, 2.0, dt);
    modal_response(&modes, Some((&f, dt)), 0.0, 0.0, len, FS, &mut y);
    normalize(&mut y, 0.5);
    let (c0, _, _) = spectral_feats(&y[0..4096], FS, 4096, false, 50.0, 20_000.0);
    let (c1, _, _) = spectral_feats(&y[9600..9600 + 4096], FS, 4096, false, 50.0, 20_000.0);
    println!("    steel, UNIFORM damping d={:.2}/s (naive)  centroid 0-85ms {:.0} Hz -> 200-285ms {:.0} Hz", mean_d, c0, c1);
    // harmonic tone (beep) and free-free beam ratios
    let mut h = vec![0.0; 32768];
    let hm: Vec<Mode> = (1..=10).map(|k| Mode { f: 440.0 * k as f64, d: 3.0 + k as f64, g: 1.0 / k as f64 }).collect();
    modal_response(&hm, None, 1.0, 0.0, 32768, FS, &mut h);
    let (hf_h, np_h) = harmonic_fraction(&h, FS, 0.03);
    let beam = [1.0, 2.7565, 5.4039, 8.9330, 13.3443, 18.6379];
    let bm: Vec<Mode> = beam.iter().map(|r| Mode { f: 300.0 * r, d: 4.0, g: 1.0 }).collect();
    let mut b = vec![0.0; 32768];
    modal_response(&bm, None, 1.0, 0.0, 32768, FS, &mut b);
    let (hf_b, np_b) = harmonic_fraction(&b, FS, 0.03);
    println!("    harmonic-frac: 10-harmonic tone {:.2} ({} peaks); free-free beam modes {:.2} ({} peaks)", hf_h, np_h, hf_b, np_b);
}

// ---------------------------------------------------------------- repetition
fn exp_repetition() {
    println!("== REPETITION DISTANCE (1/3-oct x 10 ms frames, first 300 ms, floor -60 dB) ==");
    let len = 24_000;
    let spec = |y: &[f64]| third_octave_spectrogram(y, FS, 1024, 480, 30);
    let base = plate_event(STEEL, steel_ball(), 0.2, 0.15, 2.0, 0.0, len, false).0;
    let sb = spec(&base);
    let again = plate_event(STEEL, steel_ball(), 0.2, 0.15, 2.0, 0.0, len, false).0;
    println!("  identical physics input: D = {:.3} dB, bit-identical: {}", rep_distance(&sb, &spec(&again), 60.0), base == again);
    let mut rng = Rng::new(77);
    let mut stats = |label: &str, f: &mut dyn FnMut(&mut Rng) -> Vec<f64>| {
        let mut ds = Vec::new();
        let mut dsh = Vec::new();
        for _ in 0..12 {
            let sp = spec(&f(&mut rng));
            ds.push(rep_distance(&sb, &sp, 60.0));
            dsh.push(rep_distance_shape(&sb, &sp, 60.0).0);
        }
        ds.sort_by(|a, b| a.partial_cmp(b).unwrap());
        dsh.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!("  {:<46} D min {:.2} / median {:.2} / max {:.2} dB | D_shape min {:.2} / median {:.2} / max {:.2} dB", label, ds[0], ds[6], ds[11], dsh[0], dsh[6], dsh[11]);
    };
    stats("gain jitter +-1 dB only", &mut |r| {
        let g = 10f64.powf(r.range(-1.0, 1.0) / 20.0);
        base.iter().map(|v| v * g).collect()
    });
    stats("pitch jitter +-1 % only (all modes scaled)", &mut |r| {
        let s = 1.0 + r.range(-0.01, 0.01);
        let mut modes = plate_modes(0.4, 0.3, 0.003, 200e9, 0.29, 7850.0, 5.0, 3e-8, 0.2, 0.15, 0.13, 0.11, 21_000.0);
        modes.iter_mut().for_each(|m| m.f *= s);
        let e_star = 1.0 / (2.0 * (1.0 - 0.29f64 * 0.29) / 200e9);
        let (f, _, _, _) = hertz_force(steel_ball().0, 0.01, e_star, 2.0, 1e-8);
        let mut y = vec![0.0; len];
        modal_response(&modes, Some((&f, 1e-8)), 0.0, 0.0, len, FS, &mut y);
        y
    });
    stats("strike point moved 1 cm (random direction)", &mut |r| {
        let a = r.range(0.0, 2.0 * PI);
        plate_event(STEEL, steel_ball(), 0.2 + 0.01 * a.cos(), 0.15 + 0.01 * a.sin(), 2.0, 0.0, len, false).0
    });
    stats("strike point moved 5 cm", &mut |r| {
        let a = r.range(0.0, 2.0 * PI);
        plate_event(STEEL, steel_ball(), 0.2 + 0.05 * a.cos(), 0.15 + 0.05 * a.sin(), 2.0, 0.0, len, false).0
    });
    stats("random strike point on plate", &mut |r| {
        plate_event(STEEL, steel_ball(), r.range(0.02, 0.38), r.range(0.02, 0.28), 2.0, 0.0, len, false).0
    });
    stats("velocity x U(0.8,1.25) same point", &mut |r| {
        plate_event(STEEL, steel_ball(), 0.2, 0.15, 2.0 * r.range(0.8, 1.25), 0.0, len, false).0
    });
}

// ---------------------------------------------------------------- zipper
fn exp_zipper() {
    println!("== ZIPPER NOISE (1 kHz, -6 dBFS, gain 0 -> -20 dB over 200 ms, block 128) ==");
    let n = 9600;
    let x = sine(1000.0, 0.5, 0.0, n, FS);
    let gdb = |i: usize| -20.0 * i as f64 / n as f64;
    let g = |db: f64| 10f64.powf(db / 20.0);
    let stepped: Vec<f64> = (0..n).map(|i| x[i] * g(gdb(i / 128 * 128))).collect();
    let lin_in_block: Vec<f64> = (0..n)
        .map(|i| {
            let b0 = i / 128 * 128;
            let (g0, g1) = (g(gdb(b0)), g(gdb(b0 + 128)));
            x[i] * (g0 + (g1 - g0) * (i - b0) as f64 / 128.0)
        })
        .collect();
    let exact: Vec<f64> = (0..n).map(|i| x[i] * g(gdb(i))).collect();
    let fb = FS / 128.0;
    for (name, y) in [("block-stepped", &stepped), ("per-sample linear within block", &lin_in_block), ("per-sample exact", &exact)] {
        println!("  {:<32} sidebands at 1k +- k*375 Hz (k=1..10): {:+.1} dB re carrier", name, sideband_db(y, FS, 1000.0, fb, 10));
    }
}

// ---------------------------------------------------------------- aliasing
fn exp_alias() {
    println!("== ALIASING ==");
    let n = 65_536;
    let f0 = 1661.3;
    let naive: Vec<f64> = (0..n).map(|i| 2.0 * ((f0 * i as f64 / FS).fract()) - 1.0).collect();
    let kmax = (0.5 * FS / f0) as usize;
    let additive: Vec<f64> = (0..n)
        .map(|i| {
            let t = i as f64 / FS;
            -(2.0 / PI) * (1..=kmax).map(|k| (2.0 * PI * k as f64 * f0 * t).sin() / k as f64).sum::<f64>()
        })
        .collect();
    // PolyBLEP saw
    let dtp = f0 / FS;
    let poly = |t: f64| -> f64 {
        if t < dtp {
            let t = t / dtp;
            t + t - t * t - 1.0
        } else if t > 1.0 - dtp {
            let t = (t - 1.0) / dtp;
            t * t + t + t + 1.0
        } else {
            0.0
        }
    };
    let blep: Vec<f64> = (0..n)
        .map(|i| {
            let ph = (f0 * i as f64 / FS).fract();
            2.0 * ph - 1.0 - poly(ph)
        })
        .collect();
    println!("  saw f0={f0} Hz: naive {:.1} dB, PolyBLEP {:.1} dB, additive {:.1} dB (alias energy re total)",
        alias_ratio_db(&naive, FS, f0), alias_ratio_db(&blep, FS, f0), alias_ratio_db(&additive, FS, f0));
    // hard clip of a 7.1 kHz sine, at 1x and with 8x oversampling (FFT-ideal resampling)
    let fsine = 7100.3;
    let x: Vec<f64> = (0..n).map(|i| 2.0 * (2.0 * PI * fsine * i as f64 / FS).sin()).collect();
    let clip1: Vec<f64> = x.iter().map(|v| v.clamp(-1.0, 1.0)).collect();
    let up = 8;
    let xo: Vec<f64> = (0..n * up).map(|i| (2.0 * (2.0 * PI * fsine * i as f64 / (FS * up as f64)).sin()).clamp(-1.0, 1.0)).collect();
    let dec = fft_lowpass_decimate(&xo, up);
    println!("  hard clip of 7.1 kHz sine (+6 dB over FS): at 48 kHz {:.1} dB, 8x oversampled+ideal decimation {:.1} dB",
        alias_ratio_db(&clip1, FS, fsine), alias_ratio_db(&dec, FS, fsine));
}

fn fft_lowpass_decimate(x: &[f64], up: usize) -> Vec<f64> {
    let n = x.len().next_power_of_two();
    let mut re = vec![0.0; n];
    let mut im = vec![0.0; n];
    re[..x.len()].copy_from_slice(x);
    fft(&mut re, &mut im, false);
    let cut = n / (2 * up);
    for k in 0..n {
        let kk = if k <= n / 2 { k } else { n - k };
        if kk >= cut {
            re[k] = 0.0;
            im[k] = 0.0;
        }
    }
    fft(&mut re, &mut im, true);
    re.iter().step_by(up).take(x.len() / up).cloned().collect()
}

// ---------------------------------------------------------------- determinism
fn exp_determinism() {
    println!("== DETERMINISM ==");
    let len = 4800;
    let mut rng = Rng::new(11);
    let voices: Vec<Vec<f32>> = (0..64)
        .map(|_| {
            let modes: Vec<Mode> = (0..8).map(|_| Mode { f: rng.range(100.0, 8000.0), d: rng.range(2.0, 50.0), g: rng.range(-1.0, 1.0) }).collect();
            let mut y = vec![0.0; len];
            modal_response(&modes, None, 0.01, 0.0, len, FS, &mut y);
            y.iter().map(|&v| v as f32).collect()
        })
        .collect();
    let mix = |order: &[usize]| -> Vec<f32> {
        let mut bus = vec![0.0f32; len];
        for &v in order {
            for (b, s) in bus.iter_mut().zip(voices[v].iter()) {
                *b += *s;
            }
        }
        bus
    };
    let fwd: Vec<usize> = (0..64).collect();
    let rev: Vec<usize> = (0..64).rev().collect();
    let a = mix(&fwd);
    let b = mix(&fwd);
    let c = mix(&rev);
    let maxdiff = a.iter().zip(c.iter()).map(|(x, y)| (x - y).abs()).fold(0.0f32, f32::max);
    println!(
        "  same order twice: hash {:016x} == {:016x}: {}; reversed order hash {:016x} (equal: {}), max |diff| = {:.2e} ({} of {} samples differ)",
        hash_f32(&a), hash_f32(&b), hash_f32(&a) == hash_f32(&b), hash_f32(&c), hash_f32(&a) == hash_f32(&c), maxdiff,
        a.iter().zip(c.iter()).filter(|(x, y)| x.to_bits() != y.to_bits()).count(), len
    );
}

// ---------------------------------------------------------------- wav QA demo
fn exp_wav(files: &[String]) {
    println!("== QA on WAV files ==");
    for f in files {
        let (ch, fs) = match wav::read_wav(f) {
            Ok(v) => v,
            Err(e) => {
                println!("  {f}: ERROR {e}");
                continue;
            }
        };
        let fsf = fs as f64;
        let x = &ch[0];
        let n = x.len();
        let sp = x.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let tp = true_peak(x, &TP_ITU, 0, true);
        let dc = x.iter().sum::<f64>() / n as f64;
        let mm = max_momentary(x, fsf);
        // onset: first sample above -40 dB re peak
        let on = x.iter().position(|v| v.abs() > sp * 0.01).unwrap_or(0);
        let seg = &x[on.saturating_sub(48)..];
        let at = attack_time(seg, fsf);
        let hf = onset_hf_ratio_db(&x[on.saturating_sub(4)..], fsf, 10_000.0, 0.002);
        let arp = click::ArParams::default();
        let fl = click::events(&click::mask(&click::ar_detect(x, &arp), &[on], 64, arp.block + 256), 48);
        let fln = click::events(&click::naive_detect(x, 4.0, 256), 48);
        let last = x.iter().rposition(|v| v.abs() > 0.0).unwrap_or(0);
        let tail_db = db20(rms(&x[last.saturating_sub(480)..=last]) / sp);
        let mut t30s = String::new();
        for fc in [250.0, 500.0, 1000.0, 2000.0, 4000.0] {
            match band_t(x, fc, fsf, on, true, false) {
                Some(t) => t30s += &format!(" {fc}:{t:.3}s"),
                None => t30s += &format!(" {fc}:n/a"),
            }
        }
        println!(
            "  {} | fs {} ch {} len {:.2}s | sample pk {:.2} dBFS, TP {:.2} dBTP | DC {:.1e} | Mmax {:.1} LUFS | attack {:.3} ms | E>10k first 2ms {:.1} dB | AR clicks (onset-masked) {} | naive flags {} | last 10 ms before end {:.1} dB re pk | T30{}",
            f.rsplit('/').next().unwrap(), fs, ch.len(), n as f64 / fsf, db20(sp), db20(tp), dc, mm, at * 1e3, hf, fl.len(), fln.len(), tail_db, t30s
        );
    }
}

// ---------------------------------------------------------------- loudness vs velocity
fn exp_velocity() {
    println!("== EVENT LOUDNESS vs IMPACT VELOCITY (unnormalised renders, max-momentary LUFS re arbitrary scale) ==");
    for (name, mat, st) in [("steel plate/steel ball", STEEL, steel_ball()), ("wood plate/steel ball", WOOD, steel_ball()), ("wood plate/rubber ball", WOOD, rubber_ball())] {
        let mut prev: Option<f64> = None;
        let mut line = format!("  {name:<24}");
        for v in [0.5, 1.0, 2.0, 4.0, 8.0] {
            let (y, tc) = plate_event(mat, st, 0.2, 0.15, v, 0.0, 48_000, false);
            let y: Vec<f64> = y.iter().map(|x| x * 1e-3).collect();
            let l = max_momentary(&y, FS);
            match prev {
                Some(p) => line += &format!(" | v={v}: {:+.2} LU/doubling (tc {:.0} us)", l - p, tc * 1e6),
                None => line += &format!(" | v={v}: tc {:.0} us", tc * 1e6),
            }
            prev = Some(l);
        }
        println!("{line}");
    }
}
