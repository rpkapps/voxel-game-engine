# ADR 0005: Voxel format B8P

- **Status:** Accepted (core layout). Optional header aids are **Proposed — default "off" in
  force until B-FMT-1**. Smoothing (O7) is **Proposed — interim gradient normals in force until
  B-SMOOTH**.
- **Date:** 2026-12-15
- **Decides:** D11; the format side of O2 (default clipmap bricks, ADR 0007) and of O7.
- **Contract crate:** `vx-voxel` (frozen at end of M1; changes only by ADR, ADR 0003 rule 4).

## Context

- The reports specified incompatible GPU world formats: 01's B8P (used by 03, 05, 06) and 02's
  sector/brick record (used by 04) (c-gpu F1, c-dest F2). Budgets built on one do not transfer to
  the other.
- Storage, four synthetic 25.6 × 6.4 × 25.6 m scenes at 2.5 cm, bytes per surface voxel
  [MEAS r01 Table A]:

  | Format | terrain | buildings | rubble | foliage |
  |---|---|---|---|---|
  | reference engine 64³→8³→8³, 1 B/voxel | 14.30 | 5.77 | 6.79 | 10.12 |
  | 64-tree with uniform pruning | 10.15 | 3.28 | 3.80 | 2.89 |
  | ESVO + 1 B material | 37.3 | 9.14 | 8.18 | 6.35 |
  | SVDAG + materials, 512-block palette | 2.99 | 0.61 | 1.84 | 1.49 |
  | **B8P palette, rank-compacted indices** | **2.94** | **1.11** | **1.74** | **1.72** |
  | B8P + brick dedup | 2.31 | 0.12 | 1.33 | 1.69 |
  | Disk: B8P + zstd-3 per 256³ region | 0.83 | 0.09 | 0.65 | 0.69 |

  B8P is 3.9–5.9× smaller than the reference layout, lossless [MEAS r01].
- Per mixed brick: B8P 87–133 B [MEAS r01, via c-gpu F1]; 02's record ≈ 230 B [EST r02]. Under
  02's format the VRAM budgets would need ≈ 1.6–2.3× [EST c-gpu F1].
- 02's exposed-only payload (N1) wins only at index widths ≥ 4 bits: ≈ 88 B vs 64 B for a typical
  1-bit brick, ≈ 110 B vs 256 B at 4 bits [EST c-gpu F1]. Exposure depends on the 6 face
  neighbours, so an edit can change up to 6 neighbour payloads (c-gpu F1 item 3).
- Edits and queries, one core [MEAS r01 Table C]: sphere carving 63–760 Mvox/s for r = 0.2–2 m
  (1,073–1,298 µs per edit at r = 2 m); point queries 19–25 ns vs 37–43 ns for the reference
  layout. c-skep §2.4
  found the ranking at small margins unstable, so only order-of-magnitude claims are used (SYN
  D11). Fill, palette growth, `ExtractFragment` and N3 insertion are unmeasured (c-dest F14).
- Primary rays touch 23–41 B per ray; incoherent unbounded rays 142–542 B [MEAS c-gpu E5]:
  secondary rays may be bandwidth-bound, so bytes per ray matter (B-ROOF).

## Options considered

| Option | Evidence | Verdict |
|---|---|---|
| **01 B8P on CPU and GPU, same bytes** | 1.11–2.94 B/surface voxel; 87–133 B per mixed brick [MEAS r01] | **Chosen** |
| 02 sector/brick record (AADF, exposed mask, rank prefixes) | ≈ 230 B/brick [EST r02]; CPU must transcode; edits dirty neighbours | Rejected as the base record; its aids become optional fields |
| Sparse 64-tree / ESVO | 2.89–10.15 / 6.35–37.3 B [MEAS r01] | Rejected |
| SVDAG for the editable near field | Comparable bytes with materials (±20%) except buildings; edits need hash-consing | Rejected for near field; far field is O2 (ADR 0007) |

## Decision

### 1. Units and keys (01 §6.1)

- `VOXEL = 0.025 m`, a build-time constant (2.0 cm remains possible). World voxel coordinates are
  `IVec3` (i32). `ChunkKey = p >> 6`, `BrickKey = p >> 3`.
- `MaterialId = u16`, 0 = empty.
- Simulation-visible iteration is in Morton order of keys (ADR 0002 §4).

### 2. Brick (8³ voxels, 20 cm) (01 §6.2)

Little-endian, 4-byte aligned, identical bytes on CPU and GPU:

```
u32 header : palette_len:8 | idx_bits_log2:3 (0,1,2,4,8,16 -> code 0..5, 7 = none) | full:1 | has_sdf:1 | rsv:19
[u64; 8] occ   : omitted if full; bit i = block(2x2x2)*64 + x4 + 4*z4 + 16*y4   (N2 layout)
[u16; k] palette (padded to 4 B)
[u32; ...] indices of occupied voxels in rank order, packed at idx_bits (never straddle a u32)
```

- N2 layout: each `u64` is one 4³ block, so one word answers a 4³ block test.
- Rank lookup = Σ popcount over earlier blocks + popcount(block & below) (≤ 7 popcounts).
- A full single-material brick has no payload; it is stored inline in its parent's reference.
- Reserved header bits hold the optional aids of §5 and the identity fields of ADR 0006.

### 3. Chunk (64³ voxels, 1.6 m) (01 §6.3)

```
u32 flags | lod:4 | uniform_mat:16 ... ; u32 brick_ref_base; u32 edit_version; u32 rsv
[u64; 8] nonempty_brick_mask   (N2 order over bricks)
[u64; 8] full_brick_mask       (shadow rays and physics stop without a payload fetch)
[u32; popcount(nonempty)] brick_ref : bit31 = uniform -> material in low 16 bits;
                                      else payload offset in 16 B granules
```

- The top-level chunk entry (8 bytes) is "empty with distance data", "uniform material", or a
  pointer to a chunk node. The empty-space distance stored there is fixed by ADR 0008 (default:
  chunk-level AADF; see Follow-ups).
- Payload allocation: 16-byte granules in size classes (allocator in ADR 0006).

### 4. LOD and planes

- LOD k uses the same format at voxel size 2.5·2ᵏ cm, arranged as clipmap rings (ADR 0007).
  Parent voxel occupied iff ≥ 2 of 8 children are; parent material = majority. This is render-only
  and need not conserve mass (01 §6.7).
- LOD bricks outside the simulation window are shell-only (01 §6.7). Shell cost for LOD ≥ 1 is
  4.0–8.5 B per LOD-column [MEAS r01 Table B].
- Attribute and simulation planes (damage/temperature, fluid/granular state, SDF residual) are
  separate sparse pools keyed by `BrickKey`. The geometry stream never grows because of
  simulation state (01 §6.9).
- Smoothing (O7, Proposed). SYN §2.7's candidates are a dual-grid trilinear iso-surface computed
  from binary occupancy at hit time (02 N4; SYN attributes it to "01 N4"), normal-only smoothing,
  or none. Rule: adopt the trilinear surface only if FLIP improves by ≥ 15% at ≤ 10% more steps
  per ray (B-SMOOTH). Interim: normals from the occupancy gradient at hit time (01 §6.8). None of
  the candidates stores new per-voxel data (02 N4: "no SDF is stored").
- 01's opt-in SDF-residual plane (01 N4: 4 bits per exposed voxel plus a 64-byte exposed mask per
  shell brick; storage risk "about +25–100% on shell bricks" [untagged in r01] (01 N4)) is not
  decided by SYN. The `has_sdf` header bit stays reserved for it; using it needs an ADR.

### 5. Optional header aids (Proposed; default off until B-FMT-1)

Each aid is enabled only if (Δ bytes per ray × rays) < (Δ steps × instructions per step) saving,
measured with B-ISA instruction counts (SYN §3.2):

| Aid | Source | Size |
|---|---|---|
| Per-brick 4³-cell mask (02 T4) | SYN D11 | one `u64` (c-gpu F1: "64-bit 2³-cell summary, 8 B") |
| Coverage byte (far-LOD shimmer with TAA) | 01 §6.7, SYN D11 | 1 B |
| Exposed-only payload compaction | SYN D11, c-gpu F1 | encoder variant, only when idx_bits ≥ 4 |
| Brick summary for 02 N5 | c-gpu F1 | 4 B |

Encoding variants are chosen per brick by the encoder; decoders support all variants that are
enabled.

### 6. Correctness

- `vx-voxel` is Class I (ADR 0002 §5): integer-only, exact hashes.
- Every optimised edit or query path has a reference implementation over a plain voxel array;
  0 mismatches over 10⁶ random `EditOp`s (AGENTS.md rule 3; M1 gate 1).

## Consequences

**Positive**

- One record for CPU, GPU, disk and streaming; no transcode (05 N5 holds).
- Budgets in 05 and 07 (built on B8P bytes) remain valid, subject to B-REP-1.
- Mask hierarchy needs no distance-field repair below chunk level (ADR 0008).

**Negative**

- Rank lookups are popcount-bound: benchmarks must use `x86-64-v3` (POPCNT) (ADR 0004; c-skep H1).
- Material changes to a mixed brick re-pack its indices; palette growth and fill are unmeasured.
- Measured bytes come from synthetic content (c-skep M2); B-REP-LIT re-measures on literature
  scenes.

**Follow-ups**

- B-REP-1 / B-REP-LIT: if bytes are not within 1.5× of 01 Table A, re-derive the VRAM budgets
  (SYN §3.2).
- Chunk entry: 01's entry holds one Chebyshev distance (0–15 chunks). ADR 0008's default B needs
  per-direction distances (six, capped at 15 in the SYN §2.1 prototype); the 8-byte entry layout
  must be fixed before the M1 freeze (open, README). Settled by ADR 0019 L15: the entry stays
  8 bytes; its empty form holds six per-direction chunk distances (+x, −x, +y, −y, +z, −z) of
  4 bits each, capped at 15 (24 bits), beside the kind tag. `vx-voxel` fixes the exact bit layout
  in M1, documents it in ARCHITECTURE.md and tests round trips for every kind.
- Fill, palette growth, `ExtractFragment` and N3 insertion rates: B-EDIT-2 (01).

## Verification

- M1 exit gates: (1) 0 mismatches vs reference over 10⁶ random `EditOp`s; (2) every traversal
  mode matches T1 with 0 hit mismatches on 2²⁰ rays per view; (3) records for **B-REP-1**,
  **B-REP-LIT**, **B-FMT-1**; (5) this contract frozen.
- **B-FAR** (O2, ADR 0007), **B-SMOOTH** (O7), **B-ROOF** (M8).

## Supersedes / Related

- Supersedes 02 §6.1's brick record and 02 N1 as the base format (c-gpu F1).
- Related: 0006 (identity, COW, allocator), 0007 (LOD, O2), 0008 (traversal, chunk distances),
  0011 (GPU upload), 0017 (disk regions).
- Amended by ADR 0026 (L42: the 1.5× rule's accounting, FAILs stand; L46: §5 aids at M1;
  L51: Verification (2) compares with mode V).
- Amended by ADR 0028 (L52: the Follow-ups' 1.5× rule is two-sided: within 1.5× above or below
  01 Table A).
