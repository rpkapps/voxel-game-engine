"""Spectrogram PNG: python3 -I a_spec.py wav t0 dur fmin fmax out.png [nfft hop]
Linear frequency axis, dB scale clipped to the 99.5th percentile minus 60 dB. White tick rows every
1 s at the bottom; horizontal grey lines every 1 kHz."""
import sys, os
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from PIL import Image
from acommon import load_wav_s16, stft_mag, SR

wav, t0, dur, fmin, fmax, out = sys.argv[1], float(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4]), float(sys.argv[5]), sys.argv[6]
nfft = int(sys.argv[7]) if len(sys.argv) > 7 else 1024
hop = int(sys.argv[8]) if len(sys.argv) > 8 else 240
x = load_wav_s16(wav).mean(axis=1)
y = x[int(t0 * SR):int((t0 + dur) * SR)]
M, f, t = stft_mag(y, nfft, hop)
s = (f >= fmin) & (f <= fmax)
D = 20 * np.log10(M[:, s] + 1e-9).T[::-1]
hi = np.percentile(D, 99.5); lo = hi - 60
img = (np.clip((D - lo) / (hi - lo), 0, 1) * 255).astype(np.uint8)
rgb = np.stack([img] * 3, -1)
fs = f[s][::-1]
for k in range(int(np.ceil(fmin / 1000)), int(fmax // 1000) + 1):
    r = int(np.argmin(np.abs(fs - k * 1000)))
    rgb[r, ::4] = [0, 160, 255]
fr = SR / hop
for k in range(int(dur) + 1):
    c = int(k * fr)
    if c < rgb.shape[1]:
        rgb[-12:, c] = [255, 0, 0]
im = Image.fromarray(rgb)
im = im.resize((im.width, im.height * 2)) if im.height < 300 else im
if im.width > 2400:
    im = im.resize((2400, im.height))
im.save(out)
print(out, im.size, 'rows top=%.0f Hz bottom=%.0f Hz' % (fs[0], fs[-1]))
