# Camera lock check, own method: robust global-translation Lucas-Kanade (one linearised step,
# pixels with |residual|>6 after the first pass excluded) between frame 0 and every frame (cumulative)
# and between consecutive frames. Also fraction of pixels with |Y[i]-Y[0]|<=3.
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
def lk(a,b):
    a=a.astype(np.float64); b=b.astype(np.float64)
    gx=(np.roll(a,-1,1)-np.roll(a,1,1))/2; gy=(np.roll(a,-1,0)-np.roll(a,1,0))/2
    sl=(slice(4,-4),slice(4,-4)); gx,gy,dt=gx[sl],gy[sl],(b-a)[sl]
    m=np.ones_like(dt,bool)
    for it in range(3):
        G=np.array([[np.sum(gx[m]*gx[m]),np.sum(gx[m]*gy[m])],[np.sum(gx[m]*gy[m]),np.sum(gy[m]*gy[m])]])
        r=-np.array([np.sum(gx[m]*dt[m]),np.sum(gy[m]*dt[m])])
        u=np.linalg.solve(G,r)
        res=dt+gx*u[0]+gy*u[1]
        m=np.abs(res)<6
    return u, m.mean()
out=open(f"{ck.BASE}/data/camlk.txt","w")
for c in range(1,6):
    Y=ck.luma(c); n=len(Y)
    cons=[lk(Y[i],Y[i+1])[0] for i in range(n-1)]
    cum=[lk(Y[0],Y[i])[0] for i in range(0,n,5)]
    cm=np.abs(np.array(cons)).max(axis=0); cu=np.abs(np.array(cum)).max(axis=0)
    st=[(np.abs(Y[i].astype(int)-Y[0])<=3).mean() for i in (n//2,n-1)]
    s=(f"clip {c}: max |consecutive shift| x={cm[0]:.3f} y={cm[1]:.3f} px; max |shift vs f0| x={cu[0]:.3f} y={cu[1]:.3f} px; "
       f"frac |Y-Y0|<=3 at mid={st[0]:.3f} last={st[1]:.3f}")
    print(s); out.write(s+"\n")
# sensitivity test: synthetic 0.25 px shift of clip 1 f0 via linear interpolation
Y=ck.luma(1)[0].astype(np.float64); sh=0.75*Y+0.25*np.roll(Y,-1,1)
print("synthetic +0.25px x shift recovered:", lk(Y,sh)[0])
