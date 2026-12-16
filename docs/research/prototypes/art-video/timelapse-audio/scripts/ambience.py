"""Background ("floor") spectrum over time: per 5 s window and band, the 10th percentile of the
40-band power (HPSS harmonic + percussive = full mid power) across 10.7 ms frames; plus the side/mid
power ratio of the quietest 20 % of 50 ms blocks per window (stereo width of the background).
Usage: python3 -I ambience.py <datadir> <figdir>"""
import json, sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np
from common import read_wav_f32, write_png_rgb
dd, fd = sys.argv[1], sys.argv[2]
h = np.load(dd + "/hpss.npz")
B = h["bandP"].astype(np.float64) + h["bandH"].astype(np.float64)
edges = h["edges"]; cen = np.sqrt(edges[:-1] * edges[1:])
fr = 48000 / 512
W = 5.0
nw = int(798 / W)
floor = np.zeros((40, nw))
for i in range(nw):
    seg = B[:, int(i * W * fr):int((i + 1) * W * fr)]
    floor[:, i] = np.percentile(seg, 10, axis=1)
fdb = 10 * np.log10(floor + 1e-20)
x, fs = read_wav_f32(dd + "/track.wav")
mid = 0.5 * (x[:, 0] + x[:, 1]); side = 0.5 * (x[:, 0] - x[:, 1]); del x
blk = int(0.05 * fs)
nb = len(mid) // blk
pm = (mid[:nb * blk] ** 2).reshape(nb, blk).mean(1); ps = (side[:nb * blk] ** 2).reshape(nb, blk).mean(1)
per = int(W / 0.05)
sm = []
for i in range(nw):
    a, b = pm[i * per:(i + 1) * per], ps[i * per:(i + 1) * per]
    q = a <= np.percentile(a, 20)
    sm.append(10 * np.log10(b[q].sum() / (a[q].sum() + 1e-30) + 1e-30))
sm = np.array(sm)
tw = (np.arange(nw) + 0.5) * W
res = {"window_s": W}
valid = cen > 45
for name, a, b in (("A", 0, 331), ("B", 335, 790)):
    s = (tw >= a) & (tw < b)
    prof = np.median(fdb[:, s], axis=1)
    res["floor_band_db_median_" + name] = {"%.0f" % c: round(float(p), 1) for c, p, v in zip(cen, prof, valid) if v and np.isfinite(p) and p > -150}
    res["floor_total_db_p10_50_90_" + name] = [round(float(np.percentile(10 * np.log10(floor[:, s].sum(0) + 1e-20), q)), 1) for q in (10, 50, 90)]
    res["quiet_side_to_mid_db_p10_50_90_" + name] = [round(float(np.percentile(sm[s], q)), 1) for q in (10, 50, 90)]
    # spectral slope of floor (dB/octave) between 200 Hz and 8 kHz
    m = (cen >= 200) & (cen <= 8000)
    sl = np.polyfit(np.log2(cen[m]), prof[m], 1)[0]
    res["floor_slope_db_per_oct_200_8k_" + name] = round(float(sl), 2)
# floor in segments of B by shot (cuts from video.json) to see scene dependence
cuts = [331.43, 363.4, 393.07, 418.43, 487.83, 648.6, 667.93, 798]
res["floor_by_shot"] = []
for a, b in zip(cuts[:-1], cuts[1:]):
    s = (tw >= a + 2.5) & (tw < b - 2.5)
    if not s.any(): continue
    prof = np.median(fdb[:, s], axis=1)
    lo = prof[(cen >= 100) & (cen < 500)].mean(); mi = prof[(cen >= 500) & (cen < 4000)].mean(); hi = prof[(cen >= 4000) & (cen < 16000)].mean()
    res["floor_by_shot"].append({"t0": a, "t1": b, "floor_db_100_500": round(float(lo), 1), "floor_db_500_4k": round(float(mi), 1),
                                 "floor_db_4k_16k": round(float(hi), 1), "side_to_mid_db": round(float(np.median(sm[s])), 1)})
np.savez_compressed(dd + "/ambience.npz", fdb=fdb, sm=sm, tw=tw, cen=cen)
# image of floor spectrum over time
v = fdb[valid][::-1]
top = np.nanpercentile(v[np.isfinite(v)], 99)
img = np.clip((v - (top - 60)) / 60, 0, 1)
img = np.repeat(np.repeat(img, 8, axis=0), 6, axis=1)
rgb = np.stack([img, img ** 2, 1 - img * 0.6], -1)
write_png_rgb(fd + "/ambience_floor.png", (rgb * 255).astype(np.uint8))
print(json.dumps(res, indent=1))
json.dump(res, open(dd + "/ambience.json", "w"), indent=1)
