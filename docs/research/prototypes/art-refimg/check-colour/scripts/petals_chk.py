import sys, math, numpy as np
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
_, lin = decode_srgb(u8); lab = oklab(lin)
Y = lin @ np.array([0.2126, 0.7152, 0.0722])
def run(box, hlo=330):
    x0, y0, x1, y1 = box
    p = lab[y0:y1, x0:x1].reshape(-1, 3); yy = Y[y0:y1, x0:x1].ravel()
    C = np.hypot(p[:, 1], p[:, 2]); h = np.degrees(np.arctan2(p[:, 2], p[:, 1])) % 360
    pet = (C >= 0.04) & ((h >= hlo) | (h < 50))
    r = {}
    for nm, s in (('lit', pet & (p[:, 0] >= 0.62)), ('shade', pet & (p[:, 0] <= 0.52))):
        a, b = p[s, 1].mean(), p[s, 2].mean()
        r[nm] = (int(s.sum()), round(math.degrees(math.atan2(b, a)) % 360, 1), round(float(yy[s].mean()), 4), round(float(b), 4))
    dh = (r['shade'][1] - r['lit'][1] + 180) % 360 - 180
    print(box, 'hue>=', hlo, r, 'dhue', round(dh, 1), 'Yratio', round(r['shade'][2] / r['lit'][2], 3), 'db', round(r['shade'][3] - r['lit'][3], 4))
for box, hlo in _rf12('check-colour/scripts/petals_chk.py:RUNS'):
    run(tuple(box), hlo)
