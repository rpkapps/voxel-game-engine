#!/usr/bin/env python3
"""Row profiles of mean OKLab L over column ranges, to locate horizontal bands (used for the CC-10
re-check of ref1's tower band). Same colour maths as shading.py (common.load). Prints only.
Usage: python3 -I bandprof.py RID Y0 Y1 STEP x0-x1 [x0-x1 ...]"""
import os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import load  # noqa: E402
rid = sys.argv[1]
y0, y1, st = int(sys.argv[2]), int(sys.argv[3]), int(sys.argv[4])
enc, lin, lab, Y = load(rid)
for a in sys.argv[5:]:
    x0, x1 = [int(v) for v in a.split('-')]
    prof = [(y, round(float(lab[y:y + 1, x0:x1, 0].mean()), 3)) for y in range(y0, y1, st)]
    print(f'x {x0}-{x1}:', prof)
