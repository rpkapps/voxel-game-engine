# 02 — Rendering architecture and GPU optimization

Status: research report (phase 1). Author: rendering/GPU research agent. Date: 2026-12-15.
Repo commit at time of writing: `f1cf49a`. Scope: primary visibility, overall frame architecture,
microscopic-voxel LOD/anti-aliasing, smooth surfaces, destruction-time GPU updates, graphics API and
shader language. Lighting/GI internals, physics, audio and world storage belong to other reports;
this one only defines the interfaces it needs from them.

Evidence tags used throughout:
**[X]** measured in this session on this machine (command recorded in §7.1);
**[R]** source read (full text or the relevant sections);
**[S]** only an abstract, README excerpt or search snippet was seen;
**[M]** recalled from memory, not re-verified here. Estimates are marked *est.* with their derivation.

---

## 1. Summary and recommendation

**Recommendation: a trace-first, single-representation renderer.** Primary visibility *and* all
secondary rays are computed by compute-shader ray traversal of one GPU-resident, shallow, wide,
sparse voxel hierarchy (sector 32³ → brick 8³ → 2³ cells → voxels), with nested axis-aligned
distance fields (AADF) in empty entries, 64-bit occupancy masks inside bricks, a per-pixel-footprint
LOD switch onto coarser clipmap levels, and a visibility buffer (VB) feeding a deferred resolve and
a destruction-aware temporal upscaler (TAAU). Hardware rasterization is used only where it is
clearly cheaper: oriented-box proxies of *dynamic* voxel bodies (rasterize the box, ray-march the
body's own volume per pixel, Teardown-style), particles and UI. Hardware ray tracing is an optional
HIGH-tier accelerator for incoherent secondary rays, to be adopted only if benchmark B10 shows a win.
No triangle meshes of the static world are built.

Why (short form; numbers in §4):
1. **At cm scale the mesh is as complex as the voxels.** My binary greedy-meshing prototype [X]
   merges rough 2.5 cm terrain only 1.25–1.54×, grass 2.6×, damaged walls 1.75×; it yields
   2.5k–5k quads per m² of footprint, and the quads take about as many bytes as the sparse voxel
   bricks they came from (rough terrain 47 KB vs 48 KB per 62³ chunk). Raster cost then scales with
   world complexity, and destruction *raises* it. Traversal cost scales with pixels; in my traversal
   prototype a rubble field was *cheaper* per ray (17.8 steps) than open grassland (24.6 steps) [X].
2. **The traceable structure is needed anyway** for shadows, GI, reflections, optional path tracing,
   physics/audio queries. Raster primary would mean two GPU representations, two edit paths, and
   about twice the memory.
3. **Empty-space skipping works at this scale.** Over an 8.6·10⁹-logical-voxel terrain the mean cost
   falls from 122–203 steps/ray (plain brick DDA) to 18–28 (AADF + in-brick masks), with bit-exact
   identical hits [X]. NAADF reports 5.9–7.0 Grays/s primary on an RTX 3090 Ti, and 2.8 Grays/s on a
   2·10¹² voxel scene [R]. That is ~0.5–1.3 ms for a 1440p frame on that card, and *est.* 2.7–7 ms at
   1080p on a GTX 1060 (§4.4).
4. **Edits are cheap and local.** An edit uploads O(changed bricks), about 0.2–0.6 KB each, and resets
   distance fields nearby. There is no re-meshing, no LOD-seam work and no BLAS rebuild. Bulk edits run
   as deterministic GPU edit operators, so the bytes uploaded do not depend on edit volume (§5, N2).

**API: `wgpu` (pinned major, currently 31.0.1) with WGSL compiled in-process by `naga`.**
Required: compute, indirect dispatch/draw, timestamps. Optional per tier: subgroups, 64-bit atomics,
binding arrays, and ray query. Raw `ash` stays as a documented escape hatch, reached through `as_hal`
and SPIR-V passthrough. A GPU-driven frame records ~20–40 commands, so wgpu's per-call CPU cost
does not matter. Its safety, its Metal/DX12 backends and its readable validation under lavapipe
matter much more for AI-driven development. Clean release build measured here: wgpu 41–42 s with 83
crates, against ash+naga 26 s with 40 crates [X]. That is a one-off difference of about 15 s.
Incremental rebuilds of the leaf crate take 0.15–0.27 s for both [X].

---

## 2. Requirements derived from the goals

**Pixel footprint.** Angular pixel size θ = 2·tan(FOV/2)/H. For a 60° vertical FOV:
1080p 1.069 mrad, 1440p 0.802 mrad, 2160p 0.535 mrad. A voxel of size s covers one pixel at
d = s/θ:

| voxel / cell | 1080p | 1440p | 2160p |
|---|---|---|---|
| 1 cm voxel | 9.4 m | 12.5 m | 18.7 m |
| 2.5 cm voxel | 23.4 m | 31.2 m | 46.8 m |
| 20 cm brick (8³ of 2.5 cm) | 187 m | 249 m | 374 m |
| 1.6 m cell | 1.5 km | 2.0 km | 3.0 km |

Consequences: (R1) beyond ~23–47 m most voxels are sub-pixel, so primary rays must stop at a
footprint-matched LOD and appearance must be *prefiltered or temporally integrated*. Sub-pixel
voxels are the cause of the reference engine's admitted shimmer beyond 30 m [R]. (R2) Within ~5 m a
2.5 cm voxel spans ≥ 5 px (≈ 12 px at 2 m, 1080p), so blockiness is plainly visible and smooth
surfaces need near-field geometric or shading treatment. (R3) "Billions of logical voxels" falls out of
the geometry: a 64 × 32 × 64 m full-resolution window at 2.5 cm is already 8.4·10⁹ voxel cells.

**Frame budgets (proposed for `ACCEPTANCE.md`).** Primary visibility ≤ 20 % of the frame:
LOW (GTX 1060 / RX 580 / iGPU, 1080p output at 60 Hz): ≤ 3 ms at 720p–900p internal;
MID (RTX 3060/4060, 1440p at 60–120 Hz): ≤ 2.5 ms; HIGH (RTX 4090/5090, 4K at 120 Hz): ≤ 2 ms.
**Destruction:** frame-time p99 ≤ 1.25 × median while scripted extreme destruction runs. Local edits
(≤ 4k bricks) become visible within 2 frames. Bulk edits (a field cut, a building collapse) converge
progressively within ≤ 0.5 s and never show holes or stale geometry. **Memory:** world GPU data
≤ 1.5 GB on LOW (4–6 GB VRAM), ≤ 4 GB on MID, ≤ 12 GB on HIGH. **Platform:** the LOW tier has no
hardware RT and no mesh shaders (Pascal/Polaris [M]), so the baseline path must be plain compute.
**AI-native:** the renderer must be headless-testable on lavapipe and emit per-pass GPU timestamps,
counters and budgets as JSON. Every optimized kernel needs a CPU reference implementation that
returns bit-identical hits (AGENTS.md rule 3).

---

## 3. Survey of approaches

### 3.1 The reference engine (yoshie3000/voxel-engine) and the video

Code read [R]: `shaders/common.glsl`, `shaders/trace.frag`, `docs/ARCHITECTURE.md`, `README.md`,
`src/render/Renderer.cpp` (upload path), `src/world/SunShadow.cpp`, `src/world/VoxelWorld.h`.

* **Structure.** Coarse 64³ cell (`u32`), then a page of 8³ brick entries, then 8³ bricks of one
  byte per voxel. Each brick also has a 64-bit mask of 4³ two-voxel cells and optional "fine bricks"
  of 16³ occupancy *bits* at 1.25 cm. Geometry resolution is therefore decoupled from material
  resolution, an idea worth keeping. Empty entries hold a Chebyshev distance (1..8) plus a
  horizontal "layer" distance. Pools are fixed-size, the default 400k bricks
  (`VoxelWorld::init`) ≈ 205 MB, so at most 2·10⁸ full-detail voxels are resident.
* **Traversal.** One full-screen *fragment* shader, chosen because macOS caps OpenGL at 4.1.
  It reads texture buffers and branches over up to four brick buffers. Limits: ≤ 220 outer
  iterations, ≤ 10 cell steps and ≤ 4 voxel steps per cell. Beyond `uFarCells` (≈ footprint) a ray
  stops at the 2-voxel cell. Wind sway is done inside the traversal.
* **Shading.** A palette of 256 materials with hash-based per-voxel variation. Corner AO samples 8
  neighbours. A CPU-baked sun "first-hit distance" map (~2.5·10⁸ voxel steps per bake [R], so the
  sun moves in steps) is backed by real rays at shadow edges. The 40 cm light volume is flood-filled
  on the CPU and recomputed on a worker after destruction. Up to 8 unshadowed dynamic lights.
  There is no AA, no TAA and no mips.
* **Edits.** `syncWorldEdits` coalesces dirty bricks into `glBufferSubData` runs. A source comment
  notes each call costs "about 25 microseconds on the M4 whatever its size" [R]. So upload *call
  count*, not bytes, is the spike source to design against.
* **Video claims** [R, page metadata]: "almost 9 billion cubes, each one 2.5 cm", at least 60 fps on
  an RTX 4070 with a 3440 × 1440 monitor. Driving a tractor into the field dropped it to 20 fps,
  and "when I cut the whole field at once, it fell to 2"; per the description the AI then found and
  fixed the cause. The repo README says the 1440p/60 target was "not measured on real hardware" [R].
  The repo is a later fantasy-RPG snapshot (island bounding box 94208 × 5760 × 94208 = 5.1·10¹³
  cells, paged in three tiers). The "9 billion" therefore counts world content across LOD tiers, not
  resident full-detail voxels. Lesson: the architecture's weak point is *edit spikes*, not steady-state
  tracing. The design below makes bulk edits budgeted and GPU-side.

### 3.2 (a) Per-pixel ray traversal in compute

* **DDA** (Amanatides & Woo 1987) [M] is the base step. Grids alone waste steps in empty space.
* **ESVO** (Laine & Karras 2010, tech report) [R]: octree with 64-bit child descriptors, contours,
  and *beam optimization* (a coarse per-8×8 pre-pass that gives conservative start depths). Their
  Table 4 (GTX 285) shows beams adding +1.8 % (HAIRBALL, 1024×768: 27.9 → 28.4 Mrays/s) up to
  +40 % (SIBENIK-D, 2048×1536: 43.6 → 60.9). The gain grows with resolution and coherence.
* **SVDAG / HashDAG / GPU DAG editing.** Kämpe et al. 2013 [M] shows extreme compression. HashDAG
  (Careil et al. 2020) [S] makes DAGs editable, but the editing runs on the CPU at "interactive"
  rates. Molenaar & Eisemann (PG 2024) [S] move editing to GPU hash tables. Pointer chasing and
  deduplication make edits and attributes awkward for a destruction-first engine.
* **Hybrid voxel formats** (arXiv 2410.14128) [R]: across 40 formats the Pareto front has raw or
  distance-field grids on the upper levels and SVO/SVDAG on the lower ones. "R(N³) G(M)" is
  recommended, transformations give up to 2.1× speed and 4.7× size, and grids that are too fine
  near the top hurt sparse scenes.
* **Aokana** (PACMCGIT 2025) [R]: shallow SVDAG chunks with LOD streaming (about 5 % of scene data in
  VRAM). The GPU pipeline does chunk frustum culling, tile–chunk pair generation with Hi-Z, DAG ray
  marching per pair, and writes a 64-bit VB through `InterlockedMax` (24-bit depth | 3-bit normal |
  13-bit chunk | 24-bit voxel). It re-tests culled tiles against the current frame's Hi-Z. Results:
  "an average of 6 milliseconds" at the 10-billion-voxel scale on an RTX 3060 Ti, and 2–4× faster
  than HashDAG above 32K resolution. It does **not** support runtime modification.
* **NAADF** (Ulschmid et al., CGF/EG 2026) [R], the closest prior art to this recommendation:
  * *Structure.* Chunk → 4³ blocks → 4³ voxels; every level is a 32-bit entry with a 2-bit state.
    Empty entries store an AADF: 6 directions × 5 bits (chunks) or × 2 bits (blocks, voxels).
    Uniform entries store a 15-bit type, mixed entries a child pointer. Mixed blocks are hash-deduplicated.
  * *Speed* (RTX 3090 Ti, 2160p, Table 1). Primary rays: 7029 / 5924 Mrays/s on San Miguel / Oasis
    with AADF, 4459 / 3485 with an SDF, 2254 / 1349 with no DF. Octree 1076 / 828, SVDAG 1074 / 822.
    Secondary rays: 2105 / 2821. On a 2·10¹² voxel scene: 2765 primary, 817 secondary.
  * *Memory and build.* 75 MB vs SVDAG 38.5 MB. The dense chunk grid alone costs 2.1 GB at the
    2-tera scale. AADF construction runs on the GPU (6–7 ms; 1.97 s at the 2-tera scale).
  * *Edits.* Flood-fill reset of AADFs within 63³ chunks of a change. Dynamic entities via per-chunk
    entity lists cost ~10 %.
  * *TAA and GI.* "Long-term memory" TAA over 32 frames costs 1.42 ms and 973 MB at 1440p; the
    complete GI frame is 12.8 ms vs 27.4 ms for the baseline.
* **Sparse 64-trees** (dubiousconst282 blog, 2024) [S]: 4³-ary nodes with a 64-bit mask and
  popcount-compacted children. Claims ~0.19 B/voxel and roughly a third of octree memory. Not
  fetched, because the host is blocked here.
* **Teardown** [S: acko.net frame teardown, J. D. Montoya breakdown, SE-Daily interview]: each
  object is a 3D texture of 1 byte per voxel. The renderer rasterizes the object's OBB and traces
  inside it into a G-buffer. A world-space volume (1252 × 128 × 1252 in the analysed level) serves
  all post-G-buffer rays: AO, soft shadows, specular occlusion, no GI. **Voxagon's new engine**
  [S: 2024 year summary] switches to "hardware ray tracing through intersection shaders, with no
  triangles", with shapes split into 8³ chunks tracked by a 3D bitmap.

### 3.3 (b) Rasterized meshes from voxels

* **Greedy meshing** (0fps 2012) [M]. **Binary greedy meshing v2** (cgerikj; Ethan Gore's core v2
  and vertex pulling) [R, README]: 64 × 64 `u64` occupancy columns, culls 64 faces per op, merges
  with bit ops, 8 B per quad (6-bit x/y/z/w/h + 8-bit type), 50–200 µs per 64³ chunk on a Ryzen
  3800X, everything in one `glMultiDrawElementsIndirect`, quads enlarged ~1 px to hide T-junctions.
* **Vercidium** packed 4-byte vertices and per-face-direction culling [S, unverified]. **Ethan
  Gore** reportedly found raster primary + traced shadows/GI faster for very large volumes
  [S, second-hand HN comment; unverified].
* **GPU-driven raster** (Haar & Aaltonen 2015) [M]: GPU culling with two-phase Hi-Z, MDI with
  count, per-direction culling. **Mesh shaders**: Turing/RDNA2/Arc and newer only [M]. In wgpu they
  are `EXPERIMENTAL_MESH_SHADER`, behind an unsafe opt-in, full WGSL support since v30 [R].
* **Smooth meshing**: surface nets, dual contouring, Transvoxel for LOD seams [M]. These *add*
  triangles relative to greedy quads and need seam work at every LOD transition.

### 3.4 (c) Compute software rasterization / visibility buffer

* **Nanite** (Karis 2021) [M]: SW raster for small triangles into a 64-bit atomic VB, HW raster for
  big ones, cluster LOD DAG. **Nanite Voxels** (UE 5.7 foliage) [S, Epic docs]: geometry switches to
  near-pixel-sized voxels at distance to keep aggregate silhouettes. It is experimental, and forum
  reports describe LOD jumps.
* **Schütz et al. 2021/2022** [S + README R]: points packed as depth|colour into `u64` with
  `atomicMin`; "up to one billion points in about 8 milliseconds" on an RTX 3090, in batches of
  ~10k with adaptive 10-bit precision.
* **Majercik et al., JCGT 2018** [R]: rasterize each voxel's screen-space bounding square, then
  intersect ray–box per pixel. 2× faster than mesh raster near the camera and 20× for distant voxels,
  7× over a Minecraft-like depth range, and 3.2 Mvoxels/ms (53 Mvoxels/frame at 60 Hz) on a GTX 1080.
* **Assessment.** Splatting is excellent wherever one visible element ≈ one pixel (the far field).
  Near the camera a 2.5 cm voxel covers 100+ px, so splat fill becomes overdraw. It also requires
  64-bit atomics, which wgpu exposes as `SHADER_INT64_ATOMIC_MIN_MAX` and Metal only on
  Apple8+Mac2 / Apple9 [R].

### 3.5 (d) Hardware ray tracing

wgpu v30 added procedural AABB BLAS geometry and v31 added experimental RT pipelines and
invocation reorder (SER) [R]. Ray query is `EXPERIMENTAL_RAY_QUERY` [R]. lavapipe exposes
`VK_KHR_ray_query` and acceleration structures, so it is *correctness-testable* here [X].
Options are AABB-per-brick with an in-shader DDA (Voxagon's route [S]; the SA2021 BlockWalk paper
uses HW queries per block plus DDA inside [S]), or triangle BLAS per chunk, which inherits all of the
meshing costs of §3.3. Constraints: absent on the LOW tier; BLAS memory and rebuild time on every
edited chunk; procedural hits leave the RT-core fast path. No public head-to-head of AABB HW RT
against software traversal was found (search [S]). This stays an open benchmark (B10).

### 3.6 (e) Hybrids

Raster primary + traced secondary (Gore [S], many Minecraft shader packs [M]) needs two
representations. Traced primary + rasterized dynamic objects into the traced depth is what the
reference engine does for characters [R], Aokana does for meshes [R] and Teardown does per object
[S]. That is the hybrid recommended here.

### 3.7 Microscopic voxels: aliasing, LOD, temporal

* Footprint termination (reference engine [R], ESVO [R]) removes the work but not the aliasing.
* Prefiltering: Heitz & Neyret 2012 (SDF macro-shape + Gaussian micro-descriptors, cone rays)
  [S abstract]; GigaVoxels cone tracing on mips [M]. Binary OR-mips fatten thin features (grass),
  majority-mips erase them.
* Temporal integration: jittered TAA/TAAU converges to the pixel-footprint average, which is the
  correct filter. NAADF's voxel-aware 32-frame TAA removes most blur and ghosting at 0.84–1.42 ms
  (1440p, 3090 Ti) [R]. FSR 2 is open source and portable to WGSL [M]. DLSS/XeSS need vendor SDKs
  outside wgpu's portable surface (`as_hal` only) [M].

### 3.8 Smooth, non-blocky surfaces on voxel data

Options: (i) blocky geometry with smoothed *shading normals* from the occupancy gradient over a
3³–4³ neighbourhood; (ii) smooth geometry from an iso-surface of filtered occupancy, ray-intersected
directly in the dual grid (trilinear-cell iso-surface ray tracing: Parker et al. 1998, Marmitt et al.
2004 [M]); (iii) smooth meshes (surface nets / DC). Per goal R2, (ii) matters only within ~5–10 m,
and (i) is enough beyond that.

---

## 4. Quantitative comparison

### 4.1 Measured: greedy meshing of cm-scale content [X]

Prototype `mesh_bench`: my own implementation of bitmask face culling and material-aware greedy
merge, 64³ chunks with a 62³ interior at 2.5 cm, 24 chunks per content type, timed single-threaded
over 18 repetitions per chunk. Times are medians; the range covers 3 runs on this shared VM.
"Footprint" is the 62 × 62 voxel ground area, 2.40 m².

| content | faces | quads | merge | quad bytes | mesh µs (median) | quads/m² footprint | mixed 8³ bricks | dense brick bytes (576 B/brick) | exposed voxels / mixed-brick slots |
|---|---|---|---|---|---|---|---|---|---|
| smooth terrain | 4155 | 355 | 11.7 | 2.8 KB | 55–75 | 148 | 60 | 34 KB | 12.6 % |
| rough terrain | 9128 | 5914 | 1.54 | 47 KB | 135–198 | 2462 | 83 | 48 KB | 10.3 % |
| rough + 30 % material noise | 9128 | 7287 | 1.25 | 58 KB | 156–211 | 3033 | 83 | 48 KB | 10.3 % |
| grass (25 % blades, 2–10 vox) | 25612 | 9913 | 2.58 | 79 KB | 263–340 | 4126 | 152 | 88 KB | 12.2 % |
| rubble pile | 23269 | 3475 | 6.70 | 28 KB | 206–267 | 1447 | 259 | 149 KB | 13.9 % |
| damaged brick wall | 21238 | 12138 | 1.75 | 97 KB | 264–349 | 5052 | 190 | 109 KB | 11.9 % |

Building the occupancy from bytes takes an extra 180–435 µs per chunk in this naive form. An engine
keeps occupancy incrementally, so that cost is excluded from the mesh times.

**Derived raster load (*est.*).** Use 3000 quads/m² (rough content), a 90° horizontal-FOV ground
sector and LOD rings that double voxel size at each doubling of distance from 23.4 m (1080p).
LOD0 covers π/4·23.4² = 430 m², about 1.29M quads. Each ring k has area 1290·4^(k−1) m² and
density 3000/4^k, so about 0.97M quads per ring. Six rings out to 1.5 km give **≈ 7.1M quads
(14M triangles)** before back-face and occlusion culling. That is ~6.8 triangles per 1080p pixel.
Destruction content (rubble, walls) runs up to 1.7× denser.

### 4.2 Measured: traversal steps per primary ray [X]

Prototype `trace_bench`: CPU, f64, 960×544, 90° hFOV. World: 4096 × 512 × 4096 voxels (102 × 12.8 ×
102 m at 2.5 cm, 8.6·10⁹ logical voxels) of fBm terrain with 25 % grass blades, rock outcrops and a
30 × 30 m porous rubble field (debris of 10 cm boxes). It holds 797k mixed 8³ bricks and 5.5M full
ones. All variants returned **identical hit voxels for every ray** (0 mismatches against T1).
"util" is SIMD32 utilisation for 8 × 4 pixel tiles: Σsteps / Σ(32 · tile max). "eff" = mean/util,
the lane-steps a 32-wide GPU actually pays.

| view | T1 brick DDA | T2 + Chebyshev leaps (reference) | T3 + AADF (NAADF-style) | T4 = T3 + 4³ cell mask | T4 p99 | util T1 → T4 | eff T1 → T4 |
|---|---|---|---|---|---|---|---|
| grazing, eye 1.7 m | 187.6 | 37.7 | 30.7 | **24.6** | 95 | 0.91 → 0.64 | 206 → 38.4 |
| 45° down, 3 m | 136.8 | 39.9 | 35.7 | **28.1** | 79 | 0.87 → 0.64 | 157 → 43.9 |
| aerial 25 m | 202.9 | 35.7 | 31.7 | **26.7** | 96 | 0.90 → 0.61 | 225 → 43.8 |
| into rubble, 1.7 m | 121.6 | 28.1 | 22.0 | **17.8** | 70 | 0.91 → 0.73 | 134 → 24.4 |

Findings:
* AADF beats isotropic Chebyshev leaps by 10–22 % in total steps and cuts outer steps by 24–44 %
  (17.6 → 10.6 grazing).
* The cell mask cuts in-brick steps by 25–32 % (20.0 → 14.0).
* After leaping, divergence costs 27–39 % of the lanes. That bounds what persistent threads or ray
  compaction can recover at 1/util ≈ 1.4–1.6×.
* Rubble *lowers* ray cost because rays terminate early.
* With only 8–12 outer steps left, a beam pre-pass can save at most that share, consistent with ESVO's
  +2…40 % [R].

### 4.3 Approach comparison

| criterion | (a) compute trace (recommended) | (b) greedy-mesh raster + MDI/Hi-Z | (c) compute splat VB | (d) HW RT (AABB/brick) | (e) raster primary + traced secondary |
|---|---|---|---|---|---|
| primary cost scales with | pixels × steps; 24–44 eff. lane-steps/ray [X] | triangles (≈14M in view, est.) + pixels | visible splats (far-field ideal, near-field overdraw) | pixels × (BVH + shader) | triangles + pixels |
| sensitivity to destruction | low; rubble cheaper per ray [X] | high; 1.4–5k quads/m² [X] | medium | medium (BLAS refit/rebuild) | high |
| extra GPU memory beyond voxels | ~0 (AADF lives in entries) | ≈ 0.9–1.2× of dense-brick bytes for rough, grass and damaged content [X] | 4–8 B/splat + clusters | BLAS per chunk (unmeasured) | meshes + voxels |
| edit cost | upload ~0.2–0.6 KB per changed brick + local AADF reset | re-mesh 55–350 µs per 62³ chunk/thread [X] + LOD seams | re-cluster | BLAS update per chunk | both |
| µ-voxel LOD | footprint stop + prefiltered/stochastic levels | LOD meshes + seams (Transvoxel-like) | natural (≈1 px splats) | needs LOD BLAS | LOD meshes |
| dynamic bodies | proxy raster + object-space march; entity lists for secondary rays | trivial (transform) | re-splat | TLAS instances (good) | trivial |
| LOW tier | yes (compute only) | yes | needs int64 atomics | **no** | yes |
| secondary-ray reuse | same structure | no | no | yes | needs (a) anyway |

### 4.4 Throughput estimates per tier (*est.*, to be replaced by B1)

Scale NAADF's 3090 Ti numbers by FP32 lane throughput (lanes × boost clock [M]): 3090 Ti
10752 × 1.86 GHz = 2.0·10¹³ lane-ops/s; GTX 1060 1280 × 1.71 GHz = 2.2·10¹²; RTX 4060
3072 × 2.46 GHz = 7.6·10¹²; RTX 4090 16384 × 2.52 GHz = 4.1·10¹³.
* **GTX 1060:** primary 0.65–0.77 Grays/s on simple scenes, 0.30 Grays/s on huge ones. That gives
  1080p in 2.7–6.9 ms and 720p in 1.2–3.1 ms.
* **RTX 4060:** 1440p in 1.4–3.5 ms. **RTX 4090:** 4K in 0.6–1.5 ms (ignoring its 72 MB L2, which
  should help).
* **Cross-check from §4.2:** 38.4 eff. lane-steps × ~35 instructions per step gives 2.8·10⁹ lane-ops
  for a 1080p frame, i.e. 1.3 ms of pure ALU on a GTX 1060. Real kernels lose 2–4× to latency and
  occupancy, giving 2.5–5 ms, which agrees.
* **Conclusion:** LOW meets ≤ 3 ms only with ~720p internal plus TAAU. B1 must confirm this before
  the ADR is accepted.

### 4.5 Graphics API / shader toolchain

| | wgpu 31.0.1 + naga (WGSL) | ash 0.38 + naga (WGSL→SPIR-V) | ash + shaderc/Slang | rust-gpu |
|---|---|---|---|---|
| clean release build, this machine [X] | 41.0–42.3 s | 26.0 s (ash alone 9.5 s) | + C++ toolchain/CMake | nightly `-Z codegen-backend` [S] |
| unique crates (`cargo tree -e normal`) [X] | 83 | 40 (ash alone 4) | + native libs | many |
| incremental leaf rebuild [X] | 0.15 s | 0.27 s | — | — |
| backends | Vulkan, Metal, DX12, GL | Vulkan (macOS via MoltenVK) | Vulkan | Vulkan |
| ray query / AABB BLAS / RT pipelines | experimental, unsafe opt-in [R] | full | full | — |
| mesh shaders | experimental [R] | full | full | — |
| subgroups, int64 atomics, f16, binding arrays, MDI(+count), timestamps | yes (feature flags) [R]; all true on lavapipe [X] | yes | yes | partial |
| async compute, BDA, sparse memory, SER/DLSS | no (only via `as_hal`/passthrough) | yes | yes | — |
| safety / validation / AI debuggability | safe API, readable errors, `debugPrintf` ext (v31) [R] | unsafe everywhere; sync bugs are UB | same | — |
| est. backend code | ~3–5k lines | ~10–15k lines (*est.*, from experience [M]) | same | — |

The build figures are for a **feature-trimmed** wgpu (`default-features = false`,
features `std`, `vulkan`, `wgsl`) and are single samples taken while other agents shared the 4 cores,
so treat them as upper bounds. They complement `docs/benchmarks/0001-dependency-compile-time.md`
(B-0001), which measured *default-feature* wgpu 31 at 86 crates, 29.7 s debug and 60.3 s release,
and ash at 4 crates, 11.5 s release.

lavapipe facts [X]: Vulkan 1.4.318, subgroup size 8, `maxStorageBufferRange` = 128 MiB,
`max_buffer_size` 2 GiB, mesh shaders, ray query, int64 atomics, MDI count and timestamps all
present. The world pool must therefore be split into ≤ 128 MiB segments, which is also the WebGPU
default binding limit.

---

## 5. Novel combinations and original ideas

Each item is labelled NOVEL (to my knowledge, not found in the surveyed sources) or COMBINATION
(known parts, new pairing), with its risk.

* **N1 Exposed-rank material payload — NOVEL (in this application).**
  * *Idea.* The GPU stores materials only for voxels with at least one exposed face. The 512-bit
    `exposed` mask is rank-indexed with per-word popcount prefixes (8 × `u16`). A ray from outside
    a solid can only hit exposed voxels, so correctness is preserved.
  * *Measured basis* [X]. Exposed voxels are 10.3–13.9 % of mixed-brick slots. Dense storage is
    64 (occupancy) + 512 (materials) = 576 B per brick; compact storage is 64 + 64 + 16 + ~60 ≈ 204 B,
    i.e. **~2.8×** less (*est.*). Plain rank-over-occupancy would give only ~1.7×.
  * *Risk.* Every edit that exposes interior voxels must ship their materials; the CPU keeps
    everything, so this is routine. Each material fetch adds a popcount and an extra load.
    Rays starting inside solids (camera clipping) need a fallback colour.
* **N2 Deterministic GPU edit operators — COMBINATION.**
  * *Idea.* Bulk edits (sphere/box/plane-clip CSG, "cut field to height h", rigid-body stamping) are
    sent as *operators* of a few dozen bytes. One integer-only implementation is compiled for the CPU
    (authoritative simulation) and in WGSL (GPU mirror). Debug builds compare per-brick hashes
    between the two.
  * *Cost.* Cutting a 100 × 100 m wheat field 1 m tall touches ≈ 250k brick columns × 5 = 1.25M
    bricks. Uploading them would be ~720 MB (≈ 60 ms at 12 GB/s PCIe). As a GPU operator it is
    ~1.4 GB of on-GPU read+write: 7.5 ms on a GTX 1060 (192 GB/s), 1.4 ms on a 4090. It is
    time-sliced with a per-frame budget (*est.*).
  * *Risk.* CPU/GPU divergence; mitigated by integer-only ops and lavapipe conformance tests (B6).
* **N3 Destruction-aware TAAU — COMBINATION.** The VB stores (brick slot, voxel index, brick
  generation). History is accepted only when the reprojected sample names the same (slot,
  generation) or a known successor. Removed voxels therefore never ghost, and a disocclusion test is
  exact rather than depth-heuristic. Edits bump the generation. Risk: +4 B per pixel of VB and
  bookkeeping when slots are recycled.
* **N4 Dual-grid trilinear iso-surface from binary occupancy — COMBINATION.**
  * *Idea.* For materials flagged "smooth", within a near-field distance (voxel > ~4 px), traverse the
    *dilated* occupancy (OR of shifted masks, i.e. the dual cells with any solid corner). Intersect
    the ray with the trilinear iso-surface (0.5) of the 2³ corner occupancies, using an analytic cubic
    or 2–3 Newton steps. Silhouettes become smooth and no SDF is stored.
  * *Risk.* About 2–3× more in-brick candidate cells and ~60–100 ALU per refined hit. One-voxel grass
    thins to half width. A visible transition at the near-field boundary must be blended by the
    footprint factor. Masonry and metal stay blocky by design.
* **N5 Coverage-stochastic LOD — COMBINATION** (stochastic transparency + voxel mips).
  * *Idea.* When the footprint exceeds a cell, the cell counts as "hit" with probability equal to its
    coverage (popcount / 8 or / 512), drawn from per-pixel blue noise and a frame index. Albedo comes
    from the prefiltered summary. TAA integrates the result to correct partial coverage, so distant
    grass neither fattens (OR-mip) nor vanishes (majority-mip).
  * *Risk.* Noise under fast motion; quality depends on the TAA. Nanite Voxels may do something
    similar (not verified).
* **N6 Cost-feedback tracing — NOVEL.** The trace kernel subgroup-reduces its step counts into a
  per-16 × 16-tile cost map. The next frame's scheduler uses it to (i) pick the internal resolution
  (dynamic-res controller), (ii) checkerboard-trace only the costliest tiles when over budget, and
  (iii) order tiles so the longest go first (better tail occupancy). Risk: temporal artifacts from
  checkerboarding and controller oscillation. Mitigation: hysteresis and a deterministic controller
  for reproducible captures.
* **N7 Dynamic-proxy-first world trace — COMBINATION.** Rasterize dynamic-body OBB proxies with HW
  depth first, marching inside each body's volume in the fragment shader (Teardown + Majercik). The
  world trace then reads that depth as `tMax`, so rays behind debris stop early and the world pass
  never needs depth writes from compute (wgpu cannot write depth formats from storage). Risk:
  fragment-shader marching of large bodies is slow when proxies overlap heavily (a 5 m chunk filling
  the screen). Mitigation: cap the per-pixel steps of proxies and fall back to merging resting bodies
  into the world grid.
* **N8 Geometry/material resolution split** (adopted from the reference engine's fine bricks [R]).
  Use 1.25 cm occupancy bits (16³ per 8³ brick, 512 B) with 2.5 cm materials, on MID/HIGH only.
  Geometric detail doubles; the material payload stays the same.

---

## 6. Recommended design

### 6.1 GPU world representation (per LOD level ℓ, voxel size s_ℓ = s₀·2^ℓ, s₀ = 2.5 cm)

* **Sector clipmap.** A dense, toroidally addressed 3D array of `SectorEntry: u32`. One sector is
  32³ voxels (4³ bricks; 0.8 m at ℓ = 0). The window is, for example, 80 × 40 × 80 sectors
  (64 × 32 × 64 m) = 1 MB per level. `state:2` selects: empty → AADF 6 × 5 bits (≤ 31 sectors =
  24.8 m per direction); uniform → 16-bit material; mixed → 30-bit node index; plus a reserved
  "not resident" state that makes rays switch to level ℓ+1.
* **SectorNode** `[u32; 64]` (256 B): `BrickEntry` with the same 2-bit state. Empty entries hold an
  AADF of 6 × 2 bits (bounded by the sector), uniform entries a material, mixed entries a 30-bit
  brick slot.
* **Brick** (8³): `occ: [u64; 8]`, `cell: u64` (4³ two-voxel cells), `payload: u32`,
  `summary: u32` (coverage u8 + avg albedo RGB565 + flags), `gen: u16`, `exposed: [u64; 8]` and
  `rank: [u16; 8]` → ~170 B header plus ~60 B average payload (N1). Optional fine occupancy (N8).
* **Materials.** A 16-bit global material table (albedo, roughness, emission, flags such as smooth
  or blocky, and procedural-variation parameters; no textures). Bricks store 8-bit indices into a
  per-sector palette when the sector has ≤ 256 materials, else 16-bit.
* **Pools.** Fixed segments of ≤ 128 MiB, allocated once and never moved (the reference engine's
  good practice [R]). They are addressed as (segment, offset) through `binding_array` where
  `STORAGE_RESOURCE_BINDING_ARRAY` exists, else through 8 fixed bindings.
* **Budget (*est.*).** Terrain + grass needs ≈ 76 mixed bricks/m² [X], so a 64 × 64 m level holds
  ≈ 311k bricks × ~230 B ≈ 72 MB plus ~10 MB of nodes. Cities and forests may run 3–5× that.
  8 levels × 80–400 MB = 0.6–3.2 GB, scaled per tier by s₀, window size and level count.

### 6.2 Traversal kernel (WGSL `vx_trace`, shared by every GPU ray user)

1. Start at the finest resident level containing the origin, with `t_hand(ℓ) = s_ℓ/(θ·κ)`; κ is the
   quality knob, 1 for HIGH and 2 for LOW.
2. Sector loop: on an empty entry, exit the AADF box (one slab test); on uniform, hit; on mixed,
   descend. Brick loop: the same with 2-bit AADF. Inside a brick: DDA over the 4³ `cell` mask, then
   at most 4 voxel steps in a 2³ cell.
3. If `t > t_hand(ℓ)`, continue at the same t in level ℓ+1 and stop at cell or brick granularity
   using the summary (N5).
4. Use 8 × 4 pixel workgroup tiles with blue-noise sub-pixel jitter and step caps (128 sector/brick +
   64 voxel, with a debug colour on overflow). The kernel takes a `cone` argument so GI/shadow
   callers can stop early.
5. Output a `VxHit {t, brick_slot, level, voxel_idx, face, gen}`.

### 6.3 Frame graph (GPU-driven; ~20–40 commands/frame)

| pass | work | notes |
|---|---|---|
| P0 apply | one `write_buffer` of a packed staging blob, then a single scatter dispatch, then GPU edit operators (N2) | per-tier byte budget (LOW 8 MB, MID 16 MB, HIGH 32 MB per frame); priority by screen size and distance; never one call per brick (reference lesson [R]) |
| P1 maintain | dirty queues: masks, summaries, exposed/rank, AADF (insert ⇒ immediate conservative zeroing within cap radius; removal never invalidates [R ref engine]; lazy rebuild time-sliced as in NAADF [R]) | bounded work items per frame |
| P2 dynamic | cull bodies (frustum + previous Hi-Z), then indirect-draw OBB proxies; the fragment marches the body's brick set; small debris may use greedy-mesh MDI | writes HW depth + VB-dyn (N7) |
| P3 world trace | `vx_trace` per pixel, `tMax` = P2 depth | writes VB (RGBA32Uint: depth f32, brick slot, voxel/face/level/gen) + cost map (N6) |
| P4 resolve | VB → material, normal (blocky / smoothed gradient / N4 refined), procedural albedo variation, motion vectors | full-screen compute |
| P5 lighting | other report; uses `vx_trace` with entity lists for dynamic bodies (NAADF-style, ~10 % [R]) | |
| P6 TAAU + post | N3 validation, upscale, tonemap | |
| P7 stats | timestamps per pass, counters, budgets → JSON | |

### 6.4 Interfaces

* **Consumes** (from world storage and simulation), in a deterministic order:
  `RenderWorldDelta { brick_upserts: Vec<(BrickKey, Occ512, ExposedMaterials)>, brick_removes,
  sector_updates, edit_ops: Vec<EditOp>, material_updates }`, plus
  `BodyInstance { id, brick_set, transform, aabb }` for dynamic bodies, and the camera.
  The renderer never mutates simulation state.
* **Provides**
  * `fn vx_trace(...) -> VxHit` (WGSL module) and an equivalent Rust CPU reference `vx_trace_cpu`.
    The two must agree bit-for-bit on hit voxel; tests on lavapipe enforce it.
  * VB / G-buffer formats.
  * `FrameStats` JSON: per-pass ms, rays, sampled step histogram, util, resident bricks per level,
    upload bytes, queue lengths, budget misses.
  * A headless `render_to_png` for agents.
* **API usage.** Required: compute and indirect. Feature-probed: `SUBGROUP`,
  `SHADER_INT64_ATOMIC_MIN_MAX`, `TIMESTAMP_QUERY(_INSIDE_PASSES)`, binding arrays, `SHADER_F16`,
  `EXPERIMENTAL_RAY_QUERY` (HIGH only). Shaders go through a ~200-line in-house WGSL preprocessor
  (`#include`, `#define`) instead of naga_oil (minimal deps). Hot reload: watch → naga validate →
  pipeline swap. Pipelines are pre-created at load with a `PipelineCache`.

### 6.5 Tier presets (initial, to be tuned by B1/B7)

* **LOW:** 720p internal → 1080p TAAU, s₀ = 2.5 cm, 6 levels, LOD0 ±24 m, κ = 2, half-resolution
  shadow rays with temporal reuse, no N4.
* **MID:** 1080p → 1440p, 8 levels, LOD0 ±32 m, N4 within 6 m.
* **HIGH:** 1440p → 2160p or native, N8 fine occupancy, LOD0 ±48 m, optional path tracing and
  optional HW RT for secondary rays.

---

## 7. Proposed benchmark experiments

### 7.1 Already run (throwaway prototypes)

* **Location:** `/tmp/claude-0/s/285910156668/scratchpad/proto-rendering/` (not durable; port to
  `benches/` before citing in `docs/benchmarks/`).
* **Machine and toolchain:** 4-core Intel Xeon @ 2.30 GHz (AVX-512), 15 GB RAM, rustc/cargo 1.97.0,
  2026-12-15.
* **Commands:**
  * `cd mesh_bench && cargo run --release` (§4.1)
  * `cd trace_bench && cargo run --release` (§4.2; `run4.csv`)
  * `./ct_run.sh` and `cargo build --release` in `ct_wgpu`, `ct_ash`, `ct_ashnaga` (§4.5)
* **Caveat:** CPU timings vary up to ±40 % between runs on this VM; step counts are deterministic.

### 7.2 Proposed

| id | question | method | runnable here |
|---|---|---|---|
| B1 | Does `vx_trace` meet the tier budgets? | WGSL kernel, T2/T3/T4 + sector level + LOD; scenes: terrain+grass, forest, city, rubble, cave; 720p/1080p/1440p/4K; GPU timestamps, 300-frame camera paths; report p50/p99 ms and rays/s | needs-real-gpu |
| B2 | Step counts and divergence of structure variants | extend `trace_bench` into the engine's CPU reference tracer; add sector level, LOD handoff, beam pre-pass, cone stops; report mean/p99/util | cpu |
| B3 | GPU ≡ CPU traversal | 10⁶ random and adversarial rays (axis-parallel, grazing, edges, inside-solid starts); bit-exact hit voxel/face | lavapipe-correctness-only |
| B4 | Raster alternative quantified | finish greedy mesher with LOD rings + seams; quads in view along B1 camera paths; meshing ms per edit | cpu |
| B5 | Raster vs trace primary on real HW | same scenes: MDI vertex-pulled greedy meshes + two-phase Hi-Z vs `vx_trace` | needs-real-gpu |
| B6 | Destruction stress | scripted: 1/10/100 explosions per second, whole-field cut, 20 m building collapse; frame p99/median, upload bytes/frame, convergence time; CPU/GPU operator hash equality (N2) | cpu (CPU side + hashes on lavapipe); timings need-real-gpu |
| B7 | Memory per tier | resident bricks/bytes along camera paths for payload variants: dense u8, palette nibble, occupancy-rank, exposed-rank (N1), fine occupancy (N8) | cpu |
| B8 | µ-voxel aliasing quality | small-res renders: 64-spp reference vs 1-spp+TAAU under scripted motion; temporal-flicker metric and FLIP/PSNR; compare footprint stop, OR-mips, N5 | lavapipe-correctness-only (quality, not speed) |
| B9 | Dynamic bodies at scale | 100 → 50k debris; OBB-proxy march vs greedy-mesh MDI vs merge-into-world; ms and memory | needs-real-gpu |
| B10 | HW RT for secondary rays | ray query with AABB-per-brick BLAS vs `vx_trace` for shadow/AO/GI rays; BLAS memory and update ms per edit | needs-real-gpu (correctness on lavapipe) |
| B11 | Iteration speed | clean/incremental build of renderer crate; shader hot-reload latency (naga parse+validate+SPIR-V+pipeline) | cpu |
| B12 | API CPU overhead | CPU ms to record the full frame graph per frame with wgpu; count of commands | cpu (+lavapipe) |

---

## 8. Risks and open questions

1. **LOW tier is unproven.** The ≤ 3 ms target rests on scaled estimates (§4.4). Bandwidth-starved
   iGPUs (~50–100 GB/s shared) and the coherence of long grazing rays are the main unknowns. If B1
   fails, the fallbacks are, in order: lower internal resolution, larger κ, checkerboard tracing (N6)
   and only then a raster LOD path (B4/B5).
2. **Divergence.** util of 0.61–0.74 [X] after leaps. Persistent-thread scheduling may or may not
   pay off in WGSL without work-stealing primitives.
3. **wgpu churn and experimental gates.** Breaking majors arrive several times per year (v28 →
   v31 in 12 months [R]), and ray query and mesh shaders need an unsafe opt-in. Pin the version,
   wrap wgpu behind a thin `gpu` module, and keep everything on the baseline path non-experimental.
4. **Binding limits.** 128 MiB per storage binding on lavapipe/WebGPU defaults [X]. Binding-array
   support on GTX 1060/RX 580 through wgpu needs verification, and so do int64 atomics on Pascal
   and Polaris [M].
5. **TAA dependence.** N3/N5 and µ-voxel quality lean on temporal reuse; fast destruction plus
   particles plus camera cuts stress it. Define a no-history fallback quality.
6. **Smoothness vs authenticity.** Per-material smooth/blocky policy; LOD-transition popping between
   blocky far and N4-smoothed near.
7. **Transparent media** (water, glass, smoke), skinned characters and foliage animation (the
   reference engine does wind sway inside traversal [R]) are only sketched here. Coordinate with the
   lighting, simulation and animation reports.
8. **Large dynamic bodies** (collapsing building sections) as proxies vs re-voxelizing into the
   world each frame; the crossover is unknown (B9).
9. **Clipmap streaming hitches.** Level shifts must be incremental (toroidal) and stay inside the P0
   budget.
10. **Open:** is 1.25 cm geometry (N8) affordable on MID? Is HW RT worth its BLAS memory under
    constant edits (B10)? How much does a beam pre-pass add at 4K (B2/B1)?

---

## 9. References

| # | source | URL | tag |
|---|---|---|---|
| 1 | yoshie3000/voxel-engine (shaders, render, world code, docs) | https://github.com/yoshie3000/voxel-engine | R |
| 2 | "AI Wrote Its Own Voxel Engine in 2 Days" (page metadata/description) | https://www.youtube.com/watch?v=UZ0Gs95shx0 | R (description only; video not watched) |
| 3 | Ulschmid et al., NAADF, CGF 45(2) 2026 | https://diglib.eg.org/handle/10.1111/cgf70413 | R |
| 4 | Fang, Wang, Wang, Aokana, PACMCGIT 2025 | https://arxiv.org/abs/2505.02017 | R |
| 5 | Hybrid Voxel Formats for Efficient Ray Tracing | https://arxiv.org/abs/2410.14128 | R |
| 6 | Laine & Karras, Efficient Sparse Voxel Octrees (NVR-2010-001) | https://research.nvidia.com/sites/default/files/publications/laine2010tr1_paper.pdf | R |
| 7 | Majercik et al., A Ray-Box Intersection Algorithm and Efficient Dynamic Voxel Rendering, JCGT 7(3) 2018 | https://jcgt.org/published/0007/03/04/ | R |
| 8 | wgpu CHANGELOG (v25–v31.0.1) | https://github.com/gfx-rs/wgpu/blob/trunk/CHANGELOG.md | R |
| 9 | cgerikj, binary-greedy-meshing v2 README | https://github.com/cgerikj/binary-greedy-meshing | R |
| 10 | Schütz et al., compute_rasterizer README | https://github.com/m-schuetz/compute_rasterizer | R |
| 11 | Schütz, Kerbl, Wimmer, Software Rasterization of 2 Billion Points in Real Time, 2022 | https://arxiv.org/abs/2204.01287 | S |
| 12 | dubiousconst282, A guide to fast voxel ray tracing using sparse 64-trees | https://dubiousconst282.github.io/2024/10/03/voxel-ray-tracing | S |
| 13 | Careil, Billeter, Eisemann, Interactively Modifying Compressed Sparse Voxel Representations (HashDAG), CGF 2020 | https://diglib.eg.org/handle/10.1111/cgf13916 | S |
| 14 | Molenaar & Eisemann, Editing Compact Voxel Representations on the GPU, PG 2024 | https://diglib.eg.org/handle/10.2312/pg20241310 | S |
| 15 | Kämpe, Sintorn, Assarsson, High Resolution Sparse Voxel DAGs, 2013 | https://www.cse.chalmers.se/~uffe/HighResolutionSparseVoxelDAGs.pdf | M |
| 16 | Heitz & Neyret, Representing Appearance and Pre-filtering Subpixel Data in SVOs, HPG 2012 | https://diglib.eg.org/handle/10.2312/EGGH.HPG12.125-134 | S |
| 17 | S. Wittens, Teardown Frame Teardown | https://acko.net/blog/teardown-frame-teardown/ | S |
| 18 | J. D. Montoya, Teardown breakdown | https://juandiegomontoya.github.io/teardown_breakdown.html | S |
| 19 | Software Engineering Daily, Teardown and Voxel-Based Rendering with Dennis Gustafsson | https://softwareengineeringdaily.com/2025/01/02/teardown-and-voxel-based-rendering-with-dennis-gustafsson/ | S |
| 20 | D. Gustafsson, Year summary (Voxagon blog, 2024-12-29) | https://blog.voxagon.se/2024/12/29/year-summary.html | S |
| 21 | Epic Games, Nanite Foliage (Nanite Voxels) documentation | https://dev.epicgames.com/documentation/en-us/unreal-engine/nanite-foliage | S |
| 22 | B. Karis et al., Nanite, SIGGRAPH Advances 2021 | https://advances.realtimerendering.com/s2021/Karis_Nanite_SIGGRAPH_Advances_2021_final.pdf | M |
| 23 | Haar & Aaltonen, GPU-Driven Rendering Pipelines, SIGGRAPH Advances 2015 | https://advances.realtimerendering.com/s2015/aaltonenhaar_siggraph2015_combined_final_footer_220dpi.pdf | M |
| 24 | Burns & Hunt, The Visibility Buffer, JCGT 2013 | https://jcgt.org/published/0002/02/04/ | M |
| 25 | Amanatides & Woo, A Fast Voxel Traversal Algorithm, Eurographics 1987 | http://www.cse.yorku.ca/~amana/research/grid.pdf | M |
| 26 | 0fps, Meshing in a Minecraft Game | https://0fps.net/2012/06/30/meshing-in-a-minecraft-game/ | M |
| 27 | Gamedev/HN second-hand note on Ethan Gore's raster-primary findings | https://hn.svelte.dev/item/46285319 | S (unverified) |
| 28 | SA2021 BlockWalk (HW ray queries over volume blocks) | https://gpuopen.com/download/SA2021_BlockWalk.pdf | S |
| 29 | Rust-GPU project / blog | https://rust-gpu.github.io/blog/2025/04/10/shadertoys | S |
| 30 | Parker et al. 1998 / Marmitt et al. 2004, iso-surface ray tracing of trilinear cells | https://dl.acm.org/doi/10.1145/285305.285314 | M |
| 31 | Gabe Rundlett, gvox_engine README (no technical detail found) | https://github.com/GabeRundlett/gvox_engine | R (README only) |

Not found or not verifiable with the allowed hosts: a primary source for Douglas Dwyer's engine
internals, John Lin's renderer internals, Vercidium's exact vertex format, and any head-to-head
benchmark of hardware AABB ray tracing against software voxel traversal. Claims about these people
above are marked [S]/[M] and are not used as evidence for the decision.
