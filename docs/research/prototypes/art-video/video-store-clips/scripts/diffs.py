"""Frame-difference scan: mean abs diff between consecutive frames, plus first-vs-last and
best loop match (last frame vs each early frame). Usage: python3 -I diffs.py"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib

for c in range(1, 6):
    g = xlib.load(c, gray=True)
    n = len(g)
    d = np.abs(np.diff(g, axis=0)).mean(axis=(1, 2))
    med = np.median(d)
    print("clip %d: frames=%d dur=%.2fs size=%dx%d" % (c, n, n / xlib.FPS, g.shape[2], g.shape[1]))
    print("  consecutive MAD: median=%.2f max=%.2f at %d->%d; p90=%.2f" % (med, d.max(), d.argmax(), d.argmax() + 1, np.percentile(d, 90)))
    spikes = [(i, round(float(d[i]), 2)) for i in range(len(d)) if d[i] > max(4 * med, med + 8)]
    print("  spikes (>4x median and >median+8):", spikes)
    print("  MAD series:", " ".join("%.1f" % v for v in d))
    # loop check: last frame vs first frames
    fl = np.abs(g[-1] - g[0]).mean()
    best = min(((np.abs(g[-1] - g[k]).mean(), k) for k in range(0, min(n, 20))))
    print("  last-vs-first MAD=%.2f ; best last-vs-early: MAD=%.2f at frame %d" % (fl, best[0], best[1]))
