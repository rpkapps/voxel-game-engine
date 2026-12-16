#!/usr/bin/env python3
"""Motion-compensated frame difference for the moving-camera part of the video.

Run: python3 -I cuts3.py small_96x54_all.rgb START_S END_S OUT.npz
cmad[n] = min over integer shifts (dx, dy) in [-4, 4]^2 of mean |Y'(n)[shifted] - Y'(n-1)| over the
overlapping 80x40 centre window (border of 8 px x 7 px excluded). A pure camera translation is
compensated; a cut or dissolve is not. Candidates: cmad >= 10 and >= 3x the median cmad of the
surrounding +-1 s.
"""
import sys

import numpy as np

W, H, FPS = 96, 54, 30.0


def main():
    raw = np.memmap(sys.argv[1], dtype=np.uint8, mode="r").reshape(-1, H, W, 3)
    a, b = int(float(sys.argv[2]) * FPS), min(raw.shape[0], int(float(sys.argv[3]) * FPS))
    fr = raw[a:b].astype(np.float32)
    y = 0.2126 * fr[..., 0] + 0.7152 * fr[..., 1] + 0.0722 * fr[..., 2]
    m = y.shape[0]
    cm = np.zeros(m, np.float32)
    c = y[:, 7:H - 7, 8:W - 8]
    for i in range(1, m):
        best = 1e9
        for dy in range(-4, 5):
            for dx in range(-4, 5):
                p = y[i - 1, 7 + dy:H - 7 + dy, 8 + dx:W - 8 + dx]
                v = float(np.abs(c[i] - p).mean())
                if v < best:
                    best = v
        cm[i] = best
    np.savez_compressed(sys.argv[4], cmad=cm, start=a)
    cands = []
    for i in range(1, m):
        lo, hi = max(1, i - 30), min(m, i + 31)
        med = float(np.median(np.concatenate([cm[lo:i], cm[i + 1:hi]])))
        if cm[i] >= 10 and cm[i] >= 3 * max(med, 1.0):
            cands.append((a + i, round((a + i) / FPS, 3), round(float(cm[i]), 1), round(med, 2)))
    print("cmad pct 50/90/99:", [round(float(np.percentile(cm[1:], p)), 2) for p in (50, 90, 99)])
    for cc in cands:
        print(cc)


if __name__ == "__main__":
    main()
