"""Clip 5: flower painting. Per frame in box x 0..330, y 150..287:
pink = (R-G > 62) & (B-G > -38) & (R > 150); pale = (R > 200) & (G > 150) & (B > 125) & (B-G > -35)
& not near-white UI; ring = near-white UI (min(RGB) > 215, chroma < 40) - centroid of the brush ring.
Also the UI flower panel: count of panel-green pixels (G > R+15, G > 150) in x 380..600, y 180..287.
Usage: python3 -I flowers.py"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib
fr = xlib.load(5)
prev = None
for i, im in enumerate(fr):
    r = im[150:288, 0:330]
    R, G, B = r[..., 0], r[..., 1], r[..., 2]
    ui = (r.min(axis=2) > 215) & (r.max(axis=2) - r.min(axis=2) < 40)
    pink = (R - G > 62) & (B - G > -38) & (R > 150)
    pale = (R > 200) & (G > 150) & (B > 125) & (B - G > -35) & ~ui
    ys, xs = np.nonzero(ui)
    ring = "ring n=%4d" % len(xs) + (" cx=%5.1f cy=%5.1f" % (xs.mean(), ys.mean() + 150) if len(xs) > 15 else " " * 22)
    p = im[180:288, 380:600]
    panel = int(((p[..., 1] > p[..., 0] + 15) & (p[..., 1] > 150)).sum())
    print("f%3d pink=%5d pale=%5d %s panel=%5d" % (i, pink.sum(), pale.sum(), ring, panel))
