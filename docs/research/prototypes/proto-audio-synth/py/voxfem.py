"""Voxel hexahedral FEM modal analysis (prototype, numpy only).
Elements: 8-node trilinear hex on a regular voxel grid (all elements identical cubes of side h).
Two element formulations:
  'full' : standard 2x2x2 Gauss full integration (known to shear-lock in bending)
  'im'   : Wilson-Taylor incompatible modes (9 internal bubble dofs, statically condensed)
Mass: consistent (default) or lumped.
"""
import numpy as np, itertools, time

GP = np.array([-1.0, 1.0]) / np.sqrt(3.0)
NODES = np.array([[2*i-1, 2*j-1, 2*k-1] for k in (0,1) for j in (0,1) for i in (0,1)], float)  # local node a -> (xi,eta,zeta)
NODE_OFF = np.array([[i, j, k] for k in (0,1) for j in (0,1) for i in (0,1)], int)

def dmat(E, nu):
    lam = E*nu/((1+nu)*(1-2*nu)); mu = E/(2*(1+nu))
    D = np.zeros((6,6)); D[:3,:3] = lam; D[np.arange(3),np.arange(3)] += 2*mu
    D[3,3] = D[4,4] = D[5,5] = mu
    return D

def bmat_from_grads(G):
    """G: (nfun,3) physical gradients -> B (6, 3*nfun)"""
    n = G.shape[0]; B = np.zeros((6, 3*n))
    for a in range(n):
        dx, dy, dz = G[a]
        c = 3*a
        B[0,c] = dx; B[1,c+1] = dy; B[2,c+2] = dz
        B[3,c+1] = dz; B[3,c+2] = dy
        B[4,c] = dz;   B[4,c+2] = dx
        B[5,c] = dy;   B[5,c+1] = dx
    return B

def element_matrices(E, nu, rho, h, form='im', lumped=False):
    D = dmat(E, nu); s = 2.0/h; detJ = (h/2)**3
    Kuu = np.zeros((24,24)); Kua = np.zeros((24,9)); Kaa = np.zeros((9,9)); Me = np.zeros((8,8))
    for xi, eta, ze in itertools.product(GP, GP, GP):
        p = np.array([xi, eta, ze])
        N = 0.125*np.prod(1 + NODES*p, axis=1)
        dN = np.zeros((8,3))
        for d in range(3):
            o = [e for e in range(3) if e != d]
            dN[:,d] = 0.125*NODES[:,d]*(1+NODES[:,o[0]]*p[o[0]])*(1+NODES[:,o[1]]*p[o[1]])
        Bu = bmat_from_grads(dN*s)
        Kuu += Bu.T@D@Bu*detJ
        Me += np.outer(N, N)*rho*detJ
        if form == 'im':
            # incompatible functions P_d = 1 - xi_d^2 ; grad only along d
            Ga = np.zeros((3,3))
            for d in range(3): Ga[d,d] = -2*p[d]*s
            Ba = bmat_from_grads(Ga)
            Kua += Bu.T@D@Ba*detJ; Kaa += Ba.T@D@Ba*detJ
    if form == 'im':
        Ke = Kuu - Kua@np.linalg.solve(Kaa, Kua.T)
    else:
        Ke = Kuu
    if lumped:
        Me = np.diag(Me.sum(axis=1))
    Me3 = np.kron(Me, np.eye(3))
    return Ke, Me3

def assemble(vox, E, nu, rho, h, form='im', lumped=False):
    """vox: bool array (nx,ny,nz). returns dense K, M, node coords (nn,3), node index grid"""
    nx, ny, nz = vox.shape
    used = np.zeros((nx+1, ny+1, nz+1), bool)
    elems = np.argwhere(vox)
    for off in NODE_OFF:
        used[elems[:,0]+off[0], elems[:,1]+off[1], elems[:,2]+off[2]] = True
    nid = -np.ones(used.shape, int); nid[used] = np.arange(used.sum())
    nn = used.sum(); ndof = 3*nn
    Ke, Me = element_matrices(E, nu, rho, h, form, lumped)
    K = np.zeros((ndof, ndof)); M = np.zeros((ndof, ndof))
    conn = np.stack([nid[elems[:,0]+o[0], elems[:,1]+o[1], elems[:,2]+o[2]] for o in NODE_OFF], axis=1)
    dofs = (3*conn[:,:,None] + np.arange(3)[None,None,:]).reshape(len(elems), 24)
    for e in range(len(elems)):
        d = dofs[e]
        K[np.ix_(d,d)] += Ke; M[np.ix_(d,d)] += Me
    coords = np.argwhere(used).astype(float)*h
    return K, M, coords, nid, elems, dofs

def modes_dense(K, M, nmodes=None):
    L = np.linalg.cholesky(M)
    Li = np.linalg.inv(L)
    A = Li@K@Li.T
    w, V = np.linalg.eigh(A)
    Phi = Li.T@V
    if nmodes: w, Phi = w[:nmodes], Phi[:, :nmodes]
    return w, Phi   # w = omega^2 ; Phi M-orthonormal

def modes_shift_invert(K, M, nmodes, shift_frac=1e-3, iters=60, tol=1e-9, p_extra=None):
    """Subspace iteration on (K + s M)^-1 M with dense Cholesky (stand-in for a sparse/MG solve)."""
    n = K.shape[0]
    s = shift_frac*np.trace(K)/np.trace(M)
    C = np.linalg.cholesky(K + s*M)
    p = nmodes + (p_extra if p_extra else max(8, nmodes//2))
    rng = np.random.default_rng(1)
    X = rng.standard_normal((n, p))
    lam_old = None
    for it in range(iters):
        Y = np.linalg.solve(C.T, np.linalg.solve(C, M@X))
        Kr = Y.T@K@Y; Mr = Y.T@M@Y
        Lr = np.linalg.cholesky(Mr); Lri = np.linalg.inv(Lr)
        w, Q = np.linalg.eigh(Lri@Kr@Lri.T)
        X = Y@(Lri.T@Q)
        if lam_old is not None and np.max(np.abs(w[:nmodes]-lam_old)/np.maximum(np.abs(w[:nmodes]), s)) < tol:
            break
        lam_old = w[:nmodes].copy()
    return w[:nmodes], X[:, :nmodes], it+1

def freqs_hz(w):
    return np.sqrt(np.maximum(w, 0))/(2*np.pi)
