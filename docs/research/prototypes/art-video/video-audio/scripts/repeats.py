"""Find SFX-candidate events whose prominent high-frequency partials coincide (repetition evidence).
Usage: python3 -I repeats.py <datadir>
Peaks: 4096-point Hann spectrum of the percussive stem from 3 ms before the attack, 2-16 kHz, prominence >= 10 dB
over the median of +-15 bins. Two events 'match' when >= 3 peaks agree within +-1 bin (11.7 Hz)."""
import json
import sys

sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/audio-scripts")
import numpy as np  # noqa: E402
from common import read_wav_f32  # noqa: E402

dd = sys.argv[1]
N = 4096
w = np.hanning(N)
ev = []
for name in ("featured", "gamescom"):
    x, fs = read_wav_f32("%s/%s_perc.wav" % (dd, name))
    m = 0.5 * (x[:, 0] + x[:, 1])
    f = np.fft.rfftfreq(N, 1 / fs)
    d = json.load(open("%s/%s_clustered.json" % (dd, name)))
    for o in d["onsets"]:
        if not o.get("sfx_candidate"):
            continue
        s0 = int((o["t_attack_s"] - 0.003) * fs)
        seg = m[s0:s0 + N]
        if len(seg) < N:
            continue
        S = 20 * np.log10(np.abs(np.fft.rfft(seg * w)) + 1e-12)
        pk = []
        for i in range(16, len(S) - 16):
            if 2000 <= f[i] <= 16000 and S[i] == S[i - 3:i + 4].max() and S[i] - np.median(S[i - 15:i + 16]) >= 10:
                pk.append(i)
        ev.append((name, o["t_attack_s"], o.get("visual", ""), np.array(pk)))
pairs = []
for a in range(len(ev)):
    for b in range(a + 1, len(ev)):
        pa, pb = ev[a][3], ev[b][3]
        if len(pa) < 3 or len(pb) < 3:
            continue
        common = sum(1 for p in pa if np.any(np.abs(pb - p) <= 1))
        if common >= 3:
            pairs.append((common, ev[a], ev[b]))
print("events with >= 3 HF peaks: %d of %d" % (sum(1 for e in ev if len(e[3]) >= 3), len(ev)))
print("matching pairs (>= 3 common peaks within +-1 bin): %d" % len(pairs))
for c, ea, eb in sorted(pairs, key=lambda p: -p[0]):
    fa = [round(i * 48000 / N) for i in ea[3] if np.any(np.abs(eb[3] - i) <= 1)]
    print("  %d common: %s %.3f [%s] <-> %s %.3f [%s]; Hz %s" % (c, ea[0], ea[1], ea[2][:30], eb[0], eb[1], eb[2][:30], fa))
# chance estimate: shuffle peak positions uniformly within 2-16 kHz keeping counts, 200 trials
rng = np.random.default_rng(12345)
lo, hi = int(2000 * N / 48000), int(16000 * N / 48000)
cnt = []
for _ in range(200):
    sh = [np.sort(rng.choice(np.arange(lo, hi), size=len(e[3]), replace=False)) if len(e[3]) else e[3] for e in ev]
    k = 0
    for a in range(len(sh)):
        for b in range(a + 1, len(sh)):
            if len(sh[a]) >= 3 and len(sh[b]) >= 3 and sum(1 for p in sh[a] if np.any(np.abs(sh[b] - p) <= 1)) >= 3:
                k += 1
    cnt.append(k)
print("chance (uniformly shuffled peak positions, 200 trials): mean %.2f pairs, max %d" % (np.mean(cnt), max(cnt)))
