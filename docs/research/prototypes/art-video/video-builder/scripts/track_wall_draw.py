"""Featured n0..80: track the pen cursor (neutral grey-white) and the wall's free end while drawing.

Pen: near-neutral bright pixels (max-min < 14, max > 195); sand, bricks and foliage are warm.
Wall end: rightmost column in rows y 380..700 with >= 10 pixels that are bright now (luma > 165) and were
dark in frame 0 (luma < 125; the dark building behind), excluding pen pixels.
"""
import sys
import numpy as np
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/scripts")
import vidlib

X0, Y0, W, H = 600, 300, 1320, 640
a = vidlib.decode("featured", 0, 80, crop=(W, H, X0, Y0)).astype(np.int32)
r, g, b = a[..., 0], a[..., 1], a[..., 2]
mx = np.maximum(np.maximum(r, g), b); mn = np.minimum(np.minimum(r, g), b)
pen = ((mx - mn) < 14) & (mx > 195)
y = (2126 * r + 7152 * g + 722 * b) // 10000
ref = y[0]
prev = None
rows = []
for n in range(a.shape[0]):
    p = pen[n]
    if p.sum() >= 20:
        ys, xs = np.nonzero(p)
        tip = (int(xs[ys.argmax()]) + X0, int(ys.max()) + Y0)  # lowest pen pixel = tip
        cnt = int(p.sum())
    else:
        tip, cnt = None, int(p.sum())
    ch = (y[n] > 165) & (ref < 125) & ~p
    band = ch[380 - Y0:700 - Y0]
    colcount = band.sum(axis=0)
    cols = np.nonzero(colcount >= 10)[0]
    wall_end = int(cols.max()) + X0 if cols.size else None
    rows.append((n, tip, cnt, wall_end))
    print("n=%3d pen_tip=%s pen_px=%5d wall_end_x=%s" % (n, tip, cnt, wall_end))
np.save("/tmp/claude-0/s/285910156668/scratchpad/features/data/f_walldraw_track.npy",
        np.array([(n, t[0] if t else -1, t[1] if t else -1, c, w if w else -1) for n, t, c, w in rows]))

# Lag estimate: for each frame with both, compare wall_end_x with the pen tip x of frames n-k.
pen_x = {n: t[0] for n, t, c, w in rows if t}
wall_x = {n: w for n, t, c, w in rows if w}
for k in range(0, 6):
    errs = [abs(wall_x[n] - pen_x[n - k]) for n in wall_x if n - k in pen_x and 8 <= n <= 46]
    if errs:
        print("lag k=%d frames: mean |wall_end_x - pen_x(n-k)| = %.1f px over %d frames" % (k, np.mean(errs), len(errs)))
