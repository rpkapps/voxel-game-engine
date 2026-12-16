import sys, numpy as np
from PIL import Image
sys.path.insert(0, '/tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour/scripts')
from indep_stats import decode_srgb, oklab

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
_, lin = decode_srgb(u8); L = oklab(lin)[..., 0]
C_ = _rf12('check-colour/scripts/p1vert.py:C')
for x0 in C_['x0s']:
    print('x', x0, x0 + 14, [(y, round(float(np.median(L[y:y + 20, x0:x0 + 14])), 3)) for y in range(*C_['rows'])])
