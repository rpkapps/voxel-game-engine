"""Abrupt level drops ("hard cut" offsets) in the 1 ms RMS envelope (both channels).
A drop event at ms i: max(rms[i-4..i]) - max(rms[i+2..i+6]) >= DROP dB (a fall of DROP within ~2-6 ms)
and the level before the drop >= -60 dBFS. Events closer than 50 ms are merged.
Usage: python3 -I splices.py <datadir> [DROP=20]"""
import json, sys
import numpy as np
from numpy.lib.stride_tricks import sliding_window_view
dd = sys.argv[1]; DROP = float(sys.argv[2]) if len(sys.argv) > 2 else 20.0
r = np.load(dd + "/segments.npz")["rms_db"]
n = len(r)
pre = np.full(n, -300.0); post = np.full(n, -300.0)
pre[4:] = sliding_window_view(r, 5).max(1)[: n - 4]
pw = sliding_window_view(r, 5).max(1)
post[: n - 6] = pw[2:2 + n - 6]
drop = pre - post
cand = np.flatnonzero((drop >= DROP) & (pre >= -60))
ev = []
for c in cand:
    if ev and c - ev[-1] < 50: continue
    ev.append(int(c))
ev = np.array(ev)
t = ev / 1000.0
res = {"drop_db": DROP}
for name, a, b in (("A", 0, 331.4), ("B", 331.7, 797.0)):
    s = (t >= a) & (t < b)
    res["count_" + name] = int(s.sum()); res["rate_per_min_" + name] = round(float(s.sum() / (b - a) * 60), 2)
    res["post_level_dbfs_p10_50_90_" + name] = [round(float(np.percentile(post[ev[s]], p)), 1) for p in (10, 50, 90)] if s.any() else None
    res["drop_size_db_p50_" + name] = round(float(np.median(drop[ev[s]])), 1) if s.any() else None
res["times_A_first40"] = [round(float(x), 3) for x in t[t < 331.4][:40]]
res["times_B"] = [round(float(x), 3) for x in t[(t >= 331.7) & (t < 797)]]
np.save(dd + "/splices_t.npy", t)
print(json.dumps(res, indent=1))
json.dump(res, open(dd + "/splices.json", "w"), indent=1)
