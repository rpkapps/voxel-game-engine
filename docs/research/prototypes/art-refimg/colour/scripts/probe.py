#!/usr/bin/env python3
"""Scratch probe: OKLab L, C, hue percentiles of chromatic pixels in boxes. Usage: probe.py rid "x0,y0,x1,y1;..." [Cmin]"""
import os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import load
rid = sys.argv[1]
cmin = float(sys.argv[3]) if len(sys.argv) > 3 else 0.0
enc, lin, lab, Y = load(rid)
for b in sys.argv[2].split(';'):
    x0, y0, x1, y1 = map(int, b.split(','))
    L = lab[y0:y1, x0:x1, 0].ravel(); a = lab[y0:y1, x0:x1, 1].ravel(); bb = lab[y0:y1, x0:x1, 2].ravel()
    C = np.hypot(a, bb); h = np.degrees(np.arctan2(bb, a)) % 360
    m = C >= cmin
    q = lambda v: [round(float(x), 3) for x in np.percentile(v[m], [10, 50, 90])]
    print(b, 'n', int(m.sum()), 'L', q(L), 'C', q(C), 'h', q(h))
