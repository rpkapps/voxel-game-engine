#!/usr/bin/env python3
"""Classify every \bM[0-9]\b token in the given files as milestone / goal id (G-Mn) /
critique finding id (c-xxx Mn). Prints JSON: per file, per class, per number; and
optionally lists the critique/goal hits for spot checks. Usage: count_m.py [--list] FILES..."""
import json, re, sys
args = sys.argv[1:]
lst = False
if args and args[0] == "--list":
    lst = True; args = args[1:]
TOK = re.compile(r"\bM([0-9])\b")
# critique citation run: c-xxx followed by ids/sections separated by , / and spaces, ending at the token
CRIT = re.compile(r"c-(?:gpu|skep|eng|dest|aud)(?:\s+(?:§[0-9.]+|[A-Z][0-9]+(?:'s)?)(?:\s*(?:,|/|and)\s*)?)*\s*$")
out = {}
listing = []
for f in args:
    try:
        text = open(f, encoding="utf-8").read()
    except (UnicodeDecodeError, IsADirectoryError):
        continue
    per = {"milestone": {}, "goal": {}, "critique": {}}
    for m in TOK.finditer(text):
        n = "M" + m.group(1)
        s = m.start()
        pre = text[max(0, s - 40):s]
        if pre.endswith("G-"):
            cls = "goal"
        elif CRIT.search(pre):
            cls = "critique"
        else:
            cls = "milestone"
        per[cls][n] = per[cls].get(n, 0) + 1
        if cls != "milestone" or lst:
            line = text.count("\n", 0, s) + 1
            listing.append((f, line, cls, n, text[max(0, s - 30):m.end() + 15].replace("\n", " ")))
    out[f] = per
tot = {"milestone": {}, "goal": {}, "critique": {}}
for f, per in out.items():
    for c, d in per.items():
        for n, k in d.items():
            tot[c][n] = tot[c].get(n, 0) + k
print(json.dumps({"files": {f: {c: dict(sorted(d.items())) for c, d in p.items() if d} for f, p in out.items() if any(p.values())},
                  "total": {c: dict(sorted(d.items())) for c, d in tot.items()}}, indent=1))
if lst:
    for r in listing:
        print("\t".join(str(x) for x in r))
