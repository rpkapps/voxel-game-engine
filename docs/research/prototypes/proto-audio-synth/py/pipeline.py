"""Voxel object -> modal model export (prototype).
Per object: modes (IM hex FEM), strike-point gains, per-mode radiation (far-field free-space surface-source
sum, clamped to radiation efficiency <= 1), damping = material loss factor + radiation damping.
Writes <name>.modes (text) and <name>.json (metadata)."""
import numpy as np, json, time, sys
import voxfem as vf

RHO_AIR, C_AIR = 1.204, 343.0

def dmat_iso(E, nu):
    return vf.dmat(E, nu)

def dmat_ortho(EL, ET, ER, GLT, GLR, GTR, nuLT, nuLR, nuTR):
    # axes: x=L, y=T, z=R ; Voigt order xx,yy,zz,yz(TR),xz(LR),xy(LT)
    S = np.zeros((6, 6))
    S[0,0], S[1,1], S[2,2] = 1/EL, 1/ET, 1/ER
    S[0,1] = S[1,0] = -nuLT/EL
    S[0,2] = S[2,0] = -nuLR/EL
    S[1,2] = S[2,1] = -nuTR/ET
    S[3,3], S[4,4], S[5,5] = 1/GTR, 1/GLR, 1/GLT
    return np.linalg.inv(S)

def elem_mats(D, rho, h):
    # same as voxfem.element_matrices but with arbitrary D (incompatible modes)
    import itertools
    s = 2.0/h; detJ = (h/2)**3
    Kuu = np.zeros((24,24)); Kua = np.zeros((24,9)); Kaa = np.zeros((9,9)); Me = np.zeros((8,8))
    for p in itertools.product(vf.GP, vf.GP, vf.GP):
        p = np.array(p)
        N = 0.125*np.prod(1 + vf.NODES*p, axis=1)
        dN = np.zeros((8,3))
        for d in range(3):
            o = [e for e in range(3) if e != d]
            dN[:,d] = 0.125*vf.NODES[:,d]*(1+vf.NODES[:,o[0]]*p[o[0]])*(1+vf.NODES[:,o[1]]*p[o[1]])
        Bu = vf.bmat_from_grads(dN*s)
        Ga = np.zeros((3,3))
        for d in range(3): Ga[d,d] = -2*p[d]*s
        Ba = vf.bmat_from_grads(Ga)
        Kuu += Bu.T@D@Bu*detJ; Kua += Bu.T@D@Ba*detJ; Kaa += Ba.T@D@Ba*detJ
        Me += np.outer(N, N)*rho*detJ
    return Kuu - Kua@np.linalg.solve(Kaa, Kua.T), np.kron(Me, np.eye(3))

def assemble(vox, D, rho, h):
    nx, ny, nz = vox.shape
    used = np.zeros((nx+1, ny+1, nz+1), bool)
    elems = np.argwhere(vox)
    for off in vf.NODE_OFF:
        used[elems[:,0]+off[0], elems[:,1]+off[1], elems[:,2]+off[2]] = True
    nid = -np.ones(used.shape, int); nid[used] = np.arange(used.sum())
    ndof = 3*used.sum()
    Ke, Me = elem_mats(D, rho, h)
    K = np.zeros((ndof, ndof)); M = np.zeros((ndof, ndof))
    conn = np.stack([nid[elems[:,0]+o[0], elems[:,1]+o[1], elems[:,2]+o[2]] for o in vf.NODE_OFF], axis=1)
    dofs = (3*conn[:,:,None] + np.arange(3)[None,None,:]).reshape(len(elems), 24)
    for d in dofs:
        K[np.ix_(d,d)] += Ke; M[np.ix_(d,d)] += Me
    return K, M, nid, elems

def surface_faces(vox, nid, h):
    """returns list of (node ids[4], normal[3], center[3]) for exposed faces"""
    nx, ny, nz = vox.shape
    pad = np.zeros((nx+2, ny+2, nz+2), bool); pad[1:-1,1:-1,1:-1] = vox
    faces = []
    for (i, j, k) in np.argwhere(vox):
        for ax in range(3):
            for sgn in (-1, 1):
                nb = [i+1, j+1, k+1]; nb[ax] += sgn
                if pad[tuple(nb)]: continue
                n = np.zeros(3); n[ax] = sgn
                c = (np.array([i, j, k]) + 0.5)*h; c[ax] += sgn*0.5*h
                # 4 nodes of the face
                lo = [i, j, k]; lo[ax] += 1 if sgn > 0 else 0
                o = [a for a in range(3) if a != ax]
                ids = []
                for a in (0, 1):
                    for b in (0, 1):
                        q = list(lo); q[o[0]] += a; q[o[1]] += b
                        ids.append(nid[tuple(q)])
                faces.append((ids, n, c))
    return faces

def fib_sphere(n=128):
    i = np.arange(n) + 0.5
    phi = np.arccos(1 - 2*i/n); th = np.pi*(1 + 5**0.5)*i
    return np.stack([np.cos(th)*np.sin(phi), np.sin(th)*np.sin(phi), np.cos(phi)], 1)

LISTENER_DIR = np.array([0.35, 0.5, 0.79])/np.linalg.norm([0.35, 0.5, 0.79])

def radiation(Phi, w2, faces, h, centroid, use_phi=True):
    """Per mode: radiated power W (unit modal amplitude), efficiency sigma, complex pressure toward LISTENER_DIR.
    Kirchhoff far field with the incompressible exterior surface potential phi (Laplace BEM):
      p(xhat) = rho w^2/(4 pi r) sum_f A [u_n + i k (xhat.n) phi] e^{-i k xhat.y}
    (use_phi=False reproduces the naive surface-monopole sum). Clamped to sigma <= 1 against
    W_cap = 0.5 rho c w^2 sum A u_n^2 (high-ka limit)."""
    from laplace_bem import surface_potential
    A = h*h
    ids = np.array([f[0] for f in faces]); nrm = np.array([f[1] for f in faces]); ctr = np.array([f[2] for f in faces]) - centroid
    UN = np.stack([np.einsum('fij,fj->f', Phi[:, k].reshape(-1, 3)[ids], nrm)/4.0 for k in range(len(w2))], 1)
    PHI = surface_potential(ctr, nrm, h, UN) if use_phi else np.zeros_like(UN)
    dirs = fib_sphere(128)
    W = np.zeros(len(w2)); sig = np.zeros(len(w2)); pdir = np.zeros(len(w2), complex)
    for k in range(len(w2)):
        om = np.sqrt(max(w2[k], 0)); kk = om/C_AIR
        un = UN[:, k]; ph = PHI[:, k]
        src = A*(un[None, :] + 1j*kk*(dirs@nrm.T)*ph[None, :])        # (ndir, nface)
        S = np.sum(src*np.exp(-1j*kk*(dirs@ctr.T)), axis=1)
        p2 = (RHO_AIR*om*om/(4*np.pi))**2*np.abs(S)**2
        Wd = np.mean(p2)*4*np.pi/(2*RHO_AIR*C_AIR)
        Wcap = 0.5*RHO_AIR*C_AIR*om*om*np.sum(A*un*un)
        s = Wd/Wcap if Wcap > 0 else 0.0
        cap = 1.0
        if s > 1.0: cap = np.sqrt(1.0/s); s = 1.0
        W[k] = s*Wcap; sig[k] = s
        Sd = np.sum(A*(un + 1j*kk*(LISTENER_DIR@nrm.T)*ph)*np.exp(-1j*kk*(ctr@LISTENER_DIR)))
        pdir[k] = RHO_AIR*om*om/(4*np.pi)*Sd*cap
    return W, sig, pdir

def build(name, vox, h, rho, D, eta_fn, nmodes, strikes, fmax=20000.0, solver='dense'):
    t0 = time.time()
    K, M, nid, elems = assemble(vox, D, rho, h)
    ndof = K.shape[0]
    t1 = time.time()
    if solver == 'dense':
        w2, Phi = vf.modes_dense(K, M, nmodes+6); its = 0
    else:
        w2, Phi, its = vf.modes_shift_invert(K, M, nmodes+6)
    t2 = time.time()
    w2 = w2[6:]; Phi = Phi[:, 6:]
    keep = np.sqrt(np.maximum(w2, 0))/(2*np.pi) < fmax
    w2, Phi = w2[keep], Phi[:, keep]
    f = np.sqrt(w2)/(2*np.pi)
    nodes = np.argwhere(nid >= 0)
    centroid = (np.argwhere(vox).mean(0) + 0.5)*h
    faces = surface_faces(vox, nid, h)
    W, sig, pdir = radiation(Phi, w2, faces, h, centroid)
    W0, sig0, _ = radiation(Phi, w2, faces, h, centroid, use_phi=False)
    ratio_db = 10*np.log10(np.maximum(W, 1e-300)/np.maximum(W0, 1e-300))
    # damping: amplitude decay rate d = pi f eta(f) + W/(omega^2)   (energy E = 0.5 omega^2 for q=1)
    d_mat = np.pi*f*np.array([eta_fn(x) for x in f])
    d_rad = W/w2
    d = d_mat + d_rad
    # pressure amplitude at 1 m (omni-average) per unit q: |p| = sqrt(2 rho c W / (4 pi))
    P1m = np.sqrt(2*RHO_AIR*C_AIR*W/(4*np.pi))
    gains = []
    for (node_ijk, nvec) in strikes:
        g = Phi[3*nid[tuple(node_ijk)]:3*nid[tuple(node_ijk)]+3, :].T@np.array(nvec, float)
        gains.append(g)
    gains = np.array(gains)
    mass = rho*vox.sum()*h**3
    with open(name + '.modes', 'w') as fo:
        fo.write(f"# f_hz decay_per_s P1m_rms_per_q Pdir_re Pdir_im " + " ".join(f"gain{i}" for i in range(len(strikes))) + "\n")
        for k in range(len(f)):
            fo.write(f"{f[k]:.6f} {d[k]:.6e} {P1m[k]:.6e} {pdir[k].real:.6e} {pdir[k].imag:.6e} " + " ".join(f"{gains[i,k]:.6e}" for i in range(len(strikes))) + "\n")
    meta = dict(name=name, h=h, dims_vox=list(vox.shape), nvox=int(vox.sum()), ndof=int(ndof), mass_kg=mass,
                n_modes=int(len(f)), f_min=float(f[0]), f_max=float(f[-1]), assemble_s=t1-t0, eig_s=t2-t1, solver=solver, iters=its,
                sigma_median=float(np.median(sig)), sigma_first=float(sig[0]),
                naive_vs_bem_dB_first_modes=[round(float(x), 1) for x in ratio_db[:6]],
                naive_vs_bem_dB_median=float(np.median(ratio_db)), drad_over_dmat_max=float(np.max(d_rad/d_mat)),
                t60_at_fmin=float(6.908/d[0]), t60_median=float(np.median(6.908/d)))
    json.dump(meta, open(name + '.json', 'w'), indent=1)
    print(json.dumps(meta))
    return f, d, P1m, gains, sig

if __name__ == '__main__':
    which = sys.argv[1:] or ['block', 'slab', 'plank', 'bar', 'pane']
    const = lambda v: (lambda f: v)
    if 'block' in which:   # granite block 24x12x12 cm at h=2 cm; struck on top face corner-ish and centre
        E, nu, rho = 50e9, 0.25, 2700.0
        vox = np.ones((12, 6, 6), bool)
        build('granite_block', vox, 0.02, rho, dmat_iso(E, nu), const(0.005), 150,
              strikes=[((4, 2, 6), (0, 0, -1)), ((12, 6, 6), (0, 0, -1)), ((7, 3, 6), (0, 0, -1))])
    if 'slab' in which:    # granite floor slab 60x60x6 cm at h=3 cm
        E, nu, rho = 50e9, 0.25, 2700.0
        vox = np.ones((20, 20, 2), bool)
        build('granite_slab', vox, 0.03, rho, dmat_iso(E, nu), const(0.005), 200,
              strikes=[((7, 9, 2), (0, 0, -1)), ((13, 5, 2), (0, 0, -1)), ((10, 14, 2), (0, 0, -1)), ((4, 15, 2), (0, 0, -1))], solver='si')
    if 'plank' in which:   # red-oak plank 80x10x2 cm at h=2 cm (1 voxel thick), orthotropic: x=L, y=T, z=R
        EL = 11e9
        D = dmat_ortho(EL, 0.082*EL, 0.154*EL, 0.081*EL, 0.089*EL, 0.02*EL, 0.448, 0.350, 0.560*0.082/0.154)
        vox = np.ones((40, 5, 1), bool)
        build('oak_plank', vox, 0.02, 750.0, D, const(0.010), 120,
              strikes=[((10, 2, 1), (0, 0, -1)), ((25, 3, 1), (0, 0, -1)), ((39, 5, 1), (0, 0, -1))])
    if 'bar' in which:     # steel bar 40x2x2 cm at h=1 cm
        vox = np.ones((40, 2, 2), bool)
        build('steel_bar', vox, 0.01, 7850.0, dmat_iso(200e9, 0.29), const(3e-4), 100,
              strikes=[((9, 1, 2), (0, 0, -1)), ((20, 1, 2), (0, 0, -1)), ((0, 1, 2), (0, 0, -1))])
    if 'pane' in which:    # soda-lime glass pane 30x20x1 cm at h=1 cm
        vox = np.ones((30, 20, 1), bool)
        build('glass_pane', vox, 0.01, 2520.0, dmat_iso(72e9, 0.22), const(1.5e-3), 160,
              strikes=[((11, 7, 1), (0, 0, -1)), ((20, 14, 1), (0, 0, -1)), ((15, 10, 1), (0, 0, -1))], solver='si')
