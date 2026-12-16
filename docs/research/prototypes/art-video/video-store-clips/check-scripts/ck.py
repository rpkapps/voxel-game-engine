# Shared helpers for the independent check. Reads raw frames extracted by ffmpeg into check/frames/.
import numpy as np
from PIL import Image
BASE="/tmp/claude-0/s/285910156668/scratchpad/features/extras/check"
DIMS={1:(218,600),2:(230,600),3:(250,600),4:(218,600),5:(288,600)}
def rgb(c):
    h,w=DIMS[c]
    a=np.fromfile(f"{BASE}/frames/c{c}.rgb",dtype=np.uint8)
    return a.reshape(-1,h,w,3)
def luma(c):
    h,w=DIMS[c]
    a=np.fromfile(f"{BASE}/frames/c{c}.y",dtype=np.uint8)
    return a.reshape(-1,h,w)
def sheet(frames, labels, cols, scale, out):
    # frames: list of HxWx3 uint8
    h,w=frames[0].shape[:2]
    H,W=int(h*scale),int(w*scale)
    rows=(len(frames)+cols-1)//cols
    canvas=Image.new("RGB",(cols*(W+4),rows*(H+16)),(0,0,0))
    from PIL import ImageDraw
    d=ImageDraw.Draw(canvas)
    for k,(f,l) in enumerate(zip(frames,labels)):
        im=Image.fromarray(f).resize((W,H),Image.NEAREST)
        x=(k%cols)*(W+4); y=(k//cols)*(H+16)
        canvas.paste(im,(x,y+14)); d.text((x+2,y+1),str(l),fill=(255,255,0))
    canvas.save(out)
