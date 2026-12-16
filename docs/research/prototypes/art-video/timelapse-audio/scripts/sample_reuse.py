"""Do identical recorded samples recur? Pairwise waveform similarity of event snippets.

Usage: python3 -I sample_reuse.py <datadir> <set: A_strong|B_steps> <signal: mix|perc>
Snippet: 120 ms from 5 ms before the onset, mid channel, band-limited to 6 kHz by FFT truncation and
resampled to 12 kHz, L2-normalised. Similarity = max normalised cross-correlation over +-3 ms.
Reports the distribution of each event's best match (nearest neighbour) and of all pairs, and the
number of pairs with r >= 0.9 / 0.8. Repeated recordings of one sample give r near 1 when the
background is weak; different recordings of similar impacts typically give much lower r.
"""
import json
import sys

sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np  # noqa: E402
from common import read_wav_f32  # noqa: E402

dd, which, sig = sys.argv[1], sys.argv[2], sys.argv[3]
ev = json.load(open(dd + "/events_clustered.json"))["events"]
if which == "A_strong":
    sel = [e for e in ev if e["t"] < 331.4 and e["peak_dbfs"] >= -35]
else:
    fs_ = json.load(open(dd + "/footsteps.json"))
    cand = [e for e in ev if e["t"] >= 331.7 and e["harm_to_perc_db"] <= -3 and e["centroid_hz"] <= 1500 and e["peak_dbfs"] >= -40]
    t = np.array([e["t"] for e in cand])
    P = fs_["acf_peak_period_s"]
    sel = [cand[i] for i in range(len(cand)) if any(abs(x - P) <= 0.15 * P for x in
           ([t[i] - t[i - 1]] if i > 0 else []) + ([t[i + 1] - t[i]] if i + 1 < len(t) else []))]
if sig == "mix":
    x, fs = read_wav_f32(dd + "/track.wav")
    m = x.mean(1)
    del x
else:
    x, fs = read_wav_f32(dd + "/mid_perc.wav")
    m = x[:, 0]
L = int(0.12 * fs)
snips = []
for e in sel:
    s = int((e["t"] - 0.005) * fs)
    seg = m[s:s + L] * np.hanning(L)
    S = np.fft.rfft(seg)
    nkeep = int(6000 / (fs / L)) + 1
    y = np.fft.irfft(S[:nkeep], (nkeep - 1) * 2) if False else np.fft.irfft(S[: L // 8 + 1], L // 4)
    y = y / (np.linalg.norm(y) + 1e-30)
    snips.append(y)
X = np.array(snips, dtype=np.float32)
n, Ls = X.shape
nfft = 1 << int(np.ceil(np.log2(2 * Ls)))
F = np.fft.rfft(X, nfft, axis=1).astype(np.complex64)
maxlag = int(0.003 * 12000)
R = np.zeros((n, n), dtype=np.float32)
for i0 in range(0, n, 16):
    i1 = min(n, i0 + 16)
    xc = np.fft.irfft(F[i0:i1, None, :] * np.conj(F[None, :, :]), nfft, axis=2)
    lagwin = np.concatenate([xc[..., : maxlag + 1], xc[..., -maxlag:]], axis=2)
    R[i0:i1] = lagwin.max(axis=2)
np.fill_diagonal(R, -1)
nn = R.max(1)
iu = np.triu_indices(n, 1)
allr = R[iu]
pairs = np.argwhere(np.triu(R >= 0.9, 1))
res = {"set": which, "signal": sig, "n_events": int(n), "snippet_ms": 120, "band_hz": [0, 6000], "lag_ms": 3,
       "nn_r_p10_25_50_75_90": [round(float(np.percentile(nn, p)), 3) for p in (10, 25, 50, 75, 90)],
       "all_pairs_r_p50_p99_p999": [round(float(np.percentile(allr, p)), 3) for p in (50, 99, 99.9)],
       "pairs_r_ge_0.9": int((allr >= 0.9).sum()), "pairs_r_ge_0.8": int((allr >= 0.8).sum()),
       "events_with_nn_ge_0.9": int((nn >= 0.9).sum()), "events_with_nn_ge_0.8": int((nn >= 0.8).sum()),
       "examples_r_ge_0.9": [(sel[i]["t"], sel[j]["t"], round(float(R[i, j]), 3)) for i, j in pairs[:15]]}
print(json.dumps(res, indent=1))
json.dump(res, open(dd + "/sample_reuse_%s_%s.json" % (which, sig), "w"), indent=1)
