"""Camera motion estimate by phase correlation between consecutive frames.
For each pair: global (dx, dy) and the four quadrant shifts; zoom proxy = mean radial divergence
((dxR - dxL)/(cxR - cxL) + (dyB - dyT)/(cyB - cyT)) / 2  (fractional scale change per frame).
Usage: python3 -I camera.py CLIP [F0 F1]"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import numpy as np
import xlib


def pc(a, b):
    """shift (dx, dy) such that b ~= a shifted by (dx, dy); sub-pixel by parabolic fit"""
    h, w = a.shape
    win = np.outer(np.hanning(h), np.hanning(w))
    A = np.fft.fft2((a - a.mean()) * win)
    B = np.fft.fft2((b - b.mean()) * win)
    R = B * np.conj(A)
    R /= np.abs(R) + 1e-9
    r = np.real(np.fft.ifft2(R))
    iy, ix = np.unravel_index(np.argmax(r), r.shape)

    def sub(arr, i, n):
        l, c, rr = arr[(i - 1) % n], arr[i], arr[(i + 1) % n]
        d = l - 2 * c + rr
        return 0.0 if d == 0 else 0.5 * (l - rr) / d
    dy = iy + sub(r[:, ix], iy, h)
    dx = ix + sub(r[iy, :], ix, w)
    if dy > h / 2: dy -= h
    if dx > w / 2: dx -= w
    return dx, dy, float(r.max())


def main():
    c = int(sys.argv[1])
    g = xlib.load(c, gray=True)
    n = len(g)
    f0 = int(sys.argv[2]) if len(sys.argv) > 2 else 0
    f1 = int(sys.argv[3]) if len(sys.argv) > 3 else n - 1
    H, W = g.shape[1:]
    hh, hw = H // 2, W // 2
    quads = {"TL": (0, hh, 0, hw), "TR": (0, hh, hw, W), "BL": (hh, H, 0, hw), "BR": (hh, H, hw, W)}
    tot = np.zeros(2)
    print("pair  gdx   gdy  peak | TLdx TLdy TRdx TRdy BLdx BLdy BRdx BRdy | zoom%/f  cum_dx cum_dy")
    for i in range(f0, f1):
        gdx, gdy, pk = pc(g[i], g[i + 1])
        q = {}
        for k, (y0, y1, x0, x1) in quads.items():
            q[k] = pc(g[i][y0:y1, x0:x1], g[i + 1][y0:y1, x0:x1])[:2]
        zx = ((q["TR"][0] + q["BR"][0]) - (q["TL"][0] + q["BL"][0])) / 2 / hw
        zy = ((q["BL"][1] + q["BR"][1]) - (q["TL"][1] + q["TR"][1])) / 2 / hh
        tot += (gdx, gdy)
        print("%3d-%3d %5.2f %5.2f %.2f | %s | %6.3f  %6.1f %6.1f" % (
            i, i + 1, gdx, gdy, pk, " ".join("%4.1f %4.1f" % q[k] for k in ("TL", "TR", "BL", "BR")),
            100 * (zx + zy) / 2, tot[0], tot[1]))


main()
