"""Connected components of near-identical events (r >= 0.9) from sample_reuse, recomputed, excluding
pairs whose time difference equals a verified whole-mix repeat lag (+-0.1 s).
Usage: python3 -I reuse_components.py <datadir> <set> <signal>"""
import json, sys, subprocess
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np
from common import read_wav_f32
dd, which, sig = sys.argv[1], sys.argv[2], sys.argv[3]
ev = json.load(open(dd + "/events_clustered.json"))["events"]
if which == "A_strong":
    sel = [e for e in ev if e["t"] < 331.4 and e["peak_dbfs"] >= -35]
else:
    fs_ = json.load(open(dd + "/footsteps.json")); P = fs_["acf_peak_period_s"]
    cand = [e for e in ev if e["t"] >= 331.7 and e["harm_to_perc_db"] <= -3 and e["centroid_hz"] <= 1500 and e["peak_dbfs"] >= -40]
    t = np.array([e["t"] for e in cand])
    sel = [cand[i] for i in range(len(cand)) if any(abs(x - P) <= 0.15 * P for x in ([t[i]-t[i-1]] if i > 0 else []) + ([t[i+1]-t[i]] if i+1 < len(t) else []))]
x, fs = read_wav_f32(dd + ("/track.wav" if sig == "mix" else "/mid_perc.wav"))
m = x.mean(1) if sig == "mix" else x[:, 0]
L = int(0.12 * fs)
X = []
for e in sel:
    s = int((e["t"] - 0.005) * fs); seg = m[s:s + L] * np.hanning(L)
    y = np.fft.irfft(np.fft.rfft(seg)[: L // 8 + 1], L // 4); X.append(y / (np.linalg.norm(y) + 1e-30))
X = np.array(X, dtype=np.float32); n, Ls = X.shape
nfft = 1 << int(np.ceil(np.log2(2 * Ls))); F = np.fft.rfft(X, nfft, axis=1).astype(np.complex64)
R = np.zeros((n, n), np.float32)
for i0 in range(0, n, 16):
    xc = np.fft.irfft(F[i0:i0+16, None, :] * np.conj(F[None]), nfft, axis=2)
    R[i0:i0+16] = np.concatenate([xc[..., :37], xc[..., -36:]], axis=2).max(2)
np.fill_diagonal(R, -1)
T = np.array([e["t"] for e in sel])
lags = [52.882, 60.0006, 67.2006, 131.7606, 184.642]
D = np.abs(T[:, None] - T[None, :])
mixrep = np.zeros_like(R, bool)
for lg in lags: mixrep |= np.abs(D - lg) <= 0.1
A = (R >= 0.9) & ~mixrep
par = list(range(n))
def f(i):
    while par[i] != i: par[i] = par[par[i]]; i = par[i]
    return i
for i, j in np.argwhere(np.triu(A, 1)): par[f(i)] = f(j)
comps = {}
for i in range(n):
    if A[i].any(): comps.setdefault(f(i), []).append(i)
cl = sorted(comps.values(), key=len, reverse=True)
res = {"set": which, "signal": sig, "n": int(n), "pairs_excluded_as_mix_repeat": int(np.triu((R >= 0.9) & mixrep, 1).sum()),
       "pairs_r_ge_0.9_after_exclusion": int(np.triu(A, 1).sum()), "events_in_groups": int(sum(len(c) for c in cl)),
       "groups": [{"size": len(c), "times": [round(float(T[i]), 3) for i in sorted(c, key=lambda k: T[k])][:12],
                   "centroid_hz_med": round(float(np.median([sel[i]["centroid_hz"] for i in c]))),
                   "f05_f95_med": [round(float(np.median([sel[i]["f05_hz"] for i in c]))), round(float(np.median([sel[i]["f95_hz"] for i in c])))],
                   "dur_ms_med": round(float(np.median([sel[i]["duration_ms"] for i in c])), 1),
                   "peak_dbfs_med": round(float(np.median([sel[i]["peak_dbfs"] for i in c])), 1)} for c in cl[:12]]}
print(json.dumps(res, indent=1))
json.dump(res, open(dd + "/reuse_groups_%s_%s.json" % (which, sig), "w"), indent=1)
