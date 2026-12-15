import numpy as np, time
from voxfem import *
# Validation: free-free square beam, L/b = 10, steel-like (E=200e9, rho=7850, nu=0.3)
E, nu, rho = 200e9, 0.3, 7850.0
L = 0.2; b = 0.02
beta1 = 4.730040745
I = b**4/12; A = b*b
f_eb = beta1**2/(2*np.pi*L**2)*np.sqrt(E*I/(rho*A))
f_long = (1/(2*L))*np.sqrt(E/rho)
print(f"Euler-Bernoulli f1(bending) = {f_eb:.1f} Hz ; rod f1(longitudinal) = {f_long:.1f} Hz")
for nb in (1, 2, 3, 4):
    nl = 10*nb; h = b/nb
    vox = np.ones((nl, nb, nb), bool)
    for form in ('full', 'im'):
        for lumped in (False,):
            K, M, *_ = assemble(vox, E, nu, rho, h, form, lumped)
            t = time.time(); w, Phi = modes_dense(K, M); dt = time.time()-t
            f = freqs_hz(w)
            fl = f[6:]   # drop 6 rigid modes
            # first bending is degenerate pair (square section) -> fl[0], fl[1]
            # find longitudinal: mode with dominant x-displacement & uniform section; approximate: nearest to f_long
            il = np.argmin(np.abs(fl - f_long))
            print(f"nb={nb} h={h*100:.2f}cm dofs={K.shape[0]:5d} form={form:4s}: rigid max={f[5]:.2e} Hz, f_bend1={fl[0]:8.1f} ({100*(fl[0]/f_eb-1):+6.1f}% vs EB)  f_long~{fl[il]:8.1f} ({100*(fl[il]/f_long-1):+5.1f}%)  eig {dt:.2f}s")
