# ADR 0020: M1 voxel contract details

- **Status:** Proposed. It is in force for the M1 implementation. Until the M1 freeze (SYN §6 M1
  gate 5) it may be revised in place, and every revision is listed under "Revision history". At
  the freeze it becomes Accepted, and later changes need a superseding ADR (AGENTS.md rule 5).
  §12's window shape is in force now: it corrects ADR 0019 L5 (see "Supersedes / Related").
- **Date:** 2026-12-16 (revision 8)
- **Decides:** the open details of the M1 contract crates `vx-voxel` and `vx-raycast`, and of
  `vx-lod`'s types (§12):
  - the TODOs left by ADRs 0005, 0006, 0007, 0008 and 0010 and by ARCHITECTURE §5.1, §5.2, §6.2
    and §6.3;
  - ADR 0019 L14 and L15 in concrete form.
  - It does **not** decide the `vx-epoch` record and its retention: ADR 0021 does, and M1 gate 5
    waits for both.
  - It leaves open: ARCHITECTURE §5.1's acoustic LOD rule (ADR 0005, ADR 0016), `GpuDelta` (M3,
    ADR 0011), `FragmentSelection` (M4, ADR 0015; §7) and c-gpu L3's mask interleaving and
    hot/cold split (B-FMT-1; §3); §5.2's tier presets (M8 ADR; §12); §6.2's nav-repair due-tick
    rule and the unmeasured `Fill`, `ExtractFragment` and N3 costs (B-EDIT-2); §6.3's
    visibility-buffer bit packing (ADR 0011, M3); and ADR 0010's DE-7 K and `SimProfile` edit
    budget (B-EDIT-SLICE; admission and slicing belong to `vx-world`, M2, §7).
  - Amended by ADR 0021 §7.4: there is no `GpuDelta`; the renderer derives its GPU work from the
    transition it froze.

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

Revision 2 resolves all 18 problems. A second independent review of revision 2, in two lenses,
found 19 further problems (8 medium, 11 low, none high), each with replacement text, and
confirmed revision 2's traversal rule and AADF upkeep by experiment. Revision 3 resolves them.
Its verification found 14 more (4 medium, 10 low); revision 4 resolves those.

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
- **Validation.** A decoder accepts a payload **iff it is the canonical encoding of the content it
  decodes to**. A test decodes, re-encodes and compares bytes. In particular it rejects:
  - codes 6 and 7;
  - non-zero reserved bits, `has_sdf = 1`, non-zero palette padding, or non-zero bits after the
    last index;
  - `palette_len = 0` with a code other than 5;
  - code 5 with a non-zero `palette_len`, or with at most 255 distinct non-zero materials;
  - in codes 0–4, a code other than the smallest of {0, 1, 2, 4, 8} bits that addresses
    `palette_len` entries (narrower or wider);
  - a palette that is not strictly ascending, contains 0, or has an entry no index uses;
  - an index past the palette; in code 5, index 0 for an occupied voxel;
  - `full = 0` with `occ` all zero or all ones;
  - `full = 1` with one distinct material (that brick is inline uniform, §4);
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
     - u32 `brick_ref_base`: 0 in a serialised blob (standalone or on disk); in a pool, the
       blob's granule offset;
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
  - This contiguous N2 layout is required of serialised blobs (standalone and on disk). In a GPU
    pool, payloads written by per-brick copy-on-write (ADR 0006 §2) may lie outside the blob until
    repack; `brick_ref` is then the payload's absolute granule offset. Readers, including the
    `vx-raycast` view trait, resolve payloads through `brick_ref`, never by slicing the blob.
  - `edit_version` is 0 in a node written by the world builder. A chunk that is a Node at the
    start and at the end of an apply whose net diff touches it gets +1, wrapping, even if it was
    emptied and refilled within the apply. A Node that an apply creates (from Empty or Uniform)
    has `edit_version` 1. (ChunkKey, `edit_version`) is not unique
    across a Node → Empty → Node sequence, and consumers must not assume it is. It is not part of
    `content_hash`.
  - A blob decoder also rejects:
    - a `full_brick_mask` bit that does not equal "all 512 voxels non-empty", or that lies outside
      `nonempty_brick_mask`;
    - an inline `brick_ref` with material 0 or bits 16–30 set, or for a brick that is not full
      single-material; a payload `brick_ref` for a full single-material brick;
    - payload offsets that are not the contiguous, N2-ordered, 16-byte-aligned sequence above
      (serialised blobs);
    - non-zero header reserved bits or padding;
    - a `brick_id` equal to `u32::MAX`, or repeated;
    - a `nonempty_brick_mask` that is all zero (such a chunk is Empty);
    - in a serialised blob, a non-zero `brick_ref_base`, or any byte after the end of the last
      payload's granule (or of the `brick_id` array's padding when there is no payload).
  - ADR 0005's `uniform_mat` field in the node is dropped: uniform chunks are entries.
- **Representation rules.** Representation is canonical *at build*; after edits it depends on
  history. `content_hash` (§8) is defined so that the two representations hash alike.
  - The world builder, which builds from content (generation, fixtures), makes an all-empty
    chunk Empty, a chunk that is all non-empty in one material Uniform, and anything else a Node.
  - **Representation changes are decided once per apply**, after all its ops, from its net diff
    (§8's changed voxels) and the end content. A chunk that contains no changed voxel keeps its
    kind, its `edit_version`, and its Uniform or Node entry unchanged, even if ops changed and
    restored it within the apply (an Empty entry's AADF nibbles are still rewritten by §5's
    upkeep); an implementation that edited a scratch Node for it discards that Node. Otherwise:
    - a Uniform chunk becomes a Node, and its bricks keep ids B + i;
    - a Node (including one just converted from Uniform) with no non-empty brick at the end
      becomes Empty;
    - an Empty chunk becomes a Node whatever its content, and its bricks get single ids from the
      commit pass (§6).
  - Edits never turn a Node into Uniform, and **edits never create a Uniform entry**. Only the
    world builder writes Uniform entries.
- **World extent (M1).**
  - The M1 `VoxelWorld` lives in `vx-voxel`. It covers a fixed, chunk-aligned LOD-0 extent given at
    creation, with a dense table of chunk entries.
  - The extent is at most 2¹⁵ voxels (512 chunks) per axis; creation rejects anything larger.
    §11's exactness precondition depends on this limit.
  - **In M1, `VoxelWorld` stores LOD 0 only.** Every key it creates, reports, gives an id to or
    hashes has `lod = 0`, and `brick(key)` with `lod > 0` panics (§10). §9 is a pure function over
    8 children. Storing LOD > 0 bricks, their ids and their updates (ADR 0010 §3 derived work)
    comes with `vx-world` (M2), by revising or superseding this ADR.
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
  or another O(1)-per-test method. The apply result carries a work meter: slab tests, entries
  recomputed, and summed-area cells rebuilt or updated, if any. `vx-voxel` depends on `vx-core`
  only, so `vx-world` (M2) records the meter through `vx-trace` (ADR 0010 §3: derived work is
  metered).

### 6. `BrickId` and generation (ADR 0006 §1, ADR 0019 L14)

- `BrickId(u32)`, with `u32::MAX` invalid.
- **Every non-empty brick has an id** (at LOD 0 in M1, §4):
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
    flight is allocator policy and comes with M3. Amended by ADR 0021 §10.1: that hold-back is
    withdrawn; a hold-back, if any, is counted in ticks.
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
- **Membership is evaluated only for voxels inside the op's clipped AABB.** Every voxel outside
  the unclipped AABB is outside the shape (the AABB formulas below guarantee this), and voxels
  outside the extent are never changed (§4), so no other voxel can change. A reference
  implementation evaluates the same voxels.
- **Validation**, done in i128 when an op is created:
  - `0 ≤ r ≤ 2²⁸` (2²⁰ voxels in Q8);
  - capsule: `|b_i − a_i| ≤ 2²⁸` on each axis;
  - box: `max_i − min_i ≤ 2²⁰` on each axis;
  - the unclipped AABB fits in i32.
  - For voxels in the AABB, `|u_i| ≤ 2²⁹ + 256` and `|w_i| ≤ 2²⁸`, so `|u|²·|w|²` and `(u·w)²`
    stay below 2^117.2 and `r²·|w|²` below 2^113.6, far inside i128 [review revisions 1 and 2].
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
- **`PresentationDelta`** is presentation-only and opaque, with no public fields. It holds these
  lists, each Morton-sorted by key:
  - `changed`: every changed brick that is non-empty at the end of the apply, as (key, id,
    generation after the apply, `block_mask`);
  - `retired`: (key, id) for every brick non-empty at the start and empty at the end. These are
    not in `changed`;
  - `allocated`: (key, id) for every brick empty at the start and non-empty at the end. These are
    also in `changed`, with the generation set by the allocation;
  - `exposure_changed`: (key, id);
  - `changed_entries`: every `ChunkKey` whose **logical** entry differs between the start and the
    end of the apply: its kind changed, or it is Empty at both ends with different AADF nibbles
    (§5). A Uniform entry never changes in place. The node reference of a Node is store-internal
    and is not compared: a chunk that is a Node at both ends is never listed (its bricks are in
    `changed`, `retired` and `allocated`).
  - Its parts are reachable only through an accessor documented "for `vx-epoch` only". Rust
    visibility cannot restrict a `pub fn` to one crate, and a crate-graph test cannot see calls,
    so a **source-scan test** enforces it with an allow-list: it fails if any `.rs` file under
    `crates/` outside `crates/vx-voxel` and `crates/vx-epoch` names the accessor (the scanning
    test excludes its own file), so new crates are covered without editing the test. The test
    lives in `vx-voxel` until `vx-test` exists (M2).
  - Amended by ADR 0021 §5: `PresentationDelta` gains `apply_seq`; `vx-voxel` gains
    `LogicalEntry` and the trait `epoch_view::PresentationView`, which neither `vx-voxel`'s root
    nor `vx-epoch` re-exports and which the source scan also covers.
- **`BrickView`** (§10) exposes no id, generation, offset or allocation data.
- **`content_hash()`** is the XXH64 `StableHasher` of `vx_core`, seed 0 (`StableHasher::new()`),
  over a logical stream. Different
  edit histories that reach the same content hash alike; a test checks this.
  - The stream visits every chunk that is not all-empty, in Morton order.
  - For each chunk it writes `lod` as one byte, then `x`, `y`, `z` as i32 LE (13 bytes), then
    `nonempty_brick_mask` and `full_brick_mask` as 8 u64 LE words each (word i holds N2 indices
    64i..64i+63, index j at bit j mod 64).
  - Then, for each non-empty brick in N2 rank order:
    - the byte 0x01 and the material as u16 LE if the brick is uniform;
    - otherwise the byte 0x02, the payload length in bytes as u32 LE, and the §3 payload bytes
      without §4's granule padding.
  - Tags are single bytes, and nothing else is written. Bytes go through `StableHasher::write`
    as one stream (never `write_usize`). A golden test pins the digest of a fixed two-chunk
    world.
  - A Uniform chunk hashes exactly like a Node of 512 uniform bricks of its material.
  - Offsets, `brick_ref_base`, `edit_version`, node references, ids, generations and AADF data are
    excluded.

### 9. LOD rule (ADR 0005 §4)

- A parent voxel is occupied iff at least 2 of its 8 children are non-empty.
- Its material is the most frequent material among the non-empty children; **a tie goes to the
  smallest `MaterialId`**. The tie rule is new; 01 gives none.
- In M1 this is a pure function in `vx-voxel` over the 8 children, tested exhaustively over the
  2⁸ occupancy patterns with materials from {1, 2, 3} against a naive reference.

### 10. Queries

- `VoxelQuery` provides:
  - `material(p)`;
  - `brick(key) -> BrickView` (Empty, Uniform or Mixed: occupancy and material access only); in
    M1 it panics, in every build profile, on a key with `lod > 0` (§4);
  - `overlap(aabb: IAabb { min: IVec3, max: IVec3 }, filter) -> OverlapSummary { counts:
    Vec<(MaterialId, u64)> }`: `min` inclusive and `max` exclusive, as `Box`; per-material counts
    of non-empty voxels in the box whose material passes `filter`, sorted by material, zero
    entries omitted. Voxels outside the extent are empty. An `IAabb` with `min[a] ≥ max[a]` on
    some axis is empty and gives empty `counts`; `overlap` never fails.
- Ray casting is provided by `vx-raycast` (§11). It is not a `VoxelQuery` method (this amends
  ARCHITECTURE §5.1).

### 11. Traversal (`vx-raycast`; ADR 0002 §5, ADR 0008, ADR 0011 §3)

**Ray.** `Ray { cell: IVec3, frac: Vec3, dir: Vec3 }`:

- The origin is `cell + frac`.
- Each `frac` component is finite and in [0, 1). A subnormal is flushed to +0.0.
- Each `dir` component is finite, with |d| ≤ 1. It need not be normalised. A subnormal component
  is flushed to +0.0 after validation, like `frac`, so the guard maps it to +1e-8 both here and on a
  GPU that flushes subnormals (which may read a negative subnormal as −0.0; the guard maps that
  to +1e-8 too).
- `t` is the ray parameter: point = origin + t·dir, in voxels. With a unit `dir`, t is a
  distance in voxels.
- A query is `cast(ray, t_max)`, where `t_max` is a non-negative f32 and may be +∞. `t_max` is
  validated by value and never flushed [revision 6]: a positive subnormal `t_max` behaves exactly
  like 0, because no `t_entry` is subnormal (`(n − cell) − frac` is 0 or at least 2⁻¹²⁶ in
  magnitude after the flush, and |inv| ≥ 1); a negative subnormal is rejected as < 0.
- `cell[a]` lies in [lo[a] − 2²³, hi[a] + 2²³] on every axis, with [lo, hi] the extent's
  inclusive voxel range. M1 extents are at most 2¹⁵ voxels
  per axis (§4), so every `n − cell` a query evaluates (with the clamp in Skips step 4) is at
  most 2²³ + 2¹⁵ + 1 < 2²⁴ in magnitude and converts to f32 exactly.
- `cast` validates the fields as given, by value (−0.0 counts as 0), before any flush. It
  returns an error, never a traced result, when some `frac` component is not finite, < 0 (a
  negative subnormal included) or ≥ 1; some `dir` component is not finite or has |d| > 1;
  `t_max` is NaN or < 0 (−0.0 is accepted as 0); or some `cell[a]` lies outside
  [lo[a] − 2²³, hi[a] + 2²³]. `frac = 1.0` is not normalised. Only after validation are
  subnormal `frac` and `dir` components flushed to +0.0.
- The checks run in this order, and the first that fails decides the `CastError` variant
  [revision 6]: `frac` x, y, z (each: not finite, < 0, ≥ 1); `dir` x, y, z (each: not finite,
  |d| > 1); `t_max` (NaN, < 0); `cell` x, y, z.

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
- `cross(a, n)` is monotone non-decreasing **along the ray**: in k for
  `n = bound(a, cell[a] + step[a]·k)`, k = 0, 1, 2, … (non-decreasing in n when step > 0,
  non-increasing in n when step < 0). It is not strict: at |n − cell| ≥ 2²³ consecutive
  crossings can be equal, and the merge then takes them in boundary order. Code must not assume
  strictly increasing t on one axis [review, revision 2].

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
   mismatch. Counting on axis b stops at the first b-boundary that leaves the extent; a count
   that reaches it means the ray has left the extent moving away, which is a Miss, as in mode V.
5. Set `t_entry = t*` and `face = 2a* + (step[a*] < 0)`.

**Entry into the extent.** For an origin outside the extent, the first tested voxel is the
canonical sequence's first voxel inside the extent. An implementation may compute it with the
same lexicographic counting (entering events), clamped as in Skips step 4, and must match
mode V.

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
- **Mode V against an f64 oracle** (c-eng E4, whose f64 trace applies the same guard). The
  oracle traces the **guarded** ray:
  - `frac` and `dir` as `cast` holds them after validation and flushing; `g[a] = guard(dir[a])`
    widened to f64; step, start voxel, extent and Miss rules as in mode V;
  - crossings `((n − cell[a]) as f64 − frac[a] as f64) / g[a]`;
  - a decision is an oracle tie when the two smallest candidate crossings differ by at most
    ε = 2⁻²⁰·max(|t|, 1), t the smaller of the two. Each `t_entry ≤ t_max` test with a finite
    `t_max > 0` is also a decision, an oracle tie when |t_entry − t_max| ≤ 2⁻²⁰·max(|t_entry|, 1).
    A ray is tied if any decision the oracle makes is tied, up to and including the decision at
    which it stops (hit or Miss).
  - The `t_max` decision is made at every voxel the oracle visits, outside the extent before
    entry included, as mode V's Miss rule applies at every voxel [revision 6]. The narrower
    reading (only inside the extent) also gave 0 untied mismatches in the `vx-raycast` review
    (1,008,932 valid rays; 690 V mismatches, all tied under either reading). With a positive
    subnormal `t_max` every ray ties at its first decision (`t_entry` = 0), so the oracle check
    is vacuous there; mode V's equality with the other modes still applies.
  - Mode V may differ from the oracle in voxel, face, or hit versus Miss only on tied rays.
  - The guard is part of the reference geometry: an axis with |d| < 1e-8 crosses a boundary
    every 1e8 units of t, so an axis-aligned ray whose `frac` lies within t·1e-8 of a boundary
    crosses it in every mode and in the oracle. An unguarded oracle mismatched 35,378 of 200,000
    such rays away from ties under this ε (35,368 under the review's 10⁻⁵ threshold) [reviews of
    revisions 2 and 3].
- **Scope:** a single LOD over the M1 extent. Clipmap-ring traversal (ADR 0007 §1) comes with M2
  and M3.

### 12. `vx-lod` types (ADR 0007)

- **`LodPolicy`:**
  - `internal_res: (u32, u32)`, `vfov: f32` (radians), and `q: f32`, the pixels per voxel at
    hand-off;
  - `window_shape` (Full | Annular) and `hysteresis_chunks: u32`.
  - These are presentation parameters, so floats are allowed.
  - Hand-off distance uses 01/05's convention: `θ = vfov / res_y` and `d_k = s_k / (q·θ)`, with
    `s_k = 0.025·2ᵏ m`. A LOD-k voxel spans q pixels at `d_k`; LOD k is used from `d_k` out to
    `d_{k+1}`, and LOD 0 also covers [0, `d_0`] (05 §4.1).
  - vfov 60°, res_y 1440 and q = 2 / 1 / 0.5 give d₀ = 17.2 / 34.4 / 68.8 m (ADR 0007).
  - **M1 freezes `Full` only.** `LodPolicy` validation rejects `Annular` until an ADR defines it
    (05 §4.1's LOW option, under which a ring stores only its annulus and parents are not
    resident under finer rings).
  - Tier presets are provisional until the M8 ADR.
- **Rings** (presentation; they follow the view, never the `FocusPoint` list):
  - Ring k is the cube of LOD-k chunk coordinates `[c_k − R, c_k + R]³`, with
    `R = ceil(d_{k+1} / (1.6 m · 2ᵏ)) + h + 1` and `h = hysteresis_chunks`. The LOD-k chunk
    side is 1.6 m · 2ᵏ, and `d_{k+1} / (1.6 m · 2ᵏ)` is the same at every k, so R is too. The
    + 1 is one chunk of margin for the dithered transition band (01 §6.5).
  - `c_k` follows the presentation view position (the camera). It moves to the view's LOD-k
    chunk when the Chebyshev distance between them exceeds h. Every point within `d_{k+1}` of
    the view then lies in ring k. Centres update coarse to fine within one update.
  - Rings nest (ring k + 1's region covers ring k's) **iff `R ≥ 2h`**. Between two moves of
    c_{k+1}, c_k moves only to view chunks whose parent lies within h of c_{k+1}, so
    c_k − 2c_{k+1} stays in [−2h, 2h + 1] on each axis, and both ends are reachable; nesting needs
    −R ≤ c_k − 2c_{k+1} ≤ R + 1. With R as above, the condition is
    h ≤ ceil(d_{k+1} / (1.6 m · 2ᵏ)) + 1, and `LodPolicy` validation checks it. No chunk is
    requested before its parent.
  - Toroidal slot = `rem_euclid(chunk, 2R + 1)` per axis.
  - Entering and leaving sets are computed as O(Δ) slabs, and a test checks them against a naive
    set difference.
- **Focus points:** `FocusPoint { id: u64, pos: IVec3 }`, kept sorted by id. Distances are exact
  squared Euclidean distances computed in i128; they never wrap.
- **Simulation window** (ADR 0007 §4, ADR 0019 L5):
  - `SimWindow { shape: Square | Circle, half_width_vox: u32 }`. It is a **column window** over
    the world's whole vertical extent, as 05 §4.6 sizes it in columns.
  - Membership is integer and inclusive. With Δ = p − f in i64: Square iff |Δx| ≤ hw and
    |Δz| ≤ hw; Circle iff Δx² + Δz² ≤ hw² (in i128).
  - The default profile uses **Square, half-width 1,920 voxels** around each focus point, so the
    side is 2 · 1,920 + 1 = 3,841 voxels = 96.025 m. 05 §4.6 uses 96 m as the side of a square:
    96² m² × 1,600 columns/m² × 9.5–16.9 B/column gives its 140–250 MB. Where ADR 0007 §4,
    ADR 0019, ADR 0022 L31, ARCHITECTURE and ACCEPTANCE say "a square of side 96 m (±48 m)",
    they mean this window.
  - A LOD-0 chunk c belongs to the union of windows iff one of its voxels lies in some focus
    point's window. The exact test clamps f.x into [64·c.x, 64·c.x + 63] and f.z into
    [64·c.z, 64·c.z + 63] (inclusive bounds, not a half-open `IAabb` max), then applies the
    membership rule above to that column; y does not matter. The union is listed once per chunk,
    sorted by `ChunkKey` in Morton order (§1).

## Consequences

**Positive**

- Parallel M1 implementers share one contract, so hashes and bytes cannot diverge.
- Exact traversal equality across modes is achievable by construction. The GPU kernel (M3) gets
  a written rule instead of a prototype to imitate.
- Edits are integer-exact; the 10⁶-op reference comparison is bit-exact.

**Negative**

- Interior bricks of uniform chunks consume ids and generation entries: 512 ids and 1 KiB of
  generations per uniform chunk. Measured [revision 6]: no M1 fixture has a Uniform chunk, so the
  ids go to the bricks of Node chunks (W-TG 6,270,476 ids, W-TG-L 101,220,178), and an "ids only
  for exposed bricks" policy would save 30,779,418 B on W-TG and 513,703,338 B on W-TG-L [MEAS
  B-0009 Table 7]. Such a policy needs a new ADR; ADR 0027 (reserved, ADR 0026 L43) and M2
  memory data decide whether to pursue it.
- Raw-mode bricks cost 16 bits per voxel. B-REP-1 found 0 raw-mode bricks on every M1 fixture
  [MEAS B-0009 Table 1; revision 6].
- Representation after edits depends on history; only the logical hash is canonical.
- Generations recur after 65,536 changes to one id.

**Follow-ups**

- ADR 0021: the `vx-epoch` record and retention (M1 gate 5).
- Fixtures (M1 variants, declared here):
  - **W-TG** as in SYN §3.1.
  - **W-RUB-M1:** W-TG plus the 10 m-radius, 3 m-tall pile of SYN §2.1's prototype, without the
    DS4 debris, which needs M4.
  - **W-CITY:** report 03's test building on an 8 × 8 grid: 64 buildings of 12,487,008 voxels
    (799,168,512) on flat ground with streets; 7,835,758,530 non-empty voxels in all
    (`crates/vx-fixtures/records/fixture_stats-w-city.json`; revision 6).
  - **W-TG-L at LOD 0 only:** 256 × 16 × 256 chunks, about 1.3 GB [EST review]. Measured
    [revision 6]: resident store (accounting R) 5,382,913,040 B, of which node blobs are
    5,374,524,432 B [MEAS B-0009 Table 1]. Peak RSS: the fixture build peaks at 6,591,967,232 B
    (`VmHWM`, `fixture_stats W-TG-L`, `crates/vx-fixtures/records/fixture_stats-w-tg-l.json`;
    6,603,501,568 B in the README's re-run at `7a72e22`); the stage C harness process
    (`m1_stage_c --world W-TG-L`) peaks at 7,975,792,640 B (its `summary.json` in
    `docs/benchmarks/results/0007-0009-m1-stage-c/W-TG-L/`).
  - No M1 fixture has a Uniform chunk: the stone strata are bands 24 voxels thick, so every
    64-voxel chunk below the dirt layer crosses a band boundary, and the dirt layer holds 3%
    pebble voxels (B-0009; revision 6).
  - **W-LIT:** at least one openly licensed interior scene, voxelised at 2.5 cm, with its licence
    recorded. Status [revision 8]: **met** by W-LIT-BATH, ADR 0030 L61; B-0013 voxelises the
    Contemporary Bathroom (an interior, from `mmp/pbrt-v4-scenes` at `30cf4a0`) at 2.5 cm with
    its licence recorded as the repository states it ("CC Zero (Public Domain)", linking the
    Public Domain Mark 1.0), and a region of the Bistro exterior (W-LIT-BISTRO). B-0011
    voxelises three openly licensed exterior scenes at 2.5 cm with their licence recorded as
    stated (CC0 1.0, Poly Haven): W-LIT-FORT, W-LIT-CLIFF and W-LIT-FACADE. Sponza is not used
    (the KhronosGroup copy lists `LicenseRef-CRYENGINE-Agreement`).
- Records:
  - **B-REP-1** and **B-REP-LIT** (gate 3). B-REP-1 is recorded in B-0009 [revision 6]; its
    LOD 0 window is ring 0 of `ClipmapRings` per tier preset (ADR 0026 L44), and its FAILs stand
    (ADR 0026 L42). B-REP-LIT is recorded in B-0011 on the three exterior scenes [revision 7]: T
    per surface voxel 1.347 / 1.230 / 1.066 B (fort / cliff / facade), 1.214× / 0.418× / 0.960×
    its Table A scene, so the cliff is outside the two-sided 1.5× band, below (ADR 0028 L52). It
    is not met as specified: the interior scene and the comparison with published numbers stay
    open (ADR 0028 L53).
  - **B-FMT-1** (gate 3): bytes and steps in M1; B-ISA completes it in M3. Recorded in B-0009; no
    aid is adopted at M1 (ADR 0026 L46; revision 6).
  - **B-AADF-1** (gate 4): steps and eff lane-steps on W-TG, W-RUB-M1, W-CITY and W-TG-L. It uses
    the prototype's 4 views plus ADR 0002 §5's adversarial set, at 960 × 544 rays. It includes
    DS5 repair cost: B's upkeep work meter and core-ms, and A's exact SAT repair. The views
    [revision 6]: trace_bench's on W-TG and W-TG-L, aadf_vs_masks' on W-RUB-M1 and four chosen
    views on W-CITY (`crates/vx-fixtures/src/views.rs`); sun rays use aadf_vs_masks' direction
    normalize(0.35, 0.8, 0.25). The counters are recorded in B-0008; the timed part (core-ms of
    traversal per mode, B's upkeep and A's repair) moves to M3 with B-ISA (ADR 0026 L45).
  - **B-ID-1**: CPU half recorded in B-0009 (ADR 0026 L47; revision 6).
- **Gate 2:** 1024 × 1024 = 2²⁰ rays per view, every mode against mode V. Passes on the four
  fixtures: 0 mismatches over 17,177,216 rays per mode [MEAS B-0007; revision 6].
- ARCHITECTURE.md §5.1, §5.2 and §6.3 are updated to this ADR when M1 freezes. §6.3's CPU-twin
  rows and §5.1's `raycast` line already follow §11 (since revision 6; ADR 0026).

## Verification

- **`vx-voxel`:**
  - exhaustive N2 tests;
  - Morton order against `u128`;
  - codec round trips against golden byte strings written by hand from §3, at every width
    boundary: 1, 2, 3, 4, 5, 16, 17, 255, 256 and 512 distinct materials, each full and not full
    where possible, plus a not-full brick with one material;
  - one decoder rejection test per §3 and §4 rejection rule, and a decode → re-encode → compare
    test on random payloads;
  - canonical bytes;
  - blob round trip;
  - the `content_hash` golden test: for a fixed two-chunk world (a Uniform chunk, and a Node with
    a uniform and a mixed brick), the logical stream is compared against bytes written by hand
    from §8, then its seed-0 XXH64 digest against the pinned value;
  - `EditOp` validation at and one past each §7 limit (r, capsule |b_i − a_i|, box size, the AABB
    in i32), with membership evaluated at the limits;
  - representation transitions and `edit_version` (§4), each against the dense reference's
    kinds, `changed_entries` and `edit_version`s (the reference keeps one `edit_version` per Node
    chunk; the store's is read from the chunk's serialised blob): Uniform → Node; Uniform → Empty;
    Node → Empty; Empty → Node, by one brick and by filling the whole chunk with one material (it
    stays a Node); a Node at `edit_version` 2 (after two applies) emptied and refilled in one
    apply, once with different content (it becomes 3) and once with its start content (it stays 2
    and is not listed); and a net-zero apply on a Uniform chunk (it stays Uniform and is not
    listed);
  - `VoxelWorld` creation rejecting an extent over 2¹⁵ voxels on an axis, and `brick(key)`
    panicking with `lod > 0`;
  - `overlap` against brute-force counts over random boxes and filters, including empty boxes
    and boxes partly or wholly outside the extent;
  - the §9 LOD rule, exhaustively;
  - the `PresentationDelta` source-scan test (§8);
  - the AADF golden test against a port of `aadf_build`;
  - incremental AADF equal to a full rebuild;
  - commit-pass ids invariant under chunk-order permutation;
  - **0 mismatches against a dense reference over 10⁶ random ops (gate 1)**, comparing content,
    `EditReport`, `PresentationDelta` and the logical hash;
  - history-independence of `content_hash`.
- **`vx-raycast`:**
  - every mode equal to mode V on 2²⁰ rays per view on every fixture, plus the adversarial
    set: integer and half-integer origins, axis-aligned and 45° directions, ±0.0 and ±subnormal
    components, components below 1e-8, `frac` near 1, origins on boundaries, origins outside the
    extent (up to 2²³ away), and `t_max` of 0, finite and +∞;
  - rejection of every invalid `cast` input listed in §11;
  - mode V against the guarded f64 oracle, with mismatches only on tied rays.
- **`vx-lod`:** hand-off values; ring extents; the nesting check: validation accepts
  h = ceil(d_{k+1} / (1.6 m · 2ᵏ)) + 1 (R = 2h) and rejects h one larger (R = 2h − 1), and the
  centre update, run with each of these h without validation, nests with the accepted h and not
  with the rejected one on the walk that starts with the view and every centre at chunk 0, moves
  the view to LOD-k chunk 2h + 2 and then to chunk 2 or to chunk 4h + 3
  (c_k − 2c_{k+1} = −2h or 2h + 1), and nests with the accepted h on random view paths; coverage
  of every point within `d_{k+1}` of the view; rejection of `Annular`; toroidal addressing; O(Δ)
  deltas against a naive difference; hysteresis; window membership (inclusive bounds, column
  window, chunk intersection) against brute force; i128 focus distances at extreme
  coordinates.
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
| ADR 0007 §4, ADR 0019 L5 | the default window is a square of half-width 1,920 voxels (±48 m, inclusive; side 3,841 voxels ≈ 96 m, 05 §4.6's 96 m square), not a 96 m radius; in force now |
| ARCHITECTURE §5.1 | `raycast` leaves `VoxelQuery`; the M1 `VoxelWorld` lives in `vx-voxel` |
| ADR 0007 §1 | `Annular` is rejected until an ADR defines it; ring extents, centre rule and nesting condition are fixed |
| SYN §6 M1 gates 2 and 4, ADR 0008 Verification | M1 uses W-RUB-M1 (no DS4 debris) for W-RUB; B-AADF-1's B-ISA instructions per step move to M3 with B-FMT-1 |

Related: 0002, 0003, 0019 (L14, L15), 0021, 0026 (L42–L47 read stage C against this ADR), 0028
(L52–L55 read B-0011 against it).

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
- **Revision 3 (2026-12-15).** Resolves the 19 findings of the second independent review (two
  lenses, both "sound with fixes"; it confirmed the revision 2 traversal rule exactly on about
  307,000 rays and the AADF upkeep on 1,440 batches, with negative controls failing):
  - §3: the decoder accepts only canonical encodings; the rejection list is complete;
  - §4: blob-level validation; `brick_ref` under copy-on-write; `edit_version` of created nodes;
    edits never create Uniform entries; the 2¹⁵ extent cap; M1 stores LOD 0 only;
  - §7: membership only inside the clipped AABB; validation limits in i128;
  - §8: `PresentationDelta`'s lists, including retired bricks and changed entries; a source-scan
    test replaces the unworkable crate-graph test; the `content_hash` byte stream is pinned;
  - §9 and §10: the LOD rule's test; `overlap`'s types;
  - §11: subnormal directions flushed; full input validation; monotonicity stated along the ray;
    counts clamped to the extent; the oracle traces the guarded ray;
  - §12: `Annular` rejected in M1; ring extents, centre and nesting; column-window membership;
    i128 focus distances;
  - the "Decides" line, the amendments table and the Verification list.
- **Revision 4 (2026-12-16).** Resolves the 14 findings of the verification of revision 3 (two
  lenses; 4 medium, 10 low). It confirmed by experiment the §3 rejection list against "accepts
  iff canonical" (202,615 fuzzed inputs), the §7 i128 bounds, the pinned hash stream, the count
  clamp and the 2²³ + 2¹⁵ + 1 bound, the guarded oracle at t_max = +∞, and the §12 ring and window
  rules:
  - §4 and §8: representation changes and `edit_version` are decided once per apply from the net
    diff; `changed_entries` compares logical entries and never lists a Node-to-Node chunk;
  - §11: the `t_entry ≤ t_max` test counts as an oracle decision, and Miss rays are covered;
    `cast` validates by value before flushing, and the cell bound is pinned;
  - §12: rings nest iff R ≥ 2h (revision 3's 3h + 1 was sufficient, not necessary); the window's
    chunk test uses inclusive bounds; the 96 m wording is tied to the 3,841-voxel window;
  - §3 width rule limited to codes 0–4; three more blob rejections; §7's AABB sentence; an
    allow-list source scan; hash seed 0 and a hand-written golden stream; `overlap` with empty
    boxes and `brick` with `lod > 0`; the "leaves open" list; new Verification items.
- **Revision 5 (2026-12-16).** Resolves the 6 low, wording-only findings of the check of revision
  4 (two lenses), which confirmed the revision 4 rules by experiment: four implementations of the
  net representation rule (in place, copy-on-write, per-op scratch, dense reference) agree on
  1,920 random applies; 0 untied oracle mismatches for every `t_max` mode; nesting exactly at
  R ≥ 2h; 0 window mismatches with the inclusive clamp. No rule changes:
  - §4: a chunk with no changed voxel keeps its Uniform or Node entry, while §5 still rewrites an
    Empty entry's AADF nibbles;
  - §11: the oracle traces the flushed ray, and its tie test includes the stopping decision;
  - Verification: the transitions item compares `edit_version`s from a start value of 2; the
    `vx-lod` nesting check names its walk and bypasses validation for the failing h;
  - the "leaves open" list names ADR 0010's DE-7 K and edit budget.
- **Revision 6 (2026-12-16).** Errata after M1 stages B and C, and the stage C results (ADR 0026).
  No rule changes except one addition: §11 now fixes the order of the validation checks (`frac`,
  `dir`, `t_max`, `cell`), which the ADR left open, as `vx-raycast` implements it:
  - §11: `t_max` is validated by value and not flushed (a positive subnormal behaves like 0; a
    negative subnormal is rejected); the order of the validation checks decides the `CastError`
    variant; the oracle's `t_max` decisions apply at every visited voxel, and its check is
    vacuous for a subnormal `t_max`;
  - Follow-ups: W-CITY's content; W-TG-L's resident bytes and peak RSS measured (fixture build
    and harness process apart); no fixture chunk is Uniform; B-AADF-1's views and sun direction;
    the stage C records (B-0007, B-0008, B-0009) and gate 2's pass;
  - Consequences: the id total and raw-mode count measured (B-0009).
- **Revision 7 (2026-12-16).** Follow-ups after B-0011 and ADR 0028; no rule changes: the W-LIT
  follow-up's status (not met for interiors: three CC0 exterior scenes, Sponza not used; L53)
  and the Records bullet (B-REP-LIT recorded in B-0011 on those scenes, judged by L52, not met as
  specified by L53).
- **Revision 8 (2026-12-16).** A fact update after B-0013 and ADR 0030; no rule changes: the W-LIT
  follow-up's status (met by W-LIT-BATH, the Contemporary Bathroom from `mmp/pbrt-v4-scenes`,
  with its licence recorded as the repository states it; ADR 0030 L61).
