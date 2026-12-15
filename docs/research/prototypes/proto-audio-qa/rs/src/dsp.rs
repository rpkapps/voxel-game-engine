//! Shared DSP helpers for the audio-QA prototype (std only, f64 analysis).
use std::f64::consts::PI;

pub const FS: f64 = 48_000.0;

/// SplitMix64: deterministic, seedable.
pub struct Rng(u64);
impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed ^ 0x9E37_79B9_7F4A_7C15)
    }
    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    pub fn uniform(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.uniform()
    }
    pub fn gauss(&mut self) -> f64 {
        let u1 = self.uniform().max(1e-300);
        let u2 = self.uniform();
        (-2.0 * u1.ln()).sqrt() * (2.0 * PI * u2).cos()
    }
}

/// In-place iterative radix-2 FFT. Twiddles computed directly (no recurrence drift).
pub fn fft(re: &mut [f64], im: &mut [f64], inverse: bool) {
    let n = re.len();
    assert!(n.is_power_of_two() && im.len() == n);
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let sign = if inverse { 1.0 } else { -1.0 };
    let mut len = 2;
    while len <= n {
        let half = len / 2;
        let tw: Vec<(f64, f64)> = (0..half)
            .map(|k| {
                let a = sign * 2.0 * PI * k as f64 / len as f64;
                (a.cos(), a.sin())
            })
            .collect();
        let mut i = 0;
        while i < n {
            for k in 0..half {
                let (cr, ci) = tw[k];
                let (xr, xi) = (re[i + k + half], im[i + k + half]);
                let br = xr * cr - xi * ci;
                let bi = xr * ci + xi * cr;
                let (ar, ai) = (re[i + k], im[i + k]);
                re[i + k] = ar + br;
                im[i + k] = ai + bi;
                re[i + k + half] = ar - br;
                im[i + k + half] = ai - bi;
            }
            i += len;
        }
        len <<= 1;
    }
    if inverse {
        let s = 1.0 / n as f64;
        re.iter_mut().for_each(|x| *x *= s);
        im.iter_mut().for_each(|x| *x *= s);
    }
}

/// Periodic Hann window.
pub fn hann(n: usize) -> Vec<f64> {
    (0..n).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f64 / n as f64).cos()).collect()
}

/// 4-term Blackman-Harris (periodic), sidelobes ~ -92 dB.
pub fn blackman_harris(n: usize) -> Vec<f64> {
    let (a0, a1, a2, a3) = (0.35875, 0.48829, 0.14128, 0.01168);
    (0..n)
        .map(|i| {
            let x = 2.0 * PI * i as f64 / n as f64;
            a0 - a1 * x.cos() + a2 * (2.0 * x).cos() - a3 * (3.0 * x).cos()
        })
        .collect()
}

/// |X[k]|^2 for k in 0..=nfft/2 of windowed frame (zero-padded to nfft).
pub fn power_spectrum(frame: &[f64], win: &[f64], nfft: usize) -> Vec<f64> {
    let mut re = vec![0.0; nfft];
    let mut im = vec![0.0; nfft];
    for (i, (&x, &w)) in frame.iter().zip(win.iter()).enumerate() {
        re[i] = x * w;
    }
    fft(&mut re, &mut im, false);
    (0..=nfft / 2).map(|k| re[k] * re[k] + im[k] * im[k]).collect()
}

/// Zero-phase FFT band filter with raised-cosine edges (edge width = 1/6 octave each side).
pub fn fft_band(x: &[f64], lo: f64, hi: f64, fs: f64) -> Vec<f64> {
    let n = (2 * x.len()).next_power_of_two();
    let mut re = vec![0.0; n];
    let mut im = vec![0.0; n];
    re[..x.len()].copy_from_slice(x);
    fft(&mut re, &mut im, false);
    let e = 2f64.powf(1.0 / 6.0);
    let gain = |f: f64| -> f64 {
        let edge = |f: f64, a: f64, b: f64| -> f64 {
            // 0 at a, 1 at b (log-frequency raised cosine)
            if f <= a {
                0.0
            } else if f >= b {
                1.0
            } else {
                let t = (f / a).ln() / (b / a).ln();
                0.5 - 0.5 * (PI * t).cos()
            }
        };
        if f <= 0.0 {
            return 0.0;
        }
        edge(f, lo / e, lo * e) * (1.0 - edge(f, hi / e, hi * e))
    };
    for k in 0..n {
        let kk = if k <= n / 2 { k } else { n - k };
        let f = kk as f64 * fs / n as f64;
        let g = gain(f);
        re[k] *= g;
        im[k] *= g;
    }
    fft(&mut re, &mut im, true);
    re.truncate(x.len());
    re
}

#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
    z1: f64,
    z2: f64,
}
impl Biquad {
    pub fn new(b0: f64, b1: f64, b2: f64, a1: f64, a2: f64) -> Self {
        Biquad { b0, b1, b2, a1, a2, z1: 0.0, z2: 0.0 }
    }
    #[inline]
    pub fn process(&mut self, x: f64) -> f64 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
    pub fn mag(&self, f: f64, fs: f64) -> f64 {
        let w = 2.0 * PI * f / fs;
        let (c1, s1, c2, s2) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = -(self.b1 * s1 + self.b2 * s2);
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = -(self.a1 * s1 + self.a2 * s2);
        ((nr * nr + ni * ni) / (dr * dr + di * di)).sqrt()
    }
}

pub fn db20(x: f64) -> f64 {
    20.0 * x.abs().max(1e-300).log10()
}
pub fn db10(p: f64) -> f64 {
    10.0 * p.max(1e-300).log10()
}
pub fn rms(x: &[f64]) -> f64 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|v| v * v).sum::<f64>() / x.len() as f64).sqrt()
}
pub fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let n = v.len();
    if n == 0 {
        0.0
    } else if n % 2 == 1 {
        v[n / 2]
    } else {
        0.5 * (v[n / 2 - 1] + v[n / 2])
    }
}

/// FNV-1a 64 over the bit patterns of f32 samples (determinism checks).
pub fn hash_f32(x: &[f32]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for v in x {
        for b in v.to_bits().to_le_bytes() {
            h ^= b as u64;
            h = h.wrapping_mul(0x0000_0100_0000_01B3);
        }
    }
    h
}

/// Quantize to f32 and back (engine renders f32).
pub fn to_f32(x: &[f64]) -> Vec<f64> {
    x.iter().map(|&v| v as f32 as f64).collect()
}
