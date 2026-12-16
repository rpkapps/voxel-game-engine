"""Decode the four reference .webp files to PNG (lossless re-encode of the decoded pixels).
Usage: python3 -I topng.py SRC_DIR OUT_DIR"""
import sys, os, hashlib
from PIL import Image
src, out = sys.argv[1], sys.argv[2]
for n in ("ref1", "ref2", "ref3", "ref4"):
    p = os.path.join(src, n + ".webp")
    im = Image.open(p)
    print(n, im.size, im.mode, getattr(im, "info", {}).keys())
    im.convert("RGB").save(os.path.join(out, n + ".png"))
