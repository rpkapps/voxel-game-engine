# ADR 0020: M1 voxel contract details

- **Status:** Accepted for implementation in M1. The contract freezes at the M1 exit (gate 5) after
  the implementation and its independent review confirm it. Each item below that the
  implementation shows to be wrong is changed by an amendment to this ADR before the freeze, and
  by a superseding ADR after it.
- **Date:** 2026-12-15
- **Decides:** the TODOs that ADRs 0005, 0006, 0007, 0010 and ARCHITECTURE §5.1–§5.3 and §6.2
  leave open for the M1 crates `vx-voxel`, `vx-lod`, `vx-epoch` and `vx-raycast`; ADR 0019 L14 and
  L15 in concrete form.

## Context

M1 builds the voxel contract and the CPU twin of traversal (SYN §6). The accepted ADRs fix the
format (0005), identity and epochs (0006), LOD and focus points (0007), traversal (0008) and edit
admission (0010). They leave several details open, listed as TODO in ARCHITECTURE.md:

- one `ChunkKey` definition;
- the axis and block order inside a brick and inside a chunk;
- the palette limit, given that `palette_len` is only 8 bits;
- the chunk-entry bit layout and the exact chunk AADF definition;
- the shape and filter types for edits;
- what `EditReport` carries;
- the LOD tie rule.

Agents working in parallel need one written answer for each before they start.

## Options considered

For each item, the options were:

- (a) the source's text as written, where one exists;
- (b) the simplest exact (integer) rule that satisfies the source's intent;
- (c) leave it to the implementer.

(c) is rejected for anything another crate depends on. (b) is chosen where the sources are
silent. Each choice is stated with its reason below.

## Decision

### 1. Axes, units and keys

- The axes are right-handed with **y up**. W-TG's 4096 × 512 × 4096 voxels are x × y × z.
- `VOXEL = 0.025 m` (ADR 0005). World voxel coordinates are `IVec3` (i32).
- `BrickKey { lod: u8, x: i32, y: i32, z: i32 }` and `ChunkKey { lod: u8, x: i32, y: i32, z: i32 }`.
  This is 05's form; 01's `p >> 6` is its LOD-0 case.
  - At LOD k a voxel coordinate is `p_k = p_0 >> k`, an arithmetic shift, i.e. floor division.
  - The brick key is `p_k >> 3` and the chunk key is `p_k >> 6`.
  - `RegionKey` is `ChunkKey >> 2`, per axis, at the same LOD.
  - `lod` ranges 0..=15.
- **Morton order** (ADR 0002 §4) is defined so that a `BTreeMap` iterates in Morton order. Keys
  compare by `lod` first, then by a 96-bit interleave of the biased coordinates
  `u = (v as u32) ^ 0x8000_0000`, compared as `u128`.
  - Bit i of x goes to bit 3i, bit i of y to bit 3i + 1, and bit i of z to bit 3i + 2.
  - This orders negative coordinates before positive ones.
  - The comparison may be implemented without building the `u128` (most-significant differing
    bit), provided a test checks it against the `u128` definition.

### 2. Index order inside a brick and a chunk ("N2", ADR 0005 §2)

- For local coordinates (x, y, z) in 0..8, `n2(x, y, z) = block * 64 + x4 + 4 * z4 + 16 * y4`.
  - The 4³ block is `block = bx + 2 * bz + 4 * by`, with `bx = x >> 2` and `x4 = x & 3`, and the
    same for y and z.
  - The order within a block (x, then z, then y) is ADR 0005's. The block order uses the same
    axis order.
- The same mapping orders bricks inside a chunk (8³ bricks), for `nonempty_brick_mask`,
  `full_brick_mask`, `brick_ref` and the `BrickId` side array.
- `vx_core::bits::Bits512` documents a linear `x + 8y + 64z` layout. B8P never uses that layout
  implicitly. `vx-voxel` owns the N2 mapping and its inverse, and tests both exhaustively (512
  entries).

### 3. Brick payload (B8P, ADR 0005 §2)

- **Header** (u32, fields from the least significant bit up):
  - bits 0–7: `palette_len`;
  - bits 8–10: index-width code. 0, 1, 2, 3, 4 and 5 mean 0, 1, 2, 4, 8 and 16 bits; 6 and 7 are
    reserved. 01 §6.2 also lists "7 = none"; that is not used: a mixed brick with one material
    uses code 0 (no index words);
  - bit 11: `full`;
  - bit 12: `has_sdf` (reserved, always 0);
  - bits 13–31: reserved (0).
- **Palette.**
  - The palette holds the brick's distinct non-zero materials, **sorted ascending**, padded to
    4 bytes.
  - The index width is the smallest of {0, 1, 2, 4, 8} that addresses `palette_len` entries.
  - A brick with more than 255 distinct materials uses **raw mode**: code 5 (16 bits),
    `palette_len = 0`, no palette, and indices that are the `MaterialId`s themselves.
  - Every brick content, including 512 distinct materials, is representable losslessly.
- **Indices** are stored for occupied voxels in rank order (N2 order). Index j sits in word
  `j * w / 32`, at bit `(j * w) % 32` counted from the least significant bit. Widths divide 32, so
  no index straddles a word.
- **Canonical encoding.** Equal brick contents always encode to identical bytes. Hashes, dedup and
  golden tests rely on this.
- **Empty and full.**
  - An all-empty brick has no payload and is absent from `nonempty_brick_mask`.
  - A full brick with a single material is *uniform*: no payload, stored inline in `brick_ref`.
  - A full brick with several materials has `full = 1` and omits `occ`.
- **Alignment.** `occ` stays 4-byte aligned, as measured by 01 Table A. c-gpu L3's 8-byte
  alignment becomes a B-FMT-1 candidate variant, not the default.

### 4. Chunk node and chunk entry

- **Chunk node:** the layout is ADR 0005 §3.
  - `full_brick_mask` bit = the brick has all 512 voxels non-empty, whatever their materials.
  - `brick_ref` entries follow the rank order of `nonempty_brick_mask`.
  - A uniform `brick_ref` is `0x8000_0000 | material`. Otherwise the entry is the payload offset
    in 16-byte granules from `brick_ref_base`.
  - The CPU store may keep payloads in per-chunk vectors, but serialisation (the GPU and disk
    form) produces exactly this layout, and a round-trip test proves it.
- **Chunk entry (8 bytes, ADR 0019 L15)**, bits from the least significant bit up:
  - bits 0–1, kind: 0 = Empty, 1 = Uniform, 2 = Node, 3 = reserved;
  - Empty: bits 8–31 hold six 4-bit distances in the order +x, −x, +y, −y, +z, −z (nibble j at
    bit 8 + 4j);
  - Uniform: bits 16–31 hold the `MaterialId`;
  - Node: bits 32–63 hold the node index;
  - every other bit is 0.
- **World extent (M1).** The M1 `VoxelWorld` covers a fixed, chunk-aligned extent given at
  creation, with a dense table of chunk entries over it.
  - Coordinates outside the extent read as empty and are never traversed: rays stop at the extent
    boundary.
  - Unbounded, streamed and toroidal worlds belong to `vx-world` (M2). There, a chunk that is not
    resident counts as **non-empty** for distance purposes, which is the conservative choice.

### 5. Chunk-level AADF (O1 default B, ADR 0008)

- The definition is the one SYN §2.1's measurement used, so that B-AADF-1 reproduces it
  (`docs/research/prototypes/proto-synthesis/aadf_vs_masks/src/main.rs`, `aadf_build`, cap 15).
  - For an empty chunk c, start with the box [c, c].
  - Repeat rounds until no face can grow. In each round, try to grow each face by one chunk, in the
    order +x, −x, +y, −y, +z, −z.
  - A face grows only if all of the following hold: the new slab is entirely empty chunks; it stays
    inside the world extent; and the face's distance from c stays ≤ 15.
  - The six stored distances are the face offsets from c.
  - The box is greedy, not maximal, but it is always empty, which is the property traversal
    needs.
- A chunk is "empty" iff it has no non-empty voxel: its entry kind is Empty.
- **Upkeep.** After an edit, every Empty entry within ±15 chunks (per axis) of a chunk whose
  emptiness changed is recomputed in the same tick. A chunk's AADF depends only on that
  neighbourhood, so the result equals a full rebuild. A test checks this equality after random
  edit sequences.

### 6. `BrickId` and generation (ADR 0006 §1, ADR 0019 L14)

- `BrickId(u32)`, with `u32::MAX` reserved as invalid.
- Every non-empty brick, mixed or uniform, has an id in its chunk's side array.
- Ids are allocated lowest-free-first, so tests are reproducible. The order is still never
  simulation-visible.
- An edit that turns an empty brick non-empty allocates an id. An edit that empties a brick
  retires its id.
- Generations are `u16` in a dense array indexed by `BrickId`. They are **never reset**:
  - a newly allocated id gets `generation = old + 1` (wrapping);
  - any change to the brick's occupancy or materials adds 1.
  - So a (`BrickId`, generation) pair recurs only after 65,536 changes to one id. This is
    documented.
- In M1, retired ids are reusable at once. Holding reuse back while frames are in flight is
  allocator policy and comes with the GPU path (M3).

### 7. Edits (ADR 0010, 01 §6.12)

- **Shapes**, exact integer geometry (Class I):
  - `Sphere { center: I64Vec3, radius: i64 }` and `Capsule { a: I64Vec3, b: I64Vec3, radius: i64 }`,
    with coordinates and radius in Q8 fixed point (1/256 voxel);
  - `Box { min: IVec3, max: IVec3 }`, voxel bounds, min inclusive and max exclusive.
  - A voxel p is inside iff its centre `(p * 256 + 128)` is inside:
    - sphere: squared distance ≤ r², computed exactly in i128;
    - capsule: squared distance to the segment ≤ r², compared exactly by multiplying through by
      |b − a|².
  - Size limit: a shape's radius and its extent on each axis are at most 2²⁰ voxels (26 km). This
    is validated when the op is created.
    - The exact tests compute in coordinates relative to the shape's anchor (`center` or `a`).
    - With that limit, only voxels inside the shape's AABB are tested, so |p − a| ≤ 2²¹ voxels
      (2²⁹ in Q8) per axis. The capsule's largest products, |p − a|²·|b − a|² and the squared dot
      product, then stay below 2¹¹⁸ and fit in i128.
    - Tests cover the limits.
  - Other shapes (OBB, cylinder, SDF programs) need an amendment.
- **`MatFilter`**: `Any`, `Only(set)` or `Except(set)`, where a set is a sorted, deduplicated
  `Vec<MaterialId>`.
  - `Carve { shape, filter }` empties every non-empty voxel inside the shape whose material passes
    the filter.
  - `Fill { shape, mat, replace }` sets to `mat` every voxel inside the shape whose current
    material (0 included) passes `replace`. `mat` must be non-zero; this is validated.
- **`ExtractFragment` and `BakeFragment`** depend on the fragment representation (ADR 0015, M4).
  They are added by an amendment in M4. `EditOp` is `#[non_exhaustive]`, and STATUS.md lists them
  as not implemented.
- **Application.**
  - `vx-voxel` provides the per-chunk primitive: apply one op to one chunk. It also provides the
    op's AABB, its touched chunks in Morton order, and a deterministic work estimate (bricks
    touched, from the AABB, before execution).
  - A whole op is the primitive over its chunks in Morton order.
  - A batch is its ops in sequence order.
  - Admission and slicing over ticks belong to `vx-world` (M2).
  - The result is independent of chunk iteration order and of thread count (01 §6.6).

### 8. Reports

- **`EditReport`** is simulation-facing and carries no `BrickId` or generation (ADR 0006 §1:
  simulation never sees allocation order):
  - `tick`;
  - per-material `removed` and `added` voxel counts, as a sorted `Vec<(MaterialId, u64)>`;
  - `changed: Vec<ChangedBrick { key: BrickKey, block_mask: u8 }>`, Morton-sorted. `block_mask`
    has one bit per N2 4³ block containing a changed voxel;
  - `exposure_changed: Vec<BrickKey>`, Morton-sorted. These are face-neighbour bricks that are not
    in `changed` and that share a face with a changed brick across which some voxel changed
    occupancy.
  - BCG nodes are derived from `changed` by `vx-struct` (M4). This amends ADR 0010 §1's wording.
- **`PresentationDelta`** is presentation-only and consumed by `vx-epoch`. It carries the same
  bricks with `BrickId`, the new generation and `block_mask`; retired ids; and `exposure_changed`
  with ids. This moves the generations of ADR 0006 §3 out of `EditReport`.
- `content_hash()` hashes the world: chunks in Morton order, canonical bytes, `vx_core`'s
  XXH64-based `StableHasher`. Replay hash lanes and reference comparisons use it.

### 9. LOD rule (ADR 0005 §4)

- A parent voxel is occupied iff at least 2 of its 8 children are non-empty.
- Its material is the most frequent material among the non-empty children. **A tie goes to the
  smallest `MaterialId`.** This tie rule is new: 01 does not give one.

### 10. Queries

- `VoxelQuery` provides `material(p)`, `brick(key) -> BrickView` (Empty, Uniform or Mixed) and
  `overlap(aabb, filter) -> OverlapSummary` (exact per-material counts).
- Ray casting is provided by `vx-raycast` over a `&VoxelWorld`. It is not a `VoxelQuery` method,
  so that `vx-voxel` stays free of traversal code.

### 11. `vx-raycast` exactness (ADR 0002 §5, ADR 0008, ADR 0011 §3)

- **Arithmetic.**
  - Traversal arithmetic is f32 in a fixed operation order, with no `mul_add`.
  - Reciprocals are guarded: a direction component with |d| < 1e-8 becomes ±1e-8, keeping its sign
    (c-eng E4's guard).
  - No infinities, NaNs or subnormals. Finiteness is asserted under `debug_assertions`.
- **Reference.**
  - T1, the plain brick-then-voxel DDA, computes each boundary crossing directly as
    `(boundary − origin) * inv_dir`, not incrementally.
  - It has a fixed tie order: x, then y, then z.
- **Acceleration.**
  - An accelerated mode re-enters the voxel sequence after a skip using the same predicates, so
    it reproduces T1's hits **bit for bit**: voxel, face and t.
  - The M1 gate is 0 hit mismatches against T1 (SYN §6 M1 gate 2).
  - T1 itself is checked against an f64 tie-aware oracle. Mismatches are allowed only at oracle
    ties.
- **Modes for B-AADF-1.**
  - Masks + chunk AADF (default B).
  - Masks + chunk Chebyshev.
  - 02's sector (32³, 6 × 5 bits, cap 31) plus brick (cap 3) AADF with a cell mask (A, built on
    the side for the experiment).
  - T1.
  - Step counters per mode.
- **Scope of M1 traversal.** A single LOD over the M1 world extent. Clipmap-ring traversal
  (ADR 0007 §1) comes with `vx-world` residency (M2) and the GPU path (M3). W-TG-L, which needs
  rings, is deferred until then and stated in STATUS.md.

## Consequences

**Positive**

- Every M1 crate can be written in parallel against one written contract.
- Edits are integer-exact, so the 10⁶-op reference comparison (M1 gate 1) is a bit-exact check.

**Negative**

- Raw mode (> 255 materials in one brick) costs 16 bits per voxel. Such bricks should be rare;
  B-REP-1 reports how often they occur.
- Generations never reset, so the history-validity key can recur after 65,536 changes to one id.
- The EditOp set is smaller than 01 §6.12's until M4.

**Follow-ups**

- B-REP-1, B-FMT-1, B-AADF-1 and B-ID-1 records (M1 gates 3, 4).
- B-FMT-1 and B-AADF-1 record bytes and steps in M1. Their decisions also need B-ISA instruction
  counts, so they are completed in M3.
- The M4 amendment adds `ExtractFragment` and `BakeFragment`.

## Verification

- `vx-voxel`:
  - exhaustive N2 tests;
  - codec round trips over random bricks, including 1, 2, 255, 256 and 512 distinct materials;
  - canonical-bytes tests;
  - Morton order against the `u128` definition;
  - 0 mismatches against a dense reference over 10⁶ random `EditOp`s (gate 1);
  - incremental AADF equal to a full rebuild;
  - `EditReport` and `PresentationDelta` checked against reference diffs.
- `vx-raycast`: 0 hit mismatches against T1 on 2²⁰ rays per view on W-TG, W-RUB and W-CITY
  (gate 2), and T1 against the f64 oracle (ties only).
- An independent reviewer checks each crate against this ADR (AGENTS.md rule 8).

## Supersedes / Related

- Amends ADR 0006 §3 (generations move to `PresentationDelta`) and ADR 0010 §1 (BCG nodes are
  derived in `vx-struct`).
- Related: 0002, 0005, 0006, 0007, 0008, 0010, 0019 (L14, L15).
