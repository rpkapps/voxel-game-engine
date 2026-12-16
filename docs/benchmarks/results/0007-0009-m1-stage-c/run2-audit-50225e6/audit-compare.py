#!/usr/bin/env python3
"""Auditor's independent full-record comparison of two M1 stage C result directories.

Usage: python3 audit-compare.py DIR_A DIR_B FIXTURE

Compares every JSON record in DIR_A/FIXTURE with the record of the same name in DIR_B/FIXTURE,
key by key in both directions (a key missing on either side, a type change or a list length
change is a difference), over every top-level key except the ones below: dates, the command line,
the environment (load, steal ticks), timing (labelled "not measured" by the harness) and the
ADR 0004 §9 provenance fields filled at filing. `git`, `machine`, `toolchain` and `summary.json`
are compared. Prints the number of leaves compared and every leaf that differs. Written
independently of tools/m1/stage-c-compare.py (which compares `world`, `params`, `counters`,
`verdicts` and `reduced_parameters` only). Standard library only.
"""
import json
import os
import sys

A, B, fx = sys.argv[1:4]
SKIP_TOP = {"date_start", "date_end", "env", "timing", "command", "exit_status", "stderr_tail",
            "artifact_exists", "provenance_note"}


def walk(x, y, p, out, n):
    if type(x) != type(y):
        out.append(f"{p}: type {type(x).__name__} vs {type(y).__name__}")
        return
    if isinstance(x, dict):
        for k in sorted(set(x) | set(y)):
            if k not in x or k not in y:
                out.append(f"{p}/{k} missing on one side")
            else:
                walk(x[k], y[k], f"{p}/{k}", out, n)
    elif isinstance(x, list):
        if len(x) != len(y):
            out.append(f"{p}: len {len(x)} vs {len(y)}")
        for i, (a, b) in enumerate(zip(x, y)):
            walk(a, b, f"{p}[{i}]", out, n)
    else:
        n[0] += 1
        if x != y:
            out.append(f"{p}: {x!r} vs {y!r}")


fa = sorted(f for f in os.listdir(os.path.join(A, fx)) if f.endswith(".json"))
fb = sorted(f for f in os.listdir(os.path.join(B, fx)) if f.endswith(".json"))
print(fx, "files equal:", fa == fb, len(fa))
tot = 0
diffs = []
for f in fa:
    a = json.load(open(os.path.join(A, fx, f)))
    b = json.load(open(os.path.join(B, fx, f)))
    a = {k: v for k, v in a.items() if k not in SKIP_TOP}
    b = {k: v for k, v in b.items() if k not in SKIP_TOP}
    out, n = [], [0]
    walk(a, b, f, out, n)
    tot += n[0]
    diffs += out
print(fx, "leaves compared (all keys but", sorted(SKIP_TOP), "):", tot, "differ:", len(diffs))
for d in diffs:
    print("   ", d)
