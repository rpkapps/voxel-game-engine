"""Clip 4: dragged window. White selection outline (min(RGB)>185, chroma<60) and dark window pixels
(luma < 70) in the box BOX ([removed]). Prints count, centroid, bbox per frame.
Usage: python3 -I window4.py F0 F1"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib

_SECTION = "art-video/video-store-clips/scripts/window4.py"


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
f0, f1 = int(sys.argv[1]), int(sys.argv[2])
fr = xlib.load(4)
X0, X1, Y0, Y1 = _coords("BOX")
for i in range(f0, f1 + 1):
    r = fr[i][Y0:Y1, X0:X1]
    wm = (r.min(axis=2) > 185) & (r.max(axis=2) - r.min(axis=2) < 60)
    lum = r @ np.array([0.299, 0.587, 0.114])
    dm = lum < 70
    s = "f%3d" % i
    for nm, m in (("white", wm), ("dark", dm)):
        ys, xs = np.nonzero(m)
        if len(xs) > 5:
            s += " | %s n=%4d cx=%5.1f cy=%5.1f x%3d-%3d y%3d-%3d" % (nm, len(xs), xs.mean() + X0, ys.mean() + Y0, xs.min() + X0, xs.max() + X0, ys.min() + Y0, ys.max() + Y0)
        else:
            s += " | %s n=%4d%s" % (nm, len(xs), " " * 38)
    print(s)
