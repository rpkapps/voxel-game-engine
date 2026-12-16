"""Gridded crop for reading pixel coordinates: v_grid.py full_frames.json frames/full frameN x0 y0 x1 y1 scale out.png
Grid every 20 source px (labels every 100 px), drawn after scaling the crop by 'scale'."""
import sys, json
from PIL import Image, ImageDraw
meta = json.load(open(sys.argv[1])); n = int(sys.argv[3])
x0, y0, x1, y1 = map(int, sys.argv[4:8]); sc = float(sys.argv[8])
im = Image.open('%s/x_%03d.png' % (sys.argv[2], meta['frames_sorted'].index(n))).convert('RGB').crop((x0, y0, x1, y1))
im = im.resize((int((x1 - x0) * sc), int((y1 - y0) * sc)), Image.LANCZOS)
d = ImageDraw.Draw(im)
for x in range((x0 // 20 + 1) * 20, x1, 20):
    X = (x - x0) * sc
    d.line([X, 0, X, im.height], fill=(0, 255, 255) if x % 100 == 0 else (90, 90, 90), width=1)
    if x % 100 == 0: d.text((X + 2, 2), str(x), fill=(255, 255, 0))
for y in range((y0 // 20 + 1) * 20, y1, 20):
    Y = (y - y0) * sc
    d.line([0, Y, im.width, Y], fill=(0, 255, 255) if y % 100 == 0 else (90, 90, 90), width=1)
    if y % 100 == 0: d.text((2, Y + 2), str(y), fill=(255, 255, 0))
d.line([0, (540 - y0) * sc, im.width, (540 - y0) * sc], fill=(255, 0, 0), width=1)
im.save(sys.argv[9])
