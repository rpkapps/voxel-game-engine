# Mesh-local extents (PLY coordinates, before the Transform) of selected Bistro shapes, and the
# world height (y extent after the Transform). Std-only; python3 -I <bistro dir> <names,...>.
import sys, os, re, math, struct, json
root, names = sys.argv[1], sys.argv[2].split(",")
s = open(os.path.join(root, "geometry.pbrt"), encoding="utf-8").read()
s = "\n".join(l.split("#", 1)[0] for l in s.split("\n"))
toks = re.findall(r'"[^"]*"|\[|\]|[^\s\[\]"]+', s)
def ply(path):
    d = open(path, "rb").read()
    end = d.index(b"end_header\n") + 11
    hdr = d[:end].decode("ascii").split("\n")
    nv = int([h for h in hdr if h.startswith("element vertex")][0].split()[2])
    props = []
    inv = False
    for h in hdr:
        w = h.split()
        if w[:2] == ["element", "vertex"]: inv = True
        elif w[:1] == ["element"]: inv = False
        elif w[:1] == ["property"] and inv: props.append(w[2])
    st = 4 * len(props)
    return [struct.unpack_from("<3f", d, end + i * st) for i in range(nv)]
i, ctm, mat, stack, out = 0, None, None, [], []
while i < len(toks):
    t = toks[i]
    if t == "AttributeBegin": stack.append((ctm, mat))
    elif t == "AttributeEnd": ctm, mat = stack.pop()
    elif t == "Transform":
        ctm = [float(x) for x in toks[i + 2:i + 18]]; i += 19; continue
    elif t == "NamedMaterial": mat = toks[i + 1].strip('"')
    elif t == "Shape" and mat in names and toks[i + 1] == '"plymesh"':
        f = toks[i + 3].strip('"')
        P = ply(os.path.join(root, f))
        lo = [min(p[k] for p in P) for k in range(3)]; hi = [max(p[k] for p in P) for k in range(3)]
        wy = [sum(ctm[4 * c + 1] * p[c] for c in range(3)) + ctm[13] for p in P]
        sc = [math.sqrt(sum(ctm[4 * c + r] ** 2 for r in range(3))) for c in range(3)]
        out.append({"material": mat, "file": f, "local_extent": [round(hi[k] - lo[k], 2) for k in range(3)],
                    "scale": [round(x, 6) for x in sc], "world_dy": round(max(wy) - min(wy), 4)})
    i += 1
for o in out[:40]: print(json.dumps(o))
