"""Partial (spectral peak) analysis of selected onsets from the percussive stem.
Usage: python3 -I modal.py <perc.wav> <clustered.json> <t0> <t1> [max_onsets]
For each SFX-candidate onset in [t0, t1): peaks of a 4096-point (85 ms) Hann spectrum starting at the attack,
prominence >= 10 dB over the median of +-15 bins (+-176 Hz), 300 Hz - 16 kHz; per-peak decay from a 1024/128 STFT
(slope fitted from the peak frame until 20 dB down or the next onset)."""
import json
import sys

sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/audio-scripts")
import numpy as np  # noqa: E402
from common import read_wav_f32  # noqa: E402

x, fs = read_wav_f32(sys.argv[1])
m = 0.5 * (x[:, 0] + x[:, 1])
d = json.load(open(sys.argv[2]))
t0, t1 = float(sys.argv[3]), float(sys.argv[4])
mx = int(sys.argv[5]) if len(sys.argv) > 5 else 99
on = d["onsets"]
sel = [k for k, o in enumerate(on) if t0 <= o["t_attack_s"] < t1 and o.get("sfx_candidate")][:mx]
N = 4096
w = np.hanning(N)
f = np.fft.rfftfreq(N, 1 / fs)
for k in sel:
    o = on[k]
    ta = o["t_attack_s"]
    tn = on[k + 1]["t_attack_s"] if k + 1 < len(on) else ta + 0.5
    s0 = int((ta - 0.003) * fs)
    seg = m[s0:s0 + N]
    if len(seg) < N:
        continue
    S = 20 * np.log10(np.abs(np.fft.rfft(seg * w)) + 1e-12)
    peaks = []
    for i in range(16, len(S) - 16):
        if f[i] < 300 or f[i] > 16000:
            continue
        if S[i] == S[i - 3:i + 4].max():
            prom = S[i] - np.median(S[i - 15:i + 16])
            if prom >= 10:
                peaks.append((S[i], f[i], prom))
    peaks.sort(reverse=True)
    peaks = peaks[:5]
    # decay per peak: 1024-pt STFT, hop 128, from attack to next onset (max 0.5 s)
    L = int(min(tn - ta, 0.5) * fs)
    seg2 = m[s0:s0 + L + 1024]
    nf = max(0, (len(seg2) - 1024) // 128)
    if nf >= 4:
        fr = np.stack([seg2[j * 128:j * 128 + 1024] * np.hanning(1024) for j in range(nf)])
        Sp = 20 * np.log10(np.abs(np.fft.rfft(fr, axis=1)) + 1e-12)
        f2 = np.fft.rfftfreq(1024, 1 / fs)
    out = []
    for lev, fp, prom in peaks:
        t60 = None
        if nf >= 4:
            b = int(round(fp / (fs / 1024)))
            tr = Sp[:, max(b - 1, 0):b + 2].max(1)
            ip = int(np.argmax(tr[:4]))
            tr2 = tr[ip:]
            end = np.where(tr2 < tr2[0] - 20)[0]
            e = end[0] if len(end) else len(tr2)
            if e >= 3:
                tt = np.arange(e) * 128 / fs
                sl = np.polyfit(tt, tr2[:e], 1)[0]
                t60 = -60 / sl if sl < 0 else None
        out.append("%.0f Hz (%+.0f dB, prom %.0f, T60 %s)" % (fp, lev - peaks[0][0], prom, "-" if t60 is None else "%.3f s" % t60))
    print("t=%.3f [%s] cent %.0f lvl %.1f: %s" % (ta, o.get("visual", "")[:28], o["centroid_hz"], o["level_dbfs_60ms"], "; ".join(out) if out else "no prominent partials"))
