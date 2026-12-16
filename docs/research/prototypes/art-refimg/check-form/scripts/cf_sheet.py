#!/usr/bin/env python3
"""cf_sheet.py (check-form): 2x2 contact sheet of our own renders at native size, labelled.
usage: cf_sheet.py OUT IMG1 IMG2 [IMG3 IMG4]"""
import sys, os
from PIL import Image, ImageDraw
out, ims = sys.argv[1], sys.argv[2:]
imgs = [Image.open(p).convert("RGB") for p in ims]
w = max(i.width for i in imgs); h = max(i.height for i in imgs)
sheet = Image.new("RGB", (2 * w + 8, 2 * h + 8), (255, 0, 255))
for k, (p, im) in enumerate(zip(ims, imgs)):
    x, y = (k % 2) * (w + 8), (k // 2) * (h + 8)
    sheet.paste(im, (x, y))
    d = ImageDraw.Draw(sheet)
    d.rectangle([x, y, x + 8 * len(os.path.basename(p)) + 6, y + 14], fill=(0, 0, 0))
    d.text((x + 3, y + 2), os.path.basename(p), fill=(255, 255, 0))
sheet.save(out)
