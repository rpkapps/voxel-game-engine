#!/usr/bin/env python3
"""B-0012: compare this record's B-EPOCH-1 documents with stage B's, field by field.

Usage: python3 -I compare.py [results dir]  (default: this script's directory)

For each world, every field of the example's JSON document is compared with the stage-B
document in stage-b-cf79b4f/, except the fields that describe the run rather than its result
(date, git, machine, toolchain, loads, command, wall times). Then the instruction counts of the
three icount files are printed side by side. Standard library only.
"""

import json
import os
import sys

SKIP = {"date_utc", "git", "machine", "toolchain", "load_start", "load_end", "wall_status",
        "command", "wall"}
WORLDS = ["synthetic", "w-tg", "w-rub-m1", "w-city", "synthetic-24x4x24-large2t"]


def diff(a, b, path, out):
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(set(a) | set(b)):
            if k in SKIP:
                continue
            if k not in a or k not in b:
                out.append((path + "." + k, "present in old" if k in a else "absent in old",
                            "present in new" if k in b else "absent in new"))
                continue
            diff(a[k], b[k], path + "." + k, out)
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            out.append((path, "length", len(a), len(b)))
            return
        for i, (x, y) in enumerate(zip(a, b)):
            diff(x, y, "%s[%d]" % (path, i), out)
    elif a != b:
        out.append((path, a, b))


def leaves(o):
    if isinstance(o, dict):
        return sum(leaves(v) for k, v in o.items() if k not in SKIP)
    if isinstance(o, list):
        return sum(leaves(v) for v in o)
    return 1


def icounts(path):
    out = {}
    with open(path) as f:
        for line in f:
            d = json.loads(line)
            key = d["id"].split("/", 1)[1] + ("" if d["arm"] is None else " [%s]" % d["arm"])
            out[key] = (d["per_iter"]["Ir"], d["per_iter_check"]["Ir"], d["harness"]["iters"],
                        d["params"], d["git"])
    return out


def main():
    base = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
    total = 0
    for w in WORLDS:
        with open(os.path.join(base, "stage-b-cf79b4f", w + ".json")) as f:
            old = json.load(f)
        with open(os.path.join(base, w + ".json")) as f:
            new = json.load(f)
        out = []
        diff(old, new, "", out)
        total += len(out)
        print("%s: %d fields compared, %d differ; old git %s, new git %s; new failures %s"
              % (w, leaves(new), len(out), old["git"], new["git"], new["failures"]))
        for d in out[:20]:
            print("   ", d)
    print("documents: %d differences in total" % total)
    print()
    runs = [("3b6f844 record", "icount.jsonl"), ("3b6f844 re-run", "icount-rerun.jsonl"),
            ("321686a", "icount-321686a.jsonl")]
    data = [(name, icounts(os.path.join(base, fn))) for name, fn in runs]
    print("benchmark | " + " | ".join("%s Ir/iter (check, N)" % n for n, _ in data))
    for key in data[0][1]:
        cells = []
        for _, d in data:
            ir, chk, n, _, _ = d[key]
            cells.append("%.4f (%.4f, %d)" % (ir, chk, n))
        same_params = all(d[key][3] == data[0][1][key][3] for _, d in data)
        print("%s | %s | params equal: %s" % (key, " | ".join(cells), same_params))
    rec, rerun = data[0][1], data[1][1]
    same = all(rec[k][:2] == rerun[k][:2] for k in rec)
    print("record and re-run equal (per_iter and check, every benchmark): %s" % same)


if __name__ == "__main__":
    main()
