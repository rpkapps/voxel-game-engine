# ADR 0023 revision 2: further arithmetic (no data input). Run: python3 -I numbers2.py
import math
H = (720, 1080, 1440)
th = [2 * math.tan(math.radians(30)) / h for h in H]
print("theta mrad", [round(t * 1e3, 3) for t in th])
# zoomed-out builder bound: a 20 cm course over 8 px = 2.5 cm per px
print("distance at 2.5 cm per px (m):", [round(0.025 / t, 2) for t in th])
print("distance at 1.25 cm per px (m):", [round(0.0125 / t, 2) for t in th])
# pixels spanned at the LOD1 start on LOW under 01/05 (17.2 m)
for s in (0.20, 0.40):
    print(f"{s} m course at 17.2 m on LOW: {s / (17.2 * th[0]):.1f} px")
# a 1-voxel joint at the default builder scale
print("1-voxel joint at 1.25 cm/px:", 0.025 / 0.0125, "px; 20 cm course:", 0.20 / 0.0125, "px")
# unit conversions at 2.5 cm per voxel
for cm in (1, 2, 3, 4, 12, 20, 30, 35, 40, 50, 80):
    print(f"{cm} cm = {cm / 2.5:.1f} voxels")
# rotation jitter that voxelises to one 1-voxel step across a piece of L voxels
for L in (16, 24, 32):
    print(f"atan(1/{L}) = {math.degrees(math.atan(1 / L)):.2f} deg")
# AD-1 (ii) allocation vs the reference rounding limit
print("0.01% / 0.0005% =", 0.01 / 0.0005)
# VSRC page pool: share of 2^20 for 0.9 M entries (c-gpu L2 as quoted by ADR 0014)
print("0.9e6 / 2^20 =", round(0.9e6 / 2 ** 20, 3))
# id bands
print("finish band 1-4095:", 4095, "ids; piece band 4096-61439:", 61439 - 4096 + 1,
      "ids; filler band 61440-65535:", 65535 - 61440 + 1, "ids")
