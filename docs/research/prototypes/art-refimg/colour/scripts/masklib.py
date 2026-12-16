"""Load masks.json and rasterise a UI mask (True = excluded)."""
import json
import numpy as np


def load(path):
    with open(path) as f:
        return json.load(f)


def raster(shapes, h, w):
    m = np.zeros((h, w), dtype=bool)
    yy, xx = np.mgrid[0:h, 0:w]
    for s in shapes:
        if 'rect' in s:
            x0, y0, x1, y1 = s['rect']
            m[max(0, y0):min(h, y1), max(0, x0):min(w, x1)] = True
        elif 'circle' in s:
            cx, cy, r = s['circle']
            m |= (xx - cx) ** 2 + (yy - cy) ** 2 <= r * r
        elif 'ellipse' in s:
            x0, y0, x1, y1 = s['ellipse']
            cx, cy, rx, ry = (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2, (y1 - y0) / 2
            m |= ((xx - cx) / rx) ** 2 + ((yy - cy) / ry) ** 2 <= 1.0
        else:
            raise ValueError(s)
    return m
