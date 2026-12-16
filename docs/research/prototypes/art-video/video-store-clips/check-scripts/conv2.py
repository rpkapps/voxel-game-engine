# Convergence to a reference frame, own metric: fraction of region pixels whose max-channel |RGB - ref| <= tol
# ("done fraction"), plus luma MAD to ref. usage: conv2.py clip ref f0 f1 x0 y0 x1 y1 tol
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
c,ref,f0,f1,x0,y0,x1,y1,tol=map(int,sys.argv[1:10])
A=ck.rgb(c).astype(int)[:,y0:y1,x0:x1]; Y=ck.luma(c).astype(int)[:,y0:y1,x0:x1]
print(f"region x{x0}-{x1} y{y0}-{y1}, ref f{ref}, tol {tol}")
base=None
for f in range(f0,f1+1):
    ok=(np.abs(A[f]-A[ref]).max(2)<=tol).mean(); mad=np.abs(Y[f]-Y[ref]).mean()
    step=np.abs(Y[f]-Y[f-1]).mean() if f>0 else 0
    print(f"f{f:3d} done={ok:.3f} lumaMAD_to_ref={mad:5.2f} step={step:5.2f}")
