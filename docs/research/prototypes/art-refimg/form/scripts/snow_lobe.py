"""snow_lobe.py IMG CX CY R OUT_JSON: snow cover on a canopy lobe by polar angle (R-OI).
Snow pixel: OKLab L >= 0.85 and chroma <= 0.035 (bright, near-neutral). Pixels inside the lobe
circle (centre CX, CY, radius R; annotated by eye) with radius >= 0.6 R (the visible rim zone,
where the surface normal tilts with the polar angle) are binned by polar angle from the zenith
(0 deg = up, 180 = down, both sides pooled) in 15-degree bins; reports the snow share per bin and
the angle where it first falls below 0.5."""
import sys, os, json, math
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(sys.argv[0]))))
from silhouette import srgb8_to_oklab
img = sys.argv[1]; cx, cy, r = map(float, sys.argv[2:5])
A = np.asarray(Image.open(img).convert("RGB"))
y0, y1, x0, x1 = int(cy - r), int(cy + r) + 1, int(cx - r), int(cx + r) + 1
lab = srgb8_to_oklab(A[y0:y1, x0:x1])
snow = (lab[..., 0] >= 0.85) & (np.hypot(lab[..., 1], lab[..., 2]) <= 0.035)
yy, xx = np.mgrid[y0:y1, x0:x1]
dx, dy = xx - cx, yy - cy
rho = np.hypot(dx, dy)
ang = np.degrees(np.arctan2(np.abs(dx), -dy))  # 0 = up
sel = (rho <= r) & (rho >= 0.6 * r)
bins = []
cross = None
for a in range(0, 180, 15):
    m = sel & (ang >= a) & (ang < a + 15)
    s = float(snow[m].mean()) if m.any() else None
    bins.append({"deg": [a, a + 15], "n": int(m.sum()), "snow_share": None if s is None else round(s, 3)})
    if cross is None and s is not None and s < 0.5:
        cross = a
res = {"image": img, "lobe": [cx, cy, r], "bins": bins, "first_bin_below_half_deg": cross,
       "snow_share_upper_half": round(float(snow[sel & (ang < 90)].mean()), 3),
       "snow_share_lower_half": round(float(snow[sel & (ang >= 90)].mean()), 3)}
json.dump(res, open(sys.argv[5], "w"), indent=1)
print(json.dumps(res))
