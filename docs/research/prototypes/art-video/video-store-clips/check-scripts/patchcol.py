# Median RGB of rectangular patches per frame and frame-to-frame change |dRGB| (L2) of the patch medians.
# usage: patchcol.py clip f0 f1 "x0,y0,x1,y1;..."
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
c,f0,f1=map(int,sys.argv[1:4]); P=[tuple(map(int,p.split(","))) for p in sys.argv[4].split(";")]
A=ck.rgb(c).astype(float)
prev=None
for f in range(f0,f1+1):
    meds=[np.median(A[f,y0:y1,x0:x1].reshape(-1,3),axis=0) for x0,y0,x1,y1 in P]
    s=f"f{f:3d} "+"  ".join("(%3d,%3d,%3d)"%tuple(m) for m in meds)
    if prev is not None: s+="  d="+" ".join(f"{np.linalg.norm(m-p):5.1f}" for m,p in zip(meds,prev))
    print(s); prev=meds
