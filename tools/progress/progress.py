#!/usr/bin/env python3
"""Progress board: collects facts from git (and optionally workflow journals) into JSON, then
renders a static HTML page that `shot.js` turns into a PNG.

Every number on the board is read from git objects or journal files at run time; nothing is
typed in except the milestone states in milestones.json (hand-maintained, see README.md).

Usage:
  python3 -I tools/progress/progress.py --repo . --out-dir OUT \
      [--journal NAME=PATH ...]

Writes OUT/progress.json and OUT/progress.html.
"""

import argparse
import datetime as dt
import html
import json
import os
import re
import subprocess
import sys

TEST_RE = re.compile(r"^\s*#\[test\]", re.M)


def git(repo, *args):
    return subprocess.run(["git", "-C", repo, *args], check=True, capture_output=True, text=True).stdout


def crate_stats(repo, commit, crate):
    """Lines and #[test] attributes over every .rs file of crates/<crate> at <commit>."""
    files = [f for f in git(repo, "ls-tree", "-r", "--name-only", commit, "--", f"crates/{crate}").split("\n")
             if f.endswith(".rs")]
    lines = tests = 0
    for f in files:
        text = git(repo, "show", f"{commit}:{f}")
        lines += text.count("\n") + (0 if text.endswith("\n") or not text else 1)
        tests += len(TEST_RE.findall(text))
    return {"rs_files": len(files), "rs_lines": lines, "test_attrs": tests}


def read_journal(path):
    """One entry per agent label, from the journal's events in order.

    A label is normally started once per run. When a run is resumed, the workflow restarts agents
    that had not finished (and every later call), so a label started again marks a resume. An
    agent whose latest attempt started before a resume point and never reported is dead
    ("interrupted"); the resumed run starts it again. Limitation: a resume is only detected once
    some label is restarted, so an agent that died in the gap shows as running until then.
    """
    events = []
    with open(path, encoding="utf-8") as fh:
        for line in fh:
            try:
                e = json.loads(line)
            except json.JSONDecodeError:
                continue
            if e.get("type") in ("started", "result"):
                events.append(e)
    # Attempts per label, in journal order.
    attempts, label_of, resumes = {}, {}, []
    for i, e in enumerate(events):
        if e["type"] == "started":
            label = e.get("label", "?")
            label_of[e["key"]] = label
            prev = attempts.get(label)
            # A restart marks a resume: the first restart of the journal, or a restart of a label
            # whose previous attempt itself started after the latest resume point.
            if prev and (not resumes or prev[-1]["at"] >= resumes[-1]):
                resumes.append(i)
            attempts.setdefault(label, []).append({"at": i, "key": e["key"], "result": None, "done": False})
        else:
            r = e.get("result")
            if isinstance(r, str):
                try:
                    r = json.loads(r)
                except json.JSONDecodeError:
                    r = {"text": r}
            for att in reversed(attempts.get(label_of.get(e["key"]), [])):
                if att["key"] == e["key"] and not att["done"]:
                    att["result"], att["done"] = r, True
                    break
    agents = []
    for label, tries in attempts.items():
        latest = tries[-1]
        finished = [a for a in tries if a["done"]]
        if latest["done"]:
            status = "done"
        elif any(r > latest["at"] for r in resumes):
            status = "interrupted"
        else:
            status = "running"
        agents.append({
            "label": label,
            "status": status,
            "done": bool(finished),
            # The newest finished attempt's result (a re-run that is still going keeps the old one).
            "result": finished[-1]["result"] if finished else None,
        })
    return agents


STATUS_ROW = re.compile(r"\|\s*(vx-[a-z0-9-]+)\s*\|\s*(done|partial|skeleton|missing)\s*\|(.*)")
CITES_REVIEW = re.compile(r"\b[Rr]eview")


def parse_status_rows(status_md):
    """Crate rows of docs/STATUS.md as {crate: {"status": ..., "reviewed": bool}}.

    A "done" row is implemented, independently reviewed and merged by definition. Any other row
    counts as reviewed only when its notes cite a review ("Reviewed (impl ..., review ...)").
    """
    rows = {}
    for line in status_md.split("\n"):
        m = STATUS_ROW.match(line)
        if m:
            status = m.group(2)
            rows[m.group(1)] = {"status": status,
                                "reviewed": status == "done" or bool(CITES_REVIEW.search(m.group(3)))}
    return rows


def reviewed_crates(crates):
    """Crates an independent reviewer has finished: merged, reviewed, or partial with a cited review."""
    return [c for c in crates
            if c["state"] in ("reviewed", "merged") or (c["state"] == "partial" and c.get("reviewed"))]


def collect(args):
    repo = os.path.abspath(args.repo)
    head = git(repo, "rev-parse", "--short", "HEAD").strip()
    branch = git(repo, "rev-parse", "--abbrev-ref", "HEAD").strip()
    commits = int(git(repo, "rev-list", "--count", "HEAD").strip())
    with open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "milestones.json"), encoding="utf-8") as fh:
        ms = json.load(fh)

    # Crate names the repository knows: crates on the branch, rows of docs/STATUS.md and of
    # ARCHITECTURE.md's crate table (planned crates). Agent labels such as impl:goldens name
    # tasks, not crates, so a running implementer is shown as a crate only if its name is known.
    known_crates = set(os.path.basename(d) for d in
                       git(repo, "ls-tree", "--name-only", "HEAD", "crates/").split("\n") if d)
    for doc in ("docs/STATUS.md", "docs/ARCHITECTURE.md"):
        try:
            text = git(repo, "show", f"HEAD:{doc}")
        except subprocess.CalledProcessError:
            text = ""
        known_crates.update(re.findall(r"^\|[^|\n]*?\|?\s*(vx-[a-z0-9-]+)\s*\|", text, re.M))

    workflows = []
    crate_state = {}  # crate -> dict(state, commit, branch)
    for spec in args.journal:
        name, _, path = spec.partition("=")
        agents = read_journal(path)
        workflows.append({
            "name": name,
            "started": len(agents),
            "finished": sum(a["status"] == "done" for a in agents),
            "running": [a["label"] + (" (re-run)" if a["done"] else "") for a in agents
                        if a["status"] == "running"],
            "interrupted": [a["label"] for a in agents if a["status"] == "interrupted"],
        })
        # Crate states from implement/review agents (labels impl:<key>, review:<key>).
        by_key = {}
        for a in agents:
            kind, _, key = a["label"].partition(":")
            if kind in ("impl", "review"):
                by_key.setdefault(key, {})[kind] = a
        for key, d in by_key.items():
            impl, rev = d.get("impl"), d.get("review")
            res = (rev or {}).get("result") if rev and rev["done"] else (impl or {}).get("result")
            if impl and not impl["done"]:
                # Implementation still running: its crate list is not known until it reports, so
                # assume the conventional crate name vx-<key> when such a crate is known.
                if f"vx-{key}" in known_crates:
                    crate_state.setdefault(f"vx-{key}", {"state": "implementing", "commit": None})
                continue
            if not impl or not isinstance(impl.get("result"), dict):
                continue
            crates = impl["result"].get("crates", [])
            if rev and rev["done"] and isinstance(res, dict):
                state, commit = "reviewed", res.get("commit")
            elif rev and rev["status"] == "running":
                state, commit = "review_running", impl["result"].get("commit")
            else:
                state, commit = "review_queued", impl["result"].get("commit")
            for c in crates:
                crate_state[c] = {"state": state, "commit": commit}

    # docs/STATUS.md at HEAD is the record of merged work: a crate whose row says "done" is
    # implemented, independently reviewed and merged, whatever the journals say.
    try:
        status_md = git(repo, "show", "HEAD:docs/STATUS.md")
    except subprocess.CalledProcessError:
        status_md = ""
    status_rows = parse_status_rows(status_md)
    crates = []
    on_main = sorted(d for d in git(repo, "ls-tree", "--name-only", "HEAD", "crates/").split("\n") if d)
    names = sorted(set([os.path.basename(d) for d in on_main]) | set(crate_state))
    for c in names:
        row = status_rows.get(c)
        if row and row["status"] in ("done", "partial"):
            st = {"state": "merged" if row["status"] == "done" else "partial", "commit": head,
                  "reviewed": row["reviewed"]}
        else:
            st = dict(crate_state.get(c, {"state": "on_main", "commit": head}))
        if st["commit"] is None:  # implementing: count what is on the main branch so far
            st["counted_at"] = head
        try:
            stats = crate_stats(repo, st["commit"] or head, c)
        except subprocess.CalledProcessError:
            stats = {"rs_files": 0, "rs_lines": 0, "test_attrs": 0}
        crates.append({"crate": c, **st, **stats})

    adrs = sorted(f for f in git(repo, "ls-tree", "--name-only", "HEAD", "docs/adr/").split("\n")
                  if re.match(r"docs/adr/\d{4}-", f))
    return {
        "generated_utc": dt.datetime.now(dt.timezone.utc).strftime("%Y-%m-%d %H:%M UTC"),
        "repo": {"branch": branch, "head": head, "commits": commits},
        "milestones": ms["milestones"],
        "docs": ms["docs"],
        "adr_files": len(adrs),
        "crates": crates,
        "workflows": workflows,
        "definitions": {
            "rs_lines": "all lines in the crate's .rs files at the listed commit (code, tests, comments)",
            "test_attrs": "count of #[test] attributes at that commit (includes #[ignore]d long tests)",
            "states": "merged = docs/STATUS.md says done (implemented, independently reviewed, merged); "
                      "partial = STATUS.md says partial (merged, parts missing; counted as independently "
                      "reviewed when its row cites a review); reviewed = independent reviewer finished, not yet "
                      "merged; "
                      "review_running / review_queued = implementation committed on its branch, review not "
                      "finished; on_main = as on the main branch (skeleton)",
        },
    }


STATE_LABEL = {
    "done": ("✓", "Done", "good"), "in_progress": ("◐", "In progress", "accent"),
    "next": ("→", "Next", "neutral"), "not_started": ("○", "Not started", "muted"),
    "blocked": ("■", "Needs hardware", "warn"),
    "merged": ("✓", "Reviewed, merged", "good"), "partial": ("◐", "Partial (merged)", "accent"),
    "reviewed": ("✓", "Reviewed", "good"), "review_running": ("◐", "Review running", "accent"),
    "review_queued": ("…", "Review queued", "neutral"), "on_main": ("○", "Skeleton", "muted"),
    "implementing": ("◐", "Being implemented", "accent"),
}


def chip(state):
    icon, label, cls = STATE_LABEL[state]
    return f'<span class="chip {cls}"><span class="ic">{icon}</span>{html.escape(label)}</span>'


def compact(n):
    return f"{n / 1000:.1f}K" if n >= 10000 else f"{n:,}"


def render(d):
    e = html.escape
    impl = [c for c in d["crates"] if c["state"] not in ("on_main", "implementing")]
    reviewed = reviewed_crates(d["crates"])
    total_lines = sum(c["rs_lines"] for c in d["crates"])
    total_tests = sum(c["test_attrs"] for c in d["crates"])
    cur = next((m for m in d["milestones"] if m["state"] == "in_progress"), None)
    max_lines = max([c["rs_lines"] for c in d["crates"]] + [1])

    tiles = [
        ("Current milestone", e(cur["id"]) if cur else "—", cur["name"] if cur else ""),
        ("Crates implemented", f"{len(impl)}", f"of {len(d['crates'])} crates in the workspace"),
        ("Independently reviewed", f"{len(reviewed)}", f"of {len(impl)} implemented"),
        ("Lines of Rust", compact(total_lines), "latest commit of each crate"),
        ("Test functions", f"{total_tests:,}", "#[test] attributes"),
    ]
    tiles_html = "".join(
        f'<div class="tile"><div class="tl">{e(l)}</div><div class="tv">{v}</div><div class="ts">{e(s)}</div></div>'
        for l, v, s in tiles)

    ms_html = "".join(
        f'<div class="ms"><div class="msid">{e(m["id"])}</div><div class="msn">{e(m["name"])}</div>'
        f'{chip(m["state"])}<div class="msnote">{e(m["note"])}</div></div>' for m in d["milestones"])

    rows = []
    for c in d["crates"]:
        w = 0 if c["rs_lines"] == 0 else max(2.0, 100.0 * c["rs_lines"] / max_lines)
        rows.append(
            f'<tr><td class="cn">{e(c["crate"])}</td>'
            f'<td class="bar"><div class="track"><div class="fill" style="width:{w:.1f}%"></div></div></td>'
            f'<td class="num">{c["rs_lines"]:,}</td><td class="num">{c["test_attrs"]:,}</td>'
            f'<td>{chip(c["state"])}</td><td class="mono">{e((c["commit"] or "uncommitted")[:11])}</td></tr>')

    wf_html = "".join(
        f'<tr><td class="cn">{e(w["name"])}</td><td class="num">{w["finished"]} / {w["started"]}</td>'
        f'<td>{e(", ".join(w["running"]) or "—")}'
        f'{"<br><span style=\"color:var(--ink2);font-size:13px\">restarting after interruption: " + e(", ".join(w["interrupted"])) + "</span>" if w.get("interrupted") else ""}'
        f'</td></tr>' for w in d["workflows"]) or \
        '<tr><td colspan="3">No workflow journals given.</td></tr>'

    docs_html = "".join(f'<div class="doc"><span class="dl">{e(x["label"])}</span> {e(x["value"])}</div>'
                        for x in d["docs"])

    return f"""<!DOCTYPE html><html><head><meta charset="utf-8"><title>Voxel engine progress</title>
<style>
.viz-root {{ --surface-1:#ffffff; --page:#f9f9f9; --ink:#191919; --ink2:#666666; --grid:#e7e7e7;
  --axis:#c2c2c2; --accent:#257de0; --good:#0aac23; --warn:#fbb315; --ring:rgba(11,11,11,0.10); }}
* {{ box-sizing:border-box; }}
body {{ margin:0; background:var(--page); font-family:system-ui,-apple-system,"Segoe UI",sans-serif; color:var(--ink); }}
.viz-root {{ width:1360px; padding:28px 32px 24px; }}
h1 {{ font-size:26px; margin:0 0 4px; font-weight:650; }}
.sub {{ color:var(--ink2); font-size:14px; margin-bottom:20px; }}
.card {{ background:var(--surface-1); border:1px solid var(--ring); border-radius:12px; padding:18px 20px; margin-bottom:16px; }}
.card h2 {{ font-size:15px; margin:0 0 12px; font-weight:600; }}
.tiles {{ display:grid; grid-template-columns:repeat(5,1fr); gap:12px; margin-bottom:16px; }}
.tile {{ background:var(--surface-1); border:1px solid var(--ring); border-radius:12px; padding:14px 16px; }}
.tl {{ font-size:13px; color:var(--ink2); }} .tv {{ font-size:28px; font-weight:600; margin:6px 0 2px; }}
.ts {{ font-size:12px; color:var(--ink2); }}
.mss {{ display:grid; grid-template-columns:repeat(5,1fr); gap:10px; }}
.ms {{ border:1px solid var(--grid); border-radius:10px; padding:10px 12px; min-height:112px; }}
.msid {{ font-weight:650; font-size:14px; }} .msn {{ font-size:13px; margin:2px 0 8px; }}
.msnote {{ font-size:11.5px; color:var(--ink2); margin-top:8px; line-height:1.35; }}
.chip {{ display:inline-flex; align-items:center; gap:6px; font-size:12.5px; padding:3px 9px; border-radius:999px;
  border:1px solid var(--grid); color:var(--ink); background:var(--surface-1); white-space:nowrap; }}
.chip .ic {{ display:inline-flex; width:16px; height:16px; border-radius:50%; align-items:center; justify-content:center;
  font-size:10px; color:#fff; background:#9c9c9c; }}
.chip.good .ic {{ background:var(--good); }} .chip.accent .ic {{ background:var(--accent); }}
.chip.warn .ic {{ background:var(--warn); color:#0b0b0b; }} .chip.neutral .ic {{ background:#666666; }}
.chip.muted {{ color:var(--ink2); }} .chip.muted .ic {{ background:#c2c2c2; }}
table {{ width:100%; border-collapse:collapse; font-size:13.5px; }}
th {{ text-align:left; color:var(--ink2); font-weight:500; font-size:12.5px; padding:6px 8px; border-bottom:1px solid var(--axis); }}
td {{ padding:7px 8px; border-bottom:1px solid var(--grid); vertical-align:middle; }}
td.num, th.num {{ text-align:right; font-variant-numeric:tabular-nums; }}
td.cn {{ font-weight:550; white-space:nowrap; }} td.mono {{ font-family:ui-monospace,Menlo,monospace; color:var(--ink2); }}
td.bar {{ width:34%; }} .track {{ height:10px; }}
.fill {{ height:10px; background:var(--accent); border-radius:0 4px 4px 0; }}
.cols {{ display:grid; grid-template-columns:1.55fr 1fr; gap:16px; }}
.doc {{ font-size:13px; margin:4px 0; }} .dl {{ color:var(--ink2); display:inline-block; min-width:150px; }}
.foot {{ font-size:11.5px; color:var(--ink2); line-height:1.45; }}
</style></head><body><div class="viz-root">
<h1>Voxel engine — progress</h1>
<div class="sub">Branch {e(d["repo"]["branch"])} · HEAD {e(d["repo"]["head"])} · {d["repo"]["commits"]} commits · generated {e(d["generated_utc"])}</div>
<div class="tiles">{tiles_html}</div>
<div class="card"><h2>Milestones</h2><div class="mss">{ms_html}</div></div>
<div class="cols">
<div class="card"><h2>Crates</h2><table><thead><tr><th>Crate</th><th>Size</th><th class="num">Lines of Rust</th>
<th class="num">Tests</th><th>State</th><th>Commit</th></tr></thead><tbody>{"".join(rows)}</tbody></table></div>
<div>
<div class="card"><h2>Agent workflows</h2><table><thead><tr><th>Workflow</th><th class="num">Agents done / started</th>
<th>Running now</th></tr></thead><tbody>{wf_html}</tbody></table></div>
<div class="card"><h2>Architecture documents</h2>{docs_html}<div class="doc"><span class="dl">ADR files on branch</span> {d["adr_files"]}</div></div>
<div class="card foot"><b>How these numbers are made.</b> Lines: {e(d["definitions"]["rs_lines"])}. Tests: {e(d["definitions"]["test_attrs"])}.
States: {e(d["definitions"]["states"])}; being implemented = an agent is writing it now (counts show the main branch). Milestone states are maintained by hand in tools/progress/milestones.json.
Test counts are counted from source; whether they pass is checked by the reviewers and the workspace gates, not by this board.</div>
</div></div></div></body></html>"""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--repo", default=".")
    ap.add_argument("--out-dir", required=True)
    ap.add_argument("--journal", action="append", default=[], help="NAME=PATH of a workflow journal.jsonl")
    args = ap.parse_args()
    d = collect(args)
    os.makedirs(args.out_dir, exist_ok=True)
    with open(os.path.join(args.out_dir, "progress.json"), "w", encoding="utf-8") as fh:
        json.dump(d, fh, indent=2)
    with open(os.path.join(args.out_dir, "progress.html"), "w", encoding="utf-8") as fh:
        fh.write(render(d))
    json.dump({"crates": len(d["crates"]), "workflows": len(d["workflows"])}, sys.stdout)
    print()


if __name__ == "__main__":
    main()
