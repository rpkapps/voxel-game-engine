"""Opacity (alpha) curve of an element that appears or disappears in place.

usage: alpha_curve.py trailer n_before n_after w h x y [n_from n_to]
For pixels whose luma differs by > 40 between n_before and n_after (the element's footprint),
alpha(n) = median over those pixels of (L_n - L_before) / (L_after - L_before), for n in n_from..n_to
(default n_before..n_after). Prints alpha per frame and the 10 %, 50 %, 90 % crossing frames.
Note: pixels where a moving cursor overlaps also change; the median suppresses a small cursor.
"""
import sys
import numpy as np
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/scripts")
import vidlib

tr = sys.argv[1]
nb, na, w, h, x, y = (int(v) for v in sys.argv[2:8])
nf, nt = (int(sys.argv[8]), int(sys.argv[9])) if len(sys.argv) > 9 else (nb, na)
lo, hi = min(nb, nf), max(na, nt)
g = vidlib.decode(tr, lo, hi, crop=(w, h, x, y), gray=True).astype(np.float64)
Lb, La = g[nb - lo], g[na - lo]
d = La - Lb
m = np.abs(d) > 40
print("footprint pixels:", int(m.sum()), "of", w * h)
alphas = []
for n in range(nf, nt + 1):
    a = np.median((g[n - lo][m] - Lb[m]) / d[m])
    alphas.append((n, a))
print(" ".join("n%d:%.2f" % (n, a) for n, a in alphas))
for q in (0.1, 0.5, 0.9):
    hit = [n for n, a in alphas if a >= q]
    print("first frame alpha >= %.1f: %s" % (q, ("n%d" % hit[0]) if hit else "none"))
mx = max(alphas, key=lambda t: t[1])
print("max alpha %.2f at n%d" % (mx[1], mx[0]))
