import numpy as np, json
np.set_printoptions(precision=3, suppress=True)
# ---------- ISO 9613-1 (formula as recalled; cross-checked against ISO 9613-2 Table 2 values recalled separately)
def iso9613_alpha_db_per_m(f, T_c=20.0, hr=70.0, pa=101.325):
    T = T_c + 273.15; T0 = 293.15; T01 = 273.16; pr = 101.325
    C = -6.8346*(T01/T)**1.261 + 4.6151
    h = hr * (10**C) / (pa/pr)
    frO = (pa/pr)*(24 + 4.04e4*h*(0.02+h)/(0.391+h))
    frN = (pa/pr)*(T/T0)**(-0.5)*(9 + 280*h*np.exp(-4.170*((T/T0)**(-1/3) - 1)))
    return 8.686*f**2*(1.84e-11*(pr/pa)*(T/T0)**0.5 + (T/T0)**(-2.5)*(
        0.01275*np.exp(-2239.1/T)/(frO + f**2/frO) + 0.1068*np.exp(-3352.0/T)/(frN + f**2/frN)))
oct_nom = np.array([63,125,250,500,1000,2000,4000,8000.])
oct_exact = 1000*10**(0.3*np.arange(-4,4))   # base-10 exact midband
print("octave exact", oct_exact)
for (T,H,ref) in [(10,70,[0.1,0.4,1.0,1.9,3.7,9.7,32.8,117]),(20,70,[0.1,0.3,1.1,2.8,5.0,9.0,22.9,76.6]),(15,80,None),(20,50,None),(30,70,[0.1,0.3,1.0,3.1,7.4,12.7,23.1,59.3]),(15,20,[0.3,0.6,1.2,2.7,8.2,28.2,88.8,202])]:
    a = iso9613_alpha_db_per_m(oct_exact,T,H)*1000
    print(f"T={T}C RH={H}%  dB/km:", a, ("ref(ISO9613-2 T2, recalled):"+str(ref)) if ref else "")
# Steam Audio default coefficients (READ from source): amplitude gain = exp(-c*d)
sa = np.array([0.0002,0.0017,0.0182]); print("SteamAudio default -> dB/km:", 8.686*sa*1000, " band centres (geo):", [np.sqrt(20*800),np.sqrt(800*8000),np.sqrt(8000*22000)])
print("ISO 20C/50% at those centres dB/km:", iso9613_alpha_db_per_m(np.array([126.5,2530.,13266.]),20,50)*1000)
# distance at which HF attenuation reaches 6 dB at 8 kHz, 20C 50%
a8 = iso9613_alpha_db_per_m(8000.,20,50); a4=iso9613_alpha_db_per_m(4000.,20,50); a1=iso9613_alpha_db_per_m(1000.,20,50)
print(f"20C50%: 1k {a1*1000:.2f} 4k {a4*1000:.1f} 8k {a8*1000:.1f} dB/km; dist for 6dB @8k: {6/a8:.0f} m; @4k {6/a4:.0f} m; @1k {6/a1:.0f} m")
# ---------- Room acoustics: Sabine vs Eyring for a 10x8x4 room
def room(Lx,Ly,Lz,alpha, m=0.0):
    V=Lx*Ly*Lz; S=2*(Lx*Ly+Lx*Lz+Ly*Lz)
    sab = 0.161*V/(S*alpha + 4*m*V); eyr = 0.161*V/(-S*np.log(1-alpha)+4*m*V)
    return V,S,sab,eyr, 4*V/S
for a in [0.02,0.05,0.1,0.3,0.6]:
    V,S,sab,eyr,mfp = room(10,8,4,a); print(f"room 10x8x4 alpha={a}: Sabine {sab:.3f}s Eyring {eyr:.3f}s  mfp={mfp:.3f} m  Eyr via mfp formula {13.8*mfp/(343*(-np.log(1-a))):.3f}")
# 55.26/c check
print("24 ln10 / 343 =", 24*np.log(10)/343, " 24ln10/4 =", 24*np.log(10)/4)
# ---------- Wave-solver cost derivations
c=343.
for (name,ppw,cfl_dim) in [("FDTD SLF 3D (~10 ppw for low dispersion)",10,3),("FDTD SLF 3D (5 ppw, per Raghuvanshi 2014 remark)",5,3),("ARD (2.67 ppw)",8/3,3)]:
    for fmax in [500,1000,4000,20000]:
        dx=c/(fmax*ppw); dt=dx/(c*np.sqrt(cfl_dim)); V=20*20*10
        cells=V/dx**3; ups=cells/dt
        print(f"{name} fmax={fmax}: dx={dx*100:.1f}cm cells(20x20x10m)={cells:.3g} steps/s={1/dt:.0f} cell-updates/s(real-time)={ups:.3g}")
# Planeverb check: nu=275Hz s=3.5 C=1/1.5
dx=c/275/3.5; print("Planeverb dx", dx, "1/dt", c/(dx/1.5), "cells 25x25", (25/dx)**2)
# PWC2014 per-probe bake cost
print("PWC2014 Citadel machine-hours/probe:", 12*140/1622)
# ---------- mass law transmission loss (field-incidence approx TL = 20log10(f*m) - 47 dB)
def tl_mass(f, m): return 20*np.log10(f*m) - 47
for mat,rho,th in [("wood 2cm",500,0.02),("glass 6mm",2500,0.006),("brick/stone 20cm",2000,0.2),("concrete 10cm",2300,0.1),("steel 5mm",7850,0.005)]:
    m=rho*th; print(f"mass law {mat} m={m:.0f}kg/m2 TL dB at octaves:", tl_mass(oct_nom,m))
# ---------- Maekawa thin-screen approx: Att = 10 log10(3 + 20 N), N = 2 delta / lambda
for delta in [0.05,0.2,1.0]:
    N=2*delta/(c/oct_nom); att=10*np.log10(3+20*N)
    print(f"Maekawa delta={delta} m: dB:", att)
# ---------- 26-neighbour chamfer distance max relative error vs Euclidean (grid paths)
import itertools
worst=0;wd=None
for x in range(0,40):
    for y in range(0,x+1):
        for z in range(0,y+1):
            if x==0: continue
            # optimal 26-neigh path length: use sorted x>=y>=z: z diag3, (y-z) diag2, (x-y) axis
            L=z*np.sqrt(3)+(y-z)*np.sqrt(2)+(x-y)
            e=L/np.sqrt(x*x+y*y+z*z)-1
            if e>worst: worst=e;wd=(x,y,z)
print("26-neighbour max rel path-length error", worst, wd)
worst=0
for x in range(1,200):
    for y in range(0,x+1):
        L=y*np.sqrt(2)+(x-y); e=L/np.hypot(x,y)-1; worst=max(worst,e)
print("8-neighbour 2D max error", worst)
