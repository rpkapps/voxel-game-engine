"""Overlay a coordinate grid (every 60 px, labels every 120 px) and the image centre row/column
(red) on a crop of a full-res frame. Run: python3 -I grid.py IN.jpg OUT.png x0 y0 x1 y1"""
import sys
from PIL import Image, ImageDraw
im = Image.open(sys.argv[1]).convert('RGB')
x0, y0, x1, y1 = map(int, sys.argv[3:7])
W, H = im.size
d = ImageDraw.Draw(im)
for x in range(0, W, 60):
    d.line([(x, 0), (x, H)], fill=(255, 255, 0) if x % 120 == 0 else (200, 200, 200), width=1)
    if x % 120 == 0:
        for y in range(0, H, 240):
            d.text((x + 2, y + 2), str(x), fill=(255, 255, 0))
for y in range(0, H, 60):
    d.line([(0, y), (W, y)], fill=(255, 255, 0) if y % 120 == 0 else (200, 200, 200), width=1)
    if y % 120 == 0:
        for x in range(0, W, 240):
            d.text((x + 2, y + 2), str(y), fill=(0, 255, 255))
d.line([(0, H // 2), (W, H // 2)], fill=(255, 0, 0), width=2)
d.line([(W // 2, 0), (W // 2, H)], fill=(255, 0, 0), width=2)
im.crop((x0, y0, x1, y1)).save(sys.argv[2])
