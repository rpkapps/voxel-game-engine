import numpy as np
fs=48000
# cubic (3rd-order) Lagrange fractional delay, magnitude at d = 0.5 (worst case), taps at -1,0,1,2
def lag(d):
    return np.array([-d*(d-1)*(d-2)/6,(d+1)*(d-1)*(d-2)/2,-(d+1)*d*(d-2)/2,(d+1)*d*(d-1)/6])
for f in [1000,5000,10000,15000,20000]:
    w=2*np.pi*f/fs; c=lag(0.5); H=sum(c[k]*np.exp(-1j*w*(k-1)) for k in range(4))
    print(f"cubic Lagrange d=0.5 |H| at {f} Hz: {20*np.log10(abs(H)):.2f} dB")
# composite transmission: wall with open area fraction p
for tl_wall in [40,60]:
    for p in [1e-4,1e-3,1e-2,0.05]:
        tau=p+(1-p)*10**(-tl_wall/10); print(f"wall TL {tl_wall} dB with open fraction {p}: composite TL {-10*np.log10(tau):.1f} dB")
# Doppler pitch ratios
c=343.
for v in [5,20,50,100]:
    print(f"v={v} m/s approaching: ratio {c/(c-v):.3f}, receding {c/(c+v):.3f}; 20 kHz -> {20000*c/(c-v):.0f} Hz")
# latency
for b in [64,128,256,512,1024]: print(f"block {b}: {b/fs*1000:.2f} ms")
# HRIR memory
for taps,dirs in [(256,1250),(128,1250),(256,2702),(64,8802)]:
    print(f"HRIR set {dirs} dirs x {taps} taps x2 ears f32 = {dirs*taps*2*4/1e6:.2f} MB")
# speed of sound vs temperature
for T in [-10,0,20,35]: print(f"c({T}C)={331.3*np.sqrt(1+T/273.15):.1f} m/s")
# ray budget: segments per second for 1024 rays x 4 bounces at 10 Hz
print("segments/s needed for 1024x4 @10Hz:", 1024*4*10, " us at 0.294us/seg:", 1024*4*0.294, "per update")
# string pulling, dijkstra budgets at 10 Hz
print("dijkstra 5.04 ms @10Hz = core fraction", 5.04e-3*10)
# FDN core fraction
print("FDN geq 235 ns/sample @48k = ", 235e-9*48000, "core fraction")
# voices per tier
for name,ns in [("FIR64+xfade",36.2),("FIR128+xfade",54.7),("ambi3",20.7),("front",13.1)]:
    print(name, "per voice core fraction", ns*1e-9*48000, " voices in 25% of a core:", 0.25/(ns*1e-9*48000))
# 3D low-frequency wave sim around listener
for f,s,L,H in [(275,3.5,32,16),(275,3.5,24,12),(500,3.5,24,12)]:
    dx=c/f/s; cells=(L/dx)**2*(H/dx); sps=c*np.sqrt(3)/dx; Tsim=0.25+np.sqrt(2*L*L+H*H)/2/c; ups=cells*sps*Tsim
    print(f"3D LF wave sim f={f} dx={dx:.3f} {L}x{L}x{H}m cells={cells:.3g} steps/s={sps:.0f} Tsim={Tsim:.3f}s updates/tick={ups:.3g} -> at 10Hz {ups*10:.3g}/s")
# Planeverb 2D cost
dx=c/275/3.5; cells=(25/dx)**2; Tsim=0.25+25/(np.sqrt(2)*c); steps=Tsim*1443.75
print(f"Planeverb 2D updates per tick: {cells*steps:.3g}")
