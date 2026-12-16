# ADR 0024: Flagship demo: a cozy building-and-destruction sandbox

- **Status:** Accepted for the owner's scope (§1) and the owner's feature list (§23.1), which are
  owner instructions (the owner's messages of 2026-12-16T01:10:56Z and 02:28:08Z, quoted under
  Context and in §23.1). The lead decisions (§2–§24, the milestone plan and Appendix A included)
  are **Proposed at revision 4**. They become Accepted at the revision that passes the independent
  verification of AGENTS.md rule 8. That revision's header then reads "Accepted at revision N", as
  ADR 0022's reads "Accepted at revision 2"; ADR 0022's status records that labelling an
  unverified revision "Accepted" was premature. Inside the lead decisions, these engineering
  details stay **Proposed — default in force until its experiment decides**, whatever the
  verification finds:
  - verify-then-place: its load case, its verification queue and quota, the binding of a
    certificate to the state it checked, the re-verification bound R_max and the reinforcement
    ladder (§9): until B-BUILD-3 (M4b);
  - support-ordered construction slices in the topological wave order, with temporary supports
    and the named fallback (§8): until B-BUILD-4 (M4b) and PL-1;
  - paced construction and the matter-first presentation bounds (§8, §8.1): until B-ANIM-PLACE
    (M4b+) and PL-2;
  - the builder-feel defaults (§2.1): until the owner's sessions SB-16 and SB-17 (§19, §20);
  - masonry as mortar voxels with a `Masonry` fracture pattern, and the mixed-face bond rule
    (§7, §10): until B-BUILD-7 (M4b), whose threshold the masonry ADR sets before the run;
  - the build quota, the verification quota and the generation unit costs (§6, §9, §16): until
    B-BUILD-2 and B-BUILD-3;
  - the ghost as one coalesced job in flight (§6): until B-BUILD-2 and B-GHOST-1;
  - the bounded wait W_wait for active bodies in the way (§11): until SB-10 (M4b);
  - the character controller and its depenetration step (§11, §13): until B-CHAR-1 and B-WALK-1
    (M4b);
  - straight-skeleton roofs for non-convex footprints (§7): until their rule tests pass;
  - baking sleeping rubble before placement (§11): until B-BAKE+ (M4) and SB-10 (M4b);
  - the rewind ring and its `Rewind` command (§12, §14.1): until B-REPLAY-1 measures its memory;
  - the construction audio event and Appendix A's models (§15): until ADR 0016's M6 revision
    decides them;
  - the decisions handed to planned ADRs (§24): until each of those ADRs is accepted.
- **Owner questions Q1–Q5** (Open items) each take a default, marked "default; owner-revisable
  (asked 2026-12-16)". An answer from the owner replaces the default and is recorded there.
- **Date:** 2026-12-16 (revision 4)
- **Decides:** the owner's flagship scope, with the art-direction instructions it depends on
  (§1–§3); the demo's pillars and systems at contract level (§2–§17); milestones **M3b "Playable
  building prototype"** and **M4b "Explorable destructible sandbox"**, the non-gating **M4b+
  feature track**, the owner review point **RV-1** and M9 redefined as the flagship demo
  (§18–§21); the updated milestone plan, with milestones for the crates that had none
  (ARCHITECTURE §11 item 14) and for passes P5–P7 (§22); PM §4's questions 1–12 and DR §4's
  inputs; the mapping of the owner's 20-item feature list of 2026-12-16T02:28:08Z, every
  sub-feature with its home, first cut, full milestone and checks (§23.2, the source of
  `tools/progress/features.json`); what the planned ADRs must decide, and by when (§24); the sound
  classes (Appendix A).
- **Amends in part:** ADR 0001 decision 1 (the roadmap of SYN §6); ADR 0003 §1 (layer table);
  ADR 0010 §2 (slice order of `EditOp::Place`) and §3 (destruction edits take the edit budget
  before `Place` slices; a `Place` op's K also depends on waits), both Proposed; ADR 0012 §2 in
  part: a second L2 queue for build verification on its own quota Q_v, below damage events in
  priority (§9); ADR 0019 L13 in part (its status line only): for a `Place` op admitted with a
  declared slice schedule, DE-3's bulk bound counts from the op's first slice and the declared
  schedule replaces the 30-tick bound; unpaced edits keep ≤ 30 ticks from admission (§8, §11).
  It also changes the living documents listed under "Supersedes / Related". ADR 0016 §1 and ADR
  0020 §7 are not changed here; §15 and §8 state what their revisions must add.
  ADR 0021 is not edited, and ADR 0025 (its number reserved for the vx-material schema; not yet
  written) is not written here: their needs are amendment requests with deadlines (§22, §24).

## Context

**Owner messages** are quoted verbatim from the session transcript, with their UTC timestamps.
AGENTS.md records them as standing instructions and is cited separately; its §1 has the feature
list's 20 items verbatim but not the list's closing video link and sound-effects request, which
§23.1 quotes. The flagship demo is step 9 of
the project brief of 2026-12-15T18:52:59Z: "Build a flagship demonstration exercising the engine’s
capabilities." Its scope came on 2026-12-16:

> 01:10:56Z: Flagship demo scope: a cozy building-and-destruction sandbox. Gridless, sketch-style
> building similar in feel to Tiny Glade (draw walls, paths and towers; the engine procedurally
> adds bricks, doors, roofs and supports; no failure states), in our own visual identity.
> Everything built is fully destructible with physics-driven collapse and persistent rubble. The
> world is explorable in third person with an animated character, plus a top-down builder view,
> a free camera and first-person. Record this as an ADR, add a playable building prototype
> milestone as early as practical (after the GPU renderer), and update the milestone plan.

**Art direction and world (owner, 2026-12-16), verbatim and in order:**

> 1. 01:02:19Z: https://store.steampowered.com/app/2198150/Tiny_Glade/
>
>    Art style should be similar to tiny glade
> 2. 01:23:28Z: Drop Elden Ring; Tiny Glade-style is the only art direction; keep the lighting
>    tech requirements." The main agent can then update AGENTS.md and fold it into ADR 0023
> 3. 01:24:35Z: miniature-diorama look - but I should still be able to walk through it and
>    explore the city in 3rd person
> 4. 01:25:34Z: Actually, I take it back. We still want Elden Ring reference as the world. With
>    castles and amazing landscapes
> 5. 07:16:42Z (with four attached images): here are reference images for art direction for
>    flagship demo. Shaders and colors. And if possible the fidelity of trees and models
> 6. 07:52:48Z: eye-level blur is fine, keep it subtle

The unmatched quotation mark in the second message is in the original. The fourth message
reverses the second for the world only; the third (scale) stands. AGENTS.md §1 ("Art direction
and world") records the result: the look is Tiny Glade-style; Elden Ring is the reference for the
world ("a vast open world with castles and amazing landscapes (grand vistas, ruins, dramatic
terrain)"); the lighting and atmosphere technology is unchanged; the world is built at human
scale; originality applies to both references. The fifth message's images are studied as ADR
0023's R-OI and never committed; the sixth is the eye-level depth-of-field ruling that §3 and
AGENTS.md §1 apply. ADR 0023 holds the details (ADR 0023 Context.1).

**The owner's feature list.** At 02:28:08Z the owner sent a list of 20 features, introduced with
"include all of these in the flagship demo (ADR 0024) and art direction (ADR 0023), phased into
the milestone plan:" and ending with "The builder should feel like tiny glade. If you need to,
watch and parse the video on steam page or youtube. https://www.youtube.com/watch?v=YH6xfesGurc.
Get ideas for sfx from the video". At 02:35:18Z the owner added
"https://www.youtube.com/watch?v=JYEiXxkCae0 here's a smaller video for the flagship demo", and
at 02:43:28Z uploaded a copy of that video, which R-TB and R-TA studied (frames and audio never
committed). AGENTS.md §1 records the list as a standing instruction. §23.1 quotes it; §23.2
traces all 75 sub-features (74 from the items and one for the builder-feel sentence) to one home
section each, 44 in this ADR, 3 in its Appendix A and 28 in ADR 0023, with a first cut, a full
milestone and checks.

**Lead architect's framing.** This is our own game with similar building mechanics, not a
recreation of Tiny Glade: its own name, visual identity (ADR 0023), UI and procedural rules; no
copied assets, buildings, UI, audio or levels. Its distinguishing core is the engine itself: built
matter is real voxel matter (2.5 cm, ADR 0005), simulated and destructible (ADRs 0012, 0013, 0015),
deterministic (ADR 0002; a journal of Commands, ADR 0017), with physically based audio (ADR 0016).

**The owner's hardware** (AGENTS.md §3, from the owner's messages of 01:16:13Z and 01:20:44Z):
Windows 11; RTX 4080 16 GB; i7-13700K (AVX2, no AVX-512); Intel UHD iGPU; 32 GB RAM. It is not a
tier reference machine. The owner builds from source (01:21:40Z), so no binaries are shipped and
no CI minutes are used; runs on it are owner runs (§17).

**What the plan had** (PM §0–§2):

- SYN §6's M9, "Integration and flagship demo | the game crate and demo world", names none of the
  owner's features, and its gate needs M8 hardware and human panels [READ SYN §6].
- M3 is headless [READ SYN §6]; no ADR mentions a window, surface, swapchain, camera controller,
  UI or building tool [MEAS PM §1.6]; passes P5–P7 have no milestone (PM §1.8).
- vx-space, vx-nav, vx-anim, vx-entity and vx-platform have no track or milestone (ARCHITECTURE §11
  item 14), although vx-sim (M4) and vx-audio-prop (M6) depend on some of them (PM §1.4).
- `EditOp` has `Carve` and `Fill` (sphere, capsule, axis-aligned box; one material per op;
  `#[non_exhaustive]`, ADR 0020 §7); `Command` has no design command (ARCHITECTURE §6.5).
- G-D8 (additive construction) has no throughput criterion (ADR 0019 L26: M4); GM-3 requires
  genre templates that need 0 engine-crate changes, and building is in its list.

**What the research found** (DR, PM):

- Tiny Glade's building is many small rule-based generators reacting to a parametric design: "Draw a
  path through a building? A door pops up! Raise the building? Columns and beams line up to support
  it." "There are no wrong answers or failure states." Unsupported stairs get "a magical effect ...
  to help them levitate" [C, DR §1]. Whether its supports carry simulated load is unknown [READ R-TQ
  §16.2]; ours must carry load.
- ADR 0010's Morton-ordered slices with ADR 0012's per-slice L0 can detach a half-built structure
  during construction, because Morton order does not follow support paths [DERIVED DR §3e.3]. This
  is a new finding against accepted ADRs.
- No current `EditOp` places gridless masonry efficiently; N3 bake would cost about 3.0–4.1 core-s
  for one tower [DERIVED DR §3e.1 from MEAS c-dest, ADR 0015 §5].
- Mortar joints at real scale are sub-voxel: a 10 mm joint is 0.4 voxel [DERIVED DR §3d].
- A 10 × 3 × 0.6 m wall touches 2,250–3,255 engine bricks, a 5 m-diameter, 10 m tower with a
  conical roof 15,986, and a castle of four such towers and four walls 76,964, more than DE-3's
  64 k-brick envelope [DERIVED DR §3e]. Generation cost is **not measured**.
- Renumbering M4–M9 would have touched 247 milestone references in 22 files at `2f48f7d`
  (Options A).

**What the feature studies found.** Five studies serve the feature list. Each is a committed
research note under `docs/research/art/` with its scripts under
`docs/research/prototypes/art-video/`; frames, crops and audio derived from the videos are
deliberately not committed (amendments, research commit). Measured values are principle ranges,
never targets: our values come from our own models and data (§2.1).

- **R-VB** (`video-builder.md`): the builder interactions of the two Steam trailers, 60 fps.
- **R-VX** (`video-store-clips.md`): five Steam store clips, 20 fps (1 frame = 50 ms); its
  independent check's corrections (R-VX §9) replace the first values wherever they differ.
- **R-TB** (`timelapse-build.md`): the building in the owner's video JYEiXxkCae0, 30 fps.
- **R-VS** (`video-audio.md`): the trailers' sound at 48 kHz.
- **R-TA** (`timelapse-audio.md`): the timelapse's sound, with its independent check (R-TA §15).

The owner's longer video (YH6xfesGurc) was not fetched: YouTube's bot check refused this container
(Open items).

**The reviews.** Two independent reviews of revision 1 found 31 issues, all applied in revision
2; an independent check of revision 2 found 26 defects, and a critique tested the feature list's
maps; revision 3 applies both, and the findings of independent checks of its draft ("Revision
history").

**Sources and tags.** Tags follow the ADR README. Local forms:

- **DR** is the design research for this ADR, "Sketch-style procedural building in a destructible
  voxel world"; **PM** is "Plan map: the current milestone plan and the building prototype's
  dependencies". Both are dated 2026-12-16 and were written for this ADR. They are committed with
  it under `docs/research/` (Follow-up 1), so `[DERIVED DR §x]` and `[MEAS PM §x]` resolve there.
- **[C]** marks a Tiny Glade developer-authored statement (Steam store page or Pounce Light posts),
  quoted in DR §1 with its URL, for example https://store.steampowered.com/app/2198150/Tiny_Glade/.
- **[MEAS R-VB §x], [MEAS R-VS §x], [READ R-VS §x], [MEAS R-VX §x], [MEAS R-TB §x],
  [READ R-TB §x], [MEAS R-TA §x], [INFERENCE R-TA §x]** cite the five notes above.
- **[READ R-TQ §x]** cites ADR 0023's research note `docs/research/art/techniques.md` (ADR README
  tag table).
- `[MEAS ADR 0024]` is a check run for this ADR (commands under Verification); `[DERIVED ADR 0024]`
  is arithmetic done here, shown inline or in `docs/research/prototypes/art-stats/package_calc.py`;
  `[ALLOC ADR 0024]` is a test size or target set here, a pre-registered number and not a
  prediction; `[ASSUMPTION ADR 0024]` is a stated working assumption; `[EST r06 §4.3]` is r06's
  estimate.
- **R1-n** and **R2-n** name finding n (0-based) of the first and second review of revision 1;
  **K2-D0** to **K2-D25** name the defects of the check of revision 2. D1 to D4 in Options E's
  masonry row are DR's options ("DR's D2"), D1 and D2 in Appendix A are AU-3 gates, and any other
  bare Dn is a SYN decision.
- **Owner items 1–20** are the items of the owner's feature list, numbered as the owner numbered
  them; sub-features are **0a** to **20d** (§23.2).

## Options considered

### A. Where the new milestone goes and what it is called

| Option | Evidence | Verdict |
|---|---|---|
| Renumber M4–M9 to make room | 245 milestone references in 22 files, 114 in documents not rewritten (89 in ADRs 0001–0019 and 0022, 25 in SYN's frozen body); 63 more tokens are goal or critique ids (G-M4 …, c-gpu M5) that a rename must skip; `M10` is already a critique id (c-gpu M10) [MEAS PM §1.9]; 247 in 22 files at `2f48f7d`, the same 114 [MEAS ADR 0024] | rejected: a classifier would be needed, commit history would read wrongly, and M10 collides |
| Fold the prototype into M9 | M9's gate needs M8 hardware and human panels [READ SYN §6]; the owner asks for the prototype "as early as practical" | rejected |
| A decimal label, `M3.5` | `\bM3\b` matches "M3.5", so every word search for M3 returns it [MEAS ADR 0024] | rejected |
| A stable letter label, `M3b` (and `M4b`) | 0 occurrences in tracked text at `2f48f7d`; `\bM3\b` and `\bM4\b` do not match them [MEAS PM §1.9; re-run MEAS ADR 0024] | **chosen** |

Position: before M3 contradicts the owner ("after the GPU renderer"); after M4 would put physics in
front of the first playable build. Directly after M3 needs neither M2 nor M4 if its limits are
labelled as stubs (PM §0 item 3, §2.3). **Chosen:** M3b directly after M3; M4b, the character and
the sandbox under physics, after M4 and M3b.

### B. Where the building logic lives

| Option | For | Against | Verdict |
|---|---|---|---|
| A game crate, commands through `ScriptMsg` | GM-3's "0 engine-crate changes" | world castles in vx-gen (L1) could not use it; determinism lints and oracles are per simulation crate (ADR 0002 §6); opaque bytes in the journal | rejected |
| Inside vx-gen | already a deterministic generator crate | vx-gen is chunk-local world generation (ARCHITECTURE §3); interactive design state would tie M2 to the demo | rejected; vx-gen calls vx-build instead (§4, §22) |
| A new engine crate `vx-build` (L1 shared, Class I) and a new `Command::Design` | one generator for the player and for world castles; the genre-neutral parts (stroke fitting, masonry layout, roofs, verify-then-place) stay engine code and style rules stay data, as GM-3 allows (DR §3f) | a contract change in ARCHITECTURE §6.5; one more crate | **chosen** |

### C. Design representation (DR §3b)

Voxels only (strokes stamp voxels) cannot re-adapt: a later path gets no door, and undo becomes a
voxel diff. A design-intent layer that is simulation state and is realised as voxels can.
**Chosen:** the design layer.

### D. "No failure states" while everything is simulated (DR §3c)

| Option | Verdict |
|---|---|
| Cosmetic supports and levitation (Tiny Glade levitates unsupported stairs [C]) | rejected: contradicts physics-driven destruction (G-D2) and "everything destructible" (G-D1) |
| Treat built matter as anchored (a permanent scripted exception) | rejected: destruction would be scripted; allowed only as the named, temporary fallback of §8 |
| Verify, then place (G1–G4): clamped generator, constructive supports, a structural certificate bound to the state it checked, no implicit destruction | **chosen**; Proposed until B-BUILD-3 |

### E. Other choices, each compared in DR or found by the reviews

| Question | Options (source) | Chosen | Status |
|---|---|---|---|
| Live feedback while drawing | A1 commit on release; A2 stream drags; A3 ghost preview, then commit (DR §3a) | A3 | Proposed (lead decision) |
| Op that places generated masonry | many `Fill` boxes; N3 `BakeFragment`; a new `Place` op (DR §3e.1) | `Place` | Proposed (lead decision); bytes specified by ADR 0020's revision (§8) |
| Construction order | O1 support-ordered slices; O2 construction anchor; O3 temporary supports (DR §3e.3) | O1 with O3, O2 as named fallback | Proposed until B-BUILD-4 |
| Masonry | DR §3d's D1 visual joints; D2 mortar voxels and a `Masonry` pattern; D3 joint-flag plane; D4 unit-aware BCG | DR's D2 | Proposed until B-BUILD-7 |
| Editing a damaged design | B1 heal; B2 three-way merge; B3 ruin freeze; B4 explicit repair (DR §3b) | B2; B4 as a tool; B3 as fallback | Proposed (lead decision) |
| Undo | U1 compensating command; U2 rewind; U3 construction-only; U4 rewind ring (DR §3g) | U1 in stack order; U4 for destruction through `Rewind`; U2 as tooling | U1 Proposed (lead decision); U4 Proposed until measured |
| Character | a dynamic body in vx-rigid; a kinematic controller crate (DR §3f; r06 §4.3) | kinematic controller, `vx-character` | Proposed until B-CHAR-1 |
| Generation latency | a due tick per command (revision 1); one build queue with cumulative due ticks (R1-4) | the build queue (§6) | Proposed until B-BUILD-2 |
| Focus points of one player | the build anchor and the character both active (revision 1: two simulation windows, R1-11); one active point, switched by a journaled `SetFocus` | one active point (§13) | Proposed (lead decision) |

### F. Where the M3b sandbox stores its world (PM §2.3)

M1's `VoxelWorld` (LOD 0 only, at most 2¹⁵ voxels = 819.2 m per axis, one synchronous apply, no
persistence) suffices for a sandbox of diorama size [DERIVED PM §2.3 from ADR 0020 §4]. Waiting
for vx-world (M2) would chain the prototype to the critical path. **Chosen:** `VoxelWorld` in M3b,
vx-world from M4b.

## Decision

### 1. Scope (owner instruction; Accepted)

The flagship demo is a cozy building-and-destruction sandbox, as quoted under Context. Its
pillars:

1. **Draw, and it builds.** Gridless sketch building of walls, paths and towers; the engine adds
   bricks (masonry), doors, roofs and supports; there are no failure states.
2. **Everything built is matter.** Built structures are ordinary 2.5 cm voxels: destructible, with
   physics-driven collapse and persistent rubble.
3. **Walk through it.** Third person with an animated character, first person, a top-down builder
   view and a free camera, at human scale, through what the player builds and through a city.
4. **One deterministic world.** Building, destruction and walking are replays of a journal of
   Commands (ADR 0002, ADR 0017).
5. **It sounds like what it is.** Physically based audio from simulation events (AGENTS.md rule 9).
6. **Our own identity.** A cozy, hand-crafted look in our own visual identity (ADR 0023).

### 2. Identity and originality

- The demo is our own game, with its own name, visual identity, UI, procedural rules, audio and
  content. ADR 0023 decides the look. The name is the owner's decision (ADR 0023 Open items); the
  UI and its font need a later ADR (planned ADR: UI and font, before M9; §24).
- From Tiny Glade we take transferable principles only: gridless strokes; many small rule-based
  generators; derived features (doors, supports) that re-adapt; no failure states; a toy-box tone
  ("more of a toy box for making dioramas" [C, DR §1.1]); and the builder-feel principles of §2.1.
  From Elden Ring: a vast open world with castles and landscapes, explored in third person
  ("explore the open world and its dungeons from a third-person perspective" [READ Wikipedia
  "Elden Ring", raw text, 2026-12-16]).
- Never copied: assets, buildings, locations, landmarks, characters, UI, audio, levels, rule
  tables, curves, timings or visual identity. No reference screenshots, frames, crops or sounds
  enter the repository (AGENTS.md §1; XC-10, §8.1). Measured values from the studies are
  principle ranges. Our defaults are our own choices; where one coincides with a measured value,
  it is a round value chosen for its own stated reason, never a copied timing (BF-3's 400 ms is
  the end of R-VX §9 M8's 0.40–0.45 s and M9's 0.3–0.4 s and of R-VB §6 P3's 21–24 frames; BF-1's
  2 of 3 frames is R-VB §6 P1's 40 Hz refresh).
- Not adopted: the reference's radial colour menu [MEAS R-VB §3.8] (ADR 0023 §18; §13.1).
- Our differences are deliberate and visible: supports carry load (§9); removing a support with a
  destruction tool can collapse what it held; built matter fractures along its joints (§10); first
  person collides with what was built, which Tiny Glade's first-person mode does not [C, DR §1.2].

### 2.1 Builder feel: principles and defaults (BF-1 to BF-9)

"The builder should feel like tiny glade" (§23.1) is read as transferable principles measured on
the Steam trailers (60 fps; R-VB §6 P1–P9) and the store clips (20 fps; R-VX §6 and §9, whose
check values replace the first ones). The measured ranges are samples, not targets, and stay in
those notes; each principle below has our rule, our default and its check. Defaults are style data
with hot reload; those that change simulation (slice pacing) enter through `SetConfig` and
`build_rules_hash` (§14). Our curves come from our own models; the owner tunes them at SB-16 and
SB-17 (§19, §20). ADR 0023 §2.1 holds the look-in-motion principles.

- **BF-1 Preview latency** [MEAS R-VB §6 P1; MEAS R-VX §9]. The ghost updates in the frame that
  shows the input; the generated end never trails the pointer; geometry refreshes on at least 2 of
  every 3 frames, a floor that lets the one ghost job in flight (§6) miss a frame under load
  without ever being more than 1 frame late. Check: PL-6.
- **BF-2 Readable at once; built over time.** Measured: wall bodies commit at full height
  [MEAS R-VB §6 P2]; a building completes in 8–9 frames (0.40–0.45 s) [MEAS R-VX §9]. Rule (our
  own design for owner item 6): the committed element's ghost stays drawn over every unit not yet
  placed, so the structural result is readable on the commit frame; the first slice lands within
  DE-3's 2 frames; units then land as a wave front along the stroke (§8) and never block the next
  input. Default: `v_front` = 10 m/s along the stroke (0.167 m per tick), course lag 2 units, at
  most 32 units per tick per element [ALLOC ADR 0024]. At a 0.40 × 0.20 m unit pitch a 10 × 3 m
  wall (375 units) completes in 2.12 s (128 ticks) and a 30 × 4 m wall (1,500 units) in 4.52 s
  (272 ticks) [DERIVED ADR 0024]. Tuning range 4–20 m/s [ALLOC ADR 0024]: 5.30 and 11.30 s at
  4 m/s, 1.06 and 2.26 s at 20 m/s [DERIVED ADR 0024]. The wave is slower than the reference's
  completion by design; readability, input and structure are protected instead. Check: PL-1.
- **BF-3 Ordered cascades** [MEAS R-VB §6 P3; MEAS R-VX §9]. Tiles and other repeated surface
  units are placed by slices in the real build order (eave to ridge, bottom to top); the roof's
  height eases out. Default: a roof completes in 400 ms from 50 ms (3 ticks) after the last course
  below it [ALLOC ADR 0024], whatever its size up to the per-tick cap; 400 ms is 24 ticks, so each
  of a cottage roof's 12–14 tile courses (§7 rule 5) gets 1.7–2 ticks and the eave-to-ridge order
  stays visible [DERIVED ADR 0024: 24 ÷ 14, 24 ÷ 12]. Check: PL-1.
- **BF-4 Easing and overshoot by class** [MEAS R-VB §6 P4; MEAS R-VX §9: structures 0 px; UI pops
  scale about their anchor (M11)]. A damped spring x(t) with damping ratio ζ and peak time t_p per
  class; masonry and timber never cross their final extent; pops scale about the unit's support
  point. Defaults [ALLOC ADR 0024]: vegetation shells ζ = 0.60, t_p = 400 ms (9.5 % overshoot, 2 %
  settling 679 ms = 41 ticks); UI ζ = 0.45, t_p = 150 ms (20.5 %, 379 ms = 23 ticks); masonry
  settle 100 ms (6 ticks), at most 133 ms (8 ticks) [DERIVED ADR 0024]. Principle ranges kept as
  notes: vegetation 5–15 % (ζ 0.690–0.517), UI 15–30 % (ζ 0.517–0.358) [DERIVED ADR 0024].
  Check: PL-3.
- **BF-5 Detail as a fast local reaction** [MEAS R-VB §6 P5; MEAS R-VX §6, §9: a door's first
  change within 1 frame of contact]. Derived detail (doors, stairs, supports, lanterns) is
  generated in the same commit and its slices start within 10 ticks (167 ms) of the contact;
  discrete type switches are allowed; no detail animation is longer than the roof cascade;
  dependent details follow their host (§7 rule 8). Check: PL-11.
- **BF-6 Removal reads as instant** [MEAS R-VB §6 P6: no debris]. Removal slices finish within 18
  ticks (300 ms) [ALLOC ADR 0024]; material debris is our own addition (§8.1), short (life
  0.3–1.0 s [ALLOC ADR 0024]) and never hides the result. Check: PL-4.
- **BF-7 Restraint** [MEAS R-VB §6 P7; MEAS R-VX §9]. The motion of the built thing is the main
  feedback; no camera nudge on ordinary placement; nudges, puffs and sounds are small accents
  (§13.3). Check: PL-16.
- **BF-8 Asymmetric camera moves.** Measured: flights ease in over about 0.47 s (about 28 frames)
  and out over about 4 s [MEAS R-VB §6 P8]. Rule: a short start and a long, gentle arrival.
  Default for the swoop (§13.2): 2.5 s total, 0.4 s ease-in, 2.1 s ease-out [ALLOC ADR 0024]; our
  own curve. Check: PL-17.
- **BF-9 Direct manipulation** [MEAS R-VB §6 P9; MEAS R-VX §6, §9]. One handle per parameter,
  fading in over 150 ms and out over 100 ms [ALLOC ADR 0024]; the pointer is locked during value
  drags and the geometry follows it rigidly; no menu reaches a design parameter; no radial menu
  (§13.1). Check: PL-8.

**Measured reference against our own design.** The behaviours below are absent from the studied
videos; they are our own design for the owner's items and are labelled so. Each is constrained by
what was measured: the structural result is readable on the commit frame (PL-1 (iii)), input is
never locked (PL-6 (iii)), and structures never overshoot (PL-3).

| Behaviour (sub-feature) | In the studied videos | Ours |
|---|---|---|
| Walls rise brick by brick (6a) | walls commit at full height in 1–3 frames [MEAS R-VB §6 P2] | wave front of slices, §8 |
| Fences pop up post by post (6d) | posts appear at full height [MEAS R-VB §6 P2] | posts by the same wave, 0 crossings, §7 rule 9 |
| Debris on removal (7a) | erase in 1 frame, no debris [MEAS R-VB §6 P6] | material debris, life 0.3–1.0 s, §8.1 |
| Undo plays removal in reverse (7b) | undo not shown [MEAS R-VB §6 P6] | reverse slices and reversed debris, §8.1 XC-3 |
| Stairs on slopes, ivy, path wear (9b, 9c, 9e) | not visible as behaviours [MEAS R-VB §6 P5]; stairs and climbers in finished scenes [READ R-TB §4] | §7 rules 12, 13, 15 |
| Destruction and collapse (13) | none | §10, §10.1 |
| Weather as a toy (16) | none | §10.2 |

### 3. Look, world and scale

- **Look** (ADR 0023): Tiny Glade-style, a cozy hand-crafted miniature-diorama look. Style
  parameters are data (palettes, grading, material parameters, procedural rules) and hot-reload
  (AGENTS.md §1; ADR 0023 §14). This ADR does not decide the look: light, atmosphere and grade
  are ADR 0023 §6; materials and weathering are ADR 0023 §7 and §7.1, smoothness ADR 0023 §8,
  vegetation ADR 0023 §9, weather and ambient life ADR 0023 §10, the look of destruction ADR 0023
  §11.
- **World:** the M9 demo world is an open world in the spirit of the owner's Elden Ring reference:
  landscapes, castles, ruins and a city, made by our own generators from a world plan (ADR 0023
  §12 is the world reference: castle typology, landforms, vista rings). Castles,
  ruins and the city use the **same vx-build rules the player uses** (§4), driven by vx-gen, so a
  generated castle is ordinary design-realised matter that the player can walk through, damage and
  extend.
  - World structures are not verified at run time, because chunk generation cannot run L2 (a
    chunk is a pure function of seed, `gen_hash`, plan and key, ADR 0017 §5). The world-plan
    build certifies each planned structure offline with the full RBSM f64 reference at G3's load
    case (§9) and records the certificate in the plan, inside `gen_hash`. Ruins are generated as
    damage applied to a certified structure, and the result is certified again. SB-20 checks
    that planned structures stand when they enter the simulation window (M9).
  - When a planned structure first enters the simulation window, its element records enter the
    design tables with their plan ids and certified values (§5), so the player can edit it like
    any other element. The planned ADR: World plan specifies the details (§24;
    Follow-up 7).
- **How they combine:** the world's structure and scale come from the world reference; its
  appearance (materials, masonry and roof shapes, palette, grading) comes from the look. Lighting
  and atmosphere technology (GI, sky, clouds, volumetrics, path tracing) is unchanged (ARCHITECTURE
  §1, G-G1 to G-G7).
- **Scale:** human scale. "Miniature diorama" is a look, not a scale. Doors, paths, stairs and
  streets are sized from the character record (§13); buildings follow ADR 0023 §13's human-scale
  grammar. The style must hold at eye level, from the builder view and across long vistas.
  Tilt-shift depth of field is used in the overhead builder view only (owner item 5; ADR 0023 §5),
  never in the free, third-person or first-person cameras; those two eye-level cameras may use a
  subtle depth of field with an untilted focal plane (the owner's ruling of
  2026-12-16T07:52:48Z, "eye-level blur is fine, keep it subtle"; ADR 0023 §5).

> Sub-features of items 1–5 have their home in ADR 0023 (§23.2); this ADR cross-references them
> where the sandbox touches them: time of day (§13.1), wetness and soot (§10.2), smoke (§7), birds
> (§15), view distance and water (§24), pop-in (§17.1), tilt-shift in the builder view and photo
> mode (§13.5).

### 4. Crates, layers and duties

New crates (layers per ADR 0003; edges listed in ARCHITECTURE §3 and acyclic, ADR 0019 L3):

| Crate | Layer | Responsibility | Workspace deps | External | First milestone |
|---|---|---|---|---|---|
| `vx-build` | L1 shared | Design-element records and style schema; the character record (§13); clamping; derived features (doors, stairs, roofs, supports, junctions, access) and the rules for fences, trees, ivy, lanterns and path wear (§7); masonry layout; realisation into brick payloads, LOD-direct beyond the LOD 0 window (§5); work estimates; `build_rules_hash`. Pure Class I code (ADR 0002 §4): integer or fixed point, `dmath` only, Morton or id order | vx-core, vx-voxel, vx-material, vx-reflect | — | M3b |
| `vx-character` | L2 simulation | Kinematic character controller: capsule in fixed point against voxel occupancy, step-up, ground probe, depenetration (§11); footstep events | vx-core, vx-voxel, vx-build, vx-reflect | — | M4b |
| `game-sandbox` (working name until the owner names the game) | L4 apps | The demo game: sketch UI, gestures, cameras and the swoop, photo mode, the replay UI, the toys' input, style and world-plan data, owner-run entry points. No simulation code | vxe, vx-sim, vx-build, vx-platform, vx-render, vx-raycast, vx-reflect, vx-json, vx-core | — | M3b |

- vx-build counts as a simulation crate for ADR 0002 §6's bans and DT-8's lints and crate-graph
  test: no camera, render or platform types.
- vx-build holds the character record, so that vx-build's rules and vx-character read one record;
  the edge vx-character → vx-build points down (L2 to L1, ADR 0003).
- game-sandbox builds `Command::Design` values, a vx-sim type (ARCHITECTURE §6.5), and does camera
  math with vx-core types, so both are listed edges (ADR 0019 L3).
- game-sandbox is SYN §6 M9's "game crate", in L4 where r06 §6.1 places `game_*` crates. It lives
  at `crates/game-sandbox`, so the workspace's `members = ["crates/*"]` covers it.

Existing crates that gain duties:

| Crate | New duty | Milestone |
|---|---|---|
| vx-voxel | `EditOp::Place` (§8), specified by ADR 0020's revision or a follow-up ADR | M3b |
| vx-material | a `Masonry` value of `PhysMaterial.pattern` (freeze item F3) and `phys_class` per `MaterialId` (freeze item F1), requested of ADR 0025 (§22); mortar and stone materials as data; the extension fields of freeze items F7 and F8 | M1 (schema values); M4 (semantics, implemented in vx-struct per the masonry ADR; ADR 0023 §11 item 1 (a)–(c)); M4b (tested on built structures, B-BUILD-7); M4b+, M5, M6 (extensions) |
| vx-entity | design-element, build-anchor, focus and character tables (ADR 0018 §4) | M3b |
| vx-sim | stage 0 (§19): T1 Design and Edit commands, T2 stub, T3 apply on `VoxelWorld`, T8, T9; the full pipeline at M4; the character, its T7 depenetration and verify-then-place at M4b; the module `vx-sim::weather` (`SunState`, `WeatherState`, changed only by journaled Commands; §10.2): `SunState` with its Commands (test Commands included) and `WeatherState`'s cloud coverage at M5 (ADR 0023 §6 items 14 and 16), rain and the slow world processes (§7 rules 13, 15) on the M4b+ track. New edges: vx-voxel, vx-build, vx-character | M3b, M4, M4b, M5, M4b+ |
| vx-platform | window and input: winit 0.30 behind the platform trait (ADR 0003) | M3b |
| vx-gpu | surface and swapchain presentation: format, present mode, resize, lost or outdated surface | M3b |
| vx-render | P7 UI pass and a minimal display transform; a ghost overlay through P2's proxy path (M3b); P6 (M4b), holding build debris and puffs until vx-fx exists; P5 TAAU and P7 post: AgX, ADR 0023's look transform, depth of field (tilt-shift in the builder view only; a subtle untilted DoF in the eye-level views), bloom (M5); the photo session's path-tracer accumulation (§13.5; M5) | M3b, M4b, M5 |
| vxe | the interactive runner loop (platform thread, fixed 60 Hz ticks, interpolation, ≤ 4 ms main thread) as a library target that game crates use; the binary stays the headless and VXP runner (M3b); the photo session: pause, frozen t, presentation-only overrides (§13.5; M5) | M3b, M5 |
| vx-test | FLIP port and goldens (M3); BS1 session files replayed through vxe and replay verification (M3b); scenario runner and VXP sessions (M7) | M3, M3b, M7 |
| vx-anim | rigid-parts character baseline (M4b); foot planting and leaning (M4b+), hands brushing walls (M9), presentation only (§13.4); bone fragments with a joint seam splat, r06's default (M9) | M4b, M4b+, M9 |
| vx-epoch | `BuildFx` records (§8.1), the environment part and attribute-plane deltas, as requested of ADR 0021 (freeze items F2, F4, F5; §22) | M1 (ids), M3b, M4, M4b |
| vx-fields | the wetness plane inside the simulation window at 15 Hz (§10.2); fire and its coupling to wetness (§10.2) | M4, M4b+ |
| vx-rigid | hammer impulses as transient loads and catapult projectiles (§10.1) | M4b, M4b+ |
| vx-gen | castles, ruins and the city from the world plan through vx-build (edge vx-gen → vx-build) | M9 (§22) |
| vx-space, vx-nav | vx-space first serves vx-audio-prop's air graph (M6); both serve navigation in the demo world (GM-1, M9) | M6; M9 |

- No new third-party dependency. winit and wgpu stay Planned until the commits that add them
  (ADR 0019 L23); winit 0.30 alone is 83 crates and 26.0 s / 41.4 s for a clean debug / release
  build [MEAS B-0001]. The UI font is data (a glyph atlas decoded by vx-image) with its licence
  recorded (planned ADR: UI and font, §24).
- **`vx-fx`** (L2 presentation; planned, decided by the planned ADR: Cosmetic effects and ambient
  life, §24): build and removal debris, puffs, motes, pollen, birds, chimney smoke and settle
  motion. It reads the epoch's `BuildFx` and event records and is never read by the simulation.
  Until that ADR, these effects live in vx-render P6.

### 5. Design-intent layer and voxel realisation

| Layer | Content | Authority | Persistence |
|---|---|---|---|
| Design | elements (Wall, Path, Tower, and child support elements added by the ladder, §9) with Q8 geometry, parameters, style id and style version, a stable design id, seed, revision, the captured inputs below and the certified values; the design-op history; the active focus point | simulation state: vx-entity tables declared with `vx_reflect::record!` (ADR 0018 §4) | in checkpoints (ADR 0017 §3); its own hash lane (ADR 0018 §6) |
| Derived features | doors, openings, stairs, roofs, supports from G2, footings above their recorded bottoms, junctions, joints | recomputed from element records, never stored; the parts that depend on the world or on verification are captured into the records (below) | — |
| Realisation | voxels in the world, written by `Place` ops | the world | world deltas in checkpoints |

- **Realisation is a pure function** of (element records, style version, rules version, seed,
  region) and reads no world state. It can be evaluated for any region, so vx-gen can realise
  world castles chunk by chunk with ADR 0017 §5's gather pattern.
- **Captured inputs.** Every input that depends on the world, or on verification, when an element
  is created or changed is written into its record (by T1, or by the verification step of §9) and
  is checkpointed state from then on:
  - the footing bottom of each masonry column (Q8), found through loose voxels (§7), and the
    loose voxels a footing replaced (`ReplaceLoose`, §8), recorded with the op in the design-op
    history (simulation state);
  - the path's draped height profile (Q8) and its stair runs (§7);
  - reinforcement added by the ladder (§9), as child support elements with explicit geometry;
  - the parameter values actually realised (the certified values, §9).

  The old realisation R regenerated for a merge, an undo or a removal therefore equals what was
  placed (R1-2).
- **Style versions.** Each element records the style version it was realised with. A `SetConfig`
  that changes simulation-relevant style data applies to elements created or changed after it;
  older versions stay loaded while any element references them (§14).
- **Stable design ids.** Randomness and identity in the rules use a stable design id: the
  world-plan id for vx-gen elements, and the creating command's (tick, source, seq) for player
  elements. The `EntityId` is never a rule input.
- **Regeneration scope** comes from a deterministic spatial index keyed by the Morton keys of the
  chunks that each element's influence region touches, kept as sorted vectors (no `HashMap`
  iteration, ADR 0002 §6). A design change regenerates the elements whose influence regions it
  intersects, in element-id order.
- **Provenance** is regenerate-and-compare: the old realisation R is regenerated from the old
  records when needed (§11), restricted to the slices actually applied if the op was unfinished
  (§12). `BrickId` generations cannot serve; they are presentation-only and 16 bits (ADR 0006 §1).
  If B-BUILD-2 shows the second generation is too costly, the alternative is a simulation plane
  keyed by `BrickKey`, which would need its own ADR.
- **Glue:** elements that touch become one connected structure for the structural solver (§9).
- **Style apart from massing.** An element's record keeps its massing (geometry, structural
  parameters, unit layout and each voxel's `phys_class`: everything the supports, the
  certificate and the solid mask depend on) apart from its style (the material chosen within each
  voxel's `phys_class`, tints and per-piece variation; ADR 0023 §7). A `Restyle` (§6) changes style
  only, so the certified values stay valid and no verification runs (PL-24).
- **LOD-direct realisation.** Beyond the LOD 0 window, realisation writes coarse levels directly
  from the element records, as ADR 0023 requires of vx-build (§22 point 7), so a distant castle
  needs no LOD 0 voxels; inside the simulation window LOD 0 voxels are the authority. ADR 0023
  §12's LOD-direct report and B-REP-MASONRY test the result.

### 6. Sketch Commands and deterministic generation

- A new engine `Command` variant (ARCHITECTURE §6.5), `Design(DesignCmd)`, with `Add { kind, geom,
  params, style, seed }`, `Edit { element, geom, params }`, `Remove { element }`, `Undo`, `Redo` and
  `MoveAnchor { to }`; from M4b also `Repair { element }`, `SetFocus { anchor | character }` and
  `Rewind { to_tick }`; on the M4b+ track `Restyle { element, style }` (below) (names illustrative).
  The toys and weather enter as their own journaled Commands (§10.1, §10.2). Geometry is in Q8 voxel
  units (1/256 voxel), ADR 0020 §7's convention; nothing downstream sees UI floats.
- **Commands are journaled; derived ops are not** (ADR 0017 §2): replay re-derives every `Place`
  op. Commands come from the UI when a stroke is released (A3) or from a recorded session file
  through vxe (VXP from M7); both are stamped tick + 1 and sorted by (source, seq) (ADR 0018 §3,
  §5).
- **G1 clamp:** every command is clamped into the rule domain (§9) by a pure function in vx-build.
  The UI clamps for display; the simulation clamps again and never trusts the UI.
- **Live feedback: the ghost (A3; sub-feature 8a, BF-1).** While the player draws, the game crate
  runs the same generator in a coarse mode (units as boxes) against the last completed tick's design
  and draws the result as a ghost overlay: the pending element's units translucent and desaturated,
  with no outline, updated in the frame that shows the input. It is one coalesced job on the
  background queue (a newer stroke state replaces a queued one), at most one in flight; its latency
  under streaming load is measured by B-BUILD-2, and if it misses its bound a priority class for the
  background queue goes to ADR 0018's revision. Its cost counts in PF-4's background-work budget,
  the streaming-target row, whose jobs run below tick priority (§16; XC-5, §8.1); B-BUILD-2 and
  B-GHOST-1 record the cost and the latency from input to ghost, and PL-6 bounds it outside
  destruction windows (inside them the lag is reported). The ghost never writes simulation state;
  only the committed command is journaled. Both modes call the same functions, and SB-2 tests both.
- **The build queue.** T1 applies the design change and appends a regeneration job to one build
  queue, in command order. The job's due tick is

  d_i = max(t, d_(i−1)) + max(1, ⌈w_i ÷ Q_b⌉),

  where t is the current tick, d_(i−1) is the due tick of the previous job in the queue (t if the
  queue is empty), w_i is the job's work estimate and Q_b is the build quota per tick. w_i counts
  every realisation the job computes: R and R′ for a merge, R and R″ for an undo (§11, §12).
  Jobs run in queue order as fixed-latency jobs (`launch_fixed(due, …)`, ADR 0018 §1) within Q_b
  per tick. The work due by any tick is therefore at most Q_b per tick since the queue was last
  empty: a burst of strokes takes more ticks, not frame time, while real costs stay within their
  estimates (R1-4). If a job's real cost exceeds its estimate, the tick blocks at the due tick and
  counts a hitch (ADR 0018 §1); B-BUILD-2 sizes the unit costs so that this does not happen, and
  its pass rule allows 0 build-queue or verification-queue jobs late at their due tick on BS1 and
  BS2 (Verification). Queue depth and Σw are work meters.
  At the due tick the result becomes `Place` ops, admitted in T2 (§8); from M4b it first passes
  verification (§9).
- **The work estimate** is deterministic: the bricks met by each element's bounds, like ADR 0020
  §7's estimate. Generation is not charged to the tick's edit budget: its cost is not measured,
  and if it resembled r05's terrain generator it would be about 10× the apply cost [DERIVED DR
  §3e; an analogy, not an estimate].
- **Build quota and unit costs** are new `SimProfile` values in work units (ARCHITECTURE §6.1),
  **TODO**, sized by B-BUILD-2 inside LOW's headroom at the streaming target (§16). M3b runs on
  stage-0 values recorded in its sessions (§19 stub 8). Proposed.
- **Per-op envelope:** one `Place` op realises one element and touches at most 64 k bricks, DE-3's
  envelope [ALLOC ADR 0024 from DE-3], counted over every brick the op writes: bricks(R) ∪
  bricks(R′) for a merge, bricks(R) ∪ bricks(R″) for an undo. The G1 clamp enforces it. A move
  whose union exceeds it becomes a removal op and an addition op, in that order (R1-18). A
  command that regenerates several elements emits one op per element, in element-id order.
- **Determinism:** generator arithmetic follows ADR 0002 §4; randomness is
  `hash(seed, design id, unit coordinates, purpose)` with the stable design id of §5; iteration is
  in Morton or element-id order.
- **Restyle (our own command; R-TB's place-then-restyle cycles).** The timelapse shows ten cycles
  of placing a building and restyling it within 2–10 s of video [MEAS R-TB §3.3], and the store
  clips show a material preview on hover within 1 frame [MEAS R-VX §9]. `Restyle` changes only an
  element's style (§5): T1 records the new style and emits one `Place` op in mode
  `IfEquals { expected = R }` whose payload is R with each voxel's material remapped to the new
  style's material of the same `phys_class` (ADR 0023 §7's material remap within one
  `phys_class`). The G1 clamp keeps a voxel's material where the style offers none of that class.
  No verification job runs and no derived-feature or support rule is evaluated beyond
  re-realising R; the solid mask and every `phys_class` are unchanged; `Undo` restores R exactly;
  the hover preview uses the ghost path. PL-24 checks it. Scroll over a hovered element cycles its
  variants (§13.1).

### 7. Procedural rules

Rule parameters (unit sizes, spans, slopes, clearances, risers, load factors, safety factors,
spacings and shares) are style data loaded through vx-reflect, and the character record (§13)
supplies the human-scale values. Changes that affect simulation enter only as `Command::SetConfig`
(ARCHITECTURE §5.4). There are no hidden constants (r03 §8 risk 2: "Any 'game multiplier' must be
explicit data, not hidden constants"). vx-build owns every rule below; vx-gen calls the same
rules for world structures (§3). Rules 8, 11, 12 and 14 follow relationships seen in the
timelapse's finished village [READ R-TB §4]; the parameters are ours.

1. **Walls:** a Q8 plan polyline at a base height, with height, thickness, style and seed. Wall
   crossings, corners and wall-tower junctions have junction rules. **Smart corners (8c):** two
   strokes whose ends meet within w_c = 0.5 m and whose directions differ by at least
   θ_corner = 30° form a corner with a proper bond; an end within r_join = 0.5 m of another wall
   joins it as a T-junction [ALLOC ADR 0024]. The stroke fitter that feeds these rules is §13.1's;
   PL-7 checks a junction corpus for gaps and overlaps.
2. **Paths:** a Q8 polyline with a width, realised as paving draped on the terrain surface (its
   height profile is captured into the record, §5), placed into air only (G4). Where a path
   crosses water, a bridge element with arches from the span rule (rule 6) is derived.
3. **Towers:** centre, radius, height, wall thickness and roof parameters. A closed wall loop is a
   building footprint.
4. **Masonry (bricks):** running bond, with perpends offset between courses ("perpends should not
   be contiguous across courses" [READ Wikipedia "Brickwork", raw text, 2026-12-16]).
   - **Every bed joint lies in a voxel layer with y ≡ 7 (mod 8)**, the top layer of an engine
     brick, and the course pitch is a multiple of 8 voxels (20 cm). Walls are vertical, so this
     works for any gridless plan, and the BCG's vertical bonds then are the bed joints, masonry's
     main failure planes [DERIVED DR §3d].
   - Joints are 1 voxel (2.5 cm), since a real 10 mm joint is 0.4 voxel, so units are chunkier
     than real bricks. With a 16 × 8-voxel pitch (37.5 × 17.5 cm units) mortar is 18.0% of the
     face, against 17.2% for real brickwork [DERIVED DR §3d].
   - Mortar is its own material. Unit sizes and tints are style data (ADR 0023 §7); ADR 0023's
     requirements on vx-build (§22 point 7) apply.
   - **Finishes and accents** (style data; sizes ADR 0023 §4, advisory from R-OI): plaster or render
     over masonry, with exposed stone where wear would show it (a share of about 0.10–0.15 of the
     finished face, gathered at the base and beside openings; no isolated stones high on a face by
     default); quoins at corners (heights on the course lattice, 16–40 voxels; faces 22–32 voxels);
     a string course of one 8-voxel course; voussoirs of 16–24 voxels on arches (rule 11). Every
     quoin, voussoir and exposed stone is a piece with its own tint (ADR 0023 §7); finishes take ids
     below what they cover (ADR 0023 §8). The exposed-stone region is a function of the design's
     finish and opening regions, so it needs no search (ADR 0023 §7 content rule 2).
5. **Roofs:** a tower roof is a radial profile (a cone or another profile curve). A convex footprint
   gets a hip roof whose height is slope × the minimum, over edges, of the distance to the edge's
   line; for convex footprints this lower envelope of edge planes is the straight-skeleton roof,
   cheap and exact (DR §2.2). Non-convex footprints get a straight-skeleton roof with exact
   fixed-point predicates (Proposed until its rule tests pass); until then, in M3b, a flat roof
   labelled `// STUB:`. Pitch ranges are style data (ADR 0023 §14). **Tiles** (style data; ADR 0023
   §4, §7): a running bond of pieces ≥ 2 voxels thick on a closed deck, with whole-voxel offset
   jitter (±1 voxel), size jitter (CV 0.05–0.10) and rotation 0 until O7; about 12–14 courses on a
   cottage slope; turret and cone roofs use tiles 1.2–1.5× the main roof's (advisory, R-OI).
   **Chimneys:** one or two per house unit at a gable or party wall [READ R-TB §4]; each has a smoke
   emitter whose density is style data (ADR 0023 §10; sub-feature 4c) and courses of 16 voxels, the
   one course multiple of 8 in the advisory 30–45 cm, with two stones per course (advisory, R-OI).
6. **Supports and footings:** footings fill from a wall's base down to the ground; piers and
   arches carry walls over gaps at spacing ≤ the style's maximum span; corbels, brackets or posts
   carry overhangs; raised elements get columns. Spacing comes from mechanics with an explicit
   safety factor (G2). For scale, PH-3's cantilever rule gives 0.58 m at f_t = 0.1 MPa,
   ρ = 2,000 kg/m³ and h = 0.2 m [DERIVED DR §3c]; f_t is a parameter to be sourced, not a claim.
   - Footings and the ladder's columns extend down through loose voxels to the first non-loose
     world voxel; that bottom is captured into the record (§5). Footing slices use a third
     `Place` mode, `ReplaceLoose` (§8): each voxel of the footing volume that is air or loose is
     written as footing material and its bit in r03 N8's sparse loose plane is cleared; other
     voxels are skipped. The replaced loose voxels are recorded with the op in the design-op
     history (simulation state), so `Undo` restores them, and the mass ledger books them as a sink
     and the footing matter as a source (DE-7). The cure time is 0 until the M4b ADR sets one
     (R1-5). G3 verifies the result.
   - Elsewhere, baked rubble that a slice builds around keeps its loose flag.
7. **Access:** every walkable raised element (wall walk, tower top) gets stairs or a ramp from the
   nearest path or door, sized by the character record; B-WALK-1 checks reachability.
8. **Dependent details follow their host.** Details derived from an element (doors, lanterns,
   ivy, supports, chimneys) are generated, moved and removed in the same op as their host, so a
   removal or `Undo` takes them with it and restores them exactly; decorations disappearing with
   their anchor is what the store clips show [MEAS R-VX §6].
9. **Fences (6d):** a wall style with posts at a style spacing and rails between them, built post
   by post along the stroke by the same wave front (§8); each post rises over at most one unit
   height with 0 crossings of its final extent (our own design, §2.1). Edge treatment by context
   (a path at the rural edge gets a fence, a water edge a railing, a stone terrace or bridge a
   parapet) follows the timelapse [READ R-TB §4]; spacings are ours. Data only.
10. **Trees (6c):** an element placed in growth order: trunk by height, branches by distance from
    the trunk, crown shells. The elastic overshoot is presentation (BF-4, §8.1; ADR 0023 §9). Crowns
    are built from 3–6 rounded lobes, a leaf-cluster level of about 0.2–0.4 m (an inferred fourth
    level, ADR 0023 §9) and leaves as the foliage volume's relief, or as voxel leaf cards of ≥ 6–12
    voxels only if B-VEG adopts them; trunks widen continuously toward the base (style data).
11. **Doors (9a):** where a path meets a wall at ground level (the path within one step height of
    the wall's base): where the path's centre curve crosses the wall's centre curve, or ends on
    the wall's footprint (owner item 9, "doors where paths meet walls"). Doors face their path
    [READ R-TB §4]. The opening has the path's width, clamped to [door min, door max]; clear height
    and minimum width come from the character record (§13). A lintel spans short openings and an
    arch longer ones, with a pier where an arch exceeds its span rule. A path wider than the
    door maximum, or one that runs through a building, becomes an archway or arcade
    [READ R-TB §4]. PL-11.
12. **Stairs (9b):** where a path's slope exceeds the character record's maximum walkable slope,
    that run of the path becomes stairs. Risers are at most the style's maximum riser, which is at
    most the step height; the default style's maximum riser is a stage-0 value in vx-build's
    character record (§19 stub 9), below 25 cm. Until the character ADR adopts a riser cap from a
    cited building-code or ergonomics source, risers stay below 25 cm [ALLOC ADR 0024]. Treads and
    widths come from the character record and the style (R1-13). Where stairs cut into the terrain,
    the excavated voxels are removed as booked mass, the one exception to G4's "into air only" (from
    M4b); the terrain profile used is captured into the record so that realisation stays pure (§5).
    PL-12.
13. **Ivy (9c):** on hosts whose material has `ivy_host` (freeze item F7), placed as voxels by the
    generator; growth over time by the slow-process scheduler (XC-6, §8.1). The keep-out volume is
    each opening's clearance volume and every walkway: ivy may frame a door outside the clearance,
    as climbers around doors in the timelapse do [READ R-TB §4]. The look is ADR 0023 §9's.
    **Climbing roses** and other flowering climbers follow the same rule with a flowering climber
    material: stems ≥ 2 voxels (ADR 0023 §8 item 6) and flower heads of 6–16 voxels (advisory, R-OI;
    ADR 0023 §4). PL-13.
14. **Lanterns (9d):** a lantern beside a door with share p_lantern = 0.7 [ALLOC ADR 0024], taken
    from the 60–75 % of doors with lanterns in the timelapse [MEAS R-TB §11]; its height is
    seeded between the door's mid-height and the door top plus 0.4 DH [MEAS R-TB §11], its side
    by a seeded hash. Post lanterns stand at path forks and path ends (a second datum,
    p_post_lantern) [READ R-TB §4], and along paths at a style spacing of 6–10 m
    [ALLOC ADR 0024]. Emissive cores are at least 2 voxels (ADR 0023 §8); the lit state is ADR
    0023 §6's. PL-14 checks the realised share.
15. **Path wear (9e):** where the character walks, a 4-bit wear field per 10 cm cell in the
    attribute plane (freeze item F5; ADR 0023 §7.1), advanced by the slow-process scheduler from
    footstep events, with a material conversion chain (grass, worn grass, soil) and regrowth
    hysteresis. PL-15.

- Window rows, props, plants by position and detail density by height (the timelapse's other
  relationships [READ R-TB §4]) are content data for the M9 world plan, written as rules of this
  kind with our own parameters.
- **`build_rules_hash`:** a hash of the rules version, the simulation-relevant style data and the
  character record (§14).

### 8. Placement: `EditOp::Place` and construction order

- **The op:** `Place { slices: Vec<PlaceSlice>, mode }` (names illustrative). A slice is a
  Morton-sorted list of (`BrickKey`, payload) pairs, payloads in B8P (ADR 0020 §3). Modes:
  - `IfEquals { expected }`: per voxel, write the new material only where the world's current
    voxel state (material and the loose flag of ADR 0015 §5) equals the expected payload's; a
    loose voxel never equals a pristine one (R1-5); elsewhere keep the world. With expected = air
    it places into empty space only (a first placement); with expected = the old realisation R it
    is §11's three-way merge in one op.
  - `Overwrite(MatFilter)`: write where the current material passes the filter (tools only).
  - `ReplaceLoose`: write footing material where the world's voxel is air or loose, clear its bit
    in the loose plane, skip every other voxel; used only by footing slices (§7 rule 6). The
    replaced loose voxels are recorded with the op in the design-op history, so `Undo` restores
    them (SB-9).
- Mass deltas are exact per slice in the `EditReport` (ADR 0010 §1). Construction books a source
  and removal a sink, never silently; PH-1 checks the booked ledger.
- **Where it is specified:** the byte format, validation limits and work estimate of `Place` are
  written as a revision of ADR 0020 if M1 gate 5 has not passed when the work starts; otherwise as
  a short ADR that supersedes ADR 0020 §7 in part and records the rebuild cascade cost (ADR 0003
  rule 4). M1's scope and gates do not change. Oracle: `Place` against the dense reference over
  10⁶ random ops, as M1 gate 1 does for `Carve` and `Fill` (SB-3).
- **Construction order (Proposed until B-BUILD-4):**
  - O1: the generator emits slices in support order, bottom-up and abutments before keystones, so
    that every prefix stays connected to an anchor and passes L1 and L1.5 under G3's load case
    (γ_cert on self-weight plus the live load, §9).
    Corbels, brackets and cantilevers go in the same slice as, or after, the masonry that holds
    their tails down, or on temporary supports (O3). A `Place` slice is never split across ticks:
    the generator emits slices no larger than the `SimProfile` single-tick threshold (R1-1).
  - O3: arches and spans without a stable order get temporary supports: scaffold voxels of their
    own material in the first slices, removed by a follow-up op after the closing slice, with mass
    booked both ways.
  - O2, the named fallback, only for a shape that has neither: the nodes of an incomplete `Place`
    op count as anchored until the op completes. It is explicit, recorded data, and every use is
    counted by a work meter. If a destruction edit, fracture or bake touches the structure while
    an O2 op on it is incomplete, the anchoring is withdrawn in that tick before L0 and the op's
    remaining slices are cancelled (R1-1). An O2 op is never cancelled by supersession, a counter
    change from construction or W_wait: a design change to its element takes effect when it
    completes, and its slices wait for active bodies without a bound, counting the waits. Only a
    destruction edit on its structure cancels it; its anchoring then ends and any collapse is that
    destruction's result.
  - **Slice order is topological with a wave tie-break.** For every unit u of a generated element,
    over the generator's support graph (temporary supports of O3 included),

    k(u) = max(k_wave(u), 1 + max over v in supports(u) of k(v)),
    k_wave(u) = ⌊(s_u + lag × ℓ × c_u) ÷ L_w⌋,

    where s_u is the unit's arc length along the stroke, c_u its course, ℓ the unit pitch along
    the stroke, lag ≥ 2 units (BF-2) and L_w = v_front × 1/60 s the front's advance per tick.
    Every unit's full support set therefore precedes it, including the far jamb of an opening,
    both abutments of an arch and the frame under a roof. Slice k holds the units with k(u) = k,
    capped per tick (BF-2). PL-1 checks the order on a corpus with doors, arcades, bridges,
    lowered walls and roofs (M3b).
  - Removal (undo, delete) runs in reverse order.
- **Destruction first.** In T2, destruction edits (tool carves, fracture-derived edits, bakes) take
  the edit budget before `Place` slices (R1-7). A `Place` op that waits takes more ticks; its
  waits count in its K, waits after its first slice also in its DE-3 meter, and waits before its
  first slice go to the wait meter (§11). Within a tick, destruction edits apply before Place
  slices in every chunk; each class keeps ADR 0010 §3's sequence order.
- **Paced construction.** The wave-front speed (BF-2) is style data that affects the simulation
  (`SetConfig`, `build_rules_hash`); each op declares its slice schedule when it is admitted.
  DE-3 gains a note for such ops (amendments): every slice applies within 2 ticks of its
  scheduled tick when the build quota does not bind, the first visible change stays within 2
  frames, and the declared schedule replaces the 30-tick bound for bulk convergence. DE-3's bound
  applies from the op's first slice (§11). This amends ADR 0019 L13 in part (header); unpaced
  edits keep its ≤ 30 ticks from admission.
- **ADR 0010 §2 and §3 are amended in part:** `Place` slices apply in the order the op lists them,
  not as Morton-ordered chunk slices; each slice is Morton-sorted inside and is never split across
  ticks. Destruction edits take the edit budget first. K stays deterministic but also depends on
  world state (waits behind destruction edits and the waits of §11); waits after an op's first slice
  count in the DE-3 meter, waits before it in the wait meter (§11). Every other rule of §2 and §3
  (deterministic work estimate, budget in work units, exact ledger per slice, L0 per slice) is
  unchanged.

Walls rising along the stroke (6a) and roofs cascading eave to ridge (6b) are this slice order.
How building and removal are presented is §8.1; presentation never changes the slice order,
which is a simulation matter.

### 8.1 Matter first: how building and removal are presented (XC-1 to XC-10)

Walls rising brick by brick (6a), roofs cascading (6b), removal into debris (7a) and undo in
reverse (7b) are presented by these rules; the behaviours are our own design (§2.1).

- **XC-1 Matter first.** Placement and removal are deterministic `Place` slices whose order is the
  visible order. A unit is solid from the tick its slice applies. Presentation may add only
  bounded sub-unit motion: a unit is drawn displaced by at most one unit height for at most 133 ms
  (masonry, tiles, posts, props) or by at most one shell (10 cm) during a vegetation overshoot
  (at most 700 ms) [ALLOC ADR 0024]. Units not yet placed stay drawn as ghost (BF-2). Slices never
  place matter inside the character's capsule.
- **XC-2 `BuildFx` records.** Each applied slice publishes per-unit records
  `{op, element, unit, unit_kind, material, kind, slice_tick, seed}` in vx-epoch's event part, at
  most 4,096 per tick, coalesced into ranges beyond that [ALLOC ADR 0024]. Render effects and the
  `construction` audio event read the same records. The record's kind id is reserved at the M1
  freeze (freeze item F2, requested of ADR 0021; §22).
- **XC-3 Reverse playback (7b).** Undo is a compensating op whose slices run in the reverse order
  of the op it undoes. Build effects are closed-form in (seed, unit, t), so they play backwards
  exactly. Reversed debris plays from the slice tick of the undo with the unit masked until the
  debris arrives: the reverse window is at most the debris life (at most 1,000 ms
  [ALLOC ADR 0024]) and is listed in PL-2. No future slice time is needed, so destruction-first
  scheduling cannot break it. Audio is forward-time synthesis of the reversed motion's own
  contacts; time-reversed buffers are forbidden (G-REV, Appendix A.2).
- **Debris on removal (7a).** Each removed unit spawns at most 24 cubelets [ALLOC ADR 0024] of
  its material's `debris_class` (ADR 0023 §11 item 6's classes: dust, chips, splinters, leaves,
  crumbs, shards; freeze item F8), living 0.3–1.0 s
  [ALLOC ADR 0024]. Debris occludes at most 25 % of the result at 100 ms and none after its life;
  it is closed-form in (seed, unit, t), never inside solid voxels and never read by the
  simulation. PL-4 and B-DEBRIS-1 check it; its look is ADR 0023 §11's.
- **XC-4 Material fields** follow freeze items F1–F8 (§22).
- **XC-5 Destruction first.** The order follows ADR 0018 §1: tick work first, then a background
  queue below tick priority. Tick work, highest first:
  1. destruction slices, fracture and their certificates;
  2. slices of verified construction and undo;
  3. verification of construction (G3);
  4. the wetness plane;
  5. slow world processes (wear, ivy growth, regrowth).

  Below tick priority, on the background queue:

  6. streaming and generation;
  7. ghost jobs (§6).

  Each item has a work meter. Under contention construction takes more ticks and destruction does
  not change. Frame time does not change while each fixed-latency job's real cost stays within its
  deterministic estimate: a build or verification job that is late at its due tick blocks that
  tick and counts a hitch (§6; ADR 0018 §1), and B-BUILD-2's pass rule allows 0 such jobs on BS1
  and BS2. Every new LOW tick item depends on SYN's open item O3 closing (B-STR-2;
  ARCHITECTURE §8.2) and runs in B-TICK and PF-9.
- **XC-6 Persistent world processes** (wear, wetness, ivy growth, regrowth) are simulation state:
  checkpointed, hashed, updated from simulation inputs only. Greening is not a process: it is a
  pure function of the saved age plane (ADR 0023 §7.1).
- **XC-7 Replay lines.** Replay re-simulates from a checkpoint on a new epoch line, through the
  reset and line path requested of ADR 0021 (§22); slow motion is a presentation time scale on α
  (§14.1).
- **XC-8 Input enters as commands only.** Fitting, snapping, corners and gestures use sample order
  and arc length, never timestamps, frame rate or wall-clock speed.
- **XC-9 Sound only from simulation events** (§15, Appendix A).
- **XC-10 Voxel-native and original.** Debris, puffs and rain are cubelets or froxel media;
  curves, timings, gestures and UI are our own; no frame, crop or sound from any video enters the
  repository.
- **Presentation time.** Every presentation duration in this ADR is in milliseconds or ticks,
  evaluated on t = (N − 1 + α)/60, where α is ADR 0021 §7.3's interpolation factor, which comes from
  presentation's own clock (ADR 0023 §1.1; no new clock). The visual seat time of a unit is the same
  t_seat = slice tick + settle(unit kind) that its sound uses (§15).
- **CPU twin.** GX-1 runs with placement motion, sway and settles off; PL-2 covers the moving units
  on BS1 and BS2 captures.

### 9. No failure states under physics

**The guarantee (8f):** no design command (`Add`, `Edit`, `Remove`, `Undo`, `Redo`, `Repair`,
`MoveAnchor`, `Restyle`) produces an error, or a failure of bonded matter that the command did not
itself remove (R1-8). A command may be realised as a clamped or partial variant (the last certified
parameter value, or a B3 freeze, §11), which the UI shows. Loose rubble resting on matter that a
removal takes away may fall. Tool edits (`Command::Edit`: M3b's carve tool and the destruction tools
of G4) are destruction in every mode and are outside the guarantee. `SetFocus` changes no matter,
and `Rewind` restores a state the simulation already reached (§12). `Undo`, `Redo` and `Remove` are
verified like placements. Four rules carry the guarantee (DR §3c):

- **G1 Total, clamped generator.** Every parameter is clamped into a domain in which the rules
  produce sound structures (maximum height for a thickness, maximum span, maximum overhang, minimum
  abutment). The generator is a total function over that domain: no panic, no invalid op (SB-2).
- **G2 Constructive supports.** Rules place supports from mechanics-derived spacing with an
  explicit safety factor (§7).
- **G3 Verify, then place** (from M4b; Proposed until B-BUILD-3). Before matter is placed, the
  merged result as it will be applied (R′ over the current world W, §11) is checked on the
  structures it will join, the scope ADR 0010 §4 uses: L0, L1 and L1.5 synchronously, and L2 as a
  fixed-latency job (ADR 0012 §2) whose certificate is read in the safety direction (no bond can
  exceed its limit).
  - **Load case.** Certificates are computed at a load factor γ_cert ≥ 1 on self-weight plus a
    live load per walkable area from the character record's mass (both style data, §7, §13), so a
    certified structure does not fail when the character walks on it (R1-8).
  - **Verification queue and quota.** Verification jobs go into one verification queue with the
    build queue's due-tick rule (§6), on their own `SimProfile` quota Q_v in work units, never on
    ADR 0019 L5's L2 quota of 1.6 LOW core-ms, which stays with damage events (R1-7; §16). This
    is a second L2 queue, below damage events in priority, and amends ADR 0012 §2 in part.
  - **A certificate is bound to the structure state it checked** (R1-0). A verification job for an
    op launches only when no earlier op on the same structure is still verifying or placing, and
    after any pending damage-event L2 job on that structure has committed (ADR 0012 §2). It records
    the change counter of each structure the op joins; every change to that structure's bricks
    other than the op's own slices increments it (other ops' slices, destruction edits, fracture,
    bakes, granular write-back, splits and merges). At the op's first slice the counters must be
    unchanged; otherwise the op re-verifies with a new job (due tick by the same rule) and the
    scaffold or ghost stays. If a counter changes while the op is slicing, its remaining slices
    are cancelled: the element keeps its applied prefix (stable by O1 or O3), is marked
    incomplete in its record and gets an automatic `Repair`, which is verified anew. An O2 op is
    never cancelled this way (§8). Re-verifications and cancellations are work meters.
  - **Queue entry and the bound R_max.** A verification job enters the verification queue, and
    its due tick is computed, in T1 of the first tick at which its launch conditions hold; until
    then the op waits outside the queue and blocks no op on another structure. Re-verification is
    bounded: after R_max re-verifications (a `SimProfile` value, Proposed until SB-11) the op waits
    until the change counters of its structures have been unchanged for one verification
    latency, then verifies once more; it is never dropped. B-BUILD-3 and SB-11 include a stroke
    onto a structure that is burning or receiving granular write-back every tick: the op places
    within R_max + 1 verifications after the counters settle, and other structures' ops are not
    delayed.
  - On failure, a bounded, deterministic **reinforcement ladder** runs: a pier at the worst node,
    then thickening, then a buttress, for at most N rounds (N is data). Its additions are recorded
    as child support elements (§5).
  - The last rung always succeeds: a ground-anchored column under every unsupported region, or the
    simulation realises the last certified parameter value instead (the build does not extend that
    far, and the UI shows the result).
  - A scaffold or ghost shows until the certificate lands. If L2 cost scales linearly with nodes
    (an assumption), at a verification quota equal to 1.6 LOW core-ms per tick it takes about 19
    ticks for a 10 m wall and 94 ticks for a tower [DERIVED DR §3c from EST c-dest F4 and ADR 0019
    L5], and about 452 ticks (7.5 s) for a castle of 76,964 bricks glued into one structure
    [DERIVED ADR 0024: 0.26 × 76,964 ÷ 27,648 ÷ 0.0016]. The 0.26 core-s input is itself
    unmeasured: c-skep H3 finds the per-matvec cost behind it optimistic by 2.0–2.9× on LOW, where
    the matrix streams from DRAM (0.7–1.0 ms against 0.35 ms) [EST c-skep H3, ADR 0012 Context].
    Verification therefore stays out of the drag loop; G1 and G2 must make the first L2 pass
    almost always succeed, and SB-11 reports how often it does not.
- **G4 No implicit destruction.** Build tools and design edits remove only pristine voxels of
  their own element (§11; a loose voxel is never pristine, §8), except a stair's excavation,
  removed as booked mass from M4b (§7 rule 12). A design removal is verified like a placement;
  dependent elements get supports from the ladder. Matter is destroyed only by destruction tools
  (`Carve`, projectiles and impulses through vx-rigid, and structural failure; owner item 13's
  toys, §10.1) and by simulated events (fire, water, impacts and the collapses they cause).
  Removing a support with a destruction tool may collapse what it held: that is the sandbox's other
  half, not a failure state.
- **M3b has no structural simulation:** everything stands, labelled `// STUB:` in vx-sim stage 0
  and in STATUS.md. M3b must not hard-code anything G3 contradicts: the slice order, the `Place`
  op, mass booking, the captured inputs and the design/realisation split exist from M3b (DR §4).
- **Combine, never reject.** A stroke that conflicts with existing elements (a crossing, an
  overlap, a footprint over another) is combined by the junction and merge rules (§7 rule 1, §11),
  never rejected; the store clips show smart combination where a failure could have been
  [MEAS R-VX §6]. PL-10 extends B-BUILD-3: 10⁵ random gesture sequences give 0 panics, 0 rejected
  commands and 0 error states, with SB-2, SB-11 and SB-12.

### 10. Destructibility of built matter

- Built matter is ordinary world voxels with ordinary materials. Nothing marks it indestructible
  (G-D1); it fails through the same BCG stages and fracture as everything else (ADRs 0012, 0015).
- **Joints (DR's D2; Proposed until B-BUILD-7):** mortar voxels plus a `Masonry` value of
  `PhysMaterial.pattern`. Inside the fracture band, units are the 6-connected components of
  non-mortar voxels; the pattern labels cells by unit and turns mortar voxels in the band into
  granular matter or dust, with mass booked (ADR 0015 §2). The schema value is added before the M1
  freeze, while vx-material has no dependants (freeze item F3, requested of ADR 0025; §22). Its
  semantics and the bond rule below are specified by an ADR before M4's fracture work (the masonry
  ADR, Follow-up 4), implemented in vx-struct at M4, with ADR 0023 §11 item 1 (a)–(c) as its look
  inputs (§22 point 7), and tested on built structures at M4b (B-BUILD-7, SB-13).
- **Mixed-face bond rule (Proposed until B-BUILD-7):** where a BCG face has different materials on
  its two sides, each face sample takes the weaker material's strength (cohesion c, friction μ,
  f_t, f_c). ADRs 0012 and 0015 leave this unspecified (DR §3d); the masonry ADR writes it into
  them.
- **Rubble persists:** fragments become bodies (ADR 0015 §1); sleeping bodies bake back under O10
  with exact per-material counts and the "loose" flag (ADR 0015 §5); checkpoints hold bodies and
  baked rubble (ADR 0017 §3). Nothing tidies rubble silently.
- A full tower collapse along joints could produce about 1.7 k units: at the 16 × 8-voxel pitch
  with units through the 0.6 m wall, 82.94 m³ ÷ (16 × 8 × 24 × (0.025 m)³) = 1,728, about 3.8×
  the default 450-body cap [DERIVED ADR 0024 from DR §3e's shaft volume]. DR §3d's 2.4 k assumes a
  7-voxel course pitch, which §7 does not allow (R1-17). Budget-aware fracture and bake must
  absorb it. This is a known risk for M4b.

### 10.1 Destruction toys and structural collapse (item 13)

Toys are our own design; the studied videos show no destruction. Every use of a toy is a
journaled Command (XC-8), and its matter changes are destruction (§9 G4).

- **Hammer (13a):** a `Carve` of radius 10 cm [ALLOC ADR 0024] plus an r03 N4 contact impulse as a
  transient L2 load (the ADR 0012 and ADR 0015 amendment, by M4; §24). It belongs to M4b's
  destruction tools (§20) with demolition.
- **Catapult (13b):** a buildable element or a tool, as the planned ADR: Destruction toys and blast
  loading decides (§24); it launches a rigid body through vx-rigid whose mass comes from booked
  world matter, and its aim preview is the simulated trajectory to first contact. M4b+ track,
  after that ADR.
- **Explosive barrels (13c):** a sourced blast law (impulse, `Carve`, loads, ignition, energy and
  product booking) from the same planned ADR. M4b+ track, after that ADR.
- **Collapse driven by structural integrity (13d):** every collapse comes from L0–L2 on the current
  state; no scripted collapse exists. PL-20 audits the removal paths statically and runs a
  progressive-collapse scenario. First at M4 (ADR 0012's staging), full at M9.
- **M4b scope** is the hammer only, as §20 states; catapult and barrels are on the M4b+ track.
  This is owner question Q3's option (a): default; owner-revisable (asked 2026-12-16). If the
  owner chooses all three toys for M4b, the planned ADR moves to M4b (§24).
- **Checks:** PL-19 (equal across worker counts; PH-1 = 0 with booked sources; aim preview equal
  to the simulated trajectory; the blast law within ±1 % [ALLOC ADR 0024]; PH-4's cap; DE-1 on the
  BS-TOY session at M8; HM-7 on HP-4), PL-20 and B-TOY-1.

### 10.2 Weather as a toy (item 16)

Weather is our own design as a toy; its look is ADR 0023's (ADR 0023 §7.1 and §10). `SunState` and
`WeatherState` live in `vx-sim::weather`, change only through journaled Commands (`SetWeather`,
the time-of-day control of §13.1) and ride the epoch in the environment part requested of ADR
0021 (freeze item F4; §22). The planned ADR: Weather, time of day and wetness decides the details
(§24). `SunState` and its Commands, test Commands included, are M5 scope with GX-12 (ADR 0023 §6
item 14), as is `WeatherState`'s cloud coverage (ADR 0023 §6 item 16); if M4b has not come first,
F4's environment part is laid out before the M5 exit (§22). The sandbox's weather and time-of-day
gestures and UI are on the M4b+ track.

- **Rain that wets surfaces (16a).** There is one wetness model (ADR 0023 §7.1). Inside the
  simulation window, wetness is a simulation plane of 4 bits per 4³-voxel cell, written by vx-fields
  at 15 Hz; sheltered cells stay dry by an incremental CPU column test along the wind-tilted rain
  direction under a per-tick budget. The default window, a 96 m square per focus point (ADR 0019 L5,
  ADR 0020 §12), has 960 × 960 = 921,600 columns of 10 cm; refreshing all of them at 15 Hz would
  test 230,400 columns per tick [DERIVED ADR 0024]. The worst-case refresh after a wind change is
  therefore 921,600 columns divided by the per-tick column budget, which B-WX-1 sets from the
  measured per-column cost within PL-22's bound of 0.2 LOW core-ms per tick [ALLOC ADR 0024]. Beyond
  the window, wetness is a deterministic function of regional rain and exposure; the GPU rain map is
  display only. ADR 0023's AD-10 wetness fixture and PL-22 are one specification. First cut on the
  M4b+ track; glossy response at M5; full at M9.
- **Fire that spreads (16b).** The M4 fire field (B-FIRE-1); ignition by the toys or a fire tool;
  wetness raises the ignition threshold and cools, and burning weakens timber (the ADR 0015
  amendment, §24), so a burnt lintel fails with a certificate. Soot and char are ADR 0023 §7.1's
  (3e). PL-23 checks it; HP-5 shows it (§17.1).

### 11. Editing damaged designs; rubble and the character in the way

- **Default B2, three-way merge:** R is the old realisation, regenerated from the old element
  records (§5) and restricted to the slices actually applied if the old op was unfinished (§12);
  W is the world; R′ the new realisation. One `Place` op with `IfEquals { expected: R }` and
  payload R′: voxels where W = R (pristine) take R′; voxels where W ≠ R (damage, rubble, the
  player's own carving) keep W; new voxels land only where R and W are both air. Damage persists
  and the ledger is exact (SB-10).
- **B4 repair** (`Repair { element }`, M4b): R′ placed into air only, so missing pristine voxels
  return and baked rubble in place stays. The automatic `Repair` of a cancelled op (§9, below) is
  the same command.
- **B3 ruin freeze** (fallback): when a merge would leave an element that fails verification (§9),
  or keeps less than a pristine fraction set as data, the element leaves the design and becomes
  plain matter; later strokes create new elements.
- **Rubble in the way** (Proposed until B-BAKE+ and SB-10): bodies are local sub-worlds, not world
  voxels (ADR 0015 §1), so `IfEquals` does not see them. Sleeping bodies that intersect a slice
  are baked first (N3, exact counts), charged to O10's per-tick voxel-write budget; the slice waits
  for the bake. Baked rubble keeps its loose flag except inside footings (§7). Pushing bodies out
  is rejected: it risks energy pops against PH-2 (ADR 0019 L11).
- **Active bodies in the way:** a slice that intersects an active body waits at most W_wait ticks
  (a `SimProfile` value; Proposed until SB-10). Sleep is not guaranteed (ADR 0015 §1 needs the
  island's energy change below ε for 0.5 s). If the body is still there, the op's remaining slices
  are cancelled; the element keeps its applied prefix (stable by O1 or O3), is marked incomplete
  in its record, and gets an automatic `Repair` once no active body intersects it. An O2 op's
  slices wait without a bound instead (§8). Waits and cancellations are work meters (R1-9).
  DE-3's bound applies to construction from its first slice; waits before the first slice are
  reported in a separate meter, the wait meter, and W_wait is set by SB-10.
- **The character in the way:** placement never waits for the character. In T7, after every voxel
  writer of the tick (T3 apply, T4 bake, T6 granular write-back), the controller moves the capsule
  to the nearest free position by a deterministic search (candidate offsets in a fixed order, ties
  by Morton key). If no candidate within the search radius is free, it moves the capsule up its
  column to the first free position. No voxel writer adds matter to the top band, one character
  height below the world's top: G1 keeps built matter and the world generator keeps terrain out of
  it, a sleeping body whose bake would put voxels in it stays a body (N3 bake refused), and a
  settled granular cell in it stays in the field; so a free cell exists. The M4b ADR writes the
  bake and write-back exceptions into ADR 0015 §5 and ADR 0013 §2. B-CHAR-1 includes a column
  filled by rubble up to the bake limit. No tick therefore ends with the capsule inside solid
  voxels (B-CHAR-1; R1-9).

### 12. Undo, redo, repair and rebuild

- **Undo (U1)** reverts the most recent design op of its source that is not yet undone (stack
  order per source; sources as in ADR 0018 §5); an older op is reverted by undoing the ops after
  it (R1-12). It is resolved inside the simulation: it regenerates the op's after-state R and
  before-state R″, then applies `IfEquals { expected: R }` with payload R″. Undoing an `Add`
  tombstones the element; `Redo` revives it with the same `EntityId`. **Redo** re-applies the most
  recently undone op of its source; a new design op from that source clears its redo stack. Both
  are journaled. Physics since the op stays (rubble stays). Undo of an op applies only while that
  op is the latest design op on each of its elements; otherwise the command is a no-op that the UI
  and a work meter report. Undo plays the op's removal in reverse (7b, §8.1 XC-3).
- **A design change to an element whose previous op is unfinished** (generation, verification or
  slicing) supersedes that op deterministically in T1. Its pending jobs are discarded at their due
  tick and its remaining slices are cancelled. The merge's expected state R is the realisation
  applied so far (the old realisation restricted to the applied slices, which the simulation
  knows), never the full old realisation. The same rule serves `Edit`, `Remove`, `Undo`, `Redo`
  and `Repair` (R1-3).
- **Unlimited undo (8e).** The design-op history is simulation state and is checkpointed. It is
  unbounded within a session (owner item 8, "unlimited undo"): depth is limited only by the
  session's journal. Entries hold the before and after parameters and the captured inputs,
  mean at most 256 B [ALLOC ADR 0024], so 10⁵ ops take 25.6 MB [DERIVED ADR 0024]; the cost of an
  undo does not grow with depth (PL-9); a new op truncates redo. Its records grow with design
  commands, not with world size; B-BUILD-6 and B-UNDO-1 record its bytes per op, and it counts
  inside ME-2's memory bound.
- **Destruction and rewind.** U1 reverts design ops; physics since the op stays. A short in-memory
  rewind ring (U4: checkpoints of the last seconds, beside T8's replay ring, ADR 0018 §3) is
  Proposed for M4b; its memory is not measured. A rewind is a journaled `Rewind { to_tick }`
  command: tick numbers keep increasing, the state becomes the ring's checkpoint, and replay
  reproduces it by re-simulating, so every journal stays a replay (ADR 0017 §2; R1-12).
- **Undo does not undo destruction.** `Undo` reverts building only; toy and physics destruction
  is seen again through replay (§14.1). This is owner question Q4's option (a): default;
  owner-revisable (asked 2026-12-16). The alternative, rewinding the world to an on-disk
  checkpoint and discarding or forking the history after it, is decided by the planned ADR:
  Player replay (§24) if the owner chooses it.
- **Replay from a checkpoint (U2)** is tooling now (ADR 0018 §6, counterfactual hot restart), and
  it is the basis of owner item 14, slow-motion replay of a collapse (§14.1).
- **Rebuild** after destruction is a new `Add`, an `Edit` or a `Repair`, each booking its source
  mass. A "tidy rubble" tool removes rubble with its mass booked as a sink.
- **SB-9:** `Add` then `Undo` with no other events restores `content_hash` and the design lane's
  element records exactly. The history keeps the undone op for `Redo`, and `EntityId`s are not
  reused (ADR 0018 §4), so those parts of the lane are compared with their expected values.
  `Redo` restores the post-`Add` `content_hash` and element records (R1-12). The live design hash
  is restored exactly when no other event touched the op's region; otherwise the three-way merge
  (§11) applies and its result equals SB-10's reference. `Undo` restores `content_hash` exactly;
  for footings over rubble this uses the recorded loose voxels (§7 rule 6). An `Undo` issued while
  the op is still slicing compensates the cancelled slices exactly. SB-9 includes two sources
  editing one element.

### 13. Cameras, picking and the character

| Mode | Behaviour | Simulation coupling | Milestone |
|---|---|---|---|
| Builder (top-down) | orbit, tilt and zoom about a pivot; strokes projected by picking; tilt-shift depth of field from M5, in this mode only (owner item 5; ADR 0023 §5) | none: the committed stroke carries world coordinates | M3b |
| Free camera | fly anywhere; render LOD only beyond the simulation window (ADR 0007 §4); no tilt-shift | none | M3b |
| Third person | spring arm with presentation-side collision against the last epoch; occluding walls fade; from M5 a subtle depth of field with an untilted focal plane, focused on the character (ADR 0023 §5) | none; the character entity is the active focus point by `SetFocus` | M4b |
| First person | camera at the head bone, at the character record's eye height; the body is hidden; the character collides with built matter; from M5 a subtle untilted depth of field focused at the depth under the screen centre or on the active tool target (ADR 0023 §5) | as third person | M4b |
| Photo | a paused free camera with the optional path tracer (§13.5) | none: the tick is paused | M4b+ |

- All four modes are presentation. The render camera is not an input to vx-sim (ADR 0007 §3),
  and the crate-graph test keeps camera types out of simulation crates (ADR 0003, DT-8). B-CAM-1
  checks hash lanes across modes (SB-7). Which focus point is active is a journaled `SetFocus`
  command, not a camera mode: the game issues it when the player enters or leaves the character,
  and B-CAM-1 replays the same journal under every camera mode.
- **Picking** is a CPU vx-raycast query against the last completed tick's world (ADR 0018 §5).
  Only quantised results enter commands.
- **Focus points** (ADR 0007 §3): one player focus point is active at a time, chosen by `SetFocus {
  anchor | character }` (R1-11). The build anchor is an entity moved by journaled `MoveAnchor`
  commands and, while the character is the active focus point, by T1, which sets it to the
  character's position. A character outside the active window is not simulated (ADR 0007 §4), so the
  demo never simulates two windows for one player; the default window's 140–250 MB [EST r05 §4.6,
  ADR 0007 §4] is counted once. The builder and free cameras move nothing. The buildable area is
  clamped to the active window (±48 m, ADR 0020 §12). On M3b's fully resident extent the window does
  not bind residency; from M4b, on vx-world, it does. M3b has no character, so its focus point is
  the anchor.
- **Character** (vx-character; Proposed until B-CHAR-1): a kinematic capsule in fixed point,
  updated in T1 from `Player { slot, input }`, against world occupancy (B8P point queries take
  19–25 ns [MEAS r01]); step-up over rubble up to the step height; a ground probe; the
  depenetration step in T7 (§11), so it never ends a tick inside solid voxels. Interaction with
  bodies (standing on rubble, pushing small fragments) goes through vx-rigid as a kinematic body;
  the character ADR before M4b specifies it (Follow-up 5).
- **The character record sizes the world:** one record in vx-build (L1) with height, radius, eye
  height, step height, maximum walkable slope, maximum riser, mass and the clearance margins.
  vx-build's rules and vx-character read it (edge vx-character → vx-build, R2-3), and it is part of
  `build_rules_hash` (§14). The default height is 1.8 m, r06's reference human [EST r06 §4.3].
  Cameras at eye level use the record's eye height; ADR 0023 §13's door-height grammar sizes
  buildings only. Until the character ADR, radius and step height are the agent of r06's navigation
  prototype P5, 0.3 m and 0.4 m [READ r06 §4.1] (prototype inputs, not human data). Eye height,
  maximum walkable slope, maximum riser (below 25 cm, §7 rule 12), mass and the clearance margins
  are stage-0 values chosen before M3b gate 4 and recorded in sessions (§19 stub 9); the character
  ADR replaces them before M4b (R1-13, R2-2).
- **Animation** (vx-anim): the rigid-parts baseline at M4b (r06 §4.3's "Baseline"), then bone
  fragments with a joint seam splat, r06's default, by M9. A 1.8 m character is about 4,480 solid
  and 3,040 surface voxels [EST r06 §4.3]. Characters render through P2's proxies (D17), and
  GM-2 measures their GPU cost on hardware. The rigid-parts baseline is a first step, not the
  demo's character.

Input and gestures, the swoop, juice, grounding and photo mode are §13.1 to §13.5.

### 13.1 Input and gestures (item 8)

- **Ghost (8a):** §6.
- **Soft snapping (8b):** angle snap in style steps of θ_snap = 3° to 15°, a capture radius
  r_snap = 24 px on screen converted to a world distance at the stroke's depth [ALLOC ADR 0024];
  exact capture inside r_snap/3 and angles within ±0.5° (PL-7). The fitter uses sample order and
  arc length only (XC-8, §8.1), so its commands do not depend on the input rate. Smart corners
  (8c) are §7 rule 1.
- **Direct manipulation (BF-9):** one handle per parameter (height, roof pitch, width, path
  width), shown on hover; during a value drag the pointer is locked and the dragged geometry
  follows it rigidly, as in the store clips [MEAS R-VX §3 clip 3, §6 item 4; §9 M14].
- **Gestures instead of menus (8d)**, our own design:
  - scroll, or a two-finger drag, over a hovered element cycles its style variant (`Restyle`,
    §6);
  - a sample gesture (hold the sample key and click) takes the material of the matter under the
    cursor;
  - a drag on the sky in the builder view sets the time of day (1f): a journaled `SunState`
    Command (§10.2), whose look is ADR 0023 §6's;
  - tools are chosen from a one-level tool strip or by keys: a palette, not a menu; no nested
    lists and no dialogs;
  - selection is shown by a slow luminance lift of the element's own voxels and the brush radius
    by tinting the affected terrain voxels; no outlines, dashes or drawn rings.
  - There is no radial menu (ADR 0023 §18). PL-8: 0 modal dialogs, 0 menus needed to reach any
    design parameter, 0 radial menus.
- **M3b** uses keys and a one-level tool strip, a `// STUB:` (§19 stub 10); the gesture set, the
  time-of-day drag and `Restyle` are on the M4b+ track. The `SunState` Commands the drag sends,
  with test Commands, are M5 scope (§10.2).
- **Unlimited undo (8e)** and **no failure states (8f)** are §12 and §9.
- **Devices:** keyboard and mouse first; gamepad later.

### 13.2 The signature swoop (item 11)

- From the builder view to third person at the character's current position (an optional journaled
  summon moves the character first). Our own curve: the camera follows a collision-free path checked
  by CPU rays against the last epoch, with position and pitch driven by one ease (0.4 s in, 2.1 s
  out, 2.5 s total [ALLOC ADR 0024], BF-8); tilt-shift fades out as the pitch falls below θ_min and
  the third-person eye-level DoF fades in (ADR 0023 §5); the swoop is skippable within one tick
  (17 ms). PL-17; B-SWOOP-1.
- **Listener:** the listener crossfades over the swoop from the builder view's ground focus point
  to the camera, with no added "whoosh" (§15).
- First cut: the swoop to the free camera, a non-gating M3b item; into third person on the M4b+
  track (it needs the character); at M5, AD-12 gates the DoF presets the swoop interpolates (ADR
  0023 §5); HP-1's swoop leg is recorded at RV-1 (§17.1); full at M9.

### 13.3 Restrained juice (item 10)

- **Camera nudges (10a):** amplitude at most 0.5 % of frame height, roll at most 0.25°, settle
  within 250 ms [ALLOC ADR 0024]. No nudge on ordinary placement: the store clips keep the camera
  within 0.10 px while placing [MEAS R-VX §9], and the motion of the built thing is the feedback
  (BF-7). Nudges are never used in first-person aim and are off in the builder view by default.
  The SB-16 and SB-17 scripts include an A/B toggle for a tiny default-on builder nudge on large
  completions, so the owner decides by playing; the scripts record the choice.
- **Puffs (10b):** at most 8 cubelets per event, living at most the element's animation plus
  33 ms (2 ticks) [ALLOC ADR 0024]; their look is ADR 0023 §11's.
- **Synced sound (10c):** §15.
- PL-16 checks all three.

### 13.4 A grounded character (item 12)

- **Foot planting (12a):** two-bone IK on the rigid-parts baseline on the M4b+ track, against CPU
  ray probes of the last epoch; contact within ±1 voxel in at least 99 % of stance frames, 0
  frames deeper than 1 voxel, slide at most 1 voxel [ALLOC ADR 0024]. Presentation only: with IK
  off, hash lanes are equal.
- **Leaning (12b):** into acceleration and slope, θ_max = 12° [ALLOC ADR 0024], within ±1° of the
  formula.
- **Hands brushing walls (12c):** reach 0.6 m [ALLOC ADR 0024]; contact within ±1 voxel in at least
  90 % of reach frames; M9. Its sound is a simulation-side proximity contact event, or none, as the
  planned ADR: Character decides (§24).
- Character data (radius, step height, eye height, maximum slope, stride, clearances) come from
  the planned ADR: Character before M4b; until then r06's 0.3 m radius and 0.4 m step
  [READ r06 §4.1]. PL-18 and B-FOOT-1 check grounding.

### 13.5 Photo mode with the optional path tracer (item 15)

- **Photo mode (15a):** entering it pauses the tick and freezes t (§8.1), so every cosmetic effect
  stops. A presentation-only override of the sun and weather display is scoped to the photo
  session and discarded on exit; `SunState` and `WeatherState` are untouched.
- **The path tracer (15b; ADR 0023 §6)** accumulates while paused. One RGBA32F buffer takes 31.6,
  56.2 and 126.6 MiB at 1080p, 1440p and 4K [DERIVED ADR 0024: width × height × 16 B]; the M5
  render and lighting ADR decides whether its buffers reuse the render-target pool while paused
  (§24). GX-16 (ADR 0023): accumulation equals `render.pathtrace_ref` for the same seed and spp,
  hash lanes are unchanged, and resuming is bit-identical; GX-3 and GX-7 judge quality and
  convergence time.
- Photo mode keeps the camera constraints and DoF rules of the view it is entered from; tilt-shift
  only when entered from the builder view and only while the pitch is at least θ_min (ADR 0023 §5;
  AD-1 (iv), AD-12). Entered from third or first person, its default lens is that view's subtle
  eye-level preset; the user-tunable thin lens starts from it.
- First cut: the photo session (pause, frozen t, the presentation-only override, path-tracer
  accumulation) in `vxe` and vx-render at M5, where GX-16 checks it on lavapipe; the sandbox's
  photo-mode UI on the M4b+ track; full at M8 (GX-7).

### 14. Save, load and replay

- A sandbox session is (seed, `gen_hash`, world plan, `SimProfile`, `build_rules_hash`) plus the
  Command journal and checkpoints (ADR 0017 §1–§3). Design tables are entity tables, so
  checkpoints already hold them, the style versions their elements reference included.
- **`build_rules_hash`** covers the rules version, the simulation-relevant style data (every style
  version a session references) and the character record. It is recorded in saves and replay
  headers and folded into `gen_hash` wherever vx-gen realises world structures through vx-build.
  A game freezes its building rules per save version, as ADR 0017 §1 freezes the generator.
  Loading a session with a different hash fails with an error that names both hashes, unless the
  build carries the recorded rules version.
- Style data that affects simulation changes only through `SetConfig` (journaled) and applies to
  elements created or changed after it (§5); presentation style (palette, grading) hot-reloads
  freely (ARCHITECTURE §5.4).
- **M3b:** an in-memory journal plus a session file, a versioned JSON-lines record of the header
  and each tick's commands, labelled `// STUB:` until vx-io (M2) provides ADR 0017's format.
  Sessions replay in-process and through `vxe`; BS1 is such a session file.
- **M4b:** vx-io's journal and checkpoints; B-PERSIST-1 on sandbox sessions (SB-15).
- A session recorded on Windows and replayed on Linux is only a DT-5 data point; cross-OS
  determinism is a stretch goal (ADR 0019 L29). The owner's script replays the session on the
  machine that recorded it (§17).

### 14.1 Slow-motion replay of any collapse from any angle (item 14)

- **Bookmarks** are (on-disk checkpoint id, tick range, journal slice) under ADR 0017. A bookmark
  is made automatically when L2 commits a fracture event of a collapse, and by the player, so any
  collapse in the world's saved history can be replayed. The in-memory U4 ring (§12; K = 60
  checkpoints over H = 10 s [ALLOC ADR 0024]) is a cache.
- **Using deterministic replay (14c).** Replay pauses the live simulation, re-simulates on a new
  epoch line (XC-7, §8.1) and restores exactly on exit (`content_hash` equals the paused state's
  hash). It needs the reset and line path requested of ADR 0021 (§22) before this item starts on
  the M4b+ track, earlier than M7.
- **Slow motion (14a)** is a presentation time scale on α from 1 to 1/16; the simulation is
  re-simulated, never interpolated beyond ADR 0021 §7.3.
- **From any angle (14b):** any camera, including the free camera; hash lanes are equal with and
  without cameras (PL-21).
- **Seek:** within a range held by the ring, a seek re-simulates at most 10 ticks; from a
  checkpoint on disk it re-simulates up to the checkpoint interval. At PF-9's 12 ms span bound, 10
  ticks take up to 0.12 s and 600 ticks up to 7.2 s [DERIVED ADR 0024]. PL-21 sets p99 seek at
  most 1.0 s in LOW units for cached ranges, measured in icount on DS4, and reports uncached seeks;
  its memory bound is a TODO(threshold) set by B-REPLAY-1.
- **Audio** in slow motion re-synthesises each event at its stretched time with physical decays,
  or is muted; it never time-stretches buffers (Appendix A.5). At 1× a replay's audio is
  bit-identical (AU-7).
- The planned ADR: Player replay decides the ring's memory, restore-after against fork and
  copy-on-write checkpoint sharing (§24). VXP `replay.seek` arrives at M7; full with audio at M9.

### 14.2 Near-instant start with no loading screen (item 19)

- **Near-instant start (19a):** the window stays hidden until the first world frame; a pipeline
  cache; a coarse bake, or a one-time start-region bake in the owner's build step; resume from the
  latest checkpoint plus the journal tail, with the checkpoint cadence chosen against ST-4 (the
  planned ADR: Start-up and cold boot, with an ADR 0011 revision; §24).
- **No loading screen (19b):** start, load, fast travel and mode changes present coarse before
  fine (ST-7), with DE-2 unchanged during fades (§16). Before the first presented frame no frame
  is paced, so DE-2 does not apply there; ST-4 bounds that phase.
- First cut on the M4b+ track; ST-4 is judged at M8; HP-10 checks it (§17.1).

### 15. Audio hooks

- No placeholder sounds (AGENTS.md rule 9). M6's phase A1 (contact and impact synthesis plus the
  `construction` event) is scheduled to land before SB-16 where M6's track allows; if it has not,
  SB-16 is a **silent feel review**, and the sound of building is first judged at SB-17 or RV-1.
- Destruction and rubble use ADR 0016 §1's events unchanged (impact, contact-persist, fracture,
  granular flux, fluid entrainment, combustion).
- Footsteps: the character controller emits impact events (foot and ground material, normal
  speed); c-aud §8.2's synthesis table covers footsteps (ADR 0016 §2). Their rate and heel-toe
  spacing come from the gait (Appendix A.4).
- Construction has no contact event, because placed matter is not a body (DR §3f). Proposed: a
  `construction` event (material, unit mass, contact area, a placement speed from style data) that
  drives the same modal synthesis. ADR 0016 is revised in M6 to accept or replace it, and
  B-AUD-OBJ then covers it.
- **Synced sound (10c).** The `construction` event fires at the unit's seat time t_seat, and the
  picture seats the unit at the same t_seat (§8.1). This is a design rule: the timelapse shows
  only a broad audio-video coupling, and a "sound first" lead is not established
  [MEAS R-TA §15]. G-AVSYNC checks |visual seat − t_seat| ≤ 1 frame offline, and X2 keeps the
  audio side within 48 samples (1.00 ms at 48 kHz [DERIVED ADR 0024]). End-to-end display latency
  from owner runs is reported as information only. First cut at M3b as a silent event
  (non-gating); synthesis at M6; full at M9.
- **Aggregation.** Each element renders at most 6 construction events per second individually
  [ALLOC ADR 0024]; the trailers' placement classes ran at 1.3–8.6 events per second
  [MEAS R-VS §7]. The remaining seated units drive the ensemble tier, whose rate and band energy
  G-ENS checks; G-CONSTRUCT reconciles counts exactly. Each class has a minimum re-trigger
  interval (Appendix A), as the reference's developers added one ("Brick column sound cannot play
  more often than 40ms now" [READ R-VS §11]).
- **Listener and mix.** In the builder view the listener sits at the ground focus point with a
  defined distance law; in the swoop it crossfades to the camera with no "whoosh" (§13.2). Mix
  settings are data per camera mode and switch with the camera, as the reference's notes describe
  ("1st person audio mix snapshot is now only active while actually in that camera mode"
  [READ R-VS §11]). Voice priority by distance to the listener is requested of ADR 0016's M6
  revision (§24).
- **Beds.** The timelapse's build part has no continuous music [MEAS R-TA §0]. The builder's bed
  is sparse world sound driven by `SunState` and `WeatherState` (ADR 0023 §10). Birds and interface
  sounds stay silent until ADR 0016's M6 revision: owner question Q5's option (a), default;
  owner-revisable (asked 2026-12-16). Music is the owner's decision, outside rule 9's synthesis
  scope (Open items).
- Synthesis targets, models and gates per sound class are Appendix A (rule 9 throughout).
- Audio never feeds the simulation (ADR 0016 §1).
- Sound-effect ideas from the studied videos (the owner's 02:28:08Z request) are inputs to
  physically based synthesis only (rule 9). An agent cannot hear: every claim about sound here is
  an objective measurement or a design rule, and WAVs under `docs/audio/` go to the owner's
  listening pass.

### 16. Performance budgets per tier

The demo adds no allocation of its own. It runs on the default `SimProfile` (one for all tiers,
R1; ADR 0019 L5: a 96 m square window, 450 bodies, L2 at 1.6 LOW core-ms per tick) and must meet
the existing criteria:

| Budget | LOW | MID | HIGH | Source |
|---|---|---|---|---|
| Frame time p50 / p99 / p99.9 / max (PF-1) | ≤ 0.75T / T / 1.25T / 2T at 1080p60 | same at 1440p60 and on the 120 Hz preset | same at 4K60 and HIGH-120 | ACCEPTANCE PF-1 |
| Main thread per frame, p99 (PF-3): input, tick orchestration, interpolation, `EpochProducer::flush` and the render consumer's pulls, freezes and switches, submission only | ≤ 4 ms | ≤ 4 ms (≤ 3 ms at 120 Hz) | ≤ 3 ms | PF-3 |
| Worker core-ms per tick for navigation, animation, gameplay, inspection (the character controller and design commands included) | 3.0 | 5.5 | 10.5 | PF-4 |
| Worker core-ms per tick at the streaming target, whose jobs run below tick priority: streaming and generation, and background jobs such as the ghost (at most one in flight, ≤ 1.0 LOW core-ms per frame [ALLOC ADR 0024], PL-6) | 8 | 16 | 32 | PF-4; §6 |
| Headroom left in PF-4 at the streaming target (core-ms per tick), where the edit budget (building placement included), the build quota and the verification quota go | 14.5; DE-3 needs 2.1–3.8 of it | 40.4 (capacity) | 77.2 (capacity) | ADR 0022 L39; ARCHITECTURE §8.2; MID and HIGH [DERIVED ADR 0024: 87.5 − 47.1 and 187.5 − 110.3] |
| Build quota Q_b and verification quota Q_v (`SimProfile`, work units sized in LOW core-ms) | **TODO** (B-BUILD-2, B-BUILD-3); stage-0 Q_b in M3b | same (R1) | same (R1) | §6, §9 |
| GPU: bodies and characters (P2; the ghost overlay included) | 1.0 ms | 1.0 ms | 0.8 ms | ARCHITECTURE §8.1 [ALLOC SYN §5.2] |
| GPU: UI and debug (the sketch UI) | 0.2 ms | 0.2 ms | 0.2 ms | ARCHITECTURE §8.1 [ALLOC SYN §5.2] |
| GPU: lighting, atmosphere and post (depth of field included: the builder view's tilt-shift and the subtle eye-level DoF, M5) | ≤ 3.6 ms | ≤ 5.1 ms | ≤ 5.4 ms; HIGH-120 ≤ 3.0 ms | PF-12; allocation per ADR 0023 §6.1; DoF never charged to the reserve. DoF cost not measured; no DoF on HIGH-120 until B-L6; DoF is cut first, the eye-level DoF before the builder's (ADR 0023 §6.1, §16); PF-12 is checked at the golden-hour keyframe and on W-VISTA |
| Upload per frame; synchronous main-thread edit cost (DE-2) | ≤ 8 MB; ≤ 0.5 ms | ≤ 16 MB; same | ≤ 32 MB; same | DE-2 |
| Bulk construction (DE-3): first visible change; convergence of ≤ 64 k bricks | ≤ 2 frames; ≤ 30 ticks, or each slice within 2 ticks of its declared schedule for paced construction (§8) | same | same | DE-3 and its note |
| 100 animated characters, GPU (GM-2) | — | ≤ 1.5 ms | — | GM-2 |

- Under R1, simulation budgets (the build and verification quotas included) are equal on every
  tier; MID and HIGH headroom is capacity, not a larger profile.
- **The headroom exists only at the streaming target** (R1-6). At the measured generator's
  streaming demand the sums are ≈ 50–54 core-ms of 37.5 on LOW and ≈ 103–108 of 87.5 on MID
  (ARCHITECTURE §8.2), deficits of 12.5–16.5 and 15.5–20.5 core-ms [DERIVED ADR 0024: 50 − 37.5,
  54 − 37.5, 103 − 87.5, 108 − 87.5]: there is no headroom until O3 closes the gap. M3b's fixture
  is fully resident and does not stream. In M4b and M9, building's tick-priority work takes worker
  time from streaming, which then runs below tick priority (ARCHITECTURE §8.2's rule); ST-1 on BS2
  and BS3 is measured while building.
- **Priority** (AGENTS.md §1: Performance > Destruction > everything else). Construction over
  quota takes more ticks, not frame time, while real costs stay within their estimates, and never
  delays destruction (R1-7): verification has its own quota Q_v (§9), destruction edits take the
  edit budget first (§8), generation runs in the build queue and the ghost below tick priority
  (§6). A build or verification job whose real cost exceeds its deterministic estimate blocks its
  due tick and counts a hitch (§6; ADR 0018 §1), which B-BUILD-2 bounds: its pass rule allows 0
  build-queue or verification-queue jobs late at their due tick on BS1 and BS2 (Verification).
- **Memory:** mortar makes every full engine brick mixed. A tower's B8P payload grows from 0.76 MB
  (one material) to 1.53–2.09 MB (two to four materials); a castle holds 7.4–10.2 MB [DERIVED DR
  §3e from ADR 0020 §3's byte rule]. The design-op history (unbounded, §12) counts inside ME-2;
  B-BUILD-6 records its bytes per op. ME-1 and ME-2 apply unchanged.
- **Overview aliasing:** at 1080p and a 60° vertical field of view, a 2.5 cm voxel is sub-pixel
  beyond about 23 m [EST r06 §4.3]. M3b's top-down view at LOD 0 will alias until LOD > 0
  (M2) and TAAU (P5, M5). FLIP on lavapipe measures it as quality, not time.
- **New tick work** from the feature list (path wear at most 0.05 and the wetness plane at most
  0.2 LOW core-ms per tick [ALLOC ADR 0024]; slow world processes; verification; replay
  re-simulation while paused) fits only if O3 closes the deficit above. Each item has a work
  meter, sits below destruction and construction in XC-5's order (§8.1), and runs in B-TICK and
  PF-9. The ghost (at most 1.0 LOW core-ms per frame [ALLOC ADR 0024]) is not tick work: it runs
  on the background queue below tick priority, after streaming and generation (§6; XC-5).
- **Steady frame pacing during big collapses (item 17):**
  - 17a tick pacing: PF-9 (span at most 12 ms, stall 0), DE-7's meters, PH-4's overload order;
    first at M4, full at M8;
  - 17b upload and epoch pacing: DE-2's caps, DE-3's latency, DE-6 (no torn frames); first at M2
    under DS1–DS6, full at M8;
  - 17c presentation pacing: when GPU cosmetic meters bind, cosmetic work is reduced in the
    degradation order ADR 0023 §6.1 registers, never the matter or the frame;
  - 17d measurement: HM-7 on the owner's machine (§17) and DE-1 per tier at M8.
- **DE-2 stays unchanged during fades.** A raised upload cap during fades or fast travel is
  allowed only on a tier where PF-1 and PF-2 hold during the fade on owner runs (HM-7) and at M8;
  until then a slower coarse fill is accepted: for 1,200 MB uncompressed, 2.50 / 1.25 / 0.625 s on
  LOW / MID / HIGH [DERIVED ADR 0024: 1,200 MB ÷ (8, 16, 32 MB × 60 frames per second)].

### 17. Owner runs on the RTX 4080 (owner-run procedure)

The owner's machine (Windows 11, RTX 4080 16 GB, i7-13700K, 32 GB) is not a tier reference
machine (AGENTS.md §3). Owner runs judge feel, look and pacing on that machine; tier verdicts stay
with M8. One script family serves ADR 0023's look review (ADR 0023 §17) and this ADR's playtests.
The owner's review on the RTX 4080 is the final judge of the hero moments (20d).

**What agents prepare,** for each milestone with an owner gate or an owner review (M3b's SB-16,
M4b's SB-17, M5's AD-8 review of ADR 0023 §17, RV-1 and M9's SB-19), under
`tools/owner/<milestone>/`:

- `run.ps1`, a PowerShell script that:
  1. checks that rustup selected the pinned toolchain of `rust-toolchain.toml` and that the
     checkout is clean at the commit named in the checklist;
  2. builds `game-sandbox` and `vxe` from source in release mode (no shipped binaries, no CI
     minutes);
  3. sets the Windows thread policy of ADR 0018's amendment (tick workers prefer performance
     cores, EcoQoS off; §24) and records it;
  4. runs each hero path of the milestone live at preset **OP-1** (the MID preset, 2560 × 1440
     output, 60 Hz) and at the owner's native display mode, 5 replays per path, writing frame
     records (engine timestamps; PresentMon too if the owner has it) and keyframe PNG captures;
  5. starts a free playtest with session recording on, then replays the recording on the same
     machine and writes the hash-lane comparison;
  6. writes `provenance.json`: git commit, date, OS build, CPU, GPU adapter, driver version, wgpu
     backend (DX12 or Vulkan; ADR 0011 governs the GPU API, so the script records which one
     ran), display model, resolution, refresh rate, HDR state, the owner's brightness setting,
     and the AI-6 fields (command, exit status, stderr tail, artifact list);
  7. computes HM-7 (PF-1, PF-2 and DE-1 at OP-1) and prints pass or fail per path;
  8. packs everything into `results-<milestone>-<date>.zip`.
- `checklist.md`, the questions the owner answers, per hero path and for the free session:
  - accept, or revise with notes, in the owner's own words;
  - builder feel: is the ghost immediate; do walls, roofs and fences build up the way you want;
    are snapping and corners helpful; did anything need a menu; did anything fail or refuse;
  - look (from M5): light, atmosphere, materials, the living world; anything that reads as copied
    from either reference or from the owner's reference images (ADR 0023 AD-7 (iii));
  - eye-level depth of field (from M5): the sweep of frame caps 0.001, 0.002 and 0.003 of the screen
    height with far asymptotes 0.001 and 0.002, and none (defaults in force: a cap of 0.003 and a
    far asymptote of 0.001), with 0.004 and 0.007 as calibration points (ADR 0023 §5, B-DOF-EYE):
    which strength, if any, the owner wants, and whether the background may soften behind a sharp
    character;
  - pacing: any stutter during collapses, any visible pop-in (with the time), anything that felt
    like a loading screen;
  - sound (once M6 has delivered): rule 9's listening questions; never answered by agents;
  - the nudge A/B toggle (§13.3): which setting the owner prefers;
  - optional: the same run on the UHD iGPU, marked informative (LOW-iGPU is deferred to M8, ADR
    0019 L27).
- `results.schema.json`, the JSON the owner fills: verdicts, answers, notes, HM-7 output and the
  file list.

**What the owner reports back:** the zip (provenance, frame records, captures, session files,
hash-lane comparison, HM-7 output) and the filled checklist.

**What agents do with it:** record the verdicts in STATUS.md (never marking a human gate passed
on their own); file owner-machine numbers under `docs/benchmarks/` labelled "owner machine, not a
tier reference (AGENTS.md §3)"; such numbers never close a tier criterion. Agents re-run returned
sessions here as DT-5 data points and turn every "revise" into a task and, where possible, a new
metric. Owner-run images go under `docs/art/reviews/<date>/` only when they are our own renders
with provenance.

**HM-7** (frame times on the owner's machine; ACCEPTANCE §4.13): at OP-1 on the RTX 4080, at
least 5 replays per path; PF-1 p50 ≤ 12.50 ms, p99 ≤ 16.67, p99.9 ≤ 20.83, max ≤ 33.33; PF-2 p99
≤ 2 ms; DE-1 on the collapse paths HP-4 and HP-5: p99 ≤ 16.67 ms, max ≤ 25.00, 0 frames above
33.33 [DERIVED ADR 0024: 0.75T, T, 1.25T, 2T and 1.5T at T = 16.67 ms]. It is recorded at M4b
(HP-4), at M5 (HP-6 and HP-1's builder-view part) and at RV-1 (HP-1's swoop leg, which needs the
swoop into third person of the M4b+ track, §13.2), and gates at M9; it is never a tier result.

The objective checks are necessary gates; the owner's verdict is the final gate and may reject
any item whose metrics pass. In this container agents keep the Windows build green with
`cargo check --workspace --all-targets --target x86_64-pc-windows-gnu`, window and input code
included (AGENTS.md §3).

### 17.1 Hero moments: scripted paths, captures and checks (item 20)

- **`HeroPath` record (20a)** (vx-reflect, JSON, versioned): world seed and `gen_hash`; a start save
  or checkpoint; a journal of simulation Commands at ticks; camera keys (time in ms, mode,
  position, orientation, field of view, depth-of-field preset); a spline with an ease; a character
  input script; duration; the capture plan; the list of checks. A `gen_hash` change fails the path
  loudly.
- **The suite** has 10 paths, inside the owner's 5–10:

| Path | Moment | Items | Earliest run | Owner review |
|---|---|---|---|---|
| HP-1 | Builder pass at golden hour: paths and bridges first, then plastered, tile-roofed houses with climbing roses over the hamlet, ending in the swoop; tilt-shift, then the eye-level DoF | 1a, 5c, 6, 11 | M5 (builder-view part); RV-1 (swoop leg) | M5; RV-1 (swoop leg) |
| HP-2 | Eye-level walk through a city street from day to night, crossing a glade with large trees and rounded rocks (a pond only if O12 and Q2 allow water); the subtle eye-level DoF | 1f, 2b, 9d, 12 | RV-1 | RV-1 |
| HP-3 | Vista from a castle wall walk to the tier's view distance | 2a–2e | M2 + M3 | RV-1 |
| HP-4 | Castle wall collapse with dust; slow-motion replay from 2 angles | 1c, 13, 14, 17 | M4b | SB-17 |
| HP-5 | Fire through a timber district in rain; soot and wet stone | 3d, 3e, 4c, 16 | M4b+ | RV-1 |
| HP-6 | Time-of-day sweep from golden hour to night over the hamlet, ending with the camera turned toward a castle on a hill across the valley, its silhouette and lit openings at night in the vista preset (deep focus; the W-VISTA fixture castle until world castles exist) | 1b, 1f, 2c | M5 | M5 |
| HP-7 | Flight at 40 m/s over the landscape | 2d, 2e, 17 | M2 + M3 | RV-1 |
| HP-8 | Rubble greening time-lapse | 3c, 3f | RV-1 | RV-1 |
| HP-9 | Photo-mode path-traced shot of the destroyed state | 15 | RV-1 | RV-1 |
| HP-10 | Cold start to the first world frame, then load a save | 19 | M4b+ | M9 |

- HP-1 and HP-2 follow the timelapse's two halves, a build and then an eye-level walk through day,
  dusk and night [MEAS R-TB §11]; HP-1's script builds paths and bridges first, as the timelapse's
  landscape-first order does [MEAS R-TB §0]. No terrain-sculpt tool is added for it.
- **The owner's reference situations** (ADR 0023 R-OI; §17 item 6 there): HP-1 builds plastered,
  tile-roofed houses at golden hour in the builder view; HP-2 crosses a glade at eye level, with a
  pond only if water is in scope; HP-6 ends on a castle at night, seen across a valley in the vista
  preset rather than from overhead; **HP-1w**, a winter variant of HP-1 (the same `HeroPath` with
  journaled season and snowfall commands: static snow on built matter, falling snow, ending in the
  swoop to a snowy hamlet street), runs once SC-ART-5's content exists. These are situations, never
  compositions: every building, tree and camera is our own; no path frames a single cottage from a
  low builder view at low sun, a castle from overhead at night, or a tower from a low camera in
  snow, so none reproduces a reference image's subject, framing and time of day together; the
  owner's originality review (AD-7 (iii)) covers them. Whether HP-1w counts as an eleventh path,
  beyond the owner's 5–10, or replaces one is the owner's decision.
- **M3** runs a traversal-lite path over the static W-TG-L fixture (horizon views, no streaming)
  with the HM-2 runner; **SB-16's paths are builder sessions on W-SB**. HP-3 and HP-7 run once M2
  and M3 are both done, with ST-1.
- **Automated screenshots (20b):** keyframe PNG and PFM through `render.capture`; analysis windows
  with depth, VB ids, CoC, motion and transition rectangles; nightly, not in `cargo test`; preset
  1920 × 1080 internal at TAAU 1:1 with the MID `LodPolicy`. Only owner-review sets are committed.
- **Objective checks (20c):** HM-1 (replay equality), HM-2 (image invariants), HM-3 (pop-in,
  flicker, clipping; the pop threshold τ_pop is a TODO(threshold) that B-LOD-POP sets, and GX-6's
  flicker threshold τ_f a TODO(threshold) that M5 sets), HM-4 (tier
  frame times, M8), HM-5 (audio, rule 9), HM-6 (owner verdict), HM-7 (frame times on the owner's
  machine at OP-1). Definitions: ACCEPTANCE §4.13. No visible LOD pop-in (2e; ADR 0023 §12) is
  checked here by GX-13 inside HM-3.
- **Runner:** M3 adds only the `HeroPath` record and the HM-2 runner in `vxe --headless`, limited
  to what SB-16 needs; the pop detector arrives with HM-3 in M5; the full `vx-test` stays in M7.

### 18. Milestone labels

- **M3b "Playable building prototype"** and **M4b "Explorable destructible sandbox"** are
  inserted. M0–M9 keep their numbers and meaning, except that M9 is redefined (§21). Option A gives
  the reasons: the existing references (247 at `2f48f7d`) stay valid, nothing collides, and
  `\bM3\b` and `\bM4\b` searches do not match the new labels.
- **The M4b+ feature track** is not a milestone: it has no exit gate of its own and blocks nothing
  before M9. Each of its items has its own checks (a PL gate or the criteria §23.2 names), which
  pass by M9 (M9 gates 5 and 6, §21). Making it a milestone would put about 25 items on the
  critical path M0 → M1 → M2 → M4 → M4b → M9. The engine-side first cuts of items 1f, 3b, 3c and
  15a (`SunState` and its Commands, the edge-wear term, AD-10's freshness and moss, the photo
  session) are M5 scope, not track items (§22); only their sandbox gestures and UI are on the
  track.
- **RV-1** is an owner review point after M4b and M5, not a milestone: it blocks nothing, and its
  "revise" verdicts become tasks that close before M9.
- Each milestone has one name, the one in §22; the progress board uses the same names;
  `tools/progress/features.json` records the M4b+ track's state item by item (the board does not
  yet render it).

### 19. M3b: playable building prototype

**Scope** (what a player can do): in a window, on a fixture terrain, draw walls, paths and towers in
the builder view and with a free camera. The engine turns each stroke into masonry, with doors where
paths meet walls, stairs where paths are steep, simple roofs, footings and piers. A ghost shows the
result while the player draws. After release, the first slice lands at the generation job's due tick
if no earlier op is placing, else after them, and is on screen within ≤ 2 frames (DE-3's
first-visible bound), and the element builds up over ticks; generation cost is not measured
(B-BUILD-2). Undo and redo; carve with a simple tool; save the session and replay it bit-exactly.

**The M3b core (gating; sub-features of §23.2).** Slice order for walls and roofs (6a, 6b),
reverse slice order of undo (7b), the ghost, snapping and smart corners (8a–8c), unlimited undo
(8e: SB-9, entry size and depth 10³), no failure states (8f: G1, G2), doors (9a) and the stair
rule's tests (9b: SB-4). Placement uses
the topological wave order and the declared slice schedule of §8, with matter appearing per slice
and no settle motion. PL-5 (ii), PL-6 and PL-9's entry size run at M3b and report; they gate at
M9 (gate 6, §21).

**Non-gating first cuts, only if free** (they never block M3b's exit): fences as a wall style
(6d); the swoop to the free camera (11); the `construction` event emitted silently (10c). Moved
out of M3b: the time-of-day control (1f) and soft worn edges and moss (3b, 3c), whose engine parts
are M5 scope and whose sandbox gestures and UI are on the M4b+ track (§22); to the M4b+ track: the
cold start (19a, 19b), the gesture set and `Restyle` (8d; M3b uses keys and a one-level tool
strip, stub 10), PL-8, PL-17 and PL-9's 10⁵-op runs.

| Part | Content |
|---|---|
| Platform and presentation | vx-platform (winit); vx-gpu surface and swapchain; vxe's interactive loop; vx-render's P7 UI and a minimal display transform; direct sun only (M3's lighting) |
| Simulation | vx-sim stage 0: T1 Design and Edit commands and the build queue; T2 stub; T3 apply on M1's `VoxelWorld`; T8 hash lanes and replay ring; T9 epoch. vx-entity tables |
| Building | vx-build v0: walls, paths, stairs (rule tests only; first judged with the controller at M4b, §20), towers; running-bond masonry with bed joints on engine-brick faces; doors where paths meet walls at ground level; tower radial roofs and convex hip roofs; footings and piers from unverified spacing data; captured inputs and stable design ids (§5); `Place` with its oracle |
| Game | game-sandbox: sketch UI with stroke smoothing, snapping and the ghost preview (A3); builder and free cameras; a carve tool (`Command::Edit(Carve)`, radius clamped); undo and redo with an unbounded history; session save and replay |
| World | fixture W-SB: W-TG's terrain generator on a 4096 × 1024 × 4096-voxel extent [ALLOC ADR 0024], 102.4 × 25.6 × 102.4 m, whose chunk table is 64 × 16 × 64 = 65,536 entries × 8 B = 512 KiB [DERIVED ADR 0024 from ADR 0019 L15]; the buildable area is clamped to the anchor's ±48 m window |
| Sessions | BS1 and BS2, and PL-10's gesture sequences, use 20–40 % edits among their design steps [ALLOC ADR 0024], around the timelapse's 30 % of classifiable active steps [READ R-TB §3.2; not re-checked, R-TB §11.2] |
| Owner run | `tools/owner/M3b/`: PowerShell script, checklist, results template (§17) |

**Stubs** (`// STUB:` in code, and listed in STATUS.md):

1. T2 has no admission or slicing by vx-world: `Place` slices apply in emitted order under a fixed
   per-tick brick cap, a stage-0 `SimProfile` value recorded in sessions. It is not a DE-3 claim.
2. T4–T7 are empty: no structural checks, so everything stands and carved remnants float.
3. Non-convex footprints get flat roofs.
4. The session file is a versioned JSON-lines stub, not ADR 0017's format.
5. The terrain is the W-TG fixture generator, not vx-gen.
6. Lighting is M3's direct sun with a minimal display transform: a mechanics prototype, not a look
   prototype. No look subset (sky, AgX, grading presets) moves before M5; this settles ADR 0023's
   question C24.
7. It is silent (§15) and has no character (M4b).
8. The build quota and the unit costs are stage-0 `SimProfile` values chosen for the prototype and
   recorded in sessions; B-BUILD-2 sizes them (records from M3b, threshold in M4) (§6; R2-2).
9. Character values other than the 1.8 m height and r06 P5's radius and step height (eye height,
   maximum walkable slope, maximum riser, mass, clearance margins) are stage-0 values in
   vx-build's character record, recorded in sessions; the character ADR replaces them before M4b.
   SB-4's clearance and riser tests run against the recorded values (§7 rule 12, §13; R2-2).
10. Tool choice is keys and a one-level tool strip; the gesture set (§13.1) is on the M4b+ track.
11. Units appear per slice with no settle, puff or debris presentation (§8.1).

**Depends on:** M1 (contracts frozen at gate 5, ADR 0021 included); M3 gates 1, 3, 4 and 5
(B-ORACLE-1, the SC goldens, B-ARCH-3, ADR 0011) and B-ATOM-1's first run, because M3b's
progressive placement uploads through the path that DE-6 (0 torn frames) and B-ATOM-1 check; and
vx-test's FLIP port and replay verification, brought forward from M7 to M3 and M3b (§4). M3 gate 2
(B-ISA) does not block M3b (R2-6); M3's gate 6 (the `HeroPath` record and the HM-2 runner,
§17.1) does. Not on M2, M4, M5, M6 or M8, nor on M7's other work.
**Starts earlier:** vx-platform (which needs only vx-core) now; the `Place` specification before
M1 gate 5 (Follow-up 2); vx-build v0, vx-sim stage 0 and camera math once M1 freezes (CPU work,
headless, testable here); surface presentation and the UI pass once vx-gpu exists in M3's track.

**Exit gates** (each re-runnable by a reviewer; the criteria are in ACCEPTANCE §4.12):

1. SB-1: BS1 replays with equal hash lanes at 1, 2, 3 and 7 workers with schedule fuzzing, in
   debug and release (B-BUILD-1).
2. SB-2: generator oracle and totality over 10⁴ random clamped designs [ALLOC ADR 0024], with the
   envelope of every merge and undo op.
3. SB-3: `Place` against the dense reference over 10⁶ random ops, 0 mismatches.
4. SB-4: rule tests for doors, stairs (risers at most the style's maximum riser), roofs, supports,
   bed joints, access and clearances from the recorded character values (B-WALK-1, static part).
5. SB-5: render goldens of BS1 views on lavapipe under GX-2's rule (B-GOLD-SB).
6. SB-6: input replay with recorded frame and tick stamps (B-INPUT-1) and a windowed smoke test
   under Xvfb at interpolation factor 1 (B-WIN-1). lavapipe exposes presentable Xvfb surfaces and
   present modes in this container (vulkaninfo) [MEAS PM §2.4]; B-WIN-1 checks actual
   presentation. The Khronos validation layer is not installed here, so the error source is wgpu's
   error scopes (Verification).
7. SB-7: camera independence for the builder and free cameras (B-CAM-1).
8. SB-9 and SB-10: undo round trip (B-BUILD-6) and merge after carve damage (B-BUILD-5), with
   their supersession, captured-input and `SetConfig` cases.
9. SB-8: construction cost records for a wall, a tower and a roof, and the ghost job (B-BUILD-2);
   no throughput threshold yet; 0 build-queue jobs late at their due tick on BS1 (B-BUILD-2's
   pass rule).
10. Layering: EN-5 and DT-8 with the new crates (simulation crates build without wgpu and winit,
    and contain no camera types); the Windows `cargo check` passes.
11. STATUS.md lists every stub above.
12. SB-16: the owner playtest of builder sessions on W-SB with `tools/owner/M3b/`. It is a
    silent feel review unless M6's A1 phase has delivered (§15). ADR 0023's M3b review (AD-8 at
    M3b) is held inside SB-16 and covers form and building rules only, as ADR 0023 §17 and §19
    say. SB-16 passes when the session is recorded and the owner's verdicts are filed; an AD-8
    "revise" verdict creates work items and does not fail M3b (ADR 0023 §17).
13. PL-1 (order part): 0 order violations on the wall, roof and opening corpus; every unit's full
    support set applied before the unit.
14. PL-7: stroke fitting idempotent, sample-rate independent, junction corpus without gaps or
    overlaps.
15. PL-10: no failure over 10⁵ random gesture sequences (build mode, no physics).
16. PL-11: doors at every path-wall crossing, slices within 10 ticks of contact.

**ADR 0023's M3b items** (ADR 0023 Verification, "Automated checks and when they start"): the AD-4
lint; the AD-7 (i), (ii) and (iv) lints; the tint tests; B-REP-MASONRY with AD-5 and GX-4's leak
check on vx-build v0's output; the B-STR-2 re-run if its condition holds. They run in M3b's CI and
pass before its exit; ADR 0023 owns their thresholds. The AD-4 lint covers ADR 0023 §4's revision-4
rows (turret tiles, quoins, string courses, voussoirs, chimney courses, the exposed-stone share) for
the pieces vx-build v0 realises, and B-REP-MASONRY's plastered-wall case reports its exposed-stone
share. **Visual targets at M3b are form targets only** (no look item gates M3b; ADR 0023 §19): the
M3b form review (AD-8) sees the roof and plastered-wall fixtures at 3 m and 10 m with their realised
sizes beside ADR 0023 §4's ranges, as numbers; the owner's reference images are never shown from the
repository.

Gates 1–11 and 13–16 are agent gates. When they pass, the board shows M3b as "in progress: awaiting
the owner playtest"; M3b is done when SB-16 is recorded. M3b is off the critical path, so waiting
for the owner blocks nothing except M4b's exit; M5's exit waits for M3b's agent gates, not for
SB-16 (§22).

### 20. M4b: explorable destructible sandbox

**Scope:**

- The sandbox moves onto vx-world (admission, slicing, residency, the active focus point) and
  vx-io (journal, checkpoints).
- Verify-then-place with its load case, verification queue and quota, bound certificates and the
  reinforcement ladder (G3); support-ordered slices with temporary supports (§8); destruction
  edits first in T2.
- Masonry fracture along joints (DR's D2), implemented in M4 (§10), tested on built structures; the
  bond rule.
- Destruction tools: `Carve`, projectiles and impulses through vx-rigid, and structural failure
  (the tool set: owner item 13, §23); in M4b the hammer and demolition (§10.1);
  persistent rubble (N3 bake, O10); baking sleeping rubble before placement, the bounded wait for
  active bodies and the character's depenetration (§11).
- B2 merge under physics damage, B4 repair and B3 ruin freeze; the rewind ring and `Rewind`
  (Proposed, §12); `SetFocus`.
- vx-character and vx-anim's rigid-parts baseline; third-person and first-person cameras.
- P6: dust and smoke; the water surface as ADR 0013's O12 decides.
- Footstep and destruction events emitted for M6; silent unless M6 has delivered.

**Depends on:** M3b and M4 (which needs M2); the masonry ADR before M4's fracture work and the M4b
and character ADRs before M4b work (Follow-ups 4 and 5); the weather ADR at M4b's entry (§24).

**Exit gates:**

1. SB-11: no failure in build mode under physics (B-BUILD-3), with PL-10 under physics.
2. SB-12: construction order, 0 detachments and 0 L1, L1.5 or reference failures during placement
   (B-BUILD-4), with PL-1 under G3.
3. SB-13: joint-following fracture (B-BUILD-7); the masonry ADR sets its threshold X before the
   run.
4. SB-14: character traversal and controller oracle (B-CHAR-1, B-WALK-1).
5. SB-15: sandbox persistence (B-PERSIST-1 on BS2).
6. SB-1 on BS2 (destruction and the character included), PL-19's hammer part on BS2, SB-7 with
   all four cameras and `SetFocus` switches, and SB-9 and SB-10 with physics damage.
7. PH-1 = 0 over BS2; DE-5 (i)–(iii) on BS2 with construction running (R1-7); DE-3 and DE-7 meters
   on BS2 with M4's K, construction and destruction ops reported separately. DE-3's bound applies
   to construction from its first slice; waits before the first slice are reported in a separate
   meter, and W_wait is set by SB-10 (§11).
8. SB-5 extended to third-person and first-person views and rubble; B-ANIM-1's correctness part
   on lavapipe for the character.
9. SB-8 against the construction throughput threshold set in M4 (ADR 0019 L26), with 0
   build-queue or verification-queue jobs late at their due tick on BS2 (B-BUILD-2's pass rule).
10. Layering and the Windows check as in M3b; STATUS.md lists every remaining stub.
11. SB-17: the owner playtest: builder sessions, a third-person walk on BS2 and hero path
    HP-4. HM-7 is run with it and recorded, pass or fail; a fail is a STATUS.md risk with a
    performance task, and HM-7 gates at M9.

**Gating at M4b** (inside the scope and gates above): verify-then-place under physics with the
topological order (gates 1 and 2: SB-11, SB-12; PL-1 under G3); the hammer and demolition (13a;
gate 6: PL-19's hammer part); collapse from structural integrity (13d, through M4); no failure
states under physics (8f; gate 1: PL-10 with SB-11); doors (9a) and stairs traversed by the
controller (9b; gate 4: SB-14, B-WALK-1's dynamic part); P6 dust and smoke; the character's
rigid-parts baseline (gates 4 and 8).

**The M4b+ feature track (non-gating).** It starts when M3b and the needed M4 gates are done, runs
alongside M4b and RV-1, and ends at M9. Each item has its own checks (a PL gate or the criteria
§23.2 names), which pass by M9 (gates 5 and 6, §21). Items: settle motion (6a, 6b, 6d; after
B-ANIM-PLACE), trees (6c), build debris and reversed debris (7a, 7b), gestures and `Restyle` (8d;
PL-8, PL-24), PL-9's 10⁵ runs, ivy (9c), lanterns (9d), path wear (9e), nudges and puffs (10a,
10b), the swoop into third person (11), foot planting and leaning (12a, 12b), catapult and barrels
(13b, 13c; after their ADR), slow-motion replay (14a–14c), the sandbox's photo-mode UI (15a; the
photo session is M5's), rain and wetness (16a), the fire toy (16b), soot rendering (3e) and rubble
greening in the sandbox (3f), worn edges and moss in the sandbox (3b, 3c; their engine parts are
M5's), the time-of-day gesture and UI (1f; `SunState` and its Commands are M5's), chimney smoke
(4c), the degradation order (17c) and the cold start (19a, 19b). Each item starts after its
planned ADR where §24 names one. `tools/progress/features.json` records the track's state item by
item; the milestone table shows its aggregate state.

### 21. M9: flagship demo (redefined)

M9 is renamed "Flagship demo: cozy building-and-destruction sandbox". SYN §6's "the game crate and
demo world" becomes:

- **World:** an open world built at human scale from a world plan: terrain by vx-gen with M2's
  streaming and clipmap LOD; castles, ruins and a walkable city realised through vx-build's rules
  and certified offline (§3). The planned ADR: World plan sets its extent and content before M9
  work starts, its castle and vista part by M5 (§24); ADR 0023 §12 (castle typology, landforms,
  vista rings, landmark arithmetic, the tiled landform grid, the CI stand test and the LOD-direct
  report) is an input to it. Hero paths HP-1 to HP-10 run in it (§17.1).
- **Look:** M5's lighting and atmosphere, P5 TAAU and P7 post, with ADR 0023's look; the name is the
  owner's, and the UI and font come from a later ADR before M9 (ADR 0023 Open items; planned ADR: UI
  and font, §24). **Visual targets at M9:** ADR 0023's checks and the owner's final AD-8 review on
  hero paths that include the four situations of the owner's reference images (§17.1): plastered,
  tile-roofed houses at golden hour, an eye-level glade (a pond only if O12 and Q2 allow water), a
  winter hamlet with falling snow, and a castle at night; each is our own content and composition
  (ADR 0023 §17 item 6), and only the owner judges the look.
- **Audio:** M6, with footsteps, and the construction event if ADR 0016's revision accepts it.
- **Characters:** bone fragments with a joint seam splat (vx-anim, r06's default).
- **Navigation:** vx-nav and vx-space for GM-1 (creatures or NPCs if the world plan has them;
  GM-1 must pass either way, because M9's gate names every criterion).

**Exit gates:**

1. Every SB criterion passes on the demo build, with BS3 added where a criterion names sessions.
2. SB-18: frame time on BS3, per tier, on M8's reference PCs.
3. SB-19: the owner's demo playtest, including ADR 0023's final look review (AD-8) and its owner
   originality review (AD-7 (iii)).
4. SB-20: planned structures stand when they enter the simulation window on BS3 (§3; R1-10).
5. SYN §6's gates, unchanged: every criterion in ACCEPTANCE.md is met on all three tiers, with
   records; STATUS.md is complete; the 2AFC listening gate passes (AU-10).
6. Every M4b+ item's §23.2 checks pass; every hero path HP-1 to HP-10 passes HM-1, HM-2, HM-3 and
   HM-5; HM-7 passes on the owner's machine at OP-1; HM-6 records the owner's acceptance of every
   path; AD-14 holds on the demo world plan; the RV-1 tasks are closed.

**Depends on:** M4b, M5, M6, M7 and M8.

### 22. Updated milestone plan

This table replaces SYN §6's table as the plan in force; SYN §6's body is not rewritten. Gate
texts for unchanged milestones are abridged; SYN §6 (as amended by ADRs 0019, 0020 and 0022) has
them in full. "Added" marks the gates this ADR and the feature list add; ADR 0023's items are
named where they land. The M4b+ track and RV-1 are rows of the table but not milestones (§18).
Every sub-feature's first cut and full milestone are in §23.2. The State column is a snapshot;
`docs/STATUS.md` and `tools/progress/milestones.json` carry the current state.

| Id | Name | Scope | Exit gates (all must hold) | Depends on | Unblocks | State (2026-12-16, at `300424a`) |
|---|---|---|---|---|---|---|
| M0 | Foundations | vx-core, vx-json, vx-reflect, vx-trace, vx-image, vx-wav, vx-jobs, vx-bench | unchanged: (1) workspace test and clippy pass; (2) `dmath`, RNG and hash goldens exact across the x86-64-v3 and AVX-512 builds; (3) vx-jobs ordered combine: 1 bit pattern over 1,000 runs, 1–7 workers, schedule fuzzing; (4) icount mode with pinned LL recorded; (5) CAL-1 VM half recorded; (6) ADRs 0002–0004; B-COMP-2's first run (ADR 0019 L4) | — | M1 | done on Linux: gates 1–6 met, each independently reviewed (B-0003 to B-0006); open: B-COMP-2 (idle VM) and the owner's Windows runs |
| M1 | Voxel contract and CPU twin | vx-voxel, vx-lod, vx-epoch, vx-raycast; the vx-material schema, now with the `Masonry` pattern value (§10) and `phys_class`; W-TG, W-CITY and W-RUB fixtures; the freeze items F1–F8 (below) | as amended by ADR 0020: (1) 0 mismatches against the dense reference over 10⁶ `EditOp`s; (2) every traversal mode matches the reference mode with 0 hit mismatches on 2²⁰ rays per view; (3) B-REP-1, B-REP-LIT, B-FMT-1 records; (4) B-AADF-1 and ADR 0008; (5) contracts frozen (ADRs 0005–0007, 0020, 0021), with the freeze items frozen or listed as versioned extensions with their owners, and schema tests for `phys_class` and the `Masonry` value; B-ID-1's first run (ADR 0019 L4) | M0 | M2, M3, M4, M6; M3b's headless parts may start | in progress: stages A and B done (vx-voxel, vx-lod, vx-raycast, fixtures reviewed and merged; gate 1 passes); stage C recorded (B-0007 to B-0009; gate 2 passes, gate 4 met); vx-epoch merged (321686a) and at ADR 0021 revision 7; open: gate 3's B-REP-LIT, not met as specified (ADR 0028 L53), ADR 0027, gate 5's freeze (ADR 0025) |
| M2 | World, persistence, generation | vx-io, vx-gen, vx-world; region tint sets (ADR 0023 §14) | (1) generator determinism, serial vs parallel and across the two build targets; (2) B-STR-2, B-GEN-X and ADR 0009 (O3); (3) B-PERSIST-1, 100 of 100; (4) B-COW-1 and B-RES; (5) ADR 0010 and DE-2 meters under DS1–DS6; B-FAR-DET-1's first run (ADR 0019 L4); added: (6) B-RES ring counts and pool use per tier on W-VISTA, the vista and residency ADR's per-tier view distance, and AD-14's first run on W-VISTA's fixture castle | M1 | M4, M7 | not started |
| M3 | GPU path on lavapipe | vx-gpu, vx-render (P0–P4, direct sun, debug views), `vxe --headless`; vx-test's FLIP port; the `HeroPath` record and the HM-2 runner (§17.1) | (1) B-ORACLE-1; (2) B-ISA in CI; (3) B-GOLD-1+ goldens for SC1–SC5; (4) B-ARCH-3; (5) ADR 0011; B-ATOM-1's first run (ADR 0019 L4); added: (6) the `HeroPath` record round-trips through vx-reflect, and the HM-2 runner passes (all zero) on a traversal-lite path over W-TG-L on lavapipe | M1 | **M3b** (gates 1, 3–6 and B-ATOM-1), M5, M8 | not started |
| **M3b** | **Playable building prototype** | §19: window, input, interactive loop, sketch building with masonry, doors, roofs and supports, the stair rule; the M3b core of the feature list; builder and free cameras; carve; undo; sessions | §19 gates 1–16 (SB-1 to SB-10; SB-16, a silent feel review unless M6's A1 has delivered, with ADR 0023's M3b review inside it; PL-1's order part, PL-7, PL-10, PL-11; layering; stubs listed) and ADR 0023's M3b items | M1; M3 gates 1, 3–6 and B-ATOM-1 | M4b, the M4b+ track; M5 (its agent gates, for M5 gates (6) and (10)) | not started; vx-platform may start now |
| M4 | Destruction and physics | vx-struct, vx-rigid, vx-fields, vx-sim (full pipeline); the G-D4 and G-D8 thresholds (ADR 0019 L26); `Masonry` semantics in vx-struct (the masonry ADR); N4 impulses as transient loads; the soot and age planes written; the fire field | (1) B-CONN-1; (2) B-ST-1, B-ST-5, B-ST-6 and ADR 0012; (3) B-RB-1..3 and B-CCD-1; (4) B-DET-2 over DS1–DS10 at 1, 2, 3 and 7 workers; (5) PH-1 = 0 over 10⁵ ticks; (6) B-TICK; (7) B-BAKE+ (O10); (8) B-MM-1, B-FL-1 (O12) and ADR 0013; added: (9) the attribute planes (freeze item F5) persist exactly across a checkpoint round trip, including the age saturation sweep at a tick beyond the wrap; (10) L2 publishes per-bond damage rates before commit on the reference slow-failure scene | M2 | **M4b**, M7, the M4b+ track; M5 (gate (9), for AD-10's M5 part) | not started |
| **M4b** | **Explorable destructible sandbox** | §20: the sandbox on vx-world and vx-io under physics; verify-then-place; joint fracture on built structures; the hammer and demolition; rubble; the character; third-person and first-person cameras; P6 | §20 gates 1–11 (SB-11 to SB-15, SB-17 with HM-7 recorded on HP-4; determinism, ledger, DE-5 and meters on BS2) | M3b, M4 | M9, RV-1 | not started |
| M4b+ | Feature track (non-gating) | §20's list of items | none of its own: each item's §23.2 checks pass by M9 gate 6 | M3b and the needed M4 gates; each item's planned ADR (§24) | M9 gate 6 | not started |
| M5 | Lighting and atmosphere | vx-light; P5 TAAU; P7 post (AgX, ADR 0023's look transform, depth of field with tilt-shift in the builder view only and a subtle untilted DoF at eye level, bloom); the look of items 1–5 (ADR 0023); the engine-side first cuts of 1f, 3b, 3c and 15a: `SunState` and its Commands (test Commands included) in `vx-sim::weather`, the P4 edge-wear term, AD-10's freshness and moss, the photo session in `vxe` and vx-render (§10.2, §13.5) | SYN §6: (1) furnace and energy within ≤ 5% of the path-traced reference; (2) GX-5 frame counts on lavapipe; (3) B-L5, B-L8, B-L14 (O8, O9); B-L4+ (ADR 0019 L4) and B-L7 (ADR 0022 L38); (4) B-HIST-1, B-SMOOTH (O6, O7); added: (5) GX-2 goldens of P5 and P7 post on SC1–SC5; (6) ADR 0023's M5 items as its milestone table lists them (AD-1, AD-2, AD-3's schema, reload and replay, AD-6, B-SMOOTH with style scenes, B-VEG with its memory leg, B-DOF-EYE's sweep captures, B-L8 vista counts, B-REP-MASONRY complete with AD-5); the first full AD-8 and AD-7 (iii) are reviews at M5's exit, not gates (ADR 0023 §17); (7) GX-12 to GX-16, AD-9, AD-10's freshness and moss assertions (on the attribute planes M4 delivers; rubble greening, soot and wetness at RV-1), AD-11, AD-12 and AD-13 (i)–(iii) and (v)–(vii) on lavapipe (AD-13 (iv) on HP-3 and (viii) at RV-1); (8) ADR 0023 §6.1's PF-12 allocation with lavapipe ray and step counts at noon and golden hour (B-L8 counts) and the degradation order implemented; (9) GX-13's detector calibrated by B-LOD-POP; (10) HM-7 recorded on HP-6 and on HP-1's builder-view part (HP-1's swoop leg at RV-1) | M3; M3b's agent gates (§19 gates 1–11 and 13–16) for gates (6) and (10); M4 exit gate (9) (attribute planes) for AD-10's M5 part; the weather ADR's `SunState` part before M5's time-of-day work and its cloud part before cloud coverage | M8, M9, RV-1 | not started |
| RV-1 | Owner review point (not a milestone) | HP-2, HP-8, HP-9 (and HP-3, HP-5, HP-7 once runnable); HP-1's swoop leg; SC-ART-11 to SC-ART-13; AD-10's rubble, fire and wetness fixtures; AD-13 (iv) on HP-3 and (viii); HM-7 on these paths | the owner's verdicts recorded; every "revise" becomes a task that closes before M9 | M4b, M5 | tasks before M9 | not started |
| M6 | Physically based audio | vx-audio-synth, vx-audio-prop, vx-audio-out, vx-audio, vx-audio-qa; vx-space (air graph); Appendix A's classes; phase A1 (contact and impact synthesis and the `construction` event) before SB-16 where the track allows | (1) B-AUD-OBJ; (2) B-AUD-CPU; (3) WAVs and objective reports under `docs/audio/`; (4) patent review; (5) recording programme started; B-2AFC deferred; added: (6) the AU-3 additions pass on B-AUD-OBJ's scenes and on a construction scene, with WAVs of construction, debris and the three named sounds under `docs/audio/` for the owner's listening pass | M1 (parallel) | M9 | not started; owner recordings needed |
| M7 | AI-native tooling | vx-ctl, vxctl, vx-mcp, the vx-test scenario runner (its FLIP port and replay verification come in M3 and M3b); VXP `replay.seek` (PL-21) | (1) a VXP JSONL session replays DS4 with identical hashes; (2) hash-lane bisection; (3) every criterion with Where = c in CI with work meters (AI-8); added: (4) the hero suite runs from vx-test with the same results as M3's runner | M2, M4 | M9 | not started |
| M8 | Real-GPU campaign | one PC per tier (the owner's machine is not a tier reference); on the hero paths HM-4, PF-12 per ADR 0023 §6.1 at golden hour, PF-11 on W-VISTA, ST-4 and DE-2's fade rule per tier | unchanged: (1) CAL-1 hardware half; (2) B1, B2-INS, B-ROOF, B-L6, B-BODY-1, B-BIND, B6, B-L15+; (3) PF-1..5 and ME-1/2 per tier; (4) tier-preset ADR | M3, M5 | M9 | blocked: needs one PC per tier (owner) |
| M9 | Flagship demo: cozy building-and-destruction sandbox | §21: the demo world (vx-gen with vx-build castles, ruins and a city, certified offline), the look (ADR 0023), audio, characters, navigation; the full feature list (§23.2) | §21 gates 1–6 (every SB criterion; SB-18; SB-19 with ADR 0023's final AD-8 and AD-7 (iii); SB-20; SYN §6's M9 gates; every M4b+ item's §23.2 checks, the hero suite, HM-7, HM-6 and AD-14) | M4b, M5, M6, M7, M8; the RV-1 tasks closed | — | not started |

```text
M0 → M1 → M2 → M4 → M4b → M9
          M1 → M3 → M3b → M4b
               M3 → M5 → M8 → M9
          M1 → M6 (parallel) → M9;  M2, M4 → M7 → M9
M3b agent gates + M4 gate 9 → M5 exit (gates 6, 7, 10)
M3b + M4 gates → M4b+ track → M9 gate 6;  M4b + M5 → RV-1 (review point) → tasks before M9
```

**Critical path:** M0 → M1 → M2 → M4 → M4b → M9, with M3 → M3b → M4b and M3 → M5 → M8 → M9
alongside; M6 (parallel from M1) and M7 (after M2 and M4) join at M9. O3 (B-STR-2, early in M2)
stays the item most likely to move the schedule (SYN §6). M3b is off the critical path, but its
work is agent time taken from M2 and M4. M4b lengthens the critical path by sandbox work that SYN's
M9 held implicitly. M5's exit also waits for M3b's agent gates (gates (6) and (10) use vx-build
v0's output and HP-1's builder pass) and for M4's gate 9 (AD-10's M5 part reads the attribute
planes); these are joins into the M5 → M8 → M9 line, and this ADR makes no claim about their
relative durations. The M4b+ track and RV-1 are off the critical path: no milestone before M9
waits for them, and M9's gate 6 collects their results; the engine-side first cuts of 1f, 3b, 3c
and 15a are M5 scope, not track items (§18). No new milestone is needed: the added work either
fits an existing milestone's gates (M1, M2, M3, M3b, M4, M5, M6, M7) or must not block the
critical path.

**Coordination with ADR 0023** (R2-0). ADR 0023 and this ADR touch the same code and documents.
Until both are accepted:

1. **One code base for the building rules.** The masonry, roof and timber rules that realise the
   player's strokes and the world's castles are vx-build's (L1, §4); vx-gen calls them through the
   edge vx-gen → vx-build. The edge starts at the first milestone at which vx-gen realises
   structures: M9. ADR 0023 runs B-REP-MASONRY on vx-build v0's output at M3b and generates
   castles at M9, so M2's scope is unchanged; M2 uses W-VISTA's fixture castle for its counts and
   AD-14's first run.
2. **`Masonry`.** The schema value is reserved before the M1 freeze (freeze item F3). The masonry
   ADR specifies its semantics and the bond rule before M4's fracture work, with ADR 0023 §11 item
   1 (a)–(c) as its look requirements; vx-struct implements them at M4; SB-13 tests them on built
   structures at M4b.
3. **Look reviews.** No look subset moves before M5 (§19 stub 6, settling ADR 0023's C24). ADR
   0023's M3b review (AD-8 at M3b) is held inside SB-16 and covers form and building rules only,
   as ADR 0023 §17 and §19 say. The first full AD-8 review is at M5's exit, then RV-1; the final
   AD-8 and AD-7 (iii) are inside SB-19 (M9). None is an exit gate before M9; a "revise" verdict
   creates work items.
4. **Tilt-shift** is used in the overhead builder view only (owner item 5; §3, §13), as ADR 0023 §5
   says. The third-person and first-person views may use a subtle untilted depth of field (the
   owner's ruling of 2026-12-16T07:52:48Z; ADR 0023 §5).
5. **Human-scale constants** (doors, stairs, streets, wall walks, railings) come from this ADR's
   character record and style data (§7, §13), with ADR 0023 §13's door-height grammar; the stair
   riser is the character record's (§7 rule 12).
6. **Numbering and shared rows.** ADR 0023's amendments are applied first. This ADR's take the next
   free numbers (ACCEPTANCE §4.12 to §4.14, the next free ACCEPTANCE §7 item, the ARCHITECTURE §11
   items after ADR 0023's) and merge into the rows both ADRs edit; revision 3's integration commit
   (`f734640`) did so.
7. **ADR 0023's requirements on vx-build** (LOD-direct realisation beyond the LOD 0 window, the
   per-stone tint rule, at most 4 materials per brick, MaterialId bands, decks at least 2 voxels
   thick, static snow on built matter) go into vx-build's contract before M3b ends; ADR 0023 §11
   item 1 (a)–(c) are inputs to the masonry ADR, and masonry-wall collapse joins PH-4 and
   B-BUILD-7.

**M1 freeze items** (one list for ADR 0021 and ADR 0025; extension tables are preferred so that M1
is not delayed). This ADR does not edit ADR 0021 and does not write ADR 0025; `docs/adr/README.md`,
section "Amendment requests to ADRs in preparation", carries each request (AR-01 to AR-12) with its
deadline. Freeze items are always written "freeze item Fn".

| Item | Field | Frozen at M1, or extension | Owning ADR |
|---|---|---|---|
| F1 | `phys_class: u16` per `MaterialId` (CPU table) | frozen | ADR 0025 |
| F2 | `EventKind` id for `BuildFx` records (§8.1); payload versioned | id frozen: 0x0100 in the event part 0x41 (ADR 0021 revision 7); payload by M3b | ADR 0021 |
| F3 | `Masonry` fracture pattern value | frozen (reserved) | ADR 0025 |
| F4 | epoch part for environment state (`SunState`, `WeatherState`), later-wins | id frozen: part tag 0x45 (ADR 0021 revision 7); layout by M4b or before the M5 exit, whichever comes first (after the M1 freeze through a superseding ADR, ADR 0021 §3 rule 2) | ADR 0021 |
| F5 | epoch part for attribute-plane deltas (soot, age, wetness, wear, reserved growth); plane block layout | id frozen: part tag 0x50 (ADR 0021 revision 7); layout by M4 (after the M1 freeze through a superseding ADR, ADR 0021 §3 rule 2) | ADR 0021, ADR 0025 |
| F6 | versioned extension-table mechanism for material data (id, version, a hash folded into `build_rules_hash` or the material hash) | frozen | ADR 0025 |
| F7 | simulation extension fields: porosity, wetting and drying rates, `ivy_host`, fuel moisture response, char conversion table | extension by the M4b+ track | ADR 0025, ADR 0015 |
| F8 | presentation and audio extension fields: `debris_class`, sway, wetness and soot response, flowering, acoustic roughness and friction | extensions on the M4b+ track, at M5 and at M6 | ADR 0025, ADR 0016 |

**Crate and pass assignments** (settles ARCHITECTURE §11 item 14). SYN §4.3's owner tracks are F,
C and 1–5; this ADR adds **track 6, flagship demo**, for the crates the demo needs first:

| Crate or pass | Track | Milestone |
|---|---|---|
| vx-platform, vx-entity, vx-build, game-sandbox | 6 | M3b |
| vx-sim | 2 and 6 | M3b (stage 0), M4 (full pipeline), M4b (character, verify-then-place), M5 (`vx-sim::weather`'s `SunState` and cloud coverage), M4b+ (rain, slow processes) |
| vxe | 3 and 6 | M3 (`--headless`), M3b (interactive loop as a library), M5 (the photo session) |
| vx-test | 5 | M3 (FLIP port, goldens, `HeroPath` and the HM-2 runner), M3b (session replay verification), M7 (scenario runner, VXP, the hero suite) |
| vx-character; vx-anim | 6 | M4b (vx-anim's rigid parts; IK on the M4b+ track; bone fragments by M9) |
| vx-fx (planned, §4) | 6 | M4b+ (after the planned ADR: Cosmetic effects and ambient life) |
| vx-space | 4 | M6 (audio air graph); navigation use in M9 |
| vx-nav | 6 | M9 (GM-1) |
| P0–P4 | 3 | M3 |
| P7 UI and a minimal display transform | 3 | M3b |
| P6 particles, water surface, smoke | 3 | M4b (water surface per ADR 0013's O12) |
| P5 TAAU; P7 post (AgX, look transform, depth of field, bloom) | 3 | M5 |

### 23. The owner's feature list: verbatim text and traceability

### 23.1 Verbatim owner list (2026-12-16T02:28:08Z)

The owner's message of 2026-12-16T02:28:08Z, verbatim (items wrapped for width; the two blank
lines before the closing sentence shown as one):

> include all of these in the flagship demo (ADR 0024) and art direction (ADR 0023), phased into
> the milestone plan:
>
> 1. Lighting and atmosphere: golden-hour sun with soft bounce light; light shafts with dust
>    motes; cloud shadows; a time-of-day control.
> 2. Vistas: aerial perspective and haze; castle silhouettes on cliffs; long view distance with no
>    visible LOD pop-in.
> 3. Materials: per-voxel colour variation; soft worn edges; moss and wetness; soot after fire;
>    rubble that greens over time.
> 4. Living world: wind in grass and trees; smoke, water, birds, pollen.
> 5. Art direction as data: per-region palettes and grading; tilt-shift only in the overhead
>    builder view.
> 6. Placement animations: walls rise brick by brick along the stroke; roofs cascade; trees grow
>    with elastic overshoot; fences pop up post by post.
> 7. Removal: voxel disintegration into material-specific debris (dust, leaves, splinters); undo
>    plays it in reverse.
> 8. Input: instant ghost preview; soft snapping and smart corners; gestures instead of menus;
>    unlimited undo; no failure states.
> 9. Procedural detail: doors where paths meet walls; stairs on slopes; ivy; lanterns; paths that
>    wear in where the character walks.
> 10. Restrained "juice": subtle camera nudges, small particle puffs and synced sound.
> 11. Signature camera swoop from the builder view into third person.
> 12. Grounded character: foot planting on rubble and slopes, leaning, hands brushing walls.
> 13. Destruction toys: hammer, catapult, explosive barrels; collapse driven by structural
>     integrity.
> 14. Slow-motion replay of any collapse from any angle, using deterministic replay.
> 15. Photo mode with the optional path tracer.
> 16. Weather as a toy: rain that wets surfaces, fire that spreads.
> 17. Steady frame pacing during big collapses.
> 18. Physically synthesised sound: stone grinding, timber creaking, rubble settling.
> 19. Near-instant start, with no loading screen.
> 20. Hero moments: 5–10 scripted camera paths with automated screenshots and objective checks
>     (frame times, pop-in, flicker, clipping), plus the owner's review on the RTX 4080 as the
>     final judge.
>
> The builder should feel like tiny glade. If you need to, watch and parse the video on steam
> page or youtube. https://www.youtube.com/watch?v=YH6xfesGurc. Get ideas for sfx from the video

### 23.2 Traceability table

Every item of the list, and the builder-feel sentence after it (row 0a, item 0), is split into
sub-features. Each row names its one home section (in this ADR, its Appendix A or ADR 0023), the
other ADR's section that cross-references it, its first cut and full milestone, and its automated
checks; "M4b+" is the non-gating track (§18). Checks are separated by "; ". A check written
"TODO(threshold)" names the pre-registered experiment that sets its threshold. "Own" marks
behaviours absent from the studied videos, which are our own design (§2.1). Sub-features homed in
ADR 0023 are cross-referenced here by section only; their decisions are ADR 0023's.

This table is the source of `tools/progress/features.json`: the committed generator
`tools/progress/features.py` parses it (Home into `adr` and `section`; Also in and Own are not
exported), writes one record per row with the fields id, item, title, adr, section,
first_milestone, full_milestone, checks and state ("not_started"), and with `--check` exits 1 if
the table and the JSON differ.

| Id | Item | Sub-feature | Home | Also in | First cut | Full | Checks | Own |
|---|---|---|---|---|---|---|---|---|
| 0a | 0 | Builder feel principles BF-1 to BF-9 | ADR 0024 §2.1 | ADR 0023 §2.1 | M3b | M9 (SB-19) | PL-1; PL-6 (iii); PL-3; SB-16 |  |
| 1a | 1 | Golden-hour sun | ADR 0023 §6 | ADR 0024 §16 | M3 (direct sun at a set angle) | M8 | AD-2; PF-12; AD-1 |  |
| 1b | 1 | Soft bounce light | ADR 0023 §6 | — | M5 | M8 | GX-12 (iii); GX-5; PF-12 |  |
| 1c | 1 | Light shafts | ADR 0023 §6 | — | M5 | M8 | AD-13 (iii); GX-15; PF-12 |  |
| 1d | 1 | Dust motes | ADR 0023 §10 | ADR 0024 §4 | M5 | M9 | AD-13 (ii); AD-11; GX-15 |  |
| 1e | 1 | Cloud shadows | ADR 0023 §6 | ADR 0024 §24 | M5 | M8 | GX-14; PF-12 |  |
| 1f | 1 | Time-of-day control | ADR 0023 §6 | ADR 0024 §13.1 | M5 (engine); M4b+ (sandbox gesture and UI) | M5 (engine); M9 (sandbox gesture and UI) | GX-12 (i); GX-12 (ii); HM-1 |  |
| 2a | 2 | Aerial perspective | ADR 0023 §12 | — | M5 | M8 | AD-9; PF-12 |  |
| 2b | 2 | Haze and valley fog | ADR 0023 §6 | — | M5 | M8 | AD-9; GX-15; PF-12 |  |
| 2c | 2 | Castle silhouettes on cliffs | ADR 0023 §12 | ADR 0024 §21 | M2 (W-VISTA fixture castle; AD-14 first run) | M9 (vx-gen drives vx-build castles) | AD-14; AD-4; AD-7 (iii) |  |
| 2d | 2 | Long view distance | ADR 0023 §12 | ADR 0024 §24 | M2 (rings; per-tier distance, Q1 default a) | M8 (PF-11 on W-VISTA) | AD-9 (ii) TODO(threshold): B-RES, B-FAR (M2); ME-1; PF-11; ST-1 |  |
| 2e | 2 | No visible LOD pop-in | ADR 0023 §12 | ADR 0024 §17.1 | M3 (transition event log) | M9 | GX-13 TODO(threshold): B-LOD-POP, M5; HM-3 |  |
| 3a | 3 | Per-voxel colour variation | ADR 0023 §7 | — | M1 (schema: phys_class, freeze item F1) | M5 | AD-13 (vi); AD-5; AD-4 |  |
| 3b | 3 | Soft worn edges | ADR 0023 §8 | — | M5 (engine); M4b+ (sandbox) | M5 (engine); M9 (sandbox) | AD-13 (vii); GX-13 TODO(threshold): B-LOD-POP; PF-12; AD-8 |  |
| 3c | 3 | Moss | ADR 0023 §7.1 | — | M5 (engine); M4b+ (sandbox) | M5 (engine); M9 (sandbox) | AD-10 |  |
| 3d | 3 | Wetness | ADR 0023 §7.1 | ADR 0024 §10.2 | M4b+ (S plane in the window, D beyond) | M9 (gloss at M5) | AD-10; ME-6; PL-22 | yes |
| 3e | 3 | Soot after fire | ADR 0023 §7.1 | ADR 0024 §10.2 | M4 (soot plane written; char conversion) | M9 (reviewed at RV-1) | AD-10; ME-6 | yes |
| 3f | 3 | Rubble that greens over time | ADR 0023 §7.1 | — | M4 (age plane written and persisted) | M5 (reviewed at RV-1) | AD-10; ME-6 | yes |
| 4a | 4 | Wind in grass | ADR 0023 §9 | — | M5 | M9 | AD-11; AD-13 (i); GX-13 |  |
| 4b | 4 | Wind in trees | ADR 0023 §9 | — | M5 | M9 | AD-11; AD-13 (i) |  |
| 4c | 4 | Smoke | ADR 0023 §10 | ADR 0024 §7 | M4 (fire smoke in froxels) | M9 | AD-13 (viii); GX-15; AD-11; PF-12 |  |
| 4d | 4 | Water | ADR 0023 §10 | ADR 0024 §24 | M4 (O12 decided) | M9 (if O12 allows; Q2 b) | AD-10; GX-2; TODO(threshold): water criteria by B-MM-1 and the planned water render ADR |  |
| 4e | 4 | Birds | ADR 0023 §10 | ADR 0024 §15 | M5 | M9 | AD-13 (iv); AD-11 |  |
| 4f | 4 | Pollen | ADR 0023 §10 | — | M5 | M9 | AD-13 (v); AD-11 |  |
| 5a | 5 | Per-region palettes | ADR 0023 §14 | — | M2 (region tint sets) | M9 | AD-3; AD-6; AD-7 (ii) |  |
| 5b | 5 | Per-region grading | ADR 0023 §6 | — | M5 | M9 | AD-3; AD-1; PF-12 |  |
| 5c | 5 | Tilt-shift only in the overhead builder view | ADR 0023 §5 | ADR 0024 §13.5 | M5 | M8 | AD-12; AD-1 (iii), (iv); PF-12 |  |
| 6a | 6 | Walls rise brick by brick along the stroke | ADR 0024 §8 | ADR 0023 §2.1 | M3b (slice order) | M9 (settle motion on the M4b+ track) | PL-1; DE-3; SB-12; PL-2 | yes |
| 6b | 6 | Roofs cascade | ADR 0024 §8 | ADR 0023 §2.1 | M3b (slice order) | M9 | PL-1; SB-12; PL-2 |  |
| 6c | 6 | Trees grow with elastic overshoot | ADR 0024 §7 | ADR 0023 §9 | M4b+ | M9 | PL-3; PL-2 |  |
| 6d | 6 | Fences pop up post by post | ADR 0024 §7 | — | M3b (wall style, non-gating) | M9 (pop motion on the M4b+ track) | PL-1; PL-3; SB-12 | yes |
| 7a | 7 | Voxel disintegration into material-specific debris | ADR 0024 §8.1 | ADR 0023 §11 | M4b+ | M9 | PL-4; HM-2 | yes |
| 7b | 7 | Undo plays the removal in reverse | ADR 0024 §8.1 | — | M3b (reverse slice order) | M9 (debris M4b+, G-REV M6) | PL-5 (i); G-REV; SB-9 | yes |
| 8a | 8 | Instant ghost preview | ADR 0024 §6 | — | M3b | M9 | PL-6; PF-3; SB-8 |  |
| 8b | 8 | Soft snapping | ADR 0024 §13.1 | — | M3b | M9 | PL-7 |  |
| 8c | 8 | Smart corners | ADR 0024 §7 | — | M3b | M9 | PL-7; SB-4 |  |
| 8d | 8 | Gestures instead of menus | ADR 0024 §13.1 | ADR 0023 §18 | M3b (keys and a one-level tool strip, a STUB) | M9 | PL-8; AD-7 (iii) |  |
| 8e | 8 | Unlimited undo | ADR 0024 §12 | — | M3b (SB-9; entry size; depth 1e3) | M9 (1e5 runs on the M4b+ track) | PL-9; SB-9 | yes |
| 8f | 8 | No failure states | ADR 0024 §9 | — | M3b (G1, G2) | M9 | PL-10; SB-11; SB-12 |  |
| 9a | 9 | Doors where paths meet walls | ADR 0024 §7 | ADR 0023 §13 | M3b | M4b (SB-14) | PL-11; SB-4; SB-14 |  |
| 9b | 9 | Stairs on slopes | ADR 0024 §7 | ADR 0023 §13 | M3b (rule tests, SB-4; B-WALK-1 static part) | M9 (controller traversal SB-14 at M4b; PL-12 at M9 gate 6) | PL-12; SB-14 | yes |
| 9c | 9 | Ivy | ADR 0024 §7 | ADR 0023 §9 | M4b+ (static ivy) | M9 (growth) | PL-13 | yes |
| 9d | 9 | Lanterns | ADR 0024 §7 | ADR 0023 §6 | M4b+ (geometry) | M9 (lit at M5) | PL-14; GX-4; GX-8 |  |
| 9e | 9 | Paths that wear in where the character walks | ADR 0024 §7 | ADR 0023 §7.1 | M4b+ | M9 (regrowth) | PL-15 TODO(threshold): B-WEAR-1 sets dE and k; ME-6 | yes |
| 10a | 10 | Subtle camera nudges | ADR 0024 §13.3 | ADR 0023 §14 | M4b+ | M9 | PL-16 (i) | yes |
| 10b | 10 | Small particle puffs | ADR 0024 §13.3 | ADR 0023 §11 | M4b+ | M9 | PL-16 (ii); AD-11 | yes |
| 10c | 10 | Synced sound | ADR 0024 §15 | — | M3b (silent event, non-gating) | M9 | G-AVSYNC; G-CONSTRUCT; HM-5 |  |
| 11 | 11 | Signature camera swoop from the builder view into third person | ADR 0024 §13.2 | ADR 0023 §5 | M3b (to the free camera, non-gating) | M9 (DoF presets at M5, AD-12) | PL-17 | yes |
| 12a | 12 | Foot planting on rubble and slopes | ADR 0024 §13.4 | — | M4b+ | M9 | PL-18 (i) | yes |
| 12b | 12 | Leaning | ADR 0024 §13.4 | — | M4b+ | M9 | PL-18 (ii) | yes |
| 12c | 12 | Hands brushing walls | ADR 0024 §13.4 | — | M9 | M9 | PL-18 (iii) | yes |
| 13a | 13 | Hammer | ADR 0024 §10.1 | — | M4b | M9 | PL-19; DE-1; HM-7 | yes |
| 13b | 13 | Catapult | ADR 0024 §10.1 | — | M4b+ (after the toys ADR; Q3 a) | M9 | PL-19; DE-1 | yes |
| 13c | 13 | Explosive barrels | ADR 0024 §10.1 | — | M4b+ (after the toys ADR; Q3 a) | M9 | PL-19; DE-1 | yes |
| 13d | 13 | Collapse driven by structural integrity | ADR 0024 §10.1 | ADR 0023 §11 | M4 | M9 | PL-20 TODO(threshold): B-TOY-1 sets X; DE-1; PH-1 | yes |
| 14a | 14 | Slow motion of any collapse | ADR 0024 §14.1 | — | M4b+ | M9 (with audio) | PL-21 TODO(threshold): B-REPLAY-1 sets memory; AU-7 | yes |
| 14b | 14 | From any angle | ADR 0024 §14.1 | — | M4b+ | M9 | PL-21 | yes |
| 14c | 14 | Using deterministic replay | ADR 0024 §14.1 | — | M4b+ | M9 (seek via M7 VXP) | PL-21 | yes |
| 15a | 15 | Photo mode | ADR 0024 §13.5 | ADR 0023 §5 | M5 (engine); M4b+ (sandbox gesture and UI) | M8 (GX-7); M9 (sandbox gesture and UI) | GX-16; AD-12 |  |
| 15b | 15 | Optional path tracer in photo mode | ADR 0023 §6 | ADR 0024 §13.5 | M5 (lavapipe correctness) | M8 (GX-7) | GX-16; GX-7 |  |
| 16a | 16 | Rain that wets surfaces | ADR 0024 §10.2 | ADR 0023 §7.1 | M4b+ | M9 (gloss at M5) | PL-22; AD-10; GX-2 | yes |
| 16b | 16 | Fire that spreads | ADR 0024 §10.2 | ADR 0023 §7.1 | M4 (fire field, B-FIRE-1) | M9 (soot and smoke) | PL-23; DE-1; HM-7 | yes |
| 17a | 17 | Tick pacing under collapse | ADR 0024 §16 | — | M4 | M8 | PF-9; DE-7; PH-4 |  |
| 17b | 17 | Upload and epoch pacing | ADR 0024 §16 | — | M2 (DE-2, DE-3 under DS1-DS6) | M8 | DE-2; DE-3 |  |
| 17c | 17 | Presentation pacing and degradation order | ADR 0023 §6.1 | ADR 0024 §16 | M4b+ | M8 | PF-12; AD-11; PH-4 |  |
| 17d | 17 | Measuring collapse pacing (owner machine and M8) | ADR 0024 §17 | — | M4b (HM-7 recorded on HP-4) | M9 | HM-7; HM-4; HM-1 |  |
| 18a | 18 | Stone grinding | ADR 0024 Appendix A | — | M6 (with M4 contact events) | M9 | G-SPEED; G-SCRAPE; G-PERIOD; HM-5 | yes |
| 18b | 18 | Timber creaking | ADR 0024 Appendix A | — | M6 (with M4 damage rates) | M9 | G-CREAK; S2′ TODO(threshold): the ADR 0016 M6 revision's creak recordings on B-AUD-OBJ scenes; HM-5 | yes |
| 18c | 18 | Rubble settling | ADR 0024 Appendix A | — | M6 (A3 with M4) | M9 | G-ENS; G-BOUNCE; P1; G-REPEAT; HM-5 | yes |
| 19a | 19 | Near-instant start (cold boot) | ADR 0024 §14.2 | — | M4b+ | M9 (ST-4 at M8) | ST-4; ST-7 (i) |  |
| 19b | 19 | No loading screen | ADR 0024 §14.2 | — | M4b+ | M9 | ST-7; ST-3; DE-2 |  |
| 20a | 20 | 5-10 scripted camera paths (HeroPath records) | ADR 0024 §17.1 | ADR 0023 §17 | M3 (gate 6: traversal-lite on W-TG-L) | M9 (HP-1..HP-10) | HM-1 |  |
| 20b | 20 | Automated screenshots | ADR 0024 §17.1 | — | M3 | M9 | HM-2 |  |
| 20c | 20 | Objective checks (frame times, pop-in, flicker, clipping) | ADR 0024 §17.1 | ADR 0023 §12 | M3 (HM-2 runner) | M9 | HM-3 TODO(threshold): B-LOD-POP sets tau_pop, M5 sets tau_f; HM-2; HM-4; HM-7 |  |
| 20d | 20 | The owner's review on the RTX 4080 as the final judge | ADR 0024 §17 | ADR 0023 §17 | M3b (SB-16) | M9 (SB-19) | HM-6; HM-1; SB-19 |  |

### 24. Decisions for planned ADRs, with deadlines

Planned ADRs are named, not numbered; each gets the next free number when it is written. "By M*x*
entry" means before work that depends on it starts. Every decision below stays Proposed until its
ADR is accepted; STATUS.md lists the open ones.

**New ADRs:**

| Planned ADR | What it decides | Deadline | Blocks if late |
|---|---|---|---|
| Weather, time of day and wetness | `SunState` and `WeatherState` as journaled simulation state in `vx-sim::weather`; the one wetness model (simulation plane inside the window, deterministic function beyond, GPU rain map display only; ADR 0023 §7.1); refresh rates; gameplay light level; clouds (first cut: ignored); puddles before O12 are shading only | M4b entry or the start of M5's `SunState` work, whichever comes first; cloud coverage before the M5 exit | 1f, 3d, 16a, AD-10's wetness fixture, PL-22, GX-12 |
| Cosmetic effects and ambient life | the `vx-fx` crate (§4) as owner of settles, debris, puffs, motes, pollen, birds, falling leaves, smoke emitters and nudge curves; its share of the GPU cosmetic work inside ADR 0023 §6.1's allocation; the presentation-time seed rule (§8.1); the meters and caps of 17c | start of the M4b+ track | 7a, 10b, 4c's chimney smoke |
| Start-up and cold boot (with an ADR 0011 revision) | hidden window until the first world frame; pipeline cache; coarse or start-region bake; checkpoint cadence against the replay tail and ST-4; DE-2 during fades (§16) | before M4b+ item 19 | 19a, 19b, ST-7 |
| Vista and residency | ring count per tier for ADR 0023 §12's vista distances; far-page costing; hysteretic pool coarsening; the owner's answer to Q1 | M2 exit (B-RES) | 2d, Q1 |
| Character | radius, step height, eye height, walkable slope, stride, clearance margins, the riser cap from a cited source, foliage passability, IK contact tolerances, the hand-brush contact event (or none) | M4b entry; stage-0 values before M3b gate 4 | 9b, 12a–12c, the riser cap |
| Destruction toys and blast loading | a sourced blast impulse law with `Carve`, loads, ignition, energy and product booking; the catapult as element or tool and its projectile mass source | before 13b and 13c (M4b if the owner answers Q3 with option (b)) | 13b, 13c |
| Living-world processes | one slow-process scheduler for ivy growth, path wear and regrowth (simulation, booked mass, budgets, a biomass source bucket); the wear representation. Rubble greening is not in it (ADR 0023 §7.1) | before 9c's growth and 9e | 9c, 9e |
| Player replay | on-disk bookmarks for every collapse; the ring cache (§14.1); memory (B-REPLAY-1); restore-after against fork; copy-on-write checkpoint sharing; the owner's answer to Q4 | before M4b+ item 14 | 14a–14c, Q4 |
| Water render | the water surface's look and cost after ADR 0013's O12 | after O12 (M4); before M9 if water is in scope | 4d, Q2 |
| World plan | the M9 world: regions and presets, landmark castles and their siting (AD-14), hero path placement, the city at human scale | M9 entry; the castle and vista part by M5 | 2c, the hero paths |
| Masonry | the `Masonry` pattern's semantics and the mixed-face bond rule (§10), written into ADRs 0012 and 0015, with ADR 0023 §11 item 1 (a)–(c) as inputs; B-BUILD-7's X | before M4's fracture work | 13d, SB-13 |
| M4b (G3 interface, verification queue Q_v, load case) | the vx-struct interface that checks a hypothetical addition (G3), Q_v, γ_cert and the live load, the change counters, R_max, W_wait, the cure time of footings, the data of the construction-anchor fallback (§7–§9, §11); the amendment of ADR 0012 §2 (§9); the top band's bake and granular write-back exceptions (§11) | before M4b work | 8f, 6a under G3 |
| Place specification (ADR 0020 revision or a short ADR) | the byte format, validation limits and work estimate of `Place` with its three modes (§8) | before M1 gate 5 | 6a, PL-24 |
| Tier preset | the per-tier presets, OP-1's relation to them | M8 | 2d, PF-12 |
| UI and font | the game's UI style and font, with its licence (§2) | before M9 | 8d |
| M5 render and lighting | clouds in the path tracer; photo-mode buffers in the render-target pool (§13.5); GX-13's threshold; the sun-motion refresh share inside PF-12. Depth of field stays inside PF-12 and is never charged to the frame reserve | M5 | 1b, 15b, GX-13 |
| Vegetation (ADR 0023's O14) | sway method and the fade ring k_sway; A_max is ADR 0023 §9's | M5 (B-VEG) | 4a, 4b, 6c |

**Amendments to accepted or drafted ADRs:**

| ADR | What it adds | Deadline | Blocks if late |
|---|---|---|---|
| ADR 0012 and ADR 0015 | r03 N4 contact impulses as transient L2 loads for the hammer, the catapult and falling debris; L2 damage rates published before commit (for G-CREAK) | M4 | 13a–13d, 18b |
| ADR 0012 §2 | the verification queue on its own quota Q_v, below damage events (§9) | with the M4b ADR | 8f |
| ADR 0015 | wetness raises ignition thresholds and cools; burning weakens timber | M4 for the field model; before the fire toy (16b) | 16b |
| ADR 0016 (its M6 revision) | the `construction` event (seat time, aggregation of at most 6 individually rendered events per second per element); slow-motion audio; voice priority by distance to the listener; per-camera mix data; the interface sound policy after Q5; the listener rule; the AU-3 additions (Appendix A) | M6 phase A1, before SB-16 where the track allows | 10c, 18a–18c |
| ADR 0018 | the hybrid-CPU thread policy on Windows (tick workers prefer performance cores, EcoQoS off); a priority class for the background queue if the ghost misses its bound (§6) | before the first HM-7 run (M4b) | 17d, 8a |
| ADR 0021 and ADR 0025 (number reserved) | the freeze items F1–F8 (§22), the reset and line path for player replay, the presentation clock of §8.1, the plane layout and age sweep, MaterialId bands and tint variants: amendment requests with deadlines, listed in `docs/adr/README.md` (AR-01 to AR-12) | mostly before the M1 freeze | §22 |

**Decided in this ADR** (recorded where shown): photo-mode semantics (§13.5); the `HeroPath`
record and HM-2 runner in M3 (§17.1); destruction first inside a tick (§8, XC-5); matter first and
paced slices (§8, §8.1); unlimited undo (§12); reverse playback (XC-3); the stair rule with its
excavation exception (§7 rule 12); vx-build's ownership of every procedural rule (§7); the swoop's
target (§13.2); input devices and gestures (§13.1); fences as a wall style (§7 rule 9); camera and
swoop data as style data (ADR 0023 §14); the identifiers of ACCEPTANCE §4.13 and §4.14.

## Consequences

**Positive**

- The owner's scope has a home with gates a reviewer can re-run, and the first playable build
  comes right after M3, without waiting for M2 or M4.
- No existing milestone reference changes meaning.
- The five crates without a milestone, and passes P5–P7, now have one.
- One building generator serves the player and the world's castles, ruins and city.
- The construction-order hazard in ADR 0010 is handled before vx-world implements slicing.
- "No failure states" has a definition that can be tested under physics (§9, SB-11, SB-12).
- Every item and sub-feature of the owner's feature list has one home, a first cut, a full
  milestone and an automated check (§23.2), and `tools/progress/features.json` records each
  one.
- The builder's feel is specified as measured principles and our own defaults that the owner
  tunes by playing (§2.1), without copying the reference.

**Negative**

- More engine surface: two crates (a third, vx-fx, planned), a `Command` variant, an `EditOp`
  variant with three modes, a schema value and eight freeze items (§22).
- M3b takes agent time from M2 and M4; M4b lengthens the critical path.
- New risks:
  - a castle exceeds DE-3's 64 k envelope, so placement goes element by element (§6);
  - generation cost is not measured (B-BUILD-2);
  - verification latency: about 452 ticks (7.5 s) for a castle glued into one structure if L2
    scales linearly, before c-skep H3's 2.0–2.9× (§9);
  - there is no PF-4 headroom at the measured streaming demand, so building takes worker time from
    streaming until O3 closes the gap (§16);
  - a collapse along joints can exceed the body cap, about 3.8× (§10);
  - LOD-0 overview views alias in M3b (§16);
  - the owner gates depend on the owner's availability;
  - the M4b+ track holds about 25 items whose checks gate only at M9 (gate 6), so M9 carries
    their risk; the engine-side first cuts of 1f, 3b, 3c and 15a are M5 scope (§18, §22);
  - the new tick work of the feature list fits LOW only if O3 closes (§16);
  - our wave of slices builds more slowly than the reference's buildings complete (§2.1); the
    owner tunes `v_front` at SB-16 and SB-17;
  - several thresholds are TODO(threshold) until their experiments run (§23.2).
- Masonry costs memory: every full brick becomes mixed (§16).
- "Feel", "cozy" and the look cannot be verified in this container; they are owner verdicts.
  Sound cannot be heard by agents; it is judged by objective checks and the owner's listening.

**Follow-ups**

1. Done at integration (commit `f734640`): DR is `docs/research/11-sandbox-building-design.md`,
   PM is `docs/research/12-milestone-plan-map.md`, their scripts are under
   `docs/research/prototypes/proto-sandbox/`, and third-party downloads are cited by URL (R2-8).
2. Specify `EditOp::Place` (the `IfEquals` comparison over material and loose flag; the
   `ReplaceLoose` mode; slices never split): ADR 0020's revision before M1 gate 5, or a follow-up
   ADR (§8).
3. Add the `Masonry` value and `phys_class` to the vx-material schema before the M1 freeze
   (freeze items F1, F3; §10, §22).
4. Before M4's fracture work, the masonry ADR; before M4b work starts, the M4b ADR (§24, rows
   Masonry and M4b).
5. Before M3b gate 4, the stage-0 character values and clearance margins (§13, B-WALK-1). Before
   M4b, a character ADR: the controller, its depenetration step, interaction with bodies, and the
   values that replace the stage-0 ones.
6. In M6, ADR 0016's revision decides the construction event (§15).
7. Before M9 work, the planned ADR: World plan: extent, castles, ruins, city layout rules,
   streaming budgets, ADR 0023 §12's inputs, how planned elements enter the design tables, and the
   offline certification of planned structures (§3, SB-20); its castle and vista part by M5.
8. ADR 0023: the look and the unit sizes of masonry; the coordination points of §22. Before M9,
   the owner names the game and a later ADR decides its UI and font (ADR 0023 Open items;
   planned ADR: UI and font).
9. Done at integration (revision 3, 2026-12-16, commit `f734640`): the amendments were applied after
   ADR 0023's, except the AGENTS.md "Game development" line (amendments §5.1), which the merge
   `99acceb` returned to the owner's wording (integration review R-01). After the independent
   verification the header changes to "Accepted at revision N", with the Date line, the "Proposed
   (lead decision)" cells of Options E and a Revision history entry; the Proposed qualifiers in the
   status lines of ADRs 0010, 0012 and 0019, in their README index rows and in ACCEPTANCE DE-3 are
   removed as their experiments pass.
10. DEPENDENCIES.md: winit becomes Accepted in the commit that adds vx-platform (ADR 0019 L23),
    which may come before any milestone needed it.
11. AGENTS.md §4: add vx-build, vx-character, game-sandbox and `tools/owner/` when they exist.
12. Closed in revision 3: the owner's feature list is mapped (§23.2); the longer video was not
    fetched (Open items).
13. Write the planned ADRs of §24 by their deadlines. The amendment requests to ADR 0021 and ADR
    0025 are filed (`docs/adr/README.md`, AR-01 to AR-12; ADR 0023 filed AR-13 to AR-16). Done
    for AR-01 to AR-05: ADR 0021 revision 7 answered them (`BuildFx` is 0x0100 in the event part
    0x41; the environment part's tag is 0x45 and the attribute-plane part's 0x50; §22's freeze
    table), and revision 4 of this ADR moves AR-02's layout deadline to M4b or the M5 exit,
    whichever comes first (README carries the change). Open: ADR 0025's answers before the M1
    freeze.

## Verification

**Of this ADR.** An independent verifier checks each claim against its source (AGENTS.md rule 8)
before §2–§24 become Accepted. Checks run for revision 2 [MEAS ADR 0024], on this container
(AGENTS.md §3) on 2026-12-16 at commit `2f48f7d8ec0b`:

- Label collisions (`git grep -I -P -c '<pattern>' -- . ':!*.wav'` summed over files): 0 for
  every id and name revision 2 introduced (M3b, M4b, SB-n, BSn, W-SB, G-M8, the B- experiment
  ids, the crate names, `tools/owner`, W_wait, Q_v, Q_b, `SetFocus`, γ_cert, `proto-sandbox`);
  `Rewind` gave 3, none a command. `grep -P '\bM3\b'` does not match `M3b`.
- Milestone references: PM's classifier `count_m.py` counts 248 M4–M9 milestone tokens in 23
  files; removing ADR 0010's Apple-chip "M4" by hand, as PM §1.9 did, leaves 247 in 22 files, 114
  of them in ADRs 0001–0019 and 0022 (89) and SYN (25), the split PM §1.9 found (its total was 245
  at its earlier commit).
- Environment: no Khronos validation layer is installed (`apt-cache policy
  vulkan-validationlayers`: "Installed: (none)"); `Xvfb` and `xvfb-run` are in `/usr/bin`.
- Arithmetic, re-done here with `python3 -I`:
  - L2 ticks: 0.26 × 3,255 ÷ 27,648 ÷ 0.0016 = 19.1; 0.26 × 15,986 ÷ 27,648 ÷ 0.0016 = 94.0;
    0.26 × 76,964 ÷ 27,648 ÷ 0.0016 = 452.4, which is 7.54 s at 60 Hz; c-skep H3's factor
    0.7 ÷ 0.35 = 2.0 and 1.0 ÷ 0.35 = 2.86;
  - castle bricks 4 × 15,986 + 4 × 3,255 = 76,964; tower payload 1,383,200 + 142,880 =
    1,526,080 B and 1,946,400 + 142,880 = 2,089,280 B;
  - rubble units 82.94 ÷ (16 × 8 × 24 × 0.025³) = 1,727.9 and 1,727.9 ÷ 450 = 3.84; DR §3d's
    13 × 7 pitch gives 82.94 ÷ (13 × 7 × 24 × 0.025³) = 2,430;
  - PF-4 headroom 87.5 − 47.1 = 40.4 and 187.5 − 110.3 = 77.2; deficits at the measured streaming
    demand 50 − 37.5 = 12.5 to 54 − 37.5 = 16.5 (LOW) and 103 − 87.5 = 15.5 to 108 − 87.5 = 20.5
    (MID);
  - W-SB table 64 × 16 × 64 × 8 B = 524,288 B.

**Checks run for revision 3** [MEAS ADR 0024], on this container on 2026-12-16 at commit
`e02129e74649`, re-run after the fixes of the check of the revision-3 draft:

- Label collisions: the same `git grep` sums give 0 for `\bPL-[0-9]+`, `\bHM-[0-9]+`, `\bBF-[0-9]+`,
  `\bHP-[0-9]+`, `\bXC-[0-9]+`, `\bBS-TOY\b`, `\bST-7\b`, the nine new AU-3 gate names, the twelve
  new experiment ids, `ReplaceLoose`, `Restyle`, `\bR_max\b`, `BuildFx`, `HeroPath`, `\bRV-1\b`
  (see the note after this list),
  `M4b\+`, `p_lantern`, `v_front`, `features\.json`, `features\.py`, `vx-fx`, the five note tags
  `R-VB`, `R-VS`, `R-VX`, `R-TB` and `R-TA`, and the fixes' `K2-D[0-9]`, "wait meter", "top band"
  and "paced-construction". `\bOP-1\b` gives 1, the experiment id B-OP-1 in the destruction-physics
  critique, not a preset.
- The ADR's own consistency, by scripts in the review workspace run with `python3 -I`: owner quotes
  equal the session transcript's text; the 75 rows of §23.2 equal the plan's allocation except where
  the check of the revision-3 draft changed them (row 9b's first cut and full milestone; the checks
  added to rows 2d, 3a, 3b and 4c, which ADR 0023 §21 carries too); every internal section reference
  resolves (the script's other hits are sections of other documents: R-TQ §16.2 and the ARCHITECTURE
  and ACCEPTANCE sections of Supersedes); no prose line exceeds 100 characters; every frame count
  converts at its source's frame rate (trailers 60 fps, store clips 20 fps, timelapse 30 fps).
- Arithmetic, re-done with `python3 -I` (`docs/research/prototypes/art-stats/package_calc.py`):
  the wave times of BF-2 (T = L ÷ v + (courses − 1) × lag × pitch ÷ v, e.g. 10 ÷ 10 + 14 × 2 ×
  0.4 ÷ 10 = 2.12 s, 128 ticks); the spring overshoots and settling times of BF-4; 921,600 ÷ 4 =
  230,400 columns per tick; 1,200 MB ÷ 480, 960 and 1,920 MB/s = 2.50, 1.25 and 0.625 s; 10 and
  600 ticks × 12 ms = 0.12 and 7.2 s; 48 ÷ 48,000 = 1.00 ms; 10⁵ × 256 B = 25.6 MB; RGBA32F
  buffers 1920 × 1080 × 16 B = 31.6 MiB, 2560 × 1440 × 16 B = 56.2 MiB, 3840 × 2160 × 16 B =
  126.6 MiB.
- Note added in revision 4: at `300424a`, `\bRV-1\b` also matches the R-F12 review finding RV-1
  in `docs/research/prototypes/art-video/README.md` (added after `e02129e`); RV-1 in this ADR
  always means the owner review point. The finding ids are not renamed, because the same README
  records the committed SHA-256 of R-TB's note, which cites RV-8.

**Checks run for revision 4** [MEAS ADR 0024]. The independent verification of revision 3
(AGENTS.md rule 8; 2026-12-16, at repository commit `300424a`): the lead's review workflow checked
this ADR's revision 3 and ADR 0023's revision 4 in four dimensions (this ADR's claims and owner
scope, ADR 0023's numbers and owner scope), each by a reviewer and then by an adversarial verifier
who re-checked every finding and looked for missed ones. Its records stay in the lead's scratch
space. For this ADR:

- Found correct, claims (18 checks): revisions 2's and 3's label collisions re-run at `2f48f7d`
  and `e02129e`; `count_m.py` (248 tokens in 23 files, 247 in 22, 114 = 89 + 25); the
  environment facts; `package_calc.py` and the hand arithmetic above; §23.2's 75 rows and homes
  (44, 3 and 28) with `features.py --check`; ten owner messages against the session transcript;
  the Wikipedia and Steam store quotes; DR's sourced figures; the cross-references to ADRs 0012,
  0015, 0018 to 0020 and 0022, ARCHITECTURE and ACCEPTANCE; the code claims (`EditOp`,
  `MAX_EXTENT_VOXELS`); the experiment table's 25 rows; Appendix A against AGENTS.md rule 9; no
  frame geometry (R-F12); determinism (rule 4); prose lines ≤ 100 characters.
- Found correct, owner scope (20 checks): every owner quote, verbatim, and the hardware
  attribution; AGENTS.md's 20 items against the owner's word for word; §1's pillars; a
  regenerated `features.json` byte-identical to the committed one, and `test_features.py`;
  §23.2's counts, homes and "Also in" sections; ADR 0023 §21's 49 rows (except four notation
  differences, ADR 0023's A23N-4); every check id of §23.2 in ACCEPTANCE; `milestones.json`;
  ACCEPTANCE's gate columns; STATUS.md; ARCHITECTURE; the ADR README's rows and freeze items F1
  to F8; §24's deadlines against ADR 0023; §17.1's ten paths; no claim that something sounds good
  or is cozy.
- Not checkable here: the Steam news posts and the 80.lv interview (not re-fetched); the owner's
  longer video (YouTube's bot check); frame counts and offsets against the videos and whether the
  Own column's behaviours are absent from them (media never committed, R-F12; checked against the
  notes); R-TB §11.2's classification counts (not re-derived); §22's State column at `e02129e`
  beyond M1; GPU timings (lavapipe only); owner runs on the RTX 4080 and M8's tier PCs; the
  owner's verdicts on feel, look and sound (SB-16, SB-17, SB-19, RV-1, AD-8, HM-6), which agents
  cannot judge.
- Findings, all confirmed by the verifiers and applied in revision 4 (Revision history): claims
  A24C-01 to A24C-13 and the six items that verifier added (XC-5's order against ADR 0018 §1,
  SB-8's and SB-20's open thresholds, Appendix A's gates against rule 9's check families, A.3's
  η grade, §19 gate 6's Xvfb wording, the M4b+ experiment rows' gate); owner scope A24O-01 to
  A24O-14 and the seven that verifier added (PL-14, PL-17 and PL-22 at M5, AD-13's split in M5
  gate (7), PL-16, PL-18 and PL-21 at M9 gate 6, the 02:43:28Z upload, the M4b+ risk wording in
  STATUS and ADR 0023, the track's place beside M4b, Follow-up 13 and the freeze table).
- Checks run on revision 4's changes, on this container with `python3 -I`: each of the 13 added
  items above found applied in this ADR, ACCEPTANCE, STATUS, ADR 0023 or `milestones.json`;
  `features.py --check` (75 records agree with the table) and `test_features.py`; the owner
  messages of 07:16:42Z and 07:52:48Z quoted in Context against the session transcript; ADR 0023
  §21 against §23.2 (0 differences in 49 rows, after ADR 0023's revision 5); the finding ids
  `A24C-n` and `A24O-n` occur only in this ADR and ADR 0023 and occurred nowhere at `300424a`;
  `git diff --check`, every JSON under `docs/` and `tools/` loads, prose lines ≤ 100 characters,
  the relative links of the changed files, `cargo fmt --all -- --check`. Revision 4 is not yet
  independently verified; §2–§24 stay Proposed until it is.

**Of the decisions.** The gates of §19–§21 and the criteria of ACCEPTANCE §4.12 to §4.14.
Experiments defined here (pre-registered; none run):

| Id | Question | Pass rule | Milestone |
|---|---|---|---|
| B-BUILD-1 | generator determinism | BS1 (M3b) and BS2 (M4b) hash lanes equal per tick at 1, 2, 3 and 7 workers with schedule fuzzing, debug and release | M3b, M4b |
| B-BUILD-2 | generation and placement cost | records instructions (Ev a) and relative time (Ev b) per engine brick for a wall, a tower and a roof, and the ghost job's cost and its latency from input to ghost; sizes the build quota and the unit costs; on BS1 (M3b) and BS2 (M4b): 0 build-queue or verification-queue jobs late at their due tick (`sim_stall_ms` attributable to them = 0) | M3b (record; BS1), M4 (threshold), M4b (BS2) |
| B-BUILD-3 | no failure under physics | over a sweep of the clamped design domain and of the context cases (two elements glued to one structure in the same tick; a stroke onto a structure with a pending damage event; a merge into a wall whose damage grows during verification; footings on loose rubble; the character standing on the element; a stroke onto a structure that is burning or receiving granular write-back every tick, which places within R_max + 1 verifications after the counters settle without delaying other structures' ops), verify-then-place, then the full RBSM f64 reference at the load case on every slice prefix and on the result: 0 failing bonds; reports the share needing ≥ 1 ladder round and the number of re-verifications; sizes the verification quota | M4b |
| B-BUILD-4 | construction order | every slice prefix of every generated op, in the topological wave order, is connected to an anchor and has 0 L1 and 0 L1.5 failures under G3's load case; the full RBSM f64 reference finds 0 failing bonds on every prefix of B-BUILD-3's sweep; fallback uses counted; an O2 op is cancelled by each route (supersession, a construction counter change, W_wait, a destruction edit) and only the destruction edit cancels it | M4b |
| B-BUILD-5 | merge after damage | three-way merge against a plain-array reference over random damage, with the cases: loose rubble where a pristine voxel was; terrain under a footing carved after placement, then the element edited; a ladder-reinforced element edited and undone (M4b); an element edited after a `SetConfig`; an `Edit` issued during generation and during slicing: 0 mismatches; booked ledger exact | M3b (carve), M4b (physics) |
| B-BUILD-6 | undo | `Add` then `Undo` restores `content_hash` and the design lane's element records exactly (footings over rubble through the recorded loose voxels; two sources editing one element), the history and `EntityId` parts compared with their expected values; `Redo` restores the post-`Add` `content_hash` and records; an `Edit` during generation or slicing, then `Undo`: 0 mismatches against the plain-array reference; records the history's bytes per op | M3b |
| B-BUILD-7 | joint-following fracture | ≥ X% of fracture surface area on mortar voxels in masonry walls, X set by the masonry ADR before the run; PH-1 = 0 | M4b |
| B-CAM-1 | camera independence | DT-6 (i) on BS1 and BS2 with each camera mode, the same journal (`SetFocus` commands included) and a mode switch every 60 ticks [ALLOC ADR 0024]: hash lanes equal | M3b, M4b |
| B-WALK-1 | walkability | static: every door, path, stair and street meets the clearances of the recorded character values; dynamic: the controller traverses the rule corpus | M3b (static), M4b |
| B-CHAR-1 | character controller | positions per tick equal to a reference swept-capsule implementation; 0 ticks ending inside solid voxels, the T7 depenetration included, also in a column filled by rubble up to the bake limit, with a sleeping body whose bake the top band refuses | M4b |
| B-INPUT-1 | input replay | a recorded platform-event stream, each event stamped with the frame and tick at which the UI consumed it, replayed through the platform trait with every clock read replaced by the recorded stamps, gives a byte-identical journal and equal hash lanes; the sketch UI's stroke fitting reads only these stamps, never wall-clock time | M3b |
| B-WIN-1 | windowed smoke test | under Xvfb on lavapipe: ≥ 600 frames presented [ALLOC ADR 0024]; 0 errors from wgpu's error scopes and, where the Khronos validation layer is installed, 0 layer errors; the last frame, presented at interpolation factor 1 (a test mode of the interactive loop), against the headless capture of the same tick with FLIP p99 ≤ 0.05 | M3b |
| B-GOLD-SB | sandbox goldens | BS1 (M3b) and BS2 (M4b) views under GX-2's rule | M3b, M4b |
| B-ANIM-PLACE | settle motion and masking | in-flight units within XC-1's bounds and P2 and DE-2's caps on BS1 and BS2 captures (PL-1 to PL-3) | M4b+, M8 (ms) |
| B-GHOST-1 | ghost latency and fitting determinism | input replay at 60 and 120 Hz meets PL-6; fitting meets PL-7 | M3b |
| B-UNDO-1 | undo depth, size, cost and reversal | PL-5 and PL-9 on 10³ (M3b) and 10⁵ (M4b+) ops | M3b, M4b+ |
| B-DEBRIS-1 | debris budgets and reversibility | PL-4's counts, life, occlusion and clip distance; reversed debris ends on its unit (PL-5 (iii)) | M4b+ (run), M9 gate 6 (gate) |
| B-WEAR-1 | wear and slow-process determinism and cost | PL-13 and PL-15; sets PL-15's ΔE and k before the run | M4b+ (run), M9 gate 6 (gate) |
| B-SWOOP-1 | collision-free swoops | 100 random start poses: 0 frames inside solid voxels; timing and skip per PL-17 | M4b+ (run), M9 gate 6 (gate) |
| B-FOOT-1 | grounding on rubble and slopes | PL-18 (i)–(iii) | M4b+, M9 |
| B-TOY-1 | toy determinism, ledger, blast law, caps | PL-19 and PL-20; sets PL-20's X before the run | M4b, M4b+ |
| B-REPLAY-1 | ring and bookmark memory, equality, seek | PL-21; sets its memory bound before the run | M4b+ (run), M9 gate 6 (gate) |
| B-WX-1 | wetness, shelter test cost, fire coupling | PL-22 and PL-23; sets the per-tick column budget from the measured per-column cost | M4b+ (run), M9 gate 6 (gate) |
| B-AV-1 | audio-visual seat alignment | G-AVSYNC and PL-16 (iii) | M6, M9 |
| B-LOD-POP | pop detector calibrated to visibility | 0 false positives on transition-free paths and at least 95 % detection of injected switches at the visibility threshold; sets τ_pop (GX-13) | M5 |

## Open items

**Owner questions** (asked 2026-12-16; each changes scope). Until the owner answers, each takes
the option shown, marked "default; owner-revisable (asked 2026-12-16)". Answers are recorded here
and in STATUS.md.

| Question | Options | Default in force |
|---|---|---|
| Q1 View distance per tier: on current estimates extra rings for 10 km do not fit MID's and HIGH's world pools (ADR 0023 §12) | (a) per-tier distances, as many rings as fit with a 10 % margin [ALLOC ADR 0024], haze hiding the limit; (b) coarser far rings reaching 10 km at lower detail; (c) on HIGH, a larger share of ME-1's application VRAM for the world pool | (a), revised by B-RES at M2: default; owner-revisable (asked 2026-12-16) |
| Q2 Water in the flagship demo: it depends on ADR 0013's O12, decided at M4 | (a) water is required at M9, so its ADR and work join M9's gates; (b) water ships only if O12 allows, otherwise puddles are shading only | (b): default; owner-revisable (asked 2026-12-16) |
| Q3 Destruction toys in M4b | (a) the hammer in M4b, catapult and barrels on the M4b+ track after their ADR, all three by M9; (b) all three gate M4b | (a): default; owner-revisable (asked 2026-12-16) |
| Q4 Undo against destruction | (a) building undo only, collapses seen again through replay; (b) the player may also rewind the world to a saved checkpoint, discarding or forking the history after it | (a): default; owner-revisable (asked 2026-12-16) |
| Q5 Sounds with no physical source in the simulation (birds, interface) | (a) silence for both; (b) recorded non-AI samples for birds and a defined physical interface object for interface feedback; (c) a mix chosen per sound | (a), until ADR 0016's M6 revision: default; owner-revisable (asked 2026-12-16) |

**Thresholds still TODO(threshold)**, each with the pre-registered experiment or decision that
sets it before its run: τ_pop for GX-13 and HM-3 (B-LOD-POP, M5); GX-6's τ_f for HM-3 (M5);
PL-15's ΔE and k (B-WEAR-1);
PL-20's collapse share X (B-TOY-1); PL-21's memory bound (B-REPLAY-1); S2′'s creak bound (the
recordings of ADR 0016's M6 revision); the water criteria (B-MM-1 and the planned ADR: Water
render); B-BUILD-7's X (the masonry ADR); the build and verification quotas (B-BUILD-2,
B-BUILD-3); W_wait (SB-10); R_max (SB-11); the checkpoint interval that bounds uncached seeks (the
planned ADR: Player replay); the stair riser cap's cited source (the planned ADR: Character);
SB-8's construction throughput threshold (M4, ADR 0019 L26); SB-20's N (the planned ADR: World
plan).
ADR 0023 sets θ_min, AD-13's counts and magnitudes and AD-9 (ii)'s ring counts (ADR 0023 Open
items).

**The owner's longer video** (https://www.youtube.com/watch?v=YH6xfesGurc) was not fetched. It
would add uncut timing distributions for every interaction, undo, the eraser on houses, idle
stretches for wind, water, clouds and birds, and the sound timing of each event against its
visual commit. The owner invited the fetch (02:28:08Z) and approved the attempt; YouTube's bot
check refused this container (2026-12-16, about 02:34Z). An owner-supplied copy, as for the shorter
video (uploaded at 02:43:28Z), would unblock it; frames and audio would stay in scratch and never
be committed (ADR 0023 Open items 9). The shorter video (JYEiXxkCae0) was studied (R-TB, R-TA).

**Music** is the owner's decision. The reference's music adapts to time of day ("The tracks adapt
to time of day, and how built-up your glade is" [READ R-VS §11]), and its effects are mostly
recordings [READ R-VS §11]; neither is adopted here. AGENTS.md rule 9 governs sound effects, which
are physically synthesised (Appendix A); whether the demo has music, and from where, is asked of
the owner at M6 and is outside this ADR's decisions.

**Data still to choose** (style data, set when their items start): the post-lantern share at
forks and path ends, fence post spacing, and the sway and growth parameters of trees (with ADR
0023 §9).

## Supersedes / Related

Amendments made by this ADR (applied at integration with revision 3, after ADR 0023's; the
decisions the header lists as Proposed stay Proposed):

| Amended | Change |
|---|---|
| ADR 0001 decision 1 (status line only) | the roadmap of SYN §6 is amended in part: M3b and M4b inserted, M9 redefined (§22) |
| ADR 0003 §1 (status line only) | the layer table gains vx-build (L1), vx-character (L2 simulation) and game crates (L4) (§4) |
| ADR 0010 §2 and §3 (status line only) | `Place` slices apply in the order the op lists them and are never split; destruction edits take the edit budget first; K also depends on waits; Proposed until B-BUILD-4 (§8) |
| ADR 0012 §2 (status line only) | a second L2 queue for build verification on its own quota Q_v, below damage events in priority; Proposed until B-BUILD-3 (§9) |
| ADR 0019 L13 in part (status line only) | for a `Place` op admitted with a declared slice schedule, DE-3's bulk bound counts from the op's first slice and the declared schedule replaces the 30-tick bound; unpaced edits keep ≤ 30 ticks from admission (§8, §11) |
| SYN §6 (errata note only) | the roadmap is read through this ADR's §22 |
| ARCHITECTURE header, §1 (G-D8, G-M2, G-M3; new G-M8), §2, §3, §4, §5.1, §5.4, §6.1, §6.2, §6.5, §6.6 (Persistence), §8.2, §10, §11 (item 14 settled; two items added after ADR 0023's) | crates, passes, commands (`Restyle`, `ReplaceLoose`), data flow, persistence, budgets and milestones as decided here |
| ACCEPTANCE Basis, §1.2, §2, §3 (G-M8), §4 (Gate column; notes to DE-2, DE-3, GX-1; ST-7; the AU-3 additions), §4.12 to §4.14 (new), §5, §6, §7 (the next free item) | the SB, HM and PL criteria, workloads W-SB, BS1–BS3 and BS-TOY, the new goal G-M8 |
| STATUS.md, AGENTS.md §1 and §3, the ADR README, the prototypes README, `tools/progress/milestones.json`, `tools/progress/features.json` and `features.py` (new) | phase, risks, the flagship paragraph, the Xvfb fact, index and tag table, roadmap amendments, path mapping, board entries, the feature board |

Not amended here; their revisions must add what this ADR needs (§24): ADR 0016 §1 (the construction
event and the AU-3 additions, M6); ADR 0020 §7 (`EditOp::Place` with its three modes); ADRs 0012 and
0015 (the bond rule and the `Masonry` semantics through the masonry ADR; N4 impulses, damage rates,
wetness and ignition); ADR 0018 (the Windows thread policy). ADR 0021 and ADR 0025 receive amendment
requests with deadlines (`docs/adr/README.md`). The G-G1 rows belong to ADR 0023, which adds G-G8.

Related: 0002, 0005, 0006, 0007, 0011, 0012, 0013, 0015, 0016, 0017, 0018, 0019 (L3, L4, L5, L23,
L26, L27, L29), 0020, 0021, 0022 (L31, L38, L39, L40), 0023 (revision 3, written alongside this
one), 0025 (number reserved for the vx-material schema).

## Revision history

References below to "amendments §n" name sections of the working amendments file, which is not
kept; its §12 is now `docs/adr/README.md`, "Amendment requests to ADRs in preparation".

- **Revision 1 (2026-12-16).** First draft. Not independently verified.
- **Revision 2 (2026-12-16).** Applies two independent reviews of revision 1: 31 findings (review
  1: 20, of which 7 high, 9 medium and 4 low; review 2: 11, of which 2 high, 4 medium and 5 low).
  Every finding is applied, 15 as proposed and 16 in a modified form; none is rejected. Also: owner
  quotes taken verbatim from the session transcript with UTC timestamps; §23 and the marked places
  for the owner's 20-item feature list, which revision 3 maps; checks re-run at `2f48f7d`. Still
  not independently verified. Modified findings, each in the section it concerns: R1-0 (§9), R1-4
  (§6), R1-6 (§6, §16), R1-9 (§11), R1-11 (§13), R1-12 (§12), R1-13 with R2-2 (§19), R1-15 and
  R2-1 (§23), R1-16 (Context), R2-0 (§19, §22), R2-4 (header), R2-6 (§19), R2-8 (Follow-up 1) and
  R2-10 (amendments).
- **Revision 3 (2026-12-16).** Three inputs.
  1. **The owner's 20-item feature list is mapped** (§23.2): 75 sub-features, 44 homed here, 3 in
     Appendix A and 28 in ADR 0023, each with a first cut, a full milestone and checks whose
     thresholds are numbers or name the experiment that sets them. Sources: the feature package,
     its independent critique, the lead architect's rulings and five studies of the reference
     videos, committed as notes (Context). New: §2.1, §8.1, §10.1, §10.2, §13.1–§13.5, §14.1,
     §14.2, §17.1, §23.2, §24 and Appendix A; milestones M3b and M4b gain gates, and the
     non-gating M4b+ track and the review point RV-1 are new (§18, §22). Owner questions Q1–Q5
     take defaults the owner can revise (Open items). Planned ADRs are named without numbers
     (§24); what ADR 0021 and the reserved number ADR 0025 must provide goes to the amendments
     file as requests with deadlines, and neither is edited. Behaviours absent from the studied
     videos are labelled as our own design (§2.1).
  2. **An independent check of revision 2** found 26 defects, here K2-D0 to K2-D25 (5 medium, 21
     low), and partial fixes of R1-5, R1-13, R1-14, R1-15, R2-0 and R2-1. All are applied, each in
     the section named: K2-D0 name, UI and font (§2, §4, §21, Follow-up 8); K2-D1 M5 gate (6) and
     ADR 0023's M3b items (§19, §22); K2-D2 stale M2 branches (§4, §22); K2-D3 references to ADR
     0023's amendments (§21, Follow-up 7); K2-D4 "form and building rules" (§19, §22); K2-D5
     R_max and the queue entry rule (§9); K2-D6 O2 ops cancelled only by destruction (§8, §9,
     §11); K2-D7 `ReplaceLoose` (§7, §8, §12); K2-D8 O1 under G3's load case (§8); K2-D9 one
     ghost job in flight (§6, §16); K2-D10 ADR 0012 §2 listed (header, §9, Supersedes); K2-D11
     undo only while the op is the latest on each element (§12); K2-D12 the maximum riser (§7,
     §19); K2-D13 the access rule (§7); K2-D14 coordination point 7 (§22); K2-D15 amendment rows
     re-anchored (amendments); K2-D16 the PF-12 row (§16); K2-D17 tags (§13, §16, §19); K2-D18
     destruction edits first in every chunk (§8); K2-D19 DE-3 from the first slice (§11, §16,
     §20); K2-D20 `MoveAnchor` (§13); K2-D21 hardware attribution (Context); K2-D22 first-slice
     wording (§19); K2-D23 the destruction tools (§10.1, §20); K2-D24 kits for owner reviews
     (§17); K2-D25 the column fallback (§11, Verification).
  3. **Independent checks of the revision 3 draft**, one per ADR. Applied here: F-01 ADR 0019 L13
     amended in part for paced `Place` ops (header, §8, Supersedes; amendments §2.5, §6.1, §7); F-02
     the maximum riser is a stage-0 value in the character record, below 25 cm (§7 rule 12, §13, §19
     stub 9, §22 point 5); F-03 stairs first at M3b (SB-4), traversed at M4b (SB-14), full at M9,
     and no "dynamic stairs" item (§19, §20, §23.2; amendments PL-12); F-04 labels K2-Dn, and no
     defect label in text copied to living documents (Context; amendments); F-05 waits before the
     first slice go to the wait meter (§8, §11); F-06 measured evidence of §2.1 and Appendix A cited
     by tag, Context, Follow-ups and this history shortened; F-07 checks re-run at `e02129e`
     (Verification; amendments); F-08 (§13.1), F-09 (amendments §6.1), F-10 (§3), F-11 (§19), F-12
     (A.2), F-13 (§2.1), F-14 (§8.1); F-15 the top band, so the column fallback always finds a free
     cell (§11, §24, Verification). From the check of ADR 0023: photo mode keeps its source view's
     DoF rules (§13.5); the six debris classes (§8.1); whether Tiny Glade's supports carry simulated
     load is unknown (Context, Options D); one home for the riser cap (§7); O14 is ADR 0023's (§24);
     layouts after the M1 freeze need a superseding ADR (§22; amendments §12); AD-9 (ii) and AD-13
     (vi)–(viii) in §23.2 rows 2d, 3a, 3b and 4c; the vx-render and vx-test rows re-anchored on ADR
     0023 revision 3's A13, keeping ADR 0021's GPU-pool clause (amendments §2.4). The file was
     203,363 B (`wc -c`) at integration (`f734640`), above the lead's aim of about 170 KB per ADR:
     the rest is decisions, the plan in force (§22), the source of `features.json` (§23.2) and the
     experiments.

  Revision 3's checks were re-run at `e02129e` (Verification). Still not independently verified.
- **Revision 3, integration fixes (2026-12-16, after `f734640`).** The integration review's R-01
  (amendments §5.1 withdrawn), R-02, R-03, R-06 and R-07 and an independent check of those fixes
  (that check's F-05, F-07, F-09 and F-11, not the F-n of item 3 above): the amendments' timing
  (Supersedes intro, Follow-ups 1 and 9), the amendment requests moved to `docs/adr/README.md`, the
  size label, "(Here N)" removed, the PF-12 row's DoF wording after the owner's eye-level ruling
  (AGENTS.md §1). Still not independently verified as a whole.
- **Revision 3, alignment with ADR 0023 revision 4 (2026-12-16).** The owner's eye-level ruling
  (AGENTS.md §1) and ADR 0023 revision 4, which draws on the study of the owner's four reference
  images (R-OI; the images are never committed): a subtle untilted depth of field in the
  third-person and first-person views (§3, §4's vx-render row, §13, §13.2, §13.5, §16's PF-12 row,
  §22's M5 row and coordination point 4); finishes and accents, roof tiles and chimneys, tree form
  and climbing roses with ADR 0023 §4's advisory sizes (§7 rules 4, 5, 10 and 13); the eye-level DoF
  sweep on the owner checklist (§17); the owner's reference situations in HP-1, HP-2 and HP-6 and a
  winter variant HP-1w (§17.1); form targets at M3b (§19) and visual targets at M9 (§21). §23.2 and
  `tools/progress/features.json` are unchanged. Not yet independently verified.
- **Revision 4 (2026-12-16).** Applies the post-merge verification of revision 3 (its claims
  review, A24C-01 to A24C-13, and its owner-scope review, A24O-01 to A24O-14, with the items each
  verifier added) under the lead's decisions on them:
  1. **The critical path is kept; engine first cuts move to M5** (A24O-01, A24O-02). `SunState`
     and its Commands with test Commands, `WeatherState`'s cloud coverage, the P4 edge-wear term,
     AD-10's freshness and moss and the photo session are M5 scope; the sandbox's gestures and UI
     stay on the M4b+ track (§4, §10.2, §13.1, §13.2, §13.5, §18, §19, §20, §22; rows 1f, 3b, 3c,
     11 and 15a). M5's gate (7) names AD-10's freshness and moss and splits AD-13 as ACCEPTANCE
     does; gate (10) records HM-7 on HP-6 and HP-1's builder-view part, the swoop leg at RV-1
     (§17, §17.1); M5 depends on M3b's agent gates and M4's gate 9; F4's layout is due by M4b or
     before the M5 exit, whichever comes first (§22, §24); the critical-path text says which joins
     M5 waits for, without claiming durations. PL-14, PL-17 and PL-22 no longer list M5 as a
     gate; each names what M5 supplies it (ACCEPTANCE).
  2. **Track checks** (A24O-03): each M4b+ item has its own checks (a PL gate or §23.2's
     criteria), and M9 gate 6 collects every item's §23.2 checks (§18, §20, §21, §22).
  3. **XC-5 follows ADR 0018 §1** (the claims verifier's added finding): tick work first, then
     streaming, generation and the ghost on the background queue; "never frame time" is qualified,
     and B-BUILD-2 gains a pass rule of 0 late build-queue or verification-queue jobs on BS1 and
     BS2, gated by M3b gate 9 and M4b gate 9 (A24C-02; §6, §8.1, §16, §19, §20, Verification).
  4. **Originality** (A24C-01): §2 says that a default coinciding with a measured value is our own
     round value with its own reason; BF-3's and BF-1's reasons are stated (§2.1).
  5. **The longer video** (A24O-04): the owner invited the fetch; YouTube's bot check refused it;
     an owner-supplied copy would unblock it (Open items). Context adds the owner's upload of the
     shorter video (02:43:28Z) and the art-direction messages of 07:16:42Z and 07:52:48Z (A24O-09),
     and says what AGENTS.md §1 omits (A24O-08).
  6. Smaller fixes: the r08 tag of the mode spread (A24C-03); RV-1's collision noted (A24C-04);
     PF-3's scope (A24C-05); Own on rows 8e, 10a, 10b, 11, 12a–12c and 18a–18c (A24C-06); τ_f in the
     open thresholds and row 20c (A24C-07), with SB-8's throughput threshold and SB-20's N; the
     count_m line (A24C-08); A.3's citations and η grade (A24C-09); BF-9's citation (A24C-10);
     G-REPEAT's tag (A24C-11); the §22 State column at `300424a` (A24C-12, A24O-13); the dated 247
     figure (A24C-13); M4b gates 1, 2 and 6 name PL-10, PL-1 and PL-19's hammer part (A24O-06); the
     board wording (A24O-07); B-REP-MASONRY in M5 gate (6) (A24O-11); vx-anim and vx-sim in §22's
     crate table (A24O-12); §23.1's verbatim note (A24O-14); AU-3's full table for every class
     (Appendix A); §19 gate 6's Xvfb wording; the M4b+ experiment rows' gate; Follow-up 13 and the
     freeze table's answered ids.

  `tools/progress/features.json` is regenerated for rows 1f, 3b, 3c, 11, 15a and 20c.
  Verification's "Checks run for revision 4" records the verification of revision 3 and the
  checks run on these changes (the lead's decision 9). Not yet independently verified.

## Appendix A. Sound classes: principles, synthesis and gates

The home of 18a–18c (§23.2). For each class of sound the sandbox makes: our physical model, the
simulation signals that drive it, the source of per-event variation, its rule-9 gates and the
earliest milestone. It extends ADR 0016 and binds ADR 0016's M6 revision (§24). What the studied
videos show, with every n and command, stays in R-VS and R-TA: values measured on final mixes
(music, reverb, codec), principle ranges and never targets, which cannot tell how a sound was made.

**Rules for every row** (AGENTS.md rule 9).

- No recorded sample is required and none is copied (G-ZERO); samples a game developer supplies
  stay supported; no AI-generated audio; nothing from the videos enters the repository.
- Sound comes only from simulation events and the closed-form records the simulation publishes
  (`BuildFx`, contacts, fracture, granular flux, fields). Per-event variation comes from physics
  (contact point, speed, unit size, material per voxel, a seeded mode spread per stable id);
  random jitter alone and loops are forbidden (R1, R2).
- Construction follows §15: at most 6 individually rendered events per second per element
  [ALLOC ADR 0024], the rest through the ensemble tier (G-ENS), counts reconciled exactly
  (G-CONSTRUCT), the seat impact at t_seat (G-AVSYNC, X2); a scrape only if the settle moves the
  unit along a contact.
- Each class has a minimum re-trigger interval, set with its synthesis data by ADR 0016's M6
  revision. G-REPEAT: no pair of events of one class within 60 s has a normalised
  cross-correlation of 0.9 or more over 120 ms [ALLOC ADR 0024, adopting R-TA P3].
- Undo and reversed removal are synthesised forward in time from the reversed motion's own
  arrival and seating contacts; time-reversed buffers are forbidden (G-REV ≤ 0.2).
- Every class is rendered in at least one of B-AUD-OBJ's reference scenes and passes AU-3's full
  gate table there (P1–P3, D1/D2, C1–C3, A1–A3, T1–T3 and L1′–L3 among them); a row's Gates
  column lists the gates specific to its class and those it stresses most, never the whole table.
- An agent cannot hear: every row is verified by its objective checks and by WAVs under
  `docs/audio/` for the owner's listening pass; no row claims how anything sounds.

**Principles taken** (our wording, from [MEAS R-VS §0, §7, §8.4, §13]): one small physical sound
per procedurally added element, at its seating contact; short, quiet, near-centre effects, whose
restraint comes from contact speed and mass, never a gain fudge; no reuse of one set of partials
across events (R1, R2, G-REPEAT); the listener and the mix of §15.

### A.1 Building (items 6, 9, 10)

The measured ranges per class are in R-VS §7 to §9.

| Class | Model, signals and variation | Gates | First |
|---|---|---|---|
| Wall stroke (no unit-by-unit rise in the videos) | one `construction` event per seated unit: elastic-plastic seat contact into the unit's proxy modal bank and the wall's static-surface bank (G-INSITU), driven by `BuildFx` (unit, material, mass, slice tick, seed), seat speed and wall thickness; varies by contact point, unit size, thickness, seat speed and a seeded mode spread of ±0.5–1 % [READ r08 §4.9, an assumption to tune there] | G-CONSTRUCT, G-AVSYNC, G-ENS, G-REPEAT, T1–T3, A1–A3, C1–C3, D1, R1, R2, X1, G-SCHED, L1′ | M6 A1; at SB-16 only if A1 has landed (§15) |
| Fence, post by post | soft or plastic contact into the ground (damped by the soil modulus table) plus the post's orthotropic bank; post mass and length, ground material, seat speed; post rate v_front ÷ spacing | as walls; R1 on consecutive posts | M6 A1 |
| Roof cascade | thin-panel tiles seated on the roof's static bank; ensemble above the cap; tile material and size, pitch, schedule | as walls; G-ENS | M6 A1, A2 |
| Window or door set into a facade | thin-panel bank (frame and pane) plus frame-rattle micro-impacts | as walls | M6 A2 |
| Lantern placed or hung | elastic impact into the prop's bank (metal or glass loss factors, report 08) plus the wall's static bank; swing chatter from time-of-impact events | as walls | M6 A1 |
| Opening carved; door where a path meets a wall | voxel removal (A.2) plus `construction` events for a new jamb or lintel | A.2's and the wall gates | M6 A1, A3; debris needs M4, so M4b |
| Trees and flowers | leaf collisions at the rate of the growth slices' leaf velocities and the shell overshoot; stems as small `construction` events | G-ENS, R1, R2, C1–C3, X1 | M6 A5, so M9 |
| Ghost | none: a ghost has no mass; on commit its parts' `construction` events fire | 0 audio events from ghost jobs | M3b |
| Interface (handles, gestures) | Q5: silent by default; or a physical "UI object" through the same modal path, parameters as style data, never a loaded clip | G-REPEAT if chosen | M6 A1 if chosen |

### A.2 Removal, undo and debris (items 7, 10)

| Class | Model, signals and variation | Gates | First |
|---|---|---|---|
| Removal and erasing (matter vanishes in the reference; 3.3 events/s [MEAS R-VS §7.2]) | a crack transient on the parent bank per removal slice, then debris contacts: Poisson events from the removed mass flux with a heavy-tailed size distribution onto the ground's shared bank; leaves as foliage collisions; pieces below the 20 kHz cube size (6.2 cm edge for granite, report 08 §4.3) give a jerk click only; landing times from the picture's (seed, unit); toys add vx-rigid contacts and granular flux | G-ENS, G-AVSYNC, L2, P1, C1–C3, R1, R2, X1 | M6 A3 with M4, so M4b; silent before M6 |
| Undo (reverse playback) | forward-time synthesis of the reversed motion: debris arriving, the unit seating | G-REV ≤ 0.2 against the time-reversed removal render | M6 A3 |

### A.3 The owner's three named sounds (item 18)

The trailers contain none of these [MEAS R-VS §10]; the timelapse has no destruction, and its
low slow-attack sounds are at most a weak cue for grinding [MEAS R-TA §0 item 8]; the models come
from report 08, report 10 and the audio cross-critique. Loss factors and decays: granite η 0.005,
T60 at 1 kHz 0.44 s; clay brick η 0.01–0.02, 0.11–0.22 s; oak and hardwoods η 0.010–0.022,
0.10–0.22 s [DERIVED ADR 0024 from T60 = 2.2 ÷ (η·f)]; η inputs [SNIPPET r08 §4.3, unverified;
oak 0.010 from r08's prototype and 0.022 from r10's preset, DERIVED r10 §3.10].

| Sub-feature | Model | Signals and variation | Gates | First → full |
|---|---|---|---|---|
| 18a Stone grinding (stone on stone; a block dragged over rubble) | excitation F(t) = k·h(x(t)) from a deterministic surface profile per material, seeded from voxel coordinates, plus micro-impacts of tumbling corners; the profile's mip level keeps spatial cutoff × speed below 20 kHz; drives both bodies' banks; mortar joints add the period v ÷ s | vx-rigid and vx-struct contact-persist events (slip velocity, normal force, patch path, both materials); varies with the path over the profile and the force and speed histories. Missing data: roughness spectra, stone-on-stone friction | G-SPEED, G-SCRAPE, G-PERIOD, T1–T3, G-INSITU, A1–A3, Z1, Z2, C1–C3, D1, R2, X1, E4 (radiated power ≤ μ·N·v), G-SCHED, HM-5 | M6 with M4 contacts → M9 |
| 18b Timber creaking (beams and joints under load before failure) | a crackle process at a rate proportional to the L2 solver's per-bond d(damage)/dt, plus a stick-slip oscillator at wood-on-wood joints, both into the member's orthotropic bank; a crack transient at fracture | per-bond damage rate and released strain energy, joint slip velocity and normal force, member geometry; crackle times from a process seeded per bond. Missing data: wood-on-wood stick-slip friction | G-CREAK (rate within ±10 %; first creak ≥ 0.3 s before the first fracture on the reference slow-failure scene; creak before fracture in every collapse scene), S1, S2′, A1, T1–T3, Z1, Z2, C1–C3, R1, R2, X1, G-SCHED, HM-5 | M6 with M4 damage rates → M9 |
| 18c Rubble settling (after a collapse; also item 7's debris) | the ensemble tier from mass flux and a heavy-tailed size distribution onto shared banks; pile damping and the share of impacts on the pile grow with its mass; large fragments are voices with elastic-plastic contacts and bounce chains from the physics e(v) table; the tail is the physics' own decaying event rate | vx-rigid contacts and sleep transitions, granular mass flow and sizes, fall heights, pile mass, ground material | G-ENS (onset rate ±10 %, band energy ±1.5 dB), G-BOUNCE (±2 %), G-EV, G-LOD-DET, G-REPEAT, X1, G-SCHED, L2, R1, R2, P1 (≤ −1 dBTP after the limiter), P2, D1, D2, C1–C3 (≥ 10 ms fade on a voice steal), G-BUDGET, HM-5; the owner's 2AFC against our own rubble recordings | M6 A3 with M4 → M9 |

### A.4 World, character, toys and weather (items 4, 12, 13, 16)

| Class | Evidence | Model and signals | Gates | First |
|---|---|---|---|---|
| Water | tonal blips under the pond brush, source unknown [MEAS R-VS §8.5] | Minnaert bubbles from entrainment on the height field, a statistical renderer above about 10³ bubbles per second, drop impacts; blocked by ADR 0013's O12 and owner question Q2 | G-ENS, C1–C3, X1 | M6 A5 with vx-fields, M9 |
| Ambience (wind, birds, water beds) | no continuous bed in the trailers [MEAS R-VS §0] | far-field ambience from world state; aeolian and Helmholtz wind from the wind field; birds silent by default (Q5) | D1, D2, X1 | M6 A5, M9 |
| Footsteps and hands | the timelapse walk, sanity ranges only [MEAS R-TA §7.2, §15] | heel and toe contacts with sole compliance into the floor's surface model; granular crunch on rubble; step rate and heel-toe spacing from the gait, per step; a hand brushing a wall needs a proximity contact event from the simulation, or has no sound (ADR 0016's M6 revision) | G-AVSYNC, G-REPEAT, R1, R2, C1–C3, X1 | events at M4b; synthesis M6 A5; M9 |
| Destruction toys | none in the videos | hammer: elastic-plastic impact plus fracture; catapult: launch, impact, debris; barrels: a Friedlander-type pressure source (blast ADR) plus debris | L1′, G-ENS, P1, P2, C1–C3, X1, G-SCHED | M6 A3 with M4; hammer M4b |
| Rain and fire | none in the videos | rain: drop impacts on each surface's bank plus a statistical renderer driven by rain rate and wetness; fire: a heat-release low-frequency source plus a pop process from the fire field | G-ENS, D1, D2, C1–C3, X1 | M6 A5 with M4 fields; M9 |

### A.5 Slow motion and replay (item 14)

In slow-motion replay the event stream is re-rendered at the slowed event times with physical
decays (no time stretching of rendered audio), or muted, as ADR 0016's M6 revision decides (§24).
At 1× a replay's audio is bit-identical (AU-7, X1).

### A.6 What the videos cannot tell us

Audio-to-video offsets (a "sound first" lead is not established [MEAS R-TA §15]), the source of
any sound, the reference's ambience and the owner's longplay video (not fetched; Open items) are
not measured. Every number above that is not from a study note is cited to our research reports.
