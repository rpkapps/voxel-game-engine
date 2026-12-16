"""lobe_apparent.py LOBES_JSON RENDERS_JSON OUT_JSON: apparent (projected) diameter of each
canopy lobe in the silhouette views, from the lobe centres and nominal radii the prototype writes
with --lobes-json (independent-check correction CF-9, 2026-12-16). Pinhole camera as in
render.rs: eye relative to the trunk base from renders.json, yaw 0 and pitch 0 (looks along +z),
vertical FOV and rows from renders.json. Each lobe is the nominal sphere (the generator displaces
its surface by up to +-7 % with smooth noise, NOISE_AMP in tree.rs, so a real lobe's outline is
within about +-7 % of the sphere's). The sphere is sampled densely; its projected extent along
image x and y is reported in px, with the eye-to-centre depth.
Run: python3 -I scripts/lobe_apparent.py out/fix/r540/lobes.json out/fix/r540/renders.json out/fix/lobe_apparent.json
"""
import json
import math
import sys

import numpy as np


def main():
    lobes = {r["label"]: r["lobes"] for r in json.load(open(sys.argv[1]))}
    renders = [r for r in json.load(open(sys.argv[2])) if "_sil_lod0" in r["name"]]
    # unit sphere samples (Fibonacci lattice)
    n = 200000
    i = np.arange(n) + 0.5
    phi = np.arccos(1 - 2 * i / n)
    th = math.pi * (1 + 5 ** 0.5) * i
    U = np.stack([np.cos(th) * np.sin(phi), np.cos(phi), np.sin(th) * np.sin(phi)], 1)
    out = []
    for r in renders:
        label = r["name"].split("_")[1]
        assert r["yaw_deg"] == 0 and r["pitch_deg"] == 0
        w, h = r["size"]
        f = (h / 2) / math.tan(math.radians(r["vfov_deg"]) / 2)
        eye = np.array(r["eye_m_rel_anchor"], float)
        rows = []
        for k, l in enumerate(lobes[label]):
            c = np.array(l["centre_m_rel_trunk_base"], float) - eye
            P = c + l["radius_m"] * U
            x = f * P[:, 0] / P[:, 2]
            y = f * P[:, 1] / P[:, 2]
            rows.append({"lobe": k, "centre_depth_m": round(float(c[2]), 3), "radius_m": l["radius_m"],
                         "apparent_width_px": round(float(x.max() - x.min()), 1), "apparent_height_px": round(float(y.max() - y.min()), 1),
                         "small_angle_D_px": round(f * 2 * l["radius_m"] / float(np.linalg.norm(c)), 1)})
        wd = [x["apparent_width_px"] for x in rows] + [x["apparent_height_px"] for x in rows]
        out.append({"render": r["name"], "rows_px": h, "focal_px": round(f, 3), "nominal_D_px_at_canopy_centre": r["extra"]["lobe_D_px_target"],
                    "lobes": rows, "apparent_px_min_max": [min(wd), max(wd)]})
        print(r["name"], "nominal", r["extra"]["lobe_D_px_target"], "apparent", min(wd), "-", max(wd),
              [(x["centre_depth_m"], x["apparent_width_px"]) for x in rows])
    json.dump(out, open(sys.argv[3], "w"), indent=1)


if __name__ == "__main__":
    main()
