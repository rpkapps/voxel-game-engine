"""sample.py IMG X0 Y0 X1 Y1 [...]: mean sRGB8 and OKLab/OKLCh (L, C, h) of boxes."""
import sys, math
import numpy as np
from PIL import Image
import os; sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(sys.argv[0]))))
from silhouette import srgb8_to_oklab
A = np.asarray(Image.open(sys.argv[1]).convert("RGB"))
v = list(map(int, sys.argv[2:]))
for i in range(0, len(v), 4):
    x0, y0, x1, y1 = v[i:i + 4]
    p = A[y0:y1, x0:x1].reshape(-1, 3)
    lab = srgb8_to_oklab(p)
    L, a, b = lab.mean(0)
    C = np.hypot(lab[:, 1], lab[:, 2]); h = np.degrees(np.arctan2(lab[:, 2], lab[:, 1])) % 360
    print((x0, y0, x1, y1), p.mean(0).round(1), "L %.3f a %.3f b %.3f | L p5-p95 %.3f-%.3f C p5-p95 %.3f-%.3f h p5-p95 %.0f-%.0f" % (
        L, a, b, *np.percentile(lab[:, 0], [5, 95]), *np.percentile(C, [5, 95]), *np.percentile(h, [5, 95])))
