"""Featured n1474..1600: equivalent diameter of two colour swatches of the radial colour menu.

Crop CROP ([removed]). Blue swatch: b - r > 25 and b > 110 (stone and banner are warm or purple
with b - r < 25). Yellow swatch: r > 150 and b < 75 and g > 120 (the sandstone has b > 100).
Equivalent diameter = 2 * sqrt(area / pi) in source pixels. Low alpha during fades shrinks the masked
area, so the diameter is a lower bound while a swatch is translucent.
"""
import sys
import numpy as np
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/scripts")
import vidlib

_SECTION = "art-video/video-builder/scripts/swatch_size.py"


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

N0, N1 = 1474, 1600
a = vidlib.decode("featured", N0, N1, crop=tuple(_coords("CROP"))).astype(np.int32)
r, g, b = a[..., 0], a[..., 1], a[..., 2]
blue = (b - r > 25) & (b > 110)
yel = (r > 150) & (b < 75) & (g > 120)
db = 2 * np.sqrt(blue.sum(axis=(1, 2)) / np.pi)
dy = 2 * np.sqrt(yel.sum(axis=(1, 2)) / np.pi)
for i in range(a.shape[0]):
    n = N0 + i
    if n <= 1512 or n >= 1580:
        print("n%d blue_d=%.1f yellow_d=%.1f" % (n, db[i], dy[i]))
for name, d in (("blue", db), ("yellow", dy)):
    seg = d[: 1512 - N0 + 1]
    k = int(np.argmax(seg))
    settle = float(np.median(d[1500 - N0:1512 - N0 + 1]))
    print("%s: peak d=%.1f at n%d; settled d (median n1500..1512)=%.1f; overshoot = %.0f %%" % (
        name, seg[k], N0 + k, settle, 100 * (seg[k] / settle - 1)))
