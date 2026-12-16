"""Trailer audio analysis: loudness, spectrogram summaries, HPSS, onsets and per-onset features.

Usage: python3 -I analyze.py <wav> <name> <outdir>
All numbers written to <outdir>/<name>.json; arrays to <outdir>/<name>.npz.
"""
import json
import sys

sys.path.insert(0, "/tmp/claude-0/s/285910156668/scratchpad/features/audio-scripts")
import numpy as np  # noqa: E402
from common import (FS, read_wav_f32, k_weight, k_weight_ir, block_loudness,  # noqa: E402
                    integrated_loudness, loudness_range, true_peak_dbtp, stft, istft,
                    median_filter_axis)

NFFT = 2048
HOP = 512
KH = 31  # harmonic median length (frames, 31 * 10.67 ms = 331 ms)
KP = 31  # percussive median length (bins, 31 * 23.4 Hz = 727 Hz)
FMIN, FMAX = 40.0, 16000.0

wav, name, outdir = sys.argv[1], sys.argv[2], sys.argv[3]
x, fs = read_wav_f32(wav)
assert fs == FS
n = len(x)
L, R = x[:, 0], x[:, 1]
mid = 0.5 * (L + R)
side = 0.5 * (L - R)
res = {"file": wav, "fs": fs, "samples": n, "duration_s": n / fs,
       "params": {"nfft": NFFT, "hop": HOP, "window": "periodic Hann", "hpss_kernel_time_frames": KH,
                  "hpss_kernel_freq_bins": KP, "hpss_mask": "soft, power 2 (Fitzgerald 2010 / Wiener)",
                  "feature_band_hz": [FMIN, FMAX]}}

# ------------------------------------------------------------------ global level statistics
db = lambda v: 10 * np.log10(np.maximum(v, 1e-30))  # noqa: E731
res["sample_peak_dbfs"] = float(20 * np.log10(np.abs(x).max()))
res["true_peak_dbtp_4x"] = true_peak_dbtp(x, 4)
res["rms_dbfs_L"] = float(db((L ** 2).mean()))
res["rms_dbfs_R"] = float(db((R ** 2).mean()))
res["dc_dbfs_L"] = float(20 * np.log10(abs(L.mean()) + 1e-30))
res["dc_dbfs_R"] = float(20 * np.log10(abs(R.mean()) + 1e-30))
res["lr_correlation"] = float(np.corrcoef(L, R)[0, 1])
res["side_to_mid_db"] = float(db((side ** 2).sum() / (mid ** 2).sum()))
clip = int((np.abs(x) >= 0.999).sum())
res["samples_abs_ge_0.999"] = clip

h = k_weight_ir()
xk = k_weight(x, h)
res["integrated_lufs_approx"] = integrated_loudness(xk, fs)
res["lra_lu_approx"] = loudness_range(xk, fs)
tm, lm, _ = block_loudness(xk, fs, 0.4, 0.1)
ts, lst, _ = block_loudness(xk, fs, 3.0, 0.1)
res["momentary_max_lufs_approx"] = float(lm.max())
res["shortterm_max_lufs_approx"] = float(lst.max())
# unweighted short-term RMS, 400 ms windows, 100 ms hop (mid+side power = mean of channels)
p = (x ** 2).mean(axis=1)
c = np.concatenate([[0.0], np.cumsum(p)])
w = int(0.4 * fs)
st = np.arange(0, n - w + 1, int(0.1 * fs))
rms400 = db((c[st + w] - c[st]) / w)

# ------------------------------------------------------------------ STFT + HPSS
XL = stft(L, NFFT, HOP)
XR = stft(R, NFFT, HOP)
XM = 0.5 * (XL + XR)
M = np.abs(XM).astype(np.float32)
freqs = np.fft.rfftfreq(NFFT, 1 / fs)
nfr = M.shape[1]
tfr = np.arange(nfr) * HOP / fs  # frame centres (STFT is centred by nfft/2 padding)
Hm = median_filter_axis(M, KH, axis=1)
Pm = median_filter_axis(M, KP, axis=0)
den = Hm.astype(np.float64) ** 2 + Pm.astype(np.float64) ** 2 + 1e-20
maskP = (Pm.astype(np.float64) ** 2 / den)
maskH = 1.0 - maskP
PL, PR = istft(XL * maskP, n, NFFT, HOP), istft(XR * maskP, n, NFFT, HOP)
HL, HR = istft(XL * maskH, n, NFFT, HOP), istft(XR * maskH, n, NFFT, HOP)
pmid = 0.5 * (PL + PR)
hmid = 0.5 * (HL + HR)
recon_err = db(((PL + HL - L) ** 2).sum() / (L ** 2).sum())
res["hpss_reconstruction_error_db"] = float(recon_err)

EP = (np.abs(XM) ** 2) * maskP  # percussive power per bin/frame (mid)
EH = (np.abs(XM) ** 2) * maskH
band = (freqs >= FMIN) & (freqs <= FMAX)

# long-term spectrum and codec bandwidth
lt = (np.abs(XM) ** 2).mean(axis=1)
ltdb = db(lt)
ref = ltdb[(freqs > 9000) & (freqs < 11000)].mean()
above = np.where((freqs > 11000) & (ltdb < ref - 30))[0]
res["longterm_spectrum_cutoff_hz_(30dB_below_10kHz_level)"] = float(freqs[above[0]]) if len(above) else None
octs = [(20, 63), (63, 125), (125, 250), (250, 500), (500, 1000), (1000, 2000), (2000, 4000),
        (4000, 8000), (8000, 16000), (16000, 24000)]
tot = lt.sum()
res["longterm_band_energy_share_pct"] = {"%d-%d" % b: float(100 * lt[(freqs >= b[0]) & (freqs < b[1])].sum() / tot)
                                         for b in octs}
res["percussive_energy_share_pct"] = float(100 * EP.sum() / (EP.sum() + EH.sum()))
res["side_share_by_band_db"] = {}
SS = 0.5 * (XL - XR)
for b in octs[:-1]:
    sel = (freqs >= b[0]) & (freqs < b[1])
    res["side_share_by_band_db"]["%d-%d" % b] = float(db((np.abs(SS[sel]) ** 2).sum() / (np.abs(XM[sel]) ** 2).sum()))

# spectral centroid over time (mid, full mix)
Pw = np.abs(XM[band]) ** 2
cent = (freqs[band][:, None] * Pw).sum(0) / (Pw.sum(0) + 1e-20)

# ------------------------------------------------------------------ onset detection (spectral flux)
Pn = np.abs(XM) * maskP
g = 1000.0 / np.percentile(Pn[band], 99.9)
LG = np.log1p(g * Pn[band])
flux = np.maximum(LG[:, 1:] - LG[:, :-1], 0).sum(0)
flux = np.concatenate([[0.0], flux])
med = np.median(flux)
mad = np.median(np.abs(flux - med)) * 1.4826
fz = (flux - med) / mad


def pick(fz, delta, wthr=25, wmax=3, minsep=5):
    from numpy.lib.stride_tricks import sliding_window_view
    fp = np.pad(fz, (wthr, wthr), mode="edge")
    thr = np.median(sliding_window_view(fp, 2 * wthr + 1), axis=-1) + delta
    fpm = np.pad(fz, (wmax, wmax), mode="constant", constant_values=-1e9)
    lmax = sliding_window_view(fpm, 2 * wmax + 1).max(-1)
    cand = np.where((fz >= lmax) & (fz > thr))[0]
    out = []
    for i in cand:
        if not out or i - out[-1] >= minsep:
            out.append(int(i))
    return np.array(out, dtype=int), thr


DELTA = 3.0
on, thr = pick(fz, DELTA)
res["onset_params"] = {"flux": "half-wave rectified log1p(g*|P|) difference, 40 Hz-16 kHz, lag 1 frame",
                       "normalisation": "(flux - median) / (1.4826 * MAD)",
                       "threshold": "moving median over +-25 frames (+-267 ms) + delta",
                       "delta": DELTA, "local_max_window_frames": 3, "min_separation_frames": 5}
res["onset_count_by_delta"] = {str(d): int(len(pick(fz, d)[0])) for d in (1.5, 3.0, 6.0, 12.0)}

# periodicity of the flux (tempo evidence)
fc = fz - fz.mean()
ac = np.fft.irfft(np.abs(np.fft.rfft(fc, 2 * len(fc))) ** 2)[: len(fc)]
ac /= ac[0]
lags = np.arange(len(ac)) * HOP / fs
sel = (lags >= 0.25) & (lags <= 2.0)
k = np.argmax(ac[sel])
res["flux_autocorr_peak"] = {"lag_s": float(lags[sel][k]), "bpm": float(60 / lags[sel][k]), "r": float(ac[sel][k])}

# ------------------------------------------------------------------ per-onset features
env_hop = int(0.005 * fs)  # 5 ms RMS envelope of percussive mid
ne = n // env_hop
penv = db((pmid[: ne * env_hop].reshape(ne, env_hop) ** 2).mean(1))
henv = db((hmid[: ne * env_hop].reshape(ne, env_hop) ** 2).mean(1))
tenv = (np.arange(ne) + 0.5) * env_hop / fs


def t20(t0, t1):
    """Schroeder decay of the percussive envelope from its peak in [t0, t1]."""
    i0, i1 = int(t0 / 0.005), min(int(t1 / 0.005), ne)
    if i1 - i0 < 8:
        return None
    seg = penv[i0:i1]
    ip = int(np.argmax(seg[: max(3, min(len(seg), 12))]))  # peak within first 60 ms
    seg = seg[ip:]
    # local floor: 10th percentile of the envelope over +-1.5 s
    j0, j1 = max(0, i0 - 300), min(ne, i1 + 300)
    floor = np.percentile(penv[j0:j1], 10)
    dr = seg[0] - floor
    e = 10 ** (seg / 10) - 10 ** (floor / 10)
    # truncate where the envelope reaches floor + 3 dB
    below = np.where(seg < floor + 3)[0]
    if len(below):
        e = e[: below[0]]
    e = np.maximum(e, 0)
    if len(e) < 4 or e.sum() <= 0:
        return {"dynamic_range_db": float(dr)}
    edc = db(np.cumsum(e[::-1])[::-1] / e.sum())
    out = {"dynamic_range_db": float(dr)}
    tt = np.arange(len(edc)) * 0.005
    s10 = np.where(edc <= -10)[0]
    if len(s10):
        m = edc[: s10[0] + 1]
        sl = np.polyfit(tt[: s10[0] + 1], m, 1)[0]
        out["edt_s"] = float(-60 / sl) if sl < 0 else None
    a = np.where(edc <= -5)[0]
    b = np.where(edc <= -25)[0]
    if len(a) and len(b) and b[0] - a[0] >= 3:
        sl = np.polyfit(tt[a[0]: b[0] + 1], edc[a[0]: b[0] + 1], 1)[0]
        out["t20_based_t60_s"] = float(-60 / sl) if sl < 0 else None
    return out


onsets = []
for j, i in enumerate(on):
    t = tfr[i]
    tnext = tfr[on[j + 1]] if j + 1 < len(on) else n / fs
    gap = tnext - t
    # attack spectrum: frames i-1 .. i+5 (about 64 ms), bounded by the next onset
    i1 = min(i + 6, on[j + 1] if j + 1 < len(on) else nfr)
    sp = EP[band, max(i - 1, 0):i1].sum(1)
    sh = EH[band, max(i - 1, 0):i1].sum(1)
    fb = freqs[band]
    tot_e = sp.sum() + 1e-30
    cen = float((fb * sp).sum() / tot_e)
    bw = float(np.sqrt(((fb - cen) ** 2 * sp).sum() / tot_e))
    cs = np.cumsum(sp) / tot_e
    f05, f95 = float(fb[np.searchsorted(cs, 0.05)]), float(fb[min(np.searchsorted(cs, 0.95), len(fb) - 1)])
    peakf = float(fb[np.argmax(sp)])
    flat = float(np.exp(np.mean(np.log(sp + 1e-30))) / (sp.mean() + 1e-30))
    # percussive-to-harmonic ratio, full band and inside the event's 90 % band
    phr = float(db(sp.sum() / (sh.sum() + 1e-30)))
    inb = (fb >= f05) & (fb <= f95)
    phr_b = float(db(sp[inb].sum() / (sh[inb].sum() + 1e-30)))
    # refined attack time: 50 % of max of 1 ms percussive RMS in [t-40 ms, t+40 ms]
    s0, s1 = max(0, int((t - 0.04) * fs)), min(n, int((t + 0.04) * fs))
    seg = pmid[s0:s1]
    nb = len(seg) // 48
    e1 = (seg[: nb * 48].reshape(nb, 48) ** 2).mean(1)
    k50 = int(np.argmax(e1 >= 0.5 * e1.max())) if nb else 0
    t_att = (s0 + k50 * 48) / fs
    # level of percussive mid in 60 ms after attack
    a0, a1 = int(t_att * fs), min(n, int((t_att + 0.06) * fs))
    lev = float(db((pmid[a0:a1] ** 2).mean()))
    # duration to -20 dB on the 5 ms envelope
    ie = int(t_att / 0.005)
    ie_end = min(ne, int(tnext / 0.005))
    pk = ie + int(np.argmax(penv[ie: min(ie + 12, ie_end)])) if ie_end > ie else ie
    pkv = penv[pk] if pk < ne else -300
    d20 = None
    capped = True
    for q in range(pk, ie_end):
        if penv[q] < pkv - 20:
            d20 = (q - ie) * 0.005
            capped = False
            break
    if d20 is None:
        d20 = (ie_end - ie) * 0.005
    dec = t20(t_att, min(tnext, t_att + 2.0))
    # stereo of the percussive component, 100 ms
    b0, b1 = int(t_att * fs), min(n, int((t_att + 0.1) * fs))
    pl, pr = PL[b0:b1], PR[b0:b1]
    corr = float(np.corrcoef(pl, pr)[0, 1]) if b1 - b0 > 10 else None
    sm = float(db(((pl - pr) ** 2).sum() / (((pl + pr) ** 2).sum() + 1e-30)))
    bal = float(db((pl ** 2).sum() / ((pr ** 2).sum() + 1e-30)))
    # harmonic energy change around the onset (note onsets add sustained harmonic energy)
    hpre = henv[max(0, ie - 40): ie].mean() if ie > 0 else -300
    hpost = henv[ie + 10: ie + 60].mean() if ie + 60 < ne else -300
    onsets.append({"i": int(i), "t_frame_s": float(t), "t_attack_s": float(t_att), "gap_to_next_s": float(gap),
                   "flux_z": float(fz[i]), "level_dbfs_60ms": lev, "peak_env_dbfs_5ms": float(pkv),
                   "centroid_hz": cen, "bandwidth_hz": bw, "band90_hz": [f05, f95], "peak_hz": peakf,
                   "flatness": flat, "phr_db_full": phr, "phr_db_in_band": phr_b,
                   "dur_minus20db_s": float(d20), "dur_capped_by_next_onset": capped,
                   "decay": dec, "stereo_corr_100ms": corr, "side_to_mid_db_100ms": sm,
                   "lr_balance_db": bal, "harm_change_db": float(hpost - hpre)})
res["onsets"] = onsets

# ------------------------------------------------------------------ per-second segment table (1 s)
segs = []
for s in range(int(np.ceil(n / fs))):
    fsel = (tfr >= s) & (tfr < s + 1)
    ep, eh = EP[band][:, fsel].sum(), EH[band][:, fsel].sum()
    msel = (tm + 0.2 >= s) & (tm + 0.2 < s + 1)
    ssel = (st / fs + 0.2 >= s) & (st / fs + 0.2 < s + 1)
    segs.append({"t0": s, "momentary_max_lufs": float(lm[msel].max()) if msel.any() else None,
                 "rms400_max_dbfs": float(rms400[ssel].max()) if ssel.any() else None,
                 "phr_db": float(db(ep / (eh + 1e-30))),
                 "onsets": int(((tfr[on] >= s) & (tfr[on] < s + 1)).sum()),
                 "centroid_hz_median": float(np.median(cent[fsel])) if fsel.any() else None,
                 "side_to_mid_db": float(db((side[s * fs:(s + 1) * fs] ** 2).sum() /
                                            ((mid[s * fs:(s + 1) * fs] ** 2).sum() + 1e-30)))})
res["segments_1s"] = segs

with open("%s/%s.json" % (outdir, name), "w") as f:
    json.dump(res, f, indent=1)
np.savez_compressed("%s/%s.npz" % (outdir, name), tm=tm, lm=lm, ts=ts, lst=lst, rms400=rms400,
                    rms_t=st / fs, fz=fz, thr=thr, on=on, tfr=tfr, cent=cent, penv=penv, henv=henv,
                    tenv=tenv, EPb=db(EP[band]).astype(np.float32), EHb=db(EH[band]).astype(np.float32),
                    fb=freqs[band])
# percussive and harmonic stems for spectrogram viewing (scratch only)
from common import write_png_gray  # noqa: E402,F401
import struct  # noqa: E402


def write_wav(path, y):
    y = y.astype("<f4")
    ch = y.shape[1]
    data = y.tobytes()
    hdr = b"RIFF" + struct.pack("<I", 36 + len(data)) + b"WAVEfmt " + struct.pack(
        "<IHHIIHH", 16, 3, ch, fs, fs * 4 * ch, 4 * ch, 32) + b"data" + struct.pack("<I", len(data))
    with open(path, "wb") as f:
        f.write(hdr + data)


write_wav("%s/%s_perc.wav" % (outdir, name), np.stack([PL, PR], 1))
write_wav("%s/%s_harm.wav" % (outdir, name), np.stack([HL, HR], 1))
print(json.dumps({k: v for k, v in res.items() if k not in ("onsets", "segments_1s")}, indent=1))
print("onsets:", len(onsets))
