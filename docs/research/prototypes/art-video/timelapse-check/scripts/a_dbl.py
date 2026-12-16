"""Do double hits recur as one unit? For the largest footstep group of a_steps.py (first hit) and the group
whose members follow 85-105 ms later, correlate 250 ms snippets (both hits) across instances; also the
spacing of each first hit to its nearest later onset in the second group.
usage: python3 -I a_dbl.py data/audio_s16.wav data/steps.json data/dbl.json"""
import sys, os, json, itertools
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
from acommon import load_wav_s16, bandpass_fft, ncc_max, SR
mid = load_wav_s16(sys.argv[1]).mean(axis=1).astype(np.float64)
st = json.load(open(sys.argv[2]))
g = st['reuse_groups_times']
first, second = np.array(g[0]), np.array(g[2])
sp = []
for t in first:
    d = second - t
    d = d[(d > 0.03) & (d < 0.2)]
    sp.append(round(float(d.min()), 3) if len(d) else None)
def seg(t0, t1):
    a = int((t0 - 0.5) * SR); b = int((t1 + 0.5) * SR)
    y = bandpass_fft(mid[a:b], 100, 4000)
    return y[int(0.5 * SR):len(y) - int(0.5 * SR)]
L = 0.25; ml = int(0.003 * SR)
rs = []
for a, b in itertools.combinations(first[:12], 2):
    r, _ = ncc_max(seg(a - 0.005, a - 0.005 + L), seg(b - 0.008, b - 0.005 + L + 0.003), ml)
    rs.append(r)
res = {'first_group_n': len(first), 'second_group_n': len(second), 'spacing_to_second_hit_s': sp,
       'pairs_250ms_r_min_med_max': [float(np.min(rs)), float(np.median(rs)), float(np.max(rs))],
       'pairs_250ms_ge_0.9': int((np.array(rs) >= 0.9).sum()), 'n_pairs': len(rs)}
json.dump(res, open(sys.argv[3], 'w'), indent=1); print(json.dumps(res))
