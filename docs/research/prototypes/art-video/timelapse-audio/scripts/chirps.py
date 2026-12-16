"""Narrowband frequency-modulated elements ("chirps", bird-call-like) in 1.5-8 kHz, tracked in the mix.

Usage: python3 -I chirps.py <datadir> [band_lo_hz=1500] [band_hi_hz=8000] [out=chirps.json]
STFT 1024 / 128 (Hann; 46.9 Hz bins, 2.67 ms hop) of the mid channel. A frame is active when its
strongest bin in 1.5-8 kHz is >= 18 dB above the median of that band in the same frame and >= -95 dBFS.
Active frames are linked into tracks when the peak frequency moves <= 250 Hz between frames (gaps of
up to 2 frames allowed). Tracks >= 20 ms are kept. Per track: duration, start/end/min/max peak
frequency, mean |df/dt|, peak level. Writes <datadir>/chirps.json.
"""
import json
import sys

sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np  # noqa: E402
from common import read_wav_f32  # noqa: E402

dd = sys.argv[1]
BLO = float(sys.argv[2]) if len(sys.argv) > 2 else 1500.0
BHI = float(sys.argv[3]) if len(sys.argv) > 3 else 8000.0
OUT = sys.argv[4] if len(sys.argv) > 4 else "chirps.json"
x, fs = read_wav_f32(dd + "/track.wav")
m = x.mean(1)
del x
NFFT, HOP = 1024, 128
w = np.hanning(NFFT + 1)[:-1]
freqs = np.fft.rfftfreq(NFFT, 1 / fs)
lo, hi = np.searchsorted(freqs, BLO), np.searchsorted(freqs, BHI)
nfr = 1 + (len(m) - NFFT) // HOP
pk_f = np.zeros(nfr)
pk_db = np.full(nfr, -300.0)
contrast = np.zeros(nfr)
norm = (w.sum() / 2) ** 2
for f0 in range(0, nfr, 8192):
    f1 = min(nfr, f0 + 8192)
    idx = np.arange(NFFT)[None, :] + HOP * np.arange(f0, f1)[:, None]
    S = np.abs(np.fft.rfft(m[idx] * w, axis=1)) ** 2 / norm
    band = S[:, lo:hi]
    k = band.argmax(1)
    pv = band[np.arange(len(k)), k]
    # parabolic interpolation on log power
    kk = np.clip(k, 1, band.shape[1] - 2)
    a = np.log(band[np.arange(len(k)), kk - 1] + 1e-30)
    b = np.log(band[np.arange(len(k)), kk] + 1e-30)
    c = np.log(band[np.arange(len(k)), kk + 1] + 1e-30)
    den = a - 2 * b + c
    delta = np.where(np.abs(den) > 1e-12, 0.5 * (a - c) / np.where(np.abs(den) > 1e-12, den, 1), 0.0)
    pk_f[f0:f1] = (lo + kk + delta) * fs / NFFT
    pk_db[f0:f1] = 10 * np.log10(pv + 1e-30)
    contrast[f0:f1] = 10 * np.log10(pv / (np.median(band, axis=1) + 1e-30))
act = (contrast >= 18) & (pk_db >= -95)
tracks = []
cur = None
gap = 0
for i in range(nfr):
    if act[i] and cur is not None and abs(pk_f[i] - cur["f"][-1]) <= 250:
        cur["i"].append(i); cur["f"].append(pk_f[i]); cur["db"].append(pk_db[i]); gap = 0
    elif act[i]:
        if cur is not None:
            tracks.append(cur)
        cur = {"i": [i], "f": [pk_f[i]], "db": [pk_db[i]]}; gap = 0
    else:
        if cur is not None:
            gap += 1
            if gap > 2:
                tracks.append(cur); cur = None; gap = 0
if cur is not None:
    tracks.append(cur)
rows = []
for tr in tracks:
    dur = (tr["i"][-1] - tr["i"][0] + 1) * HOP / fs
    if dur < 0.02:
        continue
    f = np.array(tr["f"])
    t = np.array(tr["i"]) * HOP / fs + NFFT / 2 / fs
    slope = np.abs(np.diff(f)).sum() / max(dur, 1e-9)
    rows.append({"t": round(float(t[0]), 4), "dur_ms": round(dur * 1000, 1), "f_start": round(float(f[0])), "f_end": round(float(f[-1])),
                 "f_min": round(float(f.min())), "f_max": round(float(f.max())), "fm_abs_hz_per_s": round(float(slope)),
                 "peak_dbfs_bin": round(float(max(tr["db"])), 1)})
res = {"params": {"nfft": NFFT, "hop": HOP, "band_hz": [BLO, BHI], "contrast_db": 18, "floor_dbfs_bin": -95,
                  "link_hz": 250, "gap_frames": 2, "min_dur_ms": 20}, "n": len(rows)}
for name, a, b in (("A", 0, 331.4), ("B", 331.7, 797)):
    rr = [r for r in rows if a <= r["t"] < b]
    res["count_" + name] = len(rr)
    res["rate_per_min_" + name] = round(len(rr) / (b - a) * 60, 1)
    for k in ("dur_ms", "f_start", "f_end", "f_min", "f_max", "fm_abs_hz_per_s", "peak_dbfs_bin"):
        v = np.array([r[k] for r in rr], dtype=float)
        res[k + "_p10_25_50_75_90_" + name] = [round(float(np.percentile(v, p)), 1) for p in (10, 25, 50, 75, 90)] if len(v) else None
    bw = np.array([r["f_max"] - r["f_min"] for r in rr], dtype=float)
    res["f_span_p25_50_75_" + name] = [round(float(np.percentile(bw, p))) for p in (25, 50, 75)] if len(bw) else None
res["tracks"] = rows
with open(dd + "/" + OUT, "w") as f:
    json.dump(res, f)
print(json.dumps({k: v for k, v in res.items() if k != "tracks"}, indent=1))
