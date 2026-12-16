#!/usr/bin/env python3
"""R-OI colour statistics: ADR 0023 rev 3 section 3.2 / 3.4 statistics for the owner's four reference
images, computed with R-VA's own stats.py functions (imported, not edited) plus UI masks.

Usage (run from any directory other than the image folder; -I isolates the interpreter):
  /tmp/claude-0/s/285910156668/scratchpad/art/venv/bin/python -I refstats.py \
      MASKS.json SRCDIR OUT.json [--validate SHOTSDIR]

Inputs are untrusted images; only Pillow decodes them. The embedded ICC profile of every input is
the 456-byte Google "sRGB" profile, so values are treated as sRGB-encoded (as stats.py does).

Statistics per image, computed twice: at native resolution and after a LANCZOS resample to 1920 px
width (the capture width the section 3.4 bands were measured at; mask resampled with "any
coverage" so no UI pixel leaks in). The 1920 values are the ones compared with the bands.
"""
import hashlib
import importlib.util
import json
import os
import sys

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import masklib  # noqa: E402

STATS_PY = '/tmp/claude-0/s/285910156668/scratchpad/art/stats.py'
STATS_SHA_PREFIX = 'c0b5f6a5c98259c2'


def load_stats_module():
    raw = open(STATS_PY, 'rb').read()
    sha = hashlib.sha256(raw).hexdigest()
    assert sha.startswith(STATS_SHA_PREFIX), sha
    spec = importlib.util.spec_from_file_location('rva_stats', STATS_PY)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    mod.selftest()
    return mod, sha


ST, STATS_SHA = load_stats_module()

# ---- ADR 0023 rev 3 section 3.4 bands (copied from
# /tmp/claude-0/s/285910156668/scratchpad/rev3/0023-art-direction.md lines 507-545) ----
BANDS = {
    'clear day': {
        'luma_p1': (26, 43), 'luma_p50': (73, 126), 'luma_p99': (203, 232),
        'chroma_p50': (0.022, 0.049), 'chroma_p99': (0.088, 0.129),
        'lit_minus_shadow_b': (0.034, 0.065),
    },
    'all': {'fine_over_global': (0.12, 0.25), 'mid_over_fine': (1.67, 2.53)},
    'hue_window': {'day, not winter': (0.79, 0.96), 'winter day': (0.60, None), 'dusk, night': (0.93, 1.00)},
    'edge_sharpness': {'builder, default': (0.56, 0.74), 'builder, diorama strength': (0.15, 0.30)},
    'phase': {
        'builder, day': {'L_p50': (0.65, 0.70), 'C_p50': (0.06, 0.07)},
        'eye level, day': {'L_p50': (0.50, 0.60), 'C_p50': (0.05, 0.06)},
        'dusk': {'L_p50': (0.20, 0.25), 'share_300_360': (0.60, 0.70)},
        'night': {'L_p50': (0.30, 0.35), 'C_p50': (0.14, 0.15), 'share_240_300': (0.95, 1.00),
                  'warm_share': (0.0003, 0.0008)},
    },
}


def hue_window(hist):
    """Best 90-degree window: max over the 12 rotations of three adjacent 30-degree bins, as a share of
    chromatic pixels (numbers.py's hw())."""
    s = sum(hist)
    return max(sum(hist[(j + k) % 12] for k in range(3)) for j in range(12)) / s if s > 0 else float('nan')


def hue_window_start(hist):
    best = max(range(12), key=lambda j: (sum(hist[(j + k) % 12] for k in range(3)), -j))
    return 30 * best


def decode(path):
    raw = open(path, 'rb').read()
    im = Image.open(path)
    icc = im.info.get('icc_profile')
    return raw, im.convert('RGB'), (hashlib.sha256(icc).hexdigest() if icc else None)


def lab_of(enc):
    return ST.linear_to_oklab(ST.srgb_to_linear(enc))


def full_stats(enc, ui):
    lab = lab_of(enc)
    rs = ST.region_stats(enc, lab, ~ui)
    cs = ST.contrast_stats(lab, ui)
    dc = ST.dominant_colours(lab, ~ui)
    out = dict(rs)
    out.update(cs)
    out['dominant_colours'] = dc
    out['hue_window_90'] = round(hue_window(rs['hue_hist_30deg']), 4)
    out['hue_window_start_deg'] = hue_window_start(rs['hue_hist_30deg'])
    out['fine_over_global'] = round(cs['lc_fine'] / cs['global_std'], 4)
    out['mid_over_fine'] = round(cs['lc_mid'] / cs['lc_fine'], 4)
    sb = cs['sharpness_by_band']
    out['edge_sharpness_top'] = sb[0]
    out['edge_sharpness_bottom'] = sb[-1]
    out['focal_band_index'] = int(np.nanargmax(np.array([np.nan if v is None else v for v in sb], dtype=float)))
    return out, lab


def resample(im, ui, width):
    w, h = im.size
    H = round(h * width / w)
    im2 = im.resize((width, H), Image.LANCZOS)
    # any-coverage mask: box-average the mask, then dilate by 2 px for the LANCZOS (a=3) support
    m = Image.fromarray((ui * 255).astype(np.uint8)).resize((width, H), Image.BOX)
    m2 = np.asarray(m) > 0
    pad = np.pad(m2, 3, mode='edge')
    d = np.zeros_like(m2)
    for dy in range(-3, 4):
        for dx in range(-3, 4):
            d |= pad[3 + dy:3 + dy + H, 3 + dx:3 + dx + width]
    return im2, d


def phase_stats(im, ui):
    """Timelapse phase-band statistics (R-TB K11 / ADR 0023 rev 3 section 3.4): OKLab L p50, OKLCh C
    p50 over all valid pixels of a 320x180 bicubic downscale, and shares of chromatic pixels
    (C >= 0.03) per 60-degree hue range; mask: small pixels whose bicubic footprint touches UI are
    excluded. Warm points: share of full-resolution valid pixels with L >= 0.55, C >= 0.05 and hue
    in [45, 100) degrees (R-TB section 6 / K9)."""
    small = np.asarray(im.resize((320, 180), Image.BICUBIC), dtype=np.float64) / 255.0
    cov = np.asarray(Image.fromarray((ui * 255).astype(np.uint8)).resize((320, 180), Image.BOX)) > 0
    pad = np.pad(cov, 2, mode='edge')
    bad = np.zeros_like(cov)
    for dy in range(-2, 3):
        for dx in range(-2, 3):
            bad |= pad[2 + dy:2 + dy + 180, 2 + dx:2 + dx + 320]
    lab = lab_of(small)[~bad]
    L, a, b = lab[:, 0], lab[:, 1], lab[:, 2]
    C = np.hypot(a, b)
    hue = np.degrees(np.arctan2(b, a)) % 360
    chrom = C >= 0.03
    nch = max(1, int(chrom.sum()))
    shares = {f'share_{lo}_{lo + 60}': round(float(((hue >= lo) & (hue < lo + 60) & chrom).sum() / nch), 4)
              for lo in range(0, 360, 60)}
    full = np.asarray(im, dtype=np.float64) / 255.0
    flab = lab_of(full)[~ui]
    fC = np.hypot(flab[:, 1], flab[:, 2])
    fh = np.degrees(np.arctan2(flab[:, 2], flab[:, 1])) % 360
    warm = (flab[:, 0] >= 0.55) & (fC >= 0.05) & (fh >= 45) & (fh < 100)
    return dict(n_small_valid=int((~bad).sum()), L_p50=round(float(np.median(L)), 4),
                C_p50=round(float(np.median(C)), 4), chromatic_share=round(float(chrom.mean()), 4),
                warm_share=round(float(warm.mean()), 6), **shares)


# Scene classes (reasoning in report.md section 4)
CLASSES = {
    'ref1': dict(day_class='clear day', hue_class='day, not winter', dof_class='builder, default',
                 phase=['builder, day'],
                 why='sun above the horizon, long warm shadows (low sun), clear sky with a few cumulus; autumn '
                     'foliage; build-mode UI visible with the colour picker open over the wall (an edit in progress); '
                     'camera a few metres up at a shallow downward pitch. Classed as a low builder view in every '
                     'analysis (phase bands and DoF); the first version also counted it as eye level for the phase '
                     'bands (independent check CC-4)'),
    'ref2': dict(day_class=None, hue_class='dusk, night', dof_class='builder, diorama strength',
                 phase=['night'],
                 why='lit windows, no sun, dark teal wash; overhead oblique view with strong tilt-shift blur; '
                     'no game UI (photo mode or a cinematic; source not stated)'),
    'ref3': dict(day_class='clear day', hue_class='day, not winter', dof_class=None,
                 phase=['eye level, day'],
                 why='daylight, blue sky, shadows under trees; camera near ground level looking across a pond '
                     'with the horizon in frame (eye level); build-mode UI visible'),
    'ref4': dict(day_class='clear day', hue_class='winter day', dof_class=None,
                 day_class_out_of_class='falling snow: ADR 0023 rev 3 AD-1 notes define clear-day scenes as sun above the '
                                        'horizon and simulated weather "clear"; the clear-day rows are out-of-class '
                                        'information only (independent check CC-9)',
                 phase=['eye level, day'],
                 why='daylight with directional sun (warm-lit foliage, cast shadows), snow on everything and '
                     'falling snow; camera low, looking across at a tower on a cliff; build-mode UI visible. '
                     'Strictly not "clear" weather (snowfall); classed with S1 (winter, clear-day class)'),
}


def compare(val, band):
    lo, hi = band
    if val is None or val != val:
        return dict(value=val, band=band, inside=None, outside_by=None)
    if lo is not None and val < lo:
        return dict(value=val, band=band, inside=False, outside_by=round(val - lo, 4))
    if hi is not None and val > hi:
        return dict(value=val, band=band, inside=False, outside_by=round(val - hi, 4))
    return dict(value=val, band=band, inside=True, outside_by=0.0)


def band_report(rid, s, ph):
    c = CLASSES[rid]
    rows = {}
    if c['day_class']:
        B = BANDS['clear day']
        rows['luma_p1'] = compare(s['luma_pct']['p1'], B['luma_p1'])
        rows['luma_p50'] = compare(s['luma_pct']['p50'], B['luma_p50'])
        rows['luma_p99'] = compare(s['luma_pct']['p99'], B['luma_p99'])
        rows['chroma_p50'] = compare(s['chroma_pct']['p50'], B['chroma_p50'])
        rows['chroma_p99'] = compare(s['chroma_pct']['p99'], B['chroma_p99'])
        rows['lit_minus_shadow_b'] = compare(s['lit_minus_shadow_b'], B['lit_minus_shadow_b'])
        if c.get('day_class_out_of_class'):
            for k in ('luma_p1', 'luma_p50', 'luma_p99', 'chroma_p50', 'chroma_p99', 'lit_minus_shadow_b'):
                v = rows.pop(k)
                v['out_of_class'] = True
                rows[k + ' (clear day: out of class)'] = v
    rows['fine_over_global'] = compare(s['fine_over_global'], BANDS['all']['fine_over_global'])
    rows['mid_over_fine'] = compare(s['mid_over_fine'], BANDS['all']['mid_over_fine'])
    rows['hue_window_90 (' + c['hue_class'] + ')'] = compare(s['hue_window_90'], BANDS['hue_window'][c['hue_class']])
    if c['dof_class']:
        B = BANDS['edge_sharpness'][c['dof_class']]
        rows['edge_sharpness_top (' + c['dof_class'] + ')'] = compare(s['edge_sharpness_top'], B)
        rows['edge_sharpness_bottom (' + c['dof_class'] + ')'] = compare(s['edge_sharpness_bottom'], B)
    for p in c['phase']:
        for k, band in BANDS['phase'][p].items():
            rows[f'phase {p}: {k}'] = compare(ph[k], band)
    return rows


def strip_big(s):
    return {k: v for k, v in s.items()}


def validate(shots_dir):
    """Reproduce stats.json values for every R-VA shot still on disk, through this wrapper's code
    path (masklib rasteriser + imported functions), and compare field by field for exact equality."""
    ref = json.load(open('/tmp/claude-0/s/285910156668/scratchpad/art/stats.json'))
    refs = {s['id']: s for s in ref['shots']}
    report = []
    for shot in ST.SHOTS:
        path = os.path.join(shots_dir, shot['file'])
        if not os.path.exists(path) or shot['mask'] == 'ALL_BUT_THUMBS':
            report.append(dict(id=shot['id'], status='source missing' if not os.path.exists(path) else 'S7 skipped (thumbnail mode)'))
            continue
        raw, im, _ = decode(path)
        enc = np.asarray(im, dtype=np.float64) / 255.0
        h, w, _ = enc.shape
        shapes = [{'rect': b} for b in shot['mask']]
        ui = masklib.raster(shapes, h, w)
        assert (ui == ST.build_mask(shot, h, w)).all()
        s, lab = full_stats(enc, ui)
        r = refs[shot['id']]
        keys = [k for k in r if k not in ('id', 'file', 'sha256', 'label', 'size', 'mask', 'masked_share', 'patches', 'shadow_edges')]
        mism = [k for k in keys if json.dumps(s.get(k)) != json.dumps(r[k])]
        report.append(dict(id=shot['id'], sha256_matches=hashlib.sha256(raw).hexdigest() == r['sha256'],
                           fields_compared=len(keys), mismatching_fields=mism,
                           hue_window_90=s['hue_window_90'], edge_top=s['edge_sharpness_top'],
                           edge_bottom=s['edge_sharpness_bottom']))
    # derived band arithmetic from stats.json (all shots) against ADR 0023 rev 3 text values
    hw = {k: round(hue_window(v['hue_hist_30deg']), 3) for k, v in refs.items() if 'hue_hist_30deg' in v}
    return dict(per_shot=report, hue_window_from_stats_json=hw,
                adr_text_hue_window={'S1': 0.600, 'S2': 0.875, 'S3': 0.959, 'S8': 0.797, 'S6': 0.935,
                                     'S4': 0.974, 'S5': 0.995, 'S9': 0.958})


def synthetic_phase_test():
    """Uniform patches of known OKLab colour through phase_stats (exact expectations)."""
    # build an image: left half colour A, right half colour B, 2000x1114
    def enc_of(L, C, hdeg):
        a, b = C * np.cos(np.radians(hdeg)), C * np.sin(np.radians(hdeg))
        lms = np.array([L, a, b]) @ np.linalg.inv(ST.M2).T
        lin = (lms ** 3) @ np.linalg.inv(ST.M1).T
        e = np.where(lin <= 0.0031308, 12.92 * lin, 1.055 * np.clip(lin, 0, None) ** (1 / 2.4) - 0.055)
        return np.round(255 * e).astype(np.uint8)
    A = enc_of(0.70, 0.10, 270)
    B = enc_of(0.40, 0.02, 90)
    arr = np.zeros((1114, 2000, 3), np.uint8)
    arr[:, :1000] = A
    arr[:, 1000:] = B
    im = Image.fromarray(arr)
    ui = np.zeros((1114, 2000), bool)
    ui[:, 1000:] = True  # mask out B entirely: stats must equal A's
    ph = phase_stats(im, ui)
    labA = lab_of(A[None, None, :] / 255.0)[0, 0]
    return dict(expected_L=round(float(labA[0]), 4), expected_C=round(float(np.hypot(labA[1], labA[2])), 4),
                got=ph, pass_=abs(ph['L_p50'] - labA[0]) < 1e-3 and abs(ph['C_p50'] - np.hypot(labA[1], labA[2])) < 1e-3
                and ph['share_240_300'] == 1.0)


def main():
    masks_path, src, out = sys.argv[1], sys.argv[2], sys.argv[3]
    masks = masklib.load(masks_path)
    res = dict(script=os.path.abspath(__file__), script_sha256=hashlib.sha256(open(__file__, 'rb').read()).hexdigest(),
               stats_py=STATS_PY, stats_py_sha256=STATS_SHA, masks=os.path.abspath(masks_path),
               masks_sha256=hashlib.sha256(open(masks_path, 'rb').read()).hexdigest(),
               numpy=np.__version__, python=sys.version.split()[0], images={})
    for rid in ('ref1', 'ref2', 'ref3', 'ref4'):
        path = os.path.join(src, rid + '.webp')
        raw, im, icc = decode(path)
        enc = np.asarray(im, dtype=np.float64) / 255.0
        h, w, _ = enc.shape
        ui = masklib.raster(masks[rid], h, w)
        native, _ = full_stats(enc, ui)
        im19, ui19 = resample(im, ui, 1920)
        enc19 = np.asarray(im19, dtype=np.float64) / 255.0
        r1920, _ = full_stats(enc19, ui19)
        ph = phase_stats(im, ui)
        res['images'][rid] = dict(file=path, sha256=hashlib.sha256(raw).hexdigest(), icc_sha256=icc, size=[w, h],
                                  masked_share=round(float(ui.mean()), 4), scene_class=CLASSES[rid],
                                  at_1920=r1920, size_1920=[im19.size[0], im19.size[1]],
                                  masked_share_1920=round(float(ui19.mean()), 4),
                                  native=native, phase=ph, bands=band_report(rid, r1920, ph),
                                  bands_native=band_report(rid, native, ph))
        print(rid, 'done', flush=True)
    if '--validate' in sys.argv:
        res['validation'] = validate(sys.argv[sys.argv.index('--validate') + 1])
    res['synthetic_phase_test'] = synthetic_phase_test()
    with open(out, 'w') as f:
        json.dump(res, f, indent=1)


if __name__ == '__main__':
    main()
