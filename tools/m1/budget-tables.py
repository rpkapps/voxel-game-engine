#!/usr/bin/env python3
"""Tables of the ADR 0027 budget record (B-0010) from the harness's raw JSON.

Usage: tools/m1/budget-tables.py RESULTS_DIR SECTION [B0009_DIR]

RESULTS_DIR holds one directory per fixture (W-TG, W-RUB-M1, W-CITY, W-TG-L), each written by
`tools/m1/stage-c.sh RESULTS_DIR -- --only budget` (example `m1_stage_c` of vx-raycast).
B0009_DIR holds B-0007..B-0009's raw records (default
docs/benchmarks/results/0007-0009-m1-stage-c), used for the identities.
SECTION is one of: env, identity, bounds, me3, ratios, static, hist, windows, sim, dedup,
dedup-windows, ids, layout, rays, regen, storm, admission, storm-shared, worst, checks.

Prints Markdown tables to stdout. Standard library only; reads the JSON and does arithmetic on
the recorded counters (ratios, differences, sums); every number it prints comes from the raw
files.
"""

import json
import os
import sys

FIXTURES = ["W-TG", "W-RUB-M1", "W-CITY", "W-TG-L"]
PREDICATES = ["n1a", "n1b", "n1a_outside_solid"]
POLICIES = ["p1_n1a_exposure_lists", "p2_n1b_exposure_lists", "p3_n1b_invariant"]
POLICY_SHORT = {"p1_n1a_exposure_lists": "P1", "p2_n1b_exposure_lists": "P2", "p3_n1b_invariant": "P3"}
CONFIGS = ["all_payloads", "after_n1a", "after_n1b"]
LAYOUTS = [
    "occ_aligned_8_all_payloads",
    "cell_mask_all_payloads",
    "occ_aligned_8_partial_only",
    "cell_mask_partial_only",
    "exposed_only_compaction",
    "occ_aligned_8_all_payloads_after_n1a_marker_a",
    "cell_mask_all_payloads_after_n1a_marker_a",
    "occ_aligned_8_partial_only_after_n1a_marker_a",
    "cell_mask_partial_only_after_n1a_marker_a",
    "exposed_only_compaction_after_n1a_marker_a",
]
METER = ["ops", "chunk_ops", "voxels_tested", "bricks_materialized", "bricks_encoded", "aadf_slab_tests",
         "aadf_entries_recomputed", "sat_cells_updated"]


def load(root, fixture, name):
    with open(os.path.join(root, fixture, name + ".json"), encoding="utf-8") as f:
        return json.load(f)


def fixtures(root):
    return [f for f in FIXTURES if os.path.isfile(os.path.join(root, f, "budget.json"))]


def i(x):
    return f"{x:,}"


def f2(x):
    return "-" if x is None else f"{x:.2f}"


def f3(x):
    return "-" if x is None else f"{x:.3f}"


def pct(a, b):
    return "-" if b == 0 else f"{100.0 * a / b:.1f} %"


def row(cells):
    print("| " + " | ".join(str(c) for c in cells) + " |")


def header(cells):
    row(cells)
    print("|" + "|".join("---" for _ in cells) + "|")


def whole(b):
    r = b["counters"]["rows"][0]
    assert r["kind"] == "whole"
    return r


def env(root, _b9):
    header(["fixture", "record", "start (UTC)", "end (UTC)", "1-min load start / end", "steal ticks",
            "timing status", "wall s", "CPU s", "git commit", "dirty"])
    for fx in fixtures(root):
        for n in ["world", "budget"]:
            d = load(root, fx, n)
            e, t = d["env"], d["timing"]
            status = "context" if t["status"].startswith("context") else "not measured"
            row([fx, n, d["date_start"], d["date_end"], f"{e['load_start'][0]} / {e['load_end'][0]}",
                 e["steal_ticks"], status, f"{t['wall_ms'] / 1000:.1f}", f"{t['cpu_ms'] / 1000:.1f}",
                 d["git"]["commit"][:12], str(d["git"]["dirty"]).lower()])
    print()
    header(["fixture", "budget_complete", "reduced parameters", "peak RSS (VmHWM, B)", "content hash at build",
            "extent (chunks)", "workers", "argv"])
    for fx in fixtures(root):
        s = load(root, fx, "summary")
        w = load(root, fx, "world")
        row([fx, str(s["budget_complete"]).lower(), len(s["reduced_parameters"]), i(s["peak_rss_bytes"]),
             f"`{w['world']['content_hash']}`", " x ".join(str(x) for x in w["world"]["extent_size_chunks"]),
             w["params"]["workers"], "`" + " ".join(rel(a) for a in w["command"].split()[1:]) + "`"])


def rel(arg):
    """An argument with the checkout's absolute prefix removed (the records hold absolute paths)."""
    k = arg.find("/docs/benchmarks/")
    return arg[k + 1:] if k >= 0 else arg


def flat(j, pre=""):
    if isinstance(j, dict):
        out = {}
        for k, v in j.items():
            out.update(flat(v, pre + k + "."))
        return out
    return {pre[:-1]: j}


def identity(root, b9):
    header(["fixture", "quantity", "B-0010 (this record)", "B-0009 / B-0008 raw", "equal"])
    for fx in fixtures(root):
        b = load(root, fx, "budget")
        w = whole(b)
        rep = load(b9, fx, "b_rep_1")["counters"]
        fmt = load(b9, fx, "b_fmt_1")["counters"]
        idm = load(b9, fx, "b_id_1")["counters"]["memory"]
        ds5 = load(b9, fx, "b_aadf_1_ds5_repair")["counters"]
        w0 = load(root, fx, "world")["world"]
        w9 = load(b9, fx, "world")["world"]
        cfg = {c["config"]: c["pool_bytes"] for c in fmt["configs"]}
        n = w["chunks"]
        # B-FMT-1's pools start the blobs at round16(8 n): pool = sums + round16(8 n) - 8 n.
        adj = (8 * n + 15) // 16 * 16 - 8 * n
        pairs = [
            ("content hash at build", w0["content_hash"], w9["content_hash"]),
            ("chunks", n, rep["chunks"]),
            ("Node chunks", w["node_chunks"], rep["chunks_node"]),
            ("non-empty bricks", w["nonempty_bricks"], rep["nonempty_bricks"]),
            ("inline uniform bricks", w["inline_uniform_bricks"], rep["node_uniform_bricks"]),
            ("payload bricks, full", w["payload_bricks_full"], rep["payload_bricks_full_mixed"]),
            ("payload bricks, partial", w["payload_bricks_partial"], rep["payload_bricks_partial"]),
            ("surface voxels", w["surface_voxels"], rep["surface_voxels"]),
            ("surface voxels, outside solid", w["surface_voxels_outside_solid"],
             rep["surface_voxels_outside_solid_variant"]),
            ("R (B)", w["bytes_r"], rep["bytes_r_resident"]),
            ("columns", w["columns"], rep["columns"]),
            ("unexposed bricks U (Table 7)", w["ids"]["unexposed_bricks"], idm["unexposed_bricks_holding_ids"]),
            ("6 U (Table 7 saving)", w["ids"]["b0009_exposed_only_saving_6u_bytes"],
             idm["ids_only_for_exposed_bricks_saving_bytes"]),
            ("id bytes 4 x non-empty", w["ids"]["id_bytes_every_brick"], idm["id_bytes"]),
            ("generation bytes 2 x non-empty (B-0009: 2 x high-water)",
             w["ids"]["generation_bytes_every_brick"], idm["generation_bytes"]),
            ("pool off (Table 4)", w["bytes_r"] + adj, cfg["off"]),
            ("pool occ_aligned_8 (Table 4)", w["layouts_bytes_r_style"]["occ_aligned_8_all_payloads"] + adj,
             cfg["occ_aligned_8"]),
            ("pool cell mask (Table 4)", w["layouts_bytes_r_style"]["cell_mask_all_payloads"] + adj,
             cfg["cell_mask_in_blocks"]),
            ("pool exposed-only (Table 4)", w["layouts_bytes_r_style"]["exposed_only_compaction"] + adj,
             cfg["exposed_only_compaction"]),
        ]
        out = [(q, x, y, x == y) for q, x, y in pairs]
        rings9 = rep["lod0_window"]["render_lod0_ring"]
        rings = [r for r in b["counters"]["rows"] if r["kind"] == "render_lod0_ring"]
        r9 = {(r["tier_preset"], r["focus"]): r for r in rings9}
        eq = 0
        for r in rings:
            o = r9.get((r["tier_preset"], r["focus"]))
            eq += int(o is not None and (r["bytes_r"], r["columns"], r["node_chunks"])
                      == (o["bytes_r"], o["columns_in_extent"], o["node_chunks"]))
        out.append(("ring-0 rows with equal R, columns and Node chunks", f"{eq} of {len(rings)}",
                    f"{len(rings9)} rows", eq == len(rings) == len(rings9)))
        sims9 = {r["focus"]: r for r in rep["lod0_window"]["simulation_window"]}
        sims = [r for r in b["counters"]["rows"] if r["kind"] == "simulation_window"]
        eq = 0
        for r in sims:
            o = sims9.get(r["focus"])
            eq += int(o is not None and (r["bytes_r"], r["chunks"], r["node_chunks"])
                      == (o["bytes_r"], o["chunks"], o["node_chunks"]))
        out.append(("simulation-window rows with equal R, chunks and Node chunks", f"{eq} of {len(sims)}",
                    f"{len(sims9)} rows", eq == len(sims) == len(sims9)))
        st = b["counters"]["ds5_storm"]
        for q, x, y in [
            ("DS5 blasts applied", st["blasts_applied"], ds5["blasts_applied"]),
            ("DS5 blasts skipped", st["blasts_skipped_empty_column"], ds5["blasts_skipped_empty_column"]),
            ("DS5 voxels removed", st["voxels_removed"], ds5["voxels_removed"]),
        ]:
            out.append((q, x, y, x == y))
        a, c = flat(st["mode_b_work_meter_per_blast"]), flat(ds5["mode_b_work_meter_per_blast"])
        same = sum(1 for k in c if k in a and a[k] == c[k])
        out.append(("DS5 WorkMeter statistics (8 fields: sum, mean, p99, max) equal", f"{same} of {len(a)}",
                    f"{len(c)} leaves", same == len(a) == len(c)))
        h = load(b9, fx, "b_id_1")["counters"]["history_rejection_static_camera"]
        rp = b["counters"]["b_id_1_blasts_replayed"]
        out.append(("B-ID-1 blasts (applied, skipped)", f"{rp['applied']}, {rp['skipped']}",
                    f"{h['blasts']}, {h['blasts_skipped']}", (rp["applied"], rp["skipped"]) ==
                    (h["blasts"], h["blasts_skipped"])))
        for q, x, y, ok in out:
            row([fx, q, i(x) if isinstance(x, int) else x, i(y) if isinstance(y, int) else y,
                 "yes" if ok else "**no**"])


def bounds(root, b9):
    header(["fixture", "N1a payload bricks", "interval [U - inline uniform, full payload] (B-0009)",
            "inside", "R^A N1a (B)", "bound R - 80 x lower (B)", "under bound", "N1b saving <= N1a saving"])
    for fx in fixtures(root):
        w = whole(load(root, fx, "budget"))
        rep = load(b9, fx, "b_rep_1")["counters"]
        idm = load(b9, fx, "b_id_1")["counters"]["memory"]
        lo = idm["unexposed_bricks_holding_ids"] - rep["node_uniform_bricks"]
        hi = rep["payload_bricks_full_mixed"]
        a = w["predicates"]["n1a"]
        bnd = rep["bytes_r_resident"] - 80 * lo
        sa = w["bytes_r"] - a["bytes_r_marker_a"]
        sb = w["bytes_r"] - w["predicates"]["n1b"]["bytes_r_marker_a"]
        row([fx, i(a["deferred_payload_bricks"]), f"[{i(lo)}, {i(hi)}]",
             "yes" if lo <= a["deferred_payload_bricks"] <= hi else "**no**", i(a["bytes_r_marker_a"]), i(bnd),
             "yes" if a["bytes_r_marker_a"] <= bnd else "**no**", "yes" if sb <= sa else "**no**"])


def me3(root, _b9):
    # ME-3 (ACCEPTANCE §4.3): <= 3.0 B per surface voxel and <= 16 B per column, judged on R
    # (ADR 0026 L1 as the lead summarised it). Rows other than R are candidate accountings: context
    # for ADR 0027, not ME-3 verdicts.
    header(["fixture", "accounting (whole world)", "bytes", "B/surf", "<= 3.0", "B/col", "<= 16",
            "3.0 S - bytes", "16 C - bytes", "saving vs R"])
    for fx in fixtures(root):
        b = load(root, fx, "budget")
        w = whole(b)
        s, c, r = w["surface_voxels"], w["columns"], w["bytes_r"]
        p = w["predicates"]
        lay = w["layouts_bytes_r_style"]
        acc = [
            ("R (as built)", r),
            ("R^A N1a", p["n1a"]["bytes_r_marker_a"]),
            ("R^B N1a", p["n1a"]["bytes_r_marker_b"]),
            ("R^A N1b", p["n1b"]["bytes_r_marker_a"]),
            ("R^B N1b", p["n1b"]["bytes_r_marker_b"]),
            ("R^A N1a - exact dedup after N1a (pool scope)", w["dedup_exact"]["after_n1a"]["bytes_r_base_minus_saved"]),
            ("R^A N1a with exposed-only compaction", lay["exposed_only_compaction_after_n1a_marker_a"]),
            ("R - exact dedup of every payload (no N1)", w["dedup_exact"]["all_payloads"]["bytes_r_base_minus_saved"]),
        ]
        for name, v in acc:
            row([fx, name, i(v), f3(v / s), "yes" if v <= 3 * s else "no", f3(v / c),
                 "yes" if v <= 16 * c else "no", i(3 * s - v), i(16 * c - v), i(r - v)])


def ratios(root, _b9):
    # Ratios quoted in B-0010's prose, from the whole-world rows and the storm sums.
    header(["fixture", "(N1a - N1b) / N1a bricks", "N1b saving / N1a saving (marker A)", "R^A N1a / R",
            "R^B N1a / R", "dedup saved (every payload) / R", "dedup saved after N1a / R^A N1a",
            "P3 / P1 un-deferred bricks (sum)", "P3 / P1 W1 extra upload (sum)"])
    for fx in fixtures(root):
        b = load(root, fx, "budget")
        w = whole(b)
        a, nb = w["predicates"]["n1a"], w["predicates"]["n1b"]
        r = w["bytes_r"]
        dd = w["dedup_exact"]
        pol = b["counters"]["ds5_storm"]["policies"]
        su = lambda p, k: pol[p]["per_blast"][k]["sum"]
        p1, p3 = "p1_n1a_exposure_lists", "p3_n1b_invariant"
        row([fx, pct(a["deferred_bricks"] - nb["deferred_bricks"], a["deferred_bricks"]),
             pct(r - nb["bytes_r_marker_a"], r - a["bytes_r_marker_a"]), pct(a["bytes_r_marker_a"], r),
             pct(a["bytes_r_marker_b"], r), pct(dd["all_payloads"]["bytes_saved"], r),
             pct(dd["after_n1a"]["bytes_saved"], a["bytes_r_marker_a"]),
             f3(su(p3, "un_deferred_bricks") / su(p1, "un_deferred_bricks")),
             f3(su(p3, "w1_extra_upload_bytes_pad16") / su(p1, "w1_extra_upload_bytes_pad16"))])


def static(root, _b9):
    header(["fixture", "predicate", "deferred bricks", "inline", "payload", "payload B (pad16)",
            "payload B (len)", "R^A (B)", "R^A B/surf", "R^A B/col", "R^B (B)", "R^B B/surf", "R^B B/col"])
    for fx in fixtures(root):
        w = whole(load(root, fx, "budget"))
        row([fx, "none (R)", "-", "-", "-", "-", "-", i(w["bytes_r"]), f3(w["r_bytes_per_surface_voxel"]),
             f3(w["r_bytes_per_column"]), "-", "-", "-"])
        for p in PREDICATES:
            d = w["predicates"][p]
            row([fx, p, i(d["deferred_bricks"]), i(d["deferred_inline_bricks"]), i(d["deferred_payload_bricks"]),
                 i(d["deferred_payload_bytes_pad16"]), i(d["deferred_payload_bytes_len"]),
                 i(d["bytes_r_marker_a"]), f3(d["marker_a_bytes_per_surface_voxel"]),
                 f3(d["marker_a_bytes_per_column"]), i(d["bytes_r_marker_b"]),
                 f3(d["marker_b_bytes_per_surface_voxel"]), f3(d["marker_b_bytes_per_column"])])
    print()
    header(["fixture", "non-empty bricks", "N1a - N1b", "N1a not full (must be 0)", "N1b not in N1a (must be 0)",
            "occupied voxels O", "512 x N1a", "512 x N1b", "cells of non-empty chunks", "R per non-empty brick",
            "R^A N1a per non-empty brick", "R^A N1b per non-empty brick"])
    for fx in fixtures(root):
        w = whole(load(root, fx, "budget"))
        a, b = w["predicates"]["n1a"], w["predicates"]["n1b"]
        row([fx, i(w["nonempty_bricks"]), i(w["n1a_minus_n1b_bricks"]), i(w["n1a_not_full_bricks"]),
             i(w["n1b_not_in_n1a_bricks"]), i(w["occupied_voxels"]), i(a["deferred_voxels"]),
             i(b["deferred_voxels"]), i(w["cells_of_nonempty_chunks"]), f2(w["r_bytes_per_nonempty_brick"]),
             f2(a["marker_a_bytes_per_nonempty_brick"]), f2(b["marker_a_bytes_per_nonempty_brick"])])


def hist(root, _b9):
    buckets = ["1", "2", "3-4", "5-8", "9-16", "17-255", "256+"]
    header(["fixture", "predicate"] + buckets)
    for fx in fixtures(root):
        w = whole(load(root, fx, "budget"))
        for p in PREDICATES:
            h = w["predicates"][p]["deferred_distinct_materials"]
            row([fx, p] + [i(h[k]) for k in buckets])


def windows(root, _b9):
    header(["fixture", "tier", "eye", "chunks", "columns", "surface voxels", "R (B)", "R B/col", "R^A N1a (B)",
            "R^A N1a B/surf", "R^A N1a B/col", "R^A N1b B/col", "R^B N1a B/col"])
    for fx in fixtures(root):
        for r in load(root, fx, "budget")["counters"]["rows"]:
            if r["kind"] != "render_lod0_ring":
                continue
            a, b = r["predicates"]["n1a"], r["predicates"]["n1b"]
            row([fx, r["tier_preset"], r["focus"].removeprefix("eye_"), i(r["chunks"]), i(r["columns"]),
                 i(r["surface_voxels"]), i(r["bytes_r"]), f3(r["r_bytes_per_column"]), i(a["bytes_r_marker_a"]),
                 f3(a["marker_a_bytes_per_surface_voxel"]), f3(a["marker_a_bytes_per_column"]),
                 f3(b["marker_a_bytes_per_column"]), f3(a["marker_b_bytes_per_column"])])


def sim(root, _b9):
    header(["fixture", "focus", "chunks", "Node chunks", "R (B)", "R^A N1a (B)", "R^A N1b (B)", "R^B N1a (B)",
            "R^A N1a / R"])
    for fx in fixtures(root):
        for r in load(root, fx, "budget")["counters"]["rows"]:
            if r["kind"] != "simulation_window":
                continue
            a, b = r["predicates"]["n1a"], r["predicates"]["n1b"]
            row([fx, r["focus"], i(r["chunks"]), i(r["node_chunks"]), i(r["bytes_r"]), i(a["bytes_r_marker_a"]),
                 i(b["bytes_r_marker_a"]), i(a["bytes_r_marker_b"]), f3(a["bytes_r_marker_a"] / r["bytes_r"])])


def dedup(root, _b9):
    header(["fixture", "configuration", "payload bricks", "unique payloads", "duplicate bricks",
            "bricks per unique", "bytes saved", "base (B)", "base - saved (B)", "base - saved B/surf",
            "base - saved B/col", "chunk scope saved (B)"])
    for fx in fixtures(root):
        b = load(root, fx, "budget")
        w = whole(b)
        cs = b["counters"]["dedup_meta"]["chunk_scope_whole_world"]
        for c in CONFIGS:
            d = w["dedup_exact"][c]
            row([fx, c, i(d["payload_bricks"]), i(d["unique_payloads"]), i(d["duplicate_bricks"]),
                 f2(d["ratio_bricks_per_unique"]), i(d["bytes_saved"]), i(d["bytes_r_base"]),
                 i(d["bytes_r_base_minus_saved"]), f3(d["bytes_r_base_minus_saved"] / w["surface_voxels"]),
                 f3(d["bytes_r_base_minus_saved"] / w["columns"]), i(cs[c]["bytes_saved"])])
    print()
    header(["fixture", "shards", "hash-equal byte-different groups", "largest group (every payload)"])
    for fx in fixtures(root):
        m = load(root, fx, "budget")["counters"]["dedup_meta"]
        row([fx, m["shards"], i(m["hash_equal_byte_different_groups"]), i(m["largest_group_all_payloads"])])


def dedup_windows(root, _b9):
    header(["fixture", "tier", "eye", "R^A N1a (B)", "saved after N1a (B)", "R^A N1a - saved B/col",
            "R^A N1a - saved B/surf"])
    for fx in fixtures(root):
        for r in load(root, fx, "budget")["counters"]["rows"]:
            if r["kind"] != "render_lod0_ring":
                continue
            d = r["dedup_exact"]["after_n1a"]
            row([fx, r["tier_preset"], r["focus"].removeprefix("eye_"), i(d["bytes_r_base"]), i(d["bytes_saved"]),
                 f3(d["bytes_r_base_minus_saved"] / r["columns"]),
                 f3(d["bytes_r_base_minus_saved"] / r["surface_voxels"])])


def ids(root, _b9):
    header(["fixture", "exposed bricks E", "unexposed U", "id bytes 4 x non-empty", "id bytes 4 x E",
            "generation bytes 2 x non-empty", "generation bytes 2 x E", "R^I (I2) (B)", "R^I - R (B)",
            "I1 sentinel saving 2 U", "I1 light_page (M5 projection) 4 U"])
    for fx in fixtures(root):
        w = whole(load(root, fx, "budget"))
        d = w["ids"]
        row([fx, i(d["exposed_bricks"]), i(d["unexposed_bricks"]), i(d["id_bytes_every_brick"]),
             i(d["id_bytes_exposed_only"]), i(d["generation_bytes_every_brick"]),
             i(d["generation_bytes_exposed_only"]), i(d["bytes_r_i2_compacted"]),
             i(d["bytes_r_i2_compacted"] - w["bytes_r"]), i(d["i1_sentinel_generation_saving_bytes"]),
             i(d["i1_light_page_m5_projection_bytes"])])


def layout(root, _b9):
    header(["fixture", "layout", "pool bytes (R style)", "delta vs R (B)", "delta vs R^A N1a (B)", "B/surf",
            "B/col"])
    for fx in fixtures(root):
        w = whole(load(root, fx, "budget"))
        ra = w["predicates"]["n1a"]["bytes_r_marker_a"]
        for k in LAYOUTS:
            v = w["layouts_bytes_r_style"][k]
            row([fx, k, i(v), i(v - w["bytes_r"]), i(v - ra), f3(v / w["surface_voxels"]), f3(v / w["columns"])])


def rays(root, _b9):
    header(["fixture", "primary walks", "sun walks", "walks reading a deferred brick_ref (n1a / n1b / outside solid)",
            "walks reading a deferred payload (n1a / n1b / outside solid)", "examples"])
    for fx in fixtures(root):
        r = load(root, fx, "budget")["counters"]["rays_reading_deferred_bricks"]
        row([fx, i(r["primary_walks"]), i(r["sun_walks"]), " / ".join(i(x) for x in r["walks_reading_deferred_brick_ref"]),
             " / ".join(i(x) for x in r["walks_reading_deferred_payload"]), len(r["examples"])])


def regen(root, _b9):
    header(["fixture", "sample stride (chunks)", "chunks regenerated", "N1a bricks compared", "mismatches",
            "storm: chunks regenerated", "storm: bricks compared", "storm: mismatches"])
    for fx in fixtures(root):
        c = load(root, fx, "budget")["counters"]
        s, g = c["regeneration_sample_at_build"], c["ds5_storm"]["regeneration"]
        row([fx, s["stride_chunks"], i(s["chunks_regenerated"]), i(s["n1a_bricks_compared"]), i(s["mismatches"]),
             i(g["chunks_regenerated"]), i(g["bricks_compared"]), i(g["mismatches"])])


STORM_COUNTERS = ["admission_bound_bricks", "touched_bricks", "exposed_or_invariant_bricks", "un_deferred_bricks",
                  "un_deferred_payload_bytes_pad16", "w1_extra_upload_bytes_pad16", "regenerated_voxels",
                  "chunks_to_regenerate"]


def storm(root, _b9):
    header(["fixture", "policy", "deferred at start", "deferred at end", "R^A at start (B)", "R^A at end (B)",
            "R at start (B)", "R at end (B)"])
    for fx in fixtures(root):
        s = load(root, fx, "budget")["counters"]["ds5_storm"]
        for p in POLICIES:
            q = s["policies"][p]
            row([fx, POLICY_SHORT[p], i(q["deferred_bricks_at_start"]), i(q["deferred_bricks_at_end"]),
                 i(q["bytes_r_marker_a_at_start"]), i(q["bytes_r_marker_a_at_end"]), i(s["start"]["bytes_r"]),
                 i(s["end"]["bytes_r"])])
    print()
    header(["fixture", "policy", "counter", "sum", "mean", "p99", "max", "max over 10 consecutive blasts"])
    for fx in fixtures(root):
        s = load(root, fx, "budget")["counters"]["ds5_storm"]
        for p in POLICIES:
            for k in STORM_COUNTERS:
                d = s["policies"][p]["per_blast"][k]
                row([fx, POLICY_SHORT[p], k, i(d["sum"]), f2(d["mean"]), i(d["p99"]), i(d["max"]),
                     i(d["max_10_consecutive_blasts"])])


def admission(root, _b9):
    # A (deferred bricks overlapping the op's AABB) against T and M, blast by blast: T must lie in
    # A (changed bricks overlap the AABB); M may not (exposed and invariant bricks can lie one
    # brick outside it).
    header(["fixture", "policy", "blasts in arrays", "blasts with T > A (must be 0)", "blasts with M > A",
            "max M - A", "max M / A"])
    for fx in fixtures(root):
        s = load(root, fx, "budget")["counters"]["ds5_storm"]
        for p in POLICIES:
            pb = s["policies"][p]["per_blast"]
            a, t, m = (pb[k]["per_blast"] for k in ["admission_bound_bricks", "touched_bricks", "un_deferred_bricks"])
            assert len(a) == len(t) == len(m)
            over = [(mm - aa, mm / aa if aa else None) for aa, mm in zip(a, m) if mm > aa]
            ratios = [r for _, r in over if r is not None]
            row([fx, POLICY_SHORT[p], len(a), sum(1 for aa, tt in zip(a, t) if tt > aa), len(over),
                 i(max((d for d, _ in over), default=0)), f3(max(ratios)) if ratios else "-"])


def storm_shared(root, _b9):
    header(["fixture", "counter", "sum", "mean", "p99", "max", "max over 10 consecutive blasts"])
    for fx in fixtures(root):
        s = load(root, fx, "budget")["counters"]["ds5_storm"]
        for k, d in s["shared"].items():
            row([fx, k, i(d["sum"]), f2(d["mean"]), i(d["p99"]), i(d["max"]), i(d["max_10_consecutive_blasts"])])


def worst(root, _b9):
    header(["fixture", "policy", "worst by", "blast", "tick", "centre voxel", "un-deferred bricks",
            "un-deferred payload B (pad16)", "touched", "exposed or invariant", "admission bound", "chunks"])
    for fx in fixtures(root):
        s = load(root, fx, "budget")["counters"]["ds5_storm"]
        for p in POLICIES:
            for by in ["bytes", "bricks"]:
                b = s["policies"][p][f"worst_blast_by_{by}"]
                if b is None:
                    continue
                q = b["policies"][p]
                row([fx, POLICY_SHORT[p], by, b["index"], i(b["tick"]), str(b["centre_voxel"]),
                     i(q["un_deferred_bricks"]), i(q["un_deferred_payload_bytes_pad16"]), i(q["touched_bricks"]),
                     i(q["exposed_or_invariant_bricks"]), i(q["admission_bound_bricks"]),
                     i(q["chunks_to_regenerate"])])


def checks(root, _b9):
    header(["fixture", "region chunks", "region checks", "P1 vs N1a", "P3 vs N1b", "P2 not in N1a",
            "P2 vs N1b(start) and P1", "visible pending (P1 / P2 / P3)", "changed outside region",
            "touched without content", "verdict"])
    for fx in fixtures(root):
        b = load(root, fx, "budget")
        s = b["counters"]["ds5_storm"]
        cs = s["region_checks"]
        tot = lambda k: sum(c[k] for c in cs)
        vis = [sum(c["visible_pending_per_policy"][p] for c in cs) for p in range(3)]
        row([fx, i(s["region"]["chunks"]), len(cs), tot("p1_vs_n1a_recomputed"), tot("p3_vs_n1b_recomputed"),
             tot("p2_not_in_n1a"), tot("p2_vs_n1b_start_and_p1"), " / ".join(str(v) for v in vis),
             s["changed_bricks_outside_region"], s["touched_without_captured_content"],
             b["verdicts"]["verdict"]])
    print()
    header(["fixture"] + list(load(root, fixtures(root)[0], "budget")["counters"]["checks"].keys()))
    for fx in fixtures(root):
        c = load(root, fx, "budget")["counters"]["checks"]
        row([fx] + [i(v) for v in c.values()])


SECTIONS = {
    "env": env, "identity": identity, "bounds": bounds, "me3": me3, "ratios": ratios, "static": static, "hist": hist, "windows": windows,
    "sim": sim, "dedup": dedup, "dedup-windows": dedup_windows, "ids": ids, "layout": layout, "rays": rays,
    "regen": regen, "storm": storm, "admission": admission, "storm-shared": storm_shared, "worst": worst, "checks": checks,
}

if __name__ == "__main__":
    if len(sys.argv) not in (3, 4) or sys.argv[2] not in SECTIONS:
        sys.stderr.write(__doc__)
        sys.exit(2)
    b9 = sys.argv[3] if len(sys.argv) == 4 else "docs/benchmarks/results/0007-0009-m1-stage-c"
    SECTIONS[sys.argv[2]](sys.argv[1], b9)
