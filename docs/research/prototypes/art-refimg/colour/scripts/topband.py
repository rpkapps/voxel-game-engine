#!/usr/bin/env python3
"""Content of the top and bottom row bands used by stats.py's frame-edge sharpness (band 0 and band 9
of 10, native rows), for interpreting the edge-sharpness band misses (independent check CC-3).
Reports the share of unmasked pixels that pass patches.json's sky filter (OKLCh hue 200-300,
L >= 0.55, C >= 0.02) and the RMS of a 1-px OKLab-L gradient (a texture proxy).
Usage: python3 -I topband.py MASKS.json PATCHES.json OUT.json"""
import json, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import load  # noqa: E402
import masklib  # noqa: E402
masks = masklib.load(sys.argv[1])
F = json.load(open(sys.argv[2]))['sky_filter']
res = dict(sky_filter=F, images={})
for rid in ('ref1', 'ref2', 'ref3', 'ref4'):
    enc, lin, lab, Y = load(rid)
    h, w, _ = enc.shape
    v = ~masklib.raster(masks[rid], h, w)
    L, a, b = lab[..., 0], lab[..., 1], lab[..., 2]
    C = np.hypot(a, b); hue = np.degrees(np.arctan2(b, a)) % 360
    sky = (hue >= F['hue'][0]) & (hue < F['hue'][1]) & (L >= F['L_min']) & (C >= F['C_min'])
    gx = np.zeros_like(L); gx[:, 1:] = np.diff(L, axis=1)
    gy = np.zeros_like(L); gy[1:] = np.diff(L, axis=0)
    g = np.hypot(gx, gy)
    out = {}
    for name, (r0, r1) in (('top_band_0', (0, h // 10)), ('bottom_band_9', (9 * h // 10, h))):
        vv = v[r0:r1]
        out[name] = dict(rows=[r0, r1], unmasked_px=int(vv.sum()),
                         sky_share=round(float(sky[r0:r1][vv].mean()), 4) if vv.any() else None,
                         grad_rms=round(float(np.sqrt((g[r0:r1][vv] ** 2).mean())), 5) if vv.any() else None)
    out['frame_grad_rms'] = round(float(np.sqrt((g[v] ** 2).mean())), 5)
    res['images'][rid] = out
print(json.dumps(res, indent=1))
json.dump(res, open(sys.argv[3], 'w'), indent=1)
