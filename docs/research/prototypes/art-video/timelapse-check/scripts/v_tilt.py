"""Sharpness by tenth of frame height on full-resolution frames (own method): mean squared 4-neighbour
Laplacian of luma (Rec.709 weights on 0..1 sRGB values) per horizontal band, normalised by the frame's
maximum band, median over frames. Frames within 1 s of a dip or in a camera move are skipped.
usage: python3 -I v_tilt.py data/full_frames.json frames/full data/cuts.json data/cuts_mad.npy group out.json"""
import sys, json, os
import numpy as np
from PIL import Image
meta = json.load(open(sys.argv[1])); d = sys.argv[2]
cuts = json.load(open(sys.argv[3])); mad = np.load(sys.argv[4]); grp = sys.argv[5]
order = meta['frames_sorted']
rows = []
used = []
for n in meta['groups'][grp]:
    t = n / 30
    if any(a - 1 <= t <= b + 1 for a, b, _ in cuts['dips_start_end_minluma']) or abs(t - 309.43) < 1:
        continue
    if mad[max(1, n - 15):n + 15].mean() > 1.0:
        continue
    p = os.path.join(d, 'x_%03d.png' % order.index(n))
    if not os.path.exists(p):
        continue
    a = np.asarray(Image.open(p).convert('RGB')).astype(np.float32) / 255
    y = 0.2126 * a[..., 0] + 0.7152 * a[..., 1] + 0.0722 * a[..., 2]
    lap = (y[1:-1, 1:-1] * 4 - y[:-2, 1:-1] - y[2:, 1:-1] - y[1:-1, :-2] - y[1:-1, 2:]) ** 2
    hgt = lap.shape[0]
    e = np.array([lap[i * hgt // 10:(i + 1) * hgt // 10].mean() for i in range(10)])
    rows.append(e / e.max()); used.append(round(t, 2))
rows = np.array(rows)
res = {'group': grp, 'n_frames': len(rows), 'times': used, 'median_profile_top_to_bottom': [round(float(v), 2) for v in np.median(rows, 0)],
       'p25': [round(float(v), 2) for v in np.percentile(rows, 25, 0)], 'p75': [round(float(v), 2) for v in np.percentile(rows, 75, 0)]}
json.dump(res, open(sys.argv[6], 'w'), indent=1)
print(json.dumps({k: v for k, v in res.items() if k != 'times'}))
