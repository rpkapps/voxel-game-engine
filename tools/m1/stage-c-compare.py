#!/usr/bin/env python3
"""Compares two runs of the M1 stage C harness leaf by leaf.

Usage: tools/m1/stage-c-compare.py RUN_A_DIR RUN_B_DIR FIXTURE

For every record `FIXTURE/*.json` of RUN_A_DIR except `summary.json`, compares the fields
`world`, `params`, `counters`, `verdicts` and `reduced_parameters` with the same record of
RUN_B_DIR and prints, per record, the number of leaves compared and every leaf that differs
(missing keys and list lengths count as differences). Provenance and environment fields
(`git`, dates, `env`, `timing`, `machine`, `command`, ADR 0004 §9 fields) are not compared.
Standard library only.
"""

import json
import os
import sys

FIELDS = ["world", "params", "counters", "verdicts", "reduced_parameters"]


def walk(x, y, path, out, n):
    if isinstance(x, dict) and isinstance(y, dict):
        for k in sorted(set(x) | set(y)):
            if k not in x or k not in y:
                out.append(f"{path}/{k} (only in {'B' if k in y else 'A'})")
            else:
                walk(x[k], y[k], f"{path}/{k}", out, n)
    elif isinstance(x, list) and isinstance(y, list):
        if len(x) != len(y):
            out.append(f"{path} (length {len(x)} vs {len(y)})")
        for k, (p, q) in enumerate(zip(x, y)):
            walk(p, q, f"{path}[{k}]", out, n)
    else:
        n[0] += 1
        if x != y:
            out.append(f"{path}: {x!r} -> {y!r}")


def main():
    if len(sys.argv) != 4:
        sys.stderr.write(__doc__)
        sys.exit(2)
    a_root, b_root, fx = sys.argv[1:4]
    total, differing = 0, 0
    for name in sorted(os.listdir(os.path.join(a_root, fx))):
        if not name.endswith(".json") or name == "summary.json":
            continue
        with open(os.path.join(a_root, fx, name), encoding="utf-8") as f:
            a = json.load(f)
        with open(os.path.join(b_root, fx, name), encoding="utf-8") as f:
            b = json.load(f)
        out, n = [], [0]
        for key in FIELDS:
            if key in a or key in b:
                walk(a.get(key), b.get(key), key, out, n)
        total += n[0]
        differing += len(out)
        print(f"{fx}/{name}: {n[0]} leaves compared, {len(out)} differ")
        for o in out:
            print("    " + o)
    print(f"{fx}: {total} leaves compared, {differing} differ")


if __name__ == "__main__":
    main()
