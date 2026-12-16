#!/usr/bin/env python3
"""Scratch probe: hue histogram (20-degree bins) of chromatic pixels in a box, with L terciles per bin.
Usage: probe2.py rid x0,y0,x1,y1 Cmin"""
import os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import load
rid = sys.argv[1]; x0, y0, x1, y1 = map(int, sys.argv[2].split(',')); cmin = float(sys.argv[3])
enc, lin, lab, Y = load(rid)
p = lab[y0:y1, x0:x1].reshape(-1, 3)
C = np.hypot(p[:, 1], p[:, 2]); h = np.degrees(np.arctan2(p[:, 2], p[:, 1])) % 360
m = C >= cmin
for lo in range(0, 360, 20):
    s = m & (h >= lo) & (h < lo + 20)
    if s.sum() < 20:
        continue
    print(lo, int(s.sum()), 'L p10/50/90', [round(float(v), 3) for v in np.percentile(p[s, 0], [10, 50, 90])],
          'C p50', round(float(np.median(C[s])), 3))
