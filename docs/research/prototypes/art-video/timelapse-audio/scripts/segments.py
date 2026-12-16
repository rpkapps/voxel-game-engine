"""Silence / burst segmentation of the whole track at 1 ms resolution.

Usage: python3 -I segments.py <track.wav> <outdir>
Writes <outdir>/segments.json and <outdir>/segments.npz.
"""
import json
import sys

sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np  # noqa: E402
from common import read_wav_f32  # noqa: E402

wav, outdir = sys.argv[1], sys.argv[2]
x, fs = read_wav_f32(wav)
n = len(x)
res = {}
res["exact_zero_samples_L"] = int((x[:, 0] == 0).sum())
res["exact_zero_samples_R"] = int((x[:, 1] == 0).sum())
res["exact_zero_both_frac"] = float(((x[:, 0] == 0) & (x[:, 1] == 0)).mean())
# 1 ms frames: max abs and RMS over both channels
H = fs // 1000
nf = n // H
xa = np.abs(x[: nf * H]).max(axis=1).reshape(nf, H)
peak = xa.max(axis=1)
pw = (x[: nf * H] ** 2).mean(axis=1).reshape(nf, H).mean(axis=1)
rms_db = 10 * np.log10(pw + 1e-30)
# histogram of 1 ms RMS levels
hist, edges = np.histogram(np.clip(rms_db, -200, 0), bins=np.arange(-200, 1, 10))
res["rms1ms_hist_dbfs"] = {"%d..%d" % (edges[i], edges[i + 1]): int(hist[i]) for i in range(len(hist))}
for thr in (-100, -90, -80, -70, -60):
    res["frac_1ms_below_%d_dbfs" % -thr] = float((rms_db < thr).mean())


def runs(mask):
    """Return (start, end) index pairs of True runs."""
    m = np.concatenate([[False], mask, [False]]).astype(np.int8)
    d = np.diff(m)
    return np.flatnonzero(d == 1), np.flatnonzero(d == -1)


THR = -90.0  # "digital silence" threshold for the 1 ms RMS
quiet = rms_db < THR
qs, qe = runs(quiet)
qd = (qe - qs)
keep = qd >= 50  # silences of at least 50 ms
qs, qe, qd = qs[keep], qe[keep], qd[keep]
res["silence_threshold_dbfs_1ms_rms"] = THR
res["silences_ge_50ms_count"] = int(len(qs))
res["silences_ge_50ms_total_s"] = float(qd.sum() / 1000)
# bursts = complements between silences
bs = np.concatenate([[0], qe])
be = np.concatenate([qs, [nf]])
ok = be > bs
bs, be = bs[ok], be[ok]
res["bursts_count"] = int(len(bs))
bd = (be - bs) / 1000


def pct(a):
    return {str(p): float(np.percentile(a, p)) for p in (5, 25, 50, 75, 95)} if len(a) else {}


# split by part (boundary determined separately; here report per 60 s window counts)
win = 60
cnt = np.bincount((bs / 1000 // win).astype(int), minlength=int(np.ceil(nf / 1000 / win)))
silt = np.bincount((qs / 1000 // win).astype(int), weights=qd / 1000, minlength=len(cnt))
res["per_60s_window"] = [{"t0": i * win, "bursts_started": int(cnt[i]), "silence_s": float(silt[i])}
                         for i in range(len(cnt))]
# edge sharpness: level step at burst start: RMS of first 2 ms of burst vs last 2 ms of silence
steps = []
for s in bs[1:]:
    a = rms_db[max(0, s - 3):s - 1].max() if s >= 3 else -200
    b = rms_db[s:s + 3].max()
    steps.append(b - max(a, -150))
steps = np.array(steps)
res["burst_onset_step_db_first3ms_vs_prev"] = pct(steps)
np.savez_compressed(outdir + "/segments.npz", rms_db=rms_db, peak=peak, qs=qs, qe=qe, bs=bs, be=be)
res["burst_durations_s_all"] = pct(bd)
res["silence_durations_s_all"] = pct(qd / 1000)
with open(outdir + "/segments.json", "w") as f:
    json.dump(res, f, indent=1)
print(json.dumps(res, indent=1))
