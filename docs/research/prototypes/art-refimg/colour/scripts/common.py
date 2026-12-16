"""Shared helpers for the R-OI colour study (colour maths identical to R-VA's stats.py)."""
import numpy as np
from PIL import Image

M1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929], [0.2119034982, 0.6806995451, 0.1073969566],
               [0.0883024619, 0.2817188376, 0.6299787005]])
M2 = np.array([[0.2104542553, 0.7936177850, -0.0040720468], [1.9779984951, -2.4285922050, 0.4505937099],
               [0.0259040371, 0.7827717662, -0.8086757660]])
SRC = '/tmp/claude-0/s/285910156668/scratchpad/refimg/src'


def srgb_to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def linear_to_srgb(c):
    c = np.clip(c, 0, None)
    return np.where(c <= 0.0031308, 12.92 * c, 1.055 * c ** (1 / 2.4) - 0.055)


def linear_to_oklab(rgb):
    return np.cbrt(rgb @ M1.T) @ M2.T


def oklab_to_linear(lab):
    return (lab @ np.linalg.inv(M2).T) ** 3 @ np.linalg.inv(M1).T


def load(rid):
    im = Image.open(f'{SRC}/{rid}.webp').convert('RGB')
    enc = np.asarray(im, dtype=np.float64) / 255.0
    lin = srgb_to_linear(enc)
    lab = linear_to_oklab(lin)
    Y = lin @ np.array([0.2126, 0.7152, 0.0722])
    return enc, lin, lab, Y


def gauss_kernel(sigma):
    r = max(1, int(np.ceil(3.5 * sigma)))
    x = np.arange(-r, r + 1)
    k = np.exp(-0.5 * (x / sigma) ** 2)
    return k / k.sum()


def conv1d(img, k, axis):
    r = len(k) // 2
    pad = [(0, 0)] * img.ndim
    pad[axis] = (r, r)
    p = np.pad(img, pad, mode='reflect')
    out = np.zeros_like(img, dtype=np.float64)
    n = img.shape[axis]
    for i, w in enumerate(k):
        sl = [slice(None)] * img.ndim
        sl[axis] = slice(i, i + n)
        out += w * p[tuple(sl)]
    return out


def gblur(img, sigma):
    if sigma <= 0:
        return img.astype(np.float64)
    k = gauss_kernel(sigma)
    return conv1d(conv1d(img.astype(np.float64), k, 0), k, 1)


def box_stats(enc, lab, Y, box):
    x0, y0, x1, y1 = box
    e = enc[y0:y1, x0:x1].reshape(-1, 3)
    p = lab[y0:y1, x0:x1].reshape(-1, 3)
    L, a, b = p.mean(axis=0)
    C_pix = np.hypot(p[:, 1], p[:, 2])
    return dict(box=list(box), n=int(len(p)), rgb8=[int(round(255 * float(v))) for v in e.mean(axis=0)],
                Y=round(float(Y[y0:y1, x0:x1].mean()), 5), L=round(float(L), 4), a=round(float(a), 4),
                b=round(float(b), 4), C=round(float(np.hypot(a, b)), 4),
                hue=round(float(np.degrees(np.arctan2(b, a)) % 360), 1),
                L_sd=round(float(p[:, 0].std()), 4), C_pix_median=round(float(np.median(C_pix)), 4))


def label(mask):
    """4-connected component labelling (iterative, numpy + python stack). Returns labels, count."""
    h, w = mask.shape
    lab = np.zeros((h, w), dtype=np.int32)
    n = 0
    ys, xs = np.nonzero(mask)
    for y, x in zip(ys, xs):
        if lab[y, x]:
            continue
        n += 1
        st = [(y, x)]
        lab[y, x] = n
        while st:
            cy, cx = st.pop()
            for ny, nx in ((cy + 1, cx), (cy - 1, cx), (cy, cx + 1), (cy, cx - 1)):
                if 0 <= ny < h and 0 <= nx < w and mask[ny, nx] and not lab[ny, nx]:
                    lab[ny, nx] = n
                    st.append((ny, nx))
    return lab, n


def hue_diff(h1, h0):
    return (h1 - h0 + 180.0) % 360.0 - 180.0
