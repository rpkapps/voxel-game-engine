"""Clip 1: radial palette swatch outer radius per frame. Centres read from a 6x gridded crop of
frame 12 (sheets/c1_f12_grid.png). Outer radius = median over rays in a +-45 deg sector pointing
away from the fitted arc centre of the farthest 'rim-white' pixel (min(RGB)>185, max-min<60) with
r <= RMAX. Usage: python3 -I swatch.py F0 F1"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib

_SECTION = "art-video/video-store-clips/scripts/swatch.py"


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
C = np.array(_coords("C"))
# algebraic circle fit x^2+y^2+Dx+Ey+F=0
A = np.c_[C[:, 0], C[:, 1], np.ones(len(C))]
b = -(C[:, 0] ** 2 + C[:, 1] ** 2)
D, E, F = np.linalg.lstsq(A, b, rcond=None)[0]
cx, cy = -D / 2, -E / 2
R = np.sqrt(cx ** 2 + cy ** 2 - F)
print("arc centre (%.1f, %.1f) radius %.1f; per-swatch dist: %s" % (cx, cy, R, " ".join("%.1f" % np.hypot(*(p - (cx, cy))) for p in C)))
RMAX = 13.0
f0, f1 = int(sys.argv[1]), int(sys.argv[2])
fr = xlib.load(1)
print("frame  " + " ".join("sw%d " % (k + 1) for k in range(8)))
for i in range(f0, f1 + 1):
    im = fr[i]
    mn = im.min(axis=2); ch = im.max(axis=2) - mn
    rim = (mn > 185) & (ch < 60)
    out = []
    for p in C:
        ang0 = np.arctan2(p[1] - cy, p[0] - cx)
        rs = []
        for a in np.radians(np.arange(-45, 46, 7.5)):
            th = ang0 + a
            far = 0.0
            for r in np.arange(1.0, RMAX + 0.01, 0.5):
                x = int(round(p[0] + r * np.cos(th))); y = int(round(p[1] + r * np.sin(th)))
                if rim[y, x]:
                    far = r
            rs.append(far)
        out.append(float(np.median(rs)))
    print("f%3d  " % i + " ".join("%4.1f" % v for v in out))
