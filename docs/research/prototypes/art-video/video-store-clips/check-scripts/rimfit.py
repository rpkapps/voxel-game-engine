# Own swatch-size method: exhaustive circle search for the OUTER edge of a white rim.
# score(cx,cy,r) = mean whiteness on circle r  -  mean whiteness on circle r+2  (bilinear samples, 72 angles)
# whiteness w = clip((min(RGB)-140)/80,0,1) * (max-min<=70)
# usage: rimfit.py clip f0 f1 "cx,cy;cx,cy;..." search_halfwidth
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
c,f0,f1=map(int,sys.argv[1:4]); cents=[tuple(map(float,p.split(","))) for p in sys.argv[4].split(";")]; hw=float(sys.argv[5])
A=ck.rgb(c).astype(np.float64)
ang=np.linspace(0,2*np.pi,72,endpoint=False); ca,sa=np.cos(ang),np.sin(ang)
def bil(W,x,y):
    x0=np.floor(x).astype(int); y0=np.floor(y).astype(int); fx=x-x0; fy=y-y0
    x0=np.clip(x0,0,W.shape[1]-2); y0=np.clip(y0,0,W.shape[0]-2)
    return (W[y0,x0]*(1-fx)*(1-fy)+W[y0,x0+1]*fx*(1-fy)+W[y0+1,x0]*(1-fx)*fy+W[y0+1,x0+1]*fx*fy)
offs=np.arange(-hw,hw+0.01,0.5); rs=np.arange(2.0,13.01,0.25)
CX,CY,R=np.meshgrid(offs,offs,rs,indexing="ij"); CX=CX.ravel(); CY=CY.ravel(); R=R.ravel()
print("frame "+" ".join(f"sw{k+1}(cx,cy,r,score)" for k in range(len(cents))))
for f in range(f0,f1+1):
    F=A[f]; mn=F.min(2); mx=F.max(2)
    W=np.clip((mn-140)/80,0,1)*((mx-mn)<=70)
    row=[f"f{f:3d}"]
    for (cx0,cy0) in cents:
        x=cx0+CX[:,None]; y=cy0+CY[:,None]
        s_in=bil(W,x+R[:,None]*ca,y+R[:,None]*sa).mean(1)
        s_out=bil(W,x+(R[:,None]+2)*ca,y+(R[:,None]+2)*sa).mean(1)
        s=s_in-s_out; k=int(np.argmax(s))
        row.append(f"({cx0+CX[k]:.1f},{cy0+CY[k]:.1f},{R[k]:.2f},{s[k]:.2f})")
    print(" ".join(row))
