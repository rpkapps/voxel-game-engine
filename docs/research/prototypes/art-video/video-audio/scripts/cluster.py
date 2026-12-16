"""Cluster onsets by audio features, attach video-change evidence, print summaries.
Usage: python3 -I cluster.py <name> <datadir> <k>"""
import json
import sys

import numpy as np

name, dd, K = sys.argv[1], sys.argv[2], int(sys.argv[3])
d = json.load(open("%s/%s.json" % (dd, name)))
v = np.load("%s/%s_video.npz" % (dd, name))
vt, cmax, glob = v["t"], v["cmax"], v["glob"]
cuts = vt[glob > 25]
on = d["onsets"]

feat_names = ["side_to_mid_db", "stereo_corr", "log2_centroid", "flatness", "log2_bandwidth", "lr_balance_db"]
X = []
for o in on:
    X.append([o["side_to_mid_db_100ms"], o["stereo_corr_100ms"] if o["stereo_corr_100ms"] is not None else 0.0,
              np.log2(o["centroid_hz"]), o["flatness"], np.log2(o["bandwidth_hz"]), o["lr_balance_db"]])
X = np.array(X)
mu, sd = X.mean(0), X.std(0)
Z = (X - mu) / sd

# deterministic k-means: initialise from evenly spaced quantiles of the first principal component
U, S, Vt = np.linalg.svd(Z - Z.mean(0), full_matrices=False)
pc1 = Z @ Vt[0]
order = np.argsort(pc1)
cent = np.array([Z[order[int((i + 0.5) * len(Z) / K)]] for i in range(K)])
for it in range(200):
    dist = ((Z[:, None, :] - cent[None]) ** 2).sum(-1)
    lab = dist.argmin(1)
    new = np.array([Z[lab == k].mean(0) if (lab == k).any() else cent[k] for k in range(K)])
    if np.allclose(new, cent):
        break
    cent = new
inertia = float(((Z - cent[lab]) ** 2).sum())

# visual change evidence per onset: local-cell change peak in [t-50 ms, t+150 ms] over median in [t-1 s, t+1 s]
for o, l in zip(on, lab):
    t = o["t_attack_s"]
    w = (vt >= t - 0.05) & (vt <= t + 0.15)
    b = (vt >= t - 1) & (vt <= t + 1)
    o["vis_local_peak_ratio"] = float(cmax[w].max() / (np.median(cmax[b]) + 1e-6)) if w.any() else None
    o["dist_to_cut_s"] = float(np.min(np.abs(cuts - t))) if len(cuts) else None
    o["cluster"] = int(l)

print("%s: k=%d, inertia %.1f, iterations %d" % (name, K, inertia, it + 1))
print("feature means/sd:", dict(zip(feat_names, [(round(a, 2), round(b, 2)) for a, b in zip(mu, sd)])))
for k in range(K):
    idx = np.where(lab == k)[0]
    sub = X[idx]
    lev = np.array([on[i]["level_dbfs_60ms"] for i in idx])
    vis = np.array([on[i]["vis_local_peak_ratio"] for i in idx])
    ts = np.array([on[i]["t_attack_s"] for i in idx])
    hist = np.histogram(ts, bins=np.arange(0, 75, 5))[0]
    print("cluster %d: n=%d" % (k, len(idx)))
    for j, fn in enumerate(feat_names):
        print("   %-16s median %7.2f  p10 %7.2f  p90 %7.2f" % (fn, np.median(sub[:, j]), np.percentile(sub[:, j], 10), np.percentile(sub[:, j], 90)))
    print("   level_dbfs_60ms  median %7.2f ; vis_local_peak_ratio median %.2f" % (np.median(lev), np.median(vis)))
    print("   onsets per 5 s bin:", hist.tolist())
json.dump(d, open("%s/%s_clustered.json" % (dd, name), "w"), indent=1)
