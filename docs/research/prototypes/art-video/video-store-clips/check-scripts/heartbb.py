import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
A=ck.rgb(2).astype(int)[:,20:120,80:200]
for f in (27,28,29,30,31,61,62,63,64):
    R,G,B=A[f,...,0],A[f,...,1],A[f,...,2]
    m=(R-B>40)&(R>150)&(R-G>40); ys,xs=np.nonzero(m)
    print(f"f{f}: x {80+xs.min()}-{80+xs.max()} y {20+ys.min()}-{20+ys.max()}  meanRGB={A[f][m].mean(0).round()}")
