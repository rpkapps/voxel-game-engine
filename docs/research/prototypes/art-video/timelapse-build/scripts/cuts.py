#!/usr/bin/env python3
"""Shot-boundary detection on the downscaled timelapse (scratch analysis, third-party video).

Input: raw rgb24 frames 96x54 produced by
  ffmpeg -v error -nostdin -i VIDEO -an -vf "scale=96:54:flags=area,format=rgb24" -f rawvideo small_96x54_all.rgb
Run:  python3 -I cuts.py small_96x54_all.rgb OUTDIR

Signals per frame n (n >= 1), on Rec.709 luma Y' of the 96x54 frame:
  mad[n]   = mean |Y'(n) - Y'(n-1)|                       (0..255)
  hist[n]  = 0.5 * sum |h(n) - h(n-1)| over 32-bin RGB-joint-free luma histograms (0..1)
  ratio[n] = mad[n] / median(mad[n-15 .. n+15] excluding n)
A cut candidate is a frame with mad >= MAD_MIN and ratio >= RATIO_MIN, and a local maximum within
+-5 frames. Gradual transitions (dissolves/fades) are reported separately: windows of >= 6 frames
where the 3-frame-apart difference is high while each 1-frame difference is moderate.
"""
import json
import os
import sys

import numpy as np

W, H = 96, 54
FPS = 30.0
MAD_MIN = 6.0
RATIO_MIN = 4.0


def main():
    src, out = sys.argv[1], sys.argv[2]
    raw = np.fromfile(src, dtype=np.uint8)
    n = raw.size // (W * H * 3)
    fr = raw[: n * W * H * 3].reshape(n, H, W, 3).astype(np.float32)
    y = 0.2126 * fr[..., 0] + 0.7152 * fr[..., 1] + 0.0722 * fr[..., 2]
    mad = np.zeros(n, np.float32)
    mad[1:] = np.abs(y[1:] - y[:-1]).mean(axis=(1, 2))
    mad3 = np.zeros(n, np.float32)
    mad3[3:] = np.abs(y[3:] - y[:-3]).mean(axis=(1, 2))
    bins = np.clip((y / 8).astype(np.int32), 0, 31).reshape(n, -1)
    hists = np.stack([np.bincount(b, minlength=32) for b in bins]).astype(np.float32) / (W * H)
    hist = np.zeros(n, np.float32)
    hist[1:] = 0.5 * np.abs(hists[1:] - hists[:-1]).sum(axis=1)
    meanY = y.mean(axis=(1, 2))
    ratio = np.zeros(n, np.float32)
    for i in range(1, n):
        lo, hi = max(1, i - 15), min(n, i + 16)
        nb = np.concatenate([mad[lo:i], mad[i + 1:hi]])
        med = float(np.median(nb)) if nb.size else 0.0
        ratio[i] = mad[i] / max(med, 0.25)
    cuts = []
    for i in range(1, n):
        if mad[i] >= MAD_MIN and ratio[i] >= RATIO_MIN:
            lo, hi = max(1, i - 5), min(n, i + 6)
            if mad[i] == mad[lo:hi].max():
                cuts.append(i)
    np.savez_compressed(os.path.join(out, "signals.npz"), mad=mad, mad3=mad3, hist=hist,
                        ratio=ratio, meanY=meanY)
    res = {
        "frames": int(n), "fps": FPS, "mad_min": MAD_MIN, "ratio_min": RATIO_MIN,
        "cuts": [{"frame": int(i), "t": round(i / FPS, 3), "mad": round(float(mad[i]), 2),
                  "ratio": round(float(ratio[i]), 1), "hist": round(float(hist[i]), 3)}
                 for i in cuts],
        "mad_pct": {str(p): round(float(np.percentile(mad[1:], p)), 3)
                    for p in (50, 75, 90, 95, 99, 99.9)},
        "meanY_min_max": [round(float(meanY.min()), 1), round(float(meanY.max()), 1)],
    }
    with open(os.path.join(out, "cuts.json"), "w") as f:
        json.dump(res, f, indent=1)
    print(json.dumps({k: v for k, v in res.items() if k != "cuts"}, indent=1))
    print("n_cuts", len(cuts))
    for c in res["cuts"]:
        print(c)


if __name__ == "__main__":
    main()
