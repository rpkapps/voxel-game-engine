"""Clip 5: flower-picker UI panel area. Panel-green pixels (G > R+8, G > 130, G - B > 35) in box
x 230..339, y 200..287 per frame, with bbox. Usage: python3 -I panel5.py F0 F1"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib
f0, f1 = int(sys.argv[1]), int(sys.argv[2])
fr = xlib.load(5)
for i in range(f0, f1 + 1):
    r = fr[i][200:288, 230:340]
    R, G, B = r[..., 0], r[..., 1], r[..., 2]
    m = (G > R + 8) & (G > 130) & (G - B > 35)
    ys, xs = np.nonzero(m)
    s = "f%3d green=%5d" % (i, m.sum())
    if len(xs) > 20:
        s += " x%3d-%3d y%3d-%3d" % (xs.min() + 230, xs.max() + 230, ys.min() + 200, ys.max() + 200)
    print(s)
