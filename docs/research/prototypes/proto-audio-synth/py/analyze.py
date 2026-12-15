"""Objective analysis of rendered float WAVs (numpy only)."""
import numpy as np, json, sys, os, glob
FS = 48000

def read_wav_f32(path):
    b = open(path, 'rb').read()
    assert b[:4] == b'RIFF' and b[8:12] == b'WAVE'
    i = 12; fmt = None; data = None
    while i < len(b):
        cid = b[i:i+4]; sz = int.from_bytes(b[i+4:i+8], 'little'); body = b[i+8:i+8+sz]
        if cid == b'fmt ': fmt = (int.from_bytes(body[0:2], 'little'), int.from_bytes(body[2:4], 'little'), int.from_bytes(body[4:8], 'little'), int.from_bytes(body[14:16], 'little'))
        if cid == b'data': data = body
        i += 8 + sz + (sz & 1)
    assert fmt == (3, 1, FS, 32), fmt
    return np.frombuffer(data, dtype='<f4').astype(np.float64)

def biquad(x, b, a):
    y = np.zeros_like(x); x1 = x2 = y1 = y2 = 0.0
    b0, b1, b2 = b; _, a1, a2 = a
    for n in range(len(x)):
        xn = x[n]; yn = b0*xn + b1*x1 + b2*x2 - a1*y1 - a2*y2
        x2, x1, y2, y1 = x1, xn, y1, yn; y[n] = yn
    return y

def lufs(x):
    # ITU-R BS.1770-4 K-weighting (48 kHz coefficients) + gated integration
    y = biquad(x, (1.53512485958697, -2.69169618940638, 1.19839281085285), (1.0, -1.69065929318241, 0.73248077421585))
    y = biquad(y, (1.0, -2.0, 1.0), (1.0, -1.99004745483398, 0.99007225036621))
    blk, hop = int(0.4*FS), int(0.1*FS)
    if len(y) < blk: y = np.concatenate([y, np.zeros(blk-len(y))])
    z = np.array([np.mean(y[i:i+blk]**2) for i in range(0, len(y)-blk+1, hop)])
    l = -0.691 + 10*np.log10(z + 1e-30)
    z1 = z[l > -70]
    if len(z1) == 0: return -np.inf
    lr = -0.691 + 10*np.log10(np.mean(z1)) - 10
    z2 = z[(l > -70) & (l > lr)]
    return -0.691 + 10*np.log10(np.mean(z2))

def true_peak(x, os_=4):
    n = len(x); N = 1 << int(np.ceil(np.log2(n)))
    X = np.fft.rfft(x, N); Y = np.zeros(N*os_//2 + 1, complex); Y[:len(X)] = X
    y = np.fft.irfft(Y, N*os_)*os_
    return np.max(np.abs(y))

def band_energy_frac(x, f_lo, f_hi):
    X = np.abs(np.fft.rfft(x))**2; f = np.fft.rfftfreq(len(x), 1/FS)
    return X[(f >= f_lo) & (f < f_hi)].sum()/max(X.sum(), 1e-300)

def frame_hf_max(x, f_lo=20000, frame=256):
    w = np.hanning(frame); worst = 0.0; worst_t = 0
    f = np.fft.rfftfreq(frame, 1/FS); m = f >= f_lo
    pk = np.max(np.abs(x))
    for i in range(0, len(x)-frame, frame//2):
        seg = x[i:i+frame]
        if np.max(np.abs(seg)) < 1e-3*pk: continue        # ignore frames > 60 dB below peak
        X = np.abs(np.fft.rfft(seg*w))**2
        r = X[m].sum()/max(X.sum(), 1e-300)
        if r > worst: worst, worst_t = r, i/FS
    return worst, worst_t

def onset_spectrum(x, ms=5.0):
    i0 = np.argmax(np.abs(x) > 1e-4*np.max(np.abs(x)))
    n = int(ms*1e-3*FS); seg = x[i0:i0+n]*np.hanning(n)
    X = np.abs(np.fft.rfft(seg, 8192))**2; f = np.fft.rfftfreq(8192, 1/FS)
    cen = (f*X).sum()/X.sum()
    e = np.cumsum(X)/X.sum(); f95 = f[np.searchsorted(e, 0.95)]
    hi = X[f >= 10000].sum()/X.sum()
    return cen, f95, hi

def mode_t60(x, f0, d_pred):
    """STFT-bin tracking of one mode; fit dB slope between -3 and -33 dB below its max."""
    t60p = 6.908/d_pred
    nf = 8192 if t60p > 1.0 else (2048 if t60p > 0.25 else 512)
    hop = max(nf//32, 16)
    w = np.hanning(nf); k = int(round(f0*nf/FS))
    mags = []
    for i in range(0, len(x)-nf, hop):
        X = np.fft.rfft(x[i:i+nf]*w)
        mags.append(np.max(np.abs(X[max(k-1,0):k+2])))
    m = 20*np.log10(np.array(mags) + 1e-30); t = np.arange(len(m))*hop/FS
    i_pk = np.argmax(m); sel = (np.arange(len(m)) > i_pk) & (m < m[i_pk]-3) & (m > m[i_pk]-33)
    if sel.sum() < 5: return None
    slope = np.polyfit(t[sel], m[sel], 1)[0]
    return -60.0/slope, 6.908/d_pred

if __name__ == '__main__':
    wavdir = sys.argv[1]; outdir = sys.argv[2]
    results = []
    modes_for = {'granite_block': '01 02 03 04 05', 'oak_plank': '06', 'steel_bar': '07', 'glass_pane': '08'}
    strike_for = {'01': 0, '02': 0, '03': 0, '04': 0, '05': 2, '06': 0, '07': 0, '08': 0}
    for p in sorted(glob.glob(os.path.join(wavdir, '*.wav'))):
        name = os.path.basename(p); x = read_wav_f32(p)
        pk = np.max(np.abs(x)); r = dict(file=name, seconds=len(x)/FS)
        r['peak_dBFS'] = 20*np.log10(pk); r['true_peak_dBFS'] = 20*np.log10(true_peak(x))
        r['peak_dB_SPL_1m'] = 20*np.log10(pk*20/2e-5)
        r['dc_rel_peak_dB'] = 20*np.log10(abs(np.mean(x))/pk + 1e-30)
        r['energy_above_20k_dB'] = 10*np.log10(band_energy_frac(x, 20000, 24001) + 1e-30)
        hf, hft = frame_hf_max(x); r['worst_frame_hf_frac_dB'] = 10*np.log10(hf + 1e-30); r['worst_frame_t'] = hft
        nz = np.nonzero(np.abs(x) > 0)[0]
        r['first_sample_rel_peak_dB'] = 20*np.log10(abs(x[nz[0]])/pk + 1e-30) if len(nz) else None
        r['last_sample_rel_peak_dB'] = 20*np.log10(abs(x[-1])/pk + 1e-30)
        cen, f95, hi = onset_spectrum(x); r['onset_centroid_hz'] = cen; r['onset_f95_hz'] = f95; r['onset_frac_above_10k'] = hi
        r['LUFS'] = lufs(x)
        tag = name[:2]
        for obj, tags in modes_for.items():
            if tag in tags.split():
                M = np.loadtxt(os.path.join(outdir, obj + '.modes'))
                f, d, g = M[:,0], M[:,1], M[:, 5 + strike_for[tag]]
                P = np.abs(M[:,3] + 1j*M[:,4])
                pred = (P*np.abs(g)/(2*np.pi*f))**2/(4*d)      # relative ringing energy per mode
                t60 = 6.908/d
                nf_k = np.where(t60 > 1.0, 8192, np.where(t60 > 0.25, 2048, 512))
                gap = np.array([np.min(np.abs(np.delete(f, k) - f[k])) for k in range(len(f))])
                isolated = gap > 4*FS/nf_k                        # STFT bin tracking needs separated modes
                order = [k for k in np.argsort(pred)[::-1] if isolated[k]]
                top = order[:4]
                checks = []
                for k in top:
                    if 6.908/d[k] > 0.85*len(x)/FS: continue
                    res = mode_t60(x, f[k], d[k])
                    if res: checks.append(dict(f=round(f[k],1), t60_meas=round(res[0],4), t60_pred=round(res[1],4), err_pct=round(100*(res[0]/res[1]-1),1)))
                r['mode_decay_checks'] = checks
        results.append(r)
        print(json.dumps(r))
    json.dump(results, open(os.path.join(wavdir, 'analysis.json'), 'w'), indent=1)
