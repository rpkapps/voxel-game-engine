"""Independent structure check from 64x36 grey frames (bilinear) of all 23,941 frames.
Dips: mean luma < 50 % of the median over +-2 s. Hard changes: MAD(n-1,n) > 12 and > 5x the
median MAD over +-0.5 s, and not inside a dip. Static share: MAD < 0.5 (64x36, different scale).
usage: python3 -I v_cuts.py data/g64x36.raw data/cuts.json
"""
import sys, json
import numpy as np
W, H, FPS = 64, 36, 30.0
g = np.fromfile(sys.argv[1], dtype=np.uint8)
n = g.size // (W * H)
g = g[:n * W * H].reshape(n, H, W).astype(np.float32)
mean = g.mean(axis=(1, 2))
mad = np.concatenate([[0], np.abs(np.diff(g, axis=0)).mean(axis=(1, 2))])
res = {'n_frames': int(n)}
# dips
dip = np.zeros(n, bool)
for i in range(n):
    a, b = max(0, i - 60), min(n, i + 61)
    dip[i] = mean[i] < 0.5 * np.median(mean[a:b])
runs = []
i = 0
while i < n:
    if dip[i]:
        j = i
        while j + 1 < n and dip[j + 1]:
            j += 1
        runs.append([round(i / FPS, 3), round(j / FPS, 3), round(float(mean[i:j + 1].min()), 1)])
        i = j + 1
    else:
        i += 1
res['dips_start_end_minluma'] = runs
near_dip = np.zeros(n, bool)
for a, b, _ in runs:
    near_dip[max(0, int(a * FPS) - 3):int(b * FPS) + 4] = True
hard = []
for i in range(1, n):
    a, b = max(1, i - 15), min(n, i + 16)
    m = np.median(mad[a:b])
    if mad[i] > 12 and mad[i] > 5 * max(m, 0.5) and not near_dip[i]:
        hard.append([i, round(i / FPS, 3), round(float(mad[i]), 1), round(float(m), 2)])
res['hard_changes_frame_t_mad_localmed'] = hard
for name, (t0, t1) in (('build', (0, 331.4)), ('walk', (331.8, 789.0))):
    m = mad[int(t0 * FPS) + 1:int(t1 * FPS)]
    res['static_share_mad_lt_0.5_' + name] = float((m < 0.5).mean())
    res['mad_p50_' + name] = float(np.median(m))
np.save(sys.argv[2].replace('.json', '_mad.npy'), mad)
np.save(sys.argv[2].replace('.json', '_mean.npy'), mean)
json.dump(res, open(sys.argv[2], 'w'), indent=1)
print(json.dumps(res, indent=1))
