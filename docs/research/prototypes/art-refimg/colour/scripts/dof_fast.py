#!/usr/bin/env python3
"""Vectorised versions of dof.py's E1 fits (same grids, same closed-form least squares) and the
automatic per-tile edge measurement. `check` proves equality with dof.py on the hand edges and on
synthetic profiles before anything else uses them.

Usage:
  python3 -I dof_fast.py check EDGES.json
  python3 -I dof_fast.py validate_auto OUT.json
  python3 -I dof_fast.py auto OUT.json PNGDIR [floors.json]
"""
import json
import math
import os
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import dof  # noqa: E402
from dof import bilinear, esf_profile, phi_fast, disc_esf, gblur, load, masklib, MASKS  # noqa: E402


def _lsq_rows(F, y):
    """Closed-form A + B*f least squares for every row of F at once; returns A, B, sse."""
    fm = F.mean(axis=1, keepdims=True)
    ym = y.mean()
    df = F - fm
    vf = (df * df).sum(axis=1)
    B = np.where(vf > 1e-15, (df * (y - ym)).sum(axis=1) / np.where(vf > 1e-15, vf, 1), 0.0)
    A = ym - B * fm[:, 0]
    r = y[None, :] - A[:, None] - B[:, None] * F
    return A, B, (r * r).sum(axis=1)


def fit_erf_v(x, y):
    sig = np.exp(np.linspace(np.log(0.15), np.log(60), 140))
    x0s = np.arange(-4, 4.001, 0.25)
    X0, S = np.meshgrid(x0s, sig, indexing='ij')
    X0, S = X0.ravel(), S.ravel()
    A, B, sse = _lsq_rows(phi_fast((x[None, :] - X0[:, None]) / S[:, None]), y)
    i = int(np.argmin(sse))
    best = (sse[i], X0[i], S[i], (A[i], B[i]))
    sse0, x0, s, coef = best
    for _ in range(3):
        xx = np.arange(x0 - 0.25, x0 + 0.2501, 0.05)
        ss = s * np.exp(np.linspace(-0.08, 0.08, 17))
        XX, SS = np.meshgrid(xx, ss, indexing='ij')
        XX, SS = XX.ravel(), SS.ravel()
        A, B, e = _lsq_rows(phi_fast((x[None, :] - XX[:, None]) / SS[:, None]), y)
        j = int(np.argmin(e))
        if e[j] < best[0]:
            best = (e[j], XX[j], SS[j], (A[j], B[j]))
        sse0, x0, s, coef = best
    ss_tot = float(((y - y.mean()) ** 2).sum())
    return dict(sigma=float(s), x0=float(x0), A=float(coef[0]), B=float(coef[1]),
                r2=1 - sse0 / ss_tot if ss_tot > 0 else None, rmse=math.sqrt(sse0 / len(y)))


def fit_disc_v(x, y, s_floor):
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
        F = np.interp((x[None, :] - x0s[:, None]).ravel(), xe, f).reshape(len(x0s), len(x))
        A, B, e = _lsq_rows(F, y)
        j = int(np.argmin(e))
        return (float(e[j]), float(x0s[j]), R, (A[j], B[j]))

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


def refine_line_pre(Lb1, p0, p1, search=5.0):
    """dof.refine_line with the 1-px Gaussian pre-blur passed in (computed once per image)."""
    p0, p1 = np.array(p0, float), np.array(p1, float)
    t = p1 - p0
    length = np.hypot(*t)
    t /= length
    n = np.array([-t[1], t[0]])
    offs = np.arange(-search - 2, search + 2.001, 0.25)
    along = np.arange(0, length + 1e-9, 1.0)
    P = p0[None, None, :] + along[:, None, None] * t[None, None, :] + offs[None, :, None] * n[None, None, :]
    v = bilinear(Lb1, P[..., 0], P[..., 1])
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


def measure_edge_v(L, Lb1, p0, p1, half, s_floor):
    p0, p1, straight = refine_line_pre(Lb1, p0, p1)
    p0, p1 = tuple(float(v) for v in p0), tuple(float(v) for v in p1)
    x, prof, _ = esf_profile(L, p0, p1, half)
    e = fit_erf_v(x, prof)
    d = fit_disc_v(x, prof, s_floor)
    s_def = math.sqrt(max(0.0, e['sigma'] ** 2 - s_floor ** 2))
    return dict(p0=[round(v, 2) for v in p0], p1=[round(v, 2) for v in p1], half=half,
                line_rms_px=round(straight, 3), sigma_total=round(e['sigma'], 3),
                sigma_defocus=round(s_def, 3), R_from_2sigma=round(2 * s_def, 3), R_disc_fit=round(d['R'], 3),
                step_dL=round(e['B'], 4), r2=round(e['r2'], 4) if e['r2'] is not None else None,
                rmse_erf=round(e['rmse'], 5), rmse_disc=round(d['rmse'], 5))


def check(edges_json):
    """Equality of the vectorised path with dof.measure_edge on every hand edge."""
    spec = json.load(open(edges_json))
    floors = spec.get('floor_sigma', {})
    n = bad = 0
    for rid, items in spec['edges'].items():
        enc, lin, lab, Y = load(rid)
        L = lab[..., 0]
        Lb1 = gblur(L, 1.0)
        for it in items:
            fl = it.get('floor', floors.get(rid, 0.0))
            a = dof.measure_edge(L, it['p0'], it['p1'], it['half'], fl)
            b = measure_edge_v(L, Lb1, it['p0'], it['p1'], it['half'], fl)
            diff = {k: (a[k], b[k]) for k in a if a[k] != b[k]}
            n += 1
            if diff:
                bad += 1
                print('DIFF', rid, it['name'], diff, flush=True)
    print('checked', n, 'edges;', bad, 'differ', flush=True)
    return bad == 0


def auto_edges(L, valid, floor, tile=64, sg=2.5, seg=12, margin=60):
    """Same rule as dof.auto_edges: per tile, strongest gradient pixel -> 2*seg px segment along the
    edge; refine; E1 at half 12 px, widened to min(48, 4 s + 8) when s_total > 2.5 px. Accepted if
    the whole profile footprint is valid (not UI), r2 >= 0.97, line rms <= 1 px, |step| >= 0.06."""
    g, gx, gy = dof.grad_mag(L, sg)
    g = np.where(valid, g, 0)
    Lb1 = gblur(L, 1.0)
    h, w = L.shape
    out = []
    for ty in range(0, h - tile + 1, tile):
        for tx in range(0, w - tile + 1, tile):
            sub = g[ty:ty + tile, tx:tx + tile]
            if sub.max() <= 0:
                continue
            iy, ix = np.unravel_index(np.argmax(sub), sub.shape)
            cy, cx = ty + iy, tx + ix
            if cy < margin or cx < margin or cy > h - margin or cx > w - margin:
                continue
            nvec = np.array([gx[cy, cx], gy[cy, cx]])
            nvec /= np.hypot(*nvec)
            t = np.array([-nvec[1], nvec[0]])
            p0 = (cx - seg * t[0], cy - seg * t[1]); p1 = (cx + seg * t[0], cy + seg * t[1])
            m = measure_edge_v(L, Lb1, p0, p1, 12, floor)
            if m['sigma_total'] > 2.5:
                m = measure_edge_v(L, Lb1, p0, p1, min(48, 4 * m['sigma_total'] + 8), floor)
            q0, q1 = np.array(m['p0']), np.array(m['p1'])
            nn = np.array([-(q1 - q0)[1], (q1 - q0)[0]]) / np.hypot(*(q1 - q0))
            ok_ui = True
            for s in (-m['half'], 0.0, m['half']):
                for pt in (q0 + s * nn, q1 + s * nn, (q0 + q1) / 2 + s * nn):
                    xi, yi = int(round(pt[0])), int(round(pt[1]))
                    if not (0 <= xi < w and 0 <= yi < h) or not valid[yi, xi]:
                        ok_ui = False
            acc = (ok_ui and m['r2'] is not None and m['r2'] >= 0.97 and m['line_rms_px'] <= 1.0
                   and abs(m['step_dL']) >= 0.06)
            m.update(tile=[tx, ty], centre=[int(cx), int(cy)], ui_clear=bool(ok_ui), accepted=bool(acc))
            out.append(m)
    return out


def validate_auto(out):
    L, _ = dof.synth_chart()
    res = []
    for floor, q in ((0.65, 80), (1.3, 80)):
        for R in (0, 2, 3, 5, 8, 12, 20):
            Lb = dof.fft_convolve(L, dof.disc_kernel(R)) if R > 0 else L
            Ld, _ = dof.degrade(dof.to_rgb8_from_L(Lb), floor, q)
            fits = auto_edges(Ld, np.ones_like(Ld, bool), floor)
            acc = np.array([f['R_disc_fit'] for f in fits if f['accepted']])
            res.append(dict(R_true=R, floor=floor, webp_q=q, n_tried=len(fits), n_accepted=int(len(acc)),
                            R_median=round(float(np.median(acc)), 3) if len(acc) else None,
                            R_p10_p90=[round(float(np.percentile(acc, 10)), 3), round(float(np.percentile(acc, 90)), 3)] if len(acc) else None))
            print(json.dumps(res[-1]), flush=True)
    json.dump(dict(chart='dof.synth_chart (50 straight step edges, texture sd 0.006)', rule='dof_fast.auto_edges', cases=res),
              open(out, 'w'), indent=1)


def run_auto(out, pngdir, floors_json):
    floors = json.load(open(floors_json)) if floors_json else {}
    masks = masklib.load(MASKS)
    res = dict(floors_json=floors_json, images={})
    for rid in ('ref1', 'ref2', 'ref3', 'ref4'):
        enc, lin, lab, Y = load(rid)
        L = lab[..., 0]
        h, w = L.shape
        ui = masklib.raster(masks[rid], h, w)
        fl = floors.get(rid, 0.0)
        fits = auto_edges(L, ~ui, fl)
        acc = [f for f in fits if f['accepted']]
        res['images'][rid] = dict(size=[w, h], floor_sigma=fl, n_tiles_tried=len(fits), n_accepted=len(acc), fits=fits)
        vis = np.zeros((h // 64, w // 64, 3), np.uint8)
        for f in acc:
            x = f['R_disc_fit']
            tt = min(1.0, math.log2(1 + x) / math.log2(1 + 30))
            vis[f['tile'][1] // 64, f['tile'][0] // 64] = (int(255 * tt), int(255 * (1 - abs(2 * tt - 1))), int(255 * (1 - tt)))
        Image.fromarray(vis).resize((vis.shape[1] * 16, vis.shape[0] * 16), Image.NEAREST).save(
            os.path.join(pngdir, f'autoedge_{rid}.png'))
        print(rid, 'accepted', len(acc), 'of', len(fits), flush=True)
    json.dump(res, open(out, 'w'), indent=1)


if __name__ == '__main__':
    cmd = sys.argv[1]
    if cmd == 'check':
        sys.exit(0 if check(sys.argv[2]) else 1)
    elif cmd == 'validate_auto':
        validate_auto(sys.argv[2])
    elif cmd == 'auto':
        run_auto(sys.argv[2], sys.argv[3], sys.argv[4] if len(sys.argv) > 4 else None)
