#!/usr/bin/env python3
"""silhouette.py: scale-free silhouette roughness of an object (a tree canopy, a bush, a roof line)
against a contrasting background (sky, a lit wall). Written for the R-OI form study of the owner's
reference images (2026-12-16); meant to be re-run unchanged on our own renders, where the mask
comes from an AOV (MaterialId, foliage flag) instead of colour rules.

Run with `python3 -I silhouette.py ...`. Needs numpy and Pillow only (no SciPy, no OpenCV).

USAGE
  python3 -I silhouette.py IMAGE --roi X0 Y0 X1 Y1 --ref-length D
        ( --mask MASK.png | --bg-box BOX | --bg-hue H0,H1,CMIN,LMIN | --obj-hue H0,H1,CMIN,LMIN )
        [--obj-box BOX]
        [--exclude X0 Y0 X1 Y1]... [--set-bg X0 Y0 X1 Y1]... [--min-component N]
        [--radii f1,f2,...] [--sigma0 S] [--box-min B] [--label NAME]
        [--json OUT.json] [--overlay OUT.png] [--save-mask OUT.png]
  python3 -I silhouette.py --selftest

INPUT
  IMAGE            8-bit sRGB image (PNG, WebP, ...). ROI is X0 Y0 X1 Y1 in image pixels, X1/Y1
                   exclusive. Every pixel of the ROI gets one class: object (1), background (0)
                   or other (2: not counted, e.g. UI, an occluder, a part of the boundary that is
                   not the silhouette being measured).
  --mask           a greyscale PNG the size of IMAGE: 255 = object, 0 = background, any other
                   value = other. Use this for our renders (mask from an AOV).
  --bg-box         background = pixels whose OKLab (L, a, b) lies in "Lmin,Lmax,amin,amax,bmin,bmax"
  --bg-hue         background = OKLCh hue in [H0, H1) degrees (wraps if H0 > H1), chroma >= CMIN and
                   L >= LMIN (e.g. a blue sky: "220,290,0.03,0.45")
  --obj-box        object = pixels in this OKLab box; without it every non-background pixel is object;
                   with it, pixels in neither box are "other"
  --obj-hue        object = OKLCh hue in [H0, H1), chroma >= CMIN, L >= LMIN; everything else is
                   background (use for a coloured object on a varied background, e.g. a lit bush)
  --exclude        rectangle forced to "other" (repeatable)
  --set-bg         rectangle forced to background (repeatable; e.g. a UI icon lying in the sky)
  --min-component  4-connected object or background components smaller than N px are given to the
                   other class (default 64): removes compression specks and snowflakes in the sky
  --ref-length D   reference length in px: the clump (lobe) diameter for leaf-scale roughness, or
                   the canopy diameter. Radii are fractions of D, so results are scale-free.
  --radii          structuring-disc radii as fractions of D (default 1/32,1/16,1/8); every radius r
                   costs a 4r margin (step 3), so large radii need large ROIs
  --sigma0         Gaussian sigma (px) applied before contour extraction at every radius, to remove
                   pixel jaggies from the length estimate (default 1.0)
  --box-min        smallest box size in px for box counting (default 2); largest is D/2

METHOD
  1. Class map (mask or colour rules), then small components re-assigned (--min-component).
  2. For each radius r (px = fraction x D): the binary object X is opened (erode then dilate) and
     closed (dilate then erode) with a Euclidean disc of radius r. Opening removes protrusions
     narrower than 2r (leaves sticking out); closing fills notches narrower than 2r (gaps between
     leaves); OC = close(open(X)) removes both. A smooth shape whose boundary curvature radius is
     >= r everywhere is unchanged, so its excess is 0 (self-test).
  3. Lengths: the 0.5 iso-contour (marching squares) of Gaussian(sigma0) of each indicator, counted
     only in cells farther than 4r + 3*sigma0 + 2 px from the ROI border and from "other" pixels
     (the window W_r; the morphology cannot see past them). L0 (the unfiltered X) is counted in the
     same W_r, so each ratio compares the same part of the silhouette.
  4. Excess boundary at scale r:  E_oc(r) = L0/L_oc - 1  (all roughness finer than about 2r),
     E_open(r) = L0/L_open - 1 (protrusions), E_close(r) = L0/L_close - 1 (notches).
     Band excess between successive radii: dE_k = (1+E(r_k+1))/(1+E(r_k)) - 1, the roughness that
     lives between 2r_k and 2r_k+1: tells leaf-scale from lobe-scale roughness.
  5. Box-counting dimension of the unfiltered contour (points every 0.25 px inside W at the
     largest radius), boxes from --box-min to D/2 in powers of two, 4 grid offsets averaged;
     least-squares slope of log N vs log(1/s), with R^2. Reported, but secondary: over one or two
     octaves it is noisy (self-test tolerances show how much).

OUTPUT (JSON; also printed)
  label, image, image_sha256, roi, classes {object_px, background_px, other_px}, ref_length_px,
  sigma0, radii [{frac, px, window_cells, L0_px, L_open_px, L_close_px, L_oc_px, E_open, E_close,
  E_oc, pixel_limited}], band_excess_oc, box {sizes_px, counts, dimension, r2}, version.
  pixel_limited = true when 2r < 4 px: compression, rescaling and blur in the input dominate there.

LIMITS
  * The metric describes the counted boundary only: check the overlay (object tinted orange,
    background blue, other grey; red = unfiltered contour, green = OC contour at the largest
    radius, yellow = border of the smallest window).
  * Input blur (depth of field, motion blur, upscaling) removes fine roughness: report the pixel
    radius with every number and compare our renders at the same fractions of D AND similar px.
  * Voxel stair-steps are roughness too: a voxelised disc (D = 300 px) gives E_oc about 0.02 at
    2 px per voxel, 0.11 at 4 px and 0.19 at 8 px per voxel, at radii of 2-5 voxels (--selftest's
    calibration line), so compare leaf roughness and stair-step roughness at the radii where each
    lives.
"""
import argparse
import hashlib
import json
import math
import sys

import numpy as np
from PIL import Image, ImageDraw

VERSION = "silhouette.py 2.0 (R-OI form study, 2026-12-16)"

# OKLab, Ottosson 2020 (the matrices R-VA's stats.py uses)
M1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929],
               [0.2119034982, 0.6806995451, 0.1073969566],
               [0.0883024619, 0.2817188376, 0.6299787005]])
M2 = np.array([[0.2104542553, 0.7936177850, -0.0040720468],
               [1.9779984951, -2.4285922050, 0.4505937099],
               [0.0259040371, 0.7827717662, -0.8086757660]])


def srgb8_to_oklab(rgb8):
    c = rgb8.astype(np.float64) / 255.0
    lin = np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)
    return np.cbrt(lin @ M1.T) @ M2.T


# ---------------------------------------------------------------------------------- image ops
def gaussian(img, s):
    """Separable Gaussian (edge-replicated), radius ceil(4s)."""
    out = img.astype(np.float64)
    if s <= 0:
        return out.copy()
    r = int(math.ceil(4 * s))
    x = np.arange(-r, r + 1, dtype=np.float64)
    k = np.exp(-0.5 * (x / s) ** 2)
    k /= k.sum()
    for axis in (0, 1):
        pad = [(0, 0), (0, 0)]
        pad[axis] = (r, r)
        p = np.pad(out, pad, mode="edge")
        acc = np.zeros_like(out)
        n = out.shape[axis]
        for i in range(2 * r + 1):
            sl = [slice(None), slice(None)]
            sl[axis] = slice(i, i + n)
            acc += k[i] * p[tuple(sl)]
        out = acc
    return out


def sqdist_capped(mask, R):
    """Squared Euclidean distance (pixel centres) from each pixel to the nearest True pixel of
    `mask`, exact wherever it is <= R*R; elsewhere some value > R*R. Pixels outside the array are
    treated as False. Cost O(R * H * W)."""
    R = int(math.ceil(R))
    H, W = mask.shape
    far = R + 1
    g = np.where(mask, 0, far).astype(np.int64)
    for d in range(1, R + 1):
        if d >= H:
            break
        hit = np.zeros_like(mask)
        hit[d:] |= mask[:-d]
        hit[:-d] |= mask[d:]
        g = np.where(hit & (g > d), d, g)
    g2 = g * g
    big = far * far + 2 * far * far
    d2 = g2.copy()
    for d in range(1, R + 1):
        if d >= W:
            break
        sh = np.full_like(g2, big)
        sh[:, d:] = g2[:, :-d]
        sh2 = np.full_like(g2, big)
        sh2[:, :-d] = g2[:, d:]
        d2 = np.minimum(d2, np.minimum(sh, sh2) + d * d)
    return d2


def dilate(X, r):
    return sqdist_capped(X, r) <= r * r


def erode(X, r):
    return ~dilate(~X, r)


def opening(X, r):
    return dilate(erode(X, r), r)


def closing(X, r):
    return erode(dilate(X, r), r)


def label4(mask):
    """4-connected component labels (0 = not in mask), run-based union-find."""
    h, w = mask.shape
    parent = [0]

    def find(a):
        while parent[a] != a:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    lab = np.zeros((h, w), dtype=np.int64)
    prev = []
    for y in range(h):
        d = np.diff(np.concatenate(([0], mask[y].astype(np.int8), [0])))
        starts = np.nonzero(d == 1)[0]
        ends = np.nonzero(d == -1)[0]
        cur = []
        j = 0
        for s, e in zip(starts, ends):
            parent.append(len(parent))
            me = len(parent) - 1
            while j < len(prev) and prev[j][1] <= s:
                j += 1
            k = j
            while k < len(prev) and prev[k][0] < e:
                a, b = find(prev[k][2]), find(me)
                if a != b:
                    parent[max(a, b)] = min(a, b)
                k += 1
            cur.append((s, e, me))
            lab[y, s:e] = me
        prev = cur
    roots = np.array([find(i) for i in range(len(parent))], dtype=np.int64)
    _, inv = np.unique(roots, return_inverse=True)
    return inv[lab]


def clean_small(cls, n):
    if n <= 1:
        return cls
    cls = cls.copy()
    for c, other in ((1, 0), (0, 1)):
        lab = label4(cls == c)
        sizes = np.bincount(lab.ravel())
        small = sizes < n
        small[0] = False
        cls[small[lab] & (cls == c)] = other
    return cls


# ---------------------------------------------------------------------------------- contours
def contour_segments(f, t=0.5):
    """Marching squares on f at level t. Returns cell rows, cell cols, p0, p1 ((N,2) as x, y in
    pixel-centre coordinates). Saddles are resolved with the cell mean."""
    v00 = f[:-1, :-1]; v01 = f[:-1, 1:]; v10 = f[1:, :-1]; v11 = f[1:, 1:]
    a00 = v00 >= t; a01 = v01 >= t; a10 = v10 >= t; a11 = v11 >= t
    H, W = v00.shape
    yy, xx = np.mgrid[0:H, 0:W].astype(np.float64)

    def frac(va, vb):
        d = vb - va
        with np.errstate(divide="ignore", invalid="ignore"):
            r = np.where(d != 0, (t - va) / d, 0.5)
        return np.clip(r, 0.0, 1.0)

    ct = a00 != a01; cb = a10 != a11; cl = a00 != a10; cr = a01 != a11
    pts = [np.stack([xx + frac(v00, v01), yy], -1), np.stack([xx + frac(v10, v11), yy + 1], -1),
           np.stack([xx, yy + frac(v00, v10)], -1), np.stack([xx + 1, yy + frac(v01, v11)], -1)]
    flags = [ct, cb, cl, cr]
    n = ct.astype(np.int8) + cb + cl + cr
    Ys, Xs, P0, P1 = [], [], [], []
    two = n == 2
    ys, xs = np.nonzero(two)
    if len(ys):
        F = np.stack([fl[ys, xs] for fl in flags], 1)  # (N,4)
        order = np.argsort(~F, axis=1, kind="stable")  # True columns first
        i0, i1 = order[:, 0], order[:, 1]
        allp = np.stack([p[ys, xs] for p in pts], 1)  # (N,4,2)
        idx = np.arange(len(ys))
        Ys.append(ys); Xs.append(xs); P0.append(allp[idx, i0]); P1.append(allp[idx, i1])
    ys, xs = np.nonzero(n == 4)
    if len(ys):
        centre = (v00 + v01 + v10 + v11)[ys, xs] / 4 >= t
        diag = a00[ys, xs]
        sep = (centre & diag) | (~centre & ~diag)  # True: cut off corners 01 and 10
        pt, pb, pl, pr = (p[ys, xs] for p in pts)
        s = sep[:, None]
        Ys += [ys, ys]; Xs += [xs, xs]
        P0 += [pt, np.where(s, pl, pb)]
        P1 += [np.where(s, pr, pl), np.where(s, pb, pr)]
    if not Ys:
        return np.zeros(0, int), np.zeros(0, int), np.zeros((0, 2)), np.zeros((0, 2))
    return np.concatenate(Ys), np.concatenate(Xs), np.concatenate(P0), np.concatenate(P1)


def contour_length(X, cellwin, sigma0):
    f = gaussian(X.astype(np.float64), sigma0)
    cy, cx, p0, p1 = contour_segments(f)
    keep = cellwin[cy, cx]
    L = float(np.sqrt(((p1[keep] - p0[keep]) ** 2).sum(1)).sum())
    return L, p0[keep], p1[keep]


def box_count(p0, p1, sizes, step=0.25):
    if len(p0) == 0 or len(sizes) < 2:
        return [], float("nan"), float("nan")
    L = np.sqrt(((p1 - p0) ** 2).sum(1))
    nsub = np.maximum(1, np.ceil(L / step).astype(int))
    pts = []
    for k in range(int(nsub.max()) + 1):
        sel = k <= nsub
        tt = (k / nsub[sel])[:, None]
        pts.append(p0[sel] + (p1[sel] - p0[sel]) * tt)
    pts = np.concatenate(pts, 0)
    counts = []
    for s in sizes:
        c = []
        for ox, oy in ((0, 0), (s / 2, 0), (0, s / 2), (s / 2, s / 2)):
            b = np.floor((pts + [ox, oy]) / s).astype(np.int64)
            c.append(len(np.unique(b[:, 0] * 1000003 + b[:, 1])))
        counts.append(float(np.mean(c)))
    x = np.log(1.0 / np.asarray(sizes, float)); y = np.log(np.asarray(counts))
    A = np.vstack([x, np.ones_like(x)]).T
    sol = np.linalg.lstsq(A, y, rcond=None)[0]
    yh = A @ sol
    r2 = 1 - ((y - yh) ** 2).sum() / max(((y - y.mean()) ** 2).sum(), 1e-12)
    return counts, float(sol[0]), float(r2)


def window_for(other, margin):
    """Cells (between 4 pixel centres) farther than `margin` px from `other` and the border."""
    h, w = other.shape
    m = int(math.ceil(margin))
    bad = dilate(other, m) if other.any() else np.zeros_like(other)
    bad[:m, :] = True; bad[h - m:, :] = True; bad[:, :m] = True; bad[:, w - m:] = True
    ok = ~bad
    return ok[:-1, :-1] & ok[1:, 1:] & ok[:-1, 1:] & ok[1:, :-1]


# ---------------------------------------------------------------------------------- analysis
def analyse(cls, ref_length, radii_frac=(1 / 32, 1 / 16, 1 / 8, 1 / 4), sigma0=1.0, box_min=2.0):
    """cls: int array (1 object, 0 background, 2 other). Returns (result dict, drawing data)."""
    X = cls == 1
    other = cls == 2
    rows, draw = [], {}
    for fr in radii_frac:
        r = fr * ref_length
        margin = 4 * r + 3 * sigma0 + 2
        win = window_for(other, margin)
        L0, a0, b0 = contour_length(X, win, sigma0)
        Xo = opening(X, r); Xc = closing(X, r); Xoc = closing(Xo, r)
        Lo = contour_length(Xo, win, sigma0)[0]
        Lc = contour_length(Xc, win, sigma0)[0]
        Loc, c0, c1 = contour_length(Xoc, win, sigma0)

        def ex(a, b):
            return round(a / b - 1, 4) if b > 0 else None
        rows.append({"frac": round(fr, 6), "px": round(r, 3), "window_cells": int(win.sum()),
                     "L0_px": round(L0, 2), "L_open_px": round(Lo, 2), "L_close_px": round(Lc, 2),
                     "L_oc_px": round(Loc, 2), "E_open": ex(L0, Lo), "E_close": ex(L0, Lc),
                     "E_oc": ex(L0, Loc), "pixel_limited": bool(2 * r < 4)})
        draw[fr] = (win, (a0, b0), (c0, c1))
    band = []
    for i in range(len(rows) - 1):
        e0, e1 = rows[i]["E_oc"], rows[i + 1]["E_oc"]
        band.append(None if e0 is None or e1 is None else round((1 + e1) / (1 + e0) - 1, 4))
    # box counting on the unfiltered contour inside the largest-radius window
    win_last, (a0, b0), _ = draw[radii_frac[-1]]
    sizes = []
    s = float(box_min)
    while s <= ref_length / 2 + 1e-9:
        sizes.append(s); s *= 2
    counts, dim, r2 = box_count(a0, b0, sizes)
    res = {"classes": {"object_px": int(X.sum()), "background_px": int((cls == 0).sum()),
                       "other_px": int(other.sum())},
           "ref_length_px": float(ref_length), "sigma0": sigma0, "radii": rows,
           "band_excess_oc": band,
           "box": {"sizes_px": sizes, "counts": [round(c, 2) for c in counts],
                   "dimension": None if math.isnan(dim) else round(dim, 4),
                   "r2": None if math.isnan(r2) else round(r2, 4)},
           "version": VERSION}
    return res, draw


def classify(rgb8, a):
    lab = srgb8_to_oklab(rgb8)
    L, A, B = lab[..., 0], lab[..., 1], lab[..., 2]

    def inbox(s):
        v = [float(x) for x in s.split(",")]
        assert len(v) == 6, s
        return (L >= v[0]) & (L <= v[1]) & (A >= v[2]) & (A <= v[3]) & (B >= v[4]) & (B <= v[5])
    if a.obj_hue:
        h0, h1, cmin, lmin = [float(x) for x in a.obj_hue.split(",")]
        C = np.hypot(A, B)
        h = np.degrees(np.arctan2(B, A)) % 360
        inh = (h >= h0) & (h < h1) if h0 <= h1 else (h >= h0) | (h < h1)
        return np.where(inh & (C >= cmin) & (L >= lmin), 1, 0)
    if a.bg_box:
        bg = inbox(a.bg_box)
    else:
        h0, h1, cmin, lmin = [float(x) for x in a.bg_hue.split(",")]
        C = np.hypot(A, B)
        h = np.degrees(np.arctan2(B, A)) % 360
        inh = (h >= h0) & (h < h1) if h0 <= h1 else (h >= h0) | (h < h1)
        bg = inh & (C >= cmin) & (L >= lmin)
    cls = np.where(bg, 0, 1)
    if a.obj_box:
        cls = np.where(bg, 0, np.where(inbox(a.obj_box), 1, 2))
    return cls


def overlay(rgb8, cls, draw, radii, out, scale=1):
    base = rgb8.astype(np.float64) * 0.55
    tint = np.zeros_like(base)
    tint[cls == 1] = (255, 150, 40)
    tint[cls == 0] = (40, 110, 255)
    tint[cls == 2] = (128, 128, 128)
    im = Image.fromarray(np.clip(base + 0.45 * tint, 0, 255).astype(np.uint8))
    if scale != 1:
        im = im.resize((im.width * scale, im.height * scale), Image.NEAREST)
    d = ImageDraw.Draw(im)
    win0 = draw[radii[0]][0]
    ys, xs = np.nonzero(win0 & ~np.pad(win0, 1)[2:, 1:-1] | win0 & ~np.pad(win0, 1)[:-2, 1:-1]
                        | win0 & ~np.pad(win0, 1)[1:-1, 2:] | win0 & ~np.pad(win0, 1)[1:-1, :-2])
    for y, x in zip(ys, xs):
        d.point(((x + 1) * scale, (y + 1) * scale), fill=(255, 255, 0))
    k = (scale, scale)
    for (p0, p1), col in ((draw[radii[0]][1], (255, 30, 30)), (draw[radii[-1]][2], (40, 255, 60))):
        for a, b in zip(p0, p1):
            d.line([(a[0] * k[0] + 0.5 * scale, a[1] * k[1] + 0.5 * scale),
                    (b[0] * k[0] + 0.5 * scale, b[1] * k[1] + 0.5 * scale)], fill=col, width=1)
    im.save(out)


# ---------------------------------------------------------------------------------- self-test
def _disc(h, w, cx, cy, r):
    yy, xx = np.mgrid[0:h, 0:w]
    return (xx - cx) ** 2 + (yy - cy) ** 2 <= r * r


def selftest():
    ok = True
    out = {}

    def check(name, cond, val):
        nonlocal ok
        out[name] = val
        print(("PASS " if cond else "FAIL ") + name, val)
        ok &= bool(cond)

    # 1. EDT against brute force on a random mask
    rng = np.random.default_rng(1)
    m = rng.random((40, 50)) < 0.03
    d2 = sqdist_capped(m, 12)
    ys, xs = np.nonzero(m)
    yy, xx = np.mgrid[0:40, 0:50]
    bf = np.min((yy[..., None] - ys) ** 2 + (xx[..., None] - xs) ** 2, axis=-1)
    exact = np.all((bf > 144) | (d2 == bf)) and np.all((bf <= 144) | (d2 > 144))
    check("edt_capped_exact", exact, bool(exact))
    # 2. smooth disc: excess ~ 0 at radii below its radius
    cls = _disc(800, 800, 400, 400, 120).astype(int)
    r, _ = analyse(cls, 240, radii_frac=(1 / 32, 1 / 16, 1 / 8))
    e = [row["E_oc"] for row in r["radii"]]
    check("disc_E_oc_below_0.01", max(abs(x) for x in e) < 0.01, e)
    L0 = r["radii"][0]["L0_px"]
    check("disc_perimeter_within_1pct", abs(L0 / (2 * math.pi * 120) - 1) < 0.01,
          round(L0 / (2 * math.pi * 120), 5))
    # 3. sinusoidal edge y = A sin(2 pi x / lam): E_oc at r >> lam -> arc-length ratio - 1
    # lam 48, A 6: peak curvature radius 9.7 px. Sharper features (radius under about 3 px) are
    # under-counted by the sigma0 = 1 smoothing (lam 32, A 8: (1+E) 3 % low; measured 2026-12-16).
    lam, A = 48.0, 6.0
    H, W = 800, 1400
    yy, xx = np.mgrid[0:H, 0:W].astype(float)
    cls = (yy >= 400 + A * np.sin(2 * np.pi * xx / lam)).astype(int)
    tt = np.linspace(0, lam, 200001)
    ratio = np.trapezoid(np.sqrt(1 + (2 * np.pi * A / lam * np.cos(2 * np.pi * tt / lam)) ** 2), tt) / lam
    r, _ = analyse(cls, 256, radii_frac=(1 / 64, 1 / 4))  # r = 4 px and 64 px
    eoc = r["radii"][1]["E_oc"]
    check("sine_E_oc_large_r_vs_analytic", abs((1 + eoc) / ratio - 1) < 0.02,
          {"E_oc": eoc, "analytic": round(ratio - 1, 4)})
    check("sine_E_small_r_lt_large_r", r["radii"][0]["E_oc"] < eoc,
          [r["radii"][0]["E_oc"], eoc])
    # 4. straight edge at 30 deg: box dimension ~ 1
    cls = (yy - 400 >= np.tan(np.radians(30)) * (xx - 700)).astype(int)
    r, _ = analyse(cls, 256, radii_frac=(1 / 32,))
    check("line_box_dim_1", abs(r["box"]["dimension"] - 1) < 0.03, r["box"]["dimension"])
    check("line_E_oc_0", abs(r["radii"][0]["E_oc"]) < 0.005, r["radii"][0]["E_oc"])
    # 5. Koch snowflake (level 5): box dimension ~ log 4 / log 3 = 1.2619
    def koch(p, q, lev):
        if lev == 0:
            return [p]
        p = np.asarray(p, float); q = np.asarray(q, float)
        d = (q - p) / 3
        a = p + d; b = p + 2 * d
        rot = np.array([[0.5, -math.sqrt(3) / 2], [math.sqrt(3) / 2, 0.5]])
        c = a + rot @ d
        return koch(p, a, lev - 1) + koch(a, c, lev - 1) + koch(c, b, lev - 1) + koch(b, q, lev - 1)
    side = 729.0
    P = [np.array([100.0, 300.0]), np.array([100 + side, 300.0]),
         np.array([100 + side / 2, 300 + side * math.sqrt(3) / 2])]
    poly = []
    for i in range(3):
        poly += koch(P[i], P[(i + 1) % 3], 5)
    im = Image.new("L", (950, 1060), 0)
    ImageDraw.Draw(im).polygon([tuple(p) for p in poly], fill=255)
    cls = (np.asarray(im) > 127).astype(int)
    r, _ = analyse(cls, 512, radii_frac=(1 / 128,), box_min=4)
    check("koch_box_dim_1.26", abs(r["box"]["dimension"] - 1.2619) < 0.06,
          {"dim": r["box"]["dimension"], "r2": r["box"]["r2"], "sizes": r["box"]["sizes_px"]})
    # 6. calibration (reported, not a pass/fail): voxelised disc at p px per voxel
    cal = {}
    for p in (2, 4, 8):
        yy2, xx2 = np.mgrid[0:480, 0:480].astype(float)
        cx = (np.floor(xx2 / p) + 0.5) * p; cy = (np.floor(yy2 / p) + 0.5) * p
        cls = ((cx - 240) ** 2 + (cy - 240) ** 2 <= 150 ** 2).astype(int)
        r, _ = analyse(cls, 300, radii_frac=(1 / 64, 1 / 32, 1 / 16))
        cal[f"{p}px_per_voxel"] = {f"r={row['px']}px": row["E_oc"] for row in r["radii"]}
    out["calibration_voxelised_disc_D300"] = cal
    print("calibration (voxelised disc, D = 300 px, E_oc by radius):", cal)
    print("SELFTEST", "OK" if ok else "FAILED")
    return ok, out


# ---------------------------------------------------------------------------------- CLI
def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("image", nargs="?")
    ap.add_argument("--roi", nargs=4, type=int)
    ap.add_argument("--mask"); ap.add_argument("--bg-box"); ap.add_argument("--bg-hue")
    ap.add_argument("--obj-box")
    ap.add_argument("--obj-hue")
    ap.add_argument("--exclude", nargs=4, type=int, action="append", default=[])
    ap.add_argument("--set-bg", nargs=4, type=int, action="append", default=[])
    ap.add_argument("--min-component", type=int, default=64)
    ap.add_argument("--ref-length", type=float)
    ap.add_argument("--radii", default="0.03125,0.0625,0.125")
    ap.add_argument("--sigma0", type=float, default=1.0)
    ap.add_argument("--box-min", type=float, default=2.0)
    ap.add_argument("--label", default="")
    ap.add_argument("--json"); ap.add_argument("--overlay"); ap.add_argument("--save-mask")
    ap.add_argument("--overlay-scale", type=int, default=1)
    ap.add_argument("--selftest", action="store_true")
    a = ap.parse_args()
    if a.selftest:
        ok, out = selftest()
        if a.json:
            json.dump(out, open(a.json, "w"), indent=1)
        sys.exit(0 if ok else 1)
    if not a.image or not a.ref_length or not (a.mask or a.bg_box or a.bg_hue or a.obj_hue):
        ap.error("IMAGE, --ref-length and one of --mask/--bg-box/--bg-hue/--obj-hue are required")
    raw = open(a.image, "rb").read()
    rgb = np.asarray(Image.open(a.image).convert("RGB"))
    H, W = rgb.shape[:2]
    x0, y0, x1, y1 = a.roi if a.roi else (0, 0, W, H)
    sub = rgb[y0:y1, x0:x1]
    if a.mask:
        mk = np.asarray(Image.open(a.mask).convert("L"))[y0:y1, x0:x1]
        cls = np.where(mk == 255, 1, np.where(mk == 0, 0, 2))
    else:
        cls = classify(sub, a)
    for (ex0, ey0, ex1, ey1) in a.set_bg:
        cls[max(ey0 - y0, 0):max(ey1 - y0, 0), max(ex0 - x0, 0):max(ex1 - x0, 0)] = 0
    cls = clean_small(cls, a.min_component)
    for (ex0, ey0, ex1, ey1) in a.exclude:
        cls[max(ey0 - y0, 0):max(ey1 - y0, 0), max(ex0 - x0, 0):max(ex1 - x0, 0)] = 2
    radii = tuple(float(x) for x in a.radii.split(","))
    res, draw = analyse(cls, a.ref_length, radii, a.sigma0, a.box_min)
    res = {"label": a.label, "image": a.image, "image_sha256": hashlib.sha256(raw).hexdigest(),
           "roi": [x0, y0, x1, y1], "segmentation": {"mask": a.mask, "bg_box": a.bg_box,
           "bg_hue": a.bg_hue, "obj_box": a.obj_box, "obj_hue": a.obj_hue, "exclude": a.exclude, "set_bg": a.set_bg,
           "min_component": a.min_component}, **res}
    s = json.dumps(res, indent=1)
    print(s)
    if a.json:
        open(a.json, "w").write(s + "\n")
    if a.overlay:
        overlay(sub, cls, draw, radii, a.overlay, a.overlay_scale)
    if a.save_mask:
        Image.fromarray(np.where(cls == 1, 255, np.where(cls == 0, 0, 128)).astype(np.uint8)).save(a.save_mask)


if __name__ == "__main__":
    main()
