import numpy as np
fs=48000.
FC=np.array([31.25,62.5,125,250,500,1000,2000,4000,8000,16000.])
def peaking(fc,q,db):
    a=10**(db/40); w=2*np.pi*fc/fs; al=np.sin(w)/(2*q); a0=1+al/a
    return np.array([(1+al*a)/a0,-2*np.cos(w)/a0,(1-al*a)/a0,-2*np.cos(w)/a0,(1-al/a)/a0])
def magdb(b,f):
    z=np.exp(-1j*2*np.pi*f/fs); return 20*np.log10(np.abs((b[0]+b[1]*z+b[2]*z*z)/(1+b[3]*z+b[4]*z*z)))
def design(t,q,mid=True):
    freqs=[]
    for k in range(10):
        freqs.append(FC[k])
        if mid and k<9: freqs.append(np.sqrt(FC[k]*FC[k+1]))
    freqs=np.array(freqs); tg=np.interp(np.log2(freqs),np.log2(FC),t)
    B=np.array([magdb(peaking(FC[k],q,-1.0),freqs)/-1.0 for k in range(10)]).T
    g=np.linalg.lstsq(B,tg,rcond=None)[0]
    return g
t60=np.array([3.2,3.4,3.6,3.5,3.3,3.0,2.6,1.9,1.1,0.5]); m=2341
t=-60*m/(t60*fs)
for q in [0.7,1.0,1.41,2.0]:
  for mid in [True,False]:
    g=design(t,q,mid); resp=sum(magdb(peaking(FC[k],q,g[k]),FC) for k in range(10))
    err=(resp-t)/t
    print(f"q={q} mid={mid} rel err per band:",np.round(err,3))
