# Research prototypes (evidence archive)

The research reports, critiques and SYNTHESIS quote measurements made with throwaway prototypes.
Those prototypes were written by the research agents in a session scratchpad, which is not
durable. This directory keeps their **source code, scripts and raw outputs**, so every quoted
number can be traced to the code that produced it and re-run (AGENTS.md rule 1).

## Path mapping

A report that cites a path such as

```
/tmp/claude-0/s/285910156668/scratchpad/proto-synthesis/aadf_vs_masks/src/main.rs
```

refers to

```
docs/research/prototypes/proto-synthesis/aadf_vs_masks/src/main.rs
```

The directory names are unchanged, except where the table names the scratch directory:

| Directory | Used by |
|---|---|
| `proto-voxrep` | report 01 (voxel representation) |
| `proto-rendering` | report 02 (rendering and GPU) |
| `proto-physics` | report 03 (physics and destruction) |
| `proto-lighting` | report 04 (lighting and materials) |
| `proto-streaming` | report 05 (streaming and memory) |
| `proto-arch` | report 06 (engine architecture and tooling) |
| `proto-bench` | report 07 (benchmarking) |
| `proto-audio-synth` | report 08 (audio synthesis) |
| `proto-audio-prop` | report 09 (audio propagation) |
| `proto-audio-qa` | report 10 (audio QA) |
| `proto-gpucritic`, `proto-destruction-critic`, `proto-engcritic`, `proto-benchcritic`, `proto-audio-critic` | the five critiques |
| `proto-synthesis` | SYNTHESIS (§2.1 AADF-vs-masks measurement) |
| `proto-sandbox` (scratch directory `demo`) | reports 11 and 12 (ADR 0024) |
| `proto-adr0021` | ADR 0021 (epoch model and measurement scripts) |
| `art-stats` (scratch directories `art`, `rev2/check`, `rev3/check`, `features/package`, `features/critic`, `features/look/calc`) | ADR 0023's art research and calculation scripts (`docs/research/art/`) |
| `art-video` (scratch directories `features` and `timelapse`) | the video and sound studies R-VB, R-VS, R-VX, R-TB and R-TA of ADRs 0023 and 0024 (`docs/research/art/`); scripts and small text outputs only |

## What was copied and what was left out

Copied on 2026-12-15: files under 1 MiB with the extensions `.rs .py .toml .lock .sh .wgsl .c
.md .txt .json .jsonl .csv`. That is 438 files. `proto-adr0021` was added on 2026-12-16 with
ADR 0021; its own README lists its files, commands and expected outputs.

Added on 2026-12-16 with ADRs 0023 and 0024 (their amendments files' research commit):

- `proto-sandbox`: DR's `tools/bricks.py` and `tools/bricks_out.json`, PM's `tools/count_m.py`
  and `tools/m4_9_hits.tsv`, and `vulkaninfo_xvfb.txt` (ADR 0024 Follow-up 1). Third-party
  downloads (papers, web pages) are not committed; reports 11 and 12 cite them by URL.
- `art-stats`: 12 scripts and `stats.json`. `stats.json` keeps the store screenshots' URLs and
  SHA-256 values; the screenshots are not committed.
- `art-video`: 293 study scripts and small text outputs (`.py`, `.sh`, `.txt`, `.json` and
  `.csv` files, none empty, each under 200 KiB), in 13 groups. No frame, image, audio or decoded
  array is committed. Scripts that read the videos, their decoded audio or frames cannot be
  re-run from the repository: their inputs are the videos named in the header of each note in
  `docs/research/art/`, at the times the note gives.

These scripts are kept byte for byte, so the SHA-256 values that ADR 0023 cites still hold, and
they still name the scratch paths they ran with. The notes in `docs/research/art/` and reports
11 and 12 write the scratch folder as `<scratch>/`. A scratch path that neither the table above
nor the one below maps names a file that was not kept. The `art-video` groups came from these
scratch directories:

| Scratch directory | Directory under `art-video/` |
|---|---|
| `features/scripts/` | `video-builder/scripts/` |
| `features/audio-scripts/`, `features/audio-data/` | `video-audio/scripts/`, `video-audio/data/` |
| `features/extras/scripts/`, `features/extras/data/` | `video-store-clips/scripts/`, `video-store-clips/data/` |
| `features/extras/check/scripts/`, `features/extras/check/data/` | `video-store-clips/check-scripts/`, `video-store-clips/check-data/` |
| `timelapse/build/scripts/`, `timelapse/build/data/` | `timelapse-build/scripts/`, `timelapse-build/data/` |
| `timelapse/audio/scripts/`, `timelapse/audio/data/` | `timelapse-audio/scripts/`, `timelapse-audio/data/` |
| `timelapse/check/scripts/`, `timelapse/check/data/` | `timelapse-check/scripts/`, `timelapse-check/data/` |

Left out:

- build outputs (`target*/`, `tgt*/`), Python virtual environments and caches;
- downloaded third-party material: `refs/`, `web/` and `dl/` directories, `proto-audio-dl`, and
  the reference-engine clone. These are copyrighted texts and data that we may not redistribute.
  The reports cite their original sources;
- binary files: WAV renders (the listening set is in `docs/audio/`), PNGs and raw buffers.

## Status

- **Not part of the engine.** Nothing in `crates/` depends on this code. The root `Cargo.toml`
  excludes `docs/`, so these crates build standalone (`cargo build --release` inside a prototype
  directory).
- **Not maintained.** The code is kept exactly as it was when the measurements were taken. It may
  use quick-and-dirty methods that the engine's rules (determinism, no unsafe outside delimited
  modules, tests) would not allow.
- **Machine context** for the recorded outputs: the 4-vCPU Xeon VM described in AGENTS.md §3 and
  `docs/benchmarks/0001-dependency-compile-time.md`. Wall-clock outputs are relative measurements
  on that VM only (evidence class b, ADR 0004).
