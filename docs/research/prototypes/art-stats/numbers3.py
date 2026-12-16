"""Arithmetic behind ADR 0023 revision 3's new [DERIVED ADR 0023] numbers that the committed
calculation scripts (package_calc.py, critic_calc.py, look_calc.py) do not print.

Run: python3 -I numbers3.py   (standard library only; prints each value and asserts the text)
"""
import math

def check(name, value, text_lo, text_hi=None, tol=0.0):
    hi = text_lo if text_hi is None else text_hi
    ok = text_lo - tol <= value <= hi + tol
    print(f"{name}: {value:.4f} -> text {text_lo}" + ("" if text_hi is None else f"-{text_hi}"),
          "OK" if ok else "MISMATCH")
    assert ok, name

# §13 door-height grammar on a 2.1 m door [MEAS R-TB K5, K6 in DH]
door = 2.1
check("storey low (1.65 DH)", 1.65 * door, 3.465)
check("storey high (2.0 DH)", 2.0 * door, 4.2)
check("alley (2.2 DH, >= about 4.6 m)", 2.2 * door, 4.6, tol=0.05)
check("passage (1.2 DH, >= about 2.5 m)", 1.2 * door, 2.5, tol=0.05)
check("deck (2.15 DH, >= about 4.5 m)", 2.15 * door, 4.5, tol=0.05)
check("merlon (0.36 DH, about 0.76 m)", 0.36 * door, 0.76, tol=0.005)

# §12 item 8: two extra rings on 05's base (per-ring 05 full windows: MID 162.7, HIGH 650.8 MB)
mid2 = 1.31 + 2 * 0.1627
high2 = 4.5 + 2 * 0.6508
check("two rings MID total GB (about 1.64)", mid2, 1.64, tol=0.006)
check("two rings HIGH total GB (5.80)", high2, 5.80, tol=0.005)
# three rings as a share of the world pool (MID 1.6 GB, HIGH 5.0 GB): 23-31 %, 29-39 %
# per ring: 01 annular MID 122.0, HIGH 488.1 MB; 05 full windows MID 162.7, HIGH 650.8 MB
for name, lo, hi, pool, t_lo, t_hi in [("MID", 3 * 122.0, 3 * 162.7, 1600, 23, 31),
                                       ("HIGH", 3 * 488.1, 3 * 650.8, 5000, 29, 39)]:
    a, b = 100 * lo / pool, 100 * hi / pool
    print(f"three rings {name}: {a:.2f}-{b:.2f} % -> text {t_lo}-{t_hi} %")
    assert math.floor(a + 0.5) == t_lo and math.floor(b + 0.5) == t_hi

# §2.1 LP-4: night/day luma 65/133
check("night/day luma ratio (0.49)", 65 / 133, 0.49, tol=0.005)
# §11 item 1 (c): 1,728 units against the 450-body cap (about 3.8x)
check("tower units / cap (about 3.8)", 1728 / 450, 3.8, tol=0.05)
# §3.3 AD-1 (ii): 0.01 % / 0.0005 % = 20
check("AD-1 (ii) factor (20)", 0.01 / 0.0005, 20, tol=1e-9)

# Frame-to-ms conversions at each source's frame rate (L-g): trailers 60, store clips 20, timelapse 30
for frames, fps, ms in [(18, 60, 300), (26, 60, 433), (1, 20, 50), (2, 20, 100), (6, 60, 100)]:
    v = 1000 * frames / fps
    print(f"{frames} frames at {fps} fps = {v:.1f} ms -> text {ms}")
    assert round(v) == ms

# §3.4 timelapse phase bands contain both the study and the check values [MEAS R-TB K9, K11]
bands = [
    ("builder day L", (0.65, 0.70), (0.680, 0.663)),
    ("builder day C", (0.06, 0.07), (0.064, 0.065)),
    ("eye day L", (0.50, 0.60), (0.561, 0.528)),
    ("eye day C", (0.05, 0.06), (0.055, 0.054)),
    ("dusk L", (0.20, 0.25), (0.237, 0.247)),
    ("dusk share 300-360", (0.60, 0.70), (0.69, 0.61)),
    ("night L", (0.30, 0.35), (0.303, 0.319)),
    ("night C", (0.14, 0.15), (0.143, 0.144)),
    ("night share 240-300", (0.95, 1.00), (0.98, 0.977)),
    ("night warm median %", (0.03, 0.08), (0.038, 0.078)),
    ("night warm p90 %", (0.5, 0.8), (0.53, 0.79)),
]
for name, (lo, hi), vals in bands:
    ok = all(lo <= v <= hi for v in vals)
    print(f"band {name}: {lo}-{hi} contains {vals}", "OK" if ok else "MISMATCH")
    assert ok, name
print("all checks passed")
