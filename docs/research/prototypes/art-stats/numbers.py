# ADR 0023 revision 2: arithmetic re-done for the numbers this revision touches.
# Usage: python3 -I numbers.py <path to stats.json>
import json, math, sys
d = json.load(open(sys.argv[1]))
S = {s["id"]: s for s in d["shots"]}
def hw(s):
    h = s.get("hue_hist_30deg")
    return max(sum(h[(j + k) % 12] for k in range(3)) for j in range(12)) / sum(h)
def out(lo, hi, step):
    return (math.floor(lo / step + 1e-12) * step, math.ceil(hi / step - 1e-12) * step)
day = ["S1", "S2", "S3", "S8"]
rows = []
for p in ("p1", "p50", "p99"):
    v = [S[i]["luma_pct"][p] for i in day]
    rows.append(("luma " + p + " clear day", min(v), max(v), out(min(v), max(v), 1)))
v = [S[i]["chroma_pct"]["p50"] for i in day]; rows.append(("median chroma clear day", min(v), max(v), out(min(v), max(v), 0.001)))
v = [S[i]["chroma_pct"]["p99"] for i in day]; rows.append(("p99 chroma clear day", min(v), max(v), out(min(v), max(v), 0.001)))
v = [S[i]["lit_minus_shadow_b"] for i in day]; rows.append(("lit-shadow b clear day", min(v), max(v), out(min(v), max(v), 0.001)))
pairs = [("S1", "ochre plaster in shade", "ochre plaster sunlit"), ("S2", "stone wall in shade", "stone wall sunlit"),
         ("S2", "meadow grass in shade", "meadow grass sunlit"), ("S3", "paving in shade", "paving sunlit"),
         ("S8", "paving in shade", "paving sunlit")]
v = [S[i]["patches"][a]["lin_Y"] / S[i]["patches"][b]["lin_Y"] for i, a, b in pairs]
rows.append(("shade/lit Y patch pairs", min(v), max(v), out(min(v), max(v), 0.01)))
all8 = [s for s in d["shots"] if "lc_fine" in s]
v = [s["lc_fine"] / s["global_std"] for s in all8]; rows.append(("fine/global all eight", min(v), max(v), out(min(v), max(v), 0.01)))
v = [s["lc_mid"] / s["lc_fine"] for s in all8]; rows.append(("mid/fine all eight", min(v), max(v), out(min(v), max(v), 0.01)))
v = [hw(S[i]) for i in ("S2", "S3", "S8")]; rows.append(("hue window day not winter", min(v), max(v), out(min(v), max(v), 0.01)))
v = [hw(S[i]) for i in ("S1",)]; rows.append(("hue window winter", min(v), max(v), out(min(v), max(v), 0.01)))
v = [hw(S[i]) for i in ("S4", "S5", "S6", "S9")]; rows.append(("hue window dusk/night", min(v), max(v), out(min(v), max(v), 0.01)))
v = [x for i in ("S1", "S5", "S8") for x in (S[i]["sharpness_by_band"][0], S[i]["sharpness_by_band"][-1])]
rows.append(("edge sharpness photo-mode tilt-shift S1 S5 S8", min(v), max(v), out(min(v), max(v), 0.01)))
v = [x for i in ("S2", "S3") for x in (S[i]["sharpness_by_band"][0], S[i]["sharpness_by_band"][-1])]
rows.append(("edge sharpness build mode S2 S3", min(v), max(v), out(min(v), max(v), 0.01)))
for name, lo, hi, (a, b) in rows:
    print(f"{name}: measured {lo:.4f}-{hi:.4f}; outward band {a:.3f}-{b:.3f}")
print("clip_white", [S[i].get("clip_white") for i in S if "clip_white" in S[i]])
# Readability and builder distances (60 deg vertical FOV; H = 720 / 1080 / 1440 internal lines).
th = [2 * math.tan(math.radians(30)) / H for H in (720, 1080, 1440)]
print("theta mrad", [round(t * 1e3, 3) for t in th])
for s in (0.20, 0.40, 1.0):
    print(f"readable (8 px) piece {s} m:", [round(s / (8 * t), 1) for t in th])
print("size readable at 300 m:", [round(300 * 8 * t, 2) for t in th])
for cm in (1.25, 3.125):
    print(f"distance at {cm} cm per px:", [round(cm / 100 / t, 2) for t in th])
# Vista rings (r0 = 17 / 34 / 68 m, s0 = 0.025 m, 7 B per column; ring k spans [r0 2^k, r0 2^(k+1)]).
r0 = (17, 34, 68)
base_rings = (6, 5, 4)
for i, tier in enumerate(("LOW", "MID", "HIGH")):
    n = 0
    while r0[i] * 2 ** (base_rings[i] + n + 1) < 10000:
        n += 1
    ends = [r0[i] * 2 ** (base_rings[i] + k + 1) / 1000 for k in (1, 2, 3)]
    print(tier, "ring ends with +1/+2/+3 rings (km):", ends, "-> extra rings for 10 km:", n)
per01 = [3 * math.pi * (r / 0.025) ** 2 * 7 / 1e6 for r in r0]
per05 = [4 * math.pi * (r / 0.025) ** 2 * 7 / 1e6 for r in r0]
print("per ring MB 01:", [round(x, 1) for x in per01], "05:", [round(x, 1) for x in per05])
print("+3 rings MB 01:", [round(3 * x) for x in per01], "05:", [round(3 * x) for x in per05])
b05 = (0.37, 1.31, 4.5); b01 = (0.235, 0.82, 2.8); pool = (0.60, 1.60, 5.0)
print("+3 totals GB 05 base:", [round(b + 3 * x / 1000, 2) for b, x in zip(b05, per05)], "pools", pool)
print("+3 totals GB 01 base:", [round(b + 3 * x / 1000, 2) for b, x in zip(b01, per01)])
# World-plan grid at 4 B per cell.
for km2, cell in ((64, 8), (400, 8), (64, 1)):
    print(f"plan {km2} km2 at {cell} m cells, 4 B: {km2 * 1e6 / cell ** 2 * 4 / 1e6:.1f} MB")
# Stones on a 10 x 5 m face.
for name, (ls, hs) in (("ashlar 40 cm courses, 40-80 cm blocks", ((0.4, 0.8), (0.4, 0.4))),
                       ("brick 40 x 20 cm pitch", ((0.4, 0.4), (0.2, 0.2)))):
    print(name, "stones on 50 m2:", round(50 / (ls[1] * hs[1])), "-", round(50 / (ls[0] * hs[0])))
# DoF pixel-count factor output / internal.
for tier, (a, b) in (("LOW", ((1280, 720), (1920, 1080))), ("MID", ((1920, 1080), (2560, 1440))), ("HIGH", ((2560, 1440), (3840, 2160)))):
    print(tier, "output/internal pixels:", round(b[0] * b[1] / (a[0] * a[1]), 3))
# Mortar share of an ashlar face: units (P-1) x (H-1) on a pitch P x H.
for P, H in ((16, 16), (24, 16), (32, 16), (16, 8)):
    print(f"face mortar share, pitch {P} x {H}: {1 - (P - 1) * (H - 1) / (P * H):.3f}")
