"""AV coupling variants (build part). Exclusion: luma dips +-0.5 s and frames whose changed-pixel share
(> 6 levels, 64x36) exceeds 0.3, with +-15 frame neighbourhoods (camera moves).
Audio per video frame k: STFT 2048/1600 on mid; variants: log-flux (dB, 100-16 kHz), linear magnitude flux,
and frame energy rise (dB). Video: changed share (> 6 levels) raw, and log1p(1000*share).
Pearson r at lags -15..+15 frames (positive = video after audio); null = max over lags under 300 circular
audio shifts of 10-300 s.
usage: python3 -I a_av2.py data/audio_s16.wav data/g64x36.raw data/cuts.json data/av2.json"""
import sys, os, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from acommon import load_wav_s16, stft_mag, SR
mid = load_wav_s16(sys.argv[1]).mean(axis=1)
g = np.fromfile(sys.argv[2], dtype=np.uint8).reshape(-1, 36, 64).astype(np.int16)
cuts = json.load(open(sys.argv[3]))
K = int(331.4 * 30)
d = np.abs(np.diff(g[:K + 1], axis=0))
share = np.concatenate([[0.0], (d > 6).mean(axis=(1, 2))])
M, f, t = stft_mag(mid[:int(331.5 * SR)], 2048, 1600)
s = (f >= 100) & (f <= 16000)
L = 20 * np.log10(M[:, s] + 1e-6)
A = {'logflux': np.concatenate([[0.0], np.maximum(L[1:] - L[:-1], 0).sum(1)]),
     'linflux': np.concatenate([[0.0], np.maximum(M[1:, s] - M[:-1, s], 0).sum(1)])}
e = 10 * np.log10((M[:, s] ** 2).sum(1) + 1e-12)
A['energy_rise_db'] = np.concatenate([[0.0], np.maximum(e[1:] - e[:-1], 0)])
A['log1p_linflux'] = np.log1p(A['linflux'] / np.median(A['linflux']))
n = min(len(share), len(e) + 0)
for k in A: A[k] = A[k][:n]
share = share[:n]
Vs = {'share': share, 'log1p_share': np.log1p(1000 * share)}
ok = np.ones(n, bool)
for a, b, _ in cuts['dips_start_end_minluma']:
    ok[max(0, int((a - 0.5) * 30)):int((b + 0.5) * 30) + 1] = False
bad = share > 0.3
ok &= ~(np.convolve(bad.astype(float), np.ones(31), mode='same') > 0)
ok[:20] = False
lags = list(range(-15, 16))
def xc(a, v):
    out = []
    for lag in lags:
        if lag >= 0:
            aa, vv, mm = a[:n - lag], v[lag:], ok[:n - lag] & ok[lag:]
        else:
            aa, vv, mm = a[-lag:], v[:n + lag], ok[-lag:] & ok[:n + lag]
        out.append(float(np.corrcoef(aa[mm], vv[mm])[0, 1]))
    return out
res = {'n_used': int(ok.sum())}
rng = np.random.default_rng(1216)
shifts = rng.integers(300, 9000, 300)
for an, a in A.items():
    for vn, v in Vs.items():
        c = xc(a, v)
        null = [max(xc(np.roll(a, int(sh)), v)) for sh in shifts]
        key = an + '__' + vn
        res[key] = {'r_lag0': round(c[15], 4), 'r_max': round(max(c), 4), 'lag_max': lags[int(np.argmax(c))],
                    'r_lag_m2_to_p8': [round(x, 3) for x in c[13:24]],
                    'null_p95_p99': [round(float(np.percentile(null, 95)), 4), round(float(np.percentile(null, 99)), 4)]}
        print(key, res[key], flush=True)
json.dump(res, open(sys.argv[4], 'w'), indent=1)
