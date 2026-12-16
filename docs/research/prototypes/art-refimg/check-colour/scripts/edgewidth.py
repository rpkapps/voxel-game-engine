"""Independent check of two accepted hand-picked defocus edges: perpendicular OKLab-L profile (rows aligned to a
fitted edge line), 10-90 % width, converted to a uniform-disc radius by a numeric ESF lookup (no Gaussian floor,
as T6's floor-0 fits)."""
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


def disc_w1090(R):
    x = np.linspace(-3 * R - 5, 3 * R + 5, 20001)
    lsf = np.sqrt(np.clip(R * R - x * x, 0, None))
    esf = np.cumsum(lsf); esf /= esf[-1]
    return np.interp(0.9, esf, x) - np.interp(0.1, esf, x)
Rs = np.linspace(0.5, 30, 600); Ws = np.array([disc_w1090(r) for r in Rs])

def edge(rid, y0, y1, xc, half):
    u8 = np.asarray(Image.open(f'/tmp/claude-0/s/285910156668/scratchpad/refimg/src/{rid}.webp').convert('RGB'))
    _, lin = decode_srgb(u8); L = oklab(lin)[..., 0]
    ys = np.arange(y0, y1)
    # per-row edge location: max |gradient| of a lightly smoothed profile near xc
    locs = []
    for y in ys:
        p = L[y, xc - half:xc + half + 1]
        k = np.ones(5) / 5
        ps = np.convolve(p, k, mode='same')
        g = np.abs(np.gradient(ps)); g[:4] = 0; g[-4:] = 0
        locs.append(xc - half + int(np.argmax(g)))
    a, b = np.polyfit(ys, locs, 1)
    xs = np.arange(-half + 3, half - 3, 0.25)
    prof = np.mean([np.interp(a * y + b + xs, np.arange(L.shape[1]), L[y]) for y in ys], axis=0)
    lo, hi = np.median(prof[:int(len(prof) * 0.12)]), np.median(prof[-int(len(prof) * 0.12):])
    pn = (prof - lo) / (hi - lo)
    if pn[0] > pn[-1]: pn = 1 - pn; xs2 = xs
    # monotone envelope crossings
    i10 = np.argmax(pn >= 0.1); i90 = np.argmax(pn >= 0.9)
    w = xs[i90] - xs[i10]
    R = float(np.interp(w, Ws, Rs))
    return dict(rid=rid, rows=[y0, y1], line=(round(a, 3), round(b, 1)), w10_90=round(float(w), 2), R_disc=round(R, 2), R_over_H=round(R / L.shape[0], 5))
print('disc check: R=10 -> w', round(disc_w1090(10), 3))
for args in _rf12('check-colour/scripts/edgewidth.py:EDGES'):  # (rid, y0, y1, xc, half)
    print(edge(*args))
