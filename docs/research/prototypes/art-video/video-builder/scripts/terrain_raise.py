"""Gamescom terrain raise (n1540-1640): handle y vs castle roof-top y.
Handle: neutral bright pixels (max-min<16, max>215) in x 1000-1400, y 550-1080.
Roof top: first row from the top (y 0-500) in columns x 1000-1060 whose luma < 120 (dark roof vs bright fog/sky).
usage: terrain_raise.py n0 n1
"""
import sys
import numpy as np
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/scripts")
import vidlib
n0, n1 = int(sys.argv[1]), int(sys.argv[2])
a = vidlib.decode("gamescom", n0, n1).astype(np.int32)
hy, ry = [], []
for i in range(a.shape[0]):
    f = a[i]
    sub = f[550:1080, 1000:1400]
    mx, mn = sub.max(-1), sub.min(-1)
    m = (mx - mn < 16) & (mx > 215)
    ys = np.nonzero(m)[0]
    h = (ys.mean() + 550) if len(ys) > 30 else np.nan
    L = (2126 * f[0:500, 1000:1060, 0] + 7152 * f[0:500, 1000:1060, 1] + 722 * f[0:500, 1000:1060, 2]) // 10000
    rows = np.nonzero((L < 120).mean(1) > 0.5)[0]
    r = rows[0] if len(rows) else np.nan
    hy.append(h); ry.append(r)
    print("n%d handle_y=%s npx=%d roof_top_y=%s" % (n0 + i, "%.1f" % h if h == h else "nan", len(ys), r))
hy, ry = np.array(hy), np.array(ry, float)
ok = ~np.isnan(hy) & ~np.isnan(ry)
for k in range(-3, 6):
    # roof at n+k vs handle at n
    idx = np.nonzero(ok)[0]
    pairs = [(hy[j], ry[j + k]) for j in idx if 0 <= j + k < len(ry) and not np.isnan(ry[j + k])]
    if len(pairs) > 5:
        p = np.array(pairs); dh = np.diff(p[:, 0]); dr = np.diff(p[:, 1])
        c = np.corrcoef(dh, dr)[0, 1] if dh.std() > 0 and dr.std() > 0 else np.nan
        print("k=%d corr(d handle, d roof)=%.3f" % (k, c))
