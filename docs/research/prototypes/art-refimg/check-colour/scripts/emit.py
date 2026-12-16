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

u8 = np.asarray(Image.open('/tmp/claude-0/s/285910156668/scratchpad/refimg/src/ref2.webp').convert('RGB'))
_, lin = decode_srgb(u8); lab = oklab(lin)
L, a, b = lab[..., 0], lab[..., 1], lab[..., 2]
C = np.hypot(a, b); h = np.degrees(np.arctan2(b, a)) % 360
ui = _rf12('check-colour/scripts/emit.py:UI_CORNER')  # (x0, y0) of the logo corner
v = np.ones(L.shape, bool); v[ui[1]:, ui[0]:] = False
notteal = (h < 150) | (h >= 260)
for Lmin in (0.25, 0.30, 0.35):
    for Cmin in (0.02, 0.03, 0.04):
        m = v & notteal & (L >= Lmin) & (C >= Cmin)
        am, bm = a[m].mean(), b[m].mean()
        print(f'L>={Lmin} C>={Cmin}: n={m.sum()} share={m.mean()*100:.4f}% hue_of_mean={math.degrees(math.atan2(bm,am))%360:.1f} Cmed={np.median(C[m]):.4f} Lmean={L[m].mean():.3f}')
# window cores: local maxima of L in the castle box, non-teal
cb = _rf12('check-colour/scripts/emit.py:CASTLE_BOX')
box = (slice(cb[1], cb[3]), slice(cb[0], cb[2]))
m = v.copy(); m[:] = False; m[box] = True
sel = m & notteal & (L >= 0.40)
print('castle non-teal L>=0.40 n', sel.sum(), 'hue of mean', round(math.degrees(math.atan2(b[sel].mean(), a[sel].mean())) % 360, 1), 'C med', round(float(np.median(C[sel])), 4), 'rgb mean', u8[sel].mean(axis=0).round())
# whole-frame share of pixels that are 'not teal' at any chroma >= 0.03
print('nonteal chromatic share of frame', round(float((v & notteal & (C >= 0.03)).mean() * 100), 4), '%')
