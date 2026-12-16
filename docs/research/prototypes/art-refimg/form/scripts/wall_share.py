"""wall_share.py IMG OUT_JSON OVERLAY: exposed-stone area share of ref1's main plastered facade
from hand-drawn polygons (R-OI, [OBS]: polygons drawn by eye on local-contrast crops; rough).
Facade region: [removed] (between the corner quoins, eave to wall base).
Excluded (not wall, or wall not visible): the door with its surround, the string course, the
rose bushes, climbing-rose masses, UI circles and the hay fork; listed as rectangles/polygons."""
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
W, H = Image.open(img).size
P = _rf12('form/scripts/wall_share.py:POLYGONS')
facade = [tuple(p) for p in P['facade']]
stone = {k: [tuple(p) for p in v] for k, v in P['stone'].items()}
excl = {k: [tuple(p) for p in v] for k, v in P['excluded'].items()}
def raster(polys):
    im = Image.new("L", (W, H), 0); d = ImageDraw.Draw(im)
    for p in polys: d.polygon(p, fill=255)
    return np.asarray(im) > 0
F = raster([facade]); S = raster(stone.values()); E = raster(excl.values())
wall = F & ~E
st = S & wall
res = {"facade_px": int(F.sum()), "visible_wall_px": int(wall.sum()), "stone_px": int(st.sum()),
       "stone_share_of_visible_wall": round(float(st.sum() / wall.sum()), 4),
       "polygons_stone": stone, "polygons_excluded": excl}
json.dump(res, open(outj, "w"), indent=1)
print({k: v for k, v in res.items() if not k.startswith("polygons")})
A = np.asarray(Image.open(img).convert("RGB")).astype(float)
o = A.copy()
o[E & F] = o[E & F] * 0.4
o[st] = o[st] * 0.5 + np.array([255, 0, 0]) * 0.5
Image.fromarray(o.astype(np.uint8)).crop(tuple(P['overlay_crop'])).save(outp)
