#!/usr/bin/env python3
"""R-OI shading measurements (step 3 a-f, h) on hand-picked boxes from patches.json.
Usage: python3 -I shading.py PATCHES.json MASKS.json OUT.json
Colour maths as R-VA's stats.py (sRGB decode, OKLab 2020 matrices); Y = linear Rec.709 luminance of
the decoded display-referred values (relative, not scene luminance)."""
import hashlib, json, math, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import load, box_stats, hue_diff, gblur  # noqa: E402
import masklib  # noqa: E402

def _rf12(key):
    """Ruling R-F12 (2026-12-16): reference-frame coordinates were removed from the repository copy
    of this script. They load from a JSON file outside the repository named by $R_OI_COORDS."""
    import json as _json, os as _os
    path = _os.environ.get("R_OI_COORDS")
    if not path:
        raise SystemExit("R-F12: %s was removed from this copy; set R_OI_COORDS to the JSON file "
                         "outside the repository that holds it" % key)
    with open(path) as f:
        return _json.load(f)[key]



def filt_stats(enc, lab, Y, box, hue_keep=None, valid=None):
    x0, y0, x1, y1 = box
    p = lab[y0:y1, x0:x1].reshape(-1, 3)
    e = enc[y0:y1, x0:x1].reshape(-1, 3)
    yy = Y[y0:y1, x0:x1].ravel()
    keep = np.ones(len(p), bool)
    if valid is not None:
        keep &= valid[y0:y1, x0:x1].ravel()
    if hue_keep is not None:
        h = np.degrees(np.arctan2(p[:, 2], p[:, 1])) % 360
        keep &= (h >= hue_keep[0]) & (h < hue_keep[1])
    p, e, yy = p[keep], e[keep], yy[keep]
    L, a, b = p.mean(axis=0)
    return dict(box=list(box), hue_keep=hue_keep, n=int(keep.sum()), kept_share=round(float(keep.mean()), 3),
                rgb8=[int(round(255 * float(v))) for v in e.mean(axis=0)], Y=round(float(yy.mean()), 5),
                L=round(float(L), 4), a=round(float(a), 4), b=round(float(b), 4), C=round(float(math.hypot(a, b)), 4),
                hue=round(math.degrees(math.atan2(b, a)) % 360, 1), L_sd=round(float(p[:, 0].std()), 4))


def pair_metrics(lit, shd):
    return dict(shade_over_lit_Y=round(shd['Y'] / lit['Y'], 3), dL=round(shd['L'] - lit['L'], 4),
                da=round(shd['a'] - lit['a'], 4), db=round(shd['b'] - lit['b'], 4),
                chroma_ratio=round(shd['C'] / lit['C'], 3) if lit['C'] > 0 else None,
                hue_shift_deg=round(hue_diff(shd['hue'], lit['hue']), 1))


def tile_box(lab, cx, cy):
    best = None
    for dy in range(-3, 4):
        for dx in range(-3, 4):
            x0, y0 = cx + dx - 4, cy + dy - 2
            v = lab[y0:y0 + 5, x0:x0 + 9, 0]
            sd = float(v.std())
            if best is None or sd < best[0]:
                best = (sd, [x0, y0, x0 + 9, y0 + 5])
    return best[1]


def summarise(vals):
    v = np.array(vals)
    return dict(n=len(v), mean=round(float(v.mean()), 4), sd=round(float(v.std(ddof=1)), 4) if len(v) > 1 else None,
                p5=round(float(np.percentile(v, 5)), 4), p50=round(float(np.median(v)), 4),
                p95=round(float(np.percentile(v, 95)), 4), min=round(float(v.min()), 4), max=round(float(v.max()), 4))


def circ(h):
    h = np.radians(np.array(h))
    m = math.degrees(math.atan2(np.sin(h).mean(), np.cos(h).mean())) % 360
    d = (np.degrees(h) - m + 180) % 360 - 180
    return dict(circular_mean=round(m, 1), sd=round(float(d.std(ddof=1)), 1), p5=round(float(m + np.percentile(d, 5)), 1),
                p95=round(float(m + np.percentile(d, 95)), 1))


def group_stats(enc, lab, Y, boxes):
    st = [box_stats(enc, lab, Y, b) for b in boxes]
    return dict(items=st, L=summarise([s['L'] for s in st]), C=summarise([s['C'] for s in st]),
                hue=circ([s['hue'] for s in st]), Y=summarise([s['Y'] for s in st]),
                within_L_sd_rms=round(float(np.sqrt(np.mean([s['L_sd'] ** 2 for s in st]))), 4))


def dilate(m, r):
    out = m.copy()
    for _ in range(r):
        o = out.copy()
        o[1:] |= out[:-1]; o[:-1] |= out[1:]; o[:, 1:] |= out[:, :-1]; o[:, :-1] |= out[:, 1:]
        out = o
    return out


def foliage_ramp(enc, lab, Y, f, valid):
    x0, y0, x1, y1 = f['box']
    sub = lab[y0:y1, x0:x1]
    v = valid[y0:y1, x0:x1].copy()
    L, a, b = sub[..., 0], sub[..., 1], sub[..., 2]
    C = np.hypot(a, b); h = np.degrees(np.arctan2(b, a)) % 360
    sky = np.zeros_like(v)
    if f.get('sky'):
        s = f['sky']
        sky = (h >= s['hue'][0]) & (h < s['hue'][1]) & (C >= s['C_min'])
        if 'L_min' in s:
            sky &= L >= s['L_min']
    fol = v & ~sky
    Lf = L[fol]
    qs = np.percentile(Lf, np.arange(0, 101, 10))
    dec = []
    for i in range(10):
        sel = fol & (L >= qs[i]) & (L <= qs[i + 1])
        am, bm = float(a[sel].mean()), float(b[sel].mean())
        dec.append(dict(decile=i + 1, L_range=[round(float(qs[i]), 3), round(float(qs[i + 1]), 3)],
                        L_mean=round(float(L[sel].mean()), 4), C_median=round(float(np.median(C[sel])), 4),
                        hue_of_mean=round(math.degrees(math.atan2(bm, am)) % 360, 1), a=round(am, 4), b=round(bm, 4)))
    out = dict(id=f['id'], image=f['image'], what=f['what'], box=f['box'], n_foliage=int(fol.sum()),
               sky_share=round(float(sky[v].mean()), 4), deciles=dec,
               C_ratio_top_over_bottom_decile=round(dec[-1]['C_median'] / dec[0]['C_median'], 3),
               hue_shift_bottom_to_top_deg=round(hue_diff(dec[-1]['hue_of_mean'], dec[0]['hue_of_mean']), 1))
    if f.get('sky') and sky.sum() > 500:
        near = dilate(sky, 4) & fol
        far = fol & ~dilate(sky, 24)
        def st(m):
            am, bm = float(a[m].mean()), float(b[m].mean())
            return dict(n=int(m.sum()), L_mean=round(float(L[m].mean()), 4), L_p90=round(float(np.percentile(L[m], 90)), 4),
                        C_median=round(float(np.median(C[m])), 4), hue_of_mean=round(math.degrees(math.atan2(bm, am)) % 360, 1))
        out['silhouette_vs_interior'] = dict(edge_within_4px_of_sky=st(near), interior_over_24px_from_sky=st(far))
    return out


def sky_profile(enc, lab, Y, k, filt, valid):
    c0, c1 = k['cols']; r0, r1 = k['rows']; step = k['step']
    rows = []
    for y in range(r0, r1, step):
        p = lab[y:y + step, c0:c1].reshape(-1, 3)
        m = valid[y:y + step, c0:c1].ravel()
        h = np.degrees(np.arctan2(p[:, 2], p[:, 1])) % 360
        C = np.hypot(p[:, 1], p[:, 2])
        keep = m & (h >= filt['hue'][0]) & (h < filt['hue'][1]) & (p[:, 0] >= filt['L_min']) & (C >= filt['C_min'])
        if keep.sum() < 20:
            rows.append(dict(y=[y, y + step], n=int(keep.sum())))
            continue
        q = p[keep]
        L, a, b = q.mean(axis=0)
        rows.append(dict(y=[y, y + step], n=int(keep.sum()), L=round(float(L), 4), C=round(math.hypot(a, b), 4),
                         hue=round(math.degrees(math.atan2(b, a)) % 360, 1)))
    ok = [r for r in rows if 'L' in r]
    out = dict(id=k['id'], image=k['image'], cols=k['cols'], rows=rows)
    if len(ok) >= 2:
        top, bot = ok[0], ok[-1]
        out['top_minus_bottom'] = dict(dL=round(top['L'] - bot['L'], 4), dC=round(top['C'] - bot['C'], 4),
                                       dhue=round(hue_diff(top['hue'], bot['hue']), 1), span_px=bot['y'][0] - top['y'][0])
    return out


def emissive_ref2(enc, lab, Y, valid):
    L, a, b = lab[..., 0], lab[..., 1], lab[..., 2]
    C = np.hypot(a, b); h = np.degrees(np.arctan2(b, a)) % 360
    # warm/pink emitters against a teal field: hue outside the teal family and chroma above the field's p99
    teal = (h >= 150) & (h < 260)
    Cfield = np.percentile(C[valid & teal], 99)
    em = valid & ~teal & (C >= 0.04) & (L >= 0.30)
    core = em & (L >= 0.45)
    def st(m):
        am, bm = float(a[m].mean()), float(b[m].mean())
        return dict(n=int(m.sum()), frame_share=round(float(m.sum() / valid.sum()), 6), L_mean=round(float(L[m].mean()), 4),
                    L_p90=round(float(np.percentile(L[m], 90)), 4), C_median=round(float(np.median(C[m])), 4),
                    C_p90=round(float(np.percentile(C[m], 90)), 4), hue_of_mean=round(math.degrees(math.atan2(bm, am)) % 360, 1),
                    hue_p10_p90=[round(float(np.percentile((h[m] + 180) % 360 - 180, 10)), 1), round(float(np.percentile((h[m] + 180) % 360 - 180, 90)), 1)],
                    rgb8_mean=[int(round(255 * float(v))) for v in enc[m].mean(axis=0)])
    cb = _rf12('colour/scripts/shading.py:CASTLE_BOX')
    castle = np.zeros_like(valid); castle[cb[1]:cb[3], cb[0]:cb[2]] = True
    # threshold sensitivity of the extent (added after the independent check, CC-7)
    sens = []
    for Cmin in (0.02, 0.03, 0.04):
        for Lmin in (0.25, 0.30, 0.35):
            m = valid & ~teal & (C >= Cmin) & (L >= Lmin)
            am, bm = float(a[m].mean()), float(b[m].mean())
            sens.append(dict(C_min=Cmin, L_min=Lmin, n=int(m.sum()), frame_share=round(float(m.sum() / valid.sum()), 6),
                             hue_of_mean=round(math.degrees(math.atan2(bm, am)) % 360, 1),
                             warm_points_45_100=int((m & (h >= 45) & (h < 100) & (L >= 0.55) & (C >= 0.05)).sum())))
    return dict(threshold_sensitivity=sens,
                definition='pixels with OKLCh hue outside 150-260 deg (the teal field), C >= 0.04, L >= 0.30; core: L >= 0.45',
                field_C_p99_teal=round(float(Cfield), 4), emissive=st(em), emissive_core=st(core) if core.sum() else None,
                share_inside_castle_box=round(float((em & castle).sum() / max(1, em.sum())), 4))


def bokeh_ref2(enc, lab, Y, valid):
    """Bright soft discs in the top band (rows [removed]): local maxima of a DoG (sigma 8 minus sigma 24) of L,
    then the radius where the radial mean profile falls to half way between the peak and the local
    background (median L of the 60-80 px annulus)."""
    L = lab[..., 0]
    B = _rf12('colour/scripts/shading.py:BOKEH_ROWS')
    band = L[B['band'][0]:B['band'][1]]
    dog = gblur(band, 8) - gblur(band, 24)
    cand = []
    h, w = dog.shape
    for y in range(B['search'][0], B['search'][1]):
        for x in range(20, w - 20):
            v = dog[y, x]
            if v > 0.012 and v == dog[y - 12:y + 13, x - 12:x + 13].max():
                cand.append((v, x, y))
    cand.sort(reverse=True)
    picked = []
    for v, x, y in cand:
        if all((x - px) ** 2 + (y - py) ** 2 > 40 ** 2 for _, px, py in picked):
            picked.append((v, x, y))
    yy, xx = np.mgrid[B['profile'][0]:B['profile'][1], 0:w]
    out = []
    Lf = L[B['profile'][0]:B['profile'][1]]
    for v, x, y in picked[:40]:
        r = np.hypot(xx - x, yy - y)
        prof = [float(Lf[(r >= k) & (r < k + 1)].mean()) for k in range(0, 80)]
        bg = float(np.median(Lf[(r >= 60) & (r < 80)]))
        pk = float(np.mean(prof[0:3]))
        half = bg + 0.5 * (pk - bg)
        rad = next((k + 0.5 for k in range(3, 60) if prof[k] <= half), None)
        out.append(dict(x=x, y=y, dog=round(v, 4), peak_L=round(pk, 4), bg_L=round(bg, 4), half_max_radius_px=rad))
    rads = [o['half_max_radius_px'] for o in out if o['half_max_radius_px']]
    H = L.shape[0]
    return dict(method=bokeh_ref2.__doc__.strip(), discs=out, n=len(rads),
                radius_px=summarise(rads) if rads else None,
                radius_over_H=round(float(np.median(rads)) / H, 4) if rads else None)


def clipping(enc, lab, valid):
    e = enc[valid]
    luma = 255 * (e @ np.array([0.2126, 0.7152, 0.0722]))
    mx, mn = e.max(axis=1), e.min(axis=1)
    hist = np.histogram(luma, bins=[0, 5, 10, 16, 32, 64, 128, 192, 224, 240, 248, 252, 256])
    return dict(luma_p0_1=round(float(np.percentile(luma, 0.1)), 2), luma_p99_9=round(float(np.percentile(luma, 99.9)), 2),
                luma_min=round(float(luma.min()), 2), luma_max=round(float(luma.max()), 2),
                any_channel_255_share=round(float((mx >= 1.0).mean()), 6), all_channels_ge_250_share=round(float((mn >= 250 / 255).mean()), 6),
                any_channel_0_share=round(float((mn <= 0).mean()), 6), all_channels_le_5_share=round(float((mx <= 5 / 255).mean()), 6),
                L_p99_9=round(float(np.percentile(lab[..., 0][valid], 99.9)), 4), L_max=round(float(lab[..., 0][valid].max()), 4),
                L_p0_1=round(float(np.percentile(lab[..., 0][valid], 0.1)), 4),
                luma_hist_edges=hist[1].tolist(), luma_hist_share=[round(float(x), 5) for x in hist[0] / len(luma)],
                # highlight roll-off: chroma of the brightest pixels (desaturation toward white)
                C_median_top_0_5pct=round(float(np.median(np.hypot(lab[..., 1], lab[..., 2])[valid][lab[..., 0][valid] >= np.percentile(lab[..., 0][valid], 99.5)])), 4),
                C_median_L_70_80pct=round(float(np.median(np.hypot(lab[..., 1], lab[..., 2])[valid][(lab[..., 0][valid] >= np.percentile(lab[..., 0][valid], 70)) & (lab[..., 0][valid] < np.percentile(lab[..., 0][valid], 80))])), 4))


def water_ref3(enc, lab, Y, W, valid):
    out = {k: filt_stats(enc, lab, Y, v, valid=valid) for k, v in W.items() if k not in ('image', 'region_for_highlights')}
    x0, y0, x1, y1 = W['region_for_highlights']
    L = lab[y0:y1, x0:x1, 0]
    v = valid[y0:y1, x0:x1]
    # water pixels: blue family
    a, b = lab[y0:y1, x0:x1, 1], lab[y0:y1, x0:x1, 2]
    h = np.degrees(np.arctan2(b, a)) % 360
    water = v & (h >= 200) & (h < 280)
    loc = gblur(L, 6)
    hi = water & (L - loc >= 0.08)
    am, bm = float(a[hi].mean()) if hi.any() else 0, float(b[hi].mean()) if hi.any() else 0
    out['ripple_highlights'] = dict(region=W['region_for_highlights'], definition='blue-family water pixels (hue 200-280) at least 0.08 OKLab L above their 6-px Gaussian surround',
                                    share_of_water=round(float(hi.sum() / max(1, water.sum())), 4), n=int(hi.sum()),
                                    L_mean=round(float(L[hi].mean()), 4) if hi.any() else None,
                                    L_excess_mean=round(float((L - loc)[hi].mean()), 4) if hi.any() else None,
                                    hue_of_mean=round(math.degrees(math.atan2(bm, am)) % 360, 1) if hi.any() else None,
                                    C=round(math.hypot(am, bm), 4) if hi.any() else None)
    out['deep_vs_reflection'] = pair_metrics(out['sky_reflection_far_bank'], out['deep_centre'])
    return out


def main():
    P = json.load(open(sys.argv[1]))
    masks = masklib.load(sys.argv[2])
    cache = {}
    def get(rid):
        if rid not in cache:
            enc, lin, lab, Y = load(rid)
            h, w, _ = enc.shape
            valid = ~masklib.raster(masks[rid], h, w)
            cache.clear()
            cache[rid] = (enc, lab, Y, valid)
        return cache[rid]
    res = dict(script=os.path.abspath(__file__), script_sha256=hashlib.sha256(open(__file__, 'rb').read()).hexdigest(),
               patches=os.path.abspath(sys.argv[1]), patches_sha256=hashlib.sha256(open(sys.argv[1], 'rb').read()).hexdigest())
    # (a) pairs
    pairs = []
    for p in P['pairs']:
        if p.get('from_tiles'):
            continue
        enc, lab, Y, valid = get(p['image'])
        lit = filt_stats(enc, lab, Y, p['lit']['box'], p['lit'].get('hue_keep'), valid)
        shd = filt_stats(enc, lab, Y, p['shade']['box'], p['shade'].get('hue_keep'), valid)
        rec = dict(id=p['id'], image=p['image'], material=p['material'], lit=lit, shade=shd, **pair_metrics(lit, shd))
        if p.get('variants'):
            # box sensitivity (added after the independent check, CC-6): each variant replaces the lit and/or
            # shade box; the range spans the main pair and every variant
            vs = []
            for v in p['variants']:
                vl = filt_stats(enc, lab, Y, v['lit'], p['lit'].get('hue_keep'), valid) if 'lit' in v else lit
                vsd = filt_stats(enc, lab, Y, v['shade'], p['shade'].get('hue_keep'), valid) if 'shade' in v else shd
                vs.append(dict(lit_box=vl['box'], shade_box=vsd['box'], why=v.get('why'), **pair_metrics(vl, vsd)))
            allm = [pair_metrics(lit, shd)] + vs
            rec['variants'] = vs
            rec['range_over_variants'] = {k: [min(m[k] for m in allm), max(m[k] for m in allm)]
                                          for k in ('shade_over_lit_Y', 'db', 'chroma_ratio', 'hue_shift_deg')}
        pairs.append(rec)
    # tiles (h) and P2
    T = P['tiles']
    enc, lab, Y, valid = get(T['image'])
    tiles = {}
    for key in ('lit', 'shadow', 'lit_near_shadow'):
        boxes = [tile_box(lab, cx, cy) for cx, cy in T[key]]
        tiles[key] = group_stats(enc, lab, Y, boxes)
    # ratio from unrounded values (the first version divided two rounded values: 14.5; CC-11)
    _st = [box_stats(enc, lab, Y, tile_box(lab, cx, cy)) for cx, cy in T['lit']]
    _between = float(np.std([s_['L'] for s_ in _st], ddof=1))
    _within = float(np.sqrt(np.mean([s_['L_sd'] ** 2 for s_ in _st])))
    tiles['between_over_within_L_sd_lit'] = round(_between / _within, 2)
    tiles['between_over_within_note'] = ('between-tile L sd includes shading from roof orientation and position, so it is an upper '
                                         'bound on albedo variation; within-tile sd is a lower bound (compression smooths texture); '
                                         'per-tile L and L_sd come from box_stats (rounded to 4 decimals there)')
    m = lambda g, k: float(np.mean([s[k] for s in g['items']]))
    lit_g, sh_g = tiles['lit_near_shadow'], tiles['shadow']
    litm = dict(Y=m(lit_g, 'Y'), L=m(lit_g, 'L'), a=m(lit_g, 'a'), b=m(lit_g, 'b')); litm['C'] = math.hypot(litm['a'], litm['b']); litm['hue'] = math.degrees(math.atan2(litm['b'], litm['a'])) % 360
    shm = dict(Y=m(sh_g, 'Y'), L=m(sh_g, 'L'), a=m(sh_g, 'a'), b=m(sh_g, 'b')); shm['C'] = math.hypot(shm['a'], shm['b']); shm['hue'] = math.degrees(math.atan2(shm['b'], shm['a'])) % 360
    pairs.insert(1, dict(id='P2', image='ref1', material=[p for p in P['pairs'] if p['id'] == 'P2'][0]['material'],
                         lit={k: round(v, 4) for k, v in litm.items()}, shade={k: round(v, 4) for k, v in shm.items()},
                         n_lit=len(lit_g['items']), n_shade=len(sh_g['items']), **pair_metrics(litm, shm)))
    res['pairs'] = pairs
    res['tiles'] = tiles
    # plaster, quoins, stones
    PL = P['plaster']
    enc, lab, Y, valid = get(PL['image'])
    res['plaster_stones'] = {k: group_stats(enc, lab, Y, PL[k]) for k in ('plaster', 'quoins', 'string_course', 'exposed_stones')}
    # (b) foliage ramps
    res['foliage_ramps'] = []
    for f in P['foliage_ramps']:
        enc, lab, Y, valid = get(f['image'])
        res['foliage_ramps'].append(foliage_ramp(enc, lab, Y, f, valid))
    # (c) sky
    res['sky'] = []
    for k in P['sky']:
        enc, lab, Y, valid = get(k['image'])
        res['sky'].append(sky_profile(enc, lab, Y, k, P['sky_filter'], valid))
    # (d) aerial perspective
    res['aerial'] = []
    for a_ in P['aerial']:
        enc, lab, Y, valid = get(a_['image'])
        d = dict(id=a_['id'], image=a_['image'], what=a_['what'])
        for key in ('near', 'mid', 'far'):
            if key in a_:
                d[key] = filt_stats(enc, lab, Y, a_[key]['box'], valid=valid)
        d['far_minus_near'] = dict(dL=round(d['far']['L'] - d['near']['L'], 4), dC=round(d['far']['C'] - d['near']['C'], 4),
                                   C_ratio=round(d['far']['C'] / d['near']['C'], 3) if d['near']['C'] > 0 else None,
                                   dhue=round(hue_diff(d['far']['hue'], d['near']['hue']), 1),
                                   da=round(d['far']['a'] - d['near']['a'], 4), db=round(d['far']['b'] - d['near']['b'], 4))
        res['aerial'].append(d)
    # (e) emissive and bokeh, (f) clipping
    enc, lab, Y, valid = get('ref2')
    res['emissive_ref2'] = emissive_ref2(enc, lab, Y, valid)
    res['bokeh_ref2'] = bokeh_ref2(enc, lab, Y, valid)
    res['clipping'] = {}
    for rid in ('ref1', 'ref2', 'ref3', 'ref4'):
        enc, lab, Y, valid = get(rid)
        res['clipping'][rid] = clipping(enc, lab, valid)
    # (h) snow on foliage, water
    SF = P['snow_foliage']
    enc, lab, Y, valid = get(SF['image'])
    res['snow_foliage'] = {k: group_stats(enc, lab, Y, v) for k, v in SF.items() if k != 'image'}
    enc, lab, Y, valid = get(P['water']['image'])
    res['water_ref3'] = water_ref3(enc, lab, Y, P['water'], valid)
    json.dump(res, open(sys.argv[3], 'w'), indent=1)


if __name__ == '__main__':
    main()
