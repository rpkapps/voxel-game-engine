"""Integrated loudness (BS.1770 gating on the 400 ms / 100 ms momentary blocks) and LRA per part.
Usage: python3 -I part_loudness.py <datadir>"""
import json, sys
import numpy as np
d = np.load(sys.argv[1] + "/overview.npz")
tm, lm, ts, lst = d["tm"], d["lm"], d["ts"], d["lst"]
res = {}
for name, a, b in (("A", 0, 331.4), ("B", 331.7, 798)):
    s = (tm >= a) & (tm + 0.4 <= b)
    l = lm[s]; ms = 10 ** ((l + 0.691) / 10)
    k = l > -70; rel = -0.691 + 10 * np.log10(ms[k].mean()) - 10
    k2 = k & (l > rel)
    res["integrated_lufs_" + name] = round(float(-0.691 + 10 * np.log10(ms[k2].mean())), 2)
    s3 = (ts >= a) & (ts + 3 <= b); l3 = lst[s3]; m3 = 10 ** ((l3 + 0.691) / 10)
    k3 = l3 > -70; r3 = -0.691 + 10 * np.log10(m3[k3].mean()) - 20
    v = l3[k3 & (l3 > r3)]
    res["lra_lu_" + name] = round(float(np.percentile(v, 95) - np.percentile(v, 10)), 2)
    res["momentary_frac_below_-50_" + name] = round(float((l < -50).mean()), 3)
print(json.dumps(res, indent=1)); json.dump(res, open(sys.argv[1] + "/part_loudness.json", "w"), indent=1)
