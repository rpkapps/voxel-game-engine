# Block-size invariance (null) test on white noise, where the AR click detector is blind.
# Gain ramp 0 -> -20 dB over 200 ms (dB-linear), 48 kHz. Compare renders made with different
# control-block sizes against each other; report residual energy re signal during the ramp.
import numpy as np
fs = 48000
rng = np.random.default_rng(12345)
n = fs  # 1 s
x = rng.standard_normal(n) * 0.1
t0, t1 = int(0.3*fs), int(0.5*fs)
def target_db(i):
    i = np.asarray(i, dtype=float)
    return np.clip((i - t0)/(t1 - t0), 0, 1) * -20.0
def render(block, mode):
    g = np.empty(n)
    for b in range(0, n, block):
        e = min(b+block, n)
        if mode == "step":       # one gain per block (zipper)
            g[b:e] = 10**(target_db(b)/20)
        elif mode == "lin":      # per-sample linear between block-start targets
            g0 = 10**(target_db(b)/20); g1 = 10**(target_db(b+block)/20)
            k = np.arange(e-b)/block
            g[b:e] = g0 + (g1-g0)*k
        elif mode == "exact":
            g[b:e] = 10**(target_db(np.arange(b, e))/20)
    return x*g
def resid_db(a, b):
    s = slice(t0, t1+256)
    return 10*np.log10(np.sum((a[s]-b[s])**2)/np.sum(b[s]**2))
ex = render(1, "exact")
for blk in (32, 128, 512):
    print(f"block {blk:4d}: step vs exact {resid_db(render(blk,'step'), ex):7.1f} dB | lin vs exact {resid_db(render(blk,'lin'), ex):7.1f} dB | step({blk}) vs step(1) {resid_db(render(blk,'step'), render(1,'step')):7.1f} dB")
# a single 1-sample discontinuity of a 3 dB gain step in noise: residual of buggy vs reference render
ref = render(128, "lin")
bug = ref.copy(); k = int(0.7*fs); bug[k:k+4800] *= 10**(3/20)
s = slice(0, n)
print(f"3 dB gain error over 100 ms in noise: residual re full-signal energy {10*np.log10(np.sum((bug-ref)**2)/np.sum(ref**2)):.1f} dB")
