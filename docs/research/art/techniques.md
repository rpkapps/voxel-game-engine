# Tiny Glade: published techniques behind the look, and what they mean for our engine

> **Committed research note (ADR 0023, A24; revision 2 file).** Statements below that this note or
> its siblings are not committed, or that ADR 0023 is pending, predate the commit of 2026-12-16. A
> path `<scratch>/...` names the study scratch folder, which is not kept.

- **Scope:** how Tiny Glade's look is produced, according to primary and reputable sources, and
  which approaches fit this engine. This feeds the art-direction ADR (cozy diorama style as the
  default look). It is research input only. Nothing here is a decision.
- **Compiled:** 2026-12-16 by a research subagent. The repository was not modified.
- **Originality guardrail:** this file records general, transferable principles and techniques.
  We do not copy Tiny Glade's assets, UI, specific buildings, window or roof designs, characters
  (sheep, ducks), glade names, photo-mode filters, logos or exact visual identity. No screenshot is
  committed. The 9 Steam screenshots in `<scratch>/dl-steam/shots/`
  are copyrighted reference material; observations from them are tagged [OBS] and kept to style
  traits.

## 0. Evidence legend and method

| Tag | Meaning |
|---|---|
| **[C]** | Confirmed by a developer-authored primary source: Pounce Light's Steam posts, the Steam store page, the developers' own interview answers, or the developer's public repositories. Quoted, with URL. |
| **[C-3P]** | Confirmed by a reputable third party reporting a developer statement (80.lv news text quoting a tweet we could not open). |
| **[I]** | Inference by this report. The reasoning is given. Not a fact about Tiny Glade. |
| **[L]** | Lead only. The claim comes from a search-engine excerpt of a page that the proxy refused. It is unverified and must not be relied on. |
| **[OBS]** | Visible in the Steam screenshots. This is an observation of the result, not evidence of a technique. |
| **[?]** | Unknown: no source found. |

All numbers below are **developer-reported figures quoted from their posts**, not measurements by
this project (AGENTS.md rule 1). None of them may be copied into `docs/benchmarks/`.

**Method.**

- Steam news: 116 posts from 2022-12-08 to 2026-10-08, fetched through Steam's public events
  endpoint and read or keyword-searched in full.
- 80.lv: 17 articles fetched with curl. 80.lv's own text was read; the tweets it embeds were not
  readable.
- The Steam store page (already downloaded).
- Two of Tomasz Stachowiak's public repositories, read with shallow git clones:
  - `h3r2tic/kajiya` docs at commit `a4ffd34` (2024-02-16);
  - `h3r2tic/tony-mc-mapface` at commit `0f249d3` (2023-02-22).
- YouTube search-result metadata only (see §0.2).

### 0.1 Sources actually read

| # | Source | Kind | URL |
|---|---|---|---|
| S1 | 80.lv, "Exclusive: Tiny Glade Developers Discuss Bevy, Proceduralism, Publishers & Cozy Games", interview with Anastasia Opara and Tomasz Stachowiak by Theodore McKenzie, 30 May 2024 | primary (interview) | https://80.lv/articles/exclusive-tiny-glade-developers-discuss-bevy-proceduralism-publishers-cozy-games |
| S2 | Steam store page, "About This Game" and system requirements (fetched 2026-12-16) | primary | https://store.steampowered.com/app/2198150/Tiny_Glade/ |
| S3 | Pounce Light Steam news, individual posts cited inline by date and URL | primary | https://store.steampowered.com/news/app/2198150 |
| S4 | kajiya README and `docs/gi-overview.md` (Stachowiak's earlier renderer, made at Embark) | primary (developer's own) | https://github.com/h3r2tic/kajiya |
| S5 | Tony McMapface README and shader (Stachowiak's display transform, Feb 2023) | primary (developer's own) | https://github.com/h3r2tic/tony-mc-mapface |
| S6 | 80.lv news on the wall generator, roofs, windows, clutter and glue (2022–2024) | 3P reporting | listed inline |
| S7 | 80.lv, "Creativity of Rules and Patterns", a report on Opara's GDC 2018 talk about PICA PICA layout generation, 22 May 2018 | 3P report of a talk | https://80.lv/articles/creativity-of-rules-and-patterns/ |
| S8 | 80.lv, "Realistic Procedural Architecture for Games", interview with Opara, 20 Dec 2016 | primary (interview) | https://80.lv/articles/realistic-procedural-architecture-for-games/ |
| S9 | 80.lv kajiya news, 8 and 23 June 2022 (quotes from Stachowiak) | 3P reporting | https://80.lv/articles/a-new-rust-powered-global-illumination-system , https://80.lv/articles/rust-powered-global-illumination-system-revamped |

### 0.2 Sources found but not readable

- **GPC talk.** "Rendering Tiny Glades With Entirely Too Much Ray Marching", YouTube channel
  "Graphics Programming Conference", 59:20, id `jusWW2pPnA0`,
  https://www.youtube.com/watch?v=jusWW2pPnA0.
  - Only the YouTube search listing was readable. It gave the description opening ("Learn how Tiny
    Glade's custom engine draws lush meadows, fluffy trees, and player-created castles and towns.
    We'll explore a …") and YouTube's *auto-generated* chapter titles:
    1. Introduction to Tiny Glade
    2. GPU-driven rendering (1:29)
    3. "Nani engine implementation" (5:29; probably a mis-transcription, possibly of "Nanite")
    4. Shadows and temporal stability (11:26)
    5. Contact shadows and ray marching
    6. Global illumination
    7. Water reflections and refraction
    8. Ice rendering and effects
    9. Depth of field development
    10. Image formation and color
    11. Q&A and closing
  - Because the chapters are machine-generated, they only show which topics the talk covers. They
    are not a description of techniques.
  - Why it could not be read: the watch page redirected to a `www.google.com/sorry` bot check, so
    the transcript was not retrieved. That is a site bot check, not a proxy refusal. A way around
    the check was not attempted.
  - Speaker and date: secondary excerpts say the speaker was Stachowiak, at GPC 2024 in Breda.
    This is [L], not verified here.
  - **This talk is the single most important unread primary source.** A human or a session with
    access should watch it before the art-direction ADR names any specific rendering technique.
- **Digital Foundry video.** "Tiny Glade PC - Beautiful RT Visuals - 60FPS on a GTX 1060!",
  id `cvswAg5Lrtw`. A reputable third party. Only the title was read.
- **Developer tweets.** These hold Opara's and Stachowiak's technical breakdowns, which 80.lv
  embeds. twitter.com is refused by the proxy.
- **Other refused or unavailable sources:**
  - SIGGRAPH 2021 "Surfel GI" slides (advances.realtimerendering.com);
  - EA SEED PDFs (media.contentapi.ea.com);
  - the developer's site (pouncelight.games);
  - the GPC site (graphicsprogrammingconference.nl);
  - third-party talk notes (reducer.xgoose.org, news.ycombinator.com, hardforum.com, bsky.app);
  - the lousodrome.net kajiya summary;
  - the Wikipedia API (HTTP 429, rate limited).

---

## 1. Lighting and global illumination

**Confirmed history [C], from S3:**

1. **Jan 2023: unified lighting, deferred shading, TAA.** "Previously everything had its own
   lighting calculations, so the planks in a fence reacted to light differently than the pillars,
   the bricks, and so on … This gave us control in a single lighting situation, such as noon, but
   made it hard to achieve a pleasing look across all times of day. We've since unified all the
   lighting, and moved to deferred shading. The latter also allowed us to switch from multisample
   anti-aliasing (MSAA) to temporal anti-aliasing (TAA)."
   (2023-01-02, https://store.steampowered.com/news/app/2198150/view/3631620304671698760)
2. **Aug 2023: ray-traced GI and continuous time of day.** "We now have ray-traced global
   illumination, which is a fancy way of saying that objects bounce light between each other …
   (don't worry, no fancy new graphics card required; our hardware requirements stay the same!)
   … Previously, we had three individual settings, which we hand-tuned to look OK: noon, sunset,
   and midnight. Now all times of day are consistent, and can even smoothly transition into each
   other!" They add that the feature "has been brewing in the background for over four months."
   (2023-08-24, https://store.steampowered.com/news/app/2198150/view/3673302243803533512)
3. **Jun 2024 tuning.** "Tweaked global illumination. Light now bounces more naturally, and has
   less noise, especially in the shadows and on grass."
   (Demo 1.5.4, 2024-06-14, https://store.steampowered.com/news/app/2198150/view/6209981461620422328)
4. **Jul 2025 (1.14) fixes.** The 1.14 release notes
   (2025-07-29, https://store.steampowered.com/news/app/2198150/view/561377319446381083) list:
   - "Improve quality of indirect lighting's rough specular reflections"
   - "Make 'white wall' albedo actually white in global illumination (it was greenish)"
   - "Fix colors of trees & terrain in global illumination"
   - "Fix indirect light leaking through terrain"
   - "Improve accuracy of shadows in global illumination"
5. **Sep 2026 (1.16): the GI is low-cost ray tracing against simplified geometry in a BVH.**
   "We use ray tracing for indirect light, but it's not the fancy RTX-like ray tracing that modern
   GPUs have -- ours is very potato so that it can run on old machines. It uses heavily-simplified
   geometry, and before this update, completely lacked roofs. Well, we're upgrading the potato
   slightly: roofs are now welcome in our Bounding Volume Hierarchy, and lighting is a bit more
   realistic around them. BTW if this makes your indoor scenes too dark, give us a shout!" The same
   notes add "Improved indirect lighting stability and detail."
   (2026-09-23, https://store.steampowered.com/news/app/2198150/view/692021394394841187)
6. **Screen-space GI is used, at least for UI icons.** "the rendering of icons for the clutter
   picker UI was one of the heaviest things in the game, graphics-wise (how? screen-space global
   illumination in the icons, of course)."
   (1.16.3, 2026-09-26, https://store.steampowered.com/news/app/2198150/view/692021394394842713)
7. **Auto-exposure exists.** "Speed up brightness adaptation, and fix flicker therein" (1.14
   release notes, URL as item 4).

**Lineage [C], from the developer's own repository (S4).** kajiya is "Experimental real-time global
illumination renderer made with Rust and Vulkan". Its features include:

- "Volumetric temporally-recurrent irradiance cache for 'infinite' bounces";
- "Ray-traced diffuse final gather";
- "Temporal super-resolution and anti-aliasing";
- "Natural tone mapping";
- "Physically-based glare";
- "Contrast-adaptive sharpening".

`docs/gi-overview.md` describes:

- a half-resolution ReSTIR GI final gather (one ray per 2×2 pixels);
- ReSTIR sample validation every third frame;
- a near-field / far-field split to keep micro-detail;
- a sparse clipmap irradiance cache (12 × 32³ levels, voxels allocated on demand where queried,
  "rank" voting to stop leaks, L1 spherical harmonics output);
- SSAO used to narrow and weight the spatial resampling kernels, not as direct lighting;
- ray-traced sun shadows with a denoiser;
- a 64×64×6 sky cube map driven by Felix Westin's MinimalAtmosphere.

80.lv quoted Stachowiak on the cache: "The irradiance cache uses clipmaps, and is output-sensitive:
sparsely allocated only where queried; lookups vote on positions to trace from. Quite resilient to
leaks despite the low resolution." (S9, 23 June 2022)

**Earlier lineage, PICA PICA surfel GI.** Search excerpts of the SIGGRAPH 2021 "Surfel GI" slides
say: "The basic GIBS algorithm was implemented in 2018, as part of EA SEED's PICA PICA ray tracing
showcase. It was developed for that demo primarily by Tomasz Stachowiak." [L]: the PDF host was
refused, and the quote comes from a search excerpt. If true, it means both of his earlier GI systems
are surface- or voxel-attached radiance caches fed by sparse rays.

**Leads [L]** (search excerpts of Stachowiak's tweets and of third-party talk notes; none opened):

- GI rays march in screen space first, then fall back to a BVH of coarse proxy geometry.
- A 2023 prototype called "Potato Lumen" traced one ray per 16 pixels with ReSTIR.
- Third-party notes mention a three-pass spatio-temporal denoiser.

These leads agree with items 5 and 6 above but are not confirmed.

**Inference [I].**

- The shipped GI is a hybrid: screen-space reuse plus software BVH tracing against simplified proxy
  meshes, with temporal accumulation.
- Reasons:
  - "heavily-simplified geometry" and the "BVH" (item 5);
  - screen-space global illumination exists in the codebase (item 6);
  - the bugs named in item 4 (greenish white walls, wrong tree and terrain colours in GI, light
    leaking through terrain) are typical of a proxy representation whose albedo and occlusion
    drift from the rendered geometry.
- Whether it caches irradiance in world space, as kajiya does, is **[?]**.

**Unknown [?]:** rays per pixel, cache structure, denoiser, the specular method, the sky lighting
term, and whether AO is separate.

## 2. Local lights

**[C]** 1.11 notes, 2024-12-16
(https://store.steampowered.com/news/app/2198150/view/527581130405184887):

- "Light limit has been lifted from 32 to 32,768".
- "Lantern light intensity can now be chosen among 3 values".
- "Lantern light colors now have equal luminous power (so blue and purple look similar in intensity
  to other colors)".

Earlier, "only 32 lights actually illuminate things" (2024-11-26,
https://store.steampowered.com/news/app/2198150/view/4469354702763461776). Window light colour is
customisable (Patch 1.8.3, 2024-09-27,
https://store.steampowered.com/news/app/2198150/view/4705788605356030874). Lanterns light the fog
(1.16, §4).

**Unknown [?]:** the many-light algorithm ("fancy lighting tech").

## 3. Shadows

**[C]**

- **1.14 (2025-07-29, URL in §1 item 4):** "Discard tiny distant objects from being shadow casters".
- **1.16 (2026-09-23, URL in §1 item 5):**
  - "Our shadow maps now adapt rather precisely to what the camera is seeing … Nerd note: we've
    switched to Sample Distribution Shadow Maps + receiver-mask-based culling. Volumetrics wanted
    to ruin it all, so we also ray trace tiny cascaded shadow maps for the fog."
  - From the 1.16 beta: "Cap draw distance for shadows so they don't flicker in Tiny Ocean"
    (https://store.steampowered.com/news/app/2198150/view/715663387750566054).

**[?]** Contact shadows and temporal stability of shadows are only chapter titles of the unread
talk (§0.2). The shadow filtering method is unknown.

## 4. Sky, atmosphere, fog and time of day

**[C]**

- **Sky backdrop (May 2024).** "we added distant hills, clouds, sun, and a dramatic moon" (emoji omitted)
  (2024-05-02, https://store.steampowered.com/news/app/2198150/view/4207001628979187283).
- **Time of day.** Continuous, with a circular "time of day" UI with "circular sliders, allowing
  more precise control over sun angles" (Demo 1.6.11, 2024-08-27,
  https://store.steampowered.com/news/app/2198150/view/4270062171537805463). It used to be presets
  (§1 item 2).
- **Sky banding (1.14).** "Fix color banding on sky by dithering it"; "Fix gradient inversion /
  dark outline around the sun"; "Fix additional color banding on sky and other smooth gradients
  coming from image rescaling" (URL in §1 item 4).
- **Fog (1.16).** "The 'time of day' menu now has controls for fog. You can change its density,
  height, and how much it clings to the ground … this took a complete rewrite of our participating
  media renderer; we've now switched to the 'froxels' method, which also allowed us to cheaply
  integrate local lights, so lanterns illuminate the fog now." In winter glades "there is now a
  snow control, too." (URL in §1 item 5)
- **Fog height source (1.16 beta).** "Got rid of the terrain_height and terrain_fog_height textures.
  They're now derived from the background terrain meshes" (beta notes URL in §3).

**[?]** The sky and atmosphere model, the cloud technique and the moon rendering are not stated.
kajiya used MinimalAtmosphere (S4); whether Tiny Glade does is unknown.

## 5. Post-processing: anti-aliasing and upscaling, depth of field, bloom, tone mapping, grading

**Softness is an explicit art-direction choice [C].** "Tiny Glade's visual presentation is
intentionally soft, but whether you like the softness or not is a matter of personal taste, display
device, and visual ability. We've now added a simple contrast-adaptive sharpening filter to the game.
It's disabled by default" (Demo 1.7.17, 2024-09-18,
https://store.steampowered.com/news/app/2198150/view/4708039771669986602).

**Anti-aliasing and upscaling [C]:**

- MSAA was replaced by TAA in Jan 2023 (§1 item 1).
- Render scale is "the primary means of controlling performance vs quality". It was unlocked
  above 1.0 for supersampling ("render scale to 2.0, the game will internally render at
  3840x2160") and is clamped automatically by video memory (1.7.17, URL above).
- 1.14 added "edge-adaptive spatial upsampling" for scale < 1.0 and "clamp negative ringing in
  image resampling" (URL in §1 item 4).
- **TGSR** ("Tiny Glade Super Resolution", their own temporal upscaler), from 1.13 (2025-03-08,
  https://store.steampowered.com/news/app/2198150/view/525336841073722747): "Compared to TAA with
  100% resolution scale, 'TGSR Quality' can result in ~50% less GPU power use while maintaining
  good image quality". They did not integrate DLSS, FSR or XeSS, citing licensing, the lack of
  Vulkan support in public XeSS 1.x, and vendor integration expectations.
- **TGSR 2.0** (1.16): "It uses a tiiiiiiny neural network to make better decisions about color
  than a hand-tuned thing realistically could … look more stable and less ghosty" (URL in §1
  item 5).

**Depth of field [C exists / ? method]:**

- DoF exists. 1.14 fixes include "Fix depth of field artifacts in close-up tree branches" (URL in
  §1 item 4). The 1.16 beta includes "Fix blackness from Depth of Field on olde GeForce RTX drivers"
  and "Fix intermittent overblurring in screen corners" (URL in §3).
- Photo mode has a mode "that makes everything look suuuuper tiny" (2024-05-30,
  https://store.steampowered.com/news/app/2198150/view/4156338670598989647). A later note names
  it: "When panning the camera with keyboard keys in tilt-shift photo mode, it is 4x slower now"
  (Demo 1.1.3, 2024-06-02,
  https://store.steampowered.com/news/app/2198150/view/4156338670610637714).
- [OBS] Strong miniature-style blur in the foreground and background appears in photo-mode
  screenshots, and milder blur in build-mode screenshots.
- The algorithm is **[?]** (talk chapter "Depth of field development").

**Bloom [C].** "Add subtle glare ('bloom') around bright objects" (1.14, 2025-07-29, URL in §1
item 4). The 1.14 beta notes add "Make bloom scale resolution-independent"
(https://store.steampowered.com/news/app/2198150/view/526474787656040503). Before 1.14 the game
shipped without bloom; it was added at most "subtle".

**Tone mapping [?].** No Tiny Glade source names the display transform.

- [C, S5] In Feb 2023, during Tiny Glade's development, Stachowiak published **Tony McMapface**:
  "a display transform intended for real-time applications such as games. It is intentionally
  boring, does not increase contrast or saturation, and stays close to the input stimulus where
  compression isn't necessary." It ships as a 48³ LUT after a `x/(x+1)` encoding, and models the
  Helmholtz–Kohlrausch effect, hue preservation with a deliberate Bezold–Brücke shift, and selective
  desaturation. It is MIT/Apache-2.0.
- [I] Its use in Tiny Glade is plausible but **unconfirmed**. A web search found no source linking
  the two.

**Grading and filters [C]:**

- **Photo-mode filters** (2024-09-13,
  https://store.steampowered.com/news/app/2198150/view/6903544142289577746): "camera filters … can
  drastically alter the tone"; a "painterly" effect "which overlays brush strokes (similar to the
  main menu effect)"; and a "sculpture" mode "which turns everything white, leaving only the
  interplay of geometric details and light".
- **The filters are LUT images.** "Our code for loading the image filters (LUTs) for photomode was
  trying to load all '.png' files" (1.16.5a, 2026-10-08,
  https://store.steampowered.com/news/app/2198150/view/714540659097207738).
- **Filters in build mode.** Since 1.14 "the filters, brightness, contrast and saturation
  adjustments will now also be applied in build mode" (URL in §1 item 4).
- **Settings.** 1.13 added "brightness and gamma settings" and "graphics quality presets" (URL in
  the TGSR item above).

## 6. Geometry generation: walls, stones, roofs, windows, damage and ruins

**Overall approach [C]:**

- **GPU, real time.** Opara: "Tiny Glade actually started as a hobby weekend project to test
  rendering, but I needed something in the scene. So I was like, 'That's cool, I can actually do
  procedural generation on the GPU and in real-time rather than offline'" (S1).
- **Many bespoke generators.** Opara: "there are a lot of algorithms and generators, each tailored
  to a specific element of the game and how it should behave. For each of these elements, we've
  designed a pipeline that supports creation, assembly, morphing, or deforming – whatever it takes
  to achieve the desired look." (S1) The same point in a Steam post: "There are entire chains of
  bespoke procedural algorithms feeding into one another" (2023-04-27,
  https://store.steampowered.com/news/app/2198150/view/3682298662732600151).
- **Hand-written rules, not generative AI.** Opara: "I create every single rule that goes into the
  system. In Tiny Glade, everything was hand-crafted by Tom and me" (S1).
- **Every piece is assembled.** Store page (S2): "watch the game carefully assemble every brick,
  pebble and plank, adapting to your whim. Draw a path through a building? A door pops up! Raise
  the building? Columns and beams line up to support it … whatever you make will look cozy out of
  the box."

**Bricks, tiles and planks as individual pieces [C]:**

- Roofs: "Just as walls are constructed from individual bricks, roofs are assembled from tiles"
  (2022-12-18, https://store.steampowered.com/news/app/2198150/view/3631620304671700800).
- Gable roofs: "since our generators assemble things brick-by-brick, cutting them into the right
  shapes was hard work" (2024-07-15,
  https://store.steampowered.com/news/app/2198150/view/6294426665445590928).
- **Wooden walls:** "Our initial prototype was simply a texture, but we weren't happy with how it
  looked. A big part of Tiny Glade's charm is how touchable everything looks. Thus, in the end, each
  wooden plank is its own little piece, arranged individually by the game just like the bricks."
  (2026-07-11, https://store.steampowered.com/news/app/2198150/view/684131849711125776)
- Object limits rose over time: bricks 1M → 2M and roof tiles 128k → 256k (1.11, URL in §2); walls
  10k → 131,072 and most objects to 1 million (1.16, URL in §1 item 5).

**Construction "chemistry" rules [C]:**

- **Paths, terrain and walls interact** (Jan 2023,
  https://store.steampowered.com/news/app/2198150/view/3651890488940565185):
  - "Each stroke creates a hill with its own height … as well as steepness … The steeper the hill,
    the rockier it is";
  - "If you lead a path through the rocks, the path will turn into stairs";
  - paths through walls form gates and arches (2023-04-27 post above).
- **Load-dependent supports:** "when the wall is raised high, the wooden lintels and posts turn
  into stone arches and pillars to support the additional weight" (2023-04-27). 80.lv: the
  generator creates "pillars if the arch in the wall is too wide to support itself" [C-3P] (30 Sep
  2022, https://80.lv/articles/anastastia-opara-s-procedural-wall-generator-now-has-pillars).
- **Elevated buildings** (2024-01-30,
  https://store.steampowered.com/news/app/2198150/view/3977309173904464146):
  - "we want the elements to look cohesive with each other, so adding elevated buildings meant
    additionally designing a set of systems that would 'glue' the pieces together. Thus, we
    automatically place brackets, supports and stone pillars, which will re-adapt";
  - "tiled roofs and flat roofs used to have an unsightly seam - now they will have a row of
    merlons".
- **Windows** (2023-04-27): "they fuse, adapt, bloom with plants, and become adorned with miniature
  clutter". They also turn into doors on stone floors, attach to roof edges and corners, and adapt
  to roof shape (2024-03-14,
  https://store.steampowered.com/news/app/2198150/view/5970156536060713334).
- **Half-timbering:** "The half-timber pattern adapts to where you place windows" (2024-07-15).
- **Chimneys:** "if there isn't enough space, they turn into small vent pipes" (2024-07-01,
  https://store.steampowered.com/news/app/2198150/view/4220517501568004801).
- **Ivy** grows on buildings, with a flowery variant that avoids windows (2023-08-02,
  https://store.steampowered.com/news/app/2198150/view/3651908241702917544).
- **Unsupported stairs** get a cosmetic effect: "when stairs are unsupported, a magical effect will
  appear to help them levitate" (1.14 release notes, URL in §1 item 4).
- **Closed loops:** "Now utilizing the breakthrough technology of Euclidean division, we bring you a
  fix" for seams in arches on closed loops (Demo 1.7.10, 2024-09-11,
  https://store.steampowered.com/news/app/2198150/view/4612337645064844941).

**Damage, wear and ruins [C]:**

- **Plaster damage around windows** [C-3P]: windows "add some irregular damage to the plaster they
  come in contact with", and the setup "uses a single float vertex attribute to encode signed
  distance to windows" (80.lv, 14 Sep 2023,
  https://80.lv/articles/procedural-windows-in-pounce-light-s-tiny-glade-get-an-upgrade/).
- **Wear (1.14):** "Add subtle edge damage and remove green noise overlay from roof tiles"; "Make
  stair bricks look more random" (URLs in §1 item 4 and §5 bloom item).
- **Ruins are drawn:** "We would no longer just create ruins -- suddenly we were building cozy
  cottages" (2022-12-18). [I] Ruins come from the same wall tools (low, broken wall runs) plus
  weathering. **No source describes physical destruction in Tiny Glade.** No source mentions debris or
  rubble.

**Surface detail and level of detail [C]:**

- **Cobblestone:** "I started toying with parallax mapping, and after a few promising experiments
  … why shouldn't we make cobblestone with it" (2025-05-18,
  https://store.steampowered.com/news/app/2198150/view/507328875549688874). 1.14 adds "parallax
  mapping to floors (ray march all the things!)".
- **Distant bricks become an SDF:** "Reduced brickitis (bricks popping through plaster as you zoom
  out -- the distant brick LoD is now an SDF because we always need more raymarching in the game"
  (1.16, URL in §1 item 5).
- **Mesh LOD:** "Tweak level of detail selection for plank meshes" (1.14).
- **Textures and authored assets exist:**
  - "Fixed texture seam in path texture" (Demo 1.1, 2024-06-01,
    https://store.steampowered.com/news/app/2198150/view/4156338670606635820);
  - "Update stone floor texture" and "Enable BC7 texture compression for more assets" (1.14);
  - "Fixed some wood textures not tiling properly" (1.16);
  - clutter is authored glTF: "Fix normal mapping strength in GLB (clutter)" (1.16.1, 2026-09-24,
    https://store.steampowered.com/news/app/2198150/view/692021394394842402);
  - "solid vertex color object[s]" such as cloth hangers (1.13).
- **Incremental, lazy recomputation:** "the biggest improvement is doing computations only when and
  *where* necessary … drawing a path/terrain affects only some regions … and then only those cause
  walls … to recompute. It's an ongoing effort to make every game system as sleepy as possible"
  (2024-03-14). 1.14: "Make the processing of decorators (windows etc.) lazy".
- **Gridless input:** "We made walls respond to how quickly they're being drawn, so you easily get
  both smooth and sharp corners" (2023-02-17,
  https://store.steampowered.com/news/app/2198150/view/3669907614196390626).

**[OBS]:**

- stones and bricks are chunky, slightly irregular, with soft bevelled edges and per-piece colour
  variation;
- roof tiles are individually offset;
- rocks are large faceted low-polygon shapes with flat-shaded planes;
- the palette is warm beige stone, muted teal, green and terracotta roofs, and saturated but
  softened flower accents.

**Opara's earlier, documented procedural-art principles** (S7, S8). These are the most
transferable material for expressing style as rules:

- **Hierarchy of modules (S8, 2016):** "once a window is placed, it allows an overhang and a window
  frame to be put on top of it … You probably wouldn't want a chimney to drive the placement of
  the whole building."
- **Repetition and believability (S8):** "we are very sensitive to patterns and repetitions … a
  slightest offset from the stereotype … will result in a model looking artificial or
  'computer-made'." Work proceeds like painting: "first, you make very wide and general brush
  strokes and only then … you start refining," with a "resolution for details".
- **Interest needs dependencies at every scale (S7, the 80.lv report of her GDC 2018 PICA PICA
  talk):**
  - "Noise … is quite tiring as our brain simply can not find any pattern";
  - "by increasing the number of object occurrences, its overall interestingness is decreased.
    Therefore a good point to keep in mind is supplying engaging dependencies on every scale";
  - layouts need "logical constraints that are tied to existing experiences" plus "a central piece
    and compositional guidelines";
  - composition is balanced with a "compositional gravity" mass model, after Arnheim's *Art and
    Visual Perception*.

## 7. Vegetation: grass, flowers, trees

**[C]:**

- Grass "is now twice as fast" after the Vulkan port, and "with a screen full of it on the Steam
  Deck, Tiny Glade runs at around 84 FPS … That still drops to 30 FPS in a complex build"
  (2023-02-17).
- **1.16 rewrite:** "you can now paint colorful flowers and grain plants … 'paint over' the same
  plant to make it bushier … The grass is also much more detailed now, and looks fluffier in the
  distance. Nerd trivia: … our grass system just wouldn't scale … we had a new authoring &
  rendering system, loosely inspired by 'Nanite Foliage', and it enabled us to add all sorts of
  plants, not just grass." (URL in §1 item 5)
- **Trees:**
  - 80.lv reports "fluffy stylized trees and flowers" being added to the generator in 2022 [C-3P]
    (30 Sep 2022 URL above);
  - "Revamped tree see-thru" so canopies fade when they block the view (Demo 1.7.10);
  - "Better naked tree creation for Olden & Winter glades: now every 2nd tree will be
    deterministically a naked one, no more randomness" (Patch 1.10.2, 2024-10-23,
    https://store.steampowered.com/news/app/2198150/view/4520017023211911883).

**[OBS]** Tree canopies are clusters of painterly leaf shapes with strong subsurface-like
brightening on the sunlit side. Grass is dense and soft.

**[?]** Tree construction (procedural or authored), leaf shading, wind animation and grass LOD
details are unknown.

## 8. Water and ice

**[C]:**

- Water is painted with a tool.
- "the water … slightly changes its appearance based on the glade you choose - and even turns into
  ice in Winter" (2024-09-13).
- "Reduce temporal smearing and edge artifacts on water" (1.13).
- "Give ducks the water ripple smoothness they deserve"; "Fixed blackness in water rendering with no
  water bed" (1.16 beta notes, URL in §3).
- "Add random slits to lilypads" (1.14).

**[?]** The method is unknown. "Water reflections and refraction" and "Ice rendering and effects"
are auto-generated chapter titles of the unread talk.

**[OBS]** Ice shows a crack pattern over a dark, translucent body.

## 9. Snow and seasons

**[C]:**

- Five glade themes. On the fifth: "a myriad of snowflakes blanketed the land, creating this
  delicious caffè-latte collage of white on orange brown … We love how the colorful buildings
  really pop on the white canvas of snow" (2023-12-14,
  https://store.steampowered.com/news/app/2198150/view/7602703156611198380).
- On season themes: "the manor from the video in Autumn & Olden glades. I liked how different the
  moods felt" (2023-11-03,
  https://store.steampowered.com/news/app/2198150/view/3801661174273280833).
- "Fix snow on platform borders and auto-generated stairs" (1.14).
- A snow control in the time-of-day menu (1.16).

**[OBS]** Snow sits on upward-facing surfaces of rocks, roofs and tree canopies.

**[I]** This suggests snow coverage driven by surface normals, applied to generated geometry; the
1.14 fix implies it is evaluated per generated element. **[?]** Not stated.

## 10. Particles and ambient life

**[C]:**

- Chimney smoke ("Toggleable chimney smoke", 1.13).
- Fireflies: "Doubled firefly count at night" (Demo 1.4, 2024-06-08,
  https://store.steampowered.com/news/app/2198150/view/4172101902795921424).
- Roof tiles bounce when a tower rises quickly (2023-01-02).
- Birds, ducks, fish and sheep.
- A "magic effect" on unsupported stairs (1.14).
- The store page: "Ivy envelops your buildings, sheep waddle through your paths, and fireflies light
  up the night" (S2).

**[?]** Particle techniques are not described.

## 11. Performance and hardware targets

**Requirements [C] (S2, Steam store page, read 2026-12-16):**

- **Windows minimum:** "For 720p: A graphics card with Vulkan 1.2 support and 2+ GB of video memory:
  Radeon R9 270 …, GeForce GTX 670 …, Intel Iris Xe, or similar"; 4 GB RAM.
- **Windows recommended:** "For 1080p: … 4+ GB of video memory: Radeon RX 580, GeForce GTX 1060,
  Intel Arc A380, or similar".
- **Linux minimum:** 3+ GB VRAM.
- **macOS:** "Apple M1 or Apple A18 Pro (Apple silicon only)" minimum, "Apple M3" recommended.
- **Unsupported:** "laptop NVIDIA Kepler series … and older Intel HD Graphics series".

**Developer-reported figures [C]** (their numbers, not ours):

- Steam Deck: ≈ 84 FPS with a screen full of grass, 30 FPS in complex builds (Feb 2023).
- Steam Deck Verified (2025-03-13,
  https://store.steampowered.com/news/app/2198150/view/655941948402565168). Deck defaults: "TGSR
  Quality" and a 30 FPS limit, "around 3h on a full battery" (1.13).
- VRAM requirement reduced by ≈ 700 MB, and the framerate on an R9 270 "doubled" (1.7.17).
- A pre-RTX NVIDIA regression: "GTX 1080 Ti have been getting terrible performance, in the
  ballpark of 40 FPS". The cause: "if you use 'vkCmdDrawInstancedIndirectCount' [sic] on pre-RTX
  NVIDIA hardware, you'll be paying a hefty price for that 'maxDrawCount' parameter. Wish I had known
  before changing most of our rendering to use it". Hardware tested: "RTX 3080, RTX 2080, GTX 1060,
  GTX 760, RX 6800 XT, Vega 5, R9 270, Arc A380, and UHD 630" (Demo 1.5.3, 2024-06-13,
  https://store.steampowered.com/news/app/2198150/view/6209981461618104394).
- Frame rate "doubling in more complex builds" from CPU optimisations (1.14).
- Integrated GPUs: they fall back to host memory when DEVICE_LOCAL memory is scarce (Demo 1.7.20,
  2024-09-19, https://store.steampowered.com/news/app/2198150/view/4708039771673391042).

**Practices [C]:**

- "Tom made an automatic system that tracks performance for each of our builds" (2024-01-30).
- CPU "Eco mode" on by default: "switched our task scheduler to let the CPU sleep more" (Demo
  1.7.10).
- "Default FPS limit to 60 for new game installations" (1.14).

**[C, title only]** Digital Foundry's video title claims "60FPS on a GTX 1060" (§0.2). Not watched.

## 12. Engine and tech stack

**[C] (S1 and S3):**

- **Rust, with a modified Bevy ECS.** Stachowiak: "we're still using a modified version of Bevy to
  this day … at the base level we have the framework called the ECS". Rendering moved off Bevy:
  "our needs outscaled what Bevy could provide at the time, as the need for the project was to have
  prettier graphics and better procedural generation on the GPU".
- **Vulkan.** The prototype used OpenGL; the move to Vulkan was for validation layers and
  cross-platform support ("we also wanted Tiny Glade to work on Linux"). Opara: "We also needed a
  lot of compute shaders … Thanks to the transition to Vulkan, we were able to control pretty much
  the whole pipeline, all the way from authoring textures and assets … all of the rendering passes,
  and all the generation of the CPU and GPU."
- **Port date:** "We've ported our graphics engine from OpenGL to Vulkan" (2023-02-17).
- **GPU-driven rendering:** indirect-count draws (Demo 1.5.3); "moving it to our GPU-driven
  pipeline" (1.14 beta).
- **Backends and platforms:**
  - "Parallelize Vulkan command buffer recording" and "Move from compute- to raster-based
    presentation" (1.14);
  - "(Windows) Vulkan is now statically linked into Tiny Glade" (Demo 1.1, URL in §6);
  - "rewritten our Vulkan renderer's backend" (1.16);
  - "64-bit integers in shaders" are required (1.16.1 workaround for Intel Iris Plus);
  - macOS: "we ended up rewriting half of our graphics engine to support it well" (2026-05-13,
    https://store.steampowered.com/news/app/2198150/view/692009343487311899); 1.14 listed "Add
    compatibility with MoltenVK 1.3+";
  - windowing: winit, plus SDL2 on Linux (1.16).
- **Team:** two full-time developers plus two audio collaborators (2024-08-08,
  https://store.steampowered.com/news/app/2198150/view/4357881096235291359). Their titles in S1:
  "Procedural Artist" (Opara) and "Rendering Artist" (Stachowiak).
- **Recognition:** nominated for the BAFTA 2025 Technical Achievement award (2025-03-14,
  https://store.steampowered.com/news/app/2198150/view/655941948402565552).

## 13. Audio (for comparison with ADR 0016)

**[C]** Sound designer Martin Kvale (2023-11-29,
https://store.steampowered.com/news/app/2198150/view/3887232108503707091):

- "Most of the sounds in Tiny Glade have been recorded out in the real world. Some of them come
  from actual bricks, doors, wood planks."
- Playful sources: "I flip the pages of a small notebook for the flopping roof tiles".
- The goal: "it helps sell the visuals too. It sorta makes you intuitively understand the texture
  and weight of the building blocks. Still, Tiny Glade is not about simulating reality - it's about
  doodling charming dioramas."

Implementation notes:

- "Add ray-traced occlusion for water ambience and duck landing & takeoff SFX" (1.11.1,
  2024-12-19, https://store.steampowered.com/news/app/2198150/view/526455771572994098).
- "Brick column sound cannot play more often than 40ms now" (Demo 1.7.10).

## 14. Stated art-direction principles (developer quotes, [C])

1. **Touchability.** "A big part of Tiny Glade's charm is how touchable everything looks"; every
   brick, tile and plank is its own piece (§6).
2. **Soft image.** "visual presentation is intentionally soft"; sharpening is off by default (§5).
3. **Cohesion.** "we want the elements to look cohesive with each other"; glue systems hide seams
   (§6).
4. **Cozy by default.** "whatever you make will look cozy out of the box" (S2).
5. **Lighting consistent at every time of day,** not hand-tuned per preset (§1).
6. **Mood is set by theme or season (glade) and filters, not by geometry:** water turns to ice, and
   colourful buildings "pop on the white canvas of snow" (§8, §9).
7. **Satisfying construction.** "It's just tangibly pleasant to watch something being built up in
   front of your eyes" (Stachowiak, S1).
8. **Warmth.** On the cozy-games feeling: "almost reminding me a bit of the fuzzy warmth after
   watching a Ghibli movie" (Opara, S1). This describes the genre's feel, not a rendering reference.

## 15. What remains unknown [?]

- The tone mapper or display transform, and the exposure method beyond "brightness adaptation".
- The sky and atmosphere model, the cloud technique and the night look.
- The GI internals: ray budget, cache, denoiser, specular method; screen-space-first is only [L].
- The DoF algorithm, how focus is chosen in build mode, and the bokeh shape.
- Water, ice and snow shading.
- The grass, flower and tree construction and rendering details beyond "loosely inspired by
  'Nanite Foliage'".
- The shading model: PBR or not; any stylised terms such as wrap lighting or rim light.
- The colour palette values; the curated colour wheel's contents.
- World scale in metres (brick size, glade size). Only relative figures are given: buildable area
  "almost 2x", and the full game "23.9x of the demo" (2024-07-01).
- Whether Tony McMapface is used.

---

## 16. Relevance to our engine

Read against `docs/ARCHITECTURE.md` §1–§7 and ADRs 0005 (B8P voxel format, O7 smoothing),
0011 (wgpu, trace-first frame P0–P7, GPU cosmetic only), 0014 (VSRC, sun map + near rays,
Hillaire sky, Nubis clouds, froxel fog, AgX, bloom) and 0016 (physically based audio).

**Overall verdict [I].** Tiny Glade's *look* rests on four ingredients, each of which our
architecture already has or can express as data:

1. physically consistent dynamic GI and time of day;
2. a soft, filmic image (TAA or upscaler, DoF, subtle bloom, no sharpening);
3. rule-based procedural assembly of many small, irregular, individually varied pieces;
4. curated palettes and grading per theme.

Its *pipeline* does not transfer: GPU-generated meshes, a rasterised G-buffer, GPU-driven indirect
draws, authored textures and glTF clutter, and sample-based audio. Take the principles and the
consistency lessons; do not take the pipeline.

### 16.1 Approaches that fit, and why

| Tiny Glade approach (tag) | Our counterpart | Why it fits / what to take |
|---|---|---|
| Unified lighting plus GI replacing hand-tuned per-preset lighting, so every time of day stays consistent (§1, [C]) | ADR 0014: VSRC on every tier; sun, sky and weather changes apply in the same frame | It validates our choice: the cozy look must come from *materials, palette and grading as data* on top of one physically based lighting model, never from per-scene lighting hacks. Their history is a cautionary tale: per-object lighting worked at noon only. |
| Cheap GI ("very potato") on simplified geometry that runs on GTX 670 / R9 270-class GPUs (§1, §11, [C]) | VSRC traced against the voxel world and its LOD bricks (ADR 0014 §1, ADR 0005 §4) | Our voxel world *is* the simplified ray-tracing geometry, and it shares the render material table. Their bug list (greenish "white wall" albedo in GI, wrong tree and terrain colours, light leaking through terrain, roofs missing from the BVH, indoor brightness changes) is the proxy-mismatch class. Our single representation avoids it by construction, except at coarse LODs and thin shells. ADR 0014's B-L4+ leak suite covers thin shells; add a check that GI albedo equals render albedo per material. |
| Surface- or voxel-attached radiance caches in the developer's lineage: kajiya's clipmap irradiance cache with rank voting (S4, [C]); PICA PICA surfels ([L]) | VSRC: a cache per (exposed 4³ cell, face), short cosine gathers, infinite bounces | The same family. kajiya's "rank" voting against leaks and its near/far split for micro-detail are documented techniques worth adding to the B-L7 candidate list for micro-visibility (ADR 0014 §3 leaves that algorithm open). Adopting either needs B-L7 evidence, not this report. |
| Froxel fog with density, height and ground-clinging controls; local lights inside the fog; ray-traced tiny shadow cascades for fog (§3, §4, [C]) | D26 froxel fog fed by height-fog layers and local volumes; the sun map serves froxels (ADR 0014 §4) | A direct match. Expose fog density, height, falloff and the in-scatter tint as **style and weather data** per biome or time of day. Local-light in-scattering is an addition to note for the froxel pass. |
| SDSM shadow maps plus receiver-mask culling; tiny distant casters dropped (§3, [C]) | O8: GPU sun depth map (traced, dirty-rect) far, traced shadow rays near | SDSM-style fitting of the map to the visible depth range is a candidate *parameterisation* of our sun map (B-L8), not a new algorithm. Casters are already voxels, so per-caster culling does not apply directly. |
| 32,768 local lights; lantern colours normalised to equal luminous power; 3 intensity steps (§2, [C]) | ADR 0014 §3: one many-light direct algorithm chosen by B-L6/B-L7; emission in the material record | Take the **data rule**: palette-chosen emitter colours are normalised by luminance so that colour choice does not change brightness. It fits as a `material_lint` rule or as an emission-authoring convention. |
| Intentionally soft image; TAA then an in-house temporal upscaler; render scale as the main quality knob; supersampling above 1.0; sharpening off by default (§5, [C]) | P5 TAAU; `LodPolicy.internal_res` (ADR 0007) | It fits. The art-direction ADR should state a soft-by-default image as a style parameter (sharpening amount 0, TAAU sharpness tuned soft) so that softness is data, not a hard-coded filter. |
| Subtle bloom, auto-exposure, sky dithering against banding (§4, §5, [C]) | ADR 0014 §8: AgX, histogram exposure, energy-conserving bloom | Already planned. Add sky and gradient dithering (cheap, general). Bloom strength belongs in style data, defaulting to "subtle". |
| Photo-mode and in-game filters stored as LUT images; brightness, contrast and saturation sliders; painterly overlay; "sculpture" (all-white albedo) view (§5, [C]) | P7 post; debug views; JSON-reloadable config (G-A5) | A strong fit with "style is data". Apply a **look LUT** (grading) after AgX, plus scalar grade parameters, all hot-reloadable. The all-white albedo view is a useful debug view for us too: it isolates lighting from palette, which helps verify GI independently of style. |
| Seasons and themes change mood on the same build: water turns to ice, snow coverage, per-theme water appearance (§8, §9, [C]) | Weather as deterministic simulation output (ARCHITECTURE G-G6); material table hot reload | It fits as **theme data**: palette swaps, grading LUT, fog presets, snow-coverage parameters. The weather *state* stays simulation-owned (R1); its *look* is presentation data. |
| Rule-based procedural assembly ("chemistry"): a path through a wall makes a gate; raising a wall turns lintels into arches and pillars; arches too wide get pillars; elevated parts get brackets and supports; seams get merlons; windows fuse; ivy avoids windows; chimneys become vents when space is short (§6, [C]) | vx-gen generator programs (SDF, grammar, L-system); `EditOp::Fill` through admission (ADR 0010); integer and deterministic (ADR 0009) | The rules transfer well as grammar rules over voxel structures. Our version is stronger, because supports can be *load-bearing* in vx-struct rather than cosmetic. Rules must run on the CPU as deterministic commands (D1, D23), not as GPU generation. |
| "Every brick, pebble and plank" as an individual, irregular piece; per-piece colour variation; Opara's "dependencies on every scale" and her warning about offsets from the stereotype (§6, S7, S8, [C]) | Per-voxel `pcg3d` variation, `albedo_var`, noise and weathering in the 32 B material record (ARCHITECTURE §5.4) | It fits. Voxels make one-piece-per-stone construction natural: each stone can be a separate generated SDF instance with its own seed-derived tint. Variation must be structured (per stone, per course, per wall), not per-voxel noise alone: Opara's point that pure noise reads as boring. |
| Plaster damage driven by signed distance to windows; edge damage on tiles; random stair bricks (§6, [C-3P]/[C]) | `weathering { moss, dirt, edge_wear, … }` in the material record; `vx-voxel` mask and distance builders | It fits. Distance-to-feature fields (windows, edges, ground contact) can drive wear and moss procedurally, including on **fresh fracture surfaces**, so that destruction yields weathered, cozy-looking ruins rather than raw breaks. No Tiny Glade source describes destruction, so this extension is ours [I]. |
| Distant bricks rendered as an SDF to stop "brickitis" (bricks popping through plaster at a distance) (§6, [C]) | ADR 0005 §4 LOD rule: a parent is occupied if ≥ 2 of 8 children are; parent material = majority | **A concrete warning [I].** A one-voxel plaster skin over brick can flip to "brick" at LOD ≥ 1 under the majority rule: the same artifact class. Coarse LODs are render-only, so a surface-preferring material rule (the exposed material wins) is allowed without breaking mass conservation. Raise it as a B-test or ADR 0005 follow-up. |
| Parallax ray marching for cobblestone; "ray march all the things" (§6, [C]) | Trace-first rendering of real 2.5 cm geometry (D15) | It agrees with our philosophy. Near-field cobblestones are real voxels, so no parallax is needed. Their effort shows small-scale relief matters to this look. |
| Incremental recomputation "only when and where necessary"; lazy decorators; "as sleepy as possible"; CPU eco mode (§6, §11, [C]) | Dirty-brick lists, light-change regions, O(Δ) residency, work meters (ADR 0006, 0010, 0014 §2) | Already our model. It supports making procedural decoration (ivy, snow, wear) a metered job driven by dirty sets. |
| Deterministic variation instead of randomness ("every 2nd tree will be deterministically a naked one, no more randomness") (§7, [C]) | Determinism contract (ADR 0002); counter RNG | The same direction. Our variation is seed-derived and reproducible by rule. |
| Canopy see-through when trees block the view (§7, [C]) | Presentation-only camera fade in P4/P7 | It fits, provided it is never read by simulation (R1). |
| Chimney smoke, fireflies, ambient animals (§10, [C]) | P6 particles, presentation-only cosmetic simulation (ADR 0011 §3) | It fits as cosmetic, non-authoritative effects. |
| Hardware class: R9 270 / GTX 670 at 720p, RX 580 / GTX 1060 at 1080p, Steam Deck verified (§11, [C]) | LOW tier is Polaris / RX 580-class (ADR 0011 context) | It shows this aesthetic is reachable on our LOW tier's hardware class, but for a small diorama with a mesh renderer. Their world size and our billions of voxels are not comparable, so none of their numbers transfer as budgets. |
| Per-build automatic performance tracking; old-architecture regressions (pre-RTX indirect-count cliff) (§11, [C]) | vx-bench, ADR 0004 benchmark discipline, B-ISA gate on Polaris | The same discipline. Their lesson, that one GPU generation can hit a cliff other vendors do not, argues for keeping real-hardware B-tests on old architectures (M8). lavapipe cannot reveal this (AGENTS.md §3). |
| Ray-traced occlusion for ambience; rate-limiting dense sound events (40 ms) (§13, [C]) | vx-audio-prop occlusion; ensemble renderer for dense events (ADR 0016) | The propagation idea fits. Their sample-based synthesis does not (§16.2). |

### 16.2 Approaches that do not fit, and why

| Tiny Glade approach | Conflict | Consequence for us |
|---|---|---|
| Procedural generation of meshes **on the GPU in real time** (§6, [C]) | D1, D23 and ADR 0011 §3: the simulation is CPU-authoritative and GPU work never writes simulation state; ADR 0009 needs an integer, deterministic generator | Generation of collidable or destructible structure must run on the CPU through `EditOp`s. Only purely cosmetic decoration (grass, possibly ivy) could be GPU-generated, and then as a presentation-only layer that simulation never reads. |
| A rasterised mesh pipeline: deferred G-buffer, GPU-driven indirect draws, mesh LODs, an SDF far LOD for bricks (§6, §12, [C]) | D15 trace-first, with no near-field meshing (ADR 0008, 0011) | Take the look, not the pipeline. Their raster-specific techniques (vertex-attribute SDF to windows, parallax mapping, mesh LOD selection) map to voxel-native equivalents: distance fields, real voxel relief, clipmap LOD. |
| Authored textures (paths, wood, stone floors, BC7 assets) and glTF clutter with normal maps (§6, [C]) | G-G3: no required textures or UVs; procedural materials only | Reproduce the hand-painted feel procedurally: structured per-piece variation, edge wear, noise settings, palette tables. Developer-supplied meshes or textures could be an optional import path, but the default look cannot depend on them. Their own team found a texture-only wooden wall unconvincing and switched to individual planks, which favours our geometric approach [C §6]. |
| A dedicated grass and flower system "loosely inspired by 'Nanite Foliage'", with blades far thinner than 2.5 cm (§7, [C]) | G-G2 (voxel-native) vs a 2.5 cm voxel: one voxel is wider than a grass blade | **An open design question [I].** Voxel-only grass at 2.5 cm will look chunky and will not give the "fluffy" read. Options for the ADR: (a) a presentation-only sub-voxel vegetation layer seeded from surface voxels with the `foliage` flag, deterministic per seed, never read by simulation, rebuilt from dirty bricks; (b) accept voxel grass plus shading tricks. (a) changes what "100% voxel-native" means for vegetation and needs an explicit ADR ruling. |
| Water and ice rendering (reflections, refraction, per-theme look) (§8, [C]/[?]) | ADR 0013: no water render path until O12 is decided by B-MM-1 | Record Tiny Glade's water and ice style traits as quality targets for B-MM-1. Do not implement now. |
| "Magical" levitation for unsupported stairs; supports placed by rule; whether any load is actually simulated is [?] (§6) | Our structural integrity is physical (D27, D28); unsupported structures collapse | This is a design choice for the flagship demo, not a rendering one. The cozy look must also cover the destroyed state (rubble, fracture surfaces), which no Tiny Glade source describes. No source exists for that; it is ours to design. |
| Recorded real-world samples as the core of the audio, with playful substitute sources (§13, [C]) | AGENTS.md rule 9 and ADR 0016: physically based synthesis by default; samples optional, never required | Do not adopt as the default. Keep their principle: sound should convey the weight and texture of each material. That is an aim our modal synthesis shares. |
| TGSR 2.0's "tiiiiiiny neural network" in the upscaler (§5, [C]) | AGENTS.md §1: "no AI dependency at runtime for finished games" | **Flag for a lead ruling.** Whether a fixed, small learned filter inside an upscaler counts as an "AI dependency" is not defined. Until ruled, our TAAU stays hand-written and analytic. |
| Tilt-shift / miniature DoF as a strong default (§5, [C]/[OBS]) | Seamless open worlds (G-M1) explored with gameplay cameras; gameplay readability | Make DoF a camera **preset in style data**: a strong "diorama" preset for overview and photo cameras, mild or off for first-person and gameplay. ADR 0014 §8 does not list DoF at all, so the art-direction ADR must add a DoF post pass (presentation-only, in P7, after TAAU). |
| Separate GI proxy geometry in a BVH (§1, [C]) | VSRC traces the voxel world itself | Not needed. Our representation already plays that role (§16.1). |
| Small, fixed-size diorama world; full-resolution budgets for one glade (§11, [C]) | G-P3: billions of voxels, streaming open worlds | Their performance figures and object limits (2M bricks, 256k tiles, 131,072 walls) are irrelevant as budgets. Only the hardware class and the per-element approach transfer. |
| A Bevy ECS core (§12, [C]) | ADR 0003 / ADR 0018: own crates, typed entity tables, minimal dependencies | Not relevant to the look. Their success with a Rust-first custom renderer supports our language choice; nothing more. |

### 16.3 Implications to carry into the art-direction ADR ([I], recommendations, not decisions)

1. **Style is data, applied after a physically consistent HDR pipeline.**
   - Style covers: palette tables; per-material variation and wear parameters; a look LUT plus
     grade scalars after AgX; bloom strength; a DoF preset; a fog preset; theme and season presets.
   - Correctness tests (B-L-correctness, GX goldens against the path-traced reference) run *before*
     the style layers. Style must not mask correctness errors (AGENTS.md rule 3).
2. **Raise the priority of O7 smoothing (B-SMOOTH).** The "touchable", softly bevelled stone look
   depends on silhouettes and normals at the 1–2 voxel scale. Gradient-only normals on 2.5 cm voxels
   risk a stair-stepped look at exactly the scale where Tiny Glade's bevels live. B-SMOOTH should
   include a brick-wall and roof-tile scene.
3. **A LOD material rule for thin surface layers** (plaster over brick, snow over roof). This is a
   B-test or ADR 0005 follow-up, motivated by Tiny Glade's "brickitis".
4. **Add DoF to P7** (missing from ADR 0014 §8), with per-camera presets.
5. **Normalise emitter colours by luminous power** in the emission-authoring rules.
6. **Vegetation:** decide explicitly between voxel-only grass and a presentation-only sub-voxel
   vegetation layer (§16.2).
7. **Weathering on fracture surfaces** so the destroyed state keeps the cozy look (our addition;
   no Tiny Glade source describes destruction).
8. **Before any technique is named in the ADR, a human should watch the GPC talk** (`jusWW2pPnA0`)
   and confirm or correct the [L] items: the GI structure, the DoF method and the display transform.

## 17. Access log (for reproducibility)

**Fetched over HTTPS through the session proxy with curl:**

- Steam: `https://store.steampowered.com/events/ajaxgetpartnereventspageable/?appid=2198150&offset={0,100}&count=100&l=english`
  (116 posts) and the RSS feed `https://store.steampowered.com/feeds/news/app/2198150/`.
- 80.lv: 17 article URLs listed in §0.1 and inline.
- YouTube: search result pages only.

**Git (anonymous read through the proxy):**

- `git clone --depth 1 --filter=blob:none --sparse https://github.com/h3r2tic/kajiya` (docs only,
  HEAD `a4ffd3459653c3ffeca3b7db29de58dba3062eed`).
- `git clone --depth 1 --filter=blob:none --no-checkout https://github.com/h3r2tic/tony-mc-mapface`
  (README and shader, HEAD `0f249d366c9e960aa9828818786a6d5900fd85d9`).

**Refused by the proxy (HTTP 403 on CONNECT, or curl status 000):** twitter.com, bsky.app,
hardforum.com, media.contentapi.ea.com, advances.realtimerendering.com, lousodrome.net,
reducer.xgoose.org, news.ycombinator.com, graphicsprogrammingconference.nl, pouncelight.games.

**Other failures:**

- `www.youtube.com/watch` redirected to a `www.google.com/sorry` bot check, so the transcript was
  not available.
- The en.wikipedia.org API returned HTTP 429.
- The WebFetch tool could not resolve 80.lv; curl through the proxy worked.

**Downloaded raw material (untrusted, not executed):**

- `<scratch>/art/dl/steam_all.txt` (all Steam post bodies) and
  `<scratch>/art/dl/steam_clean.txt`;
- `<scratch>/art/dl/80lv/*.txt`;
- `<scratch>/art/kajiya/docs/gi-overview.md`;
- `<scratch>/art/tmm/README.md`.
