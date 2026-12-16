#!/usr/bin/env python3
"""Aggregate accepted automatic E1 fits (dof_fast.py auto) per row band (10 bands, as stats.py's
sharpness_by_band), per 3 x 3 region and per named region; R is the disc radius in pixels of the
native image and R/H divides by the native image height (ADR 0023 §5's unit).
With MIN_STEP, only fits whose fitted step |dL| >= MIN_STEP count (a silhouette filter: soft shading
gradients inside one object have small steps and mimic defocus).
Usage: python3 -I dof_agg.py AUTO.json OUT.json [MIN_STEP]"""
import json, sys
import numpy as np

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


# named regions, [x0, y0, x1, y1) in native pixels, chosen by eye on view/grid*.png; revised after the
# independent check (CC-4: ref3 canopy_top_left shortened, ref4 bushes_left split into upper and lower)
REGIONS = _rf12('colour/scripts/dof_agg.py:REGIONS')


def summ(rs, H):
    if len(rs) == 0:
        return dict(n=0)
    rs = np.asarray(rs)
    q = np.percentile(rs, [25, 50, 75])
    return dict(n=int(len(rs)), R_p25=round(float(q[0]), 2), R_median=round(float(q[1]), 2), R_p75=round(float(q[2]), 2),
                R_max=round(float(rs.max()), 2),
                R_over_H_median=round(float(q[1]) / H, 5), R_over_H_p75=round(float(q[2]) / H, 5))


def main():
    src = json.load(open(sys.argv[1]))
    min_step = float(sys.argv[3]) if len(sys.argv) > 3 else 0.06
    out = dict(source=sys.argv[1], floors=src.get('floors_json'), min_step=min_step, images={})
    for rid, d in src['images'].items():
        w, H = d['size']
        acc = [f for f in d['fits'] if f['accepted'] and abs(f['step_dL']) >= min_step]
        cx = np.array([f['centre'][0] for f in acc]); cy = np.array([f['centre'][1] for f in acc])
        R = np.array([f['R_disc_fit'] for f in acc])
        bands = []
        for i in range(10):
            sel = (cy >= i * H // 10) & (cy < (i + 1) * H // 10)
            bands.append(dict(rows=[i * H // 10, (i + 1) * H // 10], **summ(R[sel], H)))
        grid = []
        for j in range(3):
            row = []
            for i in range(3):
                sel = (cx >= i * w // 3) & (cx < (i + 1) * w // 3) & (cy >= j * H // 3) & (cy < (j + 1) * H // 3)
                row.append(summ(R[sel], H))
            grid.append(row)
        named = {}
        for k, (x0, y0, x1, y1) in REGIONS[rid].items():
            sel = (cx >= x0) & (cx < x1) & (cy >= y0) & (cy < y1)
            named[k] = dict(box=[x0, y0, x1, y1], **summ(R[sel], H), R_sorted=sorted(round(float(v), 2) for v in R[sel]))
        out['images'][rid] = dict(size=[w, H], floor=d['floor_sigma'], n_tried=d['n_tiles_tried'], n_accepted=len(acc),
                                  all=summ(R, H), row_bands=bands, grid3x3=grid, named=named)
        print(rid, 'n', len(acc), 'bands', [b.get('R_median') for b in bands], 'n', [b['n'] for b in bands])
        for k, v in named.items():
            print('   ', k, v.get('n'), v.get('R_median'), v.get('R_p75'), v.get('R_over_H_median'))
    json.dump(out, open(sys.argv[2], 'w'), indent=1)


main()
