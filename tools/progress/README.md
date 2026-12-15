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
| Crate state | Agent workflow journals (`impl:<key>` / `review:<key>` agents and their reported branch and commit). Without journals, every crate shows its state on the current branch |
| Milestone states and notes | Maintained by hand in `milestones.json`. Keep them in step with `docs/STATUS.md` |

The board reports facts about the repository. It does not report benchmark results. Benchmarks
live in `docs/benchmarks/` with their commands (AGENTS.md rule 1).
