# 3D check of the ADR 0020 s9 LOD rule on a skinned box (faces, edges, corners).
# Reports the share of exposed LOD-k voxels (6-neighbour has air) whose material is the skin.
import itertools
AIR = 0
def parent(ch):
    occ = [c for c in ch if c != AIR]
    if len(occ) < 2:
        return AIR
    cnt = {}
    for c in occ:
        cnt[c] = cnt.get(c, 0) + 1
    b = max(cnt.values())
    return min(c for c, n in cnt.items() if n == b)
def down(g, n):
    m = n // 2
    out = {}
    for x, y, z in itertools.product(range(m), repeat=3):
        ch = [g.get((2*x+i, 2*y+j, 2*z+k), AIR) for i in (0, 1) for j in (0, 1) for k in (0, 1)]
        p = parent(ch)
        if p != AIR:
            out[(x, y, z)] = p
    return out, m
def exposed_skin_share(g, skin):
    tot = sk = 0
    for (x, y, z), m in g.items():
        if any((x+dx, y+dy, z+dz) not in g for dx, dy, dz in
               ((1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1))):
            tot += 1
            sk += (m == skin)
    return sk / tot if tot else float('nan')
N = 48
for skin, core, label in ((2, 1, 'core<skin'), (1, 2, 'skin<core')):
    for t in (1, 2, 4):
        row = []
        for off in (0, 1, 2, 3):
            lo, hi = 8 + off, 8 + off + 24
            g = {}
            for x, y, z in itertools.product(range(lo, hi), repeat=3):
                d = min(x - lo, hi - 1 - x, y - lo, hi - 1 - y, z - lo, hi - 1 - z)
                g[(x, y, z)] = skin if d < t else core
            n = N
            shares = []
            for k in (1, 2, 3):
                g, n = down(g, n)
                shares.append(exposed_skin_share(g, skin))
            row.append('off%d:' % off + '/'.join('%.2f' % s for s in shares))
        print(label, 'skin', t, 'vox; exposed skin share LOD1/2/3:', ' '.join(row))
