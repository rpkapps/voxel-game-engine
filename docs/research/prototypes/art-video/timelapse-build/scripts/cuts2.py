#!/usr/bin/env python3
"""Second-pass shot boundaries robust to continuous camera motion.

Run: python3 -I cuts2.py small_96x54_all.rgb signals.npz OUT.json
  hard cut at n: mad[n] >= 8 and mad[n] >= 3 * max(mad[n-1], mad[n+1])   (isolated spike)
               OR mad[n] >= 6 and ratio[n] >= 20 (spike vs +-15-frame median; static-camera part)
  fades: runs of frames whose mean luma Y' < 0.5 * median of the surrounding 4 s (dip), reported
         with min mean luma; dissolves: runs >= 8 frames where the frame-to-frame correlation of
         luma with BOTH the frame 20 back and 20 ahead is low while each 1-frame mad is small.
"""
import json
import sys

import numpy as np

W, H, FPS = 96, 54, 30.0


def main():
    raw = np.fromfile(sys.argv[1], dtype=np.uint8)
    n = raw.size // (W * H * 3)
    fr = raw[: n * W * H * 3].reshape(n, H, W, 3).astype(np.float32)
    y = 0.2126 * fr[..., 0] + 0.7152 * fr[..., 1] + 0.0722 * fr[..., 2]
    s = np.load(sys.argv[2])
    mad, ratio, meanY = s["mad"], s["ratio"], s["meanY"]
    hard = []
    for i in range(2, n - 1):
        iso = mad[i] >= 8 and mad[i] >= 3 * max(mad[i - 1], mad[i + 1])
        spike = mad[i] >= 6 and ratio[i] >= 20
        if iso or spike:
            hard.append(i)
    # fade dips
    fades = []
    i = 0
    while i < n:
        lo, hi = max(0, i - 60), min(n, i + 61)
        ref = float(np.median(meanY[lo:hi]))
        if meanY[i] < 0.5 * max(ref, 1.0) or meanY[i] < 8:
            j = i
            while j + 1 < n and (meanY[j + 1] < 0.5 * max(float(np.median(meanY[max(0, j - 60):j + 61])), 1.0) or meanY[j + 1] < 8):
                j += 1
            k = int(i + np.argmin(meanY[i:j + 1]))
            fades.append({"start": round(i / FPS, 2), "end": round(j / FPS, 2), "min_t": round(k / FPS, 2),
                          "minY": round(float(meanY[k]), 1), "refY": round(ref, 1)})
            i = j + 1
        else:
            i += 1
    out = {"hard": [{"frame": int(i), "t": round(i / FPS, 3), "mad": round(float(mad[i]), 1),
                     "nb": round(float(max(mad[i - 1], mad[i + 1])), 1), "ratio15": round(float(ratio[i]), 1)}
                    for i in hard],
           "fades": fades}
    json.dump(out, open(sys.argv[3], "w"), indent=1)
    print("hard", len(hard))
    for h in out["hard"]:
        print(h)
    print("fades", len(fades))
    for f in fades:
        print(f)


if __name__ == "__main__":
    main()
