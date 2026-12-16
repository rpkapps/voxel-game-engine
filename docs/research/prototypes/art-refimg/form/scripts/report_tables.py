"""report_tables.py RESULTS_JSON: prints the element conversion table of report.md (markdown)
from results.json, so the report's numbers are generated, not retyped. Run from the form folder:
    python3 -I scripts/report_tables.py results.json > tables.md"""
import sys, json

d = json.load(open(sys.argv[1]))
PLANE = {"facade": "facade (door depth)", "ridge": "ridge (x1.13 farther) [INF]",
         "front_of_facade": "in front of facade (upper bound)", "behind_facade": "behind facade (lower bound)",
         "behind_facade_height": "behind facade (height: see bound)",
         "parapet": "ref4 parapet [ASSUMPTION merlon]", "none": "no scale (px only)"}


def rng(v, nd=2):
    if v is None:
        return "-"
    a, b = v
    f = f"{{:.{nd}f}}"
    return f.format(a) if a == b else f"{f.format(a)}-{f.format(b)}"


print("| id | image, region x0,y0,x1,y1 | tag | depth plane | px | m (DH = 2.1 m) | DH (door depth only) |"
      " LOD0 / LOD1 / LOD2 voxels | d_max LOW / MID / HIGH (m) | class | vs real |")
print("|---|---|---|---|---|---|---|---|---|---|---|")
for e in d["elements"]:
    reg = ",".join(str(x) for x in e["region"])
    tag = e["tag"].split(" ", 1)
    tag = f"[{tag[0]} R-OI] {tag[1] if len(tag) > 1 else ''}".strip()
    px = rng(e["px"], 1) if any(isinstance(x, float) and x != int(x) for x in e["px"]) else rng(e["px"], 0)
    if "m" in e:
        m = rng(e["m"], 3)
        dh = rng(e["DH"], 2) if e["plane"] == "facade" else "-"
        v = e["voxels"]
        vox = f'{rng(v["LOD0"],1)} / {rng(v["LOD1"],1)} / {rng(v["LOD2"],1)}'
        dm = e["d_max_m"]
        dmax = f'{rng(dm["LOW"],0)} / {rng(dm["MID"],0)} / {rng(dm["HIGH"],0)}'
    else:
        m = dh = vox = dmax = "not converted (no scale)"
    sty = e.get("stylisation_factor")
    sty = f"x{rng(sty,1)}" if sty else "-"
    if e.get("bound"):
        sty += f"; bound: {e['bound']}"
    cls = e["cls"]
    if e.get("smallest_dim_voxels"):
        cls += f" (smallest dim {rng(e['smallest_dim_voxels']['LOD0'],1)} vox)"
    print(f"| {e['id']} | {e['img']} {reg} | {tag} | {PLANE.get(e['plane'], e['plane'])} | {px} | {m} | {dh} | {vox} | {dmax} | {cls} | {sty} |")
