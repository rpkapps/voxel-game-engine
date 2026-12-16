"""memory.py OUT_DIR: arithmetic on out/counts.json (no new measurement). Writes OUT_DIR/memory.json.

Per tree = mean over the three placements (p0, p1, p2) of total_bytes (chunk blobs + 8-B entries),
each tree counted alone in its own chunks. Density, ring geometry and pools are inputs stated below.
Residency model: ADR 0020 §12 / vx-lod (snapshot e02129e) Full rings: ring k is the cube
[c_k - R, c_k + R]^3 of LOD-k chunks (side 1.6 m * 2^k), R = D + h + 1, with vx-lod's PROVISIONAL
presets (vfov 60 deg, res_y 1440, q = 2 / 1 / 0.5, h = 1): R = 24 / 45 / 88. Every ring holds its
whole cube (parents stay resident under finer rings), so trees in ring k = density x footprint.
Also reported, for comparison only: a disc of radius d_0 (ADR 0007's "LOD0 hand-off").
GB = 1e9 bytes (ARCHITECTURE §8.3 does not say; 2^30 would lower every share by 6.9%).
Run: python3 -I scripts/memory.py out
"""
import json
import math
import os
import sys

DENSITY = 200.0  # trees per hectare [ASSUMPTION]; 50 /ha also reported
DENSITIES = [50.0, 200.0]
R0 = {"01/05": [17.2, 34.4, 68.8], "02": [7.8, 23.4, 31.2]}  # d_0 disc radius, LOW/MID/HIGH (comparison)
RING_R = [24, 45, 88]  # vx-lod PROVISIONAL_LOW/MID/HIGH, h = 1 (README: (2R+1)^3 = 117,649 / 753,571 / 5,545,233)
VRAM_GEOM = [0.60e9, 1.60e9, 5.0e9]  # VRAM "World geometry and materials"
RAM_NEAR = [0.6e9, 1.5e9, 4.0e9]  # RAM "World near field and journal"
COLUMN_M2 = 0.025 * 0.025
HA_M2 = 10000.0


def main():
    out = sys.argv[1]
    c = {r["label"]: r for r in json.load(open(os.path.join(out, "counts.json")))}
    res = {"inputs": {"density_per_ha": DENSITIES, "lod0_radius_m": R0, "vram_geom_bytes": VRAM_GEOM,
                      "ram_near_bytes": RAM_NEAR, "GB": 1e9}, "variants": {}}
    for v in ["T0", "T1", "T2", "ROOF", "WALL"]:
        b0 = [c[f"{v}_p{i}"]["counts"]["total_bytes"] for i in range(3)]
        mean0 = sum(b0) / 3.0
        b1 = c[f"{v}_p0_lod1"]["counts"]["total_bytes"]
        b2 = c[f"{v}_p0_lod2"]["counts"]["total_bytes"]
        row = {"lod0_bytes_p0_p1_p2": b0, "lod0_bytes_mean": mean0, "lod1_bytes_p0": b1, "lod2_bytes_p0": b2,
               "lod1_over_lod0": b1 / b0[0], "lod2_over_lod0": b2 / b0[0]}
        if v.startswith("T"):
            row["per_100_trees_lod0_bytes"] = 100 * mean0
            per_ha = {}
            for d in DENSITIES:
                per_ha[str(d)] = {"bytes_per_ha_lod0": d * mean0,
                                  "bytes_per_2.5cm_column": d * mean0 / (HA_M2 / COLUMN_M2)}
            row["per_ha"] = per_ha
            shares = {}
            for conv, radii in R0.items():
                tiers = []
                for t, r in enumerate(radii):
                    area_ha = math.pi * r * r / HA_M2
                    n0 = DENSITY * area_ha
                    ring0 = n0 * mean0
                    ring01 = ring0 + 3 * n0 * b1
                    ring012 = ring01 + 12 * n0 * b2
                    tiers.append({"tier": ["LOW", "MID", "HIGH"][t], "r0_m": r, "trees_in_lod0_disc": n0,
                                  "ring0_bytes": ring0, "ring0_share_vram_geom": ring0 / VRAM_GEOM[t],
                                  "ring0_share_ram_near": ring0 / RAM_NEAR[t],
                                  "trees_rings_0_2": 16 * n0,
                                  "rings_0_2_bytes": ring012,
                                  "rings_0_2_share_vram_geom": ring012 / VRAM_GEOM[t]})
                shares[conv] = tiers
            row["at_200_per_ha_disc_d0"] = shares
            rings = []
            for t, R in enumerate(RING_R):
                side = [(2 * R + 1) * 1.6 * (1 << k) for k in range(3)]
                area_ha = [x * x / HA_M2 for x in side]
                n = [DENSITY * a for a in area_ha]
                by = [n[0] * mean0, n[1] * b1, n[2] * b2]
                rings.append({"tier": ["LOW", "MID", "HIGH"][t], "R_chunks": R, "ring_side_m": side,
                              "ring_area_ha": area_ha, "trees": n, "bytes": by,
                              "ring0_share_vram_geom": by[0] / VRAM_GEOM[t],
                              "ring0_share_ram_near": by[0] / RAM_NEAR[t],
                              "rings_0_2_bytes": sum(by), "rings_0_2_share_vram_geom": sum(by) / VRAM_GEOM[t]})
            row["at_200_per_ha_vxlod_rings"] = rings
        res["variants"][v] = row
    json.dump(res, open(os.path.join(out, "memory.json"), "w"), indent=1, sort_keys=True)
    for v, row in res["variants"].items():
        print(v, "LOD0 mean %.0f B" % row["lod0_bytes_mean"], "LOD1 %d" % row["lod1_bytes_p0"],
              "LOD2 %d" % row["lod2_bytes_p0"], "ratios %.3f %.3f" % (row["lod1_over_lod0"], row["lod2_over_lod0"]))
        if "per_ha" in row:
            for d, x in row["per_ha"].items():
                print("   %s/ha: %.1f MB/ha, %.2f B per column" % (d, x["bytes_per_ha_lod0"] / 1e6, x["bytes_per_2.5cm_column"]))
            for t in row["at_200_per_ha_vxlod_rings"]:
                print("   vx-lod %s R=%d: ring sides %s m; trees %s; MB %s; ring0 %.1f%% VRAM geom, %.1f%% RAM near; rings0-2 %.1f MB = %.1f%% VRAM geom" % (
                    t["tier"], t["R_chunks"], [round(x, 1) for x in t["ring_side_m"]], [round(x) for x in t["trees"]],
                    [round(x / 1e6, 1) for x in t["bytes"]], 100 * t["ring0_share_vram_geom"], 100 * t["ring0_share_ram_near"],
                    t["rings_0_2_bytes"] / 1e6, 100 * t["rings_0_2_share_vram_geom"]))
            for conv, tiers in row["at_200_per_ha_disc_d0"].items():
                for t in tiers:
                    print("   %s %s r0 %.1f m: %.1f trees, ring0 %.1f MB (%.1f%% VRAM geom, %.1f%% RAM near); rings0-2 %.0f trees %.1f MB (%.1f%% VRAM geom)" % (
                        conv, t["tier"], t["r0_m"], t["trees_in_lod0_disc"], t["ring0_bytes"] / 1e6,
                        100 * t["ring0_share_vram_geom"], 100 * t["ring0_share_ram_near"], t["trees_rings_0_2"],
                        t["rings_0_2_bytes"] / 1e6, 100 * t["rings_0_2_share_vram_geom"]))


if __name__ == "__main__":
    main()
