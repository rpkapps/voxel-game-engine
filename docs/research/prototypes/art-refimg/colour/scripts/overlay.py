#!/usr/bin/env python3
"""Render mask overlays (magenta = excluded) at half size for visual checking. Scratch only.
Usage: python3 -I overlay.py MASKS.json SRCDIR OUTDIR"""
import os
import sys
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import masklib
masks = masklib.load(sys.argv[1])
for rid in ('ref1', 'ref2', 'ref3', 'ref4'):
    im = Image.open(os.path.join(sys.argv[2], rid + '.webp')).convert('RGB')
    a = np.asarray(im, dtype=np.float64)
    m = masklib.raster(masks[rid], a.shape[0], a.shape[1])
    a[m] = 0.45 * a[m] + 0.55 * np.array([255, 0, 255])
    out = Image.fromarray(a.round().astype(np.uint8))
    out.resize((1000, round(1000 * a.shape[0] / a.shape[1])), Image.LANCZOS).save(os.path.join(sys.argv[3], 'maskov_' + rid + '.png'))
    print(rid, 'masked share', round(float(m.mean()), 4))
