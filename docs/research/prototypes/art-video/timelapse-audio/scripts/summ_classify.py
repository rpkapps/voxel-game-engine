"""Summaries of classify.json per part + figure. Usage: python3 -I summ_classify.py <datadir> <out.png>"""
import json, sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np
from plot import panels
dd = sys.argv[1]
r = json.load(open(dd + "/classify.json"))
rows = r["rows"]; pul = r["pulse_12s"]
keys = ["chroma_max_share", "chroma_entropy_bits", "key_clarity", "chroma_stability", "peaks_per_frame", "harm_frac",
        "nonstationarity_db", "momentary_lufs_mean_power", "momentary_lufs_std", "peak_frac", "log10_flatness_median", "centroid_median_hz"]
t = np.array([x["t0"] + 2.5 for x in rows])
out = {}
for name, a, b in (("A", 0, 331.5), ("B", 331.6, 795)):
    sel = (np.array([x["t0"] for x in rows]) >= a) & (np.array([x["t0"] for x in rows]) + 5 <= b)
    out[name] = {"n_windows": int(sel.sum())}
    for k in keys:
        v = np.array([x.get(k, np.nan) for x in rows])[sel]
        out[name][k] = [round(float(np.nanpercentile(v, p)), 3) for p in (10, 50, 90)]
    keyc = [x["key"] for x, s in zip(rows, sel) if s]
    u, c = np.unique(keyc, return_counts=True)
    o = np.argsort(-c)
    out[name]["top_keys"] = [(str(u[i]), int(c[i])) for i in o[:5]]
tp = np.array([x["t0"] + 6 for x in pul])
for name, a, b in (("A", 0, 331.5), ("B", 331.6, 795)):
    sel = (tp - 6 >= a) & (tp + 6 <= b)
    for k in ("odf_all", "odf_h", "odf_p"):
        v = np.array([x[k + "_pulse"] for x in pul])[sel]
        bpm = np.array([x[k + "_bpm"] for x in pul])[sel]
        out[name][k + "_pulse_p10_50_90"] = [round(float(np.percentile(v, p)), 3) for p in (10, 50, 90)]
        u, c = np.unique(np.round(bpm / 2) * 2, return_counts=True)
        o = np.argsort(-c)
        out[name][k + "_bpm_mode_(2bpm bins)"] = [(float(u[i]), int(c[i])) for i in o[:4]]
print(json.dumps(out, indent=1))
json.dump(out, open(dd + "/classify_summary.json", "w"), indent=1)
g = lambda k: np.array([x.get(k, np.nan) for x in rows])
pt = lambda k: np.interp(t, tp, np.array([x[k + "_pulse"] for x in pul]))
panels(sys.argv[2], t, [
    ("momentary LUFS (5 s power mean)", g("momentary_lufs_mean_power"), -60, -20, "black"),
    ("non-stationarity dB", g("nonstationarity_db"), 0, 25, "gray"),
    ("harmonic fraction", g("harm_frac"), 0, 1, "darkgreen"),
    ("key clarity", g("key_clarity"), 0, 1, "purple"),
    ("chroma stability (1 s)", g("chroma_stability"), 0, 1, "blue"),
    ("pulse clarity all/perc/harm", [(pt("odf_all"), "black"), (pt("odf_p"), "red"), (pt("odf_h"), "darkgreen")], 0, 1),
], title="Windowed descriptors (5 s windows, 2.5 s hop; pulse 12 s windows)", xticks=60, vlines=(331.5,))
