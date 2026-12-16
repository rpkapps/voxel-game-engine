#!/usr/bin/env python3
"""Draw every box of patches.json on half-size copies of the images (scratch check only).
Usage: python3 -I patch_overlay.py PATCHES.json OUTDIR"""
import json, os, sys
from PIL import Image, ImageDraw
SRC = '/tmp/claude-0/s/285910156668/scratchpad/refimg/src'
P = json.load(open(sys.argv[1]))
boxes = {r: [] for r in ('ref1', 'ref2', 'ref3', 'ref4')}
for p in P['pairs']:
    if 'lit' in p:
        boxes[p['image']].append((p['id'] + 'L', p['lit']['box'], (255, 255, 0)))
        boxes[p['image']].append((p['id'] + 'S', p['shade']['box'], (0, 200, 255)))
for f in P['foliage_ramps']:
    boxes[f['image']].append((f['id'], f['box'], (0, 255, 0)))
for k in P['sky']:
    boxes[k['image']].append((k['id'], [k['cols'][0], k['rows'][0], k['cols'][1], k['rows'][1]], (255, 0, 255)))
for a in P['aerial']:
    for key in ('near', 'mid', 'far'):
        if key in a:
            boxes[a['image']].append((a['id'] + key[0], a[key]['box'], (255, 128, 0)))
for key in ('plaster', 'quoins', 'string_course', 'exposed_stones'):
    for i, b in enumerate(P['plaster'][key]):
        boxes['ref1'].append((key[0] + str(i), b, (255, 0, 0)))
for key, v in P['snow_foliage'].items():
    if key != 'image':
        for b in v:
            boxes['ref4'].append((key[:6], b, (255, 0, 0)))
for key, b in P['water'].items():
    if key != 'image':
        boxes['ref3'].append((key[:6], b, (255, 0, 0)))
for key in ('lit', 'shadow', 'lit_near_shadow'):
    for cx, cy in P['tiles'][key]:
        boxes['ref1'].append(('', [cx - 4, cy - 2, cx + 5, cy + 3], (255, 255, 255) if key != 'shadow' else (255, 0, 255)))
for rid, bl in boxes.items():
    im = Image.open(f'{SRC}/{rid}.webp').convert('RGB')
    d = ImageDraw.Draw(im)
    for name, (x0, y0, x1, y1), col in bl:
        d.rectangle([x0, y0, x1 - 1, y1 - 1], outline=col, width=2 if name else 1)
        if name:
            d.text((x0 + 2, y0 + 2), name, fill=col)
    im.save(os.path.join(sys.argv[2], f'patches_{rid}.png'))
