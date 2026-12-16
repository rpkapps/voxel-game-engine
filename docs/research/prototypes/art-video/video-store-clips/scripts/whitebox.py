"""Bounding box / count / centroid of near-white UI pixels (min(RGB) > T) in a region, per frame.
(also requires chroma max-min < 45). Usage: python3 -I whitebox.py CLIP F0 F1 X0 X1 Y0 Y1 [T=200]"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib
c, f0, f1, X0, X1, Y0, Y1 = map(int, sys.argv[1:8])
T = int(sys.argv[8]) if len(sys.argv) > 8 else 200
fr = xlib.load(c)
for i in range(f0, f1 + 1):
    reg = fr[i][Y0:Y1, X0:X1]
    m = (reg.min(axis=2) > T) & (reg.max(axis=2) - reg.min(axis=2) < 45)
    ys, xs = np.nonzero(m)
    if len(xs) < 3:
        print("f%3d n=%4d" % (i, len(xs))); continue
    print("f%3d n=%4d x%3d-%3d y%3d-%3d cx=%.1f cy=%.1f" % (i, len(xs), xs.min() + X0, xs.max() + X0, ys.min() + Y0, ys.max() + Y0, xs.mean() + X0, ys.mean() + Y0))
