#!/usr/bin/env python3
"""Depth-of-field blur estimators for the R-OI study, with synthetic validation.

Estimator E1 (edge-spread fit, hand-picked straight edges): profiles perpendicular to a straight edge
through two points p0, p1 are sampled (bilinear, 0.25 px step) and averaged along the edge; the mean
profile of OKLab L is fitted by least squares with (a) a Gaussian-blurred step, A + B*Phi((x-x0)/s)
(grid over x0 and s, closed-form A, B), giving s_total, and (b) a uniform-disc-blurred step convolved
with a Gaussian floor s_f, giving the disc radius R directly. The defocus-only Gaussian is
s_def = sqrt(max(0, s_total^2 - s_f^2)); a disc of radius R has a projected standard deviation of R/2,
so R ~= 2 s_def (checked on synthetic edges below).

Estimator E2 (blur map, Zhuo & Sim 2011, "Defocus map estimation from a single image", Pattern
Recognition 44(9)): at edge pixels (non-maximum-suppressed gradient maxima of OKLab L above a
threshold), the ratio of gradient magnitudes of the image and of a copy re-blurred by s0 gives
s_total = sqrt(s0^2/(R^2-1) - s_d^2), with s_d the derivative-of-Gaussian scale. Medians per tile
give a sparse map. Textured regions with edge spacing below the blur scale bias it low; it is used
for where blur sits, E1 for how much.

Usage:
  python3 -I dof.py validate OUT.json WORKDIR
  python3 -I dof.py edges EDGES.json OUT.json [floor_sigma_json]
  python3 -I dof.py map OUT.json PNGDIR
"""
import io
import json
import math
import os
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import gblur, load, linear_to_oklab, srgb_to_linear, linear_to_srgb, SRC  # noqa: E402
import masklib  # noqa: E402

MASKS = '/tmp/claude-0/s/285910156668/scratchpad/refimg/colour/masks.json'


# ---------------------------------------------------------------- kernels and convolution
def disc_kernel(R, ss=8):
    if R <= 0:
        return np.ones((1, 1))
    r = int(math.ceil(R)) + 1
    xs = (np.arange(-r * ss, (r + 1) * ss) + 0.5) / ss - 0.5
    X, Y = np.meshgrid(xs, xs)
    inside = (X ** 2 + Y ** 2 <= R * R).astype(np.float64)
    n = 2 * r + 1
    k = inside[: n * ss, : n * ss].reshape(n, ss, n, ss).mean(axis=(1, 3))
    return k / k.sum()


def fft_convolve(img, k):
    h, w = img.shape
    kh, kw = k.shape
    ph, pw = kh // 2, kw // 2
    p = np.pad(img, ((ph, ph), (pw, pw)), mode='reflect')
    H, W = p.shape[0] + kh, p.shape[1] + kw
    F = np.fft.rfft2(p, (H, W)) * np.fft.rfft2(k, (H, W))
    out = np.fft.irfft2(F, (H, W))
    return out[2 * ph: 2 * ph + h, 2 * pw: 2 * pw + w]


# ---------------------------------------------------------------- E1: edge-spread fit
def bilinear(img, xs, ys):
    h, w = img.shape
    xs = np.clip(xs, 0, w - 1.001)
    ys = np.clip(ys, 0, h - 1.001)
    x0 = np.floor(xs).astype(int)
    y0 = np.floor(ys).astype(int)
    fx, fy = xs - x0, ys - y0
    return (img[y0, x0] * (1 - fx) * (1 - fy) + img[y0, x0 + 1] * fx * (1 - fy)
            + img[y0 + 1, x0] * (1 - fx) * fy + img[y0 + 1, x0 + 1] * fx * fy)


def esf_profile(img, p0, p1, half, step=0.25):
    p0, p1 = np.array(p0, float), np.array(p1, float)
    t = p1 - p0
    length = np.hypot(*t)
    t /= length
    n = np.array([-t[1], t[0]])
    offs = np.arange(-half, half + 1e-9, step)
    along = np.arange(0, length + 1e-9, 1.0)
    P = p0[None, None, :] + along[:, None, None] * t[None, None, :] + offs[None, :, None] * n[None, None, :]
    vals = bilinear(img, P[..., 0], P[..., 1])
    return offs, vals.mean(axis=0), vals


def phi(z):
    return 0.5 * (1 + np.vectorize(math.erf)(z / math.sqrt(2)))


_ERF_TAB = None


def phi_fast(z):
    global _ERF_TAB
    if _ERF_TAB is None:
        zz = np.linspace(-8, 8, 16001)
        _ERF_TAB = (zz, phi(zz))
    return np.interp(z, *_ERF_TAB)


def disc_esf(x, R):
    if R <= 1e-6:
        return (x >= 0).astype(float)
    u = np.clip(x / R, -1, 1)
    return 0.5 + (u * np.sqrt(1 - u * u) + np.arcsin(u)) / math.pi


def _lsq(fcol, y):
    fm, ym = fcol.mean(), y.mean()
    df = fcol - fm
    vf = float((df * df).sum())
    B = float((df * (y - ym)).sum()) / vf if vf > 1e-15 else 0.0
    A = ym - B * fm
    r = y - A - B * fcol
    return (A, B), float((r * r).sum())


def fit_erf(x, y):
    best = None
    sig = np.exp(np.linspace(np.log(0.15), np.log(60), 140))
    for x0 in np.arange(-4, 4.001, 0.25):
        for s in sig:
            coef, sse = _lsq(phi_fast((x - x0) / s), y)
            if best is None or sse < best[0]:
                best = (sse, x0, s, coef)
    # refine
    sse, x0, s, coef = best
    for _ in range(3):
        for xx in np.arange(x0 - 0.25, x0 + 0.2501, 0.05):
            for ss in s * np.exp(np.linspace(-0.08, 0.08, 17)):
                c, e = _lsq(phi_fast((x - xx) / ss), y)
                if e < best[0]:
                    best = (e, xx, ss, c)
        sse, x0, s, coef = best
    ss_tot = float(((y - y.mean()) ** 2).sum())
    return dict(sigma=float(s), x0=float(x0), A=float(coef[0]), B=float(coef[1]),
                r2=1 - sse / ss_tot if ss_tot > 0 else None, rmse=math.sqrt(sse / len(y)))


def fit_disc(x, y, s_floor):
    """Disc ESF convolved with a Gaussian of s_floor (numerical, on the 0.25 px grid); the curve for
    each R is computed once and shifted by interpolation for each x0."""
    dx = x[1] - x[0]
    g = None
    if s_floor > 0:
        r = int(math.ceil(4 * s_floor / dx))
        gx = np.arange(-r, r + 1) * dx
        g = np.exp(-0.5 * (gx / s_floor) ** 2)
        g /= g.sum()
    xe = np.arange(x[0] - 40, x[-1] + 40 + 1e-9, dx)

    def curve(R):
        f = disc_esf(xe, R)
        if g is not None:
            fp = np.pad(f, (len(g) // 2, len(g) // 2), mode='edge')
            f = np.convolve(fp, g, mode='valid')
        return f

    def score(R, x0s):
        f = curve(R)
        best = None
        for x0 in x0s:
            c, e = _lsq(np.interp(x - x0, xe, f), y)
            if best is None or e < best[0]:
                best = (e, x0, R, c)
        return best

    Rs = np.concatenate([[0.0], np.exp(np.linspace(np.log(0.2), np.log(80), 150))])
    x0s = np.arange(-4, 4.001, 0.25)
    best = min((score(R, x0s) for R in Rs), key=lambda t: t[0])
    sse, x0, R, coef = best
    for RR in ([0.0] if R == 0 else R * np.exp(np.linspace(-0.06, 0.06, 13))):
        cand = score(RR, np.arange(x0 - 0.25, x0 + 0.2501, 0.05))
        if cand[0] < best[0]:
            best = cand
    sse, x0, R, coef = best
    return dict(R=float(R), x0=float(x0), rmse=math.sqrt(sse / len(y)))


def refine_line(L, p0, p1, search=5.0):
    """Locate the edge on each sample line (max |dL/dn| of a 1-px-smoothed profile within +-search px)
    and fit a straight line; returns refined p0, p1 and the rms residual of the located points."""
    p0, p1 = np.array(p0, float), np.array(p1, float)
    t = p1 - p0
    length = np.hypot(*t)
    t /= length
    n = np.array([-t[1], t[0]])
    offs = np.arange(-search - 2, search + 2.001, 0.25)
    along = np.arange(0, length + 1e-9, 1.0)
    P = p0[None, None, :] + along[:, None, None] * t[None, None, :] + offs[None, :, None] * n[None, None, :]
    v = bilinear(gblur(L, 1.0), P[..., 0], P[..., 1])
    d = np.abs(np.gradient(v, axis=1))
    inner = (offs >= -search) & (offs <= search)
    d[:, ~inner] = -1
    pos = offs[np.argmax(d, axis=1)]
    A = np.stack([np.ones_like(along), along], axis=1)
    c, *_ = np.linalg.lstsq(A, pos, rcond=None)
    resid = pos - A @ c
    q0 = p0 + c[0] * n
    q1 = p0 + length * t + (c[0] + c[1] * length) * n
    return q0, q1, float(np.sqrt((resid ** 2).mean()))


def measure_edge(L, p0, p1, half, s_floor, refine=True):
    straight = None
    if refine:
        p0, p1, straight = refine_line(L, p0, p1)
        p0, p1 = tuple(float(v) for v in p0), tuple(float(v) for v in p1)
    x, prof, _ = esf_profile(L, p0, p1, half)
    e = fit_erf(x, prof)
    d = fit_disc(x, prof, s_floor)
    s_def = math.sqrt(max(0.0, e['sigma'] ** 2 - s_floor ** 2))
    return dict(p0=[round(v, 2) for v in p0], p1=[round(v, 2) for v in p1], half=half,
                line_rms_px=None if straight is None else round(straight, 3),
                sigma_total=round(e['sigma'], 3),
                sigma_defocus=round(s_def, 3), R_from_2sigma=round(2 * s_def, 3), R_disc_fit=round(d['R'], 3),
                step_dL=round(e['B'], 4), r2=round(e['r2'], 4) if e['r2'] is not None else None,
                rmse_erf=round(e['rmse'], 5), rmse_disc=round(d['rmse'], 5))


# ---------------------------------------------------------------- E2: gradient-ratio map
def grad_mag(img, sd):
    b = gblur(img, sd)
    gy = np.zeros_like(b); gx = np.zeros_like(b)
    gy[1:-1] = (b[2:] - b[:-2]) / 2
    gx[:, 1:-1] = (b[:, 2:] - b[:, :-2]) / 2
    return np.hypot(gx, gy), gx, gy


def edge_pixels(img, sd, thresh):
    g, gx, gy = grad_mag(img, sd)
    ang = (np.degrees(np.arctan2(gy, gx)) + 180) % 180
    q = ((ang + 22.5) // 45).astype(int) % 4
    nb = {0: ((0, 1), (0, -1)), 1: ((1, 1), (-1, -1)), 2: ((1, 0), (-1, 0)), 3: ((1, -1), (-1, 1))}
    keep = np.zeros_like(g, dtype=bool)
    h, w = g.shape
    gp = np.pad(g, 1)
    for k, ((dy1, dx1), (dy2, dx2)) in nb.items():
        sel = q == k
        n1 = gp[1 + dy1:1 + dy1 + h, 1 + dx1:1 + dx1 + w]
        n2 = gp[1 + dy2:1 + dy2 + h, 1 + dx2:1 + dx2 + w]
        keep |= sel & (g >= n1) & (g >= n2)
    return keep & (g > thresh), g


def ratio_sigma(img, s0, sd, thresh):
    edges, g = edge_pixels(img, sd, thresh)
    g1, _, _ = grad_mag(gblur(img, s0), sd)
    R = g / np.maximum(g1, 1e-12)
    with np.errstate(invalid='ignore', divide='ignore'):
        s2 = s0 ** 2 / (R ** 2 - 1) - sd ** 2
    s = np.sqrt(np.clip(s2, 0, None))
    s[(R <= 1.0005) | ~edges] = np.nan
    return s, edges


def blur_map(L, valid, s0=4.0, sd=1.0, thresh=0.004, tile=64):
    s, edges = ratio_sigma(L, s0, sd, thresh)
    s[~valid] = np.nan
    h, w = L.shape
    ny, nx = h // tile, w // tile
    med = np.full((ny, nx), np.nan); cnt = np.zeros((ny, nx), int)
    for i in range(ny):
        for j in range(nx):
            v = s[i * tile:(i + 1) * tile, j * tile:(j + 1) * tile]
            v = v[np.isfinite(v)]
            cnt[i, j] = len(v)
            if len(v) >= 30:
                med[i, j] = np.median(v)
    return s, med, cnt


# ---------------------------------------------------------------- synthetic validation
def synth_chart(h=1120, w=2000, seed=7):
    """Panels with straight step edges at several angles and contrasts, plus mild texture."""
    rng = np.random.default_rng(seed)
    L = np.zeros((h, w))
    edges = []
    P = 200
    angles = [0, 8, 20, 35, 52, 70, 90, 105, 125, 160]
    k = 0
    for py in range(0, h - P + 1, P):
        for px in range(0, w - P + 1, P):
            th = math.radians(angles[k % len(angles)])
            lo, hi = [(0.35, 0.65), (0.45, 0.60), (0.25, 0.80), (0.55, 0.70)][(k // len(angles)) % 4]
            k += 1
            yy, xx = np.mgrid[py:py + P, px:px + P]
            cx, cy = px + P / 2, py + P / 2
            n = np.array([math.cos(th), math.sin(th)])
            d = (xx + 0.5 - cx) * n[0] + (yy + 0.5 - cy) * n[1]
            # 8x supersampled antialiased edge
            ss = np.zeros_like(d)
            for sy in range(4):
                for sx in range(4):
                    dd = (xx + (sx + 0.5) / 4 - cx) * n[0] + (yy + (sy + 0.5) / 4 - cy) * n[1]
                    ss += (dd >= 0)
            L[py:py + P, px:px + P] = lo + (hi - lo) * ss / 16
            t = np.array([-n[1], n[0]])
            p0 = (cx - 60 * t[0], cy - 60 * t[1]); p1 = (cx + 60 * t[0], cy + 60 * t[1])
            edges.append(dict(p0=p0, p1=p1, n=list(n), contrast=hi - lo))
    tex = gblur(rng.normal(0, 1, (h, w)), 1.5)
    L += 0.006 * tex / tex.std()
    return L, edges


def to_rgb8_from_L(L):
    """Grey OKLab L -> sRGB 8-bit (a = b = 0)."""
    lin = np.clip(L, 0, 1) ** 3
    e = linear_to_srgb(lin)
    return np.round(255 * np.clip(e, 0, 1)).astype(np.uint8)


def degrade(L8, floor_sigma, q):
    e = L8.astype(np.float64)
    if floor_sigma > 0:
        e = gblur(e, floor_sigma)
    im = Image.fromarray(np.round(np.clip(e, 0, 255)).astype(np.uint8)).convert('RGB')
    if q is not None:
        buf = io.BytesIO()
        im.save(buf, 'WEBP', quality=q)
        size = buf.tell()
        buf.seek(0)
        im = Image.open(buf).convert('RGB')
    else:
        size = None
    enc = np.asarray(im, dtype=np.float64) / 255
    lab = linear_to_oklab(srgb_to_linear(enc))
    return lab[..., 0], size


def validate(out, workdir):
    L, edges = synth_chart()
    res = dict(chart='synthetic step edges, 50 panels, 10 angles, 4 contrasts (dL 0.15-0.55), texture sd 0.006',
               cases=[])
    combos = [(0.0, None), (0.65, None), (0.65, 80), (1.3, 80), (1.3, 50)]
    for floor, q in combos:
        if True:
            for R in (0, 1, 2, 3, 5, 8, 12, 20, 30):
                Lb = fft_convolve(L, disc_kernel(R)) if R > 0 else L
                L8 = to_rgb8_from_L(Lb)
                Ld, size = degrade(L8, floor, q)
                fits = []
                for e in edges[::3]:
                    half = max(12, 3.5 * R + 8)
                    if half > 90:
                        half = 90
                    m = measure_edge(Ld, e['p0'], e['p1'], half, floor)
                    fits.append(m)
                Rd = np.array([f['R_disc_fit'] for f in fits]); R2 = np.array([f['R_from_2sigma'] for f in fits])
                # E2 on the whole chart
                s, edg = ratio_sigma(Ld, 4.0, 1.0, 0.004)
                v = s[np.isfinite(s)]
                case = dict(floor_sigma=floor, webp_q=q, bpp=None if size is None else round(8 * size / Ld.size, 3),
                            R_true=R, sigma_true_equiv=round(math.sqrt((R / 2) ** 2 + floor ** 2), 3),
                            E1_R_disc_median=round(float(np.median(Rd)), 3), E1_R_disc_p10_p90=[round(float(np.percentile(Rd, 10)), 3), round(float(np.percentile(Rd, 90)), 3)],
                            E1_R_2sigma_median=round(float(np.median(R2)), 3),
                            E1_sigma_total_median=round(float(np.median([f['sigma_total'] for f in fits])), 3),
                            E2_sigma_median=round(float(np.median(v)), 3) if len(v) else None, E2_n=int(len(v)))
                res['cases'].append(case)
                print(json.dumps(case), flush=True)
    json.dump(res, open(out, 'w'), indent=1)


def run_edges(edges_json, out):
    spec = json.load(open(edges_json))
    floors = spec.get('floor_sigma', {})
    res = dict(spec=os.path.abspath(edges_json), edges={})
    cache = {}
    for rid, items in spec['edges'].items():
        if rid not in cache:
            enc, lin, lab, Y = load(rid)
            cache = {rid: lab[..., 0]}
        L = cache[rid]
        H = L.shape[0]
        out_items = []
        for it in items:
            fl = it.get('floor', floors.get(rid, 0.0))
            m = measure_edge(L, it['p0'], it['p1'], it['half'], fl)
            m.update(name=it['name'], kind=it['kind'], floor_used=fl,
                     R_disc_over_H=round(m['R_disc_fit'] / H, 5), R_2sigma_over_H=round(m['R_from_2sigma'] / H, 5))
            out_items.append(m)
            print(rid, it['name'], m['sigma_total'], m['R_disc_fit'], m['R_from_2sigma'], m['r2'], flush=True)
        res['edges'][rid] = out_items
    json.dump(res, open(out, 'w'), indent=1)


def run_map(out, pngdir):
    masks = masklib.load(MASKS)
    res = {}
    for rid in ('ref1', 'ref2', 'ref3', 'ref4'):
        enc, lin, lab, Y = load(rid)
        L = lab[..., 0]
        h, w = L.shape
        ui = masklib.raster(masks[rid], h, w)
        near = gblur(ui.astype(float), 3) > 1e-3
        s, med, cnt = blur_map(L, ~near)
        # row bands (10 bands, as stats.py) and 3x3 regions
        bands = []
        for i in range(10):
            v = s[i * h // 10:(i + 1) * h // 10]
            v = v[np.isfinite(v)]
            bands.append(dict(rows=[i * h // 10, (i + 1) * h // 10], n=int(len(v)),
                              sigma_p25=round(float(np.percentile(v, 25)), 2) if len(v) > 50 else None,
                              sigma_median=round(float(np.median(v)), 2) if len(v) > 50 else None,
                              sigma_p75=round(float(np.percentile(v, 75)), 2) if len(v) > 50 else None))
        res[rid] = dict(size=[w, h], tile=64, tile_median_sigma=[[None if not np.isfinite(x) else round(float(x), 2) for x in row] for row in med],
                        tile_count=cnt.tolist(), row_bands=bands)
        # false-colour map for viewing (scratch)
        vis = np.zeros((med.shape[0], med.shape[1], 3), np.uint8)
        for i in range(med.shape[0]):
            for j in range(med.shape[1]):
                x = med[i, j]
                if np.isfinite(x):
                    t = min(1.0, math.log2(1 + x) / math.log2(1 + 12))
                    vis[i, j] = (int(255 * t), int(255 * (1 - abs(2 * t - 1))), int(255 * (1 - t)))
        Image.fromarray(vis).resize((med.shape[1] * 16, med.shape[0] * 16), Image.NEAREST).save(os.path.join(pngdir, f'blurmap_{rid}.png'))
        print(rid, [b['sigma_median'] for b in bands], flush=True)
    json.dump(res, open(out, 'w'), indent=1)


if __name__ == '__main__':
    cmd = sys.argv[1]
    if cmd == 'validate':
        validate(sys.argv[2], sys.argv[3])
    elif cmd == 'edges':
        run_edges(sys.argv[2], sys.argv[3])
    elif cmd == 'map':
        run_map(sys.argv[2], sys.argv[3])


# ---------------------------------------------------------------- E1 applied automatically per tile
def auto_edges(L, valid, floor, tile=64, sg=2.5, seg=12):
    """In each tile, the strongest gradient pixel (Gaussian derivative at sg) defines a 2*seg-px
    straight segment along the edge; the line is refined and E1 fitted (half 12 px, widened to
    4*s+8 px up to 48 px when the first fit is blurred). Accepted if r2 >= 0.97, line rms <= 1 px,
    |step| >= 0.06 OKLab L."""
    g, gx, gy = grad_mag(L, sg)
    g = np.where(valid, g, 0)
    h, w = L.shape
    out = []
    for ty in range(0, h - tile + 1, tile):
        for tx in range(0, w - tile + 1, tile):
            sub = g[ty:ty + tile, tx:tx + tile]
            if sub.max() <= 0:
                continue
            iy, ix = np.unravel_index(np.argmax(sub), sub.shape)
            cy, cx = ty + iy, tx + ix
            if cy < 60 or cx < 60 or cy > h - 60 or cx > w - 60:
                continue
            n = np.array([gx[cy, cx], gy[cy, cx]])
            n /= np.hypot(*n)
            t = np.array([-n[1], n[0]])
            p0 = (cx - seg * t[0], cy - seg * t[1]); p1 = (cx + seg * t[0], cy + seg * t[1])
            # every sample of the profile must be valid (not UI)
            try:
                m = measure_edge(L, p0, p1, 12, floor)
                if m['sigma_total'] > 2.5:
                    half = min(48, 4 * m['sigma_total'] + 8)
                    m = measure_edge(L, p0, p1, half, floor)
            except Exception:
                continue
            q0, q1 = np.array(m['p0']), np.array(m['p1'])
            nn = np.array([-(q1 - q0)[1], (q1 - q0)[0]]) / np.hypot(*(q1 - q0))
            ok_ui = True
            for s in (-m['half'], m['half']):
                for pt in (q0 + s * nn, q1 + s * nn, (q0 + q1) / 2 + s * nn):
                    xi, yi = int(round(pt[0])), int(round(pt[1]))
                    if not (0 <= xi < w and 0 <= yi < h) or not valid[yi, xi]:
                        ok_ui = False
            acc = ok_ui and m['r2'] is not None and m['r2'] >= 0.97 and m['line_rms_px'] <= 1.0 and abs(m['step_dL']) >= 0.06
            m.update(tile=[tx, ty], centre=[int(cx), int(cy)], accepted=bool(acc))
            out.append(m)
    return out


def run_auto(out, pngdir, floors_json):
    floors = json.load(open(floors_json)) if floors_json else {}
    masks = masklib.load(MASKS)
    res = {}
    for rid in ('ref1', 'ref2', 'ref3', 'ref4'):
        enc, lin, lab, Y = load(rid)
        L = lab[..., 0]
        h, w = L.shape
        ui = masklib.raster(masks[rid], h, w)
        fl = floors.get(rid, 0.0)
        fits = auto_edges(L, ~ui, fl)
        acc = [f for f in fits if f['accepted']]
        res[rid] = dict(size=[w, h], floor_sigma=fl, n_tiles_tried=len(fits), n_accepted=len(acc), fits=fits)
        vis = np.zeros((h // 64, w // 64, 3), np.uint8)
        for f in acc:
            x = f['R_disc_fit']
            tt = min(1.0, math.log2(1 + x) / math.log2(1 + 30))
            vis[f['tile'][1] // 64, f['tile'][0] // 64] = (int(255 * tt), int(255 * (1 - abs(2 * tt - 1))), int(255 * (1 - tt)))
        Image.fromarray(vis).resize((vis.shape[1] * 16, vis.shape[0] * 16), Image.NEAREST).save(os.path.join(pngdir, f'autoedge_{rid}.png'))
        print(rid, 'accepted', len(acc), 'of', len(fits), flush=True)
    json.dump(res, open(out, 'w'), indent=1)


def validate_auto(out):
    L, _ = synth_chart()
    res = []
    for R in (0, 3, 8, 20):
        Lb = fft_convolve(L, disc_kernel(R)) if R > 0 else L
        Ld, _ = degrade(to_rgb8_from_L(Lb), 1.3, 80)
        fits = auto_edges(Ld, np.ones_like(Ld, bool), 1.3)
        acc = [f['R_disc_fit'] for f in fits if f['accepted']]
        res.append(dict(R_true=R, floor=1.3, webp_q=80, n_tried=len(fits), n_accepted=len(acc),
                        R_median=round(float(np.median(acc)), 3) if acc else None,
                        R_p10_p90=[round(float(np.percentile(acc, 10)), 3), round(float(np.percentile(acc, 90)), 3)] if acc else None))
        print(res[-1], flush=True)
    json.dump(res, open(out, 'w'), indent=1)


if __name__ == '__main__' and sys.argv[1] in ('auto', 'validate_auto'):
    if sys.argv[1] == 'auto':
        run_auto(sys.argv[2], sys.argv[3], sys.argv[4] if len(sys.argv) > 4 else None)
    else:
        validate_auto(sys.argv[2])
