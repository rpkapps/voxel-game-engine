import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np

_SECTION = "art-video/video-store-clips/check-scripts/heartbb.py"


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
A=ck.rgb(2).astype(int)[:,y0:y1,x0:x1]
for f in (27,28,29,30,31,61,62,63,64):
    R,G,B=A[f,...,0],A[f,...,1],A[f,...,2]
    m=(R-B>40)&(R>150)&(R-G>40); ys,xs=np.nonzero(m)
    print(f"f{f}: x {x0+xs.min()}-{x0+xs.max()} y {y0+ys.min()}-{y0+ys.max()}  meanRGB={A[f][m].mean(0).round()}")
