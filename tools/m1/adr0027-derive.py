#!/usr/bin/env python3
"""Derived numbers of ADR 0027 (resident and VRAM budgets) from B-0010's raw records.

Usage: tools/m1/adr0027-derive.py [RESULTS_DIR] [SECTION ...]

RESULTS_DIR defaults to docs/benchmarks/results/0010-budget (one directory per fixture, each with
the `budget.json` that `tools/m1/stage-c.sh RESULTS_DIR -- --only budget` wrote). SECTION is any
of: inputs, rings, ring-deferred, tiers, ring, ids, pool, pf7, ram, storm, levers, deep, annular,
vista, edges (default: all). `review` is an alias for ring, ids, deep, annular, vista and edges, the
sections that hold the independent reviews' figures (ADR 0027 revisions 2 to 4).

Standard library only. Every number printed is either a counter read from the records or
arithmetic on those counters and on the constants below, each of which names its source. Units:
B = byte, MB = 10^6 B, GB = 10^9 B (report 05 §4.6's convention).
"""

import json
import math
import os
import sys
from fractions import Fraction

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
# ADR 0027's LOD 0 allocation b0, B per LOD 0 column: Decision 10's rule (the worst modelled ring
# row plus at least 0.1 B, rounded up to a multiple of 0.5 B). Revision 4 (finding C01): the
# modelled ring row counts ring 0's whole dense chunk-entry table (ADR 0020 §12: 2R + 1 entries of
# 8 B per chunk column) and E13's ring-edge estimate (section `ring`). Revision 3 counted only the
# fixtures' in-extent chunk layers (B0_ALLOC_REV3, kept for comparison).
B0_ALLOC = {"LOW": 13.5, "MID": 12.0, "HIGH": 11.5}
B0_ALLOC_REV3 = {"LOW": 13.0, "MID": 11.5, "HIGH": 11.0}
# ME-3a (ii)'s whole-fixture limit: the same rule over the whole-fixture rows (not a ring).
WHOLE_ALLOC = 11.0
# ADR 0020 §4: a chunk entry is 8 B; §12: ring k is a dense toroidal cube of 2R + 1 chunks per axis.
ENTRY_B = 8
# ADR 0027's RAM allocation for the simulation window, B per column (the measured maximum plus
# at least 0.1 B, rounded up to a multiple of 0.5 B, as B0_ALLOC).
RAM_WINDOW_ALLOC = 24.0
# ADR 0020 §12: the default window (half-width 1,920 voxels) covers 61 x 61 chunk columns.
SIM_WINDOW_CHUNKS = 61
# ADR 0027's exposure-content upload allocation: share of DE-2's per-frame cap.
EXPOSURE_SHARE_OF_DE2 = 0.02
# Per-id dense arrays (ADR 0006 §1; ADR 0020 §6: generation is a u16 per `BrickId`; report 04 §6.3:
# `light_page` is a u32 per brick, from M5). B-0010's `ids.generation_bytes_every_brick` is 2 B per
# non-empty brick.
GEN_B_PER_ID = 2
LIGHT_PAGE_B_PER_ID = 4
# Report 04 §4.5 [EST r04]: the lighting pool's "brick -> page indirection" line (4 B per resident
# brick, about 2 M bricks); ARCHITECTURE §8.3's lighting pool [EST r04: 95 / 200 / 640 MB].
R04_INDIRECTION = {"LOW": 8e6, "MID": 8e6, "HIGH": 16e6}
LIGHTING_POOL = {"LOW": 100e6, "MID": 200e6, "HIGH": 650e6}
R04_LIGHTING_TOTAL = {"LOW": 95e6, "MID": 200e6, "HIGH": 640e6}
# c-gpu F2 (docs/research/critiques/gpu-performance.md F2 item 3, quoted in ADR 0006's Context)
# [EST c-gpu F2]: `light_page` keyed by a dense brick count of about 2.6 M / 9.4 M / 32 M bricks
# costs 10 / 37 / 128 MB, its correction of r04's 8 / 8 / 16 MB.
CGPU_F2_LINE = {"LOW": 10e6, "MID": 37e6, "HIGH": 128e6}
CGPU_F2_BRICKS = {"LOW": 2.6e6, "MID": 9.4e6, "HIGH": 32e6}
# ADR 0023 §12 item 8 [DERIVED ADR 0023]: one extra vista ring, live MB, under 05's full windows
# and under 01's annular estimate.
VISTA_RING_ADR0023_R05 = {"LOW": 40.7e6, "MID": 162.7e6, "HIGH": 650.8e6}
VISTA_RING_ADR0023_R01 = {"LOW": 30.5e6, "MID": 122.0e6, "HIGH": 488.1e6}
# A LOD 0 chunk is 64 voxels of 2.5 cm, 1.6 m on a side.
CHUNK_M = 1.6
CHUNK_VOXELS = 64
# ADR 0020 §6: a Uniform chunk takes 512 consecutive ids; a chunk is 4,096 columns in plan.
IDS_PER_CHUNK = 512
COLUMNS_PER_CHUNK = 4096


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


def edge_share(tier):
    """Share of ring 0's brick columns on its lateral faces (one brick column deep), section
    `edges`: Decision 4 (a) on resident data cannot see their outer face neighbour."""
    side = (2 * RING_R[tier] + 1) * 8
    return 1 - ((side - 2) / side) ** 2


def edge_share_exact(tier):
    """edge_share as an exact fraction (for exact ties between rows)."""
    side = (2 * RING_R[tier] + 1) * 8
    return 1 - Fraction(side - 2, side) ** 2


def lateral_chunk_share(tier):
    """Share of ring 0's chunk columns on its lateral faces: 8R of (2R + 1)^2 (section `deep`)."""
    r = RING_R[tier]
    return 8 * r / (2 * r + 1) ** 2


def table_col(tier):
    """Ring 0's dense chunk-entry table per LOD 0 column: 2R + 1 entries of 8 B per chunk column
    (ADR 0020 §4, §12)."""
    return (2 * RING_R[tier] + 1) * ENTRY_B / COLUMNS_PER_CHUNK


def alloc_rule(x):
    """ADR 0027 Decision 10's rule: the measured maximum plus at least 0.1 B, rounded up to a
    multiple of 0.5 B."""
    return math.ceil((x + 0.1) / 0.5) * 0.5


def grow():
    """Live bytes to world-pool bytes: allocator overhead and the 10% destruction reserve."""
    return (1 + ALPHA) / (1 - RHO)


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
            t = r["tier_preset"]
            assert r["meta"]["ring_radius_chunks"] == RING_R[t], (fx, r["focus"])
            p = r["predicates"]["n1a"]
            c, s, o = r["columns"], r["surface_voxels"], r["occupied_voxels"]
            # Chunk layers the row holds (the fixture's extent): chunks per chunk column.
            assert (r["chunks"] * COLUMNS_PER_CHUNK) % c == 0, (fx, r["focus"])
            layers = r["chunks"] * COLUMNS_PER_CHUNK // c
            # Revision 4 (finding C01): the entries of ring 0's dense table outside the extent
            # (air above; Uniform or F9 (c) solid below: entries only, no payload).
            extra = (2 * RING_R[t] + 1 - layers) * ENTRY_B / COLUMNS_PER_CHUNK
            # Second check of revision 4 (finding C4-2): the ring's layers below the extent's
            # floor, from the eye's chunk layer (ring 0 spans [c - R, c + R] vertically, ADR 0020
            # §12). The ring always spans the extent's whole height here.
            w = recs[fx]["world"]
            y0, ny = w["extent_min_chunk"][1], w["extent_size_chunks"][1]
            cy = r["meta"]["eye_voxel"][1] // CHUNK_VOXELS
            below = max(0, y0 - (cy - RING_R[t]))
            above = max(0, (cy + RING_R[t]) - (y0 + ny - 1))
            assert layers == ny and below + layers + above == 2 * RING_R[t] + 1, (fx, r["focus"])
            ra_col = p["bytes_r_marker_a"] / c
            # E13's ring-edge estimate on this row: the lateral-face share of its deferred
            # payload bytes per column.
            edge = edge_share(t) * (r["bytes_r"] - p["bytes_r_marker_a"]) / c
            # The same modelled row as an exact fraction, to name exact ties (finding C4-10).
            exact = (Fraction(p["bytes_r_marker_a"], c)
                     + Fraction((2 * RING_R[t] + 1 - layers) * ENTRY_B, COLUMNS_PER_CHUNK)
                     + edge_share_exact(t) * Fraction(r["bytes_r"] - p["bytes_r_marker_a"], c))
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
                # Per-id dense arrays outside R (ADR 0006 §1): generation, 2 B per id.
                "gen_col": r["ids"]["generation_bytes_every_brick"] / c,
                "gen_exact": Fraction(r["ids"]["generation_bytes_every_brick"], c),
                "exposed_col": r["ids"]["exposed_bricks"] / c,
                "nonempty_col": r["nonempty_bricks"] / c,
                "deferred_col": p["deferred_bricks"] / c,
                "deferred_payload_col": p["deferred_payload_bricks"] / c,
                # Revision 4: the modelled ring row (a world that fills ring 0).
                "layers": layers, "extra_col": extra, "fill_col": ra_col + extra,
                "edge_col": edge, "fill_edge_col": ra_col + extra + edge,
                "fill_edge_surf": (ra_col + extra + edge) / (s / c),
                "fill_edge_exact": exact, "below": below, "above": above,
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


def b0_worst(rows, tier, key="fill_edge_col"):
    """The tier's worst modelled terrain ring row (Decision 10's rule, revision 4)."""
    return tier_max(rows, tier, key, TERRAIN)


def b0_worst_ties(rows, tier):
    """Every terrain ring row of the tier whose modelled value equals the worst exactly
    (finding C4-10), named fixture and eye."""
    sel = [x for x in rows if x["tier"] == tier and x["fx"] in TERRAIN]
    top = max(x["fill_edge_exact"] for x in sel)
    return [f"{x['fx']} {x['eye']}" for x in sel if x["fill_edge_exact"] == top]


def section_ring(recs, rows):
    print("## ring: ring 0's dense chunk-entry table and b0 (revision 4, finding C01)\n")
    print("Ring 0 is the dense toroidal cube [c - R, c + R]^3 of ADR 0020 §12: 2R + 1 entries of "
          f"{ENTRY_B} B per chunk column, whatever the content. B-0010's ring rows hold only the "
          "fixture's in-extent chunk layers (8 on W-TG and W-RUB-M1, 16 on W-CITY and W-TG-L; "
          "chunks per chunk column of each row). The modelled ring row of a world that fills the "
          "ring adds the entries outside the extent (air above; Uniform or F9 (c) solid below: "
          "entries only, no payload) and E13's ring-edge estimate (the lateral-face share of the "
          "row's deferred payload bytes, section `edges`), which Decision 12's protocol measures "
          "whenever Decision 4 (a) is evaluated on resident data.\n")
    print("| tier | 2R + 1 | entries per LOD 0 column | whole table live at N0 | (2R+1)^3 x 8 B | "
          "lateral edge share |")
    print("|---|---|---|---|---|---|")
    for t in TIERS:
        w = 2 * RING_R[t] + 1
        print(f"| {t} | {w} | {table_col(t):.3f} B | {mb(table_col(t) * n0(t))} MB | "
              f"{w ** 3 * ENTRY_B:,} B | {100 * edge_share(t):.2f}% |")
    print("\nPer ring row (B per in-extent column):\n")
    print("| fixture | tier | eye | layers | entries outside the extent | R^A N1a in extent | "
          "filled ring | edge estimate | filled ring + edge | per surface voxel |")
    print("|---|---|---|---|---|---|---|---|---|---|")
    for x in rows:
        print(f"| {x['fx']} | {x['tier']} | {x['eye']} | {x['layers']} | {x['extra_col']:.3f} | "
              f"{x['ra_col']:.3f} | {x['fill_col']:.3f} | {x['edge_col']:.3f} | "
              f"{x['fill_edge_col']:.3f} | {x['fill_edge_surf']:.3f} |")
    print("\nb0 by Decision 10's rule (the tier's worst terrain row plus at least 0.1 B, rounded "
          "up to a multiple of 0.5 B):\n")
    print("| tier | worst in-extent row (revision 3) | rule | worst filled row | rule | worst "
          "filled row + edge (row) | rule = b0 | b0 - worst | live change vs revision 3 | "
          "W-CITY worst filled + edge | worst per surface voxel, terrain / W-CITY |")
    print("|---|---|---|---|---|---|---|---|---|---|---|")
    for t in TIERS:
        a = b0_worst(rows, t, "ra_col")
        f = b0_worst(rows, t, "fill_col")
        e = b0_worst(rows, t)
        assert B0_ALLOC_REV3[t] == alloc_rule(a["ra_col"]), t
        assert B0_ALLOC[t] == alloc_rule(e["fill_edge_col"]), t
        city = tier_max(rows, t, "fill_edge_col", ["W-CITY"])
        qs = tier_max(rows, t, "fill_edge_surf", TERRAIN)["fill_edge_surf"]
        qc = tier_max(rows, t, "fill_edge_surf", ["W-CITY"])["fill_edge_surf"]
        tie = b0_worst_ties(rows, t)
        assert f"{e['fx']} {e['eye']}" == tie[0], (t, tie)
        print(f"| {t} | {a['ra_col']:.3f} | {alloc_rule(a['ra_col'])} | {f['fill_col']:.3f} | "
              f"{alloc_rule(f['fill_col'])} | {e['fill_edge_col']:.3f} ({' = '.join(tie)}"
              f"{', an exact tie' if len(tie) > 1 else ''}) | "
              f"{B0_ALLOC[t]} | {B0_ALLOC[t] - e['fill_edge_col']:.3f} | "
              f"+{mb((B0_ALLOC[t] - B0_ALLOC_REV3[t]) * n0(t))} MB | "
              f"{city['fill_edge_col']:.3f} | {qs:.3f} / {qc:.3f} |")
    sv = [x["fill_edge_surf"] for x in rows]
    sc = [x["fill_edge_col"] for x in rows if x["fx"] == "W-CITY"]
    print(f"\nOver every ring row: filled ring + edge {min(sv):.3f}-{max(sv):.3f} B per surface "
          f"voxel; W-CITY {min(sc):.3f}-{max(sc):.3f} B per column")
    print("\nWhole fixture (not a ring: its rows hold every chunk of the extent), R^A N1a per "
          "column:\n")
    wv = []
    for fx in FIXTURES:
        w = whole(recs[fx])
        v = w["predicates"]["n1a"]["bytes_r_marker_a"] / w["columns"]
        wv.append(v)
        print(f"- {fx}: {v:.3f} B per column; {w['chunks'] * COLUMNS_PER_CHUNK // w['columns']} "
              "chunk layers")
    assert WHOLE_ALLOC == alloc_rule(max(wv)), max(wv)
    print(f"- largest {max(wv):.3f} B; the rule gives {alloc_rule(max(wv))} B (ME-3a (ii)'s "
          "whole-fixture limit)")
    print("\nLever: a sparse or column-ranged GPU chunk-entry table (M3 `vx-gpu`), bounded by "
          "B-0010's in-extent rows (it cannot drop a layer the content occupies). Saving per "
          "column on the terrain rows (16-layer to 8-layer rows), at most: in a world that fills "
          "the ring the solid below the extent is content, whose entries a content-sparse table "
          "keeps (second check of revision 4, finding C4-6); its pool bytes at N0 (live x "
          "(1 + alpha)/(1 - rho)), and b0 by the rule on in-extent rows with the edge "
          "estimate:\n")
    for t in TIERS:
        sel = [x for x in rows if x["tier"] == t and x["fx"] in TERRAIN]
        lo = min(x["extra_col"] for x in sel)
        hi = max(x["extra_col"] for x in sel)
        top = max(sel, key=lambda x: x["ra_col"] + x["edge_col"])
        v = top["ra_col"] + top["edge_col"]
        print(f"- {t}: at most {lo:.3f}-{hi:.3f} B per column; pool {mb(lo * n0(t) * grow())}-"
              f"{mb(hi * n0(t) * grow())} MB; in-extent + edge worst {v:.3f} ({top['fx']} "
              f"{top['eye']}), rule {alloc_rule(v)} B")
    print()


def gen_alloc(rows, tier):
    """LOD 0 generation allocation per ring column: Decision 10's rule over every fixture's ring
    rows of the tier (revision 3, finding R11)."""
    return alloc_rule(tier_max(rows, tier, "gen_col", FIXTURES)["gen_col"])


def adopted_split(rows, tier, with_gen=True, b0=None):
    """The world pool split ADR 0027 Decision 10 adopts: LOD 0 at b0, the LOD 0 generation array
    at its allocation (revision 3; `with_gen=False` gives revision 2's split), planes at ME-6's
    cap, allocator overhead and the destruction reserve; the coarser levels get the rest.
    `b0` defaults to revision 4's B0_ALLOC; B0_ALLOC_REV3 gives revisions 2 and 3."""
    b0 = B0_ALLOC if b0 is None else b0
    u = WORLD_POOL[tier] * (1 - RHO) / (1 + ALPHA)
    lod0 = b0[tier] * n0(tier)
    gen = gen_alloc(rows, tier) * n0(tier) if with_gen else 0.0
    smax = tier_max(rows, tier, "sigma", FIXTURES)["sigma"]
    planes = PLANES_B_PER_SURF * smax * n0(tier)
    rest = u - lod0 - gen - planes
    nk = (LEVELS[tier] - 1) * n0(tier)
    c05, s05 = coarser(tier, BK_R05)
    c01, s01 = coarser(tier, BK_R01_SHELL)
    return {
        "u": u, "lod0": lod0, "gen": gen, "planes": planes, "rest": rest, "nk": nk,
        "per_k": rest / nk, "c05": c05, "c01": c01, "s05": s05, "s01": s01,
        "alloc": u * ALPHA, "reserve": WORLD_POOL[tier] * RHO,
        "sh01": (c01 - rest) * grow(), "sh05": (c05 - rest) * grow(),
    }


def window_rows(recs):
    return [dict(r, fx=fx) for fx in FIXTURES for r in recs[fx]["counters"]["rows"]
            if r["kind"] == "simulation_window"]


def section_ids(recs, rows):
    print("## ids: per-id dense arrays outside R (ADR 0006 §1; ADR 0020 §6)\n")
    print(f"Generation: {GEN_B_PER_ID} B per `BrickId`, every non-empty brick (B-0010 "
          f"`ids.generation_bytes_every_brick`); `light_page`: {LIGHT_PAGE_B_PER_ID} B per id "
          "from M5 [r04 §6.3]. Neither is in R. Pool bytes = live x (1 + alpha)/(1 - rho).\n")
    print("| tier | generation/col, terrain ring rows | W-CITY ring rows | max (row) | allocation "
          "(Decision 10's rule) | LOD 0 generation live at N0, MB | as world-pool bytes, MB | "
          "`light_page` live at N0 (2 x max generation), MB | r04's indirection line, MB | "
          "ratio | `light_page` for exposed bricks only, live MB |")
    print("|---|---|---|---|---|---|---|---|---|---|---|")
    for t in TIERS:
        terr = [x["gen_col"] for x in rows if x["tier"] == t and x["fx"] in TERRAIN]
        city = [x["gen_col"] for x in rows if x["tier"] == t and x["fx"] == "W-CITY"]
        top = tier_max(rows, t, "gen_col", FIXTURES)
        a = gen_alloc(rows, t)
        live = a * n0(t)
        lp = LIGHT_PAGE_B_PER_ID / GEN_B_PER_ID * top["gen_col"] * n0(t)
        ex = LIGHT_PAGE_B_PER_ID * tier_max(rows, t, "exposed_col", FIXTURES)["exposed_col"] * n0(t)
        print(f"| {t} | {min(terr):.3f}-{max(terr):.3f} | {min(city):.3f}-{max(city):.3f} | "
              f"{top['gen_col']:.4f} ({top['fx']} {top['eye']}) | {a} B | {mb(live)} | "
              f"{mb(live * grow())} | {mb(lp)} | {mb(R04_INDIRECTION[t])} | "
              f"{lp / R04_INDIRECTION[t]:.1f} | {mb(ex)} |")
    print("\nSimulation windows (the CPU store holds generation: ADR 0020 §6, `vx-voxel` "
          "`IdAllocator`):\n")
    w = window_rows(recs)
    g = [x["ids"]["generation_bytes_every_brick"] / x["columns"] for x in w]
    top = max(w, key=lambda x: x["ids"]["generation_bytes_every_brick"] / x["columns"])
    both = max(w, key=lambda x: (x["bytes_r"] + x["ids"]["generation_bytes_every_brick"])
               / x["columns"])
    full = SIM_WINDOW_CHUNKS ** 2 * 4096
    ga = alloc_rule(max(g))
    print(f"- generation per window column {min(g):.3f}-{max(g):.3f} (max {top['fx']} "
          f"{top['focus']}); allocation by the rule {ga} B; x {full:,} columns = "
          f"{mb(ga * full)} MB")
    for name, fxs in (("W-TG family", TERRAIN), ("W-CITY", ["W-CITY"])):
        sel = [x for x in w if x["fx"] in fxs]
        gg = [x["ids"]["generation_bytes_every_brick"] / x["columns"] for x in sel]
        ff = [x["bytes_r"] / x["columns"] for x in sel if x["columns"] == full]
        cc = [x["bytes_r"] / x["columns"] for x in sel if x["columns"] < full]
        cols = [x["columns"] for x in sel if x["columns"] < full]
        print(f"  - {name}: generation {min(gg):.3f}-{max(gg):.3f} B per window column; R per "
              f"column {min(ff):.3f}-{max(ff):.3f} on full windows"
              + (f", {min(cc):.3f}-{max(cc):.3f} on windows clipped by the extent "
                 f"({min(cols):,}-{max(cols):,} columns)" if cc else ""))
    print(f"- R plus generation at most "
          f"{(both['bytes_r'] + both['ids']['generation_bytes_every_brick']) / both['columns']:.3f}"
          f" B per window column ({both['fx']} {both['focus']}), against ME-3b's "
          f"{RAM_WINDOW_ALLOC} B on R alone")
    print("\nDeep solid: a Uniform chunk (512 ids, ADR 0020 §6) or a Node chunk whose 512 bricks "
          "all keep ids, per chunk layer and over ring 0's R layers below the eye's chunk:\n")
    per_layer = IDS_PER_CHUNK * GEN_B_PER_ID / COLUMNS_PER_CHUNK
    print(f"- generation {IDS_PER_CHUNK * GEN_B_PER_ID:,} B per chunk, {per_layer:.2f} B per "
          f"column per chunk layer; `light_page` {IDS_PER_CHUNK * LIGHT_PAGE_B_PER_ID:,} B per "
          "chunk, "
          f"{IDS_PER_CHUNK * LIGHT_PAGE_B_PER_ID / COLUMNS_PER_CHUNK:.2f} B per column per layer")
    for t in TIERS:
        r = RING_R[t]
        print(f"- {t}: {r} layers: generation {r * per_layer:.2f} B per column; `light_page` "
              f"{r * per_layer * LIGHT_PAGE_B_PER_ID / GEN_B_PER_ID:.2f} B per column")
    print("\nRevision 4 (finding R12): the LOD 0 generation row's headroom (Decision 10's "
          "allocation minus the largest ring row) in chunk layers whose bricks keep ids; an F9 (c) "
          "entry holds no ids (bits 32-63 hold u32::MAX), so it needs none:\n")
    for t in TIERS:
        g = tier_max(rows, t, "gen_col", FIXTURES)["gen_col"]
        room = alloc_rule(g) - g
        print(f"- {t}: allocation {alloc_rule(g):.1f} B, largest {g:.3f} B, headroom {room:.3f} B; "
              f"{math.floor(room / per_layer)} chunk layers with ids fit ({per_layer:.2f} B each)")
    print("\n`light_page` and the lighting pool (revision 4, finding C03). Ring 0's ids at N0 (the "
          "largest generation row / 2 B) against c-gpu F2's dense count; the need at one entry per "
          "id and per exposed brick against r04's line and c-gpu F2's corrected line; the "
          "lighting row's slack (ARCHITECTURE §8.3's row - r04 §4.5's total); what re-sizing the "
          "lighting row within ME-1 takes from the VRAM reserve = max(0, need - r04's line - "
          "slack), LOD 0's ring 0 alone (the coarser levels come on top):\n")
    print("| tier | ring 0 ids, M | c-gpu F2 bricks, M | ratio | per id, MB | exposed only, MB | "
          "r04 line | c-gpu F2 line | per id / c-gpu F2 | per id / r04 | need - r04 line, per id "
          "/ exposed | lighting row slack | claim on the VRAM reserve, per id / exposed |")
    print("|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for t in TIERS:
        top = tier_max(rows, t, "gen_col", FIXTURES)
        ids = top["gen_col"] / GEN_B_PER_ID * n0(t)
        lp = LIGHT_PAGE_B_PER_ID * ids
        ex = LIGHT_PAGE_B_PER_ID * tier_max(rows, t, "exposed_col", FIXTURES)["exposed_col"] * n0(t)
        slack = LIGHTING_POOL[t] - R04_LIGHTING_TOTAL[t]
        c1 = max(0.0, lp - R04_INDIRECTION[t] - slack)
        c2 = max(0.0, ex - R04_INDIRECTION[t] - slack)
        print(f"| {t} | {ids / 1e6:.2f} | {CGPU_F2_BRICKS[t] / 1e6:.1f} | "
              f"{ids / CGPU_F2_BRICKS[t]:.2f} | {mb(lp)} | {mb(ex)} | {mb(R04_INDIRECTION[t])} | "
              f"{mb(CGPU_F2_LINE[t])} | {lp / CGPU_F2_LINE[t]:.2f} | "
              f"{lp / R04_INDIRECTION[t]:.1f} | +{mb(lp - R04_INDIRECTION[t])} / "
              f"{'+' if ex >= R04_INDIRECTION[t] else ''}{mb(ex - R04_INDIRECTION[t])} | "
              f"{mb(slack)} | {mb(c1)} / {mb(c2)} |")
    print("\nc-gpu F2's corrected line against r04's line and the lighting row's slack: "
          + "; ".join(f"{t} +{mb(CGPU_F2_LINE[t] - R04_INDIRECTION[t])} MB against "
                      f"{mb(LIGHTING_POOL[t] - R04_LIGHTING_TOTAL[t])} MB" for t in TIERS))
    out = []
    for t in TIERS:
        past = R04_INDIRECTION[t] + LIGHTING_POOL[t] - R04_LIGHTING_TOTAL[t]
        out.append(f"{t} past {mb(past)} MB, c-gpu F2's line claims "
                   f"{mb(max(0.0, CGPU_F2_LINE[t] - past))} MB")
    print("\nSecond check of revision 4 (finding C4-1): `light_page` claims the VRAM reserve past "
          "r04's line plus the lighting row's slack; what c-gpu F2's line alone would claim: "
          + "; ".join(out))
    print("\nWhole-world generation (revision 4, finding C04): `vx-voxel`'s `IdAllocator` keeps "
          "one u16 per id ever allocated (`gens`, length `next`), world-wide; B-0010's whole "
          "rows:\n")
    for fx in FIXTURES:
        wr = whole(recs[fx])
        g = wr["ids"]["generation_bytes_every_brick"]
        print(f"- {fx}: {g // GEN_B_PER_ID:,} ids, {g:,} B of generation ({mb(g)} MB), "
              f"{g / wr['columns']:.3f} B per whole-world column")
    print("\nSecond check of revision 4 (finding C4-2): the modelled ring rows (section `ring`) "
          "count the solid below the extent as entries only. The generation row and the "
          "`light_page` counts above come from the in-extent rows, so for a world that fills the "
          "ring they hold only if that solid holds no ids in the GPU form (F9 (c) entries; an "
          "exposed-only id policy). Ring layers below the extent's floor per row (R - the eye's "
          "chunk layer), and what they add per column if their chunks keep ADR 0020 §6's 512 ids "
          f"each ({per_layer:.2f} B of generation, "
          f"{per_layer * LIGHT_PAGE_B_PER_ID / GEN_B_PER_ID:.2f} B of `light_page` per layer):\n")
    print("| tier | layers below, terrain rows | W-CITY rows | generation with ids, terrain | "
          "`light_page` with ids, terrain | generation with ids, W-CITY | in-extent generation "
          "plus the layers below with ids, largest row (row) | Decision 10's rule on it | live "
          "at N0, MB |")
    print("|---|---|---|---|---|---|---|---|---|")
    for t in TIERS:
        terr = [x["below"] for x in rows if x["tier"] == t and x["fx"] in TERRAIN]
        city = [x["below"] for x in rows if x["tier"] == t and x["fx"] == "W-CITY"]
        sel = [x for x in rows if x["tier"] == t]
        top = max(sel, key=lambda x: x["gen_col"] + x["below"] * per_layer)
        v = top["gen_col"] + top["below"] * per_layer
        lp = per_layer * LIGHT_PAGE_B_PER_ID / GEN_B_PER_ID
        print(f"| {t} | {min(terr)}-{max(terr)} | {min(city)}-{max(city)} | "
              f"{min(terr) * per_layer:.2f}-{max(terr) * per_layer:.2f} B | "
              f"{min(terr) * lp:.2f}-{max(terr) * lp:.2f} B | "
              f"{min(city) * per_layer:.2f}-{max(city) * per_layer:.2f} B | "
              f"{v:.3f} B ({top['fx']} {top['eye']}) | {alloc_rule(v)} B | "
              f"{mb(alloc_rule(v) * n0(t))} |")
    print("\nF9 (c) covers the ring's interior only: with Decision 4 (a) on resident data a chunk "
          "on ring 0's lateral faces or bottom face keeps its face brick layer undeferred (section "
          "`deep`), so it cannot be (c). Over ring 0's R layers of deep solid, the boundary "
          "chunks' ids per column, kept as Uniform entries (512 ids each) or re-encoded as marker "
          "B Nodes (the 64 face bricks keep ids), against the generation row's headroom:\n")
    for t in TIERS:
        r = RING_R[t]
        n = r * lateral_chunk_share(t) + 1
        g = tier_max(rows, t, "gen_col", FIXTURES)["gen_col"]
        room = alloc_rule(g) - g
        uni = n * IDS_PER_CHUNK * GEN_B_PER_ID / COLUMNS_PER_CHUNK
        nod = n * 64 * GEN_B_PER_ID / COLUMNS_PER_CHUNK
        print(f"- {t}: {n:.3f} boundary chunk layers per column ({r} x "
              f"{100 * lateral_chunk_share(t):.2f}% lateral + 1 bottom); generation as Uniform "
              f"entries {uni:.3f} B, as marker B Nodes {nod:.3f} B; headroom {room:.3f} B")
    print("\nThird check of revision 4 (finding N7): 'fits' above means within the allocation "
          "(the headroom), not within Decision 10's margin of at least 0.1 B. Room by the rule "
          "(allocation - 0.1 B - largest row), and the rule on the largest row plus the marker B "
          "Nodes' boundary ids:\n")
    for t in TIERS:
        r = RING_R[t]
        n = r * lateral_chunk_share(t) + 1
        g = tier_max(rows, t, "gen_col", FIXTURES)["gen_col"]
        nod = n * 64 * GEN_B_PER_ID / COLUMNS_PER_CHUNK
        print(f"- {t}: room by the rule {alloc_rule(g) - 0.1 - g:.3f} B; largest + marker B ids "
              f"{g + nod:.3f} B, rule {alloc_rule(g + nod)} B (allocation {alloc_rule(g)} B)")
    section_ids_boundary_below(rows)
    print()


def section_ids_boundary_below(rows):
    """Third check of revision 4 (finding N1): the ring's own boundary of the solid below the
    extent in the modelled filled ring (section `ring`)."""
    print("\nThird check of revision 4 (finding N1): the boundary of the solid below the extent in "
          "the modelled filled ring. With Decision 4 (a) on resident data the solid below the "
          "extent is exposed at ring 0's own boundary: its bottom face (one chunk layer per "
          "column) and the lateral faces of the layers below the extent (8R of (2R + 1)^2 chunk "
          "columns per layer). Those chunks keep their face brick layer undeferred, so they "
          "cannot be F9 (c) entries; (c) in the ring's interior alone leaves them either as "
          "Uniform entries with ADR 0020 §6's 512 ids each (no bytes beyond the entry; generation "
          f"{IDS_PER_CHUNK * GEN_B_PER_ID:,} B per chunk) or re-encoded as marker B Nodes whose "
          "64 single-material face bricks keep ids (208 + 8 x 64 = 720 B beyond the entry; "
          f"generation {64 * GEN_B_PER_ID} B per chunk). Boundary chunk layers per column of a "
          "row = 1 + share x layers below the extent. b0 side over the terrain rows (as b0), "
          "generation side over every fixture's rows (as the generation row); exact fractions "
          "name ties:\n")
    print("| tier | boundary chunk layers per column, terrain rows | Uniform entries: largest "
          "generation (row) | rule | marker B Nodes: worst modelled row + boundary (row) | rule "
          "(b0 now) | marker B Nodes: largest generation (row) | rule |")
    print("|---|---|---|---|---|---|---|---|")
    node_b = 144 + 64 + 8 * 64  # header and masks, `deferred_brick_mask`, 64 x (`brick_ref`, id)
    for t in TIERS:
        r = RING_R[t]
        sh = Fraction(8 * r, (2 * r + 1) ** 2)
        terr = [x for x in rows if x["tier"] == t and x["fx"] in TERRAIN]
        every = [x for x in rows if x["tier"] == t]

        def bl(x):
            return 1 + sh * x["below"]

        def top(sel, f):
            best = max(f(x) for x in sel)
            tie = [f"{x['fx']} {x['eye']}" for x in sel if f(x) == best]
            return best, tie

        def uni(x):
            return x["gen_exact"] + bl(x) * Fraction(IDS_PER_CHUNK * GEN_B_PER_ID,
                                                     COLUMNS_PER_CHUNK)

        def nod_b0(x):
            return x["fill_edge_exact"] + bl(x) * Fraction(node_b, COLUMNS_PER_CHUNK)

        def nod_gen(x):
            return x["gen_exact"] + bl(x) * Fraction(64 * GEN_B_PER_ID, COLUMNS_PER_CHUNK)

        layers = [float(bl(x)) for x in terr]
        gu, tu = top(every, uni)
        bb, tb = top(terr, nod_b0)
        gb, tg = top(every, nod_gen)
        print(f"| {t} | {min(layers):.3f}-{max(layers):.3f} | {float(gu):.3f} ({' = '.join(tu)}) "
              f"| {alloc_rule(float(gu))} B | {float(bb):.3f} ({' = '.join(tb)}) | "
              f"{alloc_rule(float(bb))} B ({B0_ALLOC[t]} B) | {float(gb):.3f} ({' = '.join(tg)}) "
              f"| {alloc_rule(float(gb))} B |")
    print("\nThe bottom face alone holds one chunk layer per column: "
          f"{IDS_PER_CHUNK * GEN_B_PER_ID / COLUMNS_PER_CHUNK:.2f} B of generation as Uniform "
          f"entries, {node_b / COLUMNS_PER_CHUNK:.3f} B of blob as marker B Nodes. With Decision 4 "
          "(a) evaluated on world content every chunk of the solid below can be (c) (no ids, no "
          "bytes beyond the entry) and E13's ring-edge estimate does not apply, so the rule "
          "applies to the filled rows without the edge estimate (section `ring`):\n")
    for t in TIERS:
        f = b0_worst(rows, t, "fill_col")
        g = tier_max(rows, t, "gen_col", FIXTURES)["gen_col"]
        print(f"- {t}: worst filled row {f['fill_col']:.3f} B, b0 by the rule "
              f"{alloc_rule(f['fill_col'])} B (resident data with exposed-only ids: "
              f"{B0_ALLOC[t]} B); generation row {alloc_rule(g)} B either way")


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
    print("\nNeed with the measured LOD 0 (revision 4: the worst modelled terrain ring row, "
          "section `ring`), the measured LOD 0 generation (maximum over the tier's ring rows, "
          "section `ids`) and planes, pool = live·(1 + alpha)/(1 − rho); a lower bound (the "
          "coarser levels' generation is not in C(05) or C(01), see below):\n")
    print("| tier | b0 measured | generation measured | LOD 0 + generation + planes live | "
          "need with C(05) | over V | need with C(01) | over V | VRAM reserve |")
    print("|---|---|---|---|---|---|---|---|---|")
    old, old3 = [], []
    for t in TIERS:
        u, c05, c01, planes, _, _, _ = split[t]
        b0 = b0_worst(rows, t)["fill_edge_col"]
        b03 = b0_worst(rows, t, "ra_col")["ra_col"]
        g = tier_max(rows, t, "gen_col", FIXTURES)["gen_col"]
        lod0 = (b0 + g) * n0(t) + planes
        n05 = (lod0 + c05) * grow()
        n01 = (lod0 + c01) * grow()
        print(f"| {t} | {b0:.3f} B | {g:.3f} B | {mb(lod0)} | {mb(n05)} | "
              f"{mb(n05 - WORLD_POOL[t])} | {mb(n01)} | {mb(n01 - WORLD_POOL[t])} | "
              f"{mb(VRAM_RESERVE[t])} |")
        lod03 = (b03 + g) * n0(t) + planes
        old3.append(f"{t} {mb((lod03 + c05) * grow())} / {mb((lod03 + c01) * grow())}")
        lod0r2 = b03 * n0(t) + planes
        old.append(f"{t} {mb((lod0r2 + c05) * grow())} / {mb((lod0r2 + c01) * grow())}")
    print("\nRevision 3's need, in-extent rows (05 / 01): " + "; ".join(old3))
    print("\nRevision 2's need, without generation (05 / 01): " + "; ".join(old))
    print("\nThe split ADR 0027 adopts (revision 4): LOD 0 at its allocation b0, the LOD 0 "
          "generation array at its allocation (section `ids`), planes at the cap; the coarser "
          "levels get the rest; the shortfalls are lower bounds (below):\n")
    print("| tier | b0 alloc | LOD 0 | generation | planes | allocator | destruction reserve | "
          "LOD>=1 rest | per LOD-k column | 05 mean | 01 shell mean | shortfall C(01) pool | "
          "shortfall C(05) pool |")
    print("|---|---|---|---|---|---|---|---|---|---|---|---|---|")
    for t in TIERS:
        sp = adopted_split(rows, t)
        b0 = b0_worst(rows, t)["fill_edge_col"]
        assert B0_ALLOC[t] == alloc_rule(b0), (t, b0)
        print(f"| {t} | {B0_ALLOC[t]} B | {mb(sp['lod0'])} | {mb(sp['gen'])} | "
              f"{mb(sp['planes'])} | {mb(sp['alloc'])} | {mb(sp['reserve'])} | "
              f"{mb(sp['rest'])} | {sp['per_k']:.2f} B | "
              f"{sp['s05'] / (LEVELS[t] - 1):.2f} B | {sp['s01'] / (LEVELS[t] - 1):.2f} B | "
              f"{mb(sp['sh01'])} | {mb(sp['sh05'])} |")
        total = sp["lod0"] + sp["gen"] + sp["planes"] + sp["rest"] + sp["alloc"] + sp["reserve"]
        assert abs(total - WORLD_POOL[t]) < 1.0
    print("\nRevision 3's split, b0 = 13.0 / 11.5 / 11.0 B on in-extent rows (for comparison):\n")
    for t in TIERS:
        sp = adopted_split(rows, t, b0=B0_ALLOC_REV3)
        print(f"- {t}: LOD 0 {mb(sp['lod0'])} MB; LOD>=1 rest {mb(sp['rest'])} MB, "
              f"{sp['per_k']:.2f} B per LOD-k column; shortfall {mb(sp['sh01'])} / "
              f"{mb(sp['sh05'])} MB of pool (01 / 05)")
    print("\nRevision 2's split, without the generation row (for comparison):\n")
    for t in TIERS:
        sp = adopted_split(rows, t, with_gen=False, b0=B0_ALLOC_REV3)
        print(f"- {t}: LOD>=1 rest {mb(sp['rest'])} MB, {sp['per_k']:.2f} B per LOD-k column; "
              f"shortfall {mb(sp['sh01'])} / {mb(sp['sh05'])} MB of pool (01 / 05)")
    print("\nLower bounds (revision 4, finding C02): 01's and 05's figures predate `BrickId` and "
          "count no generation, which the coarser levels' share of the rest must hold (ADR 0006 "
          "§1: every resident brick, at every LOD); nor do they state the coarser rings' dense "
          "entry tables (ADR 0020 §12: 2R + 1 entries per chunk column at every level). So the "
          "shortfalls, the need above and everything derived from them are lower bounds. Pool MB "
          "per 0.01 B of generation per LOD-k column = (L - 1)·N0·0.01·(1 + alpha)/(1 - rho):\n")
    for t in TIERS:
        nk = (LEVELS[t] - 1) * n0(t)
        sens = nk * 0.01 * grow()
        g0 = tier_max(rows, t, "gen_col", FIXTURES)["gen_col"]
        sp = adopted_split(rows, t)
        print(f"- {t}: {sens / 1e6:.2f} MB per 0.01 B; at LOD 0's measured maximum ({g0:.3f} B) "
              f"+{mb(g0 * nk * grow())} MB, i.e. shortfalls of {mb(sp['sh01'] + g0 * nk * grow())}"
              f" / {mb(sp['sh05'] + g0 * nk * grow())} MB (01 / 05); the coarser rings' entry "
              f"tables ({table_col(t):.3f} B per LOD-k column) "
              f"+{mb(table_col(t) * nk * grow())} MB")
    print("\nb0 allocation against the worst modelled ring row (headroom, B per column):\n")
    for t in TIERS:
        b0 = b0_worst(rows, t)["fill_edge_col"]
        b03 = b0_worst(rows, t, "ra_col")["ra_col"]
        print(f"- {t}: {B0_ALLOC[t]} − {b0:.3f} = {B0_ALLOC[t] - b0:.3f} (revision 3, in-extent "
              f"rows: {B0_ALLOC_REV3[t]} − {b03:.3f} = {B0_ALLOC_REV3[t] - b03:.3f})")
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
    print("Reading (c), r07 §3.1's 'full-detail voxel slots': 512 x non-empty bricks whose content "
          "is fully resident, per column (no deferral: every non-empty brick; marker A: minus the "
          "PENDING bricks):\n")
    for t in TIERS:
        need = PF7_R[t] / n0(t)
        for name, fxs in (("terrain", TERRAIN), ("W-CITY", ["W-CITY"])):
            sel = [x for x in rows if x["tier"] == t and x["fx"] in fxs]
            r_ = [512 * x["nonempty_col"] for x in sel]
            a_ = [512 * (x["nonempty_col"] - x["deferred_payload_col"]) for x in sel]
            print(f"- {t} {name}: R {min(r_):.1f}-{max(r_):.1f}; marker A {min(a_):.1f}-"
                  f"{max(a_):.1f}; need {need:.1f}")
    print()
    print("Per family over every tier's ring rows (readings (a), (b) with markers A and B, (c) "
          "with no deferral and with marker A), per column:\n")
    for name, fxs in (("terrain", TERRAIN), ("W-CITY", ["W-CITY"])):
        sel = [x for x in rows if x["fx"] in fxs]

        def rng(f):
            v = [f(x) for x in sel]
            return f"{min(v):.1f}-{max(v):.1f}"
        print(f"- {name}: (a) {rng(lambda x: x['occ_col'])}; (b) A {rng(lambda x: x['mat_col'])}, "
              f"B {rng(lambda x: x['mat_col_b'])}; (c) R {rng(lambda x: 512 * x['nonempty_col'])},"
              f" A {rng(lambda x: 512 * (x['nonempty_col'] - x['deferred_payload_col']))}")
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
    assert RAM_WINDOW_ALLOC == alloc_rule(per), per
    print(f"\nwindow columns (61 x 61 chunk columns, ADR 0020 §12): {full:,}")
    print(f"max R/col over every window row: {per:.3f} ({fx} {focus})")
    alloc = RAM_WINDOW_ALLOC * full
    print(f"allocation {RAM_WINDOW_ALLOC} B x {full:,} = {mb(alloc)} MB; headroom "
          f"{RAM_WINDOW_ALLOC - per:.3f} B per column")
    gmax = max(r["ids"]["generation_bytes_every_brick"] / r["columns"] for r in window_rows(recs))
    galloc = alloc_rule(gmax) * full
    print(f"generation (the CPU store's dense array, section `ids`): max {gmax:.3f} B per window "
          f"column; allocation {alloc_rule(gmax)} B x {full:,} = {mb(galloc)} MB\n")
    print("The near-field split (revision 3: with the generation row):\n")
    print("| tier | near field | window alloc | generation | residency tables (05) | "
          "cache + journal rest | 05 cache | rest - 05 cache |")
    print("|---|---|---|---|---|---|---|---|")
    for t in TIERS:
        rest = RAM_NEAR[t] - alloc - galloc - RESIDENCY_TABLES_R05
        print(f"| {t} | {mb(RAM_NEAR[t])} | {mb(alloc)} | {mb(galloc)} | "
              f"{mb(RESIDENCY_TABLES_R05)} | {mb(rest)} | {mb(CACHE_R05[t])} | "
              f"{mb(rest - CACHE_R05[t])} |")
    print("\nEach further focus point whose window does not overlap: up to "
          f"{mb(alloc + galloc)} MB (window and generation allocations)")
    print("\nRevision 2's split, without the generation row: rest "
          + ", ".join(f"{t} {mb(RAM_NEAR[t] - alloc - RESIDENCY_TABLES_R05)} MB "
                      f"({mb(RAM_NEAR[t] - alloc - RESIDENCY_TABLES_R05 - CACHE_R05[t])} "
                      "against 05)"
                      for t in TIERS))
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
    print("\nMarker A' (marker A, and deferred bricks leave `brick_id` only): saves at most 4 B "
          "per deferred brick (no mask, padding ignored; a 64 B mask per Node for the id rank "
          "costs more), against marker B on the same terrain ring rows:")
    for t in TIERS:
        sel = [x for x in rows if x["tier"] == t and x["fx"] in TERRAIN]
        ap = [4 * x["deferred_col"] for x in sel]
        share = [4 * x["deferred_col"] / (x["ra_col"] - x["rb_col"]) for x in sel]
        print(f"- {t}: A' at most {min(ap):.3f}-{max(ap):.3f} B per column, "
              f"{100 * min(share):.0f}-{100 * max(share):.0f}% of marker B's saving on the same "
              "row")
    print("\nLayout variants after N1a on partial bricks (Decision 8), per ring-row column on the "
          "terrain family, and the worst modelled ring row (section `ring`) plus the variant "
          "against revision 4's b0:")
    for t in TIERS:
        sel = [x for x in rows if x["tier"] == t and x["fx"] in TERRAIN]
        for name, key in (("occ_aligned_8", "occ8_col"), ("cell mask", "cell_col")):
            worst = max(sel, key=lambda x: x["fill_edge_col"] + x[key])
            v = worst["fill_edge_col"] + worst[key]
            print(f"- {t} {name}: +{min(x[key] for x in sel):.3f}-{max(x[key] for x in sel):.3f} "
                  f"B per column; worst modelled row + variant {v:.4f} ({worst['fx']} "
                  f"{worst['eye']}) against b0 {B0_ALLOC[t]}: "
                  f"{'exceeds' if v > B0_ALLOC[t] else 'fits'} by {abs(v - B0_ALLOC[t]):.4f}; "
                  f"the rule on it {alloc_rule(v)} B")
    print("\nRevisions 2 and 3 (for comparison): R^A N1a in extent plus the variant on each tier's "
          "largest row against b0 = 13.0 / 11.5 / 11.0:")
    for t in TIERS:
        sel = [x for x in rows if x["tier"] == t and x["fx"] in TERRAIN]
        top = tier_max(rows, t, "ra_col", TERRAIN)
        for name, key in (("occ_aligned_8", "occ8_col"), ("cell mask", "cell_col")):
            worst = max(sel, key=lambda x: x["ra_col"] + x[key])
            v = worst["ra_col"] + worst[key]
            print(f"- {t} {name}: on the largest row ({top['fx']} {top['eye']}) +{top[key]:.3f}; "
                  f"largest R^A + variant {v:.4f} ({worst['fx']} {worst['eye']}) against "
                  f"{B0_ALLOC_REV3[t]}: {'exceeds' if v > B0_ALLOC_REV3[t] else 'fits'} by "
                  f"{abs(v - B0_ALLOC_REV3[t]):.4f}")
    print()


def section_deep(rows):
    print("## deep: bytes per column per fully deferred Node chunk layer (ADR 0020 §4)\n")
    a = 8 + 144 + pad16(8 * 512)
    b = 8 + 144 + 64 + pad16(0)
    u = 8
    for name, v in (("marker A", a), ("marker B", b), ("Uniform entry", u)):
        print(f"- {name}: {v:,} B per chunk; {v / 4096:.4f} B per column per chunk layer; "
              f"{v / 4096 / 1.6:.4f} B per column per metre of depth")
    print("\nRing 0 is a cube that spans R chunk layers below the eye's chunk (ADR 0020 §12). If "
          "every such layer is a Node chunk whose 512 bricks are all full and deferred (deep solid "
          "with more than one material per chunk, or a Uniform chunk an edit made a Node), B per "
          "LOD 0 column (R entries; generation and `light_page` are in section `ids`):\n")
    for t in TIERS:
        r = RING_R[t]
        print(f"- {t}: {r} layers; marker A {r * a / 4096:.2f} B; marker B {r * b / 4096:.2f} B; "
              f"a chunk-level entry (F9 (c)) {r * u / 4096:.2f} B; against revision 3's b0 "
              f"headroom of {B0_ALLOC_REV3[t] - b0_worst(rows, t, 'ra_col')['ra_col']:.3f} B")
    lo = pad16(4 + 4 + 4 * ((512 + 31) // 32))
    hi = max_full_payload_pad16()
    print(f"\nSmallest pad16 payload of a full brick with two materials (ADR 0020 §3): {lo} B; "
          f"largest {hi} B; per column of one brick layer (64 columns): "
          f"{lo / 64:.2f}-{hi / 64:.2f} B")
    print("\nRevision 4 (findings C01, R12): b0 counts ring 0's whole entry table, so F9 (c)'s "
          "entries and Uniform entries below the content are already in b0 (0 B beyond it; not "
          "counted twice). A Node layer costs its blob beyond the entry. Against b0 minus the "
          "worst modelled row (section `ring`), B per LOD 0 column:\n")
    print("| tier | headroom | marker A per layer | over R layers | layers that fit | marker B per "
          "layer | over R layers | layers that fit | F9 (c) beyond b0 |")
    print("|---|---|---|---|---|---|---|---|---|")
    for t in TIERS:
        r = RING_R[t]
        hr = B0_ALLOC[t] - b0_worst(rows, t)["fill_edge_col"]
        pa, pb = (a - u) / 4096, (b - u) / 4096
        print(f"| {t} | {hr:.3f} | {pa:.3f} | {r * pa:.2f} | {math.floor(hr / pa)} | {pb:.4f} | "
              f"{r * pb:.2f} | {math.floor(hr / pb)} | 0 |")
    node = 144 + 64  # marker B Node: header and masks, `deferred_brick_mask`
    print("\nOn resident data (Decision 4 (a)), F9 (c) needs every brick of the chunk deferred, so "
          "a chunk on ring 0's boundary cannot be (c): its face brick layer (64 bricks) stays, as "
          "a marker B Node of "
          f"{node} + 8 x 64 (`brick_ref`, `brick_id`) + 64 x p B, p = 0 (single-material bricks, "
          f"inline) or {lo}-{hi} (two or more materials). Lateral faces: 8R of (2R + 1)^2 chunk "
          "columns, per layer of deep multi-material solid; bottom face: one layer:\n")
    def verdict(cost, room, least=""):
        d = room - cost
        return f"fits by {d:.3f} B" if d >= 0 else f"exceeds by {least}{-d:.3f} B"

    for t in TIERS:
        r = RING_R[t]
        sh = 8 * r / (2 * r + 1) ** 2
        c0, c1, c2 = node + 512, node + 512 + 64 * lo, node + 512 + 64 * hi
        hr = B0_ALLOC[t] - b0_worst(rows, t)["fill_edge_col"]
        s0, s1 = (r * sh + 1) * c0 / 4096, (r * sh + 1) * c1 / 4096
        print(f"- {t}: lateral chunk columns {100 * sh:.2f}%; per layer {sh * c0 / 4096:.4f} / "
              f"{sh * c1 / 4096:.3f}-{sh * c2 / 4096:.3f} B per column; over {r} layers "
              f"{r * sh * c0 / 4096:.2f} / {r * sh * c1 / 4096:.2f}-{r * sh * c2 / 4096:.2f} B; "
              f"bottom face {c0 / 4096:.3f} / {c1 / 4096:.2f}-{c2 / 4096:.2f} B; both, "
              f"single-material face bricks {s0:.3f} B, two or more "
              f"materials at least {s1:.2f} B; against the headroom of {hr:.3f} B: "
              f"single-material {verdict(s0, hr)}, two or more materials "
              f"{verdict(s1, hr, 'at least ')}")
    print("\nThird check of revision 4 (finding N7): 'fits' above means within b0 (the headroom), "
          "not within Decision 10's margin of at least 0.1 B. With that margin, marker B layers "
          "that fit, and the rule on the worst modelled row plus the ring's boundary with "
          "single-material face bricks:\n")
    for t in TIERS:
        r = RING_R[t]
        sh = 8 * r / (2 * r + 1) ** 2
        worst = b0_worst(rows, t)["fill_edge_col"]
        hr = B0_ALLOC[t] - worst
        pb = (b - u) / 4096
        s0 = (r * sh + 1) * (node + 512) / 4096
        print(f"- {t}: marker B layers within the margin {math.floor((hr - 0.1) / pb)} (of {r}); "
              f"worst row + boundary {worst + s0:.3f} B, rule {alloc_rule(worst + s0)} B (b0 "
              f"{B0_ALLOC[t]} B)")
    print()


def section_annular(rows):
    print("## annular: `Annular` LOD >= 1 rings (ADR 0020 §12 rejects `Annular` until an ADR "
          "defines it; 05 §4.1's LOW option)\n")
    print("Ring k drops the LOD-k chunk columns that ring k - 1 covers: R x R of (2R + 1)^2 "
          "(R LOD-k chunks per axis lie inside ring k - 1's 2R + 1 LOD-(k-1) chunks). With one "
          "LOD-k chunk kept on each side for the transition band and hysteresis (the margin chunk "
          "and h = 1, two LOD-(k-1) chunks) [ASSUMPTION ADR 0027], (R - 2)^2. The share applies "
          "to the coarser levels' bytes; pool saved against the revision 4 shortfall (section "
          "`pool`):\n")
    print("| tier | share R^2 | share (R-2)^2 | 01: shortfall | saved (R^2 / (R-2)^2) | left | "
          "05: shortfall | saved | left |")
    print("|---|---|---|---|---|---|---|---|---|")
    for t in TIERS:
        r = RING_R[t]
        full = r * r / (2 * r + 1) ** 2
        lap = (r - 2) ** 2 / (2 * r + 1) ** 2
        sp = adopted_split(rows, t)
        cells = []
        for c, sh in ((sp["c01"], sp["sh01"]), (sp["c05"], sp["sh05"])):
            a, b = full * c * grow(), lap * c * grow()
            cells.append(f"{mb(sh)} | {mb(a)} / {mb(b)} | {mb(a - sh)} / {mb(b - sh)}")
        print(f"| {t} | {full:.4f} | {lap:.4f} | " + " | ".join(cells) + " |")
    print("\nRevision 4 (finding C02): the shortfalls are lower bounds. Where `Annular` leaves "
          "pool over, it stays closed only while the coarser levels' generation per LOD-k column g "
          "stays below left / ((1 - share)·(L - 1)·N0·(1 + alpha)/(1 - rho)) (Annular drops the "
          "generation of the columns it drops when the arrays are indexed by the resident set, "
          "Decision 9); against LOD 0's measured maximum. Second check of revision 4 (finding "
          "C4-8): with the coarser rings' dense entry tables counted (2R + 1 entries per chunk "
          "column, table_col B per LOD-k column, which Annular drops with the columns), the bound "
          "on g falls by table_col:\n")
    for t in TIERS:
        r = RING_R[t]
        full = r * r / (2 * r + 1) ** 2
        lap = (r - 2) ** 2 / (2 * r + 1) ** 2
        sp = adopted_split(rows, t)
        nk = (LEVELS[t] - 1) * n0(t)
        g0 = tier_max(rows, t, "gen_col", FIXTURES)["gen_col"]
        out = []
        for name, c, sh in (("01", sp["c01"], sp["sh01"]), ("05", sp["c05"], sp["sh05"])):
            for lab, share in (("R^2", full), ("(R-2)^2", lap)):
                left = share * c * grow() - sh
                if left > 0:
                    gmax = left / ((1 - share) * nk * grow())
                    out.append(f"{name} {lab}: {mb(left)} MB left, closed while g < {gmax:.3f} B"
                               f", g < {gmax - table_col(t):.3f} B with the coarser rings' entry "
                               "tables")
                else:
                    out.append(f"{name} {lab}: short by {mb(-left)} MB")
        print(f"- {t} (LOD 0's generation maximum {g0:.3f} B): " + "; ".join(out))
    print("\nRings are cubes (ADR 0020 §12), so a LOD-k column is dropped only where its content "
          "lies inside ring k - 1's vertical span, ±R chunks of LOD k - 1 (doubling per level); "
          "for k = 1, ring 0's half-height:\n")
    for t in TIERS:
        print(f"- {t}: ±{RING_R[t]} chunks = ±{RING_R[t] * CHUNK_M:.1f} m")
    print()


def section_vista(rows):
    print("## vista: extra rings (ADR 0023 §12 item 8) against the world pool and the VRAM "
          "reserve\n")
    print(f"One extra ring at the frozen ring size: N0 columns at {BK_REST} B [EST r01], as pool "
          "bytes. The world pool has no room left for the coarser levels it already holds on "
          "either estimate (section `pool`), so extra rings come from the VRAM reserve or not at "
          "all:\n")
    print("| tier | one ring | three rings | one ring, annular (R-2)^2 | reserve | reserve left "
          "after the shortfall, 01 / 05 | whole extra rings that fit in it, 01 / 05 | shortfall "
          "(05) + three rings |")
    print("|---|---|---|---|---|---|---|---|")
    for t in TIERS:
        r = RING_R[t]
        one = n0(t) * BK_REST * grow()
        lap = (r - 2) ** 2 / (2 * r + 1) ** 2
        sp = adopted_split(rows, t)
        left01 = VRAM_RESERVE[t] - sp["sh01"]
        left05 = VRAM_RESERVE[t] - sp["sh05"]
        fit01 = max(0, math.floor(left01 / one))
        fit05 = max(0, math.floor(left05 / one))
        print(f"| {t} | {mb(one)} | {mb(3 * one)} | {mb((1 - lap) * one)} | "
              f"{mb(VRAM_RESERVE[t])} | {mb(left01)} / {mb(left05)} | {fit01} / {fit05} | "
              f"{mb(sp['sh05'] + 3 * one)} |")
    print("\nRevision 4. The shortfalls are lower bounds (section `pool`), so the reserve left and "
          "the rings that fit are upper bounds. Third claimant (finding C03): re-sizing the "
          "lighting row for `light_page` within ME-1 (section `ids`, one entry per id / exposed "
          "only). Reserve left after the shortfall and that claim, and whole rings that fit:\n")
    for t in TIERS:
        one = n0(t) * BK_REST * grow()
        sp = adopted_split(rows, t)
        top = tier_max(rows, t, "gen_col", FIXTURES)
        lp = LIGHT_PAGE_B_PER_ID / GEN_B_PER_ID * top["gen_col"] * n0(t)
        ex = LIGHT_PAGE_B_PER_ID * tier_max(rows, t, "exposed_col", FIXTURES)["exposed_col"] * n0(t)
        slack = LIGHTING_POOL[t] - R04_LIGHTING_TOTAL[t]
        out = []
        for lab, need in (("per id", lp), ("exposed", ex)):
            claim = max(0.0, need - R04_INDIRECTION[t] - slack)
            l01 = VRAM_RESERVE[t] - sp["sh01"] - claim
            l05 = VRAM_RESERVE[t] - sp["sh05"] - claim
            out.append(f"{lab} (claim {mb(claim)}): {mb(l01)} / {mb(l05)} MB, "
                       f"{max(0, math.floor(l01 / one))} / {max(0, math.floor(l05 / one))} rings")
        print(f"- {t}: " + "; ".join(out) + " (01 / 05)")
    print("\nOne ring as live bytes (N0 x 7 B) against ADR 0023 §12 item 8's live figures (finding "
          "C08): the ring-shape factor, and the pool factor (1 + alpha)/(1 - rho):\n")
    for t in TIERS:
        live = n0(t) * BK_REST
        print(f"- {t}: {mb(live)} MB live; {live / VISTA_RING_ADR0023_R05[t]:.2f}x ADR 0023's "
              f"{mb(VISTA_RING_ADR0023_R05[t])} MB (05's full windows); "
              f"{live / VISTA_RING_ADR0023_R01[t]:.2f}x its {mb(VISTA_RING_ADR0023_R01[t])} MB "
              f"(01's annular estimate); pool factor {grow():.3f}")
    print()


def section_edges(rows):
    print("## edges: ring-edge bricks Decision 4 (a) cannot defer\n")
    print("Bricks whose outer face neighbour lies outside ring 0 (lateral faces; outside counts as "
          "empty under (a) on resident data), as a share of the ring's columns; bytes ≈ share x "
          "the tier's largest R - R^A per column (the deferred payload bytes), assuming edge "
          "columns hold their row's average [EST ADR 0027]. Ring 0's width against the "
          f"simulation window's {SIM_WINDOW_CHUNKS} chunks:\n")
    for t in TIERS:
        side = (2 * RING_R[t] + 1) * 8
        share = 1 - ((side - 2) / side) ** 2
        d = [x["r_col"] - x["ra_col"] for x in rows if x["tier"] == t and x["fx"] in TERRAIN]
        w = 2 * RING_R[t] + 1
        where = "inside" if w <= SIM_WINDOW_CHUNKS else "past"
        print(f"- {t}: {100 * share:.2f}% of columns; ≈ {share * max(d):.3f} B per column; ring 0 "
              f"is {w} chunks wide, {where} the window")
    print("\nRevision 4 (finding C08): ring 0 follows the view and the window follows a "
          "`FocusPoint` (ADR 0020 §12), so a ring narrower than the window lies inside it only "
          "while the ring's centre chunk c_0 is within (61 - (2R + 1)) / 2 chunks of the focus "
          "point's chunk on each horizontal axis. Third check of revision 4 (finding N4): c_0 "
          "lags the view's chunk by up to h = 1 chunk (it moves when their Chebyshev distance "
          "exceeds h), so the condition is on c_0, not on the view's chunk:\n")
    for t in TIERS:
        w = 2 * RING_R[t] + 1
        k = (SIM_WINDOW_CHUNKS - w) // 2
        print(f"- {t}: " + (f"{k} chunks ({k * CHUNK_M:.1f} m)" if k >= 0 else
                            "never (the ring is wider than the window)"))
    print("\nUpload order (revision 4): on resident data a chunk uploaded before a face neighbour "
          "cannot see that face. If the deferred set never grew after upload, Morton order would "
          "leave the bricks on up to three faces of a chunk undeferred: "
          f"{512 - 7 ** 3} of 512 bricks ({100 * (512 - 7 ** 3) / 512:.1f}%). Decision 4 (b) "
          "re-evaluates a face when its neighbour becomes resident, so with every ring-0 chunk "
          "resident only the ring's boundary stays (this section, and section `deep` for deep "
          "solid).")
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
    sections = args or ["inputs", "rings", "ring-deferred", "tiers", "ring", "ids", "pool", "pf7",
                        "ram", "storm", "levers", "deep", "annular", "vista", "edges"]
    expanded = []
    for sec in sections:
        expanded += (["ring", "ids", "deep", "annular", "vista", "edges"] if sec == "review"
                     else [sec])
    sections = expanded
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
        elif s == "ring":
            section_ring(recs, rows)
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
        elif s == "ids":
            section_ids(recs, rows)
        elif s == "deep":
            section_deep(rows)
        elif s == "annular":
            section_annular(rows)
        elif s == "vista":
            section_vista(rows)
        elif s == "edges":
            section_edges(rows)
        else:
            sys.exit(f"unknown section {s}")


if __name__ == "__main__":
    main()
