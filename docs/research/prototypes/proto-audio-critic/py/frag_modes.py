"""Proto A: cost of exact modal analysis of fresh voxel debris, and error of cheap proxies.
Granite, 2.5 cm voxels, incompatible-mode hex8 (element from report 08's voxfem.py, copied verbatim).
Sparse assembly + scipy eigsh shift-invert (SuperLU + ARPACK) as a stand-in for a good sparse solver.
Usage: venv/bin/python -I py/frag_modes.py <n_fragments> <seed>
"""
import sys, time, json, numpy as np, scipy.sparse as sp, scipy.sparse.linalg as sla
sys.path.insert(0, __file__.rsplit('/',1)[0])
from voxfem08 import element_matrices, NODE_OFF

E, NU, RHO = 50e9, 0.25, 2700.0   # granite as report 08 (c_s = 2722 m/s)
H = 0.025
FMAX = 20000.0
KE, ME = element_matrices(E, NU, RHO, 1.0, 'im', False)   # unit element; scale: K ~ h, M ~ h^3

def assemble_sparse(vox, h):
    nx, ny, nz = vox.shape
    used = np.zeros((nx+1, ny+1, nz+1), bool)
    el = np.argwhere(vox)
    for o in NODE_OFF: used[el[:,0]+o[0], el[:,1]+o[1], el[:,2]+o[2]] = True
    nid = -np.ones(used.shape, np.int64); nid[used] = np.arange(used.sum())
    conn = np.stack([nid[el[:,0]+o[0], el[:,1]+o[1], el[:,2]+o[2]] for o in NODE_OFF], axis=1)
    dofs = (3*conn[:,:,None] + np.arange(3)[None,None,:]).reshape(len(el), 24)
    r = np.repeat(dofs, 24, axis=1).ravel(); c = np.tile(dofs, (1,24)).ravel()
    n = 3*used.sum()
    K = sp.coo_matrix((np.tile((KE*h).ravel(), len(el)), (r, c)), shape=(n, n)).tocsc()
    M = sp.coo_matrix((np.tile((ME*h**3).ravel(), len(el)), (r, c)), shape=(n, n)).tocsc()
    return K, M, n

def modes_below(vox, h, fmax=FMAX, k0=None):
    t0 = time.perf_counter(); K, M, n = assemble_sparse(vox, h); ta = time.perf_counter()-t0
    k = k0 or 30
    sigma = -(2*np.pi*200.0)**2           # shift below zero: skips nothing, rigid modes at 0 included
    t1 = time.perf_counter()
    while True:
        k = min(k, n-2)
        w = sla.eigsh(K, k=k, M=M, sigma=sigma, which='LM', return_eigenvectors=False, tol=1e-8)
        f = np.sort(np.sqrt(np.maximum(w, 0))/(2*np.pi))
        if f[-1] > fmax or k >= n-2: break
        k = int(k*1.6)+8
    ts = time.perf_counter()-t1
    f = f[6:]  # drop 6 rigid-body modes
    return f[f <= fmax], n, ta, ts

def largest_component(vox):
    # 6-connected flood fill (simple BFS on occupied voxels)
    idx = np.argwhere(vox); 
    if len(idx) == 0: return vox
    lab = -np.ones(vox.shape, int); comp = 0; best = (0, -1)
    for s in map(tuple, idx):
        if lab[s] >= 0: continue
        stack = [s]; lab[s] = comp; cnt = 0
        while stack:
            p = stack.pop(); cnt += 1
            for d in ((1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)):
                q = (p[0]+d[0], p[1]+d[1], p[2]+d[2])
                if all(0 <= q[i] < vox.shape[i] for i in range(3)) and vox[q] and lab[q] < 0:
                    lab[q] = comp; stack.append(q)
        if cnt > best[0]: best = (cnt, comp)
        comp += 1
    return lab == best[1]

def crop(v):
    i = np.argwhere(v); lo = i.min(0); hi = i.max(0)+1
    return v[lo[0]:hi[0], lo[1]:hi[1], lo[2]:hi[2]]

def voronoi_fragments(rng, n_side, n_seeds):
    g = np.stack(np.meshgrid(*[np.arange(n_side)+0.5]*3, indexing='ij'), -1).reshape(-1, 3)
    seeds = rng.uniform(0, n_side, (n_seeds, 3))
    # anisotropic jitter of metric per fragment gives elongated cells (brittle fragments are not isotropic)
    d2 = ((g[:,None,:]-seeds[None,:,:])**2).sum(-1)
    lab = d2.argmin(1).reshape([n_side]*3)
    return lab, seeds

def principal_box(vox, h):
    idx = np.argwhere(vox).astype(float)*h; m = len(idx)
    c = idx.mean(0); X = idx-c
    C = (X.T@X)/m + np.eye(3)*h*h/12.0        # second moments incl. voxel self-term
    ev = np.sort(np.linalg.eigvalsh(C))[::-1]  # box: variance along axis = a^2/12
    dims = np.sqrt(12*ev)                       # a >= b >= c (inertia-matched box)
    vol = m*h**3
    scale_v = (vol/np.prod(dims))**(1/3)        # volume-matched variant
    return dims, dims*scale_v

def box_modes(dims, h_target):
    # discretise the box at resolution so that the shortest side has >= 4 elements, then scale exactly
    n = np.maximum(np.round(dims/dims.min()*4).astype(int), 1)
    hh = dims.min()/4.0
    vox = np.ones(tuple(n), bool)
    f, nd, ta, ts = modes_below(vox, hh, fmax=FMAX*1.0)
    # rounding correction: geometric-mean ratio of true to discretised dims
    corr = (np.prod(n*hh)/np.prod(dims))**(1/3)
    return f*corr, ts

def main():
    nfr = int(sys.argv[1]) if len(sys.argv) > 1 else 6
    seed = int(sys.argv[2]) if len(sys.argv) > 2 else 1
    rng = np.random.default_rng(seed)
    out = []
    n_side = 24  # 60 cm block
    nseeds = int(sys.argv[3]) if len(sys.argv) > 3 else 10
    lab, _ = voronoi_fragments(rng, n_side, nseeds)
    ids = rng.permutation(nseeds)
    for fid in ids[:nfr]:
        v = crop(largest_component(lab == fid))
        nv = int(v.sum())
        if nv < 64: continue
        f, ndof, ta, ts = modes_below(v, H)
        # coarse exact: 5 cm elements, element solid if >=4 of 8 children solid
        pad = [(0, (-s) % 2) for s in v.shape]
        vp = np.pad(v, pad)
        vc = vp.reshape(vp.shape[0]//2, 2, vp.shape[1]//2, 2, vp.shape[2]//2, 2).sum((1,3,5)) >= 4
        vc = largest_component(vc)
        fc, ndc, tac, tsc = modes_below(vc, 2*H)
        dims_i, dims_v = principal_box(v, H)
        fbi, tbi = box_modes(dims_i, H)
        fbv, tbv = box_modes(dims_v, H)
        def cmp(a, b, k=10):
            k = min(k, len(a), len(b))
            if k == 0: return None
            return float(np.median(np.abs(np.log2(a[:k]/b[:k])))*1200)  # cents, rank-matched
        rec = dict(voxels=nv, extent_cm=[float(s*2.5) for s in v.shape], dofs=int(ndof), n_modes=len(f),
                   f1=float(f[0]) if len(f) else None, t_assemble_s=ta, t_eig_s=ts,
                   coarse=dict(dofs=int(ndc), n_modes=len(fc), f1=float(fc[0]) if len(fc) else None, t_eig_s=tsc,
                               f1_err_pct=(float(fc[0]/f[0]-1)*100 if len(fc) and len(f) else None),
                               med_cents_first10=cmp(fc, f)),
                   box_inertia=dict(dims_cm=[float(x*100) for x in dims_i], n_modes=len(fbi),
                                    f1_err_pct=(float(fbi[0]/f[0]-1)*100 if len(fbi) and len(f) else None),
                                    med_cents_first10=cmp(fbi, f)),
                   box_volume=dict(dims_cm=[float(x*100) for x in dims_v], n_modes=len(fbv),
                                   f1_err_pct=(float(fbv[0]/f[0]-1)*100 if len(fbv) and len(f) else None),
                                   med_cents_first10=cmp(fbv, f)))
        print(json.dumps(rec), flush=True); out.append(rec)
    return out

if __name__ == '__main__':
    main()
