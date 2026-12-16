# Clip 5: knob centroid (white blob min(RGB)>=225, area>=20, in the box KNOB_BOX, [removed]) and stair-region change
# per frame excluding a 16-px disk around the knob in both frames; static floor from f2-f8 for comparison.
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np

_SECTION = "art-video/video-store-clips/check-scripts/knob.py"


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
A=ck.rgb(5).astype(int); Y=ck.luma(5).astype(float)
x0,y0,x1,y1=_coords("STAIR_BOX")
kx0,ky0,kx1,ky1=_coords("KNOB_BOX")
H,W=Y.shape[1:]; yy,xx=np.mgrid[0:H,0:W]
def knob(f):
    m=np.zeros((H,W),bool); sub=A[f,ky0:ky1,kx0:kx1].min(2)>=225; m[ky0:ky1,kx0:kx1]=sub
    if m.sum()<20: return None
    ys,xs=np.nonzero(m); return xs.mean(),ys.mean(),m.sum()
prev=None
for f in range(1,40):
    k=knob(f); kp=knob(f-1)
    mask=np.zeros((H,W),bool); mask[y0:y1,x0:x1]=True
    for kk in (k,kp):
        if kk: mask&=~((xx-kk[0])**2+(yy-kk[1])**2<=16**2)
    step=np.abs(Y[f]-Y[f-1])[mask].mean()
    s=f"f{f:3d} "+(f"knob=({k[0]:6.1f},{k[1]:6.1f}) area={k[2]:3d}" if k else "knob=none                    ")
    if k and prev: s+=f" v={np.hypot(k[0]-prev[0],k[1]-prev[1]):5.1f}px/f"
    else: s+="              "
    s+=f"  stair_step={step:5.2f}"
    print(s); prev=k
