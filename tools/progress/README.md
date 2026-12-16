# Progress board

A development tool, not engine code. It renders a one-page status image for the project owner.

```
python3 -I tools/progress/progress.py --repo . --out-dir OUT \
    [--journal "NAME=PATH/to/journal.jsonl" ...]
node tools/progress/shot.js OUT/progress.html OUT/progress.png
```

- `progress.py` (Python standard library only) writes `OUT/progress.json` (machine-readable)
  and `OUT/progress.html`.
- `shot.js` screenshots the page with Playwright's Chromium at device scale factor 2. It uses
  the browser preinstalled in the agent container; there is no npm dependency in this
  repository.

## Where the numbers come from

| Field | Source |
|---|---|
| Lines of Rust | Every line of the crate's `.rs` files at the listed commit, read with `git show` |
| Tests | Number of `#[test]` attributes at that commit, `#[ignore]`d tests included. Whether they pass is decided by the reviewers and the workspace gates, not by this board |
| Crate state | `docs/STATUS.md`'s crate rows for merged crates (`done`, or `partial`, counted as independently reviewed when the row cites a review); agent workflow journals (`impl:<key>` / `review:<key>` agents and their reported branch and commit) for the rest. Without journals, every other crate shows its state on the current branch |
| Milestone states and notes | Maintained by hand in `milestones.json`. Keep them in step with `docs/STATUS.md` |

The board reports facts about the repository. It does not report benchmark results. Benchmarks
live in `docs/benchmarks/` with their commands (AGENTS.md rule 1).

## Flagship feature list

`features.json` has one record per sub-feature of the owner's flagship feature list: id, item,
title, home ADR and section, first-cut and full milestones, checks and state. It is generated
from the traceability table of [ADR 0024 §23.2](../../docs/adr/0024-flagship-demo-sandbox.md)
and never edited by hand, except `state`, which is kept in step with `docs/STATUS.md` and
survives regeneration while a record's id is unchanged.

```
python3 -I tools/progress/features.py            # regenerate features.json
python3 -I tools/progress/features.py --check    # exit 1 if the table and the JSON differ
python3 -I tools/progress/test_features.py       # unit tests
python3 -I tools/progress/test_progress.py       # unit tests of progress.py's STATUS parsing
```
