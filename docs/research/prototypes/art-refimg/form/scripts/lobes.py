"""lobes.py OUT_JSON OVERLAY_DIR: canopy lobes (clumps) annotated by eye as circles (R-OI, [OBS]).
Each lobe: image, centre (x, y), radius r (px), tree id. Draws the circles on each image (overlays
for checking by eye) and writes per-tree lobe counts and diameter ratios. Lobe = a rounded
sub-mass of the canopy bounded by a shadow crease or a silhouette notch."""
import sys, json, math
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

# lobes: image, tree id, centre x, centre y, radius r (px); canopy: whole-canopy extents by eye
# (x0, y0, x1, y1) where the whole canopy is visible
L = _rf12('form/scripts/lobes.py:LOBES')
canopy = {k: (i, tuple(b)) for k, (i, b) in _rf12('form/scripts/lobes.py:CANOPY').items()}
json.dump({"lobes": L, "canopy_boxes": canopy}, open(sys.argv[1], "w"), indent=1)
for im in ("ref1", "ref3", "ref4"):
    I = Image.open(f"png/{im}.png").convert("RGB"); d = ImageDraw.Draw(I)
    for k, (i, t, x, y, r) in L.items():
        if i != im: continue
        d.ellipse([x - r, y - r, x + r, y + r], outline=(255, 0, 0), width=3)
        d.text((x - 20, y), k, fill=(255, 255, 0))
    for k, (i, b) in canopy.items():
        if i == im: d.rectangle(b, outline=(0, 255, 255), width=2)
    I.resize((I.width // 2, I.height // 2)).save(f"{sys.argv[2]}/lobes_{im}.png")
