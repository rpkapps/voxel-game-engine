"""Per-shot editing activity on 320x180 frames (own method). Step = 1 s (frame j -> j+2 at 0.5 s spacing).
Pixel changed if the summed |RGB| difference > 45 for j->j+2 AND for j->j+4 (persistent).
Steps overlapping a dip (+-0.5 s) or a camera move (64x36 grey MAD > 1.0 in > 30 % of the frames of the
step) are excluded. Threshold: active if share >= 4x the median share of all steps in the two quietest shots.
usage: python3 -I v_activity.py data/rgb320_half.raw data/cuts.json data/cuts_mad.npy data/activity.json"""
import sys, json
import numpy as np
PIX = int(sys.argv[5]) if len(sys.argv) > 5 else 45
THRK = float(sys.argv[6]) if len(sys.argv) > 6 else 4.0
fr = np.memmap(sys.argv[1], dtype=np.uint8, mode='r').reshape(-1, 180, 320, 3)
cuts = json.load(open(sys.argv[2])); mad = np.load(sys.argv[3])
dips = [(a, b) for a, b, _ in cuts['dips_start_end_minluma'] if b < 332]
bounds = sorted([0.5] + [b for a, b in dips if 1 < b < 331.4] + [309.45, 331.5])
shots = [(bounds[i] + 0.6, bounds[i + 1] - 0.4) for i in range(len(bounds) - 1)]
names = ['B%d' % (i + 1) for i in range(len(shots))]
def changed(j, k):
    a = np.asarray(fr[j]).astype(np.int16); b = np.asarray(fr[k]).astype(np.int16)
    return np.abs(a - b).sum(-1) > PIX
per = {}
for nm, (a, b) in zip(names, shots):
    vals = []
    j = int(np.ceil(a * 2))
    while (j + 4) / 2 <= b:
        t0, t1 = j / 2, (j + 2) / 2
        m = mad[int(t0 * 30) + 1:int(t1 * 30) + 1]
        if (m > 1.0).mean() > 0.3:
            j += 2; continue
        c = changed(j, j + 2) & changed(j, j + 4)
        vals.append([t0, float(c.mean())])
        j += 2
    per[nm] = vals
quiet = sorted(per, key=lambda k: np.median([v for _, v in per[k]]))[:2]
base = np.median([v for k in quiet for _, v in per[k]])
thr = THRK * base
res = {'shots': dict(zip(names, shots)), 'quiet_shots': quiet, 'base_median_share': float(base), 'threshold': float(thr), 'per_shot': {}}
tot_n = tot_a = 0
for nm in names:
    v = np.array([x for _, x in per[nm]])
    na = int((v >= thr).sum())
    res['per_shot'][nm] = {'steps': len(v), 'active': na, 'share': round(na / max(1, len(v)), 2), 'median': round(float(np.median(v)), 4)}
    tot_n += len(v); tot_a += na
    print(nm, res['per_shot'][nm])
res['total'] = {'steps': tot_n, 'active': tot_a, 'share': round(tot_a / tot_n, 3)}
print('total', res['total'], 'thr', thr, 'quiet', quiet)
json.dump(res, open(sys.argv[4], 'w'), indent=1)
