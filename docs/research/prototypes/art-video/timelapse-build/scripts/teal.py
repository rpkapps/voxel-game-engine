"""Share of 'blue-green roof' pixels per 1 s frame (s_k at t=k+0.467) in the build shots.
Class: OKLab hue 135..170 deg, chroma 0.035..0.080, L 0.45..0.75 (from patch samples:
teal roof L=0.58 C=0.052 h=144; grass L=0.69 C=0.097 h=119; teal tree L=0.40 h=179; water C=0.027).
Run: python3 -I teal.py FRAMES_DIR OUT.json [k0 k1]"""
import sys, os, json
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from artstats import srgb_to_linear, linear_to_oklab
d, out = sys.argv[1], sys.argv[2]
k0, k1 = (int(sys.argv[3]), int(sys.argv[4])) if len(sys.argv) > 4 else (0, 332)
res = []
for k in range(k0, k1):
    a = np.asarray(Image.open(os.path.join(d, f's_{k:04d}.jpg')).convert('RGB').resize((320, 180), Image.BOX)).astype(np.float64) / 255
    lab = linear_to_oklab(srgb_to_linear(a).reshape(-1, 3))
    L, A, B = lab[:, 0], lab[:, 1], lab[:, 2]
    C = np.hypot(A, B); h = np.degrees(np.arctan2(B, A)) % 360
    m = (h >= 135) & (h <= 170) & (C >= 0.035) & (C <= 0.08) & (L >= 0.45) & (L <= 0.75)
    res.append({'k': k, 't': round(k + 0.467, 3), 'teal': round(float(m.mean()), 5)})
json.dump(res, open(out, 'w'))
for r in res:
    if r['k'] % 1 == 0:
        print(r['t'], r['teal'])
