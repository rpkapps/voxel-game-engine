#!/usr/bin/env python3
"""Planted faults in the ADR 0027 budget harness (B-0010 review, AGENTS.md rules 3 and 8).

Each mutant replaces one exact snippet of `crates/vx-raycast/examples/m1_stage_c/budget*.rs`
with a wrong classification or accounting, runs the budget tests in release
(`cargo test -p vx-raycast --example m1_stage_c --release budget`), restores the file and prints
which tests failed. A mutant that no test catches is a gap in the tests. The snippet must occur
exactly once (the script stops otherwise, so a refactor cannot turn a mutant into a no-op).

Usage, from the repository root:

    CARGO_BUILD_JOBS=2 python3 tools/m1/budget-mutants.py [M1 M2 ...] [--logs DIR]
    python3 tools/m1/budget-mutants.py --render SAVED_OUTPUT

Prints one JSON object per mutant, then a blank line and a Markdown table of the failing tests
per module (B-0010's table); `--render` prints that table again from saved output. The original
source file is kept as `<file>.orig` and renamed back in a `finally` block; if the process is
killed, `git checkout -- crates/vx-raycast/examples/m1_stage_c` restores it.
"""

import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
SRC = os.path.join(ROOT, "crates/vx-raycast/examples/m1_stage_c")

MUTANTS = [
    ("M1", "N1b reads the opposite face neighbour chunk across a chunk border", "budget.rs",
     "match nfull[k] {", "match nfull[k ^ 1] {"),
    ("M2", "R^B keeps 8 B per deferred brick in the brick_ref table", "budget.rs",
     "pad16(8 * (p - ndef[k]))", "pad16(8 * p)"),
    ("M3", "N1a admits a brick with one surface voxel", "budget.rs",
     "        if sa == 0 {\n", "        if sa <= 1 {\n"),
    ("M4", "exposed-only compaction not applied", "budget.rs",
     "            pad16(ex),\n", "            pad16(len),\n"),
    ("M5", "P3's neighbour invariant ignores the y neighbours", "budget_storm.rs",
     "                    for d in DIRS {\n                        let nb = BrickKey::lod0(",
     "                    for d in DIRS.iter().filter(|d| d[1] == 0) {\n"
     "                        let nb = BrickKey::lod0("),
    ("M6", "admission bound skips the lowest brick layer when lo.y = 7 mod 8", "budget_storm.rs",
     "for by in bb.lo.y >> 3..=bb.hi.y >> 3 {", "for by in (bb.lo.y + 1) >> 3..=bb.hi.y >> 3 {"),
    ("M7", "dedup groups by hash only", "budget_dedup.rs",
     "while g1 < v.len() && v[g1].h == v[g0].h && bytes(&v[g1]) == b0 {",
     "while g1 < v.len() && v[g1].h == v[g0].h {"),
    ("M8", "ids counted for touched bricks that became empty", "budget_storm.rs",
     "if p == 0 && (!touched || stored(&*world, k.chunk(), bi).is_some()) {", "if p == 0 {"),
    ("M9", "marker B charges its 64 B mask to Nodes without a deferred brick", "budget.rs",
     "144 + if ndef[k] > 0 { 64 } else { 0 } +", "144 + 64 +"),
]


def table(results):
    rows = [
        "| mutant | planted fault | file | `budget_ref` tests failing (of 10) "
        "| `budget_review` tests failing (of 2) |",
        "|---|---|---|---|---|",
    ]
    for j in results:
        n = {m: sum(t.startswith(m + "::") for t in j["failed_tests"])
             for m in ("budget_ref", "budget_review")}
        if sum(n.values()) != len(j["failed_tests"]):
            sys.exit(f"{j['mutant']}: a failing test outside budget_ref and budget_review")
        cell = lambda m: str(n[m]) if j["compiled"] else "does not compile"
        rows.append(f"| {j['mutant']} | {j['what']} | `{j['file']}` | {cell('budget_ref')} "
                    f"| {cell('budget_review')} |")
    return "\n".join(rows)


def main():
    args = sys.argv[1:]
    if args[:1] == ["--render"]:
        with open(args[1], encoding="utf-8") as f:
            print(table([json.loads(l) for l in f if l.startswith("{")]))
        return
    logs = None
    if "--logs" in args:
        i = args.index("--logs")
        logs = args[i + 1]
        del args[i:i + 2]
        os.makedirs(logs, exist_ok=True)
    selected = set(args) or {m[0] for m in MUTANTS}
    caught_all = True
    results = []
    for mid, what, name, old, new in MUTANTS:
        if mid not in selected:
            continue
        path = os.path.join(SRC, name)
        with open(path, encoding="utf-8") as f:
            src = f.read()
        if src.count(old) != 1:
            sys.exit(f"{mid}: the snippet occurs {src.count(old)} times in {name}, expected 1")
        # The original stays on disk under another name and comes back by a rename (no free
        # space needed); the fresh mtime makes cargo rebuild from it.
        orig = path + ".orig"
        os.replace(path, orig)
        try:
            with open(path, "w", encoding="utf-8") as f:
                f.write(src.replace(old, new))
            r = subprocess.run(
                ["cargo", "test", "-p", "vx-raycast", "--example", "m1_stage_c", "--release",
                 "budget", "--", "--test-threads=2"],
                cwd=ROOT, capture_output=True, text=True)
        finally:
            os.replace(orig, path)
            os.utime(path)
        out = r.stdout + r.stderr
        if logs:
            with open(os.path.join(logs, f"{mid}.log"), "w", encoding="utf-8") as f:
                f.write(out)
        failed = sorted(set(re.findall(r"^test (\S+) \.\.\. FAILED", out, re.M)))
        compiled = "error[" not in out and re.search(r"^test result:", out, re.M) is not None
        caught = compiled and bool(failed)
        caught_all &= caught
        results.append({"mutant": mid, "what": what, "file": name, "compiled": compiled,
                        "caught": caught, "failed_tests": failed})
        print(json.dumps(results[-1]), flush=True)
    print()
    print(table(results))
    sys.exit(0 if caught_all else 1)


if __name__ == "__main__":
    main()
