"""Render mask overlays (masked = red tint + red outline) for visual checking. Scratch output only."""
import sys
import numpy as np
from PIL import Image
sys.path.insert(0, '/tmp/claude-0/s/285910156668/scratchpad/refimg/check-colour/scripts')
import mymask
SRC = '/tmp/claude-0/s/285910156668/scratchpad/refimg/src'
MASKS = '/tmp/claude-0/s/285910156668/scratchpad/refimg/colour/masks.json'
rid, box, scale, out = sys.argv[1], [int(v) for v in sys.argv[2].split(',')], float(sys.argv[3]), sys.argv[4]
im = np.asarray(Image.open(f'{SRC}/{rid}.webp').convert('RGB')).astype(np.float64)
h, w, _ = im.shape
m = mymask.load(MASKS, rid, h, w)
edge = m & ~(np.roll(m, 1, 0) & np.roll(m, -1, 0) & np.roll(m, 1, 1) & np.roll(m, -1, 1))
o = im.copy()
o[m] = 0.55 * o[m] + 0.45 * np.array([255, 0, 0])
o[edge] = [255, 0, 0]
x0, y0, x1, y1 = box
c = Image.fromarray(o[y0:y1, x0:x1].astype(np.uint8))
c = c.resize((int((x1 - x0) * scale), int((y1 - y0) * scale)), Image.LANCZOS)
c.save(out)
print(rid, 'masked share', round(float(m.mean()), 4))
