#!/usr/bin/env python3
"""Probe candidate boxes for the re-picks after the independent check: per box, n, L p5/p50/p95,
mean OKLab -> L, C, hue, linear Y mean, and (optionally) row means of L. Same colour maths as
shading.py (common.load). Prints only; used to choose boxes, not as a reported result unless cited.
Usage: python3 -I boxprobe.py RID [--rows] x0,y0,x1,y1 [x0,y0,x1,y1 ...]"""
import math, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import load  # noqa: E402
rid = sys.argv[1]
rows = '--rows' in sys.argv
cols = '--cols' in sys.argv
enc, lin, lab, Y = load(rid)
for a in sys.argv[2:]:
    if a.startswith('--'):
        continue
    x0, y0, x1, y1 = [int(v) for v in a.split(',')]
    p = lab[y0:y1, x0:x1].reshape(-1, 3)
    L = p[:, 0]
    Lm, am, bm = p.mean(axis=0)
    q = np.percentile(L, [5, 50, 95])
    print(f'{a}: n={len(L)} L p5/p50/p95={q[0]:.3f}/{q[1]:.3f}/{q[2]:.3f} mean L={Lm:.4f} C={math.hypot(am, bm):.4f} '
          f'hue={math.degrees(math.atan2(bm, am)) % 360:.1f} Y={Y[y0:y1, x0:x1].mean():.5f} L_sd={L.std():.4f}')
    if rows:
        st = max(1, (y1 - y0) // 12)
        print('   rows (y, L mean):', [(y, round(float(lab[y:y + st, x0:x1, 0].mean()), 3)) for y in range(y0, y1, st)])
    if cols:
        st = max(1, (x1 - x0) // 12)
        print('   cols (x, L mean):', [(x, round(float(lab[y0:y1, x:x + st, 0].mean()), 3)) for x in range(x0, x1, st)])
