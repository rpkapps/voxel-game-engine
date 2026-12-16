# ADR 0023 revision 2 check: masonry slabs on ADR 0024 §7's lattice (every bed joint in a voxel
# layer with y = 7 (mod 8); course pitch a multiple of 8 voxels; running bond), 8 voxels deep,
# under the ADR 0020 §9 LOD rule (parent occupied iff >= 2 of 8 children non-empty; material =
# most frequent non-empty child, ties to the smallest id). Reports the share of exposed LOD-k
# voxels that are mortar, for mortar id above and below the three stone tint ids.
# Wall depth starts at z offsets 0 and 1 (the face-normal offset is the only free offset: the
# bed-joint rule fixes y, and ADR 0024 places walls in plan, so x offsets 0 and 1 are also run).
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
D = 8
CASES = (("ashlar: course pitch 16, block pitch 24", 24, 16), ("brick: pitch 16 x 8", 16, 8))
for name, L, H in CASES:
    for mortar, tints, label in ((9, (2, 3, 4), "mortar id > stone ids"),
                                 (1, (2, 3, 4), "mortar id < stone ids")):
        out = []
        for xoff, zoff in ((0, 0), (1, 0), (0, 1), (1, 1)):
            g = {}
            for x, y, z in itertools.product(range(N), range(N), range(zoff + 8, zoff + 8 + D)):
                row = y // H
                xs = x + xoff + (row % 2) * (L // 2)
                if y % H == H - 1 or xs % L == L - 1:
                    g[(x, y, z)] = mortar
                else:
                    g[(x, y, z)] = tints[(xs // L + row) % 3]
            n = N
            s = [share(g, mortar)]
            for k in (1, 2):
                g, n = down(g, n)
                s.append(share(g, mortar))
            out.append("x%d z%d: %s" % (xoff, zoff, "/".join("%.3f" % v for v in s)))
        print(name, "|", label, "| LOD0/1/2 exposed mortar share |", "; ".join(out))
