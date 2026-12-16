#!/usr/bin/env python3
"""Median sigma_total (erf fit, px) of accepted automatic fits per named region (dof_agg.REGIONS).
Usage: python3 -I dof_sig.py AUTO.json"""
import json, os, sys
import numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
src = json.load(open(sys.argv[1]))
import importlib.util
spec = importlib.util.spec_from_file_location('agg_regions', os.path.join(os.path.dirname(os.path.abspath(__file__)), 'dof_agg.py'))
txt = open(spec.origin).read().split('\n\ndef summ')[0]
ns = {}
exec(compile(txt.split('import numpy as np\n', 1)[1], 'dof_agg_regions', 'exec'), ns)
REGIONS = ns['REGIONS']
for rid, d in src['images'].items():
    acc = [f for f in d['fits'] if f['accepted']]
    for k, (x0, y0, x1, y1) in REGIONS[rid].items():
        s = [f['sigma_total'] for f in acc if x0 <= f['centre'][0] < x1 and y0 <= f['centre'][1] < y1]
        if s:
            print(rid, k, len(s), 'sigma p25/50/75', [round(float(v), 3) for v in np.percentile(s, [25, 50, 75])])
