"""Overview time-series figure. Usage: python3 -I fig_overview.py <datadir> <out.png>"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np
from plot import panels
d = np.load(sys.argv[1] + "/overview.npz")
def smooth(t, y, w_s):
    dt = t[1] - t[0]; k = max(1, int(w_s / dt)); c = np.convolve(y, np.ones(k) / k, mode="same"); return c
t = d["tfr"]
series = [
    ("short-term LUFS (3 s)", d["lst"], -70, -20, "black"),
    ("momentary LUFS (0.4 s)", d["lm"], -80, -15, "blue"),
    ("centroid Hz (1 s mean)", smooth(t, d["centroid"], 1.0), 0, 6000, "darkgreen"),
    ("log10 flatness (1 s)", smooth(t, np.log10(d["flat"] + 1e-9), 1.0), -4, 0, "purple"),
    ("peak power frac 50-5k (1 s)", smooth(t, d["peak_frac"], 1.0), 0, 1, "red"),
]
# all series need common t: resample loudness series onto their own t -> plot separately with same axis
import plot
ts, tm = d["ts"] + 1.5, d["tm"] + 0.2
series2 = []
for (lab, y, lo, hi, col) in series:
    if lab.startswith("short"):
        series2.append((lab, np.interp(t, ts, y), lo, hi, col))
    elif lab.startswith("moment"):
        series2.append((lab, np.interp(t, tm, y), lo, hi, col))
    else:
        series2.append((lab, y, lo, hi, col))
panels(sys.argv[2], t, series2, title="Timelapse audio overview (mid channel; STFT 4096/2048)", xticks=60)
