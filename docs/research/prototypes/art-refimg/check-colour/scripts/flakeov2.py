import json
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

d = json.load(open('/tmp/claude-0/s/285910156668/scratchpad/refimg/colour/out/flakes.json'))
im = Image.open('/tmp/claude-0/s/285910156668/scratchpad/refimg/src/ref4.webp').convert('RGB')
x0, y0, x1, y1 = _rf12('check-colour/scripts/flakeov2.py:CROP'); sc = 3.5
c = im.crop((x0, y0, x1, y1)).resize((int((x1 - x0) * sc), int((y1 - y0) * sc)), Image.LANCZOS)
dr = ImageDraw.Draw(c)
for f in d['flakes']:
    if x0 <= f['cx'] < x1 and y0 <= f['cy'] < y1:
        X, Y = (f['cx'] - x0) * sc, (f['cy'] - y0) * sc; r = max(8, f['d_eq'] * sc * 0.8)
        dr.ellipse((X - r, Y - r, X + r, Y + r), outline=(255, 0, 0), width=2)
X = (_rf12('check-colour/scripts/flakeov2.py:STRIP_X0') - x0) * sc
dr.line([(X, 0), (X, c.size[1])], fill=(0, 255, 0), width=1)
c.save('/tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour/view/flakes_left.png')
