"""roof_tiles.py IMG OUT_JSON OVERLAY_PNG: tile courses and tile pitch on ref1's main roof (R-OI).
(a) Courses: in x-windows 40 px wide centred every 50 px over an x range [removed], the vertical luma
    profile (window mean) minus its 15-px moving average; local minima deeper than -2.0 luma
    levels and >= 6 px apart are tile-edge shadows (dark lower tile edges). Counted between the
    ridge (y=[removed]) and the eave (y=[removed]).
(b) Pitch by 2D autocorrelation of high-passed luma (minus 15x15 box mean) in three bands:
    eave, mid and ridge (rows [removed]), x [removed] (left of the tower's shadow):
    the strongest ACF peak with 20 <= dx <= 70, |dy| <= 4 gives the tile pitch along the eave
    (tile width plus joint); the strongest with dx ~ 0 (|dx| <= 4), 8 <= dy <= 40 gives the course
    pitch as projected (foreshortened)."""
import sys, json
import numpy as np
from PIL import Image, ImageDraw

def _rf12(key):
    """Ruling R-F12 (2026-12-16): reference-frame coordinates were removed from the repository copy
    of this script. They load from a JSON file outside the repository named by $R_OI_COORDS."""
    import json as _json, os as _os
    path = _os.environ.get("R_OI_COORDS")
    if not path:
        raise SystemExit("R-F12: %s was removed from this copy; set R_OI_COORDS to the JSON file "
                         "outside the repository that holds it" % key)
    with open(path) as f:
        return _json.load(f)[key]

img, outj, outp = sys.argv[1:4]
A = np.asarray(Image.open(img).convert("RGB")).astype(float)
Y = A @ np.array([0.2126, 0.7152, 0.0722])

def movavg(v, k):
    p = np.pad(v, k // 2, mode="edge")
    c = np.cumsum(np.insert(p, 0, 0))
    return (c[k:] - c[:-k]) / k

res = {"courses": [], "acf": {}}
R = _rf12('form/scripts/roof_tiles.py:R')  # spacing_by_band keys are ridge, mid and eave in this copy
y0, y1 = R['y_range']
cx0, cy0, cx1, cy1 = R['overlay_crop']
ov = Image.fromarray(A.astype(np.uint8)).crop((cx0, cy0, cx1, cy1)).resize(((cx1 - cx0) * 2, (cy1 - cy0) * 2), Image.NEAREST)
d = ImageDraw.Draw(ov)
for xc in range(*R['course_x']):
    prof = Y[y0:y1, xc - 20:xc + 20].mean(1)
    hp = prof - movavg(prof, 15)
    mins = []
    for i in range(2, len(hp) - 2):
        if hp[i] < -2.0 and hp[i] == hp[i - 2:i + 3].min():
            if not mins or i - mins[-1] >= 6:
                mins.append(i)
    ys = [y0 + i for i in mins]
    sp = np.diff(ys)
    res["courses"].append({"x": xc, "edges_y": ys, "n_edges": len(ys),
                           "spacing_px": sp.tolist()})
    for yy in ys:
        X = (xc - cx0) * 2; Yy = (yy - cy0) * 2
        d.line([(X - 30, Yy), (X + 30, Yy)], fill=(255, 0, 0), width=2)
ov.save(outp)
n = [c["n_edges"] for c in res["courses"]]
res["n_edges_median"] = float(np.median(n)); res["n_edges_range"] = [min(n), max(n)]
# spacing by band (all windows pooled)
for name, (a, b) in R['spacing_bands'].items():
    s = []
    for c in res["courses"]:
        ys = c["edges_y"]
        for u, v in zip(ys[:-1], ys[1:]):
            if a <= (u + v) / 2 < b:
                s.append(v - u)
    res.setdefault("spacing_by_band", {})[name] = {"n": len(s), "median": float(np.median(s)) if s else None,
        "p25": float(np.percentile(s, 25)) if s else None, "p75": float(np.percentile(s, 75)) if s else None}
def acf2(patch):
    p = patch - patch.mean()
    F = np.fft.fft2(p, s=(patch.shape[0] * 2, patch.shape[1] * 2))
    ac = np.fft.ifft2(F * np.conj(F)).real
    ac = np.fft.fftshift(ac) / ac[0, 0]
    cy, cx = ac.shape[0] // 2, ac.shape[1] // 2
    return ac, cy, cx
def box(img, k):
    out = img.copy()
    for ax in (0, 1):
        out = np.apply_along_axis(lambda v: movavg(v, k), ax, out)
    return out
for name, (a, b) in R['acf_bands'].items():
    patch = Y[a:b, R['acf_x'][0]:R['acf_x'][1]]
    hp = patch - box(patch, 15)
    ac, cy, cx = acf2(hp)
    best = None
    for dy in range(-4, 5):
        for dx in range(20, 71):
            v = ac[cy + dy, cx + dx]
            if best is None or v > best[0]:
                best = (v, dx, dy)
    bestv = None
    for dy in range(8, 41):
        for dx in range(-4, 5):
            v = ac[cy + dy, cx + dx]
            if bestv is None or v > bestv[0]:
                bestv = (v, dx, dy)
    # stagger peak: dx in 10..40, dy in 6..30
    bests = None
    for dy in range(6, 31):
        for dx in range(10, 41):
            v = ac[cy + dy, cx + dx]
            if bests is None or v > bests[0]:
                bests = (v, dx, dy)
    res["acf"][name] = {"band_y": [a, b], "x": R['acf_x'],
                        "along_eave_peak": {"acf": round(best[0], 3), "dx": best[1], "dy": best[2]},
                        "down_slope_peak": {"acf": round(bestv[0], 3), "dx": bestv[1], "dy": bestv[2]},
                        "stagger_peak": {"acf": round(bests[0], 3), "dx": bests[1], "dy": bests[2]}}
json.dump(res, open(outj, "w"), indent=1)
print(json.dumps({k: v for k, v in res.items() if k != "courses"}, indent=1))
for c in res["courses"]:
    print(c["x"], c["n_edges"], c["edges_y"])
