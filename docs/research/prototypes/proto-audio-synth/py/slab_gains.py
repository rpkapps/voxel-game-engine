# Export modal gains (normal z) at every top-surface node of the granite slab, for many-impact scenes.
import numpy as np
import voxfem as vf
from pipeline import dmat_iso, assemble
E, nu, rho, h = 50e9, 0.25, 2700.0, 0.03
vox = np.ones((20, 20, 2), bool)
K, M, nid, elems = assemble(vox, dmat_iso(E, nu), rho, h)
w2, Phi, its = vf.modes_shift_invert(K, M, 206)
w2 = w2[6:]; Phi = Phi[:, 6:]
f = np.sqrt(w2)/(2*np.pi); keep = f < 20000; Phi = Phi[:, keep]
ref = np.loadtxt('../out/granite_slab.modes')
assert np.allclose(ref[:, 0], f[keep], rtol=1e-6), "mode set mismatch"
rows = []
for i in range(1, 20):          # interior top nodes only (avoid exact edges)
    for j in range(1, 20):
        g = Phi[3*nid[i, j, 2] + 2, :]*(-1.0)
        rows.append(g)
np.savetxt('../out/granite_slab.topgains', np.array(rows), fmt='%.6e')
print("exported", len(rows), "nodes x", Phi.shape[1], "modes")
