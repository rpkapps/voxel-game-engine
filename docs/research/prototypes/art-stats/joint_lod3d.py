# 3D check: a masonry slab (stones 20 x 12 voxels on the face, 8 deep) with 1-voxel mortar
# joints, under the ADR 0020 s9 LOD rule. Reports the share of exposed LOD-k voxels that are
# mortar, for mortar id above and below the stone ids. Stones alternate between 3 tint ids.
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
def share(g, mid):
    tot = mm = 0
    for (x, y, z), m in g.items():
        if any((x+dx, y+dy, z+dz) not in g for dx, dy, dz in
               ((1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1))):
            tot += 1
            mm += (m == mid)
    return mm / tot
N = 64
L, H, D = 21, 13, 8  # stone pitch including one mortar voxel
for mortar, tints, label in ((9, (2, 3, 4), 'mortar id > stone ids'), (1, (2, 3, 4), 'mortar id < stone ids')):
    out = []
    for off in (0, 1):
        g = {}
        for x, y, z in itertools.product(range(N), range(N), range(off + 8, off + 8 + D)):
            row = y // H
            xs = x + (row % 2) * (L // 2)
            if y % H == H - 1 or xs % L == L - 1:
                g[(x, y, z)] = mortar
            else:
                g[(x, y, z)] = tints[(xs // L + row) % 3]
        n = N
        s = [share(g, mortar)]
        for k in (1, 2):
            g, n = down(g, n)
            s.append(share(g, mortar))
        out.append('off%d: LOD0/1/2 %s' % (off, '/'.join('%.3f' % v for v in s)))
    print(label, '; '.join(out))
