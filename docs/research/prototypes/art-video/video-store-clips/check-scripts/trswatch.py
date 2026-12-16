# Trailer palette: equivalent diameter (2*sqrt(area/pi)) of colour-masked swatches per 60-fps frame,
# in crop x900-1100, y420-660 of the featured trailer. Own masks:
# blue: B-R>30 & B>120 ; green: G-R>15 & G-B>15 & G<150 ; dark: max(RGB)<75 ; red: R-G>45 & R-B>45 & G<120
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import numpy as np
A=np.memmap(sys.argv[1],dtype=np.uint8,mode="r").reshape(-1,1080,1920,3); ns=int(sys.argv[2]); f0,f1=int(sys.argv[3]),int(sys.argv[4])
print("n      t_ms  blue_d  red_d  green_d")
for n in range(f0,f1+1):
    a=np.array(A[n-ns,420:660,900:1100]).astype(int); R,G,B=a[...,0],a[...,1],a[...,2]
    blue=(B-R>30)&(B>120); red=(R-G>45)&(R-B>45)&(G<120); green=(G-R>15)&(G-B>15)&(G<150)
    d=lambda m: 2*np.sqrt(m.sum()/np.pi)
    print(f"n{n} {1000*(n-1477)/60:6.0f}  {d(blue):6.1f} {d(red):6.1f} {d(green):6.1f}")
