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

u8 = np.asarray(Image.open('/tmp/claude-0/s/285910156668/scratchpad/refimg/src/ref4.webp').convert('RGB'))
_, lin = decode_srgb(u8); lab = oklab(lin)
L = lab[..., 0]
C_ = _rf12('check-colour/scripts/p9chk.py:C')
print('P9S row means L:', [(y, round(float(L[y:y+5, C_['cols'][0]:C_['cols'][1]].mean()), 3)) for y in range(*C_['rows'])])
x0, y0, x1, y1 = C_['shade_box']
v = L[y0:y1, x0:x1].ravel()
print('P9S L pct', [round(float(q), 3) for q in np.percentile(v, [5, 25, 50, 75, 95])])
lit = box_mean(lab, lin, C_['lit_box'])
for b in C_['shade_boxes']:
    print(b, pair(lit, box_mean(lab, lin, b)))
