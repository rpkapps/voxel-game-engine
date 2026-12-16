# Reviewer check: one-sided finish (top-only 1-voxel snow layer) under ADR 0020 §9's LOD rule
# (parent occupied iff >= 2 of 8 children non-empty; material = most frequent non-empty, ties -> smallest id).
# Measures the share of exposed SIDE-face voxels (an empty x/z neighbour) whose material is the finish.
import itertools
N = 48
def lod(g, n):
    m = n // 2
    out = [[[0]*m for _ in range(m)] for _ in range(m)]
    for x in range(m):
        for y in range(m):
            for z in range(m):
                ch = [g[2*x+i][2*y+j][2*z+k] for i in (0,1) for j in (0,1) for k in (0,1)]
                ne = [c for c in ch if c]
                if len(ne) >= 2:
                    cnt = {}
                    for c in ne: cnt[c] = cnt.get(c, 0) + 1
                    best = max(cnt.values())
                    out[x][y][z] = min(c for c in cnt if cnt[c] == best)
    return out, m
def side_share(g, n, S):
    tot = sk = 0
    for x in range(n):
        for y in range(n):
            for z in range(n):
                if not g[x][y][z]: continue
                side = False
                for dx, dz in ((1,0),(-1,0),(0,1),(0,-1)):
                    xx, zz = x+dx, z+dz
                    if not (0 <= xx < n and 0 <= zz < n) or not g[xx][y][zz]: side = True
                if side:
                    tot += 1; sk += (g[x][y][z] == S)
    return sk / tot
for S, C, label in ((1, 2, "finish id < core id (ADR 0023 rule)"), (2, 1, "finish id > core id")):
    for off in range(4):
        g = [[[0]*N for _ in range(N)] for _ in range(N)]
        lo, hi = 8 + off, 8 + off + 24          # 24^3 box at grid offset off
        for x in range(lo, hi):
            for y in range(lo, hi):
                for z in range(lo, hi):
                    g[x][y][z] = S if y == hi - 1 else C   # 1-voxel finish on the top face only
        shares = [side_share(g, N, S)]
        gg, n = g, N
        for k in range(3):
            gg, n = lod(gg, n)
            shares.append(side_share(gg, n, S))
        print(label, "off", off, "side-face finish share LOD0..3:", " ".join(f"{s:.3f}" for s in shares))
