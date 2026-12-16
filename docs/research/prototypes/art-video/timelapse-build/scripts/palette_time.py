#!/usr/bin/env python3
"""Palette and sharpness statistics over time for the 160 sampled frames (f_k at t = 5k + 2.467 s).

Run: python3 -I palette_time.py FRAMES_DIR OUT.json
Uses region_stats / contrast_stats from a copy of art/stats.py (artstats.py), on full 1920x1080
frames with no UI mask (the video shows no game UI; the end card frames f_0158, f_0159 are
excluded from phase summaries). Phases are fixed by the shot list:
  build   t < 331.6   (overhead builder views, daytime)
  walk_d  331.6 .. 615.0  (eye-level, daytime)
  walk_s  615.8 .. 670.3  (eye-level, sunset/dusk)
  walk_n  670.4 .. 789.0  (eye-level, night)
"""
import json
import os
import sys

import numpy as np
from PIL import Image

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from artstats import contrast_stats, linear_to_oklab, region_stats, srgb_to_linear  # noqa: E402

PHASES = [("build", 0.0, 331.6), ("walk_d", 331.6, 615.0), ("walk_s", 615.8, 670.3),
          ("walk_n", 670.4, 789.0)]


def main():
    d, out = sys.argv[1], sys.argv[2]
    rows = []
    for k in range(160):
        t = 5 * k + 2.467
        enc = np.asarray(Image.open(os.path.join(d, f"f_{k:04d}.jpg")).convert("RGB")).astype(np.float64) / 255
        lab = linear_to_oklab(srgb_to_linear(enc).reshape(-1, 3)).reshape(enc.shape)
        valid = np.ones(enc.shape[:2], bool)
        rs = region_stats(enc, lab, valid)
        cs = contrast_stats(lab, np.zeros(enc.shape[:2], bool))
        ph = next((p for p, a, b in PHASES if a <= t < b), None)
        rows.append(dict(k=k, t=round(t, 3), phase=ph, L_p50=rs["L_pct"]["p50"], L_p5=rs["L_pct"]["p5"],
                         L_p95=rs["L_pct"]["p95"], C_p50=rs["chroma_pct"]["p50"], C_p90=rs["chroma_pct"]["p90"],
                         chromatic_share=rs["chromatic_share"], hue_hist=rs["hue_hist_30deg"],
                         mean_lab=rs["mean_lab"], lit_b=rs["lit"]["mean_b"], shadow_b=rs["shadow"]["mean_b"],
                         lit_hue=rs["lit"]["hue_of_mean"], shadow_hue=rs["shadow"]["hue_of_mean"],
                         lit_a=rs["lit"]["mean_a"], shadow_a=rs["shadow"]["mean_a"],
                         clip_white=rs["clip_white"], clip_black=rs["clip_black"],
                         lc_fine=cs["lc_fine"], lc_mid=cs["lc_mid"], global_std=cs["global_std"],
                         sharp_bands=cs["sharpness_by_band"]))
        print(k, round(t, 1), ph, rows[-1]["L_p50"], rows[-1]["C_p50"], flush=True)
    summ = {}
    for p, a, b in PHASES:
        sel = [r for r in rows if r["phase"] == p]
        if not sel:
            continue

        def med(key):
            return round(float(np.median([r[key] for r in sel])), 4)
        hh = np.mean([r["hue_hist"] for r in sel], axis=0)
        sb = np.median([r["sharp_bands"] for r in sel], axis=0)
        summ[p] = dict(n=len(sel), L_p50=med("L_p50"), L_p5=med("L_p5"), L_p95=med("L_p95"), C_p50=med("C_p50"),
                       C_p90=med("C_p90"), chromatic_share=med("chromatic_share"), lit_b=med("lit_b"),
                       shadow_b=med("shadow_b"), lit_a=med("lit_a"), shadow_a=med("shadow_a"),
                       lit_hue=med("lit_hue"), shadow_hue=med("shadow_hue"), lc_fine=med("lc_fine"),
                       lc_mid=med("lc_mid"), global_std=med("global_std"), clip_white=med("clip_white"),
                       clip_black=med("clip_black"),
                       hue_hist_mean=[round(float(x), 3) for x in hh],
                       sharp_bands_median=[round(float(x), 3) for x in sb])
    json.dump(dict(rows=rows, phases=summ), open(out, "w"), indent=0)
    print(json.dumps(summ, indent=1))


if __name__ == "__main__":
    main()
