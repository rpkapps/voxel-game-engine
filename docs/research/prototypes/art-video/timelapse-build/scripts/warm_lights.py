"""Share of warm emissive-looking pixels (OKLab L>=0.70, C>=0.06, hue 45..100 deg) per sampled frame.
Run: python3 -I warm_lights.py FRAMES_DIR k0 k1"""
import sys, os
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from artstats import srgb_to_linear, linear_to_oklab
d, k0, k1 = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
vals = []
for k in range(k0, k1):
    a = np.asarray(Image.open(os.path.join(d, f'f_{k:04d}.jpg')).convert('RGB').resize((480, 270), Image.BOX)).astype(np.float64) / 255
    lab = linear_to_oklab(srgb_to_linear(a).reshape(-1, 3))
    C = np.hypot(lab[:, 1], lab[:, 2]); h = np.degrees(np.arctan2(lab[:, 2], lab[:, 1])) % 360
    m = (lab[:, 0] >= 0.70) & (C >= 0.06) & (h >= 45) & (h <= 100)
    vals.append(float(m.mean()))
    print(k, round(5 * k + 2.467, 1), round(float(m.mean()) * 100, 3), '%  frame L_p50', round(float(np.median(lab[:, 0])), 3))
print('median %', round(float(np.median(vals)) * 100, 3), 'p90 %', round(float(np.percentile(vals, 90)) * 100, 3))
