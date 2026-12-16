#!/usr/bin/env python3
"""Independent reference for W-LIT-BATH and W-LIT-BISTRO (record 0013; AGENTS.md rules 3 and 8).

Usage (run with python3 -I: the scene files are data, nothing in them is executed):

    w-lit-pbrt-oracle.py ROOT SCENE reader
    w-lit-pbrt-oracle.py ROOT SCENE boxes BOXFILE
    w-lit-pbrt-oracle.py ROOT SCENE check BOXFILE DUMPDIR SUMMARY_JSON

ROOT is VX_W_LIT_DIR/pbrt-v4-scenes (tools/m1/fetch-w-lit-pbrt.sh fills it; this script checks
every file it reads against tools/m1/w-lit-pbrt.pins); SCENE is W-LIT-BATH or W-LIT-BISTRO.
Standard library only. Written from pbrt-v4's scene-file format and Loop subdivision (pbrt's
LoopSubdivide), the PLY format and the documented placement and voxel rules
(crates/vx-fixtures/src/voxelize.rs, lit_pbrt.rs), not from the Rust code paths.

* reader: a second PLY reader, pbrt-subset reader and Loop subdivision; positions and the camera
  eye are then multiplied by the scene's metres per scene unit (SCENES: 0.625 for the Bistro, record
  0013's finding RV1; 1 for the bathroom), as lit_pbrt::read_scene does. Prints the triangle
  count, shapes per type, named materials, the camera eye, the whole placement (shift, domain),
  the SHA-256 of every triangle's voxel-space vertices in the whole placement (f64
  little-endian, scene order, then the fixture material id 64 + named-material index as u32)
  and, for W-LIT-BISTRO, the region rule (anchor, chosen side, kept triangles, region shift and
  domain) and the same hash over the kept triangles in region coordinates. `w_lit_pbrt_review`
  prints the same for the Rust reader.
* boxes: picks 24-voxel sub-boxes of the fixture's domain (random triangles, a face-plane
  triangle, a vertex where materials meet, the thinnest triangle, and for the region a box on
  each region side where a kept triangle crosses the clip plane) and writes them to BOXFILE,
  one `x0 y0 z0 nx ny nz` per line.
* check: per box, decides the voxel rule exactly with w-lit-oracle.py's rational clipping (a
  different algorithm from the Rust separating-axis test), drops the pad layers 0 and D - 1 (the
  documented clip), and compares with `w_lit_pbrt_review --boxes BOXFILE --out DUMPDIR`; also
  the solidified dump (shell keeps its material, empty is 0 or the interior material, 6-adjacent
  empty voxels in the box agree). Exits 1 if anything differs.

The region side rule needs the static build bytes of each candidate; this script recomputes
them with the formula of voxelize::build_bytes (as documented there) and the triangle size of
the Rust VoxTri (80 bytes, stated in the summary the Rust example prints and checked here).
"""
import hashlib
import importlib.util
import json
import math
import os
import re
import struct
import sys
from array import array

HERE = os.path.dirname(os.path.abspath(__file__))
# Top file, triangles, region or not, metres per scene unit (record 0013, finding RV1: the Bistro's
# centimetre meshes under 0.016-scale transforms make a scene unit 0.625 m; the bathroom is metres).
SCENES = {
    "W-LIT-BATH": ("contemporary-bathroom/contemporary-bathroom.pbrt", 601642, False, 1.0),
    "W-LIT-BISTRO": ("bistro/bistro_cafe.pbrt", 2832120, True, 0.625),
}
MATERIAL_BASE = 64
REGION_CHUNKS = [128, 64, 32, 16, 8, 4, 2, 1]
BUDGET = 1 << 32
VOXTRI_BYTES = 80


def load_oracle():
    spec = importlib.util.spec_from_file_location("w_lit_oracle", os.path.join(HERE, "w-lit-oracle.py"))
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def read_pins():
    pins = {}
    commit = None
    with open(os.path.join(HERE, "w-lit-pbrt.pins")) as f:
        for line in f:
            line = line.rstrip("\n")
            if line.startswith("#"):
                continue
            w = line.split(" ")
            if w[0] == "commit":
                commit = w[1]
            elif w[0] == "file":
                pins[w[1]] = (int(w[2]), w[3])
            else:
                raise SystemExit("bad pins line: %r" % line)
    return commit, pins


class Files:
    def __init__(self, root):
        self.root = root
        self.commit, self.pins = read_pins()
        self.read = []

    def get(self, path):
        if path not in self.pins:
            raise SystemExit("unpinned file %s" % path)
        with open(os.path.join(self.root, path), "rb") as f:
            data = f.read()
        size, sha = self.pins[path]
        if len(data) != size or hashlib.sha256(data).hexdigest() != sha:
            raise SystemExit("%s does not match its pin" % path)
        if path not in self.read:
            self.read.append(path)
        return data


# ---------------------------------------------------------------------------------------------
# PLY (binary little endian; vertex x y z float plus other scalars; face list uchar int|uint)

PLY_TYPES = {"char": "b", "int8": "b", "uchar": "B", "uint8": "B", "short": "h", "int16": "h",
             "ushort": "H", "uint16": "H", "int": "i", "int32": "i", "uint": "I", "uint32": "I",
             "float": "f", "float32": "f", "double": "d", "float64": "d"}


def read_ply(data):
    end = data.index(b"end_header\n") + len(b"end_header\n")
    lines = data[:end].decode("ascii").split("\n")[:-1]
    assert lines[0] == "ply" and lines[1] == "format binary_little_endian 1.0", lines[:2]
    elems = []
    for ln in lines[2:-1]:
        w = ln.split()
        if w[0] in ("comment", "obj_info"):
            continue
        if w[0] == "element":
            elems.append([w[1], int(w[2]), []])
        elif w[0] == "property":
            elems[-1][2].append(w[1:])
        else:
            raise SystemExit("PLY header line %r" % ln)
    assert [e[0] for e in elems] == ["vertex", "face"], elems
    (_, nv, vprops), (_, nf, fprops) = elems
    fmt = "<" + "".join(PLY_TYPES[p[0]] for p in vprops)
    names = [p[1] for p in vprops]
    ix, iy, iz = names.index("x"), names.index("y"), names.index("z")
    assert all(vprops[i][0] in ("float", "float32") for i in (ix, iy, iz))
    assert fprops == [["list", "uchar", "int", "vertex_indices"]] or \
        fprops == [["list", "uint8", "int", "vertex_indices"]], fprops
    stride = struct.calcsize(fmt)
    body = memoryview(data)[end:]
    pos = []
    for rec in struct.iter_unpack(fmt, body[:nv * stride]):
        p = (rec[ix], rec[iy], rec[iz])
        assert all(math.isfinite(c) for c in p)
        pos.append(p)
    faces = []
    fb = body[nv * stride:]
    assert len(fb) == 13 * nf, "faces must be triangles with no trailing bytes"
    for (n, a, b, c) in struct.iter_unpack("<B3i", fb):
        assert n == 3 and 0 <= min(a, b, c) and max(a, b, c) < nv
        faces.append((a, b, c))
    return pos, faces


# ---------------------------------------------------------------------------------------------
# Loop subdivision (pbrt's LoopSubdivide: same weights, same ring order, same vertex and face
# order; dictionaries keyed by vertex indices instead of pointers)

NEXT = (1, 2, 0)
PREV = (2, 0, 1)


def loop_subdivide(levels, idx, P):
    nf = len(idx) // 3
    fv = [[idx[3 * i], idx[3 * i + 1], idx[3 * i + 2]] for i in range(nf)]
    start = [None] * len(P)
    for i, f in enumerate(fv):
        for v in f:
            start[v] = i
    assert all(s is not None for s in start), "unused vertex"
    ff = [[None, None, None] for _ in range(nf)]
    open_edges = {}
    for i, f in enumerate(fv):
        for e in range(3):
            a, b = f[e], f[NEXT[e]]
            key = (min(a, b), max(a, b))
            if key in open_edges:
                f0, e0 = open_edges.pop(key)
                ff[f0][e0] = i
                ff[i][e] = f0
            else:
                open_edges[key] = (i, e)
    pos = [tuple(p) for p in P]

    def vnum(F, f, v):
        return F[f].index(v)

    def boundary_of(F, FF, st, v):
        f = st[v]
        while True:
            f = FF[f][vnum(F, f, v)]
            if f is None:
                return True
            if f == st[v]:
                return False

    bnd = [boundary_of(fv, ff, start, v) for v in range(len(P))]

    def ring(F, FF, st, bd, ps, v):
        out = []
        if not bd[v]:
            f = st[v]
            while True:
                out.append(ps[F[f][NEXT[vnum(F, f, v)]]])
                f = FF[f][vnum(F, f, v)]
                if f == st[v]:
                    return out
        f = st[v]
        while FF[f][vnum(F, f, v)] is not None:
            f = FF[f][vnum(F, f, v)]
        out.append(ps[F[f][NEXT[vnum(F, f, v)]]])
        while f is not None:
            out.append(ps[F[f][PREV[vnum(F, f, v)]]])
            f = FF[f][PREV[vnum(F, f, v)]]
        return out

    def beta(n):
        return 3.0 / 16.0 if n == 3 else 3.0 / (8.0 * n)

    def one_ring(r, p, b):
        s = 1.0 - len(r) * b
        x, y, z = s * p[0], s * p[1], s * p[2]
        for q in r:
            x += b * q[0]
            y += b * q[1]
            z += b * q[2]
        return (x, y, z)

    def boundary_rule(r, p, b):
        s = 1.0 - 2.0 * b
        x, y, z = s * p[0], s * p[1], s * p[2]
        a, c = r[0], r[-1]
        x += b * a[0]
        y += b * a[1]
        z += b * a[2]
        x += b * c[0]
        y += b * c[1]
        z += b * c[2]
        return (x, y, z)

    for _ in range(levels):
        nv = len(pos)
        newpos = []
        newstart = []
        newbnd = []
        for v in range(nv):
            r = ring(fv, ff, start, bnd, pos, v)
            if not bnd[v]:
                newpos.append(one_ring(r, pos[v], 1.0 / 16.0 if len(r) == 6 else beta(len(r))))
            else:
                newpos.append(boundary_rule(r, pos[v], 1.0 / 8.0))
            newstart.append(4 * start[v] + vnum(fv, start[v], v))
            newbnd.append(bnd[v])
        ev = {}
        for f in range(len(fv)):
            for k in range(3):
                a, b = fv[f][k], fv[f][NEXT[k]]
                key = (min(a, b), max(a, b))
                if key in ev:
                    continue
                pa, pb = pos[key[0]], pos[key[1]]
                if ff[f][k] is None:
                    p = tuple(0.5 * pa[c] + 0.5 * pb[c] for c in range(3))
                    eb = True
                else:
                    oc = [x for x in fv[f] if x != a and x != b][0]
                    od = [x for x in fv[ff[f][k]] if x != a and x != b][0]
                    pc, pd = pos[oc], pos[od]
                    p = tuple(0.375 * pa[c] + 0.375 * pb[c] + 0.125 * pc[c] + 0.125 * pd[c]
                              for c in range(3))
                    eb = False
                ev[key] = len(newpos)
                newpos.append(p)
                newstart.append(4 * f + 3)
                newbnd.append(eb)
        nfv = [[None] * 3 for _ in range(4 * len(fv))]
        nff = [[None] * 3 for _ in range(4 * len(fv))]
        for f in range(len(fv)):
            for j in range(3):
                nff[4 * f + 3][j] = 4 * f + NEXT[j]
                nff[4 * f + j][NEXT[j]] = 4 * f + 3
                f2 = ff[f][j]
                nff[4 * f + j][j] = None if f2 is None else 4 * f2 + vnum(fv, f2, fv[f][j])
                f2 = ff[f][PREV[j]]
                nff[4 * f + j][PREV[j]] = None if f2 is None else 4 * f2 + vnum(fv, f2, fv[f][j])
        for f in range(len(fv)):
            for j in range(3):
                nfv[4 * f + j][j] = fv[f][j]
                a, b = fv[f][j], fv[f][NEXT[j]]
                e = ev[(min(a, b), max(a, b))]
                nfv[4 * f + j][NEXT[j]] = e
                nfv[4 * f + NEXT[j]][j] = e
                nfv[4 * f + 3][j] = e
        fv, ff, pos, start, bnd = nfv, nff, newpos, newstart, newbnd
    lim = []
    for v in range(len(pos)):
        r = ring(fv, ff, start, bnd, pos, v)
        if bnd[v]:
            lim.append(boundary_rule(r, pos[v], 1.0 / 5.0))
        else:
            n = len(r)
            lim.append(one_ring(r, pos[v], 1.0 / (n + 3.0 / (8.0 * beta(n)))))
    return lim, [tuple(f) for f in fv]


# ---------------------------------------------------------------------------------------------
# pbrt-v4 scene subset

TOKEN = re.compile(r'[ \t\r]+|\n|#[^\n]*|"([^"\n\\]*)"|\[|\]|[^\s"\[\]]+')
SKIP = {"Film", "Sampler", "Integrator", "Camera", "Texture", "LightSource", "LookAt"}


def tokens(text):
    pos = 0
    out = []
    while pos < len(text):
        m = TOKEN.match(text, pos)
        if not m:
            raise SystemExit("bad token at %d: %r" % (pos, text[pos:pos + 20]))
        s = m.group(0)
        pos = m.end()
        if s[0] in " \t\r\n#":
            continue
        if s[0] == '"':
            out.append(("s", m.group(1)))
        elif s in "[]":
            out.append((s, s))
        else:
            out.append(("w", s))
    return out


def number(w):
    assert re.fullmatch(r"[0-9+\-.eE]+", w) and re.search(r"[0-9]", w), w
    v = float(w)
    assert math.isfinite(v)
    return v


IDENT = [[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]


def mat_mul(a, b):
    return [[a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j] + a[i][3] * b[3][j]
             for j in range(4)] for i in range(4)]


class Scene:
    def __init__(self, files, top):
        self.files = files
        self.search = os.path.dirname(top)
        self.ctm = [r[:] for r in IDENT]
        self.material = None
        self.rotated = False
        self.stack = []
        self.world = False
        self.eye = None
        self.mat_defs = []
        self.mat_index = {}
        # Flat storage: positions (world, metres), triangles (indices), material name per tri.
        self.px, self.py, self.pz = array("d"), array("d"), array("d")
        self.tri = array("I")
        self.tri_mat_name = []
        self.shapes = {}
        self.rotated_shapes = 0
        self.run(top)

    def params(self, t, i):
        out = {}
        while i < len(t) and t[i][0] == "s":
            decl = t[i][1].split()
            assert len(decl) == 2, decl
            i += 1
            if t[i][0] == "[":
                j = i + 1
                vals = []
                while t[j][0] != "]":
                    vals.append(t[j])
                    j += 1
                i = j + 1
            else:
                vals = [t[i]]
                i += 1
            out[decl[1]] = (decl[0], vals)
        return out, i

    def run(self, path):
        t = tokens(self.files.get(path).decode("utf-8"))
        i = 0
        while i < len(t):
            kind, d = t[i]
            assert kind == "w", t[i]
            i += 1
            if d == "WorldBegin":
                self.world = True
                self.ctm = [r[:] for r in IDENT]
                self.rotated = False
            elif d == "AttributeBegin":
                self.stack.append(([r[:] for r in self.ctm], self.material, self.rotated))
            elif d == "AttributeEnd":
                self.ctm, self.material, self.rotated = self.stack.pop()
            elif d == "Transform":
                assert t[i][0] == "["
                v = [number(x[1]) for x in t[i + 1:i + 17]]
                assert t[i + 17][0] == "]"
                i += 18
                assert v[3] == 0 and v[7] == 0 and v[11] == 0 and v[15] == 1
                self.ctm = [[v[4 * j + r] for j in range(4)] for r in range(4)]
                self.rotated = False
            elif d == "Scale":
                x, y, z = (number(w[1]) for w in t[i:i + 3])
                i += 3
                self.ctm = mat_mul(self.ctm, [[x, 0.0, 0.0, 0.0], [0.0, y, 0.0, 0.0],
                                              [0.0, 0.0, z, 0.0], [0.0, 0.0, 0.0, 1.0]])
            elif d == "Rotate":
                ang, ax, ay, az = (number(w[1]) for w in t[i:i + 4])
                i += 4
                n = math.sqrt(ax * ax + ay * ay + az * az)
                a = (ax / n, ay / n, az / n)
                s, c = math.sin(math.radians(ang)), math.cos(math.radians(ang))
                r = [[a[0] * a[0] + (1 - a[0] * a[0]) * c, a[0] * a[1] * (1 - c) - a[2] * s,
                      a[0] * a[2] * (1 - c) + a[1] * s, 0.0],
                     [a[0] * a[1] * (1 - c) + a[2] * s, a[1] * a[1] + (1 - a[1] * a[1]) * c,
                      a[1] * a[2] * (1 - c) - a[0] * s, 0.0],
                     [a[0] * a[2] * (1 - c) - a[1] * s, a[1] * a[2] * (1 - c) + a[0] * s,
                      a[2] * a[2] + (1 - a[2] * a[2]) * c, 0.0], [0.0, 0.0, 0.0, 1.0]]
                self.ctm = mat_mul(self.ctm, r)
                self.rotated = True
            elif d == "LookAt":
                v = [number(w[1]) for w in t[i:i + 9]]
                i += 9
                assert not self.world and all(self.ctm[k][3] == 0 for k in range(3))
                self.eye = v[:3]
            elif d in SKIP:
                n = {"Texture": 3}.get(d, 1)
                i += n
                _, i = self.params(t, i)
            elif d == "AreaLightSource":
                i += 1
                _, i = self.params(t, i)
            elif d == "ReverseOrientation":
                pass
            elif d == "NamedMaterial":
                self.material = t[i][1]
                i += 1
            elif d == "MakeNamedMaterial":
                name = t[i][1]
                p, i = self.params(t, i + 1)
                assert name not in self.mat_index
                self.mat_index[name] = len(self.mat_defs)
                self.mat_defs.append((name, p["type"][1][0][1]))
            elif d == "Include":
                inc = t[i][1]
                i += 1
                assert os.path.dirname(path) == self.search
                self.run(os.path.join(self.search, inc) if self.search else inc)
            elif d == "Shape":
                kind = t[i][1]
                p, i = self.params(t, i + 1)
                self.shape(kind, p)
            else:
                raise SystemExit("directive %s outside the oracle's subset" % d)

    def shape(self, kind, p):
        allowed = {"plymesh": {"filename", "alpha"},
                   "trianglemesh": {"P", "indices", "N", "uv", "alpha"},
                   "loopsubdiv": {"levels", "indices", "P"}}[kind]
        assert set(p) <= allowed, (kind, sorted(p))
        assert self.material is not None
        if kind == "plymesh":
            pos, faces = read_ply(self.files.get(os.path.join(self.search, p["filename"][1][0][1])))
        elif kind == "trianglemesh":
            P = [number(x[1]) for x in p["P"][1]]
            pos = [(P[3 * k], P[3 * k + 1], P[3 * k + 2]) for k in range(len(P) // 3)]
            if "indices" in p:
                ix = [int(x[1]) for x in p["indices"][1]]
            else:
                assert len(pos) == 3
                ix = [0, 1, 2]
            faces = [(ix[3 * k], ix[3 * k + 1], ix[3 * k + 2]) for k in range(len(ix) // 3)]
        else:
            levels = int(p["levels"][1][0][1]) if "levels" in p else 3
            ix = [int(x[1]) for x in p["indices"][1]]
            P = [number(x[1]) for x in p["P"][1]]
            pos, faces = loop_subdivide(levels, ix, [(P[3 * k], P[3 * k + 1], P[3 * k + 2])
                                                     for k in range(len(P) // 3)])
        self.shapes[kind] = self.shapes.get(kind, 0) + 1
        self.rotated_shapes += self.rotated
        m = self.ctm
        base = len(self.px)
        for (x, y, z) in pos:
            self.px.append(m[0][0] * x + m[0][1] * y + m[0][2] * z + m[0][3])
            self.py.append(m[1][0] * x + m[1][1] * y + m[1][2] * z + m[1][3])
            self.pz.append(m[2][0] * x + m[2][1] * y + m[2][2] * z + m[2][3])
        for (a, b, c) in faces:
            self.tri.extend((base + a, base + b, base + c))
            self.tri_mat_name.append(self.material)


# ---------------------------------------------------------------------------------------------
# Placement (crates/vx-fixtures/src/voxelize.rs, "Placement" and "Regions")

def touch(mn, mx, lo, hi):
    a = max(math.ceil(mn) - 1, lo)
    b = min(math.floor(mx), hi)
    return (a, b) if a <= b else None


def build_bytes(d, ntris):
    nx, ny, nz = d
    words = -(-nx // 64)
    rows = ny * nz
    bricks = -(-nx // 8) * -(-ny // 8) * -(-nz // 8)
    return (ntris * VOXTRI_BYTES + bricks * 4 + words * rows * 16 + words * 32 + rows * 17
            + nx * nz * 4 + 32 + 32 + 256 * 48)


class Placed:
    """The scene's triangles in voxel coordinates of the whole placement or a region."""

    def __init__(self, sc):
        self.sc = sc
        n = len(sc.tri) // 3
        self.mat = array("H", (MATERIAL_BASE + sc.mat_index[name] for name in sc.tri_mat_name))
        used = sorted(set(sc.tri))
        P = (sc.px, sc.py, sc.pz)
        lo = [min(P[k][i] * 40.0 for i in used) for k in range(3)]
        hi = [max(P[k][i] * 40.0 for i in used) for k in range(3)]
        self.shift = [float(math.floor(x) - 2) for x in lo]
        self.domain = [math.floor(hi[k] - self.shift[k]) + 2 for k in range(3)]
        self.n = n

    def coords(self, i, s):
        sc = self.sc
        t = sc.tri
        out = []
        for v in (t[3 * i], t[3 * i + 1], t[3 * i + 2]):
            out.append((sc.px[v] * 40.0 - s[0], sc.py[v] * 40.0 - s[1], sc.pz[v] * 40.0 - s[2]))
        return out

    def whole_hash(self):
        h = hashlib.sha256()
        for i in range(self.n):
            for p in self.coords(i, self.shift):
                h.update(struct.pack("<3d", *p))
            h.update(struct.pack("<I", self.mat[i]))
        return h.hexdigest()

    def region(self, eye, chunks):
        half = 32 * chunks
        side = 2 * half + 2
        a = [math.floor(eye[k] * 40.0 - self.shift[k]) for k in (0, 2)]
        lo_x, lo_z = a[0] - half, a[1] - half
        sx, sz = self.shift[0] + (lo_x - 1), self.shift[2] + (lo_z - 1)
        sc = self.sc
        t = sc.tri
        kept = []
        y_lo, y_hi = None, None
        for i in range(self.n):
            vs = (t[3 * i], t[3 * i + 1], t[3 * i + 2])
            xs = [sc.px[v] * 40.0 - sx for v in vs]
            zs = [sc.pz[v] * 40.0 - sz for v in vs]
            if touch(min(xs), max(xs), 1, side - 2) is None or \
                    touch(min(zs), max(zs), 1, side - 2) is None:
                continue
            kept.append(i)
            ys = [sc.py[v] * 40.0 - self.shift[1] for v in vs]
            yl, yh = math.ceil(min(ys)) - 1, math.floor(max(ys))
            y_lo = yl if y_lo is None else min(y_lo, yl)
            y_hi = yh if y_hi is None else max(y_hi, yh)
        s = [sx, self.shift[1] + (y_lo - 1), sz]
        domain = [side, y_hi - y_lo + 3, side]
        return {"anchor": a, "lo": [lo_x, y_lo, lo_z], "shift": s, "domain": domain,
                "kept": kept}

    def hash_of(self, idx, s):
        h = hashlib.sha256()
        for i in idx:
            for p in self.coords(i, s):
                h.update(struct.pack("<3d", *p))
            h.update(struct.pack("<I", self.mat[i]))
        return h.hexdigest()


def to_metres(sc, metres_per_unit):
    """Every position and the camera eye times metres_per_unit (one f64 product each)."""
    for a in (sc.px, sc.py, sc.pz):
        for i in range(len(a)):
            a[i] = a[i] * metres_per_unit
    if sc.eye is not None:
        sc.eye = [c * metres_per_unit for c in sc.eye]


def reader(root, scene):
    top, want, is_region, metres_per_unit = SCENES[scene]
    files = Files(root)
    sc = Scene(files, top)
    to_metres(sc, metres_per_unit)
    pl = Placed(sc)
    info = {"fixture": scene, "commit": files.commit, "files_read": len(files.read),
            "triangles": pl.n, "triangles_pinned": want, "shapes": dict(sorted(sc.shapes.items())),
            "rotated_shapes": sc.rotated_shapes, "named_materials": len(sc.mat_defs),
            "metres_per_scene_unit": metres_per_unit, "camera_eye": sc.eye,
            "whole_shift": pl.shift, "whole_domain": pl.domain,
            "whole_triangle_sha256": pl.whole_hash()}
    if is_region:
        tried = []
        for c in REGION_CHUNKS:
            r = pl.region(sc.eye, c)
            b = build_bytes(r["domain"], len(r["kept"]))
            tried.append([c, b])
            if b <= BUDGET // 2:
                break
        info["region_tried"] = tried
        info["region_chunks"] = c
        info["region_anchor"] = r["anchor"]
        info["region_lo"] = r["lo"]
        info["fixture_shift"] = r["shift"]
        info["fixture_domain"] = r["domain"]
        info["fixture_triangles"] = len(r["kept"])
        info["fixture_triangle_sha256"] = pl.hash_of(r["kept"], r["shift"])
        idx, s = r["kept"], r["shift"]
    else:
        info["fixture_shift"] = pl.shift
        info["fixture_domain"] = pl.domain
        info["fixture_triangles"] = pl.n
        info["fixture_triangle_sha256"] = info["whole_triangle_sha256"]
        idx, s = range(pl.n), pl.shift
    tris = [(tuple(pl.coords(i, s)), pl.mat[i]) for i in idx]
    return info, tris


def main():
    a = sys.argv[1:]
    if len(a) < 3 or a[1] not in SCENES:
        print(__doc__, file=sys.stderr)
        sys.exit(2)
    root, scene, mode = a[0], a[1], a[2]
    info, tris = reader(root, scene)
    if mode == "reader" and len(a) == 3:
        print(json.dumps(info, indent=1))
        return
    oracle = load_oracle()
    d = info["fixture_domain"]
    if mode == "boxes" and len(a) == 4:
        boxes, why = oracle.pick_boxes(tris, d)
        size = 24
        if SCENES[scene][2]:
            # One box on each region side (x low, x high, z low, z high), centred where the
            # first kept triangle (scene order) that crosses the side's clip plane (voxel
            # coordinate 1, or D - 1 on the high side) meets that plane: the clip is exercised.
            for k, at in ((0, 0), (0, d[0] - size), (2, 0), (2, d[2] - size)):
                plane = 1.0 if at == 0 else float(d[k] - 1)
                hit = None
                for v, _ in tris:
                    for a_, b_ in ((v[0], v[1]), (v[1], v[2]), (v[2], v[0])):
                        if (a_[k] - plane) * (b_[k] - plane) < 0:
                            t = (plane - a_[k]) / (b_[k] - a_[k])
                            hit = [a_[j] + t * (b_[j] - a_[j]) for j in range(3)]
                            break
                    if hit is not None:
                        break
                if hit is None:
                    why["side_%d_%d" % (k, at)] = "no crossing triangle"
                    continue
                b = [min(max(0, math.floor(hit[j]) - size // 2), d[j] - size) for j in range(3)]
                b[k] = at
                boxes.append(b + [size] * 3)
        with open(a[3], "w") as f:
            for b in boxes:
                f.write(" ".join(map(str, b)) + "\n")
        print(json.dumps({"boxes": boxes, "why": why}))
        return
    if mode == "check" and len(a) == 6:
        with open(a[5]) as f:
            rust = json.load(f)
        assert rust["voxtri_bytes"] == VOXTRI_BYTES, rust["voxtri_bytes"]
        res = {"fixture": scene, "reader": info, "rust": {k: rust.get(k) for k in (
            "whole_triangle_sha256", "fixture_triangle_sha256", "fixture_shift", "fixture_domain",
            "fixture_triangles", "region_tried", "region_chunks")}}
        res["equal"] = {k: info.get(k) == rust.get(k) for k in res["rust"]}
        interior = rust["interior_material"]
        with open(a[3]) as f:
            boxes = [list(map(int, line.split())) for line in f if line.strip()]
        res["boxes"] = []
        for bi, box in enumerate(boxes):
            ref, cand, tests, contested = oracle.oracle_box(tris, box)
            nx, ny, nz = box[3:]
            for i in range(len(ref)):
                p = (i % nx + box[0], (i // nx) % ny + box[1], i // (nx * ny) + box[2])
                if any(p[k] == 0 or p[k] == d[k] - 1 for k in range(3)):
                    ref[i] = 0
            shell = oracle.read_u16(os.path.join(a[4], "box-%d-shell.u16" % bi))
            solid = oracle.read_u16(os.path.join(a[4], "box-%d-solid.u16" % bi))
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
                "solid_inconsistent": solid_bad, "closure_violations": closure_bad})
            print(json.dumps(res["boxes"][-1]), file=sys.stderr, flush=True)
        b = res["boxes"]
        res["totals"] = {k: sum(x[k] for x in b) for k in (
            "exact_tests", "shell_voxels_reference", "multi_material_voxels", "mismatches",
            "solid_inconsistent", "closure_violations", "interior_voxels_in_box")}
        print(json.dumps(res, indent=1))
        bad = [k for k, v in res["equal"].items() if not v]
        bad += [k for k in ("mismatches", "solid_inconsistent", "closure_violations")
                if res["totals"][k]]
        if bad:
            print("w-lit-pbrt-oracle: FAILED: " + ", ".join(bad), file=sys.stderr)
            sys.exit(1)
        return
    print(__doc__, file=sys.stderr)
    sys.exit(2)


if __name__ == "__main__":
    main()
