# Where do pixels change between consecutive frames in a nearly static stretch? usage: clip f0 f1 thr
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
c,f0,f1,thr=map(int,sys.argv[1:5])
Y=ck.luma(c).astype(np.int16); A=ck.rgb(c).astype(np.int16)
for i in range(f0,f1):
    dy=np.abs(Y[i+1]-Y[i]); m=dy>thr
    da=np.abs(A[i+1]-A[i]).max(axis=2)
    ys,xs=np.nonzero(m)
    bb=(xs.min(),ys.min(),xs.max(),ys.max()) if len(xs) else None
    print(f"f{i}->f{i+1}: Y px>{thr}: {m.sum()}  bbox(x0,y0,x1,y1)={bb}  RGB max={da.max()}  RGB px>{thr}: {(da>thr).sum()}  identicalY={np.array_equal(Y[i],Y[i+1])}")
