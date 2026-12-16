#!/usr/bin/env python3
"""cf_conv.py (check-form): recompute every element's metres, DH, LOD voxels and d_max in the form
study's results.json from its px values with ADR 0023 rev 3 §4's arithmetic
(theta = 2 tan 30 deg / H, H = 720/1080/1440; d_max = s / (8 theta); voxel 0.025 * 2^k m),
and the plane scales stated in the report (facade 2.1/128.5; ridge x1.13; ref4 0.756/34)."""
import json, math, sys
r = json.load(open(sys.argv[1]))
scale = {"facade": 2.1 / 128.5}
scale["ridge"] = scale["facade"] * 1.13
scale["ref4"] = 0.756 / 34
th = {t: 2 * math.tan(math.radians(30)) / H for t, H in (("LOW", 720), ("MID", 1080), ("HIGH", 1440))}
print("theta mrad", {k: round(v * 1e3, 3) for k, v in th.items()})
bad = 0; n = 0
for e in r["elements"]:
    px = e["px"]
    if e.get("m") is None or e["m"] in ("-", None) or not isinstance(e["m"], list):
        continue
    pl = e["plane"]
    s = scale["ridge"] if pl.startswith("ridge") else scale["ref4"] if pl.startswith("parapet") else scale["facade"]
    m = [p * s for p in px]
    n += 1
    def chk(name, got, want, tol):
        global bad
        for g, w in zip(got, want):
            if abs(g - w) > max(tol * abs(w), 0.051 if abs(g) < 100 else 0.51):
                print(f"MISMATCH {e['id']} {name}: report {got} recomputed {[round(x, 3) for x in want]}"); bad += 1; return
    chk("m", e["m"], m, 0.002)
    for k, key in enumerate(["LOD0", "LOD1", "LOD2"]):
        chk(key, e["voxels"][key], [x / (0.025 * 2 ** k) for x in m], 0.01)
    for t in th:
        chk("dmax " + t, e["d_max_m"][t], [x / (8 * th[t]) for x in m], 0.01)
    if e.get("DH") and isinstance(e["DH"], list):
        chk("DH", e["DH"], [p * s / 2.1 for p in px], 0.01)
print(f"checked {n} elements with metres; mismatches {bad}")
