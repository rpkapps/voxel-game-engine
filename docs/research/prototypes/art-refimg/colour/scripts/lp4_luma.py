#!/usr/bin/env python3
"""Mean luma for the comparison with ADR 0023 rev 3 LP-4 ("night mean luma about 65 against 133 by
day", ratio 0.49 [MEAS R-VB]). Added after the independent check (CC-15). Rec. 709 luma Y' on the
8-bit encoded values (as stats.py), mean and median over unmasked pixels, native resolution.
Usage: python3 -I lp4_luma.py MASKS.json OUT.json"""
import json, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from common import load  # noqa: E402
import masklib  # noqa: E402
masks = masklib.load(sys.argv[1])
res = dict(definition="Rec. 709 luma Y' = 255 (0.2126 R' + 0.7152 G' + 0.0722 B') on encoded values; unmasked pixels; native size",
           lp4=dict(night_mean_luma=65, day_mean_luma=133, ratio=0.49, source='ADR 0023 rev 3 LP-4 [MEAS R-VB]'), images={})
for rid in ('ref1', 'ref2', 'ref3', 'ref4'):
    enc, lin, lab, Y = load(rid)
    h, w, _ = enc.shape
    v = ~masklib.raster(masks[rid], h, w)
    luma = 255 * (enc[v] @ np.array([0.2126, 0.7152, 0.0722]))
    res['images'][rid] = dict(mean=round(float(luma.mean()), 2), median=round(float(np.median(luma)), 2))
n = res['images']['ref2']['mean']
res['ref2_over_day_mean'] = {r: round(n / res['images'][r]['mean'], 3) for r in ('ref1', 'ref3', 'ref4')}
print(json.dumps(res, indent=1))
json.dump(res, open(sys.argv[2], 'w'), indent=1)
