"""Decode helpers for the trailer study. Data only: frames are read as raw pixels.

Frame numbers are exact decode-order indices (select filter on n), 60 fps sources.
"""
import subprocess
import numpy as np

SV = "/tmp/claude-0/s/285910156668/scratchpad/steamvid"
SRC = {
    "featured": SV + "/trailer_featured/trailer_featured.mp4",
    "gamescom": SV + "/trailer_gamescom2023/trailer_gamescom2023.mp4",
}
FPS = 60.0


def decode(trailer, n0, n1, crop=None, scale=None, gray=False, fast=True):
    """Frames n0..n1 inclusive. crop=(w,h,x,y) in source pixels, applied before scale=(w,h).

    fast=True seeks on input (-ss, keyframe then accurate decode) with -copyts and selects on pts,
    which equals n/60 exactly in these files (time_base 1/15360, 256 ticks per frame); the window
    is +-0.5 frame. fast=False selects on the decode-order index n from the start of the file.
    Returns uint8 array (N, H, W) if gray else (N, H, W, 3).
    """
    pre = []
    if fast:
        t0 = max(0.0, n0 / FPS - 2.0)
        pre = ["-ss", "%.6f" % t0, "-copyts"]
        vf = ["select='between(t\\,%.6f\\,%.6f)'" % ((n0 - 0.5) / FPS, (n1 + 0.5) / FPS)]
    else:
        vf = ["select='between(n\\,%d\\,%d)'" % (n0, n1)]
    if crop:
        vf.append("crop=%d:%d:%d:%d" % crop)
        w, h = crop[0], crop[1]
    else:
        w, h = 1920, 1080
    if scale:
        vf.append("scale=%d:%d:flags=area" % scale)
        w, h = scale
    pix = "gray" if gray else "rgb24"
    cmd = [
        "ffmpeg", "-hide_banner", "-loglevel", "error"] + pre + ["-i", SRC[trailer],
        "-an", "-vf", ",".join(vf), "-fps_mode", "passthrough",
        "-f", "rawvideo", "-pix_fmt", pix, "-",
    ]
    raw = subprocess.run(cmd, check=True, capture_output=True).stdout
    c = 1 if gray else 3
    n = len(raw) // (w * h * c)
    a = np.frombuffer(raw, dtype=np.uint8)[: n * w * h * c]
    return a.reshape((n, h, w)) if gray else a.reshape((n, h, w, c))


def save_png(path, img):
    """Write an RGB or gray uint8 array as PNG through ffmpeg (no extra deps)."""
    if img.ndim == 2:
        pix, (h, w) = "gray", img.shape
    else:
        pix, (h, w) = "rgb24", img.shape[:2]
    cmd = ["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", "-f", "rawvideo",
           "-pix_fmt", pix, "-s", "%dx%d" % (w, h), "-i", "-", path]
    subprocess.run(cmd, input=np.ascontiguousarray(img).tobytes(), check=True)


def ts(n):
    return "%.3f s" % (n / FPS)
