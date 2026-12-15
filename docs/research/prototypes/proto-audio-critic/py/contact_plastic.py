"""Proto B: elastic-perfectly-plastic (Thornton-1997-style) contact vs pure Hertz.
Sphere/corner of mass m, effective radius R, on a rigid massive target, effective modulus E*.
Loading: Hertz until mean... (max) pressure p0=(2E*/pi)sqrt(d/R) reaches p_y; then F = F_y + pi*p_y*R*(d-d_y).
Unloading: Hertz with enlarged radius R_p chosen so F(d_max)=F_max with contact radius a_max^2 = R*d_max
(self-consistent reconstruction, labelled DERIVED in the report; not Thornton's exact R_p expression).
Outputs contact duration, peak force, restitution, force-spectrum -3/-10/-20 dB points (re |F(0)| = J).
"""
import json, numpy as np

def simulate(m, R, Es, v0, py=np.inf, dt=None):
    tH = 2.868*(m*m/(R*Es*Es*v0))**0.2
    dt = dt or tH/4000
    dy = R*(np.pi*py/(2*Es))**2 if np.isfinite(py) else np.inf
    Fy = 4/3*Es*np.sqrt(R)*dy**1.5 if np.isfinite(py) else np.inf
    d, v, t = 0.0, v0, 0.0
    loading = True; dmax = 0; Fmax = 0; Rp = R; dp = 0.0
    Fs = []
    def force(d, loading):
        if loading:
            if d <= dy: return 4/3*Es*np.sqrt(R)*max(d,0)**1.5
            return Fy + np.pi*py*R*(d-dy)
        x = d-dp
        return 4/3*Es*np.sqrt(Rp)*x**1.5 if x > 0 else 0.0
    while True:
        # RK4 on (d, v) with the branch frozen within a step
        def acc(dd): return -force(dd, loading)/m
        k1d, k1v = v, acc(d)
        k2d, k2v = v+0.5*dt*k1v, acc(d+0.5*dt*k1d)
        k3d, k3v = v+0.5*dt*k2v, acc(d+0.5*dt*k2d)
        k4d, k4v = v+dt*k3v, acc(d+dt*k3d)
        dn = d + dt/6*(k1d+2*k2d+2*k3d+k4d); vn = v + dt/6*(k1v+2*k2v+2*k3v+k4v)
        t += dt
        if loading and vn <= 0:   # switch to unloading at max compression
            loading = False; dmax = dn; Fmax = force(dn, True)
            amax2 = R*dmax
            Rp = 4*Es*amax2**1.5/(3*Fmax); dp = dmax - amax2/Rp
        d, v = dn, vn
        F = force(d, loading)
        Fs.append(F)
        if (not loading) and (d <= dp or F <= 0): break
        if t > 50*tH: break
    Fs = np.array(Fs); J = Fs.sum()*dt
    e = abs(v)/v0
    # spectrum by direct DFT on a log grid
    tt = (np.arange(len(Fs))+0.5)*dt
    fgrid = np.geomspace(50, 60000, 600)
    Fh = np.abs(np.exp(-2j*np.pi*np.outer(fgrid, tt))@Fs)*dt/J
    def fpoint(db):
        idx = np.argmax(20*np.log10(Fh+1e-30) < db)
        return float(fgrid[idx]) if idx > 0 else None
    return dict(tau_us=float(t*1e6), tau_hertz_us=float(tH*1e6), Fmax_N=float(Fs.max()), J_over_mv=float(J/(m*v0)),
                e=float(e), f3_kHz=(fpoint(-3) or 0)/1e3, f10_kHz=(fpoint(-10) or 0)/1e3, f20_kHz=(fpoint(-20) or 0)/1e3,
                p0_hertz_GPa=float((2*Es/np.pi)*np.sqrt(((15*m*v0**2)/(16*Es*np.sqrt(R)))**0.4/R)/1e9))

cases = []
# 1) 1 cm-radius granite sphere on a massive granite slab (report 08's striker), E* = 50/(2*(1-0.25^2)) GPa
Es_g = 50e9/(2*(1-0.25**2)); m_g = 2700*4/3*np.pi*0.01**3
for v in (0.5, 2.0, 6.0):
    for py in (np.inf, 6e9, 2e9, 0.6e9):
        cases.append(('granite sphere r=1cm on granite', v, py, simulate(m_g, 0.01, Es_g, v, py)))
# 2) 10 cm concrete cube landing on a corner, R_eff = 3 mm (report 08 range 1-5 mm), on a concrete floor
Es_c = 30e9/(2*(1-0.2**2)); m_c = 2400*0.1**3
for v in (1.0, 3.0, 6.0):
    for py in (np.inf, 1e9, 0.3e9, 0.1e9):
        cases.append(('concrete 10cm cube corner R=3mm on concrete', v, py, simulate(m_c, 0.003, Es_c, v, py)))
# 3) 1 cm-radius hard steel ball on mild-steel plate; limiting pressure ~3Y with Y=250 MPa [RECALLED]
Es_s = 200e9/(2*(1-0.29**2)); m_s = 7850*4/3*np.pi*0.01**3
for v in (0.3, 1.0, 3.0):
    for py in (np.inf, 0.75e9):
        cases.append(('steel ball r=1cm on mild steel', v, py, simulate(m_s, 0.01, Es_s, v, py)))
for name, v, py, r in cases:
    r.update(case=name, v=v, py_GPa=(None if not np.isfinite(py) else py/1e9))
    print(json.dumps(r))
