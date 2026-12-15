# Does report 09's T4 rule catch block-stepped gain (zipper)? 1 kHz sine at -6 dBFS,
# gain 0 -> -20 dB (dB-linear) over 200 ms, block 128, 48 kHz. Metrics:
#  (a) energy above 16 kHz re signal energy during the ramp (Hann-windowed FFT of ramp segment)
#  (b) count of sample-to-sample jumps above 4x local RMS slope (local window +-256)
#  (c) sidebands at 1k +- k*375 Hz, k=1..10, re carrier (same as the Rust zip experiment)
import numpy as np
fs=48000; n=fs; t=np.arange(n)/fs
x=0.5*np.sin(2*np.pi*1000*t)
t0,t1=int(0.3*fs),int(0.5*fs)
def gdb(i): return np.clip((i-t0)/(t1-t0),0,1)*-20.0
def render(mode,block=128):
    g=np.empty(n)
    for b in range(0,n,block):
        e=min(b+block,n)
        g[b:e]=10**(gdb(b)/20) if mode=="step" else 10**(gdb(np.arange(b,e))/20)
    return x*g
def hf(y):
    seg=y[t0:t1]; w=np.hanning(len(seg)); S=np.abs(np.fft.rfft(seg*w))**2; f=np.fft.rfftfreq(len(seg),1/fs)
    return 10*np.log10(S[f>=16000].sum()/S.sum())
def naive(y,k=4,half=256):
    d=np.diff(y); c=0
    for i in range(half,len(d)-half):
        pass
    # vectorised: local RMS of the first difference over +-half
    d2=d**2; cs=np.concatenate([[0],np.cumsum(d2)])
    idx=np.arange(len(d)); lo=np.clip(idx-half,0,len(d)); hi=np.clip(idx+half+1,0,len(d))
    loc=np.sqrt((cs[hi]-cs[lo])/(hi-lo))
    return int(np.sum(np.abs(d)>k*loc))
for m in ("step","exact"):
    y=render(m); print(f"{m:5s}: energy >=16 kHz re signal during ramp {hf(y):7.1f} dB | naive 4x-slope flags {naive(y)}")
