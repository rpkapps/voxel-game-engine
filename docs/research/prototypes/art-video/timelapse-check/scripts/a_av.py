"""Independent audio-video coupling check in the build part (0-331.4 s), and spectra of named events.

Audio onset series: log-spectral flux (100-16000 Hz) with STFT 2048 and hop 1600 (one video frame);
frame k covers samples [k*1600, k*1600+2048). Video series: share of 64x36 grey pixels whose
|frame k - frame k-1| > 6 levels. Frames within 0.5 s of a luma dip and camera-move frames
(mean |diff| > 1.0) are dropped. Pearson correlation at lags -15..+15 frames
(positive lag = video after audio). Null: 300 circular shifts of the audio series by 10-300 s;
statistic = max over lags.
Event spectra: excess spectrum [t, t+100 ms] minus [t-150, t-30 ms], centroid and 5-95 % band.
usage: python3 -I a_av.py data/audio_s16.wav data/g64x36.raw data/cuts.json data/av.json
"""
import sys, os, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from acommon import load_wav_s16, stft_mag, SR

x = load_wav_s16(sys.argv[1])
mid = x.mean(axis=1)
W, Hh = 64, 36
g = np.fromfile(sys.argv[2], dtype=np.uint8)
nv = g.size // (W * Hh)
g = g[:nv * W * Hh].reshape(nv, Hh, W).astype(np.int16)
cuts = json.load(open(sys.argv[3]))
K = int(331.4 * 30)
d = np.abs(np.diff(g[:K + 1], axis=0))  # d[k-1] = |g[k]-g[k-1]|
vid = np.concatenate([[0.0], (d > 6).mean(axis=(1, 2))])
madv = np.concatenate([[0.0], d.mean(axis=(1, 2))])
M, f, t = stft_mag(mid[:int(331.5 * SR)], 2048, 1600)
L = 20 * np.log10(M + 1e-6)
s = (f >= 100) & (f <= 16000)
fl = np.concatenate([[0.0], np.maximum(L[1:, s] - L[:-1, s], 0).sum(1)])
n = min(len(fl), len(vid))
fl, vid, madv = fl[:n], vid[:n], madv[:n]
ok = np.ones(n, bool)
for a, b, _ in cuts['dips_start_end_minluma']:
    ok[max(0, int((a - 0.5) * 30)):int((b + 0.5) * 30) + 1] = False
ok &= madv <= 1.0
ok[:20] = False
res = {'n_frames_used': int(ok.sum()), 'n_frames': int(n)}
def xc(a, v, lags):
    out = []
    for lag in lags:
        if lag >= 0:
            aa, vv, mm = a[:n - lag], v[lag:], ok[:n - lag] & ok[lag:]
        else:
            aa, vv, mm = a[-lag:], v[:n + lag], ok[-lag:] & ok[:n + lag]
        out.append(float(np.corrcoef(aa[mm], vv[mm])[0, 1]))
    return out
lags = list(range(-15, 16))
c = xc(fl, vid, lags)
res['corr_by_lag'] = dict(zip([str(l) for l in lags], [round(v, 4) for v in c]))
res['corr_lag0'] = c[15]
res['corr_max'] = max(c); res['lag_of_max_frames'] = lags[int(np.argmax(c))]
rng = np.random.default_rng(20261216)
null = []
for _ in range(300):
    sh = int(rng.integers(300, 9000))
    null.append(max(xc(np.roll(fl, sh), vid, lags)))
res['null_max_over_lags_p50_p95_p99'] = [float(np.percentile(null, q)) for q in (50, 95, 99)]
# event spectra
def excess(tt):
    i = int(tt * SR)
    nfft = 8192
    fq = np.fft.rfftfreq(nfft, 1 / SR)
    def ps(a, b):
        y = mid[a:b].astype(np.float64); w = np.hanning(len(y))
        return np.abs(np.fft.rfft(y * w, nfft)) ** 2 / (w ** 2).sum()
    e = np.maximum(ps(i, i + int(0.1 * SR)) - ps(i - int(0.15 * SR), i - int(0.03 * SR)), 0)
    sel = (fq >= 50) & (fq <= 16000)
    e, fq = e[sel], fq[sel]
    c_ = np.cumsum(e) / e.sum()
    return {'centroid_hz': round(float((e * fq).sum() / e.sum())), 'f05_hz': round(float(fq[np.searchsorted(c_, 0.05)])),
            'f95_hz': round(float(fq[min(len(fq) - 1, np.searchsorted(c_, 0.95))]))}
evs = {'A5_26.04': 26.04, 'A5_162.48': 162.48, 'A5_42.31': 42.31, 'A5_32.30': 32.30, 'A5_80.62': 80.62, 'A5_269.50': 269.50,
       'low_5.323': 5.323, 'low_14.518': 14.518, 'low_13.981': 13.981, 'low_175.244': 175.244, 'low_177.208': 177.208}
res['event_excess_spectra'] = {k: excess(v) for k, v in evs.items()}
json.dump(res, open(sys.argv[4], 'w'), indent=1)
print(json.dumps(res, indent=1))
