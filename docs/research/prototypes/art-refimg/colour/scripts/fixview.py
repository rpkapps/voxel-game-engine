#!/usr/bin/env python3
"""Scratch view for re-picking boxes after the independent check: a crop of a reference image,
upscaled, with a labelled coordinate grid (native px) and optional boxes. Output stays under
refimg/colour/view/fix (scratch; never copied to the repository).
Usage: python3 -I fixview.py RID x0,y0,x1,y1 SCALE OUT.png [GRIDSTEP] [label:x0,y0,x1,y1 ...]"""
import sys
from PIL import Image, ImageDraw
SRC = '/tmp/claude-0/s/285910156668/scratchpad/refimg/src'
rid = sys.argv[1]
x0, y0, x1, y1 = [int(v) for v in sys.argv[2].split(',')]
sc = float(sys.argv[3]); out = sys.argv[4]
step = int(sys.argv[5]) if len(sys.argv) > 5 and ':' not in sys.argv[5] else 50
boxes = [a for a in sys.argv[5:] if ':' in a]
im = Image.open(f'{SRC}/{rid}.webp').convert('RGB')
c = im.crop((x0, y0, x1, y1)).resize((int((x1 - x0) * sc), int((y1 - y0) * sc)), Image.LANCZOS)
d = ImageDraw.Draw(c)
for gx in range((x0 // step + 1) * step, x1, step):
    X = (gx - x0) * sc
    d.line([(X, 0), (X, c.size[1])], fill=(255, 0, 255), width=1)
    d.text((X + 2, 2), str(gx), fill=(255, 255, 0))
for gy in range((y0 // step + 1) * step, y1, step):
    Y = (gy - y0) * sc
    d.line([(0, Y), (c.size[0], Y)], fill=(255, 0, 255), width=1)
    d.text((2, Y + 2), str(gy), fill=(255, 255, 0))
cols = [(0, 255, 255), (255, 255, 0), (0, 255, 0), (255, 128, 0), (255, 255, 255)]
for i, a in enumerate(boxes):
    lab, b = a.split(':')
    bx = [int(v) for v in b.split(',')]
    A = ((bx[0] - x0) * sc, (bx[1] - y0) * sc, (bx[2] - x0) * sc - 1, (bx[3] - y0) * sc - 1)
    d.rectangle(A, outline=cols[i % len(cols)], width=2)
    d.text((A[0] + 3, A[1] + 3), lab, fill=cols[i % len(cols)])
c.save(out)
print('wrote', out, c.size)
