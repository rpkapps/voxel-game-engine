"""Periodic low-mid percussive events in Part B (footstep candidates).
Selection: Part B events with harm_to_perc_db <= -3, centroid <= 1500 Hz, peak >= -40 dBFS.
Reports IOI histogram, the dominant period from the autocorrelation of the event train (10 ms bins),
and spectral/decay statistics of events whose IOI to the previous or next selected event is within
+-15 % of that period (the "periodic" subset). Usage: python3 -I footsteps.py <datadir>"""
import json, sys
import numpy as np
dd = sys.argv[1]
ev = json.load(open(dd + "/events_clustered.json"))["events"]
sel = [e for e in ev if e["t"] >= 331.7 and e["harm_to_perc_db"] <= -3 and e["centroid_hz"] <= 1500 and e["peak_dbfs"] >= -40]
t = np.array([e["t"] for e in sel])
ioi = np.diff(t)
res = {"selected": len(sel)}
h, edges = np.histogram(ioi, bins=np.arange(0, 2.01, 0.05))
res["ioi_hist_0.05s"] = {"%.2f" % edges[i]: int(h[i]) for i in range(len(h)) if h[i]}
# event train autocorrelation
bins = np.zeros(int((798 - 331.7) / 0.01) + 1)
bins[((t - 331.7) / 0.01).astype(int)] = 1
bins = np.convolve(bins, np.ones(3), mode="same")
z = bins - bins.mean()
nf_ = 1 << int(np.ceil(np.log2(2 * len(z))))
Z = np.fft.rfft(z, nf_)
ac = np.fft.irfft(Z * np.conj(Z), nf_)[: len(z)]
ac /= ac[0]
lo, hi = int(0.3 / 0.01), int(1.2 / 0.01)
k = lo + int(np.argmax(ac[lo:hi]))
P = k * 0.01
res["acf_peak_period_s"] = P
res["acf_peak_value"] = round(float(ac[k]), 4)
res["acf_at_1.5P"] = round(float(ac[int(1.5 * k)]), 4)
res["acf_at_2P"] = round(float(ac[2 * k]), 4)
per = []
for i in range(len(t)):
    near = []
    if i > 0: near.append(t[i] - t[i - 1])
    if i + 1 < len(t): near.append(t[i + 1] - t[i])
    if any(abs(x - P) <= 0.15 * P for x in near): per.append(i)
res["periodic_subset_n"] = len(per)
ps = [sel[i] for i in per]
for f in ("peak_dbfs", "centroid_hz", "f05_hz", "f95_hz", "duration_ms", "attack_ms", "share_lt250", "share_2k_8k", "share_gt8k"):
    v = np.array([e[f] for e in ps], float)
    res[f + "_q25_50_75"] = [round(float(np.percentile(v, q)), 3) for q in (25, 50, 75)]
d = np.array([e.get("t60_equiv_s") or np.nan for e in ps], float)
d = d[np.isfinite(d) & (d > 0)]
res["t60_equiv_q25_50_75"] = [round(float(np.percentile(d, q)), 3) for q in (25, 50, 75)]; res["t60_n"] = int(len(d))
# periodic IOIs only, in runs (walking bouts)
pi = ioi[(np.abs(ioi - P) <= 0.15 * P)]
res["periodic_ioi_q10_50_90"] = [round(float(np.percentile(pi, q)), 3) for q in (10, 50, 90)]
res["steps_per_min_from_median_ioi"] = round(60 / float(np.median(pi)), 1)
res["periodic_times_sample"] = [round(float(t[i]), 3) for i in per[:30]]
tt = np.array([t[i] for i in per])
res["periodic_per_30s"] = np.bincount(((tt - 331.7) // 30).astype(int)).tolist()
print(json.dumps(res, indent=1))
json.dump(res, open(dd + "/footsteps.json", "w"), indent=1)
