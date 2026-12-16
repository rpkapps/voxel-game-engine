"""Audio-video coupling in Part A: cross-correlation between the percussive onset envelope and the
local video change (fraction of 96x54 pixels changing > 8 gray levels), both at 30 fps.
Camera-move frames (fraction > 0.3) and their +-15 frame neighbourhood are excluded.
Null: same statistic with the audio series circularly shifted by random offsets (>= 10 s), 200 draws.
Usage: python3 -I av_sync.py <datadir>"""
import json, sys
import numpy as np
dd = sys.argv[1]
h = np.load(dd + "/hpss.npz"); v = np.load(dd + "/video_local.npz")
odf = h["odf_p"].astype(float); tf = np.arange(len(odf)) * 512 / 48000
tv = v["t"]; g = v["frac_gt8"].astype(float)
selA = tv < 331.0
tv, g = tv[selA], g[selA]
# audio onset strength per video frame interval: max of odf in (t-1/30, t]
idx = np.searchsorted(tf, tv)
a = np.array([odf[max(0, i - 3):i + 1].max() for i in idx])
bad = g > 0.3
badd = np.convolve(bad.astype(float), np.ones(31), mode="same") > 0
ok = ~badd
def zs(x): x = x - x[ok].mean(); return x / (x[ok].std() + 1e-12)
az, gz = zs(np.log1p(a)), zs(np.log1p(1000 * g))
res = {"frames_used": int(ok.sum())}
lags = range(-60, 61)
cc = []
for L in lags:
    if L >= 0: x, y, m = az[:len(az) - L], gz[L:], ok[:len(ok) - L] & ok[L:]
    else: x, y, m = az[-L:], gz[:L], ok[-L:] & ok[:L]
    cc.append(float((x[m] * y[m]).mean()))
cc = np.array(cc)
k = int(np.argmax(cc))
res["cc_max"] = round(float(cc[k]), 4); res["cc_argmax_lag_frames"] = int(list(lags)[k])
res["cc_at_lag0"] = round(float(cc[60]), 4)
rng = np.random.default_rng(7)
null = []
for _ in range(200):
    s = int(rng.integers(300, len(az) - 300))
    ar = np.roll(az, s); okr = np.roll(ok, s) & ok
    best = max(float((ar[:len(ar)-L][okr[:len(ar)-L] & ok[L:]] * gz[L:][okr[:len(ar)-L] & ok[L:]]).mean()) if L >= 0 else
               float((ar[-L:][okr[-L:] & ok[:L]] * gz[:L][okr[-L:] & ok[:L]]).mean()) for L in range(-60, 61, 3))
    null.append(best)
null = np.array(null)
res["null_max_cc_p50_p95_p99"] = [round(float(np.percentile(null, p)), 4) for p in (50, 95, 99)]
res["cc_by_lag_s"] = {str(round(L / 30, 2)): round(float(c), 4) for L, c in zip(lags, cc) if L % 6 == 0}
print(json.dumps(res, indent=1))
json.dump(res, open(dd + "/av_sync.json", "w"), indent=1)
