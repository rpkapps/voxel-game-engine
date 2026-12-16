#!/usr/bin/env python3
"""Width of the tower's cast-shadow edge on the main roof of ref1 (left, sunward edge of the shadow).
For each row band (5 rows), the OKLab L profile over x in [removed] is smoothed (Gaussian 1 px);
the lit level is the median over x [removed] and the shadow level the median over the 12 px
right of the steepest descent; the 10-90 % width is measured between the last crossings around the
steepest descent. Tile seams make individual rows noisy; medians over rows are reported.
Usage: python3 -I penumbra.py OUT.json"""
import json, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import load, gblur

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
L = gblur(lab[..., 0], 1.0)
P = _rf12('colour/scripts/penumbra.py:P')
rows = []
for y in range(*P['rows']):
    prof = L[y:y + 5, P['x'][0]:P['x'][1]].mean(axis=0)
    xs = np.arange(P['x'][0], P['x'][1])
    g = np.gradient(prof)
    i = int(np.argmin(g[P['search'][0]:P['search'][1]])) + P['search'][0]  # steepest descent, window [removed]
    lit = float(np.median(prof[P['lit'][0]:P['lit'][1]]))
    shd = float(np.median(prof[i + 4:i + 16]))
    if lit - shd < 0.08:
        rows.append(dict(y=y, skipped='step < 0.08'))
        continue
    t10, t90 = shd + 0.1 * (lit - shd), shd + 0.9 * (lit - shd)
    j = i
    while j > 0 and prof[j] < t90:
        j -= 1
    k = i
    while k < len(prof) - 1 and prof[k] > t10:
        k += 1
    rows.append(dict(y=y, x_edge=int(xs[i]), L_lit=round(lit, 3), L_shadow=round(shd, 3), width_10_90_px=int(k - j)))
# The shadow's sunward edge lies in P['edge_x_window'] (checked on view/o1_towerroof.png); rows whose
# steepest descent falls elsewhere picked the roof-cone junction ([removed]) and are excluded.
ws = [r['width_10_90_px'] for r in rows if 'width_10_90_px' in r and P['edge_x_window'][0] <= r['x_edge'] < P['edge_x_window'][1]]
res = dict(image='ref1', rule=__doc__.split('\n')[1:6], edge_x_window=P['edge_x_window'], rows=rows, n=len(ws),
           width_median=float(np.median(ws)) if ws else None,
           width_p25_p75=[float(v) for v in np.percentile(ws, [25, 75])] if ws else None)
print(json.dumps({k: v for k, v in res.items() if k != 'rule'}, indent=0)[:3000])
json.dump(res, open(sys.argv[1], 'w'), indent=1)
