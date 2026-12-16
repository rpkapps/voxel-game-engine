"""sil_ours.py OUT_DIR: runs the R-OI form study's silhouette.py (unchanged, v2.0) on OUR tree
renders, with the AOV mask written by the prototype (255 foliage, 0 sky, 128 other), at radii
D/64, D/32, D/16 where D is the projected mean lobe diameter in pixels. Writes
OUT_DIR/sil/<render>.json, <render>_overlay.png and OUT_DIR/sil/summary.json.
Run: python3 -I scripts/sil_ours.py out
"""
import hashlib
import json
import math
import os
import subprocess
import sys

SIL = "/tmp/claude-0/s/285910156668/scratchpad/refimg/form/silhouette.py"
SIL_SHA = "6a658152a5db260ecbf90aa69d3d5caae245f08c044486633704cacf5a63860b"
RADII = "0.015625,0.03125,0.0625"


def main():
    out = sys.argv[1]
    sha = hashlib.sha256(open(SIL, "rb").read()).hexdigest()
    assert sha == SIL_SHA, f"silhouette.py changed: {sha}"
    renders = json.load(open(os.path.join(out, "renders.json")))
    gens = {g["label"]: g for g in json.load(open(os.path.join(out, "generators.json")))}
    os.makedirs(os.path.join(out, "sil"), exist_ok=True)
    rows = []
    for r in renders:
        name = r["name"]
        if not name.startswith("tree_"):
            continue
        lod = r["lod"]
        w, h = r["size"]
        th = 2 * math.tan(math.radians(r["vfov_deg"]) / 2) / h
        # Projected mean lobe diameter at the distance from the eye to the canopy centre
        # (0, canopy mid-height, 0) relative to the trunk base (the anchor of tree renders).
        g = gens[name.split("_")[1]]
        lobe_d_m = g["lobe_diameter_m_mean_sd"][0]
        cy = 0.5 * (g["canopy_y_m"][0] + g["canopy_y_m"][1])
        e = r["eye_m_rel_anchor"]
        dist = math.sqrt(e[0] ** 2 + (e[1] - cy) ** 2 + e[2] ** 2)
        d_px = lobe_d_m / (dist * th)
        js = os.path.join(out, "sil", name + ".json")
        ov = os.path.join(out, "sil", name + "_overlay.png")
        cmd = [sys.executable, "-I", SIL, os.path.join(out, name + ".png"), "--roi", "0", "0", str(w), str(h),
               "--mask", os.path.join(out, name + "_mask.png"), "--ref-length", f"{d_px:.3f}", "--radii", RADII,
               "--label", name, "--json", js, "--overlay", ov]
        subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL)
        res = json.load(open(js))
        row = {"render": name, "lod": lod, "D_px": round(d_px, 2), "eye_to_canopy_centre_m": round(dist, 3), "px_per_voxel_at_canopy_centre": round(r["voxel_m"] / (dist * th), 3),
               "command": " ".join(cmd[1:]),
               "radii": [{k: x[k] for k in ("frac", "px", "E_oc", "E_open", "E_close", "L0_px", "L_oc_px", "window_cells", "pixel_limited")} for x in res["radii"]],
               "band_excess_oc": res.get("band_excess_oc"), "box": res.get("box", {}).get("dimension"),
               "classes": res.get("classes")}
        rows.append(row)
        print(name, "D", round(d_px, 1), [(round(x["px"], 2), round(x["E_oc"], 3)) for x in res["radii"]])
    json.dump({"silhouette_sha256": sha, "radii": RADII, "rows": rows}, open(os.path.join(out, "sil", "summary.json"), "w"), indent=1)


if __name__ == "__main__":
    main()
