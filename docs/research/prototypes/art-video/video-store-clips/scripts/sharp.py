"""Depth-of-field proxy: mean |4-neighbour Laplacian| of luma on a 3x3 grid of tiles, averaged over
frames F (every 10th frame). Higher = sharper. Usage: python3 -I sharp.py"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib
for c in range(1, 6):
    g = xlib.load(c, gray=True)[::10]
    L = np.abs(4 * g[:, 1:-1, 1:-1] - g[:, :-2, 1:-1] - g[:, 2:, 1:-1] - g[:, 1:-1, :-2] - g[:, 1:-1, 2:]).mean(axis=0)
    H, W = L.shape
    print("clip %d (rows top->bottom, cols left->right):" % c)
    for r in range(3):
        print("   " + " ".join("%5.2f" % L[r * H // 3:(r + 1) * H // 3, k * W // 3:(k + 1) * W // 3].mean() for k in range(3)))
