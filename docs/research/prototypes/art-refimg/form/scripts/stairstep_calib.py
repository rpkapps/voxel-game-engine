"""stairstep_calib.py OUT_JSON: calibration of silhouette.py (unchanged; imported, not modified) for
voxel stair-steps and right-angle corners. Written for the independent-check corrections CF-3 and
CF-4 of the R-OI form study (2026-12-16). Run from the form folder:
    python3 -I scripts/stairstep_calib.py sil/stairstep_calib.json

Part 1 reproduces silhouette.py --selftest's calibration line exactly (disc D = 300 px at 2, 4 and
8 px per voxel, no supersampling). That test ties px per voxel to voxels per D (150, 75, 37.5
voxels across D), so it cannot say which of the two drives the excess.

Part 2 separates them: voxelised discs N voxels across (N = 37.5, 75, 127, 150; 127 is a 3.17 m
lobe at 2.5 cm) drawn at p px per voxel (p = 1.54, 2, 3.08, 4.1, 4.61, 8: the prototype's 540-,
1080-, 1440- and 1620-row silhouette densities among them), D = N p px, radii D/64, D/32, D/16.
A voxel is occupied iff its centre lies inside the disc; each pixel takes the majority of 3 x 3
samples (like the prototype's AOV mask); the disc centre sits at a fixed sub-voxel offset
(0.37, 0.61 voxel) so the quadrants differ. A 2-D disc is a stand-in for a voxelised sphere's
outline, not a render of one.

Part 3 tests right-angle features with known answers: an axis-aligned square of side s = D =
300 px (opening rounds its 4 corners: exact E_oc = (8 - 2 pi) r / (4 s - (8 - 2 pi) r)) and comb
edges (teeth w wide and h tall on a period 2w: exact E_oc = h / w once 2r > w).
"""
import json
import math
import os
import sys

import numpy as np

FORM = os.path.dirname(os.path.dirname(os.path.abspath(sys.argv[0])))
sys.path.insert(0, FORM)
from silhouette import analyse  # noqa: E402

RADII = (1 / 64, 1 / 32, 1 / 16)


def eoc(cls, D, radii=RADII):
    r, _ = analyse(cls, D, radii_frac=radii)
    return {"radii_px": [row["px"] for row in r["radii"]], "E_oc": [row["E_oc"] for row in r["radii"]],
            "E_open": [row["E_open"] for row in r["radii"]], "E_close": [row["E_close"] for row in r["radii"]],
            "L0_px": [row["L0_px"] for row in r["radii"]]}


def part1():
    """Verbatim copy of silhouette.py's selftest step 6."""
    cal = {}
    for p in (2, 4, 8):
        yy2, xx2 = np.mgrid[0:480, 0:480].astype(float)
        cx = (np.floor(xx2 / p) + 0.5) * p
        cy = (np.floor(yy2 / p) + 0.5) * p
        cls = ((cx - 240) ** 2 + (cy - 240) ** 2 <= 150 ** 2).astype(int)
        r, _ = analyse(cls, 300, radii_frac=RADII)
        cal[f"{p}px_per_voxel"] = {f"r={row['px']}px": row["E_oc"] for row in r["radii"]}
    return cal


def voxel_disc(N, p, ss=3, off=(0.37, 0.61)):
    D = N * p
    margin = int(math.ceil(0.25 * D + 3 + 2 + 2 * p + 8))
    side = int(math.ceil(D)) + 2 * margin
    c = (margin + D / 2 + off[0] * p, margin + D / 2 + off[1] * p)  # disc centre (px), not on a voxel corner
    acc = np.zeros((side, side), dtype=np.int32)
    yy, xx = np.mgrid[0:side, 0:side].astype(np.float64)
    for a in range(ss):
        for b in range(ss):
            x = xx + (b + 0.5) / ss
            y = yy + (a + 0.5) / ss
            vx = (np.floor((x - c[0]) / p) + 0.5) * p
            vy = (np.floor((y - c[1]) / p) + 0.5) * p
            acc += (vx * vx + vy * vy <= (D / 2) ** 2)
    return (acc * 2 > ss * ss).astype(int), D


def part2():
    out = []
    for N in (37.5, 75.0, 127.0, 150.0):
        for p in (1.54, 2.0, 3.08, 4.1, 4.61, 8.0):
            cls, D = voxel_disc(N, p)
            r = eoc(cls, D)
            row = {"voxels_per_D": N, "px_per_voxel": p, "D_px": round(D, 2), **r}
            out.append(row)
            print("disc N", N, "p", p, "D", round(D, 1), "E_oc", r["E_oc"], flush=True)
    return out


def part3():
    res = {}
    s, D = 300, 300
    H = W = 600
    yy, xx = np.mgrid[0:H, 0:W]
    sq = ((xx >= 150) & (xx < 450) & (yy >= 150) & (yy < 450)).astype(int)
    r = eoc(sq, D)
    k = 8 - 2 * math.pi
    r["expected_E_oc"] = [round(k * rp / (4 * s - k * rp), 4) for rp in r["radii_px"]]
    r["one_plus_E_ratio_measured_over_expected"] = [round((1 + a) / (1 + b), 4) for a, b in zip(r["E_oc"], r["expected_E_oc"])]
    res["square_s300"] = r
    for w, h in ((6, 12), (10, 5)):
        Hc, Wc = 800, 1400
        yy, xx = np.mgrid[0:Hc, 0:Wc]
        tooth = (xx // w) % 2 == 0
        comb = ((yy >= 400) | (tooth & (yy >= 400 - h))).astype(int)
        r = eoc(comb, 256, radii=(1 / 128, 1 / 64, 1 / 32, 1 / 16))
        r["expected_E_oc_when_2r_gt_w"] = h / w
        r["one_plus_E_ratio_measured_over_expected"] = [round((1 + a) / (1 + h / w), 4) if 2 * rp > w else None
                                                        for a, rp in zip(r["E_oc"], r["radii_px"])]
        res[f"comb_w{w}_h{h}"] = r
        print("comb", w, h, r["E_oc"], flush=True)
    print("square", res["square_s300"]["E_oc"], res["square_s300"]["expected_E_oc"], flush=True)
    return res


def main():
    cal = part1()
    ref = json.load(open(os.path.join(FORM, "sil", "selftest.json")))["calibration_voxelised_disc_D300"]
    assert cal == ref, (cal, ref)
    print("part 1 reproduces sil/selftest.json:", cal, flush=True)
    res = {"version": "stairstep_calib.py 1.0 (R-OI form study, independent-check corrections CF-3/CF-4, 2026-12-16)",
           "silhouette_py_sha256": __import__("hashlib").sha256(open(os.path.join(FORM, "silhouette.py"), "rb").read()).hexdigest(),
           "part1_selftest_reproduced": cal,
           "part3_right_angles": part3(),
           "part2_voxelised_disc_by_N_and_p": part2()}
    json.dump(res, open(sys.argv[1], "w"), indent=1)


if __name__ == "__main__":
    main()
