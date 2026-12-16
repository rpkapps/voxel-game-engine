"""Independent footstep check for Part B (331.7-798 s).

Onsets: 150-2500 Hz log-spectral flux (STFT 1024/240, 5 ms hop, dB difference over 2 frames),
peaks = local max within +-40 ms above (0.5 s block median + 3*MAD of the surrounding +-2 s).
Per event: "excess" spectrum = max(0, mean power [t, t+80 ms] - mean power [t-120, t-20 ms]),
its centroid and 5-95 % energy band; attack and -20 dB duration from a 5 ms RMS envelope (1 ms hop)
of the 100-4000 Hz band-passed mid signal, relative to the pre-onset level.
Footstep-like: excess centroid <= 1500 Hz and excess level >= -45 dBFS-equivalent.
Periodic set: footstep-like events with a footstep-like neighbour at P*(1 +- 0.15), P from the ACF.
Reuse: 120 ms snippets from t-5 ms, band 100-4000 Hz, raw mid, NCC max over +-3 ms.
usage: python3 -I a_steps.py data/audio_s16.wav data/steps.json
"""
import sys, os, json
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from acommon import load_wav_s16, stft_mag, bandpass_fft, ncc_max, SR

x = load_wav_s16(sys.argv[1])
T0, T1 = 331.7, 798.0
mid = x.mean(axis=1).astype(np.float64)
seg = mid[int(T0 * SR):int(T1 * SR)]
N, H = 1024, 240
M, f, t = stft_mag(seg.astype(np.float32), N, H)
t = t + N / 2 / SR  # frame centre
P = M.astype(np.float64) ** 2
dB = 10 * np.log10(P + 1e-12)
band = (f >= 150) & (f <= 2500)
d = dB[2:, band] - dB[:-2, band]
flux = np.concatenate([[0, 0], np.maximum(d, 0).sum(1)])
fr = SR / H  # 200 frames/s
# ACF of flux over whole part and in 30 s blocks
def acf_best(v, lo=0.3, hi=1.2):
    v = v - v.mean()
    n = len(v)
    nf = 1 << int(np.ceil(np.log2(2 * n)))
    a = np.fft.irfft(np.abs(np.fft.rfft(v, nf)) ** 2, nf)[:n]
    a = a / a[0]
    l0, l1 = int(lo * fr), int(hi * fr)
    k = l0 + int(np.argmax(a[l0:l1]))
    return k / fr, float(a[k]), a
P_all, v_all, a_all = acf_best(flux)
blocks = []
for b0 in np.arange(T0, T1 - 29.9, 30.0):
    m = (t + T0 >= b0) & (t + T0 < b0 + 30)
    pb, vb, _ = acf_best(flux[m])
    blocks.append([float(b0), round(pb, 3), round(vb, 3)])
# peak picking
nb = int(0.5 * fr)
nblk = len(flux) // nb + 1
med = np.array([np.median(flux[i * nb:(i + 1) * nb]) if len(flux[i * nb:(i + 1) * nb]) else 0 for i in range(nblk)])
thr = np.zeros(nblk)
for i in range(nblk):
    lo_, hi_ = max(0, (i - 4) * nb), min(len(flux), (i + 5) * nb)
    w = flux[lo_:hi_]
    m_ = np.median(w); mad = np.median(np.abs(w - m_))
    thr[i] = m_ + 3 * 1.4826 * mad
th = thr[np.minimum(np.arange(len(flux)) // nb, nblk - 1)]
w8 = int(0.04 * fr)
cand = []
for i in range(w8, len(flux) - w8):
    if flux[i] > th[i] and flux[i] == flux[i - w8:i + w8 + 1].max():
        cand.append(i)
on_t = t[np.array(cand)] - 0.0125 + T0  # shift back ~ half the 2-frame difference span
# per-event features
bp = bandpass_fft(seg, 100, 4000)
env_hop = int(0.001 * SR); env_win = int(0.005 * SR)
csq = np.concatenate([[0.0], np.cumsum(bp ** 2)])
def rms_at(i0):
    i0 = max(0, min(len(bp) - env_win, i0))
    return np.sqrt((csq[i0 + env_win] - csq[i0]) / env_win)
nfft = 4096
fq = np.fft.rfftfreq(nfft, 1 / SR)
def pspec(a, b):
    a = max(0, a); y = seg[a:b]
    if len(y) < 16:
        return np.zeros(len(fq))
    w = np.hanning(len(y))
    return np.abs(np.fft.rfft(y * w, nfft)) ** 2 / (w ** 2).sum()
ev = []
for tt in on_t:
    i = int((tt - T0) * SR)
    post = pspec(i, i + int(0.08 * SR)); pre = pspec(i - int(0.12 * SR), i - int(0.02 * SR))
    ex = np.maximum(post - pre, 0)
    sel = (fq >= 50) & (fq <= 16000)
    e = ex[sel]; ff = fq[sel]
    tot = e.sum()
    if tot <= 0:
        continue
    cen = float((e * ff).sum() / tot)
    c = np.cumsum(e) / tot
    f05 = float(ff[np.searchsorted(c, 0.05)]); f95 = float(ff[min(len(ff) - 1, np.searchsorted(c, 0.95))])
    exlev = 10 * np.log10(tot * (fq[1]) * 2 / 1 + 1e-30)  # relative level only
    pre_rms = np.median([rms_at(i - int(0.12 * SR) + k * env_hop) for k in range(0, 100, 5)])
    envs = np.array([rms_at(i - int(0.010 * SR) + k * env_hop) for k in range(0, 410)])
    kmax = int(np.argmax(envs[:70]))  # max within [-10, +60] ms
    pk = envs[kmax]
    attack_ms = kmax - 10
    lim = max(pk * 0.1, pre_rms * 1.122)
    after = np.where(envs[kmax:] < lim)[0]
    dur_ms = (kmax + (after[0] if len(after) else 400 - kmax)) - 10
    ev.append({'t': round(float(tt), 4), 'centroid': cen, 'f05': f05, 'f95': f95,
               'peak_dbfs_bp': float(20 * np.log10(pk + 1e-12)), 'pre_dbfs_bp': float(20 * np.log10(pre_rms + 1e-12)),
               'attack_ms': attack_ms, 'dur20_ms': int(dur_ms), 'hf8k_share': float(ex[fq >= 8000].sum() / ex.sum())})
res = {'acf_period_s': P_all, 'acf_value': v_all, 'acf_at_1.5P': float(a_all[int(1.5 * P_all * fr)]),
       'acf_at_2P': float(a_all[int(2 * P_all * fr)]), 'blocks_30s_period_value': blocks, 'n_onsets': len(ev)}
fl = [e for e in ev if e['centroid'] <= 1500 and e['peak_dbfs_bp'] >= -42 and e['peak_dbfs_bp'] - e['pre_dbfs_bp'] >= 6]
ft = np.array([e['t'] for e in fl])
ints = np.diff(ft)
res['n_footlike'] = len(fl)
res['footlike_intervals_lt2s'] = int((ints < 2).sum())
res['footlike_intervals_0.05_0.15'] = int(((ints >= 0.05) & (ints <= 0.15)).sum())
P0 = P_all
per = []
for k, e in enumerate(fl):
    dd = np.abs(ft - e['t'])
    if np.any((dd >= 0.85 * P0) & (dd <= 1.15 * P0)):
        per.append(e)
res['n_periodic'] = len(per)
pt = np.array([e['t'] for e in per])
pint = np.diff(pt)
pint_ok = pint[(pint >= 0.85 * P0) & (pint <= 1.15 * P0)]
def q(v):
    return [float(np.percentile(v, p)) for p in (10, 25, 50, 75, 90)]
res['periodic_interval_q10_25_50_75_90'] = q(pint_ok)
for key in ('centroid', 'f05', 'f95', 'peak_dbfs_bp', 'attack_ms', 'dur20_ms', 'hf8k_share'):
    res['periodic_' + key + '_q10_25_50_75_90'] = q(np.array([e[key] for e in per]))
# per-60 s count of periodic steps
cnt = np.histogram(pt, bins=np.arange(T0, T1 + 60, 60))[0]
res['periodic_per_60s_from_331.7'] = cnt.tolist()
# reuse among periodic steps
L = int(0.12 * SR); ml = int(0.003 * SR)
bp2 = bp  # 100-4000 Hz
sn, lg = [], []
for tt in pt:
    i = int((tt - T0) * SR) - int(0.005 * SR)
    sn.append(bp2[i:i + L].copy()); lg.append(bp2[i - ml:i + L + ml].copy())
mixlags = [52.8819, 60.0006, 67.2007, 131.7606, 184.6424]
n = len(pt)
R = np.zeros((n, n))
for a in range(n):
    for b in range(a + 1, n):
        r, _ = ncc_max(sn[a], lg[b], ml)
        R[a, b] = R[b, a] = r
excl = np.zeros((n, n), dtype=bool)
for a in range(n):
    for b in range(n):
        if any(abs(abs(pt[a] - pt[b]) - L_) <= 0.1 for L_ in mixlags):
            excl[a, b] = True
Rx = np.where(excl, 0, R)
np.fill_diagonal(Rx, 0)
iu = np.triu_indices(n, 1)
res['reuse_n'] = n
res['reuse_allpairs_med_p99'] = [float(np.median(R[iu])), float(np.percentile(R[iu], 99))]
res['reuse_nn_r_q10_50_90'] = [float(np.percentile(Rx.max(1), p)) for p in (10, 50, 90)]
res['reuse_pairs_ge_0.9'] = int((Rx[iu] >= 0.9).sum())
res['reuse_pairs_excluded'] = int(excl[iu].sum())
res['reuse_events_with_twin_ge_0.9'] = int((Rx.max(1) >= 0.9).sum())
res['reuse_events_with_twin_ge_0.8'] = int((Rx.max(1) >= 0.8).sum())
# connected components at 0.9
adj = Rx >= 0.9
seen = np.zeros(n, bool); comps = []
for s in range(n):
    if seen[s] or not adj[s].any():
        continue
    st = [s]; seen[s] = True; c = []
    while st:
        u = st.pop(); c.append(u)
        for v in np.where(adj[u])[0]:
            if not seen[v]:
                seen[v] = True; st.append(v)
    comps.append(sorted(c))
comps.sort(key=len, reverse=True)
res['reuse_group_sizes'] = [len(c) for c in comps]
res['reuse_groups_times'] = [[round(float(pt[i]), 3) for i in c] for c in comps[:4]]
json.dump(res, open(sys.argv[2], 'w'), indent=1)
json.dump(ev, open(sys.argv[2].replace('.json', '_events.json'), 'w'))
print(json.dumps(res, indent=1))
