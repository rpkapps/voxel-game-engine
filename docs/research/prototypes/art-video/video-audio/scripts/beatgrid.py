"""Fit an isochronous grid to the onsets of one cluster in a time range; report alignment of every cluster.
Usage: python3 -I beatgrid.py <clustered.json> <cluster_ref> <t0> <t1> <pmin> <pmax>"""
import json, sys
import numpy as np
d = json.load(open(sys.argv[1]))
ref, t0, t1, pmin, pmax = int(sys.argv[2]), float(sys.argv[3]), float(sys.argv[4]), float(sys.argv[5]), float(sys.argv[6])
on = [o for o in d["onsets"] if t0 <= o["t_attack_s"] < t1]
tr = np.array([o["t_attack_s"] for o in on if o["cluster"] == ref])
best = None
for P in np.arange(pmin, pmax, 0.0005):
    for ph in np.arange(0, P, 0.002):
        r = np.mod(tr - ph + P / 2, P) - P / 2
        sc = (np.abs(r) < 0.03).sum()
        if best is None or sc > best[0]:
            best = (sc, P, ph)
sc, P, ph = best
print("ref cluster %d, %.1f-%.1f s: period %.4f s (%.1f BPM at this level), phase %.3f, %d/%d ref onsets within +-30 ms" % (ref, t0, t1, P, 60 / P, ph, sc, len(tr)))
for c in sorted(set(o["cluster"] for o in on)):
    tc = np.array([o["t_attack_s"] for o in on if o["cluster"] == c])
    r = np.mod(tc - ph + P / 2, P) - P / 2
    k = (np.abs(r) < 0.03).sum()
    print("  cluster %d: %d/%d within +-30 ms of grid (%.0f %%); chance level for +-30 ms = %.0f %%" % (c, k, len(tc), 100 * k / max(1, len(tc)), 100 * 0.06 / P))
