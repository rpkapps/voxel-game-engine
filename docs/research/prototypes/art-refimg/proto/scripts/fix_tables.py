"""fix_tables.py OUT_DIR [OUT_DIR ...]: print the silhouette and blur numbers the prototype report
quotes after the independent check (CF-2): for each OUT_DIR, E_oc per sil render with px per voxel,
E_open / E_close at D/32, box dimension and the rise D/16 / D/64; then, if OUT_DIR/blur exists,
E_oc per kernel (colour rule) and the kept fraction vs unblurred over the three radii, per variant
and pooled over T1 and T2, colour / indicator. Arithmetic on sil_ours.py and blur_ours.py output
only (2026-12-16)."""
import json
import os
import sys


def rng(xs):
    xs = [x for x in xs if x is not None]
    return f"{min(xs):.2f}-{max(xs):.2f}"


for out in sys.argv[1:]:
    sil = json.load(open(os.path.join(out, "sil", "summary.json")))
    print("==", out)
    for row in sil["rows"]:
        if "_sil_lod0" not in row["render"]:
            continue
        e = [r["E_oc"] for r in row["radii"]]
        d32 = row["radii"][1]
        rise = e[2] / e[0] if e[0] > 0 else float("nan")
        print(f"  sil {row['render']}: D {row['D_px']} px/voxel {row['px_per_voxel_at_canopy_centre']:.2f} "
              f"r {'/'.join(f'{r['px']:.1f}' for r in row['radii'])} E_oc {e[0]:.3f}/{e[1]:.3f}/{e[2]:.3f} "
              f"open/close@D32 {d32['E_open']:.3f}/{d32['E_close']:.3f} box {row['box']:.3f} rise D16/D64 {rise:.2f}")
    bpath = os.path.join(out, "blur", "blur_summary.json")
    if not os.path.exists(bpath):
        continue
    b = json.load(open(bpath))
    kept = b["kept_fraction_vs_unblurred"]
    print(f"  blur rows {b.get('rows', 540)} D {b['D_px']}")
    for k, s in b["kernels"]:
        tag = f"{k}{s:g}"
        cells = []
        for v in ("T1", "T2"):
            e = b["results"][v]["colour"][tag]["E_oc"]
            cells.append(f"{v} E {e[0]:.3f}/{e[1]:.3f}/{e[2]:.3f} kept c {rng(kept[v]['colour'][tag])} "
                         f"i {rng(kept[v]['indicator'][tag])} (D/32 c {kept[v]['colour'][tag][1]:.2f})")
        pc = kept["T1"]["colour"][tag] + kept["T2"]["colour"][tag]
        pi = kept["T1"]["indicator"][tag] + kept["T2"]["indicator"][tag]
        e1 = b["results"]["T1"]["colour"][tag]["E_oc"]
        e2 = b["results"]["T2"]["colour"][tag]["E_oc"]
        print(f"  {tag}: " + " | ".join(cells) + f" | pooled T1+T2 c {rng(pc)} i {rng(pi)}"
              f" | rise T1 {e1[2] / e1[0] if e1[0] else float('nan'):.2f} T2 {e2[2] / e2[0] if e2[0] else float('nan'):.2f}")
