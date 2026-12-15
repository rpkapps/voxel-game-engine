"""Force-spectrum level |F(f)|/J at a concrete fragment's first modes (Proto B cases). One thread."""
import sys, numpy as np
sys.path.insert(0, __file__.rsplit('/',1)[0])
from contact_plastic_lib import simulate
Es = 30e9/(2*(1-0.2**2)); m = 2400*0.1**3
cs = np.sqrt(30e9/(2*1.2)/2400)
fq = np.array([2000., 4000., 6000., 8000., 10384.])
for v in (1.0, 3.0, 6.0):
    for py in (np.inf, 0.3e9):
        r = simulate(m, 0.003, Es, v, py); Fs, dt, J = simulate.last
        tt = (np.arange(len(Fs))+0.5)*dt
        lv = 20*np.log10(np.abs(np.exp(-2j*np.pi*np.outer(fq, tt))@Fs)*dt/J + 1e-30)
        print(f"v={v} py={'inf' if not np.isfinite(py) else py/1e9} tau={r['tau_us']:.0f}us  |F|/J dB at " + ', '.join(f"{f/1e3:.1f}k:{l:.0f}" for f,l in zip(fq,lv)))
print('concrete c_s %.0f m/s; 10 cm cube f1 = %.0f Hz' % (cs, 0.455*cs/0.1))
