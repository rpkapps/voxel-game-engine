"""Independent check: levels, sustained-partial ("tonal persistence") fraction per window, part boundary.

Method (differs from the audio report's HPSS): STFT 4096/1024 (85 ms / 21.3 ms) on mid (L+R)/2.
A bin is a spectral peak if it is a local max over +-2 bins and >= 12 dB above a 41-bin moving
average of the dB spectrum. A peak "persists" if a peak lies within +-1 bin in each of the next 8
frames (>= 170 ms). Persistent fraction = power in persistent-peak bins (+-1 bin) / total power,
over 100-4000 Hz. Also: per-window pitch-class entropy from persistent peaks.
usage: python3 -I a_tonal.py data/audio_s16.wav data/tonal.json
"""
import sys, os, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from acommon import load_wav_s16, stft_mag, SR

wav, out = sys.argv[1], sys.argv[2]
x = load_wav_s16(wav)
res = {}
res['n_samples'] = int(len(x))
res['duration_s'] = len(x) / SR
res['sample_peak_dbfs'] = float(20 * np.log10(np.abs(x).max()))
mid = x.mean(axis=1)
cut = int(331.5 * SR)
for name, seg in (('A', mid[:cut]), ('B', mid[cut:])):
    res['rms_dbfs_mid_' + name] = float(10 * np.log10(np.mean(seg.astype(np.float64) ** 2)))

N, H = 4096, 1024
M, f, t = stft_mag(mid, N, H)
M = M[:, :420]; f = f[:420]  # keep 0-4.9 kHz (enough for 100-4000 Hz plus floor margin)
P = M.astype(np.float64) ** 2
band = (f >= 100) & (f <= 4000)
bi = np.where(band)[0]
dB = 10 * np.log10(P + 1e-20)
# 41-bin moving average of dB along frequency
k = 41
ker = np.ones(k) / k
floor = np.apply_along_axis(lambda r: np.convolve(r, ker, mode='same'), 1, dB)
lm = (dB[:, 2:-2] >= dB[:, 1:-3]) & (dB[:, 2:-2] >= dB[:, :-4]) & (dB[:, 2:-2] >= dB[:, 3:-1]) & (dB[:, 2:-2] >= dB[:, 4:])
pk = np.zeros_like(dB, dtype=bool)
pk[:, 2:-2] = lm & (dB[:, 2:-2] >= floor[:, 2:-2] + 12)
# dilate peaks by +-1 bin for continuation test
pkd = pk.copy()
pkd[:, 1:] |= pk[:, :-1]
pkd[:, :-1] |= pk[:, 1:]
L = 8
persist = pk.copy()
for j in range(1, L + 1):
    nxt = np.zeros_like(pk)
    nxt[:-j] = pkd[j:]
    persist &= nxt
# mark +-1 bins around persistent peaks
pm = persist.copy()
pm[:, 1:] |= persist[:, :-1]
pm[:, :-1] |= persist[:, 1:]
pb = P[:, bi]
frac = (pb * pm[:, bi]).sum(1) / (pb.sum(1) + 1e-30)
# pitch classes from persistent peaks >= 100 Hz (weighted by power)
fpk = f.copy(); fpk[0] = 1
pc = np.mod(np.round(12 * np.log2(fpk / 440.0)), 12).astype(int)
cents = 1200 * np.log2(fpk / 440.0)
dev = cents - 100 * np.round(cents / 100)

def win_stats(t0, t1):
    m = (t >= t0) & (t < t1)
    fr = frac[m]
    w = (P[m] * persist[m])[:, bi]
    chroma = np.zeros(12)
    for c in range(12):
        chroma[c] = w[:, pc[bi] == c].sum()
    tot = chroma.sum()
    if tot > 0:
        p = chroma / tot
        ent = float(-(p[p > 0] * np.log2(p[p > 0])).sum())
    else:
        ent = None
    return float(np.median(fr)), float(np.mean(fr)), ent

wins = []
for t0 in np.arange(0, 798.05 - 5, 2.5):
    med, mean, ent = win_stats(t0, t0 + 5)
    wins.append({'t0': float(t0), 'persist_med': med, 'persist_mean': mean, 'pc_entropy_bits': ent})
res['windows'] = wins
for name, (a, b) in (('A', (0, 331.5)), ('B', (331.5, 798.1))):
    W = [w for w in wins if w['t0'] >= a and w['t0'] + 5 <= b]
    pm_ = np.array([w['persist_mean'] for w in W])
    en = np.array([w['pc_entropy_bits'] for w in W if w['pc_entropy_bits'] is not None])
    res['part_' + name] = {
        'n_windows': len(W),
        'persist_mean_p10_p50_p90': [float(np.percentile(pm_, q)) for q in (10, 50, 90)],
        'pc_entropy_p10_p50_p90': [float(np.percentile(en, q)) for q in (10, 50, 90)],
        'windows_persist_mean_gt_0.3': int((pm_ > 0.3).sum()),
    }
    # tuning of persistent peaks >= 250 Hz, power weighted, circular mean in cents
    m = (t >= a) & (t < b)
    sel = (f >= 250) & (f <= 4000)
    w = (P[m][:, sel] * persist[m][:, sel]).sum(0)
    ang = 2 * np.pi * dev[sel] / 100
    z = (w * np.exp(1j * ang)).sum() / (w.sum() + 1e-30)
    res['part_' + name]['tuning_mean_cents'] = float(np.angle(z) * 100 / (2 * np.pi))
    res['part_' + name]['tuning_resultant'] = float(np.abs(z))
# boundary: persistent fraction in 0.5 s steps 320-340 s
bnd = []
for t0 in np.arange(320, 340, 0.5):
    m = (t >= t0) & (t < t0 + 0.5)
    bnd.append([float(t0), float(frac[m].mean())])
res['boundary_320_340'] = bnd
np.savez_compressed(out.replace('.json', '.npz'), frac=frac.astype(np.float32), t=t)
json.dump(res, open(out, 'w'), indent=1)
print(json.dumps({k: v for k, v in res.items() if k not in ('windows',)}, indent=1))
