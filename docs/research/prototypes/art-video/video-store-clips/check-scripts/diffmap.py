# Amplified |dY| maps for consecutive pairs, tiled. usage: clip f0 f1 out gain
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
c,f0,f1=map(int,sys.argv[1:4]); out=sys.argv[4]; g=float(sys.argv[5])
Y=ck.luma(c).astype(np.int16); A=ck.rgb(c)
fr=[];lb=[]
for i in range(f0,f1):
    d=np.clip(np.abs(Y[i+1]-Y[i])*g,0,255).astype(np.uint8)
    im=A[i].copy()//3; im[...,0]=np.maximum(im[...,0],d); im[...,1]=np.maximum(im[...,1],d)
    fr.append(im); lb.append(f"d f{i}->{i+1}")
ck.sheet(fr,lb,2,1.0,out)
