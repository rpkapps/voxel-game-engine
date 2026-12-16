"""Per-frame video change from 96x54 gray frames. Usage: python3 -I video.py <raw> <outdir>"""
import json, sys
import numpy as np
raw, outdir = sys.argv[1], sys.argv[2]
v = np.fromfile(raw, dtype=np.uint8).reshape(-1, 54, 96).astype(np.int16)
nf = len(v)
d = np.abs(np.diff(v, axis=0)).mean(axis=(1, 2))  # d[i] = change from frame i to i+1
t = (np.arange(1, nf)) / 30.0  # time of frame i+1 (cfr 30 fps)
# local median over 31 frames
from numpy.lib.stride_tricks import sliding_window_view
pad = np.pad(d, 15, mode="edge")
med = np.median(sliding_window_view(pad, 31), axis=-1)
cut = (d > 12) & (d > 5 * (med + 0.5))
ci = np.flatnonzero(cut)
mean_lum = v.mean(axis=(1, 2))
res = {"frames": int(nf), "duration_s": nf / 30.0, "cuts_count": int(len(ci)),
       "cuts_t": [round(float(t[i]), 3) for i in ci], "cut_diffs": [round(float(d[i]), 1) for i in ci]}
for name, a, b in (("A_0_331.6", 0, 331.6), ("B_331.6_798", 331.6, 798.1)):
    sel = (t >= a) & (t < b)
    res["diff_percentiles_" + name] = {str(p): float(np.percentile(d[sel], p)) for p in (5, 25, 50, 75, 95, 99)}
    res["frac_frames_static_lt0.2_" + name] = float((d[sel] < 0.2).mean())
np.savez_compressed(outdir + "/video.npz", d=d, t=t, med=med, mean_lum=mean_lum)
json.dump(res, open(outdir + "/video.json", "w"), indent=1)
print(json.dumps({k: v for k, v in res.items() if k != "cut_diffs"}, indent=1)[:4000])
