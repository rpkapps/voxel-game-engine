#!/usr/bin/env python3
"""cf_siltest.py (check-form): black-box tests of the form study's silhouette.py (run unchanged via
its CLI with --mask) on synthetic shapes with known answers, and a scale-freeness test.
Masks are rendered with 8x8 supersampling and thresholded at 0.5 coverage (like the prototype's
majority AOV mask). usage: cf_siltest.py SILHOUETTE_PY OUTDIR"""
import json, math, subprocess, sys, os
import numpy as np
from PIL import Image
SIL, OUT = sys.argv[1], sys.argv[2]
RADII = "0.015625,0.03125,0.0625"


def render(fn, w, h, ss=8):
    """fn(x, y) -> bool on pixel coordinates (pixel centres at i+0.5); returns coverage >= 0.5."""
    acc = np.zeros((h, w))
    for sy in range(ss):
        for sx in range(ss):
            yy, xx = np.mgrid[0:h, 0:w].astype(float)
            acc += fn(xx + (sx + 0.5) / ss, yy + (sy + 0.5) / ss)
    return acc / (ss * ss) >= 0.5


def run(name, mask, D, radii=RADII):
    m = os.path.join(OUT, name + "_mask.png"); im = os.path.join(OUT, name + "_img.png")
    Image.fromarray(np.where(mask, 255, 0).astype(np.uint8)).save(m)
    Image.fromarray(np.zeros(mask.shape + (3,), np.uint8)).save(im)
    js = os.path.join(OUT, name + ".json")
    subprocess.run(["python3", "-I", SIL, im, "--mask", m, "--ref-length", str(D), "--radii", radii,
                    "--json", js, "--overlay", os.path.join(OUT, name + "_ov.png")], check=True, capture_output=True)
    r = json.load(open(js))
    return [row["E_oc"] for row in r["radii"]], [row["E_open"] for row in r["radii"]], [row["E_close"] for row in r["radii"]], [row["px"] for row in r["radii"]], r["box"]["dimension"]


res = {}
# 1. disc
D = 300
e, *_ = run("disc", render(lambda x, y: (x - 300) ** 2 + (y - 300) ** 2 <= 150 ** 2, 600, 600), D)
res["disc_D300"] = {"E_oc": e, "expected": [0, 0, 0]}
# 2. square (axis aligned), side s = D = 300: opening rounds 4 convex corners: L_open = 4s - (8 - 2 pi) r
s = 300
e, eo, ec, px, _ = run("square", render(lambda x, y: (abs(x - 300) <= s / 2) & (abs(y - 300) <= s / 2), 600, 600), s)
exp = [(8 - 2 * math.pi) * r / (4 * s - (8 - 2 * math.pi) * r) for r in px]
res["square_s300"] = {"E_oc": e, "expected_E_oc": [round(x, 4) for x in exp], "E_close": ec}
# 3. comb edge: teeth width w, height h, period 2w -> E = h / w once 2r > w
for (w, hh) in ((6, 12), (10, 5)):
    def comb(x, y, w=w, hh=hh):
        tooth = (np.floor(x / w) % 2 == 0)
        return (y >= 400) | (tooth & (y >= 400 - hh))
    e, eo, ec, px, _ = run(f"comb_w{w}_h{hh}", render(comb, 1400, 800), 256, "0.0078125,0.015625,0.03125,0.0625")
    res[f"comb_w{w}_h{hh}"] = {"radii_px": px, "E_oc": e, "E_open": eo, "E_close": ec,
                               "expected_when_2r_gt_w": hh / w}
# 4. two-scale sine: y = 400 + A1 sin(2 pi x / L1) + A2 sin(2 pi x / L2)
A1, L1, A2, L2 = 20.0, 350.0, 3.0, 20.0
def arc(f, a, b, n=400001):
    t = np.linspace(a, b, n); y = f(t); return np.sum(np.hypot(np.diff(t), np.diff(y)))
full = arc(lambda t: A1 * np.sin(2 * np.pi * t / L1) + A2 * np.sin(2 * np.pi * t / L2), 0, L1)
big = arc(lambda t: A1 * np.sin(2 * np.pi * t / L1), 0, L1)
e, *_ , px, _ = run("twoscale", render(lambda x, y: y >= 400 + A1 * np.sin(2 * np.pi * x / L1) + A2 * np.sin(2 * np.pi * x / L2), 1400, 800), 512,
                    "0.0039,0.0195,0.0390")
res["twoscale"] = {"radii_px": px, "E_oc": e, "expected_mid_r": round(full / big - 1, 4),
                   "note": "small sine curvature radius L2^2/(4 pi^2 A2) = %.1f px; large %.1f px" % (L2 ** 2 / (4 * math.pi ** 2 * A2), L1 ** 2 / (4 * math.pi ** 2 * A1))}
# 5. scale-freeness: a lumpy 'cloud' at D = 100, 200, 400 px (radii as fractions of D)
def cloud(Dp):
    R0 = Dp / 2; c = Dp
    def f(x, y):
        th = np.arctan2(y - c, x - c); rr = np.hypot(x - c, y - c)
        return rr <= R0 * (1 + 0.06 * np.sin(7 * th) + 0.03 * np.sin(23 * th + 1) + 0.015 * np.sin(61 * th + 2))
    return render(f, 2 * Dp, 2 * Dp)
sf = {}
for Dp in (100, 200, 400):
    e, *_ , px, dim = run(f"cloud_D{Dp}", cloud(Dp), Dp)
    sf[Dp] = {"radii_px": px, "E_oc": e, "box_dim": dim}
res["scale_free_cloud"] = sf
# 6. same cloud blurred by a 1 px Gaussian before thresholding? (input blur) -- not here; see report
json.dump(res, open(os.path.join(OUT, "siltest.json"), "w"), indent=1)
print(json.dumps(res, indent=1))
