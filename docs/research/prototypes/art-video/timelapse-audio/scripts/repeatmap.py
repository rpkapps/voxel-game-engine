"""Exact-repeat map: which 4 s stretches of a region re-occur elsewhere in the region.

Usage: python3 -I repeatmap.py <datadir> <region_t0> <region_t1> <which: H|P|A> <tag> [fmax_hz=2500]
       [query_len_s=4] [query_step_s=1] [min_lag_s=5] [min_group_queries=3]
Only bands with centre <= fmax (and non-empty) are used.
Feature: 40-band log power from the HPSS products (H = harmonic, P = percussive, A = both), each band
with its 1 s moving average subtracted ("band novelty"), then z-scored per band over the region.
Queries: 4 s every 1 s. Each query is cross-correlated (FFT) with the whole region; the normalised
correlation coefficient r(lag) is computed with sliding target norms. Matches: |lag| >= 5 s, r >= 0.6,
local maxima. Output: <datadir>/repeatmap_<tag>.json
"""
import json
import sys

import numpy as np

dd = sys.argv[1]
t0, t1 = float(sys.argv[2]), float(sys.argv[3])
which, tag = sys.argv[4], sys.argv[5]
h = np.load(dd + "/hpss.npz")
fr = 48000 / 512
i0, i1 = int(t0 * fr), int(t1 * fr)
if which == "H":
    B = h["bandH"][:, i0:i1].astype(np.float64)
elif which == "P":
    B = h["bandP"][:, i0:i1].astype(np.float64)
else:
    B = (h["bandH"][:, i0:i1] + h["bandP"][:, i0:i1]).astype(np.float64)
edges = h["edges"]
cen = np.sqrt(edges[:-1] * edges[1:])
keepb = (cen <= float(sys.argv[6]) if len(sys.argv) > 6 else cen <= 2500) & (B.std(1) > 0)
B = B[keepb]
NB = B.shape[0]
L = np.log10(B + 1e-9)
k = int(fr)
ker = np.ones(k) / k
Lma = np.stack([np.convolve(L[b], ker, mode="same") for b in range(NB)])
F = L - Lma
F = (F - F.mean(1, keepdims=True)) / (F.std(1, keepdims=True) + 1e-9)
N = F.shape[1]
QLEN = float(sys.argv[7]) if len(sys.argv) > 7 else 4.0
QSTEP = float(sys.argv[8]) if len(sys.argv) > 8 else 1.0
MINLAG = float(sys.argv[9]) if len(sys.argv) > 9 else 5.0
Q = int(QLEN * fr)
nfft = 1 << int(np.ceil(np.log2(N + Q)))
R = np.fft.rfft(F, nfft, axis=1)
# sliding sum of squares of the target over Q frames, all bands
e = (F ** 2).sum(0)
ce = np.concatenate([[0.0], np.cumsum(e)])
tnorm = np.sqrt(np.maximum(ce[Q:] - ce[:-Q], 1e-12))  # for start positions 0..N-Q
matches = []
best_per_query = []
for qs in range(0, N - Q, int(QSTEP * fr)):
    q = F[:, qs:qs + Q]
    qn = np.sqrt((q ** 2).sum())
    Qf = np.fft.rfft(q, nfft, axis=1)
    xc = np.fft.irfft((np.conj(Qf) * R).sum(0), nfft)[: N - Q + 1]
    r = xc / (qn * tnorm)
    lag = np.arange(N - Q + 1) - qs
    ok = np.abs(lag) >= int(MINLAG * fr)
    rr = np.where(ok, r, -1)
    # local maxima above threshold
    pk = np.flatnonzero((rr[1:-1] >= 0.6) & (rr[1:-1] >= rr[:-2]) & (rr[1:-1] >= rr[2:])) + 1
    for p in pk:
        matches.append((round(t0 + qs / fr, 2), round(t0 + p / fr, 3), round(float((p - qs) / fr), 3), round(float(r[p]), 3)))
    j = int(np.argmax(rr))
    best_per_query.append((round(t0 + qs / fr, 2), round(t0 + j / fr, 3), round(float(rr[j]), 3)))
# summarise: group matches by lag (rounded to 0.1 s) and chain consecutive queries
from collections import defaultdict
bylag = defaultdict(list)
for (tq, tm, lg, r) in matches:
    if lg > 0:  # count each pair once (earlier -> later)
        bylag[round(lg, 1)].append((tq, r))
groups = []
for lg, lst in bylag.items():
    lst.sort()
    run = [lst[0]]
    for item in lst[1:]:
        if item[0] - run[-1][0] <= QSTEP + 0.01:
            run.append(item)
        else:
            groups.append((lg, run))
            run = [item]
    groups.append((lg, run))
# merge groups whose lags differ by <= 0.1 s and overlap in time
groups.sort(key=lambda g: (-(g[1][-1][0] - g[1][0][0]), g[0]))
MING = int(sys.argv[10]) if len(sys.argv) > 10 else 3
summary = [{"first_t0": g[1][0][0], "first_t1": round(g[1][-1][0] + QLEN, 2), "lag_s": g[0],
            "second_t0": round(g[1][0][0] + g[0], 2), "n_queries": len(g[1]),
            "mean_r": round(float(np.mean([x[1] for x in g[1]])), 3)} for g in groups if len(g[1]) >= MING]
bq = np.array([b[2] for b in best_per_query])
res = {"region": [t0, t1], "feature": which, "bands_used": int(NB), "query_len_s": QLEN, "query_step_s": QSTEP, "min_lag_s": MINLAG, "queries": len(best_per_query), "matches_r_ge_0.6": len(matches),
       "best_r_percentiles": {str(p): float(np.percentile(bq, p)) for p in (10, 50, 90, 99)},
       "frac_queries_best_r_ge_0.6": float((bq >= 0.6).mean()),
       "frac_queries_best_r_ge_0.8": float((bq >= 0.8).mean()),
       "repeat_groups_ge3_queries": summary[:60], "best_per_query": best_per_query}
with open(dd + "/repeatmap_%s.json" % tag, "w") as f:
    json.dump(res, f, indent=1)
print(json.dumps({k: v for k, v in res.items() if k not in ("best_per_query",)}, indent=1)[:6000])
