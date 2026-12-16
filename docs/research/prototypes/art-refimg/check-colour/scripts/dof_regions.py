"""List accepted automatic fits (main run: in-focus floor, |step| >= 0.15) inside named regions; split
ref4 bushes_left into its near (lower) and mid (upper) parts; recompute region medians independently."""
import json, numpy as np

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

d = json.load(open('/tmp/claude-0/s/285910156668/scratchpad/refimg/colour/out/autoedges_finfocus.json'))
def fits(rid, box, step=0.15):
    x0, y0, x1, y1 = box
    out = []
    for f in d['images'][rid]['fits']:
        if not f['accepted'] or abs(f['step_dL']) < step: continue
        cx, cy = f['centre']
        if x0 <= cx < x1 and y0 <= cy < y1: out.append((round(cx), round(cy), round(f['R_disc_fit'], 2), round(f['step_dL'], 3)))
    return out
H = {'ref1': 1114, 'ref2': 1119, 'ref3': 1119, 'ref4': 1097}
for rid, name, box in _rf12('check-colour/scripts/dof_regions.py:REGIONS'):
    for step in (0.15, 0.06):
        f = fits(rid, box, step)
        R = [x[2] for x in f]
        med = float(np.median(R)) if R else None
        print(f'{rid} {name} step>={step}: n={len(R)} median R={med} R/H={round(med / H[rid], 5) if med is not None else None}')
    print('   fits (cx, cy, R, step):', fits(rid, box, 0.15))
