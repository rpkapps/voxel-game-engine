# Window x-position per frame, own method: dark mask (luma<T) in a box; column occupancy profile;
# left edge = first column with occupancy>=0.5, right edge = last such column (sub-px by linear interp), centroid of mask.
# usage: wintrack.py clip f0 f1 x0 y0 x1 y1 T
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
c,f0,f1,x0,y0,x1,y1,T=map(int,sys.argv[1:9])
Y=ck.luma(c).astype(float)[:,y0:y1,x0:x1]
prev=None
for f in range(f0,f1+1):
    m=Y[f]<T; occ=m.mean(0)
    idx=np.nonzero(occ>=0.5)[0]
    if len(idx)==0: print(f"f{f} none"); continue
    l=idx[0]; r=idx[-1]
    # sub-pixel crossing of 0.5
    lf=l-(occ[l]-0.5)/(occ[l]-occ[l-1]) if l>0 and occ[l]!=occ[l-1] else l
    rf=r+(occ[r]-0.5)/(occ[r]-occ[r+1]) if r+1<len(occ) and occ[r]!=occ[r+1] else r
    cx=(m*np.arange(m.shape[1])).sum()/m.sum()
    s=f"f{f:3d} left={x0+lf:6.1f} right={x0+rf:6.1f} width={rf-lf:5.1f} centroid={x0+cx:6.1f} darkpx={int(m.sum())}"
    if prev is not None: s+=f"  dleft={lf-prev[0]:+5.1f} dcent={cx-prev[1]:+5.1f}"
    print(s); prev=(lf,cx)
