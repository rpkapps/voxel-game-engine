#!/usr/bin/env python3
"""Independent recomputation (check-colour) of R-OI statistics from ADR 0023 rev 3 section 3.2's
definitions. Does NOT import stats.py, refstats.py, common.py, masklib.py or shading.py.
Usage: python -I indep_stats.py OUT.json"""
import json, math, sys, hashlib
import numpy as np
from PIL import Image
sys.path.insert(0, '/tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour/scripts')
import mymask

SRC = '/tmp/claude-0/s/285910156668/scratchpad/refimg/src'
MASKS = '/tmp/claude-0/s/285910156668/scratchpad/refimg/colour/masks.json'
PATCHES = '/tmp/claude-0/s/285910156668/scratchpad/refimg/colour/patches.json'

# Ottosson (2020) "A perceptual color space for image processing": linear sRGB -> LMS -> cube root -> Lab
A = np.array([[0.4122214708, 0.5363325363, 0.0514459929],
              [0.2119034982, 0.6806995451, 0.1073969566],
              [0.0883024619, 0.2817188376, 0.6299787005]])
B = np.array([[0.2104542553, 0.7936177850, -0.0040720468],
              [1.9779984951, -2.4285922050, 0.4505937099],
              [0.0259040371, 0.7827717662, -0.8086757660]])

def decode_srgb(u8):
    c = u8.astype(np.float64) / 255.0
    lin = np.empty_like(c)
    lo = c <= 0.04045
    lin[lo] = c[lo] / 12.92
    lin[~lo] = ((c[~lo] + 0.055) / 1.055) ** 2.4
    return c, lin

def oklab(lin):
    lms = np.einsum('...j,ij->...i', lin, A)
    return np.einsum('...j,ij->...i', np.cbrt(lms), B)

def oracle():
    _, lin = decode_srgb(np.array([[255, 0, 0], [255, 255, 255]], np.uint8))
    lab = oklab(lin)
    return dict(red=[round(float(v), 5) for v in lab[0]], white=[round(float(v), 5) for v in lab[1]])

def box3(img, r, valid_edge='nearest'):
    """3-pass box blur of radius r (window 2r+1) via cumulative sums, edge = replicate."""
    out = img.astype(np.float64)
    for _ in range(3):
        for ax in (0, 1):
            p = np.pad(out, [(r + 1, r) if a == ax else (0, 0) for a in range(2)], mode='edge')
            cs = np.cumsum(p, axis=ax)
            n = out.shape[ax]
            hi = [slice(None)] * 2; lo = [slice(None)] * 2
            hi[ax] = slice(2 * r + 1, 2 * r + 1 + n); lo[ax] = slice(0, n)
            out = (cs[tuple(hi)] - cs[tuple(lo)]) / (2 * r + 1)
    return out

def dilate(m, r):
    """Chebyshev dilation by r px (square structuring element) using separable max via cumsum."""
    if r <= 0:
        return m.copy()
    f = m.astype(np.int32)
    for ax in (0, 1):
        p = np.pad(f, [(r + 1, r) if a == ax else (0, 0) for a in range(2)])
        cs = np.cumsum(p, axis=ax)
        n = f.shape[ax]
        hi = [slice(None)] * 2; lo = [slice(None)] * 2
        hi[ax] = slice(2 * r + 1, 2 * r + 1 + n); lo[ax] = slice(0, n)
        f = (cs[tuple(hi)] - cs[tuple(lo)] > 0).astype(np.int32)
    return f.astype(bool)

def stats(u8, ui):
    enc, lin = decode_srgb(u8)
    lab = oklab(lin)
    v = ~ui
    luma = 255.0 * (enc[..., 0] * 0.2126 + enc[..., 1] * 0.7152 + enc[..., 2] * 0.0722)
    L, a, b = lab[..., 0], lab[..., 1], lab[..., 2]
    C = np.hypot(a, b)
    hue = np.degrees(np.arctan2(b, a)) % 360
    Lv, av, bv, Cv, hv, yv = L[v], a[v], b[v], C[v], hue[v], luma[v]
    chrom = Cv >= 0.03
    hist = np.array([np.count_nonzero(chrom & (hv >= 30 * k) & (hv < 30 * (k + 1))) for k in range(12)], float)
    hist /= chrom.sum()
    win = [hist[k] + hist[(k + 1) % 12] + hist[(k + 2) % 12] for k in range(12)]
    p30, p70 = np.percentile(Lv, [30, 70])
    lit, shd = Lv >= p70, Lv <= p30
    g2, g16 = box3(L, 2), box3(L, 16)
    vf = ~dilate(ui, 6)
    vc = ~dilate(ui, 48)
    lc_fine = math.sqrt(float(((L - g2)[vf] ** 2).mean()))
    lc_mid = math.sqrt(float(((g2 - g16)[vc] ** 2).mean()))
    gstd = float(Lv.std())
    mx, mn = enc.max(axis=2)[v], enc.min(axis=2)[v]
    return dict(
        luma_p1=float(np.percentile(yv, 1)), luma_p50=float(np.percentile(yv, 50)), luma_p99=float(np.percentile(yv, 99)),
        chroma_p50=float(np.percentile(Cv, 50)), chroma_p99=float(np.percentile(Cv, 99)),
        chromatic_share=float(chrom.mean()),
        hue_window_90=float(max(win)), hue_window_start=int(30 * int(np.argmax(win))),
        lit_minus_shadow_b=float(bv[lit].mean() - bv[shd].mean()),
        fine_over_global=lc_fine / gstd, mid_over_fine=lc_mid / lc_fine,
        clip_white=float((mn >= 250 / 255).mean()))

def mask_to_1920(ui, W):
    """Any-coverage downscale: an output pixel is masked if any source pixel inside its footprint (plus
    one source px margin) is masked; then dilated 3 px for the resampling kernel support."""
    h, w = ui.shape
    H = round(h * W / w)
    sx, sy = w / W, h / H
    out = np.zeros((H, W), bool)
    cols = [(int(math.floor(i * sx)) - 1, int(math.ceil((i + 1) * sx)) + 1) for i in range(W)]
    rows = [(int(math.floor(j * sy)) - 1, int(math.ceil((j + 1) * sy)) + 1) for j in range(H)]
    rowany = np.zeros((H, w), bool)
    for j, (y0, y1) in enumerate(rows):
        rowany[j] = ui[max(0, y0):min(h, y1)].any(axis=0)
    for i, (x0, x1) in enumerate(cols):
        out[:, i] = rowany[:, max(0, x0):min(w, x1)].any(axis=1)
    return dilate(out, 3)

def phase(img, ui):
    small = np.asarray(img.resize((320, 180), Image.BICUBIC))
    # coverage: small px whose footprint (+2 px) touches UI
    h, w = ui.shape
    sx, sy = w / 320, h / 180
    cov = np.zeros((180, 320), bool)
    for j in range(180):
        r = ui[int(j * sy):int(math.ceil((j + 1) * sy))]
        for i in range(320):
            cov[j, i] = r[:, int(i * sx):int(math.ceil((i + 1) * sx))].any()
    bad = dilate(cov, 2)
    _, lin = decode_srgb(small)
    lab = oklab(lin)[~bad]
    C = np.hypot(lab[:, 1], lab[:, 2]); hh = np.degrees(np.arctan2(lab[:, 2], lab[:, 1])) % 360
    ch = C >= 0.03
    sh = {f'{lo}_{lo+60}': float(np.count_nonzero(ch & (hh >= lo) & (hh < lo + 60)) / ch.sum()) for lo in range(0, 360, 60)}
    full = np.asarray(img)
    _, flin = decode_srgb(full)
    flab = oklab(flin)[~ui]
    fC = np.hypot(flab[:, 1], flab[:, 2]); fh = np.degrees(np.arctan2(flab[:, 2], flab[:, 1])) % 360
    warm = (flab[:, 0] >= 0.55) & (fC >= 0.05) & (fh >= 45) & (fh < 100)
    return dict(L_p50=float(np.median(lab[:, 0])), C_p50=float(np.median(C)), shares=sh, warm_share=float(warm.mean()))

def box_mean(lab, lin, box, valid=None, hue_keep=None):
    x0, y0, x1, y1 = box
    p = lab[y0:y1, x0:x1].reshape(-1, 3)
    Y = (lin[y0:y1, x0:x1] @ np.array([0.2126, 0.7152, 0.0722])).ravel()
    k = np.ones(len(p), bool)
    if valid is not None:
        k &= valid[y0:y1, x0:x1].ravel()
    if hue_keep is not None:
        hh = np.degrees(np.arctan2(p[:, 2], p[:, 1])) % 360
        k &= (hh >= hue_keep[0]) & (hh < hue_keep[1])
    m = p[k].mean(axis=0)
    return dict(Y=float(Y[k].mean()), L=float(m[0]), a=float(m[1]), b=float(m[2]), C=float(math.hypot(m[1], m[2])),
                hue=float(math.degrees(math.atan2(m[2], m[1])) % 360), Lsd=float(p[k][:, 0].std()), n=int(k.sum()))

def pair(l, s):
    dh = (s['hue'] - l['hue'] + 180) % 360 - 180
    return dict(lit=[round(l['L'], 3), round(l['C'], 4), round(l['hue'])], shade=[round(s['L'], 3), round(s['C'], 4), round(s['hue'])],
                Yratio=round(s['Y'] / l['Y'], 3), da=round(s['a'] - l['a'], 4), db=round(s['b'] - l['b'], 4),
                Cratio=round(s['C'] / l['C'], 3), dhue=round(dh, 1))

def tile(lab, lin, cx, cy):
    best = None
    for dy in range(-3, 4):
        for dx in range(-3, 4):
            bx = [cx + dx - 4, cy + dy - 2, cx + dx + 5, cy + dy + 3]
            sd = float(lab[bx[1]:bx[3], bx[0]:bx[2], 0].std())
            if best is None or sd < best[0] - 1e-15:
                best = (sd, bx)
    return box_mean(lab, lin, best[1])

def main():
    out = dict(oracle=oracle(), images={})
    masks = json.load(open(MASKS))
    for rid in ('ref1', 'ref2', 'ref3', 'ref4'):
        img = Image.open(f'{SRC}/{rid}.webp').convert('RGB')
        u8 = np.asarray(img)
        h, w, _ = u8.shape
        ui = mymask.raster(masks[rid], h, w)
        nat = stats(u8, ui)
        img19 = img.resize((1920, round(h * 1920 / w)), Image.LANCZOS)
        ui19 = mask_to_1920(ui, 1920)
        s19 = stats(np.asarray(img19), ui19)
        out['images'][rid] = dict(native=nat, at_1920=s19, masked_share_1920=float(ui19.mean()), phase=phase(img, ui))
        print(rid, 'done', flush=True)
    # shading pairs and tiles
    P = json.load(open(PATCHES))
    cache = {}
    def get(rid):
        if rid not in cache:
            img = Image.open(f'{SRC}/{rid}.webp').convert('RGB')
            u8 = np.asarray(img); h, w, _ = u8.shape
            _, lin = decode_srgb(u8)
            cache.clear(); cache[rid] = (oklab(lin), lin, ~mymask.raster(masks[rid], h, w))
        return cache[rid]
    pairs = {}
    for p in P['pairs']:
        if p.get('from_tiles'):
            continue
        lab, lin, valid = get(p['image'])
        l = box_mean(lab, lin, p['lit']['box'], valid, p['lit'].get('hue_keep'))
        s = box_mean(lab, lin, p['shade']['box'], valid, p['shade'].get('hue_keep'))
        pairs[p['id']] = pair(l, s)
    T = P['tiles']
    lab, lin, valid = get(T['image'])
    tl = {k: [tile(lab, lin, cx, cy) for cx, cy in T[k]] for k in ('lit', 'shadow', 'lit_near_shadow')}
    Ls = np.array([t['L'] for t in tl['lit']])
    within = math.sqrt(np.mean([t['Lsd'] ** 2 for t in tl['lit']]))
    hues = np.radians([t['hue'] for t in tl['lit']])
    hm = math.degrees(math.atan2(np.sin(hues).mean(), np.cos(hues).mean())) % 360
    hd = (np.degrees(hues) - hm + 180) % 360 - 180
    tiles = dict(n=len(Ls), L_mean=float(Ls.mean()), L_sd=float(Ls.std(ddof=1)), within_L_sd_rms=within,
                 ratio=float(Ls.std(ddof=1) / within), C_mean=float(np.mean([t['C'] for t in tl['lit']])),
                 C_sd=float(np.std([t['C'] for t in tl['lit']], ddof=1)), hue_mean=hm, hue_sd=float(hd.std(ddof=1)),
                 shadow_L=float(np.mean([t['L'] for t in tl['shadow']])), shadow_C=float(np.mean([t['C'] for t in tl['shadow']])))
    def gm(lst):
        d = {k: float(np.mean([t[k] for t in lst])) for k in ('Y', 'L', 'a', 'b')}
        d['C'] = math.hypot(d['a'], d['b']); d['hue'] = math.degrees(math.atan2(d['b'], d['a'])) % 360
        return d
    pairs['P2'] = pair(gm(tl['lit_near_shadow']), gm(tl['shadow']))
    out['pairs'] = pairs
    out['tiles'] = tiles
    json.dump(out, open(sys.argv[1], 'w'), indent=1)

if __name__ == '__main__':
    main()
