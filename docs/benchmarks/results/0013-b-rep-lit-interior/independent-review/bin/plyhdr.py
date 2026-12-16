import sys, os, collections, struct
root = sys.argv[1]
variants = collections.Counter()
examples = {}
stats = collections.Counter()
for folder in ("bistro/geometry", "contemporary-bathroom/geometry"):
    d = os.path.join(root, folder)
    for name in sorted(os.listdir(d)):
        p = os.path.join(d, name)
        with open(p, "rb") as f:
            data = f.read()
        i = data.find(b"end_header\n")
        hdr = data[: i + len(b"end_header\n")]
        lines = hdr.decode("ascii").split("\n")
        # normalise counts
        norm = []
        nv = nf = None
        for l in lines:
            w = l.split()
            if w and w[0] == "element":
                norm.append("element %s N" % w[1])
                if w[1] == "vertex": nv = int(w[2])
                if w[1] == "face": nf = int(w[2])
            elif w and w[0] == "comment":
                norm.append("comment ...")
            else:
                norm.append(l)
        key = "|".join(norm)
        variants[(folder.split("/")[0], key)] += 1
        examples.setdefault((folder.split("/")[0], key), p)
        # body check: compute face arity distribution
        body = data[len(hdr):]
        stride = 0
        props = []
        inv = False
        for l in lines:
            w = l.split()
            if w[:2] == ["element", "vertex"]: inv = True; continue
            if w[:1] == ["element"]: inv = False
            if inv and w[:1] == ["property"]:
                stride += {"float": 4, "float32": 4, "double": 8, "uchar": 1, "int": 4}[w[1]]
        at = nv * stride
        ar = collections.Counter()
        degenerate = 0
        for k in range(nf):
            n = body[at]
            ar[n] += 1
            idx = struct.unpack_from("<%di" % n, body, at + 1)
            if len(set(idx)) < n: degenerate += 1
            at += 1 + 4 * n
        stats["files"] += 1
        stats["trailing_bytes_files"] += (at != len(body))
        for n, c in ar.items(): stats["arity_%d" % n] += c
        stats["degenerate_index_faces"] += degenerate
        stats["comments"] += sum(1 for l in lines if l.startswith("comment"))
for (folder, k), c in sorted(variants.items()):
    print(folder, c, k.replace("|", " / ").rstrip())
print(dict(stats))
