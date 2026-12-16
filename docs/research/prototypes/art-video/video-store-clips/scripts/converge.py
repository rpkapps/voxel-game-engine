"""Convergence of a region toward a reference frame: per frame, mean |frame - ref| (RGB, 0..255)
and mean |frame - previous| inside box X0..X1 x Y0..Y1. Usage:
python3 -I converge.py CLIP REF F0 F1 X0 X1 Y0 Y1"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib
c, ref, f0, f1, X0, X1, Y0, Y1 = map(int, sys.argv[1:9])
fr = xlib.load(c)[:, Y0:Y1, X0:X1]
for i in range(f0, f1 + 1):
    dr = np.abs(fr[i] - fr[ref]).mean()
    dp = np.abs(fr[i] - fr[i - 1]).mean() if i > 0 else 0
    print("f%3d to_ref=%5.1f to_prev=%5.1f %s" % (i, dr, dp, "#" * int(round(dr))))
