# Clip 5 picker panel extent by difference from a panel-free frame: |RGB - bg| max-ch > 35 in the box BOX ([removed]);
# row/column occupancy >= 25% defines the extent. usage: panel2.py bg f0 f1
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np

_SECTION = "art-video/video-store-clips/check-scripts/panel2.py"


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
bg,f0,f1=map(int,sys.argv[1:4])
x0,y0,x1,y1=_coords("BOX")
A=ck.rgb(5).astype(int)
for f in range(f0,f1+1):
    d=np.abs(A[f,y0:y1,x0:x1]-A[bg,y0:y1,x0:x1]).max(2)>35
    cols=np.nonzero(d.mean(0)>=0.25)[0]; rows=np.nonzero(d.mean(1)>=0.25)[0]
    if len(cols)<2 or len(rows)<2: print(f"f{f:3d} changed_px={d.sum():5d} extent none"); continue
    print(f"f{f:3d} changed_px={d.sum():5d} x={x0+cols[0]}-{x0+cols[-1]} (w={cols[-1]-cols[0]+1:3d}) y={y0+rows[0]}-{y0+rows[-1]} (h={rows[-1]-rows[0]+1:3d})")
