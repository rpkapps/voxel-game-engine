"""Clip 1: mean RGB of two wall patches (inside the palette arc, not covered by swatches) per
frame, and per-frame change magnitude. Usage: python3 -I wallcol.py"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib
fr = xlib.load(1)
P = {"A": (318, 335, 85, 110), "B": (340, 352, 100, 125)}  # x0,x1,y0,y1
prev = None
for i in range(0, 50):
    s = "f%2d" % i
    cur = []
    for k, (x0, x1, y0, y1) in P.items():
        m = fr[i][y0:y1, x0:x1].reshape(-1, 3).mean(axis=0)
        cur.append(m)
        s += "  %s rgb=(%5.1f %5.1f %5.1f)" % (k, *m)
    cur = np.concatenate(cur)
    if prev is not None:
        s += "  d=%5.1f" % np.abs(cur - prev).mean()
    prev = cur
    print(s)
