"""Clip 1: mean RGB of two wall patches (inside the palette arc, not covered by swatches) per
frame, and per-frame change magnitude. Usage: python3 -I wallcol.py"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib

_SECTION = "art-video/video-store-clips/scripts/wallcol.py"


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
fr = xlib.load(1)
P = {k: tuple(v) for k, v in _coords("P").items()}  # x0,x1,y0,y1
prev = None
for i in range(0, 50):
    s = "f%2d" % i
    cur = []
    for k, (x0, x1, y0, y1) in P.items():
        m = fr[i][y0:y1, x0:x1].reshape(-1, 3).mean(axis=0)
        cur.append(m)
        s += "  %s rgb=(%5.1f %5.1f %5.1f)" % (k, *m)
    cur = np.concatenate(cur)
    if prev is not None:
        s += "  d=%5.1f" % np.abs(cur - prev).mean()
    prev = cur
    print(s)
