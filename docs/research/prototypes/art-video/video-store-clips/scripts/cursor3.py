"""Clip 3: 4-way cursor. Near-white (min(RGB)>225) pixels in the box BOX ([removed]; it leaves
out the sheep). Reports count, centroid, horizontal and vertical extent. Usage: python3 -I cursor3.py"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib

_SECTION = "art-video/video-store-clips/scripts/cursor3.py"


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
Y0, Y1, X0, X1 = _coords("BOX")
fr = xlib.load(3)
for i in range(len(fr)):
    w = fr[i][Y0:Y1, X0:X1].min(axis=2) > 225
    ys, xs = np.nonzero(w)
    if len(xs) < 5:
        print("f%3d n=%3d" % (i, len(xs))); continue
    print("f%3d n=%3d cx=%5.1f cy=%5.1f w=%2d h=%2d" % (i, len(xs), xs.mean() + X0, ys.mean() + Y0, xs.max() - xs.min() + 1, ys.max() - ys.min() + 1))
