"""Contact sheet from rgb320_half.raw (frame j at t = 0.5 j s). usage: v_sheet.py raw out.png cols t1 t2 ..."""
import sys
import numpy as np
from PIL import Image, ImageDraw
raw, out, cols = sys.argv[1], sys.argv[2], int(sys.argv[3])
ts = [float(v) for v in sys.argv[4:]]
fr = np.memmap(raw, dtype=np.uint8, mode='r').reshape(-1, 180, 320, 3)
rows = (len(ts) + cols - 1) // cols
sheet = Image.new('RGB', (cols * 322, rows * 194), (0, 0, 0))
dr = ImageDraw.Draw(sheet)
for i, t in enumerate(ts):
    j = int(round(t * 2))
    im = Image.fromarray(np.array(fr[j]))
    x, y = (i % cols) * 322, (i // cols) * 194
    sheet.paste(im, (x, y + 14))
    dr.text((x + 2, y + 1), 't=%.1f s' % (j / 2), fill=(255, 255, 0))
sheet.save(out)
