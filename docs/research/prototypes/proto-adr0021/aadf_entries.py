"""How many Empty-chunk entries does one chunk occupancy change rewrite? ADR 0020 section 5's AADF
(greedy rounds; faces +x,-x,+y,-y,+z,-z one at a time; one-chunk slab from the box as grown; grows
iff the slab is all Empty, inside the extent and the face distance stays <= 15), on W-TG's extent
(4096 x 512 x 4096 voxels = 64 x 8 x 64 chunks of 64^3, ADR 0020 section 1, SYN section 3.1).

Ground: chunk layers y = 0..G-1 non-empty, the rest Empty (a flat stand-in; W-TG's real height
field is not modelled). Each changed Empty entry is listed in `changed_entries` and costs one
`entries` pair, 24 B [MEAS ADR 0021 sizes].
"""
import sys

NX, NY, NZ = 64, 8, 64
CAP = 15


def build_sat(occ):
    # occ[x][y][z] = 1 if non-empty; S has an extra leading 0 plane per axis
    S = [[[0] * (NZ + 1) for _ in range(NY + 1)] for _ in range(NX + 1)]
    for x in range(NX):
        for y in range(NY):
            row = 0
            for z in range(NZ):
                S[x + 1][y + 1][z + 1] = (occ[x][y][z] + S[x][y + 1][z + 1] + S[x + 1][y][z + 1]
                                          + S[x + 1][y + 1][z] - S[x][y][z + 1] - S[x][y + 1][z]
                                          - S[x + 1][y][z] + S[x][y][z])
    return S


def box_count(S, x0, x1, y0, y1, z0, z1):
    # inclusive bounds
    a, b, c, d, e, f = x0, x1 + 1, y0, y1 + 1, z0, z1 + 1
    return (S[b][d][f] - S[a][d][f] - S[b][c][f] - S[b][d][e]
            + S[a][c][f] + S[a][d][e] + S[b][c][e] - S[a][c][e])


def aadf(S, cx, cy, cz):
    lo = [cx, cy, cz]
    hi = [cx, cy, cz]
    ext = (NX, NY, NZ)
    c = (cx, cy, cz)
    grew = True
    while grew:
        grew = False
        for axis in range(3):
            for sign in (+1, -1):
                if sign > 0:
                    nv = hi[axis] + 1
                    if nv >= ext[axis] or nv - c[axis] > CAP:
                        continue
                else:
                    nv = lo[axis] - 1
                    if nv < 0 or c[axis] - nv > CAP:
                        continue
                blo, bhi = list(lo), list(hi)
                blo[axis] = bhi[axis] = nv
                if box_count(S, blo[0], bhi[0], blo[1], bhi[1], blo[2], bhi[2]) == 0:
                    if sign > 0:
                        hi[axis] = nv
                    else:
                        lo[axis] = nv
                    grew = True
    return (hi[0] - cx, cx - lo[0], hi[1] - cy, cy - lo[1], hi[2] - cz, cz - lo[2])


def ground(G):
    return [[[1 if y < G else 0 for z in range(NZ)] for y in range(NY)] for x in range(NX)]


def changed_entries(occ, cells):
    """Return the number of chunks that are Empty both before and after and whose AADF differs,
    plus kind changes, for a list of occupancy flips applied together."""
    S0 = build_sat(occ)
    occ2 = [[list(r) for r in p] for p in occ]
    for (x, y, z), v in cells:
        occ2[x][y][z] = v
    S1 = build_sat(occ2)
    xs = [p[0][0] for p in cells]
    zs = [p[0][2] for p in cells]
    n_aadf = 0
    n_kind = 0
    for x in range(max(0, min(xs) - CAP), min(NX, max(xs) + CAP + 1)):
        for y in range(NY):
            for z in range(max(0, min(zs) - CAP), min(NZ, max(zs) + CAP + 1)):
                e0, e1 = occ[x][y][z] == 0, occ2[x][y][z] == 0
                if e0 != e1:
                    n_kind += 1
                elif e0 and aadf(S0, x, y, z) != aadf(S1, x, y, z):
                    n_aadf += 1
    return n_aadf, n_kind, occ2


if __name__ == "__main__":
    out = []
    for G in (2, 3):
        occ = ground(G)
        a, k, _ = changed_entries(occ, [((32, 5, 32), 1)])
        out.append(("ground %d layers; fill one chunk in the air at y=5" % G, a, k))
        a, k, _ = changed_entries(occ, [((32, G, 32), 1)])
        out.append(("ground %d layers; fill one chunk on the ground (y=%d)" % (G, G), a, k))
        a, k, _ = changed_entries(occ, [((32, G - 1, 32), 0)])
        out.append(("ground %d layers; empty one ground chunk (crater)" % G, a, k))
        # a tower: one chunk column from the ground to the top, one tick
        a, k, _ = changed_entries(occ, [((32, y, 32), 1) for y in range(G, NY)])
        out.append(("ground %d layers; a one-chunk tower to the top, one tick" % G, a, k))
        # a wall 4 chunks long built in one tick, on the ground
        a, k, _ = changed_entries(occ, [((30 + i, G, 32), 1) for i in range(4)])
        out.append(("ground %d layers; a wall of 4 chunks on the ground, one tick" % G, a, k))
    for name, a, k in out:
        print("%-62s Empty entries rewritten %5d, kind changes %2d -> %7d B of entries"
              % (name, a, k, (a + k) * 24))
    print("W-TG chunk count %d; max entries in a +-15 box on W-TG: 31 x 8 x 31 = %d -> %d B"
          % (NX * NY * NZ, 31 * 8 * 31, 31 * 8 * 31 * 24))
