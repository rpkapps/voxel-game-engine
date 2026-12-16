"""Featured tree placement (n2326..2440): canopy edges on fixed row bands, changed-mask method.

Region CROP ([removed]; source px). Reference = n2326 (before placement). Changed = |L - L_ref| > TH.
Noise floor: the same mask count for n2300..2325 against the reference (background wind, no tree yet).
For row bands (source y ranges), left/right edge = outermost column whose changed fraction over the band's
rows is >= 0.5. Top = first row with >= 40 changed px. Prints per frame.
"""
import sys
import numpy as np
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/scripts")
import vidlib

_SECTION = "art-video/video-builder/scripts/tree_edges.py"


def _coords(key):
    """Ruling R-F12: frame coordinates are kept outside the repository, in the JSON file named by
    $ART_VIDEO_COORDS, one section per script (see the READMEs of art-video and art-stats)."""
    import json
    import os
    path = os.environ.get("ART_VIDEO_COORDS")
    if not path:
        sys.exit("ruling R-F12: ART_VIDEO_COORDS is not set; %s needs %s from it" % (_SECTION, key))
    with open(path) as fh:
        sec = json.load(fh).get(_SECTION, {})
    if key not in sec:
        sys.exit("ruling R-F12: %s has no %s in section %s" % (path, key, _SECTION))
    return sec[key]

TH = 45
X0, Y0, W, H = _coords("CROP")
g = vidlib.decode("featured", 2300, 2440, crop=(W, H, X0, Y0), gray=True).astype(np.int32)
ref = g[26]
noise = [(np.abs(g[i] - ref) > TH).sum() for i in range(0, 26)]
print("noise floor (changed px, n2300..2325): max %d, median %d" % (max(noise), int(np.median(noise))))
bands = [tuple(b) for b in _coords("BANDS")]
print("n     top  " + "  ".join("band%d-%d L/R/width" % b for b in bands) + "  area")
res = []
for i in range(27, g.shape[0]):
    n = 2300 + i
    m = np.abs(g[i] - ref) > TH
    rr = np.nonzero(m.sum(axis=1) >= 40)[0]
    top = int(rr.min()) + Y0 if rr.size else -1
    out = []
    for y0, y1 in bands:
        f = m[y0 - Y0:y1 - Y0].mean(axis=0)
        cc = np.nonzero(f >= 0.5)[0]
        if cc.size:
            out.append((int(cc.min()) + X0, int(cc.max()) + X0, int(cc.max() - cc.min())))
        else:
            out.append((-1, -1, 0))
    res.append((n, top, out, int(m.sum())))
    print("n%d %4d  " % (n, top) + "  ".join("%4d/%4d/%3d" % o for o in out) + "  %d" % m.sum())
for j, b in enumerate(bands):
    wv = np.array([r[2][j][2] for r in res], dtype=float)
    k = int(np.argmax(wv))
    settled = float(np.median(wv[-30:]))
    print("band %s: width peak %.0f at n%d; settled (median of n2411..2440) %.0f; peak/settled %.3f" % (
        b, wv[k], res[k][0], settled, wv[k] / settled))
tv = np.array([r[1] for r in res if r[1] > 0], dtype=float)
nv = [r[0] for r in res if r[1] > 0]
k = int(np.argmin(tv))
print("top: highest (min y) %d at n%d; settled (median last 30) %.0f" % (tv[k], nv[k], np.median(tv[-30:])))
