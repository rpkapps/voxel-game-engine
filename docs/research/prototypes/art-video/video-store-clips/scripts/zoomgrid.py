"""Zoomed crop with a 10 px grid for reading coordinates. Usage: python3 -I zoomgrid.py CLIP FRAME x0 y0 x1 y1 SCALE OUT"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import xlib
from PIL import Image, ImageDraw
c, fr, x0, y0, x1, y1, s = map(int, sys.argv[1:8])
im = Image.open(xlib.frame_paths(c)[fr]).convert("RGB").crop((x0, y0, x1, y1))
im = im.resize(((x1 - x0) * s, (y1 - y0) * s), Image.NEAREST)
d = ImageDraw.Draw(im)
for x in range(x0 - x0 % 10 + 10, x1, 10):
    d.line([((x - x0) * s, 0), ((x - x0) * s, im.size[1])], fill=(255, 0, 255) if x % 50 == 0 else (90, 90, 255))
    if x % 50 == 0: d.text(((x - x0) * s + 2, 2), str(x), fill=(255, 255, 0))
for y in range(y0 - y0 % 10 + 10, y1, 10):
    d.line([(0, (y - y0) * s), (im.size[0], (y - y0) * s)], fill=(255, 0, 255) if y % 50 == 0 else (90, 90, 255))
    if y % 50 == 0: d.text((2, (y - y0) * s + 2), str(y), fill=(255, 255, 0))
im.save(sys.argv[8])
