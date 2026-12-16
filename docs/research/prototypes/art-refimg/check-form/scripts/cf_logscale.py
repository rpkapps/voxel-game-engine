#!/usr/bin/env python3
"""cf_logscale.py (check-form): independent leaf-size estimate. Bright-blob detection by
scale-normalised Laplacian of Gaussian (sigma^2 * LoG) on OKLab L in a region; local maxima of
-sigma^2*LoG over (x, y, sigma) above a threshold; for each blob, the long axis length is taken
from the second moments of the thresholded blob at its scale. Reports blob-diameter statistics
(2*sqrt(2)*sigma) and long-axis lengths.
usage: cf_logscale.py IMG x0 y0 x1 y1 [THR]"""
import math, sys
import numpy as np
from PIL import Image
im = np.asarray(Image.open(sys.argv[1]).convert("RGB")).astype(np.float64) / 255
x0, y0, x1, y1 = map(int, sys.argv[2:6]); thr = float(sys.argv[6]) if len(sys.argv) > 6 else 0.02
lin = np.where(im <= 0.04045, im / 12.92, ((im + 0.055) / 1.055) ** 2.4)
M1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566], [0.0883024619, 0.2817188376, 0.6299787005]])
L = np.cbrt(lin @ M1.T) @ np.array([0.2104542553, 0.7936177850, -0.0040720468])
pad = min(30, x0, y0)
sub = L[y0 - pad:y1 + pad, x0 - pad:x1 + pad]
def gauss(a, s):
    r = int(math.ceil(4 * s)); x = np.arange(-r, r + 1); k = np.exp(-0.5 * (x / s) ** 2); k /= k.sum()
    a = np.apply_along_axis(lambda v: np.convolve(np.pad(v, r, mode="edge"), k, "valid"), 0, a)
    return np.apply_along_axis(lambda v: np.convolve(np.pad(v, r, mode="edge"), k, "valid"), 1, a)
sigmas = [1.5 * 1.15 ** i for i in range(14)]
stack = []
for s in sigmas:
    g = gauss(sub, s)
    lap = np.zeros_like(g)
    lap[1:-1, 1:-1] = g[:-2, 1:-1] + g[2:, 1:-1] + g[1:-1, :-2] + g[1:-1, 2:] - 4 * g[1:-1, 1:-1]
    stack.append(-s * s * lap)
S = np.array(stack)[:, pad:-pad, pad:-pad]
# local maxima in 3x3x3
from itertools import product
mx = np.full(S.shape, True)
P = np.pad(S, 1, constant_values=-np.inf)
for dz, dy, dx in product((-1, 0, 1), repeat=3):
    if dz == dy == dx == 0: continue
    mx &= S >= P[1 + dz:1 + dz + S.shape[0], 1 + dy:1 + dy + S.shape[1], 1 + dx:1 + dx + S.shape[2]]
mx &= S > thr
mx[0] = False; mx[-1] = False
k, yy, xx = np.nonzero(mx)
d = np.array([2 * math.sqrt(2) * sigmas[i] for i in k])
print(f"blobs {len(d)}; equivalent blob diameter px: median {np.median(d):.1f}, IQR {np.percentile(d,25):.1f}-{np.percentile(d,75):.1f}")
# long axis: for each blob, threshold the band-passed image at half its peak in a window, second moments
lengths = []; aspects = []
for i, y, x in zip(k, yy, xx):
    s = sigmas[i]
    w = int(3 * s) + 2
    win = S[i, max(0, y - w):y + w + 1, max(0, x - w):x + w + 1]
    m = win >= 0.5 * S[i, y, x]
    # keep the component containing the centre (4-connected flood fill)
    cy, cx = y - max(0, y - w), x - max(0, x - w)
    seen = np.zeros_like(m); st = [(cy, cx)]
    while st:
        a, b = st.pop()
        if a < 0 or b < 0 or a >= m.shape[0] or b >= m.shape[1] or seen[a, b] or not m[a, b]: continue
        seen[a, b] = True; st += [(a + 1, b), (a - 1, b), (a, b + 1), (a, b - 1)]
    ys, xs = np.nonzero(seen)
    if len(ys) < 5: continue
    C = np.cov(np.vstack([xs, ys]))
    ev = np.sort(np.linalg.eigvalsh(C))[::-1]
    if ev[1] <= 0: continue
    lengths.append(4 * math.sqrt(ev[0])); aspects.append(math.sqrt(ev[0] / ev[1]))  # uniform ellipse: full length = 4*sqrt(var)
lengths = np.array(lengths); aspects = np.array(aspects)
print(f"long axis px (n {len(lengths)}): median {np.median(lengths):.1f}, IQR {np.percentile(lengths,25):.1f}-{np.percentile(lengths,75):.1f}; aspect median {np.median(aspects):.2f}, IQR {np.percentile(aspects,25):.2f}-{np.percentile(aspects,75):.2f}")
