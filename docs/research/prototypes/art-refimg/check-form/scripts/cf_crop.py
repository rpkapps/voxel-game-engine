#!/usr/bin/env python3
"""cf_crop.py (check-form): crop + nearest/bicubic zoom with an optional pixel grid every G px.
usage: cf_crop.py SRC OUT x0 y0 x1 y1 SCALE [GRID]"""
import sys
from PIL import Image, ImageDraw
src, out = sys.argv[1], sys.argv[2]
x0, y0, x1, y1, s = map(int, sys.argv[3:8])
g = int(sys.argv[8]) if len(sys.argv) > 8 else 0
im = Image.open(src).convert("RGB").crop((x0, y0, x1, y1))
im = im.resize((im.width * s, im.height * s), Image.NEAREST)
if g:
    d = ImageDraw.Draw(im)
    for x in range(0, x1 - x0, g):
        d.line([(x * s, 0), (x * s, im.height)], fill=(255, 0, 255) if (x0 + x) % (5 * g) == 0 else (0, 255, 255))
    for y in range(0, y1 - y0, g):
        d.line([(0, y * s), (im.width, y * s)], fill=(255, 0, 255) if (y0 + y) % (5 * g) == 0 else (0, 255, 255))
im.save(out)
