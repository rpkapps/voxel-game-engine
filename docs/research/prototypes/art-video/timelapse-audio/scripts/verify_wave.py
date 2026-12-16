"""Waveform verification of repeats with FFT cross-correlation.
Usage: python3 -I verify_wave.py <datadir> t1 lag [t1 lag ...]
For each pair: 4 s of signal starting at t1+0.5 vs the signal around t1+0.5+lag (+-100 ms search);
normalised correlation coefficient max, for the harmonic part, percussive part and the mix (mid), and
also for L and R channels of the mix; control = lag + 3.7 s."""
import json, sys
sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np
dd = sys.argv[1]
vals = [float(a) for a in sys.argv[2:]]
FS = 48000
def mm(path):
    with open(path, "rb") as f: head = f.read(4096)
    pos = 12
    while True:
        cid = head[pos:pos+4]; size = int.from_bytes(head[pos+4:pos+8], "little")
        if cid == b"fmt ": nch = int.from_bytes(head[pos+10:pos+12], "little")
        if cid == b"data": off = pos + 8; break
        pos += 8 + size + (size & 1)
    m = np.memmap(path, dtype="<f4", mode="r", offset=off)
    return m[: (len(m)//nch)*nch].reshape(-1, nch)
H = mm(dd + "/mid_harm.wav")[:, 0]; P = mm(dd + "/mid_perc.wav")[:, 0]; X = mm(dd + "/track.wav")
sig = {"harm": H, "perc": P, "mix_mid": None, "L": X[:, 0], "R": X[:, 1]}
def xcmax(s, a0, b0, n, search):
    a = np.asarray(s[a0:a0+n], dtype=np.float64)
    b = np.asarray(s[b0-search:b0+n+search], dtype=np.float64)
    nfft = 1 << int(np.ceil(np.log2(len(a)+len(b))))
    xc = np.fft.irfft(np.fft.rfft(b, nfft) * np.conj(np.fft.rfft(a, nfft)), nfft)[: 2*search+1]
    cb = np.concatenate([[0.0], np.cumsum(b**2)])
    nb = np.sqrt(cb[n:n+2*search+1] - cb[:2*search+1])
    r = xc / (np.linalg.norm(a) * nb + 1e-30)
    k = int(np.argmax(r))
    return float(r[k]), (k - search) / FS
out = []
for i in range(0, len(vals), 2):
    t1, lag = vals[i], vals[i+1]
    for kind, lg in (("candidate", lag), ("control_lag+3.7s", lag + 3.7)):
        a0 = int((t1 + 0.5) * FS); b0 = int((t1 + 0.5 + lg) * FS); n = 4 * FS; search = int(0.1 * FS)
        row = {"t1": t1, "lag_nominal": lg, "kind": kind}
        for name in ("harm", "perc", "L", "R"):
            r, d = xcmax(sig[name], a0, b0, n, search)
            row[name + "_r"] = round(r, 4); row[name + "_lag_s"] = round(lg + d, 5)
        out.append(row); print(row, flush=True)
json.dump(out, open(dd + "/verify_wave.json", "w"), indent=1)
