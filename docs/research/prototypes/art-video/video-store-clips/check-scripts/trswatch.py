# Trailer palette: equivalent diameter (2*sqrt(area/pi)) of colour-masked swatches per 60-fps frame,
# in the crop CROP ([removed]) of the featured trailer. Own masks:
# blue: B-R>30 & B>120 ; green: G-R>15 & G-B>15 & G<150 ; dark: max(RGB)<75 ; red: R-G>45 & R-B>45 & G<120
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import numpy as np

_SECTION = "art-video/video-store-clips/check-scripts/trswatch.py"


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
A=np.memmap(sys.argv[1],dtype=np.uint8,mode="r").reshape(-1,1080,1920,3); ns=int(sys.argv[2]); f0,f1=int(sys.argv[3]),int(sys.argv[4])
cx0,cy0,cx1,cy1=_coords("CROP")
print("n      t_ms  blue_d  red_d  green_d")
for n in range(f0,f1+1):
    a=np.array(A[n-ns,cy0:cy1,cx0:cx1]).astype(int); R,G,B=a[...,0],a[...,1],a[...,2]
    blue=(B-R>30)&(B>120); red=(R-G>45)&(R-B>45)&(G<120); green=(G-R>15)&(G-B>15)&(G<150)
    d=lambda m: 2*np.sqrt(m.sum()/np.pi)
    print(f"n{n} {1000*(n-1477)/60:6.0f}  {d(blue):6.1f} {d(red):6.1f} {d(green):6.1f}")
