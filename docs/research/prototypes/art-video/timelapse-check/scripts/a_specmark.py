"""Spectrogram with chirp-track markers: python3 -I a_specmark.py wav chirps_list.json t0 dur out.png
2.0-7.0 kHz, STFT 1024/240; red ticks at the top at each detected chirp start, yellow box from fmin to fmax."""
import sys, os, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from PIL import Image, ImageDraw
from acommon import load_wav_s16, stft_mag, SR
x = load_wav_s16(sys.argv[1]).mean(axis=1)
ch = json.load(open(sys.argv[2])); t0, dur = float(sys.argv[3]), float(sys.argv[4])
y = x[int(t0 * SR):int((t0 + dur) * SR)]
M, f, t = stft_mag(y, 1024, 240)
s = (f >= 2000) & (f <= 7000)
D = 20 * np.log10(M[:, s] + 1e-9).T[::-1]
hi = np.percentile(D, 99.5); lo = hi - 55
img = (np.clip((D - lo) / (hi - lo), 0, 1) * 255).astype(np.uint8)
im = Image.fromarray(np.stack([img] * 3, -1)).resize((D.shape[1], D.shape[0] * 4))
dr = ImageDraw.Draw(im)
fs = f[s]
def yof(fr):
    return (len(fs) - 1 - np.searchsorted(fs, fr)) * 4
for c in ch:
    if t0 <= c[0] < t0 + dur:
        xa = int((c[0] - t0) * SR / 240); xb = int((c[0] + c[1] - t0) * SR / 240)
        dr.rectangle([xa, yof(c[3]) - 2, xb, yof(c[2]) + 2], outline=(255, 220, 0))
for k in range(int(dur) + 1):
    xx = int(k * SR / 240); dr.line([xx, im.height - 10, xx, im.height], fill=(255, 0, 0))
im.save(sys.argv[5]); print(im.size)
