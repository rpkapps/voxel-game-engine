#!/usr/bin/env python3
"""Tables of the M1 stage C records (B-0007, B-0008, B-0009, B-0011, B-0013) from the harness's
raw JSON.

Usage: tools/m1/stage-c-tables.py RESULTS_DIR SECTION

RESULTS_DIR holds one directory per fixture (W-TG, W-RUB-M1, W-CITY, W-TG-L, and the W-LIT scenes
W-LIT-FORT, W-LIT-CLIFF, W-LIT-FACADE, W-LIT-BATH, W-LIT-BISTRO), each written by
`tools/m1/stage-c.sh` (example `m1_stage_c` of vx-raycast), plus `icount.json`. Records a run
did not write (`--only`) are skipped in `env`.
SECTION is one of: env, gate2, adversarial, oracle, aadf-primary, aadf-sun, aadf-pooled,
aadf-adversarial, aadf-reference, ds5, icount, rep, rep-materials, window, fmt, fmt-delta, fmt-storage, id,
lit (the glTF W-LIT scenes: provenance, voxelisation, hidden bricks, the judged Table A ratio
read both ways, palette histogram, occupied columns), lit-pbrt (the same for the pbrt W-LIT
scenes, record 0013, with their pinned source, region and scene features).

Prints Markdown tables to stdout. Standard library only; reads the JSON and does arithmetic on
the recorded counters (ratios, sums); every number it prints comes from the raw files.
"""

import json
import os
import sys

FIXTURES = ["W-TG", "W-RUB-M1", "W-CITY", "W-TG-L", "W-LIT-FORT", "W-LIT-CLIFF", "W-LIT-FACADE",
            "W-LIT-BATH", "W-LIT-BISTRO"]
MODES = ["V", "T1", "B", "C", "A"]


def load(root, fixture, name):
    with open(os.path.join(root, fixture, name + ".json"), encoding="utf-8") as f:
        return json.load(f)


def fixtures(root):
    return [f for f in FIXTURES if os.path.isfile(os.path.join(root, f, "summary.json"))]


def i(x):
    return f"{x:,}"


def f2(x):
    return f"{x:.2f}"


def f3(x):
    return f"{x:.3f}"


def row(cells):
    print("| " + " | ".join(str(c) for c in cells) + " |")


def header(cells):
    row(cells)
    print("|" + "|".join("---" for _ in cells) + "|")


def mode_entry(modes, name):
    for m in modes:
        if m["mode"] == name:
            return m
    raise KeyError(name)


def env(root):
    header(["fixture", "record", "start (UTC)", "end (UTC)", "1-min load start / end", "steal ticks",
            "timing status", "wall s", "CPU s", "git commit", "dirty"])
    names = ["world", "tracer_build", "gate2_modes", "b_oracle_1", "b_aadf_1_steps", "surface_pass", "b_rep_1",
             "b_fmt_1", "b_id_1", "b_aadf_1_ds5_repair"]
    for fx in fixtures(root):
        for n in names:
            if not os.path.isfile(os.path.join(root, fx, n + ".json")):
                continue
            d = load(root, fx, n)
            e, t = d["env"], d["timing"]
            status = "context" if t["status"].startswith("context") else "not measured"
            row([fx, n, d["date_start"], d["date_end"], f"{e['load_start'][0]} / {e['load_end'][0]}",
                 e["steal_ticks"], status, f"{t['wall_ms'] / 1000:.1f}", f"{t['cpu_ms'] / 1000:.1f}",
                 d["git"]["commit"][:12], str(d["git"]["dirty"]).lower()])
    print()
    header(["fixture", "complete", "reduced parameters", "peak RSS (VmHWM, B)", "content hash", "extent (chunks)",
            "workers", "argv"])
    for fx in fixtures(root):
        s = load(root, fx, "summary")
        w = load(root, fx, "world")
        row([fx, str(s["complete"]).lower(), len(s["reduced_parameters"]), i(s["peak_rss_bytes"]),
             f"`{w['world']['content_hash']}`", " x ".join(str(x) for x in w["world"]["extent_size_chunks"]),
             w["params"]["workers"], "`" + " ".join(w["command"].split()[1:]) + "`"])


def gate2(root):
    header(["fixture", "view", "rays", "invalid", "hits (V)", "mismatches T1 / B / C / A",
            "mean steps V / T1 / B / C / A (context)"])
    for fx in fixtures(root):
        d = load(root, fx, "gate2_modes")
        for v in d["counters"]["views"]:
            r = v["result"]
            mm = " / ".join(str(mode_entry(r["modes"], m)["mismatches"]) for m in MODES[1:])
            st = " / ".join(f2(mode_entry(r["modes"], m)["steps"]["mean"]) for m in MODES)
            row([fx, v["view"], i(r["rays"]), r["invalid"], i(r["hits_v"]), mm, st])
    print()
    header(["fixture", "gate 2 verdict", "mismatches", "failed because", "reduced because"])
    for fx in fixtures(root):
        d = load(root, fx, "gate2_modes")
        det = d["verdicts"]["detail"]
        row([fx, d["verdicts"]["verdict"], det["mismatches"], "; ".join(det["failed_because"]) or "-",
             "; ".join(det["reduced_because"]) or "-"])


def adversarial(root):
    header(["fixture", "t_max", "rays", "invalid", "hits (V)", "mismatches T1 / B / C / A"])
    for fx in fixtures(root):
        d = load(root, fx, "gate2_modes")
        for a in d["counters"]["adversarial"]:
            r = a["result"]
            mm = " / ".join(str(mode_entry(r["modes"], m)["mismatches"]) for m in MODES[1:])
            row([fx, a["t_max"], i(r["rays"]), r["invalid"], i(r["hits_v"]), mm])


def oracle(root):
    header(["fixture", "ray set", "rays", "invalid", "hits V / oracle", "tied rays", "mismatches tied",
            "mismatches untied"])
    for fx in fixtures(root):
        d = load(root, fx, "b_oracle_1")
        for r in d["counters"]["rows"]:
            name = r.get("view") or ("adversarial, t_max " + r["adversarial_t_max"])
            x = r["result"]
            row([fx, name, i(x["rays"]), x["invalid"], f"{i(x['hits_v'])} / {i(x['hits_oracle'])}", i(x["tied"]),
                 x["mismatches_tied"], x["mismatches_untied"]])
    print()
    header(["fixture", "B-ORACLE-1 verdict", "rays compared", "mismatches tied", "mismatches untied"])
    for fx in fixtures(root):
        d = load(root, fx, "b_oracle_1")
        c = d["counters"]
        row([fx, d["verdicts"]["verdict"], i(c["rays_compared"]), c["mismatches_tied"], c["mismatches_untied"]])


def steps_cell(s):
    return f"{f2(s['mean'])} / {s['p99']} / {s['max']}"


def aadf_primary(root):
    header(["fixture", "view"] + [f"{m}: mean / p99 / max" for m in MODES])
    for fx in fixtures(root):
        d = load(root, fx, "b_aadf_1_steps")
        for v in d["counters"]["views"]["views"]:
            row([fx, v["view"]] + [steps_cell(mode_entry(v["modes"], m)["primary"]["steps_all_lanes"])
                                   for m in MODES])
    print()
    header(["fixture", "view"] + [f"{m}: eff (util)" for m in MODES] + ["A / B eff", "C / B eff"])
    for fx in fixtures(root):
        d = load(root, fx, "b_aadf_1_steps")
        for v in d["counters"]["views"]["views"]:
            w = {m: mode_entry(v["modes"], m)["primary"]["waves"] for m in MODES}
            row([fx, v["view"]] + [f"{f2(w[m]['eff_lane_steps_per_ray'])} ({f3(w[m]['simd32_utilisation'])})"
                                   for m in MODES]
                + [f3(w["A"]["eff_lane_steps_per_ray"] / w["B"]["eff_lane_steps_per_ray"]),
                   f3(w["C"]["eff_lane_steps_per_ray"] / w["B"]["eff_lane_steps_per_ray"])])


def aadf_sun(root):
    header(["fixture", "view", "sun rays cast / pixels"]
           + [f"{m}: mean all lanes / mean cast / p99 cast / max" for m in ["T1", "B", "C", "A"]])
    for fx in fixtures(root):
        d = load(root, fx, "b_aadf_1_steps")
        for v in d["counters"]["views"]["views"]:
            cells = []
            for m in ["T1", "B", "C", "A"]:
                s = mode_entry(v["modes"], m)["sun"]
                a, c = s["steps_all_lanes"], s["steps_cast_rays"]
                cells.append(f"{f2(a['mean'])} / {f2(c['mean'])} / {c['p99']} / {c['max']}")
            row([fx, v["view"], f"{i(v['sun_rays_cast'])} / {i(v['pixels'])}"] + cells)
    print()
    header(["fixture", "view"] + [f"{m}: eff (util)" for m in MODES] + ["A / B eff", "C / B eff"])
    for fx in fixtures(root):
        d = load(root, fx, "b_aadf_1_steps")
        for v in d["counters"]["views"]["views"]:
            w = {m: mode_entry(v["modes"], m)["sun"]["waves"] for m in MODES}
            row([fx, v["view"]] + [f"{f2(w[m]['eff_lane_steps_per_ray'])} ({f3(w[m]['simd32_utilisation'])})"
                                   for m in MODES]
                + [f3(w["A"]["eff_lane_steps_per_ray"] / w["B"]["eff_lane_steps_per_ray"]),
                   f3(w["C"]["eff_lane_steps_per_ray"] / w["B"]["eff_lane_steps_per_ray"])])


def aadf_pooled(root):
    header(["fixture", "rays", "mode", "primary mean / p99 / max", "primary eff (util)", "sun eff (util)",
            "primary eff / B", "sun eff / B", "A's proxy threshold: IPS_A / IPS_B <="])
    for fx in fixtures(root):
        d = load(root, fx, "b_aadf_1_steps")
        pooled = d["counters"]["views"]["pooled_over_views"]
        b = mode_entry(pooled, "B")
        for m in MODES:
            p = mode_entry(pooled, m)
            pw, sw = p["primary"]["waves"], p["sun"]["waves"]
            thr = "-"
            if m == "A":
                # Proxy (ADR 0008 §2): eff_A * IPS_A <= 0.85 * eff_B * IPS_B, i.e.
                # IPS_A / IPS_B <= 0.85 * eff_B / eff_A, per ray kind.
                tp = 0.85 * b["primary"]["waves"]["eff_lane_steps_per_ray"] / pw["eff_lane_steps_per_ray"]
                ts = 0.85 * b["sun"]["waves"]["eff_lane_steps_per_ray"] / sw["eff_lane_steps_per_ray"]
                thr = f"{f3(tp)} (primary), {f3(ts)} (sun)"
            row([fx, i(pw["lanes"]), m, steps_cell(p["primary"]["steps_all_lanes"]),
                 f"{f2(pw['eff_lane_steps_per_ray'])} ({f3(pw['simd32_utilisation'])})",
                 f"{f2(sw['eff_lane_steps_per_ray'])} ({f3(sw['simd32_utilisation'])})",
                 f3(p["primary_eff_vs_b"]), f3(p["sun_eff_vs_b"]), thr])


def aadf_adversarial(root):
    header(["fixture", "mode", "rays (invalid)", "steps mean / p99 / max", "eff (util), waves of 32 consecutive"])
    for fx in fixtures(root):
        d = load(root, fx, "b_aadf_1_steps")
        a = d["counters"]["adversarial_t_max_inf"]
        for m in MODES:
            e = mode_entry(a["modes"], m)
            w = e["waves_32_consecutive"]
            row([fx, m, f"{i(a['rays'])} ({a['invalid']})", steps_cell(e["steps_valid_rays"]),
                 f"{f2(w['eff_lane_steps_per_ray'])} ({f3(w['simd32_utilisation'])})"])


# SYNTHESIS §2.1's table (aadf_vs_masks on W1 = W-RUB-M1, eff lane-steps per ray): view, ray kind,
# A steady (S_rebuilt), B (chunk AADF + masks), C (chunk Chebyshev + masks).
SYN_2_1 = [
    ("site_grazing_20m", "primary", 40.1, 52.7, 60.7),
    ("site_aerial_25m", "primary", 43.5, 53.8, 57.4),
    ("near_site_look_away", "primary", 30.9, 37.7, 39.2),
    ("far_from_site", "primary", 33.9, 46.5, 52.8),
    ("site_grazing_20m", "sun", 11.9, 14.4, 15.8),
    ("site_aerial_25m", "sun", 19.9, 24.6, 26.7),
]

# Report 02 §4.2's T1 column (trace_bench on W0 = W-TG): view, mean primary steps, util, eff.
R02_T1 = [
    ("grazing_1.7m", 187.6, 0.91, 206),
    ("down45_3m", 136.8, 0.87, 157),
    ("aerial_25m", 202.9, 0.90, 225),
    ("rubble_1.7m", 121.6, 0.91, 134),
]


def aadf_reference(root):
    have = fixtures(root)
    if "W-RUB-M1" in have:
        views = {v["view"]: v for v in load(root, "W-RUB-M1", "b_aadf_1_steps")["counters"]["views"]["views"]}
        header(["W-RUB-M1 view", "rays", "SYNTHESIS §2.1 A / B / C", "here A / B / C", "largest |here − SYN|"])
        for view, kind, a, b, c in SYN_2_1:
            got = [mode_entry(views[view]["modes"], m)[kind]["waves"]["eff_lane_steps_per_ray"] for m in "ABC"]
            d = max(abs(x - y) for x, y in zip(got, [a, b, c]))
            row([view, kind, f"{a} / {b} / {c}", " / ".join(f2(x) for x in got), f3(d)])
        print()
    if "W-TG" in have:
        views = {v["view"]: v for v in load(root, "W-TG", "b_aadf_1_steps")["counters"]["views"]["views"]}
        header(["W-TG view", "report 02 §4.2 T1: mean / util / eff", "here T1: mean / util / eff"])
        for view, mean, util, eff in R02_T1:
            p = mode_entry(views[view]["modes"], "T1")["primary"]
            w = p["waves"]
            row([view, f"{mean} / {util} / {eff}",
                 f"{f2(p['steps_all_lanes']['mean'])} / {f3(w['simd32_utilisation'])} / "
                 f"{f2(w['eff_lane_steps_per_ray'])}"])


def ds5(root):
    header(["fixture", "blasts applied / skipped", "voxels removed", "A repair == rebuild (sectors, bricks compared; "
            "mismatches)", "verdict"])
    for fx in fixtures(root):
        d = load(root, fx, "b_aadf_1_ds5_repair")
        c = d["counters"]
        r = c["mode_a_repair_vs_rebuild"]
        row([fx, f"{c['blasts_applied']} / {c['blasts_skipped_empty_column']}", i(c["voxels_removed"]),
             f"{i(r['sectors_compared'])}, {i(r['bricks_compared'])}; {r['sector_mismatches']}, "
             f"{r['brick_mismatches']}", d["verdicts"]["verdict"]])
    print()
    header(["fixture", "mode", "counter (per blast)", "sum", "mean", "p99", "max"])
    for fx in fixtures(root):
        c = load(root, fx, "b_aadf_1_ds5_repair")["counters"]
        for mode, key in [("B", "mode_b_work_meter_per_blast"), ("A", "mode_a_exact_repair_per_blast")]:
            for name, s in c[key].items():
                row([fx, mode, name, i(s["sum"]), f2(s["mean"]), i(s["p99"]), i(s["max"])])


def icount(root):
    with open(os.path.join(root, "icount.json"), encoding="utf-8") as f:
        rows = json.load(f)
    header(["mode", "world", "rays", "steps", "Ir (20,000-ray run minus 0-ray run)", "Ir per ray", "Ir per step"])
    for r in rows:
        row([r["mode"], r["world"], i(r["rays"]), i(r["steps"]), i(r["ir_traversal"]), r["ir_per_ray"],
             r["ir_per_step"]])


def rep(root):
    header(["fixture", "surface voxels (outside empty) / (outside solid)", "chunks empty / uniform / node",
            "non-empty bricks", "node uniform / full mixed / partial bricks", "raw-mode bricks", "payload bytes",
            "node blob bytes"])
    for fx in fixtures(root):
        c = load(root, fx, "b_rep_1")["counters"]
        row([fx, f"{i(c['surface_voxels'])} / {i(c['surface_voxels_outside_solid_variant'])}",
             f"{i(c['chunks_empty'])} / {i(c['chunks_uniform'])} / {i(c['chunks_node'])}", i(c["nonempty_bricks"]),
             f"{i(c['node_uniform_bricks'])} / {i(c['payload_bricks_full_mixed'])} / {i(c['payload_bricks_partial'])}",
             i(c["raw_mode_bricks"]), i(c["payload_bytes"]), i(c["node_blob_bytes"])])
    print()
    header(["fixture", "accounting", "bytes", "B / surface voxel", "B / column", "KiB / m²",
            "B / non-empty brick", "mean payload B / payload brick"])
    for fx in fixtures(root):
        c = load(root, fx, "b_rep_1")["counters"]
        row([fx, "T (Table A style)", i(c["bytes_t_table_a_style"]), f3(c["t_bytes_per_surface_voxel"]),
             f2(c["t_bytes_per_column"]), f2(c["t_bytes_per_m2"] / 1024), f2(c["t_bytes_per_nonempty_brick"]),
             f2(c["mean_payload_bytes_per_payload_brick"])])
        row([fx, "R (resident)", i(c["bytes_r_resident"]), f3(c["r_bytes_per_surface_voxel"]),
             f2(c["r_bytes_per_column"]), f2(c["r_bytes_per_m2"] / 1024), f2(c["r_bytes_per_nonempty_brick"]), "-"])
    print()
    # Table A prints "B per surface voxel (and KB per m²)"; its KB are KiB (2.94 B x 5.33 surface
    # voxels per column x 1,600 columns per m² / 1,024 = 24.5). The harness records the printed
    # value as `table_a_kib_per_m2` and derives `table_a_b_per_column` = KiB x 1,024 / 1,600.
    header(["fixture", "Table A scene", "Table A B/surf", "T B/surf", "ratio", "Table A KiB/m² (printed \"KB\")",
            "Table A B/col (KiB x 1024 / 1600)", "T B/col", "ratio"])
    for fx in fixtures(root):
        c = load(root, fx, "b_rep_1")["counters"]
        for t in c["table_a_context"]:
            row([fx, t["scene"], t["table_a_b_per_surf"], f3(c["t_bytes_per_surface_voxel"]),
                 f3(c["t_bytes_per_surface_voxel"] / t["table_a_b_per_surf"]), t["table_a_kib_per_m2"],
                 f2(t["table_a_b_per_column"]), f2(c["t_bytes_per_column"]), f3(t["t_b_per_column_ratio"])])
    print()
    header(["fixture", "criterion", "verdict", "value", "rule"])
    for fx in fixtures(root):
        v = load(root, fx, "b_rep_1")["verdicts"]
        for k in ["table_a_1_5x", "table_a_1_5x_two_sided", "me3_bytes_per_surface_voxel",
                  "me3_bytes_per_column"]:
            if k not in v:
                continue  # records before ADR 0028 L52 have no two-sided field
            x = v[k]
            det = x.get("detail")
            if isinstance(det, float):
                det = f3(det)
            elif isinstance(det, dict):
                det = ", ".join(f"{dk} {f3(dv) if isinstance(dv, float) else dv}" for dk, dv in sorted(det.items()))
            row([fx, k, x["verdict"], det if det is not None else "-", x["rule"]])


def rep_materials(root):
    buckets = ["1", "2", "3-4", "5-8", "9-16", "17-255", "256+"]
    header(["fixture", "histogram"] + buckets)
    for fx in fixtures(root):
        c = load(root, fx, "b_rep_1")["counters"]
        row([fx, "payload (mixed) bricks"] + [i(c["distinct_materials_per_payload_brick"][b]) for b in buckets])
        row([fx, "all non-empty bricks"] + [i(c["distinct_materials_per_brick"][b]) for b in buckets])


def window(root):
    header(["fixture", "tier preset", "R (chunks)", "eye", "ring chunks in extent / ring chunks",
            "ring inside extent", "node chunks", "R bytes (MiB)", "R B / column", "÷ 9.47 (05, N1 on)",
            "÷ 16.9 (05, N1 off)", "report 05 VRAM LOD 0 (MB)"])
    # Report 05 §4.6 sized its LOD 0 VRAM with 9.47 B per LOD 0 column, its measured terrain value
    # with N1 (hidden-brick deferral) on; without N1 it measured 16.9 B (05 §4.6 table). M1 has no
    # N1, so both ratios are printed.
    for fx in fixtures(root):
        w = load(root, fx, "b_rep_1")["counters"]["lod0_window"]
        for r in w["render_lod0_ring"]:
            row([fx, r["tier_preset"], r["ring_radius_chunks"], r["focus"].removeprefix("eye_"),
                 f"{i(r['ring_chunks_in_extent'])} / {i(r['ring_chunks'])}", str(r["ring_inside_extent"]).lower(),
                 i(r["node_chunks"]), f"{i(r['bytes_r'])} ({f2(r['mib_r'])})", f2(r["bytes_r_per_column"]),
                 f3(r["bytes_r_per_column"] / 9.47), f3(r["bytes_r_per_column"] / 16.9), r["ref_05_vram_lod0_mb"]])
    print()
    header(["fixture", "focus", "focus x, z", "chunks", "node chunks", "R bytes (MiB)"])
    for fx in fixtures(root):
        w = load(root, fx, "b_rep_1")["counters"]["lod0_window"]
        for r in w["simulation_window"]:
            row([fx, r["focus"].removeprefix("eye_"), f"{r['focus_xz'][0]}, {r['focus_xz'][1]}", i(r["chunks"]),
                 i(r["node_chunks"]), f"{i(r['bytes_r'])} ({f2(r['mib_r'])})"])


def fmt(root):
    header(["fixture", "config", "pool bytes Δ vs off", "primary steps mean (Δ)", "primary eff (util)",
            "primary B / ray", "primary loads / ray", "sun eff", "sun B / cast ray", "hit mismatches vs off"])
    for fx in fixtures(root):
        c = load(root, fx, "b_fmt_1")["counters"]
        for k in c["configs"]:
            pw, sw = k["primary_waves"], k["sun_waves"]
            row([fx, k["config"], i(k["pool_bytes_delta_vs_off"]),
                 f"{f3(k['primary_steps']['mean'])} ({k['primary_steps_mean_delta_vs_off']:+.3f})",
                 f"{f2(pw['eff_lane_steps_per_ray'])} ({f3(pw['simd32_utilisation'])})",
                 f3(k["primary_bytes_per_ray"]), f2(k["primary_loads_per_ray"]), f2(sw["eff_lane_steps_per_ray"]),
                 f3(k["sun_bytes_per_cast_ray"]), k["hit_mismatches_vs_off_primary_and_sun"]])


def fmt_delta(root):
    header(["fixture", "config", "pool bytes Δ (%)", "primary B / ray Δ", "primary eff Δ (%)", "primary mean steps Δ",
            "sun B / cast ray Δ", "sun eff Δ (%)"])
    for fx in fixtures(root):
        c = load(root, fx, "b_fmt_1")["counters"]
        off = c["configs"][0]
        assert off["config"] == "off"
        pe0 = off["primary_waves"]["eff_lane_steps_per_ray"]
        se0 = off["sun_waves"]["eff_lane_steps_per_ray"]
        for k in c["configs"][1:]:
            pe = k["primary_waves"]["eff_lane_steps_per_ray"]
            se = k["sun_waves"]["eff_lane_steps_per_ray"]
            row([fx, k["config"],
                 f"{k['pool_bytes_delta_vs_off']:+,} ({100 * k['pool_bytes_delta_vs_off'] / off['pool_bytes']:+.2f})",
                 f"{k['primary_bytes_per_ray'] - off['primary_bytes_per_ray']:+.3f}",
                 f"{pe - pe0:+.3f} ({100 * (pe - pe0) / pe0:+.2f})",
                 f"{k['primary_steps_mean_delta_vs_off']:+.3f}",
                 f"{k['sun_bytes_per_cast_ray'] - off['sun_bytes_per_cast_ray']:+.3f}",
                 f"{se - se0:+.3f} ({100 * (se - se0) / se0:+.2f})"])


def fmt_storage(root):
    header(["fixture", "primary rays", "sun rays cast", "base walk == mode B (rays checked; mismatches)",
            "modelled base layout == blobs (mismatching nodes)", "payload bricks", "payload bytes",
            "cell mask raw B", "brick summary raw B", "exposed-only bricks chosen", "exposed-only raw Δ B",
            "verdict"])
    for fx in fixtures(root):
        d = load(root, fx, "b_fmt_1")
        c = d["counters"]
        s = c["storage"]
        row([fx, i(c["primary_rays"]), i(c["sun_rays_cast"]),
             f"{i(c['base_walk_vs_tracer_mode_b_rays_checked_primary_and_sun'])}; "
             f"{c['base_walk_vs_tracer_mode_b_mismatches_primary_and_sun']}",
             c["base_layout_vs_real_blob_mismatching_nodes"], i(s["payload_bricks"]), i(s["payload_bytes"]),
             i(s["cell_mask_raw_bytes"]), i(s["brick_summary_raw_bytes"]), i(s["exposed_only_bricks_where_chosen"]),
             i(s["exposed_only_raw_delta_bytes"]), d["verdicts"]["verdict"]])
    print()
    header(["fixture"] + ["pool bytes: " + k for k in ["base", "cell_mask", "brick_summary", "exposed_only"]])
    for fx in fixtures(root):
        p = load(root, fx, "b_fmt_1")["counters"]["storage"]["pool_bytes"]
        row([fx] + [i(p[k]) for k in ["base", "cell_mask", "brick_summary", "exposed_only"]])


def ids(root):
    header(["fixture", "ids", "id bytes", "of which node side arrays", "ids in Uniform chunks (interior)",
            "id high-water mark", "generation bytes", "id + generation B / surface voxel",
            "unexposed bricks holding ids", "exposed-only saving (B)"])
    for fx in fixtures(root):
        m = load(root, fx, "b_id_1")["counters"]["memory"]
        row([fx, i(m["ids"]), i(m["id_bytes"]), i(m["id_bytes_in_node_side_arrays"]),
             f"{i(m['ids_in_uniform_chunks'])} ({i(m['ids_in_uniform_chunk_interior_bricks'])})",
             i(m["id_high_water_mark_observed"]), i(m["generation_bytes"]),
             f"{m['id_and_generation_bytes_per_surface_voxel']:.4f}", i(m["unexposed_bricks_holding_ids"]),
             i(m["ids_only_for_exposed_bricks_saving_bytes"])])
    print()
    header(["fixture", "blasts (skipped)", "pixels compared", "changed bricks", "rejected pixels",
            "allowed-area pixels", "rejected outside allowed area", "unstable ids of unchanged bricks",
            "whole-chunk scheme rejected (context)", "verdict"])
    for fx in fixtures(root):
        d = load(root, fx, "b_id_1")
        h = d["counters"]["history_rejection_static_camera"]
        row([fx, f"{h['blasts']} ({h['blasts_skipped']})", i(h["pixels_compared"]), i(h["changed_bricks"]),
             i(h["rejected_pixels"]), i(h["allowed_area_pixels"]), h["rejected_outside_allowed_area"],
             h["unstable_ids_of_unchanged_bricks"], i(h["whole_chunk_scheme_rejected_pixels"]),
             d["verdicts"]["verdict"]])


def gltf_scenes(root):
    return [fx for fx in fixtures(root)
            if fx.startswith("W-LIT-") and "asset" in load(root, fx, "world")["world"]["w_lit"]]


def lit(root):
    scenes = gltf_scenes(root)
    header(["scene", "asset (authors)", "file", "bytes", "SHA-256 (checked at load)"])
    for fx in scenes:
        w = load(root, fx, "world")["world"]["w_lit"]
        for f in w["files_sha256_checked_at_load"]:
            row([fx, f"`{w['asset']}` ({w['authors']})", f"`{f['name']}`", i(f["bytes"]), f"`{f['sha256']}`"])
    print()
    header(["scene", "glTF material", "fixture material", "interior material"])
    for fx in scenes:
        w = load(root, fx, "world")["world"]["w_lit"]
        for m in w["materials"]:
            row([fx, f"{m['gltf_index']} `{m['gltf_name']}`", f"{m['material']} {m['material_name']}",
                 w["interior_material"]])
    print()
    header(["scene", "triangles", "bounds (m)", "shift (voxels)", "domain (voxels)", "shell voxels",
            "interior voxels", "occupied voxels"])
    for fx in scenes:
        w = load(root, fx, "world")["world"]["w_lit"]
        size = [hi - lo for lo, hi in zip(w["bounds_min_m"], w["bounds_max_m"])]
        row([fx, i(w["triangles"]), " x ".join(f2(x) for x in size), ", ".join(str(int(x)) for x in w["shift_voxels"]),
             " x ".join(i(x) for x in w["domain_voxels"]), i(w["shell_voxels"]), i(w["interior_voxels"]),
             i(w["occupied_voxels"])])
    print()
    lit_bytes(root, scenes)


def lit_pbrt(root):
    scenes = [fx for fx in fixtures(root) if fx.startswith("W-LIT-") and fx not in gltf_scenes(root)]
    header(["scene", "source (commit)", "top file", "interior", "licence (as stated)", "attribution",
            "files read (SHA-256 checked)", "bytes"])
    for fx in scenes:
        w = load(root, fx, "world")["world"]["w_lit"]
        row([fx, f"{w['source']} (`{w['commit']}`)", f"`{w['top_file']}`", str(w["interior_scene"]).lower(),
             w["licence"], w["attribution"], i(w["files_sha256_checked_at_load"]), i(w["file_bytes"])])
    print()
    header(["scene", "triangles", "shapes", "area-light shapes (triangles)", "alpha-texture shapes (triangles, ignored)",
            "Loop subdivision (control, levels, triangles)", "named materials", "interior material (votes)"])
    for fx in scenes:
        w = load(root, fx, "world")["world"]["w_lit"]
        votes = dict((m, n) for m, n in w["interior_votes"])
        im = w["interior_material"]
        name = next(m["named_material"] for m in w["materials"] if m["material"] == im)
        row([fx, i(w["triangles"]), ", ".join(f"{k} {i(n)}" for k, n in sorted(w["shapes"].items())),
             f"{i(w['area_light']['shapes'])} ({i(w['area_light']['triangles'])})",
             f"{i(w['alpha_texture_ignored']['shapes'])} ({i(w['alpha_texture_ignored']['triangles'])})",
             "; ".join(", ".join(i(x) for x in t) for t in w["loop_subdiv_control_levels_triangles"]) or "-",
             i(len(w["materials"])), f"{im} `{name}` ({i(votes.get(im, 0))} of {i(sum(votes.values()))})"])
    print()
    header(["scene", "m per scene unit", "camera eye (m)",
            "region: chunks per side (tried: chunks, static build bytes)",
            "kept / whole triangles", "bounds (m, whole scene)", "shift (voxels)", "domain (voxels)",
            "extent (chunks)", "shell voxels", "interior voxels", "occupied voxels"])
    for fx in scenes:
        w = load(root, fx, "world")["world"]["w_lit"]
        r = w["region"]
        size = [hi - lo for lo, hi in zip(w["bounds_min_m"], w["bounds_max_m"])]
        reg = "whole scene"
        kept = "-"
        if r is not None:
            reg = f"{r['chunks_per_side']} (" + "; ".join(f"{c}: {i(b)}" for c, b in
                                                          r["tried_chunks_and_static_build_bytes"]) + ")"
            kept = f"{i(r['kept_triangles'])} / {i(r['whole_triangles'])}"
        # Record 0013's first filing predates the field (it read every scene at 1 m per unit).
        row([fx, str(w.get("metres_per_scene_unit", "not recorded")),
             ", ".join(str(x) for x in w["camera_eye_m"]), reg, kept, " x ".join(f2(x) for x in size),
             ", ".join(str(int(x)) for x in w["shift_voxels"]), " x ".join(i(x) for x in w["domain_voxels"]),
             " x ".join(i(x) for x in w["extent_size_chunks"]), i(w["shell_voxels"]), i(w["interior_voxels"]),
             i(w["occupied_voxels"])])
    print()
    lit_bytes(root, scenes)


def lit_bytes(root, scenes):
    header(["scene", "surface voxels", "non-empty bricks", "hidden bricks (share)", "payload bricks",
            "T B / surface voxel", "R B / surface voxel", "columns: extent / domain / occupied",
            "T B / column: extent / domain / occupied", "R B / column: extent / domain / occupied"])
    for fx in scenes:
        c = load(root, fx, "b_rep_1")["counters"]
        w = load(root, fx, "world")["world"]["w_lit"]
        o = c["occupied_columns"]
        t, r = c["bytes_t_table_a_style"], c["bytes_r_resident"]
        cols = [c["columns"], w["domain_columns"], o["columns_occupied"]]
        row([fx, i(c["surface_voxels"]), i(c["nonempty_bricks"]),
             f"{i(c['hidden_bricks'])} ({f3(c['hidden_brick_share'])})",
             i(c["payload_bricks_full_mixed"] + c["payload_bricks_partial"]),
             f3(c["t_bytes_per_surface_voxel"]), f3(c["r_bytes_per_surface_voxel"]),
             " / ".join(i(x) for x in cols), " / ".join(f2(t / x) for x in cols),
             " / ".join(f2(r / x) for x in cols)])
    print()
    # The judged quantity (B-0009 and c-skep M2): T bytes per surface voxel against the scene's
    # Table A row, read both ways ("differ by more than 1.5x"), with the shape counters that set it.
    buildings = {load(root, fx, "b_rep_1")["counters"]["table_a_context"][1]["table_a_b_per_surf"]
                 for fx in scenes}
    assert len(buildings) == 1 and all(
        load(root, fx, "b_rep_1")["counters"]["table_a_context"][1]["scene"] == "buildings" for fx in scenes)
    (b_buildings,) = buildings
    header(["scene", "Table A scene (B/surf)", "T B/surf", "ratio", "within 1.5x both ways",
            f"ratio to buildings ({b_buildings})", "surface voxels / non-empty brick",
            "surface voxels / occupied column", "mean payload B / payload brick"])
    for fx in scenes:
        d = load(root, fx, "b_rep_1")
        c, v = d["counters"], d["verdicts"]["table_a_1_5x"]["detail"]
        ratio = c["t_bytes_per_surface_voxel"] / v["table_a_b_per_surf"]
        row([fx, f"{v['scene']} ({v['table_a_b_per_surf']})", f3(c["t_bytes_per_surface_voxel"]), f3(ratio),
             str(1 / 1.5 <= ratio <= 1.5).lower(), f3(c["t_bytes_per_surface_voxel"] / b_buildings),
             f2(c["surface_voxels"] / c["nonempty_bricks"]),
             f2(c["surface_voxels"] / c["occupied_columns"]["columns_occupied"]),
             f2(c["mean_payload_bytes_per_payload_brick"])])
    print()
    hist = sorted({int(k) for fx in scenes
                   for k in load(root, fx, "b_rep_1")["counters"]["palette_histogram_payload_bricks"]})
    header(["scene", "payload bricks by distinct materials"] + [str(k) for k in hist])
    for fx in scenes:
        h = load(root, fx, "b_rep_1")["counters"]["palette_histogram_payload_bricks"]
        tot = sum(h.values())
        row([fx, i(tot)] + [f"{i(h.get(str(k), 0))} ({f3(h.get(str(k), 0) / tot)})" for k in hist])


SECTIONS = {
    "env": env,
    "gate2": gate2,
    "adversarial": adversarial,
    "oracle": oracle,
    "aadf-primary": aadf_primary,
    "aadf-sun": aadf_sun,
    "aadf-pooled": aadf_pooled,
    "aadf-adversarial": aadf_adversarial,
    "aadf-reference": aadf_reference,
    "ds5": ds5,
    "icount": icount,
    "rep": rep,
    "rep-materials": rep_materials,
    "window": window,
    "fmt": fmt,
    "fmt-delta": fmt_delta,
    "fmt-storage": fmt_storage,
    "id": ids,
    "lit": lit,
    "lit-pbrt": lit_pbrt,
}


def main():
    if len(sys.argv) != 3 or sys.argv[2] not in SECTIONS:
        sys.stderr.write(__doc__)
        sys.exit(2)
    SECTIONS[sys.argv[2]](sys.argv[1])


if __name__ == "__main__":
    main()
