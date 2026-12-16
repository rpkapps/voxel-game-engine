# Unit survey of the Bistro (fix stage of B-0013, RV1). Std-only; run with python3 -I.
# Reads bistro/geometry.pbrt (text) and the PLY files it names (binary little-endian, float x y z
# first), never writes into the source. Usage: unitsurvey.py <bistro dir> <out.json>
import sys, os, re, math, json, struct, collections
root, out = sys.argv[1], sys.argv[2]
lines = open(os.path.join(root, "geometry.pbrt"), encoding="utf-8").read().split("\n")
# Tokens with the last comment seen before each token (object names are in comments).
toks = []
for ln in lines:
    code, _, com = ln.partition("#")
    for t in re.findall(r'"[^"]*"|\[|\]|[^\s\[\]"]+', code):
        toks.append(t)
    if com.strip():
        toks.append(("#", com.strip()))
def ply_xyz(path):
    d = open(path, "rb").read()
    end = d.index(b"end_header\n") + len(b"end_header\n")
    hdr = d[:end].decode("ascii").split("\n")
    assert hdr[1] == "format binary_little_endian 1.0", hdr[1]
    nv, props, inv = 0, [], False
    for h in hdr:
        w = h.split()
        if w[:2] == ["element", "vertex"]:
            nv, inv = int(w[2]), True
        elif w[:1] == ["element"]:
            inv = False
        elif w[:1] == ["property"] and inv:
            assert w[1] == "float", h
            props.append(w[2])
    assert props[:3] == ["x", "y", "z"], props
    st = 4 * len(props)
    lo, hi = [math.inf] * 3, [-math.inf] * 3
    for i in range(nv):
        p = struct.unpack_from("<3f", d, end + i * st)
        for k in range(3):
            lo[k], hi[k] = min(lo[k], p[k]), max(hi[k], p[k])
    return lo, hi
stack, ctm, mat, name = [], None, None, None
shapes = []
i = 0
while i < len(toks):
    t = toks[i]
    if isinstance(t, tuple):
        name = t[1]
    elif t == "AttributeBegin":
        stack.append((ctm, mat))
    elif t == "AttributeEnd":
        ctm, mat = stack.pop()
    elif t == "Transform":
        assert toks[i + 1] == "[" and toks[i + 18] == "]"
        ctm = [float(x) for x in toks[i + 2 : i + 18]]
        i += 19
        continue
    elif t in ("Rotate", "Scale", "Translate", "ConcatTransform", "ObjectBegin", "ObjectInstance"):
        raise SystemExit("unexpected " + t)
    elif t == "NamedMaterial":
        mat = toks[i + 1].strip('"')
    elif t == "Shape":
        kind = toks[i + 1].strip('"')
        j, params = i + 2, {}
        while j < len(toks) and isinstance(toks[j], str) and toks[j].startswith('"'):
            key = toks[j].strip('"')
            j += 1
            if toks[j] == "[":
                k = toks.index("]", j)
                vals = [v for v in toks[j + 1 : k] if isinstance(v, str)]
                j = k + 1
            else:
                vals = [toks[j]]
                j += 1
            params[key] = vals
        if kind == "plymesh":
            lo, hi = ply_xyz(os.path.join(root, params["string filename"][0].strip('"')))
        else:
            P = [float(v) for v in params["point3 P"]]
            lo = [min(P[k::3]) for k in range(3)]
            hi = [max(P[k::3]) for k in range(3)]
        cols = [math.sqrt(sum(ctm[4 * c + r] ** 2 for r in range(3))) for c in range(3)] if ctm else [1.0] * 3
        shapes.append({"kind": kind, "material": mat, "name": name, "scale": [round(c, 6) for c in cols],
                       "local_extent": [round(hi[k] - lo[k], 3) for k in range(3)]})
        i = j
        continue
    i += 1
by_kind = collections.defaultdict(collections.Counter)
for s in shapes:
    sc = s["scale"]
    key = f"{sc[0]:.6f}" if max(sc) - min(sc) < 1e-6 else "non-uniform"
    by_kind[s["kind"]][key] += 1
pick = collections.defaultdict(list)
for s in shapes:
    for m in ("Paris_Table_Terrace", "Paris_Chair_01", "Vespa", "MASTER_Doors", "MASTER_Bistro_Main_Door"):
        if s["material"] == m:
            pick[m].append((s["local_extent"], s["scale"][0]))
summary = {}
for m, v in sorted(pick.items()):
    ys = sorted(e[0][1] for e in v)
    summary[m] = {"shapes": len(v), "local_dy_median": ys[len(ys) // 2], "local_dy_min": ys[0],
                  "local_dy_max": ys[-1], "scales": sorted(collections.Counter(e[1] for e in v).items())}
res = {"shapes": len(shapes), "ctm_scale_by_shape_kind": {k: sorted(v.items()) for k, v in sorted(by_kind.items())},
       "furniture_local": summary}
json.dump(res, open(out, "w"), indent=1)
print(json.dumps(res, indent=1))
