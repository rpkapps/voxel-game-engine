"""Water-signature check in Part B: counts per 10 s window of
 (a) short rising narrowband elements (bubble-like): chirps.json tracks with 1500 <= f_min, f_max <= 3500 Hz,
     20 <= dur <= 40 ms, f_end - f_start >= 80 Hz;
 (b) high-frequency tonal elements: chirps_hf.json tracks (4-15.5 kHz tracker), all;
 (c) the same as (b) but with f_min >= 4500 Hz (to drop tracks locked to the tracker's 4 kHz lower edge).
Canal windows (canal on screen, from frame sheets): 520-530, 530-540, 560-570, 570-580, 585-595 s.
Reference: all other 10 s windows from 332 to 622 s (day shots before the sunset card).
Usage: python3 -I water_check.py <datadir>"""
import json, sys
import numpy as np
dd = sys.argv[1]
lo = json.load(open(dd + "/chirps.json"))["tracks"]
hf = json.load(open(dd + "/chirps_hf.json"))["tracks"]
ta = np.array([x["t"] for x in lo if 1500 <= x["f_min"] and x["f_max"] <= 3500 and 20 <= x["dur_ms"] <= 40 and x["f_end"] - x["f_start"] >= 80])
tb = np.array([x["t"] for x in hf])
tc = np.array([x["t"] for x in hf if x["f_min"] >= 4500])
canal = [(520, 530), (530, 540), (560, 570), (570, 580), (585, 595)]
ref = [(a, a + 10) for a in range(332, 622, 10) if not any(a < c1 and a + 10 > c0 for c0, c1 in canal)]
def cnt(t, w): return [int(((t >= a) & (t < b)).sum()) for a, b in w]
res = {"canal_windows": canal, "n_ref_windows": len(ref)}
for name, t in (("bubble_like", ta), ("hf_tonal_all", tb), ("hf_tonal_fmin_ge_4500", tc)):
    c, r = cnt(t, canal), np.array(cnt(t, ref))
    res[name] = {"canal": c, "ref_p25_50_75": [float(np.percentile(r, q)) for q in (25, 50, 75)], "ref_max": int(r.max())}
json.dump(res, open(dd + "/water_check.json", "w"), indent=1)
print(json.dumps(res))
