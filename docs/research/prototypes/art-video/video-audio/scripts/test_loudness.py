import sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/audio-scripts")
import numpy as np
from common import *
fs = 48000
t = np.arange(20 * fs) / fs
a = 10 ** (-23 / 20)
s = a * np.sin(2 * np.pi * 1000 * t)
x = np.stack([s, s], 1)
h = k_weight_ir()
print("stereo 1k -23 dBFS: integrated %.3f LUFS (expect -23.0)" % integrated_loudness(k_weight(x, h), fs))
x1 = np.stack([np.sin(2*np.pi*1000*t), np.zeros_like(t)], 1)
print("mono-in-L 1k 0 dBFS: %.3f LUFS (expect -3.01)" % integrated_loudness(k_weight(x1, h), fs))
# K-weighting magnitude at a few frequencies vs report 10 table
H = np.fft.rfft(h, 1 << 20); f = np.fft.rfftfreq(1 << 20, 1 / fs)
for fq in [31.5, 100, 1000, 2000, 4000, 10000]:
    print(fq, "%.3f dB" % (20 * np.log10(abs(H[np.argmin(abs(f - fq))]))))
# EBU Tech 3341 case: 1 kHz -20 dBFS 20 s then -30 dBFS 20 s ... (case 3 approx): expect -23.0? skip
# true peak of sine at fs/4 with 45 deg phase: sample peak 0.707, true peak 1.0 -> 0 dBTP
n = np.arange(48000)
y = np.sin(2*np.pi*0.25*n + np.pi/4)
print("sample peak %.3f dBFS, true peak %.3f dBTP (expect 0.0)" % (20*np.log10(abs(y).max()), true_peak_dbtp(y[:, None])))
