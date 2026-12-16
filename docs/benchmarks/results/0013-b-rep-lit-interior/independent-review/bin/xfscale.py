# Column norms (scale) of every Transform's linear part in the Bistro files the cafe scene reads.
# Reads text only; run with python3 -I <bistro dir>. Prints a histogram of the mean column norm
# (3 decimals) and the most frequent column norms (6 decimals).
import sys, os, re, json, collections, math
root = sys.argv[1]
hist = collections.Counter()
cols6 = collections.Counter()
aniso = 0
n = 0
dets = collections.Counter()
for f in ("bistro_cafe.pbrt", "geometry.pbrt", "materials.pbrt"):
    s = open(os.path.join(root, f), encoding="utf-8").read()
    s = "\n".join(l.split("#", 1)[0] for l in s.split("\n"))
    for m in re.finditer(r"\bTransform\s*\[([^\]]*)\]", s):
        t = [float(x) for x in m.group(1).split()]
        cols = [math.sqrt(sum(t[4 * j + i] ** 2 for i in range(3))) for j in range(3)]
        n += 1
        for c in cols:
            cols6[round(c, 6)] += 1
        hist[round(sum(cols) / 3, 3)] += 1
        if max(cols) - min(cols) > 1e-3 * max(cols):
            aniso += 1
print(json.dumps({"transforms": n, "non_uniform": aniso,
                  "mean_column_norm_histogram": sorted(hist.items(), key=lambda kv: -kv[1])[:8],
                  "column_norms": sum(cols6.values()),
                  "column_norm_6_decimals_top": cols6.most_common(3)}))
