#!/usr/bin/env python3
"""Diagnostic for record 0011 (B-REP-LIT): how much of a W-LIT scene's triangle area lies in an
axis-aligned plane exactly on a voxel face after placement.

Usage: python3 -I tools/m1/w-lit-planes.py ASSET_DIR [OFFSET]

ASSET_DIR is the directory `tools/m1/fetch-w-lit.sh` filled. The files are read as data (run
with -I; nothing in them is executed). For each scene the script recomputes the placement of
crates/vx-fixtures/src/voxelize.rs (q_k = 40 p_k - (floor(min 40 p_k) - 2), f64, translation-only
node transforms composed as the Rust reader does) and prints JSON: total triangle area (m^2),
the area of triangles whose three vertices share one q_k (axis-aligned), and the area of those
whose shared q_k is an integer (the plane is a voxel face: the closed-box voxel rule marks the
voxel layers on both sides of it, so a zero-thickness plane becomes 2 voxels thick). Standard
library only. The scenes' nodes must have translations only (checked).

OFFSET (0 or 0.5) is a placement offset in voxels on every axis, as `place_offset` in
voxelize.rs (q_k = 40 p_k - (floor(min 40 p_k) - 2 - OFFSET); `fixture_stats --offset`); with
it, each scene's output also names the offset. Without it the output is that of the first
version of this script (record 0011's w-lit-planes.json).
"""

import json
import math
import os
import struct
import sys

SCENES = [
    ("W-LIT-FORT", "modular_fort_01", "modular_fort_01_1k.gltf"),
    ("W-LIT-CLIFF", "coastal_cliff_04", "coastal_cliff_04_1k.gltf"),
    ("W-LIT-FACADE", "modular_urban_apartments_facade", "modular_urban_apartments_facade_1k.gltf"),
]


def triangles(path):
    with open(path, encoding="utf-8") as f:
        d = json.load(f)
    with open(os.path.join(os.path.dirname(path), d["buffers"][0]["uri"]), "rb") as f:
        data = f.read()
    acc, bvs = d["accessors"], d["bufferViews"]

    def read(ai):
        a = acc[ai]
        bv = bvs[a["bufferView"]]
        off = bv.get("byteOffset", 0) + a.get("byteOffset", 0)
        comps = {"SCALAR": 1, "VEC3": 3}[a["type"]]
        fmt = {5126: "f", 5123: "H", 5125: "I", 5121: "B"}[a["componentType"]]
        stride = bv.get("byteStride", struct.calcsize(fmt) * comps)
        return [struct.unpack_from("<" + fmt * comps, data, off + i * stride) for i in range(a["count"])]

    out = []
    roots = d["scenes"][d.get("scene", 0)]["nodes"]
    stack = [(n, (0.0, 0.0, 0.0)) for n in reversed(roots)]
    while stack:
        ni, t0 = stack.pop()
        n = d["nodes"][ni]
        assert not ({"matrix", "rotation", "scale"} & n.keys()), f"node {ni} is not translation-only"
        t = n.get("translation", [0.0, 0.0, 0.0])
        tw = tuple(t0[k] + t[k] for k in range(3))
        if "mesh" in n:
            for p in d["meshes"][n["mesh"]]["primitives"]:
                pos = [tuple(v[k] + tw[k] for k in range(3)) for v in read(p["attributes"]["POSITION"])]
                idx = [x[0] for x in read(p["indices"])]
                for k in range(0, len(idx), 3):
                    out.append((pos[idx[k]], pos[idx[k + 1]], pos[idx[k + 2]]))
        for c in reversed(n.get("children", [])):
            stack.append((c, tw))
    return out


def area(a, b, c):
    u = [b[i] - a[i] for i in range(3)]
    v = [c[i] - a[i] for i in range(3)]
    cr = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]]
    return 0.5 * math.sqrt(sum(x * x for x in cr))


def main():
    if len(sys.argv) not in (2, 3) or (len(sys.argv) == 3 and sys.argv[2] not in ("0", "0.5")):
        sys.stderr.write(__doc__)
        sys.exit(2)
    offset = float(sys.argv[2]) if len(sys.argv) == 3 else 0.0
    result = {}
    for name, asset, gltf in SCENES:
        tris = triangles(os.path.join(sys.argv[1], asset, gltf))
        lo = [min(p[k] * 40.0 for t in tris for p in t) for k in range(3)]
        shift = [math.floor(x) - 2.0 - offset for x in lo]
        total = aligned = on_face = 0.0
        for t in tris:
            a = area(*t)
            total += a
            q = [[p[k] * 40.0 - shift[k] for k in range(3)] for p in t]
            shared = [q[0][k] for k in range(3) if q[0][k] == q[1][k] == q[2][k]]
            if shared:
                aligned += a
                if any(s == math.floor(s) for s in shared):
                    on_face += a
        result[name] = {} if len(sys.argv) == 2 else {"placement_offset_voxels": [offset] * 3}
        result[name] |= {
            "triangles": len(tris),
            "shift_voxels": shift,
            "area_m2": round(total, 3),
            "axis_aligned_area_m2": round(aligned, 3),
            "on_voxel_face_area_m2": round(on_face, 3),
            "on_voxel_face_share": round(on_face / total, 4),
        }
    print(json.dumps(result, indent=2))


if __name__ == "__main__":
    main()
