//! Test-signal generators. These are *reference stimuli for the QA prototype*, not engine synthesis.
use crate::dsp::Rng;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug)]
pub struct Mode {
    pub f: f64, // Hz (damped frequency)
    pub d: f64, // amplitude decay rate, 1/s
    pub g: f64, // gain (participation at strike point x output weight)
}

/// Hertz sphere-on-flat impact, integrated with RK4 at dt.
/// Returns (force samples at spacing dt, contact time, peak force, impulse).
/// m: striker mass (kg), r: striker radius (m), e_star: effective modulus (Pa), v: approach speed.
pub fn hertz_force(m: f64, r: f64, e_star: f64, v: f64, dt: f64) -> (Vec<f64>, f64, f64, f64) {
    let k = 4.0 / 3.0 * e_star * r.sqrt();
    let f = |d: f64| if d > 0.0 { k * d.powf(1.5) } else { 0.0 };
    let (mut d, mut u) = (0.0f64, v);
    let mut out = Vec::new();
    let mut t = 0.0;
    let mut fmax = 0.0f64;
    let mut imp = 0.0;
    loop {
        let fc = f(d);
        out.push(fc);
        fmax = fmax.max(fc);
        // RK4 on (d, u): d' = u, u' = -f(d)/m
        let a1 = (u, -f(d) / m);
        let a2 = (u + 0.5 * dt * a1.1, -f(d + 0.5 * dt * a1.0) / m);
        let a3 = (u + 0.5 * dt * a2.1, -f(d + 0.5 * dt * a2.0) / m);
        let a4 = (u + dt * a3.1, -f(d + dt * a3.0) / m);
        d += dt / 6.0 * (a1.0 + 2.0 * a2.0 + 2.0 * a3.0 + a4.0);
        u += dt / 6.0 * (a1.1 + 2.0 * a2.1 + 2.0 * a3.1 + a4.1);
        t += dt;
        imp += fc * dt;
        if d <= 0.0 && t > dt {
            break;
        }
        if t > 1.0 {
            break;
        }
    }
    (out, t, fmax, imp)
}

/// Exact sampled response (velocity) of a set of modes to a continuous force pulse given at
/// spacing `dt`. Each mode: q'' + 2 d q' + w0^2 q = g F(t). Output y(t) = sum q_dot(t).
/// No aliasing from the excitation: the pulse is integrated analytically per mode.
/// If `force` is None, an ideal impulse of strength `impulse` is used (the "raw impulse" error).
pub fn modal_response(
    modes: &[Mode],
    force: Option<(&[f64], f64)>,
    impulse: f64,
    t0: f64,
    len: usize,
    fs: f64,
    out: &mut [f64],
) {
    assert!(out.len() >= len);
    for md in modes {
        if md.f >= 0.45 * fs {
            continue; // cull modes near/above Nyquist (would alias)
        }
        let w = 2.0 * PI * md.f;
        let s_re = -md.d;
        let s_im = w;
        // C(t) = int_0^t F(u) e^{-s u} du, piecewise via cumulative sum.
        let mut cum: Vec<(f64, f64)> = Vec::new();
        let (mut cr, mut ci) = (0.0, 0.0);
        let (fvec, dt) = match force {
            Some((fv, dt)) => (fv, dt),
            None => (&[][..], 1.0),
        };
        for (i, &fv) in fvec.iter().enumerate() {
            let u = (i as f64 + 0.5) * dt;
            let e = (md.d * u).exp(); // e^{-s u} = e^{d u} e^{-j w u}
            cr += fv * e * (w * u).cos() * dt;
            ci += fv * e * (-(w * u).sin()) * dt;
            cum.push((cr, ci));
        }
        let tau = fvec.len() as f64 * dt;
        let start = (t0 * fs).ceil() as usize;
        // e^{s t} by complex recursion (f64; drift negligible over seconds)
        let t_first = start as f64 / fs - t0;
        let e0 = (s_re * t_first).exp();
        let (mut er, mut ei) = (e0 * (w * t_first).cos(), e0 * (w * t_first).sin());
        let es = (s_re / fs).exp();
        let (sr, si) = (es * (w / fs).cos(), es * (w / fs).sin());
        for n in start..len {
            let t = n as f64 / fs - t0;
            let (cur_r, cur_i) = (er, ei);
            let nr = er * sr - ei * si;
            ei = er * si + ei * sr;
            er = nr;
            if t < 0.0 {
                continue;
            }
            if e0 * (s_re * (t - t_first)).exp() < 1e-12 && t > tau {
                break; // below -240 dB re initial: stop
            }
            let (c_re, c_im) = if force.is_some() {
                if t >= tau {
                    (cr, ci)
                } else {
                    let idx = ((t / dt) as usize).min(cum.len().saturating_sub(1));
                    if cum.is_empty() { (0.0, 0.0) } else { cum[idx] }
                }
            } else {
                (impulse, 0.0)
            };
            // q_dot = Im[(s/w) e^{s t} C]  (F term vanishes, F real)
            // z = s * e^{st} * C
            let (pr, pi) = (s_re * cur_r - s_im * cur_i, s_re * cur_i + s_im * cur_r);
            let zi = pr * c_im + pi * c_re;
            out[n] += md.g * zi / w;
        }
    }
}

/// Simply supported rectangular plate modes (Kirchhoff), Rayleigh damping (alpha, beta).
/// Strike point (xs, ys), observation weight point (xo, yo).
#[allow(clippy::too_many_arguments)]
pub fn plate_modes(
    a: f64, b: f64, h: f64, e: f64, nu: f64, rho: f64, alpha: f64, beta: f64,
    xs: f64, ys: f64, xo: f64, yo: f64, fmax: f64,
) -> Vec<Mode> {
    let dd = e * h.powi(3) / (12.0 * (1.0 - nu * nu));
    let c = (PI / 2.0) * (dd / (rho * h)).sqrt();
    let mut v = Vec::new();
    for m in 1..200 {
        for n in 1..200 {
            let f = c * ((m as f64 / a).powi(2) + (n as f64 / b).powi(2));
            if f > fmax {
                break;
            }
            let w = 2.0 * PI * f;
            let d = 0.5 * (alpha + beta * w * w);
            let phi_s = (m as f64 * PI * xs / a).sin() * (n as f64 * PI * ys / b).sin();
            let phi_o = (m as f64 * PI * xo / a).sin() * (n as f64 * PI * yo / b).sin();
            // modal mass of SS plate = rho h a b / 4 -> normalise participation
            let g = phi_s * phi_o / (rho * h * a * b / 4.0);
            v.push(Mode { f, d, g });
        }
    }
    v
}

pub fn sine(f: f64, amp: f64, phase: f64, n: usize, fs: f64) -> Vec<f64> {
    (0..n).map(|i| amp * (2.0 * PI * f * i as f64 / fs + phase).sin()).collect()
}

pub fn white(n: usize, sigma: f64, rng: &mut Rng) -> Vec<f64> {
    (0..n).map(|_| sigma * rng.gauss()).collect()
}

/// Pink-ish noise by FFT shaping (1/sqrt(f) amplitude), normalised to rms.
pub fn pink(n: usize, rms_target: f64, rng: &mut Rng) -> Vec<f64> {
    let nf = n.next_power_of_two();
    let mut re: Vec<f64> = (0..nf).map(|_| rng.gauss()).collect();
    let mut im = vec![0.0; nf];
    crate::dsp::fft(&mut re, &mut im, false);
    for k in 0..nf {
        let kk = if k <= nf / 2 { k } else { nf - k };
        let g = if kk == 0 { 0.0 } else { 1.0 / (kk as f64).sqrt() };
        re[k] *= g;
        im[k] *= g;
    }
    crate::dsp::fft(&mut re, &mut im, true);
    re.truncate(n);
    let r = crate::dsp::rms(&re);
    re.iter().map(|v| v * rms_target / r).collect()
}

/// Exponential sine sweep 20 Hz -> 20 kHz.
pub fn log_chirp(n: usize, amp: f64, fs: f64) -> Vec<f64> {
    let (f1, f2) = (20.0f64, 20_000.0f64);
    let tt = n as f64 / fs;
    let k = (f2 / f1).ln();
    (0..n)
        .map(|i| {
            let t = i as f64 / fs;
            amp * (2.0 * PI * f1 * tt / k * ((t / tt * k).exp() - 1.0)).sin()
        })
        .collect()
}
