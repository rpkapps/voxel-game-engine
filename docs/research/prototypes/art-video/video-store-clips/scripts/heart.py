"""Clip 2: heart icon size per frame (pink mask: R>170, R-B>50, R-G>40) and hand-cursor presence
(near-white mask min(RGB)>225 in the sheep area). Usage: python3 -I heart.py"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib

_SECTION = "art-video/video-store-clips/scripts/heart.py"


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
HEART_Y1 = _coords("HEART_Y1")
HAND_Y0 = _coords("HAND_Y0")
f = xlib.load(2)
for i, im in enumerate(f):
    R, G, B = im[..., 0], im[..., 1], im[..., 2]
    m = (R > 170) & (R - B > 50) & (R - G > 40)
    m[HEART_Y1:] = False  # heart lives in the upper part of the frame
    ys, xs = np.nonzero(m)
    w = np.minimum(np.minimum(R, G), B) > 225
    w[:HAND_Y0] = False
    wy, wx = np.nonzero(w)
    s = "f%3d t=%.2f heart_px=%4d" % (i, i / 20, m.sum())
    if m.sum() > 20:
        s += " bbox x%3d-%3d y%3d-%3d w=%2d h=%2d cx=%.1f cy=%.1f" % (xs.min(), xs.max(), ys.min(), ys.max(), xs.max() - xs.min() + 1, ys.max() - ys.min() + 1, xs.mean(), ys.mean())
    s += " | white_px=%4d" % w.sum()
    if w.sum() > 20:
        s += " cx=%.1f cy=%.1f" % (wx.mean(), wy.mean())
    print(s)
