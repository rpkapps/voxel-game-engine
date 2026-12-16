#!/usr/bin/env python3
"""Gridded crop for picking coordinates by eye (scratch only; never copied into the repository).
Usage: python3 -I grid.py SRC OUT x0 y0 x1 y1 [scale] [step]"""
import sys
from PIL import Image, ImageDraw
src, out = sys.argv[1], sys.argv[2]
x0, y0, x1, y1 = map(int, sys.argv[3:7])
sc = float(sys.argv[7]) if len(sys.argv) > 7 else 1.0
step = int(sys.argv[8]) if len(sys.argv) > 8 else 50
im = Image.open(src).convert('RGB').crop((x0, y0, x1, y1))
im = im.resize((round((x1 - x0) * sc), round((y1 - y0) * sc)), Image.NEAREST if sc >= 1 else Image.LANCZOS)
d = ImageDraw.Draw(im)
for x in range((x0 // step + 1) * step, x1, step):
    X = (x - x0) * sc
    d.line([(X, 0), (X, im.size[1])], fill=(255, 0, 0) if x % (step * 2) == 0 else (255, 255, 0), width=1)
    d.text((X + 2, 2), str(x), fill=(255, 0, 0))
for y in range((y0 // step + 1) * step, y1, step):
    Y = (y - y0) * sc
    d.line([(0, Y), (im.size[0], Y)], fill=(255, 0, 0) if y % (step * 2) == 0 else (255, 255, 0), width=1)
    d.text((2, Y + 2), str(y), fill=(255, 0, 0))
im.save(out)
