"""blur_ours.py OUT_DIR: how much leaf-scale silhouette roughness survives a subtle blur on OUR
silhouette renders (tree_T*_sil_lod0, lobe D = 195 px). Same stand-in for depth of field as the
form study's blur_sensitivity.py: a blur on the 8-bit sRGB values (Gaussian sigma, or a disc of
radius R), not a thin-lens model in linear HDR. Two classifications per blurred image:
  (a) "colour": sky = OKLCh hue within +-30 deg of our constant sky's hue, C >= CMIN, L >= LMIN
      (the form study's rule type, --bg-hue, on ref1's treeline), everything else object;
  (b) "indicator": the AOV foliage indicator blurred with the same kernel, thresholded at 0.5.
Pixels whose unblurred AOV class is "other" (bark), dilated by ceil(3 sigma_eq) + 1, stay other.
silhouette.py (unchanged) then measures E_oc at D/64, D/32, D/16 with --mask.
Run: python3 -I scripts/blur_ours.py out
Tier resolution (independent-check correction CF-2, 2026-12-16):
    python3 -I scripts/blur_ours.py out/fix/r1080 --rows 1080
renders tree_T*_sil_lod0_r1080 (same camera, frame scaled to 1080 rows, D = 195 x 1080 / 540) and
scales the kernels with the frame: Gaussians 0.54k, 0.92k and 1.84k px (k = rows / 540: the same
R/H and leaf fractions as at 540 rows) and discs of R/H 0.002, 0.003 and 0.004 (R = R/H x rows).
Without --rows the behaviour is unchanged.
"""
import json
import math
import os
import subprocess
import sys

import numpy as np
from PIL import Image

FORM = "/tmp/claude-0/s/285910156668/scratchpad/refimg/form"
sys.path.insert(0, FORM)
from silhouette import gaussian, srgb8_to_oklab  # noqa: E402

SIL = os.path.join(FORM, "silhouette.py")
RADII = "0.015625,0.03125,0.0625"
D = 195.0
# sigma list: 0; 0.54 and 1.08 px are the Gaussian equivalents (sigma = R/2, equal second moment)
# of the colour analysis' in-progress far and near caps R/H = 0.002 and 0.004 at H = 540;
# 0.92 and 1.84 px are 0.1 x the projected leaf length of T1 (6 voxels) and T2 (12 voxels) at
# 1.53 px per voxel; 2 and 3 px bracket the form study's sensitivity table.
KERNELS = [("g", 0.0), ("g", 0.54), ("g", 0.92), ("g", 1.08), ("g", 1.84), ("g", 2.0), ("g", 3.0), ("disc", 1.08), ("disc", 2.16)]


def disc_kernel(R):
    n = int(math.ceil(R)) + 1
    k = np.zeros((2 * n + 1, 2 * n + 1))
    s = (np.arange(8) + 0.5) / 8 - 0.5
    for i in range(2 * n + 1):
        for j in range(2 * n + 1):
            y = (i - n) + s[:, None]
            x = (j - n) + s[None, :]
            k[i, j] = np.mean(x * x + y * y <= R * R)
    return k / k.sum()


def conv2(img, k):
    n = k.shape[0] // 2
    p = np.pad(img, n, mode="edge")
    out = np.zeros_like(img, dtype=np.float64)
    H, W = img.shape
    for i in range(k.shape[0]):
        for j in range(k.shape[1]):
            if k[i, j] != 0:
                out += k[i, j] * p[i:i + H, j:j + W]
    return out


def blur(ch, kind, v):
    if v == 0:
        return ch.astype(np.float64)
    return gaussian(ch, v) if kind == "g" else conv2(ch.astype(np.float64), disc_kernel(v))


def dilate(mask, r):
    """Binary dilation by a disc of radius r (no wrap-around: outside the image is False)."""
    H, W = mask.shape
    p = np.pad(mask, r, mode="constant", constant_values=False)
    out = np.zeros_like(mask)
    for dy in range(-r, r + 1):
        for dx in range(-r, r + 1):
            if dx * dx + dy * dy <= r * r:
                out |= p[r + dy:r + dy + H, r + dx:r + dx + W]
    return out


def main():
    global D, KERNELS
    out = sys.argv[1]
    rows = 540
    if len(sys.argv) > 2:
        assert sys.argv[2] == "--rows" and len(sys.argv) == 4, "usage: blur_ours.py OUT_DIR [--rows N]"
        rows = int(sys.argv[3])
    suffix = "" if rows == 540 else f"_r{rows}"
    if rows != 540:
        k = rows / 540
        D = 195.0 * k
        KERNELS = [("g", 0.0), ("g", round(0.54 * k, 3)), ("g", round(0.92 * k, 3)), ("g", round(1.84 * k, 3)),
                   ("disc", round(0.002 * rows, 3)), ("disc", round(0.003 * rows, 3)), ("disc", round(0.004 * rows, 3))]
    od = os.path.join(out, "blur")
    os.makedirs(od, exist_ok=True)
    sky8 = None
    res = {}
    for v in ("T0", "T1", "T2"):
        name = f"tree_{v}_sil_lod0{suffix}"
        A = np.asarray(Image.open(os.path.join(out, name + ".png")).convert("RGB")).astype(np.float64)
        M = np.asarray(Image.open(os.path.join(out, name + "_mask.png")))
        other = M == 128
        obj = (M == 255).astype(np.float64)
        if sky8 is None:
            sky8 = A[0, 0].astype(np.uint8)  # the top-left pixel is sky in every sil render
            lab = srgb8_to_oklab(sky8[None, :])[0]
            sky_h = math.degrees(math.atan2(lab[2], lab[1])) % 360
            sky_c = math.hypot(lab[1], lab[2])
            sky_l = lab[0]
            cmin = min(0.035, 0.5 * sky_c)
            rule = {"sky_srgb8": sky8.tolist(), "sky_L_C_h": [sky_l, sky_c, sky_h], "hue_range": [sky_h - 30, sky_h + 30], "Cmin": cmin, "Lmin": 0.5}
        res[v] = {}
        for kind, val in KERNELS:
            B = np.stack([blur(A[..., c], kind, val) for c in range(3)], -1)
            B8 = np.clip(np.round(B), 0, 255).astype(np.uint8)
            lab = srgb8_to_oklab(B8.reshape(-1, 3)).reshape(B8.shape)
            h = np.degrees(np.arctan2(lab[..., 2], lab[..., 1])) % 360
            c = np.hypot(lab[..., 1], lab[..., 2])
            dh = (h - sky_h + 180) % 360 - 180
            bg = (np.abs(dh) < 30) & (c >= cmin) & (lab[..., 0] >= 0.5)
            sig_eq = val if kind == "g" else val / 2
            oth = dilate(other, int(math.ceil(3 * sig_eq)) + 1) if val > 0 else other
            ind = blur(obj, kind, val) >= 0.5
            tag = f"{kind}{val:g}"
            img_p = os.path.join(od, f"{name}_{tag}.png")
            Image.fromarray(B8).save(img_p)
            for cls_name, objmask in (("colour", ~bg), ("indicator", ind)):
                m = np.where(oth, 128, np.where(objmask, 255, 0)).astype(np.uint8)
                mp = os.path.join(od, f"{name}_{tag}_{cls_name}_mask.png")
                Image.fromarray(m).save(mp)
                jp = os.path.join(od, f"{name}_{tag}_{cls_name}.json")
                subprocess.run([sys.executable, "-I", SIL, img_p, "--roi", "0", "0", str(A.shape[1]), str(A.shape[0]), "--mask", mp,
                                "--ref-length", str(D), "--radii", RADII, "--label", f"{name}_{tag}_{cls_name}", "--json", jp],
                               check=True, stdout=subprocess.DEVNULL)
                r = json.load(open(jp))
                res[v].setdefault(cls_name, {})[tag] = {"sigma_eq_px": sig_eq, "E_oc": [x["E_oc"] for x in r["radii"]],
                                                       "E_open": [x["E_open"] for x in r["radii"]], "E_close": [x["E_close"] for x in r["radii"]],
                                                       "L0_px": [x["L0_px"] for x in r["radii"]]}
            print(v, tag, {k: [round(e, 3) for e in res[v][k][tag]["E_oc"]] for k in res[v]})
    # Kept fractions of the excess relative to sigma 0, per radius.
    kept = {}
    for v in res:
        for cls_name in res[v]:
            e0 = res[v][cls_name]["g0"]["E_oc"]
            for tag, d in res[v][cls_name].items():
                kept.setdefault(v, {}).setdefault(cls_name, {})[tag] = [round(e / e0[i], 3) if e0[i] > 1e-6 else None for i, e in enumerate(d["E_oc"])]
    summary = {"rule": rule, "D_px": D, "radii": RADII, "kernels": KERNELS, "results": res, "kept_fraction_vs_unblurred": kept}
    if rows != 540:
        summary = {"rows": rows, **summary}
    json.dump(summary,
              open(os.path.join(od, "blur_summary.json"), "w"), indent=1)


if __name__ == "__main__":
    main()
