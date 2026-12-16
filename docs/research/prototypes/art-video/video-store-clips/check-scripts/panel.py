# Clip 5 flower picker: mask of panel green (G>R+8, G>B+50, G>140) in the box BOX ([removed]); bbox (5th-95th pct) and area.
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np

_SECTION = "art-video/video-store-clips/check-scripts/panel.py"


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
x0,y0,x1,y1=_coords("BOX")
A=ck.rgb(5).astype(int)
for rng in ((80,92),(114,124)):
    for f in range(*rng):
        a=A[f,y0:y1,x0:x1]; R,G,B=a[...,0],a[...,1],a[...,2]
        m=(G>R+8)&(G>B+50)&(G>140)
        if m.sum()<30: print(f"f{f:3d} area={m.sum():5d}"); continue
        ys,xs=np.nonzero(m)
        x5,x95=np.percentile(xs,[2,98]); y5,y95=np.percentile(ys,[2,98])
        print(f"f{f:3d} area={m.sum():5d} width(2-98%)={x95-x5:6.1f} height={y95-y5:5.1f} x={x0+x5:.0f}-{x0+x95:.0f} y={y0+y5:.0f}-{y0+y95:.0f}")
    print()
