#!/usr/bin/env python3
"""Assemble results.json from the R-OI colour-and-shading outputs, with provenance (SHA-256 of every
script, input and output file used). Usage: python3 -I collect.py WORKDIR OUT.json"""
import glob, hashlib, json, os, platform, sys
W = sys.argv[1]
O = os.path.join(W, 'out')
sha = lambda p: hashlib.sha256(open(p, 'rb').read()).hexdigest()
J = lambda n: json.load(open(os.path.join(O, n)))
SRC = '/tmp/claude-0/s/285910156668/scratchpad/refimg/src'
STATS = '/tmp/claude-0/s/285910156668/scratchpad/art/stats.py'
PY = '/tmp/claude-0/s/285910156668/scratchpad/art/venv/bin/python'
# status of each finding of the independent check (details: report.md, "Independent check and corrections")
FINDINGS = {
    'CC-1': 'fixed: cap rule applied to all four variants (0.004 / 0.004 / 0.003 / 0.003); proposed frame cap 0.003 H, range 0.003-0.004; n and order-statistic intervals per near-field region; sweep 0.002 / 0.003 / 0.004 plus calibration 0.007',
    'CC-2': 'fixed: A1 dropped; P8 re-picked (shade / lit Y 0.827 -> 0.404, inside the band); P9 shade moved to the band core (0.59 -> 0.353)',
    'CC-3': 'fixed: ref1 and ref2 top-edge sharpness misses interpreted in section 4.1 and the section 8 builder row',
    'CC-4': 'fixed: ref1 classed as a low builder view in every analysis; its background blur stated where the far default is argued; ref4 bushes split at y [removed]',
    'CC-5': 'fixed: flake box from x [removed]: 30 flakes, 125.0 per MP (ring filter: 29, 120.8)',
    'CC-6': 'fixed: P1, P7, P12, F1, F7 re-picked; A4 labelled mixed; petal and P1 hue shifts reported with box sensitivity',
    'CC-7': 'fixed: emitter extent as a threshold range; P3 row reworded',
    'CC-8': 'fixed: band-edge wording',
    'CC-9': 'fixed: ref4 clear-day rows flagged out of class; conflicts rest on ref1 and ref3',
    'CC-10': 'fixed in part: Open item 4, cottage-wall heading, O14, C19, section 14 partial, quoins re-attributed to the cottage; not changed as stated: the check places the tower band at y [removed], but row profiles (bandprof.py) put it at y [removed] (x [removed]), continuous with the cottage string course (y [removed]); the plaster at y [removed] is plain',
    'CC-11': 'fixed: ratio 14.24 (about 14); ranges widened; tile L sd noted as an upper bound on albedo variation',
    'CC-12': 'fixed: 0.82; hand-edge error wording; bokeh median and maximum',
    'CC-13': 'fixed: unresolved floor regions reported as <= about 0.002 H (not resolved)',
    'CC-14': 'fixed: rev 4 draft text per camera; thin-lens consequences derived (dof_cap.json thin_lens)',
    'CC-15': 'fixed: five mapping rows added',
}
res = dict(
    study='R-OI colour and shading of the owner reference images (four YouTube-derived frames, display-referred sRGB)',
    date='2026-12-16',
    machine='cloud container (shared 4-core VM); no wall-time measurement was taken or is reported',
    python=PY + ' (Python ' + platform.python_version() + ')',
    tags='[MEAS R-OI] numbers come from the commands below; [OBS R-OI] in report.md',
    originality='Advisory statistics only. No measured swatch, palette or reference model is proposed as ours (ADR 0023 AD-7).',
    inputs={os.path.basename(p): sha(p) for p in sorted(glob.glob(os.path.join(SRC, '*.webp')))},
    stats_py=dict(path=STATS, sha256=sha(STATS)),
    masks=dict(path=os.path.join(W, 'masks.json'), sha256=sha(os.path.join(W, 'masks.json')), shapes=json.load(open(os.path.join(W, 'masks.json')))),
    patches=dict(path=os.path.join(W, 'patches.json'), sha256=sha(os.path.join(W, 'patches.json'))),
    edges=dict(path=os.path.join(W, 'edges.json'), sha256=sha(os.path.join(W, 'edges.json'))),
    scripts={os.path.basename(p): sha(p) for p in sorted(glob.glob(os.path.join(W, 'scripts', '*.py')))},
    outputs={os.path.basename(p): sha(p) for p in sorted(glob.glob(os.path.join(O, '*.json')))},
)
res['revision'] = ('2026-12-16, revised after the independent check '
                   '/tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour/report.md (findings CC-1 to CC-15); '
                   'report.md section "Independent check and corrections" lists every change (old -> new) and what was not '
                   'changed and why. The first version is kept under prev/ (scratch).')
res['independent_check'] = dict(report='/tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour/report.md',
                                findings=FINDINGS)
res['statistics'] = J('refstats.json')
res['shading'] = J('shading.json')
res['petals_ref1'] = J('petals.json')
res['penumbra_ref1'] = J('penumbra.json')
res['snowflakes_ref4'] = J('flakes.json')
res['lp4_mean_luma'] = J('lp4_luma.json')
res['frame_edge_bands'] = J('topband.json')
res['dropped_patches'] = json.load(open(os.path.join(W, 'patches.json'))).get('dropped', [])
res['dof'] = dict(
    validation_hand=J('dof_validation.json'),
    validation_auto=J('dof_validation_auto.json') if os.path.exists(os.path.join(O, 'dof_validation_auto.json')) else 'not complete',
    hand_edges=J('edges_floor0.json'),
    auto_pipeline_floor=J('dof_agg_f065.json'), auto_pipeline_floor_silhouette=J('dof_agg_f065_step015.json'),
    auto_infocus_floor=J('dof_agg_finfocus.json'), auto_infocus_floor_silhouette=J('dof_agg_finfocus_step015.json'),
    e2_blur_map_row_bands={r: [b['sigma_median'] for b in v['row_bands']] for r, v in J('blurmap.json').items()},
    subtle_cap=J('dof_cap.json'),
)
json.dump(res, open(sys.argv[2], 'w'), indent=1)
print('wrote', sys.argv[2], os.path.getsize(sys.argv[2]), 'bytes')
