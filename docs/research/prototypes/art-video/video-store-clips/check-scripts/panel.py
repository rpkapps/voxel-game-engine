# Clip 5 flower picker: mask of panel green (G>R+8, G>B+50, G>140) in x200-420,y170-288; bbox (5th-95th pct) and area.
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
A=ck.rgb(5).astype(int)
for rng in ((80,92),(114,124)):
    for f in range(*rng):
        a=A[f,170:288,200:420]; R,G,B=a[...,0],a[...,1],a[...,2]
        m=(G>R+8)&(G>B+50)&(G>140)
        if m.sum()<30: print(f"f{f:3d} area={m.sum():5d}"); continue
        ys,xs=np.nonzero(m)
        x5,x95=np.percentile(xs,[2,98]); y5,y95=np.percentile(ys,[2,98])
        print(f"f{f:3d} area={m.sum():5d} width(2-98%)={x95-x5:6.1f} height={y95-y5:5.1f} x={200+x5:.0f}-{200+x95:.0f} y={170+y5:.0f}-{170+y95:.0f}")
    print()
