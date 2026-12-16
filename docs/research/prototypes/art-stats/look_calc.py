# Derived numbers for map-look.md. Inputs are cited constants; no measurements.
voxel_cm = 2.5
brick_vox = 8          # B8P brick edge in voxels (20 cm)
cell_vox = 4           # VSRC / N6 cell edge in voxels (10 cm)
cells_per_brick = (brick_vox // cell_vox) ** 3
face_vox_brick = brick_vox * brick_vox      # one exposed brick face (grid aligned)
face_vox_cell = cell_vox * cell_vox
print("cells per brick", cells_per_brick)
for name, bytes_per_cell in [("exposed_at u16 per 4^3 cell (N6)", 2),
                             ("u8 per 4^3 cell (wetness or soot or age)", 1),
                             ("three u8 planes per 4^3 cell + exposed_at", 2 + 3)]:
    dense = bytes_per_cell * cells_per_brick
    print(f"{name}: dense per brick {dense} B; per surface voxel, one-face brick {dense/face_vox_brick:.4f} B;"
          f" per surface voxel if stored only for the 4 exposed cells of that face {bytes_per_cell*4/face_vox_brick:.4f} B")
# per-voxel u8 plane (01 6.9 damage/temperature style) for comparison
print("u8 per voxel dense plane per brick", brick_vox**3, "B; per surface voxel (one face)", brick_vox**3/face_vox_brick, "B")
# exposed_at wrap: frame/60 in u16 at 60 Hz ticks -> seconds per unit 1
wrap_s = 65536 * 1.0
print("exposed_at u16 at 1 unit per second wraps after", wrap_s/3600, "h")
# tick-based age with 2^k ticks per unit
for k in (6, 8, 10, 12):
    unit_s = (2**k)/60
    print(f"age unit 2^{k} ticks = {unit_s:.3f} s; u8 saturates at {255*unit_s/60:.1f} min; u16 at {65535*unit_s/3600:.1f} h")
# Night-to-day luma ratio from video-builder.md section 4 table
print("night/day luma ratio", round(65.0/132.7, 3))
# Vista cost: from ADR 0023 draft and review (cited, just ratios here)
# Photo mode: 4096 spp reference at 1 spp per frame at 60 fps equivalent
print("4096 spp at 1 spp/frame, 60 frames/s:", 4096/60, "s")
# Frame pacing: T at 60 and 120 Hz
for hz in (60, 120):
    T = 1000/hz
    print(f"T at {hz} Hz = {T:.3f} ms; 1.5T {1.5*T:.2f}; 2T {2*T:.2f}")
# Cold start MID from r05 4.7: 186 MB at 16 MB/frame
print("1200 MB uncompressed (r05 4.7) / 16 MB per frame =", 1200/16, "frames =", 1200/16/60, "s; at 64 MB/frame", 1200/64/60, "s")
# Proposed weathering planes: exposed_at u16 + soot u8 per 4^3 cell
b = (2 + 1) * cells_per_brick
print("exposed_at+soot per brick", b, "B; per surface voxel one-face brick", b/face_vox_brick, "B")
# Path-trace accumulation buffer RGBA32F
for name, w, h in [("1080p", 1920, 1080), ("1440p", 2560, 1440), ("4K", 3840, 2160)]:
    by = w*h*16
    print(f"RGBA32F accumulation {name}: {by} B = {by/2**20:.1f} MiB")
# Landmark: VRAM pool shares for +3 rings (ADR 0023 review numbers) as share of world pool
pools = {"LOW": 600, "MID": 1600, "HIGH": 5000}
for (tier, r01, r05) in [("LOW", 90, 123), ("MID", 366, 489), ("HIGH", 1461, 1953)]:
    print(f"+3 rings {tier}: {r01}-{r05} MB = {100*r01/pools[tier]:.0f}-{100*r05/pools[tier]:.0f}% of the {pools[tier]} MB world pool")
