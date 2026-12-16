#!/usr/bin/env python3
"""Pink-petal hue in sun vs shade (ref1 meadow, box [removed]).
Petal pixels: C >= 0.04 and hue in [330, 360) or [0, 50) (grass is 60-100). Lit: L >= 0.62; shade:
L <= 0.52. Prints medians and the circular mean hue of each set.
Usage: python3 -I petals.py OUT.json"""
import json, math, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import load, hue_diff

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

enc, lin, lab, Y = load('ref1')
B = _rf12('colour/scripts/petals.py:BOXES')
box = tuple(B['main'])
x0, y0, x1, y1 = box
p = lab[y0:y1, x0:x1].reshape(-1, 3)
yy = Y[y0:y1, x0:x1].ravel()
C = np.hypot(p[:, 1], p[:, 2]); h = np.degrees(np.arctan2(p[:, 2], p[:, 1])) % 360
pet = (C >= 0.04) & ((h >= 330) | (h < 50))
res = dict(image='ref1', box=box, rule='C >= 0.04, hue in [330,360) or [0,50); lit L >= 0.62, shade L <= 0.52')
for name, sel in (('lit', pet & (p[:, 0] >= 0.62)), ('shade', pet & (p[:, 0] <= 0.52))):
    a, b = p[sel, 1].mean(), p[sel, 2].mean()
    res[name] = dict(n=int(sel.sum()), L_median=round(float(np.median(p[sel, 0])), 3), Y_mean=round(float(yy[sel].mean()), 4),
                     C_median=round(float(np.median(C[sel])), 4), a_mean=round(float(a), 4), b_mean=round(float(b), 4),
                     hue_of_mean=round(math.degrees(math.atan2(b, a)) % 360, 1))
res['hue_shift_deg'] = round(hue_diff(res['shade']['hue_of_mean'], res['lit']['hue_of_mean']), 1)
res['db'] = round(res['shade']['b_mean'] - res['lit']['b_mean'], 4)
res['da'] = round(res['shade']['a_mean'] - res['lit']['a_mean'], 4)
res['shade_over_lit_Y'] = round(res['shade']['Y_mean'] / res['lit']['Y_mean'], 3)


def variant(box, hue_lo=330, lit_min=0.62, shade_max=0.52):
    x0, y0, x1, y1 = box
    p = lab[y0:y1, x0:x1].reshape(-1, 3)
    yy = Y[y0:y1, x0:x1].ravel()
    C = np.hypot(p[:, 1], p[:, 2]); h = np.degrees(np.arctan2(p[:, 2], p[:, 1])) % 360
    pet = (C >= 0.04) & ((h >= hue_lo) | (h < 50))
    r = {}
    for name, sel in (('lit', pet & (p[:, 0] >= lit_min)), ('shade', pet & (p[:, 0] <= shade_max))):
        a, b = p[sel, 1].mean(), p[sel, 2].mean()
        r[name] = (int(sel.sum()), math.degrees(math.atan2(b, a)) % 360, float(yy[sel].mean()), float(b))
    return dict(box=list(box), hue_lo=hue_lo, lit_L_min=lit_min, shade_L_max=shade_max, n_lit=r['lit'][0], n_shade=r['shade'][0],
                hue_shift_deg=round(hue_diff(r['shade'][1], r['lit'][1]), 1), shade_over_lit_Y=round(r['shade'][2] / r['lit'][2], 3),
                db=round(r['shade'][3] - r['lit'][3], 4))


# box and threshold sensitivity (added after the independent check, CC-6): lavender spikes sit in the box's left part
M, Rt = tuple(B['main']), tuple(B['right'])
vs = [variant(M), variant(Rt), variant(M, 340),
      variant(M, 345), variant(Rt, 345), variant(M, 330, 0.65, 0.50)]
res['variants'] = vs
res['hue_shift_range_deg'] = [min(v['hue_shift_deg'] for v in vs), max(v['hue_shift_deg'] for v in vs)]
res['shade_over_lit_Y_range'] = [min(v['shade_over_lit_Y'] for v in vs), max(v['shade_over_lit_Y'] for v in vs)]
res['db_range'] = [min(v['db'] for v in vs), max(v['db'] for v in vs)]
print(json.dumps(res, indent=1))
json.dump(res, open(sys.argv[1], 'w'), indent=1)
