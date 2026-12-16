"""trunk_width.py IMG X0 X1 Y0 Y1 LMIN CMAX OUT_JSON: width profile of a light, low-chroma trunk.
Per row y in [Y0, Y1): pixels in x [X0, X1) with OKLab L >= LMIN and chroma <= CMAX; the longest
run of such pixels (gaps <= 2 px bridged) gives the trunk's left and right edges and width."""
import sys, os, json
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(sys.argv[0]))))
from silhouette import srgb8_to_oklab
img = sys.argv[1]; x0, x1, y0, y1 = map(int, sys.argv[2:6]); lmin, cmax = map(float, sys.argv[6:8])
A = np.asarray(Image.open(img).convert("RGB"))
lab = srgb8_to_oklab(A[y0:y1, x0:x1])
M = (lab[..., 0] >= lmin) & (np.hypot(lab[..., 1], lab[..., 2]) <= cmax)
rows = []
for j in range(M.shape[0]):
    r = M[j].copy()
    idx = np.nonzero(r)[0]
    if len(idx) == 0: rows.append(None); continue
    # bridge gaps <= 2
    for a, b in zip(idx[:-1], idx[1:]):
        if 1 < b - a <= 3: r[a:b] = True
    d = np.diff(np.concatenate(([0], r.astype(int), [0])))
    s = np.nonzero(d == 1)[0]; e = np.nonzero(d == -1)[0]
    k = int(np.argmax(e - s))
    rows.append((y0 + j, x0 + int(s[k]), x0 + int(e[k]), int(e[k] - s[k])))
out = [r for r in rows if r]
json.dump(out, open(sys.argv[8], "w"))
for r in out[::5]: print(r)
