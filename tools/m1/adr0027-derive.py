#!/usr/bin/env python3
"""Derived numbers of ADR 0027 (resident and VRAM budgets) from B-0010's raw records.

Usage: tools/m1/adr0027-derive.py [RESULTS_DIR] [SECTION ...]

RESULTS_DIR defaults to docs/benchmarks/results/0010-budget (one directory per fixture, each with
the `budget.json` that `tools/m1/stage-c.sh RESULTS_DIR -- --only budget` wrote). SECTION is any
of: inputs, rings, ring-deferred, tiers, pool, pf7, ram, storm, levers, deep, review (default:
all). Section `review` prints the independent review's figures for options outside the ADR.

Standard library only. Every number printed is either a counter read from the records or
arithmetic on those counters and on the constants below, each of which names its source. Units:
B = byte, MB = 10^6 B, GB = 10^9 B (report 05 §4.6's convention).
"""

import json
import math
import os
import sys

FIXTURES = ["W-TG", "W-RUB-M1", "W-CITY", "W-TG-L"]
TERRAIN = ["W-TG", "W-RUB-M1", "W-TG-L"]  # the W-TG family (B-0009, B-0010)
TIERS = ["LOW", "MID", "HIGH"]

# --- constants, each with its source -------------------------------------------------------
# ARCHITECTURE §8.3 [ALLOC SYN §5.4]: VRAM world geometry and materials pool, VRAM reserve.
WORLD_POOL = {"LOW": 600e6, "MID": 1600e6, "HIGH": 5000e6}
VRAM_RESERVE = {"LOW": 680e6, "MID": 1000e6, "HIGH": 5450e6}
# ARCHITECTURE §8.3 [ALLOC]: RAM world near field and journal; RAM reserve.
RAM_NEAR = {"LOW": 600e6, "MID": 1500e6, "HIGH": 4000e6}
RAM_RESERVE = {"LOW": 1016e6, "MID": 2116e6, "HIGH": 3066e6}
# Report 05 §4.6 RAM table [EST r05]: compressed chunk cache; residency tables.
CACHE_R05 = {"LOW": 256e6, "MID": 512e6, "HIGH": 2e9}
RESIDENCY_TABLES_R05 = 29e6
# ADR 0006 §4: 10% of the GPU pool reserved for destruction growth.
RHO = 0.10
# Report 05 §4.5 [MEAS r05, simulated]: best-fit allocator, worst moment, LOW trace (+6.2%).
ALPHA = 0.062
# ACCEPTANCE ME-6 [ALLOC ADR 0023]: attribute planes <= 0.5 B per surface voxel, world pool.
PLANES_B_PER_SURF = 0.5
# crates/vx-lod/src/presets.rs (PROVISIONAL until the M8 ADR): clipmap levels per tier.
LEVELS = {"LOW": 7, "MID": 6, "HIGH": 5}
# ADR 0020 §12: ring radius R = D + h + 1 with D = 22 / 43 / 86 and h = 1 (read back from the
# records' row meta and checked below).
RING_R = {"LOW": 24, "MID": 45, "HIGH": 88}
# Report 05 §4.6 [EST r05]: columns per level (a disc of radius 2·d0), and bytes per LOD-k
# column for k = 1, 2, 3, then 7 B for k >= 4 (N1 on).
DISC_R05 = {"LOW": 5.94e6, "MID": 2.38e7, "HIGH": 9.51e7}
BK_R05 = [10.66, 8.69, 7.42]
BK_R01_SHELL = [5.8, 6.2, 6.5]  # report 01 Table B, terrain_grass, shell [MEAS r01, synthetic]
BK_REST = 7.0  # k >= 4: report 01's planning figure, which report 05 §4.6 uses [EST r01]
# Report 05 §4.6 LOD 0 bytes per column with N1 and without [MEAS r05].
B0_R05_N1, B0_R05_NO_N1 = 9.47, 16.91
# ACCEPTANCE PF-7 (R) per tier; DE-2 upload cap per frame.
PF7_R = {"LOW": 1e9, "MID": 2e9, "HIGH": 8e9}
DE2_CAP = {"LOW": 8e6, "MID": 16e6, "HIGH": 32e6}
# ADR 0021 (DE-3): admitted rate 2,133 changed bricks per tick [DERIVED ADR 0021].
DE3_BRICKS_PER_TICK = 2133
# Report 05 N1 [EST r05]: 80 k regenerated bricks per second per core; §4.2 [MEAS r05]: LOD 0
# chunk generation 1.9–2.2 ms per chunk on one thread (with and without N1).
REGEN_BRICKS_PER_S = 80_000
CHUNK_GEN_MS = (1.9, 2.2)
# ARCHITECTURE §8.2: LOW headroom at the streaming target (14.5 core-ms; ADR 0022 L39), of which
# DE-3 needs 2.1–3.8 core-ms.
LOW_HEADROOM_CORE_MS = 14.5
# ADR 0027's LOD 0 allocation, B per LOD 0 column (the measured maximum plus at least 0.1 B,
# rounded up to a multiple of 0.5 B).
B0_ALLOC = {"LOW": 13.0, "MID": 11.5, "HIGH": 11.0}
# ADR 0027's RAM allocation for the simulation window, B per column (the measured maximum plus
# at least 0.1 B, rounded up to a multiple of 0.5 B, as B0_ALLOC).
RAM_WINDOW_ALLOC = 24.0
# ADR 0020 §12: the default window (half-width 1,920 voxels) covers 61 x 61 chunk columns.
SIM_WINDOW_CHUNKS = 61
# ADR 0027's exposure-content upload allocation: share of DE-2's per-frame cap.
EXPOSURE_SHARE_OF_DE2 = 0.02


def pad16(x):
    return 16 * ((x + 15) // 16)


def max_full_payload_pad16():
    """Largest pad16 payload of a full brick under ADR 0020 §3 (no `occ` in a full brick)."""
    best = 0
    for distinct in range(2, 513):
        if distinct > 255:
            body = 512 * 2  # raw mode: code 5, 16-bit indices, no palette
        else:
            width = next(w for w in (1, 2, 4, 8) if (1 << w) >= distinct)
            palette = 4 * ((2 * distinct + 3) // 4)
            body = palette + 4 * ((512 * width + 31) // 32)
        best = max(best, pad16(4 + body))
    return best


def load(root, fixture):
    with open(os.path.join(root, fixture, "budget.json"), encoding="utf-8") as f:
        return json.load(f)


def n0(tier):
    return (2 * RING_R[tier] + 1) ** 2 * 4096


def mb(x):
    return f"{x / 1e6:,.1f}"


def coarser(tier, bk):
    """Sum over k = 1..L-1 of N_k · b_k, with N_k = N_0 (ADR 0020 §12: R equal at every k)."""
    per_col = [bk[k - 1] if k <= len(bk) else BK_REST for k in range(1, LEVELS[tier])]
    return n0(tier) * sum(per_col), sum(per_col)


def ring_rows(recs):
    out = []
    for fx in FIXTURES:
        for r in recs[fx]["counters"]["rows"]:
            if r["kind"] != "render_lod0_ring":
                continue
            assert r["meta"]["ring_radius_chunks"] == RING_R[r["tier_preset"]], (fx, r["focus"])
            p = r["predicates"]["n1a"]
            c, s, o = r["columns"], r["surface_voxels"], r["occupied_voxels"]
            lay = r["layouts_bytes_r_style"]
            ra = p["bytes_r_marker_a"]
            out.append({
                "fx": fx, "tier": r["tier_preset"], "eye": r["focus"], "cols": c, "surf": s,
                "occ": o, "sigma": s / c, "occ_col": o / c, "r_col": r["bytes_r"] / c,
                "ra_col": ra / c, "rb_col": p["bytes_r_marker_b"] / c,
                "ra_surf": ra / s,
                # Materials-resident voxels per column. Marker A (Decision 3) sets PENDING only on
                # deferred payload bricks; a deferred inline uniform brick keeps its material in
                # `brick_ref`. Marker B drops every deferred brick (inline ones too), so all N1a
                # voxels lose their material there. (Review fix: revision 1 printed only the
                # marker B count and called it the materials-resident count.)
                "mat_col": (o - 512 * p["deferred_payload_bricks"]) / c,
                "mat_col_b": (o - p["deferred_voxels"]) / c,
                "dedup_n1a_col": r["dedup_exact"]["after_n1a"]["bytes_saved"] / c,
                # GPU pool layout variants after N1a (Decision 8), per ring-row column.
                "occ8_col": (lay["occ_aligned_8_partial_only_after_n1a_marker_a"] - ra) / c,
                "cell_col": (lay["cell_mask_partial_only_after_n1a_marker_a"] - ra) / c,
            })
    return out


def tier_max(rows, tier, key, fxs):
    sel = [x for x in rows if x["tier"] == tier and x["fx"] in fxs]
    return max(sel, key=lambda x: x[key])


def tier_min(rows, tier, key, fxs):
    sel = [x for x in rows if x["tier"] == tier and x["fx"] in fxs]
    return min(sel, key=lambda x: x[key])


def section_inputs(recs):
    print("## inputs\n")
    print("| tier | R | levels | N0 = (2R+1)^2·4096 | 05 disc columns | ring / disc |")
    print("|---|---|---|---|---|---|")
    for t in TIERS:
        print(f"| {t} | {RING_R[t]} | {LEVELS[t]} | {n0(t):,} | {DISC_R05[t]:.3g} | "
              f"{n0(t) / DISC_R05[t]:.3f} |")
    print(f"\nmax pad16 payload of a full brick (ADR 0020 §3): {max_full_payload_pad16()} B")
    print(f"commit of the records: {recs['W-TG']['git']}")
    print()


def section_rings(rows):
    print("## rings (B-0010 Table 4 rows; per in-extent column)\n")
    print("| fixture | tier | eye | columns | sigma | occupied/col | R/col | R^A/col | R^B/col | "
          "R^A/surf | materials-resident/col, marker A | materials-resident/col, marker B |")
    print("|---|---|---|---|---|---|---|---|---|---|---|---|")
    for x in rows:
        print(f"| {x['fx']} | {x['tier']} | {x['eye']} | {x['cols']:,} | {x['sigma']:.3f} | "
              f"{x['occ_col']:.1f} | {x['r_col']:.3f} | {x['ra_col']:.3f} | {x['rb_col']:.3f} | "
              f"{x['ra_surf']:.3f} | {x['mat_col']:.1f} | {x['mat_col_b']:.1f} |")
    print()


def section_ring_deferred(recs):
    print("## ring-deferred: R - R^A_N1a (deferred payload bytes) per ring row, LOW\n")
    for fx in FIXTURES:
        for r in recs[fx]["counters"]["rows"]:
            if r["kind"] == "render_lod0_ring" and r["tier_preset"] == "LOW":
                d = r["bytes_r"] - r["predicates"]["n1a"]["bytes_r_marker_a"]
                print(f"- {fx} {r['focus']}: {d:,} B")
    print()


def section_tiers(rows):
    print("## tiers: extremes over the ring rows\n")
    print("| tier | family | max R^A/col (row) | max R^B/col | max sigma (row) | min sigma (row) |"
          " max R^A/surf |")
    print("|---|---|---|---|---|---|---|")
    for t in TIERS:
        for name, fxs in (("terrain", TERRAIN), ("W-CITY", ["W-CITY"])):
            a = tier_max(rows, t, "ra_col", fxs)
            b = tier_max(rows, t, "rb_col", fxs)
            s = tier_max(rows, t, "sigma", fxs)
            m = tier_min(rows, t, "sigma", fxs)
            q = tier_max(rows, t, "ra_surf", fxs)
            print(f"| {t} | {name} | {a['ra_col']:.3f} ({a['fx']} {a['eye']}) | {b['rb_col']:.3f} |"
                  f" {s['sigma']:.3f} ({s['fx']} {s['eye']}) | {m['sigma']:.3f} ({m['fx']} "
                  f"{m['eye']}) | {q['ra_surf']:.3f} |")
    print()


def section_pool(rows):
    print("## pool: the world pool split per tier (MB unless stated)\n")
    print(f"U = V·(1 − {RHO})/(1 + {ALPHA}); planes = {PLANES_B_PER_SURF}·sigma_max·N0 "
          "(sigma_max over every fixture's ring rows of the tier)\n")
    print("| tier | V | U (live) | per N0 column | C(05) | C(01 shell) | planes | "
          "b0_max with C(05) | b0_max with C(01) |")
    print("|---|---|---|---|---|---|---|---|---|")
    split = {}
    for t in TIERS:
        u = WORLD_POOL[t] * (1 - RHO) / (1 + ALPHA)
        c05, s05 = coarser(t, BK_R05)
        c01, s01 = coarser(t, BK_R01_SHELL)
        smax = tier_max(rows, t, "sigma", FIXTURES)["sigma"]
        planes = PLANES_B_PER_SURF * smax * n0(t)
        b05 = (u - planes - c05) / n0(t)
        b01 = (u - planes - c01) / n0(t)
        split[t] = (u, c05, c01, planes, s05, s01, smax)
        print(f"| {t} | {mb(WORLD_POOL[t])} | {mb(u)} | {u / n0(t):.2f} B | {mb(c05)} | "
              f"{mb(c01)} | {mb(planes)} | {b05:.2f} B | {b01:.2f} B |")
    print("\nNeed with the measured LOD 0 (terrain maximum R^A N1a per column) and planes, "
          "pool = live·(1 + alpha)/(1 − rho):\n")
    print("| tier | b0 measured | LOD 0 + planes live | need with C(05) | over V | "
          "need with C(01) | over V | VRAM reserve |")
    print("|---|---|---|---|---|---|---|---|")
    for t in TIERS:
        u, c05, c01, planes, _, _, _ = split[t]
        b0 = tier_max(rows, t, "ra_col", TERRAIN)["ra_col"]
        lod0 = b0 * n0(t) + planes
        n05 = (lod0 + c05) * (1 + ALPHA) / (1 - RHO)
        n01 = (lod0 + c01) * (1 + ALPHA) / (1 - RHO)
        print(f"| {t} | {b0:.3f} B | {mb(lod0)} | {mb(n05)} | {mb(n05 - WORLD_POOL[t])} | "
              f"{mb(n01)} | {mb(n01 - WORLD_POOL[t])} | {mb(VRAM_RESERVE[t])} |")
    print("\nThe split ADR 0027 adopts (LOD 0 at its allocation b0, planes at the cap, the "
          "coarser levels get the rest):\n")
    print("| tier | b0 alloc | LOD 0 | planes | allocator | destruction reserve | LOD>=1 rest | "
          "per LOD-k column | 05 mean | 01 shell mean | shortfall C(01) pool | "
          "shortfall C(05) pool |")
    print("|---|---|---|---|---|---|---|---|---|---|---|---|")
    for t in TIERS:
        u, c05, c01, planes, s05, s01, _ = split[t]
        lod0 = B0_ALLOC[t] * n0(t)
        rest = u - lod0 - planes
        nk = (LEVELS[t] - 1) * n0(t)
        live_total = u
        alloc = live_total * ALPHA
        reserve = WORLD_POOL[t] * RHO
        sh01 = (c01 - rest) * (1 + ALPHA) / (1 - RHO)
        sh05 = (c05 - rest) * (1 + ALPHA) / (1 - RHO)
        print(f"| {t} | {B0_ALLOC[t]} B | {mb(lod0)} | {mb(planes)} | {mb(alloc)} | "
              f"{mb(reserve)} | {mb(rest)} | {rest / nk:.2f} B | {s05 / (LEVELS[t] - 1):.2f} B | "
              f"{s01 / (LEVELS[t] - 1):.2f} B | {mb(sh01)} | {mb(sh05)} |")
        assert abs(lod0 + planes + rest + alloc + reserve - WORLD_POOL[t]) < 1.0
    print("\nb0 allocation against the measured maximum (headroom, B per column):\n")
    for t in TIERS:
        b0 = tier_max(rows, t, "ra_col", TERRAIN)["ra_col"]
        print(f"- {t}: {B0_ALLOC[t]} − {b0:.3f} = {B0_ALLOC[t] - b0:.3f}")
    print("\nPer surface voxel: b0 alloc / sigma over each tier's ring rows:\n")
    for t in TIERS:
        lo = tier_min(rows, t, "sigma", FIXTURES)["sigma"]
        hi = tier_max(rows, t, "sigma", FIXTURES)["sigma"]
        print(f"- {t}: sigma {lo:.3f}–{hi:.3f}; b0/sigma {B0_ALLOC[t] / hi:.3f}–"
              f"{B0_ALLOC[t] / lo:.3f} B")
    print("\nReport 05 §4.6 at the rings: 05's LOD 0 and coarser levels scaled by ring/disc:\n")
    for t in TIERS:
        c05, _ = coarser(t, BK_R05)
        print(f"- {t}: LOD 0 with N1 {mb(B0_R05_N1 * n0(t))}, without {mb(B0_R05_NO_N1 * n0(t))}; "
              f"coarser {mb(c05)}; total ×1.1 {mb((B0_R05_N1 * n0(t) + c05) * 1.1)}")
    print()


def section_pf7(rows):
    print("## pf7: PF-7 (R) against ring 0, projected to the full ring\n")
    print("| tier | PF-7 (R) | needed occupied/col | fixture rows: occupied/col min–max | "
          "materials-resident/col min–max, marker A | marker B | "
          "N0 min at the lowest occupied/col |")
    print("|---|---|---|---|---|---|---|")
    for t in TIERS:
        need = PF7_R[t] / n0(t)
        sel = [x for x in rows if x["tier"] == t]
        lo = min(sel, key=lambda x: x["occ_col"])
        hi = max(sel, key=lambda x: x["occ_col"])
        mlo = min(x["mat_col"] for x in sel)
        mhi = max(x["mat_col"] for x in sel)
        blo = min(x["mat_col_b"] for x in sel)
        bhi = max(x["mat_col_b"] for x in sel)
        print(f"| {t} | {PF7_R[t]:.0e} | {need:.1f} | {lo['occ_col']:.1f} ({lo['fx']}) – "
              f"{hi['occ_col']:.1f} ({hi['fx']}) | {mlo:.1f} – {mhi:.1f} | {blo:.1f} – {bhi:.1f} | "
              f"{PF7_R[t] / lo['occ_col']:,.0f} |")
    print()
    terr = [x for x in rows if x["fx"] in TERRAIN]
    print(f"terrain family over every tier: occupied/col {min(x['occ_col'] for x in terr):.1f}-"
          f"{max(x['occ_col'] for x in terr):.1f}; materials-resident/col marker A "
          f"{min(x['mat_col'] for x in terr):.1f}-{max(x['mat_col'] for x in terr):.1f}, marker B "
          f"{min(x['mat_col_b'] for x in terr):.1f}-{max(x['mat_col_b'] for x in terr):.1f}")
    city_low = [x["occ_col"] for x in rows if x["fx"] == "W-CITY" and x["tier"] == "LOW"]
    lo = min(city_low)
    need_n0 = PF7_R["LOW"] / lo
    r_min = next(r for r in range(1, 1000) if (2 * r + 1) ** 2 * 4096 >= need_n0)
    print(f"W-CITY LOW occupied/col {lo:.1f}-{max(city_low):.1f}; N0 needed {need_n0:,.0f}; "
          f"smallest R with (2R+1)^2*4096 >= it: {r_min} ({(2 * r_min + 1) ** 2 * 4096:,} columns; "
          f"R - 1 gives {(2 * r_min - 1) ** 2 * 4096:,})")
    print()
    for fx in TERRAIN + ["W-CITY"]:
        for t in TIERS:
            sel = [x for x in rows if x["tier"] == t and x["fx"] == fx]
            lo = min(x["occ_col"] for x in sel)
            m = min(sel, key=lambda x: x["mat_col"])
            print(f"- {fx} {t}: min occupied/col {lo:.1f}; projected (R) = {lo * n0(t):.3e}; "
                  f"PF-7 {'met' if lo * n0(t) >= PF7_R[t] else 'NOT met'}; materials-resident "
                  f"(marker A) min {m['mat_col']:.1f} ({m['eye']}), projected "
                  f"{m['mat_col'] * n0(t):.3e}, "
                  f"{'met' if m['mat_col'] * n0(t) >= PF7_R[t] else 'NOT met'}")
    print()


def section_ram(recs):
    print("## ram: simulation windows (B-0010 Table 5)\n")
    full = SIM_WINDOW_CHUNKS ** 2 * 4096
    best = None
    for fx in FIXTURES:
        for r in recs[fx]["counters"]["rows"]:
            if r["kind"] != "simulation_window":
                continue
            assert r["columns"] <= full, (fx, r["focus"])
            per = r["bytes_r"] / r["columns"]
            per_ra = r["predicates"]["n1a"]["bytes_r_marker_a"] / r["columns"]
            surf = r["bytes_r"] / r["surface_voxels"]
            tag = "full" if r["columns"] == full else "clipped by the extent"
            print(f"- {fx} {r['focus']} ({tag}): columns {r['columns']:,}; R {r['bytes_r']:,} B; "
                  f"R/col {per:.3f}; R^A/col {per_ra:.3f}; R/surf {surf:.3f}")
            if best is None or per > best[0]:
                best = (per, fx, r["focus"])
    per, fx, focus = best
    print(f"\nwindow columns (61 x 61 chunk columns, ADR 0020 §12): {full:,}")
    print(f"max R/col over every window row: {per:.3f} ({fx} {focus})")
    alloc = RAM_WINDOW_ALLOC * full
    print(f"allocation {RAM_WINDOW_ALLOC} B x {full:,} = {mb(alloc)} MB; headroom "
          f"{RAM_WINDOW_ALLOC - per:.3f} B per column\n")
    print("| tier | near field | window alloc | residency tables (05) | cache + journal rest | "
          "05 cache | rest - 05 cache | (near - tables - 05 cache) / window columns |")
    print("|---|---|---|---|---|---|---|---|")
    for t in TIERS:
        rest = RAM_NEAR[t] - alloc - RESIDENCY_TABLES_R05
        derived = (RAM_NEAR[t] - RESIDENCY_TABLES_R05 - CACHE_R05[t]) / full
        print(f"| {t} | {mb(RAM_NEAR[t])} | {mb(alloc)} | {mb(RESIDENCY_TABLES_R05)} | "
              f"{mb(rest)} | {mb(CACHE_R05[t])} | {mb(rest - CACHE_R05[t])} | {derived:.2f} B |")
    print(f"\nRAM reserve: " + ", ".join(f"{t} {mb(RAM_RESERVE[t])} MB" for t in TIERS))
    i2 = []
    for f in FIXTURES:
        w = whole(recs[f])
        saved = w["bytes_r"] - w["ids"]["bytes_r_i2_compacted"]
        i2.append(f"{f} {saved / w['columns']:.3f} B")
    print("I2 (exposed-only ids) per whole-world column: " + ", ".join(i2))
    print()


def whole(rec):
    return next(r for r in rec["counters"]["rows"] if r["kind"] == "whole")


def stat(rec, policy, name, key):
    return rec["counters"]["ds5_storm"]["policies"][policy]["per_blast"][name][key]


def shared(rec, name, key):
    return rec["counters"]["ds5_storm"]["shared"][name][key]


def section_storm(recs):
    print("## storm: exposure work under DS5 (P1 = N1a with the EditReport lists)\n")
    p1 = "p1_n1a_exposure_lists"
    full = max_full_payload_pad16()
    print("| fixture | max X | max W1 upload/blast | max W1 upload/10 blasts | "
          "max exposure_changed | bound = max exposure_changed × full max | "
          "max CoW upload/blast | max touched | max un-deferred | max chunks | "
          "exposure/changed (sums) |")
    print("|---|---|---|---|---|---|---|---|---|---|---|")
    ratios, bounds, und, tch, chunks = [], [], [], [], []
    for fx in FIXTURES:
        r = recs[fx]
        x = stat(r, p1, "exposed_or_invariant_bricks", "max")
        w = stat(r, p1, "w1_extra_upload_bytes_pad16", "max")
        w10 = stat(r, p1, "w1_extra_upload_bytes_pad16", "max_10_consecutive_blasts")
        ec = shared(r, "exposure_changed_bricks", "max")
        cow = shared(r, "cow_upload_bytes_base", "max")
        t = stat(r, p1, "touched_bricks", "max")
        u = stat(r, p1, "un_deferred_bricks", "max")
        ch = stat(r, p1, "chunks_to_regenerate", "max")
        ratio = shared(r, "exposure_changed_bricks", "sum") / shared(r, "changed_bricks", "sum")
        ratios.append(ratio)
        bounds.append(ec * full)
        und.append(u)
        tch.append(t)
        chunks.append(ch)
        print(f"| {fx} | {x} | {w:,} | {w10:,} | {ec} | {ec * full:,} | {cow:,} | {t} | {u} | "
              f"{ch} | {ratio:.4f} |")
    worst_ratio = max(ratios)
    est = DE3_BRICKS_PER_TICK * worst_ratio
    print(f"\nAt DE-3's {DE3_BRICKS_PER_TICK:,} changed bricks per tick and the largest exposure "
          f"ratio {worst_ratio:.4f}: {est:.1f} exposed bricks per tick [EST], ≤ "
          f"{est * full:,.0f} B at {full} B each")
    for t in TIERS:
        alloc = EXPOSURE_SHARE_OF_DE2 * DE2_CAP[t]
        print(f"- {t}: allocation {EXPOSURE_SHARE_OF_DE2:.0%} of DE-2 = {alloc:,.0f} B per frame; "
              f"DS5 bound {max(bounds):,} B is {100 * max(bounds) / alloc:.1f}% of it; DE-3 EST "
              f"{est * full:,.0f} B is {100 * est * full / alloc:.1f}% of it")
    max_x = max(stat(recs[f], p1, "exposed_or_invariant_bricks", "max") for f in FIXTURES)
    print(f"\nbrick_ref patches for exposed bricks: ≤ {max_x * 4} B per blast (4 B each)")
    print("\nW2 (regeneration in the tick), per blast:")
    print(f"- touched deferred bricks (synchronous before the apply, ADR 0010 §5): max {max(tch)}")
    print(f"- un-deferred bricks: max {max(und)}; at {REGEN_BRICKS_PER_S:,} bricks/s per core "
          f"[EST r05]: {1000 * max(und) / REGEN_BRICKS_PER_S:.2f} core-ms; touched alone "
          f"{1000 * max(tch) / REGEN_BRICKS_PER_S:.2f} core-ms")
    lo, hi = max(chunks) * CHUNK_GEN_MS[0], max(chunks) * CHUNK_GEN_MS[1]
    print(f"- chunks to regenerate: max {max(chunks)}; at {CHUNK_GEN_MS[0]}–{CHUNK_GEN_MS[1]} ms "
          f"per chunk [MEAS r05]: {lo:.1f}–{hi:.1f} core-ms")
    print(f"- against LOW's {LOW_HEADROOM_CORE_MS} core-ms of headroom at the streaming target "
          f"(0 at the measured demand)")
    print(f"- per-core rate needed to fit {max(und)} bricks into 1 core-ms: "
          f"{max(und) * 1000:,} bricks/s")
    print("\nR^A over the storm (P1), start → end:")
    for fx in FIXTURES:
        p = recs[fx]["counters"]["ds5_storm"]["policies"][p1]
        print(f"- {fx}: {p['bytes_r_marker_a_at_start']:,} → {p['bytes_r_marker_a_at_end']:,} B")
    print()


def section_levers(recs, rows):
    print("## levers after N1a (whole world, B-0010 Tables 6–8)\n")
    for fx in FIXTURES:
        w = whole(recs[fx])
        ra = w["predicates"]["n1a"]["bytes_r_marker_a"]
        rb = w["predicates"]["n1a"]["bytes_r_marker_b"]
        lay = w["layouts_bytes_r_style"]
        occ8 = lay["occ_aligned_8_partial_only_after_n1a_marker_a"] - ra
        cell = lay["cell_mask_partial_only_after_n1a_marker_a"] - ra
        dd = w["dedup_exact"]["after_n1a"]["bytes_saved"]
        dall = w["dedup_exact"]["all_payloads"]["bytes_saved"]
        i2 = w["ids"]["bytes_r_i2_compacted"] - w["bytes_r"]
        eoc = lay["exposed_only_compaction_after_n1a_marker_a"] - ra
        print(f"- {fx}: occupied per whole-world column {w['occupied_voxels'] / w['columns']:.1f} "
              f"({w['occupied_voxels'] / w['columns'] * 0.025:.2f} m); chunk layers "
              f"{w['chunks'] * 4096 // w['columns']}; exposed-only compaction after N1a {eoc:,} "
              f"({100 * eoc / ra:.1f}% of R^A); occ8 and cell mask per column "
              f"+{occ8 / w['columns']:.3f} / +{cell / w['columns']:.3f} B")
        print(f"- {fx}: R {w['bytes_r']:,}; R^A {ra:,} ({100 * ra / w['bytes_r']:.1f}% of R); "
              f"R^B {rb:,} ({100 * rb / w['bytes_r']:.1f}%); occ8 partial +{occ8:,} "
              f"({100 * occ8 / ra:.2f}% of R^A); cell mask partial +{cell:,} "
              f"({100 * cell / ra:.2f}%); dedup after N1a −{dd:,} ({100 * dd / ra:.1f}% of R^A); "
              f"dedup every payload −{dall:,} ({100 * dall / w['bytes_r']:.1f}% of R); I2 {i2:,} "
              f"({100 * i2 / w['bytes_r']:.2f}% of R)")
    print("\nPer column on the ring rows, marker B and dedup after N1a against marker A, and the "
          "pool bytes of the smallest saving at N0 (live x (1 + alpha)/(1 - rho)):")
    for t in TIERS:
        sel = [x for x in rows if x["tier"] == t and x["fx"] in TERRAIN]
        d = [x["ra_col"] - x["rb_col"] for x in sel]
        dd = [x["dedup_n1a_col"] for x in sel]
        f = n0(t) * (1 + ALPHA) / (1 - RHO)
        print(f"- {t} terrain: R^A - R^B per column {min(d):.3f}-{max(d):.3f} (pool "
              f"{mb(min(d) * f)} MB); dedup after N1a per column {min(dd):.3f}-{max(dd):.3f} "
              f"(pool {mb(min(dd) * f)} MB)")
    print("\nLayout variants after N1a on partial bricks (Decision 8), per ring-row column on the "
          "terrain family, and R^A N1a plus the variant on each tier's largest row against b0:")
    for t in TIERS:
        sel = [x for x in rows if x["tier"] == t and x["fx"] in TERRAIN]
        top = tier_max(rows, t, "ra_col", TERRAIN)
        for name, key in (("occ_aligned_8", "occ8_col"), ("cell mask", "cell_col")):
            worst = max(sel, key=lambda x: x["ra_col"] + x[key])
            v = worst["ra_col"] + worst[key]
            print(f"- {t} {name}: +{min(x[key] for x in sel):.3f}-{max(x[key] for x in sel):.3f} "
                  f"B per column; on the largest row ({top['fx']} {top['eye']}) +{top[key]:.3f}; "
                  f"largest R^A + variant {v:.4f} ({worst['fx']} {worst['eye']}) against b0 "
                  f"{B0_ALLOC[t]}: {'exceeds' if v > B0_ALLOC[t] else 'fits'} by "
                  f"{abs(v - B0_ALLOC[t]):.4f}")
    print()


def section_deep():
    print("## deep: bytes per column per fully deferred Node chunk layer (ADR 0020 §4)\n")
    a = 8 + 144 + pad16(8 * 512)
    b = 8 + 144 + 64 + pad16(0)
    u = 8
    for name, v in (("marker A", a), ("marker B", b), ("Uniform entry", u)):
        print(f"- {name}: {v:,} B per chunk; {v / 4096:.4f} B per column per chunk layer; "
              f"{v / 4096 / 1.6:.4f} B per column per metre of depth")
    print()


def section_review(recs, rows):
    """Figures of the independent review (ADR 0027 revision 2) for options the ADR does not take
    and costs it does not count. Not ADR decisions: inputs for its author and the lead."""
    print("## review: options and costs outside ADR 0027's decisions (independent review)\n")
    grow = (1 + ALPHA) / (1 - RHO)  # live bytes to pool bytes, as section `pool`
    print("Annular LOD >= 1 rings (ADR 0020 §12 freezes `Full`; `Annular` needs an ADR): ring k "
          "drops the R x R LOD-k chunk columns that ring k - 1 covers, a share R^2/(2R + 1)^2 of "
          "each coarser level; pool saved against the shortfall of section `pool`:\n")
    for t in TIERS:
        r = RING_R[t]
        hole = r * r / (2 * r + 1) ** 2
        u = WORLD_POOL[t] * (1 - RHO) / (1 + ALPHA)
        smax = tier_max(rows, t, "sigma", FIXTURES)["sigma"]
        rest = u - B0_ALLOC[t] * n0(t) - PLANES_B_PER_SURF * smax * n0(t)
        parts = []
        for name, bk in (("01", BK_R01_SHELL), ("05", BK_R05)):
            c, _ = coarser(t, bk)
            saved = hole * c * grow
            short = (c - rest) * grow
            parts.append(f"with {name}'s figures saves {mb(saved)} MB of pool against a shortfall "
                         f"of {mb(short)} MB ({mb(saved - short)} left)")
        print(f"- {t}: hole share {hole:.4f}; " + "; ".join(parts))
    print("\nOne extra vista ring at the frozen ring size (N0 columns at 7 B [EST r01]), pool "
          "bytes:\n")
    for t in TIERS:
        one = n0(t) * BK_REST * grow
        print(f"- {t}: one ring {mb(one)} MB; three rings {mb(3 * one)} MB")
    print("\nDeep multi-material solid inside the ring-0 cube (ring 0 spans R chunk layers below "
          "the eye's chunk), B per LOD 0 column if every such layer is a fully deferred Node "
          "chunk:\n")
    a = 8 + 144 + pad16(8 * 512)
    b = 8 + 144 + 64
    for t in TIERS:
        r = RING_R[t]
        print(f"- {t}: {r} layers; marker A {r * a / 4096:.2f} B; marker B {r * b / 4096:.2f} B; "
              f"a chunk-level Uniform-kind entry {r * 8 / 4096:.2f} B per column")
    print("\nPer-id dense arrays outside R (ADR 0006 §1: generation 2 B per `BrickId`; the M5 "
          "`light_page` 4 B per id, B-0010 `ids`):\n")
    for t in TIERS:
        sel = [x for x in recs_rows(recs, "render_lod0_ring") if x["tier_preset"] == t
               and x["fx"] in TERRAIN]
        g = [x["ids"]["generation_bytes_every_brick"] / x["columns"] for x in sel]
        print(f"- {t} ring rows, terrain: generation {min(g):.3f}-{max(g):.3f} B per column; at "
              f"N0 as pool {mb(max(g) * n0(t) * grow)} MB; `light_page` adds "
              f"{mb(2 * max(g) * n0(t) * grow)} MB")
    city = [x["ids"]["generation_bytes_every_brick"] / x["columns"]
            for x in recs_rows(recs, "render_lod0_ring") if x["fx"] == "W-CITY"]
    print(f"- W-CITY ring rows: generation {min(city):.3f}-{max(city):.3f} B per column")
    def with_gen(x):
        return (x["bytes_r"] + x["ids"]["generation_bytes_every_brick"]) / x["columns"]

    top = max(recs_rows(recs, "simulation_window"), key=with_gen)
    print(f"- simulation windows: R plus generation at most {with_gen(top):.3f} B per window "
          f"column ({top['fx']} {top['focus']}) against ME-3b's {RAM_WINDOW_ALLOC} B")
    print("\nRing-edge bricks whose outer face neighbour lies outside the ring (Decision 4 (a): "
          "counted as empty, so not deferred), share of the ring's columns:\n")
    for t in TIERS:
        side = (2 * RING_R[t] + 1) * 8
        share = 1 - ((side - 2) / side) ** 2
        d = [x["r_col"] - x["ra_col"] for x in rows if x["tier"] == t and x["fx"] in TERRAIN]
        print(f"- {t}: {100 * share:.2f}% of columns; at most {share * max(d):.3f} B per column "
              f"(share x the largest R - R^A per column)")
    print()


def recs_rows(recs, kind):
    out = []
    for fx in FIXTURES:
        for r in recs[fx]["counters"]["rows"]:
            if r["kind"] == kind:
                out.append(dict(r, fx=fx))
    return out


def main():
    args = sys.argv[1:]
    root = "docs/benchmarks/results/0010-budget"
    if args and os.path.isdir(args[0]):
        root = args.pop(0)
    sections = args or ["inputs", "rings", "ring-deferred", "tiers", "pool", "pf7", "ram", "storm",
                        "levers", "deep", "review"]
    recs = {fx: load(root, fx) for fx in FIXTURES}
    rows = ring_rows(recs)
    for s in sections:
        if s == "inputs":
            section_inputs(recs)
        elif s == "rings":
            section_rings(rows)
        elif s == "ring-deferred":
            section_ring_deferred(recs)
        elif s == "tiers":
            section_tiers(rows)
        elif s == "pool":
            section_pool(rows)
        elif s == "pf7":
            section_pf7(rows)
        elif s == "ram":
            section_ram(recs)
        elif s == "storm":
            section_storm(recs)
        elif s == "levers":
            section_levers(recs, rows)
        elif s == "deep":
            section_deep()
        elif s == "review":
            section_review(recs, rows)
        else:
            sys.exit(f"unknown section {s}")


if __name__ == "__main__":
    main()
