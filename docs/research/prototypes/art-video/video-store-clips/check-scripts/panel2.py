# Clip 5 picker panel extent by difference from a panel-free frame: |RGB - bg| max-ch > 35 in x200-420,y170-288;
# row/column occupancy >= 25% defines the extent. usage: panel2.py bg f0 f1
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
bg,f0,f1=map(int,sys.argv[1:4])
A=ck.rgb(5).astype(int)
for f in range(f0,f1+1):
    d=np.abs(A[f,170:288,200:420]-A[bg,170:288,200:420]).max(2)>35
    cols=np.nonzero(d.mean(0)>=0.25)[0]; rows=np.nonzero(d.mean(1)>=0.25)[0]
    if len(cols)<2 or len(rows)<2: print(f"f{f:3d} changed_px={d.sum():5d} extent none"); continue
    print(f"f{f:3d} changed_px={d.sum():5d} x={200+cols[0]}-{200+cols[-1]} (w={cols[-1]-cols[0]+1:3d}) y={170+rows[0]}-{170+rows[-1]} (h={rows[-1]-rows[0]+1:3d})")
