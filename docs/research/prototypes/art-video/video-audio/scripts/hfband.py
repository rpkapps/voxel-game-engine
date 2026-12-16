"""High-band (4-16 kHz) level timeline of the full mix, 100 ms steps, with band flatness and L/R correlation.
Usage: python3 -I hfband.py <wav> <name> <outdir>"""
import sys, json
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/audio-scripts")
import numpy as np
from common import read_wav_f32, stft
x, fs = read_wav_f32(sys.argv[1]); name, out = sys.argv[2], sys.argv[3]
XL, XR = stft(x[:, 0]), stft(x[:, 1])
f = np.fft.rfftfreq(2048, 1 / fs)
b = (f >= 4000) & (f <= 16000)
m = (f >= 1000) & (f < 4000)
PL, PR = np.abs(XL[b]) ** 2, np.abs(XR[b]) ** 2
XM = 0.5 * (XL + XR)
PM = np.abs(XM[b]) ** 2
cross = np.real(XL[b] * np.conj(XR[b]))
hop = 512 / fs
nfr = PM.shape[1]
step = int(round(0.1 / hop))  # ~9 frames
rows = []
norm = (np.hanning(2049)[:-1] ** 2).sum()  # Parseval scaling for a stationary signal
for s in range(0, nfr - step, step):
    pm = PM[:, s:s + step]
    lev = 10 * np.log10(pm.sum(0).mean() * 2 / norm / 2048 + 1e-30)  # approx band power, dBFS
    spec = pm.mean(1)
    flat = float(np.exp(np.mean(np.log(spec + 1e-30))) / (spec.mean() + 1e-30))
    c = cross[:, s:s + step].sum() / np.sqrt(PL[:, s:s + step].sum() * PR[:, s:s + step].sum() + 1e-30)
    mm = (np.abs(XM[m, s:s + step]) ** 2).sum(0).mean() * 2 / norm / 2048
    rows.append({"t": round(s * hop, 2), "hf_dbfs": round(float(lev), 1), "hf_flatness": round(flat, 3),
                 "hf_lr_corr": round(float(c), 3), "mid1_4k_dbfs": round(float(10 * np.log10(mm + 1e-30)), 1)})
json.dump(rows, open("%s/%s_hf.json" % (out, name), "w"))
lv = np.array([r["hf_dbfs"] for r in rows])
print(name, "HF 4-16 kHz level (dBFS, 100 ms): p10 %.1f median %.1f p90 %.1f max %.1f" % (np.percentile(lv, 10), np.median(lv), np.percentile(lv, 90), lv.max()))
# 1 s summary line
for s in range(0, len(rows), 10):
    seg = rows[s:s + 10]
    print("%5.1f  HF %6.1f..%6.1f  flat %.2f  corr %.2f  | 1-4k %6.1f" % (seg[0]["t"], min(r["hf_dbfs"] for r in seg), max(r["hf_dbfs"] for r in seg), np.median([r["hf_flatness"] for r in seg]), np.median([r["hf_lr_corr"] for r in seg]), np.median([r["mid1_4k_dbfs"] for r in seg])))
