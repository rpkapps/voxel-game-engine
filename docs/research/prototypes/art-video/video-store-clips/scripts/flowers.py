"""Clip 5: flower painting. Per frame in the box BOX ([removed]):
pink = (R-G > 62) & (B-G > -38) & (R > 150); pale = (R > 200) & (G > 150) & (B > 125) & (B-G > -35)
& not near-white UI; ring = near-white UI (min(RGB) > 215, chroma < 40) - centroid of the brush ring.
Also the UI flower panel: count of panel-green pixels (G > R+15, G > 150) in the box PANEL ([removed]).
Usage: python3 -I flowers.py"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib

_SECTION = "art-video/video-store-clips/scripts/flowers.py"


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
BY0, BY1, BX0, BX1 = _coords("BOX")
PY0, PY1, PX0, PX1 = _coords("PANEL")
fr = xlib.load(5)
prev = None
for i, im in enumerate(fr):
    r = im[BY0:BY1, BX0:BX1]
    R, G, B = r[..., 0], r[..., 1], r[..., 2]
    ui = (r.min(axis=2) > 215) & (r.max(axis=2) - r.min(axis=2) < 40)
    pink = (R - G > 62) & (B - G > -38) & (R > 150)
    pale = (R > 200) & (G > 150) & (B > 125) & (B - G > -35) & ~ui
    ys, xs = np.nonzero(ui)
    ring = "ring n=%4d" % len(xs) + (" cx=%5.1f cy=%5.1f" % (xs.mean() + BX0, ys.mean() + BY0) if len(xs) > 15 else " " * 22)
    p = im[PY0:PY1, PX0:PX1]
    panel = int(((p[..., 1] > p[..., 0] + 15) & (p[..., 1] > 150)).sum())
    print("f%3d pink=%5d pale=%5d %s panel=%5d" % (i, pink.sum(), pale.sum(), ring, panel))
