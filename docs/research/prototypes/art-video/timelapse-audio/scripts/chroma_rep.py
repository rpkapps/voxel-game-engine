"""Chroma-only repetition search in Part B and Part A. Usage: python3 -I chroma_rep.py <datadir>"""
import json, sys
import numpy as np
dd = sys.argv[1]
c = np.load(dd + "/classify.npz")
FR = 0.5; nf = 1596
tch = c["tch"]; ch = c["chroma"].astype(np.float64)
ci = np.minimum((tch / FR).astype(int), nf - 1)
C = np.stack([np.bincount(ci, weights=ch[k], minlength=nf)[:nf] for k in range(12)])
# smooth over 2 s (4 frames) to compare harmonic content rather than single notes
K = 4
Cs = np.stack([np.convolve(C[k], np.ones(K) / K, mode="same") for k in range(12)])
Cn = Cs / (np.linalg.norm(Cs, axis=0, keepdims=True) + 1e-12)
Sc = Cn.T @ Cn
out = {}
for THR in (0.95, 0.9):
    runs = []
    for L in range(int(10 / FR), nf):
        dv = np.diagonal(Sc, offset=L)
        m = np.concatenate([[False], dv >= THR, [False]]).astype(np.int8)
        st = np.flatnonzero(np.diff(m) == 1); en = np.flatnonzero(np.diff(m) == -1)
        for s_, e_ in zip(st, en):
            if (e_ - s_) * FR >= 8.0:
                runs.append((float(s_ * FR), float((s_ + L) * FR), float(L * FR), float((e_ - s_) * FR), round(float(dv[s_:e_].mean()), 3)))
    runs.sort(key=lambda r: -r[3])
    out["thr_%.2f" % THR] = {"count_ge8s": len(runs), "top(t1,t2,lag,len,mean)": runs[:30]}
# baseline: how often does a random pair of B frames exceed THR?
B0 = int(332 / FR)
sub = Sc[B0:, B0:]
iu = np.triu_indices(sub.shape[0], k=20)
out["B_offdiag_frac_ge_0.95"] = float((sub[iu] >= 0.95).mean())
out["B_offdiag_frac_ge_0.90"] = float((sub[iu] >= 0.90).mean())
subA = Sc[:int(331 / FR), :int(331 / FR)]
iu = np.triu_indices(subA.shape[0], k=20)
out["A_offdiag_frac_ge_0.95"] = float((subA[iu] >= 0.95).mean())
out["A_offdiag_frac_ge_0.90"] = float((subA[iu] >= 0.90).mean())
print(json.dumps(out, indent=1))
json.dump(out, open(dd + "/chroma_rep.json", "w"), indent=1)
