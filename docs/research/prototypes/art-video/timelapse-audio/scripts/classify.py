"""Windowed descriptors for music / game sound / ambience classification over the whole track.

Usage: python3 -I classify.py <datadir>
Reads <datadir>/track.wav, mid_harm.wav, hpss.npz, overview.npz. Writes <datadir>/classify.npz and
<datadir>/classify.json.

Descriptors (all on the mid channel):
- chroma from spectral peaks of the HARMONIC part (STFT 8192/2048, 55-4200 Hz, peaks >= 10 dB above a
  31-bin moving median, parabolic interpolation on log magnitude); weight = peak magnitude
- tuning: deviation of each peak from the nearest A440 equal-tempered pitch, in cents
- key clarity: max Pearson correlation of a window's chroma with the 24 Krumhansl-Kessler key profiles
- chroma stability: cosine similarity of chroma between consecutive 1 s blocks inside each window
- harmonic fraction: harmonic / (harmonic + percussive) power from the HPSS soft masks
- pulse clarity: max of the normalised autocorrelation of the onset-strength envelope over lags
  0.25-2.0 s (30-240 BPM) in 12 s windows; tempo = 60 / best lag
- stationarity: mean over 40 log bands of the std (dB) of band power across 0.5 s sub-blocks
"""
import json
import sys

sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np  # noqa: E402
from numpy.lib.stride_tricks import sliding_window_view  # noqa: E402
from common import read_wav_f32  # noqa: E402

dd = sys.argv[1]
FS = 48000
xh, _ = read_wav_f32(dd + "/mid_harm.wav")
xh = xh[:, 0]
n = len(xh)
NFFT, HOP = 8192, 2048
w = np.hanning(NFFT + 1)[:-1]
nfr = 1 + (n - NFFT) // HOP
freqs = np.fft.rfftfreq(NFFT, 1 / FS)
lo, hi = np.searchsorted(freqs, 55), np.searchsorted(freqs, 4200)
chroma = np.zeros((12, nfr))
tun_dev = []  # (frame, cents, weight)
pk_count = np.zeros(nfr)
r = 15
for f0 in range(0, nfr, 512):
    f1 = min(nfr, f0 + 512)
    idx = np.arange(NFFT)[None, :] + HOP * np.arange(f0, f1)[:, None]
    S = np.abs(np.fft.rfft(xh[idx] * w, axis=1)).T  # bins x frames
    Sl = S[: hi + r + 2]
    med = np.median(sliding_window_view(np.pad(Sl, ((r, r), (0, 0)), mode="edge"), 2 * r + 1, axis=0), axis=-1)
    core = Sl[1:-1]
    medc = med[1:-1]
    ispk = (core > Sl[:-2]) & (core >= Sl[2:]) & (core > 3.16 * medc)  # >= 10 dB above median
    binno = np.arange(1, Sl.shape[0] - 1)
    ispk &= ((binno >= lo) & (binno < hi))[:, None]
    bi, fi = np.nonzero(ispk)
    a = np.log(Sl[bi, fi] + 1e-20)
    b_ = np.log(Sl[bi + 1, fi] + 1e-20)
    c_ = np.log(Sl[bi + 2, fi] + 1e-20)
    den = a - 2 * b_ + c_
    delta = np.where(np.abs(den) > 1e-12, 0.5 * (a - c_) / den, 0.0)
    kbin = bi + 1 + delta
    fpk = kbin * FS / NFFT
    mag = Sl[bi + 1, fi]
    ok = (fpk >= 55) & (fpk <= 4200)
    fpk, mag, fi = fpk[ok], mag[ok], fi[ok]
    midi = 69 + 12 * np.log2(fpk / 440.0)
    pc = np.round(midi).astype(int) % 12
    cents = 100 * (midi - np.round(midi))
    np.add.at(chroma, (pc, f0 + fi), mag)
    np.add.at(pk_count, f0 + fi, 1)
    tun_dev.append(np.stack([f0 + fi, cents, mag, fpk], 1))
tun_dev = np.concatenate(tun_dev)
tch = (np.arange(nfr) * HOP + NFFT / 2) / FS

# Krumhansl-Kessler profiles
maj = np.array([6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88])
mnr = np.array([6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17])
profiles = np.array([np.roll(maj, k) for k in range(12)] + [np.roll(mnr, k) for k in range(12)])
names = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"]
pnames = [nm + " maj" for nm in names] + [nm + " min" for nm in names]


def corr_rows(v, P):
    v = v - v.mean()
    Pz = P - P.mean(axis=1, keepdims=True)
    return (Pz @ v) / (np.linalg.norm(Pz, axis=1) * np.linalg.norm(v) + 1e-30)


# HPSS products and overview
h = np.load(dd + "/hpss.npz")
ov = np.load(dd + "/overview.npz")
tf = np.arange(len(h["odf_p"])) * 512 / FS
BP, BH = h["bandP"].astype(np.float64), h["bandH"].astype(np.float64)

WIN, STEP = 5.0, 2.5
starts = np.arange(0, n / FS - WIN + 1e-9, STEP)
rows = []
for t0 in starts:
    t1 = t0 + WIN
    sel = (tch >= t0) & (tch < t1)
    cv = chroma[:, sel].sum(axis=1)
    tot = cv.sum()
    row = {"t0": float(t0)}
    # chroma clarity: share of the strongest pitch class; entropy (bits)
    if tot > 0:
        p = cv / tot
        row["chroma_max_share"] = float(p.max())
        row["chroma_entropy_bits"] = float(-(p[p > 0] * np.log2(p[p > 0])).sum())
        cc = corr_rows(cv, profiles)
        row["key_clarity"] = float(cc.max())
        row["key"] = pnames[int(cc.argmax())]
    else:
        row["chroma_max_share"] = 0.0
        row["chroma_entropy_bits"] = float(np.log2(12))
        row["key_clarity"] = 0.0
        row["key"] = "-"
    # chroma stability between consecutive 1 s blocks
    sims = []
    for k in range(int(WIN) - 1):
        s1 = (tch >= t0 + k) & (tch < t0 + k + 1)
        s2 = (tch >= t0 + k + 1) & (tch < t0 + k + 2)
        a1, a2 = chroma[:, s1].sum(1), chroma[:, s2].sum(1)
        if a1.sum() > 0 and a2.sum() > 0:
            sims.append(float(a1 @ a2 / (np.linalg.norm(a1) * np.linalg.norm(a2))))
    row["chroma_stability"] = float(np.mean(sims)) if sims else 0.0
    row["peaks_per_frame"] = float(pk_count[sel].mean())
    # harmonic fraction
    sf = (tf >= t0) & (tf < t1)
    eh, ep = BH[:, sf].sum(), BP[:, sf].sum()
    row["harm_frac"] = float(eh / (eh + ep + 1e-30))
    # stationarity: std over 0.5 s sub-blocks of log band power (dB), averaged over bands
    Ball = BH[:, sf] + BP[:, sf]
    nb = Ball.shape[1] // 47
    if nb >= 4:
        sub = Ball[:, : nb * 47].reshape(40, nb, 47).mean(axis=2)
        lg = 10 * np.log10(sub + 1e-20)
        row["nonstationarity_db"] = float(lg.std(axis=1).mean())
    # loudness: momentary blocks inside window
    sm = (ov["tm"] + 0.2 >= t0) & (ov["tm"] + 0.2 < t1)
    lmv = ov["lm"][sm]
    lmv = lmv[np.isfinite(lmv)]
    row["momentary_lufs_mean_power"] = float(10 * np.log10(np.mean(10 ** ((lmv + 0.691) / 10))) - 0.691) if len(lmv) else -200.0
    row["momentary_lufs_std"] = float(lmv.std()) if len(lmv) else 0.0
    so = (ov["tfr"] >= t0) & (ov["tfr"] < t1)
    row["peak_frac"] = float(ov["peak_frac"][so].mean())
    row["log10_flatness_median"] = float(np.median(np.log10(ov["flat"][so] + 1e-12)))
    row["centroid_median_hz"] = float(np.median(ov["centroid"][so]))
    rows.append(row)

# pulse clarity / tempo in 12 s windows, 6 s hop, for three onset envelopes
fr = FS / 512.0
lag_lo, lag_hi = int(0.25 * fr), int(2.0 * fr)
pulse = []
for t0 in np.arange(0, n / FS - 12 + 1e-9, 6.0):
    sf = (tf >= t0) & (tf < t0 + 12)
    out = {"t0": float(t0)}
    for key in ("odf_all", "odf_h", "odf_p"):
        e = h[key][sf].astype(np.float64)
        e = e - e.mean()
        ac = np.correlate(e, e, mode="full")[len(e) - 1:]
        if ac[0] <= 0:
            out[key + "_pulse"] = 0.0
            out[key + "_bpm"] = 0.0
            continue
        # unbiased normalisation
        acn = ac / ac[0] * len(e) / (len(e) - np.arange(len(e)))
        seg = acn[lag_lo:lag_hi]
        k = int(seg.argmax())
        out[key + "_pulse"] = float(seg[k])
        out[key + "_bpm"] = float(60.0 / ((lag_lo + k) / fr))
    pulse.append(out)

res = {"window_s": WIN, "step_s": STEP, "rows": rows, "pulse_12s": pulse}
# tuning histograms per part (weights = peak magnitude), strongest peaks only (top 20% by magnitude)
tt = tch[tun_dev[:, 0].astype(int)]
for name, a, b in (("A", 0, 331.5), ("B", 331.6, 798.1)):
    s = (tt >= a) & (tt < b) & (tun_dev[:, 3] >= 250)  # >= 250 Hz: bin width <= 41 cents
    c, m = tun_dev[s, 1], tun_dev[s, 2]
    thr = np.percentile(m, 80)
    c2, m2 = c[m >= thr], m[m >= thr]
    hist, edges = np.histogram(c2, bins=np.arange(-50, 51, 10), weights=m2)
    res["tuning_hist_" + name] = {"%d..%d" % (edges[i], edges[i + 1]): float(hist[i] / hist.sum()) for i in range(len(hist))}
    # circular mean of deviation (period 100 cents)
    ang = 2 * np.pi * c2 / 100
    zc = (m2 * np.exp(1j * ang)).sum() / m2.sum()
    res["tuning_circmean_cents_" + name] = float(np.angle(zc) * 100 / (2 * np.pi))
    res["tuning_resultant_len_" + name] = float(abs(zc))
    res["tuning_n_peaks_" + name] = int(len(c2))
np.savez_compressed(dd + "/classify.npz", chroma=chroma.astype(np.float32), tch=tch, tun=tun_dev.astype(np.float32))
with open(dd + "/classify.json", "w") as f:
    json.dump(res, f, indent=1)
print({k: v for k, v in res.items() if k not in ("rows", "pulse_12s")})
