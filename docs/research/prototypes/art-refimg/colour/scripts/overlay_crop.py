#!/usr/bin/env python3
"""Full-resolution crop of a mask overlay. Usage: python3 -I overlay_crop.py MASKS SRCDIR RID OUT x0 y0 x1 y1"""
import os, sys
import numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import masklib
masks = masklib.load(sys.argv[1]); rid = sys.argv[3]
a = np.asarray(Image.open(os.path.join(sys.argv[2], rid + '.webp')).convert('RGB'), dtype=np.float64)
m = masklib.raster(masks[rid], a.shape[0], a.shape[1])
a[m] = 0.6 * a[m] + 0.4 * np.array([255, 0, 255])
x0, y0, x1, y1 = map(int, sys.argv[5:9])
Image.fromarray(a.round().astype(np.uint8)[y0:y1, x0:x1]).save(sys.argv[4])
