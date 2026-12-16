# ADR 0006: BrickId, per-brick copy-on-write, repack and presentation epochs

- **Status:** Accepted (D10, D12, D14 semantics). The physical placement of `BrickId` and
  generation (§1) is **Proposed — per-chunk side array in force until B-ID-1 and B-COW-1**,
  to be confirmed before the M1 contract freeze (confirmed for the M1 implementation by
  ADR 0019 L14; B-ID-1 and B-COW-1 can still overturn it through a new ADR).
- **Date:** 2026-12-15
- **Decides:** D10, D12, D14 (GPU-pool part; the disk part is in ADR 0017).
- **Contract crates:** `vx-voxel` (`BrickId`, generation, `EditReport`), `vx-epoch` (epoch record).

## Context

- **Identity churn under chunk-blob COW** (05 §6.4). One changed voxel moves every brick of its
  chunk to a new address. A 0.5–1 m blast touches 2.2–8.7 chunks [MEAS c-gpu E3]; a surface chunk
  holds 150–800 bricks [r05 via c-dest F2]. History (TAAU, VSRC) keyed by slot is lost for all of
  them, and fire (15 Hz), granular write-back (30 Hz) and bake-back re-COW chunks every 2–4 frames
  while TAAU and VSRC need 8–32 frames of history (c-gpu F2).
- **Upload amplification.** Chunk-blob COW uploads 1.15–10.9× the bytes of brick COW
  [MEAS c-gpu E3]; worst for small, frequent blasts:

  | Scene | r = 0.5 m | r = 1 m | r = 3 m |
  |---|---|---|---|
  | terrain | 3.9× | 2.2× | 1.15× |
  | forest | 9.6× | 4.5× | 1.5× |
  | rubble | 10.9× | 4.1× | 1.4× |
  | city | 3.1× | 2.1× | 1.35× |

- **Dense key for lighting.** Keyed by 16-B granule offset, a 4 B `light_page` per entry costs
  ≈ 92 MB / 330 MB / 1.1 GB (LOW / MID / HIGH); keyed by a dense brick count of about
  2.6 M / 9.4 M / 32 M bricks it costs 10 / 37 / 128 MB [EST c-gpu F2].
- **Torn presentation.** 03 extracts a fragment and creates a body in one tick, but world deltas
  are budgeted and bodies are drawn at once: ghost geometry at extraction, holes at bake-back.
  Removing 03's building is ≈ 2.4–6.4 MB of bricks plus similar fragment payloads, 1–2 frames at
  LOW's 8 MB budget; a 10-building block needs 6–16 frames at LOW [EST c-dest F3].
- **History loss per brick.** One changed voxel bumps a 20 cm brick's generation; at 2 m and
  1080p that brick spans ≈ 94 px (≈ 8.8 k pixels face-on) [EST c-dest F6]. Exposure is a
  neighbourhood property: up to 7 bricks are dirty per brick edited at a boundary (c-dest F2).
- **Allocator.** Over a 24 km streaming walk with fast travel and destruction: best-fit chunk
  blobs (TLSF-class) 1.5–3.4% overhead (worst moment 6.2%); buddy 44–46%; per-brick slab 1.0–5.6%
  [MEAS r05].
- **Residency scan.** 05's manager is O(resident) per frame: ≈ 3.7 M entries ≈ 7 ms at 2 ns each
  [EST c-gpu L5].

## Options considered

| Question | Options | Evidence | Chosen |
|---|---|---|---|
| COW granularity | chunk blob (05); **brick** (01 N7, c-gpu, c-dest) | 1.15–10.9× bytes [MEAS c-gpu E3]; identity churn | **Brick** |
| Identity | payload offset (01); slot (02); (LOD, toroidal coordinate) (c-dest F2); **stable 32-bit `BrickId`** (c-gpu F2) | Dense key 10/37/128 MB vs 92 MB–1.1 GB [EST c-gpu F2] | **`BrickId` + generation** (SYN D12) |
| `BrickId` placement | payload header, +4 B ≈ 3% (c-gpu F2); per-chunk side array not relocated with payloads (c-dest F2) | Uniform full bricks have no payload (ADR 0005 §2) but are visible and carry VSRC tiles | **Side array (Proposed)** |
| Publication | streams per subsystem; **one atomic epoch per tick** (c-dest F3) | Ghost/hole frames otherwise | **Epoch** (SYN D10) |
| Allocator | buddy; slab; **TLSF / OffsetAllocator** | 44–46% vs 1.5–3.4% [MEAS r05] | **TLSF-class, O(1)** (SYN D14) |

## Decision

### 1. `BrickId` and generation (D12)

- Every resident brick (mixed or uniform, at every LOD) has a stable 32-bit `BrickId`, assigned
  at residency and retired at eviction. Edits never change it.
- A generation counter per `BrickId` is bumped only when *that* brick's content (occupancy or
  materials) changes. 02 and c-gpu specify 16 bits (`gen: u16`, "2 B").
- The visibility buffer stores `BrickId`; temporal history and VSRC pages are keyed by
  (`BrickId`, generation). The granularity of history validation (per brick, per 4³ block, or per
  voxel) is O6 (ADR 0014); default is per `BrickId` generation.
- **Placement (Proposed):** `BrickId` in a per-chunk side array parallel to `brick_ref` (one
  entry per non-empty brick), and generation and `light_page` in dense arrays indexed by
  `BrickId`. Neither moves when payloads are repacked. The payload-header alternative (+4 B) is
  rejected for uniform bricks, which have no payload.
- Simulation never sees pool slots, offsets or `BrickId` allocation order; simulation identity is
  a spatial key or a fragment id (01 §6.1).

### 2. Copy-on-write per brick and repack (D12)

1. An edit writes each changed brick's new payload into a free block (edit arena); uniform
   results patch `brick_ref` inline. Amended by ADR 0021 §7.4: the renderer does this, and items
   2–4, when it uploads a frozen transition; the simulation's store does its own copy-on-write
   and never chooses GPU placement.
2. Bytes go through the staging ring (ADR 0011); `brick_ref` patches apply at the frame boundary,
   payload copies before patches in the same submission (05 §6.5).
3. The old block goes on a deferred-free list keyed by `frame + FRAMES_IN_FLIGHT`.
4. A background repack job rewrites a chunk's bricks contiguously when fragmentation warrants it,
   without changing `BrickId`s. Its GPU→GPU copies share the upload budget (05 §6.4 used
   ≤ 4 MB per frame for compaction).

Chunk blobs remain the unit for loading, streaming and disk (D12, ADR 0017).

### 3. Dirty sets (`EditReport` and epoch)

- `EditReport` lists changed bricks (Morton-sorted, with new generations), the per-material mass
  delta, and dirtied BCG nodes (SYN D13).
- The epoch's dirty list adds, per changed brick, a per-4³-block change mask (1 bit per N2 block)
  and lists face-neighbour bricks whose exposure changed (generation unchanged) (c-dest §6 item 2).
- Amended by ADR 0021 §2: the epoch's voxel part lists `retired`, `changed` (with masks), `kept`
  (`EXPOSURE`, `REPRESENTATION`) and logical `entries`.

### 4. GPU pool allocator (D14)

- O(1) TLSF / OffsetAllocator-style allocator, in house, 16-B granules, size classes,
  deterministic (LIFO per class). Allocation order is never simulation-visible.
- Pool arenas live inside the storage-buffer segments of ADR 0011. The "128 MiB" of D14 is wgpu's
  default `max_storage_buffer_binding_size`; under O13's default the segment size is the adapter's
  limit, and 128 MiB remains the lavapipe / default-limits path (c-gpu M4). Settled by ADR 0019
  L17: the GPU pool uses 128 MiB segments by default (wgpu 31's default
  `max_storage_buffer_binding_size`); larger segments where the adapter allows them are part of
  O13 (B-BIND) and stay Proposed. Narrowed by ADR 0022 L33: the pool requests the adapter's limit,
  and 128 MiB is the segment size only on adapters that report wgpu's default (lavapipe, WebGPU
  conformance).
- 10% of the pool is reserved for destruction growth. When the pool is full, far rings coarsen;
  an edit is never dropped (05 §6.4).

### 5. Residency

- The residency scan is O(Δ): only the shifted clipmap slab plus a dirty list (c-gpu L5).
- Priority: simulation windows first (ADR 0007); a level is never requested before its parent.
- The ReBAR / `MAPPABLE_PRIMARY_BUFFERS` direct-write path is restricted to integrated GPUs
  (c-gpu L1).

### 6. Presentation epochs (D10)

- Each tick publishes one immutable epoch: dirty brick ids with generations (§3), body poses,
  field slices, light-change regions and audio event records.
- Render, lighting and audio consume whole epochs only. The renderer switches to an epoch only
  when all its uploads are resident; a budget overflow delays the whole epoch, so the old state
  stays consistent (c-dest F3).
- Extraction and bake deltas take priority over streaming uploads (c-dest F3).
- Rendering may run at 120 Hz by interpolating between epochs (SYN D2).
- Data flows simulation → epoch → presentation only; nothing flows back (ADR 0002 §1).
- Amended by ADR 0021: the record is its §2 voxel part plus its §3 later parts; light-change
  regions are derived, not stored; ownership, retention and coalescing are its §4–§8.

## Consequences

**Positive**

- Upload bytes per edit scale with changed bricks, not chunks.
- History and GI survive edits outside the changed bricks.
- No ghost or hole frames by construction.

**Negative**

- An indirection (side array) per brick hit; its cost is measured by B-FMT-1 / B-ROOF.
- Two free-space mechanisms (edit arena and repack) to test.
- Epoch delay under overload shows as latency of destruction on screen.

**Follow-ups**

- Confirm `BrickId` placement and generation width with B-ID-1 (c-gpu F2) and B-COW-1 before
  the M1 freeze (open, README). Settled by ADR 0019 L14: the per-chunk side array and c-dest's
  dirty-set definition (edited bricks plus exposure neighbours, per-4³-block mask) are confirmed
  for M1; B-ID-1 and B-COW-1 can still overturn them through a new ADR.
- Every simulation→GPU stream (fire temperature, fluid heights, fragment geometry) gets a work
  meter and a share of the upload µs budget (c-gpu M10).

## Verification

- **B-COW-1** (SYN §3.2): regression test, upload cap ≤ 8 / 16 / 32 MB per frame.
- **B-ATOM-1** (c-dest F3): 0 frames with ghost or hole voxels on DS4 and B-FRAME-1 at per-tier
  upload caps.
- **B-ID-1** (c-gpu F2): history-rejected pixels within the screen area of changed bricks plus one
  brick.
- **B-RES** (SYN §3.2): O(Δ) scan ≤ 0.2 ms p99; 0 PENDING reads by physics.
- M1 exit gate (5) and M2 exit gate (4).

## Supersedes / Related

- Supersedes 05 §6.4 chunk-blob COW for edits, 02 N3 / 04 §6.3 slot-keyed history and pages.
- Related: 0005 (format), 0007 (LodPolicy, residency), 0010 (EditReport), 0011 (upload, segments),
  0014 (O6 history validation), 0017 (disk).
- Amended by ADR 0026 (L47: B-ID-1's CPU half and the open allowed-area check).
