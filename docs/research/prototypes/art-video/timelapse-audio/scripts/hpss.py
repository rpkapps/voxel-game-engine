"""Harmonic/percussive separation (Fitzgerald 2010 median filtering, soft Wiener-type masks, power 2)
of the mid channel, processed in chunks with margins.

Usage: python3 -I hpss.py <track.wav> <outdir>
Writes <outdir>/mid_perc.wav, <outdir>/mid_harm.wav (float32 mono, 48 kHz), <outdir>/hpss.npz with the
per-frame onset-strength envelopes and band powers, and <outdir>/hpss.json.
"""
import json
import struct
import sys

sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/timelapse/audio/scripts")
import numpy as np  # noqa: E402
from common import read_wav_f32, stft, istft, median_filter_axis  # noqa: E402

NFFT, HOP = 2048, 512
KH, KP = 31, 31  # 31 frames = 331 ms (harmonic, time median); 31 bins = 727 Hz (percussive, freq median)
FS = 48000


def write_wav_f32(path, y):
    y = np.asarray(y, dtype="<f4")
    data = y.tobytes()
    hdr = b"RIFF" + struct.pack("<I", 4 + 26 + 8 + len(data)) + b"WAVE"
    hdr += b"fmt " + struct.pack("<IHHIIHH", 18, 3, 1, FS, FS * 4, 4, 32) + b"\x00\x00"
    hdr += b"data" + struct.pack("<I", len(data))
    with open(path, "wb") as f:
        f.write(hdr + data)


wav, outdir = sys.argv[1], sys.argv[2]
x, fs = read_wav_f32(wav)
mid = 0.5 * (x[:, 0] + x[:, 1])
del x
n = len(mid)
chunk = 30 * FS
margin = 2 * FS  # 2 s of context each side (>> 31 frames of 10.7 ms)
perc = np.zeros(n)
harm = np.zeros(n)
freqs = np.fft.rfftfreq(NFFT, 1 / FS)
# mel-like bands for onset strength: 40 log-spaced bands 40 Hz - 16 kHz
edges = np.geomspace(40, 16000, 41)
bidx = np.digitize(freqs, edges) - 1
nfr_total = 1 + n // HOP
odf_p = np.zeros(nfr_total)
odf_h = np.zeros(nfr_total)
odf_all = np.zeros(nfr_total)
bandP = np.zeros((40, nfr_total), dtype=np.float32)
bandH = np.zeros((40, nfr_total), dtype=np.float32)
harm_frac = np.zeros(nfr_total)


def bandsum(S2):
    out = np.zeros((40, S2.shape[1]))
    for b in range(40):
        sel = bidx == b
        if sel.any():
            out[b] = S2[sel].sum(axis=0)
    return out


def flux(Bp):
    lg = np.log10(1 + 1000 * Bp)
    d = np.diff(lg, axis=1, prepend=lg[:, :1])
    return np.maximum(d, 0).sum(axis=0)


recon = []
for c0 in range(0, n, chunk):
    c1 = min(n, c0 + chunk)
    a = max(0, c0 - margin)
    b = min(n, c1 + margin)
    seg = mid[a:b]
    X = stft(seg, NFFT, HOP)
    M = np.abs(X).astype(np.float32)
    Hm = median_filter_axis(M, KH, axis=1).astype(np.float64)
    Pm = median_filter_axis(M, KP, axis=0).astype(np.float64)
    den = Hm ** 2 + Pm ** 2 + 1e-20
    mP = Pm ** 2 / den
    yP = istft(X * mP, len(seg), NFFT, HOP)
    yH = istft(X * (1 - mP), len(seg), NFFT, HOP)
    perc[c0:c1] = yP[c0 - a:c1 - a]
    harm[c0:c1] = yH[c0 - a:c1 - a]
    err = ((yP + yH - seg)[c0 - a:c1 - a] ** 2).sum() / max((seg[c0 - a:c1 - a] ** 2).sum(), 1e-30)
    recon.append(float(err))
    # frame-domain products for frames whose centre lies in [c0, c1)
    f_lo = int(np.ceil(c0 / HOP))
    f_hi = int(np.ceil(c1 / HOP))
    loc = np.arange(f_lo, f_hi) - int(np.ceil(a / HOP)) if a % HOP == 0 else None
    # frames of this STFT are centred at a + i*HOP
    i0 = (f_lo * HOP - a) // HOP
    i1 = i0 + (f_hi - f_lo)
    S = M.astype(np.float64) ** 2
    BP = bandsum(S * mP ** 2)
    BH = bandsum(S * (1 - mP) ** 2)
    BA = bandsum(S)
    fp, fh, fa = flux(BP), flux(BH), flux(BA)
    i1 = min(i1, BP.shape[1])
    m = i1 - i0
    odf_p[f_lo:f_lo + m] = fp[i0:i1]
    odf_h[f_lo:f_lo + m] = fh[i0:i1]
    odf_all[f_lo:f_lo + m] = fa[i0:i1]
    bandP[:, f_lo:f_lo + m] = BP[:, i0:i1]
    bandH[:, f_lo:f_lo + m] = BH[:, i0:i1]
    harm_frac[f_lo:f_lo + m] = (BH.sum(0) / (BH.sum(0) + BP.sum(0) + 1e-30))[i0:i1]
    print("chunk", c0 / FS, "recon err", err, flush=True)

write_wav_f32(outdir + "/mid_perc.wav", perc)
write_wav_f32(outdir + "/mid_harm.wav", harm)
np.savez_compressed(outdir + "/hpss.npz", odf_p=odf_p, odf_h=odf_h, odf_all=odf_all, bandP=bandP,
                    bandH=bandH, harm_frac=harm_frac, edges=edges, hop=HOP, fs=FS)
res = {"nfft": NFFT, "hop": HOP, "kernel_time_frames": KH, "kernel_freq_bins": KP,
       "mask": "soft, power 2", "chunk_s": 30, "margin_s": 2,
       "max_chunk_recon_err_rel": max(recon),
       "perc_energy_frac": float((perc ** 2).sum() / ((perc ** 2).sum() + (harm ** 2).sum()))}
with open(outdir + "/hpss.json", "w") as f:
    json.dump(res, f, indent=1)
print(res)
