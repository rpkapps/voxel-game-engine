# ADR 0023: Art direction and world reference: a Tiny Glade-style look for an Elden Ring-scale world

- **Status:** revision 5. **Owner scope: Accepted as owner instruction** (AGENTS.md §1): the
  Tiny Glade-style look, the Elden Ring world reference, human scale, the owner's feature list of
  2026-12-16T02:28:08Z as it bears on the look, and the owner's eye-level depth-of-field ruling of
  2026-12-16T07:52:48Z, "eye-level blur is fine, keep it subtle" (Context; §5).
  **Engineering decisions: Proposed** (2026-12-16), each until the gate that checks it (§3.3, §21,
  Verification). Accepting them needs the independent verification of AGENTS.md rule 8 (for this
  revision: not yet run) and the owner's confirmation of §17 (the owner-review bar, proposed
  AGENTS.md rule 10) and of G-G8's wording. Answers to the owner's questions Q1, Q2 and Q5 that
  this ADR uses are marked "default; owner-revisable (asked 2026-12-16)" (Open items 2).
- **Date:** 2026-12-16 (revision 5)
- **Decides:** how the owner's art-direction and world instructions of 2026-12-16 become
  engineering: a style specification of transferable principles (§2); objective checks and an
  owner review (§3, §17); element sizes in voxels (§4); camera and depth-of-field rules (§5);
  light, atmosphere and grade (§6); the look of materials and masonry and per-piece variation
  (§7); smoothness, thin features and `MaterialId` order (§8); vegetation as open question O14
  (§9); snow, water, smoke and ambient life (§10); destruction in the look (§11); the world
  reference (§12); human scale (§13); where style data lives (§14); a capability map (§15);
  conflicts and the cost of new presentation work (§16); originality (§17, §18); state classes
  and the presentation time base (§1.1); look in motion (§2.1); the PF-12 allocation per tier
  (§6.1); weathering planes (§7.1); and where each sub-feature of the owner's list that touches
  the look lives (§21; ADR 0024 §23.2 holds the canonical table).
- **Does not decide:** the building rules, the masonry lattice, `build_rules_hash` and the sandbox's
  cameras (ADR 0024); the semantics of the `Masonry` fracture pattern (the masonry ADR named by ADR
  0024); the world's extent and content and how planned structures are certified (the world-plan ADR
  named by ADR 0024); the game's name, UI and font (owner decision and a later ADR; Open items 2 and
  8); the mechanics of placement, removal, input, toys, replay and photo mode (ADR 0024). Changes to
  ADR 0021, to the material-schema ADR (ADR 0025, in preparation) and to ADR 0027 (resident and VRAM
  budgets, in preparation) are amendment requests (`docs/adr/README.md`, "Amendment requests to ADRs
  in preparation"), not edits.
- **Supersedes in part:** ADR 0014 §8 and ADR 0016 §1, both by addition (§6: look transform, depth
  of field, dithering, one cloud transmittance map, local lights in the froxels; §7: shared tables
  indexed by `phys_class`). The G-G1 rows of ACCEPTANCE and
  ARCHITECTURE and G-G1's coverage note (§20). Only the status lines of the older ADRs change
  (README procedure).
- **Repository path:** `docs/adr/0023-art-direction.md`.
- **Amendments:** the exact texts for the living documents were applied in revision 3's integration
  commit (`f734640`), before ADR 0024's (§20), except A2 and A3's `docs/art/` row (§20.2); the
  working file is not kept. The amendment requests to ADR 0021, ADR 0025 and ADR 0027 are in
  `docs/adr/README.md`, "Amendment requests to ADRs in preparation".

## Context

### The owner's instructions (owner's words, in order) and how AGENTS.md recorded them

The owner's words are quoted verbatim from the session transcript, which is not in the
repository, with UTC timestamps; ADR 0024 §23.1 carries the feature list verbatim. The AGENTS.md
text that recorded each instruction is agents' wording and is quoted separately, with its commit
(UTC; each recording commit changes only AGENTS.md §1).

0. **2026-12-15T18:52:59Z, the original brief**, under "Graphics": "Elden Ring-quality lighting
   and atmosphere." AGENTS.md recorded it as "Elden-Ring-class lighting and atmosphere".
1. **2026-12-16T01:02:19Z.** The owner:

   > https://store.steampowered.com/app/2198150/Tiny_Glade/
   >
   > Art style should be similar to tiny glade

   Recorded in **4b07eb8** (01:06:56) as "the art style should be similar to Tiny Glade (…): a
   cozy, hand-crafted miniature-diorama look." The same commit added the lead architect's
   interpretation, which the owner did not say: "This is the default look and the flagship demo's
   style target; the lighting bar above stays the technical bar. Style is data (palettes,
   grading, material parameters, procedural rules), so other looks stay possible."
   The owner's flagship-scope message of 01:10:56Z (quoted in ADR 0024's Context) asks for the
   sandbox "in our own visual identity"; the originality guardrail below applies it.
2. **01:23:28Z.** The owner (verbatim, including the stray quotation mark):

   > Drop Elden Ring; Tiny Glade-style is the only art direction; keep the lighting tech
   > requirements." The main agent can then update AGENTS.md and fold it into ADR 0023

   Recorded in **895bf5f** (01:24:12) as "Tiny Glade-style is the **only** art direction … The
   earlier "Elden-Ring-class" reference is dropped; the lighting technology requirements above
   are kept unchanged … but no other look is a goal." The Graphics line became "lighting and
   atmosphere technology: fully dynamic GI; realistic weather, clouds and volumetrics; optional
   cinematic path tracing … The look comes from the art direction below."
3. **01:24:35Z.** The owner:

   > miniature-diorama look - but I should still be able to walk through it and explore the city
   > in 3rd person

   Recorded in **463917c** (01:24:56) as "'Miniature diorama' describes the look, not the scale …
   the world is built at human scale and must be walkable and explorable in third person,
   including through a city …; diorama cues such as tilt-shift depth of field belong to the
   overhead views." The tilt-shift clause is agents' wording; owner item 5 (below) narrows it to
   the overhead builder view. Revision 3's integration commit `f734640` changed the clause to "the
   overhead builder view only (item 5 below)", but its merge with f60297e (`99acceb`) kept "the
   overhead views"; f60297e's bullet (item 8) states the builder-only rule.
4. **01:25:34Z (the reversal).** The owner:

   > Actually, I take it back. We still want Elden Ring reference as the world. With castles and
   > amazing landscapes

   Recorded in **ffdd4b8** (01:26:12), whose commit message paraphrases it. AGENTS.md §1 then had
   four bullets: **Look** (Tiny Glade-style; style parameters are data for tuning and hot
   reload), **World** (Elden Ring stays the reference for the world: "a vast open world with
   castles and amazing landscapes (grand vistas, ruins, dramatic terrain)"; "the lighting and
   atmosphere technology above is unchanged throughout"), **Scale** (as in 3, adding "across long
   vistas") and **Originality** (both references; "no copied assets, UI, buildings, locations,
   landmarks, characters or visual identity, and no reference screenshots in the repository").
5. **02:28:08Z, the feature list.** The owner: "include all of these in the flagship demo (ADR
   0024) and art direction (ADR 0023), phased into the milestone plan:", followed by 20 items
   (verbatim in ADR 0024 §23.1). The five this ADR mainly homes:

   > 1. Lighting and atmosphere: golden-hour sun with soft bounce light; light shafts with dust
   > motes; cloud shadows; a time-of-day control.
   > 2. Vistas: aerial perspective and haze; castle silhouettes on cliffs; long view distance
   > with no visible LOD pop-in.
   > 3. Materials: per-voxel colour variation; soft worn edges; moss and wetness; soot after fire;
   > rubble that greens over time.
   > 4. Living world: wind in grass and trees; smoke, water, birds, pollen.
   > 5. Art direction as data: per-region palettes and grading; tilt-shift only in the overhead
   > builder view.

   (Quoted lines are wrapped here; each item is one line in the original.) Item 20 ends "plus the
   owner's review on the RTX 4080 as the final judge." After the list: "The builder should feel
   like tiny glade. If you need to, watch and parse the video on steam page or youtube.
   https://www.youtube.com/watch?v=YH6xfesGurc. Get ideas for sfx from the video". Recorded in
   AGENTS.md by **cfd54ad** (02:31:13). §21 lists every sub-feature this ADR homes or
   cross-references; ADR 0024 §23.2 maps all of them.
6. **02:35:18Z.** The owner:

   > https://www.youtube.com/watch?v=JYEiXxkCae0 here's a smaller video for the flagship demo

   The owner uploaded a copy of it at 02:43:28Z, which R-TB and R-TA (below) studied. The longer
   video (YH6xfesGurc), whose fetch the owner invited in item 5, was not fetched: YouTube's bot
   check refused this container (Open items 9).
7. **07:16:42Z.** The owner sent four images with the message "here are reference images for art
   direction for flagship demo. Shaders and colors. And if possible the fidelity of trees and
   models". Studied as R-OI (below); never committed.
8. **07:52:48Z.** The owner:

   > eye-level blur is fine, keep it subtle

   Recorded in **f60297e** (07:53:36) as the "Depth of field at eye level" bullet: "A subtle depth
   of field with an untilted focal plane is allowed in eye-level views; tilt-shift stays in the
   overhead builder view only (item 5 below)." Applied in §5.

AGENTS.md §1 as it stands since `99acceb` (f60297e merged with `f734640`), read with the owner's
words above, governs. AGENTS.md's "no other look is a goal" (895bf5f, recording instruction 2) was
not kept by ffdd4b8, and the lead's "other looks stay possible" (4b07eb8) was removed by 895bf5f.
cfd54ad added the feature list and f60297e the eye-level depth-of-field bullet; f734640's
amendments, as merged, add only cross-references and the traceability note.

### The lead architect's interpretation (proposed; the owner can overrule any point)

1. **Three axes, one engine.**
   - **Look** = Tiny Glade-*style*: the transferable principles of §2, not Tiny Glade's identity.
   - **World** = the Elden Ring *structure and scale*: a seamless open world of regions, large
     explorable structures, small sites, ruins, landmarks and dramatic terrain. Not its mood
     (menace, desaturated grade, emptiness), places or identity.
   - **Technology** = AGENTS.md §1 Graphics, unchanged: fully dynamic GI, realistic weather,
     clouds and volumetrics, optional path tracing. The look is built on it as data and content.
2. **How look and world combine: by scale band** [INF R-WR §2.2]. The look governs the hand
   (0.02–1 m) and body (1–5 m) scales; the world reference governs castle and district
   (50–500 m) and landscape (0.5–20+ km) scales; both meet at building scale (5–50 m). Golden hour
   and picturesque ruins are where the two meet (§12).
3. **"Diorama" is a look, never a scale.** Everything is built at human scale. Miniature cues
   (tilt-shift depth of field, high oblique views) belong to the overhead builder view only (§5;
   owner item 5).
4. **Style as data serves tuning and hot reload.** We build and test one default look. Other
   looks are not a goal. Within physically based light transport and parametric grading they
   need only data; a look that needs non-physical light (§6 item 2) or an image LUT (§18) would
   need a new ADR.
5. **Performance > Destruction > everything else** still holds. No look or world feature
   weakens a performance or destruction criterion; where they compete, §16 names the benchmark
   that decides and the content adapts.
6. **Taste is judged by the owner, not by agents.** As rule 9 does for audio, the look gets
   objective automated checks plus an owner review of committed renders and a live run (§3, §17).

### Originality guardrail (applies to both references)

We derive general, transferable principles in words, checked against sources. We do not copy
either game's assets, UI, specific buildings, locations, map layouts, landmarks, characters,
creatures, items, lore, names, logos or exact visual identity (Tiny Glade's palette, UI and
building kit; Elden Ring's gold-and-grey grade and world-tree signature). No screenshot or video
frame of either game is ever committed to the repository, used as a golden image or compared
pixel by pixel. Our checks compare distribution statistics of *our own* renders only (§3). Castle
forms come from real-world castle typology and landforms from real geology (§12). Our own
identity comes from what neither reference has [INF R-WR §2.7]: a voxel-native, destructible,
simulated world where breaks stay visible, weather back and rubble persists (§11). The video
studies (R-VB, R-VS, R-VX, R-TB, R-TA) follow the same rule: their derived media (frames, sheets,
crops, audio, decoded arrays) are never committed, only measured statistics and principles; an
agent cannot hear, so the sound studies report objective properties only (AGENTS.md rule 9).

### Research inputs and their tags

Eight research notes were written for this ADR and ADR 0024 on 2026-12-16 in the lead's scratch
space. The integration commit put them under `docs/research/art/` and their scripts and text
outputs under `docs/research/prototypes/` (`art-stats`, `art-video`), without images, frames or
audio (§20, A24). Frame counts convert to time at each source's own rate: Steam trailers 60 fps,
store clips 20 fps, the timelapse 30 fps. Where an independent check corrected a study, the
corrected value is used.

A ninth note, R-OI, was written for revision 4 from the four reference images the owner sent on
2026-12-16 ("here are reference images for art direction for flagship demo. Shaders and colors. And
if possible the fidelity of trees and models"). It is committed as
`docs/research/art/owner-reference-images.md`, with the study reports' text, scripts and numeric
outputs under `docs/research/prototypes/art-refimg/`. The four images, and every crop, mask, overlay
or other image derived from them, are never committed (AGENTS.md §1); only renders of our own
generated geometry may be, each with provenance. R-OI's numbers describe re-encoded video frames, so
they set advisory values only, like R-VA's, with one exception: the eye-level DoF ceiling of 0.003
of the screen height (§5, AD-1 (iii-b)) comes from R-OI's near-field blur and binds until the
owner answers Open items 12 and a new revision changes it.

| Tag | Note | Content | Evidence rules |
|---|---|---|---|
| R-VA | `visual-analysis.md` (869 lines) | Measured statistics of the 9 Steam store screenshots S1–S9 (build v1.7.9, 2024; curated, possibly graded JPEGs; display-referred) with `stats.py` (SHA-256 `c0b5f6a5…3d32fe`) → `stats.json` (SHA-256 `d1048088…a1225`; the hashes of the files that produced its numbers: the committed files are trimmed under ruling R-F12, `docs/research/prototypes/art-stats/README.md`); form, material and element-size analysis; mapping to 2.5 cm voxels | [MEAS R-VA] = computed by `stats.py`; [OBS R-VA] = visible in a screenshot; [INF R-VA] = inference |
| R-TQ | `techniques.md` (776 lines) | Tiny Glade's techniques from 116 developer Steam posts, the store page, 17 80.lv articles and two developer repositories | [READ R-TQ] = a developer-authored primary statement quoted with URL; [INF R-TQ] = inference |
| R-WR | `world-reference.md` (883 lines) | Elden Ring's world design (via Wikipedia and its citations), aesthetic frameworks, scale bands, coexistence rules, engine implications and derived vista numbers | [READ R-WR] = read from a source with URL; [INF R-WR] = inference; [DERIVED R-WR] = arithmetic shown there |
| R-VB | `video-builder.md` | Frame study of the two Steam trailers (60 fps): placement, removal and UI motion, camera, time of day | [MEAS R-VB] = computed by its scripts on compressed video; one shot's speed-up cannot be determined |
| R-VS | `video-audio.md` | Sound study of the same trailers: onsets, durations, centroids, decays, rates; objective properties only | [MEAS R-VS]; [READ R-VS] = read from its spectrograms or listings |
| R-VX | `video-store-clips.md` | Frame study of the store page's short clips (20 fps), with an independent check whose corrections it records | [MEAS R-VX] (checked values where the check corrected them) |
| R-TB | `timelapse-build.md` | Frame study of the owner's shorter video (YouTube JYEiXxkCae0, 30 fps, 798 s): build order, detail rules, proportions in door heights (DH), palette by phase, camera; with an independent check (rows K1–K11) | [MEAS R-TB Kn] = a checked row; [MEAS R-TB Dn] = detail rule n; [READ R-TB] = seen in its frames, not counted |
| R-TA | `timelapse-audio.md` | Sound study of the same video, with an independent check (rows K1–K14) | [MEAS R-TA Kn]; [INFERENCE R-TA] = stated as inference there |
| R-OI | `owner-reference-images.md` | The owner's four reference images of 2026-12-16 (ref1 to ref4; video frames, with YouTube player controls visible in ref4: re-encoded, chroma-subsampled, display-referred, unknown grading, possibly rescaled; no image's source was stated; SHA-256 in the note; never committed): colour and shading with R-VA's `stats.py` unchanged, depth of field by edge-spread fits, form and element sizes at a 2.1 m door (§13), and a voxel prototype of trees, a roof and a wall at 2.5 cm (bytes, LOD, silhouettes); two independent checks (CC-1 to CC-15, CF-1 to CF-12) whose corrected values it uses | [MEAS R-OI] = computed by a script named there; [OBS R-OI] = a visual observation naming the image; a region x0,y0,x1,y1 only on our own renders (ruling R-F12); [INF R-OI] = inference; [DERIVED R-OI] = arithmetic shown there; [ASSUMPTION R-OI] = with how to check it |

Other tags follow the ADR README. `[DERIVED ADR 0023]` marks arithmetic done here or by the
committed calculation scripts `package_calc.py`, `critic_calc.py` and `look_calc.py`
(`docs/research/prototypes/art-stats/`, Verification); `[MEAS ADR 0023]` marks a check script run
here (command given); `[ALLOC ADR 0023]` marks a number checks are judged against, not a
prediction; `[ASSUMPTION ADR 0023]` marks an assumption to be checked by the experiment named
with it. No number in this ADR is a benchmark result. Reference statistics are of another game's
curated screenshots or compressed videos; they set *advisory* bands only (§3).

**One correction to R-VA.** R-VA §3.3 gives the dominant hue family as "80–99 %" of chromatic
pixels per frame. Recomputed here from `stats.json` as the best 90° window (three adjacent 30°
OKLCh hue bins, max over the 12 rotations, share of chromatic pixels with C ≥ 0.03): S1 0.600
(winter, bimodal), S2 0.875, S3 0.959, S8 0.797, S6 (dusk) 0.935, S4 0.974, S5 0.995, S9 0.958
[DERIVED ADR 0023 from MEAS R-VA]. So S1 and S8 fall below R-VA's 80 %, and this ADR uses the
per-shot values. S7 (filter thumbnails) has no histogram. Every shot's `clip_white` is 0.0. The
command is in Verification (Checks run).

### What the repository already plans (facts this ADR builds on)

- **Rendering (ADR 0011, D15–D17):** trace-first compute frame P0–P7 on wgpu; P5 TAAU; P6
  particles, water surface and smoke; P7 post (AgX) and UI. GPU work is cosmetic only (D1, D23).
- **Lighting (ADR 0014, D24–D26):** VSRC GI on every tier; GPU sun depth map plus traced near
  shadow rays (O8); Hillaire LUT sky and aerial perspective; Nubis-style clouds; froxel fog fed
  by height-fog layers, local volumes and simulation smoke; AgX with histogram exposure and
  energy-conserving bloom. Weather state is "a deterministic simulation output" (ARCHITECTURE §1
  G-G6, from 04 §6.7); `gameplay_light_level` is computed on the CPU from simulation data (ADR 0014
  §9). **No document in `docs/` mentions depth of field** (grep, 2026-12-16).
- **Voxels (ADR 0005, ADR 0020):** 2.5 cm voxels, B8P 8³ bricks (20 cm), LOD k voxel =
  2.5·2ᵏ cm. LOD rule: a parent is occupied iff ≥ 2 of 8 children are; material is the majority,
  ties to the smallest `MaterialId` (render-only). O7 smoothing: interim normals from the
  occupancy gradient; 02 N4 trilinear surface only if B-SMOOTH shows FLIP improves ≥ 15% at
  ≤ 10% more steps (M5); the `has_sdf` header bit is reserved for 01 N4's SDF residual plane.
- **Materials (ARCHITECTURE §5.4):** a 32 B render record with every byte used; per-voxel
  variation `pcg3d(world_voxel_xyz ^ material_seed)`; weathering {moss, dirt, edge_wear, rust,
  fresh_tint, fresh_tau_log2}; `PhysMaterial.pattern` ∈ {Voronoi, GlassRadial, Splinter, Ductile,
  Crumble}; per-pair e(v) shared by physics and audio (gate G-EV). `MaterialId`s are persisted
  in B8P palettes, chunk blobs, ledger keys and journaled `EditOp`s; the schema-migration rule is
  TODO. The schema is a contract frozen at the end of M1.
- **Generation (ADR 0009):** a pure integer chunk-local generator; seed + `gen_hash` + world
  plan + journal (ADR 0017). Coarse levels are generated directly, 5.5–8.7× cheaper per level
  [MEAS r05]; LOD0 runs at 318–347 m²/s per core against B-STR-2's 550 m²/s rule, and a LOW sprint
  needs 35–39 core-ms against an 8 core-ms target [EST c-skep H2] (O3).
- **Water (ADR 0013):** no water rendering until O12 is decided (B-MM-1, M4).
- **Budgets (ARCHITECTURE §8.1, §8.3):** "Lighting, atmosphere, post" 3.6 / 5.1 / 5.4 / 3.0 ms
  (LOW / MID / HIGH / HIGH-120); frame reserves 1.8 / 0.6 / 0.9 / −0.05 ms. ME-3: ≤ 3.0 B per
  surface voxel and ≤ 16 B per column. World VRAM pools 0.60 / 1.60 / 5.0 GB, of which 10% is
  reserved for destruction growth (ARCHITECTURE §8.3; ADR 0006 §4).
- **The flagship (ADR 0024, in preparation and revised in parallel):** a new L1 crate `vx-build`
  owns design records, derived features (doors, roofs, supports, junctions), masonry layout,
  realisation and `build_rules_hash`; every bed joint lies in a voxel layer with y ≡ 7 (mod 8)
  and the course pitch is a multiple of 8 voxels (20 cm); mortar is its own material; a `Masonry`
  value of `PhysMaterial.pattern` is added before the M1 freeze, and a masonry ADR specifies its
  semantics before M4's fracture work (revision 1 of ADR 0024 named the M4b ADR for this);
  vx-struct implements them at M4.
  New milestones M3b (playable building prototype, direct sun only) and M4b (explorable
  destructible sandbox); M9 redefined, with world castles, ruins and the city realised through
  vx-build by vx-gen; owner runs from `tools/owner/<milestone>/`, the iGPU run optional;
  character data (default height 1.8 m) sizes doors, paths and stairs; owner playtests SB-16,
  SB-17 and SB-19 (the last includes this ADR's final look review, AD-8, and its originality
  review, AD-7 (iii)).
  ADR 0024's revision 3, written in parallel with this one, also has the world-plan build
  certify every planned structure offline (its §3), allows tilt-shift in the builder view only
  (its §3, §13), applies this ADR's amendments before its own (§20), lists the M1 freeze items
  F1–F8 (its §22) and holds the canonical sub-feature table (its §23.2).
- **Epochs (ADR 0021, revision 7, in force for M1):** later parts enter the record only by an ADR
  0021 revision before the M1 freeze or a superseding ADR after it (its §3); weather is a
  later-wins part iff the simulation computes it from simulation state or reads it (its §3);
  α in §7.3 "comes from presentation's own clock, which never reaches the simulation". Revision 7
  answered requests AR-01 to AR-05 (§20.1 item 19): it reserves the tags of the environment part
  (`0x45`) and the attribute-plane part (`0x50`) and `BuildFx`'s `EventKind` (0x0100), and states
  that α is the presentation clock (§7.3).
- **Owner's machine (AGENTS.md §3):** Windows 11, RTX 4080 16 GB (between the MID and HIGH
  reference cards), Intel UHD iGPU (a LOW-class "recent iGPU"), i7-13700K, 32 GB. Not a tier
  reference machine. The owner builds from source; agents prepare scripts and checklists.
- **Lavapipe** here runs GPU code for correctness only; its timings are never GPU results.

## Options considered

1. **How the look is specified and checked.**
   (a) An adjective ("cozy") plus human review only: no regression protection, nothing an agent
   can test. (b) Pixel or golden matching against reference screenshots: copyright and the
   originality guardrail forbid it, and it would copy identity rather than principles.
   (c) Transferable principles with evidence, objective gates and advisory statistic bands on
   *our own* renders, plus an owner review. **Chosen: (c).** It mirrors rule 9 for audio, which
   pairs objective checks with listening by humans.
2. **How look and world combine.** (a) A diorama-scale world (small, bounded plots): contradicts
   instruction 3 and the world reference. (b) The look governs every scale: tilt-shift and
   oversizing at vista scale shrink the world, which is the opposite of grandeur (miniature
   faking makes scenes read "miniature and toy-like" [READ R-WR, W-MF]).
   (c) Scale bands with per-camera presets. **Chosen: (c).**
3. **Where style lives.** (a) Hard-coded shader constants: no hot reload. (b) Authored LUT images
   like Tiny Glade's photo filters [READ R-TQ, TG-261008]: authored assets, against G-G3's
   spirit. (c) Parameters in reflected records, baked at load (a LUT computed from parameters is
   not an asset). **Chosen: (c).**
4. **Per-piece colour variation.** (a) Per-voxel noise only: reads as noise, not as pieces
   ("Noise … is quite tiring as our brain simply can not find any pattern" [READ R-TQ, OP-2018]).
   (b) Tint variants as `MaterialId`s chosen per stone by the building rules. (c) Textures:
   excluded by G-G3. **Chosen: (b),** bounded by ME-3 through content rules (§7).
5. **Grass and leaves thinner than a voxel.** (a) A traced procedural shell layer. (b) Instanced
   procedural geometry. (c) Voxel ground cover with shading only. **Not decided:** new open
   question O14, interim (c), decided by B-VEG (§9).
6. **Depth of field.** (a) None: loses the builder view's diorama cue. (b) Always tilt-shift: breaks
   eye level and vistas (instruction 3). (c) Per-camera presets with tilt-shift in the overhead
   builder view only (owner item 5). **Chosen: (c).** After revision 3 the owner allowed a subtle
   untilted depth of field at eye level ("eye-level blur is fine, keep it subtle"); (c)'s per-camera
   presets hold it (§5).
7. **Vistas beyond 2.2 km.** (a) More clipmap rings, a per-tier `LodPolicy` value. (b) A
   non-voxel horizon impostor: conflicts with G-G2 and with dynamic edits and time of day.
   (c) No vistas: contradicts the world reference. **Chosen: (a),** count set by the rule of §12
   item 8.
8. **Thin finishes at coarse LOD** (Tiny Glade calls bricks showing through plaster at distance
   "brickitis" [READ R-TQ, TG-260923]). (a) Keep the majority rule and order `MaterialId`s so
   that its tie rule favours finishes and disfavours joint fillers: a content rule with no
   runtime cost, checked here (§8). (b) An exposed-material-preferring LOD rule: a contract change
   after the M1 freeze. **Chosen: (a) now;** B-LOD-MAT decides whether (b) is worth it (§8).

## Decision

### 1. Three axes, scale bands and terms

The interpretation above is adopted. What each reference governs, by scale [INF R-WR §2.2]:

| Scale band | Typical content | Governs | Consequence |
|---|---|---|---|
| Hand, 0.02–1 m | stones, tiles, planks, lanterns, flowers | look | §2 P5–P8; element sizes §4 |
| Body, 1–5 m | doors, stairs, streets, rooms | look, at human scale | functional sizes from ADR 0024's character data (§13) |
| Building, 5–50 m | houses, towers, walls | both | building rules (§7, §12, §13) |
| Castle and district, 50–500 m | castles, walled towns, ruin fields | world | real castle typology; landmarks (§12) |
| Landscape, 0.5–20+ km | ridges, gorges, plateaus, lakes, sky | world | vista rings, aerial perspective, weather (§6, §12) |

Terms used below:

- **Default look:** the set of presets (§14) the engine ships and the flagship uses.
- **Preset:** a named record of presentation style parameters (grade, DoF, exposure, fog, cloud
  and sky display, and the time-of-day keyframe curves that map the simulated sun elevation and
  weather to them). A preset never holds simulation state: time of day, weather and season are
  simulation state; a preset only maps them to appearance (§14).
- **Neutral record:** a fixed record, versioned with the GX-2 goldens and referenced by no
  default-look preset: identity look transform; DoF off; sharpening 0 and TAAU sharpness at the
  TAAU's own default; ADR 0014's histogram exposure with zero compensation and with the exposure
  target and adaptation speed stored in the record; the physical sun
  (0.53° across [READ R-VA §2.1]); bloom strength and the sky, cloud, fog, smoke and emitter
  display parameters at the values stored in the record, display scales 1. Correctness tests and
  every FLIP-based decision run with it (§3, AD-2). Changing the record is a golden change under
  GX-2's rule.
- **SC-ART-n:** the reference scenes of §Verification, made by our own generators and building
  rules.
- **CONTENT / ENGINE** in §15: data and rules vs engine code or schema.
- **Owner item n:** item n of the owner's feature list of 02:28:08Z (verbatim in ADR 0024
  §23.1). **Sub-feature ids** (1a, 3d, …) are the rows of ADR 0024 §23.2's traceability table;
  §21 lists those homed or cross-referenced here. "Home of 1a" marks the one section that decides
  a sub-feature; the other ADR only cross-references it.
- **HP-1 to HP-10:** ADR 0024 §17.1's hero paths (`HeroPath` records). **OP-1:** the MID preset at
  2560 × 1440 output and 60 Hz on the owner's RTX 4080, the preset HM-7 measures (ADR 0024 §17);
  it is not a tier.
- **M4b+** is ADR 0024's non-gating feature track (its §18): it has no exit gate of its own, and
  no milestone before M9 waits for it; each of its items' checks gate at M9 (gate 6). The
  engine-side first cuts of 1f, 3b, 3c and 15a are M5 scope, not track items (ADR 0024 §22).
  **RV-1** is an owner review point after M4b and M5, not a milestone.

#### 1.1 State classes and the presentation time base

Every look feature belongs to one class:

- **S, simulation state:** in `vx-sim`, `vx-world` or `vx-fields`; hashed in a lane; journaled or
  derived from journaled inputs; checkpointed (ADR 0017). Changes only through Commands or the
  tick. Examples: `SunState` (time of day, day rate), `WeatherState` (regional coverage, rain,
  wind, humidity), the soot, age, wetness and wear planes (§7.1), fire, char conversions.
- **D, deterministic function of S:** computed on demand, never stored. The CPU computes it with
  dmath or fixed point when the simulation reads it; the GPU may evaluate it in f32 for display
  only (Class F). Examples: wetness beyond the simulation window, the greening weight from age,
  the cloud coverage scalar, a lantern's lit state (§6 item 11).
- **P, presentation:** GPU or render thread only, never read by the simulation (ADR 0002 D1).
  Examples: sway, motes, pollen, birds, puffs, debris of building and removal, grade, DoF.

**Presentation time** is t = (N − 1 + α)/60 s, between epochs E(N−1) and E(N), where α is ADR
0021 §7.3's interpolation factor, which comes from presentation's own clock and never reaches the
simulation; this ADR adds no clock (ADR 0021 §7.3 states that α is this t's clock: revision 7,
AR-05). Every animated or stochastic presentation effect is a function of t and of stable ids
(element, unit, cell, event), never of the frame index or the wall clock. Photo mode freezes t.

- A capture at a given t is reproducible in a live run and in a replay **when the presentation
  schedule is identical** (same start frame and the same α sequence). TAAU history makes pixels
  depend on that whole schedule, so slow-motion captures are not pixel-comparable to live ones.
- Durations of presentation effects (settles, pops, fades, nudges, swoops, debris life) are
  stated in milliseconds or ticks, never in frames.

### 2. Style specification: transferable principles

Thirteen principles define the default look. Each has evidence, an engine expression, an
objective check where one is honest, and the part only a human can judge. Source keys
(TG-…, OP-…, W-…) resolve to URLs in §Sources. Statistics are display-referred values of
another game's curated screenshots [MEAS R-VA]; ranges are the measured extremes rounded outward
(§3.4) and set advisory bands, not targets to match.

| # | Principle | Evidence | Engine expression | Objective check | Only a human can judge |
|---|---|---|---|---|---|
| P1 | **Soft, forgiving light.** Shade keeps much of the lit luminance; no crushed blacks; no clipped whites; soft penumbrae that harden at contact; an intentionally soft image | Clear-day luma p1 26–43, p99 203–232; clipped white 0.0 in every shot; same-material shade ÷ lit 0.21–0.76; penumbra widens away from contact (one caster in S3: five edges 5–6 px, the farthest 10 px), edge lit:shadow 2.2–3.1 [MEAS R-VA]. "Tiny Glade's visual presentation is intentionally soft"; sharpening "disabled by default" [READ R-TQ, TG-240918] | VSRC GI and sky (ADR 0014); sun angular radius as a style parameter (§6); AgX plus look transform; TAAU tuned soft; sharpening 0 | AD-1 (i), (ii); AD-2 contact hardening; AD-6 luma, shade ÷ lit bands | whether the light feels gentle and inviting |
| P2 | **One lighting model at every time of day.** No per-preset lighting hacks | The developers replaced per-object lighting that worked "in a single lighting situation, such as noon" with unified lighting [READ R-TQ, TG-230102], then ray-traced GI so "all times of day are consistent" [READ R-TQ, TG-230824] | ADR 0014's one algorithm per feature (D18); time of day is simulated sun state, mapped to sky and sun parameters, never a separate lighting setup | AD-2 at every time-of-day keyframe of the default look | — |
| P3 | **Warm key, ambient-coloured fill; night as one cool wash with warm lights** | Clear-day lit tercile 0.034–0.065 more yellow (OKLab b) than the shadow tercile, a proxy that "confounds dark albedo with shadow" [READ R-VA §3.0]; shadows drift to the local ambient colour (green glade, warm autumn, blue only in winter); in the owner's four reference frames no shadow turns visibly blue, the winter frame included, and only one grass shade drifts 22–30° cooler, in a blue-green scene [MEAS R-OI §3.1]; dusk and night share one hue (best 90° window 0.93–1.00) with small warm emitters [MEAS R-VA; DERIVED ADR 0023] | GI colour bleeding; sky; time-of-day keyframe curves as data; emitter bricks (04 N7) | AD-6 flags: same-material sun-visible minus sun-occluded b; night hue window | the mood of each keyframe |
| P4 | **Low chroma, one hue family per scene, few small accents, creamy highlights** | Clear-day median OKLCh chroma 0.022–0.049, p99 0.088–0.129; best 90° hue window 0.79–0.96 on non-winter day shots [MEAS R-VA; DERIVED ADR 0023] | Albedo tables (content); look-transform saturation; AgX highlight desaturation | AD-6 chroma and hue-window bands; `material_lint` albedo range; AD-7 (iv) palette provenance | the palette itself, which must be our own (AD-7) |
| P5 | **Hand-sized, countable, touchable pieces.** Every stone, tile and plank is its own realised piece with its own variation, readable at ≥ about 8 px | "A big part of Tiny Glade's charm is how touchable everything looks. Thus, in the end, each wooden plank is its own little piece" [READ R-TQ, TG-260711]; "assemble every brick, pebble and plank" [READ R-TQ, TG-STORE]; ≥ ~8 px, 6–7 courses per door [INF R-VA] | `vx-build` masonry, roof and timber rules (ADR 0024); tint variants (§7); element sizes (§4); builder camera presets (§4, §5) | AD-4; readability arithmetic sets the builder presets (§4) | whether pieces read as hand-made |
| P6 | **Imperfection at the piece scale, order at the building scale.** Variation is structured (per stone, per course, per wall); per-voxel colour variation (owner item 3) is layered on it and never replaces it | "a slightest offset from the stereotype … will result in a model looking artificial" [READ R-TQ, OP-2016]; "Noise … is quite tiring"; "supplying engaging dependencies on every scale" [READ R-TQ, OP-2018]; fine ÷ global contrast 0.12–0.25, mid ÷ fine 1.67–2.53 [MEAS R-VA] | Per-piece jitter of size, offset, protrusion and tint (rotation jitter 0 until O7, §7); low-amplitude per-voxel `albedo_var` | AD-6 contrast bands | whether variation reads as crafted rather than random |
| P7 | **Rounded, chunky, slightly oversized forms; few thin or sharp silhouettes** | Bevels ≈ 2–4 cm; roof tiles ≈ 1.5–2.5× real size; risers chunky [INF R-VA §4] | O7 smoothing (§8); tiles and planks ≥ 2 voxels thick; `MaterialId` bands and order (§8); no sub-2-voxel decorative elements in the default kit (§8) | AD-4; B-SMOOTH style scenes (§8) | whether stair-stepping is visible or objectionable |
| P8 | **Nature wraps the architecture.** Moss, ivy, flowers at wall bases, snow on ledges, trees enclosing; no hard seams between built and natural | Ivy grows on buildings and a flowery variant avoids windows [READ R-TQ, TG-230802]; elements must "look cohesive"; glue systems add brackets and merlons [READ R-TQ, TG-240130] | `weathering.moss`; vegetation (O14, §9); static snow (§10); building-rule glue (ADR 0024) | — | whether it feels grown-in |
| P9 | **Life without threat; light as invitation** | "Ivy envelops your buildings, sheep waddle through your paths, and fireflies light up the night" [READ R-TQ, TG-STORE]; warm windows across a valley read as inhabited [INF R-WR §2.4 rule 7] | Emitters; P6 cosmetic particles (chimney smoke, fireflies); characters (G-M2) | — | whether the world feels safe and inhabited |
| P10 | **Miniature cues only in the overhead builder view; deep focus and aerial perspective in vistas** | Tilt-shift photo mode makes "everything look suuuuper tiny" [READ R-TQ, TG-240530, TG-240602]; DoF exists [READ R-TQ, TG-250729]; blur makes scenes read "miniature and toy-like" [READ R-WR, W-MF]; strong blur in the reference is a photo-mode feature: frame-edge sharpness 0.15–0.30 of the focal band in the photo-mode or no-UI shots S1, S5, S8, 0.56–0.74 in the build-mode shots S2, S3 [MEAS R-VA] | DoF presets per camera, tilt-shift in the builder view only (§5; owner item 5), a subtle untilted DoF at eye level (§5; the owner's ruling of 2026-12-16); Hillaire aerial perspective | AD-1 (iii), (iv); AD-12; AD-6 builder edge-sharpness bands | whether the builder view feels like a model and the vista feels vast |
| P11 | **Mood as data:** grade, fog, cloud display and time-of-day curves; region palettes | Continuous time of day with sun-angle sliders [READ R-TQ, TG-240827]; fog density, height and ground controls; snow control [READ R-TQ, TG-260923]; camera filters and brightness, contrast, saturation [READ R-TQ, TG-240913, TG-250729] | Reflected preset records; hot reload (§14); time of day, weather and season through journaled commands (§14) | AD-3 | which presets to ship |
| P12 | **Grandeur from size contrast and atmosphere, not harshness.** Prospect paired with refuge; framed vistas; layered aerial perspective; landmarks on prominences; picturesque ruins | Appleton's prospect–refuge (W-APP); repoussoir (W-REP); picturesque (W-PIC); sublime and beautiful (W-SUB); landmarks (W-LYN); aerial perspective (W-AP) [READ R-WR]; Elden Ring's open world of main areas and conjoined explorable structures (W-ER) [READ R-WR] | World plan, castle typology and landforms (§12); W-VISTA rings; froxel and height fog | landmark pixel arithmetic (§12); W-VISTA ray counts | grandeur; composition of vistas |
| P13 | **Destruction inherits the look.** Breaks expose fresh material that weathers back; masonry fails at its joints; rubble persists and is overgrown with time | Ours: no Tiny Glade source describes destruction, debris or rubble [READ R-TQ §6]; fracture freshness (04 N6); picturesque ruins as the bridge [INF R-WR §2.4 rule 5] | `weathering.fresh_tint`, `fresh_tau_log2`; the `Masonry` pattern (ADR 0024; §11); granular dust; stone clusters (§11) | PH-1 ledger on masonry fracture (§11) | whether ruins and rubble still look cozy (SC-ART-7) |

#### 2.1 Look in motion: principles LP-1 to LP-7

Measured on the Steam trailers [MEAS R-VB], the store clips [MEAS R-VX] and the timelapse
[MEAS R-TB]. They are principles and ranges, not curves: our curves come from our own models
(ADR 0024 §2.1), with default values that differ from the measured samples (C29). Behaviour the
references do not show is our own design and is labelled so; it still keeps the measured
constraints: the result is readable on the frame the edit commits, input is never locked, and
structure never overshoots. Home of the look side of 0a (builder feel) and of 6a and 6b
(placement), whose mechanics are ADR 0024 §2.1 and §8.

| Id | Principle | Evidence |
|---|---|---|
| LP-1 | Structure arrives without bounce; only vegetation and UI may overshoot | tree canopy one overshoot of about 11 % of its half-extent, peak about 18 frames (300 ms at 60 fps) after it appears, settled about 26 frames (433 ms); UI pops about 25 %; stone and timber none [MEAS R-VB]; store-clip swatches peak at 1.36–1.39× their settled diameter 1–2 frames (50–100 ms at 20 fps) after onset; building silhouettes, windows and roofs move ≤ 1 px with no overshoot [MEAS R-VX] |
| LP-2 | Restraint: while building the camera is almost still; the motion of the built thing is the feedback | median frame difference 0.1–0.6 while building against 4–7 in camera flights; no shake, no commit flash [MEAS R-VB] |
| LP-3 | The world is always gently alive | wind moves grass and trees in every frame; chimney smoke and drifting night particles seen; birds not identified (absence not established) [MEAS R-VB]; about one smoking chimney per house unit, by day and night [MEAS R-TB D3, K8] |
| LP-4 | Time of day is something to play with, and night stays readable | one shot sweeps golden hour to night in about 18 s of trailer time (speed-up unknown); night mean luma about 65 against 133 by day (ratio 0.49 [DERIVED ADR 0023]); windows light one by one over about 1.7 s [MEAS R-VB]; the timelapse's lanterns stay unlit at dusk and are lit from about 692 s [MEAS R-TB D2, K9] |
| LP-5 | Overhead views use defocus as a diorama cue | strong background defocus in high trailer views, radius not measured [MEAS R-VB]; mild DoF in the store stills' build mode, strong in their photo-mode shots [MEAS R-VA]; the timelapse's band profile is sharp in the middle and soft at top and bottom, but its edge ratio depends on the measure (0.37–0.42 or 0.07–0.10) [MEAS R-TB K10]. The evidence conflicts; the first full AD-8 review (M5 exit) sets the builder default (§5, C33) |
| LP-6 | Removal reads as instant; any debris is secondary | erasing removes geometry in one frame with no debris [MEAS R-VB]; our material debris (§11 item 6) is our own design and never hides the result |
| LP-7 | Atmosphere features the references do not show are ours to design | no moving cloud shadow in the one trailer shot checked; no shafts or motes identified [MEAS R-VB]; no weather or season change in the timelapse [MEAS R-TB] |

### 3. Objective checks and what only the owner judges

#### 3.1 Three kinds of check

1. **Invariant gates** (AD-1 to AD-5, AD-9 to AD-14, GX-12 to GX-16, ME-6): pass or fail in CI,
   decided by agents (Here = Y). They encode correctness, our own allocations and the owner's
   camera rule, never a reference statistic.
2. **Advisory flags and bands** (AD-6): statistics outside the §3.4 bands, and P3's sign flags,
   mark a capture for the owner's review; they never fail a build. The bands come from another
   game's curated screenshots, so failing them would copy, not judge.
3. **Approved-baseline drift** (AD-6): after the owner approves a scene (AD-8), its statistics
   and image become the baseline. A later change beyond the drift tolerance (TODO, set at the
   first full AD-8 review (M5 exit)) flags the scene for re-review. The baseline is our own
   render.

Pixel comparison against any reference-game image is never done.

#### 3.2 Capture protocol

- SC-ART scenes are captured with VXP `render.capture` at 1920×1080 output (the resolution of
  the reference screenshots, so the pixel-scale statistics compare), UI hidden, through the same
  output transform as the swapchain, into 8-bit sRGB PNG via `vx-image`. Every capture uses one
  **capture preset**: 1920×1080 internal and output (TAAU 1:1), with `LodPolicy` and all other
  tier parameters from the MID preset, recorded in the provenance JSON. A change of capture
  preset starts a new baseline; it is not drift.
- Each scene's time of day and weather are set by journaled commands in its scenario (seed plus
  command stream), never by a preset (§14).
- Each capture also writes AOVs: `MaterialId`, emissive flag, sun visibility, the sun-disc mask and
  the CoC radius in pixels (AD-1 (iii), AD-12). AD-1 (ii) excludes sun-disc and emissive pixels.
  Shade ÷ lit ratios and P3's sign flag use exact same-material pairs from the AOVs instead of
  R-VA's tercile proxy, which "confounds dark albedo with shadow" [READ R-VA §3.0]. AD-13 (vi) and
  (vii) also capture `vx-render`'s base-albedo and edge-wear debug views.
- `art_stats` (new, `vx-test`) ports `stats.py`'s definitions to Rust: luma Y′ with Rec.709
  weights on 8-bit values; OKLab and OKLCh (W-OKLAB); chromatic = C ≥ 0.03; 30° hue bins;
  terciles at L p30 and p70; local contrast with box-blur σ ≈ 2.4 and 16.5 px; clipped white =
  minimum channel ≥ 250. Oracle tests: sRGB red → OKLab (0.62796, 0.22486, 0.12585), white →
  (1, 0, 0), synthetic uniform patches with known L, C, hue and luma, and the box-blur σ against
  theory, as R-VA's self-tests do. Captures are deterministic, so `art_stats` output is hashed.
- Captures and their 10 s camera paths run in a nightly lavapipe job, not in
  `cargo test --workspace` (EN-3: ≤ 5 min). Their lavapipe wall time is not measured; it is
  recorded with the first run.
- Provenance JSON next to every PNG: command, commit, seed, preset ids, capture preset, camera,
  time of day, machine, date (AD-7 (i)).

#### 3.3 Criteria AD-1 to AD-14 (ACCEPTANCE §4.11, A6) and GX-12 to GX-16, ME-6 (A26)

| Id | Goal | Metric | LOW | MID | HIGH | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|---|---|
| AD-1 | G-G8 | Invariant image gates on every SC-ART capture of a default-look preset (§3.2): (i) NaN or Inf pixels in the HDR target; (ii) clipped-white share (minimum sRGB channel ≥ 250/255) outside the sun-disc and emissive masks; (iii) circle of confusion (CoC) from the preset's lens parameters, read from the CoC AOV (§3.2): (iii-a) on named subjects: vista presets at depths ≥ 2 m; third-person presets on the character; first-person presets at the depth under the screen centre; builder presets on the object being edited (the pivot); eye-level presets (third and first person, and photo poses entered from them) also on the active tool target, if any; (iii-b) eye-level presets over the whole frame: the CoC radius ÷ screen height and the lens's far asymptote a; (iv) DoF scope: every preset outside the builder view has a focal-plane tilt of 0 (preset data) | all: (i) 0; (ii) ≤ 0.01% [ALLOC ADR 0023; reference 0.0 in every shot, below R-VA's 0.0005% rounding limit, MEAS R-VA]; (iii-a) ≤ 0.5 px on each named subject [ALLOC ADR 0023]; (iii-b) CoC radius ÷ screen height ≤ `dof.eye.coc_max_over_h` everywhere in the frame (default 0.003, never above 0.003) and a ≤ `dof.eye.coc_far_over_h` (default 0.001, never above the frame cap) [ALLOC ADR 0023; the cap from MEAS R-OI §3.2]; (iv) 0 presets | all | all | a | c, l | Y | `art_stats` and preset lint on SC-ART (nightly; M5) | not yet measured |
| AD-2 | G-G1, G-G8 | Style never masks correctness: GX-2 to GX-8, GX-11 (B-SMOOTH, style scenes included), B-LOD-MAT and ADR 0024's sandbox goldens (SB-5, B-GOLD-SB) run with the neutral record (§1); every style parameter that changes light transport (sun angular radius, sky, cloud, fog, emitter colour) is also passed to `render.pathtrace_ref`; on the penumbra fixture, the 10–90% penumbra width grows with occluder distance | all: 0 exemptions; 0 parameters missing from the reference; far ÷ near width > 1 | all | all | a | l | Y | B-L-correctness (M5 gate 1); penumbra fixture (M5) | not yet measured |
| AD-3 | G-G8, G-A5, G-E2 | Style as data: every style parameter (§14) has a `vx-reflect` schema and hot-reloads; a presentation-only style change leaves the simulation state hashes of a DS1 replay unchanged; a building-rule style change changes `build_rules_hash` and a generator style change changes `gen_hash`; time of day, weather and season change only through journaled commands; every style record round-trips through VXP `config.get` / `config.set` | all: 100%; 0 hash changes; 100%; 0 unjournaled changes; 100% | all | all | a | c, l | Y | schema coverage, reload and replay-pair tests (M5); VXP round trip (M7, with `vx-ctl`) | not yet measured |
| AD-4 | G-G8, G-G4 | Realised element sizes on SC-ART-1 to SC-ART-7 and the masonry fixtures: every piece inside its preset's declared ranges (§4); roof tiles and planks ≥ 2 voxels thick, on closed decks and backings; rotation jitter 0 until O7's method is adopted (§7); `MaterialId` bands and every declared covers / separates pair (§8); functional dimensions from ADR 0024's character data; the default builder preset's focal plane inside the tier's LOD0 ring (§4); building proportions outside §13's door-height band are reported, never failed | all: 0 violations | all | all | a | c | Y | vx-build rule lint (M3b); SC-ART (M5) | not yet measured |
| AD-5 | G-G8, G-P5 | ME-3 on the masonry wall and castle fixtures with the default presets, finish, opening and snow cases included (B-REP-MASONRY, §7) | ME-3 unchanged: ≤ 3.0 B per surface voxel; ≤ 16 B per column | same | same | a | c | Y | B-REP-MASONRY (M3b; finish, opening, plank and snow cases when realised, by the M5 exit) | not yet measured |
| AD-6 | G-G8 | Advisory style report on every SC-ART capture: §3.4 bands (screenshot, timelapse phase and canopy-silhouette bands) and §3.4's owner-reference values (printed beside each statistic, never flagged); P3 sign flags: clear day, mean OKLab b of sun-visible minus sun-occluded pixels of the same `MaterialId` (AOVs), averaged over materials with ≥ 1,000 pixels in both sets, flagged if ≤ 0; night, best 90° hue-window share of chromatic pixels (C ≥ 0.03), flagged if < 0.80; drift against the owner-approved baseline. Flagged or drifted captures go to AD-8; nothing fails | 100% of captures reported; flag limits [ALLOC ADR 0023]; drift tolerance **TODO** (set at the first full AD-8 review (M5 exit)) | same | same | a | l | Y (report); the verdict is AD-8's | `art_stats` (nightly; M5) | not yet measured |
| AD-7 | G-G8 | Originality: (i) every image under `docs/art/` has provenance JSON and none is derived from reference material; (ii) a denylist lint for reference proper nouns over material, preset, building-rule, generator and player-facing text data; (iii) owner originality review of every SC-ART render at each AD-8 review, and per release of a region preset, the world castle rules and the building kit (vx-build's masonry, roof, timber and window rules): "Would a player who knows either game recognise a specific place, asset, building, kit piece or screen?"; (iv) palette provenance: every albedo, emission and grade colour of the default presets records its source (a cited measured real-material albedo, or an OKLCh rule); `material_lint` flags, without failing, any default-preset colour within ΔE_OK 0.02 of a reference `dominant_colours` entry (R-VA's store shots and R-OI's four owner reference frames) | (i) 100%, 0 derived; (ii) 0 hits; (iii) "no", recorded; (iv) 100% sourced, flags reviewed in (iii) [ALLOC ADR 0023: ΔE_OK 0.02] | same | same | a; c | c; h | P: (i), (ii), (iv) Y; (iii) N | provenance, denylist and palette lints (M3b); owner review (M5, M9) | not yet measured |
| AD-8 | G-G8 | Owner look review of SC-ART-1 to SC-ART-13 and the hero paths of §17 item 1: committed PNG renders and a live run on the owner's RTX 4080, the final judge (AGENTS.md §1, feature-list item 20); the iGPU run is optional and informative (§17); verdict per scene or path: accept, or revise with notes | all scenes and paths accepted by M9 | same | same | c | h | N | a review, not an exit gate before M9: M3b (form only); the first full review at the M5 exit (static SC-ART scenes, HP-1's builder-view part, HP-6); RV-1 (HP-1's swoop leg, HP-2, HP-8, HP-9, SC-ART-11 to -13); M9 (final, within ADR 0024's owner playtest SB-19); a "revise" verdict creates work items closed before M9 | not yet measured |
| AD-9 | G-G8, G-G1 | (i) Aerial perspective layering (§12 item 12): ridge-to-sky contrast of identical generated ridges at 0.5, 1, 2, 5 and 10 km (up to the tier's view distance), at the noon and golden-hour keyframes; (ii) view distance (§12 item 8): on W-VISTA's static horizon views, the farthest ring resident and drawn, per tier | all: (i) monotone decrease, 0 inversions; (ii) equal to the tier's ring count recorded by the vista and residency ADR (**TODO(threshold)**: B-RES and B-FAR, M2 exit; the M8 tier-preset ADR sets the final counts), 0 rings short | all | all | a | l | Y | lavapipe runs: (i) M5; (ii) M5 with the M2 counts, M8 with the final counts | not yet measured |
| AD-10 | G-G8, G-D5 | Weathering fixtures (§7.1): soot (SC-ART-12): soot > 0 only on cells whose air cell exceeded T_soot, 0 elsewhere, char count equal to the ledger's combustion booking; greening (SC-ART-13): freshness 1 at age 0, moss weight ≥ 0.9 × the material's moss at ≥ 5 τ_green on up-facing mossable rubble, weights monotone in age; wetness (SC-ART-11; one specification with ADR 0024's PL-22): 0 wet sheltered cells inside the simulation window after the stated refresh latency, and beyond it the GPU value equals the CPU D function within Class F tolerance; planes round-trip a checkpoint exactly, including the age sweep past the wrap | all: every assertion passes [ALLOC ADR 0023: 0.9] | all | all | a | l, c | Y | planes at M4 (exit 9); freshness and moss M5 (exit 7); soot, rubble and wetness RV-1 | not yet measured |
| AD-11 | G-G8, G-E2 | Living-world bounds (§9, §10): sway ≤ A_max and 0 beyond the fade ring k_sway, only on `foliage` voxels; every cosmetic work meter ≤ its cap; ambient life absent from hash lanes (DT-6); 0 cosmetic pieces inside solid voxels; every cosmetic effect a function of t and stable ids (§1.1: two runs with one presentation schedule are hash-equal) | all: every bound holds; A_max 1 voxel (grass), 2 voxels (canopy) [ALLOC ADR 0023] | all | all | a | l, c | Y | M5 | not yet measured |
| AD-12 | G-G8 | Per-camera DoF (§5): CoC on AD-1 (iii-a)'s subjects in third person (the character), first person (the depth under the screen centre), vista (depths ≥ 2 m) and the default photo poses below θ_min (the subjects of the view each is entered from), and on the active tool target in eye-level views; the free camera (DoF off: every depth); eye-level presets (third and first person, and photo poses entered from them): AD-1 (iii-b)'s CoC radius ÷ screen height over the frame and far asymptote a; builder CoC radius ÷ screen height inside the preset's band | all: subjects and the free camera ≤ 0.5 px (AD-1 (iii-a)); eye-level frame ≤ `dof.eye.coc_max_over_h` (default 0.003, never above 0.003) and a ≤ `dof.eye.coc_far_over_h` (default 0.001) (AD-1 (iii-b)) [ALLOC ADR 0023; the cap from MEAS R-OI §3.2]; builder band set at the first full AD-8 review (M5 exit) | all | all | a | l | Y | M5 | not yet measured |
| AD-13 | G-G8 | Living-world and material presence (§6, §7, §8, §9, §10): (i) p50 foliage displacement with wind on in HP-1 and HP-6; (ii) lit motes in view in SC-ART-10; (iii) in-scattered luminance inside the shaft ÷ beside it in SC-ART-10; (iv) frames with a bird flock on screen in HP-1 and HP-3; (v) frames with pollen, in every region preset with a flowering material; (vi) per-voxel colour variation on SC-ART-1, in the base-albedo debug view at LOD0 (render record plus `albedo_var`; no light, no weathering): the standard deviation of OKLab L over the pixels of each tint variant (`MaterialId`), and that of the variants' mean L within one `phys_class` (classes with ≥ 2 variants); (vii) soft worn edges on SC-ART-1, in the edge-wear debug view (P4's wear weight): its mean over convex-edge pixels (quoin arrises and plaster peel reveals included) minus its mean over flat-face pixels of the same `MaterialId`; (viii) frames with chimney or fire smoke in view in HP-1 and on SC-ART-12's capture path | all: (i) ≥ 0.5 voxel; (ii) ≥ 100; (iii) ≥ 1.5×; (iv), (v), (viii) ≥ 50 % [ALLOC ADR 0023; confirmed or replaced at the first full AD-8 review]; (vi) within-variant > 0 and below between-variant; (vii) > 0 [ALLOC ADR 0023]; magnitudes of (vi) and (vii) **TODO(threshold)**: the first full AD-8 review (M5 exit), with R-OI's roof tiles as an input to (vi) (between-tile L sd 0.025, an upper bound on albedo variation, 14.24× the within-tile 0.0017, a lower bound) [MEAS R-OI §3.1] | all | all | a | l | Y | M5 ((i)–(iii), (v)–(vii)); RV-1 ((iv) on HP-3; (viii)) | not yet measured |
| AD-14 | G-G8 | Castle siting (§12 item 6): every landmark castle on W-VISTA and in the M9 world plan has a terrain drop within a distance of its wall footprint and is sky-backed from its declared vista points | all: drop ≥ 20 m within 30 m [ALLOC ADR 0023]; 0 violations | all | all | a | c | Y | M2 (W-VISTA's fixture castle); M9 (world plan) | not yet measured |

Notes:

- AD-1 (ii)'s 0.01% is an allocation twenty times R-VA's rounding limit [DERIVED ADR 0023:
  0.01 ÷ 0.0005]: specular glints on wet or metal voxels may clip legitimately.
- AD-1 (iii-a)'s 0.5 px is an allocation, not a measured threshold, and the single no-DoF threshold:
  AD-12 and photo mode use it too. The third-person rule keeps DoF off the player's subject; until
  characters exist (ADR 0024: M4b), third-person presets focus on a static proxy body of character
  size. AD-1 (iv) enforces owner item 5; photo presets count as presets of the view they are entered
  from (§5).
- AD-1 (iii-b)'s eye-level limits apply the owner's ruling after revision 3 (2026-12-16; AGENTS.md
  §1), "eye-level blur is fine, keep it subtle" (§5). The frame cap's ceiling 0.003 is the largest
  multiple of 0.001 at or below the smallest eye-level near-field blur measured in the owner's
  reference frames under every edge selection (near-field region medians 0.0033–0.0119 of the screen
  height). The same rule gives 0.004 under two of the four selections, but 0.004 is above the
  smallest near-field median (0.0033 and 0.0035) under the other two, so it is not the ceiling [MEAS
  R-OI §3.2]. The far default 0.001 (1.08 px at 1080 lines) is the lead's choice in revision 4, not
  an R-OI finding: the owner asked for subtle, and the references show no resolved far-field blur.
  R-OI's far rule (the largest eye-level far- and mid-field region median, rounded to 0.001) gives
  0.002; at the references' native height (about 1114 rows) that is about 2 px, the estimator's
  resolution limit, so 0.002 is the upper end of an unresolved estimate, and at 1440 and 2160 lines
  it is 2.88 and 4.32 px, which can be resolved [MEAS, DERIVED R-OI §3.2]; 0.002 stays a sweep
  point. In pixels the cap is 2.16 / 3.24 / 4.32 / 6.48 at 720 / 1080 / 1440 / 2160 lines [DERIVED
  R-OI]. The first full AD-8 review (M5 exit) picks both defaults from B-DOF-EYE's sweep; a ceiling
  above 0.003 needs the owner's answer (Open items 12) and a new revision.
- AD-6's P3 flags replace the draft's AD-1 (iii) and (iv): they encode P3's sign and P3's
  single-hue night, which are taste, so they flag and never fail; the owner's AD-8 verdict
  decides. They say nothing about which hues.
- AD-2's penumbra fixture: a 35 cm post on paving under a clear-day sun (§Verification).
- "Clear-day" scenes have the sun above the horizon and the simulated weather "clear"; golden-hour
  keyframes count. "Night" scenes have the sun below the horizon.
- AD-4 checks rule self-consistency, not beauty.
- AD-5 is ME-3 itself on new fixtures; it adds no new threshold.
- AD-8 at M3b reviews form and building rules only (M3b has direct sun and no post, §19); at M9
  it is part of SB-19 (ADR 0024 §21). Acceptance of every scene is required at M9, because M9's
  gate names every criterion (SYN §6).
- The objective checks are necessary gates. The owner's verdict (AD-8; ADR 0024's HM-6) is the
  final gate and may reject any scene or path whose metrics pass; agents turn such rejections
  into new metrics where they can.
- AD-13's counts are allocations that make "present" testable, not a style target; AD-11 bounds
  the same effects from above (C31). AD-13 (vi) and (vii) read debug views, so shading alone
  cannot pass them.

Criteria this ADR adds to other ACCEPTANCE sections (§4.5 and §4.2; A26):

| Id | Goal | Metric | LOW | MID | HIGH | Ev | Where | Here | Gate | Status |
|---|---|---|---|---|---|---|---|---|---|---|
| GX-12 | G-G1, G-G5, G-G8 | Response to sun motion (§6 item 14): (i) frames between a `SunState` change in the epoch and the direct sun and sky changing; (ii) sun-map angular lag during a sweep; (iii) frames until bounce is within 10% after a sweep stops; (iv) FLIP at sweep keyframes against converged references | (i) 0; (ii) ≤ 1× the style sun angular radius [ALLOC ADR 0023]; (iii) ≤ 30 (GX-5's values); (iv) τ **TODO(threshold)**: B-ARCH-9 | (iii) ≤ 20; others as LOW | (iii) ≤ 15; others as LOW | a | l | Y ((iv) once τ is set) | M5 | not yet measured |
| GX-13 | G-G8, G-G2 | No visible LOD pop-in (§12 item 8): on every hero path, a static-world pass with wind, animation and particles off counts the 32 × 32 px tiles whose reprojected residual exceeds τ_pop, whether or not a transition was logged; pool coarsening, VSRC tile LOD changes, the edge-wear window switch (§8 item 7) and the sway fade (§9) count | all: 0 pops above τ_pop per path; τ_pop **TODO(threshold)**: B-LOD-POP (M5) calibrates it (0 false positives on transition-free paths, ≥ 95% detection of injected switches at the visibility threshold) | all | all | a | l | Y (once τ_pop is set) | M5 (calibration); M8 (display resolution); ADR 0024's HM-3 | not yet measured |
| GX-14 | G-G1, G-G6, G-G8 | Cloud-shadow consistency (§6 item 16): irradiance ratio across a cloud edge on surfaces, VSRC, froxels, particles and the path tracer against the map's transmittance ratio | all: within 5% on every consumer [ALLOC ADR 0023] | all | all | a | l | Y | M5 | not yet measured |
| GX-15 | G-G1, G-G5 | Media and particle leaks (§6 item 15): froxel in-scattering and motes behind 1-, 2- and 3-voxel walls at every sub-cell offset | all: ≤ 10⁻³ of the beam (GX-4's value) | all | all | a | l | Y | M5 | not yet measured |
| GX-16 | G-G7, G-E2 | Photo mode (§6 item 18): path-traced accumulation against `render.pathtrace_ref` for the same seed and spp; hash lanes after a photo session; resume; cosmetic effects while t is frozen (§1.1) | all: hash-equal; 0 lane differences; resume bit-identical; 0 cosmetic changes | all | all | a | l, c | Y | M5 | not yet measured |
| ME-6 | G-P5, G-G8 | Weathering and attribute planes (§7.1): resident bytes per surface voxel on W-TG, W-CITY, DS4 after fire and an ADR 0024 BS2 session rained on and walked on | all: ≤ 0.5 B [ALLOC ADR 0023; dense packed layouts 0.375–0.500 B, DERIVED ADR 0023] | all | all | a | c | Y | M4 (age and soot planes); every field by M9 (M4b+ track) | not yet measured |

#### 3.4 Advisory bands (AD-6)

All bands are the measured extremes of the reference shots named, rounded outward, so every named
shot lies inside its band [MEAS R-VA; hue window DERIVED ADR 0023; rounding DERIVED ADR 0023 with
`docs/research/prototypes/art-stats/numbers.py`, Verification], with one exception: the
near-canopy row is R-OI's advisory band (form report §7), wider than its measured 0.058–0.094 /
0.205–0.224 / 0.273–0.377 on three outlines in one frame, which rounded outward would give
0.05–0.10 / 0.20–0.23 / 0.27–0.38 [MEAS R-OI §3.3]; this ADR adopts R-OI's band as written, and
the distant-canopy row's ≤ 0.06 is its measured ≤ 0.059 rounded outward. They apply to 1920×1080
captures (capture preset, §3.2) of the matching scene class. Widening a band needs an AD-8 record.
The owner's reference frames (R-OI) widen no band: their values are recorded after the tables for
the AD-8 review, and the rows marked R-OI are new advisory rows, flag only (C36). A preset's
non-default `art_stats.accent_hue_range` changes what the warm-point band measures, so it is
recorded at AD-8 like a widening.

| Statistic (definitions as §3.2) | Scene class | Band | Shots |
|---|---|---|---|
| Luma Y′ p1 / p50 / p99 | clear day | 26–43 / 73–126 / 203–232 | S1, S2, S3, S8 |
| Median OKLCh chroma | clear day | 0.022–0.049 | S1, S2, S3, S8 |
| p99 OKLCh chroma | clear day | 0.088–0.129 | S1, S2, S3, S8 |
| Lit − shadow tercile OKLab b (R-VA's proxy, reported for comparison only) | clear day | 0.034–0.065 | S1, S2, S3, S8 |
| Same-material shade ÷ lit Y | clear day | 0.21–0.76 | S1, S2, S3, S8 patch pairs |
| Fine ÷ global local contrast | all | 0.12–0.25 | all eight |
| Mid ÷ fine local contrast | all | 1.67–2.53 | all eight |
| Best 90° hue window | day, not winter | 0.79–0.96 | S2, S3, S8 |
| Best 90° hue window | winter day | ≥ 0.60 (bimodal allowed) | S1 |
| Best 90° hue window | dusk, night | 0.93–1.00 | S4, S5, S6, S9 |
| Frame-edge sharpness ÷ focal band | builder, default | 0.56–0.74 | S2, S3 (build mode) |
| Frame-edge sharpness ÷ focal band | builder, diorama strength | 0.15–0.30 | S1, S5, S8 (photo mode or no UI) |
| Canopy silhouette roughness E_oc at D/64 / D/32 / D/16 (D the canopy or lobe diameter in px; R-OI's `silhouette.py`) (R-OI) | canopies whose leaves span ≥ 8 px | 0.05–0.12 / 0.18–0.27 / 0.25–0.45 | ref1's two treelines and single crown [MEAS R-OI §3.3] |
| Canopy silhouette roughness E_oc at D/16 (R-OI) | distant canopies (leaves under 8 px) | ≤ 0.06 | ref4's distant canopies [MEAS R-OI §3.3] |

**Timelapse phase bands** (flag only, C35). The owner's shorter video adds bands by phase of
day (OKLab and OKLCh as §3.2; chromatic C ≥ 0.03). L, C and hue shares: the study on its 160
full-resolution frames every 5 s [MEAS R-TB §6] and its check on 320 × 180 frames every 1 s
[MEAS R-TB K11]. Warm points: the study on 480 × 270 box-filtered copies of its full-resolution
night frames [MEAS R-TB §6, §10] and its check at full resolution [MEAS R-TB K9]. Each band spans
both values, rounded outward to the precision shown [DERIVED ADR 0023; precision ALLOC ADR 0023].
They apply to captures of the matching phase (1920 × 1080 SC-ART scenes and hero-path frames;
`art_stats` computes L, C and hue shares on a 320 × 180 downscale and warm points at full
resolution, as the check did); our presets set their own values.

| Statistic | Phase | Band | Study; check |
|---|---|---|---|
| L p50; C p50 | builder, day | 0.65–0.70; 0.06–0.07 | 0.680, 0.064; 0.663, 0.065 |
| L p50; C p50 | eye level, day | 0.50–0.60; 0.05–0.06 | 0.561, 0.055; 0.528, 0.054 |
| L p50; share of chromatic pixels at hue 300–360° | dusk | 0.20–0.25; 0.60–0.70 | 0.237, 0.69; 0.247, 0.61 |
| L p50; C p50; share at hue 240–300° | night | 0.30–0.35; 0.14–0.15; 0.95–1.00 | 0.303, 0.143, 0.98; 0.319, 0.144, 0.977 |
| Warm points (L ≥ 0.55, C ≥ 0.05, hue in `art_stats.accent_hue_range`, default 45–100°): median; p90 of the frame share over a path | night | 0.03–0.08 %; 0.5–0.8 % | 0.038 %, 0.53 %; 0.078 %, 0.79 % |

The draft's penumbra band (far ÷ near ≈ 2) is removed: it rested on one edge of one caster with
unknown occluder distances. AD-2's physical check covers penumbrae.

**Eye-level depth of field has no edge-sharpness band.** Its unit is the CoC radius ÷ screen height,
checked by AD-1 (iii) and AD-12 against §5's caps. In the owner's eye-level frames the near field is
blurred by 0.0044–0.0119 of the screen height (0.0033–0.0119 over four edge selections) and the far
field shows no resolved blur: at or below about 0.002, which at the frames' native height of about
1114 rows is about 2 px, the estimator's resolution limit [MEAS R-OI §3.2]. ref2, a night tilt-shift
view, has a top-band edge-sharpness ratio of 0.098, below the diorama band, with CoC radii of
0.0123 (top band) and 0.0050 (bottom band) of the screen height [MEAS R-OI §3.1, §3.2]: a data
point for the builder sweep (C33), not a band.

**Owner reference frames (R-OI): recorded for the AD-8 review; not bands, never flags.** Four
frames: ref1 a low builder view by day, ref3 eye level by day, ref4 winter (out of class for the
clear-day rows), ref2 night (scene classes are the study's judgement); values at 1920 wide [MEAS
R-OI §3.1]. The owner decides at AD-8 whether the default presets move toward them (Open items 12);
until then the bands above are unchanged.

| Statistic (scene class) | Band above | R-OI values outside it |
|---|---|---|
| Luma Y′ p50 (clear day) | 73–126 | ref1 131.01; ref3 142.42 |
| Luma Y′ p1; p99 (clear day) | 26–43; 203–232 | ref3 47.54; 199.05 |
| Median OKLCh chroma (clear day) | 0.022–0.049 | ref1 0.0763 |
| p99 OKLCh chroma (clear day) | 0.088–0.129 | ref3 0.0755 |
| Lit − shadow tercile b (clear day) | 0.034–0.065 | ref3 0.0177; ref1 0.0338, at the floor |
| Same-material shade ÷ lit Y (clear day) | 0.21–0.76 | roof tiles in a cast shadow 0.164; a plaster tower's turned-away side 0.208, at the floor |
| Best 90° hue window (day, not winter) | 0.79–0.96 | ref1 0.7495; ref3 0.7877 |
| Best 90° hue window (winter day) | ≥ 0.60 | ref4 0.5991 (0.5975–0.6001 over R-OI's estimates), at the floor |
| L p50; C p50 (builder, day phase) | 0.65–0.70; 0.06–0.07 | ref1 0.620; 0.0758 |
| L p50; C p50 (eye level, day phase) | 0.50–0.60; 0.05–0.06 | ref3 0.645, 0.045; ref4 (winter) 0.718, 0.023 |
| L p50; C p50; share at hue 240–300° (night phase) | 0.30–0.35; 0.14–0.15; 0.95–1.00 | ref2 0.389; 0.053; 0 % (99.93 % at 180–240°) |
| Warm points (night) | 0.03–0.08 % | ref2 0 at every threshold: its emitters are at hue 348–356°, outside 45–100° |

Inside the bands: every frame's fine ÷ global and mid ÷ fine contrast and ref2's night hue window
(0.9988) [MEAS R-OI §3.1]. `art_stats` computes warm points over `art_stats.accent_hue_range`
(default 45–100°), so a preset whose accent emitters have another hue reports against its own
range (§6 item 11). The warm-point band was measured over 45–100°, so a non-default range is
recorded at AD-8 like a widening (§3.4 intro), and the default night preset's range follows the
owner's answer on the accent hue (Open items 12).

#### 3.5 What only the owner can judge

Whether the result is cozy, warm, soft in a pleasant way, hand-crafted, grand at vista scale,
original, whether stair-stepping or blur is objectionable, which eye-level blur strength reads as
subtle (§5), and whether our trees, roofs and walls carry what the owner wanted from the four
reference images (R-OI gives numbers, never a verdict). The objective checks are necessary, not
sufficient. As with audio (rule 9), an agent can view images but must never claim that the look "is
cozy", "is beautiful" or "looks like Tiny Glade"; it reports the objective results and asks for the
owner's review (§17).

### 4. Element sizes in voxels and readability

**Default-preset ranges** (decorative granularity). Ranges are R-VA's size estimates [INF R-VA
§4.1], converted at 2.5 cm per voxel [DERIVED ADR 0023] and, for masonry, placed on ADR 0024 §7's
lattice (every bed joint in a voxel layer with y ≡ 7 (mod 8); course pitch a multiple of 8 voxels).
They are style data that AD-4 checks; the owner review can change them within the lattice. ADR 0024
owns the lattice and the bond rules. Rows marked R-OI are advisory sizes from the owner's reference
images, measured at §13's 2.1 m default door (ref4 at an assumed merlon) and placed on the lattice
[MEAS, DERIVED R-OI §3.3]; they set the default ranges of the elements they add and change no
existing range.

| Element | Range | LOD0 voxels | Rule |
|---|---|---|---|
| Course pitch (unit height plus one bed joint) | 40 cm ashlar; 20 cm brick (R-VA's estimate: 25–40 cm courses) | 16; 8 | a multiple of 8 voxels; bed joints at y ≡ 7 (mod 8) (ADR 0024 §7) |
| Block pitch (unit length plus one head joint) | 40–80 cm ashlar; 40 cm brick | 16–32; 16 | perpends not contiguous across courses (ADR 0024 §7) |
| Bevel, edge rounding | 2–4 cm | 0.8–1.6 | not representable by occupancy; needs smoothing (§8) |
| Mortar joint | 1–3 cm real | 0.4–1.2, built as 1 | 1 voxel (ADR 0024 §7); mortar in the joint-filler id band (§8); per-stone tints carry the read from LOD1 |
| Roof tile width | 35–50 cm | 14–20 | thickness ≥ 2 voxels, laid on a continuous deck ≥ 2 voxels thick, so the roof stays closed for GX-4 whatever the tile jitter; about 12–14 courses on a cottage slope (R-OI: 13 ± 1); R-OI measured 46–51 cm (44–53 cm over a 2.0–2.2 m door), so whether the default extends to 55 cm (22 voxels) is the owner's call at the M3b form review (AD-8) |
| Plank width | about 12 cm | 4.8, built as 5 | thickness ≥ 2 voxels; plank walls have a closed backing layer |
| Half-timber beam | 20–30 cm | 8–12 | — |
| Paving stone | 40–80 cm | 16–32 | real relief, no parallax |
| Lantern | 35–40 cm | 14–16 | emissive core ≥ 2 voxels |
| Plaster, render, moss or snow finish | — | any | finish id band (§8) |
| Tree trunk or branch | ≥ 10 cm | ≥ 4 | thinner parts belong to O14 (§9) |
| Roof tile, turret or cone roof (R-OI) | 1.2–1.5 × the main roof's tile | 17–30 | accent elements get bigger units; thickness and deck as the main tile (R-OI: 1.26–1.46×; 14 × 1.2 to 20 × 1.5 voxels [DERIVED R-OI]) |
| Quoin (R-OI) | 40–100 cm tall; faces 55–80 cm | 16, 24, 32 or 40; faces 22–32 | heights are the course multiples of 8 voxels in 0.40–1.0 m [DERIVED R-OI]; a piece with its own tint and protrusion (§7) (R-OI: 47–96 cm, faces 56–78 cm, 8–9 per corner; form band 45–100 cm) |
| String course (R-OI) | 20–25 cm tall | 8–10 | 8 voxels where it is one course of the lattice (R-OI: 21–25 cm, its top at about 1.96 DH, §13) |
| Voussoir (R-OI) | 40–60 cm | 16–24 | radial pieces of an arch (ADR 0024 §7 rule 11) (R-OI: 41–57 cm) |
| Exposed stone under a finish (R-OI) | 0.10–0.15 of the finished face | — | gathered at the wall base and beside openings; no isolated stones high on a face by default (§7; R-OI §3.4 models bullet and §4 principle 4) (R-OI: 0.115–0.125) |
| Chimney course (R-OI) | 30–45 cm | 12–18 | two stones per course; 16 voxels, the one course multiple of 8 in the range (R-OI: 30–44 cm courses, 2 stones) |
| Canopy lobe (R-OI) | 0.4–0.7 of the crown's width; 3–6 per crown | — | tree rule (§9; ADR 0024 §7 rule 10) (R-OI: 0.45–0.69 measured) |
| Leaf cluster (new level) | 20–40 cm | 8–16 | a fourth level between leaf and lobe, added to R-OI's three measured scales (crown, lobes, leaves) (§9) [INF R-OI: D/16–D/8 of the prototype's 3.17 m lobe; the references' rising outline profile suggests it; no cluster was segmented in the references] |
| Leaf (R-OI) | ≥ 15–30 cm | ≥ 6–12 | built as voxel leaf cards only if B-VEG adopts them (§8 item 6, §9); otherwise the scale of the foliage volume's surface relief (R-OI: ≥ 15–26 cm, 0.03–0.11 of a lobe, aspect 1.5–3) |
| Flower head (R-OI) | 15–40 cm | 6–16 | survives LOD1 as 3–8 voxels; decorative oversize (below) |
| Climber stem (ivy, roses) | ≥ 5 cm | ≥ 2 | 2–3 voxels if built; 1-voxel stems are not built (§8 item 6) |
| Snow cap on masonry (R-OI) | 10–20 cm | 4–8 | static snow (§10), finish id band (§8) (R-OI: 10–17 cm on merlons, at an assumed merlon) |
| Cliff facet (R-OI) | 1.5–3 m planar facets | 60–120 | terrain generator style (§12 item 7); small rocks are rounded instead (§8 item 1) (R-OI: 1.8–2.9 m at an assumed scale) |

Mortar share of a wall face on this lattice [DERIVED ADR 0023,
`docs/research/prototypes/art-stats/numbers.py`]: 40 cm courses with 40 / 60 / 80 cm blocks
0.121 / 0.102 / 0.092; brick at a 40 × 20 cm pitch 0.180 (ADR 0024 §7 gives 18.0%).

**Functional dimensions** (door clear height and width, stair riser and tread, street and wall-walk
widths, railing height) come from ADR 0024's character data and clearance rules (§13). Decorative
oversizing (Tiny Glade's roof tiles at about 1.5–2.5× real [INF R-VA §4.1]; in the owner's reference
images roof tiles about 1.5–3.4×, leaves 1.5–5× and climbing roses 1.8–6.2× real [MEAS R-OI §3.3])
never changes them. Oversizing is per element family and is style data; plants are oversized more
than built pieces, and how far is the owner's call (Open items 12).

**Readability arithmetic** [DERIVED ADR 0023]. A piece of size s is readable while it spans
≥ 8 internal pixels [INF R-VA §7]: d_max = s / (8θ), with θ = 2·tan(30°) / H for a 60° vertical
FOV [ASSUMPTION ADR 0023, as R-WR] and H = 720 / 1080 / 1440 internal lines (LOW / MID / HIGH), so
θ = 1.604 / 1.069 / 0.802 mrad.

| Piece | LOW | MID | HIGH |
|---|---|---|---|
| 0.20 m course (brick) | 15.6 m | 23.4 m | 31.2 m |
| 0.40 m course or block (ashlar) | 31.2 m | 46.8 m | 62.4 m |
| 1.0 m (merlon, window, door head) | 77.9 m | 116.9 m | 155.9 m |
| Size readable at 300 m | 3.85 m | 2.57 m | 1.92 m |

Consequences:

- **Builder presets.** The default builder preset keeps the focal plane inside the tier's LOD0
  ring: at most 1.25 cm per internal pixel, which is 7.79 / 11.69 / 15.59 m at a 60° FOV
  [DERIVED ADR 0023]. That is inside LOD0 under both hand-off conventions on every tier; under 02
  LOW the bound equals the ring's edge exactly (both are 0.0125 m ÷ θ; ARCHITECTURE rounds it to
  7.8 m), so AD-4 checks focal distance ≤ the hand-off. At 1.25 cm per pixel a 20 cm course spans
  16 px and a 1-voxel joint 2 px. R-VA estimated about 1.1–1.5 cm per pixel in the reference's
  build views and about 3.3 cm in its aerial view [INF R-VA §8.3]. Zoomed-out builder views up to
  2.5 cm per pixel (a 20 cm course over 8 px; 15.59 / 23.38 / 31.18 m) are allowed: under 01/05
  they stay inside LOD0 on every tier; under 02 LOW shows LOD1, and MID and HIGH sit exactly at
  the ring's edge (ARCHITECTURE rounds 23.38 and 31.18 m to 23.4 and 31.2 m). Beyond LOD0,
  joints vanish (§8) and per-stone tints alone carry the pieces. AD-4 checks the default preset.
- **Beyond about 16–62 m, pieces are not countable** (0.20–0.40 m pieces at 8 px, LOW to HIGH).
  R-WR's rule 4 ("chunky … elements keep the 'hand-built' read on a castle at 100–300 m") is
  corrected: at 300 m only features of about 2–4 m are readable, so castle identity at distance
  comes from silhouette-scale features (towers, roofs, merlon rows, lit windows) and palette,
  never from stone size. No LOD hand-off changes for style.
- **LOD and joints.** ADR 0020 §12: "LOD k is used from `d_k` out to `d_{k+1}`, and LOD 0 also
  covers [0, `d_0`]". Under 01/05, d₀ = 17.2 / 34.4 / 68.8 m, so LOD0 spans [0, d₁] = 34.4 / 68.8 /
  137.5 m (LOW / MID / HIGH); under 02 LOD0 ends at 7.8 / 23.4 / 31.2 m (ARCHITECTURE §5.2's
  figures; convention open, ARCHITECTURE §11 item 7). On LOW under 01/05, LOD1 starts at 34.4 m,
  where a 40 cm course spans about 7.3 px and a 20 cm course about 3.6 px [DERIVED R-OI]; 1-voxel
  joints mostly vanish at LOD1 (§8 item 3), so per-stone tints (§7) carry the "built from stones"
  read there. Roof tiles of 46–51 cm stay readable (≥ 8 px) to 36–40 / 54–59 / 71–79 m, so they
  outlast LOD0 on LOW only; leaves of ≥ 15 cm stay inside LOD0 on every tier [DERIVED R-OI §3.3].
  Memory statements use vx-lod's resident ring cubes (R = 24 / 45 / 88 chunks), not discs of radius
  d₀, which hold 6.6 / 5.7 / 5.4× less LOD0 area [DERIVED R-OI §3.4].

### 5. Camera views and depth of field

Home of 5c (§21). Owner item 5 says "tilt-shift only in the overhead builder view". The draft gave
tilt-shift presets to free and photo cameras too; that is removed. The camera modes, the swoop and
photo mode's mechanics are ADR 0024's (§13, §13.2, §13.5); this section sets their depth of field.
After revision 3 the owner ruled "eye-level blur is fine, keep it subtle" (2026-12-16; AGENTS.md
§1): revision 4 gives the third-person and first-person views a subtle depth of field with an
untilted focal plane; tilt-shift stays in the builder view.

| View | DoF preset | Aerial perspective | Why |
|---|---|---|---|
| Builder (overhead, oblique; ADR 0024 §13) | tilt-shift: a focal band with blur above and below it, never blurring the object being edited, specified as the circle-of-confusion radius ÷ screen height at the frame's top and bottom edges (style data; AD-12's band); a mild default and an optional "diorama" strength, both set at the first full AD-8 review (M5 exit) from a sweep, because the evidence conflicts and the reference's edge-sharpness ratio depends on the measure (§2.1 LP-5; C33); R-VA's edge-sharpness bands (§3.4) stay advisory | mild | the diorama cue without hiding the build (P10); the only view with tilt-shift (owner item 5) |
| Third person, eye level (streets, city) | subtle, untilted (the owner's ruling of 2026-12-16): a thin lens focused on the character and specified by its far asymptote a (`dof.eye.coc_far_over_h`, default 0.001), not by an f-number; CoC radius ÷ screen height ≤ `dof.eye.coc_max_over_h` everywhere in the frame (default 0.003, never above 0.003), which also clamps the near field (AD-1 (iii-b)); the character and the active tool target ≤ 0.5 px (AD-1 (iii-a)); never tilt-shift (AD-1 (iv)) | normal | the walkable human-scale world (instruction 3); the owner's ruling |
| First person | subtle, untilted, as third person, focused at the smoothed depth under the screen centre, or on the active tool target while a tool is active; that subject ≤ 0.5 px (AD-1 (iii-a)); never tilt-shift (AD-1 (iv)) | normal | as above |
| Vista (wall walks, towers, cliff tops) | deep focus (AD-1 (iii)) | strong and layered | grandeur: aerial perspective signals distance (W-AP) |
| Free camera | off; never tilt-shift, also when it looks down (AD-1 (iv)) | normal | a tool view, not the diorama view |
| Photo mode (15a; ADR 0024 §13.5) | keeps the camera constraints and DoF rules of the view it is entered from; a user-tunable thin lens; tilt-shift only when entered from the builder view and only while the pitch is ≥ θ_min, the builder view's minimum pitch (style data, set at M5); below θ_min AD-1 (iii)'s CoC limit applies; AD-1 (iv) treats photo presets as presets of their source view | as that view | owner items 5 and 15 |

Decisions:

- **Builder pitch.** The reference's build shots are oblique, never top-down: one measured frame
  looks about 12–22° below the horizontal (±5°) [MEAS R-TB §7]. That informs the builder's pitch
  range and θ_min, both style data set at M5; it is not a target.
- **Eye-level depth of field** (revision 4; the owner's ruling of 2026-12-16, "eye-level blur is
  fine, keep it subtle"; AGENTS.md §1). Third-person and first-person presets may blur, always with
  an untilted focal plane; tilt-shift stays in the builder view (AD-1 (iv)).
  - **Strength.** `dof.eye.coc_max_over_h` caps the CoC radius ÷ screen height anywhere in the
    frame. Its default and ceiling, 0.003, is the largest multiple of 0.001 at or below the smallest
    near-field blur measured in the owner's eye-level reference frames under every edge selection.
    The same rule gives 0.004 under two of the four selections, but 0.004 is above the smallest
    near-field blur under the other two (0.0033 and 0.0035), so the parameter never exceeds 0.003
    without the owner's answer (Open items 12) and a new revision [MEAS R-OI §3.2].
    `dof.eye.coc_far_over_h` sets the far asymptote a, never above the cap. Its default, 0.001
    (1.08 px at 1080 lines), is the lead's choice in this revision, not an R-OI finding: the owner
    asked for subtle, and the references show no resolved far-field blur. R-OI's far rule (the
    largest eye-level far/mid-field region median, rounded to 0.001) gives 0.002: at the frames'
    native height (about 1114 rows) that is about 2 px, the estimator's resolution limit, so 0.002
    is the upper end of an unresolved estimate, and at 1440 and 2160 lines it is 2.88 and 4.32 px,
    which can be resolved and may blur the background more than the references do; 0.002 stays a
    sweep point [MEAS, DERIVED R-OI §3.2]. The cap is 3.24 px at 1080 lines and 6.48 px at 2160
    [DERIVED R-OI].
  - **Sharp subjects** (this revision's design choice; R-OI has no evidence on it). The character
    (third person) and the active tool target, the element or voxel the current tool acts on (third
    and first person), stay ≤ 0.5 px (AD-1 (iii-a)). With one subject the focus tracks it; with two,
    the focus lies between them and a is lowered, to 0 if needed (no eye-level blur), until both are
    ≤ 0.5 px. With the default a = 0.001 the focus must stay within ±46 % of a subject's depth at
    1080 lines (±23 % at 2160; ±23 % and ±12 % with a = 0.002) [DERIVED R-OI §3.2].
  - **A sharp character softens the background slightly.** Beyond the focus the CoC rises toward a
    (0.5 a at twice the focus distance, 0.9 a at ten times), the opposite of the reference frames,
    which blur the near field and show no resolved far-field blur; the near field reaches the cap at
    0.25 of the focus distance (a = 0.001, cap 0.003; 0.40 with a = 0.002) [DERIVED R-OI §3.2].
    Whether the owner wants this, and with which a, or the references' pattern with the character
    slightly soft, is the owner's decision (Open items 12); this revision keeps the character sharp.
  - **Leaves.** Where leaves span ≥ 8 px, a blur of about 0.1 leaf length keeps about 90 % of the
    leaf-scale outline, which is a CoC radius ÷ screen height of about 0.0018 [MEAS, DERIVED R-OI
    §3.2]. R-OI's form and prototype studies recommended a cap at the smaller of the references'
    blur and this bound. This revision departs from that: the cap follows the references' blur, and
    the leaf bound is reported, not enforced, because it trades leaf detail against blur strength,
    which the owner judges; the sweep's cap of 0.001 is the one point at or below it. On our voxel
    leaf cards at 1080 lines, 0.001 / 0.002 / 0.003 keep 0.74–0.79 / 0.58–0.63 / 0.37–0.46 of the
    leaf-scale outline by the colour rule (0.96–0.99 / 0.67–0.81 / 0.34–0.66 by the AOV indicator;
    the calibration point 0.004 keeps 0.21–0.35 / 0.17–0.50) [MEAS R-OI §3.2]; from 0.002 up the
    same value removes more at more lines (at 0.001 the colour-rule fraction is about the same at
    1440 lines, 0.74–0.82, and the indicator falls to 0.85–0.91). B-DOF-EYE reports the canopy
    fixture's kept fraction at each tier's frame rows.
  - **Low builder views.** The owner's cottage frame, a low builder view, blurs its background trees
    by 0.0027–0.0034 of the screen height; if the owner counts such views as eye level, the far rule
    gives 0.003–0.004 instead of 0.002, which the frame cap's ceiling of 0.003 would limit [MEAS
    R-OI §3.2]. Builder presets keep their own band (AD-12); this is recorded for the AD-8 review.
  - **Sweep.** The first full AD-8 review (M5 exit) picks both defaults from B-DOF-EYE's captures on
    SC-ART-2 and HP-2: the cap at 0.001, 0.002 and 0.003, each with a at 0.001 and 0.002 where a ≤
    the cap, and none (a = 0: a thin lens then leaves every depth sharp). 0.004 and 0.007 (the
    references' own near-field level, pooled median 0.0074 [MEAS R-OI §3.2]) are calibration
    points only.
  - **Other views.** Vista presets keep deep focus (the far field sharp); the free camera stays off;
    photo poses entered from third or first person start from those presets.
  - **Cost.** Inside §6.1's DoF row (one DoF pass per frame, whichever preset is active). The
    eye-level DoF is the first DoF cut in §6.1's degradation step (2), before the builder's
    tilt-shift, because it is allowed by the ruling while tilt-shift is owner item 5c (this
    revision's design choice); HIGH-120 has no DoF until B-L6.
- **DoF is a new presentation-only pass in `vx-render`**, in P7 or before P5 TAAU (decided in M5,
  below). Inputs: HDR colour and VB depth. Model: a thin lens (focus distance, aperture) with a
  tilted focal plane available to builder presets only; eye-level presets set the aperture through
  the far asymptote a (the CoC radius ÷ screen height at infinity) and clamp the frame at their cap.
  Bright emitters give round bokeh. Sampling uses a fixed, seeded pattern, so captures stay
  deterministic for goldens and `art_stats`.
- **Method not named here.** Tiny Glade's DoF method is unknown: "Depth of field development" is
  only an auto-generated chapter title of the unread GPC talk [READ R-TQ §0.2, W-GPC]. M5 picks
  the method; `render.pathtrace_ref` gains a thin-lens camera as its reference. Whether DoF runs
  before or after TAAU is decided in M5 by lavapipe quality runs (FLIP against the reference).
- **Cost: not measured, and no source estimates DoF.** It stays inside "Lighting, atmosphere, post"
  (PF-12), as ADR 0024 §16 states; §6.1's DoF row allocates it per tier. r04's "bloom + exposure +
  AgX/grade" row includes a parametric grade (lift, gamma, gain, split toning; r04 L10), so the look
  transform (§6 item 5) is inside it; dithering and DoF are not in r04's estimate. DoF's pixel count
  follows its placement: internal resolution before TAAU, output resolution after it, which is 2.25
  / 1.78 / 2.25× the internal pixels on LOW / MID / HIGH [DERIVED ADR 0023]. Pre-registered
  fallback, in order: the eye-level DoF off, then the builder's DoF at half resolution, then off, on
  LOW and HIGH-120 first (§6.1 step 2). DoF is never charged to the frame reserve, and HIGH-120 has
  no DoF until B-L6 measures it. PF-12's thresholds do not change.
- **Camera switches interpolate DoF parameters**, so changing views never pops. **The swoop** (11;
  ADR 0024 §13.2) fades the tilt-shift out as the camera pitch falls below θ_min and blends into the
  third-person eye-level preset.
- **DoF never changes `LodPolicy` here.** Coarser geometry under blur (R-VA §8.3 notes that the
  tilt-shift look "also cuts geometric detail cost") is a separate optimisation that would need
  its own benchmark and ADR.

### 6. Light, atmosphere and grade

Home of 1a (item 13), 1b (item 2), 1c (item 15), 1e (item 16), 1f (item 14), 2b (item 9), 5b
(item 17) and 15b (item 18) (§21); 1d's motes are in §10. A time-of-day control is a journaled
command (§14), never a preset.

1. **Sun angular radius is a style parameter.** The physical sun is about 0.53° across [READ R-VA
   §2.1]; the reference's penumbrae look several times softer [INF R-VA §2.1, large uncertainty].
   The default is chosen at the first full AD-8 review (M5 exit) from a sweep of 1×, 2×, 4× and 8×
   the physical radius [ALLOC ADR 0023: sweep points, not a target]. The radius is passed to the
   path tracer (AD-2). Near shadow rays sample the disc (ADR 0014 §4) and the sun map's filter
   follows it. B-L8 adds the default radius to its sweep, because wider cones may need more rays
   (measured there, not assumed). The neutral record keeps the physical sun (§1).
2. **No non-physical multipliers on GI or sky light.** Fill comes from the physical sky, bounce
   from albedo, exposure and the grade (P2). This keeps AD-2 meaningful and avoids Tiny Glade's
   early per-preset lighting problem [READ R-TQ, TG-230102]. **Soft bounce light** (1b) is
   ADR 0014's VSRC GI under the sun's colour at each keyframe; after a sun sweep stops, bounce is
   back within 10 % in GX-5's frame counts (GX-12 (iii)).
3. **Exposure:** ADR 0014's histogram exposure, with per-preset target, compensation and adaptation
   speed as style data. Night is physically dark sky and moonlight plus exposure compensation; the
   cool wash comes from the grade (P3). Its hue is the preset's: the owner's night reference (ref2)
   is one teal wash, 99.93 % of chromatic pixels at hue 180–240°, where the
   timelapse's night is blue-violet (0.95–1.00 at 240–300°, §3.4); both keep one hue family, and
   ref2's mean luma is 0.42–0.50 of the day frames' means, against LP-4's 0.49 [MEAS R-OI §3.1].
   Which hue the default night takes is the owner's decision (Open items 12).
4. **Display transform: AgX stays** (ADR 0014 §8). Tony McMapface, the Tiny Glade rendering
   developer's own transform ("intentionally boring, does not increase contrast or saturation"
   [READ R-TQ, W-TONY]), is not adopted: its use in Tiny Glade is unconfirmed [READ R-TQ §5] and
   ADR 0014 already decided AgX.
5. **Look transform (new):** after AgX, in display-referred space: lift, gamma, gain, contrast,
   brightness, saturation, OKLab split-tone (shadow and highlight tints) and highlight desaturation.
   Parameters are baked into a 3D LUT at load and on hot reload (LUT size chosen in M5). No authored
   LUT image exists, so GX-10 holds; Tiny Glade's filters are LUT images [READ R-TQ, TG-261008],
   which is what we avoid. Its cost is inside r04's grade estimate (§5). The split-tone's default
   shadow tint is neutral: in the owner's reference frames shade is darker and less chromatic and
   loses yellow (b falls in 8 of 10 day pairs) but does not turn blue; cast shadows are near neutral
   (OKLCh C 0.0097 on roof tiles whose lit side is 0.0627; 0.0074 on the winter snow) [MEAS R-OI
   §3.1]. A cool shadow tint is a per-preset choice; P3's cool night wash is unchanged. Highlight
   desaturation rolls highlights off into lower chroma, as those frames do (the top 0.5 % of L less
   chromatic than the 70th–80th percentile) [MEAS R-OI §3.1].
6. **Bloom:** ADR 0014's energy-conserving bloom; strength is style data, default subtle ("Add
   subtle glare ('bloom') around bright objects" [READ R-TQ, TG-250729]).
7. **Softness:** sharpening 0 by default; TAAU sharpness is a style parameter tuned soft (P1).
   Correctness and FLIP decisions use the TAAU's own default (neutral record, §1), so a soft TAAU
   never hides stair-stepping or LOD error from B-SMOOTH or B-LOD-MAT.
8. **Dithering (new):** a deterministic dither before 8-bit quantisation on sky and smooth
   gradients. The developers fixed sky banding the same way: "Fix color banding on sky by
   dithering it" [READ R-TQ, TG-250729]. Cost not estimated (not in r04's rows).
9. **Fog:** froxel fog display parameters (density scale, height falloff, ground clinging,
   colour coupling to the sky) are per-region and per-keyframe style data; the developers expose
   "density, height, and how much it clings to the ground" [READ R-TQ, TG-260923]. Local-light
   in-scattering in the froxels is new work in M5 (lanterns lighting fog, P9); r04's froxel row
   excludes it, so §6.1 adds a row for it [ASSUMPTION ADR 0023: a quarter of the froxel row]. A
   far analytic height-fog term beyond the froxel depth range, for multi-km valley fog [INF R-WR
   §3.5], is a candidate M5 checks against Hillaire's reference before naming a method. **Haze
   and valley fog** (2b) are these froxel and far terms with per-region display data; AD-9 checks
   the layering (§12 item 12) and GX-15 bounds leaks through walls.
10. **Clouds.** Coverage, cloud type and precipitation are weather state (`WeatherState`, S, §1.1),
    a deterministic simulation output (ARCHITECTURE §1 G-G6). A region sets only the climate inputs
    of the weather simulation, as world-plan data (part of `gen_hash`) or through journaled
    `Command::SetConfig`. Display parameters (billow roundness, edge softness, tint, cloud-shadow
    softness) are presentation style. Cloud shadows stay soft.
11. **Emitters at equal luminance (new helper and lint).** Palette emitter colours are normalised to
    equal luminance, so a colour choice does not change brightness; the developers did the same
    ("Lantern light colors now have equal luminous power" [READ R-TQ, TG-241216]). A `vx-material`
    helper computes `emission` from (colour, luminance); `material_lint` checks that emitters of one
    palette share luminance within a tolerance (TODO, M5). **Lanterns and lit windows** (9d's light;
    geometry is ADR 0024 §7 rule 14): the lit state is a D function of `SunState` (§1.1) with a
    seeded threshold per lantern or window, so lights come on one by one at dusk, never all at once.
    In the references, windows light one by one over about 1.7 s [MEAS R-VB], and the timelapse's
    lanterns are unlit at 657.5, 676.2 and 690 s and lit from about 692 s [MEAS R-TB D2, K9]. Lit
    lanterns light fog (item 9) and count in §3.4's warm-point band. The accent hue is palette data:
    the owner's night reference lights its windows in dim pink-red (hue 348–356°, 0.0158–0.224 % of
    the frame by threshold), outside the 45–100° window [MEAS R-OI §3.1], so
    `art_stats.accent_hue_range` (default 45–100°) is set per preset; a non-default range is
    recorded at AD-8 like a widening (§3.4), and which accent hue, and so which range, the default
    night uses is the owner's decision (Open items 12).
12. **Sculpture view (new debug view, M3):** all albedos white. The developers' "sculpture" mode
    "turns everything white, leaving only the interplay of geometric details and light" [READ
    R-TQ, TG-240913]; for us it isolates light and geometry from the palette (SC-ART-8).
13. **Low sun is the default hero light** (1a; golden hour: "redder and softer … shadows are less
    dark … longer shadows" [READ R-WR, W-GH]). O8's rule is unchanged; the expensive case becomes
    common: sun rays at 3° cost 1.6–4.8× the lane-steps of 35° [MEAS c-gpu E2]. PF-12 is measured
    at the default look's golden-hour keyframe (amendment A8), with §6.1's allocation; B-L8 gains
    a W-VISTA case. **The LOW and MID golden-hour pass is unproven until B-L8**: if shadow cost
    scales with lane steps [ASSUMPTION ADR 0023], LOW's sun-shadow row alone grows from 0.60–0.70
    to 0.96–3.36 ms [DERIVED ADR 0023, `critic_calc.py`]. The pre-registered low-sun fallbacks,
    in order: (1) sun-shadow rays at a reduced rate with temporal reuse; (2) ADR 0014 O8's
    horizon-angle map for terrain; (3) sun-map-only shadowing beyond a near radius. A feature that
    does not fit is degraded; the budget is never raised (§16 C4). M3's first cut is direct sun
    at a set angle.
14. **Time of day is simulation state** (1f): `SunState` in `vx-sim::weather`, a fixed-point day
    fraction advanced by `day_rate` each tick, changed only through journaled Commands
    (`SetTimeOfDay`, `SetDayRate`, `AnimateTimeOfDay`). Presets hold display keyframes per day
    fraction (grade, fog, exposure), never the time itself (§14). The builder control is a gesture
    (ADR 0024 §13.1). It rides the epoch as a later-wins environment part, which ADR 0021 §3's
    weather rule requires because the simulation reads it (`gameplay_light_level`, fire, wetness);
    ADR 0021 revision 7 reserves that part, tag `0x45`, with its own layout version (AR-02; freeze
    item F4; its layout by M4b or before the M5 exit, whichever comes first). GX-12 checks the
    response; the reference sweeps golden hour to night as play (§2.1 LP-4). The planned weather,
    time of day and wetness ADR fixes `SunState` by the M4b entry or the start of M5's `SunState`
    work, whichever comes first (ADR 0024 §24). First cut at M5 for the engine (`SunState` and its
    Commands, test Commands included, which GX-12 drives), full at M5; the sandbox's time-of-day
    gesture and UI are on the M4b+ track (ADR 0024 §13.1).
15. **Light shafts and dust motes** (1c; motes 1d in §10). Shafts are froxel in-scattering of the
    sun and lanterns through dust density: smoke and dust from the simulation are S, ambient dust
    is a style density. Motes are cosmetic particles lit by the same froxel lighting, seeded by t
    and cell id. GX-15 bounds leaks through walls; AD-13 (ii), (iii) checks that they appear. The
    references show no shafts or motes (§2.1 LP-7): our own design.
16. **Cloud shadows** (1e). Coverage, wind and base height are S (`WeatherState`); cloud shape
    parameters are style. One cloud transmittance map is read by surfaces, VSRC, froxels,
    particles and the path tracer (GX-14). `gameplay_light_level` ignores cloud shape and uses the
    CPU coverage scalar (D), so the simulation never reads GPU data. The planned weather, time of
    day and wetness ADR decides cloud coverage before the M5 exit (ADR 0024 §24).
17. **Per-region grading** (5b). The look transform's LUT is blended between region presets at
    LUT resolution once per frame, so the per-pixel cost stays one lookup inside §6.1's post row.
    Region palettes are §14's (5a).
18. **Path tracer in photo mode** (15b; mechanics ADR 0024 §13.5). Photo mode freezes t (§1.1)
    and renders with `render.pathtrace_ref`, which receives every light-transport style parameter
    (AD-2), the thin-lens camera (§5) and the one cloud transmittance map (item 16). It runs while
    the simulation is paused, so GX-7 judges its convergence, not PF-12; GX-16 checks it is
    deterministic and changes no hash lane. Lavapipe correctness at M5, GX-7 on real GPUs at M8.
19. **Foliage light (new; the trees of 4a and 4b).** In two of the owner's reference frames foliage
    chroma rises with lightness (the cottage frame's trees 2.95×, and 4.7× on one crown that reads
    backlit, from a dark warm interior to a golden lit side; the night frame's clumps 2.0–2.3×),
    highlights roll off into lower chroma, and the eye-level glade's canopies are flat in chroma
    [MEAS R-OI §3.1]. Engine expression: `foliage.transmission` (tint and strength,
    energy-conserving with the albedo), a field of the presentation material table (§7.1, freeze
    item F8), evaluated in P4 on `foliage` voxels from the sun and view directions and the voxel's
    sky visibility. Transmission changes light transport, so AD-2 passes it to
    `render.pathtrace_ref`. `foliage.ramp_chroma_gain` is a candidate, not a default: it is adopted
    only if transmission alone does not give a rising chroma ramp on B-VEG's captures, and then the
    path tracer receives it too. No rim-light term: the measurement was inconclusive. Strength not
    measured; defaults at the first full AD-8 review; P4 cost not measured (§16). First cut M5, with
    B-VEG's captures.

#### 6.1 PF-12 allocation per tier and degradation order

Home of 17c's presentation side (§21; ADR 0024 §16 holds the frame-pacing budget). Rows are r04
§4.4's estimates [EST r04] plus the rows this ADR adds [ALLOC ADR 0023]. GPU numbers are
uncalibrated, "probably ±2×" (ARCHITECTURE §8.1), until B-L6 and B-L8 run on real GPUs.

| Row (ms) | LOW | MID | HIGH | Sub-features |
|---|---|---|---|---|
| sky and aerial-perspective LUTs, sky SH | 0.10 | 0.05 | 0.03 | 2a |
| sun shadows | 0.60–0.70 | 0.77–0.94 | 0.26–0.31 | 1a |
| sun depth map, incremental (a) | 0.13–0.15 | 0.10 | 0.05 | 1a, 1f |
| VSRC update (b) | 0.35–0.47 | 0.49–0.65 | 0.30–0.40 | 1b, 2d |
| micro-visibility | 0.20 | 0.32–0.43 | 0.43–0.57 | 1b |
| GI resolve | 0.20 | 0.25 | 0.30 | 1b |
| screen final gather | — | 1.10 | 1.80 | 1b |
| local lights | 0.40 | 0.50 | 0.60 | 9d |
| glossy reflections (c) | 0.50 | 0.50 | 0.60 | 3d, 16a |
| air probes | 0.10 | 0.05 | 0.03 | 1b |
| clouds and cloud shadow map | 0.40 | 0.28 | 0.20 | 1e |
| froxel fog, shafts, dust and smoke | 0.30 | 0.25 | 0.15 | 1c, 2b, 4c |
| post (d) | 0.22 | 0.23 | 0.33 | 5b |
| **new:** DoF (e) | 0.10 | 0.18 | 0.18 | 5c |
| **new:** rain display map (f) | 0.03–0.04 | 0.03 | 0.01 | 16a |
| **new:** local lights in froxels (g) | 0.075 | 0.06 | 0.04 | 1c, 9d |
| **Sum** (i) | 3.71–3.95 | 5.16–5.60 | 5.31–5.60 | |
| **PF-12 cap** | 3.6 | 5.1 | 5.4 | |
| **Reduction needed at noon** | 0.11–0.35 | 0.06–0.50 | 0–0.20 | |
| **Reduction needed at golden hour** (h) | 0.47–3.01 | 0.52–4.07 | 0.07–1.38 | |

(a) Also pays the sun-motion refresh. (b) GX-9's tile caps also cover far-ring pages. (c) At most
50 % of pixels; wet surfaces beyond that use the rough path. (d) Bloom, exposure, AgX, look
transform, region LUT blend and dithering. (e) Sized like r04's bloom estimate (LOW 0.1, HIGH
0.18 ms; r04 gives no MID value, so MID takes HIGH's 0.18) [ASSUMPTION ADR 0023]; one DoF pass per
frame covers the builder's tilt-shift and the eye-level DoF (§5), whichever preset is active.
(f) A quarter of the sun-depth-map row [ASSUMPTION ADR 0023]. (g) A quarter of the froxel
row [ASSUMPTION ADR 0023]. (h) The sun-shadow row × 1.6 to × 4.8, the low-sun cost at 3° in ADR 0014
O8 [MEAS c-gpu E2] [ASSUMPTION ADR 0023: the row scales by that factor on every tier]. (i) Sums and
reductions add the unrounded rows [DERIVED ADR 0023, `package_calc.py` §1]: (f) is 0.0375 / 0.025 /
0.0125 ms and (g) 0.075 / 0.0625 / 0.0375 ms (LOW / MID / HIGH); LOW's rain map takes the upper end
of its 0.0325–0.0375 ms range at both ends, and its lower end leaves the LOW sum at 3.71 ms.

Motes, pollen, birds, puffs and debris are in "Particles, water surface, smoke" and "GPU cosmetic
simulation" (ARCHITECTURE §8.1), not here. Photo-mode path tracing runs while the simulation is
paused and is judged by GX-7, not by PF-12.

**Pre-registered degradation order** (presentation only, so tiers may differ under R1), applied
until the measured sum fits: (1) the low-sun fallbacks of §6 item 13; (2) the eye-level DoF off,
then the builder's DoF at half resolution, then off; (3) rain-map cadence halved; (4) glossy share
capped lower; (5) local lights in froxels off beyond a near radius; (6) VSRC sun-motion refresh
slowed (GX-12 (ii) reports the lag). HIGH-120 (cap 3.0 ms) has no r04 estimate; it starts at step
(2). The cap is never raised, DoF is never charged to the frame reserve, and the LOW and MID
golden-hour pass stays unproven until B-L8 (M5 counts) and B-L6 (M8 milliseconds).

### 7. Materials, masonry and per-piece variation

Home of 3a (§21).

**One piece, one realised solid.** vx-build's masonry, roof and timber rules (ADR 0024 §4, §7)
place each stone, tile and plank as its own solid with seed-derived size, offset, protrusion,
bevel and tint variant (P5, P6). ADR 0024 owns the rules, the lattice and `build_rules_hash`;
this ADR sets their look requirements and default style data. Mortar is its own material (ADR
0024 §7).

**Rotation jitter.** Rotation jitter below atan(1/L) for a piece L voxels long (3.6° for a 16-voxel
block, 1.8° for a 32-voxel block [DERIVED ADR 0023]) voxelises to at most a single 1-voxel step
across the face, which reads as a stair-step, not a tilt. Until O7's method is adopted and the
B-SMOOTH style scenes show tilts read as rotation, the rules express jitter as whole-voxel offsets,
protrusion and size, with rotation jitter 0. For B-SMOOTH's roof style scene the owner's reference
roof gives an advisory band: image-plane tilt SD about 4–7° (measured 5.4°, p95 about 9°), butt
offset SD about 0.1 course and size CV 0.05–0.10 [MEAS R-OI §3.3]; until O7 is adopted the offset
jitter is ±1 voxel and the size jitter whole voxels.

**Closed roofs and walls.** Roof tiles lie on a continuous deck ≥ 2 voxels thick and plank walls
have a closed backing layer (§4), so jittered pieces never open light leaks (GX-4) or holes for
physics.

**Tint variants are `MaterialId`s that share physics (schema change, before the M1 freeze).**
`vx-material` gains a CPU-side `phys_class: u16` per `MaterialId`. `PhysMaterial`, the acoustic
records and the per-pair e(v) table are indexed by `phys_class`, so N tint variants add N render
records (32 B each) but no new physics or acoustic rows and no N² pair-table growth. The e(v)
table stays shared by physics and audio (gate G-EV: identical f32); this supersedes ADR 0016 §1's
"e(v) per material pair" in part, by addition. The 32 B render record does not change.
`phys_class` is freeze item F1 of the M1 freeze (ADR 0024 §22), requested from ADR 0025
(request AR-06). **Restyle** (ADR 0024 §6; the reference places plain buildings and restyles
them 2–10 s of video later [MEAS R-TB §3.3, K3], about 4–18 min of play at the study's estimated
109× compression [INF R-TB §2.2]) is a material remap within one `phys_class`: it changes render
records only, never physics, acoustics or structure.

**Per-voxel colour variation** (3a, owner item 3) is `albedo_var` (04 §6.2) layered on the
structured variation, never replacing it (P6): a low-amplitude, seed-derived offset per voxel
inside each piece's tint. Its amplitude is content; AD-4 and AD-5 check the pieces it rides on,
and AD-13 (vi) checks that it is present and stays below the variation between tint variants.
First cut at M1 (schema: `phys_class`, freeze item F1), full look at M5.

**Per-piece tint statistics** (building-rule style, part of `build_rules_hash`): `build.tint.L_sd`
and `build.tint.hue_sd_deg` set the spread of a piece family's tint variants. In the owner's
reference roof, tiles vary from each other about 14 times more than within one tile (per-tile L
0.659 ± 0.025, hue sd 12.6°; inside a tile L sd 0.0017; between ÷ within 14.24), and a plastered
wall's quoins, string course and exposed stones vary by L sd 0.009–0.039 and hue sd 1.4–3.2° [MEAS
R-OI §3.1]. Advisory ranges: L sd 0.01–0.04 and hue sd 1–13°, the larger values for roof tiles; the
between-tile figure includes shading, so it is an upper bound on albedo variation. Within one wall,
materials separate by value and chroma inside one hue family (quoins 0.059 L darker and 0.026 C more
chromatic than the plaster, exposed stones 0.058 L darker and 0.023 C more chromatic [DERIVED
R-OI]), not by hue. These are statistics, never swatches: no measured colour becomes a palette entry
(AD-7 (iv)).

**`albedo_var` beyond LOD0.** Hashed per LOD-k voxel, the per-voxel offsets become 10 cm tint blocks
at LOD2 [OBS R-OI §3.4, our own render] and change frequency at every ring boundary [INF R-OI]. Its
amplitude at LOD k is therefore defined, for example as the LOD0 amplitude ÷ √8ᵏ (the standard
deviation of the mean of 8ᵏ independent offsets) or band-limited from LOD0; the M5 render ADR
decides, and B-LOD-POP adds the transition to GX-13's calibration.

**Cost: B8P payload per brick** [DERIVED ADR 0023 from ADR 0020 §3: u32 header; occupancy
[u64; 8] omitted when full; palette of k u16 padded to 4 B; indices of width 0, 1, 2, 4 or 8
bits packed into u32 words; a full single-material brick has no payload]:

| Materials in the brick, k | 1 | 2 | 3–4 | 5–16 |
|---|---|---|---|---|
| Full brick (512 voxels) | 0 B | 72 B | 140 B | 272–292 B |
| Half-occupied brick (256 voxels) | 72 B | 104 B | 140 B | 208–228 B |
| Full brick per surface voxel, one exposed face of 64 voxels [ASSUMPTION ADR 0023: grid-aligned face] | 0 | 1.1 B | 2.2 B | 4.3–4.6 B |
| 60 cm wall, 3 full bricks deep, two faces (128 surface voxels), all bricks at k | 0 | 1.7 B | 3.3 B | 6.4–6.8 B |
| Same wall, face bricks at k and a uniform core | 0 | 1.1 B | 2.2 B | 4.3–4.6 B |

These are payload bytes only. ME-3 (≤ 3.0 B per surface voxel) also counts brick-table and
chunk overhead, so the real headroom is smaller than the table suggests. A real stone face is not
grid-aligned and spreads over more bricks. With mortar, every full brick of a wall is mixed (ADR
0024 §16).

**Content rules for the default presets** (they aim at k ≤ 4, the 2-bit index width):

1. **At most 4 distinct materials per brick, of any kind:** stone tints, mortar, finishes
   (plaster, render, moss, snow), timber and glass. Where a finish or an opening enters a brick,
   tints are dropped first (to 2, then to the base tint). If a brick still needs more than 4 (an
   opening with a finish inside one brick), it is allowed to; B-REP-MASONRY's fixtures contain
   that case, so ME-3's measured value covers it.
2. **Tint assignment needs no search.** A stone's tint is a function of its id and of the
   design's finish and opening regions, evaluated chunk-locally (for example a fixed colouring
   of the course and block indices). Stones that touch a brick holding a finish or an opening
   take the base tint, so tints are dropped per stone, never per voxel. Neighbouring stones
   differ where the fixed rule allows; where it does not, they may share a tint. The rule is
   deterministic and tested in M3b (vx-build rule tests). The number of variants in the world is
   unbounded.
3. **Walls are an ashlar face over a uniform core,** as real masonry often is; core bricks are
   single-material and cost no payload.
4. **Larger stones mean fewer stones per brick,** so the chunky style (P7) is also the cheap one.

**Decider: B-REP-MASONRY (M3b; complete by the M5 exit)** measures ME-3 with the default presets
on the masonry fixtures vx-build realises: at M3b, bare ashlar walls 20, 40 and 60 cm thick, a
generated roof with its deck (with a GX-4 leak check) and the castle fixture as far as vx-build
v0 realises it (ADR 0024 §19); the snow-capped wall top, the plastered wall with peeled patches,
the wall with a window opening and the plank wall are added when vx-build realises them, by the
M5 exit at the latest (AD-5). If vx-build v0 has no tint variants, the M3b run assigns §7's tints
to v0's stone ids with the tint function. Rule: presets must meet ME-3; if they do not, the
content adapts (fewer tints per brick, larger stones, plain cores), never ME-3.

**Generation cost (O3).** Per-piece masonry, roof and timber solids, the tint rule, glue rules,
world castle expansion and the 3D density term all run when LOD0 is realised. On LOW that
production already misses its target: 35–39 core-ms against 8 [EST c-skep H2], with 05's terrain
generator at 318–347 m²/s per core against B-STR-2's 550 m²/s rule [MEAS r05]. The cost of the
default-look content is **not measured** (ADR 0024's B-BUILD-2 records vx-build's cost). Rules:

1. tint assignment has no search (content rule 2);
2. B-STR-2's pre-registered mix and its 550 m²/s rule do not change. If vx-build v0 exists when
   B-STR-2 runs (M2), its realisation provides the mix's 15% built-up and 5% ruins; otherwise
   B-STR-2 runs as pre-registered and is re-run with vx-build content when vx-build v0 lands
   (M3b), as an extra data point. If that re-run falls below 550 m²/s, O3 is re-opened by a new
   ADR (SYN §6 asks for "B-STR-2 with real content early in M2");
3. beyond the LOD0 window, building content is realised LOD-direct (§12 item 5), never at LOD0
   and downsampled.

**Opening-distance weathering (open).** Weathering driven by distance to openings (plaster damage
around windows, as the reference does by signed distance [READ R-TQ, TG-WIN, a third-party
report]) needs a data source this ADR does not choose: either a per-brick attribute plane written
by the realisation and kept up to date by edits (bytes against ME-3 and the world pool; the 32 B
record has no free byte), or a per-pixel query in P4 (cost against P4's 0.4 / 0.5 / 0.5 / 0.3 ms
[ALLOC SYN §5.2]). Not measured. An M5 ADR decides it with byte and P4 counts; until then only
04's inputs drive weathering (edges from popcount curvature, ground contact from n_y and sky
visibility). Moss, wetness, soot, age and wear use the planes of §7.1, which settle the same
question for them.

#### 7.1 Weathering and attribute planes: soot, age, wetness, wear

Home of 3c (moss), 3d (wetness), 3e (soot after fire) and 3f (rubble that greens) (§21); the
look of 9e (path wear) and of 16a and 16b (rain and fire as toys, ADR 0024 §10.2). The timelapse
shows no rain, fire, rubble or path wear [READ R-TB §4], so 3d, 3e, 3f and 9e are our own design.

The planes are S (§1.1): layout in ADR 0025 (AR-11), persistence ADR 0017, epoch deltas ADR 0021,
whose revision 7 reserves their part, tag `0x50` (AR-03; freeze item F5); the material fields that
drive them are requested in AR-09 and AR-10 (freeze items F7, F8). One plane block per 8³ brick,
allocated only when one of its eight 4³ cells (10 cm) is not at its default:

| Field | Bits | Written by | Read by |
|---|---|---|---|
| age (a) | 16 | edit pipeline, bake, settle | freshness, greening (3f) |
| soot | 4 | `vx-fields` fire | P4 darkening (3e) |
| wetness (b) | 4 | `vx-fields` at 15 Hz | P4 darkening and gloss (3d), fire (16b) |
| wear | 4 | the living-world process scheduler (ADR 0024 §7 rule 15) | material conversion chain, P4 (9e) |
| growth (reserved) | 4 | — | later growth state |

(a) Exposed-at time in ticks ÷ 2^k, saturating. (b) Inside the simulation window only.

- **Bytes.** 4 B per cell is 0.500 B per surface voxel on a dense one-face brick; with age as a
  saturating u8 it is 0.375 B; the unpacked union of soot, age, wetness and wear would be 0.625 B
  [DERIVED ADR 0023, `package_calc.py` §2, `critic_calc.py`]. ME-6's cap is ≤ 0.5 B [ALLOC ADR
  0023], measured on W-TG, W-CITY, DS4 after fire and a BS2 session rained on and walked on (C32).
- **Age never wraps.** A deterministic background sweep sets cells older than the longest display
  time constant to a reserved "old" value before the counter can wrap (u16 at 2^8 ticks per unit
  wraps after 77.7 h [DERIVED ADR 0023, `package_calc.py` §2]). The check runs across a save and
  load at a tick beyond the wrap (M4 exit); sessions are no bound, because the tick count runs over
  the world's lifetime.
- **One wetness model** (3d, C27): an S plane inside the 96 m simulation window (4 bits per 4³
  cell, `vx-fields`, 15 Hz; the shelter test covers 921,600 surface columns of 10 cm (960 × 960),
  230,400 per tick at one pass per 4 ticks, as ADR 0024 §10.2 counts them [DERIVED ADR 0023,
  `package_calc.py` §9]), and beyond it a D function of regional rain (`WeatherState`) and sky
  exposure. The GPU rain display map (§6.1) is display only and never read by the simulation.
  Wet surfaces darken by porosity and gain gloss (gloss at M5). AD-10's wetness assertion and ADR
  0024's PL-22 share one specification. First cut on the M4b+ track, full by M9.
- **Greening** (3f) is a pure function of the saved age plane: freshness (04 N6) fades, then the
  moss term grows on up-facing concave cells. Display time constants (τ_green) are minutes in the
  sandbox, so it shows within a session; they are style data. No scheduler. The age plane is
  written and persisted from M4; the look is full at M5 and reviewed at RV-1.
- **Moss** (3c) is `weathering.moss` (04 §6.2) plus the age-driven term. Moss mottling on roofs
  and a darker plinth band at wall bases are weathering style data, as in the timelapse's village
  [READ R-TB D11]. First cut at M5 for the engine (the moss term and AD-10's freshness and moss
  assertions on the attribute planes M4 delivers), full at M5; moss in the sandbox is on the
  M4b+ track.
- **Soot** (3e): fire in `vx-fields` writes soot on cells whose air cell exceeded T_soot (rule
  data); P4 darkens them. Burnt combustibles convert to char variants: `MaterialId`s with their
  own, weaker `phys_class` rows; the conversion table is simulation rule data, confirmed against
  ADR 0015's combustion products (freeze item F7). Soot plane and char conversion from M4; full
  by M9, reviewed at RV-1.
- **Presentation material table** (outside the 32 B render record and the M1 freeze, hot-reloadable;
  freeze item F8): sway stiffness and amplitude, wetness darkening and gloss, soot and greening
  response, flowering flag, `debris_class` and its effect parameters; from revision 4, foliage
  transmission and its candidate chroma ramp (§6 item 19), the dynamic snow channel's cover response
  by facing (§10; static snow's curve is generator and building-rule style, §14) and a
  switchable-emitter flag for window glass and lanterns, whose lit state is §6 item 11's per-element
  D function (requested of ADR 0025 with freeze item F8, §20.1).

### 8. Smoothness and thin features

Home of 3b (item 7; §21).

1. **O7 smoothing is on the critical path for this look** [INF R-VA §8.1]: 2–4 cm bevels are 0.8–1.6
   voxels, which binary occupancy cannot show. B-SMOOTH gains style scenes (a masonry wall at eye
   level and at builder distance, roof tiles with a 45° tile roof at 3 m, faceted rock, a rounded
   boulder, a conical turret roof and a smooth foliage volume, judged on terrace banding in shading
   and on the outline at 720, 1080 and 1440 lines) reported **next to** the pre-registered W-TG and
   W-RUB decision inputs, all with the neutral record (AD-2). O7's rule and its inputs do not
   change.
2. **Escalation, never silent growth.** If AD-8 flags stair-stepping that the adopted O7 method
   does not fix, a new ADR evaluates 01 N4's SDF residual plane (the reserved `has_sdf` bit;
   "about +25–100% on shell bricks" [untagged in r01, via ADR 0005]) against ME-3 and the VRAM
   pools.
3. **`MaterialId` order is a LOD content rule** [MEAS ADR 0023]. ADR 0020 §9 gives a parent the
   most frequent material among its non-empty children, ties to the smallest id. Checked here by
   brute force on a 24³ box with a skin on every face (faces, edges and corners; grid offsets
   0–3 inside a 48³ grid) and on a masonry slab (stones 20 × 12 voxels, 8 deep, three tints,
   1-voxel joints). Share of exposed LOD-k voxels that show the skin, or the mortar:

   | Case | LOD1 | LOD2 | LOD3 |
   |---|---|---|---|
   | 1-voxel skin, skin id above core id | 0.18 or 1.00 | 0.00–0.65 | 0.00–0.63 |
   | 2-voxel skin, skin id above core id | 1.00 | 0.37–1.00 | 0.00–0.77 |
   | 4-voxel skin, skin id above core id | 1.00 | 1.00 | 0.77–0.95 |
   | 1-, 2- or 4-voxel skin, skin id below core id | 1.00 | 1.00 | 1.00 |
   | 1-voxel joints, mortar id above stone ids (LOD0: 0.099) | 0.010 | 0.000 | — |
   | 1-voxel joints, mortar id below stone ids (LOD0: 0.099) | 0.211–0.212 | 0.385–0.391 | — |

   Revision 2 repeats the joint case on ADR 0024 §7's lattice (bed joints at y ≡ 7 (mod 8), slab
   64 × 64 voxels, 8 deep, three tints, running bond; x and depth offsets 0 and 1):

   | Lattice case | LOD0 | LOD1 | LOD2 |
   |---|---|---|---|
   | Ashlar (course 16, block 24 voxels), mortar id above stone ids | 0.128 | 0.011–0.012 | 0.000 |
   | Ashlar, mortar id below stone ids | 0.128 | 0.207–0.213 | 0.367–0.371 |
   | Brick (16 × 8 voxels), mortar id above stone ids | 0.202–0.219 | 0.035–0.036 | 0.000 |
   | Brick, mortar id below stone ids | 0.202–0.219 | 0.360–0.367 | 0.624–0.625 |

   Commands (2026-12-16, cloud container of AGENTS.md §3, Python 3.13.18), in
   `docs/research/prototypes/art-stats/`: `python3 -I skin_lod.py` (1D planar case, SHA-256
   `c639ea9e…0201`), `python3 -I skin_lod3d.py` (`8bfdaab3…8b69`), `python3 -I joint_lod3d.py`
   (`9881993c…a482`) and `python3 -I joint_lod_bedgrid.py` (`a296077e…0bc16c`). Each implements ADR
   0020 §9 directly; they are research checks, not engine code, and the M1 LOD function's exhaustive
   test remains the contract test.

   - With a skin id above the core's, thin finishes lose to the core at coarse LOD depending on
     the grid offset: Tiny Glade's "brickitis" class. A skin needs 2ᵏ voxels to survive to LOD k.
   - With a skin id below the core's, every tie goes to the skin, at every offset and level.
   - Mortar ids above the stone ids make 1-voxel joints almost vanish at LOD1 and vanish by LOD2;
     below, they grow into a coarse grid (on the lattice, 36–37% of exposed LOD1 voxels for brick).
   - **One-sided finishes** (snow on tops, moss at a wall base) are over-represented on the
     adjacent faces. A reviewer check (`onesided_finish.py`, SHA-256 `81d0fe63…ef70`, re-run here
     with `python3 -I`) puts a 1-voxel top layer on a 24³ box and reports the side-face voxels
     showing the finish at LOD0–LOD3: with the finish id below the core's, 0.042 / 0.071–0.083 /
     0.122–0.167 / 0.205–0.333 over offsets 0–3; with it above, 0.071 / 0.128 / 0.205 at offset
     1, 0.071 / 0 / 0 at offset 3 and 0 at LOD1–LOD3 at offsets 0 and 2. So the id order decides
     the effect at three of four offsets: below the core the finish is over-represented at every
     offset; above it, it vanishes from the side faces at LOD2–LOD3 except at offset 1. The rule
     keeps finishes below; B-LOD-MAT and the M1 regression test add this case with these values
     for both orders, and only the exposed-material rule (item 4) could remove it.
   - **Rule:** finishes (plaster, render, moss, snow) get smaller ids than what they cover; joint
     fillers get larger ids than the pieces they separate. `material_lint` checks the declared
     order (AD-4). This uses the existing tie rule, so the LOD contract does not change.
   - **Id bands.** Because `MaterialId`s are persisted (B8P palettes, chunk blobs, ledger keys,
     the journal's `EditOp`s), the order is met by bands with gaps, never by renumbering:
     finishes 1–4,095; pieces and bulk materials 4,096–61,439; joint fillers 61,440–65,535
     [ALLOC ADR 0023; 4,095 / 57,344 / 4,096 ids, DERIVED]. The piece band is the largest because
     tint variants multiply piece ids. Inside a band the same rule orders finishes over finishes
     (snow below plaster). `material_lint` checks band membership and every declared covers /
     separates pair. An id published in a save is never renumbered in place; renumbering is a
     schema migration under ARCHITECTURE §5.4's migration rule (TODO there) and needs an ADR.
4. **B-LOD-MAT (M3)** compares the id-order rule with an exposed-material-preferring LOD rule on
   §8's fixtures, the one-sided finish case, a canopy fixture (voxel leaf cards with three leaf
   tints, reporting the tint-share drift toward the smallest id: 0.333 / 0.335 / 0.332 at LOD0 to
   0.462 / 0.322 / 0.216 at LOD2 in R-OI's prototype [MEAS R-OI §3.4], with content remedies such as
   giving the middle tint the smallest id) and the SC-ART scenes that exist (§Verification) (FLIP of
   LOD1–LOD3 renders against a 4× supersampled LOD0 render, neutral record). Adopt the exposed rule
   only if FLIP improves ≥ 15% [ALLOC ADR 0023, after SYN §2.7's O7 threshold] with no new per-voxel
   data; it would change the frozen ADR 0020 §9 contract, so it needs an ADR.
5. **Joints beyond LOD0.** 1-voxel joints vanish by LOD2 under item 3's rule; per-stone tints (§7)
   carry the "built from stones" read. A material-boundary darkening term in P4 is a candidate
   only, judged in B-LOD-MAT; its P4 cost is not measured (§16).
6. **Thin decorative elements under 2 voxels** (ropes, chains, cloth, flags, bunting, window cames,
   twigs) are not part of the default kit: the LOD rule thickens them at every level [INF R-VA
   §8.1], and they are not voxel-native at 2.5 cm. Lanterns use emissive cores of ≥ 2 voxels. Window
   lattices are out of the default kit, not textured. Adding any sub-voxel presentation layer for
   them needs an ADR, as O14 does for vegetation. Two foliage cases: (a) climber stems (ivy,
   climbing roses) are built ≥ 2 voxels thick or are shading only, because the LOD rule turns a
   1-voxel stem into a 10 cm voxel at LOD2 [DERIVED R-OI]; (b) voxel leaf cards, 1 voxel thick, are
   a foliage-only exception to this item if and only if B-VEG adopts them (§9), with their measured
   LOD behaviour: leaf volume ×2.16–2.20 at LOD1 and ×3.97–4.40 at LOD2 in LOD0-voxel equivalents
   [MEAS R-OI §3.4].
7. **Soft worn edges** (3b, owner item 3). Edge wear is a P4 term driven by local convexity from the
   voxel neighbourhood (04 §6.2's `edge_wear`). A 3³ window far and a 5³ window near switch by
   distance with hysteresis and a dithered band over ≥ 250 ms [ALLOC ADR 0023]; GX-13 counts the
   switch as a transition, with τ_pop **TODO(threshold)** from B-LOD-POP (M5). Its P4 cost is in
   PF-5's P4 allocation, not measured. AD-13 (vii) checks that the wear is present, on quoin arrises
   and plaster peel reveals as well as on stone edges (R-OI's prototype wall shows every such edge
   as a sharp right angle [OBS R-OI §3.4, our own render]). First cut at M5 for the engine (the
   P4 edge-wear term, AD-13 (vii)), full look at M5 (first full AD-8 review); worn edges in the
   sandbox are on the M4b+ track.

### 9. Vegetation: open question O14

Grass blades (about 0.5–1 cm wide) and leaves are thinner than a voxel [INF R-VA §8.2]. Tiny
Glade uses a dedicated system "loosely inspired by 'Nanite Foliage'" [READ R-TQ, TG-260923].

- **Principle (decided).** World state stays voxels. Trunks and branches ≥ 10 cm are voxels; leaf
  mass is `foliage` voxels, a coarse volume by default or voxel leaf cards if B-VEG adopts them;
  ground cover is voxels carrying the `foliage` flag. Any sub-voxel layer is presentation-only: a
  pure function of the epoch's voxel state, the seed, the style parameters and the camera's LOD;
  never read by simulation (R1); removed with its voxels; no authored meshes or textures.
- **O14 (new, Proposed).** Interim default (c): voxel ground cover and foliage with shading only
  (the current plan; W-TG already has grass voxels). Candidates: (a) a traced procedural shell layer
  above foliage voxels in P3 and P4; (b) instanced procedural geometry rasterised into the VB like
  P2; (c′) voxel leaf cards, a content variant of (c): world-state voxels, leaves 6–12 × 3–5 voxels
  and 1 voxel thick on a solid core, no presentation layer. R-OI's prototype measured (c′) against
  (c)'s solid lobes on one tree shape: 0.877–1.018 MB against 0.447 MB per tree (+96 % and +128 %),
  all under ME-3's 3.0 B per surface voxel (1.92–2.07 against 2.92–2.96), with ≤ 4 materials in ≥
  99.7 % of payload bricks, and an outline roughness E_oc (D/64 to D/16) of 0.22–1.02 against
  0.011–0.030 at 1080 and 1440 frame rows [MEAS R-OI §3.4]. Neither reproduces the reference frames'
  rising roughness profile (1.3–1.9× from D/64 to D/16 against 3.9–6.0×), probably because neither
  has a leaf-cluster level (below) [INF R-OI]. (c′) is world state, the same on every tier (R1), so
  it cannot be thinned per tier: it must fit LOW's pools and frame budget at the world's tree
  density.
- **Decider: B-VEG (M5).** Adopt (a), (b) or (c′) only if (1) the owner prefers it in a blind A/B on
  SC-ART-1, -2 and -6, (2) its cost fits an allocation the M5 ADR sets from the frame reserve
  (lavapipe counts in M5, milliseconds in M8; HIGH-120 has no reserve), (3) for (a) and (b), the LOW
  and HIGH-120 presets can set its density to 0, and (4) its memory fits: tree bytes per hectare at
  a stated density, per tier, under vx-lod's ring cubes, within the pools and ME-3 (Open items 13).
  For scale: at 200 trees per hectare, an assumed closed woodland, rings 0–2 of (c′) trees alone
  would take 46.5–51.3 % (LOW), 60.2–66.4 % (MID) and 72.9–80.4 % (HIGH) of the world-geometry VRAM
  pool, against 26.3 / 34.0 / 41.1 % for (c)'s solid lobes, and add 11.0–12.7 B per 2.5 cm column
  against 5.6 B [DERIVED R-OI §3.4]; all scale linearly with density, and rings 3 and beyond are not
  measured. B-VEG renders every candidate with the planned P3 and P4 shading and reports geometry
  verdicts (E_oc at D/64, D/32 and D/16 at matched D beside §3.4's advisory band, bytes, LOD
  behaviour, traversal step counts) separately from shading verdicts.
- **Wind in grass and trees** (4a, 4b; home here, §21). Sway is presentation displacement of
  `foliage` voxels driven by the S wind field (`WeatherState`): at most A_max (1 voxel for grass,
  2 voxels for canopy [ALLOC ADR 0023]), zero beyond the fade ring k_sway, faded over a band that
  GX-13 counts. The method (traced sway, shell layer or instanced blades) is decided with O14 at
  B-VEG (the planned vegetation ADR, M5). AD-11 bounds it; AD-13 (i) requires it to be visible.
  The references move grass and trees in every frame (§2.1 LP-3). First cut M5, full M9.
- **Trees grow as matter** (6c's look; mechanics ADR 0024 §7 rule 10). A tree is placed by
  `Place` slices in growth order (trunk by height, branches by distance from the trunk, crown
  shells). The elastic overshoot is a presentation displacement of the newest shell's foliage
  voxels, at most one shell thickness (4 voxels, 10 cm; ADR 0024 §8.1 XC-1), from a damped spring
  whose defaults are our own (ADR 0024 §2.1; the reference's tree overshoots about 11 %, §2.1
  LP-1). No scaled proxies; nothing is drawn more than one shell away from where it collides.
- **Tree form** (content of ADR 0024 §7 rule 10; advisory, R-OI). R-OI measured three scales in a
  canopy (the crown, its lobes and its leaves); this revision adds a fourth, inferred level between
  lobe and leaf. A crown has 3–6 rounded lobes, each about 0.4–0.7 of the crown's width (measured
  0.45–0.69); a leaf-cluster level of about 0.2–0.4 m (8–16 voxels), which our prototype lacked and
  whose absence probably left its outline profile flat (inferred from the outline measurement; no
  cluster was segmented in the references); and leaves of about 0.03–0.11 of a lobe, ≥ 15–30 cm (≥
  6–12 voxels) if built as voxel leaf cards [MEAS R-OI §3.3, §3.4; INF R-OI for the cluster level].
  Below the leaf scale the outline is clean, and distant crowns are smooth (E_oc ≤ 0.06 at D/16).
  Trunks widen continuously toward the base and taper upward, grooved rather than rough (one trunk
  measured: 1.38× wider at the base than 0.36 base widths up; a hint, not a band). Small rocks are
  rounded; cliffs are planar facets (§4). In the owner's references leaves are oversized 1.5–5× and
  climbing roses 1.8–6.2× real; how far ours are is the owner's call (Open items 12).
- **Ivy** (9c's look; mechanics ADR 0024 §7 rule 13) is voxels of an ivy `foliage` material on
  host materials flagged `ivy_host` (freeze item F7); a flowering variant avoids windows, as the
  reference's ivy does [READ R-TQ, TG-230802]. Static ivy on the M4b+ track, growth by M9 (the
  planned living-world processes ADR).
- **Flowering climbers** (climbing roses and the like; content of ADR 0024 §7 rule 13): stems ≥ 2
  voxels (§8 item 6), flower heads of 6–16 voxels (15–40 cm, so they survive LOD1 as 3–8 voxels), on
  ivy's hosts and keep-out volumes. The owner's cottage reference has climbing roses on its wall at
  0.18–0.31 m, 1.8–6.2× a real flower [MEAS, OBS R-OI §3.3, ref1].

### 10. Snow, water and ice, smoke, ambient life

Home of 1d (motes), 4c (smoke), 4d (water), 4e (birds) and 4f (pollen) (§21).

- **Snow.** Static generated snow is content (vx-gen for terrain, vx-build for built matter): a
  voxel layer on up-facing surfaces, 5–20 cm (2–8 voxels) [INF R-VA §8.2], in the finish id band
  (§8). Dynamic snow cover is a P4 shading channel driven by the surface normal's y, sky visibility
  and the simulated season, skipping voxels flagged emissive, water or glass; no schema change; its
  P4 cost is not measured (§16). Dynamic cover is appearance only: physics, audio contact synthesis
  (rule 9) and gameplay see the underlying material. Walkable snow that must behave and sound like
  snow is static voxel snow; simulated snow, and deposition as voxels, need their own ADR with cost
  data. **Snow by facing** (advisory, R-OI): in the owner's winter reference, snow covers about 0.85
  of a lobe within 15° of up, under half from 30–45° and about 0.11 over its lower half, and caps on
  merlons are 10–17 cm (4–7 voxels at an assumed merlon) [MEAS R-OI §3.3]. Static snow and the
  dynamic channel use the same advisory coverage curve of facing (≥ 0.8 facing up, about 0.5 at
  30–45°, ≤ about 0.25 sideways, 75–120° from up, where 0.14–0.23 was measured, and ≤ 0.1 facing
  down, beyond 120°, where 0.05–0.09 was measured [MEAS R-OI §3.3]), so snow on foliage reads as
  caps on the upper sides of clumps. They hold it as separate parameters: static snow's curve is
  generator style for terrain (in `gen_hash`) and building-rule style for built matter (in
  `build_rules_hash`) (§14), because static snow is voxel content; the dynamic channel's response is
  a presentation material field (§7.1, freeze item F8). Snow caps are an unclipped warm white and
  snow's cast shadow stays near neutral [MEAS R-OI §3.1]: values for the winter preset's review, not
  swatches. **Falling snow** is cubelets lit by the froxel lighting, as motes and rain are; flake
  size and density are style data driven by `WeatherState`'s precipitation (one frame: about 120–125
  flakes per megapixel against a dark background, diameter median 0.0065 and p10–p90 0.0036–0.0083
  of the screen height, near-neutral) [MEAS R-OI §3.1]. First cut at M5 with the weather ADR.
- **Water and ice** (4d) are blocked by O12 (ADR 0013): no water rendering before its ADR. Region
  presets with lakes wait; SC-ART has no water. Puddles are shading only (darkening and gloss on wet
  cells, §7.1) until O12 is decided. Q2's default: water in the flagship demo only if O12 allows it,
  otherwise shading-only puddles (default; owner-revisable (asked 2026-12-16)). Water criteria are
  **TODO(threshold)**, set by B-MM-1 and the planned water render ADR (after O12 at M4; before M9 if
  in scope). Tiny Glade's traits (water per theme, ice in winter [READ R-TQ, TG-240913]) are notes
  for that ADR; O12's rule is unchanged. The owner's eye-level glade reference includes a pond (R-OI
  ref3): the deep centre darker and bluer than its banks (L 0.378, C 0.063, hue 238°), the far
  bank's reflection lighter (L 0.598) and ripple highlights matte and blue rather than white (0.51 %
  of water pixels, 0.097 L above their surround) [MEAS R-OI §3.1]. These are inputs to the owner's
  Q2 and to the water render ADR's criteria, never swatches; O12's rule and Q2's default are
  unchanged.
- **Smoke** (4c). Fire smoke is simulated and rendered physically in the froxels (ADR 0014 §8),
  from M4, with style rendering parameters (tint, density scale for display). Chimney smoke is a
  cosmetic emitter whose density is style data: about one smoking chimney per house unit in the
  timelapse, by day and night (11–13 stacks over 12–15 units in one crop) [MEAS R-TB D3, K8].
  Stylised ribbons are not the default. GX-15 bounds leaks; AD-11 caps the emitters; AD-13
  (viii) checks that smoke is in view (RV-1).
- **Ambient life** (motes 1d, birds 4e, pollen 4f, fireflies, falling leaves) is cosmetic work
  (`vx-fx` if the planned cosmetic effects and ambient life ADR adopts it; deadline: the M4b+
  track start; ADR 0024 §4, §24), never read by the simulation (D1); animals that walk are
  characters (G-M2):
  - birds are small voxel models (no meshes or textures) flying on paths that are functions of
    t, region and a stable flock id; the trailers show none identified (§2.1 LP-3), so flocks are
    our own design;
  - pollen and motes are cubelets lit by the froxel lighting; densities are region style data;
    pollen only where a material has the flowering flag (§7.1);
  - every effect has a work meter and a cap (AD-11) and a presence check (AD-13 (ii), (iv), (v)).
  First cuts at M5, full by M9. Costs are in §6.1's note (particles), not measured.
- **Rain** (16a's look; the toy is ADR 0024 §10.2) is cubelets or froxel media, never textures or
  streak sprites. Wet surfaces darken by porosity and gain gloss (M5); wetness is §7.1's single
  model. The references show no rain (§2.1 LP-7): our own design.
- **Ambience follows `SunState` and `WeatherState`** (D, §1.1). The timelapse's soundtrack changes
  with the time of day: a night pulse train at 2151 Hz with a 0.43 s period, and a 4–16 kHz floor
  3.9–8.4 dB lower at night in the study, 5.8–8.5 dB in its check [MEAS R-TA K11, K12]. A fall
  in bird calls at night was not confirmed [MEAS R-TA K13], so no rule depends on it; the
  ambience curves are our data. Synthesis, propagation and their gates are ADR 0016's and ADR 0024
  Appendix A's (rule 9); nothing here claims how anything sounds. Bird and UI sound stay silent
  until the ADR 0016 M6 revision (Q5 (a): default; owner-revisable (asked 2026-12-16)).
- **Canopy see-through** (the developers "revamped tree see-thru" [READ R-TQ, TG-240911]) is an
  optional presentation fade in P4 or P7, never read by simulation.
- Moss, wetness and soot are §7.1's; fire that spreads (16b) is ADR 0024 §10.2's toy on ADR
  0015's fire field, with soot and smoke looks from §7.1 and this section.

### 11. Destruction in the look (our own; no reference covers it)

1. **Masonry fails at its joints.** Mortar is its own `PhysMaterial`, weaker than stone. The
   `Masonry` value of `PhysMaterial.pattern` is added to the schema before the M1 freeze; the
   masonry ADR specifies its semantics before M4's fracture work, and vx-struct implements them at
   M4 (ADR 0024 §10, Follow-ups 3 and 4). This ADR gives that ADR three look requirements, as
   input:
   - (a) inside the fracture band, mortar becomes granular matter or dust booked in the ledger
     (PH-1, exact) and stones become fragments, as ADR 0024 §10 already plans;
   - (b) **stone clusters under overload:** when PH-4 raises the fragment floor, face-adjacent
     stones merge, with the mortar between them, into one fragment, deterministically (for
     example in Morton order), up to the floor. Stones are never ground into granular matter
     because of the floor, which ADR 0015 §2 would otherwise do to cells below it;
   - (c) **body counts:** a 10 × 5 m wall face holds about 156–312 ashlar stones (40 cm courses,
     40–80 cm blocks) or 625 bricks (40 × 20 cm pitch) [DERIVED ADR 0023], against the default
     cap of 450 bodies (ADR 0019 L5); ADR 0024 §10 estimates about 1.7 k units (1,728) for a full
     tower collapse along its joints, about 3.8× the cap; PH-4 and B-BUILD-7 on BS2 (ADR 0024,
     M4b) include a masonry-wall collapse.
   It is an input to G-D4's criterion work (ADR 0019 L26). ADR 0015 is not amended by this ADR.
2. **Fresh breaks weather back.** Fracture surfaces show `fresh_tint` and fade over
   `fresh_tau_log2` (04 N6); moss and dirt return through `weathering`. Ruins become picturesque
   over time (P13). Soot after fire and rubble that greens: items 7 and 8.
3. **Rubble persists** (G-D5) and stays chunky under overload through the stone clusters of item
   1 (b); that suits P7.
4. **No failure states, real supports.** vx-build adds load-bearing supports and ADR 0024 §9's
   verify-then-place reinforces designs before placement. There is no levitation and no scripted
   hold, unlike Tiny Glade's "magical effect" for unsupported stairs [READ R-TQ, TG-250729]. G-D2
   and G-D3 are unchanged.
5. **Owner review** includes the destroyed state (SC-ART-7).
6. **Debris of building and removal** (7a's look; mechanics ADR 0024 §8.1). Material classes:
   dust (stone, mortar, plaster), chips (stone), splinters (timber), leaves (foliage), crumbs
   (soil), shards (glass). Debris is voxel cubelets coloured from the material table, closed-form
   in (seed, unit, t) so that undo can play it backwards, with a clip distance from one CPU ray at
   spawn so that no piece enters solid voxels (AD-11). Life 0.3–1.0 s (ADR 0024 §8.1). The
   references remove geometry in one frame with no debris (§2.1 LP-6), so debris is our own
   design, and it never hides the edit result (ADR 0024's PL-4).
7. **Soot after fire** (3e; §7.1). The soot plane darkens surfaces; burnt combustibles convert to
   char variants. AD-10 checks it on SC-ART-12.
8. **Rubble that greens** (3f; §7.1): freshness fades, then moss grows on up-facing concave
   rubble cells, as a pure function of the saved age plane. AD-10 checks it on SC-ART-13.
9. **Puffs** (10b's look; mechanics ADR 0024 §13.3) are at most 8 cubelets per event, coloured
   from the material, with a life no longer than the element's own animation plus 33 ms (both
   limits ADR 0024 §13.3); the trailers show no commit particles [MEAS R-VB], so puffs are
   restrained accents of our own design. Destruction toys and structural collapse (13d; ADR 0024
   §10.1) use items 1 to 8 unchanged, and slow-motion replay (ADR 0024 §14.1) re-renders them at
   its own t (§1.1).

### 12. The world reference: structure, castles, landscapes, vistas

Home of 2a (item 12), 2c (item 6), 2d and 2e (item 8) (§21).

1. **Structure we take** [READ R-WR, W-ER, W-SOTE]: a seamless open world of distinct main
   areas; open fields; "several explorable structures, which the team conjoined in the open
   world"; hidden dungeons, caves, forts and ruins; scale as a source of variety ("Miyazaki hoped
   the grander scale would add freedom and depth to exploration"). Our reading [INF R-WR §1.2,
   §1.4]: castle-scale structures explored on foot, landmarks and sightlines, verticality as
   reward, and a castle-scale landmark culminating each region. Walled towns and a city are ours,
   not the reference's (item 2).
2. **Where we diverge.** "FromSoftware chose not to populate the open world with large towns"
   [READ R-WR, W-ER, citing a PC Gamer interview not read]; we need a city that is walkable and
   explorable at human scale (instruction 3). Whether it is populated is an owner question,
   costed against GM-2 and PF-4's navigation and animation row (Open items). Menace, horror, gore
   and disease biomes are not default moods; crushed-black interiors and a hard desaturated grade
   are not our grade (P1, P4).
3. **Region presets are data** [INF R-WR §2.3]: for example meadow lowlands, cliff coast, river
   gorge, high plateau, forested ruins, snow mountains, autumn valley, city. Each is split by §14
   kind: palette, grade, fog and cloud display and keyframe curves are presentation style;
   vegetation density, building-rule style and generator weights are generator style (part of
   `build_rules_hash` or `gen_hash`); the region's climate (weather parameters) and the initial
   time of day are simulation-read data, set at world creation or by journaled
   `Command::SetConfig`. Their names and content are ours (AD-7). Per-region palettes (5a) are
   §14's; per-region grading (5b) is §6 item 17.
4. **Coexistence rules** for rules and presets [INF R-WR §2.4]: pair every prospect (wall walk,
   cliff path, tower top) with a nearby refuge, and frame every cozy square's view of a landmark
   (W-APP, W-REP); grandeur from size contrast, layered aerial perspective, valley fog and big
   skies, not from harshness; picturesque ruins bridge the two references (W-PIC); life in the
   foreground, drama in the sky; warm lights make the far landscape read as inhabited; golden hour
   for hero moments. AD-8 judges them.
5. **Castles: one rule set, two clients** [INF R-WR §3.3; ADR 0024 §3]. A world castle is a site
   in the world plan → a generated design (wall polylines, tower points, gates, paths) → vx-build's
   realisation, the same one a player's strokes use; vx-gen drives it from M9 (ADR 0024 §4). Both
   replay identically (ADR 0017).
   - Integer and chunk-local under ADR 0009 §2, stable across chunk borders, with LOD-direct
     realisation (ADR 0009 §2 item 3), which vx-build needs before world castles (the world-plan
     ADR, before M9). Direct coarse output need not equal the majority-downsampled fine output:
     05 records that the two differ and "can pop at ring boundaries" (05 risk 3), and equality
     would forfeit direct generation's 5.5–8.7× saving per level [MEAS r05]. A test reports, per
     level on the castle and W-VISTA fixtures, the occupancy-mismatch share and the FLIP of the
     two renders at the hand-off distance; the world-plan ADR sets its threshold, which must meet
     owner item 2's "no visible LOD pop-in" (2e; GX-13).
   - Typology from real castles [READ R-WR, W-HILL, W-SPUR, W-CONC]: siting class from the
     terrain (hilltop, ridge, hillside, spur, lowland); a spur's neck ditch and wards; concentric
     walls with the outer wall lower; gates with flanking towers; curtain walls with wall walks,
     towers, gatehouses, keeps, bridges and causeways. No specific real or game castle is
     replicated.
   - Ruins come from the same rules with a deterministic age and damage parameter (missing
     courses, fallen roofs, vegetation), not by running destruction at generation time.
   - **Generated structures must stand.** A CI test, never a runtime step, realises the castle
     fixture and vx-build designs from M4b, and adds ruins at every age and damage setting and a
     town for each seed of a fixed seed set when the world-plan build exists (M9). Under
     self-weight, plus static snow where the region has it, it runs L0, L1, L1.5 and L2 to a
     certificate (ADR 0012) and requires 0 detachments, 0 L1 min-cut bond failures, 0 L1.5 failures
     and 0 certified L2 failures; at M4b it runs with ADR 0024's verify-then-place (SB-11). It
     samples seeds; every planned world structure is also certified offline by the world-plan build
     (ADR 0024 §3), as the world-plan ADR specifies. This ADR adds no runtime analysis. Anchors
     follow ADR 0010 §4 (a BCG flood treats non-resident chunks as "generate first", never as
     anchored).
6. **Landmark legibility** [DERIVED R-WR §3.1; ASSUMPTION ADR 0023: 60° vertical FOV, 40 m keep]:
   24.9 / 37.4 / 49.9 px at 1 km, 12.5 / 18.7 / 24.9 px at 2 km, 5.0 / 7.5 / 10.0 px at 5 km (LOW /
   MID / HIGH internal). Castles work as landmarks to roughly 2–5 km and belong on prominences
   against the sky; beyond that ridgelines and sky carry the vista. Lit windows and bloom extend
   legibility at night. **Vista framing** (advisory, R-OI): a landmark's smallest repeated element
   (merlon, window, spire) spans ≥ 8 px from its declared vista points (§4's readability rule); at
   night a castle reads through lit openings at about 0.10–0.15 per square of the opening height
   (40–60 lit openings on the owner's night castle, counted by eye, low confidence) [MEAS R-OI
   §3.3]. Both are castle-rule style data for the world-plan ADR; no castle of ours reproduces that
   one.
   - **Castles on cliffs** (2c, owner item 2): the castle generator prefers siting classes with a
     drop. On W-VISTA and in the M9 world plan, each castle declared a landmark has a terrain drop
     of at least 20 m within 30 m of its wall footprint and is sky-backed from its declared vista
     points (AD-14 [ALLOC ADR 0023]). M2 runs AD-14 on W-VISTA's fixture castle (a fixed design,
     §Verification); vx-gen drives vx-build castles from M9, and the planned world-plan ADR's
     castle and vista part comes by M5 (deadline: M9 entry for the whole).
7. **Terrain.** Macro landforms are a pure function of (seed, world plan). A dense landform grid, if
   one is used, is tiled by region and paged through residency like chunk data, so resident plan
   memory depends on the view, not on the world's area (G-P3, SYN §5.4). 05's `WorldPlan` stays the
   small global layout: roads, sites, rivers, biome balance, and per-site castle designs with a
   stated byte bound per site (the world-plan ADR). For scale, at 4 B per cell [ASSUMPTION ADR
   0023]: a dense grid at 8 m cells is 4.0 MB for 64 km² and 25.0 MB for W-VISTA's 400 km²; at 1 m
   cells, 256 MB for 64 km² [DERIVED ADR 0023, as R-WR]. On LOW, where ME-2 caps RSS at 3 GB, PF-8's
   5% is at most 150 MB. PF-8 is also run with W-VISTA's plan. A 3D density term gives overhangs and
   gorges; sites shape the terrain around them; coarse levels are evaluated directly (ADR 0009). A
   terrain edit exposes the real interior material of the landform (rock, soil, strata); a
   regenerated decorative rock facade, which the reference's store clips show after terrain edits
   [MEAS R-VX], is not adopted.
8. **Vistas beyond 2.2 km.**
   - The ring count is a per-tier `LodPolicy` value. Each extra ring doubles the reach: the
     default rings end at about 2.2 km on every tier, and +1 / +2 / +3 rings end at about 4.35 /
     8.70 / 17.4 km [DERIVED ADR 0023]. W-VISTA's 10 km therefore needs **three** extra rings on
     every tier. One ring costs about 30.5 / 122.0 / 488.1 MB under 01's annular estimate or
     40.7 / 162.7 / 650.8 MB under 05's full windows, so three cost about +92 / +366 / +1,464 MB
     or +122 / +488 / +1,952 MB (LOW / MID / HIGH) [DERIVED ADR 0023 from EST r01, r05, as R-WR;
     7 B per column]. On 05's base (0.37 / 1.31 / 4.5 GB) the totals are about 0.49 / 1.80 /
     6.45 GB against pools of 0.60 / 1.60 / 5.0 GB, so MID and HIGH are over; on 01's base
     (0.235 / 0.82 / 2.8 GB) all tiers fit (0.33 / 1.19 / 4.26 GB). These figures assume
     terrain-like columns; mountain and castle columns are not measured.
   - VSRC pages for the extra rings are not estimated; MID terrain alone already fills about 84%
     of a 2²⁰ page pool [EST c-gpu L2, via ADR 0014]. B-L14 adds a W-VISTA case.
   - **10 km does not fit MID or HIGH at the planned LOD on current estimates:** two extra rings
     already reach about 1.64 of 1.60 GB (MID) and 5.80 of 5.0 GB (HIGH) on 05's base [DERIVED
     ADR 0023], and three add 23–31 % (MID) and 29–39 % (HIGH) of the world pool. The owner is
     told (ADR 0024 Open items, Q1).
   - **Plan of record (2d; Q1 (a): default; owner-revisable (asked 2026-12-16)):**
     per-tier view distance. LOW keeps the base rings (about 2.2 km); MID and HIGH take the base
     rings plus as many extra rings as fit the world and lighting pools at p99 on W-VISTA, keeping
     ADR 0006's 10% destruction reserve. B-RES and B-FAR (M2) supply the counts; the planned
     vista and residency ADR records them at the M2 exit; the M8 tier-preset ADR (SYN §6) sets
     the final counts with milliseconds. The pools (ME-1) do not change. Ray-driven residency
     (B-RES) may cut the totals. AD-9 (ii) checks that every tier draws its recorded ring count.
   - **No visible pop-in** (2e). "When the pool is full, far rings coarsen; an edit is never
     dropped" (ADR 0006). Pool-pressure coarsening is hysteretic and dithered over ≥ 500 ms [ALLOC
     ADR 0023]; GX-13 counts it as a transition, so a pool-driven pop fails like any other. M3
     logs every LOD transition; B-LOD-POP calibrates τ_pop at M5; ADR 0024's HM-3 runs GX-13 on
     every hero path by M9.
   - Intake barely grows: levels beyond 2.2 km contribute at most 1/128, 1/64 or 1/32 of total
     intake [DERIVED R-WR from r05].
   - A non-voxel horizon impostor is rejected (G-G2, dynamic edits, time of day). PF-11's
     pre-registered fallbacks are unchanged, the raster LOD path still last.
   - W-VISTA: a castle on a spur above a valley with generated mountains to 10 km; ray and step
     counts here (lavapipe), milliseconds only on real GPUs (M8).
9. **Castle-scale destruction.** The `SimProfile` window stays a 96 m square and the default body
   cap stays 450 (ADR 0019 L5). Collapse beyond the window runs as far-edit jobs whose due tick
   grows with the work (ADR 0010 §4), so large collapses arrive later; overload raises the
   fragment floor first (PH-4), and masonry rubble stays chunky through stone clusters (§11 item
   1 (b), a requirement on the masonry ADR). A castle fixture is added as an extra data point for
   DS4 and PH-7; the pre-registered fixtures and rules do not change. Steady frame pacing during
   big collapses (17) is ADR 0024 §16's; its presentation side is §6.1's degradation order.
10. **B-STR-2's pre-registered mix** (50% terrain, 30% forest, 15% built-up, 5% ruins, 2×
    vertical) and its rule do not change; its built-up and ruin shares use vx-build content as
    §7 ("Generation cost") states. A castle-and-cliff variant is reported as an extra data point
    only.
11. **Mount and fast travel.** A mount is not in scope (owner question; GX-9 is already at risk
    on LOW and ST-1 requires 40 m/s on every tier, both unchanged). Fast travel keeps ST-3;
    castle-heavy destinations make ADR 0009 §2's stated cold-generation risk worse.
    Near-instant start with no loading screen (19) is ADR 0024 §14.2's.
12. **Aerial perspective and haze** (2a, owner item 2). Hillaire's aerial perspective (ADR 0014)
    with per-region display data; layering is checked by AD-9 (the contrast of identical ridges
    falls monotonically from 0.5 to 10 km, up to the tier's view distance). Valley fog uses the
    froxels; a far analytic height-fog term beyond the froxel range stays a candidate (§6 item 9).
    First cut M5, full M8 (PF-12 on W-VISTA). At eye level the owner's glade reference shows aerial
    perspective on a distant canopy (41° bluer than a near lit leaf mass) and a horizon brighter and
    paler than the sky above it (about +0.045 L and −0.03 C); one pair and one profile, thin
    evidence [MEAS R-OI §3.1]. The eye-level strength is per-region display data, set at the first
    full AD-8 review (Open items 12).

### 13. Human scale and no failure states

- **Functional dimensions follow the character, decoration may be oversized.** Door clear height
  and width, stair risers and treads, streets, wall walks and railings come from ADR 0024's
  character data (one record: height, radius, eye height, step height; default height 1.8 m) and
  clearance rules. Decorative granularity (tiles, merlons, lanterns) may be oversized about
  1.5–2.5×, as the reference's roof tiles are [INF R-VA §4.1]. Tiny Glade's chunky 25–35 cm
  risers are not adopted for walkable stairs. Generated stairs (9b) keep risers below 25 cm
  (ADR 0024 §7 rule 12) until the planned character ADR adopts a riser cap from a cited
  building-code or ergonomics source (deadline: M4b entry); the controller's step height
  only bounds it from above. Every camera's eye height comes from the character record, never
  from a reference (C34).
- **Door-height grammar** (style data; the look of 9a and 9b). At eye level the timelapse's village
  measures, in door heights (DH): storeys 1.65–2.0, windows 0.38–0.59 tall, a narrow alley 2.2–2.4,
  a passage about 1.2, a bridge deck about 2.15 and a merlon about 0.36 wide, ground to ridge
  5.1–5.2, doors about 0.63–0.67 DH wide [MEAS R-TB §5.1, K5, K6; ±10 %; study and check values;
  alley, passage and merlon not re-checked]. Its walk camera sits at about the door top (≈ 1.0 DH),
  which is a camera choice, not ours. On our default 2.1 m door [ALLOC ADR 0023; ADR 0024's
  clearance rules may raise it, never below the character's clearance] for the 1.8 m character, the
  grammar gives storeys 3.5–4.2 m, alleys ≥ about 4.6 m, passages ≥ about 2.5 m, bridge decks ≥
  about 4.5 m and merlons about 0.76 m [DERIVED ADR 0023]. Building-rule style data (§14) uses these
  as default ranges; AD-4 reports, never fails, a generated building outside them widened by the ±10
  % reading error. Functional dimensions still come from the character (above).
- **No failure states means the rules make sketches buildable**, by adding real load-bearing
  supports (posts, pillars, arches, brackets), as Tiny Glade's rules add supports ("when the wall
  is raised high, the wooden lintels and posts turn into stone arches and pillars" [READ R-TQ,
  TG-230427]; whether any load is simulated there is unknown [READ R-TQ §16.2]). Ours are simulated,
  not scripted. How the builder handles a span the rules cannot support is ADR 0024's decision
  (§9 there); G-D2 and G-D3 are unchanged.
- **Construction chemistry as building rules** [READ R-TQ, TG-2301P, TG-230427, TG-240130]: a
  path through rocks becomes stairs; a path through a wall becomes a gate; raised walls get
  arches and pillars; elevated parts get brackets; seams get merlons. They are vx-build's derived
  features (ADR 0024 §4, §7), run on the CPU as deterministic commands (D1, D23), never as GPU
  generation. Support placement is geometric and runs in vx-build (L1). Any structural verdict on
  a design comes from vx-struct through vx-sim (L2), never from inside vx-build or vx-gen
  (ARCHITECTURE §2 rule 1; ADR 0024 §9's verify-then-place).
- **Input** (owner item 8) is ADR 0024 §13.1's: our own ghost, selection and gestures, no radial
  menus (§18). **Procedural detail** (owner item 9) is ADR 0024 §7's rules 11–15; this ADR sets
  their look: doors (9a) and stairs (9b) by the grammar above, ivy (9c) §9, lanterns (9d) §6 item
  11, path wear (9e) §7.1. Nothing here limits undo or adds a failure state.

### 14. Style as data: where each parameter lives

Home of 5a (per-region palettes; §21) and of the data side of 10a (camera nudges, ADR 0024
§13.3) and 11 (the swoop, ADR 0024 §13.2).

| Kind | Examples | Lives in | Changes through | Hot reload |
|---|---|---|---|---|
| Simulation look inputs (S, §1.1) | time of day and day rate (`SunState`), regional weather (`WeatherState`: coverage, rain, wind, humidity), the soot, age, wetness and wear planes (§7.1) | `vx-sim::weather`, `vx-fields`, `vx-world` planes | journaled Commands (`SetTimeOfDay`, `SetDayRate`, `AnimateTimeOfDay`, `SetWeather`, `SetConfig`) | journaled only |
| Presentation style | look transform, DoF (CoC radius ÷ screen height, θ_min; the eye-level `dof.eye.coc_max_over_h` and `dof.eye.coc_far_over_h`, §5), bloom, exposure, TAAU sharpness, dithering, sun angular radius, sky, cloud shape and fog display parameters, region palettes and grading, time-of-day display keyframes, sway amplitudes, particle densities, animation spring parameters, camera, swoop and nudge parameters, falling-snow display (flake size range and tint, §10), `art_stats.accent_hue_range` (§3.4) | `vx-render`, `vx-light` and cosmetic-effect reflected records (not the 32 B material record); the presentation material table (§7.1) | VXP `config.set` (M7); file reload | yes; no simulation hash change (AD-3) |
| Material appearance | albedo, `albedo_var`, roughness, noise, weathering, emission colour | `vx-material` render table (32 B records) | `config.set`; table reload | yes |
| Building-rule style | unit and course sizes on the lattice, jitter ranges, bevel, roof pitch, tile size and the turret-tile factor, quoin, string-course, voussoir and exposed-stone rules, tint assignment and tint spread (`build.tint.L_sd`, `build.tint.hue_sd_deg`), static snow on built matter and its cover by facing (§10) | `vx-build` style data, part of `build_rules_hash` (ADR 0024 §7, §14) | journaled `Command::SetConfig`; frozen per save version (ADR 0024 §14) | not as presentation: journaled |
| Generator style | castle typology weights, landform rules, vegetation density, tree form (lobes, leaf clusters, leaves; §9), cliff facets, static terrain snow and its cover by facing (§10) | `vx-gen` programs and their parameters, part of `gen_hash` | a new world, or `gen.preview` | not into a running world: a change alters `gen_hash` (ADR 0009, ADR 0017) |
| Simulation-read fields and state | `PhysMaterial`, acoustic records, `phys_class`, emitter intensity if `gameplay_light_level` reads it; time of day (the sun state `gameplay_light_level` reads, 04 §6.7), weather state and season (simulation output, 04 §6.7); region climate parameters | `vx-material`; simulation state | journaled `Command::SetConfig` or another journaled command; region climate also as world-plan data | yes, journaled (ARCHITECTURE §5.4) |

Style parameters that are not per-material physical properties never go into the 32 B record,
which has no free byte. A time-of-day control (owner item 1) is a journaled command, never a
preset.

- A region or weather **preset** may reference a weather state, but applying it to a running
  world issues a journaled `SetWeather`; presets never write simulation state.
- **Region palettes** (5a) are generator and building-rule style (tint sets per region in
  `vx-gen` from M2); region blending of palettes, grading and fog is a function of the camera
  position and region distance fields, computed per frame, never fed to the simulation. AD-3,
  AD-6 and AD-7 (ii) check them; full by M9.
- **Default building-rule ranges** include the door-height grammar (§13) and roof pitches of
  35–62°, cone caps of at least about 45–50° and spires of about 78°, as measured in the
  timelapse (cone and spire angles apparent, seen from below) [MEAS R-TB §5.1]; AD-4 lints
  against the declared ranges.

### 15. Capability map

Owner crates and milestones follow ARCHITECTURE §3, SYN §6 and ADR 0024 §4 and §22. CONTENT =
data, presets and rules; ENGINE = code or schema. "Planned" = an accepted ADR (or ADR 0024's
draft) already plans it; "new" = this ADR adds it.

| # | Principle or feature | Capability | Owner crate | Milestone | CONTENT / ENGINE | Planned / new |
|---|---|---|---|---|---|---|
| 1 | P1, P2 consistent soft light | VSRC GI, sky, sun map + near rays (ADR 0014) | `vx-light` | M5 | ENGINE | planned |
| 2 | P1 soft penumbrae, contact hardening | sun angular radius as style data; disc sampling; path-tracer parity (AD-2) | `vx-light` | M5 | ENGINE parameter, CONTENT value | mechanism planned; parameter new |
| 3 | P3 warm key, coloured fill | GI colour bleeding; time-of-day keyframe curves | `vx-light`; presets | M5 | ENGINE planned; curves CONTENT | curves new |
| 4 | P1, P4 tone and grade | AgX + histogram exposure (ADR 0014); look transform baked to a LUT | `vx-render` P7 | M5 | ENGINE | AgX planned; look transform new |
| 5 | P1 bloom | energy-conserving bloom, strength as data | `vx-render` P7 | M5 | ENGINE | planned |
| 6 | P1 soft image | TAAU sharpness parameter; sharpening 0 | `vx-render` P5 | M5 (ADR 0024 §22) | ENGINE | TAAU planned; parameter new |
| 7 | banding | dithering before quantisation | `vx-render` P7 | M5 | ENGINE | new |
| 8 | P10 builder tilt-shift and deep focus | DoF pass with per-camera presets, tilt in the builder view only, a subtle untilted eye-level preset; thin-lens path-trace reference | `vx-render` (P7 or before P5); `vx-light` reference | M5 (lavapipe), M8 (ms) | ENGINE | new |
| 9 | P12 aerial perspective, fog | Hillaire sky and aerial perspective; froxel fog presets; local lights in fog; far height-fog term (candidate) | `vx-light` | M5 | ENGINE | sky and froxels planned; local lights and far term new |
| 10 | P11, P12 clouds and weather | Nubis-style layer with display parameters; weather state from simulation; region climate inputs | `vx-light`, `vx-sim` | M5 | ENGINE | planned; parameters new |
| 11 | P9 emitters | equal-luminance helper and lint | `vx-material` | M5 | ENGINE + CONTENT | new |
| 12 | P5, P6 per-piece variation | tint variants as `MaterialId`s; `phys_class` indirection; id bands | `vx-material` (schema), `vx-build` | M1 (schema), M3b | ENGINE schema + CONTENT | new |
| 13 | P6 per-voxel variation | `pcg3d` `albedo_var` (04 §6.2) | `vx-material`, `vx-render` P4 | M3/M5 | CONTENT values | planned |
| 14 | P5 masonry from individual stones | masonry, roof and timber rules; closed decks; rotation jitter 0 | `vx-build` (ADR 0024) | M3b | CONTENT on `vx-build` | rules planned (ADR 0024); look requirements new |
| 15 | §13 construction chemistry | derived features with real supports | `vx-build` (geometric rules); structural verdicts by `vx-struct` through `vx-sim` | M3b; M4b (verify-then-place) | CONTENT | planned (ADR 0024) |
| 16 | P8, P13 weathering | moss, dirt, edge wear, fresh tint (04 §6.2, N6) from 04's inputs (edges from popcount curvature, ground contact from n_y and sky visibility); distance to openings **open** | `vx-material`, `vx-render` P4 | M5 | ENGINE | record planned; opening distance open |
| 17 | P7 rounded bevels | O7 smoothing; `has_sdf` reserved | `vx-render`, `vx-voxel` | M5 (B-SMOOTH) | ENGINE | planned (decision pending); style scenes new |
| 18 | thin finishes at LOD | `MaterialId` order and bands; B-LOD-MAT | `vx-material` lint; `vx-voxel` LOD rule | M1 (lint), M3 (B-LOD-MAT) | CONTENT rule; ENGINE only if B-LOD-MAT adopts | new |
| 19 | joints beyond LOD0 | per-stone tints; boundary darkening (candidate) | `vx-render` P4 | M5 | ENGINE candidate | new |
| 20 | P1 contact separation (AO-like) | VSRC micro-visibility (B-L7) | `vx-light` | M5 | ENGINE | planned |
| 21 | P8 vegetation | O14: voxel cover now; shell or instanced layer if B-VEG passes | `vx-gen` seeding; `vx-render` layer | M5 | ENGINE + CONTENT | new (open) |
| 22 | P8 snow | static snow (vx-gen, vx-build); dynamic cover shading channel | `vx-gen`, `vx-build`; `vx-render` P4 | M2, M3b; M5 | CONTENT; ENGINE | new |
| 23 | water and ice | O12 then a render ADR | `vx-fields`, `vx-render` | M4 (O12) | ENGINE | blocked by O12 |
| 24 | smoke | froxels from epoch (planned); cosmetic chimney smoke | `vx-light`; `vx-render` P6 | M5 | ENGINE + CONTENT | froxels planned; cosmetic new |
| 25 | P9 ambient life | P6 cosmetic particles; characters | `vx-render` P6; `vx-anim` | M4b (P6); M9 | CONTENT | new |
| 26 | canopy see-through | presentation fade | `vx-render` | M9 | ENGINE | new, optional |
| 27 | debugging the look | sculpture (white-albedo) view | `vx-render` | M3 | ENGINE | new |
| 28 | P11 presets | reflected preset records; hot reload; VXP access | `vx-render`, `vx-light`, `vx-reflect` | M5; M7 (VXP) | ENGINE records + CONTENT | new |
| 29 | P13 joint-aligned fracture | `Masonry` pattern value (ADR 0024); semantics with stone clusters (§11) | `vx-material`; `vx-struct` | M1 (value), M4 (masonry ADR; vx-struct), M4b (built structures) | ENGINE | planned (ADR 0024); cluster requirement new |
| 30 | P13 rubble | persistent rubble; PH-4 overload order | `vx-rigid`, `vx-struct` | M4 | ENGINE | planned |
| 31 | P12 castles | typology design generator; LOD-direct realisation; stand test (CI) | `vx-gen` through `vx-build`; `vx-struct` test | M9 (world-plan ADR); M4b and M9 (test) | CONTENT + test | new |
| 32 | P12 landforms | world plan macro landforms, tiled; 3D density | `vx-gen`, `vx-world` | M2 | CONTENT on planned generator | plan planned; landform rules new |
| 33 | P12 vistas | ring count per tier; W-VISTA | `vx-lod` | M2 (B-RES, B-FAR counts), M8 (ms, preset ADR) | ENGINE parameter | workload new |
| 34 | P12 low-sun vistas | B-L8 vista case; horizon-angle map option | `vx-light` | M5 (counts), M8 (ms) | ENGINE | option planned; case new |
| 35 | §13 human scale | character data and clearance rules | `vx-build`, `vx-character` (ADR 0024) | M3b, M4b | CONTENT | planned (ADR 0024) |
| 36 | §3 checks | `art_stats` and SC-ART captures | `vx-test` | M3 (tool), M5 (scenes) | ENGINE (tool) | new |
| 37 | P9 night invitation | emitter bricks (04 N7) | `vx-light` | M5 | ENGINE | planned |
| 38 | 1f time of day | `SunState`, Commands, gesture | `vx-sim::weather`; ADR 0024's sandbox crate | M5 (engine); M4b+ (gesture) | ENGINE | new |
| 39 | 1c, 1d shafts and motes | froxel dust; cosmetic motes | `vx-light`; cosmetic effects | M5 | ENGINE | new |
| 40 | 1e cloud shadows | one transmittance map for every consumer | `vx-light` | M5 | ENGINE | planned; GX-14 new |
| 41 | 2c castles on cliffs | siting rule; AD-14 | `vx-gen` | M2 (fixture); M9 | CONTENT | new |
| 42 | 2e no visible pop-in | unflagged pop detector; hysteretic coarsening | `vx-test`; `vx-lod` | M3 (log); M5; M8 | ENGINE | new |
| 43 | 3b–3f weathering | packed planes (§7.1); P4 terms | `vx-fields`, `vx-world`, `vx-render` | M4 (planes); M5 (3b, 3c and freshness); M4b+ (sandbox); RV-1 (3e, 3f reviewed) | ENGINE | new |
| 44 | 3d, 16a wetness | S plane inside the window, D beyond | `vx-fields`; `vx-render` | M4b+; M5 | ENGINE | new |
| 45 | 4a, 4b sway | displacement ≤ A_max; method at B-VEG | `vx-render` | M5; M9 | ENGINE | new |
| 46 | 4e, 4f, 1d ambient life | cosmetic effects | cosmetic effects (`vx-fx` if adopted) | M5; M9 | ENGINE + CONTENT | new |
| 47 | 5a, 5b regions | palettes, grading, LUT blend | `vx-gen`; `vx-render` | M2; M5 | CONTENT + ENGINE | new |
| 48 | 5c per-camera DoF | AD-12; photo pitch rule | `vx-render` | M5 | ENGINE | new |
| 49 | 6, 7 build look | debris classes, closed-form effects | cosmetic effects | M4b+; M9 | ENGINE + CONTENT | new |
| 50 | 15 photo mode | frozen t; path tracer | `vxe` and `vx-render` (the photo session); ADR 0024's sandbox crate (UI); `vx-light` | M5 (photo session); M4b+ (UI); M8 | ENGINE | new |
| 51 | 17c degradation order | presentation caps and meters (§6.1) | `vx-render`, cosmetic effects | M4b+; M5 | ENGINE | new |
| 52 | 20 hero paths | `HeroPath` records; HM checks (ADR 0024 §17.1) | `vx-test`, `vxe` | M3; M5; M9 | ENGINE + CONTENT | new |

### 16. Conflicts and tensions

Priority: Performance > Destruction > everything else. No row weakens a performance or
destruction criterion; where the look and a criterion compete, the look adapts.

| # | Tension | Resolution | Decided by |
|---|---|---|---|
| C1 | Per-piece colour variation vs ME-3 (≤ 3.0 B per surface voxel) | ≤ 4 materials of any kind per brick, tints dropped first; uniform cores; larger stones (§7); ME-3 unchanged | B-REP-MASONRY (M3b), AD-5 |
| C2 | Fluffy grass and leaves vs frame budget, memory and voxel-nativeness | O14, interim voxel-only; any layer presentation-only, from the reserve, LOW and HIGH-120 density 0; voxel leaf cards ((c′), world state on every tier) only if they fit LOW's pools and ME-3 at the world's tree density (about twice a solid crown's bytes, §9) | B-VEG (M5 counts and bytes, M8 ms) |
| C3 | DoF, look transform, region LUT blend and dithering vs PF-12 (3.6 / 5.1 / 5.4 / 3.0 ms; HIGH-120 reserve −0.05 ms) | inside PF-12 with §6.1's allocation; r04's rows already reach the cap, so the new rows are paid by the pre-registered degradation order, never by the frame reserve; HIGH-120 has no DoF until measured; PF-12 thresholds unchanged | B-L6 (M8) |
| C4 | Golden-hour default vs the O8 low-sun cost (1.6–4.8× at 3°) | O8 rule unchanged; PF-12 measured at golden hour (A8); low-sun fallbacks pre-registered (§6 item 13); LOW and MID unproven until B-L8; W-VISTA case and horizon-angle map in B-L8 | B-L8 (M5 counts, M8 ms) |
| C5 | Vistas to 10 km (three extra rings) vs the VRAM pools (05's base: MID about 1.80 of 1.60 GB, HIGH about 6.45 of 5.0 GB; VSRC pages not estimated) | per-tier distance as plan of record (§12 item 8; Q1's default); pools unchanged; hysteretic coarsening counted by GX-13; no impostor; the owner is told that MID and HIGH do not hold 10 km at the planned LOD on current estimates | B-RES, B-FAR (M2 counts); the M8 preset ADR |
| C6 | Rounded bevels vs O7's pre-registered rule | rule unchanged; style scenes reported alongside; `has_sdf` only by a later ADR with ME-3 evidence | B-SMOOTH (M5), AD-8 |
| C7 | 100% voxel-native vs sub-voxel elements (grass, ropes, cloth, cames) | world state stays voxels; such elements stay out of the default kit; a presentation layer only by ADR (O14 for vegetation) | O14; future ADRs |
| C8 | No textures or UVs vs the reference's textured paths, parallax cobbles and LUT-image filters | real voxel relief; a look transform baked from parameters; GX-10 unchanged | GX-10 |
| C9 | "No failure states" vs physical collapse | vx-build adds real supports; verify-then-place (ADR 0024 §9); no levitation or scripted holds; G-D2, G-D3 unchanged | ADR 0024 |
| C10 | The cozy look vs the destroyed state (the reference shows none) | fresh-break weathering, `Masonry` pattern, dust, stone clusters, persistent rubble (§11) | M4b; AD-8 on SC-ART-7 |
| C11 | Determinism vs the reference's GPU-generated geometry | CPU realisation through `EditOp`s (D1, D23, ADR 0009, ADR 0024); GPU only for presentation | — (decided) |
| C12 | Hot reload vs rule and generator determinism | building-rule style is part of `build_rules_hash` and changes only through journaled `SetConfig`; generator style is part of `gen_hash` and reaches worlds only as new worlds or `gen.preview` (§14) | AD-3 |
| C13 | Style vs correctness tests | correctness and FLIP decisions run with the neutral record; light-transport parameters go to the path tracer too | AD-2 |
| C14 | GX-2 goldens vs style tuning ("hash change without an ADR fails") | GX-2's goldens (SC1–SC5) and ADR 0024's SB-5 goldens use the fixed neutral record, which no default-look preset references, so tuning the look never moves them; SC-ART baselines are separate and change with a recorded review, not an ADR | GX-2, AD-6, AD-8 |
| C15 | Diorama look vs human-scale world | scale bands (§1); tilt-shift only in the overhead builder view (§5; owner item 5); at eye level a subtle untilted DoF capped by `dof.eye.coc_max_over_h` (the owner's ruling of 2026-12-16); decorative oversize only (§13) | AD-1 (iii), (iv); AD-12; AD-4 |
| C16 | Elden Ring world vs the cozy mood | take structure and scale; drop menace, emptiness and the hard grade; a walkable city at human scale (§12) | AD-8 |
| C17 | Castle scale vs the 96 m window and the 450-body cap | far edits; stone clusters (§11 item 1 (b)); castle fixture as extra data; window and cap unchanged | masonry ADR; PH-4 |
| C18 | Default-look content vs O3 (LOW does not close with the measured generator) | B-STR-2's mix and rule unchanged; its built-up and ruin shares from vx-build content (or a re-run as an extra data point); a miss re-opens O3 by ADR; LOD-direct beyond the LOD0 window (§7) | B-STR-2 (M2), its re-run (M3b) |
| C19 | Lakes in vistas, and the owner's eye-level pond reference (R-OI), vs O12 (no water rendering yet) | no water in default presets or SC-ART until the O12 render ADR; R-OI's water statistics are inputs to Q2 and that ADR (§10) | O12 (M4); Q2 |
| C20 | Piece readability vs distance (pieces not countable beyond about 16–62 m) | silhouette-scale features and palette carry identity at distance; LOD hand-off unchanged | AD-8 |
| C21 | Thin silhouettes (spires) fatten at coarse LOD | one LOD rule; castle silhouettes at 2–8 km added to B-RES and B-FAR sweeps; optional coverage byte (ADR 0005 §5) | B-RES, B-FAR |
| C22 | A neural upscaler (the reference's TGSR 2.0 uses "a tiiiiiiny neural network" [READ R-TQ, TG-260923]) vs G-A6 | not adopted; TAAU stays analytic; any learned runtime component needs a G-A6 ruling ADR | — (decided) |
| C23 | Autonomous testing (G-A2) vs a subjective look | objective gates automated; owner review at milestones only, as rule 9 does for audio | AD-1 to AD-8 |
| C24 | The M3b prototype vs the look arriving in M5 | M3b is a mechanics prototype with direct sun and a minimal display transform (ADR 0024 §19); no look item gates it; its AD-8 review and SB-16 are of form, building rules and feel only (§19) | ADR 0024 §19 |
| C25 | The owner's machine vs tier reference machines | the owner's RTX 4080 review is the final judge of the look (AD-8; owner item 20); tier timing verdicts stay on reference machines (M8) | AD-8; M8 |
| C26 | Persisted `MaterialId`s vs a load-bearing id order | bands with gaps; no renumbering in place; migration only by ADR (§8 item 3) | `material_lint`; schema ADR |
| C27 | Two wetness designs (a D function vs an S plane) | one model: S inside the simulation window, D beyond, the GPU rain map display only (§7.1); AD-10 and ADR 0024's PL-22 share one specification | the planned weather, time of day and wetness ADR |
| C28 | Reference UI conventions vs originality | our own ghost, selection and brush display; no radial menus (§18; ADR 0024 §13.1) | AD-7 |
| C29 | Measured animation curves vs originality | defaults from our own spring model with values unlike the samples; measured values only as principle ranges (§2.1) | AD-7 |
| C30 | Frame-seeded cosmetics vs replay and photo mode | seeds from t and stable ids (§1.1) | GX-16, AD-11 |
| C31 | Living-world bounds vs visible presence | AD-11 upper bounds and AD-13 presence | AD-13, AD-8 |
| C32 | Weathering planes vs ME-6 | packed layout, sparse blocks, age sweep (§7.1); measured | ME-6 |
| C33 | Tilt-shift evidence conflicts and its edge ratio depends on the measure (0.37–0.42 vs 0.07–0.10 [MEAS R-TB K10]; the owner's night tilt-shift reference 0.098, with CoC radii of 0.0123 and 0.0050 of the screen height at top and bottom [MEAS R-OI §3.2]) | diorama DoF specified as CoC radius ÷ screen height; R-VA's bands advisory; R-OI's values a sweep input; default at the first full AD-8 review (M5 exit) | AD-12, AD-8 |
| C34 | The reference walk camera at about door-top height vs our character | camera at the character record's eye height; door-height grammar for buildings only (§13) | ADR 0024's character data |
| C35 | Measured phase palettes vs our own presets | advisory phase bands only, flag never fail (§3.4); the owner's reference frames fall outside them in both directions and are recorded, not banded (C36) | AD-6, AD-8 |
| C36 | The owner's reference frames vs the store-shot and timelapse bands (brighter mid-tones, the cottage frame more chromatic, a teal night with pink-red accents [MEAS R-OI §3.1]) | bands unchanged; R-OI's values recorded beside them (§3.4); the owner decides at AD-8 whether presets move toward them (Open items 12); never a swatch (AD-7 (iv)) | AD-8 |
| C37 | Eye-level DoF vs leaf detail and the references' far field, which shows no resolved blur | frame cap 0.003 (never above 0.003, the references' smallest near-field blur under every edge selection), far asymptote 0.001 (the lead's choice; R-OI's far rule gives 0.002, the upper end of an unresolved estimate, kept as a sweep point), character and tool target ≤ 0.5 px; the leaf-detail bound (about 0.0018) is reported, not enforced, and the sweep includes a cap of 0.001; the canopy kept fraction reported at each tier's frame rows (§5) | B-DOF-EYE, AD-12, AD-8 |

**Cost of new presentation work** (none measured; lavapipe gives counts only; budget rows are
ARCHITECTURE §8.1 [ALLOC SYN §5.2]):

| Feature | Pass and budget row | Cost source | Decided by | Tier fallback |
|---|---|---|---|---|
| DoF, look transform, LUT blend, dithering, local lights in froxels, rain display map; far height-fog term | "Lighting, atmosphere, post" (PF-12) | §6.1's rows (allocations and assumptions; none measured) | B-L8 (M5 counts), B-L6 (M8) | §6.1's degradation order; far term off |
| Dynamic snow channel, boundary darkening, weathering drivers, canopy fade, foliage transmission (§6 item 19) | P4 (0.4 / 0.5 / 0.5 / 0.3 ms) | not measured | PF-5 per pass (M8) | off per tier preset |
| Fireflies, chimney smoke, motes, pollen, birds, puffs, debris | P6 particles (1.0 / 1.2 / 1.0 / 0.5 ms; HIGH-120 cut to 0.45 ms) and GPU cosmetic simulation (0.5 / 0.8 / 1.5 / 0.3 ms) | not measured | PF-5; AD-11's meters | counts per preset |
| Weathering planes (§7.1) | world pool and RAM; P4 terms | 0.375–0.500 B per surface voxel [DERIVED ADR 0023]; P4 not measured | ME-6 (M4), PF-5 | planes are simulation state; P4 terms off per tier |
| Ambient animals | P2 (1.0 / 1.0 / 0.8 / 0.5 ms); GM-2 (100 characters ≤ 1.5 ms on MID) | not measured | B-ANIM-1, GM-2 | counts per preset |
| Vista rings | world and lighting pools; P3 steps | §12 item 8 (geometry only) | B-RES, B-L14, B1 | far rings coarsen |

### 17. Owner review (the visual quality bar) and originality review

1. **When:** M3b (form and building rules only, during ADR 0024's M3b owner run); the first full
   review at the M5 exit (the static SC-ART scenes, HP-1's builder-view part and HP-6); RV-1 after
   M4b and M5 (HP-1's swoop leg, HP-2, HP-8, HP-9, SC-ART-11 to -13 and AD-10's fixtures); M9
   (final, every hero path, within SB-19); and whenever the owner asks. AD-8 is a review, not an
   exit gate before M9; a "revise" verdict creates work items.
2. **What is committed:** PNG renders of the SC-ART scenes that exist (up to SC-ART-13) under
   `docs/art/reviews/<date>/`, each with its provenance JSON (§3.2), the `art_stats` report
   (AD-6 flags highlighted) and the capture commands. Never any reference-game image.
3. **Live run:** the owner-run script family of ADR 0024 §17 (`tools/owner/<milestone>/`: a
   PowerShell script, checklist and results template) includes the look review; there is no
   separate `tools/art-review/` script. It builds from source with the pinned toolchain, runs
   each SC-ART scene and hero path on the owner's RTX 4080, which is the final judge (owner item
   20), and writes a machine and display description (GPU, driver, display model, HDR state,
   brightness setting as the owner reports it). A run on the Intel UHD iGPU is optional and
   informative only (ADR 0024 §17). Agents prepare; the owner runs and reports.
4. **Record:** `docs/art/reviews/<date>/review.json` holds, per scene: accept or revise, the
   owner's notes in their own words, the originality answer (AD-7 (iii)), and the display
   description. Agents write it only from the owner's words and never mark a review passed
   themselves.
5. **Agents** may view renders and report objective results; they never claim the look "is
   cozy", "is beautiful" or "looks like Tiny Glade" (proposed AGENTS.md rule 10, A2).
6. **Originality review** (AD-7 (iii)) asks of every SC-ART render at each AD-8 review, and per
   release of a region preset, the world castle rules and the building kit: "Would a player who
   knows either game recognise a specific place, asset, building, kit piece or screen?" If yes, the
   content changes. No SC-ART camera or hero path reproduces the composition of a reference
   screenshot or of one of the owner's reference images (R-OI) (subject, framing and time of day
   together). The automated half: provenance JSON on every `docs/art` image; a denylist lint for
   reference proper nouns (for example "Tarnished", "Erdtree", "Lands Between", "Tiny Glade") over
   material, preset, building-rule, generator and player-facing text data; and palette provenance
   (AD-7 (iv)). The reference `dominant_colours` committed with `stats.json` (A24) are numbers, not
   images, and serve only as the lint's input; R-OI's `dominant_colours` for the owner's four frames
   join them on the same terms, and the owner's images are never committed. Common words that the
   reference uses as terms (such as "grace", "runes", "demigod") are reviewed by the owner in
   context, not linted. Engineering documents may name the references.
7. **Hero moments (item 20):** ADR 0024 §17.1 homes them: ten scripted paths HP-1 to HP-10 (the
   owner asked for 5–10) as `HeroPath` records with automated captures and the HM checks. This
   ADR supplies their look checks (GX-13 on every path; AD-13 on HP-1, HP-3 and HP-6) and their
   place in AD-8 (item 1).
8. **The owner's verdict is the final gate.** The objective checks are necessary; the owner may
   reject any scene or path whose metrics pass. Each rejection becomes a new metric where one can
   be defined.

### 18. Not adopted

- Pixel or golden comparison with reference images; committing any reference image.
- GPU generation of collidable structure (D1, D23, ADR 0009); the reference generates on the GPU
  in real time [READ R-TQ, TG-INT].
- Authored textures and UV-mapped clutter (G-G3, GX-10). LUT images are used neither by the
  default look nor by any reference scene (GX-10 counts assets per reference scene); an optional
  game-supplied LUT is not built now.
- Recorded samples as the default audio (rule 9, ADR 0016); the reference records its sounds
  [READ R-TQ, TG-231129].
- A neural upscaler (C22). Tony McMapface (§6 item 4).
- Levitation or scripted supports (§11, §13).
- Tilt-shift outside the overhead builder view (§5; owner item 5).
- Eye-level blur at the owner's references' own near-field level (about 0.007 of the screen height
  [MEAS R-OI §3.2]) or above §5's cap; any tilt of the eye-level focal plane (§5).
- A blue shadow split-tone by default, and a rim-light term for foliage (§6 items 5 and 19).
- Any colour or model measured in the owner's reference images as a palette entry or asset of ours;
  bands and ranges from them are advisory statistics (§3.4, §4, AD-7 (iv)).
- A non-voxel horizon impostor (§12).
- Non-physical GI or sky multipliers as style (§6 item 2).
- Radial menus and the reference's UI conventions (dashed-then-solid footprints, white outlines,
  a brush drawn as a core plus a falloff ring); ADR 0024 §13.1 specifies our own (C28).
- Animation defaults equal to the reference's measured samples (§2.1, C29).
- Cosmetic effects seeded by the frame index (§1.1, C30).
- Tilt-shift in photo mode below the builder pitch θ_min, unless the owner grants an exception
  (§5).
- Wetness as a GPU-only state inside the simulation window (§7.1, C27).
- The reference's walk camera at about door-top height; our camera uses the character's eye
  height (§13, C34).

### 19. What M3b's building prototype will and will not show

M3 brings P0–P4, direct sun and debug views (SYN §6); M3b adds a P7 UI pass and a minimal display
transform on M3's direct sun (ADR 0024 §19); lighting, atmosphere, post and presets arrive in
M5. The M3b prototype shows vx-build v0's masonry on the lattice, element sizes, tint variants
(if vx-build v0 realises them; §20.1 item 2), the sculpture view, the `MaterialId` order rule and
the order in which things are built, but not the look. No look item gates M3b. This ADR's M3b
items (§20.1 item 3) are the vx-build rule lint (AD-4), the tint-rule tests, B-REP-MASONRY's M3b
run (AD-5), the AD-7 (i), (ii) and (iv) lints and the AD-8 form review; ADR 0024's SB-16 is a
review of form, building rules and feel, not of light (C24). Soft worn edges, moss and time of
day are first cut at M5 for the engine, with their sandbox parts on the M4b+ track; the
cold-start pipeline is a first cut on the M4b+ track (§21).

### 20. Amendments (applied at integration with revision 3, before ADR 0024's)

The exact texts were applied in revision 3's integration commit (`f734640`), except A2 (AGENTS.md
rule 10, which waits for the owner's confirmation, Open items 2) and A3's `docs/art/` row (added
with the first owner look review); their texts are in §20.2. The working file is not kept. The
applied texts went in before ADR 0024's amendments, as ADR 0024's revision 2 plans (its §22,
coordination point 6), so every anchor is quoted from the repository as it stands. ADR 0024's
amendments then merge into the places both ADRs change: ARCHITECTURE §3's vx-gen, vx-render and
vx-test rows, the §4 diagram, §5.4 (ADR 0024 changes its physics row), §10 and §11; ACCEPTANCE §2,
§4.5, §6 and §7; STATUS's risks; the ADR README; and `milestones.json`. The G-G1 rows are this ADR's
alone. Numbers at repository commits `0fb3317` and `e02129e`: ACCEPTANCE §4.11 and §7 items 20–22;
ARCHITECTURE §11 items 22–25; README open questions 26–31; ADR 0024 continues from ACCEPTANCE §4.12,
§7 item 23, ARCHITECTURE §11 item 26 and README open question 32. Summary:

| # | Document and place | Change |
|---|---|---|
| A1 | AGENTS.md §1, "Originality" bullet | "Details: ADR 0023 (in preparation)." → "Details: ADR 0023." |
| A2 | AGENTS.md §2, new rule 10 (needs the owner's approval, as it records a standing bar) | the visual quality bar: objective checks (gates AD-1 to AD-5 and AD-9 to AD-14, the advisory AD-6, AD-7's lints) and the owner's review (AD-8, AD-7 (iii)) |
| A3 | AGENTS.md §4 layout | `docs/research/art/` (with A24) and `docs/art/` (with the first review) |
| A4 | ACCEPTANCE §3 | G-G1 wording; G-G8 in the G-M6 row's empty right cells |
| A5 | ACCEPTANCE §5 | G-G1 row; new G-G8 row |
| A6 | ACCEPTANCE §4.11 (new) | AD-1 to AD-14 and notes (§3.3); ADR 0024's criteria follow from ACCEPTANCE §4.12 |
| A7 | ACCEPTANCE PF-11 | W-VISTA horizon views added; thresholds and fallbacks unchanged |
| A8 | ACCEPTANCE PF-12 | DoF, the look transform, region LUT blending and dithering at every time-of-day keyframe including golden hour, with §6.1's allocation and degradation order; LOW and MID golden hour unproven until B-L8; thresholds unchanged |
| A9 | ACCEPTANCE §2 | W-VISTA and SC-ART rows; masonry, castle and penumbra fixtures |
| A10 | ACCEPTANCE §6 | AD ids in the Y, P and N rows |
| A11 | ACCEPTANCE §7 | items 20–22 |
| A12 | ARCHITECTURE §1 | G-G1 row; new G-G8 row |
| A13 | ARCHITECTURE §3 | vx-render, vx-light, vx-gen, vx-material and vx-test rows; vx-build's duties (§7, §8, §12) go into the vx-build row that ADR 0024 adds (§20.1 item 1) |
| A14 | ARCHITECTURE §4 diagram | P7 line |
| A15 | ARCHITECTURE §5.4 | id-space and pairs rows (G-EV kept); invariants; TODO; the physics row is left to ADR 0024 (`Masonry`) |
| A16 | ARCHITECTURE §8.1 | lighting note: includes DoF, the look transform, region LUT blending and dithering, allocated per §6.1; DoF is never charged to the reserve; a paragraph on where the new presentation work is charged |
| A17 | ARCHITECTURE §9 | retitle O1–O14; O14 row |
| A18 | ARCHITECTURE §10 | index row 0023 |
| A19 | ARCHITECTURE §11 | items 22–25 |
| A20 | ADR 0014 and ADR 0016 status lines; README status cells | superseded in part, by addition |
| A21 | Experiments | defined in this ADR's Verification; no other ADR body changes |
| A22 | `tools/progress/milestones.json` | short notes on M3, M4, M5 and M9 and the ADRs line; ADR 0024's amendments patch the file afterwards and keep these notes; its M3b entry carries this ADR's M3b items (§20.1 item 3) |
| A23 | STATUS.md "Known risks" | nine rows |
| A24 | `docs/research/art/`, `docs/research/prototypes/art-stats/`, `docs/research/prototypes/art-video/` | the three revision-2 notes and the five study notes (Context.4), `stats.py`, `stats.json`, the LOD and arithmetic check scripts, the revision-3 calculation scripts and the study scripts and small data; never images, audio or video |
| A25 | ADR README | index row, tags, abbreviations, O14 map row, open questions 26–31 |
| A26 | ACCEPTANCE §4.5 and §4.2 | GX-12 to GX-16 after GX-11; ME-6 after ME-5 (§3.3) |
| A27 | ACCEPTANCE §5 | the G-G8 row names AD-1 to AD-14, GX-12 to GX-16 and ME-6 |
| A28 | ARCHITECTURE §3 | the `weather` module (`SunState`, `WeatherState`, their Commands) joins vx-sim's duties; a `vx-fx` row only if the cosmetic-effects ADR adopts the crate |
| A29 | ARCHITECTURE §5.3 | no text change: ADR 0021 §3 already decides that weather rides the epoch as a later part when the simulation reads it; `SunState` and `WeatherState` are read by the simulation (§1.1), so the environment part is requested as freeze item F4 (§20.1 item 19) |
| A30 | ADR 0014 status line | superseded in part, by addition: one cloud transmittance map for every consumer, the path tracer included (GX-14); local lights in-scatter in the froxels (§6.1) |

The draft's A22 (flagship scope text for ADR 0024) is dropped: ADR 0024 §1–§3 and §21 now hold
the scope; the changes ADR 0024 needs from this ADR are listed for its author (cross-ADR list
below, §20.1).

Committed study scripts keep their scratch paths byte for byte, as records of the runs (`stats.py`'s
SHA-256 is cited in the Context table and in R-VA); `docs/research/prototypes/README.md` maps the
scratch directories. They are not runnable from the repository as committed.

#### 20.1 Cross-ADR list: what ADR 0024 and other ADRs take from this ADR

Revision 2's points (1) to (11), applied by ADR 0024's revision 3 and the living documents in
`f734640` (point 4 and replacement (e) superseded by it); kept as a record:

1. vx-build's row carries §7's tint rule and ≤ 4 materials per brick, §8's `MaterialId` bands and
   order, and §12's castle typology, ruins and stand test.
2. vx-build v0 realises tint variants, or B-REP-MASONRY's M3b run uses §7's tint function.
3. The M3b entry and SB-16 add this ADR's M3b items (rule lint, tint-rule tests, B-REP-MASONRY,
   the AD-7 (i), (ii) and (iv) lints, the AD-8 form review); SB-16 reads "form and building
   rules".
4. ADR 0024 §22's M5 gate (6) names ADR 0023's M5 items; the first full AD-8 review is at M5's
   exit and is a review, not a gate (§17 item 1).
5. The name is the owner's to give; the UI and font are a planned ADR's (ADR 0024 §2, the
   game-sandbox row, Follow-up 8).
6. ADR 0024 §21 drops "ADR 0023's proposed flagship scope (its amendment A22)".
7. The "if ADR 0023 keeps masonry" branches resolve to the masonry ADR.
8. Context: "Its supports are cosmetic" reads "Whether its supports carry simulated load is
   unknown [READ R-TQ §16.2]".
9. Its amendments cite A19 (not A18) and A22 (not A21).
10. SB-5 renders with the neutral record (AD-2, C14).
11. The M1 entry adds `phys_class` and the `MaterialId` bands (freeze item F1; item 20).

Exact replacements in ADR 0024's revision-2 text, found by the revision-2 check (all applied in its
revision 3, except (e), which it superseded):

- (a) "Its supports are cosmetic; ours must carry load." → "Whether its supports carry simulated
  load is unknown [READ R-TQ §16.2]; ours must carry load."
- (b) "ADR 0023's A18" → "ADR 0023's A19".
- (c) "ADR 0023's A21 notes" → "ADR 0023's A22 notes".
- (d) "form and generators" → "form and building rules".
- (e) Superseded by ADR 0024's revision 3, whose M5 gate (6) lists ADR 0023's M5 items and makes
  the first full AD-8 review a review, not a gate (point 4).
- (f) Delete "ADR 0023's proposed flagship scope (its amendment A22) is an input to it."
- (g) "working name until ADR 0023 names it" → "working name until the owner names it".

Points added by revision 3:

12. ADR 0024 §22's M1 entry defines freeze items F1 to F8; this ADR cites them by number
    (items 19 and 20).
13. ADR 0024 §23.2 holds the canonical traceability table; §21 here is its cross-reference for
    the rows this ADR homes or references; `tools/progress/features.json` is generated from
    that table.
14. ADR 0024's numbers continue from this ADR's: ACCEPTANCE §4.12 to §4.14, §7 from item 23,
    ARCHITECTURE §11 from item 26, README open questions from 32.
15. Photo mode (ADR 0024 §13.5) keeps the camera constraints and DoF rules of the view it is
    entered from, so tilt-shift only from the builder view (§5); the path tracer and frozen t are
    §6 item 18's.
16. The weather toy (ADR 0024 §10.2) uses §7.1's single wetness model; PL-22 and AD-10 share one
    specification (C27).
17. The signature swoop (ADR 0024 §13.2) interpolates the DoF parameters of §5; juice (ADR 0024
    §13.3) and toys (ADR 0024 §10.1) take their look from §11 items 6–9.
18. The hero paths (ADR 0024 §17.1) carry this ADR's look checks (§17 item 7).
19. ADR 0021 is not edited here. Requested with deadlines in `docs/adr/README.md` (section
    "Amendment requests to ADRs in preparation", requests AR-01 to AR-12): freeze item F2, the
    BuildFx `EventKind` id (M1 gate 5; payload by M3b); freeze item F4, the environment part for
    `SunState` and `WeatherState` (id before the M1 freeze; layout by M4b or before the M5 exit,
    whichever comes first, since ADR 0024's revision 4); freeze item F5, the
    attribute-plane delta part (id before the M1 freeze; layout by M4); a statement that ADR 0021
    §7.3's α is the presentation clock of t (before the M1 freeze); the reset and line path for
    player replay (before M4b+ item 14). What lands after the M1 freeze comes by a superseding ADR
    (ADR 0021 §3 rule 2). ADR 0021 revision 7 answered AR-01 to AR-05 (`docs/adr/README.md`,
    "Answers from ADR 0021 revision 7"): F2 is `EventKind` 0x0100 in the event part `0x41`; F4 is
    part tag `0x45`, accepted with one change (a per-part layout version, not a format-number
    raise); F5 is part tag `0x50`; AR-04 is accepted with a clarification (the line comes with the
    first reset path's superseding ADR); AR-05 is accepted (§7.3).
20. ADR 0025 is not edited here. Requested the same way: freeze items F1 (`phys_class`), F3
    (`Masonry`) and F6 (versioned extension tables), and the `MaterialId` bands and order, tint
    variants sharing `phys_class` and ≤ 4 materials per brick (M1 gate 5); freeze item F7 (by
    M4b+); freeze item F8 (by M4b+, M5 and M6); the plane block layout and age sweep (by M4).
21. Requests from revision 4, filed the same way (`docs/adr/README.md`, requests AR-13 to AR-16). To
    ADR 0025: `albedo_var` defined as a LOD0 amplitude, its LOD-k behaviour left to the M5 render
    ADR (AR-13; M1 gate 5; no byte change); freeze item F8's M5 extension adds foliage transmission
    and its candidate chroma ramp, the dynamic snow channel's cover response by facing and a
    switchable-emitter flag (AR-14; by M5); AR-12's order rule also accepts a declared order among
    the tint variants of one family, needed only if B-LOD-MAT adopts a leaf-tint order (AR-15; M1
    gate 5; no renumbering). Water needs nothing now (an F6 extension after O12). To ADR 0027
    (resident and VRAM budgets re-derived from B-0009, in preparation; it restates ME-3) with
    ACCEPTANCE ME-3 (AR-16): state whether the per-column figure includes vegetation, and report a
    forested case beside B-REP-LIT without gating M1 (before B-VEG, M5).

#### 20.2 Texts not yet applied

Two amendment texts wait, so they are kept here verbatim.

**A2: AGENTS.md §2, rule 10** (waits for the owner's confirmation; Open items 2). Insert after the
line `     human listening pass.`:

```text
10. **Visual quality bar (ADR 0023; feature-list item 20).** The look is verified by objective,
    automated checks on our own generated reference scenes and fixtures (ACCEPTANCE §4.11: gates
    AD-1 to AD-5 and AD-9 to AD-14, the advisory report AD-6 and AD-7's lints) **and** by the
    owner's review of committed renders and a live run on the owner's RTX 4080, which is the
    final judge (AD-8). The objective checks are necessary; the owner may reject what passes
    them. A run on the integrated GPU is optional and informative.
    - Agents can view images but cannot judge taste: never claim that the look "is cozy", "is
      beautiful" or "looks like" a reference game; report the objective results and ask for the
      owner's review. Agents never mark an owner review passed.
    - Reference-game images and media derived from reference videos (frames, crops, audio) are
      never committed, never used as golden images and never compared pixel by pixel. Every
      image under `docs/art/` records its provenance.
```

**A3, second part: AGENTS.md §4 layout** (with the first owner look review, AD-8). Insert after the
line `  audio/             rendered .wav examples for human listening review`:

```text
  art/               our own reference-scene renders and owner look-review records (ADR 0023)
```

### 21. Owner feature list (2026-12-16T02:28:08Z): where each sub-feature lives

The owner asked that all 20 items go into ADR 0024 and this ADR, "phased into the milestone
plan". ADR 0024 §23.2 holds the canonical traceability table of every sub-feature, and
`tools/progress/features.json` is generated from it. This table repeats the 49 rows that this ADR
homes (bold) or cross-references; each sub-feature has one home section, and the other ADR points
to it. Milestones are those of ADR 0024 §22: M3b, M4b, the non-gating M4b+ track and the RV-1
review point. "First cut" is the first milestone at which the sub-feature runs; "Full" is where
it is complete; every row names its checks, or a TODO(threshold) with the experiment that sets the
threshold. "(own design)" marks behaviour the references do not show: our own design, constrained
by the measured reference (the result readable on the commit frame, no input lock, no structural
overshoot; §2.1).

| Id | Owner's item (paraphrased; verbatim in ADR 0024 §23.1) | Home (cross-reference) | First cut | Full | Checks |
|---|---|---|---|---|---|
| 0a | 0: builder feel, principles BF-1 to BF-9 | ADR 0024 §2.1 (here: §2.1) | M3b | M9 (SB-19) | PL-1; PL-6 (iii); PL-3; SB-16 |
| 1a | 1: golden-hour sun | **§6** (ADR 0024 §16) | M3 (direct sun at a set angle) | M8 | AD-2; PF-12; AD-1 |
| 1b | 1: soft bounce light | **§6** | M5 | M8 | GX-12 (iii); GX-5; PF-12 |
| 1c | 1: light shafts | **§6** | M5 | M8 | AD-13 (iii); GX-15; PF-12 |
| 1d | 1: dust motes | **§10** (ADR 0024 §4) | M5 | M9 | AD-13 (ii); AD-11; GX-15 |
| 1e | 1: cloud shadows | **§6** (ADR 0024 §24) | M5 | M8 | GX-14; PF-12 |
| 1f | 1: time-of-day control | **§6** (ADR 0024 §13.1) | M5 (engine); M4b+ (sandbox gesture and UI) | M5 (engine); M9 (sandbox gesture and UI) | GX-12 (i); GX-12 (ii); HM-1 |
| 2a | 2: aerial perspective | **§12** | M5 | M8 | AD-9; PF-12 |
| 2b | 2: haze and valley fog | **§6** | M5 | M8 | AD-9; GX-15; PF-12 |
| 2c | 2: castle silhouettes on cliffs | **§12** (ADR 0024 §21) | M2 (W-VISTA fixture castle; AD-14 first run) | M9 (vx-gen drives vx-build castles) | AD-14; AD-4; AD-7 (iii) |
| 2d | 2: long view distance | **§12** (ADR 0024 §24) | M2 (rings; per-tier distance, Q1 default a) | M8 (PF-11 on W-VISTA) | AD-9 (ii) TODO(threshold): B-RES, B-FAR (M2); ME-1; PF-11; ST-1 |
| 2e | 2: no visible LOD pop-in | **§12** (ADR 0024 §17.1) | M3 (transition event log) | M9 | GX-13 TODO(threshold): B-LOD-POP, M5; HM-3 |
| 3a | 3: per-voxel colour variation | **§7** | M1 (schema: phys_class, freeze item F1) | M5 | AD-13 (vi); AD-5; AD-4 |
| 3b | 3: soft worn edges | **§8** | M5 (engine); M4b+ (sandbox) | M5 (engine); M9 (sandbox) | AD-13 (vii); GX-13 TODO(threshold): B-LOD-POP; PF-12; AD-8 |
| 3c | 3: moss | **§7.1** | M5 (engine); M4b+ (sandbox) | M5 (engine); M9 (sandbox) | AD-10 |
| 3d | 3: wetness | **§7.1** (ADR 0024 §10.2) (own design) | M4b+ (S plane in the window, D beyond) | M9 (gloss at M5) | AD-10; ME-6; PL-22 |
| 3e | 3: soot after fire | **§7.1** (ADR 0024 §10.2) (own design) | M4 (soot plane written; char conversion) | M9 (reviewed at RV-1) | AD-10; ME-6 |
| 3f | 3: rubble that greens over time | **§7.1** (own design) | M4 (age plane written and persisted) | M5 (reviewed at RV-1) | AD-10; ME-6 |
| 4a | 4: wind in grass | **§9** | M5 | M9 | AD-11; AD-13 (i); GX-13 |
| 4b | 4: wind in trees | **§9** | M5 | M9 | AD-11; AD-13 (i) |
| 4c | 4: smoke | **§10** (ADR 0024 §7) | M4 (fire smoke in froxels) | M9 | AD-13 (viii); GX-15; AD-11; PF-12 |
| 4d | 4: water | **§10** (ADR 0024 §24) | M4 (O12 decided) | M9 (if O12 allows; Q2 b) | AD-10; GX-2; TODO(threshold): water criteria by B-MM-1 and the planned water render ADR |
| 4e | 4: birds | **§10** (ADR 0024 §15) | M5 | M9 | AD-13 (iv); AD-11 |
| 4f | 4: pollen | **§10** | M5 | M9 | AD-13 (v); AD-11 |
| 5a | 5: per-region palettes | **§14** | M2 (region tint sets) | M9 | AD-3; AD-6; AD-7 (ii) |
| 5b | 5: per-region grading | **§6** | M5 | M9 | AD-3; AD-1; PF-12 |
| 5c | 5: tilt-shift only in the overhead builder view | **§5** (ADR 0024 §13.5) | M5 | M8 | AD-12; AD-1 (iii), (iv); PF-12 |
| 6a | 6: walls rise brick by brick along the stroke | ADR 0024 §8 (here: §2.1) (own design) | M3b (slice order) | M9 (settle motion on the M4b+ track) | PL-1; DE-3; SB-12; PL-2 |
| 6b | 6: roofs cascade | ADR 0024 §8 (here: §2.1) | M3b (slice order) | M9 | PL-1; SB-12; PL-2 |
| 6c | 6: trees grow with elastic overshoot | ADR 0024 §7 (here: §9) | M4b+ | M9 | PL-3; PL-2 |
| 7a | 7: voxel disintegration into material-specific debris | ADR 0024 §8.1 (here: §11) (own design) | M4b+ | M9 | PL-4; HM-2 |
| 8d | 8: gestures instead of menus | ADR 0024 §13.1 (here: §18) | M3b (keys and a one-level tool strip, a STUB) | M9 | PL-8; AD-7 (iii) |
| 9a | 9: doors where paths meet walls | ADR 0024 §7 (here: §13) | M3b | M4b (SB-14) | PL-11; SB-4; SB-14 |
| 9b | 9: stairs on slopes | ADR 0024 §7 (here: §13) (own design) | M3b (rule tests, SB-4; B-WALK-1 static part) | M9 (controller traversal SB-14 at M4b; PL-12 at M9 gate 6) | PL-12; SB-14 |
| 9c | 9: ivy | ADR 0024 §7 (here: §9) (own design) | M4b+ (static ivy) | M9 (growth) | PL-13 |
| 9d | 9: lanterns | ADR 0024 §7 (here: §6) | M4b+ (geometry) | M9 (lit at M5) | PL-14; GX-4; GX-8 |
| 9e | 9: paths that wear in where the character walks | ADR 0024 §7 (here: §7.1) (own design) | M4b+ | M9 (regrowth) | PL-15 TODO(threshold): B-WEAR-1 sets dE and k; ME-6 |
| 10a | 10: subtle camera nudges | ADR 0024 §13.3 (here: §14) (own design) | M4b+ | M9 | PL-16 (i) |
| 10b | 10: small particle puffs | ADR 0024 §13.3 (here: §11) (own design) | M4b+ | M9 | PL-16 (ii); AD-11 |
| 11 | 11: camera swoop from the builder view into third person | ADR 0024 §13.2 (here: §5) (own design) | M3b (to the free camera, non-gating) | M9 (DoF presets at M5, AD-12) | PL-17 |
| 13d | 13: collapse driven by structural integrity | ADR 0024 §10.1 (here: §11) (own design) | M4 | M9 | PL-20 TODO(threshold): B-TOY-1 sets X; DE-1; PH-1 |
| 15a | 15: photo mode | ADR 0024 §13.5 (here: §5) | M5 (engine); M4b+ (sandbox gesture and UI) | M8 (GX-7); M9 (sandbox gesture and UI) | GX-16; AD-12 |
| 15b | 15: optional path tracer in photo mode | **§6** (ADR 0024 §13.5) | M5 (lavapipe correctness) | M8 (GX-7) | GX-16; GX-7 |
| 16a | 16: rain that wets surfaces | ADR 0024 §10.2 (here: §7.1) (own design) | M4b+ | M9 (gloss at M5) | PL-22; AD-10; GX-2 |
| 16b | 16: fire that spreads | ADR 0024 §10.2 (here: §7.1) (own design) | M4 (fire field, B-FIRE-1) | M9 (soot and smoke) | PL-23; DE-1; HM-7 |
| 17c | 17: presentation pacing and degradation order | **§6.1** (ADR 0024 §16) | M4b+ | M8 | PF-12; AD-11; PH-4 |
| 20a | 20: 5–10 scripted camera paths (HeroPath records) | ADR 0024 §17.1 (here: §17) | M3 (gate 6: traversal-lite on W-TG-L) | M9 (HP-1..HP-10) | HM-1 |
| 20c | 20: objective checks (frame times, pop-in, flicker, clipping) | ADR 0024 §17.1 (here: §12) | M3 (HM-2 runner) | M9 | HM-3 TODO(threshold): B-LOD-POP sets tau_pop, M5 sets tau_f; HM-2; HM-4; HM-7 |
| 20d | 20: the owner's review on the RTX 4080 as the final judge | ADR 0024 §17 (here: §17) | M3b (SB-16) | M9 (SB-19) | HM-6; HM-1; SB-19 |

## Consequences

- **The goal set changes:** G-G1 becomes technology only and G-G8 holds the art direction and
  world reference, with fourteen criteria (AD-1 to AD-14) plus GX-12 to GX-16 and ME-6. No
  performance or destruction criterion is weakened; PF-11 and PF-12 become stricter (more
  workload, every time-of-day keyframe including golden hour).
- **Schema items before the M1 freeze:** freeze item F1 (`phys_class`) and the `MaterialId` bands,
  alongside ADR 0024's `Masonry` value (freeze item F3), requested from ADR 0025, and the ids of the
  environment part and the plane-delta part (freeze items F4 and F5), which ADR 0021 revision 7
  reserved (tags `0x45` and `0x50`; §20.1 items 19 and 20). Missing the freeze would make per-piece
  variation cost N² pair-table rows or need a contract change later.
- **Contract cascade (README rule 5):** `vx-material` is not started, so `phys_class` and the
  id bands rebuild nothing now. After the M1 freeze the same change would rebuild vx-gen,
  vx-world, vx-struct, vx-fields, vx-light, vx-render, vx-audio-synth and vx-audio-prop
  (ARCHITECTURE §3), and vx-build once it exists.
- **New engine work:** the look transform, DoF, dithering, sculpture view, emitter helper and
  lint, `MaterialId` order and band lint, local lights in fog, `art_stats` and SC-ART captures,
  the world castle design generator and LOD-direct realisation, and the CI stand test; and from
  the feature list: `SunState` and `WeatherState` with their Commands, one cloud transmittance
  map, shafts and motes, region LUT blending, the weathering planes and their age sweep, wind
  sway, the cosmetic effects of §10 and §11, and the unflagged pop detector.
- **Content carries much of the look:** tint assignment, palettes, presets, building-rule style
  and id order. Content adapts to ME-3 and to O3, not the reverse.
- **The look arrives in M5.** The M3b prototype shows form and building rules only (§19).
- **Owner time is required** at M3b, the M5 exit, RV-1 and M9 (AD-8, AD-7 (iii)), and for the
  live runs on the owner's machine.
- **Risks:** O7 may not deliver rounded bevels within its rule (escalation by ADR, §8);
  vegetation may stay chunky if B-VEG rejects both layers; MID and HIGH vista ring counts may be
  lower than the world reference wants; golden hour raises the frequency of the most expensive
  shadow case; the default-look content may widen O3's LOW gap (not measured, §7); DoF and local
  lights in fog are charged to an allocation that is full on paper (§5, §16); one-sided finishes
  are over-represented at coarse LOD (§8); the GPC talk, the most important primary source on
  Tiny Glade's rendering, is unread.
- **New risks from the feature list:** on current estimates §6.1's rows exceed PF-12 at noon on
  LOW and MID and, at the upper end of its range, on HIGH (3.71–3.95 / 5.16–5.60 / 5.31–5.60 ms
  against 3.6 / 5.1 / 5.4 [DERIVED ADR 0023]) and more at golden hour, so §6.1's degradation
  order (the low-sun fallbacks, then DoF) may reduce LOW and MID until B-L8 and B-L6 measure;
  the weathering planes may exceed ME-6's 0.5 B per surface voxel if their blocks are not sparse
  in practice; MID and HIGH do not hold 10 km at the planned LOD on current estimates (C5), so
  the vista distance is per tier.
- **Repository growth:** each owner review commits up to 13 PNGs at 1920×1080 plus JSON.

## Verification

### Reference scenes (our own generators and building rules; seed + commands + camera + presets)

| Id | Scene | Camera | Time of day (journaled) | Checks |
|---|---|---|---|---|
| SC-ART-1 | Hamlet of cottages and walls on a meadow | builder, default DoF; also captured at the builder's diorama strength | golden hour | AD-1, AD-4, AD-6 (both builder edge-sharpness bands), AD-13 (vi), (vii), AD-8 |
| SC-ART-2 | The same hamlet | third person, eye level, the eye-level DoF at its default and at B-DOF-EYE's sweep points | noon | AD-1, AD-4, AD-6 (P3 flag), AD-12, B-SMOOTH style scene, B-DOF-EYE, AD-8 |
| SC-ART-3 | City street with lit windows and lanterns | third person, eye level | night | AD-1, AD-6 (night hue flag), AD-8 |
| SC-ART-4 | Castle on a spur, from its wall walk, terrain to 10 km (W-VISTA) | vista, deep focus | golden hour | AD-1 (iii), landmark legibility and vista framing (§12 item 6), AD-8 |
| SC-ART-5 | Winter: the hamlet under static generated snow (no ice: O12); a second capture in falling snow once weather exists (M5) | builder, then third person at eye level | clear day; snowfall | AD-1, AD-6 winter band, snow cover by facing against §10's advisory curve (report), AD-8 |
| SC-ART-6 | Forested ruins with moss, ivy and flowering climbers | third person, eye-level DoF | overcast | AD-6 (with the canopy-silhouette rows), AD-12, B-VEG A/B and memory leg, AD-8 |
| SC-ART-7 | Destruction aftermath: masonry rubble, fresh and then weathered fractures, dust | third person | clear day; captured fresh and after weathering | AD-6, AD-8 (the destroyed state) |
| SC-ART-8 | SC-ART-1 in the sculpture view | builder | golden hour | light and geometry without palette; AD-8 |
| SC-ART-9 | Material swatch gallery (every default material and tint variant, emitters at equal luminance) | fixed | studio sky | `material_lint`, emitter luminance, AD-7 (iv), AD-8 |
| SC-ART-10 | Shaft fixture: a barn interior with a gap in the roof, dust density on | third person | golden hour | GX-15, AD-13 (ii), (iii), AD-8 |
| SC-ART-11 | The hamlet after rain: roofed and open cells | builder and third person | overcast, then clear | AD-10 (wetness), GX-2 |
| SC-ART-12 | Timber district after fire: soot, char, smoke | third person | clear day | AD-10 (soot), AD-13 (viii), AD-8 |
| SC-ART-13 | Rubble field captured at ages 0, τ_green and 5 τ_green | third person | clear day | AD-10 (greening), AD-8 |

Plus the penumbra fixture (AD-2) and, for B-LOD-MAT, SC-ART-1, -2 and -4 at LOD1–LOD3 against
4× supersampled LOD0. Third-person scenes use a static proxy body until characters exist (M4b).
No SC-ART camera reproduces a reference screenshot's composition (§17 item 6). The hero paths
HP-1 to HP-10 are ADR 0024's (§17.1 there).

**Scene availability.** Each scene is captured from the first milestone at which its content
exists, and a gate that names SC-ART scenes runs on the scenes that exist: SC-ART-1, -2, -8 and
-9 as vx-build v0 realises them from M3b (direct sun; the M3b form review of AD-8); SC-ART-5 when
vx-build realises static snow on built matter; SC-ART-7 from M4b; SC-ART-10 from M5; SC-ART-11 to
-13 from RV-1 (M4 and M4b content); SC-ART-3, -4 and -6 when the world-plan build and vx-gen
realise a city street, W-VISTA terrain and ruins (by M9). AD-1, AD-4 and AD-6 at M5 run on the
scenes that exist then. B-LOD-MAT runs at M3 on §8's fixtures (skins, joints, the one-sided
finish case) and adds SC-ART-1 and -2 from M3b and SC-ART-4 when W-VISTA exists.

### Experiments and workloads defined here (pre-registered; none run)

| Id | Question | Rule or report | Milestone |
|---|---|---|---|
| B-REP-MASONRY | ME-3 with the default presets on the masonry and castle fixtures (§7) | presets meet ME-3 or the content adapts | M3b on vx-build v0's fixtures; complete by the M5 exit |
| B-LOD-POP | calibrate GX-13's τ_pop (§12 item 8); the injected switches include `albedo_var`'s change at a LOD boundary (§7) | 0 false positives on transition-free paths; ≥ 95% detection of injected switches at the visibility threshold [ALLOC ADR 0023] | M5; display resolution at M8 |
| B-LOD-MAT | id-order rule vs an exposed-material-preferring LOD rule (§8); a canopy fixture's leaf-tint drift and its content remedies (§8 item 4) | adopt the latter by ADR only if FLIP improves ≥ 15% with no new per-voxel data; tint remedies are content rules, with no contract change | M3 (the canopy fixture when leaf cards exist) |
| B-VEG | O14 (§9): (a), (b) and (c′) voxel leaf cards against (c) | owner's blind A/B preference; cost within the M5 allocation; LOW and HIGH-120 density 0 for (a) and (b); memory per hectare per tier under the ring cubes for every candidate, (c′) within LOW's pools and ME-3; E_oc at D/64–D/16 at matched D beside §3.4's band (report); geometry and shading verdicts reported separately | M5 (counts, bytes), M8 (ms) |
| W-VISTA | vista workload (§12 item 8) | ring and step counts here; ms on real GPUs; ring count by §12 item 8's rule, asserted by AD-9 (ii) | M2 (counts), M8 |
| B-SMOOTH style scenes | report beside O7's inputs (§8 item 1): masonry, roof tiles (a 45° roof at 3 m), faceted rock, a rounded boulder, a conical turret roof, a smooth foliage volume; shading and outline at 720, 1080 and 1440 lines | O7's rule unchanged | M5 |
| B-DOF-EYE | eye-level DoF strength (§5) | captures of SC-ART-2 and HP-2 at each tier's frame rows: the frame cap at 0.001, 0.002 and 0.003 of the screen height, each with the far asymptote a at 0.001 and 0.002 where a ≤ the cap (five pairs, the defaults 0.003 and 0.001 among them), and none (a = 0, no eye-level blur); calibration captures at 0.004 and 0.007 with a = 0.002, never defaults; the canopy fixture's kept fraction of the leaf-scale outline at every point; AD-12 holds at every candidate pair; the owner picks both defaults at the first full AD-8 review | M5 |
| B-L8 vista case | golden-hour W-VISTA case and the default sun radius (§6) | O8's rule unchanged; horizon-angle map evaluated | M5 (counts), M8 (ms) |
| B-L14 vista case | VSRC pages for the extra rings (§12 item 8) | O9's rule unchanged; counts feed the ring rule | M5 |
| B-RES, B-FAR additions | castle silhouettes at 2–8 km; W-VISTA ring counts | rules unchanged | M2 |
| Stand test | generated structures stand (§12 item 5) | 0 detachments, 0 L1, L1.5 and certified L2 failures | M4b (vx-build designs), M9 (ruins and towns) |
| LOD-direct report | direct vs downsampled realisation (§12 item 5) | report; threshold by the world-plan ADR | before M9 |
| B-STR-2 re-run | default-look content on O3 (§7) | extra data point; a miss re-opens O3 by ADR | M3b (if B-STR-2 ran without vx-build content) |

### Automated checks and when they start

1. **M1:** schema tests for `phys_class` (freeze item F1) and the id bands, and for the ids this ADR
   requested and ADR 0021 revision 7 reserved (freeze items F4 and F5); the ADR 0020 §9 LOD
   function's exhaustive test (already planned) plus a regression test that reproduces §8's id-order
   results (skin below core: 1.00 exposed skin share at LOD1–LOD3; mortar above stones: joints gone
   by LOD2; the one-sided finish case with §8 item 3's side-face shares for both id orders).
2. **M2:** DT-10 on new generator programs; W-VISTA ring counts in B-RES and B-FAR (AD-9 (ii)'s
   expected counts); AD-14 on W-VISTA's fixture castle; region tint sets (5a) in the schema
   tests; B-STR-2 as §7 states.
3. **M3:** `art_stats` oracle tests (§3.2), sculpture view, B-LOD-MAT on §8's fixtures; the
   `HeroPath` record and the HM-2 runner (ADR 0024 §17.1) on a static traversal path over
   W-TG-L; the LOD transition event log (2e).
4. **M3b:** vx-build rule lint (AD-4); tint-rule tests; B-REP-MASONRY's M3b run (AD-5) with its
   GX-4 leak check; AD-7 (i), (ii), (iv) lints; the M3b form review (AD-8) on the scenes that
   exist.
5. **M4 and M4b:** the age and soot planes written and persisted, including the age sweep across
   a save and load beyond the wrap (ME-6; AD-10's round trip; M4 exit); fire smoke in the
   froxels; `Masonry` fracture with PH-1 = 0 and the stone-cluster requirement (the masonry ADR;
   vx-struct at M4, built structures at M4b); the stand test on vx-build designs (M4b).
6. **M5:** SC-ART-1 to -10 captures in the nightly lavapipe job on the scenes that exist; AD-1 to
   AD-3, AD-6, AD-9, AD-10 (freshness and moss, on the planes M4 delivers), AD-11, AD-12, AD-13
   (i)–(iii) and (v)–(vii), and GX-12 to GX-16; the GX-13 detector calibrated by B-LOD-POP;
   AD-2 neutral-record runs in B-L-correctness; B-SMOOTH style scenes; B-VEG; B-L8 golden-hour and
   vista cases (counts); B-REP-MASONRY complete; B-DOF-EYE's sweep captures; B-VEG's memory leg.
7. **RV-1:** SC-ART-11 to -13 and AD-10 (soot, rubble greening, wetness) on the M4 and M4b
   content; AD-13 (iv) on HP-3 and (viii).
8. **M7:** AD-3's VXP round trip (with `vx-ctl`).
9. **M8:** PF-11 and PF-12 per §6.1 at every time-of-day keyframe including golden hour and on
   W-VISTA, on reference GPUs; GX-13 at display resolution; the tier-preset ADR sets ring counts,
   which AD-9 (ii) then asserts.
10. **M9:** the stand test on world structures (ruins and towns); LOD-direct report; AD-14 on the
    world plan; GX-13 on every hero path; final AD-8 within SB-19.

### Owner review

As §17: committed renders with provenance and `art_stats` reports, the SC-ART scenes and hero
paths in ADR 0024's owner-run kit family `tools/owner/<milestone>/` (M3b, M5 exit, RV-1, M9) for
the RTX 4080 (the iGPU run optional), and a review record written from the owner's words. Agents
never mark AD-8 or AD-7 (iii) as passed.

### Verifying this ADR (AGENTS.md rule 8)

- An independent verifier checks every tagged number against its note (R-VA, R-TQ, R-WR, R-VB, R-VS,
  R-VX, R-TB, R-TA, R-OI) or repository source, every frame-to-millisecond conversion against its
  source's frame rate (trailers 60 fps, store clips 20 fps, timelapse 30 fps), every Tiny Glade
  technique claim against its URL, the owner quotes against the session transcript (ADR 0024 §23.1
  carries the feature list verbatim), the byte table of §7 against ADR 0020 §3, the readability
  table of §4, and the scripts of Checks run by re-running them.
- The verifier also checks that no amendment weakens a performance or destruction criterion, that no
  reference image or proper noun enters engine data, that no owner reference image or image derived
  from one is committed (R-OI), and that nothing contradicts the owner's feature list (§21).
- Acceptance additionally needs the owner's confirmation of rule 10 (A2) and of G-G8's wording.

### Checks run for revision 3 [MEAS ADR 0023]

Run on 2026-12-16 in the cloud container of AGENTS.md §3 (Python 3.13, `python3 -I`), from the
lead's scratch space, against repository commits `0fb3317` and `e02129e` (HEAD at the time of
writing). Scripts named for `docs/research/prototypes/art-stats/` are committed there (A24); the
others stay in scratch and their outputs are quoted in the text.

- `package_calc.py` (SHA-256 `eb54bcb3…5443a`): §6.1's sums and reductions; the plane layouts
  and age wrap of §7.1; the simulation-window cell counts; the 60 Hz conversions.
- `critic_calc.py` (SHA-256 `b2545c0a…a382318`): the LOW low-sun shadow range of §6 item 13; the
  unpacked plane size.
- `look_calc.py` (SHA-256 `31e35613…98fb75`): the night/day luma ratio; the three-ring shares of
  the world pool (§12 item 8), from R-WR's rounded per-ring values (+90–123 / +366–489 /
  +1,461–1,953 MB rather than §12's +92 / +366 / +1,464 and +122 / +488 / +1,952 MB);
  `numbers3.py` recomputes the MID and HIGH shares from the per-ring sizes (22.88–30.51 % and
  29.29–39.05 %), which round to the same 23–31 % and 29–39 %.
- `numbers3.py` (SHA-256 `250c414c…6e7cb0`): the door-height grammar of §13, the
  two-ring totals, 1,728 ÷ 450, the frame-to-millisecond conversions of §2.1 and the timelapse
  phase bands of §3.4 (each contains its study and check values).
- Revision 2's scripts re-run unchanged: `numbers.py` (`10aea232…b7db9`), `numbers2.py`
  (`139040bb…71f8e8`), `joint_lod_bedgrid.py` (`a296077e…0bc16c`) and the reviewer's
  `onesided_finish.py` (`81d0fe63…ef70`), whose side-face shares §8 item 3 now reports for both
  id orders.
- The R-VA correction of Context.4, run in the art scratch folder:
  `python -I -c "import json; d=json.load(open('stats.json')); [print(s['id'],
  round(max(sum(h[(j+k)%12] for k in range(3)) for j in range(12))/sum(h), 3), s['clip_white'])
  for s in d['shots'] for h in [s.get('hue_hist_30deg')] if h]"` (shown wrapped; run as one
  line).
- Owner quotes: compared with the session transcript; commit hashes and times with
  `TZ=UTC git log --date=iso-local -- AGENTS.md`.
- `check_amendments_0023.py` (revision 3; run on the working amendments file, not kept): every
  change applied in order to `0fb3317` and `e02129e` with unique
  anchors; the amended `milestones.json` parses; ACCEPTANCE §7 (1–22), ARCHITECTURE §11 (1–25)
  and the README open questions (1–31) stay consecutive; ACCEPTANCE's AD, GX-12 to GX-16 and
  ME-6 rows equal §3.3's up to the "ADR 0023 " prefix of cross-references (AD-8's references to
  owner item 20 and SB-19 differed in wording until revision 5); no prose line of either file is
  longer than 100 characters.
- Id collisions: `git grep` at `0fb3317` and `e02129e` finds no use of the new ids outside the
  ADR drafts (AD-9 to AD-14, GX-12 to GX-16, ME-6, SC-ART-10 to -13, B-LOD-POP, LP-n).
- After the fixes from the independent check of revision 3: `check_amendments_0023.py`,
  `numbers3.py` and the research-rule script re-run at both commits with the results above;
  `package_calc.py` §1 re-run for §6.1's note (i); a structure check of this file (prose lines
  ≤ 100 characters, no plan-local ids, section references) and a comparison of §21 with the
  rows of ADR 0024 §23.2.

### Checks run for revision 5 [MEAS ADR 0023]

**The independent verification of revision 4** (AGENTS.md rule 8; 2026-12-16, at repository
commit `300424a`): the lead's review workflow checked ADR 0023 revision 4 and ADR 0024 revision 3
in four dimensions (this ADR's numbers and owner scope, ADR 0024's claims and owner scope), each
by a reviewer and then by an adversarial verifier who re-checked every finding and looked for
missed ones. Its records stay in the lead's scratch space. For this ADR:

- **Numbers (19 checks), found correct:** the 11 committed `art-stats` scripts (SHA-256 values as
  cited; re-run, outputs as quoted, including §6.1's sums and reductions, §6 item 13's low-sun
  range, the night/day ratio and the ring shares); the R-VA correction (8 of 8 values); R-OI's
  `synth/scripts/derived.py` (output identical to `derived.txt`) and every DoF number of §5 and
  C37; §7's byte table against ADR 0020 §3's layout; §4's readability table; §6.1's 13 r04 rows,
  new rows, footnotes, sums and reductions; every §3.4 band against `numbers.py` and R-OI's
  outside-band values; §11's and §12's arithmetic; every frame-to-millisecond conversion; the
  cited R-OI, R-TB, R-TA, R-VB, R-VX, R-WR, R-VA, r04, SYN and ADR numbers; no frame geometry
  (R-F12) and no taste claim. §3.3 equalled ACCEPTANCE in 19 of 20 rows and §21 ADR 0024 §23.2 in
  45 of 49; the rest differed in wording only (A23N-4).
- **Owner scope (15 checks), found correct:** 13 owner quotes, verbatim and with their UTC times;
  the six AGENTS.md recording commits; AGENTS.md's 20 items against the owner's list; about 40
  Tiny Glade quotes and claims against the developer posts, the store page and the 80.lv
  articles; the Wikipedia claims; no performance or destruction criterion weakened; no reference
  image, frame or crop committed (under `docs/research` only the 12 renders of our own geometry,
  with provenance); no reference proper noun in `crates/` or `tools/`; the cross-references to
  ADRs 0020, 0021 and 0024, ACCEPTANCE, ARCHITECTURE and the README.
- **Not checkable here:** R-OI's numbers against the owner's images (never in the repository; the
  committed derived outputs were checked instead) and its by-eye count of lit openings; frame
  counts against the videos (media never committed; checked against the notes); the GPC talk and
  the longer video (YouTube's bot check); the Tony McMapface repository and the Steam API
  (refused by the proxy); GPU milliseconds and megabytes (estimates; no GPU here, and lavapipe
  timings are not GPU results); whether ref1 to ref3 are YouTube frames; taste (the owner's, at
  AD-8); owner runs.
- **Findings, fixed in revision 5** (none changes a decision, gate or threshold): numbers A23N-1
  (§3.4), A23N-2 (Consequences), A23N-3 (§6.1 note (e)), A23N-4 (§21 and AD-8 now word for word
  as ADR 0024 §23.2 and ACCEPTANCE), A23N-5 (Checks run for revision 3, `look_calc.py`); A23N-6
  was refuted. Owner scope a23-owner-01 (§20.1), -02 (ADR 0021 revision 7: Context, §1.1, §6 item
  14, §7.1, §20.1 item 19, Consequences, Verification), -03 (the R-OI tag), -04 (Context items 7
  and 8), -05 (as A23N-4), -06 (the "cozy" wording of R-WR and R-VA), -07 (R-OI's provenance),
  -08 (Context item 3; AGENTS.md's Scale bullet is the lead's). Found by the verifiers: the
  near-canopy band's derivation (§3.4), the revision-2 open-item count (Revision history),
  committed paths for committed scripts (§3.4, §4, §8 item 3), this record, the eye-level DoF
  ceiling as R-OI's one binding value (Context) and the eye-level ruling in the Status line. With
  ADR 0024's A24O-04: the owner's upload of the shorter video and the longer video's bot check
  (Context item 6, Open items 9).

**Checks run on revision 5's changes** (this container, Python 3.13.18, `python3 -I`):

- The 11 `art-stats` scripts re-run in `docs/research/prototypes/art-stats/` (exit 0); R-OI's
  `scripts/derived.py` (`6d06ae4a…943f30`) re-run in `docs/research/prototypes/art-refimg/synth/`,
  output identical to `derived.txt`. `look_calc.py` takes R-WR's rounded per-ring values for the
  three-ring shares; `numbers3.py` recomputes the MID and HIGH shares from the per-ring sizes
  (22.88–30.51 % and 29.29–39.05 %), which round to §12's 23–31 % and 29–39 %.
- Revision 4's arithmetic on R-OI's values, re-done: the 0.458–0.507 m tile at a 2.1 m door
  rescaled to a 2.0–2.2 m door is 43.6–53.1 cm (44–53 cm); the turret factor 0.64 ÷ 0.507 to
  0.67 ÷ 0.458 is 1.26–1.46; 14 × 1.2 to 20 × 1.5 is 16.8–30 voxels (17–30); s ÷ (8θ) gives
  35.7–39.5 / 53.6–59.3 / 71.4–79.0 m; the eye-level cap is 2.16 / 3.24 / 6.48 px at 720 / 1080 /
  2160 lines and a = 0.001 is 1.08 px at 1080 lines; the leaf bound 0.0018 is `derived.txt`'s.
- §21's first-cut, full and checks cells against ADR 0024 §23.2: 0 differences in 49 rows; §3.3
  against ACCEPTANCE after removing the "ADR 0023 " prefix: 0 differences in 20 rows.
- The owner messages of 01:10:56Z, 07:16:42Z and 07:52:48Z and the upload of 02:43:28Z against
  the session transcript, and its record of the bot-check redirect for the longer video (about
  02:34Z); AGENTS.md §1's history with `git log` and `git show` (f734640's Scale clause was not
  kept by the merge `99acceb`).
- The revision-2 check's record (scratch): 41 findings resolved, one partly, 20 new defects and
  one optional nit, 22 open items.
- `features.py --check` (75 records agree with the table) and `test_features.py`, every JSON
  under `docs/` and `tools/` loads, `git diff --check`, prose lines ≤ 100 characters, the
  relative links of the changed files, `cargo fmt --all -- --check`. Revision 5 adds no
  criterion, gate or experiment id; the finding ids `A23N-n` and `a23-owner-n` occur only in this
  ADR and occurred nowhere at `300424a`.

## Open items

1. **Watch the GPC talk** "Rendering Tiny Glades With Entirely Too Much Ray Marching"
   (W-GPC) before M5 names a DoF or GI method. The watch page redirected to a
   `www.google.com/sorry` bot check here (R-TQ: a site bot check; R-VA: the proxy refused the
   redirect); no workaround was attempted.
2. **Owner decisions:** rule 10 (A2); G-G8's wording; whether a mount is in scope; whether the
   city is populated (cost against GM-2 and PF-4); the game's name (the owner's to give, checked
   by AD-7 (ii)'s denylist). The owner's questions of 2026-12-16 that bear on this ADR take
   their defaults, each "default; owner-revisable (asked 2026-12-16)": **Q1** (a) per-tier view
   distance, revised by B-RES at M2 (§12 item 8); **Q2** (b) water only if O12 allows it, else
   shading-only puddles (§10); **Q5** (a) birds and UI silent until the ADR 0016 M6 revision
   (§10). Q3 and Q4 are ADR 0024's.
3. **O14** (vegetation) until B-VEG, with voxel leaf cards (c′) as a candidate (§9); **O12** (water)
   until B-MM-1 and its render ADR; R-OI's pond statistics are inputs to Q2 and that ADR (§10).
4. **TODO values:** emitter-luminance tolerance; look-transform LUT size; DoF method and its
   placement around TAAU; far height-fog term; B-LOD-MAT and B-VEG fixtures beyond SC-ART; the
   LOD-direct threshold (world-plan ADR); the opening-distance data source (M5 ADR). Thresholds
   still TODO, each with the experiment or review that sets it: GX-13's τ_pop (B-LOD-POP, M5); GX-12
   (iv)'s τ (B-ARCH-9); AD-9 (ii)'s ring counts (B-RES and B-FAR, M2 exit; final at M8); AD-13's
   presence counts and the magnitudes of its (vi) and (vii), the AD-6 drift tolerance, the default
   sun angular radius, the builder DoF band, the eye-level DoF defaults (B-DOF-EYE: the frame cap,
   never above 0.003, and the far asymptote) and the foliage transmission strength (the first full
   AD-8 review, M5 exit); `albedo_var`'s amplitude at LOD k (the M5 render ADR); θ_min for photo
   tilt-shift (M5); the water criteria (B-MM-1 and the water render ADR).
5. **Character data values** beyond the default height: ADR 0024 (B-WALK-1) and the planned
   character ADR (M4b entry; stage-0 values before M3b gate 4), including the riser cap (§13).
6. **Planned ADRs this ADR depends on**, with deadlines: weather, time of day and wetness (M4b
   entry or the start of M5's `SunState` work, whichever comes first; cloud coverage before the
   M5 exit); cosmetic effects and ambient life (M4b+ track start);
   vista and residency (M2 exit); character (M4b entry); world plan (M9 entry; castle and vista part
   by M5); masonry (before M4's fracture work); water render (after O12 at M4; before M9 if water is
   in scope); vegetation, O14 (M5); M5 render and lighting (M5); tier preset (M8); UI and font
   (before M9); player replay (before M4b+ item 14); start-up and cold boot (before M4b+ item 19);
   the ADR 0015 amendment for wetness and ignition (M4). Requests to ADR 0021, ADR 0025 and ADR
   0027: §20.1 items 19 to 21.
7. **Sources not reachable from this container:** the hosts that the proxy or the sites refused
   are listed in the R-TQ and R-WR notes. Claims that rest on those pages are marked as read
   through Wikipedia or not used.
8. **UI and font:** principles only in this revision (our own identity; no reference UI, AD-7);
   the font is data with its licence recorded (ADR 0024 §4); a UI and font ADR comes before M9.
9. **The owner's longer video** (W-YH) was not fetched: the owner invited the fetch (02:28:08Z),
   and YouTube's bot check refused this container. The shorter one (W-TL) was studied from the
   copy the owner uploaded (R-TB, R-TA). The longer one would add uncut timing distributions, undo
   behaviour and long idle stretches (wind, water, clouds, birds). An owner-supplied copy, as for
   the shorter video, would unblock it; it follows the same handling rules (scratch only, derived
   media never committed).
10. **Size of this ADR:** about 258 KB (252 KiB, `wc -c`) at revision 5, about 240 KB (237 KiB) at
    revision 4 and about 200 KB at revision 3, over the lead's aim of about 170 KB per ADR file
    (Revision history). The lead accepts it or orders §15 and §16 cut to cross-references.
11. **Depth of field at eye level** (the owner's ruling after revision 3, 2026-12-16; AGENTS.md §1:
    "eye-level blur is fine, keep it subtle"): decided in revision 4 (§5, AD-1 (iii), AD-12, the cap
    from R-OI); the defaults in force are a frame cap of 0.003 of the screen height and a far
    asymptote of 0.001; the default strength is the owner's at the first full AD-8 review
    (B-DOF-EYE). Tilt-shift stays in the builder view.
12. **Owner decisions from the reference images (R-OI)**, each asked in plain language and answered
    only by the owner: which eye-level blur strength reads as subtle (a frame cap of 0.001, 0.002 or
    0.003 of the screen height, or none), and whether a ceiling above 0.003 (up to 0.004, which is
    above the references' smallest near-field blur under two of four edge selections) is acceptable;
    whether the background may soften behind a sharp character, and how far (a far asymptote of
    0.001, the default, or 0.002); whether vista presets stay sharp; whether the default night is
    teal or blue-violet, and whether pink-red window light counts as the warm accent; whether the
    default day presets move toward the references' brighter mid-tones and, in the cottage frame,
    higher chroma (C36); how strong aerial perspective is at eye level; whether leaf-scale foliage
    is worth about twice a tree's bytes (B-VEG); how far leaves and flowers are oversized; whether
    the roof-tile range extends to 55 cm; whether towers use 40 cm or 20 cm courses; how calm the
    tile jitter is; whether water belongs in the demo (Q2); whether the winter hero path is an
    eleventh path or replaces one (ADR 0024 §17.1).
13. **Vegetation memory.** Whether ME-3's 16 B per column includes vegetation is not stated in
    ACCEPTANCE; at 200 trees per hectare (an assumed closed woodland) trees add 5.6 B per column as
    solid crowns and 11.0–12.7 B as voxel leaf cards [DERIVED R-OI §3.4]. Requested of ADR 0027 (in
    preparation; it restates ME-3) with ACCEPTANCE ME-3 (§20.1 item 21; AR-16), before B-VEG (M5).

## Sources

Accessed 2026-12-16 by the research notes. Tiny Glade developer posts are on Steam
(`store.steampowered.com/news/app/2198150/view/<id>`). The two Steam trailers and the store
page's short clips (R-VB, R-VS, R-VX) are on TG-STORE.

| Key | Source | URL |
|---|---|---|
| TG-STORE | Tiny Glade store page: description, requirements, screenshots | https://store.steampowered.com/app/2198150/Tiny_Glade/ |
| TG-230102 | Dev post, 2023-01-02: unified lighting, deferred shading, TAA | `<id>` = 3631620304671698760 |
| TG-2301P | Dev post, Jan 2023: paths, terrain and walls interact; paths become stairs | `<id>` = 3651890488940565185 |
| TG-230427 | Dev post, 2023-04-27: generator chains; lintels become arches and pillars; windows | `<id>` = 3682298662732600151 |
| TG-230802 | Dev post, 2023-08-02: ivy | `<id>` = 3651908241702917544 |
| TG-230824 | Dev post, 2023-08-24: ray-traced GI, continuous time of day | `<id>` = 3673302243803533512 |
| TG-231129 | Dev post, 2023-11-29: recorded sounds | `<id>` = 3887232108503707091 |
| TG-240130 | Dev post, 2024-01-30: glue systems, supports, merlons | `<id>` = 3977309173904464146 |
| TG-240530 | Dev post, 2024-05-30: photo mode that makes everything look tiny | `<id>` = 4156338670598989647 |
| TG-240602 | Demo 1.1.3, 2024-06-02: "tilt-shift photo mode" | `<id>` = 4156338670610637714 |
| TG-240827 | Demo 1.6.11, 2024-08-27: time-of-day UI | `<id>` = 4270062171537805463 |
| TG-240911 | Demo 1.7.10, 2024-09-11: tree see-through | `<id>` = 4612337645064844941 |
| TG-240913 | Dev diary, 2024-09-13: filters, "painterly", "sculpture"; water per glade, ice | `<id>` = 6903544142289577746 |
| TG-240918 | Demo 1.7.17, 2024-09-18: "intentionally soft"; sharpening off by default | `<id>` = 4708039771669986602 |
| TG-241216 | 1.11, 2024-12-16: 32,768 lights; equal luminous power | `<id>` = 527581130405184887 |
| TG-250729 | 1.14 notes, 2025-07-29: subtle bloom, brightness adaptation, GI fixes, DoF fixes, sky dithering, edge damage, levitation effect | `<id>` = 561377319446381083 |
| TG-260711 | Dev diary, 2026-07-11: each plank its own piece; "touchable" | `<id>` = 684131849711125776 |
| TG-260923 | 1.16, 2026-09-23: "very potato" GI in a BVH; SDSM; froxel fog and controls; snow control; SDF brick LOD ("brickitis"); grass system; TGSR 2.0 | `<id>` = 692021394394841187 |
| TG-261008 | 1.16.5a, 2026-10-08: photo-mode filters are LUT images | `<id>` = 714540659097207738 |
| TG-INT | 80 Level interview with the developers, 2024-05-30 | https://80.lv/articles/exclusive-tiny-glade-developers-discuss-bevy-proceduralism-publishers-cozy-games |
| TG-WIN | 80 Level, procedural windows and plaster damage, 2023-09-14 | https://80.lv/articles/procedural-windows-in-pounce-light-s-tiny-glade-get-an-upgrade/ |
| OP-2016 | 80 Level interview with A. Opara, 2016-12-20 | https://80.lv/articles/realistic-procedural-architecture-for-games/ |
| OP-2018 | 80 Level report on Opara's GDC 2018 talk, 2018-05-22 | https://80.lv/articles/creativity-of-rules-and-patterns/ |
| W-TONY | Tony McMapface repository (developer's own) | https://github.com/h3r2tic/tony-mc-mapface |
| W-GPC | GPC talk (not watched) | https://www.youtube.com/watch?v=jusWW2pPnA0 |
| W-TL | "Tiny Glade Timelapse: French Village 10H", the owner's shorter video (R-TB, R-TA) | https://www.youtube.com/watch?v=JYEiXxkCae0 |
| W-YH | The owner's longer video (not fetched: a bot check; Open items 9) | https://www.youtube.com/watch?v=YH6xfesGurc |
| W-ER | Wikipedia, "Elden Ring" | https://en.wikipedia.org/wiki/Elden_Ring |
| W-SOTE | Wikipedia, "Elden Ring Shadow of the Erdtree" | https://en.wikipedia.org/wiki/Elden_Ring_Shadow_of_the_Erdtree |
| W-MF | Wikipedia, "Miniature faking" (cites Held et al. 2010, https://doi.org/10.1145/1731047.1731057, not read) | https://en.wikipedia.org/wiki/Miniature_faking |
| W-AP | Wikipedia, "Aerial perspective" | https://en.wikipedia.org/wiki/Aerial_perspective |
| W-GH | Wikipedia, "Golden hour (photography)" | https://en.wikipedia.org/wiki/Golden_hour_(photography) |
| W-PIC | Wikipedia, "Picturesque" | https://en.wikipedia.org/wiki/Picturesque |
| W-SUB | Wikipedia, Burke's "Philosophical Enquiry" | https://en.wikipedia.org/wiki/A_Philosophical_Enquiry_into_the_Origin_of_Our_Ideas_of_the_Sublime_and_Beautiful |
| W-APP | Wikipedia, "Jay Appleton" (prospect–refuge) | https://en.wikipedia.org/wiki/Jay_Appleton |
| W-REP | Wikipedia, "Repoussoir" | https://en.wikipedia.org/wiki/Repoussoir |
| W-LYN | Wikipedia, "The Image of the City" | https://en.wikipedia.org/wiki/The_Image_of_the_City |
| W-HILL | Wikipedia, "Hill castle" | https://en.wikipedia.org/wiki/Hill_castle |
| W-SPUR | Wikipedia, "Spur castle" | https://en.wikipedia.org/wiki/Spur_castle |
| W-CONC | Wikipedia, "Concentric castle" | https://en.wikipedia.org/wiki/Concentric_castle |
| W-OKLAB | B. Ottosson, "A perceptual color space for image processing" (matrices checked by self-tests, page not fetched) | https://bottosson.github.io/posts/oklab/ |

## Supersedes / Related

- **Supersedes in part:** ADR 0014 §8, by addition (look transform, DoF, dithering, §6; one cloud
  transmittance map for every consumer and local lights in the froxels, §6.1, A30). ADR
  0016 §1, by addition (e(v) and the acoustic records indexed by `phys_class`, still shared by
  physics and audio under G-EV, §7). ACCEPTANCE G-G1's row and its coverage note (A4, A5). Only
  the older ADRs' status lines change (A20).
- **Not amended here:** ADR 0015 §2. The `Masonry` semantics and the stone-cluster requirement of
  §11 reach ADRs 0012 and 0015 through the masonry ADR, as ADR 0024 plans.
- **Related:** ADR 0005 (O7, `has_sdf`, LOD rule), ADR 0006 (pool-full coarsening, 10% reserve),
  ADR 0007 (`LodPolicy`, rings), ADR 0009 (generator, LOD-direct, O3), ADR 0010 (far edits), ADR
  0011 (P0–P7, GPU cosmetic only), ADR 0012 (structural stages for the stand test), ADR 0013
  (O12), ADR 0014 (lighting), ADR 0015 (fragment floor), ADR 0016 (acoustic records and e(v)
  indexed by `phys_class`), ADR 0017 (seed and journal), ADR 0019 L5, L8, L26, L29, ADR 0020 §3
  and §9, ADR 0021 (epoch parts, §7.3's α; requests in §20.1), ADR 0022 L37, ADR 0025 (material
  schema, in preparation; requests in §20.1). ADR 0024 (in preparation) owns the flagship scope,
  vx-build, the masonry lattice, M3b, M4b, the M4b+ track and RV-1, the character data, the
  owner-run kit, the hero paths and the canonical feature table (its §23.2).

## Revision history

- **Revision 1 (2026-12-16).** First draft. Two independent reviews: `review-4.json` (19
  findings, 1 high) and `review-5.json` (23 findings, 2 high).
- **Revision 2 (2026-12-16).** Resolves all 42 findings (each applied as proposed or with a
  stated modification; none rejected). Main changes: the owner's words separated from AGENTS.md's
  wording and the lead's interpretation; tilt-shift only in the overhead builder view; presets
  hold presentation only, and time of day, weather and season are journaled simulation state;
  the fixed neutral record; AD-1 keeps invariants and P3 becomes advisory AD-6 flags; bands are
  measured ranges rounded outward; masonry on ADR 0024's lattice; ≤ 4 materials per brick and
  `MaterialId` bands; vista ring arithmetic; the stand test; a wider originality review; AD-8 a
  review with the RTX 4080 as the final judge; supersession records; §21 placeholders for the
  owner's feature list. An independent check found 41 findings resolved (one with an optional
  nit), one partly, and 20 new defects; revision 3 fixes all 22 open items.
- **Revision 3 (2026-12-16).** Integrates the owner's feature list of 2026-12-16T02:28:08Z with
  ADR 0024's revision 3, under the lead architect's binding plan and rulings. What changed and
  why:
  - **Status:** owner scope Accepted as owner instruction; engineering decisions Proposed until
    their gates; the owner's questions Q1, Q2 and Q5 take their defaults, marked
    owner-revisable.
  - **Feature list:** every sub-feature that touches the look has one home here or in ADR 0024
    (§21; ADR 0024 §23.2 canonical), a first cut, a full milestone and checks with thresholds or
    a TODO(threshold) naming its experiment. New sections and criteria: see the header's
    "Decides" line, §3.3, §16 (C27 to C35), §20 (A26 to A30) and §20.1.
  - **Evidence:** five study notes (R-VB, R-VS, R-VX, R-TB, R-TA) with independent checks whose
    corrected values replace the originals; frame-to-millisecond conversions at each source's
    frame rate; behaviour the references do not show is labelled our own design.
  - **Revision-2 check fixes:** all 22 open items (the partly resolved finding, the 20 new
    defects and the optional nit), among them the one-sided finish values and the M1 test's
    expected values (§8 item 3), 1,728 units (§11), scene availability per milestone, the
    B-REP-MASONRY scope, the cross-ADR list with ADR 0024's contradictions (a)–(g) (§20.1), and
    owner quotes cited from the session transcript.
  - **Corrections found while integrating:** ADR 0021 §3 already decides the weather-in-epoch
    question, so A29 changes no ARCHITECTURE text and the environment part is requested as freeze
    item F4; two extra rings total about 1.64 GB on MID (not 1.63); storeys on a 2.1 m door
    reach 4.2 m with the check's 2.0 DH.
  - **Re-anchored** at repository commit `0fb3317` and re-checked at `e02129e`: ACCEPTANCE §7
    items 20–22 and README open questions 26–31; ADR 0021 and ADR 0025 are not edited, and what
    this ADR needs from them is requested with deadlines (§20.1).
  - **Trimmed:** revision 2's check list, the unreachable-host list (now in the R-TQ and R-WR
    notes) and the revision history.
  - **Fixes from the independent check of revision 3:** AD-9 (ii) checks each tier's view
    distance against the ring counts recorded from B-RES and B-FAR (2d); AD-13 (vi) to (viii)
    check that per-voxel colour variation, worn edges and smoke are present, the first two in
    debug views so that shading cannot pass them (3a, 3b, 4c); §3.4 states what each timelapse
    band was measured on (the study's warm points on 480 × 270 box-filtered frames); §6.1 shows
    the LOW rows its sums use, with note (i); the wetness count is 921,600 columns, not cells; the
    restyle delay is 2–10 s of video, about 4–18 min of play; debris life, puff limits, the
    overshoot shell and the riser cap cite their one home in ADR 0024; row 9b follows
    ADR 0024 §23.2 (first cut M3b); §20.1 item 8 uses (a)'s "carry simulated load"; photo mode's
    tilt-shift only from the builder view (§5, §20.1 item 15); §12 item 6's tags; the checks name
    both commits; the amendment requests give ADR 0021's revision and the superseding-ADR route
    after the M1 freeze, and the debris classes requested of ADR 0025.
  - **Size:** about 199 KB at integration, over the lead's aim of about 170 KB per ADR file. §3.3's
    criteria and §21's rows must equal ACCEPTANCE's and ADR 0024 §23.2's text, and §15 and §16 keep
    the crate, milestone and budget-row assignment of each capability in one place; whether to cut
    §15 and §16 to cross-references is the lead's decision (Open items).
- **Revision 3, integration fixes (2026-12-16, after `f734640`).** The integration review's R-01
  to R-10 (R-08 kept by decision) and an independent check of those fixes (F-01 to F-11): the A1
  row, the §20 timing and §20.2 (A2 and A3's second part, not yet applied, kept verbatim), the
  amendment requests moved to `docs/adr/README.md`, the research notes' line counts, K1–K14, the
  scratch-path note. The owner's ruling after revision 3 (eye-level depth of field) is recorded as
  an interim note in §5 and Open items 11; revision 4 applies it. Still not independently
  verified as a whole.
- **Revision 4 (2026-12-16).** Applies the owner's ruling after revision 3 ("eye-level blur is fine,
  keep it subtle"; AGENTS.md §1) and the study of the owner's four reference images (R-OI; the
  images are never committed): a subtle untilted DoF in the third-person and first-person presets
  with a frame cap of 0.003 of the screen height (never above 0.003, from R-OI), a far asymptote of
  0.001 (the lead's choice; R-OI's far rule gives 0.002, kept as a sweep point; both defaults chosen
  at M5 from B-DOF-EYE's sweep) and sharp subjects (§5, AD-1 (iii-a) and (iii-b), AD-12; vista deep
  focus and builder-only tilt-shift unchanged); R-OI's values recorded beside §3.4's bands without
  widening them, and canopy-silhouette rows; element sizes for turret tiles, quoins, string courses,
  voussoirs, exposed stone, chimneys, lobes, leaf clusters, leaves, flowers, climber stems, snow
  caps and cliff facets, and §4's LOD statement corrected to ADR 0020 §12 (§4); a neutral default
  shadow tint, foliage transmission, and the night and accent hues as owner decisions (§6);
  per-piece tint statistics and `albedo_var` beyond LOD0 (§7); voxel leaf cards as O14 candidate
  (c′) with their measured bytes, memory shares and LOD behaviour, and B-VEG's memory leg (§8, §9);
  snow by facing, falling snow and the pond as Q2 input (§10); C36, C37, B-DOF-EYE, §20.1 item 21
  (requests AR-13 to AR-16) and Open items 11–13. Every R-OI number is a corrected value (checks
  CC-1 to CC-15 and CF-1 to CF-12; the synthesis check CS-1 to CS-13). Not yet independently
  verified.
- **R-F12 for third-party frames (2026-12-16).** This ADR quotes no absolute frame position, so
  no quote changed. R-VA's row now says that its two SHA-256 values are those of the files that
  produced its numbers and points to the trimmed files' record in
  `docs/research/prototypes/art-stats/README.md`. No rule or number changed.
- **Revision 5 (2026-12-16; with ADR 0024's revision 4).** Applies the lead's decisions on the
  independent verification of revision 4 at `300424a` (Verification, "Checks run for revision 5").
  No decision, gate or threshold changes. What changed:
  - **With ADR 0024's revision 4:** the owner's eye-level depth-of-field ruling of
    2026-12-16T07:52:48Z joins the owner scope in the Status line; the engine-side first cuts of
    1f, 3b and 3c move to M5 (`SunState` and its Commands, the P4 edge-wear term, AD-10's
    freshness and moss), with their sandbox gestures and UI on the M4b+ track (§1's M4b+ entry, §6
    item 14, §7.1, §8 item 7, §15 rows 38, 43 and 50, §19, §21 rows 1f, 3b, 3c and 15a); AD-10's
    freshness and moss gate at M5 exit (7) (§3.3; Verification items 6 and 7, with AD-13 split as
    its gate column says); HP-1's swoop leg at RV-1 (§17 item 1, AD-8); the weather ADR's
    deadline (§6 item 14, Open items 6) and freeze item F4's layout deadline (§20.1 item 19);
    "(own design)" on rows 10a, 10b and 11.
  - **This ADR's numbers:** ref4's best 90° hue window (0.5991) moves to §3.4's outside-band
    table, at the floor (A23N-1); the noon PF-12 risk holds on LOW and MID and on HIGH only at the
    upper end of its range (Consequences; A23N-2); §6.1 note (e) says r04 gives no MID bloom value
    (A23N-3); §21 rows 2d, 4d, 20a and 20c and the AD-8 row word for word as ADR 0024 §23.2 and
    ACCEPTANCE (A23N-4, a23-owner-05); the revision-3 checks name the rounded ring values
    `look_calc.py` takes (A23N-5). A23N-6 was refuted; no change. The near-canopy band is
    R-OI's advisory band, wider than its measured values rounded outward, and §3.4 says so; the
    revision-2 check left 22 open items (41 resolved, one partly, 20 new defects and one optional
    nit); §3.4, §4 and §8 item 3 cite the committed `art-stats` scripts, not scratch paths.
  - **Owner scope and wording:** §20.1's revision-2 points marked applied by ADR 0024's revision
    3 and `f734640`, point 4 and replacement (e) superseded (a23-owner-01, ADR 0024's A24O-05);
    ADR 0021 revision 7's answers to AR-01 to AR-05 (tags `0x45` and `0x50`, `EventKind`
    `0x0100`, α as the presentation clock) in the Context, §1.1, §6 item 14, §7.1, §20.1 item 19,
    Consequences and Verification (a23-owner-02); the R-OI tag gives a region only on our own
    renders (a23-owner-03; ruling R-F12); the Context lists the owner's images message
    (07:16:42Z) and eye-level ruling (07:52:48Z) verbatim as items 7 and 8, the video upload of
    02:43:28Z and the longer video's bot check in item 6 and Open items 9 (a23-owner-04); item 3
    records that the merge `99acceb` kept AGENTS.md's "overhead views" (a23-owner-08; AGENTS.md
    is the lead's); R-OI's values are advisory except the eye-level DoF ceiling of 0.003 of the
    screen height, which binds (Context, the README's R-OI tag; the lead's decision 6).
  - **Research notes:** R-OI's provenance says the images are video frames (YouTube player
    controls in ref4) and marks ref1 to ref3's source as an assumption (a23-owner-07), and its §10
    records this verification; R-WR and R-VA call "cozy" a candidate and an inference
    (a23-owner-06). `docs/STATUS.md` and `docs/adr/README.md` follow.
  - **Verification:** "Checks run for revision 5" records the verification of revision 4 and the
    checks run on this revision's changes (the lead's decision 9). Not yet independently verified.
