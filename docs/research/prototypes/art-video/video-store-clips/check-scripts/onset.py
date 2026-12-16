# Onset per swatch: count of pixels within radius R of the settled centre whose RGB differs from f0 by >40 (max channel).
# usage: onset.py clip f0 f1 R "cx,cy;..."
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
c,f0,f1=map(int,sys.argv[1:4]); R=float(sys.argv[4]); cents=[tuple(map(float,p.split(","))) for p in sys.argv[5].split(";")]
A=ck.rgb(c).astype(int); H,W=A.shape[1:3]; yy,xx=np.mgrid[0:H,0:W]
print("frame "+" ".join(f"sw{k+1:<3d}" for k in range(len(cents))))
for f in range(f0,f1+1):
    d=np.abs(A[f]-A[0]).max(2)>40
    print(f"f{f:3d} "+" ".join(f"{int(d[(xx-cx)**2+(yy-cy)**2<=R*R].sum()):5d}" for cx,cy in cents))
