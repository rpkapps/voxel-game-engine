# 05: World streaming and memory management

Phase-1 research report, streaming and memory domain. Date: 2026-12-15. Repo commit when written:
`74abd60`. Scope: where voxel data comes from (generation, caches, saves), how it gets to RAM and
VRAM, and how it is laid out, budgeted, evicted, uploaded and persisted, for worlds of 10^12 to
10^14 logical voxels at 1 to 2.5 cm.

The voxel format itself (the B8P brick, the 64³ chunk node, toroidal per-LOD chunk tables) belongs
to report 01. The traversal kernel belongs to report 02. This report treats both as given and
designs everything around them.

**Evidence legend** (the same as report 01):

- **[READ]**: I read the source in this session.
- **[SNIPPET]**: I saw only an abstract, a README excerpt or a search snippet.
- **[RECALLED]**: from memory, not verified here.
- **[MEASURED]**: produced by the throwaway prototype in §7.1, on this machine.
- **[ESTIMATE]**: arithmetic with the derivation shown.

**Measurement machine.** 4 vCPU Intel Xeon @ 2.30 GHz, 15 GB RAM, Rust 1.97.0, release build.
The prototype is scalar Rust and does not use AVX-512. This is a shared cloud VM: identical runs
varied by up to 2.5× in multi-threaded throughput (under 20% single-threaded), so ranges are
reported. GPU numbers cannot be
measured here.

---

## 1. Summary and recommendation

**Recommendation: "seed + journal" worlds.** The authoritative world is two things:

- a deterministic generator, identified by (seed, generator hash, world plan);
- an append-only journal of edits.

Everything else is disposable derived data: disk caches, RAM copies and VRAM pools. A
budget-driven clipmap residency manager streams it into a GPU pool that allocates one block per
64³ chunk.

1. **Three sources, composed per chunk.**
   - **Base:** a chunk-local pure generator, `gen(seed, lod, key) → chunk image`.
   - **Cache:** an LRU-bounded on-disk cache of compressed generated chunk images. It can be
     deleted at any time.
   - **Delta store:** brick-granular differences against the base, plus deltas for the LOD
     pyramid, journaled.

   Disk use scales with how much has been destroyed and built, not with world size. A pristine
   16 km² world costs 0 bytes beyond the executable. By comparison:
   - the reference engine bakes everything: 36.6 GB for 3.8 km² [READ];
   - a full bake in our format would be about 5–11 GB/km² at 2.5 cm and 33–68 GB/km² at 1 cm
     [ESTIMATE, §4.4].
2. **Generation is deterministic by construction.**
   - Each chunk evaluates every feature that can reach it, in a canonical global order ("gather"
     pattern).
   - Noise uses integer lattices.
   - Generation paths use no libm transcendentals and no float reductions.
   - Measured: identical output hashes for 1, 2 and 4 threads and for reversed job order, at
     LOD 0 to 3. Chunked LOD0 output matches a monolithic reference generator with **0 mismatches
     in 9,437,184 voxels**, including grass blades that cross chunk borders [MEASURED].
3. **Coarse LODs are generated directly, not downsampled from LOD0.** Cost per m² falls 5.5 to 8.7×
   per level (LOD0 318–347 m²/s per core, LOD3 89k–109k m²/s per core) [MEASURED]. Far rings are
   therefore cheap and the far field never needs LOD0.
4. **LOD0 generation is the bottleneck.** At MID quality a sprint at 8 m/s brings in about
   1,100 m² of LOD0 per second, which is 3.2–3.5 of this machine's cores with the unoptimised
   prototype generator. All levels together need 4.3–4.6 cores [MEASURED + ESTIMATE]. Pure
   generate-on-demand is not enough on its own. The design therefore adds:
   - the cache;
   - velocity prefetch;
   - a speed-adaptive LOD0 radius (N2);
   - pre-generation on idle cores (N6);
   - lossless hidden-brick deferral (N1).
5. **N1: lossless hidden-brick deferral.** A brick that is completely full, and whose neighbours
   are full too, is stored as a "procedural-pending" uniform reference. Its materials are
   generated only when an edit exposes it. Measured on terrain:
   - mixed bricks −53%;
   - chunk bytes in RAM and VRAM −44% (16.9 → 9.5 B per 2.5 cm column);
   - compressed bytes −16%;
   - generation time unchanged within VM noise;
   - 0 non-solid voxels in 7,336 deferred bricks.

   This is the reference engine's lossy `collapseHidden`, made lossless by regenerability.
6. **GPU memory.**
   - **Allocation unit:** one *chunk blob* (chunk node plus its brick payloads, contiguous).
   - **Allocator:** an O(1) TLSF / OffsetAllocator-style allocator over fixed 128 MiB segments,
     allocated once at startup.
   - **Edits:** copy-on-write blobs, published by a table patch; the old block is freed after the
     frames in flight retire.
   - **Measured** over a 24 km streaming walk with fast travel and destruction:

     | Allocator | Overhead |
     |---|---|
     | Best-fit chunk blobs (TLSF-class policy) | 1.5–3.4% (worst moment 6.2%) |
     | Power-of-two buddy | 44–46% |
     | Per-brick slab | 1.0–5.6% |

     A reference-style fixed 512 B per brick needs **4.2–4.3× the bytes** of B8P chunk blobs
     [MEASURED].
7. **Disk.**
   - Pack files: append-only 64 MiB segments, a footer index, and one independently decodable
     compressed frame per 256³ region (per-chunk frames cost 2–12% more [MEASURED]). There is not
     one file per region.
   - Reads use positional `read_at` on a small I/O thread pool. There is no mmap on the streaming
     path; io_uring is an optional backend for later.
   - The decompressed chunk image is byte-identical to the GPU blob, so there is no transcode
     step.
8. **Codec.** zstd level 3 (C libzstd through the `zstd` crate), applied to a stream-split
   region image with one frame per 256³ region.
   - On B8P regions of report 01's scenes: ratio 2.9–5.2 on natural content (33 on the synthetic
     buildings scene), decode 0.8–1.2 GB/s per core [MEASURED].
   - LZ4 files are 42–72% larger and only 1.1–2.4× faster to decode on this data.
   - The pure-Rust `ruzstd` decoder is 3.9–5.5× slower.
   - My order-0 rANS coder loses to zstd on every scene.
   - **Do not write our own compressor now.**
9. **Budgets.**
   - Full clipmap windows to 2.2 km of terrain-like content at 2.5 cm need about **0.37 GB (LOW,
     q = 2), 1.3 GB (MID, q = 1) and 4.5 GB (HIGH, q = 0.5)** of VRAM, including 10% slack
     [ESTIMATE from measured bytes per column].
   - Annular rings would save 25% of the ring bytes, at the cost of 25% more intake.
   - Residency is budget-driven. When the pool is full the manager coarsens the far rings by
     raising q. It never silently drops an edit, which is what the reference engine does when
     its pool is full [READ].
10. **Bandwidth.** Intake is I = 8v/(q·θ·s₀) LOD-columns per second.
    - Sprinting at MID that is 3.5 M columns/s ≈ 33 MB/s of chunk images, about 7 MB/s from
      disk.
    - At 1 cm voxels intake rises 2.5×. The resident set barely changes: the same columns per
      level, plus one or two levels (+0.17–0.33 GB at MID). A fully baked world grows 6.25×.

---

## 2. Requirements derived from the goals

| # | Requirement | Derivation / source |
|---|---|---|
| S1 | Streaming must keep up with walking at 1.5 m/s, sprinting at 6–10 m/s, riding at 15–20 m/s and driving at 30–40 m/s. Flight is handled by altitude-based LOD (S9). | Goals: seamless open worlds, multiple genres. Speeds are typical game values [ESTIMATE]. |
| S2 | No holes, ever. A missing chunk at level k is always covered by its resident level-(k+1) parent. The coarsest levels are resident before any finer one. | "Seamless"; the virtual-texturing fallback rule [SNIPPET Barrett]. |
| S3 | Near-instant loading. After fast travel the first frame comes within ≤ 0.5 s at coarse detail, and full detail within the ~1 s player-control window (cached) or ≤ 3 s (never visited). | Goal "near-instant loading"; targets are proposals for `ACCEPTANCE.md`. |
| S4 | VRAM for world geometry: LOW ≤ 0.5 GB, MID 1–2 GB, HIGH 4–8 GB. RAM for streaming: LOW ≤ ~0.6 GB. | Report 01 Q7/Q8. |
| S5 | Frame-time stability. The main thread does O(1) bookkeeping per frame; I/O, decode and generation run on workers in ≤ 2 ms preemptible jobs; GPU upload has a per-frame byte budget. | Performance goal "consistent frame rates during extreme destruction". |
| S6 | Every edit persists across sessions and crashes, with the loss window ≤ 1 s. Saves are atomic. | Goal "persistent evolving worlds". The reference discards edits at the next launch [READ]. |
| S7 | Simulation determinism is independent of streaming. A chunk's content is bit-identical whether it was generated, read from cache or received; simulation never observes "not loaded". | AGENTS.md rule 4. |
| S8 | Edits anywhere, including far from the camera (artillery, collapse cascades). LOD0 is materialized on demand for the edit footprint, and the LOD pyramid is updated. | Goal "everything destructible". The reference allows edits only in loaded regions [READ]. |
| S9 | Logical extent ≥ 10^13 voxels: i32 voxel coordinates (±53,687 km at 2.5 cm). Top-level structures scale with the *resident* set, never with world size. | Report 01 Q3. The reference's dense table is O(world), see §3.1. |
| S10 | Hot reload of the generator. The cache is keyed by generator hash; deltas survive a generator change. | AI-native goal. |
| S11 | Machine-readable inspection. Every stage emits JSON counters and latency histograms. | AGENTS.md. |
| S12 | Minimal dependencies and fast compiles. Every crate in this domain needs justification; the candidates are a compression codec and an optional io_uring backend. | AGENTS.md rule 6. |

---

## 3. Survey of approaches

### 3.1 The reference engine (`yoshie3000/voxel-engine`) [READ]

I read `src/world/WorldStream.{h,cpp}`, `VoxelWorld.{h,cpp}`, `Renderer::syncWorldEdits`,
`Options.h`, `WorldGen.{h,cpp}` (`generate`, `generateRegion`), the README, `docs/ARCHITECTURE.md`,
`docs/GOTHIC.md` and `wiki/index.html`.

**Mechanics.**

- **Three forms per region.** A region is a 25.6 m column of 16×16 coarse cells in two vertical
  layers. It is held in one of three forms:
  - **full:** bricks resident, within 66 m;
  - **far:** each 20 cm brick collapsed to one material if ≥ 64 of its 512 voxels are set
    (`farEntry`), within 170 m;
  - **distant:** each 1.6 m cell collapsed to its most common *top* material if ≥ 128 of its
    512 bricks are set (`distantEntry`).
- **Files.** `regions.bin`, `far.bin` and `index.bin` are zstd level 3 in 4 MiB chunks
  (`writePacked`).
- **Loading pipeline.** One worker thread reads a region into free runs of a fixed brick pool.
  The main thread then:
  1. uploads up to 5 MB per frame with `glBufferSubData`, in coalesced runs (one call costs about
     25 µs on the M4, per a comment in the code);
  2. flips 192 page entries per frame.

  Budgets shrink to 20% after a frame slower than 12 ms.
- **Fixed pools.** Pools are allocated once and never move, so workers read them without locks.
- **Region records** name coarse cells, not pool slots.

**Good ideas worth keeping:**

- fixed, never-moving pools;
- slot-independent disk records;
- two-phase *upload, then publish*;
- frame-time-adaptive budgets;
- coalesced uploads;
- hidden-brick collapse;
- generation that is independent per coarse cell (work-stealing over an atomic counter, with
  output into per-cell slots, so the result is deterministic).

**Weaknesses, quantified:**

1. **The top-level table is O(world).** `VoxelWorld::init` allocates `coarse` for the whole
   94,208 × 5,760 × 94,208-voxel grid: 1,472 × 90 × 1,472 = **195,010,560 u32 = 780 MB of RAM,
   and the same again as a GPU texture buffer**, plus 195 MB of `coarseLive`. That is about 1.75 GB
   before a single brick. A 16 × 16 km world at the same height would need about 36 GB.
   - The code itself warns when the table exceeds the GPU's texel limit (`Renderer.cpp`).
   - This violates S9. A clipmap or toroidal table is O(resident).
2. **Serial pipeline.**
   - `update()` returns early while any region is in flight (`if (busy) return;`). Only one
     region is ever between disk and GPU, so throughput is 1 / (read + decode + upload + flip
     latency).
   - Priority is weighted distance only: no velocity, no frustum, no visibility.
   - A full scan of all 16,928 regions runs every 64 frames.
3. **Edits are not persistent, and can be lost.**
   - Edited regions are written to `overlay_*.bin` only when they leave, and every overlay is
     **deleted at the next `open()`** ("for this session only").
   - Only loaded land can be edited (`if (!(coarseLive[ci] & 1)) return;`).
   - **When the pool is full an edit is silently dropped** (`addBrick` returns 0, then `return`).
     The game gates edits on `editHeadroom()`. Both violate S6, S8 and mass conservation.
4. **Memory.**
   - Defaults: 3.4 M bricks × 512 B = 1.74 GB ("about 1.8 GB each" for RAM and GPU) plus 420 k
     pages × 2 KB ("about 1.7 GB with the GPU's copy") [READ `Options.h`].
   - With the coarse table that is roughly 3.3 GB of VRAM for world data, at 1 B per voxel
     regardless of content.
   - Report 01 measured that this layout is 3.9–5.9× larger than B8P. My allocator trace measures
     4.2–4.3× (§4.5).
5. **Lossy far field.** There is no LOD between 20 cm and 1.6 m, and LOD switches are pure
   distance pops. The docs list distant shimmer and "no mips" as known gaps.
6. **Pre-generation cost.** The full island took **4,437 s on an M4 Mac mini for 470.9 M bricks and
   36.6 GB** (`docs/GOTHIC.md`). That is 106 k stored bricks/s of wall clock including compression
   and light baking, and **9.6 GB per km² of land**.
   - The README ("about 8 GB", "a few minutes") and the wiki ("about 5 minutes", "about 14 GB",
     27 M bricks) give older, smaller figures. I use GOTHIC.md, which describes the current
     full-island build.

### 3.2 Where content comes from: generate, pre-generate, or hybrid

| Approach | Examples | Disk | Runtime CPU | Edits | Determinism needs |
|---|---|---|---|---|---|
| **Pre-generated, full bake** | Reference (9.6 GB/km² [READ]); Aokana keeps all LOD chunk files on disk: San Miguel 64K = 23.2 GB on disk, 424 MB of VRAM = 2% [READ Table 1] | O(world area) | decode only | overwrite in place | none at runtime |
| **Generate on demand, store everything visited** | Minecraft: generate, then Anvil region files of 32×32 chunks in 4 KiB sectors, zlib [SNIPPET] | O(visited area) | generation at the frontier | in the stored chunk | generator stability across versions |
| **Generate on demand, store deltas only** | No Man's Sky: voxel generation and polygonization at runtime [SNIPPET]; Horizon Zero Dawn: GPU placement that is "deterministic and locally stable", about 4 MB/km² of 2-D maps [SNIPPET] | O(edits) | generation every time | deltas against the base | strict: the base must regenerate identically |
| **Hybrid (recommended)** | This report | O(edits) persistent, plus a bounded, disposable cache | generation on first visit, decode after | brick deltas against the base, journal | strict, and tested (§7) |

Teardown is the opposite extreme: authored volumes at 1 B per voxel per object [SNIPPET
acko.net]. It reportedly relies on determinism rather than sending voxel data for multiplayer
destruction sync [SNIPPET 80.lv]. That supports S7: deterministic replication of edits is far
cheaper than shipping voxels.

### 3.3 LOD hierarchies and residency policies

- **Clipmaps** (Tanner et al. 1998 [SNIPPET]; geometry clipmaps, Losasso and Hoppe 2004 [SNIPPET]).
  - Nested, viewer-centred, toroidally updated windows with constant cost per level.
  - Losasso and Hoppe note that only the clipmap needs to be expanded; the rest of the pyramid can
    stay compressed or be synthesized as residuals [SNIPPET].
  - This is the recommended residency backbone, matching report 01 §6.4: O(1) addressing, no
    hashing, and an O(resident) footprint.
- **Octree chunk LOD (Aokana [READ §3.4]).**
  - Every chunk at every LOD is 256³ voxels.
  - Selection is a recursive CPU octree descent with `LODError = ChunkSize × StreamingFactor −
    distance`. Coarser chunks are loaded first, so their children can be dropped together.
  - Downsampling keeps a voxel if ≥ density = 2 of its 8 children are set, with average colour.
  - Results: about 5% of the scene resident (2% at 64K); SSIM ≈ 0.9 at StreamingFactor = 2.0.
- **Ray- or feedback-guided residency.**
  - GigaVoxels: "the renderer decides which voxel data to load"; rays emit requests for missing
    bricks [SNIPPET].
  - Sparse virtual texturing: an indirection table plus a feedback pass that reports the pages
    used [SNIPPET].
  - Nanite: page streaming driven by the previous frame's cluster requests [SNIPPET].
  - Only what is visible becomes resident. The cost is nondeterministic timing and one frame of
    lag. It is used here only as an additive refinement and eviction signal (N7).
- **Distant Horizons** (Minecraft LOD mod) keeps LOD data in SQLite with zstd block compression
  [SNIPPET changelog]. That is a precedent for independently decodable small frames (§6.6). The
  page could not be re-fetched in this session (host blocked), so no speed claim is taken from
  it.
- **Downsampling rule.** Occupancy is kept if ≥ 2 of 8 children are set, with the majority
  material (report 01 §6.7, Aokana). Direct generation at level k (§4.2) must stay *visually*
  consistent with it; it does not have to be bit-identical, because LOD ≥ 1 is render-only.

### 3.4 GPU virtual memory for voxel bricks

- **Software indirection** (reference engine, SVT, GVDB, report 01).
  - GVDB: an "indexed memory pooling design" for topology plus bricks in a 3-D atlas with apron
    voxels [SNIPPET].
  - NanoVDB: a linearized, pointer-free buffer whose file format is the memory image [SNIPPET].
  - One extra dependent load per level; it works on every API.
- **Hardware sparse residency** (Vulkan `sparseResidencyBuffer`, D3D12 tiled resources).
  - Not available: wgpu 31.0.1 exposes no sparse binding. I grepped `wgpu-types` and `wgpu-hal`
    31.0.1 in the cargo cache and found no `sparse` symbol [READ source].
  - WebGPU declined it because not all hardware implements it (gpuweb #455) [SNIPPET].
  - Developers report `vkQueueBindSparse` at about 0.25 ms per page and 30 ms for 730 pages on
    some NVIDIA drivers [SNIPPET forum].
  - The binding granularity (implementation-defined, commonly 64 KiB [RECALLED]) is about 600×
    our mean brick (109 B [MEASURED]).
  - **Rejected.**
- **Chosen:** software indirection, already in report 01's design (toroidal chunk tables →
  chunk node → payload offset). This report only decides the allocation granularity (§3.5, §6.4).

### 3.5 Allocators

| Policy | Ops | Fragmentation | Notes |
|---|---|---|---|
| Fixed slots, 512 B per brick (reference) | O(1) | none internal, but 1 B per voxel regardless of content | 4.2–4.3× the bytes [MEASURED] |
| Buddy, power-of-two | O(log n) | up to 2× | 45–46% over live [MEASURED] |
| TLSF (Masmano et al. 2004) | O(1) via two-level bitmaps | comparable to best fit, per its authors [SNIPPET] | real-time standard |
| OffsetAllocator (Aaltonen) | O(1): 256 bins of 3-bit-mantissa floats, 2× LZCNT | "float bins waste up to +12.5% (+6.25% on average)" | metadata kept outside the managed memory, "suitable for sub-allocating … GPU heaps" [READ README]; a Rust port exists (`offset-allocator`) [RECALLED] |
| Size-class slab (report 01's 16-B granule classes in 64 KiB pages) | O(1) | page-level | 2.4–5.3% over live brick bytes in my trace [MEASURED] |
| Arena / frame allocators (CPU) | O(1) | reset per frame or job | for decode and generation scratch |

### 3.6 CPU → GPU upload

- **Staging rings.** Host-visible, write-combined memory plus a copy, or direct writes into
  DEVICE_LOCAL|HOST_VISIBLE memory where ReBAR or unified memory exposes it.
  - Without ReBAR the device-local, host-visible window is typically 256 MB [SNIPPET VMA
    docs].
  - In wgpu, `Queue::write_buffer` and `util::StagingBelt` [READ source]. Direct mapping of
    device-local memory needs the native-only `MAPPABLE_PRIMARY_BUFFERS` feature [READ
    `wgpu-types` features].
  - The default `max_storage_buffer_binding_size` is 128 MiB and `max_buffer_size` 256 MiB
    [READ `wgpu-types/limits.rs`]. This fixes the pool segment size.
- **GPU decompression.** In 3DMark's DirectStorage test, GDeflate reached up to about 13 GB/s,
  against about 3 GB/s uncompressed [SNIPPET].
  - Not needed at our rates (§4.1), and Windows-only. Revisit only if cold-load decode on LOW CPUs
    becomes the bottleneck (B-STR-6).

### 3.7 Disk formats and codecs

- **Published speeds.** zstd 1.5.7 −1: ratio 2.896, 510 MB/s compression, 1,550 MB/s
  decompression. LZ4 1.10: ratio 2.101, 675 / 3,850 MB/s. Both on Silesia, i7-9700K [READ zstd
  README; the LZ4 README gives similar numbers for 1.11.1].
- **Small blocks.** zstd dictionaries help small blocks mostly "in the first few KB" [READ].
- **Seekable zstd** stores a footer seek table of per-frame sizes and checksums, so one frame can
  be decoded alone [READ `contrib/seekable_format`].
- **rANS** (Duda 2013) gives arithmetic-coding ratios at near-Huffman speed [READ abstract]. A
  domain-specific coder can exploit B8P structure that a byte-LZ cannot.
- **My measurements on B8P regions** are in §4.3.

### 3.8 Async I/O, mmap

- **io_uring.** "Naively replacing traditional I/O interfaces with io_uring does not necessarily
  yield performance benefits" (Jasny et al. 2025 [READ abstract]). Haas and Leis (VLDB 2023) show
  that reaching full NVMe IOPS needs a co-designed engine [SNIPPET].
- **Our I/O is low-IOPS and large-block.** A full MID cold load is about 2,200 region reads
  averaging about 85 KB (§4.7), so a 2–4 thread `pread` pool is enough. io_uring would need an extra crate or
  about 300 lines of unsafe syscall glue.
- **mmap** (Crotty, Leis and Pavlo, CIDR 2022 [SNIPPET]) brings:
  - page-fault stalls on whatever thread touches the data;
  - SIGBUS on I/O errors or truncation;
  - TLB shootdowns on unmap.

  It is also no zero-copy win for compressed data. **Not used on the streaming path.**

### 3.9 Persistence and crash consistency

- Application-level crash consistency is fragile. Pillai et al. (OSDI 2014) found that many
  applications' update protocols are vulnerable, and that the vulnerabilities depend on the
  file system [SNIPPET].
- The safe pattern is:
  1. append-only logs with per-record checksums;
  2. a new snapshot written to a temp file, then fsync;
  3. rename, then fsync the directory [RECALLED, standard practice].
- Minecraft rewrites region sectors in place [SNIPPET], which is exactly the pattern that study
  warns about.

---

## 4. Quantitative comparison

### 4.1 Streaming intake model [ESTIMATE, derivation]

**Setup.**

- θ = 60° / 1,440 px = 7.27·10⁻⁴ rad per pixel (1440p).
- Level k has voxel size s_k = s₀·2^k and covers radii [r₀·2^k, r₀·2^(k+1)]. LOD0 also covers the
  disc [0, r₀]. This is report 01's convention: projected voxel size between q/2 and q pixels.
- r₀ = s₀/(q·θ).

**Derivation.**

1. A disc of radius R moving at speed v sweeps 2Rv m²/s.
2. Level k's outer edge is R = r₀·2^(k+1), and it holds 1/s_k² columns per m².
3. So level k brings in 4·r₀·v·2^k / (s₀²·4^k) columns/s.
4. Summing over k gives **I ≈ 8·r₀·v/s₀² = 8v/(q·θ·s₀) LOD-columns/s**.
5. Half of that is LOD0.

**Residency policy.** Each level holds a full clipmap window (a disc of radius r₀·2^(k+1)), so
the coarser parent always exists under a finer level (S2). The alternative, annular rings, is
discussed at the end of this section.

**Resident columns** are 4π(r₀/s₀)² per level. Since r₀/s₀ = 1/(qθ), **the resident set does
not depend on voxel size**; only the number of levels does.

**Bytes per LOD-column** are the measured terrain values (§4.2, §4.3):

| | LOD0 | LOD0 with N1 | LOD1 | LOD2 | LOD3 | k ≥ 4 |
|---|---|---|---|---|---|---|
| Raw (B) | 16.9 | 9.5 | 10.7 | 8.7 | 7.4 | about 7 (assumed flat) |
| zstd-3, split (B) | 3.45 | 2.89 | 1.45 | 1.04 | 0.82 | about 0.8 (assumed) |

| Case | I (M columns/s) | In-memory MB/s | Disk MB/s | LOD0 m²/s to generate |
|---|---|---|---|---|
| MID, 2.5 cm, walk 1.5 m/s | 0.66 | 6.2 | 1.4 | 206 |
| MID, 2.5 cm, sprint 8 m/s | 3.52 | 33 | 7.4 | 1,100 |
| MID, 2.5 cm, horse 20 m/s | 8.8 | 83 | 18 | 2,750 |
| MID, 2.5 cm, car 40 m/s | 17.6 | 165 | 37 | 5,500 |
| LOW (q = 2), sprint | 1.76 | 16.5 | 3.7 | 550 |
| HIGH (q = 0.5), sprint | 7.0 | 66 | 15 | 2,200 |
| MID, **1 cm**, sprint | 8.8 | 83 | 18 | 440 m² = 4.4 M columns |

How the columns are derived:

- **In-memory MB/s:** I × 9.4 B. Half of the intake is LOD0 (9.47 B with N1), a quarter LOD1
  (10.7 B), an eighth LOD2 (8.7 B), and so on; the weighted mean is 9.4 B.
- **Disk MB/s:** I × 2.1 B, the same weighting over the compressed sizes measured in §4.3
  (2.89, 1.45, 1.04, 0.82 B). This is for the test terrain; foliage-heavy content is about
  1.3× larger (§4.3).
- **LOD0 m²/s:** 4·r₀·v, because LOD0 covers [0, 2r₀].
- **1 cm row:** r₀ = 13.75 m, so LOD0 area intake is 4·13.75·8 = 440 m²/s, but with 6.25× the
  columns per m². It assumes the same bytes per column as at 2.5 cm, which is unverified.

**Annular rings instead of full windows.** If level k stores only its annulus
[r₀·2^k, r₀·2^(k+1)]:
- ring residency drops to 3π(r₀/s₀)², i.e. −25%;
- ring intake rises to 6·r₀·v·2^k m²/s, because both the outer and the inner edge bring in new
  area, so I becomes 10·r₀·v/s₀², i.e. +25%;
- the no-hole rule then needs "keep the finer data until the coarser replacement is resident" at
  the trailing edge.

This is an option for LOW only (§4.6).

**Conclusions.**

- Disk bandwidth is never the problem while moving: even 40 m/s needs less than a tenth of a SATA
  SSD's ~500 MB/s [RECALLED].
- At 60 fps, upload is 0.55 MB per frame when sprinting and 2.75 MB per frame when driving. That
  is well inside report 02's 8/16/32 MB per-frame budgets.
- The problem is **generation**, and **cold loads** (§4.7).

### 4.2 Generation throughput and determinism [MEASURED]

**Generator.** Chunk-local, pure, terrain plus grass, written in the style of report 01's
synthetic terrain:

- heights from 2 fbm fields (4 octaves each), a dirt layer with 3% pebbles, warped strata;
- grass blades 4–16 voxels long that lean up to ±3 voxels across chunk borders;
- hierarchical culling of empty and uniform bricks.

**Run.** 32×32 chunk columns (51.2 m × 51.2 m at LOD0), 6.4 m vertical extent.

Three separate runs; ranges are min–max. Multi-threaded numbers vary up to 2.5× between runs on
this shared VM; single-thread numbers vary less than 20%.

| Level (voxel) | m²/s, 1 thread | m²/s, 4 threads | Mixed bricks per m² | B8P bytes per LOD-column | ms per chunk (1 thread) |
|---|---|---|---|---|---|
| LOD0 (2.5 cm) | 318–347 | 552–1,375 | 228 | 16.91 | 1.9–2.0 |
| LOD0 + N1 deferral | 288–335 | 764–1,258 | 107.3 (+130.9 deferred) | 9.47 | 1.9–2.2 |
| LOD1 (5 cm) | 2,874–2,894 | 4,741–11,067 | 38.6 | 10.66 | 0.9 |
| LOD2 (10 cm) | 16,693–19,501 | 33,198–83,356 | 7.0 | 8.69 | 0.5–0.6 |
| LOD3 (20 cm) | 89,031–108,754 | 188,422–336,168 | 1.0 | 7.42 | 0.4–0.5 |

Coarse levels are cheap per chunk partly because many of their chunks are empty or uniform
(above or below the terrain shell).

**Determinism checks.**

- Output hashes were identical for 1, 2 and 4 threads at every level, and for reversed key order
  on 3 threads.
- Seam test (chunked against a monolithic reference that fills the terrain, then all blades in
  global order with set-if-empty): **0 / 9,437,184 voxels differ**.

**Generation cost per second of movement (MID, sprint 8 m/s)**, as cores of this machine = Σ_k
(area intake at level k) / (per-core m²/s at level k):

| Level | Area intake | Cores (1-thread rates) |
|---|---|---|
| LOD0 | 1,100 m²/s | 3.2–3.5 |
| LOD1 | 2,200 m²/s | 0.76 |
| LOD2 | 4,400 m²/s | 0.23–0.26 |
| LOD3 | 8,800 m²/s | 0.08–0.10 |
| LOD4, LOD5 | 17,600 and 35,200 m²/s | about 0.05 [ESTIMATE, extrapolated] |
| Total | | **≈ 4.3–4.6 cores** |

With N1 on (1 thread 288–335 m²/s) the total is unchanged within noise.

- That is more than the whole LOW-tier CPU budget for an *unoptimised, terrain-only* generator.
  Real content (trees, structures, caves) costs more per brick. The reference generator managed
  about 106 k bricks/s on 10 cores including I/O [READ].
- Plausible but unmeasured gains:
  - SIMD noise: 4–8× [ESTIMATE, AVX2 8-wide f32];
  - computing column fields once per 2³ voxels;
  - N1, which removes 53% of mixed bricks.
- Even with a 4× speed-up, LOD0 for a 40 m/s vehicle (5,500 m²/s) needs about 4 cores. Hence N2,
  the cache, and pre-generation.

### 4.3 Codec comparison on B8P regions [MEASURED]

Scenes are report 01's four synthetic scenes, each 25.6 m × 6.4 m × 25.6 m. Each region is 256³
voxels, serialized as the in-memory chunk-blob image (16-B padded); there are 16 regions per
scene.

Each cell is ratio / compressed KB per m² of LOD0 footprint / single-thread decode MB/s
(output bytes). Run 2026-12-15 on this VM. Versions: `zstd` crate 0.13.6 bundling libzstd 1.6.0,
`ruzstd` 0.9.1, `lz4_flex` 0.14.2.

**Uncompressed in-memory B8P size, KB/m²:** terrain 26.0, buildings 11.9, rubble 15.4,
foliage 21.4.

| Codec | Terrain | Buildings (synthetic) | Rubble | Foliage |
|---|---|---|---|---|
| zstd −1 | 4.48 / 5.80 / 1,236 | 31.9 / 0.37 / 2,828 | 2.72 / 5.66 / 1,176 | 2.86 / 7.48 / 1,184 |
| zstd −3 | 4.67 / 5.57 / 1,220 | 34.5 / 0.35 / 4,226 | 2.91 / 5.29 / 589 | 2.85 / 7.51 / 1,130 |
| zstd −9 | 5.05 / 5.15 / 1,383 | 48.2 / 0.25 / 3,750 | 3.12 / 4.94 / 1,067 | 2.98 / 7.19 / 1,216 |
| zstd −19 | 5.63 / 4.62 / 1,196 | 61.9 / 0.19 / 4,185 | 3.44 / 4.47 / 846 | 3.21 / 6.67 / 1,026 |
| **zstd −3, stream-split** | **5.21 / 4.99 / 1,199** | 33.0 / 0.36 / 2,261 | **3.18 / 4.85 / 810** | **3.26 / 6.56 / 947** |
| zstd −3 frames, `ruzstd` decoder | as zstd −3 / 312 | as zstd −3 / 762 | as zstd −3 / 146 | as zstd −3 / 257 |
| `ruzstd` "Fastest" encoder (pure Rust) | 2.86 / 9.09 / 445 | 13.0 / 0.92 / 684 | 2.14 / 7.20 / 338 | 1.99 / 10.75 / 411 |
| `lz4_flex` | 3.03 / 8.57 / 1,373 | 17.3 / 0.69 / 4,989 | 2.08 / 7.41 / 1,662 | 1.95 / 10.98 / 1,504 |
| `lz4_flex`, stream-split | 3.36 / 7.73 / 1,542 | 14.9 / 0.80 / 3,204 | 2.18 / 7.06 / 1,979 | 2.30 / 9.31 / 1,803 |
| Custom split + order-0 rANS | 2.64 / 9.86 / 164 | 3.17 / 3.76 / 173 | 2.19 / 7.03 / 150 | 2.43 / 8.81 / 148 |

"Stream-split" serializes each region as 5 concatenated streams: chunk records, brick headers,
occupancy masks, palettes and index bits (report 01's B8P fields).

**Compression speed** (MB/s of input): zstd −1 402–834, zstd −3 110–327, zstd −19 3–11,
`lz4_flex` 361–1,440, `ruzstd` 63–90.

**Generator output** (§4.2 terrain, 32×32 chunk columns, regions of 4³ chunks, zstd −3):

| Level | Raw B/col | Region frame B/col (ratio) | Stream-split B/col | Per-chunk frames B/col | LZ4 region B/col | zstd decode MB/s |
|---|---|---|---|---|---|---|
| LOD0 | 16.92 | 3.85 (4.40) | 3.45 | 4.03 | 5.70 | 1,179 |
| LOD0 + N1 | 9.48 | 3.20 (2.96) | 2.89 | 3.27 | 4.52 | 937 |
| LOD1 | 10.67 | 1.56 (6.86) | 1.45 | 1.71 | 2.55 | 1,677 |
| LOD2 | 8.69 | 1.06 (8.20) | 1.04 | 1.16 | 1.80 | 1,750 |
| LOD3 | 7.42 | 0.84 (8.86) | 0.82 | 0.94 | 1.37 | 1,738 |

**Clean release build time of each codec crate alone:** `zstd` 11.7 s (compiles C), `ruzstd`
1.5 s, `lz4_flex` 0.7 s [MEASURED, one run].

**Findings.**

1. **zstd −3 on the stream-split image is the best trade-off.**
   - It is 8–13% smaller than zstd −3 on the monolithic image for the three natural scenes. It is
     within 8% of zstd −19, and smaller than zstd −19 on foliage, at 50–120× the compression
     speed.
   - It decodes at 0.8–1.2 GB/s per core. One rubble run was slower (589 MB/s for plain zstd −3);
     I treat that as VM noise.
   - The synthetic buildings scene is unrealistically regular (ratio 33). It shows only that
     uniform-heavy content costs almost nothing.
2. **LZ4 is not worth it.** Files are 42–72% larger than zstd −3 split, and decode is only
   1.1–2.4× faster on this data. Both decode far faster than the disk delivers.
3. **Pure-Rust zstd (`ruzstd`).** The decoder is 3.9–5.5× slower than libzstd (146–762 MB/s), and
   its only encoder level gives ratio 2.0–2.9. It is adequate for streaming (a sprint needs
   about 33 MB/s of output) but weak for cold loads and cache writes.
4. **Own compressor: not now.**
   - Order-0 rANS over split streams loses to zstd on every scene, and my scalar version decodes
     at only 150–173 MB/s.
   - Beating zstd would need context modelling of B8P fields (for example predicting index bits
     from neighbouring bricks). That is a research project (B-STR-1), justified only if disk or
     cache size becomes a product problem.
5. **N1 helps memory much more than disk.** Compressed LOD0 shrinks 16% against 44% raw: hidden
   full bricks are strata and dirt noise that zstd already compresses fairly well.
6. **Frame granularity.** Per-chunk frames cost 2–12% more than per-region frames. Use one frame
   per region of 4³ chunks: 50–250 KB compressed and 0.5–1.1 MB raw on the test terrain.
7. **Coarse levels compress 7–9×**, so far rings are cheap on disk as well as to generate.


### 4.4 Disk per km² [ESTIMATE from measured per-scene numbers]

Compressed sizes use zstd −3 on the stream-split image (§4.3). The LOD-pyramid factor (all levels
over LOD0) is measured on the generator as 1.13 (5.40 → 6.09 KB/m²) and 1.16 with N1 (4.52 →
5.22). I apply 1.14 to report 01's scenes. KB = 1,024 B and GB = 10⁹ B; the 2.4% difference is
ignored. The 1 cm column multiplies by 2.5² = 6.25: content is surface-dominated, so bricks per m²
scale as 1/s² while bytes per brick stay roughly constant [ESTIMATE, unverified].

| Content | LOD0 KB/m² | Full pyramid at 2.5 cm, GB/km² | Full pyramid at 1 cm, GB/km² |
|---|---|---|---|
| Generator terrain, all levels measured | 5.40 | 6.1 | 38 |
| Generator terrain with N1 | 4.52 | 5.2 | 33 |
| Report 01 terrain scene | 4.99 | 5.7 | 36 |
| Report 01 foliage scene | 6.56 | 7.5 | 47 |
| Report 01 rubble scene | 4.85 | 5.5 | 35 |
| Report 01 buildings scene (synthetic, too regular) | 0.36 | 0.4 | 2.6 |
| **Mix: 50% terrain, 30% forest, 15% built-up, 5% ruins** [ESTIMATE] | 4.76 | **5.4** | **34** |
| The same mix with 2× vertical content (tall trees, interiors, caves) [ESTIMATE] | 9.5 | **10.9** | **68** |
| Reference engine as shipped (1 B per voxel, zstd −3, includes baked light) [READ] | n/a | 9.6 per km² of land | n/a |

**What that means for a 16 km² world.**

- A full bake would take **85–175 GB at 2.5 cm and 0.55–1.1 TB at 1 cm**. That rules out
  shipping or pre-generating LOD0 for large worlds, and supports seed + journal.
- What we actually store:
  - **Pristine world:** 0 B.
  - **LOD ≥ 2 bake** (optional, §4.7): 0.127 KB/m² ≈ 2 GB. LOD ≥ 3 alone: about 0.43 GB.
  - **Generation cache:** bounded by its cap. At 4.5 KB/m², 8 GB holds about 1.8 km² of LOD0,
    i.e. a 13 km walked corridor 4r₀ = 138 m wide at MID.
  - **Edits:** §6.7.
- The scenes are only 6.4 m tall, so absolute numbers carry a ±2× content uncertainty. The
  ratios between rows are more reliable than the absolute values.


### 4.5 GPU pool fragmentation under streaming and destruction [MEASURED]

**Trace** (one per tier):

- a 24 km random walk at 8 m/s, with a 1–5 km fast travel every 300 s;
- 4 LOD levels out to 8·r₀;
- chunk contents sampled from the generated pools of §4.2;
- destruction in 5% of 0.1 s steps: 1–8 chunks near the camera are rewritten copy-on-write with
  brick sizes ×U(0.9, 1.5).

**Metric.** The allocator's high-water mark over the peak live bytes.

| Tier (r₀) | Peak live | Best-fit chunk blobs (TLSF proxy) | Buddy (≥ 256 B) | Per-brick slab (16 B classes, 64 KiB pages) | Fixed 512+16 B per brick (reference style) |
|---|---|---|---|---|---|
| LOW (17 m) | 59.0 MiB | 61.0 MiB (+3.4%; worst moment +6.2%) | 86.0 MiB (+46%) | +5.3% over brick bytes | 251.7 MiB (4.27×) |
| MID (34 m) | 217.5 MiB | 222.9 MiB (+2.5%; worst +3.5%) | 316.0 MiB (+45%) | +2.4% | 937.3 MiB (4.31×) |
| HIGH (68 m) | 837.4 MiB | 849.9 MiB (+1.5%; worst +2.0%) | 1,207.5 MiB (+44%) | +1.0% | 3,606.4 MiB (4.31×) |
| MID storm (50% of steps edit, sizes ×U(0.4, 2.2)) | 222.8 MiB | 229.2 MiB (+2.9%; worst +5.1%) | 322.5 MiB (+45%) | +5.6% | 937.1 MiB (4.21×) |

The traces performed 3.3 M (LOW), 6.5 M (MID), 13.3 M (HIGH) and 6.9 M (storm) allocator
operations. The storm adds about 67,000 copy-on-write chunk rewrites [ESTIMATE: 0.5 × 30,000 steps
× 4.5 chunks]. Its op count rises only 5% over MID, because streaming churn dominates allocator
traffic even under heavy destruction.

The trace's residency convention (4 levels to 8·r₀, LOD0 without N1) differs from §4.6. Use it for
fragmentation ratios, not absolute budgets.

**Reading the table.**

- TLSF is a good-fit approximation of best fit, and its authors report fragmentation comparable
  to best fit [SNIPPET]. The best-fit simulation is therefore a reasonable proxy, not a proof.
- An O(1) OffsetAllocator adds up to 12.5% (6.25% on average) bin rounding [READ]. B-STR-3
  measures the real allocators.
- **Chunk blobs win:**
  - one allocation per chunk instead of about 150 to 800;
  - O(1) metadata per chunk;
  - a single table patch to publish or relocate;
  - fragmentation within a few % of the slab.
- Buddy allocation is ruled out.

### 4.6 Memory budgets per tier [ESTIMATE]

**VRAM, world geometry.**

- Full clipmap windows to 2,200 m (§4.1), terrain-like content, N1 on, no visibility culling.
- Columns per level: 5.94·10⁶ (LOW), 2.38·10⁷ (MID), 9.51·10⁷ (HIGH).
- Bytes per LOD-column: 9.47, 10.66, 8.69, 7.42, then 7 for k ≥ 4.
- Pool slack 1.1× (§4.5 plus reserve).

| Tier | q | r₀ | Levels | LOD0 | Coarser levels | Total ×1.1 | Annular rings ×1.1 | Without N1 | Budget (S4) |
|---|---|---|---|---|---|---|---|---|---|
| LOW | 2 | 17.2 m | 0–6 | 56 MB | 284 MB | **0.37 GB** | 0.30 GB | +44 MB | ≤ 0.5 GB |
| MID | 1 | 34.4 m | 0–5 | 225 MB | 970 MB | **1.31 GB** | 1.05 GB | +177 MB | 1–2 GB |
| HIGH | 0.5 | 68.8 m | 0–4 | 901 MB | 3.21 GB | **4.5 GB** | 3.6 GB | +706 MB | 4–8 GB |

Content with buildings and forest is about 1–1.3× terrain per column (report 01 Table B).
Visibility-driven residency could reduce these by up to 20× (Aokana: 2–12% resident [READ]).
Budget-driven q (N3) is the safety valve.

**RAM, streaming domain.**

| Item | LOW | MID | HIGH |
|---|---|---|---|
| Simulation window at LOD0, uncompressed (96 / 128 / 192 m square × 1,600 columns/m² × 9.5–16.9 B) | 140–250 MB | 250–440 MB | 560–1,000 MB |
| Compressed RAM cache of recently used chunks (avoids re-reading on turnaround) | 256 MB | 512 MB | 2 GB |
| Staging (3 frames × per-frame budget) | 24 MB | 48 MB | 96 MB |
| Worker scratch (dense 64³ buffer plus encode, per worker) | 4 × 0.5 MB | 8 × 0.5 MB | 16 × 0.5 MB |
| Residency tables (toroidal per level: 128×32×128 × 8 B × 7 levels, report 01) | 29 MB | 29 MB | 29 MB |
| **Total** | **0.45–0.56 GB** | **0.8–1.0 GB** | **2.7–3.1 GB** |

The GPU-only rings keep **no uncompressed CPU copy**. Re-upload or CPU queries (for example audio
at LOD2) decode from the RAM cache.

### 4.7 Cold start and fast travel [ESTIMATE]

**MID cold set ≈ 1.2 GB of chunk images.** That is 6 levels × 2.38·10⁷ columns; compressed it
is ≈ 186 MB (LOD0 69 MB, plus 117 MB for the coarser levels at 4.9 B per column summed).

- **Disk read** [RECALLED drive speeds]:
  - 3 GB/s NVMe: 0.06 s.
  - 0.5 GB/s SATA SSD: 0.37 s.
  - 150 MB/s HDD: 1.2 s sequential. The set is about 2,200 region reads (6 × 2.38·10⁷ / 65,536
    columns per region) averaging about 85 KB, so a random layout would cost about 2,200 × 8 ms ≈
    18 s of seeks. Packs must therefore be ordered by (level, Morton) so coarse levels are bulk
    sequential reads.
- **Decode:**
  - libzstd at 0.9–1.7 GB/s per core (§4.3): 0.7–1.3 core-seconds, or 0.25–0.45 s on 3 workers.
  - `ruzstd`: about 4.5× that.
- **Upload:**
  - At 16 MB per frame, 75 frames (1.25 s at 60 fps).
  - During a fast-travel fade the budget can rise to 64 MB per frame: 0.3 s. The real PCIe and
    driver cost is B-STR-5.
  - Coarse levels go first. The coarsest window (≈ 167 MB) arrives in 3–10 frames.

**Cached fast travel ≈ 0.3–0.5 s to full detail on an SSD with a raised upload budget, and ≈ 1.3 s
at the normal MID budget.** S3 is met only if the transition raises the upload budget.

**Never-visited destination.** Generating the MID cold set with the measured 4-thread rates
(ranges from §4.2):

| Level | Window area | Time |
|---|---|---|
| LOD0 | π(68.8 m)² = 14,900 m² | 10.8–26.9 s |
| LOD1 | 59,500 m² | 5.4–12.5 s |
| LOD2 | 238,000 m² | 2.9–7.2 s |
| LOD3 | 952,000 m² | 2.8–5.1 s |
| LOD4, LOD5 | 3.8 + 15.2 km² | ≈ 5–9 s [ESTIMATE: rate ×4.5 per level] |
| **Total** | | **≈ 27–61 s on this 4-core VM** |

That fails S3 by an order of magnitude, so the design must:

1. **Pre-generate fast-travel destinations and the predicted path** on idle cores (N6). Fast
   travel is a known, finite set.
2. **Bake coarse levels at install or first run.**
   - LOD ≥ 3 compresses to about 27 MB/km² (LOD3 20 MB/km² measured, LOD4+ about 6.6 MB/km²
     estimated), so 0.43 GB for 16 km². It takes 1–1.8 min of 4 cores on this VM.
   - LOD2 adds about 101 MB/km² (1.6 GB for 16 km², 3–8 min). It can be filled in the
     background during the first sessions.
3. **Refine progressively, and gate player control only on LOD0 within the sim radius.** For an
   8 m radius that is 201 m², 0.15–0.36 s on 4 threads. The rest of the LOD0 disc shows LOD1
   (voxels twice the target size on screen) for the 11–27 s it takes to refine.
4. **Meet S3 for arbitrary teleports** only with a generator at least 4–8× faster (B-STR-2) or
   with GPU generation of the render-only levels (N4). Until then, S3 for never-visited arbitrary
   destinations is **not met**, and that is stated as a risk (§8).

---

## 5. Novel combinations and original ideas

Each idea is labelled as a combination of known parts or as original to the best of my knowledge,
with its risk stated.

**N1. Lossless hidden-brick deferral ("procedural-pending" references)** — original as a
combination [MEASURED].

- *What.* In a procedural world, a brick that is full and fully enclosed by full bricks needs no
  materials until something exposes it. Store it as a uniform reference with a reserved material
  `PENDING` (255 in the prototype).
  - Rays, shadows and physics occupancy treat it as solid. That is exact, because occupancy is
    known.
  - Materials are materialized by re-running the generator for that brick when an edit makes a
    neighbour non-full, or when the brick enters the simulation window and a core is idle.
- *Measured on terrain.* 130.9 deferred against 107.3 remaining mixed bricks per m²; B per column
  16.9 → 9.5; compressed −16% (5.40 → 4.52 KB/m², zstd −3 split); a hidden-and-full check over
  7,336 bricks found 0 non-solid voxels. Generation time is unchanged within VM noise or up to
  about 10% slower (1 thread 288–335 against 318–347 m²/s): the hidden test costs about what the
  skipped encoding saves.
- *Risk.*
  - Exposure latency: a 1 m blast exposes about 500 bricks ≈ 6 ms of one core [ESTIMATE:
    80 k bricks/s per core].
  - Mass and inertia queries need per-material counts. Store a 1-byte "material histogram id" or
    generate lazily.
  - Mitigation: inside the simulation window, materialize deferred bricks in the background
    ahead of need, so N1 saves memory mainly in the GPU-only rings.

**N2. Speed-adaptive LOD0 radius** — combination (common in flight simulators [RECALLED]).

- Intake is 4·r₀·v for LOD0. Clamp r₀,eff = min(r₀, B_gen / (4v)), where B_gen is the measured
  sustainable LOD0 rate (generation, or decode on a cache hit).
- At 40 m/s and B_gen = 1,250 m²/s, r₀,eff = 7.8 m. Motion blur and TAA at that speed hide most
  of the loss.
- *Risk:* visible sharpening when the player stops. Ramp it in over about 1 s.

**N3. Budget-driven screen-space error** — combination.

- Resident bytes ∝ 1/q². The residency manager solves q = q_tier·max(1, √(M_needed/M_budget)) per
  ring group: far rings first, LOD0 inside the simulation window never.
- Pool exhaustion therefore degrades far detail instead of dropping edits (reference weakness 3).

**N4. Two generation authorities** — combination.

- The CPU generator is bit-exact and authoritative for anything simulation can touch.
- An optional GPU generator, porting the same integer-hash noise to WGSL, may produce
  *render-only* far rings (k ≥ 3). It is never cached as authoritative and never read by
  simulation.
- WGSL does not guarantee bit-exact float results across vendors [RECALLED], so differences are
  allowed only where nothing deterministic depends on them.
- *Risk:* a visual pop when a ring switches to CPU data. Use the integer-only noise path for
  occupancy to minimize it.

**N5. One blob, three homes** — combination (NanoVDB-style linearization [SNIPPET]).

- The chunk blob is the unit everywhere: the bytes the generator emits, the bytes in the cache and
  delta records (then compressed), the bytes held in RAM, and the bytes in the GPU pool, with
  offsets relative to the blob.
- The decoder writes straight into the staging ring. There is no parse step and no per-brick
  allocation.

**N6. Speculative pre-generation along predicted futures** — combination.

- Idle worker time generates, in order:
  1. a velocity cone ahead of the player (T = 2–5 s);
  2. all fast-travel nodes and quest targets, from the world plan;
  3. the inverse direction, for turnarounds.
- Results go into the disk cache, not into VRAM. This is "prefetch from camera velocity" with a
  horizon matched to the generation latency instead of the I/O latency.

**N7. Deterministic base residency plus feedback-driven refinement and eviction** — combination
(GigaVoxels [SNIPPET] plus clipmaps).

- The base residency is the pure-distance clipmap, which is testable and reproducible.
- The renderer writes compact "missing finer data" and "chunk untouched for N frames" bitmaps
  (report 02's cost map can carry them).
- These only *reorder* requests and *pick* eviction victims beyond the base set. They never
  change what simulation sees.

**N8. Journal with replay-cost-bounded materialization** — combination (database WAL plus
checkpoint, specialized to a regenerable base).

- Between save points, deterministic `EditOp`s (16–48 B each) are journaled.
- A chunk whose replay cost (sum of op voxel volumes) exceeds a threshold, or that was changed by
  physics (rubble, fluid, collapse), is materialized as a brick diff against the base at the next
  checkpoint.
- Saves stay small for analytic edits, and loading never re-runs physics.

---

## 6. Recommended design

### 6.1 Keys, units, regions

- `ChunkKey { lod: u8, x: i32, y: i32, z: i32 }`: a 64³-voxel chunk at level `lod`. The voxel
  size is 2.5·2^lod cm, the s₀ build constant from report 01.
- `RegionKey = ChunkKey >> 2`: 4³ chunks, i.e. 256³ voxels at every level (report 01 §6.11). It
  is the I/O, cache and LRU unit, at about 0.5–1.1 MB raw and 50–250 KB compressed on the test
  terrain [MEASURED, §4.3].
- `BrickKey` and the brick-in-chunk index follow report 01.
- Every collection visible to the simulation is ordered by Morton order of keys. Pool offsets are
  never visible to the simulation.

### 6.2 Source stack (per chunk, pure and thread-safe)

```
resident image = DeltaStore.overlay(key, base)                                   (6.7)
base           = RamCache.get(key) ?? DiskCache.get(key, gen_hash) ?? Generator.gen(key)
```

- **`Generator`** is `fn gen(&self, key: ChunkKey, scratch: &mut GenScratch) -> ChunkBlob`. It
  takes no `&mut self`, does no I/O and keeps no global state. Its inputs are `(seed, gen_hash,
  Arc<WorldPlan>)`.
  - `WorldPlan` is the small global layout: roads, sites, rivers, biome balance. It is computed
    once per seed and is itself deterministic.
- **`DiskCache`** holds pack files keyed by `(RegionKey, gen_hash)`. It is LRU by region with a
  user-set cap (LOW 2 GB, MID 8 GB, HIGH 32 GB by default). Deleting it loses nothing.
- **`DeltaStore`** holds brick-level diffs plus LOD-pyramid diffs (§6.7). It is authoritative and
  journaled.
- **Debug "cache audit":** regenerate a random 1% of cache hits and compare hashes. This catches
  generator drift or a stale `gen_hash`.

### 6.3 Residency manager (main thread, O(resident) per frame, deterministic)

**State per level.** A toroidal array of `Slot { key_tag, state: u8, blob: GpuAlloc, ver: u32,
last_seen: u32 }`. The states are `Absent → Requested → Ready(cpu) → Uploading → Resident →
Retiring`.

**Each frame:**

1. **Desired set.** Clipmap windows around the camera position p and around p + v·T_lead (T_lead is
   the measured p95 request-to-resident latency), extended by a 10–25% hysteresis margin. Add
   every simulation window (gameplay, physics islands, far edits), and the predicted set (N6) at
   lowest priority.
2. **Priority** = (level-k screen error at the chunk) × (in-frustum ? 1 : 0.5) × (feedback boost,
   N7).
   - Simulation windows first.
   - A level is never requested before its parent is resident (S2).
3. **Issue requests** up to in-flight caps: I/O 2–4, generation = worker count − 1.
   **Evict** chunks outside the desired set and hysteresis, LRU first, when the pool is above
   90%. If still above, apply N3.
4. **Publish completed uploads** (§6.4).
5. **Emit `StreamStats`** (§6.11).

**Far edits (S8).** An `EditOp` outside the LOD0 window registers a temporary simulation window.
The op is applied at the first tick when all chunks in its footprint are `Resident(LOD0)`, and
the tick *waits* for that (S7). Gameplay hides the latency with projectile flight time, or by
scheduling the event a few ticks ahead.

### 6.4 GPU pool and publish protocol

- **Segments.** N storage buffers of 128 MiB (`max_storage_buffer_binding_size` default
  [READ]), created at startup to the tier budget and never resized.
  - Addressing is `(segment: 6 bits, granule_offset: 23 bits)` in 16-B granules.
  - They are bound as an 8-binding array, or as a binding array where supported (report 02 §6.1).
- **Allocator.** One O(1) offset allocator per segment, in house (about 300 lines). It is either a
  port of the OffsetAllocator scheme (256 float bins, 2-level bitmaps) or TLSF. Live blobs are
  tracked per segment for compaction.
- **Copy-on-write.**
  1. An edited or new chunk gets a new blob.
  2. Its bytes go into the staging ring.
  3. A copy command is recorded.
  4. At the frame boundary the chunk-table entry is patched. Patches are batched into one small
     upload plus one scatter dispatch.
  5. The old block goes onto a deferred-free list keyed by `frame + FRAMES_IN_FLIGHT`.
- **Compaction.** When a segment's free space is ≥ 15% but its largest free block is smaller than
  the p99 blob size, move blobs (GPU→GPU copies, ≤ 4 MB per frame) and patch their table entries.
  The traces in §4.5 predict this will be rare.
- **Reserve.** 10% of the pool is reserved for destruction growth. When even that is exhausted,
  apply N3 and log a `budget_miss`. Never drop an edit.

### 6.5 Upload path

- **Per-frame byte budget:** LOW 8 MB, MID 16 MB, HIGH 32 MB (report 02 P0). It is scaled down
  after over-budget frames, as the reference does with `easyMs`/`heavyMs` [READ].
- **Default.** Decoders write blobs directly into the current frame's slice of a staging ring of 3
  × budget (wgpu `StagingBelt` or our own ring of `MAP_WRITE` buffers). One
  `copy_buffer_to_buffer` per blob; blobs are contiguous, so no scatter shader is needed for
  payloads.
- **UMA and ReBAR (feature-probed):** write directly into pool memory when `MAPPABLE_PRIMARY_BUFFERS`
  and a DEVICE_LOCAL|HOST_VISIBLE type are available.
- **Ordering.** Payload copies come first, table patches last, in the same submission. The
  traversal never sees a reference to bytes that are not yet written.

### 6.6 Disk formats

**Pack file** (cache and snapshots), little-endian:

```
segment file (≤ 64 MiB):  [record]*  footer
record  : magic u32 | kind u8 (Base|Delta|LodDelta|Snapshot) | codec u8 | lod u8 | rsv u8
          | key (i32 x3: RegionKey for Base, ChunkKey for deltas) | gen_hash u64
          | raw_len u32 | comp_len u32 | content_hash u64 (64-bit hash of raw, in house)
          | crc32c u32 (header+payload)
          | payload (one independently decodable frame: Base = stream-split image of the
          |          region's 64 chunk records; Delta = one chunk's brick diff)
footer  : sorted index [(RegionKey, offset, len)] | count | crc | magic
```

- **Write.** Append-only, region records in Morton order. A cold set is therefore a few large
  sequential reads, which matters for HDD.
- **Read.** One `read_at` per region (50–250 KB compressed [MEASURED, §4.3]).
- **GC.** When a segment's live fraction drops below 50%, copy its live records into the active
  segment and delete the file.
- **Validation.** CRC failure counts as a cache miss and triggers regeneration for `Base`. For
  `Delta` it is a hard error that names the record.
- **Codec** behind a trait: `Codec::{encode, decode_into(&mut [u8])}`.
  - **Default:** zstd −3 (libzstd via the `zstd` crate) on the stream-split region image, one
    frame per region. Cache, delta and snapshot records use the same codec.
  - **Cost:** the crate adds about 12 s to a clean build (it compiles C) and nothing to
    incremental builds.
  - **Justification:** files 1.5–2× smaller than the pure-Rust encoder, and 4–5× faster decode
    (§4.3).
  - **Fallback:** a decode-only `ruzstd` path stays possible for targets where C is unwelcome.
  - **Custom codec:** deferred to B-STR-1.

### 6.7 Persistence of modified world state

- **Delta record per edited chunk.**
  - A 512-bit "differs from base" brick mask.
  - For each differing brick: its B8P payload, or EMPTY, or UNIFORM(m).
  - Attribute planes (damage, temperature, fluid; report 01 §6.9) as further sections.
- **LOD pyramid deltas.** When an edited LOD0 chunk is checkpointed, its LOD1..K parents are
  downsampled from resident data and stored for the covered octant (1/8 per level, ≤ 1/7 extra).
  Destroyed areas then look correct from afar without loading LOD0.
- **Journal.** `save/journal-NNNN.log` holds `EditOp`s with tick, sequence and CRC (N8).
  - Group commit every ≤ 1 s, with fsync (S6).
  - A checkpoint is triggered every N MB of journal, at a save point, or on quit:
    1. materialize dirty chunks to deltas;
    2. write a new snapshot segment to a temp file, then fsync;
    3. rename, then fsync the directory;
    4. truncate the journal.
- **Size.**
  - A 1 m crater touches about 526 bricks × about 110 B ≈ 58 KB raw (report 01 Table C), about
    18 KB compressed at the rubble scene's ratio of 3.2, plus about 1/7 for the pyramid ≈ 21 KB
    [ESTIMATE].
  - 10,000 craters come to about 210 MB at 2.5 cm and about 1.3 GB at 1 cm [ESTIMATE].
  - The same craters as pure `EditOp`s are 10,000 × 32 B = 320 KB. This is why analytic edits stay
    as ops until physics touches them (N8).
- **Generator hot reload (S10).** Delta bricks are absolute content, so they stay valid. Unedited
  bricks re-derive from the new base. Saves record `gen_hash`; a shipped game freezes the
  generator per save version.

### 6.8 Determinism rules for generation (enforced by tests)

1. A chunk is a pure function of `(seed, gen_hash, plan, key)`. Randomness comes from a
   counter-based hash of `(seed, coords, purpose)`, never from a stream RNG shared across chunks.
2. Cross-chunk features use the gather pattern: evaluate every feature whose influence box
   overlaps the chunk, in a canonical order, with order-sensitive writes (set-if-empty) in that
   order. Seam test in CI.
3. Floats are used only with IEEE basic operations and `sqrt`. No `sin`, `exp`, `powf` or other
   libm calls, whose results may differ across platforms in the last ulp [SNIPPET RFC 3514; Rapier
   determinism guide].
   Use in-house polynomials or integer noise. No float reductions in nondeterministic order.
4. For large coordinates the integer lattice index is computed in `i64` and only the in-cell
   fraction is `f32`. The prototype's `(x as f32)/400` loses precision beyond about 2^24 voxels
   ≈ 419 km.
5. CI checks hashes of a fixed key set:
   - for 1 / N threads and shuffled order (done here);
   - across x86-64 Linux and Windows and aarch64 macOS (B-STR-8).

### 6.9 Job-system interplay

- Streaming jobs (decode, generate, encode, delta-apply) are low-priority tasks on the shared
  worker pool. Each is one chunk or one region: about 2 ms per LOD0 chunk and under 1 ms per
  coarser chunk (measured), so preemption granularity is ≤ 2 ms.
- Simulation jobs preempt at task boundaries.
- I/O runs on 2–4 dedicated blocking threads that never compute.
- Results reach the main thread through a lock-free queue. Installation into simulation-visible
  state happens at tick boundaries in Morton order (S7).

### 6.10 Interfaces (Rust sketch)

```rust
pub struct ChunkKey { pub lod: u8, pub x: i32, pub y: i32, pub z: i32 }
pub struct ChunkBlob(pub Box<[u8]>);            // == GPU/disk image (N5), 16-B granules

pub trait ChunkGenerator: Send + Sync {
    fn gen_hash(&self) -> u64;
    fn generate(&self, key: ChunkKey, scratch: &mut GenScratch) -> ChunkBlob;   // pure
    fn materialize_pending(&self, key: ChunkKey, bricks: &[u16], out: &mut Vec<u8>); // N1
}
pub trait Codec: Send + Sync { fn encode(&self, raw: &[u8], out: &mut Vec<u8>); fn decode_into(&self, comp: &[u8], out: &mut [u8]) -> Result<(), DecodeError>; }

pub struct ViewState { pub pos: DVec3, pub vel: Vec3, pub frustum: Frustum, pub q_tier: f32 }
pub struct Budgets { pub vram_bytes: u64, pub upload_bytes_per_frame: u32, pub gen_jobs: u32, pub io_inflight: u32 }

pub struct Streamer { /* residency tables, pools, queues */ }
impl Streamer {
    pub fn update(&mut self, view: &ViewState, sim_windows: &[IAabb], b: &Budgets) -> FramePlan; // main thread, O(resident)
    pub fn sim_ready(&self, footprint: IAabb) -> bool;            // all LOD0 chunks resident & installed
    pub fn record_edits(&mut self, tick: u64, ops: &[EditOp], dirty: &[ChunkKey]); // journal + dirty marks
    pub fn checkpoint(&mut self) -> io::Result<SaveReport>;       // atomic (6.7)
    pub fn stats_json(&self) -> String;                          // 6.11
}
```

**Provides:** residency, GPU pool buffers and table patches, `sim_ready`, persistence, stats.
**Needs:** the B8P encoder and decoder (report 01), the traversal fallback-to-parent rule and the
feedback bitmaps (report 02), deterministic `EditOp`s plus "physics touched" flags (physics), the
world plan and generator (worldgen).

### 6.11 Inspection

`stream_stats.json` per frame, and aggregated per second:

- resident chunks and bytes per level;
- pool high-water, free, largest free block and fragmentation per segment;
- requests by stage;
- p50/p95/p99 request→resident latency per level;
- **hole-frames**: pixels whose ray fell back more than one level;
- upload bytes against budget;
- cache hit rate;
- generation ms per chunk;
- deferred and materialized bricks;
- journal bytes since the last checkpoint.

---

## 7. Proposed benchmark experiments

### 7.1 Run in this session (throwaway prototype, not committed)

Directory: `/tmp/claude-0/s/285910156668/scratchpad/proto-streaming/`, a single `src/main.rs`
plus `src/scenes.rs` copied from report 01's prototype. Dependencies: `zstd 0.13.6` (libzstd
1.6.0), `lz4_flex 0.14.2`, `ruzstd 0.9.1`.

Commands (binary `proto_streaming`, release build, built in several target directories as the
code evolved; the final source has all modes):

| Mode | What it measures | Output file |
|---|---|---|
| `gen` / `alloc` | Seam test, per-level generation throughput for 1/2/4 threads, hash identity, order independence; then the LOW/MID/HIGH allocator traces | `out_gen_alloc.jsonl` (first run, overlapped with other jobs), `out_alloc2.jsonl` |
| `defer` | N1 correctness check plus N1 throughput | `out_defer.jsonl`, `out_defer4.jsonl` |
| `codec` | §4.3 scene codec table | `out_codec.jsonl` |
| `genrep` | 3 repetitions × N1 off/on × 1/4 threads, with hashes | `out_genrep.jsonl` |
| `gencodec` | §4.3 generator-output compression per level | `out_gencodec.jsonl` |
| `EDIT_P=0.5 STORM=1 … allocstorm` | Generation again, then the MID storm trace | `out_storm.jsonl` |

**Facts about the runs.**

- Run on 2026-12-15, Rust 1.97.0, repo at `74abd60`.
- Machine: 4 vCPU Xeon @ 2.30 GHz, 15 GB RAM, Linux 6.18, shared VM.
- Every hash and correctness check passed in every run: 3 runs of per-level thread and order
  checks, 2 seam runs, 2 N1 checks.
- Throughput numbers are reported as min–max over the runs.
- Some runs overlapped with others (the first `gen` run and `gencodec`). That depresses their
  multi-threaded throughput, which is why §4.2 gives ranges.
- No number in this report comes from a GPU.

### 7.2 Proposed

| ID | Question | Method | Runs here? |
|---|---|---|---|
| B-STR-1 | Codec ratio and decode speed on *engine* content and chunk-sized frames | Run the §4.3 harness on real worldgen output and post-destruction snapshots. Compare per-chunk and per-region frames, zstd with a trained dictionary, and an in-house split-stream rANS. | CPU |
| B-STR-2 | Can an optimized generator sustain ≥ 2× the LOD0 intake on LOW CPUs? | Port the real generator; SIMD noise; measure m²/s per core per level against §4.1 targets, with N1 on and off. | CPU (relative); LOW-tier CPU for absolute |
| B-STR-3 | O(1) allocator cost and fragmentation | Implement OffsetAllocator- and TLSF-style allocators. Replay §4.5 traces plus recorded game traces; ns per op and high-water. | CPU |
| B-STR-4 | End-to-end streaming correctness and latency | A trace-driven simulator of the full pipeline (real decode and generation, throttled I/O model, upload budget). Metrics: hole-frames, p99 latency, peak RAM/VRAM for walk, sprint, vehicle, turnaround and teleport. Compare full windows against annular rings, and N2 on against off. | CPU (I/O modelled) |
| B-STR-5 | Upload cost on real GPUs | Staging ring vs `write_buffer` vs ReBAR direct; GPU frame-time impact at 8/16/32 MB per frame | real GPU; lavapipe for correctness |
| B-STR-6 | Cold-start and fast-travel time to the first frame and to full detail | Measure on NVMe, SATA SSD and HDD with caches cold and warm, generation vs cache hit | real machines; CPU parts here |
| B-STR-7 | Crash consistency and journal replay | Fault injection (kill -9 at random points, truncated writes, CRC flips), then verify recovery to the last group commit. Replay time vs journal size. | CPU |
| B-STR-8 | Cross-platform generation determinism | Fixed key set hashes on x86-64 Linux/Windows and aarch64 macOS, in CI | x86 here; others need machines |
| B-STR-9 | Visibility-feedback residency (N7) vs pure rings | VRAM saved vs extra hole-frames on recorded paths | real GPU; lavapipe for correctness |
| B-STR-10 | `pread` pool vs io_uring | Random 50–250 KB region reads (the measured frame sizes) at queue depth 4–64 on NVMe, SATA SSD and HDD | real NVMe (this VM's disk is not representative) |
| B-STR-11 | N1 exposure cost | Destruction scripts in the simulation window: materialization latency, frame-time spikes, memory | CPU |
| B-STR-12 | Destruction storm memory | The §4.5 storm trace extended with real `EditOp` statistics from physics | CPU |
| B-STR-13 | Compile-time cost of codec dependencies | Clean and incremental builds inside the engine workspace: `zstd` (C) vs `ruzstd` vs `lz4_flex` vs in-house. A first clean-build pass is done (§4.3: 11.7 / 1.5 / 0.7 s). | CPU |

---

## 8. Risks and open questions

1. **Generation speed is the critical path.** The measured unoptimised terrain generator needs
   4.3–4.6 cores to sustain a MID sprint, and real content will be heavier.
   - If B-STR-2 cannot reach about 2× intake on LOW CPUs, LOD0 must be pre-baked for the playable
     area. That would cost 5–11 GB/km² of disk at 2.5 cm (85–175 GB for 16 km², §4.4), and the
     design would fall back toward the reference's approach for LOD0 only.
   - **S3 is not met today for never-visited, arbitrary teleport targets.** Full-detail
     generation of the MID window takes 27–61 s on 4 cores (§4.7). Pre-generated fast-travel
     nodes, baked coarse levels and progressive refinement cover the common cases. Arbitrary
     targets need a generator ≥ 4–8× faster, or N4.
2. **N1 exposure spikes and mass bookkeeping** (see N1). Open: whether physics needs exact
   per-material counts for unexposed volume, or analytic generator integrals suffice.
3. **Direct-LOD vs downsampled mismatch.** Direct generation at level k differs from the
   majority-downsampled LOD0, which can pop at ring boundaries. Edited areas use downsampled LOD
   deltas, so edited and unedited regions use different rules. Needs a visual metric (SSIM, as in
   Aokana) on a real GPU.
4. **Budget estimates assume terrain-like content and full windows without visibility
   culling.** Dense forest and city may exceed MID budgets; N3 and N7 must cover that.
   Unverified.
5. **Upload bandwidth during fast travel.** A MID cold set (1.2 GB) at the normal 16 MB per frame
   takes 1.25 s. Meeting S3 needs a temporarily raised upload budget, whose real cost on PCIe 3
   ×16 LOW systems is unknown (B-STR-5).
6. **Deltas against an evolving base.** If the generator changes after release, edited bricks keep
   their old content beside new unedited bricks, producing seams. Policy: freeze `gen_hash` per
   save, and run an explicit migration tool.
7. **Persistent rubble growth.** Long sessions with constant destruction grow the delta store
   without bound. A compaction policy is needed (for example, re-basing a fully rubble-filled
   region into its own "baked" record), as are product decisions on save size.
8. **Far edits stall simulation ticks** until LOD0 is resident (S7). Gameplay must budget for the
   latency (B-STR-4 provides the p99).
9. **Multiplayer** (server-authoritative deltas) is compatible with the record format but not
   designed here.
10. **1 cm voxels.** Intake ×2.5 and per-crater delta bytes ×6.25 [ESTIMATE]. Generation per m² at
   LOD0 rises about 6.25× while the LOD0 area intake falls 2.5×, so the net generation load per
   second is about 2.5× that of 2.5 cm. Possible only with strong caching and N1/N2.

---

## 9. References

Marked by what I did with each source in this session.

**[READ]**
- Reference engine source and docs: https://github.com/yoshie3000/voxel-engine, local read-only
  clone. Files: `src/world/WorldStream.{h,cpp}`, `src/world/VoxelWorld.{h,cpp}`,
  `src/render/Renderer.cpp`, `src/app/Options.h`, `src/world/WorldGen.{h,cpp}`, `README.md`,
  `docs/ARCHITECTURE.md`, `docs/GOTHIC.md`, `wiki/index.html`.
- Fang, Wang, Wang. *Aokana: A GPU-Driven Voxel Rendering Framework for Open World Games*,
  PACMCGIT 8(1), 2025. https://arxiv.org/abs/2505.02017 (§3.4, §4.2, Table 1 read).
- zstd README benchmark table: https://raw.githubusercontent.com/facebook/zstd/dev/README.md
- LZ4 README benchmark table: https://raw.githubusercontent.com/lz4/lz4/dev/README.md
- Zstandard seekable format:
  https://raw.githubusercontent.com/facebook/zstd/dev/contrib/seekable_format/zstd_seekable_compression_format.md
- Aaltonen, OffsetAllocator README: https://github.com/sebbbi/OffsetAllocator
- Jasny et al. *High-Performance DBMSs with io_uring: When and How to use it*, 2025 (abstract):
  https://arxiv.org/abs/2512.04859
- Duda. *Asymmetric numeral systems*, 2013 (abstract): https://arxiv.org/abs/1311.2540
- wgpu 31.0.1 and wgpu-types 31.0.1 crate sources (limits, features, StagingBelt; no sparse
  API): https://crates.io/crates/wgpu
- Reports 01 and 02 in this repository: `docs/research/01-voxel-representation.md`,
  `docs/research/02-rendering-gpu.md`.

**[SNIPPET]** (abstract or search excerpt only)
- Crassin, Neyret, Lefebvre, Eisemann. *GigaVoxels*, I3D 2009:
  https://hal.archives-ouvertes.fr/inria-00345899
- Tanner, Migdal, Jones. *The Clipmap: A Virtual Mipmap*, SIGGRAPH 1998:
  https://www.graphicon.ru/oldgr/library/siggraph/98/papers/tanner/tanner.pdf
- Losasso, Hoppe. *Geometry Clipmaps*, SIGGRAPH 2004: https://hhoppe.com/proj/geomclipmap/
- Karis et al. *Nanite*, SIGGRAPH 2021 Advances:
  https://advances.realtimerendering.com/s2021/Karis_Nanite_SIGGRAPH_Advances_2021_final.pdf
- Hoetzlein. *GVDB*, HPG 2016: https://diglib.eg.org/handle/10.2312/hpg20161197
- Museth. *NanoVDB*, 2021: https://research.nvidia.com/labs/prl/nanovdb/nanovdb2021.pdf
- Barrett. *Sparse Virtual Textures*: https://silverspaceship.com/src/svt
- Masmano et al. *TLSF*, ECRTS 2004, and SPE 2008:
  https://www.cs.york.ac.uk/rts/publications/Masmano2008.html
- Crotty, Leis, Pavlo. *Are You Sure You Want to Use MMAP in Your DBMS?*, CIDR 2022:
  https://www.pdl.cmu.edu/ftp/Database/p13-crotty.pdf
- Haas, Leis. *What Modern NVMe Storage Can Do, And How To Exploit It*, PVLDB 16, 2023:
  https://www.vldb.org/pvldb/vol16/p2090-haas.pdf
- Pillai et al. *All File Systems Are Not Created Equal*, OSDI 2014:
  https://www.usenix.org/conference/osdi14/technical-sessions/presentation/pillai
- Vulkan sparse resources:
  https://docs.vulkan.org/spec/latest/chapters/sparsemem.html
- Sparse binding performance reports (NVIDIA forum):
  https://forums.developer.nvidia.com/t/sparse-texture-binding-is-painfully-slow/259105
- WebGPU sparse resources discussion: https://github.com/gpuweb/gpuweb/issues/455
- VMA usage patterns and ReBAR:
  https://gpuopen-librariesandsdks.github.io/VulkanMemoryAllocator/html/usage_patterns.html
- NVIDIA GDeflate / DirectStorage:
  https://developer.nvidia.com/blog/accelerating-load-times-for-directx-games-and-apps-with-gdeflate-for-directstorage
  and https://www.tomshardware.com/video-games/pc-gaming/3dmark-gets-new-directstorage-benchmark-gdeflate-measures-transfer-rates-from-nvme-ssd-to-gpu-vram
- Minecraft region format: https://minecraft.fandom.com/wiki/Region_file_format
- Distant Horizons changelog: https://modrinth.com/mod/distanthorizons/version/2.4.0-b-1.20.4
- McKendrick. *Continuous World Generation in No Man's Sky*, GDC 2017:
  https://gdcvault.com/play/1024265/
- van Muijden. *GPU-Based Procedural Placement in Horizon Zero Dawn*, GDC 2017:
  https://www.guerrilla-games.com/media/News/Files/GDC2017_VanMuijden_GPUBasedProceduralPlacementInHorizonZeroDawn.pdf
- Teardown frame breakdown: https://acko.net/blog/teardown-frame-teardown/
- Teardown multiplayer determinism:
  https://80.lv/articles/teardown-developer-breaks-down-multiplayer-and-voxel-destruction-tech
- AMD Brixelizer: https://gpuopen.com/manuals/fidelityfx_sdk/techniques/brixelizer/
- Rust float semantics, RFC 3514: https://rust-lang.github.io/rfcs/3514-float-semantics.html
- Rapier physics determinism guide: https://rapier.rs/docs/user_guides/rust/determinism/

**[RECALLED]** (not verified here)
- A Rust port of OffsetAllocator exists (`offset-allocator` crate, by Patrick Walton):
  https://crates.io/crates/offset-allocator
- Typical drive bandwidths (NVMe 3–7 GB/s, SATA SSD about 0.5 GB/s, HDD 100–250 MB/s), PCIe 3.0 ×16
  at about 12–13 GB/s in practice.
- Common 64 KiB sparse page granularity.
- WGSL float precision is not bit-exact across vendors.
- Flight-simulator speed-dependent LOD.
- The fsync-plus-rename atomic-replace pattern.
- The user-supplied video *AI Wrote Its Own Voxel Engine in 2 Days*,
  https://www.youtube.com/watch?v=UZ0Gs95shx0, which I did not watch. Its content is taken to
  match the repository above.
