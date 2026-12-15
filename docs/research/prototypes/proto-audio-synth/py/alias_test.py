import numpy as np, json
from energy_audit import hertz, estar
FS, OS = 48000, 16
def fir():
    n=1025; m=n-1; beta=10.0; fc=21000; fs=FS*OS
    t=np.arange(n)-m/2; wc=2*fc/fs
    h=np.where(t==0, wc, np.sin(np.pi*wc*t)/(np.pi*np.where(t==0,1,t)))*np.i0(beta*np.sqrt(np.maximum(0,1-(2*np.arange(n)/m-1)**2)))/np.i0(beta)
    return h/h.sum()
h = fir(); Hf = lambda f: np.abs(np.exp(-2j*np.pi*np.outer(f, np.arange(len(h)))/(FS*OS))@h)
res = []
for (r, shape, v) in [(0.004, 0.15, 4.43), (0.004, 1.0, 2.0), (0.01, 1.0, 2.0)]:
    m = 2700*4/3*np.pi*r**3; Es = estar(50e9, .25, 50e9, .25)
    F, dt, tau, _ = hertz(m, shape*r, Es, v)               # dt = 1/(48000*256)
    t = (np.arange(len(F))+1)*dt
    f = np.linspace(100, 20000, 400)
    exact = np.abs(np.exp(-2j*np.pi*np.outer(f, t))@F*dt)
    Jtot = F.sum()*dt
    best = {}
    for off in np.linspace(0, 1, 8, endpoint=False):         # pulse start offset within a 48 kHz sample
        t0 = off/FS
        # (a) point sampling at 48 kHz
        ts = np.arange(0, tau + 2/FS, 1/FS) - t0
        Fa = np.interp(ts, t, F, left=0, right=0)
        # (b) box integration over each 48 kHz sample interval (area preserving)
        edges = np.arange(-1, int(tau*FS)+3)/FS - t0
        cum = np.concatenate([[0], np.cumsum(F)*dt]); tc = np.concatenate([[0], t])
        Fb = np.diff(np.interp(edges, tc, cum, left=0, right=Jtot))*FS
        # (c) 16x oversampled + FIR decimation (as in the Rust prototype)
        tos = np.arange(0, tau + 2/FS, 1/(FS*OS)) - t0   # must extend past tau + t0 (was truncating the tail)
        Fos = np.interp(tos, t, F, left=0, right=0)
        y = np.convolve(Fos, h)[::OS]
        def spec(x, delay=0.0):
            n = np.arange(len(x)); return np.abs(np.exp(-2j*np.pi*np.outer(f, n)/FS)@x/FS)
        ea = np.max(np.abs(spec(Fa) - exact))/exact.max()
        eb = np.max(np.abs(spec(Fb) - exact))/exact.max()
        ec = np.max(np.abs(spec(y) - exact*Hf(f)))/exact.max()
        for k, e in (('point', ea), ('box', eb), ('fir', ec)):
            best[k] = max(best.get(k, 0), e)
    rec = dict(r_mm=r*1e3, R_eff_mm=shape*r*1e3, v=v, tau_us=round(tau*1e6, 1),
               worst_err_dB_point=round(20*np.log10(best['point']), 1), worst_err_dB_box=round(20*np.log10(best['box']), 1),
               worst_err_dB_fir=round(20*np.log10(best['fir']), 1),
               exact_rolloff_dB_at_20k=round(20*np.log10(exact[-1]/exact[0]), 1))
    res.append(rec); print(json.dumps(rec))
json.dump(res, open('../out/alias_test.json', 'w'), indent=1)
