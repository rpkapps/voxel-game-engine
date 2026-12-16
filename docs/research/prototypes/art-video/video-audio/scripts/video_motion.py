"""Per-frame luma change of a trailer at 60 fps, 192x108 gray (ffmpeg pipe -> numpy).
Usage: python3 -I video_motion.py <video> <out.npz>"""
import subprocess, sys
import numpy as np
W, H = 192, 108
vid, out = sys.argv[1], sys.argv[2]
p = subprocess.run(["ffmpeg", "-v", "error", "-i", vid, "-vf", "scale=%d:%d,format=gray" % (W, H),
                    "-f", "rawvideo", "-"], capture_output=True, check=True)
fr = np.frombuffer(p.stdout, dtype=np.uint8).reshape(-1, H, W).astype(np.float32)
n = fr.shape[0]
d = np.abs(fr[1:] - fr[:-1])
glob = d.mean(axis=(1, 2))
# 12 x 12 grid of 16x9 cells: max over cells of mean cell change
cells = d.reshape(n - 1, 12, 9, 12, 16).mean(axis=(2, 4))
cmax = cells.reshape(n - 1, -1).max(1)
cmed = np.median(cells.reshape(n - 1, -1), axis=1)
luma = fr.mean(axis=(1, 2))
t = np.arange(1, n) / 60.0  # change between frame k-1 and k, assigned to time of frame k
np.savez_compressed(out, t=t, glob=glob, cmax=cmax, cmed=cmed, luma=luma, nframes=n)
print("frames", n, "global change median %.2f p99 %.2f max %.2f" % (np.median(glob), np.percentile(glob, 99), glob.max()))
cuts = np.where(glob > 25)[0]
print("frames with global mean |diff| > 25 (cut candidates):", [round(float(t[i]), 3) for i in cuts])
