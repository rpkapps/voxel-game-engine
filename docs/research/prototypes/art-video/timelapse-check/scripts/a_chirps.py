"""Own FM-chirp tracker, 2.4-6 kHz. STFT 1024/240 (5 ms hop, 46.9 Hz bins) on mid, chunked.
Per frame: local maxima (+-2 bins) >= 12 dB above that frame's band median, parabolic-interpolated
frequency, at most 3 strongest. Tracks link a peak to the nearest open track within 150 Hz
(30 kHz/s) of its last frequency; a track closes after 1 missing frame. Chirp = track of 25-250 ms
whose |f_end - f_start| / duration >= 3 kHz/s and whose frequency span >= 150 Hz.
usage: python3 -I a_chirps.py data/audio_s16.wav data/chirps.json"""
import sys, os, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from acommon import load_wav_s16, SR

x = load_wav_s16(sys.argv[1]).mean(axis=1)
N, H = 1024, 240
w = np.hanning(N).astype(np.float32)
f = np.fft.rfftfreq(N, 1 / SR)
b0, b1 = np.searchsorted(f, 2400), np.searchsorted(f, 6000)
nfr = 1 + (len(x) - N) // H
peaks = []  # per frame list of (freq)
for s in range(0, nfr, 4096):
    e = min(nfr, s + 4096)
    idx = np.arange(s, e)[:, None] * H + np.arange(N)[None, :]
    P = np.abs(np.fft.rfft(x[idx] * w, axis=1)) ** 2
    D = 10 * np.log10(P[:, b0 - 2:b1 + 2] + 1e-20)
    med = np.median(D[:, 2:-2], axis=1)
    c = D[:, 2:-2]
    lm = (c >= D[:, 1:-3]) & (c >= D[:, :-4]) & (c > D[:, 3:-1]) & (c > D[:, 4:]) & (c >= med[:, None] + 12)
    for r in range(e - s):
        ks = np.where(lm[r])[0]
        if len(ks) > 3:
            ks = ks[np.argsort(-c[r, ks])[:3]]
        fl = []
        for k in ks:
            a_, b_, g_ = D[r, k + 1], D[r, k + 2], D[r, k + 3]
            den = a_ - 2 * b_ + g_
            p = 0.5 * (a_ - g_) / den if den != 0 else 0.0
            fl.append(f[b0 + k] + p * (f[1] - f[0]))
        peaks.append(fl)
open_tr, done = [], []
for i, fl in enumerate(peaks):
    used = set()
    new_open = []
    for tr in open_tr:
        last_f = tr['f'][-1]
        best, bj = 151.0, -1
        for j, fv in enumerate(fl):
            if j in used:
                continue
            d = abs(fv - last_f)
            if d < best:
                best, bj = d, j
        if bj >= 0:
            used.add(bj); tr['f'].append(fl[bj]); tr['i'].append(i); tr['miss'] = 0; new_open.append(tr)
        elif tr['miss'] < 1:
            tr['miss'] += 1; new_open.append(tr)
        else:
            done.append(tr)
    for j, fv in enumerate(fl):
        if j not in used:
            new_open.append({'f': [fv], 'i': [i], 'miss': 0})
    open_tr = new_open
done += open_tr
chirps = []
for tr in done:
    dur = (tr['i'][-1] - tr['i'][0] + 1) * H / SR
    if not (0.025 <= dur <= 0.25):
        continue
    span = max(tr['f']) - min(tr['f'])
    rate = abs(tr['f'][-1] - tr['f'][0]) / dur
    if rate >= 3000 and span >= 150:
        chirps.append([tr['i'][0] * H / SR + N / 2 / SR, dur, min(tr['f']), max(tr['f']), rate])
ct = np.array([c[0] for c in chirps])
res = {'n': len(chirps),
       'per_60s_partA_from_0': np.histogram(ct, bins=[0, 60, 120, 180, 240, 300, 331.5])[0].tolist(),
       'per_60s_partB_from_331.7': np.histogram(ct, bins=[331.7 + 60 * i for i in range(8)] + [798.05])[0].tolist(),
       'dur_ms_med_A_B': [float(np.median([c[1] for c in chirps if c[0] < 331.5]) * 1000), float(np.median([c[1] for c in chirps if c[0] >= 331.7]) * 1000)],
       'fmax_med_A_B': [float(np.median([c[3] for c in chirps if c[0] < 331.5])), float(np.median([c[3] for c in chirps if c[0] >= 331.7]))],
       'rate_med_A_B': [float(np.median([c[4] for c in chirps if c[0] < 331.5])), float(np.median([c[4] for c in chirps if c[0] >= 331.7]))]}
json.dump(res, open(sys.argv[2], 'w'), indent=1)
json.dump(chirps, open(sys.argv[2].replace('.json', '_list.json'), 'w'))
print(json.dumps(res, indent=1))
