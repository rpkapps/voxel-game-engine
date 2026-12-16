"""k-means clustering of percussive events, separately per part. Deterministic (k-means++ seeded).

Usage: python3 -I cluster.py <datadir> <kA> <kB>
Features (z-scored per part): log10 centroid, log10 f05, log10 f95, log10 duration_ms, share_lt250,
share_2k_8k, share_gt8k, log10 flatness, harm_to_perc_db (clipped to [-30, 30]), peak_dbfs.
Writes <datadir>/events_clustered.json (events with "part" and "cluster") and cluster summaries.
"""
import json
import sys

import numpy as np

dd = sys.argv[1]
kA, kB = int(sys.argv[2]), int(sys.argv[3])
E = json.load(open(dd + "/events.json"))
ev = E["events"]
FEATS = ["centroid_hz", "f05_hz", "f95_hz", "duration_ms", "share_lt250", "share_2k_8k", "share_gt8k",
         "flatness", "harm_to_perc_db", "peak_dbfs"]
LOGF = {"centroid_hz", "f05_hz", "f95_hz", "duration_ms", "flatness"}


def fvec(e):
    v = []
    for f in FEATS:
        x = e[f]
        if f in LOGF:
            x = np.log10(max(x, 1e-6))
        if f == "harm_to_perc_db":
            x = float(np.clip(x, -30, 30))
        v.append(x)
    return v


def kmeans(X, k, seed=12345, iters=200):
    rng = np.random.default_rng(seed)
    n = len(X)
    C = [X[rng.integers(n)]]
    for _ in range(1, k):
        d2 = np.min(((X[:, None, :] - np.array(C)[None]) ** 2).sum(-1), axis=1)
        C.append(X[rng.choice(n, p=d2 / d2.sum())])
    C = np.array(C)
    for _ in range(iters):
        lab = np.argmin(((X[:, None, :] - C[None]) ** 2).sum(-1), axis=1)
        Cn = np.array([X[lab == j].mean(0) if (lab == j).any() else C[j] for j in range(k)])
        if np.allclose(Cn, C):
            break
        C = Cn
    inertia = float(((X - C[lab]) ** 2).sum())
    return lab, C, inertia


out = {"features": FEATS, "parts": {}}
for part, a, b, k in (("A", 0, 331.45, kA), ("B", 331.6, 798.1, kB)):
    idx = [i for i, e in enumerate(ev) if a <= e["t"] < b]
    X = np.array([fvec(ev[i]) for i in idx])
    mu, sd = X.mean(0), X.std(0) + 1e-9
    Z = (X - mu) / sd
    # inertia for k = 2..10 (elbow, for the record)
    elbow = {}
    for kk in range(2, 11):
        elbow[kk] = round(kmeans(Z, kk)[2], 1)
    lab, C, _ = kmeans(Z, k)
    # order clusters by median centroid
    order = np.argsort([np.median(X[lab == j, 0]) for j in range(k)])
    remap = {int(o): j for j, o in enumerate(order)}
    lab = np.array([remap[int(l_)] for l_ in lab])
    C = C[order]
    summ = []
    for j in range(k):
        m = lab == j
        ids = [idx[i] for i in np.flatnonzero(m)]
        tt = np.array([ev[i]["t"] for i in ids])
        # representatives: nearest to centroid in z-space
        dz = ((Z[m] - C[j]) ** 2).sum(1)
        reps = [round(float(tt[i]), 3) for i in np.argsort(dz)[:12]]
        s = {"cluster": j, "count": int(m.sum()), "rate_per_min": round(float(m.sum() / (b - a) * 60), 2), "reps_t": reps}
        for f in ("peak_dbfs", "attack_ms", "centroid_hz", "bandwidth_hz", "f05_hz", "f95_hz", "flatness", "duration_ms",
                  "share_lt250", "share_250_2k", "share_2k_8k", "share_gt8k", "harm_to_perc_db"):
            v = np.array([ev[i][f] for i in ids], dtype=float)
            s[f] = [round(float(np.percentile(v, p)), 3) for p in (25, 50, 75)]
        dec = np.array([ev[i].get("t60_equiv_s") or np.nan for i in ids], dtype=float)
        dec_ok = dec[np.isfinite(dec) & (dec > 0)]
        s["t60_equiv_s_n"] = int(len(dec_ok))
        s["t60_equiv_s_q"] = [round(float(np.percentile(dec_ok, p)), 3) for p in (25, 50, 75)] if len(dec_ok) else None
        trunc = np.array([ev[i]["truncated"] for i in ids])
        s["truncated_frac"] = round(float(trunc.mean()), 3)
        ioi = np.array([ev[i]["ioi_next_s"] or np.nan for i in ids], dtype=float)
        s["ioi_next_s_q"] = [round(float(np.nanpercentile(ioi, p)), 3) for p in (25, 50, 75)]
        # time distribution: counts per 60 s
        s["per_60s"] = np.bincount(((tt - a) // 60).astype(int), minlength=int(np.ceil((b - a) / 60))).tolist()
        summ.append(s)
    for i, l_ in zip(idx, lab):
        ev[i]["part"] = part
        ev[i]["cluster"] = int(l_)
    out["parts"][part] = {"k": k, "n": len(idx), "elbow_inertia": elbow, "clusters": summ}
json.dump({"events": ev}, open(dd + "/events_clustered.json", "w"))
json.dump(out, open(dd + "/clusters.json", "w"), indent=1)
for part in ("A", "B"):
    p = out["parts"][part]
    print(part, "n", p["n"], "elbow", p["elbow_inertia"])
    for s in p["clusters"]:
        print(" c%d n=%d rate/min=%.1f cen=%s f05=%s f95=%s dur=%s flat=%s h/p=%s pk=%s t60=%s(n=%d) trunc=%.2f lt250=%s gt8k=%s"
              % (s["cluster"], s["count"], s["rate_per_min"], s["centroid_hz"], s["f05_hz"], s["f95_hz"], s["duration_ms"],
                 s["flatness"], s["harm_to_perc_db"], s["peak_dbfs"], s["t60_equiv_s_q"], s["t60_equiv_s_n"], s["truncated_frac"],
                 s["share_lt250"], s["share_gt8k"]))
        print("   reps", s["reps_t"][:8])
