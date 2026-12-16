"""Draw labelled boxes from patches.json (and extra boxes) on a crop. Scratch output only.
usage: boxov.py RID CROP(x0,y0,x1,y1) SCALE OUT [ids...]"""
import json, sys
from PIL import Image, ImageDraw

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

SRC = '/tmp/claude-0/s/285910156668/scratchpad/refimg/src'
P = json.load(open('/tmp/claude-0/s/285910156668/scratchpad/refimg/colour/patches.json'))
rid = sys.argv[1]; crop = [int(v) for v in sys.argv[2].split(',')]; sc = float(sys.argv[3]); out = sys.argv[4]
want = set(sys.argv[5:])
boxes = []  # (label, box, colour)
for p in P['pairs']:
    if p['image'] == rid and 'lit' in p:
        boxes.append((p['id'] + 'L', p['lit']['box'], (255, 255, 0)))
        boxes.append((p['id'] + 'S', p['shade']['box'], (0, 255, 255)))
for f in P['foliage_ramps']:
    if f['image'] == rid: boxes.append((f['id'], f['box'], (255, 128, 0)))
for a in P['aerial']:
    if a['image'] == rid:
        for k in ('near', 'mid', 'far'):
            if k in a: boxes.append((a['id'] + k[0], a[k]['box'], (255, 0, 255)))
for k in P['sky']:
    if k['image'] == rid: boxes.append((k['id'], [k['cols'][0], k['rows'][0], k['cols'][1], k['rows'][1]], (0, 255, 0)))
if P['plaster']['image'] == rid:
    for k in ('plaster', 'quoins', 'string_course', 'exposed_stones'):
        for i, b in enumerate(P['plaster'][k]): boxes.append((k[:2] + str(i), b, (0, 255, 0)))
if P['snow_foliage']['image'] == rid:
    for k, v in P['snow_foliage'].items():
        if k == 'image': continue
        for i, b in enumerate(v): boxes.append((k[:6] + str(i), b, (0, 255, 0)))
if P['water']['image'] == rid:
    for k, v in P['water'].items():
        if k == 'image': continue
        boxes.append((k[:8], v, (0, 255, 0)))
if P['tiles']['image'] == rid:
    for k, col in (('lit', (255, 255, 0)), ('shadow', (0, 255, 255)), ('lit_near_shadow', (255, 0, 255))):
        for cx, cy in P['tiles'][k]: boxes.append(('', [cx - 4, cy - 2, cx + 5, cy + 3], col))
extra = {k: [(l, b, tuple(c)) for l, b, c in v] for k, v in _rf12('check-colour/scripts/boxov.py:EXTRA').items()}
boxes += extra.get(rid, [])
if want:
    boxes = [b for b in boxes if any(b[0].startswith(w) for w in want) or (b[0] == '' and 'tiles' in want)]
im = Image.open(f'{SRC}/{rid}.webp').convert('RGB')
x0, y0, x1, y1 = crop
c = im.crop(crop).resize((int((x1 - x0) * sc), int((y1 - y0) * sc)), Image.LANCZOS)
d = ImageDraw.Draw(c)
for lab, (a, b, cc, dd), col in boxes:
    A = ((a - x0) * sc, (b - y0) * sc, (cc - x0) * sc - 1, (dd - y0) * sc - 1)
    d.rectangle(A, outline=col, width=1)
    if lab: d.text((A[0] + 1, A[1] + 1), lab, fill=col)
c.save(out)
