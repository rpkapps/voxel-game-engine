# Critique: destruction and physics lens on reports 01, 02, 04 and 05

Phase-1 cross-critique. Date: 2026-12-15. Repo commit at time of writing: `88ea4d5`.
Critic's lens: the physics lead. Can the voxel representation (01), the renderer (02), the lighting
(04) and the streaming/memory system (05) survive millions of voxel edits per second, moving
fragments, structural collapse, persistence and determinism? Reports 03, 06 and 07 were read for
the cross-subsystem contracts and budgets.

**Evidence legend** (the same tags the team uses):

- **[READ]**: I read the source in this session.
- **[SNIPPET]**: I saw only a search-engine snippet or an abstract.
- **[RECALLED]**: from memory, not verified here.
- **[MEASURED]**: produced by my throwaway prototypes (§2) on this machine.
- **[ESTIMATE]**: derived arithmetic, with the derivation shown.
- **[TEAM-0x]**: a number taken from team report 0x, with that report's own tag.

---

## 0. Verdict

The four reports are individually strong. Each measures what it can, labels estimates honestly and
gives benchmarks. **The destruction path between them, however, is not yet designed.** Each report
optimises its own steady state and assumes the others make edits cheap. Under destruction the
interfaces conflict:

1. **Report 02's AADF acceleration degrades during exactly the destruction events the engine
   exists for** [MEASURED]. One 10 m rubble pile baked into the world forces NAADF's reset policy
   on 41% of all empty sectors. Even a minimal exact reset hits 19%. A single debris brick
   resting on the ground invalidates a median 892 sector AADFs (p90 4,208). On views of the site,
   primary rays need 2.3–2.8× more steps (1.9–2.0× effective SIMD lane-steps) and sun-shadow rays
   1.5–1.6× more, until the background rebuild finishes. NAADF's published schedule takes about 93
   frames [READ]. Moving fragments registered NAADF-style would keep the reset going for the whole
   collapse. **The fix is cheap and measured:** a summed-area-table repair recomputes the exact
   affected set, identical to a full rebuild, in 22.6 ms of one scalar CPU core. On a GPU that is
   an estimated sub-millisecond pass.
2. **There is no agreed GPU world format and no stable brick identity.** Report 01 specifies B8P
   chunk nodes with per-brick references (about 109 B per mixed brick). Report 02 specifies
   sectors and bricks with AADF, exposed-only materials and a 16-bit generation, at about 230 B per
   brick. Report 05 relocates **whole chunk blobs** copy-on-write on every edit. Report 04 hangs
   lighting pages off "02's brick slots". With 05's chunk-blob copy-on-write, a single-voxel edit
   moves the 150–800 bricks of its chunk. That re-uploads 16–87 KB instead of about 0.1 KB
   (150–800× amplification), and it changes the identity that 02's TAAU and 04's VSRC key on.
3. **Edits are not published atomically with fragment bodies.** Report 02 lets bulk edits
   "converge progressively" under a byte budget. Report 03 creates a fragment body in the same
   tick it removes its voxels from the world. Without one atomic publish epoch, the player sees
   both the falling wall and the wall still standing, or a hole where a baked fragment should be.
4. **Far edits are not deterministic as specified, and their footprint is too small** (05).
   Applying an edit "at the first tick when its footprint is resident" makes simulation state
   depend on I/O timing. Physics needs the whole connected structure at LOD0, not the edit
   footprint.
5. **01's mass-conserving bake (N3) is exact in count but costly and topologically lossy**
   [MEASURED]. At 4³ supersampling it costs 0.55–0.75 µs per fragment voxel on one core, so
   about 7–9 core-seconds for report 03's 12.5 M-voxel building. That is 95–130 s of the LOW
   structural budget row at 60 Hz. Each bake also leaves stray disconnected voxels: about 70 components per million voxels
   on a large slab, and 0–4 per 30 cm fragment.

Well-founded parts, which I would keep (§6): 01's B8P brick and its CPU-authoritative,
Morton-ordered edit path with exact ledgers; 02's trace-first decision and its CPU reference tracer
with bit-exact hits; 04's per-face surface cache with *budgeted* update work and same-frame direct
light; and 05's seed + journal model, never-drop-an-edit rule and tested generator determinism.

---

## 1. Method

**Read in full:** reports 01, 02, 04 and 05 (targets) and 03 (physics interfaces). **Read in
part:** 06 §4.4 and §6.3 (CPU budgets, tick order) and 07 §4.3–4.4 and §8 (frame and memory
budgets, destruction scenarios DS1–DS6).

**External source read:** NAADF (Ulschmid et al., CGF 45(2), EG 2026),
https://diglib.eg.org/handle/10.1111/cgf70413, full text. I used report 02's local download and
read §3.3 (AADF construction queues), §3.5 (editing), §3.6 (dynamic entities), Table 1 and §6
(limitations) [READ].

**Prototypes.** Two throwaway prototypes, not in the repository, std-only Rust 1.97.0 in release
builds. Machine: 4-vCPU Xeon @ 2.30 GHz, 15 GB, idle (load average 0.0 before the runs). Run on
2026-12-15.

| Prototype | Path | sha256 of `src/main.rs` | Command | Output |
|---|---|---|---|---|
| AADF under insertion | `/tmp/claude-0/s/285910156668/scratchpad/proto-destruction-critic/aadf_storm/` | `4ba602a9…d126ea` | `cargo build --release && ./target/release/aadf_storm` | `out_final.txt` (two identical runs; step counts are deterministic) |
| N3 bake | `/tmp/claude-0/s/285910156668/scratchpad/proto-destruction-critic/bake_n3/` | `2002c34d…09da1` | `cargo build --release && ./target/release/bake_n3` | `out.jsonl` |

`aadf_storm` reuses report 02's `trace_bench` world generator and in-brick kernel unchanged. On
top of them it implements 02 §6.1's two-level layout: 32³-voxel sectors with a capped-31 AADF,
then 8³ bricks with a sector-bounded AADF (cap 3), then the 4³ cell mask. Every variant is checked
for **identical hit voxels** against plain brick DDA, for primary and shadow rays: 0 mismatches in
every row. CPU timings are relative to this VM only, and no number here is a GPU time.

---

## 2. Measurements

### 2.1 Report 02's AADF when destruction *adds* geometry [MEASURED]

**World.**
- W0 is report 02's world: 102 × 12.8 × 102 m at 2.5 cm, 8.6·10⁹ logical voxels.
- W1 is W0 plus a porous rubble pile of radius 10 m and peak height 3 m. This is what baked
  collapse debris looks like.
- The pile turns 539 empty sectors non-empty.

**Policies compared** for the sector AADFs of W1:
- **rebuilt:** steady state.
- **NAADF reset:** NAADF's published policy, "any AADFs in the surrounding volume of 63³ chunks
  need to be reset … gradually recomputed in the background" [READ, NAADF §3.5]. Report 02 P1
  adopts this policy.
- **exact reset:** only empty sectors whose old box contains a new sector are reset.

| Quantity | Value |
|---|---|
| Empty sectors in W1 | 154,815 |
| Reset by the NAADF policy | **62,989 (40.7%)** |
| Reset by the exact policy | **30,126 (19.5%)** |
| One debris brick resting in the empty sector above the ground (400 random sites): sectors whose box contains it | mean 1,550, p50 **892**, p90 4,208, max 9,752 |
| Exact repair: summed-area table over the 262 k-sector grid, then recompute only the affected entries | 0.79 ms + **22.6 ms on one scalar core**; 3.66 M box sums; **30,126 / 30,126 identical to a full rebuild** |

**Steps per ray.** Mean steps, with "eff" = mean / SIMD32 utilisation, i.e. the lane-steps a
32-wide GPU actually pays. 960 × 544 rays per view, 90° hFOV.

| View | Ray | T4 (02's measured kernel) | S rebuilt | **S after NAADF reset** | S after exact reset |
|---|---|---|---|---|---|
| Grazing, 20 m from the site | primary | 27.3 (eff 42.0) | 25.4 (40.1) | **59.5 (74.5)** | 53.6 (68.5) |
|  | sun shadow | 4.6 (12.2) | 4.5 (11.9) | **7.1 (20.8)** | 7.0 (20.4) |
| Aerial, 25 m, toward the site | primary | 28.3 (47.3) | 24.5 (43.5) | **68.7 (87.8)** | 64.0 (83.1) |
|  | sun shadow | 6.0 (20.6) | 5.8 (19.9) | **8.4 (33.2)** | 8.2 (32.1) |
| 12 m from the site, looking away | primary | 24.3 (30.8) | 24.4 (30.9) | 30.7 (37.3) | 26.0 (32.5) |
| 60 m away | primary | 24.6 (36.1) | 22.4 (33.9) | 24.9 (36.7) | 22.9 (34.4) |

**Reading.**

- **Size of the effect.** While the reset is live, primary rays toward the site cost 2.3–2.8× the
  steps, or 1.9–2.0× in effective lane-steps. Sun-shadow rays cost 1.5–1.6×, or 1.7× effective.
- **Exact reset barely helps.** The steps are paid inside the boxes that genuinely contain new
  geometry.
- **Reach.** Under the NAADF policy the effect extends tens of metres from the pile: primary steps
  +26% at 12 m looking away (30.7 vs 24.4) and +11% at 60 m (24.9 vs 22.4). Under the exact
  policy those fall to +7% and +2%.
- **The test world under-states it.** It is only 16 sectors tall. In 02's 40-sector-tall window,
  the sky boxes above a site are larger and are reset too, so upward rays (sun, sky, GI) lose more.
  NAADF's own Table 1 shows the size of the loss without distance fields [READ]: primary
  2,254/1,349 vs 7,029/5,924 Mrays/s (3.1–4.4×), secondary 1,018/1,000 vs 2,105/2,821
  (2.1–2.8×), and 208 vs 2,765 primary (13×) on its 2·10¹² scene.
- **Duration.** NAADF rebuilds chunk AADFs from "separate 3 ∗ 31 queues, one per iteration … one
  queue per frame" [READ §3.3], i.e. about 93 frames.

### 2.2 Report 01's N3 mass-conserving bake [MEASURED]

**Method.**
- Report 01's N3 algorithm, followed literally: S³ supersampled coverage, then per material the
  top-N_m world voxels with a Morton tie-break, conflicts resolved in material order, and occupied
  ground excluded.
- Fragments are rough two-material masonry blocks. Each is one 6-connected component, as report
  03's L0 extraction produces. There are 3 random poses per row.
- Single core, scalar f64, with a dense local coverage grid.
- "Stray" means voxels outside the largest 6-connected component after the bake. Each such
  component would be re-detected as detached by 03's L0.
- The IoU and material agreement are against point-sampled (inverse-mapped) re-rasterisation.

| Fragment (voxels) | S | ns / fragment voxel | IoU | Material agreement | Components after bake (source: 1) | Point-sample components |
|---|---|---|---|---|---|---|
| 12³ slab, 30 cm (1,435) | 1 | 134–152 | 0.65–0.71 | 0.74–0.79 | 11–28 | 5–7 |
|  | 2 | 119–121 | 0.86–0.89 | 0.86–0.91 | 2–5 | 5–7 |
|  | 4 | 558–565 (one outlier 1,813) | 0.90–0.91 | 0.93–0.94 | 1–5 | 5–7 |
| 48×32×12 (16,370) | 2 | 123–129 | 0.92–0.93 | 0.90–0.92 | 14–18 | 11–42 |
|  | 4 | 547–665 | 0.94–0.95 | 0.94–0.95 | 9–13 | 11–42 |
| 96×64×20 (114,956) | 2 | 136–138 | 0.95 | 0.91–0.94 | 28–43 | 55–96 |
|  | 4 | 566–570 | 0.97 | 0.96 | 26–35 | 55–96 |
| 192×192×38 (1,355,325; about 03's scenario C) | 2 | 151–158 | 0.97–0.98 | 0.93–0.94 | 84–151 | 175–318 |
|  | 4 | 612–749 | 0.98 | 0.97 | 90–103 | 175–318 |

**Reading.**
- **Conservation.** The counts are exact in every row (asserted). Point-sampled re-rasterisation
  misses by −1.3% to +0.35% on small fragments and about 0.01% on large ones.
- **Topology.** Any re-rasterisation of a rotated fragment breaks connectivity. N3 at S ≥ 2 does
  so no worse than point sampling, but it does not fix it.
- **Caveat.** The stray components are counted against the baked set plus the ground only.
  Neighbouring world rubble could re-attach some of them.

---

## 3. Findings (most severe first)

Each finding states the claim attacked, the problem, its severity, and the experiment that would
settle it.

### F1 (high): AADF maintenance turns every insertion into a wide-area slowdown (report 02)

**Claims attacked.**
- 02 §1.4: "Edits are cheap and local … resets distance fields nearby."
- 02 §4.3: sensitivity to destruction is "low; rubble cheaper per ray".
- 02 P1: "insert ⇒ immediate conservative zeroing within cap radius; … lazy rebuild time-sliced as
  in NAADF".
- 02 P5 and §6.3: dynamic bodies for secondary rays via "entity lists (NAADF-style, ~10 %)".

**Problems.**

1. **Destruction is insertion-heavy.** Every bake-back of a resting fragment (01 N3, 03 step 8),
   every rubble settle and every construction edit fills sectors that were empty. The "rubble is
   cheaper" measurement (02 §4.2) was taken on a *static* rubble field with fully built AADFs, and
   it compares views with different pitch.
2. **The invalidated set is not local** (§2.1). A single debris brick invalidates a median 892
   and up to 9,752 sector AADFs. The 63³-sector NAADF cube spans 50 m.
3. **The transient is long and visible.** Under NAADF's schedule it lasts about 93 frames [READ].
   Site-facing primary rays cost 1.9–2.0× effective lane-steps and shadow rays 1.7×.
4. **Moving bodies make it permanent.** NAADF requires that "AADFs of chunks must not contain
   chunks with entities … triggering the reset of AADFs around chunks that change due to entity
   movement" [READ §3.6]. With 03's 450–2,300 active bodies [TEAM-03 ESTIMATE] in flight, the
   reset re-fires every frame for the whole collapse. NAADF's "~10%" is its "basic performance
   penalty of handling entities" [READ], not a collapse-scale figure. NAADF itself lists "a high
   number of entities or extensive area editing" as a limitation [READ §6].
5. **Budget impact** [ESTIMATE]. Take 07's LOW allocation: P3 3.0 ms and a 1.8 ms reserve
   [TEAM-07], with 04's LOW sun-shadow estimate of 0.60–0.70 ms [TEAM-04 est.].
   - Effective primary lane-steps on site views rise 1.86× (74.5/40.1) to 2.02× (87.8/43.5), so
     P3 grows by 3.0 × (0.86–1.02) = 2.6–3.1 ms.
   - Sun-shadow lane-steps rise about 1.7× (20.8/11.9, 33.2/19.9), so shadows grow by
     (0.60–0.70) × 0.7 = 0.42–0.49 ms.
   - The total, 3.0–3.6 ms, exceeds the whole 1.8 ms LOW reserve. This assumes the whole screen
     faces the site and that time scales with steps.

   This is about the time-equals-steps assumption, not a measured GPU time. It still puts DE-1
   ("p99 ≤ T during DS1–DS6") at risk precisely in DS4.

**What I measured as a remedy.** Keep a summed-area table (SAT) of sector occupancy and recompute
**exactly** the affected entries in the frame of the insert. On one scalar core: 0.79 ms SAT +
22.6 ms for 30 k entries, identical to a full rebuild.

On a GPU [ESTIMATE]: 3.66 M box sums × 8 loads ≈ 29 M loads. That is about 0.2 ms at the GTX
1060's 192 GB/s if every load misses to DRAM, and less with cache reuse. Add a 262 k-cell SAT
prefix pass.

**Keep dynamic bodies out of world AADFs entirely.** Use a separate body structure: 04's overlay
or a small body BVH (F8).

**Settle by B-AADF-1** (new, CPU here for counts, a real GPU for ms):
- Extend `aadf_storm` to a 3-level kernel with 02's tall window.
- Replay a DS4 bake-back stream plus moving-body AABBs, frame by frame.
- Report per-frame effective lane-steps (primary, shadow, cosine gathers) under three policies:
  {NAADF zero + lazy, SAT exact repair, bodies excluded from AADF}.
- Port the winner to WGSL and time it on tier GPUs.

### F2 (high): No single GPU world format and no stable brick identity (01, 02, 04, 05)

**Claims attacked.**
- 05 N5: "One blob, three homes … The decompressed chunk image is byte-identical to the GPU blob."
- 05 §6.4: copy-on-write of **chunk blobs**.
- 01 N7: copy-on-write per brick payload with a 4-byte reference flip.
- 02 §6.1: a brick record of about 170 B header + about 60 B payload, with `gen: u16`,
  `exposed` and `rank`.
- 02 N3: TAAU validated by "(brick slot, generation)".
- 04 §6.3: "per resident brick slot (parallel array, 4 B): light_page".

**Problems.**

1. **Three incompatible layouts are specified.**
   - 01 B8P: 87–133 B per mixed brick [TEAM-01 MEASURED], with chunk-level Chebyshev distances
     only.
   - 02: about 230 B per brick, with a 32³ sector level and AADFs.
   - 05: 01's bytes, but packed into relocatable chunk blobs.

   If 02's record is adopted, 05's "no transcode" premise fails. 05's VRAM budgets (0.37 / 1.31 /
   4.5 GB) and 07's allocations (0.60 / 1.60 / 5.0 GB), both built on B8P bytes, become about 2×
   too small [ESTIMATE: 230 / 109 ≈ 2.1 on mixed-brick payloads, which dominate 05's byte counts].
2. **Chunk-blob copy-on-write amplifies small edits.** A surface chunk holds 150–800 bricks
   [TEAM-05] × 109 B ≈ 16–87 KB [ESTIMATE].
   - A one-voxel edit re-encodes and re-uploads all of it: **150–800× the bytes** of brick-level
     copy-on-write.
   - A 1 m blast touching 526 bricks [TEAM-01] in about 4–12 surface chunks uploads 64 KB–1 MB
     instead of 58 KB.
   - Scattered continuous edits are the worst case: fire charring voxels, granular write-back,
     plastic-hinge re-rasterisation (03 N9). At LOW's 8 MB per frame, 8 MB / (87–16 KB) ≈ 90–500
     chunk rewrites fill the whole upload budget. A burning 50 × 50 m district holds an estimated
     2–3 k surface chunks: (50 / 1.6)² ≈ 980 chunk columns × 2–3 surface chunks per column, with
     buildings.
3. **Identity is destroyed.** Every chunk-blob relocation moves every brick in the chunk.
   - 02 N3 then rejects TAAU history for the whole 1.6 m chunk.
   - 04's slot-indexed `light_page` array orphans the GI pages of 150–800 untouched bricks, unless
     a remap table is maintained.
   - 05's compaction (moving blobs GPU→GPU) has the same effect.
4. **Exposure is a neighbourhood property.** 02 N1 (exposed-only materials) and 04 (tile masks)
   need the 6 face-neighbour bricks. 01's `EditReport.dirty` lists only bricks whose voxels
   changed, so the GPU-side dirty set is under-specified. Up to 7 bricks are dirty per brick
   edited at a boundary.

**Severity:** high. Three subsystems' contracts rest on it, and it decides upload cost under every
destruction scenario.

**Settle by.**
1. **An ADR** that fixes one GPU brick record and one identity scheme. My recommendation:
   - brick-level references inside chunk nodes, as in 01, so copy-on-write stays per brick;
   - identity = (LOD, toroidal brick coordinate) for the VB and history, with `gen` in a
     per-chunk side array that is not relocated with payloads;
   - lighting page pointers stored in that side array.
2. **B-COW-1** (new, CPU here): replay DS1–DS5 plus a new DS7 (fire and granular, below) through
   (a) brick-level and (b) chunk-blob copy-on-write. Measure:
   - upload bytes per frame;
   - relocated bricks / edited bricks (the "collateral ratio");
   - allocator operations and fragmentation;
   - dirty-neighbour count for exposed masks.
3. **lavapipe** (correctness and quality only): the fraction of pixels whose TAAU history is
   rejected under each identity scheme.

### F3 (high): World edits and fragment bodies are not published atomically (02, 05, 03)

**Claims attacked.**
- 02 §2: "Bulk edits … converge progressively within ≤ 0.5 s and never show holes or stale
  geometry." The two halves contradict each other.
- 02 P0: "priority by screen size and distance" under a per-frame byte budget.
- 05 §6.5: payload copies, then table patches, ordered per submission.

**Problem.** Report 03 extracts a fragment, removing voxels from the world and creating a
`BodyInstance`, in one tick. The renderer receives both as separate streams:
- world deltas, which are budgeted and prioritised;
- bodies, which are drawn as soon as they exist (P2).

Two failures follow:
- If the world removal is deferred (over budget, low priority, or a bulk operator time-sliced over
  ≤ 0.5 s), the fragment falls while its source voxels still stand: **ghost geometry**.
- At bake-back the reverse happens. The body is removed before the world insert is visible:
  **a hole**.

Shadows and VSRC tiles inherit the inconsistency.

**How big** [ESTIMATE]:
- Removing 03's building costs 27,648 bricks × 87–230 B ≈ 2.4–6.4 MB. The fragment payloads cost
  a similar amount, so 5–13 MB in total. That is 1–2 frames at LOW's 8 MB budget.
- 03's own stress scenario, a 10-building block (B-FRAME-1), needs about 48–127 MB. At the 8 / 16
  / 32 MB per-frame caps that is 6–16 frames at LOW, 3–8 at MID and 2–4 at HIGH of split
  publication, if nothing enforces atomicity.

**Remedy.** A presentation transaction: an `epoch` that tags both the world table patches and the
body set. The renderer switches epochs only when all of an epoch's uploads are resident. A budget
overflow delays the *whole* transaction, so the old state stays consistent. Extraction and bake
deltas take priority over streaming.

**Settle by B-ATOM-1** (new, CPU and lavapipe here):
- Run a headless DS4 and B-FRAME-1 replay with the per-tier upload caps.
- A CPU oracle maps every fragment voxel to its source world voxel.
- Count frames in which any voxel is visible twice (ghost) or zero times (hole). The criterion is
  0.

### F4 (high): Far edits are timing-dependent, and their footprint is too small for physics (05, 03, 01)

**Claims attacked.**
- 05 §6.3: "The op is applied at the first tick when all chunks in its footprint are
  `Resident(LOD0)`, and the tick *waits* for that."
- 05 S7: "simulation never observes 'not loaded'."
- 05 N1: PENDING bricks are materialised "when … a core is idle".

**Problems.**

1. **"The first tick when resident" depends on I/O and generation latency, i.e. on wall-clock
   time.** That violates AGENTS.md rule 4. If "waits" means the tick blocks, it is deterministic
   but hitches. The far edit must instead be a fixed-latency job (06 N2): a due tick `t + k`,
   blocking only if a worst-case bound is exceeded. *k* must be sized from that worst case.
2. **The footprint is the wrong unit.**
   - 03's L0 BFS must reach an anchor.
   - 03's L2 RBSM needs the whole connected structure: frozen-boundary local solves under-predict
     peak tension by 8–56% [TEAM-03 MEASURED].
   - Artillery 500 m away (DS6) hitting 03's test building therefore needs the building's LOD0.
     The building is 11.2 × 10 × 11.2 m [TEAM-03], i.e. at least 7 × 7 × 7 = 343 chunks of 1.6 m.
     At 1.9–2.0 ms of LOD0 generation per chunk [TEAM-05 MEASURED] that is ≈ 0.65–0.69 core-s, plus a 57–74 ms BCG build [TEAM-03 MEASURED] and about 0.26 core-s per L2 solve
     [TEAM-03 ESTIMATE].
   - So *k* ≥ about 1 core-s, i.e. 0.3–0.5 s on 2–3 workers [ESTIMATE].
   - A progressive collapse grows the required window *during* the event.
3. **The BFS has no defined behaviour when it reaches a non-resident chunk.** The reference engine
   treats a flood that exceeds its cap as "anchored" [TEAM-03 READ]. That is wrong and
   order-dependent.
4. **Physics needs exact per-material counts for fracture patterns, mass and N2 moments.** It must
   therefore read through a synchronous, deterministic materialising accessor, never a PENDING
   reference. The cost is about 6 ms of one core per 1 m blast [TEAM-05 ESTIMATE].

**Settle by B-FAR-DET-1** (new, CPU here):
- Replay DS6 and a cascading collapse with randomised injected I/O and generation latencies, at
  1/2/4 threads.
- Per-tick state hashes must be identical.
- Report due-tick misses and the p99 of *k* needed.

### F5 (medium): N3 bake is exact but expensive, loses topology and is unbudgeted (01, 03, 02)

**Claims attacked.**
- 01 N3: "exact per-material voxel conservation … cost O(N × 64 samples)".
- 03 §6.7: bake shares 1.2 / 2.4 / 6 core-ms per frame with the BCG and L0/L1.

**Problems** (§2.2).

1. **Cost.** 0.547–0.749 µs per voxel at S = 4, i.e. 12.49 M × (0.547–0.749) µs = 6.8–9.4 core-s
   for the DS4 building [ESTIMATE from MEASURED].

   Suppose bake received the whole "BCG, L0/L1, bake" row of 1.2 / 2.4 / 6 core-ms per frame at
   60 Hz. It would still take **95–130 s on LOW, 47–65 s on MID and 19–26 s on HIGH**. At S = 2 it
   is 119–158 ns per voxel (1.5–2.0 core-s), or 21–27 s on LOW.
2. **Strays.** The bake leaves stray components: 0–4 per 30 cm fragment and 89–102 per
   1.36 M-voxel slab at S = 4. A full DS4 fragmentation into about 7.2 k 30 cm pieces would emit
   on the order of 10⁴ one-voxel strays [ESTIMATE].

   03 N10 turns sub-4³ pieces into granular or cosmetic matter, so this is not a livelock. It is a
   visible "sprinkle", plus granular-CA load.
3. **Material and support drift.** 3–7% of voxels change material: masonry patterns smear. Under
   tilted rest poses, the baked body can lose its contact row and be re-detected as detached
   (observed in random-pose runs).
4. **Coupling to the GPU.** Until a fragment is baked it stays a body. A bake backlog therefore
   grows report 02's P2 proxy cost (1.0 ms LOW allocation [TEAM-07]) and the per-ray body cost for
   secondary rays (F8), for tens of seconds after a collapse.

**Remedies to test.**
- Supersample only the surface shell: 7.6% of the 1.36 M slab's voxels. Map the interior by point
  sampling. That is an estimated 5–10× saving.
- SIMD the transform.
- Add a support-preserving constraint: keep the contact voxels.
- Add a connectivity-repair pass: re-attach strays to the nearest kept voxel of the same material.
- Snap near-axis-aligned poses.
- Never bake large fragments; keep them as static instances. This is the object-per-grid approach
  of engines such as Teardown [SNIPPET via 01/02].

**Settle by** extending 01's B-BAKE (CPU here) with these metrics: ns per voxel per tier budget,
stray components, contact preservation, material agreement. Then run the DS4 settle and bake
backlog timeline against 03's budget. The GPU cost of the backlog's proxies needs a real GPU (02
B9).

### F6 (medium): Brick-granular invalidation wipes temporal history and GI under continuous small edits (02, 04)

**Claims attacked.**
- 02 N3: history accepted only when the sample names the same (slot, generation).
- 04 §6.5: "Tiles within r_edit + 1 m get `dirty` and α = 0.5 for 4 frames".
- 04 §1: "Destruction raises latency but not frame time."

**Problems.**

1. **One changed voxel bumps a 20 cm brick's generation.** At 2 m and 1080p (60° vertical FOV:
   2·tan 30° / 1080 = 1.069·10⁻³ rad per pixel) that brick spans 0.2 / (2 × 1.069·10⁻³) ≈ 94 px, i.e. about 8.8 k pixels face-on, all of which lose history
   [ESTIMATE].
2. **Sources of continuous scattered edits:**
   - fire (03: per-voxel fuel; char and ash conversion);
   - granular write-back at 30 Hz;
   - bake-back;
   - plastic hinges;
   - 04's own N6 `exposed_at` writes.

   In a burning building almost every brick changes every few ticks. LOW's 720p→1080p TAAU then
   runs history-less over the fire: aliasing and noise exactly where the player is looking.
3. **Fixed radius.** 04's dirty radius is fixed (r_edit + 1 m) and blind to the size of the
   change, so continuous edits hold large regions at α = 0.5 indefinitely.
4. **07's DS1–DS6 have no continuous scattered-edit scenario at all.** Fire, granular flow and
   erosion are missing.

**Remedies.**
- Validate history per voxel: reproject, then re-test occupancy and material of the stored voxel
  index. Or use a per-4³-block generation (1 B per `u64` word, 8 B per brick).
- Make the dirty radius and hysteresis proportional to the change magnitude (exposed-face delta).
- Add **DS7: "fire spread through a timber district plus a granular slope failure, 60 s"** to 07.

**Settle by** a lavapipe quality test (quality is valid there; timing is not): DS7 and DS5,
per-frame % of pixels with rejected history, a temporal-flicker metric, and FLIP against a 64-spp
reference. Compare brick-gen, block-gen and per-voxel validation.

### F7 (medium): Persistence drops in-flight physics state, breaking the mass ledger across save/load (05 vs 03, 06)

**Claims attacked.**
- 05 §6.7 and N8: the journal of `EditOp`s plus checkpoints that materialise "physics touched"
  chunks; "loading never re-runs physics".
- 06 interfaces: "snapshot = seed + edit journal".

**Problem.**
- `ExtractFragment` removes voxels from the world. Until the bake, they exist only in 03's body
  table.
- Some state is simply absent from 05's records: bodies in flight or asleep, the bake backlog
  (F5), fluid and granular planes in motion, bond damage, L2 solver state and fire state.
- A crash (05's ≤ 1 s window) or a save during DS4 therefore loses up to the whole building's
  468 t [TEAM-03] on reload. That violates PH-1 ("0 units of drift").
- Force-baking at checkpoint would change the simulation and break replay equality.

**Remedy.** The snapshot must contain the simulation state, not only world deltas: bodies (SBT,
pose, velocity, sleep state), field planes, bond damage, and pending fixed-latency jobs. The
journal must be defined over 06's `Command` stream (inputs), not over derived `EditOp`s, or both
must be persisted.

**Settle by** extending B-STR-7 (CPU here): kill -9 at random ticks during DS4 and DS7, reload,
and assert ledger and state-hash equality with the committed tick.

### F8 (medium): Two incompatible mechanisms for moving bodies in secondary rays, neither costed at collapse scale (02 vs 04)

**The two mechanisms.**
- **02:** NAADF-style per-sector entity lists, which are tested after the world trace, plus the
  AADF resets of F1.
- **04 N10:** a transient 5–10 cm occupancy overlay rebuilt every frame. It is costed for "50 k
  bodies × ~60 cells for a 20–40 cm body ≈ 3 M atomic bit-ORs".

**Problems.**
- Collapse bodies are not 20–40 cm. 03's scenario C is a 1.4 M-voxel, 53 t piece.
- At 5 cm, DS4's 12.49 M voxels are about 1.56 M overlay cells. A 10-building block is about
  15.6 M cells, i.e. 0.5–1.6 ms at 04's *assumed* 10–30 G atomics/s [ESTIMATE].
- Entity lists grow with the number of bodies per sector. 03 predicts 450–2,300 active bodies plus
  the sleeping backlog [TEAM-03 ESTIMATE].
- Neither report states which one the shared `vx_trace` implements. 09 (audio) presumably needs
  the same answer.

**Settle by** merging 02 B9 and 04 B-L14 into one benchmark:
- CPU here: count overlay cells, entity-list lengths per sector and extra steps per secondary ray
  along a DS4 replay.
- Real GPU: ms.
- Then decide in one ADR. My prior: an overlay or a body BVH, never world AADF registration (F1).

### F9 (medium): 02's deterministic GPU edit operators cannot cover bake, growth or exposure (02 vs 01, 05)

**Claim attacked.** 02 N2: "One integer-only implementation is compiled for the CPU
(authoritative simulation) and in WGSL (GPU mirror)… bytes uploaded do not depend on edit volume";
its operators include "rigid-body stamping".

**Problems.**

1. **Stamping is the bake (01 N3).** N3 uses float rotation and coverage ranking. WGSL permits
   reassociation and fusion, and lavapipe already differs from the CPU in 18% of pixels bitwise
   [TEAM-07 MEASURED]. A GPU stamp is therefore not a mirror unless N3 is rewritten in fixed
   point.
2. **Payload growth needs a GPU allocator.** Fills, stamps and palette growth need new space, but
   05's allocator is CPU-owned with O(1) bookkeeping. Two allocators would have to stay in
   lockstep, or operators may only write into pre-reserved space.
3. **Exposure needs interior materials.** With 02 N1 the GPU does not hold interior materials, so
   any operator that exposes interior voxels still needs CPU-shipped materials, proportional to
   the new surface. "Independent of edit volume" holds only for pure removals with no newly
   exposed material.
4. **Physical-space edits are not modelled.** 02's own example is the field cut. It is a physics
   event only if the cut crop becomes particles or fragments. In that case it also needs the
   atomic publication of F3.

**Settle by** extending 02 B6 on lavapipe:
- CPU vs WGSL per-brick hash equality over 10⁴ random carve, fill and stamp ops, including a
  fixed-point N3.
- Count the operators that still required CPU payloads, and the GPU allocations they needed.

### F10 (medium): VSRC "no leaks for walls ≥ 1 voxel" is false at 1–2-voxel shells (04)

**Claims attacked.** 04 §1: "a wall one voxel thick has separate inside and outside entries and
needs no leak heuristics". 04 §4.3: "none ≥ 1 voxel".

**Problem** [ESTIMATE, geometric derivation]. A tile is (4³ cell, face direction).

Take a cell that contains a wall of thickness *w* voxels at offset *k*, with floor (+y faces) on
both sides inside the same cell. Its single (cell, +y) tile then averages indoor and outdoor floor.
That happens iff k ≥ 1 and k + w ≤ 3:

| Wall thickness | Offsets that mix both sides |
|---|---|
| w = 1 (2.5 cm) | 2 of 4 |
| w = 2 | 1 of 3 |
| w ≥ 3 | none |

The same holds for ceilings and for any parallel surfaces less than 4 voxels apart across a thin
solid.

**Consequences.**
- Indoor floor next to the wall receives about half of the outdoor sky visibility over a 10 cm
  strip.
- N4's near-field ratio does not remove it, because indoor near-field visibility can be high.
- 04 L3 itself notes that destruction produces such thin shells: blast remnants and fracture
  labels.

**Remedy.** Key tiles by (cell, direction, air-side component). Usually there is one component,
so storage rarely grows.

**Settle by** extending 04 B-L4 (CPU here): walls of 1, 2 and 3 voxels at every sub-cell offset,
with floor and ceiling junctions, and the interior/exterior irradiance ratio. The target is
< 10⁻³.

### F11 (medium): Fragments and far destruction have no LOD path (01, 02, 05)

**Problems.**

1. **Fragments are LOD0-only local SBTs** (01 §6.10), marched per pixel inside raster proxies (02
   N7).
   - At 150 m and 1440p (60° vertical FOV: 0.802·10⁻³ rad per pixel) a 2.5 cm voxel covers
     0.025 / (150 × 0.802·10⁻³) ≈ 0.21 px [ESTIMATE].
   - A distant collapse is therefore aliased and expensive: the proxy march takes full-resolution
     steps. No fragment mip rule is defined.
2. **Edited regions use downsampled LOD; pristine ones use directly generated LOD** (05, its risk
   3). A far crater (DS6, about 500 m, LOD3–4) therefore shows as a visibly different patch.
   - Its LOD1..k must be rebuilt on the edit for display: 01 says "lazy", 05 says "at checkpoint".
   - A far ring held as a DAG (01 N5/B-FAR) would need DAG edits for every far destruction event.

**Settle by** a lavapipe quality test: render DS4 at 50, 150 and 400 m. Measure FLIP against a
supersampled reference, steps per proxy pixel, and a seam metric at edited chunk borders.

### F12 (medium): Moving granular matter and water have no representation contract with rendering and lighting (01, 02, 03, 04)

**Problems.**

1. **Moving granular matter.** 03 runs granular matter as a 10 cm-cell automaton and "settled
   cells write voxels back". Flowing sand therefore has no defined render path (02) and no GI
   tiles (04).
   - If it is written through to the world at 30 Hz, it triggers F1 (inserts), F2 (chunk
     rewrites) and F6 (history loss) continuously.
   - If it is not, it is invisible.
2. **Water resolution.** 01 §6.9 plans a per-voxel `u8` fluid plane (512 B per active brick),
   while 03 simulates water on 10 cm columns and cells: a 64× resolution mismatch. 02 lists water
   as "only sketched".

**Settle by** a contract (ADR) for a "moving matter layer": its own render path (heightfield or
cell splats), with write-back only at settle. Then run 03 B-GR-1 and B-FL-1 with render-delta
accounting (bricks dirtied per second, bytes per second) for write-through vs layer (CPU here).

### F13 (medium): Budgets are not closed for destruction (01, 02, 04, 05 vs 03, 06, 07)

Several destruction-time costs have no row in any budget [ESTIMATE; inputs tagged]:

| Cost | Size | Budget row today |
|---|---|---|
| N3 bake (F5) | 1.5–9.4 core-s per DS4 | shares 03's 1.2 core-ms per frame (LOW) with the BCG and L0/L1 |
| Chunk-blob re-encode + upload under scattered edits (F2) | 16–87 KB per dirty chunk | none (07 P0/P1: 0.5 ms GPU) |
| PENDING materialisation on exposure | about 6 ms per 1 m blast [TEAM-05] | none |
| LOD-parent rebuild for edited chunks | not measured (01 B-EDIT-2) | none |
| AADF repair (F1) | 0.2 ms GPU est. with SAT; 93-frame degradation with NAADF policy | inside 07's 0.5 ms P0/P1 |
| Streaming generation during destruction while moving | 72–77 core-ms per frame for a MID sprint [TEAM-05/07] vs 16 budgeted | 06/07 flag it, but no priority rule against physics exists |
| VRAM if 02's brick record is adopted (F2) | world up to ≈ 0.78 / 2.75 GB (LOW / MID) [ESTIMATE: upper bound, ×2.1 applied to all of 05's 0.37 / 1.31 GB] | 07 allocates 0.60 / 1.60 GB |

**Settle by** 07's B-DEST-1, with work meters for each row above, replayed on DS1–DS7 at each
tier's core count (CPU here). Add an explicit priority order between streaming, bake and
structural work in 06's scheduler.

### F14 (low): Over-stated claims to correct (02, 01)

- **02 §1 and §4.3**, "rubble is cheaper per ray" and "sensitivity to destruction: low". These
  compare a static, fully accelerated rubble view (pitch −8°) with grassland (pitch −4°). They
  ignore the dynamic costs: F1, F3, F8. Restate the claim as "static rubble is not more expensive
  per ray".
- **01 §4.4**, "Raw carving is not the bottleneck." True, and to the report's credit it says the
  budget goes to derived work. But the 63–760 Mvox/s figure is for sphere *removal* on terrain
  only. Fill with palette growth, fracture labelling (`ExtractFragment`) and N3 insertion are
  unmeasured. 07 DE-4 should not be read as covering them.

---

## 4. Cross-subsystem conflict matrix

| Conflict | Side A | Side B | Consequence under destruction | Finding |
|---|---|---|---|---|
| GPU brick record | 01 B8P (about 109 B) | 02 (about 230 B with AADF, exposed, rank, gen) | budgets 2× apart; 05's "no transcode" fails | F2, F13 |
| Copy-on-write granularity | 01 N7 per brick | 05 per chunk blob | 150–800× upload amplification for scattered edits | F2 |
| Brick identity | 02 N3 (slot, gen); 04 slot-indexed pages | 05 relocating blobs and compaction | history and GI pages lost around every edit | F2, F6 |
| Empty-space skipping | 01: chunk-level Chebyshev only, "edits never repair a distance field" | 02: sector + brick AADF with NAADF resets | wide-area 2–3× step increase after inserts | F1 |
| Moving bodies in secondary rays | 02 NAADF entity lists | 04 N10 overlay | resets every frame, or unbudgeted overlay | F1, F8 |
| Edit publication | 02 progressive bulk convergence | 03 same-tick body creation | ghost or hole frames | F3 |
| Far edits | 05 "tick waits for residency" | 06 fixed-latency jobs; rule 4 | timing-dependent state or hitches | F4 |
| Persistence | 05 `EditOp` journal + world deltas | 03 bodies and fields; 06 replay | mass lost across save/crash | F7 |
| Bake | 01 N3 float coverage | 02 N2 GPU "stamping" mirror | divergent CPU/GPU worlds | F5, F9 |
| Granular and water | 03 10 cm cells | 01 per-voxel plane; 02/04 no consumer | invisible or write-through churn | F12 |
| Thin shells | destruction (03, 04 L3) | 04 4³-cell tiles | sky leak at 1–2-voxel walls | F10 |

---

## 5. What I consider well-founded

- **01:**
  - B8P (512-bit mask, palette, rank-compacted indices) is measured against six alternatives with
    a correctness cross-check, and its edit path is SIMD-friendly.
  - CPU-authoritative edits with exact per-material ledgers and Morton-sorted dirty lists are
    exactly what 03 needs.
  - Simulation planes are kept separate from geometry.
  - DAGs are deferred for the editable near field. The measured leaf-dedup ratios (rubble 3.25×,
    foliage 2.07×) support it.
  - N8 bit-parallel connectivity was independently confirmed by 03 (65–95× over voxel BFS).
- **02:**
  - Trace-first is well argued with measured meshing data. Cm-scale greedy meshing barely merges,
    and destruction raises raster cost.
  - The bit-exact CPU reference tracer is the right testing backbone. I reused it and reproduced
    its T4 step counts within noise.
  - Raster proxies for dynamic bodies with world `tMax` are sound for *primary* visibility.
  - Upload budgets "never one call per brick" encode the reference engine's real lesson.
- **04:**
  - Per-face surface caching suits voxels.
  - Update work is *capped*: new tiles queue rather than cost frame time.
  - Direct light (sun rays, emitters) reacts the same frame, which is the right destruction
    response.
  - Gameplay light queries stay on the deterministic CPU.
  - The factorised cache entry makes weather and time-of-day changes instant.
- **05:**
  - Seed + journal, with the seam test (0 mismatches in 9,437,184 voxels) and thread- and
    order-independence hashes, is the right persistence base. It makes destroyed worlds cheap to store.
  - "Never drop an edit; coarsen the far field instead" fixes a real reference-engine bug.
  - The allocator fragmentation study (TLSF-class at +1.5–3.4%) is solid evidence, and the
    zstd-3 stream-split choice is well measured.

---

## 6. Required contract decisions (inputs to ADRs)

1. **One GPU world record**, with identity defined by spatial key and not by memory slot, and with
   brick-level copy-on-write (F2).
2. **Dirty-set definition:** changed bricks plus their exposure neighbours, plus a per-4³-block
   change mask (F2, F6).
3. **AADF policy:** SAT exact repair in the insert frame; dynamic bodies never registered in world
   AADFs (F1, F8).
4. **Presentation epochs:** world deltas and body sets publish atomically (F3).
5. **Far edits** are fixed-latency jobs over the *connected structure*, with a defined BFS
   behaviour at non-resident chunks; simulation never sees PENDING (F4).
6. **Snapshot = full simulation state**, or an input-journal replay (F7).
7. **A moving-matter layer** for granular matter and water, with settle-time write-back (F12).
8. **Bake policy:** shell supersampling + connectivity repair + support preservation, or no bake
   for large pieces; a bake budget row per tier (F5).

---

## 7. Experiments that settle the findings

| ID | Settles | Method (summary) | Runs here? |
|---|---|---|---|
| B-AADF-1 | F1 | `aadf_storm` → 3-level kernel, tall window, DS4 bake-back + moving-body stream; per-frame effective lane-steps under {NAADF zero, SAT exact, bodies excluded} | CPU (counts); real GPU (ms) |
| B-COW-1 | F2 | Replay DS1–DS7 through brick-level vs chunk-blob copy-on-write: upload B per frame, collateral ratio, allocator ops, neighbour dirties | CPU |
| B-ATOM-1 | F3 | DS4 and B-FRAME-1 with per-tier upload caps; CPU oracle counts ghost and hole voxels per frame (must be 0) | CPU + lavapipe |
| B-FAR-DET-1 | F4 | DS6 and cascading collapse with injected random I/O and generation latency; 1/2/4 threads; hash equality, due-tick misses | CPU |
| B-BAKE+ | F5 | 01 B-BAKE + shell supersampling, SIMD, stray and contact metrics; DS4 bake-backlog timeline vs 03 budget | CPU; proxy GPU cost real GPU |
| B-HIST-1 | F6 | DS7 (fire + granular) and DS5: % history rejected, flicker, FLIP for brick-gen vs block-gen vs voxel validation | lavapipe (quality only) |
| B-PERSIST-1 | F7 | kill -9 during DS4/DS7, reload, ledger and state-hash equality | CPU |
| B-BODY-1 | F8 | Overlay cells, entity-list lengths and extra steps per secondary ray along DS4; then GPU ms | CPU; real GPU |
| B-OP-1 | F9 | CPU vs WGSL operator hash equality incl. fixed-point N3; count CPU-payload fallbacks and GPU allocations | lavapipe |
| B-L4+ | F10 | Leak suite with 1–3-voxel walls at all sub-cell offsets and floor/ceiling junctions | CPU |
| B-FARLOD-1 | F11 | DS4 at 50/150/400 m; FLIP, proxy steps per pixel, edit-patch seam metric | lavapipe |
| B-MM-1 | F12 | Granular/water write-through vs separate layer: bricks dirtied per second, bytes per second | CPU |
| B-DEST-1+ | F13 | 07's B-DEST-1 with work meters for every row of the F13 table, plus DS7 | CPU |

---

## 8. References

**Read in this session:**

1. Team reports 01–07 in this repository: `docs/research/01-voxel-representation.md`,
   `02-rendering-gpu.md`, `03-physics-destruction.md`, `04-lighting-materials.md`,
   `05-streaming-memory.md` (all read in full); `06-engine-architecture-tooling.md` (§4.4, §6.3,
   §6.7); `07-benchmarking-review.md` (§4.3–4.4, §8). [READ]
2. Ulschmid, Ott, Macho, Wimmer, Ohrhallinger, "NAADF: Globally Illuminated Voxel Worlds
   Accelerated with Nested Axis-Aligned Distance Fields", CGF 45(2), Eurographics 2026.
   https://diglib.eg.org/handle/10.1111/cgf70413 [READ: §3.3, §3.5, §3.6, Table 1, Table 2, §6;
   local text of report 02's download]
3. Report 02's throwaway `trace_bench` source (world generator and kernel reused).
   `/tmp/claude-0/s/285910156668/scratchpad/proto-rendering/trace_bench/src/main.rs` [READ]

**Cited through team reports** (tag inherited; not re-read by me):

4. yoshie3000/voxel-engine. https://github.com/yoshie3000/voxel-engine [TEAM-01/03/05 READ]
5. NVIDIA Blast stress solver.
   https://github.com/NVIDIA-Omniverse/PhysX/blob/main/blast/include/extensions/stress/NvBlastExtStressSolver.h
   [TEAM-03 READ]
6. Teardown object-per-grid representation: https://acko.net/blog/teardown-frame-teardown/ ;
   https://blog.voxagon.se/2024/12/29/year-summary.html [TEAM-01/02 SNIPPET]
7. Majercik et al., "Scaling Probe-Based Real-Time Dynamic Global Illumination for Production",
   JCGT 2021. https://arxiv.org/abs/2009.10796 [TEAM-04 READ]
8. Aaltonen, OffsetAllocator. https://github.com/sebbbi/OffsetAllocator [TEAM-05 READ]

**Recalled (not verified here):**

9. GTX 1060 memory bandwidth of about 192 GB/s, used in the F1 GPU estimate (also used by reports
   02, 04 and 07). [RECALLED]
