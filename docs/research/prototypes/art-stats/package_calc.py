# Arithmetic for the integration package (package.md). Inputs are cited constants or [ALLOC]
# values chosen in package.md. Run: python3 -I package_calc.py
import math

print("== 1. PF-12 allocation table (ms) ==")
# r04 sec 4.4 rows: (name, LOW lo, LOW hi, MID lo, MID hi, HIGH lo, HIGH hi)
r04 = [
    ("sky/AP LUTs + sky SH", .10, .10, .05, .05, .03, .03),
    ("sun shadows", .60, .70, .77, .94, .26, .31),
    ("sun depth map (incremental)", .13, .15, .10, .10, .05, .05),
    ("VSRC update", .35, .47, .49, .65, .30, .40),
    ("micro-visibility", .20, .20, .32, .43, .43, .57),
    ("GI resolve", .20, .20, .25, .25, .30, .30),
    ("screen final gather / ReSTIR GI", 0, 0, 1.1, 1.1, 1.8, 1.8),
    ("local lights", .40, .40, .50, .50, .60, .60),
    ("glossy reflections", .50, .50, .50, .50, .60, .60),
    ("air probes", .10, .10, .05, .05, .03, .03),
    ("clouds + cloud shadow map", .40, .40, .28, .28, .20, .20),
    ("froxel fog (+ dust/smoke)", .30, .30, .25, .25, .15, .15),
    ("bloom + exposure + AgX/grade", .22, .22, .23, .23, .33, .33),
]
cap = {"LOW": 3.6, "MID": 5.1, "HIGH": 5.4}
col = {"LOW": (1, 2), "MID": (3, 4), "HIGH": (5, 6)}
# new rows [ALLOC package]: DoF sized like r04's bloom row (LOW 0.1, HIGH 0.18; MID takes 0.18);
# rain display map = 1/4 of the sun-depth-map row; local-light in-scattering = 1/4 of froxel row
new = {
    "LOW": {"DoF (P7)": 0.10, "rain display map": 0.25 * 0.15, "local lights in froxels": 0.25 * 0.30},
    "MID": {"DoF (P7)": 0.18, "rain display map": 0.25 * 0.10, "local lights in froxels": 0.25 * 0.25},
    "HIGH": {"DoF (P7)": 0.18, "rain display map": 0.25 * 0.05, "local lights in froxels": 0.25 * 0.15},
}
for t in ("LOW", "MID", "HIGH"):
    a, b = col[t]
    lo = sum(r[a] for r in r04); hi = sum(r[b] for r in r04)
    n = sum(new[t].values())
    print(f"{t}: r04 rows sum {lo:.2f}-{hi:.2f}; new rows {', '.join(f'{k} {v:.3f}' for k, v in new[t].items())}"
          f" = {n:.3f}; total {lo+n:.2f}-{hi+n:.2f} vs cap {cap[t]}; reduction needed {max(0,lo+n-cap[t]):.2f}-{max(0,hi+n-cap[t]):.2f}")
    sh = [r for r in r04 if r[0] == "sun shadows"][0]
    g_lo = lo + n + sh[a] * 0.6; g_hi = hi + n + sh[b] * 3.8   # x1.6 and x4.8 of the shadow row
    print(f"   golden hour at 3 deg if shadow cost scales with lane steps (x1.6-x4.8, ASSUMPTION): "
          f"total {g_lo:.2f}-{g_hi:.2f}; reduction needed {g_lo-cap[t]:.2f}-{g_hi-cap[t]:.2f}")

print("\n== 2. ME-6 plane layouts per 4^3 cell (8 cells per 8^3 brick; one-face brick = 64 surface voxels) ==")
layouts = {
    "L0 soot u8 + exposed_at u16 (map-look)": 3,
    "L1 unpacked: soot u8, age u16, wetness u8, wear u8": 5,
    "L2 packed: age u16 + [soot u4|wet u4] + [wear u4|growth u4]": 4,
    "L3 packed: age u8 + [soot u4|wet u4] + [wear u4|growth u4]": 3,
}
for k, b in layouts.items():
    print(f"{k}: {b} B/cell, {8*b} B/brick, {8*b/64:.3f} B per surface voxel (dense, one-face brick)")
for k in (8, 10, 12):
    unit = 2**k / 60
    print(f"age unit 2^{k} ticks = {unit:.3f} s: u8 saturates after {255*unit/60:.1f} min; "
          f"u16 after {65535*unit/3600:.1f} h")

print("\n== 3. Wall rise as a wave front (unit pitch 0.40 x 0.20 m, ADR 0024 sec 7) ==")
pitch_l, pitch_h, lag = 0.40, 0.20, 2
for v in (4.0, 10.0, 20.0):
    for L, H in ((10, 3), (30, 4)):
        courses = round(H / pitch_h); units = round(L / pitch_l) * courses
        T = L / v + (courses - 1) * lag * pitch_l / v
        print(f"v_front {v:4.1f} m/s ({v/60:.3f} m/tick): wall {L} x {H} m, {courses} courses, {units} units:"
              f" complete in {T:.2f} s = {math.ceil(T*60)} ticks; mean {units/T:.0f} units/s; "
              f"per course front {v/pitch_l:.1f} units/s; peak units/tick {courses*v/60/pitch_l:.1f}")

print("\n== 4. Damped-spring defaults (our model) ==")
def spring(z, tp):
    wd = math.pi / tp; w = wd / math.sqrt(1 - z*z)
    os_ = math.exp(-math.pi * z / math.sqrt(1 - z*z)); ts = 4 / (z * w)
    return os_, w, ts
for name, z, tp in (("vegetation shell", 0.60, 0.40), ("UI pop", 0.45, 0.15)):
    os_, w, ts = spring(z, tp)
    print(f"{name}: zeta {z}, peak {tp*1000:.0f} ms -> omega {w:.2f} rad/s, overshoot {100*os_:.1f}%, "
          f"2% settling {ts*1000:.0f} ms = {math.ceil(ts*60)} ticks")
for os_t in (0.05, 0.15, 0.30):
    l = math.log(os_t); z = -l / math.sqrt(math.pi**2 + l*l)
    print(f"overshoot {os_t:.0%} <-> zeta {z:.3f}")
print("measured sample (VB P4): tree ~11% peak ~18 frames = 300 ms; UI ~25% peak ~6 frames = 100 ms")

print("\n== 5. Timings converted from frames to presentation time (60 Hz basis) ==")
for name, f in (("settle", 6), ("settle max masonry", 8), ("tree window (old)", 30),
                ("handle fade-in (measured)", 12), ("handle fade-out (measured)", 8), ("puff margin", 2)):
    print(f"{name}: {f} frames at 60 Hz = {f*1000/60:.1f} ms = {f} ticks")
print(f"1 frame at 60 Hz = {1000/60:.2f} ms; at 144 Hz = {1000/144:.2f} ms; X2 48 samples at 48 kHz = {48/48:.2f} ms")

print("\n== 6. Replay seek (PF-9 span bound 12 ms per tick, LOW units) ==")
for ticks in (10, 60, 600):
    print(f"re-simulate {ticks} ticks: {ticks*12/1000:.2f} s")
print(f"ticks re-simulable in 1 s at 12 ms: {1000/12:.0f}")

print("\n== 7. Coarse fill under DE-2 (1200 MB uncompressed, r05 4.7 via look_calc) ==")
for t, mb in (("LOW", 8), ("MID", 16), ("HIGH", 32)):
    print(f"{t}: {1200/mb:.0f} frames = {1200/mb/60:.2f} s at 60 Hz")

print("\n== 8. Frame-time thresholds at 60 Hz (PF-1, DE-1) ==")
T = 1000 / 60
print(f"T {T:.3f} ms; 0.75T {0.75*T:.2f}; 1.25T {1.25*T:.2f}; 1.5T {1.5*T:.2f}; 2T {2*T:.2f}")

print("\n== 9. Wear and wetness CPU work (96 m window, 10 cm cells) ==")
print("cells in the 96 m square window:", int((96/0.1)**2), "; at 15 Hz one full pass per 4 ticks ->",
      int((96/0.1)**2/4), "cells per tick")
