"""Energy audit: striker KE vs. modal vibrational energy injected vs. acoustic energy radiated.
Hertz pulse reproduced in numpy (same ODE). E_vib,k = 0.5 * (g_k |F^(w_k)|)^2  (M-orthonormal modes:
an impulse-like modal force of spectrum F^ gives modal velocity amplitude g|F^|, energy 0.5 (g|F^|)^2).
E_rad,k = E_vib,k * d_rad,k / d_k, with d_rad = W/omega^2 recomputed from P1m_rms (omni)."""
import numpy as np, json, sys
RHO, C = 1.204, 343.0
def estar(E1, n1, E2, n2): return 1/((1-n1**2)/E1 + (1-n2**2)/E2)
def hertz(m, R, Es, v, dt=1/(48000*16*16)):
    K = 4/3*Es*np.sqrt(R); x, u, t = 0.0, v, 0.0; F = []
    a = lambda x: -K/m*x**1.5 if x > 0 else 0.0
    while True:
        k1x, k1u = u, a(x); k2x, k2u = u+0.5*dt*k1u, a(x+0.5*dt*k1x)
        k3x, k3u = u+0.5*dt*k2u, a(x+0.5*dt*k2x); k4x, k4u = u+dt*k3u, a(x+dt*k3x)
        x += dt/6*(k1x+2*k2x+2*k3x+k4x); u += dt/6*(k1u+2*k2u+2*k3u+k4u); t += dt
        if x <= 0: break
        F.append(K*x**1.5)
    return np.array(F), dt, t, u
GR = (50e9, 0.25, 2700.0); ST = (200e9, 0.29, 7850.0); GL = (72e9, 0.22, 2520.0); OAKF = (0.154*11e9, 0.35, 750.0)
def main():
  cases = [("granite_block", 0, GR, 9.3312, GR, 0.01, 2.0), ("granite_block", 0, GR, 9.3312, GR, 0.01, 6.0),
           ("oak_plank", 0, OAKF, 1.2, GR, 0.015, 3.0), ("steel_bar", 0, ST, 1.256, ST, 0.006, 1.5),
           ("glass_pane", 0, GL, 1.512, GL, 0.008, 1.0)]
  out = []
  for name, si, om, M, sm, r, v in cases:
      md = np.loadtxt(f'../out/{name}.modes'); meta = json.load(open(f'../out/{name}.json'))
      f, d, Prms, g = md[:,0], md[:,1], md[:,2], md[:, 5+si]
      ms = sm[2]*4/3*np.pi*r**3; meff = ms*M/(ms+M)
      F, dt, tau, vout = hertz(meff, r, estar(om[0], om[1], sm[0], sm[1]), v)
      t = (np.arange(len(F))+1)*dt
      Fh = np.abs(np.exp(-2j*np.pi*np.outer(f, t))@F*dt)
      Evib = 0.5*(g*Fh)**2
      W = 4*np.pi*Prms**2/(2*RHO*C)          # P1m_rms = sqrt(2 rho c W/(4 pi)) -> W per unit q
      drad = W/(2*np.pi*f)**2
      Erad = Evib*drad/d
      KE = 0.5*ms*v*v
      out.append(dict(case=f"{name} v={v}", KE_J=KE, tau_us=tau*1e6, E_vib_J=Evib.sum(), vib_frac_of_KE=Evib.sum()/KE,
                      E_rad_J=Erad.sum(), rad_frac_of_KE=Erad.sum()/KE, rad_frac_of_vib=Erad.sum()/Evib.sum()))
      print(json.dumps(out[-1]))
  json.dump(out, open('../out/energy_audit.json', 'w'), indent=1)

if __name__ == '__main__':
  main()
