"""Independent ambience checks: 2.1-2.2 kHz pulse train, 4-16 kHz floor per walk segment,
and a narrowband FM-element proxy for bird-like chirps (2.4-6 kHz), per 60 s.

STFT 2048/480 (10 ms hop) on mid.
Pulse frames: mean power per bin in 2100-2200 Hz >= 10 dB above the mean of 1900-2050 and 2250-2400 Hz.
Pulses = runs of pulse frames lasting 30-200 ms.
Floor: 4-16 kHz power summed per 0.5 s block, 10th percentile per segment (dB, relative).
FM proxy: frames whose max bin in 2.4-6 kHz is >= 15 dB above that band's median; runs of 2-6
frames (20-60 ms) whose peak frequency moves >= 150 Hz from first to last frame.
usage: python3 -I a_night.py data/audio_s16.wav data/night.json
"""
import sys, os, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from acommon import load_wav_s16, stft_mag, SR

x = load_wav_s16(sys.argv[1])
mid = x.mean(axis=1)
N, H = 2048, 480
M, f, t = stft_mag(mid, N, H)
t = t + N / 2 / SR
fps = SR / H
P = M.astype(np.float64) ** 2
del M
res = {}
def bm(lo, hi):
    s = (f >= lo) & (f <= hi)
    return P[:, s].mean(1)
inb = bm(2100, 2200)
fl = 0.5 * (bm(1900, 2050) + bm(2250, 2400))
ratio = 10 * np.log10((inb + 1e-20) / (fl + 1e-20))
on = ratio >= 10
runs = []
i = 0
n = len(on)
while i < n:
    if on[i]:
        j = i
        while j + 1 < n and on[j + 1]:
            j += 1
        d = (j - i + 1) / fps
        if 0.030 <= d <= 0.200:
            # peak frequency inside 2.0-2.3 kHz at the run's strongest frame
            k = i + int(np.argmax(inb[i:j + 1]))
            s = (f >= 2000) & (f <= 2300)
            fpk = f[s][np.argmax(P[k, s])]
            runs.append([float(t[i]), d, float(fpk)])
        i = j + 1
    else:
        i += 1
rt = np.array([r[0] for r in runs])
res['pulse_count_per_60s_from_0'] = np.histogram(rt, bins=np.arange(0, 840, 60))[0].tolist()
sel = [r for r in runs if 735 <= r[0] < 760]
if len(sel) > 2:
    st = np.array([r[0] for r in sel])
    res['pulses_735_760'] = {'n': len(sel), 'interval_med_s': float(np.median(np.diff(st))),
                             'interval_q25_q75': [float(np.percentile(np.diff(st), 25)), float(np.percentile(np.diff(st), 75))],
                             'dur_med_ms': float(np.median([r[1] for r in sel]) * 1000),
                             'peak_freq_med_hz': float(np.median([r[2] for r in sel]))}
allf = np.array([r[2] for r in runs if r[0] >= 660])
res['pulse_peak_freq_med_hz_after_660'] = float(np.median(allf)) if len(allf) else None
# ACF of the in-band ratio in 735-760 s
m = (t >= 735) & (t < 760)
v = np.maximum(ratio[m], 0); v = v - v.mean()
a = np.correlate(v, v, 'full')[len(v) - 1:]; a = a / a[0]
l0, l1 = int(0.2 * fps), int(1.0 * fps)
k = l0 + int(np.argmax(a[l0:l1]))
res['pulse_ratio_acf_735_760'] = {'period_s': k / fps, 'value': float(a[k])}
# 4-16 kHz floor per segment
hf = P[:, (f >= 4000) & (f <= 16000)].sum(1)
blk = int(0.5 * fps)
nb = len(hf) // blk
hb = hf[:nb * blk].reshape(nb, blk).mean(1)
tb = (np.arange(nb) + 0.5) * blk / fps
segs = {'W1_day_332_615': (332, 615), 'W1a_332_480': (332, 480), 'W1b_480_615': (480, 615),
        'W2a_616_648.6': (616, 648.6), 'W2b_648.6_669.7': (648.6, 669.7), 'W3_night_671_790': (671, 790),
        'A_build_0_331': (0, 331)}
res['floor_4_16k_p10_db'] = {k_: float(10 * np.log10(np.percentile(hb[(tb >= a_) & (tb < b_)], 10))) for k_, (a_, b_) in segs.items()}
# FM proxy
s = (f >= 2400) & (f <= 6000)
Pb = P[:, s]; fb = f[s]
dBb = 10 * np.log10(Pb + 1e-20)
pk = dBb.max(1) - np.median(dBb, axis=1)
pf = fb[np.argmax(Pb, axis=1)]
on2 = pk >= 15
ev = []
i = 0
while i < n:
    if on2[i]:
        j = i
        while j + 1 < n and on2[j + 1] and abs(pf[j + 1] - pf[j]) <= 400:
            j += 1
        L = j - i + 1
        if 2 <= L <= 6 and abs(pf[j] - pf[i]) >= 150:
            ev.append(float(t[i]))
        i = j + 1
    else:
        i += 1
ev = np.array(ev)
res['fm_proxy_per_60s_partA_from_0'] = np.histogram(ev, bins=np.arange(0, 331.5, 60))[0].tolist()
res['fm_proxy_per_60s_partB_from_331.7'] = np.histogram(ev, bins=[331.7 + 60 * i for i in range(8)] + [798.05])[0].tolist()
res['fm_proxy_rate_per_min_A'] = float(((ev < 331.5).sum()) / 331.5 * 60)
json.dump(res, open(sys.argv[2], 'w'), indent=1)
print(json.dumps(res, indent=1))
