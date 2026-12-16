"""Compare FM chirp tracks between parts with a bird-like filter. Usage: python3 -I chirp_cmp.py <datadir>
Filter: f_min >= 2400 Hz, f_max <= 6000 Hz, mean |df/dt| >= 3000 Hz/s, duration >= 25 ms."""
import json, sys
import numpy as np
dd = sys.argv[1]
r = json.load(open(dd + "/chirps.json"))["tracks"]
out = {"filter": "f_min>=2400, f_max<=6000, fm>=3000 Hz/s, dur>=25 ms"}
for name, a, b in (("A", 0, 331.4), ("B", 331.7, 797)):
    rr = [x for x in r if a <= x["t"] < b and x["f_min"] >= 2400 and x["f_max"] <= 6000 and x["fm_abs_hz_per_s"] >= 3000 and x["dur_ms"] >= 25]
    out["n_" + name] = len(rr)
    out["rate_per_min_" + name] = round(len(rr) / (b - a) * 60, 1)
    for k in ("dur_ms", "f_min", "f_max", "fm_abs_hz_per_s", "peak_dbfs_bin"):
        v = np.array([x[k] for x in rr], float)
        out[k + "_p25_50_75_" + name] = [round(float(np.percentile(v, p)), 1) for p in (25, 50, 75)]
    span = np.array([x["f_max"] - x["f_min"] for x in rr], float)
    out["span_hz_p25_50_75_" + name] = [round(float(np.percentile(span, p))) for p in (25, 50, 75)]
    # per-minute counts
    tt = np.array([x["t"] for x in rr])
    out["per_60s_" + name] = np.bincount(((tt - a) // 60).astype(int)).tolist()
# two-sample comparison of durations: ratio of medians and bootstrap CI (deterministic seed)
dA = np.array([x["dur_ms"] for x in r if x["t"] < 331.4 and x["f_min"] >= 2400 and x["f_max"] <= 6000 and x["fm_abs_hz_per_s"] >= 3000 and x["dur_ms"] >= 25])
dB = np.array([x["dur_ms"] for x in r if 331.7 <= x["t"] < 797 and x["f_min"] >= 2400 and x["f_max"] <= 6000 and x["fm_abs_hz_per_s"] >= 3000 and x["dur_ms"] >= 25])
rng = np.random.default_rng(1)
ratios = [np.median(rng.choice(dA, len(dA))) / np.median(rng.choice(dB, len(dB))) for _ in range(2000)]
out["median_dur_ratio_A_over_B"] = round(float(np.median(dA) / np.median(dB)), 3)
out["median_dur_ratio_bootstrap95"] = [round(float(np.percentile(ratios, 2.5)), 3), round(float(np.percentile(ratios, 97.5)), 3)]
fA = np.array([x["f_max"] for x in r if x["t"] < 331.4 and x["f_min"] >= 2400 and x["f_max"] <= 6000 and x["fm_abs_hz_per_s"] >= 3000 and x["dur_ms"] >= 25])
fB = np.array([x["f_max"] for x in r if 331.7 <= x["t"] < 797 and x["f_min"] >= 2400 and x["f_max"] <= 6000 and x["fm_abs_hz_per_s"] >= 3000 and x["dur_ms"] >= 25])
out["median_fmax_ratio_A_over_B"] = round(float(np.median(fA) / np.median(fB)), 3)
print(json.dumps(out, indent=1))
json.dump(out, open(dd + "/chirp_cmp.json", "w"), indent=1)
