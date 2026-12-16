"""Clip 3: cursor (near-white, min(RGB)>225, from row ROWS[0] down) centroid/extent and the top of changed terrain
per column (topmost row in ROWS ([removed]) starting a run of 3 pixels with sum_RGB|frame - f28| > 60,
cursor pixels masked out with a 3 px dilation). Usage: python3 -I terrain.py F0 F1 COL[,COL...]"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib

_SECTION = "art-video/video-store-clips/scripts/terrain.py"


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
cols = [int(v) for v in sys.argv[3].split(",")]
Y0, Y1 = _coords("ROWS")
fr = xlib.load(3)
ref = fr[28]
print("frame cursor(n cx cy x-extent y-extent) | " + " ".join("top@%d" % c for c in cols))
for i in range(f0, f1 + 1):
    im = fr[i]
    w = im.min(axis=2) > 225
    w[:Y0] = False
    ys, xs = np.nonzero(w)
    cur = "n=%3d" % len(xs)
    if len(xs) > 5:
        cur += " cx=%5.1f cy=%5.1f w=%2d h=%2d" % (xs.mean(), ys.mean(), xs.max() - xs.min() + 1, ys.max() - ys.min() + 1)
    else:
        cur += " " * 29
    # dilate cursor mask
    wd = w.copy()
    for dy in range(-3, 4):
        for dx in range(-3, 4):
            wd |= np.roll(np.roll(w, dy, 0), dx, 1)
    d = (np.abs(im - ref).sum(axis=2) > 60) & ~wd
    tops = []
    for c in cols:
        col = d[Y0:Y1, c]
        t = -1
        for y in range(len(col) - 2):
            if col[y] and col[y + 1] and col[y + 2]:
                t = y + Y0; break
        tops.append(t)
    print("f%3d %s | " % (i, cur) + " ".join("%6d" % t for t in tops))
