//! Source-synthesis prototype: physically driven modal impacts, acceleration noise, statistical
//! high-frequency continuum, many-impact granular scene, resonator-bank benchmark, f32 precision test.
mod dsp;
use dsp::*;
use std::f64::consts::PI;

const RHO_AIR: f64 = 1.204;
const C_AIR: f64 = 343.0;
const FULL_SCALE_PA: f64 = 20.0; // 1.0 in the float WAV == 20 Pa at 1 m (120 dB SPL peak)
const KAPPA: f64 = 1.5; // compact-sphere dipole factor (displaced + added mass)
const COS_RMS: f64 = 0.577_350_269; // 1/sqrt(3): rms of cos(theta) over the sphere
/// v2: apply the exact rigid-sphere dipole radiation filter (v1 used the compact limit only).
const SPHERE_FILTER: bool = true;

#[derive(Clone, Copy)]
struct Mat { e: f64, nu: f64, rho: f64 }
const GRANITE: Mat = Mat { e: 50e9, nu: 0.25, rho: 2700.0 };
const STEEL: Mat = Mat { e: 200e9, nu: 0.29, rho: 7850.0 };
const GLASS: Mat = Mat { e: 72e9, nu: 0.22, rho: 2520.0 };
// oak struck on its wide face: contact governed by the radial modulus E_R = 0.154 E_L (Wood Handbook ratio)
const OAK_FACE: Mat = Mat { e: 0.154 * 11e9, nu: 0.35, rho: 750.0 };

struct Modes { f: Vec<f64>, d: Vec<f64>, p: Vec<f64>, pre: Vec<f64>, pim: Vec<f64>, gains: Vec<Vec<f64>> }

fn load_modes(path: &str) -> Modes {
    let txt = std::fs::read_to_string(path).expect(path);
    let mut m = Modes { f: vec![], d: vec![], p: vec![], pre: vec![], pim: vec![], gains: vec![] };
    for line in txt.lines() {
        if line.starts_with('#') || line.trim().is_empty() { continue; }
        let v: Vec<f64> = line.split_whitespace().map(|s| s.parse().unwrap()).collect();
        m.f.push(v[0]); m.d.push(v[1]); m.p.push(v[2]); m.pre.push(v[3]); m.pim.push(v[4]);
        if m.gains.is_empty() { m.gains = vec![vec![]; v.len() - 5]; }
        for (i, g) in v[5..].iter().enumerate() { m.gains[i].push(*g); }
    }
    m
}

fn load_matrix(path: &str) -> Vec<Vec<f64>> {
    std::fs::read_to_string(path).expect(path).lines().filter(|l| !l.trim().is_empty())
        .map(|l| l.split_whitespace().map(|s| s.parse().unwrap()).collect()).collect()
}

/// |F^(omega)| of an oversampled pulse (direct DFT at one frequency).
fn pulse_spectrum(f_os: &[f64], freq: f64) -> f64 {
    let dt = 1.0 / (FS * OS as f64);
    let (mut re, mut im) = (0.0, 0.0);
    for (i, v) in f_os.iter().enumerate() {
        let ph = 2.0 * PI * freq * i as f64 * dt;
        re += v * ph.cos() * dt; im -= v * ph.sin() * dt;
    }
    (re * re + im * im).sqrt()
}

struct Contact { f48: Vec<f64>, dfos: Vec<f64>, tau: f64, impulse: f64, fos: Vec<f64> }

/// Band-limited 48 kHz jerk signal (dF/dt) for the acceleration noise of a body of radius `a`:
/// exact rigid-sphere dipole radiation filter at the oversampled rate, then FIR decimation.
fn accel48(c: &Contact, a: f64, lp: &[f64]) -> Vec<f64> {
    bandlimit_decimate(&sphere_dipole_filter_os(&c.dfos, a, C_AIR), lp)
}

struct Target<'a> { m: f64, f: &'a [f64], d: &'a [f64], g: &'a [f64] }

fn contact(m_eff: f64, r_eff: f64, es: f64, v: f64, lp: &[f64]) -> Contact {
    let (fos, tau) = hertz_pulse(m_eff, r_eff, es, v);
    finish_contact(fos, tau, lp)
}

/// Two-way coupled contact (striker mass m_s against a modal target). Returns the contact plus an
/// energy-balance record (KE_in, KE_out, E_vib, E_rigid).
fn contact_coupled(m_s: f64, r_eff: f64, es: f64, v: f64, tg: &Target, lp: &[f64]) -> (Contact, [f64; 4]) {
    let cc = hertz_coupled(m_s, r_eff, es, v, tg.m, tg.f, tg.d, tg.g);
    let bal = [0.5 * m_s * v * v, 0.5 * m_s * cc.v_out * cc.v_out, cc.e_vib, cc.e_rigid];
    (finish_contact(cc.force, cc.tau, lp), bal)
}

fn finish_contact(fos: Vec<f64>, tau: f64, lp: &[f64]) -> Contact {
    let dt = 1.0 / (FS * OS as f64);
    let impulse: f64 = fos.iter().sum::<f64>() * dt;
    let mut dfos = vec![0.0; fos.len()];
    for i in 1..fos.len() - 1 { dfos[i] = (fos[i + 1] - fos[i - 1]) / (2.0 * dt); }
    let f48 = bandlimit_decimate(&fos, lp);
    Contact { f48, dfos, tau, impulse, fos }
}

/// Far-field pressure (Pa at 1 m, rms over directions) of a compact rigid body's acceleration noise,
/// for a force-derivative signal dF/dt [N/s] acting on a body of volume V and mass m.
fn accel_noise_scale(volume: f64, mass: f64) -> f64 {
    KAPPA * RHO_AIR * volume / (4.0 * PI * 1.0 * C_AIR) / mass * COS_RMS
}

struct ImpactOpts { impulse_only: bool, accel_noise: bool, continuum: bool, coupled: bool, dur: f64 }

#[allow(clippy::too_many_arguments)]
fn render_impact(m: &Modes, strike: usize, obj_mat: Mat, obj_mass: f64, striker: Mat, r_s: f64, v: f64,
                 o: &ImpactOpts, lp: &[f64], log: &mut String) -> Vec<f32> {
    let n = (o.dur * FS) as usize;
    let m_s = striker.rho * 4.0 / 3.0 * PI * r_s.powi(3);
    let v_s = m_s / striker.rho;
    let m_eff = m_s * obj_mass / (m_s + obj_mass);
    let es = e_star(obj_mat.e, obj_mat.nu, striker.e, striker.nu);
    let g = &m.gains[strike];
    let (c, bal) = if o.coupled {
        contact_coupled(m_s, r_s, es, v, &Target { m: obj_mass, f: &m.f, d: &m.d, g }, lp)
    } else {
        (contact(m_eff, r_s, es, v, lp), [0.5 * m_s * v * v, f64::NAN, f64::NAN, f64::NAN])
    };
    // excitation signal at 48 kHz
    let x: Vec<f64> = if o.impulse_only {
        let mut x = vec![0.0; 1]; x[0] = c.impulse * FS; x
    } else { c.f48.clone() };
    let mut bank = ModalBank::new(&m.f, &m.d, &m.pre, &m.pim);
    let nm = bank.len();
    let mut inp = vec![0.0f32; nm];
    let mut out = vec![0.0f64; n];
    for i in 0..n {
        let xi = if i < x.len() { x[i] } else { 0.0 };
        for k in 0..nm { inp[k] = (g[k] * xi) as f32; }
        out[i] = bank.tick(&inp) as f64;
    }
    // striker acceleration noise (compact dipole); the struck object is not compact (modal), so excluded
    if o.accel_noise && !o.impulse_only {
        let s = accel_noise_scale(v_s, m_s);
        let jerk = if SPHERE_FILTER { accel48(&c, r_s, lp) } else { bandlimit_decimate(&c.dfos, lp) };
        for (i, dv) in jerk.iter().enumerate() { if i < n { out[i] += s * dv; } }
    }
    // statistical continuum above the top solved mode (energy-matched band noise)
    let mut cont_energy = 0.0;
    if o.continuum && !o.impulse_only {
        let ftop = *m.f.last().unwrap();
        if ftop < 19_000.0 {
            let k0 = m.f.len() * 2 / 3;
            let band_lo = m.f[k0];
            let dens = (m.f.len() - k0) as f64 / (ftop - band_lo); // modes per Hz near the top (plate-like: ~const)
            let mut mean_a2 = 0.0; let mut mean_eta = 0.0;
            for k in k0..m.f.len() {
                let w = 2.0 * PI * m.f[k];
                mean_a2 += (m.p[k] * g[k] / w).powi(2);
                mean_eta += m.d[k] / (PI * m.f[k]);
            }
            mean_a2 /= (m.f.len() - k0) as f64; mean_eta /= (m.f.len() - k0) as f64;
            let mut fc = ftop * 2f64.powf(1.0 / 6.0);
            let mut rng = Rng(0xC0FFEE ^ (strike as u64) ^ ((v * 1000.0) as u64));
            while fc * 2f64.powf(1.0 / 6.0) < 20_000.0 {
                let bw = fc * (2f64.powf(1.0 / 6.0) - 2f64.powf(-1.0 / 6.0));
                let w = 2.0 * PI * fc;
                let fhat = pulse_spectrum(&c.fos, fc);
                let d_b = PI * fc * mean_eta;
                let e_target = dens * bw * mean_a2 * fhat * fhat / (4.0 * d_b);
                let mut bp1 = Biquad::bandpass(fc, fc / bw);
                let mut bp2 = Biquad::bandpass(fc, fc / bw);
                let mut tmp = vec![0.0f64; n];
                let mut e = 0.0;
                // short raised-cosine attack (0.5 ms) avoids a step onset
                let att = (0.0005 * FS) as usize;
                for i in 0..n {
                    let env = (-d_b * i as f64 / FS).exp() * if i < att { 0.5 - 0.5 * (PI * i as f64 / att as f64).cos() } else { 1.0 };
                    let y = bp2.tick(bp1.tick(rng.gauss())) * env;
                    tmp[i] = y; e += y * y / FS;
                }
                let sc = if e > 0.0 { (e_target / e).sqrt() } else { 0.0 };
                for i in 0..n { out[i] += sc * tmp[i]; }
                cont_energy += e_target;
                let _ = w;
                fc *= 2f64.powf(1.0 / 3.0);
            }
        }
    }
    // tail: 50 ms raised-cosine fade so a truncated tail cannot click
    let fade = (0.05 * FS) as usize;
    let tail_level = out[n - fade..].iter().fold(0.0f64, |a, b| a.max(b.abs()));
    for j in 0..fade { out[n - fade + j] *= 0.5 + 0.5 * (PI * j as f64 / fade as f64).cos(); }
    let peak = out.iter().fold(0.0f64, |a, b| a.max(b.abs()));
    log.push_str(&format!(
        "{{\"KE_in\":{:.5e},\"KE_out\":{:.5e},\"E_vib\":{:.5e},\"E_rigid\":{:.5e},\"balance_residual_rel\":{:.3e},\"m_striker_kg\":{:.5},\"m_eff\":{:.5},\"E_star_GPa\":{:.2},\"v\":{},\"tau_us\":{:.2},\"impulse_Ns\":{:.6},\"Fmax_N\":{:.1},\"peak_Pa_1m\":{:.4},\"tail_before_fade_dB_rel_peak\":{:.1},\"continuum_energy\":{:.3e},\"modes\":{}}}",
        bal[0], bal[1], bal[2], bal[3], (bal[0] - bal[1] - bal[2] - bal[3]) / bal[0],
        m_s, m_eff, es / 1e9, v, c.tau * 1e6, c.impulse, c.fos.iter().fold(0.0f64, |a, b| a.max(*b)),
        peak, 20.0 * (tail_level / peak).log10(), cont_energy, nm));
    out.iter().map(|v| (v / FULL_SCALE_PA) as f32).collect()
}

/// Many-impact gravel pour onto the granite slab: one shared modal bank + per-pebble acceleration noise.
fn render_gravel(lp: &[f64], log: &mut String) -> Vec<f32> {
    let m = load_modes("../out/granite_slab.modes");
    let gm = load_matrix("../out/granite_slab.topgains"); // [node][mode]
    let dur = 4.0; let n = (dur * FS) as usize;
    let mut rng = Rng(42);
    let es = e_star(GRANITE.e, GRANITE.nu, GRANITE.e, GRANITE.nu);
    // event list: (sample, kind 0=slab/1=pebble-pebble, node, contact, accel scale, pair delay samples)
    struct Ev { start: usize, slab: bool, node: usize, c: Contact, acc_scale: f64, pair_delay: f64, j1: Vec<f64>, j2: Vec<f64> }
    let mut evs: Vec<Ev> = vec![];
    let rate = |t: f64| -> f64 { if t < 2.0 { 5.0 + 145.0 * t / 2.0 } else if t < 3.2 { 150.0 * (1.0 - (t - 2.0) / 1.2) } else { 0.0 } };
    let mut t = 0.0; let mut landed = 0usize;
    let (mut vib_frac_max, mut bal_resid_max) = (0.0f64, 0.0f64);
    let mut taus = vec![];
    loop {
        // thinning for an inhomogeneous Poisson process (max rate 150/s)
        t += rng.exp_interval(150.0);
        if t > 3.2 { break; }
        if rng.uniform() > rate(t) / 150.0 { continue; }
        let r = 0.004 * (2.5f64).powf(rng.uniform()); // 4 mm .. 10 mm, log-uniform
        let h = rng.range(0.3, 1.0);
        let mut v = (2.0 * 9.81 * h).sqrt();
        let e_rest = rng.range(0.35, 0.6);
        let m_s = GRANITE.rho * 4.0 / 3.0 * PI * r.powi(3);
        let mut tb = t;
        for _bounce in 0..5 {
            if v < 0.15 || tb > dur - 0.3 { break; }
            let on_pile = rng.uniform() < (landed as f64 / 250.0).min(0.7);
            let shape = rng.range(0.15, 1.0); // local curvature of an irregular stone relative to its size
            let start = (tb * FS) as usize;
            if on_pile {
                let r2 = 0.004 * (2.5f64).powf(rng.uniform());
                let m2 = GRANITE.rho * 4.0 / 3.0 * PI * r2.powi(3);
                let m_eff = m_s * m2 / (m_s + m2);
                let r_eff = shape * r * r2 / (r + r2);
                let c = contact(m_eff, r_eff, es, v, lp);
                taus.push(c.tau);
                // two co-located opposite dipoles (equal density) cancel except for the separation delay
                let sep = r + r2;
                let delay = sep * rng.range(-1.0, 1.0) / C_AIR * FS;
                let (j1, j2) = (accel48(&c, r, lp), accel48(&c, r2, lp));
                evs.push(Ev { start, slab: false, node: 0, c, acc_scale: accel_noise_scale(m_s / GRANITE.rho, m_s), pair_delay: delay, j1, j2 });
            } else {
                let node = (rng.uniform() * gm.len() as f64) as usize % gm.len();
                let (c, bal) = contact_coupled(m_s, shape * r, es, v, &Target { m: 58.32, f: &m.f, d: &m.d, g: &gm[node] }, lp);
                vib_frac_max = vib_frac_max.max(bal[2] / bal[0]);
                bal_resid_max = bal_resid_max.max(((bal[0] - bal[1] - bal[2] - bal[3]) / bal[0]).abs());
                taus.push(c.tau);
                let j1 = accel48(&c, r, lp);
                evs.push(Ev { start, slab: true, node, c, acc_scale: accel_noise_scale(m_s / GRANITE.rho, m_s), pair_delay: 0.0, j1, j2: vec![] });
            }
            v *= e_rest;
            tb += 2.0 * v / 9.81;
        }
        landed += 1;
    }
    evs.sort_by_key(|e| e.start);
    let mut bank = ModalBank::new(&m.f, &m.d, &m.pre, &m.pim);
    let nm = bank.len();
    let mut out = vec![0.0f64; n];
    // acceleration noise (direct, linear) -> add with fractional delay for pairs
    for e in &evs {
        for (j, dv) in e.j1.iter().enumerate() {
            let i = e.start + j; if i >= n { break; }
            out[i] += e.acc_scale * dv;
        }
        if !e.slab {
            let dl = e.pair_delay; let di = dl.floor(); let fr = dl - di;
            for (j, dv) in e.j2.iter().enumerate() {
                let i = e.start as isize + j as isize + di as isize;
                for (ii, w) in [(i, 1.0 - fr), (i + 1, fr)] {
                    if ii >= 0 && (ii as usize) < n { out[ii as usize] -= w * e.acc_scale * dv; }
                }
            }
        }
    }
    // shared modal bank driven by all slab impacts
    let mut inp = vec![0.0f32; nm];
    let mut active: Vec<usize> = vec![]; let mut next = 0usize;
    for i in 0..n {
        while next < evs.len() && evs[next].start <= i { if evs[next].slab { active.push(next); } next += 1; }
        for v in inp.iter_mut() { *v = 0.0; }
        active.retain(|&ei| { let e = &evs[ei]; i - e.start < e.c.f48.len() });
        for &ei in &active {
            let e = &evs[ei]; let fx = e.c.f48[i - e.start];
            let g = &gm[e.node];
            for k in 0..nm { inp[k] += (g[k] * fx) as f32; }
        }
        out[i] += bank.tick(&inp) as f64;
    }
    let fade = (0.05 * FS) as usize;
    for j in 0..fade { out[n - fade + j] *= 0.5 + 0.5 * (PI * j as f64 / fade as f64).cos(); }
    taus.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let peak = out.iter().fold(0.0f64, |a, b| a.max(b.abs()));
    log.push_str(&format!("{{\"slab_vib_frac_of_KE_max\":{:.4},\"energy_balance_resid_max\":{:.2e},\"events\":{},\"slab_events\":{},\"pebbles\":{},\"tau_us_p10\":{:.1},\"tau_us_p50\":{:.1},\"tau_us_p90\":{:.1},\"peak_Pa_1m\":{:.3}}}",
        vib_frac_max, bal_resid_max, evs.len(), evs.iter().filter(|e| e.slab).count(), landed,
        taus[taus.len() / 10] * 1e6, taus[taus.len() / 2] * 1e6, taus[taus.len() * 9 / 10] * 1e6, peak));
    out.iter().map(|v| (v / FULL_SCALE_PA) as f32).collect()
}

fn bench() {
    use std::hint::black_box;
    use std::time::Instant;
    let block = 256usize; let total = 48_000usize * 4;
    println!("{{\"bench\":\"resonator bank f32\",\"block\":{},\"samples\":{}}}", block, total);
    for &nm in &[32usize, 128, 512, 2048] {
        let mut rng = Rng(7);
        let f: Vec<f64> = (0..nm).map(|_| rng.range(100.0, 15000.0)).collect();
        let d: Vec<f64> = f.iter().map(|x| PI * x * 0.005).collect();
        let p: Vec<f64> = (0..nm).map(|_| rng.range(0.1, 1.0)).collect();
        // (A) general driven bank: sample-outer, mode-inner, per-mode input
        let zeros = vec![0.0f64; nm];
        let mut bank = ModalBank::new(&f, &d, &p, &zeros);
        let inp: Vec<f32> = (0..nm).map(|k| (k as f32 * 1e-3).sin()).collect();
        let zero = vec![0.0f32; nm];
        let t0 = Instant::now(); let mut s = 0.0f32;
        for i in 0..total { s += bank.tick(if i % 4096 == 0 { &inp } else { &zero }); }
        let ta = t0.elapsed().as_secs_f64(); black_box(s);
        // (B) free-ringing, mode-outer (per-mode loop over block): y = a1 y1 + a2 y2
        let mut y1: Vec<f32> = (0..nm).map(|k| 1e-3 * k as f32).collect(); let mut y2 = vec![0.0f32; nm];
        let mut out = vec![0.0f32; block];
        let t0 = Instant::now();
        for _ in 0..total / block {
            for v in out.iter_mut() { *v = 0.0; }
            for k in 0..nm {
                let (a1, a2, g) = (bank.a1[k], bank.a2[k], bank.out_gain[k]);
                let (mut s1, mut s2) = (y1[k], y2[k]);
                for o in out.iter_mut() { let y = a1 * s1 + a2 * s2; s2 = s1; s1 = y; *o += g * y; }
                y1[k] = s1; y2[k] = s2;
            }
            black_box(&out);
        }
        let tb = t0.elapsed().as_secs_f64();
        // (C) free-ringing, sample-outer with 8-lane chunks (SIMD-friendly SoA)
        let lanes = 8; let nch = nm / lanes;
        let a1: Vec<[f32; 8]> = (0..nch).map(|c| std::array::from_fn(|l| bank.a1[c * 8 + l])).collect();
        let a2: Vec<[f32; 8]> = (0..nch).map(|c| std::array::from_fn(|l| bank.a2[c * 8 + l])).collect();
        let gg: Vec<[f32; 8]> = (0..nch).map(|c| std::array::from_fn(|l| bank.out_gain[c * 8 + l])).collect();
        let mut s1: Vec<[f32; 8]> = (0..nch).map(|c| std::array::from_fn(|l| 1e-3 * (c * 8 + l) as f32)).collect();
        let mut s2: Vec<[f32; 8]> = vec![[0.0; 8]; nch];
        let t0 = Instant::now();
        for _ in 0..total / block {
            for o in out.iter_mut() {
                let mut acc = [0.0f32; 8];
                for c in 0..nch {
                    for l in 0..8 {
                        let y = a1[c][l] * s1[c][l] + a2[c][l] * s2[c][l];
                        s2[c][l] = s1[c][l]; s1[c][l] = y; acc[l] += gg[c][l] * y;
                    }
                }
                *o = acc.iter().sum();
            }
            black_box(&out);
        }
        let tc = t0.elapsed().as_secs_f64();
        // (D) free-ringing complex one-pole (phasor) form, 8-lane SoA: z <- p z ; out += g Im(z)
        let pre: Vec<[f32; 8]> = (0..nch).map(|c| std::array::from_fn(|l| { let k = c * 8 + l; let r = (-d[k] / FS).exp(); (r * (2.0 * PI * f[k] / FS).cos()) as f32 })).collect();
        let pim: Vec<[f32; 8]> = (0..nch).map(|c| std::array::from_fn(|l| { let k = c * 8 + l; let r = (-d[k] / FS).exp(); (r * (2.0 * PI * f[k] / FS).sin()) as f32 })).collect();
        let mut zr: Vec<[f32; 8]> = (0..nch).map(|c| std::array::from_fn(|l| 1e-3 * (c * 8 + l) as f32)).collect();
        let mut zi: Vec<[f32; 8]> = vec![[0.0; 8]; nch];
        let t0 = Instant::now();
        for _ in 0..total / block {
            for o in out.iter_mut() {
                let mut acc = [0.0f32; 8];
                for c in 0..nch {
                    for l in 0..8 {
                        let nr = pre[c][l] * zr[c][l] - pim[c][l] * zi[c][l];
                        let ni = pre[c][l] * zi[c][l] + pim[c][l] * zr[c][l];
                        zr[c][l] = nr; zi[c][l] = ni; acc[l] += gg[c][l] * ni;
                    }
                }
                *o = acc.iter().sum();
            }
            black_box(&out);
        }
        let td = t0.elapsed().as_secs_f64();
        black_box((&zr, &zi));
        // (E) register-resident 2-pole: 32-mode chunks, sample-inner, per-lane output accumulation
        const W: usize = 32;
        let nw = nm / W;
        let ea1: Vec<[f32; W]> = (0..nw).map(|c| std::array::from_fn(|l| bank.a1[c * W + l])).collect();
        let ea2: Vec<[f32; W]> = (0..nw).map(|c| std::array::from_fn(|l| bank.a2[c * W + l])).collect();
        let eg: Vec<[f32; W]> = (0..nw).map(|c| std::array::from_fn(|l| bank.out_gain[c * W + l])).collect();
        let mut es1: Vec<[f32; W]> = (0..nw).map(|c| std::array::from_fn(|l| 1e-3 * (c * W + l) as f32)).collect();
        let mut es2: Vec<[f32; W]> = vec![[0.0; W]; nw];
        let mut out_l = vec![[0.0f32; W]; block];
        let t0 = Instant::now();
        for _ in 0..total / block {
            for v in out_l.iter_mut() { *v = [0.0; W]; }
            for c in 0..nw {
                let (a1v, a2v, gv) = (ea1[c], ea2[c], eg[c]);
                let (mut s1v, mut s2v) = (es1[c], es2[c]);
                for ol in out_l.iter_mut() {
                    let mut y = [0.0f32; W];
                    for l in 0..W { y[l] = a1v[l] * s1v[l] + a2v[l] * s2v[l]; }
                    s2v = s1v; s1v = y;
                    for l in 0..W { ol[l] += gv[l] * y[l]; }
                }
                es1[c] = s1v; es2[c] = s2v;
            }
            for (o, ol) in out.iter_mut().zip(out_l.iter()) { *o = ol.iter().sum(); }
            black_box(&out);
        }
        let te = t0.elapsed().as_secs_f64();
        black_box((&es1, &es2));
        let per = |t: f64| t * 1e9 / (total as f64 * nm as f64);
        println!("{{\"modes\":{},\"A_driven\":{:.3},\"B_free_mode_outer\":{:.3},\"C_free_2pole_8lane\":{:.3},\"D_free_phasor_8lane\":{:.3},\"E_free_2pole_reg32\":{:.3},\"realtime_modes_per_core_E\":{:.0}}}",
            nm, per(ta), per(tb), per(tc), per(td), per(te), 1e9 / (FS * per(te)));
        black_box((&y1, &y2, &s1, &s2));
    }
}

fn precision() {
    // f32 coefficient quantisation of the impulse-invariant 2-pole vs complex one-pole (phasor) form
    println!("{{\"precision\":\"f32 resonators, steel-like damping eta=3e-4\"}}");
    for &f in &[20.0f64, 50.0, 100.0, 300.0, 1000.0, 5000.0, 15000.0] {
        let d = PI * f * 3e-4; let t = 1.0 / FS; let w = 2.0 * PI * f; let wd = (w * w - d * d).sqrt();
        let r = (-d * t).exp();
        let a1 = (2.0 * r * (wd * t).cos()) as f32; let a2 = (-r * r) as f32;
        let r_q = (-(a2 as f64)).sqrt(); let w_q = ((a1 as f64) / (2.0 * r_q)).clamp(-1.0, 1.0).acos() / t;
        let cents_2pole = 1200.0 * (w_q / wd).log2();
        let d_q = -r_q.ln() / t;
        // phasor
        let pr = (r * (wd * t).cos()) as f32; let pi_ = (r * (wd * t).sin()) as f32;
        let w_p = ((pi_ as f64).atan2(pr as f64)) / t;
        let cents_ph = 1200.0 * (w_p / wd).log2();
        let r_p = ((pr as f64).powi(2) + (pi_ as f64).powi(2)).sqrt(); let d_p = -r_p.ln() / t;
        // simulate 3 s of free ringing in f32 (2-pole) vs f64 reference; report rms error rel. to rms signal
        let n = (3.0 * FS) as usize;
        let (mut y1, mut y2) = (0.0f32, 0.0f32); let (mut z1, mut z2) = (0.0f64, 0.0f64);
        let b1 = t * r * (wd * t).sin() / wd;
        let (a1d, a2d) = (2.0 * r * (wd * t).cos(), -r * r);
        let (mut zr, mut zi) = (0.0f32, 0.0f32);
        let (mut e2, mut s2, mut ep2) = (0.0f64, 0.0f64, 0.0f64);
        for i in 0..n {
            let u: f64 = if i == 1 { 1.0 } else { 0.0 };
            let y = a1 * y1 + a2 * y2 + (b1 as f32) * (u as f32); y2 = y1; y1 = y;
            let z = a1d * z1 + a2d * z2 + b1 * u; z2 = z1; z1 = z;
            // phasor: z <- p z + c u, output Im(z) ; c = p*T/wd so that Im(z[n]) = T h(nT)
            let (cr, ci) = ((pr as f64 * t / wd) as f32, (pi_ as f64 * t / wd) as f32);
            let nr = pr * zr - pi_ * zi + cr * u as f32; let ni = pr * zi + pi_ * zr + ci * u as f32;
            zr = nr; zi = ni;
            e2 += (y as f64 - z).powi(2); s2 += z * z; ep2 += (zi as f64 - z).powi(2);
        }
        println!("{{\"f_hz\":{},\"twopole_cents\":{:.4},\"twopole_decay_err_pct\":{:.3},\"phasor_cents\":{:.5},\"phasor_decay_err_pct\":{:.4},\"twopole_rel_err_dB_3s\":{:.1},\"phasor_rel_err_dB_3s\":{:.1}}}",
            f, cents_2pole, 100.0 * (d_q / d - 1.0), cents_ph, 100.0 * (d_p / d - 1.0),
            10.0 * (e2 / s2).log10(), 10.0 * (ep2 / s2).log10());
    }
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let cmd = args.get(1).map(|s| s.as_str()).unwrap_or("render");
    match cmd {
        "bench" => {
            if args.get(2).map(|s| s == "ftz").unwrap_or(false) {
                // SAFETY: only sets the FTZ (bit 15) and DAZ (bit 6) flags in MXCSR for this thread;
                // affects float results only for subnormal values, which is the intent.
                #[allow(deprecated)]
                unsafe {
                    use std::arch::x86_64::{_mm_getcsr, _mm_setcsr};
                    _mm_setcsr(_mm_getcsr() | 0x8040);
                }
                println!("{{\"mxcsr\":\"FTZ+DAZ on\"}}");
            }
            bench()
        }
        "precision" => precision(),
        _ => {
            let lp = design_lowpass(21_000.0, 1025, 10.0);
            let wav = "../wav";
            std::fs::create_dir_all(wav).unwrap();
            let mut manifest = String::from("[\n");
            let emit = |name: &str, x: Vec<f32>, log: String, manifest: &mut String| {
                write_wav_f32(&format!("{}/{}.wav", wav, name), &x).unwrap();
                manifest.push_str(&format!("{{\"file\":\"{}.wav\",\"info\":{}}},\n", name, log));
                println!("{} {}", name, log);
            };
            let block = load_modes("../out/granite_block.modes");
            let bm = GRANITE.rho * 432.0 * 0.02f64.powi(3);
            let full = ImpactOpts { impulse_only: false, accel_noise: true, continuum: true, coupled: true, dur: 0.6 };
            let imp = ImpactOpts { impulse_only: true, accel_noise: false, continuum: false, coupled: false, dur: 0.6 };
            let mut l = String::new();
            let x = render_impact(&block, 0, GRANITE, bm, GRANITE, 0.01, 2.0, &imp, &lp, &mut l);
            emit("01_granite_block_raw_impulse", x, l, &mut manifest);
            for (i, v) in [(2, 0.5f64), (3, 2.0), (4, 6.0)] {
                let mut l = String::new();
                let x = render_impact(&block, 0, GRANITE, bm, GRANITE, 0.01, v, &full, &lp, &mut l);
                emit(&format!("0{}_granite_block_hertz_v{}", i, v), x, l, &mut manifest);
            }
            let mut l = String::new();
            let x = render_impact(&block, 2, GRANITE, bm, GRANITE, 0.01, 2.0, &full, &lp, &mut l);
            emit("05_granite_block_hertz_v2_other_point", x, l, &mut manifest);
            let plank = load_modes("../out/oak_plank.modes");
            let mut l = String::new();
            let x = render_impact(&plank, 0, OAK_FACE, 1.2, GRANITE, 0.015, 3.0,
                                  &ImpactOpts { dur: 3.0, ..full }, &lp, &mut l);
            emit("06_oak_plank_hertz_stone_v3", x, l, &mut manifest);
            let mut l = String::new();
            let x = render_impact(&plank, 0, OAK_FACE, 1.2, GRANITE, 0.015, 3.0,
                                  &ImpactOpts { dur: 3.0, coupled: false, ..full }, &lp, &mut l);
            emit("06b_oak_plank_hertz_stone_v3_UNCOUPLED_wrong_energy", x, l, &mut manifest);
            let bar = load_modes("../out/steel_bar.modes");
            let mut l = String::new();
            let x = render_impact(&bar, 0, STEEL, 1.256, STEEL, 0.006, 1.5,
                                  &ImpactOpts { dur: 12.0, ..full }, &lp, &mut l);
            emit("07_steel_bar_hertz_v1.5", x, l, &mut manifest);
            let pane = load_modes("../out/glass_pane.modes");
            let mut l = String::new();
            let x = render_impact(&pane, 0, GLASS, 1.512, GLASS, 0.008, 1.0,
                                  &ImpactOpts { dur: 6.0, ..full }, &lp, &mut l);
            emit("08_glass_pane_hertz_v1", x, l, &mut manifest);
            let mut l = String::new();
            let x = render_gravel(&lp, &mut l);
            emit("09_gravel_pour_on_granite_slab", x, l, &mut manifest);
            manifest.push_str("{}\n]\n");
            std::fs::write(format!("{}/manifest.json", wav), manifest).unwrap();
        }
    }
}
