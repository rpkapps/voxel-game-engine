"""Count short tonal blips (local time-frequency maxima) in 3-16 kHz in a window of the full mix.
Usage: python3 -I blips.py <wav> <t0> <t1>"""
import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/audio-scripts")
import numpy as np
from common import read_wav_f32
x, fs = read_wav_f32(sys.argv[1]); t0, t1 = float(sys.argv[2]), float(sys.argv[3])
m = 0.5 * (x[:, 0] + x[:, 1])
seg = m[int(t0 * fs):int(t1 * fs)]
N, H = 1024, 128
nf = (len(seg) - N) // H
S = np.stack([np.abs(np.fft.rfft(seg[i * H:i * H + N] * np.hanning(N))) for i in range(nf)]).T
S = 20 * np.log10(S + 1e-12)
f = np.fft.rfftfreq(N, 1 / fs)
band = (f >= 3000) & (f <= 16000)
B = S[band]; fb = f[band]
blips = []
for j in range(2, B.shape[1] - 2):
    col = B[:, j]
    for i in range(3, len(col) - 3):
        v = col[i]
        if v == B[i - 2:i + 3, j - 2:j + 3].max() and v - np.median(col[max(0, i - 20):i + 21]) >= 12:
            # duration: frames on either side within 10 dB
            k0 = j
            while k0 > 0 and B[i, k0 - 1] > v - 10: k0 -= 1
            k1 = j
            while k1 < B.shape[1] - 1 and B[i, k1 + 1] > v - 10: k1 += 1
            blips.append((t0 + j * H / fs, fb[i], (k1 - k0 + 1) * H / fs, v))
print("window %.2f-%.2f s: %d blips (prominence >= 12 dB over +-20-bin median, 3-16 kHz)" % (t0, t1, len(blips)))
if blips:
    fr = np.array([b[1] for b in blips]); du = np.array([b[2] for b in blips])
    print("  rate %.1f /s; freq median %.0f Hz [p10 %.0f, p90 %.0f]; duration (10 dB) median %.1f ms [p10 %.1f, p90 %.1f]" % (len(blips) / (t1 - t0), np.median(fr), np.percentile(fr, 10), np.percentile(fr, 90), 1000 * np.median(du), 1000 * np.percentile(du, 10), 1000 * np.percentile(du, 90)))
