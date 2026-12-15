"""Constant-element collocation BEM for the exterior Laplace Neumann problem on voxel faces.
Solves (1/2) phi_i - sum_j phi_j int_Sj dG/dn_y = - sum_j un_j int_Sj G,  G = 1/(4 pi |x-y|),
n = outward normal of the body. phi is the incompressible (low-ka) surface displacement potential."""
import numpy as np

GL2 = np.array([-1.0, 1.0])/np.sqrt(3.0)

def face_quad_points(ctr, nrm, h, order):
    ax = int(np.argmax(np.abs(nrm))); o = [a for a in range(3) if a != ax]
    if order == 1:
        return ctr[None, :], np.array([h*h])
    pts = []
    g = (np.arange(order) + 0.5)/order - 0.5
    for a in g:
        for b in g:
            p = ctr.copy(); p[o[0]] += a*h; p[o[1]] += b*h; pts.append(p)
    return np.array(pts), np.full(order*order, h*h/(order*order))

def bem_matrices(ctr, nrm, h, near=2.5, order_near=4):
    n = len(ctr)
    d = ctr[:, None, :] - ctr[None, :, :]               # x_i - y_j
    r = np.linalg.norm(d, axis=2)
    A = h*h
    with np.errstate(divide='ignore', invalid='ignore'):
        G = A/(4*np.pi*r)
        Kd = A*np.einsum('ijk,jk->ij', d, nrm)/(4*np.pi*r**3)
    # refine near-field entries with sub-face quadrature
    ii, jj = np.nonzero((r < near*h) & (r > 0))
    for i, j in zip(ii, jj):
        pts, w = face_quad_points(ctr[j], nrm[j], h, order_near)
        dv = ctr[i][None, :] - pts; rr = np.linalg.norm(dv, axis=1)
        G[i, j] = np.sum(w/(4*np.pi*rr))
        Kd[i, j] = np.sum(w*(dv@nrm[j])/(4*np.pi*rr**3))
    np.fill_diagonal(G, h*np.log(1+np.sqrt(2))/np.pi)   # exact self term of a square panel
    np.fill_diagonal(Kd, 0.0)
    return G, Kd

def surface_potential(ctr, nrm, h, UN):
    G, Kd = bem_matrices(ctr, nrm, h)
    return np.linalg.solve(0.5*np.eye(len(ctr)) - Kd, -G@UN)

def faces_of(vox, h):
    nx, ny, nz = vox.shape
    pad = np.zeros((nx+2, ny+2, nz+2), bool); pad[1:-1,1:-1,1:-1] = vox
    C, N = [], []
    for (i, j, k) in np.argwhere(vox):
        for ax in range(3):
            for sgn in (-1, 1):
                nb = [i+1, j+1, k+1]; nb[ax] += sgn
                if pad[tuple(nb)]: continue
                nvec = np.zeros(3); nvec[ax] = sgn
                c = (np.array([i, j, k]) + 0.5)*h; c[ax] += sgn*0.5*h
                C.append(c); N.append(nvec)
    return np.array(C), np.array(N)

def dipole_rigid_z(vox, h):
    C, N = faces_of(vox, h)
    un = N[:, 2:3]                       # rigid translation U=1 along z
    phi = surface_potential(C, N, h, un)[:, 0]
    A = h*h; ctr = C - C.mean(0)
    Dz = np.sum(A*(un[:, 0]*ctr[:, 2] - phi*N[:, 2]))
    V = vox.sum()*h**3
    return Dz, V

if __name__ == '__main__':
    # Validation 1: voxelised sphere, rigid translation: exact continuum D = 1.5 V
    for R in (5, 7, 9):
        g = np.arange(2*R) + 0.5 - R
        X, Y, Z = np.meshgrid(g, g, g, indexing='ij')
        vox = X**2 + Y**2 + Z**2 <= R*R
        Dz, V = dipole_rigid_z(vox, 1.0)
        print(f"sphere R={R} vox: faces={2*np.sum(vox)}..  D/V = {Dz/V:.4f}  (exact sphere: 1.5)")
    # Validation 2: thin voxel disk (radius a, thickness 1 voxel), translation along axis:
    # exact for an infinitely thin disk: D = (8/3) a^3 (added mass 8/3 rho a^3); finite thickness adds ~V
    for a in (6, 9):
        g = np.arange(2*a) + 0.5 - a
        X, Y = np.meshgrid(g, g, indexing='ij')
        vox = (X**2 + Y**2 <= a*a)[:, :, None]
        Dz, V = dipole_rigid_z(vox, 1.0)
        print(f"disk a={a} t=1: D = {Dz:.1f}, (8/3)a^3 = {8/3*a**3:.1f}, (8/3)a^3+V = {8/3*a**3+V:.1f}, surface-monopole-only model D = V = {V:.1f}")
    # cube (for reference): D/V
    vox = np.ones((8, 8, 8), bool); Dz, V = dipole_rigid_z(vox, 1.0)
    print(f"cube 8^3: D/V = {Dz/V:.4f}")
