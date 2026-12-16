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

u8 = np.asarray(Image.open('/tmp/claude-0/s/285910156668/scratchpad/refimg/src/ref3.webp').convert('RGB'))
_, lin = decode_srgb(u8); lab = oklab(lin)
L = lab[..., 0]
def hist(box, edges=(0, .3, .4, .5, .6, .7, .8, .9, 1.01)):
    x0, y0, x1, y1 = box
    v = L[y0:y1, x0:x1].ravel()
    h, _ = np.histogram(v, bins=edges)
    return [round(float(x), 3) for x in h / len(v)]
C_ = _rf12('check-colour/scripts/r3chk.py:C')
print('A1 far L hist', hist(C_['A1_far']))
print('A1 near L hist', hist(C_['A1_near']))
print('P8 shade L hist', hist(C_['P8_shade']))
print('P8 lit L hist', hist(C_['P8_lit']))
# P8 shade split: dark (<0.4) vs leaves
x0, y0, x1, y1 = C_['P8_shade']
sub = lab[y0:y1, x0:x1].reshape(-1, 3)
for nm, s in (('dark<0.40', sub[:, 0] < 0.40), ('leaf>=0.40', sub[:, 0] >= 0.40)):
    print('P8 shade', nm, 'share', round(float(s.mean()), 3), 'L', round(float(sub[s, 0].mean()), 3))
# P7 shade without trunk columns: column-wise L means to locate the trunk
print('P7S column L (x step 10):', [(x, round(float(L[C_['P7_rows'][0]:C_['P7_rows'][1], x:x + 10].mean()), 3)) for x in range(*C_['P7_cols'])])
lit = box_mean(lab, lin, C_['P7_lit'])
for b in C_['P7_shade_boxes']:
    print('P7', b, pair(lit, box_mean(lab, lin, b)))
# A1 with a dark-trunk-only selection in far box
x0, y0, x1, y1 = C_['A1_far']
sub = lab[y0:y1, x0:x1].reshape(-1, 3)
print('A1 far L percentiles', [round(float(v), 3) for v in np.percentile(sub[:, 0], [5, 25, 50, 75, 95])])
