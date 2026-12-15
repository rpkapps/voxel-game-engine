import numpy as np, json
from voxfem import *
# Dimensionless first elastic frequency of a free cube: Omega = f1 * L / c_s, c_s = sqrt(G/rho)
res = {}
for nu in (0.19, 0.22, 0.25, 0.29):
    E, rho, L = 1.0e9, 1000.0, 1.0
    G = E/(2*(1+nu)); cs = np.sqrt(G/rho)
    out = []
    for n in (4, 6, 8):
        vox = np.ones((n,n,n), bool)
        K, M, *_ = assemble(vox, E, nu, rho, L/n, 'im')
        w, _ = modes_dense(K, M, 12)
        f = freqs_hz(w)
        out.append(f[6]*L/cs)
    res[nu] = out
    print(f"nu={nu}: f1*L/c_s for n=4,6,8 voxels/side: " + ", ".join(f"{x:.4f}" for x in out))
json.dump({str(k): v for k, v in res.items()}, open('cube_omega.json', 'w'))
