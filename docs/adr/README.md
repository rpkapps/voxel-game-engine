# Architecture Decision Records

Architecture decisions for the engine (AGENTS.md rule 5). Each ADR records context, options with
evidence, the decision, consequences and how it is verified. A decision changes only through a new
ADR that supersedes the old one.

The baseline is `docs/research/SYNTHESIS.md` (SYN), adopted by ADR 0001 together with the lead
architect's rulings R1–R5.

## Index

| No. | Title | Status | Decides | Milestone gate |
|---|---|---|---|---|
| [0001](0001-adopt-research-synthesis-and-adr-process.md) | Adopt the research synthesis and the ADR process | Accepted; roadmap (SYN §6) amended in part by 0024 (M3b and M4b inserted, M9 redefined) | SYN adoption, R1–R5, this process | M0 |
| [0002](0002-determinism-contract.md) | Determinism contract | Accepted; M0 gate 3's wording amended by 0026 (L49) | D1, D2, D3 (rules), D4, R1, R2 | M0 gates 2, 3, 6; B-DET-2, B-ORACLE-1 |
| [0003](0003-workspace-layering-and-dependency-policy.md) | Workspace layering and dependency policy | Accepted; layer table extended by 0024 (vx-build L1, vx-character L2, game crates L4); amended by 0026 (L50: vx-fixtures L3 test support, vx-raycast edges) | D7, SYN §4 | M0 gate 6; B-ARCH-3 (M3 gate 4) |
| [0004](0004-benchmark-discipline.md) | Benchmark discipline | Accepted; amended by 0026 (L48: `BenchResult` scope, `--gate-misses` baselines) | D8, R2, CAL-1, B-ISA, work meters | M0 gates 4–6 |
| [0005](0005-voxel-format-b8p.md) | Voxel format B8P | Accepted; header aids Proposed until B-FMT-1 (none adopted at M1); O7 Proposed until B-SMOOTH; amended by 0026 (L42, L46, L51) and 0028 (L52: the 1.5× rule is two-sided) | D11 (format side of O2, O7) | M1 gates 1, 3, 5 |
| [0006](0006-brickid-copy-on-write-repack-and-presentation-epochs.md) | BrickId, per-brick COW, repack and presentation epochs | Accepted; `BrickId` placement Proposed until B-ID-1 / B-COW-1 (B-ID-1's CPU half supports it, 0026 L47) | D10, D12, D14 (GPU pool) | M1 gate 5; M2 gate 4 |
| [0007](0007-lodpolicy-focus-points-and-simprofile-windows.md) | `LodPolicy`, focus points and `SimProfile` windows | Accepted; O2 Proposed (default clipmap) until B-FAR | D20, D2 (windows), R1, O2 | M1 gate 5 |
| [0008](0008-traversal-acceleration.md) | Traversal acceleration | Proposed — default B until B-ISA and B-AADF-1's timed run (M3) / B2-INS; M1 CPU evidence in §3 (0026 L45); D15 Accepted | O1, D15 | M1 gate 4 (met, B-0008); M3 (B-ISA, timed B-AADF-1); M8 (B2-INS) |
| [0009](0009-lod0-production.md) | LOD0 production | Proposed — interim position until B-STR-2 / B-GEN-X / B-COLD-1 | O3 | M2 gate 2 |
| [0010](0010-edit-admission-and-slicing.md) | Edit admission and slicing | Accepted; §2's slice order and §3's budget order amended in part by 0024 for `EditOp::Place` and destruction edits applied first in every chunk (Proposed until B-BUILD-4) | D13 | M2 gate 5 |
| [0011](0011-gpu-api-kernel-and-upload-rules.md) | GPU API, kernel and upload rules | Accepted; O13 Proposed (default segmented buffers) until B-BIND | D16–D19, D21–D23, R3, O13 | M3 gate 5; M8 |
| [0012](0012-structural-solver-staging.md) | Structural solver staging | Accepted; O4 Proposed until B-ST-1 / 5 / 6; §2's L2 queue amended in part by 0024 (a separate verification queue Q_v, Proposed until B-BUILD-3) | D27, D28, O4 | M4 gates 1, 2 |
| [0013](0013-moving-matter.md) | Moving matter (water and granular) | Proposed — no render path until B-MM-1 / B-FL-1 | O12 | M4 gate 8 |
| [0014](0014-lighting-architecture.md) | Lighting architecture | Accepted; O6, O8, O9, O11 Proposed; §8 superseded in part, by addition, by 0023 | D24–D26, D18 (lighting), O6, O8, O9, O11 | M5 gates 1–4; M8 |
| [0015](0015-physics-and-destruction-architecture.md) | Physics and destruction architecture | Accepted; O5, O10 Proposed | D29, D30, O5, O10 | M4 gates 3, 5, 7; M8 |
| [0016](0016-audio-architecture.md) | Audio architecture | Accepted; human gate and recordings are owner dependencies; §1 superseded in part, by addition, by 0023; §1 amended by addition by 0025 (Proposed; rule 30: the audio render also takes the S material set in force at each event's tick) | D31–D33, R4 | M6 gates 1–5; M9 (B-2AFC) |
| [0017](0017-persistence-seed-journal-checkpoints.md) | Persistence: seed + journal + checkpoints | Accepted; §1 and §3 amended by addition by 0025 (rules 48, 57, 58: checkpoints hold the S and R material set as a blob, saves and session and replay headers record `material_hash`, and a load converts or materialises material tables before the journal tail and writes a checkpoint at the load tick), accepted as amendments by addition by 0029 (L57); 0025 is Proposed until M1 gate 5 | D5, D14 (disk) | M2 gates 1, 3; M7 gate 1 |
| [0018](0018-engine-runtime-jobs-tick-entities-vxp.md) | Engine runtime: job system, tick pipeline, entity store, VXP | Accepted; M0 gate 3's wording amended by 0026 (L49); §3 and §6 amended by addition by 0025 (rules 45–47: material `SetConfig` rows staged in T1 and applied atomically, in force from the next tick, a material hash lane at T8), and §5 read by 0025 so that a presentation-table change is a presentation call recorded in the presentation log (rule 51), accepted as amendments by addition by 0029 (L57); 0025 is Proposed until M1 gate 5 | D3 (mechanics), D6, D9 | M0 gate 3; M7 gates 1–3 |
| [0019](0019-lead-rulings-on-open-items.md) | Lead rulings on the open items from the architecture docs | Accepted; deferred items (L27, L28) stay open; L10, L17 and L1's "LOW speed cap last" superseded in part by 0022; L13 amended in part by 0024 for paced `Place` ops, Proposed until B-ANIM-PLACE and PL-2 (DE-3's paced-construction note) | Open questions 1–21 below; ACCEPTANCE §7 items 1–16; DEPENDENCIES.md "Planned", `.cargo/config.toml` target, SYN errata (L1–L30) | M0 build gate (L20); benchmark milestones in L4 |
| [0020](0020-m1-voxel-contract-details.md) | M1 voxel contract details | Proposed; in force for M1, revisable until the M1 freeze | Keys, N2, B8P bytes, chunk entry and blob, chunk AADF, `BrickId`s, edits, reports, `content_hash`, traversal rule, `vx-lod` types; open question 23 | M1 gates 1–5 |
| [0021](0021-presentation-epoch-record-and-retention.md) | Presentation epochs: record, byte ownership, retention and coalescing | Proposed; in force for M1, revisable until the M1 freeze; revision 7 answers AR-01 to AR-05 (reserved part tags, `BuildFx` = `EventKind` 0x0100, α as the presentation clock) | Epoch record, byte ownership, retention, coalescing, consumers; ARCHITECTURE §5.3 and §6.4 TODOs; ADR 0020's `GpuDelta` | M1 gate 5 |
| [0022](0022-lead-rulings-round-2.md) | Lead rulings, round 2 | Accepted; deferred item (L35) stays open | Open questions 22–24 below; ACCEPTANCE §7 items 4, 17, 18; ARCHITECTURE §11 items 1, 13, 21; follow-on points on L10, L13, L25, L28, L29 (L31–L41) | M4 (B-ST-5); M5 (L38, B-L14); M6 gate 2 (B-AUD-CPU); M8 (B-BIND) |
| [0023](0023-art-direction.md) | Art direction and world reference | Owner scope Accepted as owner instruction; engineering decisions Proposed until their gates; O14 Proposed (voxel-only vegetation until B-VEG) | AGENTS.md §1 look and world; G-G1 split, G-G8, AD-1 to AD-14, GX-12 to GX-16, ME-6; style as data; `phys_class` and `MaterialId` bands; O14; open questions 26–31 below; ACCEPTANCE §7 items 20–22; ARCHITECTURE §11 items 22–25; amendment requests to ADR 0021, ADR 0025 (freeze items F1–F8) and ADR 0027 (AR-16) | M1 (schema); M2 (W-VISTA, AD-14); M3 (B-LOD-MAT); M3b (B-REP-MASONRY, AD-8 form review); M4 (planes, ME-6); M5 (AD-1 to AD-3, AD-6, AD-9 to AD-13, GX-12 to GX-16, B-VEG, B-DOF-EYE, first full AD-8 review); RV-1 (AD-10); M9 (final AD-8 within SB-19) |
| [0024](0024-flagship-demo-sandbox.md) | Flagship demo: a cozy building-and-destruction sandbox | Owner scope and feature list Accepted as owner instruction; lead decisions Proposed at revision 3 until the independent verification; verify-then-place, construction order, masonry and the bond rule, the build and verification quotas, W_wait, the character controller, non-convex roofs, rubble baking, the rewind ring and the construction audio event Proposed until their experiments (its header); §14's session header amended by addition by 0025 (Proposed; rules 27, 48: the material set blob and `material_hash`, R material tables fixed per session); amendment request AR-18 (0029 L60) asks its next revision for a §24 row for the "Attribute planes" ADR | Demo scope and pillars; vx-build, vx-character, game-sandbox; `Command::Design`; `EditOp::Place` (specified by ADR 0020's revision or a follow-up); M3b, M4b, M9 redefined, track 6; milestones for vx-space, vx-nav, vx-anim, vx-entity, vx-platform; ARCHITECTURE §11 item 14 | M3b gates 1–16; M4b gates 1–11; M9 gates 1–6 |
| [0025](0025-vx-material-schema.md) | `vx-material` schema: the M1 contract of the material tables | Proposed (revision 4) until M1 gate 5's independent verification; open items 1, 3, 4 and 5, and item 2 in part, ruled by 0029 (L56–L60) | `MaterialId` bands and roles; `phys_class` (F1); `FracturePattern` codes with `Masonry` reserved (F3); versioned tables with canonical bytes, `material_hash`, `material_view_hash` and the rules fold into `build_rules_hash` (F6); the S, R and P table classes, R tables fixed per session; the four M1 tables; reserved table ids for F7 and F8 with owners and deadlines; table changes through journaled `SetConfig` at a tick boundary; the snapshot history and the presentation log; the JSON schema file and `material_lint`'s M1 checks; the migration rule and the load policy; the default set v1; answers AR-06 to AR-15 and files AR-17; amends by addition 0016 §1, 0017 §1 and §3, 0018 §3 and §6 (and §5's reading) and 0024 §14 (those of 0017 and 0018 accepted by 0029 L57); closes ARCHITECTURE §5.4's TODOs on restitution, the schema file and the migration rule, and §11 item 8 | M1 gate 5; M2, M3 and M3b (persistence, runners, tick); M4, M5, M6 (extension tables) |
| [0026](0026-lead-rulings-round-3.md) | Lead rulings, round 3: M1 stage C and the M0/M1 errata | Accepted (lead rulings); L42 clarified by 0028 (L52: the 1.5× rule is two-sided; L54: the per-column rule on filled-world fixtures) | ME-3's accounting and the 1.5× rule (FAILs stand); ADR 0027 reserved; B-REP-1's LOD 0 window; ADR 0008's M1 evidence; ADR 0005's aids at M1; B-ID-1's CPU half; `BenchResult` scope; M0 gate 3's wording; `vx-fixtures` and `vx-raycast` layering; gate 2's reference (L42–L51) | M0 gate 3; M1 gates 2–4; M3 (B-ISA, timed B-AADF-1) |
| [0028](0028-lead-rulings-round-4.md) | Lead rulings, round 4: W-LIT and M1 gate 3 | Accepted (lead rulings); revision 2 (fact update: `mmp/pbrt-v4-scenes` attached, path (a) reachable) | B-0011 read against the 1.5× rule, M1 gate 3 and ME-3: the 1.5× rule is two-sided (B-0009's verdicts unchanged); gate 3's B-REP-LIT recorded and judged but not met as specified (interior scene and published comparison open; paths named); ME-3's per-column rule on filled-world fixtures only; W-LIT bytes are lower bounds (L52–L55) | M1 gate 3 |
| [0029](0029-lead-rulings-round-5.md) | Lead rulings, round 5: ADR 0025's open items | Accepted (lead rulings); revision 2 (errata, no ruling changed) | ADR 0025's open items 1, 3, 4 and 5 and part of item 2: M1 gate 5 is met for `PhysMaterial` with its table reserved (id, key and pattern codes fixed, no scalar restitution, fields by ADR 0015's M4 revision); ADR 0025's amendments of 0017 and 0018 accepted by addition; the fixtures take the default set v1 through the edge `vx-fixtures` → `vx-material`; the re-runs of B-REP-1 and B-REP-LIT filed in the `vx-material` record; the "Attribute planes" ADR commissioned at the M3 exit, AR-18 to ADR 0024 for its §24 row (L56–L60) | M1 gate 5; M1 exit (re-runs); M3 exit (L60) |

Reserved numbers: 0027, "Resident and VRAM budgets re-derived from B-0009" (in preparation; ADR
0026 L43; B-0011 is an input too, ADR 0028 L52).

## Evidence tags

Every number in an ADR carries a tag and a source (AGENTS.md rule 1). Tags are those of SYN, plus
the forms used by the critiques:

| Tag | Meaning |
|---|---|
| `[MEAS rNN]` / `[MEAS c-xxx]` | Measured by report NN or critique xxx, as quoted by it |
| `[MEAS SYN §x]` | Measured for SYNTHESIS (command, machine and date in SYN) |
| `[MEAS B-0001]` | Benchmark record in `docs/benchmarks/` |
| `[EST rNN]` / `[EST c-xxx]` | Estimate made in that report or critique; derivation there |
| `[ESTIMATE SYN §x]` | Estimate made in SYNTHESIS |
| `[ALLOC]` / `[ALLOC SYN §x]` / `[ALLOC rNN]` | Budget allocation: a number benchmarks are judged against, not a prediction |
| `[DERIVED c-aud]` / `[ASSUMPTION c-aud]` | Derived statistic / assumed start value in c-aud |
| `[READ …]` / `[SNIPPET …]` / `[RECALLED …]` | Read from a source; seen only in a snippet; from memory, unchecked |
| `[untagged in rNN]` | The source states the number without a tag or derivation; quoted verbatim, not decision-grade |
| `[MEAS ADR NNNN]` | A check run for that ADR; the ADR gives the command (introduced by ADR 0019) |
| `[DERIVED ADR NNNN]` | Arithmetic done in that ADR from tagged inputs (introduced by ADR 0019) |
| `[ASSUMPTION ADR NNNN]` | An assumption made in that ADR, to be checked by the experiment it names (introduced by ADR 0023) |
| `[MEAS R-VA]` / `[OBS R-VA]` | Computed by the art research's `stats.py` on another game's store screenshots / visible in such a screenshot; advisory only (introduced by ADR 0023) |
| `[READ R-TQ]` / `[READ R-WR]` | Read in a source with its URL, as quoted in that art research note (introduced by ADR 0023) |
| `[INF R-xx]` / `[DERIVED R-WR]` | An inference stated as such in that art research note, not a fact about the reference / arithmetic shown in R-WR (introduced by ADR 0023) |
| `[MEAS R-VB]` / `[MEAS R-VX]` / `[MEAS R-TB]` | Computed by that video study's scripts on compressed video of another game, frames converted at the source's rate (trailers 60 fps, store clips 20 fps, timelapse 30 fps); where the study's independent check corrected a value, the checked value; advisory only (introduced by ADR 0023) |
| `[MEAS R-VS]` / `[MEAS R-TA]` | Objective audio properties computed by that sound study's scripts; never a claim about how anything sounds (introduced by ADR 0023) |
| `[READ R-VS]` / `[READ R-TB]` | Read from that study's spectrograms, listings or frames, not counted (introduced by ADR 0023) |
| `[INFERENCE R-TA]` | An inference stated as such in R-TA (introduced by ADR 0023) |
| `[MEAS R-OI]` / `[OBS R-OI]` / `[DERIVED R-OI]` / `[ASSUMPTION R-OI]` | Computed by the owner-reference-image study's scripts on re-encoded video frames the owner sent (advisory only) / seen in a stated region of such a frame / arithmetic shown in R-OI / an assumption stated there with how to check it; the images are never committed (introduced by ADR 0023 revision 4) |
| `[ALLOC ADR NNNN]` | A budget that ADR allocates: a number benchmarks are judged against, not a prediction (introduced by ADR 0021) |

Abbreviations: **SYN** `docs/research/SYNTHESIS.md`; **rNN** `docs/research/NN-*.md`; **c-gpu**
`critiques/gpu-performance.md`; **c-dest** `critiques/destruction-physics.md`; **c-eng**
`critiques/engineering-ai.md`; **c-skep** `critiques/skeptic-benchmarks.md`; **c-aud**
`critiques/audio-realism.md`; **R-VA** `art/visual-analysis.md`; **R-TQ** `art/techniques.md`;
**R-WR** `art/world-reference.md`; **R-VB** `art/video-builder.md`; **R-VS** `art/video-audio.md`;
**R-VX** `art/video-store-clips.md`; **R-TB** `art/timelapse-build.md`; **R-TA**
`art/timelapse-audio.md`; **R-OI** `art/owner-reference-images.md` (ADR 0023). Tiers LOW / MID /
HIGH are those of SYN.

## Statuses

| Status | Meaning |
|---|---|
| **Accepted** | In force. Code and other ADRs follow it. |
| **Proposed — default in force until \<experiment\>** | An open question (O1–O13). The named default or interim position is what is built now; the pre-registered rule in the ADR decides the final answer. |
| **Superseded by NNNN** | Kept for history; NNNN is in force. |

An ADR may mix statuses by part (e.g. "Accepted; O13 Proposed"); the header states which part is
which.

## How to add an ADR

1. Take the next free number. File name: `NNNN-kebab-title.md`.
2. Use the template below. Every number is copied from a source with its evidence tag; new
   measurements go to `docs/benchmarks/` first and are cited from there.
3. Name the verification: a gate or benchmark (SYN §3 ids) that a reviewer can re-run.
4. Add a row to the index and update the maps below.
5. A change to a contract crate (`vx-voxel`, `vx-epoch`, `vx-lod`, `vx-material` schema) needs an
   ADR that records the rebuild cascade cost (ADR 0003).

## How an experiment changes a Proposed ADR

- **The default wins:** amend the ADR in place: set Status to Accepted, add the date and a link to
  the benchmark record in `docs/benchmarks/`. No new ADR is needed because the decision does not
  change.
- **Another option wins:** write a new ADR that states the result, links the record, and marks the
  old ADR "Superseded by NNNN" (only the status line of the old ADR changes).
- A pre-registered rule is not changed after its experiment has run. Changing a rule needs a new
  ADR written before the re-run.

## How to supersede an ADR

1. Write the new ADR with "Supersedes: NNNN (reason)" in its last section.
2. In the old ADR change only the status line to "Superseded by MMMM".
3. Update the index and maps.

## Template

```markdown
# ADR NNNN: Title

- **Status:** Accepted | Proposed — default in force until <experiment>
- **Date:** YYYY-MM-DD
- **Decides:** <SYN ids, rulings>

## Context
## Options considered
## Decision
## Consequences
**Positive** / **Negative** / **Follow-ups**
## Verification
## Supersedes / Related
```

## Decision map (SYN §1)

Primary owner first; secondary ADRs apply the decision.

| Decision | Primary | Secondary |
|---|---|---|
| D1 CPU-authoritative simulation, cosmetic GPU | 0002 | 0011 |
| D2 60 Hz tick, `SimProfile`, focus points, no wall clock | 0002 | 0007 |
| D3 deterministic job system, no rayon on simulation paths | 0002 (rules) | 0018 (mechanics) |
| D4 kernel classes, tie-aware oracle | 0002 | 0011 |
| D5 seed + journal + checkpoints | 0017 | 0009 |
| D6 typed entity store | 0018 | — |
| D7 layered workspace | 0003 | — |
| D8 benchmark discipline | 0004 | — |
| D9 VXP, replays, hash lanes | 0018 | — |
| D10 presentation epochs | 0006 | 0021 |
| D11 B8P format | 0005 | — |
| D12 `BrickId`, per-brick COW, repack | 0006 | — |
| D13 edit admission and slicing | 0010 | — |
| D14 TLSF segments; zstd-3 regions | 0006 (GPU pool) | 0017 (disk) |
| D15 trace-first rendering | 0008 | 0011 |
| D16 wgpu, single queue | 0011 | 0003 |
| D17 frame structure | 0011 | — |
| D18 one algorithm per feature | 0011 | 0014 |
| D19 CPU twin per GPU kernel | 0011 | 0002 |
| D20 one `LodPolicy` | 0007 | — |
| D21 uploads in µs via staging ring | 0011 | — |
| D22 64-invocation workgroups, B-ISA | 0011 | 0004 |
| D23 GPU edit operators dropped | 0011 | 0010 |
| D24 VSRC | 0014 | — |
| D25 VSRC caps | 0014 | — |
| D26 sun, sky, post, gameplay light | 0014 | — |
| D27 BCG | 0012 | — |
| D28 structural staging | 0012 | — |
| D29 rigid bodies and fields | 0015 | 0013 |
| D30 N3 bake | 0015 | — |
| D31 audio synthesis | 0016 | — |
| D32 audio propagation | 0016 | — |
| D33 audio QA | 0016 | — |

## Open-question map (SYN §2)

ADR 0019 L1 confirms the O3–O12 positions below as interim defaults; they stay Proposed until
their experiments decide.

| Question | ADR | Default / interim position | Source of the default | Deciding experiment |
|---|---|---|---|---|
| O1 traversal acceleration | 0008 | B: masks + chunk AADF | SYN §2.1 (explicit) | B-AADF-1 (CPU counters, B-0008; timed run at M3), B-ISA (M3), B2-INS (M8) |
| O2 far field | 0007 | clipmap bricks | SYN §2.2 (explicit) | B-FAR |
| O3 LOD0 production | 0009 | CPU generator (integer occupancy), generation below tick priority, LOW speed cap last (the LOW-only cap is excluded by ADR 0019 L8: a world-wide `SimProfile` speed limit through a new ADR instead; L1's confirmation does not include it, ADR 0022 L34) | derived from SYN §2.3, §5.3 | B-STR-2, B-GEN-X, B-COLD-1 |
| O4 L2 solver | 0012 | L0/L1/L1.5 first; L2 behind an interface; full RBSM as oracle | derived from SYN §2.4, D28 | B-ST-1, B-ST-5, B-ST-6 |
| O5 bodies in secondary rays | 0015 | overlay, baked contact shadows | rule fallthrough, SYN §2.5 | B-BODY-1 |
| O6 history validation | 0014 | per-`BrickId` generation | D12; coarsest candidate | B-HIST-1 |
| O7 smoothing | 0005 (format impact) | hit-time gradient normals; 02 N4 trilinear surface not used; 01 N4 SDF plane reserved | 01 §6.8 default | B-SMOOTH; decision recorded by a new ADR at M5 |
| O8 low-sun shadows | 0014 | sun map + traced near rays | SYN §0 item 4 | B-L5, B-L8 |
| O9 VSRC pages | 0014 | page per brick, size classes | 04 §6.3 | B-L14 |
| O10 bake policy | 0015 | bake sleeping bodies under a voxel-write budget | 03 §6.1 step 8 | B-BAKE+ |
| O11 HIGH GI add-on | 0014 | none (VSRC only) | D24 and the O11 rule | B-L15+ |
| O12 moving matter | 0013 | none; no render path yet | SYN §2.12 ("ADR required before any water rendering") | B-MM-1, B-FL-1 |
| O13 binding model | 0011 | segmented buffers sized by `max_storage_buffer_binding_size` (segment size: ADR 0022 L33) | SYN §2.13 (explicit) | B-BIND |
| O14 vegetation below 2.5 cm | 0023 | voxel ground cover and foliage with shading only | ADR 0023 §9 (not in SYN) | B-VEG |

## Open questions for the lead

Gaps and contradictions found in the sources while writing these ADRs. None is decided here
unless the owning ADR says so. [ADR 0019](0019-lead-rulings-on-open-items.md) settles or defers
each one; its ruling (L1–L30) is noted under each item, and the owning ADRs point to it.
[ADR 0022](0022-lead-rulings-round-2.md) (L31–L41) settles items 22–24.

1. **Interim defaults.** SYN states explicit defaults only for O1, O2 and O13. The positions for
   O3–O12 (table above) are derived and need confirmation.
   *Settled: ADR 0019 L1.* Confirmed as interim defaults; they stay Proposed until their
   experiments decide. ADR 0022 L34: O3's "LOW speed cap last" is not included.
2. **Default `SimProfile`.** R1 turns per-tier simulation figures into capacities (03's L2 quotas
   1.6 / 3.2 / 8 core-ms and bodies 450 / 900 / 2,300; 05's windows 96 / 128 / 192 m; 07 DE-5 per
   tier). The per-world values (window, body budget, L2 quota, edit budget, field rates) are not
   chosen; c-eng E1 recommends one profile sized for LOW (ADR 0007).
   *Settled: ADR 0019 L5.* One default profile sized for LOW capacity, in work units: window
   96 m, 450 bodies, L2 quota 1.6 LOW core-ms, fire 15 Hz; the edit budget stays TODO
   (B-EDIT-SLICE).
3. **R1 conflicts inside the corpus.** O10's candidate "bake by size and visibility class" and
   c-gpu F3's screen-area bake priority make a world edit depend on presentation; ADR 0015
   restricts bake rules to simulation state. c-skep M3 option (b) (completion ticks as replay
   inputs) is excluded by R1 (ADR 0010).
   *Settled: ADR 0019 L2.* Both exclusions confirmed; presentation inputs may order only
   cosmetic work.
4. **Worker count.** SYN §5.1 and 06 use W = cores − 2; SYN §5.3 and 07 compute capacity as
   (cores − 1) × 16.67 × 0.75; B-TICK uses W = 2 (c-eng E9). One formula is needed (ADR 0018).
   *Settled: ADR 0019 L6.* W = cores − 2 workers plus the main/sim thread executing tick jobs:
   C = (cores − 1) × 16.67 ms × u, u = 0.75 until B-PAR-1; the audio real-time thread is outside C.
5. **Segment size.** D14 says "128 MiB segments"; O13's default sizes segments by the adapter's
   `max_storage_buffer_binding_size` (c-gpu M4). ADR 0006 reads 128 MiB as the default-limits /
   lavapipe path.
   *Settled: ADR 0019 L17.* 128 MiB segments by default (wgpu 31's default limit); larger
   segments where the adapter allows them stay with O13 (B-BIND, Proposed). Narrowed by
   ADR 0022 L33 (item 24).
6. **9 MiB LL pin.** Cachegrind rejects 9 MiB at 16-way and 12-way and accepts it at 9-way
   (checked 2026-12-15, ADR 0004). M0 gate 4 and B-ST-1 need a stated geometry.
   *Settled: ADR 0019 L18.* `--LL=9437184,9,64`, `--LL=16777216,16,64`, `--LL=33554432,16,64`
   (CI default).
7. **Miri** is not available for the installed stable toolchain [MEAS c-eng X7, re-checked];
   AGENTS.md rule 7 needs a nightly toolchain or a recorded exception.
   *Settled: ADR 0019 L19.* Pinned `nightly-2026-12-01` with Miri, used only for
   `cargo +nightly-2026-12-01 miri test -p <crate>`; builds stay on stable 1.97.0.
8. **EN-4** (≤ 60 crates) cannot pass with wgpu and winit (83 / 150 crates [MEAS c-eng X4]);
   c-eng E5's replacement gates are not adopted by SYN (ADR 0003).
   *Settled: ADR 0019 L21.* EN-4a–c replace EN-4.
9. **D18 vs 04 §6.6.** The single algorithm per lighting feature (direct light, micro-visibility,
   final gather) is not named (ADR 0014).
   *Deferred: ADR 0019 L28,* to the start of M5; the B-L suite picks one algorithm per feature.
   ADR 0022 L38: the M5 choice uses B-L7 (quality on lavapipe), work counters and B-L4+ as a leak
   gate; B-L6 (M8) can revise it by ADR.
10. **Thin-shell light leaks** (c-dest F10) are not addressed by SYN; ADR 0014 adds B-L4+ with
    c-dest's < 10⁻³ target as a follow-up.
    *Deferred: ADR 0019 L28,* to the start of M5 (B-L4+ first runs in M5, L4).
11. **`BrickId` placement and dirty sets.** ADR 0006 proposes a per-chunk side array (uniform
    bricks have no payload header) and adopts c-dest's dirty-set definition (exposure neighbours,
    per-4³-block mask); confirm before the M1 freeze.
    *Settled: ADR 0019 L14.* Confirmed for M1; B-ID-1 and B-COW-1 can still overturn it through a
    new ADR.
12. **Chunk entry encoding.** 01's 8-byte chunk entry holds one Chebyshev distance; O1's default B
    needs per-direction chunk distances (ADR 0005, 0008).
    *Settled: ADR 0019 L15.* 8 bytes; six 4-bit per-direction distances capped at 15 beside the
    kind tag; `vx-voxel` fixes the exact bit layout in M1.
13. **Journal semantics.** ADR 0017 journals input `Command`s (SYN §5.1, c-dest F7) instead of
    05's `EditOp`s; journal replay time on load and the checkpoint interval are unmeasured.
    *Settled: ADR 0019 L16.* The journal records `Command`s; replay time and checkpoint interval
    stay TODO until B-PERSIST-1 (M2).
14. **Layering rule.** SYN §4.1 rule 1 ("depends only on layers below") contradicts intra-layer
    edges in the §4.2 table (`vx-epoch → vx-voxel`, `vx-light → vx-gpu`, `vx-sim → vx-world`,
    `vx-space → vx-jobs`) (ADR 0003).
    *Settled: ADR 0019 L3.* ADR 0003 governs: intra-layer edges are allowed if acyclic and listed
    in ARCHITECTURE.md.
15. **Fire rate.** 03 gives 10 Hz (§4.6) and 15 Hz (§6.1, §6.5) (c-skep L2).
    *Settled: ADR 0019 L9.* 15 Hz, one fire step every 4th tick.
16. **Audio allocations.** SYN §5.4 allocates 0.15 / 0.25 / 0.5 GB of RAM against c-aud's ≈ 50 MB
    (budget 64 MB); the audio CPU budget is about twice 06's allowance (ADR 0016).
    *Settled: ADR 0019 L10.* RAM budget 64 MB; c-aud's CPU estimate governs; render quantum
    128 frames; scheduling of MID/HIGH audio work beyond one core is decided in M6. ADR 0022
    L32 splits the CPU by thread (item 22); L36 reads 64 MB as LOW's budget, MID and HIGH TODO.
17. **DE-3** "bulk convergence ≤ 0.5 s (≤ 64 k bricks)" must be restated in ticks under slicing
    (ADR 0010).
    *Settled: ADR 0019 L13.* ≤ 30 simulation ticks from admission, counting every slice; first
    visible change stays ≤ 2 frames. ADR 0022 L39: this needs an edit budget of about 2.1–3.8 LOW
    core-ms per tick [DERIVED ADR 0022], sized by B-EDIT-SLICE.
18. **Benchmark plan.** B-ATOM-1, B-ID-1, B-FAR-DET-1, B-L4+ and B-COMP-2 come from the critiques
    and are not in SYN §3.2; they should be added to the plan.
    *Settled: ADR 0019 L4.* Added: B-COMP-2 (M0), B-ID-1 (M1), B-FAR-DET-1 (M2), B-ATOM-1 (M3),
    B-L4+ (M5). ADR 0022 L38 adds B-L7 (r04 §7.2) to M5. ADR 0021 §12 adds B-EPOCH-1 (M1; stages
    in M2, M3 and M4).
19. **PH-2 tolerance.** 03 §6.6 allows "no gain > 1% of system KE per simulated second";
    ACCEPTANCE PH-2 carries 07's ≤ 0.1%/s, and 07 §8 item 7 lists it as an owner question
    (ADR 0015 §4).
    *Settled: ADR 0019 L11.* ≤ 0.1% of system KE per simulated second, never sustained.
20. **EN-4a–c.** ACCEPTANCE carries c-eng E5's three gates as EN-4a–c, marked provisional
    (item 8; ADR 0003 Follow-ups).
    *Settled: ADR 0019 L21.* Accepted; EN-4a ≤ 8 direct dependencies; EN-4b's budget is TODO until
    B-COMP-2 (M0).
21. **Verifier-added criteria.** ACCEPTANCE GX-10, GX-11, GM-3 and EN-8 give G-G3, G-G4, G-A3,
    G-M6, G-E1 and G-E6 a criterion; no source states one. The lead confirms or removes them
    (ACCEPTANCE §7 item 16).
    *Settled: ADR 0019 L24.* Confirmed; they introduce no new numbers.

Found while applying ADR 0019 (settled by ADR 0020 §12 and ADR 0022):

22. **Audio inside or outside C.** L6 puts the audio real-time thread outside the tick capacity C
    and L10 fits LOW's audio on it, but SYN §5.3's sums and ACCEPTANCE PF-4 count audio inside C
    (ACCEPTANCE §7 item 17). c-aud §8.5 also runs excitation, proxy assignment, FEM and
    propagation on workers, not on the real-time thread: 3% + 10.9% + 10% of a core on LOW
    [EST c-aud §8.6], so part of LOW's 10.8 core-ms is worker work.
    *Settled: ADR 0022 L32.* Worker jobs count inside C (PF-4: 4.0 / 9.6 / 27.8 core-ms; sums
    23.0 / 47.1 / 110.3 [DERIVED ADR 0022]); the real-time thread is outside C, bounded by AU-2,
    which the MID and HIGH estimates exceed (a known risk; B-AUD-CPU decides in M6).
23. **Default window shape.** L5 lists the default window as a 96 m radius from 05; 05 §4.6 uses
    96 m as the side of a square window (±48 m) (ACCEPTANCE §7 item 18; ADR 0007 §4).
    *Settled: ADR 0020 §12; ADR 0022 L31.* A square of side 96 m (±48 m), per 05 §4.6.
24. **Default segment size vs O13.** L17 makes 128 MiB the default GPU pool segment, while
    ADR 0011's status line and §7 state O13's in-force default as segments that request the
    adapter's `max_storage_buffer_binding_size`.
    *Settled: ADR 0022 L33.* O13's default stands; 128 MiB is the segment size only on adapters
    that report wgpu's default (lavapipe, WebGPU conformance), a path CI tests.

Found while writing ADR 0021 (open):

25. **Ids outside the presentation delta.** ADR 0020 §8 keeps `BrickId`s and generations behind
    `PresentationDelta`'s accessor for `vx-epoch`, enforced by a source scan, but `vx-voxel`'s
    public GPU and disk forms also carry them: `ChunkEntry::value()` (also through
    `VoxelGridView::entry`), `ChunkNode::brick_ids()` through `VoxelWorld::chunk_node()`, and the
    bytes of `VoxelWorld::chunk_blob()`, which the scan does not cover
    (`crates/vx-voxel/README.md`, Limitations; ADR 0021 Follow-ups). Whether to close these paths
    before simulation crates exist (M2) is ADR 0020's question.
26. **Default sun angular radius** (ADR 0023 §6 item 1). Chosen at the first full AD-8 review
    (M5 exit) from a sweep of 1×, 2×, 4× and 8× the physical radius.
27. **Depth-of-field method and its placement around TAAU** (ADR 0023 §5). Decided in M5 by
    lavapipe quality runs against the path-traced thin-lens reference.
28. **O14 vegetation** (ADR 0023 §9). Voxel-only until B-VEG decides.
29. **Is a mount in scope?** (ADR 0023 §12 item 11). The owner's decision.
30. **Is the city populated?** (ADR 0023 §12 item 2). The owner's decision, costed against GM-2
    and PF-4's navigation and animation row.
31. **The game's name** (ADR 0023, Open items; ADR 0024 §2). The owner's to give; AD-7 (ii)'s
    denylist checks it.

## Known corrections to SYNTHESIS

SYNTHESIS.md carries an "Errata" note that points to this table and to ADR 0019 (L30); its body
is not rewritten.

| Where | SYN says | Sources say |
|---|---|---|
| §6 | numbering "continues after the existing `docs/adr/0001-dependency-compile-time.md`" | no such ADR; the compile-time record is benchmark B-0001 (`docs/benchmarks/0001-dependency-compile-time.md`); ADR 0001 is the adoption ADR (R5) |
| D7 | "winit (150 crates [MEAS c-eng E5])" | 150 is wgpu (trimmed) + glam + winit on Linux; winit 0.30 alone is 83 crates [MEAS B-0001, c-eng X4] |
| §2.3 | cold start 27–61 s "[MEAS r05]" | 05 §4.7 is an [ESTIMATE] computed from measured generation rates |
| D31 | "a statistical surface model is used … Its proxy bias is +17%" | +17% (median) is the inertia-matched box proxy's f₁ bias for fragments [MEAS c-aud §2.2], not a property of the statistical surface model |
| §4.1 rule 1 | dependencies only on lower layers | the §4.2 table has intra-layer edges (open question 14); ADR 0019 L3: allowed if the crate graph stays acyclic and each edge is listed in ARCHITECTURE.md |
| §2.7 | "01 N4 proposes a dual-grid trilinear surface" | the dual-grid trilinear iso-surface is 02 N4; 01 N4 is the opt-in SDF-residual edit plane (ADR 0005 §4) |
| §6 M1 gate 5 | "(5) Contracts frozen: ADR 0005 voxel format (D11); 0006 `BrickId`, copy-on-write and epochs (D10, D12); 0007 `LodPolicy` and focus points (D20, D2)." | the gate also freezes ADR 0020 and ADR 0021, the `vx-voxel` and `vx-epoch` contract details: both are in force for M1 and become Accepted at the freeze (their headers) |
| §2.1 "New measurement" table | "site aerial 25 m, primary eff" | the prototype clamps the eye to y = 511, 299 voxels (7.5 m) above the top of the ground voxel in W1; ADR 0008's table reads "aerial 7.5 m" (ADR 0026 L45; `crates/vx-fixtures/src/views.rs`) |
| §3.2 B-REP-1 row, Metrics | "VRAM at the LOD0 window" | ring 0 of `ClipmapRings` for each tier preset around the eye (ADR 0007), not the simulation window (ADR 0026 L44); B-0009 Table 3 measures it as resident bytes per column |
| §3.2 B-REP-1 row, Compares | "B8P bytes (with optional aids) vs 02's format" | moot: ADR 0005 rejected 02's record as the base record (≈ 230 B per brick [EST r02]); B-0009 does not compare it ("Not measured") |
| §6 M1 gate 2 | "Every traversal mode matches T1 with 0 hit mismatches on 2²⁰ rays per view" | every traversal mode equals mode V exactly, the reference of ADR 0020 §11 (ADR 0026 L51); it passes on the four M1 fixtures [MEAS B-0007] |
| §3.1 W-CITY | "on terrain"; "≈ 0.80 G (G) voxels [ESTIMATE: 64 × 12.49 M]" | 0.80 G counts the buildings only (64 × 12,487,008 = 799,168,512); the M1 fixture stands on flat ground with streets and has 7,835,758,530 non-empty voxels (`crates/vx-fixtures/records/fixture_stats-w-city.json`) |
| §6 M0 gate 3 | "(3) The `vx-jobs` ordered-combine test gives 1 bit pattern over 1,000 runs with 1–7 workers and schedule fuzzing." | add "equal to the sequential reference, with work actually run in parallel": the old wording passes a repeatable wrong order and a job system that runs nothing in parallel [MEAS B-0004 Table 7] (ADR 0026 L49) |
| §4.2 `vx-raycast` row | deps "vx-core, vx-voxel" | deps vx-core, vx-voxel, vx-jobs; dev-dependencies vx-bench, vx-fixtures, vx-lod (ADR 0026 L50) |
| §4.2 (no row) | `vx-fixtures` is not listed | L3 test support: deps vx-core, vx-voxel, vx-jobs, vx-json; only dev-dependencies, examples, benches and tools may use it (ADR 0026 L50) |
| §5.4 World geometry and materials | "B-REP-LIT reconciles the four estimates (c-skep M2)." | B-REP-LIT (B-0011, three exterior scenes without ground) gives bytes per surface voxel, lower bounds for the same geometry (ADR 0028 L55), not bytes per column of a filled window, so it does not reconcile the four estimates; ADR 0027 (in preparation) re-derives the budgets from B-0009, with B-0011 as an input (ADR 0028 L52); ARCHITECTURE §8.3 |

## Known corrections to research reports

Research reports are not rewritten; corrections found later are listed here.

| Where | Report says | Sources say |
|---|---|---|
| 01 §4.2 Table A | values in parentheses printed as "KB" (per m²) | they are KiB per m²: terrain 2.94 B per surface voxel × 5.33 surface voxels per column × 1,600 columns per m² ÷ 1,024 = 24.5 (B-0009 "Method") |
| 02 §4.2 eff column | eff = mean steps ÷ util | computed from utilisations rounded to two decimals: T1 grazing 187.6 ÷ 0.91 = 206; B-0008 Table 6 gives 207.06 for the same view, with the utilisation printed to three decimals as 0.906 |
| 02 §4.2 view "aerial 25 m" | "aerial 25 m" | `trace_bench` clamps the eye to y = 511, 332 voxels (8.3 m) above the top of the ground voxel in its world W0 (W-TG) (ADR 0026 L45; `crates/vx-fixtures/src/views.rs`) |
| 05 §4.6 LOD 0 VRAM | 56 / 225 / 901 MB for LOW / MID / HIGH at 9.47 B per LOD 0 column | 9.47 B assumes N1 (hidden-brick deferral); 05 measured 16.9 B without N1. M1's store has no N1, and ring 0 measured 19.82–23.54 B per column on the W-TG family [MEAS B-0009 Table 3]; input to ADR 0027 |
| c-skep M2 "Settle" item 1 | "for example Sponza from KhronosGroup's glTF samples on GitHub" as a standard scene to voxelise | that copy's `metadata.json` lists `LicenseRef-CRYENGINE-Agreement` ("Cryengine Limited License Agreement"), which the lead's earlier ruling reads as not open (B-0011, "Sponza"), while ADR 0020's W-LIT follow-up asks for an openly licensed interior; Sponza is used only if the owner rules on its licence (ADR 0028 L53 (b); the evidence there) |

## Amendments to the SYN §6 roadmap

SYN §6's roadmap is amended by ADRs; the SYN body is not rewritten (its errata note points here).
The plan in force is ADR 0024 §22. Earlier changes to individual gates are in ADRs 0019, 0020 and
0022, which ADR 0024 §22 cites.

| Amendment | ADR |
|---|---|
| M3b "Playable building prototype" inserted after M3; depends on M1, M3 gates 1 and 3–6 and B-ATOM-1; owner playtest SB-16 | 0024 §19 |
| M4b "Explorable destructible sandbox" inserted; depends on M3b and M4; owner playtest SB-17 | 0024 §20 |
| M9 renamed "Flagship demo: cozy building-and-destruction sandbox" and redefined; adds SB-20 | 0024 §21 |
| M5 gains gates (5) to (10): GX-2 goldens of P5 and P7 post; ADR 0023's M5 items; GX-12 to GX-16 and AD-9, AD-11 to AD-13 on lavapipe; the PF-12 allocation and degradation order; GX-13 calibrated by B-LOD-POP; HM-7 on HP-1 and HP-6 | 0024 §22; 0023 |
| M1 gate 5 gains the freeze items F1–F8; M2 gains gate (6) (B-RES ring counts, the vista and residency ADR, AD-14's first run); M3 gains gate (6) (`HeroPath`, the HM-2 runner); M4 gains gates (9) and (10) (attribute planes across a checkpoint; L2 damage rates before commit); M6 gains gate (6) (the AU-3 additions); M7 gains gate (4) (the hero suite) | 0024 §22 |
| The non-gating M4b+ feature track and the owner review point RV-1 (not milestones); M9 gate 6 collects every M4b+ PL gate, the hero suite, HM-7, HM-6 and AD-14 | 0024 §18, §21, §22 |
| vx-test's FLIP port moves to M3 and its replay verification to M3b | 0024 §4, §22 |
| Track 6 (flagship demo); milestones for vx-space, vx-nav, vx-anim, vx-entity, vx-platform and for passes P5–P7 | 0024 §22 |
| M1 gate 4 is met by B-AADF-1's CPU counters (B-0008) plus ADR 0008 §3; B-AADF-1's timed part (core-ms of traversal, B's upkeep and A's repair, with a work-meter cap for A's repair) moves to M3 with B-ISA | 0026 L45 |

## Amendment requests to ADRs in preparation

Filed by ADRs 0023 and 0024 at revision 3 (2026-12-16; integration commit `f734640`); AR-17 by
ADR 0025 and AR-18 by ADR 0029. The text below, up to the answers, is section 12 of ADR 0024's
amendments file, which is not kept. It stands as filed by ADR 0024 revision 3 and ADR 0023
revision 4 (it names ADR 0021's revision 6, then in force), except the freeze table's rows F2, F4
and F5, which record ADR 0021 revision 7's answers; the answers of ADR 0021 revision 7 and of ADR
0025, and the requests AR-17 and AR-18, are at the end of this section.

ADR 0024 does not edit ADR 0021 (revision 6: in force for M1, revisable in place until the M1
freeze) and does not write ADR 0025 (its number is reserved for the vx-material schema ADR, in
preparation). What ADR 0024 needs from them is requested here, each with its deadline. A request to
ADR 0021 due after the M1 freeze is met by a superseding ADR, as ADR 0021 §3 rule 2 requires. ADR
0024 §22 lists the M1 freeze items, always written "freeze item Fn". Extension tables are preferred,
so that M1 is not delayed; an item that cannot be frozen in time is listed at M1 gate 5 as a
versioned extension with its owner. ADR 0023 revision 4 (2026-12-16) filed AR-13 to AR-16: three
requests to ADR 0025 and one to ADR 0027 (resident and VRAM budgets re-derived from B-0009, in
preparation; it restates ACCEPTANCE ME-3).

| Request | To | What | Deadline |
|---|---|---|---|
| AR-01 | ADR 0021 | freeze item F2: an `EventKind` id for `BuildFx` stream records (ADR 0024 §8.1); payload versioned | id at M1 gate 5; payload by M3b |
| AR-02 | ADR 0021 | freeze item F4: an epoch part for environment state (`SunState`, `WeatherState`), later-wins, per ADR 0021 §3's rule for weather; raises the format number | id before the M1 freeze; layout by M4b (after the M1 freeze through a superseding ADR, ADR 0021 §3 rule 2) |
| AR-03 | ADR 0021 | freeze item F5: an epoch part for attribute-plane deltas (soot, age, wetness, wear, reserved growth), keyed, later-wins | id before the M1 freeze; layout by M4 (after the M1 freeze through a superseding ADR, ADR 0021 §3 rule 2) |
| AR-04 | ADR 0021 | a reset and line path for player replay (restore-after, fork; ADR 0024 §14.1), adding the line field of ADR 0021 §6 rule 8 | before the M4b+ track's item 14 (earlier than M7) |
| AR-05 | ADR 0021 | state that §7.3's interpolation factor α is the presentation clock of t = (N − 1 + α) ÷ 60 used for cosmetic seeds (ADR 0024 §8.1) | before the M1 freeze |
| AR-06 | ADR 0025 | freeze item F1: `phys_class: u16` per `MaterialId` (CPU table) | M1 gate 5 |
| AR-07 | ADR 0025 | freeze item F3: the `Masonry` fracture pattern value, reserved | M1 gate 5 |
| AR-08 | ADR 0025 | freeze item F6: a versioned extension-table mechanism for material data (id, version, a hash folded into `build_rules_hash` or the material hash) | M1 gate 5 |
| AR-09 | ADR 0025 (with ADR 0015) | freeze item F7: porosity, wetting and drying rates, `ivy_host`, fuel moisture response, char conversion table | an extension by the M4b+ track |
| AR-10 | ADR 0025 (with ADR 0016) | freeze item F8: `debris_class`, sway, wetness and soot response, flowering, acoustic roughness and friction | extensions by the M4b+ track, M5 and M6 |
| AR-11 | ADR 0025 | the attribute-plane block layout and the age saturation sweep (ME-6; freeze item F5's layout) | by M4 |
| AR-12 | ADR 0025 | `MaterialId` bands and order, tint variants sharing one `phys_class`, at most 4 materials per brick (ADR 0023 §7, §8) | M1 gate 5 |
| AR-13 | ADR 0025 | `albedo_var` defined as a LOD0 amplitude (no byte change); its behaviour at LOD k is the M5 render ADR's (ADR 0023 §7) | M1 gate 5 |
| AR-14 | ADR 0025 | freeze item F8's M5 extension adds foliage transmission (tint, strength) and its candidate chroma ramp, the dynamic snow channel's cover response by facing and a switchable-emitter flag for window glass and lanterns (ADR 0023 §6 items 11 and 19, §7.1, §10) | by M5 |
| AR-15 | ADR 0025 | AR-12's order rule also accepts a declared order among the tint variants of one family, needed only if B-LOD-MAT adopts a leaf-tint order (ADR 0023 §8 item 4); no renumbering | M1 gate 5 |
| AR-16 | ADR 0027 (in preparation) with ACCEPTANCE ME-3 | state whether ME-3's 16 B per 2.5 cm column includes vegetation; report a forested case (solid crowns and voxel leaf cards at 50 and 200 trees per hectare) beside B-REP-LIT without gating M1 (ADR 0023 Open items 13) | before B-VEG (M5) |

Freeze items (ADR 0024 §22):

| Item | Field | Frozen at M1, or extension | Owning ADR | Requests |
|---|---|---|---|---|
| F1 | `phys_class: u16` per `MaterialId` | frozen | ADR 0025 | AR-06 |
| F2 | `EventKind` id for `BuildFx` records; payload versioned | id frozen: 0x0100 in the event part `0x41` (ADR 0021 revision 7, §3); payload by M3b | ADR 0021 | AR-01 (accepted) |
| F3 | `Masonry` fracture pattern value | frozen (reserved) | ADR 0025 | AR-07 |
| F4 | environment epoch part (`SunState`, `WeatherState`), later-wins | id frozen: part tag `0x45` (ADR 0021 revision 7, §3); layout by M4b (after the M1 freeze through a superseding ADR, ADR 0021 §3 rule 2), with its own layout version | ADR 0021 | AR-02 (accepted with one change: a layout version, not a format number) |
| F5 | attribute-plane delta part; plane block layout | id frozen: part tag `0x50` (ADR 0021 revision 7, §3); layout by M4 (after the M1 freeze through a superseding ADR, ADR 0021 §3 rule 2) | ADR 0021, ADR 0025 | AR-03 (accepted), AR-11 |
| F6 | versioned extension-table mechanism | frozen | ADR 0025 | AR-08 |
| F7 | simulation extension fields | extension by the M4b+ track | ADR 0025, ADR 0015 | AR-09 |
| F8 | presentation and audio extension fields | extensions on the M4b+ track, at M5 and at M6 | ADR 0025, ADR 0016 | AR-10, AR-14 |

AR-04, AR-05, AR-12, AR-13, AR-15 and AR-16 are not freeze items. If ADR 0021's owner declines a
request, ADR 0024's dependent decision (the sub-features of §23.2 that cite it) is revised in a new
revision of ADR 0024 before the deadline; nothing is assumed accepted.

**Answers from ADR 0021 revision 7** (2026-12-16; commit `3b6f844`, independent review
`776246e`). ADR 0021 decides AR-01 to AR-05 in its own text: §3 ("Reserved at the M1 freeze"),
§6 rule 8, §7.3 and Q15. None is declined, so ADR 0024 needs no revision for them.

- **AR-01: accepted.** `EventKind` is a `u16`; 0 is never a kind; 0x0001–0x00FF are ADR 0016
  §1's simulation events (assigned at M4 with the audio events' layout) and 0x0100–0x01FF
  construction and presentation records. `BuildFx` is **0x0100**, frozen now
  (`vx_epoch::reserved::EVENT_KIND_BUILD_FX`). Every event record carries its kind and a payload
  version, so a change of `BuildFx`'s fields raises that version, never the id. The event part's
  tag is `0x41`; its layout, with `BuildFx` records, comes by M3b. `BuildFx` records are stream
  records, which a merge concatenates and never drops or deduplicates; images carry none.
- **AR-02: accepted with one change.** The environment part (`SunState`, `WeatherState`,
  later-wins; ADR 0021 §3's weather rule) has the tag `0x45`, frozen now; its layout comes by M4b
  through a superseding ADR. It does not raise the format number: every later part is framed
  with its own layout version (ADR 0021 §10.2 item 5), so no M1 stream or digest changes.
- **AR-03: accepted.** The attribute-plane part has the tag `0x50`, frozen now: deltas keyed per
  (plane, brick key), later-wins. Its layout ADR (by M4, with AR-11) states how plane deltas
  compose with the voxel part's lifetimes, their bytes per tick and the retention re-size.
- **AR-04: accepted with a clarification.** The line is a property of the log and of
  publication, never of an epoch's bytes or digest, so the frozen format needs nothing for it.
  The superseding ADR of the first reset path (M2's snapshot load, or player replay if it comes
  first; at the latest before the M4b+ track's item 14) adds the line, the `Reset` outcome and
  the producer reset. Consumers never merge epochs of two lines (ADR 0021 §6 rule 8, §12
  item 13).
- **AR-05: accepted.** α is the presentation clock: t = (N − 1 + α) / 60 s, where N is the shown
  transition's `to`. Slow motion and replay scale the rate at which α advances. α and t never
  reach the simulation, an epoch, a digest, a work meter or a hash lane (ADR 0021 §7.3).

**Answers from ADR 0025** (2026-12-16; revision 2 `bf24791`, revision 3 `ec21d2c`; Proposed until
M1 gate 5's independent verification). ADR 0025 decides AR-06 to AR-15 in its own text (§16 and
the rules it names). None is declined, so no dependent decision of ADR 0023 or ADR 0024 is
revised for a decline; ADR 0025's Follow-ups list pointer updates for their owners' next
revisions. F1, F3 and F6 are frozen at M1 gate 5 by ADR 0025 (Proposed); F5's layout part, F7 and
F8 are extensions with the owners that ADR 0025 §8 and §14 name. ADR 0029 records the lead's
rulings on ADR 0025's open items 1, 3, 4 and 5 and part of item 2 (L56–L60).

- **AR-06: accepted.** Every registered `MaterialId` has one `PhysClassId` (u16) in its `registry`
  row (table 0x0001), the classes are declared in `classes` (0x0002), and physics, pair and
  acoustic tables are keyed by class, so tint variants share them (rules 7–12, 33, 42).
- **AR-07: accepted.** `FracturePattern` is a `u8`: 0–4 as in 03 §6.2, 5 `Masonry`, reserved and
  invalid in every row until the masonry ADR gives its semantics (rules 13, 14).
- **AR-08: accepted with a stated change.** Tables are versioned (`TableId` u16, version u16) with
  canonical bytes and XXH64 hashes. Simulation (S) and rule (R) tables fold into `material_hash`;
  R tables, the inputs of realisation or generation, also fold into `build_rules_hash` and are
  fixed per session; presentation (P) tables fold into a third hash, `material_view_hash`, so a
  look change never changes a simulation hash (AD-3) (§5, §6).
- **AR-09: accepted with a stated change.** Table ids 0x0020–0x002F are reserved, with an owner
  and a deadline per field, each by the M4b+ track: porosity and the wetting and drying rates
  (the weather, time of day and wetness ADR; M4b entry), the fuel moisture response (ADR 0015's
  amendment; M4), the char conversion table (ADR 0015's M4 revision; M4) and `ivy_host`, an R
  table (ADR 0024's owner; before static ivy, 9c's first cut, on the M4b+ track). The owners'
  ADRs give the layouts and amend ADR 0025 (rules 38, 40).
- **AR-10: accepted with a stated change.** Table ids 0x0030–0x003F are reserved, with an owner
  and a deadline per field (rule 41). Acoustic roughness is a simulation table (ADR 0016's M6
  revision), and friction is not a field of its own: physics and audio share one contact μ, as
  they share e(v) (rule 39).
- **AR-11: accepted with a stated change.** An "Attribute planes" ADR amending ADR 0025 decides
  the plane block layout and the age sweep by M4 entry, verified by M4 gate (9), together with
  the superseding ADR that gives F5's part `0x50` its layout. The lead commissions it at the M3
  exit (ADR 0029 L60; rule 64); AR-18 below asks ADR 0024 for its §24 row.
- **AR-12: accepted.** The bands are ordered (finishes 1–4,095, pieces and bulk materials
  4,096–61,439, joint fillers 61,440–65,535), every registered id declares its band's role,
  declared `covers` and `separates` pairs order ids inside a band, tint variants share one
  `phys_class`, and at most 4 materials per brick is a content rule of the default presets, never
  a codec limit (rules 3–6, 9, 37, 60, 62).
- **AR-13: accepted.** `albedo_var` is the amplitude of a LOD 0 voxel's albedo offset; its mapping
  and its amplitude at LOD k are the M5 render ADR's; no byte changes (rule 63).
- **AR-14: accepted.** Its fields are P tables in the F8 range, due at M5, with their owners named;
  `flags` bit 7 stays reserved (rule 41).
- **AR-15: accepted.** A family may declare `before(a, b)` pairs, which `material_lint` checks; no
  id is renumbered (rules 37, 61).

New request filed by ADR 0025 (revision 2; its figures are revision 3's; its §16; not a freeze
item):

| Request | To | What | Deadline |
|---|---|---|---|
| AR-17 | ADR 0027 (in preparation) | include ADR 0025 §9's figures in the budgets: the 128 KiB `phys_class` lookup per set snapshot, the snapshot history's bound (at most 195 snapshots, 131 in its entries after a publication and 64 in its stash: 25,559,040 B of lookups), the class indices and the GPU render table's two candidates (2 MiB dense, or 131,072 + 32n B); the dense-or-indexed choice stays M3's | M1 exit |

If ADR 0027 declines AR-17, the figures stay unbudgeted and STATUS lists them; the M3 render-table
decision then budgets the render table, and `vx-sim`'s stage 0 (M3b) the lookups and the history,
against ARCHITECTURE §8.3's reserves (ADR 0025 header).

New request filed by ADR 0029 (L60; not a freeze item). ADR 0024 is under independent
verification, so its body is not edited; the request is for its next revision:

| Request | To | What | Deadline |
|---|---|---|---|
| AR-18 | ADR 0024 | add to §24 a row for the "Attribute planes" ADR (ADR 0025 rule 64): the attribute-plane block layout and the age saturation sweep, written with the superseding ADR that gives ADR 0021's part `0x50` its layout; commissioned by the lead at the M3 exit (ADR 0029 L60); deadline M4 entry, verified by M4 gate (9); it blocks 3c, 3d, 3e, 3f, 9e, 16a and 16b, the sub-features of §23.2 that use the planes | ADR 0024's next revision |
