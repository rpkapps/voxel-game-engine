# vx-image

Image codecs for the engine, written from scratch with the standard library only and no
`unsafe` code (`#![forbid(unsafe_code)]`). Uses: screenshots and frame dumps (PNG), test
fixtures and golden images (PNG/PPM), HDR data exchange (PFM).

## API overview

| Module | Items | What it does |
|---|---|---|
| `crc32` | `crc32(data)`, `Crc32 { new, from_value, update, value }` | CRC-32 (IEEE 802.3, reflected, as used by PNG/zlib/gzip), slicing-by-8 tables built at compile time |
| `adler32` | `adler32(data)`, `Adler32 { new, from_value, update, value }` | Adler-32 (RFC 1950), deferred modulo every 5552 bytes |
| `deflate` | `compress`, `compress_with`, `compress_into`, `decompress`, `decompress_into`, `Strategy`, `MAX_LEVEL`, `Inflated` | raw DEFLATE (RFC 1951) |
| `zlib` | `compress`, `compress_with`, `compress_into`, `decompress`, `decompress_with_limit`, `decompress_into`, `ZlibOutput` | zlib wrapper (RFC 1950) |
| `png` | `decode`, `decode_with`, `DecodeOptions`, `encode`, `encode8`, `encode16`, `EncodeOptions`, `DEFAULT_LEVEL`, `DEFAULT_STRATEGY`, `FilterStrategy`, `FilterType`, `PngImage` (`validate`, `to_rgba8`, `to_rgba16`), `ColorType`, `Transparency`, `chunks`/`Chunk`/`ChunkIter`, `SIGNATURE`, `MAX_DIMENSION` | PNG encoder/decoder |
| `pnm` | `decode_pnm`, `encode_pnm`, `PnmImage`, `decode_pfm`, `encode_pfm`, `PfmImage` | binary PGM/PPM (`P5`/`P6`) and PFM (`Pf`/`PF`) |
| crate root | `Error`, `ChecksumKind`, `Samples` (`U8`/`U16`) | shared types |

Typical use:

```rust
use vx_image::png::{self, ColorType, EncodeOptions};
let file = png::encode8(width, height, ColorType::Rgba, &rgba_bytes, &EncodeOptions::default())?;
let img = png::decode(&file)?;          // samples exactly as stored
let rgba = img.to_rgba8()?;             // any colour type / depth expanded to RGBA8
```

### DEFLATE compressor

- LZ77 over a 32 KiB window (distances up to 32 767). The match finder uses libdeflate's layout:
  hash chains keyed on 4 bytes (2^15 buckets) plus a single-entry table keyed on 3 bytes that
  supplies length-3 matches. Length-3 matches are only used within 4096 bytes (zlib's
  `TOO_FAR`).
- Parsing is greedy at levels 1-3 and lazy at levels 4-9, with zlib's per-level
  `good`/`lazy`/`nice`/`chain` parameters. Level 0 writes stored blocks only.
- `Strategy::Rle` (distance-1 runs only) and `Strategy::HuffmanOnly` (literals only) have zlib's
  meaning and run in linear time.
- Blocks hold up to 16 384 symbols. Each block is written as dynamic Huffman, fixed Huffman or
  stored, whichever is smallest; the choice is made from exact bit counts.
- Code lengths are optimal under the 15-bit limit (7 bits for the code-length code). A Huffman
  code is used when it fits the limit; otherwise package-merge computes the optimal limited code.

### INFLATE

- Supports stored, fixed and dynamic blocks, with two-level decode tables.
- Accepts and rejects exactly what zlib's `inflate` does. A differential test against Python's
  zlib checks this.
  - Rejected: over-subscribed codes; incomplete codes (except a single 1-bit code); a missing
    end-of-block code; invalid repeat codes; symbols 286/287 and distance codes 30/31; distances
    before the start of the output; LEN/NLEN mismatches; block type 3; truncation.
- Output is bounded by the caller's `max_output` (`Error::LimitExceeded`). Pre-allocation is
  capped by the most the input could expand to (1032x).

### zlib wrapper

- The header (FCHECK, CM = 8, CINFO <= 7) and the Adler-32 trailer are verified.
- `zlib::decompress` rejects trailing bytes. `decompress_with_limit` and `decompress_into`
  report how many bytes were consumed.
- The FLEVEL bits in the header match zlib's for each level.

### PNG

- **Decode:** every colour type and bit depth (grey 1/2/4/8/16, RGB 8/16, indexed 1/2/4/8, grey+alpha
  8/16, RGBA 8/16), non-interlaced and Adam7.
  - Every chunk CRC is verified.
  - Chunk ordering and length rules are enforced for IHDR, PLTE, tRNS, consecutive IDAT and IEND.
  - Unknown critical chunks are rejected; ancillary chunks are skipped.
  - The zlib data must hold exactly the expected number of bytes. Filter types and palette
    indices are checked.
  - Bytes after IEND, or after the zlib stream inside IDAT, are ignored.
  - `DecodeOptions::max_bytes` (default 1 GiB) bounds the decoded data. It is checked from the
    header before any large allocation.
  - Samples are returned as stored. `to_rgba8` and `to_rgba16` expand palette and tRNS, and
    rescale by bit replication. 16-to-8 conversion rounds as `(v * 255 + 32767) / 65535`.
- **Encode:** any valid `PngImage` (all colour types and depths, palette and tRNS, optionally
  Adam7), or plain 8/16-bit Gray/GrayAlpha/RGB/RGBA slices via `encode8`/`encode16`.
  - The default filter is adaptive (per-row minimum sum of absolute signed differences). Indexed
    and sub-byte images use filter None, as the spec recommends. A fixed filter can be requested.
  - IDAT chunks are at most 1 MiB.
  - Default compression: **level 6 with `Strategy::Rle`**. The performance section below gives
    the reasons.

### PPM / PFM

- **PPM:** `P5`/`P6` with `#` comments and maxval 1..=65535. Values >= 256 are stored as 16-bit
  big-endian. Samples above maxval are rejected.
- **PFM:** `Pf`/`PF`. The sign of the scale gives the endianness. Rows are stored bottom-to-top
  in the file and are returned top-to-bottom. Float bit patterns, NaN payloads included, are
  preserved exactly. The encoder writes little-endian data.

## Guarantees

- **Determinism:** every encoder output is a pure function of its inputs and options; there is
  no threading, hashing of pointers, or time dependence. Tests encode twice and compare bytes.
- **No panics on hostile input:** all decoders return `Error` for malformed input. This is
  covered by fuzz tests (see below) running with overflow checks in debug builds.
- **Bounded memory:** each decoder allocates at most what the header implies, and that is
  capped by a limit (`max_output` / `max_bytes`) or by the input length times the format's
  maximum expansion.
- **Accuracy:** all codecs are lossless. PNG/PPM samples and PFM bit patterns round-trip
  exactly.
- **Complexity:**
  - Inflate, CRC-32, Adler-32, filtering, `Rle`, `HuffmanOnly` and the PNM codecs are linear.
  - LZ77 levels are linear times the per-level chain limit (zlib's table: 4 at level 1, 4096 at
    level 9).
  - Code-length construction is O(n log n) per block.

## Tests

Gates: `cargo test -p vx-image` (debug, overflow checks on) and `--release`. There are 65
tests: 44 unit tests and 21 integration tests.

- **Unit tests:**
  - CRC/Adler known vectors and bitwise references.
  - Huffman/package-merge optimality against brute force, and canonical codes against the RFC
    example.
  - Code tables, RLE of code lengths, and the exact stored-size formula.
  - Inflate on hand-built malformed streams: every rejection rule above, and the single 1-bit
    code that is accepted.
  - Byte-exact streams produced by Python's zlib (fixed, stored, dynamic, zlib headers and
    trailers).
  - Round trips over several corpora at every level and strategy, with size bounds; the
    hash-segment reset path; Paeth against the spec; filter round trips; Adam7 coverage; scaling.
- **`tests/fixtures.rs`:** 60 valid PNGs, 20 malformed PNGs, 60 zlib streams, 5 PNM and 2 PFM
  files.
  - They are generated by `tests/fixtures/gen_fixtures.py`, an independent stdlib-only Python
    generator using `zlib` and `struct`. Its output is deterministic, and the generated files
    are committed.
  - The PNGs cover every colour type and depth, Adam7, all filter types, several zlib
    strategies, split IDATs, ancillary chunks, and PLTE/tRNS.
  - The zlib streams cover 6 corpora x 10 configurations, including `Z_SYNC_FLUSH`.
  - Decoded data is checked against the CRCs in `manifest.txt`. Each malformed file must fail
    with its exact error.
- **`tests/png_roundtrip.rs`:** every colour/depth combination, interlaced or not, at 10 sizes
  and with 6 filter strategies, cycling the level and strategy.
  - Also covers large `encode8`/`encode16` round trips, determinism, rejection of invalid
    encoder input, hand-computed RGBA expansion, the decode limit, the chunk iterator, and many
    small or empty IDATs.
- **`tests/pnm_roundtrip.rs`:** random PNM round trips for every maxval class; PFM bit-exact
  round trips with arbitrary bit patterns.
- **`tests/python_crosscheck.rs`** (skipped with a message if `python3` is missing):
  - Python's zlib accepts our zlib and raw streams at levels 0-9, and with the `Rle` and
    `HuffmanOnly` strategies, and reproduces the input exactly.
  - A differential fuzz checks that our inflate and Python's zlib agree on accept/reject and on
    the output, for 6000 mutated streams per release run.
  - An independent PNG decoder written in Python (`tests/fixtures/pycheck.py`) decodes our
    encoder's output for every format.
- **`tests/fuzz.rs`:**
  - PNG mutations, including deep mutations that fix up the CRC so the mutation reaches the
    decoder. Any image that decodes must validate, expand and re-encode.
  - Deflate/zlib mutations, random garbage, and an exhaustive single-bit-flip test on zlib
    streams.
  - PNM/PFM mutations, and about 60 evenly spaced truncation points of each seed PNG.
  - Iteration counts scale with `VX_FUZZ_ITERS`.

Additional campaigns run while developing (not part of the default gates):

| Command | Cases | Result |
|---|---|---|
| `VX_FUZZ_ITERS=1000000 cargo test -p vx-image --test fuzz` (debug) | 1 000 000 per test | no failures; 68 765 PNG mutants decoded, 33 342 zlib mutants accepted |
| `VX_FUZZ_ITERS=150000` on the differential test (release) | 150 000 | no disagreement with Python's zlib |

## Performance

### Method

- **Command:** `cargo run --release -p vx-image --example png_bench -- --runs 15`, run three
  times back to back.
- **Frames:** two deterministic synthetic 1280x720 RGBA8 frames (3 686 400 bytes):
  - "smooth": a rasterised-looking render with a sky gradient, a sun, shaded boxes, and a
    checkered ground with fog.
  - "grain": the same frame with +-2 LSB of hash noise per channel, like a noisy path-traced
    frame.
- **Timing:** encode wall time, with configurations timed round-robin after one warm-up each.
  Every output is checked to decode back to the input.
- **Python comparison:** the exact zlib input of our IDAT stream (3 687 120 filtered bytes) is
  compressed with Python's `zlib.compress(data, 6)`, which uses zlib 1.3 under Python 3.13.18.
  Since the adaptive filter does not depend on the level, this is the same data for every
  configuration.
- **Machine:** Intel Xeon @ 2.30 GHz, 4 vCPUs, KVM guest (shared, so expect noise); Linux;
  rustc 1.97.0. Release profile: thin LTO, 1 codegen unit.
- **Date:** 2026-12-15. Measured on the working tree that was committed as the commit
  introducing this README (parent `95faf6c`). The only edits between the measurement and the
  commit were rustfmt, clippy fixes in test and benchmark code and in one `debug_assert!`, and
  documentation.
  None of these touch release code paths.

### Results

The table gives the range across the three runs. Sizes are deterministic and are identical in
every run.

| Frame | Config | Encode min (ms) | Encode median (ms) | PNG bytes |
|---|---|---|---|---|
| smooth | **default: level 6 + Rle** | 8.27-8.62 | 8.90-12.34 | 84 493 |
| smooth | level 1 | 8.64-9.05 | 10.28-11.92 | 116 111 |
| smooth | level 6 (Default strategy) | 22.25-23.13 | 24.65-31.05 | 71 540 |
| smooth | level 9 | 146.53-148.80 | 153.23-186.06 | 65 725 |
| smooth | HuffmanOnly | 19.60-19.93 | 21.34-26.85 | 484 292 |
| grain | **default: level 6 + Rle** | 23.78-24.12 | 24.73-31.87 | 1 280 446 |
| grain | level 1 | 36.49-36.68 | 39.14-48.52 | 1 522 316 |
| grain | level 6 (Default strategy) | 250.16-252.33 | 258.12-281.50 | 1 352 457 |
| grain | level 9 | 280.75-282.56 | 288.37-315.80 | 1 352 434 |
| grain | HuffmanOnly | 18.36-19.01 | 19.52-20.72 | 1 262 946 |

Decoding the default-options PNG took 9.44-14.65 ms (min) for smooth and 26.44-28.07 ms
(min) for grain.

### Ratio against Python zlib level 6 on the same bytes

| Frame | Python zlib-6 bytes | Python zlib-6 best time | Our level 6 | Our default (level 6 + Rle) |
|---|---|---|---|---|
| smooth | 72 842 | 21.63-24.84 ms | 71 483 (0.9813x) | 84 436 (1.1592x) |
| grain | 1 383 991 | 448.84-561.93 ms | 1 352 388 (0.9772x) | 1 280 377 (0.9251x) |

### Against the 30 ms target

- **Default (level 6 + Rle): met by min time.** The minimum is below 30 ms in all three runs
  for both frames.
  - Median for smooth: 8.90-12.34 ms.
  - Median for grain: 24.73-26.45 ms in two runs and 31.87 ms in the third. In that run every
    configuration's median was inflated (for example, level 1 grain: 48.52 ms median against
    36.68 ms min).
- **Level 6 with the Default strategy: not met for grain.**
  - Smooth: 22-23 ms min.
  - Grain: about 250 ms.
  - On high-entropy data the lazy matcher's chain walks dominate. Python's zlib at level 6 takes
    449-562 ms on the same grain bytes.
- **Choice of default.** `Rle` is the default because it is linear-time and meets the target on
  both frames.
  - On grain it is both faster and smaller than every LZ77 level.
  - On smooth it is 16% larger than zlib-6.
  - Callers that want smaller files can set `EncodeOptions { strategy: Strategy::Default, .. }`.

Encoder overhead outside DEFLATE (adaptive filtering, CRC, Adler-32, chunking) is visible in the
level-0 row: 9.63-11.44 ms on smooth, which also writes 3.7 MB of stored output.

## Known limitations / not implemented

- **PNG**
  - APNG (animation chunks are skipped as unknown ancillary chunks) is not implemented.
  - Colour-management chunks (`gAMA`, `cHRM`, `sRGB`, `iCCP`, `cICP`) and text/time chunks are
    skipped on read and not written. The encoder writes only IHDR, PLTE, tRNS, IDAT and IEND.
  - The encoder does not choose a colour type or depth, does not palettize, and has no
    per-image filter heuristics beyond min-sum-abs.
  - Decoding is single-threaded and needs the whole file in memory. There is no streaming
    API.
- **zlib/DEFLATE**
  - Preset dictionaries (FDICT) return `Error::Unsupported`.
  - There is no streaming or incremental API, and no gzip wrapper.
  - The compressor needs the whole input in memory.
  - There is no optimal parsing (zopfli-style) and no "fast" levels beyond zlib's parameters.
- **PNM:** ASCII `P1`-`P3`, bitmap `P4`, PAM `P7` and the 4-channel `PF4` variant are not
  implemented. For PFM, the scale magnitude is reported but not applied.
- **Performance**
  - No SIMD is used beyond what the compiler auto-vectorises.
  - CRC-32 uses slicing-by-8, not PCLMULQDQ folding.
  - The single-threaded LZ77 levels 6-9 are far over the 30 ms target on noisy frames (see
    above).
