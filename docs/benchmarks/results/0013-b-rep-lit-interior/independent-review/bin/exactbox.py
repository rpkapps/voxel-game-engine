# Reviewer's exact voxel-rule check (review of B-0013). Independent of the author's oracles.
# Usage:
#   python3 -I exactbox.py choose <tris> <meta> <scene> > boxes          (box rule below)
#   python3 -I exactbox.py check <tris> <boxes> <dumpdir> <meta>          (compare with the fixture)
# <tris>: triangles in the fixture's voxel coordinates (9 f64 + u32 material, little-endian),
# written by myreader.py from the pinned files. Exact test: closed triangle vs closed cube
# [i, i+1]^3 by the 13 separating axes in integer arithmetic (coordinates scaled by 2^K exactly).
import sys, struct, random, json, os
from fractions import Fraction

N = 16  # box edge in voxels
REC = struct.Struct("<9dI")


def load(path):
    data = open(path, "rb").read()
    out = []
    for off in range(0, len(data), REC.size):
        r = REC.unpack_from(data, off)
        out.append(((r[0:3], r[3:6], r[6:9]), r[9]))
    return out


def choose(tris, meta, scene):
    # Rule (fixed before any fixture dump was read): random.Random(0x13_2026), 5 boxes centred
    # on the centroid voxel of 5 uniformly drawn triangles; bath: plus the first triangle of each
    # loopsubdiv shape and the first triangle of the first area-light shape; bistro region: plus
    # one box on the x = 1 clip layer and one on the z = 1 clip layer at a drawn triangle that
    # crosses it. Boxes clamped to [0, D - N].
    lines = open(meta).read().split("\n")
    dom = [int(x) for x in [l for l in lines if l.startswith(("whole", "region"))][0].split()[1:]]
    rng = random.Random(0x132026)
    # New boxes only: no overlap with the author's boxes (AUTHOR_BOXES) or with each other.
    author = [[int(x) for x in l.split()] for l in open(os.environ["AUTHOR_BOXES"]) if l.strip()]
    taken = list(author)

    def box_of(i):
        v = tris[i][0]
        c = [int(sum(q[k] for q in v) / 3) for k in range(3)]
        return [min(max(c[k] - N // 2, 0), dom[k] - N) for k in range(3)]

    def free(lo, n=N):
        return all(any(lo[k] + n <= a[k] or a[k] + a[3 + k] <= lo[k] for k in range(3)) for a in taken)

    picks = []
    while len(picks) < 5:
        i = rng.randrange(len(tris))
        lo = box_of(i)
        if free(lo):
            picks.append(i)
            taken.append(lo + [N, N, N])
    if scene == "bath":
        shapes = [l.split() for l in lines if l.startswith("shape")]
        for s in shapes:
            if s[1] == "loopsubdiv":
                picks.append(int(s[4]))
        picks.append(int([s for s in shapes if s[2] == "1"][0][4]))
    else:
        for k in (0, 2):
            while True:
                i = rng.randrange(len(tris))
                v = tris[i][0]
                if min(p[k] for p in v) < 1.0 <= max(p[k] for p in v):
                    picks.append((i, k))
                    break
    boxes = []
    for p in picks:
        clip = None
        if isinstance(p, tuple):
            p, clip = p
        v = tris[p][0]
        c = [int(sum(q[k] for q in v) / 3) for k in range(3)]
        lo = [min(max(c[k] - N // 2, 0), dom[k] - N) for k in range(3)]
        if clip is not None:
            lo[clip] = 0
        boxes.append(lo + [N, N, N])
    for b in boxes:
        print(" ".join(str(x) for x in b))


K = 80
S = 1 << K


def scaled(x):
    n, d = x.as_integer_ratio()
    assert S % d == 0, x  # exact iff the float's denominator divides 2^K
    return n * (S // d)


def overlaps(v, lo, eps_num=0):
    # v: three integer points (scaled); box [lo, lo + S]^3 per axis, grown by eps_num (scaled
    # units, may be negative to shrink). Returns True iff no axis separates (closed sets).
    blo = [lo[k] - eps_num for k in range(3)]
    bhi = [lo[k] + S + eps_num for k in range(3)]
    for k in range(3):
        if min(p[k] for p in v) > bhi[k] or max(p[k] for p in v) < blo[k]:
            return False
    e = [[v[(i + 1) % 3][k] - v[i][k] for k in range(3)] for i in range(3)]

    def cross(a, b):
        return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]

    axes = [cross(e[0], e[1])]
    for k in range(3):
        u = [0, 0, 0]
        u[k] = 1
        for j in range(3):
            axes.append(cross(u, e[j]))
    for a in axes:
        if a == [0, 0, 0]:
            continue
        ps = [a[0] * p[0] + a[1] * p[1] + a[2] * p[2] for p in v]
        bmin = sum(min(a[k] * blo[k], a[k] * bhi[k]) for k in range(3))
        bmax = sum(max(a[k] * blo[k], a[k] * bhi[k]) for k in range(3))
        if min(ps) > bmax or max(ps) < bmin:
            return False
    return True


def check(tris, boxes_path, dumpdir, meta):
    # The fixture marks only voxels 1 ..= D_k - 2 of each axis (voxelize_clipped, pad 1): the
    # pad layers stay empty by design, so the exact rule is applied with the same clip.
    lines = open(meta).read().split("\n")
    dom = [int(x) for x in [l for l in lines if l.startswith(("whole", "region"))][0].split()[1:]]
    boxes = [[int(x) for x in l.split()] for l in open(boxes_path) if l.strip()]
    eps = S >> 30  # 2^-30 voxel: the documented f64 tie zone
    res = []
    for bi, b in enumerate(boxes):
        x0, y0, z0, nx, ny, nz = b
        shell = open(os.path.join(dumpdir, "box-%d-shell.u16" % bi), "rb").read()
        got = struct.unpack("<%dH" % (nx * ny * nz), shell)
        want = {}
        amb = set()
        cand = 0
        for (v, m) in tris:
            mn = [min(p[k] for p in v) for k in range(3)]
            mx = [max(p[k] for p in v) for k in range(3)]
            if mx[0] < x0 - 1 or mn[0] > x0 + nx + 1 or mx[1] < y0 - 1 or mn[1] > y0 + ny + 1 \
                    or mx[2] < z0 - 1 or mn[2] > z0 + nz + 1:
                continue
            cand += 1
            vi = [[scaled(c) for c in p] for p in v]
            import math
            r = [range(max(math.ceil(mn[k]) - 1, b[k], 1),
                       min(math.floor(mx[k]), b[k] + b[3 + k] - 1, dom[k] - 2) + 1)
                 for k in range(3)]
            for z in r[2]:
                for y in r[1]:
                    for x in r[0]:
                        lo = [x * S, y * S, z * S]
                        big = overlaps(vi, lo, eps)
                        if not big:
                            continue
                        exact = overlaps(vi, lo, 0)
                        small = overlaps(vi, lo, -eps)
                        key = (x, y, z)
                        if exact:
                            want[key] = min(want.get(key, 65535), m)
                        if big != small:
                            amb.add(key)
        mism, shell_n, meet, tie_diff = [], 0, 0, 0
        for z in range(nz):
            for y in range(ny):
                for x in range(nx):
                    key = (x0 + x, y0 + y, z0 + z)
                    g = got[x + nx * (y + ny * z)]
                    w = want.get(key, 0)
                    shell_n += g != 0
                    if g != w and key not in amb:
                        mism.append([key, g, w])
                    elif g != w:
                        tie_diff += 1
        res.append({"box": b, "candidate_triangles": cand, "fixture_shell_voxels": shell_n,
                    "exact_shell_voxels": len(want), "tie_zone_voxels": len(amb),
                    "mismatches_outside_tie_zone": len(mism), "differences_in_tie_zone": tie_diff, "first": mism[:5]})
    print(json.dumps(res, indent=1))
    sys.exit(1 if any(r["mismatches_outside_tie_zone"] for r in res) else 0)


if sys.argv[1] == "choose":
    choose(load(sys.argv[2]), sys.argv[3], sys.argv[4])
else:
    check(load(sys.argv[2]), sys.argv[3], sys.argv[4], sys.argv[5])
