# Planar skin over a solid, along the surface normal; lateral directions uniform, so each
# parent sees 4 children per child layer. Rule (ADR 0020 s9): occupied iff >= 2 of 8 children
# non-empty; material = most frequent among non-empty children; tie -> smallest id.
AIR = 0
def parent(children):  # list of 8 ids
    occ = [c for c in children if c != AIR]
    if len(occ) < 2:
        return AIR
    counts = {}
    for c in occ:
        counts[c] = counts.get(c, 0) + 1
    best = max(counts.values())
    return min(c for c, n in counts.items() if n == best)
def down(col):  # 1D column of layers -> parent layers
    return [parent([col[2*i]]*4 + [col[2*i+1]]*4) for i in range(len(col)//2)]
def surface(col):
    for m in col:
        if m != AIR:
            return m
    return AIR
for skin_id, core_id, label in ((2, 1, "core id < skin id"), (1, 2, "skin id < core id")):
    for t in (1, 2, 3, 4):
        res = {}
        for k in (1, 2, 3):
            outs = set()
            for off in range(2**k):
                col = [AIR]*(8+off) + [skin_id]*t + [core_id]*64
                col = col[:64]
                c = col
                for _ in range(k):
                    c = down(c)
                outs.add('skin' if surface(c) == skin_id else 'CORE')
            res[k] = '/'.join(sorted(outs))
        print(label, 'skin', t, 'voxels:', ', '.join(f'LOD{k} {v}' for k, v in res.items()))
