# Local check of the solidified boxes: an interior voxel (solid, not shell) must never be
# 6-adjacent to an empty voxel (empty voxels are the outside, connected to the seed), and all
# interior voxels carry one material.
import sys, struct, os, json
boxes = [[int(x) for x in l.split()] for l in open(sys.argv[1]) if l.strip()]
d = sys.argv[2]
out = []
for i, b in enumerate(boxes):
    nx, ny, nz = b[3:]
    n = nx * ny * nz
    sh = struct.unpack("<%dH" % n, open(os.path.join(d, "box-%d-shell.u16" % i), "rb").read())
    so = struct.unpack("<%dH" % n, open(os.path.join(d, "box-%d-solid.u16" % i), "rb").read())
    idx = lambda x, y, z: x + nx * (y + ny * z)
    interior, empty, bad, shell_changed, mats = 0, 0, 0, 0, set()
    for z in range(nz):
        for y in range(ny):
            for x in range(nx):
                k = idx(x, y, z)
                if sh[k] and so[k] != sh[k]:
                    shell_changed += 1
                if so[k] == 0:
                    empty += 1
                elif sh[k] == 0:
                    interior += 1
                    mats.add(so[k])
                    for dx, dy, dz in ((1,0,0),(-1,0,0),(0,1,0),(0,-1,0),(0,0,1),(0,0,-1)):
                        a, c, e = x + dx, y + dy, z + dz
                        if 0 <= a < nx and 0 <= c < ny and 0 <= e < nz and so[idx(a, c, e)] == 0:
                            bad += 1
    out.append({"box": b, "interior": interior, "empty": empty, "interior_next_to_empty": bad,
                "shell_voxels_changed": shell_changed, "interior_materials": sorted(mats)})
print(json.dumps(out))
sys.exit(1 if any(r["interior_next_to_empty"] or r["shell_voxels_changed"] for r in out) else 0)
