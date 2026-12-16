"""Warm-emitter pixel share on full-resolution frames (own OKLab code, Ottosson matrices).
Thresholds as the build report: loose L>=0.55, C>=0.05, hue 45-100 deg; strict L>=0.70, C>=0.06.
Also: share of pixels with L >= 0.55 and hue 20-110 deg and C >= 0.04 (wider warm band).
usage: python3 -I v_warm.py data/full_frames.json frames/full group out.json"""
import sys, json
import numpy as np
from PIL import Image
meta = json.load(open(sys.argv[1])); order = meta['frames_sorted']; grp = sys.argv[3]
def oklab(rgb8):
    c = rgb8.astype(np.float32) / 255
    lin = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    r, g, b = lin[..., 0], lin[..., 1], lin[..., 2]
    l = np.cbrt(0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b)
    m = np.cbrt(0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b)
    s = np.cbrt(0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b)
    return (0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s,
            1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
            0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s)
rows = []
for n in meta['groups'][grp]:
    a = np.asarray(Image.open('%s/x_%03d.png' % (sys.argv[2], order.index(n))).convert('RGB'))
    L, A, B = oklab(a); C = np.hypot(A, B); H = np.degrees(np.arctan2(B, A)) % 360
    loose = ((L >= 0.55) & (C >= 0.05) & (H >= 45) & (H <= 100)).mean() * 100
    strict = ((L >= 0.70) & (C >= 0.06) & (H >= 45) & (H <= 100)).mean() * 100
    wide = ((L >= 0.55) & (C >= 0.04) & (H >= 20) & (H <= 110)).mean() * 100
    rows.append([round(n / 30, 1), round(float(loose), 4), round(float(strict), 4), round(float(wide), 4)])
v = np.array([r[1:] for r in rows])
res = {'group': grp, 'n': len(rows), 'rows_t_loose_strict_wide_pct': rows,
       'median_pct_loose_strict_wide': [round(float(x), 4) for x in np.median(v, 0)],
       'p90_pct_loose_strict_wide': [round(float(x), 4) for x in np.percentile(v, 90, 0)]}
json.dump(res, open(sys.argv[4], 'w'), indent=1)
print(json.dumps({k: v for k, v in res.items() if k != 'rows_t_loose_strict_wide_pct'}))
