"""leaf_blobs.py IMG X0 Y0 X1 Y1 MODE THR OUT_JSON OVERLAY [AMIN AMAX]: isolated leaf blobs (R-OI).
MODE 'bright': leaves lighter than their surroundings (luma minus 21-px box mean > THR);
MODE 'dark': darker (box mean minus luma > THR). 4-connected components with area in
[AMIN, AMAX] px (default 40..1500) whose moment ellipse fits well (area / ellipse area in
0.75..1.15, i.e. a single convex blob, not merged leaves) give: length = 4 sqrt(l1),
width = 4 sqrt(l2) (axes of the ellipse with the same second moments), aspect = length/width.
Overlay: accepted blobs red, rejected grey, on the ROI at 2x."""
import sys, json, math, os
import numpy as np
from PIL import Image, ImageDraw
sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(sys.argv[0]))))
from silhouette import label4
img = sys.argv[1]; x0, y0, x1, y1 = map(int, sys.argv[2:6]); mode = sys.argv[6]; thr = float(sys.argv[7])
outj, outp = sys.argv[8], sys.argv[9]
amin = int(sys.argv[10]) if len(sys.argv) > 10 else 40; amax = int(sys.argv[11]) if len(sys.argv) > 11 else 1500
A = np.asarray(Image.open(img).convert("RGB")).astype(float)
Y = A @ np.array([0.2126, 0.7152, 0.0722])
k = 21
p = np.pad(Y, k // 2, mode="edge")
c = np.cumsum(np.cumsum(np.pad(p, ((1, 0), (1, 0))), 0), 1)
m = (c[k:, k:] - c[:-k, k:] - c[k:, :-k] + c[:-k, :-k]) / (k * k)
d = (Y - m) if mode == "bright" else (m - Y)
M = d[y0:y1, x0:x1] > thr
lab = label4(M)
n = lab.max()
acc, rej = [], []
yy, xx = np.mgrid[y0:y1, x0:x1]
for i in range(1, n + 1):
    s = lab == i
    a = int(s.sum())
    if a < amin or a > amax: continue
    ys, xs = yy[s].astype(float), xx[s].astype(float)
    if ys.min() == y0 or xs.min() == x0 or ys.max() == y1 - 1 or xs.max() == x1 - 1: continue
    cy, cx = ys.mean(), xs.mean()
    C = np.cov(np.vstack([xs - cx, ys - cy]), bias=True) + np.eye(2) / 12.0
    l, v = np.linalg.eigh(C)
    L, Wd = 4 * math.sqrt(l[1]), 4 * math.sqrt(max(l[0], 1e-9))
    fit = a / (math.pi * L * Wd / 4)
    rec = {"cx": round(cx, 1), "cy": round(cy, 1), "area": a, "length": round(L, 2), "width": round(Wd, 2),
           "aspect": round(L / Wd, 2), "angle_deg": round(math.degrees(math.atan2(v[1, 1], v[0, 1])), 1), "fit": round(fit, 3)}
    (acc if 0.75 <= fit <= 1.15 else rej).append(rec)
def st(key):
    v = np.array([r[key] for r in acc])
    return {"n": int(len(v)), "median": round(float(np.median(v)), 2), "p25": round(float(np.percentile(v, 25)), 2),
            "p75": round(float(np.percentile(v, 75)), 2), "p10": round(float(np.percentile(v, 10)), 2),
            "p90": round(float(np.percentile(v, 90)), 2)} if len(v) else {"n": 0}
res = {"image": img, "roi": [x0, y0, x1, y1], "mode": mode, "thr": thr, "area_range": [amin, amax],
       "length_px": st("length"), "width_px": st("width"), "aspect": st("aspect"), "accepted": acc, "n_rejected": len(rej)}
json.dump(res, open(outj, "w"), indent=1)
print(json.dumps({k: res[k] for k in ("roi", "mode", "thr", "length_px", "width_px", "aspect", "n_rejected")}))
ov = Image.fromarray(A[y0:y1, x0:x1].astype(np.uint8)).resize(((x1 - x0) * 2, (y1 - y0) * 2), Image.NEAREST)
o = np.asarray(ov).astype(float)
acc_ids = set()
for i in range(1, n + 1): pass
ids_acc = {(round(r["cx"], 1), round(r["cy"], 1)) for r in acc}
mask_acc = np.zeros(M.shape, bool); mask_rej = np.zeros(M.shape, bool)
for i in range(1, n + 1):
    s = lab == i
    a = int(s.sum())
    if a < amin or a > amax: continue
    key = (round(float(xx[s].mean()), 1), round(float(yy[s].mean()), 1))
    if key in ids_acc: mask_acc |= s
    else: mask_rej |= s
big = lambda mm: np.repeat(np.repeat(mm, 2, 0), 2, 1)
o[big(mask_acc)] = o[big(mask_acc)] * 0.4 + np.array([255, 0, 0]) * 0.6
o[big(mask_rej)] = o[big(mask_rej)] * 0.5 + np.array([128, 128, 128]) * 0.5
Image.fromarray(o.astype(np.uint8)).save(outp)
