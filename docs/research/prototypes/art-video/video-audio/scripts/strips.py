"""Group onsets (gap > 0.25 s starts a new group) and render one 3-frame strip per group.
Usage: python3 -I strips.py <name> <video> <datadir> <outdir>"""
import json, os, subprocess, sys
name, vid, dd, out = sys.argv[1:5]
FONT = "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf"
d = json.load(open("%s/%s_clustered.json" % (dd, name)))
on = d["onsets"]
groups = []
for o in on:
    if groups and o["t_attack_s"] - groups[-1][-1]["t_attack_s"] <= 0.25:
        groups[-1].append(o)
    else:
        groups.append([o])
os.makedirs(out, exist_ok=True)
meta = []
for gi, g in enumerate(groups):
    t0, t1 = g[0]["t_attack_s"], g[-1]["t_attack_s"]
    cl = {}
    for o in g:
        cl[o["cluster"]] = cl.get(o["cluster"], 0) + 1
    cls = " ".join("c%dx%d" % (k, cl[k]) for k in sorted(cl))
    times = [max(0.0, t0 - 0.10), t0 + 0.05, t1 + 0.25]
    lab = ["G%d %.2f-%.2f %s" % (gi, t0, t1, cls), "+0.05", "last+0.25"]
    cmd = ["ffmpeg", "-v", "error", "-y"]
    for t in times:
        cmd += ["-ss", "%.3f" % t, "-i", vid]
    fc = ""
    for i in range(3):
        txt = lab[i].replace(":", "\\:")
        fc += "[%d:v]trim=end_frame=1,scale=320:180,drawtext=fontfile=%s:text='%s':x=3:y=3:fontsize=15:fontcolor=yellow:box=1:boxcolor=black@0.7[v%d];" % (i, FONT, txt, i)
    fc += "[v0][v1][v2]hstack=inputs=3"
    cmd += ["-filter_complex", fc, "-frames:v", "1", "%s/strip_%03d.png" % (out, gi)]
    subprocess.run(cmd, check=True)
    meta.append({"group": gi, "t0": t0, "t1": t1, "n": len(g), "clusters": cl,
                 "onset_idx": [on.index(o) for o in g]})
json.dump(meta, open("%s/%s_groups.json" % (dd, name), "w"), indent=1)
n = len(groups)
for s in range(0, n, 12):
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-framerate", "1", "-start_number", str(s), "-i",
                    "%s/strip_%%03d.png" % out, "-frames:v", "12", "-vf", "tile=2x6:padding=4", "-frames:v", "1",
                    "%s/sheet_%02d.png" % (out, s // 12)], check=True)
print(name, "groups", n)
