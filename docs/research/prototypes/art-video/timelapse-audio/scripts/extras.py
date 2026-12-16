"""Extra measurements. Usage: python3 -I extras.py <datadir>
(a) share of 5 s windows per part that look musical (harm_frac > 0.5 and key_clarity > 0.7)
(b) narrowband pulse train near 2.1 kHz in 735-760 s (chirp tracks 1.9-2.3 kHz): period and duration
(c) codec bandwidth: power spectral density of the whole track (Welch, 8192) in bands, level re 1-4 kHz
(d) pulse-clarity null: 12 s windows, onset envelope block-shuffled in 0.25 s blocks (20 draws each),
    real vs shuffled median pulse clarity per part"""
import json, sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np
from common import read_wav_f32
dd = sys.argv[1]
res = {}
rows = json.load(open(dd + "/classify.json"))["rows"]
for name, a, b in (("A", 0, 331.5), ("B", 331.6, 795)):
    rr = [r for r in rows if a <= r["t0"] and r["t0"] + 5 <= b]
    mus = [r for r in rr if r["harm_frac"] > 0.5 and r["key_clarity"] > 0.7]
    res["musical_windows_" + name] = [len(mus), len(rr)]
    res["musical_window_t0s_" + name] = [r["t0"] for r in mus][:40]
ch = json.load(open(dd + "/chirps.json"))["tracks"]
p = [x for x in ch if 735 <= x["t"] < 760 and 1900 <= x["f_min"] and x["f_max"] <= 2300]
t = np.array([x["t"] for x in p])
res["pulse2k_n"] = len(p)
if len(p) > 2:
    ioi = np.diff(t)
    res["pulse2k_ioi_p25_50_75"] = [round(float(np.percentile(ioi, q)), 3) for q in (25, 50, 75)]
    res["pulse2k_dur_ms_p25_50_75"] = [round(float(np.percentile([x["dur_ms"] for x in p], q)), 1) for q in (25, 50, 75)]
    res["pulse2k_fmed"] = round(float(np.median([0.5 * (x["f_min"] + x["f_max"]) for x in p])))
    res["pulse2k_times"] = [round(float(v), 3) for v in t[:30]]
# night vs day presence of the 2.1 kHz pulses: count per 60 s over the whole track
pa = np.array([x["t"] for x in ch if 1950 <= x["f_min"] and x["f_max"] <= 2250 and 40 <= x["dur_ms"] <= 150])
res["pulse2k_like_per_60s_all"] = np.bincount((pa // 60).astype(int), minlength=14).tolist()
x, fs = read_wav_f32(dd + "/track.wav"); m = x.mean(1); del x
N = 8192; w = np.hanning(N); acc = np.zeros(N // 2 + 1); k = 0
for s in range(0, len(m) - N, N * 4):
    acc += np.abs(np.fft.rfft(m[s:s + N] * w)) ** 2; k += 1
f = np.fft.rfftfreq(N, 1 / fs)
ref = acc[(f >= 1000) & (f < 4000)].mean()
res["psd_db_re_1to4k"] = {"%d-%d" % (a, b): round(float(10 * np.log10(acc[(f >= a) & (f < b)].mean() / ref)), 1)
                          for a, b in ((8000, 12000), (12000, 15000), (15000, 16000), (16000, 17000), (17000, 18000), (18000, 20000), (20000, 24000))}
h = np.load(dd + "/hpss.npz"); odf = h["odf_all"].astype(float); fr = 48000 / 512
tf = np.arange(len(odf)) / fr
lag_lo, lag_hi = int(0.25 * fr), int(2.0 * fr)
rng = np.random.default_rng(3)
def pc(e):
    e = e - e.mean(); n = len(e)
    nf = 1 << int(np.ceil(np.log2(2 * n))); E = np.fft.rfft(e, nf); ac = np.fft.irfft(E * np.conj(E), nf)[:n]
    if ac[0] <= 0: return 0.0
    acn = ac / ac[0] * n / (n - np.arange(n))
    return float(acn[lag_lo:lag_hi].max())
for name, a, b in (("A", 0, 331.5), ("B", 331.6, 795)):
    real, null = [], []
    for t0 in np.arange(a, b - 12, 6.0):
        e = odf[(tf >= t0) & (tf < t0 + 12)]
        real.append(pc(e))
        bl = int(0.25 * fr); nb = len(e) // bl
        blocks = e[: nb * bl].reshape(nb, bl)
        null.append(np.median([pc(blocks[rng.permutation(nb)].ravel()) for _ in range(20)]))
    real, null = np.array(real), np.array(null)
    res["pulse_clarity_real_p50_" + name] = round(float(np.median(real)), 3)
    res["pulse_clarity_shuffled_p50_" + name] = round(float(np.median(null)), 3)
    res["frac_windows_real_gt_shuffled_" + name] = round(float((real > null).mean()), 3)
    res["frac_windows_real_minus_null_gt_0.1_" + name] = round(float(((real - null) > 0.1).mean()), 3)
print(json.dumps(res, indent=1))
json.dump(res, open(dd + "/extras.json", "w"), indent=1)
