"""Per-frame global signals: mean RGB, luma, consecutive-frame mean abs diff (160x90 thumbnails)."""
import sys
import numpy as np
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/scripts")
import vidlib

OUT = "/tmp/claude-0/s/285910156668/scratchpad/features/data"
for t in ("featured", "gamescom"):
    a = vidlib.decode(t, 0, 99999, scale=(160, 90)).astype(np.float32)
    np.save("%s/%s_thumbs160.npy" % (OUT, t), a.astype(np.uint8))
    y = 0.2126 * a[..., 0] + 0.7152 * a[..., 1] + 0.0722 * a[..., 2]
    meanrgb = a.mean(axis=(1, 2))
    diff = np.r_[0.0, np.abs(np.diff(y, axis=0)).mean(axis=(1, 2))]
    np.savez("%s/%s_global.npz" % (OUT, t), meanrgb=meanrgb, luma=y.mean(axis=(1, 2)), diff=diff)
    print(t, "frames", a.shape[0])
    # print peaks of diff (candidate cuts) and per-second summary
    idx = np.argsort(diff)[::-1][:25]
    for i in sorted(idx):
        print("  peak n=%d t=%.3f diff=%.2f" % (i, i / 60, diff[i]))
