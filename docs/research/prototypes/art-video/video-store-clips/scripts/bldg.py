"""Clip 1: building silhouette per frame. mask = (R - G > 12) & (R > 70) ("brick/roof" colours; grass,
trees and the blue tower fail it). For columns COLS, report the topmost mask row (first run of 3
mask pixels, scanning down from y=0) and the mask area inside box X0..X1 x Y0..Y1.
Usage: python3 -I bldg.py F0 F1 X0 X1 Y0 Y1 COL[,COL...]"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib
f0, f1, X0, X1, Y0, Y1 = map(int, sys.argv[1:7])
cols = [int(v) for v in sys.argv[7].split(",")]
fr = xlib.load(1)
print("frame area  " + " ".join("top@%d" % c for c in cols))
for i in range(f0, f1 + 1):
    im = fr[i]
    m = (im[..., 0] - im[..., 1] > 12) & (im[..., 0] > 70)
    area = int(m[Y0:Y1, X0:X1].sum())
    tops = []
    for c in cols:
        col = m[Y0:Y1, c]
        t = -1
        for y in range(len(col) - 2):
            if col[y] and col[y + 1] and col[y + 2]:
                t = y + Y0; break
        tops.append(t)
    print("f%3d %5d  " % (i, area) + " ".join("%6d" % t for t in tops))
