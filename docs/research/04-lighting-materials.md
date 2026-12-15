# 04 — Lighting, atmosphere and procedural materials

Status: research report (phase 1). Author: lighting/atmosphere/materials research agent. Date: 2026-12-15.
Repo commit at time of writing: `587e567`. Scope: direct and indirect lighting on a destructible
2.5 cm voxel world, shadows, many lights, reflections, sky/atmosphere, clouds, volumetric fog, weather
on surfaces, post (exposure, bloom, tonemapping), the optional path tracer, and the procedural material
system. Primary visibility, TAA/TAAU and the GPU world format belong to report 02; voxel storage to 01.
This report only defines the interfaces it needs from them.

Evidence tags (same convention as report 02):
**[X]** measured in this session on this machine (command in §7.1);
**[R]** source read (full text or the relevant sections);
**[S]** only an abstract, README excerpt or search snippet was seen;
**[M]** recalled from memory, not re-verified here. Estimates are marked *est.* with their derivation.

---

## 1. Summary and recommendation

**Recommendation: one voxel-native lighting backbone for every tier, plus tier-scaled add-ons.**

1. **VSRC, a Voxel Surface Radiance Cache, is the GI backbone.** Irradiance is stored *in the voxel
   structure itself*: one entry per (exposed 4³-voxel cell, face direction), i.e. a 10 cm tile at LOD0
   and 10 cm·2^ℓ at LOD ℓ. Pages hang off brick slots and are allocated only for tiles that are seen
   or hit by rays (output-sensitive, fixed pool). Tiles are refreshed by short cosine-ray gathers that
   read the cache at their hits, which gives infinite bounces through feedback. An entry is
   *factorized*: bounce irradiance, sky-visibility L1 and sun visibility are stored separately. Sun,
   sky and weather changes therefore show up in the same frame, and only the bounce term lags. Cache
   tiles are exactly the exposed faces, so a wall one voxel thick has separate inside and outside
   entries and needs no leak heuristics. Destruction creates new tiles through the same exposed-mask
   maintenance that report 02 already does.
2. **Per-pixel detail is added by near-field visibility, not by a finer cache.** [X] In cm-scale
   natural scenes, 80–92 % of cosine rays from a surface hit geometry within 25 cm (8–24 cm mean hit
   distance). Probes and 10 cm tiles are blind at that scale. A per-pixel micro-visibility ratio
   (voxel corner AO on LOW; ¼ short ray per pixel on MID and 1 on HIGH, each ≤ 0.5 m) restores contact detail cheaply:
   8–11 traversal steps per short ray [X].
3. **Sun/moon shadows are ray-traced per pixel** through the same `vx_trace` (11–40 mean steps per ray
   [X]). Rays are half resolution on LOW. Soft penumbrae come from cone jitter and temporal filtering.
   A GPU-built sun depth map serves froxels and particles.
4. **Tier add-ons.** MID adds half-res screen final gather (ReSTIR-GI-style reservoirs whose rays read
   the VSRC at the hit) and RIS/ReSTIR-lite for many lights. HIGH adds full-res ReSTIR GI and ReSTIR
   DI. Cinematic mode is a path tracer that terminates paths into the same cache (SHaRC-style) and
   needs no BVH rebuild after destruction.
5. **Atmosphere.** Hillaire 2020 LUT sky + aerial perspective; Nubis-style raymarched cloud layer;
   froxel volumetric fog fed by height-fog layers, local volumes and **destruction dust and smoke
   injected by the simulation**; and an AgX-style tonemapper with physical units, histogram exposure
   and energy-conserving bloom.
6. **Materials.** A 16-bit material table of PBR parameters, with no textures. Per-voxel variation
   comes from a position hash, carried with fragments when they break off. Near the camera,
   triplanar procedural micro-detail is added. Weathering is procedural and driven by occupancy:
   moss on up-facing exposed surfaces, dirt in concavities measured by mask popcounts, and *fracture
   freshness* that fades with time since exposure.

**Estimated GPU cost** (§4.4, *est.*): lighting + atmosphere + post ≈ 3.5–3.7 ms on LOW (720p internal,
GTX 1060-class), ≈ 4.9–5.3 ms on MID (1080p, RTX 4060), ≈ 5.1–5.4 ms on HIGH (1440p, RTX 4090, ReSTIR
everywhere). That leaves ≥ 8 ms of a 60 Hz frame for primary visibility (02: ≤ 2.5–3 ms), TAAU and
GPU simulation.
**Lighting VRAM** ≈ 95 MB LOW, ≈ 200 MB MID, ≈ 0.64 GB HIGH (§4.5). Destruction raises *latency* (new
tiles queue at a bounded rate) but not frame time.

**Not recommended as the backbone:**
- voxel cone tracing: leaks through 20 cm walls at the coarse mips, and the original needs about 1 GB
  [R];
- LPV;
- the reference engine's CPU flood-fill (kept only as a deterministic *gameplay* light query);
- DDGI as the primary detail source: probe spacing is far coarser than the 8–24 cm mean diffuse-ray hit distance [X];
  a small DDGI-like "air probe" clipmap is kept for media and moving bodies;
- ReSTIR GI on LOW, where too few rays per pixel are affordable;
- Split Radiance Cascades as a default: 8.6–11.5 ms on an RTX 3080 Laptop, and published only in July
  2026 [R]. It is a HIGH-tier candidate for benchmark B-L6, with a voxel-LOD twist (N9).

---

## 2. Requirements derived from the goals

| # | Requirement | Derivation |
|---|---|---|
| L1 | Fully dynamic: nothing baked. Every lighting quantity must survive arbitrary edits within a bounded number of frames. | AGENTS.md: "fully dynamic GI", "everything destructible". |
| L2 | GI must resolve the scale at which light actually interacts. In cm-scale scenes that is ~10 cm. | [X] §4.1: mean hit distance of cosine rays is 8 cm (grass terrain), 15 cm (rubble), 24 cm (porous foliage) and 3.4 m (city). 80–92 % of rays hit within 25 cm in the first three scenes. |
| L3 | No light leaks through walls ≥ 1 voxel (2.5 cm). | Destruction produces thin shells; the reference engine's 40 cm light cells leak through 20 cm walls by construction [R]. |
| L4 | Frame time must stay flat during extreme destruction: lighting work per frame is budgeted; edits increase latency, never cost. | Performance > Destruction > everything else. 02 sets the p99 ≤ 1.25 × median target. |
| L5 | LOW has no RT cores and no mesh shaders, and ~192 GB/s on a GTX 1060 [M]. All baseline lighting runs as compute over `vx_trace`. | 02 §2. |
| L6 | Lighting VRAM ≤ ~0.1 GB on LOW, ≤ 0.25 GB on MID, ≤ 1 GB on HIGH. | World data gets 1.5/4/12 GB (02 §2). LOW cards have 4–6 GB in total. |
| L7 | Elden-Ring-class atmosphere: aerial perspective, layered fog, god rays, dramatic sky and clouds, rim/back light, emissive accents with bloom, wet surfaces, strong grading (§3.8). | Goal "Elden-Ring-class lighting and atmosphere". |
| L8 | No authored textures. Materials, noise, clouds and grading are procedural or parametric, and validated by tools. | Goal. |
| L9 | Smooth shading on smoothed normals: the GI lookup must accept arbitrary normals, not just axis faces. | Goal "smooth, non-blocky"; 02 N4. |
| L10 | Many dynamic emitters: fire voxels, lava, spells, explosions. Cost must stay near-constant in emitter count. | Fire/destruction goals. |
| L11 | AI-native. Every pass emits GPU ms, ray counts and cache statistics as JSON. A CPU reference path tracer exists. Leak and latency tests run headless on lavapipe. | AGENTS.md rules 3, 8. |
| L12 | Gameplay light queries (stealth, AI) must be deterministic, so they come from CPU code and never from the GPU cache. | AGENTS.md rule 4. |

---

## 3. Survey of approaches

### 3.1 The reference engine (yoshie3000/voxel-engine) [R]

Read: `shaders/common.glsl`, `shaders/trace.frag`, `shaders/post.frag`, `shaders/painted_post.frag`,
`src/world/Lighting.cpp`, `src/world/SunShadow.h`, `src/world/Materials.h`, `docs/ARCHITECTURE.md`, `docs/WEATHER.md`.

* **Light volume.**
  * *Layout.* RGBA8 per 16³-voxel (40 cm) cell over a 154 × 77 × 154 m window. That is
    385 × 192 × 385 cells ≈ 28.5 M cells × 4 B ≈ 114 MB (*derived*). A = sky visibility, RGB =
    "block light".
  * *Propagation.* A CPU breadth-first flood fill. Each step multiplies by the neighbour's
    transmittance and a falloff of 0.80 per cell for sky and 0.86 for block light, cut at 0.01. Light
    therefore reaches ln 0.01 / ln 0.86 ≈ 30 cells ≈ 12 m (*derived*). Sky light enters straight down
    each column. Solid cells get the average of their open neighbours so that trilinear filtering
    does not darken. Values are stored as sqrt for precision.
  * *Edits.* An edit relights a box of ±20 cells (±8 m) on a worker thread.
  * *Assessment.* Not physically based: no inverse-square law, no directionality, no coloured bounce.
    Its 40 cm cells leak through walls thinner than a cell, since `cellT` averages solid counts.
* **Direct sun.**
  * A CPU-baked "first-hit distance" map seen from the sun, plus real shadow rays (`traceRay`,
    ≤ 96 iterations) where the four gathered texels disagree.
  * The sun moves in steps and is cross-faded with a dither. Shadows from characters are analytic
    spheres.
* **Other light terms.**
  * *Ambient.* A sky/horizon gradient × sky visibility × per-voxel corner AO from 8 neighbours.
  * *Bounce.* A constant tinted term.
  * *Local lights.* Up to 8 point lights, unshadowed, with an ad-hoc falloff.
* **Materials.** A 256-entry palette with albedo and emissive, plus one "variation" scalar used with a
  position hash (`hash31`). There is no roughness, no metalness and no specular, except on water:
  a Fresnel sky reflection plus a sun glint.
* **Atmosphere and post.**
  * Sky: an analytic gradient. Clouds: one 2D noise layer at 400 m, which also casts cloud shadows.
  * Fog: exponential distance fog in a single colour.
  * Tonemap: the ACES fit followed by `pow(1/2.2)` (not the sRGB OETF), a "gothic" grade and a
    vignette.
  * The painted renderer adds screen-space shafts. Its post shader notes that nothing may be fixed to
    the screen (grain or wobble reads as a dirty window), a useful lesson.
* **Lesson.** The lighting is cheap: one primary ray, one shadow ray and one texture fetch. It is
  also static at heart: a 40 cm, CPU-relit flood fill with no bounce colour, and it leaks. The design below keeps the
  good ideas (sun first-hit map, rays only where needed, corner AO as the LOW micro-occlusion) and
  replaces the rest.

### 3.2 GI families

* **Voxel cone tracing** (Crassin et al., PG 2011) [R]. Direct light is injected into a sparse voxel
  octree, mip-filtered and gathered with a few cones per pixel. Measured on a GTX 480 at a 512² viewport:
  * 25–70 fps overall;
  * 3-cone AO in 16.6 / 9.0 / 6.5 / 3.9 ms at 10 / 20 / 30 / 60° aperture;
  * light injection and filtering 16 ms;
  * a dynamic-object octree update of 5.5 ms for a 16k-triangle mesh;
  * about 1024 MB of VRAM;
  * 32 ms against 37 ms for LPV in its comparison figure.

  For our voxels, prefiltering is natural, because the LOD levels already exist. But at 20 cm brick
  mips a 20 cm wall becomes partially transparent, so leaks are structural. Six-direction radiance
  volumes at 20 cm over 64 × 32 × 64 m are 16.4 M cells × 24 B ≈ 393 MB (*derived*), too much for LOW.
  *The Tomorrow Children* (Q-Games) used cascaded voxel cone tracing and argued that quality needs
  data "not just per voxel but per voxel face" [S, via a thesis citing the GDC talk]. VSRC adopts that
  per-face insight.
* **Light propagation volumes** (Kaplanyan 2009/2010) [M]: SH grids of about 32³ per cascade,
  iterative propagation. Leaks, cannot represent fine occlusion and gives a single diffuse bounce.
  Rejected.
* **Flood fill** (reference engine; Minecraft-style) [R]: see §3.1. It is deterministic and cheap on
  the CPU. VSRC is not deterministic, so flood fill is kept as the *gameplay* light-level estimator
  (L12).
* **DDGI** (Majercik et al. JCGT 2019; "Scaling…for production", JCGT 2021 / arXiv 2009.10796 [R]).
  * *Probes.* A world grid of probes, each with 8 × 8 octahedral irradiance and 16 × 16 visibility
    (mean and mean² distance for a Chebyshev test). Probe update uses hysteresis.
  * *Production version.* Adds probe relocation and classification (off / sleeping / awake), with a
    30–50 % average saving from sleeping. Compute-shader update is 3× faster than the pixel-shader
    version. Edit heuristics, e.g. "large object change (ceiling caves in): reduce irradiance
    hysteresis by 50 % for 10 frames". The authors note it would be better to lower hysteresis only for
    probes *near* the change.
  * *Memory (*est.*).* With 1-texel borders, 10 × 10 × 4 B + 18 × 18 × 4 B ≈ 1.7 KB per probe
    (R11G11B10 and RG16F formats [M]).
  * *Fit here.* Robust and off-screen-complete. But spacing of 0.5–2 m cannot produce 10 cm effects
    (Split RC notes DDGI "does not show any ambient occlusion" [R]). Probes land inside solids after
    every edit.
* **Radiance cascades** (Sannikov 2023 [S]; Osborne & Sannikov 2024, arXiv 2408.14425 [R, skimmed]).
  The penumbra criterion: near intervals need high spatial and low angular resolution, far intervals
  the reverse.
  * *Split Radiance Cascades* (Freeman, Sannikov, Pitt-Francis, arXiv 2607.20384, July 2026) [R] is the
    first full-3D world-space version. It uses sparse per-cascade hash maps and "ray splitting": each
    traced ray deposits into all cascades by hit distance. Settings: 4 cascades, l = 4, K = 4,
    32 base directions.
  * *Cost on an RTX 3080 Laptop, single frame* (Sponza / San Miguel): 8.6 / 11.5 ms. Trace rays is
    1.3 / 4.5 ms, deposit 2.2 / 1.9 ms, shading 2.5 / 2.4 ms. The authors call it unoptimized
    (fp32 radiance).
  * *Results and limits.* Penumbrae and medium-scale AO are excellent, but detail below the base probe
    spacing is missed, and merging leaks light.
  * Promising for HIGH, too expensive for LOW and MID today.
* **ReSTIR DI** (Bitterli et al., SIGGRAPH 2020) [R].
  * *Method.* Reservoir resampling of light samples, with temporal reuse (M capped at 20×) and
    spatial reuse; 32 initial candidates.
  * *Results.* Zero Day (11,000 emissive triangles) at 1080p in 15 ms, and 3.4 M dynamic emissive
    triangles in under 50 ms, on an RTX 2080 Ti / Titan RTX. Shadow rays alone cost about 6 ms in
    their Fig. 4.
  * *Fit here.* Cost is near-constant in light count, which makes it the right tool for fire.
* **ReSTIR GI** (Ouyang et al., HPG 2021) [S]: path resampling for indirect light; 9.3–166× MSE
  reduction against path tracing at 1 spp. **ReSTIR PT** (Lin et al. 2022) [S, via citation].
  **kajiya** (Stachowiak, Embark) [R, docs]:
  * *Frame cost.* RX 6800 XT at 1080p, 8.4 ms per frame: indirect diffuse ~2.3 ms, irradiance cache
    ~0.55 ms, reflections ~2.2 ms, sun shadows ~0.52 ms.
  * *Diffuse path.* Half-res ReSTIR with a **near-field / far-field split**: raw rays for near hits,
    reservoirs for far ones.
  * *Irradiance cache.* 12 camera-aligned 32³ clipmaps holding up to 65,536 entries, allocated on
    demand, with a "rank" system so that later-bounce queries cannot cause leaks.
* **Screen-space radiance caches.** Lumen (Wright, Narkowicz, Kelly, SIGGRAPH 2022 Advances) [S] has
  screen probes, a mesh-card surface cache and world probes. Epic's documentation targets **8 ms
  (30 fps) / 4 ms (60 fps) for GI + reflections at 1080p on consoles** [S].
  GI-1.0 (Boissé et al., AMD, arXiv 2310.19855) [R]:
  * *Structure.* Sparse 8 × 8 screen probes plus a world hash cache; ¼ spp at 1080p.
  * *Cost.* 1.9–3.1 ms total on an RX 6900 XT, ray tracing only 0.24–0.68 ms of it. Against Lumen:
    2.4 ms vs 2.6 ms in UE5.
  * *Stated limitation.* Radiance feedback works only if the reflector was visible in the previous
    frame.
* **Surfels** (EA SEED GIBS, SIGGRAPH 2021; Apers 2024) [S]: surfels spawn from the G-buffer. In 2024 the
  team reported "a total average gpu time for GIBS of 6–7 ms" as a shipping problem. In voxels the
  surface elements already exist (exposed faces), so spawning heuristics are unnecessary.
* **On-surface caches** (Tatzgern et al., PACMCGIT/HPG 2024) [S]: a two-level texture-space cache.
  Primary caches hold incoming radiance; secondary caches hold outgoing radiance over ~30 × 30 cm.
  This is the closest published relative of VSRC, but it needs UV parameterization, which voxels
  give for free.
* **Hash-grid caches.** Path-space filtering (Binder et al. 2019/2021) [S]. NVIDIA SHaRC [R, docs]:
  40 B per cache voxel (8 B hash + 16 B accumulation + 16 B resolved; 64 B with SH), with 2²² entries
  (160 MiB) suggested; paths terminate into the cache.
* **NAADF** (Ulschmid et al., EG 2026) [S here; read by report 02]: a voxel-world GI with ReSTIR and
  separated lit/unlit samples. Report 02 records "complete GI frame 12.8 ms vs 27.4 ms baseline" and
  secondary-ray throughput of 2.1–2.8 Grays/s on an RTX 3090 Ti.
* **Teardown** [S: developer interview, community breakdowns]: no GI. Ray-marched AO, soft shadows and
  specular occlusion run through a world-space voxel volume.
* **AMD Brixelizer GI** [S]: compute GI on sparse distance-field bricks. Per GPUOpen, faster than DXR
  "for the majority of time" on an RX 7900 XTX.
* **Screen-space GI** (SSILVB, Therrien et al. 2023, arXiv 2301.11376) [R, skimmed]: visibility
  bitmasks per horizon sector. Useful only as a "cascade −1" for sub-voxel contact detail; voxel
  rays make it mostly unnecessary.

### 3.3 Denoisers

* **SVGF** (Schied et al. HPG 2017) [R abstract]: ~10 ms (±15 %) at 1080p in 2017.
* **NRD** [R README]: on an RTX 4080 at 1440p, REBLUR_DIFFUSE_SPECULAR takes 2.55 ms, RELAX 3.25 ms
  and SIGMA_SHADOW 0.40 ms. REBLUR_DIFFUSE at 1080p needs a 76 MB working set.
* **OIDN** is offline-oriented.
* **Lesson.** A general denoiser costs about as much as a whole cheap GI solution: REBLUR's 2.55 ms
  at 1440p on an RTX 4080 [R] is comparable to GI-1.0's 1.9–3.1 ms on an RX 6900 XT [R] (different
  GPUs and resolutions, so this is an order-of-magnitude comparison only). The cache-centred design
  keeps noise low at its source, so a cheap temporal filter plus one à-trous pass is enough below HIGH.

### 3.4 Shadows

* *Shadow maps.* Cascaded shadow maps (CSM) need re-rendering the geometry: there is no raster
  geometry here, and LOD seams appear.
* *Ray tracing.* Voxel ray-traced shadows need no rebuild after edits. [X] Mean steps per sun ray on
  the test scenes are 11–40, against 18–28 for 02's primary rays.
* *Hybrid.* The reference engine's first-hit map is equivalent to a ray-generated shadow map [R].
  It is the right structure for *volumetric* shadowing (froxels, particles), where per-sample rays are
  too expensive.

### 3.5 Sky, atmosphere, clouds, fog

* **Hillaire 2020** (EGSR, "A Scalable and Production Ready Sky and Atmosphere Rendering Technique").
  * *Method* [S abstract; code read].
    * LUTs: transmittance, multiple scattering, sky-view and aerial-perspective froxels.
    * The multiple-scattering approximation assumes an isotropic, infinite-order geometric series [M].
    * It targets devices from an iPhone 6s up to high-end PCs.
  * *Reference code* [R, `Game.cpp`]: sky-view LUT 192 × 108 RGBA16F, aerial perspective 32³ RGBA16F.
    Transmittance and MS LUT sizes come from the code's constants, which I did not resolve; 256 × 64
    and 32² are recalled [M].
  * *Independent timing on a GTX 1060* [R, AirGuanZ README]: sky-view (64²) 0.036 ms;
    AP (64² × 32) 0.03 ms; AP with volumetric shadow (200 × 150 × 32) 0.2 ms.
  * *Older alternative.* Bruneton 2008 precomputed scattering [M] is heavier to update when the
    atmosphere changes.
* **Clouds.** Schneider & Vos, "Real-time Volumetric Cloudscapes of Horizon Zero Dawn", 2015 [S]:
  about 2 ms and 20 MB on PS4. Raymarch of 16 cheap steps → expensive samples → 6-sample light march;
  a full frame is reconstructed over 16 frames. Nubis Evolved (2022) and Nubis³ (2023) moved toward
  voxel clouds [S]. Hillaire 2016 (Frostbite sky and clouds) [S]. Beer-powder and multi-scattering
  octaves (Wrenninge) [M].
* **Froxel fog.** Wronski, SIGGRAPH 2014 (AC4) [S]: compute-based unified fog in a camera-aligned
  volume, with a grid recalled as 160 × 90 × 64 [M]. Hillaire SIGGRAPH 2015 (Frostbite) [S]:
  physically based, energy-conserving integration, local fog volumes.

### 3.6 Post

* *Tonemapping.* ACES (fit used by the reference engine [R]) has hue skews ("notorious six" for
  Filmic per AgX's author [R README]). AgX (Sobotka; EaryChow's config became Blender 4.0's default)
  [R/S]: a 16.5-stop log-encoded sigmoid with "smooth chromatic attenuation".
* *TAA.* Karis 2014 [M].
* *Bloom.* Jimenez 2014 [M]: a 13-tap downsample and tent upsample mip chain.
* *Exposure.* A log-luminance histogram [M]. Physical units and pre-exposure ("Moving Frostbite to
  PBR", Lagarde & de Rousiers 2014) [M].

### 3.7 Procedural materials

* *Hashing.* Jarzynski & Olano, "Hash Functions for GPU Rendering", JCGT 2020 [S]: TestU01 quality
  against speed. PCG is on the Pareto front, and the paper adds a multidimensional class that includes
  pcg3d.
* *Normals and detail.* Triplanar projection of procedural noise for sub-voxel detail [M]. Normals from
  the filtered-occupancy gradient [M] (02 §3.8).
* *Sampling noise.* Blue-noise sampling: Heitz et al. 2019 and spatiotemporal blue noise (Wolfe et
  al. 2022) [M].

### 3.8 "Elden Ring atmosphere", decomposed

Sources: patch notes and press for 1.09 [S] confirm that RT was added for **shadows and AO only**. The
rest of this decomposition is recalled observation [M]; FromSoftware publishes no rendering talks
that I found. Most of its look is art direction over largely baked lighting. We must get there
dynamically. Features, with what produces each:

| Feature | Produced by (this design) |
|---|---|
| Aerial perspective: distant castles and the Erdtree as layered silhouettes with blue-gold haze | Hillaire AP froxels + per-biome Mie/ozone overrides |
| Ground and valley fog layers (lake mist, coloured red fog) | height-fog layers in froxels, noise-modulated, per-biome colour |
| God rays through trees and ruins | froxel in-scattering shadowed by the sun depth map |
| Low-sun golden hour, long soft shadows | traced sun shadows with angular-radius jitter; time of day |
| Strong sky fill and bounce in open fields | VSRC sky-visibility L1 × sky SH, bounce term |
| Rim and back light on characters, glint on armour | GGX specular, Fresnel, sky/sun specular; reflections tier |
| Emissive accents (grace, runes, spells, lava) with wide bloom | emissive voxels → emitter bricks → ReSTIR/clustered + VSRC + bloom |
| Dark interiors with torch pools | leak-free VSRC, local lights, histogram exposure with slow dark adaptation |
| Rain and wet stone, puddle reflections | wetness plane, rain map, glossy rays |
| Dramatic dynamic skies and storms | raymarched clouds from the weather map, lightning |
| Strong filmic grade (desaturated, warm highlights, cool shadows) | AgX + parametric grade (lift/gamma/gain, split toning) |
| Embers, ash, motes | particles lit by air probes + bloom |

---

## 4. Quantitative comparison

### 4.1 Measured: surface statistics and GI ray costs on 2.5 cm scenes [X]

The prototype `gi_bench` (std-only Rust, 724 lines) builds four 25.6 × 12.8 × 25.6 m scenes
(1024 × 512 × 1024 voxels; footprint 655 m²):
- **terrain**: fbm heightfield, 25 % of columns carrying a 1-voxel grass blade 5–25 cm tall;
- **rubble**: porous 4³ debris, 45 % full, piles 1.5–4.5 m;
- **forest**: trunks and canopies at 22 % random leaf fill, a worst case;
- **city**: 1–3 storey buildings with 20 cm walls and slabs, windows, doors and two 1 m blast holes
  each.

The tracer is a 3-level hierarchy (64³ chunk / 8³ brick / voxel DDA). It returned the **same hit voxel
as a plain voxel DDA for 20,000 random rays per scene (0 mismatches)**. Rays start on exposed faces
sampled uniformly over all exposed faces and are cosine-distributed. Step counts are deterministic;
CPU rates vary ±40 % on this VM.

**Table A — surfaces per m² of footprint**

| scene | exposed faces | surface 4³ cells | tiles (4³ cell × dir) | surface bricks | brick × dir |
|---|---|---|---|---|---|
| terrain+grass | 10,703 | 339 | 1,559 | 61.9 | 295 |
| rubble | 39,961 | 833 | 2,974 | 226 | 1,262 |
| forest (22 % leaves) | 90,672 | 1,580 | 9,057 | 236 | 1,335 |
| city | 8,027 | 490 | 543 | 102 | 145 |

**Table B — cosine rays from surfaces (200k rays per row)**

| scene | max len | mean steps (hier.) | max steps | plain-DDA steps | hit fraction | mean hit dist |
|---|---|---|---|---|---|---|
| terrain | 0.25 m | 9.6 | 26 | 7.0 | 0.80 | 6.7 cm |
| terrain | 1 m | 12.0 | 80 | 13.9 | 0.84 | 8.1 cm |
| terrain | ∞ | 15.2 | 984 | 103 | 0.84 | 8.4 cm |
| rubble | 0.25 m | 11.3 | 26 | 8.6 | 0.82 | 10 cm |
| rubble | ∞ | 13.8 | 363 | 33.1 | 0.95 | 15 cm |
| forest | 0.25 m | 8.2 | 25 | 5.8 | 0.92 | 6.6 cm |
| forest | ∞ | 10.5 | 521 | 25.3 | 0.97 | 24 cm |
| city | 0.25 m | 10.7 | 25 | 15.0 | 0.04 | 12 cm |
| city | 1 m | 18.5 | 77 | 54.4 | 0.13 | 45 cm |
| city | 4 m | 31.1 | 266 | 164 | 0.46 | 2.0 m |
| city | ∞ | 38.5 | 644 | 277 | 0.65 | 3.4 m |

Sun rays (35° elevation, sun-facing faces): mean steps 21.1 / 15.1 / 11.2 / 40.0, occluded fraction
0.72 / 0.91 / 0.95 / 0.57 (terrain / rubble / forest / city). CPU throughput, 4 threads with 10 %
reference rays included: 1.8–3.7 Mrays/s.

**Table C — blast invalidation (mean of 20 blasts centred on random surface voxels)**

| scene | r | removed voxels | newly exposed faces | bricks touched | ≈ new VSRC tiles* | DDGI wake probes 0.5 / 1 / 2 m |
|---|---|---|---|---|---|---|
| terrain | 1 m | 119k | 13.3k | 490 | 1.9k | 343 / 125 / 64 |
| terrain | 3 m | 3.23M | 116k | 8,314 | 17k | 3375 / 729 / 216 |
| rubble | 3 m | 3.40M | 119k | 10,978 | 8.9k | same |
| forest | 3 m | 669k | 9.9k | 5,459 | 1.0k | same |
| city | 3 m | 1.03M | 33.8k | 3,047 | 2.3k | same |

\*new faces ÷ (faces per tile from Table A: 6.9 / 13.4 / 10.0 / 14.8). The DDGI wake box is the blast
AABB grown by one probe spacing, as in Majercik 2021 [R].

**What the numbers say.**
1. Near-field dominance. In natural cm-scale content, ≥ 80 % of the diffuse visibility signal lies
   within 25 cm. A short ray resolves it in 8–11 steps, cheaper than a primary ray. Architecture is
   the opposite (65 % hit, at 3.4 m), and there the far-field cache does the work.
2. Hierarchy matters most for long rays: 2.4–7× fewer steps than plain DDA.
3. The worst-lane tail (up to 984 steps) will dominate GPU warps (02 measured lane utilisation of
   0.61–0.74). Use a step cap and fall back to the cache when the cap is reached.
4. Destruction refresh cost is comparable for VSRC and DDGI. A 3 m blast needs 17k tiles × 8 rays
   = 136k rays, against 729 probes × 256 rays [M: RTXGI default] = 187k rays at 1 m spacing. VSRC
   wins on resolution and leak-freedom, not on update rays.

### 4.2 Derived: cache memory by granularity

The comparison covers a 64 × 64 m LOD0 area (4096 m²) with every tile populated, at 8 B per entry
(*derived* from Table A).

| granularity | terrain | city | rubble | forest |
|---|---|---|---|---|
| per voxel face (2.5 cm) | 351 MB | 263 MB | 1.31 GB | 2.97 GB |
| **per 4³ cell × dir (10 cm), VSRC** | **51 MB** | **18 MB** | **97 MB** | **297 MB** |
| per brick × dir (20 cm) | 9.7 MB | 4.7 MB | 41 MB | 44 MB |
| DDGI 0.5 / 1 / 2 m grid, 16 m tall, 1.7 KB/probe | 890 / 111 / 14 MB (any scene) | | | |
| VSRC output-sensitive pool (§6.3), 16 B entries | 8 MB (LOW) / 16 MB (MID) / 64 MB (HIGH) regardless of scene | | | |

**Why a pool suffices (*est.*).** A tile of size S at distance d covers (S/(dθ))² pixels, with
θ = 1.069 mrad at 1080p. At d = 15 m a 10 cm tile covers 39 px. 02's clipmap hands off to the next
level at t_hand(ℓ) = s_ℓ/(θκ) (02 §6.2), so a voxel always spans ≥ κ px and a 4-voxel tile ≥ 4κ px.
Face-on, that bounds visible tiles at ≤ pixels/(4κ)²; at grazing angles a tile can shrink to one
pixel row, giving ≤ pixels/(4κ). With κ = 1 at 1080p (2.07 Mpx) the bounds are 130k (face-on) and
518k (grazing). Off-screen tiles hit by gather rays are assumed to roughly double the count, so the
grazing worst case reaches ≈ 1.04M ≈ 2²⁰: MID just fits, with LRU eviction absorbing overflow. LOW
(720p, κ = 2) gives 58k / 115k, ×2 = 230k < 2¹⁹. HIGH (1440p internal, κ = 1) gives 230k / 922k,
×2 = 1.84M < 2²¹. Foliage uses brick-level (20 cm) tiles, which caps the forest worst case.

### 4.3 GI approach comparison

| criterion | VSRC (rec.) | DDGI | VCT (brick mips) | Split RC | ReSTIR GI (per pixel) | Flood fill (ref.) | Path trace + denoise |
|---|---|---|---|---|---|---|---|
| detail scale | 10 cm·2^ℓ + per-pixel micro-vis | probe spacing (0.5–2 m) | mip cell (≥ 20 cm) | base probe spacing, very good penumbrae | pixel | 40 cm | pixel |
| thin-wall leaks | none ≥ 1 voxel (per-face entries) | Chebyshev, leaks at acute corners [R] | structural | interpolation leaks [R] | none | yes | none |
| off-screen / multi-bounce | yes / feedback | yes / feedback | yes / 2 bounces | yes / extra cache [R] | needs a cache | yes / none | yes |
| rays per frame, MID 1080p (*est.*) | 0.5M | 0.1–0.3M | cones, not rays | ~1 spp + deposit | 0.5–2M + denoise | 0 (CPU) | 4–12M |
| GPU ms, MID (*est.*, §4.4) | 0.5–0.7 (+1.1 final gather) | 0.5–1 | 3–10 | ~8–12 (RTX 3080 Laptop [R]) | 1.5–2.5 | ~0 | 12–15 |
| memory | 8–64 MB pool | 14–111 MB | 0.4–1 GB | hash maps, unmeasured | 16–240 MB reservoirs | 114 MB [derived] | reservoirs + cache |
| response to edits | per-tile, gen-keyed, bounded | wake probes, relocation | re-voxelize/inject | per-frame rebuild | immediate (noisy) | CPU relight on a worker (latency not measured) | immediate (noisy) |
| LOW feasible | **yes** | yes (coarse) | no (VRAM) | no | no | yes | no |
| determinism for gameplay | no | no | no | no | no | **yes** | no |

### 4.4 GPU ms per feature per tier (*est.*, to be replaced by B-L6/B-L8/B-L10)

**Throughput constants.** These scale NAADF's RTX 3090 Ti figures (primary 5.9–7.0, secondary 2.1–2.8
Grays/s [via 02, R]) by FP32 lane throughput, exactly as 02 §4.4 does: GTX 1060 ×0.11, RTX 4060 ×0.38,
RTX 4090 ×2.05.

| ray kind | GTX 1060 | RTX 4060 | RTX 4090 |
|---|---|---|---|
| coherent rays (shadow, primary-like) | 0.65–0.77 Grays/s | 2.2–2.7 | 12–14 |
| incoherent rays (GI, glossy) | 0.23–0.31 Grays/s | 0.80–1.06 | 4.3–5.7 |

Short rays (≤ 1 m) take 0.48–0.93× the steps of unbounded rays [X Table B]. I credit them ×1.5
throughput.

**Clouds** (from Nubis's 2 ms on PS4 at 1080p [S], with 1/16 of pixels marched per frame). The
estimate scales by the number of rays marched (W·H/16) and by FP32 throughput relative to PS4
(1.84 TFLOPs [M]): GTX 1060 4.4 [M], RTX 4060 ~15 [M], RTX 4090 ~82 [M].

| tier | rays marched | ms (*est.*) |
|---|---|---|
| LOW, 720p | 58k | 2 × (58/130) / 2.4 ≈ 0.37 |
| MID, 1080p | 130k | 2 / 8.2 ≈ 0.25 |
| HIGH, 4K | 518k | 2 × 4 / 45 ≈ 0.18 |

**Froxels** (*est.*): ~300 ALU ops per froxel per frame at an assumed 30 % ALU efficiency.

| tier | grid | froxels | ms (*est.*) |
|---|---|---|---|
| LOW | 128 × 72 × 64 | 590k | 1.8·10⁸ ops ≈ 0.14 ms, plus integration and reprojection ≈ 0.3 |
| MID | 160 × 90 × 96 | — | 0.25 |
| HIGH | 240 × 135 × 128 | — | 0.15 |

**Bloom** is bandwidth-bound: ~21 B/px across the pyramid.

| tier | ms (*est.*) |
|---|---|
| LOW, 720p, 192 GB/s | 0.1 |
| HIGH, 4K, ~1 TB/s | 0.18 |

| feature | LOW: 720p→1080p, GTX 1060 | MID: 1080p→1440p, RTX 4060 | HIGH: 1440p→4K, RTX 4090 | derivation |
|---|---|---|---|---|
| sky/AP LUTs + sky SH | 0.10 | 0.05 | 0.03 | AirGuanZ GTX 1060 [R] ×2 for 192 × 108 |
| sun shadows | 0.60–0.70 (half res, 460k) | 0.77–0.94 (full, 2.07M) | 0.26–0.31 (3.7M) | rays ÷ coherent throughput |
| sun depth map (incremental) | 0.13–0.15 | 0.10 | 0.05 | ≤ 100k texels re-traced per frame (1M per 10 frames) ÷ coherent; MID/HIGH rounded up for overhead |
| VSRC update | 0.35–0.47 (12k tiles × 8 rays + 12k sun rays) | 0.49–0.65 (40k × 12 + 40k) | 0.30–0.40 (100k × 16 + 100k) | rays ÷ incoherent throughput |
| micro-visibility | 0.2 (voxel corner AO, no rays) | 0.32–0.43 (¼ ray/px = 518k rays, ≤ 0.5 m) | 0.43–0.57 (1 ray/px = 3.7M, ≤ 0.5 m) | rays ÷ (incoherent × 1.5 short-ray credit) |
| GI resolve (tile bilinear, ambient cube) | 0.2 | 0.25 | 0.3 | ~4 lookups/px, cache-local |
| screen final gather / ReSTIR GI | — | 1.1 (518k rays + resample + denoise) | 1.8 (3.7M rays + resample + denoise) | rays ÷ incoherent + filters (~0.5 ms half res MID, ~1 ms full res HIGH) |
| local lights | 0.4 (clustered, ≤ 4 shadowed per tile, ¼-res rays) | 0.5 (RIS M = 8 + temporal) | 0.6 (ReSTIR DI) | Bitterli [R] scaled down |
| glossy reflections (25–50 % of pixels) | 0.5 (half res) | 0.5 | 0.6 | rays ÷ incoherent + filter |
| air probes (6k probes, 16 rays, 1/4 per frame) | 0.1 | 0.05 | 0.03 | 24k rays |
| clouds + cloud shadow map | 0.4 | 0.28 | 0.2 | Nubis scaling above |
| froxel fog (+ dust/smoke) | 0.3 | 0.25 | 0.15 | above |
| bloom + exposure + AgX/grade | 0.22 | 0.23 | 0.33 | bandwidth |
| **total lighting/atmo/post** | **≈ 3.5–3.7** | **≈ 4.9–5.3** | **≈ 5.1–5.4** | sum |

HIGH at native 4K (8.3M px) scales the per-pixel rows (shadows, micro-visibility, resolve, final
gather, local lights, glossy: ≈ 4.0–4.2 ms at 1440p) by 8.3/3.7 ≈ 2.25, for a total of ≈ 10–11 ms
(*est.*). HIGH is therefore meant to run 1440p→4K TAAU (02 §6.5).

**Edit spike.** A 3 m blast every frame adds 136k rays: +0.45–0.6 ms on LOW if done at once. VSRC
therefore caps "new tile" work per frame (LOW 4k tiles), and the remainder waits in the queue. The
p99 frame time is protected; first-bounce convergence of a blast takes ≤ 4–5 frames.

**Cinematic path tracer.** On HIGH: 2 spp × 3 bounces at 1440p is 22M incoherent + 22M shadow rays,
about 8–10 ms at the incoherent rate, plus about 3 ms of denoising, for roughly 75–90 fps. On MID: 1 spp at 1080p is about
12M rays, 12–15 ms. Both are *est.*

### 4.5 Lighting VRAM per tier (*est.*)

| item | LOW | MID | HIGH |
|---|---|---|---|
| VSRC pool | 2¹⁹ × 16 B = 8 MB | 2²⁰ × 16 B = 16 MB | 2²¹ × 32 B = 64 MB |
| brick → page indirection (4 B per resident brick, ~2M bricks [02 §6.1]) | 8 MB | 8 MB | 16 MB |
| lighting histories (diffuse + specular RGBA16F, shadow R16F, ×2 ping-pong = 36 B/px) | 31 MB | 70 MB | 125 MB |
| reservoirs (32 B per reservoir, ×2) | — | 33 MB (half res) | 236 MB (full res) |
| froxels (3 × RGBA16F volumes) | 14 MB | 33 MB | 99 MB |
| sky LUTs | < 1 MB | < 1 MB | < 1 MB |
| clouds (procedural 128³ + 32³ noise, weather map, buffers) | 15 MB | 20 MB | 30 MB |
| sun depth map (2048², R32F; HIGH 4096²) | 16 MB | 16 MB | 64 MB |
| air probes, emitter lists, light grid | 2 MB | 3 MB | 5 MB |
| **total** | **≈ 95 MB** | **≈ 200 MB** | **≈ 640 MB** |

---

## 5. Novel combinations and original ideas

Each idea is labelled NOVEL (not found in the surveyed sources) or COMBINATION (known parts, new
pairing), with its main risk.

* **N1 VSRC: voxel-native surface radiance cache — COMBINATION, novel in its mapping.**
  * *Idea.* Brings together the Lumen surface cache and Tatzgern's on-surface caches, the
    output-sensitive allocation of kajiya, GI-1.0 and SHaRC, the per-voxel-face storage of The
    Tomorrow Children, and DDGI's hysteresis. Cache tiles are bound 1:1 to occupancy cells and face
    directions of the voxel structure, at every LOD.
  * *What that gives.* No parameterization, no spawning heuristics, no probes in walls. Allocation is
    keyed by brick slot. Invalidation uses 02's brick generation counters. The tile presence mask
    derives from 02's exposed mask (02 N1).
  * *Risk.* Seams between 10 cm tiles; mitigated by bilinear filtering in the tile plane plus the
    micro-visibility ratio. Directional bias, because tiles are axis-aligned; mitigated by
    ambient-cube blending (N2). Update load in foliage; mitigated by brick-level tiles for porous
    materials.
* **N2 Six-direction cells as ambient cubes for smooth normals — COMBINATION.**
  * *Idea.* The ≤ 6 direction tiles of a cell form a Half-Life-2-style ambient cube. A pixel with the
    smoothed normal n reads E(n) = Σᵢ nᵢ² E(axisᵢ, sign nᵢ). Missing directions fall back to the
    neighbouring cell or the dominant axis.
  * *Benefit.* Smooth shading on voxel geometry with zero extra storage.
  * *Risk.* Bias on strongly non-axis surfaces; measured by B-L7.
* **N3 Factorized cache entry — COMBINATION.**
  * *Idea.* Store E_bounce (RGB9E5), sky visibility as a 4-coefficient L1 (u8×4) and sun visibility
    (u8) separately. Sky irradiance is computed at lookup from this frame's sky SH, and sun
    irradiance from this frame's sun colour.
  * *Benefit.* Time of day, cloud shadows, lightning flashes and weather fronts show up in the same
    frame. Only multi-bounce lags.
  * *Risk.* The L1 visibility × L1 sky product misses sharp sky features (a sunset gradient on one
    side): an acceptable error for diffuse light.
* **N4 Micro-visibility ratio — COMBINATION.**
  * *Idea.* E_px = E_tile_far × clamp(V_px / V_tile, 0, 1.25) + near-hit bounce. V_tile is
    recorded by the tile's own gather rays with the same near radius r_near as the pixel estimator
    V_px. On LOW, V_px is the corner-AO term, and V_tile is the mean of the same corner-AO term over
    the tile's exposed faces, computed during the tile update; both use one estimator. This transfers per-voxel contact shadowing onto a 10 cm cache without double-darkening.
  * *Risk.* Bias when the pixel's local geometry differs strongly from the tile average (a crack in a
    flat tile). It is bounded by the clamp and validated against the path tracer (B-L7).
* **N5 Popcount curvature for weathering, specular AA and puddles — COMBINATION.**
  * *Idea.* The solid count in the 3³/5³ neighbourhood of a voxel comes from popcounts on shifted
    64-bit masks. Above 50 % the spot is concave: dirt, moss, puddles. Below 50 % it is convex: edge
    wear, chipped highlights. The same count's gradient gives the smoothed normal, and its variance
    feeds Toksvig-style roughness boosting [M] against specular aliasing.
  * *Risk.* Noisy on 1-voxel features; use the 5³ window near the camera.
* **N6 Fracture freshness — NOVEL (not found in surveyed sources).**
  * *Idea.* The edit pipeline writes `exposed_at: u16` (frame/60, wrapping ~18 h) per 4³ cell into an
    attribute plane (01 §6.9) when faces first become exposed. Shading uses
    f = exp(−(now − exposed_at)/τ_material): fresh breaks look raw, lighter, rougher and dusty, then
    weather back toward the material's aged look (moss and dirt fade in).
  * *Benefit.* Destruction stays legible and the world reads as "persistent and evolving" at 2 B per
    surface cell.
  * *Risk.* Wrap-around handling, and save-game persistence of the plane.
* **N7 Emitter bricks as a two-level light hierarchy — COMBINATION.**
  * *Idea.* The maintain pass aggregates emissive exposed voxels per brick into {centroid, bbox, flux
    RGB}, plus per-chunk sums (light BVH à la Conty & Kulla [M], depth 2). RIS/ReSTIR samples a chunk
    by flux/d², then a brick, then a voxel face. Fire voxels feed temperature → blackbody colour (an
    analytic CIE fit [M]), so a burning building becomes thousands of shadowed lights at constant cost.
  * *Risk.* Strongly varying flux needs good candidate PDFs; bias when an emitter's bbox is near the
    shading point (fall back to uniform-in-bbox).
* **N8 GPU sun depth map with edit-driven partial re-trace — COMBINATION** (reference engine's CPU map,
  moved to the GPU).
  * *Idea.* A 2048² first-hit map seen from the sun is traced by `vx_trace` around the camera. Edits
    re-trace only the texels whose sun rays cross the edited AABB (a projected rectangle). Sun motion
    is handled by progressive re-trace with a dithered cross-fade, as in the reference.
  * *Uses.* Volumetric shadows (god rays), particles and water, and an optional LOW surface-shadow
    path. A top-down twin, the "rain map", masks rain, wetness and snow.
  * *Risk.* Resolution limits god-ray sharpness; acceptable for media.
* **N9 Cascade-matched LOD tracing for radiance cascades — NOVEL (to my knowledge).**
  * *Idea.* In a Split-RC-style HIGH-tier variant, interval n (length ∝ 4ⁿ) is traced on voxel LOD
    level ℓ_n = ⌊log₂(t_n·Δω_n / s₀)⌋, where t_n is the interval start, Δω_n the cascade's angular
    spacing and s₀ = 2.5 cm, so a voxel at that level is about as wide as the interval's cone.
    That is cone tracing with *discrete* occupancy, with no radiance mips. The clipmap levels of 02
    already exist.
  * *Risk.* OR-mip fattening over-occludes far intervals; majority mips leak. B-L9 measures the
    visibility error.
* **N10 Destruction-coupled media — COMBINATION.**
  * *Idea.* The simulation's dust and smoke (a density field at 10 cm, or particle counts per froxel)
    and fire smoke are injected into the froxel pass each frame. Explosions add short-lived local
    lights through N7. Debris occlusion for secondary rays uses a transient occupancy overlay: bodies
    are voxelized into a sparse 5–10 cm grid each frame (50k bodies × ~60 cells for a 20–40 cm body ≈
    3M atomic bit-ORs, ≈ 0.1–0.3 ms, *est.*, assuming 10–30 G atomics/s [M]). Secondary-ray cost then no longer grows with debris count; 02's per-ray entity lists do.
  * *Risk.* Overlay staleness for fast debris (one frame), and memory for very large debris fields.

---

## 6. Recommended design

### 6.1 Units, colour and precision

* **Units and working space.** Physical units throughout: radiance in cd/m², illuminance in lux, sun
  ≈ 100–120 klux at zenith, exposure in EV100. The working space is linear Rec.709 primaries;
  Rec.2020 is an option for HDR output.
* **Lighting buffers.** RGBA16F with *pre-exposure* (the previous frame's exposure is multiplied in
  before storage) to keep fp16 in range [M Frostbite].
* **Cache storage.** VSRC uses RGB9E5 for E_bounce; froxels use RGBA16F.
* **Determinism (presentation only).** Lighting is not simulation state. Captures and tests still need
  reproducible output, so all stochastic choices use (frame index, pixel/tile id) → a hash with no
  atomics-order dependence, and cache update order is sorted by (priority, Morton key).

### 6.2 Material system (no textures)

```text
MaterialId = u16 (0 = air), global table ≤ 65 535 entries, 32 B each, one GPU storage buffer:
  albedo_srgb  [u8;3]   albedo_var u8        // hue/value jitter amplitude per voxel
  roughness    u8       metallic   u8        // GGX α = r²
  f0_or_ior    u8       flags      u8        // smooth, foliage(porous), water, glass, emissive, mossable, rustable
  emission     [f16;3]  emission_temp_k u16  // or blackbody temperature (fire)
  translucency u8       porosity   u8        // leaves/snow wrap lighting; wetness darkening
  noise: { kind u8, scale_log2 i8, octaves u8, amp_albedo u8, amp_normal u8, amp_rough u8 }
  weathering:  { moss u8, dirt u8, edge_wear u8, rust u8, fresh_tint [u8;3], fresh_tau_log2 u8 }
```

* **Per-voxel variation.** `pcg3d(world_voxel_xyz ^ material_seed)` [S Jarzynski & Olano]. When a
  fragment breaks off, its local origin stores the world offset at fracture time, so the hash input
  stays the *original* world coordinate and a falling chunk keeps its look.
* **Sub-voxel detail** applies only where a voxel spans ≥ 4 px: triplanar gradient noise in world
  space, at most 2 octaves, perturbing albedo, roughness and the bump normal. Further away the
  per-voxel constant is enough, since TAA integrates the variation (02 N5).
* **Weathering.** Weights are evaluated at shading time from four inputs: up-facing (n_y), VSRC sky
  visibility, popcount curvature (N5) and freshness (N6). There is an optional slow simulation
  ("moss growth" as material conversion) for gameplay persistence.
* **Tooling.** `material_lint` checks plausible albedo (0.02–0.9 [M]), metal F0 ranges and energy
  conservation. Material tables are hot-reloaded as JSON, and a material sphere/voxel-swatch gallery
  is rendered headless to PNG for agents.

### 6.3 VSRC data structures

```text
per resident brick slot (parallel array, 4 B):  light_page: u32   // 0 = none, else page offset (16 B units)
page header (8 B): tile_mask: u48 (8 cells × 6 dirs)  | lod: u4 | size_class: u4 | gen_low: u8
page entries (popcount(tile_mask) × 16 B), rank-indexed:
  e_bounce   u32  RGB9E5, cosine-weighted incident irradiance from surfaces (pre-exposed)
  sky_vis    u32  L1 visibility of the sky: 4 × u8 (DC + 3 linear)
  sun_vis    u8   time-filtered sun visibility over the tile
  v_near     u8   fraction of gather rays unoccluded within r_near (for N4)
  n_samples  u8   saturating; drives hysteresis
  flags      u8   requested | dirty | rank(2b) | porous
  last_used  u16  frame index
  reserved   u16  (HIGH: +16 B RGB L1 for rough-specular directionality)
```

* **Allocation and eviction.** Pages come from size classes 4/8/16/32/48 entries in a fixed pool.
  Eviction is LRU by `last_used`. Tile masks come from 02's P1 maintain pass (exposed mask → per-cell
  direction bits).
* **On edit.** The page is re-packed into the right size class. Surviving tiles keep their entries;
  new tiles are seeded from neighbouring tiles of the same direction (or from the sky-visibility
  estimate) and flagged `dirty`.
* **Air probes** (for media, particles and moving bodies). A 3-level clipmap of 16 × 8 × 16 probes at
  1/2/4 m: L1 RGB fp16 (24 B) plus validity. Probes inside solids are detected with one occupancy test
  and nudged to the nearest air voxel through the masks. Each update traces 16 rays that read the
  VSRC at their hits.

### 6.4 Frame graph (lighting passes slot into 02 §6.3 between P4 resolve and P6 TAAU)

| pass | work | inputs → outputs |
|---|---|---|
| A0 atmo | transmittance/MS LUT (on parameter change), sky-view, AP froxels, sky SH (L1), cloud weather map advect, cloud shadow map | weather state → LUTs |
| A1 sun map | partial re-trace of sun depth map + rain map (dirty rects, progressive on sun motion) | edits, sun → maps |
| L1 maintain | VSRC page (re)alloc from P1 tile-mask deltas; emitter-brick aggregation (N7); debris overlay voxelization (N10); light grid build (chunk-level lists) | 02 P1 deltas → pages, emitters |
| L2 shadows | sun ray per pixel (LOW half-res checkerboard), cone jitter, temporal + 1 à-trous | VB → sun vis |
| L3 direct | local lights: clustered (LOW) / RIS-temporal (MID) / ReSTIR DI (HIGH) | emitters, light grid → direct |
| L4 VSRC update | prioritized tile batch (new > dirty > visible-old > LRU), K gather rays + 1 sun ray per tile; hit shading = emission + albedo(voxel)/π × (E(hit tile) recomposed with current sun/sky); hysteresis α from n_samples, forced low near edits | pages → pages |
| L5 indirect | per-pixel: tile bilinear in face plane + ambient-cube blend (N2) + micro-vis ratio (N4); MID/HIGH: final gather rays reading VSRC at hit + ReSTIR resampling | VB, pages → indirect |
| L6 specular | roughness < 0.6: GGX VNDF ray (half res LOW/MID), hit shaded from VSRC; ≥ 0.6: from tile directionality; water: reflect + refract with Beer–Lambert | → specular |
| L7 media | froxel inject (height fog layers, local volumes, sim dust/smoke, rain), light (sun × sun map × cloud shadow, air-probe ambient, clustered lights), temporal reprojection, integrate | → froxel volume |
| L8 clouds | Nubis-style march, 1/16 px per frame, quarter res, temporal reconstruction | → cloud buffer |
| L9 composite | surface lighting + sky (miss pixels) + clouds + AP + froxels | → HDR |
| — | 02 P6 TAAU (destruction-aware) | |
| L10 post | histogram exposure (asymmetric adaptation), Jimenez bloom, AgX (log2 sigmoid + inset/outset matrices) with parametric grade, vignette | → display |
| L11 stats | timestamps, ray counters, VSRC occupancy/evictions/latency histogram → JSON | |

**Hit shading rule (used by every secondary ray).**

    L_o = emission + (albedo_voxel/π) · [ E_sun · cosθ_s · sun_vis_tile
          + sky_irradiance(sky_vis_L1, skySH_now) + e_bounce ]

There is no extra shadow ray at hits. This is what makes VSRC both a cache and a path-termination
cache.

**Rays that hit nothing** return sky-view LUT radiance × cloud transmittance. Far terrain (beyond the
traced range) uses a sky-visibility estimate from the rain/height map.

### 6.5 Destruction handling (the key scenario)

1. 02 P1 emits per-edit `{aabb, bricks_changed, gen}`. L1 re-packs the affected pages and seeds new
   tiles. Tiles within r_edit + 1 m get `dirty` and α = 0.5 for 4 frames. This is the localized
   version of Majercik 2021's heuristic, which its authors propose as an improvement [R].
2. Work per frame is capped: LOW ≤ 4k new or dirty tiles, MID ≤ 12k, HIGH ≤ 40k. Excess waits FIFO by
   distance to camera. A 3 m blast (≤ 17k tiles [X]) therefore converges its first bounce within
   1–5 frames, and frame time stays flat.
3. Direct light needs no cache: sun rays, emitters and froxel shadows react the same frame. A hole in
   a roof lets sunlight in at once, and the bounce fills in over a few frames, which is also how
   eyes perceive it.
4. Dust plumes and smoke from the simulation enter froxels the same frame (N10). Fire voxels become
   emitters (N7).
5. 02's TAAU generation check (02 N3) rejects lighting history on changed bricks. The lighting
   history uses the same (slot, gen) test, so there is no ghost light on removed geometry.

### 6.6 Tier presets (initial; tuned by B-L6)

* **LOW** (GTX 1060 / RX 580 / iGPU, 720p internal):
  - VSRC 2¹⁹ pool, 8 rays per tile, about 12k tiles per frame;
  - corner-AO micro-visibility;
  - half-res sun rays;
  - clustered lights, ≤ 4 shadowed per screen tile;
  - half-res glossy rays only for water, wet surfaces and metal;
  - froxels 128 × 72 × 64;
  - clouds at quarter res, 1/16 of pixels per frame.

  iGPUs at 540p drop glossy rays and the cloud detail noise.
* **MID** (RTX 3060/4060, 1080p internal):
  - VSRC 2²⁰ pool, 12 rays per tile;
  - ¼ short (≤ 0.5 m) micro-visibility ray per pixel, temporally accumulated;
  - half-res ReSTIR-GI-style final gather into VSRC;
  - RIS/temporal DI;
  - froxels 160 × 90 × 96.
* **HIGH** (RTX 4090/5090, 1440p→4K):
  - VSRC 2²¹ pool with RGB L1;
  - full-res ReSTIR GI and ReSTIR DI;
  - full-res glossy rays;
  - froxels 240 × 135 × 128;
  - optional Split RC with N9 (if B-L6 wins);
  - optional hardware RT for incoherent rays (02 B10).
* **CINEMATIC** (HIGH; MID at 30 fps):
  - path tracer: next-event estimation (NEE) through ReSTIR DI, Russian roulette, ≤ 4 bounces;
  - from the 2nd bounce, a path terminates into the VSRC when the path footprint exceeds the tile
    size (the SHaRC rule [R]);
  - à-trous/SVGF-class denoise;
  - "photo mode" accumulates while static. The same code is the **reference renderer** for tests.

### 6.7 Interfaces (Rust sketch)

```rust
pub struct LightingConfig { pub tier: Tier, pub vsrc: VsrcCfg, pub shadows: ShadowCfg, pub gi: GiMode,
    pub reflections: ReflCfg, pub media: MediaCfg, pub clouds: CloudCfg, pub post: PostCfg } // JSON, hot-reload
pub struct LightingFrameInput<'a> {
    pub camera: &'a Camera, pub sun: SunState, pub atmosphere: &'a AtmosphereParams,
    pub weather: &'a WeatherState,                    // deterministic sim output: coverage, rain, wind, lightning
    pub analytic_lights: &'a [Light],                 // spells, torches, explosion flashes
    pub edits: &'a [EditRegion],                      // from 02 P1: aabb, gen, bricks touched
    pub media: &'a [MediaInjection],                  // dust/smoke density bricks or particle splats (sim)
    pub frame: u64,
}
pub trait LightingDebug {                              // headless, async readback, JSON-serializable
    fn irradiance_at(&self, p: WorldPos, n: Vec3) -> Rgb;   // for leak/latency tests
    fn stats(&self) -> LightingStats;                       // per-pass ms, rays by kind, tiles live/evicted,
}                                                           // queue length, convergence latency histogram
pub fn gameplay_light_level(world: &VoxelWorldCpu, p: WorldPos, lights: &[Light], sun: SunState) -> f32;
// CPU, deterministic: 1 sun ray + 16 fixed sky rays + per-light ray, vx_trace_cpu; ~20 rays/query
```

* **Consumes** from 01/02: `vx_trace` (closest/any hit, `t_max`, cone→LOD), VB {slot, voxel, face,
  gen}, exposed masks and tile-mask deltas, brick generations, attribute planes (wetness,
  temperature, `exposed_at`), and dynamic-body lists (debris overlay).
* **Consumes** from simulation: emissive voxels and temperatures, smoke/dust density, the weather
  state.
* **Provides:** HDR lit colour, a lighting history with a gen-validated mask, `LightingStats` JSON,
  debug views (albedo, normals, tiles, sun vis, V_near, emitters, step heatmaps), and
  `gameplay_light_level`.

---

## 7. Proposed benchmark experiments

### 7.1 Already run

* **Location:** `/tmp/claude-0/s/285910156668/scratchpad/proto-lighting/gi_bench/`. This is not
  durable; port it to `benches/` before citing results in `docs/benchmarks/`.
* **Machine and toolchain:** 4-core Xeon (AVX-512), 15 GB RAM, rustc 1.97.0, 2026-12-15.
* **Commands:**
  * `cargo build --release && ./target/release/gi_bench terrain` (→ `out_terrain.jsonl`)
  * `./target/release/gi_bench rubble forest city` (→ `out_rest.jsonl`)
  * `STATS_ONLY=1 ./target/release/gi_bench terrain city rubble forest` (→ `out_dirs.jsonl`)

  The merged output is `results_all.jsonl`.
* **Caveats.** Step counts are deterministic; CPU rates vary between runs. Scenes are synthetic. The
  face sampling is uniform over exposed faces, which approximates a world-space cache update, not a
  screen-weighted distribution.

### 7.2 Proposed

| id | question | method | runnable here |
|---|---|---|---|
| B-L1 | Surface/tile statistics and ray steps on *real* worldgen and LOD levels | extend `gi_bench` onto 01's scenes and clipmap levels; add p50/p99/p99.9 steps and warp-max (32-lane groups) | cpu |
| B-L2 | Ground truth | CPU reference path tracer on `vx_trace_cpu` + CPU port of Hillaire sky; 320 × 180, 256–4096 spp, golden EXRs per scene | cpu |
| B-L3 | GPU VSRC ≡ CPU VSRC | identical update order/seeds; per-tile irradiance within 1e-3 relative after N frames | lavapipe-correctness-only |
| B-L4 | Leak suite | sealed rooms with walls of 1/2/8 voxels, sun outside; interior/exterior irradiance ratio for VSRC, DDGI (0.5/1/2 m), flood fill, VCT-on-brick-mips, all emulated on CPU; pass if < 1e-3 | cpu |
| B-L5 | Destruction response | scripted hole opening / roof collapse / 1–100 blasts per second: frames to 90 % convergence vs path-traced reference, rays per frame, queue length, p99 frame ms | cpu (counts, convergence); needs-real-gpu (ms) |
| B-L6 | GI per tier | VSRC-only vs VSRC + final gather vs ReSTIR GI vs DDGI vs Split RC (+N9) on terrain/forest/city/rubble/cave paths; GPU timestamps p50/p99; FLIP against B-L2 | needs-real-gpu |
| B-L7 | Image quality of approximations | N2 ambient cube, N4 micro-vis ratio, N3 L1 sky factorization vs path-traced reference; FLIP, temporal flicker metric under motion | lavapipe-correctness-only (quality valid, timing not) |
| B-L8 | Shadows | per-pixel rays (full/half res) vs sun depth map + edge rays; ms, edge error vs reference, sun-motion artefacts | needs-real-gpu (errors on lavapipe) |
| B-L9 | Cascade-matched LOD tracing (N9) and cone LOD switching | visibility error vs full-res trace and step reduction per interval length, OR vs majority mips | cpu |
| B-L10 | Media | froxel resolution × quality vs ms; sun-map vs per-froxel ray shadowing; dust injection cost at 10k–1M particles | needs-real-gpu (correctness on lavapipe) |
| B-L11 | Atmosphere correctness | LUT sky vs brute-force spectral/RGB path-traced atmosphere (CPU) at sun elevations −6°…90°; max ΔE | cpu + lavapipe |
| B-L12 | Tonemapper | AgX implementation vs EaryChow OCIO config sample values (from GitHub); monotonicity, hue-preservation sweep | cpu |
| B-L13 | Procedural material cost/quality | hash quality (avalanche, χ²), noise ALU per pixel, near-field triplanar cost; GPU ms needs a GPU | cpu (quality) / needs-real-gpu (ms) |
| B-L14 | Debris overlay (N10) vs per-ray entity lists | 100 → 50k bodies; secondary-ray ms and overlay build ms | needs-real-gpu |
| B-L15 | Gameplay light query | determinism across runs/threads (bit-exact), µs per query, agreement with path-traced luminance (rank correlation) | cpu |

---

## 8. Risks and open questions

1. **All GPU ms figures are estimates.** They scale NAADF and Nubis by lane throughput (§4.4). LOW
   may lose 2× to bandwidth and divergence (worst-lane tails of 500–1000 steps [X]). Fallbacks:
   larger step caps that terminate into the cache, half-res GI resolve, fewer froxel slices.
2. **VSRC coverage misses.** A ray can hit a tile that is not yet allocated. The fallback is
   sky-visibility × sky SH from the rain/height map plus the neighbour average, and the miss queues an
   allocation request. GI-1.0's limitation (feedback only from previously visible surfaces) [R] is
   avoided because ray hits request tiles. kajiya's rank rule [R] prevents outside tiles from causing
   inside leaks.
3. **Foliage and porous media.** These hold 9k tiles/m² [X]. Brick-level tiles plus a
   translucency/density model at distance need art-quality validation.
4. **Temporal lag of bounce light.** Explosions and lightning are handled as direct light. The bounce
   lags by 1–5 frames, which may read as "light pumping" in fast fire. Tune hysteresis per tile luma
   change, as in DDGI 2021 [R].
5. **The Elden-Ring look is mostly art direction.** A physically based atmosphere can look "too
   clean". Per-biome atmosphere and fog overrides and grading parameters are authored *data*, which is
   allowed: they are not textures. Whether agents can tune them without a human eye is open, so plan
   human review passes, as for audio.
6. **Radiance cascades are moving fast.** Split RC is a July 2026 preprint [R]. Re-evaluate before
   locking in the HIGH tier.
7. **Transparency interplay** (water volumes, glass, smoke, clouds and froxels): ordering and the
   per-pixel cost of refraction rays are not budgeted beyond water.
8. **Gameplay light** must never read GPU data. Do designers accept the CPU estimator's mismatch with
   what is rendered? B-L15 measures it.
9. **Open:** RGB9E5 vs R11G11B10 for e_bounce; whether HIGH benefits from hardware RT for incoherent
   rays (02 B10); HDR10 output path; caustics under water (not planned); lightning lighting clouds
   from inside.

---

## 9. References

Tag after each entry: **R** = read (fully or the cited sections), **S** = snippet/abstract/README
excerpt only, **M** = recalled from memory, unverified here.

1. Reference engine, github.com/yoshie3000/voxel-engine: `shaders/common.glsl`, `trace.frag`,
   `post.frag`, `painted_post.frag`, `src/world/Lighting.cpp`, `SunShadow.h`, `Materials.h`,
   `docs/ARCHITECTURE.md`, `docs/WEATHER.md`. https://github.com/yoshie3000/voxel-engine — **R**
2. Freeman, Sannikov, Pitt-Francis. Split Radiance Cascades, arXiv 2607.20384 (2026). https://arxiv.org/abs/2607.20384 — **R**
3. Osborne, Sannikov. Radiance Cascades (multidimensional radiative transfer), arXiv 2408.14425. https://arxiv.org/abs/2408.14425 — **R** (skimmed)
4. Sannikov. Radiance Cascades paper. https://github.com/Raikiri/RadianceCascadesPaper — **S**
5. Freeman et al. Holographic Radiance Cascades, arXiv 2505.02041. https://arxiv.org/abs/2505.02041 — **S**
6. Boissé et al. GI-1.0, arXiv 2310.19855. https://arxiv.org/abs/2310.19855 — **R**
7. Majercik et al. Scaling Probe-Based Real-Time Dynamic GI for Production, arXiv 2009.10796 / JCGT 2021. https://arxiv.org/abs/2009.10796 — **R**
8. Majercik et al. Dynamic Diffuse Global Illumination with Ray-Traced Irradiance Fields, JCGT 2019. https://research.nvidia.com/publication/2019-05_dynamic-diffuse-global-illumination-ray-traced-irradiance-fields — **S**
9. Bitterli et al. Spatiotemporal reservoir resampling (ReSTIR), SIGGRAPH 2020. https://research.nvidia.com/sites/default/files/pubs/2020-07_Spatiotemporal-reservoir-resampling/ReSTIR.pdf — **R**
10. Ouyang et al. ReSTIR GI, HPG 2021. https://research.nvidia.com/publication/2021-06_restir-gi-path-resampling-real-time-path-tracing — **S**
11. Crassin et al. Interactive Indirect Illumination Using Voxel Cone Tracing, PG 2011. https://research.nvidia.com/sites/default/files/publications/GIVoxels-pg2011-authors.pdf — **R**
12. Schied et al. SVGF, HPG 2017. https://research.nvidia.com/publication/2017-07_spatiotemporal-variance-guided-filtering-real-time-reconstruction-path-traced — **R** (abstract page)
13. NVIDIA NRD (ReBLUR/ReLAX/SIGMA) README. https://github.com/NVIDIA-RTX/NRD — **R**
14. NVIDIA SHaRC integration guide. https://github.com/NVIDIA-RTX/SHARC/blob/main/docs/Integration.md — **R**
15. Stachowiak. kajiya GI overview. https://github.com/EmbarkStudios/kajiya/blob/main/docs/gi-overview.md — **R**
16. Therrien et al. Screen Space Indirect Lighting with Visibility Bitmask, arXiv 2301.11376. https://arxiv.org/abs/2301.11376 — **R** (skimmed)
17. Wright, Narkowicz, Kelly. Lumen, SIGGRAPH 2022 Advances. https://advances.realtimerendering.com/s2022/SIGGRAPH2022-Advances-Lumen-Wright%20et%20al.pdf — **S**
18. Epic. Lumen performance guide (8 ms / 4 ms budgets). https://dev.epicgames.com/documentation/unreal-engine/lumen-performance-guide-for-unreal-engine — **S**
19. Halén et al. GIBS (surfels), SIGGRAPH 2021. https://www.ea.com/seed/news/siggraph21-global-illumination-surfels ; Apers 2024: https://advances.realtimerendering.com/s2024/content/EA-GIBS2/Apers_Advances-s2024_Shipping-Dynamic-GI.pdf — **S**
20. Tatzgern et al. Radiance Caching with On-Surface Caches, PACMCGIT 7(3) 2024. https://doi.org/10.1145/3675382 ; slides https://highperformancegraphics.org/slides24/hpg24_oscgi.pdf — **S**
21. Ulschmid et al. NAADF, CGF/EG 2026. https://diglib.eg.org/handle/10.1111/cgf70413 — **S** here (read by report 02)
22. AMD FidelityFX Brixelizer GI. https://gpuopen.com/fidelityfx-brixelizer/ — **S**
23. Teardown frame teardown (Wittens). https://acko.net/blog/teardown-frame-teardown/ ; Montoya breakdown https://juandiegomontoya.github.io/teardown_breakdown.html — **S**
24. The Tomorrow Children voxel cone tracing (via thesis). https://cgvr.informatik.uni-bremen.de/theses/finishedtheses/VoxelConeTracing/TheTechnologyOfTomorrowsChildrenFinal.pdf — **S**
25. Hillaire. A Scalable and Production Ready Sky and Atmosphere Rendering Technique, EGSR 2020. https://diglib.eg.org/handle/10.1111/cgf14050 — **S**; code https://github.com/sebh/UnrealEngineSkyAtmosphere — **R** (README, `Game.cpp` LUT sizes)
26. AirGuanZ AtmosphereRenderer (GTX 1060 timings). https://github.com/AirGuanZ/AtmosphereRenderer — **R**
27. Schneider, Vos. Real-time Volumetric Cloudscapes of Horizon Zero Dawn, SIGGRAPH 2015. https://www.advances.realtimerendering.com/s2015/The%20Real-time%20Volumetric%20Cloudscapes%20of%20Horizon%20-%20Zero%20Dawn%20-%20ARTR.pdf ; Nubis Evolved 2022, Nubis³ 2023 https://www.guerrilla-games.com/read/nubis-cubed — **S**
28. Hillaire. Physically Based Sky, Atmosphere and Cloud Rendering in Frostbite, 2016. https://media.contentapi.ea.com/content/dam/eacom/frostbite/files/s2016_pbs_frostbite_sky_clouds.pdf — **S**
29. Wronski. Volumetric Fog, SIGGRAPH 2014. https://www.advances.realtimerendering.com/s2014/wronski/bwronski_volumetric_fog_siggraph2014.pdf — **S**
30. Hillaire. Physically-based & Unified Volumetric Rendering in Frostbite, SIGGRAPH 2015. https://www.ea.com/news/physically-based-unified-volumetric-rendering-in-frostbite — **S**
31. AgX (EaryChow config, Blender 4.0 default). https://github.com/EaryChow/AgX — **R**; Blender 4.0 notes https://wiki.blender.org/release_notes/4.0/color_management/ — **S**
32. Jarzynski, Olano. Hash Functions for GPU Rendering, JCGT 9(3) 2020. https://www.jcgt.org/published/0009/03/02/paper.pdf — **S**
33. Elden Ring 1.09 RT update (shadows and AO only). https://www.pcgamer.com/elden-ring-just-got-ray-tracing-but-you-might-not-want-to-use-it ; https://www.dsogaming.com/?p=170243 — **S**
34. Binder, Fricke, Keller. Massively Parallel Path Space Filtering, arXiv 1902.05942. https://arxiv.org/abs/1902.05942 — **S** (via citation)
35. Müller et al. Real-time Neural Radiance Caching, arXiv 2106.12372. https://arxiv.org/abs/2106.12372 — **S**
36. Kaplanyan, Dachsbacher. Cascaded Light Propagation Volumes, I3D 2010 — **M**
37. Karis. High Quality Temporal Supersampling, SIGGRAPH 2014 — **M**
38. Jimenez. Next Generation Post Processing in Call of Duty: Advanced Warfare, SIGGRAPH 2014 — **M**
39. Lagarde, de Rousiers. Moving Frostbite to PBR, SIGGRAPH 2014 — **M**
40. Conty, Kulla. Importance Sampling of Many Lights with Adaptive Tree Splitting, 2018 — **M**
41. Lin et al. Generalized Resampled Importance Sampling (ReSTIR PT), SIGGRAPH 2022. https://graphics.cs.utah.edu/research/projects/gris/sig22_GRIS.pdf — **S**
42. Heitz et al. 2019 blue-noise error distribution; Wolfe et al. 2022 spatiotemporal blue noise — **M**
43. Bruneton, Neyret. Precomputed Atmospheric Scattering, 2008 — **M**
44. Wyman, Sloan, Shirley. Simple Analytic Approximations to the CIE XYZ Color Matching Functions, JCGT 2013 — **M**
45. Report 02 (this repo): `docs/research/02-rendering-gpu.md`; Report 01: `docs/research/01-voxel-representation.md` — **R**
