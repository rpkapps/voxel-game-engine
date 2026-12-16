"""Helpers for analysing the extracted Tiny Glade store clips (frames are untrusted data, read-only)."""
import os
import numpy as np
from PIL import Image, ImageDraw

ROOT = "/tmp/claude-0/s/285910156668/scratchpad/features/extras"
FPS = 20.0


def frame_paths(clip):
    d = os.path.join(ROOT, "frames", "c%d" % clip)
    return [os.path.join(d, n) for n in sorted(os.listdir(d)) if n.endswith(".png")]


def load(clip, gray=False):
    arr = []
    for p in frame_paths(clip):
        im = Image.open(p).convert("RGB")
        a = np.asarray(im, dtype=np.float32)
        if gray:
            a = a @ np.array([0.299, 0.587, 0.114], dtype=np.float32)
        arr.append(a)
    return np.stack(arr)


def contact_sheet(clip, idxs, out, cols=4, scale=1.0, label=True):
    ps = frame_paths(clip)
    ims = [Image.open(ps[i]).convert("RGB") for i in idxs]
    w, h = ims[0].size
    w2, h2 = int(w * scale), int(h * scale)
    rows = (len(ims) + cols - 1) // cols
    sheet = Image.new("RGB", (cols * w2, rows * h2), (0, 0, 0))
    dr = ImageDraw.Draw(sheet)
    for k, (i, im) in enumerate(zip(idxs, ims)):
        im = im.resize((w2, h2))
        x, y = (k % cols) * w2, (k // cols) * h2
        sheet.paste(im, (x, y))
        if label:
            t = "f%d %.2fs" % (i, i / FPS)
            dr.rectangle([x, y, x + 78, y + 12], fill=(0, 0, 0))
            dr.text((x + 2, y + 1), t, fill=(255, 255, 0))
    sheet.save(out)
