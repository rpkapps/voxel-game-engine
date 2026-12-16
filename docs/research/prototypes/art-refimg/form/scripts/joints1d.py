"""joints1d.py IMG axis(x|y) POS HALFW A B [K] [THR] [MINSEP]: dark joints along a line.
Luma profile averaged over +-HALFW px perpendicular to the line, minus its K-px moving average
(default 15); local minima deeper than -THR (default 3) and >= MINSEP px apart (default 8).
Prints joint positions and spacings (JSON)."""
import sys, json
import numpy as np
from PIL import Image
img, ax = sys.argv[1], sys.argv[2]
pos, hw, a, b = map(int, sys.argv[3:7])
k = int(sys.argv[7]) if len(sys.argv) > 7 else 15
thr = float(sys.argv[8]) if len(sys.argv) > 8 else 3.0
ms = int(sys.argv[9]) if len(sys.argv) > 9 else 8
A = np.asarray(Image.open(img).convert("RGB")).astype(float)
Y = A @ np.array([0.2126, 0.7152, 0.0722])
prof = Y[pos - hw:pos + hw + 1, a:b].mean(0) if ax == "x" else Y[a:b, pos - hw:pos + hw + 1].mean(1)
p = np.pad(prof, k // 2, mode="edge"); c = np.cumsum(np.insert(p, 0, 0)); hp = prof - (c[k:] - c[:-k]) / k
mins = []
h = max(2, ms // 3)
for i in range(h, len(hp) - h):
    if hp[i] < -thr and hp[i] == hp[i - h:i + h + 1].min():
        if not mins or i - mins[-1] >= ms: mins.append(i)
pos_ = [a + i for i in mins]
print(json.dumps({"axis": ax, "line": pos, "halfw": hw, "range": [a, b], "joints": pos_,
                  "depth": [round(float(hp[i]), 1) for i in mins], "spacing": np.diff(pos_).tolist()}))
