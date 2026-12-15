# Critique: GPU performance, memory bandwidth and frame-time stability

Phase-1 cross-critique. Date: 2026-12-15. Repo commit: `88ea4d5`.
Critic lens: the rendering lead. The questions are where GPU time and bytes go per frame, what
makes the frame time spike, and whether the subsystems' GPU-facing contracts fit together.

**Reports critiqued in depth:**

- 01 voxel representation
- 03 physics and destruction
- 04 lighting and materials
- 05 streaming and memory

**Read for cross-subsystem conflicts:** 02 rendering, 06 architecture, 07 benchmarking.

**Evidence tags:**

- **[MEASURED]**: produced by this critique's prototype (§2), on this machine.
- **[READ]**: I read the source in this session.
- **[SNIPPET]**: I saw only a search result or abstract.
- **[RECALLED]**: from memory, not verified here.
- **[ESTIMATE]**: arithmetic, with the derivation shown.

"Report NN §x" refers to the team reports in `docs/research/`.

---

## 1. Verdict in one page

The individual reports are careful, and most of their measured claims hold up. The problem is
their **joints**. The GPU frame sits on top of contracts that the reports define differently.

**High severity (must be resolved before an ADR):**

1. **Two incompatible GPU world formats exist** (F1).
   - Reports 01, 03, 05 and 06 build on 01's B8P/SBT: 64³ chunks, 4³-blocked bit order,
     palette plus rank over *occupied* voxels, no distance fields below chunk level, and
     "CPU = GPU = disk bytes".
   - Reports 02 and 04 build on 02's format: 32³ sectors, AADF in empty entries, 2³-voxel cell
     masks, materials only for *exposed* voxels, and a fixed-size brick slot of about 170 B plus
     the payload.
   - Each side's derived designs (05's no-transcode blob, 04's tile masks and slots, 03's
     one-`u64` granular cells) break under the other format.
2. **Brick identity is undefined and collides with copy-on-write** (F2).
   - Report 05 copy-on-writes whole *chunk blobs*, and 01's brick references are payload offsets.
   - Every edit therefore changes the address of every brick in the chunk.
   - Report 02's TAAU history test, report 04's lighting history test, and report 04's
     `light_page[slot]` array are all keyed by that address. Each edit then invalidates temporal
     history over whole 1.6 m chunks.
   - Sustained simulation edits make that invalidation permanent: fire at 15 Hz, granular
     write-back at 30 Hz, and fragment bake-back.
3. **Destruction-time GPU cost of dynamic bodies is unbounded and unowned** (F3).
   - Report 02 rasterizes body proxies and handles secondary rays with per-chunk entity lists.
   - Report 04 proposes a voxelized debris overlay instead.
   - Neither estimated a collapse. With 03's own budgets and bake rates, thousands of unbaked
     fragments persist for 10–30 s on LOW [ESTIMATE].
   - Shadow and GI rays crossing the debris cloud then pay roughly 5× their normal cost
     [ESTIMATE, §4].
4. **Upload cost is wrongly budgeted as "overlapped"** (F4).
   - wgpu exposes exactly one queue [READ, wgpu 31.0.1 source], so the copy cannot overlap
     rendering as report 07 assumes.
   - The RTX 4060 has a PCIe 4.0 ×8 link [SNIPPET]. On a PCIe 3.0 board, 05/02's 16 MB per frame
     costs about 2.0–2.5 ms of serialized GPU time.
   - Report 07 allocates 0.5 ms for it, and MID has only 0.6 ms of reserve.

**Medium severity:** ten findings (M1–M10, §5). They cover:

- AADF repair under insert-heavy destruction;
- low-sun shadow cost (measured 1.6–4.8×);
- VSRC new-tile budget saturation from camera motion (measured: riding saturates LOW);
- storage-binding limits and segment selection;
- inconsistent LOD and pixel-footprint conventions (2–5× disagreement in LOD0 area);
- unbudgeted lighting passes;
- an FP32-only throughput model (measured bytes per ray suggest otherwise);
- no water render path;
- the overstated premise of 02's GPU edit operators;
- unbudgeted simulation→GPU data flows.

**Well-founded (I would keep these as they are):** see §3. In short:

- B8P palette-rank compression;
- the separate simulation planes;
- the toroidal clipmap tables;
- payload-first, table-last publishing;
- the CPU-authoritative, GPU-cosmetic physics split;
- VSRC's factorized cache with capped per-frame work;
- the measured allocator choice;
- seed + journal.

---

## 2. Measurements made for this critique

### 2.1 Prototype

**Location.** `/tmp/claude-0/s/285910156668/scratchpad/proto-gpucritic/` (throwaway, not in the
repo). `src/main.rs`, 1,096 lines, sha256 `474ea03b…6cef012`.

**Basis.** It reuses report 04's `gi_bench` world builder and 3-level tracer (64³ chunk / 8³
brick / voxel DDA), copied unchanged apart from visibility. That tracer has **no AADF and no
cell masks**, so its absolute step counts are 2–3× those of report 02's T4. Ratios between
conditions are the robust output.

**Scenes.** 1024 × 512 × 1024 voxels (25.6 × 12.8 × 25.6 m), 2.5 cm voxels, the same scenes as
report 04. The world is only 25.6 m wide, so long rays are truncated at its edge.

**Commands** (`cargo build --release` first; outputs are `out_*.jsonl` in the same directory):

| Command | Experiments |
|---|---|
| `./target/release/gpucritic terrain` and `./target/release/gpucritic forest rubble city` | E1–E3 |
| `./target/release/gpucritic --motion terrain city`, then `LOW=1 ./target/release/gpucritic --motion terrain` | E4 |
| `./target/release/gpucritic --sectors terrain city` | E5 |
| `./target/release/gpucritic --pool terrain forest rubble city` | E6 |

**Machine.** 4 vCPU Xeon @ 2.30 GHz (AVX-512), 15 GB RAM, rustc 1.97.0, run 2026-12-15. All
outputs are counts. No timing in this critique is a GPU timing.

**Camera.** 1.7 m above the ground near one corner, looking diagonally into the scene, pitch −8°,
60° vertical FOV. The LOD0 hand-off distance is report 02's t_hand = s₀/(θ·κ), with
θ = 2·tan 30°/H_internal. Hits beyond t_hand are keyed as LOD1/2 tiles by coarsening the voxel
coordinate (an approximation).

### 2.2 Results

#### E1: distinct VSRC tiles hit by primary rays

Tiles are (4³ cell × face). The comparison is against report 04's bound of
pixels/(4κ)² (face-on) to pixels/(4κ) (grazing).

| Scene | LOW 720p κ=2: tiles | MID 1080p κ=1: tiles | HIGH 1440p κ=1: tiles | Tiles per hit pixel |
|---|---|---|---|---|
| terrain | 35,282 | 72,084 | 87,691 | 0.04–0.07 |
| forest | 33,637 | 98,689 | 118,535 | 0.04–0.06 |
| rubble | 11,397 | 15,417 | 17,294 | 0.008–0.02 |
| city | 5,666 | 27,172 | 33,441 | 0.011–0.024 |
| 04's bound (face-on / grazing) | 14,400 / 115,200 | 129,600 / 518,400 | 230,400 / 921,600 | |

Report 04's visible-tile bound holds with a 4–30× margin at MID and HIGH. This *supports* 04's
pool sizing (§3).

#### E2: sun shadow rays per pixel against sun elevation

MID 1080p, azimuth 30°. The cost column is the SIMD32 cost, Σ over 8×4 tiles of 32 × the tile's
maximum steps, divided by pixels. It includes idle lanes for back-facing and sky pixels.

| Scene | Mean steps, 3° / 10° / 35° / 60° | Lane-steps per pixel, 3° / 10° / 35° / 60° | Ratio 3° : 35° | Primary pass, lane-steps per pixel |
|---|---|---|---|---|
| terrain | 65.9 / 62.6 / 43.2 / 32.1 | 25.6 / 22.6 / 14.5 / 10.4 | **1.77** | 81.6 |
| forest | 56.0 / 44.7 / 31.7 / 27.9 | 22.4 / 18.1 / 14.2 / 12.4 | **1.58** | 72.0 |
| rubble | 22.5 / 26.7 / 30.3 / 27.1 | 8.5 / 10.0 / 11.1 / 10.0 | 0.77 | 57.7 |
| city | 211 / 120 / 43.1 / 26.7 | 77.7 / 44.1 / 16.1 / 10.1 | **4.8** | 43.9 |

#### E3: upload bytes per blast

This compares brick-granular copy-on-write (COW) with whole-chunk-blob COW (report 05 §6.4).

- Brick payload: 110 B, 01's measured mean; plus a 4 B reference.
- Chunk blob: 144 B header + 4 B per non-empty brick + 110 B per mixed brick.
- 20 blasts per radius, centred on random surface voxels.

| Scene | r = 0.5 m: bricks / chunks / amplification | r = 1 m | r = 3 m |
|---|---|---|---|
| terrain | 94 / 4.0 / 3.9× | 460 / 8.7 / 2.2× | 7,960 / 44 / 1.15× |
| forest | 110 / 3.1 / 9.6× | 578 / 7.6 / 4.5× | 5,419 / 35 / 1.5× |
| rubble | 106 / 3.4 / 10.9× | 588 / 7.7 / 4.1× | 9,981 / 51 / 1.4× |
| city | 57 / 2.2 / 3.1× | 219 / 5.2 / 2.1× | 2,595 / 31 / 1.35× |

#### E4: first-time-seen VSRC tiles per frame (60 Hz)

The camera moves forward; frames 6–35 are counted.

| Configuration | Speed | Mean | Max | Report 04's per-frame cap for new or dirty tiles | Share of cap |
|---|---|---|---|---|---|
| LOW terrain | 8 m/s | 1,429 | 2,182 | 4,000 | 36–55% |
| LOW terrain | 20 m/s | 3,411 | 4,122 | 4,000 | **85–103%** |
| MID terrain | 8 m/s | 2,521 | 4,493 | 12,000 | 21–37% |
| MID terrain | 20 m/s | 4,545 | 8,087 | 12,000 | 38–67% |
| MID city | 8 / 20 m/s | 776 / 1,565 | 1,215 / 8,011 | 12,000 | 6–67% |
| Camera cut (first frame) | — | 72,084 (MID) / 35,282 (LOW) | | | 6 / 9 frames at the cap |

#### E5: memory footprint per ray

This counts distinct 32-byte sectors touched under `gi_bench`'s layout: u8 chunk states, u32
brick table, 64 B occupancy per brick. It assumes no L2 reuse between warps.

| Ray class | Dependent loads per ray | Distinct sectors per ray | Bytes per ray |
|---|---|---|---|
| Primary, 8×4 tile, terrain / city | 94 / 53 | 1.28 / 0.72 | **41 / 23** |
| Incoherent cosine ray ≤ 0.5 m, terrain / city | 19 / 23 | 4.45 / 5.77 | 142 / 185 |
| Incoherent cosine ray, unbounded, terrain / city | 23 / 54 | 6.50 / 16.9 | **208 / 542** |

These figures exclude hit shading: material fetch and VSRC lookup add an estimated 3–5 sectors.

#### E6: VSRC pool entries implied by 04's page-per-brick allocation

Pages hold all exposed tiles of a brick, rounded to size classes 4/8/16/32/48. The count covers
LOD0 bricks hit on screen.

| Scene | LOW: visible tiles → entries | MID: visible tiles → entries | Ratio |
|---|---|---|---|
| terrain | 20,003 → 78,592 | 66,164 → 438,892 | 3.9–6.6× |
| forest | 20,064 → 84,384 | 93,639 → 396,300 | 4.2× |
| rubble | 8,855 → 36,496 | 13,819 → 63,936 | 4.1–4.6× |
| city | 2,279 → 2,744 | 24,510 → 40,800 | 1.2–1.7× |

---

## 3. What is well-founded

**Report 01:**

- **B8P palette + rank compaction.** Lossless, 3.9–5.9× smaller than the reference engine's
  layout, and verified against two other structures. Its mean of 87–133 B per mixed brick is the
  best bytes-per-brick figure in any report. Bytes per brick are what bound both VRAM and
  incoherent-ray bandwidth (E5).
- **Separate attribute and simulation planes.** This keeps the traversal stream small and
  cache-friendly. It is the most important bandwidth decision in the whole design.
- **Other sound choices:**
  - toroidal clipmap tables with O(1) addressing;
  - payload COW with fence-delayed free (N7), at *brick* granularity;
  - full-brick bits that let shadow rays stop with no payload fetch;
  - the 4³-blocked bit order (N2), which is used by 03 and 06;
  - DAGs deferred to a measured far-field experiment (B-FAR).
- **Honest flagging.** GPU traversal speed is labelled unproven.

**Report 03:**

- **CPU-authoritative, GPU-cosmetic physics.** From a rendering-stability point of view this is
  the right call. It removes GPU→CPU readback latency, cross-vendor float non-determinism, and
  any coupling between GPU frame time and simulation correctness.
- **Budgets in core-ms with an explicit degrade order** (fragment-size floor first, never drop a
  tick).
- **A fragment LOD driven by an active-body budget** (450 / 900 / 2,300).

These are exactly the levers the GPU side needs.

**Report 04:**

- **Factorized cache entries.** Storing sun, sky and bounce separately lets time-of-day and
  weather react in the same frame.
- **Capped per-frame VSRC work.** Destruction turns into latency, not frame time, by
  construction.
- **Pool sizing.** E1 measured visible tiles at 0.008–0.07 per hit pixel, well inside 04's
  bound. The 2¹⁹ / 2²⁰ / 2²¹ pools are adequate for on-screen tiles at LOD0 (but see E6 and L2).
- **Rejections backed by numbers:** VCT (memory and leaks) and DDGI as the detail source.
- **A per-feature ms table.** It exists, which makes it criticisable.

**Report 05:**

- **Allocator choice from a measured trace.** Best-fit chunk blobs add +1.5–3.4%; buddy adds
  +44–46%.
- **Rejection of sparse binding**, correct for wgpu.
- **Publish ordering.** Payload copies go first and table patches last, in one submission.
- **Decoders write straight into staging.** This avoids the extra CPU memcpy that
  `Queue::write_buffer` would add on the submitting thread.
- **Budget-driven q coarsening, and never dropping an edit.**

**Report 07:** its flags on the MID 0.6 ms reserve and on the HIGH-120 lighting overrun are
correct. Several findings below eat into that same reserve.

---

## 4. High-severity findings

### F1. Two incompatible GPU world formats (01/03/05/06 against 02/04)

**The two formats:**

| Aspect | 01 B8P/SBT (used by 03, 05, 06) | 02 sector/brick (used by 04) |
|---|---|---|
| Top node | 64³ chunk: two 512-bit masks plus compacted `u32` refs; Chebyshev distance only at chunk level | 32³ sector `[u32; 64]`; AADF 6×5 bits (sector) and 6×2 bits (brick) |
| In-brick hierarchy | `[u64; 8]` = 2³ blocks of 4³ voxels (N2) | `occ [u64; 8]` (order unspecified) plus `cell: u64` = 4³ cells of 2³ voxels |
| Materials | `u16` palette plus rank over **occupied** voxels | exposed mask plus 8 × `u16` rank prefixes plus indices over **exposed** voxels |
| Bytes per mixed brick | **87–133 B measured** (01 §4.5) | ≈ 170 B header + ≈ 60 B payload ≈ **230 B est.** (02 §6.1) |
| Identity | payload offset in 16 B granules | 30-bit brick slot |
| Edits | no distance-field repair below chunk level | AADF zeroing on insert, lazy rebuild |
| CPU = GPU bytes | yes (05 N5 depends on it) | no: the GPU drops interior materials, so the CPU must transcode using neighbour bricks |

**Problem.**

1. **Each half of the team designed against a different format.**
   - 05's "the decompressed chunk image is byte-identical to the GPU blob, so there is no
     transcode step" is false under 02's format.
   - 04's tile masks "derive from 02's exposed mask", and its `light_page` is keyed by 02's slot.
   - 03 N6 (a granular cell = one `u64` popcount) and 06's LOD-2 masks need 01's 4³-block
     order; 02's 2³-cell order breaks them.
2. **02's exposed-rank payload (02 N1) is larger than 01's B8P, not smaller.**
   - 02's "~2.8× smaller" compares against *dense 1 B per voxel* (576 B), not against B8P.
   - N1 adds a fixed 80 B (64 B exposed mask + 16 B rank prefixes) to save part of B8P's
     23–69 B of palette and indices.

   [ESTIMATE] A typical two-material brick (01 Table A: 107k of 148k terrain bricks have k = 2):
   - B8P full-brick indices: 512 × 1 bit = 64 B.
   - N1: about 13% exposed × 512 × 1 bit ≈ 8 B, plus 80 B = 88 B.

   N1 only wins at 4-bit or wider indices: 256 B for B8P against ≈ 110 B for N1.
3. **Exposure depends on neighbours.** With exposed-only payloads, an edit in brick A changes the
   payload of up to 6 neighbour bricks, across chunk boundaries. That multiplies upload and COW
   work per edit, which is the opposite of 02's "edits are cheap and local".

**Consequence.** The VRAM budgets do not transfer. 05 and 07's 0.37 / 1.31 / 4.5 GB assume
about 140 B per mixed brick. Under 02's format the same content needs about 1.6–2.3× that
[ESTIMATE: 230 B ÷ 100–140 B].

**Recommendation.**

- Adopt **one** format: B8P's occupancy bit order and palette-rank payload.
- Allow per-brick *encoding variants* that the encoder chooses by size. Exposed-compaction is
  one, used when idx_bits ≥ 4.
- Add 02's cheap traversal aids as optional header fields: a 64-bit 2³-cell summary (8 B), a
  brick summary for N5 (4 B), and a generation counter (2 B).
- Settle the AADF question separately (M1).

**Settling experiment B-FMT-1** (runs **here**, CPU).

- Implement both encodings in one harness on 01's four scenes, plus post-blast snapshots.
- Report:
  - bytes per brick;
  - distinct 32-B sectors and dependent-load depth per ray class (E5 instrumentation);
  - steps per ray;
  - bytes re-encoded and uploaded per edit, *including neighbour exposure changes*.
- Decide by an ADR. GPU confirmation follows through B1 (needs a real GPU).

---

### F2. Brick identity: whole-chunk COW against slot-keyed GPU history and caches

**The claims involved:**

- 05 §6.4: "An edited or new chunk gets a new blob … the old block goes onto a deferred-free
  list".
- 01 §6.3: brick refs are payload offsets.
- 02 N3 and 04 §6.5(5): history is accepted only for the same (brick slot, generation).
- 04 §6.3: "per resident brick slot (parallel array, 4 B): light_page".

**Problem.**

1. **Identity churn.** With chunk-granular COW, one changed voxel moves every brick of that chunk
   to a new address.
   - E3: a 0.5–1 m blast touches 2.2–8.7 chunks [MEASURED]. Every pixel showing those chunks
     loses TAAU and lighting history, not only pixels on changed bricks.
   - 02's escape hatch ("or a known successor") would need a remap of every brick in the chunk
     per edit.
2. **Sustained edits make it permanent.** 03 §6.1 runs fire at 15 Hz and granular at 30 Hz
   ("settled cells write voxels back"), plus per-tick fragment bake-back.
   - A chunk near any active process is re-COWed every 2–4 frames.
   - TAAU (02 N5's coverage-stochastic LOD) and VSRC hysteresis need 8–32 frames of history.
   - Fires, sand piles and settling rubble would therefore shimmer permanently. Their GI would
     also never converge, because pages keyed by slot are lost or re-seeded on every re-COW.
3. **`light_page` has no dense key in B8P.**
   - Keyed by 16-B granule offset, it costs 4 B per 16 B, i.e. 25% of the pool: **≈ 92 MB on
     LOW, 330 MB on MID and 1.1 GB on HIGH**, against 04's 8 / 8 / 16 MB [ESTIMATE from 05's
     0.37 / 1.31 / 4.5 GB].
   - Keyed by a dense brick count of about 2.6 M / 9.4 M / 32 M bricks, it costs **10 / 37 /
     128 MB** [ESTIMATE: 05's 9.47 B per column × 1,600 columns per m² ÷ 107 mixed bricks per m²
     ≈ 142 B per brick].
   - 04 assumed "~2 M bricks".
4. **Upload amplification.** Chunk-blob COW uploads 1.15–10.9× the bytes of brick-level COW
   [MEASURED, E3]. The worst ratios are for the small, frequent blasts. For a large clear-cut
   (02's field cut), chunk COW re-uploads every touched chunk blob: about 5–8 k chunks ×
   30–50 KB ≈ 150–400 MB [ESTIMATE].

**Recommendation.**

- Give every resident brick a **stable 32-bit `BrickId`**. It is assigned at residency and
  retired at eviction, never changed by edits.
- Store it in the payload header (+4 B per brick, about 3%). It also gives 04 a dense key.
- The visibility buffer (VB) stores the `BrickId`. The generation counter is per `BrickId` and
  is bumped only when *that* brick's content changes.
- Edits COW **per brick** into an edit arena. A background job re-packs chunk blobs into
  contiguous form without changing ids.

This keeps 05's measured chunk-blob streaming and fragmentation results for loads, and gives
edits brick granularity.

**Settling experiment B-ID-1** (runs **here**, CPU reference renderer).

- Replay a scripted edit trace at 03's tick rates against both schemes: fire on 2,000 bricks at
  15 Hz, granular settling at 30 Hz, 1 m blasts at 1–10 per second, bake-back at its budget.
- Count per frame:
  - history-rejected pixels;
  - VSRC tiles reset;
  - upload bytes;
  - allocator operations.
- Accept the scheme that keeps history-rejected pixels within the screen area of the changed
  bricks plus one brick.

---

### F3. Dynamic bodies during a collapse: GPU cost unbounded and owned by nobody

**The claims involved:**

- 02 N7 and P2: OBB proxy raster plus fragment-shader march; "entity lists for secondary rays,
  NAADF-style, ~10 %".
- 04 N10: "bodies are voxelized into a sparse 5–10 cm grid each frame … 50k bodies … 0.1–0.3 ms".
- 07: P2 is allocated 1.0 ms (MID) with no derivation.
- 03: active-body budgets of 450 / 900 / 2,300; a full fracture of the test building gives
  7.2 k fragments at 30 cm; bake by N3 "under a per-tick voxel-write budget".
- 06: characters are bone fragments, so they add more proxies.

**Problem.**

1. **Two contradictory mechanisms.** Secondary-ray visibility of bodies has two proposals
   (entity lists in 02, overlay in 04), and neither has a worst-case estimate.
2. **The backlog of unbaked fragments dominates** [ESTIMATE].
   - N3 bake costs O(N × 64) samples (01 §5). A 12³ fragment is 1,728 × 64 ≈ 110 k samples, or
     about 0.1–0.3 ms at 1–3 ns per sample.
   - 03's LOW budget for BCG + L0/L1 + bake is 1.2 core-ms, i.e. roughly 4–12 bakes per tick, or
     240–720 per second.
   - A 7.2 k-fragment collapse therefore leaves thousands of resting, unbaked bodies for
     **10–30 s** on LOW. They all stay proxies and entity-list entries.
3. **Primary cost (P2)** [ESTIMATE].
   - Scenario: 2,900 bodies (900 active + 2,000 resting) viewed from 15 m at 1080p internal.
   - A 30 cm body spans 0.3/(15 × 1.069·10⁻³) ≈ 19 px, so its proxy covers about 525 px.
   - That gives 1.5 M fragment invocations × about 10 march steps ≈ 15 M steps. This is about
     30% of the primary pass (2.07 M px × 25 steps), plus quad overshading on small proxies.
   - Total ≈ 0.6–1.0 ms, so 07's 1.0 ms just holds.
4. **Secondary rays break the budget** [ESTIMATE].
   - The debris cloud is about 12 × 12 × 6 m ≈ 211 chunks, so about 14 bodies per 1.6 m chunk.
   - A sun ray crossing 10 cloud chunks tests about 140 OBBs. At about 30 ALU per OBB slab test
     plus a 48–64 B fetch, that is about 4.2 k ALU against about 0.9 k for the base ray (25 steps
     × about 35 instructions, 02 §4.4). The ray costs **about 5×**.
   - If 30% of pixels' sun rays cross the cloud, the shadow pass grows about 2.2×, or
     **+0.8–1.2 ms on MID** (04 budgets 0.77–0.94 ms for it). VSRC gathers and glossy rays pay
     the same.
   - That exceeds MID's 0.6 ms reserve, during exactly the scenario the engine exists for.
5. **04's overlay is cheaper but is not free on LOW.** A dense bit grid over a 100 × 100 × 30 m
   region at 10 cm is 3·10⁸ bits = 37.5 MB, which is above L2. 3 M random atomic ORs at about
   64 B of DRAM read-modify-write each come to about 192 MB, i.e. **about 1 ms** on a GTX 1060
   rather than 0.1–0.3 ms [ESTIMATE]. Its 50 k-body figure is also 20× above 03's active
   budget.

**Recommendation.**

- Make **one owner**, the renderer, with one mechanism for secondary rays. The overlay is
  preferred because its cost is bounded by occupied cells, not by bodies per ray.
- Add a rendering-side **body LOD**:
  - resting bodies beyond about 10 m bake first (prioritize bake by screen area);
  - small debris renders as splats;
  - a hard cap on proxy count, with merge-into-world as the overflow path.
- Raise 03's bake budget priority when the proxy count exceeds the cap. This is a cross-domain
  contract: report 03 owns the bake, report 02 owns the cap.

**Settling experiments.**

- **B9 / B-L14 with a "collapse cloud" scene** (01's 12.49 M-voxel building, 7.2 k fragments).
  - **Here:** CPU counts of OBB tests and overlay cells per ray, and the bake backlog over time
    against 03's budgets.
  - **Real GPU:** P2 ms, shadow and VSRC ms, and p99 frame time.

---

### F4. Upload cost is budgeted as overlapped, but wgpu has a single queue; RTX 4060 is PCIe ×8

**The claims involved:**

- 07 §4.3: "8 MB over PCIe 3 ×16 at ~12 GB/s ≈ 0.65 ms on the copy queue (overlapped)".
  P0/P1 are allocated 0.5 / 0.5 / 0.4 ms.
- 02 P0 and 05 §6.5: per-frame upload budgets of 8 / 16 / 32 MB.

**Facts.**

- **One queue.** wgpu 31.0.1's `Adapter::request_device` returns one `(Device, Queue)`
  [READ, `wgpu-31.0.1/src/api/adapter.rs`]. 02's own table lists async compute as unavailable
  except through `as_hal`.
  - Copies recorded on that queue are followed by wgpu's automatic barriers before the passes
    that read the pool. They serialize with the frame.
- **The MID card's link.** The RTX 4060 family uses a PCIe 4.0 ×8 link, i.e. about 15.8 GB/s
  theoretical on PCIe 4 and 7.9 GB/s on PCIe 3 [SNIPPET: Tom's Hardware, PCGH, Tech4Gamers].

**Serialized cost of a full per-frame budget** [ESTIMATE, effective rate ≈ 80% of theoretical]:

| Tier | Budget | Link | ms |
|---|---|---|---|
| LOW (GTX 1060) | 8 MB | PCIe 3 ×16 | ≈ 0.65 |
| MID (RTX 4060) | 16 MB | PCIe 4 ×8 | ≈ 1.3 |
| MID (RTX 4060) | 16 MB | PCIe 3 ×8 (common upgrade path) | ≈ **2.5** |
| HIGH (RTX 4090) | 32 MB | PCIe 4 ×16 | ≈ 1.3 |

Against 07's MID allocation of 0.5 ms plus a 0.6 ms reserve, a destruction frame that uses the
upload budget overruns by 0.2–1.4 ms.

**Second cost on the CPU.** 02's P0 uses "one `write_buffer` of a packed staging blob". That is a
CPU memcpy into wgpu's internal staging on the submitting thread: 16 MB at about 10 GB/s ≈
1.6 ms against 07's PF-3 (main-thread p99 ≤ 4 ms) [ESTIMATE]. 05's decode-into-mapped-staging
avoids this; prefer it.

**Recommendation.**

- Express upload budgets in **µs of measured copy time per adapter**: timestamps around the copy,
  with a deterministic controller for captures. Do not express them in MB.
- Shrink the bytes: brick-level COW (F2, E3), and no neighbour re-uploads (F1).
- On Vulkan and DX12, a dedicated transfer queue via `as_hal` (DMA engine plus timeline
  semaphore) is the real fix, and 02 already keeps that escape hatch.
- On UMA iGPUs, write directly into the pool (see L1).

**Settling experiment B-STR-5 / B6, extended:**

- Upload 1 / 4 / 8 / 16 / 32 MB per frame on a GTX 1060 (PCIe 3 ×16) and an RTX 4060 in both
  PCIe 4 and PCIe 3 slots.
- Measure the GPU frame-time delta against the copy-queue path. Needs real GPUs.
- The CPU memcpy cost of `write_buffer` against mapped staging is measurable **here** (lavapipe
  plus CPU timers).

---

## 5. Medium-severity findings

### M1. AADF repair under insert-heavy destruction is unmeasured (02/04 rely on it; 01 avoids it)

**The claims involved:**

- 02 P1: "insert ⇒ immediate conservative zeroing within cap radius; removal never invalidates;
  lazy rebuild time-sliced".
- 02's summary of NAADF: "flood-fill reset of AADFs within 63³ chunks of a change".
- 04's throughput numbers assume steady-state AADF performance.

**Problem.**

- In this engine the insertions arrive **during** destruction:
  - N3 bake-back of every settling fragment;
  - granular write-back at 30 Hz (03 N6);
  - loose-rubble flagging (03 N8);
  - construction.
- Each insertion invalidates sector-level AADF over up to 63 sectors per axis. Rays near
  settling rubble lose their leaps until the lazy rebuild catches up.
- 02's own data bounds the damage: 24.6 steps (T4) against 37.7 (T2, Chebyshev) and 187.6 (T1,
  plain brick DDA). Masks survive, so the degraded state lies somewhere between T4 and T1, i.e.
  a 1.5–3× local step increase [ESTIMATE], in the most-viewed region, during destruction.
- 01's alternative (masks plus chunk-level Chebyshev only) never degrades. Its steady-state step
  count is unmeasured.

**Settling experiment B2-INS** (runs **here**, CPU).

- Extend 02's `trace_bench` with:
  - 01's mask-only variant;
  - an insert stream at 03's rates (bakes per tick, granular cells per tick);
  - lazy AADF rebuild at K entries per frame.
- Report steps p50/p99 and SIMD32 utilisation over 600 frames for K ∈ {1 k, 10 k, 100 k}.
- Choose AADF only if its p99 under the insert stream beats mask-only.

### M2. Low-sun shadow cost is 1.6–4.8× what 04 sized

**Claim.** 04 §4.4 sizes sun shadows from rays at **35° elevation**, sampled uniformly over
exposed faces (mean steps 21.1 / 15.1 / 11.2 / 40.0), at primary-ray throughput.

**Evidence [MEASURED, E2].**

- Per-pixel sun rays at 3° cost 1.77× (terrain), 1.58× (forest) and **4.8× (city)** the SIMD32
  lane-steps of 35°.
- City at 3° costs **1.77× the whole primary pass** (77.7 against 43.9 lane-steps per pixel).
  Grazing rays over flat ground stay inside mixed chunks for the whole world width (mean 211
  steps).
- Screen-weighted sampling also roughly doubles terrain's mean at 35° against 04's
  uniform-face sampling (43 against 21 steps in the same tracer family).
- Caveats:
  - this tracer has no AADF, which helps grazing rays (it cut outer steps by 24–44% in 02);
  - the 25.6 m world truncates long rays, so true low-sun costs in large worlds are higher.

**Why it matters.** Golden hour and low sun are central to the "Elden-Ring-class" look (04
§3.8).

**Recommendation.** At sun elevations below about 15°, shade surfaces with 04's own N8 sun
first-hit map plus per-pixel rays only at penumbra or disagreement texels. This is the reference
engine's scheme [02 §3.1]. The time of day is known in advance, so the switch is predictable.

**Settling experiment.** B-L8 must sweep elevation from 2° to 90° on worlds at least 200 m wide,
with the final traversal structure.

- **Here:** steps, util and the share of edge texels.
- **Real GPU:** ms.

### M3. Camera motion consumes report 04's VSRC new-tile budget

**Claim.** 04 §6.5: "Work per frame is capped: LOW ≤ 4k new or dirty tiles, MID ≤ 12k … A 3 m
blast converges its first bounce within 1–5 frames."

**Evidence [MEASURED, E4].** First-time-seen visible tiles per frame:

| Case | Tiles per frame | Share of the cap |
|---|---|---|
| LOW, sprint (8 m/s) | 1.4–2.2 k | 36–55% |
| LOW, riding (20 m/s) | 3.4–4.1 k | **85–103%** |
| MID, sprint (8 m/s) | 2.5–4.5 k | 21–37% |
| MID, riding (20 m/s) | 4.5–8.1 k | 38–67% |

- These counts are **before** off-screen gather-hit tiles (04 assumes ×2) and before any
  destruction.
- A camera cut needs 35 k (LOW) or 72 k (MID) tiles at once, i.e. 9 or 6 frames at the cap.
- 04's 1–5 frame convergence therefore holds only for a static camera. A rider on LOW gets no
  edit convergence at all.

**Recommendation.**

- Seed new tiles from the **parent-LOD tile**. The coarser level was already resident and
  converged (05 S2), so a newly refined tile starts approximately right.
- Budget "streaming-new" and "edit-dirty" tiles separately.

**Settling experiment.** B-L5 with motion profiles (walk / sprint / ride / camera cut) combined
with blasts (here: counts and convergence on the CPU).

### M4. Storage-binding limits: 128 MiB segments are self-imposed, and binding arrays are Vulkan-only in wgpu

**The claims involved:**

- 05 §3.6 and §6.4: "The default `max_storage_buffer_binding_size` is 128 MiB … This fixes the
  pool segment size"; segments bound "as an 8-binding array, or as a binding array where
  supported".
- 02 §6.1 makes the same choice.

**Facts [READ, wgpu-types / wgpu-hal 31.0.1 sources in the local cargo cache]:**

- 128 MiB and 8 storage buffers per stage are wgpu's *default* limits.
- The hal reports min(maxStorageBufferRange, 2 GiB − 1) on Vulkan and 2 GiB − 1 on DX12. Larger
  bindings can therefore be requested on native adapters.
- `BUFFER_BINDING_ARRAY` lists **Vulkan only** as a supported platform.
- `STORAGE_RESOURCE_BINDING_ARRAY` permits only *dynamically uniform* indexing. Non-uniform
  indexing needs `SAMPLED_TEXTURE_AND_STORAGE_BUFFER_ARRAY_NON_UNIFORM_INDEXING`.

**Problem.**

1. **Pool capacity on DX12 or under default limits.** The traversal kernel also needs about 4–6
   other storage bindings (tables, chunk nodes, material table, VSRC pages, VB, cost map). Under
   the default 8 per stage, only 2–4 bindings × 128 MiB = **256–512 MiB** remain for the pool.
   That is below 07's LOW world cap of 0.6 GB and far below MID's 1.6 GB.
2. **Waterfall loops on AMD.** Incoherent rays select segments non-uniformly. On AMD, a
   non-uniform descriptor index compiles to a loop over the distinct indices in the wave
   [SNIPPET: GPUOpen Detroit port and GPU Reshape articles]. With 10 or more segments, every
   pool fetch of an incoherent ray can serialize several ways on the RX 580 (LOW).

**Recommendation.**

- Request the adapter's `max_storage_buffer_binding_size` and use **as few, as large** segments
  as it allows: 1–3 bindings of ≥ 1 GiB on typical desktop drivers [RECALLED; verify].
- Keep the 128 MiB path only for lavapipe and WebGPU conformance. Test both paths.
- Put hot traversal data (chunk nodes, occupancy) in the first segment where possible.

**Settling experiments.**

- `vulkaninfo` and D3D12 caps on every tier GPU (needs the machines).
- An offline ISA check with AMD's Radeon GPU Analyzer, compiling naga-emitted SPIR-V for
  `gfx803` and `gfx1030`, to detect waterfall loops and read VGPR counts (runs **here**; tool
  from https://github.com/GPUOpen-Tools/radeon_gpu_analyzer [RECALLED capability]).

### M5. Inconsistent LOD and pixel-footprint conventions across reports 01, 02, 05 and 07

**The two conventions:**

- **01 and 05:** θ = 60°/1440 = 0.727 mrad for every tier, r₀ = s₀/(qθ), q = 2 / 1 / 0.5. That
  gives LOD0 hand-off at 17.2 / 34.4 / 68.8 m.
- **02:** t_hand = s₀/(θ_internal·κ) with internal resolution 720p κ=2 / 1080p κ=1 / 1440p κ=1.
  That gives **7.8 / 23.4 / 31.2 m**.

**Consequence [ESTIMATE].** Resident bytes scale with (levels × r₀²). 05 and 07's world-VRAM
budgets are therefore **3.8× (LOW), 1.85× (MID) and 3.5× (HIGH)** of what 02's hand-off needs:

| Tier | 05's convention: levels × r₀² | 02's convention: levels × r₀² | Ratio |
|---|---|---|---|
| LOW | 7 × 17.2² | 9 × 7.8² | 3.8× |
| MID | 6 × 34.4² | 7 × 23.4² | 1.85× |
| HIGH | 5 × 68.8² | 7 × 31.2² | 3.5× |

Read the other way, 02 renders voxels up to 2.2× larger on screen than 05 provisions for. 04's
VSRC bound uses 02's κ, so the GI and geometry budgets assume different worlds.

**Recommendation.** One `LodPolicy { internal_res, vfov, px_per_voxel_at_handoff, window_shape
(full or annular), hysteresis }`, consumed by 01, 02, 04 and 05 and by 07's budget tables.

**Settling experiment.** B7 / B-RES, sweeping the policy and measuring resident bytes against
FLIP error to a supersampled reference (here: bytes and lavapipe images).

### M6. Lighting passes left out of 04's ms total

04 §6.4 lists these passes, but its §4.4 totals have no ms rows for them:

- the L1 maintain pass (page re-pack, tile-mask derivation, emitter aggregation, light-grid
  build);
- **N10 debris overlay** (0.1–0.3 ms in the N10 text; about 1 ms on LOW per F3);
- the LRU eviction and the sort by (priority, Morton key) required for determinism (§6.1);
- the L9 composite.

[ESTIMATE] Together:

- overlay 0.1–1 ms;
- candidate-list radix sort of 50–100 k keys at 1–2 G keys/s ≈ 0.05–0.1 ms;
- LRU scan of 2²⁰ × 16 B = 16 MB at 272 GB/s ≈ 0.06 ms.

That is **+0.2–1.2 ms**, which consumes MID's whole 0.6 ms reserve (07 §4.3).

**Settling experiment.** B-L6 must time every pass in §6.4, not only the totalled ones (needs a
real GPU). Pass counters are available on lavapipe here.

### M7. FP32-lane throughput scaling is the wrong model; bytes and dependent loads per ray are measurable

**Claim.** 02 §4.4 and 04 §4.4 scale NAADF's RTX 3090 Ti rays/s by FP32 lanes × clock. 07 notes
±2×.

**Evidence [MEASURED, E5].**

| Ray class | Bytes per ray | Dependent loads per ray | Bound by |
|---|---|---|---|
| Primary (coherent) | **23–41** | 53–94 | load latency and occupancy, i.e. register pressure |
| Incoherent | **142–542**, plus an estimated 100–160 B for hit shading | — | bandwidth on small-L2 parts |

**Ceilings** [ESTIMATE: 75% of peak bandwidth ÷ (142 + 100 = 242 B) to (542 + 160 = 702 B) per
ray, all treated as DRAM traffic; specs RECALLED]:

| GPU | Bandwidth (L2) | Incoherent ceiling |
|---|---|---|
| GTX 1060 | 192 GB/s (1.5 MB L2) | 144 GB/s ÷ 702–242 B = **0.21–0.60 G rays/s** |
| Radeon 780M iGPU, shared DDR5 | 89.6 GB/s | 67 GB/s ÷ 702–242 B = **0.10–0.28 G rays/s** |
| Iris Xe iGPU, shared LPDDR4x | 68 GB/s | 51 GB/s ÷ 702–242 B = **0.07–0.21 G rays/s** |
| RTX 4060 | 272 GB/s (24 MB L2) | 0.27× the 3090 Ti by bandwidth (272/1008), against FP32 scaling's 0.38× (3072 × 2.46 GHz ÷ 10752 × 1.86 GHz). The 24 MB L2 may hold the 16 MB VSRC pool, which helps. |

04 states the LOW plan only for GTX 1060-class cards. iGPUs are part of LOW. As an assumption,
take about 0.5 incoherent ray per pixel at 04's 540p iGPU preset, i.e. about 0.26 M rays per
frame. At the ceilings above that is **about 0.9–3.7 ms** of pure memory time for the incoherent
rays alone [ESTIMATE]. 04 gives no estimate for this tier.

**Settling experiment B-ROOF** (runs **here**).

- Port E5's instrumentation to the engine's `vx_trace_cpu`.
- Add an LRU L2 model per tier (1.5 / 2 / 3 / 24 / 72 MB) to estimate DRAM bytes per ray class.
- Compile the WGSL kernel to SPIR-V and run RGA for VGPR count and occupancy.
- Feed a per-tier roofline. Validate on real GPUs (B-CAL in 07).

### M8. No water render path across reports 01, 02, 03 and 04

**The pieces:**

- 03 water: a 2.5D integer pipe height field at 10 cm, plus a 3D CA. It provides "fluid
  heights/fill with dirty ranges" to rendering.
- 01: the fluid fill lives in a separate `u8` plane, not in the geometry stream.
- 02: transparent media are "only sketched".
- 04 L6 assumes water reflect and refract rays.

**Problem.** `vx_trace` does not see a separate plane. Primary, refraction and GI rays need
either:

- a second structure in the inner loop (+1 fetch per brick wherever fluid exists); or
- a raster or heightfield pass with its own depth.

Neither is budgeted. 07 gives "particles, water surface, smoke render" 1.0–1.2 ms with no
derivation. If water were voxelized into the geometry stream instead, every 30 Hz water tick
would dirty bricks across the active water area: upload, plus F2's history loss, plus M1's
inserts.

**Recommendation.** An explicit water ADR, shared by 02, 03 and 04. A heightfield clipmap traced
as a separate primitive, merged by depth, is the likely cheapest option.

**Settling experiment.** A dam-break and a river in B6 (here: upload bytes, history invalidation
and step counts; real GPU for ms).

### M9. The premise of 02's GPU edit operators is inflated about 20×

**Claim.** 02 N2: "Cutting a 100 × 100 m wheat field 1 m tall touches ≈ 1.25M bricks. Uploading
them would be ~720 MB." The answer it proposes is a WGSL mirror of every `EditOp`, which 01 and
03 must then keep bit-identical.

**Problem [ESTIMATE].**

- Removal only clears refs for bricks that become empty: 1.25 M × 4 B ≈ 5 MB.
- Only the boundary layer at the cut height changes payload: 250 k brick columns × about 114 B
  ≈ 28.5 MB.
- **Total ≈ 33 MB**, i.e. 2–4 frames at MID's 16 MB budget. The 720 MB figure assumed dense
  576 B bricks.
- The GPU operator itself costs "~1.4 GB of on-GPU read+write, 7.5 ms on a GTX 1060". That is
  more GPU time than uploading 33 MB (about 2.7 ms on PCIe 3 ×16).
- With chunk-blob COW (F2) the upload would be 150–400 MB, which is the real reason the number
  looked large.

**Recommendation.** Drop the GPU edit operators unless B6 shows that the CPU + brick-COW path
misses the 0.5 s convergence target. That removes a second, bit-exact implementation of every
`EditOp` and a cross-vendor determinism burden (07: WGSL allows reassociation and fusion).

**Settling experiment.** B6 field cut (here: CPU carve time, bytes and frames to converge).

### M10. Simulation→GPU data flows are unbudgeted

**The flows:**

| Flow | Sizing |
|---|---|
| Fire: per-voxel temperature for blackbody emission (03 §6.5) | 512 B per burning brick at 15 Hz. 10 k burning bricks → 75 MB/s ≈ **1.25 MB per frame**, about 16% of LOW's 8 MB upload budget [ESTIMATE] |
| Fragment geometry | uploaded at extraction, again at bake, plus the world edit each time: about 2–3× the collapse volume in bytes |
| Fluid heights | 64 × 64 m at 10 cm × 2 B ≈ 0.8 MB per 30 Hz tick |
| Dust and smoke densities | — |

None is in 07's upload or VRAM tables.

**Recommendation.**

- Send emitter aggregates plus 4-bit temperature for exposed voxels only.
- Give every simulation→GPU stream a work meter (07 N1) and a share of the upload µs budget
  (F4).

**Settling experiment.** B-FRAME-1 from 03, instrumented with upload bytes per stream (runs here).

---

## 6. Low-severity findings

- **L1. The ReBAR / `MAPPABLE_PRIMARY_BUFFERS` direct-write path (05 §6.5) is a trap on
  discrete GPUs.**
  - wgpu's documentation for the feature says it "is only beneficial on systems that share
    memory between CPU and GPU. If enabled on a system that doesn't, this can severely hinder
    performance" [READ, `wgpu-types-31.0.1/src/features.rs`].
  - On Vulkan, `MAP_WRITE` buffers map to `CpuToGpu`, which *prefers* DEVICE_LOCAL|HOST_VISIBLE
    and falls back to plain host memory [READ, `wgpu-hal-31.0.1/src/vulkan/device.rs`]. A
    1.3 GB pool does not fit a 256 MB non-ReBAR BAR.
  - A pool in host memory would turn every traversal fetch into a PCIe read.
  - Restrict the path to `DeviceType::IntegratedGpu`.
- **L2. VSRC page granularity.**
  - Per-brick pages allocate every exposed tile of a touched brick. Pool use is therefore 1.2–6.6×
    the visible tiles [MEASURED, E6].
  - MID terrain: 439 k entries for on-screen LOD0 bricks. With 04's ×2 for off-screen hits that
    is about 0.9 M, i.e. **84% of the 2²⁰ pool** before coarser rings.
  - 04's bound counts tiles, not pages. Either allocate pages for visible directions only, or
    size the pool by pages. The pool's LRU makes this a quality risk (thrash), not a crash.
- **L3. Layout details in 01 §6.2–6.3 that cost cache sectors.**
  - A 4-byte header before `[u64; 8] occ` makes 2 of the 8 occupancy words straddle 32-byte
    sectors. Align `occ` to 8 B and keep each 4³-block word inside one sector.
  - The chunk node's `nonempty` and `full` masks sit 64 B apart, so one brick step touches 2–3
    sectors. Interleave them per word.
  - Consider a hot/cold split, occupancy and refs apart from palette and indices, so traversal
    never pulls material bytes.
  - Measure all of this with B-ROOF.
- **L4. Shell-only LOD (01 §6.7) and `PENDING` (05 N1) need renderer rules.**
  - Interior bricks of shell-only LODs must read as *uniform solid*, never as empty. Otherwise
    02 N5's coverage-stochastic pass-through and GI rays see hollow shells and leak light.
  - Hits on `PENDING` can come from rays starting inside solids, from N4's dilated surfaces, or
    from stochastic LOD. They must shade from the brick summary, not from material 255.
- **L5. 05's residency manager is "O(resident) per frame on the main thread".**
  - Scanning toroidal tables of 128 × 32 × 128 × 7 ≈ 3.7 M entries is about 7 ms at 2 ns each
    [ESTIMATE].
  - The scan must be O(Δ): only the slab that shifted, plus a dirty list.

---

## 7. Cross-subsystem conflict matrix

| Conflict | Reports | Finding | Resolution |
|---|---|---|---|
| Brick format, bit order and payload | 01, 03, 05, 06 against 02, 04 | F1 | B-FMT-1 then ADR |
| Brick identity, COW granularity, history keys | 01, 05 against 02, 04 | F2 | Stable `BrickId`, brick COW; B-ID-1 |
| Dynamic-body visibility for secondary rays, and the bake rate | 02, 04, 03, 06 | F3 | Single owner; body LOD; B9/B-L14 collapse cloud |
| Upload budget and queue model | 02, 05, 07 | F4 | µs budgets; transfer queue via `as_hal` |
| AADF repair against insert-heavy simulation (bake, granular) | 02, 04 against 03 | M1 | B2-INS |
| VSRC tile budget against streaming intake | 04 against 05 | M3 | Parent-LOD seeding; separate budgets |
| LOD hand-off convention | 01, 05, 07 against 02, 04 | M5 | One `LodPolicy` |
| Water representation | 01, 03 against 02, 04 | M8 | Water ADR |
| `EditOp` CPU-only against a WGSL mirror | 01, 03 against 02 | M9 | Drop N2 unless B6 fails |
| Simulation→GPU streams against upload and VRAM tables | 03 against 02, 07 | M10 | Work meters per stream |

---

## 8. Consolidated experiments

| ID | Decides | Here? |
|---|---|---|
| B-FMT-1 | F1: one format; bytes, sectors, steps and edit bytes per format | **Yes** (CPU) |
| B-ID-1 | F2: history invalidation, VSRC resets and upload bytes under 03's edit rates | **Yes** (CPU reference renderer) |
| B9 / B-L14 "collapse cloud" | F3: body counts over time, OBB tests per ray, overlay cells; then GPU ms | Counts here; ms need a real GPU |
| B-STR-5+ | F4: GPU frame delta for 1–32 MB uploads on PCIe 3 ×16, 4 ×8 and 3 ×8 | Real GPU; `write_buffer` memcpy cost here |
| B2-INS | M1: AADF against masks under insert streams | **Yes** |
| B-L8 sweep | M2: sun elevation 2°–90° on ≥ 200 m worlds; sun-map fallback | Counts here; ms on a real GPU |
| B-L5 motion | M3: new tiles per frame for walk, sprint, ride and camera cut, plus blasts | **Yes** (extends E4) |
| B-BIND | M4: binding limits and waterfall ISA | `vulkaninfo` on tier GPUs; RGA **here** |
| B-RES / B7 policy sweep | M5: bytes against FLIP per `LodPolicy` | Here (lavapipe images) |
| B-L6 full pass list | M6 | Real GPU |
| B-ROOF | M7: bytes, dependent loads, L2 model, VGPRs per ray class | **Yes**; validated on a real GPU |
| B6 water and field cut | M8, M9 | Counts here; ms on a real GPU |

---

## 9. Sources

**Read in this session:**

- Team reports 01–07 in `docs/research/`, at commit `88ea4d5`.
- Report 04's prototype source,
  `/tmp/claude-0/s/285910156668/scratchpad/proto-lighting/gi_bench/src/main.rs`, reused (copied)
  as the basis of E1–E6.
- wgpu 31.0.1 crate sources in the local cargo registry. https://crates.io/crates/wgpu/31.0.1 ;
  https://github.com/gfx-rs/wgpu
  - `wgpu-types-31.0.1/src/features.rs`: `MAPPABLE_PRIMARY_BUFFERS` warning;
    `BUFFER_BINDING_ARRAY` "Vulkan" only; `STORAGE_RESOURCE_BINDING_ARRAY` uniform indexing.
  - `wgpu-types-31.0.1/src/limits.rs`: default 128 MiB binding, 8 storage buffers per stage.
  - `wgpu-hal-31.0.1/src/vulkan/adapter.rs`: maxStorageBufferRange capped at 2 GiB − 1.
  - `wgpu-hal-31.0.1/src/dx12/adapter.rs`: 2 GiB − 1.
  - `wgpu-hal-31.0.1/src/vulkan/device.rs`: memory-location choice for `MAP_WRITE`.
  - `wgpu-31.0.1/src/api/adapter.rs`: a single `(Device, Queue)`.

**Snippets only:**

- RTX 4060 PCIe 4.0 ×8, about 7.9 GB/s on PCIe 3.0:
  - https://www.tomshardware.com/news/nvidia-ad106-a107-ada-lovelace-gpus-may-use-pcie-x8-interface
  - https://www.pcgameshardware.de/Geforce-RTX-4060-Grafikkarte-279649/Specials/RTX-4060-DLSS-30-Frame-Generation-VRAM-Bandwidth-1423134/3/
  - https://tech4gamers.com/rtx-4060-ti-pcie-3-0-bottleneck
- AMD waterfall loops for non-uniform descriptor indices:
  - https://gpuopen.com/learn/porting-detroit-2/
  - https://gpuopen.com/learn/gpu-reshape-beta-2/
  - https://docs.vulkan.org/tutorial/latest/Advanced_Vulkan_Compute/04_Subgroup_Operations/04_non_uniform_indexing.html

**Recalled, not verified here:**

- GPU specifications:
  - GTX 1060 6 GB: 1,280 lanes, 192 GB/s, 1.5 MB L2;
  - RX 580: 256 GB/s, 2 MB L2;
  - RTX 3060: 360 GB/s, 3 MB L2;
  - RTX 4060: 3,072 lanes, 272 GB/s, 24 MB L2;
  - RTX 4090: 1,008 GB/s, 72 MB L2;
  - Radeon 780M on dual-channel DDR5-5600: 89.6 GB/s shared;
  - Iris Xe on LPDDR4x-4266: 68 GB/s.
- About 80% achievable PCIe efficiency.
- Typical desktop maxStorageBufferRange of ≥ 1 GiB.
- That Radeon GPU Analyzer compiles SPIR-V offline for AMD targets:
  https://github.com/GPUOpen-Tools/radeon_gpu_analyzer
- NAADF details are taken from report 02's reading (https://diglib.eg.org/handle/10.1111/cgf70413);
  I did not read the paper myself.
