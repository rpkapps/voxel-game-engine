#!/usr/bin/env python3
"""Independent reference for the W-LIT scenes (review of record 0011; AGENTS.md rules 3 and 8).

Usage (run with python3 -I: the asset files are data, nothing in them is executed):

    w-lit-oracle.py ASSET_DIR SCENE reader
    w-lit-oracle.py ASSET_DIR SCENE closed
    w-lit-oracle.py ASSET_DIR SCENE boxes BOXFILE
    w-lit-oracle.py ASSET_DIR SCENE check BOXFILE DUMPDIR SUMMARY_JSON
    w-lit-oracle.py file GLTF

ASSET_DIR is the directory tools/m1/fetch-w-lit.sh filled; SCENE is W-LIT-FORT, W-LIT-CLIFF or
W-LIT-FACADE. Standard library only. Written from the glTF 2.0 specification and the documented
voxel rule, not from the Rust code paths.

* reader: a second glTF reader (node matrix or T * R * S, composed parent * local; strides;
  u8/u16/u32 or no indices). Prints the triangle count, triangles per glTF material, world
  bounds, the placement (shift, domain) and the SHA-256 of every triangle's voxel-space vertices
  (f64 little-endian, traversal order, then the glTF material index as u32, 0xffffffff for
  none), which `w_lit_review` prints for the Rust reader.
* closed: per node (piece), welds vertices by position and counts edges used by one triangle
  only (boundary edges); a piece without one is a closed mesh.
* boxes: picks 24-voxel sub-boxes (six around random triangles, then one at a triangle lying in
  a voxel face plane, one where materials meet, one at the thinnest triangle) and writes them
  to BOXFILE, one `x0 y0 z0 nx ny nz` per line.
* check: for each box, decides the voxel rule exactly and compares it with the dumps
  `w_lit_review --boxes BOXFILE --out DUMPDIR` wrote (SUMMARY_JSON is that run's stdout). Voxel
  (i, j, k) is a shell voxel of a triangle iff the closed triangle and the closed cube
  [i, i+1] x [j, j+1] x [k, k+1] intersect, in voxel coordinates q = 40 p - shift; decided with
  fractions.Fraction by clipping the triangle against the cube's six closed half-spaces
  (Sutherland-Hodgman): a different algorithm from the Rust separating-axis test, without
  rounding. Material: the smallest fixture material among the triangles that mark the voxel.
  Also checks the solidified dump: a shell voxel keeps its material, an empty voxel is 0 or the
  interior material, and 6-adjacent empty voxels inside the box agree (closure).
* file: reads any one-buffer glTF file GLTF (its buffer next to it) with the reader above and
  prints every triangle's three world-space vertices in metres as the hex bits of each f64
  coordinate, and its glTF material index (null for none), in traversal order.
  crates/vx-fixtures/tests/gltf_crosscheck.rs compares them with the Rust reader bit for bit on
  the hand-made test files (rotation, scale, matrix, stride and every index width; the W-LIT
  files use translations only).
"""
import hashlib
import json
import math
import os
import random
import struct
import sys
from array import array
from fractions import Fraction

# Scene -> (asset, glTF material index -> fixture material, interior material), as record 0011
# and crates/vx-fixtures/README.md state them.
SCENES = {
    "W-LIT-FORT": ("modular_fort_01", [1, 2, 21], 1),
    "W-LIT-CLIFF": ("coastal_cliff_04", [1], 1),
    "W-LIT-FACADE": ("modular_urban_apartments_facade", [20, 14, 12, 3, 21], 21),
}
COMP = {5121: ("B", 1), 5123: ("H", 2), 5125: ("I", 4), 5126: ("f", 4)}
NCOMP = {"SCALAR": 1, "VEC3": 3}


def identity():
    return [[1.0 if r == c else 0.0 for r in range(4)] for c in range(4)]  # m[column][row]


def mat_mul(a, b):
    # Summed left to right, k = 0, 1, 2, 3, in f64 (the order crates/vx-fixtures/src/gltf.rs
    # documents). Not sum(): since Python 3.12 it sums floats with compensation (Neumaier), which
    # rounds differently once three or more terms are non-zero (rotations, scales).
    out = []
    for col in range(4):
        c = []
        for row in range(4):
            v = a[0][row] * b[col][0]
            for k in (1, 2, 3):
                v = v + a[k][row] * b[col][k]
            c.append(v)
        out.append(c)
    return out


def local_matrix(n):
    if "matrix" in n:
        m = n["matrix"]
        return [[float(m[4 * c + r]) for r in range(4)] for c in range(4)]
    t = n.get("translation", [0, 0, 0])
    x, y, z, w = n.get("rotation", [0, 0, 0, 1])
    s = n.get("scale", [1, 1, 1])
    r = [
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ]
    m = identity()
    for c in range(3):
        for row in range(3):
            m[c][row] = r[row][c] * s[c]
    m[3] = [float(t[0]), float(t[1]), float(t[2]), 1.0]
    return m


def read_accessor(doc, data, ai):
    a = doc["accessors"][ai]
    v = doc["bufferViews"][a["bufferView"]]
    fmt, size = COMP[a["componentType"]]
    n = NCOMP[a["type"]]
    elem = size * n
    stride = v.get("byteStride", elem)
    start = v.get("byteOffset", 0) + a.get("byteOffset", 0)
    count = a["count"]
    end = start + (count - 1) * stride + elem if count else start
    if not end <= v.get("byteOffset", 0) + v["byteLength"] <= len(data):
        raise ValueError("accessor %d out of bounds" % ai)
    if stride == elem:
        arr = array(fmt)
        arr.frombytes(data[start:start + count * elem])
        if sys.byteorder != "little":
            arr.byteswap()
        return [tuple(arr[i * n:(i + 1) * n]) for i in range(count)] if n > 1 else list(arr)
    out = [struct.unpack_from("<" + fmt * n, data, start + i * stride) for i in range(count)]
    return out if n > 1 else [x[0] for x in out]


def load(asset_dir, asset):
    """World-space positions (f64), triangles (i0, i1, i2, glTF material), primitives."""
    return load_path(os.path.join(asset_dir, asset, asset + "_1k.gltf"))


def load_path(gltf_path):
    """As load, for the glTF file gltf_path (its buffer in the same directory)."""
    with open(gltf_path, "rb") as f:
        doc = json.loads(f.read().decode("utf-8"))
    if doc["asset"]["version"] != "2.0" or len(doc["buffers"]) != 1:
        raise ValueError("not a one-buffer glTF 2.0 file")
    uri = doc["buffers"][0]["uri"]
    if "/" in uri or "\\" in uri or ".." in uri:
        raise ValueError("buffer uri is not a plain file name")
    with open(os.path.join(os.path.dirname(gltf_path), uri), "rb") as f:
        data = f.read()
    if len(data) < doc["buffers"][0]["byteLength"]:
        raise ValueError("buffer too short")
    positions, tris, prims = [], [], []

    def visit(ni, parent):
        n = doc["nodes"][ni]
        world = mat_mul(parent, local_matrix(n))
        if "mesh" in n:
            for p in doc["meshes"][n["mesh"]]["primitives"]:
                if p.get("mode", 4) != 4:
                    raise ValueError("not a triangle list")
                pos = read_accessor(doc, data, p["attributes"]["POSITION"])
                base = len(positions)
                for (x, y, z) in pos:
                    positions.append(tuple(world[0][r] * x + world[1][r] * y + world[2][r] * z
                                           + world[3][r] for r in range(3)))
                idx = read_accessor(doc, data, p["indices"]) if "indices" in p else list(
                    range(len(pos)))
                if len(idx) % 3 or any(i >= len(pos) for i in idx):
                    raise ValueError("bad indices")
                m = p.get("material")
                for k in range(0, len(idx), 3):
                    tris.append((base + idx[k], base + idx[k + 1], base + idx[k + 2], m))
                prims.append((ni, m, len(idx) // 3))
        for c in n.get("children", []):
            visit(c, world)

    for r in doc["scenes"][doc.get("scene", 0)]["nodes"]:
        visit(r, identity())
    return positions, tris, prims


def placement(positions, tris):
    used = sorted({i for t in tris for i in t[:3]})
    lo = [min(positions[i][k] * 40.0 for i in used) for k in range(3)]
    hi = [max(positions[i][k] * 40.0 for i in used) for k in range(3)]
    shift = [float(math.floor(x) - 2) for x in lo]
    domain = [math.floor(hi[k] - shift[k]) + 2 for k in range(3)]
    lo_m = [min(positions[i][k] for i in used) for k in range(3)]
    hi_m = [max(positions[i][k] for i in used) for k in range(3)]
    return shift, domain, lo_m, hi_m


def scene_tris(asset_dir, scene):
    asset, table, _ = SCENES[scene]
    positions, tris, prims = load(asset_dir, asset)
    shift, domain, lo_m, hi_m = placement(positions, tris)
    q = [tuple(p[k] * 40.0 - shift[k] for k in range(3)) for p in positions]
    out = []
    h = hashlib.sha256()
    for (a, b, c, m) in tris:
        v = (q[a], q[b], q[c])
        for p in v:
            h.update(struct.pack("<3d", *p))
        h.update(struct.pack("<I", 0xFFFFFFFF if m is None else m))
        out.append((v, table[m]))
    info = {"triangles": len(tris), "shift_voxels": shift, "domain_voxels": domain,
            "bounds_min_m": lo_m, "bounds_max_m": hi_m,
            "size_m": [hi_m[k] - lo_m[k] for k in range(3)],
            "triangle_vertices_sha256": h.hexdigest()}
    per = {}
    for t in tris:
        per[str(t[3])] = per.get(str(t[3]), 0) + 1
    info["triangles_per_gltf_material"] = dict(sorted(per.items()))
    return out, positions, tris, prims, info


def closed_pieces(positions, tris, prims):
    pieces, start = {}, 0
    for (ni, _, nt) in prims:
        pieces.setdefault(ni, []).extend(tris[start:start + nt])
        start += nt
    closed = boundary = edges = 0
    for ts in pieces.values():
        cnt = {}
        for (a, b, c, _) in ts:
            for u, v in ((a, b), (b, c), (c, a)):
                pu, pv = positions[u], positions[v]
                e = (min(pu, pv), max(pu, pv))
                cnt[e] = cnt.get(e, 0) + 1
        bnd = sum(1 for x in cnt.values() if x == 1)
        boundary += bnd
        edges += len(cnt)
        closed += bnd == 0
    return {"pieces": len(pieces), "closed_pieces": closed, "boundary_edges": boundary,
            "edges": edges}


def clip(poly, k, val, keep_ge):
    out = []
    for j in range(len(poly)):
        cur, prev = poly[j], poly[j - 1]
        cin = cur[k] >= val if keep_ge else cur[k] <= val
        pin = prev[k] >= val if keep_ge else prev[k] <= val
        if cin != pin:
            t = (val - prev[k]) / (cur[k] - prev[k])
            p = [prev[m] + t * (cur[m] - prev[m]) for m in range(3)]
            p[k] = val
            out.append(tuple(p))
        if cin:
            out.append(cur)
    return out


def exact_overlap(fv, ijk):
    poly = list(fv)
    for k in range(3):
        lo = Fraction(ijk[k])
        poly = clip(poly, k, lo, True)
        if not poly:
            return False
        poly = clip(poly, k, lo + 1, False)
        if not poly:
            return False
    return True


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def pick_boxes(tris, domain, n_random=6, size=24, seed=0x5EED):
    rng = random.Random(seed)

    def box_at(c):
        return [max(0, min(domain[k] - size, int(math.floor(c[k])) - size // 2))
                for k in range(3)] + [size] * 3

    def centroid(v):
        return [(v[0][k] + v[1][k] + v[2][k]) / 3 for k in range(3)]

    boxes = [box_at(centroid(tris[rng.randrange(len(tris))][0])) for _ in range(n_random)]
    plane = next((v for v, _ in tris for k in range(3)
                  if v[0][k] == v[1][k] == v[2][k] and float(v[0][k]).is_integer()), None)
    if plane:
        boxes.append(box_at(centroid(plane)))
    mats_at = {}
    for v, m in tris:
        for p in v:
            mats_at.setdefault(p, set()).add(m)
    multi = sorted(p for p, s in mats_at.items() if len(s) > 1)
    if multi:
        boxes.append(box_at(multi[len(multi) // 2]))
    best = None
    for idx, (v, _) in enumerate(tris):
        e0 = [v[1][k] - v[0][k] for k in range(3)]
        e1 = [v[2][k] - v[0][k] for k in range(3)]
        l2 = max(sum(x * x for x in e0), sum(x * x for x in e1),
                 sum((v[2][k] - v[1][k]) ** 2 for k in range(3)))
        if l2 > 1.0:
            r = math.sqrt(sum(x * x for x in cross(e0, e1))) / l2
            if best is None or r < best[0]:
                best = (r, idx)
    if best:
        boxes.append(box_at(centroid(tris[best[1]][0])))
    return boxes, {"face_plane_triangle": plane is not None, "multi_material_vertices": len(multi),
                   "thinnest_ratio": best[0] if best else None}


def oracle_box(tris, box):
    x0, y0, z0, nx, ny, nz = box
    lo, hi = (x0, y0, z0), (x0 + nx, y0 + ny, z0 + nz)
    out = [0] * (nx * ny * nz)
    mats = [0] * (nx * ny * nz)
    tests = cand = 0
    for v, m in tris:
        mn = [min(v[0][k], v[1][k], v[2][k]) for k in range(3)]
        mx = [max(v[0][k], v[1][k], v[2][k]) for k in range(3)]
        if any(mx[k] < lo[k] or mn[k] > hi[k] for k in range(3)):
            continue
        cand += 1
        rng = [(max(lo[k], math.ceil(mn[k]) - 1), min(hi[k] - 1, math.floor(mx[k])))
               for k in range(3)]
        if any(b < a for a, b in rng):
            continue
        fv = [tuple(Fraction(c) for c in p) for p in v]
        n = cross([v[1][k] - v[0][k] for k in range(3)], [v[2][k] - v[0][k] for k in range(3)])
        nn = math.sqrt(sum(x * x for x in n))
        scale = math.dist(v[1], v[0]) * math.dist(v[2], v[0])
        use_plane = nn > 1e-6 * scale and nn > 0
        for z in range(rng[2][0], rng[2][1] + 1):
            for y in range(rng[1][0], rng[1][1] + 1):
                for x in range(rng[0][0], rng[0][1] + 1):
                    if use_plane:
                        # Float pre-filter with a 0.01-voxel margin (its error is about 1e-12):
                        # the cube's centre is farther from the plane than its half-diagonal.
                        c = (x + 0.5 - v[0][0], y + 0.5 - v[0][1], z + 0.5 - v[0][2])
                        if abs(n[0] * c[0] + n[1] * c[1] + n[2] * c[2]) / nn > 0.8760254037844386:
                            continue
                    tests += 1
                    if exact_overlap(fv, (x, y, z)):
                        i = (x - x0) + nx * ((y - y0) + ny * (z - z0))
                        mats[i] |= 1 << (m % 64)
                        if out[i] == 0 or m < out[i]:
                            out[i] = m
    contested = sum(1 for b in mats if b & (b - 1))
    return out, cand, tests, contested


def read_u16(path):
    with open(path, "rb") as f:
        b = f.read()
    return list(struct.unpack("<%dH" % (len(b) // 2), b))


def check(tris, info, scene, boxfile, dumpdir, summary):
    with open(summary) as f:
        rust = json.load(f)
    h = info["triangle_vertices_sha256"]
    res = {"fixture": scene, "triangle_vertices_sha256": h,
           "triangle_vertices_sha256_rust": rust["triangle_vertices_sha256"],
           "hash_equal": h == rust["triangle_vertices_sha256"], "boxes": []}
    interior = SCENES[scene][2]
    with open(boxfile) as f:
        boxes = [list(map(int, line.split())) for line in f if line.strip()]
    for bi, box in enumerate(boxes):
        ref, cand, tests, contested = oracle_box(tris, box)
        shell = read_u16(os.path.join(dumpdir, "box-%d-shell.u16" % bi))
        solid = read_u16(os.path.join(dumpdir, "box-%d-solid.u16" % bi))
        nx, ny, nz = box[3:]
        mism = [i for i in range(len(ref)) if ref[i] != shell[i]]
        solid_bad = closure_bad = 0
        for i in range(len(ref)):
            if shell[i] != 0:
                solid_bad += solid[i] != shell[i]
                continue
            solid_bad += solid[i] not in (0, interior)
            x, y, z = i % nx, (i // nx) % ny, i // (nx * ny)
            for (dx, dy, dz) in ((1, 0, 0), (0, 1, 0), (0, 0, 1)):
                X, Y, Z = x + dx, y + dy, z + dz
                if X < nx and Y < ny and Z < nz:
                    j = X + nx * (Y + ny * Z)
                    closure_bad += shell[j] == 0 and solid[j] != solid[i]
        res["boxes"].append({
            "box": box, "candidate_triangles": cand, "exact_tests": tests,
            "multi_material_voxels": contested,
            "shell_voxels_reference": sum(1 for x in ref if x),
            "shell_voxels_rust": sum(1 for x in shell if x),
            "interior_voxels_in_box": sum(1 for i in range(len(ref))
                                          if shell[i] == 0 and solid[i] != 0),
            "mismatches": len(mism),
            "first_mismatches": [[i % nx + box[0], (i // nx) % ny + box[1],
                                  i // (nx * ny) + box[2], ref[i], shell[i]] for i in mism[:5]],
            "solid_inconsistent": solid_bad, "closure_violations": closure_bad,
        })
        print(json.dumps(res["boxes"][-1]), file=sys.stderr, flush=True)
    b = res["boxes"]
    res["totals"] = {k: sum(x[k] for x in b) for k in (
        "exact_tests", "shell_voxels_reference", "multi_material_voxels", "mismatches",
        "solid_inconsistent", "closure_violations")}
    return res


def file_triangles(gltf_path):
    positions, tris, _ = load_path(gltf_path)

    def bits(x):
        return format(struct.unpack("<Q", struct.pack("<d", x))[0], "016x")

    out = [[[[bits(c) for c in positions[i]] for i in t[:3]], t[3]] for t in tris]
    return {"file": os.path.basename(gltf_path), "triangles": out}


def main():
    a = sys.argv[1:]
    if len(a) == 2 and a[0] == "file":
        print(json.dumps(file_triangles(a[1]), indent=1))
        return
    if len(a) < 3 or a[1] not in SCENES or (a[2], len(a)) not in (
            ("reader", 3), ("closed", 3), ("boxes", 4), ("check", 6)):
        print("\n\n".join(__doc__.split("\n\n")[1:3]), file=sys.stderr)
        sys.exit(2)
    asset_dir, scene, mode = a[0], a[1], a[2]
    tris, positions, raw, prims, info = scene_tris(asset_dir, scene)
    if mode == "reader":
        out = {"fixture": scene, **info}
    elif mode == "closed":
        out = {"fixture": scene, **closed_pieces(positions, raw, prims)}
    elif mode == "boxes":
        boxes, extra = pick_boxes(tris, info["domain_voxels"])
        with open(a[3], "w") as f:
            for b in boxes:
                f.write(" ".join(map(str, b)) + "\n")
        out = {"fixture": scene, "boxes": boxes, **extra}
    else:
        out = check(tris, info, scene, a[3], a[4], a[5])
    print(json.dumps(out, indent=1))


if __name__ == "__main__":
    main()
