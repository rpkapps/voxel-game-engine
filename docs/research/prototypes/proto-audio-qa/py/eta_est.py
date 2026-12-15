"""Black-box per-partial loss-factor estimator test (numpy). Run: python3 -I eta_est.py"""
import numpy as np
FS = 48000
rng = np.random.default_rng(3)
def synth(freqs, d, amps, dur, noise_db):
    t = np.arange(int(dur * FS)) / FS
    y = np.zeros_like(t)
    for f, dd, a in zip(freqs, d, amps):
        y += a * np.exp(-dd * t) * np.sin(2 * np.pi * f * t + rng.uniform(0, 2 * np.pi))
    y /= np.max(np.abs(y))
    y += 10 ** (noise_db / 20) * rng.standard_normal(len(y))
    return y
def estimate(y, nfft=4096, hop=256, top=8, min_drop=20.0):
    w = np.hanning(nfft)
    frames = np.array([np.abs(np.fft.rfft(y[i:i + nfft] * w)) for i in range(0, len(y) - nfft, hop)])
    fr = np.fft.rfftfreq(nfft, 1 / FS)
    spec0 = frames[:4].max(0)
    # pick strongest local maxima in the first frames
    pk = [k for k in range(2, len(spec0) - 2) if spec0[k] == spec0[k - 2:k + 3].max()]
    pk = sorted(pk, key=lambda k: -spec0[k])[:top]
    out = []
    for k in pk:
        lev = 20 * np.log10(frames[:, k - 1:k + 2].max(1) + 1e-12)
        floor = np.median(lev[-20:])
        # fit from -3 dB below the frame-0 level down to floor+10 dB
        i0 = 2
        valid = np.where(lev > floor + 10)[0]
        if len(valid) < 6:
            continue
        i1 = valid[valid > i0].max() if np.any(valid > i0) else i0
        if lev[i0] - lev[i1] < min_drop:
            continue
        tt = np.arange(i0, i1 + 1) * hop / FS
        slope = np.polyfit(tt, lev[i0:i1 + 1], 1)[0]  # dB/s
        d = -slope / (20 * np.log10(np.e))
        f = fr[k]
        out.append((f, d, 2 * d / (2 * np.pi * f)))
    return out
for name, al, be, f0 in [("steel-like Rayleigh(5,3e-8)", 5, 3e-8, 300), ("wood-like Rayleigh(60,2e-6)", 60, 2e-6, 200), ("const eta=0.01", None, None, 250)]:
    freqs = f0 * np.array([1, 1.63, 2.37, 3.1, 4.55, 5.9, 7.3, 9.8, 12.1, 15.7, 19.2, 24.0])
    w = 2 * np.pi * freqs
    d = (al + be * w * w) / 2 if al is not None else 0.01 * w / 2
    amps = 1 / np.sqrt(np.arange(1, len(freqs) + 1))
    for nd in (-90, -60):
        dur = min(8.0, 1.2 * 6.908 / d.min())
        y = synth(freqs, d, amps, dur, nd)
        est = estimate(y)
        errs = []
        for f, dd, eta in est:
            j = np.argmin(np.abs(freqs - f))
            eta_true = 2 * d[j] / w[j]
            errs.append(100 * (eta / eta_true - 1))
        print(f"{name:<28} noise {nd} dB: {len(est)} partials, eta error % " + ", ".join(f"{e:+.1f}" for e in errs))
