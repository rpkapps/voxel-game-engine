#!/usr/bin/env python3
"""Scratch: draw accepted automatic fits (segment, profile extent, R label) over a crop. Scratch only.
Usage: fit_overlay.py AUTO.json rid OUT.png x0 y0 x1 y1 scale"""
import json, os, sys
import numpy as np
from PIL import Image, ImageDraw
SRC = '/tmp/claude-0/s/285910156668/scratchpad/refimg/src'
d = json.load(open(sys.argv[1])); rid = sys.argv[2]; out = sys.argv[3]
x0, y0, x1, y1 = map(int, sys.argv[4:8]); sc = float(sys.argv[8])
im = Image.open(os.path.join(SRC, rid + '.webp')).convert('RGB').crop((x0, y0, x1, y1))
im = im.resize((round((x1 - x0) * sc), round((y1 - y0) * sc)), Image.LANCZOS)
dr = ImageDraw.Draw(im)
T = lambda x, y: ((x - x0) * sc, (y - y0) * sc)
for f in d['images'][rid]['fits']:
    if not f['accepted']:
        continue
    q0, q1 = np.array(f['p0']), np.array(f['p1'])
    if not (x0 <= (q0[0] + q1[0]) / 2 < x1 and y0 <= (q0[1] + q1[1]) / 2 < y1):
        continue
    t = (q1 - q0) / np.hypot(*(q1 - q0)); n = np.array([-t[1], t[0]])
    c = (q0 + q1) / 2
    col = (255, 0, 255) if f['R_disc_fit'] > 5 else (0, 255, 255)
    dr.line([T(*q0), T(*q1)], fill=col, width=2)
    dr.line([T(*(c - f['half'] * n)), T(*(c + f['half'] * n))], fill=col, width=1)
    dr.text(T(*(c + 4)), f"{f['R_disc_fit']:.1f}", fill=col)
im.save(out)
