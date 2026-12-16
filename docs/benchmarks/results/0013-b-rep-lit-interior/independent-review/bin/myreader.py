# Independent reviewer's reader of the two pbrt-v4 scenes (review of B-0013).
# Written from pbrt-v4's source (scene.cpp, parser.cpp, loopsubdiv.cpp, fetched 2026-12-16),
# not from the author's Rust or Python. Std-only; run with python3 -I. Reads files only.
import sys, os, struct, hashlib, json, math

ROOT = sys.argv[1]
TOP = sys.argv[2]
MODE = sys.argv[3] if len(sys.argv) > 3 else "whole"


def tokens(path):
    data = open(os.path.join(ROOT, path), "rb").read().decode("utf-8")
    i, n = 0, len(data)
    while i < n:
        c = data[i]
        if c in " \t\r\n":
            i += 1
        elif c == "#":
            while i < n and data[i] != "\n":
                i += 1
        elif c == "[" or c == "]":
            yield c
            i += 1
        elif c == '"':
            j = data.index('"', i + 1)
            yield ("S", data[i + 1 : j])
            i = j + 1
        else:
            j = i
            while j < n and data[j] not in ' \t\r\n"[]#':
                j += 1
            yield data[i:j]
            i = j


class Stream:
    def __init__(self, top):
        self.dir = os.path.dirname(top)  # pbrt-v4 search directory: the top file's directory
        self.stack = [tokens(top)]
        self.peeked = None

    def push_file(self, name):
        self.stack.append(tokens(os.path.join(self.dir, name)))

    def next(self):
        if self.peeked is not None:
            t, self.peeked = self.peeked, None
            return t
        while self.stack:
            try:
                return next(self.stack[-1])
            except StopIteration:
                self.stack.pop()
        return None

    def peek(self):
        if self.peeked is None:
            self.peeked = self.next()
        return self.peeked


def params(st):
    out = {}
    while isinstance(st.peek(), tuple):
        decl = st.next()[1].split()
        assert len(decl) == 2, decl
        t = st.next()
        if t == "[":
            vals = []
            while True:
                t = st.next()
                if t == "]":
                    break
                vals.append(t)
        else:
            vals = [t]
        out[decl[1]] = (decl[0], vals)
    return out


def num(t):
    assert isinstance(t, str), t
    return float(t)


def identity():
    return [[1.0 if i == j else 0.0 for j in range(4)] for i in range(4)]


def matmul(a, b):
    return [[a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j] + a[i][3] * b[3][j]
             for j in range(4)] for i in range(4)]


def xform(m, p):
    return tuple(m[i][0] * p[0] + m[i][1] * p[1] + m[i][2] * p[2] + m[i][3] for i in range(3))


def read_ply(path):
    data = open(os.path.join(ROOT, path), "rb").read()
    end = data.index(b"end_header\n") + len(b"end_header\n")
    lines = data[:end].decode("ascii").split("\n")
    assert lines[0] == "ply" and lines[1] == "format binary_little_endian 1.0", lines[:2]
    elems = []
    for l in lines[2:]:
        w = l.split()
        if not w or w[0] in ("comment", "end_header"):
            continue
        if w[0] == "element":
            elems.append([w[1], int(w[2]), []])
        elif w[0] == "property":
            elems[-1][2].append(w[1:])
    assert [e[0] for e in elems] == ["vertex", "face"], elems
    sizes = {"float": 4, "uchar": 1, "uint8": 1, "int": 4, "uint": 4, "double": 8}
    fmt = {"float": "f", "double": "d", "uchar": "B", "uint8": "B", "int": "i", "uint": "I"}
    vprops = elems[0][2]
    stride, off = 0, {}
    for p in vprops:
        assert p[0] != "list"
        off[p[1]] = (stride, p[0])
        stride += sizes[p[0]]
    for c in "xyz":
        assert off[c][1] == "float"
    nv, nf = elems[0][1], elems[1][1]
    fp = elems[1][2]
    assert len(fp) == 1 and fp[0][0] == "list" and fp[0][3] == "vertex_indices", fp
    cnt_t, idx_t = fp[0][1], fp[0][2]
    body = data[end:]
    pos = []
    for v in range(nv):
        b = v * stride
        pos.append(tuple(struct.unpack_from("<f", body, b + off[c][0])[0] for c in "xyz"))
    at = nv * stride
    tris = []
    for f in range(nf):
        k = struct.unpack_from("<" + fmt[cnt_t], body, at)[0]
        at += sizes[cnt_t]
        idx = struct.unpack_from("<%d%s" % (k, fmt[idx_t]), body, at)
        at += k * sizes[idx_t]
        assert k == 3, k
        tris.append(idx)
    assert at == len(body)
    return pos, tris


# ---- Loop subdivision: a direct port of pbrt-v4 src/pbrt/util/loopsubdiv.cpp ----
class SDV:
    __slots__ = ("p", "startFace", "child", "regular", "boundary", "seq")
    def __init__(self, p, seq):
        self.p, self.startFace, self.child = p, None, None
        self.regular = self.boundary = False
        self.seq = seq


class SDF:
    __slots__ = ("v", "f", "children")
    def __init__(self):
        self.v, self.f, self.children = [None] * 3, [None] * 3, [None] * 4
    def vnum(self, vert):
        for i in range(3):
            if self.v[i] is vert:
                return i
        raise RuntimeError("vnum")
    def nextFace(self, v): return self.f[self.vnum(v)]
    def prevFace(self, v): return self.f[(self.vnum(v) + 2) % 3]
    def nextVert(self, v): return self.v[(self.vnum(v) + 1) % 3]
    def prevVert(self, v): return self.v[(self.vnum(v) + 2) % 3]
    def otherVert(self, v0, v1):
        for i in range(3):
            if self.v[i] is not v0 and self.v[i] is not v1:
                return self.v[i]
        raise RuntimeError("otherVert")


def valence(v):
    f = v.startFace
    if not v.boundary:
        nf = 1
        while True:
            f = f.nextFace(v)
            if f is v.startFace:
                return nf
            nf += 1
    nf = 1
    while True:
        f = f.nextFace(v)
        if f is None:
            break
        nf += 1
    f = v.startFace
    while True:
        f = f.prevFace(v)
        if f is None:
            break
        nf += 1
    return nf + 1


def oneRing(v):
    out = []
    if not v.boundary:
        face = v.startFace
        while True:
            out.append(face.nextVert(v).p)
            face = face.nextFace(v)
            if face is v.startFace:
                return out
    face = v.startFace
    while True:
        f2 = face.nextFace(v)
        if f2 is None:
            break
        face = f2
    out.append(face.nextVert(v).p)
    while True:
        out.append(face.prevVert(v).p)
        face = face.prevFace(v)
        if face is None:
            return out


def beta(n):
    return 3.0 / 16.0 if n == 3 else 3.0 / (8.0 * n)


def loopGamma(n):
    return 1.0 / (n + 3.0 / (8.0 * beta(n)))


def weightOneRing(v, b):
    ring = oneRing(v)
    n = valence(v)
    assert n == len(ring)
    s = 1 - n * b
    p = [s * v.p[0], s * v.p[1], s * v.p[2]]
    for r in ring:
        for k in range(3):
            p[k] += b * r[k]
    return tuple(p)


def weightBoundary(v, b):
    ring = oneRing(v)
    s = 1 - 2 * b
    p = [s * v.p[0], s * v.p[1], s * v.p[2]]
    for k in range(3):
        p[k] += b * ring[0][k]
    for k in range(3):
        p[k] += b * ring[-1][k]
    return tuple(p)


def loop_subdivide(nLevels, vi, P):
    seq = [0]
    def newv(p=(0.0, 0.0, 0.0)):
        seq[0] += 1
        return SDV(p, seq[0])
    vertices = [newv(p) for p in P]
    nFaces = len(vi) // 3
    faces = [SDF() for _ in range(nFaces)]
    for i in range(nFaces):
        for j in range(3):
            v = vertices[vi[3 * i + j]]
            faces[i].v[j] = v
            v.startFace = faces[i]
    edges = {}
    for f in faces:
        for e in range(3):
            a, b = f.v[e], f.v[(e + 1) % 3]
            key = (min(a.seq, b.seq), max(a.seq, b.seq))
            if key not in edges:
                edges[key] = (f, e)
            else:
                f0, e0 = edges.pop(key)
                f0.f[e0] = f
                f.f[e] = f0
    for v in vertices:
        f = v.startFace
        while True:
            f = f.nextFace(v)
            if f is None or f is v.startFace:
                break
        v.boundary = f is None
        if not v.boundary and valence(v) == 6:
            v.regular = True
        elif v.boundary and valence(v) == 4:
            v.regular = True
        else:
            v.regular = False
    f, v = faces, vertices
    for _ in range(nLevels):
        newFaces, newVertices = [], []
        for vertex in v:
            vertex.child = newv()
            vertex.child.regular = vertex.regular
            vertex.child.boundary = vertex.boundary
            newVertices.append(vertex.child)
        for face in f:
            for k in range(4):
                face.children[k] = SDF()
                newFaces.append(face.children[k])
        for vertex in v:
            if not vertex.boundary:
                if vertex.regular:
                    vertex.child.p = weightOneRing(vertex, 1.0 / 16.0)
                else:
                    vertex.child.p = weightOneRing(vertex, beta(valence(vertex)))
            else:
                vertex.child.p = weightBoundary(vertex, 1.0 / 8.0)
        edgeVerts = {}
        for face in f:
            for k in range(3):
                a, b = face.v[k], face.v[(k + 1) % 3]
                e0, e1 = (a, b) if a.seq < b.seq else (b, a)
                key = (e0.seq, e1.seq)
                vert = edgeVerts.get(key)
                if vert is None:
                    vert = newv()
                    newVertices.append(vert)
                    vert.regular = True
                    vert.boundary = face.f[k] is None
                    vert.startFace = face.children[3]
                    if vert.boundary:
                        p = [0.5 * e0.p[c] for c in range(3)]
                        for c in range(3):
                            p[c] += 0.5 * e1.p[c]
                    else:
                        o1 = face.otherVert(e0, e1).p
                        o2 = face.f[k].otherVert(e0, e1).p
                        p = [3.0 / 8.0 * e0.p[c] for c in range(3)]
                        for c in range(3):
                            p[c] += 3.0 / 8.0 * e1.p[c]
                        for c in range(3):
                            p[c] += 1.0 / 8.0 * o1[c]
                        for c in range(3):
                            p[c] += 1.0 / 8.0 * o2[c]
                    vert.p = tuple(p)
                    edgeVerts[key] = vert
        for vertex in v:
            vertNum = vertex.startFace.vnum(vertex)
            vertex.child.startFace = vertex.startFace.children[vertNum]
        for face in f:
            for j in range(3):
                face.children[3].f[j] = face.children[(j + 1) % 3]
                face.children[j].f[(j + 1) % 3] = face.children[3]
                f2 = face.f[j]
                face.children[j].f[j] = f2.children[f2.vnum(face.v[j])] if f2 is not None else None
                f2 = face.f[(j + 2) % 3]
                face.children[j].f[(j + 2) % 3] = (
                    f2.children[f2.vnum(face.v[j])] if f2 is not None else None)
        for face in f:
            for j in range(3):
                face.children[j].v[j] = face.v[j].child
                a, b = face.v[j], face.v[(j + 1) % 3]
                vert = edgeVerts[(min(a.seq, b.seq), max(a.seq, b.seq))]
                face.children[j].v[(j + 1) % 3] = vert
                face.children[(j + 1) % 3].v[j] = vert
                face.children[3].v[j] = vert
        f, v = newFaces, newVertices
    pLimit = []
    for x in v:
        if x.boundary:
            pLimit.append(weightBoundary(x, 1.0 / 5.0))
        else:
            pLimit.append(weightOneRing(x, loopGamma(valence(x))))
    index = {id(x): i for i, x in enumerate(v)}
    tris = [tuple(index[id(face.v[j])] for j in range(3)) for face in f]
    return pLimit, tris


# ---- the scene ----
SHAPEMETA = []


def read_scene(top):
    st = Stream(top)
    ctm = identity()
    gstack = []
    material = None
    area = False
    alpha_count = [0, 0]
    area_count = [0, 0]
    mat_defs = []
    eye = None
    pre_world = True
    shapes = []  # (kind, material name, world positions, triangles, area, alpha)
    kinds = {}
    while True:
        d = st.next()
        if d is None:
            break
        if d in ("Film", "Sampler", "Integrator", "Camera", "LightSource"):
            st.next(); params(st)
        elif d == "AreaLightSource":
            st.next(); params(st); area = True
        elif d == "Texture":
            st.next(); st.next(); st.next(); params(st)
        elif d == "Scale":
            s = [num(st.next()) for _ in range(3)]
            m = identity(); m[0][0], m[1][1], m[2][2] = s
            ctm = matmul(ctm, m)
        elif d == "Rotate":
            [num(st.next()) for _ in range(4)]
            assert pre_world or not shapes or True
            ctm = None  # geometry under a Rotate is not expected; poison
        elif d == "LookAt":
            v = [num(st.next()) for _ in range(9)]
            eye = v[:3]
            # pbrt: ctm = ctm * LookAt; the eye in world space is inverse(ctm) * 0. With a
            # pre-transform S that fixes the origin, inverse(S * L) * 0 = L^-1 * 0 = eye.
            assert ctm[0][3] == 0 and ctm[1][3] == 0 and ctm[2][3] == 0
        elif d == "Transform":
            assert st.next() == "["
            t = [num(st.next()) for _ in range(16)]
            assert st.next() == "]"
            ctm = [[t[4 * j + i] for j in range(4)] for i in range(4)]  # Transpose(SquareMatrix(t))
        elif d == "WorldBegin":
            ctm = identity(); pre_world = False
        elif d == "AttributeBegin":
            gstack.append((ctm, material, area))
        elif d == "AttributeEnd":
            ctm, material, area = gstack.pop()
        elif d == "ReverseOrientation":
            pass
        elif d == "MakeNamedMaterial":
            name = st.next()[1]
            p = params(st)
            assert name not in [m[0] for m in mat_defs]
            mat_defs.append((name, p["type"][1][0][1]))
        elif d == "NamedMaterial":
            material = st.next()[1]
        elif d == "Include":
            st.push_file(st.next()[1])
        elif d == "Shape":
            kind = st.next()[1]
            p = params(st)
            kinds[kind] = kinds.get(kind, 0) + 1
            alpha = "alpha" in p
            if kind == "plymesh":
                pos, tris = read_ply(os.path.join(st.dir, p["filename"][1][0][1]))
                pos = [(float(a), float(b), float(c)) for a, b, c in pos]
            elif kind == "trianglemesh":
                P = [num(x) for x in p["P"][1]]
                pos = [tuple(P[3 * i : 3 * i + 3]) for i in range(len(P) // 3)]
                idx = [int(x) for x in p["indices"][1]]
                tris = [tuple(idx[3 * i : 3 * i + 3]) for i in range(len(idx) // 3)]
            elif kind == "loopsubdiv":
                levels = int(p["levels"][1][0]) if "levels" in p else 3
                P = [num(x) for x in p["P"][1]]
                Pp = [tuple(P[3 * i : 3 * i + 3]) for i in range(len(P) // 3)]
                idx = [int(x) for x in p["indices"][1]]
                pos, tris = loop_subdivide(levels, idx, Pp)
            else:
                raise RuntimeError(kind)
            world = [xform(ctm, q) for q in pos]
            if area:
                area_count[0] += 1; area_count[1] += len(tris)
            if alpha:
                alpha_count[0] += 1; alpha_count[1] += len(tris)
            shapes.append((kind, material, world, tris))
            SHAPEMETA.append((kind, area, alpha))
        else:
            raise RuntimeError("directive " + repr(d))
    return shapes, mat_defs, eye, kinds, area_count, alpha_count


shapes, mat_defs, eye, kinds, area_count, alpha_count = read_scene(TOP)
mat_id = {n: 64 + i for i, (n, _) in enumerate(mat_defs)}
ntri = sum(len(s[3]) for s in shapes)
lo = [math.inf] * 3
hi = [-math.inf] * 3
lom = [math.inf] * 3
him = [-math.inf] * 3
for kind, m, world, tris in shapes:
    used = set(i for t in tris for i in t)
    for i in used:
        p = world[i]
        for k in range(3):
            s = p[k] * 40.0
            lo[k] = min(lo[k], s); hi[k] = max(hi[k], s)
            lom[k] = min(lom[k], p[k]); him[k] = max(him[k], p[k])
shift = [float(math.floor(lo[k]) - 2) for k in range(3)]
dom = [math.floor(hi[k] - shift[k]) + 2 for k in range(3)]


def tri_hash(items):
    h = hashlib.sha256()
    for v, m in items:
        h.update(struct.pack("<9dI", *v[0], *v[1], *v[2], m))
    return h.hexdigest()


def whole_items():
    for kind, m, world, tris in shapes:
        for t in tris:
            yield [tuple(world[i][k] * 40.0 - shift[k] for k in range(3)) for i in t], mat_id[m]


out = {
    "top": TOP, "triangles": ntri, "shapes": kinds, "materials": len(mat_defs), "eye": eye,
    "area_light": area_count, "alpha": alpha_count, "bounds_min_m": lom, "bounds_max_m": him,
    "shift": shift, "domain": dom, "whole_hash": tri_hash(whole_items()),
}
if MODE == "region":
    half = 32 * int(sys.argv[4])
    a = [math.floor(eye[0] * 40.0 - shift[0]), math.floor(eye[2] * 40.0 - shift[2])]
    lox, loz = a[0] - half, a[1] - half
    sx, sz = shift[0] + (lox - 1), shift[2] + (loz - 1)
    side = 2 * half + 2

    def touches(vals, lo_, hi_):
        l = max(math.ceil(min(vals)) - 1, lo_)
        h = min(math.floor(max(vals)), hi_)
        return l <= h

    kept = []
    keptmeta = []
    ylo, yhi = math.inf, -math.inf
    for kind, m, world, tris in shapes:
        for t in tris:
            xs = [world[i][0] * 40.0 - sx for i in t]
            zs = [world[i][2] * 40.0 - sz for i in t]
            if touches(xs, 1, side - 2) and touches(zs, 1, side - 2):
                ys = [world[i][1] * 40.0 - shift[1] for i in t]
                ylo = min(ylo, math.ceil(min(ys)) - 1)
                yhi = max(yhi, math.floor(max(ys)))
                kept.append(([world[i] for i in t], mat_id[m]))
    s2 = [sx, shift[1] + (ylo - 1), sz]
    out["region"] = {
        "anchor": a, "lo": [lox, ylo, loz], "shift": s2, "domain": [side, yhi - ylo + 3, side],
        "kept": len(kept),
        "hash": tri_hash(([tuple(p[k] * 40.0 - s2[k] for k in range(3)) for p in v], m)
                         for v, m in kept),
    }
DUMP = os.environ.get("DUMP")
if DUMP:
    with open(DUMP, "wb") as fh, open(DUMP + ".meta", "w") as fm:
        if MODE == "region":
            for v, m in kept:
                fh.write(struct.pack("<9dI", *[p[k] * 40.0 - s2[k] for p in v for k in range(3)], m))
            fm.write("region %d %d %d\n" % tuple(out["region"]["domain"]))
        else:
            n = 0
            for (kind, m, world, tris), meta in zip(shapes, SHAPEMETA):
                fm.write("shape %s %d %d %d %d\n" % (kind, int(meta[1]), int(meta[2]), n, len(tris)))
                for t in tris:
                    fh.write(struct.pack("<9dI", *[world[i][k] * 40.0 - shift[k] for i in t for k in range(3)], mat_id[m]))
                    n += 1
            fm.write("whole %d %d %d\n" % tuple(dom))
print(json.dumps(out, indent=1))
