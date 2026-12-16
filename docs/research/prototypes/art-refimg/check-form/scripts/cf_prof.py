#!/usr/bin/env python3
"""cf_prof.py (check-form): print an OKLab-L (and sRGB) profile along a row or column, averaged over
a band of +-half px, plus the absolute gradient. usage: cf_prof.py IMG (x|y) POS A B HALF
'x POS' = vertical profile at column POS from row A to B; 'y POS' = horizontal profile at row POS."""
import sys
import numpy as np
from PIL import Image
img = np.asarray(Image.open(sys.argv[1]).convert("RGB")).astype(np.float64)
mode, pos, a, b, half = sys.argv[2], int(sys.argv[3]), int(sys.argv[4]), int(sys.argv[5]), int(sys.argv[6])
c = img / 255.0
lin = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
M1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566], [0.0883024619, 0.2817188376, 0.6299787005]])
M2 = np.array([[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099], [0.0259040371, 0.7827717662, -0.8086757660]])
lab = np.cbrt(lin @ M1.T) @ M2.T
if mode == "x":
    seg = lab[a:b, pos - half:pos + half + 1].mean(1); rgb = img[a:b, pos - half:pos + half + 1].mean(1)
else:
    seg = lab[pos - half:pos + half + 1, a:b].mean(0); rgb = img[pos - half:pos + half + 1, a:b].mean(0)
L = seg[:, 0]
g = np.abs(np.gradient(L))
for i in range(len(L)):
    print(a + i, f"{L[i]:.3f}", f"{g[i]:.3f}", " ".join(f"{v:.0f}" for v in rgb[i]), "#" * int(g[i] * 400))
