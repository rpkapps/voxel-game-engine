# Sheet from trailer raw dump. usage: trsheet.py rawfile nstart f0 f1 step cols scale out [x0 y0 x1 y1]
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
raw=sys.argv[1]; ns=int(sys.argv[2]); f0,f1,st,cols=map(int,sys.argv[3:7]); sc=float(sys.argv[7]); out=sys.argv[8]
A=np.memmap(raw,dtype=np.uint8,mode="r").reshape(-1,1080,1920,3)
crop=list(map(int,sys.argv[9:13])) if len(sys.argv)>9 else None
fr=[];lb=[]
for n in range(f0,f1+1,st):
    f=np.array(A[n-ns])
    if crop: f=f[crop[1]:crop[3],crop[0]:crop[2]]
    fr.append(f); lb.append(f"n{n}")
ck.sheet(fr,lb,cols,sc,out)
