"""Frames at event times: for each time t, frames at t - PRE and t + POST (full resolution); the
crop is centred on the largest change between them (static-camera Part A) or the full frame scaled
(moving camera, mode 'full'). Builds one contact sheet per label.

Usage: python3 -I event_frames.py <video> <outdir> <mode: diff|full> <label>:<t1,t2,...> [<label>:<...> ...]
"""
import os
import subprocess
import sys

import numpy as np
from PIL import Image, ImageDraw, ImageFont

video, outdir, mode = sys.argv[1], sys.argv[2], sys.argv[3]
groups = []
for g in sys.argv[4:]:
    lab, ts = g.split(":")
    groups.append((lab, [float(x) for x in ts.split(",") if x]))
PRE, POST = 0.30, 0.40
os.makedirs(outdir, exist_ok=True)
font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf", 22)


def grab(t):
    p = os.path.join(outdir, "f_%.3f.png" % t)
    if not os.path.exists(p):
        subprocess.run(["ffmpeg", "-nostdin", "-v", "error", "-ss", "%.3f" % max(t, 0), "-i", video, "-frames:v", "1",
                        "-y", p], check=True)
    return Image.open(p).convert("RGB")


for lab, ts in groups:
    tiles = []
    for t in ts:
        b = grab(t + POST)
        if mode == "diff":
            a = grab(t - PRE)
            A = np.asarray(a.resize((480, 270)), dtype=np.int16)
            B = np.asarray(b.resize((480, 270)), dtype=np.int16)
            D = np.abs(A - B).sum(-1).astype(np.float64)
            # box-sum over 40x40 px (at 480x270) to find the region with most change
            c = D.cumsum(0).cumsum(1)
            k = 40
            S = c[k:, k:] - c[:-k, k:] - c[k:, :-k] + c[:-k, :-k]
            yy, xx = np.unravel_index(np.argmax(S), S.shape)
            cx, cy = (xx + k / 2) * 4, (yy + k / 2) * 4
            x0 = int(np.clip(cx - 320, 0, 1920 - 640))
            y0 = int(np.clip(cy - 180, 0, 1080 - 360))
            after = b.crop((x0, y0, x0 + 640, y0 + 360)).resize((480, 270))
            before = a.crop((x0, y0, x0 + 640, y0 + 360)).resize((480, 270))
            tile = Image.new("RGB", (640, 360), "white")
            tile = Image.new("RGB", (964, 270), "white")
            tile.paste(before, (0, 0))
            tile.paste(after, (484, 0))
            mx = float(S.max() / (k * k))
            note = "t=%.2f  chg=%.1f  (before | after)" % (t, mx)
        else:
            tile = b.resize((640, 360))
            note = "t=%.2f" % t
        d = ImageDraw.Draw(tile)
        d.rectangle([0, 0, 470 if mode == "diff" else 330, 28], fill=(0, 0, 0))
        d.text((4, 2), note, fill=(255, 255, 0), font=font)
        tiles.append(tile)
    tw, th = tiles[0].size
    ncol = 2 if tw > 700 else 3
    nrow = int(np.ceil(len(tiles) / ncol))
    sheet = Image.new("RGB", ((tw + 6) * ncol, (th + 6) * nrow + 36), "white")
    ImageDraw.Draw(sheet).text((6, 4), lab, fill=(0, 0, 0), font=font)
    for i, tl in enumerate(tiles):
        sheet.paste(tl, ((i % ncol) * (tw + 6), 36 + (i // ncol) * (th + 6)))
    sheet.save(os.path.join(outdir, "sheet_%s.png" % lab))
    print("sheet", lab, len(tiles))
