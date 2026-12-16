"""Independent UI-mask rasteriser for masks.json (check-colour). Written from the masks.json note:
rect [x0,y0,x1,y1) ; circle [cx,cy,r] with (x-cx)^2+(y-cy)^2 <= r^2 ; ellipse = bbox [x0,y0,x1,y1)."""
import json
import numpy as np

def raster(shapes, h, w):
    m = np.zeros((h, w), dtype=bool)
    ys = np.arange(h)[:, None].astype(np.float64)
    xs = np.arange(w)[None, :].astype(np.float64)
    for s in shapes:
        if 'rect' in s:
            x0, y0, x1, y1 = s['rect']
            m[max(0, y0):min(h, y1), max(0, x0):min(w, x1)] = True
        elif 'circle' in s:
            cx, cy, r = s['circle']
            m |= ((xs - cx) ** 2 + (ys - cy) ** 2) <= r * r
        elif 'ellipse' in s:
            x0, y0, x1, y1 = s['ellipse']
            cx, cy = 0.5 * (x0 + x1), 0.5 * (y0 + y1)
            rx, ry = 0.5 * (x1 - x0), 0.5 * (y1 - y0)
            m |= (((xs - cx) / rx) ** 2 + ((ys - cy) / ry) ** 2) <= 1.0
        else:
            raise ValueError(s)
    return m

def load(path, rid, h, w):
    with open(path) as f:
        return raster(json.load(f)[rid], h, w)
