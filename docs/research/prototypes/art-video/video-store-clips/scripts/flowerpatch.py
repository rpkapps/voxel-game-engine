"""Clip 5: pink-flower fraction in small patches over time (same pink rule as flowers.py), plus the
topmost pink row in each patch column band (flower top height proxy).
Usage: python3 -I flowerpatch.py F0 F1 cx,cy[;cx,cy...] HALF"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib
f0, f1 = int(sys.argv[1]), int(sys.argv[2])
P = [tuple(map(int, s.split(","))) for s in sys.argv[3].split(";")]
H = int(sys.argv[4])
fr = xlib.load(5)
print("frame " + " ".join("(%d,%d):frac top" % p for p in P))
for i in range(f0, f1 + 1):
    s = "f%3d" % i
    for cx, cy in P:
        r = fr[i][cy - H:cy + H, cx - H:cx + H]
        R, G, B = r[..., 0], r[..., 1], r[..., 2]
        pink = (R - G > 62) & (B - G > -38) & (R > 150)
        rows = np.nonzero(pink.sum(axis=1) >= 3)[0]
        top = (cy - H + rows.min()) if len(rows) else -1
        s += "   %.2f %4d" % (pink.mean(), top)
    print(s)
