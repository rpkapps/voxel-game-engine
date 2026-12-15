//! 16-line feedback delay network (Jot & Chaigne style) with per-line 3-band
//! absorption made of first-order low/high shelves around a broadband mid gain.
//! Prototype for: (a) T60 accuracy per octave vs target, (b) CPU cost per sample.

pub const N: usize = 16;
pub const DELAYS: [usize; N] = [557, 613, 683, 751, 829, 911, 997, 1093, 1201, 1321, 1451, 1597, 1753, 1931, 2129, 2341];

#[derive(Clone, Copy, Default)]
pub struct Biquad1 { b0: f32, b1: f32, a1: f32, z: f32 }
impl Biquad1 {
    #[inline(always)]
    pub fn tick(&mut self, x: f32) -> f32 {
        // transposed direct form II, first order
        let y = self.b0 * x + self.z;
        self.z = self.b1 * x - self.a1 * y;
        y
    }
    /// first-order low shelf: DC gain g, Nyquist gain 1, gain sqrt(g) at fc (bilinear, prewarped)
    pub fn low_shelf(fc: f64, g: f64, fs: f64) -> Self {
        let k = (std::f64::consts::PI * fc / fs).tan();
        let sg = g.sqrt();
        let a0 = 1.0 + k / sg;
        Biquad1 { b0: ((1.0 + k * sg) / a0) as f32, b1: ((k * sg - 1.0) / a0) as f32, a1: ((k / sg - 1.0) / a0) as f32, z: 0.0 }
    }
    /// first-order high shelf: DC gain 1, Nyquist gain g
    pub fn high_shelf(fc: f64, g: f64, fs: f64) -> Self {
        let k = (std::f64::consts::PI * fc / fs).tan();
        let sg = g.sqrt();
        let a0 = 1.0 + k * sg;
        Biquad1 { b0: (g * (1.0 + k / sg) / a0) as f32, b1: (g * (k / sg - 1.0) / a0) as f32, a1: ((k * sg - 1.0) / a0) as f32, z: 0.0 }
    }
}

pub struct Allpass { buf: Vec<f32>, idx: usize, g: f32 }
impl Allpass {
    pub fn new(len: usize, g: f32) -> Self { Allpass { buf: vec![0.0; len], idx: 0, g } }
    #[inline(always)]
    pub fn tick(&mut self, x: f32) -> f32 {
        // Schroeder allpass: y = -g x + d ; d_in = x + g y
        let d = self.buf[self.idx];
        let v = x + self.g * d;
        let y = d - self.g * v;
        self.buf[self.idx] = v;
        self.idx += 1; if self.idx == self.buf.len() { self.idx = 0; }
        y
    }
}

pub struct Fdn {
    lines: Vec<Vec<f32>>, // ring buffers
    pos: [usize; N],
    gmid: [f32; N],
    ls: [Biquad1; N],
    hs: [Biquad1; N],
    diffusers: Vec<Allpass>,
    use_diffusers: bool,
}

/// Fast Walsh-Hadamard (16), normalized to be orthogonal (1/4).
#[inline(always)]
fn hadamard16(x: &mut [f32; N]) {
    let mut h = 1;
    while h < N {
        let mut i = 0;
        while i < N {
            for j in i..i + h { let a = x[j]; let b = x[j + h]; x[j] = a + b; x[j + h] = a - b; }
            i += 2 * h;
        }
        h *= 2;
    }
    for v in x.iter_mut() { *v *= 0.25; }
}

impl Fdn {
    /// t60: [low, mid, high] seconds; crossovers f_lo, f_hi
    pub fn new(fs: f64, t60: [f64; 3], f_lo: f64, f_hi: f64, use_diffusers: bool) -> Self {
        let mut gmid = [0f32; N]; let mut ls = [Biquad1::default(); N]; let mut hs = [Biquad1::default(); N];
        for i in 0..N {
            let m = DELAYS[i] as f64;
            // per-line linear gain giving -60 dB after T60 seconds: g = 10^(-3 m / (T60 fs))
            let g = |t: f64| 10f64.powf(-3.0 * m / (t * fs));
            let (gl, gm, gh) = (g(t60[0]), g(t60[1]), g(t60[2]));
            gmid[i] = gm as f32;
            ls[i] = Biquad1::low_shelf(f_lo, gl / gm, fs);
            hs[i] = Biquad1::high_shelf(f_hi, gh / gm, fs);
        }
        Fdn { lines: DELAYS.iter().map(|&d| vec![0.0; d]).collect(), pos: [0; N], gmid, ls, hs,
              diffusers: vec![Allpass::new(225, 0.5), Allpass::new(341, 0.5), Allpass::new(441, 0.5), Allpass::new(556, 0.5)], use_diffusers }
    }
    #[inline(always)]
    pub fn tick(&mut self, x_in: f32) -> f32 {
        let mut x = x_in;
        if self.use_diffusers { for ap in self.diffusers.iter_mut() { x = ap.tick(x); } }
        let mut v = [0f32; N];
        let mut out = 0f32;
        for i in 0..N {
            let s = self.lines[i][self.pos[i]];
            // absorption filter on the delayed signal
            let y = self.hs[i].tick(self.ls[i].tick(s * self.gmid[i]));
            v[i] = y;
            out += if i & 1 == 0 { y } else { -y };
        }
        hadamard16(&mut v);
        for i in 0..N {
            let inp = if (i * 7) & 2 == 0 { x } else { -x };
            let p = self.pos[i];
            self.lines[i][p] = v[i] + inp * 0.25;
            self.pos[i] = if p + 1 == DELAYS[i] { 0 } else { p + 1 };
        }
        out * 0.25
    }
}

pub fn is_prime(n: usize) -> bool { if n < 2 { return false; } let mut d = 2; while d * d <= n { if n % d == 0 { return false; } d += 1; } true }

// ---------------- Octave graphic-EQ absorption (10 peaking biquads per line, least-squares gains) ----------
#[derive(Clone, Copy, Default)]
pub struct Bq { b0: f64, b1: f64, b2: f64, a1: f64, a2: f64 }
/// FILTER_MODE env: "df32" (direct form II transposed, f32), "df64" (same in f64), "svf32" (trapezoidal SVF bell, f32)
#[derive(Clone, Copy, Default)]
pub struct BqState { c: [f32; 5], z1: f32, z2: f32, c64: [f64; 5], y1: f64, y2: f64, mode: u8, s: [f32; 5], ic1: f32, ic2: f32, m0: f32 }
impl BqState {
    #[inline(always)]
    pub fn tick(&mut self, x: f32) -> f32 {
        match self.mode {
            0 => { let c = &self.c; let y = c[0] * x + self.z1; self.z1 = c[1] * x - c[3] * y + self.z2; self.z2 = c[2] * x - c[4] * y; y }
            1 => { let c = &self.c64; let x = x as f64; let y = c[0] * x + self.y1; self.y1 = c[1] * x - c[3] * y + self.y2; self.y2 = c[2] * x - c[4] * y; y as f32 }
            _ => { // Simper SVF (linear trapezoidal), bell: out = v0 + m1 * v1
                let [a1, a2, a3, m1, m2] = self.s;
                let v3 = x - self.ic2; let v1 = a1 * self.ic1 + a2 * v3; let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
                self.ic1 = 2.0 * v1 - self.ic1; self.ic2 = 2.0 * v2 - self.ic2; self.m0 * x + m1 * v1 + m2 * v2 }
        }
    }
}
pub fn svf_bell(fc: f64, q: f64, db: f64, fs: f64) -> [f32; 5] {
    let a = 10f64.powf(db / 40.0); let g = (std::f64::consts::PI * fc / fs).tan(); let k = 1.0 / (q * a);
    let a1 = 1.0 / (1.0 + g * (g + k)); let a2 = g * a1; let a3 = g * a2; let m1 = k * (a * a - 1.0);
    [a1 as f32, a2 as f32, a3 as f32, m1 as f32, 0.0]
}
pub fn peaking(fc: f64, q: f64, db: f64, fs: f64) -> Bq {
    let a = 10f64.powf(db / 40.0); let w = 2.0 * std::f64::consts::PI * fc / fs; let al = w.sin() / (2.0 * q); let a0 = 1.0 + al / a;
    Bq { b0: (1.0 + al * a) / a0, b1: -2.0 * w.cos() / a0, b2: (1.0 - al * a) / a0, a1: -2.0 * w.cos() / a0, a2: (1.0 - al / a) / a0 }
}
pub fn mag_db(b: &Bq, f: f64, fs: f64) -> f64 {
    let w = 2.0 * std::f64::consts::PI * f / fs; let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
    let nr = b.b0 + b.b1 * c1 + b.b2 * c2; let ni = -(b.b1 * s1 + b.b2 * s2);
    let dr = 1.0 + b.a1 * c1 + b.a2 * c2; let di = -(b.a1 * s1 + b.a2 * s2);
    10.0 * ((nr * nr + ni * ni) / (dr * dr + di * di)).log10()
}
pub const GEQ_FC: [f64; 10] = [31.25, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
// filter set: 0 = low shelf @44.2 Hz, 1..8 = bells @62.5..8000, 9 = high shelf @11.3 kHz
pub const GEQ_FILT_FC: [f64; 10] = [44.19, 62.5, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 11313.7];
pub fn shelf(fc: f64, db: f64, fs: f64, high: bool) -> Bq {
    let a = 10f64.powf(db / 40.0); let w = 2.0 * std::f64::consts::PI * fc / fs; let (cw, sw) = (w.cos(), w.sin());
    let al = sw / 2.0 * 2f64.sqrt(); let sa = 2.0 * a.sqrt() * al;
    let (b0, b1, b2, a0, a1, a2) = if !high {
        (a * ((a + 1.0) - (a - 1.0) * cw + sa), 2.0 * a * ((a - 1.0) - (a + 1.0) * cw), a * ((a + 1.0) - (a - 1.0) * cw - sa), (a + 1.0) + (a - 1.0) * cw + sa, -2.0 * ((a - 1.0) + (a + 1.0) * cw), (a + 1.0) + (a - 1.0) * cw - sa)
    } else {
        (a * ((a + 1.0) + (a - 1.0) * cw + sa), -2.0 * a * ((a - 1.0) + (a + 1.0) * cw), a * ((a + 1.0) + (a - 1.0) * cw - sa), (a + 1.0) - (a - 1.0) * cw + sa, 2.0 * ((a - 1.0) - (a + 1.0) * cw), (a + 1.0) - (a - 1.0) * cw - sa)
    };
    Bq { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 }
}
pub fn geq_filter(k: usize, q: f64, db: f64, fs: f64) -> Bq {
    match k { 0 => shelf(GEQ_FILT_FC[0], db, fs, false), 9 => shelf(GEQ_FILT_FC[9], db, fs, true), _ => peaking(GEQ_FILT_FC[k], q, db, fs) }
}
pub fn geq_filter_svf(k: usize, q: f64, db: f64, fs: f64) -> [f32; 5] {
    // Simper SVF: out = m0*v0 + m1*v1 + m2*v2 ; returns [a1,a2,a3,m1,m2] and m0 is folded (bell/low: 1, high: A^2)
    let a = 10f64.powf(db / 40.0); let t = (std::f64::consts::PI * GEQ_FILT_FC[k] / fs).tan();
    let (g, kk, m1, m2) = match k {
        0 => { let k2 = 2f64.sqrt(); (t / a.sqrt(), k2, k2 * (a - 1.0), a * a - 1.0) }
        9 => { let k2 = 2f64.sqrt(); (t * a.sqrt(), k2, k2 * (1.0 - a) * a, 1.0 - a * a) }
        _ => { let kk = 1.0 / (q * a); (t, kk, kk * (a * a - 1.0), 0.0) }
    };
    let a1 = 1.0 / (1.0 + g * (g + kk)); let a2 = g * a1; let a3 = g * a2;
    [a1 as f32, a2 as f32, a3 as f32, m1 as f32, m2 as f32]
}
pub fn geq_design(target_db: &[f64; 10], fs: f64, q: f64) -> [Bq; 10] { geq_design_g(target_db, fs, q).0 }
/// Least-squares band gains so the cascade matches the target (dB) at 20 Hz, the 10 band centres and 20 kHz.
pub fn geq_design_g(target_db: &[f64; 10], fs: f64, q: f64) -> ([Bq; 10], [f64; 10]) {
    let g0 = -1.0;
    let mut freqs = vec![20.0]; let mut tgt = vec![target_db[0]];
    for k in 0..10 { freqs.push(GEQ_FC[k]); tgt.push(target_db[k]); }
    freqs.push(20000.0); tgt.push(target_db[9]);
    let m = freqs.len(); let mut b = vec![[0f64; 10]; m];
    for k in 0..10 { let p = geq_filter(k, q, g0, fs); for (i, &f) in freqs.iter().enumerate() { b[i][k] = mag_db(&p, f, fs) / g0; } }
    let mut a = [[0f64; 11]; 10];
    for r in 0..10 { for c in 0..10 { a[r][c] = (0..m).map(|i| b[i][r] * b[i][c]).sum(); } a[r][10] = (0..m).map(|i| b[i][r] * tgt[i]).sum(); }
    for col in 0..10 { let piv = (col..10).max_by(|&x, &y| a[x][col].abs().partial_cmp(&a[y][col].abs()).unwrap()).unwrap(); a.swap(col, piv);
        for r in 0..10 { if r != col { let f = a[r][col] / a[col][col]; for c in col..11 { a[r][c] -= f * a[col][c]; } } } }
    let mut out = [Bq::default(); 10]; let mut gs = [0f64; 10];
    for k in 0..10 { gs[k] = a[k][10] / a[k][k]; out[k] = geq_filter(k, q, gs[k], fs); }
    (out, gs)
}

pub struct FdnGeq { lines: Vec<Vec<f32>>, pos: [usize; N], eq: Vec<[BqState; 10]>, diffusers: Vec<Allpass> }
impl FdnGeq {
    /// t60_oct: T60 (s) at the 10 GEQ centre frequencies
    pub fn new(fs: f64, t60_oct: &[f64; 10], q: f64) -> (Self, f64) {
        let mut eq = vec![]; let mut max_err: f64 = 0.0;
        for &m in DELAYS.iter() {
            let mut t = [0f64; 10]; for k in 0..10 { t[k] = -60.0 * m as f64 / (t60_oct[k] * fs); }
            let (d, d_db) = geq_design_g(&t, fs, q);
            for k in 0..10 { let got: f64 = d.iter().map(|b| mag_db(b, GEQ_FC[k], fs)).sum(); max_err = max_err.max(((got - t[k]) / t[k]).abs()); }
            let mut st = [BqState::default(); 10];
            let mode = match std::env::var("FILTER_MODE").as_deref() { Ok("df64") => 1u8, Ok("svf32") => 2u8, _ => 0u8 };
            for k in 0..10 { let b = d[k]; st[k].c = [b.b0 as f32, b.b1 as f32, b.b2 as f32, b.a1 as f32, b.a2 as f32];
                st[k].c64 = [b.b0, b.b1, b.b2, b.a1, b.a2]; st[k].mode = mode; st[k].s = geq_filter_svf(k, q, d_db[k], fs); st[k].m0 = if k == 9 { 10f64.powf(d_db[k] / 20.0) as f32 } else { 1.0 }; }
            eq.push(st);
        }
        (FdnGeq { lines: DELAYS.iter().map(|&d| vec![0.0; d]).collect(), pos: [0; N], eq, diffusers: vec![Allpass::new(225, 0.5), Allpass::new(341, 0.5), Allpass::new(441, 0.5), Allpass::new(556, 0.5)] }, max_err)
    }
    #[inline(always)]
    pub fn tick(&mut self, x_in: f32) -> f32 {
        let mut x = x_in; for ap in self.diffusers.iter_mut() { x = ap.tick(x); }
        let mut v = [0f32; N]; let mut out = 0f32;
        for i in 0..N {
            let mut y = self.lines[i][self.pos[i]];
            for b in self.eq[i].iter_mut() { y = b.tick(y); }
            v[i] = y; out += if i & 1 == 0 { y } else { -y };
        }
        hadamard16(&mut v);
        for i in 0..N { let inp = if (i * 7) & 2 == 0 { x } else { -x }; let p = self.pos[i]; self.lines[i][p] = v[i] + inp * 0.25; self.pos[i] = if p + 1 == DELAYS[i] { 0 } else { p + 1 }; }
        out * 0.25
    }
}
