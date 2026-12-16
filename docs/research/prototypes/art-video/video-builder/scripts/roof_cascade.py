"""Featured n795..830: roof-tile cascade timing. Roof mask = pixels dark at n830 (luma < 95) that changed
by > 40 luma since n798. Per-pixel onset = first frame from which |luma - final| < 25 for all later frames;
reported per 15-px row band (median, p10, p90). Also reports the wall-fill onset: pixels in WALL_BOX
([removed]) changing by > 30 luma from n795.
"""
import sys
import numpy as np
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/scripts")
import vidlib

_SECTION = "art-video/video-builder/scripts/roof_cascade.py"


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

N0, N1 = 795, 830
X0, Y0, W, H = _coords("CROP")
WX0, WY0, WX1, WY1 = _coords("WALL_BOX")
a = vidlib.decode("featured", N0, N1, crop=(W, H, X0, Y0)).astype(np.int32)
luma = (2126 * a[..., 0] + 7152 * a[..., 1] + 722 * a[..., 2]) // 10000
# Roof mask from data: dark at n830 (luma < 95) and changed by > 40 since n798 (before any building).
fin_l = luma[-1]
mask = (fin_l < 95) & (np.abs(fin_l - luma[3]) > 40)
# per-pixel onset: first frame from which |luma - final| < 25 holds for all later frames
close = np.abs(luma - fin_l[None]) < 25
stay = np.flip(np.cumprod(np.flip(close, axis=0), axis=0), axis=0).astype(bool)
onset = np.argmax(stay, axis=0) + N0
ys_m, xs_m = np.nonzero(mask)
print("roof mask pixels:", mask.sum(), "y range", ys_m.min() + Y0, ys_m.max() + Y0, "x range", xs_m.min() + X0, xs_m.max() + X0)
print("band_y  pixels  median_onset  p10  p90")
onsets = []
for y0 in range(0, H, 15):
    sel = mask[y0:y0 + 15]
    if sel.sum() < 150:
        continue
    o = onset[y0:y0 + 15][sel]
    onsets.append((Y0 + y0, float(np.median(o))))
    print("%4d    %5d   n%.0f   n%.0f  n%.0f" % (Y0 + y0, sel.sum(), np.median(o), np.percentile(o, 10), np.percentile(o, 90)))
allo = onset[mask]
print("roof onset over all mask pixels: p5 n%.0f, p50 n%.0f, p95 n%.0f" % tuple(np.percentile(allo, [5, 50, 95])))
wall = np.abs(luma[:, WY0 - Y0:WY1 - Y0, WX0 - X0:WX1 - X0] - luma[0, WY0 - Y0:WY1 - Y0, WX0 - X0:WX1 - X0]) > 30
wf = wall.mean(axis=(1, 2))
print("wall-change fraction per frame:", " ".join("n%d:%.2f" % (N0 + i, v) for i, v in enumerate(wf[:15])))
ys = np.array([o[0] for o in onsets]); ns = np.array([o[1] for o in onsets])
if len(ys) > 2:
    c = np.polyfit(ys, ns, 1)
    print("linear fit onset_frame = %.4f * y + %.1f  (frames per 100 px: %.2f; negative = bottom first)" % (c[0], c[1], 100 * c[0]))
