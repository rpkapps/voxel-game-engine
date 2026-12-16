"""Shared helpers for the independent audio check (numpy only)."""
import struct
import numpy as np

SR = 48000


def load_wav_s16(path):
    """Parse a PCM s16 WAV by walking its chunks; returns float32 array (n, ch) in [-1, 1)."""
    with open(path, 'rb') as f:
        data = f.read()
    assert data[:4] == b'RIFF' and data[8:12] == b'WAVE'
    pos = 12
    fmt = None
    while pos + 8 <= len(data):
        cid = data[pos:pos + 4]
        size = struct.unpack('<I', data[pos + 4:pos + 8])[0]
        body = pos + 8
        if cid == b'fmt ':
            fmt = struct.unpack('<HHIIHH', data[body:body + 16])
        elif cid == b'data':
            assert fmt is not None and fmt[0] == 1 and fmt[5] == 16, fmt
            ch = fmt[1]
            assert fmt[2] == SR
            n = size // (2 * ch)
            x = np.frombuffer(data, dtype='<i2', count=n * ch, offset=body).reshape(n, ch)
            return x.astype(np.float32) / 32768.0
        pos = body + size + (size & 1)
    raise ValueError('no data chunk')


def bandpass_fft(x, lo, hi, sr=SR):
    """Zero-phase brick-wall band-pass by FFT (for short snippets / analysis only)."""
    n = len(x)
    nf = 1 << int(np.ceil(np.log2(max(n, 2))))
    X = np.fft.rfft(x, nf)
    f = np.fft.rfftfreq(nf, 1.0 / sr)
    X[(f < lo) | (f > hi)] = 0
    return np.fft.irfft(X, nf)[:n]


def stft_mag(x, n, hop, sr=SR):
    """Magnitude STFT, Hann window; frame i starts at i*hop. Returns (frames, bins), freqs, frame start times."""
    w = np.hanning(n).astype(np.float32)
    nfr = 1 + (len(x) - n) // hop
    out = np.empty((nfr, n // 2 + 1), dtype=np.float32)
    step = 2048
    for s in range(0, nfr, step):
        e = min(nfr, s + step)
        idx = (np.arange(s, e)[:, None] * hop + np.arange(n)[None, :])
        out[s:e] = np.abs(np.fft.rfft(x[idx] * w, axis=1))
    f = np.fft.rfftfreq(n, 1.0 / sr)
    t = np.arange(nfr) * hop / sr
    return out, f, t


def ncc_max(a, b, maxlag):
    """Max normalised cross-correlation of a against b over integer shifts |s| <= maxlag.
    b must be longer than a by 2*maxlag; a is compared with b[maxlag+s : maxlag+s+len(a)]."""
    a = a - a.mean()
    na = np.sqrt(np.sum(a * a)) + 1e-20
    best, bests = -2.0, 0
    L = len(a)
    nf = 1 << int(np.ceil(np.log2(len(b) + L)))
    c = np.fft.irfft(np.fft.rfft(b, nf) * np.conj(np.fft.rfft(a, nf)), nf)
    # c[k] = sum a[i] b[i+k]
    cs = np.concatenate([[0.0], np.cumsum(b.astype(np.float64))])
    cs2 = np.concatenate([[0.0], np.cumsum(b.astype(np.float64) ** 2)])
    for k in range(0, min(2 * maxlag, len(b) - L) + 1):
        sb = cs[k + L] - cs[k]
        sb2 = cs2[k + L] - cs2[k]
        vb = sb2 - sb * sb / L
        if vb <= 0:
            continue
        r = c[k] / (na * np.sqrt(vb))
        if r > best:
            best, bests = r, k - maxlag
    return float(best), int(bests)
