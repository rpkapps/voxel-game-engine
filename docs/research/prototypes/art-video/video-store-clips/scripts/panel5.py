"""Clip 5: flower-picker UI panel area. Panel-green pixels (G > R+8, G > 130, G - B > 35) in the box
BOX ([removed]) per frame, with bbox. Usage: python3 -I panel5.py F0 F1"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib

_SECTION = "art-video/video-store-clips/scripts/panel5.py"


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
Y0, Y1, X0, X1 = _coords("BOX")
fr = xlib.load(5)
for i in range(f0, f1 + 1):
    r = fr[i][Y0:Y1, X0:X1]
    R, G, B = r[..., 0], r[..., 1], r[..., 2]
    m = (G > R + 8) & (G > 130) & (G - B > 35)
    ys, xs = np.nonzero(m)
    s = "f%3d green=%5d" % (i, m.sum())
    if len(xs) > 20:
        s += " x%3d-%3d y%3d-%3d" % (xs.min() + X0, xs.max() + X0, ys.min() + Y0, ys.max() + Y0)
    print(s)
