"""Audio level vs video change for a window. Usage: python3 -I fig_av.py <datadir> <t0> <t1> <out.png>"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np
from plot import panels
dd = sys.argv[1]; t0, t1 = float(sys.argv[2]), float(sys.argv[3])
s = np.load(dd + "/segments.npz"); v = np.load(dd + "/video.npz"); h = np.load(dd + "/hpss.npz")
rms = s["rms_db"]; ta = (np.arange(len(rms)) + 0.5) / 1000
sel = (ta >= t0) & (ta < t1)
t = ta[sel]
vd = np.interp(t, v["t"], v["d"])
tf = np.arange(len(h["odf_p"])) * 512 / 48000
op = np.interp(t, tf, h["odf_p"]); oh = np.interp(t, tf, h["odf_h"])
step = 2 if t1 - t0 <= 60 else 10
panels(sys.argv[4], t, [("1 ms RMS dBFS", rms[sel], -100, 0, "black"),
                        ("video change (gray lvl)", np.log10(vd + 0.01), -2, 1.7, "blue"),
                        ("onset flux perc", op, 0, np.percentile(op, 99.5), "red"),
                        ("onset flux harm", oh, 0, np.percentile(oh, 99.5), "darkgreen")],
       title="audio vs video %g-%g s" % (t0, t1), xticks=step)
