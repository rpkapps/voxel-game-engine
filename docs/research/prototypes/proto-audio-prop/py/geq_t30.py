import numpy as np, sys
sys.path.insert(0, '/tmp/claude-0/s/285910156668/scratchpad/proto-audio-prop/py')
exec(open('/tmp/claude-0/s/285910156668/scratchpad/proto-audio-prop/py/fdn_analysis.py').read().split("for name,tg in")[0])
FC=[62.5,125,250,500,1000,2000,4000,8000]
T={"geq_hall":[2.5,2.5,2.5,2.5,2.25,2.0,2.0,1.0,1.0,1.0],"geq_room":[0.6,0.6,0.6,0.6,0.55,0.5,0.5,0.35,0.35,0.35],"geq_stonehall":[3.2,3.4,3.6,3.5,3.3,3.0,2.6,1.9,1.1,0.5]}
for name,t in T.items():
    x=np.fromfile(sys.argv[1]+f"/fdn_{name}.f32",dtype='<f4').astype(np.float64)
    errs=[]
    for i,fc in enumerate(FC):
        m=t30(octave_band(x,fc)); errs.append(round(m/t[i+1]-1,3))
    print(sys.argv[2], name, "octave T30 rel err 63..8k:", errs, "max|err|", max(abs(e) for e in errs), "NED0.9 ms", ned_mixing_time(x))
