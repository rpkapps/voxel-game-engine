# Clip 5: knob centroid (white blob min(RGB)>=225, area>=20, in x40-340,y150-290) and stair-region change
# per frame excluding a 16-px disk around the knob in both frames; static floor from f2-f8 for comparison.
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
A=ck.rgb(5).astype(int); Y=ck.luma(5).astype(float)
x0,y0,x1,y1=40,90,340,290
H,W=Y.shape[1:]; yy,xx=np.mgrid[0:H,0:W]
def knob(f):
    m=np.zeros((H,W),bool); sub=A[f,150:290,40:340].min(2)>=225; m[150:290,40:340]=sub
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
