"""Zoomed log-frequency spectrogram of a time window.

Usage: python3 -I zoomspec.py <track.wav> <start_s> <dur_s> <out.png> [nfft] [hop] [fmin] [fmax] [channel: mid|side|L|R]
"""
import sys

sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np  # noqa: E402
from PIL import Image, ImageDraw, ImageFont  # noqa: E402

wav, t0, dur, out = sys.argv[1], float(sys.argv[2]), float(sys.argv[3]), sys.argv[4]
nfft = int(sys.argv[5]) if len(sys.argv) > 5 else 2048
hop = int(sys.argv[6]) if len(sys.argv) > 6 else 256
fmin = float(sys.argv[7]) if len(sys.argv) > 7 else 40
fmax = float(sys.argv[8]) if len(sys.argv) > 8 else 20000
chan = sys.argv[9] if len(sys.argv) > 9 else "mid"
fs = 48000
# read only the needed region of the float32 WAV (header found by scanning chunks)
with open(wav, "rb") as f:
    head = f.read(4096)
pos = 12
while True:
    cid = head[pos:pos + 4]
    size = int.from_bytes(head[pos + 4:pos + 8], "little")
    if cid == b"fmt ":
        nch = int.from_bytes(head[pos + 10:pos + 12], "little")
    if cid == b"data":
        data_off = pos + 8
        break
    pos += 8 + size + (size & 1)
mm = np.memmap(wav, dtype="<f4", mode="r", offset=data_off)
mm = mm[: (len(mm) // nch) * nch].reshape(-1, nch)
if nch == 1:
    mm = np.repeat(mm, 2, axis=1)
a, b = int(t0 * fs), int((t0 + dur) * fs)
seg = np.asarray(mm[a:b], dtype=np.float64)
s = {"mid": seg.mean(1), "side": 0.5 * (seg[:, 0] - seg[:, 1]), "L": seg[:, 0], "R": seg[:, 1]}[chan]
w = np.hanning(nfft + 1)[:-1]
nfr = 1 + (len(s) - nfft) // hop
idx = np.arange(nfft)[None, :] + hop * np.arange(nfr)[:, None]
P = np.abs(np.fft.rfft(s[idx] * w, axis=1)).T ** 2
freqs = np.fft.rfftfreq(nfft, 1 / fs)
nb = 300
edges = np.geomspace(fmin, fmax, nb + 1)
img = np.zeros((nb, nfr))
for i in range(nb):
    sel = (freqs >= edges[i]) & (freqs < edges[i + 1])
    img[i] = P[sel].mean(0) if sel.any() else P[np.argmin(np.abs(freqs - np.sqrt(edges[i] * edges[i + 1])))]
imdb = 10 * np.log10(img + 1e-20)
top = np.percentile(imdb, 99.7)
v = np.clip((imdb - (top - 70)) / 70, 0, 1)[::-1]
W = min(1600, nfr)
ci = (np.arange(nfr) * W // nfr)
cols = np.zeros((nb, W))
cnt = np.bincount(ci, minlength=W)
for i in range(nb):
    cols[i] = np.bincount(ci, weights=v[i], minlength=W) / np.maximum(cnt, 1)
v = cols
rgb = np.stack([np.clip(2 * v - 0.6, 0, 1), np.clip(1.8 * v - 0.4, 0, 1),
                np.clip(np.where(v < 0.5, 2 * v, 2 - 2 * v) + np.clip(3 * v - 2, 0, 1), 0, 1)], -1)
pic = np.repeat((rgb * 255).astype(np.uint8), 2, axis=0)
im = Image.new("RGB", (W + 60, 2 * nb + 30), "white")
im.paste(Image.fromarray(pic), (60, 0))
d = ImageDraw.Draw(im)
font = ImageFont.truetype("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", 11)
for fz in (50, 100, 200, 500, 1000, 2000, 5000, 10000, 20000):
    if fmin <= fz <= fmax:
        r = 2 * (nb - 1 - int(np.searchsorted(edges, fz)))
        d.line([52, r, 60, r], fill="black")
        d.text((2, r - 6), "%g" % fz, fill="black", font=font)
step = 1 if dur <= 10 else (5 if dur <= 60 else 30)
for tt in np.arange(np.ceil(t0 / step) * step, t0 + dur + 1e-9, step):
    x = 60 + (tt - t0) / dur * W
    d.line([x, 2 * nb, x, 2 * nb + 6], fill="black")
    d.text((x - 12, 2 * nb + 10), "%gs" % tt, fill="black", font=font)
if len(sys.argv) > 10:  # event markers from an events.json (red ticks at the top, cluster digit if present)
    import json
    ev = json.load(open(sys.argv[10]))["events"]
    for e_ in ev:
        if t0 <= e_["t"] < t0 + dur:
            x = 60 + (e_["t"] - t0) / dur * W
            d.line([x, 0, x, 14], fill=(255, 0, 0), width=2)
            if "cluster" in e_:
                d.text((x + 2, 14), str(e_["cluster"]), fill=(255, 80, 80), font=font)
im.save(out)
print(out, "frames", nfr, "top_db", round(float(top), 1))
