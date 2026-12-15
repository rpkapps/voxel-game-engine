//! DSP building blocks for the source-synthesis prototype (no dependencies).
use std::f64::consts::PI;

pub const FS: f64 = 48_000.0;
pub const OS: usize = 16; // oversampling factor for contact-force generation

/// Deterministic RNG (splitmix64).
pub struct Rng(pub u64);
impl Rng {
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    /// uniform in [0,1)
    pub fn uniform(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.uniform()
    }
    pub fn gauss(&mut self) -> f64 {
        let u1 = self.uniform().max(1e-300);
        let u2 = self.uniform();
        (-2.0 * u1.ln()).sqrt() * (2.0 * PI * u2).cos()
    }
    pub fn exp_interval(&mut self, rate: f64) -> f64 {
        -(1.0 - self.uniform()).ln() / rate
    }
}

/// Effective modulus E* = 1/[(1-nu1^2)/E1 + (1-nu2^2)/E2]
pub fn e_star(e1: f64, nu1: f64, e2: f64, nu2: f64) -> f64 {
    1.0 / ((1.0 - nu1 * nu1) / e1 + (1.0 - nu2 * nu2) / e2)
}

/// Hertz contact force pulse for a sphere-on-body impact, sampled at FS*OS.
/// m_eff: reduced mass, r_eff: effective radius, es: E*, v: normal approach speed.
/// Returns (force samples [N], contact duration [s]).
pub fn hertz_pulse(m_eff: f64, r_eff: f64, es: f64, v: f64) -> (Vec<f64>, f64) {
    let k = 4.0 / 3.0 * es * r_eff.sqrt();
    let dt_s = 1.0 / (FS * OS as f64);
    let sub = 16;
    let h = dt_s / sub as f64;
    let acc = |x: f64| -> f64 { if x > 0.0 { -k / m_eff * x.powf(1.5) } else { 0.0 } };
    let (mut x, mut u) = (0.0f64, v);
    let mut out = vec![0.0f64];
    let mut t = 0.0;
    loop {
        for _ in 0..sub {
            // RK4 on (x, u)
            let k1x = u;
            let k1u = acc(x);
            let k2x = u + 0.5 * h * k1u;
            let k2u = acc(x + 0.5 * h * k1x);
            let k3x = u + 0.5 * h * k2u;
            let k3u = acc(x + 0.5 * h * k2x);
            let k4x = u + h * k3u;
            let k4u = acc(x + h * k3x);
            x += h / 6.0 * (k1x + 2.0 * k2x + 2.0 * k3x + k4x);
            u += h / 6.0 * (k1u + 2.0 * k2u + 2.0 * k3u + k4u);
            t += h;
            if x <= 0.0 {
                break;
            }
        }
        if x <= 0.0 {
            out.push(0.0);
            break;
        }
        out.push(k * x.powf(1.5));
        if out.len() > 2_000_000 {
            panic!("contact did not end");
        }
    }
    (out, t)
}

/// Kaiser-windowed sinc low-pass FIR for decimation by OS (cutoff fc Hz at rate FS*OS).
pub fn design_lowpass(fc: f64, ntaps: usize, beta: f64) -> Vec<f64> {
    let fs_os = FS * OS as f64;
    let m = (ntaps - 1) as f64;
    let i0 = |x: f64| -> f64 {
        let mut s = 1.0;
        let mut t = 1.0;
        for k in 1..50 {
            t *= (x / 2.0) / k as f64;
            s += t * t;
        }
        s
    };
    let mut h: Vec<f64> = (0..ntaps)
        .map(|n| {
            let tt = n as f64 - m / 2.0;
            let wc = 2.0 * fc / fs_os;
            let sinc = if tt == 0.0 { wc } else { (PI * wc * tt).sin() / (PI * tt) };
            let r = 2.0 * n as f64 / m - 1.0;
            sinc * i0(beta * (1.0 - r * r).max(0.0).sqrt()) / i0(beta)
        })
        .collect();
    let s: f64 = h.iter().sum();
    for v in h.iter_mut() {
        *v /= s;
    }
    h
}

/// Band-limit an oversampled signal and decimate by OS with a causal linear-phase FIR.
/// Output sample j = sum_k h[k] x[j*OS - k]: the pulse keeps its full (pre-ringing) waveform and is
/// delayed by (len-1)/2 input samples = FIR_DELAY_48 output samples. Unit DC gain: amplitude of smooth
/// signals and pulse area (sum/FS) are preserved.
pub fn bandlimit_decimate(x: &[f64], h: &[f64]) -> Vec<f64> {
    let n_out = (x.len() + h.len()) / OS + 2;
    let mut y = vec![0.0; n_out];
    for (j, yj) in y.iter_mut().enumerate() {
        let c = (j * OS) as isize;
        let mut s = 0.0;
        for (k, hk) in h.iter().enumerate() {
            let idx = c - k as isize;
            if idx >= 0 && (idx as usize) < x.len() {
                s += hk * x[idx as usize];
            }
        }
        *yj = s;
    }
    y
}
/// Latency (48 kHz samples) introduced by bandlimit_decimate with a 1025-tap filter: 512/16.
pub const FIR_DELAY_48: usize = 32;

/// One modal resonator bank, f32, impulse-invariant 2-pole form, driven by per-mode input.
pub struct ModalBank {
    pub a1: Vec<f32>,
    pub a2: Vec<f32>,
    pub b1: Vec<f32>,
    pub out_gain: Vec<f32>,
    pub out_b: Vec<f32>, // weight on y[n-1]: realises a per-mode output phase (signed/complex transfer)
    pub y1: Vec<f32>,
    pub y2: Vec<f32>,
    pub pending_in: Vec<f32>, // u[n-1] per mode
}

impl ModalBank {
    /// f: Hz, d: amplitude decay rate 1/s, (p_re, p_im): complex far-field pressure per unit modal
    /// amplitude (time convention e^{-i w t}); output = |p| * q(t) phase-shifted by -arg(p).
    pub fn new(f: &[f64], d: &[f64], p_re: &[f64], p_im: &[f64]) -> Self {
        let t = 1.0 / FS;
        let n = f.len();
        let mut s = ModalBank {
            a1: vec![0.0; n],
            a2: vec![0.0; n],
            b1: vec![0.0; n],
            out_gain: vec![0.0; n],
            out_b: vec![0.0; n],
            y1: vec![0.0; n],
            y2: vec![0.0; n],
            pending_in: vec![0.0; n],
        };
        for k in 0..n {
            let w = 2.0 * PI * f[k];
            let wd = (w * w - d[k] * d[k]).max(1e-6).sqrt();
            let r = (-d[k] * t).exp();
            s.a1[k] = (2.0 * r * (wd * t).cos()) as f32;
            s.a2[k] = (-r * r) as f32;
            s.b1[k] = (t * r * (wd * t).sin() / wd) as f32;
            // A sin(a + th) = alpha x[n] + beta r x[n-1]  for x[n] = A r^n sin(a), a = w_d n T + phi
            let mag = (p_re[k] * p_re[k] + p_im[k] * p_im[k]).sqrt();
            let th = -p_im[k].atan2(p_re[k]);
            let (sw, cw) = ((wd * t).sin(), (wd * t).cos());
            let alpha = th.cos() + th.sin() * cw / sw;
            let beta = -th.sin() / sw * r;
            s.out_gain[k] = (mag * alpha) as f32;
            s.out_b[k] = (mag * beta) as f32;
        }
        s
    }
    pub fn len(&self) -> usize {
        self.a1.len()
    }
    /// Process one sample: inputs u_k[n] supplied via `inp` (per mode), returns pressure.
    /// y[n] = a1 y[n-1] + a2 y[n-2] + b1 u[n-1]
    #[inline]
    pub fn tick(&mut self, inp: &[f32]) -> f32 {
        let mut acc = 0.0f32;
        for k in 0..self.a1.len() {
            let y = self.a1[k] * self.y1[k] + self.a2[k] * self.y2[k] + self.b1[k] * self.pending_in[k];
            acc += self.out_gain[k] * y + self.out_b[k] * self.y1[k];
            self.y2[k] = self.y1[k];
            self.y1[k] = y;
            self.pending_in[k] = inp[k];
        }
        acc
    }
}

/// Minimal 32-bit float mono WAV writer.
pub fn write_wav_f32(path: &str, x: &[f32]) -> std::io::Result<()> {
    use std::io::Write;
    let mut f = std::fs::File::create(path)?;
    let data_len = (x.len() * 4) as u32;
    let mut hdr = Vec::with_capacity(58);
    hdr.extend_from_slice(b"RIFF");
    hdr.extend_from_slice(&(4 + 26 + 12 + 8 + data_len).to_le_bytes());
    hdr.extend_from_slice(b"WAVE");
    hdr.extend_from_slice(b"fmt ");
    hdr.extend_from_slice(&18u32.to_le_bytes());
    hdr.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
    hdr.extend_from_slice(&1u16.to_le_bytes()); // mono
    hdr.extend_from_slice(&(FS as u32).to_le_bytes());
    hdr.extend_from_slice(&((FS as u32) * 4).to_le_bytes());
    hdr.extend_from_slice(&4u16.to_le_bytes());
    hdr.extend_from_slice(&32u16.to_le_bytes());
    hdr.extend_from_slice(&0u16.to_le_bytes()); // cbSize
    hdr.extend_from_slice(b"fact");
    hdr.extend_from_slice(&4u32.to_le_bytes());
    hdr.extend_from_slice(&(x.len() as u32).to_le_bytes());
    hdr.extend_from_slice(b"data");
    hdr.extend_from_slice(&data_len.to_le_bytes());
    f.write_all(&hdr)?;
    let mut buf = Vec::with_capacity(x.len() * 4);
    for v in x {
        buf.extend_from_slice(&v.to_le_bytes());
    }
    f.write_all(&buf)
}

/// RBJ band-pass biquad (constant 0 dB peak gain), f64 state.
pub struct Biquad {
    b0: f64, b1: f64, b2: f64, a1: f64, a2: f64,
    x1: f64, x2: f64, y1: f64, y2: f64,
}
impl Biquad {
    pub fn bandpass(fc: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * fc / FS;
        let alpha = w0.sin() / (2.0 * q);
        let a0 = 1.0 + alpha;
        Biquad {
            b0: alpha / a0, b1: 0.0, b2: -alpha / a0,
            a1: -2.0 * w0.cos() / a0, a2: (1.0 - alpha) / a0,
            x1: 0.0, x2: 0.0, y1: 0.0, y2: 0.0,
        }
    }
    pub fn tick(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.b1 * self.x1 + self.b2 * self.x2 - self.a1 * self.y1 - self.a2 * self.y2;
        self.x2 = self.x1; self.x1 = x; self.y2 = self.y1; self.y1 = y;
        y
    }
}

/// Result of a two-way coupled Hertz contact.
pub struct CoupledContact {
    pub force: Vec<f64>, // sampled at FS*OS
    pub tau: f64,
    pub v_out: f64,       // striker velocity after separation (negative = rebound)
    pub e_vib: f64,       // modal energy of the target at separation (J)
    pub e_rigid: f64,     // target rigid-body kinetic energy at separation (J)
}

/// Hertz contact integrated together with the target's rigid-body motion and its modal response at
/// the contact point (modal mass 1, M-orthonormal modes): q_k'' + 2 d_k q_k' + w_k^2 q_k = g_k F,
/// target M X'' = F, striker m x'' = -F, F = K (x - X - sum g_k q_k)^{3/2}. This is the "modal
/// vibrations resolved in contact processing" idea (Zheng & James 2011) reduced to a single contact.
pub fn hertz_coupled(m_s: f64, r_eff: f64, es: f64, v: f64, m_t: f64, f: &[f64], d: &[f64], g: &[f64]) -> CoupledContact {
    let k = 4.0 / 3.0 * es * r_eff.sqrt();
    let n = f.len();
    let w2: Vec<f64> = f.iter().map(|x| (2.0 * PI * x).powi(2)).collect();
    let dt_s = 1.0 / (FS * OS as f64);
    let sub = 16;
    let h = dt_s / sub as f64;
    // state: [x_s, v_s, X_t, V_t, q_0..q_n-1, p_0..p_n-1]
    let dim = 4 + 2 * n;
    let mut y = vec![0.0f64; dim];
    y[1] = v;
    let deriv = |y: &[f64], dy: &mut [f64]| {
        let mut u = y[2];
        for kk in 0..n { u += g[kk] * y[4 + kk]; }
        let pen = y[0] - u;
        let fc = if pen > 0.0 { k * pen.powf(1.5) } else { 0.0 };
        dy[0] = y[1];
        dy[1] = -fc / m_s;
        dy[2] = y[3];
        dy[3] = fc / m_t;
        for kk in 0..n {
            dy[4 + kk] = y[4 + n + kk];
            dy[4 + n + kk] = g[kk] * fc - 2.0 * d[kk] * y[4 + n + kk] - w2[kk] * y[4 + kk];
        }
        fc
    };
    let (mut k1, mut k2, mut k3, mut k4, mut tmp) = (vec![0.0; dim], vec![0.0; dim], vec![0.0; dim], vec![0.0; dim], vec![0.0; dim]);
    let mut force = vec![0.0f64];
    let mut t = 0.0;
    let mut in_contact_seen = false;
    let t_end;
    'outer: loop {
        let mut fc_last = 0.0;
        for _ in 0..sub {
            deriv(&y, &mut k1);
            for i in 0..dim { tmp[i] = y[i] + 0.5 * h * k1[i]; }
            deriv(&tmp, &mut k2);
            for i in 0..dim { tmp[i] = y[i] + 0.5 * h * k2[i]; }
            deriv(&tmp, &mut k3);
            for i in 0..dim { tmp[i] = y[i] + h * k3[i]; }
            deriv(&tmp, &mut k4);
            for i in 0..dim { y[i] += h / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]); }
            t += h;
            fc_last = deriv(&y, &mut k1);
            if fc_last > 0.0 { in_contact_seen = true; }
            if in_contact_seen && fc_last == 0.0 {
                t_end = t;
                force.push(0.0);
                break 'outer;
            }
        }
        force.push(fc_last);
        if force.len() > 4_000_000 { panic!("coupled contact did not end"); }
    }
    let mut e_vib = 0.0;
    for kk in 0..n {
        e_vib += 0.5 * y[4 + n + kk].powi(2) + 0.5 * w2[kk] * y[4 + kk].powi(2);
    }
    CoupledContact { force, tau: t_end, v_out: y[1], e_vib, e_rigid: 0.5 * m_t * y[3] * y[3] }
}

/// Radiation of a rigid sphere (radius `a`) translating with a given jerk, relative to the compact
/// (ka -> 0) dipole formula. Exact solution of the oscillating rigid sphere gives the factor
/// H(s) = 2 / (2 + 2 s T + s^2 T^2), T = a / c  (a 2nd-order Butterworth low-pass with
/// f_c = sqrt(2) c / (2 pi a); |H|^2 = 4 / ((ka)^4 + 4)). Applied at the oversampled rate with a
/// prewarped bilinear transform. Input/output: jerk-like signal sampled at FS*OS.
pub fn sphere_dipole_filter_os(x: &[f64], a: f64, c: f64) -> Vec<f64> {
    let fs = FS * OS as f64;
    let t = a / c;
    let wc = 2f64.sqrt() / t; // Butterworth corner (rad/s)
    let k = wc / (wc / (2.0 * fs)).tan(); // prewarped bilinear constant
    let (aa, bb) = (t * t * k * k, 2.0 * t * k);
    let a0 = aa + bb + 2.0;
    let (b0, b1, b2) = (2.0 / a0, 4.0 / a0, 2.0 / a0);
    let (a1, a2) = ((4.0 - 2.0 * aa) / a0, (aa - bb + 2.0) / a0);
    // pad so the filter tail (time constant ~ T) is not truncated
    let pad = (40.0 * t * fs) as usize + 64;
    let mut y = vec![0.0; x.len() + pad];
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    for (i, yi) in y.iter_mut().enumerate() {
        let xi = if i < x.len() { x[i] } else { 0.0 };
        let v = b0 * xi + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        x2 = x1; x1 = xi; y2 = y1; y1 = v; *yi = v;
    }
    y
}
