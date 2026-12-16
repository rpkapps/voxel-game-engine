"""blur_low.py RENDER_DIR ROWS OUT_DIR: kept fraction of the leaf-scale outline on OUR silhouette
renders (tree_T*_sil_lod0[_rROWS]) at a disc blur of R/H 0.001, the extra B-DOF-EYE sweep point
added after the independent check of the synthesis (CS-2). It reuses the prototype's
blur_ours.py functions unchanged (imported by path; SHA-256 367609ba...) and runs three kernels:
g0 (unblurred, the denominator), disc R/H 0.001 (new) and disc R/H 0.002 (a control that must
reproduce blur_ours.py's published value). Classification, dilation of "other" pixels and the
silhouette.py call are exactly blur_ours.py's. Reads only our own renders; writes only OUT_DIR.
Run (from refimg/, 2026-12-16):
    nice -n 10 python3 -I synth/scripts/blur_low.py proto/out 540 synth/work/blur_low/r540
    nice -n 10 python3 -I synth/scripts/blur_low.py proto/out/fix/r1080 1080 synth/work/blur_low/r1080
    nice -n 10 python3 -I synth/scripts/blur_low.py proto/out/fix/r1440 1440 synth/work/blur_low/r1440
"""
import importlib.util
import json
import math
import os
import subprocess
import sys

import numpy as np
from PIL import Image

BO = "/tmp/claude-0/s/285910156668/scratchpad/refimg/proto/scripts/blur_ours.py"
spec = importlib.util.spec_from_file_location("blur_ours", BO)
bo = importlib.util.module_from_spec(spec)
spec.loader.exec_module(bo)


def rng(xs):
    xs = [x for x in xs if x is not None]
    return [round(min(xs), 3), round(max(xs), 3)]


def main():
    src, rows, od = sys.argv[1], int(sys.argv[2]), sys.argv[3]
    os.makedirs(od, exist_ok=True)
    suffix = "" if rows == 540 else f"_r{rows}"
    D = 195.0 * rows / 540
    kernels = [("g", 0.0), ("disc", round(0.001 * rows, 3)), ("disc", round(0.002 * rows, 3))]
    sky8 = None
    res = {}
    for v in ("T0", "T1", "T2"):
        name = f"tree_{v}_sil_lod0{suffix}"
        A = np.asarray(Image.open(os.path.join(src, name + ".png")).convert("RGB")).astype(np.float64)
        M = np.asarray(Image.open(os.path.join(src, name + "_mask.png")))
        other = M == 128
        obj = (M == 255).astype(np.float64)
        if sky8 is None:
            sky8 = A[0, 0].astype(np.uint8)
            lab = bo.srgb8_to_oklab(sky8[None, :])[0]
            sky_h = math.degrees(math.atan2(lab[2], lab[1])) % 360
            sky_c = math.hypot(lab[1], lab[2])
            cmin = min(0.035, 0.5 * sky_c)
        res[v] = {}
        for kind, val in kernels:
            B = np.stack([bo.blur(A[..., c], kind, val) for c in range(3)], -1)
            B8 = np.clip(np.round(B), 0, 255).astype(np.uint8)
            lab = bo.srgb8_to_oklab(B8.reshape(-1, 3)).reshape(B8.shape)
            h = np.degrees(np.arctan2(lab[..., 2], lab[..., 1])) % 360
            c = np.hypot(lab[..., 1], lab[..., 2])
            dh = (h - sky_h + 180) % 360 - 180
            bg = (np.abs(dh) < 30) & (c >= cmin) & (lab[..., 0] >= 0.5)
            sig_eq = val if kind == "g" else val / 2
            oth = bo.dilate(other, int(math.ceil(3 * sig_eq)) + 1) if val > 0 else other
            ind = bo.blur(obj, kind, val) >= 0.5
            tag = f"{kind}{val:g}"
            img_p = os.path.join(od, f"{name}_{tag}.png")
            Image.fromarray(B8).save(img_p)
            for cls_name, objmask in (("colour", ~bg), ("indicator", ind)):
                m = np.where(oth, 128, np.where(objmask, 255, 0)).astype(np.uint8)
                mp = os.path.join(od, f"{name}_{tag}_{cls_name}_mask.png")
                Image.fromarray(m).save(mp)
                jp = os.path.join(od, f"{name}_{tag}_{cls_name}.json")
                subprocess.run([sys.executable, "-I", bo.SIL, img_p, "--roi", "0", "0", str(A.shape[1]), str(A.shape[0]),
                                "--mask", mp, "--ref-length", str(D), "--radii", bo.RADII, "--label",
                                f"{name}_{tag}_{cls_name}", "--json", jp], check=True, stdout=subprocess.DEVNULL)
                r = json.load(open(jp))
                res[v].setdefault(cls_name, {})[tag] = [x["E_oc"] for x in r["radii"]]
    kept = {}
    for v in res:
        for cls_name in res[v]:
            e0 = res[v][cls_name]["g0"]
            for tag, e in res[v][cls_name].items():
                kept.setdefault(v, {}).setdefault(cls_name, {})[tag] = [
                    round(x / e0[i], 3) if e0[i] > 1e-6 else None for i, x in enumerate(e)]
    pooled = {}
    for kind, val in kernels:
        tag = f"{kind}{val:g}"
        pooled[tag] = {cls: rng(kept["T1"][cls][tag] + kept["T2"][cls][tag]) for cls in ("colour", "indicator")}
    summary = {"rows": rows, "D_px": D, "radii": bo.RADII, "kernels": kernels, "E_oc": res,
               "kept_fraction_vs_unblurred": kept, "pooled_T1_T2_kept_range": pooled}
    json.dump(summary, open(os.path.join(od, "blur_low_summary.json"), "w"), indent=1)
    print(json.dumps({"rows": rows, "pooled_T1_T2_kept_range": pooled,
                      "E_oc_g0": {v: [round(x, 3) for x in res[v]["colour"]["g0"]] for v in res}}))


if __name__ == "__main__":
    main()
