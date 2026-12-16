# vx-wav

RIFF/WAVE reading and writing for the engine. It is written from scratch, uses the standard
library only, and contains no `unsafe` code (`#![forbid(unsafe_code)]`).

Uses in the engine:

- rendered audio examples for listening review (`docs/audio/`);
- test fixtures for the audio pipeline;
- developer-supplied recorded samples.

## API overview

| Item | Purpose |
|---|---|
| `read_wav(&[u8]) -> Result<Wav, Error>` | parse a whole file held in memory |
| `write_wav(&Wav)`, `write_wav_with(&Wav, &WriteOptions)` | serialize to bytes |
| `Wav { channels, sample_rate, valid_bits, channel_mask, samples }` | audio plus format; `Wav::new`, `validate`, `format`, `frames` |
| `Samples::{U8, I16, I24, I32, F32, F64}` | interleaved samples (`I24` is sign-extended in `i32`) |
| `SampleFormat` | `bits`, `bytes`, `is_float` |
| `WriteOptions { extensible: Extensible::{Auto, Always, Never} }` | header choice |
| `Error::{NotWav, Truncated, Malformed, Unsupported, InvalidInput, TooLarge}` | errors carry a message naming the problem |
| `convert::{to_f32, to_f64, quantize, Dither, QuantizeStats}` | float conversion, quantization, dither |

```rust
use vx_wav::{Wav, write_wav, read_wav, SampleFormat};
use vx_wav::convert::{quantize, to_f32, Dither};

let (samples, stats) = quantize(&mix_f32, SampleFormat::I16, 16, Dither::Tpdf { seed: 1 })?;
let file = write_wav(&Wav::new(2, 48_000, samples)?)?;
let back = to_f32(&read_wav(&file)?.samples);
```

## Supported formats

### Sample formats

- PCM: unsigned 8-bit, and signed 16, 24 and 32-bit.
- IEEE float: 32 and 64-bit.
- Any channel count from 1 to 65535, with frames up to 65535 bytes.

### Reading

- Headers:
  - `WAVE_FORMAT_PCM` (1) and `WAVE_FORMAT_IEEE_FLOAT` (3).
  - `WAVE_FORMAT_EXTENSIBLE` (0xFFFE) with the PCM or float sub-format GUID.
  - Legacy PCM with a bit count that is not a multiple of 8 (for example 12 or 20). This is read
    as that many valid bits in the next whole-byte container.
- Chunk walking:
  - Unknown chunks (`LIST`, `JUNK`, `bext`, `cue `, ...) are skipped.
  - Odd-sized chunks are followed by their pad byte. A pad byte missing after the last chunk is
    tolerated.
  - `fmt ` may appear after `data`.
  - Bytes after the RIFF chunk are ignored.
- Errors:
  - Every size is checked against the bytes actually present. A RIFF or chunk size that runs
    past the end of the file is `Error::Truncated`, with the chunk name and offset in the
    message.
  - `Error::Malformed`: missing or duplicate `fmt `, or a missing `data` chunk.
  - `Error::Unsupported`: more than one `data` chunk.
  - Zero channels or sample rate, a block align that is not channels x container bytes, a byte
    rate that does not fit in 32 bits, or a `data` size that is not a whole number of frames are
    all errors.
  - The stored average-bytes-per-second field and the `fact` chunk are not checked, because
    writers often get them wrong.

### Writing

- The file contains:
  - `fmt ` (16 bytes for PCM, 18 for float, 40 for extensible);
  - `fact` with the frame count (float formats only, as the specification requires for non-PCM
    data);
  - `data` with little-endian samples and a pad byte if the size is odd.
- `Extensible::Auto` (the default) writes `WAVE_FORMAT_EXTENSIBLE` exactly when Microsoft's
  WAVEFORMATEXTENSIBLE rules call for it:
  - more than 2 channels;
  - more than 16 bits per sample (float included);
  - valid bits below the container size;
  - a nonzero channel mask.
- `Always` forces the extensible header.
- `Never` writes the plain header, as Python's `wave` does. It fails if the valid bits or the
  channel mask cannot be expressed in that header.

## Conversions (`convert`)

### Integer to float

Integer samples map to floats by dividing by `2^(container_bits - 1)`. `U8` is first offset by
128. With this scaling, -1.0 is representable, +1.0 clips to the largest code, and 0 maps to 0
exactly.

- `to_f64` is exact for every format.
- `to_f32` is exact for `U8`, `I16`, `I24` and `F32`. `I32` and `F64` values round to the
  nearest `f32`.

### Float to integer (`quantize`)

For an integer target, each sample is computed in `f64`:

```
q = clamp(round(x * 2^(b-1) + d), -2^(b-1), 2^(b-1) - 1) << (container - b)
```

- `b` is `valid_bits`. The result is left-justified in the container, so the scaling above stays
  correct.
- Rounding is to nearest, with ties away from zero.
- Clipped samples, including infinities, are counted in `QuantizeStats::clipped`.
- NaN becomes 0 and is counted in `QuantizeStats::nan`.
- Float targets copy (`F32`) or widen exactly (`F64`), with no dither or clipping.

### Dither

- `Dither::Tpdf { seed }` sets `d` to the difference of two uniforms in `[0, 1)` LSB. This gives
  a triangular distribution on (-1, 1) LSB.
- The uniforms come from SplitMix64. The n-th sample in interleaved order uses the n-th 64-bit
  output: the high 32 bits are the first uniform and the low 32 bits the second, each divided
  by 2^32. NaN samples also consume their output, so the sequence stays aligned.
- `Dither::None` rounds plainly.

## Guarantees

- **Determinism:**
  - The writer output is a pure function of the `Wav` and the options.
  - `quantize` with the same input and seed gives identical results on every platform, because
    it uses only integer RNG and correctly rounded f64 operations.
  - A test checks that the dither sequence matches the documented formula exactly.
- **Bit-exactness:** integer samples, and float bit patterns including NaN payloads, round-trip
  exactly through write and read.
- **No panics:** `read_wav` returns an error on any malformed input, and the writer validates its
  input first. Fuzzing (see below) runs with overflow checks in debug builds.
- **Complexity:** reading and writing are single linear passes. The reader allocates only the
  sample vector, whose size is bounded by the input length. The writer allocates the output
  once.
- **Accuracy of `quantize`:**
  - Without dither, the error for in-range input is at most 0.5 LSB. With TPDF dither it is
    below 1.5 LSB.
  - Plain `int -> float -> int` conversion is the identity: this is tested for every 8-bit and
    16-bit code, a sweep of 24-bit codes, and selected 32-bit codes that are exact in `f32`.

## Tests

The suite is run with `cargo test -p vx-wav` (debug, with overflow checks) and `--release`. It
has 34 tests: 10 unit tests and 24 integration tests.

### Unit tests (`src/convert.rs`)

- Scaling tables.
- Exact inversion of `quantize` for every 8-bit and 16-bit code.
- Rounding and clipping, including counting of ±inf and NaN.
- Left-justification of valid bits.
- Argument validation.
- SplitMix64 reference outputs, computed independently with Python.
- TPDF statistics: P(0) = 3/4 and P(±1) = 1/8 within 0.005 over 200 000 samples, and an
  unbiased mean for a 0.3 LSB constant.
- Determinism, and the dither sequence formula.

### `tests/roundtrip.rs`

- 540 write/read round trips: 6 formats x 6 channel counts (up to 17) x 5 frame counts x 3
  header modes, with random valid bits and channel masks.
- Each round trip also checks every header field, the chunk order and tiling, the `fact` frame
  count, and the `data` bytes against an independent little-endian encoding.
- A hand-computed canonical 44-byte header.
- Odd-size padding.
- Writer validation errors, including the 65535-byte frame limit and byte-rate overflow.
- Float conversions through files, with error bounds and clipping, with and without dither.
- Writer determinism.

### `tests/malformed.rs`

Hand-built files cover:

- skipping of unknown and odd-sized chunks;
- `fmt ` placed after `data`;
- a missing final pad byte;
- trailing bytes after the RIFF chunk;
- legacy 12-bit and 20-bit PCM;
- extensible variants;
- empty data.

They also cover every rejection path above, the exact error messages, and the rule that every
proper prefix of three valid files (U8 mono, I24 and F64 with 3 channels) is rejected as
`Truncated`.

### `tests/fuzz.rs`

- Byte-level mutations of valid seed files.
- A structured generator that produces valid files and files with faults injected in every
  field and in the chunk structure.
- Random bytes.
- Random writer input.

Every accepted file must validate, and the result of re-writing it must be stable under a
second read and write. Iteration counts scale with `VX_FUZZ_ITERS`.

### `tests/python_crosscheck.rs`

This test uses Python's standard `wave` module through `tests/wave_check.py`. It is skipped with
a message if `python3` is missing.

- Python reads 128 files from our writer: U8, I16, I24 and I32; 1, 2, 3 and 6 channels; `Auto`
  and `Never` headers. It must report the same parameters and return identical frame bytes.
- We read 80 files written by `wave`: sample widths 1 to 4; 1, 2, 3 and 5 channels; 0 to 1000
  frames. The samples must be bit-exact.
- Re-writing those files with `Extensible::Never` must reproduce Python's file byte for byte.
  The one difference allowed is the pad byte that Python omits after odd-sized data (with the
  matching RIFF size).

### Additional campaign during development

This campaign is not part of the default gates:

```
VX_FUZZ_ITERS=3000000 cargo test -p vx-wav --test fuzz
```

It ran 3 000 000 inputs per test in debug, with no failures:

- 680 288 mutated files accepted;
- 1 842 027 generated files accepted;
- 277 262 random writer inputs written.

An earlier run at 1 000 000 found one debug-build overflow: legacy PCM with `wBitsPerSample`
above 65528 overflowed the container-size computation. It was fixed, and a regression test was
added in `tests/malformed.rs`.

The independent review (2026-12-16) re-ran `VX_FUZZ_ITERS=10000000 cargo test -p vx-wav --release
--test fuzz`: 10 000 000 inputs per test, no failures (2 269 448 mutated and 6 141 986 generated
files accepted, 925 557 writer inputs written).

## Performance

Not measured. Reading and writing are a single linear copy or conversion per sample.

## Known limitations / not implemented

- RF64/BW64 (files over 4 GiB) are rejected as unsupported, and big-endian RIFX is too.
  Writing more than 4 GiB returns `Error::TooLarge`.
- Compressed and other formats are not supported: ADPCM, A-law, mu-law, MPEG, 16/24-bit float,
  and PCM wider than 32 bits all return `Error::Unsupported`.
- Metadata chunks (`LIST`/`INFO`, `bext`, `cue `, `smpl`, `iXML`, ...) are skipped on read and
  never written.
- Streaming writers that leave placeholder sizes (for example `0xFFFFFFFF`) produce files this
  reader rejects as truncated.
- Only whole files held in memory are supported. There is no streaming or incremental
  reader/writer.
- `valid_bits` below the container size is recorded. The writer does not check that the unused
  low bits of the samples are zero, and the reader does not mask them.
- There is no resampling, channel remapping or loudness processing. Those belong to the audio
  subsystem.
