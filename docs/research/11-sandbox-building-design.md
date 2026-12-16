# Design research: sketch-style procedural building in a destructible voxel world

- **Scope:** research input for the flagship-demo ADR (cozy building-and-destruction sandbox,
  owner instruction of 2026-12-16) and the playable building prototype milestone. Mechanics only.
  Nothing here is a decision; recommendations are marked as such and need the lead's ruling.
- **Compiled:** 2026-12-16 by a research subagent against repository commit `609f37c`. The
  repository was not modified.
- **Companion:** the look (lighting, materials, palette, post) is covered by the art-direction
  research in `docs/research/art/techniques.md` (input to ADR 0023). This
  file does not repeat it.
- **Originality guardrail.** We study Tiny Glade's *mechanics* to learn what makes gridless
  building feel good. Our demo has its own name, visual identity (ADR 0023), UI, procedural rules,
  assets, audio and levels. No Tiny Glade asset, building, UI layout, piece design, sound or glade
  is copied. Where a Tiny Glade rule is cited, the transferable *principle* is what we take.

## 0. Evidence tags and method

House tags (docs/adr/README.md "Evidence tags") are used for every number:
`[MEAS rNN]`, `[EST rNN]`, `[EST c-xxx]`, `[ALLOC ...]`, `[DERIVED ADR NNNN]`, `[READ ...]`,
`[SNIPPET ...]`, `[RECALLED ...]`. Two local forms:

| Tag | Meaning |
|---|---|
| `[DERIVED DR §x]` | Arithmetic done in this design research from tagged inputs or from stated assumptions; the command is in §7 |
| `[ASSUMPTION DR]` | An input chosen here (dimensions, unit sizes); not a fact about any engine or game |

For claims about Tiny Glade (same classes as the art research):

| Class | Meaning |
|---|---|
| **[C]** | Confirmed by a developer-authored source (Steam store page, Pounce Light Steam posts, the developers' interview answers). Quoted with URL. |
| **[C-3P]** | 80.lv's own text reporting a developer statement (the embedded tweets were not readable). |
| **[I]** | Inference by this report, reasoning given. Not a fact about Tiny Glade. |

For papers: `[READ abstract]` = the publisher/author abstract was read (via Semantic Scholar or
arXiv); `[SNIPPET S2-TLDR]` = only Semantic Scholar's machine-generated one-sentence summary was
available, which is weaker than an abstract; `[RECALLED]` = from memory, unchecked. **No full
text of any SIGGRAPH/TOG paper in §2 could be read** (see §7 access log); claims about their
internals beyond the abstract are marked `[RECALLED]`.

---

## 0.1 Key findings (summary)

1. **Tiny Glade's building is a set of many small rule-based generators reacting to a
   parametric design, with no physics.** Confirmed rules: path through a building → door; raise a
   building → columns and beams; high walls → lintels become arches and pillars; wide arches get
   pillars; elevated pieces get brackets, supports and pillars that re-adapt; everything stays
   editable; unsupported stairs *levitate by magic* [C]. Support is cosmetic there; in our engine
   it must be structural (§1).
2. **"No failure states" plus "everything simulated" is achievable only as verify-then-place**:
   the generator proposes, the engine's own structural stack (ADR 0012 L0/L1/L1.5, L2 as a
   fixed-latency job) certifies, a bounded deterministic reinforcement ladder fixes, and matter is
   placed only after the certificate. Destruction then happens only through explicit tools or
   simulated events (§3c). On the default profile an L2 certificate costs ≈ 19 ticks for a 10 m
   wall and ≈ 94 ticks for a 10 m tower if L2 cost scales linearly with nodes (an assumption)
   [DERIVED DR §3c from EST c-dest F4 and ADR 0019 L5].
3. **ADR 0010's Morton-ordered slicing plus ADR 0012's per-slice L0 can make a half-built
   structure detach and fall during construction** (a slice can add matter whose only support
   arrives in a later slice). Construction needs a support-ordered slice sequence, a
   "construction anchor" rule, or temporary supports (Deuss et al. 2014 study exactly this
   construction-sequence problem) (§3e.3). This is a new finding against accepted ADRs.
4. **No current `EditOp` can place gridless masonry.** ADR 0020 §7 shapes are sphere, capsule and
   axis-aligned box with one material per op. A rotated or curved wall with stone/mortar pattern
   needs a new op variant (a placement of precomputed bricks). `EditOp` is `#[non_exhaustive]`, so
   this is an additive ADR revision; N3 bake is too slow for construction (§3d, §3e).
5. **Mortar joints at real scale are sub-voxel**: a 10 mm joint is 0.4 voxel. Joints are ≥ 1 voxel
   (2.5 cm), so units must be "chunky" (which the art direction wants anyway). With a 16 × 8-voxel
   unit pitch (37.5 × 17.5 cm stone + 2.5 cm joint) the mortar face fraction is 18.0%, close to
   real brickwork's 17.2% [DERIVED DR §3d].
6. **Align every bed joint with a horizontal engine-brick face** (course pitch 8 or 4 voxels,
   joint in layer y ≡ 7 mod 8). Walls are vertical, so this works for *any* gridless plan shape,
   and the BCG's vertical bonds then *are* the bed joints, the main masonry failure planes. Without
   it, bed joints drift through engine bricks and bond strength beats in a 1.4 m pattern
   [DERIVED DR §3d].
7. **What the ADRs allow for joint-following fracture:** mortar as its own material is allowed;
   the bond-strength rule for mixed-material faces is unspecified; `PhysMaterial.pattern` has no
   joint-following pattern and the `vx-material` schema freezes at the end of M1 (now in progress),
   so adding a `Masonry` pattern is cheap now and needs an ADR later (§3d).
8. **Brick counts:** a 10 × 3 × 0.6 m wall touches 2,250–3,255 engine bricks (all-full when
   lattice-aligned, 1,035 full at 45°); a 5 m diameter, 10 m tower with a 4 m conical roof touches
   15,986; a 4-tower, 4-wall castle ≈ 77 k > DE-3's 64 k envelope [DERIVED DR §3e]. Apply cost
   alone fits DE-3 (wall 1–3 ticks, tower 5–14 ticks); generation cost is **not measured** and, if
   it resembled r05's terrain generator, would be 10× the apply cost [DERIVED DR §3e].
9. **Masonry costs memory:** mortar makes every full brick mixed: ≥ 80 B per full brick instead
   of 0 B. A tower's B8P payload goes from 0.76 MB (one material) to 1.53–2.09 MB (2–4 materials)
   [DERIVED DR §3e from ADR 0020 §3 layout].
10. **Design intent must be simulation state**; voxels are its realisation. Editing a damaged
    design is a three-way merge (old realisation, current world, new realisation): only pristine
    voxels follow the design, damage and rubble persist. `BrickId` generations cannot track
    provenance (ADR 0006 §1: presentation-only, u16); use regenerate-and-compare or a
    simulation-owned plane (§3b).
11. **Undo = compensating commands resolved inside the simulation** (journal stays append-only);
    rewind (checkpoint + replay) is a tool, not the default (§3g).
12. **Cameras never touch simulation** (R1, ADR 0007 §3). Keep the buildable glade inside the
    96 m simulation window so the builder and free cameras need no focus-point coupling; the
    third-person character is the focus point elsewhere. `vx-anim`, `vx-entity`, `vx-platform`
    and `vx-nav` have no milestone yet (ARCHITECTURE.md open item 14) and become prerequisites of
    a playable prototype (§3f, §4).

---

## 1. Tiny Glade's building mechanics: confirmed versus inferred

Sources read: the Steam store page (S2), 116 Pounce Light Steam posts (S3), the 80.lv interview
(S1) and 80.lv news items (S6). URLs per quote. Tweets, the GPC rendering talk and the developer
site were not readable (§7).

### 1.1 Product promise [C]

Steam store page, https://store.steampowered.com/app/2198150/Tiny_Glade/ (fetched 2026-12-16):

> "Explore gridless building chemistry, and watch the game carefully assemble every brick, pebble
> and plank, adapting to your whim. Draw a path through a building? A door pops up! Raise the
> building? Columns and beams line up to support it."
>
> "There are no wrong answers or failure states. You can change your mind at any time, and
> whatever you make will look cozy out of the box."

Interview (S1, https://80.lv/articles/exclusive-tiny-glade-developers-discuss-bevy-proceduralism-publishers-cozy-games,
30 May 2024): Opara calls it "more of a toy box for making dioramas"; Stachowiak: "there was
indeed something slightly enchanting about those procedural walls that would just rearrange
themselves … It's just tangibly pleasant to watch something being built up in front of your
eyes."

### 1.2 Mechanics table

| Mechanic | Confirmed statement (quote, URL) | Inferred [I] | Transferable principle for us |
|---|---|---|---|
| Gridless strokes | "The terrain is drawing-based, just like paths and walls" (2023-01-24, https://store.steampowered.com/news/app/2198150/view/3651890488940565185). "We made walls respond to how quickly they're being drawn, so you easily get both smooth and sharp corners" (2023-02-17, https://store.steampowered.com/news/app/2198150/view/3669907614196390626) | Stroke speed selects corner sharpness in the curve fit | Stroke fitting is UI work; only its fitted, quantized result must be authoritative (§3a) |
| Shape helpers | Towers are "walls drawn in the shape of a circle: simply keep holding the mouse … after drawing a loop, and the game will straighten it for you" (2022-12-18, https://store.steampowered.com/news/app/2198150/view/3631620304671700800). "Five discarded prototypes later (😅), we now have dedicated circle and rectangle shapes! … as well as alignment and snapping helpers" (2023-03-21, https://store.steampowered.com/news/app/2198150/view/3681169040455721390) | — | Gesture recognition and snapping are UI aids; freeform stays primary |
| Robustness | "make sure it survives whatever you throw at it. For example, wall pasta! 🍝" (2023-03-21, same URL) | Self-intersecting, dense strokes must not break generators | Generator must be total over its input domain (§3c G1) |
| Roofs | "click its top, and a roof will pop up … Each roof can be tweaked, changing its profile and alignment" (2022-12-18) | Roof = parameter of the tower element | Roofs as element parameters, not separate objects |
| Door chemistry | Store page: "Draw a path through a building? A door pops up!" Windows "turn into doors atop a stone floor" (2024-03-14, https://store.steampowered.com/news/app/2198150/view/5970156536060713334); since 1.8.1 "the window will turn into a door if it's close to ground, water or a bottom of a building" (2024-09-24, https://store.steampowered.com/news/app/2198150/view/4708039771691220345) | Doors are derived features of (path, wall) or (window, floor) pairs, recomputed, not stored | Derived features computed from the design graph (§3b, §3c) |
| Interview on doors | "Can we just place the doors individually?" And five brainstorming sessions later, we're just like, "Doors – what does it mean?" (S1) | Derived features are hard to make controllable | Budget UX iteration for every derived feature |
| Arches and stairs | "paths and walls come together to form arches, or … stairs appear when a path climbs a steep hill" (2023-04-27, https://store.steampowered.com/news/app/2198150/view/3682298662732600151) | — | Feature rules triggered by geometric relations |
| Load-dependent supports | "when the wall is raised high, the wooden lintels and posts turn into stone arches and pillars to support the additional weight" (2023-04-27). 80.lv: the generator creates "pillars if the arch in the wall is too wide to support itself" [C-3P] (30 Sep 2022, https://80.lv/articles/anastastia-opara-s-procedural-wall-generator-now-has-pillars) | Thresholds are aesthetic rules, not mechanics | Same triggers, but thresholds from mechanics and verified (§3c) |
| Elevation and glue | "a more generic system for making buildings elevated … a set of systems that would 'glue' the pieces together. Thus, we automatically place brackets, supports and stone pillars, which will re-adapt if you move the elevated pieces"; roof seams "now will have a row of merlons" (2024-01-30, https://store.steampowered.com/news/app/2198150/view/3977309173904464146). 80.lv: players can "procedurally 'glue' two or more buildings together, getting one sizeable castle" [C-3P] (https://80.lv/articles/this-upcoming-game-lets-you-procedurally-glue-buildings-together) | Glue = seam-hiding rules at element junctions | In our engine glued buildings become **one structure** for the solver: larger L2 solves (§3c) |
| Interview on elevation | "Now that we can elevate buildings, they need to be supported. What if they overlap?" (S1) | — | Overlap and support are first-class generator problems |
| Unsupported pieces | "what should happen if all supports are deleted? … when stairs are unsupported, a magical effect will appear to help them levitate … stairs can be non-magically supported by many things, for example a building, a wall, even other supported stairs" (2025-07-29, https://store.steampowered.com/news/app/2198150/view/561377319446381083) | Supports are visual; nothing ever falls | **Our core difference:** removing supports is a destructive act with physical consequences (§3c G4) |
| Assembly granularity | "Just as walls are constructed from individual bricks, roofs are assembled from tiles" (2022-12-18). "Brick limit has been lifted from 1M to 2M", "Roof tile limit … from 128k to 256k" (1.11, 2024-12-16, https://store.steampowered.com/news/app/2198150/view/527581130405184887) | Pieces are instances, a per-glade budget exists | Our pieces are voxel matter; budget is bricks per DE-3 window and bytes (§3e) |
| Live editability | "All hills stay editable, can be changed at any time, and the affected structures will adapt on the fly" (2023-01-24). 80.lv: terrain editing aimed for it "to be easy to change your mind at any point and play around" (https://80.lv/articles/anastasia-opara-s-procedural-wall-generator-upgraded) | — | The design stays editable; realisation follows (§3b) |
| Incremental recompute | "the biggest improvement is doing computations only when and *where* necessary … drawing a path/terrain affects only some regions … and then only those cause walls … to recompute" (2024-03-14) | Spatial dependency tracking between elements | Regeneration scope from a deterministic spatial index (§3b) |
| Undo and history | "Added a contextual hint about undo/redo … the first time you erase or bulldoze a wall" (Demo 1.3, 2024-06-05, https://store.steampowered.com/news/app/2198150/view/4172101902784981264). "Save backups: renamed history.json.datetime.bak …" (1.13.0, 2025-03-08, https://store.steampowered.com/news/app/2198150/view/525336841073722747). "history could not be loaded" (1.8.3, https://store.steampowered.com/news/app/2198150/view/4705788605356030874). 80.lv: "refactored eraser replay that now works much faster" [C-3P] (https://80.lv/articles/a-look-at-procedural-tower-roofs-in-tiny-glade) | Saves are an edit history replayed through the generators | Our journal of Commands is the same idea with stronger guarantees (ADR 0017) |
| Cameras | Rotation and zoom pivot options "Cursor point", "Center point", "Center region" (1.11.2, 2025-01-15, https://store.steampowered.com/news/app/2198150/view/543346166601876515). First-person mode "under photo mode's camera categories … we don't check for collisions with what you've built" (2024-06-10, https://store.steampowered.com/news/app/2198150/view/4172101902802126989) | No third-person character | We need collision and a character (§3f) |
| Many generators | "there are a lot of algorithms and generators, each tailored to a specific element" (S1); "entire chains of bespoke procedural algorithms feeding into one another" (2023-04-27); generation "on the GPU and in real-time" (S1) | — | Many small deterministic generators with a common contract, not one grammar (§3b); ours run on the CPU (ADR 0002 §1) |

### 1.3 What is not known

- Generator internals (curve representation, stone packing, arch maths). The developers'
  technical breakdowns are in tweets that 80.lv embeds; twitter.com was refused in the art
  research session and was not retried here (§7).
- Whether "door pops up" is decided from path width, wall thickness, or path type. [I] It looks
  geometric.
- **No source mentions physical destruction, debris or rubble.** Ruins are drawn [C]: "We would no
  longer just create ruins -- suddenly we were building cozy cottages" (2022-12-18).

---

## 2. Academic and industry techniques

### 2.1 Shape grammars and CGA shape

- **Stiny and Gips 1971**, "Shape Grammars and the Generative Specification of Painting and
  Sculpture", IFIP Congress. Origin of shape grammars. Title and venue only (Semantic Scholar).
- **Müller, Wonka, Haegler, Ulmer, Van Gool 2006**, "Procedural modeling of buildings", ACM TOG
  25(3), DOI 10.1145/1179352.1141931. [READ abstract]: "CGA shape, a novel shape grammar for the
  procedural modeling of CG architecture … Context sensitive shape rules allow the user to specify
  interactions between the entities of the hierarchical shape descriptions … consistent mass
  modeling with volumetric shapes of arbitrary orientation." [RECALLED] Split and component-split
  rules subdivide scopes into facades, floors, tiles; occlusion queries make rules context
  sensitive.
- **Lipp, Wonka, Wimmer 2008**, "Interactive visual editing of grammars for procedural
  architecture", ACM TOG, DOI 10.1145/1399504.1360701. [READ abstract]: "providing **direct and
  persistent local control over the generated instances**, avoiding the combinatorial explosion of
  grammar rules for modifications that should not affect all instances." This is the closest prior
  work to our §3b problem (keep local changes when the rules re-run).
- **Lipp, Scherzer, Wonka, Wimmer 2011**, "Interactive Modeling of City Layouts using Layers of
  Procedural Content", CGF, DOI 10.1111/j.1467-8659.2011.01865.x. [SNIPPET S2-TLDR]: "combine the
  power of procedural modeling with the flexibility of manual modeling … transformation and
  merging operators". Relevant to merging regenerated content with edited content.
- **Schwarz and Müller 2015**, "Advanced procedural modeling of architecture", ACM TOG,
  DOI 10.1145/2766956. Title only.
- **Martín and Patow 2019**, "Ruleset-rewriting for procedural modeling of buildings", Computers &
  Graphics, DOI 10.1016/J.CAG.2019.08.003. [READ abstract]: graph rewriting transforms CGA-style
  rulesets "to different styles". Relevant to "style is data" (AGENTS.md art paragraph): our visual
  identity can be a ruleset variant, not code.
- **Eger 2022**, "Instant Architecture in Minecraft using Box-Split Grammars", FDG,
  DOI 10.1145/3555858.3555865. [READ abstract]: split/box grammars for "Minecraft and similar
  environments", rules as "ordinary, well-structured python functions". Evidence that split
  grammars map to voxel worlds; ours is gridless in plan, so box splits apply only after a curve is
  parameterised (u along the curve, v up, w through the wall).

**Fit.** A full CGA-style grammar is more machinery than a sandbox with three element kinds needs.
What transfers: (i) hierarchical scopes (element → course → unit), (ii) context-sensitive rules
(door where a path crosses), (iii) Lipp's persistent local control. Tiny Glade's own account ("a
lot of algorithms and generators, each tailored to a specific element") supports many small
generators over one grammar [C, §1.2].

### 2.2 Straight-skeleton roofs

- **Aichholzer, Aurenhammer, Alberts, Gärtner 1995**, "A Novel Type of Skeleton for Polygons",
  J.UCS 1(12):752–761, DOI 10.3217/jucs-001-12-0752. [READ abstract]: "the straight skeleton
  provides a canonical way of constructing a polygonal roof above a general layout of ground
  walls."
- Wikipedia, "Straight skeleton" (https://en.wikipedia.org/wiki/Straight_skeleton, raw text read
  2026-12-16) [READ]: lifting each point by the time the shrinking wavefront reaches it gives a
  roof with constant slope per edge; **Felkel and Obdržálek 1998** ("Straight skeleton
  implementation", SCCG 98, pp. 210–218) give an O(nr + n log r) algorithm for simple polygons,
  "However, it has been shown that their algorithm is incorrect" (citing Huber 2012 and Yakersberg
  2004). Huber and Held 2010/2011 give O(n² log n) worst case with near-linear behaviour on many
  inputs (same article).
- **Held and Palfrader 2016**, arXiv:1604.03362 [READ abstract]: additively and multiplicatively
  weighted straight skeletons "to generate roofs and terrains … where the individual facets have
  different inclinations and may start at different heights."
- **Kelly and Wonka 2011**, "Interactive architectural modeling with procedural extrusions", ACM
  TOG, DOI 10.1145/1944846.1944854. [SNIPPET S2-TLDR]: models "curved roofs, overhanging roofs,
  dormer windows … buttresses". [RECALLED] Built on a weighted straight skeleton with per-edge
  profiles.
- **Ren et al. 2021**, arXiv:2109.07683 [READ abstract]: roof topology as a graph, validity by a
  planarity optimisation, "more powerful and expressive than specialized tools such as the straight
  skeleton".

**Fit.**

- Footprints are small (tens of vertices), so an O(n³)-class event simulation is affordable. The
  cost risk is robustness, not speed: the best-known simple algorithm is reported incorrect.
- Determinism (ADR 0002 §4) favours exact arithmetic: event times are ratios of integer
  expressions, so fixed-point vertices (Q8 voxel units, ADR 0020 §7) with i128 predicates give
  bit-exact skeletons. [RECALLED] CGAL's straight skeleton uses exact predicates for this reason.
- A voxel roof needs a per-column height. For **convex** footprints the lifted surface is the
  minimum over edge planes (cheap, exact). For non-convex footprints it is *not* the distance
  transform (that gives conical patches at reflex corners); the skeleton is needed.
- Tower roofs (circles) are radial profiles; Tiny Glade exposes "profile and alignment" [C]. A
  profile curve per element covers cones, bells and flared eaves without a skeleton.
- Weighted skeletons (Held–Palfrader, Kelly–Wonka) give gables and mixed slopes; "gable" = an
  edge with infinite slope.

### 2.3 Procedural masonry and stone packing

- **Miyata 1990**, "A method of generating stone wall patterns", SIGGRAPH '90,
  DOI 10.1145/97879.97921. [SNIPPET S2-TLDR]: stone wall patterns "as a specific case of a
  generalized texture generator … walls, pavements, and steps."
- **Legakis, Dorsey, Gortler 2001**, "Feature-based cellular texturing for architectural models",
  SIGGRAPH 2001, DOI 10.1145/383259.383293. [SNIPPET S2-TLDR]: textures "derived from both patterns
  of cells and the geometry to which they are applied"; "pattern generators". [RECALLED] Solves
  brick bonds that turn corners and frame windows consistently.
- **Peytavie, Galin, Grosjean, Mérillou 2009**, "Procedural Generation of Rock Piles using
  Aperiodic Tiling", CGF, DOI 10.1111/j.1467-8659.2009.01557.x. [SNIPPET S2-TLDR]: rock piles
  "without any computationally demanding physically-based simulation", rock shapes in contact
  from "Voronoï cells using a parameterized anisotropic distance". Relevant to rubble walls and to
  our fracture metric (ADR 0015 §2 "cells by nearest seed under the material metric").
- **Brick bonds** (Wikipedia "Brickwork", raw text read 2026-12-16) [READ]: a common UK
  co-ordinating size is 215 × 102.5 × 65 mm bricks with "Mortar beds (horizontal) and perpends
  (vertical) of a uniform 10 mm"; "A nearly universal rule in brickwork is that perpends should not
  be contiguous across courses." Stretcher, English and Flemish bonds are rule sets over courses.
- **Dry-stacking analysis:** Liu, Saboia, Thangavelu, Napp 2019, "Approximate Stability Analysis
  for Drystacked Structures", ICRA, DOI 10.1109/ICRA.2019.8794158. [READ abstract]: a "kern"
  safety factor estimates how much a contact can shrink and stay feasible, "checked efficiently
  using linear programming".

**Fit.** Stone layout is a 2D cell pattern in the wall's (u, v) parameter space, extruded through
w. Running bond on courses is enough for the first prototype; Legakis-style feature rules handle
corners, openings and tower junctions. The real-scale problem is the joint size (§3d).

### 2.4 Sketch-based procedural modelling

- **Nishida, Garcia-Dorado, Aliaga, Benes, Bousseau 2016**, "Interactive sketching of urban
  procedural models", ACM TOG, DOI 10.1145/2897824.2925951. [SNIPPET S2-TLDR]: "uses a machine
  learning approach to solve the inverse problem of finding the procedural model that best explains
  a user sketch … coarse-to-fine … building mass, roof, facades, windows, and ornaments."
  [RECALLED] CNNs classify the sketch into a grammar snippet and regress its parameters.
- **Chen, Esch, Wonka, Müller, Zhang 2008**, "Interactive procedural street modeling", ACM TOG,
  DOI 10.1145/1399504.1360702. [SNIPPET S2-TLDR]: street networks from "an underlying tensor field
  and editing the graph". Relevant to path networks.
- **Vanegas et al. 2012**, "Inverse design of urban procedural models", ACM TOG,
  DOI 10.1145/2366145.2366187. [SNIPPET S2-TLDR]: high-level control over an existing procedural
  model.

**Fit.** Nishida's learned inverse mapping conflicts with two rules: a trained network at runtime
is an AI dependency (AGENTS.md: "no AI dependency at runtime"), and float inference is hard to make
bit-reproducible (ADR 0002). It is also unnecessary: our input is not a free sketch to be
interpreted but a *direct* stroke whose geometry *is* the parameter (a wall follows the line you
draw). Tiny Glade's approach [C] is the same: strokes become walls, paths, hills; gestures (hold to
close a loop) and helpers (snapping) do the rest. **Recommendation (research):** deterministic
geometric stroke fitting in the UI; no learned recognition.

### 2.5 Structurally sound procedural masonry and stability-aware generation

- **Whiting, Ochsendorf, Durand 2009**, "Procedural modeling of structurally-sound masonry
  buildings", ACM TOG 28(5), DOI 10.1145/1661412.1618458. [READ abstract]: "We introduce
  structural feasibility into procedural modeling of buildings. This allows for more realistic
  structural models that can be interacted with in physical simulations … our proposed method
  automatically tunes a set of designated free parameters to obtain forms that are structurally
  sound." Our r03 §3.6 lists it as "Rigid-block equilibrium LP … Compression-only interfaces,
  friction; lower-bound limit analysis … LP per structure" [SNIPPET r03]. [RECALLED] Blocks from a
  CGA-style model; interface forces at interface vertices; equilibrium with no-tension and
  friction-cone constraints after Livesley 1978; constraint violation relaxed into a smooth
  "infeasibility" penalty whose gradient drives the free parameters (buttress depth, wall
  thickness, arch shape).
- **Livesley 1978**, "Limit analysis of structures formed from rigid blocks", Int. J. Numer.
  Methods Eng., DOI 10.1002/nme.1620121207. Title only; the rigid-block equilibrium (RBE)
  formulation behind the above [RECALLED].
- **Heyman**, *The Stone Skeleton* (Cambridge University Press, DOI 10.1017/cbo9781107050310).
  [READ publisher abstract]: masonry behaviour explained "without the use of complex
  mathematics". [RECALLED] Masonry assumptions: no tensile strength, effectively unlimited
  compressive strength, no sliding; safety by containing a compressive thrust line.
- **Whiting, Shin, Wang, Ochsendorf, Durand 2012**, "Structural optimization of 3D masonry
  buildings", ACM TOG, DOI 10.1145/2366145.2366178. [READ abstract]: "a new measure of structural
  soundness for masonry buildings as well as cables, and derive its closed-form derivative with
  respect to the displacement of all the vertices … displacement operators, imposing constraints
  such as the preservation of orientation or thickness; or setting additional objectives such as
  volume minimization."
- **Shin, Porst, Vouga, Ochsendorf, Durand 2016**, "Reconciling Elastic and Equilibrium Methods
  for Static Analysis", ACM TOG, DOI 10.1145/2835173. [SNIPPET S2-TLDR]: "both approaches to static
  analysis of masonry buildings can be viewed as equivalent, dual methods". Relevant because our L2
  is an elastic RBSM (ADR 0012) while Whiting's is equilibrium (RBE).
- **Kao, Iannuzzo, Thomaszewski, Coros, Van Mele, Block 2022**, "Coupled Rigid-Block Analysis:
  Stability-Aware Design of Complex Discrete-Element Assemblies", Computer-Aided Design,
  DOI 10.1016/j.cad.2022.103216. [READ abstract]: "The rigid-block equilibrium (RBE) method uses a
  penalty formulation to measure structural infeasibility or to guide the design of stable
  discrete-element assemblies … However, RBE is a purely force-based formulation, and it
  incorrectly describes stability when complex interface geometries are involved"; CRA "combines
  equilibrium and kinematics"; "an interactive stability-aware design process to guide user design
  towards structurally-sound assemblies".
- **Deuss, Panozzo, Whiting, Liu, Block, Sorkine-Hornung, Pauly 2014**, "Assembling self-supporting
  structures", ACM TOG, DOI 10.1145/2661229.2661266. [READ abstract]: replace formwork "with a sparse
  set of temporary chains … gradual construction of the masonry model in stable sections … finding
  an optimal construction sequence." Directly relevant to finding 3: **intermediate construction
  states must also stand.**
- **Panozzo, Block, Sorkine-Hornung 2013**, "Designing unreinforced masonry models", ACM TOG,
  DOI 10.1145/2461912.2461958. [SNIPPET S2-TLDR]: lets "non-expert users … design and analyze
  masonry structures without any structural knowledge … a self-supported structure that is as
  close as possible to a given target surface." **Vouga et al. 2012**, "Design of self-supporting
  surfaces", DOI 10.1145/2185520.2185583: title only.
- **Umetani, Igarashi, Mitra 2012**, "Guided exploration of physically valid shapes for furniture
  design", ACM TOG, DOI 10.1145/2185520.2185582. [SNIPPET S2-TLDR]: "interactive design framework
  for efficient and intuitive exploration of geometrically and physically valid shapes". The
  closest analogue to "no failure states": the UI steers edits inside the valid region.
- **Yao, Kaufman, Gingold, Agrawala 2017**, "Interactive Design and Stability Analysis of
  Decorative Joinery for Furniture", ACM TOG, DOI 10.1145/3072959.3054740. [SNIPPET S2-TLDR]:
  detects sliding instabilities and "reports the locations and directions of sliding and hinging
  failures", addressing "shortcomings of the equilibrium method".
- **Steiner, Mousavian, Saradj, Wimmer, Musialski 2017**, "Integrated Structural–Architectural
  Design for Interactive Planning", CGF, DOI 10.1111/cgf.12996. [SNIPPET S2-TLDR]: "interactively
  enforces checks for structural stability … and on demand proposes how to stabilize it".
- **Fita, Besuievsky, Patow** 2016 ("Tools for Structural Analysis and Optimization of Procedural
  Masonry Buildings", CEIG, DOI 10.2312/CEIG.20161322), 2018 ("Earthquake Simulation for Ancient
  Building Destruction", GCH, DOI 10.2312/gch.20181351) and 2020 ("Earthquake Simulation on Ancient
  Masonry Buildings", ACM JOCCH, DOI 10.1145/3372421). [READ abstract, 2020]: an earthquake tool
  "coupled … with a structural simulator of physics, specifically tailored to masonry buildings",
  where "speed and plausibility are the main requirements". The only line found that joins
  procedural masonry generation to destruction simulation.
- **Liu, Deng, Wang, Liu 2024**, "StableLego: Stability Analysis of Block Stacking Assembly",
  IEEE RA-L, DOI 10.1109/LRA.2024.3414281 (arXiv:2402.10711). [READ abstract]: optimisation "over
  force balancing equations" that predicts stability of block structures and "can accurately locate
  the weakest parts in the design". Locating the weakest part is what a reinforcement ladder needs
  (§3c).
- **Wang, Song, Pauly 2021**, "State of the Art on Computational Design of Assemblies with Rigid
  Parts", CGF, DOI 10.1111/cgf.142660. [READ abstract]: survey of fabricability, structural
  stability, reconfigurability and tileability objectives.
- Follow-up discovery: Semantic Scholar lists 170 papers citing Whiting 2009 (query in §7). The
  entries above are the ones whose titles concern stability-aware generation; the rest were not
  read.

**Fit to our solver stack.**

| Method family | Our counterpart | Use in the building pipeline |
|---|---|---|
| RBE / limit analysis (Livesley, Whiting 2009, Heyman) | L1 max-flow with capacities min(f_c·A, (c + μσ)·A) and L1.5 section statics (ADR 0012 §2) are cheap relatives; no RBE LP exists in the engine | Option: a small RBE LP over *design units* (courses, piers), not voxels, as generator guidance; never authoritative |
| Gradient of infeasibility (Whiting 2009/2012) | — | Tune free parameters (pier spacing, buttress depth, wall thickness) towards feasibility before voxelising |
| Elastic (RBSM) | L2 (ADR 0012, interim) | The authority; issues the certificate (§3c) |
| Construction sequencing (Deuss 2014) | Slicing order (ADR 0010 §2–§3) | Order placement so every intermediate state is supported (§3e.3) |
| Weakest-part localisation (StableLego, Yao) | L1 min-cut bonds, L2 peak bond stress | Where to add the next support |

Kao et al.'s warning applies: equilibrium-only checks can misjudge stability with complex
interfaces, so a design-level RBE check is guidance, and the engine's solver stays the authority.

---

## 3. Design options for our engine

Engine facts used throughout: `VOXEL = 0.025 m`; engine brick = 8³ voxels = 20 cm (ADR 0005
§1–2); chunk = 64³ (1.6 m); BCG nodes are 6-connected components of an engine brick (r03 §1
item 2; ADR 0012 §1); fixed 60 Hz tick; CPU-authoritative simulation (ADR 0002 §1). To avoid
confusion: **"engine brick"** = the 512-voxel storage brick; **"unit"** = a generated stone, brick
or tile.

### 3a. Input model: gridless strokes → journaled Commands → deterministic generator

Pipeline:

1. **UI (presentation, may use floats):** raw pointer samples; screen ray → world point (a CPU
   `vx-raycast` query against the last epoch; nothing on this path writes simulation state;
   ADR 0002 §1: the GPU never feeds back into simulation state);
   stroke smoothing, corner detection from drawing speed, loop closure ("hold to make a tower"),
   snapping, shape tools.
2. **Commit:** on release the UI emits one `Command` per gesture, e.g.
   `DesignEdit { op: AddWall { pts: Vec<[i32; 3]> /* Q8 voxel units */, height_q8, thickness_q8,
   style: StyleId, seed: u32 } }`. VXP and the player use the same path: mutating calls become
   `Command`s stamped with tick + 1 (ADR 0018 §5) and journaled before effect, sorted by (source,
   seq) (ADR 0017 §2).
3. **Simulation:** the design graph (entity tables, ADR 0018 §4) changes; affected elements are
   regenerated by pure functions of (design graph, style data, seed); the output becomes edit ops
   admitted through ADR 0010.

Rules that make it deterministic:

- Geometry is quantized at the Command boundary: Q8 voxel units (1/256 voxel ≈ 0.1 mm), the same
  fixed-point convention ADR 0020 §7 uses for edit shapes, with i128 intermediates. Nothing
  downstream sees UI floats.
- Generator arithmetic follows ADR 0002 §4: integer or fixed-point; IEEE basic ops and `sqrt`
  allowed; trigonometry for towers and arcs only from `vx_core::dmath`; randomness
  `hash(seed, element id, unit coords, purpose)` (ADR 0017 §5 style); iteration in Morton or element
  id order.
- Feature detection (path × wall → door) is a design-space intersection in fixed point, so it is
  journal-replayable without storing derived features.

Options for live feedback while dragging:

| Option | What is journaled | Pros | Cons |
|---|---|---|---|
| A1 commit on release | one Command per gesture | small journal; matter changes once | preview is a ghost, not matter |
| A2 stream drags | a Command every tick during the drag | matter follows the cursor live | each tick regenerates and re-edits matter: edit and structural cost per tick, rubble churn, large journal |
| A3 provisional + commit | provisional design ops (presentation ghost) + final commit | live "rearranging walls" feel (§1.1) without matter churn | two code paths (ghost, matter) must agree; mitigated because both call the same pure generator |

**Recommendation (research): A3**, with the ghost produced by the same generator at a coarse
level (units as boxes) off the main thread. The main thread has ≤ 4 ms per frame (ADR 0018 §2),
so preview generation must be a background job. Journal size is not a concern: a 64-point stroke
is 64 × 3 × 4 B = 768 B of geometry [ASSUMPTION DR], against ADR 0017's 320 KB for 10,000 craters
as `EditOp`s [EST r05].

### 3b. Design-intent layer versus voxel realisation; editing damaged designs

**Layering.**

| Layer | Content | Authority | Persistence |
|---|---|---|---|
| Design graph | walls, paths, towers, terrain strokes as fixed-point curves + parameters; element ids; edit history | simulation state | checkpoints include entity tables (ADR 0017 §3) |
| Derived features | doors, arches, supports, roofs, junction "glue" | recomputed from the graph | not stored |
| Realisation | voxels (B8P), placed through edit ops | the world | world deltas in checkpoints |

The alternative, voxels only (strokes stamp voxels, no design), cannot re-adapt (no doors on later
paths, no "chameleon" windows [C]) and makes undo a voxel diff. Rejected for this demo.

**The damage problem.** After a design element is realised, simulation may change its voxels
(impacts, fire, fracture, bake of rubble). When the player then edits the design:

| Option | Behaviour | Persistence goal ("persistent rubble", "persistent evolving worlds") | Mass ledger | Cost |
|---|---|---|---|---|
| B1 regenerate (heal) | new realisation overwrites the element's region | violated: damage silently repaired | Fill books the source exactly (ADR 0010 §1) | lowest |
| **B2 three-way merge** | base R = old realisation (regenerated from the old design), W = current world, R' = new realisation. Voxels with W = R ("pristine") take R'; voxels with W ≠ R keep W; voxels newly in R' fill only if empty (`Fill` with `replace = Only({0})`, ADR 0020 §7) | kept | exact | regenerate R and R' (2× generation) plus a per-brick compare |
| B3 ruin freeze | once damaged beyond a threshold the element detaches from the design and becomes plain matter; edits create new elements | kept | exact | low; loses editability of ruins |
| B4 explicit repair | a repair tool regenerates missing pristine voxels on request | kept unless repaired | books the source; rubble policy needed | low |

**Recommendation (research): B2 by default, B4 as a tool, B3 as the fallback** when a merge would
leave a structurally unsound result (§3c). This follows Lipp et al. 2008's "persistent local
control" idea [READ abstract], with "local edits" made by physics instead of a user.

**Provenance tracking.** `BrickId` and its generation cannot be used: they are presentation
identities, "Simulation never sees pool slots, offsets or `BrickId` allocation order", and the
generation is 16 bits (ADR 0006 §1). Options:

- regenerate R and compare (no storage; CPU cost = one extra generation per edit);
- a simulation-owned sparse plane keyed by `BrickKey` (ADR 0005 §4 allows attribute and simulation
  planes as separate pools), e.g. `(element id, design revision)` per brick, cleared by any
  non-generator edit; per-voxel detail is then needed only in damaged bricks. A plane needs its own
  spec, checkpointing (ADR 0017 §3) and hash lane.

**Rubble in the way of new construction.** Bodies are local sub-worlds, not world voxels (ADR 0015
§1), so `replace = Only({0})` does not see them; overlapping new voxels would be resolved by the
contact solver as deep penetration. Options: (i) defer voxels under active bodies until the bodies
leave or sleep; (ii) bake sleeping rubble first (N3 bake, exact per-material counts, ADR 0015 §5),
then fill around it, so old rubble becomes part of the new wall ("spolia"); r03 N8 already proposes
that loose rubble is "rebuildable by additive construction, which clears the flag and creates bonds
after a material-specific cure time" [r03 §5, not decided by an ADR]; (iii) push bodies out with a
capped velocity. **Recommendation (research):** (ii) for sleeping rubble, (i) for active bodies.
(iii) risks energetic pops (PH-2's ≤ 0.1%/s gate, ADR 0019 L11).

**Regeneration scope.** Tiny Glade recomputes "only when and where necessary" [C]. Ours: a
deterministic spatial index over design elements (sorted by Morton key of their bounding chunks,
never `HashMap` iteration, ADR 0002 §6); an edit regenerates the elements whose influence region
intersects the change, in element-id order.

### 3c. Automatic doors and supports; guaranteeing "no failure states"

**Derived features (rules).**

- **Doors:** where a path's centre curve crosses a wall's centre curve and the path is at ground
  level, cut an opening of the path's width (clamped to [min, max]); add a lintel or an arch
  depending on span and the load above (next bullet). Windows near ground become doors [C, as a
  principle].
- **Openings:** lintel for short spans; arch with abutments for longer spans; a pier when an arch
  exceeds its span rule. Tiny Glade switches "wooden lintels and posts" to "stone arches and
  pillars" when walls are raised [C]; ours uses the same triggers with mechanical thresholds.
- **Elevation and overhangs:** posts, corbels, brackets, buttresses, arches between piers. Spacing
  from mechanics, then verified.

**What mechanics says about the thresholds.** PH-3's cantilever rule L = √(f_t·h / 3ρg)
(ACCEPTANCE PH-3) with r03's concrete values reproduces r03's 2.9 m for a 20 cm slab
[DERIVED DR, check]. For masonry, r03 only says "mortar tension ≪ 1 MPa [RECALLED]", so f_t is a
**parameter sweep, not a claim**:

| f_t (MPa) | ρ (kg/m³) | h = 0.2 m | h = 0.4 m |
|---|---|---|---|
| 0.05 | 2,000 | 0.41 m | 0.58 m |
| 0.10 | 2,000 | 0.58 m | 0.82 m |
| 0.20 | 2,000 | 0.82 m | 1.17 m |
| 0.50 | 2,000 | 1.30 m | 1.84 m |
| 3.0 (r03 concrete) | 2,400 | 2.91 m | 4.12 m |

[DERIVED DR §3c, command in §7.] With plausible mortar strengths, masonry overhangs fail at well
under a metre, so a sound sandbox needs automatic corbels, brackets and posts, the same pieces
Tiny Glade adds for looks [C]. The material table needs sourced mortar values (vx-material, M1
schema; values are data).

**The guarantee.** "No failure states" must hold while everything is simulated. A layered rule
set (research proposal):

- **G1 Total, clamped generator.** Every Command parameter is clamped into a domain where the rule
  set is proven, offline, to produce sound structures: max overhang, max height/thickness, max
  span between supports, min abutment. Proof is a CI sweep that runs the **full RBSM f64
  reference** (ADR 0012 §3 item 3) on generated designs across the parameter domain: 0 failures
  required. Tiny Glade's "wall pasta" robustness [C] is the input-side half of G1.
- **G2 Constructive supports.** Rules place supports from mechanics-derived spacing with a safety
  factor (data, not hidden constants; r03 §8 risk 2: "Any 'game multiplier' must be explicit
  data").
- **G3 Verify, then place.** Before matter is placed, the proposed realisation is checked on the
  *connected structure it will join* (the same scope ADR 0010 §4 uses for far edits: "Its scope is
  the connected structure, found by a BCG flood"): L0 (no detached part), L1
  (min-cut), L1.5 (determinate cuts) synchronously, then L2 as a fixed-latency job (ADR 0018 §1)
  whose due tick comes from the work estimate. L2's certificate machinery (ADR 0012 §2: commit
  "only with a certificate") is used in the *safety* direction: a residual bound under which no
  bond can exceed its limit. On failure, a bounded deterministic **reinforcement ladder** runs:
  add a pier at the worst node (L1 min-cut or L2 peak bond), then thicken, then buttress; at most
  N rounds. The last rung always succeeds: a ground-anchored column under every unsupported
  region, or the UI snaps the parameter back (the build just does not extend). The player sees a
  scaffold or ghost until the certificate lands.
- **G4 No implicit destruction.** The generator removes only pristine voxels of its own element
  (§3b B2). Matter is destroyed only by explicit tools (hammer, demolition) or simulated events
  (fire, water, impacts, collapse caused by those). Removing a support is a destructive act and
  may collapse what it held; that is the sandbox's other half, not a failure state. (Tiny Glade's
  answer, magical levitation [C], is not available to us.)

**Cost of the check.**

| Stage | Cost evidence | Per element |
|---|---|---|
| L0 incremental | 44 dirty bricks relabelled in 0.012 ms; target ≤ 1 ms p99 per edit (B-CONN-1) [MEAS r03, ADR 0012] | negligible |
| L1 push-relabel | "ms for 10⁴ nodes" [EST r03 §3.6]; rule L1 p99 ≤ 1 ms on 10⁵ nodes (B-ST-4, ADR 0012) | ≤ a few ms |
| L1.5 | µs per candidate cut [EST c-skep, ADR 0012] | negligible |
| L2 | ≈ 0.26 core-s per solve on r03's 27,648-node building [EST c-dest F4, ADR 0010]; default quota 1.6 LOW core-ms per tick (ADR 0019 L5) → ≈ 163 ticks (2.7 s) [DERIVED DR], consistent with ≈ 2.7 s per event on LOW [EST c-eng E2] | see below |

Scaled linearly by node count (an **assumption**: iteration counts depend on size and stiffness
and were measured only on r03's building, 196–377 two-level iterations [MEAS r03]), with one node
per engine brick: a 10 m wall (≤ 3,255 bricks) ≈ 0.031 core-s ≈ 19 ticks (0.32 s); a tower with
roof (15,986 bricks) ≈ 0.15 core-s ≈ 94 ticks (1.6 s) [DERIVED DR §3c]. A ladder with k rounds
multiplies this by k. Consequences:

- L2 cannot sit inside the drag loop; G1 and G2 must make the first L2 pass almost always succeed.
  "Almost always" is measurable (§5 B-BUILD-3).
- **Glue merges structures.** Elements touching each other become one connected structure; each
  added element then re-verifies the whole castle. A castle of ≈ 77 k bricks (§3e) is ≈ 2.8× r03's
  building, so seconds of latency per edit on the default profile [DERIVED DR, same scaling
  assumption]. Mitigations to test: verify only the changed element against frozen boundary loads
  *as guidance* (r03 measured frozen-boundary local solves under-predict peak tension by 8–56%, so
  never as the certificate [MEAS r03, ADR 0012]); a game `SimProfile` with a larger L2 quota
  (allowed by ADR 0019 L5, recorded in saves).
- A design-level RBE LP over units (Whiting 2009 style) is a cheaper *guide* for G2; its cost is
  not measured, and Kao et al. 2022 show its blind spots [READ abstract].

### 3d. Generated masonry as voxel content: units, mortar joints, fracture along joints

**Scale.** At 2.5 cm voxels the UK co-ordinating brick (215 × 102.5 × 65 mm, 10 mm joints [READ
Wikipedia]) is 8.6 × 4.1 × 2.6 voxels and its joint 0.4 voxel [DERIVED DR]. A joint is at least
1 voxel (2.5 cm), so units must be larger than real bricks. The art direction's "chunky" stones
(art research §6 [OBS]) fit this.

| Unit + joint pitch (voxels) | Unit size | Mortar share of the wall face |
|---|---|---|
| real brick, 10 mm joints | 21.5 × 6.5 cm | 17.2% [DERIVED DR from READ Wikipedia] |
| 13 × 7 (12 × 6 units) | 30 × 15 cm | 20.9% [DERIVED DR] |
| **16 × 8 (15 × 7 units)** | **37.5 × 17.5 cm** | **18.0%** [DERIVED DR] |
| 16 × 4 (15 × 3 units) | 37.5 × 7.5 cm | 29.7% [DERIVED DR] |

**Bed joints on engine-brick faces (proposal).** Walls are vertical (y up, ADR 0005 §1 keys;
`n2` orders y slowest, ADR 0020 §2), so horizontal joints can sit at fixed world heights for any
gridless plan shape. With course pitch 8 voxels and the joint in layer y ≡ 7 (mod 8), every
horizontal engine-brick face is a stone/mortar interface, and the BCG's vertical bonds *are* the
bed joints. Masonry's governing failures are tension (hinging) and sliding across bed joints
[RECALLED Heyman]; L1's capacity min(f_c·A, (c + μσ)·A) is a Mohr–Coulomb joint law (ADR 0012 §2),
so mortar's c and μ act exactly where they should. With pitch 7 instead, bed joints drift through
engine bricks and coincide with a brick face only every lcm(7, 8) = 56 voxels = 1.4 m, so bond
strength would beat along the height [DERIVED DR]. Perpends (vertical joints) follow the curve
and fall inside engine bricks; their weakness is not seen by the BCG, which is acceptable because
bonding (overlapping courses) is what carries in-plane load. Courses on terrain slopes step in
20 cm (or 10 cm) increments; units may vary in length freely along u.

**What the ADRs allow.**

| Need | Status in the docs |
|---|---|
| Mortar as its own material with its own `PhysMaterial` (f_t, c, μ) and acoustic data | Allowed: material table is data (ARCHITECTURE §5.4) |
| Per-unit colour variety | Allowed via material variants; costs palette and index bits (ADR 0020 §3); per-voxel `pcg3d` variation is per voxel, not per unit (ARCHITECTURE §5.4) |
| Bond strength when a face mixes materials | **Unspecified** in ADR 0012/0015 and ARCHITECTURE §5.4; needs a rule (e.g. per face sample, the weaker material) in vx-struct (M4) |
| Fracture that follows joints | ADR 0015 §2: cells "by nearest seed under the material metric", floor 4³ voxels, smaller cells become granular or dust with mass booked. `PhysMaterial.pattern` ∈ {Voronoi, GlassRadial, Splinter, Ductile, Crumble} has no joint pattern. **Schema change**; the `vx-material` schema is a contract frozen at the end of M1 (ARCHITECTURE §5.4), so adding a `Masonry` pattern now is cheap and later needs an ADR |
| Unit-aware BCG nodes (one node per unit, not per engine brick) | Changes ADR 0012 §1's node definition: ADR. Mortar is occupied, so stone + mortar in one engine brick form one 6-connected component |
| A per-voxel unit-id plane | Allowed in principle (ADR 0005 §4 planes keyed by `BrickKey`); needs its own spec and memory budget |
| Rubble rebuilt into walls, cure time | r03 N8 proposal; ADR 0015 §5 only flags baked rubble "loose" |

**Joint-following fracture without a new plane.** A 1-voxel mortar plane separates 6-connected
sets, so inside the fracture band (r03 N5: ±1 brick around failed bonds) the units are the
6-connected components of non-mortar voxels. A `Masonry` pattern can label cells as units, turn
mortar voxels in the band into granular matter or dust (booked, ADR 0015 §2), and let
budget-aware merging (r03 N10) join units when the body cap binds.

**Options compared.**

| Option | Joints in voxels | Fracture along joints | Memory | ADR work |
|---|---|---|---|---|
| D1 visual only (joints in shading) | no | no: Voronoi breaks through units | lowest (uniform bricks stay 0 B) | none |
| D2 mortar voxels + `Masonry` pattern + bed joints on brick faces | yes | yes (pattern + bed bonds) | every full brick becomes mixed (§3e) | pattern enum (M1 schema), mixed-face bond rule (M4) |
| D3 virtual joints: per-brick-face joint flags in a plane, no mortar voxels | no | only on engine-brick faces: 20 cm blocky fragments that do not match visible stones | low | new plane, bond rule |
| D4 unit-aware BCG | yes | yes, also on perpends | most (more nodes) | ADR 0012 node definition |

**Recommendation (research): D2**, because it delivers material-specific fracture (G-D4) with
the smallest contract change, and the pattern enum change is cheapest before the M1 freeze.

**Rubble counts.** With 12 × 6 units through the wall thickness, a 10 m wall has ≈ 0.5 k units and
the tower ≈ 2.4 k [DERIVED DR, approximate]. A full tower collapse along joints could therefore
exceed the default active-body cap of 450 (ADR 0019 L5) by about 5×; budget-aware fracture (r03 N10)
and bake (ADR 0015 §5) must absorb it. Not measured.

### 3e. Generation cost against edit admission

**Stated dimensions [ASSUMPTION DR]:** wall 10 m long, 3 m high, 0.6 m thick; round tower 5 m outer
diameter, 0.6 m wall, 10 m high, conical roof of 2.8 m base radius (0.3 m eaves), 4 m high, 0.1 m
vertical shell. Voxels are occupied when their centre is inside the shape. Masonry model:
12 × 6-voxel units with 1-voxel joints (§3d table row 2), 1 or 3 stone tints.

| Shape | Engine bricks touched | Full | Chunks | Voxels | B8P bytes: one material | 2 materials (stone + mortar) | 4 materials |
|---|---|---|---|---|---|---|---|
| Wall, lattice-aligned | 2,250 | 2,250 | 14 | 1,152,000 | 0 | 180,000 | 292,320 |
| Wall, offset 10 cm | 3,060 | 1,470 | 28 | 1,152,000 | 127,200 | 294,720 | 408,192 |
| Wall, 30° in plan | 3,210 | 1,335 | 26 | 1,152,120 | 150,000 | 314,640 | 438,768 |
| Wall, 45° in plan | 3,255 | 1,035 | 30 | 1,154,640 | 177,600 | 330,480 | 464,048 |
| Tower shaft | 14,200 | 6,500 | 112 | 5,308,000 | 616,000 | 1,383,200 | 1,946,400 |
| Tower roof shell | 1,786 | 0 | 32 | 153,714 | 142,880 | — | — |

[DERIVED DR §3e; `tools/bricks.py`, command and output in §7.] Byte rule from ADR 0005 §2 /
ADR 0020 §3: uniform full brick 0 B (inline); otherwise header 4 B + occupancy 64 B (omitted if
full) + palette 2k B padded to 4 + ⌈n·w/32⌉·4 B of indices, w = smallest of {0, 1, 2, 4, 8} bits
for k materials, rounded up to 16 B granules (ADR 0006 §4). Granule size classes may round
further, so these are lower bounds. Checks: the aligned wall is 50 × 15 × 3 bricks and 400 × 120 ×
24 voxels; the shaft volume is π(2.5² − 1.9²)·10 = 82.94 m³, equal to 5,308,000 voxels × (0.025 m)³.

**Against DE-3 and the edit budget.**

- DE-3 / ADR 0019 L13: ≤ 64 k bricks converge within 30 ticks from admission. A wall uses about
  3.4–5.1% of that envelope, a tower with roof about a quarter (15,986 bricks) [DERIVED DR]. A castle of 4 such towers and 4 walls at
  45° touches ≈ 76,964 bricks, more than one envelope [DERIVED DR]. Building element by element
  stays inside it; loading or undoing a whole castle at once does not.
- **Apply cost** (proxy: ADR 0022 L39's 1.0–1.8 µs per brick, derived from carve + relabel, a lower
  bound; fill and placement rates are **not measured**, B-EDIT-2, ADR 0005 follow-ups) at the
  2.1–3.8 LOW core-ms per tick that DE-3 needs (ADR 0022 L39): wall 2.3–5.9 core-ms → 1–3 ticks;
  tower 16.0–28.8 core-ms → 5–14 ticks; castle 77–139 core-ms → 21–66 ticks [DERIVED DR].
- **Generation cost: not measured.** The only measured generator is r05's terrain + grass:
  318–347 m²/s single-thread at 228 mixed bricks per m² [MEAS r05 §4.2], i.e. 12.6–13.8 µs per
  mixed brick, including fbm noise and culling [DERIVED DR]. *If* masonry cost the same, a wall
  would need 41–45 core-ms and a tower 201–221 core-ms, ≈ 10× the apply cost [DERIVED DR]. Masonry
  patterns are simpler arithmetic than fbm, so this is an analogy, not an estimate.
- **No acceptance criterion covers construction throughput.** ACCEPTANCE.md G-D8: "**TODO:** no
  fill or construction throughput criterion (c-dest F14); assigned to M4 (ADR 0019 L26)". A
  building demo makes this criterion necessary, and its first milestone may come before M4.
- **Consequence:** generation must not be charged to the tick's edit budget. It is a pure function,
  so it can run as background or fixed-latency jobs (ADR 0018 §1) whose due tick comes from a
  deterministic work estimate, emitting precomputed brick payloads; only the placement goes through
  admission and slicing (ADR 0010).
- **Upload:** a tower's masonry payload (1.53–2.09 MB with roof) is below LOW's 8 MB per-frame
  upload cap (DE-2) even in one frame; a castle is 7.4–10.2 MB of B8P payload in RAM and VRAM
  [DERIVED DR].
- **DE-3's first-visible-change ≤ 2 frames** suits construction: the first slice appears at once and
  the rest builds up over K ticks, the "watch it being built" effect the Tiny Glade developers
  value [C, §1.1].

**3e.1 Which op places the content.** ADR 0020 §7 offers `Carve` and `Fill { shape, mat, replace }`
with sphere, capsule and axis-aligned box shapes, one material per op. A rotated or curved
masonry wall would need thousands of tiny ops, and per-op AABB work estimates would dominate.
`BakeFragment` (N3) costs 0.547–0.749 µs per voxel at S = 4 [MEAS c-dest, ADR 0015 §5], i.e.
≈ 3.0–4.1 core-s for the tower's 5.46 M voxels [DERIVED DR]: unusable for construction. **Proposal
(research):** a new variant, e.g. `Place { bricks: Morton-sorted (BrickKey, payload) list, replace:
MatFilter }`, applying generator output brick by brick with exact mass deltas. `EditOp` is
`#[non_exhaustive]` and new variants come "by revising or superseding" ADR 0020 (§7), so this is an
additive ADR change.

**3e.2 Single-tick threshold.** Ops at or below the `SimProfile` single-tick threshold apply whole
(ADR 0010 §2); its value is TODO (B-EDIT-SLICE). Small edits (a door, a support) should fit it.

**3e.3 Construction order (new finding).** ADR 0010 §2 admits large ops as **Morton-ordered
chunk slices**, and §3: "each slice's dirty set drives BCG L0 for that slice"; ADR 0012 §1:
"Detached components become fragments in the same tick". Morton order is monotonic in y only for fixed x and
z, so it does not follow support paths. Two-dimensional example: chunk (1, 1) has Morton code 3 and
comes before (2, 1) with code 6 and (2, 0) with code 4; if (1, 1) is an overhang carried through
(2, 1), its slice is momentarily detached and falls [DERIVED DR]. Bridges, arches, corbelled
overhangs and roofs are exactly such cases. Options:

| Option | Mechanism | Trade-off |
|---|---|---|
| O1 support-ordered slices | the generator emits a deterministic slice order (bottom-up, abutments before keystones), checked by a test that every prefix stays connected | ADR 0010 amendment; best physical fidelity; Deuss et al. 2014 show some shapes have no stable order without temporary support |
| O2 construction anchor | nodes of an incomplete construction op count as anchored until the op completes | simplest; a scripted exception during K ticks, must be explicit data, never applied to destruction |
| O3 temporary supports | the op includes scaffold or centering voxels removed by a follow-up op | physically honest, visible "scaffolding" fits a cozy look; more matter and two ops |

**Recommendation (research): O1 where a stable order exists, O3 for arches and spans**, O2 only as
a fallback that the ADR names. The same issue applies in reverse to removal (undo, delete
element): removal should run top-down or as one atomic op.

### 3f. Camera modes and the animated character

**Invariant.** The render camera is not an input to `vx-sim` (ADR 0007 §3; crate-graph test,
ADR 0003); DT-6 requires equal hash lanes with no camera, another camera path and 20 interleaved
`render.capture` calls. Every camera mode is presentation.

| Mode | Behaviour | Simulation coupling |
|---|---|---|
| Top-down builder | orbit and tilt about a pivot; pivot rules like the "cursor point" / "centre region" options Tiny Glade found necessary [C]; strokes projected by presentation ray casts | the committed stroke carries world coordinates (§3a), so the camera never enters state |
| Free camera | fly anywhere; render LOD only beyond the simulation window (ADR 0007 §4: the render LOD0 window may differ from the simulation window) | none |
| Third person | spring arm with presentation-side collision against the last epoch; dithered fade of occluding walls | the character entity is a focus point (ADR 0007 §3) |
| First person | camera at the head bone; head hidden | same; unlike Tiny Glade's first-person mode [C], the character collides with built matter |

**Focus points.** Focus points are simulation state (player entities, anchors, agents, events;
ADR 0007 §3), and the default window is a 96 m square, ±48 m around each focus point (ADR 0019 L5,
ADR 0020 §12). **Recommendation (research):** keep the buildable glade inside one window around a
fixed gameplay anchor (for example a buildable area of at most 64 × 64 m [ASSUMPTION DR]), so the
builder and free cameras need no focus coupling at all. In open exploration the character's
position is the focus point; it moves only through journaled inputs, so it stays deterministic.

**Character.**

- `vx-anim` (L2 sim): "Skeletons, clips, IK, bone-fragment poses"; no milestone yet (ARCHITECTURE
  §2 crate table; open item 14 lists vx-space, vx-nav, vx-anim, vx-entity and vx-platform without a
  track or milestone).
- r06 §6.9 design: bone fragments (local sub-worlds per bone) plus a joint-seam splat; poses from
  procedural gait, IK, data clips or ragdoll; on death the bones become ordinary fragments. A 1.8 m
  character is ≈ 4,480 solid and ≈ 3,040 surface voxels, ≈ 20 bone instances, 300–450 seam voxels
  re-splatted per frame [EST r06 §4.3]. The rigid-parts baseline (cracks at joints) is the cheapest
  first step for a prototype [r06 §4.3 table].
- **GM criteria:** GM-2 (100 animated voxel characters ≤ 1.5 ms GPU on MID) is hardware-only
  ("N"), correctness on lavapipe (B-ANIM-1). GM-1 navigation through destruction
  (HPA*, blast repair) suits ambient creatures walking through rubble. GM-3 requires genre
  templates with **0 engine-crate changes**; a building/survival template is in its list, so the
  demo's generators should live where GM-3 allows: generic pieces (stroke fitting, skeleton roofs,
  masonry layout, verify-then-place) in an engine crate, style rules as data in the game crate.
  Which is which is an architecture decision for the ADR.
- Character controller: kinematic capsule against voxel occupancy (world point query 19–25 ns
  [MEAS r01]), step-up over rubble, fixed evaluation order (ADR 0002 §4). Placement must avoid the
  character's volume (generator keep-out from entity bounds, deterministic).
- Footsteps are a physical event type in ADR 0016 §2 ("footsteps" in the synthesis table).
  Construction itself needs an event: placed units are not bodies, so no contact events occur. A
  `PlaceEvent { material, unit mass, contact area, impact speed from the placement animation }`
  could drive the same modal synthesis path (AGENTS.md rule 9). Not designed in ADR 0016.

### 3g. Undo and rebuild in a deterministic sandbox

Tiny Glade has undo/redo for erase and bulldoze [C] and saves an edit history [I, from
"history.json" and "history could not be loaded" C]. Our journal is already an input history
(ADR 0017 §2), append-only, one record per tick, group commit ≤ 1 s.

| Option | Mechanism | Deterministic | Semantics | Cost |
|---|---|---|---|---|
| **U1 compensating command** | `Undo { design_op_id }` is a new journaled Command; the simulation looks up the op in the design history (simulation state) and applies its inverse through §3b's merge | yes: resolved inside the simulation, never by the UI | undoes the design change; physics since then stays (rubble stays) | one regeneration + merge |
| U2 rewind | load a checkpoint before the op and replay the journal without it | yes | exact, but also undoes everything after it (a later collapse, water flow) | replay time per tick is unmeasured (ADR 0017 follow-up, B-PERSIST-1) |
| U3 construction-only undo | U1 limited to design ops; destruction is not undoable | yes | simple rule players can learn | lowest |
| U4 short rewind ring | in-memory checkpoints of the last seconds (ADR 0018 tick step T8 keeps a replay ring) | yes | "oops" button for accidental demolition | memory for snapshots (size unmeasured) |

**Recommendation (research): U1 for design ops, U4 as an explicit "rewind" for accidental
destruction, U2 as tooling** (ADR 0018 §6 counterfactual hot restart). Details:

- An undo issued while its op is still slicing (§3e) cancels the remaining slices and compensates
  the applied ones; slicing is deterministic (ADR 0010 §3), so the result is too.
- Undo of an element that was damaged removes its pristine voxels and its still-attached damaged
  remains; detached rubble stays (it is physics now). A "tidy rubble" tool may remove rubble with
  its mass booked as a sink, never silently.
- **Rebuild/repair** regenerates missing pristine voxels (B4). Mass is booked as a source by the
  op's `EditReport` (ADR 0010 §1); PH-1 checks drift, not constancy, so booked construction does not
  violate it. Rubble can be consumed as spolia (§3b (ii)).
- Redo is `Redo { design_op_id }`, also journaled.

---

## 4. Inputs for the milestone plan and the demo ADR

- **A playable building prototype right after M3 is possible without physics.** It needs: M2's
  `vx-world` (admission, slicing) and persistence, M3's renderer, plus crates with no milestone
  today: `vx-platform` (window, input), `vx-entity` (design graph, character), `vx-anim`
  (character, rigid-parts baseline first), optionally `vx-nav`. wgpu and winit are "Planned"
  dependencies until the commit that adds them (ADR 0019 L23).
- **Staging option (research):** P1 after M3 = design layer, generators, `Place` op, cameras,
  character, undo (U1), structures static (no vx-struct yet, so "no failure states" is trivial);
  P2 after M4 = verify-then-place (G3), construction order (§3e.3), joint fracture (D2),
  destruction tools, rubble merge. P1 must not hard-code anything P2 contradicts: the slice order,
  the `Place` op, mass booking and the design/realisation split must exist from P1.
- **Contract items to settle during M1 (cheapest now):** a `Masonry` fracture pattern in the
  `vx-material` schema (§3d); whether a `Place` op variant is added in M2 with `vx-world` (§3e.1).
- **Acceptance gap:** G-D8 (fill/construction throughput) has no criterion and is assigned to M4
  (ADR 0019 L26); a prototype that builds before M4 needs at least a provisional one (§3e).
- **ADR changes implied:** ADR 0010 (construction slice order, §3e.3); ADR 0012/0015 details
  (mixed-face bond rule; joint pattern) in M4; ADR 0020 revision for `Place`; ADR 0016 (placement
  sound events).

## 5. Proposed experiments (pre-registered style; none run)

| Id | Question | Pass rule (proposal) |
|---|---|---|
| B-BUILD-1 | Generator determinism | Same Command stream → identical hash lanes at 1, 2, 3 and 7 workers with schedule fuzzing, as B-DET-2 (ADR 0002 §7 and Verification) |
| B-BUILD-2 | Generation and placement cost per brick | Record µs per brick for wall, tower, roof; decides whether generation can share the tick (B-EDIT-2 covers fill) |
| B-BUILD-3 | "No failure" coverage | Sweep the clamped parameter domain; full RBSM f64 reference finds 0 failures in generated designs; report the share needing ≥ 1 ladder round |
| B-BUILD-4 | Construction order | Every slice prefix of every generated op is connected to an anchor (0 detachments during placement) |
| B-BUILD-5 | Merge correctness | Three-way merge vs a plain-array reference over random damage: 0 mismatches (AGENTS.md rule 3) |
| B-BUILD-6 | Undo round trip | Add then undo with no intervening events restores the world hash exactly |
| B-BUILD-7 | Joint-following fracture | On masonry walls, ≥ X% of fracture surface area lies on mortar voxels (X set by the ADR); ledger PH-1 = 0 |
| B-CAM-1 | Camera independence | DT-6 with each camera mode and mode switches: hash lanes equal |

## 6. References

Tiny Glade (developer-authored or reporting): Steam store page
https://store.steampowered.com/app/2198150/Tiny_Glade/ ; Steam posts as cited in §1.2 (all under
https://store.steampowered.com/news/app/2198150/view/<gid>); 80.lv interview
https://80.lv/articles/exclusive-tiny-glade-developers-discuss-bevy-proceduralism-publishers-cozy-games ;
80.lv news: …/anastastia-opara-s-procedural-wall-generator-now-has-pillars,
…/this-upcoming-game-lets-you-procedurally-glue-buildings-together,
…/a-look-at-procedural-tower-roofs-in-tiny-glade, …/anastasia-opara-s-procedural-wall-generator-upgraded
(prefix https://80.lv/articles/).

Papers (what was read in brackets): Stiny & Gips 1971 [title]; Müller et al. 2006
10.1145/1179352.1141931 [abstract]; Lipp et al. 2008 10.1145/1399504.1360701 [abstract]; Lipp et
al. 2011 10.1111/j.1467-8659.2011.01865.x [TLDR]; Schwarz & Müller 2015 10.1145/2766956 [title];
Martín & Patow 2019 10.1016/J.CAG.2019.08.003 [abstract]; Eger 2022 10.1145/3555858.3555865
[abstract]; Aichholzer et al. 1995 10.3217/jucs-001-12-0752 [abstract]; Felkel & Obdržálek 1998
[via Wikipedia]; Held & Palfrader 2016 arXiv:1604.03362 [abstract]; Kelly & Wonka 2011
10.1145/1944846.1944854 [TLDR]; Ren et al. 2021 arXiv:2109.07683 [abstract]; Miyata 1990
10.1145/97879.97921 [TLDR]; Legakis et al. 2001 10.1145/383259.383293 [TLDR]; Peytavie et al. 2009
10.1111/j.1467-8659.2009.01557.x [TLDR]; Liu et al. 2019 10.1109/ICRA.2019.8794158 [abstract];
Nishida et al. 2016 10.1145/2897824.2925951 [TLDR]; Chen et al. 2008 10.1145/1399504.1360702
[TLDR]; Vanegas et al. 2012 10.1145/2366145.2366187 [TLDR]; Whiting et al. 2009
10.1145/1661412.1618458 [abstract]; Livesley 1978 10.1002/nme.1620121207 [title]; Heyman, The Stone
Skeleton, 10.1017/cbo9781107050310 [publisher abstract]; Whiting et al. 2012 10.1145/2366145.2366178
[abstract]; Shin et al. 2016 10.1145/2835173 [TLDR]; Kao et al. 2022 10.1016/j.cad.2022.103216
[abstract]; Deuss et al. 2014 10.1145/2661229.2661266 [abstract]; Panozzo et al. 2013
10.1145/2461912.2461958 [TLDR]; Vouga et al. 2012 10.1145/2185520.2185583 [title]; Umetani et al.
2012 10.1145/2185520.2185582 [TLDR]; Yao et al. 2017 10.1145/3072959.3054740 [TLDR]; Steiner et al.
2017 10.1111/cgf.12996 [TLDR]; Fita et al. 2016/2018/2020 10.2312/CEIG.20161322 [TLDR],
10.2312/gch.20181351 [TLDR], 10.1145/3372421 [abstract]; Liu et al. 2024 (StableLego)
10.1109/LRA.2024.3414281 [abstract]; Wang, Song, Pauly 2021 10.1111/cgf.142660 [abstract].
Wikipedia: "Straight skeleton", "Brickwork" (raw wikitext, 2026-12-16).

Repository: AGENTS.md; ADRs 0002, 0005, 0006, 0007, 0010, 0012, 0015, 0016, 0017, 0018, 0019,
0020, 0022; ARCHITECTURE.md §1, §2, §5.4, open item 14; ACCEPTANCE.md DE-2, DE-3, DE-5, PH-1,
PH-3, GM-1–3, DT-6; research r03, r05 §4.2, r06 §4.3/§6.9, SYNTHESIS §6.

## 7. Access log and commands (reproducibility)

- Tiny Glade text: files downloaded by the art research session under
  `<scratch>/art/dl/` (`steam_clean.txt` = 116 Steam posts with URLs;
  `80lv/*.txt`; `interview.txt`) and the store page `<scratch>/dl-steam/page.html`.
  Quotes were re-checked against these files with `grep` in this session.
- Semantic Scholar Graph API (`api.semanticscholar.org`): `paper/batch` and `paper/search/match`
  with fields title, year, authors, venue, abstract, tldr, externalIds; citations of Whiting 2009
  (`paper/c495d6f445a2bce3843c68520a8cbbb2f182a00b/citations`, 170 results). Responses in
  `<scratch>/demo/src/`. Several calls returned HTTP 429 and succeeded
  after back-off (`demo/s2retry.sh`). "Autonomous dry stone …" had no title match (404).
- arXiv API (`export.arxiv.org/api/query`): abstracts of 1604.03362 and 2109.07683.
- Wikipedia: `https://en.wikipedia.org/w/index.php?title=<T>&action=raw` for Straight_skeleton,
  Brickwork, Shape_grammar.
- **Refused:** `people.csail.mit.edu` and `dspace.mit.edu` (proxy: connect_rejected, HTTP 403),
  which host the open-access PDFs of Whiting 2009/2012; `dl.acm.org/doi/pdf/…` returned HTTP 403 with
  a "Just a moment…" bot-check page. Not worked around. Not retried here, refused in the art
  research session: twitter.com (developer breakdowns), the YouTube watch page of the GPC talk
  (bot check).
- Brick counts: `python3 -I docs/research/prototypes/proto-sandbox/tools/bricks.py >
  docs/research/prototypes/proto-sandbox/tools/bricks_out.json` (numpy 2.5.3, Python 3, this
  VM, 2026-12-16; pure arithmetic, no timing; ≈ 8 s). Output JSON is next to the script.
- Cantilever sweep and L2 tick scaling: `python3 -I -c` loop over f_t ∈ {0.05, 0.1, 0.2, 0.5, 3}
  MPa, ρ ∈ {2000, 2400}, h ∈ {0.2, 0.4} m with L = √(f_t·h/(3ρg)), g = 9.81 m/s²; L2 ticks =
  0.26 core-s × (bricks / 27,648) / 1.6 ms. Re-run in this session after writing, values match §3c.
- Other arithmetic in §3 is shown inline with its inputs.
