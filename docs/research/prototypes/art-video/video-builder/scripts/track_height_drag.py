"""Featured n425..530: height handle (white double arrow) vs wall top under it.

Handle: near-neutral bright pixels (max-min < 16, max > 200) in CROP ([removed]).
Wall top: in columns handle_x +- 30 (handle pixels masked), topmost row where >= 50 % of the band's
columns are brick-like (luma > 140 and r - b > 45), searched from the crop's top row downwards.
"""
import sys
import numpy as np
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/scripts")
import vidlib

_SECTION = "art-video/video-builder/scripts/track_height_drag.py"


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

CW, CH, X0, Y0 = _coords("CROP")
a = vidlib.decode("featured", 425, 530, crop=(CW, CH, X0, Y0)).astype(np.int32)
r, g, b = a[..., 0], a[..., 1], a[..., 2]
mx = np.maximum(np.maximum(r, g), b)
mn = np.minimum(np.minimum(r, g), b)
handle = ((mx - mn) < 16) & (mx > 200)
luma = (2126 * r + 7152 * g + 722 * b) // 10000
brick = (luma > 140) & (r - b > 45)
out = []
for i in range(a.shape[0]):
    n = 425 + i
    h = handle[i]
    if h.sum() < 30:
        print("n=%d handle not found (%d px)" % (n, h.sum()))
        out.append((n, -1, -1, -1))
        continue
    ys, xs = np.nonzero(h)
    hx, hy = int(np.median(xs)), int(np.median(ys))
    band = brick[i, :, max(0, hx - 30):hx + 30] & ~h[:, max(0, hx - 30):hx + 30]
    frac = band.mean(axis=1)
    rows = np.nonzero(frac >= 0.5)[0]
    top = int(rows.min()) if rows.size else -1
    out.append((n, hx + X0, hy + Y0, top + Y0 if top >= 0 else -1))
    print("n=%d handle=(%d,%d) px=%d wall_top_y=%d" % (n, hx + X0, hy + Y0, h.sum(), top + Y0 if top >= 0 else -1))
o = np.array(out)
np.save("/tmp/claude-0/s/285910156668/scratchpad/features/data/f_heightdrag.npy", o)
ok = o[(o[:, 2] > 0) & (o[:, 3] > 0)]
for k in range(0, 5):
    m = {int(n): hy for n, hx, hy, t in ok}
    errs = [t - m[int(n) - k] for n, hx, hy, t in ok if int(n) - k in m]
    print("lag k=%d: mean(wall_top - handle_y(n-k)) = %.1f, sd = %.1f, N=%d" % (k, np.mean(errs), np.std(errs), len(errs)))
