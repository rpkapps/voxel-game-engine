"""Self-similarity of 0.5 s feature frames over the whole track; repetition / loop search.

Usage: python3 -I ssm.py <datadir> <figdir>
Features per 0.5 s frame: (a) chroma (12, L2-normalised, from classify.npz) and (b) 40-band log power
(hpss bandP + bandH, z-scored per band over the track). Cosine similarity matrices for each and their
mean. Loop search: for each lag L >= 5 s, runs of consecutive frames along the diagonal with
combined similarity >= THR; reports runs >= 4 s. Also writes an SSM image.
"""
import json
import sys

sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np  # noqa: E402
from common import write_png_rgb  # noqa: E402

dd, fd = sys.argv[1], sys.argv[2]
c = np.load(dd + "/classify.npz")
h = np.load(dd + "/hpss.npz")
FR = 0.5
T = 798.0
nf = int(T / FR)
tch = c["tch"]
ch = c["chroma"].astype(np.float64)
ci = np.minimum((tch / FR).astype(int), nf - 1)
C = np.zeros((12, nf))
for k in range(12):
    C[k] = np.bincount(ci, weights=ch[k], minlength=nf)[:nf]
tf = np.arange(h["bandP"].shape[1]) * 512 / 48000
bi = np.minimum((tf / FR).astype(int), nf - 1)
B = (h["bandP"].astype(np.float64) + h["bandH"].astype(np.float64))
E = np.zeros((40, nf))
for k in range(40):
    E[k] = np.bincount(bi, weights=B[k], minlength=nf)[:nf]
E = 10 * np.log10(E + 1e-12)
Ez = (E - E.mean(1, keepdims=True)) / (E.std(1, keepdims=True) + 1e-9)
Cn = C / (np.linalg.norm(C, axis=0, keepdims=True) + 1e-12)
En = Ez / (np.linalg.norm(Ez, axis=0, keepdims=True) + 1e-12)
Sc = Cn.T @ Cn
Se = En.T @ En
S = 0.5 * (Sc + Se)
np.save(dd + "/ssm.npy", S.astype(np.float32))

# image: S in [-1, 1] -> gray; red channel chroma-only, green energy-only
img = np.zeros((nf, nf, 3), dtype=np.uint8)
img[..., 0] = np.clip(Sc * 255, 0, 255).astype(np.uint8)
img[..., 1] = np.clip((Se + 1) / 2 * 255, 0, 255).astype(np.uint8)
img[..., 2] = np.clip((S + 1) / 2 * 255, 0, 255).astype(np.uint8)
sub = img[::2, ::2]
write_png_rgb(fd + "/ssm_rgb.png", sub)
gray = np.clip((S - 0.0) / 1.0 * 255, 0, 255).astype(np.uint8)[::2, ::2]
write_png_rgb(fd + "/ssm_combined.png", np.stack([gray] * 3, -1))

res = {"frame_s": FR, "frames": nf}
# lag profile: mean combined similarity per lag, separately inside A (0-331) and B (332-798)
a_end = int(331.5 / FR)
b_beg = int(332.0 / FR)
for name, i0, i1 in (("A", 0, a_end), ("B", b_beg, nf)):
    prof = []
    for L in range(int(5 / FR), (i1 - i0) // 2):
        dvals = np.diagonal(S[i0:i1, i0:i1], offset=L)
        prof.append((L * FR, float(dvals.mean()), float(np.percentile(dvals, 95))))
    prof = np.array(prof)
    o = np.argsort(-prof[:, 1])[:8]
    res["lag_profile_top_mean_" + name] = [(float(prof[i, 0]), round(float(prof[i, 1]), 3)) for i in o]
    res["lag_profile_median_of_means_" + name] = float(np.median(prof[:, 1]))
    np.save(dd + "/lagprof_%s.npy" % name, prof)

# diagonal runs of high similarity (candidate loops / repeats)
THR = 0.85
runs = []
for L in range(int(5 / FR), nf):
    dv = np.diagonal(S, offset=L)
    m = np.concatenate([[False], dv >= THR, [False]]).astype(np.int8)
    st = np.flatnonzero(np.diff(m) == 1)
    en = np.flatnonzero(np.diff(m) == -1)
    for s_, e_ in zip(st, en):
        if (e_ - s_) * FR >= 4.0:
            runs.append({"t_first": s_ * FR, "t_second": (s_ + L) * FR, "lag_s": L * FR, "len_s": (e_ - s_) * FR,
                         "mean_sim": float(dv[s_:e_].mean()), "mean_sim_chroma": float(np.diagonal(Sc, offset=L)[s_:e_].mean()),
                         "mean_sim_energy": float(np.diagonal(Se, offset=L)[s_:e_].mean())})
runs.sort(key=lambda r: -r["len_s"])
res["diag_runs_thr"] = THR
res["diag_runs_ge4s_count"] = len(runs)
res["diag_runs_top"] = runs[:40]
with open(dd + "/ssm.json", "w") as f:
    json.dump(res, f, indent=1)
print(json.dumps({k: v for k, v in res.items() if k != "diag_runs_top"}, indent=1))
for r in runs[:25]:
    print(r)
