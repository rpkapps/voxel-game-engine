"""Clip 1: palette swatch radius from difference against a palette-free reference frame.
mask = sum_RGB |frame - ref| > 45. Radius = median over 13 rays (+-45 deg, outward from the fitted
arc centre) of the last masked sample walking out from the swatch centre (step 0.5 px, r<=14),
stopping at the first run of >=3 unmasked samples (r <= RMAX, default 14). Usage: python3 -I swatch2.py REF F0 F1 [RMAX]"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib
C = np.array([(368.7, 68.3), (380.0, 83.8), (382.7, 102.7), (377.0, 121.3), (363.3, 135.0),
              (345.3, 140.5), (326.3, 137.5), (310.8, 126.0)])
cx, cy = 342.1, 99.7  # fitted arc centre (swatch.py)
ref, f0, f1 = map(int, sys.argv[1:4])
RMAXV = float(sys.argv[4]) if len(sys.argv) > 4 else 14.0
fr = xlib.load(1)
print("ref=f%d   " % ref + " ".join("sw%d " % (k + 1) for k in range(8)))
for i in range(f0, f1 + 1):
    m = np.abs(fr[i] - fr[ref]).sum(axis=2) > 45
    out = []
    for p in C:
        ang0 = np.arctan2(p[1] - cy, p[0] - cx)
        rs = []
        for a in np.radians(np.arange(-45, 46, 7.5)):
            th = ang0 + a; last = 0.0; gap = 0
            for r in np.arange(0.0, RMAXV + 0.01, 0.5):
                x = int(round(p[0] + r * np.cos(th))); y = int(round(p[1] + r * np.sin(th)))
                if m[y, x]:
                    last = r; gap = 0
                else:
                    gap += 1
                    if gap >= 3: break
            rs.append(last)
        out.append(float(np.median(rs)))
    print("f%3d    " % i + " ".join("%4.1f" % v for v in out))
