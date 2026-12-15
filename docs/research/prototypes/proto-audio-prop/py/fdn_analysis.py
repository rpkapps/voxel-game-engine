import numpy as np, sys, math
fs=48000
def octave_band(x, fc):
    # zero-phase FFT band-pass with raised-cosine skirts (1/2-octave transition), for decay analysis only
    n=1<<int(np.ceil(np.log2(len(x)*2))); X=np.fft.rfft(x,n); f=np.fft.rfftfreq(n,1/fs)
    lo,hi=fc/np.sqrt(2),fc*np.sqrt(2)
    w=np.zeros_like(f)
    lf=np.log2(np.maximum(f,1e-9)); llo,lhi=np.log2(lo),np.log2(hi); tw=0.25
    w=np.clip((lf-(llo-tw))/(2*tw),0,1)*np.clip(((lhi+tw)-lf)/(2*tw),0,1)
    w=np.sin(0.5*np.pi*w)**2
    return np.fft.irfft(X*w,n)[:len(x)]
def t30(x):
    e=x**2; sch=np.cumsum(e[::-1])[::-1]; sch=10*np.log10(sch/sch[0]+1e-30)
    i5=np.argmax(sch<=-5); i35=np.argmax(sch<=-35)
    t=np.arange(i5,i35)/fs; y=sch[i5:i35]; A=np.vstack([t,np.ones_like(t)]).T
    slope=np.linalg.lstsq(A,y,rcond=None)[0][0]; return -60/slope
def ned_mixing_time(x, win_ms=20):
    # normalized echo density (Abel & Huang 2006): fraction of taps outside 1 std, / erfc(1/sqrt2)
    w=int(fs*win_ms/1000); ref=math.erfc(1/math.sqrt(2)); out=[]
    for s in range(0,len(x)-w,w//4):
        seg=x[s:s+w]; sd=np.sqrt(np.mean(seg**2)); out.append((s+w/2)/fs*1000, ) if False else None
        out.append(((s+w/2)/fs*1000, np.mean(np.abs(seg)>sd)/ref))
    for t,v in out:
        if v>=0.9: return t
    return None
for name,tg in [("hall",[2.5,2.0,1.0]),("hall_nodiff",[2.5,2.0,1.0]),("room",[0.6,0.5,0.35])]:
    x=np.fromfile(sys.argv[1]+f"/fdn_{name}.f32",dtype='<f4').astype(np.float64)
    res=[]
    for fc,tgt in [(125,tg[0]),(250,tg[0]),(500,None),(1000,tg[1]),(2000,tg[1]),(4000,tg[2]),(8000,tg[2])]:
        m=t30(octave_band(x,fc)); res.append((fc,round(m,3),tgt,None if tgt is None else round(m/tgt-1,3)))
    print(name, "T30 per octave (fc, measured, target, rel.err):", res)
    print("   NED>=0.9 at ms:", ned_mixing_time(x), " peak abs:", np.max(np.abs(x)), " DC sum:", x.sum())
