# Print a coarse map of 'rim-white' pixels (min(RGB)>=T and max-min<=C) in a crop. usage: clip f x0 y0 x1 y1 T C
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
c,f,x0,y0,x1,y1,T,C=map(int,sys.argv[1:9])
A=ck.rgb(c)[f,y0:y1,x0:x1].astype(int)
mn=A.min(2); mx=A.max(2)
m=(mn>=T)&(mx-mn<=C)
print("     "+"".join(str((x0+i)//10%10) if (x0+i)%10==0 else " " for i in range(x1-x0)))
for j in range(y1-y0):
    print(f"{y0+j:4d} "+"".join("#" if v else "." for v in m[j]))
