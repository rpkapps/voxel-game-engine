#!/usr/bin/env python3
"""cf_mem.py (check-form): independent recomputation of the prototype's memory shares from
counts.json, with R derived from ADR 0020 §12's formula (not copied)."""
import json, math, sys
c = {r["label"]: r["counts"] for r in json.load(open(sys.argv[1]))}
vfov = math.radians(60); res_y = 1440
VR = [0.60e9, 1.60e9, 5.0e9]; RAM = [0.6e9, 1.5e9, 4.0e9]
for t, q in enumerate([2.0, 1.0, 0.5]):
    th = vfov / res_y
    d = [0.025 * 2 ** k / (q * th) for k in range(4)]
    R = math.ceil(d[1] / 1.6) + 1 + 1
    side = [(2 * R + 1) * 1.6 * 2 ** k for k in range(3)]
    n = [200 * s * s / 1e4 for s in side]
    print(["LOW", "MID", "HIGH"][t], f"d0 {d[0]:.2f} R {R} ring0 side {side[0]:.1f} m trees {[round(x) for x in n]}")
    for v in ["T0", "T1", "T2"]:
        m0 = sum(c[f"{v}_p{i}"]["total_bytes"] for i in range(3)) / 3
        b = [m0, c[f"{v}_p0_lod1"]["total_bytes"], c[f"{v}_p0_lod2"]["total_bytes"]]
        by = [n[k] * b[k] for k in range(3)]
        print(f"  {v}: ring0 {by[0]/1e6:.1f} MB ({100*by[0]/VR[t]:.1f}% VRAM; {100*by[0]/RAM[t]:.1f}% RAM); rings0-2 {sum(by)/1e6:.1f} MB ({100*sum(by)/VR[t]:.1f}% VRAM); per column at 200/ha {200*m0/16e6:.2f} B")
