# Plan map: the current milestone plan and the building prototype's dependencies

- **Purpose:** input for ADR 0024 (flagship demo scope, playable building prototype milestone,
  milestone plan update). This file maps; it does not decide. Recommendations are marked as such.
- **Repository state read:** `/home/user/voxel-game-engine`, commit `31278969a324` ("AGENTS.md:
  record the owner's flagship demo scope; progress board milestone states"), 2026-12-16;
  re-checked at `ffdd4b83aafd`. The six commits in between change only `AGENTS.md` and
  `.cargo/config.toml` (owner's test machine, Windows builds, art direction and world reference);
  every count in this file was re-run at `ffdd4b8` with identical results. Nothing in the
  repository was edited.
- **Owner instruction (2026-12-16, verbatim in AGENTS.md §1 "Flagship demo"):** cozy
  building-and-destruction sandbox; gridless sketch building (walls, paths, towers; engine adds
  bricks, doors, roofs, supports; no failure states); our own visual identity; everything built is
  destructible with physics-driven collapse and persistent rubble; third person with an animated
  character, plus a top-down builder view, a free camera and first-person; "the player can walk
  through what they build and explore a city at human scale (doors, paths and streets sized for
  the character)"; "A playable building prototype milestone comes as early as practical, after the
  GPU renderer."
- **Related owner facts now in AGENTS.md (at `ffdd4b8`):** look = Tiny Glade-style; world
  reference = Elden Ring ("a vast open world with castles and amazing landscapes (grand vistas,
  ruins, dramatic terrain)"); scale = human scale, "walkable and explorable in third person,
  including through a city", style must hold "at eye level, from the builder view and across long
  vistas" (AGENTS.md §1). The owner's test machine is the only real hardware: Windows 11, RTX 4080
  16 GB, i7-13700K, Intel UHD iGPU, 32 GB RAM; "Runs on it are owner runs: agents prepare scripts
  and checklists, and the owner runs them"; the owner builds from source with
  `rust-toolchain.toml`; the workspace must keep building on Windows, checked here with
  `cargo check --workspace --all-targets --target x86_64-pc-windows-gnu` (AGENTS.md §3).

**Evidence tags used here.** `[READ path §x]` a fact read from that file. `[MEAS plan-map]` a
count or probe run for this map; the command is in §5 and was run on the agent container (4-core
Xeon, 15 GB RAM, Ubuntu 24.04.5, no GPU; AGENTS.md §3) on 2026-12-16. `[DERIVED plan-map]`
arithmetic done here from tagged inputs, shown inline. `[EST rNN]` / `[MEAS B-0001]` /
`[MEAS c-xxx]` are quoted from the repository's sources with their original tags. `[draft]` means
the scratch draft of ADR 0021 (`<scratch>/adr0021/draft-B.md`),
which is **not** in the repository and is not authoritative. Nothing here is a benchmark result.

---

## 0. Key findings

1. **The canonical milestone plan is SYNTHESIS §6**, adopted whole by ADR 0001 decision 1
   ("the roadmap M0–M9 of SYN §6 are adopted") [READ docs/adr/0001 l.43]. Its body is frozen
   ("kept as synthesised and is not rewritten", errata note) [READ docs/research/SYNTHESIS.md
   l.7–11]; corrections live in `docs/adr/README.md` "Known corrections to SYNTHESIS" and in the
   lead rulings ADR 0019 / 0022. There is no separate living roadmap file: the milestone
   assignments are spread over ARCHITECTURE §3 (milestone column), ACCEPTANCE gate columns, every
   ADR's gates, the ADR README index, STATUS.md and `tools/progress/milestones.json`.
2. **Renumbering M4–M9 is not safe.** M4–M9 are referenced **245 times as milestones in 22
   files** [MEAS plan-map]; 114 of those sit in documents whose bodies the process does not rewrite
   (89 in ADRs 0001–0019 and 0022, 25 in the frozen SYNTHESIS body). The same tokens also occur 63 more times
   as non-milestone ids (29 goal ids `G-M4`…`G-M7`, 34 critique finding ids such as `c-gpu M5`,
   `c-skep M3`), plus one Apple "M4" chip, and `M10` is already a critique id (`c-gpu M10`, 9 times
   in living docs). **Recommendation:** give the new milestone a stable label that leaves M0–M9
   unchanged and collides with nothing; `M3b` has 0 occurrences in tracked text and is not matched
   by `\bM3\b` searches [MEAS plan-map] (other free candidates in §1.9).
3. **The earliest honest insertion point is directly after M3's exit**: M0 → M1 → M3 →
   prototype. The prototype does **not** need M2 (world/streaming/persistence) or M4
   (destruction) if it accepts limits labelled `// STUB:` and in STATUS.md: a fixed, fully
   resident M1 extent; no edit slicing (a deterministic per-stroke work cap instead); no save to
   disk; fixture-built terrain; no destruction or stability checks. M1's `VoxelWorld`
   (LOD 0 only, ≤ 2¹⁵ voxels = 819.2 m per axis [DERIVED plan-map from ADR 0020 §1, §4]) is
   sufficient for a diorama-sized sandbox.
4. **M3 as scoped is headless and lacks everything interactive.** Nothing in the plan assigns:
   window/surface/swapchain presentation (ADR 0011 is silent on it), `vx-platform` (winit; no
   milestone), an interactive `vxe` loop (M3 is `vxe --headless` only), camera controllers, a UI
   layer (frame pass P7 "post (AgX), UI" has no milestone; nor have P5 TAAU and P6), a procedural
   building crate, or a tick/command loop before `vx-sim` (M4). The prototype must add a
   **`vx-sim` stage 0** (T1 commands, T3 apply on `VoxelWorld`, T8 hashes, T9 epoch) pulled
   forward from M4; the plan already tolerates partial crates by milestone (`vxe` at M3 is
   headless only; `vx-render` at M3 predates its `vx-light` dependency at M5).
5. **Much of the prototype can start before M3 ends**: `vx-platform` depends only on `vx-core`;
   the building generator, `vx-sim` stage 0 and camera math depend only on M1's contracts and are
   fully testable headless here. lavapipe under Xvfb exposes presentable xcb/xlib surfaces with
   FIFO, MAILBOX, IMMEDIATE and FIFO_RELAXED present modes [MEAS plan-map], so windowed
   presentation can be smoke-tested for correctness here; interactive frame rates, input latency
   and "feel" cannot. The playable verdict will come from **owner runs on Windows** (RTX 4080;
   AGENTS.md §3; ADR 0022 L40): the prototype must build and run on Windows, which can be
   compile-checked here (`x86_64-pc-windows-gnu` is installed [MEAS plan-map]) but not run, so
   agents deliver a run script and a checklist.
6. **The prototype can stay diorama-sized; the full demo cannot.** The owner's world is "vast",
   at human scale, with a walkable city and long vistas (AGENTS.md §1). One M1 extent is capped at
   819.2 m per axis and LOD 0 only, so the flagship demo needs M2 (vx-world streaming, clipmap
   LOD, vx-gen) and M5's atmosphere; the building generator's dimensions (doors, paths, streets)
   must be tied to the character's size from the start.
7. **The full flagship demo needs crates and decisions that no milestone owns today:**
   `vx-anim`, `vx-entity`, `vx-platform` (ARCHITECTURE §11 item 14), a character controller (no
   crate at all), camera modes, UI, the building generator, P5–P7, undo/re-edit semantics and the
   game-crate layer. M9's exit gate ("every criterion in ACCEPTANCE.md met on all three tiers…; the
   2AFC listening gate passes") [READ SYN §6] names none of the owner's demo features and depends
   on M8 hardware and humans, so the prototype must get its own, here-verifiable gate set.

---

## 1. The current plan

### 1.1 Where the canonical plan lives

| Source | Role | Can it be edited for a new milestone? |
|---|---|---|
| `docs/research/SYNTHESIS.md` §6 (l.918–945) | The roadmap table M0–M9: scope, exit gates, "Unblocks", critical path | Body: no ("kept as synthesised and is not rewritten", l.7–11). The errata note at l.7–11 can be extended (it already points to ADR README, ADR 0019, ADR 0022) |
| `docs/adr/0001-…` decision 1 (l.43) | Adopts "the roadmap M0–M9 of SYN §6" | Status line only, via a superseding or partially superseding ADR (README "How to supersede", steps 1–3). Precedent for partial supersession: ADR 0019's status "superseded in part by 0022" |
| `docs/adr/README.md` | Index with a "Milestone gate" column; "Known corrections to SYNTHESIS" (§6's ADR-numbering error is already listed there) | Yes (living index) |
| `docs/ARCHITECTURE.md` header l.4–6, §3 crate table "Milestone" column, §10, §11 item 14 | Restates the roadmap adoption; assigns crates to milestones | Yes (living; changes need an ADR, header l.7) |
| `docs/ACCEPTANCE.md` "Gate" columns | Names the milestone gate that checks each criterion | Yes (thresholds need an ADR, header l.3–4) |
| `docs/STATUS.md` | Current phase and crate states | Yes (every agent updates it) |
| `tools/progress/milestones.json` | Hand-maintained milestone ids, names, states for the progress board | Yes; `progress.py` renders the array in order and does not hard-code ids [READ tools/progress/progress.py l.208–224] |

**Answer:** the canonical plan is SYN §6 as adopted by ADR 0001, read through the ADR README
corrections and the L-rulings (ADR 0019, 0022). A new milestone therefore needs a new ADR (0024)
that amends ADR 0001's roadmap adoption in part, plus "apply" edits to the living documents, the
same pattern used for ADR 0022 (commit `3758cb4` "Docs: apply ADR 0022 across ACCEPTANCE,
ARCHITECTURE, ADRs and STATUS").

### 1.2 M0–M9 as adopted [READ SYN §6 l.930–945; states from milestones.json and STATUS.md at `3127896`]

| Id | SYN name (board name if different) | Scope | Exit gates (abridged) | Unblocks | State |
|---|---|---|---|---|---|
| M0 | Foundations | vx-core, vx-json, vx-reflect, vx-trace, vx-image, vx-wav, vx-jobs, vx-bench | (1) workspace test + clippy; (2) dmath/RNG/hash goldens exact across x86-64-v3 and AVX-512; (3) vx-jobs ordered combine 1 bit pattern over 1,000 runs, 1–7 workers, fuzzing; (4) icount record with LL pins; (5) CAL-1 VM half; (6) ADRs 0002–0004 | M1 | in progress: 4 of 8 crates reviewed and merged; gates 2–5 not run [READ STATUS.md] |
| M1 | Voxel contract and CPU twin | vx-voxel, vx-lod, vx-epoch, vx-raycast; W-TG, W-CITY, W-RUB generators as fixtures (vx-material schema frozen here too, SYN §4.3) | (1) 0 mismatches vs dense reference over 10⁶ EditOps; (2) every traversal mode = T1 on 2²⁰ rays/view; (3) B-REP-1, B-REP-LIT, B-FMT-1; (4) B-AADF-1 + ADR 0008; (5) contracts frozen (ADRs 0005–0007; plus 0020, 0021 per ADR 0020 header) | M2, M3, M4, M6 | in progress: stage A (vx-voxel, vx-lod) against ADR 0020 rev 5; ADR 0021 being drafted |
| M2 | World, persistence, generation | vx-io, vx-gen, vx-world | (1) generator determinism; (2) B-STR-2, B-GEN-X + ADR 0009 (O3); (3) B-PERSIST-1 100/100; (4) B-COW-1, B-RES; (5) ADR 0010 + DE-2 meters | M4, M7 | not started |
| M3 | GPU path on lavapipe | vx-gpu, vx-render (P0–P4, direct sun, debug views), `vxe --headless` | (1) B-ORACLE-1; (2) B-ISA; (3) B-GOLD-1+ SC1–SC5; (4) B-ARCH-3; (5) ADR 0011. Also first run of B-ATOM-1 ("it needs the GPU upload path", ADR 0019 L4) | M5, M8 | not started |
| M4 | Destruction ("Destruction and physics") | vx-struct, vx-rigid, vx-fields, vx-sim | B-CONN-1; B-ST-1/5/6 (O4, ADR 0012); B-RB-1..3, B-CCD-1; B-DET-2 DS1–DS10; PH-1 = 0 over 10⁵ ticks; B-TICK; B-BAKE+ (O10); B-MM-1, B-FL-1 (O12, ADR 0013) | M7, M9 | not started |
| M5 | Lighting ("Lighting and atmosphere") | vx-light | furnace/energy ≤ 5%; GX-5 frame counts; B-L5/L8/L14 (O8, O9); B-HIST-1, B-SMOOTH (O6, O7) | M8, M9 | not started |
| M6 | Audio ("Physically based audio"), parallel from M1 | vx-audio* and vx-audio-qa | B-AUD-OBJ; B-AUD-CPU; WAVs under docs/audio; patent review; recording programme started | M9 | not started (owner recordings needed for B-2AFC) |
| M7 | Tooling and agents ("AI-native tooling") | vx-ctl, vxctl, vx-mcp, vx-test scenario runner | VXP JSONL replay of DS4; hash-lane bisection; CI with work meters | M9 | not started |
| M8 | Real-GPU campaign (deferred; hardware) | one PC per tier | CAL-1 hardware half; B1, B2-INS, B-ROOF, B-L6, B-BODY-1, B-BIND, B6, B-L15+; PF-1..5, ME-1/2; tier-preset ADR | M9 | blocked: "needs real hardware (owner)"; ADR 0022 L40 |
| M9 | Integration and flagship demo ("Flagship demo: building-and-destruction sandbox") | "the game crate and demo world" | Every ACCEPTANCE criterion met on all three tiers with records; STATUS complete; 2AFC passes | — | not started; board note "ADR 0024 in preparation" |

**Critical path** [READ SYN §6 l.943]: M0 → M1 → M2 → M4 → M9, with M3 → M5 → M8 alongside.
SYN adds that O3 (B-STR-2, early in M2) is the item most likely to move the schedule (l.945).

Dependency graph implied by "Unblocks" (edges point to the milestone unblocked):

```
M0 -> M1 -> M2 -> M4 -> M9
       |     \-> M7 ---^
       |-> M3 -> M5 -> M8 -> M9
       |     \-------> M8
       |-> M4 (also from M2)
       \-> M6 -----------> M9
M4 -> M7;  M5 -> M9
```

Name drift: the board names M4–M7 and M9 differently from SYN (table above); harmless, but
ADR 0024 should fix one name per milestone.

### 1.3 Errata and rulings that change how §6 is read

- SYN §6's sentence "ADR numbering continues after the existing
  `docs/adr/0001-dependency-compile-time.md`" is wrong; listed in ADR README "Known corrections"
  (first row) and ADR 0001 Context.
- ADR 0019 L4 adds benchmarks with the milestone of their first run: B-COMP-2 (M0), B-ID-1 (M1),
  B-ATOM-1 (M3), B-FAR-DET-1 (M2), B-L4+ (M5); ADR 0022 L38 adds B-L7 (M5).
- ADR 0019 L26 assigns goals without criteria to milestones: G-D4 and G-D8 (construction
  throughput) to M4; G-G6 and the GX-3/GX-6 τ values to M5.
- ADR 0019 L27 defers LOW-iGPU to M8; L28 defers the lighting single-algorithm choice to the start
  of M5; ADR 0022 L35 defers N_L2 to B-ST-5 (M4); L40 records that the owner will test on a real
  GPU later ("M8 depends on that").
- ADR 0020 (Proposed, in force for M1) moves several items explicitly to later milestones:
  admission/slicing and LOD > 0 storage to `vx-world` (M2); `GpuDelta` and the
  visibility-buffer packing to M3; `FragmentSelection`, `ExtractFragment`, `BakeFragment` to M4;
  tier presets to the M8 ADR; clipmap-ring traversal "comes with M2 and M3" [READ ADR 0020 header,
  §4, §7, §11 l.529].
- Minor inconsistency: B-ATOM-1 is defined on DS4 and B-FRAME-1 (ADR 0006 Verification), which
  need M4's destruction, but first runs in M3 (ADR 0019 L4). The ADR 0021 draft resolves this by
  running it in M3 "on scripted geometry-only edits" [draft §8]. Either way M3 must contain the
  edit → epoch → GPU upload path, which the prototype needs.

### 1.4 ARCHITECTURE.md: goal map, layering, crate table

- **Goal map** is ARCHITECTURE **§1** "Goals → design" (the task text calls it §2; §2 is
  "Layers"). Demo-relevant rows: G-D8 construction = `EditOp::Fill` through the admission path,
  crates vx-voxel/vx-world, throughput TODO; G-M2 animated characters = bone fragments (06) and
  OBB proxies (D17), crates vx-anim/vx-render, criterion GM-2; G-M3 persistent worlds = seed +
  journal + checkpoints, vx-io/vx-sim; G-D5 persistent rubble = N3 bake + snapshots, vx-struct,
  vx-io, vx-sim; G-M6 multiple genres = typed entity tables and scripts, vx-entity/vx-sim, GM-3.
  No row covers art direction (ADR 0023 in preparation), camera modes, UI or building tools.
- **Layering (§2, ADR 0003, ADR 0019 L3):** L0 foundations → L1 contracts and shared → L2
  simulation | L2 presentation → L3 edges/tools (`vx-platform`, `vx-ctl`, `vx-test`,
  `vx-audio-qa`, `vx-bench`) → L4 apps (`vxe`, `vxctl`, `vx-mcp`). Rules relevant to the demo:
  winit only in `vx-platform`, wgpu only in `vx-gpu`; `cargo test -p <simulation crate>` never
  compiles them (B-ARCH-3, EN-5); presentation depends on contracts, never on `vx-sim`; a
  crate-graph test keeps `vx-platform` and camera types out of simulation crates (ADR 0003
  Verification; ADR 0007 §3 "The render camera is not an input to `vx-sim`"). Game crates are not
  placed in ADR 0003's layers; report 06 puts `game_*` crates in L4 apps [READ r06 l.667].
- **Crate table (§3) milestone column** [READ ARCHITECTURE l.150–189]:

  | Milestone | Crates |
  |---|---|
  | M0 | vx-core, vx-json, vx-reflect, vx-trace, vx-image, vx-wav, vx-jobs, vx-bench |
  | M1 | vx-voxel, vx-lod, vx-epoch, vx-raycast, vx-material (schema only) |
  | M2 | vx-io, vx-gen, vx-world |
  | M3 | vx-gpu, vx-render, vxe (`--headless` only) |
  | M4 | vx-struct, vx-rigid, vx-fields, vx-sim ("— (M4 scope)" in the track column) |
  | M5 | vx-light |
  | M6 | vx-audio-synth, vx-audio-prop, vx-audio-out, vx-audio, vx-audio-qa |
  | M7 | vx-ctl, vx-test, vxctl, vx-mcp |
  | **none** | **vx-space, vx-nav, vx-anim, vx-entity, vx-platform** (§11 item 14: "Crates without a track or milestone in SYN"; "vx-sim and vxe appear only through M4 and M3 scope") |

- **Implicit dependencies of the unassigned crates** (from §3's "Workspace deps" column), which
  make them de facto earlier than "no milestone":
  - `vx-sim` (M4) depends on vx-nav, vx-anim and vx-entity, so M4 needs at least stubs of all three.
  - `vx-audio-prop` (M6) depends on vx-space, so M6 needs vx-space.
  - `vx-nav` depends on vx-space.
  - `vxe` depends on vx-platform (and on vx-sim, vx-audio, vx-ctl), yet exists at M3 as
    `--headless`: the plan already builds crates with a subset of their table edges.
  - `vx-render` (M3) depends on vx-light (M5): same pattern.
- vx-material: only the schema has a milestone (M1). The table's render part is needed by M3's P4
  ("resolve and materials"); physics and acoustic parts by M4 and M6.
- Stale cell: ARCHITECTURE §3 says the 8 foundation crates are skeletons ("checked 2026-12-15");
  STATUS.md now lists 4 as done. STATUS.md says "ADRs 0001–0022 are in `docs/adr/`", but 0021 is
  not in the directory (0001–0020, 0022 are).

### 1.5 ACCEPTANCE.md: GM criteria and every milestone reference

GM criteria [READ ACCEPTANCE §4.8 l.427–441]: GM-1 navigation (B-NAV-1/2 on DS1 in W-CITY; Here P),
GM-2 "100 animated voxel characters, GPU ms ≤ 1.5 ms on MID" (B-ANIM-1; Here N), GM-3 genre
templates "each a game crate plus data: engine-crate changes needed: 0; headless replay per
template" (Here Y). **None of the three has a milestone.** B-NAV-1/2 and B-ANIM-1 are SYN §3.2
priority-4 benchmarks with no milestone gate. §5 coverage: G-M2 "No CPU-side animation criterion";
G-D8 "no fill or construction throughput criterion" (TODO, assigned to M4 by ADR 0019 L26).

Milestone references in ACCEPTANCE by criterion [MEAS plan-map; line numbers at `3127896`]:

| Milestone | Criteria whose gate names it | Prose-only references (lines) |
|---|---|---|
| M0 | DT-9, EN-3 | l.109, 113, 533, 680 |
| M1 | GX-1 ("M1 gate 2") | — |
| M2 | ST-5, ST-6, DE-2, DT-10 | — |
| M3 | PF-10, GX-1, GX-2, AI-2 (`vxe --headless`), EN-5 | — |
| M4 | PF-9, DE-5, DE-8, PH-1, PH-5, PH-8, DT-1 | l.573, 577, 638, 667 |
| M5 | GX-5, GX-8, GX-11 | l.381, 386, 563, 568, 634, 668 |
| M6 | AU-1, AU-4, AU-5, AU-8, AU-9 | l.468, 470, 472, 474, 476 |
| M7 | AI-7, AI-8 | l.425 |
| M8 | PF-1, PF-2, PF-3, PF-5, PF-11, PF-12, ME-1, ST-4, DE-1, GX-7 | l.46, 54, 93, 109, 562, 663, 670, 673 |
| M9 | AU-10 (B-2AFC) | — |
| none | GM-1, GM-2, GM-3 and the rest | — |

### 1.6 ADR milestone references [MEAS plan-map, classifier of §5; goal and critique ids excluded]

| ADR | Milestone tokens (count) | README "Milestone gate" column |
|---|---|---|
| 0001 | M0 4, M1 4, M8 1, M9 2 (incl. two "M0–M9" ranges) | M0 |
| 0002 | M0 2, M4 1 | M0 gates 2, 3, 6; B-DET-2, B-ORACLE-1 |
| 0003 | M0 1, M1 1, M3 1 | M0 gate 6; B-ARCH-3 (M3 gate 4) |
| 0004 | M0 3, M3 1, M7 1, M8 3 | M0 gates 4–6 |
| 0005 | M1 5, M8 1 | M1 gates 1, 3, 5 |
| 0006 | M1 5, M2 1 | M1 gate 5; M2 gate 4 |
| 0007 | M1 2 | M1 gate 5 |
| 0008 | M1 4, M3 2, M8 2 | M1 gate 4; M8 (B2-INS) |
| 0009 | M2 3 | M2 gate 2 |
| 0010 | M1 1, M2 1 (l.17's "an M4" is an Apple chip, excluded) | M2 gate 5 |
| 0011 | M3 2, M8 2 | M3 gate 5; M8 |
| 0012 | M4 7 | M4 gates 1, 2 |
| 0013 | M4 3, M8 1 | M4 gate 8 |
| 0014 | M5 12, M8 5 | M5 gates 1–4; M8 |
| 0015 | M4 6, M8 2 | M4 gates 3, 5, 7; M8 |
| 0016 | M1 1, M6 11, M9 1 ("required at M9": B-2AFC) | M6 gates 1–5; M9 (B-2AFC) |
| 0017 | M2 3, M7 1 | M2 gates 1, 3; M7 gate 1 |
| 0018 | M0 1, M7 1 | M0 gate 3; M7 gates 1–3 |
| 0019 | M0 3, M1 5, M2 3, M3 1, M4 1, M5 6, M6 2, M8 2 | M0 build gate (L20); benchmark milestones in L4 |
| 0020 | M1 36, M2 12, M3 8, M4 4, M8 2 | M1 gates 1–5 |
| 0022 | M4 1, M5 5, M6 6, M8 3 | M4 (B-ST-5); M5 (L38, B-L14); M6 gate 2; M8 (B-BIND) |
| README | M0 9, M1 12, M2 6, M3 3, M4 4, M5 9, M6 4, M7 2, M8 6, M9 1 | — |

No ADR mentions a window, surface, swapchain, camera controller, UI or building tool
[MEAS plan-map: grep in §5 returns only winit-layering, PresentMon and simulation-window hits].

### 1.7 Documents that would change for a new milestone

| # | Document | Change | Constraint |
|---|---|---|---|
| 1 | `docs/adr/0024-…` (new) | The decision: scope, label, position, gates, which crates move | AGENTS.md rule 5; README template |
| 2 | `docs/adr/0001-…` | Status line only: roadmap of SYN §6 amended in part by ADR 0024 | README "How to supersede" step 2 |
| 3 | `docs/research/SYNTHESIS.md` l.7–11 | Errata note: add ADR 0024 to the list of ADRs that govern | Body unchanged |
| 4 | `docs/adr/README.md` | Index rows (0024; 0021 and 0023 when they land); a roadmap-amendment note next to "Known corrections to SYNTHESIS"; maps if new D/O items arise | — |
| 5 | `docs/ARCHITECTURE.md` | Header l.4–6 (roadmap sentence); §1 rows (G-D8, G-M2; art direction; camera/UI); §2 diagram (new crates, game layer); §3 milestone column for vx-platform, vx-entity, vx-sim (stage 0), vxe (interactive), new crates, and the Tracks table; §10 index; §11 item 14 (settled in part) | Changes need an ADR (header l.7) |
| 6 | `docs/ACCEPTANCE.md` | New or re-gated criteria for the prototype (e.g. a building-session replay criterion); §5 coverage (G-D8, G-M2); §6 verifiability lists; Basis bullet (add ADR 0024) | Thresholds need an ADR |
| 7 | `docs/STATUS.md` | Phase paragraph; "Not started" list (it names "flagship demo", "engine runner") | Rule 2 |
| 8 | `tools/progress/milestones.json` | Insert the new entry after M3 (array order is display order); `docs` ADR value | Board grid is 5 columns (`progress.py` l.260): 11 entries render as 5 + 5 + 1 |
| 9 | `AGENTS.md` | §1 "Details: ADR 0024 (in preparation)" → final; §4 layout if crates or a games directory are added | — |
| 10 | `docs/DEPENDENCIES.md` | winit moves from Planned to Accepted in the commit that adds `vx-platform` (ADR 0019 L23), earlier than any milestone implied before | Measured clean-build cost in that commit |
| 11 | ADR 0021 (draft) | Consumer table lists render/lighting at "M3, M5" [draft §6.1]; an interactive render loop and any character section would be recorded there | Revisable until the M1 freeze |

With a stable label (§1.9) none of the 245 existing M4–M9 references changes.

### 1.8 Items in the plan that have no milestone (relevant to the demo)

| Item | Where it is named | Milestone today |
|---|---|---|
| Window and input (`vx-platform`, winit 0.30 behind a platform trait) | SYN §4.2; ARCHITECTURE §3; ADR 0003 Follow-ups; DEPENDENCIES "Planned" | none |
| Surface / swapchain presentation | not named anywhere; ACCEPTANCE §1.1 measures "present-to-present" (PresentMon) for M8 runs | none |
| Interactive `vxe` (real-time loop, interpolation) | ADR 0018 §2–3 (thread plan, tick); ARCHITECTURE §4 ("[platform thread] input events --> Command") | none (M3 is `--headless`) |
| Frame passes P5 TAAU, P6 particles/water/smoke, P7 post (AgX) and UI | ADR 0011 §2; ARCHITECTURE §4 | none (M3 = P0–P4; M5 = vx-light) |
| `vx-entity`, `vx-anim`, `vx-nav`, `vx-space` | ARCHITECTURE §3, §11 item 14 | none (implicit in M4/M6, §1.4) |
| Character controller | no crate; ADR 0015 Follow-ups "Characters as per-bone rigid local grids" | none |
| Camera controllers / camera modes | not named; SC1–SC5 are scripted camera paths (ACCEPTANCE §2) | none |
| Game crate (`game_*`) and its layer | SYN §6 M9 "the game crate"; r06 §6.1; GM-3 | M9 (scope text only) |
| B-NAV-1/2, B-ANIM-1 | SYN §3.2 priority 4 | none |

### 1.9 Renumbering vs a stable label: counts

Scope: the living and decision documents that use milestone ids, i.e. every tracked text file
with a `\bM[0-9]\b` hit outside `docs/research/0*.md`, `docs/research/critiques/` and
`docs/research/prototypes/` (research inputs that predate the roadmap: their 46 tokens are
critique finding ids `M1`–`M10` and "M4" for an Apple chip, none a milestone reference
[MEAS plan-map, read in context]). The file set:
`AGENTS.md docs/ACCEPTANCE.md docs/ARCHITECTURE.md docs/STATUS.md docs/DEPENDENCIES.md
docs/adr/*.md docs/research/SYNTHESIS.md tools/progress/milestones.json` (AGENTS.md,
DEPENDENCIES.md, `progress.py`, `tools/progress/README.md` and all crate sources have 0 hits).

Raw grep [MEAS plan-map; commands in §5]:

| Count | Command (file set as above, `$F`) | Result |
|---|---|---|
| all M0–M9 tokens | `grep -o -P '\bM[0-9]\b' $F \| wc -l` | 577 |
| M4–M9 tokens | `grep -o -P '\bM[4-9]\b' $F \| wc -l` | 309 |
| M4–M9 minus goal ids | `grep -o -P '(?<!G-)\bM[4-9]\b' $F \| wc -l` | 280 |
| lines with an M4–M9 token | `grep -c -P '\bM[4-9]\b' $F` summed | 270 |
| files with an M4–M9 token | `grep -l -P '\bM[4-9]\b' $F \| wc -l` | 25 |

Classified (`count_m.py`, §5: goal id if preceded by `G-`; critique id if preceded by a
`c-gpu|c-skep|c-eng|c-dest|c-aud` citation run of ids and sections; otherwise milestone; all 58
critique hits, all 41 goal hits and all 246 M4–M9 milestone hits were listed and read; one false
positive removed by hand, ADR 0010 l.17 "on an M4" = Apple M4):

| | M4 | M5 | M6 | M7 | M8 | M9 | M4–M9 | M0–M3 |
|---|---|---|---|---|---|---|---|---|
| **milestone references** | 54 | 52 | 48 | 16 | 61 | 14 | **245** | 232 (M0 47, M1 110, M2 44, M3 31) |
| goal ids (`G-M4`…`G-M7`) | 4 | 15 | 6 | 4 | 0 | 0 | 29 | — |
| critique ids (`c-gpu M4`, `c-skep M3`, …) | 10 | 11 | 5 | 1 | 4 | 3 | 34 | — |
| Apple chip | 1 | | | | | | 1 | — |
| total = raw | 69 | 78 | 59 | 21 | 65 | 17 | 309 | — |

Milestone references to M4–M9 per file [MEAS plan-map]:

| File | M4–M9 refs | File | M4–M9 refs |
|---|---|---|---|
| ACCEPTANCE.md | 53 | adr/0014 | 17 |
| ARCHITECTURE.md | 38 | adr/0022 | 15 |
| adr/README.md | 26 | adr/0016 | 12 |
| research/SYNTHESIS.md | 25 | adr/0019 | 11 |
| tools/progress/milestones.json | 6 | adr/0015 | 8 |
| STATUS.md | 2 | adr/0012 | 7 |
| adr/0020 | 6 | adr/0004, 0013 | 4 each |
| adr/0001 | 3 | adr/0008, 0011 | 2 each |
| | | adr/0002, 0005, 0017, 0018 | 1 each |

22 files; 0 in ADRs 0003, 0006, 0007, 0009, 0010.

By editability: 89 in 15 of the ADR files 0001–0019 and 0022 (bodies change only
through superseding ADRs; in practice later rulings were added as pointer annotations, e.g. ADR
0014 l.92–95); 25 in the frozen SYNTHESIS body; 6 in ADR 0020 (revisable in place until the M1
freeze); 125 in living files (ACCEPTANCE 53, ARCHITECTURE 38, ADR README 26, STATUS 2,
milestones.json 6). Three range expressions, "M0–M9" (ARCHITECTURE l.6, ADR 0001 l.17 and l.43),
would also change meaning.

**Assessment.** Renumbering (inserting a new M4 and shifting M4–M9 to M5–M10) would:

1. rewrite 245 references in 22 files, 114 of them in documents the process treats as fixed, or
   leave SYNTHESIS and old ADRs meaning a different milestone by the same id;
2. require a classifier, not a regex, to avoid rewriting the 63 goal and critique ids;
3. create `M10`, which already denotes c-gpu's finding M10 (9 citations in living docs, 4 in the
   research corpus) [MEAS plan-map];
4. break the meaning of every git commit message, workflow journal and benchmark record that
   names a milestone (not counted here).

**Recommendation (for ADR 0024 to decide):** a stable label that sorts after M3 and does not match
existing ids. Collision counts over all tracked files except WAVs (docs, research corpus and
prototypes, crates, tools) [MEAS plan-map]: `M3b` 0, `M3B` 0, `M3a` 0, `M3.5` 0, `MP` 0, `PB` 0.
Avoid `P1` (56 hits: frame pass P1, also r06's prototype P1), `B1` (29: benchmark), `D1` (35:
decision), `G1` (8), `MB` (348: megabytes). `M3.5` is matched by
`\bM3\b` (the `.` is a word boundary), so tools that count M3 would miscount it; `M3b` is not.
The demo-character step, if separated (§3), could take the next free label of the same form.

---

## 2. Minimal dependency set of a playable building prototype

### 2.1 Working definition (for this map)

The smallest loop that is honestly "playable building": in a window, on a small terrain, the
player draws walls, paths and towers in a top-down builder view and a free camera; the engine
turns each stroke deterministically into voxel matter with procedural detail (bricks, a door,
a roof, supports); the result is visible within a few frames; the session replays bit-exactly
from its command journal. Destruction with collapse, rubble, lighting quality, audio, the
character, saving to disk and streaming are **out** (they come later; §3).

### 2.2 What must exist and who provides it today

| Need | Provider today | State | Gap for the prototype |
|---|---|---|---|
| Voxel store, `Carve`/`Fill` edits with `Sphere`/`Capsule`/`Box` shapes, `MatFilter`, reports, `content_hash` | M1 `VoxelWorld` in vx-voxel (ADR 0020 §4, §7, §8) | being implemented | none, within the limits of §2.3 |
| Material ids and a material table (render part) | vx-material schema (M1); table values needed by M3 P4 | not started | building materials and palettes as data (ADR 0023, "style is data") |
| Presentation epoch (dirty bricks) | vx-epoch (M1; record decided by ADR 0021, drafting) | not started | M1 voxel subset suffices; bodies section is M4 [draft §3] |
| Picking (screen ray → voxel) | vx-raycast CPU twin, gameplay rays (M1; ADR 0007 §4) | not started | none |
| GPU trace, resolve, direct sun | M3: vx-gpu + vx-render P0–P4 + direct sun on lavapipe | not started | none for correctness |
| Edit → epoch → GPU upload | M3 (B-ATOM-1 first runs there, ADR 0019 L4) | not started | none |
| Window, surface/swapchain, present | nothing (§1.8) | — | **new**: surface in vx-gpu + window in vx-platform, glued in vxe (L4) so the two crates need no edge between them |
| Keyboard/mouse input → `PlayerInput`/stroke points | vx-platform (no milestone) | — | **new** (winit 0.30 behind the platform trait, ADR 0003; DEPENDENCIES "Planned") |
| Real-time loop: fixed 60 Hz ticks, render per display frame interpolating epochs, main thread ≤ 4 ms | design in ADR 0018 §2–3, ADR 0006 §6; `vxe` only `--headless` (M3) | — | **new**: interactive mode in vxe |
| Tick with commands, apply, hashes, epoch publication | vx-sim (M4) with all L2 deps | — | **new: `vx-sim` stage 0** (§2.5) |
| Entities (structure records, builder anchor) | vx-entity (no milestone; ADR 0018 §4) | — | needed if structures stay re-editable (§4 Q3); otherwise optional |
| Camera controllers: top-down builder, free fly | nothing (SC1–SC5 are scripted paths) | — | **new**, presentation-only |
| Procedural building generator (stroke → EditOps with bricks, door, roof, supports) | nothing (vx-gen, M2, is chunk-local world generation, not building) | — | **new crate or game-crate module** (§2.6) |
| Sketch UI: stroke capture, tool palette, ghost preview, undo | nothing (P7 "UI" has no milestone) | — | **new** (§2.7) |
| Display transform to the swapchain format | P7 post (AgX), no milestone | — | minimal output transform; AgX proper with M5 |
| Terrain to build on | M1 fixture generators (W-TG etc.) via the world builder; vx-gen (M2) is the production generator | — | use a fixture-built glade, labelled as such, until vx-gen |
| Command journal on disk, save/load | vx-io (M2; ADR 0017) | — | **not needed**: in-memory journal; replay file format is TODO (ARCHITECTURE §6.5) |
| Edit admission and slicing | vx-world (M2; ADR 0010) | — | **not needed**: deterministic per-stroke cap on ADR 0020 §7's work estimate, labelled `// STUB:` |
| Structural checks, collapse, rubble | M4 | — | **out of scope**; everything stands (labelled) |
| Audio | M6 (parallel from M1) | — | silent prototype; no placeholder beeps (AGENTS.md rule 9) |

### 2.3 Does M1's `VoxelWorld` suffice without vx-world and streaming (M2)?

**Yes, for a diorama-sized sandbox, with these limits** [READ ADR 0020 §4, §7, §11]:

- Fixed, chunk-aligned LOD-0 extent given at creation, "at most 2¹⁵ voxels (512 chunks) per
  axis", a dense chunk-entry table. 2¹⁵ × 0.025 m = 819.2 m per axis [DERIVED plan-map]. A
  W-TG-sized extent (4096 × 512 × 4096 voxels = 102.4 × 12.8 × 102.4 m, ACCEPTANCE §2) has
  64 × 8 × 64 = 32,768 chunk entries × 8 B = 256 KiB of table [DERIVED plan-map; 8-byte entry,
  ADR 0019 L15]; at the 2¹⁵ cap the table alone would be 512³ × 8 B = 1 GiB [DERIVED plan-map],
  so the sandbox should pick a small extent. Brick payload memory is not measured (B-REP-1, M1
  gate 3). Height is a choice: 512 voxels = 12.8 m may be low for towers; 1024 = 25.6 m.
- Human scale (AGENTS.md §1) does not change this for the prototype: a building plot of a few tens
  of metres is human-scale; only the full demo's "vast" world and city need more than one extent
  (§3). W-CITY's 256 × 256 m (ACCEPTANCE §2) would fit inside the 819.2 m cap, but at LOD 0 only
  and with no streaming.
- **LOD 0 only**; rays trace "a single LOD over the M1 extent", clipmap rings come with M2 and M3.
  Consequence for the top-down view: at 1080p and a 60° vertical FOV a 2.5 cm voxel is sub-pixel
  beyond ≈ 23 m [EST r06 §4.3], so an overview of a ~100 m glade will alias without LOD > 0 (M2)
  and TAAU (P5, no milestone). This is an image-quality risk that lavapipe *can* measure (FLIP
  against a supersampled reference; "Where l: correctness and quality only"), not a timing claim.
- **Apply is one synchronous batch**; admission and slicing "belong to `vx-world` (M2)". A stroke
  must therefore be bounded. Illustration (dimensions chosen here, not a design): a 10 × 3 × 0.5 m
  wall is 400 × 120 × 20 = 960,000 voxels and its AABB meets 50 × 15 × 3 = 2,250 bricks
  [DERIVED plan-map], far below DE-3's 64 k-brick bulk case (ADR 0019 L13), but `Fill` cost is
  **not measured** (ADR 0020 "Decides": B-EDIT-2; ACCEPTANCE §5 G-D8 TODO). A cap on the
  deterministic work estimate (bricks meeting the clipped AABB, ADR 0020 §7) keeps R1 intact.
- **No persistence**: vx-io is M2. A session is an in-memory command journal; replay works within
  a process.
- The design anticipates the swap: "`vx-world` (M2) builds its streamed, toroidal store on the same
  entry and blob layouts" and "`vx-raycast` traverses a read-only view trait …, so it serves both
  stores" [READ ADR 0020 §4]. The prototype's code against `VoxelWorld` + epochs ports to
  `vx-world` without changing presentation.
- Simulation window: the default `SimProfile` window is a 96 m square (±48 m) around each focus
  point (ADR 0020 §12, ADR 0022 L31). With a fully resident M1 extent it does not bind; it will
  once vx-world arrives, and then the focus point must be simulation state, not the camera (§2.7).

### 2.4 What M3 lacks for an interactive window

M3's scope is "`vx-gpu`, `vx-render` (P0–P4, direct sun, debug views), `vxe --headless`" and its
gates are oracle, ISA, goldens, layering and ADR 0011 [READ SYN §6]. Missing for interactivity:

1. **Surface presentation**: surface creation from the window, swapchain configuration (format,
   present mode, resize, lost/outdated handling). ADR 0011 never mentions it. Probe
   [MEAS plan-map]: `xvfb-run -a vulkaninfo` lists llvmpipe (LLVM 20.1.2, Mesa 25.2.8) with
   presentable `VK_KHR_xcb_surface` and `VK_KHR_xlib_surface`, formats `B8G8R8A8_SRGB` and
   `B8G8R8A8_UNORM`, present modes IMMEDIATE, MAILBOX, FIFO, FIFO_RELAXED. Xvfb and ImageMagick
   `import` are installed; `xdotool` and `xwd` are not. So a windowed smoke test (frames presented,
   no validation errors, a screenshot compared to the headless capture) is possible here;
   timings are not. The owner runs Windows 11 (AGENTS.md §3), where wgpu would present through
   DX12 or Vulkan; that path can be compile-checked here (`x86_64-pc-windows-gnu` installed
   [MEAS plan-map]) but only run by the owner.
2. **`vx-platform`**: winit 0.30 behind a platform trait (ADR 0003 Follow-ups; DEPENDENCIES
   "Planned"); cost winit 0.30 alone 83 crates, 26.0 s / 41.4 s clean debug/release
   [MEAS B-0001]; 150 crates with trimmed wgpu + glam on Linux [MEAS c-eng X4]. Input tests should
   drive the platform trait with synthetic event streams (no OS input injection tool is installed).
3. **Interactive `vxe` loop**: main/platform thread for input, tick orchestration, interpolation
   and submission, ≤ 4 ms per frame (PF-3; ADR 0018 §2); fixed 60 Hz tick (ADR 0018 §3); render
   per display frame interpolating E(N−1)..E(N) (ADR 0006 §6); input → command ≤ 1 tick and local
   edit visible ≤ 2 frames (ARCHITECTURE §4 latency table). The interpolation of moving things
   needs the bodies section (M4) [draft §6.5]; the building prototype has no moving bodies.
4. **Camera controllers** (top-down builder, free fly): presentation-only. M3 already has scripted
   camera paths (SC1–SC5) for goldens.
5. **UI pass** (P7 "UI") and a **display transform** (P7 "post (AgX)"): no milestone. Text needs a
   font; no font dependency is planned in DEPENDENCIES.md, so it is own code or data.
6. **A simulation loop** to turn input into world changes: `vx-sim` is M4 (§2.5).

### 2.5 `vx-sim` stage 0 (pulled forward from M4)

ADR 0018 §3's pipeline with only the steps a building prototype needs:

| Step | Stage 0 | Full (M2/M4) |
|---|---|---|
| T1 commands (sorted by source, seq), gameplay, scripts | yes: stroke commands → building generator → `EditOp`s (Class I) | + AI, focus points → vx-lod windows |
| T2 admission and slicing | **STUB**: deterministic cap on the work estimate | vx-world (M2), ADR 0010 |
| T3 apply | on M1 `VoxelWorld` | vx-world (M2) |
| T4–T7 struct, rigid, fields, nav/anim | **STUB**: empty | M4 |
| T8 hash lanes, replay ring | yes (ADR 0018 §6) | same |
| T9 publish epoch | yes, M1 voxel subset | + bodies, fields, events (M4) |

Precedent: `vxe` exists at M3 with a subset of its table edges, and `vx-render` at M3 before
`vx-light`. Stage 0 needs vx-epoch, vx-raycast, vx-jobs (and vx-entity if structures are
entities), all already in ARCHITECTURE §3's list for vx-sim, plus two edges that are **not**
listed: vx-sim → vx-voxel directly (the table reaches vx-voxel only through vx-world, which stage 0
replaces with the M1 `VoxelWorld`) and vx-sim → the building crate. EN-5 requires "edges only as
in ARCHITECTURE §3", so ADR 0024 must add both to §3. Commands: ARCHITECTURE §6.5's
`Command` enum has `Player { slot, input }`, `Edit(EditOp)`, `Spawn`, `Despawn`, `SetConfig`,
`ScriptMsg`, `Agent`; a stroke fits none of them cleanly (§4 Q2).

### 2.6 The procedural building generator: constraints from the existing decisions

- **It is simulation code.** Its output changes voxels, and the journal records input `Command`s,
  not derived `EditOp`s; "replay re-derives them" [READ ADR 0017 §2]. So the generator must be
  deterministic Class I code (integer or fixed point; `dmath` if transcendentals are needed;
  Morton-ordered output; no `HashMap` iteration) running in T1 (AGENTS.md rule 4; ADR 0002).
- **It must be versioned like the world generator.** ADR 0017 §1 freezes the generator per save
  version and records `gen_hash`; a building rule change would otherwise replay old strokes into
  different walls. ADR 0024 should require a `build_rules_hash` (name illustrative) in saves and
  replays, or decide to journal derived edits for building commands (which would contradict
  ADR 0017's choice and need its own ADR).
- **"Gridless" input must be quantised at command creation.** Picking is Class F (float rays);
  the command must carry integers (e.g. Q8 positions, as `EditOp` shapes do, ADR 0020 §7) so that
  replay does not depend on float picking.
- **"No failure states"** means every stroke maps to a valid structure: the generator is a total
  function over its input domain, with every op inside ADR 0020 §7's validation limits. Needs
  property tests plus an optimised-vs-reference oracle (AGENTS.md rule 3).
- **Supports and stability**: before M4 nothing checks stability. From M4, "supports" should be
  verified by vx-struct's L0/L1/L1.5 stages (ADR 0012 §2) so that built structures stand until the
  player damages them; that couples the generator to vx-struct (sim to sim, allowed).
- **Engine crate or game code?** GM-3 asks that a genre template need 0 engine-crate changes
  [READ ACCEPTANCE GM-3]; r06 §6.11 describes "survival or building: additive `EditOp::Fill` with
  structural checks" as a game crate plus data. ADR 0024 must choose: an engine crate (generic,
  reusable, L2 sim) or a `game_*` module hooked into T1 "gameplay, scripts".
- **Throughput is unmeasured**: no fill or construction throughput criterion exists (G-D8 TODO,
  assigned to M4 by ADR 0019 L26).

### 2.7 Cameras, picking and the sketch UI

- The render camera is not an input to `vx-sim` [READ ADR 0007 §3; crate-graph test, ADR 0003].
  All four camera modes are presentation. Picking may use the camera, but only the **quantised
  result** enters the simulation, as a journaled command; requests are served "between ticks
  against the last completed tick's state" (ADR 0018 §5).
- Focus points are simulation state ("player entities, gameplay anchors, AI agents and active
  events", ADR 0007 §3). A free camera or top-down view far from the character must not move the
  simulation window; a builder anchor moved by commands would. Irrelevant on a resident M1
  extent; binding once vx-world streams.
- `PlayerInput` carries `look i16x2` (ARCHITECTURE §6.5): the character's facing is simulation
  input; third-person camera orbit is presentation.
- Ghost previews of a stroke before commit must not change simulation state: run the same
  generator outside the tick on a scratch copy and draw it as a transient overlay (for example
  through P2's OBB-proxy path, which marches brick sets, ADR 0011 §2). Design choice for ADR 0024.
- UI look and layout follow ADR 0023 (own identity; no copied UI).

### 2.8 Earliest honest insertion point and parallel work

```
M0 ──> M1 (contracts frozen, gate 5) ──> M3 exit ──> PROTOTYPE exit ──> (character step) ──> M9
                 │                                      ^
                 ├─> building generator (CPU, headless) ┤
                 ├─> vx-sim stage 0 (CPU, headless) ────┤
                 └─> M2, M4, M6 continue on the critical path, unchanged
vx-platform (needs only vx-core) ───────────────────────┤   can start now
surface/swapchain in vx-gpu, UI pass, camera controllers ┘   render track, after vx-gpu exists
```

- **Insertion point:** after M3's exit gates. It cannot close earlier, because the owner tied it
  to the GPU renderer and the edit → epoch → upload path is M3 work.
- **Starts earlier, in parallel:** `vx-platform` (depends on `vx-core` only); the building
  generator and `vx-sim` stage 0 once M1 freezes `vx-voxel`/`vx-epoch` (both testable here on the
  CPU); camera math; surface presentation and the UI pass once `vx-gpu` exists in the M3 track.
- **Does not block the critical path** M0 → M1 → M2 → M4 → M9: it consumes M1 and M3 outputs only
  and adds no gate to M2 or M4. Its cost is agent time diverted from M2/M4, which ADR 0024 should
  state.
- **Not needed:** M2 (with §2.3's limits), M4, M5, M6, M7, M8.

### 2.9 Candidate exit gates (for ADR 0024; none decided here)

| Gate | Verifiable here? |
|---|---|
| A recorded building session (strokes as commands) replays with identical hash lanes at 1, 2 and 4 workers, debug and release (ADR 0018 §6) | Y |
| Building generator: optimised vs reference oracle; totality/property tests ("no failure states"); every op within ADR 0020 §7 limits | Y |
| Headless captures of scripted sessions match integer goldens and FLIP goldens on lavapipe (B-GOLD-1+ style) | Y (lavapipe, quality only) |
| Windowed smoke test under Xvfb: N frames presented, 0 validation errors, screenshot equals the headless capture | Y (correctness only) |
| B-ARCH-3 / EN-5 still hold: simulation crates build without winit and wgpu | Y |
| `cargo check --workspace --all-targets --target x86_64-pc-windows-gnu` passes with the window and input code included (AGENTS.md §3) | Y (compile only) |
| Every limit labelled `// STUB:` and in STATUS.md (no slicing, no persistence, no destruction, fixture terrain) | Y |
| Owner builds from source on Windows, plays with the agent-written run script and checklist, and reports "playable" (and any replay journal of the session, which agents can then re-run here) | N (owner run) |
| Interactive frame time, pacing, input latency on the owner's RTX 4080 | N (owner run; not a tier reference machine, AGENTS.md §3) |

### 2.10 What cannot be validated in this container

- Interactive frame rates, frame pacing, input-to-photon latency, vsync behaviour: real GPU only;
  "GPU timings measured here are not representative" (AGENTS.md §3); ACCEPTANCE "Where g". The
  only real hardware is the owner's Windows machine (RTX 4080 16 GB, i7-13700K, 32 GB), run by
  the owner; it sits between the MID and HIGH reference cards and is not a tier reference
  (AGENTS.md §3), so its numbers inform but do not close tier criteria.
- Running the Windows build (winit's Windows backend, DX12/Vulkan presentation): compile-checked
  here only.
- "Cozy", "similar in feel", UI comfort, camera feel: human playtest by the owner.
- Look against the art direction (ADR 0023): human review; goldens only catch regressions. The
  prototype will be lit by direct sun only (no sky, GI or AgX before M5), so it is a mechanics
  prototype, not a look prototype.
- Gamepad and real OS input: hardware.
- What **can** be validated here: determinism and replay, generator correctness, CPU cost as
  instruction counts or relative timing (Ev a/b), image correctness and quality on lavapipe,
  windowed presentation correctness under Xvfb.

---

## 3. What the full flagship demo needs beyond today's M9 scope

M9 today: "the game crate and demo world"; gate: all ACCEPTANCE criteria on three tiers, STATUS
complete, 2AFC passes [READ SYN §6]. The owner's features map as follows.

| Need | Crates / decisions | Existing milestone | Candidate home |
|---|---|---|---|
| Sketch building with procedural detail | building generator; stroke commands; UI; vx-sim stage 0 | none | **prototype** (after M3) |
| Top-down builder view, free camera | camera controllers (presentation) | none | prototype |
| Third-person camera, first-person camera | camera controllers; camera collision via vx-raycast queries on epoch state | none | character step |
| Animated character | vx-anim (skeletons, clips, IK, bone-fragment poses; r06 default "bone fragments + joint seam splat", ≈ 4,480 solid / 3,040 surface voxels for a 1.8 m human [EST r06 §4.3]); vx-entity (ADR 0018 §4); P2 OBB proxies (vx-render, M3 scope); epoch bodies section (M4 [draft §3]); a clip/skeleton source (procedural or data; no asset pipeline exists) | none (GM-2: GPU only, Here N; no CPU animation criterion) | character step after M4 (bones as bodies), or M9 |
| Character controller (walk on terrain and rubble) | no crate; deterministic collision against voxels; candidates vx-rigid (M4) or a vx-sim gameplay module | none | character step; ADR needed |
| Physics-driven collapse of built structures | vx-struct L0–L2, vx-rigid, fragments (`ExtractFragment`) | M4 | M4 (+ stability of generated supports, §2.6) |
| Persistent rubble | N3 bake (ADR 0015, O10); checkpoints with bodies (ADR 0017 §3) | M4 + M2 | M4 + M2 |
| Persistence of a sandbox | vx-io journal + checkpoints, B-PERSIST-1; building-rules version in saves (§2.6); save UX in the game crate | M2 (engine part) | M2 + game crate |
| Undo of strokes | not designed; options: (a) inverse command restoring recorded pre-stroke content (sim state, so it must be in checkpoints); (b) rewind: checkpoint + replay without the undone command (deterministic by construction, ADR 0017/0018; replay time TODO until B-PERSIST-1) | none | prototype (strokes before any physics); semantics after collapse with M4 |
| Rebuild after destruction | `Fill` through admission (ADR 0010); construction throughput criterion TODO (ADR 0019 L26) | M2 (admission) + M4 (criterion) | M4 |
| Re-editing existing structures (drag a wall) | parametric structure records (vx-entity) vs pure voxel matter; conflicts with damage | none | ADR 0024 scope question |
| Look: cozy diorama, own identity | ADR 0023; vx-light (sky, VSRC GI, sun), AgX post (P7), TAAU (P5), O7 smoothing (B-SMOOTH), material palettes (vx-material) | M5 (vx-light, O7); P5/P7 none | M5 + assign P5–P7 |
| Audio of building, collapse, footsteps | vx-audio* (contact/modal/ensemble); what a sketch-placed wall sounds like is undefined (no contact event) | M6 | M6; ADR 0016/0024 question |
| World size, streaming and vistas | Owner: "a vast open world with castles and amazing landscapes", a walkable city at human scale, "long vistas" (AGENTS.md §1). Needs more than one M1 extent (≤ 819.2 m per axis, LOD 0 only): vx-world streaming, clipmap LOD (vx-lod rings; O2 far field, ADR 0007), vx-gen terrain and castles/ruins as generator programs, O3 LOD0 production (ADR 0009) | M2 (+ M5 atmosphere, M8 for real-GPU vistas) | M2 |
| Human-scale dimensions | doors, paths, streets "sized for the character" (AGENTS.md §1): generator parameters tied to the character's size (r06 §4.3 uses a 1.8 m human) | none | prototype (parameters), character step (validation by walking) |
| UI with own identity | UI pass, font, icons, input mapping | none | prototype (minimal), M9 (final) |
| Game crate and its layer | `game_*` (r06 §6.1, L4); GM-3 template rule | M9 (text) | prototype creates it |
| Real-GPU performance of the demo | PF-1..5 etc. | M8 (owner hardware) | M8 |
| NPCs / navigation | vx-nav, vx-space | none | not in the owner's scope |

---

## 4. Open questions for ADR 0024 (found while mapping; not decided here)

1. Label and position of the new milestone (stable label recommended, §1.9), and whether the
   character/camera work is a second labelled step or part of M9.
2. Command shape for strokes: a new engine `Command` variant (contract change to ARCHITECTURE §6.5
   and ADR 0018) or a game-level command through `ScriptMsg` (keeps GM-3's "0 engine changes").
3. Are built structures re-editable after placement (parametric records in vx-entity), and what
   happens to a damaged structure when it is re-edited?
4. Undo semantics (§3), before and after physics.
5. "No failure states" vs structural simulation: does the generator guarantee stability under
   vx-struct's checks (from M4), and what happens to a stroke the generator cannot support?
6. Building-rules versioning in saves and replays (§2.6).
7. Engine crate vs game module for the generator; its layer and edges (ADR 0019 L3).
8. Assign P5 TAAU, P6 and P7 (post, UI) to milestones; assign vx-platform, vx-entity, vx-anim
   (ARCHITECTURE §11 item 14).
9. Prototype extent (size, height) and terrain source (M1 fixture generator vs waiting for vx-gen).
10. Which prototype gates are owner gates (playability on the owner's Windows machine) and how the
    owner's verdict is recorded (run script, checklist, returned session journal).
11. Windows presentation backend for owner runs (DX12 or Vulkan through wgpu) and whether the
    Linux/Xvfb smoke test and the Windows compile check together count as the prototype's
    platform gate.
12. Character dimensions that the building generator must respect (door height and width, path and
    street widths) before any character exists.

---

## 5. Commands and sources (reproduction)

All commands run from `/home/user/voxel-game-engine` at commit `31278969a324` and re-run at
`ffdd4b83aafd` (identical milestone counts), 2026-12-16. `rustup target list --installed` shows
`x86_64-pc-windows-gnu` and `x86_64-unknown-linux-gnu`.

```sh
F="AGENTS.md docs/ACCEPTANCE.md docs/ARCHITECTURE.md docs/STATUS.md docs/DEPENDENCIES.md \
   docs/adr/*.md docs/research/SYNTHESIS.md tools/progress/milestones.json"
grep -o -P '\bM[0-9]\b' $F | wc -l                 # 577
grep -o -P '\bM[4-9]\b' $F | wc -l                 # 309
grep -o -P '(?<!G-)\bM[4-9]\b' $F | wc -l          # 280
grep -c -P '\bM[4-9]\b' $F | awk -F: '{s+=$2} END {print s}'   # 270 lines
grep -l -P '\bM[4-9]\b' $F | wc -l                 # 25 files (22 with milestone refs after classification)
for n in 0 1 2 3 4 5 6 7 8 9; do echo "M$n $(grep -o -P "\bM$n\b" $F | wc -l)"; done
# M0 47, M1 118, M2 52, M3 51, M4 69, M5 78, M6 59, M7 21, M8 65, M9 17 (raw)
grep -o -P '\bM10\b' $F | wc -l                    # 9 (all "c-gpu M10")
grep -n -o -P 'M0.M9' $F                           # ARCHITECTURE.md:6, adr/0001:17, adr/0001:43
# files that use milestone ids at all (outside research inputs):
git ls-files | grep -v '^docs/research/' | grep -E '\.(md|json|toml|rs|py|js|txt)$' \
  | xargs grep -l -P '\bM[0-9]\b'
# label collisions over all tracked text:
for p in 'M3b' 'M3B' 'M3\.5' 'M3a' '\bMP\b' '\bPB\b' '\bP1\b' '\bB1\b' '\bD1\b' '\bG1\b' '\bMB\b'; do
  echo "$p $(git ls-files | grep -v '\.wav$' | xargs grep -h -o -P "$p" 2>/dev/null | wc -l)"; done
# classified counts (goal ids, critique ids, milestones) and the full hit list:
python3 -I docs/research/prototypes/proto-sandbox/tools/count_m.py $F
python3 -I docs/research/prototypes/proto-sandbox/tools/count_m.py --list $F
# M4-M9 milestone hits with context (246 rows; the ADR 0010 l.17 Apple chip removed by hand -> 245):
#   docs/research/prototypes/proto-sandbox/tools/m4_9_hits.tsv
# presentation keywords in decisions (no surface/swapchain/camera-controller/UI hits):
grep -n -i 'swapchain\|swap chain\|present mode\|camera controller\|third.person\|first.person\|free camera' \
  docs/ARCHITECTURE.md docs/ACCEPTANCE.md docs/adr/*.md docs/research/SYNTHESIS.md docs/DEPENDENCIES.md
# lavapipe presentation probe (output: docs/research/prototypes/proto-sandbox/vulkaninfo_xvfb.txt):
xvfb-run -a vulkaninfo > vulkaninfo_xvfb.txt       # exit 0; 2026-12-16 01:18 UTC
which Xvfb xvfb-run import xdotool xwd             # Xvfb, xvfb-run, import present; xdotool, xwd absent
```

Classifier rule (`count_m.py`): token `\bM([0-9])\b`; **goal** if the 2 preceding characters are
`G-`; **critique** if the preceding text ends in
`c-(gpu|skep|eng|dest|aud)` followed only by ids (`[A-Z][0-9]+`, optional `'s`) and sections
(`§n.n`) joined by `,` `/` `and` and whitespace; otherwise **milestone**. All 58 critique hits
(34 of them M4–M9) and all 41 goal hits (29 of them M4–M9) were listed and read; the critique ids
were checked against the critique headings (c-gpu M1–M10 at `critiques/gpu-performance.md`
l.511–780; c-skep M1–M6 at `critiques/skeptic-benchmarks.md` l.484–611); all 246 M4–M9 milestone
hits were read in context; one false positive (ADR 0010 l.17, Apple M4) was removed.

Repository sources read: `AGENTS.md` §1–§5; `docs/research/SYNTHESIS.md` header and errata
(l.1–45), §0 (l.105–117), §3.2–3.3 (l.650–712), §4 (l.714–798), §6 (l.918–945), §7;
`docs/adr/README.md` (whole); `docs/ARCHITECTURE.md` §1–§4, §5.3, §6.5, §9–§11;
`docs/ACCEPTANCE.md` header, §1.5, §2, §3, §4.5, §4.7, §4.8, §5–§7; `docs/STATUS.md`;
`docs/DEPENDENCIES.md`; ADRs 0001, 0003 (Follow-ups, Verification), 0006 §6, 0007 §1–§4,
0011 (whole), 0012 §1–§4, 0015 Follow-ups, 0017 §1–§3, 0018 (whole), 0019 L4, 0020 header, §1,
§4, §7, §11 scope, Consequences, Verification, 0022 L40; `docs/research/06-engine-architecture-
tooling.md` §4.3, §6.1 crate list, §6.11; `tools/progress/milestones.json`, `progress.py`,
`README.md`; git log for commits `3127896`, `609f37c`, `4b07eb8`, `3758cb4`, `5e9bc36`.
Scratch (not in the repository): ADR 0021 draft B §3, §6, §8. No network host was contacted.
