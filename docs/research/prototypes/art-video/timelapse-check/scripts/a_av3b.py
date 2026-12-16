"""Event-triggered average of video change around strong audio onsets in the build part.
Audio: linear-magnitude spectral flux (100-16 kHz) on STFT 2048/400 (120 per s; frame centre used).
Onsets: local maxima over +-0.3 s, top 400 by flux, outside dips +-1 s and camera moves.
Video: changed-pixel share (> 6 levels, 64x36) per frame k (change k-1 -> k).
Output: mean share at frame offsets -15..+20 relative to the frame containing the onset, minus the
mean at offsets -30..-16, and the same for 400 random times (control).
usage: python3 -I a_av3.py data/audio_s16.wav data/g64x36.raw data/cuts.json data/av3.json"""
import sys, os, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from acommon import load_wav_s16, stft_mag, SR
mid = load_wav_s16(sys.argv[1]).mean(axis=1)
g = np.fromfile(sys.argv[2], dtype=np.uint8).reshape(-1, 36, 64).astype(np.int16)
cuts = json.load(open(sys.argv[3]))
K = int(331.4 * 30)
vv = np.load(sys.argv[5]); share = np.concatenate([[0.0], vv['frac_gt8'][:K]])  # their 96x54 >8-level series, t=(k)/30 for index k-1
M, f, t = stft_mag(mid[:int(331.5 * SR)], 2048, 400)
tc = t + 1024 / SR
s = (f >= 100) & (f <= 16000)
fl = np.concatenate([[0.0], np.maximum(M[1:, s] - M[:-1, s], 0).sum(1)])
okv = np.ones(len(share), bool)
for a, b, _ in cuts['dips_start_end_minluma']:
    okv[max(0, int((a - 1) * 30)):int((b + 1) * 30) + 1] = False
bad = share > 0.3
okv &= ~(np.convolve(bad.astype(float), np.ones(61), mode='same') > 0)
w = int(0.3 * 120)
cand = [i for i in range(w, len(fl) - w) if fl[i] == fl[i - w:i + w + 1].max()]
cand = [i for i in cand if 40 < int(tc[i] * 30) < K - 40 and okv[int(tc[i] * 30) - 30:int(tc[i] * 30) + 21].all()]
cand.sort(key=lambda i: -fl[i])
top = cand[:400]
offs = np.arange(-15, 21)
def eta(frames):
    rows = []
    for k in frames:
        base = share[k - 30:k - 15].mean()
        rows.append(share[k + offs] - base)
    return np.array(rows).mean(0)
fk = [int(tc[i] * 30) for i in top]
rng = np.random.default_rng(5)
okidx = [k for k in range(40, K - 40) if okv[k - 30:k + 21].all()]
rk = list(rng.choice(okidx, 400, replace=False))
e1, e0 = eta(fk), eta(rk)
res = {'n_onsets': len(fk), 'offsets_frames': offs.tolist(), 'eta_onsets_x1000': [round(v * 1000, 3) for v in e1],
       'eta_random_x1000': [round(v * 1000, 3) for v in e0], 'peak_offset_frames': int(offs[np.argmax(e1)])}
json.dump(res, open(sys.argv[4], 'w'), indent=1)
print(res['n_onsets'], 'peak offset', res['peak_offset_frames'])
for o, a, b in zip(offs, e1, e0): print(o, round(a * 1000, 3), round(b * 1000, 3))
