# Distances from the camera eye to the first triangle along +-x, +-y, +-z (metres), from my
# reader's dumps (voxel coordinates -> metres with the shift). numpy, run with -I.
import sys, numpy as np, json
path, sx, sy, sz, ex, ey, ez = sys.argv[1], *map(float, sys.argv[2:8])
rec = np.dtype([("v", "<f8", (9,)), ("m", "<u4")])
t = np.fromfile(path, dtype=rec)
v = t["v"].reshape(-1, 3, 3)
v = (v + np.array([sx, sy, sz])) / 40.0
o = np.array([ex, ey, ez])
out = {}
for name, d in [("+x", (1, 0, 0)), ("-x", (-1, 0, 0)), ("+y", (0, 1, 0)), ("-y", (0, -1, 0)), ("+z", (0, 0, 1)), ("-z", (0, 0, -1))]:
    d = np.array(d, float)
    e1 = v[:, 1] - v[:, 0]; e2 = v[:, 2] - v[:, 0]
    p = np.cross(d, e2); det = np.einsum("ij,ij->i", e1, p)
    ok = np.abs(det) > 1e-14
    inv = np.where(ok, 1.0 / np.where(ok, det, 1), 0)
    s = o - v[:, 0]
    u = np.einsum("ij,ij->i", s, p) * inv
    q = np.cross(s, e1)
    w = (q @ d) * inv
    tt = np.einsum("ij,ij->i", e2, q) * inv
    hit = ok & (u >= 0) & (w >= 0) & (u + w <= 1) & (tt > 0)
    out[name] = round(float(tt[hit].min()), 4) if hit.any() else None
    if hit.any():
        out[name + "_material"] = int(t["m"][hit][np.argmin(tt[hit])])
print(json.dumps(out))
