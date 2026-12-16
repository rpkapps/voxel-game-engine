"""Onset detection on the percussive part and per-event measurements.

Usage: python3 -I events.py <datadir>
Reads mid_perc.wav, mid_harm.wav, track.wav, hpss.npz. Writes <datadir>/events.json and events.npz.

Onsets: odf_p (positive log-band flux of the percussive part, 10.67 ms frames); threshold =
moving median (1.0 s) + max(DELTA_MAD * moving MAD, ABS_FLOOR); local maxima; minimum separation
MIN_SEP; frame percussive power above -75 dBFS. Refinement: first sample where the 0.5 ms envelope
of the percussive signal exceeds 20 % of its maximum within [-20 ms, +40 ms] of the frame time.

Per event (percussive mid signal; segment = onset .. min(next onset, onset + 1.5 s)):
- peak dBFS, attack (onset -> envelope max) ms
- spectrum of the first min(80 ms, segment) (Hann): centroid, bandwidth (std), f05, f95
  (90 % energy band), spectral flatness, band shares <250 Hz, 250-2k, 2k-8k, >8k
- duration: onset -> last time the 5 ms RMS envelope is within 20 dB of its max (truncated flag
  if the next onset arrives first)
- decay rate: least-squares slope of the 5 ms RMS envelope (dB) between the -5 dB and -25 dB
  points after the peak; reported as T60-equivalent = 60 / slope (s); only when that range lies
  inside the segment and spans >= 15 ms
- harmonic-to-percussive power ratio in the segment (context)
"""
import json
import sys

sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np  # noqa: E402
from numpy.lib.stride_tricks import sliding_window_view  # noqa: E402
from common import read_wav_f32  # noqa: E402

dd = sys.argv[1]
FS = 48000
HOP = 512
DELTA_MAD = 4.0
ABS_FLOOR = 1.0
MIN_SEP = 0.05

h = np.load(dd + "/hpss.npz")
odf = h["odf_p"].astype(np.float64)
bandP = h["bandP"].astype(np.float64)
nfr = len(odf)
tf = np.arange(nfr) * HOP / FS
w = int(1.0 * FS / HOP) | 1
r = w // 2
pad = np.pad(odf, r, mode="edge")
win = sliding_window_view(pad, w)
med = np.median(win, axis=-1)
mad = np.median(np.abs(win - med[:, None]), axis=-1)
thr = med + np.maximum(DELTA_MAD * mad, ABS_FLOOR)
pw_db = 10 * np.log10(bandP.sum(0) / (2048 * 0.375 * 2048) + 1e-30)  # rough frame power, dBFS-ish
cand = np.flatnonzero((odf[1:-1] > thr[1:-1]) & (odf[1:-1] >= odf[:-2]) & (odf[1:-1] > odf[2:])) + 1
# minimum separation: keep the larger within MIN_SEP
sep = int(MIN_SEP * FS / HOP)
keep = []
for c in cand:
    if keep and c - keep[-1] < sep:
        if odf[c] > odf[keep[-1]]:
            keep[-1] = c
    else:
        keep.append(c)
keep = np.array(keep)

xp, _ = read_wav_f32(dd + "/mid_perc.wav")
xp = xp[:, 0]
xh, _ = read_wav_f32(dd + "/mid_harm.wav")
xh = xh[:, 0]
n = len(xp)
# 0.5 ms envelope
e05 = np.sqrt(np.convolve(xp ** 2, np.ones(24) / 24, mode="same"))
on = []
for c in keep:
    t = c * HOP
    a, b = max(0, t - int(0.02 * FS)), min(n, t + int(0.04 * FS))
    seg = e05[a:b]
    if seg.max() <= 0:
        continue
    k = int(np.argmax(seg >= 0.2 * seg.max()))
    on.append(a + k)
on = np.array(sorted(set(on)))
# drop refined onsets closer than MIN_SEP
dd_ok = np.concatenate([[True], np.diff(on) >= int(MIN_SEP * FS)])
on = on[dd_ok]

freqs = None
rows = []
for i, s in enumerate(on):
    nxt = on[i + 1] if i + 1 < len(on) else n
    e = min(nxt, s + int(1.5 * FS))
    seg = xp[s:e]
    if len(seg) < int(0.01 * FS):
        continue
    hseg = xh[s:e]
    row = {"t": round(s / FS, 4)}
    row["peak_dbfs"] = float(20 * np.log10(np.abs(seg).max() + 1e-30))
    env = e05[s:e]
    row["attack_ms"] = float(np.argmax(env) / FS * 1000)
    m = min(len(seg), int(0.08 * FS))
    nfft = 4096
    ww = np.hanning(m)
    X = np.abs(np.fft.rfft(seg[:m] * ww, nfft)) ** 2
    f = np.fft.rfftfreq(nfft, 1 / FS)
    sel = (f >= 30) & (f <= 20000)
    Xs, fs_ = X[sel], f[sel]
    tot = Xs.sum() + 1e-30
    cen = (fs_ * Xs).sum() / tot
    row["centroid_hz"] = float(cen)
    row["bandwidth_hz"] = float(np.sqrt(((fs_ - cen) ** 2 * Xs).sum() / tot))
    cum = np.cumsum(Xs) / tot
    row["f05_hz"] = float(fs_[np.argmax(cum >= 0.05)])
    row["f95_hz"] = float(fs_[np.argmax(cum >= 0.95)])
    row["flatness"] = float(np.exp(np.log(Xs + 1e-30).mean()) / (Xs.mean() + 1e-30))
    for nm, lo, hi in (("lt250", 0, 250), ("250_2k", 250, 2000), ("2k_8k", 2000, 8000), ("gt8k", 8000, 20001)):
        row["share_" + nm] = float(Xs[(fs_ >= lo) & (fs_ < hi)].sum() / tot)
    # 5 ms RMS envelope (dB), 1 ms hop
    hop1 = 48
    L5 = 240
    if len(seg) >= L5 + hop1:
        fr5 = sliding_window_view(seg, L5)[::hop1]
        edb = 10 * np.log10((fr5 ** 2).mean(1) + 1e-30)
        pk = int(np.argmax(edb))
        above = np.flatnonzero(edb >= edb[pk] - 20)
        last = int(above.max())
        row["duration_ms"] = float((last * hop1 + L5) / FS * 1000)
        row["truncated"] = bool(last >= len(edb) - 2 and nxt - s < int(1.5 * FS))
        post = edb[pk:]
        i5 = np.flatnonzero(post <= edb[pk] - 5)
        i25 = np.flatnonzero(post <= edb[pk] - 25)
        if len(i5) and len(i25) and i25[0] - i5[0] >= 15:
            xs = np.arange(i5[0], i25[0]) * hop1 / FS
            ys = post[i5[0]:i25[0]]
            slope = np.polyfit(xs, ys, 1)[0]
            row["decay_db_per_s"] = float(-slope)
            row["t60_equiv_s"] = float(60.0 / -slope) if slope < 0 else None
    else:
        row["duration_ms"] = float(len(seg) / FS * 1000)
        row["truncated"] = True
    row["harm_to_perc_db"] = float(10 * np.log10(((hseg ** 2).sum() + 1e-30) / ((seg ** 2).sum() + 1e-30)))
    row["ioi_next_s"] = float((nxt - s) / FS) if nxt < n else None
    rows.append(row)

res = {"params": {"odf": "odf_p", "median_window_s": 1.0, "delta_mad": DELTA_MAD, "abs_floor": ABS_FLOOR,
                  "min_sep_s": MIN_SEP, "refine": "20% of 0.5 ms envelope max in [-20, +40] ms"},
       "n_events": len(rows), "events": rows}
for name, a, b in (("A", 0, 331.45), ("B", 331.6, 798.1)):
    tt = np.array([x["t"] for x in rows])
    sel = (tt >= a) & (tt < b)
    res["count_" + name] = int(sel.sum())
    res["rate_per_s_" + name] = float(sel.sum() / (b - a))
with open(dd + "/events.json", "w") as f:
    json.dump(res, f)
print({k: v for k, v in res.items() if k != "events"})
