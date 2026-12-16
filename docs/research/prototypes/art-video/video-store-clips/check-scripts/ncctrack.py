# Own template tracker: exhaustive integer NCC search on luma + parabolic sub-pixel refinement.
# usage: ncctrack.py clip tframe tx0 ty0 tx1 ty1 f0 f1 dxmin dxmax dymin dymax
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
a=list(map(int,sys.argv[1:13])); c,tf,tx0,ty0,tx1,ty1,f0,f1,dx0,dx1,dy0,dy1=a
Y=ck.luma(c).astype(float)
T=Y[tf,ty0:ty1,tx0:tx1]; T=(T-T.mean())/T.std(); h,w=T.shape
prev=None
for f in range(f0,f1+1):
    S=np.full((dy1-dy0+1,dx1-dx0+1),-2.0)
    for j,dy in enumerate(range(dy0,dy1+1)):
        for i,dx in enumerate(range(dx0,dx1+1)):
            P=Y[f,ty0+dy:ty0+dy+h,tx0+dx:tx0+dx+w]
            s=P.std()
            if s>0: S[j,i]=((P-P.mean())/s*T).mean()
    j,i=np.unravel_index(np.argmax(S),S.shape)
    def sub(a,b,c_): d=a-2*b+c_; return 0.0 if d==0 else 0.5*(a-c_)/d
    sx=sub(S[j,i-1],S[j,i],S[j,i+1]) if 0<i<S.shape[1]-1 else 0
    sy=sub(S[j-1,i],S[j,i],S[j+1,i]) if 0<j<S.shape[0]-1 else 0
    x=tx0+dx0+i+sx+w/2; y=ty0+dy0+j+sy+h/2
    s=f"f{f:3d} x={x:6.1f} y={y:5.1f} ncc={S[j,i]:.2f}"
    if prev: s+=f" dx={x-prev[0]:+5.1f}"
    print(s); prev=(x,y)
