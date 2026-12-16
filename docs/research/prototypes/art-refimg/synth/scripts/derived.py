"""Arithmetic used by the R-OI synthesis (note.md, proposal.md). Pure arithmetic on numbers
quoted from the study reports; reads no image and no input file."""
import math

theta = {k: 2 * math.tan(math.radians(30)) / h for k, h in (("LOW", 720), ("MID", 1080), ("HIGH", 1440))}
out = {}
# 1. LOD0 extent under 01/05 (ADR 0020 §12): d_k = 0.025*2^k / (q * 60deg/1440)
th1440 = math.radians(60) / 1440
for tier, q in (("LOW", 2), ("MID", 1), ("HIGH", 0.5)):
    out[f"d0_{tier}"] = round(0.025 / (q * th1440), 2)
    out[f"d1_{tier}"] = round(0.05 / (q * th1440), 2)
# 2. px spanned by 0.40 m and 0.20 m courses at LOW's d1 (34.4 m), 720 lines
out["px_040_at_d1_LOW"] = round(0.40 / (34.4 * theta["LOW"]), 2)
out["px_020_at_d1_LOW"] = round(0.20 / (34.4 * theta["LOW"]), 2)
out["px_040_at_17.2_LOW_old_text"] = round(0.40 / (17.2 * theta["LOW"]), 2)
# 3. eye-level cap in px
for h in (720, 1080, 1440, 2160):
    out[f"cap_0.003_px_{h}"] = round(0.003 * h, 2)
    out[f"far_0.002_px_{h}"] = round(0.002 * h, 2)
out["half_px_over_H_1080"] = round(0.5 / 1080, 6)
out["cap_over_half_px_1080"] = round(0.003 / (0.5 / 1080), 2)
# 4. cone tile voxels from the 14-20 voxel main tile and the 1.2-1.5 factor
out["cone_tile_vox"] = (round(14 * 1.2, 1), round(20 * 1.5, 1))
# 5. quoin heights on the 8-voxel course lattice inside 0.40-1.0 m (measured 0.47-0.96 m)
out["quoin_lattice_vox"] = [v for v in range(8, 48, 8) if 0.40 <= v * 0.025 <= 1.0]
# 6. leaf-card byte increase over T0 (means quoted in proto §4)
out["T1_over_T0"] = round(877125 / 447133 - 1, 3)
out["T2_over_T0"] = round(1017827 / 447133 - 1, 3)
# 7. ref2 tilt-shift top / bottom
out["ref2_top_over_bottom"] = round(0.01232 / 0.00503, 2)
# 8. leaf-detail bound (form §9): sigma <= 0.1 leaf = ~1 px on a 1114-row frame; R = 2 sigma
out["leaf_bound_R_over_H"] = round(2 * 1 / 1114, 4)
# 9. stone vs plaster (colour §5.7): quoins (L 0.790, C 0.101) and exposed stones (L 0.791, C 0.098)
#    against plaster (L 0.849, C 0.075). Key renamed after the check (CS-9): it was "stone_minus_plaster_L".
out["quoin_minus_plaster_L"] = round(0.849 - 0.790, 3)
out["quoin_minus_plaster_C"] = round(0.101 - 0.075, 3)
out["exposed_stone_minus_plaster_L"] = round(0.849 - 0.791, 3)
out["exposed_stone_minus_plaster_C"] = round(0.098 - 0.075, 3)
# 10. thin lens: near depth where r reaches cap C with asymptote a: a(s/d - 1) = C -> d/s = a/(a+C)
out["near_d_over_s_a0.002_C0.003"] = round(0.002 / (0.002 + 0.003), 3)
# 11. trees ring 0-2 at 200/ha: shares quoted; T1 minus T0 share (percentage points)
out["T1_minus_T0_rings02_pp"] = [round(a - b, 1) for a, b in ((46.5, 26.3), (60.2, 34.0), (72.9, 41.1))]
# 12. (added after the check, CS-1 to CS-3, CS-6) eye-level sweep arithmetic.
# 12a. 0.004 against the two per-variant near-field minima it exceeds (dof_cap.json rule_per_variant)
out["cap_0.004_minus_near_min"] = [round(0.004 - m, 5) for m in (0.00327, 0.00347)]
# 12b. new sweep points in px; 0.001 against the leaf-detail bound (item 8)
for h in (540, 720, 1080, 1440, 2160):
    out[f"R_0.001_px_{h}"] = round(0.001 * h, 2)
out["R_0.001_le_leaf_bound"] = 0.001 <= round(2 * 1 / 1114, 4)
# 12c. the far default 0.002 at the references' height (~1114 rows): about 2 px, E1's resolution limit
out["far_0.002_px_1114"] = round(0.002 * 1114, 2)
# 12d. thin lens r/H = a |1 - s/d|: near depth d/s where r reaches the cap C: a / (a + C)
for a, c in ((0.001, 0.001), (0.001, 0.002), (0.001, 0.003), (0.002, 0.002), (0.002, 0.003)):
    out[f"near_d_over_s_a{a}_C{c}"] = round(a / (a + c), 3)
# 12e. a = 0: r/H = 0 at every depth (no eye-level blur at all, near field included)
out["r_over_H_a0_any_depth"] = 0.0 * abs(1 - 1 / 0.25)
# 13. snow by facing (form §3 table, 15-degree bins from up): max share 75-120 deg and beyond 120 deg
snow = [0.85, 0.56, 0.49, 0.44, 0.27, 0.14, 0.17, 0.23, 0.09, 0.06, 0.05, 0.07]
out["snow_share_75_120_minmax"] = (min(snow[5:8]), max(snow[5:8]))
out["snow_share_120_180_minmax"] = (min(snow[8:]), max(snow[8:]))
for k, v in out.items():
    print(k, v)
