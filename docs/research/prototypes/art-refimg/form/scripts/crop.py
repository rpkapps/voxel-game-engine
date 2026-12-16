"""crop.py IMG X0 Y0 X1 Y1 SCALE OUT [GRID]: nearest-neighbour zoom of a region with a pixel ruler.
Grid lines every GRID source px (default 10; every 5th line brighter, labelled with source coords).
Output stays in the scratch folder (never committed)."""
import sys
from PIL import Image, ImageDraw
img, x0, y0, x1, y1, s, out = sys.argv[1], *map(int, sys.argv[2:7]), sys.argv[7]
g = int(sys.argv[8]) if len(sys.argv) > 8 else 10
im = Image.open(img).convert("RGB").crop((x0, y0, x1, y1))
im = im.resize(((x1 - x0) * s, (y1 - y0) * s), Image.NEAREST)
pad = 34
canvas = Image.new("RGB", (im.width + pad, im.height + pad), (0, 0, 0))
canvas.paste(im, (pad, pad))
d = ImageDraw.Draw(canvas)
for x in range((x0 // g) * g, x1 + 1, g):
    if x < x0: continue
    X = pad + (x - x0) * s
    major = (x // g) % 5 == 0
    d.line([(X, pad), (X, canvas.height)], fill=(255, 255, 0) if major else (90, 90, 0), width=1)
    if major: d.text((X + 1, 2), str(x), fill=(255, 255, 255))
for y in range((y0 // g) * g, y1 + 1, g):
    if y < y0: continue
    Y = pad + (y - y0) * s
    major = (y // g) % 5 == 0
    d.line([(pad, Y), (canvas.width, Y)], fill=(0, 255, 255) if major else (0, 90, 90), width=1)
    if major: d.text((1, Y + 1), str(y), fill=(255, 255, 255))
canvas.save(out)
