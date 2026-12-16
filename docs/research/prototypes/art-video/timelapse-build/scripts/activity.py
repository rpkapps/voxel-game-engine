#!/usr/bin/env python3
"""Per-second build activity in the static-camera timelapse shots.

Run: python3 -I activity.py FRAMES_DIR OUT.json
Input: frames/s1/s_%04d.jpg (640x360, s_k at t = k + 0.467 s). Each frame is box-downscaled to
160x90 and converted to OKLab (functions copied from art/stats.py).
For the step k -> k+1 inside one shot (no shot boundary between them):
  d1 = |Lab(k+1) - Lab(k)| (Euclidean, OKLab units), d2 = |Lab(k+2) - Lab(k+1)|
  changed  = d1 > 0.06            (a visible step: ~6 OKLab-L percent or a hue/chroma jump)
  persist  = changed and |Lab(k+2) - Lab(k)| > 0.06  (still different one second later; removes
             one-frame flicker such as birds, cursors, sparkles)
  act[k]   = share of the 160x90 pixels with persist (0..1)
Shots (start, end in s) come from cuts2.json fades; steps that touch a fade are skipped.
"""
import json
import os
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from artstats import linear_to_oklab, srgb_to_linear  # noqa: E402

SHOTS = [(0.5, 45.07), (45.13, 61.6), (61.7, 89.07), (89.17, 124.8), (124.9, 131.23),
         (131.3, 197.5), (197.57, 212.77), (212.87, 229.57), (229.63, 266.0),
         (266.07, 295.4), (295.5, 309.43), (309.47, 331.57)]


def lab_of(path):
    im = Image.open(path).convert("RGB").resize((160, 90), Image.BOX)
    a = np.asarray(im).astype(np.float64) / 255.0
    return linear_to_oklab(srgb_to_linear(a).reshape(-1, 3)).reshape(90, 160, 3)


def main():
    d, out = sys.argv[1], sys.argv[2]
    labs = {}
    res = []
    for si, (s0, s1) in enumerate(SHOTS):
        ks = [k for k in range(0, 340) if s0 + 0.1 < k + 0.467 < s1 - 0.1]
        for k in ks:
            if k + 2 not in ks:
                continue
            for j in (k, k + 1, k + 2):
                if j not in labs:
                    labs[j] = lab_of(os.path.join(d, f"s_{j:04d}.jpg"))
            d1 = np.linalg.norm(labs[k + 1] - labs[k], axis=2)
            d02 = np.linalg.norm(labs[k + 2] - labs[k], axis=2)
            per = (d1 > 0.06) & (d02 > 0.06)
            ys, xs = np.nonzero(per)
            res.append({"shot": si, "k": k, "t": round(k + 0.467, 3), "act": round(float(per.mean()), 5),
                        "bbox": [int(xs.min()), int(ys.min()), int(xs.max()), int(ys.max())] if xs.size else None})
    json.dump({"shots": SHOTS, "steps": res}, open(out, "w"), indent=0)
    acts = np.array([r["act"] for r in res])
    print("steps", len(res), "share of steps with act>0.001:", round(float((acts > 0.001).mean()), 3),
          ">0.005:", round(float((acts > 0.005).mean()), 3), ">0.02:", round(float((acts > 0.02).mean()), 3))
    for si in range(len(SHOTS)):
        a = np.array([r["act"] for r in res if r["shot"] == si])
        if a.size:
            print(si, SHOTS[si], "steps", a.size, "active(>0.001)", int((a > 0.001).sum()),
                  "sum act", round(float(a.sum()), 3), "max", round(float(a.max()), 3))


if __name__ == "__main__":
    main()
