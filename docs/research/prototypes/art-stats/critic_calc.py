# Arithmetic for the adversarial critique of map-look.md / map-play.md. Inputs are cited constants.
# Wall units: 0024 sec.7 running bond 37.5 x 17.5 cm units on a 16 x 8 voxel pitch (40 x 20 cm).
pitch_l, pitch_h, rise_ticks = 0.40, 0.20, 27
for L, H in [(10, 3), (30, 4)]:
    units = round(L / pitch_l) * round(H / pitch_h)
    print(f"wall {L} m x {H} m, one wythe: {units} units; per tick {units/rise_ticks:.1f}; per s at 60 Hz {units/rise_ticks*60:.0f}")
# Low-sun shadow cost: r04 sec.4.4 sun shadows LOW 0.60-0.70, MID 0.77-0.94 ms; c-gpu E2 1.6-4.8x lane steps at 3 deg
for tier, lo, hi, total_lo, total_hi, cap in [("LOW", .60, .70, 3.5, 3.7, 3.6), ("MID", .77, .94, 4.9, 5.3, 5.1)]:
    s_lo, s_hi = lo*1.6, hi*4.8
    print(f"{tier}: sun shadows at 3 deg {s_lo:.2f}-{s_hi:.2f} ms (+{s_lo-lo:.2f} to +{s_hi-hi:.2f}); r04 total {total_lo}-{total_hi} vs PF-12 cap {cap}; total with low sun {total_lo+s_lo-lo:.2f}-{total_hi+s_hi-hi:.2f}")
# ME-6: per 4^3 cell bytes; 8 cells per brick; one-face brick 64 surface voxels
for name, b in [("soot+exposed_at", 3), ("+wetness+wear (3D cells)", 5)]:
    print(f"{name}: {b*8} B per brick = {b*8/64:.3f} B per surface voxel (one-face brick)")
print("soot+exposed_at + 2D wetness + 2D wear (4 B each per surface brick):", (24+4+4)/64, "B per surface voxel")
# Wetness CPU sky test, one column per 10 cm over the 96 m square window (ADR 0019 L5)
print("columns per full re-test:", int((96/0.1)**2))
# Replay seek: 10 s ring at PF-9 span bound 12 ms per tick
print("re-simulate 600 ticks at 12 ms span:", 600*12/1000, "s; max speed vs real time:", round(16.667/12, 2))
# Settle in frames vs audio seat in ticks (6 frames / 6 ticks)
for hz in (30, 60, 120, 144):
    vis = 6*1000/hz; aud = 6*1000/60
    print(f"{hz} Hz: visual seat +{vis:.1f} ms, audio seat +{aud:.1f} ms, audio {'lead' if aud<vis else 'lag'} {abs(vis-aud):.1f} ms")
# PF-12 reserves from ARCHITECTURE 8.1
for tier, s, f in [("LOW", [0.5,1.0,3.0,0.4,3.6,0.5,1.0,0.5,0.2], 12.5), ("MID", [0.5,1.0,2.0,0.5,5.1,0.6,1.2,0.8,0.2], 12.5), ("HIGH", [0.4,0.8,1.0,0.5,5.4,0.8,1.0,1.5,0.2], 12.5), ("HIGH-120", [0.3,0.5,0.8,0.3,3.0,0.5,0.5,0.3,0.1], 6.25)]:
    print(tier, "sum", round(sum(s),2), "reserve", round(f-sum(s),2))
