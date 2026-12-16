"""Shared helpers (copied from the trailer study features/audio-scripts/common.py; numpy only; run with python3 -I).

Data files read here are untrusted media decoded by ffmpeg; nothing in them is executed.
"""
import struct
import zlib

import numpy as np

FS = 48000


def read_wav_f32(path):
    """Minimal RIFF/WAVE reader for IEEE float32 (format 3) or WAVE_FORMAT_EXTENSIBLE float."""
    with open(path, "rb") as f:
        data = f.read()
    if data[0:4] != b"RIFF" or data[8:12] != b"WAVE":
        raise ValueError("not a RIFF/WAVE file")
    pos = 12
    fmt = None
    pcm = None
    while pos + 8 <= len(data):
        cid = data[pos:pos + 4]
        size = struct.unpack("<I", data[pos + 4:pos + 8])[0]
        body = data[pos + 8:pos + 8 + size]
        if cid == b"fmt ":
            tag, ch, sr, _br, _ba, bits = struct.unpack("<HHIIHH", body[:16])
            if tag == 0xFFFE:
                tag = struct.unpack("<H", body[24:26])[0]
            fmt = (tag, ch, sr, bits)
        elif cid == b"data":
            pcm = body
        pos += 8 + size + (size & 1)
    if fmt is None or pcm is None:
        raise ValueError("missing fmt or data chunk")
    tag, ch, sr, bits = fmt
    if tag != 3 or bits != 32:
        raise ValueError("expected float32, got tag=%d bits=%d" % (tag, bits))
    x = np.frombuffer(pcm, dtype="<f4").astype(np.float64)
    x = x[: (len(x) // ch) * ch].reshape(-1, ch)
    return x, sr


def write_png_gray(path, img):
    """img: 2-D uint8 array (rows top->bottom). Minimal PNG writer (zlib from stdlib)."""
    h, w = img.shape
    raw = b"".join(b"\x00" + img[r].tobytes() for r in range(h))

    def chunk(tag, payload):
        c = struct.pack(">I", len(payload)) + tag + payload
        return c + struct.pack(">I", zlib.crc32(tag + payload) & 0xFFFFFFFF)

    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 0, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 6))
    png += chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)


def write_png_rgb(path, img):
    """img: (h, w, 3) uint8."""
    h, w, _ = img.shape
    raw = b"".join(b"\x00" + img[r].tobytes() for r in range(h))

    def chunk(tag, payload):
        c = struct.pack(">I", len(payload)) + tag + payload
        return c + struct.pack(">I", zlib.crc32(tag + payload) & 0xFFFFFFFF)

    png = b"\x89PNG\r\n\x1a\n"
    png += chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
    png += chunk(b"IDAT", zlib.compress(raw, 6))
    png += chunk(b"IEND", b"")
    with open(path, "wb") as f:
        f.write(png)


# ---------------------------------------------------------------- filters

def biquad_ir(b, a, n):
    """Impulse response of a biquad (direct form I), length n, pure python loop."""
    y = np.zeros(n)
    x1 = x2 = y1 = y2 = 0.0
    for i in range(n):
        x0 = 1.0 if i == 0 else 0.0
        y0 = b[0] * x0 + b[1] * x1 + b[2] * x2 - a[1] * y1 - a[2] * y2
        y[i] = y0
        x2, x1 = x1, x0
        y2, y1 = y1, y0
    return y


def fft_convolve(x, h):
    """Linear convolution of 1-D x with h via FFT, output truncated to len(x) (causal filter)."""
    n = len(x) + len(h) - 1
    nfft = 1 << (n - 1).bit_length()
    y = np.fft.irfft(np.fft.rfft(x, nfft) * np.fft.rfft(h, nfft), nfft)
    return y[: len(x)]


# ITU-R BS.1770-4 K-weighting coefficients for fs = 48 kHz (stage 1 pre-filter, stage 2 RLB).
KW_B1 = [1.53512485958697, -2.69169618940638, 1.19839281085285]
KW_A1 = [1.0, -1.69065929318241, 0.73248077421585]
KW_B2 = [1.0, -2.0, 1.0]
KW_A2 = [1.0, -1.99004745483398, 0.99007225036621]


def k_weight_ir(n=1 << 16):
    h1 = biquad_ir(KW_B1, KW_A1, n)
    h2 = biquad_ir(KW_B2, KW_A2, n)
    return fft_convolve(np.concatenate([h1, np.zeros(n)]), h2)[: n]


def k_weight(x, h=None):
    if h is None:
        h = k_weight_ir()
    return np.stack([fft_convolve(x[:, c], h) for c in range(x.shape[1])], axis=1)


def block_loudness(xk, fs, win_s, hop_s):
    """Loudness (LKFS) of overlapping blocks from K-weighted multichannel signal (L, R weights 1)."""
    win = int(round(win_s * fs))
    hop = int(round(hop_s * fs))
    p = (xk ** 2).sum(axis=1)  # sum over channels with G=1
    c = np.concatenate([[0.0], np.cumsum(p)])
    starts = np.arange(0, len(p) - win + 1, hop)
    ms = (c[starts + win] - c[starts]) / win
    with np.errstate(divide="ignore"):
        lk = -0.691 + 10.0 * np.log10(ms)
    return starts / fs, lk, ms


def integrated_loudness(xk, fs):
    t, lk, ms = block_loudness(xk, fs, 0.4, 0.1)
    keep = lk > -70.0
    if not keep.any():
        return float("-inf")
    rel = -0.691 + 10 * np.log10(ms[keep].mean()) - 10.0
    keep2 = keep & (lk > rel)
    return float(-0.691 + 10 * np.log10(ms[keep2].mean()))


def loudness_range(xk, fs):
    """EBU Tech 3342 LRA from 3 s short-term blocks (hop 0.1 s here; 3342 permits >= 10 Hz)."""
    t, lk, ms = block_loudness(xk, fs, 3.0, 0.1)
    keep = lk > -70.0
    rel = -0.691 + 10 * np.log10(ms[keep].mean()) - 20.0
    v = lk[keep & (lk > rel)]
    return float(np.percentile(v, 95) - np.percentile(v, 10))


def true_peak_dbtp(x, os=4):
    """True peak estimate by FFT (sinc) oversampling per channel, in dBTP."""
    best = 0.0
    for c in range(x.shape[1]):
        s = x[:, c]
        n = len(s)
        S = np.fft.rfft(s)
        m = n * os
        S2 = np.zeros(m // 2 + 1, dtype=complex)
        S2[: len(S)] = S
        y = np.fft.irfft(S2, m) * os
        best = max(best, float(np.abs(y).max()))
    return 20 * np.log10(best)


# ---------------------------------------------------------------- STFT

def stft(x, nfft=2048, hop=512):
    w = np.hanning(nfft + 1)[:-1]  # periodic Hann
    pad = nfft // 2
    xp = np.concatenate([np.zeros(pad), x, np.zeros(pad + nfft)])
    nfr = 1 + (len(x) + 0) // hop
    idx = np.arange(nfft)[None, :] + hop * np.arange(nfr)[:, None]
    frames = xp[idx] * w[None, :]
    return np.fft.rfft(frames, axis=1).T  # (bins, frames)


def istft(X, n_out, nfft=2048, hop=512):
    w = np.hanning(nfft + 1)[:-1]
    frames = np.fft.irfft(X.T, nfft, axis=1) * w[None, :]
    nfr = frames.shape[0]
    pad = nfft // 2
    out = np.zeros(pad + n_out + 2 * nfft + hop * nfr)
    wsum = np.zeros_like(out)
    for i in range(nfr):
        out[i * hop: i * hop + nfft] += frames[i]
        wsum[i * hop: i * hop + nfft] += w ** 2
    wsum[wsum < 1e-8] = 1.0
    out /= wsum
    return out[pad: pad + n_out]


def median_filter_axis(S, k, axis):
    """Median filter of odd length k along axis (0 = frequency, 1 = time), edge-padded; chunked."""
    from numpy.lib.stride_tricks import sliding_window_view
    r = k // 2
    if axis == 1:
        Sp = np.pad(S, ((0, 0), (r, r)), mode="edge")
        out = np.empty_like(S)
        step = 256
        for b0 in range(0, S.shape[0], step):
            v = sliding_window_view(Sp[b0:b0 + step], k, axis=1)
            out[b0:b0 + step] = np.median(v, axis=-1)
        return out
    Sp = np.pad(S, ((r, r), (0, 0)), mode="edge")
    out = np.empty_like(S)
    step = 256
    for f0 in range(0, S.shape[1], step):
        v = sliding_window_view(Sp[:, f0:f0 + step], k, axis=0)
        out[:, f0:f0 + step] = np.median(v, axis=-1)
    return out
