"""Gamescom terrain raise (n1540-1640): handle y vs castle roof-top y.
Handle: neutral bright pixels (max-min<16, max>215) in HANDLE_BOX ([removed]).
Roof top: first row from the top of ROOF_BOX ([removed]) whose luma < 120 (dark roof vs bright fog/sky).
usage: terrain_raise.py n0 n1
"""
import sys
import numpy as np
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/scripts")
import vidlib

_SECTION = "art-video/video-builder/scripts/terrain_raise.py"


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
n0, n1 = int(sys.argv[1]), int(sys.argv[2])
HX0, HY0, HX1, HY1 = _coords("HANDLE_BOX")
RX0, RY0, RX1, RY1 = _coords("ROOF_BOX")
a = vidlib.decode("gamescom", n0, n1).astype(np.int32)
hy, ry = [], []
for i in range(a.shape[0]):
    f = a[i]
    sub = f[HY0:HY1, HX0:HX1]
    mx, mn = sub.max(-1), sub.min(-1)
    m = (mx - mn < 16) & (mx > 215)
    ys = np.nonzero(m)[0]
    h = (ys.mean() + HY0) if len(ys) > 30 else np.nan
    L = (2126 * f[RY0:RY1, RX0:RX1, 0] + 7152 * f[RY0:RY1, RX0:RX1, 1] + 722 * f[RY0:RY1, RX0:RX1, 2]) // 10000
    rows = np.nonzero((L < 120).mean(1) > 0.5)[0]
    r = rows[0] if len(rows) else np.nan
    hy.append(h); ry.append(r)
    print("n%d handle_y=%s npx=%d roof_top_y=%s" % (n0 + i, "%.1f" % h if h == h else "nan", len(ys), r))
hy, ry = np.array(hy), np.array(ry, float)
ok = ~np.isnan(hy) & ~np.isnan(ry)
for k in range(-3, 6):
    # roof at n+k vs handle at n
    idx = np.nonzero(ok)[0]
    pairs = [(hy[j], ry[j + k]) for j in idx if 0 <= j + k < len(ry) and not np.isnan(ry[j + k])]
    if len(pairs) > 5:
        p = np.array(pairs); dh = np.diff(p[:, 0]); dr = np.diff(p[:, 1])
        c = np.corrcoef(dh, dr)[0, 1] if dh.std() > 0 and dr.std() > 0 else np.nan
        print("k=%d corr(d handle, d roof)=%.3f" % (k, c))
