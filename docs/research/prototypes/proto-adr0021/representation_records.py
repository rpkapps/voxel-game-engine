"""Kept REPRESENTATION records produced when a carve converts Uniform chunks to Node
(ADR 0021 draft section 5 step 3: every non-empty, unchanged brick of a chunk that went
Uniform -> Node gets a `Kept` record, 28 B [MEAS ADR 0021 sizes]).

A long horizontal tunnel (the middle of a capsule along x, ADR 0020 section 7 membership with
Q8 centres) through solid single-material ground made of Uniform chunks. The cross-section is
constant along x, so per chunk the counts follow from the 2-D (y, z) section.
Output: changed, retired and REPRESENTATION bricks per chunk-length of tunnel, and the
REPRESENTATION bytes per tick when the tick changes 2,133 bricks (the draft's DE-3 rate).
"""
import math

CH = 64      # voxels per chunk edge
BR = 8       # voxels per brick edge


def section(r_vox, cy, cz):
    """Voxels (y, z) inside a cylinder of radius r (voxels) around axis (cy, cz) (voxel units),
    with ADR 0020's test |q - c|^2 <= r^2 on Q8 centres q = 256p + 128."""
    R = r_vox * 256
    cyq, czq = int(cy * 256), int(cz * 256)
    inside = set()
    lo_y, hi_y = int(math.floor(cy - r_vox)) - 1, int(math.ceil(cy + r_vox)) + 1
    lo_z, hi_z = int(math.floor(cz - r_vox)) - 1, int(math.ceil(cz + r_vox)) + 1
    for y in range(lo_y, hi_y + 1):
        qy = 256 * y + 128 - cyq
        for z in range(lo_z, hi_z + 1):
            qz = 256 * z + 128 - czq
            if qy * qy + qz * qz <= R * R:
                inside.add((y, z))
    return inside


def per_chunk_length(r_vox, cy, cz):
    ins = section(r_vox, cy, cz)
    # per (brick y, brick z): number of section voxels inside
    cnt = {}
    for y, z in ins:
        k = (y // BR, z // BR)
        cnt[k] = cnt.get(k, 0) + 1
    # chunks touched in the section
    chunks = {(by * BR // CH, bz * BR // CH) for by, bz in cnt}
    changed = retired = 0
    for (by, bz), n in cnt.items():
        if n == BR * BR:
            retired += 1
        else:
            changed += 1
    bricks_x = CH // BR                      # 8 bricks along x per chunk length
    changed *= bricks_x
    retired *= bricks_x
    total = len(chunks) * 512
    repr_ = total - changed - retired        # every chunk in the section converts (Uniform -> Node)
    return len(chunks), changed, retired, repr_


if __name__ == "__main__":
    print("%-16s %-7s %-8s %-8s %-8s %-10s %s" % ("tunnel radius", "chunks", "changed", "retired",
                                                "REPR", "REPR/chg", "REPR bytes per tick at 2,133 changed bricks"))
    for name, r in (("0.1 m (4 vox)", 4), ("0.25 m (10 vox)", 10), ("0.5 m (20 vox)", 20),
                    ("1 m (40 vox)", 40)):
        # axis placed inside one chunk row, off brick boundaries (a generic position)
        nch, chg, ret, rep = per_chunk_length(r, 64 * 3 + 21.3, 64 * 5 + 37.7)
        ratio = rep / chg
        print("%-16s %-7d %-8d %-8d %-8d %-10.1f %.2f MB" % (name, nch, chg, ret, rep, ratio,
                                                         2133 * ratio * 28 / 1e6))
