# World reference: Elden Ring's world, rendered in a Tiny Glade-style look

> **Committed research note (ADR 0023, A24; revision 2 file).** Statements below that this note or
> its siblings are not committed, or that ADR 0023 is pending, predate the commit of 2026-12-16. A
> path `<scratch>/...` names the study scratch folder, which is not kept.

- **Purpose.** Input for ADR 0023 (art direction and world reference). This is a research note. It
  makes no decisions and is not committed to the repository.
- **Date:** 2026-12-16. Repository HEAD read: `ffdd4b8` ("AGENTS.md: restore Elden Ring as the world
  reference (castles, landscapes); Tiny Glade-style look").
- **Instructions this note follows** (AGENTS.md §1, "Art direction and world"; owner, 2026-12-16):
  1. The owner first said "Drop Elden Ring; Tiny Glade-style is the only art direction; keep the
     lighting tech requirements".
  2. The owner then reversed it the same day: "Actually, I take it back. We still want Elden Ring
     reference as the world. With castles and amazing landscapes".
  3. Result:
     - **Look** = Tiny Glade-style: a cozy, hand-crafted miniature-diorama look.
     - **World** = Elden Ring as the reference: a vast open world with castles and amazing
       landscapes.
     - **Lighting and atmosphere technology** is unchanged throughout.
  4. Clarification: "miniature-diorama look - but I should still be able to walk through it and
     explore the city in 3rd person". The diorama is a look, not a scale.
- **Originality.** Principles only, from both references. No copied locations, landmarks,
  characters, assets, UI or visual identity. No screenshots in the repository.

## Evidence legend

| Tag | Meaning |
|---|---|
| [SRC] | I read the source. The quote is verbatim and the URL is given. |
| [SRC→] | A sentence in a source I read (Wikipedia) that cites an underlying source I could not read because the proxy refused the host. Both URLs are given. |
| [REPO] | A document in this repository, with path and section. |
| [M-04] | An observation report 04 itself tags [M] (recalled, unverified). |
| [TITLE] | Only the metadata of a video (title, channel, URL). The video itself was not watched. |
| [OBS] | My own observation of the Tiny Glade store screenshots already downloaded (scratch only). |
| [INF] | Inference or recommendation. Not a fact about either game. |
| [DERIVED] | Arithmetic from tagged inputs, shown inline. |
| [ASSUMPTION] | An input chosen for illustration, not taken from any source. |

**No number about Elden Ring itself appears in this note.** The sources I could reach give none for
map size, view distance, structure heights or rendering budgets, so these are **not measured / no
source**. Every number below describes our engine, real-world castles, or illustrative geometry, and
carries its tag.

---

## 0. Key findings

1. **What the reachable sources say about Elden Ring's world** (mostly Wikipedia's summary of
   interviews; the interview hosts were refused by the proxy):
   - an open world of open fields, conjoined large explorable structures ("legacy dungeons"), and
     small hidden dungeons, forts and ruins;
   - deliberately no large towns: settlements appear as ruins;
   - scale was a design goal in itself, credited with creating diversity;
   - verticality through the mount's double jump and cliff springs;
   - European architecture used for environmental storytelling.
2. **Our own report 04 already decomposed the look into technology.** Requirement L7 and the §3.8
   table cover aerial perspective, valley fog layers, god rays, low sun, sky fill, emissive accents,
   wet stone, dramatic skies and grading. It warns (§8 item 5) that the Elden Ring look "is mostly
   art direction", and that per-biome atmosphere, fog and grading parameters are authored *data*
   that need human review passes.
3. **Grandeur and coziness can be combined, and established aesthetics explain how.**
   - Burke's *sublime* rests on vastness. His *beautiful* rests on smallness and smoothness.
   - The *picturesque* (roughness, irregularity, ruins) sits between the two.
   - Appleton's prospect–refuge theory says people seek both a view (prospect) and shelter
     (refuge).
   - Recommendation [INF]: cozy at the hand scale and grand at the landscape scale; pair every
     prospect with a refuge.
4. **The two references use opposite depth cues** [SRC + INF]:
   - Aerial perspective (contrast loss, shift to sky colour) tells the eye "big and far".
   - Shallow depth of field ("miniature faking") tells the eye "small".
   - So tilt-shift DoF belongs only to overhead and builder views. Eye level and vistas use deep
     focus and strong aerial perspective. This matches the owner's clarification.
5. **Far LOD for vistas is cheap in streaming, costs moderate memory, and is unmeasured in ray
   cost** [DERIVED from REPO]:
   - Clipmap rings beyond 01's 2.2 km design reach add constant columns per ring.
   - Levels beyond 2.2 km bring in only 1/128 (LOW), 1/64 (MID) or 1/32 (HIGH) of streaming
     intake.
   - Two more rings (to ≈ 8.7 km) add ≈ 60 / 244 / 974 MB under 01's annular convention, or
     ≈ 81 / 326 / 1,302 MB under 05's full-window convention.
   - Against the world-geometry pools, MID is tight, and HIGH goes over with 05's base.
   - No workload exercises a multi-km vista. The largest is W-TG-L at 409.6 m.
6. **Castles become landmarks only up to a few kilometres** [DERIVED, ASSUMPTION 40 m keep]:
   - about 19 px tall at 2 km on MID;
   - about 7.5 px at 5 km;
   - about 3.7 px at 10 km.
   - Beyond that, landforms and sky carry the vista. Castles should be sited on prominences against
     the sky, as real hill and spur castles are.
7. **Conflicts with ACCEPTANCE and ADRs to resolve:**
   - G-G1's wording;
   - no vista workload;
   - low-sun cost at golden hour (4.8× in a city at 3° [MEAS c-gpu E2]) with kilometre-long
     shadows;
   - GX-9 at risk if a mount is added;
   - castle-scale structures against the 96 m simulation window, the 450-body cap and 03's building
     fixture;
   - lakes in vistas blocked on O12 (no water rendering before ADR 0013's decision);
   - DoF absent from ADR 0014 §8 and from report 04.

---

## 1. Elden Ring's world design as a reference

### 1.1 Access: what could and could not be read

- **Read:**
  - Wikipedia articles (`en.wikipedia.org`, wikitext via `action=raw`, 2026-12-16): *Elden Ring*,
    *Elden Ring Shadow of the Erdtree*, *Hidetaka Miyazaki*, *Torrent (Elden Ring)*, *Shadow of the
    Colossus*;
  - background articles: *The Image of the City*, *Wayfinding*, *Aerial perspective*, *Miniature
    faking*, *Golden hour (photography)*, *Picturesque*, *A Philosophical Enquiry into … the Sublime
    and Beautiful*, *Jay Appleton*, *Repoussoir*, *Hill castle*, *Spur castle*, *Concentric
    castle*, *Sleeping Beauty Castle*;
  - our repository docs.
  - SHA-256 prefixes of the fetched wikitext are in §5.
- **Refused by the proxy** (CONNECT 403). These hosts hold most of the primary interviews Wikipedia
  cites: www.pcgamer.com, www.siliconera.com, www.gamesradar.com, www.ign.com,
  blog.playstation.com, news.xbox.com, www.theguardian.com, www.newyorker.com,
  www.gamedeveloper.com, www.gdcvault.com, web.archive.org, www.eurogamer.net,
  www.rockpapershotgun.com, www.polygon.com, www.gamespot.com, www.famitsu.com, en.bandainamcoent.eu,
  www.bandainamcoent.com, www.fromsoftware.jp, www.eldenring.jp, www.edge-online.com,
  www.videogameschronicle.com, www.vg247.com, www.thegamer.com, www.gameinformer.com,
  www.digitalfoundry.net.
- **dl.acm.org** returned HTTP 403 from the site itself, not from the proxy.
- **YouTube.** Search result pages loaded, so titles, channels and description snippets are
  available. Every watch page redirected to a bot check (`www.google.com/sorry`), which I did not
  work around. No transcript or video content was read. §1.5 lists relevant videos for a human to
  watch.
- **Steam store page for Elden Ring** (app 1245620) redirects to an age check. I did not bypass it,
  so the publisher's store description was not read.
- **80.lv** search is rendered client-side, so no Elden Ring article was found there.
- **arXiv** had one Elden Ring paper (Smith Nicholls and Cook, "The Dark Souls of Archaeology:
  Recording Elden Ring", arXiv:2204.10949). It is about player-left messages, not world design, and
  is not used.
- **Consequence.** The facts below are the developers' statements as summarised by Wikipedia.
  Report 04 already found that "FromSoftware publishes no rendering talks" [REPO 04 §3.8]. Visual
  claims beyond that are 04's recalled observations [M-04]. They should be confirmed by a human
  viewing pass: the owner's own play, or the official Gameplay Preview video in §1.5.

### 1.2 What the sources say (facts)

**Open-world structure**

- "The game is set in an open world; players can freely explore the Lands Between and its six main
  areas, which include Limgrave—an area of grassy plains and ancient ruins—and Caelid, a wasteland
  home to undead monsters." [SRC] https://en.wikipedia.org/wiki/Elden_Ring (Gameplay).
- "Aside from the main areas, Elden Ring has hidden dungeons, including catacombs, tunnels, and caves
  where players can fight bosses and gather helpful items." [SRC] same article.
- Demigods "rule each main area and serve as the game's main bosses" [SRC] same article. [INF] Each
  region therefore has a culminating seat of power, which in practice is a castle-scale structure.
- "The Land of Shadow is structured as an interconnected world with open fields, legacy dungeons,
  smaller caves, forts, ruins, and optional boss encounters." [SRC→]
  https://en.wikipedia.org/wiki/Elden_Ring_Shadow_of_the_Erdtree, citing
  https://www.theverge.com/24180536/shadow-of-the-erdtree-review-elden-ring-dlc (not read).
- Torrent is "the main mode of transportation, though players may use fast travel outside combat"
  [SRC] https://en.wikipedia.org/wiki/Elden_Ring.

**Design intent (developer statements, via Wikipedia)**

- "Miyazaki hoped the grander scale would add freedom and depth to exploration." [SRC→]
  https://en.wikipedia.org/wiki/Elden_Ring (Development).
- "The design team of Elden Ring concentrated on environmental scale, role-playing, and storytelling
  as the main elements." [SRC→] same.
- "FromSoftware chose not to populate the open world with large towns. Miyazaki said that the team
  instead concentrated on the types of environments it was most experienced in creating,
  representing former settlements as ruined, dungeon-like locations." [SRC→] same, citing
  https://www.pcgamer.com/elden-rings-open-world-will-not-have-towns-will-be-traversable-on-horseback/
  (refused).
- "Developers credited the scale with responsibility for creating a sense of diversity … Increasing
  the game's scale required the creation of several explorable structures, which the team conjoined
  in the open world." [SRC→] same, citing
  https://www.siliconera.com/elden-ring-rpg-elements-scale-lore-creation-fromsoftware-interview/
  (refused).
- Named influences: "Shadow of the Colossus, The Elder Scrolls, The Witcher 3, and The Legend of
  Zelda: Breath of the Wild" [SRC→] same, citing GamesRadar and IGN interviews (refused).
- "Miyazaki is also inspired by architecture, especially of European origin, and often uses it in
  his games as a way of environmental storytelling." [SRC→]
  https://en.wikipedia.org/wiki/Hidetaka_Miyazaki, citing *Dark Souls Design Works* and a Wired UK
  interview (not read).
- On the expansion, Miyazaki "compared its world size to Limgrave … while saying that the expansion
  was denser in content than that comparison suggested" [SRC]
  https://en.wikipedia.org/wiki/Elden_Ring_Shadow_of_the_Erdtree. No figures are given.

**Verticality and traversal**

- Torrent "has the ability to double-jump, stand on narrow ledges, and scale tall cliffs through the
  use of magical 'spiritsprings' scattered throughout the game world" [SRC]
  https://en.wikipedia.org/wiki/Torrent_(Elden_Ring).
- Polygon's Nicole Clark called the double jump "the real secret sauce of exploration" [SRC→] same
  article, citing https://www.polygon.com/22957071/elden-ring-torrent-ultimate-horse-companion
  (refused).
- Kotaku noted that the expansion's "map could be difficult to read because of the vertical
  structure of the new region" [SRC→]
  https://en.wikipedia.org/wiki/Elden_Ring_Shadow_of_the_Erdtree, citing
  https://kotaku.com/elden-ring-shadow-of-the-erdtree-dlc-expansion-review-1851545505 (not read).

**Reception of the environments**

- "The environments were also praised for their artistic designs; reviewers positively rated their
  execution in an open setting and appreciated the designs of linear dungeons." [SRC]
  https://en.wikipedia.org/wiki/Elden_Ring (Reception).
- "Mitchell Saltzman of IGN lauded Elden Ring for rewarding exploration in every part of the map."
  [SRC] same.

**Lineage: Shadow of the Colossus** (a named influence)

- The setting is "a vast and unpopulated peninsula … which includes diverse geographical features,
  such as lakes, plateaus, canyons, caves, and deserts in addition to human-made structures" [SRC]
  https://en.wikipedia.org/wiki/Shadow_of_the_Colossus.
- Its director "wanted the game's presentation to be outstanding and to exhibit 'the density of a
  painting'", and "visited geographical landmarks of the Southwestern United States such as the
  Grand Canyon and Death Valley" [SRC→] same, citing a 1UP preview (not read).
- [INF] Landscape-first design drawn from real geology is the tradition Elden Ring names. Taking our
  own references from real landforms is consistent with it, and keeps us original.

**Rendering technology**

- Ray tracing came in patch 1.09, for **shadows and ambient occlusion only** [REPO 04 ref. 33, tag
  S].
- Report 04's reading: "Most of its look is art direction over largely baked lighting. We must get
  there dynamically." [REPO 04 §3.8]

### 1.3 What our report 04 already concluded

- **Requirement L7** [REPO 04 §2]: "Elden-Ring-class atmosphere: aerial perspective, layered fog,
  god rays, dramatic sky and clouds, rim/back light, emissive accents with bloom, wet surfaces,
  strong grading (§3.8)."
- **§3.8 "'Elden Ring atmosphere', decomposed"** [REPO 04 §3.8; observations tagged M].

  | Feature (04's wording) | What produces it in our design (04) |
  |---|---|
  | aerial perspective: "distant castles and the Erdtree as layered silhouettes with blue-gold haze" | Hillaire aerial-perspective froxels plus per-biome Mie and ozone overrides |
  | ground and valley fog layers (lake mist, coloured fog) | height-fog layers in froxels, noise-modulated, per-biome colour |
  | god rays through trees and ruins | froxel in-scattering shadowed by the sun depth map |
  | low-sun golden hour, long soft shadows | traced sun shadows with angular-radius jitter; time of day |
  | strong sky fill and bounce in open fields | VSRC sky-visibility L1 × sky SH; bounce term |
  | rim and back light; glints | GGX, Fresnel, sky and sun specular |
  | emissive accents with wide bloom | emissive voxels → emitter bricks → ReSTIR or clustered lights + VSRC + bloom |
  | dark interiors with torch pools | leak-free VSRC, local lights, slow dark adaptation |
  | rain and wet stone, puddle reflections | wetness plane, rain map, glossy rays |
  | dramatic dynamic skies and storms | raymarched clouds from the weather map, lightning |
  | strong filmic grade (desaturated, warm highlights, cool shadows) | AgX + parametric grade (lift/gamma/gain, split toning) |
  | embers, ash, motes | particles lit by air probes + bloom |

- **The art-direction item.** The task brief points to a "§5 item on art direction". Report 04's §5
  holds the novel ideas N1–N10, and none of them is about art direction. The art-direction item is
  **§8 risk 5**:

  > "The Elden-Ring look is mostly art direction. A physically based atmosphere can look 'too
  > clean'. Per-biome atmosphere and fog overrides and grading parameters are authored *data*,
  > which is allowed: they are not textures. Whether agents can tune them without a human eye is
  > open, so plan human review passes, as for audio."

  Two related items:
  - N6 (fracture freshness) and N5 (popcount weathering) are the §5 ideas closest to look and
    material; they make destruction "legible" and the world "persistent and evolving".
  - The GPU critique adds: "Golden hour and low sun are central to the 'Elden-Ring-class' look" and
    measured their cost [REPO critiques/gpu-performance.md M2].
- **What carries over [INF].**
  - The technology list in L7 and §3.8 stays valid: the owner kept the lighting and atmosphere
    technology unchanged.
  - What changes is the *target values*: the grade, the palette, how hard the light is, and how
    menacing the mood is. These are exactly the "authored data" of 04 §8.5. They are now tuned
    toward the cozy look instead of Elden Ring's "strong filmic grade".

### 1.4 Transferable principles, by topic

Each principle is [INF], drawn from the facts above and from general theory that has a source.

**(a) Open-world structure.**
- Three layers, seamlessly connected:
  1. open terrain;
  2. a few large, conjoined, explorable structures per region, castles first;
  3. many small sites: forts, ruins, caves, catacombs.
- Each region has a distinct identity (grassy plains with ruins vs wasteland [SRC]) and a culminating
  structure.
- Our world plan already carries the right data: "`WorldPlan` is the small global layout: roads,
  sites, rivers, biome balance" [REPO 05 §6.2].
- **Divergence.** Elden Ring has *no towns* by design [SRC→]. Our owner wants a city to explore in
  third person (AGENTS.md §1), and Tiny Glade's charm includes "a world that feels alive. Ivy
  envelops your buildings, sheep waddle through your paths, and fireflies light up the night" [SRC]
  https://store.steampowered.com/app/2198150/Tiny_Glade/. We keep Elden Ring's world *structure and
  scale*, not its emptiness or menace.

**(b) Landmarks and sightlines.**
- Lynch's five elements of a city's mental image are "Paths, Edges, Districts, Nodes, and
  Landmarks" [SRC] https://en.wikipedia.org/wiki/The_Image_of_the_City.
- His landmarks are "Points of reference person cannot enter into", where "At least one aspect of
  them is unique or memorable", and "Mobile Points (such as the sun) can be used as well" [SRC]
  same.
- Lynch defined way-finding as "a consistent use and organization of definite sensory cues from the
  external environment"; Siegel and White split spatial knowledge into "landmark knowledge …, route
  knowledge … and survey knowledge" [SRC] https://en.wikipedia.org/wiki/Wayfinding.
- [INF] Elden Ring's castles work at two scales: from far away a castle is a *landmark*; up close it
  is a *district* with its own paths and nodes. 04 recalls "distant castles … as layered
  silhouettes" [M-04].
- Rules [INF]:
  - site castles where they silhouette against the sky from the main paths;
  - keep the sun direction consistent per time of day, since the sun is a mobile landmark;
  - make each region's landmark unique in shape, not only in colour;
  - use rivers, cliffs and walls as *edges*, and bridges, gates and squares as *nodes*.

**(c) Castles and large "legacy" structures.**
- Facts: conjoined explorable structures were how the game reached its scale [SRC→]; the architecture
  is European-inspired and used for environmental storytelling [SRC→].
- Real castle typology is history, not anyone's asset. It gives an original, generative vocabulary
  [SRC]:
  - A hill castle "is a castle built on a natural feature that stands above the surrounding
    terrain", subdivided into hilltop, ridge, hillside and spur castles; hill castles "often have
    good views" (https://en.wikipedia.org/wiki/Hill_castle).
  - A spur castle is "protected on three sides by steep hillsides"; "A classic feature is the neck
    ditch, cutting off the spur from the rest of the hill"; long spur castles may be "subdivided into
    a lower ward and a more strongly defended upper ward"
    (https://en.wikipedia.org/wiki/Spur_castle).
  - A concentric castle has "two or more concentric curtain walls, such that the outer wall is lower
    than the inner"; its layout is square "where the terrain permitted, or an irregular polygon …
    where curtain walls of a spur castle followed the contours of a hill"; gates are "strengthened
    using a bent entrance or flanking towers" (https://en.wikipedia.org/wiki/Concentric_castle).
  - Forced perspective for grandeur: Disneyland's castle "was designed … to appear taller through
    the forced perspective technique; design elements are larger at the foundation and smaller at
    the turrets" [SRC] https://en.wikipedia.org/wiki/Sleeping_Beauty_Castle.
  - [INF] Forced perspective is optional only, because it breaks when the player climbs the tower.
- Principle [INF]:
  - Topography decides the castle: castle form follows the terrain it sits on.
  - Each castle is a multi-level walkable composition: an approach (causeway, bridge, switchback),
    a gate (bent entrance), wards, wall walks, towers, a keep, and views back over the land.

**(d) Landscape scale and variety.**
- Facts: plains with ancient ruins vs wasteland [SRC]; Shadow of the Colossus's "lakes, plateaus,
  canyons, caves, and deserts" [SRC]; "density of a painting" [SRC→].
- Principle [INF]:
  - a landform vocabulary of plains, plateaus and mesas, escarpments and cliffs, gorges and valleys,
    lakes, rivers and falls, coasts, mountains and ruins;
  - strong contrast between neighbouring regions;
  - ruins treated as part of the landscape, not only as buildings.

**(e) Verticality.**
- Facts: double jump, cliffs and springs as exploration tools [SRC]; vertical layering made one
  region's map hard to read [SRC→].
- Principle [INF]: vertical routes are rewards. Keep vertical layers legible: sightlines between
  levels, paths visible from above, landmarks visible from below.

**(f) Vistas and skies.**
- Golden hour: "daylight is redder and softer than when the sun is higher"; "Because the contrast is
  less during the golden hour, shadows are less dark"; "the sun's low angle … produces longer
  shadows" [SRC] https://en.wikipedia.org/wiki/Golden_hour_(photography).
- [INF] Golden hour is where the two references meet: soft, warm and low-contrast (a "cozy"
  candidate; AD-8 judges), with raking light and long shadows that model terrain relief (grand). 04
  lists "low-sun golden hour, long soft shadows" and "dramatic dynamic skies and storms" [M-04].

**(g) How distance, fog and light shape the landscape.**
- Aerial perspective: "As the distance between an object and a viewer increases, the contrast between
  the object and its background decreases … The colours of the object also become less saturated
  and shift toward the background colour, which is usually bluish, but may be some other colour
  under certain conditions (for instance, reddish around sunrise or sunset)" [SRC]
  https://en.wikipedia.org/wiki/Aerial_perspective.
- The same article: "Aerial perspective reduces the contrast of all spatial frequencies", unlike blur
  [SRC].
- Painters' practice: distant objects "paler, less detailed, and usually bluer" [SRC] same.
- 04's layered silhouettes and valley fog layers [M-04] are this effect, staged.
- [INF] Distance is shown by *layers*: ridge behind ridge, each a step lighter and closer to the sky
  colour. Fog sits in valleys (height layers), so ridgelines and castles rise out of it.

### 1.5 Videos found but not watched (for a human reviewer) [TITLE]

| Video | Channel | URL |
|---|---|---|
| ELDEN RING - Gameplay Preview (official, 20:56) | BANDAI NAMCO Europe | https://www.youtube.com/watch?v=JldMvQMO_5U |
| The World Design of Elden Ring (19:50) | Game Maker's Toolkit | https://www.youtube.com/watch?v=LvnlvB9n6ic |
| Analysis: Elden Ring and Open World Design (42:13) | Mild Conviction | https://www.youtube.com/watch?v=mhhMotaLMX4 |
| Architects React to Elden Ring Architecture | Gamology | https://www.youtube.com/watch?v=WVdVHk4WtS0 |
| Elden Ring Has No Quest Markers. Here's How It Guides You | Quest Log Dev | https://www.youtube.com/watch?v=xhXUcXiTCW4 |
| How Big is the Architecture in Elden Ring? (Real World Comparisons) | Addypalooza | https://www.youtube.com/watch?v=leQArPFGBtg |

- These are listed so a human can confirm or correct §1.4.
- The Addypalooza videos measure sizes. Their numbers would be third-party measurements, and none
  are quoted here.

---

## 2. Combining the two references

### 2.1 The frame: sublime, beautiful, picturesque; prospect and refuge

- **Burke (1757).** The beautiful's "material cause concerns aspects of certain objects such as
  smallness, smoothness, delicacy". The sublime's material cause is "vastness, infinity,
  magnificence" [SRC]
  https://en.wikipedia.org/wiki/A_Philosophical_Enquiry_into_the_Origin_of_Our_Ideas_of_the_Sublime_and_Beautiful.
- **The picturesque "arose as a mediator between these opposed ideals"** [SRC]
  https://en.wikipedia.org/wiki/Picturesque.
  - Hussey: "While the outstanding qualities of the sublime were vastness and obscurity, and those
    of the beautiful smoothness and gentleness", the picturesque had "roughness and sudden variation
    joined to irregularity of form, colour, lighting".
  - "The irregular, anti-classical ruins became sought-after sights" [SRC] same.
- **Appleton (1975), prospect–refuge.** Taste reflects two desires, "opportunity (prospect) and
  safety (refuge)" [SRC] https://en.wikipedia.org/wiki/Jay_Appleton.
- **Repoussoir.** An object in the foreground "that directs the viewer's eye into the composition by
  bracketing (framing) the edge and creating a greater sense of depth", typical of Dutch landscape
  painting [SRC] https://en.wikipedia.org/wiki/Repoussoir.

**Reading [INF]:**
- The Tiny Glade-style look is the *beautiful* at the hand scale: small, smooth, rounded, soft.
- The Elden Ring world reference is the *sublime* at the landscape scale: vast, with distance made
  obscure by atmosphere.
- Hand-built masonry, ruins wrapped in ivy, and irregular stones are the *picturesque* that joins
  them.
- Prospect–refuge gives the compositional rule: every grand view is paired with a nearby warm
  shelter, and every cozy place has a window onto the grand view.

### 2.2 Scale bands: which reference governs where [INF]

| Scale band | Examples | Governed by | Notes |
|---|---|---|---|
| Hand, 0.02–1 m | stones, tiles, planks, steps, lanterns, flowers | **Look** | Rounded, chunky, countable pieces; soft bevels; warm palette. The sibling visual analysis estimates Tiny Glade's pieces at about 1.5–2× real size (`art/visual-analysis.md` §7 item 9, [INF] there). |
| Body, 1–5 m | doors, stairs, street widths, market stalls | **Human scale** (owner) | Doors, paths and streets sized for the character (AGENTS.md §1). The world is not miniature. |
| Building, 5–50 m | houses, towers, gates, bridges | Look + world | Cozy forms in a grand arrangement. Order at the building scale, imperfection at the element scale. |
| Castle and district, 50–500 m | castles, walled towns, ruins fields | **World** | Typology from real castles (§1.4 c); multi-level, walkable; landmark silhouettes. |
| Landscape, 0.5–20+ km | cliffs, valleys, plateaus, lakes, mountain walls, sky | **World** | Aerial-perspective layers, valley fog, dramatic skies. The look still applies through palette, soft light and cloud shape. |

### 2.3 Regional moods and times of day (data presets) [INF]

Each region is a data preset. It sets:
- atmosphere (Rayleigh and Mie scale, ozone, ground albedo);
- height-fog layers;
- cloud type and coverage;
- palette tables for the material records;
- vegetation density;
- grade (LUT plus brightness, contrast, saturation);
- time-of-day keyframes.

The material record already has `albedo_srgb`, `albedo_var` and `weathering { moss, dirt, edge_wear, … }`
[REPO ARCHITECTURE §5.4]. `SetConfig { path, value }` already provides data hot reload [REPO
ARCHITECTURE §6.5]. The regions below are generic and original. They are not derived from any Elden
Ring area.

| Region preset | Grand element | Cozy element | Default light | Weather and fog |
|---|---|---|---|---|
| Meadow lowlands and lake villages | wide sky; distant mountain wall in aerial-perspective layers | hedgerows, cottages, warm windows | morning, golden hour | fair cumulus, showers; dawn lake mist |
| Cliff coast and sea castles | sheer cliffs, surf, castle on a headland | harbour lanterns, sheltered coves | late afternoon | sea haze, storm fronts with spray |
| River gorge and bridge towns | gorge walls, waterfalls, multi-arch bridges | stacked houses, balconies with flowers | mid-morning shafts of light | gorge mist (height fog), drizzle |
| High plateau and ridge castles | long vistas, kilometre-long low-sun shadows | courtyards and gardens inside the walls | golden hour | clear and dry; scattered cumulus shadows |
| Forested hills and overgrown ruins | old ruin fields, tall canopy | ivy, moss, flowers in broken walls (picturesque) | soft overcast; god rays | ground mist; light rain |
| Snow mountains | peaks and glaciers above the valleys | warm interiors; colour against snow | blue hour with warm windows | snowfall; valley inversion fog |
| Autumn farmland valley | terraced valley sides | orchards, mills, smoke from chimneys | golden hour | morning fog pooling in the valley |
| The city (third-person exploration) | city walls and a castle above the roofs | streets at human scale, squares, lantern-lit night | all times; night = blue wash with warm windows | light fog in lanes; rain on cobbles |

**Time of day.**
- Keyframes per region: dawn, morning, noon, golden hour, blue hour, night.
- Noon is the least flattering for both references: strongest contrast, shortest shadows (golden hour
  article [SRC]).
- Region defaults should favour the low-sun keyframes, which are also the costly ones (§3.5).

**Cozy tonal envelope across all moods.**
- Even storms and night stay within these limits (the sibling's measurements on Tiny Glade store
  screenshots, `art/visual-analysis.md` §2.5, §3):
  - no clipped whites (p99 luma ≤ 232 in the shots measured);
  - day blacks lifted (p1 ≥ 26);
  - low median chroma (OKLCh 0.02–0.05 in daylight);
  - lit areas warmer than shade.
- Elden Ring's "strong filmic grade" [M-04] is replaced by mood washes within this envelope.
- These are relative checks for style regression tests, not pixel targets.

### 2.4 How grandeur and coziness coexist: rules [INF]

1. **Pair prospects with refuges** (Appleton). Every vista point (wall walk, cliff path, tower top)
   has a refuge nearby: a lit doorway, an alcove, a tree, a bench under eaves. Every cozy square has
   a window, gate or gap framing a distant landmark.
2. **Frame the vista with cozy foreground** (repoussoir): archways, eaves, branches and gateposts.
3. **Grandeur comes from size contrast and atmosphere, not from harshness.** Use height differences,
   layered aerial perspective, valley fog and big skies. Avoid crushed shadows, saturated menace and
   jagged silhouettes.
4. **Keep pieces countable at every distance that matters.** Chunky, slightly oversized elements
   keep the "hand-built" read on a castle at 100–300 m. Beyond that, the silhouette and palette carry
   the identity (§3.1).
5. **Picturesque ruins as the bridge.** Ruins are irregular, overgrown and warm-lit: grand in age and
   scale, cozy in material and vegetation. Fracture freshness (04 N6) lets real destruction age into
   that state over time.
6. **Life without threat in the foreground, drama in the sky.** Weather, storms and sky provide the
   epic register. People, animals, smoke and lights provide habitation.
7. **Light as invitation at distance.** At dusk and night, warm windows and lanterns across a valley
   (emitter bricks, 04 N7, plus bloom) make the far landscape read as inhabited.
8. **Golden hour by default** for hero moments (§1.4 f).

### 2.5 What to keep and what to avoid

| | Keep | Avoid |
|---|---|---|
| **From Elden Ring (world)** | open fields plus conjoined explorable castles plus small hidden sites; seamless; regions with distinct identity; landmarks and sightlines; verticality as reward; cliffs, gorges, plateaus, lakes, ruins; aerial-perspective layering; dramatic dynamic skies and weather; scale as a source of variety | emptiness and no towns (we need a living city); menace, horror, gore, disease biomes as default moods; crushed-black interiors as the norm; hard desaturated grade; scale that dwarfs the player everywhere (streets stay human-scale); illegible vertical layering |
| **From Tiny Glade (look)** | soft, forgiving light; warm key and ambient fill; rounded chunky hand-made pieces; nature wrapping architecture; low chroma, creamy highlights; mood presets as data; procedural detail; gridless building | tilt-shift DoF at eye level or in vistas (it shrinks the world); the bounded "plot on a plinth" framing as the world's structure; its exact palette, UI, building kit and visual identity |

### 2.6 Camera views [INF, following the owner's clarification]

| View | DoF | Aerial perspective | Purpose |
|---|---|---|---|
| Builder (overhead, oblique) | tilt-shift allowed (focal band, blur above and below) | mild | the diorama cue; also hides far detail (sibling §8.3) |
| Third person, eye level (city) | none, or very mild with distance | normal | walkable world; the style must hold at eye level (smoothing on the critical path, see §3.3) |
| Vista (wall walks, cliffs, towers) | deep focus | strong, layered | grandeur |
| Free and photo camera | presets, user-tunable | presets | player choice |

**Why** [SRC]:
- In miniature faking, "the introduction of the blur cue appears to override this familiar
  information causing objects to appear miniature and toy-like", and "Many diorama effect
  photographs are taken from a high angle" (https://en.wikipedia.org/wiki/Miniature_faking).
- Aerial perspective is the opposite cue: it signals large distances.

### 2.7 Originality guardrail for both references

**What we take.** Only principles written in words (this note, the sibling notes, the ADR), checked
against sources.

**What we never take:**
- **Locations:** no Elden Ring region, map layout or route; no tracing of maps.
- **Landmarks:** no world-tree landmark in the manner of the Erdtree; no recreation of any specific
  Elden Ring castle, city, bridge or dungeon; no golden-haze-plus-giant-tree signature.
- **Characters, creatures, items, lore and names:** no Elden Ring or Tiny Glade proper nouns or
  lexicon in engine data, presets or player-facing text (for example "Tarnished", "grace", "runes",
  "demigod", "Erdtree").
- **Assets and UI:** none from either game. No reference screenshots or video frames in the
  repository (AGENTS.md §1).
- **Visual identity:** not Tiny Glade's exact palette, UI or building kit, and not Elden Ring's gold
  and grey grade. Our identity should come from what neither game has [INF]: a voxel-native,
  destructible, simulation-driven world where breaks stay visible and weather back (04 N6) and
  rubble persists.

**Generative base [INF].** Castle forms come from real-world typology (§1.4 c) and landforms from
real geology, generalised into rules. No specific real castle is replicated as a set piece by
default either.

**Review check (human) [INF].** For each region preset and castle generator release, the reviewer
asks: "Would a player who knows either game recognise a specific place, asset or screen?" If yes,
change it. An agent cannot judge this reliably; record it as a human review item, as with audio
listening passes.

---

## 3. Engine implications (all [INF] unless tagged otherwise)

### 3.1 View distance and far LOD for vistas (ADR 0007 rings)

**Facts [REPO]:**
- "ring k at voxel size 2.5·2ᵏ cm, toroidal addressing"; one `LodPolicy` for everyone (ADR 0007 §1).
- The hand-off convention is still open: 01/05's LOD0 hand-off is 17.2 / 34.4 / 68.8 m, 02's is
  7.8 / 23.4 / 31.2 m (ARCHITECTURE §5.2, §11 item 7).
- 01's design reach: "LOD k … is valid from 34·2^k m. Reaching 2.2 km takes 6–7 levels" (01 Q2).
  Per-ring cost, constant for every k, is 3π(r₀/s₀)² columns, 30 / 122 / 487 MB per ring at
  7 B/column; totals ≈ 235 MB / 820 MB / 2.8 GB (LOW / MID / HIGH) [EST r01 §4.6].
- 05's estimate for full clipmap windows to 2.2 km is ≈ 0.37 / 1.3 / 4.5 GB [EST r05 §1 item 9].
- World-geometry VRAM pools are 0.60 / 1.60 / 5.0 GB [ALLOC, ARCHITECTURE §8.3].

**Ring spans under 01's convention** [DERIVED; r₀ = 17 / 34 / 68 m; ring k spans
[r₀·2ᵏ, r₀·2ᵏ⁺¹]]. 2.2 km is reached by rings 0–6 (LOW), 0–5 (MID) and 0–4 (HIGH).

| Ring | Voxel | MID span | LOW span | HIGH span |
|---|---|---|---|---|
| 5 | 0.8 m | 1.09–2.18 km | 0.54–1.09 km | 2.18–4.35 km |
| 6 | 1.6 m | 2.18–4.35 km | 1.09–2.18 km | 4.35–8.70 km |
| 7 | 3.2 m | 4.35–8.70 km | 2.18–4.35 km | 8.70–17.4 km |
| 8 | 6.4 m | 8.70–17.4 km | 4.35–8.70 km | — |

**Extra memory beyond 2.2 km** [DERIVED from EST r01 §4.6 and r05 §4.6; terrain-like content,
7 B/column, no visibility culling]:

| | LOW | MID | HIGH |
|---|---|---|---|
| per ring, 01 annular, 3π(r₀/s₀)² × 7 B | 30 MB | 122 MB | 487 MB |
| per level, 05 full window, 4π(r₀/s₀)² × 7 B | 41 MB | 163 MB | 651 MB |
| +2 rings (to ≈ 8.7 km), 01 / 05 | +60 / +81 MB | +244 / +326 MB | +974 / +1,302 MB |
| total vs pool, 01 base | 0.30 of 0.60 GB | 1.06 of 1.60 GB | 3.8 of 5.0 GB |
| total vs pool, 05 base | 0.45 of 0.60 GB | 1.63 of 1.60 GB (**over**) | 5.8 of 5.0 GB (**over**) |

- These bounds assume whole rings resident. 01 notes that ray-driven residency "could cut them
  substantially" (B-RES).
- Mountainous and castle-heavy columns hold more surface voxels than terrain. That is unmeasured,
  since 01 Table B gives buildings and forest at about 1–1.3× terrain (05 §4.6).

**Streaming intake barely grows** [DERIVED from 05's I ≈ 8·r₀·v/s₀²; level k contributes ∝ 2⁻ᵏ].
Levels beyond 2.2 km contribute at most 2⁻⁷ = 1/128 (LOW), 1/64 (MID) or 1/32 (HIGH) of total
intake. Far vistas cost memory and ray steps, not bandwidth. Coarse levels are generated directly at
89,031–108,754 m²/s per core for LOD3, against 318–347 for LOD0 [MEAS r05, via ADR 0009].

**Landmark legibility** [DERIVED: on-screen height = H/(d·θ), 60° vertical FOV
[ASSUMPTION, the FOV used by 01/02/05]; θ = 1.604 / 1.069 / 0.802 mrad at 720p / 1080p / 1440p
internal]:

| Object | Distance | LOW px | MID px | HIGH px |
|---|---|---|---|---|
| keep 40 m tall [ASSUMPTION] | 1 km | 24.9 | 37.4 | 49.9 |
| | 2 km | 12.5 | 18.7 | 24.9 |
| | 5 km | 5.0 | 7.5 | 10.0 |
| | 10 km | 2.5 | 3.7 | 5.0 |
| ridge 300 m above the valley [ASSUMPTION] | 5 km | 37.4 | 56.1 | 74.8 |
| | 10 km | 18.7 | 28.1 | 37.4 |
| | 20 km | 9.4 | 14.0 | 18.7 |

**Conclusions [INF]:**
- Castles work as landmarks up to roughly 2–5 km. Beyond that, ridgelines, mountain walls and sky
  carry the vista.
- So castles should sit on prominences and silhouette against the sky. This is also why real hill
  castles "often have good views" [SRC].
- Night beacons (emissive windows and fires plus bloom) extend landmark legibility beyond a few
  pixels of geometry.

**Silhouette fidelity at distance [REPO + INF].**
- The LOD rule "Parent voxel occupied iff ≥ 2 of 8 children are" (ADR 0005 §4) keeps thin features
  but **fattens** them at each level. At 3.2 m voxels, a 2 m spire reads as at least 3.2 m wide.
- Mitigations already on the table: the optional coverage byte ("far-LOD shimmer with TAA", ADR 0005
  §5) and the B-FAR / B-RES FLIP sweeps (ADR 0007).
- Recommendation: add a castle-silhouette-at-2–8 km case to B-RES and B-FAR rather than a
  landmark-specific rule, keeping one LOD rule.

**Beyond the rings [INF].**
- Default: more clipmap rings. This is voxel-native (G-G2) and cheap in intake (above).
- 04 already has a far term for lighting: "Far terrain (beyond the traced range) uses a
  sky-visibility estimate from the rain/height map" (04 §6.4).
- A non-voxel horizon impostor would conflict with G-G2 and with fully dynamic edits and time of
  day. Not recommended unless B1 forces it.

**Gap.**
- PF-11's primary-trace gate includes "W-TG-L horizon views", but W-TG-L is 409.6 m across
  (ACCEPTANCE §2).
- No workload exercises 2–10 km vistas. Primary-ray steps through 3–5 extra coarse rings are
  unmeasured.
- Proposal: a W-VISTA workload with a castle on a spur and 5–10 km of mountains, timed by B1 on real
  GPUs (M8). Its ray counts are recorded here, but timings measured here are invalid (AGENTS.md §3).

### 3.2 Terrain generation for dramatic landscapes (vx-gen, ADR 0009)

**Facts [REPO]:**
- The generator is "a pure function of (seed, gen_hash, world plan, key); counter-based hashing; the
  gather pattern for cross-chunk features; i64 lattice indices".
- Occupancy and material decisions are integer-only.
- Coarse levels are generated directly.
- Generation runs below tick priority; when it falls behind, render quality drops (ADR 0009 §2).
- Only terrain has been measured: "real content costs more per m² by an unknown factor" (ADR 0009
  Context).
- The B-STR-2 content mix is "50% terrain, 30% forest, 15% built-up, 5% ruins, with 2× vertical
  content" (ADR 0009 §1).

**Implications [INF]:**
1. **Macro landforms live in the `WorldPlan`, computed once per seed:**
   - ridges, valleys, plateaus, lake basins, river network and coastline;
   - sites: castles, towns and ruins, each with a typology and footprint;
   - roads and bridges.
   Non-local processes such as erosion, river carving and lake filling run once on a coarse grid,
   deterministically under ADR 0002's rules. Chunks only sample the result.
2. **3D density, not a heightfield, at the chunk level.** Overhangs, arches, sea stacks, gorges with
   undercut walls and caves need 3D occupancy. A heightfield is enough for macro shape only.
3. **Sites shape terrain.** A spur castle needs a spur and a neck ditch; a town needs terraces; a
   bridge needs abutments. The terrain program must read the site list from the plan, through the
   gather pattern across chunk borders.
4. **Every landform and site must be evaluable directly at coarse LOD k.** Distant mountains and
   castles must not require LOD0 generation. Coarse and fine results must agree at ring transitions
   within the dithered bands (ADR 0007 §1). This needs a seam test like 05's chunk-seam test.
5. **Cost risk grows.** Cliffs and castles are vertical content, which is the expensive kind. The
   B-STR-2 mix may understate a castle-and-cliff world. Proposal: either confirm that the
   pre-registered mix stays the decision input, or add a "castle-landscape" variant as an extra data
   point. Changing a pre-registered rule needs an ADR (AGENTS.md rule 5).
6. **PF-8 (no O(world) memory) constrains plan resolution** [DERIVED]:
   - A 64 km² plan at 8 m cells is 10⁶ cells, which is 4 MB at 4 B per cell. That is negligible
     against a GB-scale RSS.
   - The same plan at 1 m cells is 256 MB, which would break PF-8's ≤ 1.05 RSS ratio at LOW-scale
     RSS.
   - So the plan stays coarse, or is tiled and evaluated lazily.
7. **Lakes and rivers are central to "amazing landscapes"**, but "No water rendering until O12 is
   decided" (ARCHITECTURE §5.3; ADR 0013). Far lakes need at least a static surface representation
   in the far rings. This is a dependency to flag in ADR 0023.

### 3.3 Castles from the player's procedural building generator (ADR 0024, in preparation)

**Facts [REPO]:**
- Flagship: "Gridless, sketch-style building … (draw walls, paths and towers; the engine
  procedurally adds bricks, doors, roofs and supports; no failure states) … Everything built is
  fully destructible" (AGENTS.md §1).
- Persistence is seed plus journal (ADR 0017).

**Requirements this world reference adds to the generator [INF]:**
1. **One generator, two clients.** The world generator *authors sketches*: wall polylines, tower
   points, gate positions and paths, produced from typology rules (below). The same expansion turns
   those sketches into masonry as it does for player strokes.
   - A player castle is (sketch commands in the journal) → generator.
   - A world castle is (site in `WorldPlan`) → sketch → generator.
   - Both replay identically.
2. **Pure, deterministic, integer occupancy.** The generator must run inside the chunk-local
   generator under ADR 0009 §2's integer rule, and per chunk key, with stable output across chunk
   borders.
3. **LOD-direct evaluation.** A castle 5 km away is produced at LOD 6–7 without LOD0 (§3.1). The
   coarse output must be consistent with the downsampled fine output.
4. **Typology rules from real castles** [SRC, §1.4 c]:
   - siting class (hilltop, ridge, hillside, spur, lowland), taken from the terrain;
   - spur: neck ditch, lower and upper wards;
   - concentric: outer wall lower than inner, square on flat ground or contour-following polygon on
     hills;
   - gates: bent entrance or flanking towers.
   - Elements: curtain walls with wall walks, towers, gatehouses, keeps, bridges and causeways.
5. **Human-scale constants as data:** door height, stair rise and run, street and wall-walk widths,
   sized for the character (AGENTS.md §1).
6. **Style parameters as data:** stone size and jitter, bevel radius, roof pitch, tile size, palette
   ids.
   - The sibling analysis rates 2–4 cm bevels as not representable by binary occupancy. Smoothing
     (O7, B-SMOOTH) is therefore on the critical path for the look (`art/visual-analysis.md` §8.1).
   - B-SMOOTH should include a castle wall and a roof (`art/techniques.md` §16.3).
7. **Ruins** come from the same generator with an age and damage parameter (missing courses, roof
   collapse, vegetation), decided deterministically from the seed. Running the destruction simulation
   at generation time costs unbounded CPU and is not recommended for the default.
8. **Generated castles must stand.**
   - Loading a castle must not trigger collapse. Either the generator emits structurally valid
     layouts, or a test runs the structural solver on generated castles (ADR 0012 L0/L1) and
     requires zero detachments.
   - Castles fused to bedrock need a clear anchor definition. Far edits scope "the connected
     structure, found by a BCG flood that treats non-resident chunks as 'generate first', never as
     anchored" (ADR 0010 §4).

**Destruction at castle scale [REPO + INF]:**
- The simulation window is a 96 m square, ±48 m around each focus point (ADR 0007 §4; ADR 0019 L5).
  A castle complex larger than that collapses partly through far-edit fixed-latency jobs, whose due
  tick k grows with the work estimate (ADR 0010 §4). Large collapses therefore arrive later.
- The default profile caps active bodies at 450 (ADR 0019 L5). Overload "raise[s] the
  fragment-size floor" first (PH-4). Castle collapses will produce chunkier rubble, which suits the
  look.
- The structural fixtures (DS4, PH-7) use 03's building (12.49 M voxels). No castle-scale fixture
  exists. Proposal: add one.

### 3.4 Streaming and memory

- **Far rings:** §3.1 (cheap intake, moderate memory, MID and HIGH pools tight or over on 05's base).
- **Traversal speed.**
  - Elden Ring's main transport is a fast mount [SRC]. Our flagship is on foot, plus builder, free
    and first-person cameras (AGENTS.md §1).
  - If a mount is added, riding at 20 m/s already uses 85–103% of LOW's new-tile cap [MEAS c-gpu
    E4]. GX-9 on LOW is "at risk" and not relaxed (ADR 0022 L37).
  - ST-1 requires zero missing coverage up to 40 m/s on every tier (ACCEPTANCE ST-1). A tier speed
    cap is excluded (ADR 0019 L8).
- **Fast travel** is part of the reference world's structure [SRC]. ST-3 targets ≤ 0.5 s to the
  first coarse frame and ≤ 1 s / ≤ 3 s to full LOD0, cached / uncached. A never-visited MID
  destination is estimated at ≈ 27–61 s on this VM [EST r05], "a stated risk, not met" (ADR 0009
  §2 item 6). Castle-heavy destinations make it worse (§3.2 item 5).
- **Generation budget.**
  - Measured terrain-only demand is 35–39 LOW core-ms per tick against an 8 core-ms target
    (ARCHITECTURE §8.2). O3 must close that gap before castles and cliffs add their unknown factor.
  - The pre-registered fallback is render-quality degradation (coarser LOD0 ring), never simulation
    correctness (ADR 0009 §2).
- **Disk.** World castles are regenerated from the seed, not stored. Only edits and player builds
  grow the journal (ADR 0017). This suits a world with many large castles.

### 3.5 Sky, clouds and atmosphere

1. **Aerial perspective is the main grandeur tool.**
   - Hillaire's LUT sky and aerial-perspective froxels (ADR 0014 §8; 04 §3.5), with per-region
     overrides as data (04 §8 item 5).
   - The depth range of the aerial-perspective and fog froxel volumes is not stated in the repo.
     Froxel grids have 64 / 96 / 128 depth slices (04 §4.4). Multi-km valley fog and inversion
     layers need an analytic height-fog term in the far composite beyond the froxel range [INF].
     Verify against Hillaire's reference code before ADR 0023 names a method.
2. **Clouds.**
   - The Nubis-style layer (ADR 0014 §8) can be given style parameters: billow roundness, edge
     softness, coverage, base height.
   - Tiny Glade's dusk shot shows large rounded cumulus with soft pink-lit edges, and distant hills
     taking the sky colour [OBS S6]. The sibling measured the hill-to-horizon colour difference at
     0.037 in OKLab a/b (`art/visual-analysis.md` §2.4).
   - Cloud shadows crossing the landscape (the cloud shadow map, 04 §6.4 A0) are grand when soft.
3. **Low sun, our default hero light, is the expensive case.**
   - Sun rays at 3° cost 1.77× (terrain) to 4.8× (city) the lane-steps of 35° [MEAS c-gpu E2].
   - Shadows get long [DERIVED, length = h/tan(elevation)]: a 40 m keep throws 763 m at 3° and
     227 m at 10°. A 300 m ridge throws 5.7 km at 3° and 1.7 km at 10°.
   - These exceed the traced near radius and probably the 2048² sun depth map's coverage (04 N8;
     the coverage is not stated).
   - ADR 0014's O8 already lists a "horizon-angle map" option. It is a natural candidate for
     terrain-scale shadows across vistas [INF].
   - B-L8 must sweep elevations on worlds at least 200 m wide [REPO c-gpu M2]. A vista-scale case is
     needed in addition (W-VISTA, §3.1).
4. **Weather drama inside the cozy envelope** (§2.3): storms, rain on stone, lightning. Exposure and
   grade presets keep blacks lifted and whites unclipped. The grade sits after AgX as data (ADR 0014
   §8).
5. **Depth of field is missing.** ADR 0014 §8 lists sky, aerial perspective, clouds, froxel fog, AgX,
   exposure and bloom, but no DoF. No document in `docs/` mentions depth of field (grep, 2026-12-16).
   The camera-view rules of §2.6 need a DoF pass with per-camera presets.
6. **GI at distance.** VSRC tiles at LOD l are 10 cm·2ˡ (ADR 0014 §1), so far rings are covered.
   Beyond the traced range, 04's height-map sky-visibility term applies (04 §6.4).
7. **Night vistas.** Emitter bricks (04 N7) make lit windows across a valley cost the same as one
   light cluster per brick. This supports the "inhabited landscape" rule of §2.4.

### 3.6 Conflicts with ACCEPTANCE and the ADRs

| Item | Current text | Conflict | Proposed handling |
|---|---|---|---|
| **G-G1** (ACCEPTANCE §3, §8 mapping) | "Elden-Ring-class lighting and atmosphere"; mapping note: "'Elden-Ring-class' has no direct metric …" | The owner separated look (Tiny Glade-style), world (Elden Ring) and technology (unchanged). AGENTS.md §1 now says "lighting and atmosphere technology … The look comes from the art direction below". | Amend per ADR 0023 (§3.7). |
| PF-11, workloads | horizon views measured on W-TG-L (409.6 m) | no multi-km vista workload | add W-VISTA (§3.1); timings on real GPUs only |
| ME-1, world pool | 0.60 / 1.60 / 5.0 GB | +2 rings put MID at ≈ 1.63 and HIGH at ≈ 5.8 GB on 05's base | B-RES decides; vista ring count as a `LodPolicy` tier parameter; ray-driven residency |
| GX-9, ST-1 | LOW at risk at 20 m/s; 40 m/s on every tier | a mount makes it the common case | no tier cap (L8); parent-LOD seeding (ADR 0014 §2) |
| B-L8 / O8 | sweep on ≥ 200 m worlds | km-long low-sun shadows at golden hour | add a vista case; evaluate the horizon-angle map |
| DS4 / PH-7 fixtures | 03's building | castle-scale structures absent | add a castle fixture |
| SimProfile window | 96 m square | castles larger than the window | far-edit jobs (ADR 0010 §4); document the latency |
| O12 (ADR 0013) | no water rendering before the decision | lakes in vistas | dependency in ADR 0023 |
| ADR 0014 §8 | no DoF | view-dependent DoF required | add a DoF pass with presets |
| B-STR-2 mix | 2× vertical content | a castle-and-cliff world may exceed it | confirm, or add a variant data point by ADR |

### 3.7 Proposed G-G1 wording (input for the ADR author, not a decision)

- **Goal row**, option A: "G-G1 | lighting and atmosphere technology, presenting the art direction:
  a Tiny Glade-style look (style as data) on an Elden-Ring-scale world of castles and landscapes".
- **Goal row**, option B: split the row into G-G1a (lighting and atmosphere technology) and G-G1b
  (art direction: look and world reference).
- **Mapping note:**
  - GX-3, GX-6, GX-8 and PF-12 keep testing the technology. Note that G-G5, G-G6 and G-G7 already
    cover GI, weather and path tracing.
  - The look gets *relative* objective style checks on engine renders: clipped-white share, black
    lift, median-chroma band, lit-vs-shade warmth. Thresholds are **TODO**, set by a benchmark.
  - The look also gets human review passes, as for audio (04 §8 item 5).
  - The world reference gets W-VISTA and a castle fixture.
  - No threshold is invented here.

### 3.8 Owner hardware

- The owner's RTX 4080 16 GB sits between MID and HIGH (AGENTS.md §3). HIGH's ME-1 cap of 14 GB
  fits on it, so vista ring counts and low-sun cost can be measured there as owner runs (M8).
- The UHD iGPU is a LOW-class device. It is the stress case for far vistas and golden hour.
- Agents prepare the scripts and record ray counts here. Lavapipe timings are never reported as GPU
  results (AGENTS.md §3).

---

## 4. Open questions for humans

1. Watch the official Gameplay Preview and the GMT video (§1.5) to confirm or correct §1.4. In
   particular, check how landmarks, fog layers and skies are staged; 04 §3.8 records these only as
   recalled.
2. Decide whether a mount is in scope for the flagship (GX-9, ST-1).
3. Decide on the target vista distance per tier. It is a `LodPolicy` presentation value. No source
   fixes a number, so it is **TODO** until B-RES and B1 have run.
4. Hold an originality review of the first region presets and generated castles (§2.7).
5. Pick the G-G1 wording (§3.7).

---

## 5. Sources

**Wikipedia** (wikitext via `action=raw`, fetched 2026-12-16; SHA-256 prefix of the fetched text):

| Article | URL | SHA-256 |
|---|---|---|
| Elden Ring | https://en.wikipedia.org/wiki/Elden_Ring | bf45c2676d3203c5 |
| Elden Ring Shadow of the Erdtree | https://en.wikipedia.org/wiki/Elden_Ring_Shadow_of_the_Erdtree | 1575b274b9659f8e |
| Hidetaka Miyazaki | https://en.wikipedia.org/wiki/Hidetaka_Miyazaki | 9486e3e137bfc697 |
| Torrent (Elden Ring) | https://en.wikipedia.org/wiki/Torrent_(Elden_Ring) | f313d495ab5ec1fe |
| Shadow of the Colossus | https://en.wikipedia.org/wiki/Shadow_of_the_Colossus | 86dd31423b6e972e |
| The Image of the City | https://en.wikipedia.org/wiki/The_Image_of_the_City | c6daf84b427c32da |
| Wayfinding | https://en.wikipedia.org/wiki/Wayfinding | ef423d9f035c9aa0 |
| Aerial perspective | https://en.wikipedia.org/wiki/Aerial_perspective | 5121027ef0e08f33 |
| Miniature faking | https://en.wikipedia.org/wiki/Miniature_faking | 20a25741ae8b26a8 |
| Golden hour (photography) | https://en.wikipedia.org/wiki/Golden_hour_(photography) | 4d4fc15efa5ad457 |
| Picturesque | https://en.wikipedia.org/wiki/Picturesque | f7a7e44a93dfa81f |
| A Philosophical Enquiry … Sublime and Beautiful | https://en.wikipedia.org/wiki/A_Philosophical_Enquiry_into_the_Origin_of_Our_Ideas_of_the_Sublime_and_Beautiful | 193d4011364879ac |
| Jay Appleton | https://en.wikipedia.org/wiki/Jay_Appleton | 6f67cc3e6970293f |
| Repoussoir | https://en.wikipedia.org/wiki/Repoussoir | fe6643c7f47d379f |
| Hill castle | https://en.wikipedia.org/wiki/Hill_castle | 03b01d5de3c3664d |
| Spur castle | https://en.wikipedia.org/wiki/Spur_castle | a5d9e2d919070bf1 |
| Concentric castle | https://en.wikipedia.org/wiki/Concentric_castle | 7df1718ee65c40b9 |
| Sleeping Beauty Castle | https://en.wikipedia.org/wiki/Sleeping_Beauty_Castle | 2aa3cf4f3b26874f |

**Other sources:**
- Tiny Glade Steam page, already downloaded: https://store.steampowered.com/app/2198150/Tiny_Glade/
  (`dl-steam/page.html`).
- Tiny Glade store screenshots S6 and S9 (`dl-steam/shots/`), viewed for [OBS] only; not
  redistributed.
- YouTube search metadata: §1.5.

**Repository** (HEAD `ffdd4b8`):
- AGENTS.md §1, §3;
- docs/research/04-lighting-materials.md §1, §2, §3.5, §3.8, §4.4, §5, §6.4, §8;
- 01 Q2 and §4.6; 05 §1 item 9, §4.6, §6.2;
- critiques/gpu-performance.md M2, M3;
- ADR 0005 §4–5; ADR 0007; ADR 0009; ADR 0010 §4; ADR 0014; ADR 0019 L5, L8; ADR 0022 L37;
- ARCHITECTURE §5.2–5.4, §6.5, §8;
- ACCEPTANCE §1–3, PF-8, PF-11, PF-12, ME-1, ST-1, ST-3, GX-9, §8 mapping.

**Sibling scratch notes** (same workflow, not committed): `art/visual-analysis.md` and
`art/techniques.md`. Cited only where marked.

**Refused or blocked:**
- Hosts refused by the proxy are listed in §1.1.
- dl.acm.org returned HTTP 403 from the site.
- YouTube watch pages hit a bot check.
- The Elden Ring Steam page is behind an age check that was not bypassed.
