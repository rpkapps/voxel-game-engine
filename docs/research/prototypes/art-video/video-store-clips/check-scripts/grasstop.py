# Clip 3 plateau top: first row (rows ROWS, [removed]) where the 3-column mean has G>=145 and G-B>=20 for 2 consecutive rows.
# usage: grasstop.py f0 f1 "x,x,..."
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np

_SECTION = "art-video/video-store-clips/check-scripts/grasstop.py"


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
f0,f1=int(sys.argv[1]),int(sys.argv[2]); xs=list(map(int,sys.argv[3].split(",")))
r0,r1=_coords("ROWS")
A=ck.rgb(3).astype(float)
print("frame "+" ".join(f"x{x:<4d}" for x in xs))
for f in range(f0,f1+1):
    out=[]
    for x in xs:
        col=A[f,r0:r1,x-1:x+2].mean(1); g=(col[:,1]>=145)&(col[:,1]-col[:,2]>=20)
        ok=np.nonzero(g[:-1]&g[1:])[0]; out.append(r0+int(ok[0]) if len(ok) else -1)
    print(f"f{f:3d} "+" ".join(f"{v:5d}" for v in out))
