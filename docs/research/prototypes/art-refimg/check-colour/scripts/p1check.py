import sys, math, numpy as np
from PIL import Image
sys.path.insert(0, '/tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour/scripts')
from indep_stats import decode_srgb, oklab, box_mean, pair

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

u8 = np.asarray(Image.open('/tmp/claude-0/s/285910156668/scratchpad/refimg/src/ref1.webp').convert('RGB'))
_, lin = decode_srgb(u8); lab = oklab(lin)
L = lab[..., 0]; C = np.hypot(lab[..., 1], lab[..., 2]); h = np.degrees(np.arctan2(lab[..., 2], lab[..., 1])) % 360
C_ = _rf12('check-colour/scripts/p1check.py:C')
print('row-wise mean L, C, hue of P1 shade box (columns [removed]):')
for y in range(*C_['shade_rows']):
    sl = (slice(y, y + 5), slice(*C_['shade_x']))
    a, b = lab[sl][..., 1].mean(), lab[sl][..., 2].mean()
    print(y, round(float(L[sl].mean()), 3), round(math.hypot(a, b), 4), round(math.degrees(math.atan2(b, a)) % 360, 1))
lit = box_mean(lab, lin, C_['lit_box'])
for box in C_['shade_boxes']:
    print(box, pair(lit, box_mean(lab, lin, box)))
for y0_, y1_ in C_['profile_rows']:
    print('L profile across the tower in a row band [removed] (x step 10):')
    print([(x, round(float(L[y0_:y1_, x:x + 10].mean()), 3)) for x in range(*C_['tower_x'])])
