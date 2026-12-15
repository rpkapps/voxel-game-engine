# 01: Voxel representation and compression

Phase-1 research report, voxel representation domain. Date: 2026-12-15.
Scope: in-memory (CPU and GPU) and on-disk representation of cm-scale voxels for worlds with
billions to trillions of logical voxels. The representation has to support ray traversal, fast
random edits, physics occupancy queries, per-voxel material, smooth-surface data, LOD and moving
fragments.

**Evidence legend.** Every claim carries one of these tags:

- **[READ]**: I read the source in this session (full text or the cited part).
- **[SNIPPET]**: I saw only a search-engine snippet or an abstract.
- **[RECALLED]**: from memory. It is not verified here and should be checked before it drives a decision.
- **[MEASURED]**: produced by the throwaway prototype described in §4.1, on this machine.
- **[ESTIMATE]**: derived arithmetic. The derivation is shown.

---

## 1. Summary and recommendation

**Recommendation: a fixed-depth, mask-driven sparse brick hierarchy. Working name SBT ("sparse
brick tree").** The CPU and the GPU use the same byte layout, and the same format serves every LOD
level.

1. **Voxel.** 2.5 cm, a build-time constant; 2.0 cm stays possible. Occupancy is the
   ground truth for geometry. Each voxel has a 16-bit global material ID, with 0 meaning empty.
2. **Brick, 8³ voxels (20 cm).** It holds three things:
   - a 512-bit occupancy mask, laid out as 2³ blocks of 4³ voxels so that each `u64` is one 4³ block;
   - a per-brick palette of `u16` material IDs;
   - palette indices for occupied voxels only, rank-compacted and packed at 0, 1, 2, 4, 8 or 16 bits.

   A brick that is full and holds one material has no payload; it is stored inline in its
   parent's reference word. The mask is omitted when the brick is full.
3. **Chunk, 64³ voxels (1.6 m).** A 512-bit non-empty-brick mask, a 512-bit full-brick mask, and
   compacted `u32` brick references. A reference is either an inline uniform material or a
   payload offset in 16-byte granules.
4. **Top level.** One toroidal clipmap table of chunk descriptors per LOD level, with O(1)
   addressing and no hashing on the GPU. A coarse Chebyshev empty-space distance lives only at
   chunk level, where it rarely changes. Below chunk level, empty space is skipped with
   hierarchical bitmasks rather than distance fields, so edits never have to repair a distance field.
5. **LOD.** LOD k is the same structure at voxel size 2.5·2^k cm, arranged as clipmap rings. Each
   ring costs a constant number of LOD-columns.
6. **Other attributes live in separate sparse planes addressed by the same brick keys:**
   simulation state, an optional 4-bit SDF residual for smooth surfaces, and fluid fill. The core
   geometry stream stays small and cache-friendly for rays and physics.
7. **Moving fragments.** Each fragment gets its own small local SBT in the same pools, with a
   transform, and is rendered through an instance BVH. Fragments are baked back into the world
   with a mass-conserving rasterisation (§5, idea N3).
8. **Disk.** A procedural or baked base, plus zstd-compressed per-region SBT deltas for edited
   regions. Entropy coding of the CSGV/rANS kind is a later option.
9. **DAGs (SVDAG, SSVDAG, HashDAG, TSVDAG).** Not used for the live, editable near field. They
   remain a candidate for far rings and archival storage, and benchmark **B-FAR** decides.

**Why, in numbers.** Measured on four synthetic 25.6 m × 6.4 m × 25.6 m scenes at 2.5 cm (§4):

- **Size.** The SBT brick format ("B8P") needs **1.1–2.9 bytes per surface voxel** (7–16 B per
  2.5 cm column), lossless. That is **3.9–5.9× smaller than the reference engine's 64³→8³→8³
  1-byte layout** [MEASURED].
- **Against DAGs.** B8P is within ±20% of SVDAG geometry plus the best material compression I
  tried. The exception is a repetitive procedural building scene, where SVDAG is 1.8× smaller and
  B8P with brick-level dedup is a further 5× smaller than SVDAG [MEASURED].
- **Materials dominate once geometry is a DAG:** 32–97% of SVDAG+material bytes depending on the
  scene, and ≥ 66% in three of four scenes [MEASURED]. This agrees with Aokana's published
  Table 1 [READ].
- **Edits.** Sphere carving runs at **63–760 M voxels/s on one core** across radii from 20 cm to
  2 m. That is 1.2–2.7× faster than the reference layout and 1.4–4.4× faster than a
  geometry-only hash-consed DAG [MEASURED].
- **Physics point queries.** 19–25 ns for B8P against 37–43 ns for the reference layout
  (cache-miss-bound) [MEASURED].
- **VRAM.** A full clipmap out to about 2.2 km at 1440p is roughly 0.2 GB (LOW tier, voxel ≥ 2 px)
  to 0.8 GB (MID, voxel ≥ 1 px) [ESTIMATE, §4.6].

GPU traversal speed **cannot be measured here** (there is no GPU). Benchmarks B-TRAV-1 and
B-TRAV-2 must confirm that the bitmask hierarchy is at least as fast as the reference's
distance-field leaping and as a 64-tree.

---

## 2. Requirements derived from the goals

| # | Requirement | Derivation / source |
|---|---|---|
| Q1 | Voxel size 2.0–2.5 cm. Full detail is needed only within about 34 m at 1440p and 52 m at 4K. | 60° vertical FOV, 1440 rows: 1.047/1440 = 7.27e-4 rad/px. A 0.025 m voxel spans 1 px at 0.025/7.27e-4 = 34 m. At 2160 rows: 4.85e-4 rad/px, so 52 m. [ESTIMATE] |
| Q2 | LOD k (voxel 2.5·2^k cm) is valid from 34·2^k m. Reaching 2.2 km takes 6–7 levels. | log2(2200/34) = 6.0 [ESTIMATE] |
| Q3 | Logical extent of about 10^13–10^14 voxels. Coordinates are i32 voxels: ±2^31 × 2.5 cm = ±53,687 km. | 4 km² × 256 m at 2.5 cm = 80,000² × 10,240 = 6.6e13 [ESTIMATE] |
| Q4 | About 5–8 surface voxels per 2.5 cm column, so 4 km² has about 3–5e10 surface voxels at LOD0. That is far more than any VRAM tier, so streaming and LOD are mandatory. | Measured surface voxels per column: 5.33 (terrain), 6.51 (buildings), 5.44 (rubble), 7.52 (foliage) [MEASURED]. 4e6 m² × 1600 columns/m² × 5–8 |
| Q5 | Edit bursts of 10^6–10^7 voxels within one or a few frames, CPU-authoritative and deterministic. | A 1 m radius blast on the ground removes ~1.3e5 voxels (measured mean for r = 40 voxels). A 10 m × 10 m × 10 m building with 20 cm walls has 80 m³ × 64,000 voxels/m³ = 5.1e6 voxels that move (remove + insert). [ESTIMATE] |
| Q6 | Physics needs O(1) occupancy point queries, AABB-overlap queries (mask AND), exact per-material voxel counts (mass), and smooth contact normals. | Goals: conservation, rigid bodies, structural analysis |
| Q7 | VRAM budget for voxel geometry: LOW ≤ ~0.5 GB of a 4–6 GB card, MID ~1–2 GB, HIGH ~4–8 GB. | Assumed split; the rest goes to the G-buffer, GI caches and simulation. Needs agreement with the rendering and GI domains. |
| Q8 | RAM: the authoritative full-detail simulation window plus streaming caches must fit in ≤ 2–3 GB on LOW (8–16 GB systems). | — |
| Q9 | Determinism. No simulation state may depend on slot IDs, allocation order, hash iteration or thread timing. Spatial iteration uses Morton keys, and pool slots are opaque. | AGENTS.md rule 4 |
| Q10 | Smooth, non-blocky surfaces with no authored textures. At 3.4 m a voxel spans 10 px, so stair-steps are visible within about 10 m. | Q1 arithmetic |
| Q11 | Hot reload and machine-readable inspection. Every structure must be dumpable as JSON stats and must validate against a reference implementation. | AGENTS.md rules 3 and 5 |

---

## 3. Survey of approaches

### 3.1 The reference engine (yoshie3000/voxel-engine) [READ]

I read `docs/ARCHITECTURE.md`, `README.md`, `src/world/VoxelWorld.{h,cpp}`, `src/world/WorldStream.h`
and `traceRay` in `shaders/common.glsl`.

**Structure.**
- `coarse[]` holds one `u32` per 64³ cell. A page holds 512 `u32` entries (2 KB) per non-uniform
  coarse cell. A brick is 512 bytes, one byte of material per voxel.
- Entries encode `EMPTY_BIT|d`, where d is the Chebyshev distance (capped at 8), or
  `SOLID_BIT|material`.
- The code has moved beyond the summary in the task:
  - a 16-byte per-brick mask made of a 4×4×4 occupancy of 2³ cells plus "wind" bits;
  - **flat 2-D leap distances**: bits 8–11 hold the distance within the horizontal layer, capped at 15;
  - **fine bricks**: 16³ occupancy bitmaps at 1.25 cm, 512 B extra, for structures;
  - a `SPARSE_BIT` for the far form.
- `collapseHidden` turns fully solid bricks whose 6 neighbours are also full into a uniform
  entry. This is lossy for interior materials.

**Costs.**
- Every non-uniform brick costs 512 + 16 bytes plus its 4-byte page entry, whatever it holds.
- Edits that add geometry must shrink distances in a 15³ (cube) plus 31² (flat) neighbourhood
  (`onBrickFilled`).
- Removals leave distances stale until `compactRegion` re-runs a distance transform.

**Paging.** Three tiers: full detail within 66 m; "far form" (one material per brick) within
170 m; "distant" (one material per coarse cell). Region files are zstd-compressed ("bricks pack
about 5.6 to 1"). The README gives about 8 GB on disk for a 3.8 km² island.

**Lessons.**
- Byte-per-voxel bricks waste memory on sparse and two-material content.
- Distance fields complicate edits.
- The authors had already reached for bitmasks (4³ masks), sub-voxel occupancy and 2-D leaps.
  These are the pressures this design should answer directly.

### 3.2 Flat brickmaps, multi-level sparse grids, VDB, spatial hashing

- **Brickmap.** A two-level grid, top raw grid → 8³ bricks, streamed on demand. Van Wingerden's
  2015 TU Delft thesis is the usual citation [RECALLED; cited as such in Arbore et al. [READ]].
  Edits cost O(1) and traversal is a simple 2-level DDA. Memory grows with the top grid.
- **GigaVoxels.** An N³-tree plus a GPU brick pool (3-D texture atlas) with ray-guided streaming:
  rays report missing bricks and the CPU uploads them [RECALLED; summarised in Aokana [READ]].
  GigaVoxels DP (Richermoz & Neyret 2024) moves brick production to the GPU with 8³ bricks
  [READ via Aokana]. The key idea worth taking is **ray-driven residency**.
- **OpenVDB.** A B+-tree-like structure with a hash-map root and fixed fan-outs 32³ → 16³ → 8³.
  The 8³ leaves hold a 512-bit value mask plus values. Traversal uses hierarchical DDA (HDDA).
  Topology is dynamic [RECALLED; config confirmed by snippet].
- **NanoVDB** linearises VDB into one pointer-free buffer with 32-byte-aligned nodes laid out
  breadth-first, for GPU use [SNIPPET]. A Nov-2026 paper adds **dynamic GPU topology** (dilation,
  merge, prune, coarsen and refine with bit-parallel algorithms, "hundreds of millions of voxels in
  a few milliseconds") and voxel-sequential processing [READ abstract]. That is directly relevant
  to GPU-side simulation overlays.
- **GVDB** (Hoetzlein, HPG 2016) is VDB on the GPU with brick atlases and dynamic topology
  [RECALLED].
- **VDB compression.** Zellmann et al. 2025 use VDB for fixed-rate lossy compression of scalar
  volumes, decompressed on the fly in path tracing [READ abstract].
- **Voxel hashing.** Nießner et al. 2013 keep 8³ blocks in a GPU hash table [RECALLED]. It is
  unbounded, but every lookup costs a hash probe. It is inferior to clipmap tables when the access
  pattern is camera-centred.
- **Teardown** stores every shape as a dense uncompressed grid. Its author's next engine "splits
  each shape into 8x8x8 voxel chunks, which are tracked with a 3D bitmap" [SNIPPET, Voxagon 2024
  year summary]. A production destruction engine converging on bitmask-tracked 8³ bricks is
  independent support for this design.

### 3.3 Sparse voxel octrees: ESVO

Laine & Karras 2010 [RECALLED; layout confirmed via [READ] 64-tree post]:

- **Node layout.** A 32-bit child descriptor holds an 8-bit valid mask, an 8-bit leaf mask, a
  15-bit relative child pointer and a far bit. Optional contours (32 bits per voxel: a pair of
  parallel planes) give smooth silhouettes. Beam optimisation pre-pass.
- **Traversal.** Stack-based, with a parametric two-fold DDA.
- **Best case** about 0.57 B/voxel of structure (4/8 + 4/64 + …) before attributes [READ, 64-tree
  post]. Measured here: 3.3–14 B per surface voxel for geometry alone (§4).
- **Weaknesses for us:**
  - deep: 17 levels for 128K³;
  - 8-way nodes mean many dependent fetches;
  - edits need a pool allocator and relocation;
  - compared with grids, dubiousconst282's benchmarks found an ESVO implementation "worse than much
    simpler methods based on hierarchical grids (by as much as 60%)" [READ].

### 3.4 Sparse 64-trees ("contrees", 4³ fan-out)

dubiousconst282 (2024) [READ]:

- **Node.** 12 bytes: leaf flag, 31-bit absolute child pointer, 64-bit child mask. Children are
  compacted by popcount rank. Leaves are 4³ with 1 byte per occupied voxel.
- **Structural cost.** About 0.19 B/voxel at best. On Bistro at about 8K: 358.33 M voxels in
  224.1 MB (0.62 B/voxel), against 368.0 MB (1.02 B/voxel) for ESVO.
- **Traversal.** Floats in [1,2) with mantissa bit tricks; an ancestor stack indexed by scale.
  Reported effects of each step:
  - ancestor stack: 16,903 → 8,896 cycles/ray (laptop iGPU, 4K Bistro);
  - 2³ empty-cell coalescing via mask tests: −21%;
  - octant mirroring: −10%;
  - anisotropic skips: only 2–5% fewer iterations.
- **Downsides stated by the author:** poor DAG dedup (high node entropy), and edits need a manual
  pool allocator.
- **Measured here** with 1 B/voxel leaves: 4.6–28 B per surface voxel, or 2.9–10 with
  uniform-subtree pruning. The 1-byte-per-voxel payload, not the node structure, is the problem.
  With palette leaves the 64-tree would approach B8P.

### 3.5 The DAG family

- **SVDAG** (Kämpe, Sintorn & Assarsson 2013) merges identical subtrees of an SVO. Nodes hold a
  mask and up to 8 child pointers; the last levels are 4³ 64-bit leaves. It is binary geometry only
  [RECALLED; layout confirmed in Arbore et al. and Aokana [READ]].
- **SSVDAG** (Villanueva, Marton & Gobbetti, i3D 2016 / JCGT 2017) also merges subtrees that are
  equal under the 8 axis reflections (3-bit tagged pointers). It adds frequency-based
  variable-bit-rate pointers and 2³ leaves grouped later [READ].
  - PowerPlant at 256K³: about 100 billion voxels in < 575 MB (0.048 bits/voxel), against 1.0 GB
    as SVDAG and 31.1 GB as SVO.
  - Tracing speed is 80–300 M primary rays/s. Reflections cost 1–2%; pointer compression costs
    14–16% over SVDAG [READ].
- **Lossy SVDAG** (van der Laan et al. 2020): a further 10–50% reduction with bounded voxel error
  [SNIPPET].
- **Transform-aware SVDAG** (Molenaar & Eisemann, i3D 2025, best paper) generalises symmetry to
  more transforms [SNIPPET].
- **HashDAG** (Careil, Billeter & Eisemann, EG 2020) makes the SVDAG editable. Nodes live in
  per-level hash tables over a virtual-memory page pool. An edit rebuilds the touched paths
  bottom-up with hash-consing, undo/redo is natural, and colours are supported [README READ;
  details RECALLED]. Molenaar & Eisemann state that HashDAG edits on the CPU at interactive, not
  real-time, rates; their 2024 PG paper moves editing to the GPU with dynamic GPU hash tables and
  real-time large edits at 128K³ [SNIPPET].
- **Attributes.**
  - Dado et al. 2016 decouple geometry (DAG) from attributes (palette-compressed arrays addressed
    by DFS order) and render coloured 128K³ scenes in core [SNIPPET].
  - Dolonius et al. 2017 store per-node subtree counts so colours sit in a DFS-ordered array with
    block-based compression [READ via Aokana].
  - Molenaar & Eisemann 2023 add attribute compression that is fast enough for editing [SNIPPET].
- **Aokana** (Fang, Wang & Wang, 2025) [READ]:
  - many shallow SVDAGs, one per 256³ chunk, with 4³ bitmap leaves;
  - nodes of 8–40 B, including a 4 B leaf count for DFS-order colour lookup;
  - LOD by octree aggregation (density ≥ 2 of 8);
  - streaming with a "StreamingFactor";
  - GPU-driven pipeline: chunk culling, then tile-chunk Hi-Z culling, then a 64-bit visibility
    buffer.

  Results on an RTX 3060 Ti: about 6 ms per frame at 64K resolution; 2–4× faster than HashDAG
  above 32K; VRAM 424 MB against HashDAG's 3,475 MB for San Miguel 64K.

  Its own Table 1 shows **colour data at 21,016 MB against 2,217 MB of geometry** on disk (San
  Miguel 64K). **Materials dominate a DAG engine's footprint.**

**Assessment.** DAGs are unbeatable for static, repetitive, binary geometry. For this engine:

- materials and attributes dominate once geometry is a DAG (measured: 32–97% depending on the
  scene; ≥ 66% in three of four scenes);
- edits have to re-hash paths, cost a GC, and (with attributes) shift DFS-ordered arrays or
  re-encode blocks;
- deep pointer chasing hurts the cache, which is why Aokana switched to shallow per-chunk DAGs;
- destruction constantly makes geometry unique: rubble leaf-dedup ratio 3.25× and foliage 2.07×,
  against 2,104× for the repetitive buildings [MEASURED].

### 3.6 Hybrid formats (Arbore et al. 2024) [READ]

The paper is a systematic study of composing Raw, DF (distance-field), SVO and SVDAG levels. Its
findings:

- the Pareto-optimal formats are always shallow grids on top with a DAG below (`R(3³)G(8)`,
  `R(4³)G(7)`);
- plain deep `S(11)`/`G(11)` traverse more slowly;
- "using voxel grids ... that are too granular for models with lots of empty space can be
  detrimental";
- the default advice is `R(N³)G(M)`.

That supports a fixed shallow top. It also argues that the lowest levels should be as compact as
possible. For us those levels are the B8P bricks, because a DAG's materials cannot be shared.

### 3.7 Compressing material (label) fields

- **CSGV** (Piochowiak & Dachsbacher 2023) is lossless brick-wise compression of label volumes.
  Each brick becomes a label list plus an operation stream, rANS-coded with global frequency
  tables. It reaches 1–3% of the original size at up to GB/s (de)compression and supports GPU
  decode, LOD and streaming [READ abstract].
- **Volcanite** (2026) renders "up to half a trillion voxels at 100 frames per second" from such
  data on commodity hardware [READ abstract].
- Material-ID volumes are exactly segmentation volumes. This is the strongest candidate for the
  disk tier beyond zstd.
- **Palette per chunk/section** is standard in Minecraft-like engines [RECALLED]. **RLE columns**
  (Voxlap; "slab" columns) compress heightfield-like content well but make random 3-D access and
  in-column edits O(column) [RECALLED].
- **Bit-plane coding** (one bit plane per palette-index bit) equals the packed-index scheme in size
  but allows SIMD plane-wise edits [RECALLED].

### 3.8 Smooth-surface data options

| Option | Extra bytes | Gives | Edit cost |
|---|---|---|---|
| (a) Derived from occupancy at hit time (3³–5³ gradient; MC/DC of a blurred field) | 0 | smooth normals; rounded corners (1–2 voxel radius); planar stair-steps become planes | neighbour masks at hit time |
| (b) 4-bit signed SDF residual per exposed voxel, sign forced to match occupancy | 0.5 B × surface voxels (+64 B exposed-mask per shell brick) | sub-voxel position (1/8 voxel ≈ 3 mm), crisp authored edges, smooth contact normals | analytic tool SDF or local re-derivation |
| (c) Octahedral normal, 16 bit | 2 B × surface voxels | normals only, no silhouettes | normal re-estimation |
| (d) Hermite/dual contouring (Ju et al. 2002) | about 9 B × surface voxels (3 edges × (1 B offset + 2 B normal)) | sharp and smooth features | heavy |
| (e) ESVO contours | 4 B per voxel | silhouettes | heavy |
| (f) Reference "fine bricks" (16³ bitmap at half the voxel size) | 512 B per brick | 1.25 cm blockiness | bit ops |

[ESTIMATE] Option (b) at the measured 5.3–7.5 surface voxels per column adds 2.7–3.8 B per
column, about +25–50% over B8P's 7–16 B per column. With the exposed mask it adds closer to
+100% on terrain.

(a) costs nothing in storage, so it is the default. (b) is an opt-in plane that is decided by
benchmark B-SMOOTH.

### 3.9 Moving voxel objects

- **Teardown:** per-shape grids with transforms [SNIPPET].
- **Majercik et al. 2018:** rasterise per-voxel boxes, then exact ray–box intersection, with no
  structure for fully dynamic voxels [RECALLED; summarised in Aokana [READ]].
- **The reference engine** turns detached trees into rigid bodies and writes them back into the
  grid at rest [READ]. A rotated write-back resamples, so it does not conserve the voxel count.

---

## 4. Quantitative comparison

### 4.1 Method

The prototype is a throwaway Rust crate. It is **not in the repository**:
`/tmp/claude-0/s/285910156668/scratchpad/proto-voxrep/src/main.rs`, sha256 `adae9612…bdb`. The only
dependency is the zstd 0.13 crate, which is used for the compression measurements.

**Commands:**
- `cargo build --release`
- `./target/release/voxrep {terrain_grass|buildings|rubble|foliage}` prints sizes and LOD lines as JSON.
- `./target/release/voxrep edits` runs the point-query and carve benchmarks.

**Machine:** Intel Xeon @ 2.30 GHz, 4 vCPU (AVX-512 incl. VPOPCNTDQ and VBMI2), 15 GB RAM,
rustc 1.97.0. Single-threaded. Run on 2026-12-15. CPU timings are valid for *relative* comparison
on this machine only.

**Scenes.** Each is 1024 × 256 × 1024 voxels (25.6 × 6.4 × 25.6 m), deterministic and synthetic:

1. **terrain_grass**
   - fBm heightfield; 3 warped stone strata;
   - 12–24 voxel dirt layer with 3% random pebble voxels; a turf layer;
   - grass blades on 40% of columns (1 voxel wide, 4–16 tall, leaning, 2 materials, 1% flowers).
2. **buildings**
   - 16 houses with 20 cm walls, of which 50% are masonry with a 1-voxel mortar pattern;
   - slabs, windows with 1-voxel glass, partitions, furniture boxes, roofs.
3. **rubble**
   - 6 conical piles at about 50% packing;
   - randomly rotated boxes of 2–24 voxels, gravel and rebar;
   - 9 materials.
4. **foliage**
   - 25 trees with ridged bark and branches;
   - leaf-cluster canopies at 18% density inside clusters, 2 leaf materials;
   - grass.

**Formats (all lossless unless marked):**
- `ref`: the reference layout as described in §3.1.
- `B8P`: §1 item 2, plus chunk overhead of 8 + 128 + 4/brick bytes.
- `t64`: dubiousconst282 layout.
- `ESVO`: 4 B per node of size ≥ 2.
- `SVDAG`: Kämpe-style with 4³ 64-bit leaves and whole-scene per-level dedup.
- Material streams in DFS/Morton order: RLE at 3 B/run, and a per-512-voxel-block palette.

**Metrics:**
- "B/surf" is total bytes divided by surface voxels (occupied voxels with an empty 6-neighbour).
  Interior storage is included.
- "B/col" is bytes per 2.5 cm × 2.5 cm column.

### 4.2 Table A: storage, bytes per surface voxel (and KB per m²) [MEASURED]

| Format | terrain_grass | buildings | rubble | foliage |
|---|---|---|---|---|
| Dense 1 B, bounding box | 48.0 (400) | 39.3 (400) | 47.1 (400) | 34.0 (400) |
| **ref 64³→8³→8³, 1 B/voxel** | 14.30 (119) | 5.77 (58.7) | 6.79 (57.7) | 10.12 (119) |
| ref + hidden-brick collapse (lossy) | 6.70 (55.8) | 5.25 (53.5) | 6.77 (57.5) | 10.11 (119) |
| ESVO geometry only (no materials) | 14.07 (117) | 3.46 (35.2) | 3.27 (27.8) | 3.31 (38.9) |
| ESVO + 1 B material | 37.3 (311) | 9.14 (93.0) | 8.18 (69.5) | 6.35 (74.6) |
| 64-tree, 12 B nodes + 1 B/voxel | 28.1 (234) | 6.95 (70.7) | 6.18 (52.5) | 4.60 (54.1) |
| 64-tree with uniform pruning | 10.15 (84.5) | 3.28 (33.4) | 3.80 (32.3) | 2.89 (34.0) |
| B8P mask + raw 1 B per occupied voxel | 11.43 (95.2) | 3.87 (39.3) | 4.19 (35.6) | 3.19 (37.4) |
| B8P palette, dense indices | 3.47 (28.9) | 1.22 (12.4) | 2.22 (18.8) | 2.61 (30.7) |
| **B8P palette, rank-compacted indices** | **2.94 (24.5)** | **1.11 (11.3)** | **1.74 (14.8)** | **1.72 (20.3)** |
| B8P + brick dedup (content hash) | 2.31 (19.3) | **0.12 (1.2)** | 1.33 (11.3) | 1.69 (19.8) |
| SVDAG geometry only | 0.62 (5.2) | 0.03 (0.3) | 0.58 (4.9) | 1.02 (12.0) |
| SVDAG + materials, Morton RLE | 3.15 (26.3) | 0.90 (9.1) | 1.71 (14.5) | 2.28 (26.8) |
| SVDAG + materials, 512-block palette | 2.99 (24.9) | 0.61 (6.2) | 1.84 (15.6) | 1.49 (17.5) |
| SVDAG + 1 B materials | 23.9 (199) | 5.71 (58.1) | 5.48 (46.6) | 4.06 (47.7) |
| Disk: ref bricks + zstd-3 (tables raw) | 1.47 (12.2) | 0.46 (4.7) | 1.01 (8.5) | 1.37 (16.1) |
| **Disk: B8P + zstd-3, per 256³ region** | **0.83 (6.9)** | **0.09 (0.9)** | **0.65 (5.5)** | **0.69 (8.1)** |
| Disk: B8P + zstd-9 | 0.79 (6.5) | 0.09 (0.9) | 0.61 (5.2) | 0.67 (7.8) |

**Supporting counts** [MEASURED]:

| Count | terrain | buildings | rubble | foliage |
|---|---|---|---|---|
| Occupied voxels | 129.8 M | 38.8 M | 28.0 M | 24.0 M |
| Surface voxels | 5.59 M | 6.83 M | 5.70 M | 7.89 M |
| Mixed / uniform bricks | 148k / 139k | 72k / 32k | 72k / 16k | 148k / 17k |
| Bricks with palette size k = 1 / 2 / 3–4 / 5–8 | 2.5k / 107k / 26k / 14k | 31k / 22k / 19k / 0 | 11k / 13k / 39k / 8k | 11k / 115k / 22k / 0 |
| SVDAG 4³-leaf dedup ratio | 10.96 | 2104 | 3.25 | 2.07 |
| B8P mixed-brick dedup ratio | 1.49 | 26.9 | 1.31 | 1.03 |

**Reading Table A:**

- B8P beats the reference by 3.9× (rubble), 4.9× (terrain), 5.2× (buildings) and 5.9× (foliage),
  all lossless. It is still 2.3× smaller than the reference's *lossy* hidden-collapse variant on
  terrain.
- Rank compaction saves 9–34% over dense indices. The sparser the brick, the bigger the saving
  (foliage 34%).
- Palette compression is the main win: raw 1 B/voxel → palette gives 1.9–3.9×.
- SVDAG geometry is tiny, but once materials are added SVDAG+materials ≈ B8P (±20%), except for
  buildings. On buildings B8P with brick dedup is 0.12 B per surface voxel, 5× smaller than
  SVDAG+materials.
- Materials take 32–97% of SVDAG+material bytes with the best material coding per scene: terrain
  79%, buildings 95%, rubble 66%, foliage 32%. **This decides the far-field question in favour
  of B8P unless far LODs drop per-voxel materials** (benchmark B-FAR).
- Caveat: the content is synthetic. The terrain's 3% pebbles and strata turn 99.6k bricks into
  "full mixed" bricks, which is a pessimistic but plausible stand-in for texture-free material
  variation.

### 4.3 Table B: LOD levels and shell-only storage, B8P bytes per LOD-column [MEASURED]

Downsampling rule: a parent voxel is occupied if ≥ 2 of its 8 children are, and takes their
majority material (Aokana's density = 2 [READ]). "Shell" keeps only bricks that contain at least
one exposed voxel.

| Scene | LOD0 all / shell | LOD1 all / shell | LOD2 all / shell | LOD3 all / shell |
|---|---|---|---|---|
| terrain_grass | 15.7 / 7.3 | 10.7 / 5.8 | 10.1 / 6.2 | 7.5 / 6.5 |
| buildings | 7.2 / 6.3 | 6.4 / 6.4 | 6.0 / 6.0 | 4.7 / 4.7 |
| rubble | 9.5 / 9.3 | 6.9 / 6.9 | 6.3 / 6.3 | 4.0 / 4.0 |
| foliage | 13.0 / 13.0 | 8.5 / 8.5 | 7.4 / 7.4 | 5.7 / 5.7 |

**For LOD ≥ 1 the shell cost is 4.0–8.5 B per LOD-column.** I use about 7 B as the planning figure
[ESTIMATE].

### 4.4 Table C: edits and queries, one core [MEASURED]

Spheres centred `r/2` below the terrain surface; 200 edits per radius (40 for r = 80). Ranges are
over 3 runs. All three structures are verified identical afterwards: occupancy for all three,
materials for ref against B8P (1 M random probes).

| Radius (voxels / m) | Voxels removed per edit | Bricks touched per edit | **B8P Mvox/s** | ref Mvox/s | DAG (geometry only) Mvox/s | B8P µs per edit |
|---|---|---|---|---|---|---|
| 8 / 0.2 | 1,281 | 17 | **63–65** | 51 | 43–45 | 20 |
| 20 / 0.5 | 22,867 | 122 | **203–209** | 137–141 | 93–99 | 110 |
| 40 / 1.0 | 129,874 | 526 | **342–436** | 194–198 | 134–147 | 298–380 |
| 80 / 2.0 | 815,156 | 2,530 | **628–760** | 282–285 | 174–193 | 1,073–1,298 |

Point occupancy queries (4 M random points within ±24 voxels of the surface): **B8P 19–25 ns**,
ref 37–43 ns, DAG 29–32 ns.

**Notes:**

- **B8P carve path:**
  - a per-brick 512-bit sphere mask built from row spans;
  - `occ &= ~mask` (whole bricks freed when they become empty);
  - rank-preserving recompaction of palette indices.
- **ref carve path:** per-voxel byte writes, then a 512-voxel mask refresh, as `updateBrickMask`
  does.
- **DAG.** The "DAG" is a HashDAG-like global hash-consing table with per-chunk id pyramids. Its
  inner nodes are uncompressed `[u32; 8]` arrays and it carries **no materials and no GC**, so it
  is a lower bound on real DAG edit cost.
- **Conclusion.** Raw carving is not the bottleneck: a 2 m blast takes about 1 ms on one core.
  The budget goes to derived work (connectivity, SDF/normals, LOD parents, lighting invalidation,
  upload) and must be benchmarked (B-EDIT-2).

### 4.5 Table D: structural properties (theory)

| Property | ref 64³→8³→8³ + DF | B8P/SBT (proposed) | 64-tree | ESVO | SVDAG / HashDAG |
|---|---|---|---|---|---|
| Depth from chunk | 2 + brick | 2 (chunk → brick) + 4³ in-brick | log4 N (5 for 1024³) | log2 N | log2 N; Aokana: 6 per 256³ chunk |
| Stack needed | no | no | small (ancestor) | yes | yes |
| Bytes, non-uniform 8³ brick | 532 | 72–200 typical (header 4 + mask 64 if not full + 2k + ⌈n·b/8⌉) | 8 × 12 + n | ~4 × nodes + attributes | shared; materials separate |
| Empty skipping | Chebyshev distance, cube ≤ 8 cells + flat ≤ 15; must be repaired on insert | 512-bit masks at 2 levels with 4³ and 2³ coalescing; chunk-level distance only | 64-bit masks, coalescing | per node | per node |
| Edit, per voxel | O(1); insert pays the distance update (15³ entries) | O(1) mask op; recompaction O(512) per brick | O(depth) + pool split | O(depth) + relocation | O(depth) hash-cons + GC + attribute shift |
| Upload granularity | 2 KB pages, 512 B bricks | chunk header 136 B + 4 B/brick; payload 16 B granules, measured mean about 87–133 B per mixed brick | node arrays | pages | whole-level hash buckets |
| CPU/GPU identical layout | yes | yes | yes | yes | yes (HashDAG virtual pages) |
| Dedup | no | optional brick content-hash with copy-on-write | weak | no | intrinsic |

**Mean B8P mixed-brick payload, derived from Table A** [MEASURED]:

| Scene | Mean payload | Derivation |
|---|---|---|
| terrain | ~102 B | (16.44 MB − 1.15 MB refs − tables) / 148,433 |
| buildings | ~100 B | |
| rubble | ~133 B | |
| foliage | ~87 B | |

The reference layout uses 532 B.

### 4.6 Derived budgets [ESTIMATE]

**Clipmap ring cost.** Ring k spans radii [r_k, 2r_k] with r_k = r₀·2^k and voxel size s_k = s₀·2^k.

- LOD-columns per ring: π(4−1)r_k²/s_k² = 3π(r₀/s₀)². This is constant for every k.
- Taking a voxel of q pixels at the switch distance gives r₀ = 34 m / q (1440p).

| Tier | q | r₀ | Columns per ring | MB per ring at 7 B/column | Rings to 2.2 km | LOD0 disc (full interior, 15.7 B/col) | Total |
|---|---|---|---|---|---|---|---|
| LOW | 2 | 17 m | 4.4e6 | 30 | 7 | 23 MB | **≈ 235 MB** |
| MID | 1 | 34 m | 1.74e7 | 122 | 6 | 91 MB | **≈ 820 MB** |
| HIGH | 0.5 | 68 m | 7.0e7 | 487 | 5 | 365 MB | **≈ 2.8 GB** |

These figures assume whole rings are resident regardless of frustum and occlusion. Ray-driven
residency (GigaVoxels, Aokana's "~5% of the scene") could cut them substantially; benchmark
B-RES must measure that.

**CPU simulation window.** 128 m × 128 m at full detail: 16,384 m² × 1600 columns/m² ×
7.2–15.7 B = **190–410 MB**.

**Disk.** A full LOD0 bake at 0.6–5.2 B/column (B8P + zstd-3) comes to 3.8–33 GB for 4 km². Hence
the recommendation of a procedural base plus deltas (§6.11), or baking only LOD ≥ 1 and
generating LOD0 on demand. For comparison, the reference reports about 8 GB for 3.8 km² [READ],
using lossy collapse.

---

## 5. Novel combinations and original ideas

Novelty is stated honestly. "Combination" means known parts assembled for this use case.

- **N1. Mask-native palette bricks with a GPU-identical layout.** *(Combination; low risk.)*
  - Parts: 64-tree/VDB bitmasks, Minecraft-style palettes, Dado-style attribute decoupling.
  - Built so that the most frequent mutation (removal) is `occ &= ~mask` plus an O(512) index
    recompaction.
  - On AVX-512 a whole brick mask is **one zmm register**: carve is one `vpandnq`, counting is
    `vpopcntq`, and index compaction is `vpcompressb` (VBMI2, present on this Xeon and on AMD
    Zen 4/5).
  - Intel client CPUs since Alder Lake lack AVX-512 [RECALLED], so an AVX2 + BMI2 (PEXT/PDEP)
    path is required. PEXT/PDEP are microcoded and slow on AMD Zen 1/2 [RECALLED], so a scalar
    rank loop is needed there.
- **N2. In-brick 4³ blocking ("64-tree inside a brickmap").** *(Combination; low risk.)*
  - Bit order inside a brick is `block(2³) × voxel(4³)`, so each `u64` is a 4³ block and an 8-bit
    summary gives a 2³ skip. The same order applies at chunk level for bricks.
  - Rays get 64-tree-style coalesced skips without a stack, and physics AABB queries become `u64`
    ANDs.
- **N3. Mass-conserving re-rasterisation of rigid fragments.** *(Novel to my knowledge; medium
  risk.)* A fragment with N_m voxels of material m comes to rest at an arbitrary rotation. To bake
  it:
  1. Compute supersampled coverage of each candidate world voxel (e.g. 4³ samples).
  2. For each material, take exactly the top-N_m world voxels, with deterministic tie-break by
     Morton key and conflicts resolved in material order.

  This gives exact per-material voxel conservation, which the conservation goal requires; the
  reference's write-back does not.
  - Risks: small shape changes (one-voxel "creep"); cost O(N × 64 samples).
  - Benchmark: B-BAKE.
- **N4. Analytic-SDF edits writing an SDF residual.** *(Partly novel; medium risk.)* Destruction
  tools are SDF primitives: spheres, capsules, fracture planes and Voronoi cells. An edit writes
  occupancy plus, optionally, a 4-bit residual `clamp(sdf/voxel, ±1)` on the newly exposed voxels.
  - New fracture surfaces therefore come out smooth at no extra derivation cost.
  - Elsewhere smoothing is derived from occupancy at hit time.
  - Invariant: `sign(residual) == occupancy`, so the residual only refines position within the
    voxel.
  - Risk: the residual plane's storage is about +25–100% on shell bricks.
- **N5. Two-tier field: mutable SBT near, shallow per-chunk DAG far, rebuilt asynchronously.**
  *(Combination of Aokana and a brickmap; medium-high risk because it needs two traversal
  kernels and LOD seams.)*
  - Worth it only if B-FAR shows ≥ 2× VRAM savings at equal ray cost.
  - The likely win is far rings with per-brick (not per-voxel) material. For example, terrain
    LOD0 SVDAG geometry (3.47 MB) plus 2 B per brick (0.57 MB) is about 4.0 MB, against 16.4 MB
    for B8P [MEASURED inputs, ESTIMATE combination].
- **N6. Content-addressed brick dedup with copy-on-write, applied at encode/stream time.**
  *(Combination; low risk.)*
  - Measured gains: 26.9× on procedural masonry, 1.3–1.5× on terrain/rubble, ~1.0× on foliage.
  - The GPU never needs refcounts: the CPU owns sharing and allocates a private copy before the
    first edit.
- **N7. GPU payload COW with fence-delayed free.** *(Standard practice; low risk.)*
  - Every edited brick payload goes to a new pool location and the 4-byte ref is flipped after
    upload. The old payload is freed after the frames-in-flight fence.
  - The GPU never sees a torn brick, and CPU workers can read old data lock-free. The reference
    achieves the same with fixed pools.
- **N8. Bit-parallel connectivity on occupancy masks.** *(Combination, cf. NanoVDB 2026's
  bit-parallel topology ops; medium risk.)*
  - Detached-fragment detection is a 6-connected flood fill done as shift-and-mask dilation on
    512-bit bricks (≤ 22 iterations inside a brick), with 64-bit face masks across bricks.
  - It feeds the structural-integrity domain directly.

---

## 6. Recommended design

### 6.1 Units and addressing

- `VOXEL = 0.025 m`, a const generic in the core crate so 2.0 cm builds are possible. World
  voxel coordinates are `IVec3` (i32).
- `ChunkKey = IVec3 >> 6`; `BrickKey = IVec3 >> 3`.
- The simulation never stores pool slot IDs. Persistent identity is always a spatial key or a
  fragment ID.
- Iteration order for any simulation-visible loop is the Morton order of keys (Q9).

### 6.2 Brick payload (byte layout, little-endian, 4-byte aligned, CPU = GPU)

```
u32 header : palette_len:8 | idx_bits_log2:3 (0,1,2,4,8,16 -> code 0..5, 7 = none) | full:1 | has_sdf:1 | rsv:19
[u64; 8] occ   : omitted if full; bit i = block(2x2x2)*64 + x4 + 4*z4 + 16*y4   (N2 layout)
[u16; k] palette (padded to 4 B)
[u32; ...] indices of occupied voxels in rank order, packed little-endian at idx_bits (pow2: never straddles a u32)
```

- **Lookup:** rank = Σ popcount over earlier blocks + popcount(block & below). That is at most 7
  popcounts; a prefix-count byte array could be added later if profiling demands it.
- **Size classes:** 16-byte granules in 64 KiB pages with segregated free lists. Allocation is
  deterministic (LIFO per class), although slot IDs are never simulation-visible anyway.

### 6.3 Chunk node (64³)

```
u32 flags | lod:4 | uniform_mat:16 ... ; u32 brick_ref_base; u32 edit_version; u32 rsv
[u64; 8] nonempty_brick_mask   (N2 order over bricks)
[u64; 8] full_brick_mask       (full bricks: shadow rays and physics stop without payload fetch)
[u32; popcount(nonempty)] brick_ref : bit31=uniform -> material in low 16 bits; else payload offset (16 B units, 31 bits = 32 GiB)
```

The chunk entry itself is either "empty with Chebyshev distance d (0–15 chunks)", "uniform
material", or a pointer to this node.

### 6.4 Top level

- **GPU:** for each LOD k, a toroidal 3-D table of 8-byte chunk entries. Example: 128 × 32 × 128
  entries = 4 MB per level; dimensions are set by tier. Indexing is `(chunk_coord mod dims)`, with
  a stored chunk coordinate tag for validity.
- **CPU:** a `BTreeMap<ChunkKey(Morton), ChunkSlot>` per loaded LOD. It is ordered, so iteration
  is deterministic. A flat array window around the camera serves O(1) hot-path access.

### 6.5 Traversal sketch (GPU; the renderer domain owns the details)

1. Ray in camera-relative chunk space, octant-mirrored (dubiousconst282 trick).
2. **Chunk table level.** Empty: leap the stored Chebyshev cube. Uniform: hit.
3. **Chunk node level.** Test the 2³ summary, then the 4³-brick `u64`, then the brick bit. Skip
   empty 4³ groups or single bricks with an exact AABB exit and a clamped neighbour position
   (robustness per dubiousconst282). A full-brick bit means a hit with no payload fetch.
4. **Brick level.** The same scheme on the voxel mask.
5. **At the hit:** fetch the palette index and the material, then compute the smooth surface
   (§6.8).

There is no stack. Per-ray state is position, t, the current chunk entry, and (optionally) a
cached brick offset.

**LOD selection.** Each ray starts at the finest LOD whose ring contains the sample point. When it
crosses into a coarser ring it continues in that ring's table, with dithered transition bands.

### 6.6 Edit pipeline (CPU-authoritative)

1. Gameplay and simulation emit `EditOp`s into a per-tick queue. Each op carries a sequence
   number.
2. Ops are bucketed by `ChunkKey` and applied in parallel per chunk. Within a chunk, ops apply in
   sequence order, so the result is independent of thread count.
3. Each op returns exact per-material removed and added counts (mass ledger) and a sorted dirty
   brick list.
4. Derived jobs run off the dirty list:
   - LOD parents: geometric series ≤ 1/7 extra;
   - connectivity (N8);
   - SDF residual;
   - lighting and GI invalidation keyed by `edit_version`.
5. Upload: COW payloads go into the staging ring, then chunk-ref patches are applied at the frame
   boundary (N7).

**Upload size per edit.** At about 110 B mean per brick, a 1 m blast touching 526 bricks uploads
about 58 KB. At PCIe speeds this is negligible next to the CPU work.

### 6.7 LOD construction

- Rule: parent occupied iff ≥ 2 of 8 children are occupied; parent material = the children's
  majority material. This is a render-only approximation, so it does not need to conserve mass.
- LOD bricks for regions outside the simulation window are **shell-only**.
- Rebuild is lazy, triggered when an edited region becomes visible at that LOD or when a far
  edit happens.
- Each LOD brick may carry a 1-byte "coverage" value to reduce distant shimmer in combination
  with TAA (renderer domain).

### 6.8 Smooth surfaces

- **Default: derived at hit time** (option (a) in §3.8). The surface normal comes from the
  occupancy gradient over a 3³ (MID) or 5³ (HIGH) neighbourhood. An optional implicit
  surface comes from a box-filtered occupancy field, evaluated only for the hit voxel and its
  neighbours.
- **Opt-in plane: SDF residual (option (b), N4).** One 4-bit value per exposed voxel, plus a
  64-byte exposed mask per shell brick. Written by worldgen and SDF tools, and kept in a separate
  attribute pool keyed by brick.
- Physics uses the same gradient or residual for smooth contact normals.

### 6.9 Attribute and simulation planes

These are separate sparse pools addressed by `BrickKey`, allocated only where active:

| Plane | Contents |
|---|---|
| Damage / temperature | `u8` per voxel, dense 512 B per active brick |
| Fluid fill / granular state | `u8` per voxel; owned by the simulation domain |
| SDF residual | see §6.8 |

The geometry stream that rays and physics walk never grows because of simulation state.

### 6.10 Rigid fragments and moving voxel objects

- Each fragment has a local SBT: its own small chunk/brick table in the same payload pools, a
  local bounding box, a transform (from the physics domain), mass properties, and per-material
  counts.
- Fragments of 8³ or smaller are a single brick.
- Rendering: an instance BVH over fragment OBBs. With hardware RT, AABB procedural primitives;
  otherwise a software TLAS.
- At rest: bake back with N3 (mass-conserving), or stay an object if baking would violate
  constraints.
- Characters: per-bone rigid local grids (as in the reference) are compatible. Skinned voxel
  deformation is out of scope here.

### 6.11 Disk and streaming

- **Region = 256³ voxels at each LOD** (a constant voxel count, so load cost is constant per
  region at every LOD).
- Payload: the B8P bytes of the region's chunks, zstd-compressed (measured 2.5–12× over raw B8P;
  §4.2). A later option is CSGV-style label coding (rANS with global frequency tables, 1–3% of raw
  label volumes per its authors).
- **Base layer:** either regenerated deterministically from the world seed (worldgen domain;
  benchmark B-GEN) or baked for LOD ≥ 1.
- **Delta layer:** edited regions are written as full compressed regions in an overlay journal.
  A save file therefore scales with destruction, not with world size.

### 6.12 Interfaces (Rust sketch)

```rust
pub type MaterialId = u16;               // 0 = empty
pub struct BrickOcc(pub [u64; 8]);       // N2 bit order

pub trait VoxelQuery {
    fn material(&self, p: IVec3) -> MaterialId;
    fn brick_occupancy(&self, b: BrickKey) -> BrickView<'_>;          // Empty | Uniform(m) | Mixed(&payload)
    fn overlap(&self, aabb: IAabb, filter: MatFilter) -> OverlapSummary; // any / count per material
    fn raycast(&self, ray: &Ray, t_max: f32, filter: MatFilter) -> Option<VoxelHit>;
}
pub enum EditOp {
    Carve { shape: SdfShape, filter: MatFilter },
    Fill  { shape: SdfShape, mat: MaterialId, replace: MatFilter },
    ExtractFragment { voxels: FragmentSelection },     // world -> fragment SBT
    BakeFragment { id: FragmentId, pose: Pose },       // N3
}
pub struct EditReport { pub removed: MatCounts, pub added: MatCounts, pub dirty: Vec<BrickKey> /* Morton-sorted */ }
pub trait VoxelStore: VoxelQuery {
    fn apply(&mut self, tick: u64, ops: &[EditOp]) -> EditReport;   // deterministic, parallel by chunk
    fn stats_json(&self) -> serde_free::Json;                       // machine-readable inspection
    fn gpu_delta(&mut self) -> GpuDelta;                            // payload uploads + ref patches
}
```

**This domain provides:**

- the query and edit API above;
- exact mass ledgers;
- dirty sets with edit versions;
- GPU buffers: payload pool, chunk nodes, clipmap tables;
- LOD shells;
- fragment SBTs;
- JSON statistics.

**This domain needs:**

- **Physics:** fragment transforms and rest events.
- **Worldgen:** a deterministic chunk generator.
- **Rendering:** the traversal kernel and its residency feedback.
- **GI:** consumption of `edit_version` invalidations.

---

## 7. Proposed benchmark experiments

| ID | Question | Method | Runs here? |
|---|---|---|---|
| B-REP-1 | Bytes per surface voxel and per column, all formats, on *engine* worldgen content | Port the §4.1 prototype into the repo bench harness. Run on 3–5 seeds of real worldgen output plus post-destruction snapshots. Report the Table A schema as JSON. | CPU |
| B-REP-2 | Does rank compaction or a prefix-count byte array pay off? | Measure the size delta, plus lookup ns on CPU and GPU-equivalent ALU counts | CPU (size); GPU (time) |
| B-EDIT-1 | Carve/fill throughput across 1–4 threads and SIMD paths (scalar, AVX2+BMI2, AVX-512 VBMI2) | The §4.4 harness extended with fill, plane fractures and multi-op batches; check thread-count determinism by hashing the result | CPU |
| B-EDIT-2 | End-to-end cost of a 5 M-voxel collapse: carve + connectivity (N8) + LOD parents + SDF residual + upload staging | Scripted building collapse; time each stage | CPU (GPU upload time needs a GPU) |
| B-TRAV-1 | Steps and memory touches per ray: ref distance-leaping vs SBT masks vs 64-tree vs shallow DAG | CPU tracer with counters (iterations, distinct 64 B lines, dependent loads) on primary and shadow ray sets from fixed cameras | CPU (counts only) |
| B-TRAV-2 | GPU ms per frame for primary + 1 shadow ray at 1440p, LOW/MID/HIGH | Vulkan compute kernels for each format on the same scenes; GPU timestamps | Needs a real GPU (lavapipe only checks image equality with the CPU tracer) |
| B-FAR | Is a shallow DAG plus per-brick material ≥ 2× smaller than SBT shells for rings ≥ 2 at equal ray cost? | Encode rings with both; measure MB and B-TRAV-2 cost | CPU (size); GPU (time) |
| B-RES | How much does ray-driven residency save against full-ring residency? | Record per-brick "touched" bits over camera paths (CPU tracer) and compute the working set | CPU (approximate); GPU (real) |
| B-SMOOTH | Is derived smoothing good enough, or is the SDF residual needed? | Render reference SDF scenes; compare normal error (degrees) and silhouette error (px) for (a) derived 3³/5³, (b) 4-bit residual, (f) fine bricks | lavapipe (correctness and image metrics); GPU for cost |
| B-BAKE | N3: shape error and cost of mass-conserving bake-back | Random rotated fragments; measure Hausdorff error, IoU and ms; assert exact counts | CPU |
| B-CONN | Bit-parallel connectivity throughput | Flood fill over 10⁶–10⁸ voxels against a scalar BFS reference | CPU |
| B-DISK | zstd vs CSGV-style rANS: ratio and decode GB/s per region | Encode Table A regions | CPU |
| B-GEN | Can deterministic regeneration replace stored LOD0 at walking and vehicle speeds? | Generator voxels/s against streaming demand (e.g. 2 × 64 m × 10 m/s × band height) | CPU |
| B-QUERY | Physics queries: point, AABB-any, AABB-count, swept sphere | Random and coherent query sets; ns per query | CPU |

---

## 8. Risks and open questions

1. **GPU traversal speed is unproven** (no GPU here). Stackless mask traversal is expected to
   match or beat the 64-tree (fewer levels) and the reference (no distance-repair work, similar
   step counts). B-TRAV-2 may show grazing-ray step explosions near large flat surfaces, as both
   the reference and dubiousconst282 observe. Mitigation: keep the chunk-level Chebyshev distance
   plus the reference's flat 2-D leap at chunk level.
2. **Variable-size payloads fragment the GPU pool** under sustained destruction. A compacting
   defragmenter (move payload, then COW the ref flip) is needed; its cost is not measured.
3. **Palette churn.** Fills that add new materials grow k and force re-encoding at a higher bit
   width; palettes may also accumulate dead entries. Periodic re-encode is O(512).
4. **Smoothness.** Derived smoothing may round masonry edges. The SDF residual plane adds memory.
   Open until B-SMOOTH.
5. **Far-field memory on LOW.** The full-ring estimate is about 235 MB at q = 2, which is fine;
   at q = 1, 820 MB is tight. Ray-driven residency or N5 may be needed.
6. **Disk size** if LOD0 must be baked: 3.8–33 GB for 4 km². This depends on worldgen
   determinism and speed (B-GEN).
7. **Mass conservation** across LOD (approximate by design) versus simulation (exact).
   Simulation must only ever read LOD0.
8. **Representative content.** All numbers come from synthetic scenes. Real worldgen with
   texture-free material variation may push palettes to k = 5–16 (4-bit indices), roughly
   doubling the index bytes.
9. **SIMD availability.** AVX-512 is absent on Intel client CPUs since Alder Lake [RECALLED].
   Every hot path needs scalar, AVX2 and AVX-512 versions with an equivalence test.
10. **Literature gaps.** HashDAG's edit timings, Dado's palette rates and the Transform-aware
    SVDAG details were seen only as snippets or recalled. Verify them before citing numbers in an
    ADR.

---

## 9. References

1. yoshie3000/voxel-engine. [READ] Files: `docs/ARCHITECTURE.md`, `README.md`,
   `src/world/VoxelWorld.{h,cpp}`, `src/world/WorldStream.h`, `shaders/common.glsl`.
   https://github.com/yoshie3000/voxel-engine
2. "AI Wrote Its Own Voxel Engine in 2 Days". [NOT WATCHED; the repo was used instead]
   https://www.youtube.com/watch?v=UZ0Gs95shx0
3. dubiousconst282, "A guide to fast voxel ray tracing using sparse 64-trees", 2024. [READ via
   the post's markdown source at raw.githubusercontent.com/dubiousconst282/dubiousconst282.github.io]
   https://dubiousconst282.github.io/2024/10/03/voxel-ray-tracing
4. Fang, Wang & Wang, "Aokana: A GPU-Driven Voxel Rendering Framework for Open World Games",
   PACMCGIT 8(1), 2025. [READ full text] https://arxiv.org/abs/2505.02017
5. Arbore et al., "Hybrid Voxel Formats for Efficient Ray Tracing", 2024. [READ full text]
   https://arxiv.org/abs/2410.14128
6. Villanueva, Marton & Gobbetti, "Symmetry-aware Sparse Voxel DAGs (SSVDAGs) for
   compression-domain tracing of high-resolution geometric scenes", JCGT 6(2), 2017. [READ in
   part] https://jcgt.org/published/0006/02/01/
7. Villanueva, Marton & Gobbetti, "SSVDAGs", i3D 2016. [SNIPPET]
   https://www.crs4.it/vic/data/papers/i3d2016-symmetry-dags.pdf
8. Kämpe, Sintorn & Assarsson, "High Resolution Sparse Voxel DAGs", SIGGRAPH 2013. [RECALLED +
   secondary READ] https://www.cse.chalmers.se/~uffe/HighResolutionSparseVoxelDAGs.pdf
9. Laine & Karras, "Efficient Sparse Voxel Octrees", i3D 2010. [RECALLED + via ref 3]
   https://research.nvidia.com/publication/2010-02_efficient-sparse-voxel-octrees
10. Careil, Billeter & Eisemann, "Interactively Modifying Compressed Sparse Voxel
    Representations", CGF 39(2), 2020. [README READ; paper RECALLED]
    https://diglib.eg.org/handle/10.1111/cgf13916 ; https://github.com/Phyronnaz/HashDAG
11. Molenaar & Eisemann, "Editing Compressed High-resolution Voxel Scenes with Attributes",
    CGF 42(2), 2023. [SNIPPET] https://diglib.eg.org/handle/10.1111/cgf14757
12. Molenaar & Eisemann, "Editing Compact Voxel Representations on the GPU", PG 2024. [SNIPPET]
    https://repository.tudelft.nl/record/uuid:679f8e10-7b29-4d6a-b1fc-1d6e49f13a98
13. Molenaar & Eisemann, "Transform-Aware Sparse Voxel Directed Acyclic Graphs", PACMCGIT 8(1),
    2025. [SNIPPET]
    https://research.tudelft.nl/en/publications/transform-aware-sparse-voxel-directed-acyclic-graphs/
14. Dado, Kol, Bauszat, Thiery & Eisemann, "Geometry and Attribute Compression for Voxel Scenes",
    CGF 35(2), 2016. [SNIPPET + RECALLED] https://diglib.eg.org/handle/10.1111/cgf12841
15. Dolonius, Sintorn, Kämpe & Assarsson, "Compressing Color Data for Voxelized Surface
    Geometry", i3D 2017. [READ as summarised in ref 4; original RECALLED]
    https://doi.org/10.1145/3023368.3023381
16. van der Laan et al., lossy SVDAG geometry compression, i3D 2020 (code). [SNIPPET]
    https://github.com/RvanderLaan/SVDAG-Compression
17. Crassin, Neyret, Lefebvre & Eisemann, "GigaVoxels", i3D 2009. [RECALLED]
    http://maverick.inria.fr/Publications/2009/CNLE09
18. Hoetzlein, "GVDB: Raytracing Sparse Voxel Database Structures on the GPU", HPG 2016.
    [RECALLED] https://github.com/NVIDIA/gvdb-voxels
19. Museth, "VDB: High-resolution sparse volumes with dynamic topology", TOG 2013. [RECALLED]
    https://research.dreamworks.com/wp-content/uploads/2018/08/Museth_TOG13-Edited.pdf
20. Museth, "NanoVDB", 2021. [SNIPPET]
    https://research.nvidia.com/labs/prl/nanovdb/nanovdb2021.pdf
21. Sifakis et al., "Dynamic GPU Voxel Grids and Voxel-sequential Processing in NanoVDB", 2026.
    [READ abstract] https://arxiv.org/abs/2611.08665
22. Zellmann et al., "GPU Volume Rendering with Hierarchical Compression Using VDB", 2025.
    [READ abstract] https://arxiv.org/abs/2504.04564
23. Piochowiak & Dachsbacher, "Fast Compressed Segmentation Volumes for Scientific
    Visualization", 2023. [READ abstract] https://arxiv.org/abs/2308.16619
24. Piochowiak et al., "Volcanite", 2026. [READ abstract] https://arxiv.org/abs/2609.36898
25. Nießner et al., "Real-time 3D Reconstruction at Scale using Voxel Hashing", TOG 2013.
    [RECALLED] https://doi.org/10.1145/2508363.2508374
26. van Wingerden, "Real-time ray tracing and editing of large voxel scenes", TU Delft MSc thesis,
    2015. [RECALLED; cited in ref 5] (no URL verified)
27. Majercik, Crassin, Shirley & McGuire, "A Ray-Box Intersection Algorithm and Efficient Dynamic
    Voxel Rendering", JCGT 7(3), 2018. [RECALLED; summarised in ref 4]
    https://jcgt.org/published/0007/03/04/
28. Amanatides & Woo, "A Fast Voxel Traversal Algorithm for Ray Tracing", Eurographics 1987.
    [RECALLED] (cited in ref 5)
29. AMD FidelityFX Brixelizer: sparse distance-field 8³ bricks in cascades. [SNIPPET]
    https://gpuopen.com/fidelityfx-brixelizer/ ;
    https://gpuopen.com/gdc-presentations/2024/GDC2024_GI_with_AMD_FidelityFX_Brixelizer.pdf
30. Gustafsson, Voxagon blog, "Year summary" 2024 (sparse 8³ chunks with a 3-D bitmap; Teardown
    dense grids). [SNIPPET] https://blog.voxagon.se/2024/12/29/year-summary.html
31. Ju, Losasso, Schaefer & Warren, "Dual Contouring of Hermite Data", SIGGRAPH 2002. [RECALLED]
    https://doi.org/10.1145/566654.566586
32. Silverman, Voxlap (RLE column voxels). [RECALLED] http://advsys.net/ken/voxlap.htm
33. Baert, Lagae & Dutré, "Out-of-core construction of sparse voxel octrees", HPG 2013.
    [RECALLED; cited in ref 5] https://doi.org/10.1145/2492045.2492048
