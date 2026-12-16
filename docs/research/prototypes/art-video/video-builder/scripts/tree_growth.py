"""Growth curve of a placed object: silhouette extents vs a reference frame before placement.

usage: tree_growth.py trailer n_ref n0 n1 w h x y [thresh] [base_y]
Changed mask = |L_n - L_ref| > thresh (default 30) in the crop. Per frame: area (px), top row (first
row with >= 12 changed px), left and right columns (>= 12 changed px), height = base_y - top
(base_y in source px; default: crop bottom). Prints per frame and reports the peak height/width/area,
the settled value (median of the last 20 frames) and the overshoot ratio.
"""
import sys
import numpy as np
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/scripts")
import vidlib

tr = sys.argv[1]
nr, n0, n1, w, h, x, y = (int(v) for v in sys.argv[2:9])
th = int(sys.argv[9]) if len(sys.argv) > 9 else 30
base = int(sys.argv[10]) if len(sys.argv) > 10 else y + h
g = vidlib.decode(tr, min(nr, n0), n1, crop=(w, h, x, y), gray=True).astype(np.int32)
off = n0 - min(nr, n0)
ref = g[nr - min(nr, n0)]
rows = []
for i in range(off, g.shape[0]):
    m = np.abs(g[i] - ref) > th
    rr = np.nonzero(m.sum(axis=1) >= 12)[0]
    cc = np.nonzero(m.sum(axis=0) >= 12)[0]
    top = int(rr.min()) + y if rr.size else None
    hgt = base - top if top is not None else 0
    wid = int(cc.max() - cc.min()) if cc.size else 0
    rows.append((n0 + i - off, int(m.sum()), hgt, wid))
for n, area, hgt, wid in rows:
    print("n%d area=%d height=%d width=%d" % (n, area, hgt, wid))
for k, name in ((1, "area"), (2, "height"), (3, "width")):
    v = np.array([r[k] for r in rows], dtype=float)
    pk = int(np.argmax(v))
    settled = float(np.median(v[-20:]))
    print("%s: peak %.0f at n%d; settled (median of last 20) %.0f; peak/settled = %.3f" % (
        name, v[pk], rows[pk][0], settled, v[pk] / settled if settled else float("nan")))
