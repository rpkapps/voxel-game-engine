"""Template tracking by normalised cross-correlation (grayscale) - exhaustive search.
Usage: python3 -I tmatch.py CLIP TFRAME tx0 ty0 tx1 ty1 F0 F1 sx0 sx1 sy0 sy1
(template = TFRAME[ty0:ty1, tx0:tx1]; template top-left searched over x in sx0..sx1, y in sy0..sy1)."""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib
c, tf, tx0, ty0, tx1, ty1, f0, f1, sx0, sx1, sy0, sy1 = map(int, sys.argv[1:13])
g = xlib.load(c, gray=True)
T = g[tf][ty0:ty1, tx0:tx1]
T = (T - T.mean()) / (T.std() + 1e-6)
h, w = T.shape
for i in range(f0, f1 + 1):
    best = (-9, 0, 0)
    for y in range(sy0, sy1 + 1):
        for x in range(sx0, sx1 + 1):
            P = g[i][y:y + h, x:x + w]
            P = (P - P.mean()) / (P.std() + 1e-6)
            s = float((P * T).mean())
            if s > best[0]: best = (s, x, y)
    print("f%3d ncc=%.3f x=%d y=%d  (dx from template %+d, dy %+d)" % (i, best[0], best[1], best[2], best[1] - tx0, best[2] - ty0))
