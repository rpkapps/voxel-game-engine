#!/usr/bin/env python3
"""Fill the ADR 0004 §9 provenance fields of the M1 stage C records (Run stage, when filing).

Usage: tools/m1/stage-c-fill.py FIXTURE_DIR LOG EXIT_STATUS NOTE

FIXTURE_DIR is one `<world>/` directory written by `m1_stage_c`; LOG is the driver's log (the
harness's stderr lines start with `m1_stage_c: <world>:`); EXIT_STATUS is the process's exit
status as an integer, or `null` when it was not observed; NOTE replaces `provenance_note`.
In every record except `summary.json` it replaces exactly the four lines the harness writes
(`exit_status`, `stderr_tail` and `artifact_exists` as null, and its provenance note), keeps
the rest of the file byte for byte, and checks that the result parses. Standard library only.
"""

import json
import os
import sys

if len(sys.argv) != 5:
    sys.stderr.write(__doc__)
    sys.exit(2)
d, log, exit_status, note = sys.argv[1:5]
if exit_status != "null":
    exit_status = str(int(exit_status))
fx = os.path.basename(os.path.normpath(d))
prefix = f"m1_stage_c: {fx}:"
tail = "\n".join(l.rstrip("\n") for l in open(log, encoding="utf-8") if l.startswith(prefix))
OLD_NOTE = ('  "provenance_note": "exit_status, stderr_tail and artifact_exists (ADR 0004 §9) are filled '
            'by the Run stage when it files the record; the harness writes the record before its process exits"')
for n in sorted(os.listdir(d)):
    if not n.endswith(".json") or n == "summary.json":
        continue
    p = os.path.join(d, n)
    s = open(p, encoding="utf-8").read()
    reps = [
        ('  "exit_status": null,', f'  "exit_status": {exit_status},'),
        ('  "stderr_tail": null,', f'  "stderr_tail": {json.dumps(tail, ensure_ascii=False)},'),
        ('  "artifact_exists": null,', '  "artifact_exists": true,'),
        (OLD_NOTE, f'  "provenance_note": {json.dumps(note, ensure_ascii=False)}'),
    ]
    for a, b in reps:
        assert s.count(a) == 1, (p, a)
        s = s.replace(a, b)
    json.loads(s)
    open(p, "w", encoding="utf-8").write(s)
    print("filled", p)
