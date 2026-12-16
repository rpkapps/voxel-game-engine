"""Local video change: fraction of 96x54 pixels whose gray level changes by > thr between consecutive frames.
Usage: python3 -I video_local.py <raw> <outdir>"""
import json, sys
import numpy as np
raw, outdir = sys.argv[1], sys.argv[2]
v = np.fromfile(raw, dtype=np.uint8).reshape(-1, 54, 96).astype(np.int16)
res = {}
out = {}
for thr in (4, 8, 16):
    out["frac_gt%d" % thr] = (np.abs(np.diff(v, axis=0)) > thr).mean(axis=(1, 2))
t = np.arange(1, len(v)) / 30.0
np.savez_compressed(outdir + "/video_local.npz", t=t, **out)
for k, a in out.items():
    for name, lo, hi in (("A", 0, 331.4), ("B", 331.5, 798.1)):
        sel = (t >= lo) & (t < hi)
        res[k + "_" + name] = {str(p): float(np.percentile(a[sel], p)) for p in (25, 50, 75, 90, 95, 99)}
        res[k + "_" + name + "_frac_frames_nonzero"] = float((a[sel] > 0).mean())
json.dump(res, open(outdir + "/video_local.json", "w"), indent=1)
print(json.dumps(res, indent=1))
