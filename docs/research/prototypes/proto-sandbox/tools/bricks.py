#!/usr/bin/env python3
"""Derive engine-brick counts and B8P payload bytes for stated wall/tower/cottage shapes.

Pure arithmetic over a voxelisation (no timing). Conventions from the repository:
  VOXEL = 0.025 m (ADR 0005 s1); engine brick = 8^3 voxels = 0.2 m (ADR 0005 s2); chunk = 64^3.
  y is up. A voxel is occupied iff its centre lies inside the shape (centre sampling).
  B8P payload bytes per brick (ADR 0005 s2, ADR 0020 s3): uniform full brick -> 0 (inline);
  else header 4 + occ 64 (omitted if full) + palette 2*k padded to 4 + index words
  ceil(n*w/32)*4, w = smallest of {0,1,2,4,8} addressing k materials; rounded up to 16 B granules.
Masonry content model (a design assumption, not engine data): running-bond units of LU x HU voxels
with 1-voxel mortar joints (bed + perpend planes through the whole thickness), stone tint chosen
per unit by a hash among T tints. Material ids: 1 = mortar, 2.. = stone tints.
Usage: python3 -I bricks.py > out.json
"""
import json, math, sys
import numpy as np

V = 0.025

def b8p_bytes(n_occ, k):
    if k == 1 and n_occ == 512:
        return 0
    w = 0 if k <= 1 else (1 if k <= 2 else (2 if k <= 4 else (4 if k <= 16 else 8)))
    b = 4 + (0 if n_occ == 512 else 64) + ((2 * k + 3) // 4) * 4 + ((n_occ * w + 31) // 32) * 4
    return ((b + 15) // 16) * 16

def hash_u(a, b):
    h = (a * 0x9E3779B1 + b * 0x85EBCA77 + 0x165667B1) & 0xFFFFFFFF
    h ^= h >> 15; h = (h * 0x2C1B3C6D) & 0xFFFFFFFF; h ^= h >> 12
    return h

class Acc:
    def __init__(self):
        self.cnt = {}; self.mat = {}; self.vox = 0
    def add(self, x, y, z, m):
        if x.size == 0: return
        self.vox += int(x.size)
        bx, by, bz = x // 8, y // 8, z // 8
        key = (bx.astype(np.int64) + (1 << 20)) * (1 << 42) + (by.astype(np.int64) + (1 << 20)) * (1 << 21) + (bz.astype(np.int64) + (1 << 20))
        u, inv = np.unique(key, return_inverse=True)
        c = np.bincount(inv)
        bits = np.zeros(u.size, dtype=np.int64)
        np.bitwise_or.at(bits, inv, (np.int64(1) << m.astype(np.int64)))
        for kk, cc, bb in zip(u.tolist(), c.tolist(), bits.tolist()):
            self.cnt[kk] = self.cnt.get(kk, 0) + cc
            self.mat[kk] = self.mat.get(kk, 0) | bb
    def report(self):
        n = len(self.cnt)
        full = sum(1 for v in self.cnt.values() if v == 512)
        chunks = set()
        for kk in self.cnt:
            bx = kk // (1 << 42) - (1 << 20); by = (kk // (1 << 21)) % (1 << 21) - (1 << 20); bz = kk % (1 << 21) - (1 << 20)
            chunks.add((bx // 8, by // 8, bz // 8))
        by_uniform = sum(b8p_bytes(self.cnt[k], 1) for k in self.cnt)
        by_mason = sum(b8p_bytes(self.cnt[k], bin(self.mat[k]).count('1')) for k in self.cnt)
        kmax = max(bin(v).count('1') for v in self.mat.values()) if self.mat else 0
        return {"voxels": self.vox, "mass_m3": round(self.vox * V ** 3, 3), "engine_bricks": n,
                "full_bricks": full, "partial_bricks": n - full, "chunks": len(chunks),
                "b8p_bytes_single_material": by_uniform, "b8p_bytes_masonry": by_mason,
                "max_materials_in_a_brick": kmax}

def masonry_mat(u, v, LU, HU, T, unit_salt=0):
    course = np.floor_divide(v, HU + 1)
    bed = np.mod(v, HU + 1) == HU
    off = np.where(np.mod(course, 2) == 1, (LU + 1) // 2, 0)
    uu = u + off
    perp = np.mod(uu, LU + 1) == LU
    unit = np.floor_divide(uu, LU + 1)
    tint = np.array([hash_u(int(a), int(b)) % T for a, b in zip(unit.ravel().tolist(), course.ravel().tolist())], dtype=np.int64).reshape(unit.shape) if T > 1 else np.zeros_like(unit)
    return np.where(bed | perp, 1, 2 + tint)

def wall(L, H, Tk, angle_deg, origin, LU, HU, T):
    a = math.radians(angle_deg); ca, sa = math.cos(a), math.sin(a)
    ox, oz = origin
    corners = [(0, -Tk / 2), (L, -Tk / 2), (0, Tk / 2), (L, Tk / 2)]
    xs = [ox + p * ca - q * sa for p, q in corners]; zs = [oz + p * sa + q * ca for p, q in corners]
    x0, x1 = math.floor(min(xs) / V) - 1, math.ceil(max(xs) / V) + 1
    z0, z1 = math.floor(min(zs) / V) - 1, math.ceil(max(zs) / V) + 1
    X, Z = np.meshgrid(np.arange(x0, x1), np.arange(z0, z1), indexing='ij')
    cx, cz = (X + 0.5) * V - ox, (Z + 0.5) * V - oz
    p = cx * ca + cz * sa; q = -cx * sa + cz * ca
    inside = (p >= 0) & (p < L) & (q >= -Tk / 2) & (q < Tk / 2)
    xi, zi = X[inside], Z[inside]; ui = np.floor(p[inside] / V).astype(np.int64)
    acc = Acc()
    for y in range(0, int(round(H / V))):
        yv = np.full(xi.shape, y, dtype=np.int64)
        acc.add(xi, yv, zi, masonry_mat(ui, yv, LU, HU, T))
    return acc.report()

def tower(R, Tk, H, centre, LU, HU, T, roof=None):
    cxw, czw = centre
    x0, x1 = math.floor((cxw - R - 0.5) / V), math.ceil((cxw + R + 0.5) / V)
    z0, z1 = math.floor((czw - R - 0.5) / V), math.ceil((czw + R + 0.5) / V)
    X, Z = np.meshgrid(np.arange(x0, x1), np.arange(z0, z1), indexing='ij')
    dx, dz = (X + 0.5) * V - cxw, (Z + 0.5) * V - czw
    r = np.sqrt(dx * dx + dz * dz)
    ring = (r < R) & (r >= R - Tk)
    xi, zi = X[ring], Z[ring]
    # arc-length coordinate at mid radius, in voxels (presentation of the pattern only)
    ang = np.arctan2(dz[ring], dx[ring]); ui = np.floor((ang + math.pi) * (R - Tk / 2) / V).astype(np.int64)
    acc = Acc()
    ny = int(round(H / V))
    for y in range(ny):
        yv = np.full(xi.shape, y, dtype=np.int64)
        acc.add(xi, yv, zi, masonry_mat(ui, yv, LU, HU, T))
    shaft = acc.report()
    out = {"shaft": shaft}
    if roof:
        Rr, Hr, tr = roof  # base radius, height, vertical shell thickness
        X2, Z2 = np.meshgrid(np.arange(math.floor((cxw - Rr) / V) - 1, math.ceil((cxw + Rr) / V) + 1),
                             np.arange(math.floor((czw - Rr) / V) - 1, math.ceil((czw + Rr) / V) + 1), indexing='ij')
        dx2, dz2 = (X2 + 0.5) * V - cxw, (Z2 + 0.5) * V - czw
        r2 = np.sqrt(dx2 * dx2 + dz2 * dz2)
        racc = Acc()
        for y in range(0, int(round((Hr + tr) / V)) + 1):
            h = (y + 0.5) * V  # height above roof base
            top = Hr * (1 - r2 / Rr)      # cone surface height at radius r
            sel = (r2 < Rr) & (h <= top) & (h > top - tr)
            xi2, zi2 = X2[sel], Z2[sel]
            yv = np.full(xi2.shape, ny + y, dtype=np.int64)
            racc.add(xi2, yv, zi2, np.full(xi2.shape, 2, dtype=np.int64))
        out["roof"] = racc.report()
    return out

def main():
    LU, HU = 12, 6   # 30 x 15 cm stone units, 2.5 cm joints (design assumption)
    res = {"assumptions": {"voxel_m": V, "engine_brick_voxels": 512, "stone_unit_voxels": [LU, HU],
                           "joint_voxels": 1, "tints": [1, 3]}}
    for T in (1, 3):
        tag = f"tints{T}"
        res[tag] = {
            "wall_10x3x0.6_aligned": wall(10.0, 3.0, 0.6, 0.0, (0.0, 0.3), LU, HU, T),
            "wall_10x3x0.6_offset": wall(10.0, 3.0, 0.6, 0.0, (0.1, 0.2), LU, HU, T),
            "wall_10x3x0.6_30deg": wall(10.0, 3.0, 0.6, 30.0, (0.013, 0.071), LU, HU, T),
            "wall_10x3x0.6_45deg": wall(10.0, 3.0, 0.6, 45.0, (0.013, 0.071), LU, HU, T),
            "tower_R2.5_t0.6_H10": tower(2.5, 0.6, 10.0, (0.07, 0.13), LU, HU, T, roof=(2.8, 4.0, 0.1)),
        }
    json.dump(res, sys.stdout, indent=1)

if __name__ == '__main__':
    main()
