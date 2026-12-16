import sys, numpy as np
from PIL import Image
W,H=96,54
raw=np.memmap(sys.argv[1],dtype=np.uint8,mode='r').reshape(-1,H,W,3)
for k in map(int, sys.argv[2:]):
    im=np.asarray(Image.open(f'frames/full5s/f_{k:04d}.jpg').convert('RGB').resize((W,H),Image.BOX)).astype(np.float32)
    lo=max(0,int((5*k-1)*30)); hi=min(raw.shape[0],int((5*k+5)*30))
    d=np.abs(raw[lo:hi].astype(np.float32)-im).mean(axis=(1,2,3))
    j=int(np.argmin(d)); print(k, 'best frame', lo+j, 't=%.3f'%((lo+j)/30), 'err %.2f'%d[j], 'err@5k %.2f'%d[int(5*k*30)-lo] )
