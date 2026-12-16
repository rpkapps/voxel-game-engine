"""Verify candidate repeats at fine resolution.
Usage: python3 -I verify_repeat.py <datadir> t1 t2 len [t1 t2 len ...]
Step 1: lag refinement by cross-correlating 40-band harmonic log-power envelopes (10.7 ms frames) over
+-1.5 s around the nominal lag. Step 2: normalised waveform cross-correlation of the harmonic mid signal
(and of the full mix) within +-15 ms of the refined lag; reports the maximum coefficient.
Control: the same with the second segment shifted by +7.3 s."""
import json, sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np
from common import read_wav_f32
dd = sys.argv[1]
args = [float(a) for a in sys.argv[2:]]
h = np.load(dd + "/hpss.npz")
BH = np.log10(h["bandH"].astype(np.float64) + 1e-9)
fr = 48000 / 512
xh, _ = read_wav_f32(dd + "/mid_harm.wav"); xh = xh[:, 0]
xm, _ = read_wav_f32(dd + "/track.wav"); xm = xm.mean(1)
def env_corr(t1, t2, L):
    a = BH[:, int(t1 * fr):int((t1 + L) * fr)]
    best = (-2, 0)
    for d in range(-int(1.5 * fr), int(1.5 * fr) + 1):
        s = int(t2 * fr) + d
        b = BH[:, s:s + a.shape[1]]
        if b.shape != a.shape: continue
        az = (a - a.mean()) / a.std(); bz = (b - b.mean()) / b.std()
        r = float((az * bz).mean())
        if r > best[0]: best = (r, d)
    return best
def wave_corr(x, t1, t2, L):
    a = x[int(t1 * 48000):int((t1 + L) * 48000)]
    best = (-2, 0)
    for d in range(-720, 721, 1):
        s = int(t2 * 48000) + d
        b = x[s:s + len(a)]
        r = float(np.dot(a, b) / (np.linalg.norm(a) * np.linalg.norm(b) + 1e-30))
        if r > best[0]: best = (r, d)
    return best
out = []
for i in range(0, len(args), 3):
    t1, t2, L = args[i:i + 3]
    for tag, tt2 in (("candidate", t2), ("control_+7.3s", t2 + 7.3)):
        r_env, d_env = env_corr(t1, tt2, L)
        t2r = tt2 + d_env / fr
        # waveform correlation on a 4 s sub-segment in the middle (cost)
        m1 = t1 + L / 2 - 2; m2 = t2r + L / 2 - 2
        rh, dh = wave_corr(xh, m1, m2 - 0.0, 4.0)
        rm, dm = wave_corr(xm, m1, m2, 4.0)
        out.append({"t1": t1, "t2": tt2, "len": L, "kind": tag, "env_corr": round(r_env, 3), "refined_lag_s": round(t2r - t1, 4),
                    "wave_corr_harm_max": round(rh, 3), "wave_corr_mix_max": round(rm, 3)})
        print(out[-1], flush=True)
json.dump(out, open(dd + "/verify_repeat.json", "w"), indent=1)
