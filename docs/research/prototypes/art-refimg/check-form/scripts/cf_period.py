#!/usr/bin/env python3
"""cf_period.py (check-form): dominant period of a texture along one axis by averaging the
autocorrelation of the detrended OKLab-L gradient over many short profiles.
usage: cf_period.py IMG x0 y0 x1 y1 AXIS(v|h) BAND MINLAG MAXLAG
AXIS v: profiles run down columns (period between rows: course pitch); h: along rows (tile pitch).
BAND: profiles are averages over BAND px perpendicular to the axis."""
import sys
import numpy as np
from PIL import Image
img = np.asarray(Image.open(sys.argv[1]).convert("RGB")).astype(np.float64) / 255
x0, y0, x1, y1 = map(int, sys.argv[2:6]); ax = sys.argv[6]; band = int(sys.argv[7]); lo, hi = int(sys.argv[8]), int(sys.argv[9])
lin = np.where(img <= 0.04045, img / 12.92, ((img + 0.055) / 1.055) ** 2.4)
L = np.cbrt(lin @ np.array([0.4122214708, 0.5363325363, 0.0514459929]) * 0 + np.cbrt(lin @ np.array([[0.4122214708, 0.5363325363, 0.0514459929],[0.2119034982, 0.6806995451, 0.1073969566],[0.0883024619, 0.2817188376, 0.6299787005]]).T) @ np.array([0.2104542553, 0.7936177850, -0.0040720468]))
sub = L[y0:y1, x0:x1]
if ax == "h":
    sub = sub.T
acs = []
for j in range(0, sub.shape[1] - band + 1, band):
    p = sub[:, j:j + band].mean(1)
    g = np.diff(p)
    g = g - g.mean()
    ac = np.correlate(g, g, "full")[len(g) - 1:]
    if ac[0] <= 0:
        continue
    acs.append(ac[:hi + 1] / ac[0])
A = np.mean(acs, 0)
k = lo + int(np.argmax(A[lo:hi + 1]))
# parabolic refinement
if lo < k < hi:
    a, b, c = A[k - 1], A[k], A[k + 1]
    kk = k + 0.5 * (a - c) / (a - 2 * b + c)
else:
    kk = float(k)
print(f"profiles {len(acs)} peak lag {kk:.2f} px (ac {A[k]:.3f})")
print(" ".join(f"{i}:{A[i]:.2f}" for i in range(lo, hi + 1)))
