import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck
# usage: mksheet.py clip f0 f1 step cols scale out [x0 y0 x1 y1]
c,f0,f1,st,cols=map(int,sys.argv[1:6]); sc=float(sys.argv[6]); out=sys.argv[7]
A=ck.rgb(c)
crop=list(map(int,sys.argv[8:12])) if len(sys.argv)>8 else None
fr=[];lb=[]
for i in range(f0,min(f1,len(A)-1)+1,st):
    f=A[i]
    if crop: f=f[crop[1]:crop[3],crop[0]:crop[2]]
    fr.append(f.copy()); lb.append(f"f{i}")
ck.sheet(fr,lb,cols,sc,out)
print(out,len(fr))
