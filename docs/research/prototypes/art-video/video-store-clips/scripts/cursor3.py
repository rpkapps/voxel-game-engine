"""Clip 3: 4-way cursor. Near-white (min(RGB)>225) pixels in x 200..520, y 120..249 (the sheep at
x<200 is excluded). Reports count, centroid, horizontal and vertical extent. Usage: python3 -I cursor3.py"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib
fr = xlib.load(3)
for i in range(len(fr)):
    w = fr[i][120:250, 200:520].min(axis=2) > 225
    ys, xs = np.nonzero(w)
    if len(xs) < 5:
        print("f%3d n=%3d" % (i, len(xs))); continue
    print("f%3d n=%3d cx=%5.1f cy=%5.1f w=%2d h=%2d" % (i, len(xs), xs.mean() + 200, ys.mean() + 120, xs.max() - xs.min() + 1, ys.max() - ys.min() + 1))
