#!/usr/bin/env python3
"""Palette / tone statistics for the 9 Tiny Glade Steam screenshots (style reference only).

Reproduce (from any directory; -I keeps the interpreter isolated from the screenshot folder):
    /tmp/claude-0/s/285910156668/scratchpad/art/venv/bin/python -I \
        /tmp/claude-0/s/285910156668/scratchpad/art/stats.py \
        /tmp/claude-0/s/285910156668/scratchpad/dl-steam/shots \
        /tmp/claude-0/s/285910156668/scratchpad/art/stats.json [--overlay OUTDIR]

Ruling R-F12: the UI masks, S7 thumbnail boxes, patches and shadow-edge segments are read
from the JSON file that $ART_VIDEO_COORDS names (section "art-stats/stats.py"); without it
main() stops. Importing the module for its functions needs no such file.

Environment used for the recorded numbers: Python 3.13.18, Pillow 13.0.0, numpy 2.5.5
(venv created 2026-12-16 with `pip install pillow numpy`).

Inputs are the 1920x1080 JPEGs downloaded from the Steam store page
(https://store.steampowered.com/app/2198150/Tiny_Glade/). The script records each file's SHA-256.
Images and any derived overlays are copyrighted reference material: scratch use only, never commit.

Colour maths
  * sRGB decode: IEC 61966-2-1 piecewise transfer function.
  * Luma Y' = 0.2126 R' + 0.7152 G' + 0.0722 B' on the *encoded* 8-bit values (what an image
    editor's histogram shows), 0..255.
  * OKLab / OKLCh: Bjorn Ottosson, "A perceptual color space for image processing" (2020),
    https://bottosson.github.io/posts/oklab/ (matrices copied from that post; self-tested below
    against the CSS Color 4 value for sRGB red, oklab(0.62796 0.22486 0.12585)).
  * HSV saturation S = (max - min) / max on encoded values (0 when max == 0).

Statistics (all computed over pixels NOT covered by the UI mask of that screenshot)
  * luma_pct / L_pct: percentiles 1,5,10,25,50,75,90,95,99 of Y' and of OKLab L (0..1).
  * hsv_s_pct, chroma_pct: percentiles 10,25,50,75,90,99 of HSV S and OKLCh C.
  * hue_hist: share of *chromatic* pixels (C >= 0.03) per 30-degree OKLCh hue bin, [0,30), ...
  * lit/shadow: pixels with L >= image p70 ("lit") vs L <= image p30 ("shadow"); mean OKLab a, b,
    the hue angle and chroma of the mean (a, b), and the 'warmth' index b_warm = mean b
    (OKLab b > 0 is yellowish/warm, < 0 bluish/cool). This luminance-tercile split is a proxy:
    it confounds dark albedo with shadow, so hand-picked same-material patch pairs are also
    reported (PATCHES below).
  * local contrast: three-pass box blur approximations of Gaussians, sigma ~= 2.45 px (r=2) and
    sigma ~= 16.5 px (r=16). lc_fine = RMS(L - G2.45 L), lc_mid = RMS(G2.45 L - G16.5 L),
    global = std(L); all x100 (OKLab L percent). Evaluated only where the blur footprint does
    not touch the UI mask.
  * sharpness_by_band: mean |L - G2.45 L| in 10 horizontal bands of 108 rows, normalised to
    the sharpest band (depth-of-field / tilt-shift profile; JPEG noise sets a floor).
  * clip: share of pixels with min(R,G,B) >= 250 (near-white) and max(R,G,B) <= 5 (near-black).
  * shadow_edges: 10-90 % transition widths across hand-picked cast-shadow edges (SHADOW_EDGES).
  * patches: mean sRGB8, mean linear luminance Y and OKLab of hand-picked boxes (PATCHES).
  * dominant_colours: deterministic k-means (k=6) in OKLab on a 1/16 subsample; sRGB hex + share.
"""
import hashlib
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw

_SECTION = "art-stats/stats.py"


def _coords(key):
    """Ruling R-F12: frame coordinates are kept outside the repository, in the JSON file named by
    $ART_VIDEO_COORDS, one section per script (see the READMEs of art-video and art-stats)."""
    import json
    import os
    path = os.environ.get("ART_VIDEO_COORDS")
    if not path:
        sys.exit("ruling R-F12: ART_VIDEO_COORDS is not set; %s needs %s from it" % (_SECTION, key))
    with open(path) as fh:
        sec = json.load(fh).get(_SECTION, {})
    if key not in sec:
        sys.exit("ruling R-F12: %s has no %s in section %s" % (path, key, _SECTION))
    return sec[key]

# ----------------------------------------------------------------------------------------------
# Screenshot catalogue, in Steam store page order. Masks are [x0, y0, x1, y1) boxes in 1920x1080
# pixel coordinates, chosen by eye on gridded crops and padded by a few pixels. Ruling R-F12: the
# boxes are not in the repository; _load_coords() reads them (SHOT_MASKS, whose entries may name
# TOOLBAR_BUILD, ROTATE_ARROWS or TOPRIGHT_ICONS) from the file that $ART_VIDEO_COORDS names.
#   S1: brightness/contrast/saturation sliders, photo-mode toolbar, sun and compass dials, lock icon
#   S2: TOOLBAR_BUILD (build-mode toolbar, 11 square buttons), ROTATE_ARROWS (camera rotate
#       arrows), settings gear, heart + hand cursor
#   S3: TOOLBAR_BUILD, ROTATE_ARROWS, TOPRIGHT_ICONS (feedback + settings icons and "v1.7.9" text),
#       building gizmo (arrows, dashed box, handles), gizmo dashed vertical guide
#   S4: TOPRIGHT_ICONS, colour wheel + window selection frame
#   S8: photo-mode toolbar, photo-mode sub-toolbar, four viewfinder corners
# ----------------------------------------------------------------------------------------------
SHOTS = [
    dict(id='S1', file='ss_83248b45f1431127f94ab7bcfc246e5efb26848e.1920x1080.jpg',
         label='winter castle on snowy rock, frozen lake, photo mode', mask=None),
    dict(id='S2', file='ss_1a98b0d5e8111f100b3ececda8f682333337e3cb.1920x1080.jpg',
         label='daylight forest glade, ruined chapel on rock outcrop, sheep', mask=None),
    dict(id='S3', file='ss_6a8c7a510715796a659bd9fd828cc02cf73e11de.1920x1080.jpg',
         label='autumn, half-timbered house on stone platform, build gizmo', mask=None),
    dict(id='S4', file='ss_c9086858afd32f9c2bd49c164ddc2494af1e7f31.1920x1080.jpg',
         label='night cottage, lantern, fireflies, colour picker', mask=None),
    dict(id='S5', file='ss_ed5a338f98da1acd76d232e581e7ca0c2e088958.1920x1080.jpg',
         label='night town, canal, tilt-shift', mask=[]),
    dict(id='S6', file='ss_533b0699cd1d6692cfa332f234ce03a36c547480.1920x1080.jpg',
         label='dusk castle on rocks over lake, pink-violet sky', mask=[]),
    dict(id='S7', file='ss_6dd1a3c571d91d81ee60cda2f21a553dc8fc6e70.1920x1080.jpg',
         label='photo-mode filter gallery (8 graded thumbnails of one scene)',
         mask='ALL_BUT_THUMBS'),
    dict(id='S8', file='ss_ed8d49e1bdc02b0c8caadb66e06b6d6ad6218c1f.1920x1080.jpg',
         label='daylight town aerial, tilt-shift, chimney smoke, photo mode', mask=None),
    dict(id='S9', file='ss_2ec8d6fd1be5aa321e0b82ae33f8a766db94535b.1920x1080.jpg',
         label='night street level (first-person height), moonlit blue, lanterns', mask=[]),
]

# S7 thumbnail boxes (inset 8 px from the visible thumbnail edges to drop borders/selection frame),
# built by _load_coords() from THUMB_X and THUMB_Y.
THUMBS = None

# Same-material patch pairs, sunlit vs shadowed (or lamp-lit vs moon-lit), [x0, y0, x1, y1).
# Picked by eye on gridded crops; each pair is the same surface type so the colour difference is
# (mostly) illumination, not albedo. _load_coords() reads the named boxes per shot: S2 stone wall
# and meadow grass, sunlit and in shade; S3 and S8 paving sunlit and in shade; S1 ochre plaster
# sunlit and in shade; S9 stone lit by lantern and moonlit; S4 plaster lit by lantern and moonlit;
# S6 (aerial perspective: no same-material pair; colour convergence check) distant hill, sky near
# horizon, sky high.
PATCHES = None

# Cast-shadow edges for penumbra width: vertical luminance profiles (x, y_start, y_end), 5-px-wide
# column average of linear luminance Y. The segment must start on one plateau (shadow or lit) and end
# on the other; plateau levels = mean of the first / last 6 samples. Width = distance between the
# 10 % and 90 % crossings of the 3-px-smoothed profile. Picked by eye on zoomed crops:
#   S8: a building's cast shadow on the paved square (occluder not in view; edge runs ~24 deg from
#       horizontal, so vertical widths are ~1.1x the perpendicular width).
#   S3: shadow band (~20 px wide) cast on paving by a timber post (~38 px wide on screen); upper and
#       lower edges at increasing distance from the post's base.
# Segment starts were moved off paving-joint highlights/grooves after inspecting per-pixel profiles
# (a joint crossing the 10 % threshold early would inflate the width). _load_coords() reads the
# segments (4 in S8, 6 in S3).
SHADOW_EDGES = None


def _load_coords():
    """Fill in the frame coordinates that ruling R-F12 keeps out of the repository."""
    global THUMBS, PATCHES, SHADOW_EDGES
    masks = _coords('SHOT_MASKS')
    for shot in SHOTS:
        if shot['mask'] is None:
            shot['mask'] = [_coords(b) if isinstance(b, str) else b for b in masks[shot['id']]]
    thumb_x = [tuple(v) for v in _coords('THUMB_X')]
    thumb_y = [tuple(v) for v in _coords('THUMB_Y')]
    THUMBS = [[x0 + 8, y0 + 8, x1 - 8, y1 - 8] for (y0, y1) in thumb_y for (x0, x1) in thumb_x]
    PATCHES = {k: [(name, box) for name, box in v] for k, v in _coords('PATCHES').items()}
    SHADOW_EDGES = {k: [tuple(e) for e in v] for k, v in _coords('SHADOW_EDGES').items()}


# ----------------------------------------------------------------------------------------------
M1 = np.array([[0.4122214708, 0.5363325363, 0.0514459929],
               [0.2119034982, 0.6806995451, 0.1073969566],
               [0.0883024619, 0.2817188376, 0.6299787005]])
M2 = np.array([[0.2104542553, 0.7936177850, -0.0040720468],
               [1.9779984951, -2.4285922050, 0.4505937099],
               [0.0259040371, 0.7827717662, -0.8086757660]])


def srgb_to_linear(c):
    return np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)


def linear_to_oklab(rgb):
    lms = rgb @ M1.T
    return np.cbrt(lms) @ M2.T


def selftest():
    red = linear_to_oklab(np.array([[1.0, 0.0, 0.0]]))[0]
    assert np.allclose(red, [0.62796, 0.22486, 0.12585], atol=2e-4), red
    white = linear_to_oklab(np.array([[1.0, 1.0, 1.0]]))[0]
    assert np.allclose(white, [1.0, 0.0, 0.0], atol=2e-4), white
    assert abs(srgb_to_linear(np.array(0.5)) - 0.21404) < 1e-4


def box_blur(img, r, passes=3):
    """Separable box blur with edge clamping via cumulative sums; `passes` passes ~ Gaussian."""
    out = img.astype(np.float64)
    for _ in range(passes):
        for axis in (0, 1):
            pad = [(0, 0)] * out.ndim
            pad[axis] = (r + 1, r)
            p = np.pad(out, pad, mode='edge')
            cs = np.cumsum(p, axis=axis)
            n = out.shape[axis]
            hi = np.take(cs, np.arange(2 * r + 1, 2 * r + 1 + n), axis=axis)
            lo = np.take(cs, np.arange(0, n), axis=axis)
            out = (hi - lo) / (2 * r + 1)
    return out


def build_mask(shot, h, w):
    """True = UI (excluded)."""
    m = np.zeros((h, w), dtype=bool)
    if shot['mask'] == 'ALL_BUT_THUMBS':
        m[:] = True
        for x0, y0, x1, y1 in THUMBS:
            m[y0:y1, x0:x1] = False
        return m
    for x0, y0, x1, y1 in shot['mask']:
        m[y0:y1, x0:x1] = True
    return m


def pct(v, ps):
    return {f'p{p}': round(float(x), 4) for p, x in zip(ps, np.percentile(v, ps))}


def region_stats(enc, lab, valid):
    """enc: HxWx3 encoded 0..1; lab: HxWx3 OKLab; valid: HxW bool."""
    e = enc[valid]
    L, a, b = lab[..., 0][valid], lab[..., 1][valid], lab[..., 2][valid]
    luma = 255.0 * (0.2126 * e[:, 0] + 0.7152 * e[:, 1] + 0.0722 * e[:, 2])
    mx, mn = e.max(axis=1), e.min(axis=1)
    hsv_s = np.where(mx > 0, (mx - mn) / np.maximum(mx, 1e-12), 0.0)
    C = np.hypot(a, b)
    hue = np.degrees(np.arctan2(b, a)) % 360.0
    chroma_ok = C >= 0.03
    hist, _ = np.histogram(hue[chroma_ok], bins=12, range=(0, 360))
    hist = hist / max(1, chroma_ok.sum())
    p30, p70 = np.percentile(L, [30, 70])

    def group(sel):
        ma, mb = float(a[sel].mean()), float(b[sel].mean())
        return dict(n=int(sel.sum()), mean_L=round(float(L[sel].mean()), 4), mean_a=round(ma, 4),
                    mean_b=round(mb, 4), hue_of_mean=round(float(np.degrees(np.arctan2(mb, ma)) % 360), 1),
                    chroma_of_mean=round(float(np.hypot(ma, mb)), 4),
                    median_C=round(float(np.median(C[sel])), 4))
    lit, shd = group(L >= p70), group(L <= p30)
    return dict(
        n_pixels=int(valid.sum()),
        luma_pct=pct(luma, [1, 5, 10, 25, 50, 75, 90, 95, 99]),
        L_pct=pct(L, [1, 5, 10, 25, 50, 75, 90, 95, 99]),
        hsv_s_pct=pct(hsv_s, [10, 25, 50, 75, 90, 99]),
        chroma_pct=pct(C, [10, 25, 50, 75, 90, 99]),
        chromatic_share=round(float(chroma_ok.mean()), 4),
        hue_hist_30deg=[round(float(x), 4) for x in hist],
        mean_lab=[round(float(L.mean()), 4), round(float(a.mean()), 4), round(float(b.mean()), 4)],
        lit=lit, shadow=shd,
        lit_minus_shadow_b=round(lit['mean_b'] - shd['mean_b'], 4),
        lit_minus_shadow_a=round(lit['mean_a'] - shd['mean_a'], 4),
        clip_white=round(float((mn >= 250 / 255).mean()), 5),
        clip_black=round(float((mx <= 5 / 255).mean()), 5),
    )


def contrast_stats(lab, uimask):
    L = lab[..., 0]
    g_f = box_blur(L, 2)
    g_c = box_blur(L, 16)
    # exclude pixels whose blur footprint touches UI: dilate by 3r (3 passes of radius r)
    near_ui_f = box_blur(uimask.astype(np.float64), 6, passes=1) > 0
    near_ui_c = box_blur(uimask.astype(np.float64), 48, passes=1) > 0
    vf, vc = ~near_ui_f, ~near_ui_c
    hp = np.abs(L - g_f)
    bands = []
    h = L.shape[0]
    for i in range(10):
        sl = slice(i * h // 10, (i + 1) * h // 10)
        sel = vf[sl]
        bands.append(float(hp[sl][sel].mean()) if sel.any() else float('nan'))
    mxb = np.nanmax(bands)
    return dict(
        lc_fine=round(100 * float(np.sqrt(((L - g_f)[vf] ** 2).mean())), 3),
        lc_mid=round(100 * float(np.sqrt(((g_f - g_c)[vc] ** 2).mean())), 3),
        global_std=round(100 * float(L[~uimask].std()), 3),
        sharpness_by_band=[round(x / mxb, 3) if x == x else None for x in bands],
    )


def dominant_colours(lab, valid, k=6, iters=25):
    """Deterministic k-means in OKLab on every 4th pixel (rows and columns) of the valid region.
    Init: the pixels at OKLab-L quantiles (2i+1)/(2k). Returns clusters sorted by share, as sRGB hex."""
    sub = lab[::4, ::4][valid[::4, ::4]]
    order = np.argsort(sub[:, 0], kind='stable')
    cent = sub[order[[int((2 * i + 1) * len(sub) / (2 * k)) for i in range(k)]]].copy()
    for _ in range(iters):
        d = ((sub[:, None, :] - cent[None, :, :]) ** 2).sum(axis=2)
        lab_idx = d.argmin(axis=1)
        for j in range(k):
            sel = lab_idx == j
            if sel.any():
                cent[j] = sub[sel].mean(axis=0)
    share = np.bincount(lab_idx, minlength=k) / len(sub)
    # OKLab -> linear sRGB -> encoded hex
    lms_ = cent @ np.linalg.inv(M2).T
    lin = (lms_ ** 3) @ np.linalg.inv(M1).T
    lin = np.clip(lin, 0, 1)
    enc = np.where(lin <= 0.0031308, 12.92 * lin, 1.055 * lin ** (1 / 2.4) - 0.055)
    out = []
    for j in np.argsort(-share, kind='stable'):
        r, g, b = (np.round(255 * enc[j])).astype(int)
        L, a, bb = cent[j]
        out.append(dict(hex=f'#{r:02x}{g:02x}{b:02x}', share=round(float(share[j]), 3), L=round(float(L), 3),
                        C=round(float(np.hypot(a, bb)), 3), hue=round(float(np.degrees(np.arctan2(bb, a)) % 360), 0)))
    return out


def shadow_edge_widths(lin_y, edges):
    out = []
    for x, ya, yb in edges:
        prof = lin_y[ya:yb, x - 2:x + 3].mean(axis=1)
        sm = np.convolve(np.pad(prof, 1, mode='edge'), np.ones(3) / 3, mode='valid')
        lo, hi = float(prof[:6].mean()), float(prof[-6:].mean())
        t10, t90 = lo + 0.1 * (hi - lo), lo + 0.9 * (hi - lo)
        rising = hi > lo
        def cross(t):
            for i, v in enumerate(sm):
                if (v >= t) if rising else (v <= t):
                    return i
            return None
        i10, i90 = cross(t10), cross(t90)
        out.append(dict(x=x, y=[ya, yb], start_level=round(lo, 4), end_level=round(hi, 4),
                        lit_to_shadow_ratio=round(max(lo, hi) / max(1e-6, min(lo, hi)), 2),
                        width_10_90_px=None if i10 is None or i90 is None else abs(i90 - i10)))
    return out


def patch_stats(enc, lab, box):
    x0, y0, x1, y1 = box
    e = enc[y0:y1, x0:x1].reshape(-1, 3)
    p = lab[y0:y1, x0:x1].reshape(-1, 3)
    L, a, b = p.mean(axis=0)
    lin_y = float((srgb_to_linear(e) @ np.array([0.2126, 0.7152, 0.0722])).mean())
    return dict(box=box, mean_rgb8=[int(round(255 * float(v))) for v in e.mean(axis=0)], lin_Y=round(lin_y, 4),
                L=round(float(L), 4), a=round(float(a), 4), b=round(float(b), 4),
                hue=round(float(np.degrees(np.arctan2(b, a)) % 360), 1), C=round(float(np.hypot(a, b)), 4))


def main():
    selftest()
    _load_coords()
    shots_dir, out_json = sys.argv[1], sys.argv[2]
    overlay_dir = sys.argv[sys.argv.index('--overlay') + 1] if '--overlay' in sys.argv else None
    results = dict(script='stats.py', colour_space='OKLab (Ottosson 2020)', shots=[])
    for shot in SHOTS:
        path = os.path.join(shots_dir, shot['file'])
        raw = open(path, 'rb').read()
        im = Image.open(path).convert('RGB')
        enc = np.asarray(im, dtype=np.float64) / 255.0
        h, w, _ = enc.shape
        lab = linear_to_oklab(srgb_to_linear(enc))
        ui = build_mask(shot, h, w)
        rec = dict(id=shot['id'], file=shot['file'], sha256=hashlib.sha256(raw).hexdigest(),
                   label=shot['label'], size=[w, h],
                   mask=shot['mask'] if shot['mask'] != 'ALL_BUT_THUMBS' else 'everything except THUMBS',
                   masked_share=round(float(ui.mean()), 4))
        if shot['id'] == 'S7':
            rec['thumbs'] = []
            for i, (x0, y0, x1, y1) in enumerate(THUMBS):
                v = np.zeros((h, w), dtype=bool)
                v[y0:y1, x0:x1] = True
                st = region_stats(enc, lab, v)
                rec['thumbs'].append(dict(index=i, box=[x0, y0, x1, y1], **{k: st[k] for k in (
                    'L_pct', 'chroma_pct', 'mean_lab', 'lit', 'shadow', 'hue_hist_30deg')}))
        else:
            rec.update(region_stats(enc, lab, ~ui))
            rec.update(contrast_stats(lab, ui))
            rec['dominant_colours'] = dominant_colours(lab, ~ui)
        if shot['id'] in PATCHES:
            rec['patches'] = {name: patch_stats(enc, lab, box) for name, box in PATCHES[shot['id']]}
        if shot['id'] in SHADOW_EDGES:
            lin_y = srgb_to_linear(enc) @ np.array([0.2126, 0.7152, 0.0722])
            rec['shadow_edges'] = shadow_edge_widths(lin_y, SHADOW_EDGES[shot['id']])
        results['shots'].append(rec)
        if overlay_dir:
            os.makedirs(overlay_dir, exist_ok=True)
            ov = im.copy()
            d = ImageDraw.Draw(ov, 'RGBA')
            boxes = THUMBS if shot['mask'] == 'ALL_BUT_THUMBS' else shot['mask']
            colour = (0, 255, 0, 90) if shot['mask'] == 'ALL_BUT_THUMBS' else (255, 0, 255, 140)
            for bx in boxes:
                d.rectangle([bx[0], bx[1], bx[2] - 1, bx[3] - 1], fill=colour)
            for name, bx in PATCHES.get(shot['id'], []):
                d.rectangle([bx[0], bx[1], bx[2] - 1, bx[3] - 1], outline=(0, 255, 255, 255), width=3)
            ov.resize((960, 540), Image.LANCZOS).save(os.path.join(overlay_dir, shot['id'] + '.png'))
    with open(out_json, 'w') as f:
        json.dump(results, f, indent=1)
    print_tables(results)


def print_tables(res):
    print('\n## Tone (Y\' luma 0-255 on encoded values; OKLab L 0-1)')
    print('| shot | p1 | p5 | p25 | p50 | p75 | p95 | p99 | L p5 | L p50 | L p95 | clip white | clip black |')
    print('|---|---|---|---|---|---|---|---|---|---|---|---|---|')
    for s in res['shots']:
        if 'luma_pct' not in s:
            continue
        y, L = s['luma_pct'], s['L_pct']
        print(f"| {s['id']} | " + ' | '.join(f"{y[k]:.0f}" for k in ('p1', 'p5', 'p25', 'p50', 'p75', 'p95', 'p99'))
              + f" | {L['p5']:.3f} | {L['p50']:.3f} | {L['p95']:.3f} | {100*s['clip_white']:.2f}% | {100*s['clip_black']:.2f}% |")
    print('\n## Saturation')
    print('| shot | HSV S p10 | p50 | p90 | p99 | OKLCh C p10 | p50 | p90 | p99 | chromatic share (C>=0.03) |')
    print('|---|---|---|---|---|---|---|---|---|---|')
    for s in res['shots']:
        if 'hsv_s_pct' not in s:
            continue
        hs, c = s['hsv_s_pct'], s['chroma_pct']
        print(f"| {s['id']} | {hs['p10']:.2f} | {hs['p50']:.2f} | {hs['p90']:.2f} | {hs['p99']:.2f} | "
              f"{c['p10']:.3f} | {c['p50']:.3f} | {c['p90']:.3f} | {c['p99']:.3f} | {100*s['chromatic_share']:.0f}% |")
    print('\n## Hue distribution (share of chromatic pixels per 30 deg OKLCh hue bin, %)')
    print('| shot | ' + ' | '.join(f'{30*i}-{30*i+30}' for i in range(12)) + ' |')
    print('|---|' + '---|' * 12)
    for s in res['shots']:
        if 'hue_hist_30deg' not in s:
            continue
        print(f"| {s['id']} | " + ' | '.join(f"{100*x:.0f}" for x in s['hue_hist_30deg']) + ' |')
    print('\n## Lit (L>=p70) vs shadow (L<=p30): mean OKLab a, b; hue/chroma of the mean')
    print('| shot | lit L | lit a | lit b | lit hue | shadow L | shadow a | shadow b | shadow hue | b(lit)-b(shadow) |')
    print('|---|---|---|---|---|---|---|---|---|---|')
    for s in res['shots']:
        if 'lit' not in s:
            continue
        li, sh = s['lit'], s['shadow']
        print(f"| {s['id']} | {li['mean_L']:.3f} | {li['mean_a']:+.4f} | {li['mean_b']:+.4f} | {li['hue_of_mean']:.0f} | "
              f"{sh['mean_L']:.3f} | {sh['mean_a']:+.4f} | {sh['mean_b']:+.4f} | {sh['hue_of_mean']:.0f} | {s['lit_minus_shadow_b']:+.4f} |")
    print('\n## Local contrast (x100 OKLab L) and sharpness profile (10 bands top->bottom, 1.0 = sharpest)')
    print('| shot | lc_fine | lc_mid | global std | sharpness by band |')
    print('|---|---|---|---|---|')
    for s in res['shots']:
        if 'lc_fine' not in s:
            continue
        print(f"| {s['id']} | {s['lc_fine']:.2f} | {s['lc_mid']:.2f} | {s['global_std']:.2f} | "
              + ' '.join(f"{x:.2f}" for x in s['sharpness_by_band']) + ' |')
    print('\n## Same-material patch pairs')
    print('| shot | patch | mean sRGB8 | linear Y | L | a | b | hue | C |')
    print('|---|---|---|---|---|---|---|---|---|')
    for s in res['shots']:
        for name, p in s.get('patches', {}).items():
            print(f"| {s['id']} | {name} | {tuple(p['mean_rgb8'])} | {p['lin_Y']:.4f} | {p['L']:.3f} | {p['a']:+.4f} | {p['b']:+.4f} | {p['hue']:.0f} | {p['C']:.3f} |")
    print('\n## Cast-shadow edges (10-90 % width of vertical linear-Y profiles)')
    print('| shot | x | y range | start level | end level | lit/shadow ratio | width px |')
    print('|---|---|---|---|---|---|---|')
    for s in res['shots']:
        for e in s.get('shadow_edges', []):
            print(f"| {s['id']} | {e['x']} | {e['y'][0]}-{e['y'][1]} | {e['start_level']:.3f} | {e['end_level']:.3f} | {e['lit_to_shadow_ratio']:.2f} | {e['width_10_90_px']} |")
    print('\n## Dominant colours (k-means k=6 in OKLab; hex share% L/C/hue)')
    for s in res['shots']:
        if 'dominant_colours' in s:
            print(f"- {s['id']}: " + ', '.join(f"{c['hex']} {100*c['share']:.0f}% ({c['L']:.2f}/{c['C']:.3f}/{c['hue']:.0f})" for c in s['dominant_colours']))
    for s in res['shots']:
        if 'thumbs' in s:
            print('\n## S7 filter thumbnails (same scene, different grades)')
            print('| thumb | L p5 | L p50 | L p95 | C p50 | C p90 | mean a | mean b | lit b | shadow b |')
            print('|---|---|---|---|---|---|---|---|---|---|')
            for t in s['thumbs']:
                print(f"| {t['index']} | {t['L_pct']['p5']:.3f} | {t['L_pct']['p50']:.3f} | {t['L_pct']['p95']:.3f} | "
                      f"{t['chroma_pct']['p50']:.3f} | {t['chroma_pct']['p90']:.3f} | {t['mean_lab'][1]:+.4f} | "
                      f"{t['mean_lab'][2]:+.4f} | {t['lit']['mean_b']:+.4f} | {t['shadow']['mean_b']:+.4f} |")


if __name__ == '__main__':
    main()
