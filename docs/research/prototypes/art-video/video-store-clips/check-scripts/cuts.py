# Independent cut/loop/hold check on the luma plane (Y), not RGB.
import sys
sys.path.insert(0,"/tmp/claude-0/s/285910156668/scratchpad/features/extras/check/scripts")
import ck, numpy as np
for c in range(1,6):
    Y=ck.luma(c).astype(np.int16)
    n=len(Y)
    d=np.array([np.abs(Y[i+1]-Y[i]).mean() for i in range(n-1)])
    frac=np.array([(np.abs(Y[i+1]-Y[i])>24).mean() for i in range(n-1)])
    mx=np.array([np.abs(Y[i+1]-Y[i]).max() for i in range(n-1)])
    med=np.median(d)
    k=int(np.argmax(d))
    holds=[i for i in range(n-1) if mx[i]<=2]
    # loop: last frame vs every frame in the first 25%, and first vs last 25%
    q=max(5,n//4)
    lastvs=[np.abs(Y[-1]-Y[j]).mean() for j in range(q)]
    firstvs=[np.abs(Y[0]-Y[j]).mean() for j in range(n-q,n)]
    print(f"clip {c}: n={n} medianMAD={med:.2f} maxMAD={d.max():.2f} at f{k}->f{k+1} ratio={d.max()/med:.1f}; "
          f"max frac(|dY|>24)={frac.max():.3f} at f{int(np.argmax(frac))}; holds(maxdiff<=2)={holds}; "
          f"min last-vs-first{q}={min(lastvs):.2f} (f{int(np.argmin(lastvs))}); min first-vs-last{q}={min(firstvs):.2f}")
    np.savetxt(f"{ck.BASE}/data/cuts_c{c}.txt",np.c_[np.arange(n-1),d,frac,mx],fmt="%d %.3f %.4f %d",header="i MAD(Y[i+1]-Y[i]) frac>24 maxdiff")
