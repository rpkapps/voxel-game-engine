"""Dense contact sheet of a frame range, optional crop. Usage:
python3 -I dense.py CLIP START END STEP COLS SCALE OUT [x0 y0 x1 y1]"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/extras/scripts")
import xlib
from PIL import Image, ImageDraw
c, s, e, st, cols = map(int, sys.argv[1:6])
scale = float(sys.argv[6]); out = sys.argv[7]
crop = tuple(map(int, sys.argv[8:12])) if len(sys.argv) > 8 else None
ps = xlib.frame_paths(c)
idx = list(range(s, min(e, len(ps) - 1) + 1, st))
ims = []
for i in idx:
    im = Image.open(ps[i]).convert("RGB")
    if crop: im = im.crop(crop)
    ims.append(im.resize((int(im.size[0] * scale), int(im.size[1] * scale)), Image.LANCZOS))
w, h = ims[0].size
rows = (len(ims) + cols - 1) // cols
sh = Image.new("RGB", (cols * w, rows * h))
d = ImageDraw.Draw(sh)
for k, (i, im) in enumerate(zip(idx, ims)):
    x, y = (k % cols) * w, (k // cols) * h
    sh.paste(im, (x, y)); d.rectangle([x, y, x + 70, y + 11], fill=(0, 0, 0)); d.text((x + 2, y), "f%d %.2fs" % (i, i / 20), fill=(255, 255, 0))
sh.save(out); print(out, idx)
