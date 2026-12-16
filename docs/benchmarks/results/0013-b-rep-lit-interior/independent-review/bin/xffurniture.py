# Mean column norm of the Transform in force at each Shape of three furniture materials in the
# Bistro's geometry.pbrt (review of B-0013). Reads text only; run with python3 -I <bistro dir>.
import sys, os, re, math, collections, json
s = open(os.path.join(sys.argv[1], "geometry.pbrt"), encoding="utf-8").read()
s = "\n".join(l.split("#", 1)[0] for l in s.split("\n"))
toks = re.findall(r'"[^"]*"|\[|\]|[^\s\[\]"]+', s)
i, ctm, mat, stack = 0, None, None, []
res = collections.defaultdict(collections.Counter)
while i < len(toks):
    t = toks[i]
    if t == "AttributeBegin":
        stack.append((ctm, mat))
    elif t == "AttributeEnd":
        ctm, mat = stack.pop()
    elif t == "Transform":
        v = [float(x) for x in toks[i + 2 : i + 18]]
        ctm = round(sum(math.sqrt(sum(v[4 * j + k] ** 2 for k in range(3))) for j in range(3)) / 3, 6)
        i += 18
        continue
    elif t == "NamedMaterial":
        mat = toks[i + 1].strip('"')
    elif t == "Shape" and mat in ("Paris_Table_Terrace", "Paris_Chair_01", "Vespa"):
        res[mat][str(ctm)] += 1
    i += 1
print(json.dumps({k: dict(v) for k, v in sorted(res.items())}))
