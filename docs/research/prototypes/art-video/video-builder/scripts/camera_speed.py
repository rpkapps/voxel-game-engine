"""Image-space camera speed by phase correlation between consecutive frames (luma, 160x90 thumbnails
from global_signals.py; Hann window). Reports |shift| in thumbnail px/frame and x12 = source px/frame.
A crane or dolly move also scales the image; phase correlation reports the dominant translation only,
so the values are a speed profile, not a camera trajectory.

usage: camera_speed.py trailer n0 n1
"""
import sys
import numpy as np

tr, n0, n1 = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
a = np.load("/tmp/claude-0/s/285910156668/scratchpad/features/data/%s_thumbs160.npy" % tr).astype(np.float64)
y = 0.2126 * a[..., 0] + 0.7152 * a[..., 1] + 0.0722 * a[..., 2]
H, W = y.shape[1:]
win = np.outer(np.hanning(H), np.hanning(W))


def shift(f0, f1):
    F0 = np.fft.fft2((f0 - f0.mean()) * win)
    F1 = np.fft.fft2((f1 - f1.mean()) * win)
    R = F0 * np.conj(F1)
    R /= np.abs(R) + 1e-9
    r = np.real(np.fft.ifft2(R))
    iy, ix = np.unravel_index(np.argmax(r), r.shape)
    # parabolic sub-pixel refinement
    def sub(c, m, p):
        d = (m - 2 * c + p)
        return 0.0 if d == 0 else 0.5 * (m - p) / d
    dy = iy + sub(r[iy, ix], r[iy - 1, ix], r[(iy + 1) % H, ix])
    dx = ix + sub(r[iy, ix], r[iy, ix - 1], r[iy, (ix + 1) % W])
    if dy > H / 2: dy -= H
    if dx > W / 2: dx -= W
    return dx, dy


sp = []
for n in range(n0, n1):
    dx, dy = shift(y[n], y[n + 1])
    sp.append((n, dx, dy, np.hypot(dx, dy)))
for n, dx, dy, s in sp[::5]:
    print("n%d dx=%+.2f dy=%+.2f |v|=%.2f thumb px/frame (%.1f src px/frame)" % (n, dx, dy, s, 12 * s))
v = np.array([s for _, _, _, s in sp])
k = int(np.argmax(v))
print("peak |v| %.2f thumb px/frame at n%d" % (v[k], sp[k][0]))
for frac in (0.5, 0.25, 0.1):
    after = [sp[i][0] for i in range(k, len(sp)) if v[i] <= frac * v[k]]
    print("first frame after peak with |v| <= %.0f %% of peak: %s" % (100 * frac, ("n%d" % after[0]) if after else "none"))
