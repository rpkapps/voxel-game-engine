"""Whole-track overview of the timelapse audio: levels, loudness over time, spectrogram, chroma.

Usage: python3 -I overview.py <track.wav> <outdir>
Writes <outdir>/overview.json, <outdir>/overview.npz and PNG figures in <outdir>.
"""
import json
import sys

sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np  # noqa: E402
from common import (read_wav_f32, k_weight_ir, block_loudness, write_png_rgb)  # noqa: E402

wav, outdir = sys.argv[1], sys.argv[2]
x, fs = read_wav_f32(wav)
assert fs == 48000
n = len(x)
L, R = x[:, 0], x[:, 1]
db = lambda v: 10 * np.log10(np.maximum(v, 1e-30))  # noqa: E731
res = {"file": wav, "fs": fs, "samples": n, "duration_s": n / fs}

# ---------------------------------------------------------------- global level statistics
res["sample_peak_dbfs"] = float(20 * np.log10(np.abs(x).max()))
res["rms_dbfs_L"] = float(db((L ** 2).mean()))
res["rms_dbfs_R"] = float(db((R ** 2).mean()))
res["dc_L"] = float(L.mean())
res["dc_R"] = float(R.mean())
res["lr_correlation"] = float(np.corrcoef(L, R)[0, 1])
mid = 0.5 * (L + R)
side = 0.5 * (L - R)
res["side_to_mid_db"] = float(db((side ** 2).sum() / (mid ** 2).sum()))
res["samples_abs_ge_0.999"] = int((np.abs(x) >= 0.999).sum())


def ola_convolve(s, h, block=1 << 20):
    """Chunked overlap-add FFT convolution, output truncated to len(s)."""
    m = len(h)
    nfft = 1 << (block + m - 1 - 1).bit_length()
    H = np.fft.rfft(h, nfft)
    y = np.zeros(len(s) + m)
    for b0 in range(0, len(s), block):
        seg = s[b0:b0 + block]
        yy = np.fft.irfft(np.fft.rfft(seg, nfft) * H, nfft)[: len(seg) + m - 1]
        y[b0:b0 + len(yy)] += yy
    return y[: len(s)]


def true_peak_chunked(s, os=4, block=1 << 18, guard=4096):
    best = 0.0
    for b0 in range(0, len(s), block):
        a = max(0, b0 - guard)
        e = min(len(s), b0 + block + guard)
        seg = s[a:e]
        S = np.fft.rfft(seg)
        m = len(seg) * os
        S2 = np.zeros(m // 2 + 1, dtype=complex)
        S2[: len(S)] = S
        y = np.fft.irfft(S2, m) * os
        lo = (b0 - a) * os
        hi = lo + (min(len(s), b0 + block) - b0) * os
        best = max(best, float(np.abs(y[lo:hi]).max()))
    return 20 * np.log10(best)


res["true_peak_dbtp_4x"] = max(true_peak_chunked(L), true_peak_chunked(R))

h = k_weight_ir()
xk = np.stack([ola_convolve(L, h), ola_convolve(R, h)], axis=1)
tm, lm, msm = block_loudness(xk, fs, 0.4, 0.1)
keep = lm > -70
rel = -0.691 + 10 * np.log10(msm[keep].mean()) - 10
keep2 = keep & (lm > rel)
res["integrated_lufs_approx"] = float(-0.691 + 10 * np.log10(msm[keep2].mean()))
ts, lst, mss = block_loudness(xk, fs, 3.0, 0.1)
k3 = lst > -70
rel3 = -0.691 + 10 * np.log10(mss[k3].mean()) - 20
v = lst[k3 & (lst > rel3)]
res["lra_lu_approx"] = float(np.percentile(v, 95) - np.percentile(v, 10))
res["momentary_max_lufs_approx"] = float(lm.max())
res["shortterm_max_lufs_approx"] = float(lst.max())
res["shortterm_percentiles_lufs"] = {str(p): float(np.percentile(lst, p)) for p in (1, 5, 10, 50, 90, 95, 99)}
res["momentary_min_lufs"] = float(lm.min())
# fraction of 400 ms blocks that are near-silent
res["momentary_blocks_below_-60lufs_frac"] = float((lm < -60).mean())
res["momentary_blocks_below_-50lufs_frac"] = float((lm < -50).mean())
del xk

# ---------------------------------------------------------------- STFT overview (mid), 4096 / 2048
NFFT, HOP = 4096, 2048
w = np.hanning(NFFT + 1)[:-1].astype(np.float32)
nfr = 1 + (n - NFFT) // HOP
midf = mid.astype(np.float32)
M = np.empty((NFFT // 2 + 1, nfr), dtype=np.float32)
step = 2048
for f0 in range(0, nfr, step):
    f1 = min(nfr, f0 + step)
    idx = np.arange(NFFT)[None, :] + HOP * np.arange(f0, f1)[:, None]
    M[:, f0:f1] = np.abs(np.fft.rfft(midf[idx] * w[None, :], axis=1)).T
freqs = np.fft.rfftfreq(NFFT, 1 / fs)
tfr = (np.arange(nfr) * HOP + NFFT / 2) / fs

# log-frequency spectrogram image: 0.5 s per column, 240 log bands 30 Hz - 20 kHz
nb = 240
edges = np.geomspace(30, 20000, nb + 1)
bi = np.digitize(freqs, edges) - 1
P = M.astype(np.float64) ** 2
band = np.zeros((nb, nfr))
for b in range(nb):
    sel = bi == b
    if sel.any():
        band[b] = P[sel].mean(axis=0)
    else:  # band narrower than a bin: nearest bin
        c = np.sqrt(edges[b] * edges[b + 1])
        band[b] = P[np.argmin(np.abs(freqs - c))]
colw = 0.5
ncol = int(np.floor(tfr[-1] / colw))
ci = np.minimum((tfr / colw).astype(int), ncol - 1)
img = np.zeros((nb, ncol))
cnt = np.bincount(ci, minlength=ncol)
for b in range(nb):
    img[b] = np.bincount(ci, weights=band[b], minlength=ncol) / np.maximum(cnt, 1)
imgdb = db(img)
top = np.percentile(imgdb, 99.5)
v = np.clip((imgdb - (top - 80)) / 80, 0, 1)[::-1]
# colormap: black -> blue -> yellow -> white
rgb = np.stack([np.clip(2 * v - 0.6, 0, 1), np.clip(1.8 * v - 0.4, 0, 1), np.clip(np.where(v < 0.5, 2 * v, 2 - 2 * v) + np.clip(3 * v - 2, 0, 1), 0, 1)], -1)
pic = (rgb * 255).astype(np.uint8)
pic = np.repeat(pic, 2, axis=0)
# time ticks every 60 s (white columns at bottom 10 px), frequency ticks at 100/1k/10k
for t in range(0, int(tfr[-1]) + 1, 60):
    c = int(t / colw)
    if c < ncol:
        pic[-12:, c] = 255
for f in (100, 1000, 10000):
    r = nb - 1 - int(np.searchsorted(edges, f))
    pic[2 * r:2 * r + 2, :8] = 255
write_png_rgb(outdir + "/spectrogram_full.png", pic)

# ---------------------------------------------------------------- spectral descriptors per frame
band_lo, band_hi = np.searchsorted(freqs, 40), np.searchsorted(freqs, 16000)
Pb = P[band_lo:band_hi]
fb = freqs[band_lo:band_hi]
Etot = Pb.sum(axis=0) + 1e-30
centroid = (fb[:, None] * Pb).sum(axis=0) / Etot
flat = np.exp(np.log(Pb + 1e-20).mean(axis=0)) / (Pb.mean(axis=0) + 1e-30)
cum = np.cumsum(Pb, axis=0) / Etot
f05 = fb[np.argmax(cum >= 0.05, axis=0)]
f95 = fb[np.argmax(cum >= 0.95, axis=0)]

# peakiness: fraction of power in bins >= 10 dB above the 31-bin moving median (log-frequency independent)
from numpy.lib.stride_tricks import sliding_window_view  # noqa: E402
lo2, hi2 = np.searchsorted(freqs, 50), np.searchsorted(freqs, 5000)
Pl = P[lo2:hi2]
peak_frac = np.zeros(nfr)
r = 15
for f0 in range(0, nfr, 1024):
    blk = Pl[:, f0:f0 + 1024]
    pad = np.pad(blk, ((r, r), (0, 0)), mode="edge")
    med = np.median(sliding_window_view(pad, 2 * r + 1, axis=0), axis=-1)
    loc = (blk >= 10 * med) & (blk >= np.roll(blk, 1, 0)) & (blk >= np.roll(blk, -1, 0))
    peak_frac[f0:f0 + 1024] = (blk * loc).sum(axis=0) / (blk.sum(axis=0) + 1e-30)

np.savez_compressed(outdir + "/overview.npz", tfr=tfr, centroid=centroid, flat=flat, f05=f05, f95=f95,
                    peak_frac=peak_frac, tm=tm, lm=lm, ts=ts, lst=lst, band_img_db=imgdb, edges=edges)
for k, arr in (("centroid_hz", centroid), ("flatness", flat), ("f05_hz", f05), ("f95_hz", f95),
               ("peak_power_fraction_50_5000", peak_frac)):
    res[k + "_percentiles"] = {str(p): float(np.percentile(arr, p)) for p in (5, 25, 50, 75, 95)}
res["stft_overview"] = {"nfft": NFFT, "hop": HOP, "window": "periodic Hann", "channel": "mid (L+R)/2"}
with open(outdir + "/overview.json", "w") as f:
    json.dump(res, f, indent=1)
print(json.dumps(res, indent=1))
