# Clip 3 plateau top: first row (y 100..240) where the 3-column mean has G>=145 and G-B>=20 for 2 consecutive rows.
# usage: grasstop.py f0 f1 "x,x,..."
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
f0,f1=int(sys.argv[1]),int(sys.argv[2]); xs=list(map(int,sys.argv[3].split(",")))
A=ck.rgb(3).astype(float)
print("frame "+" ".join(f"x{x:<4d}" for x in xs))
for f in range(f0,f1+1):
    out=[]
    for x in xs:
        col=A[f,100:240,x-1:x+2].mean(1); g=(col[:,1]>=145)&(col[:,1]-col[:,2]>=20)
        ok=np.nonzero(g[:-1]&g[1:])[0]; out.append(100+int(ok[0]) if len(ok) else -1)
    print(f"f{f:3d} "+" ".join(f"{v:5d}" for v in out))
