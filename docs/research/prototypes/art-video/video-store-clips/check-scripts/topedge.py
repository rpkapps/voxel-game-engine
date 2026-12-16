# Silhouette top per column: first row from the top (within y0..y1) where |RGB - background frame| max-channel > T
# for at least 2 consecutive rows. usage: topedge.py clip bgframe f0 f1 y0 y1 T "x,x,x"
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
c,bg,f0,f1,y0,y1,T=map(int,sys.argv[1:8]); xs=list(map(int,sys.argv[8].split(",")))
A=ck.rgb(c).astype(int)
print("frame "+" ".join(f"x{x}" for x in xs)+"  median")
for f in range(f0,f1+1):
    d=np.abs(A[f]-A[bg]).max(2)>T
    tops=[]
    for x in xs:
        col=d[y0:y1,x-1:x+2].any(1)  # 3-px wide column
        ok=np.nonzero(col[:-1]&col[1:])[0]
        tops.append(y0+int(ok[0]) if len(ok) else -1)
    print(f"f{f:3d} "+" ".join(f"{t:4d}" for t in tops)+f"  {np.median(tops):.1f}")
