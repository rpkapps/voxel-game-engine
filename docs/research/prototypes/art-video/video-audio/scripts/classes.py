"""Per visual-event class statistics of onsets (visual labels are the analyst's reading of the frame strips).
Usage: python3 -I classes.py <name> <datadir> <sfx clusters comma-separated>"""
import json
import sys

import numpy as np

LABELS = {
    "featured": [
        (0.0, 1.45, "wall: stroke drawn, wall extends"),
        (1.9, 2.6, "UI: toolbar sub-menu opens"),
        (2.8, 4.2, "fence: drawn along stroke, posts appear"),
        (4.6, 5.1, "UI: toolbar"),
        (5.6, 6.6, "arch: opening carved into wall"),
        (7.2, 8.5, "wall: height dragged"),
        (10.9, 11.2, "UI: toolbar"),
        (11.7, 13.1, "building: ghost outline appears, dragged"),
        (13.3, 14.7, "building: placed (outline -> solid), resized, roof forms"),
        (14.9, 15.8, "roof: dormers form while dragging"),
        (15.9, 18.3, "house close-up, small changes not identified"),
        (18.7, 19.8, "window: placed on facade"),
        (19.9, 21.4, "chimney: drawn upward"),
        (22.05, 23.1, "after cut 22.08 s: wide shot, no visible action"),
        (23.3, 24.5, "wide shot, no visible action"),
        (24.6, 27.95, "UI: colour wheel (and idle)"),
        (28.6, 30.3, "UI: colour wheel"),
        (30.5, 32.5, "UI: toolbar expands, item selected"),
        (32.9, 37.4, "water: pond brush"),
        (38.8, 39.0, "tree: grows"),
        (39.3, 40.1, "after tree grows, cursor idle"),
        (41.3, 41.4, "tree: grows"),
        (41.8, 43.0, "after cut 41.62 s: night garden, cursor"),
        (43.6, 45.8, "flowers: placed one at a time"),
        (46.0, 46.7, "lantern: placed on arch"),
        (46.9, 48.5, "lantern glow, cursor idle"),
        (49.3, 52.2, "lantern: placed on wall, one at a time"),
        (52.6, 68.4, "no player action (snow castle, logo, title)"),
    ],
    "gamescom": [
        (0.0, 4.6, "removal: eraser brush deletes ruin walls"),
        (5.0, 5.5, "wall: new stroke starts"),
        (6.0, 9.0, "wall: curved wall drawn, grows with crenellations"),
        (9.1, 10.0, "wall: opening appears where path meets wall"),
        (12.6, 14.3, "arch: arcade openings carved into house wall"),
        (15.6, 17.0, "window: placed on facade"),
        (18.2, 18.5, "window: moved/placed"),
        (19.7, 20.0, "sheep: heart icon over sheep"),
        (21.8, 22.1, "forest shot, no action"),
        (23.3, 25.1, "building: roof and height change"),
        (26.6, 30.0, "terrain: rocks raised and moved"),
        (30.8, 33.7, "UI: colour wheel"),
        (34.4, 39.3, "building: outline placed, raised, moved, lowered"),
        (40.0, 55.0, "time-lapse: buildings appear one after another; dusk"),
        (55.8, 62.1, "night: window lights come on"),
        (62.2, 70.0, "logo and title, no player action"),
    ],
}

name, dd, sfxc = sys.argv[1], sys.argv[2], [int(c) for c in sys.argv[3].split(",")]
d = json.load(open("%s/%s_clustered.json" % (dd, name)))
on = d["onsets"]
for o in on:
    o["visual"] = "unlabelled"
    for a, b, lab in LABELS[name]:
        if a <= o["t_attack_s"] < b:
            o["visual"] = lab
    o["sfx_candidate"] = o["cluster"] in sfxc
json.dump(d, open("%s/%s_clustered.json" % (dd, name), "w"), indent=1)


def med(v):
    v = [x for x in v if x is not None]
    return (np.median(v), np.percentile(v, 25), np.percentile(v, 75), len(v)) if v else (None, None, None, 0)


out = []
ivs = {}
for a, b, lab in LABELS[name]:
    ivs.setdefault(lab, []).append((a, b))
ivs["unlabelled"] = []
for lab, iv in ivs.items():
    sel = [o for o in on if o["visual"] == lab]
    sfx = [o for o in sel if o["sfx_candidate"]]
    mus = [o for o in sel if not o["sfx_candidate"]]
    row = {"class": lab, "t": iv, "onsets": len(sel), "sfx_candidates": len(sfx), "music_cluster": len(mus)}
    if sfx:
        ioi = []
        for a, b in iv:
            ts = np.array([o["t_attack_s"] for o in sfx if a <= o["t_attack_s"] < b])
            ioi += list(np.diff(ts))
        ioi = np.array(ioi)
        dur = sum(b - a for a, b in iv)
        row["sfx_rate_per_s"] = float(len(sfx) / dur) if iv else None
        row["ioi_median_s"] = float(np.median(ioi)) if len(ioi) else None
        row["ioi_cv"] = float(ioi.std() / ioi.mean()) if len(ioi) > 2 else None
        for k, f in [("centroid_hz", lambda o: o["centroid_hz"]), ("bandwidth_hz", lambda o: o["bandwidth_hz"]),
                     ("f05_hz", lambda o: o["band90_hz"][0]), ("f95_hz", lambda o: o["band90_hz"][1]),
                     ("peak_hz", lambda o: o["peak_hz"]), ("flatness", lambda o: o["flatness"]),
                     ("dur20_s", lambda o: None if o["dur_capped_by_next_onset"] else o["dur_minus20db_s"]),
                     ("edt_s", lambda o: (o["decay"] or {}).get("edt_s")),
                     ("t60_from_t20_s", lambda o: (o["decay"] or {}).get("t20_based_t60_s")),
                     ("level_dbfs", lambda o: o["level_dbfs_60ms"]), ("phr_in_band_db", lambda o: o["phr_db_in_band"]),
                     ("bark_max_db", lambda o: o.get("bark_ratio_max_db")),
                     ("side_to_mid_db", lambda o: o["side_to_mid_db_100ms"]), ("lr_bal_db", lambda o: o["lr_balance_db"])]:
            row[k] = med([f(o) for o in sfx])
    out.append(row)

json.dump(out, open("%s/%s_classes.json" % (dd, name), "w"), indent=1)
fmt = lambda m, p=0: "-" if m[0] is None else ("%.*f [%.*f-%.*f] n%d" % (p, m[0], p, m[1], p, m[2], m[3]))  # noqa: E731
for r in out:
    print("%-58s onsets %3d sfx %3d music %3d" % (r["class"][:58], r["onsets"], r["sfx_candidates"], r["music_cluster"]))
    if r["sfx_candidates"]:
        print("    rate %s/s  IOI med %s s  CV %s" % (
            "-" if r.get("sfx_rate_per_s") is None else "%.1f" % r["sfx_rate_per_s"],
            "-" if r.get("ioi_median_s") is None else "%.3f" % r["ioi_median_s"],
            "-" if r.get("ioi_cv") is None else "%.2f" % r["ioi_cv"]))
        print("    centroid %s | bw %s | 90%% band %s .. %s | peak %s | flat %s" % (
            fmt(r["centroid_hz"]), fmt(r["bandwidth_hz"]), fmt(r["f05_hz"]), fmt(r["f95_hz"]), fmt(r["peak_hz"]), fmt(r["flatness"], 2)))
        print("    dur20 %s | EDT %s | T60(T20) %s | level %s | PHR %s | bark max %s | S/M %s | bal %s" % (
            fmt(r["dur20_s"], 3), fmt(r["edt_s"], 2), fmt(r["t60_from_t20_s"], 2), fmt(r["level_dbfs"], 1),
            fmt(r["phr_in_band_db"], 1), fmt(r["bark_max_db"], 1), fmt(r["side_to_mid_db"], 1), fmt(r["lr_bal_db"], 1)))
