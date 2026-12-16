"""Independent check of claimed waveform identities.

(1) Music phrase repeats: for start time t and lag D, max NCC between mid[t, t+W] and mid[t+D-0.25, t+D+W+0.25]
    (search +-250 ms), on the raw mid signal band-passed 80-4000 Hz. Controls: D+2.3 s and D-5.1 s.
(2) Event groups: pairwise max NCC (search +-10 ms) of snippets [t-5 ms, t-5 ms+L] of the raw mid signal,
    band-passed lo-hi Hz; control pairs: same events against each other's time + 1.37 s.
usage: python3 -I a_pairs.py data/audio_s16.wav data/pairs.json
"""
import sys, os, json, itertools
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from acommon import load_wav_s16, bandpass_fft, ncc_max, SR

x = load_wav_s16(sys.argv[1])
mid = x.mean(axis=1).astype(np.float64)
res = {}

def seg(t0, t1, lo, hi, pad=0.5):
    a = int((t0 - pad) * SR); b = int((t1 + pad) * SR)
    y = bandpass_fft(mid[a:b], lo, hi)
    return y[int(pad * SR):len(y) - int(pad * SR)]

# (1) music repeats: choose my own windows inside the claimed repeated stretches (3 s windows,
# offset from the report's 4 s windows starting at t1+0.5)
W = 3.0
music = [] if len(sys.argv) > 3 else [(342.0, 60.0006), (336.0, 60.0008), (415.0, 52.8819), (415.0, 184.6424), (468.0, 131.7606),
         (508.0, 67.2007), (516.0, 67.2006), (761.0, 16.82)]
mr = []
for t, D in music:
    a = seg(t, t + W, 80, 4000)
    rows = {'t': t, 'lag': D}
    for name, dd in (('claimed', D), ('ctrl_plus2.3', D + 2.3), ('ctrl_minus5.1', D - 5.1)):
        if t + dd + W + 0.3 > 798:
            rows[name] = None
            continue
        b = seg(t + dd - 0.25, t + dd + W + 0.25, 80, 4000)
        r, s = ncc_max(a, b, int(0.25 * SR))
        rows[name] = [round(r, 4), round(s / SR * 1000, 2)]
    mr.append(rows)
    print(rows, flush=True)
res['music_repeats'] = mr

# (2) event groups from the report JSONs
groups = {
    'A_low_group1': ([5.323, 14.518, 18.806], 0.30, 40, 3000),
    'A_low_group1_120ms': ([5.323, 14.518, 18.806], 0.12, 40, 3000),
    'A_low_group3_extra': ([13.981, 175.244, 176.615, 177.208, 177.681], 0.30, 40, 3000),
    'A_low_group2': ([13.981, 175.244, 177.208], 0.30, 40, 3000),
    'A_click_pair_click': ([41.056, 251.643, 310.663, 329.394], 0.05, 300, 12000),
    'B_step_g17_first12': ([332.877, 341.496, 390.227, 407.23, 411.358, 427.14, 431.348, 514.463, 539.38, 547.936, 608.879, 634.661], 0.12, 100, 4000),
    'B_step_g14_first12': ([334.533, 340.351, 363.477, 392.645, 407.765, 412.885, 425.995, 446.459, 544.396, 561.329, 609.415, 679.457], 0.12, 100, 4000),
    'B_step_g7a': ([411.887, 445.893, 502.501, 514.992, 539.91, 549.584, 556.14], 0.12, 100, 4000),
}
gr = {}
for name, (times, L, lo, hi) in groups.items():
    maxlag = int(0.010 * SR)
    snips = {}
    for t in times:
        snips[t] = seg(t - 0.005, t - 0.005 + L, lo, hi)
    longs = {}
    for t in times:
        longs[t] = seg(t - 0.005 - 0.010, t - 0.005 + L + 0.010, lo, hi)
    rs, ctl = [], []
    for t1, t2 in itertools.combinations(times, 2):
        r, s = ncc_max(snips[t1], longs[t2], maxlag)
        rs.append(r)
        print('  pair', t1, t2, round(r, 4), 'shift_ms', round(s / SR * 1000, 2), flush=True)
        tc = t2 + 1.37
        lc = seg(tc - 0.015, tc - 0.005 + L + 0.010, lo, hi)
        rc, _ = ncc_max(snips[t1], lc, maxlag)
        ctl.append(rc)
    rs = np.array(rs); ctl = np.array(ctl)
    gr[name] = {'n_events': len(times), 'n_pairs': len(rs), 'snippet_ms': L * 1000, 'band_hz': [lo, hi],
                'pair_r_min_med_max': [float(rs.min()), float(np.median(rs)), float(rs.max())],
                'pairs_r_ge_0.9': int((rs >= 0.9).sum()),
                'control_r_min_med_max': [float(ctl.min()), float(np.median(ctl)), float(ctl.max())]}
    print(name, gr[name], flush=True)
res['groups'] = gr
if len(sys.argv) <= 3:
    json.dump(res, open(sys.argv[2], 'w'), indent=1)
else:
    json.dump(res, open(sys.argv[2].replace('.json', '_groups.json'), 'w'), indent=1)
