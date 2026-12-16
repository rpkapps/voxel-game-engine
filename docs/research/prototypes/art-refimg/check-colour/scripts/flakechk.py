import json, sys, numpy as np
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

d = json.load(open('/tmp/claude-0/s/285910156668/scratchpad/refimg/colour/out/flakes.json'))
u8 = np.asarray(Image.open('/tmp/claude-0/s/285910156668/scratchpad/refimg/src/ref4.webp').convert('RGB'))
_, lin = decode_srgb(u8); L = oklab(lin)[..., 0]
bright = []
for f in d['flakes']:
    x, y = f['cx'], f['cy']
    ring = np.concatenate([L[y - 14:y - 9, x - 14:x + 15].ravel(), L[y + 10:y + 15, x - 14:x + 15].ravel(),
                           L[y - 9:y + 10, x - 14:x - 9].ravel(), L[y - 9:y + 10, x + 10:x + 15].ravel()])
    med = float(np.median(ring))
    if med > 0.62: bright.append((x, y, round(med, 3), f['d_eq']))
print('flakes', len(d['flakes']), 'with bright surround (ring median L > 0.62):', len(bright))
for b in bright: print(b)
XS = _rf12('check-colour/scripts/flakechk.py:LEFT_STRIP_X_MAX')
left = [f for f in d['flakes'] if f['cx'] < XS]
print('cx < left-strip limit ([removed]):', len(left))
