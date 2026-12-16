"""Clip 3: raised-plateau edge per column. Greenness g = G - (R+B)/2 averaged over 3 columns.
The grass band is the longest run (y 120..239) with g > 22 (bridging gaps <= 2 px); report its
top and bottom (bottom = top of the rock face). Usage: python3 -I plateau.py F0 F1 COL[,COL...]"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib
f0, f1 = int(sys.argv[1]), int(sys.argv[2])
cols = [int(v) for v in sys.argv[3].split(",")]
fr = xlib.load(3)
print("frame " + " ".join("x%d(top,bot)" % c for c in cols))
for i in range(f0, f1 + 1):
    out = []
    for c in cols:
        col = fr[i][120:240, c - 1:c + 2].mean(axis=1)
        g = col[:, 1] - (col[:, 0] + col[:, 2]) / 2
        m = g > 22
        # bridge gaps of <= 2
        mm = m.copy()
        for y in range(1, len(m) - 2):
            if not m[y] and m[y - 1] and (m[y + 1] or m[y + 2]):
                mm[y] = True
        best = (0, -1, -1); y = 0
        while y < len(mm):
            if mm[y]:
                s = y
                while y < len(mm) and mm[y]: y += 1
                if y - s > best[0]: best = (y - s, s, y - 1)
            else:
                y += 1
        out.append("(%3d,%3d)" % (best[1] + 120, best[2] + 120))
    print("f%3d " % i + " ".join("%12s" % o for o in out))
