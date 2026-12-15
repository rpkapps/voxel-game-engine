# ADR 0020: M1 voxel contract details

- **Status:** Proposed. It is in force for the M1 implementation. Until the M1 freeze (SYN §6 M1
  gate 5) it may be revised in place, and every revision is listed under "Revision history". At
  the freeze it becomes Accepted, and later changes need a superseding ADR (AGENTS.md rule 5).
  §12's window shape is in force now: it corrects ADR 0019 L5 (see "Supersedes / Related").
- **Date:** 2026-12-15 (revision 2)
- **Decides:** the open details of the M1 contract crates `vx-voxel` and `vx-raycast`, and of
  `vx-lod`'s types (§12):
  - the TODOs left by ADRs 0005, 0006, 0007, 0008 and 0010 and by ARCHITECTURE §5.1, §5.2, §6.2
    and §6.3;
  - ADR 0019 L14 and L15 in concrete form.
  - It does **not** decide the `vx-epoch` record and its retention. ADR 0021 does that before
    `vx-epoch` is implemented, and M1 gate 5 waits for both.

## Context

M1 builds the voxel contract and the CPU twin of traversal (SYN §6). The accepted ADRs fix the
format (0005), identity and epochs (0006), LOD and focus points (0007), traversal (0008) and edit
admission (0010). They leave details open that parallel implementers would resolve differently:
keys, orders, bit layouts, the chunk-level distance field, ids for uniform chunks, edit
semantics, the hash, and the exact traversal rule.

Revision 1 of this ADR was reviewed independently. The review found 18 problems:

- **High:**
  - uniform chunks had no ids;
  - the hash covered allocation state;
  - the traversal re-entry rule was not written down.
- **Medium:** the order of AADF growth inside a round, the id allocation order, edit-count
  semantics, node byte layout, op bounds, the reciprocal guard sign, the ray frame, the scope of
  the ADR, and gaps in the M1 gate coverage.
- **Low:** six smaller items.

Three of the claims it measured matter here:

- The obvious re-entry codes mismatch the reference: floor(o + d·t*) and counting crossings with
  t ≤ t* gave 7,904 and 7,823 mismatches on 30,000 adversarial skips. The lexicographic counting
  rule of §11 gave 0. The reviewer's throwaway f32 experiment is not in the repository; §11's
  tests re-establish the result.
- On a 24 × 8 × 24 test grid (4% occupied, cap 15), testing all six faces against the box from
  the start of a round gave different boxes for 3,124 of 4,398 empty cells than sequential growth
  did, and every one of those 3,124 boxes contained occupied cells.
- The i128 and Morton claims of revision 1 hold.

Revision 2 resolves all 18 problems.

## Options considered

For each item, the options were:

- (a) the source's text as written, where one exists;
- (b) the simplest exact (integer) rule that satisfies the source's intent;
- (c) leave it to the implementer.

(c) is rejected for anything another crate depends on, for anything hashed, and for anything the
GPU kernel must reproduce. (b) is chosen where the sources are silent. For uniform-chunk ids
(§6) three options were weighed:

1. a block of 512 consecutive ids;
2. never use uniform chunks;
3. no ids inside uniform chunks.

Option 1 is chosen. Option 2 costs about 4 KB per solid chunk. Option 3 needs a second identity
scheme in the visibility buffer and history, which would amend ADR 0006.

## Decision

### 1. Axes, units, keys and orders

- **Axes and units.** The axes are right-handed with **y up**. W-TG's 4096 × 512 × 4096 voxels are
  x × y × z.
  - `VOXEL = 0.025 m` (ADR 0005). World voxel coordinates are `IVec3` (i32).
- **Keys.** `BrickKey { lod: u8, x: i32, y: i32, z: i32 }` and
  `ChunkKey { lod: u8, x: i32, y: i32, z: i32 }`. This is 05's form; 01's `p >> 6` is its LOD-0
  case.
  - At LOD k a voxel coordinate is `p_k = p_0 >> k`, an arithmetic shift, i.e. floor division.
  - The brick key is `p_k >> 3` and the chunk key is `p_k >> 6`.
  - `RegionKey` is `ChunkKey >> 2`, per axis, at the same LOD.
  - `lod` ranges 0..=15.
- **Morton order** (ADR 0002 §4) of keys. Keys compare by `lod` first, then by the 96-bit
  interleave of `u = (v as u32) ^ 0x8000_0000`, compared as `u128`.
  - Bit i of x goes to bit 3i, y to bit 3i + 1, z to bit 3i + 2.
  - The comparison may be implemented without building the `u128`, provided a test checks it
    against the `u128` definition on random, edge and extreme keys.
  - `vx_core::morton::encode3_i32` (21 bits per axis, wraps beyond ±2²⁰) **must not** be used for
    keys.
- **N2 is not Morton order** (§2). Iterating a chunk's masks yields N2 rank order. Every
  simulation-visible list of bricks or chunks (reports, deltas, loops) is sorted by key in
  Morton order.

### 2. Index order inside a brick and a chunk ("N2", ADR 0005 §2)

- For local coordinates (x, y, z) in 0..8, `n2(x, y, z) = block * 64 + x4 + 4 * z4 + 16 * y4`.
  - The 4³ block is `block = bx + 2 * bz + 4 * by`, with `bx = x >> 2` and `x4 = x & 3`, and the
    same for y and z.
  - Within a block the order is x, then z, then y (ADR 0005). The block order uses the same axis
    order.
- The same mapping orders bricks inside a chunk: `nonempty_brick_mask`, `full_brick_mask`,
  `brick_ref` and the `BrickId` side array.
- `vx_core::bits::Bits512` documents a linear `x + 8y + 64z` layout. B8P never uses that layout
  implicitly. `vx-voxel` owns the N2 mapping and its inverse, and tests both exhaustively.

### 3. Brick payload (B8P, ADR 0005 §2)

- **Header** (u32), fields from the least significant bit up:
  - bits 0–7: `palette_len`;
  - bits 8–10: index-width code. 0, 1, 2, 3, 4 and 5 mean 0, 1, 2, 4, 8 and 16 bits; 6 and 7 are
    invalid. 01 §6.2 also lists "7 = none"; that is not used: a mixed brick with one material uses
    code 0;
  - bit 11: `full`;
  - bit 12: `has_sdf` (reserved, 0);
  - bits 13–31: reserved (0).
- **Palette.**
  - The palette holds the brick's distinct non-zero materials, **sorted ascending**.
  - The index width is the smallest of {0, 1, 2, 4, 8} bits that addresses `palette_len`
    entries.
  - A brick with more than 255 distinct materials uses **raw mode**: code 5, `palette_len = 0`, no
    palette, and indices that are the `MaterialId`s themselves.
  - Every brick content, including 512 distinct materials, is representable.
- **Layout.** `header`, then `occ: [u64; 8]` if not `full`, then the palette as `u16`s padded with
  zero to a 4-byte boundary, then the index words.
  - Index j sits in word `j * w / 32`, at bit `(j * w) % 32` counted from the least significant
    bit. There is one index per occupied voxel, in rank (N2) order.
  - All padding, unused bits of the last index word and reserved fields are 0.
- **Validation.** Decoders reject:
  - codes 6 and 7;
  - non-zero reserved bits, or `has_sdf = 1`;
  - `palette_len = 0` with a code other than 5;
  - code 5 with a non-zero `palette_len`, or with at most 255 distinct materials;
  - an index pointing past the palette;
  - a palette that is not strictly ascending, or that contains 0;
  - a width larger than needed;
  - a `full` brick with an empty voxel;
  - wrong lengths.
- **Canonical encoding.** Equal brick contents encode to identical bytes.
- **Empty, uniform and full.**
  - An all-empty brick has no payload.
  - A full single-material brick is *uniform*: no payload, stored inline in `brick_ref`.
  - A full brick with several materials has `full = 1` and no `occ`.
- **Alignment.** `occ` stays 4-byte aligned, as 01 Table A measured. 8-byte alignment (c-gpu L3) is
  a B-FMT-1 candidate.

### 4. Chunk node, chunk entry, chunk blob

- **Chunk entry (8 bytes, ADR 0019 L15)**, bits from the least significant bit up:
  - bits 0–1, kind: 0 = Empty, 1 = Uniform, 2 = Node, 3 = **reserved for "not resident"** (M2).
    In M1 kind 3 never occurs; traversal treats it as an opaque stop. M2 defines the result it
    returns.
  - Empty: bits 8–31 hold six 4-bit distances, +x, −x, +y, −y, +z, −z (nibble j at bit 8 + 4j)
    (§5).
  - Uniform: bits 16–31 hold the `MaterialId`; bits 32–63 hold `BrickId` base B. The chunk's brick
    at N2 index i has id B + i (§6).
  - Node: bits 32–63 hold the node reference. In M1's CPU store this is an index into its node
    table. In the GPU pool and on disk it is the granule offset of the chunk blob, defined by
    `vx-world` (M2) and `vx-gpu` (M3).
  - All other bits are reserved and 0. M2 may assign meaning to reserved bits (for example a
    toroidal validity tag, 01 §6.4) only by revising or superseding this ADR.
- **Chunk blob** (serialised node, the GPU and disk form; little-endian; 16-byte granules):
  1. Header, 16 bytes:
     - u32 `word0`: bits 0–3 `lod`, bits 4–31 reserved 0;
     - u32 `brick_ref_base`: 0 in a standalone blob; in a pool, the blob's granule offset;
     - u32 `edit_version`;
     - u32 reserved 0.
  2. `nonempty_brick_mask: [u64; 8]`, then `full_brick_mask: [u64; 8]`.
     - A bit in `full_brick_mask` means the brick has all 512 voxels non-empty, whatever their
       materials.
  3. `brick_ref: [u32; P]`, where P = popcount of `nonempty_brick_mask`, in N2 rank order.
     - Uniform brick: `0x8000_0000 | material`.
     - Otherwise: the payload's granule offset from the blob start, plus `brick_ref_base`.
  4. `brick_id: [u32; P]`, the side array (ADR 0019 L14), in the same order.
  5. Zero padding to 16 bytes, then the payloads in N2 rank order, each zero-padded to 16 bytes.
  - `edit_version` starts at 0 and increments once per apply that changes the chunk, wrapping. It
    is not part of `content_hash`.
  - ADR 0005's `uniform_mat` field in the node is dropped: uniform chunks are entries.
- **Representation rules.** Representation is canonical *at build*; after edits it depends on
  history. `content_hash` (§8) is defined so that the two representations hash alike.
  - The world builder, which builds from content (generation, fixtures), makes an all-empty
    chunk Empty, a chunk that is all non-empty in one material Uniform, and anything else a Node.
  - Edits convert Uniform to Node when anything in the chunk changes. Bricks keep ids B + i.
  - A Node whose last non-empty brick empties becomes Empty, in the same apply.
  - Edits never turn a Node into Uniform.
- **World extent (M1).**
  - The M1 `VoxelWorld` lives in `vx-voxel`. It covers a fixed, chunk-aligned LOD-0 extent given at
    creation, with a dense table of chunk entries.
  - Voxels outside the extent read as empty, edits do not change them, and rays do not test them
    (§11).
  - `vx-world` (M2) builds its streamed, toroidal store on the same entry and blob layouts.
  - `vx-raycast` traverses a read-only view trait (entries, blobs, payloads), so it serves both
    stores.

### 5. Chunk-level AADF (O1 default B, ADR 0008)

- **Definition.** It is the one SYN §2.1's measurement used
  (`docs/research/prototypes/proto-synthesis/aadf_vs_masks/src/main.rs`, `aadf_build`, cap 15).
  - For an Empty chunk c, start with box [c, c].
  - Repeat rounds until a round grows nothing. In each round, try the faces **one at a time** in
    the order +x, −x, +y, −y, +z, −z.
  - Each face's one-chunk slab is taken from the box **as already grown earlier in the same
    round**.
  - A face grows iff its slab is all Empty chunks, lies inside the extent, and leaves the face's
    distance from c at ≤ 15.
  - The stored distances are the face offsets from c.
  - The box is greedy, not maximal, and always empty.
  - A golden test compares against a verbatim port of `aadf_build` on fixed grids.
- **Dependency.** A chunk's AADF depends only on chunks within ±15 of it on every axis.
- **Upkeep after an apply**, in the same apply; the result always equals a full rebuild, and a
  test checks this after random edit sequences:
  - A chunk that became **non-empty**: recompute exactly the Empty entries whose stored box
    contains it. Entries whose boxes do not contain it keep the same result, because their
    successful slab tests still succeed and their failed ones still fail.
  - A chunk that became **Empty**: recompute every Empty entry within ±15 of it, and the chunk
    itself.
- **Cost.** Slab emptiness tests use a summed-area table (3-D prefix counts) over chunk occupancy,
  or another O(1)-per-test method. The upkeep reports a work meter (slab tests, entries
  recomputed) through `vx-trace` (ADR 0010 §3: derived work is metered).

### 6. `BrickId` and generation (ADR 0006 §1, ADR 0019 L14)

- `BrickId(u32)`, with `u32::MAX` invalid.
- **Every non-empty brick has an id**, at every LOD:
  - in a Node, it is in the side array;
  - in a Uniform chunk, it is B + N2 index.
- **The world builder** allocates ids for chunks in Morton order, and within a Node for bricks in
  N2 rank order. A Uniform chunk takes the next 512 consecutive ids as its block. The builder
  runs on a fresh allocator, so its ids are a running counter.
- **Edits** allocate and retire in a sequential **commit pass** after all per-chunk work of the
  apply. The pass is independent of chunk order and thread count:
  1. Retire the ids of bricks that went from non-empty to empty, in Morton order of `BrickKey`.
  2. Allocate single ids, lowest free first, for bricks that went from empty to non-empty, in
     Morton order.
  - Retired ids are reusable within the same pass. Holding reuse back while frames are in
    flight is allocator policy and comes with M3.
- **Generations.** Generations are `u16` in a dense array indexed by id. Entries start at 0 and are
  **never reset**.
  - Allocation sets `generation = old + 1`, wrapping.
  - A brick that is non-empty before and after an apply, with **net different** content, gets +1
    once per apply.
  - A pair (id, generation) recurs only after 65,536 changes to one id. This is documented.

### 7. Edits (ADR 0010, 01 §6.12)

- **Shapes**, exact integer geometry (Class I):
  - `Sphere { center: I64Vec3, radius: i64 }` and `Capsule { a: I64Vec3, b: I64Vec3, radius: i64 }`,
    in Q8 fixed point (1/256 voxel);
  - `Box { min: IVec3, max: IVec3 }`, voxel bounds, min inclusive and max exclusive, with min < max
    per axis.
- **Membership.** A voxel p is inside iff its centre `q = 256p + 128` is:
  - sphere: `|q − c|² ≤ r²`;
  - capsule: with `u = q − a` and `w = b − a`:
    - if `u·w ≤ 0`: `|u|² ≤ r²`;
    - else if `u·w ≥ |w|²`: `|q − b|² ≤ r²`;
    - else: `|u|²·|w|² − (u·w)² ≤ r²·|w|²`;
  - all of it computed in i128.
- **Validation.** Done when an op is created:
  - `r ≥ 0`;
  - radius and per-axis extent at most 2²⁰ voxels;
  - the AABB fits in i32 voxels.
  - With these limits, |u|·|w| terms stay below 2¹¹⁸ (the review recomputed 2^117.2).
- **Voxel AABB** (inclusive), with `ceil_div` and `floor_div` as Euclidean-style integer division
  on i64:
  - sphere: `lo = ceil_div(c − r − 128, 256)`, `hi = floor_div(c + r − 128, 256)` per axis;
  - capsule: the same, over min(a, b) and max(a, b);
  - box: `[min, max − 1]`.
  - The AABB is then **clipped to the extent**.
- **Work estimate:** the number of bricks that intersect the clipped AABB, which is 0 when the
  clipped AABB is empty. A test compares it against a brute-force count.
- **`MatFilter`**: `Any`, `Only(set)` or `Except(set)`, where a set is a sorted, deduplicated
  `Vec<MaterialId>`.
  - `Carve { shape, filter }` empties every non-empty voxel inside the shape whose material passes
    the filter.
  - `Fill { shape, mat, replace }` sets to `mat` every voxel inside the shape whose current
    material (0 included) passes `replace`. `mat` must be non-zero.
- **`EditOp` is `#[non_exhaustive]`.** `ExtractFragment` and `BakeFragment` come with the
  fragment representation (ADR 0015, M4), by revising or superseding this ADR. STATUS.md lists
  them as not implemented.
- **Application.**
  - `vx-voxel` provides a per-chunk primitive (one op on one chunk), the op's AABB, its touched
    chunks in Morton order, and the work estimate.
  - An **apply** is one call with a batch of ops in sequence order. Each op runs over its chunks;
    then comes the commit pass (§6), then the AADF upkeep (§5).
  - Results are independent of chunk order and thread count. A test permutes the chunk order to
    check this.
  - Admission and slicing over ticks belong to `vx-world` (M2).

### 8. Reports and hash

- **Changed voxel:** a voxel whose material at the end of the apply differs from its material at
  the start. This is a net diff, so an op sequence that restores a voxel does not change it.
- **`EditReport`** is simulation-facing and carries no ids or generations. It contains:
  - `tick`;
  - `removed` and `added`: the per-material net counts. Removed counts the start materials of
    changed voxels, and added counts their end materials, with material 0 excluded from both.
    Each is a `Vec<(MaterialId, u64)>` sorted by material, with zero entries omitted;
  - `changed: Vec<ChangedBrick { key, block_mask: u8 }>`, Morton-sorted, listing bricks that
    contain a changed voxel. Bit b of `block_mask` is set iff N2 block b contains one;
  - `exposure_changed: Vec<BrickKey>`, Morton-sorted. It lists every brick that is non-empty at
    the end of the apply, lies inside the extent and is not in `changed`, if it is face-adjacent
    to a changed brick and the changed brick has a voxel that changed occupancy in the face layer
    next to it. This is the conservative rule.
  - BCG nodes are derived from `changed` by `vx-struct` (M4).
- **`PresentationDelta`** is presentation-only and opaque, with no public fields.
  - It holds the same changed bricks, each with its id, new generation and `block_mask`; the
    retired (key, id) pairs; the allocated ids; and `exposure_changed` with ids. Every list is
    Morton-sorted by key.
  - Its parts are reachable only through an accessor documented "for `vx-epoch` only". A
    crate-graph test (ADR 0003) checks that `vx-sim` does not call it.
- **`BrickView`** (§10) exposes no id, generation, offset or allocation data.
- **`content_hash()`** is the XXH64 `StableHasher` of `vx_core` over a logical stream. Different
  edit histories that reach the same content hash alike; a test checks this.
  - The stream visits every chunk that is not all-empty, in Morton order.
  - For each chunk it writes `lod` (u8), `x`, `y`, `z` (i32 LE), then the logical
    `nonempty_brick_mask` and `full_brick_mask`.
  - Then, for each non-empty brick in N2 rank order:
    - tag 1 and the `u16` material if the brick is uniform;
    - otherwise tag 2, a `u32` length and the canonical payload bytes.
  - A Uniform chunk hashes exactly like a Node of 512 uniform bricks of its material.
  - Offsets, `brick_ref_base`, `edit_version`, node references, ids, generations and AADF data are
    excluded.

### 9. LOD rule (ADR 0005 §4)

- A parent voxel is occupied iff at least 2 of its 8 children are non-empty.
- Its material is the most frequent material among the non-empty children; **a tie goes to the
  smallest `MaterialId`**. The tie rule is new; 01 gives none.

### 10. Queries

- `VoxelQuery` provides:
  - `material(p)`;
  - `brick(key) -> BrickView` (Empty, Uniform or Mixed: occupancy and material access only);
  - `overlap(aabb, filter) -> OverlapSummary`, with exact per-material counts.
- Ray casting is provided by `vx-raycast` (§11). It is not a `VoxelQuery` method (this amends
  ARCHITECTURE §5.1).

### 11. Traversal (`vx-raycast`; ADR 0002 §5, ADR 0008, ADR 0011 §3)

**Ray.** `Ray { cell: IVec3, frac: Vec3, dir: Vec3 }`:

- The origin is `cell + frac`.
- Each `frac` component is finite and in [0, 1). A subnormal is flushed to +0.0.
- Each `dir` component is finite, with |d| ≤ 1. It need not be normalised.
- `t` is the ray parameter: point = origin + t·dir, in voxels. With a unit `dir`, t is a
  distance in voxels.
- A query is `cast(ray, t_max)`, where `t_max` is a non-negative f32 and may be +∞.
- `cell` lies within 2²³ voxels of the extent on every axis. M1 extents are at most 2¹⁵ voxels
  per axis, so every `n − cell` a query evaluates is below 2²⁴ in magnitude and converts to f32
  exactly. A ray that breaks this precondition is rejected, not traced.

**Arithmetic** (f32, normative, no `mul_add`, no other operation order):

```
guard(d)       = if !(d.abs() >= 1e-8) { if d >= 0.0 { 1e-8 } else { -1e-8 } } else { d }
inv[a]         = 1.0 / guard(dir[a])
step[a]        = if guard(dir[a]) > 0.0 { +1 } else { -1 }
cross(a, n)    = (((n - cell[a]) as f32) - frac[a]) * inv[a]   // n - cell[a] exact in i64
bound(a, v)    = if step[a] > 0 { v + 1 } else { v }           // boundary leaving voxel coord v
argmin(tx,ty,tz) = if tx <= ty && tx <= tz { X } else if ty <= tz { Y } else { Z }
```

- −0.0 maps to +1e-8, as in c-eng E4's `select(-1e-8, 1e-8, d >= 0.0)`.
- `cross(a, n)` is monotone non-decreasing in n for either sign of `inv[a]` [review, revision 1].

**Canonical sequence** (the reference, mode **V**):

- Start at voxel `v = cell`, with `t_entry = 0.0` and `face = NONE`. Then repeat:
  1. If `v` is inside the extent and `t_entry ≤ t_max` and `material(v) ≠ 0`, return
     `Hit { voxel: v, face, t: canon(t_entry) }`.
  2. Otherwise compute `a = argmin(cross(X, bound(X, v.x)), cross(Y, …), cross(Z, …))`.
  3. Set `t_entry = cross(a, bound(a, v[a]))`, `v[a] += step[a]` and
     `face = 2a + (step[a] < 0 ? 1 : 0)`.
- The ray returns `Miss` as soon as `t_entry > t_max`, or `v` is outside the extent on some axis
  and stepping away from it on that axis.
- `canon(t)` maps −0.0 to +0.0. `face` names the face through which the ray entered the hit
  voxel. `NONE = 0xFF` marks a hit in the start voxel.
- There are no step caps and no epsilons. The voxel is never chosen through `origin + dir·t`.
- So the canonical sequence is the merge of per-axis crossing events in lexicographic
  `(t, axis)` order, with X < Y < Z.

**Skips** (every accelerated mode). When the current voxel `v` lies in a box `[L, H]` known to be
empty:

1. For each axis a, the exit boundary is `n_a = H[a] + 1` if `step[a] > 0`, else `L[a]`.
2. `(t*, a*)` = `argmin` over `cross(a, n_a)`.
3. The new voxel is `v[a*] = n_a* + (step[a*] < 0 ? −1 : 0)`.
4. For every other axis b, `v[b]` = the start voxel on b, moved by `step[b]` once for every
   b-boundary whose event `(cross(b, n), b)` sorts **lexicographically before** `(t*, a*)`. A
   floor estimate is corrected with `cross` itself. Neither floor(o + d·t*) nor a count of
   t ≤ t* may be used: the review measured both against the canonical sequence and both
   mismatch.
5. Set `t_entry = t*` and `face = 2a* + (step[a*] < 0)`.

**Entry into the extent.** For an origin outside the extent, the first tested voxel is the
canonical sequence's first voxel inside the extent. An implementation may compute it with the
same lexicographic counting (entering events), and must match mode V.

**Hit record.** `VoxelHit { voxel: IVec3, face: u8, t: f32 }`. Rays take no material filter in M1:
every non-empty voxel stops them.

**Modes.** All of the following must equal mode V **exactly**: voxel, face, and t compared after
`canon`.

| Mode | Acceleration |
|---|---|
| V | the canonical sequence itself (reference) |
| T1 | brick DDA: empty bricks skipped as 8³ boxes |
| B | masks + chunk AADF (default) |
| C | masks + chunk Chebyshev cube |
| A | 02's sector (32³, 6 × 5 bits, cap 31) and brick (cap 3) AADF plus a cell mask, built on the side for B-AADF-1 |

- Each mode counts steps, following the prototype's counting convention, which `vx-raycast`'s
  README documents.
- **Mode V against an f64 oracle:** the oracle computes the exact crossing order in f64. It
  accepts either order where two crossings are within an ulp-scaled ε of each other (c-eng E4).
  Mismatches are allowed only at such oracle ties.
- **Scope:** a single LOD over the M1 extent. Clipmap-ring traversal (ADR 0007 §1) comes with M2
  and M3.

### 12. `vx-lod` types (ADR 0007)

- **`LodPolicy`:**
  - `internal_res: (u32, u32)`, `vfov: f32` (radians), and `q: f32`, the pixels per voxel at
    hand-off;
  - `window_shape` (Full | Annular) and `hysteresis_chunks: u32`.
  - These are presentation parameters, so floats are allowed.
  - Hand-off distance uses 01/05's convention: `θ = vfov / res_y` and `d_k = s_k / (q·θ)`, with
    `s_k = 0.025·2ᵏ m`.
  - vfov 60°, res_y 1440 and q = 2 / 1 / 0.5 give d₀ = 17.2 / 34.4 / 68.8 m (ADR 0007).
  - Tier presets are provisional until the M8 ADR.
- **Rings.** Ring k uses LOD-k chunk coordinates.
  - Rings are nested: the region of ring k + 1 covers the region of ring k.
  - Ring k reaches at least `d_{k+1}`.
  - Toroidal slot = Euclidean remainder of the chunk coordinate by the ring size per axis.
  - A ring's centre moves only when the focus position is more than `hysteresis_chunks` away
    from it.
  - Entering and leaving sets are computed as O(Δ) slabs, and a test checks them against a naive
    set difference.
  - A level is never requested before its parent.
  - `vx-lod`'s README documents the exact extents.
- **Focus points:** `FocusPoint { id: u64, pos: IVec3 }`, kept sorted by id. Distances are exact
  squared i64.
- **Simulation window** (ADR 0007 §4, ADR 0019 L5):
  - `SimWindow { shape: Square | Circle, half_width_vox: u32 }`;
  - the default profile uses **Square, side 96 m**: half-width 48 m = 1,920 voxels around each
    focus point. 05 §4.6 uses 96 m as the side of a square: 96² m² × 1,600 columns/m² gives its
    140–250 MB.
  - Membership tests are exact. The chunks of the union of windows are enumerated in Morton
    order (§1).

## Consequences

**Positive**

- Parallel M1 implementers share one contract, so hashes and bytes cannot diverge.
- Exact traversal equality across modes is achievable by construction. The GPU kernel (M3) gets
  a written rule instead of a prototype to imitate.
- Edits are integer-exact; the 10⁶-op reference comparison is bit-exact.

**Negative**

- Interior bricks of uniform chunks consume ids and generation entries: 512 ids and 1 KiB of
  generations per uniform chunk. The total for W-TG is not measured; B-ID-1 measures it. An "ids
  only for exposed bricks" policy would need a new ADR; B-ID-1 and M2 memory data decide whether
  to pursue it.
- Raw-mode bricks cost 16 bits per voxel. B-REP-1 reports how often they occur.
- Representation after edits depends on history; only the logical hash is canonical.
- Generations recur after 65,536 changes to one id.

**Follow-ups**

- ADR 0021, the `vx-epoch` record and retention, before `vx-epoch` is implemented (M1 gate 5).
- Fixtures (M1 variants, declared here):
  - **W-TG** as in SYN §3.1.
  - **W-RUB-M1:** W-TG plus the 10 m-radius, 3 m-tall pile of SYN §2.1's prototype, without the
    DS4 debris, which needs M4.
  - **W-CITY:** report 03's test building on an 8 × 8 grid.
  - **W-TG-L at LOD 0 only:** 256 × 16 × 256 chunks, about 1.3 GB [EST review].
  - **W-LIT:** at least one openly licensed interior scene, voxelised at 2.5 cm, with its licence
    recorded.
- Records:
  - **B-REP-1** and **B-REP-LIT** (gate 3).
  - **B-FMT-1** (gate 3): bytes and steps in M1; B-ISA completes it in M3.
  - **B-AADF-1** (gate 4): steps and eff lane-steps on W-TG, W-RUB-M1, W-CITY and W-TG-L. It uses
    the prototype's 4 views plus ADR 0002 §5's adversarial set, at 960 × 544 rays. It includes
    DS5 repair cost: B's upkeep work meter and core-ms, and A's exact SAT repair.
  - **B-ID-1**.
- **Gate 2:** 1024 × 1024 = 2²⁰ rays per view, every mode against mode V.
- ARCHITECTURE.md §5.1, §5.2 and §6.3 are updated to this ADR when M1 freezes.

## Verification

- **`vx-voxel`:**
  - exhaustive N2 tests;
  - Morton order against `u128`;
  - codec round trips with 1, 2, 3, 15, 16, 17, 255, 256 and 512 distinct materials;
  - decoder rejection tests;
  - canonical bytes;
  - blob round trip;
  - the AADF golden test against a port of `aadf_build`;
  - incremental AADF equal to a full rebuild;
  - commit-pass ids invariant under chunk-order permutation;
  - **0 mismatches against a dense reference over 10⁶ random ops (gate 1)**, comparing content,
    `EditReport`, `PresentationDelta` and the logical hash;
  - history-independence of `content_hash`.
- **`vx-raycast`:**
  - every mode equal to mode V on 2²⁰ rays per view on every fixture, plus the adversarial
    set: integer and half-integer origins, axis-aligned and 45° directions, −0.0 components,
    origins on boundaries, and origins outside the extent;
  - mode V against the f64 oracle, with mismatches only at ties.
- **`vx-lod`:** hand-off values, ring nesting and coverage, toroidal addressing, O(Δ) deltas
  against a naive difference, hysteresis, and window membership.
- An independent reviewer checks each crate against this ADR (AGENTS.md rule 8).

## Supersedes / Related

Amendments made by this ADR. They take effect at the M1 freeze, except the window shape, which is
in force now:

| Amended | Change |
|---|---|
| ADR 0005 §2 | header code 7 "none" becomes invalid; padding and validation are defined |
| ADR 0005 §3 | node `uniform_mat` dropped; node header bits, blob layout and the `BrickId` side array defined |
| ADR 0006 §1 | ids are also retired when a brick empties; uniform chunks hold an id block |
| ADR 0006 §3 | generations move from `EditReport` to `PresentationDelta` |
| ADR 0008 | the chunk-entry encoding and AADF definition are fixed; M1 adds mode V and the skip rule |
| ADR 0010 §1 | M1's op set has no fragment variants; BCG nodes are derived in `vx-struct`; counts are net |
| ADR 0007 §4, ADR 0019 L5 | the default window is a square of side 96 m (±48 m), not a 96 m radius; in force now |
| ARCHITECTURE §5.1 | `raycast` leaves `VoxelQuery`; the M1 `VoxelWorld` lives in `vx-voxel` |

Related: 0002, 0003, 0019 (L14, L15), 0021 (to come).

## Revision history

- **Revision 1 (2026-12-15).** First draft.
- **Revision 2 (2026-12-15).** Resolves the 18 findings of the independent review:
  - uniform-chunk id blocks and representation rules;
  - logical `content_hash`;
  - normative traversal arithmetic, the canonical sequence and the lexicographic skip rule;
  - sequential AADF growth, exact upkeep sets and a work meter;
  - commit-pass id allocation and net generations;
  - net report semantics and the conservative exposure rule;
  - byte-level blob layout, padding and validation;
  - exact AABBs, clipping and the work estimate;
  - the guard sign and −0.0;
  - the ray frame;
  - `vx-lod` types, with the window as a 96 m square;
  - fixture and record scope;
  - the declared amendments;
  - Morton pitfalls;
  - the hit record;
  - `PresentationDelta` encapsulation;
  - reserved kind 3.
