import json
from PIL import Image, ImageDraw
d = json.load(open('/tmp/claude-0/s/285910156668/scratchpad/refimg/colour/out/flakes.json'))
im = Image.open('/tmp/claude-0/s/285910156668/scratchpad/refimg/src/ref4.webp').convert('RGB')
x0, y0, x1, y1 = d['box']; sc = 1.5
c = im.crop((x0, y0, x1, y1)).resize((int((x1 - x0) * sc), int((y1 - y0) * sc)), Image.LANCZOS)
dr = ImageDraw.Draw(c)
for f in d['flakes']:
    X, Y = (f['cx'] - x0) * sc, (f['cy'] - y0) * sc; r = max(6, f['d_eq'] * sc)
    dr.ellipse((X - r, Y - r, X + r, Y + r), outline=(255, 0, 0), width=1)
c.save('/tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour/view/flakes_ov.png')
