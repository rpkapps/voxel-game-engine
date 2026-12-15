"""Analytic tables for report 10 (audio QA). numpy only. Run: python3 -I tables.py"""
import numpy as np

np.set_printoptions(precision=4, suppress=True)
FS = 48000.0

print("== (a) Hertz contact: numerical integration vs closed form, force-spectrum bandwidth ==")
def hertz(m, R, Es, v, dt=2e-9):
    k = 4.0 / 3.0 * Es * np.sqrt(R)
    d, u, t = 0.0, v, 0.0
    F = []
    while True:
        f = k * d ** 1.5 if d > 0 else 0.0
        F.append(f)
        # velocity Verlet
        a = -f / m
        d_new = d + u * dt + 0.5 * a * dt * dt
        f_new = k * d_new ** 1.5 if d_new > 0 else 0.0
        u += 0.5 * (a - f_new / m) * dt
        d = d_new
        t += dt
        if d <= 0 and t > 10 * dt:
            break
    return np.array(F), t

def estar(E1, n1, E2, n2):
    return 1.0 / ((1 - n1 ** 2) / E1 + (1 - n2 ** 2) / E2)

# targets (E [Pa], nu) -- E from Wikipedia Young's modulus table [READ] where listed; nu RECALLED
targets = {
    "steel (A36) 200 GPa": (200e9, 0.29),
    "aluminium 68 GPa": (68e9, 0.33),
    "float glass 72 GPa": (72e9, 0.22),
    "granite ~50 GPa*": (50e9, 0.25),
    "concrete 30 GPa": (30e9, 0.20),
    "oak along grain ~11 GPa": (11e9, 0.35),
    "oak across grain ~1 GPa*": (1.0e9, 0.35),
    "HDPE 1 GPa": (1.0e9, 0.42),
}
m_ball = 7850 * 4 / 3 * np.pi * 0.01 ** 3
print(f"striker: steel ball R=1 cm, m={m_ball*1e3:.1f} g, v=1 m/s")
for name, (E, nu) in targets.items():
    Es = estar(200e9, 0.29, E, nu)
    F, tc = hertz(m_ball, 0.01, Es, 1.0)
    closed = 2.87 * (m_ball ** 2 / (0.01 * Es ** 2 * 1.0)) ** 0.2
    J = F.sum() * 2e-9
    # spectrum of the pulse
    n = 1 << 20
    dt = 2e-9
    spec = np.abs(np.fft.rfft(F, n)) * dt / J
    fr = np.fft.rfftfreq(n, dt)
    f3 = fr[np.argmax(spec < 10 ** (-3 / 20))]
    f10 = fr[np.argmax(spec < 10 ** (-10 / 20))]
    at20k = 20 * np.log10(spec[np.argmin(np.abs(fr - 20000))])
    print(f"  {name:<28} tc={tc*1e6:8.1f} us (closed form 2.87(m^2/(R E*^2 v))^0.2 = {closed*1e6:8.1f} us), "
          f"J/(2mv)={J/(2*m_ball):.4f}, |F(f)|/J: -3 dB at {f3/1e3:6.2f} kHz, -10 dB at {f10/1e3:6.2f} kHz, at 20 kHz {at20k:6.1f} dB")
for v in [0.1, 1.0, 10.0]:
    F, tc = hertz(m_ball, 0.01, estar(200e9, 0.29, 72e9, 0.22), v)
    print(f"  glass, v={v:5.1f} m/s: tc={tc*1e6:.1f} us")

print("\n== (b) Rayleigh presets (NeuralSound femModel.py) -> loss factor and T60 ==")
pre = {  # rho, E, nu, alpha, beta
    "Ceramic": (2700, 7.2e10, 0.19, 6, 1e-7),
    "Glass": (2600, 6.2e10, 0.20, 1, 1e-7),
    "Wood": (750, 1.1e10, 0.25, 60, 2e-6),
    "Plastic": (1070, 1.4e9, 0.35, 30, 1e-6),
    "Iron": (8000, 2.1e11, 0.28, 5, 1e-7),
    "Polycarbonate": (1190, 2.4e9, 0.37, 0.5, 4e-7),
    "Steel": (7850, 2.0e11, 0.29, 5, 3e-8),
    "Tin": (7265, 5e10, 0.325, 2, 3e-8),
}
print("  material       eta@125   eta@1k   eta@4k | T60@125  T60@1k  T60@4k (s) | c_L=sqrt(E/rho) m/s")
for k, (rho, E, nu, a, b) in pre.items():
    out = []
    for f in (125, 1000, 4000):
        w = 2 * np.pi * f
        eta = (a + b * w * w) / w
        t60 = 13.8155 / (a + b * w * w)
        out.append((eta, t60))
    print(f"  {k:<13} {out[0][0]:8.2e} {out[1][0]:8.2e} {out[2][0]:8.2e} | {out[0][1]:7.3f} {out[1][1]:7.3f} {out[2][1]:7.3f} | {np.sqrt(E/rho):6.0f}")

print("\n== (c) constant loss factor eta -> T60 = 2.2/(eta f) (s) ==")
for eta in [1e-4, 3e-4, 1e-3, 3e-3, 1e-2, 3e-2, 0.1, 0.3]:
    print(f"  eta={eta:7.0e}: " + "  ".join(f"{f}Hz {2.1987/(eta*f):9.4f}" for f in (125, 500, 1000, 4000)))
print(f"  exact constant: ln(10^3)/pi = {np.log(1e3)/np.pi:.4f}")

print("\n== (d) Ground absorption: Delany-Bazley (rigid-frame, semi-infinite, locally reacting) ==")
rho0, c0 = 1.204, 343.2
Z0 = rho0 * c0
def zc_db(f, sigma):
    X = rho0 * f / sigma
    return Z0 * (1 + 0.0571 * X ** -0.754 - 1j * 0.087 * X ** -0.732), X
def zc_miki(f, sigma):
    X = f / sigma  # Miki uses f/sigma (sigma in Pa s/m^2)
    return Z0 * (1 + 0.0699 * X ** -0.632 - 1j * 0.1071 * X ** -0.632)
def alpha_normal(Z):
    r = (Z - Z0) / (Z + Z0)
    return 1 - abs(r) ** 2
def alpha_random(Z, n=2000):
    th = (np.arange(n) + 0.5) / n * (np.pi / 2)
    r = (Z * np.cos(th) - Z0) / (Z * np.cos(th) + Z0)
    a = 1 - np.abs(r) ** 2
    return np.sum(a * np.sin(2 * th)) * (np.pi / 2) / n
bands = [125, 250, 500, 1000, 2000, 4000]
for label, sigma in [("snow / very soft (12.5 kPa s/m2)", 12.5e3), ("forest floor (31.5)", 31.5e3),
                     ("loose soil / grass (80)", 80e3), ("pasture / grass (200)", 200e3),
                     ("compacted field, gravel (500)", 500e3), ("compacted dirt road (2000)", 2000e3),
                     ("asphalt-like (20000)", 20000e3)]:
    an = []
    ar = []
    am = []
    xs = []
    for f in bands:
        Z, X = zc_db(f, sigma)
        an.append(alpha_normal(Z)); ar.append(alpha_random(Z)); am.append(alpha_random(zc_miki(f, sigma))); xs.append(X)
    print(f"  {label:<34} DB random-inc: " + " ".join(f"{v:.2f}" for v in ar) + " | Miki random: " + " ".join(f"{v:.2f}" for v in am)
          + f" | normal(DB): " + " ".join(f"{v:.2f}" for v in an) + f" | X range {min(xs):.1e}..{max(xs):.1e}")
print("  (DB validity 0.01 < X=rho f/sigma < 1)")

print("\n== (e) Water surface (plane wave, normal incidence) ==")
Zw = 998.0 * 1482.0
print(f"  Z_water={Zw:.3e} rayl, Z_air={Z0:.1f} rayl, alpha = 4 Z1 Z2/(Z1+Z2)^2 = {4*Z0*Zw/(Z0+Zw)**2:.2e}")

print("\n== (f) Room checks: Sabine, Eyring, air absorption, critical distance ==")
def iso9613_alpha_db_per_m(f, T=293.15, hr=50.0, pa=101.325):
    pr, T0, T01 = 101.325, 293.15, 273.16
    C = -6.8346 * (T01 / T) ** 1.261 + 4.6151
    h = hr * 10 ** C * (pr / pa)
    frO = (pa / pr) * (24 + 4.04e4 * h * (0.02 + h) / (0.391 + h))
    frN = (pa / pr) * (T / T0) ** -0.5 * (9 + 280 * h * np.exp(-4.170 * ((T / T0) ** (-1 / 3) - 1)))
    a = 8.686 * f * f * (1.84e-11 * (pr / pa) * (T / T0) ** 0.5 + (T / T0) ** -2.5 * (
        0.01275 * np.exp(-2239.1 / T) / (frO + f * f / frO) + 0.1068 * np.exp(-3352.0 / T) / (frN + f * f / frN)))
    return a
print("  ISO 9613-1 (formula RECALLED) 20 C 50 % RH, dB/km at exact octave mid-bands 10^(0.3k):")
pra = {125: 0.1, 250: 0.3, 500: 0.6, 1000: 1.0, 2000: 1.9, 4000: 5.8, 8000: 20.3}  # pyroomacoustics 20C_30-50% x1e-3
pra2 = {125: 0.1, 250: 0.3, 500: 0.6, 1000: 1.0, 2000: 1.7, 4000: 4.1, 8000: 13.5}  # 20C_50-70%
for fn in [125, 250, 500, 1000, 2000, 4000, 8000]:
    fe = 1000 * 10 ** (round(10 * np.log10(fn / 1000) / 3) * 0.3)
    adb = iso9613_alpha_db_per_m(fe) * 1000
    m_energy = adb / 1000 / (10 * np.log10(np.e))
    print(f"    {fn:5d} Hz (exact {fe:7.1f}): {adb:7.2f} dB/km -> energy m = {m_energy*1e3:6.3f} e-3 /m | pyroomacoustics 20C 30-50%: {pra[fn]:5.1f}e-3, 50-70%: {pra2[fn]:5.1f}e-3")
def room(L, W, H, alpha, f=1000.0):
    V = L * W * H
    S = 2 * (L * W + L * H + W * H)
    m = iso9613_alpha_db_per_m(f) / (10 * np.log10(np.e))
    sab = 0.161 * V / (S * alpha)
    eyr = 0.161 * V / (-S * np.log(1 - alpha))
    eyr_air = 0.161 * V / (-S * np.log(1 - alpha) + 4 * m * V)
    A = S * alpha
    rc = np.sqrt(A / (16 * np.pi))
    return V, S, sab, eyr, eyr_air, rc
for dims, al in [((10, 8, 4), 0.02), ((10, 8, 4), 0.1), ((10, 8, 4), 0.3), ((40, 30, 15), 0.03), ((3, 3, 2.5), 0.05)]:
    V, S, sab, eyr, eyra, rc = room(*dims, al)
    print(f"  room {dims} m, alpha={al}: V={V:.0f} S={S:.0f}: Sabine {sab:.2f} s, Eyring {eyr:.2f} s, Eyring+air(1k) {eyra:.2f} s, "
          f"r_c=sqrt(A/16pi)={rc:.2f} m (0.057 sqrt(V/T_sab)={0.0566*np.sqrt(V/sab):.2f} m)")

print("\n== (g) cross-check of the Rust true-peak tests with numpy FFT interpolation (x64) ==")
def tp_fft(x, up=64):
    n = len(x)
    X = np.fft.rfft(x)
    Y = np.zeros(n * up // 2 + 1, complex)
    Y[: len(X)] = X
    y = np.fft.irfft(Y, n * up) * up
    return np.max(np.abs(y[up * 64: -up * 64]))
t = np.arange(4800)
x = np.sin(2 * np.pi * 12000 * t / FS + np.pi / 4)
print(f"  fs/4 sine 45deg: sample peak {20*np.log10(np.max(np.abs(x))):.3f} dB, FFT-x64 true peak {20*np.log10(tp_fft(x)):.4f} dB")
worst = 0
for k in range(64):
    t0 = 600 + k / 64
    u = (np.arange(1200) - t0) / FS * 2 * 20000
    s = np.sinc(u)
    wv = (np.arange(1200) - t0) / 560
    w = np.where(np.abs(wv) < 1, 0.5 + 0.5 * np.cos(np.pi * wv), 0)
    xp = s * w
    worst = min(worst, 20 * np.log10(np.max(np.abs(xp))))
print(f"  B=20 kHz band-limited pulse, 64 offsets: worst sample-peak under-read {worst:.3f} dB (Rust: -2.640 dB)")
