# vx-voxel

The M1 voxel contract of the engine: keys and orders, the brick payload (B8P), chunk entries
and chunk blobs, the chunk-level AADF, `BrickId`s and generations, exact integer edits, edit
reports, the presentation delta, the logical content hash, the LOD rule, queries, and the M1
`VoxelWorld` store. It implements **ADR 0020 revision 5, §1–§10**, together with the parts of
ADRs 0002, 0003, 0005, 0006, 0007, 0008, 0010, 0019 and 0022 and ARCHITECTURE §5.1–§5.3 and
§6.1–§6.3 that ADR 0020 refers to.

* Class I: the edit, format and query paths are integer-exact (no floats). The only float in
  the crate is the presentation constant `key::VOXEL_SIZE_M`.
* Deterministic: every result-bearing iteration is in Morton order or over sorted containers
  (`BTreeMap`/`BTreeSet`, sorted `Vec`s). No `HashMap` is used. Results do not depend on chunk
  processing order or thread count (tested).
* Dependencies: `vx-core` only (for `glam` re-exports, the counter RNG, `StableHasher`). No
  dev-dependencies. `#![forbid(unsafe_code)]`; every public item has a doc comment.

## API overview

| module | main items |
|---|---|
| `key` | `BrickKey`, `ChunkKey`, `RegionKey` (`lod`, `x`, `y`, `z`; `Ord` = lod, then Morton), `MaterialId` (`u16`, 0 = empty), `morton_u128_xyz`, constants |
| `n2` | `n2(x, y, z)`, `n2_inv(i)`, `FACE_LAYER_MASKS` |
| `brick` | `encode_brick(&[MaterialId; 512]) -> EncodedBrick {Empty, Uniform, Payload}`, `BrickPayload::decode` (strict), `BrickPayload::parse_trusted`, `material_at` via rank, `BrickDecodeError` |
| `entry` | `ChunkEntry` (8 bytes): `empty`, `uniform`, `node`, `from_bits` (validating), `kind`, `value`, `aadf`; `LogicalEntry {Empty {aadf}, Uniform {material, base}, Node}` (`from_value`; the Node reference dropped, ADR 0021 §5) |
| `node` | `ChunkNode` (one serialised blob): `decode` (strict), `blob`, `masks`, `brick_refs`, `brick_ids`, `brick(i)`, `BlobError` |
| `extent` | `Extent` (chunk-aligned, ≤ 2¹⁵ voxels per axis), `VoxelBox` |
| `aadf` | `Sat` (summed-area table), `grow` (the prototype's greedy growth), `build_all`, `upkeep_set` |
| `id` | `BrickId` (the allocator is crate-internal) |
| `edit` | `Shape::{sphere, capsule, voxel_box}` (validating), `EditOp::{carve, fill}`, `MatSet`, `MatFilter`, `ceil_div`, `floor_div`, `EditOp::{aabb, clipped_aabb, touched_chunks, work_estimate}` |
| `scratch` | `ChunkScratch`, `apply_op_to_chunk` (the per-chunk primitive) |
| `report` | `EditReport`, `ChangedBrick`, `PresentationDelta` (opaque; `for_vx_epoch_only()`; `apply_seq()`; its `Debug` prints `apply_seq` and list lengths only), `WorkMeter`, `ApplyResult` |
| `epoch_view` | for `vx-epoch` only (ADR 0021 §5; not re-exported): `PresentationView {apply_seq, extent, entry, brick, for_each_chunk, for_each_brick}` (implemented by `VoxelWorld`), `N2_IN_MORTON_ORDER` |
| `query` | `VoxelQuery {material, brick, overlap}`, `BrickView {Empty, Uniform, Mixed}`, `MixedBrick`, `IAabb`, `OverlapSummary`, `VoxelStats` |
| `lod` | `lod_parent([MaterialId; 8])` |
| `view` | `VoxelGridView` (read-only entries / nodes / payloads for `vx-raycast`), `NodeView`, `material_via_view` |
| `world` | `VoxelWorld::{new, build, apply, apply_with, content_hash, content_hash_stream, stats, chunk_entry, chunk_node, chunk_blob, chunk_scratch, nonempty_chunks}`, `WorldSource`, `ApplyOptions`, `ChunkOrder`, `BuildError` |

## Contract mapping (ADR 0020 → code)

| ADR 0020 | code |
|---|---|
| §1 keys, `p_k = p_0 >> k`, brick `>> 3`, chunk `>> 6`, region `>> 2`, lod 0..=15 | `key::{BrickKey, ChunkKey, RegionKey}::from_voxel`, `ChunkKey::region`, `voxel_at_lod` (panics for lod > 15) |
| §1 Morton order (lod, then 96-bit interleave of `v ^ 0x8000_0000`) | `Ord` of the key types via `morton_cmp_xyz` (MSB-difference comparison, no `u128` built); `morton_u128_xyz` is the literal definition. `vx_core::morton::encode3_i32` is not used. |
| §2 N2 | `n2::n2`, `n2::n2_inv`; masks, `brick_ref`, `brick_id` and payload ranks all use N2. `Bits512`'s linear layout is never used. |
| §3 B8P header, palette, widths, raw mode, layout | `brick::encode_brick` (canonical), `brick::payload_len`, `brick::canonical_width_code` |
| §3 validation ("accepts iff canonical") | `BrickPayload::decode`: one `BrickDecodeError` variant per rule, then a decode → re-encode → compare backstop (`NotCanonical`) |
| §3 empty / uniform / full | `EncodedBrick::Empty` (no payload), `EncodedBrick::Uniform` (inline), `full` header bit (no `occ`) |
| §4 chunk entry bits | `entry::ChunkEntry` (`to_bits` / `from_bits`); kind 3 = `EntryKind::NotResident`, never produced |
| §4 chunk blob layout and decoder rejections | `node::ChunkNode::decode` (one `BlobError` per rule) and the crate-internal `ChunkNode::build` |
| §4 representation rules, `edit_version` | `VoxelWorld::build` (canonical: Empty / Uniform / Node), `VoxelWorld::commit` (once per apply from the net diff) |
| §4 world extent ≤ 2¹⁵ voxels per axis, LOD 0 only, outside = empty | `extent::Extent::{from_chunks, from_voxels}` (`ExtentError::TooLarge`), `VoxelWorld`, `VoxelQuery::brick` panics for `lod > 0` |
| §4 read-only view for `vx-raycast` | `view::VoxelGridView` (implemented by `VoxelWorld`) |
| §5 AADF definition (port of `aadf_build`, cap 15) | `aadf::grow`, `aadf::build_all` |
| §5 upkeep, SAT, work meter | `aadf::upkeep_set`, `aadf::Sat::update`, `WorkMeter::{aadf_slab_tests, aadf_entries_recomputed, sat_cells_updated}` |
| §6 `BrickId`, builder order, commit pass, generations | `id::BrickId`, crate-internal `id::IdAllocator`, `VoxelWorld::build`, `VoxelWorld::commit` |
| §7 shapes, i128 membership, validation, AABB, clipping, work estimate | `edit::Shape`, `Shape::contains`, `EditOp::{aabb, clipped_aabb, touched_chunks, work_estimate}` |
| §7 `MatFilter`, `Carve`, `Fill` | `edit::{MatSet, MatFilter, EditOp}` |
| §7 per-chunk primitive; apply = ops → commit pass → AADF upkeep | `scratch::apply_op_to_chunk`; `VoxelWorld::apply` / `apply_with` |
| §8 `EditReport` | `report::EditReport` (no ids) |
| §8 `PresentationDelta`, accessor for `vx-epoch` only, source-scan test | `report::PresentationDelta::for_vx_epoch_only`, `tests/source_scan.rs` |
| ADR 0021 §5: `apply_seq` (0 when built, +1 per apply including no-op applies), `LogicalEntry`, `PresentationView` (not re-exported; no `pub use` names it), source scan of `PresentationView` / `epoch_view` | `PresentationDelta::apply_seq`, `entry::LogicalEntry`, `epoch_view` (`impl PresentationView for VoxelWorld` in `world.rs`), `tests/source_scan.rs`, `tests/epoch_view.rs` |
| §8 `content_hash` | `VoxelWorld::content_hash` (XXH64 `StableHasher::new()` over the logical stream), `VoxelWorld::content_hash_stream` |
| §9 LOD rule | `lod::lod_parent` |
| §10 queries, `stats()` | `query::VoxelQuery` (implemented by `VoxelWorld`), `VoxelWorld::stats` |

## Guarantees

* `encode_brick` is canonical: equal contents give identical bytes; `BrickPayload::decode`
  accepts exactly the canonical encodings.
* `ChunkNode::decode` accepts exactly the serialised §4 layout (`brick_ref_base = 0`, contiguous
  N2-ordered payloads, zero padding, no trailing bytes, valid unique ids, canonical payloads).
  Store blobs decode strictly: the gate test decodes every blob a batch changed, and all blobs
  at the end of each segment.
* Every `Shape` / `EditOp` that exists is valid (validating constructors; `#[non_exhaustive]`
  variants). Membership is evaluated only for voxels inside the op's clipped AABB; voxels
  outside the extent never change.
* An apply's results (content, `EditReport`, `PresentationDelta`, `WorkMeter`, entries, blobs,
  hash) are independent of `ApplyOptions` (chunk order and thread count).
* `content_hash` depends only on the content (not on ids, generations, `edit_version`, node
  references, AADF data, or whether a chunk is Uniform or an equivalent Node).
* `EditReport` carries no ids or generations, and `PresentationDelta` exposes them only through
  `for_vx_epoch_only()`: its fields are private and its `Debug` output shows only the list
  lengths. (Ids remain readable through the §4 GPU/disk forms; see the limitations.)
* `VoxelWorld::apply` panics only if the `u32` brick-id space would be exhausted (checked before
  any state changes); `VoxelWorld::build` returns `BuildError::IdsExhausted` in that case.

## Tests (what each proves)

Unit tests (`src/`, 36):
* `key`: Morton `Ord` (of all three key types) equals the literal `u128` definition on all
  pairs of edge and extreme keys (`EDGES` in `key.rs` × y ∈ {MIN, −1, 0, 1, MAX} × z ∈ {MIN, 0,
  MAX, −64}) at lod 0, 1, 7, 15, and on random keys with random lod 0..=15, incl. sort order;
  literal bit positions of the `u128`; tie-break rules; floor shifts equal `div_euclid` for every
  lod 0..=15; lod 16 panics; brick/chunk/region round trips.
* `n2`: `n2`/`n2_inv` are inverse bijections over all 512 cells, match the formula and literal
  values, and the 4³ blocks are contiguous; face-layer masks match coordinates.
* `brick`: empty/uniform have no payload; canonical width codes; `material_at` via rank equals
  the content (300 random bricks); `parse_trusted` with granule padding.
* `entry`: all 16⁶ Empty nibble combinations round-trip; Uniform/Node layouts; reserved bits
  rejected per kind; Uniform material 0 and out-of-range bases rejected; distance 16 panics;
  `LogicalEntry::from_value` drops the Node reference and keeps the other kinds.
* `epoch_view`: `N2_IN_MORTON_ORDER` equals a sort of the 512 brick keys of chunks at the ends
  of the key space (a permutation; position 2 is (0,1,0), not N2's (2,0,0)); bricks of
  consecutive chunks in Morton order follow the chunk order.
* `id`: builder block then lowest-free reuse; generations wrap and are never reset; exhaustion.
* `aadf`: SAT sums equal brute force, also after incremental updates; all-empty grid distances
  are capped by the extent and by 15.
* `extent`, `edit`, `node`, `lod`: extent limits and index round trip; `floor_div`/`ceil_div`
  against an integer reference; `MatSet`; blob build/decode round trip; **§9 exhaustive**: every
  one of the 2⁸ occupancy patterns with every assignment of materials {1, 2, 3} to its non-empty
  children (Σ C(8, k)·3ᵏ = 4⁸ = 65,536 cases) against a naive reference, plus tie and large-id
  cases.

`tests/format.rs` (42):
* `codec_golden_bytes_at_every_width_boundary`: hand-written golden byte strings (arithmetic in
  the comments) for 1, 2, 3, 4, 5, 16, 17, 255, 256 distinct materials not full and 2, 3, 4, 5,
  16, 17, 255, 256, 512 full (512 cannot be not-full; 1 full is inline uniform), plus the
  not-full one-material brick; encode equals the bytes, strict decode returns the content and
  `material_at` via rank, re-encode equals the bytes.
* one test per §3 rejection rule (`reject_*`): codes 6/7; reserved bits; `has_sdf`; palette
  padding; bits after the last index; `palette_len = 0` with code ≠ 5; code 5 with a palette;
  code 5 with ≤ 255 distinct; narrower and wider codes; non-ascending palette; palette with 0;
  unused entry; index past the palette; raw index 0; `occ` all zero / all ones without `full`;
  `full` with one material; wrong lengths (one byte short, one byte and one word long).
* random round trip / re-encode (4,000 contents, every width code), canonical bytes, and 3,000
  random mutations (a mutated payload is accepted only if it is the canonical encoding of a
  different content).
* `entry_golden_bits`: literal entry words for each kind.
* blob: golden bytes of a hand-written blob equal the builder's blob for the same content,
  round trip, and one test per §4 rejection rule (full bit mismatch both ways, full bit outside
  non-empty, inline material 0, inline bits 16–30, inline for a non-full brick, payload for a
  full single-material brick (palette and raw encodings), non-contiguous offsets (gap, backward,
  out of order), reserved header bits, non-zero padding (id array and payload granule), invalid
  and repeated ids, all-zero mask, non-zero `brick_ref_base`, trailing bytes (after a payload
  and with no payload), truncation, invalid payload).
* `content_hash_golden_two_chunk_world`: the logical stream of the fixed two-chunk world (a
  Uniform chunk and a Node with a uniform and a mixed brick) equals bytes written by hand from
  §8, and its digest equals the pinned `0xC240_3D0C_C803_8A06`, cross-checked with an
  independent XXH64 (Python `xxhash` 4.1.0) over the same stream rebuilt with Python `struct`.
* `content_hash_uniform_equals_expanded_node`, `content_hash_history_independent`: a Uniform
  chunk hashes like the equivalent Node; three different histories and a fresh build of the
  same content give the same stream and hash.

`tests/edits.rs` (10): validation at and one past every §7 limit (r = 2²⁸, capsule span 2²⁸ per
axis and sign, box size 2²⁰, AABB at `i32::MIN/MAX`) with membership evaluated at the limits
against the reference; `ceil_div`/`floor_div` on negatives and `i64` extremes; the AABB formula
and "no member outside the AABB" by brute force over random shapes; clipping, touched chunks
(Morton) and the work estimate against brute force; `MatSet`/`MatFilter`; Carve/Fill semantics
per start material; the per-chunk primitive against the reference (only clipped-AABB voxels
tested; chunks outside the extent unchanged).

`tests/world.rs` (17):
* representation transitions, each against the dense reference's kinds, `changed_entries` and
  `edit_version`s (the store's read from bytes 8..12 of the serialised blob): Uniform → Node;
  Uniform → Empty; Node → Empty; Empty → Node by one brick and by a whole-chunk single-material
  fill (stays Node); a Node at `edit_version` 2 emptied and refilled in one apply with different
  content (→ 3, not listed) and with its start content (stays 2, not listed, blob unchanged);
  a net-zero apply on a Uniform chunk (stays Uniform, not listed).
* builder ids in chunk Morton order (a grid where Morton and linear order differ, negative
  keys) and in N2 rank order inside a Node.
* AADF golden against the verbatim port of `aadf_build` (`tests/common`) on five fixed grids
  (incl. SYN §2.1's 24 × 8 × 24 at ~4 %), every stored box brute-forced empty and inside the
  extent; incremental upkeep equals a full rebuild after random inserts/removes, the meter's
  `aadf_entries_recomputed` equals an independent computation of the §5 upkeep set, and
  `changed_entries` equals the logical entry diff.
* `overlap` against brute force over random boxes and filters, incl. empty boxes, boxes partly
  and wholly outside the extent, and boxes that hit the Uniform-chunk, uniform-brick and
  whole-mixed-brick fast paths; `material`, `material_via_view` and `brick` against the
  reference (incl. far outside the extent); `stats()` against brute force; `brick` with
  `lod > 0` panics; extent limits (2¹⁵ accepted, larger rejected) and edits clipped at the
  extent edge of a maximal (512-chunk) world.
* invariance: the same batches applied with chunk order Morton / reversed / two shuffles and
  1–4 threads give equal `ApplyResult`s (report, delta, meter), entries, blobs and hashes.

`tests/source_scan.rs` (5): the scan function over `crates/` finds no file outside `vx-voxel`
and `vx-epoch` naming the accessor, `PresentationView` or `epoch_view`; on a fixture tree it
flags exactly the planted files (including a look-alike crate name `vx-voxel-extra` and nested
modules), ignores non-`.rs` files, and excludes the scanning file itself. A token-level scan
(comments, strings, raw strings and char literals skipped) finds no `pub use` under `crates/`
that names `PresentationView` or `epoch_view` and no glob `pub use` in `vx-voxel` or
`vx-epoch` (ADR 0021 §5, §10.4); on a fixture tree it flags exactly the planted re-exports.
Since the independent review of ADR 0021 stage A (finding F2) both scans also flag code they
cannot read: an `include!` or an attribute `path = ".."` (also inside `cfg_attr`) whose argument
is not one string literal naming a regular `.rs` file of the same crate (a `.txt` file, another
crate's file, `concat!(env!("OUT_DIR"), ..)`), and every symlink under `crates/` (not followed;
in the name scan only outside the allowed crates).
`scans_see_through_include_path_and_symlinks` plants each evasion and a clean crate that uses
the same forms legitimately; before the fix the scans flagged none of the six evasions.

`tests/epoch_view.rs` (5, ADR 0021 §5): `apply_seq` counts every apply (0 when built; empty and
no-op batches included) and the delta carries it; `PresentationView::entry` is the world's
entry without the Node reference for every kind and panics outside the extent; `brick` agrees
with `VoxelQuery::brick`'s content and with the ids and generations the deltas report (across
Uniform → Node, retirement and id reuse; a Uniform chunk's brick n2 is (base + n2, generation
1)); `for_each_brick` yields a chunk's bricks in Morton order of `BrickKey` (512 for a Uniform
chunk, none for an Empty one).

`tests/gate1.rs`: M1 gate 1 (below), plus a 1,500-op run that is part of every `cargo test`.

`tests/review.rs` (9; one `#[ignore]` in debug builds only), written by the independent
reviewer (AGENTS.md rule 8):
* `commit_pass_ids_generations_exposure_by_hand`: a 2 × 1 × 1-chunk world whose every expected
  value was computed by hand from §4/§6/§8 (not from the dense reference): the removed/added
  material counts, `changed` with block masks, the exposure keys with their ids, the delta's
  `changed` (id, new generation, block mask), `retired` and `allocated` in Morton order,
  lowest-free reuse of retired ids and then the high-water mark, `changed_entries`,
  `edit_version`s, a Uniform chunk that becomes a Node (its emptied brick's id retired, the
  other 511 bricks keeping `B + i`), a material-only change and an interior change (no
  exposure), a change in one face layer (exposure of that face's neighbour only), and the tick
  of an empty batch.
* `generation_wraps_after_65536_net_changes` (release only): 65,536 net changes of one brick
  wrap its generation through 0 back to 1 (never reset), `edit_version` counts every net change,
  a net-zero apply bumps nothing, and retire then re-allocate continues from the old generation.
* `extents_at_the_ends_of_i32_against_reference`: two 4-chunk extents that contain the voxels
  at `i32::MAX` on every axis and at `i32::MIN` on x and y (chunk coordinates `−2²⁵` and
  `2²⁵ − 1`); random batches (ops generated in `i64` and kept only if valid) against the dense
  reference (report, delta, entries, content, hash).
* `aadf_upkeep_on_large_sparse_grids_equals_rebuild`: grids of 41 × 3 × 37, 36 × 34 × 2 and
  33 × 33 × 33 chunks at 1–2 % occupancy (the cap 15 and the ±15 upkeep window are reached,
  which the 3 × 3 × 2 gate world cannot do): every Empty entry equals the port of `aadf_build`
  after each random carve / fill, and `changed_entries` equals the logical entry diff.
* `presentation_delta_debug_reveals_no_ids`: `format!("{delta:?}")` contains no id or
  generation (failed before the review fix, when `Debug` was derived).
* `decoders_never_panic_on_arbitrary_bytes`: 20,000 random and structure-biased byte strings
  into `BrickPayload::decode`, `BrickPayload::parse_trusted` and `ChunkNode::decode` (no
  panic); every payload `decode` accepts re-encodes to the same bytes.
* `overlap_equals_brute_force_over_material_with_raw_and_full_bricks`: `overlap` against a
  per-voxel brute force on a world with a Uniform chunk, a raw-mode brick (512 distinct
  materials), a full mixed brick and partial bricks.
* `key_order_is_total_and_consistent_with_eq`: `Ord`/`Eq` agree and sort like the literal
  Morton key; region keys of negative chunks.
* `independent_encoder_blob_and_stream_match_the_store`: a second §3 encoder (index words built
  as an LSB-first bit stream), §4 blob writer and §8 stream writer, written in the test from the
  ADR text, equal the store's blobs, logical stream and XXH64 byte for byte on random worlds with
  raw-mode, full mixed, inline uniform and partial bricks.

### Dense reference (`tests/common/mod.rs`)

Written from the ADR text, independent of the crate's algorithms: its own N2 table, the literal
Morton `u128`, its own i128 membership and AABB code, a brick-major dense array, its own §4
representation / `edit_version` model, §6 id / generation model (builder counter, retire then
lowest-free allocation in Morton order, +1 per net change), §8 report / exposure / delta model,
and the verbatim port of the prototype's `Ps` and `aadf_build`. Its hash check compares the
store's logical stream against a from-scratch `VoxelWorld::build` of the reference content
(per chunk, recomputed for every chunk the batch changed; the whole world is rebuilt at the end
of each segment). Mutating the reference's `edit_version`, generation, allocation or exposure
rule makes the short gate fail (checked by hand during development).

### Independent review record (2026-12-16)

* Every source line was read against ADR 0020 rev 5 and the cited ADR sections; bit layouts and
  orders were recomputed by hand. No behavioural deviation was found. One defect was fixed: the
  derived `Debug` of `PresentationDelta` printed ids and generations (now lengths only; test
  `presentation_delta_debug_reveals_no_ids`).
* Independent cross-check in Python (a separate implementation of the B8P encoder, the §4 blob
  builder, the §8 stream, Morton order and the §5 greedy growth, with `xxhash` 4.1.0) over
  dumped worlds: four 3 × 2 × 3-chunk worlds after random batches (every Node blob and every
  Uniform entry equal, logical streams of 298,743–335,313 bytes and their XXH64 equal) and one
  37 × 3 × 18-chunk sparse world (all 1,928 Empty entries' AADF equal). The dump harness and
  script were scratch files and are not in the repository; the in-repo equivalent is
  `independent_encoder_blob_and_stream_match_the_store`.
* Negative controls (each mutation applied to `src/`, the suites run, the mutation reverted):
  exposure without the changed-set exclusion, reversed allocation order, `edit_version` 0 for
  a created Node, exposure on every change, `changed_entries` without AADF changes, the upkeep
  window shrunk to ±14, the AADF cap lowered to 14, and a corrupted Uniform mask in the stream.
  Every mutation was caught (by `gate1_short`, the format hash tests, the AADF tests in
  `src/aadf.rs` and `tests/world.rs`, or `tests/review.rs`). The comparison in
  `independent_encoder_blob_and_stream_match_the_store` is not vacuous: reversing the bit order
  of its index bytes, changing its stream tag for payload bricks, or changing its inline
  `brick_ref` each make it fail.

### Gate 1 record

* Test: `gate1_one_million_ops` in `tests/gate1.rs` (`#[ignore]` in debug builds only).
* Command: `cargo test -p vx-voxel --release -- --include-ignored`
* Seed `0x5EED_0020`; 1,000,000 ops; 20 segments of 50,000 ops (each segment starts from a fresh
  build of the terrain shifted by (17·s, 0, 29·s)); batch lengths 1–4 (30 %), 5–200 (50 %),
  200–1,500 (20 %); per batch random `ApplyOptions` (1–3 threads, Morton / reversed / shuffled).
* Op mix (`OpGen`): spheres 45 %, capsules 25 %, boxes 30 %; radii mostly 0–5 voxels with tails
  to 80; Carve / Fill 50/50; filters Any / Only / Except; materials 1–8, 9–64, 65–700, and
  bursts of 450 distinct materials in one brick (raw mode); points near chunk and brick
  boundaries and outside the extent; 1 % whole-chunk ops.
* World: 3 × 3 × 2 chunks at (−1, −1, −1): a Uniform stone layer, a terrain surface layer
  (Nodes) and an Empty sky layer with one pillar chunk.
* Compared after every batch: `EditReport`, `PresentationDelta` (ids and generations against the
  §6 model, `changed_entries` against the §4/§5 model), content of every brick the batch
  touched, every entry (kind, `edit_version` from the blob, AADF nibbles, ids; strict blob decode
  for changed chunks), the full logical stream and `content_hash` against the rebuild; the whole
  content every 16 batches and at each segment end.
* Result: **0 mismatches over 1,000,000 ops** (the test passed; it stops at the first mismatch).
  Coverage counters printed by the run: 4,540 batches, 20 segments, 5,367,809 changed bricks,
  1,333,835 retired and 1,350,147 allocated ids, 1,819 changed entries, raw-mode bricks present
  in the sampled states (174 brick-samples).
* Run: 2026-12-16, both under `cargo test -p vx-voxel --release` and
  `cargo test -p vx-voxel --release -- --include-ignored`, on the 4-core Xeon cloud VM (x86-64-v3
  build, Rust 1.97.0), on the tree committed together with this README. The test took about
  425 s per run (indicative, shared VM, not a benchmark).
* Re-run by the independent reviewer on 2026-12-16 with
  `cargo test -p vx-voxel --release -- --include-ignored` on the reviewed tree (same VM and
  toolchain), after the review changes: passed, printing `gate1: 0 mismatches over 1000000 ops`
  with coverage counters identical to those above (the run is seeded and deterministic). The
  run without `--include-ignored` passed as well.

## Performance notes

No benchmark timings are recorded for this crate. M1 stage C measured it with counters only
(run 1 at `50225e6`, on a loaded VM): B-0009
(`docs/benchmarks/0009-b-rep-1-b-fmt-1-b-id-1.md`) measures its resident store as accounting R
(8 B per chunk entry plus the serialised node blobs; Table 1), and B-0008
(`docs/benchmarks/0008-b-aadf-1-cpu.md`) Table 5 gives the sum, mean, p99 and max per DS5 blast
of this crate's `WorkMeter` counters (mode B: the edit and the chunk AADF upkeep of ADR 0020
§5). Not measured: any core-ms of this crate. The timed part of B-AADF-1, B's AADF upkeep
included, moves to M3 with B-ISA, as a dedicated wall-mode benchmark on an idle machine (ADR
0026 L45). This crate has no bench target of its own; the stage C harness is the example
`m1_stage_c` of `vx-raycast`. Work is metered deterministically per apply in `WorkMeter`: ops,
(chunk, op) pairs, membership evaluations, bricks materialised and encoded, AADF slab tests,
AADF entries recomputed and summed-area cells updated. These are counters, not timings.

Design choices that bound work: membership is tested only inside the clipped AABB and only for
voxels whose current material the op could change; unmaterialised uniform bricks that an op
cannot change are skipped; chunks not touched by an op are never visited; AADF upkeep is local
(§5) with O(1) slab tests on a summed-area table; `overlap` uses whole-chunk, uniform-brick and
whole-brick (rank) fast paths.

## Known limitations and NOT IMPLEMENTED

* **NOT IMPLEMENTED (M4):** `EditOp::ExtractFragment` and `EditOp::BakeFragment` (ADR 0015).
  They are absent (not stubbed); `EditOp` is `#[non_exhaustive]` so they can be added.
* **Not in M1 by contract:** storage of LOD > 0 bricks, their ids and updates (M2, `vx-world`);
  the streamed toroidal store and kind 3 "not resident" (M2); GPU pools with non-zero
  `brick_ref_base` and per-brick copy-on-write (M3) — `ChunkNode::decode` accepts serialised
  blobs only; admission and slicing over ticks (M2); recording the work meter through `vx-trace`
  (M2).
* The `u32` id space can be exhausted in theory (a 2¹⁵-voxel extent holds up to 2³⁶ bricks);
  the generation array is dense up to the id high-water mark (2 bytes per id ever allocated).
  See "Deviations" below.
* `VoxelWorld::stats` walks every non-empty brick (not for per-tick use). `overlap` cost grows
  with the number of partially covered mixed bricks.
* The store keeps each Node as one serialised blob and rewrites the whole blob of a chunk with
  a net change (no per-brick copy-on-write in M1).
* `WorldSource::chunk_hint` is trusted by the builder.
* No timings measured: stage C's records (B-0008, B-0009) are counters, and the timed
  benchmark is M3 (ADR 0026 L45; "Performance notes" above).
* **Ids outside the delta.** §8 keeps ids out of `EditReport` and behind the delta's
  `vx-epoch` accessor, but the §4 GPU/disk forms carry them by design: `ChunkEntry::value()`
  (a Uniform chunk's base id, also returned by `VoxelGridView::entry`), `ChunkNode::brick_ids()`
  (through `VoxelWorld::chunk_node()`) and the bytes of `VoxelWorld::chunk_blob()`. The
  source-scan test covers only the accessor. Raised as the ADR README's open question 25.
* **Method names of `PresentationView`.** ADR 0021 §5's `PresentationView::brick`, `entry` and
  `extent` share their names with `VoxelQuery::brick` and `VoxelGridView::{entry, extent}`, all
  implemented by `VoxelWorld`: code with two of these traits in scope must call them by path
  (`PresentationView::brick(&world, key)`). `apply_seq` has no inherent twin by design, so a
  re-export of the trait is caught by `vx-epoch`'s compile-fail doctest.
* **No partial apply.** `apply` runs every op on every touched chunk and commits once; there is
  no public API to apply a batch to a subset of chunks (a Morton slice) and commit it, which
  M2's admission and slicing over ticks (`vx-world`) will need.
* **Dense per-chunk arrays.** The store keeps, for every chunk of the extent, an 8-byte entry,
  a 1-byte occupancy flag and a 4-byte summed-area cell (`(d+1)³` cells): about 13 bytes per
  chunk before any content, about 1.75 GB for a maximal 512³-chunk extent (computed from the
  types, not measured).
* **Edit ops carry no sequence number or tick.** ADR 0010 §1 says "each op carries a sequence
  number and the tick of the command"; `EditOp` has neither. The order of the slice passed to
  `apply` is the sequence and the `tick` argument is the batch's tick. See "Deviations" below.
* The gate world (3 × 3 × 2 chunks) cannot reach the AADF cap of 15, the ±15 upkeep window or
  coordinates near `i32::MIN/MAX`; those are covered by `tests/review.rs` instead.

## Deviations from ADR 0020

None in behaviour against ADR 0020. Items 1–7 are points where the ADR is silent or where its
limits interact, with the behaviour chosen (also reported to the workflow as findings); item 8
is a gap against ADR 0010 that ADR 0020 does not resolve.

1. **Id space vs. extent limit.** §4 allows 2¹⁵ voxels per axis (up to 2³⁶ bricks); §6 ids are
   `u32` with `u32::MAX` invalid. `VoxelWorld::build` returns `BuildError::IdsExhausted` and
   `apply` panics (before mutating anything) if ids run out; the generation array (dense `u16`
   per id) could reach 8 GiB at the limit.
2. **Builder generations.** §6 "allocation sets `generation = old + 1`" is applied to the
   builder's allocations too, so builder bricks have generation 1.
3. **Uniform base range.** `ChunkEntry::from_bits` (and `uniform`) require `B ≤ u32::MAX − 512`,
   so that no id B + i (i < 512) is `u32::MAX` or wraps.
4. **Kind 3.** `from_bits` accepts kind 3 only as the exact value 3 (all other bits reserved).
5. **AABB in i32.** The check applies to both the lower and upper bound of every axis, also when
   the AABB is empty (a sphere or capsule that contains no voxel centre).
6. **Blob truncation inside a payload header** is reported as `BlobError::Truncated`;
   `BlobError::InlineNotFull` is the "inline `brick_ref` for a brick that is not full
   single-material" rule (the masks say the brick is not full).
7. **Zero-size extents** are rejected (`ExtentError::EmptyAxis`).
8. **Per-op sequence number and tick (ADR 0010 §1).** ADR 0020 §7 defines `EditOp` without
   them and does not amend ADR 0010 §1; the implementation follows ADR 0020 (sequence = slice
   order, one tick per `apply`). Per-op ticks would be needed only if one batch mixed ops from
   several ticks, which M1 does not do. (Found in review; to be settled by an ADR.)
