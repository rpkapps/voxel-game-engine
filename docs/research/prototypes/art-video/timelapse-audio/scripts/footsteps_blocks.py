"""Per-30 s medians (centroid, f95, count) of the periodic footstep subset defined in footsteps.py
(same selection, period P from footsteps.json, +-15 % IOI rule). Usage: python3 -I footsteps_blocks.py <datadir>"""
import json, sys
import numpy as np
dd = sys.argv[1]
ev = json.load(open(dd + "/events_clustered.json"))["events"]
P = json.load(open(dd + "/footsteps.json"))["acf_peak_period_s"]
sel = [e for e in ev if e["t"] >= 331.7 and e["harm_to_perc_db"] <= -3 and e["centroid_hz"] <= 1500 and e["peak_dbfs"] >= -40]
t = np.array([e["t"] for e in sel])
per = []
for i in range(len(t)):
    near = []
    if i > 0: near.append(t[i] - t[i - 1])
    if i + 1 < len(t): near.append(t[i + 1] - t[i])
    if any(abs(x - P) <= 0.15 * P for x in near): per.append(i)
ps = [sel[i] for i in per]
rows = []
for k in range(14):
    m = [e for e in ps if int((e["t"] - 331.7) // 30) == k]
    rows.append({"t0": round(331.7 + 30 * k, 1), "n": len(m),
                 "centroid_med_hz": round(float(np.median([e["centroid_hz"] for e in m])), 0) if m else None,
                 "f95_med_hz": round(float(np.median([e["f95_hz"] for e in m])), 0) if m else None})
res = {"period_s": P, "n_periodic": len(ps), "blocks": rows}
json.dump(res, open(dd + "/footsteps_blocks.json", "w"), indent=1)
print(json.dumps(res))
