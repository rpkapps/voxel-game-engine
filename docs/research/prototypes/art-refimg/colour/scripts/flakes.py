#!/usr/bin/env python3
"""Falling-snow flakes in ref4 over the dark castle wall and cliff (minus UI masks). A flake is a
4-connected component of L - G6(L) >= 0.10 with L >= 0.70 (bright blob on a darker surround; G6 =
Gaussian blur, sigma 6 px). Reports count, equivalent diameter (2 sqrt(area/pi)) and core L, C, hue.
Snow caps on merlons are excluded by an area cap (<= 200 px) and an aspect cap.

Revised after the independent check (CC-5): the first version's box [removed] had a 35 px
strip of bright snowy foliage at the castle edge (x [removed]) where 18 of its 48 detections were
mostly foliage highlights. The main box now starts right of it (x [removed]). As a sensitivity, the original box is
re-run with a surround filter that rejects detections whose ring (9-14 px from the centre, Chebyshev)
has median L > 0.62 (a bright surround: foliage or snow, not the dark wall).
Usage: python3 -I flakes.py MASKS.json OUT.json"""
import json, math, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import load, gblur, label
import masklib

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

masks = masklib.load(sys.argv[1])
enc, lin, lab, Y = load('ref4')
h, w = Y.shape
ui = masklib.raster(masks['ref4'], h, w)
L = lab[..., 0]
d = L - gblur(L, 6.0)
m = (d >= 0.10) & (L >= 0.70) & ~ui


def ring_median(x, y):
    ring = np.concatenate([L[y - 14:y - 9, x - 14:x + 15].ravel(), L[y + 10:y + 15, x - 14:x + 15].ravel(),
                           L[y - 9:y + 10, x - 14:x - 9].ravel(), L[y - 9:y + 10, x + 10:x + 15].ravel()])
    return float(np.median(ring))


def detect(box):
    x0, y0, x1, y1 = box
    lb, n = label(m[y0:y1, x0:x1])
    fl = []
    for i in range(1, n + 1):
        ys, xs = np.nonzero(lb == i)
        area = len(ys)
        if area < 3 or area > 200:
            continue
        bh, bw = ys.max() - ys.min() + 1, xs.max() - xs.min() + 1
        if max(bh, bw) > 2.5 * min(bh, bw):
            continue
        pl = lab[y0 + ys, x0 + xs]
        a, b = pl[:, 1].mean(), pl[:, 2].mean()
        cx, cy = int(x0 + xs.mean()), int(y0 + ys.mean())
        fl.append(dict(cx=cx, cy=cy, area=int(area), d_eq=round(2 * math.sqrt(area / math.pi), 2),
                       L_max=round(float(pl[:, 0].max()), 3), C=round(float(math.hypot(a, b)), 4),
                       hue=round(math.degrees(math.atan2(b, a)) % 360, 1), ring_median_L=round(ring_median(cx, cy), 3)))
    return fl


def summary(fl, box, rule):
    x0, y0, x1, y1 = box
    dd = np.array([f['d_eq'] for f in fl])
    area = (x1 - x0) * (y1 - y0)
    return dict(box=[x0, y0, x1, y1], rule=rule, box_area_px=area, n_flakes=len(fl),
                per_megapixel=round(len(fl) / area * 1e6, 1),
                d_eq_p10_p50_p90=[round(float(v), 2) for v in np.percentile(dd, [10, 50, 90])] if len(dd) else None,
                d_eq_max=float(dd.max()) if len(dd) else None,
                C_median=round(float(np.median([f['C'] for f in fl])), 4) if fl else None,
                hue_median=round(float(np.median([f['hue'] for f in fl])), 1) if fl else None,
                L_max_median=round(float(np.median([f['L_max'] for f in fl])), 3) if fl else None)


RULE = 'L - G6(L) >= 0.10, L >= 0.70, 3 <= area <= 200 px, aspect <= 2.5'
B = _rf12('colour/scripts/flakes.py:BOXES')
MAIN = B['MAIN']
ORIG = B['ORIG']
fl = detect(MAIN)
res = dict(image='ref4', **summary(fl, MAIN, RULE), flakes=fl)
orig = detect(ORIG)
orig_ring = [f for f in orig if f['ring_median_L'] <= 0.62]
main_ring = [f for f in fl if f['ring_median_L'] <= 0.62]
res['sensitivity'] = dict(
    original_box=summary(orig, ORIG, RULE + ' (first version; left strip x [removed] is bright snowy foliage)'),
    original_box_left_strip_detections=len([f for f in orig if f['cx'] < B['left_strip_x_max']]),
    original_box_ring_filter=summary(orig_ring, ORIG, RULE + '; ring median L <= 0.62'),
    main_box_ring_filter=summary(main_ring, MAIN, RULE + '; ring median L <= 0.62'))
print({k: v for k, v in res.items() if k != 'flakes'})
json.dump(res, open(sys.argv[2], 'w'), indent=1)
