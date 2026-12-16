"""tile_jitter.py IMG OUT_JSON: per-tile lower-edge tilt and vertical offset on ref1's main roof.
For each course edge y_e (tile_joints.json edges_y, rows [removed]) and each 24-px x-window over
an x range [removed] (step 24), per column: the row of minimum luma (dark lower-tile edge shadow) within
y_e +- 5, refined by a parabola through the 3 samples; a least-squares line through the 24 column
minima gives the tilt (deg) and offset. Windows whose residual RMS > 1.5 px or with a minimum
shallower than 4 luma levels below the window's mean are rejected (joint, highlight or no edge).
Reported: tilt SD (deg), offset SD about the course median (px), n windows."""
import sys, json, math
import numpy as np
from PIL import Image

def _rf12(key):
    """Ruling R-F12 (2026-12-16): reference-frame coordinates were removed from the repository copy
    of this script. They load from a JSON file outside the repository named by $R_OI_COORDS."""
    import json as _json, os as _os
    path = _os.environ.get("R_OI_COORDS")
    if not path:
        raise SystemExit("R-F12: %s was removed from this copy; set R_OI_COORDS to the JSON file "
                         "outside the repository that holds it" % key)
    with open(path) as f:
        return _json.load(f)[key]

img, outj = sys.argv[1:3]
A = np.asarray(Image.open(img).convert("RGB")).astype(float)
Y = A @ np.array([0.2126, 0.7152, 0.0722])
J = _rf12('form/scripts/tile_jitter.py:J')
edges = [e for e in json.load(open("tile_joints.json"))["edges_y"] if J['edge_y_range'][0] <= e <= J['edge_y_range'][1]]
tilts, offs, per = [], [], []
for ye in edges:
    co = []
    for x0 in range(*J['x_windows']):
        ys = []
        ok = True
        for x in range(x0, x0 + 24):
            col = Y[ye - 5:ye + 6, x]
            i = int(np.argmin(col))
            if i == 0 or i == len(col) - 1 or col.mean() - col[i] < 4:
                ok = False; break
            a, b, c = col[i - 1], col[i], col[i + 1]
            den = a - 2 * b + c
            dy = 0.5 * (a - c) / den if den != 0 else 0.0
            ys.append(ye - 5 + i + dy)
        if not ok: continue
        xs = np.arange(x0, x0 + 24)
        p = np.polyfit(xs, ys, 1)
        rms = float(np.sqrt(np.mean((np.polyval(p, xs) - ys) ** 2)))
        if rms > 1.5: continue
        co.append((x0, math.degrees(math.atan(p[0])), float(np.polyval(p, x0 + 12))))
    if len(co) >= 4:
        med = np.median([c[2] for c in co])
        for c in co:
            tilts.append(c[1]); offs.append(c[2] - med)
        per.append({"edge_y": ye, "n": len(co), "tilt_sd_deg": float(np.std([c[1] for c in co])),
                    "tilt_mean_deg": float(np.mean([c[1] for c in co]))})
tilts = np.array(tilts); offs = np.array(offs)
res = {"n_windows": int(len(tilts)), "tilt_sd_deg": float(tilts.std()), "tilt_p5_p95_deg": np.percentile(tilts, [5, 95]).tolist(),
       "tilt_abs_median_deg": float(np.median(np.abs(tilts - np.median(tilts)))),
       "offset_sd_px": float(offs.std()), "offset_p5_p95_px": np.percentile(offs, [5, 95]).tolist(), "per_course": per}
json.dump(res, open(outj, "w"), indent=1)
print(json.dumps({k: v for k, v in res.items() if k != "per_course"}, indent=1))
for p in per: print(p)
