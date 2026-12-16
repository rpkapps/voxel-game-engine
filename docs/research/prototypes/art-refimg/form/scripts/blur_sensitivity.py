"""blur_sensitivity.py OUT_JSON: how input blur changes silhouette.py's numbers (R-OI).
ref1's green treeline ROI ([removed]) is Gaussian-blurred (sigma 0, 1, 2, 3, 4 px, applied to
the 8-bit sRGB values, a stand-in for depth-of-field blur; not a thin-lens model) and re-measured
with the same segmentation and radii as sil/r1_green.json. Writes E_oc per radius per sigma.
Independent-check correction CF-11 (2026-12-16): the channel avatar ([removed]) is "other"
(--exclude), not forced to background (--set-bg); the numbers are unchanged (the avatar lies far
from the canopy outline)."""
import sys, os, json, subprocess
import numpy as np
from PIL import Image
here = os.path.dirname(os.path.dirname(os.path.abspath(sys.argv[0])))
sys.path.insert(0, here)
from silhouette import gaussian

def _rf12(key):
    """Ruling R-F12 (2026-12-16): reference-frame coordinates were removed from the repository copy
    of this script. They load from a JSON file outside the repository named by $R_OI_COORDS."""
    import json as _json, os as _os
    path = _os.environ.get("R_OI_COORDS")
    if not path:
        raise SystemExit("R-F12: %s was removed from this copy; set R_OI_COORDS to the JSON file "
                         "outside the repository that holds it" % key)
    with open(path) as f:
        return _json.load(f)[key]

B_ = _rf12('form/scripts/blur_sensitivity.py:B')
x0, y0, x1, y1 = B_['roi']
A = np.asarray(Image.open(os.path.join(here, "png/ref1.png")).convert("RGB"))[y0:y1, x0:x1].astype(float)
ex = [a for e in B_['exclude'] for a in ['--exclude'] + [str(v) for v in e]]
out = {}
for s in (0, 1, 2, 3, 4):
    B = np.stack([gaussian(A[..., c], s) for c in range(3)], -1) if s else A
    p = os.path.join(here, f"sil/blur_s{s}.png")
    Image.fromarray(np.clip(np.round(B), 0, 255).astype(np.uint8)).save(p)
    j = os.path.join(here, f"sil/blur_s{s}.json")
    subprocess.run([sys.executable, "-I", os.path.join(here, "silhouette.py"), p, "--roi", *[str(v) for v in B_['roi_in_crop']],
                    "--bg-hue", "240,310,0.035,0.50", *ex,
                    "--ref-length", "190", "--radii", "0.015625,0.03125,0.0625", "--json", j], check=True, stdout=subprocess.DEVNULL)
    r = json.load(open(j))
    out[f"sigma_{s}px"] = {f"r={x['px']}px": {"E_open": x["E_open"], "E_close": x["E_close"], "E_oc": x["E_oc"]} for x in r["radii"]}
    os.remove(p)
json.dump(out, open(sys.argv[1], "w"), indent=1)
print(json.dumps(out, indent=1))
