//! Per-voice DSP chain microbenchmarks (block-based, 48 kHz, f32):
//! Doppler/propagation delay (cubic Lagrange fractional read), 3 biquads (propagation EQ),
//! per-sample gain ramp, and spatialisation: (a) binaural FIR (min-phase HRIR, N taps x 2 ears,
//! with crossfade between old/new HRIR) or (b) ambisonic encode (order 1 or 3) into a shared bus.

#[derive(Clone, Copy)]
pub struct Biquad { b0: f32, b1: f32, b2: f32, a1: f32, a2: f32, z1: f32, z2: f32 }
impl Biquad {
    pub fn peaking(f: f32, q: f32, db: f32, fs: f32) -> Self {
        let a = 10f32.powf(db / 40.0); let w = 2.0 * std::f32::consts::PI * f / fs; let al = w.sin() / (2.0 * q);
        let a0 = 1.0 + al / a;
        Biquad { b0: (1.0 + al * a) / a0, b1: -2.0 * w.cos() / a0, b2: (1.0 - al * a) / a0, a1: -2.0 * w.cos() / a0, a2: (1.0 - al / a) / a0, z1: 0.0, z2: 0.0 }
    }
    #[inline(always)]
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1; self.z1 = self.b1 * x - self.a1 * y + self.z2; self.z2 = self.b2 * x - self.a2 * y; y
    }
}

pub struct Voice {
    pub ring: Vec<f32>, pub wpos: usize, pub delay: f32, pub ddelay: f32,
    pub eq: [Biquad; 3], pub gain: f32, pub dgain: f32,
    pub hist: Vec<f32>, // input history for FIR (2*taps for linear access)
    pub hl: Vec<f32>, pub hr: Vec<f32>, pub hl2: Vec<f32>, pub hr2: Vec<f32>,
}
pub const RING: usize = 1 << 16; // 1.36 s at 48 kHz (max propagation delay ~ 467 m)

impl Voice {
    pub fn new(taps: usize, seed: u32) -> Self {
        let mut s = seed; let mut rnd = || { s = s.wrapping_mul(1664525).wrapping_add(1013904223); (s >> 8) as f32 / 16777216.0 - 0.5 };
        let mut v = Voice { ring: vec![0.0; RING], wpos: 0, delay: 1000.5, ddelay: 0.013, eq: [Biquad::peaking(250.0, 0.7, -3.0, 48000.0), Biquad::peaking(1000.0, 0.7, -6.0, 48000.0), Biquad::peaking(4000.0, 0.7, -9.0, 48000.0)],
            gain: 0.5, dgain: 1e-6, hist: vec![0.0; 2 * taps.max(1)], hl: vec![0.0; taps], hr: vec![0.0; taps], hl2: vec![0.0; taps], hr2: vec![0.0; taps] };
        for i in 0..taps { v.hl[i] = rnd() * (-(i as f32) / 20.0).exp(); v.hr[i] = rnd() * (-(i as f32) / 20.0).exp(); v.hl2[i] = v.hl[i] * 0.9; v.hr2[i] = v.hr[i] * 1.1; }
        v
    }
    /// Common front end: write input, fractional-delay read (cubic Lagrange), EQ, gain ramp.
    #[inline(always)]
    pub fn front(&mut self, x: f32) -> f32 {
        self.ring[self.wpos] = x;
        let rp = self.wpos as f32 - self.delay + RING as f32;
        let ip = rp as usize; let fr = rp - ip as f32;
        let m = RING - 1;
        let (y0, y1, y2, y3) = (self.ring[(ip + m) & m], self.ring[ip & m], self.ring[(ip + 1) & m], self.ring[(ip + 2) & m]);
        // 4-point, 3rd-order Lagrange
        let d = fr;
        let c0 = -d * (d - 1.0) * (d - 2.0) / 6.0; let c1 = (d + 1.0) * (d - 1.0) * (d - 2.0) / 2.0;
        let c2 = -(d + 1.0) * d * (d - 2.0) / 2.0; let c3 = (d + 1.0) * d * (d - 1.0) / 6.0;
        let mut y = c0 * y0 + c1 * y1 + c2 * y2 + c3 * y3;
        self.wpos = (self.wpos + 1) & m; self.delay += self.ddelay;
        for b in self.eq.iter_mut() { y = b.tick(y); }
        y *= self.gain; self.gain += self.dgain; y
    }
}

/// Binaural FIR on a block, with linear crossfade between two HRIR pairs (worst case: always fading).
pub fn process_binaural(v: &mut Voice, input: &[f32], outl: &mut [f32], outr: &mut [f32], crossfade: bool) {
    let taps = v.hl.len(); let n = input.len();
    for i in 0..n {
        let y = v.front(input[i]);
        // shift-free history: keep a 2*taps mirrored buffer
        v.hist.copy_within(0..2 * taps - 1, 1); v.hist[0] = y;
        let h = &v.hist[0..taps];
        let (mut l, mut r) = (0f32, 0f32);
        for k in 0..taps { l += h[k] * v.hl[k]; r += h[k] * v.hr[k]; }
        if crossfade {
            let (mut l2, mut r2) = (0f32, 0f32);
            for k in 0..taps { l2 += h[k] * v.hl2[k]; r2 += h[k] * v.hr2[k]; }
            let a = i as f32 / n as f32; l = l * (1.0 - a) + l2 * a; r = r * (1.0 - a) + r2 * a;
        }
        outl[i] += l; outr[i] += r;
    }
}

/// Block-FIR variant: front-end into a scratch block, then convolution with contiguous history (vectorisable).
/// If crossfade, two HRIR pairs are convolved and linearly crossfaded across the block.
pub fn process_binaural_block(v: &mut Voice, input: &[f32], scratch: &mut Vec<f32>, outl: &mut [f32], outr: &mut [f32], crossfade: bool) {
    let taps = v.hl.len(); let n = input.len(); let scalar = SCALAR.with(|s| *s);
    scratch.clear(); scratch.extend_from_slice(&v.hist[0..taps - 1]); // previous taps-1 samples (oldest first)
    for &x in input.iter() { let y = v.front(x); scratch.push(y); }
    for i in 0..n {
        let w = &scratch[i..i + taps];
        let (mut l, mut r) = if scalar { let (mut l, mut r) = (0f32, 0f32); for k in 0..taps { l += w[k] * v.hl[k]; r += w[k] * v.hr[k]; } (l, r) } else { (dot8(w, &v.hl), dot8(w, &v.hr)) };
        if crossfade {
            let (l2, r2) = (dot8(w, &v.hl2), dot8(w, &v.hr2));
            let a = i as f32 / n as f32; l = l * (1.0 - a) + l2 * a; r = r * (1.0 - a) + r2 * a;
        }
        outl[i] += l; outr[i] += r;
    }
    let len = scratch.len(); v.hist[0..taps - 1].copy_from_slice(&scratch[len - (taps - 1)..len]);
}

/// Ambisonic encode into an (order+1)^2-channel bus (real SH gains assumed precomputed and ramped).
pub fn process_ambi(v: &mut Voice, input: &[f32], gains: &[f32], bus: &mut [Vec<f32>]) {
    let nch = gains.len();
    for (i, &x) in input.iter().enumerate() {
        let y = v.front(x);
        for c in 0..nch { bus[c][i] += y * gains[c]; }
    }
}

/// Dot product with 8 independent accumulators (lets LLVM vectorise without fast-math).
#[inline(always)]
pub fn dot8(a: &[f32], b: &[f32]) -> f32 {
    let mut acc = [0f32; 8];
    for (x, y) in a.chunks_exact(8).zip(b.chunks_exact(8)) { for i in 0..8 { acc[i] += x[i] * y[i]; } }
    let mut s = 0f32; for v in acc { s += v; }
    for (x, y) in a.chunks_exact(8).remainder().iter().zip(b.chunks_exact(8).remainder()) { s += x * y; }
    s
}

thread_local! { static SCALAR: bool = std::env::var_os("FIR_SCALAR").is_some(); }
