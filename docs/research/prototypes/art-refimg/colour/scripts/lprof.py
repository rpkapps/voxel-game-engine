#!/usr/bin/env python3
"""Print OKLab L/a/b profiles (mean over a band) along x or y. Usage:
python3 -I lprof.py SRC axis(x|y) fixed0 fixed1 start end step
axis=y: rows start..end, averaged over columns fixed0..fixed1; axis=x: columns, averaged over rows."""
import sys, numpy as np
from PIL import Image
M1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566], [0.0883024619, 0.2817188376, 0.6299787005]])
M2 = np.array([[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099], [0.0259040371, 0.7827717662, -0.8086757660]])
e = np.asarray(Image.open(sys.argv[1]).convert('RGB'), dtype=float) / 255
lin = np.where(e <= 0.04045, e / 12.92, ((e + 0.055) / 1.055) ** 2.4)
lab = np.cbrt(lin @ M1.T) @ M2.T
ax = sys.argv[2]; f0, f1, s, t, st = map(int, sys.argv[3:8])
for v in range(s, t, st):
    p = lab[v:v + st, f0:f1] if ax == 'y' else lab[f0:f1, v:v + st]
    m = p.reshape(-1, 3).mean(0)
    print(v, ' L %.3f a %+.4f b %+.4f C %.4f h %.0f' % (m[0], m[1], m[2], np.hypot(m[1], m[2]), np.degrees(np.arctan2(m[2], m[1])) % 360))
