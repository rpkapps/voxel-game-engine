import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
c,x=int(sys.argv[1]),int(sys.argv[2]); fs=list(map(int,sys.argv[3].split(","))); y0,y1=int(sys.argv[4]),int(sys.argv[5])
A=ck.rgb(c).astype(int)
for y in range(y0,y1,2):
    print(f"y{y:3d} "+"  ".join("%3d,%3d,%3d"%tuple(A[f,y,x-1:x+2].mean(0).astype(int)) for f in fs))
