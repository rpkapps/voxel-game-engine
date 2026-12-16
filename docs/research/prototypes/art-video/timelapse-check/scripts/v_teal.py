"""Blue-green (teal) roof pixel share per 0.5 s frame of the build part, HSV method (own thresholds from
pixels newly placed at 26->29 s, 72->75 s: hue ~172-188 deg, S 0.23-0.34, V 0.30-0.38 at 320x180).
Class: hue 165-200 deg, S >= 0.22, V >= 0.28. Per-shot persistent changes: a 'rise' is an increase of the
3-frame median share by >= 0.0025 within 2 s; a 'fall' a decrease by >= 0.0025 within 2 s.
usage: python3 -I v_teal.py data/rgb320_half.raw data/cuts.json data/teal.json"""
import sys, json
import numpy as np
fr = np.memmap(sys.argv[1], dtype=np.uint8, mode='r').reshape(-1, 180, 320, 3)
cuts = json.load(open(sys.argv[2]))
J = int(331.5 * 2)
out = np.zeros(J)
for j in range(J):
    a = np.asarray(fr[j]).astype(np.float32) / 255
    mx = a.max(-1); mn = a.min(-1); d = mx - mn + 1e-9
    r, g, b = a[..., 0], a[..., 1], a[..., 2]
    h = np.where(mx == r, ((g - b) / d) % 6, np.where(mx == g, (b - r) / d + 2, (r - g) / d + 4)) * 60
    s = (mx - mn) / (mx + 1e-9)
    out[j] = ((h >= 165) & (h <= 200) & (s >= 0.22) & (mx >= 0.28)).mean()
t = np.arange(J) / 2
bounds = [0.5] + [b for a, b, _ in cuts['dips_start_end_minluma'] if 1 < b < 332] + [309.45, 331.5]
bounds = sorted(bounds)
shots = []
for i in range(len(bounds) - 1):
    shots.append((bounds[i] + 0.6, bounds[i + 1] - 0.4))
med = np.array([np.median(out[max(0, j - 1):j + 2]) for j in range(J)])
ev = []
for a, b in shots:
    js = [j for j in range(J) if a <= t[j] <= b]
    for j in js:
        if j + 4 in js and j - 0 in js:
            dlt = med[j + 4] - med[j]
            if abs(dlt) >= 0.0025:
                ev.append([float(t[j]), float(t[j + 4]), round(float(dlt), 4)])
# merge consecutive same-sign events
merged = []
for e in ev:
    if merged and np.sign(e[2]) == np.sign(merged[-1][2]) and e[0] <= merged[-1][1]:
        merged[-1][1] = e[1]; merged[-1][2] = round(max(merged[-1][2], e[2], key=abs), 4)
    else:
        merged.append(list(e))
res = {'shots': shots, 'events_rise_fall': merged,
       'share_series_t_share': [[float(t[j]), round(float(out[j]), 5)] for j in range(0, J, 2)]}
json.dump(res, open(sys.argv[3], 'w'), indent=1)
for m in merged: print(m)
