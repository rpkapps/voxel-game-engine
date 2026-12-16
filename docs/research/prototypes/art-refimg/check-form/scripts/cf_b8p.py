#!/usr/bin/env python3
"""cf_b8p.py (check-form): independent recount of a dense u16 grid dump (written by the check's
dump variant of the prototype) under ADR 0020 §3-§4: voxels, surface voxels (6-neighbour, outside
the grid = empty), occupied 8^3 bricks (inline uniform / full mixed / partial), palette sizes,
B8P payload bytes (header 4 B; occ 64 B unless full; palette u16s padded to 4 B; index words),
chunk blobs (16 B header + 128 B masks + 4 B brick_ref + 4 B brick_id per brick, padded to 16 B,
then payloads each padded to 16 B), 8 B per non-empty chunk entry. Also per-material voxel
counts. Written from the ADR text, not from vx-voxel's code.
usage: cf_b8p.py DUMP_BASENAME [--json OUT]"""
import json
import sys
import numpy as np

base = sys.argv[1]
dx, dy, dz, ox, oy, oz = map(int, open(base + ".txt").read().split())
g = np.fromfile(base + ".u16", dtype="<u2").reshape(dy, dz, dx)  # idx = (y*dz + z)*dx + x
nz = g != 0
voxels = int(nz.sum())
# surface: any 6-neighbour empty (outside = empty)
p = np.pad(nz, 1, constant_values=False)
inner = p[1:-1, 1:-1, 1:-1]
allnb = (p[:-2, 1:-1, 1:-1] & p[2:, 1:-1, 1:-1] & p[1:-1, :-2, 1:-1] & p[1:-1, 2:, 1:-1]
         & p[1:-1, 1:-1, :-2] & p[1:-1, 1:-1, 2:])
surface = int((inner & ~allnb).sum())
del p, inner, allnb
# bricks: (by, 8, bz, 8, bx, 8) -> (by, bz, bx, 512)
B = g.reshape(dy // 8, 8, dz // 8, 8, dx // 8, 8).transpose(0, 2, 4, 1, 3, 5).reshape(dy // 8, dz // 8, dx // 8, 512)
occn = (B != 0).sum(-1)
S = np.sort(B, axis=-1)
# distinct non-zero materials per brick
d = (np.diff(S.astype(np.int32), axis=-1) != 0) & (S[..., 1:] != 0)
k = d.sum(-1) + (S[..., 0] != 0)
del S, d
full = occn == 512
nonempty = occn > 0
inline = full & (k == 1)
payload = nonempty & ~inline


def width(kk):
    return np.select([kk <= 1, kk <= 2, kk <= 4, kk <= 16, kk <= 256], [0, 1, 2, 4, 8], 16)


w = width(k)
pal_bytes = ((2 * k + 3) // 4) * 4
idx_bytes = ((occn * w + 31) // 32) * 4
pay = np.where(payload, 4 + np.where(full, 0, 64) + pal_bytes + idx_bytes, 0)
pay16 = ((pay + 15) // 16) * 16
# chunks: 8x8x8 bricks
cy, cz, cx = dy // 64, dz // 64, dx // 64
def ch(a):
    return a.reshape(cy, 8, cz, 8, cx, 8).transpose(0, 2, 4, 1, 3, 5).reshape(cy, cz, cx, 512)
ne_c = ch(nonempty); inl_c = ch(inline); pay16_c = ch(pay16)
P = ne_c.sum(-1)
# uniform chunk: all 512 bricks inline uniform with one material
mat_first = B[..., 0]
mf_c = ch(mat_first)
uni_chunk = (inl_c.sum(-1) == 512) & (mf_c.min(-1) == mf_c.max(-1))
node = (P > 0) & ~uni_chunk
hdr = 16 + 128 + ((8 * P + 15) // 16) * 16
blob = np.where(node, hdr + pay16_c.sum(-1), 0)
mats, cnts = np.unique(g[nz], return_counts=True)
hist = [int(((k == i) & payload).sum()) for i in (1, 2, 3, 4)] + [int(((k >= 5) & (k <= 16) & payload).sum()), int(((k > 16) & payload).sum())]
res = {
    "dump": base.split("/")[-1], "dims_xyz": [dx, dy, dz], "voxels": voxels, "surface_voxels": surface,
    "bricks_occupied": int(nonempty.sum()), "bricks_full_uniform_inline": int(inline.sum()),
    "bricks_full_mixed": int((full & payload).sum()), "bricks_partial": int((nonempty & ~full).sum()),
    "palette_hist_1_2_3_4_5to16_17plus": hist,
    "payload_bytes_unpadded": int(pay.sum()), "chunks_node": int(node.sum()), "chunks_uniform": int(uni_chunk.sum()),
    "blob_bytes": int(blob.sum()), "total_bytes": int(blob.sum() + 8 * (node.sum() + uni_chunk.sum())),
    "material_voxels": {int(m): int(c) for m, c in zip(mats, cnts)},
}
res["bytes_per_surface_voxel"] = res["total_bytes"] / max(surface, 1)
s = json.dumps(res)
print(s)
if len(sys.argv) > 3 and sys.argv[2] == "--json":
    open(sys.argv[3], "w").write(s + "\n")
