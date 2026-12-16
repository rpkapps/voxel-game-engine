#!/usr/bin/env python3
"""Zoomed crop with coordinate ticks in a margin only (content unobscured). Scratch only.
Usage: python3 -I ticks.py SRC OUT x0 y0 x1 y1 scale step [boxes.json-like inline: x0,y0,x1,y1;...]"""
import sys
from PIL import Image, ImageDraw
src, out = sys.argv[1], sys.argv[2]
x0, y0, x1, y1 = map(int, sys.argv[3:7]); sc = float(sys.argv[7]); step = int(sys.argv[8])
boxes = []
if len(sys.argv) > 9 and sys.argv[9]:
    for b in sys.argv[9].split(';'):
        boxes.append(list(map(int, b.split(','))))
im = Image.open(src).convert('RGB').crop((x0, y0, x1, y1))
W, H = round((x1 - x0) * sc), round((y1 - y0) * sc)
im = im.resize((W, H), Image.LANCZOS)
M = 34
c = Image.new('RGB', (W + M, H + M), (255, 255, 255)); c.paste(im, (M, M))
d = ImageDraw.Draw(c)
for x in range((x0 // step + 1) * step, x1, step):
    X = M + (x - x0) * sc; d.line([(X, M - 8), (X, M)], fill=(0, 0, 0)); d.text((X - 10, 2), str(x), fill=(0, 0, 0))
for y in range((y0 // step + 1) * step, y1, step):
    Y = M + (y - y0) * sc; d.line([(M - 8, Y), (M, Y)], fill=(0, 0, 0)); d.text((0, Y - 5), str(y), fill=(0, 0, 0))
for i, (a, b, e, f) in enumerate(boxes):
    d.rectangle([M + (a - x0) * sc, M + (b - y0) * sc, M + (e - x0) * sc - 1, M + (f - y0) * sc - 1], outline=(0, 255, 255), width=2)
    d.text((M + (a - x0) * sc + 2, M + (b - y0) * sc + 2), str(i), fill=(0, 255, 255))
c.save(out)
