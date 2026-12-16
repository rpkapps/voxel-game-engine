"""tile_joints.py IMG OUT_JSON OVERLAY: tile widths along courses of ref1's main roof (R-OI).
For each course band (between consecutive course edges found by roof_tiles.py in two course
windows [removed], averaged), the horizontal luma profile over the band's middle third (x [removed]), minus
its 11-px moving average; minima deeper than -3 luma levels and >= 10 px apart are side joints.
Reports joint spacing (tile pitch along the course), its CV, and the stagger between courses."""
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
rt = json.load(open("roof_tiles.json"))
def movavg(v, k):
    p = np.pad(v, k // 2, mode="edge"); c = np.cumsum(np.insert(p, 0, 0)); return (c[k:] - c[:-k]) / k
T = _rf12('form/scripts/tile_joints.py:T')
# course edges: use two course windows (both have 12-13 edges); pair by order where consistent
e = {c["x"]: c["edges_y"] for c in rt["courses"]}
edges = sorted(set(e[T['edge_columns'][0]]) | set(e[T['edge_columns'][1]]))
# merge edges within 6 px
m = []
for y in edges:
    if m and y - m[-1][-1] <= 6: m[-1].append(y)
    else: m.append([y])
edges = [int(round(np.mean(g))) for g in m]
cx0, cy0, cx1, cy1 = T['overlay_crop']
ov = Image.fromarray(A.astype(np.uint8)).crop((cx0, cy0, cx1, cy1)).resize(((cx1 - cx0) * 2, (cy1 - cy0) * 2), Image.NEAREST)
d = ImageDraw.Draw(ov)
rows = []
allsp = []
for a, b in zip(edges[:-1], edges[1:]):
    if b - a < 10 or b - a > 30: continue
    t = (b - a) / 3
    ya, yb = int(round(a + t)), int(round(b - t))
    prof = Y[ya:yb + 1, T['x_band'][0]:T['x_band'][1]].mean(0)
    hp = prof - movavg(prof, 11)
    mins = []
    for i in range(3, len(hp) - 3):
        if hp[i] < -3 and hp[i] == hp[i - 3:i + 4].min():
            if not mins or i - mins[-1] >= 10: mins.append(i)
    xs = [T['x_band'][0] + i for i in mins]
    sp = np.diff(xs)
    allsp += sp.tolist()
    rows.append({"band_y": [ya, yb], "joints_x": xs, "spacing": sp.tolist(),
                 "median": float(np.median(sp)) if len(sp) else None})
    for x in xs:
        d.line([((x - cx0) * 2, (ya - cy0) * 2), ((x - cx0) * 2, (yb - cy0) * 2 + 1)], fill=(255, 0, 0), width=2)
ov.save(outp)
allsp = np.array(allsp)
res = {"edges_y": edges, "rows": rows, "spacing_all": {"n": int(len(allsp)), "median": float(np.median(allsp)),
       "p10": float(np.percentile(allsp, 10)), "p25": float(np.percentile(allsp, 25)), "p75": float(np.percentile(allsp, 75)),
       "p90": float(np.percentile(allsp, 90)), "mean": float(allsp.mean()), "cv": float(allsp.std() / allsp.mean())}}
json.dump(res, open(outj, "w"), indent=1)
print(json.dumps(res["spacing_all"]), res["edges_y"])
for r in rows: print(r["band_y"], r["median"], r["spacing"])
