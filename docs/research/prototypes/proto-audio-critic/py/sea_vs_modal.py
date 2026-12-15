"""Proto C: statistical (infinite-plate mobility) vs explicit modal energy injection for a large slab.
Simply supported Kirchhoff plate (a consistency check of the two renderings of the SAME physics;
not a claim about real slab accuracy). Hertz-like force spectrum |F(f)|=J*Phi(f*tau) is applied
identically to both. Band energy: modal = sum_k phi_k(x0)^2 |F(f_k)|^2 / 2 (mass-normalised modes,
impulse-like excitation); statistical = 2*int_band |F|^2 Re(Y_inf) df, Y_inf = 1/(8 sqrt(D rho h)).
Reports, per 1/3-octave band: modes in band, modes per ERB, and the spread (10/50/90 %) of
10*log10(E_modal/E_stat) over random drive points.
"""
import json, numpy as np
E, nu, rho = 30e9, 0.2, 2400.0
a, b, h = 3.0, 2.5, 0.15
D = E*h**3/(12*(1-nu**2)); mA = rho*h; M = mA*a*b
Yinf = 1/(8*np.sqrt(D*mA))
fmax = 20000.0
kmax = int(np.sqrt(fmax/((np.pi/2)*np.sqrt(D/mA)))*max(a,b))+2
mm, nn = np.meshgrid(np.arange(1,kmax+1), np.arange(1,kmax+1), indexing='ij')
f = (np.pi/2)*np.sqrt(D/mA)*((mm/a)**2+(nn/b)**2)
sel = f <= fmax; f = f[sel]; mm = mm[sel]; nn = nn[sel]
order = np.argsort(f); f, mm, nn = f[order], mm[order], nn[order]
nf_theory = (a*b/2)*np.sqrt(mA/D)
tau = 300e-6  # contact duration (s); spectrum shape: Hertz-like Gaussian-ish proxy |F|/J = exp(-(f tau/1.2)^2*ln10/2*?) 
def Fmag(fr):  # simple smooth low-pass standing in for Phi(f*tau); identical in both renderings
    x = fr*tau; return np.exp(-0.5*(x/0.55)**2)
rng = np.random.default_rng(7)
centres = 1000*2.0**(np.arange(-15, 14)/3.0)
res = []
P = rng.uniform([0,0],[a,b],(400,2))
phi2 = (4/M)*(np.sin(np.outer(P[:,0], mm*np.pi/a))*np.sin(np.outer(P[:,1], nn*np.pi/b)))**2  # (points, modes)
Ek = phi2*(Fmag(f)**2)/2  # J=1
for fc in centres:
    lo, hi = fc/2**(1/6), fc*2**(1/6)
    if hi > fmax: break
    inb = (f >= lo) & (f < hi)
    fg = np.linspace(lo, hi, 400)
    Estat = 2*np.trapezoid(Fmag(fg)**2*Yinf, fg)
    if inb.sum() == 0:
        res.append(dict(fc=round(fc,1), modes=0)); continue
    Em = Ek[:, inb].sum(1)
    r = 10*np.log10(Em/Estat)
    erb = 24.7*(4.37*fc/1000+1)
    res.append(dict(fc=round(fc,1), modes=int(inb.sum()), modes_per_ERB=round(inb.sum()/(hi-lo)*erb,2),
                    dB_p10=round(float(np.percentile(r,10)),2), dB_median=round(float(np.median(r)),2),
                    dB_p90=round(float(np.percentile(r,90)),2), dB_mean_energy=round(float(10*np.log10(np.mean(Em)/Estat)),2)))
print(json.dumps(dict(modes_below_20k=int(len(f)), n_per_Hz_theory=nf_theory, n_theory_20k=nf_theory*fmax,
                      f1=float(f[0]), Yinf=Yinf)))
for r in res: print(json.dumps(r))
