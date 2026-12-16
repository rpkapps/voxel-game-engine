"""Per-event features at given onset times (own method), for checking reported event properties.
Excess spectrum = max(0, P[t, t+post] - P[t-150 ms, t-30 ms]) (Hann, 8192-pt FFT), centroid, 5-95 % band.
Envelope: 5 ms RMS, 1 ms hop, of the mid signal band-passed lo-hi; onset search window: the envelope
maximum within [t-10 ms, t+maxatk]; attack = time from the first envelope sample >= pre+6 dB (searching
back from the maximum within [t-30 ms, max]) to the maximum; duration = from that start to the
first sample after the maximum below max(peak-20 dB, pre+1 dB).
usage: python3 -I a_feat.py wav out.json label lo hi post_ms maxatk_ms t1 t2 ...
"""
import sys, os, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from acommon import load_wav_s16, bandpass_fft, SR

wav, out, label = sys.argv[1], sys.argv[2], sys.argv[3]
lo, hi, post, maxatk = float(sys.argv[4]), float(sys.argv[5]), float(sys.argv[6]) / 1000, float(sys.argv[7]) / 1000
times = [float(v) for v in sys.argv[8:]]
mid = load_wav_s16(wav).mean(axis=1).astype(np.float64)
nfft = 8192
fq = np.fft.rfftfreq(nfft, 1 / SR)
def ps(a, b):
    y = mid[a:b]; w = np.hanning(len(y))
    return np.abs(np.fft.rfft(y * w, nfft)) ** 2 / (w ** 2).sum()
rows = []
for t in times:
    i = int(t * SR)
    e = np.maximum(ps(i, i + int(post * SR)) - ps(i - int(0.15 * SR), i - int(0.03 * SR)), 0)
    sel = (fq >= 40) & (fq <= 16000)
    ee, ff = e[sel], fq[sel]
    c = np.cumsum(ee) / ee.sum()
    cen = float((ee * ff).sum() / ee.sum())
    f05 = float(ff[np.searchsorted(c, 0.05)]); f95 = float(ff[min(len(ff) - 1, np.searchsorted(c, 0.95))])
    a0, a1 = i - int(0.3 * SR), i + int(0.8 * SR)
    y = bandpass_fft(mid[a0 - SR // 2:a1 + SR // 2], lo, hi)[SR // 2:SR // 2 + (a1 - a0)]
    win, hop = int(0.005 * SR), int(0.001 * SR)
    cs = np.concatenate([[0.0], np.cumsum(y * y)])
    env = np.sqrt(np.maximum((cs[win::hop] - cs[:-win:hop]) / win, 1e-20))
    et = (np.arange(len(env)) * hop + win / 2) / SR - 0.3  # time rel. to t
    pre = np.median(env[(et >= -0.15) & (et <= -0.03)])
    m = (et >= -0.010) & (et <= maxatk)
    k = np.where(m)[0][np.argmax(env[m])]
    pk = env[k]
    s = k
    while s > 0 and et[s - 1] >= -0.030 and env[s - 1] >= pre * 2.0:
        s -= 1
    lim = max(pk * 0.1, pre * 1.122)
    after = np.where(env[k:] < lim)[0]
    e_end = k + (after[0] if len(after) else len(env) - 1 - k)
    rows.append({'t': t, 'centroid_hz': round(cen), 'f05_hz': round(f05), 'f95_hz': round(f95),
                 'peak_rms5ms_dbfs': round(float(20 * np.log10(pk)), 1), 'pre_dbfs': round(float(20 * np.log10(pre)), 1),
                 'attack_ms': round((et[k] - et[s]) * 1000, 1), 'dur20_ms': round((et[e_end] - et[s]) * 1000, 1)})
def q(key):
    v = np.array([r[key] for r in rows], float)
    return [float(np.percentile(v, p)) for p in (25, 50, 75)]
summ = {k: q(k) for k in ('centroid_hz', 'f05_hz', 'f95_hz', 'peak_rms5ms_dbfs', 'attack_ms', 'dur20_ms')}
res = {'label': label, 'band': [lo, hi], 'post_ms': post * 1000, 'n': len(rows), 'q25_50_75': summ, 'events': rows}
json.dump(res, open(out, 'w'), indent=1)
print(json.dumps({'label': label, 'n': len(rows), 'q25_50_75': summ}, indent=1))
if len(rows) <= 8:
    for r in rows:
        print(r)
