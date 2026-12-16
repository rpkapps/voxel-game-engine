# Heart size per frame, own method: pink mask R-B>40 & R>150 & R-G>40 in a search box; report
# pixel area, bbox width/height (largest connected blob via flood fill), centroid.
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
x0,y0,x1,y1=80,20,200,120
A=ck.rgb(2).astype(int)[:,y0:y1,x0:x1]
def blob(m):
    # largest 4-connected component, iterative flood fill
    seen=np.zeros_like(m); best=None
    H,W=m.shape
    for sy,sx in zip(*np.nonzero(m)):
        if seen[sy,sx]: continue
        st=[(sy,sx)]; seen[sy,sx]=1; pts=[]
        while st:
            y,x=st.pop(); pts.append((y,x))
            for dy,dx in ((1,0),(-1,0),(0,1),(0,-1)):
                yy,xx=y+dy,x+dx
                if 0<=yy<H and 0<=xx<W and m[yy,xx] and not seen[yy,xx]:
                    seen[yy,xx]=1; st.append((yy,xx))
        if best is None or len(pts)>len(best): best=pts
    return np.array(best) if best else None
for f in range(20,72):
    R,G,B=A[f,...,0],A[f,...,1],A[f,...,2]
    m=(R-B>40)&(R>150)&(R-G>40)
    b=blob(m)
    if b is None or len(b)<5: print(f"f{f:3d} none"); continue
    ys,xs=b[:,0],b[:,1]
    print(f"f{f:3d} area={len(b):4d} w={xs.max()-xs.min()+1:3d} h={ys.max()-ys.min()+1:3d} cx={x0+xs.mean():6.1f} cy={y0+ys.mean():6.1f}")
